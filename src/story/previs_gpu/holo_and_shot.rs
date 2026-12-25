// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::spatial_math::pga::{motor_translate, Motor as EtalonPgaMotor};
use etalon_render::studio_story::studio_previs::SANCTUARY_POSE_BIT31;
use qualia_core_db::container_10d::integrity::check_whole_file_crc32c;
use qualia_core_db::container_10d::{
    decode_manifold_identity_v2, parse_section_table, Container10dHeader, ProvenanceSidecar,
    SectionType, TypedFieldRecord, FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE,
    HOLOGRAPHIC_PHASE_HEADER_SIZE, HOLOGRAPHIC_PHASE_TAG, MANIFOLD_IDENTITY_V2_MAX_FIELDS,
};
use qualia_core_db::render::assets::Mesh;
use qualia_core_db::render::compile_10d::{
    compile_mesh_to_10d_with_surface_reading, upgrade_legacy_10d_to_holographic_v2,
};
use std::fs;
use std::path::{Path, PathBuf};

use crate::story::breakdown_cube::{AssetCategory, ShotListEntry};

use super::bootstrap_10d::{build_holographic_v2_proxy_10d, sanitize_iri_slug};
use super::math::{read_f32_le, read_u16_le};
use super::raster_aov6::render_10d_stage_previs_aov6;
use super::skl2_pose::{
    actor_pose_to_stage_ellipsoids, evaluate_17joint_skl2_actor_pose, Skl2Archetype,
};
use super::types::{
    DecodedHoloMetadata, PrevisRenderConfig, StageAssetInstance, StagePrevisRenderOutput,
};

/// Inspect `HOLO` (`0x0306`) phase-space header and `M64HoloRecord` spectral metadata inside a `.10d` file.
pub fn inspect_10d_holo_metadata(
    container_10d_bytes: &[u8],
) -> Result<Option<DecodedHoloMetadata>, String> {
    check_whole_file_crc32c(container_10d_bytes).map_err(|e| format!("10d CRC failed: {e}"))?;
    let header =
        Container10dHeader::parse(container_10d_bytes).map_err(|e| format!("10d header: {e}"))?;
    let descs = parse_section_table(container_10d_bytes, &header)
        .map_err(|e| format!("10d section table: {e}"))?;

    let mut mid2_slice: Option<&[u8]> = None;
    let mut sidecar_slice: Option<&[u8]> = None;
    for d in descs {
        let start = d.byte_offset as usize;
        let end = start
            .checked_add(d.byte_length as usize)
            .ok_or_else(|| "10d section offset overflow".to_string())?;
        let slice = container_10d_bytes
            .get(start..end)
            .ok_or_else(|| "10d section out of bounds".to_string())?;
        match d.typ() {
            Some(SectionType::ManifoldIdentityV2) => mid2_slice = Some(slice),
            Some(SectionType::FieldSidecar) => sidecar_slice = Some(slice),
            _ => {}
        }
    }

    let (Some(mid2), Some(sidecar)) = (mid2_slice, sidecar_slice) else {
        return Ok(None);
    };

    let mut fields = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
    let (_, count) = decode_manifold_identity_v2(mid2, &[], &mut fields)
        .map_err(|e| format!("MID2 decode failed: {e}"))?;

    for f in &fields[..count] {
        if f.kind == FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE
            && f.payload_section_id == SectionType::FieldSidecar as u32
        {
            let off = f.payload_offset as usize;
            let len = f.payload_length as usize;
            if off.saturating_add(len) > sidecar.len() || len < HOLOGRAPHIC_PHASE_HEADER_SIZE {
                return Err("HOLO slice out of FieldSidecar bounds".to_string());
            }
            let holo = &sidecar[off..off + len];
            if holo[0..4] != HOLOGRAPHIC_PHASE_TAG {
                return Err("HOLO payload missing magic tag".to_string());
            }
            let holo_segment_count = read_u16_le(holo, 8);
            let max_harmonic_order = holo[12];
            let max_raymarch_steps = holo[13];
            let proxy_lens_kind = holo[15];
            let proxy_aabb_min = [
                read_f32_le(holo, 16),
                read_f32_le(holo, 20),
                read_f32_le(holo, 24),
            ];
            let proxy_aabb_max = [
                read_f32_le(holo, 28),
                read_f32_le(holo, 32),
                read_f32_le(holo, 36),
            ];

            let mut spectral_albedo_linear = [0.45f32, 0.48, 0.50];
            if holo_segment_count > 0 && holo.len() >= HOLOGRAPHIC_PHASE_HEADER_SIZE + 64 {
                let seg = &holo[HOLOGRAPHIC_PHASE_HEADER_SIZE..HOLOGRAPHIC_PHASE_HEADER_SIZE + 64];
                // M64HoloRecord::spectral_spd_base occupies bytes 48..54 ([b, bg, g, gr, r, nir])
                let b_srgb = f32::from(seg[48]) / 255.0;
                let g_srgb = f32::from(seg[50]) / 255.0;
                let r_srgb = f32::from(seg[52]) / 255.0;
                spectral_albedo_linear = [
                    r_srgb.powf(2.2).max(0.02),
                    g_srgb.powf(2.2).max(0.02),
                    b_srgb.powf(2.2).max(0.02),
                ];
            }

            return Ok(Some(DecodedHoloMetadata {
                proxy_aabb_min,
                proxy_aabb_max,
                proxy_lens_kind,
                holo_segment_count,
                max_harmonic_order,
                max_raymarch_steps,
                spectral_albedo_linear,
            }));
        }
    }

    Ok(None)
}

