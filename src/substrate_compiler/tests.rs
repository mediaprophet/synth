// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use std::fs;
use std::path::PathBuf;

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
