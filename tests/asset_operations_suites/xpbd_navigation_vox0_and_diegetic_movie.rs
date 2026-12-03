use super::*;

#[test]
fn kinetics_motor_fti_xpbd_direct_space_funnel_orca_and_vox0_dda_metamer_geodesy() {
    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let mut session = registry
        .session("files", Vec::new(), ProductionLimits::default())
        .unwrap();
    let source = r##"
        requires [capability("capability.invoke")];
        let fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {
            prev_position: [0.0, 0.0, 0.0],
            curr_position: [4.0, 2.0, 1.0],
            alpha: 0.5,
            teleport: false
        });
        let xpbd = capability.invoke("hypermedia.kinetics.step_island_xpbd", {
            bodies: [
                {id: "rover_chassis", position: [0.0, 1.2, 0.0], velocity: [0.5, -1.0, 0.0], radius: 0.5, inv_mass: 1.0},
                {id: "cargo_pod", position: [0.0, 2.2, 0.0], velocity: [0.0, -0.5, 0.0], radius: 0.5, inv_mass: 1.0}
            ],
            steps: 4,
            substeps: 4,
            ground_y: 0.0
        });
        let spaceHit = capability.invoke("hypermedia.kinetics.query_direct_space", {
            colliders: [
                {id: "boulder_01", center: [0.0, 1.0, 0.0], half_extents: [1.0, 1.0, 1.0], layer_mask: 1, is_static: true}
            ],
            query_mode: "intersect_ray",
            ray_origin: [0.0, 1.0, -4.0],
            ray_dir: [0.0, 0.0, 1.0],
            collision_mask: 1
        });
        let nav = capability.invoke("hypermedia.kinetics.navigate_funnel_orca", {
            start: [0.0, 0.0, 0.0],
            goal: [0.0, 0.0, 12.0],
            agent_radius: 0.4,
            max_speed: 4.5
        });
        let nla = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {
            strips: [
                {name: "stride", start_time: 0.0, end_time: 2.0, weight: 1.0, blend_mode: "replace", start_val: [0.0, 0.0, 0.0], end_val: [4.0, 0.0, 0.0], transition: "cubic"},
                {name: "bounce", start_time: 0.0, end_time: 2.0, weight: 0.5, blend_mode: "add", start_val: [0.0, 0.0, 0.0], end_val: [0.0, 1.0, 0.0], transition: "sine"}
            ],
            eval_time: 1.0
        });
        let simZone = capability.invoke("hypermedia.kinetics.step_simulation_zone", {
            points: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            iterations: 6,
            dt: 0.05,
            curl_strength: 0.6,
            attractor: fti.position
        });

        let dda = capability.invoke("hypermedia.electromagnetics.raymarch_vox0_dda", {
            width: 24,
            height: 24,
            deflection_mass: 0.05,
            step_limit: 32
        });
        let metamer = capability.invoke("hypermedia.electromagnetics.project_metamer_nullspace", {
            nullspace_scale: 0.6
        });
        let advected = capability.invoke("hypermedia.geodesy.advect_m64_grid", {
            grid_side: 16,
            steps: 3,
            dt: 0.08,
            poisson_iterations: 20
        });
        let continuum = capability.invoke("hypermedia.geodesy.couple_continuum_xpbd", {
            wheel_load_n: 4200.0,
            contact_width_m: 0.35,
            contact_length_m: 0.45,
            soil_kc: 15000.0,
            soil_kphi: 850000.0,
            soil_n: 0.8,
            soil_cohesion_pa: 12000.0,
            soil_friction_deg: 30.0,
            submerged_volume_m3: 0.5,
            wave_amplitude_m: 0.3
        });

        let ddaPng = capability.invoke("hypermedia.radiance.encode_rgba_png", {
            image: dda.image
        });
        let advectedPng = capability.invoke("hypermedia.radiance.encode_rgba_png", {
            image: advected.preview_rgba
        });

        let asset = {files: [
            {key: "vox0-dda.png", resource: ddaPng},
            {key: "advected-grid.png", resource: advectedPng}
        ]};
    "##;
    session.submit(source, &cancel).unwrap();
    let candidate = session.candidate().unwrap();
    assert_eq!(candidate.outputs().len(), 2);
}

