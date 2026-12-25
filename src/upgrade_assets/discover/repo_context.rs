// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::fs;
use std::path::Path;

use sha2::{Digest, Sha256};

use super::{collect_sorted_files, is_excluded_path, is_lod_10d_rel_path};

/// Infer `(org_hint, repo_slug)` from a repository `root` directory and optional `rel_path`,
/// consulting `plenum-manifest.json` / `manifest.q42.yaml` when present.
pub fn infer_repo_org_and_slug(root: &Path, rel_path: Option<&str>) -> (Option<String>, String) {
    let mut org_hint = root
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| {
            matches!(
                s.as_str(),
                "intenteco"
                    | "eco-intent"
                    | "qualia-poiesis"
                    | "poiesis"
                    | "humancentrichealth"
                    | "webcivics"
            )
        });
    let mut slug = root
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("asset")
        .to_string();

    if let Ok(plenum) = fs::read_to_string(root.join("plenum-manifest.json")) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&plenum) {
            if let Some(s) = val.get("slug").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                slug = s.to_string();
            }
            if org_hint.is_none() {
                if let Some(sr) = val.get("source_repo").and_then(|v| v.as_str()) {
                    org_hint = Some(sr.to_ascii_lowercase());
                } else if let Some(id) = val.get("@id").and_then(|v| v.as_str()) {
                    let id_l = id.to_ascii_lowercase();
                    if id_l.contains("humancentrichealth") {
                        org_hint = Some("humancentrichealth".into());
                    } else if id_l.contains("poiesis") {
                        org_hint = Some("qualia-poiesis".into());
                    } else if id_l.contains("ecopunk") || id_l.contains("intenteco") {
                        org_hint = Some("intenteco".into());
                    }
                }
            }
        }
    }

    if matches!(slug.as_str(), "repo" | "dist" | "." | "") {
        if let Some(rel) = rel_path {
            let fname = rel.rsplit('/').next().unwrap_or(rel);
            let stem = fname
                .strip_suffix(".m64")
                .or_else(|| fname.strip_suffix(".e64"))
                .or_else(|| fname.strip_suffix(".hmc"))
                .or_else(|| fname.strip_suffix(".10d"))
                .unwrap_or(fname);
            for suf in [
                "-strata",
                "-holo",
                "-tissue",
                "-shell",
                "-geodetic",
                "-pbr",
                "-aboveground-lod1",
                "-lod0",
                "-lod1",
                "-lod2",
            ] {
                if let Some(s) = stem.strip_suffix(suf) {
                    if !s.is_empty() {
                        slug = s.to_string();
                        break;
                    }
                }
            }
            if matches!(slug.as_str(), "repo" | "dist" | "." | "") && !stem.is_empty() {
                slug = stem.to_string();
            }
        }
    }
    (org_hint, slug)
}

/// Scan non-LOD `.10d` files (and `dist/textures/{bark,foliage}-*.png` if present) under `root`
/// to collect sibling donor flora bark/foliage texture SHA-256 digests (`WP-03`, `WP-11`, `WP-49`).
pub fn find_repo_donor_flora_textures(
    root: &Path,
) -> Option<asset_production_vibe::flora_lod_textures::FloraPbrTextureDigests> {
    use asset_production_vibe::flora_lod_textures::{
        extract_flora_textures_from_10d, FloraPbrTextureDigests,
    };
    let mut files = Vec::new();
    let _ = collect_sorted_files(root, &mut files);
    let mut combined = FloraPbrTextureDigests::default();

    for path in &files {
        let Ok(rel_os) = path.strip_prefix(root) else { continue; };
        let rel = rel_os.to_string_lossy().replace('\\', "/");
        if is_excluded_path(&rel, &[]) {
            continue;
        }
        let lower = rel.to_ascii_lowercase();
        if lower.ends_with(".10d") && !is_lod_10d_rel_path(&rel) {
            if let Ok(bytes) = fs::read(path) {
                if let Some(d) = extract_flora_textures_from_10d(&bytes) {
                    combined.merge_missing_from(&d);
                }
            }
        } else if lower.ends_with(".png") {
            let fname = lower.rsplit('/').next().unwrap_or("");
            let slot = match fname {
                "bark-albedo.png" => Some(0),
                "bark-normal.png" => Some(1),
                "bark-orm.png" => Some(2),
                "foliage-albedo.png" => Some(3),
                "foliage-normal.png" => Some(4),
                "foliage-orm.png" => Some(5),
                _ => None,
            };
            if let Some(slot_idx) = slot {
                if let Ok(bytes) = fs::read(path) {
                    let digest: [u8; 32] = Sha256::digest(&bytes).into();
                    match slot_idx {
                        0 if combined.bark_albedo == [0; 32] => combined.bark_albedo = digest,
                        1 if combined.bark_normal == [0; 32] => combined.bark_normal = digest,
                        2 if combined.bark_orm == [0; 32] => combined.bark_orm = digest,
                        3 if combined.foliage_albedo == [0; 32] => combined.foliage_albedo = digest,
                        4 if combined.foliage_normal == [0; 32] => combined.foliage_normal = digest,
                        5 if combined.foliage_orm == [0; 32] => combined.foliage_orm = digest,
                        _ => {}
                    }
                }
            }
        }
    }
    combined.has_any().then_some(combined)
}

/// Extract primary non-LOD `.10d` mesh AABB bounds `[min, max]` from `root` for `.m64` regeneration.
pub fn find_repo_primary_aabb(root: &Path) -> ([f32; 3], [f32; 3]) {
    let mut files = Vec::new();
    let _ = collect_sorted_files(root, &mut files);
    for path in &files {
        let Ok(rel_os) = path.strip_prefix(root) else { continue; };
        let rel = rel_os.to_string_lossy().replace('\\', "/");
        if rel.to_ascii_lowercase().ends_with(".10d")
            && !is_lod_10d_rel_path(&rel)
            && !is_excluded_path(&rel, &[])
        {
            if let Ok(bytes) = fs::read(path) {
                if let Ok(m) = qualia_core_db::render::compile_10d::decode_10d_mesh(&bytes) {
                    return (m.min, m.max);
                }
            }
        }
    }
    ([-0.6, 0.0, -0.6], [0.6, 2.0, 0.6])
}
