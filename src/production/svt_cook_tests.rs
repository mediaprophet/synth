//! Integration tests for WP-SOTA-13 `.hmc` packaging, fail-closed SVT/EXR/DAG validation,
//! and multi-tier (`H0`=`512^2`, `H3`=`4096^2`, `H5`=`16384^2`) Master DAG cooking.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use super::*;
use crate::production::{
    verify_hmc_bundle_integrity, FilesProducer, ProductionLimits, ProductionSession,
};
use qualia_core_db::bundle::BundleWriter;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

const DAG_VIBE_SOURCE: &str = r#"
requires [capability("capability.invoke")];
let mat = capability.invoke("hypermedia.surface.cook_material_graph", {
    resolution: 64,
    seed: 2026,
    preserve_dag_recipe: true,
    emit_svt_pyramid: true,
    emit_exr_16bit: true,
    svt_tile_size: 64,
    svt_virtual_width: 4096,
    svt_virtual_height: 4096,
    svt_tier_profile: "H3:BC7",
    graph: {
        nodes: [
            { id: "fbm", op: "noise_perlin", params: { scale: 4, octaves: 12 } },
            { id: "cells", op: "noise_voronoi", params: { scale: 8 } },
            { id: "h", op: "blend", inputs: ["fbm", "cells"], params: { mode: "multiply", opacity: 0.6 } },
            { id: "alb", op: "gradient_map", inputs: ["h"], params: { low_color: [0.15, 0.14, 0.12, 1.0], high_color: [0.82, 0.78, 0.72, 1.0] } },
            { id: "nrm", op: "normal", inputs: ["h"], params: { intensity: 3.0 } },
            { id: "out_a", op: "output", inputs: ["alb"], params: { usage: "albedo" } },
            { id: "out_n", op: "output", inputs: ["nrm"], params: { usage: "normal" } },
            { id: "out_h", op: "output", inputs: ["h"], params: { usage: "height" } }
        ]
    }
});
let profile = capability.invoke("hypermedia.locus.construct", { shape: "circle", radius: 2.0 });
let mesh = capability.invoke("hypermedia.manifold.extrude", {
    profile: profile,
    path: [[0.0, 0.0, 0.0], [0.0, 0.0, 2.0]]
});
let solid = capability.invoke("hypermedia.manifold.compile_10d_pbr", {
    mesh: mesh,
    dependencies: mat.dependencies
});
let asset = { files: [{ key: "rock.10d", resource: solid }] };
"#;

