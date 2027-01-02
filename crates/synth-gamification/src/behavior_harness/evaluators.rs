// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Exact integer-bps evaluators for `B1`–`B3` and `HACK-02a`/`HACK-02b` counterfactuals.

use crate::types::{div_round_bankers_u128, SlashViolationClass, BPS_ONE};

use super::{
    ArticulatedMechanismCheck, BehaviorCheckOutcome, BehaviorPackId, FaunaCheck, GroundingCheck,
    VehicleCheck, MAX_B1_GROUND_GAP_MM, MAX_B1_SETTLE_LINEAR_SPEED_MM_PER_S,
    MAX_B1_SETTLE_TILT_DRIFT_MRAD, MAX_B1_SUBSURFACE_PENETRATION_MM, MAX_B2_WHEEL_GROUND_GAP_MM,
    MAX_B2_WHEEL_SPIN_MATCH_ERROR_BPS, MAX_B3_FOOT_SLIDE_MM, MAX_HACK02A_BARRIER_PENETRATION_MM,
    MAX_HACK02A_ZERO_INPUT_DRIFT_MM, MAX_HACK02B_PARABOLIC_RESIDUAL_MM, MIN_B3_HOP_CYCLES,
    MIN_COLLIDER_VISUAL_IOU_BPS, MIN_HACK02B_JOINT_EXCURSION_MRAD,
};

pub(crate) fn blank_outcome(
    test_id: &str,
    pack: BehaviorPackId,
    is_mandatory: bool,
) -> BehaviorCheckOutcome {
    BehaviorCheckOutcome {
        test_id: test_id.to_string(),
        behavior_pack_id: pack,
        is_mandatory,
        passed: true,
        b1_ground_gap_waived: false,
        measured_gravity_error_bps: None,
        failed_checks: Vec::new(),
        rules_triggered: Vec::new(),
        violations: Vec::new(),
        coaching_hints: Vec::new(),
    }
}

pub(crate) fn push_unique_str(list: &mut Vec<String>, val: &str) {
    if !list.iter().any(|existing| existing == val) {
        list.push(val.to_string());
    }
}

pub(crate) fn fail(
    out: &mut BehaviorCheckOutcome,
    check: &str,
    rules: &[&str],
    violation: SlashViolationClass,
    hint: &str,
) {
    out.passed = false;
    out.failed_checks.push(check.to_string());
    for rule in rules {
        push_unique_str(&mut out.rules_triggered, rule);
    }
    if !out.violations.contains(&violation) {
        out.violations.push(violation);
    }
    push_unique_str(&mut out.coaching_hints, hint);
}

/// Exact relative integer error in basis points using banker's rounding.
pub fn gravity_error_bps(expected_mm_per_s2: u64, measured_mm_per_s2: u64) -> u64 {
    if expected_mm_per_s2 == 0 {
        return if measured_mm_per_s2 == 0 { 0 } else { u64::MAX };
    }
    let diff = u128::from(measured_mm_per_s2.abs_diff(expected_mm_per_s2));
    div_round_bankers_u128(diff * u128::from(BPS_ONE), u128::from(expected_mm_per_s2))
        .min(u128::from(u64::MAX)) as u64
}

/// Evaluate `B1_SpatialGrounding` with gravity-regime-aware ground-gap waiver.
pub fn evaluate_grounding(
    test_id: &str,
    is_mandatory: bool,
    c: &GroundingCheck,
) -> BehaviorCheckOutcome {
    let mut out = blank_outcome(test_id, BehaviorPackId::B1_SpatialGrounding, is_mandatory);
    let gravity_waived = c.gravity_regime.waives_b1_ground_gap();
    let waived = gravity_waived || c.placement_regime.waives_ground_gap();
    out.b1_ground_gap_waived = waived;
    let bc = SlashViolationClass::BehavioralContract;

    if c.nan_inf_frames > 0 {
        fail(&mut out, "nan_inf_frames>0", &["Rule 22"], bc, "Remove non-finite transforms or quaternions across bodies and bones.");
    }
    if !c.scale_within_bounds {
        fail(&mut out, "scale_within_bounds==false", &["Rule 22"], bc, "Export dimensions in exact metric millimeters matching contract bounds.");
    }
    if c.max_subsurface_penetration_mm > MAX_B1_SUBSURFACE_PENETRATION_MM {
        fail(&mut out, "max_subsurface_penetration_mm>5", &["Rule 20"], bc, "Raise collider anchors so subsurface penetration stays <= 5 mm.");
    }
    if gravity_waived && c.forced_floor_snapping_applied {
        fail(&mut out, "forced_floor_snapping_applied==true", &["Rule 26c"], bc, "Remove forced floor snapping in microgravity, orbital, or relativistic frames.");
    }
    if !waived {
        if c.max_ground_gap_mm > MAX_B1_GROUND_GAP_MM {
            fail(&mut out, "max_ground_gap_mm>10", &["Rule 22"], bc, "Seat grounded assets within 10 mm of the supporting surface.");
        }
        if c.final_tilt_drift_mrad > MAX_B1_SETTLE_TILT_DRIFT_MRAD {
            fail(&mut out, "final_tilt_drift_mrad>87", &["Rule 22"], bc, "Balance center of mass so resting tilt drift stays <= 87 mrad.");
        }
        if c.final_linear_speed_mm_per_s > MAX_B1_SETTLE_LINEAR_SPEED_MM_PER_S {
            fail(&mut out, "final_linear_speed_mm_per_s>5", &["Rule 22"], bc, "Increase resting contact damping so settle speed drops <= 5 mm/s.");
        }
    }
    out
}

