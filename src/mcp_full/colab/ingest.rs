// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    colab_inbox_root, ingest_3d, is_3d_routine, load_colab_config, now_secs,
    resolve_colab_api_token, sha256_hex, validate_mechanical_gate_report,
    validate_safe_component, validate_worker_endpoint_url, ColabArg, ColabJobReceipt,
    ColabJobRequest, ColabOutputDescriptor, MAX_ARTIFACT_BYTES,
};
use crate::mcp_full::StandaloneSynthMcp;
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Download/copy completed artifacts from HTTP or Drive Queue into `.synth/inbox/colab/{job_id}/`,
/// verify all SHA-256 digests and size limits, and execute native Synth post-processing:
///   - `trellis2_*`: runs `convert_3d_with_provenance` -> Holographic `.10d` v2 (`HOLO` `0x0306`) + `.ovoxel.json` + `.synth/changelog.json`
///   - `ontology_compile_q42`: verifies `.q42` (or multi-shard volume set via `verify_volume_set_from_root`) and installs into `SYNTH_OUTPUT_ROOT`.
pub(super) fn ingest_colab_job(
    mcp: Option<&StandaloneSynthMcp>,
    arg: ColabArg,
) -> Result<Value, String> {
    let raw_id = arg.job_id.as_deref().ok_or("ingest requires job_id")?;
    let job_id = validate_safe_component(raw_id, "job_id")?;
    let cfg = load_colab_config();
    let local_job_dir = colab_inbox_root()?.join(&job_id);
    fs::create_dir_all(&local_job_dir).map_err(|e| e.to_string())?;

    // Load original job.json if available
    let stored_req: Option<ColabJobRequest> = fs::read(local_job_dir.join("job.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());

    let drive_dir = arg
        .drive_queue_dir
        .as_deref()
        .or(cfg.drive_queue_dir.as_deref());
    let endpoint = arg.endpoint_url.as_deref().or(cfg.endpoint_url.as_deref());

    // Resolve receipt.json from local staging, Drive Queue, or HTTP
    let receipt: ColabJobReceipt = if local_job_dir.join("receipt.json").is_file() {
        let bytes = fs::read(local_job_dir.join("receipt.json")).map_err(|e| e.to_string())?;
        serde_json::from_slice(&bytes).map_err(|e| format!("Invalid local receipt.json: {e}"))?
    } else if let Some(dq_root) = drive_dir.filter(|d| {
        Path::new(d)
            .join("queue")
            .join("completed")
            .join(&job_id)
            .join("receipt.json")
            .is_file()
    }) {
        let completed_dir = Path::new(dq_root)
            .join("queue")
            .join("completed")
            .join(&job_id);
        let bytes = fs::read(completed_dir.join("receipt.json")).map_err(|e| e.to_string())?;
        let rec: ColabJobReceipt =
            serde_json::from_slice(&bytes).map_err(|e| format!("Invalid Drive receipt.json: {e}"))?;
        // Copy all outputs from completed_dir into local_job_dir with strict filename validation
        for out_desc in &rec.outputs {
            let safe_fname = validate_safe_component(&out_desc.filename, "output filename")?;
            if out_desc.bytes > MAX_ARTIFACT_BYTES {
                return Err(format!(
                    "Output artifact `{safe_fname}` exceeds maximum allowed size ({MAX_ARTIFACT_BYTES} bytes)"
                ));
            }
            let src_file = completed_dir.join(&safe_fname);
            let meta = fs::metadata(&src_file)
                .map_err(|e| format!("Missing completed artifact `{safe_fname}` in Drive queue: {e}"))?;
            if meta.len() > MAX_ARTIFACT_BYTES {
                return Err(format!("Artifact `{safe_fname}` on disk exceeds budget"));
            }
            let data = fs::read(&src_file).map_err(|e| e.to_string())?;
            let actual_sha = sha256_hex(&data);
            if !actual_sha.eq_ignore_ascii_case(&out_desc.sha256) {
                return Err(format!(
                    "SHA-256 mismatch on Drive artifact `{safe_fname}`: expected {}, got {actual_sha}",
                    out_desc.sha256
                ));
            }
            fs::write(local_job_dir.join(&safe_fname), &data).map_err(|e| e.to_string())?;
        }
        fs::write(local_job_dir.join("receipt.json"), &bytes).map_err(|e| e.to_string())?;
        rec
    } else if let Some(raw_url) = endpoint {
        let base_url = validate_worker_endpoint_url(raw_url)?;
        let status_url = format!("{base_url}/jobs/{job_id}");
        let pq_status_agent = crate::pq_tls::agent(
            Duration::from_secs(30),
            5,
            "Webizen-AI-Synth/0.1 (+https://github.com/mediaprophet/synth)",
        );
        let mut req = pq_status_agent.get(&status_url);
        if let Some(tok) = resolve_colab_api_token() {
            req = req.set("Authorization", &format!("Bearer {tok}"));
        }
        let resp = req
            .call()
            .map_err(|_| "Failed to fetch job receipt from Colab HTTP endpoint".to_owned())?;
        let text = resp
            .into_string()
            .map_err(|e| format!("Failed reading receipt from Colab endpoint: {e}"))?;
        let rec: ColabJobReceipt = serde_json::from_str(&text)
            .map_err(|e| format!("Invalid receipt JSON from Colab endpoint: {e}"))?;
        if rec.status == "completed" {
            for out_desc in &rec.outputs {
                let safe_fname = validate_safe_component(&out_desc.filename, "output filename")?;
                if out_desc.bytes > MAX_ARTIFACT_BYTES {
                    return Err(format!("Remote artifact `{safe_fname}` exceeds budget"));
                }
                let art_url = format!("{base_url}/jobs/{job_id}/artifacts/{safe_fname}");
                let pq_art_agent = crate::pq_tls::agent(
                    Duration::from_secs(120),
                    5,
                    "Webizen-AI-Synth/0.1 (+https://github.com/mediaprophet/synth)",
                );
                let mut art_req = pq_art_agent.get(&art_url);
                if let Some(tok) = resolve_colab_api_token() {
                    art_req = art_req.set("Authorization", &format!("Bearer {tok}"));
                }
                let art_resp = art_req
                    .call()
                    .map_err(|_| format!("Failed to download artifact `{safe_fname}` from Colab endpoint"))?;
                let mut data = Vec::new();
                art_resp
                    .into_reader()
                    .take(MAX_ARTIFACT_BYTES + 1)
                    .read_to_end(&mut data)
                    .map_err(|e| format!("Failed reading artifact `{safe_fname}`: {e}"))?;
                if data.len() as u64 > MAX_ARTIFACT_BYTES {
                    return Err(format!("Artifact `{safe_fname}` exceeded {MAX_ARTIFACT_BYTES} bytes"));
                }
                let actual_sha = sha256_hex(&data);
                if !actual_sha.eq_ignore_ascii_case(&out_desc.sha256) {
                    return Err(format!(
                        "SHA-256 mismatch on downloaded artifact `{safe_fname}`: expected {}, got {actual_sha}",
                        out_desc.sha256
                    ));
                }
                fs::write(local_job_dir.join(&safe_fname), &data).map_err(|e| e.to_string())?;
            }
            let rec_bytes = serde_json::to_vec_pretty(&rec).map_err(|e| e.to_string())?;
            fs::write(local_job_dir.join("receipt.json"), &rec_bytes).map_err(|e| e.to_string())?;
        }
        rec
    } else {
        return Err(format!(
            "No completed receipt found for job `{job_id}` in local staging, Drive queue, or HTTP endpoint"
        ));
    };

    if receipt.status != "completed" {
        return Err(format!(
            "Job `{job_id}` is not completed (current status: `{}`, error: {:?})",
            receipt.status, receipt.error
        ));
    }

    // Verify all declared outputs in local_job_dir
    for out_desc in &receipt.outputs {
        let safe_fname = validate_safe_component(&out_desc.filename, "output filename")?;
        let local_file = local_job_dir.join(&safe_fname);
        let data = fs::read(&local_file)
            .map_err(|e| format!("Missing staged artifact `{safe_fname}`: {e}"))?;
        let actual_sha = sha256_hex(&data);
        if !actual_sha.eq_ignore_ascii_case(&out_desc.sha256) {
            return Err(format!(
                "SHA-256 integrity failure on staged artifact `{safe_fname}`: expected {}, got {actual_sha}",
                out_desc.sha256
            ));
        }
    }

    // CE-WP-4 Fail-closed Mechanical Gatekeeper verification before admission/conversion
    if let Some(ref gate) = receipt.mechanical_gate {
        validate_mechanical_gate_report(&receipt.routine, receipt.hardware_profile, gate)?;
    }

    // CE-WP-2 Sanctuary Staging Quarantine (`collect != activate`)
    let mut quarantine_meta = json!({
        "schema": "synth.colab-sanctuary-quarantine/v1",
        "job_id": job_id,
        "quarantine_state": "collected_staged_quarantine",
        "collect_not_activate": true,
        "sanctuary_uri": format!("sanctuary://qap/staging/collected/colab/{job_id}"),
        "staging_dir": local_job_dir,
        "staged_at_epoch_s": now_secs(),
        "promoted_at_epoch_s": Value::Null,
        "gate_present": receipt.mechanical_gate.is_some(),
        "gate_verified": receipt.mechanical_gate.is_some(),
        "promotion_action": "promote_staged",
    });
    let quarantine_path = local_job_dir.join("quarantine-state.json");
    fs::write(
        &quarantine_path,
        serde_json::to_vec_pretty(&quarantine_meta).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Failed to persist quarantine-state.json: {e}"))?;

    // Route post-processing by routine / v2 wave
    if is_3d_routine(&receipt.routine) || receipt.routine == "domain_3d_master_wave" {
        return ingest_3d::ingest_trellis2_3d_outputs(
            mcp,
            &job_id,
            &local_job_dir,
            &receipt,
            stored_req.as_ref(),
            &arg,
            &mut quarantine_meta,
        );
    } else if matches!(
        receipt.routine.as_str(),
        "ontology_compile_q42" | "ontology_factory_wave"
    ) {
        return ingest_ontology_q42_outputs(
            mcp,
            &job_id,
            &local_job_dir,
            &receipt,
            stored_req.as_ref(),
            &arg,
            &quarantine_meta,
        );
    }

    Ok(json!({
        "schema": "synth.colab-ingest-receipt/v1",
        "status": "ingested_staged_quarantine",
        "quarantine_state": "collected_staged_quarantine",
        "sanctuary_quarantine": quarantine_meta,
        "job_id": job_id,
        "routine": receipt.routine,
        "hardware_profile": receipt.hardware_profile,
        "mechanical_gate": receipt.mechanical_gate,
        "stage_checkpoints": receipt.stage_checkpoints,
        "local_staging_dir": local_job_dir,
        "receipt": receipt,
    }))
}

fn ingest_ontology_q42_outputs(
    mcp: Option<&StandaloneSynthMcp>,
    job_id: &str,
    local_job_dir: &Path,
    receipt: &ColabJobReceipt,
    stored_req: Option<&ColabJobRequest>,
    arg: &ColabArg,
    quarantine_meta: &Value,
) -> Result<Value, String> {
    let q42_outputs: Vec<&ColabOutputDescriptor> = receipt
        .outputs
        .iter()
        .filter(|o| o.filename.ends_with(".q42"))
        .collect();
    if q42_outputs.is_empty() {
        return Err(format!(
            "Completed {} receipt contains no .q42 output files",
            receipt.routine
        ));
    }

    // Verify Q42\0 magic header on every .q42 shard/file
    for q_out in &q42_outputs {
        let safe_name = validate_safe_component(&q_out.filename, "q42 filename")?;
        let p = local_job_dir.join(&safe_name);
        let bytes = fs::read(&p).map_err(|e| format!("Failed reading {safe_name}: {e}"))?;
        if bytes.len() < 64 || &bytes[0..4] != b"Q42\x00" {
            return Err(format!("Staged file `{safe_name}` is not a valid Q42 volume (missing Q42\\0 magic)"));
        }
    }

    // If a multi-segment root volume (`*-root.q42`) is present, verify the volume shard set
    let mut volume_set_verified = false;
    if let Some(root_desc) = q42_outputs.iter().find(|o| o.filename.ends_with("-root.q42")) {
        let root_path = local_job_dir.join(&root_desc.filename);
        let report = qualia_core_db::q42::q42_volume::verify_volume_set_from_root(
            &root_path,
            qualia_core_db::q42::q42_volume::VerifyLevel::Full,
        )
        .map_err(|e| format!("Multi-shard Q42 volume set verification failed: {e}"))?;
        if report.overall != qualia_core_db::q42::q42_volume::CheckStatus::Pass {
            return Err(format!(
                "Multi-shard Q42 volume set verification did not pass: {:?}",
                report.overall
            ));
        }
        volume_set_verified = true;
    }

    // Copy verified .q42 files (and any companion _refs.ttl, _shapes.shacl.ttl, _rules.n3) into SYNTH_OUTPUT_ROOT
    let out_root: PathBuf = if let Some(server) = mcp {
        if let Some(out) = &server.output_root {
            out.destination_with_ext("colab-probe.q42", ".q42", "probe")
                .ok()
                .and_then(|p| p.parent().map(Path::to_path_buf))
                .unwrap_or_else(|| local_job_dir.to_path_buf())
        } else {
            local_job_dir.to_path_buf()
        }
    } else if let Some(root) = crate::operator::workspace::effective_output_root() {
        root
    } else {
        local_job_dir.to_path_buf()
    };

    let mut installed_files = Vec::new();
    for out_desc in &receipt.outputs {
        let safe_name = validate_safe_component(&out_desc.filename, "output filename")?;
        let src_p = local_job_dir.join(&safe_name);
        let dest_p = out_root.join(&safe_name);
        if src_p != dest_p {
            if dest_p.exists() {
                return Err(format!(
                    "Create-only destination already exists in SYNTH_OUTPUT_ROOT: {}",
                    dest_p.display()
                ));
            }
            fs::copy(&src_p, &dest_p)
                .map_err(|e| format!("Failed copying {safe_name} to SYNTH_OUTPUT_ROOT: {e}"))?;
        }
        installed_files.push(dest_p);
    }

    let ingest_graph = arg
        .ingest_to_graph
        .or_else(|| {
            stored_req
                .and_then(|r| r.params.get("ingest_to_graph"))
                .and_then(Value::as_bool)
        })
        .unwrap_or(false);

    if ingest_graph {
        for p in &installed_files {
            if p.extension().and_then(|s| s.to_str()) == Some("q42") {
                let quins = qualia_core_db::ontology_loader::load_q42_file(p);
                qualia_core_db::daemon_graph::extend_with_ontology_quins_slice(&quins);
            }
        }
    }

    Ok(json!({
        "schema": "synth.colab-ingest-receipt/v1",
        "status": "verified_q42",
        "quarantine_state": "collected_staged_quarantine",
        "sanctuary_quarantine": quarantine_meta,
        "job_id": job_id,
        "routine": receipt.routine,
        "hardware_profile": receipt.hardware_profile,
        "multi_shard_volume_set_verified": volume_set_verified,
        "ingested_to_graph": ingest_graph,
        "installed_files": installed_files,
        "colab_hardware": receipt.colab_hardware,
        "timing": receipt.timing,
        "mechanical_gate": receipt.mechanical_gate,
        "stage_checkpoints": receipt.stage_checkpoints,
    }))
}
