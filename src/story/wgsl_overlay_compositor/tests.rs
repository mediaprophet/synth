// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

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

    assert!(!OVERLAY_CHART_HDR_CMYK_WGSL
        .to_ascii_lowercase()
        .contains(concat!("sover", "eign")));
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
