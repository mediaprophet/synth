// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use super::audience_spec::AudienceProfileSpec;
use super::engine_single::{AudienceAdaptationEngine, MultiAudienceVariantTreeReport};
use super::profile::{audience_preset_canonical_name, parse_audience_preset_kind};
use super::proportionality::write_pretty_json;
use crate::story::ingest_and_audience::CausalConceptDagDocument;
use crate::story::project::load_project_config;

impl AudienceAdaptationEngine {
    pub fn compile_multi_audience_variant_tree(
        &self,
        project_root: &Path,
        dag: &CausalConceptDagDocument,
        profiles: &[AudienceProfileSpec],
    ) -> Result<MultiAudienceVariantTreeReport, String> {
        if profiles.is_empty() {
            return Err("compile_multi_audience_variant_tree requires at least one AudienceProfileSpec".to_string());
        }
        let maybe_cfg = load_project_config(project_root).ok();
        let project_did = maybe_cfg
            .as_ref()
            .map(|c| c.project_did.clone())
            .unwrap_or_else(|| dag.project_did.clone());
        let project_slug = maybe_cfg
            .as_ref()
            .map(|c| c.slug.clone())
            .unwrap_or_else(|| {
                dag.project_did
                    .rsplit(':')
                    .next()
                    .unwrap_or("story")
                    .to_string()
            });
        let project_title = maybe_cfg
            .as_ref()
            .map(|c| c.title.clone())
            .unwrap_or_else(|| format!("Webizen Synth Story ({project_slug})"));
        let fps = maybe_cfg.as_ref().map(|c| c.default_fps).unwrap_or(24);

        let mut slug_counts: BTreeMap<String, usize> = BTreeMap::new();
        for p in profiles {
            *slug_counts.entry(p.preset_slug.clone()).or_insert(0) += 1;
        }

        let variants_root = project_root.join("variants");
        fs::create_dir_all(&variants_root).map_err(|e| {
            format!(
                "create variants root `{}` failed: {e}",
                variants_root.display()
            )
        })?;

        let mut used_dir_names = BTreeSet::new();
        let mut variants = Vec::with_capacity(profiles.len());
        for profile in profiles {
            let count = slug_counts
                .get(&profile.preset_slug)
                .copied()
                .unwrap_or(1);
            let dir_name = if count == 1 {
                profile.preset_slug.clone()
            } else {
                format!("{}_{}", profile.preset_slug, profile.locale.dir_slug())
            };
            if !used_dir_names.insert(dir_name.clone()) {
                return Err(format!(
                    "duplicate variant directory name `{dir_name}` in compile_multi_audience_variant_tree"
                ));
            }
            let variant_dir = variants_root.join(&dir_name);
            let compiled = self.compile_single_variant(
                &project_did,
                &project_title,
                &project_slug,
                fps,
                dag,
                profile,
                &dir_name,
                &variant_dir,
            )?;
            variants.push(compiled);
        }

        let dag_json = serde_json::to_vec(dag).map_err(|e| e.to_string())?;
        let source_dag_blake3 = blake3::hash(&dag_json).to_hex().to_string();
        let all_shacl = variants.iter().all(|v| v.shacl_proportionality_admitted);
        let all_mandatory = variants.iter().all(|v| {
            v.analogy_mapping.preserves_mandatory_causal_edges
                && v.mandatory_causal_claim_ids
                    .iter()
                    .all(|m| v.retained_claim_ids.contains(m))
        });
        if !all_shacl || !all_mandatory {
            return Err("multi-audience variant tree failed SHACL or mandatory causal check".to_string());
        }

        let tree_manifest_path = variants_root.join("variant_tree_manifest.json");
        let summary_entries: Vec<Value> = variants
            .iter()
            .map(|v| {
                json!({
                    "variant_dir_name": v.variant_dir_name,
                    "variant_dir": v.variant_dir.to_string_lossy(),
                    "preset": audience_preset_canonical_name(v.profile.preset),
                    "locale_bcp47": v.profile.locale.bcp47_tag,
                    "script_direction": v.profile.locale.script_direction.as_str(),
                    "retained_claim_count": v.retained_claim_ids.len(),
                    "mandatory_causal_claim_ids": v.mandatory_causal_claim_ids,
                    "shacl_quant_permille": v.shacl_quant_permille,
                    "preserves_mandatory_causal_edges": v.analogy_mapping.preserves_mandatory_causal_edges,
                    "active_vec_shaders": v.visual_encoding_plan.active_vec_shaders,
                    "wcag_aaa_min_contrast_ratio": v.visual_encoding_plan.min_contrast_ratio,
                    "variant_q42_blake3": v.variant_q42_blake3,
                    "variant_q42_quins": v.variant_q42_quins,
                    "sanctuary_local_execution_only": v.sanctuary_local_execution_only,
                    "captions_ttml": v.files.captions_ttml.to_string_lossy(),
                    "captions_vtt": v.files.captions_vtt.to_string_lossy(),
                    "audio_description_json": v.files.audio_description_json.to_string_lossy(),
                    "sign_language_slot10d_json": v.files.sign_language_slot10d_json.to_string_lossy(),
                    "guardianship_binding_json": v.files.guardianship_binding_json.to_string_lossy(),
                })
            })
            .collect();

        let tree_manifest = json!({
            "schema": "synth.story-variant-tree-manifest/v1",
            "project_did": project_did,
            "source_dag_blake3": source_dag_blake3,
            "variant_count": variants.len(),
            "all_variants_shacl_admitted": all_shacl,
            "all_mandatory_causal_nodes_preserved": all_mandatory,
            "variants": summary_entries,
        });
        write_pretty_json(&tree_manifest_path, &tree_manifest)?;

        Ok(MultiAudienceVariantTreeReport {
            schema: "synth.story-variant-tree-manifest/v1".to_string(),
            project_did,
            source_dag_blake3,
            variant_count: variants.len(),
            all_variants_shacl_admitted: all_shacl,
            all_mandatory_causal_nodes_preserved: all_mandatory,
            tree_manifest_path,
            variants,
        })
    }
}

