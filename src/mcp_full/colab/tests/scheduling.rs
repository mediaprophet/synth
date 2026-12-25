// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn colab_mcp_cells_covers_v2_waves_pins_nvme_profiles_and_nvml() {
    let cells_resp = dispatch(
        None,
        ColabArg {
            action: Some("colab_mcp_cells".into()),
            ..Default::default()
        },
    )
    .expect("colab_mcp_cells must succeed");

    assert_eq!(cells_resp["schema"], "synth.colab-mcp-cells/v2");
    assert_eq!(cells_resp["wave_protocol"], "synth.colab-wave/v2");
    let cells = cells_resp["cells"].as_array().expect("cells array");
    assert!(cells.len() >= 4);

    let combined_source: String = cells
        .iter()
        .filter_map(|c| c.get("source").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("\n");

    assert!(combined_source.contains("manifest-pins.json"));
    assert!(combined_source.contains("/content/scratch"));
    assert!(combined_source.contains("profile_a_nvidia_gpu_cuda_vulkan"));
    assert!(combined_source.contains("profile_b_high_ram_cpu"));
    assert!(combined_source.contains("profile_c_google_tpu_openxla"));
    assert!(combined_source.contains("pynvml"));
    assert!(combined_source.contains("synth.colab-wave/v2"));
}

#[test]
fn routines_catalog_exposes_v2_waves_presets_and_hardware_profiles() {
    let cat = routines_catalog_json();
    let waves = cat["waves"].as_array().expect("waves array");
    assert_eq!(waves.len(), 4);
    assert_eq!(waves[0]["id"], "domain_3d_master_wave");
    assert_eq!(waves[1]["id"], "ontology_factory_wave");
    assert_eq!(waves[2]["id"], "multiscale_sim_bake_wave");
    assert_eq!(waves[3]["id"], "model_vault_p64_wave");

    let preset = &cat["presets"]["wellfair_human_anatomy_atlas"];
    assert_eq!(preset["priority"], "segment_2_priority_1");
    assert_eq!(preset["morph_space"], "SSM");
    assert!(preset["kinematic_lods"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v == "KLOD0"));
    assert!(preset["ontology_corpora"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v == "Bio2RDF"));

    assert!(cat["hardware_profiles"]["profile_a_nvidia_gpu_cuda_vulkan"].is_object());
    assert!(cat["hardware_profiles"]["profile_b_high_ram_cpu"].is_object());
    assert!(cat["hardware_profiles"]["profile_c_google_tpu_openxla"].is_object());
    assert!(cat["toolchain_bundle"].is_object());
}

#[test]
fn gpu_requirement_evaluation_checks_profile_vram_and_preferred_gpu() {
    let req_24 = ColabGpuRequirement {
        hardware_profile: ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan,
        min_vram_gib: 24,
        preferred_gpus: vec!["A100".into(), "L4".into()],
        require_cuda: true,
    };

    // Reject CPU runtime
    let (ok, _) = evaluate_gpu_requirement(
        &req_24,
        Some("profile_b_high_ram_cpu"),
        Some("CPU"),
        0,
        Some("none"),
    );
    assert!(!ok);

    // Reject T4 (15360 MiB < 24 GiB)
    let (ok, _) = evaluate_gpu_requirement(
        &req_24,
        Some("profile_a_nvidia_gpu_cuda_vulkan"),
        Some("Tesla T4"),
        15360,
        Some("12.4"),
    );
    assert!(!ok);

    // Accept L4 (~23034 MiB reported VRAM on 24GB card)
    let (ok, _) = evaluate_gpu_requirement(
        &req_24,
        Some("profile_a_nvidia_gpu_cuda_vulkan"),
        Some("NVIDIA L4"),
        23034,
        Some("12.4"),
    );
    assert!(ok);

    // Reject L4 when A100 is explicitly preferred
    let req_a100_only = ColabGpuRequirement {
        hardware_profile: ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan,
        min_vram_gib: 40,
        preferred_gpus: vec!["A100".into()],
        require_cuda: true,
    };
    let (ok, _) = evaluate_gpu_requirement(
        &req_a100_only,
        Some("profile_a_nvidia_gpu_cuda_vulkan"),
        Some("NVIDIA L4"),
        23034,
        Some("12.4"),
    );
    assert!(!ok);
    let (ok, _) = evaluate_gpu_requirement(
        &req_a100_only,
        Some("profile_a_nvidia_gpu_cuda_vulkan"),
        Some("NVIDIA A100-SXM4-40GB"),
        40536,
        Some("12.4"),
    );
    assert!(ok);
}

