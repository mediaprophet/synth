//! Unit and integration tests for `WP-SOTA-22` Phase 2c (`H6-Master` arbitrary-resolution
//! N-tile EXR, `< 1 LSB` seam continuity, `OUT-05` Harding `< 3 Hz` safety gate, CMAF
//! manifest packaging, `.qac` Ambisonics/WFS spatial export, and Master immutability).
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use super::*;
use qualia_core_db::bundle::{WavebandCoverageDescriptor, WavebandDomain};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "synth-wp22-h6-{label}-{}-{seq}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn sample_master_sha() -> String {
    sha256_hex(b"immutable-phone-authored-master-hmc-chronicle-v1")
}

fn sample_workers(hosts: u32, gpus_per_host: u32) -> Vec<TileWorkerSlot> {
    let mut out = Vec::new();
    for h in 0..hosts {
        for g in 0..gpus_per_host {
            out.push(TileWorkerSlot {
                host_index: h,
                adapter_index: g,
                ema_gpu_ms: 8.0 + f64::from(g) * 2.0,
                online: true,
            });
        }
    }
    out
}

/// Evaluate a smooth continuous analytical HDR radiance field across the global master canvas
/// so adjacent tiles (with or without overscan) share continuous boundary values.
fn render_analytical_tile(plan: &H6MasterExportPlan, win: &TileWindow, use_overscan: bool) -> TileExrInput {
    let (x0, y0, w, h) = if use_overscan {
        (win.render_x, win.render_y, win.render_w, win.render_h)
    } else {
        (win.core_x, win.core_y, win.core_w, win.core_h)
    };
    let mut pixels = Vec::with_capacity((w as usize) * (h as usize));
    let inv_w = 1.0 / (plan.master_width.max(1) as f32);
    let inv_h = 1.0 / (plan.master_height.max(1) as f32);
    for ly in 0..h {
        let gy = (y0 + ly) as f32 * inv_h;
        for lx in 0..w {
            let gx = (x0 + lx) as f32 * inv_w;
            // Smooth HDR sky/water/granite gradient with < 0.001 pixel-to-pixel slope.
            let r = 0.25 + 0.15 * gx + 0.10 * gy;
            let g = 0.35 + 0.10 * gx + 0.12 * gy;
            let b = 0.55 + 0.08 * gx + 0.14 * gy;
            pixels.push([r, g, b, 1.0]);
        }
    }
    TileExrInput {
        tile_id: win.tile_id,
        col: win.col,
        row: win.row,
        width: w,
        height: h,
        linear_rgba: pixels,
    }
}

fn sample_full_spectrum_qac_waveband() -> WavebandCoverageDescriptor {
    WavebandCoverageDescriptor {
        wave_domain: WavebandDomain::MechanicalAcousticQac,
        min_freq_hz: 0.1,
        max_freq_hz: 96_000.0,
        representation: "qac-infrasound-audible-ultrasound-spatial-v1".into(),
        provenance_uri: "urn:qualia:prov:aero-acoustic-solver-v1".into(),
    }
}

fn sample_aero_envelope() -> Vec<AeroAcousticEnvelopeSample> {
    vec![
        AeroAcousticEnvelopeSample {
            time_sec: 0.0,
            wind_speed_m_s: 6.5,
            turbulence_intensity: 0.18,
            strouhal_peak_hz: 42.0,
            broadband_energy_pa2: 0.04,
        },
        AeroAcousticEnvelopeSample {
            time_sec: 0.02,
            wind_speed_m_s: 7.1,
            turbulence_intensity: 0.22,
            strouhal_peak_hz: 47.0,
            broadband_energy_pa2: 0.055,
        },
    ]
}

