use super::*;

#[test]
fn locus_fillet_rmf_and_manifold_radial_euler_bevel_sdf_fspm_botany() {
    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let mut session = registry
        .session("files", Vec::new(), ProductionLimits::default())
        .unwrap();
    let source = r##"
        requires [capability("capability.invoke")];
        let baseProfile = capability.invoke("hypermedia.locus.construct", {
            shape: "rectangle",
            width: 4.0,
            height: 3.0,
            radius: 0.25,
            segments: 4
        });
        let filleted = capability.invoke("hypermedia.locus.fillet", {
            profile: baseProfile,
            radius: 0.2,
            segments: 4,
            closed: true
        });
        let resampled = capability.invoke("hypermedia.locus.resample", {
            profile: filleted,
            mode: "count",
            count: 24,
            closed: true
        });
        let trimmed = capability.invoke("hypermedia.locus.trim", {
            profile: resampled,
            start: 0.0,
            end: 0.75,
            close_chord: true
        });
        let rmf = capability.invoke("hypermedia.locus.bishop_rmf_cyclic", {
            path: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]],
            closed: true,
            initial_normal: [0.0, 0.0, 1.0]
        });

        let baseMesh = capability.invoke("hypermedia.manifold.extrude", {
            profile: trimmed,
            path: [[0.0, 0.0, 0.0], [0.0, 0.0, 2.0]],
            caps: false
        });
        let geodesic = capability.invoke("hypermedia.locus.shortest_edge_path", {
            mesh: baseMesh,
            start_vertex: 0,
            end_vertex: 3
        });
        let geodesicSvg = capability.invoke("hypermedia.locus.project_svg", {
            profile: geodesic.profile_2d,
            padding: 2.0
        });

        let radialShell = capability.invoke("hypermedia.manifold.radial_euler", {
            mesh: baseMesh,
            crease_sharpness: 0.5
        });
        let beveled = capability.invoke("hypermedia.manifold.bevel", {
            mesh: radialShell.mesh,
            width: 0.05,
            segments: 1
        });
        let insetMesh = capability.invoke("hypermedia.manifold.inset", {
            mesh: beveled,
            thickness: 0.15,
            depth: 0.04
        });
        let solidified = capability.invoke("hypermedia.manifold.solidify", {
            mesh: insetMesh,
            thickness: 0.08,
            offset: -1.0
        });
        let bisected = capability.invoke("hypermedia.manifold.bisect_plane", {
            mesh: solidified,
            plane_origin: [0.0, 0.0, 1.0],
            plane_normal: [0.0, 0.0, 1.0],
            clear_outer: false,
            clear_inner: false,
            fill_cap: true
        });
        let subdivided = capability.invoke("hypermedia.manifold.subdivide_catmull_clark", {
            mesh: baseMesh,
            levels: 1,
            crease: 0.25
        });
        let displacedField = capability.invoke("hypermedia.manifold.evaluate_field", {
            mesh: subdivided,
            domain: "point",
            expression: "radial_wave",
            amplitude: 0.08,
            frequency: 1.5,
            apply_displacement: true
        });
        let sdfBrick = capability.invoke("hypermedia.manifold.mesh_to_sdf_brick", {
            mesh: displacedField.mesh,
            resolution: 12,
            padding: 0.2
        });
        let dcMesh = capability.invoke("hypermedia.manifold.sdf_brick_to_mesh", {
            sdf: sdfBrick,
            iso_level: 0.0
        });
        let instanced = capability.invoke("hypermedia.manifold.instance_on_points", {
            prototype: dcMesh,
            points: [[0.0, 0.0, 0.0], [2.5, 0.0, 0.0]],
            scale: 0.5
        });
        let realized = capability.invoke("hypermedia.manifold.realize_instances", {
            instances: instanced
        });
        let botany = capability.invoke("hypermedia.manifold.fspm_vascular_grow", {
            generations: 3,
            base_radius: 0.18,
            base_length: 1.0,
            branch_angle_deg: 28.0,
            turgor_kpa: 880.0,
            gdd_accumulated: 420.0
        });
        let botany10d = capability.invoke("hypermedia.manifold.compile_10d", {
            mesh: botany.mesh
        });
        let realized10d = capability.invoke("hypermedia.manifold.compile_10d", {
            mesh: realized
        });

        let asset = {files: [
            {key: "geodesic.svg", resource: geodesicSvg},
            {key: "radial-shell.m64", resource: radialShell.shell_m64},
            {key: "brick.sdf", resource: sdfBrick},
            {key: "botany.10d", resource: botany10d},
            {key: "realized.10d", resource: realized10d}
        ]};
    "##;
    session.submit(source, &cancel).unwrap();
    let candidate = session.candidate().unwrap();
    assert_eq!(candidate.outputs().len(), 5);
    let m64_bytes = &candidate
        .outputs()
        .iter()
        .find(|r| r.key == "radial-shell.m64")
        .unwrap()
        .bytes;
    assert_eq!(&m64_bytes[..4], b"m64\0");
    let sdf_bytes = &candidate
        .outputs()
        .iter()
        .find(|r| r.key == "brick.sdf")
        .unwrap()
        .bytes;
    assert_eq!(&sdf_bytes[..8], b"Q42SDF16");
}

