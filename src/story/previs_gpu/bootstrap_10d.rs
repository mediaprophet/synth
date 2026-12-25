// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::container_10d::integrity::check_whole_file_crc32c;
use qualia_core_db::container_10d::skeletal_container::{attach_skl2_section_into, read_skl2_section};
use qualia_core_db::container_10d::skeletal_section::{
    KinematicSolverRegime, SkeletalSectionPayload, Skl2JointDescriptorV2, SwingTwistConeLimits,
    SKL2_NONE_INDEX,
};
use qualia_core_db::container_10d::{Container10dHeader, ProvenanceSidecar};
use qualia_core_db::q_hash;
use qualia_core_db::render::assets::Mesh;
use qualia_core_db::render::compile_10d::{
    compile_mesh_to_10d_with_surface_reading, upgrade_legacy_10d_to_holographic_v2,
};
use qualia_core_db::render::portal_load_10d::decode_load_10d_with_emf;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use crate::story::breakdown_cube::{
    AssetCategory, AssetExtension, BreakdownScheduleCube, MissingAssetGapReport,
};

use super::math::dot3;
use super::skl2_pose::HUMANOID_17_TEMPLATE;
use super::types::SKL2_GUIDE_JOINT_COUNT;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bootstrapped10dAssetReceipt {
    pub asset_ref: String,
    pub disk_path: String,
    pub category: AssetCategory,
    pub bytes_len: usize,
    pub vertex_count: u32,
    pub triangle_count: u32,
    pub holo_segment_count: u16,
    pub has_skl2: bool,
    pub crc32c: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bootstrap10dReport {
    pub schema: String,
    pub bootstrapped_count: usize,
    pub skipped_non_10d_count: usize,
    pub bootstrapped_assets: Vec<Bootstrapped10dAssetReceipt>,
}

pub(super) fn sanitize_iri_slug(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.' | ':') {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "asset".to_string()
    } else {
        trimmed.to_string()
    }
}

fn append_box_mesh(
    positions: &mut Vec<[f32; 3]>,
    triangles: &mut Vec<[u32; 3]>,
    colors: &mut Vec<[f32; 4]>,
    min: [f32; 3],
    max: [f32; 3],
    color: [f32; 4],
) {
    let base = positions.len() as u32;
    let [x0, y0, z0] = min;
    let [x1, y1, z1] = max;
    let corners = [
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    ];
    positions.extend_from_slice(&corners);
    colors.extend_from_slice(&[color; 8]);
    let box_tris: [[u32; 3]; 12] = [
        [0, 3, 2],
        [0, 2, 1],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [3, 7, 6],
        [3, 6, 2],
        [0, 4, 7],
        [0, 7, 3],
        [1, 2, 6],
        [1, 6, 5],
    ];
    for t in box_tris {
        triangles.push([base + t[0], base + t[1], base + t[2]]);
    }
}

