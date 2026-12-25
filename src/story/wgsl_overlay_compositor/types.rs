// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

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
