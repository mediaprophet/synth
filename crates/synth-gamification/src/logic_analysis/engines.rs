// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Typed representations and pure-integer evaluators for QualiaDB's SMT, LTL/CTL,
//! Belnap paraconsistent, ATMS abductive, and VAF argumentation engines (Doc 16 §2).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::types::{is_valid_sha256_hex, ActorKind, GamError, SlashViolationClass};

/// 1. CDCL / SMT contract pre-flight satisfiability proof (Doc 16 §2 #3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmtContractProof {
    pub contract_id: String,
    pub smt_contract_satisfiable: bool,
    pub bound_contract_digest: String,
    pub unsat_core_constraints: Vec<String>,
}

impl SmtContractProof {
    /// Fail closed on malformed digest, empty ID, or unsatisfiable contract.
    pub fn validate(&self) -> Result<(), GamError> {
        if self.contract_id.trim().is_empty() {
            return Err(GamError::Invariant(
                "SmtContractProof contract_id must not be empty".into(),
            ));
        }
        if !is_valid_sha256_hex(&self.bound_contract_digest) {
            return Err(GamError::InvalidDigest(format!(
                "SmtContractProof '{}' bound_contract_digest is not lowercase 64-hex SHA-256",
                self.contract_id
            )));
        }
        if !self.smt_contract_satisfiable {
            let core = if self.unsat_core_constraints.is_empty() {
                "unspecified".to_owned()
            } else {
                self.unsat_core_constraints.join(", ")
            };
            return Err(GamError::Invariant(format!(
                "SMT contract '{}' is unsatisfiable (unsat core: {core})",
                self.contract_id
            )));
        }
        Ok(())
    }
}

/// 2. LTL / CTL temporal trace check (Doc 16 §2 #4, Rule `24b`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemporalFormulaCheck {
    pub formula_id: String,
    pub formula_expr: String,
    pub is_mandatory: bool,
    pub ltl_formula_satisfied: bool,
    pub violating_tick: Option<u64>,
}

/// Aggregated result of evaluating temporal checks under dual-mode actor protection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemporalCheckSummary {
    pub total_checks: usize,
    pub satisfied_checks: usize,
    pub failed_mandatory_ids: Vec<String>,
    pub all_mandatory_satisfied: bool,
    pub violations: Vec<SlashViolationClass>,
}

/// Evaluate LTL/CTL checks; Rule `24b` (`BehavioralContract`) applies strictly to AI.
pub fn evaluate_temporal_checks(
    checks: &[TemporalFormulaCheck],
    actor: ActorKind,
) -> Result<TemporalCheckSummary, GamError> {
    let mut satisfied = 0usize;
    let mut failed_mandatory_ids = Vec::new();
    for check in checks {
        if check.formula_id.trim().is_empty() || check.formula_expr.trim().is_empty() {
            return Err(GamError::Invariant(
                "TemporalFormulaCheck formula_id and formula_expr must not be empty".into(),
            ));
        }
        if check.ltl_formula_satisfied {
            satisfied += 1;
        } else if check.is_mandatory {
            failed_mandatory_ids.push(check.formula_id.clone());
        }
    }
    let all_mandatory_satisfied = failed_mandatory_ids.is_empty();
    let violations = if !all_mandatory_satisfied && actor.is_slashable() {
        vec![SlashViolationClass::BehavioralContract]
    } else {
        Vec::new()
    };
    Ok(TemporalCheckSummary {
        total_checks: checks.len(),
        satisfied_checks: satisfied,
        failed_mandatory_ids,
        all_mandatory_satisfied,
        violations,
    })
}

/// 3. Belnap four-valued paraconsistent truth lattice (Doc 16 §2 #10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BelnapTruthValue {
    True,
    False,
    Unknown,
    Both,
}

impl BelnapTruthValue {
    /// Returns `true` iff this value represents a paraconsistent contradiction (`Both`).
    pub fn has_paraconsistent_conflict(self) -> bool {
        matches!(self, Self::Both)
    }

    /// Returns `true` when contradiction or missing evidence warrants human review.
    pub fn requires_human_review(self) -> bool {
        matches!(self, Self::Both | Self::Unknown)
    }

    /// Knowledge-order lattice join (`Unknown < {True, False} < Both`), non-explosive.
    pub fn merge_belnap(self, other: Self) -> Self {
        match (self, other) {
            (Self::Unknown, x) | (x, Self::Unknown) => x,
            (Self::Both, _) | (_, Self::Both) => Self::Both,
            (Self::True, Self::True) => Self::True,
            (Self::False, Self::False) => Self::False,
            (Self::True, Self::False) | (Self::False, Self::True) => Self::Both,
        }
    }
}

/// Result of non-explosively merging multiple Belnap observations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BelnapMergeResult {
    pub merged: BelnapTruthValue,
    pub has_paraconsistent_conflict: bool,
    pub requires_human_review: bool,
    pub observation_count: usize,
    pub contradiction_inputs: usize,
}

