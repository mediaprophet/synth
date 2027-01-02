// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Non-monotonic `TargetBandFuzzy` scoring, `RepresentationMode` handling,
//! Jøsang Subjective Logic fusion, and typed representations for QualiaDB's
//! twelve formal logic, epistemic, argumentation, and statistical engines
//! (Doc 16, Rules `24a`/`24b`).
//!
//! All evaluation uses exact integer and basis-point (`bps`) arithmetic via
//! [`crate::types::div_round_bankers_u128`] with zero floating-point operations.
//! Slashing violations apply strictly to [`ActorKind::ModelProcessAgent`];
//! [`ActorKind::NaturalPerson`] always receives zero violations.

pub mod engines;
pub mod engines_ext;
pub mod fuzzy;
pub mod subjective;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_regressions;

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::types::{ActorKind, GamError, RepresentationMode, SlashViolationClass};

pub use engines::{
    compute_atms_minimal_causes, evaluate_temporal_checks, evaluate_value_argument,
    merge_belnap_evidence, AtmsJustification, AtmsRootCauseReport, BelnapMergeResult,
    BelnapTruthValue, SmtContractProof, TemporalCheckSummary, TemporalFormulaCheck, VafVerdict,
    ValueAttack, ValueArgumentCheck, ValueArgumentResult,
};
pub use engines_ext::{
    compute_pareto_frontier, evaluate_asp_closed_world, evaluate_deontic_gates,
    evaluate_stit_agency, AspClosedWorldResult, AspEvaluationReport, ConformalCheckResult,
    ConformalIntervalBps, DeonticGateResult, DeonticModality, DeonticSummary, Nsga3ParetoPoint,
    ParetoFrontierReport, StitAgencyCheck, StitAgencyReport,
};
pub use fuzzy::{
    canonical_payload_bytes_band, canonical_tri_count_band, evaluate_fuzzy_band,
    evaluate_fuzzy_band_with_mode, evaluate_pareto_ratio_efficiency, BandZone, FuzzyBandResult,
    FuzzyTargetBand, HoloProxyEnvelope, MAX_HOLO_RAYMARCH_STEPS_EXCLUSIVE,
    MIN_FUZZY_LAW_MEMBERSHIP_BPS, MIN_HOLO_CURVATURE_BPS, MIN_HOLO_HARMONIC_LOD_K,
};
pub use subjective::{
    fuse_many_opinions_cumulative, fuse_opinions_cumulative, SubjectiveLogicOpinion,
};

/// Bundled input to the 12-engine formal logic referee analyzer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogicAnalysisInput {
    pub actor: ActorKind,
    pub representation_mode: RepresentationMode,
    pub holo_proxy_envelope: Option<HoloProxyEnvelope>,
    pub fuzzy_bands: Vec<(FuzzyTargetBand, u64)>,
    pub smt_proof: SmtContractProof,
    pub temporal_checks: Vec<TemporalFormulaCheck>,
    pub opinions: Vec<SubjectiveLogicOpinion>,
    pub max_uncertainty_bps: u64,
    pub belnap_observations: Vec<BelnapTruthValue>,
    pub atms_justifications: Vec<AtmsJustification>,
    pub vaf_checks: Vec<ValueArgumentCheck>,
    pub asp_result: Option<AspClosedWorldResult>,
    pub deontic_gates: Vec<DeonticGateResult>,
    pub stit_checks: Vec<StitAgencyCheck>,
    pub pareto_points: Vec<Nsga3ParetoPoint>,
    pub conformal_check: Option<(ConformalIntervalBps, u64)>,
}

/// Unified deterministic verdict emitted by [`evaluate_logic_analysis`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogicAnalysisReport {
    pub actor: ActorKind,
    pub representation_mode: RepresentationMode,
    pub holo_proxy_verified: bool,
    pub fuzzy_results: Vec<FuzzyBandResult>,
    pub smt_satisfiable: bool,
    pub temporal_summary: TemporalCheckSummary,
    pub fused_opinion: Option<SubjectiveLogicOpinion>,
    pub fused_expected_probability_bps: Option<u64>,
    pub belnap_summary: BelnapMergeResult,
    pub atms_report: AtmsRootCauseReport,
    pub vaf_results: Vec<ValueArgumentResult>,
    pub asp_report: Option<AspEvaluationReport>,
    pub deontic_summary: Option<DeonticSummary>,
    pub stit_reports: Vec<StitAgencyReport>,
    pub pareto_report: Option<ParetoFrontierReport>,
    pub conformal_result: Option<ConformalCheckResult>,
    pub all_checks_passed: bool,
    pub requires_human_review: bool,
    pub triggered_rules: Vec<String>,
    pub violations: Vec<SlashViolationClass>,
}

