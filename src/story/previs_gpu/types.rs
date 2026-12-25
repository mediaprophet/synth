// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::spatial_math::pga::Motor as EtalonPgaMotor;
use etalon_render::studio_story::studio_previs::PrevisPixelGuide64;

use super::math::normalize3;

pub const SKL2_GUIDE_JOINT_COUNT: usize = 17;
pub const STORYBOARD_CONTACT_SHEET_FILENAME: &str = "storyboard_contact_sheet.png";
pub const GUIDE_POSE_SKL2_FILENAME: &str = "guide_pose_skl2.json";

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
