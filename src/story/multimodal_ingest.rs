//! Multi-Modal Document & Binary Container Ingestion (`FR-ING-01..06`) with
//! 42 MiB Prolog Sentinel Paged `.q42` Batching (`MAX_CONCEPT_DAG_NODES = 64`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;

use qualia_core_db::bundle::semantic_model::open_semantic_model;
use qualia_core_db::bundle::{BundleReader, BUNDLE_MAGIC};
use qualia_core_db::container_10d::{
    compute_whole_file_crc32c, decode_provenance_section, decode_symbolic_rdf_cbor_ld,
    parse_section_table, validate_provenance, Container10dHeader, HolographicPhaseHeader,
    SectionType, TypedFieldRecord, TypedPayloadResolver, FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE,
    FIELD_KIND_SYMBOLIC_RDF_CBOR_LD, HOLOGRAPHIC_PHASE_HEADER_SIZE, HOLOGRAPHIC_PHASE_TAG,
    MAGIC_10D, MANIFOLD_IDENTITY_V2_MAX_FIELDS,
};
use qualia_core_db::q42_lex::Q42LexMmap;
use qualia_core_db::q42_volume::{
    OpfsSliceRangeSource, Q42RangeVolume, WasmSliceQ42Reader, Q42_MAGIC,
};
use qualia_core_db::story_bible::{
    audit_story_bible_zero_heap, compile_concept_dag_to_q42_volume, verify_story_q42_volume,
    StoryBibleViolation, StoryProjectAuditInput, StoryViolationCode, FLICKS_PER_SECOND,
    MAX_CONCEPT_DAG_NODES,
};
use qualia_core_db::{q_hash, NQuin};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::ingest_and_audience::{
    to_q42_compiler_concepts, to_zero_heap_concepts, CausalConceptDagDocument,
    IngestedClaimRecord, UncertainResidualRecord,
};
use super::project::load_project_config;

const DEFAULT_SPDX_LICENSE: &str = "CC-BY-NC-ND-4.0";
const DEFAULT_TRACK: &str = "Empirical";
const MAX_ZIP_ENTRY_UNCOMPRESSED_BYTES: usize = 32 * 1024 * 1024;
const MAX_ZIP_TOTAL_UNCOMPRESSED_BYTES: usize = 64 * 1024 * 1024;

pub const QUDT_UNIT_KELVIN: &str = "http://qudt.org/vocab/unit/K";
pub const QUDT_UNIT_M3_PER_SEC: &str = "http://qudt.org/vocab/unit/M3-PER-SEC";
pub const QUDT_UNIT_W_PER_M2: &str = "http://qudt.org/vocab/unit/W-PER-M2";
pub const QUDT_UNIT_KILOGRAM: &str = "http://qudt.org/vocab/unit/KiloGM";
pub const QUDT_UNIT_PPM: &str = "http://qudt.org/vocab/unit/PPM";
pub const QUDT_UNIT_PERCENT: &str = "http://qudt.org/vocab/unit/PERCENT";
pub const QUDT_UNIT_HERTZ: &str = "http://qudt.org/vocab/unit/HZ";
pub const QUDT_CURRENCY_AUD: &str = "http://qudt.org/vocab/currency/AUD";
pub const QUDT_UNIT_METRE: &str = "http://qudt.org/vocab/unit/M";
pub const QUDT_UNIT_UNITLESS: &str = "http://qudt.org/vocab/unit/UNITLESS";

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

fn is_valid_iri_syntax(iri: &str) -> bool {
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

fn normalize_citation_iri(source_uri: &str) -> String {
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

fn extract_inline_citation(text: &str, default_citation: &str) -> String {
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

fn contains_numeric_measurement(text: &str) -> bool {
    let bytes = text.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b.is_ascii_digit() {
            let prev_ok = i == 0
                || !bytes[i - 1].is_ascii_alphabetic()
                || matches!(bytes[i - 1], b' ' | b'-' | b'+' | b'=' | b'(' | b'[' | b':');
            if prev_ok {
                return true;
            }
        }
    }
    false
}

fn is_token_boundary_char(ch: char) -> bool {
    !ch.is_ascii_alphanumeric() && ch != '/' && ch != '%' && ch != '²' && ch != '³'
}

fn contains_delimited_token(text: &str, token_lower: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let tbytes = token_lower.as_bytes();
    if tbytes.is_empty() || bytes.len() < tbytes.len() {
        return false;
    }
    let mut start = 0usize;
    while let Some(pos) = lower[start..].find(token_lower) {
        let abs = start + pos;
        let end = abs + token_lower.len();
        let left_ok = abs == 0 || {
            let prev = lower[..abs].chars().next_back().unwrap_or(' ');
            is_token_boundary_char(prev) || prev.is_ascii_digit() || prev == '_'
        };
        let right_ok = end == lower.len() || {
            let next = lower[end..].chars().next().unwrap_or(' ');
            is_token_boundary_char(next)
        };
        if left_ok && right_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

fn contains_kelvin_unit(text: &str) -> bool {
    if text.trim() == "K" || contains_delimited_token(text, "kelvin") {
        return true;
    }
    let chars: Vec<char> = text.chars().collect();
    for (idx, &ch) in chars.iter().enumerate() {
        if ch == 'K' {
            let prev = idx.checked_sub(1).map(|i| chars[i]);
            let prev2 = idx.checked_sub(2).map(|i| chars[i]);
            let preceded_by_num = matches!(prev, Some(c) if c.is_ascii_digit())
                || (matches!(prev, Some(' ' | '\t' | ',' | '=' | ':'))
                    && matches!(prev2, Some(c) if c.is_ascii_digit()));
            if !preceded_by_num {
                continue;
            }
            let next = chars.get(idx + 1).copied();
            let right_ok = next.is_none_or(|c| {
                c.is_whitespace() || matches!(c, ')' | ']' | ',' | ';' | '.' | '=' | ':')
            });
            if !right_ok {
                continue;
            }
            if ch == 'K' {
                let left_ok = prev.is_none_or(|c| {
                    c.is_whitespace()
                        || c.is_ascii_digit()
                        || matches!(c, '(' | '[' | '_' | '=' | ':')
                });
                if left_ok {
                    return true;
                }
            } else if prev.is_some_and(|c| c.is_ascii_digit()) {
                return true;
            } else if prev.is_some_and(|c| c.is_whitespace()) {
                let before_ws = idx
                    .checked_sub(2)
                    .map(|i| chars[i])
                    .is_some_and(|c| c.is_ascii_digit());
                if before_ws {
                    return true;
                }
            }
        }
    }
    false
}

fn contains_percent_unit(text: &str) -> bool {
    if text.contains('%') {
        return true;
    }
    contains_delimited_token(text, "percent") || contains_delimited_token(text, "pct")
}

/// Detect canonical QUDT unit IRIs (`K`, `m3/s`, `W/m2`, `kg`, `ppm`, `%`, `Hz`, `AUD`)
/// with strict token boundaries and numeric fallback.
pub fn detect_qudt_unit_iri(text: &str) -> Option<String> {
    for tok in text.split_whitespace() {
        let clean = tok.trim_matches(|c: char| matches!(c, '<' | '>' | ',' | ';' | ')' | '('));
        if clean.starts_with("http://qudt.org/vocab/") && is_valid_iri_syntax(clean) {
            return Some(clean.to_string());
        }
    }

    if contains_delimited_token(text, "m3/s")
        || contains_delimited_token(text, "m³/s")
        || contains_delimited_token(text, "m3-per-sec")
        || contains_delimited_token(text, "m3_per_s")
        || contains_delimited_token(text, "cumec")
    {
        return Some(QUDT_UNIT_M3_PER_SEC.to_string());
    }
    if contains_delimited_token(text, "w/m2")
        || contains_delimited_token(text, "w/m²")
        || contains_delimited_token(text, "w-per-m2")
        || contains_delimited_token(text, "w_per_m2")
    {
        return Some(QUDT_UNIT_W_PER_M2.to_string());
    }
    if contains_delimited_token(text, "ppm")
        || text.to_ascii_lowercase().contains("parts per million")
    {
        return Some(QUDT_UNIT_PPM.to_string());
    }
    if contains_delimited_token(text, "kg")
        || contains_delimited_token(text, "kilogm")
        || contains_delimited_token(text, "kilogram")
        || contains_delimited_token(text, "kilograms")
    {
        return Some(QUDT_UNIT_KILOGRAM.to_string());
    }
    if contains_delimited_token(text, "hz") || contains_delimited_token(text, "hertz") {
        return Some(QUDT_UNIT_HERTZ.to_string());
    }
    if contains_delimited_token(text, "aud") || text.contains("A$") {
        return Some(QUDT_CURRENCY_AUD.to_string());
    }
    if contains_percent_unit(text) {
        return Some(QUDT_UNIT_PERCENT.to_string());
    }
    if contains_kelvin_unit(text) {
        return Some(QUDT_UNIT_KELVIN.to_string());
    }
    if contains_delimited_token(text, "metre")
        || contains_delimited_token(text, "meter")
        || contains_delimited_token(text, "metres")
        || contains_delimited_token(text, "meters")
    {
        return Some(QUDT_UNIT_METRE.to_string());
    }
    if contains_numeric_measurement(text) {
        return Some(QUDT_UNIT_UNITLESS.to_string());
    }
    None
}

fn is_uncertain_statement(clean: &str) -> bool {
    let lower = clean.to_ascii_lowercase();
    lower.contains("[uncertain]") || lower.contains("[unverified]") || clean.ends_with('?')
}

fn detect_sanctuary_flag(text: &str) -> bool {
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

fn build_claim_record(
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

fn claims_from_text_lines(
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

// ============================================================================
// 1. RFC-4180 CSV / TSV Extractor
// ============================================================================

#[derive(Clone, Debug)]
struct CsvRecordSpan {
    fields: Vec<String>,
    start_line: usize,
    byte_span: [usize; 2],
}

fn detect_csv_or_tsv_delimiter(text: &str, source_uri: &str) -> char {
    let lower_uri = source_uri.to_ascii_lowercase();
    let mut in_quotes = false;
    let mut tabs = 0usize;
    let mut commas = 0usize;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            if in_quotes && chars.peek() == Some(&'"') {
                let _ = chars.next();
            } else {
                in_quotes = !in_quotes;
            }
        } else if !in_quotes {
            if c == '\n' || c == '\r' {
                break;
            } else if c == '\t' {
                tabs += 1;
            } else if c == ',' {
                commas += 1;
            }
        }
    }
    if (lower_uri.ends_with(".tsv") || lower_uri.ends_with(".tab")) && (tabs > 0 || commas == 0) {
        return '\t';
    }
    if tabs > commas {
        '\t'
    } else {
        ','
    }
}

fn parse_rfc4180_records(text: &str, delimiter: char) -> Result<Vec<CsvRecordSpan>, String> {
    let mut records = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut at_field_start = true;
    let mut just_closed_quote = false;
    let mut line_no = 1usize;
    let mut row_start_line = 1usize;
    let mut row_start_byte = 0usize;

    let mut iter = text.char_indices().peekable();
    while let Some((byte_idx, ch)) = iter.next() {
        if in_quotes {
            if ch == '"' {
                if let Some(&(_, '"')) = iter.peek() {
                    let _ = iter.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                    just_closed_quote = true;
                }
            } else {
                if ch == '\n' {
                    line_no += 1;
                }
                field.push(ch);
            }
            continue;
        }

        if just_closed_quote {
            if ch == delimiter {
                row.push(std::mem::take(&mut field));
                at_field_start = true;
                just_closed_quote = false;
                continue;
            } else if ch == '\r' || ch == '\n' {
                if ch == '\r' {
                    if let Some(&(_, '\n')) = iter.peek() {
                        let _ = iter.next();
                    }
                }
                row.push(std::mem::take(&mut field));
                let row_end = iter.peek().map(|&(i, _)| i).unwrap_or(text.len());
                if row.iter().any(|c| !c.trim().is_empty()) {
                    records.push(CsvRecordSpan {
                        fields: std::mem::take(&mut row),
                        start_line: row_start_line,
                        byte_span: [row_start_byte, row_end],
                    });
                } else {
                    row.clear();
                }
                line_no += 1;
                row_start_line = line_no;
                row_start_byte = row_end;
                at_field_start = true;
                just_closed_quote = false;
                continue;
            } else {
                return Err(format!(
                    "RFC-4180 malformed closing quote before `{ch}` at line {line_no}"
                ));
            }
        }

        if ch == '"' && at_field_start {
            in_quotes = true;
            at_field_start = false;
        } else if ch == '"' {
            return Err(format!(
                "RFC-4180 unescaped quote inside unquoted field at line {line_no}"
            ));
        } else if ch == delimiter {
            row.push(std::mem::take(&mut field));
            at_field_start = true;
        } else if ch == '\r' || ch == '\n' {
            if ch == '\r' {
                if let Some(&(_, '\n')) = iter.peek() {
                    let _ = iter.next();
                }
            }
            row.push(std::mem::take(&mut field));
            let row_end = iter.peek().map(|&(i, _)| i).unwrap_or(text.len());
            if row.iter().any(|c| !c.trim().is_empty()) {
                records.push(CsvRecordSpan {
                    fields: std::mem::take(&mut row),
                    start_line: row_start_line,
                    byte_span: [row_start_byte, row_end],
                });
            } else {
                row.clear();
            }
            line_no += 1;
            row_start_line = line_no;
            row_start_byte = row_end;
            at_field_start = true;
        } else {
            if field.is_empty() && row.is_empty() {
                row_start_byte = byte_idx;
                row_start_line = line_no;
            }
            field.push(ch);
            at_field_start = false;
        }
    }

    if in_quotes {
        return Err(format!(
            "RFC-4180 unterminated quoted field starting near line {row_start_line}"
        ));
    }

    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        if row.iter().any(|c| !c.trim().is_empty()) {
            records.push(CsvRecordSpan {
                fields: row,
                start_line: row_start_line,
                byte_span: [row_start_byte, text.len()],
            });
        }
    }

    Ok(records)
}

fn is_header_row(row: &[String]) -> bool {
    let non_empty: Vec<&str> = row.iter().map(String::as_str).map(str::trim).filter(|s| !s.is_empty()).collect();
    if non_empty.is_empty() {
        return false;
    }
    let numeric_only = non_empty
        .iter()
        .filter(|s| s.parse::<f64>().is_ok())
        .count();
    numeric_only < non_empty.len()
}

fn extract_csv_tsv_internal(
    bytes: &[u8],
    source_uri: &str,
    default_track: &str,
    default_license: &str,
) -> Result<(Vec<IngestedClaimRecord>, Vec<UncertainResidualRecord>, SourceModality), String> {
    let raw_text =
        std::str::from_utf8(bytes).map_err(|e| format!("CSV/TSV input is not valid UTF-8: {e}"))?;
    let text = raw_text.strip_prefix('\u{FEFF}').unwrap_or(raw_text);
    if text.trim().is_empty() {
        return Err("CSV/TSV input is empty".to_string());
    }

    let delimiter = detect_csv_or_tsv_delimiter(text, source_uri);
    let modality = if delimiter == '\t' {
        SourceModality::Tsv
    } else {
        SourceModality::Csv
    };
    let records = parse_rfc4180_records(text, delimiter)?;
    if records.is_empty() {
        return Err("CSV/TSV input contains zero non-empty records".to_string());
    }

    let has_header = records.len() >= 2 && is_header_row(&records[0].fields);
    let headers: Vec<String> = if has_header {
        records[0]
            .fields
            .iter()
            .enumerate()
            .map(|(i, h)| {
                let t = h.trim();
                if t.is_empty() {
                    format!("col_{}", i + 1)
                } else {
                    t.to_string()
                }
            })
            .collect()
    } else {
        let max_cols = records.iter().map(|r| r.fields.len()).max().unwrap_or(1);
        (1..=max_cols).map(|i| format!("col_{i}")).collect()
    };

    let data_rows = if has_header {
        &records[1..]
    } else {
        &records[..]
    };
    if data_rows.is_empty() {
        return Err("CSV/TSV contains header row only with zero data rows".to_string());
    }

    let default_cite = normalize_citation_iri(source_uri);
    let mut claims = Vec::with_capacity(data_rows.len());
    let mut residuals = Vec::new();

    for rec in data_rows {
        let mut pairs = Vec::new();
        let mut explicit_unit: Option<String> = None;
        let mut header_unit: Option<String> = None;
        let mut cell_unit: Option<String> = None;
        let mut row_citation: Option<String> = None;
        let mut row_license: Option<String> = None;
        let mut row_track: Option<String> = None;
        let mut row_sanctuary = false;
        let mut row_id: Option<String> = None;
        let mut row_quant = false;

        for (col_idx, raw_cell) in rec.fields.iter().enumerate() {
            let cell = raw_cell.trim();
            if cell.is_empty() {
                continue;
            }
            let header = headers
                .get(col_idx)
                .map(String::as_str)
                .unwrap_or("col");
            let header_lower = header.to_ascii_lowercase();
            pairs.push(format!("{header}={cell}"));

            if matches!(
                header_lower.as_str(),
                "id" | "claim_id" | "record_id" | "sample_id"
            ) && row_id.is_none()
            {
                row_id = Some(cell.to_string());
            } else if matches!(
                header_lower.as_str(),
                "citation" | "citation_uri" | "source_uri" | "url" | "uri"
            ) && is_valid_iri_syntax(cell)
            {
                row_citation = Some(cell.to_string());
            } else if matches!(header_lower.as_str(), "license" | "spdx" | "spdx_license") {
                row_license = Some(cell.to_string());
            } else if matches!(header_lower.as_str(), "track" | "epistemic_track") {
                row_track = Some(cell.to_string());
            } else if matches!(
                header_lower.as_str(),
                "sanctuary" | "tainted" | "sanctuary_tainted"
            ) {
                let lc = cell.to_ascii_lowercase();
                if matches!(lc.as_str(), "true" | "1" | "yes" | "selfhood") {
                    row_sanctuary = true;
                }
            } else if matches!(
                header_lower.as_str(),
                "unit" | "units" | "qudt_unit" | "qudt_unit_iri" | "uom" | "currency"
            ) {
                if let Some(u) = detect_qudt_unit_iri(cell) {
                    if u != QUDT_UNIT_UNITLESS {
                        explicit_unit = Some(u);
                    }
                }
            }

            let cell_numeric = cell.parse::<f64>().is_ok()
                || (contains_numeric_measurement(cell) && !cell.starts_with("http"));
            if cell_numeric {
                row_quant = true;
            }

            if cell_unit.is_none() {
                if let Some(u) = detect_qudt_unit_iri(cell) {
                    if u != QUDT_UNIT_UNITLESS {
                        cell_unit = Some(u);
                    }
                }
            }
            if header_unit.is_none() && cell_numeric {
                if let Some(u) = detect_qudt_unit_iri(header) {
                    if u != QUDT_UNIT_UNITLESS {
                        header_unit = Some(u);
                    }
                }
            }
        }

        if pairs.is_empty() {
            continue;
        }
        let statement = format!("Row {}: {}", rec.start_line, pairs.join(", "));
        if is_uncertain_statement(&statement) {
            residuals.push(UncertainResidualRecord {
                line_number: rec.start_line,
                byte_span: rec.byte_span,
                raw_statement: statement,
                reason: "Uncertain CSV/TSV row isolated to RejectedUncertainResiduals".to_string(),
            });
            continue;
        }

        let resolved_unit = explicit_unit
            .or(cell_unit)
            .or(header_unit)
            .or_else(|| row_quant.then(|| QUDT_UNIT_UNITLESS.to_string()));
        let idx = claims.len() + 1;
        let cite = row_citation.unwrap_or_else(|| extract_inline_citation(&statement, &default_cite));
        let mut record = build_claim_record(
            idx,
            row_id,
            statement,
            row_track.as_deref().unwrap_or(default_track),
            row_license.as_deref().unwrap_or(default_license),
            cite,
            Some(rec.start_line),
            Some(rec.byte_span),
            resolved_unit,
            row_sanctuary,
        );
        if row_quant {
            record.quantitative_claim = true;
        }
        claims.push(record);
    }

    if claims.is_empty() && residuals.is_empty() {
        return Err("CSV/TSV yielded no extractable claims".to_string());
    }
    Ok((claims, residuals, modality))
}

/// Real RFC-4180 CSV/TSV parser extracting quantitative rows with QUDT unit detection
/// (`K`, `m3/s`, `W/m2`, `kg`, `ppm`, `%`, `Hz`, `AUD`).
pub fn extract_claims_from_csv_tsv(
    bytes: &[u8],
    source_uri: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    let (claims, _, _) =
        extract_csv_tsv_internal(bytes, source_uri, DEFAULT_TRACK, DEFAULT_SPDX_LICENSE)?;
    Ok(claims)
}

// ============================================================================
// 2. Pure-Rust RFC-1951 DEFLATE, Zlib & ZIP Archive Reader
// ============================================================================

fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65521;
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in bytes {
        a = (a + u32::from(byte)) % MOD_ADLER;
        b = (b + a) % MOD_ADLER;
    }
    (b << 16) | a
}

struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_buf: u64,
    bit_len: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_buf: 0,
            bit_len: 0,
        }
    }

    fn fill(&mut self, needed: u8) -> Result<(), String> {
        while self.bit_len < needed {
            if self.byte_pos >= self.data.len() {
                return Err("DEFLATE unexpected end of compressed bitstream".to_string());
            }
            self.bit_buf |= u64::from(self.data[self.byte_pos]) << self.bit_len;
            self.byte_pos += 1;
            self.bit_len += 8;
        }
        Ok(())
    }

    #[inline]
    fn read_bit(&mut self) -> Result<u32, String> {
        self.fill(1)?;
        let bit = (self.bit_buf & 1) as u32;
        self.bit_buf >>= 1;
        self.bit_len -= 1;
        Ok(bit)
    }

    fn read_bits(&mut self, n: u8) -> Result<u32, String> {
        if n == 0 {
            return Ok(0);
        }
        self.fill(n)?;
        let mask = (1u64 << n) - 1;
        let val = (self.bit_buf & mask) as u32;
        self.bit_buf >>= n;
        self.bit_len -= n;
        Ok(val)
    }

    fn align_and_read_u16_pair(&mut self) -> Result<(u16, u16), String> {
        let drop_bits = self.bit_len % 8;
        self.bit_buf >>= drop_bits;
        self.bit_len -= drop_bits;
        let buffered_bytes = (self.bit_len / 8) as usize;
        self.byte_pos = self.byte_pos.saturating_sub(buffered_bytes);
        self.bit_buf = 0;
        self.bit_len = 0;

        if self.byte_pos + 4 > self.data.len() {
            return Err("DEFLATE stored block header truncated".to_string());
        }
        let len = u16::from_le_bytes([self.data[self.byte_pos], self.data[self.byte_pos + 1]]);
        let nlen = u16::from_le_bytes([self.data[self.byte_pos + 2], self.data[self.byte_pos + 3]]);
        self.byte_pos += 4;
        if len != !nlen {
            return Err("DEFLATE stored block LEN/NLEN mismatch".to_string());
        }
        Ok((len, nlen))
    }

    fn read_aligned_slice(&mut self, len: usize) -> Result<&'a [u8], String> {
        if self.byte_pos + len > self.data.len() {
            return Err("DEFLATE stored block payload truncated".to_string());
        }
        let slice = &self.data[self.byte_pos..self.byte_pos + len];
        self.byte_pos += len;
        Ok(slice)
    }
}

