// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use crate::providers::BurstShotSpec;
use etalon_render::studio_story::studio_previs::decode_openexr2_header_channels;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedShotFrameRecord {
    pub path: PathBuf,
    pub blake3_hex: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedShotManifest {
    pub schema: String,
    pub shot_id: String,
    pub shot_recipe_blake3: String,
    pub frames: Vec<CachedShotFrameRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CachedShotHit {
    pub cache_path: PathBuf,
    pub frame_paths: Vec<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct Blake3ShotCache {
    renders_dir: PathBuf,
}

impl Blake3ShotCache {
    pub fn new(renders_dir: impl Into<PathBuf>) -> Self {
        Self {
            renders_dir: renders_dir.into(),
        }
    }

    fn validate_recipe_key(key: &str) -> Result<&str, String> {
        let trimmed = key.trim();
        if trimmed.is_empty()
            || trimmed.len() > 128
            || !trimmed
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err("Invalid shot_recipe_blake3 cache key".to_string());
        }
        Ok(trimmed)
    }

    fn index_file_path(&self, recipe_key: &str) -> PathBuf {
        self.renders_dir
            .join(".blake3_cache")
            .join(format!("{recipe_key}.json"))
    }

    pub fn lookup(&self, shot: &BurstShotSpec) -> Result<Option<CachedShotHit>, String> {
        let recipe = Self::validate_recipe_key(&shot.shot_recipe_blake3)?;

        // 1. Check `.blake3_cache/<recipe>.json` manifest
        let index_path = self.index_file_path(recipe);
        if index_path.is_file() {
            let raw = fs::read(&index_path).map_err(|e| e.to_string())?;
            let manifest: CachedShotManifest = serde_json::from_slice(&raw)
                .map_err(|e| format!("Corrupt Blake3ShotCache manifest: {e}"))?;
            if manifest.shot_recipe_blake3 == recipe && !manifest.frames.is_empty() {
                let mut frame_paths = Vec::with_capacity(manifest.frames.len());
                let mut all_valid = true;
                for frame in &manifest.frames {
                    if !frame.path.is_file() {
                        all_valid = false;
                        break;
                    }
                    let bytes = fs::read(&frame.path).map_err(|e| e.to_string())?;
                    let actual_b3 = blake3::hash(&bytes).to_hex().to_string();
                    if actual_b3 != frame.blake3_hex
                        || decode_openexr2_header_channels(&bytes).is_err()
                    {
                        all_valid = false;
                        break;
                    }
                    frame_paths.push(frame.path.clone());
                }
                if all_valid {
                    let cache_path = frame_paths[0].clone();
                    return Ok(Some(CachedShotHit {
                        cache_path,
                        frame_paths,
                    }));
                }
            }
        }

        // 2. Check direct recipe-addressed OpenEXR file layouts under `renders/`
        let direct_candidates = [
            self.renders_dir.join(format!("{recipe}.exr")),
            self.renders_dir.join(recipe).join("frame_000.exr"),
            self.renders_dir
                .join("by_recipe")
                .join(recipe)
                .join("frame_000.exr"),
        ];
        for cand in direct_candidates {
            if cand.is_file() {
                let bytes = fs::read(&cand).map_err(|e| e.to_string())?;
                if decode_openexr2_header_channels(&bytes).is_ok() {
                    return Ok(Some(CachedShotHit {
                        cache_path: cand.clone(),
                        frame_paths: vec![cand],
                    }));
                }
            }
        }

        Ok(None)
    }

    pub fn record_promoted(
        &self,
        shot: &BurstShotSpec,
        frame_paths: &[PathBuf],
    ) -> Result<PathBuf, String> {
        let recipe = Self::validate_recipe_key(&shot.shot_recipe_blake3)?;
        if frame_paths.is_empty() {
            return Err("Cannot cache empty promoted frame list".to_string());
        }
        let mut records = Vec::with_capacity(frame_paths.len());
        for p in frame_paths {
            let bytes = fs::read(p).map_err(|e| e.to_string())?;
            let (width, height, _) = decode_openexr2_header_channels(&bytes)?;
            records.push(CachedShotFrameRecord {
                path: p.clone(),
                blake3_hex: blake3::hash(&bytes).to_hex().to_string(),
                width,
                height,
            });
        }
        let manifest = CachedShotManifest {
            schema: "synth.blake3-shot-cache/v1".to_string(),
            shot_id: shot.shot_id.clone(),
            shot_recipe_blake3: recipe.to_string(),
            frames: records,
        };
        let index_path = self.index_file_path(recipe);
        if let Some(parent) = index_path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let encoded = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
        let tmp = index_path.with_extension("json.tmp");
        fs::write(&tmp, &encoded).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &index_path).map_err(|e| e.to_string())?;
        Ok(index_path)
    }
}
