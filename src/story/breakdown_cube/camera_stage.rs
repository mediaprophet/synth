// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::story_bible::FLICKS_PER_SECOND;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::overlay_and_fork::{CalloutOverlaySpec, InteractiveForkPoint};
use super::types::MIN_SHOT_DURATION_FLICKS;
use crate::story::project::frames_to_flicks;
use crate::story::script_sync::ParsedSceneAst;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum CameraRigType {
    Tripod,
    Dolly,
    Steadicam,
    Crane,
    Drone,
    Handheld,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ShotScale {
    ExtremeWide,
    WideEstablishing,
    MediumTwoShot,
    OverTheShoulder,
    CloseUp,
    ExtremeCloseUpInsert,
    IsometricCutaway,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CameraRigSpec {
    pub focal_length_mm: f32,
    pub sensor_width_mm: f32,
    pub f_stop: f32,
    pub position: [f32; 3],
    pub look_at: [f32; 3],
    pub rig_type: CameraRigType,
}

impl CameraRigSpec {
    /// Horizontal field of view in degrees from sensor width and focal length.
    pub fn horizontal_fov_deg(&self) -> f32 {
        if self.focal_length_mm <= 0.0 || self.sensor_width_mm <= 0.0 {
            return 0.0;
        }
        2.0 * (self.sensor_width_mm / (2.0 * self.focal_length_mm))
            .atan()
            .to_degrees()
    }

    /// Hyperfocal distance in meters for a given circle-of-confusion diameter in mm
    /// (typically `0.030` mm for 36mm full-frame sensors).
    pub fn hyperfocal_distance_m(&self, coc_mm: f32) -> f32 {
        if self.focal_length_mm <= 0.0 || self.f_stop <= 0.0 || coc_mm <= 0.0 {
            return 0.0;
        }
        let h_mm = (self.focal_length_mm * self.focal_length_mm) / (self.f_stop * coc_mm)
            + self.focal_length_mm;
        h_mm * 0.001
    }

    /// Planar XZ stage coordinates of the camera in `.10d` world space.
    pub fn position_xz(&self) -> [f64; 2] {
        [f64::from(self.position[0]), f64::from(self.position[2])]
    }

    /// Fail-closed optical and geometric validation of the virtual camera rig.
    pub fn validate(&self) -> Result<(), String> {
        if !self.focal_length_mm.is_finite() || self.focal_length_mm <= 0.0 {
            return Err("CameraRigSpec.focal_length_mm must be finite and > 0".to_string());
        }
        if !self.sensor_width_mm.is_finite() || self.sensor_width_mm <= 0.0 {
            return Err("CameraRigSpec.sensor_width_mm must be finite and > 0".to_string());
        }
        if !self.f_stop.is_finite() || self.f_stop <= 0.0 {
            return Err("CameraRigSpec.f_stop must be finite and > 0".to_string());
        }
        if !self.position.iter().all(|v| v.is_finite())
            || !self.look_at.iter().all(|v| v.is_finite())
        {
            return Err("CameraRigSpec position/look_at must be finite 3D coordinates".to_string());
        }
        let dx = self.look_at[0] - self.position[0];
        let dy = self.look_at[1] - self.position[1];
        let dz = self.look_at[2] - self.position[2];
        if (dx * dx + dy * dy + dz * dz) < 1e-8 {
            return Err("CameraRigSpec position and look_at cannot be coincident".to_string());
        }
        Ok(())
    }
}

/// Real 3D `.10d` conversational or action line-of-action between two stage actors.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StageAxis10d {
    pub actor_a_id: String,
    pub actor_a_pos: [f32; 3],
    pub actor_b_id: String,
    pub actor_b_pos: [f32; 3],
}

impl StageAxis10d {
    pub fn actor_a_xz(&self) -> [f64; 2] {
        [f64::from(self.actor_a_pos[0]), f64::from(self.actor_a_pos[2])]
    }

    pub fn actor_b_xz(&self) -> [f64; 2] {
        [f64::from(self.actor_b_pos[0]), f64::from(self.actor_b_pos[2])]
    }
}

/// Result of a real `.10d` stage-axis 180-degree line-of-action continuity check.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stage180CheckResult {
    pub passed: bool,
    pub degenerate_axis: bool,
    pub axis_length: f64,
    pub axis_angle_deg: f64,
    pub prev_signed_distance: f64,
    pub next_signed_distance: f64,
    pub mirrored_next_cam_xz: [f64; 2],
    pub diagnostic: String,
}

