// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use std::{fs, time::UNIX_EPOCH};

#[test]
fn host_runtime_mode_distinguishes_standalone_and_webizen_desktop_attached() {
    assert!(!HostRuntimeMode::StandaloneTray.is_webizen_desktop_attached());
    assert!(HostRuntimeMode::AttachedToWebizenDesktop.is_webizen_desktop_attached());
    assert!(HostRuntimeMode::WebizenDesktopNative.is_webizen_desktop_attached());
}

#[test]
fn colab_burst_telemetry_summary_reads_inbox_jobs_and_nvml_joules() {
    let nanos = std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let store_dir = std::env::temp_dir().join(format!("synth-tray-colab-{}-{nanos}", std::process::id()));
    let inbox = store_dir.join("inbox").join("colab");
    fs::create_dir_all(inbox.join("job-queued")).unwrap();
    fs::create_dir_all(inbox.join("job-running")).unwrap();
    fs::create_dir_all(inbox.join("job-done")).unwrap();
    fs::write(
        store_dir.join("colab-config.json"),
        serde_json::to_vec(&json!({"transport": "drive_queue"})).unwrap(),
    )
    .unwrap();
    fs::write(inbox.join("job-queued").join("job.json"), b"{}").unwrap();
    fs::write(
        inbox.join("job-running").join("receipt.json"),
        serde_json::to_vec(&json!({
            "status": "running",
            "colab_hardware": {"gpu_name": "NVIDIA L4", "vram_total_mib": 24576}
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        inbox.join("job-done").join("receipt.json"),
        serde_json::to_vec(&json!({
            "status": "completed",
            "colab_hardware": {"gpu_name": "NVIDIA A100-SXM4-40GB", "vram_total_mib": 40960},
            "timing": {"estimated_energy_joules": 4200.5}
        }))
        .unwrap(),
    )
    .unwrap();

    let summary = collect_colab_burst_telemetry_from_root(&store_dir);
    assert_eq!(summary.transport, "drive_queue");
    assert_eq!(summary.queued_count, 1);
    assert_eq!(summary.running_count, 1);
    assert_eq!(summary.completed_count, 1);
    assert_eq!(summary.failed_count, 0);
    assert_eq!(summary.nvml_telemetry_samples, 1);
    assert!((summary.total_nvml_energy_joules - 4200.5).abs() < 1e-6);
    assert!(summary
        .hardware_profile
        .as_deref()
        .is_some_and(|s| s.contains("NVIDIA")));

    let _ = fs::remove_dir_all(&store_dir);
}
