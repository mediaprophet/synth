// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde_json::{json, Value};

use super::classify::{bounded_text, classify, sanitize_url, slug_id, unique_id};
use super::{
    ensure_store, load_secrets, load_store, now_secs, public_item, public_list, save_secrets,
    save_store, store_dir, Bookmark, BookmarkArg, SecretEntry, MAX_BOOKMARKS, MAX_NOTES,
    MAX_SECRET, SCHEMA, SECRETS_SCHEMA,
};

pub fn dispatch(arg: BookmarkArg) -> Result<Value, String> {
    let action = arg.action.as_deref().unwrap_or("list").to_ascii_lowercase();
    if action != "set_secret" && arg.secret.is_some() {
        return Err("Pass secrets with action=set_secret so they write .synth/secrets.json, never bookmarks.json".into());
    }
    match action.as_str() {
        "list" => {
            let dir = store_dir()?;
            Ok(public_list(&dir))
        }
        "get" => {
            let id = arg.id.as_deref().ok_or("get requires id")?;
            let dir = store_dir()?;
            let store = load_store(&dir);
            let secrets = load_secrets(&dir);
            let bm = store
                .items
                .iter()
                .find(|b| b.id == id)
                .ok_or_else(|| format!("Unknown bookmark `{id}`"))?;
            Ok(public_item(bm, secrets.keys.contains_key(&bm.id)))
        }
        "forget" => {
            let id = arg.id.as_deref().ok_or("forget requires id")?;
            let dir = store_dir()?;
            let mut store = load_store(&dir);
            let before = store.items.len();
            store.items.retain(|b| b.id != id);
            if store.items.len() == before {
                return Err(format!("Unknown bookmark `{id}`"));
            }
            save_store(&dir, &store)?;
            let mut secrets = load_secrets(&dir);
            secrets.keys.remove(id);
            let _ = save_secrets(&dir, &secrets);
            Ok(json!({"ok": true, "forgotten": id}))
        }
        "set_secret" => {
            let id = arg.id.as_deref().ok_or("set_secret requires id")?;
            let secret = arg.secret.as_deref().ok_or("set_secret requires secret")?;
            if secret.len() > MAX_SECRET {
                return Err("secret exceeds 4096 bytes".into());
            }
            let dir = store_dir()?;
            let mut store = load_store(&dir);
            if !store.items.iter().any(|b| b.id == id) {
                if id == "bioportal" {
                    let ts = now_secs();
                    store.schema = SCHEMA.into();
                    store.items.push(Bookmark {
                        id: "bioportal".into(),
                        url: "https://data.bioontology.org".into(),
                        kind: "rest".into(),
                        title: "NCBO BioPortal Biomedical Ontology Repository".into(),
                        data_endpoint: Some("https://data.bioontology.org".into()),
                        formats: vec!["rdfxml".into(), "ttl".into(), "jsonld".into()],
                        requires_api_key: true,
                        api_key_env: Some(
                            arg.api_key_env
                                .clone()
                                .unwrap_or_else(|| "BIOPORTAL_API_KEY".into()),
                        ),
                        auth: "apikey_token".into(),
                        licence: Some("Per-ontology license (see BioPortal submission metadata)".into()),
                        notes: Some("BioPortal REST API for biomedical ontologies, class trees, and cross-ontology SKOS/LOOM mappings.".into()),
                        agent_notes: Some("Authenticate via header Authorization: apikey token=<key>.".into()),
                        domain: Some("biomedical".into()),
                        tags: vec!["biomedical".into(), "ontology".into(), "bioportal".into()],
                        created_at: ts,
                        updated_at: ts,
                    });
                } else {
                    return Err(format!("Unknown bookmark `{id}` — upsert the URL first"));
                }
            }
            let mut secrets = load_secrets(&dir);
            secrets.schema = SECRETS_SCHEMA.into();
            secrets.keys.insert(
                id.to_owned(),
                SecretEntry {
                    env: arg.api_key_env.clone(),
                    value: secret.to_owned(),
                },
            );
            save_secrets(&dir, &secrets)?;
            if let Some(bm) = store.items.iter_mut().find(|b| b.id == id) {
                bm.requires_api_key = true;
                if bm.api_key_env.is_none() {
                    bm.api_key_env = arg.api_key_env.clone();
                }
                bm.updated_at = now_secs();
                if bm.auth == "none" || bm.auth.is_empty() {
                    bm.auth = "api_key".into();
                }
            }
            save_store(&dir, &store)?;
            Ok(json!({
                "ok": true,
                "id": id,
                "secret_present": true,
                "stored": dir.join("secrets.json").display().to_string(),
                "gitignored": true,
            }))
        }
        "upsert" => upsert(arg),
        other => Err(format!(
            "Unknown bookmarks action `{other}` (list, get, upsert, forget, set_secret)"
        )),
    }
}

