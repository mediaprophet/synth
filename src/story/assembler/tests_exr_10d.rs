// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::story::breakdown_cube::AssetCategory;
use crate::story::previs_and_burst::PrevisShotGuideDescriptor;
use crate::story::previs_gpu::build_holographic_v2_proxy_10d;
use crate::story::project::init_story_project;
use etalon_render::studio_story::studio_previs::{
    decode_openexr2_scanline_image, encode_openexr2_aov6_guides, PrevisPixelGuide64,
};
use qualia_core_db::bundle::BundleReader;
use qualia_core_db::render::portal_load_10d::{
    admit_leaf_assembly, decode_hmc_leaf_assembly, decode_load_10d,
};
use qualia_core_db::story_bible::FLICKS_PER_SECOND;
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) fn unique_tmp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "synth_story_asm_{label}_{}_{nanos}",
        std::process::id()
    ))
}

pub(super) fn write_previs_manifest(root: &Path, shot_ids: &[&str]) {
    let mut shots = Vec::with_capacity(shot_ids.len());
    for (i, sid) in shot_ids.iter().enumerate() {
        shots.push(PrevisShotGuideDescriptor {
            shot_id: (*sid).to_string(),
            scene_id: format!("scene_{:02}", i + 1),
            start_flick: (i as u64) * FLICKS_PER_SECOND * 2,
            duration_flicks: FLICKS_PER_SECOND * 2,
            channels: vec![
                "Depth".into(),
                "Normal".into(),
                "OpticalFlow".into(),
                "Pose".into(),
                "Cryptomatte".into(),
                "BeautyProxy".into(),
            ],
            sink0_beauty_format: "Rgba16Float".into(),
            shot_recipe_blake3: format!("{:064x}", i + 1),
            dirty_shot_sha256: format!("{:064x}", i + 1),
            guide_openexr_path: root
                .join(format!("previs/guides/{sid}_aov6.exr"))
                .to_string_lossy()
                .to_string(),
            guide_pose_skl2_path: None,
            sanctuary_tainted_local_only: false,
        });
    }
    fs::create_dir_all(root.join("previs/guides")).unwrap();
    fs::write(
        root.join("previs/previs_manifest.json"),
        serde_json::to_vec_pretty(&json!({
            "schema": "synth.story-previs-manifest/v2",
            "shots": shots,
        }))
        .unwrap(),
    )
    .unwrap();
}

pub(super) fn make_textured_aov6_exr(
    width: u32,
    height: u32,
    base_rgb: [f32; 3],
    base_depth: f32,
) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        for x in 0..width {
            let u = (x as f32 + 0.5) / (width as f32);
            let v = (y as f32 + 0.5) / (height as f32);
            pixels.push(PrevisPixelGuide64::from_raw_aov(
                [
                    (base_rgb[0] + 0.08 * u).max(0.01),
                    (base_rgb[1] + 0.06 * v).max(0.01),
                    (base_rgb[2] + 0.04 * (1.0 - u)).max(0.01),
                    1.0,
                ],
                base_depth + 2.5 * v,
                [u - 0.5, v - 0.5, 1.0],
                [0.01 * u, -0.01 * v],
                1,
                0.98,
                101,
                202,
                false,
            ));
        }
    }
    encode_openexr2_aov6_guides(width, height, &pixels).unwrap()
}

pub(super) fn setup_project_base(root: &Path, slug: &str) {
    init_story_project(&json!({
        "project_dir": root.to_string_lossy(),
        "slug": slug,
        "title": "Real EXR & 10D Assembly Verification",
        "fps": 24,
        "license_spdx": "CC-BY-NC-ND-4.0"
    }))
    .expect("init story project");
}

