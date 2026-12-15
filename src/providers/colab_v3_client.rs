//! Google Colab Wave v3.0 (`synth.colab-wave/v3`) HTTP (`:8099` Bearer) & Drive Queue Client
//! for Webizen AI Synth Storytelling Volume II (`FR-COL-01..06`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn
//! https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
//!
//! Enforces:
//! - Canonical 5 FRS Vol II §2.1 story synthesis waves (`linear_video_diffusion_shot_wave`,
//!   `narrative_storyboard_and_guide_wave`, `cg_3d_scene_path_trace_wave`,
//!   `hybrid_plate_and_cg_composite_wave`, `sonic_dialogue_foley_score_wave`).
//! - 8-stage atomic NVMe -> Google Drive execution model (`COLAB_WAVE_STAGES_V3`).
//! - Split GPU/CPU/TPU hardware profile routing (`ProfileA1L4`, `ProfileA2A100H100`,
//!   `ProfileBHighRamQ42`, `ProfileCTpuJax`) via `validate_routine_against_hardware_profile_v3`.
//! - Fail-closed `Sphere::Selfhood` `TaintedLocalOnly` egress prevention, dual `QECP`
//!   (`Ed25519 + ML-DSA-87`) living-person voice/likeness consent, `< 3.0 Hz` ITU-R BT.1702
//!   Harding safety bounds, non-empty Bearer token requirement, non-2xx HTTP rejection, and
//!   BLAKE3 (+ optional SHA-256) digest verification on every retrieved artifact.

use crate::mcp_full::colab::{
    resolve_colab_api_token, validate_pre_flight_chain_of_title, validate_safe_component,
    validate_worker_endpoint_url,
};
use qualia_core_db::q_hash;
use qualia_core_db::story_bible::{
    SignedVoiceConsentVaultEntry, CONSENT_SCOPE_EXTERNAL_BURST, CONSENT_SCOPE_LIKENESS_RENDER,
    CONSENT_SCOPE_VOICE_SYNTHESIS, FLICKS_PER_SECOND, SIGNED_VOICE_CONSENT_WIRE_LEN,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use std::ffi::OsStr;
use std::fmt;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const COLAB_WAVE_SCHEMA_V3: &str = "synth.colab-wave/v3";
pub const COLAB_SHOT_CHECKPOINT_SCHEMA_V3: &str = "synth.colab-shot-checkpoint/v3";
pub const COLAB_JOB_STATUS_SCHEMA_V3: &str = "synth.colab-job-status/v3";
pub const COLAB_ARTIFACT_RECEIPT_SCHEMA_V3: &str = "synth.colab-artifact-receipt/v3";

pub const COLAB_DEFAULT_PORT_V3: u16 = 8099;
pub const COLAB_V3_DEFAULT_TIMEOUT_SECS: u64 = 60;
pub const COLAB_V3_DOWNLOAD_TIMEOUT_SECS: u64 = 180;
pub const COLAB_V3_MAX_ARTIFACT_BYTES: usize = 512 * 1024 * 1024;
pub const COLAB_V3_PROLOG_SENTINEL_MAX_BYTES: u64 = 42 * 1024 * 1024;
pub const COLAB_V3_HARDING_MAX_FLASH_HZ: f64 = 3.0;
pub const COLAB_V3_FLICKS_PER_SECOND: u64 = FLICKS_PER_SECOND;

const USER_AGENT_V3: &str = "Webizen-AI-Synth-ColabV3/0.1 (+https://github.com/mediaprophet/synth)";
const MAX_HTTP_STATUS_JSON_BYTES: usize = 32 * 1024 * 1024;
const MAX_HTTP_ERROR_BODY_BYTES: usize = 4096;

/// Canonical FRS Vol II §2.1 routine IDs.
pub const ROUTINE_NARRATIVE_STORYBOARD_AND_GUIDE_WAVE: &str = "narrative_storyboard_and_guide_wave";
pub const ROUTINE_LINEAR_VIDEO_DIFFUSION_SHOT_WAVE: &str = "linear_video_diffusion_shot_wave";
pub const ROUTINE_CG_3D_SCENE_PATH_TRACE_WAVE: &str = "cg_3d_scene_path_trace_wave";
pub const ROUTINE_HYBRID_PLATE_AND_CG_COMPOSITE_WAVE: &str = "hybrid_plate_and_cg_composite_wave";
pub const ROUTINE_SONIC_DIALOGUE_FOLEY_SCORE_WAVE: &str = "sonic_dialogue_foley_score_wave";

pub const COLAB_V3_CANONICAL_ROUTINES: [&str; 5] = [
    ROUTINE_NARRATIVE_STORYBOARD_AND_GUIDE_WAVE,
    ROUTINE_LINEAR_VIDEO_DIFFUSION_SHOT_WAVE,
    ROUTINE_CG_3D_SCENE_PATH_TRACE_WAVE,
    ROUTINE_HYBRID_PLATE_AND_CG_COMPOSITE_WAVE,
    ROUTINE_SONIC_DIALOGUE_FOLEY_SCORE_WAVE,
];

/// Canonical 8-stage `synth.colab-wave/v3` execution sequence.
pub const COLAB_WAVE_STAGES_V3: [&str; 8] = [
    "01_ingest_and_consent_verify",
    "02_previs_6channel_guides",
    "03_geometry_rig_3dgs_lod",
    "04_surface_emf_wave_optics",
    "05_video_cg_shot_synthesis",
    "06_qac64_spatial_audio_foley",
    "07_oklab_continuity_and_seal",
    "08_harding_r128_sentinel_gate",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColabV3ClientError {
    SanctuaryTainted(String),
    MissingBearerToken,
    MissingEndpointUrl,
    InvalidEndpointUrl(String),
    InvalidSafeComponent(String),
    InvalidDigest(String),
    UnsupportedRoutine(String),
    HardwareRoutingRejected(String),
    ConsentOrSafetyRejected(String),
    HttpStatus {
        status: u16,
        method: String,
        path: String,
        detail: String,
    },
    Transport(String),
    ProtocolMismatch(String),
    Blake3DigestMismatch {
        filename: String,
        expected: String,
        actual: String,
    },
    Sha256DigestMismatch {
        filename: String,
        expected: String,
        actual: String,
    },
    ArtifactSizeExceeded {
        filename: String,
        actual: u64,
        max: u64,
    },
    Io(String),
    Json(String),
}

impl fmt::Display for ColabV3ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SanctuaryTainted(msg) => write!(f, "sanctuary_tainted: {msg}"),
            Self::MissingBearerToken => write!(
                f,
                "missing_bearer_token: Colab Wave v3 HTTP transport requires a non-empty Authorization Bearer token"
            ),
            Self::MissingEndpointUrl => write!(
                f,
                "missing_endpoint_url: Colab Wave v3 HTTP endpoint URL is not configured"
            ),
            Self::InvalidEndpointUrl(msg) => write!(f, "invalid_endpoint_url: {msg}"),
            Self::InvalidSafeComponent(msg) => write!(f, "invalid_safe_component: {msg}"),
            Self::InvalidDigest(msg) => write!(f, "invalid_digest: {msg}"),
            Self::UnsupportedRoutine(msg) => write!(f, "unsupported_routine: {msg}"),
            Self::HardwareRoutingRejected(msg) => write!(f, "hardware_routing_rejected: {msg}"),
            Self::ConsentOrSafetyRejected(msg) => write!(f, "consent_or_safety_rejected: {msg}"),
            Self::HttpStatus {
                status,
                method,
                path,
                detail,
            } => {
                if detail.is_empty() {
                    write!(f, "http_status {status} on {method} {path}")
                } else {
                    write!(f, "http_status {status} on {method} {path}: {detail}")
                }
            }
            Self::Transport(msg) => write!(f, "http_transport_error: {msg}"),
            Self::ProtocolMismatch(msg) => write!(f, "protocol_mismatch: {msg}"),
            Self::Blake3DigestMismatch {
                filename,
                expected,
                actual,
            } => write!(
                f,
                "blake3_digest_mismatch on `{filename}`: expected {expected}, got {actual}"
            ),
            Self::Sha256DigestMismatch {
                filename,
                expected,
                actual,
            } => write!(
                f,
                "sha256_digest_mismatch on `{filename}`: expected {expected}, got {actual}"
            ),
            Self::ArtifactSizeExceeded {
                filename,
                actual,
                max,
            } => write!(
                f,
                "artifact_size_exceeded for `{filename}`: {actual} bytes exceeds cap {max} bytes"
            ),
            Self::Io(msg) => write!(f, "io_error: {msg}"),
            Self::Json(msg) => write!(f, "json_error: {msg}"),
        }
    }
}

impl std::error::Error for ColabV3ClientError {}

/// Five canonical Storytelling Volume II (`FR-COL-01..05`) burst routines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColabV3Routine {
    #[serde(rename = "narrative_storyboard_and_guide_wave")]
    NarrativeStoryboardAndGuideWave,
    #[serde(rename = "linear_video_diffusion_shot_wave")]
    LinearVideoDiffusionShotWave,
    #[serde(rename = "cg_3d_scene_path_trace_wave")]
    Cg3dScenePathTraceWave,
    #[serde(rename = "hybrid_plate_and_cg_composite_wave")]
    HybridPlateAndCgCompositeWave,
    #[serde(rename = "sonic_dialogue_foley_score_wave")]
    SonicDialogueFoleyScoreWave,
}

impl ColabV3Routine {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NarrativeStoryboardAndGuideWave => ROUTINE_NARRATIVE_STORYBOARD_AND_GUIDE_WAVE,
            Self::LinearVideoDiffusionShotWave => ROUTINE_LINEAR_VIDEO_DIFFUSION_SHOT_WAVE,
            Self::Cg3dScenePathTraceWave => ROUTINE_CG_3D_SCENE_PATH_TRACE_WAVE,
            Self::HybridPlateAndCgCompositeWave => ROUTINE_HYBRID_PLATE_AND_CG_COMPOSITE_WAVE,
            Self::SonicDialogueFoleyScoreWave => ROUTINE_SONIC_DIALOGUE_FOLEY_SCORE_WAVE,
        }
    }

    pub const fn frs_requirement_id(self) -> &'static str {
        match self {
            Self::NarrativeStoryboardAndGuideWave => "FR-COL-01",
            Self::LinearVideoDiffusionShotWave => "FR-COL-02",
            Self::Cg3dScenePathTraceWave => "FR-COL-03",
            Self::HybridPlateAndCgCompositeWave => "FR-COL-04",
            Self::SonicDialogueFoleyScoreWave => "FR-COL-05",
        }
    }

    pub const fn default_artifact_extension(self) -> &'static str {
        match self {
            Self::NarrativeStoryboardAndGuideWave => "exr",
            Self::LinearVideoDiffusionShotWave => "mp4",
            Self::Cg3dScenePathTraceWave => "exr",
            Self::HybridPlateAndCgCompositeWave => "exr",
            Self::SonicDialogueFoleyScoreWave => "qac",
        }
    }

    pub const fn default_min_vram_gib(self) -> u32 {
        match self {
            Self::NarrativeStoryboardAndGuideWave => 16,
            Self::LinearVideoDiffusionShotWave => 24,
            Self::Cg3dScenePathTraceWave => 24,
            Self::HybridPlateAndCgCompositeWave => 24,
            Self::SonicDialogueFoleyScoreWave => 8,
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "narrative_storyboard_and_guide_wave" => Ok(Self::NarrativeStoryboardAndGuideWave),
            "linear_video_diffusion_shot_wave" => Ok(Self::LinearVideoDiffusionShotWave),
            "cg_3d_scene_path_trace_wave" => Ok(Self::Cg3dScenePathTraceWave),
            "hybrid_plate_and_cg_composite_wave" => Ok(Self::HybridPlateAndCgCompositeWave),
            "sonic_dialogue_foley_score_wave" => Ok(Self::SonicDialogueFoleyScoreWave),
            other => Err(format!(
                "unknown Colab Wave v3 routine `{other}`; expected one of: {}",
                COLAB_V3_CANONICAL_ROUTINES.join(", ")
            )),
        }
    }
}

impl fmt::Display for ColabV3Routine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ColabV3Routine {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// Canonical 8-stage `synth.colab-wave/v3` execution model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ColabWaveStageV3 {
    #[serde(rename = "01_ingest_and_consent_verify")]
    IngestAndConsentVerify,
    #[serde(rename = "02_previs_6channel_guides")]
    Previs6ChannelGuides,
    #[serde(rename = "03_geometry_rig_3dgs_lod")]
    GeometryRig3dgsLod,
    #[serde(rename = "04_surface_emf_wave_optics")]
    SurfaceEmfWaveOptics,
    #[serde(rename = "05_video_cg_shot_synthesis")]
    VideoCgShotSynthesis,
    #[serde(rename = "06_qac64_spatial_audio_foley")]
    Qac64SpatialAudioFoley,
    #[serde(rename = "07_oklab_continuity_and_seal")]
    OklabContinuityAndSeal,
    #[serde(rename = "08_harding_r128_sentinel_gate")]
    HardingR128SentinelGate,
}

impl ColabWaveStageV3 {
    pub const fn all() -> [Self; 8] {
        [
            Self::IngestAndConsentVerify,
            Self::Previs6ChannelGuides,
            Self::GeometryRig3dgsLod,
            Self::SurfaceEmfWaveOptics,
            Self::VideoCgShotSynthesis,
            Self::Qac64SpatialAudioFoley,
            Self::OklabContinuityAndSeal,
            Self::HardingR128SentinelGate,
        ]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::IngestAndConsentVerify => "01_ingest_and_consent_verify",
            Self::Previs6ChannelGuides => "02_previs_6channel_guides",
            Self::GeometryRig3dgsLod => "03_geometry_rig_3dgs_lod",
            Self::SurfaceEmfWaveOptics => "04_surface_emf_wave_optics",
            Self::VideoCgShotSynthesis => "05_video_cg_shot_synthesis",
            Self::Qac64SpatialAudioFoley => "06_qac64_spatial_audio_foley",
            Self::OklabContinuityAndSeal => "07_oklab_continuity_and_seal",
            Self::HardingR128SentinelGate => "08_harding_r128_sentinel_gate",
        }
    }

    pub const fn stage_index(self) -> u8 {
        match self {
            Self::IngestAndConsentVerify => 1,
            Self::Previs6ChannelGuides => 2,
            Self::GeometryRig3dgsLod => 3,
            Self::SurfaceEmfWaveOptics => 4,
            Self::VideoCgShotSynthesis => 5,
            Self::Qac64SpatialAudioFoley => 6,
            Self::OklabContinuityAndSeal => 7,
            Self::HardingR128SentinelGate => 8,
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim() {
            "01_ingest_and_consent_verify" => Ok(Self::IngestAndConsentVerify),
            "02_previs_6channel_guides" => Ok(Self::Previs6ChannelGuides),
            "03_geometry_rig_3dgs_lod" => Ok(Self::GeometryRig3dgsLod),
            "04_surface_emf_wave_optics" => Ok(Self::SurfaceEmfWaveOptics),
            "05_video_cg_shot_synthesis" => Ok(Self::VideoCgShotSynthesis),
            "06_qac64_spatial_audio_foley" => Ok(Self::Qac64SpatialAudioFoley),
            "07_oklab_continuity_and_seal" => Ok(Self::OklabContinuityAndSeal),
            "08_harding_r128_sentinel_gate" => Ok(Self::HardingR128SentinelGate),
            other => Err(format!("unknown Colab Wave v3 stage `{other}`")),
        }
    }
}

impl fmt::Display for ColabWaveStageV3 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Split v3 hardware execution profiles (`A1 L4`, `A2 A100/H100`, `B High-RAM .q42`, `C TPU JAX/OpenXLA`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColabHardwareProfileV3 {
    ProfileA1L4,
    ProfileA2A100H100,
    ProfileBHighRamQ42,
    ProfileCTpuJax,
}

impl ColabHardwareProfileV3 {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ProfileA1L4 => "profile_a1_nvidia_l4_24gb",
            Self::ProfileA2A100H100 => "profile_a2_nvidia_a100_h100_80gb",
            Self::ProfileBHighRamQ42 => "profile_b_high_ram_cpu",
            Self::ProfileCTpuJax => "profile_c_google_tpu_openxla",
        }
    }

    pub const fn anvil_profile_tag(self) -> &'static str {
        match self {
            Self::ProfileA1L4 => "H4",
            Self::ProfileA2A100H100 => "H5",
            Self::ProfileBHighRamQ42 => "CPU-83GB",
            Self::ProfileCTpuJax => "TPU-OpenXLA",
        }
    }

    pub const fn nominal_vram_gib(self) -> u32 {
        match self {
            Self::ProfileA1L4 => 24,
            Self::ProfileA2A100H100 => 80,
            Self::ProfileBHighRamQ42 | Self::ProfileCTpuJax => 0,
        }
    }

    pub const fn is_nvidia_gpu(self) -> bool {
        matches!(self, Self::ProfileA1L4 | Self::ProfileA2A100H100)
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        let normalized = raw.trim().to_ascii_lowercase();
        match normalized.as_str() {
            "profile_a1_nvidia_l4_24gb"
            | "profilea1l4"
            | "profile_a1_l4"
            | "profile_a1"
            | "a1"
            | "l4" => Ok(Self::ProfileA1L4),
            "profile_a2_nvidia_a100_h100_80gb"
            | "profilea2a100h100"
            | "profile_a2_a100_h100"
            | "profile_a2"
            | "a2"
            | "a100"
            | "h100" => Ok(Self::ProfileA2A100H100),
            "profile_b_high_ram_cpu"
            | "profilebhighramq42"
            | "profile_b_high_ram_q42"
            | "profile_b"
            | "b"
            | "high_ram_cpu"
            | "high_ram_q42" => Ok(Self::ProfileBHighRamQ42),
            "profile_c_google_tpu_openxla"
            | "profilectpujax"
            | "profile_c_tpu_jax"
            | "profile_c"
            | "c"
            | "tpu"
            | "openxla"
            | "jax" => Ok(Self::ProfileCTpuJax),
            other => Err(format!(
                "unknown ColabHardwareProfileV3 `{other}`; expected profile_a1_nvidia_l4_24gb | profile_a2_nvidia_a100_h100_80gb | profile_b_high_ram_cpu | profile_c_google_tpu_openxla"
            )),
        }
    }
}

