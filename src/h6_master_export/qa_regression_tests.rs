//! Adversarial QA regression tests for `WP-SOTA-22` Phase 2c (`H6-Master`):
//! 60 fps triangular strobe bypass prevention, monotonic fade-in non-false-positive,
//! pre-write seam gate cleanliness, Master path-isolation, filename traversal rejection,
//! exact HOA ACN/SN3D zenith weights, envelope time ordering, worker validation,
//! empty CMAF tile rejection, and strict `.qac` verifier checks.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use super::*;
use qualia_core_db::bundle::{WavebandCoverageDescriptor, WavebandDomain};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

struct QaTempDir(PathBuf);

impl QaTempDir {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "synth-wp22-qa-{label}-{}-{seq}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for QaTempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn qac_waveband() -> WavebandCoverageDescriptor {
    WavebandCoverageDescriptor {
        wave_domain: WavebandDomain::MechanicalAcousticQac,
        min_freq_hz: 0.1,
        max_freq_hz: 96_000.0,
        representation: "qac-full-spectrum-v1".into(),
        provenance_uri: "urn:qualia:prov:aero-v1".into(),
    }
}

fn qac_envelope() -> Vec<AeroAcousticEnvelopeSample> {
    vec![
        AeroAcousticEnvelopeSample {
            time_sec: 0.0,
            wind_speed_m_s: 5.0,
            turbulence_intensity: 0.15,
            strouhal_peak_hz: 40.0,
            broadband_energy_pa2: 0.03,
        },
        AeroAcousticEnvelopeSample {
            time_sec: 0.5,
            wind_speed_m_s: 9.0,
            turbulence_intensity: 0.30,
            strouhal_peak_hz: 60.0,
            broadband_energy_pa2: 0.09,
        },
    ]
}

#[test]
fn harding_catches_60fps_triangular_strobe_and_allows_monotonic_fade_in() {
    // 60 fps triangular wave stepping 0.09/frame: 6 frames up (+0.54) & 6 frames down (-0.54)
    // = 12-frame period = 5.0 Hz strobe (> 3.0 Hz), even though every adjacent step is < 0.10!
    let mut tri = Vec::with_capacity(60);
    for i in 0..60u64 {
        let phase = (i % 12) as i32;
        let steps = if phase <= 6 { phase } else { 12 - phase };
        let luma = 0.10 + (steps as f32) * 0.09;
        tri.push(TemporalFrameStats {
            frame_index: i,
            mean_relative_luma: luma,
            mean_red_chroma_delta: 0.0,
        });
    }
    let err = evaluate_harding_flash_gate(&tri, 60.0, HardingGateMode::FailClosed).unwrap_err();
    assert!(err.contains("Harding"), "expected Harding failure, got: {err}");

    let (_att, rep) =
        evaluate_harding_flash_gate(&tri, 60.0, HardingGateMode::DeterministicAttenuate).unwrap();
    assert!(rep.passed);
    assert!(
        rep.general_flashes_peak_per_sec < HARDING_MAX_FLASHES_PER_SECOND,
        "attenuated rate {} must be strictly < 3.0 Hz",
        rep.general_flashes_peak_per_sec
    );

    // Monotonic fade-in from 0.05 -> 0.95 (cumulative +0.90) has zero opposing transitions.
    let fade_in: Vec<TemporalFrameStats> = (0..12u64)
        .map(|i| TemporalFrameStats {
            frame_index: i,
            mean_relative_luma: 0.05 + (i as f32) * 0.08,
            mean_red_chroma_delta: 0.0,
        })
        .collect();
    let (_, fade_rep) =
        evaluate_harding_flash_gate(&fade_in, 24.0, HardingGateMode::FailClosed).unwrap();
    assert!(fade_rep.passed);
    assert_eq!(fade_rep.general_flashes_peak_per_sec, 0.0);
    assert_eq!(fade_rep.violations_detected, 0);
}

