use super::*;

#[test]
fn discourse_pdf_docx_pptx_and_chart_svg_pack() {
    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let mut session = registry
        .session("files", Vec::new(), ProductionLimits::default())
        .unwrap();
    let source = r##"
        requires [capability("capability.invoke")];
        let pdfDoc = capability.invoke("hypermedia.discourse.compile_pdf", {
            title: "QualiaDB Categorical Ontology Specification",
            author: "Synth + Poet Unified Engine",
            width_pt: 612.0,
            height_pt: 792.0,
            pages: [
                {
                    heading: "1. Objects and Morphisms",
                    lines: [
                        "Every asset production capability is a morphism f: Domain -> Codomain.",
                        "Zero -craft legacy names remain in canonical operation identifiers."
                    ],
                    rects: [
                        {x: 72.0, y: 640.0, width: 468.0, height: 4.0, fill_rgb: [0.23, 0.51, 0.96]}
                    ]
                }
            ]
        });

        let docxDoc = capability.invoke("hypermedia.discourse.compile_prose_docx", {
            title: "Webizen Studio Design Brief",
            sections: [
                {
                    heading: "Architecture Summary",
                    body: "Shared asset-production-vibe morphisms power both Synth and Poet."
                }
            ],
            table: [
                ["Category", "Native Container", "Morphism Count"],
                ["manifold", ".10d", "9"],
                ["electromagnetics", ".emf (Q42EMF64)", "3"],
                ["geodesy", ".m64 (m64\\0)", "3"]
            ]
        });

        let pptxDeck = capability.invoke("hypermedia.discourse.compile_deck_pptx", {
            title: "Hypermedia Production Review Deck",
            slides: [
                {
                    title: "Category-Theoretic Asset Pipeline",
                    bullets: [
                        "12 Canonical Categories across 2D, 3D, Spectral, Audio, and Discourse",
                        "68 Admitted Morphisms with 204 NQuin48 Parity Triples",
                        "Direct Etalon & QualiaDB Kernel Delegation"
                    ]
                }
            ]
        });

        let chartSvg = capability.invoke("hypermedia.discourse.render_chart_svg", {
            chart_type: "bar",
            title: "Morphism Distribution by Wave",
            width: 640,
            height: 360,
            labels: ["Wave 0", "Wave 1", "Wave 2", "Wave 3", "Wave 4", "Wave 5"],
            series: [
                {
                    name: "Cumulative Morphisms",
                    values: [26.0, 38.0, 45.0, 56.0, 64.0, 68.0],
                    color: "#38bdf8"
                }
            ]
        });

        let asset = {files: [
            {key: "ontology-spec.pdf", resource: pdfDoc},
            {key: "design-brief.docx", resource: docxDoc},
            {key: "review-deck.pptx", resource: pptxDeck},
            {key: "wave-chart.svg", resource: chartSvg}
        ]};
    "##;
    session.submit(source, &cancel).unwrap();
    let candidate = session.candidate().unwrap();
    assert_eq!(candidate.outputs().len(), 4);
    let pdf_bytes = &candidate
        .outputs()
        .iter()
        .find(|r| r.key == "ontology-spec.pdf")
        .unwrap()
        .bytes;
    assert!(pdf_bytes.starts_with(b"%PDF-1.7"));
    let docx_bytes = &candidate
        .outputs()
        .iter()
        .find(|r| r.key == "design-brief.docx")
        .unwrap()
        .bytes;
    assert_eq!(&docx_bytes[..4], b"PK\x03\x04");
    let pptx_bytes = &candidate
        .outputs()
        .iter()
        .find(|r| r.key == "review-deck.pptx")
        .unwrap()
        .bytes;
    assert_eq!(&pptx_bytes[..4], b"PK\x03\x04");
    let svg_bytes = &candidate
        .outputs()
        .iter()
        .find(|r| r.key == "wave-chart.svg")
        .unwrap()
        .bytes;
    let svg_str = std::str::from_utf8(svg_bytes).unwrap();
    assert!(svg_str.contains("<svg"));
    assert!(svg_str.contains("Morphism Distribution by Wave"));
}
