//! Spectral/HDR N-tile lossless 16-bit OpenEXR (`HALF`) export with pre-write `< 1 LSB`
//! boundary seam continuity verification, atomic writes, and CMAF multi-tile segmented
//! master manifest (`h6_master.cmaf.json`) writer.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use asset_production_vibe::svt_exr::{decode_openexr2_rgba16f, encode_openexr2_rgba16f};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::harding_gate::HardingSafetyReport;
use super::tile_plan::{
    atomic_write_bytes, sha256_hex, verify_output_distinct_from_master, H6MasterExportPlan,
    TileWindow,
};

/// Strict SOTA multi-frustum boundary gate (`<= 0.002` linear, strictly `< 1/255` = 1 LSB in 8-bit).
pub const SEAM_GATE_MAX_DELTA_LINEAR: f32 = 0.002;
/// Canonical schema identifier for `h6_master.cmaf.json`.
pub const H6_CMAF_MANIFEST_SCHEMA: &str = "qualia.h6-master.cmaf/v1";

/// `OUT-02` / `OUT-07` wide-gamut & scene-referred spectral colorimetry metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColorimetryProfile {
    pub primaries: String,
    pub transfer: String,
    pub white_point: String,
    pub bit_depth: u8,
    pub spectral_transport: String,
}

impl Default for ColorimetryProfile {
    fn default() -> Self {
        Self {
            primaries: "BT.2020".to_string(),
            transfer: "Linear-Scene-Referred-HALF".to_string(),
            white_point: "D65".to_string(),
            bit_depth: 16,
            spectral_transport: "STU-10-HeroWavelength-4Band".to_string(),
        }
    }
}

/// Rendered linear HDR RGBA pixels for one tile in an `H6-Master` grid.
#[derive(Debug, Clone)]
pub struct TileExrInput {
    pub tile_id: u32,
    pub col: u32,
    pub row: u32,
    pub width: u32,
    pub height: u32,
    pub linear_rgba: Vec<[f32; 4]>,
}

/// Exported lossless 16-bit OpenEXR 2.0 tile artifact descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportedExrTile {
    pub tile_id: u32,
    pub col: u32,
    pub row: u32,
    pub width: u32,
    pub height: u32,
    pub filename: String,
    pub sha256_hex: String,
    pub byte_len: u64,
}

/// Result of `< 1 LSB` boundary discontinuity verification across adjacent EXR tiles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeamCheckReport {
    pub pairs_checked: usize,
    pub max_delta_linear: f32,
    pub max_delta_lsb_8bit: f32,
    pub passed: bool,
}

/// CMAF segmented delivery entry referencing an ISO BMFF `ftyp` header and tile EXR files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CmafSegmentDescriptor {
    pub segment_index: u32,
    pub start_frame: u64,
    pub frame_count: u32,
    pub duration_sec: f64,
    pub ftyp_brand: String,
    pub init_ftyp_box_hex: String,
    pub tile_exr_refs: Vec<String>,
    pub sha256_hex: String,
}

/// Complete `h6_master.cmaf.json` manifest binding immutable Master SHA-256, `OUT-02`/`OUT-07`
/// colorimetry, `OUT-05` Harding safety, `< 1 LSB` seam telemetry, EXR tiles, and `.qac` audio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct H6CmafMasterManifest {
    pub schema: String,
    pub master_sha256_hex: String,
    pub master_width: u32,
    pub master_height: u32,
    pub tile_cols: u32,
    pub tile_rows: u32,
    pub host_count: u32,
    pub gpu_count: u32,
    pub display_count: u32,
    pub zero_net_fast_path: bool,
    pub colorimetry: ColorimetryProfile,
    pub harding_safety: HardingSafetyReport,
    pub seam_report: SeamCheckReport,
    pub tiles: Vec<ExportedExrTile>,
    pub segments: Vec<CmafSegmentDescriptor>,
    pub qac_spatial_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_master_runtime_ref: Option<String>,
}

struct TileBorders {
    core_w: u32,
    core_h: u32,
    top: Vec<[f32; 4]>,
    bottom: Vec<[f32; 4]>,
    left: Vec<[f32; 4]>,
    right: Vec<[f32; 4]>,
}

