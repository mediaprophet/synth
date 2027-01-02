// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Fractal `ProjectContract`, unified 3-layer post-"Done" `DeliveryScorecard`,
//! dual-persona human coaching views, `AttemptDeltaReport` comparison, and
//! canonical SHA-256 sealing (Doc 13 §3, Doc 14 §4).
//! Zero floating-point arithmetic is permitted in any scorecard path.

mod eval;
mod helpers;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_regressions;

use serde::{Deserialize, Serialize};

use crate::behavior_harness::BehavioralSimulationProofBundle;
use crate::capability_audit::{CapabilityMasteryGrade, CapabilityUtilizationReport};
use crate::guidance_card::VisualSimilarityVerdict;
use crate::scoring::ScoreBreakdown;
use crate::slashes::SlashEvent;
use crate::types::{
    check_point_unit_firewall, is_valid_sha256_hex, sha256_hex, ActorKind, ComplexityTier,
    GamError, UnitTag, BPS_ONE,
};
use crate::work_rubrics::{
    validate_work_profile_blend, HybridWorkRubricEvaluation, MetaDimensionScore, WorkProfileBlend,
};

pub use eval::{
    compute_attempt_delta, evaluate_delivery_scorecard, human_view_summary, verify_scorecard_seal,
};

/// Gold ceiling applied when capability mastery is `ProficientWellUtilized`.
pub const CAPABILITY_CAP_PROFICIENT_BPS: u64 = 12_500;

/// Bronze ceiling applied when capability mastery is below `ProficientWellUtilized`.
pub const CAPABILITY_CAP_BELOW_PROFICIENT_BPS: u64 = BPS_ONE;

pub(crate) const SCORECARD_DOMAIN_TAG: &[u8] = b"synthg:DeliveryScorecard:v1\0";
const CONTRACT_DOMAIN_TAG: &[u8] = b"synthg:ProjectContract:v1\0";

/// Six fractal deliverable scopes governed by one unified `ProjectContract` (Doc 13 §3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ProjectScope {
    SingleAsset,
    Scene,
    Mission,
    Publication,
    ApplicationQap,
    CorpusDataset,
}

/// Lifecycle verdicts for a post-"Done" [`DeliveryScorecard`] (Doc 13 §3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ScorecardVerdict {
    PendingRefereeScorecard,
    FailedReworkRequired,
    PassedPendingStewardSignOff,
    ApprovedSealed,
    DisputedRevisionRequested,
}

/// Status of an individual requirement line item on a [`DeliveryScorecard`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LineItemStatus {
    Pass,
    Warn,
    Fail,
    Waived,
}

impl LineItemStatus {
    /// Returns `true` only for `Pass`. Mandatory `Waived` items must be checked
    /// via [`ScorecardLineItem::satisfies_gate`] so Steward DID attestation is enforced.
    pub const fn is_gate_passing(self) -> bool {
        matches!(self, Self::Pass)
    }
}

/// Dual-persona rendering selector separating human coaching from AI operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ScorecardViewPersona {
    HumanCreatorView,
    AgentOpsView,
}

/// Five Doc 15 §3.3 capability mastery grades aligned with `capability_audit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CapabilityMasteryLevel {
    ExemplaryFullSynthMastery,
    ProficientWellUtilized,
    PartialUnderutilized,
    DeficientMisusedOrOmitted,
    BypassedDisqualified,
}

impl From<CapabilityMasteryGrade> for CapabilityMasteryLevel {
    fn from(grade: CapabilityMasteryGrade) -> Self {
        match grade {
            CapabilityMasteryGrade::Exemplary_FullSynthMastery => Self::ExemplaryFullSynthMastery,
            CapabilityMasteryGrade::Proficient_WellUtilized => Self::ProficientWellUtilized,
            CapabilityMasteryGrade::Partial_Underutilized => Self::PartialUnderutilized,
            CapabilityMasteryGrade::Deficient_MisusedOrOmitted => Self::DeficientMisusedOrOmitted,
            CapabilityMasteryGrade::Bypassed_Disqualified => Self::BypassedDisqualified,
        }
    }
}

impl CapabilityMasteryLevel {
    /// Quality-multiplier ceiling implied by this grade without double-multiplying.
    pub const fn quality_mult_cap_bps(self) -> Option<u64> {
        match self {
            Self::ExemplaryFullSynthMastery => None,
            Self::ProficientWellUtilized => Some(CAPABILITY_CAP_PROFICIENT_BPS),
            Self::PartialUnderutilized
            | Self::DeficientMisusedOrOmitted
            | Self::BypassedDisqualified => Some(CAPABILITY_CAP_BELOW_PROFICIENT_BPS),
        }
    }

