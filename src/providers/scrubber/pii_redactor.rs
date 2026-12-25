// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::provenance::{RedactionCounts, ScrubbedPayload};
use super::rules::{
    is_did_id_char, is_token_boundary_before, match_filesystem_path, starts_with_ignore_ascii_case,
    NATURAL_PERSON_DID_PREFIXES, REDACTED_DID, REDACTED_EMAIL, REDACTED_IP, REDACTED_PATH,
    REDACTED_TOKEN,
};
use super::rules_secrets::{
    is_basic_token_candidate, is_email_domain_byte, is_email_local_byte, is_secret_token_char,
    match_kv_secret, match_prefixed_secret_token, parse_ipv4_at, preceded_by_auth_header,
    scan_token_bytes,
};

/// Scrub outbound prompt/JSON text of Windows/Unix filesystem paths, email addresses,
/// IPv4 addresses, API keys/tokens, and natural-person DIDs; records exact redaction
/// counts and a domain-separated BLAKE3 audit digest.
pub fn scrub_outbound_prompt_and_paths(input: &str) -> ScrubbedPayload {
    let original_blake3_hex = blake3::hash(input.as_bytes()).to_hex().to_string();
    let mut counts = RedactionCounts::default();

    let after_paths = redact_filesystem_paths(input, &mut counts.paths_redacted);
    let after_dids =
        redact_natural_person_dids(&after_paths, &mut counts.natural_person_dids_redacted);
    let after_tokens = redact_tokens_and_keys(&after_dids, &mut counts.tokens_redacted);
    let after_emails = redact_emails(&after_tokens, &mut counts.emails_redacted);
    let scrubbed_text = redact_ipv4s(&after_emails, &mut counts.ipv4_redacted);

    let scrubbed_blake3_hex = blake3::hash(scrubbed_text.as_bytes()).to_hex().to_string();
    let mut audit_h = blake3::Hasher::new_derive_key("qualia:synth:story:outbound-scrub-audit:v1");
    audit_h.update(original_blake3_hex.as_bytes());
    audit_h.update(scrubbed_blake3_hex.as_bytes());
    audit_h.update(&(counts.paths_redacted as u64).to_le_bytes());
    audit_h.update(&(counts.emails_redacted as u64).to_le_bytes());
    audit_h.update(&(counts.ipv4_redacted as u64).to_le_bytes());
    audit_h.update(&(counts.tokens_redacted as u64).to_le_bytes());
    audit_h.update(&(counts.natural_person_dids_redacted as u64).to_le_bytes());

    ScrubbedPayload {
        scrubbed_text,
        counts,
        original_blake3_hex,
        scrubbed_blake3_hex,
        audit_blake3_hex: audit_h.finalize().to_hex().to_string(),
    }
}

