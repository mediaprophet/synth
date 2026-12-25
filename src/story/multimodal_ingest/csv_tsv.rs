// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use crate::story::ingest_and_audience::{IngestedClaimRecord, UncertainResidualRecord};

use super::qudt_detector::{contains_numeric_measurement, detect_qudt_unit_iri};
use super::types_and_claims::{
    build_claim_record, extract_inline_citation, is_uncertain_statement, is_valid_iri_syntax,
    normalize_citation_iri, SourceModality,
};
use super::{DEFAULT_SPDX_LICENSE, DEFAULT_TRACK, QUDT_UNIT_UNITLESS};

#[derive(Clone, Debug)]
struct CsvRecordSpan {
    fields: Vec<String>,
    start_line: usize,
    byte_span: [usize; 2],
}

pub(super) fn detect_csv_or_tsv_delimiter(text: &str, source_uri: &str) -> char {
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

pub(super) fn is_header_row(row: &[String]) -> bool {
    let non_empty: Vec<&str> = row
        .iter()
        .map(String::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if non_empty.is_empty() {
        return false;
    }
    let numeric_only = non_empty
        .iter()
        .filter(|s| s.parse::<f64>().is_ok())
        .count();
    numeric_only < non_empty.len()
}

pub(super) fn extract_csv_tsv_internal(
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
