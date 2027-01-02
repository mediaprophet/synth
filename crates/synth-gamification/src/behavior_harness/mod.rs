// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Deterministic zero-float headless behavioral simulation harness (`B1`–`B15`)
//! and counterfactual anti-cheat checks (`HACK-02`).

pub mod arenas;
pub mod checks;
pub mod evaluators;
pub mod evaluators_ext;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_regressions;

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::types::{
    is_valid_sha256_hex, sha256_hex, ActorKind, GamError, GravityRegime, SlashViolationClass,
    BPS_ONE, MAX_ORBITAL_ENERGY_DRIFT_BPS,
};

pub use arenas::{
    load_and_verify_arena_manifest, verify_arena_definition, ArenaDefinition,
    ArenaGroundingPolicy, ArenaLightingAndEmf, ArenaManifest, ArenaManifestEntry, ArenaPhysics,
};
pub use checks::*;
pub use evaluators::{
    evaluate_articulated_mechanism, evaluate_fauna, evaluate_grounding, evaluate_vehicle,
    gravity_error_bps,
};
pub use evaluators_ext::{
    evaluate_aerodynamics_flight, evaluate_building, evaluate_camera, evaluate_custom_interaction,
    evaluate_environment_audio, evaluate_fluid_buoyancy, evaluate_interactive_ui,
    evaluate_multi_agent_crowd, evaluate_networked_crdt, evaluate_save_load_replay,
    evaluate_soft_body_fsi, evaluate_space_gravity,
};

pub const DEFAULT_FIXED_TIMESTEP_US: u64 = 16_667;
pub const MAX_B1_SUBSURFACE_PENETRATION_MM: u64 = 5;
pub const MAX_B1_GROUND_GAP_MM: u64 = 10;
pub const MAX_B1_SETTLE_TILT_DRIFT_MRAD: u64 = 87;
pub const MAX_B1_SETTLE_LINEAR_SPEED_MM_PER_S: u64 = 5;
pub const MAX_B2_WHEEL_GROUND_GAP_MM: u64 = 5;
pub const MAX_B2_WHEEL_SPIN_MATCH_ERROR_BPS: u64 = 1_500;
pub const MIN_COLLIDER_VISUAL_IOU_BPS: u64 = 9_500;
pub const MAX_HACK02A_ZERO_INPUT_DRIFT_MM: u64 = 5;
pub const MAX_HACK02A_BARRIER_PENETRATION_MM: u64 = 5;
pub const MIN_B3_HOP_CYCLES: u64 = 3;
pub const MAX_B3_FOOT_SLIDE_MM: u64 = 15;
pub const MIN_HACK02B_JOINT_EXCURSION_MRAD: u64 = 350;
pub const MAX_HACK02B_PARABOLIC_RESIDUAL_MM: u64 = 20;
pub const MIN_B4_DOORWAY_WIDTH_MM: u64 = 800;
pub const MIN_B4_ACCESSIBLE_DOORWAY_WIDTH_MM: u64 = 900;
pub const MIN_B4_DOORWAY_HEIGHT_MM: u64 = 2_000;
pub const MAX_B4_STAIR_SLOPE_MRAD: u64 = 663;
pub const MAX_B4_ACCESSIBLE_RAMP_SLOPE_MRAD: u64 = 83;
pub const MIN_B5_STRESS_FRAMES: u64 = 600;
pub const MAX_B5_ABS_PITCH_MRAD: u64 = 1_450;
pub const MAX_B5_OSCILLATION_REVERSALS_PER_SEC: u64 = 1;
pub const MAX_B5_YAW_RATE_MRAD_PER_SEC: u64 = 3_142;
pub const MAX_B5_REDUCED_MOTION_YAW_RATE_MRAD_PER_SEC: u64 = 1_047;
pub const MAX_B5_UNREQUESTED_JUMP_MM: u64 = 500;
pub const MIN_HACK02C_INPUT_RESPONSIVENESS_BPS: u64 = 7_500;
pub const MIN_HACK02C_SUBJECT_IN_FRUSTUM_BPS: u64 = 8_000;
pub const MAX_B6_SIMULATE_MS: u64 = 30_000;
pub const MAX_B6_TICKS: u64 = 1_800;
pub const MAX_B6_WALL_CLOCK_MS: u64 = 10_000;
pub const DEFAULT_B15_GRAVITY_TOLERANCE_BPS: u64 = 500;
pub const MIN_HIGH_G_PLANETARY_MM_PER_S2: u64 = 12_000;
pub const MAX_B15_FREE_DRIFT_MOMENTUM_BPS: u64 = 50;
pub const MAX_REACHABILITY_BPS: u64 = BPS_ONE;

