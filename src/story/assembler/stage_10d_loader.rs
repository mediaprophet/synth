// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::container_10d::integrity::check_whole_file_crc32c;
use qualia_core_db::container_10d::{
    Container10dHeader, TypedFieldRecord, TypedPayloadResolver, FIELD_KIND_ARCHETYPE_REF,
    FIELD_KIND_INSTANCE_BATCH, FIELD_KIND_INSTANCE_OVERRIDES, MANIFOLD_IDENTITY_V2_MAX_FIELDS,
};
use qualia_core_db::render::compile_10d::upgrade_legacy_10d_to_holographic_v2;
use qualia_core_db::render::portal_load_10d::decode_load_10d_with_emf;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::exr_io::{collect_sorted_files_recursive_by_ext, sanitize_iri_slug};
use crate::story::bible_and_script::ParsedSceneAst;
use crate::story::breakdown_cube::BreakdownScheduleCube;
use crate::story::previs_gpu::scan_and_bootstrap_missing_10d;

pub(super) struct LoadedStage10d {
    pub bundle_key: String,
    pub bytes: Vec<u8>,
    pub sha256: [u8; 32],
    pub entity_id: [u8; 16],
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub is_location_stage: bool,
    pub is_assembly: bool,
}

fn sanitize_bundle_key(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let norm = rel.to_string_lossy().replace('\\', "/");
    let trimmed = norm.trim_start_matches('/');
    if trimmed.is_empty()
        || trimmed == "geometry/story_stage.10d"
        || trimmed.contains(':')
        || trimmed.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..")
    {
        let fname = path
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| sanitize_iri_slug(s.trim_end_matches(".10d")))
            .unwrap_or_else(|| "stage".to_string());
        format!("assets/stages/{fname}.10d")
    } else {
        trimmed.to_string()
    }
}

fn collect_real_10d_paths(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut raw_paths = Vec::new();
    collect_sorted_files_recursive_by_ext(&root.join("assets/locations"), "10d", &mut raw_paths)?;
    collect_sorted_files_recursive_by_ext(&root.join("previs"), "10d", &mut raw_paths)?;
    collect_sorted_files_recursive_by_ext(&root.join("assets"), "10d", &mut raw_paths)?;

    let mut seen = BTreeSet::new();
    let mut unique = Vec::new();
    for p in raw_paths {
        let key = sanitize_bundle_key(root, &p);
        if seen.insert(key) {
            unique.push(p);
        }
    }
    Ok(unique)
}

pub(super) fn load_and_validate_10d_stages(
    root: &Path,
    project_did: &str,
    project_iri: &str,
    scenes: &[ParsedSceneAst],
) -> Result<Vec<LoadedStage10d>, String> {
    let mut paths = collect_real_10d_paths(root)?;
    if paths.is_empty() {
        if scenes.is_empty() {
            return Err(
                "fail-closed: zero real `.10d` scene stages found in `assets/` or `previs/` and no breakdown scenes available (refusing 5-vertex pyramid placeholder)"
                    .to_string(),
            );
        }
        let cube = BreakdownScheduleCube::from_scenes(project_did, scenes);
        scan_and_bootstrap_missing_10d(&cube, root)?;
        paths = collect_real_10d_paths(root)?;
        if paths.is_empty() {
            return Err(
                "fail-closed: zero real `.10d` scene stages produced from scene breakdown"
                    .to_string(),
            );
        }
    }

    let mut loaded_stages = Vec::with_capacity(paths.len());
    for (idx, path) in paths.into_iter().enumerate() {
        let raw_bytes = fs::read(&path)
            .map_err(|e| format!("fail-closed: read `.10d` `{}` failed: {e}", path.display()))?;
        check_whole_file_crc32c(&raw_bytes)
            .map_err(|e| format!("fail-closed: `.10d` `{}` CRC-32C failed: {e}", path.display()))?;
        Container10dHeader::parse(&raw_bytes)
            .map_err(|e| format!("fail-closed: `.10d` `{}` header failed: {e}", path.display()))?;
        let gpu_bufs = decode_load_10d_with_emf(&raw_bytes, false, None).map_err(|e| {
            format!(
                "fail-closed: `.10d` `{}` decode failed: {e}",
                path.display()
            )
        })?;
        if gpu_bufs.governance_refused {
            return Err(format!(
                "fail-closed: `.10d` `{}` refused by governance attestation check",
                path.display()
            ));
        }

        let bundle_key = sanitize_bundle_key(root, &path);
        let mut scratch = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
        let mut fields = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
        let needs_v2_upgrade = match TypedPayloadResolver::new(&raw_bytes, &[], &mut scratch, &mut fields) {
            Ok(view) => view.identity().is_none() || gpu_bufs.holo_segment_count == 0,
            Err(_) => true,
        };

        let bytes = if needs_v2_upgrade {
            let leaf_iri = format!(
                "{project_iri}:leaf:{idx}:{}",
                sanitize_iri_slug(&bundle_key)
            );
            upgrade_legacy_10d_to_holographic_v2(&raw_bytes, &leaf_iri, 0x55, [0.0; 10])
                .map_err(|e| format!("upgrade `{}` to Holographic 10D v2 failed: {e}", path.display()))?
        } else {
            raw_bytes
        };

        let mut v_scratch = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
        let mut v_fields = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
        let view = TypedPayloadResolver::new(&bytes, &[], &mut v_scratch, &mut v_fields)
            .map_err(|e| format!("validate `{}` MID2 failed: {e}", path.display()))?;
        let entity_id = view
            .identity()
            .ok_or_else(|| format!("`.10d` `{}` missing MID2 identity", path.display()))?
            .entity_id
            .0;
        let aref_count = view.payloads_of_kind(FIELD_KIND_ARCHETYPE_REF).count();
        let is_assembly = aref_count > 1
            || (aref_count == 1
                && view.payloads_of_kind(FIELD_KIND_INSTANCE_BATCH).next().is_some()
                && view
                    .payloads_of_kind(FIELD_KIND_INSTANCE_OVERRIDES)
                    .next()
                    .is_some());

        let mut bmin = [f32::INFINITY; 3];
        let mut bmax = [f32::NEG_INFINITY; 3];
        for p in &gpu_bufs.positions {
            if p.iter().all(|v| v.is_finite()) {
                for axis in 0..3 {
                    bmin[axis] = bmin[axis].min(p[axis]);
                    bmax[axis] = bmax[axis].max(p[axis]);
                }
            }
        }
        if !bmin[0].is_finite() || !bmax[0].is_finite() {
            bmin = [-1.0, 0.0, -1.0];
            bmax = [1.0, 2.0, 1.0];
        }

        let is_location_stage =
            bundle_key.starts_with("assets/locations/") || bundle_key.starts_with("previs/");
        let sha256: [u8; 32] = Sha256::digest(&bytes).into();
        loaded_stages.push(LoadedStage10d {
            bundle_key,
            bytes,
            sha256,
            entity_id,
            bounds_min: bmin,
            bounds_max: bmax,
            is_location_stage,
            is_assembly,
        });
    }

    Ok(loaded_stages)
}
