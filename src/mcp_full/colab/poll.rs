// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    colab_inbox_root, load_colab_config, resolve_colab_api_token, validate_safe_component,
    validate_worker_endpoint_url, ColabArg, ColabJobReceipt,
};
use crate::mcp_full::StandaloneSynthMcp;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::time::Duration;

pub(super) fn poll_colab_job(
    mcp: Option<&StandaloneSynthMcp>,
    arg: ColabArg,
) -> Result<Value, String> {
    let raw_id = arg.job_id.as_deref().ok_or("poll requires job_id")?;
    let job_id = validate_safe_component(raw_id, "job_id")?;
    let cfg = load_colab_config();
    let local_job_dir = colab_inbox_root()?.join(&job_id);

    // 1. Check if receipt.json is already in local staging
    let local_receipt_path = local_job_dir.join("receipt.json");
    if local_receipt_path.is_file() {
        let bytes = fs::read(&local_receipt_path).map_err(|e| e.to_string())?;
        let receipt: ColabJobReceipt =
            serde_json::from_slice(&bytes).map_err(|e| format!("Invalid local receipt.json: {e}"))?;
        if receipt.status == "completed" {
            return Ok(json!({
                "schema": "synth.colab-poll/v1",
                "job_id": job_id,
                "status": "completed",
                "source": "local_staging",
                "receipt": receipt,
            }));
        }
    }

    // 2. Check Drive Queue if configured
    let drive_dir = arg
        .drive_queue_dir
        .as_deref()
        .or(cfg.drive_queue_dir.as_deref());
    if let Some(dq_root) = drive_dir {
        let completed_dir = Path::new(dq_root)
            .join("queue")
            .join("completed")
            .join(&job_id);
        let dq_receipt = completed_dir.join("receipt.json");
        if dq_receipt.is_file() {
            let bytes = fs::read(&dq_receipt).map_err(|e| e.to_string())?;
            let receipt: ColabJobReceipt = serde_json::from_slice(&bytes)
                .map_err(|e| format!("Invalid Drive receipt.json: {e}"))?;
            return Ok(json!({
                "schema": "synth.colab-poll/v1",
                "job_id": job_id,
                "status": receipt.status,
                "source": "drive_queue",
                "receipt": receipt,
            }));
        }
        let running_dir = Path::new(dq_root)
            .join("queue")
            .join("running")
            .join(&job_id);
        if running_dir.is_dir() {
            return Ok(json!({
                "schema": "synth.colab-poll/v1",
                "job_id": job_id,
                "status": "running",
                "source": "drive_queue",
            }));
        }
    }

    // 3. Check HTTP endpoint if configured
    let endpoint = arg.endpoint_url.as_deref().or(cfg.endpoint_url.as_deref());
    if let Some(raw_url) = endpoint {
        let base_url = validate_worker_endpoint_url(raw_url)?;
        let status_url = format!("{base_url}/jobs/{job_id}");
        let pq_agent = crate::pq_tls::agent(
            Duration::from_secs(15),
            5,
            "Webizen-AI-Synth/0.1 (+https://github.com/mediaprophet/synth)",
        );
        let mut req = pq_agent.get(&status_url);
        if let Some(tok) = resolve_colab_api_token() {
            req = req.set("Authorization", &format!("Bearer {tok}"));
        }
        if let Ok(resp) = req.call() {
            let text = resp
                .into_string()
                .map_err(|e| format!("Failed reading receipt from Colab HTTP endpoint: {e}"))?;
            let receipt: ColabJobReceipt = serde_json::from_str(&text)
                .map_err(|e| format!("Invalid receipt JSON from Colab HTTP endpoint: {e}"))?;
            return Ok(json!({
                "schema": "synth.colab-poll/v1",
                "job_id": job_id,
                "status": receipt.status,
                "source": "http",
                "receipt": receipt,
            }));
        }
    }

    let _ = mcp;
    Ok(json!({
        "schema": "synth.colab-poll/v1",
        "job_id": job_id,
        "status": "queued",
    }))
}

pub(super) fn list_colab_jobs() -> Result<Value, String> {
    let inbox = colab_inbox_root()?;
    let mut jobs = Vec::new();
    if let Ok(rd) = fs::read_dir(&inbox) {
        for entry in rd.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if name == "exported-notebook" {
                continue;
            }
            let has_receipt = p.join("receipt.json").is_file();
            let status = if has_receipt {
                fs::read(p.join("receipt.json"))
                    .ok()
                    .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                    .and_then(|v| v.get("status").and_then(Value::as_str).map(str::to_owned))
                    .unwrap_or_else(|| "unknown".into())
            } else {
                "submitted".into()
            };
            jobs.push(json!({
                "job_id": name,
                "status": status,
                "has_receipt": has_receipt,
                "staging_dir": p,
            }));
        }
    }
    Ok(json!({
        "schema": "synth.colab-jobs-list/v1",
        "count": jobs.len(),
        "jobs": jobs,
    }))
}

pub(super) fn cancel_colab_job(arg: ColabArg) -> Result<Value, String> {
    let raw_id = arg.job_id.as_deref().ok_or("cancel requires job_id")?;
    let job_id = validate_safe_component(raw_id, "job_id")?;
    let cfg = load_colab_config();
    let mut removed_from_drive = false;
    if let Some(dq) = cfg.drive_queue_dir.as_deref() {
        let pending_dir = Path::new(dq).join("queue").join("pending").join(&job_id);
        if pending_dir.is_dir() {
            let _ = fs::remove_dir_all(&pending_dir);
            removed_from_drive = true;
        }
    }
    Ok(json!({
        "schema": "synth.colab-cancel/v1",
        "job_id": job_id,
        "status": "cancelled",
        "removed_from_drive_pending": removed_from_drive,
    }))
}