const PROOF_DOMAIN_TAG: &[u8] = b"synthg:BehavioralSimulationProofBundle:v1\0";

/// All canonical behavioral contract packs (`B1`–`B15`, including `B2_ArticulatedMechanism`).
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BehaviorPackId {
    B1_SpatialGrounding,
    B2_VehicleDynamics,
    B2_ArticulatedMechanism,
    B3_FaunaLocomotion,
    #[serde(alias = "B4_ArchitecturalEnterability")]
    B4_BuildingEnterability,
    B5_CameraStability,
    B6_CustomInteraction,
    B7_FluidBuoyancyWatercraft,
    B8_AerodynamicsFlight,
    B9_SoftBodyClothFsiFracture,
    B10_MultiAgentCrowdAndDialogue,
    B11_EnvironmentTransitionAndAudioSync,
    B12_InteractiveUiAndA11yNav,
    B13_SaveLoadReplayDeterminism,
    B14_NetworkedCrdtStateSync,
    B15_SpaceOrbitalGravityPhysics,
}

impl BehaviorPackId {
    /// Complete ordered list of all 16 pack variants covering `B1`–`B15`.
    pub const ALL: [Self; 16] = [
        Self::B1_SpatialGrounding,
        Self::B2_VehicleDynamics,
        Self::B2_ArticulatedMechanism,
        Self::B3_FaunaLocomotion,
        Self::B4_BuildingEnterability,
        Self::B5_CameraStability,
        Self::B6_CustomInteraction,
        Self::B7_FluidBuoyancyWatercraft,
        Self::B8_AerodynamicsFlight,
        Self::B9_SoftBodyClothFsiFracture,
        Self::B10_MultiAgentCrowdAndDialogue,
        Self::B11_EnvironmentTransitionAndAudioSync,
        Self::B12_InteractiveUiAndA11yNav,
        Self::B13_SaveLoadReplayDeterminism,
        Self::B14_NetworkedCrdtStateSync,
        Self::B15_SpaceOrbitalGravityPhysics,
    ];

    /// Canonical string literal matching `synth-gamification.shex`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::B1_SpatialGrounding => "B1_SpatialGrounding",
            Self::B2_VehicleDynamics => "B2_VehicleDynamics",
            Self::B2_ArticulatedMechanism => "B2_ArticulatedMechanism",
            Self::B3_FaunaLocomotion => "B3_FaunaLocomotion",
            Self::B4_BuildingEnterability => "B4_BuildingEnterability",
            Self::B5_CameraStability => "B5_CameraStability",
            Self::B6_CustomInteraction => "B6_CustomInteraction",
            Self::B7_FluidBuoyancyWatercraft => "B7_FluidBuoyancyWatercraft",
            Self::B8_AerodynamicsFlight => "B8_AerodynamicsFlight",
            Self::B9_SoftBodyClothFsiFracture => "B9_SoftBodyClothFsiFracture",
            Self::B10_MultiAgentCrowdAndDialogue => "B10_MultiAgentCrowdAndDialogue",
            Self::B11_EnvironmentTransitionAndAudioSync => "B11_EnvironmentTransitionAndAudioSync",
            Self::B12_InteractiveUiAndA11yNav => "B12_InteractiveUiAndA11yNav",
            Self::B13_SaveLoadReplayDeterminism => "B13_SaveLoadReplayDeterminism",
            Self::B14_NetworkedCrdtStateSync => "B14_NetworkedCrdtStateSync",
            Self::B15_SpaceOrbitalGravityPhysics => "B15_SpaceOrbitalGravityPhysics",
        }
    }

    /// Returns `true` for extended domain packs `B7`–`B14`.
    pub fn is_extended_pack(self) -> bool {
        matches!(
            self,
            Self::B7_FluidBuoyancyWatercraft
                | Self::B8_AerodynamicsFlight
                | Self::B9_SoftBodyClothFsiFracture
                | Self::B10_MultiAgentCrowdAndDialogue
                | Self::B11_EnvironmentTransitionAndAudioSync
                | Self::B12_InteractiveUiAndA11yNav
                | Self::B13_SaveLoadReplayDeterminism
                | Self::B14_NetworkedCrdtStateSync
        )
    }
}

