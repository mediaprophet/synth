//! Arbitrary `K` hosts × `G` GPUs × `N` displays/tiles planner (`H6-Master`) with zero
//! hardcoded scaling caps, optional `5–10%` overscan guard-band, deterministic work-stealing
//! assignment (`HeadlessTilePool`-compatible), atomic file writes, path-isolation checks,
//! and strict Master SHA-256 immutability verification.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Minimum recommended overscan guard-band fraction (`5%`) for multi-tile boundary filters.
pub const RECOMMENDED_OVERSCAN_MIN: f32 = 0.05;
/// Maximum recommended overscan guard-band fraction (`10%`) for multi-tile boundary filters.
pub const RECOMMENDED_OVERSCAN_MAX: f32 = 0.10;
/// Hard fail-closed ceiling on overscan guard-band fraction (`25%`).
pub const MAX_OVERSCAN_FRACTION: f32 = 0.25;

/// Worker node/GPU slot matching `anvil_core::cluster_sync::TilePoolWorker`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TileWorkerSlot {
    pub host_index: u32,
    pub adapter_index: u32,
    pub ema_gpu_ms: f64,
    pub online: bool,
}

/// Deterministic tile-to-worker assignment compatible with `HeadlessTilePool`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileAssignment {
    pub tile_id: u32,
    pub col: u32,
    pub row: u32,
    pub host_index: u32,
    pub adapter_index: u32,
    pub reassigned_from_drop: bool,
}

/// Spatial pixel bounds of one tile inside the arbitrary-resolution master frame,
/// carrying both its exact non-overlapping core window and its overscan render window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileWindow {
    pub tile_id: u32,
    pub col: u32,
    pub row: u32,
    pub core_x: u32,
    pub core_y: u32,
    pub core_w: u32,
    pub core_h: u32,
    pub render_x: u32,
    pub render_y: u32,
    pub render_w: u32,
    pub render_h: u32,
    pub pad_left: u32,
    pub pad_top: u32,
    pub pad_right: u32,
    pub pad_bottom: u32,
}

/// Input parameters for planning an arbitrary-scale `H6-Master` export.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct H6MasterTopologyRequest {
    pub master_width: u32,
    pub master_height: u32,
    pub tile_cols: u32,
    pub tile_rows: u32,
    pub host_count: u32,
    pub gpu_count: u32,
    pub display_count: u32,
    pub overscan_fraction: f32,
    pub master_sha256_hex: String,
    pub workers: Vec<TileWorkerSlot>,
}

/// Validated `H6-Master` export plan covering arbitrary `K × G × N` topologies without caps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct H6MasterExportPlan {
    pub master_width: u32,
    pub master_height: u32,
    pub tile_cols: u32,
    pub tile_rows: u32,
    pub tile_count: u32,
    pub host_count: u32,
    pub gpu_count: u32,
    pub display_count: u32,
    pub zero_net_fast_path: bool,
    pub overscan_fraction: f32,
    pub master_sha256_hex: String,
    pub tiles: Vec<TileWindow>,
    pub assignments: Vec<TileAssignment>,
}

/// Compute lowercase 64-character SHA-256 hex digest of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// Validate a lowercase 64-character non-zero SHA-256 hex digest.
pub fn validate_non_zero_sha256_hex(digest: &str, label: &str) -> Result<(), String> {
    if digest.len() != 64
        || !digest
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Err(format!(
            "{label} must be a lowercase 64-character SHA-256 hex digest"
        ));
    }
    if digest.bytes().all(|b| b == b'0') {
        return Err(format!("{label} must not be the all-zero SHA-256 digest"));
    }
    Ok(())
}

/// Validate that `name` is a single safe portable filename (no separators, traversal, or drive).
pub fn validate_single_filename(name: &str) -> Result<&str, String> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains(['/', '\\', '\0', ':'])
        || name.chars().any(char::is_control)
    {
        return Err(format!("Invalid output filename '{name}'"));
    }
    let mut comps = Path::new(name).components();
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(_)), None) => Ok(name),
        _ => Err(format!(
            "Output filename '{name}' must be a single relative path component"
        )),
    }
}

/// Resolve a potentially non-existent path by canonicalizing its deepest existing ancestor
/// and re-appending the remaining relative components.
pub fn canonicalize_deepest_existing(path: &Path) -> Result<PathBuf, String> {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| format!("Failed resolving current dir: {e}"))?
            .join(path)
    };
    let mut tail = Vec::new();
    let mut cur = abs.as_path();
    while !cur.exists() {
        let Some(name) = cur.file_name() else {
            break;
        };
        tail.push(name.to_os_string());
        let Some(parent) = cur.parent() else {
            break;
        };
        cur = parent;
    }
    let mut base = if cur.exists() {
        std::fs::canonicalize(cur)
            .map_err(|e| format!("Failed canonicalizing '{}': {e}", cur.display()))?
    } else {
        cur.to_path_buf()
    };
    for part in tail.into_iter().rev() {
        base.push(part);
    }
    Ok(base)
}

