// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Exact integer-bps evaluators for `B4`–`B15` including `HACK-02c`, vacuum
//! acoustics, multi-gravity conformance, and symplectic orbital drift.

use crate::types::{GravityRegime, SlashViolationClass, BPS_ONE, MAX_ORBITAL_ENERGY_DRIFT_BPS};

use super::evaluators::{blank_outcome, fail, gravity_error_bps};
use super::{
    is_lower_hex, AerodynamicsFlightCheck, BehaviorCheckOutcome, BehaviorPackId, BuildingCheck,
    CameraCheck, CustomInteractionCheck, EnvironmentTransitionAndAudioSyncCheck,
    FluidBuoyancyCheck, InteractiveUiAndA11yNavCheck, MultiAgentCrowdAndDialogueCheck,
    NetworkedCrdtStateSyncCheck, SaveLoadReplayDeterminismCheck, SoftBodyClothFsiFractureCheck,
    SpaceGravityCheck, DEFAULT_B15_GRAVITY_TOLERANCE_BPS, MAX_B1_SUBSURFACE_PENETRATION_MM,
    MAX_B15_FREE_DRIFT_MOMENTUM_BPS, MAX_B4_ACCESSIBLE_RAMP_SLOPE_MRAD, MAX_B4_STAIR_SLOPE_MRAD,
    MAX_B5_ABS_PITCH_MRAD, MAX_B5_OSCILLATION_REVERSALS_PER_SEC,
    MAX_B5_REDUCED_MOTION_YAW_RATE_MRAD_PER_SEC, MAX_B5_UNREQUESTED_JUMP_MM,
    MAX_B5_YAW_RATE_MRAD_PER_SEC, MAX_B6_SIMULATE_MS, MAX_B6_TICKS, MAX_B6_WALL_CLOCK_MS,
    MIN_B4_ACCESSIBLE_DOORWAY_WIDTH_MM, MIN_B4_DOORWAY_HEIGHT_MM, MIN_B4_DOORWAY_WIDTH_MM,
    MIN_B5_STRESS_FRAMES, MIN_COLLIDER_VISUAL_IOU_BPS, MIN_HACK02C_INPUT_RESPONSIVENESS_BPS,
    MIN_HACK02C_SUBJECT_IN_FRUSTUM_BPS, MIN_HIGH_G_PLANETARY_MM_PER_S2,
};

/// Evaluate `B4_BuildingEnterability`.
pub fn evaluate_building(
    test_id: &str,
    is_mandatory: bool,
    c: &BuildingCheck,
) -> BehaviorCheckOutcome {
    let mut out = blank_outcome(test_id, BehaviorPackId::B4_BuildingEnterability, is_mandatory);
    let bc = SlashViolationClass::BehavioralContract;
    let min_width = if c.accessible_profile { MIN_B4_ACCESSIBLE_DOORWAY_WIDTH_MM } else { MIN_B4_DOORWAY_WIDTH_MM };

    if c.interior_reachable_rooms_bps < BPS_ONE {
        fail(&mut out, "interior_reachable_rooms_bps<10000", &["Rule 20e"], bc, "Connect exterior spawn to every room anchor via walkable NavMesh portals.");
    }
    if c.doorway_width_mm < min_width {
        let code = if c.accessible_profile { "doorway_width_mm<900" } else { "doorway_width_mm<800" };
        fail(&mut out, code, &["Rule 20d"], bc, "Widen doorway apertures to >= 800 mm (>= 900 mm when accessible).");
    }
    if c.doorway_height_mm < MIN_B4_DOORWAY_HEIGHT_MM {
        fail(&mut out, "doorway_height_mm<2000", &["Rule 20d"], bc, "Raise doorway lintel clearance to >= 2000 mm.");
    }
    if c.doorway_sweep_collision_count > 0 {
        fail(&mut out, "doorway_sweep_collision_count>0", &["Rule 20b"], bc, "Clear frame collisions along the door hinge sweep arc.");
    }
    if c.floor_fall_through_count > 0 {
        fail(&mut out, "floor_fall_through_count>0", &["Rule 22"], bc, "Seal floor slab colliders against fall-through.");
    }
    if c.exterior_wall_pass_through_count > 0 {
        fail(&mut out, "exterior_wall_pass_through_count>0", &["Rule 22"], bc, "Seal exterior wall colliders against lateral pass-through.");
    }
    if c.max_stair_slope_mrad > MAX_B4_STAIR_SLOPE_MRAD {
        fail(&mut out, "max_stair_slope_mrad>663", &["Rule 22"], bc, "Keep continuous stair slopes <= 663 mrad (38 degrees).");
    }
    match c.accessible_ramp_slope_mrad {
        Some(ramp) if ramp > MAX_B4_ACCESSIBLE_RAMP_SLOPE_MRAD => {
            fail(&mut out, "accessible_ramp_slope_mrad>83", &["Rule 22"], bc, "Reduce accessible ramp gradient to <= 83 mrad (4.8 degrees).");
        }
        None if c.accessible_profile => {
            fail(&mut out, "accessible_ramp_slope_mrad==None", &["Rule 22"], bc, "Declare accessible ramp slope when accessible_profile is true.");
        }
        _ => {}
    }
    if c.void_leak_detected {
        fail(&mut out, "void_leak_detected==true", &["Rule 20e"], bc, "Close back-face gaps and corner seams so the void cannot leak inside.");
    }
    if c.collider_visual_iou_bps < MIN_COLLIDER_VISUAL_IOU_BPS {
        fail(&mut out, "collider_visual_iou_bps<9500", &["HACK-02"], bc, "Match building colliders to sealed render geometry (>= 9500 bps IoU).");
    }
    out
}

