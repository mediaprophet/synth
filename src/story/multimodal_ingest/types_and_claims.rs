// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

use crate::story::ingest_and_audience::{IngestedClaimRecord, UncertainResidualRecord};

use super::qudt_detector::{contains_numeric_measurement, detect_qudt_unit_iri};
use super::{DEFAULT_SPDX_LICENSE, DEFAULT_TRACK, QUDT_UNIT_UNITLESS};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceModality {
    Csv,
    Tsv,
    Pdf,
    OoxmlDocx,
    OoxmlPptx,
    OoxmlXlsx,
    Q42Volume,
    TurtleN3,
    TenDContainer,
    HmcBundle,
    WellFairVaultJson,
    PlainText,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfMetadata {
    pub pdf_version: String,
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
    pub creator: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MultimodalIngestOptions {
    pub default_track: String,
    pub default_spdx_license: String,
    pub default_citation_uri: Option<String>,
    pub project_slug: Option<String>,
    pub project_did: Option<String>,
}

impl Default for MultimodalIngestOptions {
    fn default() -> Self {
        Self {
            default_track: DEFAULT_TRACK.to_string(),
            default_spdx_license: DEFAULT_SPDX_LICENSE.to_string(),
            default_citation_uri: None,
            project_slug: None,
            project_did: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Q42PagedBatchReceipt {
    pub page_index: usize,
    pub claim_start: usize,
    pub claim_end: usize,
    pub claim_count: usize,
    pub max_batch_nodes: usize,
    pub q42_path: String,
    pub q42_byte_len: usize,
    pub q42_lexicon_terms: usize,
    pub q42_quin_count: usize,
    pub q42_blake3_hex: String,
    pub sanctuary_flagged: bool,
    pub sentinel_42mib_zero_heap_verified: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultimodalIngestReceipt {
    pub schema: String,
    pub source_path: String,
    pub source_uri: String,
    pub modality: SourceModality,
    pub source_byte_len: usize,
    pub source_blake3_hex: String,
    pub total_claim_count: usize,
    pub rejected_uncertain_residual_count: usize,
    pub sanctuary_tainted_claim_count: usize,
    pub max_nodes_per_sentinel_batch: usize,
    pub batch_count: usize,
    pub batches: Vec<Q42PagedBatchReceipt>,
    pub concept_dag_json_path: String,
    pub sentinel_42mib_zero_heap_verified: bool,
}

pub(super) fn is_valid_iri_syntax(iri: &str) -> bool {
    let Some((scheme, value)) = iri.split_once(':') else {
        return false;
    };
    let mut scheme_bytes = scheme.bytes();
    scheme_bytes
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && scheme_bytes.all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.')
        && !value.is_empty()
        && !value
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control() || "<>\"{}|\\^`".contains(ch))
}

pub(super) fn normalize_citation_iri(source_uri: &str) -> String {
    let trimmed = source_uri.trim();
    if trimmed.is_empty() {
        return "urn:qualia:story:source:unnamed".to_string();
    }
    let has_known_scheme = trimmed.starts_with("https://")
        || trimmed.starts_with("http://")
        || trimmed.starts_with("urn:")
        || trimmed.starts_with("did:")
        || trimmed.starts_with("qualia:")
        || trimmed.starts_with("sanctuary:")
        || trimmed.starts_with("file://");

    if has_known_scheme && is_valid_iri_syntax(trimmed) {
        return trimmed.to_string();
    }

    let candidate = if has_known_scheme {
        trimmed.to_string()
    } else {
        let normalized_slashes = trimmed.replace('\\', "/");
        if normalized_slashes.starts_with('/') {
            format!("file://{normalized_slashes}")
        } else {
            format!("urn:qualia:story:source:{normalized_slashes}")
        }
    };

    let mut sanitized = String::with_capacity(candidate.len());
    for byte in candidate.bytes() {
        if byte.is_ascii_alphanumeric() || b":/?#[]@!$&'()*+,;=-._~".contains(&byte) {
            sanitized.push(char::from(byte));
        } else {
            sanitized.push_str(&format!("%{byte:02X}"));
        }
    }
    if is_valid_iri_syntax(&sanitized) {
        sanitized
    } else {
        format!(
            "urn:qualia:story:source:{}",
            blake3::hash(trimmed.as_bytes()).to_hex()
        )
    }
}

pub(super) fn extract_inline_citation(text: &str, default_citation: &str) -> String {
    for tok in text.split_whitespace() {
        let clean = tok.trim_matches(|c: char| {
            matches!(c, '(' | ')' | '[' | ']' | '<' | '>' | ',' | '.' | ';' | '"' | '\'')
        });
        if (clean.starts_with("https://")
            || clean.starts_with("http://")
            || clean.starts_with("urn:")
            || clean.starts_with("did:"))
            && is_valid_iri_syntax(clean)
        {
            return clean.to_string();
        }
    }
    default_citation.to_string()
}

pub(super) fn is_uncertain_statement(clean: &str) -> bool {
    let lower = clean.to_ascii_lowercase();
    lower.contains("[uncertain]") || lower.contains("[unverified]") || clean.ends_with('?')
}

pub(super) fn detect_sanctuary_flag(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("[sanctuary]")
        || lower.contains("[selfhood]")
        || lower.contains("urn:qualia:sphere:selfhood")
        || lower.contains("sanctuary://")
        || lower.contains("taintedlocalonly")
        || lower.contains("sanctuarytainted")
}

fn detect_branch_tag(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    if lower.contains("[branch:b]") || lower.contains("counterfactual") {
        Some("B".to_string())
    } else if lower.contains("[branch:a]") {
        Some("A".to_string())
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_claim_record(
    idx_1based: usize,
    id: Option<String>,
    statement: String,
    default_track: &str,
    default_license: &str,
    citation_uri: String,
    line_number: Option<usize>,
    byte_span: Option<[usize; 2]>,
    explicit_unit: Option<String>,
    force_sanctuary: bool,
) -> IngestedClaimRecord {
    let branch = detect_branch_tag(&statement);
    let qudt_unit_iri = explicit_unit.or_else(|| detect_qudt_unit_iri(&statement));
    let quantitative_claim = contains_numeric_measurement(&statement)
        || qudt_unit_iri
            .as_deref()
            .is_some_and(|u| u != QUDT_UNIT_UNITLESS);
    let sanctuary_tainted_local_only = force_sanctuary || detect_sanctuary_flag(&statement);
    let claim_id = id.unwrap_or_else(|| format!("Claim_{idx_1based:03}"));
    let parent_ids = if idx_1based > 1 && branch.as_deref() == Some("B") {
        vec!["Claim_001".to_string()]
    } else {
        Vec::new()
    };

    IngestedClaimRecord {
        id: claim_id,
        statement,
        track: default_track.to_string(),
        spdx_license: default_license.to_string(),
        citation_uri: Some(citation_uri),
        mandatory_core_causal: idx_1based == 1,
        quantitative_claim,
        sanctuary_tainted_local_only,
        parent_ids,
        byte_span,
        line_number,
        qudt_unit_iri,
        branch,
    }
}

pub(super) fn claims_from_text_lines(
    text: &str,
    source_uri: &str,
    default_track: &str,
    default_license: &str,
    force_sanctuary: bool,
) -> (Vec<IngestedClaimRecord>, Vec<UncertainResidualRecord>) {
    let default_cite = normalize_citation_iri(source_uri);
    let mut claims = Vec::new();
    let mut residuals = Vec::new();
    let mut byte_cursor = 0usize;

    for (line_idx, raw_line) in text.split_inclusive('\n').enumerate() {
        let start = byte_cursor;
        let end = start + raw_line.len();
        byte_cursor = end;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let clean = trimmed
            .trim_start_matches('-')
            .trim_start_matches('*')
            .trim();
        if clean.is_empty() {
            continue;
        }
        if is_uncertain_statement(clean) {
            residuals.push(UncertainResidualRecord {
                line_number: line_idx + 1,
                byte_span: [start, end],
                raw_statement: clean.to_string(),
                reason: "Uncertain or interrogative claim isolated to RejectedUncertainResiduals"
                    .to_string(),
            });
            continue;
        }
        let cite = extract_inline_citation(clean, &default_cite);
        let idx = claims.len() + 1;
        claims.push(build_claim_record(
            idx,
            None,
            clean.to_string(),
            default_track,
            default_license,
            cite,
            Some(line_idx + 1),
            Some([start, end]),
            None,
            force_sanctuary,
        ));
    }
    (claims, residuals)
}
