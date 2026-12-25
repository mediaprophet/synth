// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::spatial_math::pga::{motor_translate, Motor as EtalonPgaMotor};
use etalon_render::studio_story::studio_previs::{
    decode_openexr2_header_channels, octa_decode_unit_normal, OPENEXR_MAGIC, SANCTUARY_POSE_BIT31,
};
use qualia_core_db::story_bible::FLICKS_PER_SECOND;
use std::collections::BTreeSet;

use crate::story::breakdown_cube::{AssetCategory, CameraRigSpec, CameraRigType, ShotListEntry, ShotScale};

use super::bootstrap_10d::build_holographic_v2_proxy_10d;
use super::holo_and_shot::{build_default_stage_geometry_10d, render_shot_entry_previs_aov6};
use super::math::read_f32_le;
use super::raster_aov6::{compute_aov6_depth_normal_histograms, render_10d_stage_previs_aov6};
use super::skl2_pose::{
    actor_pose_to_stage_ellipsoids, evaluate_17joint_skl2_actor_pose, Skl2Archetype,
};
use super::types::{PrevisRenderConfig, StageAssetInstance};

#[inline]
fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

#[inline]
fn read_u64_le(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ])
}

fn decode_exr_aov6_channels(exr_bytes: &[u8], width: usize, height: usize) -> Vec<[f32; 10]> {
    let mut cursor = 8usize;
    while cursor < exr_bytes.len() {
        if exr_bytes[cursor] == 0 {
            cursor += 1;
            break;
        }
        let name_end = exr_bytes[cursor..].iter().position(|&b| b == 0).unwrap() + cursor;
        cursor = name_end + 1;
        let type_end = exr_bytes[cursor..].iter().position(|&b| b == 0).unwrap() + cursor;
        cursor = type_end + 1;
        let size = read_u32_le(exr_bytes, cursor) as usize;
        cursor += 4 + size;
    }
    let mut out = vec![[0.0f32; 10]; width * height];
    for y in 0..height {
        let off_entry = cursor + y * 8;
        let chunk_off = read_u64_le(exr_bytes, off_entry) as usize;
        let row_y = i32::from_le_bytes([
            exr_bytes[chunk_off],
            exr_bytes[chunk_off + 1],
            exr_bytes[chunk_off + 2],
            exr_bytes[chunk_off + 3],
        ]);
        assert_eq!(row_y as usize, y);
        let mut p = chunk_off + 8;
        for ch in 0..10 {
            for x in 0..width {
                out[y * width + x][ch] = read_f32_le(exr_bytes, p);
                p += 4;
            }
        }
    }
    out
}