impl fmt::Display for ColabHardwareProfileV3 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ColabHardwareProfileV3 {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl Serialize for ColabHardwareProfileV3 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for ColabHardwareProfileV3 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::parse(&raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwareRoutingDecisionV3 {
    pub routine: String,
    pub hardware_profile: ColabHardwareProfileV3,
    pub recommended_profile: ColabHardwareProfileV3,
    pub anvil_tier: String,
    pub allowed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
    pub reason: String,
}

fn contains_sanctuary_taint_value(val: &Value) -> bool {
    match val {
        Value::String(s) => {
            let trimmed = s.trim();
            trimmed.eq_ignore_ascii_case("TaintedLocalOnly")
                || trimmed.eq_ignore_ascii_case("sanctuary:TaintedLocalOnly")
        }
        Value::Array(items) => items.iter().any(contains_sanctuary_taint_value),
        Value::Object(map) => map.iter().any(|(k, v)| {
            let key_is_taint_flag = k.eq_ignore_ascii_case("sanctuary_tainted_local_only")
                || k.eq_ignore_ascii_case("tainted_local_only")
                || k.eq_ignore_ascii_case("TaintedLocalOnly");
            (key_is_taint_flag && v.as_bool() == Some(true)) || contains_sanctuary_taint_value(v)
        }),
        _ => false,
    }
}

/// Fail-closed hardware routing validation for `synth.colab-wave/v3`.
pub fn validate_routine_against_hardware_profile_v3(
    routine: &str,
    profile: ColabHardwareProfileV3,
    params: Option<&Value>,
) -> Result<HardwareRoutingDecisionV3, ColabV3ClientError> {
    let trimmed_routine = routine.trim();
    if trimmed_routine.is_empty() {
        return Err(ColabV3ClientError::UnsupportedRoutine(
            "routine name must not be empty".into(),
        ));
    }

    if let Some(p) = params {
        if contains_sanctuary_taint_value(p) {
            return Err(ColabV3ClientError::SanctuaryTainted(format!(
                "refused `{trimmed_routine}`: Sphere::Selfhood `TaintedLocalOnly` payloads cannot egress to remote Colab hardware"
            )));
        }
    }

    let p = params;
    let require_cinema_80gb = p
        .and_then(|v| v.get("require_cinema_master_80gb"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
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
    let min_vram_gib = p
        .and_then(|v| v.get("min_vram_gib"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let model_id = p
        .and_then(|v| v.get("model_id"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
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
    let is_openxla = exec_engine == "openxla"
        || exec_engine == "jax"
        || p.and_then(|v| v.get("tpu_xla_batch"))
            .and_then(Value::as_bool)
            .unwrap_or(false);

    if let Ok(story_routine) = ColabV3Routine::parse(trimmed_routine) {
        let needs_a2_80gb =
            require_cinema_80gb || min_vram_gib > 24 || model_id == "hunyuan_video_flf2v";
        let recommended = if needs_a2_80gb {
            ColabHardwareProfileV3::ProfileA2A100H100
        } else {
            ColabHardwareProfileV3::ProfileA1L4
        };

        return match profile {
            ColabHardwareProfileV3::ProfileCTpuJax => Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                "refused `{}` onto `{}`: Google TPU OpenXLA/JAX does not support v3 story diffusion, CUDA, Vulkan RAY_QUERY, 3DGS, or .emf rendering",
                story_routine.as_str(),
                profile.as_str()
            ))),
            ColabHardwareProfileV3::ProfileBHighRamQ42 => Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                "refused `{}` onto `{}`: ProfileBHighRamQ42 is reserved for CPU High-RAM .q42 compilation; v3 story waves require NVIDIA ProfileA1L4 or ProfileA2A100H100",
                story_routine.as_str(),
                profile.as_str()
            ))),
            ColabHardwareProfileV3::ProfileA1L4 => {
                if (exec_engine == "openxla" || exec_engine == "jax") && !req_cuda {
                    return Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                        "refused OpenXLA/JAX execution_engine on `{}`",
                        profile.as_str()
                    )));
                }
                if needs_a2_80gb {
                    return Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                        "refused `{}` onto `{}` (24 GiB VRAM): 80 GiB cinema master / `hunyuan_video_flf2v` / min_vram_gib={min_vram_gib} requires `{}`",
                        story_routine.as_str(),
                        profile.as_str(),
                        ColabHardwareProfileV3::ProfileA2A100H100.as_str()
                    )));
                }
                Ok(HardwareRoutingDecisionV3 {
                    routine: story_routine.as_str().to_owned(),
                    hardware_profile: profile,
                    recommended_profile: recommended,
                    anvil_tier: profile.anvil_profile_tag().to_owned(),
                    allowed: true,
                    warning: None,
                    reason: format!(
                        "Admitted {} ({}) on NVIDIA L4 24 GiB (Anvil H4 CUDA/Vulkan).",
                        story_routine.frs_requirement_id(),
                        story_routine.as_str()
                    ),
                })
            }
            ColabHardwareProfileV3::ProfileA2A100H100 => {
                if (exec_engine == "openxla" || exec_engine == "jax") && !req_cuda {
                    return Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                        "refused OpenXLA/JAX execution_engine on `{}`",
                        profile.as_str()
                    )));
                }
                Ok(HardwareRoutingDecisionV3 {
                    routine: story_routine.as_str().to_owned(),
                    hardware_profile: profile,
                    recommended_profile: recommended,
                    anvil_tier: profile.anvil_profile_tag().to_owned(),
                    allowed: true,
                    warning: None,
                    reason: format!(
                        "Admitted {} ({}) on NVIDIA A100/H100 40-80 GiB (Anvil H5 CUDA/Tensor/Vulkan).",
                        story_routine.frs_requirement_id(),
                        story_routine.as_str()
                    ),
                })
            }
        };
    }

    // Companion non-story v2/v3 ontology & simulation routines across Profile B and Profile C
    match trimmed_routine {
        "ontology_compile_q42" | "ontology_factory_wave" => match profile {
            ColabHardwareProfileV3::ProfileCTpuJax => {
                Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                    "refused `{trimmed_routine}` onto `{}`: massive .q42 compilation requires ProfileBHighRamQ42 (~83 GB System RAM + NVMe)",
                    profile.as_str()
                )))
            }
            ColabHardwareProfileV3::ProfileBHighRamQ42 => {
                if req_cuda || req_vulkan || req_nvdiffrast || req_ovoxel {
                    return Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                        "refused GPU-flagged `{trimmed_routine}` onto `{}`",
                        profile.as_str()
                    )));
                }
                Ok(HardwareRoutingDecisionV3 {
                    routine: trimmed_routine.to_owned(),
                    hardware_profile: profile,
                    recommended_profile: ColabHardwareProfileV3::ProfileBHighRamQ42,
                    anvil_tier: profile.anvil_profile_tag().to_owned(),
                    allowed: true,
                    warning: None,
                    reason: "Optimal routing: ProfileBHighRamQ42 compiles .q42/.qar volumes without consuming GPU Compute Units.".into(),
                })
            }
            ColabHardwareProfileV3::ProfileA1L4 | ColabHardwareProfileV3::ProfileA2A100H100 => {
                Ok(HardwareRoutingDecisionV3 {
                    routine: trimmed_routine.to_owned(),
                    hardware_profile: profile,
                    recommended_profile: ColabHardwareProfileV3::ProfileBHighRamQ42,
                    anvil_tier: profile.anvil_profile_tag().to_owned(),
                    allowed: true,
                    warning: Some("Compute-Unit Advisory: ProfileBHighRamQ42 (~83 GB RAM) is recommended for .q42 ontology waves.".into()),
                    reason: "Admitted with Compute-Unit advisory on NVIDIA GPU profile.".into(),
                })
            }
        },
        "multiscale_sim_bake_wave" | "model_vault_p64_wave" => match profile {
            ColabHardwareProfileV3::ProfileCTpuJax => {
                if req_cuda || req_vulkan || req_nvdiffrast || req_ovoxel {
                    return Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                        "refused CUDA/Vulkan/O-Voxel job `{trimmed_routine}` onto `{}`",
                        profile.as_str()
                    )));
                }
                if is_l6_quantum || is_openxla {
                    Ok(HardwareRoutingDecisionV3 {
                        routine: trimmed_routine.to_owned(),
                        hardware_profile: profile,
                        recommended_profile: ColabHardwareProfileV3::ProfileCTpuJax,
                        anvil_tier: profile.anvil_profile_tag().to_owned(),
                        allowed: true,
                        warning: None,
                        reason: "Admitted pure dense OpenXLA/JAX L6QuantumPhysics tensor contraction batch on TPU.".into(),
                    })
                } else {
                    Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                        "refused `{trimmed_routine}` onto `{}`: TPU admits only explicit L6QuantumPhysics / OpenXLA/JAX dense batches",
                        profile.as_str()
                    )))
                }
            }
            ColabHardwareProfileV3::ProfileBHighRamQ42 => {
                if req_cuda || req_vulkan || req_nvdiffrast || req_ovoxel {
                    return Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                        "refused GPU-required `{trimmed_routine}` onto `{}`",
                        profile.as_str()
                    )));
                }
                Ok(HardwareRoutingDecisionV3 {
                    routine: trimmed_routine.to_owned(),
                    hardware_profile: profile,
                    recommended_profile: ColabHardwareProfileV3::ProfileBHighRamQ42,
                    anvil_tier: profile.anvil_profile_tag().to_owned(),
                    allowed: true,
                    warning: None,
                    reason: "Admitted CPU/NVMe batch on ProfileBHighRamQ42.".into(),
                })
            }
            ColabHardwareProfileV3::ProfileA1L4 | ColabHardwareProfileV3::ProfileA2A100H100 => {
                if (exec_engine == "openxla" || exec_engine == "jax") && !req_cuda {
                    return Err(ColabV3ClientError::HardwareRoutingRejected(format!(
                        "refused OpenXLA-only `{trimmed_routine}` on `{}`; route to ProfileCTpuJax",
                        profile.as_str()
                    )));
                }
                Ok(HardwareRoutingDecisionV3 {
                    routine: trimmed_routine.to_owned(),
                    hardware_profile: profile,
                    recommended_profile: profile,
                    anvil_tier: profile.anvil_profile_tag().to_owned(),
                    allowed: true,
                    warning: None,
                    reason: "Admitted on NVIDIA GPU profile.".into(),
                })
            }
        },
        other => Err(ColabV3ClientError::UnsupportedRoutine(format!(
            "unsupported Colab Wave v3 routine `{other}`; expected one of: {}",
            COLAB_V3_CANONICAL_ROUTINES.join(", ")
        ))),
    }
}

/// Compute lowercase 64-char hex BLAKE3 digest of `bytes`.
pub fn compute_blake3_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// Compute lowercase 64-char hex SHA-256 digest of `bytes`.
pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Validate a 64-character hex digest (BLAKE3 or SHA-256), failing closed against placeholder fills.
pub fn validate_blake3_hex_64(hex: &str, label: &str) -> Result<String, ColabV3ClientError> {
    let trimmed = hex.trim();
    if trimmed.len() != 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ColabV3ClientError::InvalidDigest(format!(
            "{label} must be exactly 64 hexadecimal characters"
        )));
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("55aa004123") {
        return Err(ColabV3ClientError::InvalidDigest(format!(
            "{label} rejected: placeholder digest prefix `55aa004123`"
        )));
    }
    if lower.contains("0123456789abcdef0123456789abcdef") {
        return Err(ColabV3ClientError::InvalidDigest(format!(
            "{label} rejected: sequential placeholder substring"
        )));
    }
    for period in [1usize, 2, 4, 8, 16] {
        let unit = &lower[..period];
        if lower
            .as_bytes()
            .chunks_exact(period)
            .all(|chunk| chunk == unit.as_bytes())
        {
            return Err(ColabV3ClientError::InvalidDigest(format!(
                "{label} rejected: periodic placeholder pattern (period {period})"
            )));
        }
    }
    let zero_count = lower.bytes().filter(|&b| b == b'0').count();
    if zero_count >= 32 {
        return Err(ColabV3ClientError::InvalidDigest(format!(
            "{label} rejected: zero-padded placeholder digest ({zero_count}/64 zero nibbles)"
        )));
    }
    let mut seen = [false; 16];
    for b in lower.bytes() {
        let idx = match b {
            b'0'..=b'9' => (b - b'0') as usize,
            b'a'..=b'f' => (b - b'a' + 10) as usize,
            _ => unreachable!(),
        };
        seen[idx] = true;
    }
    let distinct = seen.iter().filter(|&&v| v).count();
    if distinct < 6 {
        return Err(ColabV3ClientError::InvalidDigest(format!(
            "{label} rejected: low-entropy placeholder digest ({distinct} distinct hex digits)"
        )));
    }
    if lower.matches("0123456789abcdef").count() >= 2
        || lower.matches("fedcba9876543210").count() >= 2
    {
        return Err(ColabV3ClientError::InvalidDigest(format!(
            "{label} rejected: sequential hex ramp placeholder digest"
        )));
    }
    Ok(lower)
}