fn build_category_proxy_mesh(
    category: AssetCategory,
    digest_seed: &str,
) -> (Mesh, Vec<[f32; 4]>) {
    let h = blake3::hash(digest_seed.as_bytes());
    let hb = h.as_bytes();
    let hue_tint = [
        0.24 + 0.45 * (f32::from(hb[0]) / 255.0),
        0.24 + 0.45 * (f32::from(hb[1]) / 255.0),
        0.24 + 0.45 * (f32::from(hb[2]) / 255.0),
        1.0,
    ];

    let mut positions = Vec::new();
    let mut triangles = Vec::new();
    let mut colors = Vec::new();

    match category {
        AssetCategory::CharacterRig => {
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-0.18, 0.0, -0.10],
                [-0.03, 0.85, 0.10],
                [hue_tint[0] * 0.7, hue_tint[1] * 0.7, hue_tint[2] * 0.8, 1.0],
            );
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [0.03, 0.0, -0.10],
                [0.18, 0.85, 0.10],
                [hue_tint[0] * 0.7, hue_tint[1] * 0.7, hue_tint[2] * 0.8, 1.0],
            );
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-0.24, 0.85, -0.14],
                [0.24, 1.48, 0.14],
                hue_tint,
            );
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-0.11, 1.50, -0.11],
                [0.11, 1.76, 0.11],
                [0.74, 0.56, 0.46, 1.0],
            );
        }
        AssetCategory::LocationStage => {
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-6.0, -0.1, -6.0],
                [6.0, 0.0, 6.0],
                [0.22, 0.24, 0.23, 1.0],
            );
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-6.0, 0.0, 4.8],
                [6.0, 3.8, 5.2],
                [0.32, 0.38, 0.44, 1.0],
            );
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-5.2, 0.0, -2.0],
                [-4.8, 3.4, 4.8],
                hue_tint,
            );
        }
        AssetCategory::WardrobeGarment => {
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-0.27, 0.65, -0.16],
                [0.27, 1.45, 0.16],
                hue_tint,
            );
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-0.36, 1.15, -0.12],
                [0.36, 1.42, 0.12],
                [hue_tint[0] * 0.85, hue_tint[1] * 0.85, hue_tint[2] * 0.85, 1.0],
            );
        }
        AssetCategory::VfxCache => {
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-0.45, 0.0, -0.45],
                [0.45, 0.70, 0.45],
                [0.58, 0.66, 0.72, 1.0],
            );
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-0.30, 0.65, -0.30],
                [0.30, 1.45, 0.30],
                [0.68, 0.74, 0.80, 1.0],
            );
        }
        AssetCategory::HeroProp | AssetCategory::AudioStem | AssetCategory::SceneBundle => {
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-0.38, 0.0, -0.28],
                [0.38, 0.56, 0.28],
                hue_tint,
            );
            append_box_mesh(
                &mut positions,
                &mut triangles,
                &mut colors,
                [-0.22, 0.56, -0.18],
                [0.22, 0.86, 0.18],
                [hue_tint[0] * 1.15, hue_tint[1] * 1.1, hue_tint[2] * 0.9, 1.0],
            );
        }
    }

    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in &positions {
        for axis in 0..3 {
            min[axis] = min[axis].min(p[axis]);
            max[axis] = max[axis].max(p[axis]);
        }
    }
    (
        Mesh {
            positions,
            triangles,
            min,
            max,
        },
        colors,
    )
}

fn build_default_17_joint_skl2_payload(entity_iri: &str) -> SkeletalSectionPayload {
    let mut joints = Vec::with_capacity(SKL2_GUIDE_JOINT_COUNT);
    for (idx, jt) in HUMANOID_17_TEMPLATE.iter().enumerate() {
        let joint_id = q_hash(&format!("{entity_iri}#skl2:{}", jt.name)).max(1);
        let parent_index = jt.parent.unwrap_or(SKL2_NONE_INDEX);
        let bone_len = dot3(jt.offset, jt.offset).sqrt().max(0.05);
        joints.push(Skl2JointDescriptorV2::new(
            joint_id,
            parent_index,
            SwingTwistConeLimits::symmetric(0.85, 0.45),
            KinematicSolverRegime::ArticulatedRigidBodyDca,
            1150.0,
            0.32,
            bone_len,
            if idx == 0 { 12.0 } else { 3.5 },
            6,
            0,
            220,
        ));
    }
    SkeletalSectionPayload::new(joints)
}

/// Compile and seal a genuine Holographic 10D v2 (`HOLO 0x0306` + `MID2` + `PROC` + `PRV1`,
/// plus 17-joint `SKL2` v2 for `CharacterRig`) `.10d` proxy container.
pub fn build_holographic_v2_proxy_10d(
    asset_ref: &str,
    category: AssetCategory,
    recipe_digest_blake3: &str,
) -> Result<Vec<u8>, String> {
    let (mesh, surface_colors) = build_category_proxy_mesh(category, recipe_digest_blake3);
    let source_doc = format!(
        "{{\"asset_ref\":\"{asset_ref}\",\"recipe_blake3\":\"{recipe_digest_blake3}\"}}"
    );
    let provenance = ProvenanceSidecar::new(
        source_doc.into_bytes(),
        "application/vnd.qualia.story-proxy+json",
        "CC-BY-NC-ND-4.0",
    );
    let legacy = compile_mesh_to_10d_with_surface_reading(&mesh, Some(&provenance), &surface_colors)
        .map_err(|e| format!("compile .10d proxy mesh failed: {e}"))?;

    let entity_iri = format!("urn:qualia:story:bootstrap:{}", sanitize_iri_slug(asset_ref));
    let mut v2_bytes = upgrade_legacy_10d_to_holographic_v2(&legacy, &entity_iri, 0x55, [0.0; 10])
        .map_err(|e| format!("upgrade proxy .10d to Holographic v2 failed: {e}"))?;

    if category == AssetCategory::CharacterRig {
        let skl2 = build_default_17_joint_skl2_payload(&entity_iri);
        let mut scratch = vec![0u8; skl2.encoded_v2_size() + 64];
        let mut out = vec![0u8; v2_bytes.len() + scratch.len() + 512];
        let written = attach_skl2_section_into(&v2_bytes, &skl2, &mut scratch, &mut out)
            .map_err(|e| format!("attach SKL2 v2 to character proxy .10d failed: {e:?}"))?;
        out.truncate(written);
        v2_bytes = out;
    }

    check_whole_file_crc32c(&v2_bytes).map_err(|e| format!("self-verify .10d CRC failed: {e}"))?;
    let loaded = decode_load_10d_with_emf(&v2_bytes, false, None)?;
    if loaded.governance_refused || loaded.holo_segment_count == 0 {
        return Err("bootstrapped .10d missing HOLO segments or provenance attestation".to_string());
    }
    Ok(v2_bytes)
}

