// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    COLAB_V3_CANONICAL_ROUTINES, ROUTINE_CG_3D_SCENE_PATH_TRACE_WAVE,
    ROUTINE_HYBRID_PLATE_AND_CG_COMPOSITE_WAVE, ROUTINE_LINEAR_VIDEO_DIFFUSION_SHOT_WAVE,
    ROUTINE_NARRATIVE_STORYBOARD_AND_GUIDE_WAVE, ROUTINE_SONIC_DIALOGUE_FOLEY_SCORE_WAVE,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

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
