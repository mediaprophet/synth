// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::cache::Blake3ShotCache;
use crate::providers::scrubber::ExplicitExternalDisclosureOverride;
use crate::providers::{BurstShotSpec, PromotedShotArtifact};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AdapterCapabilities {
    pub provider_id: String,
    pub is_external_egress: bool,
    pub supports_depth_z: bool,
    pub supports_normal_octa: bool,
    pub supports_optical_flow: bool,
    pub supports_pose_mask: bool,
    pub supports_cryptomatte: bool,
    pub supports_beauty_proxy: bool,
    pub supports_openexr_response: bool,
    pub max_resolution: (u32, u32),
    pub max_frames_per_burst: usize,
    pub supports_seed_determinism: bool,
    pub rate_aud_per_second: f64,
    pub rate_colab_cu_per_second: f64,
}

impl AdapterCapabilities {
    pub fn full_aov6_provider(
        provider_id: impl Into<String>,
        is_external_egress: bool,
        rate_aud_per_second: f64,
        rate_colab_cu_per_second: f64,
    ) -> Self {
        Self {
            provider_id: provider_id.into(),
            is_external_egress,
            supports_depth_z: true,
            supports_normal_octa: true,
            supports_optical_flow: true,
            supports_pose_mask: true,
            supports_cryptomatte: true,
            supports_beauty_proxy: true,
            supports_openexr_response: true,
            max_resolution: (4096, 4096),
            max_frames_per_burst: 240,
            supports_seed_determinism: true,
            rate_aud_per_second,
            rate_colab_cu_per_second,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderLicenseRegime {
    LocalSanctuaryInalienable,
    PermissiveCommonsPaydown,
    CommercialBurstZeroRetention,
    CloudColabWorkspaceIsolated,
}

impl ProviderLicenseRegime {
    pub const fn spdx_or_policy_id(&self) -> &'static str {
        match self {
            Self::LocalSanctuaryInalienable => "SPC-SANCTUARY-LOCAL-1.0",
            Self::PermissiveCommonsPaydown => "PC-PAYDOWN-1.0",
            Self::CommercialBurstZeroRetention => "COMMERCIAL-API-ZERO-RETENTION",
            Self::CloudColabWorkspaceIsolated => "COLAB-WORKSPACE-ISOLATED",
        }
    }

    pub const fn allows_external_training_on_payload(&self) -> bool {
        false
    }

    pub const fn preserves_author_moral_rights(&self) -> bool {
        true
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CostQuote {
    CachedBlake3Hit {
        estimated_aud: f64,
        cache_path: PathBuf,
    },
    MeteredBurstQuote {
        total_duration_seconds: f64,
        estimated_aud: f64,
        estimated_colab_cu: f64,
        degradation_policy: ConditioningDegradationPolicy,
    },
}

impl CostQuote {
    pub fn estimated_aud(&self) -> f64 {
        match self {
            Self::CachedBlake3Hit { estimated_aud, .. } => *estimated_aud,
            Self::MeteredBurstQuote { estimated_aud, .. } => *estimated_aud,
        }
    }

    pub fn estimated_colab_cu(&self) -> f64 {
        match self {
            Self::CachedBlake3Hit { .. } => 0.0,
            Self::MeteredBurstQuote {
                estimated_colab_cu, ..
            } => *estimated_colab_cu,
        }
    }

    pub fn is_cached_hit(&self) -> bool {
        matches!(self, Self::CachedBlake3Hit { .. })
    }

    pub const fn cache_tag(&self) -> &'static str {
        match self {
            Self::CachedBlake3Hit { .. } => "CACHED_BLAKE3_HIT",
            Self::MeteredBurstQuote { .. } => "METERED_BURST",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConditioningImagePayload {
    pub role: String,
    pub media_type: String,
    pub label: String,
    pub bytes: Vec<u8>,
}

pub struct BurstDispatchRequest<'a> {
    pub shot: &'a BurstShotSpec,
    pub prompt: &'a str,
    pub conditioning_images: &'a [ConditioningImagePayload],
    pub available_conditioning: ConditioningInputsAvailability,
    pub disclosure_override: Option<&'a ExplicitExternalDisclosureOverride>,
    pub renders_dir: &'a Path,
    pub quarantine_dir: &'a Path,
    pub max_budget_aud: f64,
    pub max_colab_cu: f64,
    pub fps: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BurstDispatchResult {
    pub shot_id: String,
    pub provider_id: String,
    pub status_tag: String,
    pub cost_quote: CostQuote,
    pub promoted_artifact: PromotedShotArtifact,
    pub scrub_audit_blake3: Option<String>,
    pub disclosure_audit_blake3: Option<String>,
    pub degradation_policy: ConditioningDegradationPolicy,
    pub network_requests_made: usize,
}

pub trait ExternalBurstAdapter {
    fn capabilities(&self) -> AdapterCapabilities;
    fn license_regime(&self) -> ProviderLicenseRegime;
    fn estimate_cost(
        &self,
        shot: &BurstShotSpec,
        cache: Option<&Blake3ShotCache>,
        available_inputs: &ConditioningInputsAvailability,
    ) -> Result<CostQuote, String>;
    fn dispatch_burst(&self, req: &BurstDispatchRequest<'_>) -> Result<BurstDispatchResult, String>;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditioningInputsAvailability {
    pub has_depth_z: bool,
    pub has_normal_octa: bool,
    pub has_optical_flow: bool,
    pub has_pose_mask: bool,
    pub has_beauty_proxy: bool,
    pub has_cryptomatte: bool,
}

impl ConditioningInputsAvailability {
    pub fn full_previs() -> Self {
        Self {
            has_depth_z: true,
            has_normal_octa: true,
            has_optical_flow: true,
            has_pose_mask: true,
            has_beauty_proxy: true,
            has_cryptomatte: true,
        }
    }

    pub fn from_exr_channels(channels: &[String]) -> Self {
        let has = |name: &str| channels.iter().any(|c| c == name);
        Self {
            has_depth_z: has("DepthZ"),
            has_normal_octa: has("NormalOctX") && has("NormalOctY"),
            has_optical_flow: has("MotionX") && has("MotionY"),
            has_pose_mask: has("PoseMask"),
            has_beauty_proxy: has("R") && has("G") && has("B"),
            has_cryptomatte: has("CryptoAsset"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConditioningFidelityTier {
    FullAovLock,
    ReducedGeometricControl,
    MotionUnconstrained,
    PoseUnconstrained,
    BeautyOnlyFallback,
    BlockedInsufficientGuides,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpatialLockMode {
    DepthAndNormalLocked,
    DepthOnlyGuided,
    NormalOnlyGuided,
    UnconstrainedPromptOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TemporalConsistencyMode {
    OpticalFlowWarpGuided,
    KeyframeCrossAttentionOnly,
    LocalOklabReharmonizeRequired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PoseLockMode {
    SkeletonAndMaskLocked,
    DepthSilhouetteProxy,
    UnconstrainedPose,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConditioningDegradationPolicy {
    pub fidelity_tier: ConditioningFidelityTier,
    pub active_channels: Vec<String>,
    pub dropped_channels: Vec<String>,
    pub estimated_fidelity_score: f32,
    pub spatial_lock_mode: SpatialLockMode,
    pub temporal_consistency_mode: TemporalConsistencyMode,
    pub pose_lock_mode: PoseLockMode,
    pub requires_extra_local_qc_oklab_pass: bool,
    pub allow_dispatch_without_explicit_ack: bool,
    pub remediation_notes: Vec<String>,
}

pub struct ConditioningDegradationMatrix;

impl ConditioningDegradationMatrix {
    pub fn evaluate(
        capabilities: &AdapterCapabilities,
        available: &ConditioningInputsAvailability,
    ) -> ConditioningDegradationPolicy {
        let depth_active = capabilities.supports_depth_z && available.has_depth_z;
        let normal_active = capabilities.supports_normal_octa && available.has_normal_octa;
        let flow_active = capabilities.supports_optical_flow && available.has_optical_flow;
        let pose_active = capabilities.supports_pose_mask && available.has_pose_mask;
        let beauty_active = capabilities.supports_beauty_proxy && available.has_beauty_proxy;
        let crypto_active = capabilities.supports_cryptomatte && available.has_cryptomatte;

        let mut active_channels = Vec::new();
        let mut dropped_channels = Vec::new();
        let mut remediation_notes = Vec::new();
        let mut score = 0.0f32;

        if depth_active {
            active_channels.push("DepthZ".to_string());
            score += 0.30;
        } else {
            dropped_channels.push("DepthZ".to_string());
            remediation_notes.push(
                "DepthZ missing or unsupported by provider: falling back from metric z-lock; enforce local Oklab + depth-proxy review."
                    .to_string(),
            );
        }

        if flow_active {
            active_channels.push("OpticalFlow".to_string());
            score += 0.25;
        } else {
            dropped_channels.push("OpticalFlow".to_string());
            remediation_notes.push(
                "OpticalFlow missing or unsupported: temporal warp guidance degraded; tighten ITU-R BT.1702 Harding flicker margin and STU-21 Oklab continuity."
                    .to_string(),
            );
        }

        if pose_active {
            active_channels.push("PoseMask".to_string());
            score += 0.20;
        } else {
            dropped_channels.push("PoseMask".to_string());
            remediation_notes.push(
                "PoseMask missing or unsupported: articulated blocking falls back to depth silhouette or prompt choreography."
                    .to_string(),
            );
        }

        if normal_active {
            active_channels.push("NormalOcta".to_string());
            score += 0.15;
        } else {
            dropped_channels.push("NormalOcta".to_string());
            remediation_notes.push(
                "NormalOcta missing or unsupported: surface micro-orientation lock unavailable."
                    .to_string(),
            );
        }

        if beauty_active {
            active_channels.push("BeautyProxy".to_string());
            score += 0.10;
        } else {
            dropped_channels.push("BeautyProxy".to_string());
            remediation_notes.push(
                "BeautyProxy missing or unsupported: seed color/lighting reference relies purely on prompt tokens."
                    .to_string(),
            );
        }

        if crypto_active {
            active_channels.push("Cryptomatte".to_string());
        } else {
            dropped_channels.push("Cryptomatte".to_string());
        }

        let spatial_lock_mode = match (depth_active, normal_active) {
            (true, true) => SpatialLockMode::DepthAndNormalLocked,
            (true, false) => SpatialLockMode::DepthOnlyGuided,
            (false, true) => SpatialLockMode::NormalOnlyGuided,
            (false, false) => SpatialLockMode::UnconstrainedPromptOnly,
        };

        let temporal_consistency_mode = if flow_active {
            TemporalConsistencyMode::OpticalFlowWarpGuided
        } else if depth_active || beauty_active {
            TemporalConsistencyMode::LocalOklabReharmonizeRequired
        } else {
            TemporalConsistencyMode::KeyframeCrossAttentionOnly
        };

        let pose_lock_mode = if pose_active {
            PoseLockMode::SkeletonAndMaskLocked
        } else if depth_active {
            PoseLockMode::DepthSilhouetteProxy
        } else {
            PoseLockMode::UnconstrainedPose
        };

        let fidelity_tier = if depth_active && flow_active && pose_active && normal_active {
            ConditioningFidelityTier::FullAovLock
        } else if !depth_active && !flow_active && !pose_active && !beauty_active {
            ConditioningFidelityTier::BlockedInsufficientGuides
        } else if !depth_active && !flow_active && !pose_active {
            ConditioningFidelityTier::BeautyOnlyFallback
        } else if !depth_active {
            ConditioningFidelityTier::ReducedGeometricControl
        } else if !flow_active {
            ConditioningFidelityTier::MotionUnconstrained
        } else {
            ConditioningFidelityTier::PoseUnconstrained
        };

        let requires_extra_local_qc_oklab_pass = !depth_active || !flow_active;
        let allow_dispatch_without_explicit_ack = depth_active || pose_active || flow_active;

        ConditioningDegradationPolicy {
            fidelity_tier,
            active_channels,
            dropped_channels,
            estimated_fidelity_score: (score * 1000.0).round() / 1000.0,
            spatial_lock_mode,
            temporal_consistency_mode,
            pose_lock_mode,
            requires_extra_local_qc_oklab_pass,
            allow_dispatch_without_explicit_ack,
            remediation_notes,
        }
    }
}