fn extract_core_borders(
    win: &TileWindow,
    w: u32,
    h: u32,
    pixels: &[[f32; 4]],
) -> Result<TileBorders, String> {
    let (off_x, off_y) = if w == win.core_w && h == win.core_h {
        (0usize, 0usize)
    } else if w == win.render_w && h == win.render_h {
        (win.pad_left as usize, win.pad_top as usize)
    } else {
        return Err(format!(
            "Tile ({}, {}) dims {}x{} match neither core {}x{} nor overscan render {}x{}",
            win.col, win.row, w, h, win.core_w, win.core_h, win.render_w, win.render_h
        ));
    };
    let cw = win.core_w as usize;
    let ch = win.core_h as usize;
    let stride = w as usize;
    if cw == 0 || ch == 0 {
        return Err(format!("Tile ({}, {}) has empty core dimensions", win.col, win.row));
    }
    let top_row = off_y * stride + off_x;
    let bot_row = (off_y + ch - 1) * stride + off_x;
    let top = pixels[top_row..top_row + cw].to_vec();
    let bottom = pixels[bot_row..bot_row + cw].to_vec();
    let mut left = Vec::with_capacity(ch);
    let mut right = Vec::with_capacity(ch);
    for y in 0..ch {
        let row_base = (off_y + y) * stride + off_x;
        left.push(pixels[row_base]);
        right.push(pixels[row_base + cw - 1]);
    }
    Ok(TileBorders {
        core_w: win.core_w,
        core_h: win.core_h,
        top,
        bottom,
        left,
        right,
    })
}

fn checked_rgb_delta(a: [f32; 4], b: [f32; 4]) -> Result<f32, String> {
    if a.iter().any(|v| !v.is_finite()) || b.iter().any(|v| !v.is_finite()) {
        return Err("Decoded HALF EXR boundary pixel is non-finite".into());
    }
    Ok((a[0] - b[0]).abs().max((a[1] - b[1]).abs()).max((a[2] - b[2]).abs()))
}

fn check_core_border_seams(
    plan: &H6MasterExportPlan,
    borders: &BTreeMap<(u32, u32), TileBorders>,
) -> Result<SeamCheckReport, String> {
    let mut pairs_checked = 0usize;
    let mut max_delta = 0.0_f32;

    for row in 0..plan.tile_rows {
        for col in 0..plan.tile_cols {
            let cur = borders
                .get(&(col, row))
                .ok_or_else(|| format!("Missing decoded EXR tile at ({col}, {row})"))?;
            if col + 1 < plan.tile_cols {
                let right_tile = borders
                    .get(&(col + 1, row))
                    .ok_or_else(|| format!("Missing decoded EXR tile at ({}, {row})", col + 1))?;
                if cur.core_h != right_tile.core_h {
                    return Err(format!("Horizontal neighbor height mismatch at ({col},{row})"));
                }
                for (&a, &b) in cur.right.iter().zip(right_tile.left.iter()) {
                    max_delta = max_delta.max(checked_rgb_delta(a, b)?);
                }
                pairs_checked += 1;
            }
            if row + 1 < plan.tile_rows {
                let bottom_tile = borders
                    .get(&(col, row + 1))
                    .ok_or_else(|| format!("Missing decoded EXR tile at ({col}, {})", row + 1))?;
                if cur.core_w != bottom_tile.core_w {
                    return Err(format!("Vertical neighbor width mismatch at ({col},{row})"));
                }
                for (&a, &b) in cur.bottom.iter().zip(bottom_tile.top.iter()) {
                    max_delta = max_delta.max(checked_rgb_delta(a, b)?);
                }
                pairs_checked += 1;
            }
        }
    }

    Ok(SeamCheckReport {
        pairs_checked,
        max_delta_linear: max_delta,
        max_delta_lsb_8bit: max_delta * 255.0,
        passed: max_delta.is_finite() && max_delta <= SEAM_GATE_MAX_DELTA_LINEAR,
    })
}

fn exr_staging_byte_budget(plan: &H6MasterExportPlan) -> Result<u64, String> {
    let total_render_px = plan
        .tiles
        .iter()
        .try_fold(0u64, |acc, w| {
            let px = u64::from(w.render_w).checked_mul(u64::from(w.render_h))?;
            acc.checked_add(px)
        })
        .ok_or_else(|| "EXR staging pixel count overflow".to_string())?;
    let per_tile_overhead = (plan.tiles.len() as u64)
        .checked_mul(1024 * 1024)
        .ok_or_else(|| "EXR staging overhead overflow".to_string())?;
    // Allow up to 16 bytes/pixel (2x uncompressed HALF RGBA) plus header margin per tile.
    total_render_px
        .checked_mul(16)
        .and_then(|b| b.checked_add(per_tile_overhead))
        .ok_or_else(|| "EXR staging byte budget overflow".to_string())
}

