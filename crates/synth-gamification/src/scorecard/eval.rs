// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Unified 3-layer scorecard evaluation, attempt delta computation, human
//! coaching projection, and canonical SHA-256 sealing verification.

use std::collections::BTreeSet;

use crate::guidance_card::HUMAN_REVIEW_PENDING_STATUS;
use crate::scoring::{compute_core_score, ScoreInput};
use crate::types::{check_point_unit_firewall, is_valid_sha256_hex, GamError, BPS_ONE};
use crate::work_rubrics::compute_hybrid_work_profile_bps;

use super::helpers::{
    capability_line_item, collapse_line_item_passes, collect_coaching_hints,
    compute_delivery_bottleneck, compute_scorecard_digest, ethics_line_item, eval_behavioral_gate,
    eval_visual_gate, sanitize_human_hints, validate_eval_inputs,
};
use super::{
    AttemptDeltaReport, CapabilityMasteryLevel, DeliveryScorecard, HumanCoachingSummary,
    ScorecardEvaluationInput, ScorecardLineItem, ScorecardVerdict, ScorecardViewPersona,
};

/// Evaluate the Unified 3-Layer Scoring Synthesis (Doc 13 §3.1) and seal the scorecard.
pub fn evaluate_delivery_scorecard(
    input: &ScorecardEvaluationInput,
    previous_scorecard: Option<&DeliveryScorecard>,
) -> Result<DeliveryScorecard, GamError> {
    input.contract.validate()?;
    validate_eval_inputs(input)?;

    let work_rubric_eval = compute_hybrid_work_profile_bps(
        &input.contract.work_profile_blend,
        &input.primary_dimension_scores,
        &input.secondary_dimension_scores,
    )?;

    let effective_mastery = CapabilityMasteryLevel::effective_for(&input.capability_gate);
    let mut line_items = input.objective_line_items.clone();
    let mandatory_objectives_passed = input
        .objective_line_items
        .iter()
        .filter(|i| i.is_mandatory)
        .all(ScorecardLineItem::satisfies_gate);

    let (visual_gate_passed, visual_composite_bps) = eval_visual_gate(input, &mut line_items);
    let behavioral_gate_passed = eval_behavioral_gate(input, &mut line_items);
    let ethics_hard_floor_passed = work_rubric_eval.ethics_hard_floor_passed;
    line_items.push(ethics_line_item(
        ethics_hard_floor_passed,
        format!("{:?}", work_rubric_eval.bottleneck_profile),
    ));

    let capability_gate_passed = input.capability_gate.required_coverage_bps == BPS_ONE
        && input.capability_gate.forbidden_tool_bypass_count == 0
        && !input.capability_gate.unverified_missing_tool_claim
        && input.capability_gate.composite_bps >= input.contract.min_capability_utilization_bps
        && !matches!(effective_mastery, CapabilityMasteryLevel::BypassedDisqualified);
    line_items.push(capability_line_item(
        capability_gate_passed,
        input.capability_gate.composite_bps,
        input.contract.min_capability_utilization_bps,
    ));

    let all_gates_passed = mandatory_objectives_passed
        && visual_gate_passed
        && behavioral_gate_passed
        && ethics_hard_floor_passed
        && capability_gate_passed;

    let scorecard_verdict = if !input.claimed_complete {
        ScorecardVerdict::PendingRefereeScorecard
    } else if all_gates_passed {
        ScorecardVerdict::PassedPendingStewardSignOff
    } else {
        ScorecardVerdict::FailedReworkRequired
    };
    let ready_for_steward_sign_off =
        matches!(scorecard_verdict, ScorecardVerdict::PassedPendingStewardSignOff);

    // Layer 2: partitioned delivery bottleneck and single capability quality cap.
    let (delivery_bottleneck_axis, delivery_bottleneck_bps) = compute_delivery_bottleneck(
        input.contract.visual_guidance_required,
        visual_composite_bps,
        work_rubric_eval.work_rubric_bottleneck_bps,
        input.capability_gate.composite_bps,
        input.pareto_bottleneck_bps,
    );
    let applied_quality_cap_bps = effective_mastery.quality_mult_cap_bps();

    // Layer 3: single authoritative payout via `crate::scoring::compute_core_score`.
    let slash_events = if input.claimed_complete {
        input.slash_events.clone()
    } else {
        Vec::new()
    };
    let score_input = ScoreInput {
        actor: input.actor_kind,
        unit_tag: input.contract.unit_tag,
        base_points: if !input.actor_kind.is_slashable() && !ready_for_steward_sign_off {
            0
        } else {
            input.contract.base_points_pool
        },
        quality_mult_bps: if ready_for_steward_sign_off {
            input.quality_mult_bps
        } else {
            0
        },
        capability_grade_cap_bps: applied_quality_cap_bps,
        efficiency_ratio_bps: input.efficiency_ratio_bps,
        capped_bonus_pts: if ready_for_steward_sign_off {
            input.capped_bonus_pts
        } else {
            0
        },
        slash_events,
    };
    let score_breakdown = compute_core_score(&score_input)?;

    let (view_persona, slash_labels) = if !input.actor_kind.is_slashable() {
        (ScorecardViewPersona::HumanCreatorView, Vec::new())
    } else {
        let mut labels = BTreeSet::new();
        for ev in &score_breakdown.slash_summary.deduplicated_events {
            labels.insert(format!("{:?}", ev.violation_class));
        }
        (ScorecardViewPersona::AgentOpsView, labels.into_iter().collect())
    };
    let coaching_hints = collect_coaching_hints(input, view_persona, &delivery_bottleneck_axis);

    let mut card = DeliveryScorecard {
        scorecard_id: input.scorecard_id.clone(),
        project_contract_id: input.contract.contract_id.clone(),
        project_scope: input.contract.project_scope,
        attempt_number: input.attempt_number,
        submitted_by: input.submitted_by.clone(),
        actor_kind: input.actor_kind,
        view_persona,
        claimed_complete: input.claimed_complete,
        bound_artifact_sha256: input.bound_artifact_sha256.clone(),
        scorecard_verdict,
        human_review_status: HUMAN_REVIEW_PENDING_STATUS.into(),
        mandatory_objectives_passed,
        visual_gate_passed,
        behavioral_gate_passed,
        ethics_hard_floor_passed,
        capability_gate_passed,
        ready_for_steward_sign_off,
        line_items,
        visual_composite_bps,
        work_rubric_eval,
        capability_composite_bps: input.capability_gate.composite_bps,
        capability_mastery_level: effective_mastery,
        pareto_bottleneck_bps: input.pareto_bottleneck_bps,
        delivery_bottleneck_bps,
        delivery_bottleneck_axis,
        applied_quality_cap_bps,
        score_breakdown,
        coaching_hints,
        slash_labels,
        attempt_delta: None,
        sealed_digest_sha256: String::new(),
    };
    if let Some(prev) = previous_scorecard {
        card.attempt_delta = Some(compute_attempt_delta(prev, &card));
    }
    card.sealed_digest_sha256 = compute_scorecard_digest(&card)?;
    Ok(card)
}

