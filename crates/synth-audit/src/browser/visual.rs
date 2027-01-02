// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Native PNG decoding, scene-validity statistics, crop analysis, pixel-diff
//! ratios, and SHA-256 helpers (zero Node.js, zero `pngjs`, zero `sharp`).

use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};
use png::{ColorType, Decoder, Transformations};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PngStats {
    pub width: u32,
    pub height: u32,
    pub bytes: usize,
    pub mean_luma: f64,
    pub std_luma: f64,
    pub shannon_entropy_bits: f64,
    pub unique_colors: usize,
    pub non_zero_alpha_ratio: f64,
    pub mean_rgb: [f64; 3],
    pub sky_rgb: [f64; 3],
    pub sky_r_over_b: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneThresholds {
    pub min_unique_colors: usize,
    pub min_std_luma: f64,
    pub min_entropy_bits: f64,
    pub min_mean_luma: f64,
    pub max_mean_luma: f64,
    pub require_opaque_alpha: bool,
}

impl Default for SceneThresholds {
    fn default() -> Self {
        Self {
            min_unique_colors: 256,
            min_std_luma: 8.0,
            min_entropy_bits: 2.5,
            min_mean_luma: 8.0,
            max_mean_luma: 248.0,
            require_opaque_alpha: true,
        }
    }
}

/// Compute lowercase hex SHA-256 of an in-memory buffer.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

/// Compute lowercase hex SHA-256 of a file on disk.
pub fn sha256_file(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path)
        .with_context(|| format!("failed to read {} for SHA-256", path.display()))?;
    Ok(sha256_hex(&bytes))
}