pub(super) fn build_default_stage_geometry_10d(scene_id: &str) -> Result<Vec<u8>, String> {
    let positions = vec![
        [-6.0, 0.0, -6.0],
        [6.0, 0.0, -6.0],
        [6.0, 0.0, 6.0],
        [-6.0, 0.0, 6.0],
        [-5.5, 0.0, 4.6],
        [5.5, 0.0, 4.2],
        [5.5, 3.6, 4.2],
        [-5.5, 3.6, 4.6],
        [-4.2, 0.0, -1.5],
        [-4.2, 0.0, 4.6],
        [-4.2, 3.2, 4.6],
        [-4.2, 3.2, -1.5],
        [1.6, 0.0, 1.2],
        [2.4, 0.0, 1.2],
        [2.4, 1.4, 1.2],
        [1.6, 1.4, 1.2],
        [1.6, 0.0, 2.0],
        [2.4, 0.0, 2.0],
        [2.4, 1.4, 2.0],
        [1.6, 1.4, 2.0],
    ];
    let triangles = vec![
        [0, 3, 2],
        [0, 2, 1],
        [4, 5, 6],
        [4, 6, 7],
        [8, 9, 10],
        [8, 10, 11],
        [12, 15, 14],
        [12, 14, 13],
        [16, 17, 18],
        [16, 18, 19],
        [15, 19, 18],
        [15, 18, 14],
        [12, 16, 19],
        [12, 19, 15],
        [13, 14, 18],
        [13, 18, 17],
        [12, 13, 17],
        [12, 17, 16],
    ];
    let mut colors = Vec::with_capacity(positions.len());
    for i in 0..positions.len() {
        if i < 4 {
            colors.push([0.22, 0.24, 0.23, 1.0]);
        } else if i < 8 {
            colors.push([0.34, 0.42, 0.48, 1.0]);
        } else if i < 12 {
            colors.push([0.44, 0.36, 0.28, 1.0]);
        } else {
            colors.push([0.62, 0.32, 0.22, 1.0]);
        }
    }
    let mesh = Mesh {
        positions,
        triangles,
        min: [-6.0, 0.0, -6.0],
        max: [6.0, 3.6, 6.0],
    };
    let prov = ProvenanceSidecar::new(
        format!("stage:{scene_id}").into_bytes(),
        "application/vnd.qualia.story-stage+json",
        "CC-BY-NC-ND-4.0",
    );
    let legacy = compile_mesh_to_10d_with_surface_reading(&mesh, Some(&prov), &colors)
        .map_err(|e| format!("compile default stage 10d: {e}"))?;
    let slug = sanitize_iri_slug(scene_id);
    let iri = format!("urn:qualia:story:stage:{slug}");
    upgrade_legacy_10d_to_holographic_v2(&legacy, &iri, 0x55, [0.0; 10])
        .map_err(|e| format!("upgrade stage to holographic v2: {e}"))
}

