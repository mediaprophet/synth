use super::*;

#[test]
fn radiance_color_masks_luts_photo_develop_and_psd_roundtrip() {
    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let mut session = registry
        .session("files", vec![], ProductionLimits::default())
        .unwrap();
    let source = r#"
        requires [capability("capability.invoke")];
        let base = capability.invoke("hypermedia.radiance.render_vector", {
            width: 64, height: 64,
            layers: [
                {
                    path: "M 0 0 L 64 0 L 64 64 L 0 64 Z",
                    fill: [24, 32, 48, 255]
                },
                {
                    path: "M 12 12 L 52 12 L 52 52 L 12 52 Z",
                    fill: [220, 120, 60, 255]
                }
            ]
        });
        let overlayShape = capability.invoke("hypermedia.radiance.render_vector", {
            width: 64, height: 64,
            layers: [
                {
                    path: "M 20 20 L 44 20 L 44 44 L 20 44 Z",
                    fill: [80, 200, 250, 255]
                }
            ]
        });
        let borderMask = capability.invoke("hypermedia.radiance.modify_mask", {
            image: overlayShape,
            mode: "border",
            radius: 2.0,
            channel: "alpha"
        });
        let developed = capability.invoke("hypermedia.radiance.develop_photo", {
            image: base,
            exposure: 0.25,
            temperature: 0.1,
            highlights: -0.15,
            shadows: 0.2,
            clarity: 0.2,
            vibrance: 0.15,
            denoise: 0.2
        });
        let graded = capability.invoke("hypermedia.radiance.grade_color", {
            image: developed,
            working_space: "rec709",
            lift: [0.02, 0.0, -0.02],
            gamma: [1.0, 1.0, 1.0],
            gain: [1.05, 1.0, 0.98],
            contrast: 1.1,
            saturation: 1.08
        });
        let lutApplied = capability.invoke("hypermedia.radiance.apply_lut", {
            image: graded,
            preset: "cool-teal-orange",
            intensity: 0.75
        });
        let pqImg = capability.invoke("hypermedia.radiance.convert_transfer", {
            image: lutApplied,
            source_transfer: "srgb",
            target_transfer: "pq"
        });
        let srgbImg = capability.invoke("hypermedia.radiance.convert_transfer", {
            image: pqImg,
            source_transfer: "pq",
            target_transfer: "srgb"
        });
        let psdFile = capability.invoke("hypermedia.radiance.encode_psd", {
            width: 64,
            height: 64,
            layers: [
                {name: "Background", image: srgbImg, opacity: 1.0},
                {name: "MaskBorder", image: borderMask, opacity: 0.85}
            ]
        });
        let reimportedComposite = capability.invoke("hypermedia.radiance.import_psd", {
            input: psdFile
        });
        let reimportedLayer1 = capability.invoke("hypermedia.radiance.import_psd", {
            input: psdFile,
            layer_index: 1
        });
        let compPng = capability.invoke("hypermedia.radiance.encode_rgba_png", {image: reimportedComposite});
        let layerPng = capability.invoke("hypermedia.radiance.encode_rgba_png", {image: reimportedLayer1});
        let asset = {files: [
            {key: "studio.psd", resource: psdFile},
            {key: "composite.png", resource: compPng},
            {key: "layer1.png", resource: layerPng}
        ]};
    "#;
    session.submit(source, &cancel).unwrap();
    let candidate = session.candidate().unwrap();
    assert_eq!(candidate.outputs().len(), 3);
    let psd_bytes = &candidate
        .outputs()
        .iter()
        .find(|r| r.key == "studio.psd")
        .unwrap()
        .bytes;
    assert_eq!(&psd_bytes[..4], b"8BPS");
}
