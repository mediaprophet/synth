// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Composable zero-float criteria DSL, adapter metric ingestion helpers, and
//! deterministic criterion evaluation across the 9 custom award archetypes.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{AwardArchetype, CustomAwardDefinition};
use crate::adapters::parity_harding::{HardingReport, Parity4ViewReport};
use crate::adapters::target_art::TargetArtParityReport;
use crate::proof_bundle::DeterministicProofBundle;
use crate::types::{
    check_point_unit_firewall, is_valid_sha256_hex, ActorKind, GamError, ProductionStage, UnitTag,
    BPS_ONE,
};

/// Exact integer/boolean comparison operator for custom award criteria.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CriteriaOp {
    Eq,
    Neq,
    Gte,
    Lte,
    Gt,
    Lt,
}

/// Typed zero-float metric value for award evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MetricValue {
    Bool(bool),
    U64(u64),
    I64(i64),
}

impl MetricValue {
    fn evaluate(self, op: CriteriaOp, target: MetricValue) -> bool {
        match (self, target) {
            (Self::Bool(a), Self::Bool(b)) => match op {
                CriteriaOp::Eq => a == b,
                CriteriaOp::Neq => a != b,
                _ => false,
            },
            (Self::U64(a), Self::U64(b)) => a.cmp(&b).is_match(op),
            (Self::I64(a), Self::I64(b)) => a.cmp(&b).is_match(op),
            (Self::U64(a), Self::I64(b)) => i128::from(a).cmp(&i128::from(b)).is_match(op),
            (Self::I64(a), Self::U64(b)) => i128::from(a).cmp(&i128::from(b)).is_match(op),
            _ => false,
        }
    }
}

trait OrdMatch {
    #[allow(clippy::wrong_self_convention)]
    fn is_match(self, op: CriteriaOp) -> bool;
}

impl OrdMatch for std::cmp::Ordering {
    fn is_match(self, op: CriteriaOp) -> bool {
        match op {
            CriteriaOp::Eq => self == Self::Equal,
            CriteriaOp::Neq => self != Self::Equal,
            CriteriaOp::Gte => self != Self::Less,
            CriteriaOp::Lte => self != Self::Greater,
            CriteriaOp::Gt => self == Self::Greater,
            CriteriaOp::Lt => self == Self::Less,
        }
    }
}

/// Single metric predicate clause.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetricClause {
    pub metric: String,
    pub op: CriteriaOp,
    pub value: MetricValue,
}

/// `at_least_k_of` combinator inside [`AwardCriteria`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtLeastKClauses {
    pub k: u32,
    pub clauses: Vec<MetricClause>,
}

/// Comparative delta requirement measured in exact signed integer basis points.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeltaClause {
    pub metric: String,
    pub min_delta_bps: i64,
}

/// Composable zero-float criteria DSL for custom award definitions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwardCriteria {
    #[serde(default)]
    pub require_verified_proof_bundle: bool,
    #[serde(default)]
    pub all_of: Vec<MetricClause>,
    #[serde(default)]
    pub any_of: Vec<MetricClause>,
    #[serde(default)]
    pub at_least_k_of: Option<AtLeastKClauses>,
    #[serde(default)]
    pub not_clauses: Vec<MetricClause>,
    #[serde(default)]
    pub required_objectives: Vec<String>,
    #[serde(default)]
    pub stage_in: Vec<ProductionStage>,
    #[serde(default)]
    pub min_distinct_stages: u8,
    #[serde(default)]
    pub min_streak_len: u32,
    #[serde(default)]
    pub delta_vs_baseline: Vec<DeltaClause>,
    #[serde(default)]
    pub max_league_rank: Option<u32>,
    #[serde(default)]
    pub min_league_percentile_bps: Option<u64>,
    #[serde(default)]
    pub require_before_after_proofs: bool,
    #[serde(default)]
    pub require_human_steward_signature: bool,
    #[serde(default)]
    pub reveal_criteria_opt_in: bool,
}

/// Before/after proof metadata enforcing anti-arsonist rules on `RestorationStewardship`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestorationEvidence {
    pub before_sha256: String,
    pub after_sha256: String,
    pub before_sealed_unix: u64,
    pub campaign_start_unix: u64,
    pub before_author_id: String,
    pub after_author_id: String,
    #[serde(default)]
    pub steward_debt_ticket_id: Option<String>,
}

/// Deterministic input snapshot evaluated against a [`CustomAwardDefinition`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AwardEvaluationContext {
    pub recipient_id: String,
    pub recipient_actor: ActorKind,
    pub unit_tag: UnitTag,
    pub proof_bundle_verified: bool,
    pub proof_bundle_digest: String,
    pub objective_base_points: Option<u128>,
    pub prior_bundle_awarded_pts: u128,
    pub prior_league_delta_bonus_pts: u128,
    pub metrics: BTreeMap<String, MetricValue>,
    pub completed_objectives_bps: BTreeMap<String, u64>,
    pub baseline_deltas_bps: BTreeMap<String, i64>,
    pub distinct_stages_passed: BTreeSet<ProductionStage>,
    pub consecutive_clean_runs: u32,
    pub league_rank: Option<u32>,
    pub league_percentile_bps: Option<u64>,
    pub qualified_artifact_sha256: Option<String>,
    pub ladder_progress_count: u64,
    pub restoration: Option<RestorationEvidence>,
    pub existing_grant_count: u32,
    pub timestamp_unix: u64,
}

