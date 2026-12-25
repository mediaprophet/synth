// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::http_helpers::now_epoch_secs;
use super::routines::decode_hex_bytes;
use super::test_harness::{
    build_real_two_shot_manifest, encode_hex_lower, sign_living_actor_consent_hex,
    LoopbackServerGuard, TempDirGuard,
};
use super::*;
use etalon_render::studio_story::studio_previs::decode_openexr2_header_channels;
use qualia_core_db::story_bible::{
    CONSENT_SCOPE_EXTERNAL_BURST, CONSENT_SCOPE_LIKENESS_RENDER,
};
use serde_json::json;

#[test]
fn protocol_constants_routines_stages_and_hardware_routing_v3() {
    assert_eq!(COLAB_WAVE_SCHEMA_V3, "synth.colab-wave/v3");
    assert_eq!(COLAB_DEFAULT_PORT_V3, 8099);
    assert_eq!(COLAB_V3_CANONICAL_ROUTINES.len(), 5);
    assert_eq!(COLAB_WAVE_STAGES_V3.len(), 8);
    assert_eq!(
        ShotCheckpointV3::checkpoint_filename(1, 7),
        "shot_01_007.checkpoint.json"
    );

    for routine in COLAB_V3_CANONICAL_ROUTINES {
        assert!(ColabV3Routine::parse(routine).is_ok(), "routine {routine}");
        assert!(validate_routine_against_hardware_profile_v3(
            routine,
            ColabHardwareProfileV3::ProfileA1L4,
            None
        )
        .is_ok());
        assert!(validate_routine_against_hardware_profile_v3(
            routine,
            ColabHardwareProfileV3::ProfileA2A100H100,
            None
        )
        .is_ok());
        assert!(matches!(
            validate_routine_against_hardware_profile_v3(
                routine,
                ColabHardwareProfileV3::ProfileBHighRamQ42,
                None
            ),
            Err(ColabV3ClientError::HardwareRoutingRejected(_))
        ));
        assert!(matches!(
            validate_routine_against_hardware_profile_v3(
                routine,
                ColabHardwareProfileV3::ProfileCTpuJax,
                None
            ),
            Err(ColabV3ClientError::HardwareRoutingRejected(_))
        ));
    }

    let cinema_80gb = json!({ "require_cinema_master_80gb": true });
    assert!(matches!(
        validate_routine_against_hardware_profile_v3(
            ROUTINE_LINEAR_VIDEO_DIFFUSION_SHOT_WAVE,
            ColabHardwareProfileV3::ProfileA1L4,
            Some(&cinema_80gb)
        ),
        Err(ColabV3ClientError::HardwareRoutingRejected(_))
    ));
    assert!(validate_routine_against_hardware_profile_v3(
        ROUTINE_LINEAR_VIDEO_DIFFUSION_SHOT_WAVE,
        ColabHardwareProfileV3::ProfileA2A100H100,
        Some(&cinema_80gb)
    )
    .is_ok());

    assert!(validate_routine_against_hardware_profile_v3(
        "ontology_compile_q42",
        ColabHardwareProfileV3::ProfileBHighRamQ42,
        None
    )
    .is_ok());
    assert!(validate_routine_against_hardware_profile_v3(
        "multiscale_sim_bake_wave",
        ColabHardwareProfileV3::ProfileCTpuJax,
        Some(&json!({ "strata_layer": "L6QuantumPhysics", "execution_engine": "openxla" }))
    )
    .is_ok());
}

