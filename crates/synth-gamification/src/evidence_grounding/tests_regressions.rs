// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Regression tests for `GAM-AUD-W6` findings `W6-EVD-01` and `W6-EVD-02`.

use super::*;
use crate::logic_analysis::SubjectiveLogicOpinion;
use crate::types::{sha256_hex, ActorKind, EvidenceProfileKind, GamError, SlashViolationClass, BPS_ONE};

fn make_input(actor: ActorKind) -> EvidenceGroundingInput {
    EvidenceGroundingInput {
        actor,
        claimed_complete: true,
        verified: true,
        bound_evidence_q42_sha256: sha256_hex(b"reg-q42"),
        bound_artifact_sha256: sha256_hex(b"reg-art"),
        evidence_collection_completeness_bps: 9_600,
        evidence_constraint_consumption_bps: 9_500,
        evidence_output_conformance_bps: 9_600,
        evidence_source_diversity_bps: 9_200,
        josang_opinion: Some(SubjectiveLogicOpinion::new(9_120, 240, 640, 5_000).unwrap()),
        belnap_both_contradictions: 0,
        dem_elevation_rmse_mm: Some(200),
        watercourse_alignment_bps: Some(9_200),
        placed_taxa: Vec::new(),
        composed_assets: Vec::new(),
        precomputed_non_native_species_violation_count: 0,
        precomputed_anachronism_violation_count: 0,
        binding_assertions: vec![EvidenceBindingAssertion {
            parameter_id: "height_mm".into(),
            q42_assertion_iri: "urn:q42:height".into(),
            queried_in_tool_trace: true,
            verified_on_output: true,
        }],
    }
}

fn binding(param: &str, iri: &str, queried: bool, verified: bool) -> EvidenceBindingAssertion {
    EvidenceBindingAssertion {
        parameter_id: param.into(),
        q42_assertion_iri: iri.into(),
        queried_in_tool_trace: queried,
        verified_on_output: verified,
    }
}

#[test]
fn duplicate_binding_assertions_rejected_after_trimming() {
    let profile = EvidenceVaultProfile::default_for_kind("p", EvidenceProfileKind::SpeciesTaxon);
    let mut exact_dup = make_input(ActorKind::ModelProcessAgent);
    exact_dup.binding_assertions = vec![
        binding("height_mm", "urn:q42:height", true, true),
        binding("height_mm", "urn:q42:height", true, true),
        binding("mass_g", "urn:q42:mass", false, false),
    ];
    assert!(matches!(
        evaluate_evidence_grounding(&profile, &exact_dup),
        Err(GamError::Invariant(msg)) if msg.contains("duplicate EvidenceBindingAssertion")
    ));

    let mut ws_dup = make_input(ActorKind::ModelProcessAgent);
    ws_dup.binding_assertions = vec![
        binding("height_mm", "urn:q42:height", true, true),
        binding("  height_mm\t", " urn:q42:height ", true, true),
        binding("mass_g", "urn:q42:mass", false, false),
    ];
    assert!(matches!(
        evaluate_evidence_grounding(&profile, &ws_dup),
        Err(GamError::Invariant(msg)) if msg.contains("duplicate EvidenceBindingAssertion")
    ));
}

