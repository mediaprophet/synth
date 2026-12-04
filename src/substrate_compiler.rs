//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! Generic filesystem-parameterized biosphere substrate compilation pipeline:
//! - Phase 1 (`dem_admission`): raw LE `i32` millimetre DEM admission and range/sentinel verification.
//! - Phase 2 (`scale_conformance`): `L0`–`L6` (`L6QuantumPhysics`) hierarchy & `0.0005 m` narrowing guard.
//! - Phase 3 (`hmc_packing` & `hmc_verification`): 64-byte page-aligned `.e64` / `.hmc` packing
//!   with CRC-32C and SHA-256 verification receipts (`SubstrateCompilationReceipt`).

use qualia_core_db::bundle::{
    verify_arrived_range, BundleReader, BundleWriter, HmcHeaderProbe, HmcProgressiveRangePlanner,
    BUNDLE_ENTRY_ALIGN, BUNDLE_HEADER_SIZE,
};
use qualia_core_db::container_10d::crc32c::{crc32c, crc32c_update};
use qualia_core_db::container_10d::multiscale_strata_section::ComputationalStratumLevel;
use qualia_core_db::q42::m64_matter::{
    E64_MAGIC, M64PayloadInterval, M64ReadLimits, M64Reader, M64_MODE_STRATA, M64_VERSION,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Half-millimetre narrowing ceiling (`0.0005 m`) when projecting `f64` SI metres into `f32`.
pub const MILLIMETRE_NARROWING_GUARD_M: f64 = 0.0005;
/// Minimum admissible Earth elevation in millimetres (`-12,000 m`).
pub const MIN_EARTH_ELEVATION_MM: i32 = -12_000_000;
/// Maximum admissible Earth elevation in millimetres (`+9,500 m`).
pub const MAX_EARTH_ELEVATION_MM: i32 = 9_500_000;

/// Scale-hierarchy stratum descriptor (`L0` through `L6QuantumPhysics`) for substrate validation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubstrateScaleLayerSpec {
    /// Stratum level `0..=6` (`6` corresponds to [`ComputationalStratumLevel::L6QuantumPhysics`]).
    pub level: u8,
    /// Canonical stratum designation (level `6` must declare `"L6QuantumPhysics"`).
    pub designation: String,
    /// Characteristic physical length scale in metres (strictly decreasing `L0 >= ... >= L6`).
    pub characteristic_scale_m: f64,
}

/// Optional additional caller-supplied file to embed in the packed `.hmc` substrate bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubstrateBundleInputFile {
    pub bundle_key: String,
    pub kind: String,
    pub source_path: PathBuf,
}

/// Caller-parameterized substrate compile request (zero hardcoded workspace paths).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BiosphereSubstrateCompileRequest {
    pub sector_slug: String,
    pub dem_elev_mm_path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub cell_size_mm: u32,
    pub origin_lat_deg: f64,
    pub origin_lon_deg: f64,
    pub origin_elevation_mm: i32,
    pub srid_geodetic_code: u32,
    pub output_e64_path: PathBuf,
    pub output_hmc_path: PathBuf,
    pub output_receipt_path: Option<PathBuf>,
    pub scale_strata: Vec<SubstrateScaleLayerSpec>,
    /// Additional SI metre probes checked against the `0.0005 m` narrowing guard.
    pub metric_probes_m: Vec<f64>,
    pub additional_entries: Vec<SubstrateBundleInputFile>,
}

/// Phase 1 admission summary for a raw LE `i32` millimetre DEM file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DemAdmissionResult {
    pub source_path: String,
    pub width: u32,
    pub height: u32,
    pub cell_count: usize,
    pub min_elevation_m: f64,
    pub max_elevation_m: f64,
    pub mean_elevation_m: f64,
    pub dem_sha256_hex: String,
}

/// Phase 2 scale-conformance verification summary (`L0`–`L6` + `0.0005 m` narrowing guard).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScaleConformanceReport {
    pub l0_to_l6_verified: bool,
    pub l6_designation: String,
    pub narrowing_guard_tolerance_m: f64,
    pub max_observed_narrowing_error_m: f64,
    pub verified_probe_count: usize,
}

