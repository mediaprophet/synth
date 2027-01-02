// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Hierarchical `Mission -> Scene -> Asset -> ProductionObjective` DAG model,
//! `O(V+E)` Kahn topological cycle detector, integer-bps rollup, and
//! `yaml-ld-q42` v2 loader/inspector.

use serde::de::{self, Deserializer};
use serde::{Deserialize, Serialize};
use serde_yaml::Value;

use crate::types::{ComplexityTier, GamError, ProductionStage};

mod validate;
pub use validate::{
    compute_rollup_completion_bps, is_seal_ready, topological_order_objectives, validate_mission,
};

/// Maximum permitted `.q42` Prolog Sentinel arena size (42 MiB).
pub const Q42_SENTINEL_MAX_BYTES: u64 = 42 * 1024 * 1024;

/// Maximum permitted raymarch step bound before optimisation violation.
pub const MAX_RAYMARCH_STEPS_BOUND: u32 = 32;

fn default_true() -> bool {
    true
}

fn default_complexity_tier() -> ComplexityTier {
    ComplexityTier::TierMStandard
}

fn de_production_stage<'de, D>(deserializer: D) -> Result<ProductionStage, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = String::deserialize(deserializer)?;
    match raw.as_str() {
        "Discover" | "STAGE-1:DISCOVER" | "Stage1Discover" => Ok(ProductionStage::Discover),
        "TargetArt" | "STAGE-2:SPECIFY" | "Stage2Specify" | "STAGE-2:TARGET-ART" => {
            Ok(ProductionStage::TargetArt)
        }
        "Plan" | "STAGE-3:PLAN" | "Stage3Plan" => Ok(ProductionStage::Plan),
        "Author" | "STAGE-4:CRAFT" | "Stage4Craft" | "STAGE-4:AUTHOR" => {
            Ok(ProductionStage::Author)
        }
        "Verify" | "STAGE-5:SUBSTANTIATE" | "Stage5Substantiate" | "STAGE-5:VERIFY" => {
            Ok(ProductionStage::Verify)
        }
        "Actuate" | "STAGE-6:ACTUATE" | "Stage6Actuate" => Ok(ProductionStage::Actuate),
        "Accept" | "STAGE-7:ACCEPT" | "Stage7Accept" => Ok(ProductionStage::Accept),
        "Optimise" | "STAGE-8:DERIVE" | "Stage8Derive" | "STAGE-8:OPTIMISE" => {
            Ok(ProductionStage::Optimise)
        }
        "SealStream" | "STAGE-9:SEAL-STREAM" | "Stage9SealStream" => {
            Ok(ProductionStage::SealStream)
        }
        other => Err(de::Error::custom(format!("unknown ProductionStage '{other}'"))),
    }
}

fn de_complexity_tier<'de, D>(deserializer: D) -> Result<ComplexityTier, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = String::deserialize(deserializer)?;
    match raw.as_str() {
        "TierSMicro" | "TierS_Micro" => Ok(ComplexityTier::TierSMicro),
        "TierMStandard" | "TierM_Standard" => Ok(ComplexityTier::TierMStandard),
        "TierLHero" | "TierL_Hero" => Ok(ComplexityTier::TierLHero),
        "TierXLChronicle" | "TierXL_Chronicle" => Ok(ComplexityTier::TierXLChronicle),
        other => Err(de::Error::custom(format!("unknown ComplexityTier '{other}'"))),
    }
}

/// Immutable digest-bound reference view inside a [`TargetArtworkPack`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetArtworkView {
    pub label: String,
    #[serde(default)]
    pub file: String,
    pub sha256: String,
}

/// Locked look-development and orthographic target artwork baseline (`STAGE-2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetArtworkPack {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub pack_uri: String,
    #[serde(default, alias = "pack_sha256", alias = "digest_sha256")]
    pub sha256: Option<String>,
    #[serde(default)]
    pub views: Vec<TargetArtworkView>,
    #[serde(default)]
    pub oa_annotations: Vec<String>,
    #[serde(default)]
    pub steward_locked: bool,
}

/// Container, Sentinel, raymarch, frame-time, and PSE safety budgets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptimisationProfile {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default, alias = "quality_profile")]
    pub container_profile: String,
    #[serde(default)]
    pub max_ring_bytes: u64,
    #[serde(default)]
    pub max_aggregate_bytes: u64,
    #[serde(default)]
    pub max_package_bytes: u64,
    #[serde(default, alias = "max_raymarch_steps")]
    pub raymarch_max_steps_lt: u32,
    #[serde(default)]
    pub q42_sentinel_max_bytes: u64,
    #[serde(default)]
    pub q42_sentinel_heap_allocs: u64,
    #[serde(default)]
    pub page_aligned_4096: bool,
    #[serde(default)]
    pub max_range_read_hydration_bps: u64,
    #[serde(default, alias = "p95_frame_time_us")]
    pub frame_time_p95_us_target: u64,
    #[serde(default)]
    pub dual_backend_parity_bps_min: u64,
    #[serde(default)]
    pub harding_pse_max_flash_milli_hz: u64,
}

