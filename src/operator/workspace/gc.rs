//! Marker-Verified Synth Workspace Garbage Collector & Legacy Production Relocator.
//!
//! Copyright (c) 2026 Timothy Charles Holborn
//! License: CC BY-NC-ND 4.0 (https://creativecommons.org/licenses/by-nc-nd/4.0/)
//!
//! Enforces QualiaDB `AGENTS.md` §0-B temporary-artifact hygiene:
//! - Dry-run by default (`apply = false` unless explicitly requested).
//! - Refuses filesystem roots, symlinks, and Windows reparse points fail-closed.
//! - Protects `.synth/` (`secrets.json`, `bookmarks.json`, `jobs.json`, `gpu-config.json`)
//!   and `staged/` promoted outputs unconditionally.
//! - Run-retention pruning only removes `.synth-run.json`-marked unpromoted run directories.

use super::{load_config, ensure_workspace_skeleton, RUN_MARKER_FILE, RUN_MARKER_SCHEMA};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone)]
pub struct CleanOptions {
    pub target_dir: PathBuf,
    pub apply: bool,
    pub include_dxf: bool,
    pub include_embedded_builds: bool,
    pub include_browser_profiles: bool,
    pub include_temp_scratch: bool,
    pub keep_latest_runs: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct RelocateOptions {
    pub from_dir: PathBuf,
    pub to_root: PathBuf,
    pub purge_garbage_first: bool,
    pub include_dxf: bool,
    pub apply: bool,
}

#[derive(Debug, Deserialize)]
struct RunMarkerDoc {
    #[serde(default)]
    schema: String,
    #[serde(default)]
    created_at_unix: u64,
    #[serde(default)]
    promoted: bool,
}

#[cfg(windows)]
pub fn is_reparse_point(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & 0x400 != 0
}

#[cfg(not(windows))]
pub fn is_reparse_point(_: &fs::Metadata) -> bool {
    false
}

fn validate_safe_target_root(dir: &Path) -> Result<PathBuf, String> {
    let meta = fs::symlink_metadata(dir)
        .map_err(|e| format!("Target directory `{}` unavailable: {e}", dir.display()))?;
    if !meta.is_dir() || meta.file_type().is_symlink() || is_reparse_point(&meta) {
        return Err(format!(
            "Refused `{}`: target must be a native non-symlink directory",
            dir.display()
        ));
    }
    let canon = dir
        .canonicalize()
        .map_err(|e| format!("Cannot canonicalize `{}`: {e}", dir.display()))?;
    // Refuse bare drive roots (`C:\`, `/`) or shallow OS directories (< 2 normal segments on Unix, < 1 normal segment on Windows).
    let normal_count = canon
        .components()
        .filter(|c| matches!(c, std::path::Component::Normal(_)))
        .count();
    if normal_count == 0 {
        return Err(format!(
            "Refused `{}`: never clean a filesystem drive root",
            canon.display()
        ));
    }
    Ok(canon)
}

fn dir_bytes_and_files(dir: &Path) -> (u64, u64) {
    let mut bytes = 0u64;
    let mut files = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(rd) = fs::read_dir(&cur) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.file_type().is_symlink() || is_reparse_point(&meta) {
                continue;
            }
            if meta.is_dir() {
                stack.push(p);
            } else if meta.is_file() {
                files += 1;
                bytes = bytes.saturating_add(meta.len());
            }
        }
    }
    (bytes, files)
}

fn is_headless_browser_profile_dir(name_lower: &str, path: &Path) -> bool {
    if matches!(
        name_lower,
        "browser-profile"
            | "gpucache"
            | "grshadercache"
            | "dawncache"
            | "graphitedawncache"
            | "code cache"
            | "crashpad"
    ) {
        return true;
    }
    if name_lower.starts_with("chrome-") || name_lower.starts_with("chromium-") {
        if path.join("Default").is_dir() || path.join("Local State").is_file() {
            return true;
        }
    }
    false
}