#[test]
fn surface_slim_mikktspace_bsdf_and_radiance_kuwahara_cryptomatte_sdfgi_light_tree() {
    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let mut session = registry
        .session("files", Vec::new(), ProductionLimits::default())
        .unwrap();
    let source = r##"
        requires [capability("capability.invoke")];
        let profile = capability.invoke("hypermedia.locus.construct", {
            shape: "polygon",
            points: [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]]
        });
        let mesh = capability.invoke("hypermedia.manifold.extrude", {
            profile: profile,
            path: [[0.0, 0.0, 0.0], [0.0, 0.0, 1.5]],
            caps: false
        });
        let slim = capability.invoke("hypermedia.surface.unwrap_slim", {
            mesh: mesh,
            iterations: 8,
            chart_padding: 0.04
        });
        let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", {
            mesh: mesh
        });
        let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {
            closure: "principled_v2",
            base_color: [0.85, 0.42, 0.18],
            roughness: 0.25,
            metallic: 0.8,
            thin_film_nm: 380.0,
            preview_size: 32
        });
        let gaborField = capability.invoke("hypermedia.surface.sample_procedural_field", {
            basis: "gabor",
            width: 32,
            height: 32,
            scale: 6.0,
            seed: 42
        });
        let kuwahara = capability.invoke("hypermedia.radiance.filter_kuwahara_anisotropic", {
            image: gaborField,
            radius: 2,
            sharpness: 8.0,
            eccentricity: 1.0
        });
        let crypto = capability.invoke("hypermedia.radiance.decode_cryptomatte_q42", {
            image: kuwahara,
            target_id: "did:q42:entity:canopy",
            luma_min: 0.15,
            luma_max: 0.9,
            feather: 0.05
        });
        let blurred = capability.invoke("hypermedia.radiance.vector_motion_blur", {
            image: crypto.isolated_rgba,
            velocity_px: [3.0, 1.0],
            samples: 5,
            shutter: 0.5
        });
        let sdfgi = capability.invoke("hypermedia.radiance.solve_sdfgi_froxel", {
            image: blurred,
            cascades: 3,
            fog_density: 0.2,
            scattering_anisotropy_g: 0.4,
            sun_direction: [0.2, 0.9, 0.3],
            sky_radiance: [0.4, 0.65, 0.95],
            bounce_intensity: 0.6
        });
        let lightTree = capability.invoke("hypermedia.radiance.build_light_tree", {
            lights: [
                {position: [0.0, 4.0, 0.0], direction: [0.0, -1.0, 0.0], color: [1.0, 0.9, 0.8], power: 12.0, angle_rad: 1.0},
                {position: [2.0, 3.0, 1.0], direction: [-0.4, -0.9, 0.0], color: [0.3, 0.6, 1.0], power: 6.0, angle_rad: 1.2}
            ],
            width: 32,
            height: 32
        });
        let finalPng = capability.invoke("hypermedia.radiance.encode_rgba_png", {
            image: sdfgi.image
        });
        let lightTreePng = capability.invoke("hypermedia.radiance.encode_rgba_png", {
            image: lightTree.preview_rgba
        });

        let asset = {files: [
            {key: "uv-chart.svg", resource: slim.uv_chart_svg},
            {key: "bsdf.json", resource: bsdf.bsdf_json},
            {key: "sdfgi.png", resource: finalPng},
            {key: "light-tree.png", resource: lightTreePng}
        ]};
    "##;
    session.submit(source, &cancel).unwrap();
    let candidate = session.candidate().unwrap();
    assert_eq!(candidate.outputs().len(), 4);
    let bsdf_bytes = &candidate
        .outputs()
        .iter()
        .find(|r| r.key == "bsdf.json")
        .unwrap()
        .bytes;
    let bsdf_str = std::str::from_utf8(bsdf_bytes).unwrap();
    assert!(bsdf_str.contains("principled_v2"));
}