/// Real 3D `.10d` stage-axis 180-degree line-of-action continuity check (`FR-SCR-03`).
///
/// Computes the signed perpendicular distance of `prev_cam_xz` and `next_cam_xz` relative to
/// the actual rotated actor axis `actor_a_xz -> actor_b_xz` in `.10d` XZ stage coordinates.
/// Also computes `mirrored_next_cam_xz` by reflecting `next_cam_xz` across the exact rotated
/// axis so callers can auto-correct accidental axis crossings.
pub fn check_stage_180_rule(
    actor_a_xz: [f64; 2],
    actor_b_xz: [f64; 2],
    prev_cam_xz: [f64; 2],
    next_cam_xz: [f64; 2],
) -> Stage180CheckResult {
    let ax = actor_b_xz[0] - actor_a_xz[0];
    let az = actor_b_xz[1] - actor_a_xz[1];
    let axis_len = ax.hypot(az);

    if !axis_len.is_finite() || axis_len < 1e-6 {
        return Stage180CheckResult {
            passed: true,
            degenerate_axis: true,
            axis_length: axis_len,
            axis_angle_deg: 0.0,
            prev_signed_distance: 0.0,
            next_signed_distance: 0.0,
            mirrored_next_cam_xz: next_cam_xz,
            diagnostic: "Degenerate actor axis (< 1e-6 m): no defined 180-degree line of action"
                .to_string(),
        };
    }

    let ux = ax / axis_len;
    let uz = az / axis_len;
    // Left-hand unit normal in XZ plane: n = (-uz, ux)
    let nx = -uz;
    let nz = ux;

    let prev_signed = (prev_cam_xz[0] - actor_a_xz[0]) * nx + (prev_cam_xz[1] - actor_a_xz[1]) * nz;
    let next_signed = (next_cam_xz[0] - actor_a_xz[0]) * nx + (next_cam_xz[1] - actor_a_xz[1]) * nz;
    let axis_angle_deg = uz.atan2(ux).to_degrees();

    // Reflection of next_cam across the actor_a -> actor_b line
    let mirrored_next_cam_xz = [
        next_cam_xz[0] - 2.0 * next_signed * nx,
        next_cam_xz[1] - 2.0 * next_signed * nz,
    ];

    // Cameras sitting directly on the axis (within 1e-6 m) are neutral on-axis shots.
    let eps = 1e-6;
    let passed = prev_signed.abs() <= eps
        || next_signed.abs() <= eps
        || (prev_signed * next_signed) >= 0.0;

    let diagnostic = if passed {
        format!(
            "180-degree continuity OK along {:.2}-deg .10d axis (d_prev={:.3}m, d_next={:.3}m)",
            axis_angle_deg, prev_signed, next_signed
        )
    } else {
        format!(
            "STU-09 180-degree violation along {:.2}-deg .10d axis: camera crossed line of action (d_prev={:.3}m -> d_next={:.3}m); suggested mirrored XZ = [{:.3}, {:.3}]",
            axis_angle_deg, prev_signed, next_signed, mirrored_next_cam_xz[0], mirrored_next_cam_xz[1]
        )
    };

    Stage180CheckResult {
        passed,
        degenerate_axis: false,
        axis_length: axis_len,
        axis_angle_deg,
        prev_signed_distance: prev_signed,
        next_signed_distance: next_signed,
        mirrored_next_cam_xz,
        diagnostic,
    }
}

