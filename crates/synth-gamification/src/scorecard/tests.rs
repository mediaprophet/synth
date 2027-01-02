// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Unit and adversarial tests for `scorecard`.

use super::*;
use crate::behavior_harness::{
    evaluate_behavioral_suite, BehaviorCheckPayload, BehaviorPackId, BehavioralTestCase,
    BehavioralTestSuite, GroundingCheck, PlacementRegime, SemanticBindings,
    DEFAULT_FIXED_TIMESTEP_US,
};
use crate::guidance_card::{
    compute_visual_composite_bps, evaluate_visual_similarity, GuidanceBootstrapMode,
    GuidanceCardModality, VisualGuidanceCard, VisualSimilarityReport, HUMAN_REVIEW_PENDING_STATUS,
};
use crate::types::{GravityRegime, OriginalityPolarity, SlashViolationClass, WorkProfileId};
use crate::work_rubrics::{
    default_profile, EvaluationSource, ALL_META_DIMENSIONS,
};

fn mk_dim_scores(vals: [u64; 6]) -> Vec<MetaDimensionScore> {
    ALL_META_DIMENSIONS
        .iter()
        .copied()
        .zip(vals)
        .map(|(d, v)| MetaDimensionScore::new(d, v, EvaluationSource::AutomatedProbe))
        .collect()
}

pub(super) fn mk_contract(scope: ProjectScope, unit_tag: UnitTag) -> ProjectContract {
    ProjectContract {
        contract_id: "urn:synth:project:outback-ute-1974".into(),
        title: "1974 Australian Utility Vehicle — Outback Ute".into(),
        project_scope: scope,
        governs_entity: "urn:synth:asset:outback-ute-1974".into(),
        complexity_tier: ComplexityTier::TierLHero,
        unit_tag,
        base_points_pool: 1_000,
        par_token_budget: 25_000,
        license_spdx: "CC-BY-NC-ND-4.0".into(),
        attribution_notice: "Copyright (c) 2027 Timothy Charles Holborn".into(),
        work_profile_blend: WorkProfileBlend::single(default_profile(WorkProfileId::Spatial3DModel)).unwrap(),
        min_capability_utilization_bps: 7_500,
        visual_guidance_required: true,
        locked_guidance_card_sha256: None,
        behavioral_suite_required: true,
        human_review_required: true,
    }
}

pub(super) fn mk_visual(artifact_sha: &str, front: u64, multi: u64, oblique: u64, slices_ok: bool) -> VisualSimilarityVerdict {
    let card_sha = sha256_hex(b"ute-guidance-card");
    let card = VisualGuidanceCard {
        card_id: "urn:synth:guidance:outback-ute-1974".into(),
        bootstrap_mode: GuidanceBootstrapMode::IterativeBlockout,
        modality: GuidanceCardModality::MultiViewOrthographic,
        locked_card_sha256: card_sha.clone(),
        min_visual_similarity_bps: 8_500,
        slices_enabled: true,
        oblique_relight_required: true,
        jittered_slice_required: true,
        steward_locked: true,
    };
    let report = VisualSimilarityReport {
        card_sha256: card_sha,
        artifact_sha256: artifact_sha.into(),
        front_silhouette_iou_bps: front,
        multi_view_radiance_bps: multi,
        oblique_relight_consistency_bps: oblique,
        jittered_slice_containment_passed: slices_ok,
        slice_containment_passed: slices_ok,
        tile_triage_passed: true,
        inverted_normal_pixels: 0,
        composite_bps: compute_visual_composite_bps(front, multi, oblique),
    };
    evaluate_visual_similarity(&card, &report).unwrap()
}