#[test]
fn loopback_http_submit_poll_resume_and_blake3_verified_artifact_download() {
    let token = "tok_colab_v3_0x55_loopback_secret";
    let server = LoopbackServerGuard::start(token, true, None, None);
    let client = ColabWaveV3Client::new(&server.endpoint_url, token).expect("client");

    // Ensure Debug output never leaks the Bearer token.
    let dbg_str = format!("{client:?}");
    assert!(!dbg_str.contains(token));
    assert!(dbg_str.contains("[REDACTED]"));

    let manifest = build_real_two_shot_manifest(
        "story-v3-http-01",
        ColabV3Routine::LinearVideoDiffusionShotWave,
        ColabHardwareProfileV3::ProfileA1L4,
    );

    let submitted = client.submit_manifest(&manifest).expect("POST /v3/jobs");
    assert_eq!(submitted.status, ColabWaveV3JobState::Preempted);
    assert_eq!(submitted.shot_checkpoints.len(), 1);
    assert_eq!(
        submitted.shot_checkpoints[0].filename(),
        "shot_01_001.checkpoint.json"
    );

    let polled_mid = client
        .poll_job_status(&manifest.job_id)
        .expect("GET /v3/jobs/{id}");
    assert_eq!(polled_mid.status, ColabWaveV3JobState::Preempted);

    let resumed = client
        .resume_from_checkpoints(&manifest.job_id, &polled_mid.shot_checkpoints, None)
        .expect("POST /v3/jobs/{id}/resume");
    assert_eq!(resumed.status, ColabWaveV3JobState::Completed);
    assert_eq!(resumed.resumed_shots, 1);
    assert_eq!(resumed.synthesized_shots, 1);
    assert_eq!(resumed.stage_checkpoints.len(), 8);
    assert_eq!(resumed.artifacts.len(), 2);

    let polled_done = client
        .poll_job_status(&manifest.job_id)
        .expect("GET /v3/jobs/{id} final");
    assert_eq!(polled_done.status, ColabWaveV3JobState::Completed);

    let temp_dir = TempDirGuard::new("colab-v3-http-dl");
    let downloaded = client
        .download_all_verified_artifacts(&polled_done, temp_dir.path())
        .expect("GET /v3/jobs/{id}/artifacts/...");
    assert_eq!(downloaded.len(), 2);

    for item in &downloaded {
        assert_eq!(
            Some(item.computed_blake3.as_str()),
            item.receipt.blake3.as_deref()
        );
        assert_eq!(item.computed_sha256, item.receipt.sha256);
        let local_p = item.receipt.local_path.as_ref().expect("local_path");
        assert!(local_p.is_file());
        let (w, h, channels) =
            decode_openexr2_header_channels(&item.bytes).expect("valid OpenEXR 2.0 AOV6");
        assert_eq!((w, h), (64, 64));
        assert!(channels.iter().any(|c| c == "DepthZ"));
    }

    let recorded = server.state.lock().expect("server state");
    assert!(recorded.requests.iter().all(|r| r.auth_ok));
    let paths: Vec<String> = recorded
        .requests
        .iter()
        .map(|r| format!("{} {}", r.method, r.path))
        .collect();
    assert_eq!(
        paths,
        vec![
            "POST /v3/jobs",
            "GET /v3/jobs/story-v3-http-01",
            "POST /v3/jobs/story-v3-http-01/resume",
            "GET /v3/jobs/story-v3-http-01",
            "GET /v3/jobs/story-v3-http-01/artifacts/shot_01_001.exr",
            "GET /v3/jobs/story-v3-http-01/artifacts/shot_01_002.exr",
        ]
    );
}

#[test]
fn fail_closed_bearer_auth_non_2xx_and_blake3_mismatch() {
    // Missing Bearer token fails closed
    assert!(matches!(
        ColabWaveV3Client::new("http://127.0.0.1:8099", ""),
        Err(ColabV3ClientError::MissingBearerToken)
    ));
    assert!(matches!(
        ColabWaveV3Client::new("http://127.0.0.1:8099", "   "),
        Err(ColabV3ClientError::MissingBearerToken)
    ));
    // Remote plain HTTP fails closed
    assert!(matches!(
        ColabWaveV3Client::new("http://remote-worker.example.com:8099", "tok_0x55"),
        Err(ColabV3ClientError::InvalidEndpointUrl(_))
    ));
    // Loopback :8099 endpoint URL constructs cleanly
    let ok_8099 = ColabWaveV3Client::new("http://127.0.0.1:8099", "tok_0x55").expect("8099");
    assert_eq!(ok_8099.endpoint_url(), Some("http://127.0.0.1:8099"));

    // Wrong Bearer token -> 401 fail closed without leaking token
    let server_401 = LoopbackServerGuard::start("expected_secret_token", false, None, None);
    let wrong_secret = "wrong_bearer_secret";
    let bad_auth_client =
        ColabWaveV3Client::new(&server_401.endpoint_url, wrong_secret).expect("client");
    let manifest = build_real_two_shot_manifest(
        "story-v3-auth-fail",
        ColabV3Routine::Cg3dScenePathTraceWave,
        ColabHardwareProfileV3::ProfileA2A100H100,
    );
    let err_401 = bad_auth_client
        .submit_manifest(&manifest)
        .expect_err("wrong Bearer must fail closed with 401");
    assert!(matches!(
        err_401,
        ColabV3ClientError::HttpStatus { status: 401, .. }
    ));
    assert!(!err_401.to_string().contains(wrong_secret));

    // Non-2xx (503 Service Unavailable) -> fail closed
    let server_503 = LoopbackServerGuard::start("tok_503", false, Some(503), None);
    let client_503 = ColabWaveV3Client::new(&server_503.endpoint_url, "tok_503").expect("c503");
    let err_503 = client_503
        .submit_manifest(&manifest)
        .expect_err("503 must fail closed");
    assert!(matches!(
        err_503,
        ColabV3ClientError::HttpStatus { status: 503, .. }
    ));

    // BLAKE3 mismatch on downloaded artifact -> fail closed and never write destination file
    let server_tamper =
        LoopbackServerGuard::start("tok_tamper", false, None, Some("shot_01_001.exr"));
    let client_tamper =
        ColabWaveV3Client::new(&server_tamper.endpoint_url, "tok_tamper").expect("c_tamper");
    let m_tamper = build_real_two_shot_manifest(
        "story-v3-tamper",
        ColabV3Routine::HybridPlateAndCgCompositeWave,
        ColabHardwareProfileV3::ProfileA2A100H100,
    );
    let st = client_tamper.submit_manifest(&m_tamper).expect("submit");
    let dl_dir = TempDirGuard::new("colab-v3-tamper-dl");
    let tamper_err = client_tamper
        .download_all_verified_artifacts(&st, dl_dir.path())
        .expect_err("corrupted artifact bytes must fail BLAKE3 verification");
    assert!(matches!(
        tamper_err,
        ColabV3ClientError::Blake3DigestMismatch { .. }
    ));
    assert!(!dl_dir.path().join("shot_01_001.exr").exists());
}

