// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::container_10d::multiscale_strata_section::ComputationalStratumLevel;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use super::{
    BiosphereSubstrateCompileRequest, DemAdmissionResult, ScaleConformanceReport,
    MAX_EARTH_ELEVATION_MM, MILLIMETRE_NARROWING_GUARD_M, MIN_EARTH_ELEVATION_MM,
};

/// Phase 1 (`dem_admission`): validates raw LE `i32` millimetre DEM file length, sentinel/Earth
/// bounds (`[-12_000 m, +9_500 m]`), and computes elevation extrema + SHA-256 digest.
pub fn admit_dem_raster_mm(
    dem_path: &Path,
    width: u32,
    height: u32,
) -> Result<(Vec<i32>, DemAdmissionResult), String> {
    if width == 0 || height == 0 {
        return Err("DEM raster width and height must be positive".into());
    }
    let cell_count = (width as usize)
        .checked_mul(height as usize)
        .ok_or("DEM grid cell count overflow")?;
    let expected_bytes = cell_count
        .checked_mul(4)
        .ok_or("DEM byte length overflow")?;

    let raw_bytes = fs::read(dem_path)
        .map_err(|e| format!("Failed to read DEM file `{}`: {e}", dem_path.display()))?;
    if raw_bytes.len() != expected_bytes {
        return Err(format!(
            "DEM file `{}` byte length {} does not match width*height*4 ({expected_bytes})",
            dem_path.display(),
            raw_bytes.len()
        ));
    }

    let dem_sha256_hex = sha256_hex(&raw_bytes);
    let mut elevations_mm = Vec::with_capacity(cell_count);
    let mut min_mm = i32::MAX;
    let mut max_mm = i32::MIN;
    let mut sum_mm: i128 = 0;

    for (idx, chunk) in raw_bytes.chunks_exact(4).enumerate() {
        let el_mm = i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        if !(MIN_EARTH_ELEVATION_MM..=MAX_EARTH_ELEVATION_MM).contains(&el_mm) {
            return Err(format!(
                "DEM cell {idx} elevation {el_mm} mm violates Earth-range guard [-12000 m, 9500 m]"
            ));
        }
        let el_m = f64::from(el_mm) * 0.001;
        if !el_m.is_finite() {
            return Err(format!("DEM cell {idx} produced non-finite elevation"));
        }
        min_mm = min_mm.min(el_mm);
        max_mm = max_mm.max(el_mm);
        sum_mm += i128::from(el_mm);
        elevations_mm.push(el_mm);
    }

    let min_elevation_m = f64::from(min_mm) * 0.001;
    let max_elevation_m = f64::from(max_mm) * 0.001;
    let mean_elevation_m = ((sum_mm as f64) / (cell_count as f64)) * 0.001;

    Ok((
        elevations_mm,
        DemAdmissionResult {
            source_path: dem_path.display().to_string(),
            width,
            height,
            cell_count,
            min_elevation_m,
            max_elevation_m,
            mean_elevation_m,
            dem_sha256_hex,
        },
    ))
}

/// Checks the `0.0005 m` half-millimetre narrowing guard for `f64 -> f32` SI metre projection.
pub fn check_millimeter_narrowing_guard(value_m: f64, label: &str) -> Result<f64, String> {
    if !value_m.is_finite() {
        return Err(format!("Scale guard `{label}` received non-finite metre value"));
    }
    let narrowed = value_m as f32;
    if !narrowed.is_finite() {
        return Err(format!(
            "Scale guard `{label}` overflows native f32 range"
        ));
    }
    let error = (value_m - f64::from(narrowed)).abs();
    let src_mm = (value_m * 1000.0).round();
    let dst_mm = (f64::from(narrowed) * 1000.0).round();
    if !error.is_finite()
        || !src_mm.is_finite()
        || !dst_mm.is_finite()
        || error > MILLIMETRE_NARROWING_GUARD_M
        || src_mm != dst_mm
    {
        return Err(format!(
            "Scale guard `{label}` lost {error:.6} m (> {MILLIMETRE_NARROWING_GUARD_M} m) during f32 narrowing"
        ));
    }
    Ok(error)
}