fn resolve_missing_asset_path(project_root: &Path, asset_ref: &str) -> PathBuf {
    let p = Path::new(asset_ref);
    if p.is_absolute() {
        p.to_path_buf()
    } else if asset_ref.starts_with("assets/") {
        project_root.join(asset_ref)
    } else {
        project_root.join("assets").join(asset_ref)
    }
}

/// Bootstrap sealed Holographic 10D v2 `.10d` proxy assets on disk for every missing `.10d`
/// dependency reported by [`BreakdownScheduleCube::scan_missing_assets`] (`FR-PRV-01`).
pub fn bootstrap_missing_10d_assets(
    project_root: &Path,
    report: &MissingAssetGapReport,
) -> Result<Bootstrap10dReport, String> {
    let mut bootstrapped_assets = Vec::new();
    let mut skipped_non_10d_count = 0usize;

    for desc in &report.missing_assets {
        if desc.extension != AssetExtension::TenD {
            skipped_non_10d_count += 1;
            continue;
        }
        let target_path = resolve_missing_asset_path(project_root, &desc.asset_ref);
        if let Some(parent) = target_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("create asset dir `{}` failed: {e}", parent.display()))?;
        }
        let bytes = build_holographic_v2_proxy_10d(
            &desc.asset_ref,
            desc.category,
            &desc.recipe_digest_blake3,
        )?;
        let header = Container10dHeader::parse(&bytes)
            .map_err(|e| format!("bootstrapped .10d header check failed: {e}"))?;
        let loaded = decode_load_10d_with_emf(&bytes, false, None)?;
        let has_skl2 = read_skl2_section(&bytes).is_ok();

        fs::write(&target_path, &bytes)
            .map_err(|e| format!("write `{}` failed: {e}", target_path.display()))?;

        bootstrapped_assets.push(Bootstrapped10dAssetReceipt {
            asset_ref: desc.asset_ref.clone(),
            disk_path: target_path.to_string_lossy().to_string(),
            category: desc.category,
            bytes_len: bytes.len(),
            vertex_count: loaded.vertex_count,
            triangle_count: loaded.triangle_count,
            holo_segment_count: loaded.holo_segment_count,
            has_skl2,
            crc32c: header.header_crc32c,
        });
    }

    Ok(Bootstrap10dReport {
        schema: "synth.story-bootstrap-10d/v1".to_string(),
        bootstrapped_count: bootstrapped_assets.len(),
        skipped_non_10d_count,
        bootstrapped_assets,
    })
}

/// Convenience helper: scan missing `.10d` assets on a `BreakdownScheduleCube` and bootstrap all of them.
pub fn scan_and_bootstrap_missing_10d(
    cube: &BreakdownScheduleCube,
    project_root: &Path,
) -> Result<(Bootstrap10dReport, MissingAssetGapReport), String> {
    let initial_gap = cube.scan_missing_assets(project_root);
    let bootstrap_report = bootstrap_missing_10d_assets(project_root, &initial_gap)?;
    let post_gap = cube.scan_missing_assets(project_root);
    Ok((bootstrap_report, post_gap))
}
