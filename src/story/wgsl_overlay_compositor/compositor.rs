// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::color_science::linear_bt2020_to_bt709_soft_clip;
use super::pass_callouts_safe::{
    apply_tonemap_and_transfer_pass, composite_callout_boxes_pass, composite_safe_zones_pass,
};
use super::pass_charts::composite_chart_series_pass;
use super::types::{
    CalloutBoxOverlay, ChartOverlayKind, ChartSeriesOverlay, OverlayCompositeMetrics, OverlaySpec,
    SafeZoneOverlaySpec,
};

/// Deterministic CPU reference compositor mirroring `OVERLAY_CHART_HDR_CMYK_WGSL`.
/// Composites vector charts (`VEC-07`/`VEC-22`), WCAG-AAA callouts (`VEC-24`), and SMPTE safe zones
/// onto a linear RGBA float frame buffer and returns the composited frame.
pub fn composite_overlays_rgba_f32(
    width: u32,
    height: u32,
    base_rgba: &[[f32; 4]],
    spec: &OverlaySpec,
) -> Result<Vec<[f32; 4]>, String> {
    let mut out = base_rgba.to_vec();
    let _ = composite_overlays_rgba_f32_in_place(width, height, &mut out, spec)?;
    Ok(out)
}

/// In-place variant of [`composite_overlays_rgba_f32`] returning contrast and coverage metrics.
pub fn composite_overlays_rgba_f32_in_place(
    width: u32,
    height: u32,
    frame_rgba: &mut [[f32; 4]],
    spec: &OverlaySpec,
) -> Result<OverlayCompositeMetrics, String> {
    if width == 0 || height == 0 {
        return Err("overlay compositor dimensions must be non-zero".to_string());
    }
    let w = width as usize;
    let h = height as usize;
    let expected = w
        .checked_mul(h)
        .ok_or_else(|| "overlay compositor pixel count overflow".to_string())?;
    if frame_rgba.len() != expected {
        return Err(format!(
            "overlay compositor buffer mismatch: expected {expected} pixels, got {}",
            frame_rgba.len()
        ));
    }

    let original = frame_rgba.to_vec();
    let halo_w = spec.halo_width_px.clamp(0.5, 6.0);
    let min_target_cr = f64::from(spec.halo_contrast_min.max(7.0));
    let mut min_cr_seen = f64::INFINITY;

    if spec.input_is_bt2020 {
        for px in frame_rgba.iter_mut() {
            let mapped = linear_bt2020_to_bt709_soft_clip([px[0], px[1], px[2]]);
            px[0] = mapped[0];
            px[1] = mapped[1];
            px[2] = mapped[2];
        }
    }

    // 1. Chart Series Overlays (Bar + Line + Confidence Backdrop + WCAG-AAA Halo)
    composite_chart_series_pass(
        w,
        h,
        frame_rgba,
        &spec.charts,
        halo_w,
        min_target_cr,
        &mut min_cr_seen,
    );

    // 2. Callout Box Overlays (Leader Line + Rounded SDF + WCAG-AAA Halo + 5x7 Typography)
    composite_callout_boxes_pass(
        w,
        h,
        frame_rgba,
        &spec.callouts,
        halo_w,
        min_target_cr,
        &mut min_cr_seen,
    );

    // 3. SMPTE Action-Safe & Title-Safe Reticles
    composite_safe_zones_pass(
        w,
        h,
        frame_rgba,
        &spec.safe_zone,
        halo_w,
        min_target_cr,
        &mut min_cr_seen,
    );

    // 4. Tonemap & Display/HDR Transfer Encoding
    apply_tonemap_and_transfer_pass(frame_rgba, spec);

    let pixels_modified = frame_rgba
        .iter()
        .zip(original.iter())
        .filter(|(a, b)| {
            (a[0] - b[0]).abs() > 1.0e-5
                || (a[1] - b[1]).abs() > 1.0e-5
                || (a[2] - b[2]).abs() > 1.0e-5
                || (a[3] - b[3]).abs() > 1.0e-5
        })
        .count();

    let effective_min_cr = if min_cr_seen.is_finite() {
        min_cr_seen
    } else {
        min_target_cr
    };

    Ok(OverlayCompositeMetrics {
        pixels_total: expected,
        pixels_modified,
        min_wcag_contrast_ratio: effective_min_cr,
        wcag_aaa_compliant: effective_min_cr >= 7.0,
    })
}