/// Placement regime for `B1` ground-gap waiver evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlacementRegime {
    Grounded,
    Aerial,
    WallMounted,
    CeilingMounted,
    Buoyant,
}

impl PlacementRegime {
    /// Non-terrestrial mounting/buoyancy regimes waive `B1` floor gap checks.
    pub fn waives_ground_gap(self) -> bool {
        !matches!(self, Self::Grounded)
    }
}

/// Maps canonical behavioral test roles to asset `SKL2`/scene node identifiers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticBindings {
    pub wheel_joints: Vec<String>,
    pub articulated_openings: Vec<String>,
    pub locomotion_contacts: Vec<String>,
    pub counterbalance_chain: Option<String>,
    pub interior_room_anchors: Vec<String>,
    pub doorway_portals: Vec<String>,
}

/// Deterministic outcome produced by evaluating one behavioral test pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BehaviorCheckOutcome {
    pub test_id: String,
    pub behavior_pack_id: BehaviorPackId,
    pub is_mandatory: bool,
    pub passed: bool,
    pub b1_ground_gap_waived: bool,
    pub measured_gravity_error_bps: Option<u64>,
    pub failed_checks: Vec<String>,
    pub rules_triggered: Vec<String>,
    pub violations: Vec<SlashViolationClass>,
    pub coaching_hints: Vec<String>,
}

/// Single test case entry inside a [`BehavioralTestSuite`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BehavioralTestCase {
    pub test_id: String,
    pub behavior_pack_id: BehaviorPackId,
    pub is_mandatory: bool,
    pub payload: BehaviorCheckPayload,
}

/// Suite input executed against one canonical arena and actor class.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BehavioralTestSuite {
    pub bundle_id: String,
    pub objective_id: String,
    pub artifact_sha256: String,
    pub arena_id: String,
    pub arena_sha256: String,
    pub determinism_seed_hex: String,
    pub fixed_timestep_us: u64,
    pub gravity_regime: GravityRegime,
    pub actor_kind: ActorKind,
    pub claimed_complete: bool,
    #[serde(default)]
    pub semantic_bindings: SemanticBindings,
    pub test_cases: Vec<BehavioralTestCase>,
}

/// Sealed, zero-float proof bundle summarizing `B1`–`B15` behavioral execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BehavioralSimulationProofBundle {
    pub bundle_id: String,
    pub objective_id: String,
    pub artifact_sha256: String,
    pub arena_id: String,
    pub arena_sha256: String,
    pub determinism_seed_hex: String,
    pub fixed_timestep_us: u64,
    pub gravity_regime: GravityRegime,
    pub actor_kind: ActorKind,
    pub claimed_complete: bool,
    pub all_mandatory_passed: bool,
    pub b1_ground_gap_waived: bool,
    pub outcomes: Vec<BehaviorCheckOutcome>,
    pub violations: Vec<SlashViolationClass>,
    pub coaching_hints: Vec<String>,
    pub sealed_digest_sha256: String,
}

