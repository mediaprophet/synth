// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use crate::story::bible_and_script::ParsedSceneAst;
use crate::story::wgsl_overlay_compositor::{
    composite_overlays_rgba_f32, convert_linear_rgb_to_cmyk_u8_tac300,
    render_scene_panel_rgba_f32, CalloutBoxOverlay, ChartOverlayKind, ChartSeriesOverlay,
    OverlaySpec,
};

#[derive(Clone, Debug, PartialEq)]
pub struct PdfX4PanelArtwork {
    pub label: String,
    pub caption: String,
    pub width: u32,
    pub height: u32,
    pub rgba_linear: Vec<[f32; 4]>,
    pub chart_values: Vec<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PdfX4BuildSummary {
    pub bytes_len: usize,
    pub page_count: usize,
    pub image_xobject_count: usize,
    pub icc_profile_bytes: usize,
    pub max_measured_tac_pct: f32,
    pub pdf_version: String,
}

pub(super) struct PreparedCmykPanel {
    pub label: String,
    pub caption: String,
    pub width: u32,
    pub height: u32,
    pub cmyk_bytes: Vec<u8>,
    pub max_tac_pct: f32,
}

pub(super) struct PdfBuilder {
    pub objects: Vec<Vec<u8>>,
}

impl PdfBuilder {
    pub(super) fn new() -> Self {
        Self {
            objects: Vec::new(),
        }
    }

    pub(super) fn reserve(&mut self) -> usize {
        self.objects.push(Vec::new());
        self.objects.len()
    }

    pub(super) fn set(&mut self, obj_id: usize, data: Vec<u8>) {
        self.objects[obj_id - 1] = data;
    }

