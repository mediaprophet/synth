use super::*;

#[test]
fn shared_libraries_produce_native_assets_edit_and_replay_exactly() {
    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let mut session = registry
        .session("files", vec![], ProductionLimits::default())
        .unwrap();
    session.submit(EXAMPLE, &cancel).unwrap();
    let candidate = session.candidate().unwrap();
    let outputs = candidate.outputs();
    assert_eq!(outputs.len(), 9);
    let bytes = |key: &str| {
        outputs
            .iter()
            .find(|r| r.key == key)
            .unwrap()
            .bytes
            .as_slice()
    };
    let (rgb, w, h) = decode_png(bytes("frames/0000.png")).unwrap();
    assert_eq!((w, h), (256, 192));
    assert_eq!(&rgb[..3], &[18, 25, 36]);
    let i = (96 * 256 + 88) * 3;
    assert_eq!(&rgb[i..i + 3], &[248, 214, 31]);
    let (next, _, _) = decode_png(bytes("frames/0001.png")).unwrap();
    assert_ne!(rgb, next);
    // At 24 fps and 240 pixels/second, frame one moves the disc ten pixels.
    let moving_edge = (96 * 256 + 65) * 3;
    assert_eq!(&rgb[moving_edge..moving_edge + 3], &[248, 214, 31]);
    assert_eq!(&next[moving_edge..moving_edge + 3], &[36, 154, 180]);
    let (processed, _, _) = decode_png(bytes("processed.png")).unwrap();
    assert_ne!(rgb, processed);
    let (mask, _, _) = decode_png(bytes("mask.png")).unwrap();
    assert!(mask.contains(&255));
    assert!(mask.contains(&0));
    for key in ["extrusion.10d", "revolution.10d", "loft.10d"] {
        let mesh = decode_10d_mesh(bytes(key)).unwrap();
        assert!(!mesh.positions.is_empty());
        assert!(!mesh.triangles.is_empty());
        assert!(mesh
            .triangles
            .iter()
            .flatten()
            .all(|i| (*i as usize) < mesh.positions.len()));
        assert!(mesh.positions.iter().flatten().all(|v| v.is_finite()));
        assert!(mesh.min.iter().zip(mesh.max).all(|(a, b)| *a <= b));
        if key == "extrusion.10d" {
            let mut edges = std::collections::BTreeMap::new();
            for [a, b, c] in &mesh.triangles {
                for (u, v) in [(*a, *b), (*b, *c), (*c, *a)] {
                    *edges.entry((u.min(v), u.max(v))).or_insert(0usize) += 1;
                }
            }
            assert!(edges.values().all(|count| *count == 2));
            assert_eq!(
                mesh.positions.len() as isize - edges.len() as isize
                    + mesh.triangles.len() as isize,
                2
            );
        }
    }
    let wave = bytes("tone.wav");
    assert_eq!(&wave[..4], b"RIFF");
    assert_eq!(&wave[8..12], b"WAVE");
    assert_eq!(wave.len(), 44 + 12000 * 2);
    assert_eq!(u32::from_le_bytes(wave[24..28].try_into().unwrap()), 48000);
    let samples: Vec<_> = wave[44..]
        .chunks_exact(2)
        .map(|p| i16::from_le_bytes([p[0], p[1]]))
        .collect();
    assert!(samples.iter().any(|s| *s > 6000));
    assert!(samples.iter().all(|s| s.abs() < 6600));
    assert!(std::str::from_utf8(bytes("profile.svg"))
        .unwrap()
        .contains("<polygon"));
    let reopened = registry
        .reopen(candidate.bundle(), ProductionLimits::default(), &cancel)
        .unwrap();
    assert_eq!(reopened.candidate().unwrap().bundle(), candidate.bundle());
    let before = candidate.sha256();
    let edit=format!("{GRANT} let newer = capability.invoke(\"synth.profile.svg\", {{profile: disc}}); asset = {{files:[{{key:\"disc.svg\",resource:newer}}]}};");
    let edited = session.prepare_edit(&edit, &cancel).unwrap();
    assert_ne!(edited.candidate().unwrap().sha256(), before);
    assert_eq!(session.candidate().unwrap().sha256(), before);
    registry
        .reopen(
            edited.candidate().unwrap().bundle(),
            ProductionLimits::default(),
            &cancel,
        )
        .unwrap();
}

