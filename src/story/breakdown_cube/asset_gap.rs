// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::types::{
    AssetCategory, AssetExtension, BootstrapPipeline, BreakdownScheduleCube,
    MissingAssetBootstrapDescriptor, MissingAssetGapReport,
};

fn classify_asset_category(asset_ref: &str, ext: AssetExtension) -> AssetCategory {
    let lower = asset_ref.to_ascii_lowercase();
    match ext {
        AssetExtension::Qac => AssetCategory::AudioStem,
        AssetExtension::Hmc => AssetCategory::SceneBundle,
        AssetExtension::TenD => {
            if lower.contains("character") || lower.contains("actor") || lower.contains("rig") {
                AssetCategory::CharacterRig
            } else if lower.contains("location") || lower.contains("stage") || lower.contains("set") {
                AssetCategory::LocationStage
            } else if lower.contains("wardrobe") || lower.contains("garment") {
                AssetCategory::WardrobeGarment
            } else if lower.contains("vfx") || lower.contains("sim") || lower.contains("cache") {
                AssetCategory::VfxCache
            } else {
                AssetCategory::HeroProp
            }
        }
    }
}

fn recommend_bootstrap_pipeline(
    category: AssetCategory,
    ext: AssetExtension,
) -> (BootstrapPipeline, String) {
    match ext {
        AssetExtension::Qac => (
            BootstrapPipeline::LocalQacAudioSynthesis,
            "synth story previs --synthesize-scratch-qac".to_string(),
        ),
        AssetExtension::Hmc => (
            BootstrapPipeline::HmcSceneBundleAssembly,
            "synth story assemble --outputs hmc".to_string(),
        ),
        AssetExtension::TenD => match category {
            AssetCategory::CharacterRig => (
                BootstrapPipeline::ColabDomain3dMasterWave,
                "synth colab burst --wave domain_3d_master_wave --rig unirig".to_string(),
            ),
            AssetCategory::LocationStage => (
                BootstrapPipeline::ProceduralHypermediaMorphism,
                "synth produce --morphism terrain_chronotope_stage_10d".to_string(),
            ),
            AssetCategory::WardrobeGarment => (
                BootstrapPipeline::ProceduralHypermediaMorphism,
                "synth produce --morphism drape_2d_sewing_patterns_and_garment_seams".to_string(),
            ),
            AssetCategory::VfxCache => (
                BootstrapPipeline::ProceduralHypermediaMorphism,
                "synth produce --morphism compile_vfx_field_cache_10d".to_string(),
            ),
            AssetCategory::HeroProp => (
                BootstrapPipeline::LocalQualiaHnswLookup,
                "synth find --hnsw-10d --fallback colab:domain_3d_master_wave".to_string(),
            ),
            AssetCategory::AudioStem | AssetCategory::SceneBundle => (
                BootstrapPipeline::LocalQualiaHnswLookup,
                "synth find --hnsw-10d".to_string(),
            ),
        },
    }
}

fn resolve_asset_candidate(project_root: &Path, assets_dir: &Path, asset_ref: &str) -> PathBuf {
    let p = Path::new(asset_ref);
    if p.is_absolute() {
        p.to_path_buf()
    } else if asset_ref.starts_with("assets/") {
        project_root.join(asset_ref)
    } else {
        assets_dir.join(asset_ref)
    }
}

fn collect_supported_assets_recursive(
    project_root: &Path,
    dir: &Path,
    out: &mut BTreeSet<String>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            collect_supported_assets_recursive(project_root, &path, out);
        } else if path.is_file() {
            let path_str = path.to_string_lossy();
            if AssetExtension::from_path(&path_str).is_some() {
                if let Ok(rel) = path.strip_prefix(project_root) {
                    out.insert(rel.to_string_lossy().replace('\\', "/"));
                } else {
                    out.insert(path_str.replace('\\', "/"));
                }
            }
        }
    }
}

impl BreakdownScheduleCube {
    /// Scan `project_root/assets/` for all referenced `.10d`, `.hmc`, and `.qac` assets,
    /// returning a `MissingAssetGapReport` with actionable bootstrap descriptors.
    pub fn scan_missing_assets(&self, project_root: &Path) -> MissingAssetGapReport {
        let assets_dir = project_root.join("assets");
        let mut existing_files = BTreeSet::new();
        collect_supported_assets_recursive(project_root, &assets_dir, &mut existing_files);

        // Map each referenced asset -> list of scene_ids referencing it
        let mut ref_to_scenes: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for sc in &self.scenes {
            for asset_ref in &sc.referenced_assets {
                if AssetExtension::from_path(asset_ref).is_some() {
                    let norm = asset_ref.replace('\\', "/");
                    ref_to_scenes
                        .entry(norm)
                        .or_default()
                        .push(sc.scene_id.clone());
                }
            }
        }

        let total_referenced = ref_to_scenes.len();
        let mut missing_assets = Vec::new();
        let mut present_count = 0usize;

        for (asset_ref, scene_ids) in ref_to_scenes {
            let candidate_path = resolve_asset_candidate(project_root, &assets_dir, &asset_ref);
            let exists = candidate_path.is_file() || existing_files.contains(&asset_ref);
            if exists {
                present_count += 1;
                continue;
            }

            let Some(ext) = AssetExtension::from_path(&asset_ref) else {
                continue;
            };
            let category = classify_asset_category(&asset_ref, ext);
            let (pipeline, base_cmd) = recommend_bootstrap_pipeline(category, ext);

            let mut hasher = blake3::Hasher::new();
            hasher.update(self.project_id.as_bytes());
            hasher.update(b"|");
            hasher.update(asset_ref.as_bytes());
            hasher.update(b"|");
            for sid in &scene_ids {
                hasher.update(sid.as_bytes());
                hasher.update(b",");
            }
            let digest = hasher.finalize().to_hex().to_string();

            missing_assets.push(MissingAssetBootstrapDescriptor {
                asset_ref: asset_ref.clone(),
                extension: ext,
                category,
                referenced_by_scenes: scene_ids,
                recommended_pipeline: pipeline,
                suggested_command: format!("{base_cmd} --output \"{asset_ref}\""),
                recipe_digest_blake3: digest,
            });
        }

        let missing_count = missing_assets.len();
        MissingAssetGapReport {
            schema: "synth.missing-asset-gap-report/v1".to_string(),
            scanned_assets_dir: assets_dir.to_string_lossy().to_string(),
            existing_assets: existing_files.into_iter().collect(),
            total_referenced_assets: total_referenced,
            present_count,
            missing_count,
            is_ready_for_render: missing_count == 0,
            missing_assets,
        }
    }
}