/// Complete verified compilation receipt emitted by [`compile_and_verify_biosphere_substrate`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubstrateCompilationReceipt {
    pub sector_slug: String,
    pub dem_admission: DemAdmissionResult,
    pub scale_conformance: ScaleConformanceReport,
    pub e64_path: String,
    pub e64_byte_len: usize,
    pub e64_sha256_hex: String,
    pub e64_chunks_verified: usize,
    pub e64_records_crc_verified: u64,
    pub hmc_path: String,
    pub hmc_byte_len: usize,
    pub hmc_sha256_hex: String,
    pub hmc_entry_count: usize,
    pub hmc_page_alignment_bytes: usize,
    pub progressive_ranges_verified: usize,
}

/// Canonical default 7-layer (`L0`–`L6QuantumPhysics`) scale-strata specification.
pub fn canonical_l0_to_l6_scale_strata() -> Vec<SubstrateScaleLayerSpec> {
    vec![
        SubstrateScaleLayerSpec {
            level: ComputationalStratumLevel::L0MacroHolobiontOrAssembly as u8,
            designation: "L0MacroHolobiontOrAssembly".into(),
            characteristic_scale_m: 10.0,
        },
        SubstrateScaleLayerSpec {
            level: ComputationalStratumLevel::L1OrganOrSubsystem as u8,
            designation: "L1OrganOrSubsystem".into(),
            characteristic_scale_m: 0.1,
        },
        SubstrateScaleLayerSpec {
            level: ComputationalStratumLevel::L2TissueOrFollicle as u8,
            designation: "L2TissueOrFollicle".into(),
            characteristic_scale_m: 1.0e-3,
        },
        SubstrateScaleLayerSpec {
            level: ComputationalStratumLevel::L3HarbouredConsortia as u8,
            designation: "L3HarbouredConsortia".into(),
            characteristic_scale_m: 1.0e-4,
        },
        SubstrateScaleLayerSpec {
            level: ComputationalStratumLevel::L4CellularOrOrganellar as u8,
            designation: "L4CellularOrOrganellar".into(),
            characteristic_scale_m: 1.0e-5,
        },
        SubstrateScaleLayerSpec {
            level: ComputationalStratumLevel::L5MolecularOrGenomicPathway as u8,
            designation: "L5MolecularOrGenomicPathway".into(),
            characteristic_scale_m: 1.0e-8,
        },
        SubstrateScaleLayerSpec {
            level: ComputationalStratumLevel::L6QuantumPhysics as u8,
            designation: "L6QuantumPhysics".into(),
            characteristic_scale_m: 1.0e-10,
        },
    ]
}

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