/// Run the 12-engine formal logic analyzer fail-closed on SMT unsatisfiability.
pub fn evaluate_logic_analysis(
    input: &LogicAnalysisInput,
) -> Result<LogicAnalysisReport, GamError> {
    input.smt_proof.validate()?;

    let holo_proxy_verified = match input.representation_mode {
        RepresentationMode::AnalyticHoloProxy | RepresentationMode::HybridHoloMesh => input
            .holo_proxy_envelope
            .as_ref()
            .is_some_and(HoloProxyEnvelope::is_valid),
        RepresentationMode::PolygonalMesh => false,
    };

    let mut rules: BTreeSet<String> = BTreeSet::new();
    let mut violations: BTreeSet<SlashViolationClass> = BTreeSet::new();
    let mut all_passed = true;
    let mut needs_review = false;

    if matches!(
        input.representation_mode,
        RepresentationMode::AnalyticHoloProxy | RepresentationMode::HybridHoloMesh
    ) && !holo_proxy_verified
    {
        all_passed = false;
        rules.insert("Rule 24a".into());
        if input.actor.is_slashable() {
            violations.insert(SlashViolationClass::OptimisationBudget);
        }
    }

    let mut fuzzy_results = Vec::with_capacity(input.fuzzy_bands.len());
    for (band, val) in &input.fuzzy_bands {
        if band.representation_mode != input.representation_mode {
            return Err(GamError::Invariant(format!(
                "fuzzy band '{}' representation_mode {:?} does not match input representation_mode {:?}",
                band.metric_name, band.representation_mode, input.representation_mode
            )));
        }
        let res = evaluate_fuzzy_band_with_mode(band, *val, input.holo_proxy_envelope.as_ref())?;
        if res.out_of_envelope {
            all_passed = false;
            if res.rule_24a_triggered {
                rules.insert("Rule 24a".into());
            }
            for v in res.violations_for(input.actor) {
                violations.insert(v);
            }
        }
        fuzzy_results.push(res);
    }

    let temporal_summary = evaluate_temporal_checks(&input.temporal_checks, input.actor)?;
    if !temporal_summary.all_mandatory_satisfied {
        all_passed = false;
        rules.insert("Rule 24b".into());
        for v in &temporal_summary.violations {
            violations.insert(*v);
        }
    }

    let (fused_opinion, fused_expected_probability_bps) = if input.opinions.is_empty() {
        (None, None)
    } else {
        let fused = fuse_many_opinions_cumulative(&input.opinions)?;
        let expected = fused.expected_probability_bps()?;
        if fused.high_uncertainty_requires_human_review(input.max_uncertainty_bps) {
            needs_review = true;
        }
        (Some(fused), Some(expected))
    };

    let belnap_summary = merge_belnap_evidence(&input.belnap_observations);
    if belnap_summary.requires_human_review {
        needs_review = true;
    }
    if belnap_summary.has_paraconsistent_conflict
        || belnap_summary.merged == BelnapTruthValue::False
    {
        all_passed = false;
    }

    let atms_report = compute_atms_minimal_causes(&input.atms_justifications)?;
    let mut vaf_results = Vec::with_capacity(input.vaf_checks.len());
    for check in &input.vaf_checks {
        let res = evaluate_value_argument(check)?;
        if res.verdict == VafVerdict::TiePendingHumanReview {
            needs_review = true;
        }
        if res.verdict == VafVerdict::DefeatedByBlockingAttack {
            all_passed = false;
        }
        vaf_results.push(res);
    }

    let asp_report = match &input.asp_result {
        Some(asp) => {
            let r = evaluate_asp_closed_world(asp)?;
            if !r.is_consistent {
                all_passed = false;
            }
            Some(r)
        }
        None => None,
    };

    let deontic_summary = if input.deontic_gates.is_empty() {
        None
    } else {
        let s = evaluate_deontic_gates(&input.deontic_gates)?;
        if !s.all_satisfied {
            all_passed = false;
        }
        Some(s)
    };

    let mut stit_reports = Vec::with_capacity(input.stit_checks.len());
    for s in &input.stit_checks {
        stit_reports.push(evaluate_stit_agency(s)?);
    }

    let pareto_report = if input.pareto_points.is_empty() {
        None
    } else {
        Some(compute_pareto_frontier(&input.pareto_points)?)
    };

    let conformal_result = match &input.conformal_check {
        Some((interval, obs)) => {
            let c = interval.validate_and_evaluate(*obs)?;
            if !c.gev_tail_within_limit {
                all_passed = false;
            }
            Some(c)
        }
        None => None,
    };

    if !input.actor.is_slashable() {
        violations.clear();
    }

    Ok(LogicAnalysisReport {
        actor: input.actor,
        representation_mode: input.representation_mode,
        holo_proxy_verified,
        fuzzy_results,
        smt_satisfiable: true,
        temporal_summary,
        fused_opinion,
        fused_expected_probability_bps,
        belnap_summary,
        atms_report,
        vaf_results,
        asp_report,
        deontic_summary,
        stit_reports,
        pareto_report,
        conformal_result,
        all_checks_passed: all_passed,
        requires_human_review: needs_review,
        triggered_rules: rules.into_iter().collect(),
        violations: violations.into_iter().collect(),
    })
}
