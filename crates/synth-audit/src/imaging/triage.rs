// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Parallel, deterministic pure-Rust PNG tile triage for diagnostic imaging packs.

use std::collections::HashMap;
use std::collections::VecDeque;

use anyhow::Result;

use super::{DiagnosticImagingConfig, TileStatus, TileTriageResult};
use crate::browser::visual::{analyze_png, decode_png_rgba, diff_png_ratio, sha256_hex};

/// Raw PNG payload paired with its diagnostic label, viewpoint, and AOV modality.
#[derive(Debug, Clone)]
pub struct RawTile {
    pub label: String,
    pub view: String,
    pub modality: String,
    pub png_bytes: Vec<u8>,
}

const MIN_SILHOUETTE_COVERAGE: f64 = 0.03;
const BORDER_TOUCH_WARN_RATIO: f64 = 0.35;
const BORDER_TOUCH_FAIL_RATIO: f64 = 0.65;
const MIN_FG_ENTROPY_BITS: f64 = 2.5;
const MIN_FG_UNIQUE_RGB: usize = 128;
const MIN_ALBEDO_RGB_STDDEV: f64 = 6.0;
const MIN_ISLAND_PIXELS: usize = 16;
const BLACK_VOID_WARN_RATIO: f64 = 0.15;
const BLACK_VOID_FAIL_RATIO: f64 = 0.35;
const MAGENTA_SENTINEL_RATIO: f64 = 0.01;
const FRONT_BACK_DIFF_THRESHOLD: u16 = 6;
const FRONT_BACK_MIN_DIFF_RATIO: f64 = 0.01;

fn round_to(val: f64, decimals: i32) -> f64 {
    let factor = 10f64.powi(decimals);
    (val * factor).round() / factor
}

fn promote_status(current: &mut TileStatus, next: TileStatus) {
    if next > *current {
        *current = next;
    }
}

fn median4_u8(mut vals: [u8; 4]) -> u8 {
    vals.sort_unstable();
    ((vals[1] as u16 + vals[2] as u16) / 2) as u8
}

/// Build a foreground silhouette mask.
///
/// If the image contains any transparent pixel (`alpha <= 16`), foreground is
/// defined as `alpha > 16`. Otherwise (opaque clear background), foreground is
/// defined as pixels whose RGB Euclidean distance from the median corner colour
/// exceeds `12`.
fn build_foreground_mask(width: u32, height: u32, rgba: &[u8]) -> Vec<bool> {
    let pixel_count = (width as usize) * (height as usize);
    let mut has_transparency = false;
    for px in rgba.chunks_exact(4) {
        if px[3] <= 16 {
            has_transparency = true;
            break;
        }
    }

    let mut mask = Vec::with_capacity(pixel_count);
    if has_transparency {
        for px in rgba.chunks_exact(4) {
            mask.push(px[3] > 16);
        }
        return mask;
    }

    let w = width as usize;
    let h = height as usize;
    let corners = [
        0usize,
        (w - 1) * 4,
        ((h - 1) * w) * 4,
        ((h - 1) * w + (w - 1)) * 4,
    ];
    let bg_r = median4_u8([
        rgba[corners[0]],
        rgba[corners[1]],
        rgba[corners[2]],
        rgba[corners[3]],
    ]) as i32;
    let bg_g = median4_u8([
        rgba[corners[0] + 1],
        rgba[corners[1] + 1],
        rgba[corners[2] + 1],
        rgba[corners[3] + 1],
    ]) as i32;
    let bg_b = median4_u8([
        rgba[corners[0] + 2],
        rgba[corners[1] + 2],
        rgba[corners[2] + 2],
        rgba[corners[3] + 2],
    ]) as i32;

    const BG_DIST_SQ_THRESHOLD: i32 = 12 * 12;
    for px in rgba.chunks_exact(4) {
        let dr = px[0] as i32 - bg_r;
        let dg = px[1] as i32 - bg_g;
        let db = px[2] as i32 - bg_b;
        mask.push(dr * dr + dg * dg + db * db > BG_DIST_SQ_THRESHOLD);
    }
    mask
}

