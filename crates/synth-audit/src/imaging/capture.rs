// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Standpoint gating, pre-rendered PNG directory triage, optional native GPU
//! `.10d` offscreen capture (`feature = "native-imaging"`), and bounded parallel
//! batch execution.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::lightbox::render_lightbox_png;
use super::triage::{triage_tiles_parallel, RawTile};
use super::{
    receipt_to_yaml_ld_q42, AovModality, DiagnosticImagingConfig, DiagnosticImagingReceipt,
    ImagingView, TileStatus,
};
use crate::browser::visual::sha256_hex;

/// Split a standpoint identifier into lowercase alphanumeric tokens, respecting
/// camelCase boundaries (e.g. `ThermalLWIR` -> `["thermal", "lwir"]`).
fn tokenize_standpoint(raw: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = raw.chars().collect();
    for i in 0..chars.len() {
        let ch = chars[i];
        if !ch.is_ascii_alphanumeric() {
            if !current.is_empty() {
                tokens.push(current.to_ascii_lowercase());
                current.clear();
            }
            continue;
        }
        if i > 0 && !current.is_empty() {
            let prev = chars[i - 1];
            let next_lower = chars.get(i + 1).is_some_and(|c| c.is_ascii_lowercase());
            let boundary = (prev.is_ascii_lowercase() && ch.is_ascii_uppercase())
                || (prev.is_ascii_uppercase() && ch.is_ascii_uppercase() && next_lower);
            if boundary {
                tokens.push(current.to_ascii_lowercase());
                current.clear();
            }
        }
        current.push(ch);
    }
    if !current.is_empty() {
        tokens.push(current.to_ascii_lowercase());
    }
    tokens
}

/// Fail-closed check rejecting non-visible sensor standpoints when
/// `epistemic_class` is `VIS_ONLY`.
pub fn validate_imaging_standpoint(epistemic_class: &str, standpoint: &str) -> Result<()> {
    if !epistemic_class.trim().eq_ignore_ascii_case("VIS_ONLY") {
        return Ok(());
    }
    let normalized = standpoint.trim().to_ascii_lowercase();
    let tokens = tokenize_standpoint(standpoint);

    const FORBIDDEN_SUBSTRINGS: &[&str] = &[
        "thermallwir",
        "thermal_lwir",
        "thermal-lwir",
        "nearir",
        "near_ir",
        "near-ir",
        "ultraviolet",
        "bioelectric",
        "microwave",
        "radar",
        "gamma",
        "xray",
        "x_ray",
        "x-ray",
    ];
    for pat in FORBIDDEN_SUBSTRINGS {
        if normalized.contains(pat) {
            bail!(
                "VIS_ONLY epistemic class rejects non-visible EMF standpoint '{standpoint}' (matched '{pat}')"
            );
        }
    }

    const FORBIDDEN_TOKENS: &[&str] = &[
        "lwir",
        "nir",
        "uv",
        "ir",
        "thermal",
        "radar",
        "xray",
        "bioelectric",
        "microwave",
        "gamma",
    ];
    for tok in &tokens {
        if FORBIDDEN_TOKENS.contains(&tok.as_str()) {
            bail!(
                "VIS_ONLY epistemic class rejects non-visible EMF standpoint '{standpoint}' (token '{tok}')"
            );
        }
    }
    // Catch split "x" + "ray" tokens such as `XRay` or `x-ray`.
    if tokens.windows(2).any(|w| w[0] == "x" && w[1] == "ray") {
        bail!(
            "VIS_ONLY epistemic class rejects non-visible EMF standpoint '{standpoint}' (token 'x-ray')"
        );
    }

    Ok(())
}