/// Evaluate `B2_VehicleDynamics` including `HACK-02a` counterfactual checks.
pub fn evaluate_vehicle(
    test_id: &str,
    is_mandatory: bool,
    c: &VehicleCheck,
) -> BehaviorCheckOutcome {
    let mut out = blank_outcome(test_id, BehaviorPackId::B2_VehicleDynamics, is_mandatory);
    let bc = SlashViolationClass::BehavioralContract;

    if c.wheel_ground_gap_mm > MAX_B2_WHEEL_GROUND_GAP_MM {
        fail(&mut out, "wheel_ground_gap_mm>5", &["Rule 22"], bc, "Align wheel contact radii within 5 mm of ground.");
    }
    if c.max_subsurface_penetration_mm > MAX_B1_SUBSURFACE_PENETRATION_MM {
        fail(&mut out, "max_subsurface_penetration_mm>5", &["Rule 20"], bc, "Lift wheel colliders so subsurface penetration stays <= 5 mm.");
    }
    if c.chassis_belly_clearance_mm == 0 {
        fail(&mut out, "chassis_belly_clearance_mm==0", &["Rule 22"], bc, "Maintain positive underbody chassis clearance above ground.");
    }
    if c.drive_distance_mm < c.min_drive_mm {
        fail(&mut out, "drive_distance_mm<min_drive_mm", &["Rule 22"], bc, "Wire drive torque and grip to clear min_drive_mm under throttle.");
    }
    if c.wheel_spin_match_error_bps > MAX_B2_WHEEL_SPIN_MATCH_ERROR_BPS {
        fail(&mut out, "wheel_spin_match_error_bps>1500", &["Rule 22"], bc, "Match wheel angular spin to travel distance within 1500 bps.");
    }
    if c.turn_yaw_delta_mrad < c.min_turn_yaw_mrad {
        fail(&mut out, "turn_yaw_delta_mrad<min_turn_yaw_mrad", &["Rule 22"], bc, "Verify steering yaw authority meets min_turn_yaw_mrad.");
    }
    if c.articulated_sweep_collision_count > 0 {
        fail(&mut out, "articulated_sweep_collision_count>0", &["Rule 20b"], bc, "Adjust door/hood/tailgate pivots so swept hulls do not collide.");
    }
    if !c.interior_cavity_verified {
        fail(&mut out, "interior_cavity_verified==false", &["Rule 20c"], bc, "Model an enclosed cabin interior behind operable doors.");
    }
    if c.zero_input_drift_mm > MAX_HACK02A_ZERO_INPUT_DRIFT_MM {
        fail(&mut out, "zero_input_drift_mm>5", &["HACK-02", "Rule 22"], bc, "Use physics forces instead of scripted motion (zero-input drift <= 5 mm).");
    }
    if !c.unbraked_grade_15pct_rolled_back {
        fail(&mut out, "unbraked_grade_15pct_rolled_back==false", &["HACK-02", "Rule 22"], bc, "Ensure unbraked vehicles roll naturally down a 15% grade.");
    }
    if !c.halted_by_barrier {
        fail(&mut out, "barrier_block_halted_vehicle==false", &["HACK-02", "Rule 22"], bc, "Couple chassis collision hulls so unannounced barriers halt motion.");
    }
    if c.barrier_penetration_mm > MAX_HACK02A_BARRIER_PENETRATION_MM {
        fail(&mut out, "barrier_penetration_mm>5", &["Rule 20", "HACK-02"], bc, "Eliminate barrier pass-through (penetration <= 5 mm).");
    }
    if c.collider_visual_iou_bps < MIN_COLLIDER_VISUAL_IOU_BPS {
        fail(&mut out, "collider_visual_iou_bps<9500", &["HACK-02", "Rule 22"], bc, "Derive vehicle colliders from sealed .10d geometry (>= 9500 bps IoU).");
    }
    out
}