/// Decode any PNG into tightly packed 8-bit RGBA (`width * height * 4` bytes),
/// enforcing strict dimension and memory caps to defeat PNG decompression bombs.
pub fn decode_png_rgba(png_bytes: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
    const MAX_PNG_DIM: u32 = 16_384;
    const MAX_PNG_BUFFER_BYTES: usize = 256 * 1024 * 1024;
    let limits = png::Limits {
        bytes: MAX_PNG_BUFFER_BYTES,
    };
    let mut decoder = Decoder::new_with_limits(Cursor::new(png_bytes), limits);
    decoder.set_transformations(
        Transformations::EXPAND | Transformations::STRIP_16 | Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().context("invalid PNG header")?;
    let info_hdr = reader.info();
    if info_hdr.width == 0 || info_hdr.height == 0 || info_hdr.width > MAX_PNG_DIM || info_hdr.height > MAX_PNG_DIM {
        bail!("PNG dimensions {}x{} exceed safety bounds (1..={MAX_PNG_DIM})", info_hdr.width, info_hdr.height);
    }
    let out_bytes = reader.output_buffer_size();
    if out_bytes > MAX_PNG_BUFFER_BYTES {
        bail!("PNG decoded buffer {out_bytes}B exceeds safety cap {MAX_PNG_BUFFER_BYTES}B");
    }
    let mut buf = vec![0u8; out_bytes];
    let info = reader.next_frame(&mut buf).context("failed to decode PNG frame")?;
    let raw = &buf[..info.buffer_size()];

    let rgba = match info.color_type {
        ColorType::Rgba => raw.to_vec(),
        ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for chunk in raw.chunks_exact(3) {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for chunk in raw.chunks_exact(2) {
                out.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
            }
            out
        }
        ColorType::Grayscale => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &g in raw {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        ColorType::Indexed => bail!("unexpected indexed PNG after EXPAND transformation"),
    };

    Ok((info.width, info.height, rgba))
}

fn round_to(val: f64, decimals: i32) -> f64 {
    let factor = 10f64.powi(decimals);
    (val * factor).round() / factor
}

fn compute_stats_for_rect(
    width: u32,
    height: u32,
    rgba: &[u8],
    bytes_len: usize,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
) -> Result<PngStats> {
    if width == 0 || height == 0 || x1 <= x0 || y1 <= y0 {
        bail!("empty PNG or crop region ({x0},{y0})-({x1},{y1}) in {width}x{height}");
    }
    let crop_w = x1 - x0;
    let crop_h = y1 - y0;
    let total_pixels = (crop_w as u64) * (crop_h as u64);
    let total_f = total_pixels as f64;

    let mut sum_luma = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut sum_r = 0.0f64;
    let mut sum_g = 0.0f64;
    let mut sum_b = 0.0f64;
    let mut sky_r = 0.0f64;
    let mut sky_g = 0.0f64;
    let mut sky_b = 0.0f64;
    let mut sky_n = 0u64;
    let mut non_zero_alpha = 0u64;

    let sky_max_y = y0 + (crop_h * 35 / 100).max(1);
    // 2 MiB bitset covering the full 24-bit RGB space (2^18 * u64 = 2^24 bits).
    let mut unique_bits: Vec<u64> = vec![0u64; 1 << 18];
    let mut unique_colors = 0usize;
    let mut bucket_counts: HashMap<u16, u64> = HashMap::new();

    for y in y0..y1 {
        let row_base = (y as usize) * (width as usize) * 4;
        for x in x0..x1 {
            let idx = row_base + (x as usize) * 4;
            let r = rgba[idx];
            let g = rgba[idx + 1];
            let b = rgba[idx + 2];
            let a = rgba[idx + 3];
            if a > 0 {
                non_zero_alpha += 1;
            }
            let rf = r as f64;
            let gf = g as f64;
            let bf = b as f64;
            let luma = 0.2126 * rf + 0.7152 * gf + 0.0722 * bf;
            sum_luma += luma;
            sum_sq += luma * luma;
            sum_r += rf;
            sum_g += gf;
            sum_b += bf;
            if y < sky_max_y {
                sky_r += rf;
                sky_g += gf;
                sky_b += bf;
                sky_n += 1;
            }
            let rgb = ((r as usize) << 16) | ((g as usize) << 8) | (b as usize);
            let word = rgb >> 6;
            let bit = 1u64 << (rgb & 63);
            if unique_bits[word] & bit == 0 {
                unique_bits[word] |= bit;
                unique_colors += 1;
            }
            let bucket12 = (((r >> 4) as u16) << 8) | (((g >> 4) as u16) << 4) | ((b >> 4) as u16);
            *bucket_counts.entry(bucket12).or_insert(0) += 1;
        }
    }

    let mean_luma = sum_luma / total_f;
    let variance = (sum_sq / total_f - mean_luma * mean_luma).max(0.0);
    let std_luma = variance.sqrt();

    let mut entropy_bits = 0.0f64;
    for count in bucket_counts.values() {
        let p = (*count as f64) / total_f;
        if p > 0.0 {
            entropy_bits -= p * p.log2();
        }
    }

    let sky_nf = (sky_n.max(1)) as f64;
    let mean_sky_r = sky_r / sky_nf;
    let mean_sky_g = sky_g / sky_nf;
    let mean_sky_b = sky_b / sky_nf;

    Ok(PngStats {
        width: crop_w,
        height: crop_h,
        bytes: bytes_len,
        mean_luma: round_to(mean_luma, 2),
        std_luma: round_to(std_luma, 2),
        shannon_entropy_bits: round_to(entropy_bits, 3),
        unique_colors,
        non_zero_alpha_ratio: round_to((non_zero_alpha as f64) / total_f, 4),
        mean_rgb: [
            round_to(sum_r / total_f, 2),
            round_to(sum_g / total_f, 2),
            round_to(sum_b / total_f, 2),
        ],
        sky_rgb: [
            round_to(mean_sky_r, 2),
            round_to(mean_sky_g, 2),
            round_to(mean_sky_b, 2),
        ],
        sky_r_over_b: round_to(mean_sky_r / mean_sky_b.max(1.0), 4),
    })
}

/// Analyze a full PNG frame for luma, entropy, RGB diversity, alpha coverage, and sky ratio.
pub fn analyze_png(png_bytes: &[u8]) -> Result<PngStats> {
    let (w, h, rgba) = decode_png_rgba(png_bytes)?;
    compute_stats_for_rect(w, h, &rgba, png_bytes.len(), 0, 0, w, h)
}

/// Analyze a cropped rectangle `[x0..x1, y0..y1]` of a PNG frame (clamped to image bounds).
pub fn analyze_png_crop(
    png_bytes: &[u8],
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
) -> Result<PngStats> {
    let (w, h, rgba) = decode_png_rgba(png_bytes)?;
    let cx0 = x0.min(w.saturating_sub(1));
    let cy0 = y0.min(h.saturating_sub(1));
    let cx1 = x1.max(cx0 + 1).min(w);
    let cy1 = y1.max(cy0 + 1).min(h);
    compute_stats_for_rect(w, h, &rgba, png_bytes.len(), cx0, cy0, cx1, cy1)
}

/// Compute the fraction of pixels where `|dr| + |dg| + |db| >= channel_delta_threshold`.
pub fn diff_png_ratio(
    before_bytes: &[u8],
    after_bytes: &[u8],
    channel_delta_threshold: u16,
) -> Result<f64> {
    let (aw, ah, a) = decode_png_rgba(before_bytes)?;
    let (bw, bh, b) = decode_png_rgba(after_bytes)?;
    if aw != bw || ah != bh || aw == 0 || ah == 0 {
        bail!("PNG dimension mismatch for pixel-diff ({aw}x{ah} vs {bw}x{bh})");
    }
    let total = (aw as u64) * (ah as u64);
    let mut changed = 0u64;
    for (pa, pb) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
        let dr = (pa[0] as i16 - pb[0] as i16).unsigned_abs();
        let dg = (pa[1] as i16 - pb[1] as i16).unsigned_abs();
        let db = (pa[2] as i16 - pb[2] as i16).unsigned_abs();
        if dr + dg + db >= channel_delta_threshold {
            changed += 1;
        }
    }
    Ok(round_to((changed as f64) / (total as f64), 5))
}

/// Enforce non-blank, shaded, colour-diverse scene thresholds (mirrors Playwright visual gates).
pub fn assert_real_rendered_scene(
    label: &str,
    stats: &PngStats,
    thresholds: &SceneThresholds,
) -> Result<()> {
    if thresholds.require_opaque_alpha && stats.non_zero_alpha_ratio < 1.0 {
        bail!(
            "[{label}] transparent/unrendered canvas pixels detected (non_zero_alpha_ratio={})",
            stats.non_zero_alpha_ratio
        );
    }
    if stats.unique_colors < thresholds.min_unique_colors {
        bail!(
            "[{label}] insufficient RGB colour diversity ({} < {}; solid clear-color or blank canvas)",
            stats.unique_colors,
            thresholds.min_unique_colors
        );
    }
    if stats.std_luma <= thresholds.min_std_luma {
        bail!(
            "[{label}] luma standard deviation too low ({} <= {}; flat clear-screen)",
            stats.std_luma,
            thresholds.min_std_luma
        );
    }
    if stats.shannon_entropy_bits < thresholds.min_entropy_bits {
        bail!(
            "[{label}] 12-bit colour Shannon entropy too low ({} < {} bits)",
            stats.shannon_entropy_bits,
            thresholds.min_entropy_bits
        );
    }
    if stats.mean_luma < thresholds.min_mean_luma || stats.mean_luma > thresholds.max_mean_luma {
        bail!(
            "[{label}] mean luma out of plausible shaded range ({} not in [{}, {}])",
            stats.mean_luma,
            thresholds.min_mean_luma,
            thresholds.max_mean_luma
        );
    }
    Ok(())
}

/// Thresholds for fail-closed luminance-clipping assertions (`audit.browser.assert_luminance_bounds`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LuminanceBoundsThresholds {
    pub max_blown_white_ratio: f64,
    pub max_crushed_black_ratio: f64,
    pub min_luma_p50: Option<f64>,
}

impl Default for LuminanceBoundsThresholds {
    fn default() -> Self {
        Self {
            max_blown_white_ratio: 0.08,
            max_crushed_black_ratio: 0.25,
            min_luma_p50: None,
        }
    }
}

