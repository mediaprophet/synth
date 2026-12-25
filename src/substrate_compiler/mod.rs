// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Generic filesystem-parameterized biosphere substrate compilation pipeline:
//! - Phase 1 (`dem_admission`): raw LE `i32` millimetre DEM admission and range/sentinel verification.
//! - Phase 2 (`scale_conformance`): `L0`–`L6` (`L6QuantumPhysics`) hierarchy & `0.0005 m` narrowing guard.
//! - Phase 3 (`hmc_packing` & `hmc_verification`): 64-byte page-aligned `.e64` / `.hmc` packing
//!   with CRC-32C and SHA-256 verification receipts (`SubstrateCompilationReceipt`).

use qualia_core_db::container_10d::multiscale_strata_section::ComputationalStratumLevel;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

mod packer;
mod phases;
#[cfg(test)]
mod tests;

pub use packer::compile_and_verify_biosphere_substrate;
pub use phases::{
    admit_dem_raster_mm, check_millimeter_narrowing_guard, verify_scale_conformance,
};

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
