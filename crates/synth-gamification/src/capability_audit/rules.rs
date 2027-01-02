// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! N3 Rules `23a`–`23d` & `P6` evaluation, natural-person coaching tips, and
//! deterministic SHA-256 report sealing for `capability_audit`.

use std::collections::BTreeSet;

use crate::types::{sha256_hex, ActorKind, SlashViolationClass, BPS_ONE};

use super::schema::{
    CapabilityAuditInput, CapabilityExpectation, CapabilityMasteryGrade, CapabilityObligationTier,
    CapabilityRuleEvaluation, MissedCapabilityFinding, TaskCapabilityProfile, ToolProficiencyLevel,
    AWARD_CODE_FULL_SYNTH_MASTERY, RULE_P6_MIN_COMPOSITE_BPS,
};
use super::scoring::capability_id_matches;

#[allow(clippy::too_many_arguments)]
pub(crate) fn evaluate_rules(
    actor: ActorKind,
    claimed_complete: bool,
    min_floor_bps: u64,
    composite_bps: u64,
    req_cov_bps: u64,
    forbidden_bypasses: u64,
    dead_code_count: u64,
    unverified_missing_claim: bool,
    grade: CapabilityMasteryGrade,
    missed: &[MissedCapabilityFinding],
    active_exps: &[&CapabilityExpectation],
    corroborated: &[(String, ToolProficiencyLevel, u64)],
) -> CapabilityRuleEvaluation {
    let p6_ok = composite_bps >= RULE_P6_MIN_COMPOSITE_BPS
        && req_cov_bps == BPS_ONE
        && forbidden_bypasses == 0
        && dead_code_count == 0
        && !unverified_missing_claim;
    let eligible_award_code = p6_ok.then(|| AWARD_CODE_FULL_SYNTH_MASTERY.to_owned());

    if !actor.is_slashable() {
        let mut tips: Vec<String> = missed
            .iter()
            .take(3)
            .map(|m| format!("Try {} — {}", m.suggested_tool_or_morphism_id, m.remediation_hint))
            .collect();
        if tips.len() < 3 {
            for e in active_exps {
                if e.obligation_tier == CapabilityObligationTier::OptionalMastery
                    && !corroborated
                        .iter()
                        .any(|(id, _, _)| capability_id_matches(&e.capability_id, id))
                {
                    tips.push(format!("Explore {} — {}", e.capability_id, e.remediation_hint));
                    if tips.len() >= 3 {
                        break;
                    }
                }
            }
        }
        return CapabilityRuleEvaluation {
            triggered_rules: Vec::new(),
            violation_classes: Vec::new(),
            unsubstantiated_claim_flag: false,
            recommended_slash_pts: 0,
            quarantine_severe: false,
            rule_p6_full_synth_mastery_eligible: p6_ok,
            eligible_award_code,
            show_disqualification_banner: false,
            human_coaching_tips: tips,
        };
    }

    let mut triggered = Vec::new();
    let mut violations = BTreeSet::new();
    let mut flag = false;
    let mut severe = false;
    if claimed_complete {
        if req_cov_bps < BPS_ONE {
            triggered.push("Rule 23a".to_owned());
            violations.insert(SlashViolationClass::CapabilityUnderutilization);
            flag = true;
        }
        if forbidden_bypasses > 0 {
            triggered.push("Rule 23b".to_owned());
            violations.insert(SlashViolationClass::CapabilityUnderutilization);
            flag = true;
            severe = true;
        }
        if unverified_missing_claim {
            triggered.push("Rule 23c".to_owned());
            violations.insert(SlashViolationClass::CapabilityUnderutilization);
            flag = true;
            severe = true;
        }
        if composite_bps < min_floor_bps {
            triggered.push("Rule 23d".to_owned());
            violations.insert(SlashViolationClass::CapabilityUnderutilization);
        }
    }
    let recommended_slash_pts = if severe {
        150
    } else if !violations.is_empty() {
        100
    } else {
        0
    };
    CapabilityRuleEvaluation {
        triggered_rules: triggered,
        violation_classes: violations.into_iter().collect(),
        unsubstantiated_claim_flag: flag,
        recommended_slash_pts,
        quarantine_severe: severe,
        rule_p6_full_synth_mastery_eligible: p6_ok,
        eligible_award_code,
        show_disqualification_banner: grade == CapabilityMasteryGrade::Bypassed_Disqualified,
        human_coaching_tips: Vec::new(),
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn seal_report_digest(
    profile: &TaskCapabilityProfile,
    input: &CapabilityAuditInput,
    discovery: u64,
    req_cov: u64,
    exp_cov: u64,
    quality: u64,
    precision: u64,
    composite: u64,
    bypasses: u64,
    dead_code: u64,
) -> String {
    let payload = format!(
        "synthg:cap-report/v1|{}|{}|{:?}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        profile.profile_id,
        input.bound_artifact_sha256,
        input.actor,
        input.claimed_complete,
        discovery,
        req_cov,
        exp_cov,
        quality,
        precision,
        composite,
        bypasses,
        dead_code,
        input.discovery.unverified_missing_tool_claim
    );
    sha256_hex(payload.as_bytes())
}
