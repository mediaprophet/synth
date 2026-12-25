// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};
use webizen_render::VolumetricRenderer;

use super::{hex, read_asset, MAX_ASSET_BYTES};

pub(super) fn strict_no_fallback_enabled() -> bool {
    std::env::var("ETALON_STRICT_NO_FALLBACK")
        .ok()
        .map(|v| {
            let trimmed = v.trim();
            trimmed == "1" || trimmed.eq_ignore_ascii_case("true")
        })
        .unwrap_or(false)
}

pub(super) fn extract_10d_material_texture_digests(bytes: &[u8]) -> Result<Vec<[u8; 32]>, String> {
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
pub(super) enum SiblingHmcMatch {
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

pub(super) fn discover_sibling_hmc(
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

pub(super) fn check_no_sibling_hmc_policy(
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

pub(super) fn resolve_preview_textures(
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

fn load_shot_textures(
    renderer: &mut VolumetricRenderer,
    bytes: &[u8],
    hmc_path: &str,
    asset_key: &str,
) -> Result<serde_json::Value, String> {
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