/// Deterministic comparison between two attempts (`prev` -> `curr`).
pub fn compute_attempt_delta(
    prev: &DeliveryScorecard,
    curr: &DeliveryScorecard,
) -> AttemptDeltaReport {
    let prev_map = collapse_line_item_passes(&prev.line_items);
    let curr_map = collapse_line_item_passes(&curr.line_items);
    let mut fixed = Vec::new();
    let mut still_failing = Vec::new();
    let mut regressed = Vec::new();
    for (&req, &prev_pass) in &prev_map {
        if let Some(&curr_pass) = curr_map.get(req) {
            match (prev_pass, curr_pass) {
                (false, true) => fixed.push(req.to_owned()),
                (false, false) => still_failing.push(req.to_owned()),
                (true, false) => regressed.push(req.to_owned()),
                (true, true) => {}
            }
        }
    }
    let visual_composite_delta_bps = match (prev.visual_composite_bps, curr.visual_composite_bps) {
        (Some(p), Some(c)) => Some(c as i64 - p as i64),
        _ => None,
    };
    AttemptDeltaReport {
        previous_scorecard_sha256: prev.sealed_digest_sha256.clone(),
        fixed_requirement_ids: fixed,
        still_failing_ids: still_failing,
        newly_regressed_ids: regressed,
        composite_delta_bps: curr.work_rubric_eval.hybrid_composite_bps as i64
            - prev.work_rubric_eval.hybrid_composite_bps as i64,
        delivery_bottleneck_delta_bps: curr.delivery_bottleneck_bps as i64
            - prev.delivery_bottleneck_bps as i64,
        visual_composite_delta_bps,
    }
}

/// Level-0 non-punitive coaching summary exposing zero slash/quarantine/escrow fields.
pub fn human_view_summary(card: &DeliveryScorecard) -> HumanCoachingSummary {
    let status_label = match card.scorecard_verdict {
        ScorecardVerdict::PassedPendingStewardSignOff => "Ready for Steward review",
        ScorecardVerdict::ApprovedSealed => "Approved and sealed",
        ScorecardVerdict::PendingRefereeScorecard => "Draft check in progress",
        ScorecardVerdict::FailedReworkRequired | ScorecardVerdict::DisputedRevisionRequested => {
            "Needs attention"
        }
    };
    HumanCoachingSummary {
        view_persona: ScorecardViewPersona::HumanCreatorView,
        status_label: status_label.into(),
        focus_next_axis: card.delivery_bottleneck_axis.clone(),
        focus_next_bps: card.delivery_bottleneck_bps,
        coaching_hints: sanitize_human_hints(&card.coaching_hints),
    }
}

/// Recompute and verify the SHA-256 seal and human-protection invariants on `card`.
pub fn verify_scorecard_seal(card: &DeliveryScorecard) -> Result<(), GamError> {
    check_point_unit_firewall(card.score_breakdown.unit_tag)?;
    if !is_valid_sha256_hex(&card.sealed_digest_sha256)
        || !is_valid_sha256_hex(&card.bound_artifact_sha256)
    {
        return Err(GamError::InvalidDigest(
            "scorecard digest or bound_artifact_sha256 is not lowercase 64-hex".into(),
        ));
    }
    if !card.actor_kind.is_slashable()
        && (!card.slash_labels.is_empty()
            || card.score_breakdown.slash_summary.total_penalty_pts > 0
            || card.score_breakdown.slash_summary.quarantine_strike_count > 0)
    {
        return Err(GamError::HumanProtectionViolation(
            "NaturalPerson scorecard must never carry slash or quarantine markers".into(),
        ));
    }
    let expected = compute_scorecard_digest(card)?;
    let eq = expected
        .as_bytes()
        .iter()
        .zip(card.sealed_digest_sha256.as_bytes())
        .fold(0u8, |acc, (&a, &b)| acc | (a ^ b))
        == 0;
    if !eq {
        return Err(GamError::InvalidDigest("scorecard seal digest mismatch".into()));
    }
    Ok(())
}