    pub(super) fn push(&mut self, data: Vec<u8>) -> usize {
        let id = self.reserve();
        self.set(id, data);
        id
    }
}

pub(super) fn pdf_stream_object(dict_inner: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {dict_inner} >>\nstream\n").into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

fn measure_max_tac_pct(cmyk_bytes: &[u8]) -> f32 {
    let mut max_sum = 0u16;
    for px in cmyk_bytes.chunks_exact(4) {
        let s = u16::from(px[0]) + u16::from(px[1]) + u16::from(px[2]) + u16::from(px[3]);
        max_sum = max_sum.max(s);
    }
    (f32::from(max_sum) / 255.0) * 100.0
}

pub(super) fn prepare_panels_from_scenes_and_artwork(
    title: &str,
    scenes: &[ParsedSceneAst],
    artwork_panels: &[PdfX4PanelArtwork],
) -> Result<Vec<PreparedCmykPanel>, String> {
    let mut prepared = Vec::new();
    if !artwork_panels.is_empty() {
        for (idx, art) in artwork_panels.iter().enumerate() {
            if art.width == 0 || art.height == 0 {
                return Err(format!("artwork panel `{}` has zero dimensions", art.label));
            }
            let expected = (art.width as usize)
                .checked_mul(art.height as usize)
                .ok_or_else(|| "artwork panel pixel count overflow".to_string())?;
            if art.rgba_linear.len() != expected {
                return Err(format!(
                    "artwork panel `{}` pixel count mismatch: expected {}, got {}",
                    art.label,
                    expected,
                    art.rgba_linear.len()
                ));
            }
            let mut spec = OverlaySpec::default();
            if !art.chart_values.is_empty() {
                spec.charts.push(ChartSeriesOverlay {
                    id: format!("panel_{idx}_chart"),
                    kind: ChartOverlayKind::BarAndLine,
                    values: art.chart_values.clone(),
                    ..ChartSeriesOverlay::default()
                });
            }
            if !art.label.is_empty() || !art.caption.is_empty() {
                spec.callouts.push(CalloutBoxOverlay {
                    id: format!("panel_{idx}_callout"),
                    title: art.label.chars().take(22).collect(),
                    body: art.caption.chars().take(24).collect(),
                    ..CalloutBoxOverlay::default()
                });
            }
            let composited =
                composite_overlays_rgba_f32(art.width, art.height, &art.rgba_linear, &spec)?;
            let cmyk_bytes = convert_linear_rgb_to_cmyk_u8_tac300(&composited, 3.0);
            let max_tac_pct = measure_max_tac_pct(&cmyk_bytes);
            if max_tac_pct > 300.01 {
                return Err(format!(
                    "artwork panel `{}` exceeded 300% CMYK TAC limit: {max_tac_pct:.2}%",
                    art.label
                ));
            }
            prepared.push(PreparedCmykPanel {
                label: art.label.clone(),
                caption: art.caption.clone(),
                width: art.width,
                height: art.height,
                cmyk_bytes,
                max_tac_pct,
            });
        }
        return Ok(prepared);
    }

    let panel_w = 128u32;
    let panel_h = 72u32;
    if scenes.is_empty() {
        for idx in 0..2 {
            let label = if idx == 0 {
                format!("{title} - PLATE 01")
            } else {
                format!("{title} - COLOPHON & SAFE-ZONE PROOF")
            };
            let caption = if idx == 0 {
                "PRIMARY STORYBOARD & QUANTITATIVE CHART".to_string()
            } else {
                "COATED FOGRA39 CMYK TAC<=300% CALIBRATION".to_string()
            };
            let rgba = render_scene_panel_rgba_f32(
                panel_w,
                panel_h,
                idx,
                &label,
                Some("SYNTH"),
                Some(&caption),
                &[0.32, 0.54, 0.78, 0.64, 0.89],
            );
            let cmyk_bytes = convert_linear_rgb_to_cmyk_u8_tac300(&rgba, 3.0);
            let max_tac_pct = measure_max_tac_pct(&cmyk_bytes);
            prepared.push(PreparedCmykPanel {
                label,
                caption,
                width: panel_w,
                height: panel_h,
                cmyk_bytes,
                max_tac_pct,
            });
        }
        return Ok(prepared);
    }

    for (idx, sc) in scenes.iter().enumerate() {
        let (spk_opt, line_opt) = match sc.dialogue_lines.first() {
            Some((s, l)) => (Some(s.as_str()), Some(l.as_str())),
            None => (None, None),
        };
        let chart_vals = vec![
            (sc.duration_seconds as f32).clamp(1.0, 20.0),
            (sc.dialogue_lines.len() as f32 + 1.0) * 2.5,
            (sc.camera_xz[0].abs() as f32 + 1.5) * 2.0,
            (sc.camera_xz[1].abs() as f32 + 1.0) * 2.2,
        ];
        let rgba = render_scene_panel_rgba_f32(
            panel_w,
            panel_h,
            idx,
            &sc.heading,
            spk_opt,
            line_opt,
            &chart_vals,
        );
        let cmyk_bytes = convert_linear_rgb_to_cmyk_u8_tac300(&rgba, 3.0);
        let max_tac_pct = measure_max_tac_pct(&cmyk_bytes);
        let caption = match (spk_opt, line_opt) {
            (Some(s), Some(l)) => format!("{s}: {l}"),
            _ => format!("Duration {:.1}s", sc.duration_seconds),
        };
        prepared.push(PreparedCmykPanel {
            label: sc.heading.clone(),
            caption,
            width: panel_w,
            height: panel_h,
            cmyk_bytes,
            max_tac_pct,
        });
    }

    // Guarantee at least 2 panels so even a 1-scene booklet emits >= 2 pages
    if prepared.len() == 1 {
        let sc = &scenes[0];
        let rgba = render_scene_panel_rgba_f32(
            panel_w,
            panel_h,
            1,
            "COLOPHON & SAFE-ZONE PROOF",
            Some("PROVENANCE"),
            Some(&sc.scene_id),
            &[0.45, 0.72, 0.85, 0.92],
        );
        let cmyk_bytes = convert_linear_rgb_to_cmyk_u8_tac300(&rgba, 3.0);
        let max_tac_pct = measure_max_tac_pct(&cmyk_bytes);
        prepared.push(PreparedCmykPanel {
            label: format!("{} - PROVENANCE & PRINT PROOF", sc.heading),
            caption: "FOGRA39 CMYK TAC<=300% + C2PA 2.1 QECP-87".to_string(),
            width: panel_w,
            height: panel_h,
            cmyk_bytes,
            max_tac_pct,
        });
    }

    Ok(prepared)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PdfPanelLayoutRect {
    pub draw_w: f32,
    pub aspect_h: f32,
    pub img_y: f32,
    pub card_y: f32,
    pub card_h: f32,
}

pub(super) fn compute_pdfx4_panel_layout(
    panels_per_page: usize,
    slot_idx: usize,
    panel_width: u32,
    panel_height: u32,
) -> PdfPanelLayoutRect {
    let panel_top = if panels_per_page == 1 {
        692.0f32
    } else if slot_idx == 0 {
        706.0f32
    } else {
        394.0f32
    };
    let draw_w = 540.0f32;
    let max_aspect_h = if panels_per_page == 2 {
        240.0f32
    } else {
        310.0f32
    };
    let aspect_h = (draw_w * (panel_height as f32) / (panel_width.max(1) as f32))
        .clamp(160.0, max_aspect_h);
    let img_y = panel_top - aspect_h;
    let card_h = 42.0f32;
    let card_y = img_y - 46.0;
    PdfPanelLayoutRect {
        draw_w,
        aspect_h,
        img_y,
        card_y,
        card_h,
    }
}