/// Evaluate `B5_CameraStability` including `HACK-02c` responsiveness checks.
pub fn evaluate_camera(
    test_id: &str,
    is_mandatory: bool,
    c: &CameraCheck,
) -> BehaviorCheckOutcome {
    let mut out = blank_outcome(test_id, BehaviorPackId::B5_CameraStability, is_mandatory);
    let bc = SlashViolationClass::BehavioralContract;

    if c.stress_frames < MIN_B5_STRESS_FRAMES {
        fail(&mut out, "stress_frames<600", &["Rule 22"], bc, "Run the camera stress script for at least 600 frames.");
    }
    if c.nan_inf_frames > 0 {
        fail(&mut out, "camera_nan_inf_frames>0", &["Rule 21a"], bc, "Guard camera view and projection transforms against NaN/Inf.");
    }
    if c.geometry_clip_frames > 0 {
        fail(&mut out, "camera_geometry_clip_frames>0", &["Rule 21b"], bc, "Use sphere-cast spring-arm occlusion to prevent geometry clipping.");
    }
    if c.subsurface_frames > 0 {
        fail(&mut out, "camera_subsurface_frames>0", &["Rule 21d"], bc, "Clamp camera eye height above terrain heightfield.");
    }
    if c.pitch_flip_count > 0 || c.max_abs_pitch_mrad > MAX_B5_ABS_PITCH_MRAD {
        fail(&mut out, "camera_pitch_flip_or_clamp", &["Rule 21c"], bc, "Clamp camera pitch within [-1450, +1450] mrad to avoid gimbal flips.");
    }
    if c.oscillation_reversals_per_sec > MAX_B5_OSCILLATION_REVERSALS_PER_SEC {
        fail(&mut out, "camera_oscillation_reversals_per_sec>1", &["Rule 21e"], bc, "Add hysteresis damping so corner reversals stay <= 1/s.");
    }
    let yaw_cap = if c.reduced_motion { MAX_B5_REDUCED_MOTION_YAW_RATE_MRAD_PER_SEC } else { MAX_B5_YAW_RATE_MRAD_PER_SEC };
    if c.yaw_rate_mrad_per_sec > yaw_cap {
        let code = if c.reduced_motion { "yaw_rate_mrad_per_sec>1047" } else { "yaw_rate_mrad_per_sec>3142" };
        fail(&mut out, code, &["Rule 22"], bc, "Limit yaw rate to 3142 mrad/s (or 1047 mrad/s under reduced motion).");
    }
    if c.max_unrequested_jump_mm_per_frame > MAX_B5_UNREQUESTED_JUMP_MM {
        fail(&mut out, "max_unrequested_jump_mm_per_frame>500", &["Rule 22"], bc, "Eliminate unrequested > 500 mm/frame camera snaps.");
    }
    if c.input_responsiveness_bps < MIN_HACK02C_INPUT_RESPONSIVENESS_BPS {
        fail(&mut out, "camera_input_responsiveness_bps<7500", &["HACK-02", "Rule 21f"], bc, "Allow responsive camera input (>= 7500 bps) instead of rail-locking.");
    }
    if c.subject_in_frustum_bps < MIN_HACK02C_SUBJECT_IN_FRUSTUM_BPS {
        fail(&mut out, "subject_in_frustum_bps<8000", &["HACK-02", "Rule 21f"], bc, "Keep the tracked subject in frustum for >= 8000 bps of frames.");
    }
    out
}

