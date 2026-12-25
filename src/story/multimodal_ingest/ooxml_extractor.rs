// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use crate::story::ingest_and_audience::{IngestedClaimRecord, UncertainResidualRecord};

use super::csv_tsv::is_header_row;
use super::types_and_claims::{
    build_claim_record, extract_inline_citation, is_uncertain_statement, normalize_citation_iri,
    SourceModality,
};
use super::zip_reader::{extract_zip_entry, parse_zip_central_directory, ZipCdEntry};
use super::{DEFAULT_SPDX_LICENSE, DEFAULT_TRACK, MAX_ZIP_TOTAL_UNCOMPRESSED_BYTES};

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

fn strip_xml_tags_to_lines(
    xml: &str,
    block_end_tags: &[&str],
    cell_end_tags: &[&str],
) -> Vec<String> {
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
            let is_inline =
                c_header.contains("t=\"inlineStr\"") || c_header.contains("t='inlineStr'");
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

pub(super) fn extract_ooxml_internal(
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
            if (extra.name.starts_with("word/header")
                || extra.name.starts_with("word/footer")
                || extra.name == "word/footnotes.xml")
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