/// Phase 2 (`scale_conformance`): validates `L0`–`L6QuantumPhysics` strata coverage, monotonic
/// length scales, and the `0.0005 m` millimetre narrowing guard across all terrain metrics.
pub fn verify_scale_conformance(
    request: &BiosphereSubstrateCompileRequest,
    dem: &DemAdmissionResult,
) -> Result<ScaleConformanceReport, String> {
    if request.cell_size_mm == 0 {
        return Err("cell_size_mm must be positive".into());
    }
    if !request.origin_lat_deg.is_finite()
        || !(-90.0..=90.0).contains(&request.origin_lat_deg)
        || !request.origin_lon_deg.is_finite()
        || !(-180.0..=180.0).contains(&request.origin_lon_deg)
    {
        return Err("Invalid geodetic origin latitude/longitude".into());
    }
    if !(MIN_EARTH_ELEVATION_MM..=MAX_EARTH_ELEVATION_MM).contains(&request.origin_elevation_mm) {
        return Err("origin_elevation_mm outside Earth-range bounds".into());
    }

    let mut seen_levels = BTreeSet::new();
    let mut scales_by_level = [0.0_f64; 7];
    let mut l6_designation = String::new();

    for spec in &request.scale_strata {
        let lvl = ComputationalStratumLevel::from_u8(spec.level)
            .ok_or_else(|| format!("Invalid computational stratum level `{}` (expected 0..=6)", spec.level))?;
        if !seen_levels.insert(spec.level) {
            return Err(format!("Duplicate stratum level L{}", spec.level));
        }
        if !spec.characteristic_scale_m.is_finite() || spec.characteristic_scale_m <= 0.0 {
            return Err(format!(
                "Stratum L{} requires positive finite characteristic_scale_m",
                spec.level
            ));
        }
        if lvl == ComputationalStratumLevel::L6QuantumPhysics {
            if spec.designation != "L6QuantumPhysics" {
                return Err(format!(
                    "Stratum L6 must declare designation `L6QuantumPhysics`, found `{}`",
                    spec.designation
                ));
            }
            l6_designation = spec.designation.clone();
        }
        scales_by_level[spec.level as usize] = spec.characteristic_scale_m;
    }

    if seen_levels.len() != 7 {
        return Err(format!(
            "Incomplete L0-L6 scale hierarchy: expected all 7 levels, found {}",
            seen_levels.len()
        ));
    }
    for i in 0..6 {
        if scales_by_level[i] < scales_by_level[i + 1] {
            return Err(format!(
                "Scale hierarchy inversion between L{} ({} m) and L{} ({} m)",
                i,
                scales_by_level[i],
                i + 1,
                scales_by_level[i + 1]
            ));
        }
    }

    let mut max_err = 0.0_f64;
    let mut checked = 0usize;
    let cell_size_m = f64::from(request.cell_size_mm) * 0.001;
    let origin_elev_m = f64::from(request.origin_elevation_mm) * 0.001;

    for (val, label) in [
        (cell_size_m, "cell_size_m"),
        (origin_elev_m, "origin_elevation_m"),
        (dem.min_elevation_m, "dem_min_elevation_m"),
        (dem.max_elevation_m, "dem_max_elevation_m"),
    ] {
        max_err = max_err.max(check_millimeter_narrowing_guard(val, label)?);
        checked += 1;
    }
    for (idx, &probe_m) in request.metric_probes_m.iter().enumerate() {
        let label = format!("metric_probe[{idx}]");
        max_err = max_err.max(check_millimeter_narrowing_guard(probe_m, &label)?);
        checked += 1;
    }

    Ok(ScaleConformanceReport {
        l0_to_l6_verified: true,
        l6_designation,
        narrowing_guard_tolerance_m: MILLIMETRE_NARROWING_GUARD_M,
        max_observed_narrowing_error_m: max_err,
        verified_probe_count: checked,
    })
}

pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}
