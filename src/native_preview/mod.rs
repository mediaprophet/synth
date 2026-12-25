// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Bounded native `.10d` visual projection for candidate inspection.

use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};
use webizen_render::VolumetricRenderer;

#[cfg(test)]
mod tests;
mod textures;

use textures::{resolve_preview_textures, strict_no_fallback_enabled};

/// Packed `.10d` graphics asset ring (128 MiB). Distinct from the 42 MiB Q42 Sentinel
/// and from the p64/LLM VRAM ledger (6 GiB default).
pub(super) const MAX_ASSET_BYTES: usize = 128 * 1024 * 1024;
const PREVIEW_SIDE: u32 = 2048;
const MAX_TOTAL_OUTPUT_BYTES: usize = 64 * 1024 * 1024;

pub(super) fn read_asset(path: &Path) -> Result<Vec<u8>, String> {
    let meta = fs::symlink_metadata(path).map_err(|e| format!("asset metadata: {e}"))?;
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > MAX_ASSET_BYTES as u64 {
        return Err("--asset must be an ordinary `.10d` file within the 128 MiB graphics ring".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(MAX_ASSET_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.is_empty() || bytes.len() > MAX_ASSET_BYTES {
        return Err("asset grew beyond the 128 MiB graphics ring".into());
    }
    Ok(bytes)
}

pub(super) fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 15) as usize] as char);
    }
    out
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("create-only output {}: {e}", path.display()))?;
    file.write_all(bytes).map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())
}

fn parse_aov_mode(raw: &str) -> Result<etalon_render::AovOutputMode, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "beauty" => Ok(etalon_render::AovOutputMode::Beauty),
        "albedo" => Ok(etalon_render::AovOutputMode::Albedo),
        "normal" => Ok(etalon_render::AovOutputMode::Normal),
        "orm" => Ok(etalon_render::AovOutputMode::Orm),
        "ao" => Ok(etalon_render::AovOutputMode::Ao),
        "shadow" => Ok(etalon_render::AovOutputMode::Shadow),
        "indirect" => Ok(etalon_render::AovOutputMode::Indirect),
        other => Err(format!(
            "unsupported --aov mode '{other}'; expected beauty|albedo|normal|orm|ao|shadow|indirect"
        )),
    }
}

fn strip_aov_arg(args: &[String]) -> Result<(Vec<String>, Option<etalon_render::AovOutputMode>), String> {
    let mut out = Vec::with_capacity(args.len());
    let mut aov = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--aov" {
            let val = args
                .get(i + 1)
                .ok_or("--aov requires a mode (beauty|albedo|normal|orm|ao|shadow|indirect)")?;
            aov = Some(parse_aov_mode(val)?);
            i += 2;
        } else {
            out.push(args[i].clone());
            i += 1;
        }
    }
    if aov.is_none() {
        if let Ok(env_aov) = std::env::var("ETALON_AOV_MODE") {
            if !env_aov.trim().is_empty() {
                aov = Some(parse_aov_mode(&env_aov)?);
            }
        }
    }
    Ok((out, aov))
}

fn create_offscreen_renderer(
    side: u32,
    aov: Option<etalon_render::AovOutputMode>,
) -> Result<VolumetricRenderer, String> {
    match aov {
        None | Some(etalon_render::AovOutputMode::Beauty) => {
            VolumetricRenderer::new_offscreen(side, side, 256)
        }
        Some(mode) => {
            let mut gpu = qualia_core_db::render::gpu::PortalGpu::new_offscreen(side, side, 256)?;
            gpu.set_aov_output_mode(mode);
            Ok(VolumetricRenderer::from_portal_gpu(gpu))
        }
    }
}