    /// Derive effective fail-closed mastery grade from quantitative gate metrics.
    ///
    /// Any dead-code morphism invocation (`dead_code_morphism_invocations > 0`)
    /// prevents `Exemplary` and `Proficient` ceilings, capping down to
    /// `PartialUnderutilized` (`10_000 bps`). Because enum variants are ordered
    /// from highest mastery to worst, `.max(gate.mastery_level)` never upgrades
    /// a stricter upstream grade.
    pub fn effective_for(gate: &CapabilityGateSummary) -> Self {
        if gate.forbidden_tool_bypass_count > 0 {
            return Self::BypassedDisqualified;
        }
        if gate.composite_bps < 5_500
            || gate.required_coverage_bps < BPS_ONE
            || gate.unverified_missing_tool_claim
        {
            return Self::DeficientMisusedOrOmitted;
        }
        let derived = if gate.dead_code_morphism_invocations > 0 || gate.composite_bps < 7_500 {
            Self::PartialUnderutilized
        } else if gate.composite_bps < 9_000 {
            Self::ProficientWellUtilized
        } else {
            Self::ExemplaryFullSynthMastery
        };
        derived.max(gate.mastery_level)
    }
}

/// Summary of the Doc 15 capability audit consumed by Layer 1 & Layer 2.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityGateSummary {
    pub composite_bps: u64,
    pub required_coverage_bps: u64,
    pub forbidden_tool_bypass_count: u64,
    #[serde(default)]
    pub dead_code_morphism_invocations: u32,
    pub unverified_missing_tool_claim: bool,
    pub mastery_level: CapabilityMasteryLevel,
    #[serde(default)]
    pub bound_artifact_sha256: Option<String>,
    #[serde(default)]
    pub coaching_tips: Vec<String>,
}

impl From<&CapabilityUtilizationReport> for CapabilityGateSummary {
    fn from(report: &CapabilityUtilizationReport) -> Self {
        Self {
            composite_bps: report.capability_utilization_composite_bps,
            required_coverage_bps: report.required_coverage_bps,
            forbidden_tool_bypass_count: report.forbidden_tool_bypass_count,
            dead_code_morphism_invocations: u32::try_from(report.dead_code_morphism_invocations)
                .unwrap_or(u32::MAX),
            unverified_missing_tool_claim: report.unverified_missing_tool_claim,
            mastery_level: report.capability_mastery_grade.into(),
            bound_artifact_sha256: Some(report.bound_artifact_sha256.clone()),
            coaching_tips: report.rule_evaluation.human_coaching_tips.clone(),
        }
    }
}

/// Unified declarative contract governing any project scope (`requirements.q42.yaml`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectContract {
    pub contract_id: String,
    pub title: String,
    pub project_scope: ProjectScope,
    pub governs_entity: String,
    pub complexity_tier: ComplexityTier,
    pub unit_tag: UnitTag,
    pub base_points_pool: u128,
    pub par_token_budget: u128,
    pub license_spdx: String,
    pub attribution_notice: String,
    pub work_profile_blend: WorkProfileBlend,
    pub min_capability_utilization_bps: u64,
    pub visual_guidance_required: bool,
    #[serde(default)]
    pub locked_guidance_card_sha256: Option<String>,
    pub behavioral_suite_required: bool,
    pub human_review_required: bool,
}

impl ProjectContract {
    /// Fail-closed structural and firewall validation of this contract.
    pub fn validate(&self) -> Result<(), GamError> {
        check_point_unit_firewall(self.unit_tag)?;
        if self.contract_id.trim().is_empty() || self.governs_entity.trim().is_empty() {
            return Err(GamError::MissingMandatoryMetric(
                "contract_id and governs_entity must not be empty".into(),
            ));
        }
        if !self.human_review_required {
            return Err(GamError::Invariant(
                "human_review_required must remain true (un-bypassable Steward gate)".into(),
            ));
        }
        if self.min_capability_utilization_bps > BPS_ONE {
            return Err(GamError::Invariant(format!(
                "min_capability_utilization_bps {} exceeds {BPS_ONE}",
                self.min_capability_utilization_bps
            )));
        }
        if let Some(card_sha) = &self.locked_guidance_card_sha256 {
            if !is_valid_sha256_hex(card_sha) {
                return Err(GamError::InvalidDigest(
                    "locked_guidance_card_sha256 must be lowercase 64-hex".into(),
                ));
            }
        }
        validate_work_profile_blend(&self.work_profile_blend)?;
        Ok(())
    }

    /// Canonical SHA-256 hex digest locking contract parameters and rubric weights.
    pub fn digest_sha256(&self) -> Result<String, GamError> {
        self.validate()?;
        let encoded =
            serde_json::to_vec(self).map_err(|e| GamError::Serialization(e.to_string()))?;
        let mut buf = Vec::with_capacity(CONTRACT_DOMAIN_TAG.len() + 8 + encoded.len());
        buf.extend_from_slice(CONTRACT_DOMAIN_TAG);
        buf.extend_from_slice(&(encoded.len() as u64).to_be_bytes());
        buf.extend_from_slice(&encoded);
        Ok(sha256_hex(&buf))
    }
}

