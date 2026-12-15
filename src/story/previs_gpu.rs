//! Real Etalon 3D `.10d` Stage Previs Rasterizer, 17-Joint `SKL2` Pose Guide Emitter,
//! 2D Storyboard PNG Contact Sheet Compositor & Missing-Asset `.10d` v2 Bootstrap (`FR-PRV-01..05`).
//!
//! `render_10d_stage_previs_aov6` is a deterministic CPU reference perspective Z-buffer
//! rasterizer over `etalon_render::spatial_math` (`camera`, `pga`) for headless portability,
//! distinct from Etalon WGSL GPU compute/render passes.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::spatial_math::camera::{
    extract_frustum_planes, look_at_rh, mat4_mul_col, perspective_rh_zo, sphere_in_frustum,
};
use etalon_render::spatial_math::pga::{
    motor_mul, motor_translate, rotor_from_axis_angle, sandwich_point, Motor as EtalonPgaMotor,
};
use etalon_render::studio_story::studio_previs::{
    encode_openexr2_aov6_guides, octa_decode_unit_normal, PrevisPixelGuide64, SANCTUARY_POSE_BIT31,
};
use qualia_core_db::container_10d::integrity::check_whole_file_crc32c;
use qualia_core_db::container_10d::skeletal_container::{attach_skl2_section_into, read_skl2_section};
use qualia_core_db::container_10d::skeletal_section::{
    KinematicSolverRegime, SkeletalSectionPayload, Skl2JointDescriptorV2, SwingTwistConeLimits,
    SKL2_NONE_INDEX,
};
use qualia_core_db::container_10d::{
    decode_manifold_identity_v2, parse_section_table, Container10dHeader, ProvenanceSidecar,
    SectionType, TypedFieldRecord, FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE,
    HOLOGRAPHIC_PHASE_HEADER_SIZE, HOLOGRAPHIC_PHASE_TAG, MANIFOLD_IDENTITY_V2_MAX_FIELDS,
};
use qualia_core_db::q_hash;
use qualia_core_db::render::assets::Mesh;
use qualia_core_db::render::compile_10d::{
    compile_mesh_to_10d_with_surface_reading, upgrade_legacy_10d_to_holographic_v2,
};
use qualia_core_db::render::portal_load_10d::decode_load_10d_with_emf;
use qualia_core_db::story_bible::FLICKS_PER_SECOND;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::breakdown_cube::{
    AssetCategory, AssetExtension, BreakdownScheduleCube, CameraRigSpec, MissingAssetGapReport,
    ShotListEntry,
};

pub const SKL2_GUIDE_JOINT_COUNT: usize = 17;
pub const STORYBOARD_CONTACT_SHEET_FILENAME: &str = "storyboard_contact_sheet.png";
pub const GUIDE_POSE_SKL2_FILENAME: &str = "guide_pose_skl2.json";

// ============================================================================
// Vector / Matrix / IEEE-754 Half-Precision Utilities
// ============================================================================

#[inline]
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn scale3(v: [f32; 3], s: f32) -> [f32; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len_sq = dot3(v, v);
    if !len_sq.is_finite() || len_sq < 1.0e-12 {
        return [0.0, 1.0, 0.0];
    }
    scale3(v, len_sq.sqrt().recip())
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline]
fn lerp4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

#[inline]
fn mul_mat4_vec4(m: [[f32; 4]; 4], v: [f32; 4]) -> [f32; 4] {
    let mut out = [0.0f32; 4];
    for r in 0..4 {
        out[r] = m[0][r] * v[0] + m[1][r] * v[1] + m[2][r] * v[2] + m[3][r] * v[3];
    }
    out
}

