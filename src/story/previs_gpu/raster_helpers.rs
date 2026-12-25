// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::spatial_math::camera::{look_at_rh, mat4_mul_col, perspective_rh_zo};
use etalon_render::studio_story::studio_previs::PrevisPixelGuide64;

use crate::story::breakdown_cube::CameraRigSpec;

use super::math::{add3, cross3, dot3, lerp3, lerp4, normalize3, sub3};
use super::types::PrevisRenderConfig;

pub(super) struct RasterTarget<'a> {
    pub(super) w: usize,
    pub(super) h: usize,
    pub(super) w_f: f32,
    pub(super) h_f: f32,
    pub(super) cam: &'a CameraBasis,
    pub(super) prev_cam: &'a CameraBasis,
    pub(super) frustum_planes: &'a [[f32; 4]; 6],
    pub(super) config: &'a PrevisRenderConfig,
    pub(super) depth_buf: &'a mut [f32],
    pub(super) pixels: &'a mut [PrevisPixelGuide64],
    pub(super) pixels_covered: &'a mut usize,
}

#[derive(Clone, Copy)]
pub(super) struct CameraBasis {
    pub(super) eye: [f32; 3],
    pub(super) forward: [f32; 3],
    pub(super) right: [f32; 3],
    pub(super) up: [f32; 3],
    pub(super) tan_half_fov_x: f32,
    pub(super) tan_half_fov_y: f32,
    pub(super) view_proj: [[f32; 4]; 4],
}

pub(super) fn build_camera_basis(
    rig: &CameraRigSpec,
    width: u32,
    height: u32,
    near_m: f32,
    far_m: f32,
) -> Result<CameraBasis, String> {
    rig.validate()?;
    let aspect = (width.max(1) as f32) / (height.max(1) as f32);
    let tan_half_fov_x = ((rig.sensor_width_mm * 0.5) / rig.focal_length_mm).max(1.0e-3);
    let tan_half_fov_y = (tan_half_fov_x / aspect).max(1.0e-3);

    let forward = normalize3(sub3(rig.look_at, rig.position));
    let world_up = if dot3(forward, [0.0, 1.0, 0.0]).abs() > 0.998 {
        [0.0, 0.0, 1.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let right = normalize3(cross3(forward, world_up));
    let up = normalize3(cross3(right, forward));

    let view = look_at_rh(rig.position, rig.look_at, world_up);
    let proj = perspective_rh_zo(tan_half_fov_y, aspect, near_m, far_m);
    let view_proj = mat4_mul_col(proj, view);

    Ok(CameraBasis {
        eye: rig.position,
        forward,
        right,
        up,
        tan_half_fov_x,
        tan_half_fov_y,
        view_proj,
    })
}

#[derive(Clone, Copy)]
pub(super) struct ClipVertex {
    pub(super) clip: [f32; 4],
    pub(super) prev_clip: [f32; 4],
    pub(super) world_pos: [f32; 3],
    pub(super) world_normal: [f32; 3],
    pub(super) albedo: [f32; 3],
}

impl ClipVertex {
    #[inline]
    fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            clip: lerp4(self.clip, other.clip, t),
            prev_clip: lerp4(self.prev_clip, other.prev_clip, t),
            world_pos: lerp3(self.world_pos, other.world_pos, t),
            world_normal: lerp3(self.world_normal, other.world_normal, t),
            albedo: lerp3(self.albedo, other.albedo, t),
        }
    }
}

#[inline]
fn clip_plane_distance(v: &ClipVertex, plane_idx: usize) -> f32 {
    let [x, y, z, w] = v.clip;
    match plane_idx {
        0 => z,     // Near: z >= 0 (guarantees w >= near > 0 first)
        1 => w - z, // Far: z <= w
        2 => w + x, // Left: x >= -w
        3 => w - x, // Right: x <= w
        4 => w + y, // Bottom: y >= -w
        _ => w - y, // Top: y <= w
    }
}