fn decode_hex_bytes(hex: &str, label: &str) -> Result<Vec<u8>, ColabV3ClientError> {
    let trimmed = hex.trim();
    if trimmed.is_empty() || trimmed.len() % 2 != 0 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(ColabV3ClientError::InvalidDigest(format!(
            "{label} must be a non-empty even-length hexadecimal string"
        )));
    }
    let mut out = Vec::with_capacity(trimmed.len() / 2);
    for i in (0..trimmed.len()).step_by(2) {
        let byte = u8::from_str_radix(&trimmed[i..i + 2], 16).map_err(|_| {
            ColabV3ClientError::InvalidDigest(format!("{label} contains invalid hex byte"))
        })?;
        out.push(byte);
    }
    Ok(out)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterConsentGrantV3 {
    #[serde(alias = "id")]
    pub character_id: String,
    #[serde(default)]
    pub depicts_living_natural_person: bool,
    #[serde(default)]
    pub qecp_ed25519_verified: bool,
    #[serde(default)]
    pub qecp_ml_dsa_87_verified: bool,
    #[serde(default)]
    pub revoked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qecp_bundle_blake3: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qecp_consent_wire_hex: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotSpecV3 {
    pub scene_index: u32,
    pub shot_index: u32,
    pub shot_id: String,
    pub duration_flicks: u64,
    #[serde(alias = "guide_hash")]
    pub guide_blake3: String,
    #[serde(default)]
    pub sanctuary_tainted_local_only: bool,
    #[serde(default)]
    pub cryptomatte_actor_ids: Vec<String>,
    #[serde(default)]
    pub conditioning_channels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_ast_blake3: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColabV3InputArtifact {
    pub role: String,
    pub filename: String,
    pub blake3: String,
    pub bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base64_payload: Option<String>,
}

fn default_max_flash_hz_v3() -> f64 {
    2.4
}

fn default_target_lufs_v3() -> f64 {
    -23.0
}

fn default_quality_profile_v3() -> String {
    "production16".to_owned()
}

fn default_idle_timeout_v3() -> u32 {
    30
}

fn default_stages_v3() -> Vec<ColabWaveStageV3> {
    ColabWaveStageV3::all().to_vec()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColabWaveV3Manifest {
    pub schema: String,
    pub job_id: String,
    pub project_did: String,
    pub routine: ColabV3Routine,
    pub hardware_profile: ColabHardwareProfileV3,
    pub created_at_epoch_s: u64,
    pub steward_did: String,
    #[serde(alias = "license")]
    pub spdx_license: String,
    #[serde(alias = "attribution")]
    pub attribution_notice: String,
    #[serde(default = "default_idle_timeout_v3")]
    pub idle_timeout_minutes: u32,
    #[serde(default)]
    pub sanctuary_tainted_local_only: bool,
    pub model_id: String,
    #[serde(default)]
    pub require_cinema_master_80gb: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_vram_gib: Option<u32>,
    #[serde(default = "default_max_flash_hz_v3")]
    pub max_flash_hz: f64,
    #[serde(default = "default_target_lufs_v3")]
    pub target_lufs: f64,
    #[serde(default = "default_quality_profile_v3")]
    pub quality_profile: String,
    #[serde(default = "default_stages_v3")]
    pub stages: Vec<ColabWaveStageV3>,
    #[serde(default)]
    pub characters: Vec<CharacterConsentGrantV3>,
    pub shots: Vec<ShotSpecV3>,
    #[serde(default)]
    pub inputs: Vec<ColabV3InputArtifact>,
    #[serde(default)]
    pub params: Value,
}

impl ColabWaveV3Manifest {
    pub fn new(
        job_id: impl Into<String>,
        project_did: impl Into<String>,
        routine: ColabV3Routine,
        hardware_profile: ColabHardwareProfileV3,
        model_id: impl Into<String>,
        steward_did: impl Into<String>,
        spdx_license: impl Into<String>,
        attribution_notice: impl Into<String>,
        shots: Vec<ShotSpecV3>,
    ) -> Self {
        Self {
            schema: COLAB_WAVE_SCHEMA_V3.to_owned(),
            job_id: job_id.into(),
            project_did: project_did.into(),
            routine,
            hardware_profile,
            created_at_epoch_s: now_epoch_secs(),
            steward_did: steward_did.into(),
            spdx_license: spdx_license.into(),
            attribution_notice: attribution_notice.into(),
            idle_timeout_minutes: default_idle_timeout_v3(),
            sanctuary_tainted_local_only: false,
            model_id: model_id.into(),
            require_cinema_master_80gb: false,
            min_vram_gib: None,
            max_flash_hz: default_max_flash_hz_v3(),
            target_lufs: default_target_lufs_v3(),
            quality_profile: default_quality_profile_v3(),
            stages: default_stages_v3(),
            characters: Vec::new(),
            shots,
            inputs: Vec::new(),
            params: Value::Object(serde_json::Map::new()),
        }
    }

    /// Fail-closed pre-flight validation before any HTTP egress or Google Drive upload.
    pub fn validate_preflight(&self) -> Result<HardwareRoutingDecisionV3, ColabV3ClientError> {
        if self.schema != COLAB_WAVE_SCHEMA_V3 {
            return Err(ColabV3ClientError::ProtocolMismatch(format!(
                "manifest schema `{}` does not match `{COLAB_WAVE_SCHEMA_V3}`",
                self.schema
            )));
        }
        validate_safe_component(&self.job_id, "job_id")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;

        if self.sanctuary_tainted_local_only || contains_sanctuary_taint_value(&self.params) {
            return Err(ColabV3ClientError::SanctuaryTainted(format!(
                "job `{}` carries Sphere::Selfhood `TaintedLocalOnly`; external burst blocked fail-closed",
                self.job_id
            )));
        }
        for shot in &self.shots {
            if shot.sanctuary_tainted_local_only {
                return Err(ColabV3ClientError::SanctuaryTainted(format!(
                    "shot `{}` (scene {} shot {}) carries `TaintedLocalOnly`; external burst blocked fail-closed",
                    shot.shot_id, shot.scene_index, shot.shot_index
                )));
            }
        }

        validate_pre_flight_chain_of_title(
            Some(&self.spdx_license),
            Some(&self.attribution_notice),
            None,
            None,
            None,
            true,
        )
        .map_err(ColabV3ClientError::ConsentOrSafetyRejected)?;

        if self.model_id.trim().is_empty() {
            return Err(ColabV3ClientError::ConsentOrSafetyRejected(
                "manifest model_id must not be empty".into(),
            ));
        }

        let now_unix = now_epoch_secs();
        for ch in &self.characters {
            if ch.depicts_living_natural_person {
                if !ch.qecp_ed25519_verified || !ch.qecp_ml_dsa_87_verified || ch.revoked {
                    return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                        "living NaturalPerson `{}` lacks non-revoked dual QECP (Ed25519 + ML-DSA-87) voice/likeness consent",
                        ch.character_id
                    )));
                }
                let wire_hex = ch.qecp_consent_wire_hex.as_deref().ok_or_else(|| {
                    ColabV3ClientError::ConsentOrSafetyRejected(format!(
                        "living NaturalPerson `{}` missing mandatory `qecp_consent_wire_hex` signed QECP-87 consent bundle",
                        ch.character_id
                    ))
                })?;
                let wire_bytes = decode_hex_bytes(wire_hex, "character.qecp_consent_wire_hex")
                    .map_err(|e| {
                        ColabV3ClientError::ConsentOrSafetyRejected(format!(
                            "living NaturalPerson `{}` malformed `qecp_consent_wire_hex`: {e}",
                            ch.character_id
                        ))
                    })?;
                if wire_bytes.len() != SIGNED_VOICE_CONSENT_WIRE_LEN {
                    return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                        "living NaturalPerson `{}` QECP consent wire length {} != expected {SIGNED_VOICE_CONSENT_WIRE_LEN} bytes",
                        ch.character_id,
                        wire_bytes.len()
                    )));
                }
                let entry = SignedVoiceConsentVaultEntry::decode_slice(&wire_bytes).map_err(|e| {
                    ColabV3ClientError::ConsentOrSafetyRejected(format!(
                        "living NaturalPerson `{}` failed QECP-87 consent wire decode: {e:?}",
                        ch.character_id
                    ))
                })?;
                let required_scope = match self.routine {
                    ColabV3Routine::SonicDialogueFoleyScoreWave => {
                        CONSENT_SCOPE_EXTERNAL_BURST | CONSENT_SCOPE_VOICE_SYNTHESIS
                    }
                    _ => CONSENT_SCOPE_EXTERNAL_BURST | CONSENT_SCOPE_LIKENESS_RENDER,
                };
                let claim =
                    entry.verify_to_consent_claim_zero_heap(now_unix, required_scope, None);
                if !claim.qecp_ed25519_verified || !claim.qecp_ml_dsa_87_verified {
                    return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                        "living NaturalPerson `{}` failed cryptographic CNSA 2.0 QECP-87 verification (Ed25519={}, ML-DSA-87={})",
                        ch.character_id, claim.qecp_ed25519_verified, claim.qecp_ml_dsa_87_verified
                    )));
                }
                if claim.consent_revoked {
                    return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                        "living NaturalPerson `{}` QECP-87 consent bundle is revoked, expired, or missing required scope flags",
                        ch.character_id
                    )));
                }
                if !claim.depicts_living_natural_person || claim.typed_as_owl_thing_or_artifact {
                    return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                        "living NaturalPerson `{}` QECP-87 consent grant violates living-person identity/dignity invariant",
                        ch.character_id
                    )));
                }
                if ch.character_id.trim().is_empty()
                    || claim.character_did_hash != q_hash(ch.character_id.trim())
                {
                    return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                        "living NaturalPerson `{}` QECP-87 consent bundle character_did_hash mismatch",
                        ch.character_id
                    )));
                }
                if self.project_did.trim().is_empty()
                    || claim.consent_scope_project_did_hash != q_hash(self.project_did.trim())
                {
                    return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                        "living NaturalPerson `{}` QECP-87 consent bundle project_did_hash does not match manifest.project_did `{}`",
                        ch.character_id, self.project_did
                    )));
                }
                if let Some(ref digest) = ch.qecp_bundle_blake3 {
                    let expected_b3 =
                        validate_blake3_hex_64(digest, "character.qecp_bundle_blake3")?;
                    let actual_b3 = compute_blake3_hex(&wire_bytes);
                    if !actual_b3.eq_ignore_ascii_case(&expected_b3) {
                        return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                            "living NaturalPerson `{}` qecp_bundle_blake3 mismatch: expected {expected_b3}, got {actual_b3}",
                            ch.character_id
                        )));
                    }
                }
            }
        }

        if !self.max_flash_hz.is_finite()
            || self.max_flash_hz <= 0.0
            || self.max_flash_hz >= COLAB_V3_HARDING_MAX_FLASH_HZ
        {
            return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                "ITU-R BT.1702 Harding duty-of-care violation: max_flash_hz={} must be in (0.0, 3.0) Hz",
                self.max_flash_hz
            )));
        }

        if self.shots.is_empty() {
            return Err(ColabV3ClientError::ConsentOrSafetyRejected(
                "manifest must specify at least one shot".into(),
            ));
        }
        for shot in &self.shots {
            validate_safe_component(&shot.shot_id, "shot_id")
                .map_err(ColabV3ClientError::InvalidSafeComponent)?;
            if shot.scene_index == 0 || shot.shot_index == 0 {
                return Err(ColabV3ClientError::ProtocolMismatch(format!(
                    "shot `{}` must use 1-based scene_index and shot_index",
                    shot.shot_id
                )));
            }
            if shot.duration_flicks == 0 {
                return Err(ColabV3ClientError::ProtocolMismatch(format!(
                    "shot `{}` duration_flicks must be > 0",
                    shot.shot_id
                )));
            }
            validate_blake3_hex_64(&shot.guide_blake3, "shot.guide_blake3")?;
            if let Some(ref prompt_hash) = shot.prompt_ast_blake3 {
                validate_blake3_hex_64(prompt_hash, "shot.prompt_ast_blake3")?;
            }
        }

        for inp in &self.inputs {
            validate_safe_component(&inp.filename, "input filename")
                .map_err(ColabV3ClientError::InvalidSafeComponent)?;
            validate_blake3_hex_64(&inp.blake3, "input.blake3")?;
        }

        let mut routing_probe = match &self.params {
            Value::Object(m) => Value::Object(m.clone()),
            _ => Value::Object(serde_json::Map::new()),
        };
        if let Some(obj) = routing_probe.as_object_mut() {
            obj.insert(
                "require_cinema_master_80gb".into(),
                Value::Bool(self.require_cinema_master_80gb),
            );
            obj.insert("model_id".into(), Value::String(self.model_id.clone()));
            if let Some(min_vram) = self.min_vram_gib {
                obj.insert("min_vram_gib".into(), Value::Number(min_vram.into()));
            }
        }

        validate_routine_against_hardware_profile_v3(
            self.routine.as_str(),
            self.hardware_profile,
            Some(&routing_probe),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShotCheckpointState {
    Pending,
    Running,
    Completed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShotCheckpointV3 {
    pub schema: String,
    pub job_id: String,
    pub routine: ColabV3Routine,
    pub scene_index: u32,
    pub shot_index: u32,
    pub duration_flicks: u64,
    #[serde(alias = "guide_hash")]
    pub guide_blake3: String,
    pub model_id: String,
    pub model_sha256: String,
    pub stage: ColabWaveStageV3,
    pub artifact_filename: String,
    pub artifact_blake3: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_sha256: Option<String>,
    pub artifact_bytes: u64,
    pub status: ShotCheckpointState,
    #[serde(default)]
    pub completed_at_epoch_s: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nvml_measured_joules: Option<f64>,
}

impl ShotCheckpointV3 {
    pub fn checkpoint_filename(scene_index: u32, shot_index: u32) -> String {
        format!("shot_{scene_index:02}_{shot_index:03}.checkpoint.json")
    }

    pub fn filename(&self) -> String {
        Self::checkpoint_filename(self.scene_index, self.shot_index)
    }

    pub fn validate(&self, expected_job_id: &str) -> Result<(), ColabV3ClientError> {
        if self.schema != COLAB_SHOT_CHECKPOINT_SCHEMA_V3 {
            return Err(ColabV3ClientError::ProtocolMismatch(format!(
                "unexpected shot checkpoint schema `{}` (expected `{COLAB_SHOT_CHECKPOINT_SCHEMA_V3}`)",
                self.schema
            )));
        }
        validate_safe_component(&self.job_id, "checkpoint.job_id")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;
        if self.job_id != expected_job_id {
            return Err(ColabV3ClientError::ProtocolMismatch(format!(
                "checkpoint job_id `{}` does not match `{expected_job_id}`",
                self.job_id
            )));
        }
        if self.scene_index == 0 || self.shot_index == 0 || self.duration_flicks == 0 {
            return Err(ColabV3ClientError::ProtocolMismatch(
                "checkpoint scene_index, shot_index, and duration_flicks must be > 0".into(),
            ));
        }
        validate_safe_component(&self.artifact_filename, "checkpoint.artifact_filename")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;
        validate_blake3_hex_64(&self.model_sha256, "checkpoint.model_sha256")?;
        validate_blake3_hex_64(&self.guide_blake3, "checkpoint.guide_blake3")?;
        if self.status == ShotCheckpointState::Completed {
            validate_blake3_hex_64(&self.artifact_blake3, "checkpoint.artifact_blake3")?;
            if let Some(ref s256) = self.artifact_sha256 {
                validate_blake3_hex_64(s256, "checkpoint.artifact_sha256")?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColabWaveV3StageProgress {
    pub stage_index: u8,
    pub stage: ColabWaveStageV3,
    pub status: String,
    #[serde(default)]
    pub wall_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nvml_measured_joules: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColabWaveV3MechanicalGate {
    pub gate_id: String,
    pub passed: bool,
    pub prolog_sentinel_42mib_zero_heap_verified: bool,
    pub peak_sentinel_arena_bytes: u64,
    pub harding_max_flash_hz: f64,
    pub ebu_r128_integrated_lufs: f64,
    pub sanctuary_zero_taint_verified: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webgl2_texture_units_used: Option<u32>,
    pub whole_file_crc32c_verified: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nvml_measured_joules: Option<f64>,
}

impl ColabWaveV3MechanicalGate {
    pub fn verify_pass(&self) -> Result<(), ColabV3ClientError> {
        if !self.passed {
            return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                "mechanical gate `{}` did not pass",
                self.gate_id
            )));
        }
        if !self.prolog_sentinel_42mib_zero_heap_verified
            || self.peak_sentinel_arena_bytes > COLAB_V3_PROLOG_SENTINEL_MAX_BYTES
        {
            return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                "42 MiB Prolog Sentinel violation: verified={}, peak_bytes={}",
                self.prolog_sentinel_42mib_zero_heap_verified, self.peak_sentinel_arena_bytes
            )));
        }
        if !self.harding_max_flash_hz.is_finite()
            || self.harding_max_flash_hz >= COLAB_V3_HARDING_MAX_FLASH_HZ
        {
            return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                "ITU-R BT.1702 Harding gate violation: max_flash_hz={} >= 3.0 Hz",
                self.harding_max_flash_hz
            )));
        }
        if !self.ebu_r128_integrated_lufs.is_finite()
            || (self.ebu_r128_integrated_lufs - (-23.0)).abs() > 1.0
        {
            return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                "EBU R128 loudness gate violation: integrated_lufs={} outside -23.0 +/- 1.0 LUFS",
                self.ebu_r128_integrated_lufs
            )));
        }
        if !self.sanctuary_zero_taint_verified {
            return Err(ColabV3ClientError::SanctuaryTainted(
                "mechanical gate sanctuary_zero_taint_verified reported false".into(),
            ));
        }
        if !self.whole_file_crc32c_verified {
            return Err(ColabV3ClientError::ConsentOrSafetyRejected(
                "mechanical gate whole_file_crc32c_verified reported false".into(),
            ));
        }
        Ok(())
    }
}

