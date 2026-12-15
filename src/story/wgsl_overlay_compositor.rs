//! WGSL Vector Chart / Callout / Safe-Zone Overlay Compositor, HDR10 PQ/HLG & BT.2020->BT.709
//! Gamut Mapper, and Calibrated UCR/GCR CMYK8 (`TAC <= 300%`) Raster Converter (`WP-R9-04`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::studio_story::studio_vfx_grade::{
    linear_srgb_to_oklab, oklab_to_linear_srgb,
};
use serde::{Deserialize, Serialize};

/// Canonical WGSL shader source (`STD-ETALON-WESL-SOTA-2026-12-12` conventions:
/// 16/64-byte aligned `vec4` uniforms/storage, `ANVIL_HW_PROFILE` `H5..H0` overrides,
/// `+1`-padded `8x8` workgroup shared memory tile, branchless `select`/`fma`/`smoothstep`,
/// `fwidth` analytical AA in fragment pass, 3-vertex fullscreen triangle, Oklab/AgX/ACES/PBR-Neutral,
/// IGN dithering, ST 2084 PQ + BT.2100 HLG, BT.2020->BT.709 soft-clip, and UCR/GCR CMYK `TAC <= 300%`).
pub const OVERLAY_CHART_HDR_CMYK_WGSL: &str = r#"// Etalon / Synth Overlay Compositor: Vector Charts + WCAG-AAA Callouts + HDR10 PQ/HLG + CMYK TAC<=300%
// Standard: STD-ETALON-WESL-SOTA-2026-12-12
// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

override ANVIL_HW_PROFILE: u32 = 3u;
override ENABLE_HDR10_OUTPUT: u32 = 1u;
override ENABLE_CMYK_TAC_CLAMP: u32 = 1u;

const OV_PI: f32 = 3.14159265359;
const OV_TAU: f32 = 6.28318530718;

const OV_OUTPUT_LINEAR: u32 = 0u;
const OV_OUTPUT_SRGB: u32 = 1u;
const OV_OUTPUT_PQ_ST2084: u32 = 2u;
const OV_OUTPUT_HLG_BT2100: u32 = 3u;
const OV_OUTPUT_CMYK_TAC300: u32 = 4u;

const OV_TONEMAP_BYPASS: u32 = 0u;
const OV_TONEMAP_AGX: u32 = 1u;
const OV_TONEMAP_ACES: u32 = 2u;
const OV_TONEMAP_PBR_NEUTRAL: u32 = 3u;

const OV_FLAG_INPUT_IS_BT2020: u32 = 1u;
const OV_FLAG_SHOW_SAFE_ZONES: u32 = 2u;
const OV_FLAG_ENABLE_DITHER: u32 = 4u;
const OV_FLAG_WCAG_AAA_HALO: u32 = 8u;

// 160-byte (10 x vec4) 16-byte-aligned uniform block; zero unpadded vec3 traps.
struct OverlayCompositorUniforms {
    // x: bar_count, y: callout_count, z: output_mode (0..4), w: tonemap_curve (0..3)
    counts_modes: vec4<u32>,
    // x: flags, y: frame_index, z: reserved, w: reserved
    flags_frame: vec4<u32>,
    // xy: viewport width/height (px), zw: reciprocal width/height (1/px)
    viewport_px_inv: vec4<f32>,
    // x: hdr_reference_white_nits, y: hdr_peak_nits, z: max_cmyk_tac (e.g. 3.0), w: dither_strength
    hdr_cmyk_dither: vec4<f32>,
    // x: action_safe_margin, y: title_safe_margin, z: halo_contrast_min (7.0), w: halo_radius_px
    safe_zone_halo: vec4<f32>,
    // xy: chart_bounds_min_uv, zw: chart_bounds_max_uv
    chart_bounds_uv: vec4<f32>,
    // rgba linear stroke color for chart trendline and safe-zone reticles
    chart_stroke_rgba: vec4<f32>,
    // rgba linear fill color for chart bars
    chart_fill_rgba: vec4<f32>,
    // rgba linear safe-zone reticle color
    safe_zone_rgba: vec4<f32>,
    // x: exposure_scale, y: gcr_strength (0.85), z: soft_clip_knee, w: stroke_width_px
    grade_gcr_params: vec4<f32>,
};

// 32-byte (2 x vec4) 16-byte-aligned chart sample descriptor (VEC-07 / VEC-22)
struct OverlayChartBar {
    // x: x_center_uv, y: half_width_uv, z: base_y_uv, w: top_y_uv
    rect_uv: vec4<f32>,
    // rgba linear bar/sample color
    color_rgba: vec4<f32>,
};

// 64-byte (4 x vec4) 16-byte-aligned callout box descriptor (VEC-24)
struct OverlayCalloutBox {
    // xy: box_min_uv, zw: box_max_uv
    box_uv: vec4<f32>,
    // xy: anchor_uv, z: has_anchor (0/1), w: corner_radius_uv
    anchor_corner: vec4<f32>,
    bg_rgba: vec4<f32>,
    border_rgba: vec4<f32>,
};

@group(0) @binding(0) var u_sampler: sampler;
@group(0) @binding(1) var u_src_tex: texture_2d<f32>;
@group(0) @binding(2) var<uniform> u_ov: OverlayCompositorUniforms;
@group(0) @binding(3) var<storage, read> u_bars: array<OverlayChartBar>;
@group(0) @binding(4) var<storage, read> u_callouts: array<OverlayCalloutBox>;
// Compute destination buffer (CMYK8 normalized [C,M,Y,K] or display RGBA float4)
@group(0) @binding(5) var<storage, read_write> cs_out_pixels: array<vec4<f32>>;

// +1-padded 8x8 workgroup tile (9 * 8 = 72 slots) eliminating shared bank conflicts
const OV_TILE_STRIDE: u32 = 9u;
var<workgroup> wg_tile_rgba: array<vec4<f32>, 72>;

struct OverlayVsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn ov_safe_pow_v3(base: vec3<f32>, exponent: vec3<f32>) -> vec3<f32> {
    let pos = max(base, vec3<f32>(0.0));
    let computed = pow(max(pos, vec3<f32>(1.0e-12)), exponent);
    return select(vec3<f32>(0.0), computed, pos > vec3<f32>(0.0));
}