fn redact_filesystem_paths(input: &str, count: &mut usize) -> String {
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < input.len() {
        if let Some(end) = match_filesystem_path(input, i) {
            out.push_str(REDACTED_PATH);
            *count += 1;
            i = end;
        } else if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

fn redact_natural_person_dids(input: &str, count: &mut usize) -> String {
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < input.len() {
        let rest = &input[i..];
        let mut matched_end = None;
        if is_token_boundary_before(input, i) {
            for prefix in NATURAL_PERSON_DID_PREFIXES {
                if starts_with_ignore_ascii_case(rest, prefix) {
                    let mut end = i + prefix.len();
                    for (rel, ch) in input[end..].char_indices() {
                        if !is_did_id_char(ch) {
                            break;
                        }
                        end = i + prefix.len() + rel + ch.len_utf8();
                    }
                    while end > i + prefix.len()
                        && (input[..end].ends_with('.') || input[..end].ends_with(':'))
                    {
                        end -= 1;
                    }
                    if end > i + prefix.len() {
                        matched_end = Some(end);
                        break;
                    }
                }
            }
        }
        if let Some(end) = matched_end {
            out.push_str(REDACTED_DID);
            *count += 1;
            i = end;
        } else if let Some(ch) = rest.chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

fn redact_tokens_and_keys(input: &str, count: &mut usize) -> String {
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < input.len() {
        let rest = &input[i..];

        // `Bearer <token>`
        if is_token_boundary_before(input, i)
            && (starts_with_ignore_ascii_case(rest, "bearer ")
                || starts_with_ignore_ascii_case(rest, "bearer\t"))
        {
            let mut v_start = i + 7;
            while v_start < input.len() && input.as_bytes()[v_start].is_ascii_whitespace() {
                if input.as_bytes()[v_start] == b'\n' || input.as_bytes()[v_start] == b'\r' {
                    break;
                }
                v_start += 1;
            }
            let v_end = scan_token_bytes(input, v_start);
            if v_end >= v_start + 6 && !input[v_start..v_end].starts_with("[REDACTED") {
                out.push_str(&input[i..v_start]);
                out.push_str(REDACTED_TOKEN);
                *count += 1;
                i = v_end;
                continue;
            }
        }

        // `Basic <base64-or-token>` (`Authorization: Basic ...` and standalone `Basic ...`)
        if is_token_boundary_before(input, i)
            && (starts_with_ignore_ascii_case(rest, "basic ")
                || starts_with_ignore_ascii_case(rest, "basic\t"))
        {
            let mut v_start = i + 6;
            while v_start < input.len() && input.as_bytes()[v_start].is_ascii_whitespace() {
                if input.as_bytes()[v_start] == b'\n' || input.as_bytes()[v_start] == b'\r' {
                    break;
                }
                v_start += 1;
            }
            let mut v_end = scan_token_bytes(input, v_start);
            let bytes = input.as_bytes();
            if v_end > v_start
                && bytes.get(v_end) == Some(&b':')
                && bytes.get(v_end + 1).is_some_and(|&b| is_secret_token_char(b))
            {
                v_end = scan_token_bytes(input, v_end + 1);
            }
            let tok = &input[v_start..v_end];
            let basic_match = if preceded_by_auth_header(input, i) {
                tok.len() >= 4
            } else {
                is_basic_token_candidate(tok)
            };
            if basic_match && !tok.starts_with("[REDACTED") {
                out.push_str(&input[i..v_start]);
                out.push_str(REDACTED_TOKEN);
                *count += 1;
                i = v_end;
                continue;
            }
        }

        // `apikey token=<token>`
        if is_token_boundary_before(input, i)
            && starts_with_ignore_ascii_case(rest, "apikey token=")
        {
            let v_start = i + 13;
            let v_end = scan_token_bytes(input, v_start);
            if v_end >= v_start + 6 && !input[v_start..v_end].starts_with("[REDACTED") {
                out.push_str(&input[i..v_start]);
                out.push_str(REDACTED_TOKEN);
                *count += 1;
                i = v_end;
                continue;
            }
        }

        if let Some((v_start, v_end)) = match_kv_secret(input, i) {
            out.push_str(&input[i..v_start]);
            out.push_str(REDACTED_TOKEN);
            *count += 1;
            i = v_end;
            continue;
        }

        if let Some(end) = match_prefixed_secret_token(input, i) {
            out.push_str(REDACTED_TOKEN);
            *count += 1;
            i = end;
            continue;
        }

        if let Some(ch) = rest.chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

fn redact_emails(input: &str, count: &mut usize) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut last_copied = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'@' {
            let mut local_start = i;
            while local_start > last_copied && is_email_local_byte(bytes[local_start - 1]) {
                local_start -= 1;
            }
            let local = &bytes[local_start..i];

            let mut dom_end = i + 1;
            while dom_end < bytes.len() && is_email_domain_byte(bytes[dom_end]) {
                dom_end += 1;
            }
            while dom_end > i + 1 && matches!(bytes[dom_end - 1], b'.' | b'-') {
                dom_end -= 1;
            }
            let domain = &bytes[i + 1..dom_end];

            let local_valid = !local.is_empty()
                && !local.starts_with(b".")
                && !local.ends_with(b".")
                && (local_start == 0
                    || !(bytes[local_start - 1].is_ascii_alphanumeric()
                        || bytes[local_start - 1] == b'@'));

            let domain_str = std::str::from_utf8(domain).unwrap_or("");
            let domain_valid = !domain_str.is_empty()
                && domain_str.contains('.')
                && !domain_str.contains("..")
                && domain_str
                    .split('.')
                    .all(|lbl| !lbl.is_empty() && !lbl.starts_with('-') && !lbl.ends_with('-'))
                && domain_str
                    .rsplit('.')
                    .next()
                    .is_some_and(|tld| tld.len() >= 2 && tld.bytes().all(|b| b.is_ascii_alphabetic()));

            if local_valid && domain_valid {
                out.push_str(&input[last_copied..local_start]);
                out.push_str(REDACTED_EMAIL);
                *count += 1;
                last_copied = dom_end;
                i = dom_end;
                continue;
            }
        }
        i += 1;
    }

    out.push_str(&input[last_copied..]);
    out
}

fn redact_ipv4s(input: &str, count: &mut usize) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            if let Some(end) = parse_ipv4_at(bytes, i) {
                out.push_str(REDACTED_IP);
                *count += 1;
                i = end;
                continue;
            }
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}
