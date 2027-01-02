// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! All input check structs and typed payload enum for behavioral packs `B1`–`B15`.

use serde::{Deserialize, Serialize};

use crate::types::GravityRegime;

use super::{BehaviorPackId, PlacementRegime};

/// Input measurements for `B1_SpatialGrounding`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroundingCheck {
    pub gravity_regime: GravityRegime,
    pub placement_regime: PlacementRegime,
    pub max_subsurface_penetration_mm: u64,
    pub max_ground_gap_mm: u64,
    pub settle_duration_ms: u64,
    pub final_tilt_drift_mrad: u64,
    pub final_linear_speed_mm_per_s: u64,
    pub scale_within_bounds: bool,
    pub nan_inf_frames: u64,
    #[serde(default)]
    pub forced_floor_snapping_applied: bool,
}

/// Input measurements for `B2_VehicleDynamics` including `HACK-02a` counterfactuals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VehicleCheck {
    pub wheel_ground_gap_mm: u64,
    pub max_subsurface_penetration_mm: u64,
    pub chassis_belly_clearance_mm: u64,
    pub drive_distance_mm: u64,
    pub min_drive_mm: u64,
    pub wheel_spin_match_error_bps: u64,
    pub turn_yaw_delta_mrad: u64,
    pub min_turn_yaw_mrad: u64,
    pub articulated_sweep_collision_count: u64,
    pub interior_cavity_verified: bool,
    pub zero_input_drift_mm: u64,
    pub unbraked_grade_15pct_rolled_back: bool,
    pub halted_by_barrier: bool,
    pub barrier_penetration_mm: u64,
    pub collider_visual_iou_bps: u64,
}

/// Input measurements for standalone `B2_ArticulatedMechanism` checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArticulatedMechanismCheck {
    pub target_open_mrad: u64,
    pub achieved_open_mrad: u64,
    pub limit_overshoot_mrad: u64,
    pub articulated_sweep_collision_count: u64,
    pub interior_cavity_verified: bool,
    pub collider_visual_iou_bps: u64,
}

/// Input measurements for `B3_FaunaLocomotion` including `HACK-02b` counterfactuals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaunaCheck {
    pub hop_cycles: u64,
    pub airborne_apex_mm: u64,
    pub min_airborne_apex_mm: u64,
    pub foot_slide_max_mm: u64,
    pub max_subsurface_penetration_mm: u64,
    pub rom_self_intersection_tris: u64,
    pub max_joint_angle_exceed_mrad: u64,
    pub min_joint_excursion_mrad: u64,
    pub takeoff_impulse_milli_ns: i64,
    pub parabolic_residual_mm: u64,
}

/// Input measurements for `B4_BuildingEnterability`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildingCheck {
    pub interior_reachable_rooms_bps: u64,
    pub doorway_width_mm: u64,
    pub doorway_height_mm: u64,
    pub accessible_profile: bool,
    pub doorway_sweep_collision_count: u64,
    pub floor_fall_through_count: u64,
    pub exterior_wall_pass_through_count: u64,
    pub max_stair_slope_mrad: u64,
    pub accessible_ramp_slope_mrad: Option<u64>,
    pub void_leak_detected: bool,
    pub collider_visual_iou_bps: u64,
}

/// Input measurements for `B5_CameraStability` including `HACK-02c` counterfactuals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraCheck {
    pub stress_frames: u64,
    pub nan_inf_frames: u64,
    pub geometry_clip_frames: u64,
    pub subsurface_frames: u64,
    pub pitch_flip_count: u64,
    pub max_abs_pitch_mrad: u64,
    pub oscillation_reversals_per_sec: u64,
    pub yaw_rate_mrad_per_sec: u64,
    pub reduced_motion: bool,
    pub max_unrequested_jump_mm_per_frame: u64,
    pub input_responsiveness_bps: u64,
    pub subject_in_frustum_bps: u64,
}

/// Deterministic integer assertion for `B6_CustomInteraction`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomMetricAssertion {
    pub metric_key: String,
    pub observed: i128,
    pub eq: Option<i128>,
    pub min: Option<i128>,
    pub max: Option<i128>,
}

/// Input measurements for sandboxed `B6_CustomInteraction` rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomInteractionCheck {
    pub simulate_ms: u64,
    pub ticks_executed: u64,
    pub wall_clock_ms: u64,
    pub determinism_seed_hex: String,
    pub external_io_attempted: bool,
    pub assertions: Vec<CustomMetricAssertion>,
}

/// Input measurements for `B7_FluidBuoyancyWatercraft`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FluidBuoyancyCheck {
    pub waterline_error_mm: u64,
    pub max_waterline_error_mm: u64,
    pub roll_recovery_ms: u64,
    pub watertight_hull: bool,
    pub propulsion_verified: bool,
}

/// Input measurements for `B8_AerodynamicsFlight`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AerodynamicsFlightCheck {
    pub trim_equilibrium_ok: bool,
    pub max_uncommanded_roll_mrad: u64,
    pub max_allowed_roll_mrad: u64,
    pub rotor_or_wing_sweep_collisions: u64,
    pub max_touchdown_penetration_mm: u64,
}

/// Input measurements for `B9_SoftBodyClothFsiFracture`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoftBodyClothFsiFractureCheck {
    pub cloth_body_clip_tris: u64,
    pub fsi_divergence_frames: u64,
    pub fracture_nan_fragments: u64,
}