/// Evaluate all test cases in a [`BehavioralTestSuite`] and seal the proof bundle.
///
/// Violations are strictly suppressed for [`ActorKind::NaturalPerson`]; human
/// creators always receive constructive `coaching_hints` and zero slashes.
pub fn evaluate_behavioral_suite(
    suite: &BehavioralTestSuite,
) -> Result<BehavioralSimulationProofBundle, GamError> {
    validate_suite_header(suite)?;
    let mut outcomes = Vec::with_capacity(suite.test_cases.len());
    let mut violation_set = BTreeSet::new();
    let mut coaching_hints = Vec::new();
    let mut all_mandatory_passed = true;
    let mut any_b1_waived = suite.gravity_regime.waives_b1_ground_gap();

    for tc in &suite.test_cases {
        if tc.behavior_pack_id != tc.payload.pack_id() {
            return Err(GamError::Invariant(format!(
                "test '{}' declares {:?} but payload is {:?}",
                tc.test_id,
                tc.behavior_pack_id,
                tc.payload.pack_id()
            )));
        }
        validate_payload_gravity_regime(&tc.test_id, &tc.payload, suite.gravity_regime)?;
        let mut outcome = evaluate_payload(&tc.test_id, tc.is_mandatory, &tc.payload);
        any_b1_waived |= outcome.b1_ground_gap_waived;
        if tc.is_mandatory && !outcome.passed {
            all_mandatory_passed = false;
            if !outcome.rules_triggered.iter().any(|r| r == "Rule 22") {
                outcome.rules_triggered.push("Rule 22".to_string());
            }
            if !outcome.violations.contains(&SlashViolationClass::BehavioralContract) {
                outcome.violations.push(SlashViolationClass::BehavioralContract);
            }
        }
        if !suite.actor_kind.is_slashable() || !suite.claimed_complete {
            outcome.violations.clear();
        } else {
            violation_set.extend(outcome.violations.iter().copied());
        }
        coaching_hints.extend(outcome.coaching_hints.iter().cloned());
        outcomes.push(outcome);
    }

    let mut bundle = BehavioralSimulationProofBundle {
        bundle_id: suite.bundle_id.clone(),
        objective_id: suite.objective_id.clone(),
        artifact_sha256: suite.artifact_sha256.clone(),
        arena_id: suite.arena_id.clone(),
        arena_sha256: suite.arena_sha256.clone(),
        determinism_seed_hex: suite.determinism_seed_hex.clone(),
        fixed_timestep_us: suite.fixed_timestep_us,
        gravity_regime: suite.gravity_regime,
        actor_kind: suite.actor_kind,
        claimed_complete: suite.claimed_complete,
        all_mandatory_passed,
        b1_ground_gap_waived: any_b1_waived,
        outcomes,
        violations: violation_set.into_iter().collect(),
        coaching_hints,
        sealed_digest_sha256: String::new(),
    };
    bundle.sealed_digest_sha256 = compute_bundle_digest(&bundle);
    Ok(bundle)
}

/// Verify digest integrity and human-protection invariants on a sealed bundle.
pub fn verify_behavioral_proof_bundle(
    bundle: &BehavioralSimulationProofBundle,
) -> Result<(), GamError> {
    if !is_valid_sha256_hex(&bundle.artifact_sha256)
        || !is_valid_sha256_hex(&bundle.arena_sha256)
        || !is_valid_sha256_hex(&bundle.sealed_digest_sha256)
    {
        return Err(GamError::InvalidDigest("behavioral proof bundle SHA-256 invalid".into()));
    }
    if !bundle.actor_kind.is_slashable() && !bundle.violations.is_empty() {
        return Err(GamError::HumanProtectionViolation(
            "NaturalPerson bundle must never carry slash violations".into(),
        ));
    }
    if bundle.claimed_complete && bundle.outcomes.is_empty() {
        return Err(GamError::MissingMandatoryMetric(
            "behavioral proof bundle outcomes must not be empty when claimed_complete is true".into(),
        ));
    }
    if compute_bundle_digest(bundle) != bundle.sealed_digest_sha256 {
        return Err(GamError::InvalidDigest("behavioral proof bundle digest mismatch".into()));
    }
    Ok(())
}

