// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::story_bible::{
    audit_story_bible_zero_heap, compile_concept_dag_to_q42_volume, verify_story_q42_volume,
    StoryBibleViolation, StoryProjectAuditInput, StoryViolationCode, FLICKS_PER_SECOND,
    MAX_CONCEPT_DAG_NODES,
};
use qualia_core_db::{q_hash, NQuin};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

use crate::story::ingest_and_audience::{
    to_q42_compiler_concepts, to_zero_heap_concepts, CausalConceptDagDocument,
};
use crate::story::project::load_project_config;

use super::container_10d_hmc::extract_10d_or_hmc_internal;
use super::csv_tsv::extract_csv_tsv_internal;
use super::modality_detect::detect_source_modality;
use super::ooxml_extractor::extract_ooxml_internal;
use super::pdf_text_claims::extract_pdf_internal;
use super::q42_reader::extract_q42_or_n3_internal;
use super::types_and_claims::{
    claims_from_text_lines, is_valid_iri_syntax, normalize_citation_iri, MultimodalIngestOptions,
    MultimodalIngestReceipt, Q42PagedBatchReceipt, SourceModality,
};
use super::wellfair_vault::extract_wellfair_internal;
use super::{DEFAULT_SPDX_LICENSE, DEFAULT_TRACK};

