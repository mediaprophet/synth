// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Public schema types, constants, routing classifier, and 4-axis Pareto
//! dominance helpers for the Provenance League (Docs 05, 09, 12, 15).
//! Zero floating-point arithmetic is used anywhere in this module.

use serde::{Deserialize, Serialize};

use crate::types::{
    div_round_bankers_u128, is_valid_sha256_hex, GamError, ProductionStage, SlashViolationClass,
    BPS_ONE,
};

/// Rolling substantive-task window for league index aggregation (Doc 05 §3).
pub const ROLLING_WINDOW_TASKS: usize = 50;
/// Rolling substantive-task window for quarantine strike accumulation (Doc 05 §4).
pub const QUARANTINE_WINDOW_TASKS: usize = 20;
/// Minimum evaluated substantive tasks before leaving `SpecialistCandidate`.
pub const MIN_SAMPLES_LEAVE_SPECIALIST: u64 = 5;
/// Minimum evaluated substantive tasks before entering `PremierBuilder`.
pub const MIN_SAMPLES_ENTER_PREMIER: u64 = 10;
/// Severe strikes in rolling window required to trigger `Quarantined`.
pub const QUARANTINE_STRIKE_THRESHOLD: u64 = 3;
/// Isolated benchmark passes required to exit Quarantine to `SpecialistCandidate`.
pub const REQUALIFICATION_REQUIRED_PASSES: usize = 5;
/// Minimum first-pass accuracy (bps) required on each re-qualification benchmark.
pub const REQUALIFICATION_MIN_FIRST_PASS_BPS: u64 = 8_000;
/// Minimum first-pass accuracy (bps) for `PremierBuilder`.
pub const PREMIER_FIRST_PASS_BPS: u64 = 8_500;
/// Minimum verification survival (bps) for `PremierBuilder`.
pub const PREMIER_SURVIVAL_BPS: u64 = 9_000;
/// Minimum first-pass accuracy (bps) for `StandardBuilder`.
pub const STANDARD_FIRST_PASS_BPS: u64 = 6_500;
/// First-pass accuracy (bps) floor below which `n >= 5` enters `Quarantined`.
pub const QUARANTINE_FIRST_PASS_BPS: u64 = 5_000;
/// Minimum `base_points` qualifying a task as substantive outside `STAGE-4..STAGE-9`.
pub const SUBSTANTIVE_MIN_BASE_POINTS: u128 = 60;

/// Seven canonical Provenance League specialization domains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LeagueDomain {
    GeometryHolo,
    SurfaceLookDev,
    AcousticsKinetics,
    SceneConstituency,
    OntologyKnowledge,
    CodebaseKernel,
    StorytellingH6,
}

impl LeagueDomain {
    pub const ALL: [LeagueDomain; 7] = [
        Self::GeometryHolo,
        Self::SurfaceLookDev,
        Self::AcousticsKinetics,
        Self::SceneConstituency,
        Self::OntologyKnowledge,
        Self::CodebaseKernel,
        Self::StorytellingH6,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::GeometryHolo => "GeometryHolo",
            Self::SurfaceLookDev => "SurfaceLookDev",
            Self::AcousticsKinetics => "AcousticsKinetics",
            Self::SceneConstituency => "SceneConstituency",
            Self::OntologyKnowledge => "OntologyKnowledge",
            Self::CodebaseKernel => "CodebaseKernel",
            Self::StorytellingH6 => "StorytellingH6",
        }
    }
}

/// Seven exact integer-`bps` league indices (`0..=BPS_ONE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LeagueIndices {
    pub first_pass_accuracy_bps: u64,
    pub spec_adherence_bps: u64,
    pub optimisation_efficiency_bps: u64,
    pub verification_survival_bps: u64,
    pub remediation_economy_bps: u64,
    pub provenance_integrity_bps: u64,
    /// Index #7 (Doc 05 §3 & Doc 15): Synth Capability Mastery.
    pub capability_mastery_bps: u64,
}

impl LeagueIndices {
    /// Rejects any index exceeding [`BPS_ONE`].
    pub fn validate(&self) -> Result<(), GamError> {
        for (name, val) in self.as_named_array() {
            if val > BPS_ONE {
                return Err(GamError::Invariant(format!(
                    "LeagueIndices.{name} ({val}) exceeds {BPS_ONE} bps"
                )));
            }
        }
        Ok(())
    }

