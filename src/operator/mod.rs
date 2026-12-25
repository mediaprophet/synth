// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Operator shell: production rules, git-tag update check, activity log, browser page.
//!
//! The Webizen AI Synth system tray (Windows, macOS, Linux) lives behind `native-ui`.
//! Aether (Dioxus fork) is the desktop toolkit; `aether_tray` defines this app.
//! HTTP `/operator` and MCP tools work on every native Synth build.

use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, Write},
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_EVENT_BYTES: u64 = 256 * 1024;
const MAX_EVENTS: usize = 120;

#[cfg(all(feature = "native-ui", not(target_os = "linux")))]
mod aether_tray;
pub mod bookmarks;
pub mod branding;
pub mod jobs;
mod page;
mod rules;
pub mod statistical_providers;
#[cfg(test)]
mod tests;
pub mod update;
pub mod workspace;

pub use branding::APP_DISPLAY_NAME;
pub use page::page_html;
pub use rules::{enforce_produce, evaluate_rules, rules_json, RuleDecision, RuleRequest};
use rules::rules_document;

#[cfg(test)]
pub(crate) static TEST_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn events_path() -> Option<PathBuf> {
    let root = workspace::effective_output_root()?;
    Some(root.join(".synth").join("operator-events.jsonl"))
}

pub fn record_event(tool: &str, ok: bool, detail: Option<&str>) {
    let Some(path) = events_path() else {
        return;
    };
    let _ = fs::create_dir_all(path.parent().unwrap_or(Path::new(".")));
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let line = json!({
        "ts": ts,
        "tool": tool,
        "ok": ok,
        "detail": detail,
    });
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "{line}");
    }
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() > MAX_EVENT_BYTES {
            if let Ok(bytes) = fs::read(&path) {
                let text = String::from_utf8_lossy(&bytes);
                let kept: Vec<&str> = text.lines().rev().take(MAX_EVENTS).collect();
                let mut kept = kept;
                kept.reverse();
                let _ = fs::write(&path, kept.join("\n") + "\n");
            }
        }
    }
}

