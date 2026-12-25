// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::studio_story::studio_vfx_grade::{
    linear_srgb_to_oklab, oklab_to_linear_srgb,
};

use super::color_science::solve_wcag_aaa_halo_pair;
use super::sdf_text::{aa_cov_px, blend_over_linear, sd_rounded_rect_px, sd_segment_px};
use super::types::{ChartOverlayKind, ChartSeriesOverlay};

pub(super) fn composite_chart_series_pass(
    w: usize,
    h: usize,
    frame_rgba: &mut [[f32; 4]],
    charts: &[ChartSeriesOverlay],
    halo_w: f32,
    min_target_cr: f64,
    min_cr_seen: &mut f64,
) {
    let w_f = w as f32;
    let h_f = h as f32;

    for chart in charts {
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
        *min_cr_seen = min_cr_seen.min(fill_cr).min(stroke_cr);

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
}