/// Iterative 4-connected BFS island counter (zero recursion) ignoring specks
/// smaller than `min_pixels`.
fn count_islands_bfs(width: u32, height: u32, mask: &[bool], min_pixels: usize) -> usize {
    let w = width as usize;
    let h = height as usize;
    let mut visited = vec![false; w * h];
    let mut queue: VecDeque<usize> = VecDeque::new();
    let mut islands = 0usize;

    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let start = row + x;
            if !mask[start] || visited[start] {
                continue;
            }
            visited[start] = true;
            queue.clear();
            queue.push_back(start);
            let mut size = 0usize;
            while let Some(idx) = queue.pop_front() {
                size += 1;
                let cy = idx / w;
                let cx = idx % w;
                if cx > 0 {
                    let n = idx - 1;
                    if mask[n] && !visited[n] {
                        visited[n] = true;
                        queue.push_back(n);
                    }
                }
                if cx + 1 < w {
                    let n = idx + 1;
                    if mask[n] && !visited[n] {
                        visited[n] = true;
                        queue.push_back(n);
                    }
                }
                if cy > 0 {
                    let n = idx - w;
                    if mask[n] && !visited[n] {
                        visited[n] = true;
                        queue.push_back(n);
                    }
                }
                if cy + 1 < h {
                    let n = idx + w;
                    if mask[n] && !visited[n] {
                        visited[n] = true;
                        queue.push_back(n);
                    }
                }
            }
            if size >= min_pixels {
                islands += 1;
            }
        }
    }
    islands
}