    pub fn as_named_array(&self) -> [(&'static str, u64); 7] {
        [
            ("first_pass_accuracy_bps", self.first_pass_accuracy_bps),
            ("spec_adherence_bps", self.spec_adherence_bps),
            ("optimisation_efficiency_bps", self.optimisation_efficiency_bps),
            ("verification_survival_bps", self.verification_survival_bps),
            ("remediation_economy_bps", self.remediation_economy_bps),
            ("provenance_integrity_bps", self.provenance_integrity_bps),
            ("capability_mastery_bps", self.capability_mastery_bps),
        ]
    }

    /// Exact banker's-rounded mean across all 7 indices.
    pub fn mean_bps(&self) -> u64 {
        let sum: u128 = self.as_named_array().iter().map(|(_, v)| *v as u128).sum();
        div_round_bankers_u128(sum, 7) as u64
    }

    /// Lowest single axis across all 7 indices (anti-Goodhart bottleneck).
    pub fn bottleneck_bps(&self) -> u64 {
        self.as_named_array()
            .iter()
            .map(|(_, v)| *v)
            .min()
            .unwrap_or(0)
    }

    /// Project the 7 indices into a 4-axis [`ParetoPoint`].
    pub fn to_pareto_point(&self, energy_measured: bool) -> ParetoPoint {
        let quality_sum = self.first_pass_accuracy_bps as u128
            + self.spec_adherence_bps as u128
            + self.verification_survival_bps as u128
            + self.provenance_integrity_bps as u128;
        ParetoPoint {
            quality_bps: div_round_bankers_u128(quality_sum, 4) as u64,
            optimisation_bps: self.optimisation_efficiency_bps,
            capability_mastery_bps: self.capability_mastery_bps,
            token_economy_bps: self.remediation_economy_bps,
            energy_measured,
        }
    }
}

/// Builder routing tiers governed by ratified sample-size and strike gates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RoutingTier {
    Quarantined,
    SpecialistCandidate,
    StandardBuilder,
    PremierBuilder,
}

/// Explicit energy reading avoiding fake `0 mJ` coercions (Doc 09 §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnergyObservation {
    MeasuredMilliJoules(u64),
    Unknown,
}

impl EnergyObservation {
    pub fn is_measured(self) -> bool {
        matches!(self, Self::MeasuredMilliJoules(_))
    }
}

/// Four-axis integer Pareto candidate (quality, optimisation, capability, token economy).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParetoPoint {
    pub quality_bps: u64,
    pub optimisation_bps: u64,
    pub capability_mastery_bps: u64,
    pub token_economy_bps: u64,
    /// Measured peers conservatively dominate `Unknown`-energy peers on ties (Doc 09 §5).
    pub energy_measured: bool,
}

impl ParetoPoint {
    pub fn new(
        quality_bps: u64,
        optimisation_bps: u64,
        capability_mastery_bps: u64,
        token_economy_bps: u64,
    ) -> Self {
        Self {
            quality_bps,
            optimisation_bps,
            capability_mastery_bps,
            token_economy_bps,
            energy_measured: true,
        }
    }

    pub fn with_unknown_energy(
        quality_bps: u64,
        optimisation_bps: u64,
        capability_mastery_bps: u64,
        token_economy_bps: u64,
    ) -> Self {
        Self {
            energy_measured: false,
            ..Self::new(
                quality_bps,
                optimisation_bps,
                capability_mastery_bps,
                token_economy_bps,
            )
        }
    }
}

/// Return `true` iff `a` strictly Pareto-dominates `b` across all 4 integer axes
/// while respecting the conservative `Unknown`-energy rule.
pub fn pareto_dominates(a: &ParetoPoint, b: &ParetoPoint) -> bool {
    let ge_all = a.quality_bps >= b.quality_bps
        && a.optimisation_bps >= b.optimisation_bps
        && a.capability_mastery_bps >= b.capability_mastery_bps
        && a.token_economy_bps >= b.token_economy_bps
        && (a.energy_measured || !b.energy_measured);
    if !ge_all {
        return false;
    }
    a.quality_bps > b.quality_bps
        || a.optimisation_bps > b.optimisation_bps
        || a.capability_mastery_bps > b.capability_mastery_bps
        || a.token_economy_bps > b.token_economy_bps
        || (a.energy_measured && !b.energy_measured)
}