#[inline]
fn read_f32_le(bytes: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

#[inline]
fn read_u16_le(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn rotate_vector_by_rotor(rotor: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    EtalonPgaMotor::from_rotor(rotor).transform_vector(v)
}

fn conjugate_rotor(rotor: [f32; 4]) -> [f32; 4] {
    [rotor[0], -rotor[1], -rotor[2], -rotor[3]]
}

fn shortest_arc_rotor(from: [f32; 3], to: [f32; 3]) -> [f32; 4] {
    let a = normalize3(from);
    let b = normalize3(to);
    let d = dot3(a, b);
    if d > 0.9999 {
        return [1.0, 0.0, 0.0, 0.0];
    }
    if d < -0.9999 {
        let orth = if a[0].abs() < 0.8 {
            cross3(a, [1.0, 0.0, 0.0])
        } else {
            cross3(a, [0.0, 1.0, 0.0])
        };
        return rotor_from_axis_angle(normalize3(orth), std::f32::consts::PI);
    }
    let axis = normalize3(cross3(a, b));
    let angle = d.clamp(-1.0, 1.0).acos();
    rotor_from_axis_angle(axis, angle)
}

// ============================================================================
// FR-PRV-05 / Previs Renderer: Real `.10d` Stage Geometry & 3D Rasterizer
// ============================================================================

#[derive(Clone, Debug, PartialEq)]
pub struct PrevisRenderConfig {
    pub width: u32,
    pub height: u32,
    pub near_m: f32,
    pub far_m: f32,
    pub sun_dir: [f32; 3],
    pub sky_zenith_linear: [f32; 3],
    pub sky_horizon_linear: [f32; 3],
}

impl Default for PrevisRenderConfig {
    fn default() -> Self {
        Self {
            width: 320,
            height: 180,
            near_m: 0.15,
            far_m: 250.0,
            sun_dir: normalize3([0.48, 0.78, 0.40]),
            sky_zenith_linear: [0.06, 0.14, 0.34],
            sky_horizon_linear: [0.36, 0.42, 0.50],
        }
    }
}

#[derive(Clone, Debug)]
pub struct StageAssetInstance<'a> {
    pub asset_id: u32,
    pub material_id: u32,
    pub pose_class_mask: u32,
    pub is_protected_natural_person: bool,
    pub double_sided: bool,
    pub container_10d_bytes: &'a [u8],
    pub model_motor: EtalonPgaMotor,
    pub prev_model_motor: Option<EtalonPgaMotor>,
    pub fallback_albedo: [f32; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct StageEllipsoidPrimitive {
    pub center_world: [f32; 3],
    pub half_extents: [f32; 3],
    pub orientation_rotor: [f32; 4],
    pub prev_center_world: [f32; 3],
    pub prev_orientation_rotor: [f32; 4],
    pub albedo_linear: [f32; 3],
    pub asset_id: u32,
    pub material_id: u32,
    pub pose_class_mask: u32,
    pub is_protected_natural_person: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DecodedHoloMetadata {
    pub proxy_aabb_min: [f32; 3],
    pub proxy_aabb_max: [f32; 3],
    pub proxy_lens_kind: u8,
    pub holo_segment_count: u16,
    pub max_harmonic_order: u8,
    pub max_raymarch_steps: u8,
    pub spectral_albedo_linear: [f32; 3],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aov6HistogramSummary {
    pub total_pixels: usize,
    pub foreground_pixels: usize,
    pub sanctuary_scrubbed_pixels: usize,
    pub distinct_depth_bins: usize,
    pub distinct_normal_octants: usize,
    pub distinct_normal_bins: usize,
    pub moving_pixels: usize,
}

#[derive(Clone, Debug)]
pub struct StagePrevisRenderOutput {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<PrevisPixelGuide64>,
    pub openexr_bytes: Vec<u8>,
    pub triangles_submitted: usize,
    pub triangles_clipped_and_drawn: usize,
    pub ellipsoids_drawn: usize,
    pub pixels_covered: usize,
    pub distinct_depth_bins: usize,
    pub distinct_normal_octants: usize,
}

/// Inspect `HOLO` (`0x0306`) phase-space header and `M64HoloRecord` spectral metadata inside a `.10d` file.
pub fn inspect_10d_holo_metadata(
    container_10d_bytes: &[u8],
) -> Result<Option<DecodedHoloMetadata>, String> {
    check_whole_file_crc32c(container_10d_bytes).map_err(|e| format!("10d CRC failed: {e}"))?;
    let header =
        Container10dHeader::parse(container_10d_bytes).map_err(|e| format!("10d header: {e}"))?;
    let descs = parse_section_table(container_10d_bytes, &header)
        .map_err(|e| format!("10d section table: {e}"))?;

    let mut mid2_slice: Option<&[u8]> = None;
    let mut sidecar_slice: Option<&[u8]> = None;
    for d in descs {
        let start = d.byte_offset as usize;
        let end = start
            .checked_add(d.byte_length as usize)
            .ok_or_else(|| "10d section offset overflow".to_string())?;
        let slice = container_10d_bytes
            .get(start..end)
            .ok_or_else(|| "10d section out of bounds".to_string())?;
        match d.typ() {
            Some(SectionType::ManifoldIdentityV2) => mid2_slice = Some(slice),
            Some(SectionType::FieldSidecar) => sidecar_slice = Some(slice),
            _ => {}
        }
    }

    let (Some(mid2), Some(sidecar)) = (mid2_slice, sidecar_slice) else {
        return Ok(None);
    };

    let mut fields = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
    let (_, count) = decode_manifold_identity_v2(mid2, &[], &mut fields)
        .map_err(|e| format!("MID2 decode failed: {e}"))?;

    for f in &fields[..count] {
        if f.kind == FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE
            && f.payload_section_id == SectionType::FieldSidecar as u32
        {
            let off = f.payload_offset as usize;
            let len = f.payload_length as usize;
            if off.saturating_add(len) > sidecar.len() || len < HOLOGRAPHIC_PHASE_HEADER_SIZE {
                return Err("HOLO slice out of FieldSidecar bounds".to_string());
            }
            let holo = &sidecar[off..off + len];
            if holo[0..4] != HOLOGRAPHIC_PHASE_TAG {
                return Err("HOLO payload missing magic tag".to_string());
            }
            let holo_segment_count = read_u16_le(holo, 8);
            let max_harmonic_order = holo[12];
            let max_raymarch_steps = holo[13];
            let proxy_lens_kind = holo[15];
            let proxy_aabb_min = [
                read_f32_le(holo, 16),
                read_f32_le(holo, 20),
                read_f32_le(holo, 24),
            ];
            let proxy_aabb_max = [
                read_f32_le(holo, 28),
                read_f32_le(holo, 32),
                read_f32_le(holo, 36),
            ];

            let mut spectral_albedo_linear = [0.45f32, 0.48, 0.50];
            if holo_segment_count > 0 && holo.len() >= HOLOGRAPHIC_PHASE_HEADER_SIZE + 64 {
                let seg = &holo[HOLOGRAPHIC_PHASE_HEADER_SIZE..HOLOGRAPHIC_PHASE_HEADER_SIZE + 64];
                // M64HoloRecord::spectral_spd_base occupies bytes 48..54 ([b, bg, g, gr, r, nir])
                let b_srgb = f32::from(seg[48]) / 255.0;
                let g_srgb = f32::from(seg[50]) / 255.0;
                let r_srgb = f32::from(seg[52]) / 255.0;
                spectral_albedo_linear = [
                    r_srgb.powf(2.2).max(0.02),
                    g_srgb.powf(2.2).max(0.02),
                    b_srgb.powf(2.2).max(0.02),
                ];
            }

            return Ok(Some(DecodedHoloMetadata {
                proxy_aabb_min,
                proxy_aabb_max,
                proxy_lens_kind,
                holo_segment_count,
                max_harmonic_order,
                max_raymarch_steps,
                spectral_albedo_linear,
            }));
        }
    }

    Ok(None)
}

#[derive(Clone, Copy)]
struct CameraBasis {
    eye: [f32; 3],
    forward: [f32; 3],
    right: [f32; 3],
    up: [f32; 3],
    tan_half_fov_x: f32,
    tan_half_fov_y: f32,
    view_proj: [[f32; 4]; 4],
}

fn build_camera_basis(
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
struct ClipVertex {
    clip: [f32; 4],
    prev_clip: [f32; 4],
    world_pos: [f32; 3],
    world_normal: [f32; 3],
    albedo: [f32; 3],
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

fn clip_polygon_against_frustum(tri: [ClipVertex; 3]) -> Vec<ClipVertex> {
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
fn edge_2d(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

#[inline]
fn shade_linear_surface(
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
fn shade_sky_background(ray_dir: [f32; 3], config: &PrevisRenderConfig) -> [f32; 4] {
    let t = ray_dir[1].clamp(0.0, 1.0).powf(0.65);
    let mut rgb = lerp3(config.sky_horizon_linear, config.sky_zenith_linear, t);
    let sun_align = dot3(ray_dir, normalize3(config.sun_dir)).max(0.0);
    let sun_glow = sun_align.powf(32.0) * 0.35;
    rgb[0] += sun_glow * 1.1;
    rgb[1] += sun_glow * 1.0;
    rgb[2] += sun_glow * 0.85;
    [rgb[0].max(0.0), rgb[1].max(0.0), rgb[2].max(0.0), 1.0]
}

fn compute_motion_uv(
    curr_uv: [f32; 2],
    prev_clip: [f32; 4],
) -> [f32; 2] {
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

/// Render a multi-asset 3D `.10d` stage + articulated ellipsoid scene from `CameraRigSpec` into
/// binary OpenEXR 2.0 6-AOV conditioning guides (`DepthZ`, `NormalOctX/Y`, `MotionX/Y`, `PoseMask`,
/// `CryptoAsset`, `R/G/B` BeautyProxy) with Sanctuary Bit-31 scrubbing.
pub fn render_10d_stage_previs_aov6(
    camera_rig: &CameraRigSpec,
    prev_camera_rig: Option<&CameraRigSpec>,
    instances: &[StageAssetInstance<'_>],
    ellipsoids: &[StageEllipsoidPrimitive],
    config: &PrevisRenderConfig,
) -> Result<StagePrevisRenderOutput, String> {
    if config.width < 16 || config.height < 16 || config.width > 4096 || config.height > 4096 {
        return Err(format!(
            "PrevisRenderConfig dimensions {}x{} outside [16, 4096]",
            config.width, config.height
        ));
    }
    if !config.near_m.is_finite()
        || !config.far_m.is_finite()
        || config.near_m <= 0.0
        || config.far_m <= config.near_m
    {
        return Err("PrevisRenderConfig near/far planes invalid".to_string());
    }

    let cam = build_camera_basis(
        camera_rig,
        config.width,
        config.height,
        config.near_m,
        config.far_m,
    )?;
    let prev_cam = match prev_camera_rig {
        Some(prev) => build_camera_basis(
            prev,
            config.width,
            config.height,
            config.near_m,
            config.far_m,
        )?,
        None => cam,
    };
    let frustum_planes = extract_frustum_planes(cam.view_proj);

    let w = config.width as usize;
    let h = config.height as usize;
    let total_px = w * h;
    let w_f = config.width as f32;
    let h_f = config.height as f32;

    let mut depth_buf = vec![f32::INFINITY; total_px];
    let mut pixels = Vec::with_capacity(total_px);

    // Initialize sky dome background with camera-induced motion vectors
    for py in 0..h {
        let v_uv = ((py as f32) + 0.5) / h_f;
        let ndc_y = 1.0 - 2.0 * v_uv;
        for px in 0..w {
            let u_uv = ((px as f32) + 0.5) / w_f;
            let ndc_x = 2.0 * u_uv - 1.0;
            let ray_dir = normalize3(add3(
                cam.forward,
                add3(
                    scale3(cam.right, ndc_x * cam.tan_half_fov_x),
                    scale3(cam.up, ndc_y * cam.tan_half_fov_y),
                ),
            ));
            let far_world = add3(cam.eye, scale3(ray_dir, config.far_m * 0.98));
            let prev_clip = mul_mat4_vec4(
                prev_cam.view_proj,
                [far_world[0], far_world[1], far_world[2], 1.0],
            );
            let motion_uv = compute_motion_uv([u_uv, v_uv], prev_clip);
            let sky_rgba = shade_sky_background(ray_dir, config);
            let sky_normal = scale3(ray_dir, -1.0);
            pixels.push(PrevisPixelGuide64::from_raw_aov(
                sky_rgba,
                config.far_m,
                sky_normal,
                motion_uv,
                0,
                1.0,
                0,
                0,
                false,
            ));
        }
    }

    let mut triangles_submitted = 0usize;
    let mut triangles_clipped_and_drawn = 0usize;
    let mut pixels_covered = 0usize;

    // 1. Decode and Z-buffer rasterize every `.10d` Holographic v2 stage/prop/character mesh instance
    for inst in instances {
        let gpu_bufs = decode_load_10d_with_emf(inst.container_10d_bytes, false, None)
            .map_err(|e| format!("decode .10d asset {} failed: {e}", inst.asset_id))?;
        if gpu_bufs.governance_refused {
            return Err(format!(
                "10d asset {} failed fail-closed governance attestation check",
                inst.asset_id
            ));
        }
        if gpu_bufs.positions.is_empty() || gpu_bufs.indices.len() < 3 {
            continue;
        }

        let holo_meta = inspect_10d_holo_metadata(inst.container_10d_bytes)?;
        let default_albedo = holo_meta
            .as_ref()
            .map(|m| m.spectral_albedo_linear)
            .unwrap_or(inst.fallback_albedo);

        // Compute instance bounding sphere for frustum culling
        let mut bmin = [f32::INFINITY; 3];
        let mut bmax = [f32::NEG_INFINITY; 3];
        let mut world_positions = Vec::with_capacity(gpu_bufs.positions.len());
        let mut prev_world_positions = Vec::with_capacity(gpu_bufs.positions.len());
        let prev_motor = inst.prev_model_motor.unwrap_or(inst.model_motor);

        for &local_p in &gpu_bufs.positions {
            let wp = inst.model_motor.transform_point(local_p);
            let pwp = prev_motor.transform_point(local_p);
            for axis in 0..3 {
                bmin[axis] = bmin[axis].min(wp[axis]);
                bmax[axis] = bmax[axis].max(wp[axis]);
            }
            world_positions.push(wp);
            prev_world_positions.push(pwp);
        }
        let bcenter = scale3(add3(bmin, bmax), 0.5);
        let half_diag = scale3(sub3(bmax, bmin), 0.5);
        let radius = dot3(half_diag, half_diag).sqrt().max(0.05);
        if !sphere_in_frustum(&frustum_planes, bcenter, radius) {
            continue;
        }

        for tri in gpu_bufs.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            if i0 >= world_positions.len()
                || i1 >= world_positions.len()
                || i2 >= world_positions.len()
            {
                continue;
            }
            triangles_submitted += 1;

            let p0 = world_positions[i0];
            let p1 = world_positions[i1];
            let p2 = world_positions[i2];
            let face_n = normalize3(cross3(sub3(p1, p0), sub3(p2, p0)));

            let vert_normal = |idx: usize| -> [f32; 3] {
                if let Some(ref norms) = gpu_bufs.normals {
                    if let Some(&n) = norms.get(idx) {
                        return normalize3(inst.model_motor.transform_vector(n));
                    }
                }
                face_n
            };
            let vert_albedo = |idx: usize| -> [f32; 3] {
                if let Some(c) = gpu_bufs.colors.get(idx) {
                    return [c[0].max(0.0), c[1].max(0.0), c[2].max(0.0)];
                }
                if let Some(mat) = gpu_bufs.materials.first() {
                    return [
                        mat.base_color[0].max(0.0),
                        mat.base_color[1].max(0.0),
                        mat.base_color[2].max(0.0),
                    ];
                }
                default_albedo
            };

            let make_clip_v = |idx: usize| -> ClipVertex {
                let wp = world_positions[idx];
                let pwp = prev_world_positions[idx];
                ClipVertex {
                    clip: mul_mat4_vec4(cam.view_proj, [wp[0], wp[1], wp[2], 1.0]),
                    prev_clip: mul_mat4_vec4(prev_cam.view_proj, [pwp[0], pwp[1], pwp[2], 1.0]),
                    world_pos: wp,
                    world_normal: vert_normal(idx),
                    albedo: vert_albedo(idx),
                }
            };

            let clipped_poly =
                clip_polygon_against_frustum([make_clip_v(i0), make_clip_v(i1), make_clip_v(i2)]);
            if clipped_poly.len() < 3 {
                continue;
            }

            // Fan-triangulate clipped convex polygon
            for k in 1..(clipped_poly.len() - 1) {
                let v0 = clipped_poly[0];
                let mut v1 = clipped_poly[k];
                let mut v2 = clipped_poly[k + 1];

                if v0.clip[3] <= 1.0e-5 || v1.clip[3] <= 1.0e-5 || v2.clip[3] <= 1.0e-5 {
                    continue;
                }

                let to_screen = |v: &ClipVertex| -> [f32; 2] {
                    let nx = v.clip[0] / v.clip[3];
                    let ny = v.clip[1] / v.clip[3];
                    [(0.5 + 0.5 * nx) * w_f, (0.5 - 0.5 * ny) * h_f]
                };

                let s0 = to_screen(&v0);
                let mut s1 = to_screen(&v1);
                let mut s2 = to_screen(&v2);
                let mut area = edge_2d(s0, s1, s2);

                if area.abs() < 1.0e-4 {
                    continue;
                }
                // In Y-down screen coordinates, outward world-CCW front faces have negative signed area.
                if area > 0.0 && !inst.double_sided {
                    continue;
                }
                if area < 0.0 {
                    core::mem::swap(&mut v1, &mut v2);
                    core::mem::swap(&mut s1, &mut s2);
                    area = -area;
                }

                let inv_area = 1.0 / area;
                let min_x = (s0[0].min(s1[0]).min(s2[0]).floor() as i32).max(0) as usize;
                let max_x = (s0[0].max(s1[0]).max(s2[0]).ceil() as i32).min(w as i32 - 1) as usize;
                let min_y = (s0[1].min(s1[1]).min(s2[1]).floor() as i32).max(0) as usize;
                let max_y = (s0[1].max(s1[1]).max(s2[1]).ceil() as i32).min(h as i32 - 1) as usize;
                if min_x > max_x || min_y > max_y {
                    continue;
                }

                triangles_clipped_and_drawn += 1;
                let inv_w0 = 1.0 / v0.clip[3];
                let inv_w1 = 1.0 / v1.clip[3];
                let inv_w2 = 1.0 / v2.clip[3];

                for py in min_y..=max_y {
                    let sy = (py as f32) + 0.5;
                    let v_uv = sy / h_f;
                    for px in min_x..=max_x {
                        let sx = (px as f32) + 0.5;
                        let p = [sx, sy];
                        let w0 = edge_2d(s1, s2, p);
                        let w1 = edge_2d(s2, s0, p);
                        let w2 = edge_2d(s0, s1, p);
                        if w0 < -1.0e-4 || w1 < -1.0e-4 || w2 < -1.0e-4 {
                            continue;
                        }

                        let b0 = w0 * inv_area;
                        let b1 = w1 * inv_area;
                        let b2 = w2 * inv_area;
                        let inv_w = b0 * inv_w0 + b1 * inv_w1 + b2 * inv_w2;
                        if inv_w <= 1.0e-6 {
                            continue;
                        }
                        let depth_m = 1.0 / inv_w;
                        if depth_m < config.near_m || depth_m > config.far_m {
                            continue;
                        }

                        let px_idx = py * w + px;
                        if depth_m >= depth_buf[px_idx] {
                            continue;
                        }
                        if depth_buf[px_idx].is_infinite() {
                            pixels_covered += 1;
                        }
                        depth_buf[px_idx] = depth_m;

                        let interp3 = |a0: [f32; 3], a1: [f32; 3], a2: [f32; 3]| -> [f32; 3] {
                            [
                                depth_m
                                    * (b0 * a0[0] * inv_w0 + b1 * a1[0] * inv_w1 + b2 * a2[0] * inv_w2),
                                depth_m
                                    * (b0 * a0[1] * inv_w0 + b1 * a1[1] * inv_w1 + b2 * a2[1] * inv_w2),
                                depth_m
                                    * (b0 * a0[2] * inv_w0 + b1 * a1[2] * inv_w1 + b2 * a2[2] * inv_w2),
                            ]
                        };
                        let world_pos = interp3(v0.world_pos, v1.world_pos, v2.world_pos);
                        let mut world_normal =
                            normalize3(interp3(v0.world_normal, v1.world_normal, v2.world_normal));
                        if inst.double_sided && dot3(world_normal, sub3(cam.eye, world_pos)) < 0.0
                        {
                            world_normal = scale3(world_normal, -1.0);
                        }
                        let albedo = interp3(v0.albedo, v1.albedo, v2.albedo);
                        let prev_clip = [
                            depth_m
                                * (b0 * v0.prev_clip[0] * inv_w0
                                    + b1 * v1.prev_clip[0] * inv_w1
                                    + b2 * v2.prev_clip[0] * inv_w2),
                            depth_m
                                * (b0 * v0.prev_clip[1] * inv_w0
                                    + b1 * v1.prev_clip[1] * inv_w1
                                    + b2 * v2.prev_clip[1] * inv_w2),
                            depth_m
                                * (b0 * v0.prev_clip[2] * inv_w0
                                    + b1 * v1.prev_clip[2] * inv_w1
                                    + b2 * v2.prev_clip[2] * inv_w2),
                            depth_m
                                * (b0 * v0.prev_clip[3] * inv_w0
                                    + b1 * v1.prev_clip[3] * inv_w1
                                    + b2 * v2.prev_clip[3] * inv_w2),
                        ];
                        let u_uv = sx / w_f;
                        let motion_uv = compute_motion_uv([u_uv, v_uv], prev_clip);
                        let beauty =
                            shade_linear_surface(world_pos, world_normal, albedo, depth_m, &cam, config);

                        pixels[px_idx] = PrevisPixelGuide64::from_raw_aov(
                            beauty,
                            depth_m,
                            world_normal,
                            motion_uv,
                            inst.pose_class_mask,
                            1.0,
                            inst.asset_id,
                            inst.material_id,
                            inst.is_protected_natural_person,
                        );
                    }
                }
            }
        }
    }

    // 2. Analytical Z-buffered ray-ellipsoid rasterizer (curved actor limbs, organs, HOLO lenses)
    let mut ellipsoids_drawn = 0usize;
    for ell in ellipsoids {
        let rx = ell.half_extents[0].max(1.0e-3);
        let ry = ell.half_extents[1].max(1.0e-3);
        let rz = ell.half_extents[2].max(1.0e-3);
        let bound_r = rx.max(ry).max(rz);
        if !sphere_in_frustum(&frustum_planes, ell.center_world, bound_r) {
            continue;
        }

        // Project 8 oriented bounding box corners to compute tight pixel bounds
        let mut s_min_x = w_f;
        let mut s_max_x = 0.0f32;
        let mut s_min_y = h_f;
        let mut s_max_y = 0.0f32;
        let mut crosses_near = false;
        for sx in [-rx, rx] {
            for sy in [-ry, ry] {
                for sz in [-rz, rz] {
                    let wp = add3(
                        ell.center_world,
                        rotate_vector_by_rotor(ell.orientation_rotor, [sx, sy, sz]),
                    );
                    let clip = mul_mat4_vec4(cam.view_proj, [wp[0], wp[1], wp[2], 1.0]);
                    if clip[3] <= config.near_m {
                        crosses_near = true;
                    } else {
                        let px = (0.5 + 0.5 * (clip[0] / clip[3])) * w_f;
                        let py = (0.5 - 0.5 * (clip[1] / clip[3])) * h_f;
                        s_min_x = s_min_x.min(px);
                        s_max_x = s_max_x.max(px);
                        s_min_y = s_min_y.min(py);
                        s_max_y = s_max_y.max(py);
                    }
                }
            }
        }

        let (min_x, max_x, min_y, max_y) = if crosses_near {
            (0usize, w - 1, 0usize, h - 1)
        } else {
            let x0 = (s_min_x.floor() as i32 - 1).max(0) as usize;
            let x1 = (s_max_x.ceil() as i32 + 1).min(w as i32 - 1) as usize;
            let y0 = (s_min_y.floor() as i32 - 1).max(0) as usize;
            let y1 = (s_max_y.ceil() as i32 + 1).min(h as i32 - 1) as usize;
            if x0 > x1 || y0 > y1 {
                continue;
            }
            (x0, x1, y0, y1)
        };

        let inv_rotor = conjugate_rotor(ell.orientation_rotor);
        let o_local = rotate_vector_by_rotor(inv_rotor, sub3(cam.eye, ell.center_world));
        let o_s = [o_local[0] / rx, o_local[1] / ry, o_local[2] / rz];
        let c_quad = dot3(o_s, o_s) - 1.0;

        let mut hit_any = false;
        for py in min_y..=max_y {
            let v_uv = ((py as f32) + 0.5) / h_f;
            let ndc_y = 1.0 - 2.0 * v_uv;
            for px in min_x..=max_x {
                let u_uv = ((px as f32) + 0.5) / w_f;
                let ndc_x = 2.0 * u_uv - 1.0;
                let ray_dir = normalize3(add3(
                    cam.forward,
                    add3(
                        scale3(cam.right, ndc_x * cam.tan_half_fov_x),
                        scale3(cam.up, ndc_y * cam.tan_half_fov_y),
                    ),
                ));

                let d_local = rotate_vector_by_rotor(inv_rotor, ray_dir);
                let d_s = [d_local[0] / rx, d_local[1] / ry, d_local[2] / rz];
                let a = dot3(d_s, d_s);
                if a <= 1.0e-12 {
                    continue;
                }
                let b = dot3(o_s, d_s);
                let disc = b * b - a * c_quad;
                if disc < 0.0 {
                    continue;
                }
                let sqrt_d = disc.sqrt();
                let mut t_hit = (-b - sqrt_d) / a;
                if t_hit <= 0.0 {
                    t_hit = (-b + sqrt_d) / a;
                }
                if t_hit <= 0.0 {
                    continue;
                }

                let hit_world = add3(cam.eye, scale3(ray_dir, t_hit));
                let depth_m = dot3(sub3(hit_world, cam.eye), cam.forward);
                if depth_m < config.near_m || depth_m > config.far_m {
                    continue;
                }

                let px_idx = py * w + px;
                if depth_m >= depth_buf[px_idx] {
                    continue;
                }
                if depth_buf[px_idx].is_infinite() {
                    pixels_covered += 1;
                }
                depth_buf[px_idx] = depth_m;
                hit_any = true;

                let p_local = add3(o_local, scale3(d_local, t_hit));
                let n_local = normalize3([
                    p_local[0] / (rx * rx),
                    p_local[1] / (ry * ry),
                    p_local[2] / (rz * rz),
                ]);
                let world_normal = normalize3(rotate_vector_by_rotor(ell.orientation_rotor, n_local));

                let prev_world = add3(
                    ell.prev_center_world,
                    rotate_vector_by_rotor(ell.prev_orientation_rotor, p_local),
                );
                let prev_clip = mul_mat4_vec4(
                    prev_cam.view_proj,
                    [prev_world[0], prev_world[1], prev_world[2], 1.0],
                );
                let motion_uv = compute_motion_uv([u_uv, v_uv], prev_clip);
                let beauty = shade_linear_surface(
                    hit_world,
                    world_normal,
                    ell.albedo_linear,
                    depth_m,
                    &cam,
                    config,
                );

                pixels[px_idx] = PrevisPixelGuide64::from_raw_aov(
                    beauty,
                    depth_m,
                    world_normal,
                    motion_uv,
                    ell.pose_class_mask,
                    1.0,
                    ell.asset_id,
                    ell.material_id,
                    ell.is_protected_natural_person,
                );
            }
        }
        if hit_any {
            ellipsoids_drawn += 1;
        }
    }

    let hist = compute_aov6_depth_normal_histograms(&pixels, config.far_m);
    let openexr_bytes = encode_openexr2_aov6_guides(config.width, config.height, &pixels)?;

    Ok(StagePrevisRenderOutput {
        width: config.width,
        height: config.height,
        pixels,
        openexr_bytes,
        triangles_submitted,
        triangles_clipped_and_drawn,
        ellipsoids_drawn,
        pixels_covered,
        distinct_depth_bins: hist.distinct_depth_bins,
        distinct_normal_octants: hist.distinct_normal_octants,
    })
}

/// Summarize depth, normal, motion, and sanctuary distributions from rendered `PrevisPixelGuide64` buffers.
pub fn compute_aov6_depth_normal_histograms(
    pixels: &[PrevisPixelGuide64],
    far_m: f32,
) -> Aov6HistogramSummary {
    let mut depth_bins = BTreeSet::new();
    let mut normal_octants = BTreeSet::new();
    let mut normal_bins = BTreeSet::new();
    let mut foreground_pixels = 0usize;
    let mut sanctuary_scrubbed_pixels = 0usize;
    let mut moving_pixels = 0usize;

    for px in pixels {
        if px.is_sanctuary_scrubbed() {
            sanctuary_scrubbed_pixels += 1;
            continue;
        }
        let d = px.depth_normal_octa[0];
        if d > 0.0 && d < far_m * 0.999 {
            foreground_pixels += 1;
            let qd = (d * 8.0).round() as i32;
            depth_bins.insert(qd);
        }

        let n = octa_decode_unit_normal([px.depth_normal_octa[1], px.depth_normal_octa[2]]);
        let octant = (u8::from(n[0] >= 0.0))
            | (u8::from(n[1] >= 0.0) << 1)
            | (u8::from(n[2] >= 0.0) << 2);
        normal_octants.insert(octant);

        let qnx = (n[0] * 12.0).round() as i32;
        let qny = (n[1] * 12.0).round() as i32;
        let qnz = (n[2] * 12.0).round() as i32;
        normal_bins.insert((qnx, qny, qnz));

        if px.motion_pose_mask[0].abs() > 1.0e-5 || px.motion_pose_mask[1].abs() > 1.0e-5 {
            moving_pixels += 1;
        }
    }

    Aov6HistogramSummary {
        total_pixels: pixels.len(),
        foreground_pixels,
        sanctuary_scrubbed_pixels,
        distinct_depth_bins: depth_bins.len(),
        distinct_normal_octants: normal_octants.len(),
        distinct_normal_bins: normal_bins.len(),
        moving_pixels,
    }
}

fn build_default_stage_geometry_10d(scene_id: &str) -> Result<Vec<u8>, String> {
    // Ground stage slab + angled rear architectural cyclorama + mid-ground pedestal
    let positions = vec![
        // Floor slab (y = 0)
        [-6.0, 0.0, -6.0],
        [6.0, 0.0, -6.0],
        [6.0, 0.0, 6.0],
        [-6.0, 0.0, 6.0],
        // Rear angled backdrop wall (z = 4.2..5.0, y = 0..3.6)
        [-5.5, 0.0, 4.6],
        [5.5, 0.0, 4.2],
        [5.5, 3.6, 4.2],
        [-5.5, 3.6, 4.6],
        // Left architectural flat (x = -4.2, z = -1.5..4.6)
        [-4.2, 0.0, -1.5],
        [-4.2, 0.0, 4.6],
        [-4.2, 3.2, 4.6],
        [-4.2, 3.2, -1.5],
        // Right prop monolith box (x = 1.6..2.4, y = 0..1.4, z = 1.2..2.0)
        [1.6, 0.0, 1.2],
        [2.4, 0.0, 1.2],
        [2.4, 1.4, 1.2],
        [1.6, 1.4, 1.2],
        [1.6, 0.0, 2.0],
        [2.4, 0.0, 2.0],
        [2.4, 1.4, 2.0],
        [1.6, 1.4, 2.0],
    ];
    let triangles = vec![
        // Floor (2 tris)
        [0, 3, 2],
        [0, 2, 1],
        // Rear backdrop (2 tris)
        [4, 5, 6],
        [4, 6, 7],
        // Left flat (2 tris)
        [8, 9, 10],
        [8, 10, 11],
        // Monolith box (12 tris)
        [12, 15, 14],
        [12, 14, 13],
        [16, 17, 18],
        [16, 18, 19],
        [15, 19, 18],
        [15, 18, 14],
        [12, 16, 19],
        [12, 19, 15],
        [13, 14, 18],
        [13, 18, 17],
        [12, 13, 17],
        [12, 17, 16],
    ];
    let mut colors = Vec::with_capacity(positions.len());
    for i in 0..positions.len() {
        if i < 4 {
            colors.push([0.22, 0.24, 0.23, 1.0]);
        } else if i < 8 {
            colors.push([0.34, 0.42, 0.48, 1.0]);
        } else if i < 12 {
            colors.push([0.44, 0.36, 0.28, 1.0]);
        } else {
            colors.push([0.62, 0.32, 0.22, 1.0]);
        }
    }
    let mesh = Mesh {
        positions,
        triangles,
        min: [-6.0, 0.0, -6.0],
        max: [6.0, 3.6, 6.0],
    };
    let prov = ProvenanceSidecar::new(
        format!("stage:{scene_id}").into_bytes(),
        "application/vnd.qualia.story-stage+json",
        "CC-BY-NC-ND-4.0",
    );
    let legacy = compile_mesh_to_10d_with_surface_reading(&mesh, Some(&prov), &colors)
        .map_err(|e| format!("compile default stage 10d: {e}"))?;
    let slug = sanitize_iri_slug(scene_id);
    let iri = format!("urn:qualia:story:stage:{slug}");
    upgrade_legacy_10d_to_holographic_v2(&legacy, &iri, 0x55, [0.0; 10])
        .map_err(|e| format!("upgrade stage to holographic v2: {e}"))
}

/// Render a `ShotListEntry` directly into a full 3D `.10d` OpenEXR 2.0 AOV6 guide buffer,
/// combining stage `.10d` geometry, callout props, and 17-joint `SKL2` articulated actor limbs.
pub fn render_shot_entry_previs_aov6(
    shot: &ShotListEntry,
    prev_shot: Option<&ShotListEntry>,
    project_root: Option<&Path>,
    stage_10d_bytes: Option<&[u8]>,
    tainted_sanctuary: bool,
    config: &PrevisRenderConfig,
) -> Result<StagePrevisRenderOutput, String> {
    let owned_stage = match stage_10d_bytes {
        Some(b) => b.to_vec(),
        None => {
            let mut disk_bytes: Option<Vec<u8>> = None;
            if let Some(root) = project_root {
                let loc_dir = root.join("assets/locations");
                if let Ok(entries) = fs::read_dir(&loc_dir) {
                    let mut paths: Vec<PathBuf> = entries
                        .filter_map(Result::ok)
                        .map(|e| e.path())
                        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("10d"))
                        .collect();
                    paths.sort();
                    if let Some(first) = paths.first() {
                        disk_bytes = fs::read(first).ok();
                    }
                }
            }
            match disk_bytes {
                Some(b) => b,
                None => build_default_stage_geometry_10d(&shot.scene_id)?,
            }
        }
    };

    let mut instances = vec![StageAssetInstance {
        asset_id: 1,
        material_id: 101,
        pose_class_mask: 1,
        is_protected_natural_person: false,
        double_sided: true,
        container_10d_bytes: &owned_stage,
        model_motor: EtalonPgaMotor::identity(),
        prev_model_motor: None,
        fallback_albedo: [0.36, 0.38, 0.40],
    }];

    // Synthesize callout prop `.10d` if shot carries spatial callouts
    let mut callout_10d_blobs: Vec<(u32, EtalonPgaMotor, Vec<u8>)> = Vec::new();
    for (idx, co) in shot.callouts.iter().enumerate() {
        if let Some(anchor) = co.anchor_world_xyz {
            let prop_bytes = build_holographic_v2_proxy_10d(
                &format!("assets/props/{}.10d", co.callout_id),
                AssetCategory::HeroProp,
                &shot.recipe_digest_blake3,
            )?;
            callout_10d_blobs.push((
                200 + (idx as u32),
                motor_translate(anchor),
                prop_bytes,
            ));
        }
    }
    for (aid, motor, blob) in &callout_10d_blobs {
        instances.push(StageAssetInstance {
            asset_id: *aid,
            material_id: *aid + 1000,
            pose_class_mask: 2,
            is_protected_natural_person: false,
            double_sided: true,
            container_10d_bytes: blob,
            model_motor: *motor,
            prev_model_motor: None,
            fallback_albedo: [0.72, 0.48, 0.22],
        });
    }

    // Add hierarchical 17-joint articulated SKL2 actor ellipsoids from StageAxis10d (or default pair)
    let (a_pos, b_pos) = match &shot.stage_axis {
        Some(ax) => (ax.actor_a_pos, ax.actor_b_pos),
        None => ([-0.9, 0.0, 0.2], [0.9, 0.0, 0.4]),
    };
    let yaw_a = (b_pos[0] - a_pos[0]).atan2(b_pos[2] - a_pos[2]);
    let yaw_b = (a_pos[0] - b_pos[0]).atan2(a_pos[2] - b_pos[2]);
    let pose_mask_a = if tainted_sanctuary {
        SANCTUARY_POSE_BIT31 | 10
    } else {
        10
    };

    let pose_a = evaluate_17joint_skl2_actor_pose(
        "actor_a",
        Skl2Archetype::Humanoid,
        a_pos,
        yaw_a,
        0.25,
        &shot.camera_rig,
        config.width,
        config.height,
        tainted_sanctuary,
        pose_mask_a,
    )?;
    let prev_pose_a = evaluate_17joint_skl2_actor_pose(
        "actor_a",
        Skl2Archetype::Humanoid,
        a_pos,
        yaw_a,
        0.15,
        prev_shot.map(|s| &s.camera_rig).unwrap_or(&shot.camera_rig),
        config.width,
        config.height,
        tainted_sanctuary,
        pose_mask_a,
    )?;
    let pose_b = evaluate_17joint_skl2_actor_pose(
        "actor_b",
        Skl2Archetype::Humanoid,
        b_pos,
        yaw_b,
        0.65,
        &shot.camera_rig,
        config.width,
        config.height,
        false,
        11,
    )?;
    let prev_pose_b = evaluate_17joint_skl2_actor_pose(
        "actor_b",
        Skl2Archetype::Humanoid,
        b_pos,
        yaw_b,
        0.55,
        prev_shot.map(|s| &s.camera_rig).unwrap_or(&shot.camera_rig),
        config.width,
        config.height,
        false,
        11,
    )?;

    let mut ellipsoids = actor_pose_to_stage_ellipsoids(
        &pose_a,
        Some(&prev_pose_a),
        10,
        201,
        [0.24, 0.56, 0.68],
    );
    ellipsoids.extend(actor_pose_to_stage_ellipsoids(
        &pose_b,
        Some(&prev_pose_b),
        11,
        202,
        [0.72, 0.44, 0.28],
    ));

    render_10d_stage_previs_aov6(
        &shot.camera_rig,
        prev_shot.map(|s| &s.camera_rig),
        &instances,
        &ellipsoids,
        config,
    )
}

// ============================================================================
// FR-PRV-04: Hierarchical 17-Joint Humanoid/Fauna SKL2 Guide Pose (`guide_pose_skl2.json`)
// ============================================================================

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

struct JointRestTemplate {
    name: &'static str,
    parent: Option<u16>,
    offset: [f32; 3],
    osc_axis: [f32; 3],
    osc_amp_rad: f32,
    osc_phase: f32,
}

const HUMANOID_17_TEMPLATE: [JointRestTemplate; SKL2_GUIDE_JOINT_COUNT] = [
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

    // Cranial ellipsoid volume centered on joint 4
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

// ============================================================================
// FR-PRV-02: 2D Storyboard PNG Contact Sheet (`storyboard_contact_sheet.png`)
// ============================================================================

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

fn png_crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn push_png_chunk(out: &mut Vec<u8>, chunk_type: [u8; 4], payload: &[u8]) -> Result<(), String> {
    let len = u32::try_from(payload.len()).map_err(|_| "PNG chunk overflow".to_string())?;
    out.extend_from_slice(&len.to_be_bytes());
    let crc_start = out.len();
    out.extend_from_slice(&chunk_type);
    out.extend_from_slice(payload);
    let crc = png_crc32(&out[crc_start..]);
    out.extend_from_slice(&crc.to_be_bytes());
    Ok(())
}

fn adler32(bytes: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in bytes {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn png_channels_for_color_type(color_type: u8, bit_depth: u8) -> Result<usize, String> {
    match (color_type, bit_depth) {
        (0, 1 | 2 | 4 | 8 | 16) => Ok(1),
        (2, 8 | 16) => Ok(3),
        (3, 1 | 2 | 4 | 8) => Ok(1),
        (4, 8 | 16) => Ok(2),
        (6, 8 | 16) => Ok(4),
        _ => Err(format!(
            "Unsupported PNG IHDR color_type={color_type}, bit_depth={bit_depth}"
        )),
    }
}

/// Encode an arbitrary rectangular RGBA8 buffer into a standards-compliant binary PNG
/// (`\x89PNG\r\n\x1a\n` + `IHDR` + zlib/DEFLATE `IDAT` with Adler-32 + `IEND`).
pub fn encode_rgba8_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 {
        return Err("PNG dimensions must be non-zero".to_string());
    }
    let row_bytes = (width as usize)
        .checked_mul(4)
        .ok_or_else(|| "PNG row stride overflow".to_string())?;
    let expected = row_bytes
        .checked_mul(height as usize)
        .ok_or_else(|| "PNG pixel buffer overflow".to_string())?;
    if rgba.len() != expected {
        return Err(format!(
            "PNG RGBA buffer mismatch: expected {expected} bytes, got {}",
            rgba.len()
        ));
    }

    let raw_filtered_len = (height as usize) * (row_bytes + 1);
    let block_count = raw_filtered_len.div_ceil(65_535).max(1);
    let zlib_len = 2 + raw_filtered_len + block_count * 5 + 4;
    let mut out = Vec::with_capacity(64 + zlib_len);
    out.extend_from_slice(&PNG_SIGNATURE);

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // bit depth 8
    ihdr[9] = 6; // color type RGBA
    ihdr[10] = 0; // deflate compression
    ihdr[11] = 0; // filter method 0
    ihdr[12] = 0; // non-interlaced
    push_png_chunk(&mut out, *b"IHDR", &ihdr)?;

    // Build zlib stream: CMF=0x78, FLG=0x01 + stored DEFLATE blocks + Adler-32
    let mut raw_scanlines = Vec::with_capacity(raw_filtered_len);
    for y in 0..(height as usize) {
        raw_scanlines.push(0u8); // Filter type 0 (None)
        raw_scanlines.extend_from_slice(&rgba[y * row_bytes..(y + 1) * row_bytes]);
    }

    let adler = adler32(&raw_scanlines);

    let mut zlib_payload = Vec::with_capacity(zlib_len);
    zlib_payload.push(0x78);
    zlib_payload.push(0x01);

    let mut offset = 0usize;
    while offset < raw_scanlines.len() {
        let take = (raw_scanlines.len() - offset).min(65_535);
        let bfinal = u8::from(offset + take == raw_scanlines.len());
        let len16 = take as u16;
        let nlen16 = !len16;
        zlib_payload.push(bfinal);
        zlib_payload.extend_from_slice(&len16.to_le_bytes());
        zlib_payload.extend_from_slice(&nlen16.to_le_bytes());
        zlib_payload.extend_from_slice(&raw_scanlines[offset..offset + take]);
        offset += take;
    }
    zlib_payload.extend_from_slice(&adler.to_be_bytes());
    push_png_chunk(&mut out, *b"IDAT", &zlib_payload)?;
    push_png_chunk(&mut out, *b"IEND", &[])?;

    Ok(out)
}

/// Inspect PNG signature, validate every chunk CRC-32, verify `IHDR` + stored DEFLATE blocks
/// inside concatenated `IDAT` zlib payload + Adler-32 + `IEND`, and return `(width, height, chunk_types)`.
pub fn inspect_png_chunks(png_bytes: &[u8]) -> Result<(u32, u32, Vec<[u8; 4]>), String> {
    if png_bytes.len() < 33 || png_bytes[0..8] != PNG_SIGNATURE {
        return Err("Invalid PNG 8-byte signature".to_string());
    }
    let mut cursor = 8usize;
    let mut chunks = Vec::new();
    let mut width = 0u32;
    let mut height = 0u32;
    let mut ihdr_layout: Option<(u8, usize, u8)> = None;
    let mut idat_bytes = Vec::new();
    let mut seen_iend = false;

    while cursor < png_bytes.len() {
        if cursor + 12 > png_bytes.len() {
            return Err("Truncated PNG chunk header".to_string());
        }
        let len_u32 = u32::from_be_bytes([
            png_bytes[cursor],
            png_bytes[cursor + 1],
            png_bytes[cursor + 2],
            png_bytes[cursor + 3],
        ]);
        if len_u32 > 0x7FFF_FFFF {
            return Err("PNG chunk length exceeds 31-bit specification limit".to_string());
        }
        let len = len_u32 as usize;
        let ctype: [u8; 4] = [
            png_bytes[cursor + 4],
            png_bytes[cursor + 5],
            png_bytes[cursor + 6],
            png_bytes[cursor + 7],
        ];
        let payload_start = cursor + 8;
        let payload_end = payload_start
            .checked_add(len)
            .ok_or_else(|| "PNG chunk length overflow".to_string())?;
        let crc_end = payload_end
            .checked_add(4)
            .ok_or_else(|| "PNG chunk CRC overflow".to_string())?;
        if crc_end > png_bytes.len() {
            return Err("Truncated PNG chunk payload".to_string());
        }
        let expected_crc = u32::from_be_bytes([
            png_bytes[payload_end],
            png_bytes[payload_end + 1],
            png_bytes[payload_end + 2],
            png_bytes[payload_end + 3],
        ]);
        let actual_crc = png_crc32(&png_bytes[cursor + 4..payload_end]);
        if actual_crc != expected_crc {
            return Err(format!(
                "PNG chunk {:?} CRC mismatch: expected {expected_crc:#010x}, got {actual_crc:#010x}",
                core::str::from_utf8(&ctype).unwrap_or("????")
            ));
        }
        let payload = &png_bytes[payload_start..payload_end];
        if ctype == *b"IHDR" {
            if ihdr_layout.is_some() {
                return Err("Duplicate PNG IHDR chunk".to_string());
            }
            if payload.len() != 13 {
                return Err("Malformed IHDR length".to_string());
            }
            width = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
            height = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
            let bit_depth = payload[8];
            let color_type = payload[9];
            let compression = payload[10];
            let filter = payload[11];
            let interlace = payload[12];
            if compression != 0 || filter != 0 || interlace > 1 {
                return Err(format!(
                    "Unsupported PNG IHDR methods: compression={compression}, filter={filter}, interlace={interlace}"
                ));
            }
            let channels = png_channels_for_color_type(color_type, bit_depth)?;
            ihdr_layout = Some((bit_depth, channels, interlace));
        } else if ctype == *b"IDAT" {
            idat_bytes.extend_from_slice(payload);
        } else if ctype == *b"IEND" {
            if len != 0 {
                return Err("Malformed non-empty PNG IEND chunk".to_string());
            }
            seen_iend = true;
            chunks.push(ctype);
            cursor = crc_end;
            break;
        }
        chunks.push(ctype);
        cursor = crc_end;
    }

    if !seen_iend || cursor != png_bytes.len() {
        return Err("PNG missing IEND or has trailing bytes after IEND".to_string());
    }
    let Some((bit_depth, channels, interlace)) = ihdr_layout else {
        return Err("PNG missing IHDR chunk".to_string());
    };
    if width == 0 || height == 0 || chunks.first() != Some(b"IHDR") || chunks.last() != Some(b"IEND")
    {
        return Err("PNG missing canonical IHDR..IEND framing".to_string());
    }
    if idat_bytes.len() < 11 {
        return Err("PNG IDAT zlib stream too short".to_string());
    }
    let cmf = idat_bytes[0];
    let flg = idat_bytes[1];
    if (cmf & 0x0F) != 8 {
        return Err(format!(
            "Unsupported PNG IDAT zlib compression method {}",
            cmf & 0x0F
        ));
    }
    if (cmf >> 4) > 7 {
        return Err("PNG IDAT zlib window size exceeds 32 KiB".to_string());
    }
    if (flg & 0x20) != 0 {
        return Err("PNG IDAT zlib preset dictionary (FDICT) forbidden".to_string());
    }
    let cmf_flg = (u16::from(cmf) << 8) | u16::from(flg);
    if cmf_flg % 31 != 0 {
        return Err("PNG IDAT zlib CMF/FLG FCHECK invalid".to_string());
    }

    // Parse stored DEFLATE block(s) (RFC 1951 §3.2.4, BTYPE=00) and verify trailing Adler-32
    let deflate_stream = &idat_bytes[2..idat_bytes.len() - 4];
    let mut pos = 0usize;
    let mut seen_bfinal = false;
    let mut uncompressed = Vec::with_capacity(deflate_stream.len());
    while pos < deflate_stream.len() {
        let hdr = deflate_stream[pos];
        let bfinal = hdr & 0x01;
        let btype = (hdr >> 1) & 0x03;
        if btype != 0 {
            return Err(format!(
                "PNG IDAT DEFLATE block type {btype} unsupported (expected stored block BTYPE=0)"
            ));
        }
        if pos + 5 > deflate_stream.len() {
            return Err("Truncated PNG IDAT stored DEFLATE block header".to_string());
        }
        let len16 = u16::from_le_bytes([deflate_stream[pos + 1], deflate_stream[pos + 2]]);
        let nlen16 = u16::from_le_bytes([deflate_stream[pos + 3], deflate_stream[pos + 4]]);
        if len16 != !nlen16 {
            return Err(format!(
                "PNG IDAT stored DEFLATE LEN/NLEN mismatch: len={len16:#06x}, nlen={nlen16:#06x}"
            ));
        }
        let data_start = pos + 5;
        let data_end = data_start
            .checked_add(len16 as usize)
            .ok_or_else(|| "PNG IDAT stored DEFLATE block overflow".to_string())?;
        if data_end > deflate_stream.len() {
            return Err("Truncated PNG IDAT stored DEFLATE block payload".to_string());
        }
        uncompressed.extend_from_slice(&deflate_stream[data_start..data_end]);
        pos = data_end;
        if bfinal == 1 {
            seen_bfinal = true;
            break;
        }
    }
    if !seen_bfinal {
        return Err("PNG IDAT DEFLATE stream missing final BFINAL=1 block".to_string());
    }
    if pos != deflate_stream.len() {
        return Err("PNG IDAT DEFLATE stream contains trailing bytes after final block".to_string());
    }

    let expected_adler = u32::from_be_bytes([
        idat_bytes[idat_bytes.len() - 4],
        idat_bytes[idat_bytes.len() - 3],
        idat_bytes[idat_bytes.len() - 2],
        idat_bytes[idat_bytes.len() - 1],
    ]);
    let actual_adler = adler32(&uncompressed);
    if actual_adler != expected_adler {
        return Err(format!(
            "PNG IDAT zlib Adler-32 mismatch: expected {expected_adler:#010x}, got {actual_adler:#010x}"
        ));
    }

    if interlace == 0 {
        let bits_per_row = (width as usize)
            .checked_mul(channels)
            .and_then(|v| v.checked_mul(bit_depth as usize))
            .ok_or_else(|| "PNG scanline stride overflow".to_string())?;
        let stride = bits_per_row.div_ceil(8) + 1;
        let expected_raw_len = (height as usize)
            .checked_mul(stride)
            .ok_or_else(|| "PNG uncompressed image size overflow".to_string())?;
        if uncompressed.len() != expected_raw_len {
            return Err(format!(
                "PNG IDAT uncompressed scanline length mismatch: expected {expected_raw_len}, got {}",
                uncompressed.len()
            ));
        }
        for y in 0..(height as usize) {
            let filter_byte = uncompressed[y * stride];
            if filter_byte > 4 {
                return Err(format!(
                    "PNG scanline {y} invalid filter byte {filter_byte} (expected 0..=4)"
                ));
            }
        }
    }

    Ok((width, height, chunks))
}

#[derive(Clone, Debug)]
pub struct StoryboardShotPreview<'a> {
    pub shot_id: String,
    pub scene_id: String,
    pub width: u32,
    pub height: u32,
    pub pixels: &'a [PrevisPixelGuide64],
    pub aspect_ratio: f32,
    pub sanctuary_tainted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContactSheetConfig {
    pub columns: u32,
    pub panel_width: u32,
    pub panel_height: u32,
    pub gutter_px: u32,
    pub border_px: u32,
    pub header_bar_px: u32,
}

impl Default for ContactSheetConfig {
    fn default() -> Self {
        Self {
            columns: 3,
            panel_width: 240,
            panel_height: 156,
            gutter_px: 14,
            border_px: 3,
            header_bar_px: 20,
        }
    }
}

#[derive(Clone, Debug)]
pub struct StoryboardContactSheetOutput {
    pub width: u32,
    pub height: u32,
    pub panel_count: usize,
    pub png_bytes: Vec<u8>,
}

#[inline]
fn linear_to_srgb_u8(v: f32) -> u8 {
    // Soft AgX-inspired shoulder rolloff before sRGB OETF
    let x = v.max(0.0);
    let mapped = x / (0.85 + x);
    let srgb = if mapped <= 0.003_130_8 {
        mapped * 12.92
    } else {
        1.055 * mapped.powf(1.0 / 2.4) - 0.055
    };
    (srgb.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

fn glyph_5x7_rows(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
        ':' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        _ => [0; 7],
    }
}

fn draw_bitmap_text(
    rgba: &mut [u8],
    sheet_w: usize,
    sheet_h: usize,
    x0: usize,
    y0: usize,
    max_x: usize,
    text: &str,
    color: [u8; 4],
) {
    let mut cx = x0;
    for ch in text.chars() {
        if cx + 5 >= max_x {
            break;
        }
        let rows = glyph_5x7_rows(ch);
        for (ry, &mask) in rows.iter().enumerate() {
            let py = y0 + ry;
            if py >= sheet_h {
                continue;
            }
            for rx in 0..5 {
                if (mask & (1 << (4 - rx))) != 0 {
                    let px = cx + rx;
                    if px < sheet_w {
                        let off = (py * sheet_w + px) * 4;
                        rgba[off..off + 4].copy_from_slice(&color);
                    }
                }
            }
        }
        cx += 6;
    }
}

fn fill_rect(
    rgba: &mut [u8],
    sheet_w: usize,
    sheet_h: usize,
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
    color: [u8; 4],
) {
    for y in y0.min(sheet_h)..y1.min(sheet_h) {
        for x in x0.min(sheet_w)..x1.min(sheet_w) {
            let off = (y * sheet_w + x) * 4;
            rgba[off..off + 4].copy_from_slice(&color);
        }
    }
}

/// Composite downsampled 3D shot previews onto a multi-panel PNG storyboard contact sheet
/// with shot borders, aspect-ratio letterbox/pillarbox matte framing, and crisp shot labels (`FR-PRV-02`).
pub fn render_storyboard_contact_sheet_png(
    shots: &[StoryboardShotPreview<'_>],
    config: &ContactSheetConfig,
) -> Result<StoryboardContactSheetOutput, String> {
    if shots.is_empty() {
        return Err("Contact sheet requires at least one shot preview".to_string());
    }
    for s in shots {
        if s.width == 0 || s.height == 0 || s.pixels.len() != (s.width as usize) * (s.height as usize)
        {
            return Err(format!("Shot `{}` preview buffer size mismatch", s.shot_id));
        }
    }

    let cols = config.columns.max(1).min(shots.len() as u32);
    let rows = (shots.len() as u32).div_ceil(cols);
    let pw = config.panel_width.max(48);
    let ph = config.panel_height.max(48);
    let gutter = config.gutter_px;
    let border = config.border_px.clamp(1, 16);
    let hdr_bar = config.header_bar_px.min(ph / 3);

    let sheet_w = cols * pw + (cols + 1) * gutter;
    let sheet_h = rows * ph + (rows + 1) * gutter;

    let mut rgba = vec![0u8; (sheet_w as usize) * (sheet_h as usize) * 4];
    for px in rgba.chunks_exact_mut(4) {
        px.copy_from_slice(&[20, 23, 29, 255]);
    }

    for (idx, shot) in shots.iter().enumerate() {
        let col = (idx as u32) % cols;
        let row = (idx as u32) / cols;
        let px0 = (gutter + col * (pw + gutter)) as usize;
        let py0 = (gutter + row * (ph + gutter)) as usize;
        let px1 = px0 + pw as usize;
        let py1 = py0 + ph as usize;

        let border_col = if shot.sanctuary_tainted {
            [218, 68, 83, 255]
        } else {
            [72, 184, 138, 255]
        };
        // Outer shot border
        fill_rect(
            &mut rgba,
            sheet_w as usize,
            sheet_h as usize,
            px0,
            py0,
            px1,
            py1,
            border_col,
        );

        let ix0 = px0 + border as usize;
        let iy0 = py0 + border as usize;
        let ix1 = px1 - border as usize;
        let iy1 = py1 - border as usize;

        // Top shot label slate bar
        let slate_y1 = (iy0 + hdr_bar as usize).min(iy1);
        fill_rect(
            &mut rgba,
            sheet_w as usize,
            sheet_h as usize,
            ix0,
            iy0,
            ix1,
            slate_y1,
            [14, 17, 22, 255],
        );
        let aspect = if shot.aspect_ratio.is_finite() && shot.aspect_ratio > 0.2 {
            shot.aspect_ratio
        } else {
            16.0 / 9.0
        };
        let label = format!("{} {} {:.2}", shot.shot_id, shot.scene_id, aspect);
        draw_bitmap_text(
            &mut rgba,
            sheet_w as usize,
            sheet_h as usize,
            ix0 + 5,
            iy0 + (hdr_bar as usize).saturating_sub(7) / 2,
            ix1.saturating_sub(4),
            &label,
            [228, 236, 242, 255],
        );

        // Matte background inside aspect-framing area
        let content_w = (ix1 - ix0).max(1) as f32;
        let content_h = (iy1 - slate_y1).max(1) as f32;
        fill_rect(
            &mut rgba,
            sheet_w as usize,
            sheet_h as usize,
            ix0,
            slate_y1,
            ix1,
            iy1,
            [9, 11, 14, 255],
        );

        let content_aspect = content_w / content_h;
        let (vp_w, vp_h) = if aspect > content_aspect {
            (content_w, (content_w / aspect).max(4.0))
        } else {
            ((content_h * aspect).max(4.0), content_h)
        };
        let vx0 = ix0 + ((content_w - vp_w) * 0.5).round() as usize;
        let vy0 = slate_y1 + ((content_h - vp_h) * 0.5).round() as usize;
        let vx1 = (vx0 + vp_w.round() as usize).min(ix1);
        let vy1 = (vy0 + vp_h.round() as usize).min(iy1);
        let dst_w = (vx1 - vx0).max(1);
        let dst_h = (vy1 - vy0).max(1);

        let src_w = shot.width as usize;
        let src_h = shot.height as usize;

        // Area-averaged bilinear downsampling from linear PrevisPixelGuide64 into sRGB RGBA8
        for dy in 0..dst_h {
            let sy0 = (dy * src_h) / dst_h;
            let sy1 = (((dy + 1) * src_h) / dst_h).max(sy0 + 1).min(src_h);
            for dx in 0..dst_w {
                let sx0 = (dx * src_w) / dst_w;
                let sx1 = (((dx + 1) * src_w) / dst_w).max(sx0 + 1).min(src_w);

                let mut accum = [0.0f32; 3];
                let mut count = 0u32;
                for sy in sy0..sy1 {
                    for sx in sx0..sx1 {
                        let g = &shot.pixels[sy * src_w + sx];
                        if g.is_sanctuary_scrubbed() {
                            accum[0] += 0.28;
                            accum[1] += 0.04;
                            accum[2] += 0.06;
                        } else {
                            accum[0] += g.beauty_proxy_rgba[0].max(0.0);
                            accum[1] += g.beauty_proxy_rgba[1].max(0.0);
                            accum[2] += g.beauty_proxy_rgba[2].max(0.0);
                        }
                        count += 1;
                    }
                }
                let inv = 1.0 / (count.max(1) as f32);
                let out_off = ((vy0 + dy) * (sheet_w as usize) + (vx0 + dx)) * 4;
                rgba[out_off] = linear_to_srgb_u8(accum[0] * inv);
                rgba[out_off + 1] = linear_to_srgb_u8(accum[1] * inv);
                rgba[out_off + 2] = linear_to_srgb_u8(accum[2] * inv);
                rgba[out_off + 3] = 255;
            }
        }

        // Aspect-ratio corner reticle marks inside framed viewport
        let tick = 5usize.min(dst_w / 3).min(dst_h / 3);
        let tick_col = [235, 240, 245, 255];
        if tick > 0 {
            fill_rect(&mut rgba, sheet_w as usize, sheet_h as usize, vx0, vy0, vx0 + tick, vy0 + 1, tick_col);
            fill_rect(&mut rgba, sheet_w as usize, sheet_h as usize, vx0, vy0, vx0 + 1, vy0 + tick, tick_col);
            fill_rect(&mut rgba, sheet_w as usize, sheet_h as usize, vx1 - tick, vy0, vx1, vy0 + 1, tick_col);
            fill_rect(&mut rgba, sheet_w as usize, sheet_h as usize, vx1 - 1, vy0, vx1, vy0 + tick, tick_col);
            fill_rect(&mut rgba, sheet_w as usize, sheet_h as usize, vx0, vy1 - 1, vx0 + tick, vy1, tick_col);
            fill_rect(&mut rgba, sheet_w as usize, sheet_h as usize, vx0, vy1 - tick, vx0 + 1, vy1, tick_col);
            fill_rect(&mut rgba, sheet_w as usize, sheet_h as usize, vx1 - tick, vy1 - 1, vx1, vy1, tick_col);
            fill_rect(&mut rgba, sheet_w as usize, sheet_h as usize, vx1 - 1, vy1 - tick, vx1, vy1, tick_col);
        }
    }

    let png_bytes = encode_rgba8_png(sheet_w, sheet_h, &rgba)?;
    Ok(StoryboardContactSheetOutput {
        width: sheet_w,
        height: sheet_h,
        panel_count: shots.len(),
        png_bytes,
    })
}

/// Render and write `storyboard_contact_sheet.png` to `out_path`.
pub fn write_storyboard_contact_sheet_png(
    shots: &[StoryboardShotPreview<'_>],
    config: &ContactSheetConfig,
    out_path: &Path,
) -> Result<StoryboardContactSheetOutput, String> {
    let sheet = render_storyboard_contact_sheet_png(shots, config)?;
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create contact sheet dir failed: {e}"))?;
    }
    fs::write(out_path, &sheet.png_bytes)
        .map_err(|e| format!("write `{}` failed: {e}", out_path.display()))?;
    Ok(sheet)
}

// ============================================================================
// FR-PRV-01: Real Missing-Asset Holographic 10D v2 `.10d` Bootstrap
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bootstrapped10dAssetReceipt {
    pub asset_ref: String,
    pub disk_path: String,
    pub category: AssetCategory,
    pub bytes_len: usize,
    pub vertex_count: u32,
    pub triangle_count: u32,
    pub holo_segment_count: u16,
    pub has_skl2: bool,
    pub crc32c: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bootstrap10dReport {
    pub schema: String,
    pub bootstrapped_count: usize,
    pub skipped_non_10d_count: usize,
    pub bootstrapped_assets: Vec<Bootstrapped10dAssetReceipt>,
}

fn sanitize_iri_slug(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.' | ':') {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "asset".to_string()
    } else {
        trimmed.to_string()
    }
}

fn append_box_mesh(
    positions: &mut Vec<[f32; 3]>,
    triangles: &mut Vec<[u32; 3]>,
    colors: &mut Vec<[f32; 4]>,
    min: [f32; 3],
    max: [f32; 3],
    color: [f32; 4],
) {
    let base = positions.len() as u32;
    let [x0, y0, z0] = min;
    let [x1, y1, z1] = max;
    let corners = [
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    ];
    positions.extend_from_slice(&corners);
    colors.extend_from_slice(&[color; 8]);
    let box_tris: [[u32; 3]; 12] = [
        [0, 3, 2],
        [0, 2, 1],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [3, 7, 6],
        [3, 6, 2],
        [0, 4, 7],
        [0, 7, 3],
        [1, 2, 6],
        [1, 6, 5],
    ];
    for t in box_tris {
        triangles.push([base + t[0], base + t[1], base + t[2]]);
    }
}

fn build_category_proxy_mesh(
    category: AssetCategory,
    digest_seed: &str,
) -> (Mesh, Vec<[f32; 4]>) {
    let h = blake3::hash(digest_seed.as_bytes());
    let hb = h.as_bytes();
    let hue_tint = [
        0.24 + 0.45 * (f32::from(hb[0]) / 255.0),
        0.24 + 0.45 * (f32::from(hb[1]) / 255.0),
        0.24 + 0.45 * (f32::from(hb[2]) / 255.0),
        1.0,
    ];

    let mut positions = Vec::new();
    let mut triangles = Vec::new();
    let mut colors = Vec::new();

    match category {
        AssetCategory::CharacterRig => {
            // Two-legged standing character proxy: legs, torso, head
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-0.18, 0.0, -0.10],
                [-0.03, 0.85, 0.10],
                [hue_tint[0] * 0.7, hue_tint[1] * 0.7, hue_tint[2] * 0.8, 1.0],
            );
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [0.03, 0.0, -0.10],
                [0.18, 0.85, 0.10],
                [hue_tint[0] * 0.7, hue_tint[1] * 0.7, hue_tint[2] * 0.8, 1.0],
            );
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-0.24, 0.85, -0.14],
                [0.24, 1.48, 0.14],
                hue_tint,
            );
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-0.11, 1.50, -0.11],
                [0.11, 1.76, 0.11],
                [0.74, 0.56, 0.46, 1.0],
            );
        }
        AssetCategory::LocationStage => {
            // Stage floor + cyclorama rear wall + side stage flat
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-6.0, -0.1, -6.0],
                [6.0, 0.0, 6.0],
                [0.22, 0.24, 0.23, 1.0],
            );
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-6.0, 0.0, 4.8],
                [6.0, 3.8, 5.2],
                [0.32, 0.38, 0.44, 1.0],
            );
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-5.2, 0.0, -2.0],
                [-4.8, 3.4, 4.8],
                hue_tint,
            );
        }
        AssetCategory::WardrobeGarment => {
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-0.27, 0.65, -0.16],
                [0.27, 1.45, 0.16],
                hue_tint,
            );
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-0.36, 1.15, -0.12],
                [0.36, 1.42, 0.12],
                [hue_tint[0] * 0.85, hue_tint[1] * 0.85, hue_tint[2] * 0.85, 1.0],
            );
        }
        AssetCategory::VfxCache => {
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-0.45, 0.0, -0.45],
                [0.45, 0.70, 0.45],
                [0.58, 0.66, 0.72, 1.0],
            );
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-0.30, 0.65, -0.30],
                [0.30, 1.45, 0.30],
                [0.68, 0.74, 0.80, 1.0],
            );
        }
        AssetCategory::HeroProp | AssetCategory::AudioStem | AssetCategory::SceneBundle => {
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-0.38, 0.0, -0.28],
                [0.38, 0.56, 0.28],
                hue_tint,
            );
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-0.22, 0.56, -0.18],
                [0.22, 0.86, 0.18],
                [hue_tint[0] * 1.15, hue_tint[1] * 1.1, hue_tint[2] * 0.9, 1.0],
            );
        }
    }

    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in &positions {
        for axis in 0..3 {
            min[axis] = min[axis].min(p[axis]);
            max[axis] = max[axis].max(p[axis]);
        }
    }
    (
        Mesh {
            positions,
            triangles,
            min,
            max,
        },
        colors,
    )
}

