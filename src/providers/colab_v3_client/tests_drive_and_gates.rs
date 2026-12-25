// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::drive_queue::verify_and_optionally_persist_artifact;
use super::http_helpers::now_epoch_secs;
use super::test_harness::{
    build_real_two_shot_manifest, render_analytical_sphere_exr, TempDirGuard,
};
use super::*;
use serde_json::json;
use std::fs;

#[test]
fn drive_queue_round_trip_with_checkpoints_and_blake3_verification() {
    let drive_root = TempDirGuard::new("colab-v3-dq-root");
    let dest_dir = TempDirGuard::new("colab-v3-dq-dest");
    let manifest = build_real_two_shot_manifest(
        "story-v3-dq-01",
        ColabV3Routine::Cg3dScenePathTraceWave,
        ColabHardwareProfileV3::ProfileA2A100H100,
    );

    let pending_job_json =
        submit_to_drive_queue(drive_root.path(), &manifest).expect("submit_to_drive_queue");
    assert!(pending_job_json.is_file());

    let poll1 =
        poll_drive_queue_receipt(drive_root.path(), &manifest.job_id).expect("poll pending");
    assert_eq!(poll1.queue_state, DriveQueueJobState::Pending);
    assert!(poll1.status.is_none());

    // Simulate worker pickup + shot 1 checkpoint under queue/running + queue/checkpoints
    let queue_base = drive_root.path().join("queue");
    fs::remove_dir_all(queue_base.join("pending").join(&manifest.job_id)).unwrap();
    fs::create_dir_all(queue_base.join("running").join(&manifest.job_id)).unwrap();
    let cp_dir = queue_base.join("checkpoints").join(&manifest.job_id);
    fs::create_dir_all(&cp_dir).unwrap();

    let exr1 = render_analytical_sphere_exr(1, 1);
    let exr1_b3 = compute_blake3_hex(&exr1);
    let exr1_s256 = compute_sha256_hex(&exr1);
    let cp1 = ShotCheckpointV3 {
        schema: COLAB_SHOT_CHECKPOINT_SCHEMA_V3.into(),
        job_id: manifest.job_id.clone(),
        routine: manifest.routine,
        scene_index: 1,
        shot_index: 1,
        duration_flicks: manifest.shots[0].duration_flicks,
        guide_blake3: manifest.shots[0].guide_blake3.clone(),
        model_id: manifest.model_id.clone(),
        model_sha256: compute_sha256_hex(manifest.model_id.as_bytes()),
        stage: ColabWaveStageV3::VideoCgShotSynthesis,
        artifact_filename: "shot_01_001.exr".into(),
        artifact_blake3: exr1_b3.clone(),
        artifact_sha256: Some(exr1_s256.clone()),
        artifact_bytes: exr1.len() as u64,
        status: ShotCheckpointState::Completed,
        completed_at_epoch_s: now_epoch_secs(),
        nvml_measured_joules: Some(500.0),
    };
    fs::write(
        cp_dir.join(cp1.filename()),
        serde_json::to_vec_pretty(&cp1).unwrap(),
    )
    .unwrap();

    let poll2 =
        poll_drive_queue_receipt(drive_root.path(), &manifest.job_id).expect("poll running");
    assert_eq!(poll2.queue_state, DriveQueueJobState::Running);
    assert_eq!(poll2.checkpoints.len(), 1);
    assert_eq!(poll2.checkpoints[0].filename(), "shot_01_001.checkpoint.json");

    // Simulate completion into queue/completed/{job_id}/
    fs::remove_dir_all(queue_base.join("running").join(&manifest.job_id)).unwrap();
    let completed_dir = queue_base.join("completed").join(&manifest.job_id);
    fs::create_dir_all(&completed_dir).unwrap();
    let exr2 = render_analytical_sphere_exr(1, 2);
    let exr2_b3 = compute_blake3_hex(&exr2);
    let exr2_s256 = compute_sha256_hex(&exr2);
    fs::write(completed_dir.join("shot_01_001.exr"), &exr1).unwrap();
    fs::write(completed_dir.join("shot_01_002.exr"), &exr2).unwrap();

    let final_status = ColabWaveV3JobStatus {
        schema: COLAB_JOB_STATUS_SCHEMA_V3.into(),
        job_id: manifest.job_id.clone(),
        routine: manifest.routine,
        hardware_profile: manifest.hardware_profile,
        status: ColabWaveV3JobState::Completed,
        current_stage: Some(ColabWaveStageV3::HardingR128SentinelGate),
        stage_checkpoints: Vec::new(),
        shot_checkpoints: vec![cp1],
        artifacts: vec![
            ColabWaveV3ArtifactReceipt {
                schema: COLAB_ARTIFACT_RECEIPT_SCHEMA_V3.into(),
                job_id: manifest.job_id.clone(),
                role: "story_shot_exr".into(),
                filename: "shot_01_001.exr".into(),
                bytes: exr1.len() as u64,
                blake3: Some(exr1_b3),
                sha256: exr1_s256,
                scene_index: Some(1),
                shot_index: Some(1),
                verified_at_epoch_s: None,
                local_path: None,
            },
            ColabWaveV3ArtifactReceipt {
                schema: COLAB_ARTIFACT_RECEIPT_SCHEMA_V3.into(),
                job_id: manifest.job_id.clone(),
                role: "story_shot_exr".into(),
                filename: "shot_01_002.exr".into(),
                bytes: exr2.len() as u64,
                blake3: Some(exr2_b3),
                sha256: exr2_s256,
                scene_index: Some(1),
                shot_index: Some(2),
                verified_at_epoch_s: None,
                local_path: None,
            },
        ],
        resumed_shots: 1,
        synthesized_shots: 1,
        total_shots: 2,
        mechanical_gate: Some(ColabWaveV3MechanicalGate {
            gate_id: "gate_story_v3".into(),
            passed: true,
            prolog_sentinel_42mib_zero_heap_verified: true,
            peak_sentinel_arena_bytes: 10 * 1024 * 1024,
            harding_max_flash_hz: 1.5,
            ebu_r128_integrated_lufs: -23.0,
            sanctuary_zero_taint_verified: true,
            webgl2_texture_units_used: Some(11),
            whole_file_crc32c_verified: true,
            nvml_measured_joules: Some(980.0),
        }),
        error: None,
        updated_at_epoch_s: now_epoch_secs(),
    };
    fs::write(
        completed_dir.join("receipt.json"),
        serde_json::to_vec_pretty(&final_status).unwrap(),
    )
    .unwrap();

    let dq_client = ColabWaveV3Client::drive_queue_only(drive_root.path()).expect("dq client");
    let poll3 = dq_client
        .poll_drive_queue_receipt(drive_root.path(), &manifest.job_id)
        .expect("poll completed");
    assert_eq!(poll3.queue_state, DriveQueueJobState::Completed);
    let status3 = poll3.status.expect("completed status");

    let collected = dq_client
        .collect_drive_queue_artifacts(drive_root.path(), &status3, dest_dir.path())
        .expect("collect verified artifacts");
    assert_eq!(collected.len(), 2);
    assert!(dest_dir.path().join("shot_01_001.exr").is_file());
    assert!(dest_dir.path().join("shot_01_002.exr").is_file());

    // Tamper completed artifact on disk -> fail closed on BLAKE3 mismatch
    let mut tampered = exr2;
    tampered[0] ^= 0xAA;
    fs::write(completed_dir.join("shot_01_002.exr"), &tampered).unwrap();
    let fail_dir = TempDirGuard::new("colab-v3-dq-fail");
    let tamper_err = dq_client
        .collect_drive_queue_artifacts(drive_root.path(), &status3, fail_dir.path())
        .expect_err("tampered Drive artifact must fail BLAKE3 verification");
    assert!(matches!(
        tamper_err,
        ColabV3ClientError::Blake3DigestMismatch { .. }
    ));
}