pub fn run(args: &[String]) -> Result<(), String> {
    let (args, aov_mode) = strip_aov_arg(args)?;
    let args = args.as_slice();
    if args.iter().any(|a| a == "--motion") {
        return run_auto_motion(args, aov_mode);
    }
    if args.len() == 6 || args.len() == 10 { return run_shot(args, aov_mode); }
    if (args.len() != 4 && args.len() != 8) || args[0] != "--asset" || args[2] != "--out" || (args.len() == 8 && (args[4] != "--hmc" || args[6] != "--asset-key")) {
        return Err("Usage: synth preview --asset FILE.10d --out NEW_DIR [--aov MODE] [--motion [--clip ID] [--fps N] [--duration S]] [--hmc FILE.hmc --asset-key KEY] [or --shot SHOT.json]".into());
    }
    let requested_asset_path = PathBuf::from(&args[1]);
    if requested_asset_path.extension().and_then(|s| s.to_str()) != Some("10d") {
        return Err("--asset must use the `.10d` extension".into());
    }
    let bytes = read_asset(&requested_asset_path)?;
    let asset_path = requested_asset_path
        .canonicalize()
        .map_err(|e| format!("asset path: {e}"))?;
    let source_sha256 = hex(&Sha256::digest(&bytes));
    let mut renderer = create_offscreen_renderer(PREVIEW_SIDE, aov_mode)
        .map_err(|e| format!("native offscreen renderer: {e}"))?;
    let explicit_hmc = if args.len() == 8 {
        Some((args[5].as_str(), args[7].as_str()))
    } else {
        None
    };
    let texture_receipt = resolve_preview_textures(
        &mut renderer,
        &asset_path,
        &bytes,
        explicit_hmc,
        strict_no_fallback_enabled(),
    )?;
    let (geometry, views) = renderer
        .render_10d_review_pngs(&bytes, PREVIEW_SIDE)
        .map_err(|e| format!("native `.10d` review render: {e}"))?;
    let total = views
        .iter()
        .try_fold(0usize, |sum, (_, png)| sum.checked_add(png.len()))
        .ok_or("preview output size overflow")?;
    if total > MAX_TOTAL_OUTPUT_BYTES {
        return Err("preview PNG set exceeds 64 MiB".into());
    }
    let output_dir = PathBuf::from(&args[3]);
    if fs::symlink_metadata(&output_dir).is_ok() {
        return Err("--out must name a new directory".into());
    }
    let parent = output_dir
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|_| "--out parent must already exist")?;
    let name = output_dir
        .file_name()
        .ok_or("--out needs a directory name")?;
    let destination = parent.join(name);
    let mut records = Vec::with_capacity(views.len());
    for (view, png) in &views {
        records.push(json!({
            "file": format!("{}.png", view.name),
            "camera_yaw": view.yaw,
            "camera_pitch": view.pitch,
            "camera_target": geometry.camera_target,
            "camera_distance_requested": geometry.requested_camera_distance,
            "camera_distance_applied": geometry.camera_distance,
            "sha256": hex(&Sha256::digest(png)),
            "bytes": png.len(),
            "width": PREVIEW_SIDE,
            "height": PREVIEW_SIDE,
        }));
    }
    let receipt = json!({
        "schema": "synth.native-10d-preview/v1",
        "scope": "native readback PNG projection; not model acceptance or an adapter capability receipt",
        "source": {"path": asset_path, "sha256": source_sha256, "bytes": bytes.len()},
        "renderer": "QualiaDB webizen-render::VolumetricRenderer / PortalGpu native offscreen path",
        "projection": geometry,
        "textures": texture_receipt,
        "views": records,
    });
    let receipt_bytes = serde_json::to_vec_pretty(&receipt).map_err(|e| e.to_string())?;
    let named_views: Vec<(String, Vec<u8>)> = views
        .iter()
        .map(|(v, png)| (v.name.to_string(), png.clone()))
        .collect();
    let html_bytes = crate::present::render_10d_preview_html(&receipt, &named_views)?
        .into_bytes();
    if total
        .checked_add(receipt_bytes.len())
        .and_then(|sum| sum.checked_add(html_bytes.len()))
        .ok_or("output size overflow")?
        > MAX_TOTAL_OUTPUT_BYTES
    {
        return Err("preview package exceeds 64 MiB".into());
    }
    fs::create_dir(&destination).map_err(|e| format!("create-only preview directory: {e}"))?;
    for (view, png) in views {
        write_new(&destination.join(format!("{}.png", view.name)), &png)?;
    }
    write_new(&destination.join("review-receipt.json"), &receipt_bytes)?;
    write_new(&destination.join("index.html"), &html_bytes)?;
    println!("Native review preview written: {}", destination.display());
    Ok(())
}

