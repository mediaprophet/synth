use super::*;

#[test]
fn manifold_pbr_10d_electromagnetics_emf_and_geodesy_m64_pack() {
    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let obj_text = b"v -1.0 -1.0 0.0\nv 1.0 -1.0 0.0\nv 1.0 1.0 0.0\nv -1.0 1.0 0.0\nv 0.0 0.0 2.0\nf 1 2 5\nf 2 3 5\nf 3 4 5\nf 4 1 5\nf 1 4 3\nf 1 3 2\n".to_vec();
    let mut session = registry
        .session(
            "files",
            vec![Resource {
                key: "pyramid.obj".into(),
                kind: "obj".into(),
                bytes: obj_text,
            }],
            ProductionLimits::for_quality_profile("production16").unwrap(),
        )
        .unwrap();
    let source = r#"
        requires [capability("capability.invoke")];
        let imported = capability.invoke("hypermedia.manifold.import_mesh", {
            input: "pyramid.obj",
            format: "obj"
        });
        let baseCircle = capability.invoke("hypermedia.locus.construct", {
            shape: "circle",
            radius: 1.5,
            segments: 16
        });
        let pillar = capability.invoke("hypermedia.manifold.extrude", {
            profile: baseCircle,
            path: [[0, 0, -1], [0, 0, 1]],
            caps: true
        });
        let unionMesh = capability.invoke("hypermedia.manifold.boolean_3d", {
            a: pillar,
            b: imported,
            op: "union",
            attribute_policy: "discard"
        });
        let simplified = capability.invoke("hypermedia.manifold.simplify", {
            mesh: unionMesh,
            target_triangles: 24,
            max_error: 0.5
        });
        let dxfDrawing = capability.invoke("hypermedia.manifold.project_dxf", {
            profile: baseCircle,
            mesh: simplified,
            layer: "CAD_MANIFOLD"
        });
        let pbr = capability.invoke("hypermedia.surface.synthesize_maps", {
            side: 32, seed: 11, tint: [0.85, 0.9, 1.0], contrast: 0.3, relief: 0.002,
            bands: [6, 2], band_strength: 0.5, roughness: 0.5, metallic: 0.3
        });
        let pbr10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {
            mesh: simplified,
            albedo: pbr.colour,
            topology: true,
            spatial_index: true
        });

        let emfVol = capability.invoke("hypermedia.electromagnetics.compile_emf", {
            origin: [0.0, 0.0, 0.0],
            voxel_size: 0.25,
            grid_dims: [2, 2, 1],
            epoch_s: 1700000000.0,
            sources: [
                {
                    position: [1.0, 1.0, 0.5],
                    e_amplitude: [120.0, 40.0, 0.0],
                    wavelength_nm: 532.0,
                    phase: 0.0,
                    stokes: [0.5, 0.2, 0.1]
                },
                {
                    position: [2.5, 2.0, 0.5],
                    e_amplitude: [0.0, 90.0, 30.0],
                    wavelength_nm: 650.0,
                    phase: 1.57,
                    stokes: [-0.4, 0.1, 0.0]
                }
            ]
        });
        let emfCheck = capability.invoke("hypermedia.electromagnetics.verify_emf", {
            emf: emfVol
        });
        let emfSliceRgba = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", {
            emf: emfVol,
            axis: "z",
            slice_index: 2,
            width: 64,
            height: 64,
            exposure: 100.0
        });
        let emfSlicePng = capability.invoke("hypermedia.radiance.encode_rgba_png", {
            image: emfSliceRgba
        });

        let terrain = capability.invoke("hypermedia.geodesy.sculpt_terrain", {
            tile_resolution: 32,
            cell_spacing_m: 2.0,
            base_height_m: 350.0,
            strokes: [
                {op: "raise", x: 32.0, y: 32.0, radius: 20.0, strength: 25.0, falloff: "gaussian"},
                {op: "terrace", x: 32.0, y: 32.0, radius: 16.0, strength: 0.8, falloff: "smoothstep", step_m: 5.0}
            ],
            width: 64,
            height: 64
        });
        let reliefPng = capability.invoke("hypermedia.radiance.encode_rgba_png", {
            image: terrain.relief_rgba
        });
        let m64Brick = capability.invoke("hypermedia.geodesy.compile_m64", {
            origin_lat_lon: [-35.78, 148.29],
            base_elevation_m: 350.0,
            grid_side: 8,
            strokes: [
                {op: "raise", x: 4.0, y: 4.0, radius: 3.0, strength: 12.0, falloff: "smoothstep"}
            ]
        });
        let m64Check = capability.invoke("hypermedia.geodesy.verify_m64", {
            m64: m64Brick
        });

        let asset = {files: [
            {key: "assembly.10d", resource: pbr10d},
            {key: "assembly.dxf", resource: dxfDrawing},
            {key: "field.emf", resource: emfVol},
            {key: "field-slice.png", resource: emfSlicePng},
            {key: "terrain.m64", resource: m64Brick},
            {key: "terrain-relief.png", resource: reliefPng}
        ]};
    "#;
    session.submit(source, &cancel).unwrap();
    let candidate = session.candidate().unwrap();
    assert_eq!(candidate.outputs().len(), 6);
    let emf_bytes = &candidate
        .outputs()
        .iter()
        .find(|r| r.key == "field.emf")
        .unwrap()
        .bytes;
    assert_eq!(&emf_bytes[..8], b"Q42EMF64");
    let m64_bytes = &candidate
        .outputs()
        .iter()
        .find(|r| r.key == "terrain.m64")
        .unwrap()
        .bytes;
    assert_eq!(&m64_bytes[..4], b"m64\0");
}

#[test]
fn capped_circle_and_pyramid_union_replays_without_centroid_slivers() {
    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let pyramid = b"v -1.0 -1.0 0.0\nv 1.0 -1.0 0.0\nv 1.0 1.0 0.0\nv -1.0 1.0 0.0\nv 0.0 0.0 2.0\nf 1 2 5\nf 2 3 5\nf 3 4 5\nf 4 1 5\nf 1 4 3\nf 1 3 2\n".to_vec();
    let mut session = registry.session("files", vec![Resource {key:"pyramid.obj".into(), kind:"obj".into(), bytes:pyramid}], ProductionLimits::for_quality_profile("production16").unwrap()).unwrap();
    let source = r#"
        requires [capability("capability.invoke")];
        let pyramid=capability.invoke("hypermedia.manifold.import_mesh",{input:"pyramid.obj",format:"obj"});
        let circle=capability.invoke("hypermedia.locus.construct",{shape:"circle",radius:1.5,segments:16});
        let pillar=capability.invoke("hypermedia.manifold.extrude",{profile:circle,path:[[0,0,-1],[0,0,1]],caps:true});
        let joined=capability.invoke("hypermedia.manifold.boolean_3d",{a:pillar,b:pyramid,op:"union",attribute_policy:"discard"});
        let sealed=capability.invoke("hypermedia.manifold.compile_10d",{mesh:joined});
        let asset={files:[{key:"union.10d",resource:sealed}]};
    "#;
    session.submit(source, &cancel).unwrap();
    let candidate = session.candidate().unwrap();
    assert_eq!(candidate.outputs()[0].kind, "10d");
    let reopened = registry.reopen(candidate.bundle(), ProductionLimits::for_quality_profile("production16").unwrap(), &cancel).unwrap();
    assert_eq!(reopened.candidate().unwrap().bundle(), candidate.bundle());
}