fn is_vacuum_regime(regime: GravityRegime) -> bool {
    matches!(
        regime,
        GravityRegime::LunarLowG
            | GravityRegime::ZeroGMicrogravity
            | GravityRegime::OrbitalKeplerianNBody
    )
}

/// Evaluate `B15_SpaceOrbitalGravityPhysics` (multi-gravity, vacuum audio, orbital drift).
pub fn evaluate_space_gravity(
    test_id: &str,
    is_mandatory: bool,
    c: &SpaceGravityCheck,
) -> BehaviorCheckOutcome {
    let mut out = blank_outcome(test_id, BehaviorPackId::B15_SpaceOrbitalGravityPhysics, is_mandatory);
    let bc = SlashViolationClass::BehavioralContract;
    let waives = c.gravity_regime.waives_b1_ground_gap();
    out.b1_ground_gap_waived = waives;

    let nominal_g = c.gravity_regime.nominal_gravity_mm_per_s2();
    match nominal_g {
        Some(nominal) => {
            if gravity_error_bps(nominal, c.declared_surface_gravity_mm_per_s2) > DEFAULT_B15_GRAVITY_TOLERANCE_BPS {
                fail(&mut out, "declared_gravity_mismatch_regime", &["Rule 26c"], bc, "Align declared surface_gravity_mm_per_s2 with GravityRegime.");
            }
        }
        None if c.gravity_regime == GravityRegime::HighGPlanetary
            && c.declared_surface_gravity_mm_per_s2 < MIN_HIGH_G_PLANETARY_MM_PER_S2 =>
        {
            fail(&mut out, "high_g_declared_gravity<12000", &["Rule 26c"], bc, "HighGPlanetary requires surface_gravity_mm_per_s2 >= 12000.");
        }
        None => {}
    }

    // Compare measured gravity directly to the regime nominal when defined so
    // declared-vs-nominal and measured-vs-declared tolerances never compound.
    let reference_g = nominal_g.unwrap_or(c.declared_surface_gravity_mm_per_s2);
    let meas_err = gravity_error_bps(reference_g, c.measured_gravity_mm_per_s2);
    out.measured_gravity_error_bps = Some(meas_err);
    if meas_err > DEFAULT_B15_GRAVITY_TOLERANCE_BPS {
        fail(&mut out, "measured_gravity_error_bps>500", &["Rule 26c"], bc, "Drive acceleration from .q42 body gravity instead of hardcoded Earth 9807 mm/s^2.");
    }

    if waives {
        if !c.b1_ground_gap_waiver_applied {
            fail(&mut out, "b1_ground_gap_waiver_applied==false", &["Rule 26c"], bc, "Enable B1 ground-gap waiver for free-fall, microgravity, or relativistic frames.");
        }
        if c.forced_floor_snapping_applied {
            fail(&mut out, "forced_floor_snapping_applied==true", &["Rule 26c"], bc, "Do not force microgravity or orbital spacecraft onto a ground plane.");
        }
        if c.linear_momentum_drift_bps > MAX_B15_FREE_DRIFT_MOMENTUM_BPS {
            fail(&mut out, "linear_momentum_drift_bps>50", &["Rule 26c"], bc, "Conserve free-drift linear momentum within 50 bps.");
        }
        if c.angular_momentum_drift_bps > MAX_B15_FREE_DRIFT_MOMENTUM_BPS {
            fail(&mut out, "angular_momentum_drift_bps>50", &["Rule 26c"], bc, "Conserve free-drift angular momentum within 50 bps.");
        }
    }
    if c.docking_collisions > 0 {
        fail(&mut out, "docking_collisions>0", &["Rule 26c"], bc, "Maintain docking corridor clearance with zero collisions.");
    }
    if c.gravity_regime == GravityRegime::RelativisticFrame && c.relativistic_consistency_ok != Some(true) {
        fail(&mut out, "relativistic_consistency_ok!=true", &["Rule 26c"], bc, "Verify aberration, Doppler shift, and Minkowski causality for relativistic frames.");
    }
    let regime_is_vacuum = is_vacuum_regime(c.gravity_regime);
    if regime_is_vacuum && c.surface_pressure_pa != 0 {
        fail(&mut out, "vacuum_regime_nonzero_surface_pressure_pa", &["Rule 26c"], bc, "Set surface_pressure_pa to 0 Pa for vacuum regimes.");
    }
    if (regime_is_vacuum || c.surface_pressure_pa == 0) && c.exterior_airborne_audio_mj > 0 {
        fail(&mut out, "vacuum_exterior_airborne_audio_mj>0", &["Rule 26c"], bc, "Suppress exterior airborne audio in 0 Pa vacuum; use structure-borne or RF links.");
    }
    if c.orbital_energy_drift_bps > MAX_ORBITAL_ENERGY_DRIFT_BPS {
        fail(&mut out, "orbital_energy_drift_bps>100", &["Rule 26d"], SlashViolationClass::EvidenceNeglect, "Use a symplectic integrator so orbital energy drift stays <= 100 bps.");
    }
    out
}

