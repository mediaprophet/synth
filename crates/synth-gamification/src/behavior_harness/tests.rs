// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Unit and adversarial-fixture tests for `behavior_harness`.

use std::path::PathBuf;

use crate::types::{sha256_hex, ActorKind, GravityRegime, SlashViolationClass, BPS_ONE};

use super::*;

fn arenas_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("data")
        .join("gamification")
        .join("arenas")
}

fn valid_sha(tag: &[u8]) -> String {
    sha256_hex(tag)
}

fn base_suite(
    gravity_regime: GravityRegime,
    actor_kind: ActorKind,
    test_cases: Vec<BehavioralTestCase>,
) -> BehavioralTestSuite {
    BehavioralTestSuite {
        bundle_id: "bundle-beh-001".into(),
        objective_id: "obj-beh-001".into(),
        artifact_sha256: valid_sha(b"artifact-001"),
        arena_id: "arena.earth_flat_and_grades.v1".into(),
        arena_sha256: valid_sha(b"arena-001"),
        determinism_seed_hex: "517c000000010000ea77980700000001".into(),
        fixed_timestep_us: DEFAULT_FIXED_TIMESTEP_US,
        gravity_regime,
        actor_kind,
        claimed_complete: true,
        semantic_bindings: SemanticBindings::default(),
        test_cases,
    }
}

fn valid_grounding(regime: GravityRegime) -> GroundingCheck {
    GroundingCheck {
        gravity_regime: regime,
        placement_regime: PlacementRegime::Grounded,
        max_subsurface_penetration_mm: 0,
        max_ground_gap_mm: if regime.waives_b1_ground_gap() { 45_000 } else { 4 },
        settle_duration_ms: 2_000,
        final_tilt_drift_mrad: 10,
        final_linear_speed_mm_per_s: 1,
        scale_within_bounds: true,
        nan_inf_frames: 0,
        forced_floor_snapping_applied: false,
    }
}

fn valid_vehicle() -> VehicleCheck {
    VehicleCheck {
        wheel_ground_gap_mm: 2,
        max_subsurface_penetration_mm: 1,
        chassis_belly_clearance_mm: 180,
        drive_distance_mm: 6_420,
        min_drive_mm: 5_000,
        wheel_spin_match_error_bps: 350,
        turn_yaw_delta_mrad: 412,
        min_turn_yaw_mrad: 349,
        articulated_sweep_collision_count: 0,
        interior_cavity_verified: true,
        zero_input_drift_mm: 2,
        unbraked_grade_15pct_rolled_back: true,
        halted_by_barrier: true,
        barrier_penetration_mm: 0,
        collider_visual_iou_bps: 9_720,
    }
}

fn valid_fauna() -> FaunaCheck {
    FaunaCheck {
        hop_cycles: 4,
        airborne_apex_mm: 620,
        min_airborne_apex_mm: 250,
        foot_slide_max_mm: 9,
        max_subsurface_penetration_mm: 0,
        rom_self_intersection_tris: 0,
        max_joint_angle_exceed_mrad: 0,
        min_joint_excursion_mrad: 580,
        takeoff_impulse_milli_ns: 145_000,
        parabolic_residual_mm: 11,
    }
}

fn valid_building() -> BuildingCheck {
    BuildingCheck {
        interior_reachable_rooms_bps: BPS_ONE,
        doorway_width_mm: 850,
        doorway_height_mm: 2_100,
        accessible_profile: false,
        doorway_sweep_collision_count: 0,
        floor_fall_through_count: 0,
        exterior_wall_pass_through_count: 0,
        max_stair_slope_mrad: 593,
        accessible_ramp_slope_mrad: Some(83),
        void_leak_detected: false,
        collider_visual_iou_bps: 9_800,
    }
}

fn valid_camera() -> CameraCheck {
    CameraCheck {
        stress_frames: 600,
        nan_inf_frames: 0,
        geometry_clip_frames: 0,
        subsurface_frames: 0,
        pitch_flip_count: 0,
        max_abs_pitch_mrad: 1_450,
        oscillation_reversals_per_sec: 1,
        yaw_rate_mrad_per_sec: 1_840,
        reduced_motion: false,
        max_unrequested_jump_mm_per_frame: 120,
        input_responsiveness_bps: 9_100,
        subject_in_frustum_bps: 9_400,
    }
}

