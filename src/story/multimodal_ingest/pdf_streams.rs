// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::deflate_zlib::{inflate_deflate_raw, inflate_zlib};
use super::types_and_claims::PdfMetadata;
use super::MAX_ZIP_ENTRY_UNCOMPRESSED_BYTES;

pub(super) fn decode_pdf_literal_string(
    bytes: &[u8],
    start_after_open_paren: usize,
) -> Option<(String, usize)> {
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

pub(super) fn decode_pdf_hex_string(
    bytes: &[u8],
    start_after_open_angle: usize,
) -> Option<(String, usize)> {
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
    if after_trimmed.first().is_some_and(u8::is_ascii_digit) {
        return None;
    }
    num_str.parse::<usize>().ok()
}

pub(super) fn extract_pdf_streams(bytes: &[u8]) -> Vec<Vec<u8>> {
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
        let has_other_filter =
            dict.is_some_and(|d| d.windows(7).any(|w| w == b"/Filter") && !is_flate);

        if !is_image {
            if is_flate {
                if let Ok(decoded) = inflate_zlib(raw_stream, MAX_ZIP_ENTRY_UNCOMPRESSED_BYTES) {
                    streams.push(decoded);
                } else if let Ok(decoded) =
                    inflate_deflate_raw(raw_stream, MAX_ZIP_ENTRY_UNCOMPRESSED_BYTES)
                {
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