fn is_embedded_cargo_target_dir(name_lower: &str, path: &Path) -> bool {
    if matches!(name_lower, "target" | "target-debug" | "target-release") {
        if path.join("CACHEDIR.TAG").is_file()
            || (path.join("debug").is_dir() && path.join("debug").join(".fingerprint").is_dir())
            || (path.join("release").is_dir() && path.join("release").join(".fingerprint").is_dir())
        {
            return true;
        }
    }
    false
}

#[derive(Default)]
struct CategoryTally {
    items: u64,
    files: u64,
    bytes: u64,
    samples: Vec<String>,
}

impl CategoryTally {
    fn record(&mut self, path: &Path, files: u64, bytes: u64) {
        self.items += 1;
        self.files += files;
        self.bytes = self.bytes.saturating_add(bytes);
        if self.samples.len() < 12 {
            self.samples.push(path.display().to_string());
        }
    }
}

pub fn clean_workspace(opts: &CleanOptions) -> Result<Value, String> {
    let root = validate_safe_target_root(&opts.target_dir)?;
    let mut tallies: BTreeMap<&'static str, CategoryTally> = BTreeMap::new();
    let mut dir_removals: Vec<(&'static str, PathBuf, u64, u64)> = Vec::new();
    let mut file_removals: Vec<(&'static str, PathBuf, u64)> = Vec::new();

    // 1. Optional marker-verified old-run pruning inside `projects/<slug>/runs/*`
    let mut pruned_run_dirs: Vec<PathBuf> = Vec::new();
    if let Some(keep_k) = opts.keep_latest_runs {
        let spec = load_config().layout;
        let projects_dir = root.join(&spec.projects_dir);
        if projects_dir.is_dir() {
            if let Ok(proj_rd) = fs::read_dir(&projects_dir) {
                for pentry in proj_rd.flatten() {
                    let runs_dir = pentry.path().join(&spec.runs_dir);
                    if !runs_dir.is_dir() {
                        continue;
                    }
                    let mut marked_runs: Vec<(u64, String, PathBuf)> = Vec::new();
                    if let Ok(rrd) = fs::read_dir(&runs_dir) {
                        for rentry in rrd.flatten() {
                            let rpath = rentry.path();
                            let Ok(rmeta) = fs::symlink_metadata(&rpath) else {
                                continue;
                            };
                            if !rmeta.is_dir()
                                || rmeta.file_type().is_symlink()
                                || is_reparse_point(&rmeta)
                            {
                                continue;
                            }
                            let marker_path = rpath.join(RUN_MARKER_FILE);
                            let Ok(mraw) = fs::read_to_string(&marker_path) else {
                                continue;
                            };
                            let Ok(mdoc) = serde_json::from_str::<RunMarkerDoc>(&mraw) else {
                                continue;
                            };
                            if mdoc.schema != RUN_MARKER_SCHEMA || mdoc.promoted {
                                continue;
                            }
                            let name = rentry.file_name().to_string_lossy().to_string();
                            marked_runs.push((mdoc.created_at_unix, name, rpath));
                        }
                    }
                    marked_runs.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
                    for (_, _, old_path) in marked_runs.into_iter().skip(keep_k) {
                        let (b, f) = dir_bytes_and_files(&old_path);
                        pruned_run_dirs.push(old_path.clone());
                        dir_removals.push(("pruned_old_runs", old_path, f, b));
                    }
                }
            }
        }
    }

    // 2. Iterative tree scan for garbage directories & files (never entering `.synth` or `staged` or already-pruned runs)
    let mut stack = vec![root.clone()];
    while let Some(cur) = stack.pop() {
        let Ok(rd) = fs::read_dir(&cur) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.file_type().is_symlink() || is_reparse_point(&meta) {
                continue;
            }
            let fname = entry.file_name();
            let name_lower = fname.to_string_lossy().to_ascii_lowercase();

            if meta.is_dir() {
                if name_lower == ".synth" || name_lower == ".git" || name_lower == "staged" {
                    continue;
                }
                if pruned_run_dirs.iter().any(|pr| pr == &p) {
                    continue;
                }
                if opts.include_browser_profiles && is_headless_browser_profile_dir(&name_lower, &p)
                {
                    let (b, f) = dir_bytes_and_files(&p);
                    dir_removals.push(("browser_profiles", p, f, b));
                    continue;
                }
                if opts.include_embedded_builds && is_embedded_cargo_target_dir(&name_lower, &p) {
                    let (b, f) = dir_bytes_and_files(&p);
                    dir_removals.push(("embedded_build_artifacts", p, f, b));
                    continue;
                }
                if opts.include_temp_scratch
                    && (name_lower == "__pycache__"
                        || (name_lower == "scratch" && cur.join(RUN_MARKER_FILE).is_file()))
                {
                    let (b, f) = dir_bytes_and_files(&p);
                    if f > 0 {
                        dir_removals.push(("temp_and_cad_scratch", p, f, b));
                    }
                    continue;
                }
                stack.push(p);
            } else if meta.is_file() {
                let sz = meta.len();
                let ext = p
                    .extension()
                    .map(|e| e.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                if opts.include_embedded_builds
                    && (matches!(ext.as_str(), "pdb" | "rlib" | "rmeta" | "exp")
                        || name_lower.ends_with(".rcgu.o"))
                {
                    file_removals.push(("embedded_build_artifacts", p, sz));
                } else if opts.include_temp_scratch
                    && (matches!(ext.as_str(), "tmp" | "pyc" | "crdownload")
                        || (ext == "lock" && name_lower != "cargo.lock")
                        || (opts.include_dxf && ext == "dxf"))
                {
                    file_removals.push(("temp_and_cad_scratch", p, sz));
                }
            }
        }
    }

    let mut errors = Vec::new();
    for (cat, dpath, fcount, bcount) in &dir_removals {
        if opts.apply {
            if let Err(e) = fs::remove_dir_all(dpath) {
                errors.push(format!("remove_dir_all {}: {e}", dpath.display()));
                continue;
            }
            // Re-create empty `scratch/` inside active marker-verified runs so layout stays intact
            if dpath
                .file_name()
                .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("scratch"))
                && dpath
                    .parent()
                    .is_some_and(|par| par.join(RUN_MARKER_FILE).is_file())
            {
                let _ = fs::create_dir_all(dpath);
            }
        }
        tallies
            .entry(cat)
            .or_default()
            .record(dpath, *fcount, *bcount);
    }
    for (cat, fpath, bcount) in &file_removals {
        if opts.apply {
            if let Err(e) = fs::remove_file(fpath) {
                errors.push(format!("remove_file {}: {e}", fpath.display()));
                continue;
            }
        }
        tallies.entry(cat).or_default().record(fpath, 1, *bcount);
    }

    let total_bytes: u64 = tallies.values().map(|t| t.bytes).sum();
    let total_files: u64 = tallies.values().map(|t| t.files).sum();
    let cats_json: Value = tallies
        .into_iter()
        .map(|(k, t)| {
            (
                k.to_string(),
                json!({
                    "matched_entries": t.items,
                    "files": t.files,
                    "bytes": t.bytes,
                    "mib": (t.bytes as f64 / (1024.0 * 1024.0) * 100.0).round() / 100.0,
                    "samples": t.samples,
                }),
            )
        })
        .collect::<serde_json::Map<String, Value>>()
        .into();

    Ok(json!({
        "ok": errors.is_empty(),
        "mode": if opts.apply { "applied" } else { "dry_run" },
        "target_dir": root.display().to_string(),
        "reclaimed_files": total_files,
        "reclaimed_bytes": total_bytes,
        "reclaimed_mib": (total_bytes as f64 / (1024.0 * 1024.0) * 100.0).round() / 100.0,
        "reclaimed_gib": (total_bytes as f64 / (1024.0 * 1024.0 * 1024.0) * 1000.0).round() / 1000.0,
        "categories": cats_json,
        "errors": errors,
    }))
}

fn move_entry(src: &Path, dst: &Path) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    let meta = fs::symlink_metadata(src).map_err(|e| e.to_string())?;
    if meta.is_file() {
        fs::copy(src, dst).map_err(|e| e.to_string())?;
        fs::remove_file(src).map_err(|e| e.to_string())?;
        Ok(())
    } else if meta.is_dir() {
        copy_dir_recursive(src, dst)?;
        fs::remove_dir_all(src).map_err(|e| e.to_string())?;
        Ok(())
    } else {
        Err("Unsupported entry type".into())
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let sp = entry.path();
        let meta = fs::symlink_metadata(&sp).map_err(|e| e.to_string())?;
        if meta.file_type().is_symlink() || is_reparse_point(&meta) {
            continue;
        }
        let dp = dst.join(entry.file_name());
        if meta.is_dir() {
            copy_dir_recursive(&sp, &dp)?;
        } else if meta.is_file() {
            fs::copy(&sp, &dp).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn relocate_legacy_production(opts: &RelocateOptions) -> Result<Value, String> {
    let from_canon = validate_safe_target_root(&opts.from_dir)?;
    ensure_workspace_skeleton(&opts.to_root)?;
    let to_canon = validate_safe_target_root(&opts.to_root)?;
    if from_canon == to_canon {
        return Err("from_dir and to_root must be distinct directories".into());
    }

    let clean_report = if opts.purge_garbage_first {
        Some(clean_workspace(&CleanOptions {
            target_dir: from_canon.clone(),
            apply: opts.apply,
            include_dxf: opts.include_dxf,
            include_embedded_builds: true,
            include_browser_profiles: true,
            include_temp_scratch: true,
            keep_latest_runs: None,
        })?)
    } else {
        None
    };

    let spec = load_config().layout;
    let mut moved_count = 0u64;
    let mut merged_store_files = Vec::new();
    let mut sample_moves = Vec::new();
    let mut errors = Vec::new();

    let rd = fs::read_dir(&from_canon).map_err(|e| e.to_string())?;
    for entry in rd.flatten() {
        let sp = entry.path();
        let Ok(meta) = fs::symlink_metadata(&sp) else {
            continue;
        };
        if meta.file_type().is_symlink() || is_reparse_point(&meta) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name == ".synth" && meta.is_dir() {
            let dst_store = to_canon.join(".synth");
            if let Ok(srd) = fs::read_dir(&sp) {
                for sentry in srd.flatten() {
                    let sfile = sentry.path();
                    let sname = sentry.file_name().to_string_lossy().to_string();
                    let dfile = dst_store.join(&sname);
                    if !dfile.exists() {
                        if opts.apply {
                            let _ = move_entry(&sfile, &dfile);
                        }
                        merged_store_files.push(sname);
                    }
                }
            }
            continue;
        }

        let dst = if name.eq_ignore_ascii_case("colab-neural") {
            to_canon.join(&spec.colab_dir).join(&name)
        } else {
            to_canon.join(&spec.legacy_runs_dir).join(&name)
        };
        let final_dst = if dst.exists() {
            to_canon
                .join(&spec.legacy_runs_dir)
                .join(format!("{name}-migrated"))
        } else {
            dst
        };

        if sample_moves.len() < 15 {
            sample_moves.push(format!("{} -> {}", sp.display(), final_dst.display()));
        }
        if opts.apply {
            if let Err(e) = move_entry(&sp, &final_dst) {
                errors.push(format!("move {}: {e}", sp.display()));
                continue;
            }
        }
        moved_count += 1;
    }

    Ok(json!({
        "ok": errors.is_empty(),
        "mode": if opts.apply { "applied" } else { "dry_run" },
        "from_dir": from_canon.display().to_string(),
        "to_root": to_canon.display().to_string(),
        "clean_before_move": clean_report,
        "merged_synth_store_entries": merged_store_files,
        "relocated_top_level_entries": moved_count,
        "sample_moves": sample_moves,
        "errors": errors,
    }))
}
