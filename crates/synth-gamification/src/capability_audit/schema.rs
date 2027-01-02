// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Data types, constants, rubric scales, waivers, and report schemas for
//! `capability_audit` (Doc 15 v2.9, Doc 18, `HACK-03`).

use serde::{Deserialize, Serialize};

use crate::types::{
    is_valid_sha256_hex, ActorKind, ComplexityTier, GamError, ProductionStage, SlashViolationClass,
    BPS_ONE,
};

use super::matrix::{CapabilityFamily, TaskArchetype};

/// Non-diluting `OptionalMastery` uplift per distinct corroborated `L3` capability.
pub const OPTIONAL_UPLIFT_L3_BPS: u64 = 150;
/// Non-diluting `OptionalMastery` uplift per distinct corroborated `L4` capability.
pub const OPTIONAL_UPLIFT_L4_BPS: u64 = 250;
/// Maximum total non-diluting `OptionalMastery` uplift per audit report (bps).
pub const MAX_OPTIONAL_UPLIFT_BPS: u64 = 1_000;
/// Default Hero texture entropy floor (`HACK-03`, milli-bits).
pub const DEFAULT_MIN_TEXTURE_ENTROPY_MILLI_BITS: u64 = 2_000;
/// Default causal ablation RMS delta floor (`HACK-03`, bps).
pub const DEFAULT_MIN_ABLATION_RMS_DELTA_BPS: u64 = 150;
/// Structural mass delta alternative floor defeating `1 mm` hidden-bolt shortcuts.
pub const DEFAULT_MIN_STRUCTURAL_MASS_DELTA_BPS: u64 = 500;
/// Composite floor for Rule P6 (`full-synth-mastery`, Gold +60 pts).
pub const RULE_P6_MIN_COMPOSITE_BPS: u64 = 9_000;
/// Award code emitted when Rule P6 is satisfied.
pub const AWARD_CODE_FULL_SYNTH_MASTERY: &str = "full-synth-mastery";

/// Obligation tiers separating fail-closed `Required` gates from waiverable `Expected`
/// tools and non-diluting `OptionalMastery` uplift tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CapabilityObligationTier {
    Required,
    Expected,
    OptionalMastery,
}

/// Five-level per-tool proficiency rubric (`Doc 15 §3.1`).
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ToolProficiencyLevel {
    L0_Omitted,
    L1_MisusedOrBypassed,
    L2_BareDefaultOrStub,
    L3_CompetentWired,
    L4_FullCapabilityMastery,
}

impl ToolProficiencyLevel {
    /// Base rubric score in basis points (`L1` forbidden bypass overrides to `0`).
    pub fn base_score_bps(self) -> u64 {
        match self {
            Self::L0_Omitted => 0,
            Self::L1_MisusedOrBypassed => 1_500,
            Self::L2_BareDefaultOrStub => 4_500,
            Self::L3_CompetentWired => 8_000,
            Self::L4_FullCapabilityMastery => BPS_ONE,
        }
    }
}

/// Five capability mastery grades (`Doc 15 §3.3`, WCAG 1.4.1 shape + text tags).
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CapabilityMasteryGrade {
    Exemplary_FullSynthMastery,
    Proficient_WellUtilized,
    Partial_Underutilized,
    Deficient_MisusedOrOmitted,
    Bypassed_Disqualified,
}

impl CapabilityMasteryGrade {
    /// Ceiling applied to `quality_mult_bps` inside the unified 3-layer payout.
    pub fn quality_mult_cap_bps(self) -> u64 {
        match self {
            Self::Exemplary_FullSynthMastery => 20_000,
            Self::Proficient_WellUtilized => 12_500,
            Self::Partial_Underutilized
            | Self::Deficient_MisusedOrOmitted
            | Self::Bypassed_Disqualified => BPS_ONE,
        }
    }