/// Infer `(view, modality)` from a PNG filename stem.
fn infer_view_modality(stem: &str) -> (String, String) {
    let norm = stem.trim().to_ascii_lowercase().replace('-', "_");

    // Check longest view names first so `iso_front` / `iso_back` beat `front` / `back`.
    let view_candidates = [
        "iso_front",
        "iso_back",
        "isofront",
        "isoback",
        "front",
        "back",
        "left",
        "right",
        "top",
        "bottom",
    ];
    for vc in view_candidates {
        if norm == vc {
            let view = ImagingView::from_name(vc)
                .map(|v| v.as_str().to_string())
                .unwrap_or_else(|_| vc.to_string());
            return (view, "beauty".to_string());
        }
        let prefix = format!("{vc}_");
        if let Some(rest) = norm.strip_prefix(&prefix) {
            let view = ImagingView::from_name(vc)
                .map(|v| v.as_str().to_string())
                .unwrap_or_else(|_| vc.to_string());
            let modality = AovModality::from_name(rest)
                .map(|m| m.as_str().to_string())
                .unwrap_or_else(|_| rest.to_string());
            return (view, modality);
        }
    }

    // Fallback: check if filename ends with a known `_<modality>` suffix.
    for mod_name in ["beauty", "albedo", "normal", "orm", "ao", "shadow", "indirect"] {
        let suffix = format!("_{mod_name}");
        if let Some(head) = norm.strip_suffix(&suffix) {
            let view = ImagingView::from_name(head)
                .map(|v| v.as_str().to_string())
                .unwrap_or_else(|_| head.to_string());
            return (view, mod_name.to_string());
        }
    }

    (norm, "beauty".to_string())
}

fn write_package_artifacts(
    out_dir: &Path,
    asset: String,
    asset_sha256: String,
    tiles: &[RawTile],
    file_names: &[String],
    cfg: &DiagnosticImagingConfig,
) -> Result<DiagnosticImagingReceipt> {
    std::fs::create_dir_all(out_dir)
        .with_context(|| format!("failed to create imaging output dir {}", out_dir.display()))?;

    let (mut results, aggregate_defects, front_back_diff_ratio) =
        triage_tiles_parallel(tiles, cfg)?;
    for (res, fname) in results.iter_mut().zip(file_names.iter()) {
        res.file = Some(fname.clone());
    }

    let triage_passed = results.iter().all(|r| r.status != TileStatus::Fail);
    let cols = if tiles.len() >= 4 {
        4
    } else {
        tiles.len().max(1)
    };
    let lightbox_png = render_lightbox_png(tiles, &results, cols)?;
    let lightbox_file = out_dir.join("lightbox.png");
    std::fs::write(&lightbox_file, &lightbox_png)
        .with_context(|| format!("failed to write {}", lightbox_file.display()))?;

    let yaml_file = out_dir.join("diagnostic-imaging-receipt.q42.yaml");
    let json_file = out_dir.join("diagnostic-imaging-receipt.json");

    let receipt = DiagnosticImagingReceipt::new(
        asset,
        asset_sha256,
        cfg.emf_standpoint.clone(),
        cfg.emf_epistemic_class.clone(),
        cfg.resolution,
        triage_passed,
        front_back_diff_ratio,
        results,
        aggregate_defects,
        Some(lightbox_file.to_string_lossy().into_owned()),
        Some(yaml_file.to_string_lossy().into_owned()),
    );

    let yaml_text = receipt_to_yaml_ld_q42(&receipt)?;
    std::fs::write(&yaml_file, yaml_text.as_bytes())
        .with_context(|| format!("failed to write {}", yaml_file.display()))?;
    let json_bytes = serde_json::to_vec_pretty(&receipt)
        .context("failed to serialize diagnostic imaging JSON receipt")?;
    std::fs::write(&json_file, &json_bytes)
        .with_context(|| format!("failed to write {}", json_file.display()))?;

    Ok(receipt)
}