fn triage_single_tile(tile: &RawTile, cfg: &DiagnosticImagingConfig) -> Result<TileTriageResult> {
    let (width, height, rgba) = decode_png_rgba(&tile.png_bytes)?;
    let _full_stats = analyze_png(&tile.png_bytes)?;
    let sha256 = sha256_hex(&tile.png_bytes);

    let total_pixels = (width as usize) * (height as usize);
    let mask = build_foreground_mask(width, height, &rgba);

    let w = width as usize;
    let h = height as usize;
    let mut fg_count = 0usize;
    let mut border_total = 0usize;
    let mut border_fg = 0usize;
    let mut black_void_count = 0usize;
    let mut magenta_count = 0usize;

    let mut sum_r = 0.0f64;
    let mut sum_g = 0.0f64;
    let mut sum_b = 0.0f64;
    let mut sum_sq_r = 0.0f64;
    let mut sum_sq_g = 0.0f64;
    let mut sum_sq_b = 0.0f64;

    // 2 MiB exact RGB bitset matching `browser::visual`.
    let mut unique_bits: Vec<u64> = vec![0u64; 1 << 18];
    let mut unique_rgb = 0usize;
    let mut bucket_counts: HashMap<u16, u64> = HashMap::new();

    for y in 0..h {
        let on_y_border = y < 2 || y >= h.saturating_sub(2);
        let row = y * w;
        for x in 0..w {
            let idx = row + x;
            let on_border = on_y_border || x < 2 || x >= w.saturating_sub(2);
            let is_fg = mask[idx];
            if on_border {
                border_total += 1;
                if is_fg {
                    border_fg += 1;
                }
            }
            if !is_fg {
                continue;
            }
            fg_count += 1;
            let p = idx * 4;
            let r = rgba[p];
            let g = rgba[p + 1];
            let b = rgba[p + 2];

            if r <= 2 && g <= 2 && b <= 2 {
                black_void_count += 1;
            }
            if r >= 245 && g <= 10 && b >= 245 {
                magenta_count += 1;
            }

            let rf = r as f64;
            let gf = g as f64;
            let bf = b as f64;
            sum_r += rf;
            sum_g += gf;
            sum_b += bf;
            sum_sq_r += rf * rf;
            sum_sq_g += gf * gf;
            sum_sq_b += bf * bf;

            let rgb = ((r as usize) << 16) | ((g as usize) << 8) | (b as usize);
            let word = rgb >> 6;
            let bit = 1u64 << (rgb & 63);
            if unique_bits[word] & bit == 0 {
                unique_bits[word] |= bit;
                unique_rgb += 1;
            }
            let bucket12 = (((r >> 4) as u16) << 8) | (((g >> 4) as u16) << 4) | ((b >> 4) as u16);
            *bucket_counts.entry(bucket12).or_insert(0) += 1;
        }
    }

    let silhouette_coverage = if total_pixels > 0 {
        (fg_count as f64) / (total_pixels as f64)
    } else {
        0.0
    };
    let border_touch_ratio = if border_total > 0 {
        (border_fg as f64) / (border_total as f64)
    } else {
        0.0
    };

    let (entropy, rgb_stddev, black_void_ratio, magenta_sentinel_ratio) = if fg_count > 0 {
        let nf = fg_count as f64;
        let mut ent = 0.0f64;
        for count in bucket_counts.values() {
            let prob = (*count as f64) / nf;
            if prob > 0.0 {
                ent -= prob * prob.log2();
            }
        }
        let mr = sum_r / nf;
        let mg = sum_g / nf;
        let mb = sum_b / nf;
        let vr = (sum_sq_r / nf - mr * mr).max(0.0);
        let vg = (sum_sq_g / nf - mg * mg).max(0.0);
        let vb = (sum_sq_b / nf - mb * mb).max(0.0);
        let pooled_std = ((vr + vg + vb) / 3.0).sqrt();
        (
            ent,
            pooled_std,
            (black_void_count as f64) / nf,
            (magenta_count as f64) / nf,
        )
    } else {
        (0.0, 0.0, 0.0, 0.0)
    };

    let island_count = count_islands_bfs(width, height, &mask, MIN_ISLAND_PIXELS);

    let mut status = TileStatus::Pass;
    let mut defects = Vec::new();

    if silhouette_coverage < MIN_SILHOUETTE_COVERAGE {
        defects.push("empty-or-tiny-silhouette".to_string());
        promote_status(&mut status, TileStatus::Fail);
    }

    if border_touch_ratio > BORDER_TOUCH_WARN_RATIO {
        defects.push("edge-clipped-framing".to_string());
        if border_touch_ratio > BORDER_TOUCH_FAIL_RATIO {
            promote_status(&mut status, TileStatus::Fail);
        } else {
            promote_status(&mut status, TileStatus::Warn);
        }
    }

    if fg_count > 0 && (entropy < MIN_FG_ENTROPY_BITS || unique_rgb < MIN_FG_UNIQUE_RGB) {
        defects.push("low-entropy-or-monochrome".to_string());
        promote_status(&mut status, TileStatus::Fail);
    }

    let is_albedo_or_beauty = tile.modality.eq_ignore_ascii_case("beauty")
        || tile.modality.eq_ignore_ascii_case("albedo");
    if fg_count > 0 && is_albedo_or_beauty && rgb_stddev < MIN_ALBEDO_RGB_STDDEV {
        defects.push("flat-untextured-albedo".to_string());
        promote_status(&mut status, TileStatus::Fail);
    }

    if island_count > cfg.max_islands {
        defects.push("disconnected-floating-islands".to_string());
        if island_count > cfg.max_islands.saturating_mul(2) {
            promote_status(&mut status, TileStatus::Fail);
        } else {
            promote_status(&mut status, TileStatus::Warn);
        }
    }

    if black_void_ratio > BLACK_VOID_WARN_RATIO {
        defects.push("black-void-dropout".to_string());
        if black_void_ratio > BLACK_VOID_FAIL_RATIO {
            promote_status(&mut status, TileStatus::Fail);
        } else {
            promote_status(&mut status, TileStatus::Warn);
        }
    }

    if magenta_sentinel_ratio > MAGENTA_SENTINEL_RATIO {
        defects.push("sentinel-magenta-material".to_string());
        promote_status(&mut status, TileStatus::Fail);
    }

    Ok(TileTriageResult {
        label: tile.label.clone(),
        view: tile.view.clone(),
        modality: tile.modality.clone(),
        status,
        silhouette_coverage: round_to(silhouette_coverage, 5),
        border_touch_ratio: round_to(border_touch_ratio, 5),
        entropy: round_to(entropy, 3),
        unique_rgb,
        rgb_stddev: round_to(rgb_stddev, 3),
        island_count,
        black_void_ratio: round_to(black_void_ratio, 5),
        magenta_sentinel_ratio: round_to(magenta_sentinel_ratio, 5),
        defects,
        width,
        height,
        sha256,
        file: None,
    })
}

