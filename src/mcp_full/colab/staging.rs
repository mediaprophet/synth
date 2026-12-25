// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    colab_inbox_root, enforce_biosphere_gate_for_routine, is_3d_routine, is_v2_wave,
    load_colab_config, now_secs, recommended_profile_for_routine,
    staging_params::{
        stage_3d_inputs_and_params, stage_ontology_inputs_and_params, stage_wave_inputs_and_params,
    },
    validate_pre_flight_chain_of_title, validate_routine_against_hardware_profile,
    validate_safe_component, ChainOfTitleDecision, ColabArg, ColabConversionContext,
    ColabGpuRequirement, ColabHardwareProfile, ColabInputDescriptor, ColabJobRequest,
    HardwareRoutingDecision, COLAB_JOB_REQUEST_SCHEMA, COLAB_WAVE_SCHEMA_V2, COLAB_WAVE_STAGES,
};
use crate::mcp_full::StandaloneSynthMcp;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;

pub(super) struct StagedColabJob {
    pub(super) job_req: ColabJobRequest,
    pub(super) local_job_dir: PathBuf,
    pub(super) raw_input_files: Vec<(String, Vec<u8>)>,
    pub(super) hardware_profile: ColabHardwareProfile,
    pub(super) routing_decision: HardwareRoutingDecision,
    pub(super) chain_of_title: ChainOfTitleDecision,
}

