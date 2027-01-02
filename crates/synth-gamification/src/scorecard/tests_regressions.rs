// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Regression tests for Wave 4 audit fixes `W4-SC-01` and `W4-SC-02`.

use super::tests::mk_passing_input;
use super::*;
use crate::capability_audit::{
    CapabilityMasteryGrade, CapabilityRuleEvaluation, CapabilityUtilizationReport, TaskArchetype,
};

fn mk_cap_report(
    sha: &str,
    composite_bps: u64,
    dead_code: u64,
    grade: CapabilityMasteryGrade,
) -> CapabilityUtilizationReport {
    CapabilityUtilizationReport {
        evaluates_capability_profile: "cap-prof-1".into(),
        archetype: TaskArchetype::HeroMadeWorld3D,
        actor: ActorKind::ModelProcessAgent,
        claimed_complete: true,
        bound_artifact_sha256: sha.into(),
        discovery_discipline_bps: BPS_ONE,
        required_coverage_bps: BPS_ONE,
        expected_breadth_bps: BPS_ONE,
        core_mean_quality_bps: composite_bps,
        optional_mastery_uplift_bps: 0,
        invocation_quality_bps: composite_bps,
        tool_precision_bps: composite_bps,
        capability_utilization_composite_bps: composite_bps,
        capability_mastery_grade: grade,
        dead_code_morphism_invocations: dead_code,
        forbidden_tool_bypass_count: 0,
        unapproved_external_inputs: Vec::new(),
        unverified_missing_tool_claim: false,
        waived_expected_ids: Vec::new(),
        tool_ratings: Vec::new(),
        missed_capabilities: Vec::new(),
        rule_evaluation: CapabilityRuleEvaluation {
            triggered_rules: Vec::new(),
            violation_classes: Vec::new(),
            unsubstantiated_claim_flag: false,
            recommended_slash_pts: 0,
            quarantine_severe: false,
            rule_p6_full_synth_mastery_eligible: false,
            eligible_award_code: None,
            show_disqualification_banner: false,
            human_coaching_tips: vec!["Wire unused morphisms directly into outputs.".into()],
        },
        report_digest_sha256: sha256_hex(b"cap-report"),
    }
}

#[test]
fn dead_code_morphism_invocations_downgrade_exemplary_and_proficient_to_10000_cap() {
    let sha = sha256_hex(b"dead-code-artifact");

    // Spoofed Exemplary with composite 9_100 and 6 dead-code calls caps down to 10_000.
    let mut ex = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    ex.capability_gate.composite_bps = 9_100;
    ex.capability_gate.dead_code_morphism_invocations = 6;
    ex.capability_gate.mastery_level = CapabilityMasteryLevel::ExemplaryFullSynthMastery;
    let ex_card = evaluate_delivery_scorecard(&ex, None).unwrap();
    assert_eq!(
        ex_card.capability_mastery_level,
        CapabilityMasteryLevel::PartialUnderutilized
    );
    assert_eq!(ex_card.applied_quality_cap_bps, Some(BPS_ONE));
    assert_eq!(ex_card.score_breakdown.effective_quality_mult_bps, BPS_ONE);
    assert_eq!(ex_card.score_breakdown.gross_core_pts, 1_000);
    assert!(verify_scorecard_seal(&ex_card).is_ok());

    // Proficient (8_500 bps) with even 1 dead-code call also caps down to 10_000 (not 12_500).
    let mut prof = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    prof.capability_gate.composite_bps = 8_500;
    prof.capability_gate.dead_code_morphism_invocations = 1;
    prof.capability_gate.mastery_level = CapabilityMasteryLevel::ProficientWellUtilized;
    prof.quality_mult_bps = 12_500;
    let prof_card = evaluate_delivery_scorecard(&prof, None).unwrap();
    assert_eq!(
        prof_card.capability_mastery_level,
        CapabilityMasteryLevel::PartialUnderutilized
    );
    assert_eq!(prof_card.applied_quality_cap_bps, Some(BPS_ONE));
    assert_eq!(prof_card.score_breakdown.effective_quality_mult_bps, BPS_ONE);

    // effective_for must never upgrade a stricter upstream mastery grade.
    let mut stricter = prof.capability_gate.clone();
    stricter.dead_code_morphism_invocations = 0;
    stricter.mastery_level = CapabilityMasteryLevel::BypassedDisqualified;
    assert_eq!(
        CapabilityMasteryLevel::effective_for(&stricter),
        CapabilityMasteryLevel::BypassedDisqualified
    );
}