#[test]
fn retained_png_is_decoded_transformed_packaged_and_replayed() {
    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let rgb = [32, 64, 128, 200, 150, 100];
    let view =
        qualia_core_db::specialized_libs::computer_vision::cv::RgbView::new(2, 1, 6, &rgb).unwrap();
    let png =
        qualia_core_db::specialized_libs::computer_vision::cv::codecs::png_encode::encode_png(view)
            .unwrap();
    let mut session = registry
        .session(
            "files",
            vec![Resource {
                key: "input.png".into(),
                kind: "png".into(),
                bytes: png,
            }],
            ProductionLimits::default(),
        )
        .unwrap();
    session
        .submit(
            &format!(
                r#"{GRANT}
        let imported = capability.invoke("synth.image.import_png", {{input:"input.png"}});
        let brighter = capability.invoke("synth.image.exposure", {{image:imported,stops:1}});
        let encoded = capability.invoke("synth.image.png", {{image:brighter}});
        let asset = {{files:[{{key:"output.png",resource:encoded}}]}};"#
            ),
            &cancel,
        )
        .unwrap();
    let output = &session.candidate().unwrap().outputs()[0];
    let (out, w, h) = decode_png(&output.bytes).unwrap();
    assert_eq!((w, h), (2, 1));
    assert!(out.iter().zip(rgb).all(|(new, old)| *new > old));
    registry
        .reopen(
            session.candidate().unwrap().bundle(),
            ProductionLimits::default(),
            &cancel,
        )
        .unwrap();
}