/// Reflect a camera XZ position across an arbitrary `.10d` actor line-of-action.
pub fn mirror_camera_across_stage_axis(
    actor_a_xz: [f64; 2],
    actor_b_xz: [f64; 2],
    cam_xz: [f64; 2],
) -> [f64; 2] {
    check_stage_180_rule(actor_a_xz, actor_b_xz, cam_xz, cam_xz).mirrored_next_cam_xz
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stage180Violation {
    pub scene_id: String,
    pub prev_shot_id: String,
    pub next_shot_id: String,
    pub check: Stage180CheckResult,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ShotListEntry {
    pub shot_id: String,
    pub scene_id: String,
    pub beat_id: String,
    pub scale: ShotScale,
    pub camera_rig: CameraRigSpec,
    pub stage_axis: Option<StageAxis10d>,
    pub is_neutral_bridge_shot: bool,
    pub start_flicks: u64,
    pub duration_flicks: u64,
    pub callouts: Vec<CalloutOverlaySpec>,
    pub fork_point: Option<InteractiveForkPoint>,
    pub recipe_digest_blake3: String,
}

impl ShotListEntry {
    pub fn end_flicks(&self) -> u64 {
        self.start_flicks.saturating_add(self.duration_flicks)
    }

    pub fn duration_seconds(&self) -> f64 {
        (self.duration_flicks as f64) / (FLICKS_PER_SECOND as f64)
    }

    /// Validate integer flick timing against Volume I §6.1 `story:ShotSpecShape`.
    pub fn validate_flick_timing(&self) -> Result<(), String> {
        if self.duration_flicks < MIN_SHOT_DURATION_FLICKS {
            return Err(format!(
                "Shot `{}` duration {} flicks is below minimum {} flicks (1 frame @ 30fps)",
                self.shot_id, self.duration_flicks, MIN_SHOT_DURATION_FLICKS
            ));
        }
        if self.start_flicks.checked_add(self.duration_flicks).is_none() {
            return Err(format!("Shot `{}` flick range overflows u64", self.shot_id));
        }
        Ok(())
    }

    /// Compute deterministic BLAKE3 dirty-shot recipe digest (`FR-PRV-05`).
    pub fn compute_recipe_digest(&self) -> String {
        let mut h = blake3::Hasher::new();
        h.update(self.shot_id.as_bytes());
        h.update(b"|");
        h.update(self.scene_id.as_bytes());
        h.update(b"|");
        h.update(self.beat_id.as_bytes());
        h.update(&self.start_flicks.to_le_bytes());
        h.update(&self.duration_flicks.to_le_bytes());
        h.update(&self.camera_rig.focal_length_mm.to_le_bytes());
        h.update(&self.camera_rig.sensor_width_mm.to_le_bytes());
        h.update(&self.camera_rig.f_stop.to_le_bytes());
        for c in self.camera_rig.position {
            h.update(&c.to_le_bytes());
        }
        for c in self.camera_rig.look_at {
            h.update(&c.to_le_bytes());
        }
        for co in &self.callouts {
            h.update(co.callout_id.as_bytes());
            h.update(&co.start_flicks.to_le_bytes());
            h.update(&co.duration_flicks.to_le_bytes());
        }
        if let Some(fp) = &self.fork_point {
            h.update(fp.deterministic_digest_blake3().as_bytes());
        }
        h.finalize().to_hex().to_string()
    }
}

/// Validate 180-degree line-of-action continuity across consecutive shots in the same scene
/// using each shot's real `.10d` `StageAxis10d`.
pub fn validate_shot_list_180_continuity(shots: &[ShotListEntry]) -> Vec<Stage180Violation> {
    let mut violations = Vec::new();
    let mut prev_by_scene: BTreeMap<&str, &ShotListEntry> = BTreeMap::new();

    for shot in shots {
        if shot.is_neutral_bridge_shot {
            // A neutral bridge shot intentionally resets the conversational axis.
            prev_by_scene.remove(shot.scene_id.as_str());
            continue;
        }
        if let Some(prev) = prev_by_scene.get(shot.scene_id.as_str()).copied() {
            if let Some(axis) = shot.stage_axis.as_ref().or(prev.stage_axis.as_ref()) {
                let res = check_stage_180_rule(
                    axis.actor_a_xz(),
                    axis.actor_b_xz(),
                    prev.camera_rig.position_xz(),
                    shot.camera_rig.position_xz(),
                );
                if !res.passed {
                    violations.push(Stage180Violation {
                        scene_id: shot.scene_id.clone(),
                        prev_shot_id: prev.shot_id.clone(),
                        next_shot_id: shot.shot_id.clone(),
                        check: res,
                    });
                }
            }
        }
        prev_by_scene.insert(shot.scene_id.as_str(), shot);
    }
    violations
}

/// Compile a flick-exact `Vec<ShotListEntry>` from parsed scenes and optional `.10d` stage axes.
pub fn compile_shot_list_from_scenes(
    scenes: &[ParsedSceneAst],
    stage_axes: &BTreeMap<String, StageAxis10d>,
    default_fps: u32,
) -> Vec<ShotListEntry> {
    let fps = default_fps.clamp(12, 120);
    let mut cursor_flicks = 0u64;
    let mut shots = Vec::with_capacity(scenes.len());

    for (idx, sc) in scenes.iter().enumerate() {
        let frames = ((sc.duration_seconds * f64::from(fps)).round() as u64).max(1);
        let duration_flicks = frames_to_flicks(frames, fps).max(MIN_SHOT_DURATION_FLICKS);
        let axis = stage_axes.get(&sc.scene_id).cloned();
        let look_at = if let Some(ref ax) = axis {
            [
                0.5 * (ax.actor_a_pos[0] + ax.actor_b_pos[0]),
                0.5 * (ax.actor_a_pos[1] + ax.actor_b_pos[1]) + 1.5,
                0.5 * (ax.actor_a_pos[2] + ax.actor_b_pos[2]),
            ]
        } else {
            [0.0, 1.5, 0.0]
        };

        let camera_rig = CameraRigSpec {
            focal_length_mm: 35.0,
            sensor_width_mm: 36.0,
            f_stop: 2.8,
            position: [sc.camera_xz[0] as f32, 1.6, sc.camera_xz[1] as f32],
            look_at,
            rig_type: CameraRigType::Dolly,
        };

        let mut entry = ShotListEntry {
            shot_id: format!("shot_{:03}_A", idx + 1),
            scene_id: sc.scene_id.clone(),
            beat_id: format!("beat_{:03}", idx + 1),
            scale: if idx == 0 {
                ShotScale::WideEstablishing
            } else {
                ShotScale::MediumTwoShot
            },
            camera_rig,
            stage_axis: axis,
            is_neutral_bridge_shot: false,
            start_flicks: cursor_flicks,
            duration_flicks,
            callouts: Vec::new(),
            fork_point: None,
            recipe_digest_blake3: String::new(),
        };
        entry.recipe_digest_blake3 = entry.compute_recipe_digest();
        cursor_flicks = cursor_flicks.saturating_add(duration_flicks);
        shots.push(entry);
    }

    shots
}
