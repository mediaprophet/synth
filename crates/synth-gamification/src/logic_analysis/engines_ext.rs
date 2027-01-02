// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Typed representations and pure-integer evaluators for QualiaDB's ASP, Deontic,
//! STIT agency, NSGA-III Pareto, and conformal/GEV tail engines (Doc 16 §2).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::types::{ActorKind, GamError, BPS_ONE};

/// 6. ASP closed-world negation-as-failure check (Doc 16 §2 #6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AspClosedWorldResult {
    pub required_atoms: BTreeSet<String>,
    pub forbidden_atoms: BTreeSet<String>,
    pub derived_atoms: BTreeSet<String>,
}

/// Closed-world completeness report derived from [`AspClosedWorldResult`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AspEvaluationReport {
    pub missing_required_atoms: BTreeSet<String>,
    pub present_forbidden_atoms: BTreeSet<String>,
    pub is_consistent: bool,
}

/// Evaluate ASP closed-world completeness, rejecting contradictory specs.
pub fn evaluate_asp_closed_world(
    input: &AspClosedWorldResult,
) -> Result<AspEvaluationReport, GamError> {
    if let Some(conflict) = input
        .required_atoms
        .intersection(&input.forbidden_atoms)
        .next()
    {
        return Err(GamError::Invariant(format!(
            "ASP spec contradiction: atom '{conflict}' is both required and forbidden"
        )));
    }
    let missing_required_atoms: BTreeSet<String> = input
        .required_atoms
        .difference(&input.derived_atoms)
        .cloned()
        .collect();
    let present_forbidden_atoms: BTreeSet<String> = input
        .forbidden_atoms
        .intersection(&input.derived_atoms)
        .cloned()
        .collect();
    let is_consistent = missing_required_atoms.is_empty() && present_forbidden_atoms.is_empty();
    Ok(AspEvaluationReport {
        missing_required_atoms,
        present_forbidden_atoms,
        is_consistent,
    })
}

/// Deontic modality (Obligation, Permission, Prohibition) (Doc 16 §2 #5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DeonticModality {
    Obligation,
    Permission,
    Prohibition,
}

/// 7. Defeasible / deontic norm check (Doc 16 §2 #5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeonticGateResult {
    pub norm_id: String,
    pub modality: DeonticModality,
    pub satisfied: bool,
    pub indefeasible: bool,
    pub waived_by_exception_id: Option<String>,
}

/// Summary of deontic obligations, permissions, prohibitions, and waivers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeonticSummary {
    pub blocking_norm_ids: Vec<String>,
    pub waived_norm_ids: Vec<String>,
    pub all_satisfied: bool,
}

/// Evaluate deontic gates; fail closed if an indefeasible norm carries a waiver.
pub fn evaluate_deontic_gates(gates: &[DeonticGateResult]) -> Result<DeonticSummary, GamError> {
    let mut blocking_norm_ids = Vec::new();
    let mut waived_norm_ids = Vec::new();
    for g in gates {
        if g.norm_id.trim().is_empty() {
            return Err(GamError::Invariant(
                "DeonticGateResult norm_id must not be empty".into(),
            ));
        }
        if g.waived_by_exception_id
            .as_deref()
            .is_some_and(|id| id.trim().is_empty())
        {
            return Err(GamError::Invariant(format!(
                "DeonticGateResult '{}' waived_by_exception_id must not be empty or whitespace",
                g.norm_id
            )));
        }
        if g.indefeasible && g.waived_by_exception_id.is_some() {
            return Err(GamError::Invariant(format!(
                "indefeasible deontic norm '{}' cannot be waived",
                g.norm_id
            )));
        }
        if !g.satisfied {
            if g.waived_by_exception_id.is_some() {
                waived_norm_ids.push(g.norm_id.clone());
            } else {
                blocking_norm_ids.push(g.norm_id.clone());
            }
        }
    }
    let all_satisfied = blocking_norm_ids.is_empty();
    Ok(DeonticSummary {
        blocking_norm_ids,
        waived_norm_ids,
        all_satisfied,
    })
}

/// 8. STIT agency and responsibility record (Doc 16 §2 #11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StitAgencyCheck {
    pub action_id: String,
    pub actor: ActorKind,
    pub actor_did: String,
    pub causal_responsibility_bps: u64,
    pub upstream_aref_blame_bps: u64,
    pub moral_authorship_retained: bool,
}

/// Verified STIT separation between natural-person authorship and AI causation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StitAgencyReport {
    pub action_id: String,
    pub actor: ActorKind,
    pub moral_authorship_retained: bool,
    pub is_slashable: bool,
    pub net_local_responsibility_bps: u64,
}

/// Enforce UDHR Art. 27(2) separation between natural-person authorship and AI causation.
pub fn evaluate_stit_agency(check: &StitAgencyCheck) -> Result<StitAgencyReport, GamError> {
    if check.action_id.trim().is_empty() || check.actor_did.trim().is_empty() {
        return Err(GamError::Invariant(
            "StitAgencyCheck action_id and actor_did must not be empty".into(),
        ));
    }
    if check.causal_responsibility_bps > BPS_ONE || check.upstream_aref_blame_bps > BPS_ONE {
        return Err(GamError::Invariant(
            "StitAgencyCheck bps values must be <= 10_000".into(),
        ));
    }
    if check.actor == ActorKind::NaturalPerson && !check.moral_authorship_retained {
        return Err(GamError::HumanProtectionViolation(format!(
            "NaturalPerson '{}' must retain moral authorship on action '{}'",
            check.actor_did, check.action_id
        )));
    }
    if check.actor == ActorKind::ModelProcessAgent && check.moral_authorship_retained {
        return Err(GamError::HumanProtectionViolation(format!(
            "ModelProcessAgent '{}' cannot claim natural-person moral authorship on action '{}'",
            check.actor_did, check.action_id
        )));
    }
    Ok(StitAgencyReport {
        action_id: check.action_id.clone(),
        actor: check.actor,
        moral_authorship_retained: check.moral_authorship_retained,
        is_slashable: check.actor.is_slashable(),
        net_local_responsibility_bps: check
            .causal_responsibility_bps
            .saturating_sub(check.upstream_aref_blame_bps),
    })
}

