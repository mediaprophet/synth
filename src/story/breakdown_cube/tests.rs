// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::story::script_sync::{parse_fountain_scenes, ParsedSceneAst};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "synth_breakdown_cube_{label}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

#[test]
fn test_breakdown_schedule_cube_full_extraction() {
    let fountain = "\
INT. WORKSHOP BAY - DUSK
/* synth:camera_xz=1.2, -3.5 */

NARRATOR (V.O.)
Thermal recovery halves municipal energy waste.

MECHANIC
Let us inspect the manifold pressure gauge now.

EXT. CREEK CROSSING - DAWN
/* synth:camera_xz=2.0, -4.0 */

MECHANIC
Notice how the stormwater swale slows runoff into the creek.
";
    let mut scenes = parse_fountain_scenes(fountain);
    assert_eq!(scenes.len(), 2);

    scenes[0].custom_vibe_blocking = "\
character::Actor_001
wardrobe::mechanic/WorkshopApron
prop::Device_001_AermpSkid_10d
emf::overlay(thermal_skid, pass::InfraredThermalGradient);
vfx::SteamPlume
foley::PumpHumAndRainPatter
music::WarmAcousticCello
assets/bundles/workshop_scene.hmc
"
    .to_string();

    scenes[1].custom_vibe_blocking = "\
wardrobe::mechanic/MuddyRaincoat
sim::StormwaterFluidRunoff
ambience::DawnCreekBirds
"
    .to_string();

    let cube = build_breakdown_schedule_cube("did:q42:story:thermal-demo", &scenes);
    assert_eq!(cube.scene_count, 2);
    assert_eq!(cube.flick_rate_per_second, 705_600_000);
    assert!(cube.total_duration_flicks > 0);

    let s0 = &cube.scenes[0];
    assert_eq!(s0.interior_exterior, InteriorExterior::Interior);
    assert_eq!(s0.location, "WORKSHOP BAY");
    assert_eq!(s0.time_of_day, TimeOfDay::Dusk);
    assert!((s0.solar_elevation_deg - (-2.5)).abs() < 1e-4);
    assert!(s0.cast.iter().any(|c| c.character_slug == "narrator" && c.has_voiceover));
    assert!(s0.cast.iter().any(|c| c.character_slug == "mechanic" && c.has_on_camera_dialogue));
    assert!(s0.wardrobe.iter().any(|w| w.wardrobe_state == "WorkshopApron"));
    assert!(s0.props.iter().any(|p| p.name == "Device_001_AermpSkid_10d"));
    assert!(s0.vfx.iter().any(|v| v.kind == VfxKind::EmfSpectralOverlay));
    assert!(s0.vfx.iter().any(|v| v.description == "SteamPlume"));
    assert!(s0.audio_foley.iter().any(|a| a.kind == AudioCueKind::Foley));
    assert!(s0.audio_foley.iter().any(|a| a.kind == AudioCueKind::Music));
    assert!(s0.audio_foley.iter().any(|a| a.kind == AudioCueKind::RoomTone));
    assert!(s0.referenced_assets.iter().any(|r| r == "assets/bundles/workshop_scene.hmc"));

    let s1 = &cube.scenes[1];
    assert_eq!(s1.interior_exterior, InteriorExterior::Exterior);
    assert_eq!(s1.location, "CREEK CROSSING");
    assert_eq!(s1.time_of_day, TimeOfDay::Dawn);
    assert!(s1.wardrobe.iter().any(|w| w.wardrobe_state == "MuddyRaincoat"));
    assert!(s1.vfx.iter().any(|v| v.kind == VfxKind::FluidOrWeather));
    assert!(s1.audio_foley.iter().any(|a| a.kind == AudioCueKind::Ambience));
}

