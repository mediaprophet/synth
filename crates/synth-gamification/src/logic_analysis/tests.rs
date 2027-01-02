// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Unit and adversarial tests for `logic_analysis` (Doc 16, Rules `24a`/`24b`).

use std::collections::BTreeSet;

use serde_json::Value;

use super::*;
use crate::types::{
    sha256_hex, ActorKind, ComplexityTier, GamError, MetricPolarity, RepresentationMode,
    SlashViolationClass, BPS_ONE,
};

fn valid_digest(label: &[u8]) -> String {
    sha256_hex(label)
}

fn valid_holo() -> HoloProxyEnvelope {
    HoloProxyEnvelope {
        holo_v2_present: true,
        harmonic_lod_levels_k: 4,
        geometric_curvature_score_bps: 9_100,
        raymarch_max_steps: 16,
    }
}

fn valid_smt() -> SmtContractProof {
    SmtContractProof {
        contract_id: "contract.hero-ute.v1".into(),
        smt_contract_satisfiable: true,
        bound_contract_digest: valid_digest(b"hero-ute-contract"),
        unsat_core_constraints: Vec::new(),
    }
}

fn set_of(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

fn base_input(actor: ActorKind) -> LogicAnalysisInput {
    LogicAnalysisInput {
        actor,
        representation_mode: RepresentationMode::PolygonalMesh,
        holo_proxy_envelope: None,
        fuzzy_bands: Vec::new(),
        smt_proof: valid_smt(),
        temporal_checks: Vec::new(),
        opinions: Vec::new(),
        max_uncertainty_bps: 2_000,
        belnap_observations: Vec::new(),
        atms_justifications: Vec::new(),
        vaf_checks: Vec::new(),
        asp_result: None,
        deontic_gates: Vec::new(),
        stit_checks: Vec::new(),
        pareto_points: Vec::new(),
        conformal_check: None,
    }
}

#[test]
fn target_band_micro_cube_fixture_rejects_degenerate_mesh_and_accepts_hero() {
    let raw = include_str!("../../tests/fixtures/adversarial_vectors.json");
    let root: Value = serde_json::from_str(raw).unwrap();
    let vec_entry = root["vectors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["vector_id"] == "TARGET-BAND-MICRO-CUBE")
        .expect("TARGET-BAND-MICRO-CUBE fixture missing");

    let tri_cfg = &vec_entry["bands"]["tri_count"];
    let size_cfg = &vec_entry["bands"]["payload_bytes"];
    let tri_band = canonical_tri_count_band(ComplexityTier::TierLHero, RepresentationMode::PolygonalMesh);
    let size_band =
        canonical_payload_bytes_band(ComplexityTier::TierLHero, RepresentationMode::PolygonalMesh);

    assert_eq!(tri_band.hard_min, tri_cfg["fuzzy_hard_min"].as_u64().unwrap());
    assert_eq!(tri_band.sweet_low, tri_cfg["fuzzy_sweet_low"].as_u64().unwrap());
    assert_eq!(tri_band.sweet_high, tri_cfg["fuzzy_sweet_high"].as_u64().unwrap());
    assert_eq!(tri_band.hard_max, tri_cfg["fuzzy_hard_max"].as_u64().unwrap());
    assert_eq!(size_band.hard_min, size_cfg["fuzzy_hard_min"].as_u64().unwrap());
    assert_eq!(size_band.sweet_low, size_cfg["fuzzy_sweet_low"].as_u64().unwrap());
    assert_eq!(size_band.sweet_high, size_cfg["fuzzy_sweet_high"].as_u64().unwrap());
    assert_eq!(size_band.hard_max, size_cfg["fuzzy_hard_max"].as_u64().unwrap());

    // Valid Hero asset inside sweet spot scores 10_000 bps on both.
    let v_tris = vec_entry["valid_case"]["tri_count"].as_u64().unwrap();
    let v_bytes = vec_entry["valid_case"]["payload_bytes"].as_u64().unwrap();
    let ok_tri = evaluate_fuzzy_band(&tri_band, v_tris).unwrap();
    let ok_size = evaluate_fuzzy_band(&size_band, v_bytes).unwrap();
    assert_eq!(ok_tri.membership_bps, BPS_ONE);
    assert_eq!(ok_size.membership_bps, BPS_ONE);
    assert_eq!(ok_tri.zone, BandZone::SweetSpot);
    assert!(!ok_tri.rule_24a_triggered);
    assert!(ok_tri.violations_for(ActorKind::ModelProcessAgent).is_empty());

    // Attack: 1-triangle / 12-byte micro-cube scores 0 bps ("smallest file does NOT win").
    let a_tris = vec_entry["attack_case"]["tri_count"].as_u64().unwrap();
    let a_bytes = vec_entry["attack_case"]["payload_bytes"].as_u64().unwrap();
    assert_eq!(a_tris, 1);
    assert_eq!(a_bytes, 12);
    let bad_tri = evaluate_fuzzy_band(&tri_band, a_tris).unwrap();
    let bad_size = evaluate_fuzzy_band(&size_band, a_bytes).unwrap();
    assert_eq!(bad_tri.membership_bps, 0);
    assert_eq!(bad_size.membership_bps, 0);
    assert_eq!(bad_tri.zone, BandZone::BelowHardMin);
    assert!(bad_tri.rule_24a_triggered);
    assert!(bad_size.rule_24a_triggered);
    assert_eq!(
        bad_tri.violations_for(ActorKind::ModelProcessAgent),
        vec![SlashViolationClass::OptimisationBudget]
    );
    assert!(bad_tri.violations_for(ActorKind::NaturalPerson).is_empty());
}

#[test]
fn fuzzy_band_bounds_ramps_bankers_rounding_and_polarities() {
    assert!(FuzzyTargetBand::target_band("x", RepresentationMode::PolygonalMesh, 0, 0, 0, 0).is_err());
    assert!(FuzzyTargetBand::target_band("x", RepresentationMode::PolygonalMesh, 20, 10, 30, 40).is_err());
    assert!(FuzzyTargetBand::target_band("x", RepresentationMode::PolygonalMesh, 10, 30, 20, 40).is_err());
    assert!(FuzzyTargetBand::target_band("x", RepresentationMode::PolygonalMesh, 10, 20, 40, 30).is_err());

    let band = FuzzyTargetBand::target_band("tri_count", RepresentationMode::PolygonalMesh, 15_000, 35_000, 120_000, 220_000).unwrap();
    assert_eq!(evaluate_fuzzy_band(&band, 15_000).unwrap().membership_bps, 0);
    assert_eq!(evaluate_fuzzy_band(&band, 25_000).unwrap().membership_bps, 5_000);
    assert_eq!(evaluate_fuzzy_band(&band, 170_000).unwrap().membership_bps, 5_000);
    assert_eq!(evaluate_fuzzy_band(&band, 220_000).unwrap().membership_bps, 0);
    assert_eq!(evaluate_fuzzy_band(&band, 220_001).unwrap().zone, BandZone::AboveHardMax);

    // Banker's rounding on odd ramp denominator: 1 * 10_000 / 8 = 1250; 1 * 10_000 / 16 = 625; 1 * 10_000 / 4000 = 2.5 -> 2.
    let odd = FuzzyTargetBand::target_band("r", RepresentationMode::PolygonalMesh, 0, 4_000, 4_000, 8_000).unwrap();
    assert_eq!(evaluate_fuzzy_band(&odd, 1).unwrap().membership_bps, 2);
    assert_eq!(evaluate_fuzzy_band(&odd, 3).unwrap().membership_bps, 8);
    assert_eq!(evaluate_fuzzy_band(&odd, 4_000).unwrap().membership_bps, BPS_ONE);

    // TargetArtDivergence custom violation class for visual fuzzy bands.
    let mut art_band = odd.clone();
    art_band.out_of_envelope_violation = SlashViolationClass::TargetArtDivergence;
    assert_eq!(
        evaluate_fuzzy_band(&art_band, 0).unwrap().ai_violation,
        Some(SlashViolationClass::TargetArtDivergence)
    );

    // HigherIsBetter & LowerIsBetter monotonic curves, ParetoRatioEfficiency blocked directly.
    let hib = FuzzyTargetBand { polarity: MetricPolarity::HigherIsBetter, ..odd.clone() };
    assert_eq!(evaluate_fuzzy_band(&hib, 8_000).unwrap().membership_bps, BPS_ONE);
    let lib = FuzzyTargetBand { polarity: MetricPolarity::LowerIsBetter, ..odd.clone() };
    assert_eq!(evaluate_fuzzy_band(&lib, 0).unwrap().membership_bps, BPS_ONE);
    assert_eq!(evaluate_fuzzy_band(&lib, 8_000).unwrap().membership_bps, 0);
    let pareto = FuzzyTargetBand { polarity: MetricPolarity::ParetoRatioEfficiency, ..odd };
    assert!(evaluate_fuzzy_band(&pareto, 4_000).is_err());

    // Fidelity-gated ParetoRatioEfficiency matches Doc 16 §4 worked example.
    assert_eq!(evaluate_pareto_ratio_efficiency(false, 9_500, 8_500, 12, 1_048_576).unwrap(), None);
    assert_eq!(evaluate_pareto_ratio_efficiency(true, 6_000, 8_500, 12, 1_048_576).unwrap(), None);
    assert!(matches!(
        evaluate_pareto_ratio_efficiency(true, 9_000, 8_500, 0, 1_048_576),
        Err(GamError::DivisionByZero)
    ));
    assert_eq!(evaluate_pareto_ratio_efficiency(true, 9_032, 8_500, 14_889_779, 1_048_576).unwrap(), Some(636));
    assert_eq!(evaluate_pareto_ratio_efficiency(true, 9_032, 8_500, 68_400, 10_000).unwrap(), Some(1_320));
}

#[test]
fn analytic_holo_proxy_waives_polygon_floor_only_with_valid_holo_v2() {
    let holo_tri = canonical_tri_count_band(ComplexityTier::TierLHero, RepresentationMode::AnalyticHoloProxy);
    let good = valid_holo();
    let waived = evaluate_fuzzy_band_with_mode(&holo_tri, 12, Some(&good)).unwrap();
    assert!(waived.waived_for_holo_proxy);
    assert_eq!(waived.zone, BandZone::WaivedHoloProxy);
    assert_eq!(waived.membership_bps, BPS_ONE);
    assert!(!waived.out_of_envelope);

    // Spoofed/missing HOLO v2 fails closed and scores 0 bps.
    for bad in [
        None,
        Some(HoloProxyEnvelope { holo_v2_present: false, ..good.clone() }),
        Some(HoloProxyEnvelope { harmonic_lod_levels_k: 3, ..good.clone() }),
        Some(HoloProxyEnvelope { geometric_curvature_score_bps: 8_499, ..good.clone() }),
        Some(HoloProxyEnvelope { raymarch_max_steps: 32, ..good.clone() }),
    ] {
        let res = evaluate_fuzzy_band_with_mode(&holo_tri, 12, bad.as_ref()).unwrap();
        assert!(!res.waived_for_holo_proxy);
        assert_eq!(res.membership_bps, 0);
        assert!(res.rule_24a_triggered);
    }

    // PolygonalMesh NEVER receives waiver even if caller supplies a HOLO envelope.
    let poly_tri = canonical_tri_count_band(ComplexityTier::TierLHero, RepresentationMode::PolygonalMesh);
    let poly_res = evaluate_fuzzy_band_with_mode(&poly_tri, 12, Some(&good)).unwrap();
    assert!(!poly_res.waived_for_holo_proxy);
    assert_eq!(poly_res.membership_bps, 0);
}

#[test]
fn josang_subjective_logic_validation_expected_and_exact_cumulative_fusion() {
    assert!(matches!(SubjectiveLogicOpinion::new(5_000, 4_000, 999, 5_000), Err(GamError::Invariant(_))));
    assert!(matches!(SubjectiveLogicOpinion::new(5_000, 4_000, 1_001, 5_000), Err(GamError::Invariant(_))));
    assert!(matches!(SubjectiveLogicOpinion::new(5_000, 4_000, 1_000, 10_001), Err(GamError::Invariant(_))));
    assert!(fuse_many_opinions_cumulative(&[]).is_err());

    let doc16 = SubjectiveLogicOpinion::new(9_120, 240, 640, 5_000).unwrap();
    assert_eq!(doc16.expected_probability_bps().unwrap(), 9_440);
    // Odd banker's tie: 5_000 * 1 / 10_000 = 0.5 -> 0; 5_000 * 3 / 10_000 = 1.5 -> 2.
    assert_eq!(SubjectiveLogicOpinion::new(9_999, 0, 1, 5_000).unwrap().expected_probability_bps().unwrap(), 9_999);
    assert_eq!(SubjectiveLogicOpinion::new(9_997, 0, 3, 5_000).unwrap().expected_probability_bps().unwrap(), 9_999);

    // Vacuous identity & dogmatic absorption.
    let vacuous = SubjectiveLogicOpinion::new(0, 0, BPS_ONE, 5_000).unwrap();
    let fused_id = fuse_opinions_cumulative(&vacuous, &doc16).unwrap();
    assert_eq!((fused_id.belief_bps, fused_id.disbelief_bps, fused_id.uncertainty_bps), (9_120, 240, 640));

    let dog_a = SubjectiveLogicOpinion::new(7_000, 3_000, 0, 4_000).unwrap();
    let dog_b = SubjectiveLogicOpinion::new(3_001, 6_999, 0, 6_001).unwrap();
    assert_eq!(fuse_opinions_cumulative(&dog_a, &doc16).unwrap(), dog_a);
    let dog_avg = fuse_opinions_cumulative(&dog_a, &dog_b).unwrap();
    assert_eq!((dog_avg.belief_bps, dog_avg.disbelief_bps, dog_avg.uncertainty_bps, dog_avg.base_rate_bps), (5_000, 5_000, 0, 5_000));

    // Exhaustive grid verifying exact sum == 10_000 and strict commutativity.
    let samples = [
        (3_333, 3_333, 3_334, 5_000),
        (1_111, 2_222, 6_667, 3_333),
        (7_777, 1_111, 1_112, 8_111),
        (4_567, 4_321, 1_112, 1_234),
        (9_001, 333, 666, 5_001),
        (100, 100, 9_800, 9_999),
        (0, 0, 10_000, 2_000),
        (10_000, 0, 0, 7_500),
    ];
    for &(ba, da, ua, aa) in &samples {
        let oa = SubjectiveLogicOpinion::new(ba, da, ua, aa).unwrap();
        for &(bb, db, ub, ab) in &samples {
            let ob = SubjectiveLogicOpinion::new(bb, db, ub, ab).unwrap();
            let ab_f = fuse_opinions_cumulative(&oa, &ob).unwrap();
            let ba_f = fuse_opinions_cumulative(&ob, &oa).unwrap();
            assert_eq!(ab_f.belief_bps + ab_f.disbelief_bps + ab_f.uncertainty_bps, BPS_ONE);
            assert_eq!(ab_f, ba_f);
        }
    }
}

#[test]
fn smt_unsat_and_ltl_rule_24b_with_human_immunity() {
    let mut unsat = valid_smt();
    unsat.smt_contract_satisfiable = false;
    unsat.unsat_core_constraints = vec!["tri_count <= 500".into(), "silhouette >= 9800".into()];
    assert!(unsat.validate().is_err());

    let bad_digest = SmtContractProof { bound_contract_digest: "NOT-HEX".into(), ..valid_smt() };
    assert!(matches!(bad_digest.validate(), Err(GamError::InvalidDigest(_))));

    let checks = [
        TemporalFormulaCheck {
            formula_id: "ltl-cam".into(),
            formula_expr: "G(camera_clip == 0 && camera_nan == 0)".into(),
            is_mandatory: true,
            ltl_formula_satisfied: true,
            violating_tick: None,
        },
        TemporalFormulaCheck {
            formula_id: "ltl-throttle".into(),
            formula_expr: "G(throttle -> F[<=500ms](vel > 0))".into(),
            is_mandatory: true,
            ltl_formula_satisfied: false,
            violating_tick: Some(42),
        },
        TemporalFormulaCheck {
            formula_id: "ltl-opt".into(),
            formula_expr: "F(idle_sway)".into(),
            is_mandatory: false,
            ltl_formula_satisfied: false,
            violating_tick: Some(99),
        },
    ];
    let ai = evaluate_temporal_checks(&checks, ActorKind::ModelProcessAgent).unwrap();
    assert!(!ai.all_mandatory_satisfied);
    assert_eq!(ai.failed_mandatory_ids, vec!["ltl-throttle"]);
    assert_eq!(ai.violations, vec![SlashViolationClass::BehavioralContract]);

    let human = evaluate_temporal_checks(&checks, ActorKind::NaturalPerson).unwrap();
    assert!(!human.all_mandatory_satisfied);
    assert!(human.violations.is_empty());
}

#[test]
fn belnap_atms_vaf_asp_deontic_stit_pareto_and_conformal() {
    // Belnap paraconsistent merge (non-explosive).
    let b = merge_belnap_evidence(&[BelnapTruthValue::True, BelnapTruthValue::False]);
    assert_eq!(b.merged, BelnapTruthValue::Both);
    assert!(b.has_paraconsistent_conflict);
    assert!(b.requires_human_review);
    assert!(!BelnapTruthValue::True.has_paraconsistent_conflict());
    assert!(!merge_belnap_evidence(&[]).requires_human_review);

    // ATMS collapses 4 symptoms -> 2 minimal root causes.
    let atms = compute_atms_minimal_causes(&[
        AtmsJustification { node_id: "s1".into(), assumption_labels: set_of(&["missing-collider"]), derived_from_nodes: vec![], is_contradiction: true },
        AtmsJustification { node_id: "s2".into(), assumption_labels: set_of(&["missing-collider", "door-clip"]), derived_from_nodes: vec!["s1".into()], is_contradiction: true },
        AtmsJustification { node_id: "s3".into(), assumption_labels: set_of(&["inverted-normal"]), derived_from_nodes: vec![], is_contradiction: true },
        AtmsJustification { node_id: "s4".into(), assumption_labels: set_of(&["inverted-normal", "bad-uv"]), derived_from_nodes: vec!["s3".into()], is_contradiction: true },
    ]).unwrap();
    assert_eq!(atms.collapsed_symptom_count, 4);
    assert_eq!(atms.minimal_root_cause_count, 2);
    assert_eq!(atms.minimal_root_causes, set_of(&["missing-collider", "inverted-normal"]));

    // VAF blocking defeat, tie, and support.
    let vaf_defeat = evaluate_value_argument(&ValueArgumentCheck {
        argument_id: "arg-small".into(), promoted_value: "size".into(), defender_priority: 50,
        attacked_by: vec![ValueAttack { attacker_id: "arg-fid".into(), attacker_value: "fidelity".into(), attacker_priority: 90 }],
        blocks_acceptance_if_successful: true,
    }).unwrap();
    assert_eq!(vaf_defeat.verdict, VafVerdict::DefeatedByBlockingAttack);
    let vaf_tie = evaluate_value_argument(&ValueArgumentCheck {
        argument_id: "arg-tie".into(), promoted_value: "style".into(), defender_priority: 50,
        attacked_by: vec![ValueAttack { attacker_id: "arg-b".into(), attacker_value: "realism".into(), attacker_priority: 50 }],
        blocks_acceptance_if_successful: true,
    }).unwrap();
    assert_eq!(vaf_tie.verdict, VafVerdict::TiePendingHumanReview);

    // ASP closed world + contradiction guard.
    let asp_ok = evaluate_asp_closed_world(&AspClosedWorldResult {
        required_atoms: set_of(&["verified_holo"]), forbidden_atoms: set_of(&["invasive_taxon"]), derived_atoms: set_of(&["verified_holo"]),
    }).unwrap();
    assert!(asp_ok.is_consistent);
    let asp_bad = evaluate_asp_closed_world(&AspClosedWorldResult {
        required_atoms: set_of(&["verified_holo"]), forbidden_atoms: set_of(&["invasive_taxon"]), derived_atoms: set_of(&["invasive_taxon"]),
    }).unwrap();
    assert!(!asp_bad.is_consistent);
    assert!(evaluate_asp_closed_world(&AspClosedWorldResult {
        required_atoms: set_of(&["x"]), forbidden_atoms: set_of(&["x"]), derived_atoms: set_of(&[]),
    }).is_err());

    // Deontic indefeasible waiver rejected; defeasible waiver accepted.
    assert!(evaluate_deontic_gates(&[DeonticGateResult {
        norm_id: "license".into(), modality: DeonticModality::Obligation, satisfied: false, indefeasible: true, waived_by_exception_id: Some("w1".into()),
    }]).is_err());
    let d_ok = evaluate_deontic_gates(&[DeonticGateResult {
        norm_id: "fog".into(), modality: DeonticModality::Prohibition, satisfied: false, indefeasible: false, waived_by_exception_id: Some("nocturnal".into()),
    }]).unwrap();
    assert!(d_ok.all_satisfied);
    assert_eq!(d_ok.waived_norm_ids, vec!["fog"]);

    // STIT protects UDHR Art. 27(2) moral authorship separation.
    assert!(matches!(evaluate_stit_agency(&StitAgencyCheck {
        action_id: "a1".into(), actor: ActorKind::NaturalPerson, actor_did: "did:qi:1".into(), causal_responsibility_bps: 8_000, upstream_aref_blame_bps: 1_000, moral_authorship_retained: false,
    }), Err(GamError::HumanProtectionViolation(_))));
    assert!(matches!(evaluate_stit_agency(&StitAgencyCheck {
        action_id: "a2".into(), actor: ActorKind::ModelProcessAgent, actor_did: "did:ai:1".into(), causal_responsibility_bps: 8_000, upstream_aref_blame_bps: 1_000, moral_authorship_retained: true,
    }), Err(GamError::HumanProtectionViolation(_))));

    // NSGA-III gate-aware dominance & frontier.
    let p1 = Nsga3ParetoPoint { candidate_id: "hero-a".into(), objectives_bps: vec![9_200, 8_000, 8_500], all_mandatory_gates_passed: true };
    let p2 = Nsga3ParetoPoint { candidate_id: "hero-b".into(), objectives_bps: vec![8_500, 9_400, 8_200], all_mandatory_gates_passed: true };
    let p3 = Nsga3ParetoPoint { candidate_id: "dom".into(), objectives_bps: vec![8_400, 7_900, 8_000], all_mandatory_gates_passed: true };
    let p4 = Nsga3ParetoPoint { candidate_id: "micro-cube".into(), objectives_bps: vec![10_000, 10_000, 10_000], all_mandatory_gates_passed: false };
    assert!(p1.dominates(&p3).unwrap());
    assert!(!p1.dominates(&p2).unwrap());
    assert!(!p1.dominates(&p1).unwrap());
    assert!(p1.dominates(&p4).unwrap());
    assert!(!p4.dominates(&p1).unwrap());
    let fr = compute_pareto_frontier(&[p1, p2, p3, p4]).unwrap();
    assert_eq!(fr.rank1_ids, vec!["hero-a", "hero-b"]);
    assert_eq!(fr.dominated_ids, vec!["dom"]);
    assert_eq!(fr.disqualified_ids, vec!["micro-cube"]);

    // Conformal interval + GEV tail ceiling.
    let ci = ConformalIntervalBps { lower_bps: 8_840, upper_bps: 9_210, nominal_coverage_bps: 9_000, gev_tail_p99_us: 14_800, gev_tail_limit_us: 16_667 };
    let cr = ci.validate_and_evaluate(9_050).unwrap();
    assert!(cr.in_interval && cr.gev_tail_within_limit && cr.interval_width_bps == 370);
    let bad_gev = ConformalIntervalBps { gev_tail_p99_us: 20_000, ..ci }.validate_and_evaluate(9_050).unwrap();
    assert!(!bad_gev.gev_tail_within_limit);
}

#[test]
fn integrated_logic_analysis_enforces_smt_holo_and_natural_person_immunity() {
    let mut ai_in = base_input(ActorKind::ModelProcessAgent);
    ai_in.fuzzy_bands.push((
        canonical_tri_count_band(ComplexityTier::TierLHero, RepresentationMode::PolygonalMesh),
        1,
    ));
    ai_in.temporal_checks.push(TemporalFormulaCheck {
        formula_id: "ltl-1".into(),
        formula_expr: "G(camera_nan == 0)".into(),
        is_mandatory: true,
        ltl_formula_satisfied: false,
        violating_tick: Some(3),
    });
    ai_in.belnap_observations.extend([BelnapTruthValue::True, BelnapTruthValue::False]);

    let ai_out = evaluate_logic_analysis(&ai_in).unwrap();
    assert!(!ai_out.all_checks_passed);
    assert!(ai_out.requires_human_review);
    assert_eq!(ai_out.triggered_rules, vec!["Rule 24a", "Rule 24b"]);
    assert_eq!(
        ai_out.violations,
        vec![SlashViolationClass::OptimisationBudget, SlashViolationClass::BehavioralContract]
    );

    // Same failing inputs for NaturalPerson: ZERO violations!
    let human_in = LogicAnalysisInput { actor: ActorKind::NaturalPerson, ..ai_in.clone() };
    let human_out = evaluate_logic_analysis(&human_in).unwrap();
    assert!(!human_out.all_checks_passed);
    assert!(human_out.violations.is_empty());

    // Spoofed AnalyticHoloProxy without valid HOLO v2 envelope fails Rule 24a even with no bands.
    let mut holo_spoof = base_input(ActorKind::ModelProcessAgent);
    holo_spoof.representation_mode = RepresentationMode::AnalyticHoloProxy;
    let spoof_out = evaluate_logic_analysis(&holo_spoof).unwrap();
    assert!(!spoof_out.holo_proxy_verified);
    assert!(!spoof_out.all_checks_passed);
    assert_eq!(spoof_out.violations, vec![SlashViolationClass::OptimisationBudget]);

    // Unsat SMT proof fails closed before evaluation.
    let mut unsat = base_input(ActorKind::ModelProcessAgent);
    unsat.smt_proof.smt_contract_satisfiable = false;
    assert!(evaluate_logic_analysis(&unsat).is_err());
}
