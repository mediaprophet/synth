// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::spatial_math::camera::extract_frustum_planes;
use etalon_render::studio_story::studio_previs::{
    encode_openexr2_aov6_guides, octa_decode_unit_normal, PrevisPixelGuide64,
};
use std::collections::BTreeSet;

use crate::story::breakdown_cube::CameraRigSpec;

use super::math::{add3, mul_mat4_vec4, normalize3, scale3};
use super::raster_10d_mesh::rasterize_10d_instance;
use super::raster_ellipsoid::rasterize_ellipsoid;
use super::raster_helpers::{
    build_camera_basis, compute_motion_uv, shade_sky_background, RasterTarget,
};
use super::types::{
    Aov6HistogramSummary, PrevisRenderConfig, StageAssetInstance, StageEllipsoidPrimitive,
    StagePrevisRenderOutput,
};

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
    let mut ellipsoids_drawn = 0usize;

    {
        let mut rt = RasterTarget {
            w,
            h,
            w_f,
            h_f,
            cam: &cam,
            prev_cam: &prev_cam,
            frustum_planes: &frustum_planes,
            config,
            depth_buf: &mut depth_buf,
            pixels: &mut pixels,
            pixels_covered: &mut pixels_covered,
        };

        for inst in instances {
            rasterize_10d_instance(
                inst,
                &mut rt,
                &mut triangles_submitted,
                &mut triangles_clipped_and_drawn,
            )?;
        }

        for ell in ellipsoids {
            if rasterize_ellipsoid(ell, &mut rt) {
                ellipsoids_drawn += 1;
            }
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