fn default_artifact_receipt_schema_v3() -> String {
    COLAB_ARTIFACT_RECEIPT_SCHEMA_V3.to_owned()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColabWaveV3ArtifactReceipt {
    #[serde(default = "default_artifact_receipt_schema_v3")]
    pub schema: String,
    #[serde(default)]
    pub job_id: String,
    pub role: String,
    pub filename: String,
    pub bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blake3: Option<String>,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene_index: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot_index: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_at_epoch_s: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_path: Option<PathBuf>,
}

impl ColabWaveV3ArtifactReceipt {
    pub fn validate(&self, expected_job_id: &str, max_bytes: usize) -> Result<(), ColabV3ClientError> {
        if !self.job_id.is_empty() && self.job_id != expected_job_id {
            return Err(ColabV3ClientError::ProtocolMismatch(format!(
                "artifact receipt job_id `{}` does not match `{expected_job_id}`",
                self.job_id
            )));
        }
        validate_safe_component(&self.filename, "artifact filename")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;
        if self.bytes > max_bytes as u64 {
            return Err(ColabV3ClientError::ArtifactSizeExceeded {
                filename: self.filename.clone(),
                actual: self.bytes,
                max: max_bytes as u64,
            });
        }
        validate_blake3_hex_64(&self.sha256, "artifact.sha256")?;
        if let Some(ref b3) = self.blake3 {
            validate_blake3_hex_64(b3, "artifact.blake3")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColabWaveV3JobState {
    Queued,
    Running,
    Preempted,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColabWaveV3JobStatus {
    pub schema: String,
    pub job_id: String,
    pub routine: ColabV3Routine,
    pub hardware_profile: ColabHardwareProfileV3,
    pub status: ColabWaveV3JobState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_stage: Option<ColabWaveStageV3>,
    #[serde(default)]
    pub stage_checkpoints: Vec<ColabWaveV3StageProgress>,
    #[serde(default)]
    pub shot_checkpoints: Vec<ShotCheckpointV3>,
    #[serde(default)]
    pub artifacts: Vec<ColabWaveV3ArtifactReceipt>,
    #[serde(default)]
    pub resumed_shots: u32,
    #[serde(default)]
    pub synthesized_shots: u32,
    #[serde(default)]
    pub total_shots: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mechanical_gate: Option<ColabWaveV3MechanicalGate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default)]
    pub updated_at_epoch_s: u64,
}

impl ColabWaveV3JobStatus {
    pub fn validate(&self, expected_job_id: &str, max_artifact_bytes: usize) -> Result<(), ColabV3ClientError> {
        if self.schema != COLAB_JOB_STATUS_SCHEMA_V3 && self.schema != COLAB_WAVE_SCHEMA_V3 {
            return Err(ColabV3ClientError::ProtocolMismatch(format!(
                "unexpected status schema `{}` (expected `{COLAB_JOB_STATUS_SCHEMA_V3}` or `{COLAB_WAVE_SCHEMA_V3}`)",
                self.schema
            )));
        }
        validate_safe_component(&self.job_id, "job_id")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;
        if self.job_id != expected_job_id {
            return Err(ColabV3ClientError::ProtocolMismatch(format!(
                "returned job_id `{}` does not match expected `{expected_job_id}`",
                self.job_id
            )));
        }
        for cp in &self.shot_checkpoints {
            cp.validate(expected_job_id)?;
        }
        for art in &self.artifacts {
            art.validate(expected_job_id, max_artifact_bytes)?;
        }
        Ok(())
    }

    pub fn verify_completed_with_gate(&self) -> Result<(), ColabV3ClientError> {
        if self.status != ColabWaveV3JobState::Completed {
            return Err(ColabV3ClientError::ProtocolMismatch(format!(
                "job `{}` is {:?}, not completed",
                self.job_id, self.status
            )));
        }
        let gate = self.mechanical_gate.as_ref().ok_or_else(|| {
            ColabV3ClientError::ConsentOrSafetyRejected(format!(
                "completed job `{}` missing mandatory `mechanical_gate` report",
                self.job_id
            ))
        })?;
        gate.verify_pass()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResumeWaveV3Request {
    pub schema: String,
    pub job_id: String,
    pub checkpoints: Vec<ShotCheckpointV3>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedDownloadedArtifact {
    pub receipt: ColabWaveV3ArtifactReceipt,
    pub bytes: Vec<u8>,
    pub computed_blake3: String,
    pub computed_sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DriveQueueJobState {
    Pending,
    Running,
    Preempted,
    Completed,
    NotFound,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DriveQueuePollResult {
    pub job_id: String,
    pub queue_state: DriveQueueJobState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<ColabWaveV3JobStatus>,
    #[serde(default)]
    pub checkpoints: Vec<ShotCheckpointV3>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_dir: Option<PathBuf>,
}

/// Real `synth.colab-wave/v3` HTTP (`:8099` Bearer) + Google Drive Queue client.
#[derive(Clone)]
pub struct ColabWaveV3Client {
    endpoint_url: Option<String>,
    bearer_token: Option<String>,
    drive_queue_dir: Option<PathBuf>,
    timeout: Duration,
    download_timeout: Duration,
    max_artifact_bytes: usize,
    agent: ureq::Agent,
    download_agent: ureq::Agent,
}

impl fmt::Debug for ColabWaveV3Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ColabWaveV3Client")
            .field("endpoint_url", &self.endpoint_url)
            .field(
                "bearer_token",
                &self.bearer_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("drive_queue_dir", &self.drive_queue_dir)
            .field("timeout", &self.timeout)
            .field("download_timeout", &self.download_timeout)
            .field("max_artifact_bytes", &self.max_artifact_bytes)
            .finish()
    }
}

impl ColabWaveV3Client {
    /// Construct an authenticated HTTP(S) client (`https://...` remote, or `http://127.0.0.1[:8099]` loopback).
    /// Fails closed if `bearer_token` is empty, contains control characters, or `endpoint_url` is invalid.
    pub fn new(
        endpoint_url: impl Into<String>,
        bearer_token: impl Into<String>,
    ) -> Result<Self, ColabV3ClientError> {
        let raw_url = endpoint_url.into();
        let validated_url =
            validate_worker_endpoint_url(&raw_url).map_err(ColabV3ClientError::InvalidEndpointUrl)?;
        let raw_token = bearer_token.into();
        let validated_token = validate_bearer_token(&raw_token)?;
        let timeout = Duration::from_secs(COLAB_V3_DEFAULT_TIMEOUT_SECS);
        let download_timeout = Duration::from_secs(COLAB_V3_DOWNLOAD_TIMEOUT_SECS);
        Ok(Self {
            endpoint_url: Some(validated_url),
            bearer_token: Some(validated_token),
            drive_queue_dir: None,
            timeout,
            download_timeout,
            max_artifact_bytes: COLAB_V3_MAX_ARTIFACT_BYTES,
            agent: crate::pq_tls::agent(timeout, 0, USER_AGENT_V3),
            download_agent: crate::pq_tls::agent(download_timeout, 0, USER_AGENT_V3),
        })
    }

    /// Construct an authenticated HTTP(S) client using `.synth/secrets.json` (`colab-ultra`) or `SYNTH_COLAB_TOKEN`.
    pub fn from_store(endpoint_url: impl Into<String>) -> Result<Self, ColabV3ClientError> {
        let token = resolve_colab_api_token().ok_or(ColabV3ClientError::MissingBearerToken)?;
        Self::new(endpoint_url, token)
    }

    /// Construct a Drive-queue-only client (HTTP requests will fail closed without endpoint & Bearer token).
    pub fn drive_queue_only(drive_queue_dir: impl AsRef<Path>) -> Result<Self, ColabV3ClientError> {
        let validated_dir = validate_drive_queue_path(drive_queue_dir.as_ref())?;
        let timeout = Duration::from_secs(COLAB_V3_DEFAULT_TIMEOUT_SECS);
        let download_timeout = Duration::from_secs(COLAB_V3_DOWNLOAD_TIMEOUT_SECS);
        Ok(Self {
            endpoint_url: None,
            bearer_token: None,
            drive_queue_dir: Some(validated_dir),
            timeout,
            download_timeout,
            max_artifact_bytes: COLAB_V3_MAX_ARTIFACT_BYTES,
            agent: crate::pq_tls::agent(timeout, 0, USER_AGENT_V3),
            download_agent: crate::pq_tls::agent(download_timeout, 0, USER_AGENT_V3),
        })
    }

    pub fn with_drive_queue_dir(
        mut self,
        drive_queue_dir: impl AsRef<Path>,
    ) -> Result<Self, ColabV3ClientError> {
        self.drive_queue_dir = Some(validate_drive_queue_path(drive_queue_dir.as_ref())?);
        Ok(self)
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        let bounded = timeout.max(Duration::from_secs(1));
        self.timeout = bounded;
        self.agent = crate::pq_tls::agent(bounded, 0, USER_AGENT_V3);
        self
    }

    pub fn with_download_timeout(mut self, timeout: Duration) -> Self {
        let bounded = timeout.max(Duration::from_secs(1));
        self.download_timeout = bounded;
        self.download_agent = crate::pq_tls::agent(bounded, 0, USER_AGENT_V3);
        self
    }

    pub fn with_max_artifact_bytes(mut self, max_bytes: usize) -> Self {
        self.max_artifact_bytes = max_bytes.max(1024);
        self
    }

    pub fn endpoint_url(&self) -> Option<&str> {
        self.endpoint_url.as_deref()
    }

    pub fn drive_queue_dir(&self) -> Option<&Path> {
        self.drive_queue_dir.as_deref()
    }

    fn require_http_auth(&self) -> Result<(&str, String), ColabV3ClientError> {
        let base_url = self
            .endpoint_url
            .as_deref()
            .ok_or(ColabV3ClientError::MissingEndpointUrl)?;
        let token = self
            .bearer_token
            .as_deref()
            .ok_or(ColabV3ClientError::MissingBearerToken)?;
        let clean = validate_bearer_token(token)?;
        Ok((base_url, format!("Bearer {clean}")))
    }

    /// Submit a `synth.colab-wave/v3` manifest over HTTP (`POST /v3/jobs`) with `Authorization: Bearer`.
    pub fn submit_manifest(
        &self,
        manifest: &ColabWaveV3Manifest,
    ) -> Result<ColabWaveV3JobStatus, ColabV3ClientError> {
        manifest.validate_preflight()?;
        let (base_url, auth_header) = self.require_http_auth()?;
        let path = "/v3/jobs";
        let full_url = format!("{base_url}{path}");
        let body = serde_json::to_string(manifest)
            .map_err(|e| ColabV3ClientError::Json(format!("serialize manifest: {e}")))?;

        let resp = map_ureq_result(
            self.agent
                .post(&full_url)
                .set("Authorization", &auth_header)
                .set("Content-Type", "application/json")
                .set("Accept", "application/json")
                .send_string(&body),
            "POST",
            path,
        )?;
        let raw = read_bounded_response(resp, MAX_HTTP_STATUS_JSON_BYTES, path)?;
        let status: ColabWaveV3JobStatus = serde_json::from_slice(&raw)
            .map_err(|e| ColabV3ClientError::Json(format!("parse POST /v3/jobs status: {e}")))?;
        status.validate(&manifest.job_id, self.max_artifact_bytes)?;
        Ok(status)
    }

    /// Poll a `synth.colab-wave/v3` job (`GET /v3/jobs/{id}`) with `Authorization: Bearer`.
    pub fn poll_job_status(
        &self,
        job_id: &str,
    ) -> Result<ColabWaveV3JobStatus, ColabV3ClientError> {
        let safe_job_id = validate_safe_component(job_id, "job_id")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;
        let (base_url, auth_header) = self.require_http_auth()?;
        let path = format!("/v3/jobs/{safe_job_id}");
        let full_url = format!("{base_url}{path}");

        let resp = map_ureq_result(
            self.agent
                .get(&full_url)
                .set("Authorization", &auth_header)
                .set("Accept", "application/json")
                .call(),
            "GET",
            &path,
        )?;
        let raw = read_bounded_response(resp, MAX_HTTP_STATUS_JSON_BYTES, &path)?;
        let status: ColabWaveV3JobStatus = serde_json::from_slice(&raw)
            .map_err(|e| ColabV3ClientError::Json(format!("parse GET {path} status: {e}")))?;
        status.validate(&safe_job_id, self.max_artifact_bytes)?;
        Ok(status)
    }

    /// Resume a preempted `synth.colab-wave/v3` job from per-shot checkpoints (`POST /v3/jobs/{id}/resume`).
    pub fn resume_from_checkpoints(
        &self,
        job_id: &str,
        checkpoints: &[ShotCheckpointV3],
        extra_params: Option<Value>,
    ) -> Result<ColabWaveV3JobStatus, ColabV3ClientError> {
        let safe_job_id = validate_safe_component(job_id, "job_id")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;
        if let Some(ref p) = extra_params {
            if contains_sanctuary_taint_value(p) {
                return Err(ColabV3ClientError::SanctuaryTainted(format!(
                    "resume `{safe_job_id}` rejected: Sanctuary `TaintedLocalOnly` flag detected in params"
                )));
            }
        }
        for cp in checkpoints {
            cp.validate(&safe_job_id)?;
        }

        let (base_url, auth_header) = self.require_http_auth()?;
        let path = format!("/v3/jobs/{safe_job_id}/resume");
        let full_url = format!("{base_url}{path}");
        let payload = ResumeWaveV3Request {
            schema: COLAB_WAVE_SCHEMA_V3.to_owned(),
            job_id: safe_job_id.clone(),
            checkpoints: checkpoints.to_vec(),
            params: extra_params,
        };
        let body = serde_json::to_string(&payload)
            .map_err(|e| ColabV3ClientError::Json(format!("serialize resume request: {e}")))?;

        let resp = map_ureq_result(
            self.agent
                .post(&full_url)
                .set("Authorization", &auth_header)
                .set("Content-Type", "application/json")
                .set("Accept", "application/json")
                .send_string(&body),
            "POST",
            &path,
        )?;
        let raw = read_bounded_response(resp, MAX_HTTP_STATUS_JSON_BYTES, &path)?;
        let status: ColabWaveV3JobStatus = serde_json::from_slice(&raw)
            .map_err(|e| ColabV3ClientError::Json(format!("parse POST {path} status: {e}")))?;
        status.validate(&safe_job_id, self.max_artifact_bytes)?;
        Ok(status)
    }

    /// Download a remote artifact (`GET /v3/jobs/{id}/artifacts/{name}`) and verify BLAKE3 (+ optional SHA-256)
    /// fail-closed before atomically committing to `dest_dir`.
    pub fn download_verified_artifact(
        &self,
        job_id: &str,
        receipt: &ColabWaveV3ArtifactReceipt,
        dest_dir: Option<&Path>,
    ) -> Result<VerifiedDownloadedArtifact, ColabV3ClientError> {
        let safe_job_id = validate_safe_component(job_id, "job_id")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;
        receipt.validate(&safe_job_id, self.max_artifact_bytes)?;
        let safe_filename = validate_safe_component(&receipt.filename, "artifact filename")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;

        let (base_url, auth_header) = self.require_http_auth()?;
        let path = format!("/v3/jobs/{safe_job_id}/artifacts/{safe_filename}");
        let full_url = format!("{base_url}{path}");

        let resp = map_ureq_result(
            self.download_agent
                .get(&full_url)
                .set("Authorization", &auth_header)
                .set("Accept", "application/octet-stream")
                .call(),
            "GET",
            &path,
        )?;
        let bytes = read_bounded_response(resp, self.max_artifact_bytes, &safe_filename)?;

        verify_and_optionally_persist_artifact(receipt, &safe_job_id, bytes, dest_dir)
    }

    /// Verify the completion mechanical gate and download + BLAKE3-verify every artifact in `status`.
    pub fn download_all_verified_artifacts(
        &self,
        status: &ColabWaveV3JobStatus,
        dest_dir: &Path,
    ) -> Result<Vec<VerifiedDownloadedArtifact>, ColabV3ClientError> {
        status.validate(&status.job_id, self.max_artifact_bytes)?;
        status.verify_completed_with_gate()?;
        let mut out = Vec::with_capacity(status.artifacts.len());
        for art in &status.artifacts {
            out.push(self.download_verified_artifact(&status.job_id, art, Some(dest_dir))?);
        }
        Ok(out)
    }

    pub fn submit_to_drive_queue(
        &self,
        queue_dir: &Path,
        manifest: &ColabWaveV3Manifest,
    ) -> Result<PathBuf, ColabV3ClientError> {
        submit_to_drive_queue(queue_dir, manifest)
    }

    pub fn poll_drive_queue_receipt(
        &self,
        queue_dir: &Path,
        job_id: &str,
    ) -> Result<DriveQueuePollResult, ColabV3ClientError> {
        poll_drive_queue_receipt(queue_dir, job_id)
    }

    pub fn collect_drive_queue_artifacts(
        &self,
        queue_dir: &Path,
        status: &ColabWaveV3JobStatus,
        dest_dir: &Path,
    ) -> Result<Vec<VerifiedDownloadedArtifact>, ColabV3ClientError> {
        collect_drive_queue_artifacts(queue_dir, status, dest_dir)
    }
}

/// Atomically stage a `synth.colab-wave/v3` manifest into the local Google Drive sync queue
/// (`{queue_root}/pending/{job_id}/job.json`) after enforcing all fail-closed pre-flight gates.
pub fn submit_to_drive_queue(
    queue_dir: &Path,
    manifest: &ColabWaveV3Manifest,
) -> Result<PathBuf, ColabV3ClientError> {
    submit_to_drive_queue_with_files(queue_dir, manifest, &[])
}

/// Atomically stage a `synth.colab-wave/v3` manifest and auxiliary input files into the Drive queue.
pub fn submit_to_drive_queue_with_files(
    queue_dir: &Path,
    manifest: &ColabWaveV3Manifest,
    input_files: &[(&str, &[u8])],
) -> Result<PathBuf, ColabV3ClientError> {
    manifest.validate_preflight()?;
    let queue_base = resolve_drive_queue_base(queue_dir)?;
    let pending_root = queue_base.join("pending");
    let running_root = queue_base.join("running");
    let completed_root = queue_base.join("completed");
    let checkpoints_root = queue_base.join("checkpoints");
    for dir in [&pending_root, &running_root, &completed_root, &checkpoints_root] {
        fs::create_dir_all(dir)
            .map_err(|e| ColabV3ClientError::Io(format!("create `{}`: {e}", dir.display())))?;
    }

    let safe_job_id = validate_safe_component(&manifest.job_id, "job_id")
        .map_err(ColabV3ClientError::InvalidSafeComponent)?;
    let job_pending_dir = pending_root.join(&safe_job_id);
    fs::create_dir_all(&job_pending_dir).map_err(|e| {
        ColabV3ClientError::Io(format!("create `{}`: {e}", job_pending_dir.display()))
    })?;

    for (fname, bytes) in input_files {
        let safe_fname = validate_safe_component(fname, "input filename")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;
        atomic_write_bytes(&job_pending_dir.join(safe_fname), bytes)?;
    }

    let job_bytes = serde_json::to_vec_pretty(manifest)
        .map_err(|e| ColabV3ClientError::Json(format!("serialize manifest: {e}")))?;
    let job_json_path = job_pending_dir.join("job.json");
    atomic_write_bytes(&job_json_path, &job_bytes)?;
    Ok(job_json_path)
}

/// Poll the local Google Drive sync queue for a `synth.colab-wave/v3` job receipt and shot checkpoints.
pub fn poll_drive_queue_receipt(
    queue_dir: &Path,
    job_id: &str,
) -> Result<DriveQueuePollResult, ColabV3ClientError> {
    let safe_job_id = validate_safe_component(job_id, "job_id")
        .map_err(ColabV3ClientError::InvalidSafeComponent)?;
    let queue_base = resolve_drive_queue_base(queue_dir)?;
    let checkpoints = load_drive_shot_checkpoints(&queue_base, &safe_job_id)?;

    let completed_dir = queue_base.join("completed").join(&safe_job_id);
    let receipt_path = completed_dir.join("receipt.json");
    if receipt_path.is_file() {
        let bytes = fs::read(&receipt_path).map_err(|e| {
            ColabV3ClientError::Io(format!("read `{}`: {e}", receipt_path.display()))
        })?;
        let status: ColabWaveV3JobStatus = serde_json::from_slice(&bytes).map_err(|e| {
            ColabV3ClientError::Json(format!("parse `{}`: {e}", receipt_path.display()))
        })?;
        status.validate(&safe_job_id, COLAB_V3_MAX_ARTIFACT_BYTES)?;
        return Ok(DriveQueuePollResult {
            job_id: safe_job_id,
            queue_state: DriveQueueJobState::Completed,
            status: Some(status),
            checkpoints,
            artifact_dir: Some(completed_dir),
        });
    }

    let running_dir = queue_base.join("running").join(&safe_job_id);
    if running_dir.is_dir() {
        let partial_status = running_dir
            .join("status.json")
            .is_file()
            .then(|| fs::read(running_dir.join("status.json")))
            .transpose()
            .map_err(|e| ColabV3ClientError::Io(format!("read running status.json: {e}")))?
            .map(|b| serde_json::from_slice::<ColabWaveV3JobStatus>(&b))
            .transpose()
            .map_err(|e| ColabV3ClientError::Json(format!("parse running status.json: {e}")))?;
        if let Some(ref st) = partial_status {
            st.validate(&safe_job_id, COLAB_V3_MAX_ARTIFACT_BYTES)?;
        }
        return Ok(DriveQueuePollResult {
            job_id: safe_job_id,
            queue_state: DriveQueueJobState::Running,
            status: partial_status,
            checkpoints,
            artifact_dir: Some(running_dir),
        });
    }

    let pending_job = queue_base.join("pending").join(&safe_job_id).join("job.json");
    if pending_job.is_file() {
        return Ok(DriveQueuePollResult {
            job_id: safe_job_id,
            queue_state: DriveQueueJobState::Pending,
            status: None,
            checkpoints,
            artifact_dir: None,
        });
    }

    if !checkpoints.is_empty() {
        return Ok(DriveQueuePollResult {
            job_id: safe_job_id,
            queue_state: DriveQueueJobState::Preempted,
            status: None,
            checkpoints,
            artifact_dir: None,
        });
    }

    Ok(DriveQueuePollResult {
        job_id: safe_job_id,
        queue_state: DriveQueueJobState::NotFound,
        status: None,
        checkpoints: Vec::new(),
        artifact_dir: None,
    })
}

/// Verify completion gate and BLAKE3 digests for all Drive-queue completed artifacts before copying to `dest_dir`.
pub fn collect_drive_queue_artifacts(
    queue_dir: &Path,
    status: &ColabWaveV3JobStatus,
    dest_dir: &Path,
) -> Result<Vec<VerifiedDownloadedArtifact>, ColabV3ClientError> {
    status.validate(&status.job_id, COLAB_V3_MAX_ARTIFACT_BYTES)?;
    status.verify_completed_with_gate()?;
    let queue_base = resolve_drive_queue_base(queue_dir)?;
    let completed_dir = queue_base.join("completed").join(&status.job_id);
    if !completed_dir.is_dir() {
        return Err(ColabV3ClientError::Io(format!(
            "completed Drive queue directory `{}` does not exist",
            completed_dir.display()
        )));
    }

    let mut verified = Vec::with_capacity(status.artifacts.len());
    for receipt in &status.artifacts {
        receipt.validate(&status.job_id, COLAB_V3_MAX_ARTIFACT_BYTES)?;
        let safe_fname = validate_safe_component(&receipt.filename, "artifact filename")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;
        let src_path = completed_dir.join(&safe_fname);
        let meta = fs::metadata(&src_path).map_err(|e| {
            ColabV3ClientError::Io(format!("stat `{}`: {e}", src_path.display()))
        })?;
        if meta.len() > COLAB_V3_MAX_ARTIFACT_BYTES as u64 {
            return Err(ColabV3ClientError::ArtifactSizeExceeded {
                filename: safe_fname,
                actual: meta.len(),
                max: COLAB_V3_MAX_ARTIFACT_BYTES as u64,
            });
        }
        let bytes = fs::read(&src_path).map_err(|e| {
            ColabV3ClientError::Io(format!("read `{}`: {e}", src_path.display()))
        })?;
        verified.push(verify_and_optionally_persist_artifact(
            receipt,
            &status.job_id,
            bytes,
            Some(dest_dir),
        )?);
    }
    Ok(verified)
}

fn verify_and_optionally_persist_artifact(
    receipt: &ColabWaveV3ArtifactReceipt,
    safe_job_id: &str,
    bytes: Vec<u8>,
    dest_dir: Option<&Path>,
) -> Result<VerifiedDownloadedArtifact, ColabV3ClientError> {
    let safe_filename = validate_safe_component(&receipt.filename, "artifact filename")
        .map_err(ColabV3ClientError::InvalidSafeComponent)?;
    let actual_blake3 = compute_blake3_hex(&bytes);
    if let Some(ref expected_b3) = receipt.blake3 {
        if !actual_blake3.eq_ignore_ascii_case(expected_b3) {
            return Err(ColabV3ClientError::Blake3DigestMismatch {
                filename: safe_filename,
                expected: expected_b3.to_ascii_lowercase(),
                actual: actual_blake3,
            });
        }
    }
    let actual_sha256 = compute_sha256_hex(&bytes);
    if !actual_sha256.eq_ignore_ascii_case(&receipt.sha256) {
        return Err(ColabV3ClientError::Sha256DigestMismatch {
            filename: safe_filename,
            expected: receipt.sha256.to_ascii_lowercase(),
            actual: actual_sha256,
        });
    }
    if bytes.len() as u64 != receipt.bytes {
        return Err(ColabV3ClientError::ProtocolMismatch(format!(
            "artifact `{safe_filename}` byte length {} does not match receipt {}",
            bytes.len(),
            receipt.bytes
        )));
    }

    let mut verified_receipt = receipt.clone();
    verified_receipt.job_id = safe_job_id.to_owned();
    verified_receipt.blake3 = Some(actual_blake3.clone());
    verified_receipt.sha256 = actual_sha256.clone();
    verified_receipt.verified_at_epoch_s = Some(now_epoch_secs());

    if let Some(dir) = dest_dir {
        fs::create_dir_all(dir)
            .map_err(|e| ColabV3ClientError::Io(format!("create `{}`: {e}", dir.display())))?;
        let dest_path = dir.join(&safe_filename);
        atomic_write_bytes(&dest_path, &bytes)?;
        verified_receipt.local_path = Some(dest_path);
    }

    Ok(VerifiedDownloadedArtifact {
        receipt: verified_receipt,
        bytes,
        computed_blake3: actual_blake3,
        computed_sha256: actual_sha256,
    })
}

fn load_drive_shot_checkpoints(
    queue_base: &Path,
    safe_job_id: &str,
) -> Result<Vec<ShotCheckpointV3>, ColabV3ClientError> {
    let cp_dir = queue_base.join("checkpoints").join(safe_job_id);
    if !cp_dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut paths: Vec<PathBuf> = fs::read_dir(&cp_dir)
        .map_err(|e| ColabV3ClientError::Io(format!("read_dir `{}`: {e}", cp_dir.display())))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|p| {
            p.is_file()
                && p.file_name()
                    .and_then(OsStr::to_str)
                    .is_some_and(|name| name.starts_with("shot_") && name.ends_with(".checkpoint.json"))
        })
        .collect();
    paths.sort();

    let mut checkpoints = Vec::with_capacity(paths.len());
    for path in paths {
        let bytes = fs::read(&path)
            .map_err(|e| ColabV3ClientError::Io(format!("read `{}`: {e}", path.display())))?;
        let cp: ShotCheckpointV3 = serde_json::from_slice(&bytes)
            .map_err(|e| ColabV3ClientError::Json(format!("parse `{}`: {e}", path.display())))?;
        cp.validate(safe_job_id)?;
        checkpoints.push(cp);
    }
    Ok(checkpoints)
}

fn validate_bearer_token(raw: &str) -> Result<String, ColabV3ClientError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ColabV3ClientError::MissingBearerToken);
    }
    if trimmed.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace()) {
        return Err(ColabV3ClientError::InvalidEndpointUrl(
            "Bearer token must not contain whitespace or control characters".into(),
        ));
    }
    Ok(trimmed.to_owned())
}

fn validate_drive_queue_path(path: &Path) -> Result<PathBuf, ColabV3ClientError> {
    let s = path.to_string_lossy();
    if s.trim().is_empty() || s.contains("..") {
        return Err(ColabV3ClientError::InvalidSafeComponent(
            "drive_queue_dir must be non-empty and must not contain '..'".into(),
        ));
    }
    Ok(path.to_path_buf())
}

fn resolve_drive_queue_base(queue_dir: &Path) -> Result<PathBuf, ColabV3ClientError> {
    let validated = validate_drive_queue_path(queue_dir)?;
    let is_direct_queue_dir = validated.file_name() == Some(OsStr::new("queue"))
        || validated.join("pending").is_dir()
        || validated.join("completed").is_dir()
        || validated.join("running").is_dir();
    if is_direct_queue_dir {
        Ok(validated)
    } else {
        Ok(validated.join("queue"))
    }
}

fn atomic_write_bytes(target: &Path, bytes: &[u8]) -> Result<(), ColabV3ClientError> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| ColabV3ClientError::Io(format!("create `{}`: {e}", parent.display())))?;
    }
    let mut tmp_name = target
        .file_name()
        .unwrap_or_else(|| OsStr::new("artifact"))
        .to_os_string();
    tmp_name.push(format!(".{}.tmp", std::process::id()));
    let tmp_path = target.with_file_name(tmp_name);
    fs::write(&tmp_path, bytes)
        .map_err(|e| ColabV3ClientError::Io(format!("write `{}`: {e}", tmp_path.display())))?;
    if let Err(err) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(ColabV3ClientError::Io(format!(
            "rename `{}` -> `{}`: {err}",
            tmp_path.display(),
            target.display()
        )));
    }
    Ok(())
}