/// Pure-Rust PNG histogram report for blown-white, crushed-black, and median luma checks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LuminanceBoundsReport {
    pub width: u32,
    pub height: u32,
    pub total_pixels: u64,
    pub blown_white_pixels: u64,
    pub blown_white_ratio: f64,
    pub crushed_black_pixels: u64,
    pub crushed_black_ratio: f64,
    pub luma_p50: f64,
    pub passed: bool,
    pub violations: Vec<String>,
}

/// Compute blown-white (`R>=250 & G>=250 & B>=250`), crushed-black (`luma <= 5.0`),
/// and median luminance (`luma_p50`) histogram metrics over a PNG buffer.
pub fn analyze_luminance_bounds(
    png_bytes: &[u8],
    thresholds: &LuminanceBoundsThresholds,
) -> Result<LuminanceBoundsReport> {
    let (width, height, rgba) = decode_png_rgba(png_bytes)?;
    if width == 0 || height == 0 {
        bail!("empty PNG for luminance bounds check");
    }
    let total_pixels = (width as u64) * (height as u64);
    let mut blown_white_pixels = 0u64;
    let mut crushed_black_pixels = 0u64;
    let mut hist = [0u64; 256];

    for px in rgba.chunks_exact(4) {
        let (r, g, b) = (px[0], px[1], px[2]);
        if r >= 250 && g >= 250 && b >= 250 {
            blown_white_pixels += 1;
        }
        let luma = 0.2126 * (r as f64) + 0.7152 * (g as f64) + 0.0722 * (b as f64);
        if luma <= 5.0 {
            crushed_black_pixels += 1;
        }
        let bin = luma.round().clamp(0.0, 255.0) as usize;
        hist[bin] += 1;
    }

    let target = total_pixels.div_ceil(2);
    let mut cum = 0u64;
    let mut luma_p50 = 0.0f64;
    for (bin, &count) in hist.iter().enumerate() {
        cum += count;
        if cum >= target {
            luma_p50 = bin as f64;
            break;
        }
    }

    let tf = total_pixels as f64;
    let blown_white_ratio = round_to((blown_white_pixels as f64) / tf, 5);
    let crushed_black_ratio = round_to((crushed_black_pixels as f64) / tf, 5);
    let mut violations = Vec::new();
    if blown_white_ratio > thresholds.max_blown_white_ratio {
        violations.push(format!(
            "blown_white_ratio {blown_white_ratio} > max_blown_white_ratio {}",
            thresholds.max_blown_white_ratio
        ));
    }
    if crushed_black_ratio > thresholds.max_crushed_black_ratio {
        violations.push(format!(
            "crushed_black_ratio {crushed_black_ratio} > max_crushed_black_ratio {}",
            thresholds.max_crushed_black_ratio
        ));
    }
    if let Some(min_p50) = thresholds.min_luma_p50 {
        if luma_p50 < min_p50 {
            violations.push(format!("luma_p50 {luma_p50} < min_luma_p50 {min_p50}"));
        }
    }

    Ok(LuminanceBoundsReport {
        width,
        height,
        total_pixels,
        blown_white_pixels,
        blown_white_ratio,
        crushed_black_pixels,
        crushed_black_ratio,
        luma_p50,
        passed: violations.is_empty(),
        violations,
    })
}

/// Fail-closed assertion preventing white-clipped shorelines and black-crushed renders.
pub fn assert_luminance_bounds(
    label: &str,
    png_bytes: &[u8],
    thresholds: &LuminanceBoundsThresholds,
) -> Result<LuminanceBoundsReport> {
    if !thresholds.max_blown_white_ratio.is_finite()
        || !(0.0..=1.0).contains(&thresholds.max_blown_white_ratio)
    {
        bail!(
            "[{label}] invalid max_blown_white_ratio ({}); expected finite value in [0.0, 1.0]",
            thresholds.max_blown_white_ratio
        );
    }
    if !thresholds.max_crushed_black_ratio.is_finite()
        || !(0.0..=1.0).contains(&thresholds.max_crushed_black_ratio)
    {
        bail!(
            "[{label}] invalid max_crushed_black_ratio ({}); expected finite value in [0.0, 1.0]",
            thresholds.max_crushed_black_ratio
        );
    }
    if let Some(min_p50) = thresholds.min_luma_p50 {
        if !min_p50.is_finite() || !(0.0..=255.0).contains(&min_p50) {
            bail!(
                "[{label}] invalid min_luma_p50 ({min_p50}); expected finite value in [0.0, 255.0]"
            );
        }
    }
    let report = analyze_luminance_bounds(png_bytes, thresholds)?;
    if !report.passed {
        bail!("[{label}] luminance bounds failed: {}", report.violations.join("; "));
    }
    Ok(report)
}

/// Rectangular exclusion mask for `perceptual_diff_png`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IgnoreRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl IgnoreRect {
    #[inline]
    pub fn contains(&self, px: u32, py: u32) -> bool {
        px >= self.x
            && py >= self.y
            && px < self.x.saturating_add(self.width)
            && py < self.y.saturating_add(self.height)
    }
}

/// Options controlling perceptual visual diffing and heatmap emission.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisualDiffOptions {
    pub channel_threshold: u16,
    pub ignore_rects: Vec<IgnoreRect>,
    pub emit_heatmap: bool,
}

impl Default for VisualDiffOptions {
    fn default() -> Self {
        Self {
            channel_threshold: 6,
            ignore_rects: Vec::new(),
            emit_heatmap: false,
        }
    }
}

/// Result of comparing two PNG frames with ΔE2000, 8×8 luminance SSIM, and pixel-diff ratio.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisualDiffReport {
    pub width: u32,
    pub height: u32,
    pub pixel_diff_ratio: f64,
    pub mean_delta_e2000: f64,
    pub ssim: f64,
    pub changed_pixels: u64,
    pub total_pixels: u64,
    pub heatmap_png: Option<Vec<u8>>,
}