struct HuffmanTree {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl HuffmanTree {
    fn from_lengths(lengths: &[u8]) -> Result<Self, String> {
        const MAX_BITS: usize = 15;
        let mut counts = [0u16; 16];
        for &len in lengths {
            if usize::from(len) > MAX_BITS {
                return Err("DEFLATE Huffman code length exceeds 15 bits".to_string());
            }
            counts[usize::from(len)] += 1;
        }
        if counts[0] as usize == lengths.len() {
            return Ok(Self {
                counts,
                symbols: Vec::new(),
            });
        }

        let mut left = 1i32;
        for len in 1..=MAX_BITS {
            left <<= 1;
            left -= i32::from(counts[len]);
            if left < 0 {
                return Err("DEFLATE oversubscribed Huffman code tree".to_string());
            }
        }

        let mut offsets = [0u16; 16];
        for len in 1..MAX_BITS {
            offsets[len + 1] = offsets[len] + counts[len];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (sym, &len) in lengths.iter().enumerate() {
            if len != 0 {
                let l = usize::from(len);
                let slot = usize::from(offsets[l]);
                symbols[slot] = sym as u16;
                offsets[l] += 1;
            }
        }
        Ok(Self { counts, symbols })
    }

    fn decode(&self, reader: &mut BitReader<'_>) -> Result<u16, String> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut index = 0i32;
        for len in 1..=15usize {
            code |= reader.read_bit()? as i32;
            let count = i32::from(self.counts[len]);
            if code - count < first {
                let pos = (index + (code - first)) as usize;
                return self
                    .symbols
                    .get(pos)
                    .copied()
                    .ok_or_else(|| "DEFLATE Huffman symbol out of range".to_string());
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err("DEFLATE invalid Huffman code sequence".to_string())
    }
}

fn fixed_huffman_trees() -> Result<(HuffmanTree, HuffmanTree), String> {
    let mut lit_lens = [0u8; 288];
    lit_lens[0..144].fill(8);
    lit_lens[144..256].fill(9);
    lit_lens[256..280].fill(7);
    lit_lens[280..288].fill(8);
    let dist_lens = [5u8; 32];
    Ok((
        HuffmanTree::from_lengths(&lit_lens)?,
        HuffmanTree::from_lengths(&dist_lens)?,
    ))
}

fn decode_dynamic_trees(reader: &mut BitReader<'_>) -> Result<(HuffmanTree, HuffmanTree), String> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let hlit = reader.read_bits(5)? as usize + 257;
    let hdist = reader.read_bits(5)? as usize + 1;
    let hclen = reader.read_bits(4)? as usize + 4;
    if hlit > 286 || hdist > 30 {
        return Err("DEFLATE dynamic Huffman header out of bounds".to_string());
    }
    let mut cl_lens = [0u8; 19];
    for i in 0..hclen {
        cl_lens[ORDER[i]] = reader.read_bits(3)? as u8;
    }
    let cl_tree = HuffmanTree::from_lengths(&cl_lens)?;

    let total = hlit + hdist;
    let mut lengths = Vec::with_capacity(total);
    while lengths.len() < total {
        let sym = cl_tree.decode(reader)?;
        match sym {
            0..=15 => lengths.push(sym as u8),
            16 => {
                let prev = *lengths
                    .last()
                    .ok_or_else(|| "DEFLATE repeat code 16 with no previous length".to_string())?;
                let repeat = reader.read_bits(2)? as usize + 3;
                for _ in 0..repeat {
                    lengths.push(prev);
                }
            }
            17 => {
                let repeat = reader.read_bits(3)? as usize + 3;
                lengths.resize(lengths.len() + repeat, 0);
            }
            18 => {
                let repeat = reader.read_bits(7)? as usize + 11;
                lengths.resize(lengths.len() + repeat, 0);
            }
            _ => return Err("DEFLATE invalid code-length symbol".to_string()),
        }
    }
    if lengths.len() != total {
        return Err("DEFLATE dynamic Huffman length table overshoot".to_string());
    }
    let lit_tree = HuffmanTree::from_lengths(&lengths[..hlit])?;
    let dist_tree = HuffmanTree::from_lengths(&lengths[hlit..])?;
    Ok((lit_tree, dist_tree))
}

fn inflate_deflate_raw(compressed: &[u8], max_out: usize) -> Result<Vec<u8>, String> {
    const LEN_BASE: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EXTRA: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXTRA: [u8; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];

    let mut reader = BitReader::new(compressed);
    let mut out = Vec::new();

    loop {
        let bfinal = reader.read_bit()?;
        let btype = reader.read_bits(2)?;
        match btype {
            0 => {
                let (len, _) = reader.align_and_read_u16_pair()?;
                let new_len = out.len().saturating_add(usize::from(len));
                if new_len > max_out {
                    return Err("DEFLATE output exceeds maximum decompression budget".to_string());
                }
                let raw = reader.read_aligned_slice(usize::from(len))?;
                out.extend_from_slice(raw);
            }
            1 | 2 => {
                let (lit_tree, dist_tree) = if btype == 1 {
                    fixed_huffman_trees()?
                } else {
                    decode_dynamic_trees(&mut reader)?
                };
                loop {
                    let sym = lit_tree.decode(&mut reader)?;
                    if sym < 256 {
                        if out.len() >= max_out {
                            return Err(
                                "DEFLATE output exceeds maximum decompression budget".to_string(),
                            );
                        }
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let len_idx = usize::from(sym - 257);
                        if len_idx >= LEN_BASE.len() {
                            return Err("DEFLATE invalid length symbol".to_string());
                        }
                        let length = usize::from(LEN_BASE[len_idx])
                            + reader.read_bits(LEN_EXTRA[len_idx])? as usize;
                        let dist_sym = usize::from(dist_tree.decode(&mut reader)?);
                        if dist_sym >= DIST_BASE.len() {
                            return Err("DEFLATE invalid distance symbol".to_string());
                        }
                        let distance = usize::from(DIST_BASE[dist_sym])
                            + reader.read_bits(DIST_EXTRA[dist_sym])? as usize;
                        if distance == 0 || distance > out.len() {
                            return Err("DEFLATE invalid LZ77 back-reference distance".to_string());
                        }
                        if out.len().saturating_add(length) > max_out {
                            return Err(
                                "DEFLATE output exceeds maximum decompression budget".to_string(),
                            );
                        }
                        for _ in 0..length {
                            let b = out[out.len() - distance];
                            out.push(b);
                        }
                    }
                }
            }
            _ => return Err("DEFLATE reserved block type 3 encountered".to_string()),
        }
        if bfinal == 1 {
            break;
        }
    }
    Ok(out)
}

fn inflate_zlib(zlib_bytes: &[u8], max_out: usize) -> Result<Vec<u8>, String> {
    if zlib_bytes.len() < 6 {
        return Err("zlib stream too short".to_string());
    }
    let cmf = zlib_bytes[0];
    let flg = zlib_bytes[1];
    if (cmf & 0x0F) != 8 || (cmf >> 4) > 7 {
        return Err("zlib header unsupported compression method or window size".to_string());
    }
    if ((u16::from(cmf) << 8) | u16::from(flg)) % 31 != 0 {
        return Err("zlib header FCHECK failed".to_string());
    }
    let mut payload_start = 2usize;
    if (flg & 0x20) != 0 {
        if zlib_bytes.len() < 10 {
            return Err("zlib preset dictionary header truncated".to_string());
        }
        payload_start += 4;
    }
    let out = inflate_deflate_raw(&zlib_bytes[payload_start..], max_out)?;
    if zlib_bytes.len() >= payload_start + 4 {
        let expected_adler = u32::from_be_bytes([
            zlib_bytes[zlib_bytes.len() - 4],
            zlib_bytes[zlib_bytes.len() - 3],
            zlib_bytes[zlib_bytes.len() - 2],
            zlib_bytes[zlib_bytes.len() - 1],
        ]);
        let actual_adler = adler32(&out);
        if actual_adler != expected_adler {
            // Some PDF generators omit or pad trailing bytes after deflate stream; validate when exact 4B trailer matches
            let exact_no_pad = zlib_bytes.len() >= 4;
            if exact_no_pad && zlib_bytes.ends_with(&expected_adler.to_be_bytes()) {
                return Err(format!(
                    "zlib Adler-32 mismatch: expected {expected_adler:#010x}, got {actual_adler:#010x}"
                ));
            }
        }
    }
    Ok(out)
}

#[derive(Clone, Debug)]
struct ZipCdEntry {
    name: String,
    method: u16,
    crc32: u32,
    compressed_size: usize,
    uncompressed_size: usize,
    local_header_offset: usize,
}

fn read_u16_le(b: &[u8], off: usize) -> Result<u16, String> {
    let slice = b
        .get(off..off + 2)
        .ok_or_else(|| "ZIP truncated u16 field".to_string())?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(b: &[u8], off: usize) -> Result<u32, String> {
    let slice = b
        .get(off..off + 4)
        .ok_or_else(|| "ZIP truncated u32 field".to_string())?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn parse_zip_central_directory(bytes: &[u8]) -> Result<Vec<ZipCdEntry>, String> {
    if bytes.len() < 22 {
        return Err("input too short to be a valid ZIP archive".to_string());
    }
    let min_eocd = bytes.len().saturating_sub(22 + 65_535);
    let mut eocd_pos = None;
    let mut pos = bytes.len() - 22;
    loop {
        if bytes[pos..pos + 4] == [0x50, 0x4B, 0x05, 0x06] {
            let comment_len = usize::from(read_u16_le(bytes, pos + 20)?);
            if pos + 22 + comment_len == bytes.len() {
                eocd_pos = Some(pos);
                break;
            }
        }
        if pos == min_eocd {
            break;
        }
        pos -= 1;
    }
    let eocd = eocd_pos.ok_or_else(|| "missing ZIP End-of-Central-Directory (PK\\x05\\x06)".to_string())?;
    let total_entries = usize::from(read_u16_le(bytes, eocd + 10)?);
    let cd_size = read_u32_le(bytes, eocd + 12)? as usize;
    let cd_offset = read_u32_le(bytes, eocd + 16)? as usize;
    let cd_end = cd_offset
        .checked_add(cd_size)
        .filter(|&end| end <= eocd)
        .ok_or_else(|| "ZIP central directory bounds invalid".to_string())?;

    let mut entries = Vec::with_capacity(total_entries.min(4096));
    let mut cursor = cd_offset;
    for _ in 0..total_entries {
        if cursor + 46 > cd_end || bytes[cursor..cursor + 4] != [0x50, 0x4B, 0x01, 0x02] {
            return Err("ZIP central directory header corrupted (missing PK\\x01\\x02)".to_string());
        }
        let method = read_u16_le(bytes, cursor + 10)?;
        let crc32 = read_u32_le(bytes, cursor + 16)?;
        let compressed_size = read_u32_le(bytes, cursor + 20)? as usize;
        let uncompressed_size = read_u32_le(bytes, cursor + 24)? as usize;
        let name_len = usize::from(read_u16_le(bytes, cursor + 28)?);
        let extra_len = usize::from(read_u16_le(bytes, cursor + 30)?);
        let comment_len = usize::from(read_u16_le(bytes, cursor + 32)?);
        let local_header_offset = read_u32_le(bytes, cursor + 42)? as usize;

        let name_start = cursor + 46;
        let name_end = name_start + name_len;
        let next_cursor = name_end + extra_len + comment_len;
        if next_cursor > cd_end {
            return Err("ZIP central directory entry truncated".to_string());
        }
        let name = std::str::from_utf8(&bytes[name_start..name_end])
            .map_err(|_| "ZIP entry filename is not valid UTF-8".to_string())?
            .to_string();
        entries.push(ZipCdEntry {
            name,
            method,
            crc32,
            compressed_size,
            uncompressed_size,
            local_header_offset,
        });
        cursor = next_cursor;
    }
    Ok(entries)
}

fn extract_zip_entry(
    bytes: &[u8],
    entry: &ZipCdEntry,
    remaining_budget: &mut usize,
) -> Result<Vec<u8>, String> {
    if entry.uncompressed_size > MAX_ZIP_ENTRY_UNCOMPRESSED_BYTES
        || entry.uncompressed_size > *remaining_budget
    {
        return Err(format!(
            "ZIP entry `{}` exceeds decompression safety limit",
            entry.name
        ));
    }
    let lh = entry.local_header_offset;
    if lh + 30 > bytes.len() || bytes[lh..lh + 4] != [0x50, 0x4B, 0x03, 0x04] {
        return Err(format!(
            "ZIP entry `{}` missing valid local file header",
            entry.name
        ));
    }
    let local_name_len = usize::from(read_u16_le(bytes, lh + 26)?);
    let local_extra_len = usize::from(read_u16_le(bytes, lh + 28)?);
    let data_start = lh + 30 + local_name_len + local_extra_len;
    let data_end = data_start
        .checked_add(entry.compressed_size)
        .filter(|&end| end <= bytes.len())
        .ok_or_else(|| format!("ZIP entry `{}` data range out of bounds", entry.name))?;
    let payload = &bytes[data_start..data_end];

    let max_entry = MAX_ZIP_ENTRY_UNCOMPRESSED_BYTES.min(*remaining_budget);
    let decoded = match entry.method {
        0 => payload.to_vec(),
        8 => inflate_deflate_raw(payload, max_entry)?,
        other => {
            return Err(format!(
                "ZIP entry `{}` uses unsupported compression method {other} (expected 0=Store or 8=Deflate)",
                entry.name
            ));
        }
    };
    if entry.uncompressed_size != 0 && decoded.len() != entry.uncompressed_size {
        return Err(format!(
            "ZIP entry `{}` uncompressed length mismatch: expected {}, got {}",
            entry.name,
            entry.uncompressed_size,
            decoded.len()
        ));
    }
    let got_crc = crc32_ieee(&decoded);
    if got_crc != entry.crc32 {
        return Err(format!(
            "ZIP entry `{}` CRC-32 mismatch: expected {:#010x}, got {:#010x}",
            entry.name, entry.crc32, got_crc
        ));
    }
    *remaining_budget = remaining_budget.saturating_sub(decoded.len());
    Ok(decoded)
}

// ============================================================================
// 3. Real `%PDF-` Stream & Metadata Dictionary Extractor
// ============================================================================

fn decode_pdf_literal_string(bytes: &[u8], start_after_open_paren: usize) -> Option<(String, usize)> {
    let mut raw = Vec::new();
    let mut depth = 1usize;
    let mut i = start_after_open_paren;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' {
            i += 1;
            if i >= bytes.len() {
                break;
            }
            match bytes[i] {
                b'n' => raw.push(b'\n'),
                b'r' => raw.push(b'\r'),
                b't' => raw.push(b'\t'),
                b'b' => raw.push(0x08),
                b'f' => raw.push(0x0C),
                b'(' => raw.push(b'('),
                b')' => raw.push(b')'),
                b'\\' => raw.push(b'\\'),
                b'\r' => {
                    if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                        i += 1;
                    }
                }
                b'\n' => {}
                c if (b'0'..=b'7').contains(&c) => {
                    let mut oct = (c - b'0') as u8;
                    for _ in 0..2 {
                        if i + 1 < bytes.len() && (b'0'..=b'7').contains(&bytes[i + 1]) {
                            i += 1;
                            oct = oct.wrapping_mul(8).wrapping_add(bytes[i] - b'0');
                        } else {
                            break;
                        }
                    }
                    raw.push(oct);
                }
                other => raw.push(other),
            }
            i += 1;
            continue;
        }
        if b == b'(' {
            depth += 1;
            raw.push(b);
            i += 1;
            continue;
        }
        if b == b')' {
            depth -= 1;
            if depth == 0 {
                return Some((decode_pdf_raw_text_bytes(&raw), i + 1));
            }
            raw.push(b);
            i += 1;
            continue;
        }
        raw.push(b);
        i += 1;
    }
    None
}

fn decode_pdf_hex_string(bytes: &[u8], start_after_open_angle: usize) -> Option<(String, usize)> {
    let mut hex_digits = Vec::new();
    let mut i = start_after_open_angle;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'>' {
            if hex_digits.len() % 2 == 1 {
                hex_digits.push(b'0');
            }
            let mut raw = Vec::with_capacity(hex_digits.len() / 2);
            for pair in hex_digits.chunks_exact(2) {
                let hi = (pair[0] as char).to_digit(16)?;
                let lo = (pair[1] as char).to_digit(16)?;
                raw.push(((hi << 4) | lo) as u8);
            }
            return Some((decode_pdf_raw_text_bytes(&raw), i + 1));
        }
        if !b.is_ascii_whitespace() {
            if !(b as char).is_ascii_hexdigit() {
                return None;
            }
            hex_digits.push(b);
        }
        i += 1;
    }
    None
}

fn decode_pdf_raw_text_bytes(raw: &[u8]) -> String {
    if raw.len() >= 2 && raw[0] == 0xFE && raw[1] == 0xFF {
        let units: Vec<u16> = raw[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    match std::str::from_utf8(raw) {
        Ok(s) => s.to_string(),
        Err(_) => raw.iter().map(|&b| char::from(b)).collect(),
    }
}

fn extract_pdf_dict_string_value(bytes: &[u8], key: &[u8]) -> Option<String> {
    let mut search_from = 0usize;
    while let Some(rel) = bytes[search_from..].windows(key.len()).position(|w| w == key) {
        let pos = search_from + rel + key.len();
        search_from = pos;
        let next_non_key = bytes.get(pos).copied()?;
        if next_non_key.is_ascii_alphanumeric() || next_non_key == b'_' {
            continue;
        }
        let mut cursor = pos;
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if bytes.get(cursor) == Some(&b'(') {
            if let Some((val, _)) = decode_pdf_literal_string(bytes, cursor + 1) {
                let trimmed = val.trim().to_string();
                if !trimmed.is_empty() {
                    return Some(trimmed);
                }
            }
        } else if bytes.get(cursor) == Some(&b'<') && bytes.get(cursor + 1) != Some(&b'<') {
            if let Some((val, _)) = decode_pdf_hex_string(bytes, cursor + 1) {
                let trimmed = val.trim().to_string();
                if !trimmed.is_empty() {
                    return Some(trimmed);
                }
            }
        }
    }
    None
}

/// Extract `/Title`, `/Author`, `/Subject`, `/Creator`, and version header from `%PDF-` bytes.
pub fn extract_pdf_metadata(bytes: &[u8]) -> Result<PdfMetadata, String> {
    if !bytes.starts_with(b"%PDF-") {
        return Err("non-PDF magic bytes: expected `%PDF-` header".to_string());
    }
    let header_line_end = bytes
        .iter()
        .position(|&b| b == b'\r' || b == b'\n')
        .unwrap_or(bytes.len().min(16));
    let pdf_version = String::from_utf8_lossy(&bytes[..header_line_end.min(16)])
        .trim()
        .to_string();
    Ok(PdfMetadata {
        pdf_version,
        title: extract_pdf_dict_string_value(bytes, b"/Title"),
        author: extract_pdf_dict_string_value(bytes, b"/Author"),
        subject: extract_pdf_dict_string_value(bytes, b"/Subject"),
        creator: extract_pdf_dict_string_value(bytes, b"/Creator"),
    })
}

fn find_preceding_pdf_dict(bytes: &[u8], stream_kw_pos: usize) -> Option<&[u8]> {
    let window_start = stream_kw_pos.saturating_sub(1024);
    let prefix = &bytes[window_start..stream_kw_pos];
    let dict_start = prefix.windows(2).rposition(|w| w == b"<<")?;
    Some(&prefix[dict_start..])
}

fn parse_pdf_dict_int(dict: &[u8], key: &[u8]) -> Option<usize> {
    let pos = dict.windows(key.len()).position(|w| w == key)? + key.len();
    let mut cursor = pos;
    while cursor < dict.len() && dict[cursor].is_ascii_whitespace() {
        cursor += 1;
    }
    let start = cursor;
    while cursor < dict.len() && dict[cursor].is_ascii_digit() {
        cursor += 1;
    }
    if cursor == start {
        return None;
    }
    let num_str = std::str::from_utf8(&dict[start..cursor]).ok()?;
    let after_trimmed: Vec<u8> = dict[cursor..]
        .iter()
        .copied()
        .skip_while(u8::is_ascii_whitespace)
        .take(6)
        .collect();
    // Reject indirect reference like `/Length 12 0 R`
    if after_trimmed.first().is_some_and(u8::is_ascii_digit) {
        return None;
    }
    num_str.parse::<usize>().ok()
}

fn extract_pdf_streams(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut streams = Vec::new();
    let mut cursor = 0usize;
    let kw = b"stream";

    while cursor + kw.len() < bytes.len() {
        let Some(rel) = bytes[cursor..].windows(kw.len()).position(|w| w == kw) else {
            break;
        };
        let kw_pos = cursor + rel;
        let prev_ok = kw_pos == 0 || !bytes[kw_pos - 1].is_ascii_alphanumeric();
        let after_kw = kw_pos + kw.len();
        let eol_len = if bytes.get(after_kw..after_kw + 2) == Some(b"\r\n") {
            2
        } else if matches!(bytes.get(after_kw), Some(b'\n') | Some(b'\r')) {
            1
        } else {
            0
        };
        if !prev_ok || eol_len == 0 {
            cursor = after_kw;
            continue;
        }
        let data_start = after_kw + eol_len;
        let dict = find_preceding_pdf_dict(bytes, kw_pos);
        let declared_len = dict.and_then(|d| parse_pdf_dict_int(d, b"/Length"));

        let data_end = if let Some(len) = declared_len {
            let candidate_end = data_start.saturating_add(len);
            if candidate_end <= bytes.len() {
                let tail = &bytes[candidate_end..bytes.len().min(candidate_end + 16)];
                if tail.windows(9).any(|w| w == b"endstream") {
                    candidate_end
                } else {
                    match bytes[data_start..].windows(9).position(|w| w == b"endstream") {
                        Some(p) => data_start + p,
                        None => break,
                    }
                }
            } else {
                cursor = data_start;
                continue;
            }
        } else {
            match bytes[data_start..].windows(9).position(|w| w == b"endstream") {
                Some(p) => data_start + p,
                None => break,
            }
        };

        let raw_stream = &bytes[data_start..data_end];
        let is_image = dict.is_some_and(|d| d.windows(6).any(|w| w == b"/Image"));
        let is_flate = dict.is_some_and(|d| d.windows(12).any(|w| w == b"/FlateDecode"));
        let has_other_filter = dict.is_some_and(|d| {
            d.windows(7).any(|w| w == b"/Filter") && !is_flate
        });

        if !is_image {
            if is_flate {
                if let Ok(decoded) = inflate_zlib(raw_stream, MAX_ZIP_ENTRY_UNCOMPRESSED_BYTES) {
                    streams.push(decoded);
                } else if let Ok(decoded) = inflate_deflate_raw(raw_stream, MAX_ZIP_ENTRY_UNCOMPRESSED_BYTES) {
                    streams.push(decoded);
                }
            } else if !has_other_filter {
                streams.push(raw_stream.to_vec());
            }
        }
        cursor = data_end + 9;
    }

    streams
}

#[derive(Clone, Debug)]
enum PdfToken {
    Str(String),
    Array(Vec<PdfToken>),
    Number(f64),
    Op(String),
}

fn tokenize_pdf_content_stream(stream: &[u8]) -> Vec<PdfToken> {
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < stream.len() {
        let b = stream[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'%' {
            while i < stream.len() && stream[i] != b'\n' && stream[i] != b'\r' {
                i += 1;
            }
            continue;
        }
        if b == b'(' {
            if let Some((s, next)) = decode_pdf_literal_string(stream, i + 1) {
                tokens.push(PdfToken::Str(s));
                i = next;
            } else {
                i += 1;
            }
            continue;
        }
        if b == b'<' {
            if stream.get(i + 1) == Some(&b'<') {
                i += 2;
                continue;
            }
            if let Some((s, next)) = decode_pdf_hex_string(stream, i + 1) {
                tokens.push(PdfToken::Str(s));
                i = next;
            } else {
                i += 1;
            }
            continue;
        }
        if b == b'>' {
            if stream.get(i + 1) == Some(&b'>') {
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if b == b'[' {
            let mut inner = Vec::new();
            i += 1;
            while i < stream.len() && stream[i] != b']' {
                let ib = stream[i];
                if ib.is_ascii_whitespace() {
                    i += 1;
                } else if ib == b'(' {
                    if let Some((s, next)) = decode_pdf_literal_string(stream, i + 1) {
                        inner.push(PdfToken::Str(s));
                        i = next;
                    } else {
                        i += 1;
                    }
                } else if ib == b'<' {
                    if let Some((s, next)) = decode_pdf_hex_string(stream, i + 1) {
                        inner.push(PdfToken::Str(s));
                        i = next;
                    } else {
                        i += 1;
                    }
                } else if ib.is_ascii_digit() || ib == b'-' || ib == b'+' || ib == b'.' {
                    let start = i;
                    i += 1;
                    while i < stream.len()
                        && (stream[i].is_ascii_digit() || stream[i] == b'.')
                    {
                        i += 1;
                    }
                    if let Ok(num) = std::str::from_utf8(&stream[start..i])
                        .unwrap_or("")
                        .parse::<f64>()
                    {
                        inner.push(PdfToken::Number(num));
                    }
                } else {
                    i += 1;
                }
            }
            if i < stream.len() && stream[i] == b']' {
                i += 1;
            }
            tokens.push(PdfToken::Array(inner));
            continue;
        }
        if b == b'/' {
            let start = i;
            i += 1;
            while i < stream.len()
                && !stream[i].is_ascii_whitespace()
                && !b"()<>[]{}/%".contains(&stream[i])
            {
                i += 1;
            }
            let op = String::from_utf8_lossy(&stream[start..i]).to_string();
            tokens.push(PdfToken::Op(op));
            continue;
        }
        if b.is_ascii_digit() || b == b'-' || b == b'+' || b == b'.' {
            let start = i;
            let mut end = i + 1;
            while end < stream.len() && (stream[end].is_ascii_digit() || stream[end] == b'.') {
                end += 1;
            }
            let s = std::str::from_utf8(&stream[start..end]).unwrap_or("");
            if let Ok(num) = s.parse::<f64>() {
                tokens.push(PdfToken::Number(num));
                i = end;
                continue;
            }
        }
        let start = i;
        while i < stream.len()
            && !stream[i].is_ascii_whitespace()
            && !b"()<>[]{}/%".contains(&stream[i])
        {
            i += 1;
        }
        if i > start {
            let op = String::from_utf8_lossy(&stream[start..i]).to_string();
            tokens.push(PdfToken::Op(op));
        } else {
            i += 1;
        }
    }
    tokens
}

fn extract_bt_et_lines_from_stream(stream: &[u8]) -> Vec<String> {
    let tokens = tokenize_pdf_content_stream(stream);
    let mut lines = Vec::new();
    let mut in_text_obj = false;
    let mut current_line = String::new();
    let mut stack: Vec<PdfToken> = Vec::new();

    for tok in tokens {
        match tok {
            PdfToken::Op(op) => {
                match op.as_str() {
                    "BT" => {
                        in_text_obj = true;
                        current_line.clear();
                        stack.clear();
                    }
                    "ET" => {
                        if in_text_obj {
                            let t = current_line.trim().to_string();
                            if !t.is_empty() {
                                lines.push(t);
                            }
                            current_line.clear();
                            in_text_obj = false;
                        }
                        stack.clear();
                    }
                    "Tj" if in_text_obj => {
                        if let Some(PdfToken::Str(s)) = stack.pop() {
                            current_line.push_str(&s);
                        }
                        stack.clear();
                    }
                    "'" if in_text_obj => {
                        let t = current_line.trim().to_string();
                        if !t.is_empty() {
                            lines.push(t);
                        }
                        current_line.clear();
                        if let Some(PdfToken::Str(s)) = stack.pop() {
                            current_line.push_str(&s);
                        }
                        stack.clear();
                    }
                    "\"" if in_text_obj => {
                        let t = current_line.trim().to_string();
                        if !t.is_empty() {
                            lines.push(t);
                        }
                        current_line.clear();
                        if let Some(PdfToken::Str(s)) = stack.pop() {
                            current_line.push_str(&s);
                        }
                        stack.clear();
                    }
                    "TJ" if in_text_obj => {
                        if let Some(PdfToken::Array(elems)) = stack.pop() {
                            for el in elems {
                                match el {
                                    PdfToken::Str(s) => current_line.push_str(&s),
                                    PdfToken::Number(kern) => {
                                        if kern <= -150.0 && !current_line.ends_with(' ') {
                                            current_line.push(' ');
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                        stack.clear();
                    }
                    "Td" | "TD" if in_text_obj => {
                        let dy = match stack.pop() {
                            Some(PdfToken::Number(v)) => v,
                            _ => 0.0,
                        };
                        let _dx = stack.pop();
                        if dy.abs() > 0.01 && !current_line.trim().is_empty() {
                            lines.push(current_line.trim().to_string());
                            current_line.clear();
                        }
                        stack.clear();
                    }
                    "T*" | "Tm" if in_text_obj => {
                        if !current_line.trim().is_empty() {
                            lines.push(current_line.trim().to_string());
                            current_line.clear();
                        }
                        stack.clear();
                    }
                    _ => {
                        stack.clear();
                    }
                }
            }
            other => {
                if in_text_obj {
                    stack.push(other);
                }
            }
        }
    }
    lines
}

fn extract_pdf_internal(
    bytes: &[u8],
    source_uri: &str,
    default_track: &str,
    default_license: &str,
) -> Result<(Vec<IngestedClaimRecord>, Vec<UncertainResidualRecord>), String> {
    let meta = extract_pdf_metadata(bytes)?;
    let streams = extract_pdf_streams(bytes);
    let mut text_lines = Vec::new();
    for s in &streams {
        text_lines.extend(extract_bt_et_lines_from_stream(s));
    }

    // Fallback for bare PDF fragments containing BT...ET outside `stream ... endstream`
    if text_lines.is_empty() && bytes.windows(2).any(|w| w == b"BT") {
        text_lines.extend(extract_bt_et_lines_from_stream(bytes));
    }

    let default_cite = normalize_citation_iri(source_uri);
    let mut claims = Vec::new();
    let mut residuals = Vec::new();

    if meta.title.is_some() || meta.author.is_some() || meta.subject.is_some() {
        let mut parts = Vec::new();
        if let Some(t) = &meta.title {
            parts.push(format!("Title={t}"));
        }
        if let Some(a) = &meta.author {
            parts.push(format!("Author={a}"));
        }
        if let Some(s) = &meta.subject {
            parts.push(format!("Subject={s}"));
        }
        let statement = format!("PDF Metadata ({}): {}", meta.pdf_version, parts.join("; "));
        claims.push(build_claim_record(
            1,
            None,
            statement,
            default_track,
            default_license,
            default_cite.clone(),
            Some(1),
            None,
            None,
            false,
        ));
    }

    for (idx, line) in text_lines.iter().enumerate() {
        let clean = line.trim();
        if clean.is_empty() {
            continue;
        }
        if is_uncertain_statement(clean) {
            residuals.push(UncertainResidualRecord {
                line_number: idx + 1,
                byte_span: [0, clean.len()],
                raw_statement: clean.to_string(),
                reason: "Uncertain PDF text object isolated to RejectedUncertainResiduals"
                    .to_string(),
            });
            continue;
        }
        let cite = extract_inline_citation(clean, &default_cite);
        let next_idx = claims.len() + 1;
        claims.push(build_claim_record(
            next_idx,
            None,
            clean.to_string(),
            default_track,
            default_license,
            cite,
            Some(idx + 1),
            None,
            None,
            false,
        ));
    }

    if claims.is_empty() && residuals.is_empty() {
        return Err(
            "PDF contains no extractable BT..ET text streams or /Title /Author metadata"
                .to_string(),
        );
    }
    Ok((claims, residuals))
}

/// Real `%PDF-` stream text extractor parsing `BT ... ET` text objects (`Tj`/`TJ`)
/// and `/Title`/`/Author` metadata dictionary (failing closed on non-PDF magic).
pub fn extract_claims_from_pdf_bytes(
    bytes: &[u8],
    source_uri: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    let (claims, _) = extract_pdf_internal(bytes, source_uri, DEFAULT_TRACK, DEFAULT_SPDX_LICENSE)?;
    Ok(claims)
}

// ============================================================================
// 4. Real ZIP/OOXML Extractor (DOCX, PPTX, XLSX)
// ============================================================================

fn unescape_xml_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp..];
        if let Some(semi) = after.find(';') {
            let entity = &after[1..semi];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                num if num.starts_with("#x") || num.starts_with("#X") => {
                    u32::from_str_radix(&num[2..], 16).ok().and_then(char::from_u32)
                }
                num if num.starts_with('#') => num[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &rest[amp + 1..];
    }
    out.push_str(rest);
    out
}

fn strip_xml_tags_to_lines(xml: &str, block_end_tags: &[&str], cell_end_tags: &[&str]) -> Vec<String> {
    let mut buf = String::new();
    let mut in_tag = false;
    let mut in_comment = false;
    let mut in_cdata = false;
    let mut in_deleted_rev = false;
    let mut tag_buf = String::new();
    let bytes = xml.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if in_comment {
            if bytes[i..].starts_with(b"-->") {
                in_comment = false;
                i += 3;
            } else {
                i += 1;
            }
            continue;
        }
        if in_cdata {
            if bytes[i..].starts_with(b"]]>") {
                in_cdata = false;
                i += 3;
            } else {
                let ch = xml[i..].chars().next().unwrap();
                if !in_deleted_rev {
                    buf.push(ch);
                }
                i += ch.len_utf8();
            }
            continue;
        }
        if !in_tag {
            if bytes[i..].starts_with(b"<!--") {
                in_comment = true;
                i += 4;
            } else if bytes[i..].starts_with(b"<![CDATA[") {
                in_cdata = true;
                i += 9;
            } else if bytes[i] == b'<' {
                in_tag = true;
                tag_buf.clear();
                i += 1;
            } else {
                let ch = xml[i..].chars().next().unwrap();
                if !in_deleted_rev {
                    buf.push(ch);
                }
                i += ch.len_utf8();
            }
        } else if bytes[i] == b'>' {
            in_tag = false;
            let tag_trimmed = tag_buf.trim();
            let tag_name = tag_trimmed
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_end_matches('/');
            if tag_name == "w:delText" {
                in_deleted_rev = !tag_trimmed.ends_with('/');
            } else if tag_name == "/w:delText" {
                in_deleted_rev = false;
            } else if block_end_tags.contains(&tag_name)
                || tag_name == "w:br"
                || tag_name == "w:cr"
                || tag_name == "a:br"
            {
                buf.push('\n');
            } else if cell_end_tags.contains(&tag_name) {
                if !buf.ends_with('\n') && !buf.ends_with(" | ") {
                    buf.push_str(" | ");
                }
            } else if tag_name == "w:tab" || tag_name == "a:tab" {
                buf.push(' ');
            }
            i += 1;
        } else {
            let ch = xml[i..].chars().next().unwrap();
            tag_buf.push(ch);
            i += ch.len_utf8();
        }
    }

    unescape_xml_entities(&buf)
        .lines()
        .map(|l| l.trim().trim_matches('|').trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

fn parse_xlsx_shared_strings(xml: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut cursor = 0usize;
    while let Some(si_rel) = xml[cursor..].find("<si") {
        let si_start = cursor + si_rel;
        let Some(gt) = xml[si_start..].find('>') else {
            break;
        };
        let body_start = si_start + gt + 1;
        let Some(si_end_rel) = xml[body_start..].find("</si>") else {
            break;
        };
        let inner = &xml[body_start..body_start + si_end_rel];
        let lines = strip_xml_tags_to_lines(inner, &[], &[]);
        items.push(lines.join(" "));
        cursor = body_start + si_end_rel + 5;
    }
    items
}

fn extract_xml_tag_text(fragment: &str, open_prefix: &str, close_tag: &str) -> Option<String> {
    let start = fragment.find(open_prefix)?;
    let gt = fragment[start..].find('>')? + start + 1;
    let end = fragment[gt..].find(close_tag)? + gt;
    let raw = strip_xml_tags_to_lines(&fragment[gt..end], &[], &[]).join(" ");
    Some(raw)
}

fn extract_xlsx_worksheet_rows(xml: &str, shared_strings: &[String]) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut cursor = 0usize;
    while let Some(row_rel) = xml[cursor..].find("<row") {
        let row_start = cursor + row_rel;
        let Some(row_gt) = xml[row_start..].find('>') else {
            break;
        };
        if xml[row_start..row_start + row_gt].ends_with('/') {
            cursor = row_start + row_gt + 1;
            continue;
        }
        let body_start = row_start + row_gt + 1;
        let Some(row_end_rel) = xml[body_start..].find("</row>") else {
            break;
        };
        let row_body = &xml[body_start..body_start + row_end_rel];
        let mut cells = Vec::new();
        let mut c_cursor = 0usize;
        while let Some(c_rel) = row_body[c_cursor..].find("<c") {
            let c_start = c_cursor + c_rel;
            let next_after_c = row_body.as_bytes().get(c_start + 2).copied();
            if next_after_c.is_some_and(|b| b != b' ' && b != b'>' && b != b'/') {
                c_cursor = c_start + 2;
                continue;
            }
            let Some(c_gt) = row_body[c_start..].find('>') else {
                break;
            };
            let c_header = &row_body[c_start..c_start + c_gt];
            if c_header.ends_with('/') {
                c_cursor = c_start + c_gt + 1;
                continue;
            }
            let c_body_start = c_start + c_gt + 1;
            let Some(c_end_rel) = row_body[c_body_start..].find("</c>") else {
                break;
            };
            let c_body = &row_body[c_body_start..c_body_start + c_end_rel];
            let is_shared = c_header.contains("t=\"s\"") || c_header.contains("t='s'");
            let is_inline = c_header.contains("t=\"inlineStr\"") || c_header.contains("t='inlineStr'");
            let cell_val = if is_inline {
                extract_xml_tag_text(c_body, "<t", "</t>")
            } else if let Some(v) = extract_xml_tag_text(c_body, "<v", "</v>") {
                if is_shared {
                    v.trim()
                        .parse::<usize>()
                        .ok()
                        .and_then(|idx| shared_strings.get(idx).cloned())
                        .or(Some(v))
                } else {
                    Some(v)
                }
            } else {
                None
            };
            if let Some(val) = cell_val {
                let t = val.trim().to_string();
                if !t.is_empty() {
                    cells.push(t);
                }
            }
            c_cursor = c_body_start + c_end_rel + 4;
        }
        if !cells.is_empty() {
            rows.push(cells);
        }
        cursor = body_start + row_end_rel + 6;
    }
    rows
}

fn slide_number_key(name: &str) -> (usize, String) {
    let digits: String = name
        .rsplit('/')
        .next()
        .unwrap_or(name)
        .chars()
        .filter(char::is_ascii_digit)
        .collect();
    let num = digits.parse::<usize>().unwrap_or(usize::MAX);
    (num, name.to_string())
}

fn extract_ooxml_internal(
    bytes: &[u8],
    source_uri: &str,
    default_track: &str,
    default_license: &str,
) -> Result<(Vec<IngestedClaimRecord>, Vec<UncertainResidualRecord>, SourceModality), String> {
    let cd_entries = parse_zip_central_directory(bytes)?;
    let mut budget = MAX_ZIP_TOTAL_UNCOMPRESSED_BYTES;

    let has_docx = cd_entries.iter().any(|e| e.name == "word/document.xml");
    let mut slide_entries: Vec<&ZipCdEntry> = cd_entries
        .iter()
        .filter(|e| e.name.starts_with("ppt/slides/slide") && e.name.ends_with(".xml"))
        .collect();
    slide_entries.sort_by_key(|e| slide_number_key(&e.name));
    let has_pptx = !slide_entries.is_empty();
    let shared_strings_entry = cd_entries.iter().find(|e| e.name == "xl/sharedStrings.xml");
    let mut sheet_entries: Vec<&ZipCdEntry> = cd_entries
        .iter()
        .filter(|e| e.name.starts_with("xl/worksheets/sheet") && e.name.ends_with(".xml"))
        .collect();
    sheet_entries.sort_by_key(|e| slide_number_key(&e.name));
    let has_xlsx = shared_strings_entry.is_some() || !sheet_entries.is_empty();

    if !has_docx && !has_pptx && !has_xlsx {
        return Err(
            "ZIP archive is not a recognized OOXML document (missing word/document.xml, ppt/slides/slide*.xml, or xl/sharedStrings.xml)"
                .to_string(),
        );
    }

    let default_cite = normalize_citation_iri(source_uri);
    let mut lines = Vec::new();
    let modality;

    if has_docx {
        modality = SourceModality::OoxmlDocx;
        let doc_entry = cd_entries
            .iter()
            .find(|e| e.name == "word/document.xml")
            .ok_or_else(|| "DOCX missing word/document.xml".to_string())?;
        let xml_bytes = extract_zip_entry(bytes, doc_entry, &mut budget)?;
        let xml = std::str::from_utf8(&xml_bytes)
            .map_err(|_| "word/document.xml is not valid UTF-8".to_string())?;
        lines.extend(strip_xml_tags_to_lines(
            xml,
            &["/w:p", "/w:tr"],
            &["/w:tc"],
        ));
        for extra in &cd_entries {
            if (extra.name.starts_with("word/header") || extra.name.starts_with("word/footer") || extra.name == "word/footnotes.xml")
                && extra.name.ends_with(".xml")
            {
                let eb = extract_zip_entry(bytes, extra, &mut budget)?;
                if let Ok(exml) = std::str::from_utf8(&eb) {
                    lines.extend(strip_xml_tags_to_lines(exml, &["/w:p", "/w:tr"], &["/w:tc"]));
                }
            }
        }
    } else if has_pptx {
        modality = SourceModality::OoxmlPptx;
        for (idx, slide) in slide_entries.iter().enumerate() {
            let xml_bytes = extract_zip_entry(bytes, slide, &mut budget)?;
            let xml = std::str::from_utf8(&xml_bytes)
                .map_err(|_| format!("{} is not valid UTF-8", slide.name))?;
            let slide_lines = strip_xml_tags_to_lines(xml, &["/a:p", "/p:txBody"], &["/a:tc"]);
            for sl in slide_lines {
                lines.push(format!("[Slide {}] {sl}", idx + 1));
            }
        }
    } else {
        modality = SourceModality::OoxmlXlsx;
        let shared = if let Some(ss) = shared_strings_entry {
            let ss_bytes = extract_zip_entry(bytes, ss, &mut budget)?;
            let ss_xml = std::str::from_utf8(&ss_bytes)
                .map_err(|_| "xl/sharedStrings.xml is not valid UTF-8".to_string())?;
            parse_xlsx_shared_strings(ss_xml)
        } else {
            Vec::new()
        };

        let mut sheet_rows_total = Vec::new();
        for sheet in &sheet_entries {
            let sh_bytes = extract_zip_entry(bytes, sheet, &mut budget)?;
            let sh_xml = std::str::from_utf8(&sh_bytes)
                .map_err(|_| format!("{} is not valid UTF-8", sheet.name))?;
            sheet_rows_total.extend(extract_xlsx_worksheet_rows(sh_xml, &shared));
        }

        if !sheet_rows_total.is_empty() {
            let headers = if sheet_rows_total.len() >= 2 && is_header_row(&sheet_rows_total[0]) {
                Some(sheet_rows_total[0].clone())
            } else {
                None
            };
            let start_idx = usize::from(headers.is_some());
            for row in &sheet_rows_total[start_idx..] {
                if let Some(hdrs) = &headers {
                    let pairs: Vec<String> = row
                        .iter()
                        .enumerate()
                        .map(|(i, val)| {
                            let h = hdrs.get(i).map(String::as_str).unwrap_or("col");
                            format!("{h}={val}")
                        })
                        .collect();
                    lines.push(pairs.join(", "));
                } else {
                    lines.push(row.join(", "));
                }
            }
        } else {
            lines.extend(shared.into_iter().filter(|s| !s.trim().is_empty()));
        }
    }

    let mut claims = Vec::new();
    let mut residuals = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        let clean = line.trim();
        if clean.is_empty() {
            continue;
        }
        if is_uncertain_statement(clean) {
            residuals.push(UncertainResidualRecord {
                line_number: idx + 1,
                byte_span: [0, clean.len()],
                raw_statement: clean.to_string(),
                reason: "Uncertain OOXML statement isolated to RejectedUncertainResiduals"
                    .to_string(),
            });
            continue;
        }
        let cite = extract_inline_citation(clean, &default_cite);
        let next_idx = claims.len() + 1;
        claims.push(build_claim_record(
            next_idx,
            None,
            clean.to_string(),
            default_track,
            default_license,
            cite,
            Some(idx + 1),
            None,
            None,
            false,
        ));
    }

    if claims.is_empty() && residuals.is_empty() {
        return Err("OOXML archive yielded zero extractable text claims".to_string());
    }
    Ok((claims, residuals, modality))
}

/// Real ZIP/OOXML parser reading `word/document.xml` (DOCX), `ppt/slides/slide*.xml` (PPTX),
/// or `xl/sharedStrings.xml` (+ worksheets) (XLSX) and stripping XML tags into structured claims.
pub fn extract_claims_from_ooxml_zip(
    bytes: &[u8],
    source_uri: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    let (claims, _, _) =
        extract_ooxml_internal(bytes, source_uri, DEFAULT_TRACK, DEFAULT_SPDX_LICENSE)?;
    Ok(claims)
}

// ============================================================================
// 5. Real `.q42` Volume & Turtle/N3 Extractor
// ============================================================================

fn decode_q42_object_term(lex: &Q42LexMmap<'_>, hash: u64) -> String {
    if let Some(term) = lex.lookup_owned(hash) {
        return term;
    }
    let tag = hash >> 60;
    let payload = hash & 0x0FFF_FFFF_FFFF_FFFF;
    match tag {
        0b001 => payload.to_string(),
        0b011 => ((payload & 1) != 0).to_string(),
        _ => format!("urn:qualia:q42:hash:{hash:016x}"),
    }
}

fn extract_claims_from_q42_binary(
    bytes: &[u8],
    source_uri: &str,
    default_track: &str,
    default_license: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    let receipt = verify_story_q42_volume(bytes, None)
        .map_err(|e| format!("Q42 volume verification failed: {e}"))?;
    if receipt.quin_count == 0 {
        return Err("Q42 volume contains zero verified NQuin records".to_string());
    }

    let vol = Q42RangeVolume::open(OpfsSliceRangeSource::new(bytes))
        .map_err(|e| format!("Q42 range volume open failed: {e}"))?;
    let hdr = vol.header();
    let lex_start = hdr.lex_offset as usize;
    let lex_end = lex_start
        .checked_add(hdr.lex_length as usize)
        .ok_or_else(|| "Q42 lexicon bounds overflow".to_string())?;
    let lex_slice = bytes
        .get(lex_start..lex_end)
        .ok_or_else(|| "Q42 lexicon slice out of bounds".to_string())?;
    let lex = Q42LexMmap::from_bytes(lex_slice)
        .map_err(|e| format!("Q42 lexicon decode failed: {e}"))?;

    let slice_reader =
        WasmSliceQ42Reader::open(bytes).map_err(|e| format!("Q42 reader open failed: {e}"))?;
    let quins = slice_reader
        .collect_all_quins()
        .map_err(|e| format!("Q42 quin collection failed: {e}"))?;

    let default_cite = normalize_citation_iri(source_uri);
    let mut resolved_triples: Vec<(String, String, String, String)> = Vec::with_capacity(quins.len());
    for q in &quins {
        let s = lex
            .lookup_owned(q.subject)
            .unwrap_or_else(|| format!("urn:qualia:q42:hash:{:016x}", q.subject));
        let p = lex
            .lookup_owned(q.predicate)
            .unwrap_or_else(|| format!("urn:qualia:q42:hash:{:016x}", q.predicate));
        let o = decode_q42_object_term(&lex, q.object);
        let c = lex
            .lookup_owned(q.context)
            .unwrap_or_else(|| format!("urn:qualia:q42:hash:{:016x}", q.context));
        resolved_triples.push((s, p, o, c));
    }

    const STORY_HAS_CONCEPT: &str = "https://qualiadb.org/ontology/synth-story-bible#hasConceptNode";
    const STORY_PARENT: &str = "https://qualiadb.org/ontology/synth-story-bible#derivedFromConcept";
    const STORY_CITE: &str = "https://qualiadb.org/ontology/synth-story-bible#primaryCitation";
    const STORY_LIC: &str = "https://qualiadb.org/ontology/synth-story-bible#licenseRegime";
    const STORY_SANCTUARY: &str = "https://qualiadb.org/ontology/synth-story-bible#sanctuarySphere";
    const QUDT_PRED: &str = "http://qudt.org/schema/qudt/unit";
    const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";

    let is_story_concept_dag = resolved_triples.iter().any(|(_, p, _, _)| p == STORY_HAS_CONCEPT);
    let mut claims = Vec::new();

    if is_story_concept_dag {
        let mut concept_order: Vec<String> = Vec::new();
        let mut by_subject: BTreeMap<String, Vec<(String, String, String)>> = BTreeMap::new();
        for (s, p, o, c) in &resolved_triples {
            if p == STORY_HAS_CONCEPT && !concept_order.contains(o) {
                concept_order.push(o.clone());
            }
            by_subject
                .entry(s.clone())
                .or_default()
                .push((p.clone(), o.clone(), c.clone()));
        }

        for (idx0, concept_iri) in concept_order.iter().enumerate() {
            let facts = by_subject.get(concept_iri).map(Vec::as_slice).unwrap_or(&[]);
            let mut track = default_track.to_string();
            let mut license = default_license.to_string();
            let mut citation = default_cite.clone();
            let mut qudt_unit: Option<String> = None;
            let mut parents = Vec::new();
            let mut branch: Option<String> = None;
            let mut tainted = receipt.sanctuary_flagged;

            for (p, o, c) in facts {
                if c.ends_with(":branch:A") {
                    branch = Some("A".to_string());
                } else if c.ends_with(":branch:B") {
                    branch = Some("B".to_string());
                }
                if p == RDF_TYPE {
                    if o.ends_with("#EmpiricalClaim") {
                        track = "Empirical".to_string();
                    } else if o.ends_with("#AllegoricalClaim") {
                        track = "Allegorical".to_string();
                    } else if o.ends_with("#CulturalTraditionClaim") {
                        track = "CulturalTradition".to_string();
                    } else if o.ends_with("#FictionalClaim") {
                        track = "Fictional".to_string();
                    } else if o.ends_with("#PromotionalClaim") {
                        track = "Promotional".to_string();
                    }
                } else if p == STORY_CITE {
                    citation = o.clone();
                } else if p == QUDT_PRED {
                    qudt_unit = Some(o.clone());
                } else if p == STORY_PARENT {
                    parents.push(
                        o.strip_prefix("urn:qualia:story:concept:")
                            .unwrap_or(o)
                            .to_string(),
                    );
                } else if p == STORY_LIC {
                    license = o
                        .strip_prefix("urn:qualia:license:")
                        .unwrap_or(default_license)
                        .to_string();
                    if license == "UPSTREAM-PERMISSIVE" {
                        license = "CC-BY-4.0".to_string();
                    } else if license == "UNATTRIBUTED" {
                        license = default_license.to_string();
                    }
                } else if p == STORY_SANCTUARY || o.contains("Selfhood") {
                    tainted = true;
                }
            }

            let short_id = concept_iri
                .strip_prefix("urn:qualia:story:concept:")
                .unwrap_or(concept_iri)
                .to_string();
            let unit_label = qudt_unit.as_deref().unwrap_or("none");
            let statement = format!(
                "Q42 Concept `{short_id}` ({track}, unit={unit_label}, cite={citation})"
            );
            claims.push(IngestedClaimRecord {
                id: short_id,
                statement,
                track,
                spdx_license: license,
                citation_uri: Some(citation),
                mandatory_core_causal: idx0 == 0,
                quantitative_claim: qudt_unit.is_some(),
                sanctuary_tainted_local_only: tainted,
                parent_ids: parents,
                byte_span: None,
                line_number: Some(idx0 + 1),
                qudt_unit_iri: qudt_unit,
                branch,
            });
        }
    } else {
        for (idx0, (s, p, o, c)) in resolved_triples.iter().enumerate() {
            let combined = format!("{s} {p} {o} {c}");
            let explicit_unit = if p == QUDT_PRED {
                Some(o.clone())
            } else {
                detect_qudt_unit_iri(&combined)
            };
            let cite = if is_valid_iri_syntax(s) {
                s.clone()
            } else {
                default_cite.clone()
            };
            let tainted = receipt.sanctuary_flagged || detect_sanctuary_flag(&combined);
            claims.push(build_claim_record(
                idx0 + 1,
                None,
                format!("Q42 Triple: <{s}> <{p}> <{o}> [graph <{c}>]"),
                default_track,
                default_license,
                cite,
                Some(idx0 + 1),
                None,
                explicit_unit,
                tainted,
            ));
        }
    }

    if claims.is_empty() {
        return Err("verified Q42 volume produced zero semantic claims".to_string());
    }
    Ok(claims)
}

#[derive(Clone, Debug)]
enum RdfTok {
    Iri(String),
    Prefixed(String, String),
    Literal(String),
    KeywordA,
    Semi,
    Comma,
    Dot,
    Implies,
    LBrace,
    RBrace,
}

fn expand_turtle_term(
    tok: &RdfTok,
    prefixes: &HashMap<String, String>,
    base_iri: &str,
) -> Option<String> {
    match tok {
        RdfTok::Iri(raw) => {
            if is_valid_iri_syntax(raw) {
                Some(raw.clone())
            } else if !base_iri.is_empty() {
                let base_dir = base_iri
                    .rfind('/')
                    .map(|idx| &base_iri[..=idx])
                    .unwrap_or(base_iri);
                Some(format!("{base_dir}{raw}"))
            } else {
                Some(raw.clone())
            }
        }
        RdfTok::Prefixed(pfx, local) => {
            if let Some(ns) = prefixes.get(pfx) {
                Some(format!("{ns}{local}"))
            } else {
                Some(format!("{pfx}:{local}"))
            }
        }
        RdfTok::Literal(s) => Some(s.clone()),
        RdfTok::KeywordA => Some("http://www.w3.org/1999/02/22-rdf-syntax-ns#type".to_string()),
        _ => None,
    }
}

fn tokenize_n3_turtle(input: &str) -> Result<(HashMap<String, String>, String, Vec<RdfTok>), String> {
    let mut prefixes = HashMap::new();
    let mut base_iri = String::new();
    let mut tokens = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'#' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'<' {
            let start = i + 1;
            let Some(end_rel) = input[start..].find('>') else {
                return Err("unterminated <IRI> in Turtle/N3".to_string());
            };
            let iri = input[start..start + end_rel].to_string();
            tokens.push(RdfTok::Iri(iri));
            i = start + end_rel + 1;
            continue;
        }
        if b == b'"' {
            let triple_quote = bytes[i..].starts_with(b"\"\"\"");
            let mut lit = String::new();
            if triple_quote {
                i += 3;
                while i < bytes.len() && !bytes[i..].starts_with(b"\"\"\"") {
                    let ch = input[i..].chars().next().unwrap();
                    lit.push(ch);
                    i += ch.len_utf8();
                }
                if !bytes[i..].starts_with(b"\"\"\"") {
                    return Err("unterminated \"\"\" multiline literal in Turtle/N3".to_string());
                }
                i += 3;
            } else {
                i += 1;
                let mut closed = false;
                while i < bytes.len() {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        i += 1;
                        let ch = match bytes[i] {
                            b'n' => '\n',
                            b'r' => '\r',
                            b't' => '\t',
                            other => char::from(other),
                        };
                        lit.push(ch);
                        i += 1;
                        continue;
                    }
                    if bytes[i] == b'"' {
                        closed = true;
                        i += 1;
                        break;
                    }
                    let ch = input[i..].chars().next().unwrap();
                    lit.push(ch);
                    i += ch.len_utf8();
                }
                if !closed {
                    return Err("unterminated quoted literal in Turtle/N3".to_string());
                }
            }
            // Optional @lang or ^^datatype
            if bytes.get(i) == Some(&b'@') {
                i += 1;
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-')
                {
                    i += 1;
                }
            } else if bytes[i..].starts_with(b"^^") {
                i += 2;
                if bytes.get(i) == Some(&b'<') {
                    if let Some(end_rel) = input[i + 1..].find('>') {
                        i = i + 1 + end_rel + 1;
                    }
                } else {
                    while i < bytes.len()
                        && !bytes[i].is_ascii_whitespace()
                        && !b";,.".contains(&bytes[i])
                    {
                        i += 1;
                    }
                }
            }
            tokens.push(RdfTok::Literal(lit));
            continue;
        }
        if bytes[i..].starts_with(b"=>") {
            tokens.push(RdfTok::Implies);
            i += 2;
            continue;
        }
        match b {
            b';' => {
                tokens.push(RdfTok::Semi);
                i += 1;
                continue;
            }
            b',' => {
                tokens.push(RdfTok::Comma);
                i += 1;
                continue;
            }
            b'.' => {
                // Only statement dot if not inside decimal literal like 3.4
                let prev_digit = i > 0 && bytes[i - 1].is_ascii_digit();
                let next_digit = bytes.get(i + 1).is_some_and(u8::is_ascii_digit);
                if !(prev_digit && next_digit) {
                    tokens.push(RdfTok::Dot);
                    i += 1;
                    continue;
                }
            }
            b'{' => {
                tokens.push(RdfTok::LBrace);
                i += 1;
                continue;
            }
            b'}' => {
                tokens.push(RdfTok::RBrace);
                i += 1;
                continue;
            }
            _ => {}
        }

        let start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && !b";,{}<>\"#".contains(&bytes[i])
        {
            if bytes[i] == b'.' {
                let prev_digit = i > start && bytes[i - 1].is_ascii_digit();
                let next_digit = bytes.get(i + 1).is_some_and(u8::is_ascii_digit);
                if !(prev_digit && next_digit) {
                    break;
                }
            }
            i += 1;
        }
        let word = &input[start..i];
        if word.eq_ignore_ascii_case("@prefix") || word.eq_ignore_ascii_case("PREFIX") {
            let is_at = word.starts_with('@');
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            let p_start = i;
            while i < bytes.len() && bytes[i] != b':' && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            let pfx = input[p_start..i].to_string();
            if bytes.get(i) == Some(&b':') {
                i += 1;
            }
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if bytes.get(i) == Some(&b'<') {
                let ns_start = i + 1;
                let ns_end = input[ns_start..]
                    .find('>')
                    .ok_or_else(|| "unterminated @prefix IRI".to_string())?;
                prefixes.insert(pfx, input[ns_start..ns_start + ns_end].to_string());
                i = ns_start + ns_end + 1;
            }
            if is_at {
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                if bytes.get(i) == Some(&b'.') {
                    i += 1;
                }
            }
            continue;
        }
        if word.eq_ignore_ascii_case("@base") || word.eq_ignore_ascii_case("BASE") {
            let is_at = word.starts_with('@');
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if bytes.get(i) == Some(&b'<') {
                let b_start = i + 1;
                let b_end = input[b_start..]
                    .find('>')
                    .ok_or_else(|| "unterminated @base IRI".to_string())?;
                base_iri = input[b_start..b_start + b_end].to_string();
                i = b_start + b_end + 1;
            }
            if is_at {
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                if bytes.get(i) == Some(&b'.') {
                    i += 1;
                }
            }
            continue;
        }

        if word == "a" {
            tokens.push(RdfTok::KeywordA);
        } else if let Some((pfx, local)) = word.split_once(':') {
            tokens.push(RdfTok::Prefixed(pfx.to_string(), local.to_string()));
        } else {
            tokens.push(RdfTok::Literal(word.to_string()));
        }
    }

    Ok((prefixes, base_iri, tokens))
}

fn extract_claims_from_n3_turtle(
    bytes: &[u8],
    source_uri: &str,
    default_track: &str,
    default_license: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    let raw = std::str::from_utf8(bytes)
        .map_err(|e| format!("Turtle/N3 input is not valid UTF-8: {e}"))?;
    let text = raw.strip_prefix('\u{FEFF}').unwrap_or(raw);
    let (prefixes, base_iri, tokens) = tokenize_n3_turtle(text)?;
    let default_cite = normalize_citation_iri(source_uri);

    let mut triples: Vec<(String, String, String)> = Vec::new();
    let mut i = 0usize;
    let mut cur_subj: Option<String> = None;
    let mut cur_pred: Option<String> = None;
    let mut formula_depth = 0usize;
    let mut rule_buf: Vec<String> = Vec::new();

    while i < tokens.len() {
        match &tokens[i] {
            RdfTok::LBrace => {
                formula_depth += 1;
                rule_buf.push("{".to_string());
                i += 1;
            }
            RdfTok::RBrace => {
                formula_depth = formula_depth.saturating_sub(1);
                rule_buf.push("}".to_string());
                i += 1;
            }
            RdfTok::Implies => {
                rule_buf.push("=>".to_string());
                i += 1;
            }
            RdfTok::Dot => {
                if !rule_buf.is_empty() && formula_depth == 0 {
                    let rule_str = rule_buf.join(" ");
                    triples.push((
                        default_cite.clone(),
                        "https://ns.webcivics.net/synth-story#n3ImplicationRule".to_string(),
                        rule_str,
                    ));
                    rule_buf.clear();
                }
                cur_subj = None;
                cur_pred = None;
                i += 1;
            }
            RdfTok::Semi => {
                cur_pred = None;
                i += 1;
            }
            RdfTok::Comma => {
                i += 1;
            }
            tok => {
                if formula_depth > 0 || !rule_buf.is_empty() {
                    if let Some(expanded) = expand_turtle_term(tok, &prefixes, &base_iri) {
                        rule_buf.push(expanded);
                    }
                    i += 1;
                    continue;
                }
                if cur_subj.is_none() {
                    cur_subj = expand_turtle_term(tok, &prefixes, &base_iri);
                    i += 1;
                } else if cur_pred.is_none() {
                    cur_pred = expand_turtle_term(tok, &prefixes, &base_iri);
                    i += 1;
                } else {
                    if let (Some(s), Some(p), Some(o)) = (
                        cur_subj.as_ref(),
                        cur_pred.as_ref(),
                        expand_turtle_term(tok, &prefixes, &base_iri),
                    ) {
                        triples.push((s.clone(), p.clone(), o));
                    }
                    i += 1;
                }
            }
        }
    }

    if triples.is_empty() {
        return Err("Turtle/N3 input yielded zero valid triples or N3 rules".to_string());
    }

    let mut claims = Vec::with_capacity(triples.len());
    for (idx0, (s, p, o)) in triples.iter().enumerate() {
        let combined = format!("{s} {p} {o}");
        let explicit_unit = if p == "http://qudt.org/schema/qudt/unit" {
            Some(o.clone())
        } else {
            detect_qudt_unit_iri(&combined)
        };
        let cite = if is_valid_iri_syntax(s) {
            s.clone()
        } else {
            default_cite.clone()
        };
        let tainted = detect_sanctuary_flag(&combined);
        claims.push(build_claim_record(
            idx0 + 1,
            None,
            format!("N3 Triple: <{s}> <{p}> \"{o}\""),
            default_track,
            default_license,
            cite,
            Some(idx0 + 1),
            None,
            explicit_unit,
            tainted,
        ));
    }
    Ok(claims)
}

fn extract_q42_or_n3_internal(
    bytes: &[u8],
    source_uri: &str,
    default_track: &str,
    default_license: &str,
) -> Result<(Vec<IngestedClaimRecord>, SourceModality), String> {
    if bytes.starts_with(&Q42_MAGIC) {
        let claims =
            extract_claims_from_q42_binary(bytes, source_uri, default_track, default_license)?;
        Ok((claims, SourceModality::Q42Volume))
    } else if source_uri.to_ascii_lowercase().ends_with(".q42") {
        Err("file has .q42 extension but lacks canonical `Q42\\0` unified volume magic".to_string())
    } else {
        let claims =
            extract_claims_from_n3_turtle(bytes, source_uri, default_track, default_license)?;
        Ok((claims, SourceModality::TurtleN3))
    }
}

/// Read binary `.q42` unified volumes via `qualia_core_db::story_bible::verify_story_q42_volume`
/// or parse Turtle/N3 triples and N3Logic rules.
pub fn extract_claims_from_q42_or_n3(
    bytes: &[u8],
    source_uri: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    let (claims, _) =
        extract_q42_or_n3_internal(bytes, source_uri, DEFAULT_TRACK, DEFAULT_SPDX_LICENSE)?;
    Ok(claims)
}

// ============================================================================
// 6. Real `.10d` & `QBDL` `.hmc` Container Extractor
// ============================================================================

fn hex_lower(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn extract_claims_from_10d_bytes(
    bytes: &[u8],
    source_uri: &str,
    default_track: &str,
    default_license: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    let header = Container10dHeader::parse(bytes)
        .map_err(|e| format!("invalid .10d container header: {e}"))?;
    if header.header_crc32c != 0 {
        let actual = compute_whole_file_crc32c(bytes);
        if actual != header.header_crc32c {
            return Err(format!(
                ".10d whole-file CRC-32C mismatch: expected {:#010x}, got {actual:#010x}",
                header.header_crc32c
            ));
        }
    }
    let sections = parse_section_table(bytes, &header)
        .map_err(|e| format!("invalid .10d section table: {e}"))?;

    let default_cite = normalize_citation_iri(source_uri);
    let mut claims = Vec::new();
    let mut container_license = default_license.to_string();

    if let Some(prv_desc) = sections
        .iter()
        .find(|s| s.typ() == Some(SectionType::ProvenanceSidecar))
    {
        let start = prv_desc.byte_offset as usize;
        let end = start + prv_desc.byte_length as usize;
        let view = decode_provenance_section(&bytes[start..end])
            .map_err(|e| format!("decode .10d PRV1 provenance section failed: {e}"))?;
        validate_provenance(&view)
            .map_err(|e| format!("validate .10d PRV1 provenance failed: {e}"))?;
        container_license = view.licence().to_string();
        let next_idx = claims.len() + 1;
        let statement = format!(
            "10D Provenance (PRV1): media_type={}, licence={}, timestamp_epoch_s={}, source_digest={:#010x}, has_vc={}",
            view.source_media_type(),
            view.licence(),
            view.timestamp_epoch_s(),
            view.source_digest(),
            view.vc().is_some()
        );
        claims.push(build_claim_record(
            next_idx,
            None,
            statement,
            default_track,
            &container_license,
            default_cite.clone(),
            Some(next_idx),
            None,
            None,
            false,
        ));
    }

    if sections
        .iter()
        .any(|s| s.typ() == Some(SectionType::ManifoldIdentityV2))
    {
        let mut scratch = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
        let mut fields = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
        let resolver = TypedPayloadResolver::new(bytes, &[], &mut scratch, &mut fields)
            .map_err(|e| format!("decode .10d MID2 manifest failed: {e}"))?;
        if let Some(identity) = resolver.identity() {
            let next_idx = claims.len() + 1;
            let entity_hex = hex_lower(&identity.entity_id.0);
            let coords = identity.coordinates;
            let statement = format!(
                "10D ManifoldIdentityV2 (MID2): entity_id={entity_hex}, fields={}, coords_10d=[{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}]",
                resolver.fields().len(),
                coords[0], coords[1], coords[2], coords[3], coords[4],
                coords[5], coords[6], coords[7], coords[8], coords[9],
            );
            claims.push(build_claim_record(
                next_idx,
                None,
                statement,
                default_track,
                &container_license,
                default_cite.clone(),
                Some(next_idx),
                None,
                Some(QUDT_UNIT_METRE.to_string()),
                false,
            ));
        }

        for field_res in resolver.payloads_of_kind(FIELD_KIND_SYMBOLIC_RDF_CBOR_LD) {
            let payload_slice = field_res
                .map_err(|e| format!("10D CBLD field resolution failed: {e}"))?
                .bytes;
            let cbld = decode_symbolic_rdf_cbor_ld(payload_slice)
                .map_err(|e| format!("10D CBLD decode failed: {e}"))?;
            let next_idx = claims.len() + 1;
            let statement = format!(
                "10D Symbolic CBLD manifest: context={}, lexicon_terms={}, nquins={}, n3_rules={}, shacl_shapes={}",
                cbld.context_iri,
                cbld.lexicon.len(),
                cbld.nquins.len(),
                cbld.n3_logic_rules_utf8.len(),
                cbld.shacl_shape_iris_utf8.len(),
            );
            let tainted = detect_sanctuary_flag(&cbld.context_iri)
                || cbld.lexicon.iter().any(|t| detect_sanctuary_flag(&t.iri_utf8));
            claims.push(build_claim_record(
                next_idx,
                None,
                statement,
                default_track,
                &container_license,
                cbld.context_iri,
                Some(next_idx),
                None,
                None,
                tainted,
            ));
        }

        for holo_res in resolver.payloads_of_kind(FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE) {
            let holo_bytes = holo_res
                .map_err(|e| format!("10D HOLO field resolution failed: {e}"))?
                .bytes;
            if holo_bytes.len() >= HOLOGRAPHIC_PHASE_HEADER_SIZE
                && holo_bytes[0..4] == HOLOGRAPHIC_PHASE_TAG
            {
                // SAFETY: `HolographicPhaseHeader` is `#[repr(C)]` POD and `holo_bytes.len() >= HOLOGRAPHIC_PHASE_HEADER_SIZE` is verified above.
                let holo: HolographicPhaseHeader = unsafe {
                    std::ptr::read_unaligned(holo_bytes.as_ptr().cast::<HolographicPhaseHeader>())
                };
                let next_idx = claims.len() + 1;
                let statement = format!(
                    "10D Holographic Phase-Space (HOLO 0x0306): segments={}, wavefields={}, raymarch_steps={}, aabb_min=[{:.3},{:.3},{:.3}] m, aabb_max=[{:.3},{:.3},{:.3}] m",
                    holo.holo_segment_count,
                    holo.wavefield_count,
                    holo.max_raymarch_steps,
                    holo.proxy_aabb_min[0],
                    holo.proxy_aabb_min[1],
                    holo.proxy_aabb_min[2],
                    holo.proxy_aabb_max[0],
                    holo.proxy_aabb_max[1],
                    holo.proxy_aabb_max[2],
                );
                claims.push(build_claim_record(
                    next_idx,
                    None,
                    statement,
                    default_track,
                    &container_license,
                    default_cite.clone(),
                    Some(next_idx),
                    None,
                    Some(QUDT_UNIT_METRE.to_string()),
                    false,
                ));
            }
        }
    }

    if claims.is_empty() {
        let section_names: Vec<String> = sections
            .iter()
            .map(|s| format!("{:?}", s.typ()))
            .collect();
        claims.push(build_claim_record(
            1,
            None,
            format!(
                "10D Container v{}: {} sections ({})",
                header.version,
                sections.len(),
                section_names.join(", ")
            ),
            default_track,
            &container_license,
            default_cite,
            Some(1),
            None,
            None,
            false,
        ));
    }

    Ok(claims)
}

fn extract_claims_from_hmc_bytes(
    bytes: &[u8],
    source_uri: &str,
    default_track: &str,
    default_license: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    let reader = BundleReader::parse(bytes)
        .map_err(|e| format!("QBDL .hmc BundleReader parse failed: {e:?}"))?;
    let default_cite = normalize_citation_iri(source_uri);
    let mut claims = Vec::new();

    for entry in reader.entries() {
        if !reader.verify_entry(&entry.key) {
            return Err(format!(
                "QBDL .hmc entry `{}` failed SHA-256 integrity verification",
                entry.key
            ));
        }
    }

    if let Ok(sm_reader) = open_semantic_model(&reader) {
        let next_idx = claims.len() + 1;
        let statement = format!(
            "QBDL SemanticModel (.q42): version={}, superblocks={}, byte_len={}",
            sm_reader.version(),
            sm_reader.block_count(),
            sm_reader.byte_len()
        );
        claims.push(build_claim_record(
            next_idx,
            None,
            statement,
            default_track,
            default_license,
            default_cite.clone(),
            Some(next_idx),
            None,
            None,
            false,
        ));
    }

    if let Ok(Some(family)) = reader.get_family_manifest() {
        let next_idx = claims.len() + 1;
        let statement = format!(
            "QBDL TwinFamilyManifest: family_id={}, common_name={}, classification={}, variants={}",
            family.family_id,
            family.common_name,
            family.classification,
            family.variants.len()
        );
        claims.push(build_claim_record(
            next_idx,
            None,
            statement,
            default_track,
            default_license,
            default_cite.clone(),
            Some(next_idx),
            None,
            None,
            false,
        ));
    }

    if let Ok(Some(species)) = reader.get_species_meta() {
        let next_idx = claims.len() + 1;
        let statement = format!("QBDL HolisticSpeciesMeta: {species:?}");
        claims.push(build_claim_record(
            next_idx,
            None,
            statement,
            default_track,
            default_license,
            default_cite.clone(),
            Some(next_idx),
            None,
            None,
            false,
        ));
    }

    for entry in reader.entries() {
        let payload = reader
            .get(&entry.key)
            .ok_or_else(|| format!("QBDL entry `{}` out of bounds", entry.key))?;
        let sha_hex = hex_lower(&entry.sha256);
        let entry_uri = format!("urn:qualia:hmc:entry:{}", entry.key);
        let next_idx = claims.len() + 1;
        claims.push(build_claim_record(
            next_idx,
            None,
            format!(
                "QBDL Entry `{}`: kind={}, length={} bytes, sha256={sha_hex}",
                entry.key, entry.kind, entry.length
            ),
            default_track,
            default_license,
            default_cite.clone(),
            Some(next_idx),
            None,
            None,
            false,
        ));

        if payload.starts_with(&MAGIC_10D) {
            let sub = extract_claims_from_10d_bytes(
                payload,
                &entry_uri,
                default_track,
                default_license,
            )?;
            for mut c in sub {
                let reidx = claims.len() + 1;
                c.id = format!("Claim_{reidx:03}");
                c.mandatory_core_causal = false;
                claims.push(c);
            }
        } else if payload.starts_with(&Q42_MAGIC) {
            let sub = extract_claims_from_q42_binary(
                payload,
                &entry_uri,
                default_track,
                default_license,
            )?;
            for mut c in sub {
                let reidx = claims.len() + 1;
                c.id = format!("Claim_{reidx:03}");
                c.mandatory_core_causal = false;
                claims.push(c);
            }
        }
    }

    if claims.is_empty() {
        return Err("QBDL .hmc bundle contained zero extractable manifest/provenance claims".to_string());
    }
    Ok(claims)
}

fn extract_10d_or_hmc_internal(
    bytes: &[u8],
    source_uri: &str,
    default_track: &str,
    default_license: &str,
) -> Result<(Vec<IngestedClaimRecord>, SourceModality), String> {
    if bytes.starts_with(&BUNDLE_MAGIC) {
        let claims =
            extract_claims_from_hmc_bytes(bytes, source_uri, default_track, default_license)?;
        Ok((claims, SourceModality::HmcBundle))
    } else if bytes.starts_with(&MAGIC_10D) {
        let claims =
            extract_claims_from_10d_bytes(bytes, source_uri, default_track, default_license)?;
        Ok((claims, SourceModality::TenDContainer))
    } else {
        Err(
            "container bytes match neither `QBDL` (.hmc) nor `10d\\0` (.10d) binary magic"
                .to_string(),
        )
    }
}

/// Read `.10d` containers or `QBDL` `.hmc` bundles via `qualia_core_db::bundle::BundleReader`
/// and `qualia_core_db::container_10d`, extracting verified provenance and manifest claims.
pub fn extract_claims_from_10d_or_hmc(
    bytes: &[u8],
    source_uri: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    let (claims, _) =
        extract_10d_or_hmc_internal(bytes, source_uri, DEFAULT_TRACK, DEFAULT_SPDX_LICENSE)?;
    Ok(claims)
}

// ============================================================================
// 7. WellFair Fiduciary Vault JSON Extractor (Mandatory Sanctuary Tainting)
// ============================================================================

fn extract_json_str(obj: &serde_json::Map<String, Value>, keys: &[&str]) -> Option<String> {
    for &k in keys {
        if let Some(v) = obj.get(k).and_then(Value::as_str) {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn extract_wellfair_record_claim(
    idx_1based: usize,
    rec: &Value,
    vault_owner: Option<&str>,
    vault_persona: Option<&str>,
    vault_license: &str,
    default_cite: &str,
    default_track: &str,
) -> Result<IngestedClaimRecord, String> {
    let obj = rec
        .as_object()
        .ok_or_else(|| "WellFair vault record must be a JSON object".to_string())?;

    let id = extract_json_str(
        obj,
        &["id", "uuid", "record_id", "staging_id", "artifact_id"],
    );
    let title = extract_json_str(
        obj,
        &[
            "statement",
            "summary",
            "title",
            "label",
            "test_name",
            "description",
        ],
    );
    let notes = extract_json_str(
        obj,
        &[
            "notes",
            "dispute_reason",
            "wellbeing_impact",
            "hazards",
            "assistance_needs",
            "location_notes",
        ],
    );

    let owner = extract_json_str(obj, &["owner_did", "custodian_did", "patient_id"])
        .or_else(|| vault_owner.map(ToOwned::to_owned));
    let persona = extract_json_str(obj, &["persona_context", "sensitivity", "privacy_mode"])
        .or_else(|| vault_persona.map(ToOwned::to_owned));
    let epistemic = extract_json_str(obj, &["epistemic_status", "status"]);
    let record_kind = extract_json_str(obj, &["record_type", "kind", "event_type", "category"]);

    let mut summary_parts = Vec::new();
    if let Some(rk) = &record_kind {
        summary_parts.push(format!("type={rk}"));
    }
    if let Some(t) = &title {
        summary_parts.push(t.clone());
    }
    if let Some(n) = &notes {
        summary_parts.push(format!("notes={n}"));
    }
    if let Some(ep) = &epistemic {
        summary_parts.push(format!("epistemic_status={ep}"));
    }
    if let Some(p) = &persona {
        summary_parts.push(format!("custody_context={p}"));
    }
    if let Some(o) = &owner {
        summary_parts.push(format!("owner={o}"));
    }

    let mut explicit_unit = extract_json_str(obj, &["qudt_unit_iri", "unit", "units", "currency"])
        .and_then(|u| detect_qudt_unit_iri(&u));

    for (num_key, fallback_unit) in [
        ("weight", Some(QUDT_UNIT_KILOGRAM)),
        ("efficiency", Some(QUDT_UNIT_PERCENT)),
        ("body_fat", Some(QUDT_UNIT_PERCENT)),
        ("heart_rate", Some(QUDT_UNIT_HERTZ)),
        ("amount", None),
        ("value", None),
        ("sleep_duration", None),
        ("bmi", None),
    ] {
        if let Some(num) = obj.get(num_key).and_then(Value::as_f64) {
            let unit_str = extract_json_str(obj, &["unit", "currency"]).unwrap_or_default();
            if unit_str.is_empty() {
                summary_parts.push(format!("{num_key}={num}"));
            } else {
                summary_parts.push(format!("{num_key}={num} {unit_str}"));
            }
            if explicit_unit.is_none() {
                explicit_unit = fallback_unit.map(ToOwned::to_owned);
            }
        }
    }

    if summary_parts.is_empty() {
        return Err("WellFair record object contained no recognizable narrative or fiduciary fields".to_string());
    }

    let statement = format!("WellFair Sanctuary Vault: {}", summary_parts.join(" | "));
    let cite = extract_json_str(
        obj,
        &[
            "citation_uri",
            "canonical_library_uri",
            "pdf_attachment_uri",
            "source_uri",
        ],
    )
    .filter(|u| is_valid_iri_syntax(u))
    .unwrap_or_else(|| {
        id.as_deref()
            .filter(|i| is_valid_iri_syntax(i))
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| default_cite.to_string())
    });

    let license = extract_json_str(obj, &["spdx_license", "license"])
        .unwrap_or_else(|| vault_license.to_string());
    let track = extract_json_str(obj, &["track"]).unwrap_or_else(|| default_track.to_string());

    // WellFair fiduciary vault records are strictly Sphere::Selfhood Sanctuary-tainted local-only.
    Ok(build_claim_record(
        idx_1based,
        id,
        statement,
        &track,
        &license,
        cite,
        Some(idx_1based),
        None,
        explicit_unit,
        true,
    ))
}

fn extract_wellfair_internal(
    bytes: &[u8],
    source_uri: &str,
    default_track: &str,
    default_license: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    let raw = std::str::from_utf8(bytes)
        .map_err(|e| format!("WellFair vault JSON is not valid UTF-8: {e}"))?;
    let val: Value = serde_json::from_str(raw.strip_prefix('\u{FEFF}').unwrap_or(raw))
        .map_err(|e| format!("invalid WellFair vault JSON: {e}"))?;
    let default_cite = normalize_citation_iri(source_uri);

    let (records, vault_owner, vault_persona, vault_license) = match &val {
        Value::Array(arr) => (arr.clone(), None, None, default_license.to_string()),
        Value::Object(obj) => {
            let v_owner = extract_json_str(obj, &["owner_did", "custodian_did"]);
            let v_persona = extract_json_str(obj, &["persona_context", "sensitivity", "staging_state"]);
            let v_lic = extract_json_str(obj, &["spdx_license", "license"])
                .unwrap_or_else(|| default_license.to_string());
            let list_opt = [
                "records",
                "entries",
                "envelopes",
                "items",
                "observations",
                "life_events",
                "cases",
                "vault_records",
                "claims",
            ]
            .iter()
            .find_map(|k| obj.get(*k).and_then(Value::as_array).cloned());
            let recs = list_opt.unwrap_or_else(|| vec![val.clone()]);
            (recs, v_owner, v_persona, v_lic)
        }
        _ => {
            return Err(
                "WellFair vault JSON root must be a JSON object or array of records".to_string(),
            )
        }
    };

    if records.is_empty() {
        return Err("WellFair vault JSON contains zero records".to_string());
    }

    let mut claims = Vec::with_capacity(records.len());
    for rec in &records {
        let idx = claims.len() + 1;
        let claim = extract_wellfair_record_claim(
            idx,
            rec,
            vault_owner.as_deref(),
            vault_persona.as_deref(),
            &vault_license,
            &default_cite,
            default_track,
        )?;
        claims.push(claim);
    }
    Ok(claims)
}

/// Read local `WellFair` fiduciary vault JSON records with mandatory
/// `sanctuary_tainted_local_only = true` tagging across every extracted claim.
pub fn extract_claims_from_wellfair_vault_json(
    bytes: &[u8],
    source_uri: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    extract_wellfair_internal(bytes, source_uri, DEFAULT_TRACK, DEFAULT_SPDX_LICENSE)
}

// ============================================================================
// 8. Modality Auto-Detection & Sentinel Paged `.q42` Batch Ingestion
// ============================================================================

fn looks_like_wellfair_json(text: &str, ext: &str) -> bool {
    let trimmed = text.trim_start_matches('\u{FEFF}').trim();
    if !(trimmed.starts_with('{') || trimmed.starts_with('[')) {
        return false;
    }
    if ext == "json" {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.contains("wellfair")
        || lower.contains("owner_did")
        || lower.contains("persona_context")
        || lower.contains("staging_state")
        || lower.contains("fiduciary")
}

fn looks_like_n3_turtle(text: &str, ext: &str) -> bool {
    if matches!(ext, "n3" | "ttl" | "nt" | "nq") {
        return true;
    }
    let trimmed = text.trim_start_matches('\u{FEFF}').trim_start();
    trimmed.starts_with("@prefix")
        || trimmed.starts_with("@base")
        || trimmed.starts_with("PREFIX ")
        || trimmed.starts_with("BASE ")
}

/// Auto-detect document or container modality by magic bytes first, then extension and structure.
pub fn detect_source_modality(bytes: &[u8], path_or_uri: &str) -> Result<SourceModality, String> {
    let ext = Path::new(path_or_uri)
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    // 1. Authoritative magic bytes take precedence over filenames.
    if bytes.starts_with(b"%PDF-") {
        return Ok(SourceModality::Pdf);
    }
    if bytes.starts_with(&Q42_MAGIC) {
        return Ok(SourceModality::Q42Volume);
    }
    if bytes.starts_with(&BUNDLE_MAGIC) {
        return Ok(SourceModality::HmcBundle);
    }
    if bytes.starts_with(&MAGIC_10D) {
        return Ok(SourceModality::TenDContainer);
    }
    if bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06") {
        if let Ok(entries) = parse_zip_central_directory(bytes) {
            if entries.iter().any(|e| e.name == "word/document.xml") {
                return Ok(SourceModality::OoxmlDocx);
            }
            if entries
                .iter()
                .any(|e| e.name.starts_with("ppt/slides/slide") && e.name.ends_with(".xml"))
            {
                return Ok(SourceModality::OoxmlPptx);
            }
            if entries
                .iter()
                .any(|e| e.name == "xl/sharedStrings.xml" || e.name.starts_with("xl/worksheets/sheet"))
            {
                return Ok(SourceModality::OoxmlXlsx);
            }
        }
        return match ext.as_str() {
            "pptx" => Ok(SourceModality::OoxmlPptx),
            "xlsx" => Ok(SourceModality::OoxmlXlsx),
            _ => Ok(SourceModality::OoxmlDocx),
        };
    }

    // 2. Fail closed if extension claims a binary format without valid magic bytes.
    match ext.as_str() {
        "pdf" => return Ok(SourceModality::Pdf),
        "docx" => return Ok(SourceModality::OoxmlDocx),
        "pptx" => return Ok(SourceModality::OoxmlPptx),
        "xlsx" => return Ok(SourceModality::OoxmlXlsx),
        "q42" => return Ok(SourceModality::Q42Volume),
        "hmc" => return Ok(SourceModality::HmcBundle),
        "10d" => return Ok(SourceModality::TenDContainer),
        _ => {}
    }

    // 3. Textual formats: WellFair Vault JSON, Turtle/N3, CSV/TSV, or PlainText/Markdown.
    let text = std::str::from_utf8(bytes)
        .map_err(|_| "unrecognized binary file format lacking valid PDF/ZIP/Q42/10D/HMC magic".to_string())?;
    if looks_like_wellfair_json(text, &ext) {
        return Ok(SourceModality::WellFairVaultJson);
    }
    if looks_like_n3_turtle(text, &ext) {
        return Ok(SourceModality::TurtleN3);
    }
    if ext == "tsv" || ext == "tab" {
        return Ok(SourceModality::Tsv);
    }
    if ext == "csv" {
        return Ok(SourceModality::Csv);
    }
    if detect_csv_or_tsv_delimiter(text, path_or_uri) == '\t' {
        return Ok(SourceModality::Tsv);
    }
    // Check if tabular CSV (consistent comma-delimited columns across >= 2 lines)
    let non_empty_lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if non_empty_lines.len() >= 2
        && non_empty_lines[0].contains(',')
        && non_empty_lines[1].contains(',')
        && !non_empty_lines[0].starts_with('#')
    {
        return Ok(SourceModality::Csv);
    }

    Ok(SourceModality::PlainText)
}

/// Auto-detect modality, extract claims across any supported document or binary container,
/// partition `> 64` claims into paged `.q42` batches (`<= MAX_CONCEPT_DAG_NODES = 64` per batch)
/// verified by the 42 MiB Prolog Sentinel zero-heap auditor, and return a deterministic
/// `MultimodalIngestReceipt` with BLAKE3 source digest.
pub fn ingest_multimodal_source_paged(
    path: &Path,
    project_dir: &Path,
    options: &MultimodalIngestOptions,
) -> Result<MultimodalIngestReceipt, String> {
    let bytes =
        fs::read(path).map_err(|e| format!("read multimodal source `{}` failed: {e}", path.display()))?;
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
        SourceModality::Csv | SourceModality::Tsv => {
            extract_csv_tsv_internal(&bytes, &source_uri, &options.default_track, &default_license)?
        }
        SourceModality::Pdf => {
            let (c, r) =
                extract_pdf_internal(&bytes, &source_uri, &options.default_track, &default_license)?;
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

    // Ensure unique deterministic IRI-safe claim IDs across all batches.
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
        if c.citation_uri.as_deref().is_none_or(|s| !is_valid_iri_syntax(s)) {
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
        verify_story_q42_volume(&q42_bytes, Some((q42_receipt.lexicon_terms, q42_receipt.quin_count)))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story::qac_emf_hmc::{
        encode_story_pcm_to_qac_v1, encode_story_stage_holo_10d, encode_story_style_emf_v4,
        pack_story_plenum_hmc, synthesize_jl_cut_calibrated_pcm,
    };
    use qualia_core_db::story_bible::{
        compile_story_bible_to_q42_volume, ConceptDagCompilerNode, EpistemicTrack,
        StoryBibleVolumeSpec, StoryLicenseRegime,
    };

    fn pack_zip_with_entries(entries: &[(&str, &[u8], u16)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();
        for &(name, raw, method) in entries {
            let compressed = if method == 8 {
                encode_deflate_fixed_huffman_literals(raw)
            } else {
                raw.to_vec()
            };
            let name_bytes = name.as_bytes();
            let crc = crc32_ieee(raw);
            let comp_len = compressed.len() as u32;
            let raw_len = raw.len() as u32;
            let local_off = out.len() as u32;

            out.extend_from_slice(&[0x50, 0x4B, 0x03, 0x04]);
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&comp_len.to_le_bytes());
            out.extend_from_slice(&raw_len.to_le_bytes());
            out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name_bytes);
            out.extend_from_slice(&compressed);

            cd.extend_from_slice(&[0x50, 0x4B, 0x01, 0x02]);
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&method.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&crc.to_le_bytes());
            cd.extend_from_slice(&comp_len.to_le_bytes());
            cd.extend_from_slice(&raw_len.to_le_bytes());
            cd.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&local_off.to_le_bytes());
            cd.extend_from_slice(name_bytes);
        }
        let cd_offset = out.len() as u32;
        let cd_size = cd.len() as u32;
        let count = entries.len() as u16;
        out.extend_from_slice(&cd);
        out.extend_from_slice(&[0x50, 0x4B, 0x05, 0x06]);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    fn encode_deflate_fixed_huffman_literals(raw: &[u8]) -> Vec<u8> {
        let mut bits: Vec<u8> = Vec::new();
        fn push_lsb(bits: &mut Vec<u8>, val: u32, width: u8) {
            for b in 0..width {
                bits.push(((val >> b) & 1) as u8);
            }
        }
        fn push_msb(bits: &mut Vec<u8>, val: u32, width: u8) {
            for b in (0..width).rev() {
                bits.push(((val >> b) & 1) as u8);
            }
        }
        // BFINAL = 1, BTYPE = 01 (Fixed Huffman)
        push_lsb(&mut bits, 1, 1);
        push_lsb(&mut bits, 1, 2);
        for &byte in raw {
            let v = u32::from(byte);
            if v <= 143 {
                push_msb(&mut bits, 0x30 + v, 8);
            } else {
                push_msb(&mut bits, 0x190 + (v - 144), 9);
            }
        }
        // EOB symbol 256 -> 7-bit MSB code 0000000
        push_msb(&mut bits, 0, 7);
        let mut out = Vec::with_capacity((bits.len() + 7) / 8);
        for chunk in bits.chunks(8) {
            let mut b = 0u8;
            for (i, &bit) in chunk.iter().enumerate() {
                b |= bit << i;
            }
            out.push(b);
        }
        out
    }

    fn encode_zlib_fixed(raw: &[u8]) -> Vec<u8> {
        let mut out = vec![0x78u8, 0x9Cu8];
        out.extend_from_slice(&encode_deflate_fixed_huffman_literals(raw));
        out.extend_from_slice(&adler32(raw).to_be_bytes());
        out
    }

    #[test]
    fn real_rfc4180_csv_and_tsv_detect_all_eight_qudt_units() {
        let csv = concat!(
            "metric,value,unit,notes\n",
            "\"Stream, Peak Temp\",294.8,K,\"Cotter Gauge \"\"Alpha\"\"\"\n",
            "River_Flow,14.25,m3/s,Gauge B\n",
            "Solar_Flux,840,W/m2,Canopy opening\n",
            "Sediment_Mass,120.5,kg,Bank capture\n",
            "Dissolved_CO2,418,ppm,Midstream\n",
            "Canopy_Cover,78.5,%,Riparian reach\n",
            "Hydrophone_Peak,220,Hz,Riffle acoustic band\n",
            "Stewardship_Grant,4500,AUD,Community catchment fund\n",
            "Creek_Name,Cotter,,Non-unit check without false K match\n"
        );
        let claims =
            extract_claims_from_csv_tsv(csv.as_bytes(), "https://dev.civics.au/data/cotter.csv")
                .expect("RFC-4180 CSV parsed");
        assert_eq!(claims.len(), 9);
        assert!(claims[0].statement.contains("Stream, Peak Temp"));
        assert!(claims[0].statement.contains("Cotter Gauge \"Alpha\""));
        assert_eq!(claims[0].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_KELVIN));
        assert_eq!(claims[1].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_M3_PER_SEC));
        assert_eq!(claims[2].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_W_PER_M2));
        assert_eq!(claims[3].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_KILOGRAM));
        assert_eq!(claims[4].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_PPM));
        assert_eq!(claims[5].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_PERCENT));
        assert_eq!(claims[6].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_HERTZ));
        assert_eq!(claims[7].qudt_unit_iri.as_deref(), Some(QUDT_CURRENCY_AUD));
        assert_eq!(
            claims[8].qudt_unit_iri.as_deref(),
            Some("http://qudt.org/vocab/unit/UNITLESS"),
            "word 'Creek' must not false-match Kelvin K"
        );

        let tsv = "station\treading\nCotter_01\t19.4 m3/s\nCotter_02\t64%\n";
        let tsv_claims = extract_claims_from_csv_tsv(tsv.as_bytes(), "measurements.tsv")
            .expect("TSV parsed");
        assert_eq!(tsv_claims.len(), 2);
        assert_eq!(tsv_claims[0].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_M3_PER_SEC));
        assert_eq!(tsv_claims[1].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_PERCENT));
    }

    #[test]
    fn real_pdf_14_stream_and_metadata_extraction_and_fail_closed_magic() {
        assert!(
            extract_claims_from_pdf_bytes(b"NOT A PDF DOCUMENT", "fake.pdf").is_err(),
            "non-PDF magic must fail closed"
        );

        let stream_content = b"BT /F1 12 Tf 48 720 Td (Canopy shade cools water by 3.4 K) Tj 0 -16 Td [(Flow) -200 (reached 14.5 m3/s)] TJ ET";
        let compressed_stream = encode_zlib_fixed(stream_content);
        let mut pdf = Vec::new();
        pdf.extend_from_slice(b"%PDF-1.4\n");
        pdf.extend_from_slice(
            b"1 0 obj\n<< /Title (Cotter Creek Hydrological Dossier) /Author (Timothy Charles Holborn) >>\nendobj\n",
        );
        pdf.extend_from_slice(
            format!(
                "2 0 obj\n<< /Length {} /Filter /FlateDecode >>\nstream\n",
                compressed_stream.len()
            )
            .as_bytes(),
        );
        pdf.extend_from_slice(&compressed_stream);
        pdf.extend_from_slice(b"\nendstream\nendobj\n%%EOF\n");

        let meta = extract_pdf_metadata(&pdf).expect("metadata parsed");
        assert_eq!(meta.pdf_version, "%PDF-1.4");
        assert_eq!(meta.title.as_deref(), Some("Cotter Creek Hydrological Dossier"));
        assert_eq!(meta.author.as_deref(), Some("Timothy Charles Holborn"));

        let claims = extract_claims_from_pdf_bytes(&pdf, "https://dev.civics.au/docs/cotter.pdf")
            .expect("PDF claims extracted");
        assert_eq!(claims.len(), 3);
        assert!(claims[0].statement.contains("Cotter Creek Hydrological Dossier"));
        assert!(claims[0].statement.contains("Timothy Charles Holborn"));
        assert!(claims[1].statement.contains("Canopy shade cools water by 3.4 K"));
        assert_eq!(claims[1].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_KELVIN));
        assert!(claims[2].statement.contains("Flow reached 14.5 m3/s"));
        assert_eq!(claims[2].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_M3_PER_SEC));
    }

