// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    compile, fetch, now_secs, running_set, store, Job, RunMeta, MAX_BYTES, MAX_RUNS_KEPT,
    MIN_INTERVAL_SECS, RUN_SEQ, SCHEMA,
};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::Ordering,
};

pub(super) fn run_due() -> Result<Value, String> {
    let dir = match store::store_dir() {
        Ok(d) => d,
        Err(_) => {
            return Ok(json!({
                "schema": SCHEMA,
                "ok": true,
                "ran": [],
                "message": "No job store (set SYNTH_OUTPUT_ROOT, SYNTH_BOOKMARK_ROOT, or attach a project)"
            }));
        }
    };
    let store = store::load_store(&dir);
    let now = now_secs();
    let due: Vec<String> = store
        .items
        .iter()
        .filter(|j| j.enabled && j.next_run_at != 0 && j.next_run_at <= now)
        .map(|j| j.id.clone())
        .collect();
    let mut ran = Vec::new();
    for id in &due {
        match run_job(id, false) {
            Ok(value) => ran.push(value),
            Err(err) => ran.push(json!({"id": id, "ok": false, "error": err})),
        }
    }
    Ok(json!({
        "schema": SCHEMA,
        "ok": true,
        "due": due.len(),
        "ran": ran,
    }))
}

pub(super) fn run_job(id: &str, manual: bool) -> Result<Value, String> {
    {
        let mut guard = running_set()
            .lock()
            .map_err(|_| "job runner lock poisoned".to_string())?;
        if !guard.insert(id.to_owned()) {
            return Err(format!("Job `{id}` is already running"));
        }
    }
    let result = run_job_inner(id, manual);
    if let Ok(mut guard) = running_set().lock() {
        guard.remove(id);
    }
    result
}

fn run_job_inner(id: &str, manual: bool) -> Result<Value, String> {
    let dir = store::store_dir()?;
    store::ensure_store(&dir)?;
    let store_data = store::load_store(&dir);
    let job = store_data
        .items
        .iter()
        .find(|j| j.id == id)
        .cloned()
        .ok_or_else(|| format!("Unknown job `{id}`"))?;
    if !manual && !job.enabled {
        return Err(format!("Job `{id}` is disabled"));
    }
    let started = now_secs();
    let run_id = format!(
        "{started}-{}-{}",
        std::process::id(),
        RUN_SEQ.fetch_add(1, Ordering::Relaxed)
    );
    let run_dir = dir.join("inbox").join(&job.id).join(&run_id);
    fs::create_dir_all(&run_dir).map_err(|e| format!("inbox mkdir: {e}"))?;
    prune_runs(&dir.join("inbox").join(&job.id), &run_id);

    let outcome = execute_job(&job, &run_dir, started);
    let ended = now_secs();
    let mut store_data = store::load_store(&dir);
    let Some(slot) = store_data.items.iter_mut().find(|j| j.id == id) else {
        return Err(format!("Job `{id}` disappeared during run"));
    };
    slot.last_run_at = Some(ended);
    slot.run_count = slot.run_count.saturating_add(1);
    slot.updated_at = ended;
    slot.last_run_dir = Some(run_dir.display().to_string());
    match &outcome {
        Ok(meta) => {
            slot.last_status = Some("ok".into());
            slot.last_error = None;
            slot.last_sha256 = meta.sha256.clone();
            slot.last_q42 = meta.q42_path.clone();
            if slot.interval_secs == 0 {
                slot.enabled = false;
                slot.next_run_at = 0;
            } else {
                let interval = slot.interval_secs.max(MIN_INTERVAL_SECS);
                slot.next_run_at = ended.saturating_add(interval);
            }
        }
        Err(err) => {
            slot.last_status = Some("error".into());
            slot.last_error = Some(err.clone());
            if slot.interval_secs == 0 {
                slot.enabled = false;
                slot.next_run_at = 0;
            } else {
                let interval = slot.interval_secs.max(MIN_INTERVAL_SECS);
                slot.next_run_at = ended.saturating_add(interval);
            }
        }
    }
    let snapshot = slot.clone();
    store::save_store(&dir, &store_data)?;
    match outcome {
        Ok(meta) => {
            crate::operator::record_event("synth_jobs", true, Some(id));
            Ok(json!({
                "ok": true,
                "id": id,
                "run_id": run_id,
                "kind": job.kind,
                "started_at": started,
                "ended_at": ended,
                "run_dir": run_dir.display().to_string(),
                "bytes": meta.bytes,
                "content_type": meta.content_type,
                "sha256": meta.sha256,
                "source_url": meta.source_url,
                "wrap": meta.wrap_path,
                "q42": meta.q42_path,
                "promoted_q42": meta.promoted_q42,
                "quin_count": meta.quin_count,
                "item": snapshot,
            }))
        }
        Err(err) => {
            crate::operator::record_event("synth_jobs", false, Some(id));
            let _ = fs::write(run_dir.join("error.txt"), err.as_bytes());
            Err(format!("Job `{id}` failed: {err}"))
        }
    }
}

fn execute_job(job: &Job, run_dir: &Path, started: u64) -> Result<RunMeta, String> {
    match job.kind.as_str() {
        "fetch" => {
            let fetched = fetch::obtain_bytes(job)?;
            compile::write_snapshot(run_dir, job, &fetched, started, false)
        }
        "ingest" => {
            let fetched = fetch::obtain_bytes(job)?;
            compile::write_snapshot(run_dir, job, &fetched, started, true)
        }
        "compile" => {
            if let Some(rel) = job.source_path.as_deref() {
                let path = fetch::resolve_input_path(rel)?;
                let len = fs::metadata(&path)
                    .map(|m| m.len())
                    .map_err(|e| format!("stat {}: {e}", path.display()))?;
                if len > MAX_BYTES as u64 {
                    return compile::execute_streaming_local_compile_job(
                        job, &path, len, run_dir, started,
                    );
                }
                let fetched = fetch::read_local(job)?;
                compile::write_snapshot(run_dir, job, &fetched, started, true)
            } else {
                let fetched = fetch::obtain_bytes(job)?;
                compile::write_snapshot(run_dir, job, &fetched, started, true)
            }
        }
        other => Err(format!("Unknown job kind `{other}`")),
    }
}

fn prune_runs(job_inbox: &Path, keep_id: &str) {
    let Ok(entries) = fs::read_dir(job_inbox) else {
        return;
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    if dirs.len() <= MAX_RUNS_KEPT {
        return;
    }
    dirs.sort();
    let overflow = dirs.len().saturating_sub(MAX_RUNS_KEPT);
    for path in dirs.into_iter().take(overflow) {
        if path.file_name().and_then(|s| s.to_str()) == Some(keep_id) {
            continue;
        }
        let _ = fs::remove_dir_all(path);
    }
}