/// Result of Harding / WCAG 2.3.1 `< 3 Hz` flash safety screening (OUT-05).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardingFlashReport {
    pub passed: bool,
    pub max_flashes_per_second: usize,
    pub red_flash_events: usize,
    pub luminance_flash_events: usize,
}

#[inline]
fn srgb_to_linear(c: u8) -> f64 {
    let v = (c as f64) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn lab_f(t: f64) -> f64 {
    const EPS: f64 = 216.0 / 24389.0;
    const KAPPA: f64 = 24389.0 / 27.0;
    if t > EPS {
        t.cbrt()
    } else {
        (KAPPA * t + 16.0) / 116.0
    }
}

/// Convert 8-bit sRGB to CIE Lab (D65 reference white).
#[inline]
fn rgb_to_lab(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let rl = srgb_to_linear(r);
    let gl = srgb_to_linear(g);
    let bl = srgb_to_linear(b);

    let x = rl * 0.4124564 + gl * 0.3575761 + bl * 0.1804375;
    let y = rl * 0.2126729 + gl * 0.7151522 + bl * 0.0721750;
    let z = rl * 0.0193339 + gl * 0.1191920 + bl * 0.9503041;

    let fx = lab_f(x / 0.95047);
    let fy = lab_f(y / 1.00000);
    let fz = lab_f(z / 1.08883);

    (116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz))
}

/// Exact CIEDE2000 (ΔE₀₀) perceptual colour difference (Sharma, Wu & Dalal 2005; kL=kC=kH=1).
fn delta_e2000_lab(lab1: (f64, f64, f64), lab2: (f64, f64, f64)) -> f64 {
    let (l1, a1, b1) = lab1;
    let (l2, a2, b2) = lab2;

    const POW25_7: f64 = 6_103_515_625.0; // 25^7

    let c1 = (a1 * a1 + b1 * b1).sqrt();
    let c2 = (a2 * a2 + b2 * b2).sqrt();
    let c_bar = 0.5 * (c1 + c2);
    let c_bar7 = c_bar.powi(7);
    let g = 0.5 * (1.0 - (c_bar7 / (c_bar7 + POW25_7)).sqrt());

    let a1p = (1.0 + g) * a1;
    let a2p = (1.0 + g) * a2;
    let c1p = (a1p * a1p + b1 * b1).sqrt();
    let c2p = (a2p * a2p + b2 * b2).sqrt();

    let h1p = if c1p == 0.0 {
        0.0
    } else {
        let deg = b1.atan2(a1p).to_degrees();
        if deg < 0.0 { deg + 360.0 } else { deg }
    };
    let h2p = if c2p == 0.0 {
        0.0
    } else {
        let deg = b2.atan2(a2p).to_degrees();
        if deg < 0.0 { deg + 360.0 } else { deg }
    };

    let dl_p = l2 - l1;
    let dc_p = c2p - c1p;

    let dh_p_deg = if c1p * c2p == 0.0 {
        0.0
    } else {
        let diff = h2p - h1p;
        if diff.abs() <= 180.0 {
            diff
        } else if diff > 180.0 {
            diff - 360.0
        } else {
            diff + 360.0
        }
    };
    let cap_dh_p = 2.0 * (c1p * c2p).sqrt() * (dh_p_deg.to_radians() * 0.5).sin();

    let l_bar_p = 0.5 * (l1 + l2);
    let c_bar_p = 0.5 * (c1p + c2p);

    let h_bar_p = if c1p * c2p == 0.0 {
        h1p + h2p
    } else if (h1p - h2p).abs() <= 180.0 {
        0.5 * (h1p + h2p)
    } else if h1p + h2p < 360.0 {
        0.5 * (h1p + h2p + 360.0)
    } else {
        0.5 * (h1p + h2p - 360.0)
    };

    let t = 1.0
        - 0.17 * (h_bar_p - 30.0).to_radians().cos()
        + 0.24 * (2.0 * h_bar_p).to_radians().cos()
        + 0.32 * (3.0 * h_bar_p + 6.0).to_radians().cos()
        - 0.20 * (4.0 * h_bar_p - 63.0).to_radians().cos();

    let d_theta = 30.0 * (-(((h_bar_p - 275.0) / 25.0).powi(2))).exp();
    let c_bar_p7 = c_bar_p.powi(7);
    let r_c = 2.0 * (c_bar_p7 / (c_bar_p7 + POW25_7)).sqrt();

    let lm50_sq = (l_bar_p - 50.0).powi(2);
    let s_l = 1.0 + (0.015 * lm50_sq) / (20.0 + lm50_sq).sqrt();
    let s_c = 1.0 + 0.045 * c_bar_p;
    let s_h = 1.0 + 0.015 * c_bar_p * t;
    let r_t = -(2.0 * d_theta).to_radians().sin() * r_c;

    let t_l = dl_p / s_l;
    let t_c = dc_p / s_c;
    let t_h = cap_dh_p / s_h;

    (t_l * t_l + t_c * t_c + t_h * t_h + r_t * t_c * t_h)
        .max(0.0)
        .sqrt()
}

fn encode_rgba_png_bytes(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().context("failed to write PNG header")?;
        writer
            .write_image_data(rgba)
            .context("failed to encode PNG heatmap data")?;
    }
    Ok(out)
}

#[inline]
fn is_ignored(x: u32, y: u32, ignore_rects: &[IgnoreRect]) -> bool {
    ignore_rects.iter().any(|rect| rect.contains(x, y))
}

#[inline]
fn rec709_luma_255(r: u8, g: u8, b: u8) -> f64 {
    0.2126 * (r as f64) + 0.7152 * (g as f64) + 0.0722 * (b as f64)
}