/// Triage a directory of pre-rendered PNG tiles without requiring GPU capture
/// or the `native-imaging` feature. Writes `lightbox.png`,
/// `diagnostic-imaging-receipt.json`, and `diagnostic-imaging-receipt.q42.yaml`
/// into `out_dir`.
pub fn triage_png_directory(
    in_dir: &Path,
    out_dir: &Path,
    cfg: &DiagnosticImagingConfig,
) -> Result<DiagnosticImagingReceipt> {
    validate_imaging_standpoint(&cfg.emf_epistemic_class, &cfg.emf_standpoint)?;
    cfg.validate()?;

    let mut png_paths: Vec<PathBuf> = std::fs::read_dir(in_dir)
        .with_context(|| format!("failed to read PNG directory {}", in_dir.display()))?
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| !n.eq_ignore_ascii_case("lightbox.png"))
        })
        .collect();
    png_paths.sort();

    if png_paths.is_empty() {
        bail!("no PNG tiles found in {}", in_dir.display());
    }

    let mut tiles = Vec::with_capacity(png_paths.len());
    let mut file_names = Vec::with_capacity(png_paths.len());
    let mut digest_material = Vec::new();
    for path in &png_paths {
        let png_bytes = std::fs::read(path)
            .with_context(|| format!("failed to read PNG tile {}", path.display()))?;
        let fname = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("tile.png")
            .to_string();
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("tile");
        let (view, modality) = infer_view_modality(stem);
        let label = format!("{view}/{modality}");
        digest_material.extend_from_slice(fname.as_bytes());
        digest_material.push(0);
        digest_material.extend_from_slice(sha256_hex(&png_bytes).as_bytes());
        digest_material.push(b'\n');
        tiles.push(RawTile {
            label,
            view,
            modality,
            png_bytes,
        });
        file_names.push(fname);
    }

    let asset_sha256 = sha256_hex(&digest_material);
    let asset = in_dir.to_string_lossy().into_owned();
    write_package_artifacts(out_dir, asset, asset_sha256, &tiles, &file_names, cfg)
}

#[cfg(feature = "native-imaging")]
fn map_aov_mode(modality: AovModality) -> qualia_core_db::render::gpu::AovOutputMode {
    use qualia_core_db::render::gpu::AovOutputMode;
    match modality {
        AovModality::Beauty => AovOutputMode::Beauty,
        AovModality::Albedo => AovOutputMode::Albedo,
        AovModality::Normal => AovOutputMode::Normal,
        AovModality::Orm => AovOutputMode::Orm,
        AovModality::Ao => AovOutputMode::Ao,
        AovModality::Shadow => AovOutputMode::Shadow,
        AovModality::Indirect => AovOutputMode::Indirect,
    }
}