#[test]
fn schedule_retries_until_required_gpu_heartbeat_arrives_and_dispatches() {
    let _env_guard = crate::operator::TEST_ENV_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let prev_bm = std::env::var("SYNTH_BOOKMARK_ROOT").ok();
    let prev_in = std::env::var("SYNTH_INPUT_ROOT").ok();
    let temp_base = std::env::temp_dir().join(format!(
        "synth-colab-sched-test-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let input_dir = temp_base.join("inputs");
    let drive_dir = temp_base.join("drive");
    fs::create_dir_all(&input_dir).unwrap();
    fs::create_dir_all(drive_dir.join("queue").join("pending")).unwrap();
    let img_path = input_dir.join("ref.png");
    fs::write(&img_path, b"\x89PNG\r\n\x1a\nfake").unwrap();

    std::env::set_var("SYNTH_BOOKMARK_ROOT", &temp_base);
    std::env::set_var("SYNTH_INPUT_ROOT", &input_dir);

    // 1. Schedule when no GPU worker is online -> waiting_for_gpu
    let sched_resp = dispatch(
        None,
        ColabArg {
            action: Some("schedule".into()),
            job_id: Some("sched-a100-test".into()),
            routine: Some("trellis2_image_to_3d".into()),
            image_path: Some("ref.png".into()),
            spdx_license: Some("CC-BY-NC-ND-4.0".into()),
            attribution_notice: Some("Copyright (c) 2026 Timothy Charles Holborn".into()),
            transport: Some("drive_queue".into()),
            drive_queue_dir: Some(drive_dir.to_string_lossy().into_owned()),
            retry_interval_minutes: Some(5),
            min_vram_gib: Some(40),
            preferred_gpus: Some(vec!["A100".into()]),
            ..Default::default()
        },
    )
    .expect("schedule must succeed");
    assert_eq!(sched_resp["status"], "waiting_for_gpu");
    assert_eq!(sched_resp["schedule"]["attempt_count"], 1);
    assert!(!drive_dir
        .join("queue")
        .join("pending")
        .join("sched-a100-test")
        .join("job.json")
        .is_file());

    // 2. Write a T4 16GB heartbeat -> force tick must still stay waiting_for_gpu
    let hb_path = drive_dir.join("queue").join("worker_heartbeat.json");
    fs::write(
        &hb_path,
        serde_json::to_vec_pretty(&json!({
            "schema": "synth.colab-worker-heartbeat/v1",
            "updated_at_epoch_s": now_secs(),
            "hardware_profile": "profile_a_nvidia_gpu_cuda_vulkan",
            "hardware": {
                "gpu_name": "Tesla T4",
                "vram_total_mib": 15360,
                "cuda_version": "12.4"
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let tick1 = dispatch(
        None,
        ColabArg {
            action: Some("tick_schedules".into()),
            job_id: Some("sched-a100-test".into()),
            force_probe: Some(true),
            ..Default::default()
        },
    )
    .expect("tick 1 must succeed");
    assert_eq!(tick1["waiting_remaining"], 1);
    assert_eq!(tick1["submitted"].as_array().unwrap().len(), 0);
    assert_eq!(tick1["results"][0]["probe"]["gpu_name"], "Tesla T4");

    // 3. Write an A100 40GB heartbeat -> tick must acquire & submit!
    fs::write(
        &hb_path,
        serde_json::to_vec_pretty(&json!({
            "schema": "synth.colab-worker-heartbeat/v1",
            "updated_at_epoch_s": now_secs(),
            "hardware_profile": "profile_a_nvidia_gpu_cuda_vulkan",
            "hardware": {
                "gpu_name": "NVIDIA A100-SXM4-40GB",
                "vram_total_mib": 40536,
                "cuda_version": "12.4"
            }
        }))
        .unwrap(),
    )
    .unwrap();

    let tick2 = dispatch(
        None,
        ColabArg {
            action: Some("tick_schedules".into()),
            job_id: Some("sched-a100-test".into()),
            force_probe: Some(true),
            ..Default::default()
        },
    )
    .expect("tick 2 must succeed");
    assert_eq!(tick2["waiting_remaining"], 0);
    assert_eq!(tick2["submitted"], json!(["sched-a100-test"]));
    assert!(drive_dir
        .join("queue")
        .join("pending")
        .join("sched-a100-test")
        .join("job.json")
        .is_file());

    // 4. Test cancel_schedule on a second job
    let _ = fs::remove_file(&hb_path);
    let sched2 = dispatch(
        None,
        ColabArg {
            action: Some("schedule".into()),
            job_id: Some("sched-cancel-test".into()),
            routine: Some("trellis2_image_to_3d".into()),
            image_path: Some("ref.png".into()),
            spdx_license: Some("CC-BY-NC-ND-4.0".into()),
            attribution_notice: Some("Copyright (c) 2026 Timothy Charles Holborn".into()),
            transport: Some("drive_queue".into()),
            drive_queue_dir: Some(drive_dir.to_string_lossy().into_owned()),
            retry_interval_minutes: Some(10),
            ..Default::default()
        },
    )
    .expect("second schedule must succeed");
    assert_eq!(sched2["status"], "waiting_for_gpu");

    let cancel_resp = dispatch(
        None,
        ColabArg {
            action: Some("cancel_schedule".into()),
            job_id: Some("sched-cancel-test".into()),
            ..Default::default()
        },
    )
    .expect("cancel_schedule must succeed");
    assert_eq!(cancel_resp["status"], "cancelled");

    if let Some(prev) = prev_bm {
        std::env::set_var("SYNTH_BOOKMARK_ROOT", prev);
    } else {
        std::env::remove_var("SYNTH_BOOKMARK_ROOT");
    }
    if let Some(prev) = prev_in {
        std::env::set_var("SYNTH_INPUT_ROOT", prev);
    } else {
        std::env::remove_var("SYNTH_INPUT_ROOT");
    }
    let _ = fs::remove_dir_all(&temp_base);
}