/// Compute 8×8 windowed luminance SSIM over unmasked pixels.
fn compute_luminance_ssim(
    width: u32,
    height: u32,
    a: &[u8],
    b: &[u8],
    ignore_rects: &[IgnoreRect],
) -> f64 {
    const C1: f64 = 6.5025; // (0.01 * 255)^2
    const C2: f64 = 58.5225; // (0.03 * 255)^2
    const WIN: u32 = 8;

    let mut ssim_sum = 0.0f64;
    let mut win_count = 0u64;

    let mut wy = 0u32;
    while wy < height {
        let wy_end = (wy + WIN).min(height);
        let mut wx = 0u32;
        while wx < width {
            let wx_end = (wx + WIN).min(width);
            let mut sum_x = 0.0f64;
            let mut sum_y = 0.0f64;
            let mut sum_x2 = 0.0f64;
            let mut sum_y2 = 0.0f64;
            let mut sum_xy = 0.0f64;
            let mut n = 0u64;

            for y in wy..wy_end {
                let row = (y as usize) * (width as usize) * 4;
                for x in wx..wx_end {
                    if !ignore_rects.is_empty() && is_ignored(x, y, ignore_rects) {
                        continue;
                    }
                    let idx = row + (x as usize) * 4;
                    let lx = rec709_luma_255(a[idx], a[idx + 1], a[idx + 2]);
                    let ly = rec709_luma_255(b[idx], b[idx + 1], b[idx + 2]);
                    sum_x += lx;
                    sum_y += ly;
                    sum_x2 += lx * lx;
                    sum_y2 += ly * ly;
                    sum_xy += lx * ly;
                    n += 1;
                }
            }

            if n > 0 {
                let nf = n as f64;
                let mu_x = sum_x / nf;
                let mu_y = sum_y / nf;
                let (var_x, var_y, cov_xy) = if n > 1 {
                    let denom = (n - 1) as f64;
                    let vx = ((sum_x2 - nf * mu_x * mu_x) / denom).max(0.0);
                    let vy = ((sum_y2 - nf * mu_y * mu_y) / denom).max(0.0);
                    let cv = (sum_xy - nf * mu_x * mu_y) / denom;
                    (vx, vy, cv)
                } else {
                    (0.0, 0.0, 0.0)
                };
                let num = (2.0 * mu_x * mu_y + C1) * (2.0 * cov_xy + C2);
                let den = (mu_x * mu_x + mu_y * mu_y + C1) * (var_x + var_y + C2);
                ssim_sum += if den > 0.0 { num / den } else { 1.0 };
                win_count += 1;
            }

            wx += WIN;
        }
        wy += WIN;
    }

    if win_count == 0 {
        1.0
    } else {
        (ssim_sum / (win_count as f64)).clamp(-1.0, 1.0)
    }
}

/// Compare two PNG images with pixel-diff ratio, CIE ΔE2000, 8×8 luminance SSIM,
/// optional exclusion rectangles, and an optional PNG difference heatmap.
pub fn perceptual_diff_png(
    before: &[u8],
    after: &[u8],
    opts: &VisualDiffOptions,
) -> Result<VisualDiffReport> {
    let (aw, ah, a) = decode_png_rgba(before)?;
    let (bw, bh, b) = decode_png_rgba(after)?;
    if aw != bw || ah != bh || aw == 0 || ah == 0 {
        bail!("PNG dimension mismatch for perceptual diff ({aw}x{ah} vs {bw}x{bh})");
    }

    let mut total_pixels = 0u64;
    let mut changed_pixels = 0u64;
    let mut sum_delta_e = 0.0f64;
    let mut heatmap = if opts.emit_heatmap {
        Some(vec![0u8; (aw as usize) * (ah as usize) * 4])
    } else {
        None
    };

    for y in 0..ah {
        let row = (y as usize) * (aw as usize) * 4;
        for x in 0..aw {
            let idx = row + (x as usize) * 4;
            if !opts.ignore_rects.is_empty() && is_ignored(x, y, &opts.ignore_rects) {
                if let Some(ref mut hm) = heatmap {
                    hm[idx] = 60;
                    hm[idx + 1] = 70;
                    hm[idx + 2] = 85;
                    hm[idx + 3] = 255;
                }
                continue;
            }

            total_pixels += 1;
            let (ar, ag, ab) = (a[idx], a[idx + 1], a[idx + 2]);
            let (br, bg, bb) = (b[idx], b[idx + 1], b[idx + 2]);

            let dr = (ar as i16 - br as i16).unsigned_abs();
            let dg = (ag as i16 - bg as i16).unsigned_abs();
            let db = (ab as i16 - bb as i16).unsigned_abs();
            let is_changed = dr + dg + db >= opts.channel_threshold;
            if is_changed {
                changed_pixels += 1;
            }

            let de = if ar == br && ag == bg && ab == bb {
                0.0
            } else {
                delta_e2000_lab(rgb_to_lab(ar, ag, ab), rgb_to_lab(br, bg, bb))
            };
            sum_delta_e += de;

            if let Some(ref mut hm) = heatmap {
                if is_changed {
                    let t = (de / 100.0).clamp(0.0, 1.0);
                    hm[idx] = 255;
                    hm[idx + 1] = (190.0 * (1.0 - t)).round() as u8;
                    hm[idx + 2] = (80.0 * t).round() as u8;
                    hm[idx + 3] = 255;
                } else {
                    let g = (rec709_luma_255(br, bg, bb) * 0.35).round().clamp(0.0, 255.0) as u8;
                    hm[idx] = g;
                    hm[idx + 1] = g;
                    hm[idx + 2] = g;
                    hm[idx + 3] = 255;
                }
            }
        }
    }

    let (pixel_diff_ratio, mean_delta_e2000, ssim) = if total_pixels == 0 {
        (0.0, 0.0, 1.0)
    } else {
        let tf = total_pixels as f64;
        (
            round_to((changed_pixels as f64) / tf, 5),
            round_to(sum_delta_e / tf, 4),
            round_to(compute_luminance_ssim(aw, ah, &a, &b, &opts.ignore_rects), 5),
        )
    };

    let heatmap_png = match heatmap {
        Some(buf) => Some(encode_rgba_png_bytes(aw, ah, &buf)?),
        None => None,
    };

    Ok(VisualDiffReport {
        width: aw,
        height: ah,
        pixel_diff_ratio,
        mean_delta_e2000,
        ssim,
        changed_pixels,
        total_pixels,
        heatmap_png,
    })
}

