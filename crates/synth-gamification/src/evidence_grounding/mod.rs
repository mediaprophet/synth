// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Evidence grounding, `.q42` vault binding, native-taxon ASP checks, Allen
//! interval anachronism detection, and anti-neglect Rules `25a`–`25d` / `P7`
//! (Doc 17 v2.9). All scoring uses exact integer basis points (`bps`) via
//! [`crate::types::div_round_bankers_u128`] with zero floating-point math.
//! Slashing and quarantine apply strictly to [`ActorKind::ModelProcessAgent`];
//! [`ActorKind::NaturalPerson`] receives zero slashes and gentle coaching hints.

pub mod checks;
pub mod eval;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_regressions;

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::logic_analysis::SubjectiveLogicOpinion;
use crate::types::{
    is_valid_sha256_hex, ActorKind, EvidenceProfileKind, GamError, SlashViolationClass, BPS_ONE,
};

pub use checks::{
    check_era_overlap, check_native_species, compute_evidence_utilization_composite_bps,
    compute_ratio_bps,
};
pub use eval::{evaluate_evidence_grounding, verify_evidence_report_digest};

pub const WEIGHT_COMPLETENESS_BPS: u128 = 2_500;
pub const WEIGHT_CONSUMPTION_BPS: u128 = 3_000;
pub const WEIGHT_CONFORMANCE_BPS: u128 = 3_500;
pub const WEIGHT_DIVERSITY_BPS: u128 = 1_000;
pub const DEFAULT_MIN_EVIDENCE_CONSUMPTION_BPS: u64 = 7_500;
pub const DEFAULT_MIN_EVIDENCE_CONFORMANCE_BPS: u64 = 8_500;
pub const DEFAULT_MIN_WATERCOURSE_ALIGNMENT_BPS: u64 = 8_500;
pub const DEFAULT_MAX_DEM_ELEVATION_RMSE_MM: u64 = 500;
pub const RULE_P7_MIN_COMPOSITE_BPS: u64 = 9_000;
pub const RULE_P7_BONUS_PTS: u128 = 75;
pub const EVIDENCE_NEGLECT_SLASH_PTS: u128 = 120;
pub const AWARD_CODE_EVIDENCE_FAITHFUL: &str = "evidence-faithful-craftsman";

/// Locked `.q42` evidence vault profile spanning all six [`EvidenceProfileKind`] variants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceVaultProfile {
    pub profile_id: String,
    pub evidence_profile_kind: EvidenceProfileKind,
    pub is_fictional_world: bool,
    pub min_evidence_consumption_bps: u64,
    pub min_evidence_conformance_bps: u64,
    #[serde(default)]
    pub bound_evidence_q42_sha256: Option<String>,
    pub period_start_year: Option<i32>,
    pub period_end_year: Option<i32>,
    pub native_taxon_iris: BTreeSet<String>,
    pub excluded_invasive_taxon_iris: BTreeSet<String>,
    pub min_watercourse_alignment_bps: Option<u64>,
    pub max_dem_elevation_rmse_mm: Option<u64>,
}

impl EvidenceVaultProfile {
    /// Construct a default profile for any of the six [`EvidenceProfileKind`] variants.
    pub fn default_for_kind(profile_id: impl Into<String>, kind: EvidenceProfileKind) -> Self {
        let is_gis = kind == EvidenceProfileKind::EarthTerrainGis;
        Self {
            profile_id: profile_id.into(),
            evidence_profile_kind: kind,
            is_fictional_world: kind == EvidenceProfileKind::FictionalWorldCanon,
            min_evidence_consumption_bps: DEFAULT_MIN_EVIDENCE_CONSUMPTION_BPS,
            min_evidence_conformance_bps: DEFAULT_MIN_EVIDENCE_CONFORMANCE_BPS,
            bound_evidence_q42_sha256: None,
            period_start_year: None,
            period_end_year: None,
            native_taxon_iris: BTreeSet::new(),
            excluded_invasive_taxon_iris: BTreeSet::new(),
            min_watercourse_alignment_bps: is_gis.then_some(DEFAULT_MIN_WATERCOURSE_ALIGNMENT_BPS),
            max_dem_elevation_rmse_mm: is_gis.then_some(DEFAULT_MAX_DEM_ELEVATION_RMSE_MM),
        }
    }

    /// Construct a fictional-world canon profile enforcing internal lore consistency only.
    pub fn fictional_canon(
        profile_id: impl Into<String>,
        min_consumption_bps: u64,
        min_conformance_bps: u64,
    ) -> Self {
        Self {
            min_evidence_consumption_bps: min_consumption_bps,
            min_evidence_conformance_bps: min_conformance_bps,
            ..Self::default_for_kind(profile_id, EvidenceProfileKind::FictionalWorldCanon)
        }
    }

