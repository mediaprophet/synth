//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//! Read-only on-demand Procedural Material DAG / SVT tile cooker for `.hmc` Masters
//! (`H0`=`512^2` .. `H6`=`16384^2`/UDIM) with Master SHA-256 immutability guarantees.

use super::{digest, verify_hmc_bundle_integrity};
use asset_production_vibe::svt_dag_cook::{
    cook_dag_tile, cook_svt_ktx2_pyramid, CookedSvtTile, SvtPbrChannel, SvtTileRequest,
};
use asset_production_vibe::svt_dag_recipe::{HardwareDensityTier, MaterialDagRecipe};
use asset_production_vibe::svt_exr::encode_openexr2_rgba16f;
use qualia_core_db::bundle::BundleReader;
use serde_json::json;
use std::path::{Path, PathBuf};

#[path = "svt_cook_slim.rs"]
pub mod slim;
pub use slim::{
    cook_hmc_all_tiers_ktx2_pyramids, cook_hmc_all_tiers_ktx2_pyramids_for_channels,
    cook_slim_runtime_10d_from_hmc_or_path, cook_slim_runtime_10d_with_open_master,
    CookDagSlim10dReport, TierPyramidArtifact,
};

#[cfg(test)]
#[path = "svt_cook_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "svt_cook_sota12_tests.rs"]
mod cook_dag_sota12_tests;

/// Request to cook a bounded target-density SVT tile (and optional derived caches)
/// from an immutable Master `.hmc` bundle's `materials/dag/<sha256>.json`.
#[derive(Debug, Clone)]
pub struct HmcDagCookRequest {
    pub tier: HardwareDensityTier,
    pub dag_sha256: Option<String>,
    pub mip: u32,
    pub tile_x: u32,
    pub tile_y: u32,
    pub tile_size: u32,
    pub udim_u: u32,
    pub udim_v: u32,
    pub emit_ktx2_base_res: Option<u32>,
    pub emit_exr_16bit: bool,
    pub out_dir: Option<PathBuf>,
}

impl HmcDagCookRequest {
    pub fn for_tier(tier: HardwareDensityTier) -> Self {
        Self {
            tier,
            dag_sha256: None,
            mip: 0,
            tile_x: 0,
            tile_y: 0,
            tile_size: tier.default_tile_size(),
            udim_u: 0,
            udim_v: 0,
            emit_ktx2_base_res: None,
            emit_exr_16bit: false,
            out_dir: None,
        }
    }
}

/// Verified result of an on-demand read-only `.hmc` Master DAG cook.
#[derive(Debug, Clone)]
pub struct HmcDagCookOutcome {
    pub master_hmc_sha256_before: String,
    pub master_hmc_sha256_after: String,
    pub dag_sha256: String,
    pub tier: HardwareDensityTier,
    pub target_resolution: u32,
    pub tile: CookedSvtTile,
    pub albedo_gradient_rms: f64,
    pub high_freq_laplacian_energy: f64,
    pub written_cache_files: Vec<PathBuf>,
}

/// Measure spatial edge/micro-detail energy over a cooked tile (higher tiers with finer
/// Nyquist octaves exhibit stronger sub-region detail variance over the same physical UV patch).
pub fn measure_tile_spatial_detail(tile: &CookedSvtTile) -> (f64, f64) {
    let w = tile.width as usize;
    let h = tile.height as usize;
    if w < 3 || h < 3 {
        return (0.0, 0.0);
    }
    let luma = |x: usize, y: usize| -> f64 {
        let p = tile.albedo_rgba8[y * w + x];
        (0.2126 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.0722 * f64::from(p[2])) / 255.0
    };
    let mut grad_sq = 0.0f64;
    let mut lap_sq = 0.0f64;
    let mut cnt = 0usize;
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let c = luma(x, y);
            let gx = luma(x + 1, y) - luma(x - 1, y);
            let gy = luma(x, y + 1) - luma(x, y - 1);
            let lap = luma(x + 1, y) + luma(x - 1, y) + luma(x, y + 1) + luma(x, y - 1) - 4.0 * c;
            grad_sq += gx * gx + gy * gy;
            lap_sq += lap * lap;
            cnt += 1;
        }
    }
    let inv = 1.0 / cnt.max(1) as f64;
    ((grad_sq * inv).sqrt(), (lap_sq * inv).sqrt())
}

