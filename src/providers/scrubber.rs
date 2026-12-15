//! FR-API-01: Outbound Sanctuary, PII, Filesystem Path & Image Metadata Scrubber.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Enforces UDHR Article 27(2) / ICESCR Article 15(1)(c) human-rights protections
//! and `Sphere::Selfhood` Sanctuary boundary invariants prior to any external egress.

use qualia_core_db::story_bible::{SignedVoiceConsentVaultEntry, CONSENT_SCOPE_EXTERNAL_BURST};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

const REDACTED_PATH: &str = "[REDACTED_PATH]";
const REDACTED_EMAIL: &str = "[REDACTED_EMAIL]";
const REDACTED_IP: &str = "[REDACTED_IP]";
const REDACTED_TOKEN: &str = "[REDACTED_TOKEN]";
const REDACTED_DID: &str = "[REDACTED_DID]";

pub const PNG_SIGNATURE: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RedactionCounts {
    pub paths_redacted: usize,
    pub emails_redacted: usize,
    pub ipv4_redacted: usize,
    pub tokens_redacted: usize,
    pub natural_person_dids_redacted: usize,
}

impl RedactionCounts {
    pub fn total(&self) -> usize {
        self.paths_redacted
            + self.emails_redacted
            + self.ipv4_redacted
            + self.tokens_redacted
            + self.natural_person_dids_redacted
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScrubbedPayload {
    pub scrubbed_text: String,
    pub counts: RedactionCounts,
    pub original_blake3_hex: String,
    pub scrubbed_blake3_hex: String,
    pub audit_blake3_hex: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplicitExternalDisclosureOverride {
    pub human_signed_reason: String,
    pub custodian_attestation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub natural_person_did: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qecp87_signature_hex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qecp_consent_wire: Option<Vec<u8>>,
    pub approved_at_unix: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisclosureAuditReceipt {
    pub custodian_attestation_id: String,
    pub approved_at_unix: u64,
    pub qecp_cryptographically_verified: bool,
    pub disclosure_audit_blake3: String,
}

impl ExplicitExternalDisclosureOverride {
    pub fn new(
        human_signed_reason: impl Into<String>,
        custodian_attestation_id: impl Into<String>,
        approved_at_unix: u64,
    ) -> Self {
        Self {
            human_signed_reason: human_signed_reason.into(),
            custodian_attestation_id: custodian_attestation_id.into(),
            natural_person_did: None,
            qecp87_signature_hex: None,
            qecp_consent_wire: None,
            approved_at_unix,
        }
    }

    pub fn with_qecp_consent_wire(mut self, qecp_consent_wire: Vec<u8>) -> Self {
        self.qecp_consent_wire = Some(qecp_consent_wire);
        self
    }

    pub fn validate_egress(
        &self,
        sanctuary_tainted_local_only: bool,
    ) -> Result<DisclosureAuditReceipt, String> {
        if sanctuary_tainted_local_only {
            return Err(
                "SanctuaryScrubberGate permission_denied: Sphere::Selfhood TaintedLocalOnly data is strictly blocked from external egress even with ExplicitExternalDisclosureOverride"
                    .to_string(),
            );
        }

        let reason = self.human_signed_reason.trim();
        if reason.is_empty()
            || matches!(
                reason.to_ascii_lowercase().as_str(),
                "none" | "n/a" | "null" | "placeholder"
            )
        {
            return Err(
                "ExplicitExternalDisclosureOverride rejected: non-empty human_signed_reason is required"
                    .to_string(),
            );
        }

        let attestation = self.custodian_attestation_id.trim();
        if attestation.is_empty()
            || matches!(
                attestation.to_ascii_lowercase().as_str(),
                "none" | "n/a" | "null" | "placeholder"
            )
        {
            return Err(
                "ExplicitExternalDisclosureOverride rejected: non-empty custodian_attestation_id / QECP attestation ID is required"
                    .to_string(),
            );
        }

        let wire = self.qecp_consent_wire.as_deref().ok_or_else(|| {
            "ExplicitExternalDisclosureOverride rejected: mandatory QECP-87 signed qecp_consent_wire is required"
                .to_string()
        })?;
        let decoded = SignedVoiceConsentVaultEntry::decode_slice(wire).map_err(|e| {
            format!("ExplicitExternalDisclosureOverride QECP consent decode failed: {e:?}")
        })?;
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(self.approved_at_unix);
        let claim = decoded.verify_to_consent_claim_zero_heap(
            now_unix,
            CONSENT_SCOPE_EXTERNAL_BURST,
            None,
        );
        if !claim.qecp_ed25519_verified || !claim.qecp_ml_dsa_87_verified {
            return Err(
                "ExplicitExternalDisclosureOverride rejected: CNSA 2.0 QECP-87 dual signature verification failed"
                    .to_string(),
            );
        }
        if claim.consent_revoked {
            return Err(
                "ExplicitExternalDisclosureOverride rejected: QECP external-burst consent grant is revoked, expired, or missing CONSENT_SCOPE_EXTERNAL_BURST"
                    .to_string(),
            );
        }

        let mut h = blake3::Hasher::new_derive_key("qualia:synth:story:external-disclosure:v1");
        h.update(&(reason.len() as u32).to_le_bytes());
        h.update(reason.as_bytes());
        h.update(&(attestation.len() as u32).to_le_bytes());
        h.update(attestation.as_bytes());
        h.update(&self.approved_at_unix.to_le_bytes());
        h.update(&[1u8]);

        Ok(DisclosureAuditReceipt {
            custodian_attestation_id: attestation.to_string(),
            approved_at_unix: self.approved_at_unix,
            qecp_cryptographically_verified: true,
            disclosure_audit_blake3: h.finalize().to_hex().to_string(),
        })
    }
}

pub fn enforce_external_disclosure_gate(
    sanctuary_tainted_local_only: bool,
    override_opt: Option<&ExplicitExternalDisclosureOverride>,
) -> Result<DisclosureAuditReceipt, String> {
    if sanctuary_tainted_local_only {
        return Err(
            "SanctuaryScrubberGate permission_denied: Sphere::Selfhood TaintedLocalOnly data is strictly blocked from external egress"
                .to_string(),
        );
    }
    let ov = override_opt.ok_or_else(|| {
        "SanctuaryScrubberGate permission_denied: ExplicitExternalDisclosureOverride required before non-tainted external egress"
            .to_string()
    })?;
    ov.validate_egress(false)
}

/// Scrub outbound prompt/JSON text of Windows/Unix filesystem paths, email addresses,
/// IPv4 addresses, API keys/tokens, and natural-person DIDs; records exact redaction
/// counts and a domain-separated BLAKE3 audit digest.
pub fn scrub_outbound_prompt_and_paths(input: &str) -> ScrubbedPayload {
    let original_blake3_hex = blake3::hash(input.as_bytes()).to_hex().to_string();
    let mut counts = RedactionCounts::default();

    let after_paths = redact_filesystem_paths(input, &mut counts.paths_redacted);
    let after_dids = redact_natural_person_dids(&after_paths, &mut counts.natural_person_dids_redacted);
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

#[inline]
fn prev_char(s: &str, idx: usize) -> Option<char> {
    if idx == 0 {
        None
    } else {
        s[..idx].chars().next_back()
    }
}

#[inline]
fn is_path_prefix_boundary(s: &str, idx: usize) -> bool {
    match prev_char(s, idx) {
        None => true,
        Some(ch) => matches!(
            ch,
            ' ' | '\t'
                | '\n'
                | '\r'
                | '"'
                | '\''
                | '('
                | '['
                | '{'
                | '<'
                | '='
                | ','
                | ';'
                | ':'
        ),
    }
}

#[inline]
fn is_unquoted_path_stop(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            '"' | '\'' | ',' | ';' | ')' | ']' | '}' | '>' | '<' | '|'
        )
}

fn scan_path_end(s: &str, start: usize, quote_char: Option<char>) -> usize {
    if let Some(q) = quote_char {
        let mut idx = start;
        while idx < s.len() {
            let rest = &s[idx..];
            if rest.starts_with('\n') || rest.starts_with('\r') {
                return idx;
            }
            if q == '"' && rest.starts_with('\\') {
                let after = &rest[1..];
                if after.starts_with('\\') || after.starts_with('"') {
                    idx += 2;
                    continue;
                }
            }
            if let Some(ch) = rest.chars().next() {
                if ch == q {
                    return idx;
                }
                idx += ch.len_utf8();
            } else {
                break;
            }
        }
        return idx;
    }

    let mut end = start;
    for (rel, ch) in s[start..].char_indices() {
        if is_unquoted_path_stop(ch) {
            break;
        }
        end = start + rel + ch.len_utf8();
    }
    while end > start && s[..end].ends_with('.') {
        end -= 1;
    }
    end
}

fn starts_with_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    hb.len() >= nb.len() && hb[..nb.len()].eq_ignore_ascii_case(nb)
}

const UNIX_SYSTEM_ROOTS: &[&str] = &[
    "/home/",
    "/Users/",
    "/root/",
    "/var/",
    "/etc/",
    "/tmp/",
    "/opt/",
    "/mnt/",
    "/srv/",
    "/usr/",
    "/private/",
    "/Volumes/",
    "/media/",
    "/run/",
    "/proc/",
    "/sys/",
    "/dev/",
];

fn match_filesystem_path(s: &str, i: usize) -> Option<usize> {
    if !is_path_prefix_boundary(s, i) {
        return None;
    }
    let rest = &s[i..];
    let opening_quote = match prev_char(s, i) {
        Some('"') => Some('"'),
        Some('\'') => Some('\''),
        _ => None,
    };

    if starts_with_ignore_ascii_case(rest, "file://") {
        let end = scan_path_end(s, i + 7, opening_quote);
        if end > i + 7 {
            return Some(end);
        }
    }

    // Windows UNC paths (`\\server\share\...`, `\\?\C:\...`, or JSON-escaped `\\\\server\\share\\...`)
    if rest.starts_with("\\\\") {
        let after_slashes = &rest[2..];
        let mut skip = 2usize;
        if after_slashes.starts_with("\\\\") {
            skip = 4;
        }
        let body = &rest[skip..];
        if let Some(first_ch) = body.chars().next() {
            if !first_ch.is_whitespace()
                && !matches!(first_ch, '"' | '\'' | '\\' | '/')
                && body.contains('\\')
            {
                let end = scan_path_end(s, i + skip, opening_quote);
                if end > i + skip + 1 {
                    return Some(end);
                }
            }
        }
    }

    // Windows drive paths (`C:\...`, `C:/...`, `D:\\...`)
    let bytes = rest.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
    {
        let end = scan_path_end(s, i + 3, opening_quote);
        if end >= i + 3 {
            return Some(end);
        }
    }

    // Unix absolute system/home paths (boundary check prevents matching `https://host/home/...`)
    for prefix in UNIX_SYSTEM_ROOTS {
        if rest.starts_with(prefix) {
            let end = scan_path_end(s, i + prefix.len(), opening_quote);
            if end >= i + prefix.len() {
                return Some(end);
            }
        }
    }

    None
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

const NATURAL_PERSON_DID_PREFIXES: &[&str] = &[
    "did:q42:person:",
    "did:q42:natural_person:",
    "did:q42:natural-person:",
    "did:q42:actor:",
    "did:q42:steward:",
    "did:q42:custodian:",
    "did:q42:user:",
    "did:q42:author:",
    "did:q42:guardian:",
    "did:webizen:person:",
    "did:webizen:selfhood:",
    "did:webizen:agent:",
    "did:webizen:natural:",
    "did:webizen:natural-person:",
    "did:webizen:user:",
    "did:webizen:steward:",
    "did:webizen:custodian:",
    "did:qi:",
    "did:key:",
    "did:pkh:",
    "did:plc:",
    "did:person:",
];

#[inline]
fn is_token_boundary_before(s: &str, idx: usize) -> bool {
    match prev_char(s, idx) {
        None => true,
        Some(ch) => !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '-'),
    }
}

#[inline]
fn is_did_id_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-' | ':' | '%' | '#')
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

#[inline]
fn is_secret_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'+' | b'/' | b'=' | b'~')
}

fn scan_token_bytes(s: &str, start: usize) -> usize {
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

fn match_prefixed_secret_token(s: &str, i: usize) -> Option<usize> {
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

fn match_kv_secret(s: &str, i: usize) -> Option<(usize, usize)> {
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

fn preceded_by_auth_header(input: &str, idx: usize) -> bool {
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

fn is_basic_token_candidate(tok: &str) -> bool {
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

#[inline]
fn is_email_local_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'%' | b'+' | b'-')
}

#[inline]
fn is_email_domain_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')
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

fn parse_ipv4_at(bytes: &[u8], start: usize) -> Option<usize> {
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

/// Standard IEEE 802.3 CRC-32 (`0xEDB88320` reflected polynomial), as required by ISO/IEC 15948 PNG.
pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320u32 & mask);
        }
    }
    !crc
}

/// Construct a valid PNG chunk (`length || type || data || IEEE CRC-32`).
pub fn build_png_chunk(chunk_type: [u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + data.len());
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&chunk_type);
    out.extend_from_slice(data);
    let crc = crc32_ieee(&out[4..]);
    out.extend_from_slice(&crc.to_be_bytes());
    out
}