/// REQ-2.2: Auto-generate a motion preview shot (`--motion [--clip ID] [--fps N] [--duration S]`).
fn run_auto_motion(args: &[String], aov_mode: Option<etalon_render::AovOutputMode>) -> Result<(), String> {
    let mut asset = None;
    let mut out = None;
    let mut hmc = None;
    let mut asset_key = None;
    let mut clip_id: u64 = 1;
    let mut fps: usize = 8;
    let mut duration: f64 = 1.0;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--asset" if i + 1 < args.len() => { asset = Some(args[i + 1].clone()); i += 2; }
            "--out" if i + 1 < args.len() => { out = Some(args[i + 1].clone()); i += 2; }
            "--hmc" if i + 1 < args.len() => { hmc = Some(args[i + 1].clone()); i += 2; }
            "--asset-key" if i + 1 < args.len() => { asset_key = Some(args[i + 1].clone()); i += 2; }
            "--clip" if i + 1 < args.len() => { clip_id = args[i + 1].parse().unwrap_or(1); i += 2; }
            "--fps" if i + 1 < args.len() => { fps = args[i + 1].parse().unwrap_or(8); i += 2; }
            "--duration" if i + 1 < args.len() => { duration = args[i + 1].parse().unwrap_or(1.0); i += 2; }
            "--motion" => { i += 1; }
            _ => { i += 1; }
        }
    }
    let asset = asset.ok_or("Usage: synth preview --asset FILE.10d --out NEW_DIR --motion [--clip ID] [--fps N] [--duration S]")?;
    let out = out.ok_or("Usage: synth preview --asset FILE.10d --out NEW_DIR --motion")?;
    let frame_count = (fps.max(2) as f64 * duration.clamp(0.1, 4.0)).round() as usize;
    let frame_count = frame_count.clamp(2, 16);
    let times: Vec<f64> = (0..frame_count)
        .map(|k| (k as f64 / (frame_count - 1).max(1) as f64) * duration.clamp(0.1, 4.0))
        .collect();
    let tmp_shot = std::env::temp_dir().join(format!("synth-auto-shot-{}.json", std::process::id()));
    let shot_json = json!({
        "side": 512,
        "yaw": 35.0,
        "pitch": 20.0,
        "clip_id": clip_id,
        "times": times
    });
    fs::write(&tmp_shot, serde_json::to_vec(&shot_json).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let mut synthetic_args = vec![
        "--asset".into(),
        asset,
        "--out".into(),
        out,
        "--shot".into(),
        tmp_shot.to_string_lossy().to_string(),
    ];
    if let (Some(h), Some(k)) = (hmc, asset_key) {
        synthetic_args.extend(["--hmc".into(), h, "--asset-key".into(), k]);
    }
    let res = run_shot(&synthetic_args, aov_mode);
    let _ = fs::remove_file(tmp_shot);
    res
}