#[test]
fn empty_bindings_cannot_claim_high_consumption_for_ai() {
    let profile = EvidenceVaultProfile::default_for_kind("p", EvidenceProfileKind::SpeciesTaxon);
    let mut spoof = make_input(ActorKind::ModelProcessAgent);
    spoof.evidence_constraint_consumption_bps = 9_500;
    spoof.binding_assertions.clear();
    let res = evaluate_evidence_grounding(&profile, &spoof).unwrap();
    assert!(!res.passed);
    assert_eq!(res.report.binding_assertions_total, 0);
    assert_eq!(res.report.evidence_constraint_consumption_bps, 0);
    assert_eq!(res.triggered_rules, vec!["Rule 25a"]);
    assert_eq!(res.violations, vec![SlashViolationClass::EvidenceNeglect]);
    assert!(res.unsubstantiated_claim_flag);
    assert_eq!(res.slash_points, EVIDENCE_NEGLECT_SLASH_PTS);
    assert!(res.quarantine_severe);
    assert!(res.eligible_award_code.is_none());

    // Even with min_evidence_consumption_bps == 0, composite cannot reach Rule P7 (max 7000 bps).
    let mut zero_min = EvidenceVaultProfile::default_for_kind("z", EvidenceProfileKind::SpeciesTaxon);
    zero_min.min_evidence_consumption_bps = 0;
    let mut spoof_max = spoof.clone();
    spoof_max.evidence_collection_completeness_bps = BPS_ONE;
    spoof_max.evidence_constraint_consumption_bps = BPS_ONE;
    spoof_max.evidence_output_conformance_bps = BPS_ONE;
    spoof_max.evidence_source_diversity_bps = BPS_ONE;
    let z_res = evaluate_evidence_grounding(&zero_min, &spoof_max).unwrap();
    assert_eq!(z_res.report.evidence_constraint_consumption_bps, 0);
    assert_eq!(z_res.report.evidence_utilization_composite_bps, 7_000);
    assert!(z_res.eligible_award_code.is_none());

    // Draft (claimed_complete == false) is not capped to 0 and incurs zero slashes.
    let mut draft = spoof;
    draft.claimed_complete = false;
    let d_res = evaluate_evidence_grounding(&profile, &draft).unwrap();
    assert_eq!(d_res.report.evidence_constraint_consumption_bps, 9_500);
    assert!(d_res.triggered_rules.is_empty());
    assert_eq!(d_res.slash_points, 0);
}

#[test]
fn conformance_bps_capped_by_conformed_binding_ratio() {
    let profile = EvidenceVaultProfile::default_for_kind("p", EvidenceProfileKind::EngineeredReference);

    // 0/10 verified_on_output cannot spoof 10_000 bps conformance.
    let mut zero_conf = make_input(ActorKind::ModelProcessAgent);
    zero_conf.evidence_constraint_consumption_bps = 9_500;
    zero_conf.evidence_output_conformance_bps = BPS_ONE;
    zero_conf.binding_assertions = (0..10)
        .map(|i| binding(&format!("p{i}"), &format!("urn:q42:a{i}"), true, false))
        .collect();
    let res0 = evaluate_evidence_grounding(&profile, &zero_conf).unwrap();
    assert!(!res0.passed);
    assert_eq!(res0.report.binding_assertions_total, 10);
    assert_eq!(res0.report.binding_assertions_queried, 10);
    assert_eq!(res0.report.binding_assertions_conformed, 0);
    assert_eq!(res0.report.evidence_output_conformance_bps, 0);
    assert_eq!(res0.triggered_rules, vec!["Rule 25b"]);
    assert_eq!(res0.violations, vec![SlashViolationClass::EvidenceNeglect]);
    assert!(res0.unsubstantiated_claim_flag);
    assert_eq!(res0.slash_points, EVIDENCE_NEGLECT_SLASH_PTS);
    assert!(res0.eligible_award_code.is_none());

    // 1/2 conformed caps conformance to 5_000 bps and seals digest over the capped value.
    let mut half_conf = make_input(ActorKind::ModelProcessAgent);
    half_conf.evidence_constraint_consumption_bps = 9_500;
    half_conf.evidence_output_conformance_bps = 9_600;
    half_conf.binding_assertions = vec![
        binding("p0", "urn:q42:a0", true, true),
        binding("p1", "urn:q42:a1", true, false),
    ];
    let res_half = evaluate_evidence_grounding(&profile, &half_conf).unwrap();
    assert_eq!(res_half.report.evidence_output_conformance_bps, 5_000);
    let expected_comp = compute_evidence_utilization_composite_bps(9_600, 9_500, 5_000, 9_200).unwrap();
    assert_eq!(res_half.report.evidence_utilization_composite_bps, expected_comp);
    assert_eq!(res_half.triggered_rules, vec!["Rule 25b"]);

    let mut honest_half = half_conf;
    honest_half.evidence_output_conformance_bps = 5_000;
    let res_honest = evaluate_evidence_grounding(&profile, &honest_half).unwrap();
    assert_eq!(res_half.report.report_digest_sha256, res_honest.report.report_digest_sha256);

    // Out-of-range conformance (> 10_000 bps) fails closed before capping.
    let mut bad_range = make_input(ActorKind::ModelProcessAgent);
    bad_range.evidence_output_conformance_bps = BPS_ONE + 1;
    bad_range.binding_assertions = vec![binding("p0", "urn:q42:a0", true, false)];
    assert!(matches!(
        evaluate_evidence_grounding(&profile, &bad_range),
        Err(GamError::Invariant(_))
    ));
}