fn mk_behavior(artifact_sha: &str, actor: ActorKind, pass: bool) -> BehavioralSimulationProofBundle {
    let suite = BehavioralTestSuite {
        bundle_id: "beh-bundle-1".into(),
        objective_id: "obj-1".into(),
        artifact_sha256: artifact_sha.into(),
        arena_id: "arena.b1_flat_and_grade10.v1".into(),
        arena_sha256: sha256_hex(b"arena-b1"),
        determinism_seed_hex: "517c000019740000deadbeef00000001".into(),
        fixed_timestep_us: DEFAULT_FIXED_TIMESTEP_US,
        gravity_regime: GravityRegime::EarthStandardG,
        actor_kind: actor,
        claimed_complete: true,
        semantic_bindings: SemanticBindings::default(),
        test_cases: vec![BehavioralTestCase {
            test_id: "beh-grounding".into(),
            behavior_pack_id: BehaviorPackId::B1_SpatialGrounding,
            is_mandatory: true,
            payload: BehaviorCheckPayload::Grounding(GroundingCheck {
                placement_regime: PlacementRegime::Grounded,
                gravity_regime: GravityRegime::EarthStandardG,
                max_subsurface_penetration_mm: if pass { 0 } else { 43 },
                max_ground_gap_mm: 2,
                settle_duration_ms: 2_000,
                final_tilt_drift_mrad: 10,
                final_linear_speed_mm_per_s: 0,
                scale_within_bounds: true,
                nan_inf_frames: 0,
                forced_floor_snapping_applied: false,
            }),
        }],
    };
    evaluate_behavioral_suite(&suite).unwrap()
}

fn mk_slash(id: &str, class: SlashViolationClass, pts: u128) -> SlashEvent {
    SlashEvent {
        event_id: id.into(),
        attempt_id: "att-1".into(),
        actor: ActorKind::ModelProcessAgent,
        violation_class: class,
        root_cause_key: id.into(),
        raw_penalty_pts: pts,
        quarantine_severe: true,
        evidence_digest_sha256: sha256_hex(id.as_bytes()),
    }
}

pub(super) fn mk_passing_input(actor: ActorKind, sha: &str) -> ScorecardEvaluationInput {
    ScorecardEvaluationInput {
        scorecard_id: "sc-2".into(),
        contract: mk_contract(ProjectScope::SingleAsset, UnitTag::ProductionPointUnit),
        attempt_number: 2,
        submitted_by: "agent-or-person-1".into(),
        actor_kind: actor,
        claimed_complete: true,
        bound_artifact_sha256: sha.into(),
        objective_line_items: vec![ScorecardLineItem {
            requirement_id: "obj-holo-v2".into(),
            is_mandatory: true,
            status: LineItemStatus::Pass,
            offending_subpart_id: None,
            delta_to_pass_text: None,
            remediation_action: None,
            diagnostic_artifact_uri: None,
            steward_attestation_did: None,
        }],
        visual_verdict: Some(mk_visual(sha, 9_280, 9_000, 8_800, true)),
        behavioral_bundle: Some(mk_behavior(sha, actor, true)),
        primary_dimension_scores: mk_dim_scores([9_300, 9_026, 9_100, 10_000, 9_250, 10_000]),
        secondary_dimension_scores: Vec::new(),
        capability_gate: CapabilityGateSummary {
            composite_bps: 9_624,
            required_coverage_bps: BPS_ONE,
            forbidden_tool_bypass_count: 0,
            dead_code_morphism_invocations: 0,
            unverified_missing_tool_claim: false,
            mastery_level: CapabilityMasteryLevel::ExemplaryFullSynthMastery,
            bound_artifact_sha256: Some(sha.into()),
            coaching_tips: vec!["Try validate_pbr_albedo for spectral balance.".into()],
        },
        pareto_bottleneck_bps: 9_400,
        quality_mult_bps: 14_000,
        efficiency_ratio_bps: BPS_ONE,
        capped_bonus_pts: 150,
        slash_events: Vec::new(),
    }
}