#[test]
fn real_exr_ingestion_harmonizes_renders_and_composes_multi_stage_10d_hmc() {
    let tmp = unique_tmp_dir("real_renders_multi_10d");
    setup_project_base(&tmp, "real-exr-stage");
    write_previs_manifest(&tmp, &["shot_001", "shot_002"]);

    // Write real 64x36 rendered EXRs (not 32x32) with cross-shot color shift
    fs::create_dir_all(tmp.join("renders/shot_001")).unwrap();
    fs::create_dir_all(tmp.join("renders/shot_002")).unwrap();
    let exr_s1 = make_textured_aov6_exr(64, 36, [0.18, 0.22, 0.24], 3.0);
    let exr_s2 = make_textured_aov6_exr(64, 36, [0.34, 0.20, 0.14], 5.5);
    fs::write(tmp.join("renders/shot_001/frame_000.exr"), &exr_s1).unwrap();
    fs::write(tmp.join("renders/shot_002/frame_000.exr"), &exr_s2).unwrap();

    // Write two real multi-box Holographic 10D v2 scene stages into assets/locations/
    fs::create_dir_all(tmp.join("assets/locations")).unwrap();
    let stage1 = build_holographic_v2_proxy_10d(
        "assets/locations/creek_stage.10d",
        AssetCategory::LocationStage,
        "1111111111111111111111111111111111111111111111111111111111111111",
    )
    .unwrap();
    let stage2 = build_holographic_v2_proxy_10d(
        "assets/locations/ridge_stage.10d",
        AssetCategory::LocationStage,
        "2222222222222222222222222222222222222222222222222222222222222222",
    )
    .unwrap();
    fs::write(tmp.join("assets/locations/creek_stage.10d"), &stage1).unwrap();
    fs::write(tmp.join("assets/locations/ridge_stage.10d"), &stage2).unwrap();

    let res = assemble_story_master(&json!({ "project_dir": tmp.to_string_lossy() }))
        .expect("real EXR + multi-10d assemble succeeds");

    assert_eq!(res["gate_story_v3"], "passed");
    assert_eq!(res["exr_source_mode"], "renders");
    assert_eq!(res["ingested_exr_frame_count"], 2);
    assert_eq!(res["master_resolution"], json!([64, 36]));
    assert_eq!(res["composed_10d_stages"], 2);
    assert!(res["oklab_continuity_delta_e00"].as_f64().unwrap() < 1.2);

    // Verify exported master EXR uses real 64x36 resolution and preserves DepthZ
    let master_exr = fs::read(tmp.join("exports/real-exr-stage_master_hdr16f.exr")).unwrap();
    let dec_master = decode_openexr2_scanline_image(&master_exr).unwrap();
    assert_eq!((dec_master.width, dec_master.height), (64, 36));
    assert_eq!(dec_master.non_finite_count, 0);
    assert!(dec_master.depth_z.as_ref().unwrap().iter().any(|&z| z > 4.0));

    // Verify exported vertical 9:16 EXR is cropped from real master (20x36)
    let vert_exr = fs::read(tmp.join("exports/real-exr-stage_vertical_9x16.exr")).unwrap();
    let dec_vert = decode_openexr2_scanline_image(&vert_exr).unwrap();
    assert_eq!((dec_vert.width, dec_vert.height), (20, 36));
    assert_eq!(dec_vert.non_finite_count, 0);

    // Verify composed QBDL .hmc holds real two-tier AREF/IOVR/INST stage assembly (not 5-vertex pyramid!)
    let hmc_bytes = fs::read(tmp.join("exports/real-exr-stage_plenum.hmc")).unwrap();
    let reader = BundleReader::parse(&hmc_bytes).expect("parse composed HMC");
    assert!(reader.entry("assets/locations/creek_stage.10d").is_some());
    assert!(reader.entry("assets/locations/ridge_stage.10d").is_some());
    let admitted = admit_leaf_assembly(&reader, "geometry/story_stage.10d")
        .expect("admit composed multi-shot stage assembly");
    assert_eq!(admitted.len(), 2);
    let asm_mesh = decode_hmc_leaf_assembly(&reader, "geometry/story_stage.10d")
        .expect("decode composed stage leaf meshes");
    assert_eq!(asm_mesh.triangle_count, 72); // 36 + 36 from two LocationStages
    let stage_proxy = decode_load_10d(reader.get("geometry/story_stage.10d").unwrap()).unwrap();
    assert_ne!(stage_proxy.vertex_count, 5);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn previs_guides_fallback_ingests_real_aov6_exrs_when_renders_empty() {
    let tmp = unique_tmp_dir("guides_fallback");
    setup_project_base(&tmp, "guides-fallback");
    write_previs_manifest(&tmp, &["shot_001"]);

    // Empty renders/, real 48x28 AOV6 guide EXR in previs/guides/
    let guide_exr = make_textured_aov6_exr(48, 28, [0.22, 0.24, 0.20], 6.0);
    fs::write(tmp.join("previs/guides/shot_001_aov6.exr"), &guide_exr).unwrap();

    // Single real 24-vertex stage in previs/
    let stage = build_holographic_v2_proxy_10d(
        "previs/shot_001_stage.10d",
        AssetCategory::LocationStage,
        "3333333333333333333333333333333333333333333333333333333333333333",
    )
    .unwrap();
    fs::write(tmp.join("previs/shot_001_stage.10d"), &stage).unwrap();

    let res = assemble_story_master(&json!({ "project_dir": tmp.to_string_lossy() }))
        .expect("fallback to previs/guides/*_aov6.exr succeeds");
    assert_eq!(res["exr_source_mode"], "previs_guides_aov6");
    assert_eq!(res["master_resolution"], json!([48, 28]));

    let hmc_bytes = fs::read(tmp.join("exports/guides-fallback_plenum.hmc")).unwrap();
    let reader = BundleReader::parse(&hmc_bytes).unwrap();
    let loaded_stage = decode_load_10d(reader.get("geometry/story_stage.10d").unwrap()).unwrap();
    assert_eq!(loaded_stage.vertex_count, 24);
    assert_eq!(loaded_stage.triangle_count, 36);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn non_finite_corrupt_and_missing_exr_fail_closed() {
    let tmp = unique_tmp_dir("exr_fail_closed");
    setup_project_base(&tmp, "exr-fail-closed");
    write_previs_manifest(&tmp, &["shot_001"]);
    fs::create_dir_all(tmp.join("assets/locations")).unwrap();
    let stage = build_holographic_v2_proxy_10d(
        "assets/locations/stage.10d",
        AssetCategory::LocationStage,
        "4444444444444444444444444444444444444444444444444444444444444444",
    )
    .unwrap();
    fs::write(tmp.join("assets/locations/stage.10d"), &stage).unwrap();

    // 1. Zero EXR frames in renders/ and previs/guides/ must fail closed
    let err_missing = assemble_story_master(&json!({ "project_dir": tmp.to_string_lossy() }))
        .expect_err("zero EXR frames must fail closed");
    assert!(err_missing.contains("OpenEXR"));

    // 2. Corrupt non-EXR bytes must fail closed
    fs::create_dir_all(tmp.join("renders/shot_001")).unwrap();
    fs::write(tmp.join("renders/shot_001/frame_000.exr"), b"NOT_AN_EXR").unwrap();
    let err_corrupt = assemble_story_master(&json!({ "project_dir": tmp.to_string_lossy() }))
        .expect_err("corrupt EXR must fail closed");
    assert!(err_corrupt.contains("corrupt OpenEXR"));

    // 3. NaN in beauty RGBA pixel must fail closed
    let mut px_nan = vec![
        PrevisPixelGuide64::from_raw_aov(
            [0.2, 0.2, 0.2, 1.0],
            3.0,
            [0.0, 0.0, 1.0],
            [0.0, 0.0],
            1,
            1.0,
            1,
            1,
            false,
        );
        16 * 16
    ];
    px_nan[5].beauty_proxy_rgba[1] = f32::NAN;
    let nan_exr = encode_openexr2_aov6_guides(16, 16, &px_nan).unwrap();
    fs::write(tmp.join("renders/shot_001/frame_000.exr"), &nan_exr).unwrap();
    let err_nan_rgb = assemble_story_master(&json!({ "project_dir": tmp.to_string_lossy() }))
        .expect_err("NaN RGBA pixel in EXR must fail closed");
    assert!(err_nan_rgb.contains("non-finite"));

    // 4. Inf in DepthZ auxiliary channel (with finite RGBA) must fail closed
    let mut px_depth_inf = vec![
        PrevisPixelGuide64::from_raw_aov(
            [0.2, 0.2, 0.2, 1.0],
            3.0,
            [0.0, 0.0, 1.0],
            [0.0, 0.0],
            1,
            1.0,
            1,
            1,
            false,
        );
        16 * 16
    ];
    px_depth_inf[8].depth_normal_octa[0] = f32::INFINITY;
    let depth_inf_exr = encode_openexr2_aov6_guides(16, 16, &px_depth_inf).unwrap();
    fs::write(tmp.join("renders/shot_001/frame_000.exr"), &depth_inf_exr).unwrap();
    let err_inf_depth = assemble_story_master(&json!({ "project_dir": tmp.to_string_lossy() }))
        .expect_err("Inf DepthZ pixel in EXR must fail closed");
    assert!(err_inf_depth.contains("non-finite"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn zero_five_vertex_pyramid_fallback_fails_closed_without_real_10d_stages() {
    let tmp = unique_tmp_dir("no_pyramid_fallback");
    setup_project_base(&tmp, "no-pyramid");
    write_previs_manifest(&tmp, &["shot_001"]);

    fs::create_dir_all(tmp.join("renders/shot_001")).unwrap();
    let clean_exr = make_textured_aov6_exr(32, 24, [0.20, 0.22, 0.24], 4.0);
    fs::write(tmp.join("renders/shot_001/frame_000.exr"), &clean_exr).unwrap();

    // No .10d files in assets/ or previs/ and no breakdown scenes: MUST fail closed (never fabricate 5-vertex pyramid)
    let err = assemble_story_master(&json!({ "project_dir": tmp.to_string_lossy() }))
        .expect_err("missing .10d stage must fail closed with zero 5-vertex pyramid fallback");
    assert!(err.contains("zero real `.10d` scene stages"));
    assert!(!tmp.join("exports/no-pyramid_plenum.hmc").exists());

    let _ = fs::remove_dir_all(&tmp);
}