    pub fn badge_tag(self) -> &'static str {
        match self {
            Self::Exemplary_FullSynthMastery => "[★ EXEMPLARY]",
            Self::Proficient_WellUtilized => "[● PROFICIENT]",
            Self::Partial_Underutilized => "[▲ PARTIAL]",
            Self::Deficient_MisusedOrOmitted => "[■ DEFICIENT]",
            Self::Bypassed_Disqualified => "[✕ BYPASSED]",
        }
    }

    /// Friendly non-punitive label for `ActorKind::NaturalPerson` displays.
    pub fn badge_label_for(self, actor: ActorKind) -> &'static str {
        if !actor.is_slashable()
            && matches!(self, Self::Bypassed_Disqualified | Self::Deficient_MisusedOrOmitted)
        {
            return "[◐ Toolkit Growth Opportunity]";
        }
        self.badge_tag()
    }
}

/// Single capability expectation entry inside a [`TaskCapabilityProfile`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityExpectation {
    pub capability_id: String,
    pub obligation_tier: CapabilityObligationTier,
    pub family: CapabilityFamily,
    pub applicable_stages: Vec<ProductionStage>,
    pub alternative_group: Option<String>,
    pub remediation_hint: String,
}

/// Signed natural-person waiver — strictly valid for `Expected` tier ONLY.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityWaiver {
    pub waived_capability_id: String,
    pub waived_obligation_tier: CapabilityObligationTier,
    pub waived_by_did: String,
    pub waived_by_actor: ActorKind,
    pub attestation_digest_sha256: String,
    pub waiver_reason: String,
}

impl CapabilityWaiver {
    /// Fail closed unless waiving an `Expected` capability via a natural-person attestation.
    pub fn validate(&self) -> Result<(), GamError> {
        if self.waived_obligation_tier != CapabilityObligationTier::Expected {
            return Err(GamError::Invariant(format!(
                "CapabilityWaiver '{}' may only waive Expected tier, got {:?}",
                self.waived_capability_id, self.waived_obligation_tier
            )));
        }
        if self.waived_by_actor != ActorKind::NaturalPerson
            || !self.waived_by_did.starts_with("did:qi:")
        {
            return Err(GamError::Invariant(format!(
                "CapabilityWaiver '{}' must be signed by a NaturalPerson did:qi steward",
                self.waived_capability_id
            )));
        }
        if self.waived_capability_id.trim().is_empty()
            || self.waived_capability_id.contains('*')
            || self.waiver_reason.trim().is_empty()
        {
            return Err(GamError::Invariant(
                "CapabilityWaiver capability_id must be exact (non-empty, no wildcards) and reason non-empty".into(),
            ));
        }
        if !is_valid_sha256_hex(&self.attestation_digest_sha256) {
            return Err(GamError::InvalidDigest(format!(
                "CapabilityWaiver '{}' attestation_digest_sha256 must be 64 lowercase hex",
                self.waived_capability_id
            )));
        }
        Ok(())
    }
}

/// Locked per-task capability profile attached to a `ProjectContract`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskCapabilityProfile {
    pub profile_id: String,
    pub archetype: TaskArchetype,
    pub complexity_tier: ComplexityTier,
    pub min_capability_utilization_bps: u64,
    pub expectations: Vec<CapabilityExpectation>,
    pub waivers: Vec<CapabilityWaiver>,
    pub active_stages: Vec<ProductionStage>,
    pub approved_external_inputs: Vec<String>,
    pub min_texture_entropy_milli_bits: u64,
    pub min_ablation_rms_delta_bps: u64,
}

/// Host-observed invocation paired with AST liveness and artifact corroboration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolInvocationObservation {
    pub tool_or_morphism_id: String,
    pub tool_proficiency_level: ToolProficiencyLevel,
    pub tool_dataflow_live: bool,
    pub tool_artifact_corroborated: bool,
    pub is_diagnostic_call: bool,
    pub schema_valid: bool,
    pub wrong_execution_host: bool,
    pub is_forbidden_bypass: bool,
    pub is_pruned_exploration: bool,
    pub ablation_rms_delta_bps: Option<u64>,
    pub structural_mass_delta_bps: Option<u64>,
    pub texture_entropy_milli_bits: Option<u64>,
    pub observed_shortcut: Option<String>,
}