pub fn compile_multi_audience_variant_tree(
    project_root: &Path,
    dag: &CausalConceptDagDocument,
    profiles: &[AudienceProfileSpec],
) -> Result<MultiAudienceVariantTreeReport, String> {
    AudienceAdaptationEngine.compile_multi_audience_variant_tree(project_root, dag, profiles)
}

pub fn adapt_multi_audience_tree(args: &Value) -> Result<Value, String> {
    let dir_str = args
        .get("project_dir")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing `project_dir`".to_string())?;
    let root = Path::new(dir_str);
    let dag_raw = fs::read_to_string(root.join("sources/concept_dag.json"))
        .map_err(|e| format!("read sources/concept_dag.json failed (run ingest first): {e}"))?;
    let dag: CausalConceptDagDocument = serde_json::from_str(&dag_raw)
        .map_err(|e| format!("parse concept_dag.json failed: {e}"))?;

    let default_locale = args
        .get("locale")
        .and_then(Value::as_str)
        .unwrap_or("en-AU");

    let profiles: Vec<AudienceProfileSpec> = match args.get("profiles").and_then(Value::as_array) {
        Some(arr) if !arr.is_empty() => arr
            .iter()
            .map(|item| {
                if let Some(name) = item.as_str() {
                    let preset = parse_audience_preset_kind(name)?;
                    AudienceProfileSpec::from_preset(preset, default_locale)
                } else {
                    let preset_name = item
                        .get("preset")
                        .and_then(Value::as_str)
                        .ok_or_else(|| "profile entry missing `preset`".to_string())?;
                    let loc = item
                        .get("locale")
                        .and_then(Value::as_str)
                        .unwrap_or(default_locale);
                    let preset = parse_audience_preset_kind(preset_name)?;
                    let mut spec = AudienceProfileSpec::from_preset(preset, loc)?;
                    if let Some(wpm) = item.get("pacing_wpm").and_then(Value::as_u64) {
                        spec.pacing_wpm = wpm as u16;
                    }
                    if let Some(hz) = item.get("max_flash_hz").and_then(Value::as_f64) {
                        spec.max_flash_hz = hz;
                        spec.guardianship.max_flash_hz = hz;
                    }
                    Ok(spec)
                }
            })
            .collect::<Result<Vec<_>, String>>()?,
        _ => AudienceProfileSpec::canonical_presets(default_locale)?,
    };

    let report = compile_multi_audience_variant_tree(root, &dag, &profiles)?;
    serde_json::to_value(&report).map_err(|e| e.to_string())
}
