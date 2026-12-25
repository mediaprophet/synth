// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! WGSL Vector Chart / Callout / Safe-Zone Overlay Compositor, HDR10 PQ/HLG & BT.2020->BT.709
//! Gamut Mapper, and Calibrated UCR/GCR CMYK8 (`TAC <= 300%`) Raster Converter (`WP-R9-04`).

mod color_science;
mod compositor;
mod pass_callouts_safe;
mod pass_charts;
mod sdf_text;
mod shader;
mod types;

#[cfg(test)]
mod tests;

pub use color_science::{
    convert_linear_rgb_to_cmyk_u8_tac300, hlg_bt2100_to_linear, linear_bt2020_to_bt709_soft_clip,
    linear_bt709_to_bt2020, linear_rgb_pixel_to_cmyk_f32_tac300,
    linear_rgb_pixel_to_cmyk_u8_tac300, linear_srgb_to_srgb_f32, linear_to_hlg_bt2100,
    linear_to_pq_st2084, pq_st2084_to_linear, solve_wcag_aaa_halo_pair, srgb_f32_to_linear,
    wcag_contrast_ratio_linear, wcag_relative_luminance_linear,
};
pub use compositor::{
    composite_overlays_rgba_f32, composite_overlays_rgba_f32_in_place, render_scene_panel_rgba_f32,
};
pub use shader::OVERLAY_CHART_HDR_CMYK_WGSL;
pub use types::{
    CalloutBoxOverlay, ChartOverlayKind, ChartSeriesOverlay, HdrTransferMode,
    OverlayCompositeMetrics, OverlaySpec, SafeZoneOverlaySpec, TonemapCurve,
};