/// Phase 3 (`hmc_packing` & `hmc_verification`): builds 64-byte aligned `.e64` strata container,
/// packs it with the substrate manifest into a 64-byte aligned `.hmc` (`QBDL`) bundle, and
/// verifies every `.e64` record CRC-32C and `.hmc` SHA-256 / range digest.
pub fn compile_and_verify_biosphere_substrate(
    request: &BiosphereSubstrateCompileRequest,
) -> Result<SubstrateCompilationReceipt, String> {
    if request.sector_slug.trim().is_empty() {
        return Err("sector_slug must be non-empty".into());
    }

    // Phase 1: DEM admission.
    let (elevations_mm, dem_admission) =
        admit_dem_raster_mm(&request.dem_elev_mm_path, request.width, request.height)?;

    // Phase 2: Scale conformance (L0-L6 + 0.0005 m guard).
    let scale_conformance = verify_scale_conformance(request, &dem_admission)?;

    // Phase 3a: Encode 64-byte aligned `.e64` container with Mode 0x02 strata records.
    let e64_bytes = build_e64_strata_container(request, &elevations_mm)?;
    if let Some(parent) = request.output_e64_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir e64 parent: {e}"))?;
        }
    }
    fs::write(&request.output_e64_path, &e64_bytes)
        .map_err(|e| format!("Failed writing `{}`: {e}", request.output_e64_path.display()))?;

    // Verify `.e64` structurally and cryptographically via QualiaDB's M64Reader.
    let chunk_count = elevations_mm.len().div_ceil(4096).max(1);
    let m64_limits = M64ReadLimits {
        max_file_bytes: e64_bytes.len().max(1024),
        max_chunks: chunk_count,
        max_records: elevations_mm.len() as u64,
    };
    let mut scratch = vec![M64PayloadInterval::default(); chunk_count];
    let m64_reader = M64Reader::parse(&e64_bytes, m64_limits, &mut scratch)
        .map_err(|e| format!("Generated .e64 failed M64Reader verification: {e}"))?;
    let m64_ver = m64_reader.verification();
    if m64_ver.record_crc_checked != elevations_mm.len() as u64 {
        return Err("Verified .e64 record CRC count mismatch".into());
    }

    // Phase 3b: Pack `.hmc` (`QBDL`) bundle (64-byte page-aligned entries).
    let e64_sha256_hex = sha256_hex(&e64_bytes);
    let manifest_json = serde_json::json!({
        "schema": "qualia.biosphere-substrate/v1",
        "sector_slug": request.sector_slug,
        "srid_geodetic_code": request.srid_geodetic_code,
        "origin_lat_deg": request.origin_lat_deg,
        "origin_lon_deg": request.origin_lon_deg,
        "origin_elevation_mm": request.origin_elevation_mm,
        "cell_size_mm": request.cell_size_mm,
        "width": request.width,
        "height": request.height,
        "dem_admission": &dem_admission,
        "scale_conformance": &scale_conformance,
        "e64_sha256": &e64_sha256_hex,
    });
    let manifest_bytes = serde_json::to_vec_pretty(&manifest_json)
        .map_err(|e| format!("Serialize substrate manifest: {e}"))?;

    let mut writer = BundleWriter::new();
    writer
        .add_file("manifest.json", "manifest", manifest_bytes, None)
        .map_err(|e| format!("BundleWriter manifest: {e}"))?;
    writer
        .add_file(
            format!("terrain/{}.e64", request.sector_slug),
            "e64",
            e64_bytes.clone(),
            None,
        )
        .map_err(|e| format!("BundleWriter e64: {e}"))?;

    for extra in &request.additional_entries {
        let extra_bytes = fs::read(&extra.source_path).map_err(|e| {
            format!(
                "Failed to read additional bundle input `{}`: {e}",
                extra.source_path.display()
            )
        })?;
        writer
            .add_file(extra.bundle_key.clone(), extra.kind.clone(), extra_bytes, None)
            .map_err(|e| format!("BundleWriter extra `{}`: {e}", extra.bundle_key))?;
    }

    let hmc_bytes = writer
        .build()
        .map_err(|e| format!("BundleWriter build failed: {e}"))?;
    if let Some(parent) = request.output_hmc_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir hmc parent: {e}"))?;
        }
    }
    fs::write(&request.output_hmc_path, &hmc_bytes)
        .map_err(|e| format!("Failed writing `{}`: {e}", request.output_hmc_path.display()))?;

    // Phase 3c: Verify `.hmc` whole-file CRC-32C, entry SHA-256 digests, 64B alignment, and range schedule.
    let reader = BundleReader::parse(&hmc_bytes)
        .map_err(|e| format!("BundleReader verification failed: {e}"))?;
    for entry in reader.entries() {
        if entry.offset % (BUNDLE_ENTRY_ALIGN as u64) != 0 {
            return Err(format!(
                "HMC entry `{}` at offset {} is not {}-byte aligned",
                entry.key, entry.offset, BUNDLE_ENTRY_ALIGN
            ));
        }
        if !reader.verify_entry(&entry.key) {
            return Err(format!("HMC entry `{}` SHA-256 check failed", entry.key));
        }
    }

    let probe = HmcHeaderProbe::parse_header_range(&hmc_bytes[..BUNDLE_HEADER_SIZE])
        .map_err(|e| format!("HmcHeaderProbe failed: {e}"))?;
    let (idx_off, idx_len) = probe.index_footer_range();
    let footer_slice = &hmc_bytes[idx_off as usize..(idx_off + idx_len) as usize];
    let planner = HmcProgressiveRangePlanner::from_header_and_index(probe, footer_slice)
        .map_err(|e| format!("HmcProgressiveRangePlanner failed: {e}"))?;
    let schedule = planner.plan_entry_ranges();
    for req in &schedule {
        let start = req.offset as usize;
        let end = start + req.length as usize;
        verify_arrived_range(req, &hmc_bytes[start..end])
            .map_err(|e| format!("HMC range verification failed for `{}`: {e}", req.entry_key))?;
    }

    let receipt = SubstrateCompilationReceipt {
        sector_slug: request.sector_slug.clone(),
        dem_admission,
        scale_conformance,
        e64_path: request.output_e64_path.display().to_string(),
        e64_byte_len: e64_bytes.len(),
        e64_sha256_hex,
        e64_chunks_verified: m64_ver.chunks,
        e64_records_crc_verified: m64_ver.record_crc_checked,
        hmc_path: request.output_hmc_path.display().to_string(),
        hmc_byte_len: hmc_bytes.len(),
        hmc_sha256_hex: sha256_hex(&hmc_bytes),
        hmc_entry_count: reader.entries().len(),
        hmc_page_alignment_bytes: BUNDLE_ENTRY_ALIGN,
        progressive_ranges_verified: schedule.len(),
    };

    if let Some(receipt_path) = &request.output_receipt_path {
        if let Some(parent) = receipt_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| format!("mkdir receipt parent: {e}"))?;
            }
        }
        let receipt_bytes = serde_json::to_vec_pretty(&receipt)
            .map_err(|e| format!("Serialize receipt: {e}"))?;
        fs::write(receipt_path, &receipt_bytes)
            .map_err(|e| format!("Failed writing `{}`: {e}", receipt_path.display()))?;
    }

    Ok(receipt)
}

