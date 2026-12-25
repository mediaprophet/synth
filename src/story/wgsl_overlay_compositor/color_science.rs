// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::studio_story::studio_vfx_grade::{
    linear_srgb_to_oklab, oklab_to_linear_srgb,
};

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
pub(super) fn tonemap_pbr_neutral_cpu(c_in: [f32; 3]) -> [f32; 3] {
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
pub(super) fn tonemap_aces_cpu(c_in: [f32; 3]) -> [f32; 3] {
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
pub(super) fn tonemap_agx_cpu(c_in: [f32; 3]) -> [f32; 3] {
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