#[test]
fn capability_utilization_report_conversion_preserves_fields_and_artifact_binding() {
    let sha = sha256_hex(b"cap-from-report");
    let other_sha = sha256_hex(b"cap-other-artifact");

    let report = mk_cap_report(&sha, 9_100, 6, CapabilityMasteryGrade::Proficient_WellUtilized);
    let summary = CapabilityGateSummary::from(&report);
    assert_eq!(summary.composite_bps, 9_100);
    assert_eq!(summary.required_coverage_bps, BPS_ONE);
    assert_eq!(summary.forbidden_tool_bypass_count, 0);
    assert_eq!(summary.dead_code_morphism_invocations, 6);
    assert!(!summary.unverified_missing_tool_claim);
    assert_eq!(summary.mastery_level, CapabilityMasteryLevel::ProficientWellUtilized);
    assert_eq!(summary.bound_artifact_sha256.as_deref(), Some(sha.as_str()));
    assert_eq!(summary.coaching_tips.len(), 1);

    let mut input = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    input.capability_gate = summary;
    let card = evaluate_delivery_scorecard(&input, None).unwrap();
    assert_eq!(card.applied_quality_cap_bps, Some(BPS_ONE));
    assert_eq!(
        card.capability_mastery_level,
        CapabilityMasteryLevel::PartialUnderutilized
    );

    // Artifact mismatch, empty string, and uppercase hex all fail closed.
    for bad in [other_sha, String::new(), sha.to_ascii_uppercase()] {
        let mut mismatch = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
        mismatch.capability_gate.bound_artifact_sha256 = Some(bad);
        assert!(matches!(
            evaluate_delivery_scorecard(&mismatch, None),
            Err(GamError::InvalidDigest(_))
        ));
    }

    // Saturating conversion ensures huge u64 values never wrap to 0.
    let mut wrap_report = mk_cap_report(&sha, 9_500, 1u64 << 32, CapabilityMasteryGrade::Exemplary_FullSynthMastery);
    let wrapped = CapabilityGateSummary::from(&wrap_report);
    assert_eq!(wrapped.dead_code_morphism_invocations, u32::MAX);
    wrap_report.dead_code_morphism_invocations = u64::MAX;
    assert_eq!(
        CapabilityGateSummary::from(&wrap_report).dead_code_morphism_invocations,
        u32::MAX
    );

    // Legacy JSON omitting new defaulted fields deserializes cleanly.
    let legacy_json = r#"{
        "composite_bps": 9200,
        "required_coverage_bps": 10000,
        "forbidden_tool_bypass_count": 0,
        "unverified_missing_tool_claim": false,
        "mastery_level": "ExemplaryFullSynthMastery"
    }"#;
    let legacy: CapabilityGateSummary = serde_json::from_str(legacy_json).unwrap();
    assert_eq!(legacy.dead_code_morphism_invocations, 0);
    assert_eq!(legacy.bound_artifact_sha256, None);
    let mut legacy_input = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    legacy_input.capability_gate = legacy;
    assert!(evaluate_delivery_scorecard(&legacy_input, None).is_ok());
}