impl Default for AwardEvaluationContext {
    fn default() -> Self {
        Self {
            recipient_id: String::new(),
            recipient_actor: ActorKind::ModelProcessAgent,
            unit_tag: UnitTag::ProductionPointUnit,
            proof_bundle_verified: false,
            proof_bundle_digest: String::new(),
            objective_base_points: None,
            prior_bundle_awarded_pts: 0,
            prior_league_delta_bonus_pts: 0,
            metrics: BTreeMap::new(),
            completed_objectives_bps: BTreeMap::new(),
            baseline_deltas_bps: BTreeMap::new(),
            distinct_stages_passed: BTreeSet::new(),
            consecutive_clean_runs: 0,
            league_rank: None,
            league_percentile_bps: None,
            qualified_artifact_sha256: None,
            ladder_progress_count: 0,
            restoration: None,
            existing_grant_count: 0,
            timestamp_unix: 0,
        }
    }
}

/// Populate standard metrics from a [`DeterministicProofBundle`].
pub fn insert_bundle_metrics(
    metrics: &mut BTreeMap<String, MetricValue>,
    bundle: &DeterministicProofBundle,
) {
    metrics.insert("holoV2SectionPresent".into(), MetricValue::Bool(bundle.holo_v2_section_present));
    metrics.insert("zeroJsEval".into(), MetricValue::Bool(bundle.zero_js_eval));
    if let Some(steps) = bundle.raymarch_max_steps {
        metrics.insert("raymarchMaxSteps".into(), MetricValue::U64(u64::from(steps)));
    }
    if let Some(ring_bps) = bundle.ring_budget_utilization_bps {
        metrics.insert("ringBudgetUtilizationBps".into(), MetricValue::U64(ring_bps));
    }
}

/// Populate visual parity metrics from a [`TargetArtParityReport`].
pub fn insert_target_art_metrics(
    metrics: &mut BTreeMap<String, MetricValue>,
    report: &TargetArtParityReport,
) {
    metrics.insert("targetArtParityPassed".into(), MetricValue::Bool(report.passed));
    metrics.insert("minSilhouetteIouBps".into(), MetricValue::U64(report.silhouette_iou_bps));
    metrics.insert("radianceParityBps".into(), MetricValue::U64(report.radiance_parity_bps));
    metrics.insert("colorDeltaE2000Milli".into(), MetricValue::U64(report.color_delta_e2000_milli));
}

/// Populate signed 4-view parity and Harding flash-rate metrics.
pub fn insert_parity_harding_metrics(
    metrics: &mut BTreeMap<String, MetricValue>,
    harding: &HardingReport,
    parity: &Parity4ViewReport,
) {
    metrics.insert("generalFlashPeakMilliHz".into(), MetricValue::U64(harding.general_flash_peak_milli_hz));
    metrics.insert("redFlashPeakMilliHz".into(), MetricValue::U64(harding.red_flash_peak_milli_hz));
    metrics.insert("luminanceJumpBps".into(), MetricValue::U64(harding.luminance_jump_bps));
    metrics.insert("mldsa65Signed".into(), MetricValue::Bool(parity.ml_dsa_65_sig_valid));
    metrics.insert("viewsMatched".into(), MetricValue::U64(u64::from(parity.views_matched)));
    metrics.insert("maxPixelDiffLsb".into(), MetricValue::U64(u64::from(parity.max_pixel_diff_lsb)));
}

fn eval_clause(clause: &MetricClause, metrics: &BTreeMap<String, MetricValue>) -> bool {
    metrics
        .get(&clause.metric)
        .is_some_and(|actual| actual.evaluate(clause.op, clause.value))
}

fn eval_boolean_metric_clauses(criteria: &AwardCriteria, metrics: &BTreeMap<String, MetricValue>) -> bool {
    if !criteria.all_of.iter().all(|c| eval_clause(c, metrics)) {
        return false;
    }
    if !criteria.any_of.is_empty() && !criteria.any_of.iter().any(|c| eval_clause(c, metrics)) {
        return false;
    }
    if let Some(at_least) = &criteria.at_least_k_of {
        let passed = at_least.clauses.iter().filter(|c| eval_clause(c, metrics)).count();
        if passed < at_least.k as usize {
            return false;
        }
    }
    !criteria.not_clauses.iter().any(|c| eval_clause(c, metrics))
}