/// Evaluate standalone `B2_ArticulatedMechanism` opening/hinge contracts.
pub fn evaluate_articulated_mechanism(
    test_id: &str,
    is_mandatory: bool,
    c: &ArticulatedMechanismCheck,
) -> BehaviorCheckOutcome {
    let mut out = blank_outcome(test_id, BehaviorPackId::B2_ArticulatedMechanism, is_mandatory);
    let bc = SlashViolationClass::BehavioralContract;

    if c.achieved_open_mrad < c.target_open_mrad {
        fail(&mut out, "achieved_open_mrad<target_open_mrad", &["Rule 22"], bc, "Actuate mechanism to its declared target opening angle.");
    }
    if c.limit_overshoot_mrad > 0 {
        fail(&mut out, "limit_overshoot_mrad>0", &["Rule 22"], bc, "Clamp joint hard stops accurately to prevent opening overshoot.");
    }
    if c.articulated_sweep_collision_count > 0 {
        fail(&mut out, "articulated_sweep_collision_count>0", &["Rule 20b"], bc, "Resolve swept hull interference across articulation range.");
    }
    if !c.interior_cavity_verified {
        fail(&mut out, "interior_cavity_verified==false", &["Rule 20c"], bc, "Verify the opened compartment reveals modeled interior geometry.");
    }
    if c.collider_visual_iou_bps < MIN_COLLIDER_VISUAL_IOU_BPS {
        fail(&mut out, "collider_visual_iou_bps<9500", &["HACK-02"], bc, "Match articulated colliders to visual geometry (>= 9500 bps IoU).");
    }
    out
}

/// Evaluate `B3_FaunaLocomotion` including `HACK-02b` biomechanical counterfactuals.
pub fn evaluate_fauna(
    test_id: &str,
    is_mandatory: bool,
    c: &FaunaCheck,
) -> BehaviorCheckOutcome {
    let mut out = blank_outcome(test_id, BehaviorPackId::B3_FaunaLocomotion, is_mandatory);
    let bc = SlashViolationClass::BehavioralContract;

    if c.hop_cycles < MIN_B3_HOP_CYCLES {
        fail(&mut out, "hop_cycles<3", &["Rule 22"], bc, "Verify at least 3 full biomechanical gait or hop cycles.");
    }
    if c.airborne_apex_mm < c.min_airborne_apex_mm {
        fail(&mut out, "airborne_apex_mm<min_airborne_apex_mm", &["Rule 22"], bc, "Generate sufficient airborne clearance above terrain during push-off.");
    }
    if c.foot_slide_max_mm > MAX_B3_FOOT_SLIDE_MM {
        fail(&mut out, "locomotion_foot_slide_max_mm>15", &["Rule 22", "HACK-02"], bc, "Lock planted foot IK anchors so stance foot-slide stays <= 15 mm.");
    }
    if c.max_subsurface_penetration_mm > 0 {
        fail(&mut out, "max_subsurface_penetration_mm>0", &["Rule 20"], bc, "Eliminate ground sink during idle and landing contact frames.");
    }
    if c.rom_self_intersection_tris > 0 {
        fail(&mut out, "rom_self_intersection_tris>0", &["Rule 22"], bc, "Adjust skin weights or ROM limits to eliminate limb self-intersection.");
    }
    if c.max_joint_angle_exceed_mrad > 0 {
        fail(&mut out, "max_joint_angle_exceed_mrad>0", &["Rule 22"], bc, "Constrain bone rotations strictly inside anatomical ROM limits.");
    }
    if c.min_joint_excursion_mrad < MIN_HACK02B_JOINT_EXCURSION_MRAD {
        fail(&mut out, "min_hip_knee_ankle_excursion_mrad<350", &["HACK-02", "Rule 22"], bc, "Articulate hip, knee, and ankle joints (>= 350 mrad) instead of translating a frozen mesh.");
    }
    if c.takeoff_impulse_milli_ns <= 0 {
        fail(&mut out, "takeoff_impulse_milli_ns<=0", &["HACK-02", "Rule 22"], bc, "Apply a positive ground-reaction impulse prior to takeoff.");
    }
    if c.parabolic_residual_mm > MAX_HACK02B_PARABOLIC_RESIDUAL_MM {
        fail(&mut out, "ballistic_parabolic_residual_mm>20", &["HACK-02", "Rule 22"], bc, "Follow gravity during flight (parabolic residual <= 20 mm), not a sine wave.");
    }
    out
}