/// Fail closed if `target_path` resolves to the same location as the immutable `master_path`.
pub fn verify_output_distinct_from_master(
    target_path: &Path,
    master_path: &Path,
) -> Result<(), String> {
    let canon_target = canonicalize_deepest_existing(target_path)?;
    let canon_master = canonicalize_deepest_existing(master_path)?;
    if canon_target == canon_master {
        return Err(format!(
            "Refusing to overwrite immutable Master '{}'",
            master_path.display()
        ));
    }
    Ok(())
}

/// Atomically write `bytes` to `target_path` via a unique PID + counter sibling temp file
/// followed by rename, cleaning up the temp file on any write/rename failure.
pub fn atomic_write_bytes(target_path: &Path, bytes: &[u8]) -> Result<(), String> {
    static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);
    let parent = target_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)
        .map_err(|e| format!("Failed creating output dir '{}': {e}", parent.display()))?;
    let stem = target_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".{stem}.tmp-{}-{seq}", std::process::id()));
    if let Err(e) = std::fs::write(&tmp_path, bytes) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!(
            "Failed writing temp file '{}': {e}",
            tmp_path.display()
        ));
    }
    if let Err(e) = std::fs::rename(&tmp_path, target_path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!(
            "Failed renaming '{}' -> '{}': {e}",
            tmp_path.display(),
            target_path.display()
        ));
    }
    Ok(())
}

/// Hash an immutable Master `.hmc` or `.10d` file on disk and verify it matches `expected_sha256_hex`.
pub fn verify_master_immutability(
    master_path: &Path,
    expected_sha256_hex: &str,
) -> Result<String, String> {
    validate_non_zero_sha256_hex(expected_sha256_hex, "expected_master_sha256")?;
    let bytes = std::fs::read(master_path).map_err(|e| {
        format!(
            "Failed reading immutable Master '{}': {e}",
            master_path.display()
        )
    })?;
    let actual = sha256_hex(&bytes);
    if actual != expected_sha256_hex {
        return Err(format!(
            "Master immutability violation on '{}': expected {expected_sha256_hex}, actual {actual}",
            master_path.display()
        ));
    }
    Ok(actual)
}

