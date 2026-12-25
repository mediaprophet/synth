// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    now_secs, Job, JobArg, JobStore, GITIGNORE_INBOX, MAX_JOBS, MAX_QUERY, SCHEMA,
};
use crate::operator::bookmarks;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) fn store_dir() -> Result<PathBuf, String> {
    bookmarks::store_dir()
}

pub(super) fn ensure_store(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!(".synth: {e}"))?;
    fs::create_dir_all(dir.join("inbox")).map_err(|e| format!(".synth/inbox: {e}"))?;
    let gi = dir.join(".gitignore");
    if gi.is_file() {
        let existing = fs::read_to_string(&gi).unwrap_or_default();
        if !existing.contains("inbox/") {
            fs::write(&gi, existing + GITIGNORE_INBOX).map_err(|e| format!(".synth/.gitignore: {e}"))?;
        }
    } else {
        fs::write(
            &gi,
            "# Local secrets and acquisition inbox. Never commit to GitHub.\nsecrets.json\nsecrets.*.json\n*.key\n*.pem\nupdate-seed.hex\n*-seed.hex\ninbox/\n",
        )
        .map_err(|e| format!(".synth/.gitignore: {e}"))?;
    }
    Ok(())
}

pub(super) fn load_store(dir: &Path) -> JobStore {
    let path = dir.join("jobs.json");
    let Ok(bytes) = fs::read(&path) else {
        return JobStore {
            schema: SCHEMA.into(),
            items: vec![],
        };
    };
    serde_json::from_slice::<JobStore>(&bytes).unwrap_or(JobStore {
        schema: SCHEMA.into(),
        items: vec![],
    })
}

pub(super) fn save_store(dir: &Path, store: &JobStore) -> Result<(), String> {
    ensure_store(dir)?;
    let bytes = serde_json::to_vec_pretty(store).map_err(|e| e.to_string())?;
    fs::write(dir.join("jobs.json"), bytes).map_err(|e| format!("jobs.json: {e}"))
}

pub(super) fn public_list(dir: &Path) -> Value {
    let store = load_store(dir);
    json!({
        "schema": SCHEMA,
        "path": dir.join("jobs.json").display().to_string(),
        "inbox": dir.join("inbox").display().to_string(),
        "count": store.items.len(),
        "items": store.items,
        "policy": "Jobs fetch http(s) into .synth/inbox (gitignored staging). Wrap with PROV/DCT/DCAT. Compile Turtle to .q42. Scheduler runs in synth operator / serve, not synth mcp. Max 16 MiB. Secrets stay in .synth/secrets.json.",
    })
}

pub(super) fn slug_id(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if matches!(ch, '.' | '/' | '-' | '_' | ':') && !out.ends_with('-') {
            out.push('-');
        }
        if out.len() >= 80 {
            break;
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        "job".into()
    } else {
        trimmed.to_owned()
    }
}

fn unique_id(preferred: &str, existing: &[Job]) -> String {
    let base = if preferred.is_empty() {
        "job".into()
    } else {
        slug_id(preferred)
    };
    if !existing.iter().any(|j| j.id == base) {
        return base;
    }
    for n in 2..=MAX_JOBS + 2 {
        let candidate = format!("{base}-{n}");
        if !existing.iter().any(|j| j.id == candidate) {
            return candidate;
        }
    }
    format!("{base}-x")
}

fn validate_kind(kind: &str) -> Result<(), String> {
    match kind {
        "fetch" | "ingest" | "compile" => Ok(()),
        other => Err(format!(
            "Unknown job kind `{other}` (fetch, ingest, compile)"
        )),
    }
}

pub(super) fn validate_out_q42(name: &str) -> Result<(), String> {
    if name.contains('/') || name.contains('\\') {
        return Err("out_q42 must be a basename (no directory components)".into());
    }
    let ok = name.len() <= 96
        && name.ends_with(".q42")
        && name.chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
    if !ok {
        return Err("out_q42 must match [A-Za-z0-9_-][A-Za-z0-9._-]*.q42".into());
    }
    Ok(())
}