/// Manages baseline golden PNG snapshots on disk for visual regression suites.
#[derive(Debug, Clone)]
pub struct GoldenManager {
    baseline_dir: PathBuf,
    update_snapshots: bool,
}

impl GoldenManager {
    pub fn new(baseline_dir: impl Into<PathBuf>, update_snapshots: bool) -> Self {
        Self {
            baseline_dir: baseline_dir.into(),
            update_snapshots,
        }
    }

    pub fn baseline_dir(&self) -> &Path {
        &self.baseline_dir
    }

    pub fn update_snapshots(&self) -> bool {
        self.update_snapshots
    }

    /// Compare `actual_png` against the stored baseline `<baseline_dir>/<name>.png`,
    /// or write/overwrite the baseline when `update_snapshots` is enabled.
    pub fn compare_or_update(
        &self,
        name: &str,
        actual_png: &[u8],
        opts: &VisualDiffOptions,
    ) -> Result<VisualDiffReport> {
        let filename = if name.ends_with(".png") {
            name.to_string()
        } else {
            format!("{name}.png")
        };
        let rel = Path::new(&filename);
        if rel.is_absolute()
            || rel
                .components()
                .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_)))
        {
            bail!("invalid golden snapshot name '{name}': path traversal not allowed");
        }
        let path = self.baseline_dir.join(rel);

        if self.update_snapshots {
            let (w, h, _) = decode_png_rgba(actual_png)?;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).with_context(|| {
                    format!("failed to create golden baseline directory {}", parent.display())
                })?;
            }
            std::fs::write(&path, actual_png).with_context(|| {
                format!("failed to write golden snapshot {}", path.display())
            })?;
            return Ok(VisualDiffReport {
                width: w,
                height: h,
                pixel_diff_ratio: 0.0,
                mean_delta_e2000: 0.0,
                ssim: 1.0,
                changed_pixels: 0,
                total_pixels: (w as u64) * (h as u64),
                heatmap_png: None,
            });
        }

        if !path.exists() {
            bail!(
                "missing golden baseline snapshot '{}'; re-run with update_snapshots=true",
                path.display()
            );
        }
        let baseline = std::fs::read(&path)
            .with_context(|| format!("failed to read golden snapshot {}", path.display()))?;
        perceptual_diff_png(&baseline, actual_png, opts)
    }
}

fn max_events_in_one_second(timestamps: &[f64]) -> usize {
    let mut best = 0usize;
    let mut start = 0usize;
    for end in 0..timestamps.len() {
        while timestamps[end] - timestamps[start] >= 1.0 - 1e-9 {
            start += 1;
        }
        let count = end - start + 1;
        if count > best {
            best = count;
        }
    }
    best
}

