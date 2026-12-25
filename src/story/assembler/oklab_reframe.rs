// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::studio_story::studio_previs::DecodedOpenExrImage;
use etalon_render::studio_story::studio_vfx_grade::{
    compute_oklab_shot_stats, compute_vertical_9x16_salience_crop, linear_srgb_to_oklab,
    oklab_to_linear_srgb, OklabShotStats,
};

pub(super) fn mean_rgb_frames(frames: &[Vec<[f32; 4]>]) -> [f32; 3] {
    let total_px: usize = frames.iter().map(Vec::len).sum();
    if total_px == 0 {
        return [0.0, 0.0, 0.0];
    }
    let mut sum = [0.0f64; 3];
    for f in frames {
        for p in f {
            sum[0] += f64::from(p[0]);
            sum[1] += f64::from(p[1]);
            sum[2] += f64::from(p[2]);
        }
    }
    let inv = 1.0 / (total_px as f64);
    [
        (sum[0] * inv) as f32,
        (sum[1] * inv) as f32,
        (sum[2] * inv) as f32,
    ]
}

pub(super) fn compute_oklab_shot_stats_over_images(images: &[DecodedOpenExrImage]) -> OklabShotStats {
    if images.len() == 1 {
        return compute_oklab_shot_stats(&images[0].rgba);
    }
    let total_px: usize = images.iter().map(|img| img.rgba.len()).sum();
    if total_px == 0 {
        return compute_oklab_shot_stats(&[]);
    }
    let mut labs = Vec::with_capacity(total_px);
    let mut sum = [0.0f64; 3];
    for img in images {
        for px in &img.rgba {
            let lab = linear_srgb_to_oklab([px[0], px[1], px[2]]);
            sum[0] += f64::from(lab[0]);
            sum[1] += f64::from(lab[1]);
            sum[2] += f64::from(lab[2]);
            labs.push(lab);
        }
    }
    let inv = 1.0 / (total_px as f64);
    let mean = [
        (sum[0] * inv) as f32,
        (sum[1] * inv) as f32,
        (sum[2] * inv) as f32,
    ];
    let mut var = [0.0f64; 3];
    for lab in &labs {
        for c in 0..3 {
            let d = f64::from(lab[c] - mean[c]);
            var[c] += d * d;
        }
    }
    OklabShotStats {
        mean_lab: mean,
        std_lab: [
            ((var[0] * inv) as f32).sqrt().max(1.0e-4),
            ((var[1] * inv) as f32).sqrt().max(1.0e-4),
            ((var[2] * inv) as f32).sqrt().max(1.0e-4),
        ],
    }
}

pub(super) fn harmonize_frame_with_shot_stats(
    frame: &[[f32; 4]],
    src_stats: &OklabShotStats,
    reference_stats: &OklabShotStats,
    strength: f32,
) -> Vec<[f32; 4]> {
    let blend = strength.clamp(0.0, 1.0);
    let mut out = Vec::with_capacity(frame.len());
    for px in frame {
        let lab = linear_srgb_to_oklab([px[0], px[1], px[2]]);
        let mut matched = [0.0f32; 3];
        for c in 0..3 {
            let norm = (lab[c] - src_stats.mean_lab[c]) / src_stats.std_lab[c].max(1.0e-4);
            let target = norm * reference_stats.std_lab[c] + reference_stats.mean_lab[c];
            matched[c] = lab[c] + (target - lab[c]) * blend;
        }
        let rgb = oklab_to_linear_srgb(matched);
        out.push([rgb[0], rgb[1], rgb[2], px[3]]);
    }
    out
}

pub(super) fn reframe_vertical_9x16(
    master_w: usize,
    master_h: usize,
    frame: &[[f32; 4]],
    depth_z: Option<&[f32]>,
    fps: u32,
) -> (u32, u32, Vec<[f32; 4]>, Option<Vec<f32>>) {
    let mut weighted_x = 0.0f64;
    let mut weight_sum = 0.0f64;
    for y in 0..master_h {
        for x in 0..master_w {
            let px = frame[y * master_w + x];
            let luma = (0.2126 * px[0].max(0.0)
                + 0.7152 * px[1].max(0.0)
                + 0.0722 * px[2].max(0.0)) as f64;
            let u = ((x as f64) + 0.5) / (master_w as f64);
            weighted_x += luma * u;
            weight_sum += luma;
        }
    }
    let salience_x = if weight_sum > 1.0e-6 {
        (weighted_x / weight_sum) as f32
    } else {
        0.5
    };
    let (_, _, bounds) = compute_vertical_9x16_salience_crop(
        0.5,
        0.0,
        salience_x,
        1.0 / (fps.max(1) as f32),
        8.0,
        (master_w as f32) / (master_h.max(1) as f32),
    );

    let vh = (master_h as u32).max(16);
    let vw = (((vh as f32) * (9.0 / 16.0)).round() as u32).max(16);
    let vw_u = vw as usize;
    let vh_u = vh as usize;
    let u0 = bounds[0].clamp(0.0, 1.0);
    let u_span = (bounds[1] - bounds[0]).max(1.0e-3);

    let mut out_rgba = Vec::with_capacity(vw_u * vh_u);
    let mut out_depth = depth_z.map(|_| Vec::with_capacity(vw_u * vh_u));

    for dy in 0..vh_u {
        let src_v = ((dy as f32) + 0.5) / (vh_u as f32);
        let fy = (src_v * (master_h as f32) - 0.5).clamp(0.0, (master_h - 1) as f32);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(master_h - 1);
        let ty = fy - (y0 as f32);
        for dx in 0..vw_u {
            let src_u = (u0 + (((dx as f32) + 0.5) / (vw_u as f32)) * u_span).clamp(0.0, 1.0);
            let fx = (src_u * (master_w as f32) - 0.5).clamp(0.0, (master_w - 1) as f32);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(master_w - 1);
            let tx = fx - (x0 as f32);

            let p00 = frame[y0 * master_w + x0];
            let p10 = frame[y0 * master_w + x1];
            let p01 = frame[y1 * master_w + x0];
            let p11 = frame[y1 * master_w + x1];
            let mut px = [0.0f32; 4];
            for c in 0..4 {
                let top = p00[c] + (p10[c] - p00[c]) * tx;
                let bot = p01[c] + (p11[c] - p01[c]) * tx;
                px[c] = top + (bot - top) * ty;
            }
            out_rgba.push(px);

            if let (Some(dz_in), Some(dz_out)) = (depth_z, out_depth.as_mut()) {
                let d00 = dz_in[y0 * master_w + x0];
                let d10 = dz_in[y0 * master_w + x1];
                let d01 = dz_in[y1 * master_w + x0];
                let d11 = dz_in[y1 * master_w + x1];
                let top = d00 + (d10 - d00) * tx;
                let bot = d01 + (d11 - d01) * tx;
                dz_out.push(top + (bot - top) * ty);
            }
        }
    }

    (vw, vh, out_rgba, out_depth)
}
