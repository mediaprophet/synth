// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types_and_claims::is_valid_iri_syntax;
use super::{
    QUDT_CURRENCY_AUD, QUDT_UNIT_HERTZ, QUDT_UNIT_KELVIN, QUDT_UNIT_KILOGRAM, QUDT_UNIT_M3_PER_SEC,
    QUDT_UNIT_METRE, QUDT_UNIT_PERCENT, QUDT_UNIT_PPM, QUDT_UNIT_UNITLESS, QUDT_UNIT_W_PER_M2,
};

pub(super) fn contains_numeric_measurement(text: &str) -> bool {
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
