// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    load_and_verify_toolchain_pins, now_secs, schedule, sha256_hex, ColabArg, ColabConfig,
    COLAB_BOOKMARK_ID, COLAB_CONFIG_FILE, COLAB_TOKEN_ENV, COLAB_WAVE_SCHEMA_V2,
    EMBEDDED_COLAB_MANIFEST_PINS_JSON,
};
use crate::operator::bookmarks;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Strictly validate a single path segment (`job_id`, `filename`, `slug`) to prevent
/// directory traversal (`..`), slashes, colons, leading dots, or excessive length.
pub fn validate_safe_component(raw: &str, label: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 96
        || trimmed.starts_with('.')
        || trimmed.contains("..")
        || !trimmed
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
    {
        return Err(format!(
            "Invalid {label} `{trimmed}`: must be 1..=96 ASCII alphanumeric, '-', '_', or '.' characters without '..' or path separators"
        ));
    }
    Ok(trimmed.to_owned())
}

/// Validate an HTTP(S) endpoint URL for the Colab worker.
/// Requires `https://` whenever authentication tokens are used, except for local loopback
/// (`127.0.0.1` or `localhost`) during local harness testing.
pub fn validate_worker_endpoint_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return Err("Colab endpoint_url must be a valid non-empty URL (<= 2048 chars)".into());
    }
    if trimmed.contains('?') || trimmed.contains('#') || trimmed.contains('@') {
        return Err(
            "Colab endpoint_url must not embed query parameters, fragments, or userinfo credentials"
                .into(),
        );
    }
    if let Some(rest) = trimmed.strip_prefix("https://") {
        if rest.is_empty() {
            return Err("Colab endpoint_url is missing host".into());
        }
        return Ok(trimmed.to_owned());
    }
    if let Some(rest) = trimmed.strip_prefix("http://") {
        let host_port = rest.split('/').next().unwrap_or("");
        let host = host_port.split(':').next().unwrap_or("");
        if host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost") {
            return Ok(trimmed.to_owned());
        }
        return Err(
            "Remote Colab endpoint_url must use https:// to protect Bearer tokens in transit (http:// is only permitted for 127.0.0.1/localhost)"
                .into(),
        );
    }
    Err("Colab endpoint_url must start with https:// (or http://127.0.0.1 for local tests)".into())
}

/// Resolve `.synth/colab-config.json` inside `bookmarks::store_dir()`.
fn config_path() -> Result<PathBuf, String> {
    Ok(bookmarks::store_dir()?.join(COLAB_CONFIG_FILE))
}

/// Resolve `.synth/inbox/colab/` inside `bookmarks::store_dir()` (never under `SYNTH_INPUT_ROOT`).
pub fn colab_inbox_root() -> Result<PathBuf, String> {
    let dir = bookmarks::store_dir()?.join("inbox").join("colab");
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create .synth/inbox/colab: {e}"))?;
    Ok(dir)
}

pub fn load_colab_config() -> ColabConfig {
    let Ok(path) = config_path() else {
        return ColabConfig::default();
    };
    let Ok(bytes) = fs::read(&path) else {
        return ColabConfig::default();
    };
    serde_json::from_slice::<ColabConfig>(&bytes).unwrap_or_default()
}

pub fn save_colab_config(cfg: &ColabConfig) -> Result<(), String> {
    let path = config_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(&path, bytes).map_err(|e| format!("Failed to save colab-config.json: {e}"))
}

/// Resolve the Colab Bearer token from `.synth/secrets.json` (`colab-ultra`) or `SYNTH_COLAB_TOKEN`.
pub fn resolve_colab_api_token() -> Option<String> {
    if let Ok(Some(sec)) = bookmarks::secret_value(COLAB_BOOKMARK_ID) {
        if !sec.trim().is_empty() {
            return Some(sec.trim().to_owned());
        }
    }
    if let Ok(env_val) = std::env::var(COLAB_TOKEN_ENV) {
        if !env_val.trim().is_empty() {
            return Some(env_val.trim().to_owned());
        }
    }
    None
}

