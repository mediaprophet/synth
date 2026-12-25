// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    encode_base64, load_colab_config, resolve_colab_api_token, staging, validate_safe_component,
    validate_worker_endpoint_url, ColabArg, ColabJobRequest,
};
use crate::mcp_full::StandaloneSynthMcp;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::time::Duration;

pub(super) fn dispatch_staged_job_to_worker(
    job_req: &ColabJobRequest,
    local_job_dir: &Path,
    raw_input_files: Option<&[(String, Vec<u8>)]>,
    requested_transport: &str,
    endpoint: Option<&str>,
    drive_dir: Option<&str>,
) -> Result<Value, String> {
    let use_http = match requested_transport {
        "http" => true,
        "drive_queue" => false,
        _ => endpoint.is_some(),
    };

    let job_req_bytes = serde_json::to_vec_pretty(job_req).map_err(|e| e.to_string())?;

    if use_http {
        let raw_url = endpoint.ok_or(
            "Colab HTTP transport selected, but no endpoint_url is configured. Run `synth colab configure --url https://...` or use `transport=\"drive_queue\"`.",
        )?;
        let base_url = validate_worker_endpoint_url(raw_url)?;
        let mut http_req_payload = job_req.clone();
        for inp in &mut http_req_payload.inputs {
            if let Some(files) = raw_input_files {
                if let Some((_, bytes)) = files.iter().find(|(n, _)| *n == inp.filename) {
                    inp.base64_payload = Some(encode_base64(bytes));
                    continue;
                }
            }
            let staged_file = local_job_dir.join(&inp.filename);
            if staged_file.is_file() {
                if let Ok(bytes) = fs::read(&staged_file) {
                    inp.base64_payload = Some(encode_base64(&bytes));
                }
            }
        }
        let post_url = format!("{base_url}/jobs");
        let pq_agent = crate::pq_tls::agent(
            Duration::from_secs(60),
            5,
            "Webizen-AI-Synth/0.1 (+https://github.com/mediaprophet/synth)",
        );
        let mut req = pq_agent
            .post(&post_url)
            .set("Content-Type", "application/json");
        if let Some(tok) = resolve_colab_api_token() {
            req = req.set("Authorization", &format!("Bearer {tok}"));
        }
        let body_str = serde_json::to_string(&http_req_payload).map_err(|e| e.to_string())?;
        let resp = req
            .send_string(&body_str)
            .map_err(|_| "Failed to submit job to Colab HTTP endpoint (verify worker is online, GPU requirement is met, and Bearer token matches)".to_owned())?;
        let remote_reply: Value = resp
            .into_string()
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| json!({"status": "queued"}));

        return Ok(json!({
            "transport": "http",
            "status": "submitted",
            "remote_response": remote_reply,
        }));
    }

    // Drive Queue transport (Mode B)
    let dq_root = drive_dir.ok_or(
        "Neither HTTP endpoint_url nor drive_queue_dir is configured. Run `synth colab configure` first.",
    )?;
    if dq_root.contains("..") {
        return Err("drive_queue_dir must not contain '..'".into());
    }
    let pending_job_dir = Path::new(dq_root)
        .join("queue")
        .join("pending")
        .join(&job_req.job_id);
    fs::create_dir_all(&pending_job_dir)
        .map_err(|e| format!("Failed to create Drive queue pending dir: {e}"))?;
    if let Some(files) = raw_input_files {
        for (fname, bytes) in files {
            fs::write(pending_job_dir.join(fname), bytes)
                .map_err(|e| format!("Failed to stage {fname} to Drive queue: {e}"))?;
        }
    } else {
        for inp in &job_req.inputs {
            let safe_fname = validate_safe_component(&inp.filename, "input filename")?;
            let src = local_job_dir.join(&safe_fname);
            if src.is_file() {
                fs::copy(&src, pending_job_dir.join(&safe_fname))
                    .map_err(|e| format!("Failed to stage {safe_fname} to Drive queue: {e}"))?;
            }
        }
    }
    // Atomic publish: write job.json.tmp first, then rename to job.json so Colab watcher never reads a partial file
    let tmp_job = pending_job_dir.join("job.json.tmp");
    let final_job = pending_job_dir.join("job.json");
    fs::write(&tmp_job, &job_req_bytes).map_err(|e| e.to_string())?;
    fs::rename(&tmp_job, &final_job).map_err(|e| e.to_string())?;

    Ok(json!({
        "transport": "drive_queue",
        "status": "queued_on_drive",
        "drive_pending_dir": pending_job_dir,
    }))
}

pub(super) fn submit_colab_job(
    mcp: Option<&StandaloneSynthMcp>,
    arg: ColabArg,
) -> Result<Value, String> {
    let staged = staging::prepare_staged_colab_job(mcp, &arg, None)?;
    let cfg = load_colab_config();
    let requested_transport = arg
        .transport
        .as_deref()
        .unwrap_or(&cfg.transport)
        .to_ascii_lowercase();
    let endpoint = arg.endpoint_url.as_deref().or(cfg.endpoint_url.as_deref());
    let drive_dir = arg
        .drive_queue_dir
        .as_deref()
        .or(cfg.drive_queue_dir.as_deref());

    let dispatch_res = dispatch_staged_job_to_worker(
        &staged.job_req,
        &staged.local_job_dir,
        Some(&staged.raw_input_files),
        &requested_transport,
        endpoint,
        drive_dir,
    )?;

    let mut receipt = json!({
        "schema": "synth.colab-submit-receipt/v1",
        "wave_protocol": staged.job_req.schema,
        "status": dispatch_res.get("status").and_then(Value::as_str).unwrap_or("submitted"),
        "transport": dispatch_res.get("transport").and_then(Value::as_str).unwrap_or("http"),
        "job_id": staged.job_req.job_id,
        "routine": staged.job_req.routine,
        "hardware_profile": staged.hardware_profile,
        "wave_preset": arg.wave_preset,
        "routing_decision": staged.routing_decision,
        "chain_of_title": staged.chain_of_title,
        "local_staging_dir": staged.local_job_dir,
    });
    if let Some(obj) = receipt.as_object_mut() {
        if let Some(rr) = dispatch_res.get("remote_response") {
            obj.insert("remote_response".into(), rr.clone());
        }
        if let Some(dp) = dispatch_res.get("drive_pending_dir") {
            obj.insert("drive_pending_dir".into(), dp.clone());
        }
    }
    Ok(receipt)
}