fn map_ureq_result(
    res: Result<ureq::Response, ureq::Error>,
    method: &str,
    path: &str,
) -> Result<ureq::Response, ColabV3ClientError> {
    match res {
        Ok(resp) => {
            let status = resp.status();
            if (200..300).contains(&status) {
                Ok(resp)
            } else {
                let detail = read_bounded_error_body(resp);
                Err(ColabV3ClientError::HttpStatus {
                    status,
                    method: method.to_owned(),
                    path: path.to_owned(),
                    detail,
                })
            }
        }
        Err(ureq::Error::Status(status, resp)) => {
            let detail = read_bounded_error_body(resp);
            Err(ColabV3ClientError::HttpStatus {
                status,
                method: method.to_owned(),
                path: path.to_owned(),
                detail,
            })
        }
        Err(ureq::Error::Transport(transport)) => Err(ColabV3ClientError::Transport(format!(
            "{method} {path} transport failure ({})",
            transport.kind()
        ))),
    }
}

fn read_bounded_error_body(resp: ureq::Response) -> String {
    let mut reader = resp.into_reader();
    let mut buf = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                let take = n.min(MAX_HTTP_ERROR_BODY_BYTES.saturating_sub(buf.len()));
                buf.extend_from_slice(&chunk[..take]);
                if buf.len() >= MAX_HTTP_ERROR_BODY_BYTES {
                    break;
                }
            }
        }
    }
    String::from_utf8_lossy(&buf).trim().to_owned()
}

