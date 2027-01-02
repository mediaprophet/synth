// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Regression tests for `GAM-AUD-W5` findings (`W5-LA-01`, `W5-LA-03`, `W5-LA-04`).

use super::*;
use crate::types::{
    sha256_hex, ActorKind, ComplexityTier, GamError, RepresentationMode, SlashViolationClass,
    BPS_ONE,
};

fn valid_holo() -> HoloProxyEnvelope {
    HoloProxyEnvelope {
        holo_v2_present: true,
        harmonic_lod_levels_k: 4,
        geometric_curvature_score_bps: 9_100,
        raymarch_max_steps: 16,
    }
}

fn base_input(actor: ActorKind) -> LogicAnalysisInput {
    LogicAnalysisInput {
        actor,
        representation_mode: RepresentationMode::PolygonalMesh,
        holo_proxy_envelope: None,
        fuzzy_bands: Vec::new(),
        smt_proof: SmtContractProof {
            contract_id: "contract.hero-ute.v1".into(),
            smt_contract_satisfiable: true,
            bound_contract_digest: sha256_hex(b"hero-ute-contract"),
            unsat_core_constraints: Vec::new(),
        },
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
fn w5_la_01_mismatched_band_representation_mode_fails_closed() {
    // PolygonalMesh input with parent HoloProxyEnvelope CANNOT waive a 1-tri cube via AnalyticHoloProxy band.
    for actor in [ActorKind::ModelProcessAgent, ActorKind::NaturalPerson] {
        let mut spoof = base_input(actor);
        spoof.representation_mode = RepresentationMode::PolygonalMesh;
        spoof.holo_proxy_envelope = Some(valid_holo());
        spoof.fuzzy_bands.push((
            canonical_tri_count_band(
                ComplexityTier::TierLHero,
                RepresentationMode::AnalyticHoloProxy,
            ),
            1,
        ));
        assert!(matches!(
            evaluate_logic_analysis(&spoof),
            Err(GamError::Invariant(_))
        ));
    }

    // Reverse and HybridHoloMesh mismatches also fail closed.
    let mut reverse = base_input(ActorKind::ModelProcessAgent);
    reverse.representation_mode = RepresentationMode::AnalyticHoloProxy;
    reverse.holo_proxy_envelope = Some(valid_holo());
    reverse.fuzzy_bands.push((
        canonical_tri_count_band(ComplexityTier::TierLHero, RepresentationMode::PolygonalMesh),
        1,
    ));
    assert!(matches!(
        evaluate_logic_analysis(&reverse),
        Err(GamError::Invariant(_))
    ));

    let mut hybrid = base_input(ActorKind::ModelProcessAgent);
    hybrid.representation_mode = RepresentationMode::HybridHoloMesh;
    hybrid.holo_proxy_envelope = Some(valid_holo());
    hybrid.fuzzy_bands.push((
        canonical_tri_count_band(
            ComplexityTier::TierLHero,
            RepresentationMode::AnalyticHoloProxy,
        ),
        1,
    ));
    assert!(matches!(
        evaluate_logic_analysis(&hybrid),
        Err(GamError::Invariant(_))
    ));

    // Matched PolygonalMesh still refuses waiver even with valid envelope.
    let mut matched_poly = base_input(ActorKind::ModelProcessAgent);
    matched_poly.holo_proxy_envelope = Some(valid_holo());
    matched_poly.fuzzy_bands.push((
        canonical_tri_count_band(ComplexityTier::TierLHero, RepresentationMode::PolygonalMesh),
        1,
    ));
    let poly_out = evaluate_logic_analysis(&matched_poly).unwrap();
    assert!(!poly_out.all_checks_passed);
    assert!(!poly_out.fuzzy_results[0].waived_for_holo_proxy);
    assert_eq!(poly_out.fuzzy_results[0].membership_bps, 0);
    assert_eq!(
        poly_out.violations,
        vec![SlashViolationClass::OptimisationBudget]
    );

    // Matched AnalyticHoloProxy with valid HOLO v2 envelope still waives polygon floor.
    let mut matched_holo = base_input(ActorKind::ModelProcessAgent);
    matched_holo.representation_mode = RepresentationMode::AnalyticHoloProxy;
    matched_holo.holo_proxy_envelope = Some(valid_holo());
    matched_holo.fuzzy_bands.push((
        canonical_tri_count_band(
            ComplexityTier::TierLHero,
            RepresentationMode::AnalyticHoloProxy,
        ),
        1,
    ));
    let holo_out = evaluate_logic_analysis(&matched_holo).unwrap();
    assert!(holo_out.all_checks_passed);
    assert!(holo_out.holo_proxy_verified);
    assert!(holo_out.fuzzy_results[0].waived_for_holo_proxy);
    assert_eq!(holo_out.fuzzy_results[0].membership_bps, BPS_ONE);
    assert!(holo_out.violations.is_empty());
}

#[test]
fn w5_la_03_blank_waived_by_exception_id_rejected() {
    for (satisfied, indefeasible, raw_id) in [
        (false, false, ""),
        (false, false, "   \t\n"),
        (true, false, "   "),
        (false, true, ""),
    ] {
        let gate = DeonticGateResult {
            norm_id: "fog".into(),
            modality: DeonticModality::Prohibition,
            satisfied,
            indefeasible,
            waived_by_exception_id: Some(raw_id.into()),
        };
        assert!(matches!(
            evaluate_deontic_gates(std::slice::from_ref(&gate)),
            Err(GamError::Invariant(_))
        ));

        let mut input = base_input(ActorKind::ModelProcessAgent);
        input.deontic_gates.push(gate);
        assert!(matches!(
            evaluate_logic_analysis(&input),
            Err(GamError::Invariant(_))
        ));
    }

    // Non-blank defeasible waiver continues to work cleanly.
    let ok = evaluate_deontic_gates(&[DeonticGateResult {
        norm_id: "fog".into(),
        modality: DeonticModality::Prohibition,
        satisfied: false,
        indefeasible: false,
        waived_by_exception_id: Some("nocturnal".into()),
    }])
    .unwrap();
    assert!(ok.all_satisfied);
    assert_eq!(ok.waived_norm_ids, vec!["fog"]);
}

#[test]
fn w5_la_04_belnap_false_and_both_clear_all_checks_passed() {
    for (obs, expected_merged, expected_passed, expected_review) in [
        (vec![BelnapTruthValue::False], BelnapTruthValue::False, false, false),
        (
            vec![BelnapTruthValue::False, BelnapTruthValue::Unknown],
            BelnapTruthValue::False,
            false,
            false,
        ),
        (
            vec![BelnapTruthValue::True, BelnapTruthValue::False],
            BelnapTruthValue::Both,
            false,
            true,
        ),
        (vec![BelnapTruthValue::Both], BelnapTruthValue::Both, false, true),
        (vec![BelnapTruthValue::True], BelnapTruthValue::True, true, false),
        (vec![BelnapTruthValue::Unknown], BelnapTruthValue::Unknown, true, true),
        (vec![], BelnapTruthValue::Unknown, true, false),
    ] {
        let mut input = base_input(ActorKind::ModelProcessAgent);
        input.belnap_observations = obs;
        let out = evaluate_logic_analysis(&input).unwrap();
        assert_eq!(out.belnap_summary.merged, expected_merged);
        assert_eq!(out.all_checks_passed, expected_passed);
        assert_eq!(out.requires_human_review, expected_review);
    }
}