/// List all canonical `materials/dag/<sha256>.json` SHA-256 digests in a verified `.hmc` bundle.
pub fn list_hmc_dag_recipes(bundle: &BundleReader<'_>) -> Result<Vec<(String, MaterialDagRecipe)>, String> {
    verify_hmc_bundle_integrity(bundle)?;
    let mut out = Vec::new();
    for entry in bundle.entries() {
        let normalized = entry.key.strip_prefix("outputs/").unwrap_or(&entry.key);
        let Some(rest) = normalized.strip_prefix("materials/dag/") else {
            continue;
        };
        let Some(sha) = rest.strip_suffix(".json") else {
            continue;
        };
        let bytes = bundle
            .get(&entry.key)
            .ok_or_else(|| format!("Missing bytes for DAG entry '{}'", entry.key))?;
        let recipe = MaterialDagRecipe::from_canonical_json_bytes(bytes)?;
        out.push((sha.to_string(), recipe));
    }
    Ok(out)
}

/// Cook a target-density SVT tile from an in-memory Master `.hmc` bundle without mutating it.
pub fn cook_hmc_dag_from_bytes(
    hmc_bytes: &[u8],
    req: &HmcDagCookRequest,
) -> Result<HmcDagCookOutcome, String> {
    let sha_before = digest(hmc_bytes);
    let bundle = BundleReader::parse(hmc_bytes).map_err(|e| format!("HMC parse failed: {e}"))?;
    let recipes = list_hmc_dag_recipes(&bundle)?;
    if recipes.is_empty() {
        return Err("Master .hmc contains no canonical materials/dag/<sha256>.json recipes".into());
    }

    let (dag_sha, recipe) = if let Some(wanted) = &req.dag_sha256 {
        recipes
            .into_iter()
            .find(|(sha, _)| sha == wanted)
            .ok_or_else(|| format!("Master .hmc does not contain materials/dag/{wanted}.json"))?
    } else {
        recipes.into_iter().next().unwrap()
    };

    let target_res = req.tier.target_resolution();
    let tile_req = SvtTileRequest {
        virtual_width: target_res,
        virtual_height: target_res,
        mip: req.mip,
        tile_x: req.tile_x,
        tile_y: req.tile_y,
        tile_size: req.tile_size,
        udim_u: req.udim_u,
        udim_v: req.udim_v,
    };
    let tile = cook_dag_tile(&recipe, &tile_req)?;
    let (albedo_gradient_rms, high_freq_laplacian_energy) = measure_tile_spatial_detail(&tile);

    let mut written_cache_files = Vec::new();
    if let Some(out_dir) = &req.out_dir {
        std::fs::create_dir_all(out_dir)
            .map_err(|e| format!("Failed to create cook cache dir '{}': {e}", out_dir.display()))?;
        if let Some(base_res) = req.emit_ktx2_base_res {
            for ch in [
                SvtPbrChannel::Albedo,
                SvtPbrChannel::NormalHeight,
                SvtPbrChannel::Orm,
            ] {
                let ktx = cook_svt_ktx2_pyramid(
                    &recipe,
                    base_res,
                    target_res,
                    target_res,
                    req.tile_size,
                    req.tier.tier_profile(),
                    ch,
                )?;
                let ktx_sha = digest(&ktx);
                let path = out_dir.join(format!(
                    "{}_{}_{}.ktx2",
                    req.tier.as_str().to_ascii_lowercase(),
                    ch.as_str(),
                    &ktx_sha[..16]
                ));
                std::fs::write(&path, &ktx)
                    .map_err(|e| format!("Failed to write '{}': {e}", path.display()))?;
                written_cache_files.push(path);
            }
        }
        if req.emit_exr_16bit {
            let exr = encode_openexr2_rgba16f(tile.width, tile.height, &tile.linear_hdr_rgba)?;
            let exr_sha = digest(&exr);
            let path = out_dir.join(format!(
                "{}_tile_{}_{}_m{}_{}.exr",
                req.tier.as_str().to_ascii_lowercase(),
                req.tile_x,
                req.tile_y,
                req.mip,
                &exr_sha[..16]
            ));
            std::fs::write(&path, &exr)
                .map_err(|e| format!("Failed to write '{}': {e}", path.display()))?;
            written_cache_files.push(path);
        }
    }

    let sha_after = digest(hmc_bytes);
    Ok(HmcDagCookOutcome {
        master_hmc_sha256_before: sha_before,
        master_hmc_sha256_after: sha_after,
        dag_sha256: dag_sha,
        tier: req.tier,
        target_resolution: target_res,
        tile,
        albedo_gradient_rms,
        high_freq_laplacian_energy,
        written_cache_files,
    })
}