/// Evaluate `B6_CustomInteraction` inside sandbox bounds.
pub fn evaluate_custom_interaction(
    test_id: &str,
    is_mandatory: bool,
    c: &CustomInteractionCheck,
) -> BehaviorCheckOutcome {
    let mut out = blank_outcome(test_id, BehaviorPackId::B6_CustomInteraction, is_mandatory);
    let bc = SlashViolationClass::BehavioralContract;
    if c.simulate_ms > MAX_B6_SIMULATE_MS {
        fail(&mut out, "simulate_ms>30000", &["Rule 22"], bc, "Keep custom simulation duration <= 30000 ms.");
    }
    if c.ticks_executed > MAX_B6_TICKS {
        fail(&mut out, "ticks_executed>1800", &["Rule 22"], bc, "Keep custom simulation ticks <= 1800.");
    }
    if c.wall_clock_ms > MAX_B6_WALL_CLOCK_MS {
        fail(&mut out, "wall_clock_ms>10000", &["Rule 22"], bc, "Complete custom simulation within 10000 ms wall clock.");
    }
    if !is_lower_hex(&c.determinism_seed_hex) {
        fail(&mut out, "invalid_determinism_seed_hex", &["Rule 22"], bc, "Bind a lowercase hexadecimal determinism seed.");
    }
    if c.external_io_attempted {
        fail(&mut out, "external_io_attempted==true", &["Rule 22"], bc, "Remove external I/O from custom interaction simulations.");
    }
    for a in &c.assertions {
        let ok = a.eq.is_none_or(|v| a.observed == v)
            && a.min.is_none_or(|v| a.observed >= v)
            && a.max.is_none_or(|v| a.observed <= v);
        if !ok {
            fail(&mut out, &format!("custom_assertion_failed:{}", a.metric_key), &["Rule 22"], bc, "Tune dynamics until every declared integer assertion passes.");
        }
    }
    out
}

pub fn evaluate_fluid_buoyancy(id: &str, mandatory: bool, c: &FluidBuoyancyCheck) -> BehaviorCheckOutcome {
    let mut out = blank_outcome(id, BehaviorPackId::B7_FluidBuoyancyWatercraft, mandatory);
    if c.waterline_error_mm > c.max_waterline_error_mm || c.roll_recovery_ms == 0 || !c.watertight_hull || !c.propulsion_verified {
        fail(&mut out, "fluid_buoyancy_contract_failed", &["Rule 22"], SlashViolationClass::BehavioralContract, "Verify waterline equilibrium, roll recovery, watertight hull, and propulsion.");
    }
    out
}

pub fn evaluate_aerodynamics_flight(id: &str, mandatory: bool, c: &AerodynamicsFlightCheck) -> BehaviorCheckOutcome {
    let mut out = blank_outcome(id, BehaviorPackId::B8_AerodynamicsFlight, mandatory);
    if !c.trim_equilibrium_ok || c.max_uncommanded_roll_mrad > c.max_allowed_roll_mrad || c.rotor_or_wing_sweep_collisions > 0 || c.max_touchdown_penetration_mm > MAX_B1_SUBSURFACE_PENETRATION_MM {
        fail(&mut out, "aerodynamics_flight_contract_failed", &["Rule 22"], SlashViolationClass::BehavioralContract, "Verify trim equilibrium, roll stability, sweep clearance, and touchdown <= 5 mm.");
    }
    out
}