/// Discovery-stage telemetry verified against `synth.tool-trace/v1`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveryTelemetry {
    pub synth_find_called: bool,
    pub synth_find_queries: Vec<String>,
    pub discovery_hit_overlap: u64,
    pub inherited_discovery_trace_sha256: Option<String>,
    pub operation_contracts_called: bool,
    pub multi_arg_morphism_invoked: bool,
    pub unverified_missing_tool_claim: bool,
    pub wrong_execution_host_count: u64,
}

/// Complete deterministic input for `audit_capability_utilization`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityAuditInput {
    pub actor: ActorKind,
    pub claimed_complete: bool,
    pub bound_artifact_sha256: String,
    pub discovery: DiscoveryTelemetry,
    pub observations: Vec<ToolInvocationObservation>,
    pub external_inputs_read: Vec<String>,
    pub extra_forbidden_bypass_count: u64,
}

/// Per-tool rating emitted inside [`CapabilityUtilizationReport`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolInvocationRating {
    pub tool_or_morphism_id: String,
    pub obligation_tier: CapabilityObligationTier,
    pub tool_proficiency_level: ToolProficiencyLevel,
    pub tool_proficiency_score_bps: u64,
    pub tool_dataflow_live: bool,
    pub tool_artifact_corroborated: bool,
    pub is_effectual: bool,
    pub notes: Option<String>,
}

/// Actionable finding for any omitted or uncorroborated Required/Expected capability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissedCapabilityFinding {
    pub suggested_tool_or_morphism_id: String,
    pub capability_obligation_tier: CapabilityObligationTier,
    pub family: CapabilityFamily,
    pub observed_shortcut: String,
    pub remediation_hint: String,
}

/// Outcome of N3 Rules `23a`–`23d` and `P6` (`ModelProcessAgent`-only slashing).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityRuleEvaluation {
    pub triggered_rules: Vec<String>,
    pub violation_classes: Vec<SlashViolationClass>,
    pub unsubstantiated_claim_flag: bool,
    pub recommended_slash_pts: u128,
    pub quarantine_severe: bool,
    pub rule_p6_full_synth_mastery_eligible: bool,
    pub eligible_award_code: Option<String>,
    pub show_disqualification_banner: bool,
    pub human_coaching_tips: Vec<String>,
}

/// Sealed 5-axis integer-`bps` capability audit report (`Doc 15 §3.2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityUtilizationReport {
    pub evaluates_capability_profile: String,
    pub archetype: TaskArchetype,
    pub actor: ActorKind,
    pub claimed_complete: bool,
    pub bound_artifact_sha256: String,
    pub discovery_discipline_bps: u64,
    pub required_coverage_bps: u64,
    pub expected_breadth_bps: u64,
    pub core_mean_quality_bps: u64,
    pub optional_mastery_uplift_bps: u64,
    pub invocation_quality_bps: u64,
    pub tool_precision_bps: u64,
    pub capability_utilization_composite_bps: u64,
    pub capability_mastery_grade: CapabilityMasteryGrade,
    pub dead_code_morphism_invocations: u64,
    pub forbidden_tool_bypass_count: u64,
    pub unapproved_external_inputs: Vec<String>,
    pub unverified_missing_tool_claim: bool,
    pub waived_expected_ids: Vec<String>,
    pub tool_ratings: Vec<ToolInvocationRating>,
    pub missed_capabilities: Vec<MissedCapabilityFinding>,
    pub rule_evaluation: CapabilityRuleEvaluation,
    pub report_digest_sha256: String,
}

impl CapabilityUtilizationReport {
    /// Returns applicable AI violation classes; ALWAYS empty for `NaturalPerson`.
    pub fn violation_classes_for(&self, actor: ActorKind) -> Vec<SlashViolationClass> {
        if !actor.is_slashable() {
            return Vec::new();
        }
        self.rule_evaluation.violation_classes.clone()
    }
}