#[test]
fn arbitrary_topology_scaling_1_to_256_tiles_with_zero_caps() {
    let cases: &[(u32, u32, u32, u32, u32, u32, u32)] = &[
        // (cols, rows, hosts, gpus, displays, width, height)
        (1, 1, 1, 1, 1, 1920, 1080),
        (2, 1, 1, 1, 2, 3840, 1080),
        (3, 1, 1, 2, 3, 5760, 1080),
        (3, 2, 2, 4, 6, 7680, 4320),
        (4, 4, 4, 8, 16, 15360, 8640),
        (10, 10, 10, 20, 100, 16000, 9000),
        (16, 16, 16, 64, 256, 32768, 16384),
    ];

    let master_sha = sample_master_sha();
    for &(cols, rows, hosts, gpus, displays, width, height) in cases {
        let mut workers = sample_workers(hosts, (gpus / hosts).max(1));
        // Simulate fault-isolated offline worker drop on multi-worker pools.
        let simulate_drop = workers.len() >= 2;
        if simulate_drop {
            workers[0].online = false;
        }
        let req = H6MasterTopologyRequest {
            master_width: width,
            master_height: height,
            tile_cols: cols,
            tile_rows: rows,
            host_count: hosts,
            gpu_count: gpus,
            display_count: displays,
            overscan_fraction: RECOMMENDED_OVERSCAN_MIN,
            master_sha256_hex: master_sha.clone(),
            workers,
        };
        let plan = plan_h6_master_export(&req).unwrap();
        assert_eq!(plan.tile_count, cols * rows);
        assert_eq!(plan.tiles.len(), (cols * rows) as usize);
        assert_eq!(plan.assignments.len(), (cols * rows) as usize);
        assert_eq!(plan.zero_net_fast_path, hosts == 1);
        if simulate_drop {
            assert!(plan.assignments.iter().all(|a| a.reassigned_from_drop));
            assert!(plan
                .assignments
                .iter()
                .all(|a| !(a.host_index == 0 && a.adapter_index == 0)));
        }

        // Verify exact partition coverage of [0..width) x [0..height) with zero gaps.
        let total_core_pixels: u64 = plan
            .tiles
            .iter()
            .map(|t| u64::from(t.core_w) * u64::from(t.core_h))
            .sum();
        assert_eq!(total_core_pixels, u64::from(width) * u64::from(height));
    }
}

#[test]
fn seam_2x2_and_4x4_exr_half_boundary_under_1_lsb() {
    let master_sha = sample_master_sha();
    for &(cols, rows, overscan) in &[(2u32, 2u32, 0.0f32), (4u32, 4u32, 0.08f32)] {
        let req = H6MasterTopologyRequest {
            master_width: 256,
            master_height: 256,
            tile_cols: cols,
            tile_rows: rows,
            host_count: 2,
            gpu_count: 4,
            display_count: cols * rows,
            overscan_fraction: overscan,
            master_sha256_hex: master_sha.clone(),
            workers: sample_workers(2, 2),
        };
        let plan = plan_h6_master_export(&req).unwrap();
        let tiles: Vec<TileExrInput> = plan
            .tiles
            .iter()
            .map(|w| render_analytical_tile(&plan, w, overscan > 0.0))
            .collect();

        let dir = TempDirGuard::new(&format!("seam-{cols}x{rows}"));
        let (exported, seam) = export_exr_tile_grid(&plan, &tiles, dir.path()).unwrap();
        assert_eq!(exported.len(), (cols * rows) as usize);
        assert!(seam.passed);
        assert!(
            seam.max_delta_linear <= SEAM_GATE_MAX_DELTA_LINEAR,
            "seam delta {} exceeded {}",
            seam.max_delta_linear,
            SEAM_GATE_MAX_DELTA_LINEAR
        );
        assert!(seam.max_delta_lsb_8bit < 1.0);
        let expected_pairs = (cols * (rows - 1) + rows * (cols - 1)) as usize;
        assert_eq!(seam.pairs_checked, expected_pairs);

        // Inject a 0.05 linear discontinuity into tile 0 and verify fail-closed seam gate.
        let mut broken = tiles;
        for px in &mut broken[0].linear_rgba {
            px[0] += 0.05;
        }
        let err = export_exr_tile_grid(&plan, &broken, dir.path()).unwrap_err();
        assert!(err.contains("seam gate FAILED"), "unexpected error: {err}");
    }
}