/// Auto-detect modality, extract claims across any supported document or binary container,
/// partition `> 64` claims into paged `.q42` batches (`<= MAX_CONCEPT_DAG_NODES = 64` per batch)
/// verified by the 42 MiB Prolog Sentinel zero-heap auditor, and return a deterministic
/// `MultimodalIngestReceipt` with BLAKE3 source digest.
pub fn ingest_multimodal_source_paged(
    path: &Path,
    project_dir: &Path,
    options: &MultimodalIngestOptions,
) -> Result<MultimodalIngestReceipt, String> {
    let bytes = fs::read(path)
        .map_err(|e| format!("read multimodal source `{}` failed: {e}", path.display()))?;
    let source_blake3_hex = blake3::hash(&bytes).to_hex().to_string();
    let path_str = path.to_string_lossy().to_string();
    let source_uri = options
        .default_citation_uri
        .as_deref()
        .map(normalize_citation_iri)
        .unwrap_or_else(|| normalize_citation_iri(&path_str));

    let (slug, project_did, default_license) = match load_project_config(project_dir) {
        Ok(cfg) => (cfg.slug, cfg.project_did, cfg.license_spdx),
        Err(_) => (
            options
                .project_slug
                .clone()
                .unwrap_or_else(|| "story-multimodal".to_string()),
            options
                .project_did
                .clone()
                .unwrap_or_else(|| "did:q42:story:story-multimodal".to_string()),
            options.default_spdx_license.clone(),
        ),
    };

    let detected = detect_source_modality(&bytes, &path_str)?;
    let (mut claims, residuals, modality) = match detected {
        SourceModality::Csv | SourceModality::Tsv => extract_csv_tsv_internal(
            &bytes,
            &source_uri,
            &options.default_track,
            &default_license,
        )?,
        SourceModality::Pdf => {
            let (c, r) = extract_pdf_internal(
                &bytes,
                &source_uri,
                &options.default_track,
                &default_license,
            )?;
            (c, r, SourceModality::Pdf)
        }
        SourceModality::OoxmlDocx | SourceModality::OoxmlPptx | SourceModality::OoxmlXlsx => {
            extract_ooxml_internal(&bytes, &source_uri, &options.default_track, &default_license)?
        }
        SourceModality::Q42Volume | SourceModality::TurtleN3 => {
            let (c, m) = extract_q42_or_n3_internal(
                &bytes,
                &source_uri,
                &options.default_track,
                &default_license,
            )?;
            (c, Vec::new(), m)
        }
        SourceModality::TenDContainer | SourceModality::HmcBundle => {
            let (c, m) = extract_10d_or_hmc_internal(
                &bytes,
                &source_uri,
                &options.default_track,
                &default_license,
            )?;
            (c, Vec::new(), m)
        }
        SourceModality::WellFairVaultJson => {
            let c = extract_wellfair_internal(
                &bytes,
                &source_uri,
                &options.default_track,
                &default_license,
            )?;
            (c, Vec::new(), SourceModality::WellFairVaultJson)
        }
        SourceModality::PlainText => {
            let raw_text = std::str::from_utf8(&bytes)
                .map_err(|e| format!("plain text source is not valid UTF-8: {e}"))?;
            let (c, r) = claims_from_text_lines(
                raw_text.strip_prefix('\u{FEFF}').unwrap_or(raw_text),
                &source_uri,
                &options.default_track,
                &default_license,
                false,
            );
            (c, r, SourceModality::PlainText)
        }
    };

    if claims.is_empty() {
        return Err(format!(
            "multimodal ingest of `{}` yielded zero admitted causal claims ({} uncertain residuals)",
            path.display(),
            residuals.len()
        ));
    }

    let mut seen_ids = std::collections::HashSet::new();
    for (i, c) in claims.iter_mut().enumerate() {
        let safe_id = if c.id.contains(':') && is_valid_iri_syntax(c.id.trim()) {
            c.id.trim().to_string()
        } else {
            let cleaned: String = c
                .id
                .trim()
                .chars()
                .map(|ch| {
                    if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-' | '~') {
                        ch
                    } else {
                        '_'
                    }
                })
                .collect();
            let trimmed = cleaned.trim_matches('_');
            if trimmed.is_empty() {
                format!("Claim_{:03}", i + 1)
            } else {
                trimmed.to_string()
            }
        };
        let mut candidate = safe_id;
        while !seen_ids.insert(candidate.clone()) {
            candidate.push('_');
        }
        c.id = candidate;
        if c.citation_uri
            .as_deref()
            .is_none_or(|s| !is_valid_iri_syntax(s))
        {
            c.citation_uri = Some(source_uri.clone());
        }
    }

    let sources_dir = project_dir.join("sources");
    fs::create_dir_all(&sources_dir)
        .map_err(|e| format!("create `{}` failed: {e}", sources_dir.display()))?;

    let project_iri = format!("urn:qualia:story:project:{slug}");
    let project_did_hash = q_hash(&project_did);
    let mut batches = Vec::new();
    let mut offset = 0usize;

    for (batch_idx, chunk) in claims.chunks(MAX_CONCEPT_DAG_NODES).enumerate() {
        debug_assert!(chunk.len() <= MAX_CONCEPT_DAG_NODES);
        let nodes = to_zero_heap_concepts(chunk);
        let input = StoryProjectAuditInput {
            project_did_hash,
            flick_rate_per_second: FLICKS_PER_SECOND,
            active_arena_bytes: 0,
            concepts: &nodes,
            characters: &[],
            styles: &[],
            audiences: &[],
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
            return Err(format!(
                "multimodal batch {} rejected fail-closed by 42 MiB Sentinel SHACL auditor: {}",
                batch_idx + 1,
                codes.join(", ")
            ));
        }

        let batch_tainted = chunk.iter().any(|c| c.sanctuary_tainted_local_only);
        let q42_nodes = to_q42_compiler_concepts(chunk);
        let (q42_bytes, q42_receipt) =
            compile_concept_dag_to_q42_volume(&project_iri, &q42_nodes, batch_tainted)
                .map_err(|e| format!("compile paged batch {} .q42 failed: {e}", batch_idx + 1))?;
        verify_story_q42_volume(
            &q42_bytes,
            Some((q42_receipt.lexicon_terms, q42_receipt.quin_count)),
        )
        .map_err(|e| format!("verify paged batch {} .q42 failed: {e}", batch_idx + 1))?;

        let page_num = batch_idx + 1;
        let q42_page_path = sources_dir.join(format!("concept_dag_page_{page_num:03}.q42"));
        fs::write(&q42_page_path, &q42_bytes).map_err(|e| e.to_string())?;
        if batch_idx == 0 {
            fs::write(sources_dir.join("concept_dag.q42"), &q42_bytes)
                .map_err(|e| e.to_string())?;
        }

        let q42_blake3_hex = blake3::hash(&q42_bytes).to_hex().to_string();
        let claim_start = offset;
        let claim_end = offset + chunk.len();
        offset = claim_end;

        batches.push(Q42PagedBatchReceipt {
            page_index: page_num,
            claim_start,
            claim_end,
            claim_count: chunk.len(),
            max_batch_nodes: MAX_CONCEPT_DAG_NODES,
            q42_path: q42_page_path.to_string_lossy().to_string(),
            q42_byte_len: q42_receipt.byte_len,
            q42_lexicon_terms: q42_receipt.lexicon_terms,
            q42_quin_count: q42_receipt.quin_count,
            q42_blake3_hex,
            sanctuary_flagged: q42_receipt.sanctuary_flagged,
            sentinel_42mib_zero_heap_verified: true,
        });
    }

    if !residuals.is_empty() {
        fs::write(
            sources_dir.join("rejected_uncertain_residuals.json"),
            serde_json::to_vec_pretty(&residuals).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    }

    let tainted_count = claims
        .iter()
        .filter(|c| c.sanctuary_tainted_local_only)
        .count();
    let total_claim_count = claims.len();
    let residual_count = residuals.len();

    let dag_doc = CausalConceptDagDocument {
        schema: "synth.story-concept-dag/v2".to_string(),
        project_did,
        claims,
        rejected_uncertain_residuals: residuals,
    };
    let dag_path = sources_dir.join("concept_dag.json");
    fs::write(
        &dag_path,
        serde_json::to_vec_pretty(&dag_doc).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let receipt = MultimodalIngestReceipt {
        schema: "synth.story-multimodal-ingest-receipt/v1".to_string(),
        source_path: path_str,
        source_uri,
        modality,
        source_byte_len: bytes.len(),
        source_blake3_hex,
        total_claim_count,
        rejected_uncertain_residual_count: residual_count,
        sanctuary_tainted_claim_count: tainted_count,
        max_nodes_per_sentinel_batch: MAX_CONCEPT_DAG_NODES,
        batch_count: batches.len(),
        batches,
        concept_dag_json_path: dag_path.to_string_lossy().to_string(),
        sentinel_42mib_zero_heap_verified: true,
    };

    fs::write(
        sources_dir.join("multimodal_ingest_receipt.json"),
        serde_json::to_vec_pretty(&receipt).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    Ok(receipt)
}

/// JSON/MCP entry point wrapping [`ingest_multimodal_source_paged`].
pub fn ingest_multimodal_story_source(args: &Value) -> Result<Value, String> {
    let dir_str = args
        .get("project_dir")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing `project_dir`".to_string())?;
    let src_str = args
        .get("source_path")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing `source_path`".to_string())?;
    let options = MultimodalIngestOptions {
        default_track: args
            .get("episteme")
            .and_then(Value::as_str)
            .unwrap_or(DEFAULT_TRACK)
            .to_string(),
        default_spdx_license: args
            .get("license_spdx")
            .and_then(Value::as_str)
            .unwrap_or(DEFAULT_SPDX_LICENSE)
            .to_string(),
        default_citation_uri: args
            .get("default_citation_uri")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
        project_slug: args
            .get("slug")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
        project_did: args
            .get("project_did")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
    };
    let receipt = ingest_multimodal_source_paged(Path::new(src_str), Path::new(dir_str), &options)?;
    Ok(json!({
        "status": "ok",
        "receipt": receipt,
    }))
}