fn upsert(arg: BookmarkArg) -> Result<Value, String> {
    let dir = store_dir()?;
    ensure_store(&dir)?;
    let mut store = load_store(&dir);
    store.schema = SCHEMA.into();
    let ts = now_secs();
    let notes = bounded_text("notes", arg.notes, MAX_NOTES)?;
    let agent_notes = bounded_text("agent_notes", arg.agent_notes, MAX_NOTES)?;
    let title = bounded_text("title", arg.title, 256)?.unwrap_or_default();
    let licence = bounded_text("licence", arg.licence, 256)?;
    let domain = bounded_text("domain", arg.domain, 64)?;
    let api_key_env = bounded_text("api_key_env", arg.api_key_env, 128)?;
    let data_endpoint = match arg.data_endpoint {
        Some(ep) => {
            let (clean, secret_in_ep) = sanitize_url(&ep)?;
            if secret_in_ep {
                return Err("data_endpoint had a credential query parameter; store the key with set_secret".into());
            }
            Some(clean)
        }
        None => None,
    };

    if let Some(id) = arg.id.as_deref() {
        if let Some(existing) = store.items.iter_mut().find(|b| b.id == id) {
            if let Some(url) = arg.url.as_deref() {
                let (clean, saw_secret) = sanitize_url(url)?;
                existing.url = clean;
                if saw_secret {
                    existing.requires_api_key = true;
                }
            }
            if !title.is_empty() {
                existing.title = title;
            }
            if let Some(kind) = arg.kind {
                existing.kind = kind;
            }
            if data_endpoint.is_some() {
                existing.data_endpoint = data_endpoint;
            }
            if let Some(formats) = arg.formats {
                existing.formats = formats;
            }
            if let Some(flag) = arg.requires_api_key {
                existing.requires_api_key = flag;
            }
            if api_key_env.is_some() {
                existing.api_key_env = api_key_env;
            }
            if let Some(auth) = arg.auth {
                existing.auth = auth;
            }
            if licence.is_some() {
                existing.licence = licence;
            }
            if notes.is_some() {
                existing.notes = notes;
            }
            if agent_notes.is_some() {
                existing.agent_notes = agent_notes;
            }
            if domain.is_some() {
                existing.domain = domain;
            }
            if let Some(tags) = arg.tags {
                existing.tags = tags;
            }
            existing.updated_at = ts;
            let snapshot = existing.clone();
            save_store(&dir, &store)?;
            let secrets = load_secrets(&dir);
            let present = secrets.keys.contains_key(&snapshot.id);
            return Ok(json!({"ok": true, "updated": true, "item": public_item(&snapshot, present)}));
        }
    }

    let url = arg.url.as_deref().ok_or("upsert of a new bookmark requires url")?;
    let (clean, saw_secret) = sanitize_url(url)?;
    let (guess_kind, guess_formats, guess_endpoint, _needs) = classify(&clean);
    let preferred = arg.id.clone().unwrap_or_else(|| slug_id(&clean));
    let id = unique_id(&preferred, &store.items, None);
    if store.items.len() >= MAX_BOOKMARKS {
        return Err("Bookmark store is full (256)".into());
    }
    let kind = arg.kind.unwrap_or(guess_kind);
    let formats = arg.formats.unwrap_or(guess_formats);
    let endpoint = data_endpoint.or(guess_endpoint);
    let requires = arg.requires_api_key.unwrap_or(saw_secret);
    let auth = arg.auth.unwrap_or_else(|| {
        if requires {
            "api_key".into()
        } else {
            "none".into()
        }
    });
    let title = if title.is_empty() {
        id.clone()
    } else {
        title
    };
    let bm = Bookmark {
        id,
        url: clean,
        kind,
        title,
        data_endpoint: endpoint,
        formats,
        requires_api_key: requires,
        api_key_env,
        auth,
        licence,
        notes,
        agent_notes,
        domain,
        tags: arg.tags.unwrap_or_default(),
        created_at: ts,
        updated_at: ts,
    };
    let public = public_item(&bm, false);
    store.items.push(bm);
    save_store(&dir, &store)?;
    Ok(json!({"ok": true, "updated": false, "item": public}))
}

/// CLI: `synth bookmark add URL` / `list` / `get ID`
pub fn run_cli(args: &[String]) -> Result<(), String> {
    let action = args.first().map(String::as_str).unwrap_or("list");
    let payload = match action {
        "list" | "--help" => {
            if action == "--help" {
                println!(
                    "synth bookmark list\n  synth bookmark add URL [--title T] [--id ID]\n  synth bookmark get ID\nPublic metadata: .synth/bookmarks.json. Secrets: .synth/secrets.json (gitignored)."
                );
                return Ok(());
            }
            dispatch(BookmarkArg {
                action: Some("list".into()),
                ..BookmarkArg::default()
            })?
        }
        "add" => {
            let url = args.get(1).ok_or("Usage: synth bookmark add URL [--title T] [--id ID]")?;
            let mut title = None;
            let mut id = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--title" => {
                        i += 1;
                        title = Some(args.get(i).ok_or("--title needs a value")?.clone());
                    }
                    "--id" => {
                        i += 1;
                        id = Some(args.get(i).ok_or("--id needs a value")?.clone());
                    }
                    other => return Err(format!("Unknown flag `{other}`")),
                }
                i += 1;
            }
            dispatch(BookmarkArg {
                action: Some("upsert".into()),
                url: Some(url.clone()),
                title,
                id,
                ..BookmarkArg::default()
            })?
        }
        "get" => {
            let id = args.get(1).ok_or("Usage: synth bookmark get ID")?;
            dispatch(BookmarkArg {
                action: Some("get".into()),
                id: Some(id.clone()),
                ..BookmarkArg::default()
            })?
        }
        "set-secret" | "set_secret" => {
            let id = args
                .get(1)
                .ok_or("Usage: synth bookmark set-secret ID SECRET [--env ENV_VAR]")?;
            let secret = args
                .get(2)
                .ok_or("Usage: synth bookmark set-secret ID SECRET [--env ENV_VAR]")?;
            let mut api_key_env = None;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--env" => {
                        i += 1;
                        api_key_env = Some(args.get(i).ok_or("--env needs a value")?.clone());
                    }
                    other => return Err(format!("Unknown flag `{other}`")),
                }
                i += 1;
            }
            dispatch(BookmarkArg {
                action: Some("set_secret".into()),
                id: Some(id.clone()),
                secret: Some(secret.clone()),
                api_key_env,
                ..BookmarkArg::default()
            })?
        }
        other => return Err(format!("Unknown `synth bookmark` action `{other}`")),
    };
    println!("{}", serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?);
    Ok(())
}
