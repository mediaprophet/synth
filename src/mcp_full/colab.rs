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

use super::*;
use crate::changelog_licensing::{
    HarnessEnvironmentRecord, HumanActorRecord, RevisionEconomicsTelemetry, SoftwareAgentRecord,
};
use crate::model_validation::{convert_3d_with_provenance, Convert3dProvenanceOverrides};
use crate::operator::bookmarks;
use qualia_mcp::authoring::ToolError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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

static SCHEDULE_TICK_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn schedule_tick_lock() -> &'static Mutex<()> {
    SCHEDULE_TICK_LOCK.get_or_init(|| Mutex::new(()))
}

pub const COLAB_WAVE_STAGES: [&str; 6] = [
    "01_ingest",
    "02_geometry_lod",
    "03_surface_emf",
    "04_fields_m64_holo",
    "05_qualia_seal",
    "06_etalon_sentinel_gate",
];

pub fn colab_arg_schema_properties() -> Value {
    let raw = r#"{
        "action": {"type":"string","enum":["status","configure","routines","toolchain_pins","submit","schedule","list_schedules","tick_schedules","cancel_schedule","poll","ingest","promote_staged","list_jobs","cancel","export_notebook","colab_mcp_cells"]},
        "routine": {"type":"string","enum":["trellis2_image_to_3d","trellis2_multiview_to_3d","hunyuan3d_shape_and_pbr","partcrafter_decompose_3d","unirig_auto_skeleton","ontology_compile_q42","domain_3d_master_wave","ontology_factory_wave","multiscale_sim_bake_wave","model_vault_p64_wave"]},
        "hardware_profile": {"type":"string","enum":["profile_a_nvidia_gpu_cuda_vulkan","profile_b_high_ram_cpu","profile_c_google_tpu_openxla"]},
        "retry_interval_minutes": {"type":"integer","minimum":1,"maximum":1440,"description":"Retry interval in minutes when action=schedule waits for the required Colab GPU (default 5)"},
        "max_attempts": {"type":"integer","minimum":0,"maximum":10000,"description":"Optional max GPU probe attempts for action=schedule (0 = unlimited until cancelled or max_wait_minutes)"},
        "max_wait_minutes": {"type":"integer","minimum":0,"maximum":43200,"description":"Optional max total wait duration in minutes for action=schedule (0 = unlimited)"},
        "min_vram_gib": {"type":"integer","minimum":0,"maximum":256,"description":"Minimum GPU VRAM in GiB required before dispatching a scheduled job (defaults to the routine's catalog requirement)"},
        "preferred_gpus": {"type":"array","maxItems":16,"items":{"type":"string","maxLength":64},"description":"Optional list of acceptable GPU name substrings (case-insensitive, e.g. [\"A100\", \"L4\", \"H100\"])"},
        "force_probe": {"type":"boolean","description":"When action=tick_schedules, probe waiting jobs immediately even if next_attempt_at_epoch_s has not elapsed"},
        "wave_preset": {"type":"string","maxLength":96,"description":"Optional workload preset (e.g. wellfair_human_anatomy_atlas for Segment 2 Priority #1)"},
        "strata_layer": {"type":"string","maxLength":64,"description":"Optional 7-layer hierarchy target (L0..L6, L6QuantumPhysics)"},
        "execution_engine": {"type":"string","enum":["cuda","vulkan","cpu","openxla","jax"]},
        "require_vulkan_ray_query": {"type":"boolean"},
        "require_nvdiffrast": {"type":"boolean"},
        "require_ovoxel": {"type":"boolean"},
        "require_cuda": {"type":"boolean"},
        "wave_stages": {"type":"array","maxItems":6,"items":{"type":"string","enum":["01_ingest","02_geometry_lod","03_surface_emf","04_fields_m64_holo","05_qualia_seal","06_etalon_sentinel_gate"]}},
        "resume_from_checkpoint": {"type":"boolean"},
        "packets": {"type":"array","maxItems":64,"items":{"type":"object"}},
        "quality_profile": {"type":"string","enum":["preview","production16","exhibit"]},
        "approved_by_did": {"type":"string","maxLength":256,"description":"Natural-person steward/reviewer DID for action=promote_staged"},
        "transport": {"type":"string","enum":["auto","http","drive_queue"]},
        "endpoint_url": {"type":"string","maxLength":2048,"description":"HTTPS base URL for Colab worker (or http://127.0.0.1 for local tests)"},
        "api_token": {"type":"string","maxLength":512,"description":"Only with action=configure; saved to gitignored .synth/secrets.json"},
        "drive_queue_dir": {"type":"string","maxLength":4096,"description":"Local Google Drive sync directory (e.g. G:\\My Drive\\Synth-Colab-Ultra)"},
        "idle_timeout_minutes": {"type":"integer","minimum":1,"maximum":1440,"description":"Colab runtime.unassign() idle watchdog timeout in minutes (default 30)"},
        "job_id": {"type":"string","maxLength":96},
        "wait_secs": {"type":"integer","minimum":0,"maximum":3600},
        "image_path": {"type":"string","maxLength":4096,"description":"Reference image under SYNTH_INPUT_ROOT for trellis2_image_to_3d, hunyuan3d_shape_and_pbr, partcrafter_decompose_3d, or domain_3d_master_wave"},
        "image_paths": {"type":"array","minItems":2,"maxItems":4,"items":{"type":"string","maxLength":4096},"description":"2..4 reference images under SYNTH_INPUT_ROOT for trellis2_multiview_to_3d or domain_3d_master_wave"},
        "mesh_path": {"type":"string","maxLength":4096,"description":"Input 3D mesh (.glb/.obj) under SYNTH_INPUT_ROOT for hunyuan3d_shape_and_pbr (texture-only mode), partcrafter_decompose_3d, unirig_auto_skeleton, or domain_3d_master_wave"},
        "mode": {"type":"string","enum":["shape_and_pbr","pbr_only","decompose","rig"],"description":"Sub-mode for hunyuan3d_shape_and_pbr (shape_and_pbr | pbr_only), partcrafter_decompose_3d, or unirig_auto_skeleton"},
        "target_parts": {"type":"integer","minimum":2,"maximum":64,"description":"Target articulated/semantic part count for partcrafter_decompose_3d"},
        "max_joints": {"type":"integer","minimum":2,"maximum":256,"description":"Maximum skeletal joints for unirig_auto_skeleton (produces SKL1/SKL2 + KLOD0..KLOD3)"},
        "resolution": {"type":"integer","enum":[512,1024,1536]},
        "seed": {"type":"integer","minimum":0},
        "decimation_target": {"type":"integer","minimum":4000,"maximum":350000},
        "texture_size": {"type":"integer","enum":[1024,2048,4096]},
        "remesh": {"type":"boolean"},
        "export_ovoxel_summary": {"type":"boolean"},
        "auto_convert_10d": {"type":"boolean"},
        "out_dir": {"type":"string","maxLength":4096},
        "slug": {"type":"string","maxLength":96,"description":"Optional target slug under poiesis/<slug> or eco-intent/<slug>"},
        "asset_uri": {"type":"string","maxLength":1024},
        "domain": {"type":"string","maxLength":64},
        "domain_id": {"type":"integer","minimum":1},
        "taxon": {"type":"string","maxLength":128},
        "fiction": {"type":"boolean"},
        "evidence_q42": {"type":"string","maxLength":4096},
        "spdx_license": {"type":"string","maxLength":128},
        "creator": {"type":"string","maxLength":512},
        "attribution_notice": {"type":"string","maxLength":2048},
        "origin_uri": {"type":"string","maxLength":2048},
        "embed_full_source_bytes": {"type":"boolean"},
        "acronym": {"type":"string","maxLength":64},
        "source_url": {"type":"string","maxLength":2048},
        "source_path": {"type":"string","maxLength":4096},
        "download_format": {"type":"string","enum":["rdf","owl","ttl","n3","nt","csv"]},
        "context_iri": {"type":"string","maxLength":1024},
        "out_q42": {"type":"string","maxLength":96,"pattern":"^[A-Za-z0-9_-][A-Za-z0-9._-]*\\.q42$"},
        "refactor_owl": {"type":"boolean"},
        "ingest_to_graph": {"type":"boolean"},
        "segment_mib": {"type":"integer","minimum":1},
        "notebook_out_path": {"type":"string","maxLength":4096}
    }"#;
    serde_json::from_str(raw).unwrap_or_else(|_| json!({}))
}

/// Maximum input image size (32 MiB).
const MAX_IMAGE_INPUT_BYTES: usize = 32 * 1024 * 1024;
/// Maximum remote artifact download size (512 MiB per artifact).
const MAX_ARTIFACT_BYTES: u64 = 512 * 1024 * 1024;
/// Default decimation triangle budget for `.glb` export (stays within `production16` 200k/400k mesh cap).
const DEFAULT_DECIMATION_TRIS: u32 = 120_000;
const MIN_DECIMATION_TRIS: u32 = 4_000;
const MAX_DECIMATION_TRIS: u32 = 350_000;

const EMBEDDED_COLAB_WORKER_PY: &str = include_str!("../../vendor/colab/colab_worker.py");
const EMBEDDED_COLAB_NOTEBOOK_IPYNB: &str =
    include_str!("../../vendor/colab/synth_colab_ultra_worker.ipynb");
pub const EMBEDDED_COLAB_MANIFEST_PINS_JSON: &str =
    include_str!("../../vendor/colab/manifest-pins.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ColabHardwareProfile {
    #[default]
    #[serde(rename = "profile_a_nvidia_gpu_cuda_vulkan")]
    ProfileANvidiaGpuCudaVulkan,
    #[serde(rename = "profile_b_high_ram_cpu")]
    ProfileBHighRamCpu,
    #[serde(rename = "profile_c_google_tpu_openxla")]
    ProfileCGoogleTpuOpenxla,
}

impl ColabHardwareProfile {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ProfileANvidiaGpuCudaVulkan => "profile_a_nvidia_gpu_cuda_vulkan",
            Self::ProfileBHighRamCpu => "profile_b_high_ram_cpu",
            Self::ProfileCGoogleTpuOpenxla => "profile_c_google_tpu_openxla",
        }
    }

    pub const fn display_title(self) -> &'static str {
        match self {
            Self::ProfileANvidiaGpuCudaVulkan => {
                "Profile A: NVIDIA GPU (A100/L4 CUDA + Tensor Cores + Vulkan RAY_QUERY + NVML)"
            }
            Self::ProfileBHighRamCpu => {
                "Profile B: High-RAM CPU (~83 GB System RAM + /content/scratch NVMe)"
            }
            Self::ProfileCGoogleTpuOpenxla => {
                "Profile C: Google Cloud TPU (v5e/v6e Trillium — OpenXLA-Only, No CUDA/Vulkan)"
            }
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "profile_a_nvidia_gpu_cuda_vulkan" | "profile_a" | "a" | "nvidia" | "cuda" => {
                Ok(Self::ProfileANvidiaGpuCudaVulkan)
            }
            "profile_b_high_ram_cpu" | "profile_b" | "b" | "high_ram_cpu" | "cpu" => {
                Ok(Self::ProfileBHighRamCpu)
            }
            "profile_c_google_tpu_openxla" | "profile_c" | "c" | "tpu" | "openxla" => {
                Ok(Self::ProfileCGoogleTpuOpenxla)
            }
            other => Err(format!(
                "Unknown hardware_profile `{other}`; expected profile_a_nvidia_gpu_cuda_vulkan | profile_b_high_ram_cpu | profile_c_google_tpu_openxla"
            )),
        }
    }
}