#[test]
fn out05_harding_flash_gate_detects_and_attenuates_rapid_flashes() {
    // 24 fps sequence alternating 0.1 <-> 0.8 every 2 frames = 6 Hz strobe (> 3 Hz limit).
    let strobe: Vec<TemporalFrameStats> = (0..48u64)
        .map(|i| TemporalFrameStats {
            frame_index: i,
            mean_relative_luma: if (i / 2) % 2 == 0 { 0.10 } else { 0.80 },
            mean_red_chroma_delta: if (i / 2) % 2 == 0 { 0.05 } else { 0.60 },
        })
        .collect();

    let err = evaluate_harding_flash_gate(&strobe, 24.0, HardingGateMode::FailClosed).unwrap_err();
    assert!(err.contains("Harding"), "unexpected error: {err}");

    let (attenuated, report) =
        evaluate_harding_flash_gate(&strobe, 24.0, HardingGateMode::DeterministicAttenuate)
            .unwrap();
    assert!(report.passed);
    assert!(report.general_flashes_peak_per_sec < HARDING_MAX_FLASHES_PER_SECOND);
    assert!(report.red_flashes_peak_per_sec < HARDING_MAX_FLASHES_PER_SECOND);
    assert!(report.attenuated_frames > 0);
    assert_eq!(attenuated.len(), strobe.len());

    // Smooth sequence passes with zero attenuation.
    let smooth: Vec<TemporalFrameStats> = (0..24u64)
        .map(|i| TemporalFrameStats {
            frame_index: i,
            mean_relative_luma: 0.30 + (i as f32) * 0.005,
            mean_red_chroma_delta: 0.02,
        })
        .collect();
    let (_, smooth_rep) =
        evaluate_harding_flash_gate(&smooth, 24.0, HardingGateMode::FailClosed).unwrap();
    assert!(smooth_rep.passed);
    assert_eq!(smooth_rep.attenuated_frames, 0);
    assert_eq!(smooth_rep.violations_detected, 0);
}

#[test]
fn qac_spatial_hoa_and_wfs_export_and_master_immutability() {
    let dir = TempDirGuard::new("qac-master-export");
    let master_path = dir.path().join("phone_authored_master.hmc");
    let master_bytes = b"QBDL\x01\x00\x01\x00immutable-master-chronicle-bytes-for-h6-test";
    std::fs::write(&master_path, master_bytes).unwrap();
    let master_sha = sha256_hex(master_bytes);

    // 1. 3rd-order HOA = (3+1)^2 = 16 channels; 5th-order HOA = (5+1)^2 = 36 channels.
    for (order, expected_ch, fname) in [(3u32, 16u32, "hoa3.qac"), (5u32, 36u32, "hoa5.qac")] {
        let req = QacSpatialExportRequest {
            master_sha256_hex: master_sha.clone(),
            layout: QacSpatialLayout::HigherOrderAmbisonics { order },
            sample_rate_hz: 48_000,
            frame_count: 64,
            source_direction: [0.6, 0.2, 0.77],
            waveband: sample_full_spectrum_qac_waveband(),
            aero_envelope: sample_aero_envelope(),
            static_wind_loop_ref: None,
        };
        let rep = export_qac_spatial_master(&req, dir.path(), fname).unwrap();
        assert_eq!(rep.channel_count, expected_ch);
        let raw = std::fs::read(&rep.path).unwrap();
        let verified = verify_qac_spatial_master(&raw, &master_sha).unwrap();
        assert_eq!(verified.channel_count, expected_ch);
        assert!(verified.procedural_aero_acoustic_only);
    }

    // 2. 64-speaker WFS dome ring + full end-to-end H6-Master EXR + CMAF + QAC package.
    let wfs_req = QacSpatialExportRequest {
        master_sha256_hex: master_sha.clone(),
        layout: QacSpatialLayout::WaveFieldSynthesis {
            speaker_positions_m: make_wfs_ring_speakers(64, 6.0).unwrap(),
        },
        sample_rate_hz: 96_000,
        frame_count: 32,
        source_direction: [1.0, 0.0, 0.0],
        waveband: sample_full_spectrum_qac_waveband(),
        aero_envelope: sample_aero_envelope(),
        static_wind_loop_ref: None,
    };
    let plan = plan_h6_master_export(&H6MasterTopologyRequest {
        master_width: 128,
        master_height: 128,
        tile_cols: 2,
        tile_rows: 2,
        host_count: 1,
        gpu_count: 2,
        display_count: 4,
        overscan_fraction: 0.05,
        master_sha256_hex: master_sha.clone(),
        workers: sample_workers(1, 2),
    })
    .unwrap();
    let tiles: Vec<TileExrInput> = plan
        .tiles
        .iter()
        .map(|w| render_analytical_tile(&plan, w, true))
        .collect();
    let frames = vec![
        TemporalFrameStats {
            frame_index: 0,
            mean_relative_luma: 0.35,
            mean_red_chroma_delta: 0.03,
        },
        TemporalFrameStats {
            frame_index: 1,
            mean_relative_luma: 0.36,
            mean_red_chroma_delta: 0.03,
        },
    ];
    let out_dir = dir.path().join("h6_out");
    let outcome = export_h6_master_package(
        &master_path,
        &plan,
        &tiles,
        &frames,
        60.0,
        HardingGateMode::FailClosed,
        ColorimetryProfile::default(),
        Some((&wfs_req, "wfs64_dome.qac")),
        &out_dir,
    )
    .unwrap();

    assert_eq!(outcome.verified_master_sha256_hex, master_sha);
    assert!(outcome.cmaf_manifest_path.exists());
    assert_eq!(outcome.cmaf_manifest.schema, H6_CMAF_MANIFEST_SCHEMA);
    assert_eq!(outcome.cmaf_manifest.tiles.len(), 4);
    assert_eq!(outcome.cmaf_manifest.segments.len(), 1);
    assert_eq!(outcome.cmaf_manifest.segments[0].ftyp_brand, "cmfc");
    assert_eq!(outcome.qac_report.as_ref().unwrap().channel_count, 64);

    // Master bytes remain bit-for-bit untouched.
    assert_eq!(std::fs::read(&master_path).unwrap(), master_bytes);
}