#[test]
fn unified_three_layer_payout_matches_doc13_and_prevents_double_counting() {
    let sha = sha256_hex(b"ute-attempt-2");
    let input = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    let card = evaluate_delivery_scorecard(&input, None).unwrap();

    assert_eq!(card.scorecard_verdict, ScorecardVerdict::PassedPendingStewardSignOff);
    assert!(card.ready_for_steward_sign_off);
    assert_eq!(card.human_review_status, HUMAN_REVIEW_PENDING_STATUS);
    assert_eq!(card.view_persona, ScorecardViewPersona::AgentOpsView);
    assert_eq!(card.work_rubric_eval.hybrid_composite_bps, 9_379);
    // visual = (3500*9280 + 3500*9000 + 3000*8800)/10000 = 9038; work_meta = 9026 -> bottleneck is work_meta!
    assert_eq!(card.visual_composite_bps, Some(9_038));
    assert_eq!(card.delivery_bottleneck_bps, 9_026);
    assert_eq!(card.delivery_bottleneck_axis, "work_meta");
    assert_eq!(card.applied_quality_cap_bps, None);
    // Doc 13 §3.4 exact payout parity: 1000 * 1.4x = 1400 + 150 = 1550 -> 620 / 930.
    assert_eq!(card.score_breakdown.gross_core_pts, 1_400);
    assert_eq!(card.score_breakdown.net_score_pts, 1_550);
    assert_eq!(card.score_breakdown.immediate_pts, 620);
    assert_eq!(card.score_breakdown.escrowed_pts, 930);
    assert!(verify_scorecard_seal(&card).is_ok());

    // Proficient caps quality at 12_500 without double-multiplying.
    let mut prof = input;
    prof.capability_gate.composite_bps = 8_500;
    prof.capability_gate.mastery_level = CapabilityMasteryLevel::ProficientWellUtilized;
    let prof_card = evaluate_delivery_scorecard(&prof, None).unwrap();
    assert_eq!(prof_card.applied_quality_cap_bps, Some(12_500));
    assert_eq!(prof_card.score_breakdown.effective_quality_mult_bps, 12_500);
    assert_eq!(prof_card.score_breakdown.gross_core_pts, 1_250);
    assert_eq!(prof_card.score_breakdown.net_score_pts, 1_400);
    assert_eq!(prof_card.score_breakdown.immediate_pts, 560);
    assert_eq!(prof_card.score_breakdown.escrowed_pts, 840);
}

#[test]
fn attempt_delta_tracks_fixed_still_failing_and_regressed() {
    let sha1 = sha256_hex(b"ute-attempt-1");
    let mut att1 = mk_passing_input(ActorKind::ModelProcessAgent, &sha1);
    att1.scorecard_id = "sc-1".into();
    att1.attempt_number = 1;
    att1.visual_verdict = Some(mk_visual(&sha1, 8_200, 8_000, 8_000, false));
    att1.behavioral_bundle = Some(mk_behavior(&sha1, ActorKind::ModelProcessAgent, false));
    att1.primary_dimension_scores = mk_dim_scores([8_000, 8_070, 8_000, 10_000, 8_000, 10_000]);
    att1.objective_line_items.push(ScorecardLineItem {
        requirement_id: "obj-always-fail".into(),
        is_mandatory: true,
        status: LineItemStatus::Fail,
        offending_subpart_id: None,
        delta_to_pass_text: None,
        remediation_action: None,
        diagnostic_artifact_uri: None,
        steward_attestation_did: None,
    });
    att1.slash_events = vec![
        mk_slash("s1", SlashViolationClass::TargetArtDivergence, 150),
        mk_slash("s2", SlashViolationClass::BehavioralContract, 150),
    ];

    let card1 = evaluate_delivery_scorecard(&att1, None).unwrap();
    assert_eq!(card1.scorecard_verdict, ScorecardVerdict::FailedReworkRequired);
    assert!(!card1.ready_for_steward_sign_off);
    assert_eq!(card1.score_breakdown.gross_core_pts, 0);
    assert_eq!(card1.score_breakdown.slash_summary.total_penalty_pts, 250);
    assert_eq!(card1.slash_labels.len(), 2);

    let sha2 = sha256_hex(b"ute-attempt-2");
    let mut att2 = mk_passing_input(ActorKind::ModelProcessAgent, &sha2);
    // Keep obj-always-fail failing, and regress obj-holo-v2!
    att2.objective_line_items[0].status = LineItemStatus::Fail;
    att2.objective_line_items.push(ScorecardLineItem {
        requirement_id: "obj-always-fail".into(),
        is_mandatory: true,
        status: LineItemStatus::Fail,
        offending_subpart_id: None,
        delta_to_pass_text: None,
        remediation_action: None,
        diagnostic_artifact_uri: None,
        steward_attestation_did: None,
    });
    let card2 = evaluate_delivery_scorecard(&att2, Some(&card1)).unwrap();
    let delta = card2.attempt_delta.as_ref().unwrap();
    assert_eq!(delta.previous_scorecard_sha256, card1.sealed_digest_sha256);
    assert_eq!(delta.fixed_requirement_ids, vec!["beh-grounding", "visual-guidance-card"]);
    assert_eq!(delta.still_failing_ids, vec!["obj-always-fail"]);
    assert_eq!(delta.newly_regressed_ids, vec!["obj-holo-v2"]);
    assert!(delta.composite_delta_bps > 0);
    assert_eq!(delta.visual_composite_delta_bps, Some(9_038 - 8_070));
}