impl std::str::FromStr for ColabHardwareProfile {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ColabQecpVerificationSpec {
    pub algorithm: String,
    pub wire_magic: String,
    pub wire_length_bytes: usize,
    pub context: String,
    pub release_ed25519_public_key_hex: String,
    pub release_qecp_fingerprint_hex: String,
    pub require_sha256: bool,
    pub require_qecp_signature: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ColabToolchainBinaryPin {
    pub id: String,
    pub binary_name: String,
    pub crate_name: String,
    pub version: String,
    pub target_triple: String,
    pub cache_path: String,
    pub sha256_sidecar_path: Option<String>,
    pub qecp_signature_path: Option<String>,
    pub sha256_hex: Option<String>,
    pub qecp_signature_hex: Option<String>,
    pub qecp_algorithm: String,
    pub qecp_fingerprint_hex: String,
    pub features: Vec<String>,
    pub git_commit: String,
    pub packaging_mode: String,
    pub required: bool,
    pub profiles: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ColabToolchainPins {
    pub schema: String,
    pub copyright: String,
    pub license: String,
    pub target_triple: String,
    pub cache_root: String,
    pub native_exclusivity: Value,
    pub qecp_verification: ColabQecpVerificationSpec,
    pub workspace_pins: Value,
    pub binaries: Vec<ColabToolchainBinaryPin>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ColabMechanicalGateReport {
    pub vulkan_holo_raymarch_verified: bool,
    pub multi_backend_wgsl_webgl2_verified: bool,
    pub epistemic_vis_only_gate_verified: bool,
    pub domain_invariant_sweeps_verified: bool,
    pub prolog_sentinel_42mib_zero_heap_verified: bool,
    pub whole_file_crc32c_verified: bool,
    pub nvml_measured_joules: Option<f64>,
    pub peak_sentinel_arena_bytes: u64,
    pub webgl2_texture_units_used: Option<u32>,
    pub resident_asset_entry_gpu_bytes: Option<u32>,
    pub ieee_strict_no_contraction_verified: Option<bool>,
    pub impostor_silhouette_psnr_db: Option<f64>,
    pub gate_validator_binary_sha256: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ColabStageCheckpoint {
    pub stage: String,
    pub status: String,
    pub scratch_dir: Option<String>,
    pub drive_checkpoint_path: Option<String>,
    pub started_at_epoch_s: u64,
    pub completed_at_epoch_s: u64,
    pub wall_time_ms: u64,
    pub nvml_measured_joules: Option<f64>,
    pub resumed_from_checkpoint: bool,
    pub artifact_sha256s: Vec<ColabOutputDescriptor>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct ColabArg {
    /// "status" | "configure" | "routines" | "toolchain_pins" | "submit" | "schedule" | "list_schedules" | "tick_schedules" | "cancel_schedule" | "poll" | "ingest" | "promote_staged" | "list_jobs" | "cancel" | "export_notebook" | "colab_mcp_cells"
    pub action: Option<String>,
    /// Routine ID or v2 wave ID
    pub routine: Option<String>,
    /// Hardware profile: "profile_a_nvidia_gpu_cuda_vulkan" | "profile_b_high_ram_cpu" | "profile_c_google_tpu_openxla"
    pub hardware_profile: Option<String>,
    /// GPU availability scheduling options
    pub retry_interval_minutes: Option<u32>,
    pub max_attempts: Option<u32>,
    pub max_wait_minutes: Option<u32>,
    pub min_vram_gib: Option<u32>,
    pub preferred_gpus: Option<Vec<String>>,
    pub force_probe: Option<bool>,
    /// Optional workload preset (e.g. "wellfair_human_anatomy_atlas")
    pub wave_preset: Option<String>,
    /// Optional 7-layer hierarchy target (L0..L6, L6QuantumPhysics)
    pub strata_layer: Option<String>,
    /// Optional execution engine ("cuda" | "vulkan" | "cpu" | "openxla" | "jax")
    pub execution_engine: Option<String>,
    pub require_vulkan_ray_query: Option<bool>,
    pub require_nvdiffrast: Option<bool>,
    pub require_ovoxel: Option<bool>,
    pub require_cuda: Option<bool>,
    pub wave_stages: Option<Vec<String>>,
    pub resume_from_checkpoint: Option<bool>,
    pub packets: Option<Vec<Value>>,
    pub quality_profile: Option<String>,
    pub approved_by_did: Option<String>,
    /// Transport mode: "auto" | "http" | "drive_queue"
    pub transport: Option<String>,
    /// Remote Colab worker HTTPS base URL (stored in .synth/bookmarks.json id="colab-ultra")
    pub endpoint_url: Option<String>,
    /// Bearer API token (stored in gitignored .synth/secrets.json id="colab-ultra")
    pub api_token: Option<String>,
    /// Local Google Drive sync root directory (e.g. "G:\\My Drive\\Synth-Colab-Ultra")
    pub drive_queue_dir: Option<String>,
    /// Idle auto-disconnect timeout in minutes on Colab Ultra (default: 30)
    pub idle_timeout_minutes: Option<u32>,

    // Job identification
    pub job_id: Option<String>,
    pub wait_secs: Option<u64>,

    // Routine 1..5 (3D Generation, PBR Retexturing, Multi-Part Decomposition, Auto-Rigging) arguments
    pub image_path: Option<String>,
    pub image_paths: Option<Vec<String>>,
    pub mesh_path: Option<String>,
    pub mode: Option<String>,
    pub target_parts: Option<u32>,
    pub max_joints: Option<u32>,
    pub resolution: Option<u32>,
    pub seed: Option<u64>,
    pub decimation_target: Option<u32>,
    pub texture_size: Option<u32>,
    pub remesh: Option<bool>,
    pub export_ovoxel_summary: Option<bool>,

    // Automatic local synth_convert_3d & domain handoff
    pub auto_convert_10d: Option<bool>,
    pub out_dir: Option<String>,
    pub slug: Option<String>,
    pub asset_uri: Option<String>,
    pub domain: Option<String>,
    pub domain_id: Option<u32>,
    pub taxon: Option<String>,
    pub fiction: Option<bool>,
    pub evidence_q42: Option<String>,
    pub spdx_license: Option<String>,
    pub creator: Option<String>,
    pub attribution_notice: Option<String>,
    pub origin_uri: Option<String>,
    pub embed_full_source_bytes: Option<bool>,

    // Routine 3 / Ontology / Q42 arguments
    pub acronym: Option<String>,
    pub source_url: Option<String>,
    pub source_path: Option<String>,
    pub download_format: Option<String>,
    pub context_iri: Option<String>,
    pub out_q42: Option<String>,
    pub refactor_owl: Option<bool>,
    pub ingest_to_graph: Option<bool>,
    pub segment_mib: Option<u64>,

    // Notebook export path override
    pub notebook_out_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColabConfig {
    pub schema: String,
    pub transport: String,
    pub endpoint_url: Option<String>,
    pub drive_queue_dir: Option<String>,
    pub idle_timeout_minutes: u32,
    pub updated_at_epoch_s: u64,
}

impl Default for ColabConfig {
    fn default() -> Self {
        Self {
            schema: "synth.colab-config/v1".into(),
            transport: "auto".into(),
            endpoint_url: None,
            drive_queue_dir: None,
            idle_timeout_minutes: 30,
            updated_at_epoch_s: now_secs(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColabInputDescriptor {
    pub role: String,
    pub filename: String,
    pub sha256: String,
    pub bytes: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base64_payload: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColabJobRequest {
    pub schema: String,
    pub job_id: String,
    pub routine: String,
    pub created_at_epoch_s: u64,
    pub steward_did: String,
    pub idle_timeout_minutes: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hardware_profile: Option<ColabHardwareProfile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wave_preset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wave_stages: Option<Vec<String>>,
    pub inputs: Vec<ColabInputDescriptor>,
    pub params: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversion_context: Option<ColabConversionContext>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColabConversionContext {
    pub auto_convert_10d: bool,
    pub out_dir: Option<String>,
    pub slug: Option<String>,
    pub asset_uri: String,
    pub domain: Option<String>,
    pub domain_id: u32,
    pub taxon: Option<String>,
    pub fiction: Option<bool>,
    pub evidence_q42: Option<String>,
    pub evidence_q42_sha256: Option<String>,
    pub spdx_license: String,
    pub creator: String,
    pub attribution_notice: String,
    pub origin_uri: Option<String>,
    pub embed_full_source_bytes: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hardware_profile: Option<ColabHardwareProfile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wave_preset: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ColabHardwareTelemetry {
    pub gpu_name: String,
    pub vram_total_mib: u64,
    pub vram_peak_mib: u64,
    pub system_ram_total_mib: u64,
    #[serde(default)]
    pub system_ram_peak_mib: u64,
    pub cuda_version: String,
    pub torch_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ColabTimingTelemetry {
    pub started_at_epoch_s: u64,
    pub completed_at_epoch_s: u64,
    pub wall_time_ms: u64,
    #[serde(default)]
    pub estimated_energy_joules: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ColabOutputDescriptor {
    pub role: String,
    pub filename: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ColabJobReceipt {
    pub schema: String,
    pub job_id: String,
    pub routine: String,
    /// "queued" | "running" | "completed" | "failed"
    pub status: String,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub hardware_profile: Option<ColabHardwareProfile>,
    #[serde(default)]
    pub colab_hardware: ColabHardwareTelemetry,
    #[serde(default)]
    pub timing: ColabTimingTelemetry,
    #[serde(default)]
    pub model_provenance: Value,
    #[serde(default)]
    pub outputs: Vec<ColabOutputDescriptor>,
    #[serde(default)]
    pub ovoxel_summary: Option<Value>,
    #[serde(default)]
    pub stage_checkpoints: Vec<ColabStageCheckpoint>,
    #[serde(default)]
    pub mechanical_gate: Option<ColabMechanicalGateReport>,
    #[serde(default)]
    pub toolchain_verification: Option<Value>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Strictly validate a single path segment (`job_id`, `filename`, `slug`) to prevent
/// directory traversal (`..`), slashes, colons, leading dots, or excessive length.
pub fn validate_safe_component(raw: &str, label: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 96
        || trimmed.starts_with('.')
        || trimmed.contains("..")
        || !trimmed
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
    {
        return Err(format!(
            "Invalid {label} `{trimmed}`: must be 1..=96 ASCII alphanumeric, '-', '_', or '.' characters without '..' or path separators"
        ));
    }
    Ok(trimmed.to_owned())
}

/// Validate an HTTP(S) endpoint URL for the Colab worker.
/// Requires `https://` whenever authentication tokens are used, except for local loopback
/// (`127.0.0.1` or `localhost`) during local harness testing.
pub fn validate_worker_endpoint_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return Err("Colab endpoint_url must be a valid non-empty URL (<= 2048 chars)".into());
    }
    if trimmed.contains('?') || trimmed.contains('#') || trimmed.contains('@') {
        return Err(
            "Colab endpoint_url must not embed query parameters, fragments, or userinfo credentials"
                .into(),
        );
    }
    if let Some(rest) = trimmed.strip_prefix("https://") {
        if rest.is_empty() {
            return Err("Colab endpoint_url is missing host".into());
        }
        return Ok(trimmed.to_owned());
    }
    if let Some(rest) = trimmed.strip_prefix("http://") {
        let host_port = rest.split('/').next().unwrap_or("");
        let host = host_port.split(':').next().unwrap_or("");
        if host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost") {
            return Ok(trimmed.to_owned());
        }
        return Err(
            "Remote Colab endpoint_url must use https:// to protect Bearer tokens in transit (http:// is only permitted for 127.0.0.1/localhost)"
                .into(),
        );
    }
    Err("Colab endpoint_url must start with https:// (or http://127.0.0.1 for local tests)".into())
}

/// Resolve `.synth/colab-config.json` inside `bookmarks::store_dir()`.
fn config_path() -> Result<PathBuf, String> {
    Ok(bookmarks::store_dir()?.join(COLAB_CONFIG_FILE))
}

/// Resolve `.synth/inbox/colab/` inside `bookmarks::store_dir()` (never under `SYNTH_INPUT_ROOT`).
pub fn colab_inbox_root() -> Result<PathBuf, String> {
    let dir = bookmarks::store_dir()?.join("inbox").join("colab");
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create .synth/inbox/colab: {e}"))?;
    Ok(dir)
}

pub fn load_colab_config() -> ColabConfig {
    let Ok(path) = config_path() else {
        return ColabConfig::default();
    };
    let Ok(bytes) = fs::read(&path) else {
        return ColabConfig::default();
    };
    serde_json::from_slice::<ColabConfig>(&bytes).unwrap_or_default()
}

pub fn save_colab_config(cfg: &ColabConfig) -> Result<(), String> {
    let path = config_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(&path, bytes).map_err(|e| format!("Failed to save colab-config.json: {e}"))
}

/// Resolve the Colab Bearer token from `.synth/secrets.json` (`colab-ultra`) or `SYNTH_COLAB_TOKEN`.
pub fn resolve_colab_api_token() -> Option<String> {
    if let Ok(Some(sec)) = bookmarks::secret_value(COLAB_BOOKMARK_ID) {
        if !sec.trim().is_empty() {
            return Some(sec.trim().to_owned());
        }
    }
    if let Ok(env_val) = std::env::var(COLAB_TOKEN_ENV) {
        if !env_val.trim().is_empty() {
            return Some(env_val.trim().to_owned());
        }
    }
    None
}

/// Store the Colab endpoint and optional secret in `.synth/bookmarks.json` (`kind = "rest"`)
/// and `.synth/secrets.json` (`id = "colab-ultra"`). Always upserts the bookmark first so
/// `bookmarks::set_secret` succeeds.
pub fn store_colab_bookmark_and_secret(
    endpoint_url: Option<&str>,
    api_token: Option<&str>,
) -> Result<(), String> {
    let url_to_store = endpoint_url.unwrap_or("https://colab.research.google.com");
    let validated_url = if endpoint_url.is_some() {
        validate_worker_endpoint_url(url_to_store)?
    } else {
        url_to_store.to_owned()
    };

    let _ = bookmarks::dispatch(bookmarks::BookmarkArg {
        action: Some("upsert".into()),
        id: Some(COLAB_BOOKMARK_ID.into()),
        url: Some(validated_url.clone()),
        data_endpoint: endpoint_url.map(|_| validated_url),
        kind: Some("rest".into()),
        title: Some("Google Colab Ultra Heavy-Compute Burst Worker".into()),
        requires_api_key: Some(true),
        api_key_env: Some(COLAB_TOKEN_ENV.into()),
        auth: Some("bearer".into()),
        domain: Some("compute_burst".into()),
        formats: Some(vec!["glb".into(), "q42".into(), "json".into()]),
        ..bookmarks::BookmarkArg::default()
    })?;

    if let Some(secret) = api_token {
        let trimmed = secret.trim();
        if trimmed.is_empty() {
            return Err("Colab api_token must not be empty".into());
        }
        let _ = bookmarks::dispatch(bookmarks::BookmarkArg {
            action: Some("set_secret".into()),
            id: Some(COLAB_BOOKMARK_ID.into()),
            secret: Some(trimmed.to_owned()),
            api_key_env: Some(COLAB_TOKEN_ENV.into()),
            auth: Some("bearer".into()),
            ..bookmarks::BookmarkArg::default()
        })?;
    }
    Ok(())
}

/// Parse and verify the embedded pinned Linux `x86_64` toolchain bundle (`manifest-pins.json`).
pub fn load_and_verify_toolchain_pins() -> Result<ColabToolchainPins, String> {
    let pins: ColabToolchainPins = serde_json::from_str(EMBEDDED_COLAB_MANIFEST_PINS_JSON)
        .map_err(|e| format!("Invalid embedded vendor/colab/manifest-pins.json: {e}"))?;
    if pins.schema != COLAB_TOOLCHAIN_PINS_SCHEMA {
        return Err(format!(
            "Unexpected toolchain pins schema `{}` (expected `{COLAB_TOOLCHAIN_PINS_SCHEMA}`)",
            pins.schema
        ));
    }
    if pins.target_triple != "x86_64-unknown-linux-gnu" {
        return Err(format!(
            "Unsupported toolchain target_triple `{}` (expected `x86_64-unknown-linux-gnu`)",
            pins.target_triple
        ));
    }
    if pins.cache_root != COLAB_TOOLCHAIN_CACHE_ROOT {
        return Err(format!(
            "Unexpected toolchain cache_root `{}` (expected `{COLAB_TOOLCHAIN_CACHE_ROOT}`)",
            pins.cache_root
        ));
    }
    if !pins.qecp_verification.require_sha256
        || !pins.qecp_verification.require_qecp_signature
        || !pins.qecp_verification.algorithm.contains("Ed25519")
        || !pins.qecp_verification.algorithm.contains("ML-DSA-87")
    {
        return Err(
            "Toolchain pins must require SHA-256 + QECP hybrid (Ed25519 + ML-DSA-87) verification"
                .into(),
        );
    }
    for required_id in [
        "synth",
        "etalon-gate-validator",
        "qualia-core-db",
        "vibescript-abi",
        "qapc",
    ] {
        if !pins.binaries.iter().any(|b| b.id == required_id) {
            return Err(format!(
                "manifest-pins.json is missing required pinned component `{required_id}`"
            ));
        }
    }
    let etalon_pin = pins
        .binaries
        .iter()
        .find(|b| b.id == "etalon-gate-validator")
        .ok_or("Missing etalon-gate-validator pin")?;
    if etalon_pin.version != "0.0.3" {
        return Err(format!(
            "etalon-gate-validator pin version must be `0.0.3`, got `{}`",
            etalon_pin.version
        ));
    }
    for req_feat in ["cuda", "wgsl-forge-cuda", "coopmat", "vulkan", "RAY_QUERY", "nvml"] {
        if !etalon_pin.features.iter().any(|f| f == req_feat) {
            return Err(format!(
                "etalon-gate-validator pin is missing required feature `{req_feat}`"
            ));
        }
    }
    Ok(pins)
}

fn toolchain_pins_report_json() -> Result<Value, String> {
    let pins = load_and_verify_toolchain_pins()?;
    Ok(json!({
        "schema": "synth.colab-toolchain-pins-report/v1",
        "status": "ok",
        "valid": true,
        "manifest_sha256": sha256_hex(EMBEDDED_COLAB_MANIFEST_PINS_JSON.as_bytes()),
        "cache_root": pins.cache_root,
        "target_triple": pins.target_triple,
        "pins": pins,
    }))
}

pub fn wellfair_human_anatomy_atlas_preset_json() -> Value {
    json!({
        "id": "wellfair_human_anatomy_atlas",
        "priority": "segment_2_priority_1",
        "title": "Wellfair Master Human Anatomy Atlas & Personal Dyad Overhaul",
        "target_repos": [r"C:\github\wellfair", r"C:\github\eco-intent\homo-sapiens"],
        "waves": ["domain_3d_master_wave", "ontology_factory_wave", "multiscale_sim_bake_wave"],
        "kinematic_lods": ["KLOD0", "KLOD1", "KLOD2", "KLOD3"],
        "morph_space": "SSM",
        "anti_white_out_chromophore_emf_v4": {
            "format": "Q42EMF64 v4",
            "layers": ["eumelanin", "pheomelanin", "oxy_deoxy_hemoglobin", "bilirubin", "carotene", "ita_angle_continuum"],
            "pigment_neutral_micro_surface": true
        },
        "fields_m64": {
            "lattices": ["parenchymal_density", "cortical_bmd_g_cm3", "trabecular_marrow_density"]
        },
        "ontology_corpora": ["Bio2RDF", "FMA", "UBERON", "CL", "SNOMED", "LOINC", "HPO", "DOID", "MONDO"],
        "clean_chain_of_title": {
            "permitted_sources": ["NIH Visible Human Project (0.33mm CT/MRI/Cryosection)", "1918 Gray/Lewis Public Domain", "ISO 7250-1", "Bio2RDF", "MIT/Apache-2.0 first-party compute"],
            "forbidden_sources": ["CC-BY-SA meshes (Z-Anatomy, BodyParts3D)", "third-party CC-BY-4.0 organ meshes (HuBMAP CCF/HRA, TotalSegmentator)"]
        },
        "offline_sanctuary_package": "Uniform signed air-gap .hmc + .q42 + .qar volume sets with zero on-demand organ network fetches"
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareRoutingDecision {
    pub routine_or_wave: String,
    pub hardware_profile: ColabHardwareProfile,
    pub recommended_profile: ColabHardwareProfile,
    pub allowed: bool,
    pub warning: Option<String>,
    pub reason: String,
}

pub fn recommended_profile_for_routine(
    routine: &str,
    strata_layer: Option<&str>,
    execution_engine: Option<&str>,
) -> ColabHardwareProfile {
    match routine {
        "ontology_compile_q42" | "ontology_factory_wave" => {
            ColabHardwareProfile::ProfileBHighRamCpu
        }
        "multiscale_sim_bake_wave" | "model_vault_p64_wave" => {
            let is_l6 = strata_layer
                .map(|s| s.eq_ignore_ascii_case("L6QuantumPhysics") || s.eq_ignore_ascii_case("L6"))
                .unwrap_or(false);
            let is_xla = execution_engine
                .map(|s| s.eq_ignore_ascii_case("openxla") || s.eq_ignore_ascii_case("jax"))
                .unwrap_or(false);
            if is_l6 || is_xla {
                ColabHardwareProfile::ProfileCGoogleTpuOpenxla
            } else {
                ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan
            }
        }
        _ => ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan,
    }
}

/// Fail-closed hardware routing gate across Profile A (NVIDIA CUDA/Vulkan),
/// Profile B (~83 GB High-RAM CPU + NVMe), and Profile C (Google TPU OpenXLA-only).
pub fn validate_routine_against_hardware_profile(
    routine_or_wave: &str,
    profile: ColabHardwareProfile,
    params: Option<&Value>,
) -> Result<HardwareRoutingDecision, String> {
    let p = params;
    let req_vulkan = p
        .and_then(|v| v.get("require_vulkan_ray_query"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let req_nvdiffrast = p
        .and_then(|v| v.get("require_nvdiffrast"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let req_ovoxel = p
        .and_then(|v| v.get("require_ovoxel"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let req_cuda = p
        .and_then(|v| v.get("require_cuda"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let exec_engine = p
        .and_then(|v| v.get("execution_engine"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let strata = p
        .and_then(|v| v.get("strata_layer"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let is_l6_quantum =
        strata.eq_ignore_ascii_case("L6QuantumPhysics") || strata.eq_ignore_ascii_case("L6");
    let is_openxla_batch = exec_engine == "openxla"
        || exec_engine == "jax"
        || p.and_then(|v| v.get("tpu_xla_batch"))
            .and_then(Value::as_bool)
            .unwrap_or(false);

    let is_3d = is_3d_routine(routine_or_wave) || routine_or_wave == "domain_3d_master_wave";
    let is_ontology =
        routine_or_wave == "ontology_compile_q42" || routine_or_wave == "ontology_factory_wave";
    let recommended = recommended_profile_for_routine(
        routine_or_wave,
        if strata.is_empty() { None } else { Some(strata) },
        if exec_engine.is_empty() {
            None
        } else {
            Some(&exec_engine)
        },
    );

    match profile {
        ColabHardwareProfile::ProfileCGoogleTpuOpenxla => {
            if is_3d || req_vulkan || req_nvdiffrast || req_ovoxel || req_cuda {
                return Err(format!(
                    "Refused routing `{routine_or_wave}` onto `{}`: Google Cloud TPUs are OpenXLA-only and do not support 3D meshes, Etalon Vulkan RAY_QUERY, nvdiffrast, O-Voxel, or CUDA kernels. Route to `profile_a_nvidia_gpu_cuda_vulkan` (NVIDIA A100/L4).",
                    profile.as_str()
                ));
            }
            if is_ontology {
                return Err(format!(
                    "Refused routing `{routine_or_wave}` onto `{}`: streaming massive OWL/RDF -> .q42 requires native Rust ~83 GB High-RAM + NVMe `/content/scratch` (`profile_b_high_ram_cpu`), not OpenXLA TPUs.",
                    profile.as_str()
                ));
            }
            if matches!(
                routine_or_wave,
                "multiscale_sim_bake_wave" | "model_vault_p64_wave"
            ) && (is_l6_quantum || is_openxla_batch)
            {
                return Ok(HardwareRoutingDecision {
                    routine_or_wave: routine_or_wave.to_owned(),
                    hardware_profile: profile,
                    recommended_profile: recommended,
                    allowed: true,
                    warning: None,
                    reason: "Admitted dense OpenXLA / L6QuantumPhysics tensor batch workload on Google TPU (zero CUDA/Vulkan/RAY_QUERY dependencies).".into(),
                });
            }
            Err(format!(
                "Refused routing `{routine_or_wave}` onto `{}`: Google TPU admits only dense OpenXLA / L6QuantumPhysics batch jobs (`strata_layer=\"L6QuantumPhysics\"` or `execution_engine=\"openxla\"`).",
                profile.as_str()
            ))
        }
        ColabHardwareProfile::ProfileBHighRamCpu => {
            if is_3d || req_vulkan || req_nvdiffrast || req_ovoxel || req_cuda {
                return Err(format!(
                    "Refused routing `{routine_or_wave}` onto `{}`: 3D O-Voxel/PBR/Etalon Vulkan RAY_QUERY/CUDA workloads require NVIDIA GPU VRAM (`profile_a_nvidia_gpu_cuda_vulkan`).",
                    profile.as_str()
                ));
            }
            if is_ontology {
                return Ok(HardwareRoutingDecision {
                    routine_or_wave: routine_or_wave.to_owned(),
                    hardware_profile: profile,
                    recommended_profile: ColabHardwareProfile::ProfileBHighRamCpu,
                    allowed: true,
                    warning: None,
                    reason: "Optimal routing: `profile_b_high_ram_cpu` (~83 GB System RAM + /content/scratch NVMe) compiles .q42/.qar volumes without wasting A100 GPU Compute Units.".into(),
                });
            }
            Ok(HardwareRoutingDecision {
                routine_or_wave: routine_or_wave.to_owned(),
                hardware_profile: profile,
                recommended_profile: recommended,
                allowed: true,
                warning: None,
                reason: "Admitted CPU/NVMe streaming workload on Profile B (~83 GB System RAM).".into(),
            })
        }
        ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan => {
            if is_openxla_batch && exec_engine == "openxla" && !req_cuda {
                return Err(format!(
                    "Refused OpenXLA-only job `{routine_or_wave}` on `{}`: route explicit OpenXLA TPU jobs to `profile_c_google_tpu_openxla`.",
                    profile.as_str()
                ));
            }
            let warning = if is_ontology {
                Some(
                    "Compute-Unit Advisory: `profile_b_high_ram_cpu` (~83 GB RAM + /content/scratch NVMe) is recommended for `ontology_compile_q42` / `ontology_factory_wave` so NVIDIA A100 Compute Units are never wasted."
                        .to_owned(),
                )
            } else {
                None
            };
            Ok(HardwareRoutingDecision {
                routine_or_wave: routine_or_wave.to_owned(),
                hardware_profile: profile,
                recommended_profile: recommended,
                allowed: true,
                warning,
                reason: "Admitted on NVIDIA A100/L4 (`cuda`, `wgsl-forge-cuda`, `coopmat`, Vulkan `RAY_QUERY`, `nvml`).".into(),
            })
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainOfTitleDecision {
    pub valid: bool,
    pub spdx_license: String,
    pub license_tier: String,
    pub anatomy_clean_title_enforced: bool,
}

/// Pre-flight Clean Chain-of-Title check against `source-asset-licensing.n3`,
/// `CONTRACT-AND-IP-ARCHITECTURE.md`, Permissive Commons, and CC-BY-NC-ND-4.0 rules
/// before spending Google Colab Compute Units.
pub fn validate_pre_flight_chain_of_title(
    spdx_license: Option<&str>,
    attribution_notice: Option<&str>,
    origin_uri: Option<&str>,
    domain: Option<&str>,
    wave_preset: Option<&str>,
    require_explicit: bool,
) -> Result<ChainOfTitleDecision, String> {
    let spdx_trimmed = spdx_license.map(str::trim).filter(|s| !s.is_empty());
    let attr_trimmed = attribution_notice.map(str::trim).filter(|s| !s.is_empty());

    if require_explicit && (spdx_trimmed.is_none() || attr_trimmed.is_none()) {
        return Err(
            "Pre-flight Clean Chain-of-Title check failed: explicit `spdx_license` and `attribution_notice` are required before spending Compute Units (source-asset-licensing.n3)."
                .into(),
        );
    }

    if let Some(notice) = attr_trimmed {
        let lower = notice.to_ascii_lowercase();
        if lower.contains("sovereign") {
            return Err(
                "Pre-flight vocabulary gate failed: replace \"sovereign\" / \"self-sovereign\" with human-rights agreement vocabulary (human dignity, human agency, natural person, moral rights, Permissive Commons)."
                    .into(),
            );
        }
    }

    let is_anatomy_clean_title = wave_preset
        .map(|p| p.eq_ignore_ascii_case("wellfair_human_anatomy_atlas"))
        .unwrap_or(false)
        || domain
            .map(|d| d.eq_ignore_ascii_case("anatomy") || d.eq_ignore_ascii_case("wellfair"))
            .unwrap_or(false);

    if is_anatomy_clean_title {
        if let Some(origin) = origin_uri.map(|o| o.trim().to_ascii_lowercase()) {
            for blocked in [
                "z-anatomy",
                "bodyparts3d",
                "humanatlas.io",
                "lod.humanatlas.io",
                "totalsegmentator",
            ] {
                if origin.contains(blocked) {
                    return Err(format!(
                        "Pre-flight Clean Chain-of-Title check failed: third-party anatomy source `{origin}` is forbidden under Segment 2 §1.3 clean first-party derivation rules."
                    ));
                }
            }
        }
    }

    let effective_spdx = spdx_trimmed.unwrap_or("CC-BY-NC-ND-4.0");
    let upper = effective_spdx.to_ascii_uppercase();

    if upper.contains("CC-BY-SA")
        || upper.contains("CC-BY-NC-SA")
        || upper == "CC-BY-NC-4.0"
        || upper.starts_with("GPL")
        || upper.starts_with("AGPL")
        || matches!(
            upper.as_str(),
            "PROPRIETARY" | "ALLRIGHTSRESERVED" | "ALL-RIGHTS-RESERVED" | "UNLICENSED" | "UNKNOWN" | "NOASSERTION"
        )
    {
        return Err(format!(
            "Pre-flight Clean Chain-of-Title check failed: license `{effective_spdx}` cannot cleanly enter CC-BY-NC-ND-4.0 / Permissive Commons derivation."
        ));
    }

    if is_anatomy_clean_title && (upper == "CC-BY-4.0" || upper == "CC-BY-3.0") {
        return Err(format!(
            "Pre-flight Clean Chain-of-Title check failed for Human Anatomy Atlas: third-party `{effective_spdx}` meshes/textures are prohibited (use Public Domain, CC0-1.0, CC-BY-NC-ND-4.0, PC-PAYDOWN-1.0, or MIT/Apache-2.0)."
        ));
    }

    let tier = match upper.as_str() {
        "CC-BY-NC-ND-4.0" => "AuthorMoralRightsQualiaCcByNcNd",
        "PC-PAYDOWN-1.0" | "PERMISSIVECOMMONSPAYDOWN" => "PermissiveCommonsPaydown",
        "PERPETUAL-ROYALTY-1.0" | "PERPETUALCREATIVEROYALTY" => "PerpetualCreativeRoyalty",
        "SPC" | "SPC-SANCTUARY-1.0" | "SANCTUARYPROTECTED" => "SanctuaryProtected",
        "CC0-1.0" | "CC0" | "PDM-1.0" | "PUBLICDOMAIN" | "17-USC-105" | "MIT" | "APACHE-2.0"
        | "BSD-3-CLAUSE" | "BSD-2-CLAUSE" | "CC-BY-4.0" => "UpstreamPermissiveOpen",
        other => {
            return Err(format!(
                "Pre-flight Clean Chain-of-Title check failed: unrecognized or unverified license identifier `{other}`."
            ));
        }
    };

    Ok(ChainOfTitleDecision {
        valid: true,
        spdx_license: effective_spdx.to_owned(),
        license_tier: tier.to_owned(),
        anatomy_clean_title_enforced: is_anatomy_clean_title,
    })
}

/// Validate a reported `ColabMechanicalGateReport` fail-closed at `ingest` time.
pub fn validate_mechanical_gate_report(
    routine: &str,
    hardware_profile: Option<ColabHardwareProfile>,
    gate: &ColabMechanicalGateReport,
) -> Result<(), String> {
    if !gate.prolog_sentinel_42mib_zero_heap_verified {
        return Err(
            "Mechanical gate failed: 42 MiB Prolog Sentinel zero-heap check (`prolog_sentinel_42mib_zero_heap_verified`) reported false"
                .into(),
        );
    }
    if gate.peak_sentinel_arena_bytes > PROLOG_SENTINEL_MAX_BYTES {
        return Err(format!(
            "Mechanical gate failed: peak_sentinel_arena_bytes ({}) exceeds 42 MiB Prolog Sentinel ceiling ({PROLOG_SENTINEL_MAX_BYTES} bytes)",
            gate.peak_sentinel_arena_bytes
        ));
    }
    if !gate.multi_backend_wgsl_webgl2_verified {
        return Err(
            "Mechanical gate failed: multi-backend WGSL/WebGL2 verification (`<= 14` texture units, 256B `ResidentAssetEntryGpu`, `NoContraction`) reported false"
                .into(),
        );
    }
    if let Some(units) = gate.webgl2_texture_units_used {
        if units > WEBGL2_MAX_TEXTURE_UNITS {
            return Err(format!(
                "Mechanical gate failed: webgl2_texture_units_used ({units}) exceeds limit ({WEBGL2_MAX_TEXTURE_UNITS})"
            ));
        }
    }
    if let Some(stride) = gate.resident_asset_entry_gpu_bytes {
        if stride != RESIDENT_ASSET_ENTRY_GPU_BYTES {
            return Err(format!(
                "Mechanical gate failed: resident_asset_entry_gpu_bytes ({stride}) must equal {RESIDENT_ASSET_ENTRY_GPU_BYTES} bytes"
            ));
        }
    }
    if gate.ieee_strict_no_contraction_verified == Some(false) {
        return Err("Mechanical gate failed: `NoContraction` / ieee_strict_math check failed".into());
    }
    if !gate.epistemic_vis_only_gate_verified {
        return Err(
            "Mechanical gate failed: Schema 134 epistemic `VIS_ONLY` gate check reported false"
                .into(),
        );
    }
    if !gate.domain_invariant_sweeps_verified {
        return Err(
            "Mechanical gate failed: domain invariant sweeps (cavity enclosure / QuadBvh64 clearance / dead-load equilibrium / CRS seam) reported false"
                .into(),
        );
    }
    if !gate.whole_file_crc32c_verified {
        return Err("Mechanical gate failed: whole-file CRC-32C check reported false".into());
    }
    let requires_vulkan_raymarch = is_3d_routine(routine)
        || routine == "domain_3d_master_wave"
        || hardware_profile == Some(ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan);
    if requires_vulkan_raymarch && !gate.vulkan_holo_raymarch_verified {
        return Err(
            "Mechanical gate failed: Etalon Vulkan HOLO `<32`-step raymarch check reported false"
                .into(),
        );
    }
    Ok(())
}

/// Catalog of supported Google Colab Ultra heavy-compute burst routines with decision guidance.
pub fn routines_catalog_json() -> Value {
    let pins_val = load_and_verify_toolchain_pins()
        .map(|p| serde_json::to_value(p).unwrap_or(Value::Null))
        .unwrap_or(Value::Null);

    json!({
        "schema": "synth.colab-routines/v1",
        "wave_protocol": COLAB_WAVE_SCHEMA_V2,
        "decision_matrix": {
            "complex_topology_cavities_and_open_surfaces": "trellis2_image_to_3d (or trellis2_multiview_to_3d when 2..4 views exist)",
            "retexture_existing_synth_vibe_mesh_or_clean_cad_surface": "hunyuan3d_shape_and_pbr (pass mesh_path + image_path with mode='pbr_only' to bake delighted 4K PBR maps onto an existing Synth mesh, or mode='shape_and_pbr' for full DiT generation)",
            "articulated_or_multi_part_scene_assembly_aref_inst": "partcrafter_decompose_3d (decomposes a concept image or mesh into distinct semantic part nodes -> Synth Mode-A Archetype .10d + Mode-B instances/*.10d AREF/INST)",
            "automatic_skeletal_rigging_and_skinning_skl1_klod": "unirig_auto_skeleton (predicts kinematic bone tree + per-vertex skinning weights -> .10d SKL1/SKL2 + KLOD0..KLOD3)",
            "online_or_massive_ontology_to_q42_derivative": "ontology_compile_q42 (runs QualiaDB/Synth CLI on 83 GB High-RAM + NVMe /content/scratch to fetch online OWL/RDF/N3 or BioPortal acronym, refactor, and compile into verified .q42 + _refs.ttl + _shapes.shacl.ttl + _rules.n3)",
            "domain_3d_master_wave": "6-stage NVMe->Drive checkpointed wave on Profile A (NVIDIA CUDA/Vulkan) for Biosphere, Made-World, Cosmos, and Priority #1 Wellfair Human Anatomy Atlas (`KLOD0..KLOD3`, `SSM`, chromophore `.emf` v4, `.m64`)",
            "ontology_factory_wave": "6-stage NVMe->Drive checkpointed wave on Profile B (~83 GB High-RAM CPU) for Bio2RDF/BioPortal/legislation/GIS -> sharded .q42 + .qar (never wastes A100 Compute Units)",
            "multiscale_sim_bake_wave": "6-stage L0-L6 continuum bake (Profile A) or pure dense OpenXLA L6QuantumPhysics tensor batch (Profile C Google TPU)",
            "model_vault_p64_wave": "6-stage .p64 model vault quantization and integrity sealing"
        },
        "routines": [
            {
                "id": "trellis2_image_to_3d",
                "title": "Microsoft TRELLIS.2-4B Single-Image to 3D O-Voxel & 4K PBR",
                "model_id": "microsoft/TRELLIS.2-4B",
                "model_license": "MIT",
                "when_to_use": "Best for complex non-manifold/open-surface topology, internal cavities, botanical foliage, perforated anatomy, and volumetric O-Voxel + 4K PBR generation from a single reference image.",
                "recommended_gpu": "NVIDIA A100 (40GB/80GB) or NVIDIA L4 (24GB)",
                "min_vram_gib": 24,
                "inputs": ["image_path (under SYNTH_INPUT_ROOT, <= 32 MiB)"],
                "outputs": ["output.glb", "output.ovoxel.json (multi-segment M64HoloRecord clusters + VOX0 DAG nodes)", "receipt.json"],
                "local_handoff": "convert_3d_with_provenance -> {stem}-archetype.10d (HOLO 0x0306 + CBLD + PROV) + {stem}-provenance.n3 + manifest.q42.yaml (L0-L6) + .synth/changelog.json"
            },
            {
                "id": "trellis2_multiview_to_3d",
                "title": "Microsoft TRELLIS.2-4B Multi-View (2..4 Images) to 3D O-Voxel & 4K PBR",
                "model_id": "microsoft/TRELLIS.2-4B",
                "model_license": "MIT",
                "when_to_use": "Best when 2..4 orthographic or multi-angle reference views exist and strict 3D silhouette/proportion fidelity is required alongside O-Voxel volumetric field extraction.",
                "recommended_gpu": "NVIDIA A100 (40GB/80GB) or NVIDIA L4 (24GB)",
                "min_vram_gib": 24,
                "inputs": ["image_paths (2..=4 images under SYNTH_INPUT_ROOT, each <= 32 MiB)"],
                "outputs": ["output.glb", "output.ovoxel.json", "receipt.json"],
                "local_handoff": "convert_3d_with_provenance -> {stem}-archetype.10d (HOLO 0x0306 + CBLD + PROV) + {stem}-provenance.n3 + manifest.q42.yaml (L0-L6) + .synth/changelog.json"
            },
            {
                "id": "hunyuan3d_shape_and_pbr",
                "title": "Tencent Hunyuan3D-2.1 Decoupled DiT Shape Generation & Delighted PBR Texture Baking",
                "model_id": "tencent/Hunyuan3D-2.1",
                "model_license": "Apache-2.0",
                "when_to_use": "Best for (1) mode='pbr_only': baking delighted 4K PBR albedo/normal/roughness/metallic maps onto an existing parametric Synth .vibe mesh (`mesh_path`), or (2) mode='shape_and_pbr': crisp hard-surface/organic watertight shape generation with illumination-invariant PBR maps.",
                "recommended_gpu": "NVIDIA A100 (40GB/80GB) or NVIDIA L4 (24GB)",
                "min_vram_gib": 20,
                "inputs": ["image_path (reference appearance image)", "optional mesh_path (.glb/.obj under SYNTH_INPUT_ROOT when mode='pbr_only')"],
                "outputs": ["output.glb", "receipt.json"],
                "local_handoff": "convert_3d_with_provenance -> {stem}-archetype.10d (HOLO 0x0306 + MAT1 PBR + CBLD + PROV) + {stem}-provenance.n3 + manifest.q42.yaml (L0-L6) + .synth/changelog.json"
            },
            {
                "id": "partcrafter_decompose_3d",
                "title": "PartCrafter / HoloPart Compositional Multi-Part 3D Decomposition (Two-Tier AREF/INST)",
                "model_id": "wgsxm/PartCrafter",
                "model_license": "MIT",
                "when_to_use": "Best for machinery, furniture, buildings, or articulated assemblies that must be decomposed into N distinct semantic sub-parts (`target_parts`: 2..64) so Synth's converter seals Mode-A Archetype `.10d` + Mode-B `instances/*.10d` (`AREF`/`INST` PGA motor transforms) instead of a monolithic triangle soup.",
                "recommended_gpu": "NVIDIA A100 (40GB/80GB) or NVIDIA L4 (24GB)",
                "min_vram_gib": 24,
                "inputs": ["image_path or mesh_path (under SYNTH_INPUT_ROOT)", "optional target_parts (2..=64, default 8)"],
                "outputs": ["output.glb (multi-node hierarchical glTF 2.0 scene)", "output.parts.json", "receipt.json"],
                "local_handoff": "convert_3d_with_provenance -> Mode-A {stem}-archetype.10d + Mode-B instances/*.10d (AREF/INST) + {stem}-provenance.n3 + manifest.q42.yaml (L0-L6)"
            },
            {
                "id": "unirig_auto_skeleton",
                "title": "UniRig / RigAnything Autoregressive Skeletal Hierarchy & Skinning Weight Prediction",
                "model_id": "VAST-AI-Research/UniRig",
                "model_license": "MIT",
                "when_to_use": "Best when a static 3D mesh (`mesh_path`) of a creature, human, plant, or articulated mechanism needs an automatic topological bone hierarchy and per-vertex skinning weights (`JOINTS_0`, `WEIGHTS_0`) for `.10d` `SKL1`/`SKL2` and `KLOD0`..`KLOD3`.",
                "recommended_gpu": "NVIDIA L4 (24GB) or NVIDIA A100 (40GB/80GB)",
                "min_vram_gib": 16,
                "inputs": ["mesh_path (.glb/.obj under SYNTH_INPUT_ROOT)", "optional max_joints (2..=256, default 64)"],
                "outputs": ["output.glb (rigged glTF 2.0 with skin + joints + weights)", "output.skeleton.json", "receipt.json"],
                "local_handoff": "convert_3d_with_provenance -> {stem}-archetype.10d (HOLO 0x0306 + SKL1/SKL2 + CBLD + PROV) + {stem}-provenance.n3 + manifest.q42.yaml"
            },
            {
                "id": "ontology_compile_q42",
                "title": "QualiaDB / Synth CLI High-RAM (83 GB) Online Ontology Fetch, OWL Refactoring & .q42 Compilation",
                "model_id": "qualia-core-db/q42-compiler",
                "model_license": "CC-BY-NC-ND-4.0",
                "when_to_use": "Best for fetching large online ontologies (via `source_url` or BioPortal `acronym` such as FMA, CHEBI, GO, ENVO, SNOMED) or local multi-GB RDF/OWL/N3 dumps and running the Linux `synth` / QualiaDB CLI on Colab's 83 GB System RAM + NVMe `/content/scratch` to produce the canonical `.q42` derivative (`{out_q42}`, `_refs.ttl`, `_shapes.shacl.ttl`, `_rules.n3`).",
                "recommended_gpu": "Colab High-RAM CPU Runtime (~83 GB System RAM + NVMe /content/scratch)",
                "recommended_hardware_profile": "profile_b_high_ram_cpu",
                "min_vram_gib": 0,
                "inputs": ["acronym (BioPortal), source_url (online OWL/RDF/TTL/N3 URL), or source_path (under SYNTH_INPUT_ROOT)"],
                "outputs": ["{out_q42} (or {stem}-root.q42 + {stem}-0000.q42 shard set)", "_refs.ttl", "_shapes.shacl.ttl", "_rules.n3", "receipt.json"],
                "local_handoff": "verify_volume_set_from_root / Q42 header & SHA-256 verification -> SYNTH_OUTPUT_ROOT + optional daemon_graph ingestion"
            }
        ],
        "waves": [
            {
                "id": "domain_3d_master_wave",
                "protocol": COLAB_WAVE_SCHEMA_V2,
                "title": "6-Stage Multi-Resolution 3D Open Master + Holographic .10d v2 / .hmc Wave",
                "recommended_hardware_profile": "profile_a_nvidia_gpu_cuda_vulkan",
                "supported_hardware_profiles": ["profile_a_nvidia_gpu_cuda_vulkan"],
                "stages": COLAB_WAVE_STAGES,
                "checkpoint_mode": "atomic_nvme_scratch_to_drive",
                "presets": ["wellfair_human_anatomy_atlas"]
            },
            {
                "id": "ontology_factory_wave",
                "protocol": COLAB_WAVE_SCHEMA_V2,
                "title": "6-Stage Native QualiaDB 83 GB High-RAM Ontology Factory (.q42 / .qar)",
                "recommended_hardware_profile": "profile_b_high_ram_cpu",
                "supported_hardware_profiles": ["profile_b_high_ram_cpu", "profile_a_nvidia_gpu_cuda_vulkan"],
                "stages": COLAB_WAVE_STAGES,
                "checkpoint_mode": "atomic_nvme_scratch_to_drive",
                "presets": ["wellfair_human_anatomy_atlas"]
            },
            {
                "id": "multiscale_sim_bake_wave",
                "protocol": COLAB_WAVE_SCHEMA_V2,
                "title": "6-Stage Multi-Scale Physics (L0-L6) & Chromophore/Density Bake Wave",
                "recommended_hardware_profile": "profile_a_nvidia_gpu_cuda_vulkan",
                "supported_hardware_profiles": ["profile_a_nvidia_gpu_cuda_vulkan", "profile_b_high_ram_cpu", "profile_c_google_tpu_openxla"],
                "tpu_profile_c_constraint": "Admits pure dense OpenXLA / L6QuantumPhysics tensor contractions only (no CUDA/Vulkan/RAY_QUERY)",
                "stages": COLAB_WAVE_STAGES,
                "checkpoint_mode": "atomic_nvme_scratch_to_drive",
                "presets": ["wellfair_human_anatomy_atlas"]
            },
            {
                "id": "model_vault_p64_wave",
                "protocol": COLAB_WAVE_SCHEMA_V2,
                "title": "6-Stage Local AI Vault (.p64) Quantization & Integrity Sealing Wave",
                "recommended_hardware_profile": "profile_a_nvidia_gpu_cuda_vulkan",
                "supported_hardware_profiles": ["profile_a_nvidia_gpu_cuda_vulkan", "profile_b_high_ram_cpu", "profile_c_google_tpu_openxla"],
                "stages": COLAB_WAVE_STAGES,
                "checkpoint_mode": "atomic_nvme_scratch_to_drive"
            }
        ],
        "presets": {
            "wellfair_human_anatomy_atlas": wellfair_human_anatomy_atlas_preset_json()
        },
        "hardware_profiles": {
            "profile_a_nvidia_gpu_cuda_vulkan": {
                "title": ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan.display_title(),
                "accelerators": ["NVIDIA A100 40GB/80GB (Tensor Cores)", "NVIDIA L4 24GB (Tensor + RT Cores)"],
                "features": ["cuda", "wgsl-forge-cuda", "coopmat", "vulkan RAY_QUERY", "nvml"],
                "admitted": ["trellis2_*", "hunyuan3d_shape_and_pbr", "partcrafter_decompose_3d", "unirig_auto_skeleton", "domain_3d_master_wave", "multiscale_sim_bake_wave", "model_vault_p64_wave"]
            },
            "profile_b_high_ram_cpu": {
                "title": ColabHardwareProfile::ProfileBHighRamCpu.display_title(),
                "resources": "~83 GB System RAM + NVMe /content/scratch",
                "admitted": ["ontology_compile_q42", "ontology_factory_wave", "model_vault_p64_wave"],
                "refused": ["trellis2_*", "hunyuan3d_shape_and_pbr", "partcrafter_decompose_3d", "unirig_auto_skeleton", "domain_3d_master_wave", "CUDA/Vulkan/RAY_QUERY"],
                "note": "Recommended for multi-GB Bio2RDF/BioPortal/legislation/GIS .q42 compilation so A100 GPU Compute Units are never wasted."
            },
            "profile_c_google_tpu_openxla": {
                "title": ColabHardwareProfile::ProfileCGoogleTpuOpenxla.display_title(),
                "resources": "Google TPU v5e / v6e Trillium (OpenXLA-Only)",
                "admitted": ["multiscale_sim_bake_wave (L6QuantumPhysics / OpenXLA dense batch only)", "model_vault_p64_wave (OpenXLA pre-compute only)"],
                "refused": ["All 3D generation", "domain_3d_master_wave", "Etalon Vulkan RAY_QUERY", "nvdiffrast", "O-Voxel", "CUDA", "ontology_compile_q42", "ontology_factory_wave"]
            }
        },
        "toolchain_bundle": pins_val,
    })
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
        "toolchain_pins" | "pins" => toolchain_pins_report_json(),
        "configure" | "config" => configure_colab(arg),
        "status" => colab_status(arg),
        "export_notebook" | "notebook" => export_colab_notebook(arg),
        "colab_mcp_cells" | "mcp_cells" => export_colab_mcp_cells(),
        "submit" | "run" => submit_colab_job(mcp, arg),
        "schedule" => schedule_colab_job(mcp, arg),
        "list_schedules" | "schedules" => list_colab_schedules(),
        "tick_schedules" | "tick-schedules" => tick_scheduled_jobs(arg),
        "cancel_schedule" | "cancel-schedule" => cancel_colab_schedule(arg),
        "poll" | "get" => poll_colab_job(mcp, arg),
        "ingest" | "fetch" => ingest_colab_job(mcp, arg),
        "promote_staged" | "promote" => promote_staged_colab_job(mcp, arg),
        "list_jobs" | "list" => list_colab_jobs(),
        "cancel" => cancel_colab_job(arg),
        other => Err(format!(
            "Unknown synth_colab action `{other}`; expected status|configure|routines|toolchain_pins|submit|schedule|list_schedules|tick_schedules|cancel_schedule|poll|ingest|promote_staged|list_jobs|cancel|export_notebook|colab_mcp_cells"
        )),
    }
}

fn configure_colab(arg: ColabArg) -> Result<Value, String> {
    let mut cfg = load_colab_config();
    if let Some(t) = arg.transport.as_deref() {
        let mode = t.trim().to_ascii_lowercase();
        if !matches!(mode.as_str(), "auto" | "http" | "drive_queue") {
            return Err("transport must be one of: auto, http, drive_queue".into());
        }
        cfg.transport = mode;
    }
    if let Some(url) = arg.endpoint_url.as_deref() {
        if url.trim().is_empty() || url.trim().eq_ignore_ascii_case("none") {
            cfg.endpoint_url = None;
        } else {
            let valid = validate_worker_endpoint_url(url)?;
            cfg.endpoint_url = Some(valid);
        }
    }
    if let Some(dq) = arg.drive_queue_dir.as_deref() {
        let trimmed = dq.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
            cfg.drive_queue_dir = None;
        } else {
            if trimmed.contains("..") {
                return Err("drive_queue_dir must not contain '..'".into());
            }
            let p = PathBuf::from(trimmed);
            fs::create_dir_all(p.join("queue").join("pending"))
                .and_then(|_| fs::create_dir_all(p.join("queue").join("running")))
                .and_then(|_| fs::create_dir_all(p.join("queue").join("completed")))
                .and_then(|_| fs::create_dir_all(p.join("queue").join("checkpoints")))
                .map_err(|e| format!("Failed to initialize Drive queue folders under {trimmed}: {e}"))?;
            cfg.drive_queue_dir = Some(trimmed.to_owned());
        }
    }
    if let Some(idle) = arg.idle_timeout_minutes {
        if !(1..=1440).contains(&idle) {
            return Err("idle_timeout_minutes must be between 1 and 1440".into());
        }
        cfg.idle_timeout_minutes = idle;
    }
    cfg.updated_at_epoch_s = now_secs();

    store_colab_bookmark_and_secret(cfg.endpoint_url.as_deref(), arg.api_token.as_deref())?;
    save_colab_config(&cfg)?;

    Ok(json!({
        "schema": "synth.colab-config-receipt/v1",
        "status": "ok",
        "transport": cfg.transport,
        "endpoint_url": cfg.endpoint_url,
        "api_token_configured": resolve_colab_api_token().is_some(),
        "drive_queue_dir": cfg.drive_queue_dir,
        "idle_timeout_minutes": cfg.idle_timeout_minutes,
    }))
}

fn colab_status(arg: ColabArg) -> Result<Value, String> {
    let cfg = load_colab_config();
    let has_token = resolve_colab_api_token().is_some();
    let endpoint = arg.endpoint_url.as_deref().or(cfg.endpoint_url.as_deref());
    let mut remote_health = Value::Null;
    if let Some(url) = endpoint {
        if let Ok(valid_url) = validate_worker_endpoint_url(url) {
            let health_url = format!("{valid_url}/health");
            let pq_agent = crate::pq_tls::agent(
                Duration::from_secs(5),
                5,
                "Webizen-AI-Synth/0.1 (+https://github.com/mediaprophet/synth)",
            );
            let mut req = pq_agent.get(&health_url);
            if let Some(tok) = resolve_colab_api_token() {
                req = req.set("Authorization", &format!("Bearer {tok}"));
            }
            remote_health = match req.call() {
                Ok(resp) => resp
                    .into_string()
                    .ok()
                    .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                    .unwrap_or_else(|| json!({"reachable": true})),
                Err(_) => json!({"reachable": false, "note": "Colab HTTP tunnel not currently reachable"}),
            };
        }
    }

    let drive_status = if let Some(dq) = cfg.drive_queue_dir.as_deref() {
        let p = Path::new(dq);
        let pending_count = fs::read_dir(p.join("queue").join("pending"))
            .map(|rd| rd.flatten().count())
            .unwrap_or(0);
        let completed_count = fs::read_dir(p.join("queue").join("completed"))
            .map(|rd| rd.flatten().count())
            .unwrap_or(0);
        let checkpoint_count = fs::read_dir(p.join("queue").join("checkpoints"))
            .map(|rd| rd.flatten().count())
            .unwrap_or(0);
        json!({
            "configured": true,
            "root": dq,
            "exists": p.is_dir(),
            "pending_jobs": pending_count,
            "completed_jobs": completed_count,
            "checkpointed_waves": checkpoint_count,
        })
    } else {
        json!({"configured": false})
    };

    let toolchain_pins = load_and_verify_toolchain_pins()
        .map(|p| serde_json::to_value(p).unwrap_or(Value::Null))
        .unwrap_or(Value::Null);

    Ok(json!({
        "schema": "synth.colab-status/v1",
        "wave_protocol": COLAB_WAVE_SCHEMA_V2,
        "bookmark_id": COLAB_BOOKMARK_ID,
        "transport": cfg.transport,
        "endpoint_url": cfg.endpoint_url,
        "api_token_configured": has_token,
        "idle_timeout_minutes": cfg.idle_timeout_minutes,
        "drive_queue": drive_status,
        "remote_health": remote_health,
        "schedules": schedules_summary(),
        "notebook_path": r"C:\github\synth\vendor\colab\synth_colab_ultra_worker.ipynb",
        "worker_script_path": r"C:\github\synth\vendor\colab\colab_worker.py",
        "manifest_pins_path": r"C:\github\synth\vendor\colab\manifest-pins.json",
        "manifest_pins_sha256": sha256_hex(EMBEDDED_COLAB_MANIFEST_PINS_JSON.as_bytes()),
        "toolchain_pins": toolchain_pins,
    }))
}

fn export_colab_notebook(arg: ColabArg) -> Result<Value, String> {
    let _ = load_and_verify_toolchain_pins()?;
    let target_dir = if let Some(custom) = arg.notebook_out_path.as_deref() {
        if custom.contains("..") {
            return Err("notebook_out_path must not contain '..'".into());
        }
        PathBuf::from(custom)
    } else {
        colab_inbox_root()?.join("exported-notebook")
    };
    fs::create_dir_all(&target_dir).map_err(|e| format!("Failed to create notebook export dir: {e}"))?;
    let nb_path = target_dir.join("synth_colab_ultra_worker.ipynb");
    let py_path = target_dir.join("colab_worker.py");
    let pins_path = target_dir.join("manifest-pins.json");
    fs::write(&nb_path, EMBEDDED_COLAB_NOTEBOOK_IPYNB.as_bytes())
        .map_err(|e| format!("Failed to write notebook: {e}"))?;
    fs::write(&py_path, EMBEDDED_COLAB_WORKER_PY.as_bytes())
        .map_err(|e| format!("Failed to write colab_worker.py: {e}"))?;
    fs::write(&pins_path, EMBEDDED_COLAB_MANIFEST_PINS_JSON.as_bytes())
        .map_err(|e| format!("Failed to write manifest-pins.json: {e}"))?;

    Ok(json!({
        "schema": "synth.colab-notebook-export/v1",
        "status": "ok",
        "notebook_path": nb_path,
        "worker_script_path": py_path,
        "manifest_pins_path": pins_path,
        "notebook_sha256": sha256_hex(EMBEDDED_COLAB_NOTEBOOK_IPYNB.as_bytes()),
        "worker_script_sha256": sha256_hex(EMBEDDED_COLAB_WORKER_PY.as_bytes()),
        "manifest_pins_sha256": sha256_hex(EMBEDDED_COLAB_MANIFEST_PINS_JSON.as_bytes()),
    }))
}

/// Emit the ready-to-execute Python code cells, `manifest-pins.json`, and `colab_worker.py` source
/// so Antigravity / `Poet` / `googlecolab/colab-mcp` (`colab-mcp`) can provision `manifest-pins.json`,
/// mount `/content/scratch` NVMe + Drive atomic checkpointing, detect `Profile A / B / C`, enable
/// `NVML` joule sampling, and run the 6-stage `synth.colab-wave/v2` worker via live kernel execution.
fn export_colab_mcp_cells() -> Result<Value, String> {
    let _ = load_and_verify_toolchain_pins()?;
    let pins_py_literal =
        serde_json::to_string(EMBEDDED_COLAB_MANIFEST_PINS_JSON).map_err(|e| e.to_string())?;

    let cell0_md = concat!(
        "# Webizen AI Synth — `synth.colab-wave/v2` Multi-Profile Burst Worker\n",
        "**Copyright (c) 2026 Timothy Charles Holborn** | **CC BY-NC-ND 4.0**\n\n",
        "- **100% Native QualiaDB & Etalon Exclusivity:** Zero third-party RDF stores.\n",
        "- **Hardware Profiles:** `Profile A` (NVIDIA A100/L4 CUDA + Vulkan RAY_QUERY + NVML), ",
        "`Profile B` (~83 GB High-RAM CPU + NVMe `/content/scratch`), ",
        "`Profile C` (Google TPU OpenXLA-Only for `L6QuantumPhysics` dense contractions).\n",
        "- **6-Stage Checkpointed Wave Protocol (`synth.colab-wave/v2`):** ",
        "`01_ingest` -> `02_geometry_lod` -> `03_surface_emf` -> `04_fields_m64_holo` -> `05_qualia_seal` -> `06_etalon_sentinel_gate`."
    );

    let cell1_mount_and_detect = r#"# CELL 1: Mount Drive, Provision NVMe /content/scratch & Drive Checkpoints, and Detect Profile A / B / C
import os, shutil, subprocess
from pathlib import Path
from google.colab import drive

drive.mount('/content/drive')
DRIVE_ROOT = Path('/content/drive/MyDrive/Synth-Colab-Ultra')
CACHE_ROOT = DRIVE_ROOT / 'cache'
WHEELS_CACHE = CACHE_ROOT / 'wheels'
HF_CACHE = CACHE_ROOT / 'huggingface'
BIN_CACHE = CACHE_ROOT / 'bin'
SCRATCH_DIR = Path('/content/scratch')

for d in (
    WHEELS_CACHE,
    HF_CACHE,
    BIN_CACHE,
    DRIVE_ROOT / 'queue' / 'pending',
    DRIVE_ROOT / 'queue' / 'running',
    DRIVE_ROOT / 'queue' / 'completed',
    DRIVE_ROOT / 'queue' / 'checkpoints',
    SCRATCH_DIR,
):
    d.mkdir(parents=True, exist_ok=True)

os.environ['HF_HOME'] = str(HF_CACHE)
os.environ['TORCH_HOME'] = str(CACHE_ROOT / 'torch')
os.environ['QUALIA_INGEST_SCRATCH'] = str(SCRATCH_DIR)

# Detect Profile A (NVIDIA CUDA/Vulkan) vs Profile B (High-RAM CPU) vs Profile C (Google TPU OpenXLA)
gpu_info = ''
try:
    gpu_info = subprocess.check_output(
        ['nvidia-smi', '--query-gpu=name,memory.total', '--format=csv,noheader'],
        stderr=subprocess.DEVNULL,
    ).decode().strip()
except Exception:
    gpu_info = ''

if gpu_info:
    HARDWARE_PROFILE = 'profile_a_nvidia_gpu_cuda_vulkan'
elif os.environ.get('COLAB_TPU_ADDR') or os.environ.get('TPU_NAME'):
    HARDWARE_PROFILE = 'profile_c_google_tpu_openxla'
else:
    HARDWARE_PROFILE = 'profile_b_high_ram_cpu'

os.environ['SYNTH_COLAB_HARDWARE_PROFILE'] = HARDWARE_PROFILE
scratch_usage = shutil.disk_usage(SCRATCH_DIR)
print(f'[Synth Colab v2] Hardware Profile: {HARDWARE_PROFILE}')
print(f'[Synth Colab v2] NVMe Scratch: {SCRATCH_DIR} ({scratch_usage.free // (1024**3)} GiB free)')
if gpu_info:
    print(f'[Synth Colab v2] NVIDIA GPU: {gpu_info}')"#;

    let cell2_pins_and_nvml = format!(
        r#"# CELL 2: Provision manifest-pins.json, Enable NVML Joule Sampling & Verify Pinned Linux x86_64 Toolchain
import json, os, subprocess, sys
from pathlib import Path

PINS_TEXT = {pins_py_literal}
for target in (Path('/content/manifest-pins.json'), Path('/content/drive/MyDrive/Synth-Colab-Ultra/cache/bin/manifest-pins.json')):
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(PINS_TEXT, encoding='utf-8')

pins = json.loads(PINS_TEXT)
print('Provisioned manifest-pins.json:', pins['schema'], 'cache_root=', pins['cache_root'])

# Install cached CUDA wheels if present (Profile A) and ensure pynvml for hardware NVML joule telemetry
cached_wheels = list(Path('/content/drive/MyDrive/Synth-Colab-Ultra/cache/wheels').glob('*.whl'))
if cached_wheels and os.environ.get('SYNTH_COLAB_HARDWARE_PROFILE') == 'profile_a_nvidia_gpu_cuda_vulkan':
    subprocess.run([sys.executable, '-m', 'pip', 'install', '--no-deps'] + [str(w) for w in cached_wheels], check=False)

try:
    import pynvml
    pynvml.nvmlInit()
    h = pynvml.nvmlDeviceGetHandleByIndex(0)
    mw = pynvml.nvmlDeviceGetPowerUsage(h)
    print(f'[Synth Colab NVML] Hardware power telemetry active: {{mw / 1000.0:.2f}} W')
    pynvml.nvmlShutdown()
except Exception:
    subprocess.run([sys.executable, '-m', 'pip', 'install', '-q', 'nvidia-ml-py'], check=False)

import colab_worker
toolchain_report = colab_worker.verify_toolchain_bundle(
    pins,
    Path('/content/drive/MyDrive/Synth-Colab-Ultra/cache/bin'),
    strict=False,
)
print('Toolchain verification report:', json.dumps(toolchain_report, indent=2))"#
    );

    let cell3_auth_and_watchdog = r#"# CELL 3: Configure Bearer Token & 30-Minute Idle Auto-Disconnect Watchdog
import os, secrets
from google.colab import userdata

try:
    token = userdata.get('SYNTH_COLAB_TOKEN')
except Exception:
    token = None

if not token:
    token = secrets.token_urlsafe(32)
    print('Generated ephemeral SYNTH_COLAB_TOKEN (save in Colab Secrets as SYNTH_COLAB_TOKEN for persistence).')

os.environ['SYNTH_COLAB_TOKEN'] = token
IDLE_TIMEOUT_MINUTES = 30
print(f'Bearer auth active. IdleWatchdog set to {IDLE_TIMEOUT_MINUTES} minutes.')
print('NVML joule sampling & 6-stage synth.colab-wave/v2 checkpointing enabled.')"#;

    let cell4_start_worker = r#"# CELL 4: Start the synth.colab-wave/v2 Dual-Transport Worker (HTTP + Drive Queue + NVMe Checkpoints + Gatekeeper)
import colab_worker

colab_worker.run_server(
    port=8099,
    work_root='/content/synth_colab_work',
    drive_root='/content/drive/MyDrive/Synth-Colab-Ultra',
    idle_timeout_minutes=IDLE_TIMEOUT_MINUTES,
    manifest_pins_path='/content/manifest-pins.json',
    strict_toolchain_boot=False,
)"#;

    let cells = vec![
        json!({"index": 0, "cell_type": "markdown", "source": cell0_md}),
        json!({"index": 1, "cell_type": "code", "source": cell1_mount_and_detect}),
        json!({"index": 2, "cell_type": "code", "source": cell2_pins_and_nvml}),
        json!({"index": 3, "cell_type": "code", "source": cell3_auth_and_watchdog}),
        json!({"index": 4, "cell_type": "code", "source": cell4_start_worker}),
    ];

    Ok(json!({
        "schema": "synth.colab-mcp-cells/v2",
        "wave_protocol": COLAB_WAVE_SCHEMA_V2,
        "toolchain_pins_schema": COLAB_TOOLCHAIN_PINS_SCHEMA,
        "colab_mcp_server": "uvx git+https://github.com/googlecolab/colab-mcp",
        "usage": "Use `colab-mcp` tools to write `/content/colab_worker.py` (from `worker_script_py`) and `/content/manifest-pins.json` (from `manifest_pins_json`), then execute `cells` in sequence on the Colab kernel to detect Profile A/B/C, mount `/content/scratch` NVMe + Drive checkpoints, enable NVML joule sampling, verify the pinned Linux x86_64 toolchain, and launch the 6-stage `synth.colab-wave/v2` worker.",
        "cells": cells,
        "manifest_pins_sha256": sha256_hex(EMBEDDED_COLAB_MANIFEST_PINS_JSON.as_bytes()),
        "manifest_pins_json": EMBEDDED_COLAB_MANIFEST_PINS_JSON,
        "worker_script_sha256": sha256_hex(EMBEDDED_COLAB_WORKER_PY.as_bytes()),
        "worker_script_py": EMBEDDED_COLAB_WORKER_PY,
    }))
}

/// Resolve a local file strictly through `mcp.input_root` when running under MCP,
/// or fall back to `SYNTH_INPUT_ROOT` when running via CLI.
fn resolve_confined_input_file(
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
    let env_root = std::env::var("SYNTH_INPUT_ROOT")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| r"C:\github".to_owned());
    let root = super::production::InputRoot::admit(Path::new(env_root.trim()))?;
    root.read(requested, max_bytes).map_err(|e| e.message)
}

fn resolve_confined_input_path_only(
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
    let env_root = std::env::var("SYNTH_INPUT_ROOT")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| r"C:\github".to_owned());
    let root = super::production::InputRoot::admit(Path::new(env_root.trim()))?;
    root.resolve_path(requested, max_bytes).map_err(|e| e.message)
}

/// Enforce Ecopunk biosphere production rules and verify any supplied `evidence_q42`
/// through `InputRoot`.
fn enforce_biosphere_gate_for_routine(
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

fn encode_base64(bytes: &[u8]) -> String {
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

fn is_3d_routine(routine: &str) -> bool {
    matches!(
        routine,
        "trellis2_image_to_3d"
            | "trellis2_multiview_to_3d"
            | "hunyuan3d_shape_and_pbr"
            | "partcrafter_decompose_3d"
            | "unirig_auto_skeleton"
    )
}

fn is_v2_wave(routine: &str) -> bool {
    matches!(
        routine,
        "domain_3d_master_wave"
            | "ontology_factory_wave"
            | "multiscale_sim_bake_wave"
            | "model_vault_p64_wave"
    )
}

fn model_metadata_for_routine(routine: &str) -> (&'static str, &'static str, &'static str) {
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

struct StagedColabJob {
    job_req: ColabJobRequest,
    local_job_dir: PathBuf,
    raw_input_files: Vec<(String, Vec<u8>)>,
    hardware_profile: ColabHardwareProfile,
    routing_decision: HardwareRoutingDecision,
    chain_of_title: ChainOfTitleDecision,
}

fn prepare_staged_colab_job(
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

    let mut inputs = Vec::new();
    let mut raw_input_files: Vec<(String, Vec<u8>)> = Vec::new();
    let params: Value;
    let mut conversion_context: Option<ColabConversionContext> = None;

    if is_3d_routine(&routine) || routine == "domain_3d_master_wave" {
        let resolution = arg.resolution.unwrap_or(1024);
        if !matches!(resolution, 512 | 1024 | 1536) {
            return Err("resolution must be 512, 1024, or 1536".into());
        }
        let decimation_target = arg.decimation_target.unwrap_or(DEFAULT_DECIMATION_TRIS);
        if !(MIN_DECIMATION_TRIS..=MAX_DECIMATION_TRIS).contains(&decimation_target) {
            return Err(format!(
                "decimation_target must be between {MIN_DECIMATION_TRIS} and {MAX_DECIMATION_TRIS} triangles to fit Synth's production16 mesh budget"
            ));
        }
        let texture_size = arg.texture_size.unwrap_or(2048);
        if !matches!(texture_size, 1024 | 2048 | 4096) {
            return Err("texture_size must be 1024, 2048, or 4096".into());
        }

        let auto_convert = auto_convert_default;
        let spdx = arg
            .spdx_license
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let attribution = arg
            .attribution_notice
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());

        if auto_convert && (spdx.is_none() || attribution.is_none()) {
            return Err(
                "auto_convert_10d=true requires explicit spdx_license and attribution_notice for the input reference image(s)/mesh to enforce source-asset-licensing.n3 high-water-mark provenance"
                    .into(),
            );
        }

        // Stage optional reference image(s)
        let mut requested_images: Vec<String> = Vec::new();
        if routine == "trellis2_image_to_3d" {
            let p = arg
                .image_path
                .as_deref()
                .ok_or("trellis2_image_to_3d requires image_path under SYNTH_INPUT_ROOT")?;
            requested_images.push(p.to_owned());
        } else if routine == "trellis2_multiview_to_3d" {
            let list = arg
                .image_paths
                .clone()
                .ok_or("trellis2_multiview_to_3d requires image_paths (2..=4 images)")?;
            if !(2..=4).contains(&list.len()) {
                return Err("trellis2_multiview_to_3d requires between 2 and 4 image_paths".into());
            }
            requested_images = list;
        } else {
            if let Some(list) = arg.image_paths.clone() {
                if !(2..=4).contains(&list.len()) {
                    return Err("image_paths must contain 2..=4 paths".into());
                }
                requested_images = list;
            } else if let Some(img) = arg.image_path.as_deref() {
                requested_images.push(img.to_owned());
            }
        }

        for (idx, req_p) in requested_images.iter().enumerate() {
            let (canonical, bytes) =
                resolve_confined_input_file(mcp, req_p, MAX_IMAGE_INPUT_BYTES)?;
            let ext = canonical
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("png")
                .to_ascii_lowercase();
            if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
                return Err(format!("Unsupported reference image extension .{ext}; use png, jpg, or webp"));
            }
            let fname = format!("input_{idx:02}.{ext}");
            let sha = sha256_hex(&bytes);
            inputs.push(ColabInputDescriptor {
                role: format!("reference_image_{idx}"),
                filename: fname.clone(),
                sha256: sha,
                bytes: bytes.len(),
                base64_payload: None,
            });
            raw_input_files.push((fname, bytes));
        }

        // Stage optional input 3D mesh (.glb/.obj/.stl)
        if let Some(req_mesh) = arg.mesh_path.as_deref() {
            let (canonical, bytes) =
                resolve_confined_input_file(mcp, req_mesh, 128 * 1024 * 1024)?;
            let ext = canonical
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("glb")
                .to_ascii_lowercase();
            if !matches!(ext.as_str(), "glb" | "gltf" | "obj" | "stl") {
                return Err(format!("Unsupported mesh_path extension .{ext}; use glb, obj, or stl"));
            }
            let fname = format!("input_mesh.{ext}");
            let sha = sha256_hex(&bytes);
            inputs.push(ColabInputDescriptor {
                role: "input_mesh".into(),
                filename: fname.clone(),
                sha256: sha,
                bytes: bytes.len(),
                base64_payload: None,
            });
            raw_input_files.push((fname, bytes));
        }

        // Routine-specific validation
        if routine == "hunyuan3d_shape_and_pbr" && requested_images.is_empty() {
            return Err("hunyuan3d_shape_and_pbr requires image_path (and optional mesh_path when mode='pbr_only')".into());
        }
        if routine == "partcrafter_decompose_3d" && requested_images.is_empty() && arg.mesh_path.is_none() {
            return Err("partcrafter_decompose_3d requires image_path or mesh_path under SYNTH_INPUT_ROOT".into());
        }
        if routine == "unirig_auto_skeleton" && arg.mesh_path.is_none() {
            return Err("unirig_auto_skeleton requires mesh_path (.glb/.obj under SYNTH_INPUT_ROOT)".into());
        }
        if routine == "domain_3d_master_wave" && requested_images.is_empty() && arg.mesh_path.is_none() {
            return Err("domain_3d_master_wave requires image_path, image_paths, or mesh_path under SYNTH_INPUT_ROOT".into());
        }

        let (model_id, _, _) = model_metadata_for_routine(&routine);
        let preset_meta = if arg.wave_preset.as_deref() == Some("wellfair_human_anatomy_atlas") {
            Some(wellfair_human_anatomy_atlas_preset_json())
        } else {
            None
        };
        params = json!({
            "model_id": model_id,
            "mode": arg.mode.as_deref().unwrap_or(match routine.as_str() {
                "hunyuan3d_shape_and_pbr" => if arg.mesh_path.is_some() { "pbr_only" } else { "shape_and_pbr" },
                "partcrafter_decompose_3d" => "decompose",
                "unirig_auto_skeleton" => "rig",
                _ => "shape_and_pbr",
            }),
            "target_parts": arg.target_parts.unwrap_or(8).clamp(2, 64),
            "max_joints": arg.max_joints.unwrap_or(64).clamp(2, 256),
            "resolution": resolution,
            "seed": arg.seed.unwrap_or(42),
            "decimation_target": decimation_target,
            "texture_size": texture_size,
            "remesh": arg.remesh.unwrap_or(true),
            "export_ovoxel_summary": arg.export_ovoxel_summary.unwrap_or(routine.starts_with("trellis2_") || routine == "domain_3d_master_wave"),
            "wave_preset": arg.wave_preset,
            "preset_metadata": preset_meta,
            "quality_profile": arg.quality_profile.as_deref().unwrap_or("production16"),
            "resume_from_checkpoint": arg.resume_from_checkpoint.unwrap_or(true),
            "packets": arg.packets,
            "require_vulkan_ray_query": arg.require_vulkan_ray_query.unwrap_or(routine == "domain_3d_master_wave"),
            "require_nvdiffrast": arg.require_nvdiffrast.unwrap_or(false),
            "require_ovoxel": arg.require_ovoxel.unwrap_or(routine.starts_with("trellis2_") || routine == "domain_3d_master_wave"),
            "require_cuda": arg.require_cuda.unwrap_or(true),
            "execution_engine": arg.execution_engine.as_deref().unwrap_or("cuda"),
            "strata_layer": arg.strata_layer,
        });

        conversion_context = Some(ColabConversionContext {
            auto_convert_10d: auto_convert,
            out_dir: arg.out_dir.clone(),
            slug: arg.slug.clone(),
            asset_uri: arg
                .asset_uri
                .clone()
                .unwrap_or_else(|| format!("urn:qualia:colab:{job_id}")),
            domain: arg.domain.clone(),
            domain_id: arg.domain_id.unwrap_or(1),
            taxon: arg.taxon.clone(),
            fiction: arg.fiction,
            evidence_q42: arg.evidence_q42.clone(),
            evidence_q42_sha256: evidence_sha,
            spdx_license: spdx.unwrap_or("CC-BY-NC-ND-4.0").to_owned(),
            creator: arg
                .creator
                .clone()
                .unwrap_or_else(|| "Timothy Charles Holborn".into()),
            attribution_notice: attribution
                .unwrap_or("Copyright (c) 2026 Timothy Charles Holborn")
                .to_owned(),
            origin_uri: arg.origin_uri.clone(),
            embed_full_source_bytes: arg.embed_full_source_bytes.unwrap_or(false),
            hardware_profile: Some(hardware_profile),
            wave_preset: arg.wave_preset.clone(),
        });
    } else if matches!(routine.as_str(), "ontology_compile_q42" | "ontology_factory_wave") {
        let out_q42 = if routine == "ontology_compile_q42" {
            arg.out_q42
                .as_deref()
                .ok_or("ontology_compile_q42 requires out_q42 (e.g. fma_refactored.q42)")?
        } else {
            arg.out_q42.as_deref().unwrap_or("ontology_factory.q42")
        };
        let valid_out_q42 = validate_safe_component(out_q42, "out_q42")?;
        if !valid_out_q42.ends_with(".q42") {
            return Err("out_q42 must end with .q42".into());
        }

        if let Some(local_src) = arg.source_path.as_deref() {
            let (canonical, len) =
                resolve_confined_input_path_only(mcp, local_src, 4 * 1024 * 1024 * 1024)?;
            let fname = canonical
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("ontology.owl")
                .to_owned();
            let valid_fname = validate_safe_component(&fname, "source_path filename")?;
            let sha = super::q42::sha256_file(&canonical).map_err(|e| e.message)?;
            inputs.push(ColabInputDescriptor {
                role: "ontology_source".into(),
                filename: valid_fname.clone(),
                sha256: sha,
                bytes: len as usize,
                base64_payload: None,
            });
            if len <= 64 * 1024 * 1024 {
                let bytes = fs::read(&canonical).map_err(|e| e.to_string())?;
                raw_input_files.push((valid_fname, bytes));
            }
        } else if arg.acronym.is_none() && arg.source_url.is_none() {
            return Err(format!(
                "{routine} requires at least one of: acronym (BioPortal), source_url, or source_path"
            ));
        }

        if let Some(url) = arg.source_url.as_deref() {
            if !url.starts_with("https://") && !url.starts_with("http://") {
                return Err("source_url must start with https:// or http://".into());
            }
        }

        params = json!({
            "acronym": arg.acronym,
            "source_url": arg.source_url,
            "download_format": arg.download_format.as_deref().unwrap_or("owl"),
            "context_iri": arg.context_iri,
            "out_q42": valid_out_q42,
            "refactor_owl": arg.refactor_owl.unwrap_or(true),
            "segment_mib": arg.segment_mib,
            "ingest_to_graph": arg.ingest_to_graph.unwrap_or(false),
            "qualia_ingest_scratch": "/content/scratch",
            "wave_preset": arg.wave_preset,
            "resume_from_checkpoint": arg.resume_from_checkpoint.unwrap_or(true),
            "packets": arg.packets,
            "spdx_license": chain_of_title.spdx_license,
            "domain": arg.domain,
        });
    } else {
        // multiscale_sim_bake_wave | model_vault_p64_wave
        if let Some(local_src) = arg.source_path.as_deref() {
            let (canonical, bytes) =
                resolve_confined_input_file(mcp, local_src, 128 * 1024 * 1024)?;
            let fname = canonical
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("wave_input.bin")
                .to_owned();
            let valid_fname = validate_safe_component(&fname, "source_path filename")?;
            let sha = sha256_hex(&bytes);
            inputs.push(ColabInputDescriptor {
                role: "wave_source".into(),
                filename: valid_fname.clone(),
                sha256: sha,
                bytes: bytes.len(),
                base64_payload: None,
            });
            raw_input_files.push((valid_fname, bytes));
        }
        if let Some(req_mesh) = arg.mesh_path.as_deref() {
            let (canonical, bytes) =
                resolve_confined_input_file(mcp, req_mesh, 128 * 1024 * 1024)?;
            let ext = canonical
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("glb")
                .to_ascii_lowercase();
            let fname = format!("input_mesh.{ext}");
            let sha = sha256_hex(&bytes);
            inputs.push(ColabInputDescriptor {
                role: "input_mesh".into(),
                filename: fname.clone(),
                sha256: sha,
                bytes: bytes.len(),
                base64_payload: None,
            });
            raw_input_files.push((fname, bytes));
        }

        let exec_engine = arg.execution_engine.as_deref().unwrap_or(
            if hardware_profile == ColabHardwareProfile::ProfileCGoogleTpuOpenxla {
                "openxla"
            } else if hardware_profile == ColabHardwareProfile::ProfileBHighRamCpu {
                "cpu"
            } else {
                "cuda"
            },
        );

        params = json!({
            "wave_preset": arg.wave_preset,
            "strata_layer": arg.strata_layer.as_deref().unwrap_or("L0-L6"),
            "execution_engine": exec_engine,
            "require_vulkan_ray_query": arg.require_vulkan_ray_query.unwrap_or(false),
            "require_nvdiffrast": arg.require_nvdiffrast.unwrap_or(false),
            "require_ovoxel": arg.require_ovoxel.unwrap_or(false),
            "require_cuda": arg.require_cuda.unwrap_or(false),
            "quality_profile": arg.quality_profile.as_deref().unwrap_or("production16"),
            "resume_from_checkpoint": arg.resume_from_checkpoint.unwrap_or(true),
            "packets": arg.packets,
            "spdx_license": chain_of_title.spdx_license,
            "domain": arg.domain,
        });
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

fn dispatch_staged_job_to_worker(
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

fn submit_colab_job(mcp: Option<&StandaloneSynthMcp>, arg: ColabArg) -> Result<Value, String> {
    let staged = prepare_staged_colab_job(mcp, &arg, None)?;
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColabGpuRequirement {
    pub hardware_profile: ColabHardwareProfile,
    pub min_vram_gib: u32,
    #[serde(default)]
    pub preferred_gpus: Vec<String>,
    pub require_cuda: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColabProbeResult {
    pub available: bool,
    pub probed_at_epoch_s: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hardware_profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu_name: Option<String>,
    #[serde(default)]
    pub vram_total_mib: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cuda_version: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColabScheduledJob {
    pub job_id: String,
    pub routine: String,
    /// "waiting_for_gpu" | "submitted" | "cancelled" | "expired" | "failed"
    pub status: String,
    pub transport: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drive_queue_dir: Option<String>,
    pub gpu_requirement: ColabGpuRequirement,
    pub retry_interval_minutes: u32,
    pub max_attempts: u32,
    pub max_wait_minutes: u32,
    pub created_at_epoch_s: u64,
    pub updated_at_epoch_s: u64,
    pub next_attempt_at_epoch_s: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_attempt_at_epoch_s: Option<u64>,
    pub attempt_count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_probe: Option<ColabProbeResult>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submitted_at_epoch_s: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ColabScheduleStore {
    schema: String,
    items: Vec<ColabScheduledJob>,
}

impl Default for ColabScheduleStore {
    fn default() -> Self {
        Self {
            schema: COLAB_SCHEDULES_SCHEMA.into(),
            items: Vec::new(),
        }
    }
}

pub fn default_min_vram_gib_for_routine(routine: &str, profile: ColabHardwareProfile) -> u32 {
    if profile != ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan {
        return 0;
    }
    match routine {
        "trellis2_image_to_3d"
        | "trellis2_multiview_to_3d"
        | "partcrafter_decompose_3d"
        | "domain_3d_master_wave" => 24,
        "hunyuan3d_shape_and_pbr" => 20,
        "unirig_auto_skeleton" | "multiscale_sim_bake_wave" | "model_vault_p64_wave" => 16,
        _ => 0,
    }
}

/// Evaluate whether an observed Colab worker's hardware satisfies `ColabGpuRequirement`.
/// Uses a 950 MiB/GiB threshold for driver/ECC-reserved VRAM reporting (e.g., an NVIDIA L4
/// 24 GB card typically reports ~23,034 MiB total VRAM).
pub fn evaluate_gpu_requirement(
    req: &ColabGpuRequirement,
    worker_profile: Option<&str>,
    gpu_name: Option<&str>,
    vram_total_mib: u64,
    cuda_version: Option<&str>,
) -> (bool, String) {
    if let Some(prof) = worker_profile {
        if !prof.eq_ignore_ascii_case(req.hardware_profile.as_str()) {
            return (
                false,
                format!(
                    "Worker hardware_profile `{prof}` does not match required `{}`",
                    req.hardware_profile.as_str()
                ),
            );
        }
    }

    if req.hardware_profile == ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan {
        let gpu_label = gpu_name.unwrap_or("CPU").trim();
        let is_cpu = gpu_label.is_empty() || gpu_label.eq_ignore_ascii_case("CPU");
        if req.require_cuda && is_cpu {
            return (
                false,
                "Worker is running on CPU (no CUDA GPU allocated yet)".into(),
            );
        }
        if req.require_cuda {
            if let Some(cv) = cuda_version {
                if cv.trim().is_empty() || cv.eq_ignore_ascii_case("none") {
                    return (
                        false,
                        format!("Worker GPU `{gpu_label}` does not report active CUDA"),
                    );
                }
            }
        }
        let min_vram_mib = (req.min_vram_gib as u64).saturating_mul(950);
        if vram_total_mib < min_vram_mib {
            return (
                false,
                format!(
                    "Worker GPU `{gpu_label}` has {vram_total_mib} MiB VRAM; need >= {} GiB (~{min_vram_mib} MiB)",
                    req.min_vram_gib
                ),
            );
        }
        if !req.preferred_gpus.is_empty() {
            let gpu_lower = gpu_label.to_ascii_lowercase();
            let matched = req
                .preferred_gpus
                .iter()
                .any(|pat| !pat.trim().is_empty() && gpu_lower.contains(&pat.trim().to_ascii_lowercase()));
            if !matched {
                return (
                    false,
                    format!(
                        "Worker GPU `{gpu_label}` ({vram_total_mib} MiB) does not match preferred_gpus {:?}",
                        req.preferred_gpus
                    ),
                );
            }
        }
        return (
            true,
            format!(
                "Worker GPU `{gpu_label}` ({vram_total_mib} MiB VRAM) satisfies requirement (>= {} GiB)",
                req.min_vram_gib
            ),
        );
    }

    (
        true,
        format!(
            "Worker satisfies required hardware_profile `{}`",
            req.hardware_profile.as_str()
        ),
    )
}

fn schedules_path() -> Result<PathBuf, String> {
    Ok(bookmarks::store_dir()?.join(COLAB_SCHEDULES_FILE))
}

fn load_colab_schedules() -> ColabScheduleStore {
    let Ok(path) = schedules_path() else {
        return ColabScheduleStore::default();
    };
    let Ok(bytes) = fs::read(&path) else {
        return ColabScheduleStore::default();
    };
    serde_json::from_slice::<ColabScheduleStore>(&bytes).unwrap_or_default()
}

fn save_colab_schedules(store: &ColabScheduleStore) -> Result<(), String> {
    let path = schedules_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(store).map_err(|e| e.to_string())?;
    fs::write(&tmp, &bytes).map_err(|e| format!("Failed to write colab-schedules.json.tmp: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("Failed to save colab-schedules.json: {e}"))
}

fn probe_http_worker_gpu(base_url: &str, req: &ColabGpuRequirement) -> ColabProbeResult {
    let now = now_secs();
    let Ok(valid_url) = validate_worker_endpoint_url(base_url) else {
        return ColabProbeResult {
            available: false,
            probed_at_epoch_s: now,
            transport: Some("http".into()),
            hardware_profile: None,
            gpu_name: None,
            vram_total_mib: 0,
            cuda_version: None,
            reason: "Invalid Colab HTTP endpoint_url".into(),
        };
    };
    let health_url = format!("{valid_url}/health");
    let pq_agent = crate::pq_tls::agent(
        Duration::from_secs(5),
        5,
        "Webizen-AI-Synth/0.1 (+https://github.com/mediaprophet/synth)",
    );
    let mut http_req = pq_agent.get(&health_url);
    if let Some(tok) = resolve_colab_api_token() {
        http_req = http_req.set("Authorization", &format!("Bearer {tok}"));
    }
    let resp = match http_req.call() {
        Ok(r) => r,
        Err(_) => {
            return ColabProbeResult {
                available: false,
                probed_at_epoch_s: now,
                transport: Some("http".into()),
                hardware_profile: None,
                gpu_name: None,
                vram_total_mib: 0,
                cuda_version: None,
                reason: "Colab HTTP worker is offline or unreachable".into(),
            };
        }
    };
    let payload: Value = resp
        .into_string()
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    let worker_profile = payload
        .get("hardware_profile")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let hw = payload.get("hardware").unwrap_or(&Value::Null);
    let gpu_name = hw.get("gpu_name").and_then(Value::as_str).map(str::to_owned);
    let vram_total_mib = hw.get("vram_total_mib").and_then(Value::as_u64).unwrap_or(0);
    let cuda_version = hw
        .get("cuda_version")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let (ok, reason) = evaluate_gpu_requirement(
        req,
        worker_profile.as_deref(),
        gpu_name.as_deref(),
        vram_total_mib,
        cuda_version.as_deref(),
    );
    ColabProbeResult {
        available: ok,
        probed_at_epoch_s: now,
        transport: Some("http".into()),
        hardware_profile: worker_profile,
        gpu_name,
        vram_total_mib,
        cuda_version,
        reason,
    }
}

fn probe_drive_worker_gpu(drive_dir: &str, req: &ColabGpuRequirement) -> ColabProbeResult {
    let now = now_secs();
    let hb_path = Path::new(drive_dir)
        .join("queue")
        .join("worker_heartbeat.json");
    let Ok(bytes) = fs::read(&hb_path) else {
        return ColabProbeResult {
            available: false,
            probed_at_epoch_s: now,
            transport: Some("drive_queue".into()),
            hardware_profile: None,
            gpu_name: None,
            vram_total_mib: 0,
            cuda_version: None,
            reason: "No active Colab worker heartbeat found in Drive queue (worker_heartbeat.json missing)".into(),
        };
    };
    let Ok(payload) = serde_json::from_slice::<Value>(&bytes) else {
        return ColabProbeResult {
            available: false,
            probed_at_epoch_s: now,
            transport: Some("drive_queue".into()),
            hardware_profile: None,
            gpu_name: None,
            vram_total_mib: 0,
            cuda_version: None,
            reason: "Invalid worker_heartbeat.json in Drive queue".into(),
        };
    };
    let updated_at = payload
        .get("updated_at_epoch_s")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let age_secs = now.saturating_sub(updated_at);
    if updated_at == 0 || age_secs > COLAB_HEARTBEAT_MAX_AGE_SECS {
        return ColabProbeResult {
            available: false,
            probed_at_epoch_s: now,
            transport: Some("drive_queue".into()),
            hardware_profile: payload
                .get("hardware_profile")
                .and_then(Value::as_str)
                .map(str::to_owned),
            gpu_name: payload
                .get("hardware")
                .and_then(|h| h.get("gpu_name"))
                .and_then(Value::as_str)
                .map(str::to_owned),
            vram_total_mib: payload
                .get("hardware")
                .and_then(|h| h.get("vram_total_mib"))
                .and_then(Value::as_u64)
                .unwrap_or(0),
            cuda_version: payload
                .get("hardware")
                .and_then(|h| h.get("cuda_version"))
                .and_then(Value::as_str)
                .map(str::to_owned),
            reason: format!(
                "Drive worker heartbeat is stale ({age_secs}s old; max {COLAB_HEARTBEAT_MAX_AGE_SECS}s)"
            ),
        };
    }

    let worker_profile = payload
        .get("hardware_profile")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let hw = payload.get("hardware").unwrap_or(&Value::Null);
    let gpu_name = hw.get("gpu_name").and_then(Value::as_str).map(str::to_owned);
    let vram_total_mib = hw.get("vram_total_mib").and_then(Value::as_u64).unwrap_or(0);
    let cuda_version = hw
        .get("cuda_version")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let (ok, reason) = evaluate_gpu_requirement(
        req,
        worker_profile.as_deref(),
        gpu_name.as_deref(),
        vram_total_mib,
        cuda_version.as_deref(),
    );
    ColabProbeResult {
        available: ok,
        probed_at_epoch_s: now,
        transport: Some("drive_queue".into()),
        hardware_profile: worker_profile,
        gpu_name,
        vram_total_mib,
        cuda_version,
        reason,
    }
}

pub fn probe_colab_gpu_availability(
    requested_transport: &str,
    endpoint: Option<&str>,
    drive_dir: Option<&str>,
    req: &ColabGpuRequirement,
) -> ColabProbeResult {
    match requested_transport {
        "http" => {
            if let Some(url) = endpoint {
                probe_http_worker_gpu(url, req)
            } else {
                ColabProbeResult {
                    available: false,
                    probed_at_epoch_s: now_secs(),
                    transport: Some("http".into()),
                    hardware_profile: None,
                    gpu_name: None,
                    vram_total_mib: 0,
                    cuda_version: None,
                    reason: "HTTP transport selected but no endpoint_url is configured".into(),
                }
            }
        }
        "drive_queue" => {
            if let Some(dq) = drive_dir {
                probe_drive_worker_gpu(dq, req)
            } else {
                ColabProbeResult {
                    available: false,
                    probed_at_epoch_s: now_secs(),
                    transport: Some("drive_queue".into()),
                    hardware_profile: None,
                    gpu_name: None,
                    vram_total_mib: 0,
                    cuda_version: None,
                    reason: "Drive queue transport selected but no drive_queue_dir is configured".into(),
                }
            }
        }
        _ => {
            let mut last_probe: Option<ColabProbeResult> = None;
            if let Some(url) = endpoint {
                let p = probe_http_worker_gpu(url, req);
                if p.available {
                    return p;
                }
                last_probe = Some(p);
            }
            if let Some(dq) = drive_dir {
                let p = probe_drive_worker_gpu(dq, req);
                if p.available {
                    return p;
                }
                if last_probe.is_none() || p.gpu_name.is_some() {
                    last_probe = Some(p);
                }
            }
            last_probe.unwrap_or_else(|| ColabProbeResult {
                available: false,
                probed_at_epoch_s: now_secs(),
                transport: None,
                hardware_profile: None,
                gpu_name: None,
                vram_total_mib: 0,
                cuda_version: None,
                reason: "Neither HTTP endpoint_url nor drive_queue_dir is configured".into(),
            })
        }
    }
}

fn schedule_colab_job(mcp: Option<&StandaloneSynthMcp>, arg: ColabArg) -> Result<Value, String> {
    let retry_interval_minutes = arg
        .retry_interval_minutes
        .unwrap_or(COLAB_DEFAULT_RETRY_INTERVAL_MINUTES);
    if !(1..=1440).contains(&retry_interval_minutes) {
        return Err("retry_interval_minutes must be between 1 and 1440".into());
    }
    let max_attempts = arg.max_attempts.unwrap_or(0);
    let max_wait_minutes = arg.max_wait_minutes.unwrap_or(0);

    let routine_preview = arg
        .routine
        .as_deref()
        .ok_or("schedule requires routine")?
        .trim()
        .to_ascii_lowercase();
    let hw_profile = if let Some(raw_prof) = arg.hardware_profile.as_deref() {
        ColabHardwareProfile::parse(raw_prof)?
    } else {
        recommended_profile_for_routine(
            &routine_preview,
            arg.strata_layer.as_deref(),
            arg.execution_engine.as_deref(),
        )
    };
    let min_vram_gib = arg
        .min_vram_gib
        .unwrap_or_else(|| default_min_vram_gib_for_routine(&routine_preview, hw_profile));
    let preferred_gpus: Vec<String> = arg
        .preferred_gpus
        .clone()
        .unwrap_or_default()
        .into_iter()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect();
    let gpu_req = ColabGpuRequirement {
        hardware_profile: hw_profile,
        min_vram_gib,
        preferred_gpus,
        require_cuda: arg
            .require_cuda
            .unwrap_or(hw_profile == ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan),
    };

    let staged = prepare_staged_colab_job(mcp, &arg, Some(&gpu_req))?;
    let cfg = load_colab_config();
    let requested_transport = arg
        .transport
        .as_deref()
        .unwrap_or(&cfg.transport)
        .to_ascii_lowercase();
    let endpoint = arg
        .endpoint_url
        .clone()
        .or_else(|| cfg.endpoint_url.clone());
    let drive_dir = arg
        .drive_queue_dir
        .clone()
        .or_else(|| cfg.drive_queue_dir.clone());

    if endpoint.is_none() && drive_dir.is_none() {
        return Err(
            "Neither HTTP endpoint_url nor drive_queue_dir is configured. Run `synth colab configure` first."
                .into(),
        );
    }

    let now = now_secs();
    let probe = probe_colab_gpu_availability(
        &requested_transport,
        endpoint.as_deref(),
        drive_dir.as_deref(),
        &gpu_req,
    );

    let mut schedule = ColabScheduledJob {
        job_id: staged.job_req.job_id.clone(),
        routine: staged.job_req.routine.clone(),
        status: "waiting_for_gpu".into(),
        transport: requested_transport.clone(),
        endpoint_url: endpoint.clone(),
        drive_queue_dir: drive_dir.clone(),
        gpu_requirement: gpu_req.clone(),
        retry_interval_minutes,
        max_attempts,
        max_wait_minutes,
        created_at_epoch_s: now,
        updated_at_epoch_s: now,
        next_attempt_at_epoch_s: now.saturating_add(u64::from(retry_interval_minutes) * 60),
        last_attempt_at_epoch_s: Some(now),
        attempt_count: 1,
        last_probe: Some(probe.clone()),
        submitted_at_epoch_s: None,
        last_error: None,
    };

    let mut dispatch_receipt: Option<Value> = None;
    if probe.available {
        let effective_transport = probe
            .transport
            .as_deref()
            .unwrap_or(requested_transport.as_str());
        match dispatch_staged_job_to_worker(
            &staged.job_req,
            &staged.local_job_dir,
            Some(&staged.raw_input_files),
            effective_transport,
            endpoint.as_deref(),
            drive_dir.as_deref(),
        ) {
            Ok(res) => {
                schedule.status = "submitted".into();
                schedule.submitted_at_epoch_s = Some(now);
                schedule.next_attempt_at_epoch_s = 0;
                dispatch_receipt = Some(res);
            }
            Err(err) => {
                schedule.last_error = Some(err);
            }
        }
    } else if max_attempts == 1 {
        schedule.status = "expired".into();
        schedule.next_attempt_at_epoch_s = 0;
    }

    {
        let _guard = schedule_tick_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut store = load_colab_schedules();
        store.schema = COLAB_SCHEDULES_SCHEMA.into();
        store.items.retain(|s| s.job_id != schedule.job_id);
        if store.items.len() >= COLAB_MAX_SCHEDULES {
            // Prune oldest non-waiting entry first
            if let Some(pos) = store.items.iter().position(|s| s.status != "waiting_for_gpu") {
                store.items.remove(pos);
            } else {
                return Err(format!(
                    "Colab schedule queue is full ({COLAB_MAX_SCHEDULES} waiting jobs); cancel an existing schedule first"
                ));
            }
        }
        store.items.push(schedule.clone());
        save_colab_schedules(&store)?;
    }

    Ok(json!({
        "schema": "synth.colab-schedule-receipt/v1",
        "status": schedule.status,
        "job_id": schedule.job_id,
        "routine": schedule.routine,
        "hardware_profile": staged.hardware_profile,
        "routing_decision": staged.routing_decision,
        "chain_of_title": staged.chain_of_title,
        "local_staging_dir": staged.local_job_dir,
        "schedule": schedule,
        "dispatch": dispatch_receipt,
        "note": if schedule.status == "waiting_for_gpu" {
            format!(
                "Required Colab GPU not currently available. Scheduled to retry every {} minute(s). Run `synth operator` for automatic background retries or `synth colab tick-schedules --wait` for foreground retries.",
                retry_interval_minutes
            )
        } else {
            "Required Colab GPU was immediately available; job submitted.".into()
        }
    }))
}

pub fn tick_scheduled_jobs_background() -> Result<Value, String> {
    tick_scheduled_jobs(ColabArg::default())
}

fn tick_scheduled_jobs(arg: ColabArg) -> Result<Value, String> {
    let _guard = schedule_tick_lock().lock().unwrap_or_else(|e| e.into_inner());
    let mut store = load_colab_schedules();
    let cfg = load_colab_config();
    let now = now_secs();
    let target_id = arg.job_id.as_deref();
    let force_probe = arg.force_probe.unwrap_or(false) || target_id.is_some();

    let mut checked: Vec<Value> = Vec::new();
    let mut submitted_ids: Vec<String> = Vec::new();
    let mut dirty = false;

    for item in &mut store.items {
        if item.status != "waiting_for_gpu" {
            continue;
        }
        if let Some(tid) = target_id {
            if item.job_id != tid {
                continue;
            }
        }
        if !force_probe && item.next_attempt_at_epoch_s > now {
            continue;
        }

        dirty = true;
        if item.max_wait_minutes > 0 {
            let deadline = item
                .created_at_epoch_s
                .saturating_add(u64::from(item.max_wait_minutes) * 60);
            if now >= deadline {
                item.status = "expired".into();
                item.updated_at_epoch_s = now;
                item.next_attempt_at_epoch_s = 0;
                item.last_error = Some(format!(
                    "Timed out waiting for required Colab GPU after {} minute(s)",
                    item.max_wait_minutes
                ));
                checked.push(json!({
                    "job_id": item.job_id,
                    "status": item.status,
                    "reason": item.last_error,
                }));
                continue;
            }
        }

        let endpoint = arg
            .endpoint_url
            .as_deref()
            .or(item.endpoint_url.as_deref())
            .or(cfg.endpoint_url.as_deref());
        let drive_dir = arg
            .drive_queue_dir
            .as_deref()
            .or(item.drive_queue_dir.as_deref())
            .or(cfg.drive_queue_dir.as_deref());

        let probe = probe_colab_gpu_availability(
            &item.transport,
            endpoint,
            drive_dir,
            &item.gpu_requirement,
        );
        item.attempt_count = item.attempt_count.saturating_add(1);
        item.last_attempt_at_epoch_s = Some(now);
        item.updated_at_epoch_s = now;
        item.last_probe = Some(probe.clone());

        if probe.available {
            let local_job_dir = match colab_inbox_root() {
                Ok(root) => root.join(&item.job_id),
                Err(e) => {
                    item.last_error = Some(e);
                    item.next_attempt_at_epoch_s =
                        now.saturating_add(u64::from(item.retry_interval_minutes) * 60);
                    continue;
                }
            };
            let job_json_path = local_job_dir.join("job.json");
            let loaded_req = fs::read(&job_json_path)
                .map_err(|e| format!("Failed to read staged job.json: {e}"))
                .and_then(|b| {
                    serde_json::from_slice::<ColabJobRequest>(&b)
                        .map_err(|e| format!("Invalid staged job.json: {e}"))
                });

            match loaded_req {
                Ok(job_req) => {
                    let effective_transport = probe
                        .transport
                        .as_deref()
                        .unwrap_or(item.transport.as_str());
                    match dispatch_staged_job_to_worker(
                        &job_req,
                        &local_job_dir,
                        None,
                        effective_transport,
                        endpoint,
                        drive_dir,
                    ) {
                        Ok(dispatch_res) => {
                            item.status = "submitted".into();
                            item.submitted_at_epoch_s = Some(now);
                            item.next_attempt_at_epoch_s = 0;
                            item.last_error = None;
                            submitted_ids.push(item.job_id.clone());
                            checked.push(json!({
                                "job_id": item.job_id,
                                "status": "submitted",
                                "attempt_count": item.attempt_count,
                                "probe": probe,
                                "dispatch": dispatch_res,
                            }));
                        }
                        Err(err) => {
                            item.last_error = Some(err.clone());
                            item.next_attempt_at_epoch_s =
                                now.saturating_add(u64::from(item.retry_interval_minutes) * 60);
                            checked.push(json!({
                                "job_id": item.job_id,
                                "status": item.status,
                                "attempt_count": item.attempt_count,
                                "error": err,
                                "next_attempt_at_epoch_s": item.next_attempt_at_epoch_s,
                            }));
                        }
                    }
                }
                Err(err) => {
                    item.status = "failed".into();
                    item.next_attempt_at_epoch_s = 0;
                    item.last_error = Some(err.clone());
                    checked.push(json!({
                        "job_id": item.job_id,
                        "status": "failed",
                        "error": err,
                    }));
                }
            }
        } else if item.max_attempts > 0 && item.attempt_count >= item.max_attempts {
            item.status = "expired".into();
            item.next_attempt_at_epoch_s = 0;
            item.last_error = Some(format!(
                "Reached max_attempts ({}) without acquiring required Colab GPU",
                item.max_attempts
            ));
            checked.push(json!({
                "job_id": item.job_id,
                "status": "expired",
                "attempt_count": item.attempt_count,
                "probe": probe,
            }));
        } else {
            item.next_attempt_at_epoch_s =
                now.saturating_add(u64::from(item.retry_interval_minutes) * 60);
            checked.push(json!({
                "job_id": item.job_id,
                "status": "waiting_for_gpu",
                "attempt_count": item.attempt_count,
                "next_attempt_at_epoch_s": item.next_attempt_at_epoch_s,
                "probe": probe,
            }));
        }
    }

    if dirty {
        save_colab_schedules(&store)?;
    }

    let waiting_remaining = store
        .items
        .iter()
        .filter(|s| s.status == "waiting_for_gpu")
        .count();

    Ok(json!({
        "schema": "synth.colab-schedule-tick/v1",
        "checked_count": checked.len(),
        "submitted": submitted_ids,
        "waiting_remaining": waiting_remaining,
        "results": checked,
    }))
}

fn list_colab_schedules() -> Result<Value, String> {
    let store = load_colab_schedules();
    let waiting = store
        .items
        .iter()
        .filter(|s| s.status == "waiting_for_gpu")
        .count();
    let submitted = store
        .items
        .iter()
        .filter(|s| s.status == "submitted")
        .count();
    Ok(json!({
        "schema": COLAB_SCHEDULES_SCHEMA,
        "count": store.items.len(),
        "waiting_for_gpu": waiting,
        "submitted": submitted,
        "items": store.items,
    }))
}

fn cancel_colab_schedule(arg: ColabArg) -> Result<Value, String> {
    let raw_id = arg.job_id.as_deref().ok_or("cancel_schedule requires job_id")?;
    let job_id = validate_safe_component(raw_id, "job_id")?;
    let _guard = schedule_tick_lock().lock().unwrap_or_else(|e| e.into_inner());
    let mut store = load_colab_schedules();
    let now = now_secs();
    let item = store
        .items
        .iter_mut()
        .find(|s| s.job_id == job_id)
        .ok_or_else(|| format!("No scheduled Colab job found for `{job_id}`"))?;
    item.status = "cancelled".into();
    item.next_attempt_at_epoch_s = 0;
    item.updated_at_epoch_s = now;
    let snapshot = item.clone();
    save_colab_schedules(&store)?;
    Ok(json!({
        "schema": "synth.colab-schedule-cancel/v1",
        "job_id": job_id,
        "status": "cancelled",
        "schedule": snapshot,
    }))
}

pub fn schedules_summary() -> Value {
    let store = load_colab_schedules();
    let now = now_secs();
    let waiting = store
        .items
        .iter()
        .filter(|s| s.status == "waiting_for_gpu")
        .count();
    let due = store
        .items
        .iter()
        .filter(|s| s.status == "waiting_for_gpu" && s.next_attempt_at_epoch_s <= now)
        .count();
    let submitted = store
        .items
        .iter()
        .filter(|s| s.status == "submitted")
        .count();
    json!({
        "schema": COLAB_SCHEDULES_SCHEMA,
        "count": store.items.len(),
        "waiting_for_gpu": waiting,
        "due": due,
        "submitted": submitted,
    })
}

fn poll_colab_job(mcp: Option<&StandaloneSynthMcp>, arg: ColabArg) -> Result<Value, String> {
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

/// Download/copy completed artifacts from HTTP or Drive Queue into `.synth/inbox/colab/{job_id}/`,
/// verify all SHA-256 digests and size limits, and execute native Synth post-processing:
///   - `trellis2_*`: runs `convert_3d_with_provenance` -> Holographic `.10d` v2 (`HOLO` `0x0306`) + `.ovoxel.json` + `.synth/changelog.json`
///   - `ontology_compile_q42`: verifies `.q42` (or multi-shard volume set via `verify_volume_set_from_root`) and installs into `SYNTH_OUTPUT_ROOT`.
fn ingest_colab_job(mcp: Option<&StandaloneSynthMcp>, arg: ColabArg) -> Result<Value, String> {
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
        return ingest_trellis2_3d_outputs(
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

fn ingest_trellis2_3d_outputs(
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
        Path::new(base_repo).join(&safe_slug).join(&job_id)
    } else {
        let out_root = std::env::var("SYNTH_OUTPUT_ROOT")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| r"C:\github\synth\production".to_owned());
        Path::new(out_root.trim()).join(format!("{job_id}-10d"))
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
    } else if let Ok(raw) = std::env::var("SYNTH_OUTPUT_ROOT") {
        PathBuf::from(raw.trim())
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

/// Sanctuary Staging Quarantine promotion gate (`collect != activate`):
/// transitions a staged Colab job from `collected_staged_quarantine` to `promoted_activated`
/// ONLY after verifying that a complete `ColabMechanicalGateReport` passed all gates,
/// artifact SHA-256 digests match, and any converted `.10d` passes whole-file CRC-32C.
fn promote_staged_colab_job(_mcp: Option<&StandaloneSynthMcp>, arg: ColabArg) -> Result<Value, String> {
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

fn list_colab_jobs() -> Result<Value, String> {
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

fn cancel_colab_job(arg: ColabArg) -> Result<Value, String> {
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

/// CLI entry point for `synth colab ...`.
/// Never accepts `--token <secret>` on the command line; reads token from `--token-stdin`
/// or `SYNTH_COLAB_TOKEN` environment variable so secrets never leak to shell history.
pub fn run_cli(args: &[String]) -> Result<(), String> {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "Usage: synth colab <subcommand> [options]\n\
             Subcommands:\n\
               status              Check Colab Ultra worker configuration, Drive queue, and HTTP health\n\
               routines            List supported Colab Ultra v1 routines and synth.colab-wave/v2 waves\n\
               toolchain-pins      Verify and print the pinned Linux x86_64 toolchain manifest-pins.json\n\
               configure           Configure endpoint URL, Drive queue dir, idle timeout, and Bearer token\n\
                                   Options: [--url HTTPS_URL] [--drive-dir DIR] [--transport auto|http|drive_queue]\n\
                                            [--idle-timeout MINUTES] [--token-stdin]\n\
                                   (Note: Pass Bearer token via --token-stdin or SYNTH_COLAB_TOKEN env var)\n\
               export-notebook     Export synth_colab_ultra_worker.ipynb, colab_worker.py, and manifest-pins.json [--out DIR]\n\
               colab-mcp-cells     Emit live kernel execution cells for colab-mcp\n\
               submit              Submit a v1 routine or v2 wave immediately:\n\
                                   --routine trellis2_image_to_3d|trellis2_multiview_to_3d|ontology_compile_q42|domain_3d_master_wave|ontology_factory_wave|multiscale_sim_bake_wave|model_vault_p64_wave\n\
                                   [--hardware-profile profile_a_nvidia_gpu_cuda_vulkan|profile_b_high_ram_cpu|profile_c_google_tpu_openxla]\n\
                                   [--wave-preset wellfair_human_anatomy_atlas] [--strata-layer L6QuantumPhysics] [--execution-engine cuda|cpu|openxla]\n\
                                   [--image PATH] [--resolution 512|1024|1536] [--license SPDX] [--attribution TEXT]\n\
                                   [--acronym FMA] [--source-url URL] [--out-q42 FILE.q42]\n\
               schedule            Schedule a Colab job to retry every X minutes until the required GPU is available:\n\
                                   (accepts all submit options plus:)\n\
                                   [--retry-interval-minutes MINUTES (default 5)] [--min-vram-gib GIB]\n\
                                   [--gpu A100,L4] [--max-attempts N] [--max-wait-minutes MINUTES] [--wait]\n\
               schedules           List scheduled Colab GPU jobs and retry state\n\
               tick-schedules      Probe GPU availability for due scheduled jobs [--job-id ID] [--force] [--wait]\n\
               cancel-schedule     Cancel a waiting scheduled Colab job: --job-id ID\n\
               poll                Poll job status: --job-id ID\n\
               ingest              Verify, run fail-closed gate check, and stage job outputs in Sanctuary Quarantine: --job-id ID [--out-dir DIR]\n\
               promote-staged      Promote a staged job from Sanctuary Quarantine after verifying ColabMechanicalGateReport: --job-id ID [--approved-by-did DID]\n\
               list                List staged Colab jobs in .synth/inbox/colab/"
        );
        return Ok(());
    }

    let sub = args[0].as_str();
    let mut colab_arg = ColabArg {
        action: Some(match sub {
            "export-notebook" => "export_notebook".into(),
            "toolchain-pins" => "toolchain_pins".into(),
            "promote-staged" => "promote_staged".into(),
            "colab-mcp-cells" => "colab_mcp_cells".into(),
            "schedules" | "list-schedules" => "list_schedules".into(),
            "tick-schedules" => "tick_schedules".into(),
            "cancel-schedule" => "cancel_schedule".into(),
            "list" => "list_jobs".into(),
            other => other.to_owned(),
        }),
        ..ColabArg::default()
    };

    let mut read_token_stdin = false;
    let mut wait_until_acquired = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--token" => {
                return Err(
                    "Refusing `--token` on the CLI to protect shell history and process lists. Use `--token-stdin` or set `SYNTH_COLAB_TOKEN`."
                        .into(),
                );
            }
            "--token-stdin" => {
                read_token_stdin = true;
                i += 1;
            }
            "--url" | "--endpoint" if i + 1 < args.len() => {
                colab_arg.endpoint_url = Some(args[i + 1].clone());
                i += 2;
            }
            "--drive-dir" | "--drive-queue-dir" if i + 1 < args.len() => {
                colab_arg.drive_queue_dir = Some(args[i + 1].clone());
                i += 2;
            }
            "--transport" if i + 1 < args.len() => {
                colab_arg.transport = Some(args[i + 1].clone());
                i += 2;
            }
            "--idle-timeout" if i + 1 < args.len() => {
                colab_arg.idle_timeout_minutes = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--idle-timeout must be a positive integer (minutes)")?,
                );
                i += 2;
            }
            "--routine" | "--wave" if i + 1 < args.len() => {
                colab_arg.routine = Some(args[i + 1].clone());
                i += 2;
            }
            "--hardware-profile" | "--profile" if i + 1 < args.len() => {
                colab_arg.hardware_profile = Some(args[i + 1].clone());
                i += 2;
            }
            "--wave-preset" | "--preset" if i + 1 < args.len() => {
                colab_arg.wave_preset = Some(args[i + 1].clone());
                i += 2;
            }
            "--strata-layer" if i + 1 < args.len() => {
                colab_arg.strata_layer = Some(args[i + 1].clone());
                i += 2;
            }
            "--execution-engine" if i + 1 < args.len() => {
                colab_arg.execution_engine = Some(args[i + 1].clone());
                i += 2;
            }
            "--quality-profile" if i + 1 < args.len() => {
                colab_arg.quality_profile = Some(args[i + 1].clone());
                i += 2;
            }
            "--approved-by-did" if i + 1 < args.len() => {
                colab_arg.approved_by_did = Some(args[i + 1].clone());
                i += 2;
            }
            "--job-id" | "--id" if i + 1 < args.len() => {
                colab_arg.job_id = Some(args[i + 1].clone());
                i += 2;
            }
            "--image" | "--image-path" if i + 1 < args.len() => {
                colab_arg.image_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--mesh" | "--mesh-path" if i + 1 < args.len() => {
                colab_arg.mesh_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--mode" if i + 1 < args.len() => {
                colab_arg.mode = Some(args[i + 1].clone());
                i += 2;
            }
            "--target-parts" if i + 1 < args.len() => {
                colab_arg.target_parts = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--target-parts must be an integer (2..=64)")?,
                );
                i += 2;
            }
            "--max-joints" if i + 1 < args.len() => {
                colab_arg.max_joints = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--max-joints must be an integer (2..=256)")?,
                );
                i += 2;
            }
            "--resolution" if i + 1 < args.len() => {
                colab_arg.resolution = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--resolution must be 512, 1024, or 1536")?,
                );
                i += 2;
            }
            "--decimation-target" if i + 1 < args.len() => {
                colab_arg.decimation_target = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--decimation-target must be an integer")?,
                );
                i += 2;
            }
            "--texture-size" if i + 1 < args.len() => {
                colab_arg.texture_size = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--texture-size must be 1024, 2048, or 4096")?,
                );
                i += 2;
            }
            "--license" | "--spdx" if i + 1 < args.len() => {
                colab_arg.spdx_license = Some(args[i + 1].clone());
                i += 2;
            }
            "--attribution" if i + 1 < args.len() => {
                colab_arg.attribution_notice = Some(args[i + 1].clone());
                i += 2;
            }
            "--creator" if i + 1 < args.len() => {
                colab_arg.creator = Some(args[i + 1].clone());
                i += 2;
            }
            "--domain" if i + 1 < args.len() => {
                colab_arg.domain = Some(args[i + 1].clone());
                i += 2;
            }
            "--taxon" if i + 1 < args.len() => {
                colab_arg.taxon = Some(args[i + 1].clone());
                i += 2;
            }
            "--evidence-q42" if i + 1 < args.len() => {
                colab_arg.evidence_q42 = Some(args[i + 1].clone());
                i += 2;
            }
            "--slug" if i + 1 < args.len() => {
                colab_arg.slug = Some(args[i + 1].clone());
                i += 2;
            }
            "--out-dir" | "--out" if i + 1 < args.len() => {
                if colab_arg.action.as_deref() == Some("export_notebook") {
                    colab_arg.notebook_out_path = Some(args[i + 1].clone());
                } else {
                    colab_arg.out_dir = Some(args[i + 1].clone());
                }
                i += 2;
            }
            "--acronym" if i + 1 < args.len() => {
                colab_arg.acronym = Some(args[i + 1].clone());
                i += 2;
            }
            "--source-url" if i + 1 < args.len() => {
                colab_arg.source_url = Some(args[i + 1].clone());
                i += 2;
            }
            "--source-path" if i + 1 < args.len() => {
                colab_arg.source_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--out-q42" if i + 1 < args.len() => {
                colab_arg.out_q42 = Some(args[i + 1].clone());
                i += 2;
            }
            "--retry-interval-minutes" | "--retry-minutes" | "--every" if i + 1 < args.len() => {
                colab_arg.retry_interval_minutes = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--retry-interval-minutes must be an integer (1..=1440)")?,
                );
                i += 2;
            }
            "--min-vram-gib" | "--min-vram" if i + 1 < args.len() => {
                colab_arg.min_vram_gib = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--min-vram-gib must be a non-negative integer (GiB)")?,
                );
                i += 2;
            }
            "--gpu" | "--preferred-gpus" if i + 1 < args.len() => {
                let list: Vec<String> = args[i + 1]
                    .split(',')
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty())
                    .collect();
                colab_arg.preferred_gpus = Some(list);
                i += 2;
            }
            "--max-attempts" if i + 1 < args.len() => {
                colab_arg.max_attempts = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--max-attempts must be a non-negative integer")?,
                );
                i += 2;
            }
            "--max-wait-minutes" if i + 1 < args.len() => {
                colab_arg.max_wait_minutes = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--max-wait-minutes must be a non-negative integer")?,
                );
                i += 2;
            }
            "--force" | "--force-probe" => {
                colab_arg.force_probe = Some(true);
                i += 1;
            }
            "--wait" => {
                wait_until_acquired = true;
                i += 1;
            }
            other => {
                return Err(format!(
                    "Unknown `synth colab` option `{other}` (use `synth colab --help`)"
                ));
            }
        }
    }

    if read_token_stdin {
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("Failed reading token from stdin: {e}"))?;
        let trimmed = buf.trim().to_owned();
        if trimmed.is_empty() {
            return Err("No token provided on stdin for --token-stdin".into());
        }
        colab_arg.api_token = Some(trimmed);
    }

    let action_name = colab_arg.action.clone().unwrap_or_default();
    let mut report = dispatch(None, colab_arg.clone())?;
    if wait_until_acquired && matches!(action_name.as_str(), "schedule" | "tick_schedules") {
        let tracked_job_id = report
            .get("job_id")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| colab_arg.job_id.clone());
        let retry_mins = colab_arg
            .retry_interval_minutes
            .unwrap_or(COLAB_DEFAULT_RETRY_INTERVAL_MINUTES)
            .max(1);
        loop {
            let status_str = report
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("");
            let waiting_remaining = report
                .get("waiting_remaining")
                .and_then(Value::as_u64)
                .unwrap_or(if status_str == "waiting_for_gpu" { 1 } else { 0 });
            if status_str != "waiting_for_gpu" && waiting_remaining == 0 {
                break;
            }
            let sleep_secs = u64::from(retry_mins) * 60;
            eprintln!(
                "[synth colab] Required GPU not yet available; retrying in {retry_mins} minute(s)..."
            );
            std::thread::sleep(Duration::from_secs(sleep_secs));
            report = tick_scheduled_jobs(ColabArg {
                action: Some("tick_schedules".into()),
                job_id: tracked_job_id.clone(),
                endpoint_url: colab_arg.endpoint_url.clone(),
                drive_queue_dir: colab_arg.drive_queue_dir.clone(),
                force_probe: Some(true),
                ..ColabArg::default()
            })?;
        }
    }

    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_minimal_test_glb() -> Vec<u8> {
        let positions: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let indices: [u16; 3] = [0, 1, 2];
        let mut bin_chunk = Vec::new();
        for f in positions {
            bin_chunk.extend_from_slice(&f.to_le_bytes());
        }
        for idx in indices {
            bin_chunk.extend_from_slice(&idx.to_le_bytes());
        }
        while bin_chunk.len() % 4 != 0 {
            bin_chunk.push(0);
        }
        let gltf_json = json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "name": "TrellisRoot", "mesh": 0 }],
            "meshes": [{
                "name": "TrellisMesh",
                "primitives": [{
                    "attributes": { "POSITION": 0 },
                    "indices": 1
                }]
            }],
            "buffers": [{ "byteLength": bin_chunk.len() }],
            "bufferViews": [
                { "buffer": 0, "byteOffset": 0, "byteLength": 36 },
                { "buffer": 0, "byteOffset": 36, "byteLength": 6 }
            ],
            "accessors": [
                {
                    "bufferView": 0,
                    "componentType": 5126,
                    "count": 3,
                    "type": "VEC3",
                    "min": [0.0, 0.0, 0.0],
                    "max": [1.0, 1.0, 0.0]
                },
                {
                    "bufferView": 1,
                    "componentType": 5123,
                    "count": 3,
                    "type": "SCALAR"
                }
            ]
        });
        let mut json_bytes = serde_json::to_vec(&gltf_json).unwrap();
        while json_bytes.len() % 4 != 0 {
            json_bytes.push(b' ');
        }
        let total_len = 12 + 8 + json_bytes.len() + 8 + bin_chunk.len();
        let mut glb_bytes = Vec::with_capacity(total_len);
        glb_bytes.extend_from_slice(b"glTF");
        glb_bytes.extend_from_slice(&2u32.to_le_bytes());
        glb_bytes.extend_from_slice(&(total_len as u32).to_le_bytes());
        glb_bytes.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
        glb_bytes.extend_from_slice(&0x4E4F534Au32.to_le_bytes());
        glb_bytes.extend_from_slice(&json_bytes);
        glb_bytes.extend_from_slice(&(bin_chunk.len() as u32).to_le_bytes());
        glb_bytes.extend_from_slice(&0x004E4942u32.to_le_bytes());
        glb_bytes.extend_from_slice(&bin_chunk);
        glb_bytes
    }

    fn passing_mechanical_gate(nvml_joules: Option<f64>) -> ColabMechanicalGateReport {
        ColabMechanicalGateReport {
            vulkan_holo_raymarch_verified: true,
            multi_backend_wgsl_webgl2_verified: true,
            epistemic_vis_only_gate_verified: true,
            domain_invariant_sweeps_verified: true,
            prolog_sentinel_42mib_zero_heap_verified: true,
            whole_file_crc32c_verified: true,
            nvml_measured_joules: nvml_joules,
            peak_sentinel_arena_bytes: 12 * 1024 * 1024,
            webgl2_texture_units_used: Some(8),
            resident_asset_entry_gpu_bytes: Some(256),
            ieee_strict_no_contraction_verified: Some(true),
            impostor_silhouette_psnr_db: Some(38.4),
            gate_validator_binary_sha256: Some("0".repeat(64)),
            notes: Some("Verified on Colab A100".into()),
        }
    }

    #[test]
    fn safe_component_blocks_traversal_and_separators() {
        assert!(validate_safe_component("colab-17000000-deadbeef", "job_id").is_ok());
        assert!(validate_safe_component("output_asset.glb", "filename").is_ok());
        assert!(validate_safe_component("../escape.glb", "filename").is_err());
        assert!(validate_safe_component("sub/dir.glb", "filename").is_err());
        assert!(validate_safe_component("sub\\dir.glb", "filename").is_err());
        assert!(validate_safe_component(".hidden", "filename").is_err());
        assert!(validate_safe_component("C:drive.glb", "filename").is_err());
    }

    #[test]
    fn endpoint_url_requires_https_except_loopback() {
        assert!(validate_worker_endpoint_url("https://my-tunnel.trycloudflare.com").is_ok());
        assert!(validate_worker_endpoint_url("http://127.0.0.1:8099").is_ok());
        assert!(validate_worker_endpoint_url("http://localhost:8099").is_ok());
        assert!(validate_worker_endpoint_url("http://remote-host.example.com:8099").is_err());
        assert!(validate_worker_endpoint_url("https://host.example.com?token=secret").is_err());
    }

    #[test]
    fn routines_catalog_lists_all_six_canonical_routines_and_decision_matrix() {
        let cat = routines_catalog_json();
        assert!(cat["decision_matrix"].is_object());
        let arr = cat["routines"].as_array().expect("routines array");
        assert_eq!(arr.len(), 6);
        assert_eq!(arr[0]["id"], "trellis2_image_to_3d");
        assert_eq!(arr[1]["id"], "trellis2_multiview_to_3d");
        assert_eq!(arr[2]["id"], "hunyuan3d_shape_and_pbr");
        assert_eq!(arr[3]["id"], "partcrafter_decompose_3d");
        assert_eq!(arr[4]["id"], "unirig_auto_skeleton");
        assert_eq!(arr[5]["id"], "ontology_compile_q42");
    }

    #[test]
    fn cli_rejects_plaintext_token_flag() {
        let err = run_cli(&[
            "configure".into(),
            "--url".into(),
            "https://example.trycloudflare.com".into(),
            "--token".into(),
            "secret123".into(),
        ])
        .expect_err("must reject --token on CLI");
        assert!(err.contains("--token-stdin"));
    }

    #[test]
    fn biosphere_nonfiction_blocks_trellis2_without_evidence_and_allows_ontology_compile_q42() {
        // Non-fiction biosphere 3D generation without evidence_q42 must be blocked before spending Colab Compute Units
        let err = enforce_biosphere_gate_for_routine(
            None,
            "trellis2_image_to_3d",
            Some("biosphere"),
            Some("nonexistent-taxon-xyz"),
            Some(false),
            None,
        )
        .expect_err("biosphere non-fiction without evidence must block trellis2_image_to_3d");
        assert!(err.contains("requires sourced evidence"));

        // Conversely, ontology_compile_q42 is the evidence path (`compile_q42`) and must be allowed without prior evidence
        let ok = enforce_biosphere_gate_for_routine(
            None,
            "ontology_compile_q42",
            Some("biosphere"),
            Some("nonexistent-taxon-xyz"),
            Some(false),
            None,
        );
        assert!(ok.is_ok());
    }

    #[test]
    fn mock_drive_queue_trellis2_round_trip_seals_holographic_10d_v2_and_changelog() {
        use qualia_core_db::container_10d::{
            decode_container_manifold_identity, header::Container10dHeader,
            integrity::verify_whole_file_crc32c, TypedFieldRecord,
            FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE,
        };

        let _env_lock = crate::operator::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let prev_bookmark_root = std::env::var("SYNTH_BOOKMARK_ROOT").ok();

        let stamp = format!("test-colab-dq-{}-{}", std::process::id(), now_secs());
        let temp_base = std::env::temp_dir().join(&stamp);
        let drive_root = temp_base.join("drive");
        let out_10d_dir = temp_base.join("converted-10d");
        fs::create_dir_all(drive_root.join("queue").join("completed")).unwrap();

        let job_id = format!("colab-test-{}", std::process::id());
        let completed_job_dir = drive_root.join("queue").join("completed").join(&job_id);
        fs::create_dir_all(&completed_job_dir).unwrap();

        let glb_bytes = build_minimal_test_glb();
        let glb_sha = sha256_hex(&glb_bytes);
        fs::write(completed_job_dir.join("output.glb"), &glb_bytes).unwrap();

        let ovoxel_sidecar = json!({
            "schema": "synth.ovoxel-volumetric-sidecar/v1",
            "target_10d_sections": { "holo_field_kind": "0x0306", "vox0_section_type": 22 },
            "voxel_resolution": 1024,
            "voxel_size_m": 0.0009765625,
            "occupied_voxel_sample_count": 128,
            "aabb_min": [-0.5, -0.5, -0.5],
            "aabb_max": [0.5, 0.5, 0.5],
            "octant_density": [0.125, 0.125, 0.125, 0.125, 0.125, 0.125, 0.125, 0.125],
            "m64_holo_segments": [{
                "segment_index": 0,
                "local_origin": [0.0, 0.0, 0.0],
                "scale_bounds": [0.5, 0.5, 0.5],
                "sdf_harmonics_k0_k11": [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                "max_raymarch_steps": 24
            }],
            "vox0_dag_nodes": [{
                "child_mask": 0,
                "leaf_mask": 255,
                "coord": [0.0, 0.0, 0.0],
                "base_color_rgb": [0.8, 0.7, 0.6],
                "roughness": 0.4,
                "metallic": 0.1,
                "opacity": 1.0
            }]
        });
        let ovoxel_bytes = serde_json::to_vec_pretty(&ovoxel_sidecar).unwrap();
        let ovoxel_sha = sha256_hex(&ovoxel_bytes);
        fs::write(completed_job_dir.join("output.ovoxel.json"), &ovoxel_bytes).unwrap();

        let receipt = ColabJobReceipt {
            schema: COLAB_JOB_RECEIPT_SCHEMA.into(),
            job_id: job_id.clone(),
            routine: "trellis2_image_to_3d".into(),
            status: "completed".into(),
            error: None,
            hardware_profile: Some(ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan),
            colab_hardware: ColabHardwareTelemetry {
                gpu_name: "NVIDIA A100-SXM4-40GB".into(),
                vram_total_mib: 40960,
                vram_peak_mib: 22400,
                system_ram_total_mib: 85000,
                system_ram_peak_mib: 12000,
                cuda_version: "12.4".into(),
                torch_version: "2.5.1+cu124".into(),
            },
            timing: ColabTimingTelemetry {
                started_at_epoch_s: 1700000000,
                completed_at_epoch_s: 1700000022,
                wall_time_ms: 22000,
                estimated_energy_joules: Some(6600.0),
            },
            model_provenance: json!({
                "model_id": "microsoft/TRELLIS.2-4B",
                "model_license": "MIT",
                "seed": 42,
                "resolution": 1024
            }),
            outputs: vec![
                ColabOutputDescriptor {
                    role: "mesh_glb".into(),
                    filename: "output.glb".into(),
                    sha256: glb_sha,
                    bytes: glb_bytes.len() as u64,
                },
                ColabOutputDescriptor {
                    role: "ovoxel_sidecar".into(),
                    filename: "output.ovoxel.json".into(),
                    sha256: ovoxel_sha,
                    bytes: ovoxel_bytes.len() as u64,
                },
            ],
            ovoxel_summary: Some(ovoxel_sidecar),
            ..Default::default()
        };
        fs::write(
            completed_job_dir.join("receipt.json"),
            serde_json::to_vec_pretty(&receipt).unwrap(),
        )
        .unwrap();

        std::env::set_var("SYNTH_BOOKMARK_ROOT", &temp_base);
        let res = ingest_colab_job(
            None,
            ColabArg {
                action: Some("ingest".into()),
                job_id: Some(job_id.clone()),
                drive_queue_dir: Some(drive_root.to_string_lossy().into_owned()),
                out_dir: Some(out_10d_dir.to_string_lossy().into_owned()),
                spdx_license: Some("CC-BY-NC-ND-4.0".into()),
                creator: Some("Timothy Charles Holborn".into()),
                attribution_notice: Some("Copyright (c) 2026 Timothy Charles Holborn".into()),
                asset_uri: Some("urn:qualia:poiesis:test-colab-trellis2".into()),
                auto_convert_10d: Some(true),
                ..ColabArg::default()
            },
        )
        .expect("ingest_colab_job must succeed");

        assert_eq!(res["status"], "converted_10d_v2");
        assert_eq!(res["quarantine_state"], "collected_staged_quarantine");
        assert_eq!(res["sanctuary_quarantine"]["collect_not_activate"], true);

        let arch_path = PathBuf::from(
            res["convert_3d_receipt"]["archetype_10d_path"]
                .as_str()
                .expect("archetype_10d_path"),
        );
        assert!(arch_path.is_file());
        assert!(out_10d_dir.join("output.ovoxel.json").is_file());
        assert!(out_10d_dir.join("output-provenance.n3").is_file());
        assert!(out_10d_dir.join("manifest.q42.yaml").is_file());

        // Verify sealed .10d v2 CRC32C and HOLO 0x0306 presence
        let mut arch_bytes = fs::read(&arch_path).unwrap();
        assert!(verify_whole_file_crc32c(&mut arch_bytes).is_ok());
        let hdr = Container10dHeader::parse(&arch_bytes).unwrap();
        let mut scratch = [TypedFieldRecord::default(); 32];
        let mut fields = [TypedFieldRecord::default(); 32];
        let (_, fcount) =
            decode_container_manifold_identity(&arch_bytes, &hdr, &[], &mut scratch, &mut fields)
                .unwrap();
        assert!(fields[..fcount]
            .iter()
            .any(|f| f.kind == FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE));

        // Verify .synth/changelog.json records TRELLIS.2-4B SoftwareAgentRecord and Colab A100 HarnessEnvironmentRecord
        let cl_bytes = fs::read(out_10d_dir.join(".synth").join("changelog.json")).unwrap();
        let cl_val: Value = serde_json::from_slice(&cl_bytes).unwrap();
        let rev0 = &cl_val["revisions"][0];
        assert_eq!(rev0["agent"]["agent_id"], "microsoft/TRELLIS.2-4B");
        assert!(rev0["harness"]["gpu_backend"]
            .as_str()
            .unwrap()
            .contains("NVIDIA A100-SXM4-40GB"));
        assert_eq!(rev0["economics"]["wall_time_ms"], 22000);

        if let Some(prev) = prev_bookmark_root {
            std::env::set_var("SYNTH_BOOKMARK_ROOT", prev);
        } else {
            std::env::remove_var("SYNTH_BOOKMARK_ROOT");
        }
        let _ = fs::remove_dir_all(&temp_base);
    }

    #[test]
    fn manifest_pins_parses_and_pins_etalon_003_and_qapc() {
        let pins = load_and_verify_toolchain_pins().expect("manifest-pins.json must parse cleanly");
        assert_eq!(pins.schema, "synth.colab-toolchain-pins/v1");
        assert_eq!(pins.cache_root, "/content/drive/MyDrive/Synth-Colab-Ultra/cache/bin/");
        assert_eq!(pins.target_triple, "x86_64-unknown-linux-gnu");
        assert!(pins.qecp_verification.require_sha256);
        assert!(pins.qecp_verification.require_qecp_signature);
        assert!(pins.qecp_verification.algorithm.contains("Ed25519"));
        assert!(pins.qecp_verification.algorithm.contains("ML-DSA-87"));

        let etalon_pin = pins
            .binaries
            .iter()
            .find(|b| b.id == "etalon-gate-validator")
            .expect("etalon-gate-validator pin");
        assert_eq!(etalon_pin.version, "0.0.3");
        for feat in ["cuda", "wgsl-forge-cuda", "coopmat", "vulkan", "RAY_QUERY", "nvml"] {
            assert!(
                etalon_pin.features.iter().any(|f| f == feat),
                "missing feature {feat}"
            );
        }

        for id in ["synth", "qualia-core-db", "vibescript-abi", "qapc"] {
            assert!(
                pins.binaries.iter().any(|b| b.id == id),
                "missing pinned component {id}"
            );
        }

        let report = dispatch(
            None,
            ColabArg {
                action: Some("toolchain_pins".into()),
                ..Default::default()
            },
        )
        .expect("action=toolchain_pins must succeed");
        assert_eq!(report["valid"], true);
        assert_eq!(report["schema"], "synth.colab-toolchain-pins-report/v1");
    }

    #[test]
    fn hardware_profile_routing_enforces_tpu_and_high_ram_cpu_boundaries() {
        // Profile C (Google TPU OpenXLA-only) MUST reject 3D / CUDA / Vulkan / O-Voxel
        assert!(validate_routine_against_hardware_profile(
            "domain_3d_master_wave",
            ColabHardwareProfile::ProfileCGoogleTpuOpenxla,
            None,
        )
        .is_err());

        assert!(validate_routine_against_hardware_profile(
            "trellis2_image_to_3d",
            ColabHardwareProfile::ProfileCGoogleTpuOpenxla,
            None,
        )
        .is_err());

        assert!(validate_routine_against_hardware_profile(
            "multiscale_sim_bake_wave",
            ColabHardwareProfile::ProfileCGoogleTpuOpenxla,
            Some(&json!({
                "strata_layer": "L6QuantumPhysics",
                "execution_engine": "openxla",
                "require_vulkan_ray_query": true
            })),
        )
        .is_err());

        // Profile C ADMITS pure dense OpenXLA L6QuantumPhysics batch jobs
        let tpu_ok = validate_routine_against_hardware_profile(
            "multiscale_sim_bake_wave",
            ColabHardwareProfile::ProfileCGoogleTpuOpenxla,
            Some(&json!({
                "strata_layer": "L6QuantumPhysics",
                "execution_engine": "openxla",
                "require_vulkan_ray_query": false,
                "require_cuda": false
            })),
        )
        .expect("Profile C must admit pure dense OpenXLA L6QuantumPhysics batch jobs");
        assert!(tpu_ok.allowed);

        // Profile B (High-RAM CPU) ADMITS ontology_factory_wave and rejects 3D GPU waves
        let cpu_ok = validate_routine_against_hardware_profile(
            "ontology_factory_wave",
            ColabHardwareProfile::ProfileBHighRamCpu,
            None,
        )
        .expect("Profile B must admit ontology_factory_wave");
        assert!(cpu_ok.allowed);
        assert_eq!(
            cpu_ok.recommended_profile,
            ColabHardwareProfile::ProfileBHighRamCpu
        );
        assert!(validate_routine_against_hardware_profile(
            "domain_3d_master_wave",
            ColabHardwareProfile::ProfileBHighRamCpu,
            None,
        )
        .is_err());

        // Pre-flight Clean Chain-of-Title gate rejects ShareAlike / Proprietary / encumbered anatomy CC-BY-4.0
        assert!(validate_pre_flight_chain_of_title(
            Some("CC-BY-SA-4.0"),
            Some("Third Party"),
            None,
            None,
            None,
            true,
        )
        .is_err());
        assert!(validate_pre_flight_chain_of_title(
            Some("CC-BY-4.0"),
            Some("Third Party"),
            None,
            Some("anatomy"),
            Some("wellfair_human_anatomy_atlas"),
            true,
        )
        .is_err());
        assert!(validate_pre_flight_chain_of_title(
            Some("CC-BY-NC-ND-4.0"),
            Some("Copyright (c) 2026 Timothy Charles Holborn"),
            None,
            Some("anatomy"),
            Some("wellfair_human_anatomy_atlas"),
            true,
        )
        .is_ok());
    }

    #[test]
    fn ingest_colab_job_fails_closed_on_mechanical_gate_violations_and_promotes_when_verified() {
        let _env_lock = crate::operator::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let prev_bookmark_root = std::env::var("SYNTH_BOOKMARK_ROOT").ok();

        let stamp = format!("test-colab-gate-{}-{}", std::process::id(), now_secs());
        let temp_base = std::env::temp_dir().join(&stamp);
        let drive_root = temp_base.join("drive");
        fs::create_dir_all(drive_root.join("queue").join("completed")).unwrap();
        std::env::set_var("SYNTH_BOOKMARK_ROOT", &temp_base);

        let glb_bytes = build_minimal_test_glb();
        let glb_sha = sha256_hex(&glb_bytes);

        let write_job = |suffix: &str, gate: Option<ColabMechanicalGateReport>| -> String {
            let job_id = format!("colab-gate-{suffix}-{}", std::process::id());
            let dir = drive_root.join("queue").join("completed").join(&job_id);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("output.glb"), &glb_bytes).unwrap();
            let rec = ColabJobReceipt {
                schema: COLAB_JOB_RECEIPT_SCHEMA.into(),
                job_id: job_id.clone(),
                routine: "domain_3d_master_wave".into(),
                status: "completed".into(),
                error: None,
                hardware_profile: Some(ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan),
                colab_hardware: ColabHardwareTelemetry {
                    gpu_name: "NVIDIA A100-SXM4-80GB".into(),
                    vram_total_mib: 81920,
                    vram_peak_mib: 28000,
                    system_ram_total_mib: 85000,
                    system_ram_peak_mib: 16000,
                    cuda_version: "12.4".into(),
                    torch_version: "2.5.1+cu124".into(),
                },
                timing: ColabTimingTelemetry {
                    started_at_epoch_s: 1700000000,
                    completed_at_epoch_s: 1700000015,
                    wall_time_ms: 15000,
                    estimated_energy_joules: Some(4125.5),
                },
                model_provenance: json!({
                    "model_id": "synth.colab-wave/v2:domain_3d_master_wave",
                    "wave_schema": COLAB_WAVE_SCHEMA_V2
                }),
                outputs: vec![ColabOutputDescriptor {
                    role: "mesh_glb".into(),
                    filename: "output.glb".into(),
                    sha256: glb_sha.clone(),
                    bytes: glb_bytes.len() as u64,
                }],
                ovoxel_summary: None,
                stage_checkpoints: vec![ColabStageCheckpoint {
                    stage: "06_etalon_sentinel_gate".into(),
                    status: "completed".into(),
                    nvml_measured_joules: gate.as_ref().and_then(|g| g.nvml_measured_joules),
                    ..Default::default()
                }],
                mechanical_gate: gate,
                toolchain_verification: None,
            };
            fs::write(
                dir.join("receipt.json"),
                serde_json::to_vec_pretty(&rec).unwrap(),
            )
            .unwrap();
            job_id
        };

        // Case A: 42 MiB Prolog Sentinel violation (boolean false) MUST fail closed
        let mut bad_sentinel = passing_mechanical_gate(Some(1000.0));
        bad_sentinel.prolog_sentinel_42mib_zero_heap_verified = false;
        let bad_id_1 = write_job("sentinel-false", Some(bad_sentinel));
        let err1 = ingest_colab_job(
            None,
            ColabArg {
                action: Some("ingest".into()),
                job_id: Some(bad_id_1),
                drive_queue_dir: Some(drive_root.to_string_lossy().into_owned()),
                out_dir: Some(temp_base.join("out1").to_string_lossy().into_owned()),
                spdx_license: Some("CC-BY-NC-ND-4.0".into()),
                attribution_notice: Some("Copyright (c) 2026 Timothy Charles Holborn".into()),
                auto_convert_10d: Some(true),
                ..Default::default()
            },
        )
        .expect_err("must fail closed when prolog_sentinel_42mib_zero_heap_verified == false");
        assert!(err1.contains("42 MiB Prolog Sentinel"));

        // Case B: peak_sentinel_arena_bytes > 42 * 1024 * 1024 MUST fail closed
        let mut bad_bytes = passing_mechanical_gate(Some(1000.0));
        bad_bytes.peak_sentinel_arena_bytes = 42 * 1024 * 1024 + 1;
        let bad_id_2 = write_job("sentinel-overflow", Some(bad_bytes));
        let err2 = ingest_colab_job(
            None,
            ColabArg {
                action: Some("ingest".into()),
                job_id: Some(bad_id_2),
                drive_queue_dir: Some(drive_root.to_string_lossy().into_owned()),
                out_dir: Some(temp_base.join("out2").to_string_lossy().into_owned()),
                spdx_license: Some("CC-BY-NC-ND-4.0".into()),
                attribution_notice: Some("Copyright (c) 2026 Timothy Charles Holborn".into()),
                auto_convert_10d: Some(true),
                ..Default::default()
            },
        )
        .expect_err("must fail closed when peak_sentinel_arena_bytes > 42 MiB");
        assert!(err2.contains("42 MiB Prolog Sentinel"));

        // Case C: WebGL2 multi-backend gate failure MUST fail closed
        let mut bad_webgl2 = passing_mechanical_gate(Some(1000.0));
        bad_webgl2.multi_backend_wgsl_webgl2_verified = false;
        let bad_id_3 = write_job("webgl2-false", Some(bad_webgl2));
        let err3 = ingest_colab_job(
            None,
            ColabArg {
                action: Some("ingest".into()),
                job_id: Some(bad_id_3),
                drive_queue_dir: Some(drive_root.to_string_lossy().into_owned()),
                out_dir: Some(temp_base.join("out3").to_string_lossy().into_owned()),
                spdx_license: Some("CC-BY-NC-ND-4.0".into()),
                attribution_notice: Some("Copyright (c) 2026 Timothy Charles Holborn".into()),
                auto_convert_10d: Some(true),
                ..Default::default()
            },
        )
        .expect_err("must fail closed when multi_backend_wgsl_webgl2_verified == false");
        assert!(err3.contains("WGSL/WebGL2"));

        // Case D: Ungated job MUST NOT pass promote_staged
        let ungated_id = write_job("ungated", None);
        let staged_ungated = ingest_colab_job(
            None,
            ColabArg {
                action: Some("ingest".into()),
                job_id: Some(ungated_id.clone()),
                drive_queue_dir: Some(drive_root.to_string_lossy().into_owned()),
                out_dir: Some(temp_base.join("out-ungated").to_string_lossy().into_owned()),
                spdx_license: Some("CC-BY-NC-ND-4.0".into()),
                attribution_notice: Some("Copyright (c) 2026 Timothy Charles Holborn".into()),
                auto_convert_10d: Some(true),
                ..Default::default()
            },
        )
        .expect("ungated ingest lands in staging quarantine");
        assert_eq!(staged_ungated["quarantine_state"], "collected_staged_quarantine");
        let promote_err = dispatch(
            None,
            ColabArg {
                action: Some("promote_staged".into()),
                job_id: Some(ungated_id),
                ..Default::default()
            },
        )
        .expect_err("promote_staged must reject ungated receipt");
        assert!(promote_err.contains("ColabMechanicalGateReport"));

        // Case E: All gates passing + NVML joules succeeds, records NVML joules in changelog, and promotes cleanly
        let ok_id = write_job("ok-nvml", Some(passing_mechanical_gate(Some(4125.5))));
        let out_ok = temp_base.join("out-ok");
        let ok_res = ingest_colab_job(
            None,
            ColabArg {
                action: Some("ingest".into()),
                job_id: Some(ok_id.clone()),
                drive_queue_dir: Some(drive_root.to_string_lossy().into_owned()),
                out_dir: Some(out_ok.to_string_lossy().into_owned()),
                spdx_license: Some("CC-BY-NC-ND-4.0".into()),
                attribution_notice: Some("Copyright (c) 2026 Timothy Charles Holborn".into()),
                auto_convert_10d: Some(true),
                ..Default::default()
            },
        )
        .expect("verified mechanical gate must ingest cleanly");
        assert_eq!(ok_res["status"], "converted_10d_v2");
        assert_eq!(ok_res["quarantine_state"], "collected_staged_quarantine");

        let cl_bytes = fs::read(out_ok.join(".synth").join("changelog.json")).unwrap();
        let cl_val: Value = serde_json::from_slice(&cl_bytes).unwrap();
        assert_eq!(cl_val["revisions"][0]["economics"]["estimated_energy_joules"], 4125.5);

        let promoted = dispatch(
            None,
            ColabArg {
                action: Some("promote_staged".into()),
                job_id: Some(ok_id),
                ..Default::default()
            },
        )
        .expect("promote_staged must succeed when all gates verify");
        assert_eq!(promoted["status"], "promoted_activated");
        assert_eq!(promoted["quarantine_state"], "promoted_activated");
        assert_eq!(promoted["mechanical_gate_verified"], true);
        assert_eq!(promoted["nvml_measured_joules"], 4125.5);

        if let Some(prev) = prev_bookmark_root {
            std::env::set_var("SYNTH_BOOKMARK_ROOT", prev);
        } else {
            std::env::remove_var("SYNTH_BOOKMARK_ROOT");
        }
        let _ = fs::remove_dir_all(&temp_base);
    }

    #[test]
    fn colab_mcp_cells_covers_v2_waves_pins_nvme_profiles_and_nvml() {
        let cells_resp = dispatch(
            None,
            ColabArg {
                action: Some("colab_mcp_cells".into()),
                ..Default::default()
            },
        )
        .expect("colab_mcp_cells must succeed");

        assert_eq!(cells_resp["schema"], "synth.colab-mcp-cells/v2");
        assert_eq!(cells_resp["wave_protocol"], "synth.colab-wave/v2");
        let cells = cells_resp["cells"].as_array().expect("cells array");
        assert!(cells.len() >= 4);

        let combined_source: String = cells
            .iter()
            .filter_map(|c| c.get("source").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n");

        assert!(combined_source.contains("manifest-pins.json"));
        assert!(combined_source.contains("/content/scratch"));
        assert!(combined_source.contains("profile_a_nvidia_gpu_cuda_vulkan"));
        assert!(combined_source.contains("profile_b_high_ram_cpu"));
        assert!(combined_source.contains("profile_c_google_tpu_openxla"));
        assert!(combined_source.contains("pynvml"));
        assert!(combined_source.contains("synth.colab-wave/v2"));
    }

    #[test]
    fn routines_catalog_exposes_v2_waves_presets_and_hardware_profiles() {
        let cat = routines_catalog_json();
        let waves = cat["waves"].as_array().expect("waves array");
        assert_eq!(waves.len(), 4);
        assert_eq!(waves[0]["id"], "domain_3d_master_wave");
        assert_eq!(waves[1]["id"], "ontology_factory_wave");
        assert_eq!(waves[2]["id"], "multiscale_sim_bake_wave");
        assert_eq!(waves[3]["id"], "model_vault_p64_wave");

        let preset = &cat["presets"]["wellfair_human_anatomy_atlas"];
        assert_eq!(preset["priority"], "segment_2_priority_1");
        assert_eq!(preset["morph_space"], "SSM");
        assert!(preset["kinematic_lods"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "KLOD0"));
        assert!(preset["ontology_corpora"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "Bio2RDF"));

        assert!(cat["hardware_profiles"]["profile_a_nvidia_gpu_cuda_vulkan"].is_object());
        assert!(cat["hardware_profiles"]["profile_b_high_ram_cpu"].is_object());
        assert!(cat["hardware_profiles"]["profile_c_google_tpu_openxla"].is_object());
        assert!(cat["toolchain_bundle"].is_object());
    }

    #[test]
    fn gpu_requirement_evaluation_checks_profile_vram_and_preferred_gpu() {
        let req_24 = ColabGpuRequirement {
            hardware_profile: ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan,
            min_vram_gib: 24,
            preferred_gpus: vec!["A100".into(), "L4".into()],
            require_cuda: true,
        };

        // Reject CPU runtime
        let (ok, _) = evaluate_gpu_requirement(
            &req_24,
            Some("profile_b_high_ram_cpu"),
            Some("CPU"),
            0,
            Some("none"),
        );
        assert!(!ok);

        // Reject T4 (15360 MiB < 24 GiB)
        let (ok, _) = evaluate_gpu_requirement(
            &req_24,
            Some("profile_a_nvidia_gpu_cuda_vulkan"),
            Some("Tesla T4"),
            15360,
            Some("12.4"),
        );
        assert!(!ok);

        // Accept L4 (~23034 MiB reported VRAM on 24GB card)
        let (ok, _) = evaluate_gpu_requirement(
            &req_24,
            Some("profile_a_nvidia_gpu_cuda_vulkan"),
            Some("NVIDIA L4"),
            23034,
            Some("12.4"),
        );
        assert!(ok);

        // Reject L4 when A100 is explicitly preferred
        let req_a100_only = ColabGpuRequirement {
            hardware_profile: ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan,
            min_vram_gib: 40,
            preferred_gpus: vec!["A100".into()],
            require_cuda: true,
        };
        let (ok, _) = evaluate_gpu_requirement(
            &req_a100_only,
            Some("profile_a_nvidia_gpu_cuda_vulkan"),
            Some("NVIDIA L4"),
            23034,
            Some("12.4"),
        );
        assert!(!ok);
        let (ok, _) = evaluate_gpu_requirement(
            &req_a100_only,
            Some("profile_a_nvidia_gpu_cuda_vulkan"),
            Some("NVIDIA A100-SXM4-40GB"),
            40536,
            Some("12.4"),
        );
        assert!(ok);
    }

    #[test]
    fn schedule_retries_until_required_gpu_heartbeat_arrives_and_dispatches() {
        static TEST_ENV_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        let _env_guard = TEST_ENV_LOCK
            .get_or_init(|| Mutex::new(()))
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let prev_bm = std::env::var("SYNTH_BOOKMARK_ROOT").ok();
        let prev_in = std::env::var("SYNTH_INPUT_ROOT").ok();
        let temp_base = std::env::temp_dir().join(format!(
            "synth-colab-sched-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let input_dir = temp_base.join("inputs");
        let drive_dir = temp_base.join("drive");
        fs::create_dir_all(&input_dir).unwrap();
        fs::create_dir_all(drive_dir.join("queue").join("pending")).unwrap();
        let img_path = input_dir.join("ref.png");
        fs::write(&img_path, b"\x89PNG\r\n\x1a\nfake").unwrap();

        std::env::set_var("SYNTH_BOOKMARK_ROOT", &temp_base);
        std::env::set_var("SYNTH_INPUT_ROOT", &input_dir);

        // 1. Schedule when no GPU worker is online -> waiting_for_gpu
        let sched_resp = dispatch(
            None,
            ColabArg {
                action: Some("schedule".into()),
                job_id: Some("sched-a100-test".into()),
                routine: Some("trellis2_image_to_3d".into()),
                image_path: Some("ref.png".into()),
                spdx_license: Some("CC-BY-NC-ND-4.0".into()),
                attribution_notice: Some("Copyright (c) 2026 Timothy Charles Holborn".into()),
                transport: Some("drive_queue".into()),
                drive_queue_dir: Some(drive_dir.to_string_lossy().into_owned()),
                retry_interval_minutes: Some(5),
                min_vram_gib: Some(40),
                preferred_gpus: Some(vec!["A100".into()]),
                ..Default::default()
            },
        )
        .expect("schedule must succeed");
        assert_eq!(sched_resp["status"], "waiting_for_gpu");
        assert_eq!(sched_resp["schedule"]["attempt_count"], 1);
        assert!(!drive_dir
            .join("queue")
            .join("pending")
            .join("sched-a100-test")
            .join("job.json")
            .is_file());

        // 2. Write a T4 16GB heartbeat -> force tick must still stay waiting_for_gpu
        let hb_path = drive_dir.join("queue").join("worker_heartbeat.json");
        fs::write(
            &hb_path,
            serde_json::to_vec_pretty(&json!({
                "schema": "synth.colab-worker-heartbeat/v1",
                "updated_at_epoch_s": now_secs(),
                "hardware_profile": "profile_a_nvidia_gpu_cuda_vulkan",
                "hardware": {
                    "gpu_name": "Tesla T4",
                    "vram_total_mib": 15360,
                    "cuda_version": "12.4"
                }
            }))
            .unwrap(),
        )
        .unwrap();

        let tick1 = dispatch(
            None,
            ColabArg {
                action: Some("tick_schedules".into()),
                job_id: Some("sched-a100-test".into()),
                force_probe: Some(true),
                ..Default::default()
            },
        )
        .expect("tick 1 must succeed");
        assert_eq!(tick1["waiting_remaining"], 1);
        assert_eq!(tick1["submitted"].as_array().unwrap().len(), 0);
        assert_eq!(tick1["results"][0]["probe"]["gpu_name"], "Tesla T4");

        // 3. Write an A100 40GB heartbeat -> tick must acquire & submit!
        fs::write(
            &hb_path,
            serde_json::to_vec_pretty(&json!({
                "schema": "synth.colab-worker-heartbeat/v1",
                "updated_at_epoch_s": now_secs(),
                "hardware_profile": "profile_a_nvidia_gpu_cuda_vulkan",
                "hardware": {
                    "gpu_name": "NVIDIA A100-SXM4-40GB",
                    "vram_total_mib": 40536,
                    "cuda_version": "12.4"
                }
            }))
            .unwrap(),
        )
        .unwrap();

        let tick2 = dispatch(
            None,
            ColabArg {
                action: Some("tick_schedules".into()),
                job_id: Some("sched-a100-test".into()),
                force_probe: Some(true),
                ..Default::default()
            },
        )
        .expect("tick 2 must succeed");
        assert_eq!(tick2["waiting_remaining"], 0);
        assert_eq!(tick2["submitted"], json!(["sched-a100-test"]));
        assert!(drive_dir
            .join("queue")
            .join("pending")
            .join("sched-a100-test")
            .join("job.json")
            .is_file());

        // 4. Test cancel_schedule on a second job
        let _ = fs::remove_file(&hb_path);
        let sched2 = dispatch(
            None,
            ColabArg {
                action: Some("schedule".into()),
                job_id: Some("sched-cancel-test".into()),
                routine: Some("trellis2_image_to_3d".into()),
                image_path: Some("ref.png".into()),
                spdx_license: Some("CC-BY-NC-ND-4.0".into()),
                attribution_notice: Some("Copyright (c) 2026 Timothy Charles Holborn".into()),
                transport: Some("drive_queue".into()),
                drive_queue_dir: Some(drive_dir.to_string_lossy().into_owned()),
                retry_interval_minutes: Some(10),
                ..Default::default()
            },
        )
        .expect("second schedule must succeed");
        assert_eq!(sched2["status"], "waiting_for_gpu");

        let cancel_resp = dispatch(
            None,
            ColabArg {
                action: Some("cancel_schedule".into()),
                job_id: Some("sched-cancel-test".into()),
                ..Default::default()
            },
        )
        .expect("cancel_schedule must succeed");
        assert_eq!(cancel_resp["status"], "cancelled");

        if let Some(prev) = prev_bm {
            std::env::set_var("SYNTH_BOOKMARK_ROOT", prev);
        } else {
            std::env::remove_var("SYNTH_BOOKMARK_ROOT");
        }
        if let Some(prev) = prev_in {
            std::env::set_var("SYNTH_INPUT_ROOT", prev);
        } else {
            std::env::remove_var("SYNTH_INPUT_ROOT");
        }
        let _ = fs::remove_dir_all(&temp_base);
    }
}
