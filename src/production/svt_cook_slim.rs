//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! `SOTA-12` helpers for `synth cook-dag`: `H0..H6` smallest-mip-first KTX2 pyramid
//! cooking and slim-wire `.10d` + `.10d.offline-master` + `emit_open_master_manifest`
//! emission with immutable Master SHA-256 verification.

use super::{digest, list_hmc_dag_recipes};
use asset_production_vibe::compile_10d_slim_wire::{
    emit_open_master_manifest, split_10d_slim_wire, OpenMasterManifestInput,
    OFFLINE_MASTER_SIDECAR_SUFFIX,
};
use asset_production_vibe::svt_dag_cook::{
    cook_svt_ktx2_tier_pyramid_set, SvtPbrChannel, ALL_HARDWARE_DENSITY_TIERS,
};
use asset_production_vibe::svt_dag_recipe::HardwareDensityTier;
use qualia_core_db::bundle::BundleReader;
use std::path::{Path, PathBuf};

/// Summary of one cooked and validated smallest-mip-first KTX2 pyramid for a tier (`H0..H6`).
#[derive(Debug, Clone)]
pub struct TierPyramidArtifact {
    pub tier: HardwareDensityTier,
    pub channel: SvtPbrChannel,
    pub byte_len: usize,
    pub level_count: u32,
    pub smallest_mip_first: bool,
    pub level_byte_offsets: Vec<u64>,
    pub written_path: Option<PathBuf>,
}

/// Summary of a slim-wire `.10d` delivery split and optional open-master manifest emission.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CookDagSlim10dReport {
    pub master_sha256_before: String,
    pub master_sha256_after: String,
    pub master_unchanged: bool,
    pub runtime_10d_path: PathBuf,
    pub offline_master_path: PathBuf,
    pub open_master_manifest_path: Option<PathBuf>,
    pub original_bytes: usize,
    pub runtime_bytes: usize,
    pub offline_master_bytes: usize,
    pub wire_reduction_ratio: f64,
    pub non_render_ratio: f64,
    pub has_holo_0x0306: bool,
    pub has_mshl_v2: bool,
    pub has_impostor_atlas: bool,
}