#[test]
fn test_missing_asset_gap_report_scans_assets_dir() {
    let tmp = unique_temp_dir("gap_scan");
    let scenes = vec![ParsedSceneAst {
        scene_id: "scene_01".to_string(),
        heading: "INT. SOLAR LAB - DAY".to_string(),
        dialogue_lines: vec![("ENGINEER".to_string(), "Battery voltage is nominal.".to_string())],
        custom_vibe_blocking: "\
prop::InverterRack
assets/bundles/solar_lab_master.hmc
foley::RelayClick
"
        .to_string(),
        duration_seconds: 4.0,
        camera_xz: [0.0, -3.0],
    }];

    let cube = BreakdownScheduleCube::from_scenes("did:q42:story:solar", &scenes);

    // Create only two of the referenced assets on disk
    let existing_char = tmp.join("assets/characters/engineer.10d");
    let existing_bundle = tmp.join("assets/bundles/solar_lab_master.hmc");
    fs::create_dir_all(existing_char.parent().unwrap()).unwrap();
    fs::create_dir_all(existing_bundle.parent().unwrap()).unwrap();
    fs::write(&existing_char, b"10D\0stub_payload").unwrap();
    fs::write(&existing_bundle, b"HMC\0stub_payload").unwrap();

    let report = cube.scan_missing_assets(&tmp);
    assert_eq!(report.present_count, 2);
    assert!(report.missing_count >= 4);
    assert!(!report.is_ready_for_render);
    assert!(report
        .missing_assets
        .iter()
        .any(|m| m.asset_ref == "assets/locations/solar_lab.10d"
            && m.extension == AssetExtension::TenD
            && m.category == AssetCategory::LocationStage));
    assert!(report
        .missing_assets
        .iter()
        .any(|m| m.asset_ref.contains("inverter")
            && m.extension == AssetExtension::TenD));
    assert!(report
        .missing_assets
        .iter()
        .any(|m| m.asset_ref == "assets/audio/foley_relayclick.qac"
            && m.extension == AssetExtension::Qac
            && m.recommended_pipeline == BootstrapPipeline::LocalQacAudioSynthesis));
    for desc in &report.missing_assets {
        assert_eq!(desc.recipe_digest_blake3.len(), 64);
        assert!(desc.suggested_command.contains(&desc.asset_ref));
    }

    // Now populate all missing assets and confirm report turns ready
    for desc in &report.missing_assets {
        let full = tmp.join(&desc.asset_ref);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(&full, b"populated").unwrap();
    }
    let report_ready = cube.scan_missing_assets(&tmp);
    assert_eq!(report_ready.missing_count, 0);
    assert!(report_ready.is_ready_for_render);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_real_rotated_stage_axis_180_rule_and_auto_mirror() {
    // Rotated 53.13-degree diagonal actor axis in .10d XZ space:
    // Actor A at (1.0, 1.0), Actor B at (4.0, 5.0) => dir = (3, 4), unit normal = (-0.8, 0.6)
    let actor_a = [1.0, 1.0];
    let actor_b = [4.0, 5.0];

    // Camera 1 on positive-normal side: midpoint (2.5, 3.0) + 2.0 * (-0.8, 0.6) = (0.9, 4.2)
    let cam_1 = [0.9, 4.2];
    // Camera 2 also on positive-normal side: (0.1, 3.6)
    let cam_2_ok = [0.1, 3.6];
    // Camera 3 crosses to negative-normal side: midpoint (2.5, 3.0) - 2.0 * (-0.8, 0.6) = (4.1, 1.8)
    // Note: a naive hardcoded [0,0]->[2,0] X-axis check would FALSELY pass cam_1 (z=4.2 > 0) -> cam_3 (z=1.8 > 0)!
    let cam_3_violation = [4.1, 1.8];

    let ok = check_stage_180_rule(actor_a, actor_b, cam_1, cam_2_ok);
    assert!(ok.passed, "expected same-side cameras on rotated axis to pass");
    assert!((ok.axis_angle_deg - 53.1301).abs() < 0.01);
    assert!((ok.axis_length - 5.0).abs() < 1e-6);

    let fail = check_stage_180_rule(actor_a, actor_b, cam_1, cam_3_violation);
    assert!(!fail.passed, "expected rotated-axis crossing to be detected");
    assert!(fail.prev_signed_distance > 0.0);
    assert!(fail.next_signed_distance < 0.0);

    // Reflecting the violating camera across the rotated axis must restore 180-degree continuity
    let fixed = check_stage_180_rule(actor_a, actor_b, cam_1, fail.mirrored_next_cam_xz);
    assert!(fixed.passed, "mirrored camera across rotated axis must pass");
    assert!((fail.mirrored_next_cam_xz[0] - 0.9).abs() < 1e-6);
    assert!((fail.mirrored_next_cam_xz[1] - 4.2).abs() < 1e-6);

    // Verify ShotListEntry continuity validator with real StageAxis10d
    let axis = StageAxis10d {
        actor_a_id: "Actor_A".to_string(),
        actor_a_pos: [1.0, 0.0, 1.0],
        actor_b_id: "Actor_B".to_string(),
        actor_b_pos: [4.0, 0.0, 5.0],
    };
    let shot1 = ShotListEntry {
        shot_id: "shot_01".to_string(),
        scene_id: "scene_01".to_string(),
        beat_id: "beat_01".to_string(),
        scale: ShotScale::MediumTwoShot,
        camera_rig: CameraRigSpec {
            focal_length_mm: 35.0,
            sensor_width_mm: 36.0,
            f_stop: 2.8,
            position: [cam_1[0] as f32, 1.6, cam_1[1] as f32],
            look_at: [2.5, 1.5, 3.0],
            rig_type: CameraRigType::Steadicam,
        },
        stage_axis: Some(axis.clone()),
        is_neutral_bridge_shot: false,
        start_flicks: 0,
        duration_flicks: FLICKS_PER_SECOND * 3,
        callouts: Vec::new(),
        fork_point: None,
        recipe_digest_blake3: String::new(),
    };
    let mut shot2 = shot1.clone();
    shot2.shot_id = "shot_02".to_string();
    shot2.camera_rig.position = [cam_3_violation[0] as f32, 1.6, cam_3_violation[1] as f32];
    shot2.start_flicks = FLICKS_PER_SECOND * 3;

    let violations = validate_shot_list_180_continuity(&[shot1.clone(), shot2.clone()]);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].prev_shot_id, "shot_01");
    assert_eq!(violations[0].next_shot_id, "shot_02");

    // Inserting a neutral bridge shot permits intentional axis crossing
    let mut bridge = shot1.clone();
    bridge.shot_id = "shot_bridge".to_string();
    bridge.is_neutral_bridge_shot = true;
    let cleared = validate_shot_list_180_continuity(&[shot1, bridge, shot2]);
    assert!(cleared.is_empty());
}