/// Triage a slice of PNG tiles in parallel across up to `cfg.workers` scoped
/// threads, returning results in deterministic input order, aggregate defect
/// tags, and the optional front-vs-back beauty pixel-diff ratio.
pub fn triage_tiles_parallel(
    tiles: &[RawTile],
    cfg: &DiagnosticImagingConfig,
) -> Result<(Vec<TileTriageResult>, Vec<String>, Option<f64>)> {
    if tiles.is_empty() {
        return Ok((Vec::new(), Vec::new(), None));
    }

    let worker_count = cfg.workers.max(1).min(tiles.len());
    let chunk_size = tiles.len().div_ceil(worker_count);

    let mut indexed_results: Vec<(usize, Result<TileTriageResult>)> =
        Vec::with_capacity(tiles.len());

    std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(worker_count);
        for (chunk_idx, chunk) in tiles.chunks(chunk_size).enumerate() {
            let base = chunk_idx * chunk_size;
            handles.push(scope.spawn(move || {
                chunk
                    .iter()
                    .enumerate()
                    .map(|(offset, tile)| (base + offset, triage_single_tile(tile, cfg)))
                    .collect::<Vec<_>>()
            }));
        }
        for handle in handles {
            let batch = handle
                .join()
                .map_err(|_| anyhow::anyhow!("triage worker thread panicked"))?;
            indexed_results.extend(batch);
        }
        Ok::<(), anyhow::Error>(())
    })?;

    indexed_results.sort_by_key(|(idx, _)| *idx);
    let mut results = Vec::with_capacity(indexed_results.len());
    for (_, res) in indexed_results {
        results.push(res?);
    }

    let front_idx = tiles.iter().position(|t| {
        t.view.eq_ignore_ascii_case("front") && t.modality.eq_ignore_ascii_case("beauty")
    });
    let back_idx = tiles.iter().position(|t| {
        t.view.eq_ignore_ascii_case("back") && t.modality.eq_ignore_ascii_case("beauty")
    });

    let mut aggregate_defects = Vec::new();
    let front_back_diff_ratio = if let (Some(fi), Some(bi)) = (front_idx, back_idx) {
        if results[fi].width == results[bi].width && results[fi].height == results[bi].height {
            let diff = diff_png_ratio(
                &tiles[fi].png_bytes,
                &tiles[bi].png_bytes,
                FRONT_BACK_DIFF_THRESHOLD,
            )?;
            if diff < FRONT_BACK_MIN_DIFF_RATIO {
                aggregate_defects.push("degenerate-front-back-symmetry".to_string());
                for idx in [fi, bi] {
                    if !results[idx]
                        .defects
                        .iter()
                        .any(|d| d == "degenerate-front-back-symmetry")
                    {
                        results[idx]
                            .defects
                            .push("degenerate-front-back-symmetry".to_string());
                    }
                    promote_status(&mut results[idx].status, TileStatus::Warn);
                }
            }
            Some(diff)
        } else {
            None
        }
    } else {
        None
    };

    for r in &results {
        for d in &r.defects {
            if d == "degenerate-front-back-symmetry" {
                continue;
            }
            aggregate_defects.push(format!("{}:{d}", r.label));
        }
    }

    Ok((results, aggregate_defects, front_back_diff_ratio))
}
