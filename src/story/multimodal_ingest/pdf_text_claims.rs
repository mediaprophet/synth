// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use crate::story::ingest_and_audience::{IngestedClaimRecord, UncertainResidualRecord};

use super::pdf_streams::{
    decode_pdf_hex_string, decode_pdf_literal_string, extract_pdf_metadata, extract_pdf_streams,
};
use super::types_and_claims::{
    build_claim_record, extract_inline_citation, is_uncertain_statement, normalize_citation_iri,
};
use super::{DEFAULT_SPDX_LICENSE, DEFAULT_TRACK};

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
            PdfToken::Op(op) => match op.as_str() {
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
                "'" | "\"" if in_text_obj => {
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
            },
            other => {
                if in_text_obj {
                    stack.push(other);
                }
            }
        }
    }
    lines
}

pub(super) fn extract_pdf_internal(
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
