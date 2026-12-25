// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::container_10d::integrity::check_whole_file_crc32c;
use qualia_core_db::container_10d::skeletal_container::read_skl2_section;
use qualia_core_db::render::portal_load_10d::decode_load_10d_with_emf;
use qualia_core_db::story_bible::FLICKS_PER_SECOND;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::story::breakdown_cube::{
    AssetCategory, AssetExtension, BreakdownScheduleCube, CameraRigSpec, CameraRigType,
    ShotListEntry, ShotScale,
};
use crate::story::script_sync::parse_fountain_scenes;

use super::bootstrap_10d::scan_and_bootstrap_missing_10d;
use super::contact_sheet::{
    write_storyboard_contact_sheet_png, ContactSheetConfig, StoryboardShotPreview,
};
use super::holo_and_shot::{inspect_10d_holo_metadata, render_shot_entry_previs_aov6};
use super::math::{dot3, sub3};
use super::png_codec::{encode_rgba8_png, inspect_png_chunks, push_png_chunk, PNG_SIGNATURE};
use super::skl2_pose::{
    build_skl2_guide_pose_document, write_guide_pose_skl2_json, GuidePoseSkl2Document,
    Skl2Archetype,
};
use super::types::{
    PrevisRenderConfig, GUIDE_POSE_SKL2_FILENAME, STORYBOARD_CONTACT_SHEET_FILENAME,
};

fn unique_tmp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "synth_previs_gpu_{label}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

