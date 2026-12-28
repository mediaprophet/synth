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

fn crop_tile_to_core(
    win: &TileWindow,
    w: u32,
    h: u32,
    pixels: &[[f32; 4]],
) -> Result<Vec<[f32; 4]>, String> {
    if w == win.core_w && h == win.core_h {
        return Ok(pixels.to_vec());
    }
    if w == win.render_w && h == win.render_h {
        let mut core = Vec::with_capacity((win.core_w as usize) * (win.core_h as usize));
        for y in 0..win.core_h {
            let row_off = ((y + win.pad_top) as usize) * (w as usize) + (win.pad_left as usize);
            core.extend_from_slice(&pixels[row_off..row_off + (win.core_w as usize)]);
        }
        return Ok(core);
    }
    Err(format!(
        "Tile ({}, {}) dims {}x{} match neither core {}x{} nor overscan render {}x{}",
        win.col, win.row, w, h, win.core_w, win.core_h, win.render_w, win.render_h
    ))
}

fn checked_rgb_delta(a: [f32; 4], b: [f32; 4]) -> Result<f32, String> {
    if a.iter().any(|v| !v.is_finite()) || b.iter().any(|v| !v.is_finite()) {
        return Err("Decoded HALF EXR boundary pixel is non-finite".into());
    }
    Ok((a[0] - b[0]).abs().max((a[1] - b[1]).abs()).max((a[2] - b[2]).abs()))
}

fn check_core_grid_seams(
    plan: &H6MasterExportPlan,
    cores: &BTreeMap<(u32, u32), (u32, u32, Vec<[f32; 4]>)>,
) -> Result<SeamCheckReport, String> {
    let mut pairs_checked = 0usize;
    let mut max_delta = 0.0_f32;

    for row in 0..plan.tile_rows {
        for col in 0..plan.tile_cols {
            let (w_l, h_l, px_l) = cores
                .get(&(col, row))
                .ok_or_else(|| format!("Missing decoded EXR tile at ({col}, {row})"))?;
            if col + 1 < plan.tile_cols {
                let (w_r, h_r, px_r) = cores
                    .get(&(col + 1, row))
                    .ok_or_else(|| format!("Missing decoded EXR tile at ({}, {row})", col + 1))?;
                if h_l != h_r {
                    return Err(format!("Horizontal neighbor height mismatch at ({col},{row})"));
                }
                for y in 0..*h_l as usize {
                    let a = px_l[y * (*w_l as usize) + (*w_l as usize - 1)];
                    let b = px_r[y * (*w_r as usize)];
                    max_delta = max_delta.max(checked_rgb_delta(a, b)?);
                }
                pairs_checked += 1;
            }
            if row + 1 < plan.tile_rows {
                let (w_b, _, px_b) = cores
                    .get(&(col, row + 1))
                    .ok_or_else(|| format!("Missing decoded EXR tile at ({col}, {})", row + 1))?;
                if w_l != w_b {
                    return Err(format!("Vertical neighbor width mismatch at ({col},{row})"));
                }
                let bottom_off = (*h_l as usize - 1) * (*w_l as usize);
                for x in 0..*w_l as usize {
                    max_delta = max_delta.max(checked_rgb_delta(px_l[bottom_off + x], px_b[x])?);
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

/// Export an N-tile grid of linear HDR RGBA frames as lossless 16-bit OpenEXR 2.0 (`HALF`)
/// tiles. Encodes, round-trip decodes, verifies finiteness and `< 1 LSB` seam continuity
/// **before** any disk writes, and writes every tile atomically under `out_dir`.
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

    let mut staged: Vec<(ExportedExrTile, PathBuf, Vec<u8>)> = Vec::with_capacity(tiles.len());
    let mut decoded_cores: BTreeMap<(u32, u32), (u32, u32, Vec<[f32; 4]>)> = BTreeMap::new();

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
        if tile.linear_rgba.iter().any(|px| px.iter().any(|v| !v.is_finite())) {
            return Err(format!("Tile (id={}) contains non-finite linear HDR pixel", tile.tile_id));
        }
        let exr_bytes = encode_openexr2_rgba16f(tile.width, tile.height, &tile.linear_rgba)?;
        let decoded = decode_openexr2_rgba16f(&exr_bytes)?;
        if decoded.pixels.iter().any(|px| px.iter().any(|v| !v.is_finite())) {
            return Err(format!("Decoded HALF EXR tile (id={}) contains non-finite pixel", tile.tile_id));
        }
        let core_px = crop_tile_to_core(win, decoded.width, decoded.height, &decoded.pixels)?;
        if decoded_cores
            .insert((win.col, win.row), (win.core_w, win.core_h, core_px))
            .is_some()
        {
            return Err(format!("Duplicate EXR tile coordinates ({}, {})", win.col, win.row));
        }
        let filename = format!("tile_r{:03}_c{:03}.exr", win.row, win.col);
        let tile_path = out_dir.join(&filename);
        if let Some(mp) = master_path {
            verify_output_distinct_from_master(&tile_path, mp)?;
        }
        let meta = ExportedExrTile {
            tile_id: win.tile_id,
            col: win.col,
            row: win.row,
            width: decoded.width,
            height: decoded.height,
            filename,
            sha256_hex: sha256_hex(&exr_bytes),
            byte_len: exr_bytes.len() as u64,
        };
        staged.push((meta, tile_path, exr_bytes));
    }

    // Enforce < 1 LSB seam gate BEFORE any tile is written to disk.
    let seam_report = check_core_grid_seams(plan, &decoded_cores)?;
    if !seam_report.passed {
        return Err(format!(
            "EXR multi-tile seam gate FAILED: max_delta_linear={:.5} ({:.3} LSB) exceeds {:.5} (< 1 LSB)",
            seam_report.max_delta_linear, seam_report.max_delta_lsb_8bit, SEAM_GATE_MAX_DELTA_LINEAR
        ));
    }

    let mut exported = Vec::with_capacity(staged.len());
    for (meta, tile_path, exr_bytes) in staged {
        atomic_write_bytes(&tile_path, &exr_bytes)?;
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
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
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
