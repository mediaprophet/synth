// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

#[test]
fn manifest_pins_parses_and_pins_etalon_003_and_qapc() {
    let pins = load_and_verify_toolchain_pins().expect("manifest-pins.json must parse cleanly");
    assert_eq!(pins.schema, "synth.colab-toolchain-pins/v1");
    assert_eq!(pins.cache_root, "/content/drive/MyDrive/Synth-Colab-Ultra/cache/bin/");
    assert_eq!(pins.target_triple, "x86_64-unknown-linux-gnu");
    assert!(pins.qecp_verification.require_sha256);
    assert!(pins.qecp_verification.require_qecp_signature);
    assert!(pins.qecp_verification.algorithm.contains("Ed25519"));
    assert!(pins.qecp_verification.algorithm.contains("ML-DSA-87"));

    let etalon_pin = pins
        .binaries
        .iter()
        .find(|b| b.id == "etalon-gate-validator")
        .expect("etalon-gate-validator pin");
    assert_eq!(etalon_pin.version, "0.0.3");
    for feat in ["cuda", "wgsl-forge-cuda", "coopmat", "vulkan", "RAY_QUERY", "nvml"] {
        assert!(
            etalon_pin.features.iter().any(|f| f == feat),
            "missing feature {feat}"
        );
    }

    for id in ["synth", "qualia-core-db", "vibescript-abi", "qapc"] {
        assert!(
            pins.binaries.iter().any(|b| b.id == id),
            "missing pinned component {id}"
        );
    }

    let report = dispatch(
        None,
        ColabArg {
            action: Some("toolchain_pins".into()),
            ..Default::default()
        },
    )
    .expect("action=toolchain_pins must succeed");
    assert_eq!(report["valid"], true);
    assert_eq!(report["schema"], "synth.colab-toolchain-pins-report/v1");
}

#[test]
fn hardware_profile_routing_enforces_tpu_and_high_ram_cpu_boundaries() {
    // Profile C (Google TPU OpenXLA-only) MUST reject 3D / CUDA / Vulkan / O-Voxel
    assert!(validate_routine_against_hardware_profile(
        "domain_3d_master_wave",
        ColabHardwareProfile::ProfileCGoogleTpuOpenxla,
        None,
    )
    .is_err());

    assert!(validate_routine_against_hardware_profile(
        "trellis2_image_to_3d",
        ColabHardwareProfile::ProfileCGoogleTpuOpenxla,
        None,
    )
    .is_err());

    assert!(validate_routine_against_hardware_profile(
        "multiscale_sim_bake_wave",
        ColabHardwareProfile::ProfileCGoogleTpuOpenxla,
        Some(&json!({
            "strata_layer": "L6QuantumPhysics",
            "execution_engine": "openxla",
            "require_vulkan_ray_query": true
        })),
    )
    .is_err());

    // Profile C ADMITS pure dense OpenXLA L6QuantumPhysics batch jobs
    let tpu_ok = validate_routine_against_hardware_profile(
        "multiscale_sim_bake_wave",
        ColabHardwareProfile::ProfileCGoogleTpuOpenxla,
        Some(&json!({
            "strata_layer": "L6QuantumPhysics",
            "execution_engine": "openxla",
            "require_vulkan_ray_query": false,
            "require_cuda": false
        })),
    )
    .expect("Profile C must admit pure dense OpenXLA L6QuantumPhysics batch jobs");
    assert!(tpu_ok.allowed);

    // Profile B (High-RAM CPU) ADMITS ontology_factory_wave and rejects 3D GPU waves
    let cpu_ok = validate_routine_against_hardware_profile(
        "ontology_factory_wave",
        ColabHardwareProfile::ProfileBHighRamCpu,
        None,
    )
    .expect("Profile B must admit ontology_factory_wave");
    assert!(cpu_ok.allowed);
    assert_eq!(
        cpu_ok.recommended_profile,
        ColabHardwareProfile::ProfileBHighRamCpu
    );
    assert!(validate_routine_against_hardware_profile(
        "domain_3d_master_wave",
        ColabHardwareProfile::ProfileBHighRamCpu,
        None,
    )
    .is_err());

    // Pre-flight Clean Chain-of-Title gate rejects ShareAlike / Proprietary / encumbered anatomy CC-BY-4.0
    assert!(validate_pre_flight_chain_of_title(
        Some("CC-BY-SA-4.0"),
        Some("Third Party"),
        None,
        None,
        None,
        true,
    )
    .is_err());
    assert!(validate_pre_flight_chain_of_title(
        Some("CC-BY-4.0"),
        Some("Third Party"),
        None,
        Some("anatomy"),
        Some("wellfair_human_anatomy_atlas"),
        true,
    )
    .is_err());
    assert!(validate_pre_flight_chain_of_title(
        Some("CC-BY-NC-ND-4.0"),
        Some("Copyright (c) 2026 Timothy Charles Holborn"),
        None,
        Some("anatomy"),
        Some("wellfair_human_anatomy_atlas"),
        true,
    )
    .is_ok());
}