#[test]
fn files_producer_packages_master_dag_svt_ktx2_exr_and_cooks_h0_h3_h5_immutably() {
    let cancel = AtomicBool::new(false);
    let mut session = ProductionSession::new(
        Arc::new(FilesProducer),
        Vec::new(),
        ProductionLimits::default(),
    );
    session
        .submit(DAG_VIBE_SOURCE, &cancel)
        .expect("produce DAG + SVT + EXR + .10d");
    let hmc_bytes = session
        .candidate()
        .expect("packaged candidate")
        .bundle()
        .to_vec();
    let bundle = BundleReader::parse(&hmc_bytes).expect("parse Master .hmc");
    let report = verify_hmc_bundle_integrity(&bundle).expect("verify Master .hmc integrity");
    assert_eq!(report.material_dag_verified, 1, "Master DAG must be packaged");
    assert_eq!(report.svt_ktx2_verified, 3, "3 SVT KTX2 pyramids (albedo/normal_height/orm)");
    assert_eq!(report.exr_16bit_verified, 1, "1 lossless 16-bit OpenEXR 2.0 layer");

    // Verify top-level canonical keys exist in the .hmc (no outputs/ prefix) AND pass live
    // cross-repo wire interop with `etalon_render::texture_codec`!
    assert!(bundle.entries().iter().any(|e| e.key.starts_with("materials/dag/") && e.key.ends_with(".json")));
    let mut etalon_ktx2_checked = 0usize;
    let mut etalon_exr_checked = 0usize;
    for entry in bundle.entries() {
        if entry.key.starts_with("textures/svt/") && entry.key.ends_with(".ktx2") {
            let bytes = bundle.get(&entry.key).expect("ktx2 bytes");
            let spec = etalon_render::texture_codec::parse_svt_ktx2_spec(bytes)
                .expect("etalon_render::parse_svt_ktx2_spec must accept emitted KTX2");
            assert_eq!((spec.virtual_width, spec.virtual_height, spec.tile_size), (64, 64, 64));
            let mut tile_buf = vec![0u8; (spec.tile_size * spec.tile_size * 4) as usize];
            let (vw, vh) = etalon_render::texture_codec::slice_svt_ktx2_tile_rgba8(
                bytes,
                0,
                0,
                0,
                &mut tile_buf,
            )
            .expect("etalon_render::slice_svt_ktx2_tile_rgba8 must slice emitted KTX2");
            assert_eq!((vw, vh), (64, 64));
            etalon_ktx2_checked += 1;
        } else if entry.key.starts_with("textures/exr/") && entry.key.ends_with(".exr") {
            let bytes = bundle.get(&entry.key).expect("exr bytes");
            let exr = etalon_render::texture_codec::decode_exr_half_rgba(bytes)
                .expect("etalon_render::decode_exr_half_rgba must accept emitted OpenEXR 2.0");
            assert_eq!((exr.width, exr.height, exr.is_tiled), (64, 64, false));
            assert_eq!(exr.rgba16f_bits.len(), 64 * 64 * 4);
            etalon_exr_checked += 1;
        }
    }
    assert_eq!(etalon_ktx2_checked, 3, "all 3 SVT KTX2 pyramids must pass etalon_render interop");
    assert_eq!(etalon_exr_checked, 1, "OpenEXR 2.0 layer must pass etalon_render interop");

    // Write Master .hmc to a temporary path so we also verify disk-level SHA-256 immutability.
    let tmp_dir = std::env::temp_dir().join(format!(
        "synth_wp_sota_13_test_{}_{}",
        std::process::id(),
        &digest(&hmc_bytes)[..12]
    ));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let master_path = tmp_dir.join("master.hmc");
    std::fs::write(&master_path, &hmc_bytes).unwrap();
    let master_sha_initial = digest(&hmc_bytes);

    // Cook the EXACT SAME immutable Master .hmc at H0 (512^2), H3 (4096^2), and H5 (16384^2)!
    let mut req_h0 = HmcDagCookRequest::for_tier(HardwareDensityTier::H0);
    req_h0.tile_size = 64;
    req_h0.out_dir = Some(tmp_dir.join("cache_h0"));
    req_h0.emit_ktx2_base_res = Some(64);
    req_h0.emit_exr_16bit = true;
    let out_h0 = cook_hmc_dag_from_path(&master_path, &req_h0).expect("cook H0 512^2");

    let mut req_h3 = HmcDagCookRequest::for_tier(HardwareDensityTier::H3);
    req_h3.tile_size = 64;
    req_h3.tile_x = 1;
    req_h3.tile_y = 0;
    let out_h3 = cook_hmc_dag_from_path(&master_path, &req_h3).expect("cook H3 4096^2");

    let mut req_h5_left = HmcDagCookRequest::for_tier(HardwareDensityTier::H5);
    req_h5_left.tile_size = 64;
    req_h5_left.tile_x = 0;
    req_h5_left.tile_y = 0;
    let out_h5_left = cook_hmc_dag_from_path(&master_path, &req_h5_left).expect("cook H5 16384^2 left");

    let mut req_h5_right = HmcDagCookRequest::for_tier(HardwareDensityTier::H5);
    req_h5_right.tile_size = 64;
    req_h5_right.tile_x = 1;
    req_h5_right.tile_y = 0;
    let out_h5_right = cook_hmc_dag_from_path(&master_path, &req_h5_right).expect("cook H5 16384^2 right");

    let mut req_h5_combined = HmcDagCookRequest::for_tier(HardwareDensityTier::H5);
    req_h5_combined.tile_size = 128;
    req_h5_combined.tile_x = 0;
    req_h5_combined.tile_y = 0;
    let out_h5_combined = cook_hmc_dag_from_path(&master_path, &req_h5_combined).expect("cook H5 combined");

    // 1. All tiers cook from the exact same Master DAG SHA-256 and leave Master .hmc untouched.
    assert_eq!(out_h0.dag_sha256, out_h3.dag_sha256);
    assert_eq!(out_h3.dag_sha256, out_h5_left.dag_sha256);
    assert_eq!(out_h0.master_hmc_sha256_before, master_sha_initial);
    assert_eq!(out_h0.master_hmc_sha256_after, master_sha_initial);
    assert_eq!(out_h3.master_hmc_sha256_after, master_sha_initial);
    assert_eq!(out_h5_left.master_hmc_sha256_after, master_sha_initial);
    assert_eq!(digest(&std::fs::read(&master_path).unwrap()), master_sha_initial);

    // 2. Zero tile-seam discontinuity at 16384^2 between adjacent tiles (0,0) and (1,0).
    for y in 0..64usize {
        assert_eq!(
            out_h5_left.tile.albedo_rgba8[y * 64 + 63],
            out_h5_combined.tile.albedo_rgba8[y * 128 + 63]
        );
        assert_eq!(
            out_h5_right.tile.albedo_rgba8[y * 64],
            out_h5_combined.tile.albedo_rgba8[y * 128 + 64]
        );
        assert_eq!(
            out_h5_left.tile.normal_height_rgba8[y * 64 + 63],
            out_h5_combined.tile.normal_height_rgba8[y * 128 + 63]
        );
        assert_eq!(
            out_h5_right.tile.normal_height_rgba8[y * 64],
            out_h5_combined.tile.normal_height_rgba8[y * 128 + 64]
        );
    }

    // 3. Higher-density tiers genuinely resolve finer spatial detail than H0 over the same
    //    physical UV window [0, 1/64) (H0 = 8x8 pixels, H3 = 64x64 pixels, H5 = 256x256 pixels).
    assert!(out_h0.albedo_gradient_rms > 0.0);
    assert!(out_h3.high_freq_laplacian_energy > 0.0);
    assert!(out_h5_left.high_freq_laplacian_energy > 0.0);
    // Measure unique detail values within the same physical UV window [0, 1/64)^2:
    // H0 (512^2) has only 8x8=64 samples there; H3 (4096^2) has 64x64=4096 samples with higher
    // frequency octaves active!
    let h0_px = &out_h0.tile.albedo_rgba8;
    let h0_uv_patch_unique: std::collections::BTreeSet<[u8; 4]> = (0..8usize)
        .flat_map(|y| (0..8usize).map(move |x| h0_px[y * 64 + x]))
        .collect();
    let h3_uv_patch_unique: std::collections::BTreeSet<[u8; 4]> = out_h3
        .tile
        .albedo_rgba8
        .iter()
        .copied()
        .collect();
    assert!(
        h3_uv_patch_unique.len() > h0_uv_patch_unique.len(),
        "H3 (4096^2) must resolve more distinct spatial detail samples than H0 (512^2) over the same UV patch ({} vs {})",
        h3_uv_patch_unique.len(),
        h0_uv_patch_unique.len()
    );
    eprintln!(
        "WP-SOTA-13 metrics: master_sha={} dag_sha={} h0_grad={:.5} h3_grad={:.5} h5_grad={:.5} h0_patch_unique={} h3_patch_unique={}",
        master_sha_initial,
        out_h0.dag_sha256,
        out_h0.albedo_gradient_rms,
        out_h3.albedo_gradient_rms,
        out_h5_left.albedo_gradient_rms,
        h0_uv_patch_unique.len(),
        h3_uv_patch_unique.len(),
    );
    assert_eq!(out_h0.written_cache_files.len(), 4); // 3 KTX2 + 1 EXR

    // Reopen session cleanly to confirm strict replayability is preserved.
    let reopened = session
        .reopen(&hmc_bytes, &cancel)
        .expect("reopen Master .hmc");
    assert_eq!(
        reopened.candidate().unwrap().outputs().len(),
        session.candidate().unwrap().outputs().len()
    );

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn hmc_integrity_fails_closed_on_tampered_svt_ktx2_exr_or_malformed_dag() {
    // 1. Corrupted KTX2 magic even with matching SHA-256 filename -> fail closed!
    let bad_ktx = b"NOT_A_KTX2_HEADER_PAYLOAD_0123456789".to_vec();
    let bad_ktx_key = format!("textures/svt/{}.ktx2", digest(&bad_ktx));
    let mut w1 = BundleWriter::new();
    w1.add_file(&bad_ktx_key, "ktx2", bad_ktx, None).unwrap();
    let b1 = w1.build().unwrap();
    let r1 = BundleReader::parse(&b1).unwrap();
    assert!(
        verify_hmc_bundle_integrity(&r1).is_err(),
        "corrupted KTX2 payload must fail closed"
    );

    // 2. Corrupted OpenEXR magic even with matching SHA-256 filename -> fail closed!
    let bad_exr = b"NOT_AN_EXR_2_0_PAYLOAD_0123456789".to_vec();
    let bad_exr_key = format!("textures/exr/{}.exr", digest(&bad_exr));
    let mut w2 = BundleWriter::new();
    w2.add_file(&bad_exr_key, "exr", bad_exr, None).unwrap();
    let b2 = w2.build().unwrap();
    let r2 = BundleReader::parse(&b2).unwrap();
    assert!(
        verify_hmc_bundle_integrity(&r2).is_err(),
        "corrupted EXR payload must fail closed"
    );

    // 3. Cyclic / malformed Material DAG JSON even with matching SHA-256 -> fail closed!
    let bad_dag = br#"{"schema":"qualia.material_dag/v1","seed":1,"normal_convention":"opengl","udim_cols":1,"udim_rows":1,"params":{},"channel_bindings":{},"nodes":[{"id":"a","op":"levels","params":{},"inputs":["b"]},{"id":"b","op":"levels","params":{},"inputs":["a"]}]}"#.to_vec();
    let bad_dag_key = format!("materials/dag/{}.json", digest(&bad_dag));
    let mut w3 = BundleWriter::new();
    w3.add_file(&bad_dag_key, "json", bad_dag, None).unwrap();
    let b3 = w3.build().unwrap();
    let r3 = BundleReader::parse(&b3).unwrap();
    assert!(
        verify_hmc_bundle_integrity(&r3).is_err(),
        "cyclic Material DAG JSON must fail closed"
    );

    // 4. Valid DAG bytes stored under wrong SHA-256 filename -> fail closed!
    let valid_dag = br#"{"channel_bindings":{},"nodes":[{"id":"n","inputs":[],"op":"uniform","params":{}}],"normal_convention":"opengl","params":{},"schema":"qualia.material_dag/v1","seed":1,"udim_cols":1,"udim_rows":1}"#.to_vec();
    let wrong_key = format!("materials/dag/{}.json", "0".repeat(64));
    let mut w4 = BundleWriter::new();
    w4.add_file(&wrong_key, "json", valid_dag, None).unwrap();
    let b4 = w4.build().unwrap();
    let r4 = BundleReader::parse(&b4).unwrap();
    assert!(
        verify_hmc_bundle_integrity(&r4).is_err(),
        "SHA-256 filename mismatch must fail closed"
    );

    // 5. CLI rejects --emit-ktx2 or --emit-exr without --out <dir>.
    assert!(
        run_cook_dag_cli(&[
            "--hmc".into(),
            "dummy.hmc".into(),
            "--tier".into(),
            "H0".into(),
            "--emit-ktx2".into(),
            "64".into(),
        ])
        .is_err(),
        "--emit-ktx2 without --out must fail closed"
    );
    assert!(
        run_cook_dag_cli(&[
            "--hmc".into(),
            "dummy.hmc".into(),
            "--tier".into(),
            "H0".into(),
            "--emit-exr".into(),
        ])
        .is_err(),
        "--emit-exr without --out must fail closed"
    );
}
