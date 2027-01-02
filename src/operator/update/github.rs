// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde_json::{json, Value};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use super::{
    install_dest, sha256_file, to_hex, verify_artifact, would_overwrite_running_exe,
    GITHUB_API_LATEST, RELEASES_URL,
};

const USER_AGENT: &str = "Webizen-AI-Synth/0.1 (https://github.com/mediaprophet/synth)";
const UPGRADE_MAX_BYTES: u64 = 512 * 1024 * 1024;
const GITHUB_TIMEOUT: Duration = Duration::from_secs(20);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);

pub fn platform_portable_name() -> &'static str {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        "synth-windows-x86_64.exe"
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        "synth-macos-aarch64"
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        "synth-macos-x86_64"
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        "synth-linux-x86_64"
    }
    #[cfg(not(any(
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64"),
    )))]
    {
        "synth-unknown"
    }
}

fn installer_name_matches(name: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        name == "WebizenAI-Synth-Setup-windows-x86_64.exe"
    }
    #[cfg(target_os = "macos")]
    {
        name.starts_with("WebizenAI-Synth-macos-") && name.ends_with(".dmg")
    }
    #[cfg(target_os = "linux")]
    {
        name.starts_with("webizen-ai-synth_") && name.ends_with("_amd64.deb")
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        false
    }
}

fn asset_url(assets: &[Value], name: &str) -> Option<(String, u64)> {
    for asset in assets {
        if asset.get("name").and_then(Value::as_str) != Some(name) {
            continue;
        }
        let url = asset.get("browser_download_url").and_then(Value::as_str)?;
        let size = asset.get("size").and_then(Value::as_u64).unwrap_or(0);
        return Some((url.to_owned(), size));
    }
    None
}

/// Map a GitHub Releases JSON document onto this platform's signed portable.
pub fn parse_github_release(body: &Value) -> Result<Value, String> {
    let tag = body
        .get("tag_name")
        .and_then(Value::as_str)
        .ok_or("GitHub release missing tag_name")?;
    let html_url = body
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or(RELEASES_URL);
    let assets = body
        .get("assets")
        .and_then(Value::as_array)
        .ok_or("GitHub release missing assets")?;
    let portable = platform_portable_name();
    let sig_name = format!("{portable}.sig");
    let (portable_url, portable_bytes) = asset_url(assets, portable)
        .ok_or_else(|| format!("latest release {tag} has no {portable}"))?;
    let (sig_url, _) = asset_url(assets, &sig_name)
        .ok_or_else(|| format!("latest release {tag} has no {sig_name}"))?;
    let mut installer = Value::Null;
    let mut installer_url = Value::Null;
    for asset in assets {
        let Some(name) = asset.get("name").and_then(Value::as_str) else {
            continue;
        };
        if !installer_name_matches(name) {
            continue;
        }
        if let Some(url) = asset.get("browser_download_url").and_then(Value::as_str) {
            installer = json!(name);
            installer_url = json!(url);
            break;
        }
    }
    Ok(json!({
        "tag": tag,
        "html_url": html_url,
        "portable": portable,
        "portable_url": portable_url,
        "portable_bytes": portable_bytes,
        "sig": sig_name,
        "sig_url": sig_url,
        "installer": installer,
        "installer_url": installer_url
    }))
}

fn fetch_github_latest() -> Result<Value, String> {
    let agent = crate::pq_tls::agent(GITHUB_TIMEOUT, 5, USER_AGENT);
    let response = agent
        .get(GITHUB_API_LATEST)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .set("X-GitHub-Api-Version", "2022-11-28")
        .call()
        .map_err(|e| format!("GitHub Releases API: {e}"))?;
    let mut reader = response.into_reader();
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let n = reader
            .read(&mut chunk)
            .map_err(|e| format!("GitHub Releases API read: {e}"))?;
        if n == 0 {
            break;
        }
        if buf.len().saturating_add(n) > 1024 * 1024 {
            return Err("GitHub Releases API response exceeds 1 MiB".into());
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let body: Value =
        serde_json::from_slice(&buf).map_err(|e| format!("GitHub Releases JSON: {e}"))?;
    parse_github_release(&body)
}

/// Latest GitHub Release for this platform. `fetch_remote=false` stays Null so
/// the operator poll does not hit api.github.com every few seconds.
pub fn github_release_status(fetch_remote: bool) -> Value {
    if !fetch_remote {
        return Value::Null;
    }
    match fetch_github_latest() {
        Ok(v) => v,
        Err(e) => json!({ "error": e }),
    }
}

fn update_cache_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe
        .parent()
        .ok_or_else(|| "current exe has no parent directory".to_string())?
        .join("updates");
    fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    Ok(dir)
}