#[test]
fn ingest_colab_job_fails_closed_on_mechanical_gate_violations_and_promotes_when_verified() {
    let _env_lock = crate::operator::TEST_ENV_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let prev_bookmark_root = std::env::var("SYNTH_BOOKMARK_ROOT").ok();

    let stamp = format!("test-colab-gate-{}-{}", std::process::id(), now_secs());
    let temp_base = std::env::temp_dir().join(&stamp);
    let drive_root = temp_base.join("drive");
    fs::create_dir_all(drive_root.join("queue").join("completed")).unwrap();
    std::env::set_var("SYNTH_BOOKMARK_ROOT", &temp_base);

    let glb_bytes = build_minimal_test_glb();
    let glb_sha = sha256_hex(&glb_bytes);

    let write_job = |suffix: &str, gate: Option<ColabMechanicalGateReport>| -> String {
        let job_id = format!("colab-gate-{suffix}-{}", std::process::id());
        let dir = drive_root.join("queue").join("completed").join(&job_id);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("output.glb"), &glb_bytes).unwrap();
        let rec = ColabJobReceipt {
            schema: COLAB_JOB_RECEIPT_SCHEMA.into(),
            job_id: job_id.clone(),
            routine: "domain_3d_master_wave".into(),
            status: "completed".into(),
            error: None,
            hardware_profile: Some(ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan),
            colab_hardware: ColabHardwareTelemetry {
                gpu_name: "NVIDIA A100-SXM4-80GB".into(),
                vram_total_mib: 81920,
                vram_peak_mib: 28000,
                system_ram_total_mib: 85000,
                system_ram_peak_mib: 16000,
                cuda_version: "12.4".into(),
                torch_version: "2.5.1+cu124".into(),
            },
            timing: ColabTimingTelemetry {
                started_at_epoch_s: 1700000000,
                completed_at_epoch_s: 1700000015,
                wall_time_ms: 15000,
                estimated_energy_joules: Some(4125.5),
            },
            model_provenance: json!({
                "model_id": "synth.colab-wave/v2:domain_3d_master_wave",
                "wave_schema": COLAB_WAVE_SCHEMA_V2
            }),
            outputs: vec![ColabOutputDescriptor {
                role: "mesh_glb".into(),
                filename: "output.glb".into(),
                sha256: glb_sha.clone(),
                bytes: glb_bytes.len() as u64,
            }],
            ovoxel_summary: None,
            stage_checkpoints: vec![ColabStageCheckpoint {
                stage: "06_etalon_sentinel_gate".into(),
                status: "completed".into(),
                nvml_measured_joules: gate.as_ref().and_then(|g| g.nvml_measured_joules),
                ..Default::default()
            }],
            mechanical_gate: gate,
            toolchain_verification: None,
        };
        fs::write(
            dir.join("receipt.json"),
            serde_json::to_vec_pretty(&rec).unwrap(),
        )
        .unwrap();
        job_id
    };

    // Case A: 42 MiB Prolog Sentinel violation (boolean false) MUST fail closed
    let mut bad_sentinel = passing_mechanical_gate(Some(1000.0));
    bad_sentinel.prolog_sentinel_42mib_zero_heap_verified = false;
    let bad_id_1 = write_job("sentinel-false", Some(bad_sentinel));
    let err1 = ingest::ingest_colab_job(
        None,
        ColabArg {
            action: Some("ingest".into()),
            job_id: Some(bad_id_1),
            drive_queue_dir: Some(drive_root.to_string_lossy().into_owned()),
            out_dir: Some(temp_base.join("out1").to_string_lossy().into_owned()),
            spdx_license: Some("CC-BY-NC-ND-4.0".into()),
            attribution_notice: Some("Copyright (c) 2026 Timothy Charles Holborn".into()),
            auto_convert_10d: Some(true),
            ..Default::default()
        },
    )
    .expect_err("must fail closed when prolog_sentinel_42mib_zero_heap_verified == false");
    assert!(err1.contains("42 MiB Prolog Sentinel"));

    // Case B: peak_sentinel_arena_bytes > 42 * 1024 * 1024 MUST fail closed
    let mut bad_bytes = passing_mechanical_gate(Some(1000.0));
    bad_bytes.peak_sentinel_arena_bytes = 42 * 1024 * 1024 + 1;
    let bad_id_2 = write_job("sentinel-overflow", Some(bad_bytes));
    let err2 = ingest::ingest_colab_job(
        None,
        ColabArg {
            action: Some("ingest".into()),
            job_id: Some(bad_id_2),
            drive_queue_dir: Some(drive_root.to_string_lossy().into_owned()),
            out_dir: Some(temp_base.join("out2").to_string_lossy().into_owned()),
            spdx_license: Some("CC-BY-NC-ND-4.0".into()),
            attribution_notice: Some("Copyright (c) 2026 Timothy Charles Holborn".into()),
            auto_convert_10d: Some(true),
            ..Default::default()
        },
    )
    .expect_err("must fail closed when peak_sentinel_arena_bytes > 42 MiB");
    assert!(err2.contains("42 MiB Prolog Sentinel"));

    // Case C: WebGL2 multi-backend gate failure MUST fail closed
    let mut bad_webgl2 = passing_mechanical_gate(Some(1000.0));
    bad_webgl2.multi_backend_wgsl_webgl2_verified = false;
    let bad_id_3 = write_job("webgl2-false", Some(bad_webgl2));
    let err3 = ingest::ingest_colab_job(
        None,
        ColabArg {
            action: Some("ingest".into()),
            job_id: Some(bad_id_3),
            drive_queue_dir: Some(drive_root.to_string_lossy().into_owned()),
            out_dir: Some(temp_base.join("out3").to_string_lossy().into_owned()),
            spdx_license: Some("CC-BY-NC-ND-4.0".into()),
            attribution_notice: Some("Copyright (c) 2026 Timothy Charles Holborn".into()),
            auto_convert_10d: Some(true),
            ..Default::default()
        },
    )
    .expect_err("must fail closed when multi_backend_wgsl_webgl2_verified == false");
    assert!(err3.contains("WGSL/WebGL2"));

    // Case D: Ungated job MUST NOT pass promote_staged
    let ungated_id = write_job("ungated", None);
    let staged_ungated = ingest::ingest_colab_job(
        None,
        ColabArg {
            action: Some("ingest".into()),
            job_id: Some(ungated_id.clone()),
            drive_queue_dir: Some(drive_root.to_string_lossy().into_owned()),
            out_dir: Some(temp_base.join("out-ungated").to_string_lossy().into_owned()),
            spdx_license: Some("CC-BY-NC-ND-4.0".into()),
            attribution_notice: Some("Copyright (c) 2026 Timothy Charles Holborn".into()),
            auto_convert_10d: Some(true),
            ..Default::default()
        },
    )
    .expect("ungated ingest lands in staging quarantine");
    assert_eq!(staged_ungated["quarantine_state"], "collected_staged_quarantine");
    let promote_err = dispatch(
        None,
        ColabArg {
            action: Some("promote_staged".into()),
            job_id: Some(ungated_id),
            ..Default::default()
        },
    )
    .expect_err("promote_staged must reject ungated receipt");
    assert!(promote_err.contains("ColabMechanicalGateReport"));

    // Case E: All gates passing + NVML joules succeeds, records NVML joules in changelog, and promotes cleanly
    let ok_id = write_job("ok-nvml", Some(passing_mechanical_gate(Some(4125.5))));
    let out_ok = temp_base.join("out-ok");
    let ok_res = ingest::ingest_colab_job(
        None,
        ColabArg {
            action: Some("ingest".into()),
            job_id: Some(ok_id.clone()),
            drive_queue_dir: Some(drive_root.to_string_lossy().into_owned()),
            out_dir: Some(out_ok.to_string_lossy().into_owned()),
            spdx_license: Some("CC-BY-NC-ND-4.0".into()),
            attribution_notice: Some("Copyright (c) 2026 Timothy Charles Holborn".into()),
            auto_convert_10d: Some(true),
            ..Default::default()
        },
    )
    .expect("verified mechanical gate must ingest cleanly");
    assert_eq!(ok_res["status"], "converted_10d_v2");
    assert_eq!(ok_res["quarantine_state"], "collected_staged_quarantine");

    let cl_bytes = fs::read(out_ok.join(".synth").join("changelog.json")).unwrap();
    let cl_val: Value = serde_json::from_slice(&cl_bytes).unwrap();
    assert_eq!(cl_val["revisions"][0]["economics"]["estimated_energy_joules"], 4125.5);

    let promoted = dispatch(
        None,
        ColabArg {
            action: Some("promote_staged".into()),
            job_id: Some(ok_id),
            ..Default::default()
        },
    )
    .expect("promote_staged must succeed when all gates verify");
    assert_eq!(promoted["status"], "promoted_activated");
    assert_eq!(promoted["quarantine_state"], "promoted_activated");
    assert_eq!(promoted["mechanical_gate_verified"], true);
    assert_eq!(promoted["nvml_measured_joules"], 4125.5);

    if let Some(prev) = prev_bookmark_root {
        std::env::set_var("SYNTH_BOOKMARK_ROOT", prev);
    } else {
        std::env::remove_var("SYNTH_BOOKMARK_ROOT");
    }
    let _ = fs::remove_dir_all(&temp_base);
}