/// 9. NSGA-III many-objective Pareto maximization candidate (Doc 16 §2 #2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Nsga3ParetoPoint {
    pub candidate_id: String,
    pub objectives_bps: Vec<u64>,
    pub all_mandatory_gates_passed: bool,
}

impl Nsga3ParetoPoint {
    /// Gate-aware Pareto dominance: returns `true` iff `self` dominates `other`.
    pub fn dominates(&self, other: &Self) -> Result<bool, GamError> {
        if self.objectives_bps.is_empty()
            || self.objectives_bps.len() != other.objectives_bps.len()
        {
            return Err(GamError::Invariant(
                "Nsga3ParetoPoint objective vectors must be non-empty and equal length".into(),
            ));
        }
        if self.all_mandatory_gates_passed && !other.all_mandatory_gates_passed {
            return Ok(true);
        }
        if !self.all_mandatory_gates_passed && other.all_mandatory_gates_passed {
            return Ok(false);
        }
        let mut strictly_better = false;
        for (a, b) in self.objectives_bps.iter().zip(other.objectives_bps.iter()) {
            if a < b {
                return Ok(false);
            }
            if a > b {
                strictly_better = true;
            }
        }
        Ok(strictly_better)
    }
}

/// Rank-1 non-dominated frontier output from [`compute_pareto_frontier`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParetoFrontierReport {
    pub rank1_ids: Vec<String>,
    pub dominated_ids: Vec<String>,
    pub disqualified_ids: Vec<String>,
}

/// Compute Rank-1 gate-aware NSGA-III Pareto frontier over `points`.
pub fn compute_pareto_frontier(
    points: &[Nsga3ParetoPoint],
) -> Result<ParetoFrontierReport, GamError> {
    let mut seen = BTreeSet::new();
    let expected_dim = points.first().map(|p| p.objectives_bps.len()).unwrap_or(0);
    for p in points {
        if p.candidate_id.trim().is_empty() || !seen.insert(p.candidate_id.as_str()) {
            return Err(GamError::Invariant(format!(
                "duplicate or empty Pareto candidate_id '{}'",
                p.candidate_id
            )));
        }
        if expected_dim == 0 || p.objectives_bps.len() != expected_dim {
            return Err(GamError::Invariant(
                "all Nsga3ParetoPoint vectors must be non-empty and share the same dimension"
                    .into(),
            ));
        }
    }

    let mut rank1_ids = Vec::new();
    let mut dominated_ids = Vec::new();
    let mut disqualified_ids = Vec::new();
    for (i, cand) in points.iter().enumerate() {
        if !cand.all_mandatory_gates_passed {
            disqualified_ids.push(cand.candidate_id.clone());
            continue;
        }
        let mut is_dominated = false;
        for (j, other) in points.iter().enumerate() {
            if i != j && other.dominates(cand)? {
                is_dominated = true;
                break;
            }
        }
        if is_dominated {
            dominated_ids.push(cand.candidate_id.clone());
        } else {
            rank1_ids.push(cand.candidate_id.clone());
        }
    }
    Ok(ParetoFrontierReport {
        rank1_ids,
        dominated_ids,
        disqualified_ids,
    })
}

/// 10. Split conformal prediction interval plus GEV extreme-value tail check (Doc 16 §2 #12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConformalIntervalBps {
    pub lower_bps: u64,
    pub upper_bps: u64,
    pub nominal_coverage_bps: u64,
    pub gev_tail_p99_us: u64,
    pub gev_tail_limit_us: u64,
}

/// Evaluated conformal coverage and GEV frame-spike tail result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConformalCheckResult {
    pub observed_bps: u64,
    pub in_interval: bool,
    pub interval_width_bps: u64,
    pub gev_tail_within_limit: bool,
}

impl ConformalIntervalBps {
    /// Validate integer bounds and evaluate conformal inclusion and GEV tail ceiling.
    pub fn validate_and_evaluate(
        &self,
        observed_bps: u64,
    ) -> Result<ConformalCheckResult, GamError> {
        if self.lower_bps > self.upper_bps || self.upper_bps > BPS_ONE {
            return Err(GamError::Invariant(format!(
                "invalid ConformalIntervalBps [{}, {}] (must satisfy lower <= upper <= {})",
                self.lower_bps, self.upper_bps, BPS_ONE
            )));
        }
        if self.nominal_coverage_bps > BPS_ONE {
            return Err(GamError::Invariant(format!(
                "nominal_coverage_bps must be <= {}, got {}",
                BPS_ONE, self.nominal_coverage_bps
            )));
        }
        if self.gev_tail_limit_us < 1 {
            return Err(GamError::Invariant(
                "gev_tail_limit_us must be >= 1".into(),
            ));
        }
        Ok(ConformalCheckResult {
            observed_bps,
            in_interval: observed_bps >= self.lower_bps && observed_bps <= self.upper_bps,
            interval_width_bps: self.upper_bps - self.lower_bps,
            gev_tail_within_limit: self.gev_tail_p99_us <= self.gev_tail_limit_us,
        })
    }
}