fn build_e64_strata_container(
    request: &BiosphereSubstrateCompileRequest,
    elevations_mm: &[i32],
) -> Result<Vec<u8>, String> {
    const RECORDS_PER_CHUNK: usize = 4096;
    let total_records = elevations_mm.len();
    let chunk_count = total_records.div_ceil(RECORDS_PER_CHUNK).max(1);
    let header_size = 64usize;
    let dir_bytes = chunk_count * 64;
    let payload_start = header_size + dir_bytes;
    let total_file_size = payload_start + total_records * 64;

    let mut buf = vec![0u8; total_file_size];

    // Write 64-byte M64/E64 v2 header (flags-covering CRC over 0..56 + 60..64).
    buf[0..4].copy_from_slice(&E64_MAGIC);
    buf[4..8].copy_from_slice(&M64_VERSION.to_le_bytes());
    buf[8..16].copy_from_slice(&(header_size as u64).to_le_bytes());
    buf[16..24].copy_from_slice(&(total_file_size as u64).to_le_bytes());
    buf[24..28].copy_from_slice(&(request.origin_lat_deg as f32).to_le_bytes());
    buf[28..32].copy_from_slice(&(request.origin_lon_deg as f32).to_le_bytes());
    buf[32..36].copy_from_slice(&((f64::from(request.origin_elevation_mm) * 0.001) as f32).to_le_bytes());
    buf[36..40].copy_from_slice(&1.0_f32.to_le_bytes());
    buf[40..48].copy_from_slice(&(header_size as u64).to_le_bytes());
    buf[48..56].copy_from_slice(&(chunk_count as u64).to_le_bytes());
    buf[60..64].copy_from_slice(&0u32.to_le_bytes());
    let mut h_crc = crc32c_update(0xFFFF_FFFF, &buf[..56]);
    h_crc = crc32c_update(h_crc, &buf[60..64]);
    let h_crc = !h_crc;
    buf[56..60].copy_from_slice(&h_crc.to_le_bytes());

    let mut running_offset = payload_start;
    for (chunk_idx, elev_chunk) in elevations_mm.chunks(RECORDS_PER_CHUNK).enumerate() {
        let rec_count = elev_chunk.len() as u32;
        let chunk_bytes_len = elev_chunk.len() * 64;
        let h_idx = xy_to_hilbert_u16((chunk_idx % 65536) as u32, (chunk_idx / 65536) as u32);

        // Write 64-byte M64ChunkDirectoryEntry.
        let dir_off = header_size + chunk_idx * 64;
        let h_le = h_idx.to_le_bytes();
        buf[dir_off..dir_off + 8].copy_from_slice(&h_le);
        buf[dir_off + 8..dir_off + 16].copy_from_slice(&(chunk_idx as u64).to_le_bytes());
        buf[dir_off + 16..dir_off + 24].copy_from_slice(&h_idx.to_le_bytes());
        buf[dir_off + 24..dir_off + 32].copy_from_slice(&(running_offset as u64).to_le_bytes());
        buf[dir_off + 32..dir_off + 36].copy_from_slice(&(chunk_bytes_len as u32).to_le_bytes());
        buf[dir_off + 36..dir_off + 40].copy_from_slice(&rec_count.to_le_bytes());
        buf[dir_off + 40..dir_off + 44].copy_from_slice(&request.srid_geodetic_code.to_le_bytes());
        buf[dir_off + 44..dir_off + 46].copy_from_slice(&1u16.to_le_bytes());
        buf[dir_off + 46] = M64_MODE_STRATA;
        buf[dir_off + 47] = 0; // Uncompressed raw records
        // bytes 48..60: bao_root_hash_prefix = [0; 12]
        let dir_crc = crc32c(&buf[dir_off..dir_off + 60]);
        buf[dir_off + 60..dir_off + 64].copy_from_slice(&dir_crc.to_le_bytes());

        // Write 64-byte M64StrataColumnRecord rows with per-record CRC-32C.
        for (rec_i, &elev_mm) in elev_chunk.iter().enumerate() {
            let rec_off = running_offset + rec_i * 64;
            buf[rec_off..rec_off + 4].copy_from_slice(&elev_mm.to_le_bytes());
            buf[rec_off + 4..rec_off + 6].copy_from_slice(&1200u16.to_le_bytes());
            buf[rec_off + 14..rec_off + 16].copy_from_slice(&25u16.to_le_bytes());
            let default_thick = [400u16, 800, 1600, 1200, 2000, 10000];
            for (l_i, &t) in default_thick.iter().enumerate() {
                let off = rec_off + 16 + l_i * 2;
                buf[off..off + 2].copy_from_slice(&t.to_le_bytes());
            }
            buf[rec_off + 28..rec_off + 34].copy_from_slice(&[1, 2, 3, 4, 5, 6]);
            buf[rec_off + 34..rec_off + 40].copy_from_slice(&[64, 128, 192, 128, 64, 10]);
            buf[rec_off + 40..rec_off + 46].copy_from_slice(&[30, 80, 150, 180, 220, 255]);
            buf[rec_off + 52..rec_off + 54].copy_from_slice(&45u16.to_le_bytes());
            buf[rec_off + 54..rec_off + 56].copy_from_slice(&340u16.to_le_bytes());
            buf[rec_off + 56..rec_off + 58].copy_from_slice(&650u16.to_le_bytes());
            buf[rec_off + 58..rec_off + 60].copy_from_slice(&1850u16.to_le_bytes());
            let rec_crc = crc32c(&buf[rec_off..rec_off + 60]);
            buf[rec_off + 60..rec_off + 64].copy_from_slice(&rec_crc.to_le_bytes());
        }

        running_offset += chunk_bytes_len;
    }

    Ok(buf)
}

