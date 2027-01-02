// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Regression tests for `W3-BH-01`, `W3-BH-02`, and `W3-BH-03`.

use std::path::PathBuf;

use crate::types::{sha256_hex, ActorKind, GamError, GravityRegime, SlashViolationClass};

use super::*;

fn arenas_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("data")
        .join("gamification")
        .join("arenas")
}

fn suite_with(
    arena_id: &str,
    gravity_regime: GravityRegime,
    test_cases: Vec<BehavioralTestCase>,
) -> BehavioralTestSuite {
    BehavioralTestSuite {
        bundle_id: "bundle-reg-001".into(),
        objective_id: "obj-reg-001".into(),
        artifact_sha256: sha256_hex(b"artifact-reg-001"),
        arena_id: arena_id.into(),
        arena_sha256: sha256_hex(b"arena-reg-001"),
        determinism_seed_hex: "517c000000010000ea77980700000002".into(),
        fixed_timestep_us: DEFAULT_FIXED_TIMESTEP_US,
        gravity_regime,
        actor_kind: ActorKind::ModelProcessAgent,
        claimed_complete: true,
        semantic_bindings: SemanticBindings::default(),
        test_cases,
    }
}

fn grounding_case(regime: GravityRegime, gap_mm: u64) -> BehavioralTestCase {
    BehavioralTestCase {
        test_id: "b1-grounding".into(),
        behavior_pack_id: BehaviorPackId::B1_SpatialGrounding,
        is_mandatory: true,
        payload: BehaviorCheckPayload::Grounding(GroundingCheck {
            gravity_regime: regime,
            placement_regime: PlacementRegime::Grounded,
            max_subsurface_penetration_mm: 0,
            max_ground_gap_mm: gap_mm,
            settle_duration_ms: 2_000,
            final_tilt_drift_mrad: 0,
            final_linear_speed_mm_per_s: 0,
            scale_within_bounds: true,
            nan_inf_frames: 0,
            forced_floor_snapping_applied: false,
        }),
    }
}

fn space_case(
    regime: GravityRegime,
    declared_g: u64,
    measured_g: u64,
    pressure_pa: u64,
    audio_mj: u64,
) -> BehavioralTestCase {
    BehavioralTestCase {
        test_id: "b15-space".into(),
        behavior_pack_id: BehaviorPackId::B15_SpaceOrbitalGravityPhysics,
        is_mandatory: true,
        payload: BehaviorCheckPayload::SpaceOrbitalGravity(SpaceGravityCheck {
            gravity_regime: regime,
            declared_surface_gravity_mm_per_s2: declared_g,
            measured_gravity_mm_per_s2: measured_g,
            surface_pressure_pa: pressure_pa,
            exterior_airborne_audio_mj: audio_mj,
            orbital_energy_drift_bps: 10,
            b1_ground_gap_waiver_applied: regime.waives_b1_ground_gap(),
            forced_floor_snapping_applied: false,
            linear_momentum_drift_bps: 0,
            angular_momentum_drift_bps: 0,
            docking_collisions: 0,
            relativistic_consistency_ok: (regime == GravityRegime::RelativisticFrame)
                .then_some(true),
        }),
    }
}

#[test]
fn w3_bh_01_rejects_grounding_zero_g_spoof_on_planetary_suites() {
    for (suite_regime, spoof_regime) in [
        (GravityRegime::EarthStandardG, GravityRegime::ZeroGMicrogravity),
        (GravityRegime::LunarLowG, GravityRegime::ZeroGMicrogravity),
        (GravityRegime::EarthStandardG, GravityRegime::OrbitalKeplerianNBody),
        (GravityRegime::EarthStandardG, GravityRegime::RelativisticFrame),
    ] {
        let suite = suite_with(
            "arena.earth_flat_and_grades.v1",
            suite_regime,
            vec![grounding_case(spoof_regime, 45_000)],
        );
        let err = evaluate_behavioral_suite(&suite).unwrap_err();
        assert!(matches!(err, GamError::Invariant(_)), "unexpected err: {err:?}");
    }

    // Legitimate Zero-G grounding on a Zero-G suite still waives ground gap.
    let ok_zero_g = suite_with(
        "arena.zero_g_orbital.v1",
        GravityRegime::ZeroGMicrogravity,
        vec![grounding_case(GravityRegime::ZeroGMicrogravity, 45_000)],
    );
    let bundle = evaluate_behavioral_suite(&ok_zero_g).unwrap();
    assert!(bundle.all_mandatory_passed && bundle.b1_ground_gap_waived);
}

