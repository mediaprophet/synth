// Etalon / Synth Overlay Compositor: Vector Charts + WCAG-AAA Callouts + HDR10 PQ/HLG + CMYK TAC<=300%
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