fn xy_to_hilbert_u16(mut x: u32, mut y: u32) -> u64 {
    let mut d = 0u64;
    let mut s = 1u32 << 15;
    while s > 0 {
        let rx = u32::from((x & s) > 0);
        let ry = u32::from((y & s) > 0);
        d += u64::from(s) * u64::from(s) * u64::from((3 * rx) ^ ry);
        if ry == 0 {
            if rx == 1 {
                x = (s - 1).wrapping_sub(x);
                y = (s - 1).wrapping_sub(y);
            }
            core::mem::swap(&mut x, &mut y);
        }
        s >>= 1;
    }
    d
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_test_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "synth_substrate_compiler_{}_{}",
            tag,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn dem_admission_rejects_bad_size_and_sentinel_corruption() {
        let dir = temp_test_dir("dem_guard");
        let bad_len_path = dir.join("bad_len.bin");
        fs::write(&bad_len_path, &[0u8; 12]).unwrap();
        assert!(admit_dem_raster_mm(&bad_len_path, 4, 4).is_err());

        // Sentinel outside [-12_000 m, +9_500 m] must fail closed.
        let sentinel_path = dir.join("sentinel.bin");
        let mut raw = Vec::with_capacity(16);
        raw.extend_from_slice(&400_000i32.to_le_bytes());
        raw.extend_from_slice(&(-15_000_000i32).to_le_bytes());
        raw.extend_from_slice(&410_000i32.to_le_bytes());
        raw.extend_from_slice(&420_000i32.to_le_bytes());
        fs::write(&sentinel_path, &raw).unwrap();
        assert!(admit_dem_raster_mm(&sentinel_path, 2, 2).is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scale_conformance_enforces_l0_l6_and_half_mm_guard() {
        let mut strata = canonical_l0_to_l6_scale_strata();
        let dir = temp_test_dir("scale_guard");
        let dem_path = dir.join("grid.bin");
        let mut req = BiosphereSubstrateCompileRequest {
            sector_slug: "test-sector".into(),
            dem_elev_mm_path: dem_path,
            width: 8,
            height: 8,
            cell_size_mm: 30_000,
            origin_lat_deg: -35.5,
            origin_lon_deg: 148.3,
            origin_elevation_mm: 410_000,
            srid_geodetic_code: 7844,
            output_e64_path: dir.join("out.e64"),
            output_hmc_path: dir.join("out.hmc"),
            output_receipt_path: None,
            scale_strata: strata.clone(),
            metric_probes_m: vec![4.85, 1.65, 0.36],
            additional_entries: Vec::new(),
        };
        let dem = DemAdmissionResult {
            source_path: "mem".into(),
            width: 8,
            height: 8,
            cell_count: 64,
            min_elevation_m: 400.0,
            max_elevation_m: 450.0,
            mean_elevation_m: 425.0,
            dem_sha256_hex: "0".repeat(64),
        };
        assert!(verify_scale_conformance(&req, &dem).is_ok());

        // Reject missing L6 or non-L6QuantumPhysics designation.
        req.scale_strata[6].designation = "LegacyChemistryOnly".into();
        assert!(verify_scale_conformance(&req, &dem).is_err());

        // Reject > 0.0005 m narrowing loss.
        strata[6].designation = "L6QuantumPhysics".into();
        req.scale_strata = strata;
        req.metric_probes_m.push(100_000.001);
        assert!(verify_scale_conformance(&req, &dem).is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn full_substrate_compile_packs_and_verifies_e64_and_hmc() {
        let dir = temp_test_dir("full_pipeline");
        let dem_path = dir.join("sector_16x16_elev_mm.bin");
        let mut dem_bytes = Vec::with_capacity(16 * 16 * 4);
        for i in 0..(16 * 16) {
            let elev_mm = 410_000 + (i as i32) * 50;
            dem_bytes.extend_from_slice(&elev_mm.to_le_bytes());
        }
        fs::write(&dem_path, &dem_bytes).unwrap();

        let receipt_path = dir.join("receipt.json");
        let req = BiosphereSubstrateCompileRequest {
            sector_slug: "sample-alpine-basin".into(),
            dem_elev_mm_path: dem_path,
            width: 16,
            height: 16,
            cell_size_mm: 30_000,
            origin_lat_deg: -35.588,
            origin_lon_deg: 148.318,
            origin_elevation_mm: 410_000,
            srid_geodetic_code: 7844,
            output_e64_path: dir.join("sample-alpine-basin.e64"),
            output_hmc_path: dir.join("sample-alpine-basin.hmc"),
            output_receipt_path: Some(receipt_path.clone()),
            scale_strata: canonical_l0_to_l6_scale_strata(),
            metric_probes_m: vec![4.85, 1.92, 16.0],
            additional_entries: Vec::new(),
        };

        let receipt = compile_and_verify_biosphere_substrate(&req).unwrap();
        assert_eq!(receipt.dem_admission.cell_count, 256);
        assert!((receipt.dem_admission.min_elevation_m - 410.0).abs() < 1e-6);
        assert!((receipt.dem_admission.max_elevation_m - 422.75).abs() < 1e-6);
        assert!(receipt.scale_conformance.l0_to_l6_verified);
        assert_eq!(receipt.e64_chunks_verified, 1);
        assert_eq!(receipt.e64_records_crc_verified, 256);
        assert_eq!(receipt.hmc_entry_count, 2);
        assert_eq!(receipt.hmc_page_alignment_bytes, 64);
        assert_eq!(receipt.progressive_ranges_verified, 2);
        assert!(receipt_path.exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