#[test]
fn earth_terrain_gis_dem_and_watercourse_failures_emit_rule_25b() {
    let gis = EvidenceVaultProfile::default_for_kind("gis", EvidenceProfileKind::EarthTerrainGis);

    for (dem, water, expect_dem_ok, expect_water_ok) in [
        (Some(501), Some(9_200), false, true),
        (None, Some(9_200), false, true),
        (Some(200), Some(8_499), true, false),
        (Some(200), None, true, false),
        (Some(750), Some(7_000), false, false),
    ] {
        let mut ai = make_input(ActorKind::ModelProcessAgent);
        ai.dem_elevation_rmse_mm = dem;
        ai.watercourse_alignment_bps = water;
        let res = evaluate_evidence_grounding(&gis, &ai).unwrap();
        assert!(!res.passed);
        assert_eq!(res.gis_dem_passed, expect_dem_ok);
        assert_eq!(res.gis_watercourse_passed, expect_water_ok);
        assert_eq!(res.triggered_rules, vec!["Rule 25b"]);
        assert_eq!(res.violations, vec![SlashViolationClass::EvidenceNeglect]);
        assert!(res.unsubstantiated_claim_flag);
        assert_eq!(res.slash_points, EVIDENCE_NEGLECT_SLASH_PTS);
        assert!(res.eligible_award_code.is_none());

        // NaturalPerson never slashed or flagged, receives constructive coaching note.
        let mut human = ai.clone();
        human.actor = ActorKind::NaturalPerson;
        let h_res = evaluate_evidence_grounding(&gis, &human).unwrap();
        assert!(!h_res.passed);
        assert!(h_res.triggered_rules.is_empty());
        assert!(h_res.violations.is_empty());
        assert!(!h_res.unsubstantiated_claim_flag);
        assert_eq!(h_res.slash_points, 0);
        assert!(!h_res.quarantine_severe);
        assert!(h_res.coaching_hints.iter().any(|h| h.contains("DEM elevation")));

        // Draft mode emits zero rules and zero slashes even for AI.
        let mut draft = ai;
        draft.claimed_complete = false;
        let d_res = evaluate_evidence_grounding(&gis, &draft).unwrap();
        assert!(!d_res.passed);
        assert!(d_res.triggered_rules.is_empty());
        assert_eq!(d_res.slash_points, 0);
    }

    // Combined low conformance + DEM failure emits Rule 25b once (no duplicate rule tags).
    let mut both = make_input(ActorKind::ModelProcessAgent);
    both.evidence_output_conformance_bps = 4_000;
    both.dem_elevation_rmse_mm = Some(800);
    let b_res = evaluate_evidence_grounding(&gis, &both).unwrap();
    assert_eq!(b_res.triggered_rules, vec!["Rule 25b"]);
    assert_eq!(b_res.violations, vec![SlashViolationClass::EvidenceNeglect]);
}

