// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::story_bible::{
    audit_story_bible_zero_heap, compile_concept_dag_to_q42_volume, verify_story_q42_volume,
    AudienceProportionalityClaim, ConceptDagCompilerNode, StoryBibleViolation,
    StoryProjectAuditInput, StoryViolationCode, FLICKS_PER_SECOND, MAX_CONCEPT_DAG_NODES,
};
use qualia_core_db::{q_hash, NQuin};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

use super::accessibility::{build_accessibility_companion_bundle, AccessibilityCompanionBundle};
use super::analogy_mapper::build_analogy_mapping;
use super::analogy_types::AnalogyMapping;
use super::audience_spec::AudienceProfileSpec;
use super::guardianship::GuardianshipBinding;
use super::profile::{audience_preset_canonical_name, AUDIENCE_COMPILER_SCHEMA};
use super::proportionality::{
    sanitize_iri_segment, select_proportional_concept_mask, write_pretty_json,
};
use super::visual_plan::{build_data_visual_encoding_plan, DataVisualEncodingPlan};
use crate::story::ingest_and_audience::{
    to_q42_compiler_concepts, to_zero_heap_concepts, CausalConceptDagDocument,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledVariantFiles {
    pub profile_json: PathBuf,
    pub analogy_mapping_json: PathBuf,
    pub data_visual_encoding_json: PathBuf,
    pub captions_ttml: PathBuf,
    pub captions_vtt: PathBuf,
    pub audio_description_json: PathBuf,
    pub sign_language_slot10d_json: PathBuf,
    pub guardianship_binding_json: PathBuf,
    pub variant_concept_dag_q42: PathBuf,
    pub variant_manifest_json: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompiledAudienceVariant {
    pub profile: AudienceProfileSpec,
    pub variant_dir_name: String,
    pub variant_dir: PathBuf,
    pub retained_concept_mask_u64: u64,
    pub retained_claim_ids: Vec<String>,
    pub mandatory_causal_claim_ids: Vec<String>,
    pub shacl_proportionality_admitted: bool,
    pub shacl_quant_permille: u16,
    pub analogy_mapping: AnalogyMapping,
    pub visual_encoding_plan: DataVisualEncodingPlan,
    pub accessibility_bundle: AccessibilityCompanionBundle,
    pub guardianship_binding: GuardianshipBinding,
    pub variant_q42_blake3: String,
    pub variant_q42_quins: usize,
    pub sanctuary_local_execution_only: bool,
    pub files: CompiledVariantFiles,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MultiAudienceVariantTreeReport {
    pub schema: String,
    pub project_did: String,
    pub source_dag_blake3: String,
    pub variant_count: usize,
    pub all_variants_shacl_admitted: bool,
    pub all_mandatory_causal_nodes_preserved: bool,
    pub tree_manifest_path: PathBuf,
    pub variants: Vec<CompiledAudienceVariant>,
}

#[derive(Default)]
pub struct AudienceAdaptationEngine;

impl AudienceAdaptationEngine {
    pub fn compile_single_variant(
        &self,
        project_did: &str,
        project_title: &str,
        project_slug: &str,
        fps: u32,
        dag: &CausalConceptDagDocument,
        profile: &AudienceProfileSpec,
        variant_dir_name: &str,
        variant_dir: &Path,
    ) -> Result<CompiledAudienceVariant, String> {
        if dag.claims.is_empty() || dag.claims.len() > MAX_CONCEPT_DAG_NODES {
            return Err(format!(
                "Concept DAG claim count {} must be in 1..={MAX_CONCEPT_DAG_NODES}",
                dag.claims.len()
            ));
        }
        profile.validate_against_shacl_bounds()?;

        let retained_mask = select_proportional_concept_mask(&dag.claims, profile.preset);
        let nodes = to_zero_heap_concepts(&dag.claims);

        let aud_claim = [AudienceProportionalityClaim {
            preset: profile.preset,
            _pad0: 0,
            pacing_wpm: profile.pacing_wpm,
            max_flash_millihz: (profile.max_flash_hz * 1000.0).round().max(0.0) as u16,
            _pad1: 0,
            retained_concept_mask_u64: retained_mask,
        }];
        let input = StoryProjectAuditInput {
            project_did_hash: q_hash(project_did),
            flick_rate_per_second: FLICKS_PER_SECOND,
            active_arena_bytes: 0,
            concepts: &nodes,
            characters: &[],
            styles: &[],
            audiences: &aud_claim,
            shots: &[],
        };
        let mut violations = [StoryBibleViolation {
            code: StoryViolationCode::SentinelArenaBudgetExceeded,
            subject_did_hash: 0,
        }; 16];
        let mut quins = [NQuin::default(); 4];
        let verdict = audit_story_bible_zero_heap(&input, &mut violations, &mut quins);
        if !verdict.admitted {
            let codes: Vec<String> = violations[..verdict.violation_count.min(16)]
                .iter()
                .map(|v| format!("{:?}", v.code))
                .collect();
            let (min_wpm, max_wpm, min_q_pm, max_q_pm, _) = profile.preset.shacl_bounds();
            return Err(format!(
                "variant `{variant_dir_name}` failed 42 MiB Sentinel SHACL audit: {} (bounds: wpm={min_wpm}..={max_wpm}, quant_permille={min_q_pm}..={max_q_pm})",
                codes.join(", ")
            ));
        }

        let mut retained_claims = Vec::new();
        let mut retained_claim_ids = Vec::new();
        let mut mandatory_causal_claim_ids = Vec::new();
        let mut quant_retained = 0u32;

        for (idx, claim) in dag.claims.iter().take(MAX_CONCEPT_DAG_NODES).enumerate() {
            if claim.mandatory_core_causal {
                mandatory_causal_claim_ids.push(claim.id.clone());
            }
            if ((retained_mask >> idx) & 1) == 1 {
                retained_claims.push(claim.clone());
                retained_claim_ids.push(claim.id.clone());
                if claim.quantitative_claim {
                    quant_retained += 1;
                }
            }
        }
        let retained_total = (retained_claims.len() as u32).max(1);
        let shacl_quant_permille = ((quant_retained * 1000) / retained_total) as u16;
        let variant_sanctuary_tainted = retained_claims
            .iter()
            .any(|c| c.sanctuary_tainted_local_only);

        let guardianship_binding = profile.guardianship.clone().with_sanctuary_taint(
            profile.preset,
            &profile.locale,
            variant_sanctuary_tainted,
        );
        guardianship_binding.verify(profile.preset)?;

        let mut resolved_profile = profile.clone();
        resolved_profile.guardianship = guardianship_binding.clone();

        let analogy_mapping = build_analogy_mapping(dag, retained_mask, &resolved_profile)?;
        if !analogy_mapping.preserves_mandatory_causal_edges {
            return Err(format!(
                "variant `{variant_dir_name}` failed FR-AUD-01/02 mandatory causal edge or fidelity preservation (preserved {}/{}, max_loss={:.3} <= bound={:.3})",
                analogy_mapping.preserved_mandatory_causal_edge_count,
                analogy_mapping.mandatory_causal_edge_count,
                analogy_mapping.max_measured_fidelity_loss,
                analogy_mapping.fidelity_loss_bound,
            ));
        }

        let visual_encoding_plan =
            build_data_visual_encoding_plan(dag, retained_mask, &resolved_profile)?;
        if !visual_encoding_plan.all_contrast_pairs_wcag_aaa {
            return Err(format!(
                "variant `{variant_dir_name}` failed WCAG-AAA >= 7.0:1 Oklch contrast verification"
            ));
        }

        let accessibility_bundle = build_accessibility_companion_bundle(
            project_did,
            project_title,
            fps,
            &analogy_mapping,
            &visual_encoding_plan,
            &resolved_profile,
            variant_sanctuary_tainted,
        )?;

        let variant_project_iri = format!(
            "urn:qualia:story:project:{}:variant:{}",
            sanitize_iri_segment(project_slug),
            sanitize_iri_segment(variant_dir_name)
        );
        let q42_nodes: Vec<ConceptDagCompilerNode> = to_q42_compiler_concepts(&retained_claims);
        let (q42_bytes, q42_receipt) = compile_concept_dag_to_q42_volume(
            &variant_project_iri,
            &q42_nodes,
            variant_sanctuary_tainted,
        )
        .map_err(|e| format!("compile variant binary .q42 failed: {e}"))?;
        let verified_q42 = verify_story_q42_volume(
            &q42_bytes,
            Some((q42_receipt.lexicon_terms, q42_receipt.quin_count)),
        )
        .map_err(|e| format!("verify variant binary .q42 failed: {e}"))?;
        let q42_blake3 = blake3::hash(&q42_bytes).to_hex().to_string();

        fs::create_dir_all(variant_dir)
            .map_err(|e| format!("create variant dir `{}` failed: {e}", variant_dir.display()))?;

        let files = CompiledVariantFiles {
            profile_json: variant_dir.join("audience_profile.json"),
            analogy_mapping_json: variant_dir.join("analogy_mapping.json"),
            data_visual_encoding_json: variant_dir.join("data_visual_encoding.json"),
            captions_ttml: variant_dir.join("captions.ttml"),
            captions_vtt: variant_dir.join("captions.vtt"),
            audio_description_json: variant_dir.join("audio_description.json"),
            sign_language_slot10d_json: variant_dir.join("sign_language_avatar_slot10d.json"),
            guardianship_binding_json: variant_dir.join("guardianship_binding.json"),
            variant_concept_dag_q42: variant_dir.join("variant_concept_dag.q42"),
            variant_manifest_json: variant_dir.join("variant_manifest.json"),
        };

        write_pretty_json(&files.profile_json, &resolved_profile)?;
        write_pretty_json(&files.analogy_mapping_json, &analogy_mapping)?;
        write_pretty_json(&files.data_visual_encoding_json, &visual_encoding_plan)?;
        fs::write(
            &files.captions_ttml,
            accessibility_bundle.captions_ttml_xml.as_bytes(),
        )
        .map_err(|e| e.to_string())?;
        fs::write(
            &files.captions_vtt,
            accessibility_bundle.captions_webvtt.as_bytes(),
        )
        .map_err(|e| e.to_string())?;
        write_pretty_json(
            &files.audio_description_json,
            &accessibility_bundle.audio_description,
        )?;
        write_pretty_json(
            &files.sign_language_slot10d_json,
            &accessibility_bundle.sign_language_slot_10d,
        )?;
        write_pretty_json(&files.guardianship_binding_json, &guardianship_binding)?;
        fs::write(&files.variant_concept_dag_q42, &q42_bytes).map_err(|e| e.to_string())?;

        let manifest = json!({
            "schema": AUDIENCE_COMPILER_SCHEMA,
            "project_did": project_did,
            "variant_dir_name": variant_dir_name,
            "preset": audience_preset_canonical_name(resolved_profile.preset),
            "preset_slug": resolved_profile.preset_slug,
            "locale_bcp47": resolved_profile.locale.bcp47_tag,
            "script_direction": resolved_profile.locale.script_direction.as_str(),
            "retained_concept_mask_u64": retained_mask,
            "retained_claim_ids": retained_claim_ids,
            "mandatory_causal_claim_ids": mandatory_causal_claim_ids,
            "shacl_proportionality_admitted": true,
            "shacl_quant_permille": shacl_quant_permille,
            "preserves_mandatory_causal_edges": analogy_mapping.preserves_mandatory_causal_edges,
            "active_vec_shaders": visual_encoding_plan.active_vec_shaders,
            "wcag_aaa_min_contrast_ratio": visual_encoding_plan.min_contrast_ratio,
            "duty_of_care_shader": guardianship_binding.duty_of_care_shader,
            "max_flash_hz": guardianship_binding.max_flash_hz,
            "age_band_rating": guardianship_binding.age_band_rating,
            "sanctuary_local_execution_only": variant_sanctuary_tainted,
            "variant_q42_blake3": q42_blake3,
            "variant_q42_quins": verified_q42.quin_count,
            "variant_q42_sanctuary_flagged": verified_q42.sanctuary_flagged,
            "total_duration_flicks": accessibility_bundle.total_duration_flicks,
            "xmp_c2pa_metadata_sidecar": guardianship_binding.xmp_c2pa_metadata_sidecar,
        });
        write_pretty_json(&files.variant_manifest_json, &manifest)?;

        Ok(CompiledAudienceVariant {
            profile: resolved_profile,
            variant_dir_name: variant_dir_name.to_string(),
            variant_dir: variant_dir.to_path_buf(),
            retained_concept_mask_u64: retained_mask,
            retained_claim_ids,
            mandatory_causal_claim_ids,
            shacl_proportionality_admitted: true,
            shacl_quant_permille,
            analogy_mapping,
            visual_encoding_plan,
            accessibility_bundle,
            guardianship_binding,
            variant_q42_blake3: q42_blake3,
            variant_q42_quins: verified_q42.quin_count,
            sanctuary_local_execution_only: variant_sanctuary_tainted,
            files,
        })
    }
}