/// Individual requirement result attached to a [`DeliveryScorecard`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScorecardLineItem {
    pub requirement_id: String,
    pub is_mandatory: bool,
    pub status: LineItemStatus,
    #[serde(default)]
    pub offending_subpart_id: Option<String>,
    #[serde(default)]
    pub delta_to_pass_text: Option<String>,
    #[serde(default)]
    pub remediation_action: Option<String>,
    #[serde(default)]
    pub diagnostic_artifact_uri: Option<String>,
    #[serde(default)]
    pub steward_attestation_did: Option<String>,
}

impl ScorecardLineItem {
    /// Returns `true` when `steward_attestation_did` carries a non-empty
    /// natural-person `did:qi:<suffix>` identifier with no whitespace.
    pub fn has_valid_steward_attestation(&self) -> bool {
        self.steward_attestation_did
            .as_deref()
            .map(str::trim)
            .is_some_and(|did| {
                did.starts_with("did:qi:")
                    && did.len() > "did:qi:".len()
                    && !did.chars().any(char::is_whitespace)
            })
    }

    /// Fail-closed gate check: mandatory `Waived` items require a valid
    /// natural-person `did:qi:` steward attestation.
    pub fn satisfies_gate(&self) -> bool {
        match self.status {
            LineItemStatus::Pass => true,
            LineItemStatus::Warn | LineItemStatus::Fail => false,
            LineItemStatus::Waived => !self.is_mandatory || self.has_valid_steward_attestation(),
        }
    }
}

/// Deterministic comparison between consecutive attempts of the same contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttemptDeltaReport {
    pub previous_scorecard_sha256: String,
    pub fixed_requirement_ids: Vec<String>,
    pub still_failing_ids: Vec<String>,
    pub newly_regressed_ids: Vec<String>,
    pub composite_delta_bps: i64,
    pub delivery_bottleneck_delta_bps: i64,
    pub visual_composite_delta_bps: Option<i64>,
}

/// Complete input bundle for unified 3-layer delivery scorecard evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScorecardEvaluationInput {
    pub scorecard_id: String,
    pub contract: ProjectContract,
    pub attempt_number: u32,
    pub submitted_by: String,
    pub actor_kind: ActorKind,
    pub claimed_complete: bool,
    pub bound_artifact_sha256: String,
    #[serde(default)]
    pub objective_line_items: Vec<ScorecardLineItem>,
    #[serde(default)]
    pub visual_verdict: Option<VisualSimilarityVerdict>,
    #[serde(default)]
    pub behavioral_bundle: Option<BehavioralSimulationProofBundle>,
    pub primary_dimension_scores: Vec<MetaDimensionScore>,
    #[serde(default)]
    pub secondary_dimension_scores: Vec<Vec<MetaDimensionScore>>,
    pub capability_gate: CapabilityGateSummary,
    pub pareto_bottleneck_bps: u64,
    pub quality_mult_bps: u64,
    pub efficiency_ratio_bps: u64,
    pub capped_bonus_pts: u128,
    #[serde(default)]
    pub slash_events: Vec<SlashEvent>,
}

/// Non-punitive Level-0 view for `values:NaturalPerson` creators (zero slash/escrow data).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HumanCoachingSummary {
    pub view_persona: ScorecardViewPersona,
    pub status_label: String,
    pub focus_next_axis: String,
    pub focus_next_bps: u64,
    pub coaching_hints: Vec<String>,
}

/// Sealed, zero-float post-"Done" referee scorecard (`synthg:DeliveryScorecard`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryScorecard {
    pub scorecard_id: String,
    pub project_contract_id: String,
    pub project_scope: ProjectScope,
    pub attempt_number: u32,
    pub submitted_by: String,
    pub actor_kind: ActorKind,
    pub view_persona: ScorecardViewPersona,
    pub claimed_complete: bool,
    pub bound_artifact_sha256: String,
    pub scorecard_verdict: ScorecardVerdict,
    pub human_review_status: String,
    pub mandatory_objectives_passed: bool,
    pub visual_gate_passed: bool,
    pub behavioral_gate_passed: bool,
    pub ethics_hard_floor_passed: bool,
    pub capability_gate_passed: bool,
    pub ready_for_steward_sign_off: bool,
    pub line_items: Vec<ScorecardLineItem>,
    pub visual_composite_bps: Option<u64>,
    pub work_rubric_eval: HybridWorkRubricEvaluation,
    pub capability_composite_bps: u64,
    pub capability_mastery_level: CapabilityMasteryLevel,
    pub pareto_bottleneck_bps: u64,
    pub delivery_bottleneck_bps: u64,
    pub delivery_bottleneck_axis: String,
    pub applied_quality_cap_bps: Option<u64>,
    pub score_breakdown: ScoreBreakdown,
    pub coaching_hints: Vec<String>,
    pub slash_labels: Vec<String>,
    pub attempt_delta: Option<AttemptDeltaReport>,
    pub sealed_digest_sha256: String,
}