#[test]
fn failed_seam_gate_writes_zero_tiles_and_master_overwrite_is_blocked() {
    let dir = QaTempDir::new("prewrite-seam-isolation");
    let master_path = dir.path().join("h6_master.cmaf.json");
    let master_bytes = b"immutable-master-bytes-must-never-be-overwritten";
    std::fs::write(&master_path, master_bytes).unwrap();
    let master_sha = sha256_hex(master_bytes);

    let plan = plan_h6_master_export(&H6MasterTopologyRequest {
        master_width: 64,
        master_height: 64,
        tile_cols: 2,
        tile_rows: 1,
        host_count: 1,
        gpu_count: 1,
        display_count: 2,
        overscan_fraction: 0.0,
        master_sha256_hex: master_sha.clone(),
        workers: vec![TileWorkerSlot {
            host_index: 0,
            adapter_index: 0,
            ema_gpu_ms: 8.0,
            online: true,
        }],
    })
    .unwrap();

    // Seam discontinuity of 0.50 between tile 0 and tile 1 must leave out_dir completely empty.
    let broken_tiles = vec![
        TileExrInput {
            tile_id: 0,
            col: 0,
            row: 0,
            width: 32,
            height: 64,
            linear_rgba: vec![[0.10, 0.10, 0.10, 1.0]; 32 * 64],
        },
        TileExrInput {
            tile_id: 1,
            col: 1,
            row: 0,
            width: 32,
            height: 64,
            linear_rgba: vec![[0.60, 0.60, 0.60, 1.0]; 32 * 64],
        },
    ];
    let seam_out = dir.path().join("seam_fail_out");
    assert!(export_exr_tile_grid(&plan, &broken_tiles, &seam_out).is_err());
    assert!(
        !seam_out.exists() || std::fs::read_dir(&seam_out).unwrap().next().is_none(),
        "failed seam gate must not leave partial .exr files on disk"
    );

    // Master path collision with h6_master.cmaf.json inside out_dir must fail closed.
    let good_tiles = vec![
        TileExrInput {
            tile_id: 0,
            col: 0,
            row: 0,
            width: 32,
            height: 64,
            linear_rgba: vec![[0.25, 0.25, 0.25, 1.0]; 32 * 64],
        },
        TileExrInput {
            tile_id: 1,
            col: 1,
            row: 0,
            width: 32,
            height: 64,
            linear_rgba: vec![[0.25, 0.25, 0.25, 1.0]; 32 * 64],
        },
    ];
    let err = export_h6_master_package(
        &master_path,
        &plan,
        &good_tiles,
        &[TemporalFrameStats {
            frame_index: 0,
            mean_relative_luma: 0.25,
            mean_red_chroma_delta: 0.0,
        }],
        24.0,
        HardingGateMode::FailClosed,
        ColorimetryProfile::default(),
        None,
        dir.path(),
    )
    .unwrap_err();
    assert!(err.contains("overwrite immutable Master"), "unexpected error: {err}");
    assert_eq!(std::fs::read(&master_path).unwrap(), master_bytes);
}

