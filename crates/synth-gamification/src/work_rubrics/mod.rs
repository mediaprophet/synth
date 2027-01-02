// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Cross-domain work assessment rubrics (`synthg:WorkAssessmentProfile`),
//! 6 universal meta-dimensions, 11 canonical work profiles, non-negotiable
//! ethics/provenance weight floors, hard ethics fail-closed gating, and
//! deterministic hybrid profile blending (Doc 14).
//! Zero floating-point arithmetic is permitted in any rubric path.

mod eval;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::types::{sha256_hex, GamError, MetaDimensionId, OriginalityPolarity, WorkProfileId, BPS_ONE};

pub use eval::{
    compute_hybrid_work_profile_bps, compute_work_profile_composite_bps,
    validate_work_profile, validate_work_profile_blend,
};

/// Minimum permitted weight for `EthicsAndRightsCompliance` (`5.00%`).
pub const MIN_ETHICS_WEIGHT_BPS: u64 = 500;

/// Minimum permitted weight for `ProvenanceAndAttribution` (`5.00%`).
pub const MIN_PROVENANCE_WEIGHT_BPS: u64 = 500;

/// Default primary weight in a two-profile hybrid blend (`70.00%`).
pub const DEFAULT_HYBRID_PRIMARY_WEIGHT_BPS: u64 = 7_000;

/// Default secondary weight in a two-profile hybrid blend (`30.00%`).
pub const DEFAULT_HYBRID_SECONDARY_WEIGHT_BPS: u64 = 3_000;

const PROFILE_DOMAIN_TAG: &[u8] = b"synthg:WorkAssessmentProfile:v1\0";

/// Canonical ordered list of all 6 universal meta-dimensions (Doc 14 §1).
pub const ALL_META_DIMENSIONS: [MetaDimensionId; 6] = [
    MetaDimensionId::StructuralIntegrity,
    MetaDimensionId::FidelityAndAccuracy,
    MetaDimensionId::OriginalityVsSynthesis,
    MetaDimensionId::ProvenanceAndAttribution,
    MetaDimensionId::UsabilityAndInteroperability,
    MetaDimensionId::EthicsAndRightsCompliance,
];

/// Canonical ordered list of all 11 work assessment profiles (Doc 14 §2).
pub const ALL_WORK_PROFILES: [WorkProfileId; 11] = [
    WorkProfileId::LiteraryBook,
    WorkProfileId::MonographNonFiction,
    WorkProfileId::VisualFineArt,
    WorkProfileId::Spatial3DModel,
    WorkProfileId::EncyclopediaReference,
    WorkProfileId::ScientificPaper,
    WorkProfileId::InteractiveQapSoftware,
    WorkProfileId::MusicalSpatialAudioWork,
    WorkProfileId::FilmAnimationChronicle,
    WorkProfileId::DatasetOntologyCorpus,
    WorkProfileId::EngineeringCadDfmSimulation,
];

/// Provenance of a scored meta-dimension (Doc 14 §4.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EvaluationSource {
    AutomatedProbe,
    HumanRubric,
    HybridBlended,
}

/// Exact integer-bps weight specification for one cross-domain work profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkAssessmentProfile {
    pub profile_id: WorkProfileId,
    pub originality_polarity: OriginalityPolarity,
    pub weights_bps: BTreeMap<MetaDimensionId, u64>,
}

impl WorkAssessmentProfile {
    /// Look up the configured weight for `dim` in basis points.
    pub fn weight_for(&self, dim: MetaDimensionId) -> Option<u64> {
        self.weights_bps.get(&dim).copied()
    }

    /// Return a copy of this profile with an explicit [`OriginalityPolarity`]
    /// override (for example, `FidelityLocked` for a digital twin or specimen).
    pub fn with_polarity(mut self, polarity: OriginalityPolarity) -> Self {
        self.originality_polarity = polarity;
        self
    }

    /// Return a copy of this profile with validated custom dimension weights.
    pub fn with_weights(
        mut self,
        weights_bps: BTreeMap<MetaDimensionId, u64>,
    ) -> Result<Self, GamError> {
        self.weights_bps = weights_bps;
        validate_work_profile(&self)?;
        Ok(self)
    }

    /// Validate completeness, exact `10_000 bps` sum, and non-negotiable floors.
    pub fn validate(&self) -> Result<u64, GamError> {
        validate_work_profile(self)
    }