/// Export an N-tile grid of linear HDR RGBA frames as lossless 16-bit OpenEXR 2.0 (`HALF`)
/// tiles. Encodes, round-trip decodes, verifies finiteness, and extracts only 4× 1-px border
/// strips in parallel (`std::thread::scope`), streaming validated tiles into an RAII
/// `tempfile::TempDir` inside `out_dir` before promoting them atomically once the `< 1 LSB`
/// seam gate passes.
pub fn export_exr_tile_grid(
    plan: &H6MasterExportPlan,
    tiles: &[TileExrInput],
    out_dir: &Path,
) -> Result<(Vec<ExportedExrTile>, SeamCheckReport), String> {
    export_exr_tile_grid_isolated(plan, tiles, out_dir, None)
}

/// Same as [`export_exr_tile_grid`] with explicit Master path-isolation check prior to writes.
pub(crate) fn export_exr_tile_grid_isolated(
    plan: &H6MasterExportPlan,
    tiles: &[TileExrInput],
    out_dir: &Path,
    master_path: Option<&Path>,
) -> Result<(Vec<ExportedExrTile>, SeamCheckReport), String> {
    if tiles.len() != plan.tiles.len() {
        return Err(format!(
            "EXR tile count mismatch: plan expects {}, got {}",
            plan.tiles.len(),
            tiles.len()
        ));
    }

    // Validate plan mapping, uniqueness, and master path isolation before creating staging files.
    let mut matched: Vec<(&TileWindow, &TileExrInput, PathBuf, String)> =
        Vec::with_capacity(tiles.len());
    let mut seen_coords = std::collections::BTreeSet::new();
    for tile in tiles {
        let win = plan
            .tiles
            .iter()
            .find(|w| w.tile_id == tile.tile_id && w.col == tile.col && w.row == tile.row)
            .ok_or_else(|| {
                format!(
                    "Tile (id={}, col={}, row={}) not found in export plan",
                    tile.tile_id, tile.col, tile.row
                )
            })?;
        if !seen_coords.insert((win.col, win.row)) {
            return Err(format!(
                "Duplicate EXR tile coordinates ({}, {})",
                win.col, win.row
            ));
        }
        let filename = format!("tile_r{:03}_c{:03}.exr", win.row, win.col);
        let tile_path = out_dir.join(&filename);
        if let Some(mp) = master_path {
            verify_output_distinct_from_master(&tile_path, mp)?;
        }
        matched.push((win, tile, tile_path, filename));
    }

    let max_staged_bytes = exr_staging_byte_budget(plan)?;
    std::fs::create_dir_all(out_dir)
        .map_err(|e| format!("Failed creating EXR output dir '{}': {e}", out_dir.display()))?;
    // RAII temp dir inside out_dir ensures same-filesystem atomic rename and automatic cleanup on error/drop.
    let staging_dir = tempfile::Builder::new()
        .prefix(".h6-exr-stage-")
        .tempdir_in(out_dir)
        .map_err(|e| format!("Failed creating EXR staging TempDir: {e}"))?;
    let staged_bytes_total = std::sync::atomic::AtomicU64::new(0);
    let staging_root = staging_dir.path();

    let worker_results: Vec<Result<(ExportedExrTile, PathBuf, PathBuf, TileBorders), String>> =
        std::thread::scope(|scope| {
            let handles: Vec<_> = matched
                .into_iter()
                .map(|(win, tile, final_path, filename)| {
                    let budget_counter = &staged_bytes_total;
                    scope.spawn(move || {
                        if tile
                            .linear_rgba
                            .iter()
                            .any(|px| px.iter().any(|v| !v.is_finite()))
                        {
                            return Err(format!(
                                "Tile (id={}) contains non-finite linear HDR pixel",
                                tile.tile_id
                            ));
                        }
                        let exr_bytes =
                            encode_openexr2_rgba16f(tile.width, tile.height, &tile.linear_rgba)?;
                        let byte_len = exr_bytes.len() as u64;
                        let prev = budget_counter
                            .fetch_add(byte_len, std::sync::atomic::Ordering::Relaxed);
                        if prev.checked_add(byte_len).is_none_or(|sum| sum > max_staged_bytes) {
                            return Err(format!(
                                "EXR staging byte budget exceeded (limit {max_staged_bytes} B)"
                            ));
                        }
                        let decoded = decode_openexr2_rgba16f(&exr_bytes)?;
                        if decoded
                            .pixels
                            .iter()
                            .any(|px| px.iter().any(|v| !v.is_finite()))
                        {
                            return Err(format!(
                                "Decoded HALF EXR tile (id={}) contains non-finite pixel",
                                tile.tile_id
                            ));
                        }
                        let borders =
                            extract_core_borders(win, decoded.width, decoded.height, &decoded.pixels)?;
                        let stage_path = staging_root.join(&filename);
                        std::fs::write(&stage_path, &exr_bytes).map_err(|e| {
                            format!("Failed writing staged EXR '{}': {e}", stage_path.display())
                        })?;
                        let meta = ExportedExrTile {
                            tile_id: win.tile_id,
                            col: win.col,
                            row: win.row,
                            width: decoded.width,
                            height: decoded.height,
                            filename,
                            sha256_hex: sha256_hex(&exr_bytes),
                            byte_len,
                        };
                        Ok((meta, stage_path, final_path, borders))
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| {
                    h.join()
                        .unwrap_or_else(|_| Err("EXR tile worker thread panicked".into()))
                })
                .collect()
        });

    let mut staged = Vec::with_capacity(worker_results.len());
    let mut border_map: BTreeMap<(u32, u32), TileBorders> = BTreeMap::new();
    for res in worker_results {
        let (meta, stage_path, final_path, borders) = res?;
        border_map.insert((meta.col, meta.row), borders);
        staged.push((meta, stage_path, final_path));
    }

    // Enforce < 1 LSB seam gate BEFORE promoting any staged tile into out_dir.
    let seam_report = check_core_border_seams(plan, &border_map)?;
    if !seam_report.passed {
        return Err(format!(
            "EXR multi-tile seam gate FAILED: max_delta_linear={:.5} ({:.3} LSB) exceeds {:.5} (< 1 LSB)",
            seam_report.max_delta_linear, seam_report.max_delta_lsb_8bit, SEAM_GATE_MAX_DELTA_LINEAR
        ));
    }
    drop(border_map);

    let mut exported = Vec::with_capacity(staged.len());
    for (meta, stage_path, final_path) in staged {
        if let Err(rename_err) = std::fs::rename(&stage_path, &final_path) {
            let bytes = std::fs::read(&stage_path).map_err(|e| {
                format!(
                    "Failed promoting staged EXR '{}' after rename error ({rename_err}): {e}",
                    stage_path.display()
                )
            })?;
            atomic_write_bytes(&final_path, &bytes)?;
        }
        exported.push(meta);
    }
    Ok((exported, seam_report))
}

/// Build a canonical 24-byte ISO BMFF / CMAF `ftyp` initialization box (`cmfc` + `iso6`).
pub fn build_cmaf_fmp4_ftyp_box(major_brand: [u8; 4]) -> Vec<u8> {
    let mut box_bytes = Vec::with_capacity(24);
    box_bytes.extend_from_slice(&24u32.to_be_bytes());
    box_bytes.extend_from_slice(b"ftyp");
    box_bytes.extend_from_slice(&major_brand);
    box_bytes.extend_from_slice(&0u32.to_be_bytes());
    box_bytes.extend_from_slice(&major_brand);
    box_bytes.extend_from_slice(b"iso6");
    box_bytes
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Construct a deterministic [`CmafSegmentDescriptor`] for a temporal tile segment.
pub fn build_cmaf_segment(
    segment_index: u32,
    start_frame: u64,
    frame_count: u32,
    fps: f32,
    tiles: &[ExportedExrTile],
) -> Result<CmafSegmentDescriptor, String> {
    if tiles.is_empty() {
        return Err("CMAF segment requires at least one exported EXR tile".into());
    }
    if frame_count == 0 || !fps.is_finite() || fps <= 0.0 {
        return Err("CMAF segment requires frame_count > 0 and finite fps > 0".into());
    }
    let ftyp = build_cmaf_fmp4_ftyp_box(*b"cmfc");
    let tile_exr_refs: Vec<String> = tiles.iter().map(|t| t.filename.clone()).collect();
    let mut digest_input = Vec::new();
    digest_input.extend_from_slice(&ftyp);
    digest_input.extend_from_slice(&segment_index.to_le_bytes());
    digest_input.extend_from_slice(&start_frame.to_le_bytes());
    digest_input.extend_from_slice(&frame_count.to_le_bytes());
    for t in tiles {
        digest_input.extend_from_slice(t.sha256_hex.as_bytes());
    }
    Ok(CmafSegmentDescriptor {
        segment_index,
        start_frame,
        frame_count,
        duration_sec: f64::from(frame_count) / f64::from(fps),
        ftyp_brand: "cmfc".to_string(),
        init_ftyp_box_hex: hex_lower(&ftyp),
        tile_exr_refs,
        sha256_hex: sha256_hex(&digest_input),
    })
}

/// Atomically write `h6_master.cmaf.json` into `out_dir` and return its path.
pub fn write_h6_cmaf_master_manifest(
    out_dir: &Path,
    manifest: &H6CmafMasterManifest,
) -> Result<PathBuf, String> {
    let path = out_dir.join("h6_master.cmaf.json");
    let json_bytes = serde_json::to_vec_pretty(manifest)
        .map_err(|e| format!("Failed serializing h6_master.cmaf.json: {e}"))?;
    atomic_write_bytes(&path, &json_bytes)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::h6_master_export::tile_plan::{plan_h6_master_export, H6MasterTopologyRequest, TileWorkerSlot};

    #[test]
    fn seam_failure_cleans_up_raii_staging_dir_without_writing_tiles() {
        let req = H6MasterTopologyRequest {
            master_width: 64,
            master_height: 32,
            tile_cols: 2,
            tile_rows: 1,
            host_count: 1,
            gpu_count: 1,
            display_count: 2,
            overscan_fraction: 0.0,
            master_sha256_hex: "a".repeat(64),
            workers: vec![TileWorkerSlot {
                host_index: 0,
                adapter_index: 0,
                ema_gpu_ms: 1.0,
                online: true,
            }],
        };
        let plan = plan_h6_master_export(&req).unwrap();
        let tiles: Vec<TileExrInput> = plan
            .tiles
            .iter()
            .enumerate()
            .map(|(idx, w)| TileExrInput {
                tile_id: w.tile_id,
                col: w.col,
                row: w.row,
                width: w.render_w,
                height: w.render_h,
                linear_rgba: vec![[if idx == 0 { 0.1 } else { 0.9 }, 0.2, 0.3, 1.0]; (w.render_w * w.render_h) as usize],
            })
            .collect();
        let out_dir = tempfile::tempdir().unwrap();
        let err = export_exr_tile_grid(&plan, &tiles, out_dir.path()).unwrap_err();
        assert!(err.contains("seam gate FAILED"), "unexpected error: {err}");
        let leftovers: Vec<_> = std::fs::read_dir(out_dir.path())
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert!(
            leftovers.is_empty(),
            "expected RAII staging cleanup and zero promoted tiles, found {leftovers:?}"
        );
    }

    #[test]
    fn exr_staging_byte_budget_handles_overflow_and_hex_lut() {
        let mut plan = plan_h6_master_export(&H6MasterTopologyRequest {
            master_width: 32,
            master_height: 32,
            tile_cols: 1,
            tile_rows: 1,
            host_count: 1,
            gpu_count: 1,
            display_count: 1,
            overscan_fraction: 0.0,
            master_sha256_hex: "b".repeat(64),
            workers: vec![TileWorkerSlot {
                host_index: 0,
                adapter_index: 0,
                ema_gpu_ms: 1.0,
                online: true,
            }],
        })
        .unwrap();
        assert!(exr_staging_byte_budget(&plan).unwrap() > 1024 * 1024);
        plan.tiles[0].render_w = u32::MAX;
        plan.tiles[0].render_h = u32::MAX;
        assert!(exr_staging_byte_budget(&plan).is_err());
        assert_eq!(hex_lower(&[0x00, 0xab, 0xff]), "00abff");
    }
}