pub fn recent_events() -> Vec<Value> {
    let Some(path) = events_path() else {
        return vec![];
    };
    let Ok(file) = fs::File::open(path) else {
        return vec![];
    };
    let lines: Vec<String> = std::io::BufReader::new(file)
        .lines()
        .map_while(Result::ok)
        .collect();
    lines
        .iter()
        .rev()
        .take(40)
        .rev()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

fn git(repo: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(repo)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn synth_repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Local git describe plus optional `git ls-remote --tags`. Never replaces a running exe.
pub fn update_status(fetch_remote: bool) -> Value {
    let repo = synth_repo();
    static LOCAL_GIT_INFO: std::sync::OnceLock<(String, Option<String>, Vec<String>)> =
        std::sync::OnceLock::new();
    let (describe, head, local_tags) = if fetch_remote {
        let d = git(&repo, &["describe", "--tags", "--always", "--dirty"])
            .unwrap_or_else(|| "unknown".into());
        let h = git(&repo, &["rev-parse", "--short", "HEAD"]);
        let t = git(&repo, &["tag", "--list", "--sort=-creatordate"])
            .unwrap_or_default()
            .lines()
            .take(8)
            .map(str::to_owned)
            .collect::<Vec<_>>();
        (d, h, t)
    } else {
        LOCAL_GIT_INFO
            .get_or_init(|| {
                let d = git(&repo, &["describe", "--tags", "--always", "--dirty"])
                    .unwrap_or_else(|| "unknown".into());
                let h = git(&repo, &["rev-parse", "--short", "HEAD"]);
                let t = git(&repo, &["tag", "--list", "--sort=-creatordate"])
                    .unwrap_or_default()
                    .lines()
                    .take(8)
                    .map(str::to_owned)
                    .collect::<Vec<_>>();
                (d, h, t)
            })
            .clone()
    };
    let mut remote_latest = Value::Null;
    if fetch_remote {
        if let Some(raw) = git(&repo, &["ls-remote", "--tags", "--refs", "origin"]) {
            let last = raw.lines().last().unwrap_or("");
            let tag = last.split('/').next_back().unwrap_or("");
            if !tag.is_empty() {
                remote_latest = json!(tag);
            }
        }
    }
    json!({
        "schema": "synth.operator-update/v1",
        "repo": repo.display().to_string(),
        "describe": describe,
        "head": head,
        "local_tags": local_tags,
        "remote_latest_tag": remote_latest,
        "policy": "Never overwrite a locked synth.exe. Drop the MCP stdio child (/mcps reload), rebuild into target-prod, copy sidecar synth-mcp.exe. Webizen AI Synth tray uses --features native-ui. Signed GitHub Releases: Upgrade button, synth update upgrade, or verify / apply.",
        "auto_replace": false,
        "releases_url": update::RELEASES_URL,
        "signing": update::signing_info(),
        "github": update::github_release_status(fetch_remote)
    })
}

pub fn snapshot() -> Value {
    snapshot_with_fetch(false)
}

pub fn snapshot_with_fetch(fetch_remote: bool) -> Value {
    json!({
        "schema": "synth.operator-status/v1",
        "binary": std::env::current_exe().ok().map(|p| p.display().to_string()),
        "version": crate::agent_index::RELEASE_VERSION,
        "role": crate::agent_index::ROLE,
        "runtime": crate::agent_index::RUNTIME,
        "morphisms": crate::production::assets::OPERATIONS.len(),
        "synth_tools": crate::mcp_full::StandaloneSynthMcp::synth_tools().len(),
        "input_root": workspace::effective_input_root().map(|p| p.display().to_string()),
        "output_root": workspace::effective_output_root().map(|p| p.display().to_string()),
        "workspace": workspace::status_json(),
        "app": branding::APP_DISPLAY_NAME,
        "pid": std::process::id(),
        "encyclopedia": "ecopunk",
        "gpu": crate::session_admission::detect_runtime_and_gpu_profile(None),
        "rules": rules_document(),
        "update": update_status(fetch_remote),
        "events": recent_events(),
        "bookmarks": bookmarks::summary(),
        "jobs": jobs::summary(),
        "colab_schedules": crate::mcp_full::colab::schedules_summary(),
        "platforms": ["windows", "macos", "linux"],
        "tray": if cfg!(feature = "native-ui") {
            "Webizen AI Synth system tray (Windows, macOS, Linux). Close hides the window; left-click restores. Right-click for Show / Operator / Studio / Upgrade / Exit."
        } else {
            "Build with --features native-ui for the Webizen AI Synth system tray. Browser /operator is the headless shell."
        }
    })
}

/// `synth operator [--port N] [--no-browser] [--headless]`
pub fn run_cli(args: &[String]) -> Result<(), String> {
    let mut port = None;
    let mut open_browser = true;
    let mut headless = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--port" => {
                i += 1;
                let raw = args.get(i).ok_or("Usage: synth operator [--port PORT] [--no-browser] [--headless]")?;
                port = Some(raw.parse::<u16>().map_err(|_| "port must be u16")?);
            }
            "--no-browser" => open_browser = false,
            "--headless" => headless = true,
            other => return Err(format!("Unknown `synth operator` flag `{other}`")),
        }
        i += 1;
    }
    let url = crate::web_server::spawn_background_server(port)?;
    jobs::spawn_scheduler();
    let operator_url = format!("{url}/operator");
    println!("{} workbench {operator_url}", branding::APP_DISPLAY_NAME);
    println!("Studio {url}  (Webizen AI Synth tray on Windows/macOS/Linux with --features native-ui)");
    if open_browser {
        crate::web_server::open_in_system_browser(&operator_url);
    }
    #[cfg(all(feature = "native-ui", not(target_os = "linux")))]
    if !headless {
        aether_tray::launch(url);
        return Ok(());
    }
    #[cfg(all(feature = "native-ui", target_os = "linux"))]
    if !headless {
        crate::native_ui::launch_operator_native(url)?;
        return Ok(());
    }
    #[cfg(not(feature = "native-ui"))]
    let _ = headless;
    println!("Headless operator running. Ctrl+C exits. Open {operator_url}");
    loop {
        std::thread::sleep(std::time::Duration::from_secs(60));
    }
}