    /// Compute the deterministic lowercase SHA-256 hex digest locking this profile.
    pub fn digest_sha256(&self) -> Result<String, GamError> {
        validate_work_profile(self)?;
        let mut buf = Vec::with_capacity(256);
        buf.extend_from_slice(PROFILE_DOMAIN_TAG);
        push_len_str(&mut buf, &format!("{:?}", self.profile_id));
        push_len_str(&mut buf, &format!("{:?}", self.originality_polarity));
        for dim in ALL_META_DIMENSIONS {
            push_len_str(&mut buf, &format!("{dim:?}"));
            buf.extend_from_slice(&self.weights_bps[&dim].to_be_bytes());
        }
        Ok(sha256_hex(&buf))
    }
}

/// Deterministic score for one of the 6 universal meta-dimensions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetaDimensionScore {
    pub dimension: MetaDimensionId,
    pub score_bps: u64,
    pub evaluation_source: EvaluationSource,
    #[serde(default)]
    pub automated_score_bps: Option<u64>,
    #[serde(default)]
    pub human_rubric_score_bps: Option<u64>,
    #[serde(default)]
    pub notes: Vec<String>,
}

impl MetaDimensionScore {
    /// Construct a concise meta-dimension score with source-consistent subfields.
    pub fn new(
        dimension: MetaDimensionId,
        score_bps: u64,
        evaluation_source: EvaluationSource,
    ) -> Self {
        let (automated_score_bps, human_rubric_score_bps) = match evaluation_source {
            EvaluationSource::AutomatedProbe => (Some(score_bps), None),
            EvaluationSource::HumanRubric => (None, Some(score_bps)),
            EvaluationSource::HybridBlended => (Some(score_bps), Some(score_bps)),
        };
        Self {
            dimension,
            score_bps,
            evaluation_source,
            automated_score_bps,
            human_rubric_score_bps,
            notes: Vec::new(),
        }
    }
}

/// Deterministic evaluation outcome for a single [`WorkAssessmentProfile`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkRubricEvaluation {
    pub profile_id: WorkProfileId,
    pub originality_polarity: OriginalityPolarity,
    pub weight_sum_bps: u64,
    pub composite_bps: u64,
    pub work_rubric_bottleneck_bps: u64,
    pub bottleneck_dimension: MetaDimensionId,
    pub ethics_hard_floor_passed: bool,
    pub ready_for_sign_off: bool,
    pub citation_entailment_required: bool,
    pub dimension_scores: Vec<MetaDimensionScore>,
}

/// Weighted member of a hybrid multi-profile rubric blend (Doc 14 §4.1–§4.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkProfileBlendEntry {
    pub profile: WorkAssessmentProfile,
    pub profile_weight_bps: u64,
}

/// Primary plus zero or more secondary work profiles whose weights sum to `10_000 bps`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkProfileBlend {
    pub primary: WorkProfileBlendEntry,
    #[serde(default)]
    pub secondaries: Vec<WorkProfileBlendEntry>,
}

impl WorkProfileBlend {
    /// Create a single-profile blend weighted at `10_000 bps`.
    pub fn single(profile: WorkAssessmentProfile) -> Result<Self, GamError> {
        validate_work_profile(&profile)?;
        Ok(Self {
            primary: WorkProfileBlendEntry {
                profile,
                profile_weight_bps: BPS_ONE,
            },
            secondaries: Vec::new(),
        })
    }

    /// Create a two-profile blend using explicit weights summing to `10_000 bps`.
    pub fn pair(
        primary_profile: WorkAssessmentProfile,
        primary_weight_bps: u64,
        secondary_profile: WorkAssessmentProfile,
        secondary_weight_bps: u64,
    ) -> Result<Self, GamError> {
        let blend = Self {
            primary: WorkProfileBlendEntry {
                profile: primary_profile,
                profile_weight_bps: primary_weight_bps,
            },
            secondaries: vec![WorkProfileBlendEntry {
                profile: secondary_profile,
                profile_weight_bps: secondary_weight_bps,
            }],
        };
        validate_work_profile_blend(&blend)?;
        Ok(blend)
    }

    /// Validate all member profiles, uniqueness, positive weights, and exact `10_000 bps` sum.
    pub fn validate(&self) -> Result<u64, GamError> {
        validate_work_profile_blend(self)
    }
}