/// Read-only cook from a Master `.hmc` file on disk, asserting the file SHA-256 is unchanged.
pub fn cook_hmc_dag_from_path(
    hmc_path: &Path,
    req: &HmcDagCookRequest,
) -> Result<HmcDagCookOutcome, String> {
    let bytes_before = std::fs::read(hmc_path)
        .map_err(|e| format!("Failed to read Master .hmc '{}': {e}", hmc_path.display()))?;
    let mut outcome = cook_hmc_dag_from_bytes(&bytes_before, req)?;
    let bytes_after = std::fs::read(hmc_path)
        .map_err(|e| format!("Failed to re-verify Master .hmc '{}': {e}", hmc_path.display()))?;
    outcome.master_hmc_sha256_after = digest(&bytes_after);
    if outcome.master_hmc_sha256_before != outcome.master_hmc_sha256_after {
        return Err("Master .hmc mutated unexpectedly during read-only DAG cook".into());
    }
    Ok(outcome)
}

/// Shared helper wired by both `synth cook-dag --slim-runtime` CLI and `synth_cook_dag` MCP.
pub fn run_cook_dag_slim_for_mcp(
    hmc_path: &Path,
    master_10d_path: Option<&Path>,
    out_dir: &Path,
    asset_uri: &str,
    emit_open_master: bool,
) -> Result<Vec<CookDagSlim10dReport>, String> {
    if let Some(m10d) = master_10d_path {
        Ok(vec![cook_slim_runtime_10d_with_open_master(
            m10d,
            out_dir,
            asset_uri,
            emit_open_master,
        )?])
    } else {
        cook_slim_runtime_10d_from_hmc_or_path(hmc_path, out_dir, asset_uri, emit_open_master)
    }
}

