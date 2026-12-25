// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Google Colab Ultra Heavy-Compute Burst Extension for Webizen AI Synth (`synth_colab` / `synth colab`).
//!
//! Offloads heavy 24 GB–80 GB VRAM / 83 GB High-RAM routines (such as `microsoft/TRELLIS.2-4B`
//! image/multiview-to-3D O-Voxel + 4K PBR generation and massive OWL/RDF/BioPortal -> `.q42`
//! refactoring & volume compilation) to an authenticated Google Colab Ultra worker over:
//!   - Mode A (`transport = "http"`): HTTPS tunnel + Bearer token (`colab-ultra` bookmark/secret)
//!   - Mode B (`transport = "drive_queue"`): Local Google Drive sync folder queue with atomic
//!     `.tmp` -> `receipt.json` publishing.
//!
//! Upon ingestion, all canonical `.10d` v2 (`HOLO` `0x0306` + `VOX0` + `CBLD` + `PROV`),
//! `source-asset-licensing.n3`, `.synth/changelog.json`, and `.q42` volume verification are
//! executed strictly inside Synth's native Rust authority.

use crate::mcp_full::StandaloneSynthMcp;
use qualia_mcp::authoring::ToolError;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

mod catalog;
mod cli;
mod config;
mod ingest;
mod ingest_3d;
mod notebook;
mod poll;
mod promote;
mod routing;
mod schedule;
mod schedule_probe;
mod schema;
mod staging;
mod staging_params;
mod submit;
#[cfg(test)]
mod tests;
mod types;

pub use catalog::routines_catalog_json;
pub use cli::run_cli;
pub use config::{
    colab_inbox_root, load_colab_config, resolve_colab_api_token, save_colab_config,
    store_colab_bookmark_and_secret, validate_safe_component, validate_worker_endpoint_url,
};
pub use routing::{
    recommended_profile_for_routine, validate_mechanical_gate_report,
    validate_pre_flight_chain_of_title, validate_routine_against_hardware_profile,
    ChainOfTitleDecision, HardwareRoutingDecision,
};
pub use schedule::{schedules_summary, tick_scheduled_jobs_background};
pub use schedule_probe::{
    default_min_vram_gib_for_routine, evaluate_gpu_requirement, probe_colab_gpu_availability,
    ColabGpuRequirement, ColabProbeResult, ColabScheduledJob,
};
pub use schema::{
    colab_arg_schema_properties, load_and_verify_toolchain_pins,
    wellfair_human_anatomy_atlas_preset_json,
};
pub use types::{
    ColabArg, ColabConfig, ColabConversionContext, ColabHardwareProfile, ColabHardwareTelemetry,
    ColabInputDescriptor, ColabJobReceipt, ColabJobRequest, ColabMechanicalGateReport,
    ColabOutputDescriptor, ColabQecpVerificationSpec, ColabStageCheckpoint,
    ColabTimingTelemetry, ColabToolchainBinaryPin, ColabToolchainPins,
};

pub const COLAB_BOOKMARK_ID: &str = "colab-ultra";
pub const COLAB_TOKEN_ENV: &str = "SYNTH_COLAB_TOKEN";
pub const COLAB_JOB_REQUEST_SCHEMA: &str = "synth.colab-job-request/v1";
pub const COLAB_WAVE_SCHEMA_V2: &str = "synth.colab-wave/v2";
pub const COLAB_JOB_RECEIPT_SCHEMA: &str = "synth.colab-job-receipt/v1";
pub const COLAB_TOOLCHAIN_PINS_SCHEMA: &str = "synth.colab-toolchain-pins/v1";
pub const COLAB_SCHEDULES_SCHEMA: &str = "synth.colab-schedules/v1";
pub const COLAB_SCHEDULES_FILE: &str = "colab-schedules.json";
pub const COLAB_DEFAULT_RETRY_INTERVAL_MINUTES: u32 = 5;
pub const COLAB_HEARTBEAT_MAX_AGE_SECS: u64 = 180;
pub const COLAB_MAX_SCHEDULES: usize = 64;
pub const COLAB_TOOLCHAIN_CACHE_ROOT: &str = "/content/drive/MyDrive/Synth-Colab-Ultra/cache/bin/";
pub const COLAB_CONFIG_FILE: &str = "colab-config.json";
pub const PROLOG_SENTINEL_MAX_BYTES: u64 = 42 * 1024 * 1024; // 44_040_192 bytes
pub const WEBGL2_MAX_TEXTURE_UNITS: u32 = 14;
pub const RESIDENT_ASSET_ENTRY_GPU_BYTES: u32 = 256;

pub const COLAB_WAVE_STAGES: [&str; 6] = [
    "01_ingest",
    "02_geometry_lod",
    "03_surface_emf",
    "04_fields_m64_holo",
    "05_qualia_seal",
    "06_etalon_sentinel_gate",
];

