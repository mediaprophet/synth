// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    enforce_biosphere_gate_for_routine, model_metadata_for_routine, validate_safe_component,
    ColabArg, ColabJobReceipt, ColabJobRequest,
};
use crate::changelog_licensing::{
    HarnessEnvironmentRecord, HumanActorRecord, RevisionEconomicsTelemetry, SoftwareAgentRecord,
};
use crate::mcp_full::StandaloneSynthMcp;
use crate::model_validation::{convert_3d_with_provenance, Convert3dProvenanceOverrides};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub(super) fn ingest_trellis2_3d_outputs(
    mcp: Option<&StandaloneSynthMcp>,
    job_id: &str,
    local_job_dir: &Path,
    receipt: &ColabJobReceipt,
    stored_req: Option<&ColabJobRequest>,
    arg: &ColabArg,
    quarantine_meta: &mut Value,
) -> Result<Value, String> {
    let ctx = stored_req.and_then(|r| r.conversion_context.as_ref());
    let domain = arg
        .domain
        .as_deref()
        .or_else(|| ctx.and_then(|c| c.domain.as_deref()));
    let taxon = arg
        .taxon
        .as_deref()
        .or_else(|| ctx.and_then(|c| c.taxon.as_deref()));
    let fiction = arg.fiction.or_else(|| ctx.and_then(|c| c.fiction));
    let evidence_q42 = arg
        .evidence_q42
        .as_deref()
        .or_else(|| ctx.and_then(|c| c.evidence_q42.as_deref()));

    // Re-enforce biosphere evidence gate at ingest time before running 3D conversion
    let evidence_sha = enforce_biosphere_gate_for_routine(
        mcp,
        &receipt.routine,
        domain,
        taxon,
        fiction,
        evidence_q42,
    )?
    .or_else(|| ctx.and_then(|c| c.evidence_q42_sha256.clone()));

    let glb_desc = receipt
        .outputs
        .iter()
        .find(|o| o.filename.ends_with(".glb") || o.role == "mesh_glb");

    // Load optional .ovoxel.json sidecar (containing M64HoloRecord clusters + VOX0 DAG nodes)
    let ovoxel_json: Option<Value> = receipt
        .outputs
        .iter()
        .find(|o| o.filename.ends_with(".ovoxel.json") || o.role == "ovoxel_sidecar")
        .and_then(|desc| validate_safe_component(&desc.filename, "ovoxel filename").ok())
        .and_then(|fname| fs::read(local_job_dir.join(fname)).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .or_else(|| receipt.ovoxel_summary.clone());

    let auto_convert = arg
        .auto_convert_10d
        .or_else(|| ctx.map(|c| c.auto_convert_10d))
        .unwrap_or(true);

    if !auto_convert || (glb_desc.is_none() && receipt.routine == "domain_3d_master_wave") {
        let glb_path = glb_desc
            .and_then(|d| validate_safe_component(&d.filename, "glb filename").ok())
            .map(|n| local_job_dir.join(n));
        if let Some(pre_sealed_10d) = receipt
            .outputs
            .iter()
            .find(|o| o.filename.ends_with(".10d"))
            .and_then(|d| validate_safe_component(&d.filename, "10d filename").ok())
            .map(|n| local_job_dir.join(n))
        {
            if let Some(map) = quarantine_meta.as_object_mut() {
                map.insert(
                    "archetype_10d_path".into(),
                    json!(pre_sealed_10d.to_string_lossy()),
                );
            }
            let _ = fs::write(
                local_job_dir.join("quarantine-state.json"),
                serde_json::to_vec_pretty(quarantine_meta).unwrap_or_default(),
            );
        }
        return Ok(json!({
            "schema": "synth.colab-ingest-receipt/v1",
            "status": "staged_without_conversion",
            "quarantine_state": "collected_staged_quarantine",
            "sanctuary_quarantine": quarantine_meta,
            "job_id": job_id,
            "glb_path": glb_path,
            "ovoxel_present": ovoxel_json.is_some(),
            "mechanical_gate": receipt.mechanical_gate,
            "stage_checkpoints": receipt.stage_checkpoints,
            "receipt": receipt,
        }));
    }

    let glb_desc =
        glb_desc.ok_or("Completed 3D job receipt does not contain a .glb output")?;
    let safe_glb_name = validate_safe_component(&glb_desc.filename, "glb filename")?;
    let glb_path = local_job_dir.join(&safe_glb_name);

    // Resolve target out_dir: explicit out_dir, or domain-routed poiesis/<slug> / eco-intent/<slug>, or SYNTH_OUTPUT_ROOT/<job_id>-10d
    let target_out_dir: PathBuf = if let Some(explicit_out) = arg
        .out_dir
        .as_deref()
        .or_else(|| ctx.and_then(|c| c.out_dir.as_deref()))
    {
        if explicit_out.contains("..") {
            return Err("out_dir must not contain '..'".into());
        }
        PathBuf::from(explicit_out)
    } else if let Some(slug_raw) = arg
        .slug
        .as_deref()
        .or_else(|| ctx.and_then(|c| c.slug.as_deref()))
    {
        let safe_slug = validate_safe_component(slug_raw, "slug")?;
        let base_repo = if domain == Some("biosphere") {
            r"C:\github\eco-intent"
        } else {
            r"C:\github\poiesis"
        };
        Path::new(base_repo).join(&safe_slug).join(job_id)
    } else {
        let out_root = crate::operator::workspace::effective_output_root()
            .unwrap_or_else(|| PathBuf::from(r"C:\github\synth\production"));
        out_root.join("colab").join(format!("{job_id}-10d"))
    };

    let spdx = arg
        .spdx_license
        .as_deref()
        .or_else(|| ctx.map(|c| c.spdx_license.as_str()))
        .ok_or("spdx_license is required for 3D conversion")?;
    let creator = arg
        .creator
        .as_deref()
        .or_else(|| ctx.map(|c| c.creator.as_str()))
        .unwrap_or("Timothy Charles Holborn");
    let attribution = arg
        .attribution_notice
        .as_deref()
        .or_else(|| ctx.map(|c| c.attribution_notice.as_str()))
        .ok_or("attribution_notice is required for 3D conversion")?;
    let asset_uri = arg
        .asset_uri
        .as_deref()
        .or_else(|| ctx.map(|c| c.asset_uri.as_str()))
        .unwrap_or("urn:qualia:colab:asset");
    let domain_id = arg
        .domain_id
        .or_else(|| ctx.map(|c| c.domain_id))
        .unwrap_or(1);

    let gpu_label = if receipt.colab_hardware.gpu_name.is_empty() {
        "Google Colab Ultra GPU".to_owned()
    } else {
        format!(
            "colab-ultra:{} ({} MiB VRAM, CUDA {})",
            receipt.colab_hardware.gpu_name,
            receipt.colab_hardware.vram_total_mib,
            receipt.colab_hardware.cuda_version
        )
    };

    let (default_agent_id, default_model_name, default_model_ver) =
        model_metadata_for_routine(&receipt.routine);
    let agent_id = receipt
        .model_provenance
        .get("model_id")
        .and_then(Value::as_str)
        .unwrap_or(default_agent_id);
    let measured_energy_joules = receipt
        .mechanical_gate
        .as_ref()
        .and_then(|g| g.nvml_measured_joules)
        .or(receipt.timing.estimated_energy_joules);
    let quality_profile = arg
        .quality_profile
        .as_deref()
        .or_else(|| {
            stored_req
                .and_then(|r| r.params.get("quality_profile"))
                .and_then(Value::as_str)
        })
        .unwrap_or("production16")
        .to_owned();

    let overrides = Convert3dProvenanceOverrides {
        human_actor: Some(HumanActorRecord {
            did: "did:q42:person:timothy-charles-holborn".into(),
            display_name: creator.to_owned(),
            role: "Steward".into(),
            organization: Some("Webizen / Qualia".into()),
            jurisdiction: Some("AU".into()),
            work_status: "SelfFunded".into(),
        }),
        software_agent: Some(SoftwareAgentRecord {
            agent_id: agent_id.to_owned(),
            model_name: default_model_name.into(),
            model_version: Some(default_model_ver.into()),
            role: "conversion".into(),
            within_validated_scope: true,
        }),
        harness: Some(HarnessEnvironmentRecord {
            harness_name: "Webizen AI Synth Colab Ultra Burst Worker".into(),
            synth_version: crate::agent_index::RELEASE_VERSION.into(),
            synth_binary_sha256: None,
            gpu_backend: gpu_label,
            quality_profile: quality_profile.clone(),
        }),
        economics: Some(RevisionEconomicsTelemetry {
            currency: "AUD".into(),
            work_status: "SelfFunded".into(),
            local_inference: false,
            wall_time_ms: receipt.timing.wall_time_ms,
            peak_ram_bytes: receipt
                .colab_hardware
                .vram_peak_mib
                .max(receipt.colab_hardware.system_ram_peak_mib)
                * 1024
                * 1024,
            estimated_energy_joules: measured_energy_joules,
            ..Default::default()
        }),
        epistemic_horizon_q42_sha256: evidence_sha,
        ovoxel_sidecar_json: ovoxel_json,
        summary_override: Some(format!(
            "Colab Ultra {} ({agent_id}) generation & Holographic .10d v2 conversion (job {job_id}) under license {spdx}",
            receipt.routine
        )),
    };

    let convert_args = json!({
        "source_path": glb_path.to_string_lossy(),
        "out_dir": target_out_dir.to_string_lossy(),
        "format": "glb",
        "asset_uri": asset_uri,
        "domain_id": domain_id,
        "quality_profile": quality_profile,
        "spdx_license": spdx,
        "creator": creator,
        "attribution_notice": attribution,
        "origin_uri": arg.origin_uri.as_deref().or_else(|| ctx.and_then(|c| c.origin_uri.as_deref())),
        "embed_full_source_bytes": arg.embed_full_source_bytes.or_else(|| ctx.map(|c| c.embed_full_source_bytes)).unwrap_or(false),
    });

    let convert_receipt = convert_3d_with_provenance(convert_args, overrides)?;

    if let Some(map) = quarantine_meta.as_object_mut() {
        map.insert(
            "archetype_10d_path".into(),
            convert_receipt["archetype_10d_path"].clone(),
        );
        map.insert(
            "converted_target_dir".into(),
            json!(target_out_dir.to_string_lossy()),
        );
    }
    let _ = fs::write(
        local_job_dir.join("quarantine-state.json"),
        serde_json::to_vec_pretty(quarantine_meta).unwrap_or_default(),
    );

    Ok(json!({
        "schema": "synth.colab-ingest-receipt/v1",
        "status": "converted_10d_v2",
        "quarantine_state": "collected_staged_quarantine",
        "sanctuary_quarantine": quarantine_meta,
        "job_id": job_id,
        "routine": receipt.routine,
        "hardware_profile": receipt.hardware_profile,
        "colab_hardware": receipt.colab_hardware,
        "timing": receipt.timing,
        "mechanical_gate": receipt.mechanical_gate,
        "stage_checkpoints": receipt.stage_checkpoints,
        "convert_3d_receipt": convert_receipt,
    }))
}
