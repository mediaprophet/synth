use super::*;

#[test]
fn locus_glyph_and_layout_morphisms_produce_webizen_studio_design_pack() {
    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let mut session = registry
        .session("files", vec![], ProductionLimits::default())
        .unwrap();
    let source = r#"
        requires [capability("capability.invoke")];
        let splineLocus = capability.invoke("hypermedia.locus.spline", {
            points: [[0, 0], [40, 0], [40, 40], [0, 40]],
            closed: true,
            tolerance: 1.0
        });
        let offsetLocus = capability.invoke("hypermedia.locus.offset", {
            profile: splineLocus,
            distance: 4.0,
            miter_limit: 4.0
        });
        let strokeLocus = capability.invoke("hypermedia.locus.stroke_to_locus", {
            points: [[-10, 20], [50, 20]],
            width: 8.0,
            closed: false
        });
        let baseBox = capability.invoke("hypermedia.locus.construct", {
            shape: "polygon",
            points: [[0, 0], [40, 0], [40, 40], [0, 40]]
        });
        let unionRes = capability.invoke("hypermedia.locus.boolean", {
            a: baseBox,
            b: strokeLocus,
            op: "union"
        });
        let locusSvg = capability.invoke("hypermedia.locus.project_svg", {
            profile: unionRes.profile,
            fill: [56, 189, 248, 255]
        });

        let metrics = capability.invoke("hypermedia.glyph.measure_bounds", {
            text: "Webizen Studio Ω-10D",
            font_size: 24.0,
            line_height: 1.25,
            tracking: 0.02
        });
        let shaped = capability.invoke("hypermedia.glyph.shape_to_svg_path", {
            text: "QualiaDB Δ→Ω",
            origin_x: 8.0,
            origin_y: 8.0,
            font_size: 20.0
        });
        let glyphSvg = capability.invoke("hypermedia.glyph.project_svg", {
            text: "Webizen Desktop UI",
            font_size: 22.0,
            color: [56, 189, 248, 255],
            background: [15, 21, 31, 255]
        });
        let glyphRgba = capability.invoke("hypermedia.glyph.rasterize_rgba", {
            text: "SYNTH + POET",
            width: 240,
            height: 64,
            origin_x: 12.0,
            origin_y: 16.0,
            font_size: 22.0,
            color: [234, 241, 248, 255],
            background: [16, 24, 38, 255],
            stroke_width: 2.2
        });
        let glyphPng = capability.invoke("hypermedia.radiance.encode_rgba_png", {image: glyphRgba});

        let solved = capability.invoke("hypermedia.layout.solve_box_tree", {
            width: 640.0,
            height: 360.0,
            direction: "column",
            padding: 16.0,
            gap: 12.0,
            grid_columns: 2,
            boxes: [
                {id: "nav", role: "header", label: "WEBIZEN STUDIO", state: "default"},
                {id: "tools", role: "panel", label: "ONTOLOGY GRAPH", state: "focus"},
                {id: "viewport", role: "canvas", label: "10D MANIFOLD VIEW", state: "active"},
                {id: "cta", role: "button", label: "PRODUCE HMC", state: "hover"}
            ]
        });
        let theme = capability.invoke("hypermedia.layout.bind_theme_scope", {
            scope: "app",
            mode: "holosonic-dark",
            corner_radius: 10.0
        });
        let uiSheetRgba = capability.invoke("hypermedia.layout.render_ui_sheet", {
            layout: solved,
            theme: theme,
            scale: 1.0
        });
        let uiSheetPng = capability.invoke("hypermedia.radiance.encode_rgba_png", {image: uiSheetRgba});
        let uiSheetSvg = capability.invoke("hypermedia.layout.project_ui_svg", {
            layout: solved,
            theme: theme,
            scale: 1.0
        });
        let gallery = capability.invoke("hypermedia.discourse.review_gallery", {
            title: "Wave 1 Webizen Design Pack",
            files: [
                {name: "locus.svg", resource: locusSvg},
                {name: "glyph.svg", resource: glyphSvg},
                {name: "glyph.png", resource: glyphPng},
                {name: "ui-sheet.png", resource: uiSheetPng},
                {name: "ui-sheet.svg", resource: uiSheetSvg}
            ]
        });
        let asset = {files: [
            {key: "locus.svg", resource: locusSvg},
            {key: "glyph.svg", resource: glyphSvg},
            {key: "glyph.png", resource: glyphPng},
            {key: "ui-sheet.png", resource: uiSheetPng},
            {key: "ui-sheet.svg", resource: uiSheetSvg},
            {key: "review.html", resource: gallery}
        ]};
    "#;
    session.submit(source, &cancel).unwrap();
    let candidate = session.candidate().unwrap();
    assert_eq!(candidate.outputs().len(), 6);
    let ui_svg = std::str::from_utf8(
        &candidate
            .outputs()
            .iter()
            .find(|r| r.key == "ui-sheet.svg")
            .unwrap()
            .bytes,
    )
    .unwrap();
    assert!(ui_svg.contains("--webizen-surface-bg:"));
    assert!(ui_svg.contains("WEBIZEN STUDIO"));
}