fn read_bounded_response(
    resp: ureq::Response,
    max_bytes: usize,
    label: &str,
) -> Result<Vec<u8>, ColabV3ClientError> {
    if let Some(cl_hdr) = resp.header("Content-Length") {
        if let Ok(len) = cl_hdr.trim().parse::<u64>() {
            if len > max_bytes as u64 {
                return Err(ColabV3ClientError::ArtifactSizeExceeded {
                    filename: label.to_owned(),
                    actual: len,
                    max: max_bytes as u64,
                });
            }
        }
    }
    let mut reader = resp.into_reader();
    let mut out = Vec::new();
    let mut chunk = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut chunk).map_err(|e| {
            ColabV3ClientError::Transport(format!("HTTP read failed for `{label}`: {e}"))
        })?;
        if n == 0 {
            break;
        }
        let next_len = out.len().saturating_add(n);
        if next_len > max_bytes {
            return Err(ColabV3ClientError::ArtifactSizeExceeded {
                filename: label.to_owned(),
                actual: next_len as u64,
                max: max_bytes as u64,
            });
        }
        out.extend_from_slice(&chunk[..n]);
    }
    Ok(out)
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use etalon_render::studio_story::studio_previs::{
        decode_openexr2_header_channels, encode_openexr2_aov6_guides, PrevisPixelGuide64,
    };
    use qualia_core_db::crypto::network::qecp::QecpSecretKey87;
    use qualia_core_db::story_bible::VoiceConsentGrant;
    use serde_json::json;
    use std::collections::BTreeMap;
    use std::io::{ErrorKind, Write as _};
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread::{self, JoinHandle};

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(1);

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(prefix: &str) -> Self {
            let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "synth-{prefix}-{}-{}-{seq}",
                std::process::id(),
                now_epoch_secs()
            ));
            fs::create_dir_all(&dir).expect("create temp test dir");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Render a real ray-traced analytical sphere into a 64x64 binary OpenEXR 2.0 6-AOV guide frame.
    fn render_analytical_sphere_exr(scene_index: u32, shot_index: u32) -> Vec<u8> {
        let width = 64u32;
        let height = 64u32;
        let mut pixels = Vec::with_capacity((width * height) as usize);
        let light_dir = [0.577_350_26_f32, 0.577_350_26, 0.577_350_26];
        let sphere_radius = 0.62_f32;
        let shift_x = (shot_index as f32 - 1.5) * 0.08;

        for y in 0..height {
            for x in 0..width {
                let u = ((x as f32) + 0.5) / (width as f32) * 2.0 - 1.0 - shift_x;
                let v = 1.0 - ((y as f32) + 0.5) / (height as f32) * 2.0;
                let r2 = u * u + v * v;
                let (beauty, depth, normal, motion, asset_id) = if r2 <= sphere_radius * sphere_radius {
                    let nz = (sphere_radius * sphere_radius - r2).sqrt() / sphere_radius;
                    let nx = u / sphere_radius;
                    let ny = v / sphere_radius;
                    let ndotl = (nx * light_dir[0] + ny * light_dir[1] + nz * light_dir[2]).max(0.05);
                    let albedo = match shot_index {
                        1 => [0.82 * ndotl, 0.48 * ndotl, 0.24 * ndotl, 1.0],
                        _ => [0.22 * ndotl, 0.64 * ndotl, 0.78 * ndotl, 1.0],
                    };
                    let t_hit = 3.0 - sphere_radius * nz;
                    (albedo, t_hit, [nx, ny, nz], [0.012 * nx, -0.008 * ny], 100 + shot_index)
                } else {
                    let sky_y = 0.5 * (v + 1.0);
                    (
                        [0.06 + 0.08 * sky_y, 0.09 + 0.11 * sky_y, 0.14 + 0.16 * sky_y, 1.0],
                        40.0,
                        [0.0, 0.0, 1.0],
                        [0.0, 0.0],
                        scene_index,
                    )
                };
                pixels.push(PrevisPixelGuide64::from_raw_aov(
                    beauty,
                    depth,
                    normal,
                    motion,
                    shot_index,
                    0.98,
                    asset_id,
                    200 + scene_index,
                    false,
                ));
            }
        }
        encode_openexr2_aov6_guides(width, height, &pixels).expect("encode analytical OpenEXR")
    }

    fn encode_hex_lower(bytes: &[u8]) -> String {
        use std::fmt::Write as _;
        let mut out = String::with_capacity(bytes.len() * 2);
        for b in bytes {
            let _ = write!(&mut out, "{b:02x}");
        }
        out
    }

    fn sign_living_actor_consent_hex(
        character_id: &str,
        project_did: &str,
        revoked: bool,
        expires_at_unix: u64,
        scope_flags: u32,
    ) -> (String, String) {
        let (sk, _) =
            QecpSecretKey87::derive_from_master_seed(&[0x5Au8; 32], character_id.as_bytes());
        let now_unix = now_epoch_secs();
        let grant = VoiceConsentGrant {
            principal_did_hash: q_hash(character_id),
            character_did_hash: q_hash(character_id),
            project_did_hash: q_hash(project_did),
            issued_at_unix: now_unix.saturating_sub(60),
            expires_at_unix,
            scope_flags,
            depicts_living_natural_person: true,
            typed_as_owl_thing_or_artifact: false,
            revoked,
            _pad: 0,
        };
        let signed = SignedVoiceConsentVaultEntry::sign_deterministic(&sk, grant)
            .expect("sign QECP-87 living-person consent");
        let mut wire = [0u8; SIGNED_VOICE_CONSENT_WIRE_LEN];
        signed.encode_into(&mut wire);
        (encode_hex_lower(&wire), compute_blake3_hex(&wire))
    }

    fn build_real_two_shot_manifest(
        job_id: &str,
        routine: ColabV3Routine,
        profile: ColabHardwareProfileV3,
    ) -> ColabWaveV3Manifest {
        let exr1 = render_analytical_sphere_exr(1, 1);
        let exr2 = render_analytical_sphere_exr(1, 2);
        let guide1_b3 = compute_blake3_hex(&exr1);
        let guide2_b3 = compute_blake3_hex(&exr2);
        let project_did = "did:q42:story:cotter-creek-vol2";
        let (consent_wire_hex, consent_b3) = sign_living_actor_consent_hex(
            "Actor_001",
            project_did,
            false,
            now_epoch_secs().saturating_add(365 * 86_400),
            CONSENT_SCOPE_VOICE_SYNTHESIS
                | CONSENT_SCOPE_LIKENESS_RENDER
                | CONSENT_SCOPE_EXTERNAL_BURST,
        );

        let mut manifest = ColabWaveV3Manifest::new(
            job_id,
            project_did,
            routine,
            profile,
            "wan2_2_i2v_14b",
            "did:q42:person:timothy-charles-holborn",
            "CC-BY-NC-ND-4.0",
            "Copyright (c) 2026 Timothy Charles Holborn",
            vec![
                ShotSpecV3 {
                    scene_index: 1,
                    shot_index: 1,
                    shot_id: "shot_01_001".into(),
                    duration_flicks: COLAB_V3_FLICKS_PER_SECOND * 2,
                    guide_blake3: guide1_b3,
                    sanctuary_tainted_local_only: false,
                    cryptomatte_actor_ids: vec!["Actor_001".into()],
                    conditioning_channels: vec![
                        "Depth".into(),
                        "Normal".into(),
                        "OpticalFlow".into(),
                        "Pose".into(),
                        "Cryptomatte".into(),
                        "BeautyProxy".into(),
                    ],
                    prompt_ast_blake3: None,
                },
                ShotSpecV3 {
                    scene_index: 1,
                    shot_index: 2,
                    shot_id: "shot_01_002".into(),
                    duration_flicks: COLAB_V3_FLICKS_PER_SECOND * 3,
                    guide_blake3: guide2_b3,
                    sanctuary_tainted_local_only: false,
                    cryptomatte_actor_ids: vec!["Actor_001".into()],
                    conditioning_channels: vec![
                        "Depth".into(),
                        "Normal".into(),
                        "OpticalFlow".into(),
                        "Pose".into(),
                        "Cryptomatte".into(),
                        "BeautyProxy".into(),
                    ],
                    prompt_ast_blake3: None,
                },
            ],
        );
        manifest.characters.push(CharacterConsentGrantV3 {
            character_id: "Actor_001".into(),
            depicts_living_natural_person: true,
            qecp_ed25519_verified: true,
            qecp_ml_dsa_87_verified: true,
            revoked: false,
            qecp_bundle_blake3: Some(consent_b3),
            qecp_consent_wire_hex: Some(consent_wire_hex),
        });
        manifest
    }

    #[derive(Debug, Clone)]
    struct RecordedRequest {
        method: String,
        path: String,
        auth_ok: bool,
    }

    struct WorkerState {
        expected_token: String,
        preempt_on_submit: bool,
        force_submit_status: Option<u16>,
        tamper_artifact_name: Option<String>,
        requests: Vec<RecordedRequest>,
        jobs: BTreeMap<String, ColabWaveV3JobStatus>,
        manifests: BTreeMap<String, ColabWaveV3Manifest>,
        artifacts: BTreeMap<(String, String), Vec<u8>>,
    }

    struct LoopbackServerGuard {
        endpoint_url: String,
        state: Arc<Mutex<WorkerState>>,
        shutdown: Arc<AtomicBool>,
        handle: Option<JoinHandle<()>>,
    }

    impl LoopbackServerGuard {
        fn start(
            expected_token: &str,
            preempt_on_submit: bool,
            force_submit_status: Option<u16>,
            tamper_artifact_name: Option<&str>,
        ) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback TcpListener");
            listener
                .set_nonblocking(true)
                .expect("set_nonblocking on TcpListener");
            let port = listener.local_addr().expect("local_addr").port();
            let endpoint_url = format!("http://127.0.0.1:{port}");
            let state = Arc::new(Mutex::new(WorkerState {
                expected_token: expected_token.to_owned(),
                preempt_on_submit,
                force_submit_status,
                tamper_artifact_name: tamper_artifact_name.map(str::to_owned),
                requests: Vec::new(),
                jobs: BTreeMap::new(),
                manifests: BTreeMap::new(),
                artifacts: BTreeMap::new(),
            }));
            let shutdown = Arc::new(AtomicBool::new(false));
            let srv_state = Arc::clone(&state);
            let srv_shutdown = Arc::clone(&shutdown);

            let handle = thread::spawn(move || {
                while !srv_shutdown.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let _ = handle_loopback_http(stream, &srv_state);
                        }
                        Err(err) if err.kind() == ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(2));
                        }
                        Err(_) => break,
                    }
                }
            });

            Self {
                endpoint_url,
                state,
                shutdown,
                handle: Some(handle),
            }
        }
    }

    impl Drop for LoopbackServerGuard {
        fn drop(&mut self) {
            self.shutdown.store(true, Ordering::SeqCst);
            if let Some(h) = self.handle.take() {
                let _ = h.join();
            }
        }
    }

    fn read_http_request(stream: &mut TcpStream) -> Result<(String, String, BTreeMap<String, String>, Vec<u8>), String> {
        // Accepted sockets on some platforms inherit non-blocking mode from a non-blocking listener.
        stream
            .set_nonblocking(false)
            .map_err(|e| e.to_string())?;
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        let mut tmp = [0u8; 4096];
        let header_end = loop {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos;
            }
            let n = stream.read(&mut tmp).map_err(|e| e.to_string())?;
            if n == 0 {
                return Err("eof before HTTP headers".into());
            }
            buf.extend_from_slice(&tmp[..n]);
            if buf.len() > 256 * 1024 {
                return Err("request headers too large".into());
            }
        };

        let header_str = std::str::from_utf8(&buf[..header_end]).map_err(|e| e.to_string())?;
        let mut lines = header_str.split("\r\n");
        let req_line = lines.next().ok_or("missing request line")?;
        let mut parts = req_line.split_whitespace();
        let method = parts.next().ok_or("missing method")?.to_owned();
        let path = parts.next().ok_or("missing path")?.to_owned();

        let mut headers = BTreeMap::new();
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
            }
        }

        let content_len = headers
            .get("content-length")
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0);
        let mut body = buf[header_end + 4..].to_vec();
        if body.len() < content_len {
            let missing = content_len - body.len();
            let mut rest = vec![0u8; missing];
            stream.read_exact(&mut rest).map_err(|e| e.to_string())?;
            body.extend_from_slice(&rest);
        } else if body.len() > content_len {
            body.truncate(content_len);
        }
        Ok((method, path, headers, body))
    }

    fn write_http_response(
        stream: &mut TcpStream,
        status_line: &str,
        content_type: &str,
        body: &[u8],
    ) {
        let header = format!(
            "HTTP/1.1 {status_line}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(body);
        let _ = stream.flush();
    }

    fn handle_loopback_http(
        mut stream: TcpStream,
        state: &Arc<Mutex<WorkerState>>,
    ) -> Result<(), String> {
        let (method, path, headers, body) = read_http_request(&mut stream)?;
        let mut guard = state.lock().map_err(|_| "mutex poisoned".to_owned())?;
        let expected_auth = format!("Bearer {}", guard.expected_token);
        let auth_ok = headers
            .get("authorization")
            .is_some_and(|v| v == &expected_auth);
        guard.requests.push(RecordedRequest {
            method: method.clone(),
            path: path.clone(),
            auth_ok,
        });

        if !auth_ok {
            let err_body = serde_json::to_vec(&json!({ "error": "unauthorized" })).unwrap();
            write_http_response(&mut stream, "401 Unauthorized", "application/json", &err_body);
            return Ok(());
        }

        if method == "POST" && path == "/v3/jobs" {
            if let Some(code) = guard.force_submit_status {
                let err_body = serde_json::to_vec(&json!({
                    "error": "forced_non_2xx",
                    "status": code
                }))
                .unwrap();
                let line = match code {
                    503 => "503 Service Unavailable".to_owned(),
                    _ => format!("{code} Error"),
                };
                write_http_response(&mut stream, &line, "application/json", &err_body);
                return Ok(());
            }

            let manifest: ColabWaveV3Manifest =
                serde_json::from_slice(&body).map_err(|e| e.to_string())?;
            if manifest.validate_preflight().is_err() {
                let err_body =
                    serde_json::to_vec(&json!({ "error": "sanctuary_or_preflight_rejected" }))
                        .unwrap();
                write_http_response(&mut stream, "403 Forbidden", "application/json", &err_body);
                return Ok(());
            }

            let mut shot_checkpoints = Vec::new();
            let mut artifacts = Vec::new();
            let total_shots = manifest.shots.len() as u32;
            let process_limit = if guard.preempt_on_submit && manifest.shots.len() > 1 {
                1usize
            } else {
                manifest.shots.len()
            };

            for shot in manifest.shots.iter().take(process_limit) {
                let exr = render_analytical_sphere_exr(shot.scene_index, shot.shot_index);
                let b3 = compute_blake3_hex(&exr);
                let s256 = compute_sha256_hex(&exr);
                let fname = format!(
                    "shot_{:02}_{:03}.exr",
                    shot.scene_index, shot.shot_index
                );
                guard
                    .artifacts
                    .insert((manifest.job_id.clone(), fname.clone()), exr.clone());
                shot_checkpoints.push(ShotCheckpointV3 {
                    schema: COLAB_SHOT_CHECKPOINT_SCHEMA_V3.to_owned(),
                    job_id: manifest.job_id.clone(),
                    routine: manifest.routine,
                    scene_index: shot.scene_index,
                    shot_index: shot.shot_index,
                    duration_flicks: shot.duration_flicks,
                    guide_blake3: shot.guide_blake3.clone(),
                    model_id: manifest.model_id.clone(),
                    model_sha256: compute_sha256_hex(manifest.model_id.as_bytes()),
                    stage: ColabWaveStageV3::VideoCgShotSynthesis,
                    artifact_filename: fname.clone(),
                    artifact_blake3: b3.clone(),
                    artifact_sha256: Some(s256.clone()),
                    artifact_bytes: exr.len() as u64,
                    status: ShotCheckpointState::Completed,
                    completed_at_epoch_s: now_epoch_secs(),
                    nvml_measured_joules: Some(412.5),
                });
                artifacts.push(ColabWaveV3ArtifactReceipt {
                    schema: COLAB_ARTIFACT_RECEIPT_SCHEMA_V3.to_owned(),
                    job_id: manifest.job_id.clone(),
                    role: "story_shot_exr".to_owned(),
                    filename: fname,
                    bytes: exr.len() as u64,
                    blake3: Some(b3),
                    sha256: s256,
                    scene_index: Some(shot.scene_index),
                    shot_index: Some(shot.shot_index),
                    verified_at_epoch_s: None,
                    local_path: None,
                });
            }

            let preempted = process_limit < manifest.shots.len();
            let status = ColabWaveV3JobStatus {
                schema: COLAB_JOB_STATUS_SCHEMA_V3.to_owned(),
                job_id: manifest.job_id.clone(),
                routine: manifest.routine,
                hardware_profile: manifest.hardware_profile,
                status: if preempted {
                    ColabWaveV3JobState::Preempted
                } else {
                    ColabWaveV3JobState::Completed
                },
                current_stage: Some(if preempted {
                    ColabWaveStageV3::VideoCgShotSynthesis
                } else {
                    ColabWaveStageV3::HardingR128SentinelGate
                }),
                stage_checkpoints: Vec::new(),
                shot_checkpoints,
                artifacts,
                resumed_shots: 0,
                synthesized_shots: process_limit as u32,
                total_shots,
                mechanical_gate: (!preempted).then_some(ColabWaveV3MechanicalGate {
                    gate_id: "gate_story_v3".into(),
                    passed: true,
                    prolog_sentinel_42mib_zero_heap_verified: true,
                    peak_sentinel_arena_bytes: 8 * 1024 * 1024,
                    harding_max_flash_hz: 1.8,
                    ebu_r128_integrated_lufs: -23.0,
                    sanctuary_zero_taint_verified: true,
                    webgl2_texture_units_used: Some(10),
                    whole_file_crc32c_verified: true,
                    nvml_measured_joules: Some(890.0),
                }),
                error: None,
                updated_at_epoch_s: now_epoch_secs(),
            };
            guard
                .manifests
                .insert(manifest.job_id.clone(), manifest.clone());
            guard.jobs.insert(manifest.job_id.clone(), status.clone());
            let resp_bytes = serde_json::to_vec(&status).unwrap();
            write_http_response(&mut stream, "200 OK", "application/json", &resp_bytes);
            return Ok(());
        }

        let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        if method == "GET" && segments.len() == 3 && segments[0] == "v3" && segments[1] == "jobs" {
            let job_id = segments[2];
            if let Some(status) = guard.jobs.get(job_id) {
                let resp_bytes = serde_json::to_vec(status).unwrap();
                write_http_response(&mut stream, "200 OK", "application/json", &resp_bytes);
            } else {
                let err_body = serde_json::to_vec(&json!({ "error": "job_not_found" })).unwrap();
                write_http_response(&mut stream, "404 Not Found", "application/json", &err_body);
            }
            return Ok(());
        }

        if method == "POST"
            && segments.len() == 4
            && segments[0] == "v3"
            && segments[1] == "jobs"
            && segments[3] == "resume"
        {
            let job_id = segments[2];
            let resume_req: ResumeWaveV3Request =
                serde_json::from_slice(&body).map_err(|e| e.to_string())?;
            if resume_req
                .params
                .as_ref()
                .is_some_and(contains_sanctuary_taint_value)
            {
                let err_body =
                    serde_json::to_vec(&json!({ "error": "sanctuary_taint_rejected" })).unwrap();
                write_http_response(&mut stream, "403 Forbidden", "application/json", &err_body);
                return Ok(());
            }
            let Some(manifest) = guard.manifests.get(job_id).cloned() else {
                let err_body = serde_json::to_vec(&json!({ "error": "job_not_found" })).unwrap();
                write_http_response(&mut stream, "404 Not Found", "application/json", &err_body);
                return Ok(());
            };

            let mut completed_map: BTreeMap<(u32, u32), ShotCheckpointV3> = BTreeMap::new();
            for cp in resume_req.checkpoints {
                if cp.status == ShotCheckpointState::Completed
                    && guard
                        .artifacts
                        .get(&(job_id.to_owned(), cp.artifact_filename.clone()))
                        .is_some_and(|raw| compute_blake3_hex(raw) == cp.artifact_blake3)
                {
                    completed_map.insert((cp.scene_index, cp.shot_index), cp);
                }
            }

            let mut resumed_shots = 0u32;
            let mut synthesized_shots = 0u32;
            let mut shot_checkpoints = Vec::new();
            let mut artifacts = Vec::new();
            for shot in &manifest.shots {
                if let Some(prev_cp) = completed_map.get(&(shot.scene_index, shot.shot_index)) {
                    resumed_shots += 1;
                    let raw = guard
                        .artifacts
                        .get(&(job_id.to_owned(), prev_cp.artifact_filename.clone()))
                        .cloned()
                        .unwrap_or_default();
                    artifacts.push(ColabWaveV3ArtifactReceipt {
                        schema: COLAB_ARTIFACT_RECEIPT_SCHEMA_V3.to_owned(),
                        job_id: job_id.to_owned(),
                        role: "story_shot_exr".to_owned(),
                        filename: prev_cp.artifact_filename.clone(),
                        bytes: raw.len() as u64,
                        blake3: Some(prev_cp.artifact_blake3.clone()),
                        sha256: prev_cp
                            .artifact_sha256
                            .clone()
                            .unwrap_or_else(|| compute_sha256_hex(&raw)),
                        scene_index: Some(shot.scene_index),
                        shot_index: Some(shot.shot_index),
                        verified_at_epoch_s: None,
                        local_path: None,
                    });
                    shot_checkpoints.push(prev_cp.clone());
                } else {
                    synthesized_shots += 1;
                    let exr = render_analytical_sphere_exr(shot.scene_index, shot.shot_index);
                    let b3 = compute_blake3_hex(&exr);
                    let s256 = compute_sha256_hex(&exr);
                    let fname = format!("shot_{:02}_{:03}.exr", shot.scene_index, shot.shot_index);
                    guard
                        .artifacts
                        .insert((job_id.to_owned(), fname.clone()), exr.clone());
                    shot_checkpoints.push(ShotCheckpointV3 {
                        schema: COLAB_SHOT_CHECKPOINT_SCHEMA_V3.to_owned(),
                        job_id: job_id.to_owned(),
                        routine: manifest.routine,
                        scene_index: shot.scene_index,
                        shot_index: shot.shot_index,
                        duration_flicks: shot.duration_flicks,
                        guide_blake3: shot.guide_blake3.clone(),
                        model_id: manifest.model_id.clone(),
                        model_sha256: compute_sha256_hex(manifest.model_id.as_bytes()),
                        stage: ColabWaveStageV3::VideoCgShotSynthesis,
                        artifact_filename: fname.clone(),
                        artifact_blake3: b3.clone(),
                        artifact_sha256: Some(s256.clone()),
                        artifact_bytes: exr.len() as u64,
                        status: ShotCheckpointState::Completed,
                        completed_at_epoch_s: now_epoch_secs(),
                        nvml_measured_joules: Some(430.0),
                    });
                    artifacts.push(ColabWaveV3ArtifactReceipt {
                        schema: COLAB_ARTIFACT_RECEIPT_SCHEMA_V3.to_owned(),
                        job_id: job_id.to_owned(),
                        role: "story_shot_exr".to_owned(),
                        filename: fname,
                        bytes: exr.len() as u64,
                        blake3: Some(b3),
                        sha256: s256,
                        scene_index: Some(shot.scene_index),
                        shot_index: Some(shot.shot_index),
                        verified_at_epoch_s: None,
                        local_path: None,
                    });
                }
            }

            let stage_checkpoints: Vec<ColabWaveV3StageProgress> = ColabWaveStageV3::all()
                .into_iter()
                .map(|stage| ColabWaveV3StageProgress {
                    stage_index: stage.stage_index(),
                    stage,
                    status: "completed".into(),
                    wall_ms: 42,
                    nvml_measured_joules: Some(115.0),
                })
                .collect();

            let completed_status = ColabWaveV3JobStatus {
                schema: COLAB_JOB_STATUS_SCHEMA_V3.to_owned(),
                job_id: job_id.to_owned(),
                routine: manifest.routine,
                hardware_profile: manifest.hardware_profile,
                status: ColabWaveV3JobState::Completed,
                current_stage: Some(ColabWaveStageV3::HardingR128SentinelGate),
                stage_checkpoints,
                shot_checkpoints,
                artifacts,
                resumed_shots,
                synthesized_shots,
                total_shots: manifest.shots.len() as u32,
                mechanical_gate: Some(ColabWaveV3MechanicalGate {
                    gate_id: "gate_story_v3".into(),
                    passed: true,
                    prolog_sentinel_42mib_zero_heap_verified: true,
                    peak_sentinel_arena_bytes: 9 * 1024 * 1024,
                    harding_max_flash_hz: 1.9,
                    ebu_r128_integrated_lufs: -23.0,
                    sanctuary_zero_taint_verified: true,
                    webgl2_texture_units_used: Some(12),
                    whole_file_crc32c_verified: true,
                    nvml_measured_joules: Some(920.0),
                }),
                error: None,
                updated_at_epoch_s: now_epoch_secs(),
            };
            guard.jobs.insert(job_id.to_owned(), completed_status.clone());
            let resp_bytes = serde_json::to_vec(&completed_status).unwrap();
            write_http_response(&mut stream, "200 OK", "application/json", &resp_bytes);
            return Ok(());
        }

        if method == "GET"
            && segments.len() == 5
            && segments[0] == "v3"
            && segments[1] == "jobs"
            && segments[3] == "artifacts"
        {
            let job_id = segments[2];
            let fname = segments[4];
            if let Some(raw) = guard.artifacts.get(&(job_id.to_owned(), fname.to_owned())).cloned() {
                if guard.tamper_artifact_name.as_deref() == Some(fname) {
                    let mut corrupted = raw;
                    if let Some(first) = corrupted.first_mut() {
                        *first ^= 0xFF;
                    }
                    write_http_response(
                        &mut stream,
                        "200 OK",
                        "application/octet-stream",
                        &corrupted,
                    );
                } else {
                    write_http_response(&mut stream, "200 OK", "application/octet-stream", &raw);
                }
            } else {
                let err_body =
                    serde_json::to_vec(&json!({ "error": "artifact_not_found" })).unwrap();
                write_http_response(&mut stream, "404 Not Found", "application/json", &err_body);
            }
            return Ok(());
        }

        let err_body = serde_json::to_vec(&json!({ "error": "not_found" })).unwrap();
        write_http_response(&mut stream, "404 Not Found", "application/json", &err_body);
        Ok(())
    }

    #[test]
    fn protocol_constants_routines_stages_and_hardware_routing_v3() {
        assert_eq!(COLAB_WAVE_SCHEMA_V3, "synth.colab-wave/v3");
        assert_eq!(COLAB_DEFAULT_PORT_V3, 8099);
        assert_eq!(COLAB_V3_CANONICAL_ROUTINES.len(), 5);
        assert_eq!(COLAB_WAVE_STAGES_V3.len(), 8);
        assert_eq!(
            ShotCheckpointV3::checkpoint_filename(1, 7),
            "shot_01_007.checkpoint.json"
        );

        for routine in COLAB_V3_CANONICAL_ROUTINES {
            assert!(ColabV3Routine::parse(routine).is_ok(), "routine {routine}");
            assert!(validate_routine_against_hardware_profile_v3(
                routine,
                ColabHardwareProfileV3::ProfileA1L4,
                None
            )
            .is_ok());
            assert!(validate_routine_against_hardware_profile_v3(
                routine,
                ColabHardwareProfileV3::ProfileA2A100H100,
                None
            )
            .is_ok());
            assert!(matches!(
                validate_routine_against_hardware_profile_v3(
                    routine,
                    ColabHardwareProfileV3::ProfileBHighRamQ42,
                    None
                ),
                Err(ColabV3ClientError::HardwareRoutingRejected(_))
            ));
            assert!(matches!(
                validate_routine_against_hardware_profile_v3(
                    routine,
                    ColabHardwareProfileV3::ProfileCTpuJax,
                    None
                ),
                Err(ColabV3ClientError::HardwareRoutingRejected(_))
            ));
        }

        let cinema_80gb = json!({ "require_cinema_master_80gb": true });
        assert!(matches!(
            validate_routine_against_hardware_profile_v3(
                ROUTINE_LINEAR_VIDEO_DIFFUSION_SHOT_WAVE,
                ColabHardwareProfileV3::ProfileA1L4,
                Some(&cinema_80gb)
            ),
            Err(ColabV3ClientError::HardwareRoutingRejected(_))
        ));
        assert!(validate_routine_against_hardware_profile_v3(
            ROUTINE_LINEAR_VIDEO_DIFFUSION_SHOT_WAVE,
            ColabHardwareProfileV3::ProfileA2A100H100,
            Some(&cinema_80gb)
        )
        .is_ok());

        assert!(validate_routine_against_hardware_profile_v3(
            "ontology_compile_q42",
            ColabHardwareProfileV3::ProfileBHighRamQ42,
            None
        )
        .is_ok());
        assert!(validate_routine_against_hardware_profile_v3(
            "multiscale_sim_bake_wave",
            ColabHardwareProfileV3::ProfileCTpuJax,
            Some(&json!({ "strata_layer": "L6QuantumPhysics", "execution_engine": "openxla" }))
        )
        .is_ok());
    }

    #[test]
    fn loopback_http_submit_poll_resume_and_blake3_verified_artifact_download() {
        let token = "tok_colab_v3_0x55_loopback_secret";
        let server = LoopbackServerGuard::start(token, true, None, None);
        let client = ColabWaveV3Client::new(&server.endpoint_url, token).expect("client");

        // Ensure Debug output never leaks the Bearer token.
        let dbg_str = format!("{client:?}");
        assert!(!dbg_str.contains(token));
        assert!(dbg_str.contains("[REDACTED]"));

        let manifest = build_real_two_shot_manifest(
            "story-v3-http-01",
            ColabV3Routine::LinearVideoDiffusionShotWave,
            ColabHardwareProfileV3::ProfileA1L4,
        );

        let submitted = client.submit_manifest(&manifest).expect("POST /v3/jobs");
        assert_eq!(submitted.status, ColabWaveV3JobState::Preempted);
        assert_eq!(submitted.shot_checkpoints.len(), 1);
        assert_eq!(
            submitted.shot_checkpoints[0].filename(),
            "shot_01_001.checkpoint.json"
        );

        let polled_mid = client
            .poll_job_status(&manifest.job_id)
            .expect("GET /v3/jobs/{id}");
        assert_eq!(polled_mid.status, ColabWaveV3JobState::Preempted);

        let resumed = client
            .resume_from_checkpoints(&manifest.job_id, &polled_mid.shot_checkpoints, None)
            .expect("POST /v3/jobs/{id}/resume");
        assert_eq!(resumed.status, ColabWaveV3JobState::Completed);
        assert_eq!(resumed.resumed_shots, 1);
        assert_eq!(resumed.synthesized_shots, 1);
        assert_eq!(resumed.stage_checkpoints.len(), 8);
        assert_eq!(resumed.artifacts.len(), 2);

        let polled_done = client
            .poll_job_status(&manifest.job_id)
            .expect("GET /v3/jobs/{id} final");
        assert_eq!(polled_done.status, ColabWaveV3JobState::Completed);

        let temp_dir = TempDirGuard::new("colab-v3-http-dl");
        let downloaded = client
            .download_all_verified_artifacts(&polled_done, temp_dir.path())
            .expect("GET /v3/jobs/{id}/artifacts/...");
        assert_eq!(downloaded.len(), 2);

        for item in &downloaded {
            assert_eq!(Some(item.computed_blake3.as_str()), item.receipt.blake3.as_deref());
            assert_eq!(item.computed_sha256, item.receipt.sha256);
            let local_p = item.receipt.local_path.as_ref().expect("local_path");
            assert!(local_p.is_file());
            let (w, h, channels) =
                decode_openexr2_header_channels(&item.bytes).expect("valid OpenEXR 2.0 AOV6");
            assert_eq!((w, h), (64, 64));
            assert!(channels.iter().any(|c| c == "DepthZ"));
        }

        let recorded = server.state.lock().expect("server state");
        assert!(recorded.requests.iter().all(|r| r.auth_ok));
        let paths: Vec<String> = recorded
            .requests
            .iter()
            .map(|r| format!("{} {}", r.method, r.path))
            .collect();
        assert_eq!(
            paths,
            vec![
                "POST /v3/jobs",
                "GET /v3/jobs/story-v3-http-01",
                "POST /v3/jobs/story-v3-http-01/resume",
                "GET /v3/jobs/story-v3-http-01",
                "GET /v3/jobs/story-v3-http-01/artifacts/shot_01_001.exr",
                "GET /v3/jobs/story-v3-http-01/artifacts/shot_01_002.exr",
            ]
        );
    }

    #[test]
    fn fail_closed_bearer_auth_non_2xx_and_blake3_mismatch() {
        // Missing Bearer token fails closed
        assert!(matches!(
            ColabWaveV3Client::new("http://127.0.0.1:8099", ""),
            Err(ColabV3ClientError::MissingBearerToken)
        ));
        assert!(matches!(
            ColabWaveV3Client::new("http://127.0.0.1:8099", "   "),
            Err(ColabV3ClientError::MissingBearerToken)
        ));
        // Remote plain HTTP fails closed
        assert!(matches!(
            ColabWaveV3Client::new("http://remote-worker.example.com:8099", "tok_0x55"),
            Err(ColabV3ClientError::InvalidEndpointUrl(_))
        ));
        // Loopback :8099 endpoint URL constructs cleanly
        let ok_8099 = ColabWaveV3Client::new("http://127.0.0.1:8099", "tok_0x55").expect("8099");
        assert_eq!(ok_8099.endpoint_url(), Some("http://127.0.0.1:8099"));

        // Wrong Bearer token -> 401 fail closed without leaking token
        let server_401 = LoopbackServerGuard::start("expected_secret_token", false, None, None);
        let wrong_secret = "wrong_bearer_secret";
        let bad_auth_client =
            ColabWaveV3Client::new(&server_401.endpoint_url, wrong_secret).expect("client");
        let manifest = build_real_two_shot_manifest(
            "story-v3-auth-fail",
            ColabV3Routine::Cg3dScenePathTraceWave,
            ColabHardwareProfileV3::ProfileA2A100H100,
        );
        let err_401 = bad_auth_client
            .submit_manifest(&manifest)
            .expect_err("wrong Bearer must fail closed with 401");
        assert!(matches!(
            err_401,
            ColabV3ClientError::HttpStatus { status: 401, .. }
        ));
        assert!(!err_401.to_string().contains(wrong_secret));

        // Non-2xx (503 Service Unavailable) -> fail closed
        let server_503 = LoopbackServerGuard::start("tok_503", false, Some(503), None);
        let client_503 = ColabWaveV3Client::new(&server_503.endpoint_url, "tok_503").expect("c503");
        let err_503 = client_503
            .submit_manifest(&manifest)
            .expect_err("503 must fail closed");
        assert!(matches!(
            err_503,
            ColabV3ClientError::HttpStatus { status: 503, .. }
        ));

        // BLAKE3 mismatch on downloaded artifact -> fail closed and never write destination file
        let server_tamper =
            LoopbackServerGuard::start("tok_tamper", false, None, Some("shot_01_001.exr"));
        let client_tamper =
            ColabWaveV3Client::new(&server_tamper.endpoint_url, "tok_tamper").expect("c_tamper");
        let m_tamper = build_real_two_shot_manifest(
            "story-v3-tamper",
            ColabV3Routine::HybridPlateAndCgCompositeWave,
            ColabHardwareProfileV3::ProfileA2A100H100,
        );
        let st = client_tamper.submit_manifest(&m_tamper).expect("submit");
        let dl_dir = TempDirGuard::new("colab-v3-tamper-dl");
        let tamper_err = client_tamper
            .download_all_verified_artifacts(&st, dl_dir.path())
            .expect_err("corrupted artifact bytes must fail BLAKE3 verification");
        assert!(matches!(
            tamper_err,
            ColabV3ClientError::Blake3DigestMismatch { .. }
        ));
        assert!(!dl_dir.path().join("shot_01_001.exr").exists());
    }

    #[test]
    fn fail_closed_sanctuary_taint_and_consent_and_harding_rejection() {
        let server = LoopbackServerGuard::start("tok_sanctuary", false, None, None);
        let client = ColabWaveV3Client::new(&server.endpoint_url, "tok_sanctuary").expect("client");
        let dq_dir = TempDirGuard::new("colab-v3-tainted-dq");

        // 1. Manifest-level sanctuary_tainted_local_only = true -> rejected before HTTP or Drive egress
        let mut tainted_manifest = build_real_two_shot_manifest(
            "story-v3-tainted-top",
            ColabV3Routine::NarrativeStoryboardAndGuideWave,
            ColabHardwareProfileV3::ProfileA1L4,
        );
        tainted_manifest.sanctuary_tainted_local_only = true;
        assert!(matches!(
            client.submit_manifest(&tainted_manifest),
            Err(ColabV3ClientError::SanctuaryTainted(_))
        ));
        assert!(matches!(
            submit_to_drive_queue(dq_dir.path(), &tainted_manifest),
            Err(ColabV3ClientError::SanctuaryTainted(_))
        ));

        // 2. Shot-level sanctuary_tainted_local_only = true -> rejected fail closed
        let mut tainted_shot = build_real_two_shot_manifest(
            "story-v3-tainted-shot",
            ColabV3Routine::LinearVideoDiffusionShotWave,
            ColabHardwareProfileV3::ProfileA1L4,
        );
        tainted_shot.shots[1].sanctuary_tainted_local_only = true;
        assert!(matches!(
            client.submit_manifest(&tainted_shot),
            Err(ColabV3ClientError::SanctuaryTainted(_))
        ));

        // 3. Embedded TaintedLocalOnly inside params -> rejected fail closed
        let mut tainted_params = build_real_two_shot_manifest(
            "story-v3-tainted-params",
            ColabV3Routine::SonicDialogueFoleyScoreWave,
            ColabHardwareProfileV3::ProfileA1L4,
        );
        tainted_params.params = json!({
            "epistemic_scope": { "classification": "TaintedLocalOnly" }
        });
        assert!(matches!(
            client.submit_manifest(&tainted_params),
            Err(ColabV3ClientError::SanctuaryTainted(_))
        ));

        // 4. Resume with Sanctuary taint in extra_params -> rejected fail closed
        assert!(matches!(
            client.resume_from_checkpoints(
                "story-v3-resume-taint",
                &[],
                Some(json!({ "sanctuary_tainted_local_only": true }))
            ),
            Err(ColabV3ClientError::SanctuaryTainted(_))
        ));

        // Zero HTTP requests reached the remote server across all 4 rejected Sanctuary cases!
        assert_eq!(server.state.lock().expect("state").requests.len(), 0);

        // 5. Missing ML-DSA-87 consent on living person -> rejected fail closed
        let mut missing_mldsa = build_real_two_shot_manifest(
            "story-v3-no-mldsa87",
            ColabV3Routine::SonicDialogueFoleyScoreWave,
            ColabHardwareProfileV3::ProfileA1L4,
        );
        missing_mldsa.characters[0].qecp_ml_dsa_87_verified = false;
        assert!(matches!(
            client.submit_manifest(&missing_mldsa),
            Err(ColabV3ClientError::ConsentOrSafetyRejected(_))
        ));

        // 5b. Missing cryptographic wire bundle even with true caller booleans -> MUST fail closed
        let mut booleans_only = build_real_two_shot_manifest(
            "story-v3-booleans-only",
            ColabV3Routine::LinearVideoDiffusionShotWave,
            ColabHardwareProfileV3::ProfileA1L4,
        );
        booleans_only.characters[0].qecp_consent_wire_hex = None;
        assert!(matches!(
            client.submit_manifest(&booleans_only),
            Err(ColabV3ClientError::ConsentOrSafetyRejected(_))
        ));

        // 5c. Tampered ML-DSA-87 byte inside signed consent wire -> MUST fail closed
        let mut forged_pq = build_real_two_shot_manifest(
            "story-v3-forged-pq",
            ColabV3Routine::LinearVideoDiffusionShotWave,
            ColabHardwareProfileV3::ProfileA1L4,
        );
        let mut wire_bytes = decode_hex_bytes(
            forged_pq.characters[0].qecp_consent_wire_hex.as_deref().unwrap(),
            "test",
        )
        .unwrap();
        wire_bytes[2700] ^= 0xFF;
        forged_pq.characters[0].qecp_consent_wire_hex = Some(encode_hex_lower(&wire_bytes));
        forged_pq.characters[0].qecp_bundle_blake3 = Some(compute_blake3_hex(&wire_bytes));
        assert!(matches!(
            client.submit_manifest(&forged_pq),
            Err(ColabV3ClientError::ConsentOrSafetyRejected(_))
        ));

        // 5d. Tampered Ed25519 byte inside signed consent wire -> MUST fail closed
        let mut forged_ed = build_real_two_shot_manifest(
            "story-v3-forged-ed",
            ColabV3Routine::LinearVideoDiffusionShotWave,
            ColabHardwareProfileV3::ProfileA1L4,
        );
        let mut wire_bytes_ed = decode_hex_bytes(
            forged_ed.characters[0].qecp_consent_wire_hex.as_deref().unwrap(),
            "test",
        )
        .unwrap();
        wire_bytes_ed[7350] ^= 0xFF;
        forged_ed.characters[0].qecp_consent_wire_hex = Some(encode_hex_lower(&wire_bytes_ed));
        forged_ed.characters[0].qecp_bundle_blake3 = Some(compute_blake3_hex(&wire_bytes_ed));
        assert!(matches!(
            client.submit_manifest(&forged_ed),
            Err(ColabV3ClientError::ConsentOrSafetyRejected(_))
        ));

        // 5e. Signed bundle with revoked=true or missing CONSENT_SCOPE_EXTERNAL_BURST -> MUST fail closed
        let mut revoked_signed = build_real_two_shot_manifest(
            "story-v3-revoked-signed",
            ColabV3Routine::LinearVideoDiffusionShotWave,
            ColabHardwareProfileV3::ProfileA1L4,
        );
        let (rev_hex, rev_b3) = sign_living_actor_consent_hex(
            "Actor_001",
            &revoked_signed.project_did,
            true,
            now_epoch_secs().saturating_add(86_400),
            CONSENT_SCOPE_LIKENESS_RENDER | CONSENT_SCOPE_EXTERNAL_BURST,
        );
        revoked_signed.characters[0].qecp_consent_wire_hex = Some(rev_hex);
        revoked_signed.characters[0].qecp_bundle_blake3 = Some(rev_b3);
        assert!(matches!(
            client.submit_manifest(&revoked_signed),
            Err(ColabV3ClientError::ConsentOrSafetyRejected(_))
        ));

        let mut no_burst_scope = build_real_two_shot_manifest(
            "story-v3-no-burst-scope",
            ColabV3Routine::LinearVideoDiffusionShotWave,
            ColabHardwareProfileV3::ProfileA1L4,
        );
        let (nobs_hex, nobs_b3) = sign_living_actor_consent_hex(
            "Actor_001",
            &no_burst_scope.project_did,
            false,
            now_epoch_secs().saturating_add(86_400),
            CONSENT_SCOPE_LIKENESS_RENDER,
        );
        no_burst_scope.characters[0].qecp_consent_wire_hex = Some(nobs_hex);
        no_burst_scope.characters[0].qecp_bundle_blake3 = Some(nobs_b3);
        assert!(matches!(
            client.submit_manifest(&no_burst_scope),
            Err(ColabV3ClientError::ConsentOrSafetyRejected(_))
        ));

        // 6. Harding flash violation (>= 3.0 Hz) -> rejected fail closed
        let mut bad_harding = build_real_two_shot_manifest(
            "story-v3-bad-harding",
            ColabV3Routine::LinearVideoDiffusionShotWave,
            ColabHardwareProfileV3::ProfileA1L4,
        );
        bad_harding.max_flash_hz = 3.2;
        assert!(matches!(
            client.submit_manifest(&bad_harding),
            Err(ColabV3ClientError::ConsentOrSafetyRejected(_))
        ));
    }

    #[test]
    fn drive_queue_round_trip_with_checkpoints_and_blake3_verification() {
        let drive_root = TempDirGuard::new("colab-v3-dq-root");
        let dest_dir = TempDirGuard::new("colab-v3-dq-dest");
        let manifest = build_real_two_shot_manifest(
            "story-v3-dq-01",
            ColabV3Routine::Cg3dScenePathTraceWave,
            ColabHardwareProfileV3::ProfileA2A100H100,
        );

        let pending_job_json =
            submit_to_drive_queue(drive_root.path(), &manifest).expect("submit_to_drive_queue");
        assert!(pending_job_json.is_file());

        let poll1 = poll_drive_queue_receipt(drive_root.path(), &manifest.job_id)
            .expect("poll pending");
        assert_eq!(poll1.queue_state, DriveQueueJobState::Pending);
        assert!(poll1.status.is_none());

        // Simulate worker pickup + shot 1 checkpoint under queue/running + queue/checkpoints
        let queue_base = drive_root.path().join("queue");
        fs::remove_dir_all(queue_base.join("pending").join(&manifest.job_id)).unwrap();
        fs::create_dir_all(queue_base.join("running").join(&manifest.job_id)).unwrap();
        let cp_dir = queue_base.join("checkpoints").join(&manifest.job_id);
        fs::create_dir_all(&cp_dir).unwrap();

        let exr1 = render_analytical_sphere_exr(1, 1);
        let exr1_b3 = compute_blake3_hex(&exr1);
        let exr1_s256 = compute_sha256_hex(&exr1);
        let cp1 = ShotCheckpointV3 {
            schema: COLAB_SHOT_CHECKPOINT_SCHEMA_V3.into(),
            job_id: manifest.job_id.clone(),
            routine: manifest.routine,
            scene_index: 1,
            shot_index: 1,
            duration_flicks: manifest.shots[0].duration_flicks,
            guide_blake3: manifest.shots[0].guide_blake3.clone(),
            model_id: manifest.model_id.clone(),
            model_sha256: compute_sha256_hex(manifest.model_id.as_bytes()),
            stage: ColabWaveStageV3::VideoCgShotSynthesis,
            artifact_filename: "shot_01_001.exr".into(),
            artifact_blake3: exr1_b3.clone(),
            artifact_sha256: Some(exr1_s256.clone()),
            artifact_bytes: exr1.len() as u64,
            status: ShotCheckpointState::Completed,
            completed_at_epoch_s: now_epoch_secs(),
            nvml_measured_joules: Some(500.0),
        };
        fs::write(
            cp_dir.join(cp1.filename()),
            serde_json::to_vec_pretty(&cp1).unwrap(),
        )
        .unwrap();

        let poll2 = poll_drive_queue_receipt(drive_root.path(), &manifest.job_id)
            .expect("poll running");
        assert_eq!(poll2.queue_state, DriveQueueJobState::Running);
        assert_eq!(poll2.checkpoints.len(), 1);
        assert_eq!(poll2.checkpoints[0].filename(), "shot_01_001.checkpoint.json");

        // Simulate completion into queue/completed/{job_id}/
        fs::remove_dir_all(queue_base.join("running").join(&manifest.job_id)).unwrap();
        let completed_dir = queue_base.join("completed").join(&manifest.job_id);
        fs::create_dir_all(&completed_dir).unwrap();
        let exr2 = render_analytical_sphere_exr(1, 2);
        let exr2_b3 = compute_blake3_hex(&exr2);
        let exr2_s256 = compute_sha256_hex(&exr2);
        fs::write(completed_dir.join("shot_01_001.exr"), &exr1).unwrap();
        fs::write(completed_dir.join("shot_01_002.exr"), &exr2).unwrap();

        let final_status = ColabWaveV3JobStatus {
            schema: COLAB_JOB_STATUS_SCHEMA_V3.into(),
            job_id: manifest.job_id.clone(),
            routine: manifest.routine,
            hardware_profile: manifest.hardware_profile,
            status: ColabWaveV3JobState::Completed,
            current_stage: Some(ColabWaveStageV3::HardingR128SentinelGate),
            stage_checkpoints: Vec::new(),
            shot_checkpoints: vec![cp1],
            artifacts: vec![
                ColabWaveV3ArtifactReceipt {
                    schema: COLAB_ARTIFACT_RECEIPT_SCHEMA_V3.into(),
                    job_id: manifest.job_id.clone(),
                    role: "story_shot_exr".into(),
                    filename: "shot_01_001.exr".into(),
                    bytes: exr1.len() as u64,
                    blake3: Some(exr1_b3),
                    sha256: exr1_s256,
                    scene_index: Some(1),
                    shot_index: Some(1),
                    verified_at_epoch_s: None,
                    local_path: None,
                },
                ColabWaveV3ArtifactReceipt {
                    schema: COLAB_ARTIFACT_RECEIPT_SCHEMA_V3.into(),
                    job_id: manifest.job_id.clone(),
                    role: "story_shot_exr".into(),
                    filename: "shot_01_002.exr".into(),
                    bytes: exr2.len() as u64,
                    blake3: Some(exr2_b3),
                    sha256: exr2_s256,
                    scene_index: Some(1),
                    shot_index: Some(2),
                    verified_at_epoch_s: None,
                    local_path: None,
                },
            ],
            resumed_shots: 1,
            synthesized_shots: 1,
            total_shots: 2,
            mechanical_gate: Some(ColabWaveV3MechanicalGate {
                gate_id: "gate_story_v3".into(),
                passed: true,
                prolog_sentinel_42mib_zero_heap_verified: true,
                peak_sentinel_arena_bytes: 10 * 1024 * 1024,
                harding_max_flash_hz: 1.5,
                ebu_r128_integrated_lufs: -23.0,
                sanctuary_zero_taint_verified: true,
                webgl2_texture_units_used: Some(11),
                whole_file_crc32c_verified: true,
                nvml_measured_joules: Some(980.0),
            }),
            error: None,
            updated_at_epoch_s: now_epoch_secs(),
        };
        fs::write(
            completed_dir.join("receipt.json"),
            serde_json::to_vec_pretty(&final_status).unwrap(),
        )
        .unwrap();

        let dq_client = ColabWaveV3Client::drive_queue_only(drive_root.path()).expect("dq client");
        let poll3 = dq_client
            .poll_drive_queue_receipt(drive_root.path(), &manifest.job_id)
            .expect("poll completed");
        assert_eq!(poll3.queue_state, DriveQueueJobState::Completed);
        let status3 = poll3.status.expect("completed status");

        let collected = dq_client
            .collect_drive_queue_artifacts(drive_root.path(), &status3, dest_dir.path())
            .expect("collect verified artifacts");
        assert_eq!(collected.len(), 2);
        assert!(dest_dir.path().join("shot_01_001.exr").is_file());
        assert!(dest_dir.path().join("shot_01_002.exr").is_file());

        // Tamper completed artifact on disk -> fail closed on BLAKE3 mismatch
        let mut tampered = exr2;
        tampered[0] ^= 0xAA;
        fs::write(completed_dir.join("shot_01_002.exr"), &tampered).unwrap();
        let fail_dir = TempDirGuard::new("colab-v3-dq-fail");
        let tamper_err = dq_client
            .collect_drive_queue_artifacts(drive_root.path(), &status3, fail_dir.path())
            .expect_err("tampered Drive artifact must fail BLAKE3 verification");
        assert!(matches!(
            tamper_err,
            ColabV3ClientError::Blake3DigestMismatch { .. }
        ));
    }

    #[test]
    fn ebu_r128_gate_checkpoint_model_sha256_and_optional_blake3_receipt() {
        let mut gate = ColabWaveV3MechanicalGate {
            gate_id: "gate_story_v3".into(),
            passed: true,
            prolog_sentinel_42mib_zero_heap_verified: true,
            peak_sentinel_arena_bytes: 8 * 1024 * 1024,
            harding_max_flash_hz: 1.8,
            ebu_r128_integrated_lufs: -23.0,
            sanctuary_zero_taint_verified: true,
            webgl2_texture_units_used: Some(10),
            whole_file_crc32c_verified: true,
            nvml_measured_joules: Some(120.0),
        };
        assert!(gate.verify_pass().is_ok());

        for ok_lufs in [-24.0, -23.0, -22.0] {
            gate.ebu_r128_integrated_lufs = ok_lufs;
            assert!(gate.verify_pass().is_ok(), "LUFS {ok_lufs} should pass");
        }
        for bad_lufs in [-24.1, -21.9, f64::NAN, f64::NEG_INFINITY, f64::INFINITY] {
            gate.ebu_r128_integrated_lufs = bad_lufs;
            assert!(
                matches!(
                    gate.verify_pass(),
                    Err(ColabV3ClientError::ConsentOrSafetyRejected(_))
                ),
                "LUFS {bad_lufs} must fail closed"
            );
        }

        let exr = render_analytical_sphere_exr(1, 1);
        let mut cp = ShotCheckpointV3 {
            schema: COLAB_SHOT_CHECKPOINT_SCHEMA_V3.into(),
            job_id: "story-v3-cp-check".into(),
            routine: ColabV3Routine::LinearVideoDiffusionShotWave,
            scene_index: 1,
            shot_index: 1,
            duration_flicks: COLAB_V3_FLICKS_PER_SECOND,
            guide_blake3: compute_blake3_hex(&exr),
            model_id: "wan2_2_i2v_14b".into(),
            model_sha256: compute_sha256_hex(b"wan2_2_i2v_14b"),
            stage: ColabWaveStageV3::VideoCgShotSynthesis,
            artifact_filename: "shot_01_001.exr".into(),
            artifact_blake3: compute_blake3_hex(&exr),
            artifact_sha256: Some(compute_sha256_hex(&exr)),
            artifact_bytes: exr.len() as u64,
            status: ShotCheckpointState::Completed,
            completed_at_epoch_s: now_epoch_secs(),
            nvml_measured_joules: None,
        };
        assert!(cp.validate("story-v3-cp-check").is_ok());
        for bad_model_sha in [
            "".to_owned(),
            "etalon-render-native".to_owned(),
            "0".repeat(64),
            "deadbeef".repeat(8),
            "55aa00412301a14bcdef0123456789abcdef0123456789abcdef012345678901".to_owned(),
        ] {
            cp.model_sha256 = bad_model_sha.clone();
            assert!(
                matches!(
                    cp.validate("story-v3-cp-check"),
                    Err(ColabV3ClientError::InvalidDigest(_))
                ),
                "placeholder model_sha256 `{bad_model_sha}` must fail closed"
            );
        }

        // Python worker interop: artifact receipt with `blake3: null` and valid `sha256`
        let py_json = json!({
            "role": "story_wave_v3_artifact",
            "filename": "shot_01_001.exr",
            "sha256": compute_sha256_hex(&exr),
            "blake3": null,
            "bytes": exr.len()
        });
        let receipt: ColabWaveV3ArtifactReceipt =
            serde_json::from_value(py_json).expect("deserialize receipt with blake3=null");
        assert!(receipt.blake3.is_none());
        assert!(receipt
            .validate("story-v3-cp-check", COLAB_V3_MAX_ARTIFACT_BYTES)
            .is_ok());
        let verified = verify_and_optionally_persist_artifact(
            &receipt,
            "story-v3-cp-check",
            exr.clone(),
            None,
        )
        .expect("sha256-only receipt verifies cleanly");
        assert_eq!(verified.computed_sha256, receipt.sha256);

        let mut bad_exr = exr;
        bad_exr[0] ^= 0x55;
        assert!(matches!(
            verify_and_optionally_persist_artifact(&receipt, "story-v3-cp-check", bad_exr, None),
            Err(ColabV3ClientError::Sha256DigestMismatch { .. })
        ));
    }
}