fn ov_linear_to_srgb(c_in: vec3<f32>) -> vec3<f32> {
    let c = max(c_in, vec3<f32>(0.0));
    let lo = c * 12.92;
    let hi = fma(ov_safe_pow_v3(c, vec3<f32>(1.0 / 2.4)), vec3<f32>(1.055), vec3<f32>(-0.055));
    return clamp(select(hi, lo, c <= vec3<f32>(0.0031308)), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn ov_srgb_to_linear(c_in: vec3<f32>) -> vec3<f32> {
    let c = clamp(c_in, vec3<f32>(0.0), vec3<f32>(1.0));
    let lo = c * (1.0 / 12.92);
    let hi = ov_safe_pow_v3((c + vec3<f32>(0.055)) * (1.0 / 1.055), vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

fn ov_linear_srgb_to_oklab(c_in: vec3<f32>) -> vec3<f32> {
    let c = max(c_in, vec3<f32>(0.0));
    let l = pow(max(dot(c, vec3<f32>(0.4122214708, 0.5363325363, 0.0514459929)), 1.0e-12), 1.0 / 3.0);
    let m = pow(max(dot(c, vec3<f32>(0.2119034982, 0.6806995451, 0.1073969566)), 1.0e-12), 1.0 / 3.0);
    let s = pow(max(dot(c, vec3<f32>(0.0883024619, 0.2817188376, 0.6299787005)), 1.0e-12), 1.0 / 3.0);
    let lms = vec3<f32>(l, m, s);
    return vec3<f32>(
        dot(lms, vec3<f32>(0.2104542553, 0.7936177850, -0.0040720468)),
        dot(lms, vec3<f32>(1.9779984951, -2.4285922050, 0.4505937099)),
        dot(lms, vec3<f32>(0.0259040371, 0.7827717662, -0.8086757660))
    );
}

fn ov_oklab_to_linear_srgb(lab: vec3<f32>) -> vec3<f32> {
    let l_ = dot(lab, vec3<f32>(1.0, 0.3963377774, 0.2158037573));
    let m_ = dot(lab, vec3<f32>(1.0, -0.1055613458, -0.0638541728));
    let s_ = dot(lab, vec3<f32>(1.0, -0.0894841775, -1.2914855480));
    let lms = vec3<f32>(l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    return max(
        vec3<f32>(
            dot(lms, vec3<f32>(4.0767416621, -3.3077115913, 0.2309699292)),
            dot(lms, vec3<f32>(-1.2684380046, 2.6097574011, -0.3413193965)),
            dot(lms, vec3<f32>(-0.0041960863, -0.7034186147, 1.7076147010))
        ),
        vec3<f32>(0.0)
    );
}

fn ov_oklab_mix_linear(a: vec3<f32>, b: vec3<f32>, t: f32) -> vec3<f32> {
    return ov_oklab_to_linear_srgb(mix(ov_linear_srgb_to_oklab(a), ov_linear_srgb_to_oklab(b), clamp(t, 0.0, 1.0)));
}

// SMPTE ST 2084 PQ OETF / EOTF
fn ov_linear_to_pq_st2084(l_norm_in: vec3<f32>) -> vec3<f32> {
    let l_norm = clamp(l_norm_in, vec3<f32>(0.0), vec3<f32>(1.0));
    let ym1 = ov_safe_pow_v3(l_norm, vec3<f32>(0.1593017578125));
    let num = fma(vec3<f32>(18.8515625), ym1, vec3<f32>(0.8359375));
    let den = fma(vec3<f32>(18.6875), ym1, vec3<f32>(1.0));
    let pq = ov_safe_pow_v3(num / max(den, vec3<f32>(1.0e-7)), vec3<f32>(78.84375));
    return select(vec3<f32>(0.0), clamp(pq, vec3<f32>(0.0), vec3<f32>(1.0)), l_norm > vec3<f32>(0.0));
}

fn ov_pq_st2084_to_linear(pq_in: vec3<f32>) -> vec3<f32> {
    let n = clamp(pq_in, vec3<f32>(0.0), vec3<f32>(1.0));
    let p = ov_safe_pow_v3(n, vec3<f32>(1.0 / 78.84375));
    let num = max(p - vec3<f32>(0.8359375), vec3<f32>(0.0));
    let den = max(vec3<f32>(18.8515625) - vec3<f32>(18.6875) * p, vec3<f32>(1.0e-7));
    let lin = ov_safe_pow_v3(num / den, vec3<f32>(1.0 / 0.1593017578125));
    return select(vec3<f32>(0.0), clamp(lin, vec3<f32>(0.0), vec3<f32>(1.0)), num > vec3<f32>(0.0));
}

// ITU-R BT.2100 Hybrid Log-Gamma (HLG) OETF
fn ov_linear_to_hlg_bt2100(e_in: vec3<f32>) -> vec3<f32> {
    let e = clamp(e_in, vec3<f32>(0.0), vec3<f32>(1.0));
    let lo = sqrt(3.0 * e);
    let hi = fma(vec3<f32>(0.17883277), log(max(fma(vec3<f32>(12.0), e, vec3<f32>(-0.28466892)), vec3<f32>(1.0e-6))), vec3<f32>(0.55991073));
    return clamp(select(hi, lo, e <= vec3<f32>(1.0 / 12.0)), vec3<f32>(0.0), vec3<f32>(1.0));
}

// BT.2020 linear -> BT.709 / sRGB linear with constant-luminance soft-clip gamut compression
fn ov_bt2020_to_bt709_soft_clip(rec2020_in: vec3<f32>, knee: f32) -> vec3<f32> {
    let c20 = max(rec2020_in, vec3<f32>(0.0));
    let raw709 = vec3<f32>(
        dot(c20, vec3<f32>(1.6604910, -0.5876411, -0.0728499)),
        dot(c20, vec3<f32>(-0.1245505, 1.1328999, -0.0083494)),
        dot(c20, vec3<f32>(-0.0181508, -0.1005789, 1.1187297))
    );
    let y_raw = max(dot(raw709, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0);
    let k = clamp(knee, 0.65, 0.98);
    let y_excess = max(y_raw - k, 0.0);
    let y_roll = k + (1.0 - k) * (y_excess / max((1.0 - k) + y_excess, 1.0e-5));
    let y_target = select(y_raw, y_roll, y_raw > k);
    let luma_scale = select(1.0, y_target / max(y_raw, 1.0e-6), y_raw > 1.0e-6);
    let c = raw709 * luma_scale;

    let d = c - vec3<f32>(y_target);
    let s_neg_r = select(1.0, y_target / max(y_target - c.r, 1.0e-6), c.r < 0.0);
    let s_neg_g = select(1.0, y_target / max(y_target - c.g, 1.0e-6), c.g < 0.0);
    let s_neg_b = select(1.0, y_target / max(y_target - c.b, 1.0e-6), c.b < 0.0);
    let s_pos_r = select(1.0, (1.0 - y_target) / max(c.r - y_target, 1.0e-6), c.r > 1.0);
    let s_pos_g = select(1.0, (1.0 - y_target) / max(c.g - y_target, 1.0e-6), c.g > 1.0);
    let s_pos_b = select(1.0, (1.0 - y_target) / max(c.b - y_target, 1.0e-6), c.b > 1.0);
    let s_lim = clamp(
        min(min(s_neg_r, min(s_neg_g, s_neg_b)), min(s_pos_r, min(s_pos_g, s_pos_b))),
        0.0,
        1.0
    );
    let excursion = (1.0 / max(s_lim, 1.0e-4)) - 1.0;
    let soft_pull = 1.0 - 0.06 * (1.0 - exp(-excursion * 2.0));
    let eff_s = select(1.0, s_lim * soft_pull, s_lim < 0.9999);
    return clamp(vec3<f32>(y_target) + d * eff_s, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn ov_bt709_to_bt2020(rgb709: vec3<f32>) -> vec3<f32> {
    let c = max(rgb709, vec3<f32>(0.0));
    return max(
        vec3<f32>(
            dot(c, vec3<f32>(0.6274040, 0.3292820, 0.0433136)),
            dot(c, vec3<f32>(0.0690970, 0.9195400, 0.0113612)),
            dot(c, vec3<f32>(0.0163916, 0.0880132, 0.8955950))
        ),
        vec3<f32>(0.0)
    );
}

fn ov_tonemap_agx(c_in: vec3<f32>) -> vec3<f32> {
    let v = max(c_in, vec3<f32>(1.0e-6));
    let agx_in = vec3<f32>(
        dot(v, vec3<f32>(0.84247906, 0.07843360, 0.07922375)),
        dot(v, vec3<f32>(0.04232824, 0.87846864, 0.07916613)),
        dot(v, vec3<f32>(0.04237565, 0.07843360, 0.87914297))
    );
    let ev = clamp((log2(max(agx_in, vec3<f32>(1.0e-6))) + vec3<f32>(12.47393)) * (1.0 / 16.5), vec3<f32>(0.0), vec3<f32>(1.0));
    let x2 = ev * ev;
    let x4 = x2 * x2;
    let curved = clamp(
        fma(vec3<f32>(15.5), x4 * x2,
            fma(vec3<f32>(-40.14), x4 * ev,
            fma(vec3<f32>(31.96), x4,
            fma(vec3<f32>(-6.868), x2 * ev,
            fma(vec3<f32>(0.4298), x2,
            fma(vec3<f32>(0.1191), ev, vec3<f32>(-0.00232))))))),
        vec3<f32>(0.0),
        vec3<f32>(1.0)
    );
    let agx_out = vec3<f32>(
        dot(curved, vec3<f32>(1.19687901, -0.09802088, -0.09902974)),
        dot(curved, vec3<f32>(-0.05289685, 1.15190313, -0.09896118)),
        dot(curved, vec3<f32>(-0.05297164, -0.09804345, 1.15107367))
    );
    return ov_srgb_to_linear(agx_out);
}

fn ov_tonemap_aces_filmic(c_in: vec3<f32>) -> vec3<f32> {
    let v = max(c_in, vec3<f32>(0.0));
    let aces_in = vec3<f32>(
        dot(v, vec3<f32>(0.59719, 0.35458, 0.04823)),
        dot(v, vec3<f32>(0.07600, 0.90834, 0.01566)),
        dot(v, vec3<f32>(0.02840, 0.13383, 0.83777))
    );
    let a = aces_in * (aces_in + vec3<f32>(0.0245786)) - vec3<f32>(0.000090537);
    let b = aces_in * fma(aces_in, vec3<f32>(0.983729), vec3<f32>(0.4329510)) + vec3<f32>(0.238081);
    let rrt = a / max(b, vec3<f32>(1.0e-6));
    let aces_out = vec3<f32>(
        dot(rrt, vec3<f32>(1.60475, -0.53108, -0.07367)),
        dot(rrt, vec3<f32>(-0.10208, 1.10813, -0.00605)),
        dot(rrt, vec3<f32>(-0.00327, -0.07276, 1.07602))
    );
    return clamp(aces_out, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn ov_tonemap_pbr_neutral(c_in: vec3<f32>) -> vec3<f32> {
    let c0 = max(c_in, vec3<f32>(0.0));
    let min_ch = min(c0.r, min(c0.g, c0.b));
    let offset = select(0.04, fma(-6.25 * min_ch, min_ch, min_ch), min_ch < 0.08);
    let color = max(c0 - vec3<f32>(offset), vec3<f32>(0.0));
    let peak = max(color.r, max(color.g, color.b));
    let start_comp = 0.76;
    let d = 1.0 - start_comp;
    let safe_peak = max(peak, start_comp + 1.0e-5);
    let new_peak = 1.0 - (d * d) / (safe_peak + d - start_comp);
    let scaled = color * (new_peak / safe_peak);
    let gray_mix = 1.0 - 1.0 / fma(0.15, safe_peak - new_peak, 1.0);
    return select(mix(scaled, vec3<f32>(new_peak), gray_mix), color, peak < start_comp);
}

fn ov_ign_triangular_dither(pixel_xy: vec2<f32>, frame_idx: u32, strength: f32) -> vec3<f32> {
    let phase = f32(frame_idx & 63u);
    let p = pixel_xy + vec2<f32>(5.588238 * fract(phase * 0.015625) * 64.0);
    let n0 = fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
    let n1 = fract(52.9829189 * fract(dot(p + vec2<f32>(17.0, 31.0), vec2<f32>(0.06711056, 0.00583715))));
    let tri = (n0 + n1 - 1.0) * (max(strength, 0.0) / 255.0);
    return vec3<f32>(tri, -tri * 0.85, tri * 0.92);
}

// Calibrated linear-RGB to UCR/GCR CMYK with TAC <= 300% clamping for PDF/X-4 print panels
fn ov_linear_rgb_to_cmyk_tac300(linear_rgb: vec3<f32>, gcr_strength: f32, max_tac: f32) -> vec4<f32> {
    let gam = ov_safe_pow_v3(clamp(linear_rgb, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
    let c0 = 1.0 - gam.r;
    let m0 = 1.0 - gam.g;
    let y0 = 1.0 - gam.b;
    let k_raw = min(c0, min(m0, y0));
    let gcr = clamp(gcr_strength, 0.0, 1.0);
    let k = clamp(k_raw * gcr, 0.0, 0.95);
    let inv_k = 1.0 / max(1.0 - k, 1.0e-4);
    var cmy = clamp((vec3<f32>(c0, m0, y0) - vec3<f32>(k)) * inv_k, vec3<f32>(0.0), vec3<f32>(1.0));
    let cap = clamp(max_tac, 1.8, 3.0);
    let tac = cmy.x + cmy.y + cmy.z + k;
    let do_clamp = (ENABLE_CMYK_TAC_CLAMP != 0u) && (tac > cap);
    let scale = max(cap - k, 0.0) / max(cmy.x + cmy.y + cmy.z, 1.0e-4);
    cmy = select(cmy, cmy * scale, do_clamp);
    return vec4<f32>(cmy, k);
}

fn ov_wcag_luminance(rgb_lin: vec3<f32>) -> f32 {
    return max(dot(max(rgb_lin, vec3<f32>(0.0)), vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0);
}

fn ov_wcag_halo_color(fg_lin: vec3<f32>) -> vec3<f32> {
    let y_fg = ov_wcag_luminance(fg_lin);
    let dark_ink = vec3<f32>(0.005, 0.007, 0.011);
    let light_ink = vec3<f32>(0.95, 0.96, 0.97);
    let cr_dark = (max(y_fg, 0.007) + 0.05) / (min(y_fg, 0.007) + 0.05);
    let cr_light = (max(y_fg, 0.957) + 0.05) / (min(y_fg, 0.957) + 0.05);
    return select(dark_ink, light_ink, cr_light > cr_dark);
}

fn ov_sd_rounded_rect(p: vec2<f32>, box_min: vec2<f32>, box_max: vec2<f32>, radius: f32) -> f32 {
    let center = 0.5 * (box_min + box_max);
    let half_ext = max(0.5 * (box_max - box_min) - vec2<f32>(radius), vec2<f32>(0.0));
    let q = abs(p - center) - half_ext;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

fn ov_sd_segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1.0e-7), 0.0, 1.0);
    return length(pa - ba * h);
}

fn ov_aa_cov(sd: f32, aa: f32) -> f32 {
    return 1.0 - smoothstep(-0.5 * aa, 0.5 * aa, sd);
}

fn ov_aa_stroke(sd: f32, half_w: f32, aa: f32) -> f32 {
    return 1.0 - smoothstep(-0.5 * aa, 0.5 * aa, abs(sd) - half_w);
}

fn ov_composite_over(dst: vec3<f32>, src: vec3<f32>, alpha: f32) -> vec3<f32> {
    return mix(dst, src, clamp(alpha, 0.0, 1.0));
}

fn ov_evaluate_overlay_pixel(
    uv: vec2<f32>,
    pixel_xy: vec2<f32>,
    aa_uv: f32,
    base_rgba: vec4<f32>
) -> vec4<f32> {
    let flags = u_ov.flags_frame.x;
    let frame_idx = u_ov.flags_frame.y;
    let output_mode = u_ov.counts_modes.z;
    let tonemap_mode = u_ov.counts_modes.w;

    var color_lin = max(base_rgba.rgb, vec3<f32>(0.0));
    if ((flags & OV_FLAG_INPUT_IS_BT2020) != 0u) {
        color_lin = ov_bt2020_to_bt709_soft_clip(color_lin, u_ov.grade_gcr_params.z);
    }

    let halo_enabled = (flags & OV_FLAG_WCAG_AAA_HALO) != 0u;
    let halo_uv = max(u_ov.safe_zone_halo.w * max(u_ov.viewport_px_inv.z, u_ov.viewport_px_inv.w), aa_uv * 2.0);
    let stroke_uv = max(u_ov.grade_gcr_params.w * max(u_ov.viewport_px_inv.z, u_ov.viewport_px_inv.w), aa_uv);

    // 1. Vector Bar & Sparkline Chart Overlays (VEC-07 / VEC-22) with ANVIL tier cap
    let tier_bar_cap = select(16u, 64u, ANVIL_HW_PROFILE >= 2u);
    let bar_count = min(u_ov.counts_modes.x, min(arrayLength(&u_bars), tier_bar_cap));
    for (var i: u32 = 0u; i < bar_count; i = i + 1u) {
        let bar = u_bars[i];
        let b_min = vec2<f32>(bar.rect_uv.x - bar.rect_uv.y, min(bar.rect_uv.z, bar.rect_uv.w));
        let b_max = vec2<f32>(bar.rect_uv.x + bar.rect_uv.y, max(bar.rect_uv.z, bar.rect_uv.w));
        let sd_bar = ov_sd_rounded_rect(uv, b_min, b_max, 0.004);
        let halo_cov = select(0.0, ov_aa_cov(sd_bar - halo_uv, aa_uv), halo_enabled);
        let halo_col = ov_wcag_halo_color(bar.color_rgba.rgb);
        color_lin = ov_composite_over(color_lin, halo_col, halo_cov * 0.85 * bar.color_rgba.a);
        let fill_cov = ov_aa_cov(sd_bar, aa_uv);
        color_lin = ov_composite_over(color_lin, bar.color_rgba.rgb, fill_cov * bar.color_rgba.a);
    }

    // Sparkline connecting consecutive sample centers
    if (bar_count >= 2u) {
        let line_col = u_ov.chart_stroke_rgba.rgb;
        let line_halo = ov_wcag_halo_color(line_col);
        for (var i: u32 = 0u; i + 1u < bar_count; i = i + 1u) {
            let p0 = vec2<f32>(u_bars[i].rect_uv.x, u_bars[i].rect_uv.w);
            let p1 = vec2<f32>(u_bars[i + 1u].rect_uv.x, u_bars[i + 1u].rect_uv.w);
            let d_seg = ov_sd_segment(uv, p0, p1);
            let h_cov = select(0.0, ov_aa_cov(d_seg - (stroke_uv + halo_uv), aa_uv), halo_enabled);
            let s_cov = ov_aa_cov(d_seg - stroke_uv, aa_uv);
            color_lin = ov_composite_over(color_lin, line_halo, h_cov * 0.85 * u_ov.chart_stroke_rgba.a);
            color_lin = ov_composite_over(color_lin, line_col, s_cov * u_ov.chart_stroke_rgba.a);
        }
    }

    // 2. Callout Box Overlays (VEC-24) with WCAG-AAA contrast halo & leader anchor
    let callout_count = min(u_ov.counts_modes.y, min(arrayLength(&u_callouts), 16u));
    for (var j: u32 = 0u; j < callout_count; j = j + 1u) {
        let cbox = u_callouts[j];
        let c_center = 0.5 * (cbox.box_uv.xy + cbox.box_uv.zw);
        if (cbox.anchor_corner.z > 0.5) {
            let sd_lead = ov_sd_segment(uv, c_center, cbox.anchor_corner.xy);
            let lead_halo = select(0.0, ov_aa_cov(sd_lead - (stroke_uv + halo_uv), aa_uv), halo_enabled);
            let lead_cov = ov_aa_cov(sd_lead - stroke_uv, aa_uv);
            let halo_col = ov_wcag_halo_color(cbox.border_rgba.rgb);
            color_lin = ov_composite_over(color_lin, halo_col, lead_halo * 0.85);
            color_lin = ov_composite_over(color_lin, cbox.border_rgba.rgb, lead_cov * cbox.border_rgba.a);
        }
        let sd_box = ov_sd_rounded_rect(uv, cbox.box_uv.xy, cbox.box_uv.zw, max(cbox.anchor_corner.w, 0.005));
        let box_halo = select(0.0, ov_aa_cov(sd_box - halo_uv, aa_uv), halo_enabled);
        let halo_col = ov_wcag_halo_color(cbox.border_rgba.rgb);
        color_lin = ov_composite_over(color_lin, halo_col, box_halo * 0.72);
        let bg_cov = ov_aa_cov(sd_box, aa_uv);
        color_lin = ov_composite_over(color_lin, cbox.bg_rgba.rgb, bg_cov * cbox.bg_rgba.a);
        let rim_cov = ov_aa_stroke(sd_box, stroke_uv * 0.75, aa_uv);
        color_lin = ov_composite_over(color_lin, cbox.border_rgba.rgb, rim_cov * cbox.border_rgba.a);
    }

    // 3. SMPTE Action-Safe & Title-Safe Reticle Overlays
    if ((flags & OV_FLAG_SHOW_SAFE_ZONES) != 0u) {
        let m_act = clamp(u_ov.safe_zone_halo.x, 0.01, 0.20);
        let m_tit = clamp(u_ov.safe_zone_halo.y, 0.02, 0.30);
        let sd_act = ov_sd_rounded_rect(uv, vec2<f32>(m_act), vec2<f32>(1.0 - m_act), 0.002);
        let sd_tit = ov_sd_rounded_rect(uv, vec2<f32>(m_tit), vec2<f32>(1.0 - m_tit), 0.002);
        let safe_col = u_ov.safe_zone_rgba.rgb;
        let safe_halo = ov_wcag_halo_color(safe_col);
        let stroke_act = ov_aa_stroke(sd_act, stroke_uv * 0.5, aa_uv);
        let stroke_tit = ov_aa_stroke(sd_tit, stroke_uv * 0.45, aa_uv);
        let halo_act = ov_aa_stroke(sd_act, stroke_uv * 0.5 + halo_uv * 0.7, aa_uv);
        let halo_tit = ov_aa_stroke(sd_tit, stroke_uv * 0.45 + halo_uv * 0.7, aa_uv);
        let h_a = max(halo_act, halo_tit) * u_ov.safe_zone_rgba.a * 0.80;
        let f_a = max(stroke_act, stroke_tit) * u_ov.safe_zone_rgba.a;
        color_lin = ov_composite_over(color_lin, safe_halo, h_a);
        color_lin = ov_composite_over(color_lin, safe_col, f_a);
    }

    // 4. Tonemapping + Output Transfer (Linear / sRGB / HDR10 PQ / BT.2100 HLG / CMYK TAC<=300%)
    let exposed = max(color_lin * max(u_ov.grade_gcr_params.x, 0.0), vec3<f32>(0.0));
    let c_agx = ov_tonemap_agx(exposed);
    let c_aces = ov_tonemap_aces_filmic(exposed);
    let c_pbr = ov_tonemap_pbr_neutral(exposed);
    var mapped = select(exposed, c_agx, tonemap_mode == OV_TONEMAP_AGX);
    mapped = select(mapped, c_aces, tonemap_mode == OV_TONEMAP_ACES);
    mapped = select(mapped, c_pbr, tonemap_mode == OV_TONEMAP_PBR_NEUTRAL);

    if (output_mode == OV_OUTPUT_CMYK_TAC300) {
        return ov_linear_rgb_to_cmyk_tac300(mapped, u_ov.grade_gcr_params.y, u_ov.hdr_cmyk_dither.z);
    }

    let ref_nits = max(u_ov.hdr_cmyk_dither.x, 1.0);
    let peak_nits = max(u_ov.hdr_cmyk_dither.y, 100.0);
    let rec2020_out = ov_bt709_to_bt2020(mapped);
    let pq_rgb = ov_linear_to_pq_st2084(rec2020_out * (ref_nits / 10000.0));
    let hlg_rgb = ov_linear_to_hlg_bt2100(rec2020_out * (ref_nits / peak_nits));
    let srgb_rgb = ov_linear_to_srgb(mapped);

    var encoded = mapped;
    encoded = select(encoded, srgb_rgb, output_mode == OV_OUTPUT_SRGB);
    if (ENABLE_HDR10_OUTPUT != 0u) {
        encoded = select(encoded, pq_rgb, output_mode == OV_OUTPUT_PQ_ST2084);
        encoded = select(encoded, hlg_rgb, output_mode == OV_OUTPUT_HLG_BT2100);
    }
    let do_dither = (flags & OV_FLAG_ENABLE_DITHER) != 0u;
    let dither = select(vec3<f32>(0.0), ov_ign_triangular_dither(pixel_xy, frame_idx, u_ov.hdr_cmyk_dither.w), do_dither);
    let final_rgb = select(encoded + dither, clamp(encoded + dither, vec3<f32>(0.0), vec3<f32>(1.0)), output_mode != OV_OUTPUT_LINEAR);
    return vec4<f32>(max(final_rgb, vec3<f32>(0.0)), base_rgba.a);
}

@vertex
fn vs_overlay_fullscreen(@builtin(vertex_index) vid: u32) -> OverlayVsOut {
    let x = f32((vid << 1u) & 2u);
    let y = f32(vid & 2u);
    var out_vs: OverlayVsOut;
    out_vs.clip_pos = vec4<f32>(fma(x, 2.0, -1.0), fma(-y, 2.0, 1.0), 0.0, 1.0);
    out_vs.uv = vec2<f32>(x, y);
    return out_vs;
}

@fragment
fn fs_overlay_composite(in_vs: OverlayVsOut) -> @location(0) vec4<f32> {
    let uv = clamp(in_vs.uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let aa_uv = max(length(fwidth(in_vs.uv)), 1.0e-5);
    let base_rgba = textureSampleLevel(u_src_tex, u_sampler, uv, 0.0);
    return ov_evaluate_overlay_pixel(uv, in_vs.clip_pos.xy, aa_uv, base_rgba);
}

@compute @workgroup_size(8, 8, 1)
fn cs_overlay_hdr_cmyk_pass(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>
) {
    let width = max(u32(max(round(u_ov.viewport_px_inv.x), 1.0)), 1u);
    let height = max(u32(max(round(u_ov.viewport_px_inv.y), 1.0)), 1u);
    let inv_w = 1.0 / f32(width);
    let inv_h = 1.0 / f32(height);
    let cx = min(gid.x, width - 1u);
    let cy = min(gid.y, height - 1u);
    let pixel_xy = vec2<f32>(f32(cx), f32(cy)) + vec2<f32>(0.5);
    let uv = pixel_xy * vec2<f32>(inv_w, inv_h);
    let base_rgba = textureSampleLevel(u_src_tex, u_sampler, uv, 0.0);

    // Stage workgroup tile into +1-padded bank-conflict-free shared memory
    let tile_slot = lid.y * OV_TILE_STRIDE + lid.x;
    wg_tile_rgba[tile_slot] = base_rgba;
    workgroupBarrier();

    if (gid.x >= width || gid.y >= height) {
        return;
    }

    let n_right = wg_tile_rgba[lid.y * OV_TILE_STRIDE + min(lid.x + 1u, 7u)];
    let n_down = wg_tile_rgba[min(lid.y + 1u, 7u) * OV_TILE_STRIDE + lid.x];
    let local_grad = length(n_right.rgb - base_rgba.rgb) + length(n_down.rgb - base_rgba.rgb);
    let aa_uv = max(max(inv_w, inv_h), 1.0e-5) * (1.0 + 0.15 * clamp(local_grad, 0.0, 1.0));
    let idx = gid.y * width + gid.x;
    cs_out_pixels[idx] = ov_evaluate_overlay_pixel(uv, pixel_xy, aa_uv, base_rgba);
}
"#;

// ============================================================================
// CPU Reference Types (`OverlaySpec`, `ChartSeriesOverlay`, `CalloutBoxOverlay`)
// ============================================================================

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HdrTransferMode {
    #[default]
    Linear,
    Srgb,
    PqSt2084,
    HlgBt2100,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TonemapCurve {
    #[default]
    Bypass,
    Agx,
    AcesFilmic,
    PbrNeutral,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartOverlayKind {
    #[default]
    Bar,
    Line,
    BarAndLine,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChartSeriesOverlay {
    pub id: String,
    pub kind: ChartOverlayKind,
    /// Normalized viewport rectangle `[x0, y0, x1, y1]` in `[0.0, 1.0]` (`y=0` top, `y=1` bottom).
    pub bounds_uv: [f32; 4],
    pub values: Vec<f32>,
    pub min_value: Option<f32>,
    pub max_value: Option<f32>,
    pub fill_rgba_linear: [f32; 4],
    pub stroke_rgba_linear: [f32; 4],
    pub backdrop_rgba_linear: [f32; 4],
    pub stroke_width_px: f32,
    pub draw_grid: bool,
    pub wcag_aaa_halo: bool,
}

impl Default for ChartSeriesOverlay {
    fn default() -> Self {
        Self {
            id: "chart_series_0".to_string(),
            kind: ChartOverlayKind::BarAndLine,
            bounds_uv: [0.08, 0.56, 0.52, 0.88],
            values: Vec::new(),
            min_value: None,
            max_value: None,
            fill_rgba_linear: [0.08, 0.58, 0.78, 0.90],
            stroke_rgba_linear: [0.85, 0.94, 0.98, 1.0],
            backdrop_rgba_linear: [0.02, 0.03, 0.05, 0.78],
            stroke_width_px: 2.0,
            draw_grid: true,
            wcag_aaa_halo: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalloutBoxOverlay {
    pub id: String,
    pub title: String,
    pub body: String,
    /// Normalized viewport rectangle `[x0, y0, x1, y1]` in `[0.0, 1.0]`.
    pub box_uv: [f32; 4],
    pub anchor_uv: Option<[f32; 2]>,
    pub corner_radius_px: f32,
    pub bg_rgba_linear: [f32; 4],
    pub border_rgba_linear: [f32; 4],
    pub text_rgba_linear: [f32; 4],
    pub accent_rgba_linear: [f32; 4],
    pub enforce_wcag_aaa: bool,
}

impl Default for CalloutBoxOverlay {
    fn default() -> Self {
        Self {
            id: "callout_0".to_string(),
            title: String::new(),
            body: String::new(),
            box_uv: [0.56, 0.10, 0.92, 0.34],
            anchor_uv: None,
            corner_radius_px: 6.0,
            bg_rgba_linear: [0.015, 0.022, 0.035, 0.88],
            border_rgba_linear: [0.22, 0.78, 0.92, 1.0],
            text_rgba_linear: [0.92, 0.95, 0.98, 1.0],
            accent_rgba_linear: [0.16, 0.82, 0.58, 1.0],
            enforce_wcag_aaa: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SafeZoneOverlaySpec {
    pub show_action_safe: bool,
    pub show_title_safe: bool,
    pub action_safe_margin_uv: f32,
    pub title_safe_margin_uv: f32,
    pub line_rgba_linear: [f32; 4],
    pub stroke_width_px: f32,
}

impl Default for SafeZoneOverlaySpec {
    fn default() -> Self {
        Self {
            show_action_safe: true,
            show_title_safe: true,
            action_safe_margin_uv: 0.05,
            title_safe_margin_uv: 0.10,
            line_rgba_linear: [0.88, 0.92, 0.96, 0.85],
            stroke_width_px: 1.25,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OverlaySpec {
    pub charts: Vec<ChartSeriesOverlay>,
    pub callouts: Vec<CalloutBoxOverlay>,
    pub safe_zone: SafeZoneOverlaySpec,
    pub input_is_bt2020: bool,
    pub halo_contrast_min: f32,
    pub halo_width_px: f32,
    pub exposure_scale: f32,
    pub reference_white_nits: f32,
    pub peak_nits: f32,
    pub tonemap: TonemapCurve,
    pub transfer_mode: HdrTransferMode,
}

impl Default for OverlaySpec {
    fn default() -> Self {
        Self {
            charts: Vec::new(),
            callouts: Vec::new(),
            safe_zone: SafeZoneOverlaySpec::default(),
            input_is_bt2020: false,
            halo_contrast_min: 7.0,
            halo_width_px: 2.2,
            exposure_scale: 1.0,
            reference_white_nits: 100.0,
            peak_nits: 1000.0,
            tonemap: TonemapCurve::Bypass,
            transfer_mode: HdrTransferMode::Linear,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlayCompositeMetrics {
    pub pixels_total: usize,
    pub pixels_modified: usize,
    pub min_wcag_contrast_ratio: f64,
    pub wcag_aaa_compliant: bool,
}

// ============================================================================
// Color Science, HDR10 PQ/HLG, BT.2020->BT.709 Soft-Clip, WCAG-AAA & CMYK
// ============================================================================

#[inline]
pub fn linear_srgb_to_srgb_f32(rgb: [f32; 3]) -> [f32; 3] {
    let encode = |v: f32| -> f32 {
        let c = v.max(0.0);
        if c <= 0.003_130_8 {
            (c * 12.92).clamp(0.0, 1.0)
        } else {
            (1.055 * c.powf(1.0 / 2.4) - 0.055).clamp(0.0, 1.0)
        }
    };
    [encode(rgb[0]), encode(rgb[1]), encode(rgb[2])]
}

#[inline]
pub fn srgb_f32_to_linear(rgb: [f32; 3]) -> [f32; 3] {
    let decode = |v: f32| -> f32 {
        let c = v.clamp(0.0, 1.0);
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    [decode(rgb[0]), decode(rgb[1]), decode(rgb[2])]
}

/// SMPTE ST 2084 PQ OETF: converts scene/display-linear Rec.2020 (`1.0` = `reference_white_nits`)
/// into normalized `[0.0, 1.0]` PQ signal spanning `0..10,000 cd/m^2`.
#[inline]
pub fn linear_to_pq_st2084(linear_rgb: [f32; 3], reference_white_nits: f32) -> [f32; 3] {
    let scale = reference_white_nits.max(1.0) / 10_000.0;
    let m1 = 0.159_301_757_812_5f64;
    let m2 = 78.843_75f64;
    let c1 = 0.835_937_5f64;
    let c2 = 18.851_562_5f64;
    let c3 = 18.687_5f64;

    let encode = |v: f32| -> f32 {
        let l = (f64::from(v.max(0.0)) * f64::from(scale)).clamp(0.0, 1.0);
        if l <= 0.0 {
            return 0.0;
        }
        let ym1 = l.powf(m1);
        let pq = ((c1 + c2 * ym1) / (1.0 + c3 * ym1)).powf(m2);
        pq.clamp(0.0, 1.0) as f32
    };
    [
        encode(linear_rgb[0]),
        encode(linear_rgb[1]),
        encode(linear_rgb[2]),
    ]
}

/// SMPTE ST 2084 PQ EOTF: decodes `[0.0, 1.0]` PQ signal back to linear (`1.0` = `reference_white_nits`).
#[inline]
pub fn pq_st2084_to_linear(pq_rgb: [f32; 3], reference_white_nits: f32) -> [f32; 3] {
    let inv_scale = 10_000.0 / f64::from(reference_white_nits.max(1.0));
    let m1 = 0.159_301_757_812_5f64;
    let m2 = 78.843_75f64;
    let c1 = 0.835_937_5f64;
    let c2 = 18.851_562_5f64;
    let c3 = 18.687_5f64;

    let decode = |v: f32| -> f32 {
        let n = f64::from(v.clamp(0.0, 1.0));
        if n <= 0.0 {
            return 0.0;
        }
        let p = n.powf(1.0 / m2);
        let num = (p - c1).max(0.0);
        let den = (c2 - c3 * p).max(1.0e-12);
        let l = (num / den).powf(1.0 / m1);
        (l * inv_scale).max(0.0) as f32
    };
    [
        decode(pq_rgb[0]),
        decode(pq_rgb[1]),
        decode(pq_rgb[2]),
    ]
}

/// ITU-R BT.2100 Hybrid Log-Gamma (HLG) OETF (`[0.0, 1.0]` -> `[0.0, 1.0]`).
#[inline]
pub fn linear_to_hlg_bt2100(linear_rgb: [f32; 3]) -> [f32; 3] {
    let a = 0.178_832_77f64;
    let b = 0.284_668_92f64;
    let c = 0.559_910_73f64;
    let encode = |v: f32| -> f32 {
        let e = f64::from(v.clamp(0.0, 1.0));
        let out = if e <= 1.0 / 12.0 {
            (3.0 * e).sqrt()
        } else {
            a * (12.0 * e - b).max(1.0e-12).ln() + c
        };
        out.clamp(0.0, 1.0) as f32
    };
    [
        encode(linear_rgb[0]),
        encode(linear_rgb[1]),
        encode(linear_rgb[2]),
    ]
}

/// ITU-R BT.2100 Hybrid Log-Gamma (HLG) inverse OETF (`[0.0, 1.0]` -> `[0.0, 1.0]`).
#[inline]
pub fn hlg_bt2100_to_linear(hlg_rgb: [f32; 3]) -> [f32; 3] {
    let a = 0.178_832_77f64;
    let b = 0.284_668_92f64;
    let c = 0.559_910_73f64;
    let decode = |v: f32| -> f32 {
        let ep = f64::from(v.clamp(0.0, 1.0));
        let out = if ep <= 0.5 {
            (ep * ep) / 3.0
        } else {
            (((ep - c) / a).exp() + b) / 12.0
        };
        out.clamp(0.0, 1.0) as f32
    };
    [
        decode(hlg_rgb[0]),
        decode(hlg_rgb[1]),
        decode(hlg_rgb[2]),
    ]
}

/// Exact linear BT.709 (sRGB primaries) -> linear ITU-R BT.2020 (D65).
#[inline]
pub fn linear_bt709_to_bt2020(rec709: [f32; 3]) -> [f32; 3] {
    let r = rec709[0].max(0.0);
    let g = rec709[1].max(0.0);
    let b = rec709[2].max(0.0);
    [
        (0.6274040 * r + 0.3292820 * g + 0.0433136 * b).max(0.0),
        (0.0690970 * r + 0.9195400 * g + 0.0113612 * b).max(0.0),
        (0.0163916 * r + 0.0880132 * g + 0.8955950 * b).max(0.0),
    ]
}

/// Linear ITU-R BT.2020 -> BT.709 (sRGB) with constant-luminance highlight shoulder & soft-clip gamut compression.
#[inline]
pub fn linear_bt2020_to_bt709_soft_clip(rec2020: [f32; 3]) -> [f32; 3] {
    let r20 = rec2020[0].max(0.0);
    let g20 = rec2020[1].max(0.0);
    let b20 = rec2020[2].max(0.0);
    let raw = [
        1.6604910 * r20 - 0.5876411 * g20 - 0.0728499 * b20,
        -0.1245505 * r20 + 1.1328999 * g20 - 0.0083494 * b20,
        -0.0181508 * r20 - 0.1005789 * g20 + 1.1187297 * b20,
    ];
    let y_raw = (0.2126 * raw[0] + 0.7152 * raw[1] + 0.0722 * raw[2]).max(0.0);
    let knee = 0.88f32;
    let y_target = if y_raw > knee {
        let ex = y_raw - knee;
        knee + (1.0 - knee) * (ex / ((1.0 - knee) + ex).max(1.0e-5))
    } else {
        y_raw
    };
    let luma_scale = if y_raw > 1.0e-6 {
        y_target / y_raw
    } else {
        1.0
    };
    let c = [
        raw[0] * luma_scale,
        raw[1] * luma_scale,
        raw[2] * luma_scale,
    ];

    let mut s_lim = 1.0f32;
    for &ch in &c {
        if ch < 0.0 {
            let s = y_target / (y_target - ch).max(1.0e-6);
            s_lim = s_lim.min(s);
        } else if ch > 1.0 {
            let s = (1.0 - y_target) / (ch - y_target).max(1.0e-6);
            s_lim = s_lim.min(s);
        }
    }
    s_lim = s_lim.clamp(0.0, 1.0);
    let eff_s = if s_lim < 0.9999 {
        let excursion = (1.0 / s_lim.max(1.0e-4)) - 1.0;
        let soft_pull = 1.0 - 0.06 * (1.0 - (-excursion * 2.0).exp());
        s_lim * soft_pull
    } else {
        1.0
    };
    [
        (y_target + (c[0] - y_target) * eff_s).clamp(0.0, 1.0),
        (y_target + (c[1] - y_target) * eff_s).clamp(0.0, 1.0),
        (y_target + (c[2] - y_target) * eff_s).clamp(0.0, 1.0),
    ]
}

#[inline]
fn tonemap_pbr_neutral_cpu(c_in: [f32; 3]) -> [f32; 3] {
    let c0 = [c_in[0].max(0.0), c_in[1].max(0.0), c_in[2].max(0.0)];
    let min_ch = c0[0].min(c0[1].min(c0[2]));
    let offset = if min_ch < 0.08 {
        min_ch - 6.25 * min_ch * min_ch
    } else {
        0.04
    };
    let color = [
        (c0[0] - offset).max(0.0),
        (c0[1] - offset).max(0.0),
        (c0[2] - offset).max(0.0),
    ];
    let peak = color[0].max(color[1].max(color[2]));
    let start = 0.76f32;
    if peak < start {
        return color;
    }
    let d = 1.0 - start;
    let new_peak = 1.0 - (d * d) / (peak + d - start).max(1.0e-5);
    let ratio = new_peak / peak.max(1.0e-5);
    let g = 1.0 - 1.0 / (1.0 + 0.15 * (peak - new_peak));
    [
        color[0] * ratio * (1.0 - g) + new_peak * g,
        color[1] * ratio * (1.0 - g) + new_peak * g,
        color[2] * ratio * (1.0 - g) + new_peak * g,
    ]
}

#[inline]
fn tonemap_aces_cpu(c_in: [f32; 3]) -> [f32; 3] {
    let v = [c_in[0].max(0.0), c_in[1].max(0.0), c_in[2].max(0.0)];
    let aces_in = [
        0.59719 * v[0] + 0.35458 * v[1] + 0.04823 * v[2],
        0.07600 * v[0] + 0.90834 * v[1] + 0.01566 * v[2],
        0.02840 * v[0] + 0.13383 * v[1] + 0.83777 * v[2],
    ];
    let rrt = [
        (aces_in[0] * (aces_in[0] + 0.0245786) - 0.000090537)
            / (aces_in[0] * (0.983729 * aces_in[0] + 0.4329510) + 0.238081).max(1.0e-6),
        (aces_in[1] * (aces_in[1] + 0.0245786) - 0.000090537)
            / (aces_in[1] * (0.983729 * aces_in[1] + 0.4329510) + 0.238081).max(1.0e-6),
        (aces_in[2] * (aces_in[2] + 0.0245786) - 0.000090537)
            / (aces_in[2] * (0.983729 * aces_in[2] + 0.4329510) + 0.238081).max(1.0e-6),
    ];
    [
        (1.60475 * rrt[0] - 0.53108 * rrt[1] - 0.07367 * rrt[2]).clamp(0.0, 1.0),
        (-0.10208 * rrt[0] + 1.10813 * rrt[1] - 0.00605 * rrt[2]).clamp(0.0, 1.0),
        (-0.00327 * rrt[0] - 0.07276 * rrt[1] + 1.07602 * rrt[2]).clamp(0.0, 1.0),
    ]
}

#[inline]
fn tonemap_agx_cpu(c_in: [f32; 3]) -> [f32; 3] {
    let v = [c_in[0].max(1.0e-6), c_in[1].max(1.0e-6), c_in[2].max(1.0e-6)];
    let agx_in = [
        0.84247906 * v[0] + 0.07843360 * v[1] + 0.07922375 * v[2],
        0.04232824 * v[0] + 0.87846864 * v[1] + 0.07916613 * v[2],
        0.04237565 * v[0] + 0.07843360 * v[1] + 0.87914297 * v[2],
    ];
    let poly = |val: f32| -> f32 {
        let ev = ((val.max(1.0e-6).log2() + 12.47393) / 16.5).clamp(0.0, 1.0);
        let x2 = ev * ev;
        let x4 = x2 * x2;
        (15.5 * x4 * x2 - 40.14 * x4 * ev + 31.96 * x4 - 6.868 * x2 * ev
            + 0.4298 * x2
            + 0.1191 * ev
            - 0.00232)
            .clamp(0.0, 1.0)
    };
    let curved = [poly(agx_in[0]), poly(agx_in[1]), poly(agx_in[2])];
    let agx_out = [
        1.19687901 * curved[0] - 0.09802088 * curved[1] - 0.09902974 * curved[2],
        -0.05289685 * curved[0] + 1.15190313 * curved[1] - 0.09896118 * curved[2],
        -0.05297164 * curved[0] - 0.09804345 * curved[1] + 1.15107367 * curved[2],
    ];
    srgb_f32_to_linear(agx_out)
}

#[inline]
pub fn wcag_relative_luminance_linear(rgb_linear: [f32; 3]) -> f64 {
    0.2126 * f64::from(rgb_linear[0].clamp(0.0, 1.0))
        + 0.7152 * f64::from(rgb_linear[1].clamp(0.0, 1.0))
        + 0.0722 * f64::from(rgb_linear[2].clamp(0.0, 1.0))
}

#[inline]
pub fn wcag_contrast_ratio_linear(fg_linear: [f32; 3], bg_linear: [f32; 3]) -> f64 {
    let y1 = wcag_relative_luminance_linear(fg_linear);
    let y2 = wcag_relative_luminance_linear(bg_linear);
    let (hi, lo) = if y1 >= y2 { (y1, y2) } else { (y2, y1) };
    (hi + 0.05) / (lo + 0.05)
}

/// Choose or Oklab-adapt a `(fg_linear, halo_linear)` pair guaranteed to reach `>= min_contrast` (`7.0:1` WCAG-AAA).
pub fn solve_wcag_aaa_halo_pair(fg_linear: [f32; 3], min_contrast: f64) -> ([f32; 3], [f32; 3], f64) {
    let target = min_contrast.max(7.0);
    let dark_halo = [0.004f32, 0.006, 0.009];
    let light_halo = [0.95f32, 0.96, 0.97];
    let fg_clamped = [
        fg_linear[0].clamp(0.0, 1.0),
        fg_linear[1].clamp(0.0, 1.0),
        fg_linear[2].clamp(0.0, 1.0),
    ];

    let cr_dark = wcag_contrast_ratio_linear(fg_clamped, dark_halo);
    let cr_light = wcag_contrast_ratio_linear(fg_clamped, light_halo);
    if cr_dark >= target && cr_dark >= cr_light {
        return (fg_clamped, dark_halo, cr_dark);
    }
    if cr_light >= target {
        return (fg_clamped, light_halo, cr_light);
    }

    // Lighten or darken fg in Oklab while preserving hue until WCAG-AAA target contrast is satisfied
    let mut lab = linear_srgb_to_oklab(fg_clamped);
    let use_dark_halo = cr_dark >= cr_light;
    let halo = if use_dark_halo { dark_halo } else { light_halo };
    for step in 1..=24 {
        let t = (step as f32) / 24.0;
        let l_try = if use_dark_halo {
            lab[0] + (0.96 - lab[0]) * t
        } else {
            lab[0] * (1.0 - t) + 0.08 * t
        };
        let candidate = oklab_to_linear_srgb([l_try, lab[1] * (1.0 - 0.25 * t), lab[2] * (1.0 - 0.25 * t)]);
        let cand_clamped = [
            candidate[0].clamp(0.0, 1.0),
            candidate[1].clamp(0.0, 1.0),
            candidate[2].clamp(0.0, 1.0),
        ];
        let cr = wcag_contrast_ratio_linear(cand_clamped, halo);
        if cr >= target {
            return (cand_clamped, halo, cr);
        }
        lab = [l_try, lab[1], lab[2]];
    }

    let fallback_fg = if use_dark_halo {
        [0.95, 0.97, 0.99]
    } else {
        [0.008, 0.010, 0.014]
    };
    let cr = wcag_contrast_ratio_linear(fallback_fg, halo);
    (fallback_fg, halo, cr)
}

/// Convert a single linear RGB pixel to calibrated UCR/GCR CMYK (`f32; 4`) with `C+M+Y+K <= max_tac` (`3.0` = `300%`).
#[inline]
pub fn linear_rgb_pixel_to_cmyk_f32_tac300(rgb_linear: [f32; 3], max_tac: f32) -> [f32; 4] {
    let mapped = if rgb_linear[0] > 1.0
        || rgb_linear[1] > 1.0
        || rgb_linear[2] > 1.0
        || rgb_linear[0] < 0.0
        || rgb_linear[1] < 0.0
        || rgb_linear[2] < 0.0
    {
        linear_bt2020_to_bt709_soft_clip(linear_bt709_to_bt2020(rgb_linear))
    } else {
        rgb_linear
    };
    let r = mapped[0].clamp(0.0, 1.0).powf(1.0 / 2.2);
    let g = mapped[1].clamp(0.0, 1.0).powf(1.0 / 2.2);
    let b = mapped[2].clamp(0.0, 1.0).powf(1.0 / 2.2);

    let c0 = 1.0 - r;
    let m0 = 1.0 - g;
    let y0 = 1.0 - b;
    let k = (c0.min(m0.min(y0)) * 0.85).clamp(0.0, 0.95);
    let inv_k = (1.0 - k).max(1.0e-4);
    let mut c = ((c0 - k) / inv_k).clamp(0.0, 1.0);
    let mut m = ((m0 - k) / inv_k).clamp(0.0, 1.0);
    let mut y = ((y0 - k) / inv_k).clamp(0.0, 1.0);

    let cap = max_tac.clamp(1.8, 3.0);
    let tac = c + m + y + k;
    if tac > cap {
        let scale = (cap - k).max(0.0) / (c + m + y).max(1.0e-4);
        c *= scale;
        m *= scale;
        y *= scale;
    }
    [c, m, y, k]
}

/// Quantize linear RGB into calibrated CMYK8 `[C, M, Y, K]` guaranteeing exact integer `C+M+Y+K <= floor(max_tac * 255)` (`<= 765` = `300%`).
#[inline]
pub fn linear_rgb_pixel_to_cmyk_u8_tac300(rgb_linear: [f32; 3], max_tac: f32) -> [u8; 4] {
    let f = linear_rgb_pixel_to_cmyk_f32_tac300(rgb_linear, max_tac);
    let cap_u16 = (max_tac.clamp(1.8, 3.0) * 255.0).floor() as u16;
    let mut q = [
        (f[0] * 255.0).round().clamp(0.0, 255.0) as u8,
        (f[1] * 255.0).round().clamp(0.0, 255.0) as u8,
        (f[2] * 255.0).round().clamp(0.0, 255.0) as u8,
        (f[3] * 255.0).round().clamp(0.0, 255.0) as u8,
    ];
    let mut sum = u16::from(q[0]) + u16::from(q[1]) + u16::from(q[2]) + u16::from(q[3]);
    while sum > cap_u16 {
        // Trim excess 1 byte at a time from largest chromatic channel (C, M, Y), then K if needed
        let mut max_idx = 0usize;
        for idx in 1..3 {
            if q[idx] > q[max_idx] {
                max_idx = idx;
            }
        }
        if q[max_idx] > 0 {
            q[max_idx] -= 1;
        } else if q[3] > 0 {
            q[3] -= 1;
        } else {
            break;
        }
        sum -= 1;
    }
    q
}

/// Convert an entire linear-RGBA float buffer into a packed `DeviceCMYK` 8-bit raster buffer (`width * height * 4` bytes)
/// guaranteed to respect `TAC <= max_tac` (`3.0` = `300%`) at every pixel for `PDF/X-4` `/XObject /Image` streams.
pub fn convert_linear_rgb_to_cmyk_u8_tac300(frame_rgba: &[[f32; 4]], max_tac: f32) -> Vec<u8> {
    let mut out = Vec::with_capacity(frame_rgba.len() * 4);
    for px in frame_rgba {
        let cmyk = linear_rgb_pixel_to_cmyk_u8_tac300([px[0], px[1], px[2]], max_tac);
        out.extend_from_slice(&cmyk);
    }
    out
}

// ============================================================================
// SDF Primitives, 5x7 Bitmap Typography, & Deterministic Overlay Compositor
// ============================================================================

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1.0e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn sd_rounded_rect_px(p: [f32; 2], min_px: [f32; 2], max_px: [f32; 2], r_px: f32) -> f32 {
    let cx = 0.5 * (min_px[0] + max_px[0]);
    let cy = 0.5 * (min_px[1] + max_px[1]);
    let hx = (0.5 * (max_px[0] - min_px[0]) - r_px).max(0.0);
    let hy = (0.5 * (max_px[1] - min_px[1]) - r_px).max(0.0);
    let qx = (p[0] - cx).abs() - hx;
    let qy = (p[1] - cy).abs() - hy;
    let out_len = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let in_d = qx.max(qy).min(0.0);
    out_len + in_d - r_px
}

#[inline]
fn sd_segment_px(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let pax = p[0] - a[0];
    let pay = p[1] - a[1];
    let bax = b[0] - a[0];
    let bay = b[1] - a[1];
    let len2 = (bax * bax + bay * bay).max(1.0e-6);
    let h = ((pax * bax + pay * bay) / len2).clamp(0.0, 1.0);
    let dx = pax - bax * h;
    let dy = pay - bay * h;
    (dx * dx + dy * dy).sqrt()
}

#[inline]
fn aa_cov_px(sd_px: f32) -> f32 {
    1.0 - smoothstep(-0.65, 0.65, sd_px)
}

#[inline]
fn blend_over_linear(dst: [f32; 4], src_rgb: [f32; 3], alpha: f32) -> [f32; 4] {
    let a = alpha.clamp(0.0, 1.0);
    [
        dst[0] * (1.0 - a) + src_rgb[0].max(0.0) * a,
        dst[1] * (1.0 - a) + src_rgb[1].max(0.0) * a,
        dst[2] * (1.0 - a) + src_rgb[2].max(0.0) * a,
        (dst[3] + a * (1.0 - dst[3])).clamp(0.0, 1.0),
    ]
}

fn glyph_5x7_rows_extended(ch: char) -> [u8; 7] {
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
        ',' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100, 0b01000],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        '+' => [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        '?' => [0b01110, 0b10001, 0b00010, 0b00100, 0b00100, 0b00000, 0b00100],
        '%' => [0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011],
        '(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
        ')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
        ' ' => [0; 7],
        _ => [0b00000, 0b01110, 0b01010, 0b01010, 0b01110, 0b00000, 0b00000],
    }
}

fn draw_text_linear_rgba(
    frame: &mut [[f32; 4]],
    width: usize,
    height: usize,
    x0: usize,
    y0: usize,
    max_x: usize,
    text: &str,
    fg_linear: [f32; 3],
    halo_linear: Option<[f32; 3]>,
) {
    let mut cx = x0;
    for ch in text.chars() {
        if cx + 5 >= max_x {
            break;
        }
        let rows = glyph_5x7_rows_extended(ch);
        if let Some(halo) = halo_linear {
            for (ry, &mask) in rows.iter().enumerate() {
                for rx in 0..5 {
                    if (mask & (1 << (4 - rx))) != 0 {
                        let gx = cx + rx;
                        let gy = y0 + ry;
                        for dy in [-1i32, 0, 1] {
                            for dx in [-1i32, 0, 1] {
                                if dx == 0 && dy == 0 {
                                    continue;
                                }
                                let nx = gx as i32 + dx;
                                let ny = gy as i32 + dy;
                                if nx >= 0
                                    && ny >= 0
                                    && (nx as usize) < max_x.min(width)
                                    && (ny as usize) < height
                                {
                                    let idx = (ny as usize) * width + (nx as usize);
                                    frame[idx] = blend_over_linear(frame[idx], halo, 0.45);
                                }
                            }
                        }
                    }
                }
            }
        }
        for (ry, &mask) in rows.iter().enumerate() {
            let py = y0 + ry;
            if py >= height {
                continue;
            }
            for rx in 0..5 {
                if (mask & (1 << (4 - rx))) != 0 {
                    let px = cx + rx;
                    if px < max_x.min(width) {
                        let idx = py * width + px;
                        frame[idx] = blend_over_linear(frame[idx], fg_linear, 1.0);
                    }
                }
            }
        }
        cx += 6;
    }
}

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
    let w_f = width as f32;
    let h_f = height as f32;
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
    for chart in &spec.charts {
        if chart.values.is_empty() {
            continue;
        }
        let x0 = chart.bounds_uv[0].clamp(0.0, 0.98) * w_f;
        let y0 = chart.bounds_uv[1].clamp(0.0, 0.98) * h_f;
        let x1 = chart.bounds_uv[2].clamp(chart.bounds_uv[0] + 0.02, 1.0) * w_f;
        let y1 = chart.bounds_uv[3].clamp(chart.bounds_uv[1] + 0.02, 1.0) * h_f;
        let cw = (x1 - x0).max(4.0);
        let ch = (y1 - y0).max(4.0);

        let mut min_v = chart
            .min_value
            .unwrap_or_else(|| chart.values.iter().copied().fold(f32::INFINITY, f32::min).min(0.0));
        let mut max_v = chart
            .max_value
            .unwrap_or_else(|| chart.values.iter().copied().fold(f32::NEG_INFINITY, f32::max));
        if !min_v.is_finite() {
            min_v = 0.0;
        }
        if !max_v.is_finite() || (max_v - min_v).abs() < 1.0e-5 {
            max_v = min_v + 1.0;
        }
        let inv_span = 1.0 / (max_v - min_v);

        let (fill_fg, fill_halo, fill_cr) = solve_wcag_aaa_halo_pair(
            [
                chart.fill_rgba_linear[0],
                chart.fill_rgba_linear[1],
                chart.fill_rgba_linear[2],
            ],
            min_target_cr,
        );
        let (stroke_fg, stroke_halo, stroke_cr) = solve_wcag_aaa_halo_pair(
            [
                chart.stroke_rgba_linear[0],
                chart.stroke_rgba_linear[1],
                chart.stroke_rgba_linear[2],
            ],
            min_target_cr,
        );
        min_cr_seen = min_cr_seen.min(fill_cr).min(stroke_cr);

        let min_x = (x0.floor() as i32 - 4).max(0) as usize;
        let max_x = (x1.ceil() as i32 + 4).min(w as i32 - 1) as usize;
        let min_y = (y0.floor() as i32 - 4).max(0) as usize;
        let max_y = (y1.ceil() as i32 + 4).min(h as i32 - 1) as usize;

        // Chart backdrop card + optional analytical horizontal gridlines
        for py in min_y..=max_y {
            let cy = py as f32 + 0.5;
            for px in min_x..=max_x {
                let cx = px as f32 + 0.5;
                let sd_card = sd_rounded_rect_px([cx, cy], [x0, y0], [x1, y1], 4.0);
                let card_cov = aa_cov_px(sd_card);
                if card_cov > 1.0e-3 {
                    let idx = py * w + px;
                    frame_rgba[idx] = blend_over_linear(
                        frame_rgba[idx],
                        [
                            chart.backdrop_rgba_linear[0],
                            chart.backdrop_rgba_linear[1],
                            chart.backdrop_rgba_linear[2],
                        ],
                        card_cov * chart.backdrop_rgba_linear[3],
                    );
                    if chart.draw_grid && sd_card < -2.0 {
                        let local_y = ((cy - y0) / ch) * 4.0;
                        let grid_d = (local_y - local_y.round()).abs() * (ch * 0.25);
                        if grid_d < 0.85 {
                            frame_rgba[idx] = blend_over_linear(
                                frame_rgba[idx],
                                [0.24, 0.34, 0.44],
                                (1.0 - grid_d) * 0.35,
                            );
                        }
                    }
                }
            }
        }

        let n = chart.values.len();
        let pad_x = (cw * 0.08).clamp(2.0, 12.0);
        let pad_y = (ch * 0.12).clamp(2.0, 12.0);
        let plot_x0 = x0 + pad_x;
        let plot_w = (cw - 2.0 * pad_x).max(2.0);
        let plot_y0 = y0 + pad_y;
        let plot_y1 = (y1 - pad_y).max(plot_y0 + 2.0);
        let plot_h = plot_y1 - plot_y0;

        let mut pts = Vec::with_capacity(n);
        for (i, &val) in chart.values.iter().enumerate() {
            let norm = ((val - min_v) * inv_span).clamp(0.0, 1.0);
            let bx = if n == 1 {
                plot_x0 + 0.5 * plot_w
            } else {
                plot_x0 + ((i as f32 + 0.5) / (n as f32)) * plot_w
            };
            let by = plot_y1 - norm * plot_h;
            pts.push([bx, by]);
        }

        if matches!(chart.kind, ChartOverlayKind::Bar | ChartOverlayKind::BarAndLine) {
            let bar_half_w = (plot_w / (n as f32) * 0.34).max(1.5);
            for &[bx, by] in &pts {
                let b_top = by.min(plot_y1 - 1.5);
                let bx_min = (bx - bar_half_w - halo_w).floor().max(0.0) as usize;
                let bx_max = ((bx + bar_half_w + halo_w).ceil() as usize).min(w - 1);
                let by_min = (b_top - halo_w).floor().max(0.0) as usize;
                let by_max = ((plot_y1 + halo_w).ceil() as usize).min(h - 1);

                for py in by_min..=by_max {
                    let cy = py as f32 + 0.5;
                    let grad_t = ((plot_y1 - cy) / plot_h).clamp(0.0, 1.0);
                    let bar_rgb = oklab_to_linear_srgb([
                        linear_srgb_to_oklab(fill_fg)[0] + 0.08 * grad_t,
                        linear_srgb_to_oklab(fill_fg)[1],
                        linear_srgb_to_oklab(fill_fg)[2],
                    ]);
                    for px in bx_min..=bx_max {
                        let cx = px as f32 + 0.5;
                        let sd = sd_rounded_rect_px(
                            [cx, cy],
                            [bx - bar_half_w, b_top],
                            [bx + bar_half_w, plot_y1],
                            1.5,
                        );
                        let idx = py * w + px;
                        if chart.wcag_aaa_halo {
                            let hc = aa_cov_px(sd - halo_w);
                            if hc > 1.0e-3 {
                                frame_rgba[idx] = blend_over_linear(
                                    frame_rgba[idx],
                                    fill_halo,
                                    hc * 0.85 * chart.fill_rgba_linear[3],
                                );
                            }
                        }
                        let fc = aa_cov_px(sd);
                        if fc > 1.0e-3 {
                            frame_rgba[idx] = blend_over_linear(
                                frame_rgba[idx],
                                bar_rgb,
                                fc * chart.fill_rgba_linear[3],
                            );
                        }
                    }
                }
            }
        }

        if matches!(chart.kind, ChartOverlayKind::Line | ChartOverlayKind::BarAndLine) {
            let half_s = (chart.stroke_width_px * 0.5).max(0.75);
            for seg in pts.windows(2) {
                let a = seg[0];
                let b = seg[1];
                let sx0 = (a[0].min(b[0]) - half_s - halo_w - 1.0).floor().max(0.0) as usize;
                let sx1 = ((a[0].max(b[0]) + half_s + halo_w + 1.0).ceil() as usize).min(w - 1);
                let sy0 = (a[1].min(b[1]) - half_s - halo_w - 1.0).floor().max(0.0) as usize;
                let sy1 = ((a[1].max(b[1]) + half_s + halo_w + 1.0).ceil() as usize).min(h - 1);
                for py in sy0..=sy1 {
                    let cy = py as f32 + 0.5;
                    for px in sx0..=sx1 {
                        let cx = px as f32 + 0.5;
                        let d = sd_segment_px([cx, cy], a, b);
                        let idx = py * w + px;
                        if chart.wcag_aaa_halo {
                            let hc = aa_cov_px(d - (half_s + halo_w));
                            if hc > 1.0e-3 {
                                frame_rgba[idx] = blend_over_linear(
                                    frame_rgba[idx],
                                    stroke_halo,
                                    hc * 0.88 * chart.stroke_rgba_linear[3],
                                );
                            }
                        }
                        let sc = aa_cov_px(d - half_s);
                        if sc > 1.0e-3 {
                            frame_rgba[idx] = blend_over_linear(
                                frame_rgba[idx],
                                stroke_fg,
                                sc * chart.stroke_rgba_linear[3],
                            );
                        }
                    }
                }
            }
        }
    }

    // 2. Callout Box Overlays (Leader Line + Rounded SDF + WCAG-AAA Halo + 5x7 Typography)
    for callout in &spec.callouts {
        let bx0 = callout.box_uv[0].clamp(0.0, 0.96) * w_f;
        let by0 = callout.box_uv[1].clamp(0.0, 0.96) * h_f;
        let bx1 = callout.box_uv[2].clamp(callout.box_uv[0] + 0.04, 1.0) * w_f;
        let by1 = callout.box_uv[3].clamp(callout.box_uv[1] + 0.04, 1.0) * h_f;
        let rad = callout.corner_radius_px.clamp(1.0, 16.0);

        let (text_fg, text_halo, text_cr) = if callout.enforce_wcag_aaa {
            let bg_rgb = [
                callout.bg_rgba_linear[0].clamp(0.0, 1.0),
                callout.bg_rgba_linear[1].clamp(0.0, 1.0),
                callout.bg_rgba_linear[2].clamp(0.0, 1.0),
            ];
            let direct_cr = wcag_contrast_ratio_linear(
                [
                    callout.text_rgba_linear[0],
                    callout.text_rgba_linear[1],
                    callout.text_rgba_linear[2],
                ],
                bg_rgb,
            );
            if direct_cr >= min_target_cr {
                let (_, halo, _) = solve_wcag_aaa_halo_pair(
                    [
                        callout.text_rgba_linear[0],
                        callout.text_rgba_linear[1],
                        callout.text_rgba_linear[2],
                    ],
                    min_target_cr,
                );
                (
                    [
                        callout.text_rgba_linear[0],
                        callout.text_rgba_linear[1],
                        callout.text_rgba_linear[2],
                    ],
                    halo,
                    direct_cr,
                )
            } else {
                solve_wcag_aaa_halo_pair(
                    [
                        callout.text_rgba_linear[0],
                        callout.text_rgba_linear[1],
                        callout.text_rgba_linear[2],
                    ],
                    min_target_cr,
                )
            }
        } else {
            let fg = [
                callout.text_rgba_linear[0],
                callout.text_rgba_linear[1],
                callout.text_rgba_linear[2],
            ];
            let cr = wcag_contrast_ratio_linear(
                fg,
                [
                    callout.bg_rgba_linear[0],
                    callout.bg_rgba_linear[1],
                    callout.bg_rgba_linear[2],
                ],
            );
            (fg, [0.005, 0.007, 0.010], cr)
        };
        let (border_fg, border_halo, border_cr) = solve_wcag_aaa_halo_pair(
            [
                callout.border_rgba_linear[0],
                callout.border_rgba_linear[1],
                callout.border_rgba_linear[2],
            ],
            min_target_cr,
        );
        min_cr_seen = min_cr_seen.min(text_cr).min(border_cr);

        if let Some(anchor) = callout.anchor_uv {
            let ax = anchor[0].clamp(0.0, 1.0) * w_f;
            let ay = anchor[1].clamp(0.0, 1.0) * h_f;
            let cx_b = 0.5 * (bx0 + bx1);
            let cy_b = 0.5 * (by0 + by1);
            let lx0 = (ax.min(cx_b) - halo_w - 3.0).floor().max(0.0) as usize;
            let lx1 = ((ax.max(cx_b) + halo_w + 3.0).ceil() as usize).min(w - 1);
            let ly0 = (ay.min(cy_b) - halo_w - 3.0).floor().max(0.0) as usize;
            let ly1 = ((ay.max(cy_b) + halo_w + 3.0).ceil() as usize).min(h - 1);
            for py in ly0..=ly1 {
                let cy = py as f32 + 0.5;
                for px in lx0..=lx1 {
                    let cx = px as f32 + 0.5;
                    let d = sd_segment_px([cx, cy], [cx_b, cy_b], [ax, ay]);
                    let d_dot = ((cx - ax).powi(2) + (cy - ay).powi(2)).sqrt() - 2.2;
                    let d_min = (d - 1.0).min(d_dot);
                    let idx = py * w + px;
                    if callout.enforce_wcag_aaa {
                        let hc = aa_cov_px(d_min - halo_w);
                        if hc > 1.0e-3 {
                            frame_rgba[idx] =
                                blend_over_linear(frame_rgba[idx], border_halo, hc * 0.85);
                        }
                    }
                    let lc = aa_cov_px(d_min);
                    if lc > 1.0e-3 {
                        frame_rgba[idx] = blend_over_linear(
                            frame_rgba[idx],
                            border_fg,
                            lc * callout.border_rgba_linear[3],
                        );
                    }
                }
            }
        }

        let rx0 = (bx0 - halo_w - 2.0).floor().max(0.0) as usize;
        let rx1 = ((bx1 + halo_w + 2.0).ceil() as usize).min(w - 1);
        let ry0 = (by0 - halo_w - 2.0).floor().max(0.0) as usize;
        let ry1 = ((by1 + halo_w + 2.0).ceil() as usize).min(h - 1);
        for py in ry0..=ry1 {
            let cy = py as f32 + 0.5;
            for px in rx0..=rx1 {
                let cx = px as f32 + 0.5;
                let sd = sd_rounded_rect_px([cx, cy], [bx0, by0], [bx1, by1], rad);
                let idx = py * w + px;
                if callout.enforce_wcag_aaa {
                    let hc = aa_cov_px(sd - halo_w);
                    if hc > 1.0e-3 {
                        frame_rgba[idx] = blend_over_linear(frame_rgba[idx], border_halo, hc * 0.72);
                    }
                }
                let bg_c = aa_cov_px(sd);
                if bg_c > 1.0e-3 {
                    frame_rgba[idx] = blend_over_linear(
                        frame_rgba[idx],
                        [
                            callout.bg_rgba_linear[0],
                            callout.bg_rgba_linear[1],
                            callout.bg_rgba_linear[2],
                        ],
                        bg_c * callout.bg_rgba_linear[3],
                    );
                }
                // Left accent stripe inside rounded box
                if sd <= -0.5 && cx < bx0 + 4.0 {
                    frame_rgba[idx] = blend_over_linear(
                        frame_rgba[idx],
                        [
                            callout.accent_rgba_linear[0],
                            callout.accent_rgba_linear[1],
                            callout.accent_rgba_linear[2],
                        ],
                        callout.accent_rgba_linear[3],
                    );
                }
                let rim_c = aa_cov_px(sd.abs() - 0.9);
                if rim_c > 1.0e-3 {
                    frame_rgba[idx] = blend_over_linear(
                        frame_rgba[idx],
                        border_fg,
                        rim_c * callout.border_rgba_linear[3],
                    );
                }
            }
        }

        let tx0 = (bx0 as usize + 6).min(w.saturating_sub(1));
        let tx_max = (bx1 as usize).saturating_sub(4).max(tx0);
        let ty_title = (by0 as usize + 4).min(h.saturating_sub(1));
        let ty_body = (ty_title + 10).min(h.saturating_sub(1));
        if !callout.title.is_empty() && ty_title + 7 <= by1 as usize {
            draw_text_linear_rgba(
                frame_rgba,
                w,
                h,
                tx0,
                ty_title,
                tx_max,
                &callout.title,
                text_fg,
                callout.enforce_wcag_aaa.then_some(text_halo),
            );
        }
        if !callout.body.is_empty() && ty_body + 7 <= by1 as usize {
            draw_text_linear_rgba(
                frame_rgba,
                w,
                h,
                tx0,
                ty_body,
                tx_max,
                &callout.body,
                text_fg,
                callout.enforce_wcag_aaa.then_some(text_halo),
            );
        }
    }

    // 3. SMPTE Action-Safe & Title-Safe Reticles
    if spec.safe_zone.show_action_safe || spec.safe_zone.show_title_safe {
        let (safe_fg, safe_halo, safe_cr) = solve_wcag_aaa_halo_pair(
            [
                spec.safe_zone.line_rgba_linear[0],
                spec.safe_zone.line_rgba_linear[1],
                spec.safe_zone.line_rgba_linear[2],
            ],
            min_target_cr,
        );
        min_cr_seen = min_cr_seen.min(safe_cr);
        let half_w = (spec.safe_zone.stroke_width_px * 0.5).max(0.5);
        let m_act = spec.safe_zone.action_safe_margin_uv.clamp(0.01, 0.25);
        let m_tit = spec.safe_zone.title_safe_margin_uv.clamp(0.02, 0.35);

        for py in 0..h {
            let cy = py as f32 + 0.5;
            for px in 0..w {
                let cx = px as f32 + 0.5;
                let mut d_safe = f32::INFINITY;
                if spec.safe_zone.show_action_safe {
                    let sd = sd_rounded_rect_px(
                        [cx, cy],
                        [m_act * w_f, m_act * h_f],
                        [(1.0 - m_act) * w_f, (1.0 - m_act) * h_f],
                        1.0,
                    );
                    d_safe = d_safe.min(sd.abs());
                }
                if spec.safe_zone.show_title_safe {
                    let sd = sd_rounded_rect_px(
                        [cx, cy],
                        [m_tit * w_f, m_tit * h_f],
                        [(1.0 - m_tit) * w_f, (1.0 - m_tit) * h_f],
                        1.0,
                    );
                    d_safe = d_safe.min(sd.abs());
                }
                if d_safe <= half_w + halo_w + 1.0 {
                    let idx = py * w + px;
                    let hc = aa_cov_px(d_safe - (half_w + halo_w * 0.65));
                    if hc > 1.0e-3 {
                        frame_rgba[idx] = blend_over_linear(
                            frame_rgba[idx],
                            safe_halo,
                            hc * 0.78 * spec.safe_zone.line_rgba_linear[3],
                        );
                    }
                    let sc = aa_cov_px(d_safe - half_w);
                    if sc > 1.0e-3 {
                        frame_rgba[idx] = blend_over_linear(
                            frame_rgba[idx],
                            safe_fg,
                            sc * spec.safe_zone.line_rgba_linear[3],
                        );
                    }
                }
            }
        }
    }

    // 4. Tonemap & Display/HDR Transfer Encoding
    for px in frame_rgba.iter_mut() {
        let exp = spec.exposure_scale.max(0.0);
        let lin = [px[0].max(0.0) * exp, px[1].max(0.0) * exp, px[2].max(0.0) * exp];
        let mapped = match spec.tonemap {
            TonemapCurve::Bypass => lin,
            TonemapCurve::Agx => tonemap_agx_cpu(lin),
            TonemapCurve::AcesFilmic => tonemap_aces_cpu(lin),
            TonemapCurve::PbrNeutral => tonemap_pbr_neutral_cpu(lin),
        };
        let encoded = match spec.transfer_mode {
            HdrTransferMode::Linear => mapped,
            HdrTransferMode::Srgb => linear_srgb_to_srgb_f32(mapped),
            HdrTransferMode::PqSt2084 => {
                linear_to_pq_st2084(linear_bt709_to_bt2020(mapped), spec.reference_white_nits)
            }
            HdrTransferMode::HlgBt2100 => {
                let s = spec.reference_white_nits.max(1.0) / spec.peak_nits.max(100.0);
                let rec2020 = linear_bt709_to_bt2020(mapped);
                linear_to_hlg_bt2100([rec2020[0] * s, rec2020[1] * s, rec2020[2] * s])
            }
        };
        px[0] = encoded[0];
        px[1] = encoded[1];
        px[2] = encoded[2];
    }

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
/// or `previs/guides/*_aov6.exr`) and passes them directly as [`super::epub_and_pdfx4::PdfX4PanelArtwork`].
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

#[cfg(test)]
mod tests {
    use super::*;
    use etalon_render::prism_webgl2::bridge::std140_layout;
    use qualia_core_db::etalon_wgsl_forge::{
        validate_linked_multi_backend, validate_wgsl, verify_wgsl_struct_layout,
        MultiBackendValidationConfig,
    };

    #[repr(C, align(16))]
    #[derive(Clone, Copy)]
    struct OverlayCompositorUniformsPod {
        counts_modes: [u32; 4],
        flags_frame: [u32; 4],
        viewport_px_inv: [f32; 4],
        hdr_cmyk_dither: [f32; 4],
        safe_zone_halo: [f32; 4],
        chart_bounds_uv: [f32; 4],
        chart_stroke_rgba: [f32; 4],
        chart_fill_rgba: [f32; 4],
        safe_zone_rgba: [f32; 4],
        grade_gcr_params: [f32; 4],
    }

    #[repr(C, align(16))]
    #[derive(Clone, Copy)]
    struct OverlayChartBarPod {
        rect_uv: [f32; 4],
        color_rgba: [f32; 4],
    }

    #[repr(C, align(16))]
    #[derive(Clone, Copy)]
    struct OverlayCalloutBoxPod {
        box_uv: [f32; 4],
        anchor_corner: [f32; 4],
        bg_rgba: [f32; 4],
        border_rgba: [f32; 4],
    }

    #[test]
    fn wgsl_overlay_shader_passes_real_prism_parse_ir_validation_multi_backend_and_abi_layout() {
        // 1. Real Prism WGSL frontend parse + full IR Validator (`ValidationFlags::all()`, `Capabilities::all()`)
        let report = validate_wgsl(OVERLAY_CHART_HDR_CMYK_WGSL)
            .expect("OVERLAY_CHART_HDR_CMYK_WGSL must pass real Prism WGSL parse + IR validation");
        assert!(report.prism_validated);
        assert_eq!(report.binding_count, 6);
        assert_eq!(
            report.entry_points,
            vec![
                "cs_overlay_hdr_cmyk_pass",
                "fs_overlay_composite",
                "vs_overlay_fullscreen",
            ]
        );

        // 2. Real multi-backend validation: override lowering + SPIR-V 1.0 emission + WebGL2 GLSL ES 3.00
        let multi = validate_linked_multi_backend(
            OVERLAY_CHART_HDR_CMYK_WGSL,
            &MultiBackendValidationConfig::default(),
        )
        .expect("OVERLAY_CHART_HDR_CMYK_WGSL must pass Prism SPIR-V + WebGL2 GLSL ES 3.00 validation");
        assert_eq!(multi.binding_count, 6);
        assert_eq!(multi.entry_points, report.entry_points);
        let spv = multi.spirv_words.as_ref().expect("SPIR-V binary emitted");
        assert_eq!(spv.first().copied(), Some(0x0723_0203));
        assert!(spv.len() > 100);
        assert_eq!(multi.glsl_es300_sources.len(), 2);
        for glsl in &multi.glsl_es300_sources {
            assert!(
                glsl.source.starts_with("#version 300 es"),
                "GLSL ES 3.00 output for `{}` missing #version 300 es",
                glsl.entry_point
            );
        }

        // 3. Real Prism Layouter ABI verification against Rust 16-byte-aligned POD layouts
        let u_layout = verify_wgsl_struct_layout(
            OVERLAY_CHART_HDR_CMYK_WGSL,
            "OverlayCompositorUniforms",
            core::mem::size_of::<OverlayCompositorUniformsPod>(),
            core::mem::align_of::<OverlayCompositorUniformsPod>(),
            &[
                ("counts_modes", core::mem::offset_of!(OverlayCompositorUniformsPod, counts_modes)),
                ("flags_frame", core::mem::offset_of!(OverlayCompositorUniformsPod, flags_frame)),
                ("viewport_px_inv", core::mem::offset_of!(OverlayCompositorUniformsPod, viewport_px_inv)),
                ("hdr_cmyk_dither", core::mem::offset_of!(OverlayCompositorUniformsPod, hdr_cmyk_dither)),
                ("safe_zone_halo", core::mem::offset_of!(OverlayCompositorUniformsPod, safe_zone_halo)),
                ("chart_bounds_uv", core::mem::offset_of!(OverlayCompositorUniformsPod, chart_bounds_uv)),
                ("chart_stroke_rgba", core::mem::offset_of!(OverlayCompositorUniformsPod, chart_stroke_rgba)),
                ("chart_fill_rgba", core::mem::offset_of!(OverlayCompositorUniformsPod, chart_fill_rgba)),
                ("safe_zone_rgba", core::mem::offset_of!(OverlayCompositorUniformsPod, safe_zone_rgba)),
                ("grade_gcr_params", core::mem::offset_of!(OverlayCompositorUniformsPod, grade_gcr_params)),
            ],
        )
        .expect("OverlayCompositorUniforms WGSL layout must match 160-byte POD");
        assert_eq!(u_layout.size, 160);
        assert_eq!(u_layout.align, 16);

        let bar_layout = verify_wgsl_struct_layout(
            OVERLAY_CHART_HDR_CMYK_WGSL,
            "OverlayChartBar",
            core::mem::size_of::<OverlayChartBarPod>(),
            core::mem::align_of::<OverlayChartBarPod>(),
            &[
                ("rect_uv", core::mem::offset_of!(OverlayChartBarPod, rect_uv)),
                ("color_rgba", core::mem::offset_of!(OverlayChartBarPod, color_rgba)),
            ],
        )
        .expect("OverlayChartBar WGSL layout must match 32-byte POD");
        assert_eq!(bar_layout.size, 32);
        assert_eq!(bar_layout.align, 16);

        let callout_layout = verify_wgsl_struct_layout(
            OVERLAY_CHART_HDR_CMYK_WGSL,
            "OverlayCalloutBox",
            core::mem::size_of::<OverlayCalloutBoxPod>(),
            core::mem::align_of::<OverlayCalloutBoxPod>(),
            &[
                ("box_uv", core::mem::offset_of!(OverlayCalloutBoxPod, box_uv)),
                ("anchor_corner", core::mem::offset_of!(OverlayCalloutBoxPod, anchor_corner)),
                ("bg_rgba", core::mem::offset_of!(OverlayCalloutBoxPod, bg_rgba)),
                ("border_rgba", core::mem::offset_of!(OverlayCalloutBoxPod, border_rgba)),
            ],
        )
        .expect("OverlayCalloutBox WGSL layout must match 64-byte POD");
        assert_eq!(callout_layout.size, 64);
        assert_eq!(callout_layout.align, 16);

        // 4. Verify std140 uniform block layout via etalon_render::prism_webgl2
        let struct_start = OVERLAY_CHART_HDR_CMYK_WGSL
            .find("struct OverlayCompositorUniforms")
            .expect("uniform struct start");
        let struct_end = OVERLAY_CHART_HDR_CMYK_WGSL[struct_start..]
            .find("};")
            .expect("uniform struct end")
            + struct_start
            + 2;
        let std140_members = std140_layout(&OVERLAY_CHART_HDR_CMYK_WGSL[struct_start..struct_end])
            .expect("etalon_render std140_layout must parse OverlayCompositorUniforms");
        assert_eq!(std140_members.len(), 10);
        for (idx, m) in std140_members.iter().enumerate() {
            assert_eq!(m.offset, (idx as u32) * 16);
            assert_eq!(m.size, 16);
            assert_eq!(m.align, 16);
        }

        // 5. Negative fail-closed validator checks proving malformed WGSL is rejected
        assert!(
            validate_wgsl("fn broken_wgsl(").is_err(),
            "malformed WGSL syntax must fail Prism parse"
        );
        assert!(
            validate_wgsl("@compute @workgroup_size(1) fn bad_types() { let x: u32 = 1.5; }")
                .is_err(),
            "WGSL type mismatch must fail Prism IR validator"
        );

        assert!(!OVERLAY_CHART_HDR_CMYK_WGSL.to_ascii_lowercase().contains("sovereign"));
    }

    #[test]
    fn chart_callout_and_safe_zone_compositing_produces_nontrivial_deltas_and_wcag_aaa() {
        let w = 160u32;
        let h = 90u32;
        let base = vec![[0.14f32, 0.18, 0.22, 1.0]; (w * h) as usize];
        let spec = OverlaySpec {
            charts: vec![ChartSeriesOverlay {
                id: "stream_temp".into(),
                kind: ChartOverlayKind::BarAndLine,
                bounds_uv: [0.06, 0.50, 0.48, 0.90],
                values: vec![12.0, 24.0, 18.0, 31.0, 27.0],
                ..ChartSeriesOverlay::default()
            }],
            callouts: vec![CalloutBoxOverlay {
                id: "riparian_callout".into(),
                title: "CANOPY COOLING".into(),
                body: "-3.4 K PEAK".into(),
                box_uv: [0.52, 0.12, 0.94, 0.46],
                anchor_uv: Some([0.36, 0.58]),
                text_rgba_linear: [0.16, 0.17, 0.19, 1.0],
                bg_rgba_linear: [0.02, 0.03, 0.05, 0.92],
                enforce_wcag_aaa: true,
                ..CalloutBoxOverlay::default()
            }],
            safe_zone: SafeZoneOverlaySpec::default(),
            ..OverlaySpec::default()
        };

        let mut frame = base.clone();
        let metrics = composite_overlays_rgba_f32_in_place(w, h, &mut frame, &spec)
            .expect("composite overlays");
        assert!(
            metrics.pixels_modified > 2000,
            "expected substantive pixel deltas from chart/callout/safe-zone overlays, got {}",
            metrics.pixels_modified
        );
        assert!(metrics.wcag_aaa_compliant);
        assert!(
            metrics.min_wcag_contrast_ratio >= 7.0,
            "WCAG-AAA contrast must be >= 7.0, got {}",
            metrics.min_wcag_contrast_ratio
        );
    }

    #[test]
    fn pq_st2084_hlg_bt2100_roundtrip_and_bt2020_soft_clip_are_accurate() {
        let ref_nits = 100.0f32;
        for &val in &[0.0f32, 0.05, 0.18, 0.5, 1.0, 4.0, 12.0, 50.0] {
            let lin = [val, val * 0.65, val * 0.25];
            let pq = linear_to_pq_st2084(lin, ref_nits);
            let back = pq_st2084_to_linear(pq, ref_nits);
            for c in 0..3 {
                assert!(
                    (back[c] - lin[c]).abs() <= 1.0e-4 * (1.0 + lin[c]),
                    "PQ roundtrip drift at {val}: in={} out={}",
                    lin[c],
                    back[c]
                );
            }
        }

        for &val in &[0.0f32, 0.02, 0.0833, 0.25, 0.6, 0.95] {
            let lin = [val, (val * 0.8).min(1.0), (val * 0.4).min(1.0)];
            let hlg = linear_to_hlg_bt2100(lin);
            let back = hlg_bt2100_to_linear(hlg);
            for c in 0..3 {
                assert!(
                    (back[c] - lin[c]).abs() < 1.0e-5,
                    "HLG roundtrip drift at {val}: in={} out={}",
                    lin[c],
                    back[c]
                );
            }
        }

        // Pure Rec.2020 primary red must soft-clip cleanly into [0, 1]^3 with positive luminance
        let clipped_red = linear_bt2020_to_bt709_soft_clip([1.0, 0.0, 0.0]);
        for c in clipped_red {
            assert!((0.0..=1.0).contains(&c));
        }
        assert!(clipped_red[0] > 0.85 && clipped_red[0] > clipped_red[1]);

        // In-gamut BT.709 color round-trips accurately through BT.2020 -> soft-clip BT.709
        let srgb_in = [0.28f32, 0.54, 0.37];
        let back_709 = linear_bt2020_to_bt709_soft_clip(linear_bt709_to_bt2020(srgb_in));
        for c in 0..3 {
            assert!((back_709[c] - srgb_in[c]).abs() < 1.0e-4);
        }
    }

    #[test]
    fn cmyk_u8_conversion_enforces_tac_le_300_across_extreme_colors() {
        let test_colors = [
            [0.0, 0.0, 0.0, 1.0],
            [1.0, 1.0, 1.0, 1.0],
            [1.0, 0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0, 1.0],
            [0.0, 0.0, 1.0, 1.0],
            [0.01, 0.01, 0.01, 1.0],
            [0.02, 0.01, 0.03, 1.0],
            [0.45, 0.12, 0.88, 1.0],
            [2.4, 0.0, 0.2, 1.0],
        ];
        let cmyk_bytes = convert_linear_rgb_to_cmyk_u8_tac300(&test_colors, 3.0);
        assert_eq!(cmyk_bytes.len(), test_colors.len() * 4);
        for px in cmyk_bytes.chunks_exact(4) {
            let sum = u16::from(px[0]) + u16::from(px[1]) + u16::from(px[2]) + u16::from(px[3]);
            assert!(
                sum <= 765,
                "CMYK8 TAC violated 300% ceiling (sum={sum} > 765): {px:?}"
            );
        }
    }
}