#[test]
fn fail_closed_sanctuary_taint_and_consent_and_harding_rejection() {
    let server = LoopbackServerGuard::start("tok_sanctuary", false, None, None);
    let client = ColabWaveV3Client::new(&server.endpoint_url, "tok_sanctuary").expect("client");
    let dq_dir = TempDirGuard::new("colab-v3-tainted-dq");

    // 1. Manifest-level sanctuary_tainted_local_only = true -> rejected before HTTP or Drive egress
    let mut tainted_manifest = build_real_two_shot_manifest(
        "story-v3-tainted-top",
        ColabV3Routine::NarrativeStoryboardAndGuideWave,
        ColabHardwareProfileV3::ProfileA1L4,
    );
    tainted_manifest.sanctuary_tainted_local_only = true;
    assert!(matches!(
        client.submit_manifest(&tainted_manifest),
        Err(ColabV3ClientError::SanctuaryTainted(_))
    ));
    assert!(matches!(
        submit_to_drive_queue(dq_dir.path(), &tainted_manifest),
        Err(ColabV3ClientError::SanctuaryTainted(_))
    ));

    // 2. Shot-level sanctuary_tainted_local_only = true -> rejected fail closed
    let mut tainted_shot = build_real_two_shot_manifest(
        "story-v3-tainted-shot",
        ColabV3Routine::LinearVideoDiffusionShotWave,
        ColabHardwareProfileV3::ProfileA1L4,
    );
    tainted_shot.shots[1].sanctuary_tainted_local_only = true;
    assert!(matches!(
        client.submit_manifest(&tainted_shot),
        Err(ColabV3ClientError::SanctuaryTainted(_))
    ));

    // 3. Embedded TaintedLocalOnly inside params -> rejected fail closed
    let mut tainted_params = build_real_two_shot_manifest(
        "story-v3-tainted-params",
        ColabV3Routine::SonicDialogueFoleyScoreWave,
        ColabHardwareProfileV3::ProfileA1L4,
    );
    tainted_params.params = json!({
        "epistemic_scope": { "classification": "TaintedLocalOnly" }
    });
    assert!(matches!(
        client.submit_manifest(&tainted_params),
        Err(ColabV3ClientError::SanctuaryTainted(_))
    ));

    // 4. Resume with Sanctuary taint in extra_params -> rejected fail closed
    assert!(matches!(
        client.resume_from_checkpoints(
            "story-v3-resume-taint",
            &[],
            Some(json!({ "sanctuary_tainted_local_only": true }))
        ),
        Err(ColabV3ClientError::SanctuaryTainted(_))
    ));

    // Zero HTTP requests reached the remote server across all 4 rejected Sanctuary cases!
    assert_eq!(server.state.lock().expect("state").requests.len(), 0);

    // 5. Missing ML-DSA-87 consent on living person -> rejected fail closed
    let mut missing_mldsa = build_real_two_shot_manifest(
        "story-v3-no-mldsa87",
        ColabV3Routine::SonicDialogueFoleyScoreWave,
        ColabHardwareProfileV3::ProfileA1L4,
    );
    missing_mldsa.characters[0].qecp_ml_dsa_87_verified = false;
    assert!(matches!(
        client.submit_manifest(&missing_mldsa),
        Err(ColabV3ClientError::ConsentOrSafetyRejected(_))
    ));

    // 5b. Missing cryptographic wire bundle even with true caller booleans -> MUST fail closed
    let mut booleans_only = build_real_two_shot_manifest(
        "story-v3-booleans-only",
        ColabV3Routine::LinearVideoDiffusionShotWave,
        ColabHardwareProfileV3::ProfileA1L4,
    );
    booleans_only.characters[0].qecp_consent_wire_hex = None;
    assert!(matches!(
        client.submit_manifest(&booleans_only),
        Err(ColabV3ClientError::ConsentOrSafetyRejected(_))
    ));

    // 5c. Tampered ML-DSA-87 byte inside signed consent wire -> MUST fail closed
    let mut forged_pq = build_real_two_shot_manifest(
        "story-v3-forged-pq",
        ColabV3Routine::LinearVideoDiffusionShotWave,
        ColabHardwareProfileV3::ProfileA1L4,
    );
    let mut wire_bytes = decode_hex_bytes(
        forged_pq.characters[0]
            .qecp_consent_wire_hex
            .as_deref()
            .unwrap(),
        "test",
    )
    .unwrap();
    wire_bytes[2700] ^= 0xFF;
    forged_pq.characters[0].qecp_consent_wire_hex = Some(encode_hex_lower(&wire_bytes));
    forged_pq.characters[0].qecp_bundle_blake3 = Some(compute_blake3_hex(&wire_bytes));
    assert!(matches!(
        client.submit_manifest(&forged_pq),
        Err(ColabV3ClientError::ConsentOrSafetyRejected(_))
    ));

    // 5d. Tampered Ed25519 byte inside signed consent wire -> MUST fail closed
    let mut forged_ed = build_real_two_shot_manifest(
        "story-v3-forged-ed",
        ColabV3Routine::LinearVideoDiffusionShotWave,
        ColabHardwareProfileV3::ProfileA1L4,
    );
    let mut wire_bytes_ed = decode_hex_bytes(
        forged_ed.characters[0]
            .qecp_consent_wire_hex
            .as_deref()
            .unwrap(),
        "test",
    )
    .unwrap();
    wire_bytes_ed[7350] ^= 0xFF;
    forged_ed.characters[0].qecp_consent_wire_hex = Some(encode_hex_lower(&wire_bytes_ed));
    forged_ed.characters[0].qecp_bundle_blake3 = Some(compute_blake3_hex(&wire_bytes_ed));
    assert!(matches!(
        client.submit_manifest(&forged_ed),
        Err(ColabV3ClientError::ConsentOrSafetyRejected(_))
    ));

    // 5e. Signed bundle with revoked=true or missing CONSENT_SCOPE_EXTERNAL_BURST -> MUST fail closed
    let mut revoked_signed = build_real_two_shot_manifest(
        "story-v3-revoked-signed",
        ColabV3Routine::LinearVideoDiffusionShotWave,
        ColabHardwareProfileV3::ProfileA1L4,
    );
    let (rev_hex, rev_b3) = sign_living_actor_consent_hex(
        "Actor_001",
        &revoked_signed.project_did,
        true,
        now_epoch_secs().saturating_add(86_400),
        CONSENT_SCOPE_LIKENESS_RENDER | CONSENT_SCOPE_EXTERNAL_BURST,
    );
    revoked_signed.characters[0].qecp_consent_wire_hex = Some(rev_hex);
    revoked_signed.characters[0].qecp_bundle_blake3 = Some(rev_b3);
    assert!(matches!(
        client.submit_manifest(&revoked_signed),
        Err(ColabV3ClientError::ConsentOrSafetyRejected(_))
    ));

    let mut no_burst_scope = build_real_two_shot_manifest(
        "story-v3-no-burst-scope",
        ColabV3Routine::LinearVideoDiffusionShotWave,
        ColabHardwareProfileV3::ProfileA1L4,
    );
    let (nobs_hex, nobs_b3) = sign_living_actor_consent_hex(
        "Actor_001",
        &no_burst_scope.project_did,
        false,
        now_epoch_secs().saturating_add(86_400),
        CONSENT_SCOPE_LIKENESS_RENDER,
    );
    no_burst_scope.characters[0].qecp_consent_wire_hex = Some(nobs_hex);
    no_burst_scope.characters[0].qecp_bundle_blake3 = Some(nobs_b3);
    assert!(matches!(
        client.submit_manifest(&no_burst_scope),
        Err(ColabV3ClientError::ConsentOrSafetyRejected(_))
    ));

    // 6. Harding flash violation (>= 3.0 Hz) -> rejected fail closed
    let mut bad_harding = build_real_two_shot_manifest(
        "story-v3-bad-harding",
        ColabV3Routine::LinearVideoDiffusionShotWave,
        ColabHardwareProfileV3::ProfileA1L4,
    );
    bad_harding.max_flash_hz = 3.2;
    assert!(matches!(
        client.submit_manifest(&bad_harding),
        Err(ColabV3ClientError::ConsentOrSafetyRejected(_))
    ));
}
