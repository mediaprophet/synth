// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::studio_story::studio_vfx_grade::linear_srgb_to_oklab;
use qualia_core_db::story_bible::AudiencePresetKind;
use serde::{Deserialize, Serialize};

use super::profile::WCAG_AAA_CONTRAST_MIN;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OklchColor {
    pub l: f64,
    pub c: f64,
    pub h_deg: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OklchWcagAaaPair {
    pub role: String,
    pub foreground_oklch: OklchColor,
    pub background_oklch: OklchColor,
    pub accent_oklch: OklchColor,
    pub foreground_linear_srgb: [f32; 3],
    pub background_linear_srgb: [f32; 3],
    pub accent_linear_srgb: [f32; 3],
    pub foreground_srgb_hex: String,
    pub background_srgb_hex: String,
    pub accent_srgb_hex: String,
    pub contrast_ratio: f64,
    pub accent_contrast_ratio: f64,
    pub wcag_aaa_verified: bool,
}

pub fn oklch_to_oklab(c: OklchColor) -> [f64; 3] {
    let rad = c.h_deg.to_radians();
    [c.l, c.c * rad.cos(), c.c * rad.sin()]
}

pub fn oklab_to_linear_srgb_unclamped(lab: [f64; 3]) -> [f64; 3] {
    let l_ = lab[0] + 0.3963377774 * lab[1] + 0.2158037573 * lab[2];
    let m_ = lab[0] - 0.1055613458 * lab[1] - 0.0638541728 * lab[2];
    let s_ = lab[0] - 0.0894841775 * lab[1] - 1.2914855480 * lab[2];
    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;
    [
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    ]
}

fn in_unit_srgb_gamut(rgb: [f64; 3]) -> bool {
    rgb[0] >= -1.0e-6
        && rgb[0] <= 1.0 + 1.0e-6
        && rgb[1] >= -1.0e-6
        && rgb[1] <= 1.0 + 1.0e-6
        && rgb[2] >= -1.0e-6
        && rgb[2] <= 1.0 + 1.0e-6
}

pub fn gamut_map_oklch_to_linear_srgb(color: OklchColor) -> (OklchColor, [f32; 3]) {
    let l = color.l.clamp(0.0, 1.0);
    let h = color.h_deg.rem_euclid(360.0);
    let req_c = color.c.max(0.0);

    if l <= 1.0e-6 {
        return (
            OklchColor {
                l: 0.0,
                c: 0.0,
                h_deg: h,
            },
            [0.0, 0.0, 0.0],
        );
    }
    if l >= 1.0 - 1.0e-6 {
        return (
            OklchColor {
                l: 1.0,
                c: 0.0,
                h_deg: h,
            },
            [1.0, 1.0, 1.0],
        );
    }

    let raw = oklab_to_linear_srgb_unclamped(oklch_to_oklab(OklchColor { l, c: req_c, h_deg: h }));
    if in_unit_srgb_gamut(raw) {
        let lin = [
            raw[0].clamp(0.0, 1.0) as f32,
            raw[1].clamp(0.0, 1.0) as f32,
            raw[2].clamp(0.0, 1.0) as f32,
        ];
        let _ = linear_srgb_to_oklab(lin);
        return (OklchColor { l, c: req_c, h_deg: h }, lin);
    }

    let mut lo = 0.0f64;
    let mut hi = req_c;
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        let probe = oklab_to_linear_srgb_unclamped(oklch_to_oklab(OklchColor {
            l,
            c: mid,
            h_deg: h,
        }));
        if in_unit_srgb_gamut(probe) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let mapped_raw =
        oklab_to_linear_srgb_unclamped(oklch_to_oklab(OklchColor { l, c: lo, h_deg: h }));
    let lin = [
        mapped_raw[0].clamp(0.0, 1.0) as f32,
        mapped_raw[1].clamp(0.0, 1.0) as f32,
        mapped_raw[2].clamp(0.0, 1.0) as f32,
    ];
    let _ = linear_srgb_to_oklab(lin);
    (OklchColor { l, c: lo, h_deg: h }, lin)
}

pub fn linear_srgb_to_srgb_u8(lin: [f32; 3]) -> [u8; 3] {
    let encode = |u: f32| -> u8 {
        let c = f64::from(u.clamp(0.0, 1.0));
        let srgb = if c <= 0.0031308 {
            12.92 * c
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (srgb.clamp(0.0, 1.0) * 255.0).round() as u8
    };
    [encode(lin[0]), encode(lin[1]), encode(lin[2])]
}

pub fn srgb_u8_to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

pub fn wcag_relative_luminance_from_srgb_u8(rgb: [u8; 3]) -> f64 {
    let linearize = |v: u8| -> f64 {
        let s = f64::from(v) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    let r = linearize(rgb[0]);
    let g = linearize(rgb[1]);
    let b = linearize(rgb[2]);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub fn wcag_contrast_ratio_srgb_u8(fg: [u8; 3], bg: [u8; 3]) -> f64 {
    let y1 = wcag_relative_luminance_from_srgb_u8(fg);
    let y2 = wcag_relative_luminance_from_srgb_u8(bg);
    let (hi, lo) = if y1 >= y2 { (y1, y2) } else { (y2, y1) };
    (hi + 0.05) / (lo + 0.05)
}

fn solve_oklch_foreground_against_bg(
    hue_deg: f64,
    desired_chroma: f64,
    bg_u8: [u8; 3],
    prefer_light_fg: bool,
    target_min_contrast: f64,
) -> Option<(OklchColor, [f32; 3], [u8; 3], f64)> {
    let mut best: Option<(OklchColor, [f32; 3], [u8; 3], f64)> = None;
    let chroma_scales = [1.0, 0.75, 0.5, 0.25, 0.0];

    for scale in chroma_scales {
        let c = desired_chroma * scale;
        let steps = 80usize;
        for step in 0..=steps {
            let t = (step as f64) / (steps as f64);
            let l = if prefer_light_fg {
                0.76 + t * 0.235
            } else {
                0.46 - t * 0.44
            };
            let (mapped, lin) = gamut_map_oklch_to_linear_srgb(OklchColor {
                l,
                c,
                h_deg: hue_deg,
            });
            let u8_rgb = linear_srgb_to_srgb_u8(lin);
            let cr = wcag_contrast_ratio_srgb_u8(u8_rgb, bg_u8);
            if cr >= target_min_contrast {
                return Some((mapped, lin, u8_rgb, cr));
            }
            if cr >= WCAG_AAA_CONTRAST_MIN {
                let replace = match &best {
                    Some((_, _, _, best_cr)) => cr > *best_cr,
                    None => true,
                };
                if replace {
                    best = Some((mapped, lin, u8_rgb, cr));
                }
            }
        }
    }
    best
}

#[allow(clippy::too_many_arguments)]
pub fn solve_oklch_wcag_aaa_pair(
    role: &str,
    fg_hue_deg: f64,
    fg_chroma: f64,
    bg_l: f64,
    bg_chroma: f64,
    bg_hue_deg: f64,
    accent_hue_deg: f64,
    accent_chroma: f64,
    dark_background: bool,
) -> Result<OklchWcagAaaPair, String> {
    let (bg_oklch, bg_lin) = gamut_map_oklch_to_linear_srgb(OklchColor {
        l: bg_l,
        c: bg_chroma,
        h_deg: bg_hue_deg,
    });
    let bg_u8 = linear_srgb_to_srgb_u8(bg_lin);

    let (fg_oklch, fg_lin, fg_u8, fg_cr) = solve_oklch_foreground_against_bg(
        fg_hue_deg,
        fg_chroma,
        bg_u8,
        dark_background,
        9.0,
    )
    .ok_or_else(|| {
        format!(
            "cannot achieve WCAG-AAA >= 7.0:1 foreground contrast on background {} for `{role}`",
            srgb_u8_to_hex(bg_u8)
        )
    })?;

    let (ac_oklch, ac_lin, ac_u8, ac_cr) = solve_oklch_foreground_against_bg(
        accent_hue_deg,
        accent_chroma,
        bg_u8,
        dark_background,
        7.35,
    )
    .ok_or_else(|| {
        format!(
            "cannot achieve WCAG-AAA >= 7.0:1 accent contrast on background {} for `{role}`",
            srgb_u8_to_hex(bg_u8)
        )
    })?;

    Ok(OklchWcagAaaPair {
        role: role.to_string(),
        foreground_oklch: fg_oklch,
        background_oklch: bg_oklch,
        accent_oklch: ac_oklch,
        foreground_linear_srgb: fg_lin,
        background_linear_srgb: bg_lin,
        accent_linear_srgb: ac_lin,
        foreground_srgb_hex: srgb_u8_to_hex(fg_u8),
        background_srgb_hex: srgb_u8_to_hex(bg_u8),
        accent_srgb_hex: srgb_u8_to_hex(ac_u8),
        contrast_ratio: fg_cr,
        accent_contrast_ratio: ac_cr,
        wcag_aaa_verified: fg_cr >= WCAG_AAA_CONTRAST_MIN && ac_cr >= WCAG_AAA_CONTRAST_MIN,
    })
}

pub(super) fn build_preset_contrast_pair(
    preset: AudiencePresetKind,
    role: &str,
    series_idx: usize,
) -> Result<OklchWcagAaaPair, String> {
    // Okabe-Ito-derived CVD-safe Oklch hues spaced for distinct series readability
    let series_hues = [205.0, 148.0, 52.0, 312.0, 260.0, 95.0];
    let accent_hue = series_hues[series_idx % series_hues.len()];
    match preset {
        AudiencePresetKind::EarlyChildhood => solve_oklch_wcag_aaa_pair(
            role,
            252.0,
            0.03,
            0.975,
            0.015,
            88.0,
            accent_hue,
            0.13,
            false,
        ),
        AudiencePresetKind::CitizenExplainer => solve_oklch_wcag_aaa_pair(
            role,
            188.0,
            0.02,
            0.18,
            0.022,
            232.0,
            accent_hue,
            0.12,
            true,
        ),
        AudiencePresetKind::PractitionerTechnician => solve_oklch_wcag_aaa_pair(
            role,
            205.0,
            0.018,
            0.15,
            0.016,
            242.0,
            accent_hue,
            0.14,
            true,
        ),
        AudiencePresetKind::ExecutiveBrief => solve_oklch_wcag_aaa_pair(
            role,
            248.0,
            0.025,
            0.97,
            0.010,
            95.0,
            accent_hue,
            0.12,
            false,
        ),
        AudiencePresetKind::TraumaSafe => solve_oklch_wcag_aaa_pair(
            role,
            185.0,
            0.014,
            0.21,
            0.012,
            220.0,
            accent_hue,
            0.075,
            true,
        ),
    }
}