/// Scorable leaf objective bound to a canonical `qprod:*` lifecycle stage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductionObjective {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(deserialize_with = "de_production_stage")]
    pub stage: ProductionStage,
    pub weight_bps: u64,
    pub base_points: u128,
    #[serde(default = "default_true", alias = "mandatory")]
    pub is_mandatory: bool,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default = "default_complexity_tier", deserialize_with = "de_complexity_tier")]
    pub complexity_tier: ComplexityTier,
    #[serde(default)]
    pub completion_bps: u64,
    #[serde(default)]
    pub verified: bool,
}

/// Asset node (`CharacterizedForm` / `EngineeredTwin`) containing objectives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub weight_bps: u64,
    #[serde(default = "default_true", alias = "mandatory")]
    pub is_mandatory: bool,
    #[serde(default = "default_complexity_tier", deserialize_with = "de_complexity_tier")]
    pub complexity_tier: ComplexityTier,
    #[serde(default, alias = "target_artwork_pack")]
    pub target_artwork: Option<TargetArtworkPack>,
    #[serde(default)]
    pub objectives: Vec<ProductionObjective>,
}

/// Scene node (`Chronicle` / `CharacterizedPlace` / `Weave`) owning objectives and assets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scene {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub subject_kind: String,
    #[serde(default)]
    pub weight_bps: u64,
    #[serde(default = "default_true", alias = "mandatory")]
    pub is_mandatory: bool,
    #[serde(default, alias = "target_artwork_pack")]
    pub target_artwork: Option<TargetArtworkPack>,
    #[serde(default)]
    pub objectives: Vec<ProductionObjective>,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

/// Top-level Mission DAG persisted in `yaml-ld-q42/v2` manifests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mission {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub creator: String,
    #[serde(default)]
    pub steward_did: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub archetype: String,
    #[serde(default)]
    pub quality_profile: String,
    #[serde(default = "default_complexity_tier", deserialize_with = "de_complexity_tier")]
    pub complexity_tier: ComplexityTier,
    #[serde(default, alias = "target_artwork_pack")]
    pub target_artwork: Option<TargetArtworkPack>,
    #[serde(default)]
    pub optimisation_profile: Option<OptimisationProfile>,
    #[serde(default)]
    pub objectives: Vec<ProductionObjective>,
    #[serde(default)]
    pub scenes: Vec<Scene>,
}

/// Permissive `yaml-ld-q42` metadata header inspector returning the parsed root mapping.
pub fn inspect_q42_yaml_header(yaml_str: &str) -> Result<Value, GamError> {
    if yaml_str.trim().is_empty() {
        return Err(GamError::InvalidYaml("empty YAML input".to_owned()));
    }
    let value: Value =
        serde_yaml::from_str(yaml_str).map_err(|e| GamError::InvalidYaml(e.to_string()))?;
    if !matches!(value, Value::Mapping(_)) {
        return Err(GamError::InvalidYaml("expected top-level YAML mapping".to_owned()));
    }
    Ok(value)
}

/// Load and validate a [`Mission`] from either a flat YAML document or a
/// `yaml-ld-q42/v2` mission envelope (`mission:` block with sibling `scenes:`,
/// `objectives:`, `optimisation_profile:`, and `target_artwork_pack:`).
pub fn load_mission_yaml(yaml_str: &str) -> Result<Mission, GamError> {
    let Value::Mapping(mut root) = inspect_q42_yaml_header(yaml_str)? else {
        return Err(GamError::InvalidYaml("expected top-level YAML mapping".to_owned()));
    };

    let target = if let Some(nested) = root.remove("mission") {
        let Value::Mapping(mut m) = nested else {
            return Err(GamError::InvalidYaml(
                "top-level 'mission' field must be a YAML mapping".to_owned(),
            ));
        };
        let has_ta = m.contains_key("target_artwork") || m.contains_key("target_artwork_pack");
        for key in [
            "scenes",
            "objectives",
            "optimisation_profile",
            "target_artwork",
            "target_artwork_pack",
        ] {
            if has_ta && (key == "target_artwork" || key == "target_artwork_pack") {
                continue;
            }
            if let Some(v) = root.remove(key) {
                m.entry(Value::String(key.to_owned())).or_insert(v);
            }
        }
        Value::Mapping(m)
    } else {
        Value::Mapping(root)
    };

    let mission: Mission =
        serde_yaml::from_value(target).map_err(|e| GamError::InvalidYaml(e.to_string()))?;
    validate_mission(&mission)?;
    Ok(mission)
}

#[cfg(test)]
mod tests;