/// Capture an offscreen multi-view, multi-AOV diagnostic imaging package for a
/// `.10d` asset. Requires the `native-imaging` feature; always enforces
/// `validate_imaging_standpoint` first.
pub fn capture_10d_imaging_pack(
    asset_path: &Path,
    out_dir: &Path,
    cfg: &DiagnosticImagingConfig,
) -> Result<DiagnosticImagingReceipt> {
    validate_imaging_standpoint(&cfg.emf_epistemic_class, &cfg.emf_standpoint)?;
    cfg.validate()?;

    #[cfg(feature = "native-imaging")]
    {
        use qualia_core_db::render::gpu::PortalGpu;
        use webizen_render::{NativeShot, VolumetricRenderer};

        let bytes = std::fs::read(asset_path)
            .with_context(|| format!("failed to read .10d asset {}", asset_path.display()))?;
        let asset_sha256 = sha256_hex(&bytes);
        let side = cfg.resolution.clamp(128, 2048);

        std::fs::create_dir_all(out_dir).with_context(|| {
            format!("failed to create imaging output dir {}", out_dir.display())
        })?;

        let mut tiles = Vec::with_capacity(cfg.modalities.len() * cfg.views.len());
        let mut file_names = Vec::with_capacity(cfg.modalities.len() * cfg.views.len());
        let mut camera_fit: Option<([f32; 3], f32)> = None;

        for &modality in &cfg.modalities {
            let mut gpu = PortalGpu::new_offscreen(side, side, 256)
                .map_err(|e| anyhow::anyhow!("PortalGpu::new_offscreen failed: {e}"))?;
            gpu.set_aov_output_mode(map_aov_mode(modality));
            let mut renderer = VolumetricRenderer::from_portal_gpu(gpu);

            let (camera_target, camera_distance) = if let Some(fit) = camera_fit {
                fit
            } else {
                let (geom, _preview) = renderer
                    .render_10d_review_pngs(&bytes, side)
                    .map_err(|e| anyhow::anyhow!("render_10d_review_pngs failed: {e}"))?;
                let fit = (geom.camera_target, geom.camera_distance);
                camera_fit = Some(fit);
                fit
            };

            for &view in &cfg.views {
                let (yaw, pitch) = view.yaw_pitch_rad();
                let shot = NativeShot {
                    side,
                    camera_yaw: yaw,
                    camera_pitch: pitch,
                    camera_distance,
                    camera_target,
                    sun_direction: [0.45, 0.72, 0.53],
                    direct_intensity: 2.2,
                    ambient_intensity: 0.45,
                    clear_color: [0.09, 0.11, 0.14, 1.0],
                    shadows: true,
                    ao_enabled: true,
                    ao_radius: 0.05,
                    ao_strength: 0.75,
                    ao_bias: 0.001,
                    ao_samples: 12,
                    environment_probes: Vec::new(),
                    environment_fallback_rgb: [0.0; 3],
                    clip_id: None,
                    times: vec![0.0],
                };
                shot.validate()
                    .map_err(|e| anyhow::anyhow!("NativeShot validation failed: {e}"))?;
                let (_geom, mut frames) = renderer
                    .render_10d_shot(&bytes, &shot)
                    .map_err(|e| anyhow::anyhow!("render_10d_shot failed: {e}"))?;
                let png_bytes = frames
                    .pop()
                    .context("render_10d_shot returned zero frames")?;

                let fname = format!("{}_{}.png", view.as_str(), modality.as_str());
                let tile_path = out_dir.join(&fname);
                std::fs::write(&tile_path, &png_bytes)
                    .with_context(|| format!("failed to write {}", tile_path.display()))?;

                tiles.push(RawTile {
                    label: format!("{}/{}", view.as_str(), modality.as_str()),
                    view: view.as_str().to_string(),
                    modality: modality.as_str().to_string(),
                    png_bytes,
                });
                file_names.push(fname);
            }
        }

        let asset = asset_path.to_string_lossy().into_owned();
        write_package_artifacts(out_dir, asset, asset_sha256, &tiles, &file_names, cfg)
    }

    #[cfg(not(feature = "native-imaging"))]
    {
        let _ = (asset_path, out_dir);
        bail!(
            "the `native-imaging` feature is required for .10d GPU offscreen capture; \
             use `triage_png_directory` to triage pre-rendered PNG directories"
        );
    }
}

fn target_slug(index: usize, path: &Path) -> String {
    let raw = path
        .file_stem()
        .or_else(|| path.file_name())
        .and_then(|s| s.to_str())
        .unwrap_or("target");
    let mut slug = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            slug.push(ch.to_ascii_lowercase());
        } else if !slug.ends_with('_') {
            slug.push('_');
        }
    }
    let clean = slug.trim_matches('_');
    let name = if clean.is_empty() { "target" } else { clean };
    format!("{index:03}_{name}")
}

