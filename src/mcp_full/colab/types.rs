// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::now_secs;
use serde::{Deserialize, Serialize};
use serde_json::Value;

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