#[test]
fn test_real_3d_10d_previs_rasterizer_non_degenerate_depth_normal_motion_and_sanctuary() {
    let stage_10d = build_default_stage_geometry_10d("scene_01").expect("stage .10d");
    let prop_10d = build_holographic_v2_proxy_10d(
        "assets/props/hydro_manifold.10d",
        AssetCategory::HeroProp,
        "a9c4b3207f1e889900112233445566778899aabbccddeeff0011223344556677",
    )
    .expect("prop .10d");

    let cam_curr = CameraRigSpec {
        focal_length_mm: 35.0,
        sensor_width_mm: 36.0,
        f_stop: 2.8,
        position: [0.4, 1.65, -3.6],
        look_at: [0.0, 1.1, 1.0],
        rig_type: CameraRigType::Dolly,
    };
    let cam_prev = CameraRigSpec {
        focal_length_mm: 35.0,
        sensor_width_mm: 36.0,
        f_stop: 2.8,
        position: [0.1, 1.65, -3.9],
        look_at: [0.0, 1.1, 1.0],
        rig_type: CameraRigType::Dolly,
    };

    let pose_public = evaluate_17joint_skl2_actor_pose(
        "actor_public",
        Skl2Archetype::Humanoid,
        [-0.85, 0.0, 0.6],
        0.7,
        0.3,
        &cam_curr,
        320,
        180,
        false,
        10,
    )
    .expect("actor pose");
    let pose_prev = evaluate_17joint_skl2_actor_pose(
        "actor_public",
        Skl2Archetype::Humanoid,
        [-0.85, 0.0, 0.6],
        0.65,
        0.2,
        &cam_prev,
        320,
        180,
        false,
        10,
    )
    .expect("prev actor pose");

    let ellipsoids = actor_pose_to_stage_ellipsoids(
        &pose_public,
        Some(&pose_prev),
        42,
        301,
        [0.22, 0.58, 0.72],
    );

    let instances = [
        StageAssetInstance {
            asset_id: 1,
            material_id: 101,
            pose_class_mask: 1,
            is_protected_natural_person: false,
            double_sided: true,
            container_10d_bytes: &stage_10d,
            model_motor: EtalonPgaMotor::identity(),
            prev_model_motor: None,
            fallback_albedo: [0.3, 0.3, 0.3],
        },
        StageAssetInstance {
            asset_id: 2,
            material_id: 102,
            pose_class_mask: 2,
            is_protected_natural_person: false,
            double_sided: true,
            container_10d_bytes: &prop_10d,
            model_motor: motor_translate([0.9, 0.0, -0.4]),
            prev_model_motor: Some(motor_translate([0.82, 0.0, -0.4])),
            fallback_albedo: [0.6, 0.4, 0.2],
        },
    ];

    let cfg = PrevisRenderConfig::default();
    let out = render_10d_stage_previs_aov6(
        &cam_curr,
        Some(&cam_prev),
        &instances,
        &ellipsoids,
        &cfg,
    )
    .expect("3D stage previs render succeeds");

    assert_eq!((out.width, out.height), (320, 180));
    assert_eq!(out.pixels.len(), 320 * 180);
    assert!(out.triangles_clipped_and_drawn > 10);
    assert!(out.ellipsoids_drawn >= 4);
    assert!(out.pixels_covered > 10_000);
    assert_eq!(&out.openexr_bytes[0..4], &OPENEXR_MAGIC);

    let (ew, eh, channels) =
        decode_openexr2_header_channels(&out.openexr_bytes).expect("EXR header");
    assert_eq!((ew, eh), (320, 180));
    assert!(channels.contains(&"DepthZ".to_string()));
    assert!(channels.contains(&"NormalOctX".to_string()));
    assert!(channels.contains(&"NormalOctY".to_string()));
    assert!(channels.contains(&"MotionX".to_string()));

    let exr_px = decode_exr_aov6_channels(&out.openexr_bytes, 320, 180);
    let mut exr_depths = BTreeSet::new();
    let mut exr_normals = BTreeSet::new();
    let mut non_zero_motion = 0usize;
    for row in &exr_px {
        let depth = row[2];
        assert!(depth.is_finite());
        if depth > 0.1 && depth < cfg.far_m * 0.99 {
            exr_depths.insert((depth * 4.0).round() as i32);
        }
        let n = octa_decode_unit_normal([row[6], row[7]]);
        let octant = (u8::from(n[0] >= 0.0))
            | (u8::from(n[1] >= 0.0) << 1)
            | (u8::from(n[2] >= 0.0) << 2);
        exr_normals.insert(octant);
        if row[4].abs() > 1.0e-4 || row[5].abs() > 1.0e-4 {
            non_zero_motion += 1;
        }
    }
    assert!(
        exr_depths.len() >= 10,
        "expected multi-plane 3D DepthZ histogram (not a flat ramp), got {} bins",
        exr_depths.len()
    );
    assert!(
        exr_normals.len() >= 5,
        "expected multi-orientation world normals across stage/prop/limbs, got {} octants",
        exr_normals.len()
    );
    assert!(
        non_zero_motion > 10_000,
        "expected camera+actor screen-space motion vectors, got {non_zero_motion}"
    );

    let pose_tainted = evaluate_17joint_skl2_actor_pose(
        "actor_sanctuary",
        Skl2Archetype::Humanoid,
        [-0.4, 0.0, 0.2],
        0.0,
        0.3,
        &cam_curr,
        320,
        180,
        true,
        SANCTUARY_POSE_BIT31 | 7,
    )
    .expect("tainted pose");
    let tainted_ellipsoids = actor_pose_to_stage_ellipsoids(
        &pose_tainted,
        None,
        77,
        404,
        [0.8, 0.2, 0.2],
    );
    let scrubbed_out = render_10d_stage_previs_aov6(
        &cam_curr,
        None,
        &instances[..1],
        &tainted_ellipsoids,
        &cfg,
    )
    .expect("scrubbed previs render");
    let hist = compute_aov6_depth_normal_histograms(&scrubbed_out.pixels, cfg.far_m);
    assert!(
        hist.sanctuary_scrubbed_pixels > 200,
        "protected natural person silhouette must be Sanctuary-scrubbed"
    );
    assert!(
        hist.foreground_pixels > 5000,
        "unprotected stage floor/walls remain visible"
    );
}

#[test]
fn test_frustum_near_plane_clipping_and_shot_entry_render() {
    let shot = ShotListEntry {
        shot_id: "shot_001_A".to_string(),
        scene_id: "scene_01".to_string(),
        beat_id: "beat_001".to_string(),
        scale: ShotScale::MediumTwoShot,
        camera_rig: CameraRigSpec {
            focal_length_mm: 28.0,
            sensor_width_mm: 36.0,
            f_stop: 2.8,
            position: [0.0, 1.5, -2.5],
            look_at: [0.0, 1.1, 1.5],
            rig_type: CameraRigType::Steadicam,
        },
        stage_axis: None,
        is_neutral_bridge_shot: false,
        start_flicks: 0,
        duration_flicks: FLICKS_PER_SECOND * 3,
        callouts: Vec::new(),
        fork_point: None,
        recipe_digest_blake3: "deadbeef".repeat(8),
    };
    let cfg = PrevisRenderConfig {
        width: 320,
        height: 180,
        ..PrevisRenderConfig::default()
    };
    let out = render_shot_entry_previs_aov6(&shot, None, None, None, false, &cfg)
        .expect("shot entry previs with near-plane clipping succeeds");
    assert!(out.distinct_depth_bins >= 10);
    assert!(out.distinct_normal_octants >= 4);
    assert!(out
        .pixels
        .iter()
        .all(|p| p.depth_normal_octa[0].is_finite() && p.beauty_proxy_rgba[0].is_finite()));
}