/// Process multiple directory or `.10d` file targets in bounded parallel worker
/// threads, preserving deterministic target order.
pub fn run_batch_imaging_pack(
    targets: &[PathBuf],
    out_root: &Path,
    cfg: &DiagnosticImagingConfig,
) -> Result<Vec<Result<DiagnosticImagingReceipt, String>>> {
    validate_imaging_standpoint(&cfg.emf_epistemic_class, &cfg.emf_standpoint)?;
    cfg.validate()?;

    if targets.is_empty() {
        return Ok(Vec::new());
    }
    std::fs::create_dir_all(out_root)
        .with_context(|| format!("failed to create batch output root {}", out_root.display()))?;

    let worker_count = cfg.workers.max(1).min(targets.len());
    let chunk_size = targets.len().div_ceil(worker_count);
    let mut indexed: Vec<(usize, Result<DiagnosticImagingReceipt, String>)> =
        Vec::with_capacity(targets.len());

    std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(worker_count);
        for (chunk_idx, chunk) in targets.chunks(chunk_size).enumerate() {
            let base = chunk_idx * chunk_size;
            handles.push(scope.spawn(move || {
                chunk
                    .iter()
                    .enumerate()
                    .map(|(offset, target)| {
                        let idx = base + offset;
                        let out_dir = out_root.join(target_slug(idx, target));
                        let res = if target.is_dir() {
                            triage_png_directory(target, &out_dir, cfg)
                        } else {
                            capture_10d_imaging_pack(target, &out_dir, cfg)
                        };
                        (idx, res.map_err(|e| format!("{e:#}")))
                    })
                    .collect::<Vec<_>>()
            }));
        }
        for handle in handles {
            let batch = handle
                .join()
                .map_err(|_| anyhow::anyhow!("batch imaging worker thread panicked"))?;
            indexed.extend(batch);
        }
        Ok::<(), anyhow::Error>(())
    })?;

    indexed.sort_by_key(|(idx, _)| *idx);
    Ok(indexed.into_iter().map(|(_, res)| res).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::visual::decode_png_rgba;
    use png::{BitDepth, ColorType, Encoder};

    fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = Encoder::new(&mut out, width, height);
            enc.set_color(ColorType::Rgba);
            enc.set_depth(BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            w.write_image_data(rgba).unwrap();
        }
        out
    }

    fn make_solid_png(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
        let mut buf = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..(width * height) {
            buf.extend_from_slice(&color);
        }
        encode_rgba_png(width, height, &buf)
    }

    /// Generate a shaded sphere with rich RGB variation centered on a dark
    /// slate opaque background.
    fn make_shaded_sphere_png(width: u32, height: u32, seed: u8) -> Vec<u8> {
        let bg = [0x18u8, 0x1c, 0x22, 0xff];
        let mut buf = vec![0u8; (width * height * 4) as usize];
        let cx = width as f32 * 0.5;
        let cy = height as f32 * 0.5;
        let radius = width.min(height) as f32 * 0.36;
        for y in 0..height {
            for x in 0..width {
                let p = ((y * width + x) * 4) as usize;
                let dx = (x as f32 - cx) / radius;
                let dy = (y as f32 - cy) / radius;
                let d2 = dx * dx + dy * dy;
                if d2 <= 1.0 {
                    let nz = (1.0 - d2).sqrt();
                    let light = (dx * 0.45 + dy * -0.55 + nz * 0.70).clamp(0.12, 1.0);
                    let stripe = (((x + y + seed as u32) % 17) as f32 / 17.0) * 40.0;
                    let r = ((120.0 + 115.0 * (dx * 0.5 + 0.5) + stripe) * light).clamp(15.0, 250.0);
                    let g = ((90.0 + 130.0 * (dy * 0.5 + 0.5)) * light).clamp(15.0, 250.0);
                    let b = ((80.0 + 150.0 * nz + (seed as f32) * 0.5) * light).clamp(15.0, 250.0);
                    buf[p] = r as u8;
                    buf[p + 1] = g as u8;
                    buf[p + 2] = b as u8;
                    buf[p + 3] = 255;
                } else {
                    buf[p..p + 4].copy_from_slice(&bg);
                }
            }
        }
        encode_rgba_png(width, height, &buf)
    }

    fn make_tile(label: &str, view: &str, modality: &str, png_bytes: Vec<u8>) -> RawTile {
        RawTile {
            label: label.to_string(),
            view: view.to_string(),
            modality: modality.to_string(),
            png_bytes,
        }
    }

    #[test]
    fn triage_flags_empty_or_tiny_silhouette() {
        let cfg = DiagnosticImagingConfig::default();
        let tile = make_tile("front/beauty", "front", "beauty", make_solid_png(128, 128, [20, 24, 30, 255]));
        let (results, defects, _) = triage_tiles_parallel(&[tile], &cfg).unwrap();
        assert_eq!(results[0].status, TileStatus::Fail);
        assert!(results[0].defects.contains(&"empty-or-tiny-silhouette".to_string()));
        assert!(defects.iter().any(|d| d.contains("empty-or-tiny-silhouette")));
    }

    #[test]
    fn triage_flags_edge_clipped_frame() {
        let cfg = DiagnosticImagingConfig::default();
        let w = 128u32;
        let h = 128u32;
        let mut buf = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let p = ((y * w + x) * 4) as usize;
                // Touch the entire frame border with varied shaded RGB, leaving
                // corners transparent so alpha defines the foreground mask.
                if (x == 0 && y == 0) || (x == w - 1 && y == h - 1) {
                    buf[p..p + 4].copy_from_slice(&[0, 0, 0, 0]);
                } else {
                    buf[p] = ((x * 2) % 256) as u8;
                    buf[p + 1] = ((y * 2) % 256) as u8;
                    buf[p + 2] = (((x + y) * 3) % 256) as u8;
                    buf[p + 3] = 255;
                }
            }
        }
        let tile = make_tile("front/beauty", "front", "beauty", encode_rgba_png(w, h, &buf));
        let (results, _, _) = triage_tiles_parallel(&[tile], &cfg).unwrap();
        assert!(results[0].border_touch_ratio > 0.35);
        assert!(results[0].defects.contains(&"edge-clipped-framing".to_string()));
        assert_ne!(results[0].status, TileStatus::Pass);
    }

    #[test]
    fn triage_flags_flat_untextured_albedo() {
        let cfg = DiagnosticImagingConfig::default();
        let w = 128u32;
        let h = 128u32;
        let mut buf = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let p = ((y * w + x) * 4) as usize;
                if (32..96).contains(&x) && (32..96).contains(&y) {
                    buf[p..p + 4].copy_from_slice(&[140, 120, 100, 255]);
                } else {
                    buf[p..p + 4].copy_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
        let tile = make_tile("front/albedo", "front", "albedo", encode_rgba_png(w, h, &buf));
        let (results, _, _) = triage_tiles_parallel(&[tile], &cfg).unwrap();
        assert_eq!(results[0].status, TileStatus::Fail);
        assert!(results[0].defects.contains(&"flat-untextured-albedo".to_string()));
        assert!(results[0].defects.contains(&"low-entropy-or-monochrome".to_string()));
    }

    #[test]
    fn triage_flags_disconnected_floating_islands() {
        let mut cfg = DiagnosticImagingConfig::default();
        cfg.max_islands = 2;
        let w = 128u32;
        let h = 128u32;
        let mut buf = vec![0u8; (w * h * 4) as usize];
        // Draw 5 separated 10x10 shaded squares (100px each, well above 16px speck filter).
        let offsets = [(16, 16), (48, 16), (80, 16), (32, 64), (72, 64)];
        for (ox, oy) in offsets {
            for dy in 0..10u32 {
                for dx in 0..10u32 {
                    let x = ox + dx;
                    let y = oy + dy;
                    let p = ((y * w + x) * 4) as usize;
                    buf[p] = (40 + dx * 20) as u8;
                    buf[p + 1] = (40 + dy * 20) as u8;
                    buf[p + 2] = (80 + ((x + y) % 150)) as u8;
                    buf[p + 3] = 255;
                }
            }
        }
        let tile = make_tile("front/beauty", "front", "beauty", encode_rgba_png(w, h, &buf));
        let (results, _, _) = triage_tiles_parallel(&[tile], &cfg).unwrap();
        assert_eq!(results[0].island_count, 5);
        assert!(results[0]
            .defects
            .contains(&"disconnected-floating-islands".to_string()));
        assert_ne!(results[0].status, TileStatus::Pass);
    }

    #[test]
    fn triage_flags_magenta_sentinel() {
        let cfg = DiagnosticImagingConfig::default();
        let w = 128u32;
        let h = 128u32;
        let mut buf = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let p = ((y * w + x) * 4) as usize;
                if (30..98).contains(&x) && (30..98).contains(&y) {
                    if x < 50 {
                        buf[p..p + 4].copy_from_slice(&[255, 0, 255, 255]);
                    } else {
                        buf[p] = (x * 2) as u8;
                        buf[p + 1] = (y * 2) as u8;
                        buf[p + 2] = ((x + y) % 240) as u8;
                        buf[p + 3] = 255;
                    }
                } else {
                    buf[p..p + 4].copy_from_slice(&[20, 24, 30, 255]);
                }
            }
        }
        let tile = make_tile("front/beauty", "front", "beauty", encode_rgba_png(w, h, &buf));
        let (results, _, _) = triage_tiles_parallel(&[tile], &cfg).unwrap();
        assert_eq!(results[0].status, TileStatus::Fail);
        assert!(results[0].magenta_sentinel_ratio > 0.01);
        assert!(results[0].defects.contains(&"sentinel-magenta-material".to_string()));
    }

    #[test]
    fn triage_passes_valid_shaded_png_and_is_deterministic() {
        let mut cfg = DiagnosticImagingConfig::default();
        cfg.workers = 4;
        let tiles = vec![
            make_tile("front/beauty", "front", "beauty", make_shaded_sphere_png(128, 128, 10)),
            make_tile("back/beauty", "back", "beauty", make_shaded_sphere_png(128, 128, 90)),
            make_tile("left/albedo", "left", "albedo", make_shaded_sphere_png(128, 128, 45)),
            make_tile("right/normal", "right", "normal", make_shaded_sphere_png(128, 128, 140)),
        ];
        let (r_multi, d_multi, diff_multi) = triage_tiles_parallel(&tiles, &cfg).unwrap();
        cfg.workers = 1;
        let (r_single, d_single, diff_single) = triage_tiles_parallel(&tiles, &cfg).unwrap();

        for r in &r_multi {
            assert_eq!(r.status, TileStatus::Pass, "unexpected defects: {:?}", r.defects);
            assert_eq!(r.island_count, 1);
            assert!(r.entropy >= 2.5);
            assert!(r.unique_rgb >= 128);
            assert!(r.rgb_stddev >= 6.0);
        }
        assert_eq!(d_multi, d_single);
        assert_eq!(diff_multi, diff_single);
        assert!(diff_multi.unwrap() > 0.01);
        assert_eq!(
            serde_json::to_string(&r_multi).unwrap(),
            serde_json::to_string(&r_single).unwrap()
        );
    }

    #[test]
    fn triage_warns_on_degenerate_front_back_symmetry() {
        let cfg = DiagnosticImagingConfig::default();
        let sphere = make_shaded_sphere_png(128, 128, 22);
        let tiles = vec![
            make_tile("front/beauty", "front", "beauty", sphere.clone()),
            make_tile("back/beauty", "back", "beauty", sphere),
        ];
        let (results, defects, diff) = triage_tiles_parallel(&tiles, &cfg).unwrap();
        assert_eq!(diff, Some(0.0));
        assert!(defects.contains(&"degenerate-front-back-symmetry".to_string()));
        assert_eq!(results[0].status, TileStatus::Warn);
        assert_eq!(results[1].status, TileStatus::Warn);
    }

    #[test]
    fn lightbox_round_trips_valid_rgba_png() {
        let cfg = DiagnosticImagingConfig::default();
        let tiles = vec![
            make_tile("front/beauty", "front", "beauty", make_shaded_sphere_png(128, 128, 10)),
            make_tile("back/beauty", "back", "beauty", make_solid_png(128, 128, [20, 24, 30, 255])),
            make_tile("left/normal", "left", "normal", make_shaded_sphere_png(128, 128, 60)),
        ];
        let (results, _, _) = triage_tiles_parallel(&tiles, &cfg).unwrap();
        let png = render_lightbox_png(&tiles, &results, 2).unwrap();
        let (w, h, rgba) = decode_png_rgba(&png).unwrap();
        // Expected: 2 cols x 2 rows of (256+8) x (256+24+8) with 12px gutters.
        assert_eq!(w, (12 + 2 * (264 + 12)) as u32);
        assert_eq!(h, (12 + 2 * (288 + 12)) as u32);
        assert_eq!(rgba.len(), (w * h * 4) as usize);
        // Confirm green Pass border on cell (0,0) and red Fail border on cell (1,0).
        let pass_px = ((12 * w + 12) * 4) as usize;
        assert_eq!(&rgba[pass_px..pass_px + 4], &[0x2e, 0xcc, 0x71, 0xff]);
        let fail_px = ((12 * w + (12 + 264 + 12)) * 4) as usize;
        assert_eq!(&rgba[fail_px..fail_px + 4], &[0xe7, 0x4c, 0x3c, 0xff]);
    }

    #[test]
    fn vis_only_rejects_non_visible_standpoints() {
        assert!(validate_imaging_standpoint("VIS_ONLY", "HumanPhotopicD65").is_ok());
        assert!(validate_imaging_standpoint("VIS_ONLY", "LinearRec709").is_ok());
        assert!(validate_imaging_standpoint("MULTI_SPECTRAL", "ThermalLWIR").is_ok());
        for bad in [
            "ThermalLWIR",
            "NearIR",
            "UV",
            "Ultraviolet",
            "Radar",
            "XRay",
            "X-Ray",
            "Bioelectric",
            "Microwave",
            "Gamma",
        ] {
            assert!(
                validate_imaging_standpoint("VIS_ONLY", bad).is_err(),
                "expected VIS_ONLY to reject '{bad}'"
            );
        }
    }

    #[test]
    fn triage_png_directory_end_to_end() {
        let base = std::env::temp_dir().join(format!(
            "synth_audit_imaging_e2e_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let in_dir = base.join("in");
        let out_dir = base.join("out");
        std::fs::create_dir_all(&in_dir).unwrap();
        std::fs::write(in_dir.join("front_beauty.png"), make_shaded_sphere_png(128, 128, 5)).unwrap();
        std::fs::write(in_dir.join("back_beauty.png"), make_shaded_sphere_png(128, 128, 95)).unwrap();
        std::fs::write(in_dir.join("iso_front_albedo.png"), make_shaded_sphere_png(128, 128, 40)).unwrap();

        let cfg = DiagnosticImagingConfig::default();
        let receipt = triage_png_directory(&in_dir, &out_dir, &cfg).unwrap();
        assert_eq!(receipt.schema, "synth.diagnostic-imaging-package/v1");
        assert_eq!(receipt.human_review_status, "PENDING_HUMAN_REVIEW");
        assert!(receipt.triage_passed);
        assert_eq!(receipt.tiles.len(), 3);
        assert!(receipt.tiles.iter().any(|t| t.view == "iso_front" && t.modality == "albedo"));
        assert!(out_dir.join("lightbox.png").is_file());
        assert!(out_dir.join("diagnostic-imaging-receipt.json").is_file());
        assert!(out_dir.join("diagnostic-imaging-receipt.q42.yaml").is_file());

        let yaml_text = std::fs::read_to_string(out_dir.join("diagnostic-imaging-receipt.q42.yaml")).unwrap();
        assert!(yaml_text.contains("L6QuantumPhysics"));
        assert!(yaml_text.contains("PENDING_HUMAN_REVIEW"));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(not(feature = "native-imaging"))]
    #[test]
    fn capture_10d_fails_clearly_without_native_imaging_feature() {
        let cfg = DiagnosticImagingConfig::default();
        let err = capture_10d_imaging_pack(Path::new("dummy.10d"), Path::new("out"), &cfg)
            .unwrap_err();
        assert!(err.to_string().contains("native-imaging"));
    }
}
