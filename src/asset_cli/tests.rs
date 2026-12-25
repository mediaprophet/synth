// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::production::ProductionLimits;
use std::fs;

#[test]
fn help_and_parser_expose_the_shared_bounded_quality_profiles() {
    assert!(USAGE.contains("--quality-profile preview|production16|authoring"));
    let options = parse(
        &[
            "produce",
            "--source",
            "fixture.vibe",
            "--out",
            "fixture.hmc",
            "--quality-profile",
            "production16",
        ]
        .map(String::from),
    )
    .unwrap();
    assert_eq!(options.quality_profile, "production16");
    let limits = ProductionLimits::for_quality_profile(&options.quality_profile).unwrap();
    assert_eq!(limits.resource_bytes, 128 * 1024 * 1024);
    assert_eq!(limits.asset_work_units, 2_000_000_000);
    let authoring = ProductionLimits::for_quality_profile("authoring").unwrap();
    assert_eq!(authoring.total_resource_bytes, limits.total_resource_bytes);
    let defaulted = parse(&["produce", "--source", "fixture.vibe", "--out", "fixture.hmc"].map(String::from)).unwrap();
    assert_eq!(defaulted.quality_profile, "production16");
    assert!(ProductionLimits::for_quality_profile("unbounded").is_err());
}

#[test]
fn build_cotter_watercourse_cli_writes_verified_610m_hmc_and_catchment_m64() {
    let dir = std::env::temp_dir().join(format!(
        "synth-wp49-cotter-cli-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let hmc_path = dir.join("lush-woodland-water.hmc");
    let m64_path = dir.join("catchment-600m.m64");

    run_build_cotter_watercourse_cli(&[
        "--out-hmc".into(),
        hmc_path.display().to_string(),
        "--out-catchment-m64".into(),
        m64_path.display().to_string(),
    ])
    .expect("run_build_cotter_watercourse_cli");

    let hmc_bytes = fs::read(&hmc_path).expect("hmc written");
    let bundle = qualia_core_db::bundle::BundleReader::parse(&hmc_bytes).unwrap();
    assert!(bundle.is_page_aligned_4096());
    assert!(bundle.entry("geometry/water-surface.10d").is_some());

    let m64_bytes = fs::read(&m64_path).expect("catchment m64 written");
    let sum = asset_production_vibe::m64_domain_emitters::validate_domain_m64_bytes(
        &m64_bytes,
        Some(asset_production_vibe::m64_domain_emitters::M64EntityDomain::GeologicalTerrain),
    )
    .expect("valid geological strata m64");
    assert!((sum.elevation_datum[0] - 531.40).abs() < 0.05);

    let _ = fs::remove_dir_all(&dir);
}