/// Build an arbitrary-resolution, N-tile `H6-Master` export plan with zero hardcoded caps
/// on hosts, GPUs, displays, or tile counts, and deterministic work-stealing assignments.
pub fn plan_h6_master_export(req: &H6MasterTopologyRequest) -> Result<H6MasterExportPlan, String> {
    if req.master_width == 0 || req.master_height == 0 {
        return Err("Master resolution dimensions must both be > 0".into());
    }
    if req.tile_cols == 0 || req.tile_rows == 0 {
        return Err("Tile grid dimensions (tile_cols, tile_rows) must both be > 0".into());
    }
    if req.tile_cols > req.master_width || req.tile_rows > req.master_height {
        return Err("Tile grid cannot have more columns/rows than master pixels".into());
    }
    if req.host_count == 0 || req.gpu_count == 0 || req.display_count == 0 {
        return Err("Topology host_count, gpu_count, and display_count must all be > 0".into());
    }
    if !req.overscan_fraction.is_finite()
        || req.overscan_fraction < 0.0
        || req.overscan_fraction > MAX_OVERSCAN_FRACTION
    {
        return Err(format!(
            "overscan_fraction ({}) must be finite and within [0.0, {MAX_OVERSCAN_FRACTION}]",
            req.overscan_fraction
        ));
    }
    validate_non_zero_sha256_hex(&req.master_sha256_hex, "master_sha256_hex")?;

    let mut seen_workers = BTreeSet::new();
    for w in &req.workers {
        if w.host_index >= req.host_count {
            return Err(format!(
                "Worker host_index {} out of bounds for host_count {}",
                w.host_index, req.host_count
            ));
        }
        if !seen_workers.insert((w.host_index, w.adapter_index)) {
            return Err(format!(
                "Duplicate worker slot (host_index={}, adapter_index={})",
                w.host_index, w.adapter_index
            ));
        }
    }

    let tile_count = req
        .tile_cols
        .checked_mul(req.tile_rows)
        .ok_or("Tile count overflow")?;
    let tile_count_usize = usize::try_from(tile_count).map_err(|_| "Tile count exceeds usize")?;

    let mut tiles = Vec::with_capacity(tile_count_usize);
    for row in 0..req.tile_rows {
        let core_y = ((u64::from(row) * u64::from(req.master_height)) / u64::from(req.tile_rows))
            as u32;
        let next_y = (((u64::from(row) + 1) * u64::from(req.master_height))
            / u64::from(req.tile_rows)) as u32;
        let core_h = next_y - core_y;

        for col in 0..req.tile_cols {
            let core_x = ((u64::from(col) * u64::from(req.master_width)) / u64::from(req.tile_cols))
                as u32;
            let next_x = (((u64::from(col) + 1) * u64::from(req.master_width))
                / u64::from(req.tile_cols)) as u32;
            let core_w = next_x - core_x;

            let pad_x = ((core_w as f32) * req.overscan_fraction).ceil() as u32;
            let pad_y = ((core_h as f32) * req.overscan_fraction).ceil() as u32;

            let render_x = core_x.saturating_sub(pad_x);
            let render_y = core_y.saturating_sub(pad_y);
            let render_x1 = core_x.saturating_add(core_w).saturating_add(pad_x).min(req.master_width);
            let render_y1 = core_y.saturating_add(core_h).saturating_add(pad_y).min(req.master_height);

            let tile_id = row * req.tile_cols + col;
            tiles.push(TileWindow {
                tile_id,
                col,
                row,
                core_x,
                core_y,
                core_w,
                core_h,
                render_x,
                render_y,
                render_w: render_x1 - render_x,
                render_h: render_y1 - render_y,
                pad_left: core_x - render_x,
                pad_top: core_y - render_y,
                pad_right: render_x1 - (core_x + core_w),
                pad_bottom: render_y1 - (core_y + core_h),
            });
        }
    }

    let assignments = assign_tiles_work_stealing_plan(&tiles, &req.workers)?;

    Ok(H6MasterExportPlan {
        master_width: req.master_width,
        master_height: req.master_height,
        tile_cols: req.tile_cols,
        tile_rows: req.tile_rows,
        tile_count,
        host_count: req.host_count,
        gpu_count: req.gpu_count,
        display_count: req.display_count,
        zero_net_fast_path: req.host_count == 1,
        overscan_fraction: req.overscan_fraction,
        master_sha256_hex: req.master_sha256_hex.clone(),
        tiles,
        assignments,
    })
}

/// Deterministic inverse-EMA work-stealing batch assigner (`HeadlessTilePool`-compatible).
pub fn assign_tiles_work_stealing_plan(
    tiles: &[TileWindow],
    workers: &[TileWorkerSlot],
) -> Result<Vec<TileAssignment>, String> {
    if tiles.is_empty() {
        return Err("Cannot schedule zero tiles".into());
    }
    let mut online_count = 0usize;
    let mut any_dropped = false;
    let mut total_inv = 0.0_f64;

    for w in workers {
        if !w.online {
            any_dropped = true;
            continue;
        }
        if !w.ema_gpu_ms.is_finite() || w.ema_gpu_ms <= 0.0 {
            return Err(format!(
                "Worker (host={}, adapter={}) has invalid ema_gpu_ms {}",
                w.host_index, w.adapter_index, w.ema_gpu_ms
            ));
        }
        let inv = 1.0 / w.ema_gpu_ms;
        if !inv.is_finite() || inv <= 0.0 {
            return Err("Worker inverse EMA weight overflow".into());
        }
        total_inv += inv;
        online_count += 1;
    }
    if online_count == 0 {
        return Err("No online GPU/host workers available for tile scheduling".into());
    }
    if !total_inv.is_finite() || total_inv <= 0.0 {
        return Err("Aggregate worker inverse EMA weight overflow".into());
    }

    let tile_count = tiles.len();
    let mut assignments = Vec::with_capacity(tile_count);
    let mut seen_online = 0usize;
    let mut acc_weight = 0.0_f64;
    let mut assigned = 0usize;

    for w in workers.iter().filter(|w| w.online) {
        seen_online += 1;
        acc_weight += (1.0 / w.ema_gpu_ms) / total_inv;
        let target_end = if seen_online == online_count {
            tile_count
        } else {
            ((acc_weight * (tile_count as f64) + 0.5) as usize).clamp(assigned, tile_count)
        };
        for tile in &tiles[assigned..target_end] {
            assignments.push(TileAssignment {
                tile_id: tile.tile_id,
                col: tile.col,
                row: tile.row,
                host_index: w.host_index,
                adapter_index: w.adapter_index,
                reassigned_from_drop: any_dropped,
            });
        }
        assigned = target_end;
    }
    Ok(assignments)
}