/// Merge a slice of Belnap truth values non-explosively.
pub fn merge_belnap_evidence(values: &[BelnapTruthValue]) -> BelnapMergeResult {
    let mut merged = BelnapTruthValue::Unknown;
    let mut contradiction_inputs = 0usize;
    for v in values {
        if v.has_paraconsistent_conflict() {
            contradiction_inputs += 1;
        }
        merged = merged.merge_belnap(*v);
    }
    BelnapMergeResult {
        merged,
        has_paraconsistent_conflict: merged.has_paraconsistent_conflict(),
        requires_human_review: !values.is_empty() && merged.requires_human_review(),
        observation_count: values.len(),
        contradiction_inputs,
    }
}

/// 4. ATMS assumption-based justification node (Doc 16 §2 #9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtmsJustification {
    pub node_id: String,
    pub assumption_labels: BTreeSet<String>,
    pub derived_from_nodes: Vec<String>,
    pub is_contradiction: bool,
}

/// Minimal root-cause diagnosis collapsing correlated symptoms into root environments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtmsRootCauseReport {
    pub collapsed_symptom_count: usize,
    pub minimal_nogoods: Vec<BTreeSet<String>>,
    pub minimal_root_causes: BTreeSet<String>,
    pub minimal_root_cause_count: usize,
}

/// Compute minimal subsumption-reduced nogood environments and covering assumptions.
pub fn compute_atms_minimal_causes(
    justifications: &[AtmsJustification],
) -> Result<AtmsRootCauseReport, GamError> {
    let mut raw_nogoods: Vec<BTreeSet<String>> = Vec::new();
    for j in justifications {
        if j.node_id.trim().is_empty() {
            return Err(GamError::Invariant(
                "AtmsJustification node_id must not be empty".into(),
            ));
        }
        if j.is_contradiction {
            raw_nogoods.push(j.assumption_labels.clone());
        }
    }
    let collapsed_symptom_count = raw_nogoods.len();
    raw_nogoods.sort_by_key(|s| (s.len(), s.iter().cloned().collect::<Vec<_>>()));

    let mut minimal_nogoods: Vec<BTreeSet<String>> = Vec::new();
    for env in raw_nogoods {
        if !minimal_nogoods.iter().any(|existing| existing.is_subset(&env)) {
            minimal_nogoods.push(env);
        }
    }

    let mut minimal_root_causes = BTreeSet::new();
    for env in &minimal_nogoods {
        for label in env {
            minimal_root_causes.insert(label.clone());
        }
    }
    Ok(AtmsRootCauseReport {
        collapsed_symptom_count,
        minimal_root_cause_count: minimal_root_causes.len(),
        minimal_nogoods,
        minimal_root_causes,
    })
}

/// Attacking argument targeting a [`ValueArgumentCheck`] (Doc 16 §2 #8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValueAttack {
    pub attacker_id: String,
    pub attacker_value: String,
    pub attacker_priority: u64,
}

/// 5. Value-Based Argumentation Framework (VAF) preference check (Doc 16 §2 #8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValueArgumentCheck {
    pub argument_id: String,
    pub promoted_value: String,
    pub defender_priority: u64,
    pub attacked_by: Vec<ValueAttack>,
    pub blocks_acceptance_if_successful: bool,
}

/// Outcome of adjudicating a [`ValueArgumentCheck`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VafVerdict {
    Supported,
    TiePendingHumanReview,
    DefeatedByBlockingAttack,
    DefeatedNonBlocking,
}

/// Dialectical result containing winning/tied attacker IDs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValueArgumentResult {
    pub argument_id: String,
    pub verdict: VafVerdict,
    pub defeating_attackers: Vec<String>,
    pub tied_attackers: Vec<String>,
}

/// Adjudicate a VAF argument by strict integer priority comparison.
pub fn evaluate_value_argument(
    check: &ValueArgumentCheck,
) -> Result<ValueArgumentResult, GamError> {
    if check.argument_id.trim().is_empty() || check.promoted_value.trim().is_empty() {
        return Err(GamError::Invariant(
            "ValueArgumentCheck argument_id and promoted_value must not be empty".into(),
        ));
    }
    let mut defeating_attackers = Vec::new();
    let mut tied_attackers = Vec::new();
    for atk in &check.attacked_by {
        if atk.attacker_id.trim().is_empty() {
            return Err(GamError::Invariant(
                "ValueAttack attacker_id must not be empty".into(),
            ));
        }
        if atk.attacker_priority > check.defender_priority {
            defeating_attackers.push(atk.attacker_id.clone());
        } else if atk.attacker_priority == check.defender_priority {
            tied_attackers.push(atk.attacker_id.clone());
        }
    }
    let verdict = if !defeating_attackers.is_empty() {
        if check.blocks_acceptance_if_successful {
            VafVerdict::DefeatedByBlockingAttack
        } else {
            VafVerdict::DefeatedNonBlocking
        }
    } else if !tied_attackers.is_empty() {
        VafVerdict::TiePendingHumanReview
    } else {
        VafVerdict::Supported
    };
    Ok(ValueArgumentResult {
        argument_id: check.argument_id.clone(),
        verdict,
        defeating_attackers,
        tied_attackers,
    })
}