#[test]
fn mandatory_waived_line_item_requires_valid_steward_attestation() {
    let sha = sha256_hex(b"waiver-check");
    assert!(!LineItemStatus::Waived.is_gate_passing());

    for bad_did in [
        None,
        Some(String::new()),
        Some("   ".into()),
        Some("did:qi:".into()),
        Some("did:ai:agent-1".into()),
        Some("did:qi:bad did".into()),
    ] {
        let mut input = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
        input.objective_line_items[0].status = LineItemStatus::Waived;
        input.objective_line_items[0].steward_attestation_did = bad_did;
        assert!(!input.objective_line_items[0].satisfies_gate());
        assert!(matches!(
            evaluate_delivery_scorecard(&input, None),
            Err(GamError::Invariant(_))
        ));
    }

    // Valid natural-person did:qi attestation allows mandatory Waived.
    let mut attested = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    attested.objective_line_items[0].status = LineItemStatus::Waived;
    attested.objective_line_items[0].steward_attestation_did = Some("did:qi:steward-alice".into());
    assert!(attested.objective_line_items[0].satisfies_gate());
    let card = evaluate_delivery_scorecard(&attested, None).unwrap();
    assert!(card.mandatory_objectives_passed);
    assert!(card.ready_for_steward_sign_off);

    // Optional Waived item passes without steward attestation.
    let mut opt = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    opt.objective_line_items.push(ScorecardLineItem {
        requirement_id: "opt-bonus".into(),
        is_mandatory: false,
        status: LineItemStatus::Waived,
        offending_subpart_id: None,
        delta_to_pass_text: None,
        remediation_action: None,
        diagnostic_artifact_uri: None,
        steward_attestation_did: None,
    });
    assert!(opt.objective_line_items[1].satisfies_gate());
    assert!(evaluate_delivery_scorecard(&opt, None).is_ok());

    // Direct delta comparison treats unattested mandatory Waived as failing.
    let mut prev = card.clone();
    let mut curr = card;
    curr.line_items[0].steward_attestation_did = None;
    prev.sealed_digest_sha256 = sha256_hex(b"prev");
    let delta = compute_attempt_delta(&prev, &curr);
    assert_eq!(delta.newly_regressed_ids, vec!["obj-holo-v2"]);
}

#[test]
fn visual_similarity_verdict_consistency_and_card_pinning_fail_closed() {
    let sha = sha256_hex(b"visual-consistency");
    let pinned_card_sha = sha256_hex(b"ute-guidance-card");

    // Contradictory passed vs trigger flags.
    let mut bad_shader = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    let v = bad_shader.visual_verdict.as_mut().unwrap();
    v.triggers_shader_bypass = true;
    v.passed = true;
    assert!(matches!(
        evaluate_delivery_scorecard(&bad_shader, None),
        Err(GamError::Invariant(_))
    ));

    let mut bad_div = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    let v = bad_div.visual_verdict.as_mut().unwrap();
    v.triggers_target_art_divergence = true;
    v.passed = true;
    assert!(matches!(
        evaluate_delivery_scorecard(&bad_div, None),
        Err(GamError::Invariant(_))
    ));

    let mut bad_false = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    bad_false.visual_verdict.as_mut().unwrap().passed = false;
    assert!(matches!(
        evaluate_delivery_scorecard(&bad_false, None),
        Err(GamError::Invariant(_))
    ));

    // Composite BPS bounds and effective <= recomputed.
    let mut over_recomp = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    over_recomp.visual_verdict.as_mut().unwrap().recomputed_composite_bps = BPS_ONE + 1;
    assert!(matches!(
        evaluate_delivery_scorecard(&over_recomp, None),
        Err(GamError::Invariant(_))
    ));

    let mut over_eff = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    let v = over_eff.visual_verdict.as_mut().unwrap();
    v.effective_composite_bps = v.recomputed_composite_bps + 1;
    assert!(matches!(
        evaluate_delivery_scorecard(&over_eff, None),
        Err(GamError::Invariant(_))
    ));

    // Empty card_id and malformed card_sha256.
    let mut empty_id = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    empty_id.visual_verdict.as_mut().unwrap().card_id = "  ".into();
    assert!(matches!(
        evaluate_delivery_scorecard(&empty_id, None),
        Err(GamError::Invariant(_))
    ));

    let mut bad_card_hex = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    bad_card_hex.visual_verdict.as_mut().unwrap().card_sha256 = "not-a-digest".into();
    assert!(matches!(
        evaluate_delivery_scorecard(&bad_card_hex, None),
        Err(GamError::InvalidDigest(_))
    ));

    // Contract card digest pinning rejects mismatch and malformed pins, accepts match.
    let mut pin_ok = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    pin_ok.contract.locked_guidance_card_sha256 = Some(pinned_card_sha);
    assert!(evaluate_delivery_scorecard(&pin_ok, None).is_ok());

    let mut pin_mismatch = pin_ok.clone();
    pin_mismatch.contract.locked_guidance_card_sha256 = Some(sha256_hex(b"other-card"));
    assert!(matches!(
        evaluate_delivery_scorecard(&pin_mismatch, None),
        Err(GamError::InvalidDigest(_))
    ));

    let mut pin_bad_hex = pin_ok;
    pin_bad_hex.contract.locked_guidance_card_sha256 = Some("BAD".into());
    assert!(matches!(
        evaluate_delivery_scorecard(&pin_bad_hex, None),
        Err(GamError::InvalidDigest(_))
    ));
}