    #[test]
    fn real_ooxml_zip_docx_pptx_xlsx_extraction_and_deflate() {
        let word_xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p><w:r><w:t>Solar irradiance averaged 860 W/m2 across the upper basin &amp; gauge.</w:t></w:r></w:p>
    <w:p><w:r><w:t>Carbon drawdown measured 412 ppm at station B.</w:t></w:r></w:p>
  </w:body>
</w:document>"#;
        let docx_zip = pack_zip_with_entries(&[
            ("[Content_Types].xml", b"<Types/>", 0),
            ("word/document.xml", word_xml, 8),
        ]);
        let docx_claims = extract_claims_from_ooxml_zip(&docx_zip, "basin_report.docx")
            .expect("DOCX Deflate ZIP extracted");
        assert_eq!(docx_claims.len(), 2);
        assert!(docx_claims[0].statement.contains("upper basin & gauge"));
        assert_eq!(docx_claims[0].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_W_PER_M2));
        assert_eq!(docx_claims[1].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_PPM));

        let pptx_slide1 = br#"<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:sp><p:txBody><a:p><a:r><a:t>Catchment biomass reached 2450 kg.</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#;
        let pptx_zip = pack_zip_with_entries(&[("ppt/slides/slide1.xml", pptx_slide1, 8)]);
        let pptx_claims =
            extract_claims_from_ooxml_zip(&pptx_zip, "deck.pptx").expect("PPTX extracted");
        assert_eq!(pptx_claims.len(), 1);
        assert!(pptx_claims[0].statement.contains("[Slide 1]"));
        assert_eq!(pptx_claims[0].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_KILOGRAM));

        let shared_strings = br#"<?xml version="1.0" encoding="UTF-8"?>