#[test]
fn failed_effects_roll_back_artifacts_and_preserve_prior_candidate() {
    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let mut session = registry
        .session("files", vec![], ProductionLimits::default())
        .unwrap();
    session.submit(&format!(r#"{GRANT} let p=capability.invoke("synth.profile.create",{{shape:"circle",radius:2}}); let s=capability.invoke("synth.profile.svg",{{profile:p}}); let mut asset={{files:[{{key:"a.svg",resource:s}}]}};"#),&cancel).unwrap();
    let before = session.candidate().unwrap().sha256();
    for bad in [
        r#"let p2=capability.invoke("synth.profile.create",{shape:"circle",radius:3}); asset={files:[{key:"../escape.svg",resource:s}]};"#,
        r#"capability.invoke("filesystem.write",{});"#,
        r#"capability.invoke("synth.profile.svg",{profile:{handle:99,type:"profile"}});"#,
        r#"capability.invoke("synth.profile.svg",{profile:{handle:0,type:"image"}});"#,
        r#"capability.invoke("synth.image.render",{width:65536,height:2,layers:[]});"#,
        r#"capability.invoke("synth.audio.tone",{frequency:48000});"#,
        r#"capability.invoke("synth.timeline.frames",{numerator:1,denominator:1000000,count:256});"#,
        r#"capability.invoke("synth.profile.create",{shape:"circle",radius:2,typo:1});"#,
        r#"let concave=capability.invoke("synth.profile.create",{shape:"polygon",points:[[0,0],[4,0],[2,1],[4,4],[0,4]]}); capability.invoke("synth.mesh.extrude",{profile:concave,path:[[0,0,0],[0,0,2]],caps:true});"#,
    ] {
        assert!(
            session.submit(&format!("{GRANT}{bad}"), &cancel).is_err(),
            "{bad}"
        );
        assert_eq!(session.revision(), 1);
        assert_eq!(session.candidate().unwrap().sha256(), before);
    }
    // A failed cell must not leave an entry at the next handle index.
    assert!(session.submit(&format!(r#"{GRANT} capability.invoke("synth.profile.svg",{{profile:{{handle:2,type:"profile"}}}});"#),&cancel).is_err());
    cancel.store(true, Ordering::Release);
    assert!(session.submit("let no=1;", &cancel).is_err());
    assert_eq!(session.revision(), 1);
    let limits = ProductionLimits {
        asset_work_units: 10,
        ..ProductionLimits::default()
    };
    let mut bounded = registry.session("files", vec![], limits).unwrap();
    cancel.store(false, Ordering::Release);
    assert!(bounded
        .submit(
            &format!(r#"{GRANT} capability.invoke("synth.profile.create",{{shape:"circle"}});"#),
            &cancel
        )
        .is_err());
    assert_eq!(bounded.revision(), 0);
}

#[test]
fn categorical_morphisms_render_vector_compose_rgba_synthesize_surface_and_emit_gallery() {
    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let mut session = registry
        .session("files", vec![], ProductionLimits::default())
        .unwrap();
    let source = r#"
        requires [capability("capability.invoke")];
        let pbr = capability.invoke("hypermedia.surface.synthesize_maps", {
            side: 64, seed: 7, tint: [0.9, 0.95, 1.0], contrast: 0.25, relief: 0.003,
            bands: [8, 2], band_strength: 0.6, roughness: 0.4, metallic: 0.2
        });
        let badge = capability.invoke("hypermedia.radiance.render_vector", {
            width: 64, height: 64,
            layers: [
                {
                    path: "M 8 8 L 56 8 L 56 56 L 8 56 Z",
                    fill: {start: [8, 8], end: [56, 56], colors: [[24, 140, 210, 220], [12, 60, 120, 220]]},
                    stroke: [255, 255, 255, 255],
                    stroke_width: 2
                }
            ]
        });
        let filtered = capability.invoke("hypermedia.radiance.filter_rgba", {
            image: badge, operation: "sharpen", sigma: 1.0, amount: 0.5
        });
        let comp = capability.invoke("hypermedia.radiance.compose_rgba", {
            width: 64, height: 64,
            layers: [
                {image: pbr.colour, opacity: 1.0, mode: "normal"},
                {image: filtered, opacity: 0.9, mode: "screen"}
            ]
        });
        let compPng = capability.invoke("hypermedia.radiance.encode_rgba_png", {image: comp});
        let normPng = capability.invoke("hypermedia.radiance.encode_rgba_png", {image: pbr.normal});
        let ormPng = capability.invoke("hypermedia.radiance.encode_rgba_png", {image: pbr.orm});
        let gallery = capability.invoke("hypermedia.discourse.review_gallery", {
            title: "Categorical Asset Suite",
            files: [
                {name: "composite.png", resource: compPng},
                {name: "normal.png", resource: normPng},
                {name: "orm.png", resource: ormPng}
            ]
        });
        let asset = {files: [
            {key: "composite.png", resource: compPng},
            {key: "normal.png", resource: normPng},
            {key: "orm.png", resource: ormPng},
            {key: "review.html", resource: gallery}
        ]};
    "#;
    session.submit(source, &cancel).unwrap();
    let candidate = session.candidate().unwrap();
    assert_eq!(candidate.outputs().len(), 4);
    let html = std::str::from_utf8(
        &candidate
            .outputs()
            .iter()
            .find(|r| r.key == "review.html")
            .unwrap()
            .bytes,
    )
    .unwrap();
    assert!(html.contains("Categorical Asset Suite"));
    assert!(html.contains("data:image/png;base64,"));
    let reopened = registry
        .reopen(candidate.bundle(), ProductionLimits::default(), &cancel)
        .unwrap();
    assert_eq!(reopened.candidate().unwrap().bundle(), candidate.bundle());
}
