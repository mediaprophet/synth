// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::color_science::{
    linear_bt709_to_bt2020, linear_srgb_to_srgb_f32, linear_to_hlg_bt2100, linear_to_pq_st2084,
    solve_wcag_aaa_halo_pair, tonemap_aces_cpu, tonemap_agx_cpu, tonemap_pbr_neutral_cpu,
    wcag_contrast_ratio_linear,
};
use super::sdf_text::{
    aa_cov_px, blend_over_linear, draw_text_linear_rgba, sd_rounded_rect_px, sd_segment_px,
};
use super::types::{
    CalloutBoxOverlay, HdrTransferMode, OverlaySpec, SafeZoneOverlaySpec, TonemapCurve,
};

pub(super) fn composite_callout_boxes_pass(
    w: usize,
    h: usize,
    frame_rgba: &mut [[f32; 4]],
    callouts: &[CalloutBoxOverlay],
    halo_w: f32,
    min_target_cr: f64,
    min_cr_seen: &mut f64,
) {
    let w_f = w as f32;
    let h_f = h as f32;

    for callout in callouts {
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
        *min_cr_seen = min_cr_seen.min(text_cr).min(border_cr);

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
}

pub(super) fn composite_safe_zones_pass(
    w: usize,
    h: usize,
    frame_rgba: &mut [[f32; 4]],
    safe_zone: &SafeZoneOverlaySpec,
    halo_w: f32,
    min_target_cr: f64,
    min_cr_seen: &mut f64,
) {
    if !safe_zone.show_action_safe && !safe_zone.show_title_safe {
        return;
    }
    let w_f = w as f32;
    let h_f = h as f32;
    let (safe_fg, safe_halo, safe_cr) = solve_wcag_aaa_halo_pair(
        [
            safe_zone.line_rgba_linear[0],
            safe_zone.line_rgba_linear[1],
            safe_zone.line_rgba_linear[2],
        ],
        min_target_cr,
    );
    *min_cr_seen = min_cr_seen.min(safe_cr);
    let half_w = (safe_zone.stroke_width_px * 0.5).max(0.5);
    let m_act = safe_zone.action_safe_margin_uv.clamp(0.01, 0.25);
    let m_tit = safe_zone.title_safe_margin_uv.clamp(0.02, 0.35);

    for py in 0..h {
        let cy = py as f32 + 0.5;
        for px in 0..w {
            let cx = px as f32 + 0.5;
            let mut d_safe = f32::INFINITY;
            if safe_zone.show_action_safe {
                let sd = sd_rounded_rect_px(
                    [cx, cy],
                    [m_act * w_f, m_act * h_f],
                    [(1.0 - m_act) * w_f, (1.0 - m_act) * h_f],
                    1.0,
                );
                d_safe = d_safe.min(sd.abs());
            }
            if safe_zone.show_title_safe {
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
                        hc * 0.78 * safe_zone.line_rgba_linear[3],
                    );
                }
                let sc = aa_cov_px(d_safe - half_w);
                if sc > 1.0e-3 {
                    frame_rgba[idx] = blend_over_linear(
                        frame_rgba[idx],
                        safe_fg,
                        sc * safe_zone.line_rgba_linear[3],
                    );
                }
            }
        }
    }
}

pub(super) fn apply_tonemap_and_transfer_pass(frame_rgba: &mut [[f32; 4]], spec: &OverlaySpec) {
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
}