#[test]
fn w3_bh_01_rejects_space_gravity_regime_mismatch() {
    let suite = suite_with(
        "arena.lunar_vacuum_1620.v1",
        GravityRegime::LunarLowG,
        vec![space_case(GravityRegime::EarthStandardG, 9_807, 9_807, 101_325, 0)],
    );
    let err = evaluate_behavioral_suite(&suite).unwrap_err();
    assert!(matches!(err, GamError::Invariant(_)), "unexpected err: {err:?}");

    let (_, defs) = load_and_verify_arena_manifest(&arenas_dir()).unwrap();
    let lunar = defs
        .iter()
        .find(|d| d.arena_id == "arena.lunar_vacuum_1620.v1")
        .unwrap();
    assert!(matches!(
        verify_suite_matches_arena(&suite, lunar),
        Err(GamError::Invariant(_))
    ));
}

#[test]
fn w3_bh_02_rejects_nonzero_pressure_and_audio_spoof_in_vacuum() {
    for (regime, g) in [
        (GravityRegime::LunarLowG, 1_620),
        (GravityRegime::ZeroGMicrogravity, 0),
        (GravityRegime::OrbitalKeplerianNBody, 0),
    ] {
        let spoof = SpaceGravityCheck {
            gravity_regime: regime,
            declared_surface_gravity_mm_per_s2: g,
            measured_gravity_mm_per_s2: g,
            surface_pressure_pa: 101_325,
            exterior_airborne_audio_mj: 450,
            orbital_energy_drift_bps: 10,
            b1_ground_gap_waiver_applied: regime.waives_b1_ground_gap(),
            forced_floor_snapping_applied: false,
            linear_momentum_drift_bps: 0,
            angular_momentum_drift_bps: 0,
            docking_collisions: 0,
            relativistic_consistency_ok: None,
        };
        let out = evaluate_space_gravity("vac-pressure-spoof", true, &spoof);
        assert!(!out.passed);
        assert!(out
            .failed_checks
            .iter()
            .any(|c| c == "vacuum_regime_nonzero_surface_pressure_pa"));
        assert!(out
            .failed_checks
            .iter()
            .any(|c| c == "vacuum_exterior_airborne_audio_mj>0"));
        assert!(out.rules_triggered.iter().any(|r| r == "Rule 26c"));
        assert!(out.violations.contains(&SlashViolationClass::BehavioralContract));
    }

    // Suite-level rejection against LunarLowG arena and timestep pinning.
    let (_, defs) = load_and_verify_arena_manifest(&arenas_dir()).unwrap();
    let lunar = defs
        .iter()
        .find(|d| d.arena_id == "arena.lunar_vacuum_1620.v1")
        .unwrap();
    let bad_suite = suite_with(
        "arena.lunar_vacuum_1620.v1",
        GravityRegime::LunarLowG,
        vec![space_case(GravityRegime::LunarLowG, 1_620, 1_620, 101_325, 0)],
    );
    assert!(matches!(
        verify_suite_matches_arena(&bad_suite, lunar),
        Err(GamError::Invariant(_))
    ));
    let bundle = evaluate_behavioral_suite(&bad_suite).unwrap();
    assert!(!bundle.all_mandatory_passed);
    assert!(bundle.violations.contains(&SlashViolationClass::BehavioralContract));

    let mut bad_dt = suite_with("arena.lunar_vacuum_1620.v1", GravityRegime::LunarLowG, vec![]);
    bad_dt.fixed_timestep_us = 8_333;
    assert!(matches!(
        verify_suite_matches_arena(&bad_dt, lunar),
        Err(GamError::Invariant(_))
    ));
}

