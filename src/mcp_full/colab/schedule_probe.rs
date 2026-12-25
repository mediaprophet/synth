// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    now_secs, resolve_colab_api_token, validate_worker_endpoint_url, ColabHardwareProfile,
    COLAB_HEARTBEAT_MAX_AGE_SECS, COLAB_SCHEDULES_FILE, COLAB_SCHEDULES_SCHEMA,
};
use crate::operator::bookmarks;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColabGpuRequirement {
    pub hardware_profile: ColabHardwareProfile,
    pub min_vram_gib: u32,
    #[serde(default)]
    pub preferred_gpus: Vec<String>,
    pub require_cuda: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColabProbeResult {
    pub available: bool,
    pub probed_at_epoch_s: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hardware_profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu_name: Option<String>,
    #[serde(default)]
    pub vram_total_mib: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cuda_version: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColabScheduledJob {
    pub job_id: String,
    pub routine: String,
    /// "waiting_for_gpu" | "submitted" | "cancelled" | "expired" | "failed"
    pub status: String,
    pub transport: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drive_queue_dir: Option<String>,
    pub gpu_requirement: ColabGpuRequirement,
    pub retry_interval_minutes: u32,
    pub max_attempts: u32,
    pub max_wait_minutes: u32,
    pub created_at_epoch_s: u64,
    pub updated_at_epoch_s: u64,
    pub next_attempt_at_epoch_s: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_attempt_at_epoch_s: Option<u64>,
    pub attempt_count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_probe: Option<ColabProbeResult>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submitted_at_epoch_s: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct ColabScheduleStore {
    pub(super) schema: String,
    pub(super) items: Vec<ColabScheduledJob>,
}

impl Default for ColabScheduleStore {
    fn default() -> Self {
        Self {
            schema: COLAB_SCHEDULES_SCHEMA.into(),
            items: Vec::new(),
        }
    }
}

pub fn default_min_vram_gib_for_routine(routine: &str, profile: ColabHardwareProfile) -> u32 {
    if profile != ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan {
        return 0;
    }
    match routine {
        "trellis2_image_to_3d"
        | "trellis2_multiview_to_3d"
        | "partcrafter_decompose_3d"
        | "domain_3d_master_wave" => 24,
        "hunyuan3d_shape_and_pbr" => 20,
        "unirig_auto_skeleton" | "multiscale_sim_bake_wave" | "model_vault_p64_wave" => 16,
        _ => 0,
    }
}

/// Evaluate whether an observed Colab worker's hardware satisfies `ColabGpuRequirement`.
/// Uses a 950 MiB/GiB threshold for driver/ECC-reserved VRAM reporting (e.g., an NVIDIA L4
/// 24 GB card typically reports ~23,034 MiB total VRAM).
pub fn evaluate_gpu_requirement(
    req: &ColabGpuRequirement,
    worker_profile: Option<&str>,
    gpu_name: Option<&str>,
    vram_total_mib: u64,
    cuda_version: Option<&str>,
) -> (bool, String) {
    if let Some(prof) = worker_profile {
        if !prof.eq_ignore_ascii_case(req.hardware_profile.as_str()) {
            return (
                false,
                format!(
                    "Worker hardware_profile `{prof}` does not match required `{}`",
                    req.hardware_profile.as_str()
                ),
            );
        }
    }

    if req.hardware_profile == ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan {
        let gpu_label = gpu_name.unwrap_or("CPU").trim();
        let is_cpu = gpu_label.is_empty() || gpu_label.eq_ignore_ascii_case("CPU");
        if req.require_cuda && is_cpu {
            return (
                false,
                "Worker is running on CPU (no CUDA GPU allocated yet)".into(),
            );
        }
        if req.require_cuda {
            if let Some(cv) = cuda_version {
                if cv.trim().is_empty() || cv.eq_ignore_ascii_case("none") {
                    return (
                        false,
                        format!("Worker GPU `{gpu_label}` does not report active CUDA"),
                    );
                }
            }
        }
        let min_vram_mib = (req.min_vram_gib as u64).saturating_mul(950);
        if vram_total_mib < min_vram_mib {
            return (
                false,
                format!(
                    "Worker GPU `{gpu_label}` has {vram_total_mib} MiB VRAM; need >= {} GiB (~{min_vram_mib} MiB)",
                    req.min_vram_gib
                ),
            );
        }
        if !req.preferred_gpus.is_empty() {
            let gpu_lower = gpu_label.to_ascii_lowercase();
            let matched = req
                .preferred_gpus
                .iter()
                .any(|pat| !pat.trim().is_empty() && gpu_lower.contains(&pat.trim().to_ascii_lowercase()));
            if !matched {
                return (
                    false,
                    format!(
                        "Worker GPU `{gpu_label}` ({vram_total_mib} MiB) does not match preferred_gpus {:?}",
                        req.preferred_gpus
                    ),
                );
            }
        }
        return (
            true,
            format!(
                "Worker GPU `{gpu_label}` ({vram_total_mib} MiB VRAM) satisfies requirement (>= {} GiB)",
                req.min_vram_gib
            ),
        );
    }

    (
        true,
        format!(
            "Worker satisfies required hardware_profile `{}`",
            req.hardware_profile.as_str()
        ),
    )
}

fn schedules_path() -> Result<PathBuf, String> {
    Ok(bookmarks::store_dir()?.join(COLAB_SCHEDULES_FILE))
}

pub(super) fn load_colab_schedules() -> ColabScheduleStore {
    let Ok(path) = schedules_path() else {
        return ColabScheduleStore::default();
    };
    let Ok(bytes) = fs::read(&path) else {
        return ColabScheduleStore::default();
    };
    serde_json::from_slice::<ColabScheduleStore>(&bytes).unwrap_or_default()
}

pub(super) fn save_colab_schedules(store: &ColabScheduleStore) -> Result<(), String> {
    let path = schedules_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(store).map_err(|e| e.to_string())?;
    fs::write(&tmp, &bytes).map_err(|e| format!("Failed to write colab-schedules.json.tmp: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("Failed to save colab-schedules.json: {e}"))
}

fn probe_http_worker_gpu(base_url: &str, req: &ColabGpuRequirement) -> ColabProbeResult {
    let now = now_secs();
    let Ok(valid_url) = validate_worker_endpoint_url(base_url) else {
        return ColabProbeResult {
            available: false,
            probed_at_epoch_s: now,
            transport: Some("http".into()),
            hardware_profile: None,
            gpu_name: None,
            vram_total_mib: 0,
            cuda_version: None,
            reason: "Invalid Colab HTTP endpoint_url".into(),
        };
    };
    let health_url = format!("{valid_url}/health");
    let pq_agent = crate::pq_tls::agent(
        Duration::from_secs(5),
        5,
        "Webizen-AI-Synth/0.1 (+https://github.com/mediaprophet/synth)",
    );
    let mut http_req = pq_agent.get(&health_url);
    if let Some(tok) = resolve_colab_api_token() {
        http_req = http_req.set("Authorization", &format!("Bearer {tok}"));
    }
    let resp = match http_req.call() {
        Ok(r) => r,
        Err(_) => {
            return ColabProbeResult {
                available: false,
                probed_at_epoch_s: now,
                transport: Some("http".into()),
                hardware_profile: None,
                gpu_name: None,
                vram_total_mib: 0,
                cuda_version: None,
                reason: "Colab HTTP worker is offline or unreachable".into(),
            };
        }
    };
    let payload: Value = resp
        .into_string()
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    let worker_profile = payload
        .get("hardware_profile")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let hw = payload.get("hardware").unwrap_or(&Value::Null);
    let gpu_name = hw.get("gpu_name").and_then(Value::as_str).map(str::to_owned);
    let vram_total_mib = hw.get("vram_total_mib").and_then(Value::as_u64).unwrap_or(0);
    let cuda_version = hw
        .get("cuda_version")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let (ok, reason) = evaluate_gpu_requirement(
        req,
        worker_profile.as_deref(),
        gpu_name.as_deref(),
        vram_total_mib,
        cuda_version.as_deref(),
    );
    ColabProbeResult {
        available: ok,
        probed_at_epoch_s: now,
        transport: Some("http".into()),
        hardware_profile: worker_profile,
        gpu_name,
        vram_total_mib,
        cuda_version,
        reason,
    }
}

fn probe_drive_worker_gpu(drive_dir: &str, req: &ColabGpuRequirement) -> ColabProbeResult {
    let now = now_secs();
    let hb_path = Path::new(drive_dir)
        .join("queue")
        .join("worker_heartbeat.json");
    let Ok(bytes) = fs::read(&hb_path) else {
        return ColabProbeResult {
            available: false,
            probed_at_epoch_s: now,
            transport: Some("drive_queue".into()),
            hardware_profile: None,
            gpu_name: None,
            vram_total_mib: 0,
            cuda_version: None,
            reason: "No active Colab worker heartbeat found in Drive queue (worker_heartbeat.json missing)".into(),
        };
    };
    let Ok(payload) = serde_json::from_slice::<Value>(&bytes) else {
        return ColabProbeResult {
            available: false,
            probed_at_epoch_s: now,
            transport: Some("drive_queue".into()),
            hardware_profile: None,
            gpu_name: None,
            vram_total_mib: 0,
            cuda_version: None,
            reason: "Invalid worker_heartbeat.json in Drive queue".into(),
        };
    };
    let updated_at = payload
        .get("updated_at_epoch_s")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let age_secs = now.saturating_sub(updated_at);
    if updated_at == 0 || age_secs > COLAB_HEARTBEAT_MAX_AGE_SECS {
        return ColabProbeResult {
            available: false,
            probed_at_epoch_s: now,
            transport: Some("drive_queue".into()),
            hardware_profile: payload
                .get("hardware_profile")
                .and_then(Value::as_str)
                .map(str::to_owned),
            gpu_name: payload
                .get("hardware")
                .and_then(|h| h.get("gpu_name"))
                .and_then(Value::as_str)
                .map(str::to_owned),
            vram_total_mib: payload
                .get("hardware")
                .and_then(|h| h.get("vram_total_mib"))
                .and_then(Value::as_u64)
                .unwrap_or(0),
            cuda_version: payload
                .get("hardware")
                .and_then(|h| h.get("cuda_version"))
                .and_then(Value::as_str)
                .map(str::to_owned),
            reason: format!(
                "Drive worker heartbeat is stale ({age_secs}s old; max {COLAB_HEARTBEAT_MAX_AGE_SECS}s)"
            ),
        };
    }

    let worker_profile = payload
        .get("hardware_profile")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let hw = payload.get("hardware").unwrap_or(&Value::Null);
    let gpu_name = hw.get("gpu_name").and_then(Value::as_str).map(str::to_owned);
    let vram_total_mib = hw.get("vram_total_mib").and_then(Value::as_u64).unwrap_or(0);
    let cuda_version = hw
        .get("cuda_version")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let (ok, reason) = evaluate_gpu_requirement(
        req,
        worker_profile.as_deref(),
        gpu_name.as_deref(),
        vram_total_mib,
        cuda_version.as_deref(),
    );
    ColabProbeResult {
        available: ok,
        probed_at_epoch_s: now,
        transport: Some("drive_queue".into()),
        hardware_profile: worker_profile,
        gpu_name,
        vram_total_mib,
        cuda_version,
        reason,
    }
}

pub fn probe_colab_gpu_availability(
    requested_transport: &str,
    endpoint: Option<&str>,
    drive_dir: Option<&str>,
    req: &ColabGpuRequirement,
) -> ColabProbeResult {
    match requested_transport {
        "http" => {
            if let Some(url) = endpoint {
                probe_http_worker_gpu(url, req)
            } else {
                ColabProbeResult {
                    available: false,
                    probed_at_epoch_s: now_secs(),
                    transport: Some("http".into()),
                    hardware_profile: None,
                    gpu_name: None,
                    vram_total_mib: 0,
                    cuda_version: None,
                    reason: "HTTP transport selected but no endpoint_url is configured".into(),
                }
            }
        }
        "drive_queue" => {
            if let Some(dq) = drive_dir {
                probe_drive_worker_gpu(dq, req)
            } else {
                ColabProbeResult {
                    available: false,
                    probed_at_epoch_s: now_secs(),
                    transport: Some("drive_queue".into()),
                    hardware_profile: None,
                    gpu_name: None,
                    vram_total_mib: 0,
                    cuda_version: None,
                    reason: "Drive queue transport selected but no drive_queue_dir is configured".into(),
                }
            }
        }
        _ => {
            let mut last_probe: Option<ColabProbeResult> = None;
            if let Some(url) = endpoint {
                let p = probe_http_worker_gpu(url, req);
                if p.available {
                    return p;
                }
                last_probe = Some(p);
            }
            if let Some(dq) = drive_dir {
                let p = probe_drive_worker_gpu(dq, req);
                if p.available {
                    return p;
                }
                if last_probe.is_none() || p.gpu_name.is_some() {
                    last_probe = Some(p);
                }
            }
            last_probe.unwrap_or_else(|| ColabProbeResult {
                available: false,
                probed_at_epoch_s: now_secs(),
                transport: None,
                hardware_profile: None,
                gpu_name: None,
                vram_total_mib: 0,
                cuda_version: None,
                reason: "Neither HTTP endpoint_url nor drive_queue_dir is configured".into(),
            })
        }
    }
}
