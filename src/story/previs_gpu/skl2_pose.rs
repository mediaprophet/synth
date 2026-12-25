// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::spatial_math::pga::{
    motor_mul, motor_translate, rotor_from_axis_angle, sandwich_point, Motor as EtalonPgaMotor,
};
use etalon_render::studio_story::studio_previs::SANCTUARY_POSE_BIT31;
use qualia_core_db::story_bible::FLICKS_PER_SECOND;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

use crate::story::breakdown_cube::{CameraRigSpec, ShotListEntry};

use super::math::{add3, dot3, mul_mat4_vec4, scale3, shortest_arc_rotor, sub3};
use super::raster_helpers::build_camera_basis;
use super::types::{StageEllipsoidPrimitive, SKL2_GUIDE_JOINT_COUNT};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Skl2Archetype {
    Humanoid,
    Fauna,
}

/// 3D Projective Geometric Algebra ($\mathcal{G}_{3,0,1}$) dual-quaternion motor.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct PgaMotor3D {
    pub rotor: [f32; 4],
    pub dual: [f32; 4],
    pub translation: [f32; 3],
}

impl From<EtalonPgaMotor> for PgaMotor3D {
    fn from(m: EtalonPgaMotor) -> Self {
        let norm = m.normalize();
        Self {
            rotor: norm.r,
            dual: norm.d,
            translation: norm.translation(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Skl2JointTransform {
    pub joint_index: u16,
    pub parent_index: Option<u16>,
    pub joint_name: String,
    pub bone_length_m: f32,
    pub local_motor: PgaMotor3D,
    pub world_motor: PgaMotor3D,
    pub world_position: [f32; 3],
    pub screen_xy_px: [f32; 2],
    pub screen_uv: [f32; 2],
    pub linear_depth_m: f32,
    pub in_frustum: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Skl2ActorPose {
    pub actor_id: String,
    pub archetype: Skl2Archetype,
    pub sanctuary_tainted_local_only: bool,
    pub pose_class_mask: u32,
    pub root_motor: PgaMotor3D,
    pub joints: Vec<Skl2JointTransform>,
    pub bone_edges: Vec<[u16; 2]>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GuidePoseFrame {
    pub frame_index: u32,
    pub timestamp_flicks: u64,
    pub camera_position: [f32; 3],
    pub camera_look_at: [f32; 3],
    pub actors: Vec<Skl2ActorPose>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GuidePoseSkl2Document {
    pub schema: String,
    pub shot_id: String,
    pub scene_id: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub flick_rate_per_second: u64,
    pub joint_count_per_actor: usize,
    pub frames: Vec<GuidePoseFrame>,
}

pub(super) struct JointRestTemplate {
    pub(super) name: &'static str,
    pub(super) parent: Option<u16>,
    pub(super) offset: [f32; 3],
    pub(super) osc_axis: [f32; 3],
    pub(super) osc_amp_rad: f32,
    pub(super) osc_phase: f32,
}

pub(super) const HUMANOID_17_TEMPLATE: [JointRestTemplate; SKL2_GUIDE_JOINT_COUNT] = [
    JointRestTemplate { name: "pelvis_root", parent: None, offset: [0.0, 0.92, 0.0], osc_axis: [0.0, 1.0, 0.0], osc_amp_rad: 0.04, osc_phase: 0.0 },
    JointRestTemplate { name: "lumbar_spine", parent: Some(0), offset: [0.0, 0.22, 0.0], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.05, osc_phase: 0.3 },
    JointRestTemplate { name: "thorax_chest", parent: Some(1), offset: [0.0, 0.26, 0.0], osc_axis: [0.0, 1.0, 0.0], osc_amp_rad: 0.08, osc_phase: 0.6 },
    JointRestTemplate { name: "cervical_neck", parent: Some(2), offset: [0.0, 0.16, 0.0], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.06, osc_phase: 1.0 },
    JointRestTemplate { name: "cranium_head", parent: Some(3), offset: [0.0, 0.16, 0.02], osc_axis: [0.0, 1.0, 0.0], osc_amp_rad: 0.10, osc_phase: 1.2 },
    JointRestTemplate { name: "left_clavicle_shoulder", parent: Some(2), offset: [-0.19, 0.10, 0.0], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.22, osc_phase: 0.0 },
    JointRestTemplate { name: "left_elbow", parent: Some(5), offset: [-0.04, -0.28, 0.02], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.26, osc_phase: 0.4 },
    JointRestTemplate { name: "left_wrist_hand", parent: Some(6), offset: [-0.02, -0.25, 0.05], osc_axis: [0.0, 0.0, 1.0], osc_amp_rad: 0.12, osc_phase: 0.8 },
    JointRestTemplate { name: "right_clavicle_shoulder", parent: Some(2), offset: [0.19, 0.10, 0.0], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.22, osc_phase: std::f32::consts::PI },
    JointRestTemplate { name: "right_elbow", parent: Some(8), offset: [0.04, -0.28, 0.02], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.26, osc_phase: std::f32::consts::PI + 0.4 },
    JointRestTemplate { name: "right_wrist_hand", parent: Some(9), offset: [0.02, -0.25, 0.05], osc_axis: [0.0, 0.0, 1.0], osc_amp_rad: 0.12, osc_phase: std::f32::consts::PI + 0.8 },
    JointRestTemplate { name: "left_hip", parent: Some(0), offset: [-0.11, -0.05, 0.0], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.18, osc_phase: std::f32::consts::PI },
    JointRestTemplate { name: "left_knee", parent: Some(11), offset: [0.0, -0.43, 0.01], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.22, osc_phase: std::f32::consts::PI + 0.5 },
    JointRestTemplate { name: "left_ankle_foot", parent: Some(12), offset: [0.0, -0.42, 0.02], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.10, osc_phase: std::f32::consts::PI + 1.0 },
    JointRestTemplate { name: "right_hip", parent: Some(0), offset: [0.11, -0.05, 0.0], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.18, osc_phase: 0.0 },
    JointRestTemplate { name: "right_knee", parent: Some(14), offset: [0.0, -0.43, 0.01], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.22, osc_phase: 0.5 },
    JointRestTemplate { name: "right_ankle_foot", parent: Some(15), offset: [0.0, -0.42, 0.02], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.10, osc_phase: 1.0 },
];

const FAUNA_17_TEMPLATE: [JointRestTemplate; SKL2_GUIDE_JOINT_COUNT] = [
    JointRestTemplate { name: "sacrum_pelvis", parent: None, offset: [0.0, 0.58, -0.35], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.06, osc_phase: 0.0 },
    JointRestTemplate { name: "lumbar_vertebra", parent: Some(0), offset: [0.0, 0.06, 0.28], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.10, osc_phase: 0.2 },
    JointRestTemplate { name: "thoracic_spine", parent: Some(1), offset: [0.0, 0.06, 0.28], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.08, osc_phase: 0.5 },
    JointRestTemplate { name: "cervical_neck", parent: Some(2), offset: [0.0, 0.18, 0.18], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.16, osc_phase: 0.8 },
    JointRestTemplate { name: "skull_muzzle", parent: Some(3), offset: [0.0, 0.12, 0.16], osc_axis: [0.0, 1.0, 0.0], osc_amp_rad: 0.14, osc_phase: 1.1 },
    JointRestTemplate { name: "left_scapula_shoulder", parent: Some(2), offset: [-0.14, -0.06, 0.04], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.28, osc_phase: 0.0 },
    JointRestTemplate { name: "left_carpus_elbow", parent: Some(5), offset: [0.0, -0.26, -0.02], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.30, osc_phase: 0.4 },
    JointRestTemplate { name: "left_manus_paw", parent: Some(6), offset: [0.0, -0.24, 0.04], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.18, osc_phase: 0.8 },
    JointRestTemplate { name: "right_scapula_shoulder", parent: Some(2), offset: [0.14, -0.06, 0.04], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.28, osc_phase: std::f32::consts::PI },
    JointRestTemplate { name: "right_carpus_elbow", parent: Some(8), offset: [0.0, -0.26, -0.02], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.30, osc_phase: std::f32::consts::PI + 0.4 },
    JointRestTemplate { name: "right_manus_paw", parent: Some(9), offset: [0.0, -0.24, 0.04], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.18, osc_phase: std::f32::consts::PI + 0.8 },
    JointRestTemplate { name: "left_femur_hip", parent: Some(0), offset: [-0.13, -0.04, 0.0], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.26, osc_phase: std::f32::consts::PI },
    JointRestTemplate { name: "left_tibia_stifle", parent: Some(11), offset: [0.0, -0.28, -0.04], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.30, osc_phase: std::f32::consts::PI + 0.5 },
    JointRestTemplate { name: "left_tarsus_pes", parent: Some(12), offset: [0.0, -0.26, 0.05], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.16, osc_phase: std::f32::consts::PI + 0.9 },
    JointRestTemplate { name: "right_femur_hip", parent: Some(0), offset: [0.13, -0.04, 0.0], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.26, osc_phase: 0.0 },
    JointRestTemplate { name: "right_tibia_stifle", parent: Some(14), offset: [0.0, -0.28, -0.04], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.30, osc_phase: 0.5 },
    JointRestTemplate { name: "right_tarsus_pes", parent: Some(15), offset: [0.0, -0.26, 0.05], osc_axis: [1.0, 0.0, 0.0], osc_amp_rad: 0.16, osc_phase: 0.9 },
];

/// Evaluate a hierarchical 17-joint `SKL2` rig via PGA dual-quaternion forward kinematics and
/// project all joints to screen-space 2D keypoints for the active `CameraRigSpec`.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_17joint_skl2_actor_pose(
    actor_id: &str,
    archetype: Skl2Archetype,
    root_pos: [f32; 3],
    yaw_rad: f32,
    time_sec: f32,
    camera_rig: &CameraRigSpec,
    width: u32,
    height: u32,
    sanctuary_tainted_local_only: bool,
    pose_class_mask: u32,
) -> Result<Skl2ActorPose, String> {
    let cam = build_camera_basis(camera_rig, width.max(16), height.max(16), 0.15, 250.0)?;
    let root_motor = EtalonPgaMotor::from_translation_axis_angle(
        root_pos,
        [0.0, 1.0, 0.0],
        yaw_rad,
    )
    .normalize();

    let template = match archetype {
        Skl2Archetype::Humanoid => &HUMANOID_17_TEMPLATE,
        Skl2Archetype::Fauna => &FAUNA_17_TEMPLATE,
    };

    let mut world_motors = Vec::with_capacity(SKL2_GUIDE_JOINT_COUNT);
    let mut joints = Vec::with_capacity(SKL2_GUIDE_JOINT_COUNT);
    let mut bone_edges = Vec::with_capacity(SKL2_GUIDE_JOINT_COUNT - 1);
    let w_f = width.max(16) as f32;
    let h_f = height.max(16) as f32;

    for (idx, jt) in template.iter().enumerate() {
        let theta = (time_sec * 3.2 + jt.osc_phase).sin() * jt.osc_amp_rad;
        let rot_m = EtalonPgaMotor::from_rotor(rotor_from_axis_angle(jt.osc_axis, theta));
        let local_m = motor_mul(motor_translate(jt.offset), rot_m).normalize();
        let parent_m = match jt.parent {
            Some(p) => world_motors[p as usize],
            None => root_motor,
        };
        let world_m = motor_mul(parent_m, local_m).normalize();
        world_motors.push(world_m);

        let world_pos = sandwich_point(world_m, [0.0, 0.0, 0.0]);
        let clip = mul_mat4_vec4(cam.view_proj, [world_pos[0], world_pos[1], world_pos[2], 1.0]);
        let (screen_xy_px, screen_uv, linear_depth_m, in_frustum) = if clip[3] > 0.05 {
            let ndc_x = clip[0] / clip[3];
            let ndc_y = clip[1] / clip[3];
            let ndc_z = clip[2] / clip[3];
            let u = 0.5 + 0.5 * ndc_x;
            let v = 0.5 - 0.5 * ndc_y;
            let inside = (0.0..=1.0).contains(&ndc_z)
                && (0.0..=1.0).contains(&u)
                && (0.0..=1.0).contains(&v);
            ([u * w_f, v * h_f], [u, v], clip[3], inside)
        } else {
            ([0.0, 0.0], [0.0, 0.0], 0.0, false)
        };

        if let Some(p) = jt.parent {
            bone_edges.push([p, idx as u16]);
        }

        let bone_length_m = dot3(jt.offset, jt.offset).sqrt();
        joints.push(Skl2JointTransform {
            joint_index: idx as u16,
            parent_index: jt.parent,
            joint_name: jt.name.to_string(),
            bone_length_m,
            local_motor: PgaMotor3D::from(local_m),
            world_motor: PgaMotor3D::from(world_m),
            world_position: world_pos,
            screen_xy_px,
            screen_uv,
            linear_depth_m,
            in_frustum,
        });
    }

    Ok(Skl2ActorPose {
        actor_id: actor_id.to_string(),
        archetype,
        sanctuary_tainted_local_only,
        pose_class_mask,
        root_motor: PgaMotor3D::from(root_motor),
        joints,
        bone_edges,
    })
}

/// Convert an evaluated 17-joint `Skl2ActorPose` into oriented 3D capsule-like ellipsoids
/// aligned strictly with the hierarchical `world_position` bone edges for Z-buffered rasterization.
pub fn actor_pose_to_stage_ellipsoids(
    pose: &Skl2ActorPose,
    prev_pose: Option<&Skl2ActorPose>,
    asset_id: u32,
    material_id: u32,
    base_albedo: [f32; 3],
) -> Vec<StageEllipsoidPrimitive> {
    let mut out = Vec::with_capacity(pose.bone_edges.len() + 2);
    for &[p_idx, c_idx] in &pose.bone_edges {
        let p0 = pose.joints[p_idx as usize].world_position;
        let p1 = pose.joints[c_idx as usize].world_position;
        let seg = sub3(p1, p0);
        let len = dot3(seg, seg).sqrt();
        if len < 0.03 {
            continue;
        }
        let center = scale3(add3(p0, p1), 0.5);
        let radius_xz = match c_idx {
            1 | 2 => 0.13,
            3 | 4 => 0.075,
            5 | 8 => 0.075,
            11 | 14 => 0.085,
            _ => 0.055,
        };
        let rotor = shortest_arc_rotor([0.0, 1.0, 0.0], seg);
        let (prev_center, prev_rotor) = if let Some(pp) = prev_pose {
            let q0 = pp.joints[p_idx as usize].world_position;
            let q1 = pp.joints[c_idx as usize].world_position;
            (
                scale3(add3(q0, q1), 0.5),
                shortest_arc_rotor([0.0, 1.0, 0.0], sub3(q1, q0)),
            )
        } else {
            (center, rotor)
        };
        let tint = if c_idx <= 4 {
            base_albedo
        } else {
            scale3(base_albedo, 0.82)
        };
        out.push(StageEllipsoidPrimitive {
            center_world: center,
            half_extents: [radius_xz, len * 0.55, radius_xz],
            orientation_rotor: rotor,
            prev_center_world: prev_center,
            prev_orientation_rotor: prev_rotor,
            albedo_linear: tint,
            asset_id,
            material_id,
            pose_class_mask: pose.pose_class_mask,
            is_protected_natural_person: pose.sanctuary_tainted_local_only,
        });
    }

    if let Some(head) = pose.joints.get(4) {
        let prev_head = prev_pose
            .and_then(|pp| pp.joints.get(4))
            .unwrap_or(head);
        out.push(StageEllipsoidPrimitive {
            center_world: head.world_position,
            half_extents: [0.11, 0.13, 0.12],
            orientation_rotor: head.world_motor.rotor,
            prev_center_world: prev_head.world_position,
            prev_orientation_rotor: prev_head.world_motor.rotor,
            albedo_linear: [
                (base_albedo[0] * 1.15).min(0.95),
                (base_albedo[1] * 1.05).min(0.95),
                (base_albedo[2] * 0.95).min(0.95),
            ],
            asset_id,
            material_id,
            pose_class_mask: pose.pose_class_mask,
            is_protected_natural_person: pose.sanctuary_tainted_local_only,
        });
    }
    out
}

/// Build a multi-frame `guide_pose_skl2.json` document (`FR-PRV-04`) for a `ShotListEntry`.
pub fn build_skl2_guide_pose_document(
    shot: &ShotListEntry,
    width: u32,
    height: u32,
    fps: u32,
    frame_count: usize,
    archetypes: &[Skl2Archetype],
    sanctuary_tainted: bool,
) -> Result<GuidePoseSkl2Document, String> {
    shot.camera_rig.validate()?;
    let safe_fps = fps.clamp(12, 120);
    let n_frames = frame_count.max(1);
    let step_flicks = FLICKS_PER_SECOND / u64::from(safe_fps);

    let (a_pos, b_pos, a_id, b_id) = match &shot.stage_axis {
        Some(ax) => (
            ax.actor_a_pos,
            ax.actor_b_pos,
            ax.actor_a_id.as_str(),
            ax.actor_b_id.as_str(),
        ),
        None => ([-0.9, 0.0, 0.2], [0.9, 0.0, 0.4], "actor_a", "actor_b"),
    };
    let yaw_a = (b_pos[0] - a_pos[0]).atan2(b_pos[2] - a_pos[2]);
    let yaw_b = (a_pos[0] - b_pos[0]).atan2(a_pos[2] - b_pos[2]);
    let arch_a = archetypes.first().copied().unwrap_or(Skl2Archetype::Humanoid);
    let arch_b = archetypes.get(1).copied().unwrap_or(Skl2Archetype::Humanoid);

    let mut frames = Vec::with_capacity(n_frames);
    for f in 0..n_frames {
        let t_sec = (f as f32) / (safe_fps as f32);
        let ts_flicks = shot.start_flicks.saturating_add((f as u64) * step_flicks);
        let mask_a = if sanctuary_tainted {
            SANCTUARY_POSE_BIT31 | 10
        } else {
            10
        };
        let actor_a = evaluate_17joint_skl2_actor_pose(
            a_id,
            arch_a,
            a_pos,
            yaw_a,
            t_sec,
            &shot.camera_rig,
            width,
            height,
            sanctuary_tainted,
            mask_a,
        )?;
        let actor_b = evaluate_17joint_skl2_actor_pose(
            b_id,
            arch_b,
            b_pos,
            yaw_b,
            t_sec + 0.4,
            &shot.camera_rig,
            width,
            height,
            false,
            11,
        )?;
        frames.push(GuidePoseFrame {
            frame_index: f as u32,
            timestamp_flicks: ts_flicks,
            camera_position: shot.camera_rig.position,
            camera_look_at: shot.camera_rig.look_at,
            actors: vec![actor_a, actor_b],
        });
    }

    Ok(GuidePoseSkl2Document {
        schema: "synth.guide-pose-skl2/v1".to_string(),
        shot_id: shot.shot_id.clone(),
        scene_id: shot.scene_id.clone(),
        width,
        height,
        fps: safe_fps,
        flick_rate_per_second: FLICKS_PER_SECOND,
        joint_count_per_actor: SKL2_GUIDE_JOINT_COUNT,
        frames,
    })
}

/// Write `guide_pose_skl2.json` to disk with parent directory creation.
pub fn write_guide_pose_skl2_json(doc: &GuidePoseSkl2Document, out_path: &Path) -> Result<(), String> {
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create parent dir failed: {e}"))?;
    }
    let bytes = serde_json::to_vec_pretty(doc).map_err(|e| e.to_string())?;
    fs::write(out_path, &bytes).map_err(|e| format!("write `{}` failed: {e}", out_path.display()))
}