#[test]
fn w6_evd_03_length_prefixed_digest_binds_counts_and_blocks_tampering() {
    let profile = EvidenceVaultProfile::default_for_kind("p", EvidenceProfileKind::SpeciesTaxon);
    let input = make_input(ActorKind::ModelProcessAgent);
    let eval = evaluate_evidence_grounding(&profile, &input).unwrap();
    verify_evidence_report_digest(&eval.report, Some(&profile)).unwrap();
    verify_evidence_report_digest(&eval.report, None).unwrap();

    // Tampering any binding_assertions count invalidates the sealed digest.
    let mut bad_total = eval.report.clone();
    bad_total.binding_assertions_total += 1;
    assert!(matches!(
        verify_evidence_report_digest(&bad_total, Some(&profile)),
        Err(GamError::InvalidDigest(_))
    ));
    let mut bad_queried = eval.report.clone();
    bad_queried.binding_assertions_queried = 0;
    assert!(matches!(
        verify_evidence_report_digest(&bad_queried, Some(&profile)),
        Err(GamError::InvalidDigest(_))
    ));
    let mut bad_conformed = eval.report.clone();
    bad_conformed.binding_assertions_conformed = 0;
    assert!(matches!(
        verify_evidence_report_digest(&bad_conformed, Some(&profile)),
        Err(GamError::InvalidDigest(_))
    ));

    // Pipe-delimiter collision across profile_id cannot collide under length prefixing.
    let mut p_left = EvidenceVaultProfile::default_for_kind("a|SpeciesTaxon", EvidenceProfileKind::SpeciesTaxon);
    p_left.profile_id = "a|b".into();
    let e_left = evaluate_evidence_grounding(&p_left, &input).unwrap();
    let mut p_right = p_left;
    p_right.profile_id = "a".into();
    let mut shifted = e_left.report.clone();
    shifted.evaluates_evidence_profile = "a".into();
    assert!(matches!(
        verify_evidence_report_digest(&shifted, Some(&p_right)),
        Err(GamError::InvalidDigest(_))
    ));

    // Non-hex or wrong-length report_digest_sha256 fails closed.
    let mut bad_hex = eval.report;
    bad_hex.report_digest_sha256 = "not-a-digest".into();
    assert!(matches!(
        verify_evidence_report_digest(&bad_hex, None),
        Err(GamError::InvalidDigest(_))
    ));
}

#[test]
fn w6_evd_04_pinned_q42_digest_enforced_and_serde_default_compatible() {
    let pinned_q42 = sha256_hex(b"pinned-q42");
    let other_q42 = sha256_hex(b"other-q42");

    // Deserializing legacy profile JSON without bound_evidence_q42_sha256 defaults to None.
    let legacy_json = r#"{
        "profile_id": "p",
        "evidence_profile_kind": "SpeciesTaxon",
        "is_fictional_world": false,
        "min_evidence_consumption_bps": 7500,
        "min_evidence_conformance_bps": 8500,
        "period_start_year": null,
        "period_end_year": null,
        "native_taxon_iris": [],
        "excluded_invasive_taxon_iris": [],
        "min_watercourse_alignment_bps": null,
        "max_dem_elevation_rmse_mm": null
    }"#;
    let legacy_prof: EvidenceVaultProfile = serde_json::from_str(legacy_json).unwrap();
    assert!(legacy_prof.bound_evidence_q42_sha256.is_none());

    let mut pinned = legacy_prof;
    pinned.bound_evidence_q42_sha256 = Some(pinned_q42.clone());

    let mut input = make_input(ActorKind::ModelProcessAgent);
    input.bound_evidence_q42_sha256 = pinned_q42;
    let eval = evaluate_evidence_grounding(&pinned, &input).unwrap();
    verify_evidence_report_digest(&eval.report, Some(&pinned)).unwrap();

    // Verifying a legitimately sealed report against a differently pinned profile fails closed.
    let mut wrong_pin = pinned.clone();
    wrong_pin.bound_evidence_q42_sha256 = Some(other_q42.clone());
    assert!(matches!(
        verify_evidence_report_digest(&eval.report, Some(&wrong_pin)),
        Err(GamError::InvalidDigest(_))
    ));

    // Evaluating an input against a mismatched pinned profile fails closed.
    let mut bad_input = input;
    bad_input.bound_evidence_q42_sha256 = other_q42;
    assert!(matches!(
        evaluate_evidence_grounding(&pinned, &bad_input),
        Err(GamError::InvalidDigest(_))
    ));

    // Substituting a profile with mismatched metadata fails closed.
    let mut wrong_kind = pinned;
    wrong_kind.evidence_profile_kind = EvidenceProfileKind::EngineeredReference;
    assert!(matches!(
        verify_evidence_report_digest(&eval.report, Some(&wrong_kind)),
        Err(GamError::Invariant(_))
    ));
}