/// Input measurements for `B10_MultiAgentCrowdAndDialogue`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiAgentCrowdAndDialogueCheck {
    pub crowd_deadlock_count: u64,
    pub inter_agent_penetration_events: u64,
    pub facs_viseme_sync_err_max_ms: u64,
}

/// Input measurements for `B11_EnvironmentTransitionAndAudioSync`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvironmentTransitionAndAudioSyncCheck {
    pub monotonic_wetness_roughness_ok: bool,
    pub general_flash_peak_milli_hz: u64,
    pub cut_exposure_jump_milli_ev: u64,
    pub av_sync_max_offset_ms: u64,
}

/// Input measurements for `B12_InteractiveUiAndA11yNav`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InteractiveUiAndA11yNavCheck {
    pub keyboard_focus_traps: u64,
    pub input_modality_parity_ok: bool,
    pub diegetic_min_glyph_arcmin: u64,
}

/// Input measurements for `B13_SaveLoadReplayDeterminism`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveLoadReplayDeterminismCheck {
    pub replay_state_digest_match: bool,
    pub orphaned_entity_count: u64,
    pub post_load_physics_spike_mm: u64,
}

/// Input measurements for `B14_NetworkedCrdtStateSync`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkedCrdtStateSyncCheck {
    pub crdt_convergence_digest_match: bool,
    pub max_entity_desync_mm: u64,
    pub max_allowed_desync_mm: u64,
    pub duplicate_authority_mutations: u64,
}

/// Input measurements for `B15_SpaceOrbitalGravityPhysics`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceGravityCheck {
    pub gravity_regime: GravityRegime,
    pub declared_surface_gravity_mm_per_s2: u64,
    pub measured_gravity_mm_per_s2: u64,
    pub surface_pressure_pa: u64,
    pub exterior_airborne_audio_mj: u64,
    pub orbital_energy_drift_bps: u64,
    pub b1_ground_gap_waiver_applied: bool,
    pub forced_floor_snapping_applied: bool,
    pub linear_momentum_drift_bps: u64,
    pub angular_momentum_drift_bps: u64,
    pub docking_collisions: u64,
    pub relativistic_consistency_ok: Option<bool>,
}

/// Typed measurement payload matched strictly to its `BehaviorPackId`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BehaviorCheckPayload {
    Grounding(GroundingCheck),
    Vehicle(VehicleCheck),
    ArticulatedMechanism(ArticulatedMechanismCheck),
    Fauna(FaunaCheck),
    Building(BuildingCheck),
    Camera(CameraCheck),
    CustomInteraction(CustomInteractionCheck),
    FluidBuoyancy(FluidBuoyancyCheck),
    AerodynamicsFlight(AerodynamicsFlightCheck),
    SoftBodyClothFsiFracture(SoftBodyClothFsiFractureCheck),
    MultiAgentCrowdAndDialogue(MultiAgentCrowdAndDialogueCheck),
    EnvironmentTransitionAndAudioSync(EnvironmentTransitionAndAudioSyncCheck),
    InteractiveUiAndA11yNav(InteractiveUiAndA11yNavCheck),
    SaveLoadReplayDeterminism(SaveLoadReplayDeterminismCheck),
    NetworkedCrdtStateSync(NetworkedCrdtStateSyncCheck),
    SpaceOrbitalGravity(SpaceGravityCheck),
}

impl BehaviorCheckPayload {
    /// Returns the exact canonical `BehaviorPackId` governed by this payload.
    pub fn pack_id(&self) -> BehaviorPackId {
        match self {
            Self::Grounding(_) => BehaviorPackId::B1_SpatialGrounding,
            Self::Vehicle(_) => BehaviorPackId::B2_VehicleDynamics,
            Self::ArticulatedMechanism(_) => BehaviorPackId::B2_ArticulatedMechanism,
            Self::Fauna(_) => BehaviorPackId::B3_FaunaLocomotion,
            Self::Building(_) => BehaviorPackId::B4_BuildingEnterability,
            Self::Camera(_) => BehaviorPackId::B5_CameraStability,
            Self::CustomInteraction(_) => BehaviorPackId::B6_CustomInteraction,
            Self::FluidBuoyancy(_) => BehaviorPackId::B7_FluidBuoyancyWatercraft,
            Self::AerodynamicsFlight(_) => BehaviorPackId::B8_AerodynamicsFlight,
            Self::SoftBodyClothFsiFracture(_) => BehaviorPackId::B9_SoftBodyClothFsiFracture,
            Self::MultiAgentCrowdAndDialogue(_) => BehaviorPackId::B10_MultiAgentCrowdAndDialogue,
            Self::EnvironmentTransitionAndAudioSync(_) => {
                BehaviorPackId::B11_EnvironmentTransitionAndAudioSync
            }
            Self::InteractiveUiAndA11yNav(_) => BehaviorPackId::B12_InteractiveUiAndA11yNav,
            Self::SaveLoadReplayDeterminism(_) => BehaviorPackId::B13_SaveLoadReplayDeterminism,
            Self::NetworkedCrdtStateSync(_) => BehaviorPackId::B14_NetworkedCrdtStateSync,
            Self::SpaceOrbitalGravity(_) => BehaviorPackId::B15_SpaceOrbitalGravityPhysics,
        }
    }
}