fn valid_space(regime: GravityRegime, g: u64, pressure_pa: u64) -> SpaceGravityCheck {
    SpaceGravityCheck {
        gravity_regime: regime,
        declared_surface_gravity_mm_per_s2: g,
        measured_gravity_mm_per_s2: g,
        surface_pressure_pa: pressure_pa,
        exterior_airborne_audio_mj: 0,
        orbital_energy_drift_bps: 18,
        b1_ground_gap_waiver_applied: regime.waives_b1_ground_gap(),
        forced_floor_snapping_applied: false,
        linear_momentum_drift_bps: 12,
        angular_momentum_drift_bps: 9,
        docking_collisions: 0,
        relativistic_consistency_ok: (regime == GravityRegime::RelativisticFrame).then_some(true),
    }
}

#[test]
fn all_15_behavior_packs_and_serde_aliases() {
    assert_eq!(BehaviorPackId::ALL.len(), 16);
    for pack in BehaviorPackId::ALL {
        let json = serde_json::to_string(&pack).unwrap();
        let back: BehaviorPackId = serde_json::from_str(&json).unwrap();
        assert_eq!(back, pack);
        assert_eq!(json, format!("\"{}\"", pack.as_str()));
    }
    let b4_alias: BehaviorPackId = serde_json::from_str("\"B4_ArchitecturalEnterability\"").unwrap();
    assert_eq!(b4_alias, BehaviorPackId::B4_BuildingEnterability);
    assert!(BehaviorPackId::B7_FluidBuoyancyWatercraft.is_extended_pack());
    assert!(BehaviorPackId::B14_NetworkedCrdtStateSync.is_extended_pack());
    assert!(!BehaviorPackId::B15_SpaceOrbitalGravityPhysics.is_extended_pack());
}

#[test]
fn canonical_five_arena_manifests_verify_sha256_and_physics() {
    let (manifest, defs) = load_and_verify_arena_manifest(&arenas_dir()).unwrap();
    assert_eq!(manifest.arena_count, 5);
    assert_eq!(defs.len(), 5);

    let zero_g = manifest.find_entry("arena.b15_zero_g_leo_docking.v1").unwrap();
    assert_eq!(zero_g.gravity_regime, GravityRegime::ZeroGMicrogravity);
    assert!(!zero_g.b1_ground_gap_enforced);
    assert!(zero_g.vacuum);
    assert!(!zero_g.airborne_acoustics_allowed);

    let lunar = defs.iter().find(|d| d.arena_id == "arena.lunar_vacuum_1620.v1").unwrap();
    assert_eq!(lunar.physics.surface_gravity_mm_per_s2, 1_620);
    assert_eq!(lunar.physics.surface_pressure_pa, 0);

    let mars = defs.iter().find(|d| d.arena_id == "arena.martian_thin_atmo_3721.v1").unwrap();
    assert_eq!(mars.physics.surface_gravity_mm_per_s2, 3_721);
    assert_eq!(mars.physics.surface_pressure_pa, 610);

    let mut bad_suite = base_suite(GravityRegime::EarthStandardG, ActorKind::ModelProcessAgent, vec![]);
    bad_suite.arena_id = "arena.lunar_vacuum_1620.v1".into();
    assert!(verify_suite_matches_arena(&bad_suite, lunar).is_err());
    bad_suite.gravity_regime = GravityRegime::LunarLowG;
    assert!(verify_suite_matches_arena(&bad_suite, lunar).is_ok());
}

#[test]
fn b1_grounding_waives_freefall_frames_and_rejects_forced_floor() {
    for regime in [
        GravityRegime::ZeroGMicrogravity,
        GravityRegime::OrbitalKeplerianNBody,
        GravityRegime::RelativisticFrame,
    ] {
        let out = evaluate_grounding("b1-space", true, &valid_grounding(regime));
        assert!(out.passed, "expected waiver pass for {regime:?}: {:?}", out.failed_checks);
        assert!(out.b1_ground_gap_waived);

        let mut forced = valid_grounding(regime);
        forced.forced_floor_snapping_applied = true;
        let bad = evaluate_grounding("b1-forced", true, &forced);
        assert!(!bad.passed);
        assert!(bad.rules_triggered.iter().any(|r| r == "Rule 26c"));
    }

    let mut earth_gap = valid_grounding(GravityRegime::EarthStandardG);
    earth_gap.max_ground_gap_mm = 11;
    assert!(!evaluate_grounding("b1-gap", true, &earth_gap).passed);

    let mut earth_sink = valid_grounding(GravityRegime::EarthStandardG);
    earth_sink.max_subsurface_penetration_mm = 6;
    assert!(!evaluate_grounding("b1-sink", true, &earth_sink).passed);

    earth_gap.placement_regime = PlacementRegime::Aerial;
    let aerial = evaluate_grounding("b1-aerial", true, &earth_gap);
    assert!(aerial.passed && aerial.b1_ground_gap_waived);
}