fn build_default_17_joint_skl2_payload(entity_iri: &str) -> SkeletalSectionPayload {
    let mut joints = Vec::with_capacity(SKL2_GUIDE_JOINT_COUNT);
    for (idx, jt) in HUMANOID_17_TEMPLATE.iter().enumerate() {
        let joint_id = q_hash(&format!("{entity_iri}#skl2:{}", jt.name)).max(1);
        let parent_index = jt.parent.unwrap_or(SKL2_NONE_INDEX);
        let bone_len = dot3(jt.offset, jt.offset).sqrt().max(0.05);
        joints.push(Skl2JointDescriptorV2::new(
            joint_id,
            parent_index,
            SwingTwistConeLimits::symmetric(0.85, 0.45),
            KinematicSolverRegime::ArticulatedRigidBodyDca,
            1150.0,
            0.32,
            bone_len,
            if idx == 0 { 12.0 } else { 3.5 },
            6, // AuthorialIntent
            0,
            220,
        ));
    }
    SkeletalSectionPayload::new(joints)
}

/// Compile and seal a genuine Holographic 10D v2 (`HOLO 0x0306` + `MID2` + `PROC` + `PRV1`,
/// plus 17-joint `SKL2` v2 for `CharacterRig`) `.10d` proxy container.
pub fn build_holographic_v2_proxy_10d(
    asset_ref: &str,
    category: AssetCategory,
    recipe_digest_blake3: &str,
) -> Result<Vec<u8>, String> {
    let (mesh, surface_colors) = build_category_proxy_mesh(category, recipe_digest_blake3);
    let source_doc = format!(
        "{{\"asset_ref\":\"{asset_ref}\",\"recipe_blake3\":\"{recipe_digest_blake3}\"}}"
    );
    let provenance = ProvenanceSidecar::new(
        source_doc.into_bytes(),
        "application/vnd.qualia.story-proxy+json",
        "CC-BY-NC-ND-4.0",
    );
    let legacy = compile_mesh_to_10d_with_surface_reading(&mesh, Some(&provenance), &surface_colors)
        .map_err(|e| format!("compile .10d proxy mesh failed: {e}"))?;

    let entity_iri = format!("urn:qualia:story:bootstrap:{}", sanitize_iri_slug(asset_ref));
    let mut v2_bytes = upgrade_legacy_10d_to_holographic_v2(&legacy, &entity_iri, 0x55, [0.0; 10])
        .map_err(|e| format!("upgrade proxy .10d to Holographic v2 failed: {e}"))?;

    if category == AssetCategory::CharacterRig {
        let skl2 = build_default_17_joint_skl2_payload(&entity_iri);
        let mut scratch = vec![0u8; skl2.encoded_v2_size() + 64];
        let mut out = vec![0u8; v2_bytes.len() + scratch.len() + 512];
        let written = attach_skl2_section_into(&v2_bytes, &skl2, &mut scratch, &mut out)
            .map_err(|e| format!("attach SKL2 v2 to character proxy .10d failed: {e:?}"))?;
        out.truncate(written);
        v2_bytes = out;
    }

    // Fail-closed self-verification of CRC-32C + Holographic 10D v2 + HOLO decode
    check_whole_file_crc32c(&v2_bytes).map_err(|e| format!("self-verify .10d CRC failed: {e}"))?;
    let loaded = decode_load_10d_with_emf(&v2_bytes, false, None)?;
    if loaded.governance_refused || loaded.holo_segment_count == 0 {
        return Err("bootstrapped .10d missing HOLO segments or provenance attestation".to_string());
    }
    Ok(v2_bytes)
}

