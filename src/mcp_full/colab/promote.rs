// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    colab_inbox_root, now_secs, sha256_hex, validate_mechanical_gate_report,
    validate_safe_component, ColabArg, ColabJobReceipt,
};
use crate::mcp_full::StandaloneSynthMcp;
use serde_json::{json, Value};
use std::fs;

/// Sanctuary Staging Quarantine promotion gate (`collect != activate`):
/// transitions a staged Colab job from `collected_staged_quarantine` to `promoted_activated`
/// ONLY after verifying that a complete `ColabMechanicalGateReport` passed all gates,
/// artifact SHA-256 digests match, and any converted `.10d` passes whole-file CRC-32C.
pub(super) fn promote_staged_colab_job(
    _mcp: Option<&StandaloneSynthMcp>,
    arg: ColabArg,
) -> Result<Value, String> {
    let raw_id = arg.job_id.as_deref().ok_or("promote_staged requires job_id")?;
    let job_id = validate_safe_component(raw_id, "job_id")?;
    let local_job_dir = colab_inbox_root()?.join(&job_id);
    let quarantine_path = local_job_dir.join("quarantine-state.json");
    if !quarantine_path.is_file() {
        return Err(format!(
            "Job `{job_id}` has not been ingested into Sanctuary Staging Quarantine yet (missing quarantine-state.json); run `ingest` first"
        ));
    }

    let receipt_bytes = fs::read(local_job_dir.join("receipt.json"))
        .map_err(|e| format!("Missing staged receipt.json for `{job_id}`: {e}"))?;
    let receipt: ColabJobReceipt = serde_json::from_slice(&receipt_bytes)
        .map_err(|e| format!("Invalid staged receipt.json: {e}"))?;
    if receipt.status != "completed" {
        return Err(format!(
            "Cannot promote staged job `{job_id}`: status is `{}` (expected `completed`)",
            receipt.status
        ));
    }

    let gate = receipt.mechanical_gate.as_ref().ok_or_else(|| {
        format!(
            "Cannot promote staged job `{job_id}`: verified ColabMechanicalGateReport is required before activation (`collect != activate`)"
        )
    })?;
    validate_mechanical_gate_report(&receipt.routine, receipt.hardware_profile, gate)?;

    for out_desc in &receipt.outputs {
        let safe_fname = validate_safe_component(&out_desc.filename, "output filename")?;
        let data = fs::read(local_job_dir.join(&safe_fname))
            .map_err(|e| format!("Missing staged output `{safe_fname}` during promotion: {e}"))?;
        let actual_sha = sha256_hex(&data);
        if !actual_sha.eq_ignore_ascii_case(&out_desc.sha256) {
            return Err(format!(
                "Promotion refused: SHA-256 mismatch on `{safe_fname}` (expected {}, got {actual_sha})",
                out_desc.sha256
            ));
        }
    }

    let mut q_state: Value = serde_json::from_slice(
        &fs::read(&quarantine_path).map_err(|e| format!("Failed reading quarantine-state.json: {e}"))?,
    )
    .map_err(|e| format!("Invalid quarantine-state.json: {e}"))?;

    // Publish-First Policy: default `advisory` mode emits structured completeness & HOLO reports
    // without blocking publish-as-is; strict fail-closed enforcement is opt-in via SYNTH_PLENUM_STRICT_GATES=1.
    let strict_plenum = std::env::var("SYNTH_PLENUM_STRICT_GATES")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let enforcement_mode = if strict_plenum { "strict" } else { "advisory" };
    let mut advisory_warnings: Vec<String> = Vec::new();

    let mut holo_0306_verified = false;
    if let Some(arch_path_str) = q_state.get("archetype_10d_path").and_then(Value::as_str) {
        let arch_bytes = fs::read(arch_path_str)
            .map_err(|e| format!("Promotion refused: missing converted .10d `{arch_path_str}`: {e}"))?;
        qualia_core_db::container_10d::integrity::check_whole_file_crc32c(&arch_bytes)
            .map_err(|e| format!("Promotion refused: converted .10d CRC-32C check failed: {e}"))?;
        let hdr = qualia_core_db::container_10d::header::Container10dHeader::parse(&arch_bytes)
            .map_err(|e| format!("Promotion refused: invalid .10d header: {e:?}"))?;
        let mut scratch = [qualia_core_db::container_10d::TypedFieldRecord::default(); 64];
        let mut fields = [qualia_core_db::container_10d::TypedFieldRecord::default(); 64];
        let (_, fcount) = qualia_core_db::container_10d::decode_container_manifold_identity(
            &arch_bytes,
            &hdr,
            &[],
            &mut scratch,
            &mut fields,
        )
        .map_err(|e| format!("Promotion refused: invalid .10d manifold identity: {e:?}"))?;
        let has_holo = fields[..fcount]
            .iter()
            .any(|f| f.kind == qualia_core_db::container_10d::FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE);
        if !has_holo {
            let msg = format!(
                "`{arch_path_str}` is triangle-only and missing HOLO 0x0306 phase-space section; run local upgrade_legacy_10d_to_holographic_v2 / convert_3d to upgrade"
            );
            if strict_plenum {
                return Err(format!("Promotion refused: {msg}"));
            }
            advisory_warnings.push(msg);
        } else {
            holo_0306_verified = true;
        }
    }

    // Evaluate Plenum 6-layer readiness sidecar when present (advisory by default; fail-closed in strict mode).
    let plenum_manifest_path = local_job_dir.join("plenum-manifest.json");
    let mut plenum_readiness_report: Option<Value> = None;
    if plenum_manifest_path.is_file() {
        let m_bytes = fs::read(&plenum_manifest_path)
            .map_err(|e| format!("Failed reading staged plenum-manifest.json: {e}"))?;
        let m_val: Value = serde_json::from_slice(&m_bytes)
            .map_err(|e| format!("Invalid staged plenum-manifest.json: {e}"))?;
        let report = crate::model_validation::evaluate_plenum_six_layer_readiness(&m_val);
        if report.get("promotion_gate").and_then(Value::as_str) != Some("PASS") {
            let msg = format!(
                "Plenum 6-layer asset readiness incomplete for `{job_id}` (score={}): {}",
                report["completeness_score_0_100"], report["layers"]
            );
            if strict_plenum {
                return Err(format!("Promotion refused: {msg}"));
            }
            advisory_warnings.push(msg);
        }
        plenum_readiness_report = Some(report);
    }

    let explicit_steward = arg
        .approved_by_did
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let (promotion_mode, human_review_status) = if explicit_steward.is_some() {
        ("steward_approved", "approved")
    } else if strict_plenum {
        ("automated_strict_gate", "unreviewed_publish_as_is")
    } else {
        ("publish_as_is_advisory", "unreviewed_publish_as_is")
    };

    if let Some(map) = q_state.as_object_mut() {
        map.insert("quarantine_state".into(), json!("promoted_activated"));
        map.insert("collect_not_activate".into(), json!(false));
        map.insert("promoted_at_epoch_s".into(), json!(now_secs()));
        map.insert("promotion_mode".into(), json!(promotion_mode));
        map.insert("enforcement_mode".into(), json!(enforcement_mode));
        map.insert("human_review_status".into(), json!(human_review_status));
        if let Some(did) = explicit_steward {
            map.insert("promoted_by_did".into(), json!(did));
        } else {
            map.insert("promoted_by_agent".into(), json!("synth-cli"));
        }
        map.insert("advisory_warnings".into(), json!(advisory_warnings));
        map.insert("gate_verified".into(), json!(true));
    }
    fs::write(
        &quarantine_path,
        serde_json::to_vec_pretty(&q_state).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Failed updating quarantine-state.json: {e}"))?;

    Ok(json!({
        "schema": "synth.colab-promote-receipt/v1",
        "status": "promoted_activated",
        "quarantine_state": "promoted_activated",
        "job_id": job_id,
        "routine": receipt.routine,
        "enforcement_mode": enforcement_mode,
        "promotion_mode": promotion_mode,
        "human_review_status": human_review_status,
        "mechanical_gate_verified": true,
        "holo_0306_verified": holo_0306_verified,
        "plenum_six_layer_readiness": plenum_readiness_report,
        "advisory_warnings": advisory_warnings,
        "nvml_measured_joules": gate.nvml_measured_joules,
        "sanctuary_quarantine": q_state,
    }))
}
