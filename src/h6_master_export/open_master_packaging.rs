//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! `SOTA-12` `H6-Master` Open-Master Archive & Slim Runtime `.10d` Derivative Packager.
//! Keeps full editable open masters 100% immutable on disk while atomically emitting
//! slim runtime `.10d` delivery payloads (`<= 15%` non-render overhead, `HOLO 0x0306`),
//! companion `.10d.offline-master` sidecars, and `{stem}-open-master.json` manifests.

use super::tile_plan::{
    atomic_write_bytes, sha256_hex, validate_single_filename, verify_master_immutability,
    verify_output_distinct_from_master,
};
use asset_production_vibe::compile_10d_slim_wire::{
    emit_open_master_manifest, split_10d_slim_wire, OpenMasterManifestInput,
    OFFLINE_MASTER_SIDECAR_SUFFIX,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Report emitted by [`export_h6_open_master_and_slim_runtime`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct H6OpenMasterRuntimeReport {
    pub verified_open_master_sha256_hex: String,
    pub runtime_10d_path: PathBuf,
    pub runtime_10d_sha256_hex: String,
    pub offline_master_sidecar_path: PathBuf,
    pub offline_master_sidecar_sha256_hex: String,
    pub open_master_manifest_path: PathBuf,
    pub original_bytes: usize,
    pub runtime_bytes: usize,
    pub offline_master_bytes: usize,
    pub wire_reduction_ratio: f64,
    pub non_render_ratio: f64,
    pub has_holo_0x0306: bool,
    pub has_mshl_v2: bool,
    pub has_impostor_atlas: bool,
}

/// Export a slim runtime delivery `.10d` (`<= 15%` non-render overhead, mandatory `HOLO 0x0306`),
/// companion `.10d.offline-master` sidecar, and `{stem}-open-master.json` manifest from an
/// immutable `H6` open-master `.10d`, verifying SHA-256 immutability before and after writes.
pub fn export_h6_open_master_and_slim_runtime(
    open_master_10d_path: &Path,
    expected_master_sha256_hex: &str,
    asset_uri: &str,
    out_dir: &Path,
) -> Result<H6OpenMasterRuntimeReport, String> {
    let pre_sha = verify_master_immutability(open_master_10d_path, expected_master_sha256_hex)?;
    let master_bytes = std::fs::read(open_master_10d_path).map_err(|e| {
        format!(
            "Failed to read open master '{}': {e}",
            open_master_10d_path.display()
        )
    })?;
    let stem = open_master_10d_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("h6_asset");
    let runtime_raw = format!("{stem}.runtime.10d");
    let sidecar_raw = format!("{stem}.10d{OFFLINE_MASTER_SIDECAR_SUFFIX}");
    let manifest_raw = format!("{stem}-open-master.json");
    let runtime_fname = validate_single_filename(&runtime_raw)?;
    let sidecar_fname = validate_single_filename(&sidecar_raw)?;
    let manifest_fname = validate_single_filename(&manifest_raw)?;

    let runtime_10d_path = out_dir.join(runtime_fname);
    let offline_master_sidecar_path = out_dir.join(sidecar_fname);
    let open_master_manifest_path = out_dir.join(manifest_fname);

    verify_output_distinct_from_master(&runtime_10d_path, open_master_10d_path)?;
    verify_output_distinct_from_master(&offline_master_sidecar_path, open_master_10d_path)?;
    verify_output_distinct_from_master(&open_master_manifest_path, open_master_10d_path)?;

    let split = split_10d_slim_wire(&master_bytes, true)?;
    let manifest = emit_open_master_manifest(&OpenMasterManifestInput {
        asset_uri,
        quality_profile: "h6_exhibit_open_master",
        spdx_license: "CC-BY-NC-ND-4.0",
        creator: "Timothy Charles Holborn",
        attribution_notice: "Copyright (c) 2026 Timothy Charles Holborn",
        runtime_10d_filename: &runtime_fname,
        offline_master_filename: &sidecar_fname,
        runtime_10d_bytes: &split.runtime_10d,
        offline_master_bytes: &split.offline_master_sidecar,
        open_master_bytes: &master_bytes,
        metrics: &split.metrics,
    })?;
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|e| format!("Failed to encode H6 open-master manifest JSON: {e}"))?;

    atomic_write_bytes(&runtime_10d_path, &split.runtime_10d)?;
    atomic_write_bytes(&offline_master_sidecar_path, &split.offline_master_sidecar)?;
    atomic_write_bytes(&open_master_manifest_path, &manifest_bytes)?;

    let post_sha = verify_master_immutability(open_master_10d_path, &pre_sha)?;
    Ok(H6OpenMasterRuntimeReport {
        verified_open_master_sha256_hex: post_sha,
        runtime_10d_sha256_hex: sha256_hex(&split.runtime_10d),
        offline_master_sidecar_sha256_hex: sha256_hex(&split.offline_master_sidecar),
        runtime_10d_path,
        offline_master_sidecar_path,
        open_master_manifest_path,
        original_bytes: split.metrics.original_bytes,
        runtime_bytes: split.metrics.runtime_bytes,
        offline_master_bytes: split.metrics.offline_master_bytes,
        wire_reduction_ratio: split.metrics.wire_reduction_ratio,
        non_render_ratio: split.metrics.non_render_ratio,
        has_holo_0x0306: split.metrics.has_holo_0x0306,
        has_mshl_v2: split.metrics.has_mshl_v2,
        has_impostor_atlas: split.metrics.has_impostor_atlas,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use asset_production_vibe::compile_10d_slim_wire::{
        has_verified_holo_0x0306, rehydrate_master_10d_from_slim_and_sidecar,
        MAX_RUNTIME_NON_RENDER_RATIO, OPEN_MASTER_MANIFEST_SCHEMA,
    };
    use qualia_core_db::render::assets::Mesh;
    use qualia_core_db::render::compile_10d::{
        compile_mesh_to_10d_with_extras_and_frames, upgrade_legacy_10d_to_holographic_v2,
        Compile10dExtras,
    };

    fn test_mesh(nx: usize, nz: usize) -> Mesh {
        let mut positions = Vec::with_capacity((nx + 1) * (nz + 1));
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for iz in 0..=nz {
            for ix in 0..=nx {
                let p = [ix as f32 * 0.25, 0.2 * (ix as f32 * 0.5).sin(), iz as f32 * 0.25];
                for k in 0..3 {
                    min[k] = min[k].min(p[k]);
                    max[k] = max[k].max(p[k]);
                }
                positions.push(p);
            }
        }
        let mut triangles = Vec::with_capacity(nx * nz * 2);
        let stride = (nx + 1) as u32;
        for iz in 0..nz as u32 {
            for ix in 0..nx as u32 {
                let a = iz * stride + ix;
                let b = a + 1;
                let c = (iz + 1) * stride + ix;
                let d = c + 1;
                triangles.push([a, b, c]);
                triangles.push([b, d, c]);
            }
        }
        Mesh { positions, triangles, min, max }
    }

    #[test]
    fn h6_master_export_preserves_open_master_and_emits_slim_runtime_derivative() {
        let mesh = test_mesh(24, 24);
        let raw = compile_mesh_to_10d_with_extras_and_frames(
            &mesh,
            &[],
            None,
            Compile10dExtras { topology: true, spatial_index: true },
            None,
            None,
            None,
        )
        .unwrap();
        let master = upgrade_legacy_10d_to_holographic_v2(
            &raw,
            "https://ns.civics.au/taxa/macropus-giganteus",
            1,
            [0.0, 2.0, 3.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.5],
        )
        .unwrap();
        let master_sha = sha256_hex(&master);

        let dir = std::env::temp_dir().join(format!(
            "synth_h6_open_master_sota12_{}_{}",
            std::process::id(),
            &master_sha[..12]
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let master_path = dir.join("macropus-giganteus.10d");
        let out_dir = dir.join("delivery");
        std::fs::write(&master_path, &master).unwrap();

        let report = export_h6_open_master_and_slim_runtime(
            &master_path,
            &master_sha,
            "https://ns.civics.au/taxa/macropus-giganteus",
            &out_dir,
        )
        .expect("export H6 open master + slim runtime");

        assert_eq!(report.verified_open_master_sha256_hex, master_sha);
        assert!(report.has_holo_0x0306);
        assert!(report.wire_reduction_ratio >= 0.70);
        assert!(report.non_render_ratio <= MAX_RUNTIME_NON_RENDER_RATIO);

        let manifest: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&report.open_master_manifest_path).unwrap())
                .unwrap();
        assert_eq!(manifest["schema"], OPEN_MASTER_MANIFEST_SCHEMA);

        let rt = std::fs::read(&report.runtime_10d_path).unwrap();
        let sc = std::fs::read(&report.offline_master_sidecar_path).unwrap();
        let rehydrated = rehydrate_master_10d_from_slim_and_sidecar(&rt, &sc).unwrap();
        assert!(has_verified_holo_0x0306(&rehydrated).unwrap());
        assert_eq!(rehydrated.len(), master.len());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