fn resolve_missing_asset_path(project_root: &Path, asset_ref: &str) -> PathBuf {
    let p = Path::new(asset_ref);
    if p.is_absolute() {
        p.to_path_buf()
    } else if asset_ref.starts_with("assets/") {
        project_root.join(asset_ref)
    } else {
        project_root.join("assets").join(asset_ref)
    }
}

/// Bootstrap sealed Holographic 10D v2 `.10d` proxy assets on disk for every missing `.10d`
/// dependency reported by [`BreakdownScheduleCube::scan_missing_assets`] (`FR-PRV-01`).
pub fn bootstrap_missing_10d_assets(
    project_root: &Path,
    report: &MissingAssetGapReport,
) -> Result<Bootstrap10dReport, String> {
    let mut bootstrapped_assets = Vec::new();
    let mut skipped_non_10d_count = 0usize;

    for desc in &report.missing_assets {
        if desc.extension != AssetExtension::TenD {
            skipped_non_10d_count += 1;
            continue;
        }
        let target_path = resolve_missing_asset_path(project_root, &desc.asset_ref);
        if let Some(parent) = target_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("create asset dir `{}` failed: {e}", parent.display()))?;
        }
        let bytes = build_holographic_v2_proxy_10d(
            &desc.asset_ref,
            desc.category,
            &desc.recipe_digest_blake3,
        )?;
        let header = Container10dHeader::parse(&bytes)
            .map_err(|e| format!("bootstrapped .10d header check failed: {e}"))?;
        let loaded = decode_load_10d_with_emf(&bytes, false, None)?;
        let has_skl2 = read_skl2_section(&bytes).is_ok();

        fs::write(&target_path, &bytes)
            .map_err(|e| format!("write `{}` failed: {e}", target_path.display()))?;

        bootstrapped_assets.push(Bootstrapped10dAssetReceipt {
            asset_ref: desc.asset_ref.clone(),
            disk_path: target_path.to_string_lossy().to_string(),
            category: desc.category,
            bytes_len: bytes.len(),
            vertex_count: loaded.vertex_count,
            triangle_count: loaded.triangle_count,
            holo_segment_count: loaded.holo_segment_count,
            has_skl2,
            crc32c: header.header_crc32c,
        });
    }

    Ok(Bootstrap10dReport {
        schema: "synth.story-bootstrap-10d/v1".to_string(),
        bootstrapped_count: bootstrapped_assets.len(),
        skipped_non_10d_count,
        bootstrapped_assets,
    })
}