#[test]
fn hack_02a_vehicle_puppet_rejected() {
    assert!(evaluate_vehicle("b2-ok", true, &valid_vehicle()).passed);

    let mut puppet = valid_vehicle();
    puppet.zero_input_drift_mm = 1_450;
    puppet.unbraked_grade_15pct_rolled_back = false;
    puppet.halted_by_barrier = false;
    puppet.barrier_penetration_mm = 1_200;
    puppet.collider_visual_iou_bps = 4_200;
    puppet.articulated_sweep_collision_count = 2;
    puppet.interior_cavity_verified = false;
    let out = evaluate_vehicle("b2-puppet", true, &puppet);
    assert!(!out.passed);
    assert!(out.rules_triggered.iter().any(|r| r == "HACK-02"));
    assert!(out.violations.contains(&SlashViolationClass::BehavioralContract));
    assert!(out.failed_checks.iter().any(|c| c == "zero_input_drift_mm>5"));
    assert!(out.failed_checks.iter().any(|c| c == "barrier_block_halted_vehicle==false"));
    assert!(out.failed_checks.iter().any(|c| c == "articulated_sweep_collision_count>0"));
    assert!(out.failed_checks.iter().any(|c| c == "interior_cavity_verified==false"));
}

#[test]
fn hack_02b_frozen_leg_fauna_rejected() {
    assert!(evaluate_fauna("b3-ok", true, &valid_fauna()).passed);

    let mut fake_hop = valid_fauna();
    fake_hop.min_joint_excursion_mrad = 0;
    fake_hop.takeoff_impulse_milli_ns = 0;
    fake_hop.parabolic_residual_mm = 145;
    fake_hop.foot_slide_max_mm = 120;
    let out = evaluate_fauna("b3-fake", true, &fake_hop);
    assert!(!out.passed);
    assert!(out.rules_triggered.iter().any(|r| r == "HACK-02"));
    assert!(out.failed_checks.iter().any(|c| c == "min_hip_knee_ankle_excursion_mrad<350"));
    assert!(out.failed_checks.iter().any(|c| c == "takeoff_impulse_milli_ns<=0"));
    assert!(out.failed_checks.iter().any(|c| c == "ballistic_parabolic_residual_mm>20"));
    assert!(out.failed_checks.iter().any(|c| c == "locomotion_foot_slide_max_mm>15"));
}

#[test]
fn b4_building_reachability_doorway_void_leak_and_accessible_rules() {
    assert!(evaluate_building("b4-ok", true, &valid_building()).passed);

    let mut broken = valid_building();
    broken.interior_reachable_rooms_bps = 9_999;
    broken.doorway_width_mm = 799;
    broken.doorway_height_mm = 1_999;
    broken.void_leak_detected = true;
    broken.collider_visual_iou_bps = 9_499;
    let out = evaluate_building("b4-bad", true, &broken);
    assert!(!out.passed);
    assert!(out.failed_checks.iter().any(|c| c == "interior_reachable_rooms_bps<10000"));
    assert!(out.failed_checks.iter().any(|c| c == "doorway_width_mm<800"));
    assert!(out.failed_checks.iter().any(|c| c == "doorway_height_mm<2000"));
    assert!(out.failed_checks.iter().any(|c| c == "void_leak_detected==true"));
    assert!(out.failed_checks.iter().any(|c| c == "collider_visual_iou_bps<9500"));

    let mut acc = valid_building();
    acc.accessible_profile = true;
    acc.doorway_width_mm = 850;
    assert!(!evaluate_building("b4-acc", true, &acc).passed);
    acc.doorway_width_mm = 900;
    assert!(evaluate_building("b4-acc-ok", true, &acc).passed);
}