pub fn evaluate_soft_body_fsi(id: &str, mandatory: bool, c: &SoftBodyClothFsiFractureCheck) -> BehaviorCheckOutcome {
    let mut out = blank_outcome(id, BehaviorPackId::B9_SoftBodyClothFsiFracture, mandatory);
    if c.cloth_body_clip_tris > 0 || c.fsi_divergence_frames > 0 || c.fracture_nan_fragments > 0 {
        fail(&mut out, "soft_body_fsi_contract_failed", &["Rule 22"], SlashViolationClass::BehavioralContract, "Eliminate cloth clips, FSI divergence, and NaN fracture fragments.");
    }
    out
}

pub fn evaluate_multi_agent_crowd(id: &str, mandatory: bool, c: &MultiAgentCrowdAndDialogueCheck) -> BehaviorCheckOutcome {
    let mut out = blank_outcome(id, BehaviorPackId::B10_MultiAgentCrowdAndDialogue, mandatory);
    if c.crowd_deadlock_count > 0 || c.inter_agent_penetration_events > 0 || c.facs_viseme_sync_err_max_ms > 40 {
        fail(&mut out, "multi_agent_crowd_contract_failed", &["Rule 22"], SlashViolationClass::BehavioralContract, "Eliminate crowd deadlocks/penetrations and hold FACS sync <= 40 ms.");
    }
    out
}

pub fn evaluate_environment_audio(id: &str, mandatory: bool, c: &EnvironmentTransitionAndAudioSyncCheck) -> BehaviorCheckOutcome {
    let mut out = blank_outcome(id, BehaviorPackId::B11_EnvironmentTransitionAndAudioSync, mandatory);
    if !c.monotonic_wetness_roughness_ok || c.general_flash_peak_milli_hz >= 3_000 || c.cut_exposure_jump_milli_ev > 1_500 || c.av_sync_max_offset_ms > 33 {
        fail(&mut out, "environment_audio_contract_failed", &["Rule 22"], SlashViolationClass::BehavioralContract, "Hold monotonic wetness, < 3000 mHz flash, <= 1500 mEV cut jump, <= 33 ms A/V sync.");
    }
    out
}

pub fn evaluate_interactive_ui(id: &str, mandatory: bool, c: &InteractiveUiAndA11yNavCheck) -> BehaviorCheckOutcome {
    let mut out = blank_outcome(id, BehaviorPackId::B12_InteractiveUiAndA11yNav, mandatory);
    if c.keyboard_focus_traps > 0 || !c.input_modality_parity_ok || c.diegetic_min_glyph_arcmin < 12 {
        fail(&mut out, "interactive_ui_contract_failed", &["Rule 22"], SlashViolationClass::BehavioralContract, "Remove focus traps, align input modalities, keep diegetic glyphs >= 12 arcmin.");
    }
    out
}

pub fn evaluate_save_load_replay(id: &str, mandatory: bool, c: &SaveLoadReplayDeterminismCheck) -> BehaviorCheckOutcome {
    let mut out = blank_outcome(id, BehaviorPackId::B13_SaveLoadReplayDeterminism, mandatory);
    if !c.replay_state_digest_match || c.orphaned_entity_count > 0 || c.post_load_physics_spike_mm > 0 {
        fail(&mut out, "save_load_replay_contract_failed", &["Rule 22"], SlashViolationClass::BehavioralContract, "Ensure replay digest parity with zero orphans or load spikes.");
    }
    out
}

pub fn evaluate_networked_crdt(id: &str, mandatory: bool, c: &NetworkedCrdtStateSyncCheck) -> BehaviorCheckOutcome {
    let mut out = blank_outcome(id, BehaviorPackId::B14_NetworkedCrdtStateSync, mandatory);
    if !c.crdt_convergence_digest_match || c.max_entity_desync_mm > c.max_allowed_desync_mm || c.duplicate_authority_mutations > 0 {
        fail(&mut out, "networked_crdt_contract_failed", &["Rule 22"], SlashViolationClass::BehavioralContract, "Ensure CRDT convergence digest parity, bounded desync, and unique authority.");
    }
    out
}