/// Render a `ShotListEntry` directly into a full 3D `.10d` OpenEXR 2.0 AOV6 guide buffer,
/// combining stage `.10d` geometry, callout props, and 17-joint `SKL2` articulated actor limbs.
pub fn render_shot_entry_previs_aov6(
    shot: &ShotListEntry,
    prev_shot: Option<&ShotListEntry>,
    project_root: Option<&Path>,
    stage_10d_bytes: Option<&[u8]>,
    tainted_sanctuary: bool,
    config: &PrevisRenderConfig,
) -> Result<StagePrevisRenderOutput, String> {
    let owned_stage = match stage_10d_bytes {
        Some(b) => b.to_vec(),
        None => {
            let mut disk_bytes: Option<Vec<u8>> = None;
            if let Some(root) = project_root {
                let loc_dir = root.join("assets/locations");
                if let Ok(entries) = fs::read_dir(&loc_dir) {
                    let mut paths: Vec<PathBuf> = entries
                        .filter_map(Result::ok)
                        .map(|e| e.path())
                        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("10d"))
                        .collect();
                    paths.sort();
                    if let Some(first) = paths.first() {
                        disk_bytes = fs::read(first).ok();
                    }
                }
            }
            match disk_bytes {
                Some(b) => b,
                None => build_default_stage_geometry_10d(&shot.scene_id)?,
            }
        }
    };

    let mut instances = vec![StageAssetInstance {
        asset_id: 1,
        material_id: 101,
        pose_class_mask: 1,
        is_protected_natural_person: false,
        double_sided: true,
        container_10d_bytes: &owned_stage,
        model_motor: EtalonPgaMotor::identity(),
        prev_model_motor: None,
        fallback_albedo: [0.36, 0.38, 0.40],
    }];

    let mut callout_10d_blobs: Vec<(u32, EtalonPgaMotor, Vec<u8>)> = Vec::new();
    for (idx, co) in shot.callouts.iter().enumerate() {
        if let Some(anchor) = co.anchor_world_xyz {
            let prop_bytes = build_holographic_v2_proxy_10d(
                &format!("assets/props/{}.10d", co.callout_id),
                AssetCategory::HeroProp,
                &shot.recipe_digest_blake3,
            )?;
            callout_10d_blobs.push((200 + (idx as u32), motor_translate(anchor), prop_bytes));
        }
    }
    for (aid, motor, blob) in &callout_10d_blobs {
        instances.push(StageAssetInstance {
            asset_id: *aid,
            material_id: *aid + 1000,
            pose_class_mask: 2,
            is_protected_natural_person: false,
            double_sided: true,
            container_10d_bytes: blob,
            model_motor: *motor,
            prev_model_motor: None,
            fallback_albedo: [0.72, 0.48, 0.22],
        });
    }

    let (a_pos, b_pos) = match &shot.stage_axis {
        Some(ax) => (ax.actor_a_pos, ax.actor_b_pos),
        None => ([-0.9, 0.0, 0.2], [0.9, 0.0, 0.4]),
    };
    let yaw_a = (b_pos[0] - a_pos[0]).atan2(b_pos[2] - a_pos[2]);
    let yaw_b = (a_pos[0] - b_pos[0]).atan2(a_pos[2] - b_pos[2]);
    let pose_mask_a = if tainted_sanctuary {
        SANCTUARY_POSE_BIT31 | 10
    } else {
        10
    };

    let pose_a = evaluate_17joint_skl2_actor_pose(
        "actor_a",
        Skl2Archetype::Humanoid,
        a_pos,
        yaw_a,
        0.25,
        &shot.camera_rig,
        config.width,
        config.height,
        tainted_sanctuary,
        pose_mask_a,
    )?;
    let prev_pose_a = evaluate_17joint_skl2_actor_pose(
        "actor_a",
        Skl2Archetype::Humanoid,
        a_pos,
        yaw_a,
        0.15,
        prev_shot.map(|s| &s.camera_rig).unwrap_or(&shot.camera_rig),
        config.width,
        config.height,
        tainted_sanctuary,
        pose_mask_a,
    )?;
    let pose_b = evaluate_17joint_skl2_actor_pose(
        "actor_b",
        Skl2Archetype::Humanoid,
        b_pos,
        yaw_b,
        0.65,
        &shot.camera_rig,
        config.width,
        config.height,
        false,
        11,
    )?;
    let prev_pose_b = evaluate_17joint_skl2_actor_pose(
        "actor_b",
        Skl2Archetype::Humanoid,
        b_pos,
        yaw_b,
        0.55,
        prev_shot.map(|s| &s.camera_rig).unwrap_or(&shot.camera_rig),
        config.width,
        config.height,
        false,
        11,
    )?;

    let mut ellipsoids = actor_pose_to_stage_ellipsoids(
        &pose_a,
        Some(&prev_pose_a),
        10,
        201,
        [0.24, 0.56, 0.68],
    );
    ellipsoids.extend(actor_pose_to_stage_ellipsoids(
        &pose_b,
        Some(&prev_pose_b),
        11,
        202,
        [0.72, 0.44, 0.28],
    ));

    render_10d_stage_previs_aov6(
        &shot.camera_rig,
        prev_shot.map(|s| &s.camera_rig),
        &instances,
        &ellipsoids,
        config,
    )
}