pub(super) fn prepare_staged_colab_job(
    mcp: Option<&StandaloneSynthMcp>,
    arg: &ColabArg,
    gpu_requirement: Option<&ColabGpuRequirement>,
) -> Result<StagedColabJob, String> {
    let routine = arg
        .routine
        .as_deref()
        .ok_or("submit/schedule requires routine (v1: trellis2_image_to_3d | trellis2_multiview_to_3d | hunyuan3d_shape_and_pbr | partcrafter_decompose_3d | unirig_auto_skeleton | ontology_compile_q42; or v2 wave: domain_3d_master_wave | ontology_factory_wave | multiscale_sim_bake_wave | model_vault_p64_wave)")?
        .trim()
        .to_ascii_lowercase();

    if !is_3d_routine(&routine) && routine != "ontology_compile_q42" && !is_v2_wave(&routine) {
        return Err(format!(
            "Unsupported routine `{routine}`; supported v1 routines: trellis2_image_to_3d, trellis2_multiview_to_3d, hunyuan3d_shape_and_pbr, partcrafter_decompose_3d, unirig_auto_skeleton, ontology_compile_q42; supported v2 waves: domain_3d_master_wave, ontology_factory_wave, multiscale_sim_bake_wave, model_vault_p64_wave"
        ));
    }

    let hardware_profile = if let Some(raw_prof) = arg.hardware_profile.as_deref() {
        ColabHardwareProfile::parse(raw_prof)?
    } else {
        recommended_profile_for_routine(
            &routine,
            arg.strata_layer.as_deref(),
            arg.execution_engine.as_deref(),
        )
    };

    let routing_probe_params = json!({
        "require_vulkan_ray_query": arg.require_vulkan_ray_query.unwrap_or(false),
        "require_nvdiffrast": arg.require_nvdiffrast.unwrap_or(false),
        "require_ovoxel": arg.require_ovoxel.unwrap_or(false),
        "require_cuda": arg.require_cuda.unwrap_or(false),
        "execution_engine": arg.execution_engine,
        "strata_layer": arg.strata_layer,
    });
    let routing_decision = validate_routine_against_hardware_profile(
        &routine,
        hardware_profile,
        Some(&routing_probe_params),
    )?;

    let evidence_sha = enforce_biosphere_gate_for_routine(
        mcp,
        &routine,
        arg.domain.as_deref(),
        arg.taxon.as_deref(),
        arg.fiction,
        arg.evidence_q42.as_deref(),
    )?;

    let wave_stages: Option<Vec<String>> = if is_v2_wave(&routine) {
        if let Some(ref custom_stages) = arg.wave_stages {
            for st in custom_stages {
                if !COLAB_WAVE_STAGES.contains(&st.as_str()) {
                    return Err(format!("Invalid synth.colab-wave/v2 stage `{st}`"));
                }
            }
            Some(custom_stages.clone())
        } else {
            Some(COLAB_WAVE_STAGES.iter().map(|s| (*s).to_owned()).collect())
        }
    } else {
        None
    };

    let auto_convert_default = arg.auto_convert_10d.unwrap_or(true);
    let require_explicit_license =
        (is_3d_routine(&routine) || routine == "domain_3d_master_wave") && auto_convert_default;
    let chain_of_title = validate_pre_flight_chain_of_title(
        arg.spdx_license.as_deref(),
        arg.attribution_notice.as_deref(),
        arg.origin_uri.as_deref().or(arg.source_url.as_deref()),
        arg.domain.as_deref(),
        arg.wave_preset.as_deref(),
        require_explicit_license,
    )?;

    let cfg = load_colab_config();
    let ts = now_secs();
    let mut seed_hasher = Sha256::new();
    seed_hasher.update(routine.as_bytes());
    seed_hasher.update(ts.to_le_bytes());
    seed_hasher.update(std::process::id().to_le_bytes());
    let short_hash = &format!("{:x}", seed_hasher.finalize())[..8];
    let job_id = if let Some(custom_id) = arg.job_id.as_deref() {
        validate_safe_component(custom_id, "job_id")?
    } else {
        format!("colab-{ts}-{short_hash}")
    };

    let mut inputs: Vec<ColabInputDescriptor> = Vec::new();
    let mut raw_input_files: Vec<(String, Vec<u8>)> = Vec::new();
    let params: Value;
    let mut conversion_context: Option<ColabConversionContext> = None;

    if is_3d_routine(&routine) || routine == "domain_3d_master_wave" {
        (params, conversion_context) = stage_3d_inputs_and_params(
            mcp,
            arg,
            &routine,
            &job_id,
            auto_convert_default,
            evidence_sha,
            hardware_profile,
            &mut inputs,
            &mut raw_input_files,
        )?;
    } else if matches!(routine.as_str(), "ontology_compile_q42" | "ontology_factory_wave") {
        params = stage_ontology_inputs_and_params(
            mcp,
            arg,
            &routine,
            &chain_of_title,
            &mut inputs,
            &mut raw_input_files,
        )?;
    } else {
        params = stage_wave_inputs_and_params(
            mcp,
            arg,
            hardware_profile,
            &chain_of_title,
            &mut inputs,
            &mut raw_input_files,
        )?;
    }

    let mut params = params;
    if let (Some(req_gpu), Some(obj)) = (gpu_requirement, params.as_object_mut()) {
        obj.insert(
            "gpu_requirement".into(),
            serde_json::to_value(req_gpu).unwrap_or(Value::Null),
        );
    }

    let job_req = ColabJobRequest {
        schema: if is_v2_wave(&routine) {
            COLAB_WAVE_SCHEMA_V2.into()
        } else {
            COLAB_JOB_REQUEST_SCHEMA.into()
        },
        job_id: job_id.clone(),
        routine: routine.clone(),
        created_at_epoch_s: ts,
        steward_did: "did:q42:person:timothy-charles-holborn".into(),
        idle_timeout_minutes: arg.idle_timeout_minutes.unwrap_or(cfg.idle_timeout_minutes),
        hardware_profile: Some(hardware_profile),
        wave_preset: arg.wave_preset.clone(),
        wave_stages,
        inputs,
        params,
        conversion_context,
    };

    // Persist local job manifest in `.synth/inbox/colab/{job_id}/job.json`
    let local_job_dir = colab_inbox_root()?.join(&job_id);
    fs::create_dir_all(&local_job_dir).map_err(|e| format!("create job dir: {e}"))?;
    let job_req_bytes = serde_json::to_vec_pretty(&job_req).map_err(|e| e.to_string())?;
    fs::write(local_job_dir.join("job.json"), &job_req_bytes).map_err(|e| e.to_string())?;
    for (fname, bytes) in &raw_input_files {
        fs::write(local_job_dir.join(fname), bytes).map_err(|e| e.to_string())?;
    }

    Ok(StagedColabJob {
        job_req,
        local_job_dir,
        raw_input_files,
        hardware_profile,
        routing_decision,
        chain_of_title,
    })
}