fn has_any_metric_clause(criteria: &AwardCriteria) -> bool {
    !criteria.all_of.is_empty()
        || !criteria.any_of.is_empty()
        || criteria.at_least_k_of.as_ref().is_some_and(|a| !a.clauses.is_empty())
        || !criteria.not_clauses.is_empty()
}

fn check_restoration_evidence(ev: &RestorationEvidence) -> bool {
    if !is_valid_sha256_hex(&ev.before_sha256)
        || !is_valid_sha256_hex(&ev.after_sha256)
        || ev.before_sha256 == ev.after_sha256
    {
        return false;
    }
    let before_author = ev.before_author_id.trim().to_ascii_lowercase();
    let after_author = ev.after_author_id.trim().to_ascii_lowercase();
    if before_author.is_empty() || after_author.is_empty() || before_author == after_author {
        return false;
    }
    let has_ticket = ev.steward_debt_ticket_id.as_deref().is_some_and(|t| !t.trim().is_empty());
    ev.before_sealed_unix < ev.campaign_start_unix || has_ticket
}

/// Evaluate whether `ctx` satisfies `award` without issuing a grant.
///
/// `StewardCommendation` fails closed with `GamError::Invariant` because it may
/// only be issued through `grant_steward_commendation`.
pub fn evaluate_award_criteria(
    award: &CustomAwardDefinition,
    ctx: &AwardEvaluationContext,
) -> Result<bool, GamError> {
    check_point_unit_firewall(ctx.unit_tag)?;
    award.validate()?;
    if award.archetype == AwardArchetype::StewardCommendation {
        return Err(GamError::Invariant(
            "StewardCommendation requires grant_steward_commendation with QECP-87 signature".into(),
        ));
    }
    if ctx.recipient_id.trim().is_empty() {
        return Err(GamError::Invariant("recipient_id must not be empty".into()));
    }
    if !award.recipient_kind.permits(ctx.recipient_actor) {
        return Ok(false);
    }
    let max_grants = if award.repeatable {
        award.max_grants_per_recipient.unwrap_or(1)
    } else {
        1
    };
    if award.archetype != AwardArchetype::ProgressiveLadder && ctx.existing_grant_count >= max_grants
    {
        return Ok(false);
    }
    if !ctx.proof_bundle_verified || !is_valid_sha256_hex(&ctx.proof_bundle_digest) {
        return Ok(false);
    }
    if !eval_boolean_metric_clauses(&award.criteria, &ctx.metrics) {
        return Ok(false);
    }

    let ok = match award.archetype {
        AwardArchetype::MetricThreshold | AwardArchetype::DiscoveryExploration => {
            has_any_metric_clause(&award.criteria)
        }
        AwardArchetype::BundleCompletion => {
            let has_obj = !award.criteria.required_objectives.is_empty();
            let obj_ok = award
                .criteria
                .required_objectives
                .iter()
                .all(|id| ctx.completed_objectives_bps.get(id).copied() == Some(BPS_ONE));
            (has_obj || has_any_metric_clause(&award.criteria)) && obj_ok
        }
        AwardArchetype::ComparativeDelta => {
            let has_delta = !award.criteria.delta_vs_baseline.is_empty();
            let delta_ok = award.criteria.delta_vs_baseline.iter().all(|d| {
                ctx.baseline_deltas_bps.get(&d.metric).is_some_and(|actual| *actual >= d.min_delta_bps)
            });
            let rank_ok = match award.criteria.max_league_rank {
                None => true,
                Some(max_r) => ctx.league_rank.is_some_and(|r| r >= 1 && r <= max_r),
            };
            let pct_ok = match award.criteria.min_league_percentile_bps {
                None => true,
                Some(min_p) => ctx.league_percentile_bps.is_some_and(|p| p <= BPS_ONE && p >= min_p),
            };
            let has_cond = has_delta
                || award.criteria.max_league_rank.is_some()
                || award.criteria.min_league_percentile_bps.is_some()
                || has_any_metric_clause(&award.criteria);
            has_cond && delta_ok && rank_ok && pct_ok
        }
        AwardArchetype::StreakConsistency => {
            award.criteria.min_streak_len > 0 && ctx.consecutive_clean_runs >= award.criteria.min_streak_len
        }
        AwardArchetype::CrossStageCraft => {
            let required_present = award
                .criteria
                .stage_in
                .iter()
                .all(|s| ctx.distinct_stages_passed.contains(s));
            let min_req = if award.criteria.min_distinct_stages > 0 {
                usize::from(award.criteria.min_distinct_stages)
            } else if !award.criteria.stage_in.is_empty() {
                award.criteria.stage_in.len()
            } else {
                2
            };
            required_present && ctx.distinct_stages_passed.len() >= min_req
        }
        AwardArchetype::ProgressiveLadder => {
            award.ladder_steps.iter().any(|s| ctx.ladder_progress_count >= s.target_count)
        }
        AwardArchetype::RestorationStewardship => {
            ctx.restoration.as_ref().is_some_and(check_restoration_evidence)
        }
        AwardArchetype::StewardCommendation => false,
    };
    Ok(ok)
}