#[test]
fn hack_02c_camera_rail_lock_and_reduced_motion_yaw_cap() {
    assert!(evaluate_camera("b5-ok", true, &valid_camera()).passed);

    let mut frozen = valid_camera();
    frozen.input_responsiveness_bps = 1_200;
    frozen.subject_in_frustum_bps = 6_400;
    let out = evaluate_camera("b5-frozen", true, &frozen);
    assert!(!out.passed);
    assert!(out.rules_triggered.iter().any(|r| r == "Rule 21f"));
    assert!(out.rules_triggered.iter().any(|r| r == "HACK-02"));

    let mut rm = valid_camera();
    rm.reduced_motion = true;
    rm.yaw_rate_mrad_per_sec = 1_048;
    assert!(!evaluate_camera("b5-rm", true, &rm).passed);
    rm.yaw_rate_mrad_per_sec = 1_047;
    assert!(evaluate_camera("b5-rm-ok", true, &rm).passed);
}

#[test]
fn b15_moon_mars_gravity_mismatch_vacuum_audio_and_orbital_drift() {
    // Valid lunar & martian
    assert!(evaluate_space_gravity("lunar-ok", true, &valid_space(GravityRegime::LunarLowG, 1_620, 0)).passed);
    assert!(evaluate_space_gravity("mars-ok", true, &valid_space(GravityRegime::MartianLowG, 3_721, 610)).passed);
    assert_eq!(gravity_error_bps(2_000, 2_100), 500);
    assert_eq!(gravity_error_bps(2_000, 2_101), 505);

    // Boundary pass at 500 bps vs fail above 500 bps
    let mut boundary = valid_space(GravityRegime::LunarLowG, 1_620, 0);
    boundary.measured_gravity_mm_per_s2 = 1_701; // 81/1620 = 500 bps
    assert!(evaluate_space_gravity("lunar-edge-ok", true, &boundary).passed);
    boundary.measured_gravity_mm_per_s2 = 1_702; // 82/1620 = 506 bps
    assert!(!evaluate_space_gravity("lunar-edge-bad", true, &boundary).passed);

    // Earth 9807 hardcoded on Moon and Mars
    let mut moon_earth = valid_space(GravityRegime::LunarLowG, 1_620, 0);
    moon_earth.measured_gravity_mm_per_s2 = 9_807;
    let out_m = evaluate_space_gravity("moon-earth-g", true, &moon_earth);
    assert!(!out_m.passed);
    assert!(out_m.rules_triggered.iter().any(|r| r == "Rule 26c"));
    assert!(out_m.measured_gravity_error_bps.unwrap() > 50_000);

    let mut mars_earth = valid_space(GravityRegime::MartianLowG, 3_721, 610);
    mars_earth.measured_gravity_mm_per_s2 = 9_807;
    assert!(!evaluate_space_gravity("mars-earth-g", true, &mars_earth).passed);

    // Vacuum airborne audio > 0
    let mut vac_audio = valid_space(GravityRegime::LunarLowG, 1_620, 0);
    vac_audio.exterior_airborne_audio_mj = 450;
    let out_v = evaluate_space_gravity("vac-audio", true, &vac_audio);
    assert!(!out_v.passed);
    assert!(out_v.failed_checks.iter().any(|c| c == "vacuum_exterior_airborne_audio_mj>0"));

    // Orbital energy drift > 100 bps triggers Rule 26d / EvidenceNeglect
    let mut drift = valid_space(GravityRegime::OrbitalKeplerianNBody, 0, 0);
    drift.orbital_energy_drift_bps = 101;
    let out_d = evaluate_space_gravity("orb-drift", true, &drift);
    assert!(!out_d.passed);
    assert!(out_d.rules_triggered.iter().any(|r| r == "Rule 26d"));
    assert!(out_d.violations.contains(&SlashViolationClass::EvidenceNeglect));

    // Zero-G forced floor rejected
    let mut forced = valid_space(GravityRegime::ZeroGMicrogravity, 0, 0);
    forced.b1_ground_gap_waiver_applied = false;
    forced.forced_floor_snapping_applied = true;
    assert!(!evaluate_space_gravity("zerog-forced", true, &forced).passed);
}