/// Deterministic diagnostic/fallback 2.5D scene panel renderer used ONLY when external decoded
/// OpenEXR artwork is absent (for example, standalone unit tests or script-only booklet proofs).
///
/// Production `assembler.rs` ingests real decoded OpenEXR 2.0 frames (`renders/<shot_id>/*.exr`
/// or `previs/guides/*_aov6.exr`) and passes them directly as [`crate::story::epub_and_pdfx4::PdfX4PanelArtwork`].
pub fn render_scene_panel_rgba_f32(
    width: u32,
    height: u32,
    scene_index: usize,
    heading: &str,
    speaker: Option<&str>,
    dialogue: Option<&str>,
    chart_values: &[f32],
) -> Vec<[f32; 4]> {
    let w = width.max(32) as usize;
    let h = height.max(32) as usize;
    let mut buf = Vec::with_capacity(w * h);
    let hue_shift = ((scene_index % 5) as f32) * 0.09;

    // 1. Atmospheric sky gradient + volumetric sun disk + layered terrain ridge shading
    let sun_uv = [0.22 + 0.14 * ((scene_index % 4) as f32), 0.28];
    for py in 0..h {
        let v = (py as f32 + 0.5) / (h as f32);
        for px in 0..w {
            let u = (px as f32 + 0.5) / (w as f32);
            let ridge_far = 0.56 + 0.07 * (u * 5.2 + scene_index as f32 * 0.9).sin();
            let ridge_near =
                0.70 + 0.05 * (u * 9.5 - scene_index as f32 * 1.3).cos() + 0.025 * (u * 19.0).sin();

            let rgb = if v < ridge_far {
                let sky_t = (v / ridge_far).clamp(0.0, 1.0);
                let zenith = [0.05 + hue_shift * 0.4, 0.12 + hue_shift * 0.2, 0.30];
                let horizon = [0.42 + hue_shift * 0.5, 0.36, 0.28];
                let dx = u - sun_uv[0];
                let dy = (v - sun_uv[1]) * ((h as f32) / (w as f32));
                let sun_d = (dx * dx + dy * dy).sqrt();
                let glow = (-sun_d * 8.5).exp() * 0.45;
                [
                    zenith[0] * (1.0 - sky_t) + horizon[0] * sky_t + glow * 1.15,
                    zenith[1] * (1.0 - sky_t) + horizon[1] * sky_t + glow * 0.95,
                    zenith[2] * (1.0 - sky_t) + horizon[2] * sky_t + glow * 0.65,
                ]
            } else if v < ridge_near {
                let slope = 0.07 * 5.2 * (u * 5.2 + scene_index as f32 * 0.9).cos();
                let shade = (0.55 - slope * 0.45).clamp(0.20, 0.95);
                [0.09 * shade + hue_shift * 0.15, 0.18 * shade, 0.22 * shade]
            } else {
                let water_wave = 0.5 + 0.5 * ((u * 26.0 + v * 40.0).sin());
                let depth_t = ((v - ridge_near) / (1.0 - ridge_near).max(0.05)).clamp(0.0, 1.0);
                [
                    0.04 + 0.04 * water_wave * (1.0 - depth_t),
                    0.15 + 0.08 * (1.0 - depth_t) + hue_shift * 0.1,
                    0.20 + 0.06 * water_wave,
                ]
            };
            buf.push([rgb[0], rgb[1], rgb[2], 1.0]);
        }
    }

    let values = if chart_values.is_empty() {
        vec![
            0.35 + 0.10 * ((scene_index % 3) as f32),
            0.62,
            0.48 + 0.08 * ((scene_index % 4) as f32),
            0.84,
            0.71,
        ]
    } else {
        chart_values.to_vec()
    };

    let body_line = match (speaker, dialogue) {
        (Some(s), Some(d)) => format!("{s}: {d}"),
        (None, Some(d)) => d.to_string(),
        (Some(s), None) => s.to_string(),
        (None, None) => format!("SCENE {}", scene_index + 1),
    };

    let spec = OverlaySpec {
        charts: vec![ChartSeriesOverlay {
            id: format!("scene_{scene_index}_chart"),
            kind: ChartOverlayKind::BarAndLine,
            bounds_uv: [0.06, 0.54, 0.46, 0.89],
            values,
            ..ChartSeriesOverlay::default()
        }],
        callouts: vec![CalloutBoxOverlay {
            id: format!("scene_{scene_index}_callout"),
            title: heading.chars().take(22).collect(),
            body: body_line.chars().take(24).collect(),
            box_uv: [0.49, 0.11, 0.93, 0.44],
            anchor_uv: Some([0.36, 0.62]),
            ..CalloutBoxOverlay::default()
        }],
        safe_zone: SafeZoneOverlaySpec::default(),
        ..OverlaySpec::default()
    };

    composite_overlays_rgba_f32(w as u32, h as u32, &buf, &spec)
        .expect("diagnostic fallback panel compositor dimensions verified")
}