/// Verify PNG signature, `IHDR`/`IDAT`/`IEND` structure, and IEEE CRC-32 on every chunk.
pub fn verify_png_crc_integrity(bytes: &[u8]) -> Result<Vec<[u8; 4]>, String> {
    if bytes.len() < 8 + 12 || bytes[0..8] != PNG_SIGNATURE {
        return Err("Invalid PNG signature".to_string());
    }
    let mut cursor = 8usize;
    let mut chunk_types = Vec::new();
    let mut seen_ihdr = false;
    let mut seen_idat = false;
    let mut seen_iend = false;

    while cursor < bytes.len() {
        if cursor + 12 > bytes.len() {
            return Err("Truncated PNG chunk header".to_string());
        }
        let len = u32::from_be_bytes([
            bytes[cursor],
            bytes[cursor + 1],
            bytes[cursor + 2],
            bytes[cursor + 3],
        ]) as usize;
        if len > 0x7FFF_FFFF {
            return Err("PNG chunk length exceeds 31-bit specification limit".to_string());
        }
        let type_start = cursor + 4;
        let data_start = cursor + 8;
        let data_end = data_start
            .checked_add(len)
            .ok_or_else(|| "PNG chunk length overflow".to_string())?;
        let crc_end = data_end
            .checked_add(4)
            .ok_or_else(|| "PNG CRC offset overflow".to_string())?;
        if crc_end > bytes.len() {
            return Err("Truncated PNG chunk payload or CRC".to_string());
        }
        let chunk_type: [u8; 4] = bytes[type_start..data_start]
            .try_into()
            .map_err(|_| "Invalid PNG chunk type".to_string())?;
        if !chunk_type.iter().all(|b| b.is_ascii_alphabetic()) {
            return Err("Non-alphabetic PNG chunk type".to_string());
        }
        let expected_crc = u32::from_be_bytes([
            bytes[data_end],
            bytes[data_end + 1],
            bytes[data_end + 2],
            bytes[data_end + 3],
        ]);
        let actual_crc = crc32_ieee(&bytes[type_start..data_end]);
        if actual_crc != expected_crc {
            return Err(format!(
                "PNG CRC-32 mismatch on chunk `{}`: expected 0x{expected_crc:08X}, got 0x{actual_crc:08X}",
                String::from_utf8_lossy(&chunk_type)
            ));
        }

        if chunk_types.is_empty() && &chunk_type != b"IHDR" {
            return Err("PNG must begin with IHDR chunk".to_string());
        }
        if &chunk_type == b"IHDR" {
            if len != 13 {
                return Err("PNG IHDR chunk must be 13 bytes".to_string());
            }
            seen_ihdr = true;
        } else if &chunk_type == b"IDAT" {
            seen_idat = true;
        } else if &chunk_type == b"IEND" {
            if len != 0 {
                return Err("PNG IEND chunk must have length 0".to_string());
            }
            seen_iend = true;
            chunk_types.push(chunk_type);
            cursor = crc_end;
            break;
        }
        chunk_types.push(chunk_type);
        cursor = crc_end;
    }

    if !seen_ihdr || !seen_idat || !seen_iend || cursor != bytes.len() {
        return Err("Malformed or truncated PNG chunk stream".to_string());
    }
    Ok(chunk_types)
}