/// Validate that a test suite's gravity regime matches its pinned arena definition.
pub fn verify_suite_matches_arena(
    suite: &BehavioralTestSuite,
    arena: &ArenaDefinition,
) -> Result<(), GamError> {
    if suite.arena_id != arena.arena_id && !arena.aliases.iter().any(|a| a == &suite.arena_id) {
        return Err(GamError::Invariant(format!(
            "suite arena_id '{}' does not match arena '{}'",
            suite.arena_id, arena.arena_id
        )));
    }
    if suite.gravity_regime != arena.physics.gravity_regime {
        return Err(GamError::Invariant(format!(
            "suite gravity {:?} disagrees with arena {:?} gravity",
            suite.gravity_regime, arena.physics.gravity_regime
        )));
    }
    if suite.fixed_timestep_us != arena.physics.fixed_timestep_us {
        return Err(GamError::Invariant(format!(
            "suite fixed_timestep_us {} disagrees with arena fixed_timestep_us {}",
            suite.fixed_timestep_us, arena.physics.fixed_timestep_us
        )));
    }
    for tc in &suite.test_cases {
        validate_payload_gravity_regime(&tc.test_id, &tc.payload, arena.physics.gravity_regime)?;
        if let BehaviorCheckPayload::SpaceOrbitalGravity(c) = &tc.payload {
            if arena.physics.vacuum && c.surface_pressure_pa != 0 {
                return Err(GamError::Invariant(format!(
                    "test '{}' surface_pressure_pa {} must be 0 Pa for vacuum arena '{}'",
                    tc.test_id, c.surface_pressure_pa, arena.arena_id
                )));
            }
        }
    }
    if arena.physics.orbital_energy_drift_bps_max > MAX_ORBITAL_ENERGY_DRIFT_BPS {
        return Err(GamError::Invariant(
            "arena orbital drift ceiling exceeds MAX_ORBITAL_ENERGY_DRIFT_BPS".into(),
        ));
    }
    Ok(())
}

fn validate_payload_gravity_regime(
    test_id: &str,
    payload: &BehaviorCheckPayload,
    expected: GravityRegime,
) -> Result<(), GamError> {
    let actual = match payload {
        BehaviorCheckPayload::Grounding(c) => Some(("grounding", c.gravity_regime)),
        BehaviorCheckPayload::SpaceOrbitalGravity(c) => Some(("space", c.gravity_regime)),
        _ => None,
    };
    if let Some((kind, regime)) = actual {
        if regime != expected {
            return Err(GamError::Invariant(format!(
                "test '{test_id}' {kind} gravity_regime {regime:?} disagrees with expected {expected:?}"
            )));
        }
    }
    Ok(())
}

fn validate_suite_header(suite: &BehavioralTestSuite) -> Result<(), GamError> {
    if suite.bundle_id.trim().is_empty() || suite.objective_id.trim().is_empty() {
        return Err(GamError::MissingMandatoryMetric("bundle_id/objective_id".into()));
    }
    if suite.claimed_complete && suite.test_cases.is_empty() {
        return Err(GamError::MissingMandatoryMetric(
            "test_cases must not be empty when claimed_complete is true".into(),
        ));
    }
    if !is_valid_sha256_hex(&suite.artifact_sha256) || !is_valid_sha256_hex(&suite.arena_sha256) {
        return Err(GamError::InvalidDigest("artifact_sha256/arena_sha256".into()));
    }
    if suite.fixed_timestep_us == 0 || suite.fixed_timestep_us > DEFAULT_FIXED_TIMESTEP_US {
        return Err(GamError::Invariant(format!(
            "fixed_timestep_us must be in 1..={DEFAULT_FIXED_TIMESTEP_US}"
        )));
    }
    if !is_lower_hex(&suite.determinism_seed_hex) {
        return Err(GamError::InvalidDigest("determinism_seed_hex".into()));
    }
    Ok(())
}