<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <si><t>Budget Allocation</t></si>
  <si><t>12500 AUD</t></si>
</sst>"#;
        let xlsx_zip = pack_zip_with_entries(&[("xl/sharedStrings.xml", shared_strings, 0)]);
        let xlsx_claims =
            extract_claims_from_ooxml_zip(&xlsx_zip, "budget.xlsx").expect("XLSX extracted");
        assert_eq!(xlsx_claims.len(), 2);
        assert_eq!(xlsx_claims[1].qudt_unit_iri.as_deref(), Some(QUDT_CURRENCY_AUD));

        let non_ooxml_zip = pack_zip_with_entries(&[("readme.txt", b"hello", 0)]);
        assert!(
            extract_claims_from_ooxml_zip(&non_ooxml_zip, "plain.zip").is_err(),
            "non-OOXML ZIP must fail closed"
        );
    }

    #[test]
    fn real_q42_and_n3_and_qbdl_hmc_extraction() {
        let project_iri = "urn:qualia:story:project:cotter-test";
        let nodes = vec![
            ConceptDagCompilerNode {
                concept_iri: "urn:qualia:story:concept:Claim_001".to_string(),
                parent_iris: Vec::new(),
                citation_iri: Some("https://dev.civics.au/evidence/01".to_string()),
                qudt_unit_iri: Some(QUDT_UNIT_KELVIN.to_string()),
                branch_graph_iri: None,
                license: StoryLicenseRegime::QualiaAuthorMoralRightsCcByNcNd4,
                track: EpistemicTrack::Empirical,
                mandatory_core_causal: true,
                sanctuary_tainted: false,
            },
            ConceptDagCompilerNode {
                concept_iri: "urn:qualia:story:concept:Claim_002".to_string(),
                parent_iris: vec!["urn:qualia:story:concept:Claim_001".to_string()],
                citation_iri: Some("https://dev.civics.au/evidence/02".to_string()),
                qudt_unit_iri: Some(QUDT_UNIT_M3_PER_SEC.to_string()),
                branch_graph_iri: None,
                license: StoryLicenseRegime::PermissiveCommonsPaydown1,
                track: EpistemicTrack::Empirical,
                mandatory_core_causal: false,
                sanctuary_tainted: false,
            },
        ];
        let (dag_q42, _) = compile_concept_dag_to_q42_volume(project_iri, &nodes, false)
            .expect("concept_dag.q42");
        let q42_claims =
            extract_claims_from_q42_or_n3(&dag_q42, "sources/concept_dag.q42").expect("Q42 read");
        assert_eq!(q42_claims.len(), 2);
        assert_eq!(q42_claims[0].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_KELVIN));
        assert_eq!(q42_claims[1].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_M3_PER_SEC));

        let n3 = b"@prefix ex: <https://dev.civics.au/vocab#> .\n@prefix qudt: <http://qudt.org/schema/qudt/> .\nex:Gauge01 qudt:unit <http://qudt.org/vocab/unit/M3-PER-SEC> ; ex:flow \"14.2 m3/s\" .\n";
        let n3_claims = extract_claims_from_q42_or_n3(n3, "stream.n3").expect("N3 extracted");
        assert_eq!(n3_claims.len(), 2);
        assert_eq!(n3_claims[0].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_M3_PER_SEC));

        let stage_10d = encode_story_stage_holo_10d(project_iri).expect("stage 10d");
        let ten_d_claims =
            extract_claims_from_10d_or_hmc(&stage_10d, "story_stage.10d").expect(".10d extracted");
        assert!(ten_d_claims.iter().any(|c| c.statement.contains("PRV1")));
        assert!(ten_d_claims.iter().any(|c| c.statement.contains("MID2")));
        assert!(ten_d_claims.iter().any(|c| c.statement.contains("HOLO 0x0306")));

        let style_emf = encode_story_style_emf_v4(5778, 1.77, 0.01).expect("style emf");
        let pcm = synthesize_jl_cut_calibrated_pcm(&[FLICKS_PER_SECOND], 48_000, 0.08);
        let qac = encode_story_pcm_to_qac_v1(&pcm, 2, 48_000, 0, "test").expect("qac");
        let (bible_q42, _) = compile_story_bible_to_q42_volume(&StoryBibleVolumeSpec {
            project_iri: project_iri.to_string(),
            sanctuary_restricted: false,
            concepts: nodes,
            characters: Vec::new(),
            styles: Vec::new(),
            locations: Vec::new(),
            shots: Vec::new(),
        })
        .expect("bible q42");
        let hmc = pack_story_plenum_hmc(
            project_iri,
            &stage_10d,
            &style_emf,
            &qac,
            &bible_q42,
            &dag_q42,
        )
        .expect("QBDL .hmc packed");

        let hmc_claims =
            extract_claims_from_10d_or_hmc(&hmc, "StoryMaster.hmc").expect("HMC extracted");
        assert!(hmc_claims.iter().any(|c| c.statement.contains("QBDL SemanticModel")));
        assert!(hmc_claims.iter().any(|c| c.statement.contains("geometry/story_stage.10d")));
        assert!(hmc_claims.iter().any(|c| c.statement.contains("HOLO 0x0306")));
    }

    #[test]
    fn wellfair_fiduciary_vault_json_forces_sanctuary_taint_and_blocks_burst() {
        let vault_json = serde_json::to_vec(&json!({
            "vault_id": "sanctuary://vault/clinical-biometrics",
            "owner_did": "did:webizen:person:alex-mercer",
            "persona_context": "PersonalSanctuaryPersona",
            "spdx_license": "CC-BY-NC-ND-4.0",
            "records": [
                {
                    "id": "urn:wellfair:life_event:001",
                    "record_type": "LifeEventReport",
                    "title": "Resting heart rate & sleep recovery log",
                    "heart_rate": 64.0,
                    "unit": "Hz",
                    "sensitivity": "Restricted"
                },
                {
                    "id": "urn:wellfair:disputed_diagnosis:002",
                    "record_type": "DisputedDiagnosisReport",
                    "title": "Disputed autonomic classification",
                    "epistemic_status": "Disputed",
                    "dispute_reason": "Owner disputes third-party attribution"
                }
            ]
        }))
        .unwrap();

        let claims = extract_claims_from_wellfair_vault_json(
            &vault_json,
            "sanctuary://vault/clinical-biometrics.json",
        )
        .expect("WellFair vault extracted");
        assert_eq!(claims.len(), 2);
        assert!(claims.iter().all(|c| c.sanctuary_tainted_local_only));
        assert_eq!(claims[0].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_HERTZ));

        let concepts = to_zero_heap_concepts(&claims);
        let shot = [qualia_core_db::story_bible::ShotAuditRecord {
            shot_did_hash: q_hash("shot_001"),
            character_did_hash: q_hash("char_001"),
            style_did_hash: q_hash("style_001"),
            start_flick: 0,
            duration_flicks: FLICKS_PER_SECOND,
            concept_source_mask_u64: 0b1,
            requests_external_cloud_burst: true,
            line_of_action_180_valid: true,
            direct_sanctuary_taint: false,
            _pad: [0; 5],
        }];
        let mut violations = [StoryBibleViolation {
            code: StoryViolationCode::SentinelArenaBudgetExceeded,
            subject_did_hash: 0,
        }; 8];
        let mut quins = [NQuin::default(); 4];
        let verdict = audit_story_bible_zero_heap(
            &StoryProjectAuditInput {
                project_did_hash: q_hash("did:q42:story:wellfair-test"),
                flick_rate_per_second: FLICKS_PER_SECOND,
                active_arena_bytes: 0,
                concepts: &concepts,
                characters: &[],
                styles: &[],
                audiences: &[],
                shots: &shot,
            },
            &mut violations,
            &mut quins,
        );
        assert!(!verdict.admitted);
        assert_eq!(
            violations[0].code,
            StoryViolationCode::SanctuaryTaintedExternalBurstForbidden
        );
    }

    #[test]
    fn paged_q42_batching_lifts_64_claim_cap_deterministically() {
        let tmp = std::env::temp_dir().join(format!(
            "synth_multimodal_paged_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let mut csv = String::from("sample_id,temp_k,flow_m3_s,unit\n");
        for idx in 1..=140 {
            let temp = 285.0 + (idx as f64) * 0.1;
            let flow = 5.0 + (idx as f64) * 0.05;
            let unit = if idx % 2 == 0 { "K" } else { "m3/s" };
            csv.push_str(&format!("Sample_{idx:03},{temp:.2},{flow:.2},{unit}\n"));
        }
        let csv_path = tmp.join("long_series.csv");
        fs::write(&csv_path, csv.as_bytes()).unwrap();

        let proj_dir = tmp.join("project");
        let opts = MultimodalIngestOptions::default();
        let receipt_a = ingest_multimodal_source_paged(&csv_path, &proj_dir, &opts)
            .expect("140-row CSV paged ingest succeeds");
        let receipt_b = ingest_multimodal_source_paged(&csv_path, &proj_dir, &opts)
            .expect("second deterministic paged ingest succeeds");

        assert_eq!(receipt_a, receipt_b);
        assert_eq!(receipt_a.modality, SourceModality::Csv);
        assert_eq!(receipt_a.total_claim_count, 140);
        assert_eq!(receipt_a.max_nodes_per_sentinel_batch, MAX_CONCEPT_DAG_NODES);
        assert_eq!(receipt_a.batch_count, 3);
        assert_eq!(receipt_a.batches[0].claim_count, 64);
        assert_eq!(receipt_a.batches[1].claim_count, 64);
        assert_eq!(receipt_a.batches[2].claim_count, 12);
        assert_eq!(
            receipt_a.source_blake3_hex,
            blake3::hash(csv.as_bytes()).to_hex().to_string()
        );

        for batch in &receipt_a.batches {
            assert!(batch.claim_count <= MAX_CONCEPT_DAG_NODES);
            let q42_bytes = fs::read(&batch.q42_path).expect("paged .q42 on disk");
            let verified = verify_story_q42_volume(
                &q42_bytes,
                Some((batch.q42_lexicon_terms, batch.q42_quin_count)),
            )
            .expect("paged .q42 verified");
            assert!(verified.is_unified_volume);
        }

        let _ = fs::remove_dir_all(&tmp);
    }
}