/// Maximum input image size (32 MiB).
pub(super) const MAX_IMAGE_INPUT_BYTES: usize = 32 * 1024 * 1024;
/// Maximum remote artifact download size (512 MiB per artifact).
pub(super) const MAX_ARTIFACT_BYTES: u64 = 512 * 1024 * 1024;
/// Default decimation triangle budget for `.glb` export (stays within `production16` 200k/400k mesh cap).
pub(super) const DEFAULT_DECIMATION_TRIS: u32 = 120_000;
pub(super) const MIN_DECIMATION_TRIS: u32 = 4_000;
pub(super) const MAX_DECIMATION_TRIS: u32 = 350_000;

pub(super) const EMBEDDED_COLAB_WORKER_PY: &str =
    include_str!("../../../vendor/colab/colab_worker.py");
pub(super) const EMBEDDED_COLAB_NOTEBOOK_IPYNB: &str =
    include_str!("../../../vendor/colab/synth_colab_ultra_worker.ipynb");
pub const EMBEDDED_COLAB_MANIFEST_PINS_JSON: &str =
    include_str!("../../../vendor/colab/manifest-pins.json");

pub(super) fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn dispatch_mcp(mcp: &StandaloneSynthMcp, args: Value) -> Result<Value, ToolError> {
    let parsed: ColabArg = serde_json::from_value(args)
        .map_err(|e| ToolError::new("invalid_arguments", format!("Invalid synth_colab arguments: {e}")))?;
    dispatch(Some(mcp), parsed).map_err(|e| ToolError::new("colab_failed", e))
}

pub fn dispatch(mcp: Option<&StandaloneSynthMcp>, arg: ColabArg) -> Result<Value, String> {
    let action = arg
        .action
        .as_deref()
        .unwrap_or("status")
        .trim()
        .to_ascii_lowercase();
    match action.as_str() {
        "routines" | "catalog" => Ok(routines_catalog_json()),
        "toolchain_pins" | "pins" => schema::toolchain_pins_report_json(),
        "configure" | "config" => config::configure_colab(arg),
        "status" => config::colab_status(arg),
        "export_notebook" | "notebook" => notebook::export_colab_notebook(arg),
        "colab_mcp_cells" | "mcp_cells" => notebook::export_colab_mcp_cells(),
        "submit" | "run" => submit::submit_colab_job(mcp, arg),
        "schedule" => schedule::schedule_colab_job(mcp, arg),
        "list_schedules" | "schedules" => schedule::list_colab_schedules(),
        "tick_schedules" | "tick-schedules" => schedule::tick_scheduled_jobs(arg),
        "cancel_schedule" | "cancel-schedule" => schedule::cancel_colab_schedule(arg),
        "poll" | "get" => poll::poll_colab_job(mcp, arg),
        "ingest" | "fetch" => ingest::ingest_colab_job(mcp, arg),
        "promote_staged" | "promote" => promote::promote_staged_colab_job(mcp, arg),
        "list_jobs" | "list" => poll::list_colab_jobs(),
        "cancel" => poll::cancel_colab_job(arg),
        other => Err(format!(
            "Unknown synth_colab action `{other}`; expected status|configure|routines|toolchain_pins|submit|schedule|list_schedules|tick_schedules|cancel_schedule|poll|ingest|promote_staged|list_jobs|cancel|export_notebook|colab_mcp_cells"
        )),
    }
}

/// Resolve a local file strictly through `mcp.input_root` when running under MCP,
/// or fall back to `SYNTH_INPUT_ROOT` when running via CLI.
pub(super) fn resolve_confined_input_file(
    mcp: Option<&StandaloneSynthMcp>,
    requested: &str,
    max_bytes: usize,
) -> Result<(PathBuf, Vec<u8>), String> {
    if let Some(server) = mcp {
        let root = server
            .input_root
            .as_ref()
            .ok_or_else(|| "Set SYNTH_INPUT_ROOT to admit local input files".to_owned())?;
        return root.read(requested, max_bytes).map_err(|e| e.message);
    }
    let env_root = crate::operator::workspace::effective_input_root()
        .unwrap_or_else(|| PathBuf::from(r"C:\github"));
    let root = crate::mcp_full::production::InputRoot::admit(&env_root)?;
    root.read(requested, max_bytes).map_err(|e| e.message)
}

pub(super) fn resolve_confined_input_path_only(
    mcp: Option<&StandaloneSynthMcp>,
    requested: &str,
    max_bytes: u64,
) -> Result<(PathBuf, u64), String> {
    if let Some(server) = mcp {
        let root = server
            .input_root
            .as_ref()
            .ok_or_else(|| "Set SYNTH_INPUT_ROOT to admit local input paths".to_owned())?;
        return root.resolve_path(requested, max_bytes).map_err(|e| e.message);
    }
    let env_root = crate::operator::workspace::effective_input_root()
        .unwrap_or_else(|| PathBuf::from(r"C:\github"));
    let root = crate::mcp_full::production::InputRoot::admit(&env_root)?;
    root.resolve_path(requested, max_bytes).map_err(|e| e.message)
}

