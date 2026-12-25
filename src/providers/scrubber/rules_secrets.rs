// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::rules::{is_token_boundary_before, prev_char, starts_with_ignore_ascii_case};

#[inline]
pub(super) fn is_secret_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'+' | b'/' | b'=' | b'~')
}

pub(super) fn scan_token_bytes(s: &str, start: usize) -> usize {
    let bytes = s.as_bytes();
    let mut end = start;
    while end < bytes.len() && is_secret_token_char(bytes[end]) {
        end += 1;
    }
    while end > start && matches!(bytes[end - 1], b'.' | b'-') {
        end -= 1;
    }
    end
}

pub(super) fn match_prefixed_secret_token(s: &str, i: usize) -> Option<usize> {
    if !is_token_boundary_before(s, i) {
        return None;
    }
    let rest = &s[i..];
    // JWT (`eyJ... . ... . ...`)
    if rest.starts_with("eyJ") {
        let end = scan_token_bytes(s, i);
        let tok = &s[i..end];
        let mut parts = tok.split('.');
        if let (Some(h), Some(p), Some(sig), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        {
            if h.len() >= 6 && p.len() >= 6 && sig.len() >= 6 {
                return Some(end);
            }
        }
    }

    let min_rest_len_prefixes: &[(&str, usize)] = &[
        ("github_pat_", 16),
        ("sk-proj-", 12),
        ("sk-ant-", 12),
        ("sk-live-", 12),
        ("sk-test-", 12),
        ("pk_live_", 12),
        ("pk_test_", 12),
        ("sk_live_", 12),
        ("sk_test_", 12),
        ("AIza", 16),
        ("AKIA", 16),
        ("ASIA", 16),
        ("ghp_", 12),
        ("gho_", 12),
        ("ghu_", 12),
        ("ghs_", 12),
        ("ghr_", 12),
        ("hf_", 12),
        ("sk-", 14),
    ];

    for &(prefix, min_suffix) in min_rest_len_prefixes {
        if rest.starts_with(prefix) {
            let end = scan_token_bytes(s, i);
            if end >= i + prefix.len() + min_suffix {
                return Some(end);
            }
        }
    }

    if rest.starts_with("xox") && rest.len() > 15 {
        let b3 = rest.as_bytes()[3];
        let b4 = rest.as_bytes()[4];
        if matches!(b3, b'b' | b'a' | b'p' | b'r' | b's') && b4 == b'-' {
            let end = scan_token_bytes(s, i);
            if end >= i + 15 {
                return Some(end);
            }
        }
    }

    None
}

const SECRET_KV_KEYS: &[&str] = &[
    "api_key",
    "apikey",
    "api-key",
    "api_token",
    "api-token",
    "access_token",
    "access-token",
    "auth_token",
    "auth-token",
    "bearer_token",
    "secret_key",
    "secret-key",
    "secret_token",
    "secret-token",
    "client_secret",
    "client-secret",
    "private_key",
    "private-key",
    "password",
    "passwd",
    "x-api-key",
    "authorization",
    "token",
    "secret",
];

pub(super) fn match_kv_secret(s: &str, i: usize) -> Option<(usize, usize)> {
    let prev = prev_char(s, i);
    let curr_byte = *s.as_bytes().get(i)?;
    let boundary_mode = match prev {
        None => 0u8, // clean separator boundary
        Some(ch) if !ch.is_ascii_alphanumeric() && ch != '_' && ch != '-' => 0u8,
        Some('_') | Some('-') => 1u8, // snake_case / kebab-case prefix (e.g. my_api_key, user-password)
        Some(ch) if ch.is_ascii_lowercase() && curr_byte.is_ascii_uppercase() => 1u8, // camelCase prefix
        Some(_) => 2u8, // unseparated alphanumeric prefix word (e.g. myapikey, synthtoken)
    };
    let rest = &s[i..];
    for key in SECRET_KV_KEYS {
        if boundary_mode == 2 && *key == "authorization" {
            continue;
        }
        if starts_with_ignore_ascii_case(rest, key) {
            let mut k_end = i + key.len();
            // Support JSON `"api_key": "..."` where key is followed by closing quote before `:`
            if s[k_end..].starts_with('"') || s[k_end..].starts_with('\'') {
                k_end += 1;
            }
            let bytes = s.as_bytes();
            let mut p = k_end;
            while p < bytes.len() && matches!(bytes[p], b' ' | b'\t') {
                p += 1;
            }
            if p >= bytes.len() || !matches!(bytes[p], b'=' | b':') {
                continue;
            }
            let sep = bytes[p];
            p += 1;
            while p < bytes.len() && matches!(bytes[p], b' ' | b'\t') {
                p += 1;
            }
            if p >= bytes.len() {
                continue;
            }
            if matches!(bytes[p], b'"' | b'\'') {
                let q = bytes[p] as char;
                let v_start = p + 1;
                if let Some(rel_close) = s[v_start..].find(q) {
                    let v_end = v_start + rel_close;
                    let val = &s[v_start..v_end];
                    if !val.is_empty() && !val.starts_with("[REDACTED") && !val.contains('\n') {
                        return Some((v_start, v_end));
                    }
                }
            } else {
                let v_end = scan_token_bytes(s, p);
                let val = &s[p..v_end];
                if *key == "authorization"
                    && (val.eq_ignore_ascii_case("bearer")
                        || val.eq_ignore_ascii_case("apikey")
                        || val.eq_ignore_ascii_case("basic")
                        || val.eq_ignore_ascii_case("token"))
                {
                    return None;
                }
                let min_len = if matches!(*key, "token" | "secret") && sep == b':' {
                    8
                } else {
                    4
                };
                if val.len() >= min_len && !val.starts_with("[REDACTED") {
                    return Some((p, v_end));
                }
            }
        }
    }
    None
}

pub(super) fn preceded_by_auth_header(input: &str, idx: usize) -> bool {
    let prefix = input[..idx].trim_end_matches([' ', '\t']);
    if let Some(before_sep) = prefix.strip_suffix(':').or_else(|| prefix.strip_suffix('=')) {
        let key_part = before_sep.trim_end_matches([' ', '\t', '"', '\'']);
        let lower = key_part.to_ascii_lowercase();
        return lower.ends_with("authorization")
            || lower.ends_with("proxy-auth")
            || lower.ends_with("x-auth");
    }
    let pb = prefix.as_bytes();
    if pb.len() >= 4 && pb[pb.len() - 4..].eq_ignore_ascii_case(b"auth") {
        return is_token_boundary_before(prefix, pb.len() - 4);
    }
    false
}

pub(super) fn is_basic_token_candidate(tok: &str) -> bool {
    if tok.len() < 4 {
        return false;
    }
    let mut upper_count = 0usize;
    let mut has_upper_after_first = false;
    let mut has_digit = false;
    let mut has_token_sym = false;
    for (idx, &b) in tok.as_bytes().iter().enumerate() {
        if b.is_ascii_uppercase() {
            upper_count += 1;
            if idx > 0 {
                has_upper_after_first = true;
            }
        } else if b.is_ascii_digit() {
            has_digit = true;
        } else if matches!(b, b'+' | b'/' | b'=' | b'_' | b'-' | b'.') {
            has_token_sym = true;
        }
    }
    has_upper_after_first || upper_count >= 2 || has_digit || has_token_sym
}

#[inline]
pub(super) fn is_email_local_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'%' | b'+' | b'-')
}

#[inline]
pub(super) fn is_email_domain_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')
}

pub(super) fn parse_ipv4_at(bytes: &[u8], start: usize) -> Option<usize> {
    if start > 0 && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'.') {
        return None;
    }
    let mut pos = start;
    for oct_idx in 0..4 {
        let oct_start = pos;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() && (pos - oct_start) < 3 {
            pos += 1;
        }
        let oct_len = pos - oct_start;
        if oct_len == 0 {
            return None;
        }
        if oct_len > 1 && bytes[oct_start] == b'0' {
            return None;
        }
        let val: u16 = std::str::from_utf8(&bytes[oct_start..pos])
            .ok()?
            .parse()
            .ok()?;
        if val > 255 {
            return None;
        }
        if oct_idx < 3 {
            if pos >= bytes.len() || bytes[pos] != b'.' {
                return None;
            }
            pos += 1;
        }
    }
    if pos < bytes.len() && (bytes[pos].is_ascii_alphanumeric() || bytes[pos] == b'.') {
        return None;
    }
    Some(pos)
}