fn strip_png_metadata_chunks(bytes: &[u8]) -> Result<Vec<u8>, String> {
    verify_png_crc_integrity(bytes)?;

    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&PNG_SIGNATURE);

    let mut cursor = 8usize;
    while cursor < bytes.len() {
        let len = u32::from_be_bytes([
            bytes[cursor],
            bytes[cursor + 1],
            bytes[cursor + 2],
            bytes[cursor + 3],
        ]) as usize;
        let chunk_end = cursor + 12 + len;
        let chunk_type = &bytes[cursor + 4..cursor + 8];
        let is_metadata = matches!(chunk_type, b"tEXt" | b"iTXt" | b"zTXt" | b"eXIf");
        if !is_metadata {
            out.extend_from_slice(&bytes[cursor..chunk_end]);
        }
        cursor = chunk_end;
        if chunk_type == b"IEND" {
            break;
        }
    }
    verify_png_crc_integrity(&out)?;
    Ok(out)
}

fn strip_jpeg_metadata_segments(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return Err("Invalid JPEG SOI header".to_string());
    }

    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&[0xFF, 0xD8]);

    let mut pos = 2usize;
    let mut seen_sos = false;
    let mut seen_eoi = false;

    while pos < bytes.len() {
        if bytes[pos] != 0xFF {
            return Err("Malformed JPEG marker alignment".to_string());
        }
        while pos < bytes.len() && bytes[pos] == 0xFF {
            pos += 1;
        }
        if pos >= bytes.len() {
            return Err("Truncated JPEG marker".to_string());
        }
        let marker = bytes[pos];
        pos += 1;

        if marker == 0xD9 {
            out.extend_from_slice(&[0xFF, 0xD9]);
            seen_eoi = true;
            break;
        }
        if marker == 0x00 {
            return Err("Unexpected stuffed 0xFF00 outside JPEG scan".to_string());
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) || marker == 0xD8 {
            out.extend_from_slice(&[0xFF, marker]);
            continue;
        }

        if pos + 2 > bytes.len() {
            return Err("Truncated JPEG segment length".to_string());
        }
        let seg_len = u16::from_be_bytes([bytes[pos], bytes[pos + 1]]) as usize;
        if seg_len < 2 || pos + seg_len > bytes.len() {
            return Err("Invalid or truncated JPEG segment bounds".to_string());
        }

        if marker == 0xDA {
            // SOS header + entropy-coded pixel scan
            out.extend_from_slice(&[0xFF, 0xDA]);
            out.extend_from_slice(&bytes[pos..pos + seg_len]);
            pos += seg_len;
            seen_sos = true;

            while pos < bytes.len() {
                if bytes[pos] != 0xFF {
                    out.push(bytes[pos]);
                    pos += 1;
                    continue;
                }
                let mut peek = pos + 1;
                while peek < bytes.len() && bytes[peek] == 0xFF {
                    peek += 1;
                }
                if peek >= bytes.len() {
                    return Err("Truncated JPEG entropy-coded scan".to_string());
                }
                let next_m = bytes[peek];
                if next_m == 0x00 || (0xD0..=0xD7).contains(&next_m) {
                    out.extend_from_slice(&bytes[pos..=peek]);
                    pos = peek + 1;
                } else {
                    break;
                }
            }
            continue;
        }

        // Strip APP1 (EXIF/XMP), APP2 (ICC/FPXR/Extended XMP), APP12 (PictureInfo/Ducky),
        // APP13 (Photoshop/IPTC), APP14 (Adobe/vendor metadata), COM
        let strip_segment = matches!(marker, 0xE1 | 0xE2 | 0xEC | 0xED | 0xEE | 0xFE);
        if !strip_segment {
            out.extend_from_slice(&[0xFF, marker]);
            out.extend_from_slice(&bytes[pos..pos + seg_len]);
        }
        pos += seg_len;
    }

    if !seen_sos || !seen_eoi {
        return Err("Malformed JPEG stream missing SOS scan or EOI".to_string());
    }
    Ok(out)
}