#[test]
fn test_camera_rig_and_callout_validation() {
    let rig = CameraRigSpec {
        focal_length_mm: 50.0,
        sensor_width_mm: 36.0,
        f_stop: 2.0,
        position: [0.0, 1.6, -4.0],
        look_at: [0.0, 1.5, 0.0],
        rig_type: CameraRigType::Crane,
    };
    assert!(rig.validate().is_ok());
    assert!((rig.horizontal_fov_deg() - 39.59775).abs() < 0.01);
    assert!(rig.hyperfocal_distance_m(0.030) > 40.0);

    let callout = CalloutOverlaySpec {
        callout_id: "callout_heat_exchanger".to_string(),
        kind: CalloutOverlayKind::SpatialLeader3d,
        label: "Heat Exchanger Manifold (68.0 deg C)".to_string(),
        target_submesh_10d: Some("Device_001_AermpSkid_10d::socket::HeatExchanger".to_string()),
        anchor_world_xyz: Some([1.2, 0.8, 0.4]),
        explode_offset_m: None,
        peel_strata_layers: Vec::new(),
        qudt_unit_iri: Some("http://qudt.org/vocab/unit/DEG_C".to_string()),
        concept_node_iri: Some("urn:qualia:claim:0x55_cogenefficiency".to_string()),
        start_flicks: FLICKS_PER_SECOND,
        duration_flicks: FLICKS_PER_SECOND * 2,
        audience_profiles: vec!["Citizen_Explainer".to_string(), "Practitioner_Technician".to_string()],
    };
    assert!(callout.validate(0, FLICKS_PER_SECOND * 4).is_ok());
    // Out of parent shot bounds must fail closed
    assert!(callout.validate(0, FLICKS_PER_SECOND * 2).is_err());
}

#[test]
fn test_interactive_fork_point_branch_ab_validation() {
    let branch_a = ForkBranchTarget::new(
        CounterfactualBranchId::BranchA,
        "Branch A: Status-Quo Administrative Observation",
        "urn:qualia:concept:civics:branch_a_status_quo",
        "scene_03a",
        "shot_03a_01",
        FLICKS_PER_SECOND * 12,
    );
    let branch_b = ForkBranchTarget::new(
        CounterfactualBranchId::BranchB,
        "Branch B: Community Grounds Infrastructure Deployment",
        "urn:qualia:concept:civics:branch_b_community_grounds",
        "scene_03b",
        "shot_03b_01",
        FLICKS_PER_SECOND * 12,
    );

    let fork = InteractiveForkPoint::new(
        "fork_civics_01",
        "scene_02",
        FLICKS_PER_SECOND * 10,
        FLICKS_PER_SECOND * 2,
        "Compare administrative status quo vs. community grounds infrastructure?",
        ObserverAffordance::CoActor,
        "ontology/concept_dag.q42",
        branch_a,
        branch_b,
        CounterfactualBranchId::BranchA,
    );

    let mut known_nodes = BTreeSet::new();
    known_nodes.insert("urn:qualia:concept:civics:branch_a_status_quo".to_string());
    known_nodes.insert("urn:qualia:concept:civics:branch_b_community_grounds".to_string());

    assert!(fork.validate(Some(&known_nodes)).is_ok());
    assert_eq!(
        fork.resolve_linear_fallback().branch,
        CounterfactualBranchId::BranchA
    );
    assert_eq!(
        fork.resolve_branch(Some(CounterfactualBranchId::BranchB))
            .target_scene_id,
        "scene_03b"
    );
    assert_eq!(fork.resolve_branch(None).target_scene_id, "scene_03a");
    assert_eq!(fork.deterministic_digest_blake3().len(), 64);

    // Missing node in concept_dag.q42 must fail closed
    let mut incomplete_nodes = BTreeSet::new();
    incomplete_nodes.insert("urn:qualia:concept:civics:branch_a_status_quo".to_string());
    assert!(fork.validate(Some(&incomplete_nodes)).is_err());

    // Identical Branch A and Branch B concept nodes must fail closed
    let mut bad_fork = fork.clone();
    bad_fork.branch_b.concept_dag_node_iri = bad_fork.branch_a.concept_dag_node_iri.clone();
    bad_fork.branch_b.concept_dag_node_hash = bad_fork.branch_a.concept_dag_node_hash;
    assert!(bad_fork.validate(None).is_err());
}