pub(super) fn clip_polygon_against_frustum(tri: [ClipVertex; 3]) -> Vec<ClipVertex> {
    let mut poly = Vec::with_capacity(9);
    poly.extend_from_slice(&tri);
    let mut next = Vec::with_capacity(9);

    for plane_idx in 0..6 {
        if poly.is_empty() {
            break;
        }
        next.clear();
        let len = poly.len();
        for i in 0..len {
            let a = poly[i];
            let b = poly[(i + 1) % len];
            let da = clip_plane_distance(&a, plane_idx);
            let db = clip_plane_distance(&b, plane_idx);
            let a_in = da >= -1.0e-5;
            let b_in = db >= -1.0e-5;

            if a_in && b_in {
                next.push(b);
            } else if a_in && !b_in {
                let denom = da - db;
                let t = if denom.abs() > 1.0e-7 {
                    (da / denom).clamp(0.0, 1.0)
                } else {
                    0.5
                };
                next.push(a.lerp(b, t));
            } else if !a_in && b_in {
                let denom = da - db;
                let t = if denom.abs() > 1.0e-7 {
                    (da / denom).clamp(0.0, 1.0)
                } else {
                    0.5
                };
                next.push(a.lerp(b, t));
                next.push(b);
            }
        }
        core::mem::swap(&mut poly, &mut next);
    }

    poly
}

#[inline]
pub(super) fn edge_2d(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

#[inline]
pub(super) fn shade_linear_surface(
    world_pos: [f32; 3],
    world_normal: [f32; 3],
    albedo_linear: [f32; 3],
    depth_m: f32,
    cam: &CameraBasis,
    config: &PrevisRenderConfig,
) -> [f32; 4] {
    let n = normalize3(world_normal);
    let l = normalize3(config.sun_dir);
    let v = normalize3(sub3(cam.eye, world_pos));
    let h = normalize3(add3(l, v));

    let ndotl = dot3(n, l).max(0.0);
    let wrap_diffuse = ((dot3(n, l) + 0.35) / 1.35).clamp(0.0, 1.0);
    let ndoth = dot3(n, h).max(0.0);
    let spec = ndoth.powf(28.0) * 0.16;

    let hemi = (0.5 + 0.5 * n[1]).clamp(0.0, 1.0);
    let ground_bounce = [0.06f32, 0.055, 0.05];
    let ambient = lerp3(ground_bounce, config.sky_zenith_linear, hemi);

    let sun_irradiance = [1.45f32, 1.38, 1.25];
    let direct = [
        albedo_linear[0] * (sun_irradiance[0] * (0.75 * ndotl + 0.25 * wrap_diffuse) + ambient[0])
            + spec * sun_irradiance[0],
        albedo_linear[1] * (sun_irradiance[1] * (0.75 * ndotl + 0.25 * wrap_diffuse) + ambient[1])
            + spec * sun_irradiance[1],
        albedo_linear[2] * (sun_irradiance[2] * (0.75 * ndotl + 0.25 * wrap_diffuse) + ambient[2])
            + spec * sun_irradiance[2],
    ];

    let haze = (1.0 - (-depth_m * 0.0035).exp()).clamp(0.0, 0.45);
    let shaded = lerp3(direct, config.sky_horizon_linear, haze);
    [
        shaded[0].max(0.0),
        shaded[1].max(0.0),
        shaded[2].max(0.0),
        1.0,
    ]
}

#[inline]
pub(super) fn shade_sky_background(ray_dir: [f32; 3], config: &PrevisRenderConfig) -> [f32; 4] {
    let t = ray_dir[1].clamp(0.0, 1.0).powf(0.65);
    let mut rgb = lerp3(config.sky_horizon_linear, config.sky_zenith_linear, t);
    let sun_align = dot3(ray_dir, normalize3(config.sun_dir)).max(0.0);
    let sun_glow = sun_align.powf(32.0) * 0.35;
    rgb[0] += sun_glow * 1.1;
    rgb[1] += sun_glow * 1.0;
    rgb[2] += sun_glow * 0.85;
    [rgb[0].max(0.0), rgb[1].max(0.0), rgb[2].max(0.0), 1.0]
}

pub(super) fn compute_motion_uv(curr_uv: [f32; 2], prev_clip: [f32; 4]) -> [f32; 2] {
    if prev_clip[3] <= 1.0e-5 || !prev_clip[3].is_finite() {
        return [0.0, 0.0];
    }
    let p_ndc_x = prev_clip[0] / prev_clip[3];
    let p_ndc_y = prev_clip[1] / prev_clip[3];
    let prev_u = 0.5 + 0.5 * p_ndc_x;
    let prev_v = 0.5 - 0.5 * p_ndc_y;
    let du = curr_uv[0] - prev_u;
    let dv = curr_uv[1] - prev_v;
    if du.is_finite() && dv.is_finite() {
        [du.clamp(-1.0, 1.0), dv.clamp(-1.0, 1.0)]
    } else {
        [0.0, 0.0]
    }
}
