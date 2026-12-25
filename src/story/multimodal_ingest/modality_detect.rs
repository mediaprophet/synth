// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::bundle::BUNDLE_MAGIC;
use qualia_core_db::container_10d::MAGIC_10D;
use qualia_core_db::q42_volume::Q42_MAGIC;
use std::path::Path;

use super::csv_tsv::detect_csv_or_tsv_delimiter;
use super::types_and_claims::SourceModality;
use super::zip_reader::parse_zip_central_directory;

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
            if entries.iter().any(|e| {
                e.name == "xl/sharedStrings.xml" || e.name.starts_with("xl/worksheets/sheet")
            }) {
                return Ok(SourceModality::OoxmlXlsx);
            }
        }
        return match ext.as_str() {
            "pptx" => Ok(SourceModality::OoxmlPptx),
            "xlsx" => Ok(SourceModality::OoxmlXlsx),
            _ => Ok(SourceModality::OoxmlDocx),
        };
    }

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

    let text = std::str::from_utf8(bytes).map_err(|_| {
        "unrecognized binary file format lacking valid PDF/ZIP/Q42/10D/HMC magic".to_string()
    })?;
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
    let non_empty_lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if non_empty_lines.len() >= 2
        && non_empty_lines[0].contains(',')
        && non_empty_lines[1].contains(',')
        && !non_empty_lines[0].starts_with('#')
    {
        return Ok(SourceModality::Csv);
    }

    Ok(SourceModality::PlainText)
}