/// Lowest axis of a [`ParetoPoint`] (Doc 12 bottleneck score).
pub fn pareto_bottleneck_axis_bps(p: &ParetoPoint) -> u64 {
    p.quality_bps
        .min(p.optimisation_bps)
        .min(p.capability_mastery_bps)
        .min(p.token_economy_bps)
}

/// Return IDs of all non-dominated candidates in deterministic input order.
pub fn pareto_frontier(candidates: &[(String, ParetoPoint)]) -> Vec<String> {
    candidates
        .iter()
        .enumerate()
        .filter(|(i, (_, cand))| {
            !candidates
                .iter()
                .enumerate()
                .any(|(j, (_, other))| *i != j && pareto_dominates(other, cand))
        })
        .map(|(_, (id, _))| id.clone())
        .collect()
}

/// Return `true` iff `class` counts toward the 3-strike Quarantine ceiling (Doc 05 §4).
pub fn is_quarantine_severe_violation(class: SlashViolationClass) -> bool {
    matches!(
        class,
        SlashViolationClass::PrematureCompletion
            | SlashViolationClass::ShaderBypass
            | SlashViolationClass::EvidenceOmission
            | SlashViolationClass::EvidenceNeglect
            | SlashViolationClass::LicensingProvenance
            | SlashViolationClass::BehavioralContract
            | SlashViolationClass::CapabilityUnderutilization
            | SlashViolationClass::FraudSpoofing
    )
}

/// Return `true` iff a task is substantive enough to enter rolling windows (Doc 05 §3).
pub fn is_substantive_task(base_points: u128, stage: ProductionStage) -> bool {
    base_points >= SUBSTANTIVE_MIN_BASE_POINTS
        || matches!(
            stage,
            ProductionStage::Author
                | ProductionStage::Verify
                | ProductionStage::Actuate
                | ProductionStage::Accept
                | ProductionStage::Optimise
                | ProductionStage::SealStream
        )
}

/// Pure routing-tier classifier enforcing ratified `n = 5 / 10` and Quarantine rules.
pub fn classify_routing_tier(
    sample_count: u64,
    indices: &LeagueIndices,
    strikes_in_window: u64,
    quarantine_locked: bool,
    non_punitive_rescore_active: bool,
    probation_active: bool,
) -> RoutingTier {
    if quarantine_locked || strikes_in_window >= QUARANTINE_STRIKE_THRESHOLD {
        return RoutingTier::Quarantined;
    }
    if sample_count < MIN_SAMPLES_LEAVE_SPECIALIST {
        return RoutingTier::SpecialistCandidate;
    }
    if !non_punitive_rescore_active && indices.first_pass_accuracy_bps < QUARANTINE_FIRST_PASS_BPS
    {
        return RoutingTier::Quarantined;
    }
    if !probation_active
        && sample_count >= MIN_SAMPLES_ENTER_PREMIER
        && strikes_in_window == 0
        && indices.first_pass_accuracy_bps >= PREMIER_FIRST_PASS_BPS
        && indices.verification_survival_bps >= PREMIER_SURVIVAL_BPS
    {
        RoutingTier::PremierBuilder
    } else if indices.first_pass_accuracy_bps >= STANDARD_FIRST_PASS_BPS {
        RoutingTier::StandardBuilder
    } else {
        RoutingTier::SpecialistCandidate
    }
}

/// Immutable versioned solver/toolchain epoch isolating rolling windows (`COV-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolchainEpoch {
    pub epoch_id: String,
    pub synth_git_sha: String,
    pub etalon_git_sha: String,
    pub policy_digest_sha256: String,
    pub opened_at_unix_secs: u64,
}

impl ToolchainEpoch {
    pub fn validate(&self) -> Result<(), GamError> {
        if self.epoch_id.trim().is_empty()
            || self.synth_git_sha.trim().is_empty()
            || self.etalon_git_sha.trim().is_empty()
        {
            return Err(GamError::Invariant(
                "ToolchainEpoch epoch_id, synth_git_sha, and etalon_git_sha must not be empty"
                    .into(),
            ));
        }
        if !is_valid_sha256_hex(&self.policy_digest_sha256) {
            return Err(GamError::InvalidDigest(
                "ToolchainEpoch.policy_digest_sha256 must be 64 lowercase hex".into(),
            ));
        }
        Ok(())
    }
}