pub(super) fn upgrade_install_dest() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe
        .parent()
        .ok_or_else(|| "current exe has no parent directory".to_string())?
        .to_path_buf();
    let stem = exe
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("synth");
    let ext = exe
        .extension()
        .and_then(|s| s.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_default();
    Ok(dir.join(format!("{stem}.new{ext}")))
}

fn download_to_file(url: &str, dest: &Path, max_bytes: u64) -> Result<u64, String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("update URL must be http(s)".into());
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    let agent = crate::pq_tls::agent(DOWNLOAD_TIMEOUT, 8, USER_AGENT);
    let response = agent
        .get(url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/octet-stream")
        .call()
        .map_err(|e| format!("download {url}: {e}"))?;
    let final_url = response.get_url().to_owned();
    if !(final_url.starts_with("https://") || final_url.starts_with("http://")) {
        return Err("redirect left http(s)".into());
    }
    if let Some(len) = response
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
    {
        if len > max_bytes {
            return Err(format!("artifact is {len} bytes; cap is {max_bytes}"));
        }
    }
    let tmp = {
        let mut name = dest.file_name().unwrap_or_default().to_os_string();
        name.push(".part");
        dest.with_file_name(name)
    };
    let mut file = fs::File::create(&tmp).map_err(|e| format!("create {}: {e}", tmp.display()))?;
    let mut reader = response.into_reader();
    let mut written = 0u64;
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("read {url}: {e}")
        })?;
        if n == 0 {
            break;
        }
        written = written.saturating_add(n as u64);
        if written > max_bytes {
            let _ = fs::remove_file(&tmp);
            return Err(format!("download exceeded {max_bytes} bytes"));
        }
        file.write_all(&buf[..n]).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("write {}: {e}", tmp.display())
        })?;
    }
    drop(file);
    fs::rename(&tmp, dest).map_err(|e| format!("rename {}: {e}", dest.display()))?;
    Ok(written)
}

/// Atomically or live-rename-swap a verified binary onto a target path (e.g. `synth.exe` or `synth-mcp.exe`),
/// moving any running locked binary aside to `<stem>.prev<ext>` so that Windows and Unix can place the new
/// binary at the canonical executable path immediately while keeping `<stem>.new<ext>` staged.
fn try_live_rename_swap_target(verified_artifact: &Path, target: &Path) -> Value {
    let stem = target
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("synth");
    let ext = target
        .extension()
        .and_then(|s| s.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_default();
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    let prev_path = parent.join(format!("{stem}.prev{ext}"));

    // 1. If a direct overwrite works (unlocked file), do it directly
    if !would_overwrite_running_exe(target) {
        if fs::copy(verified_artifact, target).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(target, fs::Permissions::from_mode(0o755));
            }
            return json!({
                "target": target.display().to_string(),
                "status": "replaced_direct"
            });
        }
    }

    // 2. Windows & Unix live-rename dance: clean up any old unlocked `.prev`, rename live target -> `.prev`, then copy new binary to target
    let _ = fs::remove_file(&prev_path);
    if target.exists() && fs::rename(target, &prev_path).is_ok() {
        match fs::copy(verified_artifact, target) {
            Ok(_) => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(target, fs::Permissions::from_mode(0o755));
                }
                return json!({
                    "target": target.display().to_string(),
                    "moved_running_to": prev_path.display().to_string(),
                    "status": "live_rename_swapped"
                });
            }
            Err(e) => {
                // Roll back rename if copy failed
                let _ = fs::rename(&prev_path, target);
                return json!({
                    "target": target.display().to_string(),
                    "status": "staged_only",
                    "detail": e.to_string()
                });
            }
        }
    }

    json!({
        "target": target.display().to_string(),
        "status": "staged_only"
    })
}