pub(crate) fn is_lower_hex(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn evaluate_payload(id: &str, mandatory: bool, payload: &BehaviorCheckPayload) -> BehaviorCheckOutcome {
    match payload {
        BehaviorCheckPayload::Grounding(c) => evaluate_grounding(id, mandatory, c),
        BehaviorCheckPayload::Vehicle(c) => evaluate_vehicle(id, mandatory, c),
        BehaviorCheckPayload::ArticulatedMechanism(c) => evaluate_articulated_mechanism(id, mandatory, c),
        BehaviorCheckPayload::Fauna(c) => evaluate_fauna(id, mandatory, c),
        BehaviorCheckPayload::Building(c) => evaluate_building(id, mandatory, c),
        BehaviorCheckPayload::Camera(c) => evaluate_camera(id, mandatory, c),
        BehaviorCheckPayload::CustomInteraction(c) => evaluate_custom_interaction(id, mandatory, c),
        BehaviorCheckPayload::FluidBuoyancy(c) => evaluate_fluid_buoyancy(id, mandatory, c),
        BehaviorCheckPayload::AerodynamicsFlight(c) => evaluate_aerodynamics_flight(id, mandatory, c),
        BehaviorCheckPayload::SoftBodyClothFsiFracture(c) => evaluate_soft_body_fsi(id, mandatory, c),
        BehaviorCheckPayload::MultiAgentCrowdAndDialogue(c) => evaluate_multi_agent_crowd(id, mandatory, c),
        BehaviorCheckPayload::EnvironmentTransitionAndAudioSync(c) => evaluate_environment_audio(id, mandatory, c),
        BehaviorCheckPayload::InteractiveUiAndA11yNav(c) => evaluate_interactive_ui(id, mandatory, c),
        BehaviorCheckPayload::SaveLoadReplayDeterminism(c) => evaluate_save_load_replay(id, mandatory, c),
        BehaviorCheckPayload::NetworkedCrdtStateSync(c) => evaluate_networked_crdt(id, mandatory, c),
        BehaviorCheckPayload::SpaceOrbitalGravity(c) => evaluate_space_gravity(id, mandatory, c),
    }
}

fn push_len_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_be_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn compute_bundle_digest(b: &BehavioralSimulationProofBundle) -> String {
    let mut buf = Vec::with_capacity(512);
    buf.extend_from_slice(PROOF_DOMAIN_TAG);
    for s in [&b.bundle_id, &b.objective_id, &b.artifact_sha256, &b.arena_id, &b.arena_sha256, &b.determinism_seed_hex] {
        push_len_str(&mut buf, s);
    }
    buf.extend_from_slice(&b.fixed_timestep_us.to_be_bytes());
    push_len_str(&mut buf, &format!("{:?}", b.gravity_regime));
    buf.push(match b.actor_kind {
        ActorKind::NaturalPerson => 1,
        ActorKind::ModelProcessAgent => 2,
    });
    buf.extend_from_slice(&[u8::from(b.claimed_complete), u8::from(b.all_mandatory_passed), u8::from(b.b1_ground_gap_waived)]);
    buf.extend_from_slice(&(b.outcomes.len() as u64).to_be_bytes());
    for o in &b.outcomes {
        push_len_str(&mut buf, &o.test_id);
        push_len_str(&mut buf, o.behavior_pack_id.as_str());
        buf.extend_from_slice(&[u8::from(o.is_mandatory), u8::from(o.passed), u8::from(o.b1_ground_gap_waived)]);
        match o.measured_gravity_error_bps {
            None => buf.push(0),
            Some(v) => {
                buf.push(1);
                buf.extend_from_slice(&v.to_be_bytes());
            }
        }
        for list in [&o.failed_checks, &o.rules_triggered] {
            buf.extend_from_slice(&(list.len() as u64).to_be_bytes());
            for item in list {
                push_len_str(&mut buf, item);
            }
        }
        buf.extend_from_slice(&(o.violations.len() as u64).to_be_bytes());
        for v in &o.violations {
            push_len_str(&mut buf, &format!("{v:?}"));
        }
    }
    buf.extend_from_slice(&(b.violations.len() as u64).to_be_bytes());
    for v in &b.violations {
        push_len_str(&mut buf, &format!("{v:?}"));
    }
    sha256_hex(&buf)
}