    /// Fail-closed validation preventing profile spoofing, invalid bps, or contradictory taxa.
    pub fn validate(&self) -> Result<(), GamError> {
        if self.profile_id.trim().is_empty() {
            return Err(GamError::Invariant(
                "EvidenceVaultProfile profile_id must not be empty".into(),
            ));
        }
        match (self.evidence_profile_kind, self.is_fictional_world) {
            (EvidenceProfileKind::FictionalWorldCanon, true) => {}
            (EvidenceProfileKind::FictionalWorldCanon, false) => {
                return Err(GamError::Invariant(
                    "FictionalWorldCanon profile requires is_fictional_world == true".into(),
                ));
            }
            (other, true) => {
                return Err(GamError::Invariant(format!(
                    "real-world profile {other:?} cannot set is_fictional_world == true"
                )));
            }
            (_, false) => {}
        }
        if self.min_evidence_consumption_bps > BPS_ONE || self.min_evidence_conformance_bps > BPS_ONE
        {
            return Err(GamError::Invariant(format!(
                "evidence profile minimum thresholds must be <= {BPS_ONE} bps"
            )));
        }
        if let Some(min_w) = self.min_watercourse_alignment_bps {
            if min_w > BPS_ONE {
                return Err(GamError::Invariant(format!(
                    "min_watercourse_alignment_bps ({min_w}) exceeds {BPS_ONE}"
                )));
            }
        }
        if let Some(digest) = &self.bound_evidence_q42_sha256 {
            if !is_valid_sha256_hex(digest) {
                return Err(GamError::InvalidDigest(format!(
                    "profile '{}' bound_evidence_q42_sha256 is not 64 lowercase hex",
                    self.profile_id
                )));
            }
        }
        match (self.period_start_year, self.period_end_year) {
            (Some(s), Some(e)) if s > e => {
                return Err(GamError::Invariant(format!(
                    "period_start_year ({s}) exceeds period_end_year ({e})"
                )));
            }
            (Some(_), None) | (None, Some(_)) => {
                return Err(GamError::Invariant(
                    "period_start_year and period_end_year must both be set or both omitted".into(),
                ));
            }
            _ => {}
        }
        let native = checks::normalize_taxon_set(&self.native_taxon_iris)?;
        let excluded = checks::normalize_taxon_set(&self.excluded_invasive_taxon_iris)?;
        if let Some(conflict) = native.intersection(&excluded).next() {
            return Err(GamError::Invariant(format!(
                "taxon '{conflict}' cannot be both native and excluded/invasive"
            )));
        }
        Ok(())
    }
}

/// Tamper-evident `parameter_id <- q42_assertion_iri` binding link (Doc 17 §2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceBindingAssertion {
    pub parameter_id: String,
    pub q42_assertion_iri: String,
    pub queried_in_tool_trace: bool,
    pub verified_on_output: bool,
}

/// Temporal validity interval `[asset_start_year, asset_end_year]` for a composed asset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComposedAssetEra {
    pub asset_id: String,
    pub asset_start_year: i32,
    pub asset_end_year: i32,
}

/// Closed-world ASP result for native biosphere taxon placement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeSpeciesCheckResult {
    pub placed_count: usize,
    pub native_matches: Vec<String>,
    pub non_native_violations: Vec<String>,
    pub excluded_invasive_hits: Vec<String>,
    pub non_native_species_violation_count: u32,
}

/// Allen closed-interval overlap result for historical period grounding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EraOverlapCheckResult {
    pub checked_count: usize,
    pub overlapping_asset_ids: Vec<String>,
    pub anachronistic_asset_ids: Vec<String>,
    pub anachronism_violation_count: u32,
}

/// Verified Doc 17 four-axis `.q42` evidence utilization report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceUtilizationReport {
    pub evaluates_evidence_profile: String,
    pub evidence_profile_kind: EvidenceProfileKind,
    pub is_fictional_world: bool,
    pub bound_evidence_q42_sha256: String,
    pub bound_artifact_sha256: String,
    pub evidence_collection_completeness_bps: u64,
    pub evidence_constraint_consumption_bps: u64,
    pub evidence_output_conformance_bps: u64,
    pub evidence_source_diversity_bps: u64,
    pub evidence_utilization_composite_bps: u64,
    pub non_native_species_violation_count: u32,
    pub anachronism_violation_count: u32,
    pub josang_opinion: Option<SubjectiveLogicOpinion>,
    pub belnap_both_contradictions: u32,
    pub dem_elevation_rmse_mm: Option<u64>,
    pub watercourse_alignment_bps: Option<u64>,
    pub binding_assertions_total: u64,
    pub binding_assertions_queried: u64,
    pub binding_assertions_conformed: u64,
    pub verified: bool,
    pub report_digest_sha256: String,
}

/// Input payload to [`evaluate_evidence_grounding`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceGroundingInput {
    pub actor: ActorKind,
    pub claimed_complete: bool,
    pub verified: bool,
    pub bound_evidence_q42_sha256: String,
    pub bound_artifact_sha256: String,
    pub evidence_collection_completeness_bps: u64,
    pub evidence_constraint_consumption_bps: u64,
    pub evidence_output_conformance_bps: u64,
    pub evidence_source_diversity_bps: u64,
    pub josang_opinion: Option<SubjectiveLogicOpinion>,
    pub belnap_both_contradictions: u32,
    pub dem_elevation_rmse_mm: Option<u64>,
    pub watercourse_alignment_bps: Option<u64>,
    pub placed_taxa: Vec<String>,
    pub composed_assets: Vec<ComposedAssetEra>,
    pub precomputed_non_native_species_violation_count: u32,
    pub precomputed_anachronism_violation_count: u32,
    pub binding_assertions: Vec<EvidenceBindingAssertion>,
}

/// Full outcome of evaluating Doc 17 Rules `25a`–`25d` and `P7`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceGroundingEvaluation {
    pub report: EvidenceUtilizationReport,
    pub actor: ActorKind,
    pub claimed_complete: bool,
    pub passed: bool,
    pub triggered_rules: Vec<String>,
    pub violations: Vec<SlashViolationClass>,
    pub unsubstantiated_claim_flag: bool,
    pub slash_points: u128,
    pub quarantine_severe: bool,
    pub eligible_award_code: Option<String>,
    pub award_bonus_points: u128,
    pub requires_human_review: bool,
    pub gis_dem_passed: bool,
    pub gis_watercourse_passed: bool,
    pub fictional_world_exempt_applied: bool,
    pub coaching_hints: Vec<String>,
    pub native_species_check: Option<NativeSpeciesCheckResult>,
    pub era_overlap_check: Option<EraOverlapCheckResult>,
}