/// Return `true` when `name` is a stale updater leftover (`synth*.prev*` or `synth*.new*`).
pub(crate) fn is_stale_updater_leftover_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("synth") && (lower.contains(".prev") || lower.contains(".new"))
}

/// Best-effort cleanup of stale unlocked updater leftovers (`synth*.prev*`, `synth*.new*`)
/// inside `dir` and stale cached downloads inside `dir/updates/`.
pub(crate) fn cleanup_stale_updater_leftovers(dir: &Path, keep_paths: &[&Path]) -> Vec<String> {
    let keep_norm: Vec<PathBuf> = keep_paths
        .iter()
        .map(|p| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()))
        .collect();
    let is_kept = |p: &Path| {
        let norm = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        keep_norm.iter().any(|k| k == &norm)
    };
    let mut removed = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if !meta.is_file() || meta.file_type().is_symlink() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if !is_stale_updater_leftover_name(name)
                || is_kept(&path)
                || would_overwrite_running_exe(&path)
            {
                continue;
            }
            if fs::remove_file(&path).is_ok() {
                removed.push(name.to_string());
            }
        }
    }
    let updates_dir = dir.join("updates");
    if updates_dir.is_dir() {
        let mut remaining = 0usize;
        if let Ok(entries) = fs::read_dir(&updates_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let Ok(meta) = fs::symlink_metadata(&path) else {
                    remaining += 1;
                    continue;
                };
                if !meta.is_file() || meta.file_type().is_symlink() || is_kept(&path) {
                    remaining += 1;
                    continue;
                }
                if fs::remove_file(&path).is_ok() {
                    if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                        removed.push(format!("updates/{name}"));
                    }
                } else {
                    remaining += 1;
                }
            }
        }
        if remaining == 0 {
            let _ = fs::remove_dir(&updates_dir);
        }
    }
    removed.sort();
    removed
}

/// Download the latest signed portable, verify Ed25519, copy to a sibling
/// `synth.new.exe` (or platform equivalent), live-rename-swap canonical
/// `synth` / `synth-mcp` / `synth-audit` binaries in `dest_dir` (moving any running locked binary
/// aside to `.prev.exe` without overwriting its mapped image in-place), and prune stale leftovers.
pub fn upgrade_latest() -> Result<Value, String> {
    upgrade_latest_in(None)
}