/// Aggregated deterministic evaluation across a [`WorkProfileBlend`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HybridWorkRubricEvaluation {
    pub primary: WorkRubricEvaluation,
    pub secondaries: Vec<WorkRubricEvaluation>,
    pub profile_weight_sum_bps: u64,
    pub hybrid_composite_bps: u64,
    pub work_rubric_bottleneck_bps: u64,
    pub bottleneck_profile: WorkProfileId,
    pub bottleneck_dimension: MetaDimensionId,
    pub ethics_hard_floor_passed: bool,
    pub ready_for_sign_off: bool,
    pub profile_composites: Vec<(WorkProfileId, u64, u64)>,
}

fn build_weights(
    structural: u64,
    fidelity: u64,
    originality: u64,
    provenance: u64,
    usability: u64,
    ethics: u64,
) -> BTreeMap<MetaDimensionId, u64> {
    BTreeMap::from([
        (MetaDimensionId::StructuralIntegrity, structural),
        (MetaDimensionId::FidelityAndAccuracy, fidelity),
        (MetaDimensionId::OriginalityVsSynthesis, originality),
        (MetaDimensionId::ProvenanceAndAttribution, provenance),
        (MetaDimensionId::UsabilityAndInteroperability, usability),
        (MetaDimensionId::EthicsAndRightsCompliance, ethics),
    ])
}

/// Return `true` when `id` requires Doc 14 §4.2 anti-citation-stuffing
/// Breaker entailment spot-checking (`EncyclopediaReference`, `ScientificPaper`).
pub const fn requires_citation_entailment_audit(id: WorkProfileId) -> bool {
    matches!(
        id,
        WorkProfileId::EncyclopediaReference | WorkProfileId::ScientificPaper
    )
}

/// Return the canonical default [`WorkAssessmentProfile`] for any of the 11
/// Doc 14 §2 profiles, with exact weights summing strictly to `10_000 bps`.
pub fn default_profile(id: WorkProfileId) -> WorkAssessmentProfile {
    let (polarity, weights) = match id {
        WorkProfileId::LiteraryBook => (
            OriginalityPolarity::OriginalVoicePreferred,
            build_weights(2_500, 1_500, 2_500, 1_000, 1_500, 1_000),
        ),
        WorkProfileId::MonographNonFiction => (
            OriginalityPolarity::OriginalVoicePreferred,
            build_weights(2_000, 2_500, 1_500, 2_000, 1_000, 1_000),
        ),
        WorkProfileId::VisualFineArt => (
            OriginalityPolarity::CreativeInnovationPreferred,
            build_weights(2_000, 1_500, 3_000, 1_500, 1_000, 1_000),
        ),
        WorkProfileId::Spatial3DModel => (
            OriginalityPolarity::CreativeInnovationPreferred,
            build_weights(2_500, 2_500, 1_000, 1_500, 1_500, 1_000),
        ),
        WorkProfileId::EncyclopediaReference => (
            OriginalityPolarity::NeutralSynthesisRequired,
            build_weights(1_500, 2_500, 1_000, 2_500, 1_500, 1_000),
        ),
        WorkProfileId::ScientificPaper => (
            OriginalityPolarity::NoveltyOrReplicationRequired,
            build_weights(2_000, 2_500, 1_500, 1_500, 1_500, 1_000),
        ),
        WorkProfileId::InteractiveQapSoftware => (
            OriginalityPolarity::SpecificationLocked,
            build_weights(2_500, 2_000, 1_000, 1_500, 2_000, 1_000),
        ),
        WorkProfileId::MusicalSpatialAudioWork => (
            OriginalityPolarity::CreativeInnovationPreferred,
            build_weights(2_000, 2_000, 2_500, 1_000, 1_500, 1_000),
        ),
        WorkProfileId::FilmAnimationChronicle => (
            OriginalityPolarity::OriginalVoicePreferred,
            build_weights(2_500, 2_000, 2_000, 1_000, 1_500, 1_000),
        ),
        WorkProfileId::DatasetOntologyCorpus => (
            OriginalityPolarity::NeutralSynthesisRequired,
            build_weights(2_500, 2_500, 500, 2_000, 1_500, 1_000),
        ),
        WorkProfileId::EngineeringCadDfmSimulation => (
            OriginalityPolarity::SpecificationLocked,
            build_weights(2_500, 3_000, 500, 1_500, 1_500, 1_000),
        ),
    };
    WorkAssessmentProfile {
        profile_id: id,
        originality_polarity: polarity,
        weights_bps: weights,
    }
}

fn push_len_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_be_bytes());
    out.extend_from_slice(s.as_bytes());
}