#[test]
fn adversarial_negative_cases_fail_closed() {
    let sha = sample_master_sha();

    // 1. Zero dimensions & out-of-range / NaN overscan.
    let mut bad_req = H6MasterTopologyRequest {
        master_width: 0,
        master_height: 1080,
        tile_cols: 1,
        tile_rows: 1,
        host_count: 1,
        gpu_count: 1,
        display_count: 1,
        overscan_fraction: 0.05,
        master_sha256_hex: sha.clone(),
        workers: sample_workers(1, 1),
    };
    assert!(plan_h6_master_export(&bad_req).is_err());

    bad_req.master_width = 1920;
    bad_req.overscan_fraction = 0.30;
    assert!(plan_h6_master_export(&bad_req).is_err());
    bad_req.overscan_fraction = -0.01;
    assert!(plan_h6_master_export(&bad_req).is_err());
    bad_req.overscan_fraction = f32::NAN;
    assert!(plan_h6_master_export(&bad_req).is_err());

    // 2. Mutated Master fails SHA-256 immutability check.
    let dir = TempDirGuard::new("negative");
    let master_path = dir.path().join("master.hmc");
    std::fs::write(&master_path, b"original-master").unwrap();
    let expected = sha256_hex(b"original-master");
    std::fs::write(&master_path, b"mutated-master!").unwrap();
    assert!(verify_master_immutability(&master_path, &expected).is_err());

    // 3. Non-finite luminance in Harding gate.
    assert!(evaluate_harding_flash_gate(
        &[TemporalFrameStats {
            frame_index: 0,
            mean_relative_luma: f32::NAN,
            mean_red_chroma_delta: 0.0,
        }],
        24.0,
        HardingGateMode::FailClosed
    )
    .is_err());

    // 4. Invalid HOA order 0, WFS < 2 speakers, and forbidden static wind audio loop.
    assert!(QacSpatialLayout::HigherOrderAmbisonics { order: 0 }
        .validate_and_channel_count()
        .is_err());
    assert!(QacSpatialLayout::WaveFieldSynthesis {
        speaker_positions_m: vec![[1.0, 0.0, 0.0]],
    }
    .validate_and_channel_count()
    .is_err());

    let bad_qac = QacSpatialExportRequest {
        master_sha256_hex: sha,
        layout: QacSpatialLayout::HigherOrderAmbisonics { order: 1 },
        sample_rate_hz: 48_000,
        frame_count: 16,
        source_direction: [1.0, 0.0, 0.0],
        waveband: sample_full_spectrum_qac_waveband(),
        aero_envelope: sample_aero_envelope(),
        static_wind_loop_ref: Some("assets/wind_loop.wav".into()),
    };
    assert!(export_qac_spatial_master(&bad_qac, dir.path(), "bad.qac").is_err());
}