#[test]
fn natural_person_scorecard_has_zero_slashes_and_clean_coaching_view() {
    let sha = sha256_hex(b"human-work");
    let mut input = mk_passing_input(ActorKind::NaturalPerson, &sha);
    input.capability_gate.coaching_tips = vec![
        "Try bake_mesh_maps_cage for crisp edge wear.".into(),
        "Beware slash or quarantine penalties!".into(),
    ];
    input.slash_events = vec![SlashEvent {
        event_id: "stray".into(),
        attempt_id: "att-2".into(),
        actor: ActorKind::NaturalPerson,
        violation_class: SlashViolationClass::FraudSpoofing,
        root_cause_key: "ignore".into(),
        raw_penalty_pts: 500,
        quarantine_severe: true,
        evidence_digest_sha256: sha256_hex(b"stray"),
    }];
    let card = evaluate_delivery_scorecard(&input, None).unwrap();
    assert_eq!(card.view_persona, ScorecardViewPersona::HumanCreatorView);
    assert!(card.slash_labels.is_empty());
    assert_eq!(card.score_breakdown.net_score_pts, 1_150);
    assert_eq!(card.score_breakdown.slash_summary.total_penalty_pts, 0);
    assert_eq!(card.score_breakdown.slash_summary.quarantine_strike_count, 0);
    assert_eq!(card.score_breakdown.slash_summary.rejected_human_slash_attempts, 1);

    let summary = human_view_summary(&card);
    assert_eq!(summary.view_persona, ScorecardViewPersona::HumanCreatorView);
    assert!(summary.coaching_hints.iter().all(|h| {
        let low = h.to_ascii_lowercase();
        !low.contains("slash") && !low.contains("quarantine") && !low.contains("penalt")
    }));
}

#[test]
fn rejects_ethics_failure_unit_conflation_swapped_artifact_and_tampered_seal() {
    let sha = sha256_hex(b"work-v1");
    let mut ethics_fail = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    ethics_fail.primary_dimension_scores[5].score_bps = 9_999;
    let card = evaluate_delivery_scorecard(&ethics_fail, None).unwrap();
    assert!(!card.ethics_hard_floor_passed);
    assert!(!card.ready_for_steward_sign_off);
    assert_eq!(card.scorecard_verdict, ScorecardVerdict::FailedReworkRequired);

    // Spoofed Exemplary mastery with forbidden bypass fails closed to BypassedDisqualified.
    let mut spoof_cap = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    spoof_cap.capability_gate.forbidden_tool_bypass_count = 1;
    let spoof_card = evaluate_delivery_scorecard(&spoof_cap, None).unwrap();
    assert!(!spoof_card.capability_gate_passed);
    assert_eq!(spoof_card.capability_mastery_level, CapabilityMasteryLevel::BypassedDisqualified);
    assert_eq!(spoof_card.applied_quality_cap_bps, Some(10_000));

    // Unit-tag firewall rejects FiduciarySettlementUnit and FiniteRecoveryShare.
    for tag in [UnitTag::FiduciarySettlementUnit, UnitTag::FiniteRecoveryShare] {
        let mut bad_unit = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
        bad_unit.contract.unit_tag = tag;
        assert!(matches!(
            evaluate_delivery_scorecard(&bad_unit, None),
            Err(GamError::UnitConflationViolation(_))
        ));
    }

    // Swapped artifact SHA between visual verdict and scorecard rejected.
    let mut swapped = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    swapped.visual_verdict = Some(mk_visual(&sha256_hex(b"other"), 9_500, 9_500, 9_500, true));
    assert!(matches!(
        evaluate_delivery_scorecard(&swapped, None),
        Err(GamError::InvalidDigest(_))
    ));

    // Seal tampering fails verification.
    let mut tampered = card;
    tampered.ethics_hard_floor_passed = true;
    tampered.ready_for_steward_sign_off = true;
    assert!(matches!(verify_scorecard_seal(&tampered), Err(GamError::InvalidDigest(_))));

    // NaturalPerson scorecard tampered with slash_labels fails HumanProtectionViolation.
    let mut human = evaluate_delivery_scorecard(&mk_passing_input(ActorKind::NaturalPerson, &sha), None).unwrap();
    human.slash_labels.push("BehavioralContract".into());
    assert!(matches!(verify_scorecard_seal(&human), Err(GamError::HumanProtectionViolation(_))));
}