/// Enforce Ecopunk biosphere production rules and verify any supplied `evidence_q42`
/// through `InputRoot`.
pub(super) fn enforce_biosphere_gate_for_routine(
    mcp: Option<&StandaloneSynthMcp>,
    routine: &str,
    domain: Option<&str>,
    taxon: Option<&str>,
    fiction: Option<bool>,
    evidence_q42: Option<&str>,
) -> Result<Option<String>, String> {
    let mut evidence_sha: Option<String> = None;
    let mut resolved_evidence_path: Option<String> = None;

    if let Some(ev_path) = evidence_q42 {
        let (canonical, bytes) =
            resolve_confined_input_file(mcp, ev_path, 256 * 1024 * 1024)?;
        if bytes.len() < 64 || &bytes[0..4] != b"Q42\x00" {
            return Err("evidence_q42 must be a valid sealed .q42 volume (Q42\\0 magic)".into());
        }
        evidence_sha = Some(sha256_hex(&bytes));
        resolved_evidence_path = Some(canonical.to_string_lossy().into_owned());
    }

    let rule_action = if matches!(routine, "ontology_compile_q42" | "ontology_factory_wave") {
        "compile_q42"
    } else {
        "produce"
    };

    let req = crate::operator::RuleRequest {
        domain: domain.map(str::to_owned),
        taxon: taxon.map(str::to_owned),
        fiction,
        action: Some(rule_action.into()),
        evidence_q42: resolved_evidence_path,
    };
    crate::operator::enforce_produce(&req)?;
    Ok(evidence_sha)
}

pub(super) fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub(super) fn is_3d_routine(routine: &str) -> bool {
    matches!(
        routine,
        "trellis2_image_to_3d"
            | "trellis2_multiview_to_3d"
            | "hunyuan3d_shape_and_pbr"
            | "partcrafter_decompose_3d"
            | "unirig_auto_skeleton"
    )
}

pub(super) fn is_v2_wave(routine: &str) -> bool {
    matches!(
        routine,
        "domain_3d_master_wave"
            | "ontology_factory_wave"
            | "multiscale_sim_bake_wave"
            | "model_vault_p64_wave"
    )
}

pub(super) fn model_metadata_for_routine(routine: &str) -> (&'static str, &'static str, &'static str) {
    match routine {
        "trellis2_image_to_3d" | "trellis2_multiview_to_3d" => (
            "microsoft/TRELLIS.2-4B",
            "Microsoft TRELLIS.2 (4B O-Voxel Flow-Matching Transformer)",
            "2.0-4B",
        ),
        "hunyuan3d_shape_and_pbr" => (
            "tencent/Hunyuan3D-2.1",
            "Tencent Hunyuan3D-2.1 (DiT Shape & Delighted PBR Paint)",
            "2.1",
        ),
        "partcrafter_decompose_3d" => (
            "wgsxm/PartCrafter",
            "PartCrafter / HoloPart Compositional Multi-Part 3D Decomposer",
            "1.0",
        ),
        "unirig_auto_skeleton" => (
            "VAST-AI-Research/UniRig",
            "UniRig Autoregressive Skeletal Hierarchy & Skinning Predictor",
            "1.0",
        ),
        "domain_3d_master_wave" => (
            "synth.colab-wave/v2:domain_3d_master_wave",
            "Webizen AI Synth 6-Stage Domain 3D Open Master & Holographic .10d v2 Wave",
            crate::agent_index::RELEASE_VERSION,
        ),
        "ontology_factory_wave" => (
            "qualia-core-db/ontology_factory_wave",
            "QualiaDB 83 GB High-RAM Native .q42 / .qar Ontology Factory Wave",
            crate::agent_index::RELEASE_VERSION,
        ),
        "multiscale_sim_bake_wave" => (
            "qualia-sim/multiscale_sim_bake_wave",
            "QualiaDB Multi-Scale L0-L6 Simulation & Chromophore/Density Bake Wave",
            crate::agent_index::RELEASE_VERSION,
        ),
        "model_vault_p64_wave" => (
            "etalon-inference/model_vault_p64_wave",
            "Etalon & QualiaDB Local .p64 Vault Quantization & Integrity Wave",
            crate::agent_index::RELEASE_VERSION,
        ),
        _ => (
            "qualia-core-db/q42-compiler",
            "Webizen AI Synth QualiaDB Q42 Streaming Compiler",
            crate::agent_index::RELEASE_VERSION,
        ),
    }
}