/// Render a caller-authored shot and optional digest-verified HMC textures.
fn run_shot(args: &[String], aov_mode: Option<etalon_render::AovOutputMode>) -> Result<(), String> {
    if args[0] != "--asset" || args[2] != "--out" || args[4] != "--shot" || (args.len() == 10 && (args[6] != "--hmc" || args[8] != "--asset-key")) {
        return Err("Usage: synth preview --asset FILE.10d --out NEW_DIR --shot SHOT.json [--aov MODE] [--hmc FILE.hmc --asset-key KEY]".into());
    }
    let requested_asset_path = PathBuf::from(&args[1]);
    if requested_asset_path.extension().and_then(|s| s.to_str()) != Some("10d") { return Err("--asset must use .10d".into()); }
    let bytes = read_asset(&requested_asset_path)?;
    let asset_path = requested_asset_path.canonicalize().map_err(|e| format!("asset path: {e}"))?;
    let shot_path = PathBuf::from(&args[5]);
    let meta = fs::symlink_metadata(&shot_path).map_err(|e| format!("shot metadata: {e}"))?;
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > 65536 { return Err("shot must be an ordinary JSON file at most 64 KiB".into()); }
    let shot_bytes = fs::read(&shot_path).map_err(|e| format!("shot read: {e}"))?;
    if shot_bytes.len() > 65536 { return Err("shot exceeds 64 KiB".into()); }
    let shot: webizen_render::NativeShot = serde_json::from_slice(&shot_bytes).map_err(|e| format!("shot JSON: {e}"))?;
    shot.validate()?;
    let work = (shot.side as usize).checked_mul(shot.side as usize).and_then(|n| n.checked_mul(4)).and_then(|n| n.checked_mul(shot.times.len())).ok_or("shot output size overflow")?;
    if work > MAX_TOTAL_OUTPUT_BYTES { return Err("shot frames exceed 64 MiB uncompressed budget".into()); }
    let output_dir = PathBuf::from(&args[3]);
    if fs::symlink_metadata(&output_dir).is_ok() { return Err("--out must name a new directory".into()); }
    let parent = output_dir.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")).canonicalize().map_err(|_| "--out parent must already exist")?;
    let destination = parent.join(output_dir.file_name().ok_or("--out needs a directory name")?);
    let mut renderer = create_offscreen_renderer(shot.side, aov_mode).map_err(|e| format!("native renderer: {e}"))?;
    let explicit_hmc = if args.len() == 10 {
        Some((args[7].as_str(), args[9].as_str()))
    } else {
        None
    };
    let texture_receipt = resolve_preview_textures(
        &mut renderer,
        &asset_path,
        &bytes,
        explicit_hmc,
        strict_no_fallback_enabled(),
    )?;
    let (geometry, frames) = renderer.render_10d_shot(&bytes, &shot)?;
    let mut records = Vec::new();
    let mut named = Vec::new();
    let mut total = 0usize;
    for (i, png) in frames.into_iter().enumerate() {
        total = total.checked_add(png.len()).ok_or("shot output overflow")?;
        if total > MAX_TOTAL_OUTPUT_BYTES { return Err("shot PNGs exceed output budget".into()); }
        let name = format!("frame-{i:04}");
        records.push(json!({"file":format!("{name}.png"), "time_seconds":shot.times[i], "sha256":hex(&Sha256::digest(&png)), "bytes":png.len(), "width":shot.side, "height":shot.side}));
        named.push((name, png));
    }
    let receipt = json!({"schema":"synth.native-shot/v1", "source":{"path":asset_path, "sha256":hex(&Sha256::digest(&bytes)), "bytes":bytes.len()}, "shot":shot, "projection":geometry, "textures":texture_receipt, "views":records});
    let receipt_bytes = serde_json::to_vec_pretty(&receipt).map_err(|e| e.to_string())?;
    // HTML embeds all PNGs as base64; admit their maximum combined size before allocation.
    let embedded = total.checked_add(2).and_then(|n| n.checked_div(3)).and_then(|n| n.checked_mul(4)).ok_or("shot HTML size overflow")?;
    if total.checked_add(embedded).and_then(|n| n.checked_add(receipt_bytes.len() * 8)).and_then(|n| n.checked_add(1024 * 1024)).ok_or("shot package overflow")? > MAX_TOTAL_OUTPUT_BYTES { return Err("shot package exceeds embedded HTML budget".into()); }
    let html = crate::present::render_10d_preview_html(&receipt, &named)?.into_bytes();
    if total.checked_add(receipt_bytes.len()).and_then(|n| n.checked_add(html.len())).ok_or("shot package overflow")? > MAX_TOTAL_OUTPUT_BYTES { return Err("shot package exceeds output budget".into()); }
    fs::create_dir(&destination).map_err(|e| format!("create-only preview directory: {e}"))?;
    for (name, png) in named { write_new(&destination.join(format!("{name}.png")), &png)?; }
    write_new(&destination.join("review-receipt.json"), &receipt_bytes)?;
    write_new(&destination.join("index.html"), &html)?;
    println!("Native shot written: {}", destination.display());
    Ok(())
}