#[test]
fn pending_draft_and_unbypassable_steward_gate() {
    let sha = sha256_hex(b"draft");
    let mut draft = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    draft.claimed_complete = false;
    draft.slash_events = vec![mk_slash("s1", SlashViolationClass::PrematureCompletion, 150)];
    let card = evaluate_delivery_scorecard(&draft, None).unwrap();
    assert_eq!(card.scorecard_verdict, ScorecardVerdict::PendingRefereeScorecard);
    assert!(!card.ready_for_steward_sign_off);
    assert_eq!(card.score_breakdown.slash_summary.total_penalty_pts, 0);

    draft.contract.human_review_required = false;
    assert!(matches!(evaluate_delivery_scorecard(&draft, None), Err(GamError::Invariant(_))));
}

#[test]
fn hybrid_publication_scorecard_and_bottleneck_axes() {
    let sha = sha256_hex(b"kangaroo-entry-and-specimen");
    let mut input = mk_passing_input(ActorKind::ModelProcessAgent, &sha);
    input.contract = mk_contract(ProjectScope::Publication, UnitTag::ProductionPointUnit);
    input.contract.work_profile_blend = WorkProfileBlend::pair(
        default_profile(WorkProfileId::EncyclopediaReference),
        7_000,
        default_profile(WorkProfileId::Spatial3DModel)
            .with_polarity(OriginalityPolarity::FidelityLocked),
        3_000,
    )
    .unwrap();
    input.primary_dimension_scores = mk_dim_scores([9_200, 9_400, 8_800, 9_800, 9_300, 10_000]);
    input.secondary_dimension_scores = vec![mk_dim_scores([9_240, 9_100, 9_000, 9_500, 9_000, 10_000])];
    input.pareto_bottleneck_bps = 8_200;
    input.contract.visual_guidance_required = true;
    input.visual_verdict = Some(mk_visual(&sha, 9_200, 9_100, 8_900, true));

    let card = evaluate_delivery_scorecard(&input, None).unwrap();
    assert_eq!(card.project_scope, ProjectScope::Publication);
    assert_eq!(card.work_rubric_eval.hybrid_composite_bps, 9_396);
    assert_eq!(card.work_rubric_eval.work_rubric_bottleneck_bps, 8_800);
    assert_eq!(card.delivery_bottleneck_axis, "pareto");
    assert_eq!(card.delivery_bottleneck_bps, 8_200);
    assert!(verify_scorecard_seal(&card).is_ok());

    // Capability bottleneck selected when lowest.
    input.pareto_bottleneck_bps = 9_500;
    input.capability_gate.composite_bps = 7_600;
    input.capability_gate.mastery_level = CapabilityMasteryLevel::ProficientWellUtilized;
    let cap_card = evaluate_delivery_scorecard(&input, None).unwrap();
    assert_eq!(cap_card.delivery_bottleneck_axis, "capability");
    assert_eq!(cap_card.delivery_bottleneck_bps, 7_600);
    assert_eq!(cap_card.applied_quality_cap_bps, Some(12_500));

    // Visual missing when required fails gate and sets bottleneck to visual = 0 bps.
    input.visual_verdict = None;
    let miss_vis = evaluate_delivery_scorecard(&input, None).unwrap();
    assert!(!miss_vis.visual_gate_passed);
    assert_eq!(miss_vis.delivery_bottleneck_axis, "visual");
    assert_eq!(miss_vis.delivery_bottleneck_bps, 0);
}