/// Store the Colab endpoint and optional secret in `.synth/bookmarks.json` (`kind = "rest"`)
/// and `.synth/secrets.json` (`id = "colab-ultra"`). Always upserts the bookmark first so
/// `bookmarks::set_secret` succeeds.
pub fn store_colab_bookmark_and_secret(
    endpoint_url: Option<&str>,
    api_token: Option<&str>,
) -> Result<(), String> {
    let url_to_store = endpoint_url.unwrap_or("https://colab.research.google.com");
    let validated_url = if endpoint_url.is_some() {
        validate_worker_endpoint_url(url_to_store)?
    } else {
        url_to_store.to_owned()
    };

    let _ = bookmarks::dispatch(bookmarks::BookmarkArg {
        action: Some("upsert".into()),
        id: Some(COLAB_BOOKMARK_ID.into()),
        url: Some(validated_url.clone()),
        data_endpoint: endpoint_url.map(|_| validated_url),
        kind: Some("rest".into()),
        title: Some("Google Colab Ultra Heavy-Compute Burst Worker".into()),
        requires_api_key: Some(true),
        api_key_env: Some(COLAB_TOKEN_ENV.into()),
        auth: Some("bearer".into()),
        domain: Some("compute_burst".into()),
        formats: Some(vec!["glb".into(), "q42".into(), "json".into()]),
        ..bookmarks::BookmarkArg::default()
    })?;

    if let Some(secret) = api_token {
        let trimmed = secret.trim();
        if trimmed.is_empty() {
            return Err("Colab api_token must not be empty".into());
        }
        let _ = bookmarks::dispatch(bookmarks::BookmarkArg {
            action: Some("set_secret".into()),
            id: Some(COLAB_BOOKMARK_ID.into()),
            secret: Some(trimmed.to_owned()),
            api_key_env: Some(COLAB_TOKEN_ENV.into()),
            auth: Some("bearer".into()),
            ..bookmarks::BookmarkArg::default()
        })?;
    }
    Ok(())
}

pub(super) fn configure_colab(arg: ColabArg) -> Result<Value, String> {
    let mut cfg = load_colab_config();
    if let Some(t) = arg.transport.as_deref() {
        let mode = t.trim().to_ascii_lowercase();
        if !matches!(mode.as_str(), "auto" | "http" | "drive_queue") {
            return Err("transport must be one of: auto, http, drive_queue".into());
        }
        cfg.transport = mode;
    }
    if let Some(url) = arg.endpoint_url.as_deref() {
        if url.trim().is_empty() || url.trim().eq_ignore_ascii_case("none") {
            cfg.endpoint_url = None;
        } else {
            let valid = validate_worker_endpoint_url(url)?;
            cfg.endpoint_url = Some(valid);
        }
    }
    if let Some(dq) = arg.drive_queue_dir.as_deref() {
        let trimmed = dq.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
            cfg.drive_queue_dir = None;
        } else {
            if trimmed.contains("..") {
                return Err("drive_queue_dir must not contain '..'".into());
            }
            let p = PathBuf::from(trimmed);
            fs::create_dir_all(p.join("queue").join("pending"))
                .and_then(|_| fs::create_dir_all(p.join("queue").join("running")))
                .and_then(|_| fs::create_dir_all(p.join("queue").join("completed")))
                .and_then(|_| fs::create_dir_all(p.join("queue").join("checkpoints")))
                .map_err(|e| format!("Failed to initialize Drive queue folders under {trimmed}: {e}"))?;
            cfg.drive_queue_dir = Some(trimmed.to_owned());
        }
    }
    if let Some(idle) = arg.idle_timeout_minutes {
        if !(1..=1440).contains(&idle) {
            return Err("idle_timeout_minutes must be between 1 and 1440".into());
        }
        cfg.idle_timeout_minutes = idle;
    }
    cfg.updated_at_epoch_s = now_secs();

    store_colab_bookmark_and_secret(cfg.endpoint_url.as_deref(), arg.api_token.as_deref())?;
    save_colab_config(&cfg)?;

    Ok(json!({
        "schema": "synth.colab-config-receipt/v1",
        "status": "ok",
        "transport": cfg.transport,
        "endpoint_url": cfg.endpoint_url,
        "api_token_configured": resolve_colab_api_token().is_some(),
        "drive_queue_dir": cfg.drive_queue_dir,
        "idle_timeout_minutes": cfg.idle_timeout_minutes,
    }))
}