/// CLI handler for `synth cook-dag`.
pub fn run_cook_dag_cli(args: &[String]) -> Result<(), String> {
    let mut hmc_path: Option<PathBuf> = None;
    let mut master_10d_path: Option<PathBuf> = None;
    let mut tier = HardwareDensityTier::H3;
    let mut dag_sha256 = None;
    let mut mip = 0u32;
    let mut tile_x = 0u32;
    let mut tile_y = 0u32;
    let mut tile_size = 128u32;
    let mut udim_u = 0u32;
    let mut udim_v = 0u32;
    let mut emit_ktx2_base_res = None;
    let mut emit_all_tiers_ktx2_base_res = None;
    let mut emit_exr_16bit = false;
    let mut slim_runtime = false;
    let mut emit_open_master = true;
    let mut asset_uri = "https://ns.civics.au/qualiadb/assets/cook-dag".to_string();
    let mut out_dir = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--hmc" if i + 1 < args.len() => { hmc_path = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--master-10d" if i + 1 < args.len() => { master_10d_path = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--tier" if i + 1 < args.len() => { tier = HardwareDensityTier::parse(&args[i + 1])?; i += 2; }
            "--dag" if i + 1 < args.len() => { dag_sha256 = Some(args[i + 1].clone()); i += 2; }
            "--mip" if i + 1 < args.len() => { mip = args[i + 1].parse().map_err(|_| "Invalid --mip")?; i += 2; }
            "--tile-x" if i + 1 < args.len() => { tile_x = args[i + 1].parse().map_err(|_| "Invalid --tile-x")?; i += 2; }
            "--tile-y" if i + 1 < args.len() => { tile_y = args[i + 1].parse().map_err(|_| "Invalid --tile-y")?; i += 2; }
            "--tile-size" if i + 1 < args.len() => { tile_size = args[i + 1].parse().map_err(|_| "Invalid --tile-size")?; i += 2; }
            "--udim-u" if i + 1 < args.len() => { udim_u = args[i + 1].parse().map_err(|_| "Invalid --udim-u")?; i += 2; }
            "--udim-v" if i + 1 < args.len() => { udim_v = args[i + 1].parse().map_err(|_| "Invalid --udim-v")?; i += 2; }
            "--emit-ktx2" if i + 1 < args.len() => {
                emit_ktx2_base_res = Some(args[i + 1].parse().map_err(|_| "Invalid --emit-ktx2")?);
                i += 2;
            }
            "--emit-all-tiers-ktx2" if i + 1 < args.len() => {
                emit_all_tiers_ktx2_base_res = Some(
                    args[i + 1].parse().map_err(|_| "Invalid --emit-all-tiers-ktx2")?,
                );
                i += 2;
            }
            "--emit-exr" => { emit_exr_16bit = true; i += 1; }
            "--slim-runtime" => { slim_runtime = true; i += 1; }
            "--emit-open-master" => { emit_open_master = true; i += 1; }
            "--no-open-master" => { emit_open_master = false; i += 1; }
            "--asset-uri" if i + 1 < args.len() => { asset_uri = args[i + 1].clone(); i += 2; }
            "--out" if i + 1 < args.len() => { out_dir = Some(PathBuf::from(&args[i + 1])); i += 2; }
            other => {
                return Err(format!(
                    "Unknown `synth cook-dag` argument '{other}' (Usage: synth cook-dag [--hmc <path>] [--master-10d <path>] --tier <H0..H6> [--dag <sha256>] [--mip <n>] [--tile-x <n>] [--tile-y <n>] [--tile-size <n>] [--udim-u <n>] [--udim-v <n>] [--emit-ktx2 <base_res>] [--emit-all-tiers-ktx2 <base_res>] [--emit-exr] [--slim-runtime] [--asset-uri <uri>] [--out <dir>])"
                ));
            }
        }
    }

    if (emit_ktx2_base_res.is_some()
        || emit_all_tiers_ktx2_base_res.is_some()
        || emit_exr_16bit
        || slim_runtime)
        && out_dir.is_none()
    {
        return Err(
            "--emit-ktx2, --emit-all-tiers-ktx2, --emit-exr, and --slim-runtime require --out <dir>"
                .into(),
        );
    }

    // Standalone slim-runtime .10d packaging when --master-10d is passed without --hmc.
    if slim_runtime && hmc_path.is_none() {
        let m10d = master_10d_path
            .as_deref()
            .ok_or("Missing required --hmc <path> or --master-10d <path>")?;
        let out = out_dir.as_deref().ok_or("--slim-runtime requires --out <dir>")?;
        let report = cook_slim_runtime_10d_with_open_master(m10d, out, &asset_uri, emit_open_master)?;
        println!("{}", serde_json::to_string_pretty(&report).unwrap());
        return Ok(());
    }

    let path = hmc_path.ok_or("Missing required --hmc <path>")?;
    let slim_reports = if slim_runtime {
        let out = out_dir.as_deref().ok_or("--slim-runtime requires --out <dir>")?;
        run_cook_dag_slim_for_mcp(&path, master_10d_path.as_deref(), out, &asset_uri, emit_open_master)?
    } else {
        Vec::new()
    };
    let all_tier_files = if let Some(all_base) = emit_all_tiers_ktx2_base_res {
        let hmc_bytes = std::fs::read(&path)
            .map_err(|e| format!("Failed to read Master .hmc '{}': {e}", path.display()))?;
        let (_, cooked) = cook_hmc_all_tiers_ktx2_pyramids(&hmc_bytes, all_base, tile_size, out_dir.as_deref())?;
        cooked.into_iter().filter_map(|c| c.written_path).collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let mut outcome = cook_hmc_dag_from_path(
        &path,
        &HmcDagCookRequest {
            tier, dag_sha256, mip, tile_x, tile_y, tile_size, udim_u, udim_v,
            emit_ktx2_base_res, emit_exr_16bit, out_dir,
        },
    )?;
    outcome.written_cache_files.extend(all_tier_files);
    for sr in &slim_reports {
        outcome.written_cache_files.push(sr.runtime_10d_path.clone());
        outcome.written_cache_files.push(sr.offline_master_path.clone());
        if let Some(mp) = &sr.open_master_manifest_path {
            outcome.written_cache_files.push(mp.clone());
        }
    }

    let report = json!({
        "master_hmc_sha256_before": outcome.master_hmc_sha256_before,
        "master_hmc_sha256_after": outcome.master_hmc_sha256_after,
        "master_unchanged": outcome.master_hmc_sha256_before == outcome.master_hmc_sha256_after,
        "dag_sha256": outcome.dag_sha256,
        "tier": outcome.tier.as_str(),
        "tier_profile": outcome.tier.tier_profile(),
        "target_resolution": outcome.target_resolution,
        "tile_width": outcome.tile.width,
        "tile_height": outcome.tile.height,
        "mip": outcome.tile.mip,
        "albedo_gradient_rms": outcome.albedo_gradient_rms,
        "high_freq_laplacian_energy": outcome.high_freq_laplacian_energy,
        "slim_runtime_reports": slim_reports,
        "written_cache_files": outcome.written_cache_files.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
    });
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    Ok(())
}