/// Convenience helper: scan missing `.10d` assets on a `BreakdownScheduleCube` and bootstrap all of them.
pub fn scan_and_bootstrap_missing_10d(
    cube: &BreakdownScheduleCube,
    project_root: &Path,
) -> Result<(Bootstrap10dReport, MissingAssetGapReport), String> {
    let initial_gap = cube.scan_missing_assets(project_root);
    let bootstrap_report = bootstrap_missing_10d_assets(project_root, &initial_gap)?;
    let post_gap = cube.scan_missing_assets(project_root);
    Ok((bootstrap_report, post_gap))
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story::breakdown_cube::{CameraRigType, ShotScale};
    use crate::story::script_sync::parse_fountain_scenes;
    use etalon_render::studio_story::studio_previs::{
        decode_openexr2_header_channels, OPENEXR_MAGIC,
    };
    use std::time::{SystemTime, UNIX_EPOCH};

    #[inline]
    fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ])
    }

    #[inline]
    fn read_u64_le(bytes: &[u8], offset: usize) -> u64 {
        u64::from_le_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ])
    }

    fn unique_tmp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "synth_previs_gpu_{label}_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    /// Decode planar IEEE-754 scanlines out of a real binary OpenEXR 2.0 AOV6 file for histogram verification.
    fn decode_exr_aov6_channels(
        exr_bytes: &[u8],
        width: usize,
        height: usize,
    ) -> Vec<[f32; 10]> {
        let mut cursor = 8usize;
        while cursor < exr_bytes.len() {
            if exr_bytes[cursor] == 0 {
                cursor += 1;
                break;
            }
            let name_end = exr_bytes[cursor..].iter().position(|&b| b == 0).unwrap() + cursor;
            cursor = name_end + 1;
            let type_end = exr_bytes[cursor..].iter().position(|&b| b == 0).unwrap() + cursor;
            cursor = type_end + 1;
            let size = read_u32_le(exr_bytes, cursor) as usize;
            cursor += 4 + size;
        }
        // Skip height * 8 byte offset table
        let mut out = vec![[0.0f32; 10]; width * height];
        for y in 0..height {
            let off_entry = cursor + y * 8;
            let chunk_off = read_u64_le(exr_bytes, off_entry) as usize;
            let row_y = i32::from_le_bytes([
                exr_bytes[chunk_off],
                exr_bytes[chunk_off + 1],
                exr_bytes[chunk_off + 2],
                exr_bytes[chunk_off + 3],
            ]);
            assert_eq!(row_y as usize, y);
            let mut p = chunk_off + 8;
            for ch in 0..10 {
                for x in 0..width {
                    out[y * width + x][ch] = read_f32_le(exr_bytes, p);
                    p += 4;
                }
            }
        }
        out
    }

    #[test]
    fn test_real_3d_10d_previs_rasterizer_non_degenerate_depth_normal_motion_and_sanctuary() {
        let stage_10d = build_default_stage_geometry_10d("scene_01").expect("stage .10d");
        let prop_10d = build_holographic_v2_proxy_10d(
            "assets/props/hydro_manifold.10d",
            AssetCategory::HeroProp,
            "a9c4b3207f1e889900112233445566778899aabbccddeeff0011223344556677",
        )
        .expect("prop .10d");

        let cam_curr = CameraRigSpec {
            focal_length_mm: 35.0,
            sensor_width_mm: 36.0,
            f_stop: 2.8,
            position: [0.4, 1.65, -3.6],
            look_at: [0.0, 1.1, 1.0],
            rig_type: CameraRigType::Dolly,
        };
        let cam_prev = CameraRigSpec {
            focal_length_mm: 35.0,
            sensor_width_mm: 36.0,
            f_stop: 2.8,
            position: [0.1, 1.65, -3.9],
            look_at: [0.0, 1.1, 1.0],
            rig_type: CameraRigType::Dolly,
        };

        let pose_public = evaluate_17joint_skl2_actor_pose(
            "actor_public",
            Skl2Archetype::Humanoid,
            [-0.85, 0.0, 0.6],
            0.7,
            0.3,
            &cam_curr,
            320,
            180,
            false,
            10,
        )
        .expect("actor pose");
        let pose_prev = evaluate_17joint_skl2_actor_pose(
            "actor_public",
            Skl2Archetype::Humanoid,
            [-0.85, 0.0, 0.6],
            0.65,
            0.2,
            &cam_prev,
            320,
            180,
            false,
            10,
        )
        .expect("prev actor pose");

        let ellipsoids = actor_pose_to_stage_ellipsoids(
            &pose_public,
            Some(&pose_prev),
            42,
            301,
            [0.22, 0.58, 0.72],
        );

        let instances = [
            StageAssetInstance {
                asset_id: 1,
                material_id: 101,
                pose_class_mask: 1,
                is_protected_natural_person: false,
                double_sided: true,
                container_10d_bytes: &stage_10d,
                model_motor: EtalonPgaMotor::identity(),
                prev_model_motor: None,
                fallback_albedo: [0.3, 0.3, 0.3],
            },
            StageAssetInstance {
                asset_id: 2,
                material_id: 102,
                pose_class_mask: 2,
                is_protected_natural_person: false,
                double_sided: true,
                container_10d_bytes: &prop_10d,
                model_motor: motor_translate([0.9, 0.0, -0.4]),
                prev_model_motor: Some(motor_translate([0.82, 0.0, -0.4])),
                fallback_albedo: [0.6, 0.4, 0.2],
            },
        ];

        let cfg = PrevisRenderConfig::default(); // 320x180
        let out = render_10d_stage_previs_aov6(
            &cam_curr,
            Some(&cam_prev),
            &instances,
            &ellipsoids,
            &cfg,
        )
        .expect("3D stage previs render succeeds");

        assert_eq!((out.width, out.height), (320, 180));
        assert_eq!(out.pixels.len(), 320 * 180);
        assert!(out.triangles_clipped_and_drawn > 10);
        assert!(out.ellipsoids_drawn >= 4);
        assert!(out.pixels_covered > 10_000);
        assert_eq!(&out.openexr_bytes[0..4], &OPENEXR_MAGIC);

        let (ew, eh, channels) =
            decode_openexr2_header_channels(&out.openexr_bytes).expect("EXR header");
        assert_eq!((ew, eh), (320, 180));
        assert!(channels.contains(&"DepthZ".to_string()));
        assert!(channels.contains(&"NormalOctX".to_string()));
        assert!(channels.contains(&"NormalOctY".to_string()));
        assert!(channels.contains(&"MotionX".to_string()));

        // Parse real binary OpenEXR scanline floats to verify non-degenerate depth & normal histograms
        let exr_px = decode_exr_aov6_channels(&out.openexr_bytes, 320, 180);
        let mut exr_depths = BTreeSet::new();
        let mut exr_normals = BTreeSet::new();
        let mut non_zero_motion = 0usize;
        for row in &exr_px {
            // [0:B, 1:CryptoAsset, 2:DepthZ, 3:G, 4:MotionX, 5:MotionY, 6:NormalOctX, 7:NormalOctY, 8:PoseMask, 9:R]
            let depth = row[2];
            assert!(depth.is_finite());
            if depth > 0.1 && depth < cfg.far_m * 0.99 {
                exr_depths.insert((depth * 4.0).round() as i32);
            }
            let n = octa_decode_unit_normal([row[6], row[7]]);
            let octant = (u8::from(n[0] >= 0.0))
                | (u8::from(n[1] >= 0.0) << 1)
                | (u8::from(n[2] >= 0.0) << 2);
            exr_normals.insert(octant);
            if row[4].abs() > 1.0e-4 || row[5].abs() > 1.0e-4 {
                non_zero_motion += 1;
            }
        }
        assert!(
            exr_depths.len() >= 10,
            "expected multi-plane 3D DepthZ histogram (not a flat ramp), got {} bins",
            exr_depths.len()
        );
        assert!(
            exr_normals.len() >= 5,
            "expected multi-orientation world normals across stage/prop/limbs, got {} octants",
            exr_normals.len()
        );
        assert!(
            non_zero_motion > 10_000,
            "expected camera+actor screen-space motion vectors, got {non_zero_motion}"
        );

        // Verify Sanctuary Bit-31 scrubbing masks protected natural person pixels while preserving stage
        let pose_tainted = evaluate_17joint_skl2_actor_pose(
            "actor_sanctuary",
            Skl2Archetype::Humanoid,
            [-0.4, 0.0, 0.2],
            0.0,
            0.3,
            &cam_curr,
            320,
            180,
            true,
            SANCTUARY_POSE_BIT31 | 7,
        )
        .expect("tainted pose");
        let tainted_ellipsoids = actor_pose_to_stage_ellipsoids(
            &pose_tainted,
            None,
            77,
            404,
            [0.8, 0.2, 0.2],
        );
        let scrubbed_out = render_10d_stage_previs_aov6(
            &cam_curr,
            None,
            &instances[..1],
            &tainted_ellipsoids,
            &cfg,
        )
        .expect("scrubbed previs render");
        let hist = compute_aov6_depth_normal_histograms(&scrubbed_out.pixels, cfg.far_m);
        assert!(
            hist.sanctuary_scrubbed_pixels > 200,
            "protected natural person silhouette must be Sanctuary-scrubbed"
        );
        assert!(
            hist.foreground_pixels > 5000,
            "unprotected stage floor/walls remain visible"
        );
    }

    #[test]
    fn test_frustum_near_plane_clipping_and_shot_entry_render() {
        let shot = ShotListEntry {
            shot_id: "shot_001_A".to_string(),
            scene_id: "scene_01".to_string(),
            beat_id: "beat_001".to_string(),
            scale: ShotScale::MediumTwoShot,
            camera_rig: CameraRigSpec {
                focal_length_mm: 28.0,
                sensor_width_mm: 36.0,
                f_stop: 2.8,
                position: [0.0, 1.5, -2.5],
                look_at: [0.0, 1.1, 1.5],
                rig_type: CameraRigType::Steadicam,
            },
            stage_axis: None,
            is_neutral_bridge_shot: false,
            start_flicks: 0,
            duration_flicks: FLICKS_PER_SECOND * 3,
            callouts: Vec::new(),
            fork_point: None,
            recipe_digest_blake3: "deadbeef".repeat(8),
        };
        let cfg = PrevisRenderConfig {
            width: 320,
            height: 180,
            ..PrevisRenderConfig::default()
        };
        // Stage floor extends from z = -6.0 to +6.0, directly crossing the camera near plane at z = -2.35
        let out = render_shot_entry_previs_aov6(&shot, None, None, None, false, &cfg)
            .expect("shot entry previs with near-plane clipping succeeds");
        assert!(out.distinct_depth_bins >= 10);
        assert!(out.distinct_normal_octants >= 4);
        assert!(out
            .pixels
            .iter()
            .all(|p| p.depth_normal_octa[0].is_finite() && p.beauty_proxy_rgba[0].is_finite()));
    }

    #[test]
    fn test_guide_pose_skl2_json_17_joints_pga_motors_and_2d_keypoints() {
        let tmp = unique_tmp_dir("skl2");
        let shot = ShotListEntry {
            shot_id: "shot_002_A".to_string(),
            scene_id: "scene_01".to_string(),
            beat_id: "beat_002".to_string(),
            scale: ShotScale::MediumTwoShot,
            camera_rig: CameraRigSpec {
                focal_length_mm: 35.0,
                sensor_width_mm: 36.0,
                f_stop: 2.8,
                position: [0.0, 1.4, -3.5],
                look_at: [0.0, 0.9, 0.4],
                rig_type: CameraRigType::Tripod,
            },
            stage_axis: None,
            is_neutral_bridge_shot: false,
            start_flicks: FLICKS_PER_SECOND,
            duration_flicks: FLICKS_PER_SECOND * 2,
            callouts: Vec::new(),
            fork_point: None,
            recipe_digest_blake3: "cafe1234".repeat(8),
        };

        let doc = build_skl2_guide_pose_document(
            &shot,
            640,
            360,
            24,
            4,
            &[Skl2Archetype::Humanoid, Skl2Archetype::Fauna],
            false,
        )
        .expect("build guide_pose_skl2");

        let json_path = tmp.join(GUIDE_POSE_SKL2_FILENAME);
        write_guide_pose_skl2_json(&doc, &json_path).expect("write guide_pose_skl2.json");

        let raw = fs::read_to_string(&json_path).expect("read guide_pose_skl2.json");
        let parsed: GuidePoseSkl2Document =
            serde_json::from_str(&raw).expect("parse guide_pose_skl2.json");

        assert_eq!(parsed.schema, "synth.guide-pose-skl2/v1");
        assert_eq!(parsed.joint_count_per_actor, 17);
        assert_eq!(parsed.frames.len(), 4);

        for frame in &parsed.frames {
            assert_eq!(frame.actors.len(), 2);
            assert_eq!(frame.actors[0].archetype, Skl2Archetype::Humanoid);
            assert_eq!(frame.actors[1].archetype, Skl2Archetype::Fauna);
            for actor in &frame.actors {
                assert_eq!(actor.joints.len(), 17);
                assert_eq!(actor.bone_edges.len(), 16);
                for (i, j) in actor.joints.iter().enumerate() {
                    assert_eq!(j.joint_index as usize, i);
                    if let Some(p) = j.parent_index {
                        assert!((p as usize) < i);
                    }
                    // Verify PgaMotor3D unit rotor norm & Plucker orthogonality
                    let r = j.world_motor.rotor;
                    let d = j.world_motor.dual;
                    let r_norm_sq = r[0] * r[0] + r[1] * r[1] + r[2] * r[2] + r[3] * r[3];
                    assert!((r_norm_sq - 1.0).abs() < 1.0e-4);
                    let rd_dot = r[0] * d[0] + r[1] * d[1] + r[2] * d[2] + r[3] * d[3];
                    assert!(rd_dot.abs() < 1.0e-4);
                    for axis in 0..3 {
                        assert!((j.world_motor.translation[axis] - j.world_position[axis]).abs() < 1.0e-4);
                    }
                    assert!(j.in_frustum, "joint {} must project into 640x360 frame", j.joint_name);
                    assert!(j.screen_xy_px[0] >= 0.0 && j.screen_xy_px[0] <= 640.0);
                    assert!(j.screen_xy_px[1] >= 0.0 && j.screen_xy_px[1] <= 360.0);
                }
            }
        }
        // Verify articulation animates across frames (frame 0 vs frame 3 hand joint moved)
        let f0_hand = parsed.frames[0].actors[0].joints[7].world_position;
        let f3_hand = parsed.frames[3].actors[0].joints[7].world_position;
        let disp = dot3(sub3(f3_hand, f0_hand), sub3(f3_hand, f0_hand)).sqrt();
        assert!(disp > 0.01, "expected animated joint motion across frames, got {disp}");

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_2d_storyboard_png_contact_sheet_valid_chunks_borders_and_aspect_framing() {
        let tmp = unique_tmp_dir("contact_sheet");
        let cfg = PrevisRenderConfig {
            width: 320,
            height: 180,
            ..PrevisRenderConfig::default()
        };

        let make_shot = |id: &str, cx: f32| ShotListEntry {
            shot_id: id.to_string(),
            scene_id: "scene_01".to_string(),
            beat_id: "beat_01".to_string(),
            scale: ShotScale::WideEstablishing,
            camera_rig: CameraRigSpec {
                focal_length_mm: 35.0,
                sensor_width_mm: 36.0,
                f_stop: 2.8,
                position: [cx, 1.6, -3.4],
                look_at: [0.0, 1.0, 0.5],
                rig_type: CameraRigType::Dolly,
            },
            stage_axis: None,
            is_neutral_bridge_shot: false,
            start_flicks: 0,
            duration_flicks: FLICKS_PER_SECOND * 2,
            callouts: Vec::new(),
            fork_point: None,
            recipe_digest_blake3: "feedface".repeat(8),
        };

        let s1 = make_shot("shot_001", -1.2);
        let s2 = make_shot("shot_002", 0.0);
        let s3 = make_shot("shot_003", 1.2);
        let s4 = make_shot("shot_004", 0.5);

        let r1 = render_shot_entry_previs_aov6(&s1, None, None, None, false, &cfg).unwrap();
        let r2 = render_shot_entry_previs_aov6(&s2, Some(&s1), None, None, false, &cfg).unwrap();
        let r3 = render_shot_entry_previs_aov6(&s3, Some(&s2), None, None, true, &cfg).unwrap();
        let r4 = render_shot_entry_previs_aov6(&s4, Some(&s3), None, None, false, &cfg).unwrap();

        let previews = vec![
            StoryboardShotPreview {
                shot_id: s1.shot_id.clone(),
                scene_id: s1.scene_id.clone(),
                width: r1.width,
                height: r1.height,
                pixels: &r1.pixels,
                aspect_ratio: 16.0 / 9.0,
                sanctuary_tainted: false,
            },
            StoryboardShotPreview {
                shot_id: s2.shot_id.clone(),
                scene_id: s2.scene_id.clone(),
                width: r2.width,
                height: r2.height,
                pixels: &r2.pixels,
                aspect_ratio: 2.39,
                sanctuary_tainted: false,
            },
            StoryboardShotPreview {
                shot_id: s3.shot_id.clone(),
                scene_id: s3.scene_id.clone(),
                width: r3.width,
                height: r3.height,
                pixels: &r3.pixels,
                aspect_ratio: 16.0 / 9.0,
                sanctuary_tainted: true,
            },
            StoryboardShotPreview {
                shot_id: s4.shot_id.clone(),
                scene_id: s4.scene_id.clone(),
                width: r4.width,
                height: r4.height,
                pixels: &r4.pixels,
                aspect_ratio: 9.0 / 16.0,
                sanctuary_tainted: false,
            },
        ];

        let out_path = tmp.join(STORYBOARD_CONTACT_SHEET_FILENAME);
        let sheet = write_storyboard_contact_sheet_png(
            &previews,
            &ContactSheetConfig {
                columns: 2,
                ..ContactSheetConfig::default()
            },
            &out_path,
        )
        .expect("write storyboard_contact_sheet.png");

        let disk_bytes = fs::read(&out_path).expect("read PNG contact sheet");
        assert_eq!(&disk_bytes[0..8], &PNG_SIGNATURE);
        let (pw, ph, chunks) = inspect_png_chunks(&disk_bytes).expect("valid PNG chunks & CRCs");
        assert_eq!((pw, ph), (sheet.width, sheet.height));
        assert_eq!(chunks.first(), Some(b"IHDR"));
        assert!(chunks.contains(b"IDAT"));
        assert_eq!(chunks.last(), Some(b"IEND"));
        assert_eq!(sheet.panel_count, 4);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_missing_asset_10d_bootstrap_creates_valid_sealed_holo_v2_containers() {
        let tmp = unique_tmp_dir("bootstrap_10d");
        let fountain = "\
INT. TURBINE BAY - DUSK

ENGINEER
Check the steam manifold pressure.
";
        let mut scenes = parse_fountain_scenes(fountain);
        scenes[0].custom_vibe_blocking = "\
wardrobe::engineer/SafetyVest
prop::SteamManifoldValve
vfx::CondensatePlume
"
        .to_string();

        let cube = BreakdownScheduleCube::from_scenes("did:q42:story:turbine", &scenes);
        let (boot, post_gap) =
            scan_and_bootstrap_missing_10d(&cube, &tmp).expect("bootstrap missing .10d assets");

        assert!(boot.bootstrapped_count >= 5);
        assert!(
            post_gap
                .missing_assets
                .iter()
                .all(|m| m.extension != AssetExtension::TenD),
            "every missing .10d asset must be created on disk"
        );

        let mut verified_character_skl2 = false;
        for receipt in &boot.bootstrapped_assets {
            let bytes = fs::read(&receipt.disk_path).expect("read bootstrapped .10d");
            assert_eq!(&bytes[0..4], b"10d\0");
            check_whole_file_crc32c(&bytes).expect("valid CRC-32C seal");
            let loaded = decode_load_10d_with_emf(&bytes, false, None).expect("decode_load_10d");
            assert!(!loaded.governance_refused);
            assert!(loaded.holo_segment_count >= 1);
            let holo_meta = inspect_10d_holo_metadata(&bytes)
                .expect("inspect HOLO")
                .expect("HOLO 0x0306 must be present");
            assert!(holo_meta.holo_segment_count >= 1);
            assert_eq!(holo_meta.max_raymarch_steps, 32);

            if receipt.category == AssetCategory::CharacterRig {
                let skl2 = read_skl2_section(&bytes).expect("character .10d carries SKL2 rig");
                assert_eq!(skl2.joints.len(), 17);
                assert!(receipt.has_skl2);
                verified_character_skl2 = true;
            }
        }
        assert!(verified_character_skl2);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_inspect_png_chunks_verifies_stored_deflate_and_adler32_fail_closed() {
        // 160x120 RGBA8 = 120 * 641 = 76,920 bytes -> spans 2 stored DEFLATE blocks (> 65,535)
        let rgba = vec![0x7Au8; 160 * 120 * 4];
        let png = encode_rgba8_png(160, 120, &rgba).expect("encode multi-block PNG");
        let (w, h, chunks) = inspect_png_chunks(&png).expect("multi-block stored DEFLATE passes");
        assert_eq!((w, h), (160, 120));
        assert_eq!(chunks, vec![*b"IHDR", *b"IDAT", *b"IEND"]);

        // Locate IDAT chunk (starts after 8B signature + 25B IHDR chunk = offset 33)
        let idat_offset = 33usize;
        let idat_len = u32::from_be_bytes([
            png[idat_offset],
            png[idat_offset + 1],
            png[idat_offset + 2],
            png[idat_offset + 3],
        ]) as usize;
        assert_eq!(&png[idat_offset + 4..idat_offset + 8], b"IDAT");

        // Helper to rebuild IDAT chunk CRC after mutating payload inside zlib stream
        let rebuild_idat_with = |zlib: &[u8]| -> Vec<u8> {
            let mut mutated = Vec::with_capacity(png.len());
            mutated.extend_from_slice(&png[..idat_offset]);
            push_png_chunk(&mut mutated, *b"IDAT", zlib).unwrap();
            push_png_chunk(&mut mutated, *b"IEND", &[]).unwrap();
            mutated
        };

        // 1. Corrupt trailing Adler-32 even with valid chunk CRC -> must fail closed
        let mut bad_adler_zlib = png[idat_offset + 8..idat_offset + 8 + idat_len].to_vec();
        let last_idx = bad_adler_zlib.len() - 1;
        bad_adler_zlib[last_idx] ^= 0x01;
        let err_adler = inspect_png_chunks(&rebuild_idat_with(&bad_adler_zlib))
            .expect_err("corrupt Adler-32 must fail closed");
        assert!(err_adler.contains("Adler-32"));

        // 2. Corrupt stored DEFLATE NLEN complement even with valid chunk CRC -> must fail closed
        let mut bad_nlen_zlib = png[idat_offset + 8..idat_offset + 8 + idat_len].to_vec();
        bad_nlen_zlib[5] ^= 0xFF;
        let err_nlen = inspect_png_chunks(&rebuild_idat_with(&bad_nlen_zlib))
            .expect_err("corrupt DEFLATE LEN/NLEN must fail closed");
        assert!(err_nlen.contains("LEN/NLEN"));
    }
}