#[test]
fn test_guide_pose_skl2_json_17_joints_pga_motors_and_2d_keypoints() {
    let tmp = unique_tmp_dir("skl2");
    let shot = ShotListEntry {
        shot_id: "shot_002_A".to_string(),
        scene_id: "scene_01".to_string(),
        beat_id: "beat_002".to_string(),
        scale: ShotScale::MediumTwoShot,
        camera_rig: CameraRigSpec {
            focal_length_mm: 35.0,
            sensor_width_mm: 36.0,
            f_stop: 2.8,
            position: [0.0, 1.4, -3.5],
            look_at: [0.0, 0.9, 0.4],
            rig_type: CameraRigType::Tripod,
        },
        stage_axis: None,
        is_neutral_bridge_shot: false,
        start_flicks: FLICKS_PER_SECOND,
        duration_flicks: FLICKS_PER_SECOND * 2,
        callouts: Vec::new(),
        fork_point: None,
        recipe_digest_blake3: "cafe1234".repeat(8),
    };

    let doc = build_skl2_guide_pose_document(
        &shot,
        640,
        360,
        24,
        4,
        &[Skl2Archetype::Humanoid, Skl2Archetype::Fauna],
        false,
    )
    .expect("build guide_pose_skl2");

    let json_path = tmp.join(GUIDE_POSE_SKL2_FILENAME);
    write_guide_pose_skl2_json(&doc, &json_path).expect("write guide_pose_skl2.json");

    let raw = fs::read_to_string(&json_path).expect("read guide_pose_skl2.json");
    let parsed: GuidePoseSkl2Document =
        serde_json::from_str(&raw).expect("parse guide_pose_skl2.json");

    assert_eq!(parsed.schema, "synth.guide-pose-skl2/v1");
    assert_eq!(parsed.joint_count_per_actor, 17);
    assert_eq!(parsed.frames.len(), 4);

    for frame in &parsed.frames {
        assert_eq!(frame.actors.len(), 2);
        assert_eq!(frame.actors[0].archetype, Skl2Archetype::Humanoid);
        assert_eq!(frame.actors[1].archetype, Skl2Archetype::Fauna);
        for actor in &frame.actors {
            assert_eq!(actor.joints.len(), 17);
            assert_eq!(actor.bone_edges.len(), 16);
            for (i, j) in actor.joints.iter().enumerate() {
                assert_eq!(j.joint_index as usize, i);
                if let Some(p) = j.parent_index {
                    assert!((p as usize) < i);
                }
                let r = j.world_motor.rotor;
                let d = j.world_motor.dual;
                let r_norm_sq = r[0] * r[0] + r[1] * r[1] + r[2] * r[2] + r[3] * r[3];
                assert!((r_norm_sq - 1.0).abs() < 1.0e-4);
                let rd_dot = r[0] * d[0] + r[1] * d[1] + r[2] * d[2] + r[3] * d[3];
                assert!(rd_dot.abs() < 1.0e-4);
                for axis in 0..3 {
                    assert!((j.world_motor.translation[axis] - j.world_position[axis]).abs() < 1.0e-4);
                }
                assert!(j.in_frustum, "joint {} must project into 640x360 frame", j.joint_name);
                assert!(j.screen_xy_px[0] >= 0.0 && j.screen_xy_px[0] <= 640.0);
                assert!(j.screen_xy_px[1] >= 0.0 && j.screen_xy_px[1] <= 360.0);
            }
        }
    }
    let f0_hand = parsed.frames[0].actors[0].joints[7].world_position;
    let f3_hand = parsed.frames[3].actors[0].joints[7].world_position;
    let disp = dot3(sub3(f3_hand, f0_hand), sub3(f3_hand, f0_hand)).sqrt();
    assert!(disp > 0.01, "expected animated joint motion across frames, got {disp}");

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_2d_storyboard_png_contact_sheet_valid_chunks_borders_and_aspect_framing() {
    let tmp = unique_tmp_dir("contact_sheet");
    let cfg = PrevisRenderConfig {
        width: 320,
        height: 180,
        ..PrevisRenderConfig::default()
    };

    let make_shot = |id: &str, cx: f32| ShotListEntry {
        shot_id: id.to_string(),
        scene_id: "scene_01".to_string(),
        beat_id: "beat_01".to_string(),
        scale: ShotScale::WideEstablishing,
        camera_rig: CameraRigSpec {
            focal_length_mm: 35.0,
            sensor_width_mm: 36.0,
            f_stop: 2.8,
            position: [cx, 1.6, -3.4],
            look_at: [0.0, 1.0, 0.5],
            rig_type: CameraRigType::Dolly,
        },
        stage_axis: None,
        is_neutral_bridge_shot: false,
        start_flicks: 0,
        duration_flicks: FLICKS_PER_SECOND * 2,
        callouts: Vec::new(),
        fork_point: None,
        recipe_digest_blake3: "feedface".repeat(8),
    };

    let s1 = make_shot("shot_001", -1.2);
    let s2 = make_shot("shot_002", 0.0);
    let s3 = make_shot("shot_003", 1.2);
    let s4 = make_shot("shot_004", 0.5);

    let r1 = render_shot_entry_previs_aov6(&s1, None, None, None, false, &cfg).unwrap();
    let r2 = render_shot_entry_previs_aov6(&s2, Some(&s1), None, None, false, &cfg).unwrap();
    let r3 = render_shot_entry_previs_aov6(&s3, Some(&s2), None, None, true, &cfg).unwrap();
    let r4 = render_shot_entry_previs_aov6(&s4, Some(&s3), None, None, false, &cfg).unwrap();

    let previews = vec![
        StoryboardShotPreview {
            shot_id: s1.shot_id.clone(),
            scene_id: s1.scene_id.clone(),
            width: r1.width,
            height: r1.height,
            pixels: &r1.pixels,
            aspect_ratio: 16.0 / 9.0,
            sanctuary_tainted: false,
        },
        StoryboardShotPreview {
            shot_id: s2.shot_id.clone(),
            scene_id: s2.scene_id.clone(),
            width: r2.width,
            height: r2.height,
            pixels: &r2.pixels,
            aspect_ratio: 2.39,
            sanctuary_tainted: false,
        },
        StoryboardShotPreview {
            shot_id: s3.shot_id.clone(),
            scene_id: s3.scene_id.clone(),
            width: r3.width,
            height: r3.height,
            pixels: &r3.pixels,
            aspect_ratio: 16.0 / 9.0,
            sanctuary_tainted: true,
        },
        StoryboardShotPreview {
            shot_id: s4.shot_id.clone(),
            scene_id: s4.scene_id.clone(),
            width: r4.width,
            height: r4.height,
            pixels: &r4.pixels,
            aspect_ratio: 9.0 / 16.0,
            sanctuary_tainted: false,
        },
    ];

    let out_path = tmp.join(STORYBOARD_CONTACT_SHEET_FILENAME);
    let sheet = write_storyboard_contact_sheet_png(
        &previews,
        &ContactSheetConfig {
            columns: 2,
            ..ContactSheetConfig::default()
        },
        &out_path,
    )
    .expect("write storyboard_contact_sheet.png");

    let disk_bytes = fs::read(&out_path).expect("read PNG contact sheet");
    assert_eq!(&disk_bytes[0..8], &PNG_SIGNATURE);
    let (pw, ph, chunks) = inspect_png_chunks(&disk_bytes).expect("valid PNG chunks & CRCs");
    assert_eq!((pw, ph), (sheet.width, sheet.height));
    assert_eq!(chunks.first(), Some(b"IHDR"));
    assert!(chunks.contains(b"IDAT"));
    assert_eq!(chunks.last(), Some(b"IEND"));
    assert_eq!(sheet.panel_count, 4);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_missing_asset_10d_bootstrap_creates_valid_sealed_holo_v2_containers() {
    let tmp = unique_tmp_dir("bootstrap_10d");
    let fountain = "\
INT. TURBINE BAY - DUSK

ENGINEER
Check the steam manifold pressure.
";
    let mut scenes = parse_fountain_scenes(fountain);
    scenes[0].custom_vibe_blocking = "\
wardrobe::engineer/SafetyVest
prop::SteamManifoldValve
vfx::CondensatePlume
"
    .to_string();

    let cube = BreakdownScheduleCube::from_scenes("did:q42:story:turbine", &scenes);
    let (boot, post_gap) =
        scan_and_bootstrap_missing_10d(&cube, &tmp).expect("bootstrap missing .10d assets");

    assert!(boot.bootstrapped_count >= 5);
    assert!(
        post_gap
            .missing_assets
            .iter()
            .all(|m| m.extension != AssetExtension::TenD),
        "every missing .10d asset must be created on disk"
    );

    let mut verified_character_skl2 = false;
    for receipt in &boot.bootstrapped_assets {
        let bytes = fs::read(&receipt.disk_path).expect("read bootstrapped .10d");
        assert_eq!(&bytes[0..4], b"10d\0");
        check_whole_file_crc32c(&bytes).expect("valid CRC-32C seal");
        let loaded = decode_load_10d_with_emf(&bytes, false, None).expect("decode_load_10d");
        assert!(!loaded.governance_refused);
        assert!(loaded.holo_segment_count >= 1);
        let holo_meta = inspect_10d_holo_metadata(&bytes)
            .expect("inspect HOLO")
            .expect("HOLO 0x0306 must be present");
        assert!(holo_meta.holo_segment_count >= 1);
        assert_eq!(holo_meta.max_raymarch_steps, 32);

        if receipt.category == AssetCategory::CharacterRig {
            let skl2 = read_skl2_section(&bytes).expect("character .10d carries SKL2 rig");
            assert_eq!(skl2.joints.len(), 17);
            assert!(receipt.has_skl2);
            verified_character_skl2 = true;
        }
    }
    assert!(verified_character_skl2);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_inspect_png_chunks_verifies_stored_deflate_and_adler32_fail_closed() {
    let rgba = vec![0x7Au8; 160 * 120 * 4];
    let png = encode_rgba8_png(160, 120, &rgba).expect("encode multi-block PNG");
    let (w, h, chunks) = inspect_png_chunks(&png).expect("multi-block stored DEFLATE passes");
    assert_eq!((w, h), (160, 120));
    assert_eq!(chunks, vec![*b"IHDR", *b"IDAT", *b"IEND"]);

    let idat_offset = 33usize;
    let idat_len = u32::from_be_bytes([
        png[idat_offset],
        png[idat_offset + 1],
        png[idat_offset + 2],
        png[idat_offset + 3],
    ]) as usize;
    assert_eq!(&png[idat_offset + 4..idat_offset + 8], b"IDAT");

    let rebuild_idat_with = |zlib: &[u8]| -> Vec<u8> {
        let mut mutated = Vec::with_capacity(png.len());
        mutated.extend_from_slice(&png[..idat_offset]);
        push_png_chunk(&mut mutated, *b"IDAT", zlib).unwrap();
        push_png_chunk(&mut mutated, *b"IEND", &[]).unwrap();
        mutated
    };

    let mut bad_adler_zlib = png[idat_offset + 8..idat_offset + 8 + idat_len].to_vec();
    let last_idx = bad_adler_zlib.len() - 1;
    bad_adler_zlib[last_idx] ^= 0x01;
    let err_adler = inspect_png_chunks(&rebuild_idat_with(&bad_adler_zlib))
        .expect_err("corrupt Adler-32 must fail closed");
    assert!(err_adler.contains("Adler-32"));

    let mut bad_nlen_zlib = png[idat_offset + 8..idat_offset + 8 + idat_len].to_vec();
    bad_nlen_zlib[5] ^= 0xFF;
    let err_nlen = inspect_png_chunks(&rebuild_idat_with(&bad_nlen_zlib))
        .expect_err("corrupt DEFLATE LEN/NLEN must fail closed");
    assert!(err_nlen.contains("LEN/NLEN"));
}