/// Screen a sequence of rendered PNG frames for Harding / WCAG 2.3.1 `< 3 Hz` flash safety (OUT-05).
/// Detects opposing relative-luminance transitions (`>= 10%`) and opposing saturated-red
/// transitions (`>= 20.0` on the WCAG 320-scaled red metric) within any 1-second sliding window.
/// Fails when more than 3 flashes occur per second.
pub fn check_harding_flash_safety(frames_png: &[&[u8]], fps: f64) -> Result<HardingFlashReport> {
    if !fps.is_finite() || fps <= 0.0 {
        bail!("invalid fps ({fps}) for Harding flash safety check; expected finite value > 0");
    }
    if frames_png.len() < 2 {
        return Ok(HardingFlashReport {
            passed: true,
            max_flashes_per_second: 0,
            red_flash_events: 0,
            luminance_flash_events: 0,
        });
    }

    let mut expected_dims: Option<(u32, u32)> = None;
    let mut lumas = Vec::with_capacity(frames_png.len());
    let mut reds = Vec::with_capacity(frames_png.len());

    for (fi, &frame) in frames_png.iter().enumerate() {
        let (w, h, rgba) = decode_png_rgba(frame)
            .with_context(|| format!("failed to decode frame {fi} for Harding flash check"))?;
        if w == 0 || h == 0 {
            bail!("empty frame {fi} ({w}x{h}) for Harding flash check");
        }
        if let Some((ew, eh)) = expected_dims {
            if w != ew || h != eh {
                bail!(
                    "frame dimension mismatch at frame {fi} ({w}x{h} vs {ew}x{eh}) for Harding flash check"
                );
            }
        } else {
            expected_dims = Some((w, h));
        }

        let mut sum_luma = 0.0f64;
        let mut sum_red = 0.0f64;
        let pixels = (w as u64) * (h as u64);

        for px in rgba.chunks_exact(4) {
            let alpha = (px[3] as f64) / 255.0;
            let rl = srgb_to_linear(px[0]) * alpha;
            let gl = srgb_to_linear(px[1]) * alpha;
            let bl = srgb_to_linear(px[2]) * alpha;
            sum_luma += 0.2126 * rl + 0.7152 * gl + 0.0722 * bl;

            let sum_rgb = rl + gl + bl;
            if sum_rgb > 0.0 && (rl / sum_rgb) >= 0.8 {
                sum_red += (rl - gl - bl).max(0.0) * 320.0;
            }
        }

        let pf = pixels as f64;
        lumas.push(sum_luma / pf);
        reds.push(sum_red / pf);
    }

    let mut luma_pending_dir: i8 = 0;
    let mut red_pending_dir: i8 = 0;
    let mut luma_times: Vec<f64> = Vec::new();
    let mut red_times: Vec<f64> = Vec::new();

    for i in 1..frames_png.len() {
        let t = (i as f64) / fps;

        let dl = lumas[i] - lumas[i - 1];
        let darker = lumas[i].min(lumas[i - 1]);
        if dl.abs() >= 0.10 && darker < 0.80 {
            let dir = if dl > 0.0 { 1 } else { -1 };
            if luma_pending_dir != 0 && dir == -luma_pending_dir {
                luma_times.push(t);
                luma_pending_dir = 0;
            } else {
                luma_pending_dir = dir;
            }
        }

        let dr = reds[i] - reds[i - 1];
        if dr.abs() >= 20.0 {
            let dir = if dr > 0.0 { 1 } else { -1 };
            if red_pending_dir != 0 && dir == -red_pending_dir {
                red_times.push(t);
                red_pending_dir = 0;
            } else {
                red_pending_dir = dir;
            }
        }
    }

    let max_luma_fps = max_events_in_one_second(&luma_times);
    let max_red_fps = max_events_in_one_second(&red_times);
    let max_flashes_per_second = max_luma_fps.max(max_red_fps);

    Ok(HardingFlashReport {
        passed: max_flashes_per_second <= 3,
        max_flashes_per_second,
        red_flash_events: red_times.len(),
        luminance_flash_events: luma_times.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_rgba_png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, w, h);
            encoder.set_color(ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(rgba).unwrap();
        }
        out
    }

    fn solid_png(w: u32, h: u32, r: u8, g: u8, b: u8, a: u8) -> Vec<u8> {
        let mut buf = vec![0u8; (w * h * 4) as usize];
        for px in buf.chunks_exact_mut(4) {
            px.copy_from_slice(&[r, g, b, a]);
        }
        encode_rgba_png(w, h, &buf)
    }

    fn unique_temp_dir(prefix: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("{prefix}_{}_{nanos}", std::process::id()))
    }

    #[test]
    fn analyzes_and_diffs_synthetic_pngs() {
        let (w, h) = (32u32, 32u32);
        let solid = solid_png(w, h, 30, 30, 30, 255);
        let solid_stats = analyze_png(&solid).unwrap();
        assert_eq!(solid_stats.unique_colors, 1);
        assert_eq!(solid_stats.std_luma, 0.0);
        assert!(
            assert_real_rendered_scene("solid", &solid_stats, &SceneThresholds::default()).is_err()
        );

        let mut grad = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                grad[i] = (x * 8) as u8;
                grad[i + 1] = (y * 8) as u8;
                grad[i + 2] = ((x + y) * 4) as u8;
                grad[i + 3] = 255;
            }
        }
        let grad_png = encode_rgba_png(w, h, &grad);
        let grad_stats = analyze_png(&grad_png).unwrap();
        assert!(grad_stats.unique_colors >= 256);
        assert!(grad_stats.std_luma > 8.0);
        assert!(grad_stats.shannon_entropy_bits >= 2.5);
        assert!(
            assert_real_rendered_scene("grad", &grad_stats, &SceneThresholds::default()).is_ok()
        );

        let crop = analyze_png_crop(&grad_png, 0, 0, 16, 16).unwrap();
        assert_eq!(crop.width, 16);
        assert_eq!(crop.height, 16);

        assert_eq!(diff_png_ratio(&grad_png, &grad_png, 6).unwrap(), 0.0);
        assert!(diff_png_ratio(&solid, &grad_png, 6).unwrap() > 0.9);
    }

    #[test]
    fn delta_e2000_matches_sharma_reference_values() {
        // Sharma, Wu & Dalal (2005) Table 1 pair 1 & pair 2.
        let de1 = delta_e2000_lab((50.0, 2.6772, -79.7751), (50.0, 0.0, -82.7485));
        assert!((de1 - 2.0425).abs() < 0.001, "expected 2.0425, got {de1}");
        let de2 = delta_e2000_lab((50.0, 3.1571, -77.2803), (50.0, 0.0, -82.7485));
        assert!((de2 - 2.8615).abs() < 0.001, "expected 2.8615, got {de2}");
        // Identical colours => 0; black vs white => 100.
        assert_eq!(delta_e2000_lab((50.0, 10.0, -20.0), (50.0, 10.0, -20.0)), 0.0);
        let bw = delta_e2000_lab(rgb_to_lab(0, 0, 0), rgb_to_lab(255, 255, 255));
        assert!((bw - 100.0).abs() < 0.05, "expected ~100.0, got {bw}");
    }

    #[test]
    fn perceptual_diff_supports_ignore_rects_and_heatmap() {
        let (w, h) = (16u32, 16u32);
        let before = solid_png(w, h, 20, 40, 60, 255);
        let mut after_buf = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                if x < 8 && y < 8 {
                    after_buf[i..i + 4].copy_from_slice(&[240, 20, 20, 255]);
                } else {
                    after_buf[i..i + 4].copy_from_slice(&[20, 40, 60, 255]);
                }
            }
        }
        let after = encode_rgba_png(w, h, &after_buf);

        let full = perceptual_diff_png(
            &before,
            &after,
            &VisualDiffOptions {
                channel_threshold: 6,
                ignore_rects: vec![],
                emit_heatmap: true,
            },
        )
        .unwrap();
        assert_eq!(full.changed_pixels, 64);
        assert_eq!(full.total_pixels, 256);
        assert!((full.pixel_diff_ratio - 0.25).abs() < 1e-5);
        assert!(full.mean_delta_e2000 > 5.0);
        assert!(full.ssim < 0.99);
        let hm = full.heatmap_png.expect("expected heatmap png");
        let (hw, hh, _) = decode_png_rgba(&hm).unwrap();
        assert_eq!((hw, hh), (w, h));

        let masked = perceptual_diff_png(
            &before,
            &after,
            &VisualDiffOptions {
                channel_threshold: 6,
                ignore_rects: vec![IgnoreRect {
                    x: 0,
                    y: 0,
                    width: 8,
                    height: 8,
                }],
                emit_heatmap: false,
            },
        )
        .unwrap();
        assert_eq!(masked.changed_pixels, 0);
        assert_eq!(masked.total_pixels, 192);
        assert_eq!(masked.pixel_diff_ratio, 0.0);
        assert_eq!(masked.mean_delta_e2000, 0.0);
        assert!((masked.ssim - 1.0).abs() < 1e-5);
        assert!(masked.heatmap_png.is_none());
    }

    #[test]
    fn golden_manager_updates_compares_and_blocks_traversal() {
        let dir = unique_temp_dir("synth_audit_golden");
        let gm_update = GoldenManager::new(&dir, true);
        let gm_check = GoldenManager::new(&dir, false);
        let opts = VisualDiffOptions::default();

        let img_a = solid_png(8, 8, 100, 150, 200, 255);
        let img_b = solid_png(8, 8, 100, 150, 250, 255);

        assert!(gm_check.compare_or_update("hero", &img_a, &opts).is_err());
        assert!(gm_check.compare_or_update("../escape", &img_a, &opts).is_err());

        let saved = gm_update.compare_or_update("hero", &img_a, &opts).unwrap();
        assert_eq!(saved.pixel_diff_ratio, 0.0);

        let same = gm_check.compare_or_update("hero", &img_a, &opts).unwrap();
        assert_eq!(same.changed_pixels, 0);
        assert!((same.ssim - 1.0).abs() < 1e-5);

        let diff = gm_check.compare_or_update("hero", &img_b, &opts).unwrap();
        assert_eq!(diff.changed_pixels, 64);
        assert!(diff.mean_delta_e2000 > 1.0);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn harding_flash_safety_passes_safe_and_fails_strobe() {
        let black = solid_png(8, 8, 0, 0, 0, 255);
        let white = solid_png(8, 8, 255, 255, 255, 255);
        let red = solid_png(8, 8, 255, 0, 0, 255);

        // 2 Hz luminance flash at 10 fps (period = 5 frames -> approximate 2 pairs/sec: B,B,W,W,W,B,B,W,W,W)
        let safe_seq: Vec<&[u8]> = vec![
            &black, &black, &white, &white, &white, &black, &black, &white, &white, &white, &black,
        ];
        let safe_rep = check_harding_flash_safety(&safe_seq, 10.0).unwrap();
        assert!(safe_rep.passed, "expected 2 Hz to pass: {safe_rep:?}");
        assert!(safe_rep.max_flashes_per_second <= 3);

        // 5 Hz black/white strobe at 10 fps => 5 flash pairs in 1.0 s -> FAIL
        let strobe_seq: Vec<&[u8]> = vec![
            &black, &white, &black, &white, &black, &white, &black, &white, &black, &white, &black,
        ];
        let strobe_rep = check_harding_flash_safety(&strobe_seq, 10.0).unwrap();
        assert!(!strobe_rep.passed, "expected 5 Hz strobe to fail: {strobe_rep:?}");
        assert!(strobe_rep.luminance_flash_events >= 4);
        assert!(strobe_rep.max_flashes_per_second > 3);

        // 5 Hz saturated red strobe at 10 fps => FAIL on red flashes
        let red_seq: Vec<&[u8]> = vec![
            &black, &red, &black, &red, &black, &red, &black, &red, &black, &red, &black,
        ];
        let red_rep = check_harding_flash_safety(&red_seq, 10.0).unwrap();
        assert!(!red_rep.passed, "expected red strobe to fail: {red_rep:?}");
        assert!(red_rep.red_flash_events >= 4);

        // Single frame or zero/NaN fps handling
        assert!(check_harding_flash_safety(&[&black], 30.0).unwrap().passed);
        assert!(check_harding_flash_safety(&[&black, &white], 0.0).is_err());
    }

    #[test]
    fn luminance_bounds_rejects_blown_white_and_crushed_black() {
        let th = LuminanceBoundsThresholds {
            max_blown_white_ratio: 0.08,
            max_crushed_black_ratio: 0.25,
            min_luma_p50: Some(40.0),
        };
        let white = solid_png(16, 16, 252, 252, 252, 255);
        let white_err = assert_luminance_bounds("blown", &white, &th).unwrap_err().to_string();
        assert!(white_err.contains("blown_white_ratio"), "err={white_err}");

        let black = solid_png(16, 16, 2, 2, 2, 255);
        let black_err = assert_luminance_bounds("crushed", &black, &th).unwrap_err().to_string();
        assert!(black_err.contains("crushed_black_ratio"), "err={black_err}");
        assert!(black_err.contains("luma_p50"), "err={black_err}");

        let mid = solid_png(16, 16, 110, 120, 100, 255);
        let ok_rep = assert_luminance_bounds("mid", &mid, &th).expect("balanced frame passes");
        assert!(ok_rep.passed);
        assert_eq!(ok_rep.blown_white_ratio, 0.0);
        assert_eq!(ok_rep.crushed_black_ratio, 0.0);
        assert!(ok_rep.luma_p50 >= 100.0);
    }

    #[test]
    fn assert_luminance_bounds_rejects_nan_and_out_of_range_thresholds() {
        let mid = solid_png(8, 8, 120, 120, 120, 255);
        let bad_cases = [
            LuminanceBoundsThresholds {
                max_blown_white_ratio: f64::NAN,
                ..Default::default()
            },
            LuminanceBoundsThresholds {
                max_blown_white_ratio: -0.01,
                ..Default::default()
            },
            LuminanceBoundsThresholds {
                max_blown_white_ratio: 1.01,
                ..Default::default()
            },
            LuminanceBoundsThresholds {
                max_crushed_black_ratio: f64::INFINITY,
                ..Default::default()
            },
            LuminanceBoundsThresholds {
                max_crushed_black_ratio: -0.5,
                ..Default::default()
            },
            LuminanceBoundsThresholds {
                max_crushed_black_ratio: 1.5,
                ..Default::default()
            },
            LuminanceBoundsThresholds {
                min_luma_p50: Some(f64::NAN),
                ..Default::default()
            },
            LuminanceBoundsThresholds {
                min_luma_p50: Some(-1.0),
                ..Default::default()
            },
            LuminanceBoundsThresholds {
                min_luma_p50: Some(256.0),
                ..Default::default()
            },
        ];
        for (idx, th) in bad_cases.iter().enumerate() {
            let err = assert_luminance_bounds("bad-th", &mid, th)
                .unwrap_err()
                .to_string();
            assert!(
                err.contains("invalid max_blown_white_ratio")
                    || err.contains("invalid max_crushed_black_ratio")
                    || err.contains("invalid min_luma_p50"),
                "case {idx} unexpected err={err}"
            );
        }
    }
}
