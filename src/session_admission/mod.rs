// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Multi-Agent Session Registry & Cross-Process Resource Admission Controller (`REQ-5.1`..`5.5`),
//! plus Unified Build Identity & Binary Drift Detection (`REQ-1.1`..`1.2`) and Local GPU / Port `4242`
//! Runtime Profile Telemetry (`REQ-4.1`..`4.3`).

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

mod gpu_policy;
mod slots;

pub use gpu_policy::{
    apply_gpu_selection_env, detect_runtime_and_gpu_profile, ensure_host_cuda_toolkit_path,
    enumerate_gpu_adapters_json, init_gpu_policy_on_startup, load_gpu_selection_config,
    probe_cuda_status_json, save_and_apply_gpu_selection_config, GpuSelectionConfig,
};
pub use slots::{acquire_production_slot, release_production_slot, session_admission_status};

pub const SLOTS_SCHEMA: &str = "synth.resource-admission-slots/v1";
pub const ACTIVE_LEASE_TTL_SECS: u64 = 180;
pub const IDLE_SESSION_TTL_SECS: u64 = 600;
pub const DEFAULT_MAX_CONCURRENT_SESSIONS: usize = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSlotLease {
    pub session_id: String,
    pub agent_id: String,
    pub pid: u32,
    pub project_root: Option<String>,
    pub quality_profile: String,
    pub reserved_ram_mib: u64,
    pub reserved_vram_mib: u64,
    pub created_at_epoch_s: u64,
    pub last_active_epoch_s: u64,
    pub lease_expires_epoch_s: u64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SlotLedgerFile {
    pub schema: String,
    pub max_slots: usize,
    pub active_leases: Vec<SessionSlotLease>,
}

pub(super) fn now_epoch_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(super) fn active_output_root() -> Option<PathBuf> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        return crate::operator::workspace::effective_output_root();
    }
    #[cfg(target_arch = "wasm32")]
    {
        std::env::var("SYNTH_OUTPUT_ROOT")
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
    }
}

fn file_sha256(path: &Path) -> Option<String> {
    static FILE_SHA_CACHE: OnceLock<Mutex<HashMap<PathBuf, (u64, Option<SystemTime>, String)>>> =
        OnceLock::new();
    let meta = fs::metadata(path).ok()?;
    let len = meta.len();
    let modified = meta.modified().ok();
    let cache = FILE_SHA_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some((c_len, c_mod, c_sha)) = guard.get(path) {
            if *c_len == len && *c_mod == modified {
                return Some(c_sha.clone());
            }
        }
    }
    let mut file = fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let sha = format!("{:x}", hasher.finalize());
    if let Ok(mut guard) = cache.lock() {
        guard.insert(path.to_path_buf(), (len, modified, sha.clone()));
    }
    Some(sha)
}

/// REQ-1.1 & REQ-1.2: Unified Build Identity & Sidecar Binary Drift Check.
pub fn build_identity_and_drift_report() -> Value {
    let current_exe = std::env::current_exe().ok();
    let current_sha = current_exe.as_deref().and_then(file_sha256);
    let parent_dir = current_exe
        .as_deref()
        .and_then(|p| p.parent())
        .map(Path::to_path_buf);

    let exe_ext = if cfg!(windows) { ".exe" } else { "" };
    let sibling_synth_sha = parent_dir
        .as_deref()
        .and_then(|d| file_sha256(&d.join(format!("synth{exe_ext}"))));
    let sibling_mcp_sha = parent_dir
        .as_deref()
        .and_then(|d| file_sha256(&d.join(format!("synth-mcp{exe_ext}"))));
    let sibling_audit_sha = parent_dir
        .as_deref()
        .and_then(|d| file_sha256(&d.join(format!("synth-audit{exe_ext}"))));

    let mut drifted = Vec::new();
    if let (Some(synth_sha), Some(mcp_sha)) = (&sibling_synth_sha, &sibling_mcp_sha) {
        if synth_sha != mcp_sha {
            drifted.push(format!("synth-mcp{exe_ext}"));
        }
    }
    if let (Some(synth_sha), Some(audit_sha)) = (&sibling_synth_sha, &sibling_audit_sha) {
        if synth_sha != audit_sha {
            drifted.push(format!("synth-audit{exe_ext}"));
        }
    }
    let binary_drift_detected = !drifted.is_empty();
    let drift_advice = if binary_drift_detected {
        Some(format!(
            "synth{exe_ext} differs in SHA-256 from {}; copy synth{exe_ext} over drifted sibling(s) and reload MCP.",
            drifted.join(", ")
        ))
    } else {
        None
    };

    let mut features = vec!["holographic-10d-v2", "cc-by-nc-nd-4.0"];
    #[cfg(feature = "preview")]
    features.push("preview");
    #[cfg(feature = "native-ui")]
    features.push("native-ui");
    #[cfg(feature = "atlas")]
    features.push("atlas");

    json!({
        "schema": "synth.build-identity/v1",
        "product": crate::agent_index::PRODUCT_NAME,
        "release_version": crate::agent_index::RELEASE_VERSION,
        "cargo_pkg_version": env!("CARGO_PKG_VERSION"),
        "license": "CC-BY-NC-ND-4.0",
        "copyright": "Copyright (c) 2026 Timothy Charles Holborn",
        "current_exe": current_exe,
        "sha256": current_sha,
        "current_exe_sha256": current_sha,
        "sibling_synth_exe_sha256": sibling_synth_sha,
        "sibling_synth_mcp_exe_sha256": sibling_mcp_sha,
        "sibling_synth_audit_exe_sha256": sibling_audit_sha,
        "binary_drift_detected": binary_drift_detected,
        "drift_advice": drift_advice,
        "enabled_features": features,
    })
}