#[test]
fn glyph_bidi_msdf_diegetic_layout_audio_bus_dag_fiduciary_rid_and_deterministic_movie() {
    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let mut session = registry
        .session("files", Vec::new(), ProductionLimits::default())
        .unwrap();
    let source = r##"
        requires [capability("capability.invoke")];
        let bidi = capability.invoke("hypermedia.glyph.shape_harfbuzz_bidi", {
            text: "שלום Webizen",
            font_size: 20.0
        });
        let msdf = capability.invoke("hypermedia.glyph.pack_msdf_font_atlas", {
            charset: "WEBIZEN012",
            cell_size: 24,
            px_range: 4.0
        });
        let uiBase = capability.invoke("hypermedia.radiance.create_rgba", {
            width: 32,
            height: 32,
            color: [30, 64, 175, 255]
        });
        let diegetic = capability.invoke("hypermedia.layout.project_diegetic_surface", {
            ui_image: uiBase,
            viewport_width: 256,
            viewport_height: 256,
            yaw_deg: 12.0,
            pitch_deg: -6.0,
            pick_screen_xy: [128.0, 128.0]
        });
        let routed = capability.invoke("hypermedia.layout.route_input_action", {
            event_type: "pointer_down",
            pointer_xy: [128.0, 128.0],
            diegetic_quad_bounds: [64.0, 64.0, 128.0, 128.0]
        });

        let toneA = capability.invoke("hypermedia.acoustics.synthesize_tone", {
            frequency: 440.0,
            sample_rate: 48000,
            frames: 4800,
            amplitude: 0.4
        });
        let spatialTone = capability.invoke("hypermedia.acoustics.spatialize_pga_zone", {
            audio: toneA,
            source_pos: [4.0, 0.0, 1.0],
            listener_pos: [0.0, 0.0, 0.0],
            source_vel: [-8.0, 0.0, 0.0],
            occlusion: 0.15,
            reverb_room_size: 0.4
        });
        let busMix = capability.invoke("hypermedia.acoustics.route_bus_dag", {
            buses: [
                {name: "SFX", audio: spatialTone, send_to: "Master", gain_db: -1.5, state: "playing", lowpass_hz: 16000.0, reverb_wet: 0.15},
                {name: "Master", send_to: "", gain_db: 0.0}
            ]
        });
        let masterWav = capability.invoke("hypermedia.acoustics.encode_wav", {
            audio: busMix
        });

        let telemetry = capability.invoke("hypermedia.discourse.inspect_engine_telemetry", {
            frame_count: 32,
            target_fps: 60
        });
        let fiduciary = capability.invoke("hypermedia.discourse.verify_fiduciary_rid", {
            resource_did: "did:q42:manifold:diegetic_ui",
            deontic_mode: "permit",
            sensitivity_class: 2,
            dependent_rids: ["did:q42:glyph:msdf_atlas"]
        });

        let movieMp4 = capability.invoke("hypermedia.chronicle.capture_deterministic_movie", {
            frames: [uiBase, uiBase],
            fps: 24
        });
        let syncMotors = capability.invoke("hypermedia.chronicle.sync_spatial_motors", {
            motors: [
                {entity_id: 1, position: [1.25, 0.5, -2.0], rotation: [0.0, 0.0, 0.0, 1.0], sequence: 10}
            ]
        });

        let asset = {files: [
            {key: "msdf-metrics.json", resource: msdf.metrics_json},
            {key: "spatial-master.wav", resource: masterWav},
            {key: "engine-telemetry.json", resource: telemetry.telemetry_json},
            {key: "deterministic-capture.mp4", resource: movieMp4},
            {key: "spatial-motors.bin", resource: syncMotors.packet_resource}
        ]};
    "##;
    session.submit(source, &cancel).unwrap();
    let candidate = session.candidate().unwrap();
    assert_eq!(candidate.outputs().len(), 5);
    let mp4_bytes = &candidate
        .outputs()
        .iter()
        .find(|r| r.key == "deterministic-capture.mp4")
        .unwrap()
        .bytes;
    assert_eq!(&mp4_bytes[4..8], b"ftyp");
}