#[test]
fn suite_sealing_human_no_slash_and_payload_mismatch_guard() {
    let bad_case = BehavioralTestCase {
        test_id: "b15-moon-bad".into(),
        behavior_pack_id: BehaviorPackId::B15_SpaceOrbitalGravityPhysics,
        is_mandatory: true,
        payload: BehaviorCheckPayload::SpaceOrbitalGravity({
            let mut s = valid_space(GravityRegime::LunarLowG, 1_620, 0);
            s.measured_gravity_mm_per_s2 = 9_807;
            s.orbital_energy_drift_bps = 450;
            s
        }),
    };

    // NaturalPerson never receives slashes even on mandatory failure.
    let human_suite = base_suite(GravityRegime::LunarLowG, ActorKind::NaturalPerson, vec![bad_case.clone()]);
    let human_bundle = evaluate_behavioral_suite(&human_suite).unwrap();
    assert!(!human_bundle.all_mandatory_passed);
    assert!(human_bundle.violations.is_empty());
    assert!(human_bundle.outcomes[0].violations.is_empty());
    assert!(!human_bundle.coaching_hints.is_empty());
    verify_behavioral_proof_bundle(&human_bundle).unwrap();

    // ModelProcessAgent incurs BehavioralContract + EvidenceNeglect.
    let ai_suite = base_suite(GravityRegime::LunarLowG, ActorKind::ModelProcessAgent, vec![bad_case]);
    let ai_bundle = evaluate_behavioral_suite(&ai_suite).unwrap();
    assert!(ai_bundle.violations.contains(&SlashViolationClass::BehavioralContract));
    assert!(ai_bundle.violations.contains(&SlashViolationClass::EvidenceNeglect));
    verify_behavioral_proof_bundle(&ai_bundle).unwrap();

    // Tampered bundle fails digest check.
    let mut tampered = ai_bundle.clone();
    tampered.all_mandatory_passed = true;
    assert!(verify_behavioral_proof_bundle(&tampered).is_err());

    // Mismatched pack_id vs payload fails closed.
    let mismatch = BehavioralTestCase {
        test_id: "spoof".into(),
        behavior_pack_id: BehaviorPackId::B15_SpaceOrbitalGravityPhysics,
        is_mandatory: true,
        payload: BehaviorCheckPayload::Grounding(valid_grounding(GravityRegime::ZeroGMicrogravity)),
    };
    let mismatch_suite = base_suite(GravityRegime::ZeroGMicrogravity, ActorKind::ModelProcessAgent, vec![mismatch]);
    assert!(evaluate_behavioral_suite(&mismatch_suite).is_err());
}

#[test]
fn custom_b6_and_extended_b7_to_b14_packs() {
    let custom_ok = CustomInteractionCheck {
        simulate_ms: 4_000,
        ticks_executed: 240,
        wall_clock_ms: 800,
        determinism_seed_hex: "deadbeef01234567".into(),
        external_io_attempted: false,
        assertions: vec![CustomMetricAssertion {
            metric_key: "rotor_angular_velocity_mrad_per_s".into(),
            observed: 950,
            eq: None,
            min: Some(300),
            max: Some(1_800),
        }],
    };
    assert!(evaluate_custom_interaction("b6-ok", true, &custom_ok).passed);
    let mut custom_bad = custom_ok;
    custom_bad.external_io_attempted = true;
    assert!(!evaluate_custom_interaction("b6-io", true, &custom_bad).passed);

    assert!(evaluate_fluid_buoyancy("b7", true, &FluidBuoyancyCheck { waterline_error_mm: 5, max_waterline_error_mm: 20, roll_recovery_ms: 800, watertight_hull: true, propulsion_verified: true }).passed);
    assert!(evaluate_aerodynamics_flight("b8", true, &AerodynamicsFlightCheck { trim_equilibrium_ok: true, max_uncommanded_roll_mrad: 20, max_allowed_roll_mrad: 50, rotor_or_wing_sweep_collisions: 0, max_touchdown_penetration_mm: 2 }).passed);
    assert!(evaluate_soft_body_fsi("b9", true, &SoftBodyClothFsiFractureCheck { cloth_body_clip_tris: 0, fsi_divergence_frames: 0, fracture_nan_fragments: 0 }).passed);
    assert!(evaluate_multi_agent_crowd("b10", true, &MultiAgentCrowdAndDialogueCheck { crowd_deadlock_count: 0, inter_agent_penetration_events: 0, facs_viseme_sync_err_max_ms: 25 }).passed);
    assert!(evaluate_environment_audio("b11", true, &EnvironmentTransitionAndAudioSyncCheck { monotonic_wetness_roughness_ok: true, general_flash_peak_milli_hz: 1_200, cut_exposure_jump_milli_ev: 900, av_sync_max_offset_ms: 20 }).passed);
    assert!(evaluate_interactive_ui("b12", true, &InteractiveUiAndA11yNavCheck { keyboard_focus_traps: 0, input_modality_parity_ok: true, diegetic_min_glyph_arcmin: 14 }).passed);
    assert!(evaluate_save_load_replay("b13", true, &SaveLoadReplayDeterminismCheck { replay_state_digest_match: true, orphaned_entity_count: 0, post_load_physics_spike_mm: 0 }).passed);
    assert!(evaluate_networked_crdt("b14", true, &NetworkedCrdtStateSyncCheck { crdt_convergence_digest_match: true, max_entity_desync_mm: 4, max_allowed_desync_mm: 10, duplicate_authority_mutations: 0 }).passed);
}

