// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::path::PathBuf;
use super::{read, write_atomic_output_file};

pub const BUILD_COTTER_WATERCOURSE_USAGE: &str =
    "Usage: synth build-cotter-watercourse --out-hmc <PATH> [--out-catchment-m64 <PATH>] [--hydrology-q42 <PATH>] [--water-optics-emf <PATH>] [--chunks-per-axis <1..16>]";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildCotterWatercourseArgs {
    pub out_hmc: PathBuf,
    pub out_catchment_m64: Option<PathBuf>,
    pub hydrology_q42: Option<PathBuf>,
    pub water_optics_emf: Option<PathBuf>,
    pub chunks_per_axis: usize,
}

pub fn parse_build_cotter_watercourse_args(
    args: &[String],
) -> Result<BuildCotterWatercourseArgs, String> {
    let mut out_hmc: Option<PathBuf> = None;
    let mut out_catchment_m64: Option<PathBuf> = None;
    let mut hydrology_q42: Option<PathBuf> = None;
    let mut water_optics_emf: Option<PathBuf> = None;
    let mut chunks_per_axis: usize = 1;

    let mut i = 0usize;
    while i < args.len() {
        let next_val = |idx: usize, flag: &str| -> Result<&String, String> {
            let v = args
                .get(idx + 1)
                .ok_or_else(|| format!("{flag} requires a value. {BUILD_COTTER_WATERCOURSE_USAGE}"))?;
            if v.trim().is_empty() || v.starts_with("--") {
                return Err(format!("{flag} requires a non-empty path/value. {BUILD_COTTER_WATERCOURSE_USAGE}"));
            }
            Ok(v)
        };
        match args[i].as_str() {
            "--out-hmc" if out_hmc.is_none() => {
                out_hmc = Some(PathBuf::from(next_val(i, "--out-hmc")?));
                i += 2;
            }
            "--out-catchment-m64" if out_catchment_m64.is_none() => {
                out_catchment_m64 = Some(PathBuf::from(next_val(i, "--out-catchment-m64")?));
                i += 2;
            }
            "--hydrology-q42" if hydrology_q42.is_none() => {
                hydrology_q42 = Some(PathBuf::from(next_val(i, "--hydrology-q42")?));
                i += 2;
            }
            "--water-optics-emf" if water_optics_emf.is_none() => {
                water_optics_emf = Some(PathBuf::from(next_val(i, "--water-optics-emf")?));
                i += 2;
            }
            "--chunks-per-axis" => {
                let raw = next_val(i, "--chunks-per-axis")?;
                let parsed = raw
                    .parse::<usize>()
                    .map_err(|_| format!("Invalid --chunks-per-axis '{raw}' (expected 1..=16)"))?;
                if !(1..=16).contains(&parsed) {
                    return Err(format!("--chunks-per-axis {parsed} out of 1..=16 range"));
                }
                chunks_per_axis = parsed;
                i += 2;
            }
            other => {
                return Err(format!(
                    "Unknown build-cotter-watercourse flag '{other}'. {BUILD_COTTER_WATERCOURSE_USAGE}"
                ));
            }
        }
    }

    let out_hmc = out_hmc.ok_or_else(|| {
        format!("Missing required --out-hmc <PATH>. {BUILD_COTTER_WATERCOURSE_USAGE}")
    })?;
    if let Some(ref m64_p) = out_catchment_m64 {
        if m64_p == &out_hmc {
            return Err("--out-hmc and --out-catchment-m64 must point to distinct files".into());
        }
    }
    Ok(BuildCotterWatercourseArgs {
        out_hmc,
        out_catchment_m64,
        hydrology_q42,
        water_optics_emf,
        chunks_per_axis,
    })
}

/// Deterministic CLI subcommand `synth build-cotter-watercourse` (`WP-12`, `WP-13`, `WP-49`).
pub fn run_build_cotter_watercourse_cli(args: &[String]) -> Result<(), String> {
    use asset_production_vibe::cotter_watercourse::build_cotter_river_water_hmc;
    use asset_production_vibe::hmc_toc_metadata::decode_hmc_entry_meta;
    use asset_production_vibe::m64_domain_emitters::{
        catchment_strata::{build_cotter_bend_catchment_m64, CotterCatchmentM64Config},
        validate_domain_m64_bytes, M64EntityDomain,
    };

    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{BUILD_COTTER_WATERCOURSE_USAGE}");
        return Ok(());
    }
    let parsed = parse_build_cotter_watercourse_args(args)?;
    let max_opt_bytes = 64 * 1024 * 1024;
    let q42_bytes = match &parsed.hydrology_q42 {
        Some(p) => Some(read(p, max_opt_bytes)?),
        None => None,
    };
    let emf_bytes = match &parsed.water_optics_emf {
        Some(p) => Some(read(p, max_opt_bytes)?),
        None => None,
    };

    let hmc_bytes = build_cotter_river_water_hmc(q42_bytes.as_deref(), emf_bytes.as_deref())?;
    let reader = qualia_core_db::bundle::BundleReader::parse(&hmc_bytes)
        .map_err(|e| format!("Generated Cotter River .hmc failed BundleReader verification: {e}"))?;
    if !reader.is_page_aligned_4096() {
        return Err("Generated Cotter River .hmc missing 4096-byte page alignment".into());
    }
    let water_entry = reader
        .entry("geometry/water-surface.10d")
        .ok_or("Generated Cotter River .hmc missing geometry/water-surface.10d")?;
    let toc_meta = water_entry
        .meta
        .as_deref()
        .ok_or_else(|| "Generated Cotter River .hmc missing CBOR TOC BundleEntry.meta".to_string())
        .and_then(decode_hmc_entry_meta)?;
    if toc_meta.inline_envelope.is_none() {
        return Err("Generated Cotter River .hmc missing TOC inline_envelope".into());
    }
    write_atomic_output_file(&parsed.out_hmc, &hmc_bytes)?;
    let hmc_sha256 = crate::upgrade_assets::discover::sha256_hex(&hmc_bytes);

    let catchment_report = if let Some(ref m64_path) = parsed.out_catchment_m64 {
        let cfg = CotterCatchmentM64Config {
            chunks_per_axis: parsed.chunks_per_axis,
            ..CotterCatchmentM64Config::default()
        };
        let m64_bytes = build_cotter_bend_catchment_m64(&cfg)?;
        let summary =
            validate_domain_m64_bytes(&m64_bytes, Some(M64EntityDomain::GeologicalTerrain))?;
        write_atomic_output_file(m64_path, &m64_bytes)?;
        serde_json::json!({
            "path": m64_path.display().to_string(),
            "bytes": m64_bytes.len(),
            "sha256": crate::upgrade_assets::discover::sha256_hex(&m64_bytes),
            "chunk_count": summary.chunk_count,
            "total_records": summary.total_records,
            "chunk_record_mode": summary.chunk_record_mode,
            "elevation_datum_ahd_m": summary.elevation_datum[0],
            "spatial_origin_lat_lon": summary.spatial_origin,
        })
    } else {
        serde_json::Value::Null
    };

    let receipt = serde_json::json!({
        "schema": "qualia.synth.cotter-watercourse/v1",
        "hmc_path": parsed.out_hmc.display().to_string(),
        "hmc_bytes": hmc_bytes.len(),
        "hmc_sha256": hmc_sha256,
        "reach_z_range_m": [-305.0, 305.0],
        "bank_skirt_tuck_m": 0.8,
        "inline_envelope": toc_meta.inline_envelope,
        "catchment_m64": catchment_report,
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&receipt).map_err(|e| e.to_string())?
    );
    Ok(())
}