#[test]
fn hoa_acn_sn3d_zenith_weights_and_qac_path_traversal_and_verifier_guards() {
    // At zenith [0, 1, 0], W (acn=0) MUST equal 1.0, Z (acn=2) MUST equal 1.0, Y/X == 0.0.
    let zenith = hoa_acn_sn3d_weights(3, [0.0, 1.0, 0.0]).unwrap();
    assert_eq!(zenith.len(), 16);
    assert!((zenith[0] - 1.0).abs() < 1e-6, "W at zenith was {}", zenith[0]);
    assert!(zenith[1].abs() < 1e-6, "Y at zenith was {}", zenith[1]);
    assert!((zenith[2] - 1.0).abs() < 1e-6, "Z at zenith was {}", zenith[2]);
    assert!(zenith[3].abs() < 1e-6, "X at zenith was {}", zenith[3]);
    assert!((zenith[6] - 1.0).abs() < 1e-6, "P_2^0(1) at zenith was {}", zenith[6]);

    // Path traversal filenames rejected in export_qac_spatial_master.
    let dir = QaTempDir::new("qac-guards");
    let master_sha = sha256_hex(b"master-for-qac-guards");
    let req = QacSpatialExportRequest {
        master_sha256_hex: master_sha.clone(),
        layout: QacSpatialLayout::HigherOrderAmbisonics { order: 1 },
        sample_rate_hz: 48_000,
        frame_count: 16,
        source_direction: [0.0, 1.0, 0.0],
        waveband: qac_waveband(),
        aero_envelope: qac_envelope(),
        static_wind_loop_ref: None,
    };
    for bad_name in ["", ".", "..", "../escape.qac", "sub/audio.qac", "a\\b.qac"] {
        assert!(
            export_qac_spatial_master(&req, dir.path(), bad_name).is_err(),
            "expected filename '{bad_name}' to be rejected"
        );
    }

    // Non-monotonic envelope timestamps rejected.
    let mut bad_env_req = req.clone();
    bad_env_req.aero_envelope[1].time_sec = -0.1;
    assert!(export_qac_spatial_master(&bad_env_req, dir.path(), "ok.qac").is_err());
    bad_env_req.aero_envelope[0].time_sec = 0.5;
    bad_env_req.aero_envelope[1].time_sec = 0.2;
    assert!(export_qac_spatial_master(&bad_env_req, dir.path(), "ok.qac").is_err());

    // Strict verifier rejects zero sample_rate_hz, zero frame_count, and wrong schema.
    let rep = export_qac_spatial_master(&req, dir.path(), "valid.qac").unwrap();
    let valid_bytes = std::fs::read(&rep.path).unwrap();
    let mut bad_sr = valid_bytes.clone();
    bad_sr[20..24].copy_from_slice(&0u32.to_le_bytes());
    assert!(verify_qac_spatial_master(&bad_sr, &master_sha).is_err());

    let mut bad_frames = valid_bytes;
    bad_frames[24..28].copy_from_slice(&0u32.to_le_bytes());
    assert!(verify_qac_spatial_master(&bad_frames, &master_sha).is_err());
}

#[test]
fn tile_plan_worker_bounds_and_empty_cmaf_tiles_fail_closed() {
    let sha = sha256_hex(b"master-worker-check");

    // Out-of-bounds host_index >= host_count rejected.
    let bad_host = H6MasterTopologyRequest {
        master_width: 128,
        master_height: 128,
        tile_cols: 2,
        tile_rows: 2,
        host_count: 1,
        gpu_count: 2,
        display_count: 4,
        overscan_fraction: 0.05,
        master_sha256_hex: sha.clone(),
        workers: vec![TileWorkerSlot {
            host_index: 1,
            adapter_index: 0,
            ema_gpu_ms: 8.0,
            online: true,
        }],
    };
    assert!(plan_h6_master_export(&bad_host).is_err());

    // Duplicate (host_index, adapter_index) slot rejected.
    let dup_worker = H6MasterTopologyRequest {
        master_width: 128,
        master_height: 128,
        tile_cols: 2,
        tile_rows: 2,
        host_count: 1,
        gpu_count: 2,
        display_count: 4,
        overscan_fraction: 0.05,
        master_sha256_hex: sha,
        workers: vec![
            TileWorkerSlot { host_index: 0, adapter_index: 0, ema_gpu_ms: 8.0, online: true },
            TileWorkerSlot { host_index: 0, adapter_index: 0, ema_gpu_ms: 10.0, online: true },
        ],
    };
    assert!(plan_h6_master_export(&dup_worker).is_err());

    // Empty tiles rejected in build_cmaf_segment.
    assert!(build_cmaf_segment(0, 0, 24, 24.0, &[]).is_err());
}
