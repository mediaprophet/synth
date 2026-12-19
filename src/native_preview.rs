//! Bounded native `.10d` visual projection for candidate inspection.
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};
use webizen_render::VolumetricRenderer;

/// Packed `.10d` graphics asset ring (128 MiB). Distinct from the 42 MiB Q42 Sentinel
/// and from the p64/LLM VRAM ledger (6 GiB default).
const MAX_ASSET_BYTES: usize = 128 * 1024 * 1024;
const PREVIEW_SIDE: u32 = 2048;
const MAX_TOTAL_OUTPUT_BYTES: usize = 64 * 1024 * 1024;

fn read_asset(path: &Path) -> Result<Vec<u8>, String> {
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

fn hex(bytes: &[u8]) -> String {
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

fn strict_no_fallback_enabled() -> bool {
    std::env::var("ETALON_STRICT_NO_FALLBACK")
        .ok()
        .map(|v| {
            let trimmed = v.trim();
            trimmed == "1" || trimmed.eq_ignore_ascii_case("true")
        })
        .unwrap_or(false)
}

fn extract_10d_material_texture_digests(bytes: &[u8]) -> Result<Vec<[u8; 32]>, String> {
    use qualia_core_db::container_10d::{
        decode_material_section_into, material_section_counts, mesh_section::parse_mesh_header,
        parse_section_table, Container10dHeader, MaterialRecord, SectionType, SubmeshRange,
    };
    let header = Container10dHeader::parse(bytes).map_err(|e| format!("10d header: {e}"))?;
    let descriptors = parse_section_table(bytes, &header)
        .map_err(|e| format!("10d section table: {e}"))?;
    let Some(mat_desc) = descriptors
        .iter()
        .find(|d| d.typ() == Some(SectionType::Materials))
    else {
        return Ok(Vec::new());
    };
    let Some(mesh_desc) = descriptors
        .iter()
        .find(|d| d.typ() == Some(SectionType::QuantizedMesh))
    else {
        return Err("10d MAT4 section present without QuantizedMesh section".into());
    };
    let m_start = mesh_desc.byte_offset as usize;
    let m_end = m_start
        .checked_add(mesh_desc.byte_length as usize)
        .filter(|&e| e <= bytes.len())
        .ok_or("10d QuantizedMesh section out of bounds")?;
    let (mesh_hdr, _) = parse_mesh_header(&bytes[m_start..m_end])
        .map_err(|e| format!("10d mesh header: {e:?}"))?;
    let index_count = mesh_hdr
        .triangle_count
        .checked_mul(3)
        .ok_or("10d index count overflow")?;
    let start = mat_desc.byte_offset as usize;
    let end = start
        .checked_add(mat_desc.byte_length as usize)
        .filter(|&e| e <= bytes.len())
        .ok_or("10d MAT4 section out of bounds")?;
    let slice = &bytes[start..end];
    let (mat_count, range_count) =
        material_section_counts(slice).map_err(|e| format!("10d MAT4 counts: {e:?}"))?;
    if mat_count == 0 {
        return Ok(Vec::new());
    }
    let mut materials = vec![MaterialRecord::legacy_default(); mat_count];
    let mut ranges = vec![
        SubmeshRange {
            first_index: 0,
            index_count: 0,
            material_id: 0,
            semantic_id: 0,
        };
        range_count
    ];
    decode_material_section_into(slice, index_count, &mut materials, &mut ranges)
        .map_err(|e| format!("10d MAT4 decode: {e:?}"))?;
    let mut digests = std::collections::BTreeSet::new();
    for m in &materials {
        for hash in [
            m.base_color_texture,
            m.normal_texture,
            m.metallic_roughness_texture,
            m.occlusion_texture,
            m.emissive_texture,
            m.stylized_ramp_texture,
        ] {
            if hash != [0u8; 32] {
                digests.insert(hash);
            }
        }
    }
    Ok(digests.into_iter().collect())
}

#[derive(Debug)]
enum SiblingHmcMatch {
    ExactAsset {
        hmc_path: PathBuf,
        hmc_bytes: Vec<u8>,
        asset_key: String,
    },
    TexturesOnly {
        hmc_path: PathBuf,
        hmc_bytes: Vec<u8>,
        matched_digests: Vec<[u8; 32]>,
    },
}

fn collect_candidate_hmc_paths(asset_path: &Path) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut push_if_ordinary_hmc = |path: PathBuf| {
        if path.extension().and_then(|e| e.to_str()) != Some("hmc") {
            return;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            return;
        };
        if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > MAX_ASSET_BYTES as u64 {
            return;
        }
        let canon = path.canonicalize().unwrap_or_else(|_| path.clone());
        if seen.insert(canon.clone()) {
            candidates.push(canon);
        }
    };

    // Priority 1: exact stem sibling (path/to/foo.hmc for path/to/foo.10d).
    push_if_ordinary_hmc(asset_path.with_extension("hmc"));

    // Priority 2: any other .hmc in the same directory, sorted deterministically.
    if let Some(dir) = asset_path.parent() {
        if let Ok(entries) = fs::read_dir(dir) {
            let mut paths: Vec<PathBuf> = entries
                .filter_map(|e| e.ok().map(|entry| entry.path()))
                .collect();
            paths.sort();
            for p in paths {
                push_if_ordinary_hmc(p);
            }
        }
        // Priority 3: parent directory (handles e.g. outputs/lods/lod0.10d next to ../bundle.hmc).
        if let Some(parent_dir) = dir.parent() {
            if let Ok(entries) = fs::read_dir(parent_dir) {
                let mut paths: Vec<PathBuf> = entries
                    .filter_map(|e| e.ok().map(|entry| entry.path()))
                    .collect();
                paths.sort();
                for p in paths {
                    push_if_ordinary_hmc(p);
                }
            }
        }
    }
    candidates
}

fn discover_sibling_hmc(
    asset_path: &Path,
    asset_bytes: &[u8],
    required_digests: &[[u8; 32]],
) -> Option<SiblingHmcMatch> {
    let candidates = collect_candidate_hmc_paths(asset_path);
    let target_name = asset_path.file_name().and_then(|n| n.to_str());
    let mut parsed_candidates = Vec::new();
    for hmc_path in candidates {
        let Ok(hmc_bytes) = read_asset(&hmc_path) else {
            continue;
        };
        if qualia_core_db::bundle::BundleReader::parse(&hmc_bytes).is_ok() {
            parsed_candidates.push((hmc_path, hmc_bytes));
        }
    }

    // Pass 1: exact .10d entry match (preferring one that also resolves every MAT4 texture digest).
    let mut fallback_exact: Option<(PathBuf, Vec<u8>, String)> = None;
    for (hmc_path, hmc_bytes) in &parsed_candidates {
        let Ok(bundle) = qualia_core_db::bundle::BundleReader::parse(hmc_bytes) else {
            continue;
        };
        let mut matching_keys: Vec<String> = bundle
            .entries()
            .iter()
            .filter(|e| e.kind == "10d" && bundle.verify_entry(&e.key) && bundle.get(&e.key) == Some(asset_bytes))
            .map(|e| e.key.clone())
            .collect();
        if matching_keys.is_empty() {
            continue;
        }
        matching_keys.sort();
        let chosen_key = target_name
            .and_then(|name| {
                matching_keys
                    .iter()
                    .find(|k| Path::new(k).file_name().and_then(|n| n.to_str()) == Some(name))
                    .cloned()
            })
            .unwrap_or_else(|| matching_keys[0].clone());
        let resolves_all = required_digests.iter().all(|d| {
            qualia_core_db::render::asset_package::resolve_hmc_texture_resource(&bundle, d).is_ok()
        });
        if resolves_all {
            return Some(SiblingHmcMatch::ExactAsset {
                hmc_path: hmc_path.clone(),
                hmc_bytes: hmc_bytes.clone(),
                asset_key: chosen_key,
            });
        }
        if fallback_exact.is_none() {
            fallback_exact = Some((hmc_path.clone(), hmc_bytes.clone(), chosen_key));
        }
    }

    // Pass 2: digest-only match against textures/sha256/* inside any sibling .hmc.
    if !required_digests.is_empty() {
        for (hmc_path, hmc_bytes) in &parsed_candidates {
            let Ok(bundle) = qualia_core_db::bundle::BundleReader::parse(hmc_bytes) else {
                continue;
            };
            let resolves_all = required_digests.iter().all(|d| {
                qualia_core_db::render::asset_package::resolve_hmc_texture_resource(&bundle, d)
                    .is_ok()
            });
            if resolves_all {
                return Some(SiblingHmcMatch::TexturesOnly {
                    hmc_path: hmc_path.clone(),
                    hmc_bytes: hmc_bytes.clone(),
                    matched_digests: required_digests.to_vec(),
                });
            }
        }
    }

    fallback_exact.map(|(hmc_path, hmc_bytes, asset_key)| SiblingHmcMatch::ExactAsset {
        hmc_path,
        hmc_bytes,
        asset_key,
    })
}

fn build_ephemeral_texture_hmc(
    asset_bytes: &[u8],
    source_hmc_bytes: &[u8],
    digests: &[[u8; 32]],
) -> Result<Vec<u8>, String> {
    let source_bundle = qualia_core_db::bundle::BundleReader::parse(source_hmc_bytes)
        .map_err(|e| format!("sibling HMC: {e}"))?;
    let mut writer = qualia_core_db::bundle::BundleWriter::new().with_page_align_4096(true);
    writer
        .add_file("outputs/asset.10d", "10d", asset_bytes.to_vec(), None)
        .map_err(|e| e.to_string())?;
    for digest in digests {
        let tex = qualia_core_db::render::asset_package::resolve_hmc_texture_resource(
            &source_bundle,
            digest,
        )
        .map_err(|e| format!("sibling HMC texture resolve: {e}"))?;
        let key = qualia_core_db::render::asset_package::texture_hmc_key(digest);
        writer
            .add_file(key, tex.mime_type, tex.bytes.to_vec(), None)
            .map_err(|e| e.to_string())?;
    }
    writer.build().map_err(|e| e.to_string())
}

fn check_no_sibling_hmc_policy(
    asset_path: &Path,
    required_digests: &[[u8; 32]],
    strict_no_fallback: bool,
) -> Result<serde_json::Value, String> {
    if !required_digests.is_empty() {
        let unresolved: Vec<String> = required_digests.iter().map(|d| hex(d)).collect();
        if strict_no_fallback {
            return Err(format!(
                "ETALON_STRICT_NO_FALLBACK=1: {} references {} unresolved MAT4 texture digest(s) with no matching sibling .hmc: [{}]",
                asset_path.display(),
                unresolved.len(),
                unresolved.join(", ")
            ));
        }
        eprintln!(
            "Warning: no sibling .hmc resolved {} MAT4 texture digest(s) for {}; renderer fallback textures may be used",
            unresolved.len(),
            asset_path.display()
        );
        return Ok(json!({
            "status": "no sibling HMC found; renderer fallback textures may be used",
            "auto_discovered": false,
            "requested": unresolved.len(),
            "resident": 0,
            "unresolved_digests": unresolved,
        }));
    }
    println!(
        "No external MAT4 textures referenced by {}; no sibling HMC texture load required",
        asset_path.display()
    );
    Ok(json!({
        "status": "no external MAT4 textures referenced",
        "auto_discovered": false,
        "requested": 0,
        "resident": 0,
    }))
}

fn resolve_preview_textures(
    renderer: &mut VolumetricRenderer,
    asset_path: &Path,
    bytes: &[u8],
    explicit_hmc: Option<(&str, &str)>,
    strict_no_fallback: bool,
) -> Result<serde_json::Value, String> {
    if let Some((hmc_path, asset_key)) = explicit_hmc {
        let receipt = load_shot_textures(renderer, bytes, hmc_path, asset_key)?;
        println!(
            "Resolved {} resident texture(s) from explicit HMC {} (asset key: {})",
            receipt["resident"], hmc_path, asset_key
        );
        return Ok(receipt);
    }

    let required_digests = extract_10d_material_texture_digests(bytes)?;
    match discover_sibling_hmc(asset_path, bytes, &required_digests) {
        Some(SiblingHmcMatch::ExactAsset {
            hmc_path,
            hmc_bytes,
            asset_key,
        }) => {
            let receipt = load_hmc_bytes_textures(
                renderer,
                bytes,
                &hmc_path,
                &hmc_bytes,
                &asset_key,
                true,
            )?;
            println!(
                "Auto-loaded {} resident texture(s) from sibling HMC {} (asset key: {})",
                receipt["resident"],
                hmc_path.display(),
                asset_key
            );
            Ok(receipt)
        }
        Some(SiblingHmcMatch::TexturesOnly {
            hmc_path,
            hmc_bytes,
            matched_digests,
        }) => {
            let ephemeral = build_ephemeral_texture_hmc(bytes, &hmc_bytes, &matched_digests)?;
            let mut receipt = load_hmc_bytes_textures(
                renderer,
                bytes,
                &hmc_path,
                &ephemeral,
                "outputs/asset.10d",
                true,
            )?;
            if let Some(obj) = receipt.as_object_mut() {
                obj.insert(
                    "hmc_sha256".into(),
                    json!(hex(&Sha256::digest(&hmc_bytes))),
                );
                obj.insert("match_mode".into(), json!("digest_sibling"));
            }
            println!(
                "Auto-loaded {} resident texture(s) by MAT4 digest from sibling HMC {}",
                receipt["resident"],
                hmc_path.display()
            );
            Ok(receipt)
        }
        None => check_no_sibling_hmc_policy(asset_path, &required_digests, strict_no_fallback),
    }
}

fn load_shot_textures(renderer: &mut VolumetricRenderer, bytes: &[u8], hmc_path: &str, asset_key: &str) -> Result<serde_json::Value, String> {
    let hmc = read_asset(Path::new(hmc_path))?;
    load_hmc_bytes_textures(renderer, bytes, Path::new(hmc_path), &hmc, asset_key, false)
}

fn load_hmc_bytes_textures(
    renderer: &mut VolumetricRenderer,
    bytes: &[u8],
    hmc_path: &Path,
    hmc: &[u8],
    asset_key: &str,
    auto_discovered: bool,
) -> Result<serde_json::Value, String> {
    use qualia_core_db::render::texture_stream_policy::TextureStreamBudget;
    let bundle = qualia_core_db::bundle::BundleReader::parse(hmc).map_err(|e| format!("HMC: {e}"))?;
    if !bundle.verify_entry(asset_key) || bundle.get(asset_key) != Some(bytes) {
        return Err("HMC asset key must resolve to the exact supplied .10d".into());
    }
    let (_, report) = renderer
        .load_hmc_asset_with_texture_budget(
            hmc,
            asset_key,
            TextureStreamBudget {
                max_resident_bytes: 64 * 1024 * 1024,
                max_upload_bytes: 64 * 1024 * 1024,
            },
        )
        .map_err(|e| format!("HMC texture loading: {e}"))?;
    if report.deferred_interpretations != 0
        || report.capability_refusals != 0
        || report.requested_interpretations != report.resident_interpretations
    {
        return Err("shot texture admission deferred or refused a material texture".into());
    }
    Ok(json!({
        "hmc_path": hmc_path,
        "hmc_sha256": hex(&Sha256::digest(hmc)),
        "asset_key": asset_key,
        "auto_discovered": auto_discovered,
        "requested": report.requested_interpretations,
        "resident": report.resident_interpretations,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_core_db::{
        bundle::BundleWriter,
        container_10d::{attach_material_section, MaterialRecord, SubmeshRange},
        render::{
            asset_package::texture_hmc_key,
            assets::Mesh,
            compile_10d::{compile_mesh_to_10d, upgrade_legacy_10d_to_holographic_v2},
        },
    };

    fn make_textured_10d(texture_bytes: &[u8]) -> (Vec<u8>, [u8; 32]) {
        let digest: [u8; 32] = Sha256::digest(texture_bytes).into();
        let mesh = Mesh {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            triangles: vec![[0, 1, 2]],
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 0.0],
        };
        let raw = compile_mesh_to_10d(&mesh).unwrap();
        let mut mat = MaterialRecord::legacy_default();
        mat.base_color_texture = digest;
        let range = SubmeshRange {
            first_index: 0,
            index_count: 3,
            material_id: mat.id,
            semantic_id: 1,
        };
        let with_mat = attach_material_section(&raw, &[mat], &[range], 3).unwrap();
        let sealed = upgrade_legacy_10d_to_holographic_v2(
            &with_mat,
            "urn:qualia:test:preview-sibling",
            1,
            [0.0, 1.0, 1.0, 0.5, 0.5, 0.0, 0.0, 1.0, 1.0, 0.5],
        )
        .unwrap();
        (sealed, digest)
    }

    #[test]
    fn preview_auto_discovers_sibling_hmc_by_exact_entry_and_digest_and_enforces_strict_mode() {
        let tex_bytes = b"\x89PNG\r\n\x1a\nsynthetic-sibling-payload".to_vec();
        let (ten_d, digest) = make_textured_10d(&tex_bytes);
        let required_digests = extract_10d_material_texture_digests(&ten_d).unwrap();
        assert_eq!(required_digests, vec![digest]);

        let tmp = std::env::temp_dir().join(format!(
            "synth-preview-sibling-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let asset_path = tmp.join("hero.10d");
        fs::write(&asset_path, &ten_d).unwrap();

        // 1. No sibling HMC yet -> strict mode fails closed, non-strict warns.
        assert!(discover_sibling_hmc(&asset_path, &ten_d, &required_digests).is_none());
        let strict_err = check_no_sibling_hmc_policy(&asset_path, &required_digests, true).unwrap_err();
        assert!(strict_err.contains("ETALON_STRICT_NO_FALLBACK=1"));
        let non_strict = check_no_sibling_hmc_policy(&asset_path, &required_digests, false).unwrap();
        assert_eq!(non_strict["resident"], 0);
        assert_eq!(non_strict["requested"], 1);

        // 2. Sibling HMC with textures/sha256/<digest> only (different .10d name / digest-only match).
        let mut tex_only_writer = BundleWriter::new();
        tex_only_writer
            .add_file(texture_hmc_key(&digest), "image/png", tex_bytes.clone(), None)
            .unwrap();
        let tex_only_hmc = tex_only_writer.build().unwrap();
        let sibling_other = tmp.join("bundle.hmc");
        fs::write(&sibling_other, &tex_only_hmc).unwrap();
        match discover_sibling_hmc(&asset_path, &ten_d, &required_digests) {
            Some(SiblingHmcMatch::TexturesOnly { matched_digests, .. }) => {
                assert_eq!(matched_digests, vec![digest]);
            }
            other => panic!("expected TexturesOnly sibling match, got {other:?}"),
        }

        // 3. Exact sibling foo.hmc containing outputs/hero.10d + texture takes priority.
        let mut exact_writer = BundleWriter::new();
        exact_writer
            .add_file("outputs/hero.10d", "10d", ten_d.clone(), None)
            .unwrap();
        exact_writer
            .add_file(texture_hmc_key(&digest), "image/png", tex_bytes, None)
            .unwrap();
        let exact_hmc = exact_writer.build().unwrap();
        let sibling_exact = tmp.join("hero.hmc");
        fs::write(&sibling_exact, &exact_hmc).unwrap();
        match discover_sibling_hmc(&asset_path, &ten_d, &required_digests) {
            Some(SiblingHmcMatch::ExactAsset {
                hmc_path,
                asset_key,
                ..
            }) => {
                assert_eq!(hmc_path, sibling_exact.canonicalize().unwrap());
                assert_eq!(asset_key, "outputs/hero.10d");
            }
            other => panic!("expected ExactAsset sibling match, got {other:?}"),
        }

        let _ = fs::remove_dir_all(&tmp);
    }
}