pub(super) fn upsert(arg: JobArg) -> Result<Value, String> {
    let dir = store_dir()?;
    ensure_store(&dir)?;
    let mut store = load_store(&dir);
    store.schema = SCHEMA.into();
    let ts = now_secs();
    if let Some(id) = arg.id.as_deref() {
        if let Some(existing) = store.items.iter_mut().find(|j| j.id == id) {
            if let Some(kind) = arg.kind.as_deref() {
                validate_kind(kind)?;
                existing.kind = kind.to_owned();
            }
            if let Some(title) = arg.title {
                existing.title = title;
            }
            if let Some(url) = arg.url.as_deref() {
                let (clean, saw_secret) = bookmarks::sanitize_url(url)?;
                if saw_secret {
                    return Err(
                        "URL had a credential query parameter; store the key with synth bookmark set_secret"
                            .into(),
                    );
                }
                existing.url = Some(clean);
            }
            if arg.bookmark_id.is_some() {
                existing.bookmark_id = arg.bookmark_id;
            }
            if arg.source_path.is_some() {
                existing.source_path = arg.source_path;
            }
            if let Some(query) = arg.query {
                if query.len() > MAX_QUERY {
                    return Err("query exceeds 32 KiB".into());
                }
                existing.query = Some(query);
            }
            if let Some(out) = arg.out_q42.as_deref() {
                validate_out_q42(out)?;
                existing.out_q42 = Some(out.to_owned());
            }
            if let Some(interval) = arg.interval_secs {
                existing.interval_secs = interval;
            }
            if let Some(enabled) = arg.enabled {
                existing.enabled = enabled;
            }
            existing.updated_at = ts;
            let snapshot = existing.clone();
            save_store(&dir, &store)?;
            return Ok(json!({"ok": true, "updated": true, "item": snapshot}));
        }
    }

    if store.items.len() >= MAX_JOBS {
        return Err("Job store is full (64)".into());
    }
    let kind = arg.kind.unwrap_or_else(|| {
        if arg.source_path.is_some() && arg.url.is_none() {
            "compile".into()
        } else {
            "ingest".into()
        }
    });
    validate_kind(&kind)?;
    if kind != "compile" && arg.url.is_none() && arg.bookmark_id.is_none() {
        return Err("fetch/ingest jobs require url or bookmark_id".into());
    }
    if kind == "compile" && arg.source_path.is_none() && arg.url.is_none() && arg.bookmark_id.is_none()
    {
        return Err("compile jobs require source_path or url".into());
    }
    let url = match arg.url.as_deref() {
        Some(raw) => {
            let (clean, saw_secret) = bookmarks::sanitize_url(raw)?;
            if saw_secret {
                return Err(
                    "URL had a credential query parameter; store the key with synth bookmark set_secret"
                        .into(),
                );
            }
            Some(clean)
        }
        None => None,
    };
    if let Some(out) = arg.out_q42.as_deref() {
        validate_out_q42(out)?;
    }
    if let Some(query) = arg.query.as_deref() {
        if query.len() > MAX_QUERY {
            return Err("query exceeds 32 KiB".into());
        }
    }
    let preferred = arg.id.clone().unwrap_or_else(|| {
        url.as_deref()
            .or(arg.bookmark_id.as_deref())
            .or(arg.source_path.as_deref())
            .map(slug_id)
            .unwrap_or_else(|| "job".into())
    });
    let id = unique_id(&preferred, &store.items);
    let title = arg.title.unwrap_or_else(|| id.clone());
    let enabled = arg.enabled.unwrap_or(true);
    let interval = arg.interval_secs.unwrap_or(0);
    let job = Job {
        id,
        kind,
        title,
        url,
        bookmark_id: arg.bookmark_id,
        source_path: arg.source_path,
        query: arg.query,
        out_q42: arg.out_q42,
        interval_secs: interval,
        enabled,
        created_at: ts,
        updated_at: ts,
        next_run_at: if enabled { ts } else { 0 },
        last_run_at: None,
        last_status: None,
        last_error: None,
        last_sha256: None,
        last_run_dir: None,
        last_q42: None,
        run_count: 0,
    };
    let public = job.clone();
    store.items.push(job);
    save_store(&dir, &store)?;
    Ok(json!({"ok": true, "updated": false, "item": public}))
}