#[test]
fn ebu_r128_gate_checkpoint_model_sha256_and_optional_blake3_receipt() {
    let mut gate = ColabWaveV3MechanicalGate {
        gate_id: "gate_story_v3".into(),
        passed: true,
        prolog_sentinel_42mib_zero_heap_verified: true,
        peak_sentinel_arena_bytes: 8 * 1024 * 1024,
        harding_max_flash_hz: 1.8,
        ebu_r128_integrated_lufs: -23.0,
        sanctuary_zero_taint_verified: true,
        webgl2_texture_units_used: Some(10),
        whole_file_crc32c_verified: true,
        nvml_measured_joules: Some(120.0),
    };
    assert!(gate.verify_pass().is_ok());

    for ok_lufs in [-24.0, -23.0, -22.0] {
        gate.ebu_r128_integrated_lufs = ok_lufs;
        assert!(gate.verify_pass().is_ok(), "LUFS {ok_lufs} should pass");
    }
    for bad_lufs in [-24.1, -21.9, f64::NAN, f64::NEG_INFINITY, f64::INFINITY] {
        gate.ebu_r128_integrated_lufs = bad_lufs;
        assert!(
            matches!(
                gate.verify_pass(),
                Err(ColabV3ClientError::ConsentOrSafetyRejected(_))
            ),
            "LUFS {bad_lufs} must fail closed"
        );
    }

    let exr = render_analytical_sphere_exr(1, 1);
    let mut cp = ShotCheckpointV3 {
        schema: COLAB_SHOT_CHECKPOINT_SCHEMA_V3.into(),
        job_id: "story-v3-cp-check".into(),
        routine: ColabV3Routine::LinearVideoDiffusionShotWave,
        scene_index: 1,
        shot_index: 1,
        duration_flicks: COLAB_V3_FLICKS_PER_SECOND,
        guide_blake3: compute_blake3_hex(&exr),
        model_id: "wan2_2_i2v_14b".into(),
        model_sha256: compute_sha256_hex(b"wan2_2_i2v_14b"),
        stage: ColabWaveStageV3::VideoCgShotSynthesis,
        artifact_filename: "shot_01_001.exr".into(),
        artifact_blake3: compute_blake3_hex(&exr),
        artifact_sha256: Some(compute_sha256_hex(&exr)),
        artifact_bytes: exr.len() as u64,
        status: ShotCheckpointState::Completed,
        completed_at_epoch_s: now_epoch_secs(),
        nvml_measured_joules: None,
    };
    assert!(cp.validate("story-v3-cp-check").is_ok());
    for bad_model_sha in [
        "".to_owned(),
        "etalon-render-native".to_owned(),
        "0".repeat(64),
        "deadbeef".repeat(8),
        "55aa00412301a14bcdef0123456789abcdef0123456789abcdef012345678901".to_owned(),
    ] {
        cp.model_sha256 = bad_model_sha.clone();
        assert!(
            matches!(
                cp.validate("story-v3-cp-check"),
                Err(ColabV3ClientError::InvalidDigest(_))
            ),
            "placeholder model_sha256 `{bad_model_sha}` must fail closed"
        );
    }

    // Python worker interop: artifact receipt with `blake3: null` and valid `sha256`
    let py_json = json!({
        "role": "story_wave_v3_artifact",
        "filename": "shot_01_001.exr",
        "sha256": compute_sha256_hex(&exr),
        "blake3": null,
        "bytes": exr.len()
    });
    let receipt: ColabWaveV3ArtifactReceipt =
        serde_json::from_value(py_json).expect("deserialize receipt with blake3=null");
    assert!(receipt.blake3.is_none());
    assert!(receipt
        .validate("story-v3-cp-check", COLAB_V3_MAX_ARTIFACT_BYTES)
        .is_ok());
    let verified =
        verify_and_optionally_persist_artifact(&receipt, "story-v3-cp-check", exr.clone(), None)
            .expect("sha256-only receipt verifies cleanly");
    assert_eq!(verified.computed_sha256, receipt.sha256);

    let mut bad_exr = exr;
    bad_exr[0] ^= 0x55;
    assert!(matches!(
        verify_and_optionally_persist_artifact(&receipt, "story-v3-cp-check", bad_exr, None),
        Err(ColabV3ClientError::Sha256DigestMismatch { .. })
    ));
}