pub(super) fn colab_status(arg: ColabArg) -> Result<Value, String> {
    let cfg = load_colab_config();
    let has_token = resolve_colab_api_token().is_some();
    let endpoint = arg.endpoint_url.as_deref().or(cfg.endpoint_url.as_deref());
    let mut remote_health = Value::Null;
    if let Some(url) = endpoint {
        if let Ok(valid_url) = validate_worker_endpoint_url(url) {
            let health_url = format!("{valid_url}/health");
            let pq_agent = crate::pq_tls::agent(
                Duration::from_secs(5),
                5,
                "Webizen-AI-Synth/0.1 (+https://github.com/mediaprophet/synth)",
            );
            let mut req = pq_agent.get(&health_url);
            if let Some(tok) = resolve_colab_api_token() {
                req = req.set("Authorization", &format!("Bearer {tok}"));
            }
            remote_health = match req.call() {
                Ok(resp) => resp
                    .into_string()
                    .ok()
                    .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                    .unwrap_or_else(|| json!({"reachable": true})),
                Err(_) => json!({"reachable": false, "note": "Colab HTTP tunnel not currently reachable"}),
            };
        }
    }

    let drive_status = if let Some(dq) = cfg.drive_queue_dir.as_deref() {
        let p = Path::new(dq);
        let pending_count = fs::read_dir(p.join("queue").join("pending"))
            .map(|rd| rd.flatten().count())
            .unwrap_or(0);
        let completed_count = fs::read_dir(p.join("queue").join("completed"))
            .map(|rd| rd.flatten().count())
            .unwrap_or(0);
        let checkpoint_count = fs::read_dir(p.join("queue").join("checkpoints"))
            .map(|rd| rd.flatten().count())
            .unwrap_or(0);
        json!({
            "configured": true,
            "root": dq,
            "exists": p.is_dir(),
            "pending_jobs": pending_count,
            "completed_jobs": completed_count,
            "checkpointed_waves": checkpoint_count,
        })
    } else {
        json!({"configured": false})
    };

    let toolchain_pins = load_and_verify_toolchain_pins()
        .map(|p| serde_json::to_value(p).unwrap_or(Value::Null))
        .unwrap_or(Value::Null);

    Ok(json!({
        "schema": "synth.colab-status/v1",
        "wave_protocol": COLAB_WAVE_SCHEMA_V2,
        "bookmark_id": COLAB_BOOKMARK_ID,
        "transport": cfg.transport,
        "endpoint_url": cfg.endpoint_url,
        "api_token_configured": has_token,
        "idle_timeout_minutes": cfg.idle_timeout_minutes,
        "drive_queue": drive_status,
        "remote_health": remote_health,
        "schedules": schedule::schedules_summary(),
        "notebook_path": r"C:\github\synth\vendor\colab\synth_colab_ultra_worker.ipynb",
        "worker_script_path": r"C:\github\synth\vendor\colab\colab_worker.py",
        "manifest_pins_path": r"C:\github\synth\vendor\colab\manifest-pins.json",
        "manifest_pins_sha256": sha256_hex(EMBEDDED_COLAB_MANIFEST_PINS_JSON.as_bytes()),
        "toolchain_pins": toolchain_pins,
    }))
}