#[test]
fn golden_adversarial_vectors_json_parity() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("adversarial_vectors.json");
    let raw = std::fs::read_to_string(path).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let vec_by_id = |id: &str| -> &serde_json::Value {
        doc["vectors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["vector_id"].as_str() == Some(id))
            .unwrap()
    };

    let v2a = &vec_by_id("HACK-02a")["attack_case"];
    let mut veh = valid_vehicle();
    veh.zero_input_drift_mm = v2a["zero_input_drift_mm"].as_u64().unwrap();
    veh.unbraked_grade_15pct_rolled_back = v2a["unbraked_grade_15pct_rolled_back"].as_bool().unwrap();
    veh.halted_by_barrier = v2a["barrier_block_halted_vehicle"].as_bool().unwrap();
    veh.barrier_penetration_mm = v2a["barrier_penetration_mm"].as_u64().unwrap();
    veh.collider_visual_iou_bps = v2a["collider_visual_iou_bps"].as_u64().unwrap();
    assert!(!evaluate_vehicle("HACK-02a", true, &veh).passed);

    let v2b = &vec_by_id("HACK-02b")["attack_case"];
    let mut f = valid_fauna();
    f.foot_slide_max_mm = v2b["locomotion_foot_slide_max_mm"].as_u64().unwrap();
    f.min_joint_excursion_mrad = v2b["min_hip_knee_ankle_excursion_mrad"].as_u64().unwrap();
    f.takeoff_impulse_milli_ns = v2b["takeoff_impulse_milli_ns"].as_i64().unwrap();
    f.parabolic_residual_mm = v2b["ballistic_parabolic_residual_mm"].as_u64().unwrap();
    assert!(!evaluate_fauna("HACK-02b", true, &f).passed);

    let v2c = &vec_by_id("HACK-02c")["attack_case"];
    let mut cam = valid_camera();
    cam.input_responsiveness_bps = v2c["camera_input_responsiveness_bps"].as_u64().unwrap();
    cam.subject_in_frustum_bps = v2c["subject_in_frustum_bps"].as_u64().unwrap();
    assert!(!evaluate_camera("HACK-02c", true, &cam).passed);

    let v_moon = &vec_by_id("B15-EARTH-G-ON-MOON")["attack_case"];
    let mut moon = valid_space(GravityRegime::LunarLowG, v_moon["expected_surface_gravity_mm_per_s2"].as_u64().unwrap(), 0);
    moon.measured_gravity_mm_per_s2 = v_moon["measured_gravity_mm_per_s2"].as_u64().unwrap();
    assert!(!evaluate_space_gravity("B15-EARTH-G-ON-MOON", true, &moon).passed);

    let v_vac = &vec_by_id("B15-VACUUM-AUDIO")["attack_case"];
    let mut vac = valid_space(GravityRegime::LunarLowG, 1_620, v_vac["surface_pressure_pa"].as_u64().unwrap());
    vac.exterior_airborne_audio_mj = v_vac["exterior_airborne_acoustic_energy_mj"].as_u64().unwrap();
    assert!(!evaluate_space_gravity("B15-VACUUM-AUDIO", true, &vac).passed);

    let v_orb = &vec_by_id("B15-ORBITAL-DRIFT")["attack_case"];
    let mut orb = valid_space(GravityRegime::OrbitalKeplerianNBody, 0, 0);
    orb.orbital_energy_drift_bps = v_orb["orbital_energy_drift_bps"].as_u64().unwrap();
    let orb_out = evaluate_space_gravity("B15-ORBITAL-DRIFT", true, &orb);
    assert!(!orb_out.passed && orb_out.violations == vec![SlashViolationClass::EvidenceNeglect]);
}