#[test]
fn w3_bh_03_prevents_compounding_gravity_tolerance_beyond_500_bps() {
    // Lunar nominal is 1620 mm/s^2: declared 1701 (+500 bps) + measured 1786 (+500 bps vs declared)
    // yields +1025 bps vs nominal and MUST fail.
    let compound_up = SpaceGravityCheck {
        gravity_regime: GravityRegime::LunarLowG,
        declared_surface_gravity_mm_per_s2: 1_701,
        measured_gravity_mm_per_s2: 1_786,
        surface_pressure_pa: 0,
        exterior_airborne_audio_mj: 0,
        orbital_energy_drift_bps: 10,
        b1_ground_gap_waiver_applied: false,
        forced_floor_snapping_applied: false,
        linear_momentum_drift_bps: 0,
        angular_momentum_drift_bps: 0,
        docking_collisions: 0,
        relativistic_consistency_ok: None,
    };
    let out = evaluate_space_gravity("lunar-compound-up", true, &compound_up);
    assert!(!out.passed);
    assert_eq!(out.measured_gravity_error_bps, Some(1_025));
    assert!(out
        .failed_checks
        .iter()
        .any(|c| c == "measured_gravity_error_bps>500"));

    // Symmetric downward compounding (1539 -> 1462 = -975 bps vs 1620) must also fail.
    let mut compound_down = compound_up.clone();
    compound_down.declared_surface_gravity_mm_per_s2 = 1_539;
    compound_down.measured_gravity_mm_per_s2 = 1_462;
    let out_down = evaluate_space_gravity("lunar-compound-down", true, &compound_down);
    assert!(!out_down.passed);
    assert_eq!(out_down.measured_gravity_error_bps, Some(975));

    // Measured within exact 500 bps of nominal passes even when declared sits at +500 bps.
    let mut exact_edge = compound_up;
    exact_edge.measured_gravity_mm_per_s2 = 1_701;
    let out_edge = evaluate_space_gravity("lunar-edge-exact", true, &exact_edge);
    assert!(out_edge.passed);
    assert_eq!(out_edge.measured_gravity_error_bps, Some(500));

    // Declared == measured == Earth 9807 on LunarLowG triggers both mismatch and measured error.
    let mut spoof_both = exact_edge;
    spoof_both.declared_surface_gravity_mm_per_s2 = 9_807;
    spoof_both.measured_gravity_mm_per_s2 = 9_807;
    let out_both = evaluate_space_gravity("lunar-earth-both", true, &spoof_both);
    assert!(!out_both.passed);
    assert!(out_both
        .failed_checks
        .iter()
        .any(|c| c == "declared_gravity_mismatch_regime"));
    assert!(out_both
        .failed_checks
        .iter()
        .any(|c| c == "measured_gravity_error_bps>500"));
    assert!(out_both.measured_gravity_error_bps.unwrap() > 50_000);

    // HighGPlanetary has no fixed nominal; measured is compared to declared without compounding.
    let mut high_g = spoof_both;
    high_g.gravity_regime = GravityRegime::HighGPlanetary;
    high_g.declared_surface_gravity_mm_per_s2 = 15_000;
    high_g.measured_gravity_mm_per_s2 = 15_750;
    high_g.surface_pressure_pa = 101_325;
    assert!(evaluate_space_gravity("high-g-ok", true, &high_g).passed);
    high_g.measured_gravity_mm_per_s2 = 15_751;
    assert!(!evaluate_space_gravity("high-g-bad", true, &high_g).passed);
}

#[test]
fn rt_bh_01_empty_test_suite_rejected_when_claimed_complete() {
    for actor in [ActorKind::ModelProcessAgent, ActorKind::NaturalPerson] {
        let mut empty = suite_with(
            "arena.earth_flat_and_grades.v1",
            GravityRegime::EarthStandardG,
            Vec::new(),
        );
        empty.actor_kind = actor;
        empty.claimed_complete = true;
        let err = evaluate_behavioral_suite(&empty).unwrap_err();
        assert!(
            matches!(err, GamError::MissingMandatoryMetric(_)),
            "expected MissingMandatoryMetric for empty suite ({actor:?}), got {err:?}"
        );
    }

    // Draft mode (claimed_complete == false) permits empty suites while authoring.
    let mut draft = suite_with(
        "arena.earth_flat_and_grades.v1",
        GravityRegime::EarthStandardG,
        Vec::new(),
    );
    draft.claimed_complete = false;
    let draft_bundle = evaluate_behavioral_suite(&draft).unwrap();
    assert!(draft_bundle.outcomes.is_empty());
    verify_behavioral_proof_bundle(&draft_bundle).unwrap();

    // Forged claimed_complete == true bundle with empty outcomes fails verification.
    let mut forged = draft_bundle;
    forged.claimed_complete = true;
    assert!(matches!(
        verify_behavioral_proof_bundle(&forged),
        Err(GamError::MissingMandatoryMetric(_))
    ));
}