pub fn upgrade_latest_in(dest_dir: Option<&Path>) -> Result<Value, String> {
    let release = fetch_github_latest()?;
    let portable_url = release
        .get("portable_url")
        .and_then(Value::as_str)
        .ok_or("GitHub release missing portable_url")?;
    let sig_url = release
        .get("sig_url")
        .and_then(Value::as_str)
        .ok_or("GitHub release missing sig_url")?;
    let portable_name = release
        .get("portable")
        .and_then(Value::as_str)
        .unwrap_or_else(|| platform_portable_name());
    let sig_name = release
        .get("sig")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{portable_name}.sig"));
    let cache = update_cache_dir()?;
    let artifact = cache.join(portable_name);
    let sig = cache.join(sig_name);
    let downloaded = download_to_file(portable_url, &artifact, UPGRADE_MAX_BYTES)?;
    download_to_file(sig_url, &sig, 32 * 1024)?;
    let verified = verify_artifact(&artifact, Some(&sig))?;
    let new_sha = verified
        .get("sha256")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let current_sha = std::env::current_exe()
        .ok()
        .and_then(|p| sha256_file(&p).ok())
        .map(|d| to_hex(&d));
    if dest_dir.is_none() && current_sha.as_deref() == Some(new_sha.as_str()) {
        let cleaned = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .map(|dir| cleanup_stale_updater_leftovers(&dir, &[]))
            .unwrap_or_default();
        return Ok(json!({
            "schema": "synth.update-upgrade/v1",
            "ok": true,
            "already_current": true,
            "tag": release.get("tag"),
            "sha256": new_sha,
            "artifact": artifact.display().to_string(),
            "cleaned_leftovers": cleaned,
            "auto_replace": false,
            "releases_url": release.get("html_url").cloned().unwrap_or_else(|| json!(RELEASES_URL)),
            "policy": "Running binary already matches the latest signed portable. Stale unlocked updater leftovers were pruned."
        }));
    }
    let dest = if let Some(dir) = dest_dir {
        fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
        let ext = if cfg!(windows) { ".exe" } else { "" };
        dir.join(format!("synth.new{ext}"))
    } else {
        upgrade_install_dest()?
    };
    if would_overwrite_running_exe(&dest) {
        return Err(
            "refusing to overwrite the running synth.exe; drop the MCP child or copy the sibling .new file"
                .into(),
        );
    }
    fs::copy(&artifact, &dest).map_err(|e| format!("copy to {}: {e}", dest.display()))?;

    // Also attempt safe live-rename swap onto canonical `synth`, `synth-mcp`, and `synth-audit`
    let target_dir = dest
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let synth_bin = target_dir.join(format!("synth{ext}"));
    let synth_mcp_bin = target_dir.join(format!("synth-mcp{ext}"));
    let synth_audit_bin = target_dir.join(format!("synth-audit{ext}"));
    let mut swapped = Vec::new();
    let synth_swap = try_live_rename_swap_target(&artifact, &synth_bin);
    let synth_swapped_ok = synth_swap
        .get("status")
        .and_then(Value::as_str)
        .is_some_and(|s| s != "staged_only");
    swapped.push(synth_swap);
    if cfg!(windows) || synth_mcp_bin.exists() || target_dir.join("synth-mcp.exe").exists() {
        swapped.push(try_live_rename_swap_target(&artifact, &synth_mcp_bin));
    }
    swapped.push(try_live_rename_swap_target(&artifact, &synth_audit_bin));

    let mut keep_owned: Vec<PathBuf> = Vec::new();
    if synth_swapped_ok {
        let _ = fs::remove_file(&dest);
    } else {
        keep_owned.push(dest.clone());
    }
    for item in &swapped {
        if let Some(moved) = item.get("moved_running_to").and_then(Value::as_str) {
            keep_owned.push(PathBuf::from(moved));
        }
    }
    let keep_refs: Vec<&Path> = keep_owned.iter().map(PathBuf::as_path).collect();
    let cleaned_leftovers = cleanup_stale_updater_leftovers(&target_dir, &keep_refs);

    Ok(json!({
        "schema": "synth.update-upgrade/v1",
        "ok": true,
        "already_current": false,
        "tag": release.get("tag"),
        "artifact": artifact.display().to_string(),
        "installed": dest.display().to_string(),
        "live_swapped_targets": swapped,
        "cleaned_leftovers": cleaned_leftovers,
        "sha256": new_sha,
        "bytes": downloaded,
        "installer": release.get("installer"),
        "installer_url": release.get("installer_url"),
        "auto_replace": false,
        "releases_url": release.get("html_url").cloned().unwrap_or_else(|| json!(RELEASES_URL)),
        "policy": "Canonical synth, synth-mcp, and synth-audit refreshed (live-rename-swapping locked images to .prev) and stale unlocked leftovers pruned. Reload MCP (/mcps reload) to spawn the updated binary."
    }))
}

/// Copy a verified artifact next to the running binary. Never overwrites a locked exe.
pub fn apply_artifact(
    artifact: &Path,
    sig: Option<&Path>,
    dest_dir: Option<&Path>,
) -> Result<Value, String> {
    let verified = verify_artifact(artifact, sig)?;
    let dest = install_dest(artifact, dest_dir)?;
    if would_overwrite_running_exe(&dest) {
        return Err(
            "refusing to overwrite the running synth.exe; drop the MCP child or copy the sibling .new file"
                .into(),
        );
    }
    fs::copy(artifact, &dest).map_err(|e| format!("copy to {}: {e}", dest.display()))?;
    Ok(json!({
        "schema": "synth.update-apply/v1",
        "ok": true,
        "artifact": artifact.display().to_string(),
        "installed": dest.display().to_string(),
        "sha256": verified["sha256"],
        "auto_replace": false,
        "policy": "Never overwrite a locked synth.exe. Point MCP at the new sidecar, then /mcps reload."
    }))
}