/// Strip JPEG `APP1`/`APP2`/`APP12`/`APP13`/`APP14`/`COM` (EXIF/XMP/IPTC/vendor/comment)
/// segments (and any trailing bytes after EOI) plus PNG `tEXt`/`iTXt`/`zTXt`/`eXIf` chunks from
/// outbound conditioning images while preserving pixel data and IEEE CRC-32 integrity. Fails
/// closed on malformed or unsupported bytes.
pub fn strip_image_metadata_chunks(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() >= 8 && bytes[0..8] == PNG_SIGNATURE {
        strip_png_metadata_chunks(bytes)
    } else if bytes.len() >= 4 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        strip_jpeg_metadata_segments(bytes)
    } else {
        Err("Unsupported or malformed conditioning image (expected PNG or JPEG)".to_string())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use qualia_core_db::crypto::network::qecp::QecpSecretKey87;
    use qualia_core_db::q_hash;
    use qualia_core_db::story_bible::{VoiceConsentGrant, SIGNED_VOICE_CONSENT_WIRE_LEN};

    fn adler32(data: &[u8]) -> u32 {
        let mut a = 1u32;
        let mut b = 0u32;
        for &byte in data {
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16) | a
    }

    pub(crate) fn build_test_png_with_metadata() -> (Vec<u8>, Vec<u8>) {
        // Valid 2x2 RGBA PNG with real stored-deflate IDAT + tEXt, iTXt, zTXt, eXIf
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&2u32.to_be_bytes());
        ihdr.extend_from_slice(&2u32.to_be_bytes());
        ihdr.push(8); // bit depth
        ihdr.push(6); // RGBA
        ihdr.push(0); // compression
        ihdr.push(0); // filter
        ihdr.push(0); // interlace

        // 2 rows * (1 filter byte + 2*4 RGBA bytes) = 18 bytes
        let raw_scanlines = [
            0u8, 255, 10, 20, 255, 128, 64, 32, 255, // row 0
            0u8, 10, 200, 30, 255, 40, 50, 220, 255, // row 1
        ];
        let mut zlib = Vec::new();
        zlib.push(0x78);
        zlib.push(0x01);
        zlib.push(0x01); // BFINAL=1, BTYPE=00 (stored)
        let len = raw_scanlines.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(&raw_scanlines);
        zlib.extend_from_slice(&adler32(&raw_scanlines).to_be_bytes());

        let mut png = Vec::new();
        png.extend_from_slice(&PNG_SIGNATURE);
        png.extend_from_slice(&build_png_chunk(*b"IHDR", &ihdr));
        png.extend_from_slice(&build_png_chunk(
            *b"tEXt",
            b"Author\0Timothy at /home/alice/secret.png",
        ));
        png.extend_from_slice(&build_png_chunk(
            *b"iTXt",
            b"XML:com.adobe.xmp\0\0\0\0\0<x:xmpmeta>alice@example.com</x:xmpmeta>",
        ));
        png.extend_from_slice(&build_png_chunk(
            *b"zTXt",
            b"Comment\0\x00\x78\x9c\x03\x00\x00\x00\x00\x01",
        ));
        png.extend_from_slice(&build_png_chunk(
            *b"eXIf",
            b"MM\x00*\x00\x00\x00\x08\x00\x00\x00\x00",
        ));
        let idat_chunk = build_png_chunk(*b"IDAT", &zlib);
        png.extend_from_slice(&idat_chunk);
        png.extend_from_slice(&build_png_chunk(*b"IEND", &[]));
        (png, zlib)
    }

    pub(crate) fn make_signed_test_disclosure_override(
        reason: &str,
        attestation_id: &str,
    ) -> ExplicitExternalDisclosureOverride {
        let (sk, _) = QecpSecretKey87::derive_from_master_seed(&[0x33u8; 32], b"custodian-01");
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let grant = VoiceConsentGrant {
            principal_did_hash: q_hash("did:q42:person:custodian-01"),
            character_did_hash: q_hash("char:narrator"),
            project_did_hash: q_hash("did:q42:story:creek"),
            issued_at_unix: now_unix.saturating_sub(60),
            expires_at_unix: now_unix.saturating_add(86_400),
            scope_flags: CONSENT_SCOPE_EXTERNAL_BURST,
            depicts_living_natural_person: false,
            typed_as_owl_thing_or_artifact: false,
            revoked: false,
            _pad: 0,
        };
        let signed = SignedVoiceConsentVaultEntry::sign_deterministic(&sk, grant).unwrap();
        let mut wire = [0u8; SIGNED_VOICE_CONSENT_WIRE_LEN];
        signed.encode_into(&mut wire);
        ExplicitExternalDisclosureOverride::new(reason, attestation_id, now_unix)
            .with_qecp_consent_wire(wire.to_vec())
    }

    pub(crate) fn build_test_jpeg_with_metadata() -> Vec<u8> {
        let mut jpeg = Vec::new();
        jpeg.extend_from_slice(&[0xFF, 0xD8]); // SOI
        // APP0 JFIF (must be preserved)
        jpeg.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x10]);
        jpeg.extend_from_slice(b"JFIF\x00\x01\x01\x00\x00\x01\x00\x01\x00\x00");
        // APP1 EXIF (must be stripped)
        let exif = b"Exif\x00\x00GPS:192.168.1.42:/Users/alice/cam.raw";
        jpeg.extend_from_slice(&[0xFF, 0xE1]);
        jpeg.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        jpeg.extend_from_slice(exif);
        // APP2 ICC/Extended XMP (must be stripped)
        let app2 = b"ICC_PROFILE_SECRET_SERIAL_9911";
        jpeg.extend_from_slice(&[0xFF, 0xE2]);
        jpeg.extend_from_slice(&((app2.len() + 2) as u16).to_be_bytes());
        jpeg.extend_from_slice(app2);
        // APP12 PictureInfo / Ducky (must be stripped)
        let app12 = b"Ducky_APP12_DEVICE_SERIAL_42";
        jpeg.extend_from_slice(&[0xFF, 0xEC]);
        jpeg.extend_from_slice(&((app12.len() + 2) as u16).to_be_bytes());
        jpeg.extend_from_slice(app12);
        // APP13 IPTC (must be stripped)
        let iptc = b"Photoshop 3.0\0IPTC_AUTHOR";
        jpeg.extend_from_slice(&[0xFF, 0xED]);
        jpeg.extend_from_slice(&((iptc.len() + 2) as u16).to_be_bytes());
        jpeg.extend_from_slice(iptc);
        // APP14 Adobe vendor tag (must be stripped)
        let app14 = b"Adobe\x00\x64\x80\x00\x00\x00\x00_APP14";
        jpeg.extend_from_slice(&[0xFF, 0xEE]);
        jpeg.extend_from_slice(&((app14.len() + 2) as u16).to_be_bytes());
        jpeg.extend_from_slice(app14);
        // COM comment (must be stripped)
        let com = b"captured on C:\\Users\\Alice\\Desktop\\rig.cfg";
        jpeg.extend_from_slice(&[0xFF, 0xFE]);
        jpeg.extend_from_slice(&((com.len() + 2) as u16).to_be_bytes());
        jpeg.extend_from_slice(com);
        // SOF0 header (must be preserved)
        jpeg.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0x02, 0x00, 0x02, 0x01, 0x01, 0x11, 0x00]);
        // SOS + entropy scan with stuffed 0xFF 0x00 and RST0 0xFF 0xD0
        jpeg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00]);
        jpeg.extend_from_slice(&[0x12, 0xFF, 0x00, 0x34, 0xFF, 0xD0, 0x56, 0x78]);
        jpeg.extend_from_slice(&[0xFF, 0xD9]); // EOI
        // Trailing post-EOI payload (must be stripped)
        jpeg.extend_from_slice(b"TRAILING_POST_EOI_SECRET");
        jpeg
    }

    #[test]
    fn scrub_strips_windows_unc_unix_paths_emails_ipv4_tokens_and_person_dids_while_keeping_urls_and_story_dids(
    ) {
        let prompt = concat!(
            "Scene from C:\\Users\\Alice\\Secret\\shot.exr and \\\\nas01\\sanctuary\\vault\\ref.png ",
            "and /home/alice/projects/key.pem plus file:///tmp/render_01.exr. ",
            "Contact alice.mercer@example.org or node 192.168.14.22:8443. ",
            "Auth Bearer sk-proj-abcd1234567890efghij and api_key=wf_secret_token_99887766. ",
            "Owner did:q42:person:alice-mercer and did:webizen:person:bob-smith ",
            "for did:q42:story:creek-restoration at https://ns.webcivics.net/home/ontology"
        );

        let res = scrub_outbound_prompt_and_paths(prompt);
        assert_eq!(res.counts.paths_redacted, 4);
        assert_eq!(res.counts.emails_redacted, 1);
        assert_eq!(res.counts.ipv4_redacted, 1);
        assert!(res.counts.tokens_redacted >= 2);
        assert_eq!(res.counts.natural_person_dids_redacted, 2);

        assert!(!res.scrubbed_text.contains("C:\\Users\\Alice"));
        assert!(!res.scrubbed_text.contains("nas01"));
        assert!(!res.scrubbed_text.contains("/home/alice"));
        assert!(!res.scrubbed_text.contains("render_01.exr"));
        assert!(!res.scrubbed_text.contains("alice.mercer@example.org"));
        assert!(!res.scrubbed_text.contains("192.168.14.22"));
        assert!(!res.scrubbed_text.contains("sk-proj-abcd1234567890efghij"));
        assert!(!res.scrubbed_text.contains("wf_secret_token_99887766"));
        assert!(!res.scrubbed_text.contains("did:q42:person:alice-mercer"));
        assert!(!res.scrubbed_text.contains("did:webizen:person:bob-smith"));

        // Non-PII story DID and public HTTPS URL remain intact
        assert!(res.scrubbed_text.contains("did:q42:story:creek-restoration"));
        assert!(res
            .scrubbed_text
            .contains("https://ns.webcivics.net/home/ontology"));
        assert_eq!(res.audit_blake3_hex.len(), 64);
    }

    #[test]
    fn strip_png_removes_text_itxt_ztxt_exif_and_preserves_pixels_and_crc() {
        let (png, expected_zlib_idat) = build_test_png_with_metadata();
        let cleaned = strip_image_metadata_chunks(&png).expect("strip PNG metadata");
        let kept_chunks = verify_png_crc_integrity(&cleaned).expect("valid PNG CRCs after strip");

        assert_eq!(kept_chunks, vec![*b"IHDR", *b"IDAT", *b"IEND"]);
        let cleaned_lossy = String::from_utf8_lossy(&cleaned);
        assert!(!cleaned_lossy.contains("alice@example.com"));
        assert!(!cleaned_lossy.contains("/home/alice"));

        // Verify exact IDAT zlib payload survived untouched
        assert!(cleaned
            .windows(expected_zlib_idat.len())
            .any(|w| w == expected_zlib_idat.as_slice()));

        // Corrupt a CRC byte and confirm fail-closed rejection
        let mut corrupt = png.clone();
        let last_idx = corrupt.len() - 1;
        corrupt[last_idx] ^= 0xFF;
        assert!(strip_image_metadata_chunks(&corrupt).is_err());
    }

    #[test]
    fn scrub_redacts_basic_auth_and_prefixed_snake_kebab_keys() {
        let prompt = concat!(
            "Authorization: Basic dXNlcjpwYXNz and standalone Basic YWRtaW46cGFzcw== ",
            "with my_api_key=abc123456, synth_token=xyz987654, openai_secret=opsec_9911, ",
            "and user-password=secretpass. Basic lighting in a basic forest stays intact."
        );
        let res = scrub_outbound_prompt_and_paths(prompt);
        assert!(!res.scrubbed_text.contains("dXNlcjpwYXNz"));
        assert!(!res.scrubbed_text.contains("YWRtaW46cGFzcw=="));
        assert!(!res.scrubbed_text.contains("abc123456"));
        assert!(!res.scrubbed_text.contains("xyz987654"));
        assert!(!res.scrubbed_text.contains("opsec_9911"));
        assert!(!res.scrubbed_text.contains("secretpass"));
        assert!(res.scrubbed_text.contains("Authorization: Basic [REDACTED_TOKEN]"));
        assert!(res.scrubbed_text.contains("my_api_key=[REDACTED_TOKEN]"));
        assert!(res.scrubbed_text.contains("synth_token=[REDACTED_TOKEN]"));
        assert!(res.scrubbed_text.contains("openai_secret=[REDACTED_TOKEN]"));
        assert!(res.scrubbed_text.contains("user-password=[REDACTED_TOKEN]"));
        assert!(res
            .scrubbed_text
            .contains("Basic lighting in a basic forest stays intact."));
        assert_eq!(res.counts.tokens_redacted, 6);
    }

    #[test]
    fn strip_jpeg_removes_app1_app2_app12_app13_app14_com_and_trailing_bytes() {
        let jpeg = build_test_jpeg_with_metadata();
        let cleaned = strip_image_metadata_chunks(&jpeg).expect("strip JPEG metadata");

        assert!(!cleaned.windows(4).any(|w| w == b"Exif"));
        assert!(!cleaned.windows(11).any(|w| w == b"ICC_PROFILE"));
        assert!(!cleaned.windows(11).any(|w| w == b"Ducky_APP12"));
        assert!(!cleaned.windows(9).any(|w| w == b"Photoshop"));
        assert!(!cleaned.windows(5).any(|w| w == b"Adobe"));
        assert!(!cleaned.windows(7).any(|w| w == b"rig.cfg"));
        assert!(!cleaned.windows(8).any(|w| w == b"TRAILING"));

        // Preserved JFIF, SOF0, SOS + stuffed 0xFF 0x00 + RST0 0xFF 0xD0 + EOI
        assert!(cleaned.windows(4).any(|w| w == b"JFIF"));
        assert!(cleaned.windows(8).any(|w| w == [0x12, 0xFF, 0x00, 0x34, 0xFF, 0xD0, 0x56, 0x78]));
        assert_eq!(&cleaned[cleaned.len() - 2..], &[0xFF, 0xD9]);
    }

    #[test]
    fn disclosure_override_requires_reason_and_attestation_and_never_bypasses_sanctuary_taint() {
        // Missing override fails closed
        assert!(enforce_external_disclosure_gate(false, None).is_err());

        // Blank reason or attestation fails closed
        let bad = ExplicitExternalDisclosureOverride::new("   ", "attest-01", 1_700_000_000);
        assert!(enforce_external_disclosure_gate(false, Some(&bad)).is_err());
        let bad2 = ExplicitExternalDisclosureOverride::new("Approved burst", "", 1_700_000_000);
        assert!(enforce_external_disclosure_gate(false, Some(&bad2)).is_err());

        // Missing qecp_consent_wire or unverified qecp87_signature_hex MUST fail closed
        let mut unsigned = ExplicitExternalDisclosureOverride::new(
            "Approved storyboard external cloud render",
            "qecp:custodian:001",
            1_700_000_000,
        );
        assert!(enforce_external_disclosure_gate(false, Some(&unsigned)).is_err());
        unsigned.qecp87_signature_hex = Some("deadbeefcafebabe".to_string());
        assert!(enforce_external_disclosure_gate(false, Some(&unsigned)).is_err());

        // Valid QECP-87 consent bundle passes non-tainted egress
        let good = make_signed_test_disclosure_override(
            "Approved storyboard external cloud render",
            "qecp:custodian:001",
        );

        let receipt = enforce_external_disclosure_gate(false, Some(&good))
            .expect("valid QECP override permitted for non-tainted shot");
        assert!(receipt.qecp_cryptographically_verified);

        // Tampered QECP-87 signature byte MUST fail closed
        let mut tampered = good.clone();
        let wire = tampered.qecp_consent_wire.as_mut().unwrap();
        let last = wire.len() - 1;
        wire[last] ^= 0xFF;
        assert!(enforce_external_disclosure_gate(false, Some(&tampered)).is_err());

        // Revoked QECP-87 consent MUST fail closed
        let (sk, _) = QecpSecretKey87::derive_from_master_seed(&[0x33u8; 32], b"custodian-01");
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let revoked_grant = VoiceConsentGrant {
            principal_did_hash: q_hash("did:q42:person:custodian-01"),
            character_did_hash: q_hash("char:narrator"),
            project_did_hash: q_hash("did:q42:story:creek"),
            issued_at_unix: now_unix.saturating_sub(60),
            expires_at_unix: now_unix.saturating_add(86_400),
            scope_flags: CONSENT_SCOPE_EXTERNAL_BURST,
            depicts_living_natural_person: false,
            typed_as_owl_thing_or_artifact: false,
            revoked: true,
            _pad: 0,
        };
        let signed_revoked = SignedVoiceConsentVaultEntry::sign_deterministic(&sk, revoked_grant).unwrap();
        let mut revoked_wire = [0u8; SIGNED_VOICE_CONSENT_WIRE_LEN];
        signed_revoked.encode_into(&mut revoked_wire);
        let revoked_ov = ExplicitExternalDisclosureOverride::new(
            "Revoked burst",
            "qecp:custodian:001",
            now_unix,
        )
        .with_qecp_consent_wire(revoked_wire.to_vec());
        assert!(enforce_external_disclosure_gate(false, Some(&revoked_ov)).is_err());

        // Even with a valid QECP-signed override, TaintedLocalOnly MUST STILL FAIL CLOSED!
        let blocked = enforce_external_disclosure_gate(true, Some(&good))
            .expect_err("TaintedLocalOnly must ALWAYS be blocked fail-closed");
        assert!(blocked.contains("permission_denied"));
    }
}