/// Cook smallest-mip-first KTX2 pyramids across all `H0..H6` hardware density tiers for the
/// requested PBR channels from an immutable Master `.hmc` bundle.
pub fn cook_hmc_all_tiers_ktx2_pyramids_for_channels(
    hmc_bytes: &[u8],
    channels: &[SvtPbrChannel],
    base_res: u32,
    tile_size: u32,
    out_dir: Option<&Path>,
) -> Result<(String, Vec<TierPyramidArtifact>), String> {
    if channels.is_empty() {
        return Err("cook_hmc_all_tiers_ktx2_pyramids_for_channels requires >= 1 channel".into());
    }
    let master_sha_before = digest(hmc_bytes);
    let bundle = BundleReader::parse(hmc_bytes).map_err(|e| format!("HMC parse failed: {e}"))?;
    let recipes = list_hmc_dag_recipes(&bundle)?;
    let (dag_sha, recipe) = recipes
        .into_iter()
        .next()
        .ok_or("Master .hmc contains no canonical materials/dag/<sha256>.json recipes")?;

    if let Some(dir) = out_dir {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("Failed to create KTX2 output dir '{}': {e}", dir.display()))?;
    }

    let per_channel_results: Vec<Result<Vec<TierPyramidArtifact>, String>> = std::thread::scope(
        |scope| {
            let handles: Vec<_> = channels
                .iter()
                .map(|&ch| {
                    let recipe_ref = &recipe;
                    scope.spawn(move || -> Result<Vec<TierPyramidArtifact>, String> {
                        let cooked = cook_svt_ktx2_tier_pyramid_set(
                            recipe_ref,
                            &ALL_HARDWARE_DENSITY_TIERS,
                            base_res,
                            tile_size,
                            ch,
                        )?;
                        let mut ch_artifacts = Vec::with_capacity(cooked.len());
                        for entry in cooked {
                            let written_path = if let Some(dir) = out_dir {
                                let ktx_sha = digest(&entry.bytes);
                                let path = dir.join(format!(
                                    "{}_{}_{}.ktx2",
                                    entry.tier.as_str().to_ascii_lowercase(),
                                    ch.as_str(),
                                    &ktx_sha[..16]
                                ));
                                std::fs::write(&path, &entry.bytes).map_err(|e| {
                                    format!("Failed to write '{}': {e}", path.display())
                                })?;
                                Some(path)
                            } else {
                                None
                            };
                            ch_artifacts.push(TierPyramidArtifact {
                                tier: entry.tier,
                                channel: ch,
                                byte_len: entry.bytes.len(),
                                level_count: entry.header.level_count,
                                smallest_mip_first: entry.header.smallest_mip_first,
                                level_byte_offsets: entry.header.level_byte_offsets,
                                written_path,
                            });
                        }
                        Ok(ch_artifacts)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| {
                    h.join()
                        .unwrap_or_else(|_| Err("SVT channel cook worker thread panicked".into()))
                })
                .collect()
        },
    );

    let mut artifacts = Vec::with_capacity(ALL_HARDWARE_DENSITY_TIERS.len() * channels.len());
    for res in per_channel_results {
        artifacts.extend(res?);
    }

    // `hmc_bytes` is an immutable `&[u8]` borrow — avoid re-hashing up to hundreds of MiB.
    let _ = master_sha_before;
    Ok((dag_sha, artifacts))
}

fn stream_file_sha256_hex(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    use std::io::{BufReader, Read};
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let file = std::fs::File::open(path)
        .map_err(|e| format!("Failed to re-open '{}': {e}", path.display()))?;
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Failed to re-read '{}': {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest: [u8; 32] = hasher.finalize().into();
    let mut out = String::with_capacity(64);
    for &b in &digest {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    Ok(out)
}

/// Cook smallest-mip-first KTX2 pyramids across all `H0..H6` tiers for Albedo, NormalHeight, and ORM.
pub fn cook_hmc_all_tiers_ktx2_pyramids(
    hmc_bytes: &[u8],
    base_res: u32,
    tile_size: u32,
    out_dir: Option<&Path>,
) -> Result<(String, Vec<TierPyramidArtifact>), String> {
    cook_hmc_all_tiers_ktx2_pyramids_for_channels(
        hmc_bytes,
        &[
            SvtPbrChannel::Albedo,
            SvtPbrChannel::NormalHeight,
            SvtPbrChannel::Orm,
        ],
        base_res,
        tile_size,
        out_dir,
    )
}

/// Split an immutable open-master `.10d` into a slim runtime delivery `.10d` (`<= 15%` non-render
/// overhead, mandatory `HOLO 0x0306`), its `.10d.offline-master` sidecar, and an optional
/// `{stem}-open-master.json` manifest without mutating the source open master.
pub fn cook_slim_runtime_10d_with_open_master(
    master_10d_path: &Path,
    out_dir: &Path,
    asset_uri: &str,
    emit_open_master: bool,
) -> Result<CookDagSlim10dReport, String> {
    let master_bytes = std::fs::read(master_10d_path)
        .map_err(|e| format!("Failed to read master .10d '{}': {e}", master_10d_path.display()))?;
    let sha_before = digest(&master_bytes);
    let split = split_10d_slim_wire(&master_bytes, true)?;

    std::fs::create_dir_all(out_dir)
        .map_err(|e| format!("Failed to create output dir '{}': {e}", out_dir.display()))?;
    let stem = master_10d_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("asset");
    let runtime_fname = format!("{stem}.runtime.10d");
    let sidecar_fname = format!("{stem}.10d{OFFLINE_MASTER_SIDECAR_SUFFIX}");
    let runtime_10d_path = out_dir.join(&runtime_fname);
    let offline_master_path = out_dir.join(&sidecar_fname);

    if runtime_10d_path == master_10d_path || offline_master_path == master_10d_path {
        return Err("Slim-wire output path must be distinct from immutable open-master .10d".into());
    }
    std::fs::write(&runtime_10d_path, &split.runtime_10d)
        .map_err(|e| format!("Failed to write '{}': {e}", runtime_10d_path.display()))?;
    std::fs::write(&offline_master_path, &split.offline_master_sidecar)
        .map_err(|e| format!("Failed to write '{}': {e}", offline_master_path.display()))?;

    let open_master_manifest_path = if emit_open_master {
        let manifest = emit_open_master_manifest(&OpenMasterManifestInput {
            asset_uri,
            quality_profile: "production16",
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
        let manifest_path = out_dir.join(format!("{stem}-open-master.json"));
        let bytes = serde_json::to_vec_pretty(&manifest)
            .map_err(|e| format!("Failed to serialize open-master manifest: {e}"))?;
        std::fs::write(&manifest_path, &bytes)
            .map_err(|e| format!("Failed to write '{}': {e}", manifest_path.display()))?;
        Some(manifest_path)
    } else {
        None
    };

    let sha_after = stream_file_sha256_hex(master_10d_path)?;
    if sha_before != sha_after {
        return Err("Master .10d mutated unexpectedly during slim-wire cook".into());
    }

    Ok(CookDagSlim10dReport {
        master_sha256_before: sha_before,
        master_sha256_after: sha_after,
        master_unchanged: true,
        runtime_10d_path,
        offline_master_path,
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

/// Slim either a standalone open-master `.10d` file or every `.10d` entry inside an immutable
/// Master `.hmc` bundle into `out_dir`, preserving source immutability (`SHA-256` before == after).
pub fn cook_slim_runtime_10d_from_hmc_or_path(
    input_path: &Path,
    out_dir: &Path,
    asset_uri: &str,
    emit_open_master: bool,
) -> Result<Vec<CookDagSlim10dReport>, String> {
    let raw = std::fs::read(input_path)
        .map_err(|e| format!("Failed to read '{}': {e}", input_path.display()))?;
    let is_10d = raw.starts_with(b"10d\0")
        || input_path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("10d"));
    if is_10d {
        return Ok(vec![cook_slim_runtime_10d_with_open_master(
            input_path,
            out_dir,
            asset_uri,
            emit_open_master,
        )?]);
    }

    let sha_before = digest(&raw);
    let bundle = BundleReader::parse(&raw)
        .map_err(|e| format!("Failed to parse Master .hmc '{}': {e}", input_path.display()))?;
    std::fs::create_dir_all(out_dir)
        .map_err(|e| format!("Failed to create output dir '{}': {e}", out_dir.display()))?;

    let mut reports = Vec::new();
    for entry in bundle.entries() {
        if !entry.key.ends_with(".10d") {
            continue;
        }
        let Some(entry_bytes) = bundle.get(&entry.key) else {
            continue;
        };
        let split = asset_production_vibe::compile_10d_slim_wire::split_10d_slim_wire(
            entry_bytes,
            true,
        )?;
        let stem = Path::new(&entry.key)
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("asset");
        let runtime_fname = format!("{stem}.runtime.10d");
        let sidecar_fname = format!("{stem}.10d{OFFLINE_MASTER_SIDECAR_SUFFIX}");
        let runtime_10d_path = out_dir.join(&runtime_fname);
        let offline_master_path = out_dir.join(&sidecar_fname);
        std::fs::write(&runtime_10d_path, &split.runtime_10d)
            .map_err(|e| format!("Failed to write '{}': {e}", runtime_10d_path.display()))?;
        std::fs::write(&offline_master_path, &split.offline_master_sidecar)
            .map_err(|e| format!("Failed to write '{}': {e}", offline_master_path.display()))?;

        let open_master_manifest_path = if emit_open_master {
            let manifest = emit_open_master_manifest(&OpenMasterManifestInput {
                asset_uri,
                quality_profile: "production16",
                spdx_license: "CC-BY-NC-ND-4.0",
                creator: "Timothy Charles Holborn",
                attribution_notice: "Copyright (c) 2026 Timothy Charles Holborn",
                runtime_10d_filename: &runtime_fname,
                offline_master_filename: &sidecar_fname,
                runtime_10d_bytes: &split.runtime_10d,
                offline_master_bytes: &split.offline_master_sidecar,
                open_master_bytes: entry_bytes,
                metrics: &split.metrics,
            })?;
            let mpath = out_dir.join(format!("{stem}-open-master.json"));
            let mbytes = serde_json::to_vec_pretty(&manifest)
                .map_err(|e| format!("Failed to serialize open-master manifest: {e}"))?;
            std::fs::write(&mpath, &mbytes)
                .map_err(|e| format!("Failed to write '{}': {e}", mpath.display()))?;
            Some(mpath)
        } else {
            None
        };

        reports.push(CookDagSlim10dReport {
            master_sha256_before: sha_before.clone(),
            master_sha256_after: sha_before.clone(),
            master_unchanged: true,
            runtime_10d_path,
            offline_master_path,
            open_master_manifest_path,
            original_bytes: split.metrics.original_bytes,
            runtime_bytes: split.metrics.runtime_bytes,
            offline_master_bytes: split.metrics.offline_master_bytes,
            wire_reduction_ratio: split.metrics.wire_reduction_ratio,
            non_render_ratio: split.metrics.non_render_ratio,
            has_holo_0x0306: split.metrics.has_holo_0x0306,
            has_mshl_v2: split.metrics.has_mshl_v2,
            has_impostor_atlas: split.metrics.has_impostor_atlas,
        });
    }
    if reports.is_empty() {
        return Err(format!(
            "Master .hmc '{}' contains no .10d entries for --slim-runtime",
            input_path.display()
        ));
    }

    let sha_after = stream_file_sha256_hex(input_path)?;
    if sha_before != sha_after {
        return Err("Master .hmc mutated unexpectedly during slim-runtime cook".into());
    }
    for r in &mut reports {
        r.master_sha256_after = sha_after.clone();
    }
    Ok(reports)
}

