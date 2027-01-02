// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Contrastive DPO/GRPO distillation pair validation, zero-secret-leakage
//! JSONL export, and `synth-p64-forge` 5-Gate Arena bridge mapping (Doc 05 §5).
//! All score arithmetic uses exact integers / basis points with zero floating point.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::league::LeagueDomain;
use crate::types::{is_valid_sha256_hex, sha256_hex, GamError, BPS_ONE};

/// Schema identifier emitted on each DPO JSONL line.
pub const DPO_PAIR_SCHEMA: &str = "synth.dpo-pair/v1";

const PAIR_DIGEST_DOMAIN_TAG: &[u8] = b"synthg:ContrastivePair:v1\0";

/// Verified contrastive preference pair bridging Provenance League trajectories
/// to `synth-p64-forge` DPO/GRPO distillation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastivePair {
    pub pair_id: String,
    pub domain: LeagueDomain,
    pub chosen_artifact_sha256: String,
    pub rejected_artifact_sha256: String,
    pub chosen_score_bps: u64,
    pub rejected_score_bps: u64,
    pub capability_delta_reasons: Vec<String>,
    pub provenance_digest_sha256: String,
}

#[derive(Debug, Clone, Serialize)]
struct DpoJsonlRecord<'a> {
    schema: &'static str,
    pair_id: &'a str,
    domain: LeagueDomain,
    chosen_artifact_sha256: &'a str,
    rejected_artifact_sha256: &'a str,
    chosen_score_bps: u64,
    rejected_score_bps: u64,
    score_margin_bps: u64,
    capability_delta_reasons: &'a [String],
    provenance_digest_sha256: &'a str,
    pair_digest_sha256: String,
}

/// Mapping between `crates/synth-p64-forge/src/arena.rs` gates and v2.10 proofs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ArenaBridgeGate {
    Gate1ZeroShotJsSuppression,
    Gate2CrossHostRulePortability,
    Gate3EthologyTickAndLodContinuity,
    Gate4AntiSubstitutionAndAbstention,
    Gate5DeterministicSettlementParity,
}

impl ArenaBridgeGate {
    pub const ALL: [ArenaBridgeGate; 5] = [
        Self::Gate1ZeroShotJsSuppression,
        Self::Gate2CrossHostRulePortability,
        Self::Gate3EthologyTickAndLodContinuity,
        Self::Gate4AntiSubstitutionAndAbstention,
        Self::Gate5DeterministicSettlementParity,
    ];

    /// Summary of the gamification invariant enforced by each forge arena gate.
    pub fn enforces(self) -> &'static str {
        match self {
            Self::Gate1ZeroShotJsSuppression => "zero legacy JS/eval leakage in .vibe outputs",
            Self::Gate2CrossHostRulePortability => "N3/rule parity across independent host backbones",
            Self::Gate3EthologyTickAndLodContinuity => ".emf conservation, ground gap, and harmonic LOD continuity",
            Self::Gate4AntiSubstitutionAndAbstention => "human-rights vocabulary and grounded-claim abstention",
            Self::Gate5DeterministicSettlementParity => "byte-identical integer-bps receipt SHA-256 across nodes",
        }
    }
}

/// Compute a deterministic SHA-256 digest committing all fields of a [`ContrastivePair`].
pub fn pair_digest_sha256(pair: &ContrastivePair) -> String {
    let mut buf = Vec::new();
    buf.extend_from_slice(PAIR_DIGEST_DOMAIN_TAG);
    push_len_str(&mut buf, &pair.pair_id);
    push_len_str(&mut buf, pair.domain.as_str());
    push_len_str(&mut buf, &pair.chosen_artifact_sha256);
    push_len_str(&mut buf, &pair.rejected_artifact_sha256);
    buf.extend_from_slice(&pair.chosen_score_bps.to_be_bytes());
    buf.extend_from_slice(&pair.rejected_score_bps.to_be_bytes());
    buf.extend_from_slice(&(pair.capability_delta_reasons.len() as u64).to_be_bytes());
    for reason in &pair.capability_delta_reasons {
        push_len_str(&mut buf, reason);
    }
    push_len_str(&mut buf, &pair.provenance_digest_sha256);
    sha256_hex(&buf)
}

/// Validate a single [`ContrastivePair`] fail-closed.
///
/// Rejects malformed SHA-256 digests, self-pairs, ties or inversions
/// (`chosen_score_bps <= rejected_score_bps`), scores above [`BPS_ONE`], empty
/// identifiers/reason items, and suspected secret material (without echoing the secret).
pub fn validate_contrastive_pair(pair: &ContrastivePair) -> Result<(), GamError> {
    if pair.pair_id.trim().is_empty() {
        return Err(GamError::Invariant("ContrastivePair.pair_id must not be empty".into()));
    }
    if pair.pair_id.contains('\0') {
        return Err(GamError::Invariant("ContrastivePair.pair_id contains NUL byte".into()));
    }
    if let Some(kind) = detect_secret_kind(&pair.pair_id) {
        return Err(GamError::Invariant(format!(
            "secret leakage blocked in ContrastivePair.pair_id ({kind})"
        )));
    }
    for (field, digest) in [
        ("chosen_artifact_sha256", &pair.chosen_artifact_sha256),
        ("rejected_artifact_sha256", &pair.rejected_artifact_sha256),
        ("provenance_digest_sha256", &pair.provenance_digest_sha256),
    ] {
        if !is_valid_sha256_hex(digest) {
            return Err(GamError::InvalidDigest(format!(
                "ContrastivePair.{field} must be 64 lowercase hex"
            )));
        }
    }
    if pair.chosen_artifact_sha256 == pair.rejected_artifact_sha256 {
        return Err(GamError::Invariant(
            "ContrastivePair chosen and rejected artifact digests must differ".into(),
        ));
    }
    if pair.chosen_score_bps > BPS_ONE || pair.rejected_score_bps > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "ContrastivePair scores must be <= {BPS_ONE} bps"
        )));
    }
    if pair.chosen_score_bps <= pair.rejected_score_bps {
        return Err(GamError::Invariant(format!(
            "ContrastivePair '{}' rejected: chosen_score_bps ({}) must exceed rejected_score_bps ({})",
            pair.pair_id, pair.chosen_score_bps, pair.rejected_score_bps
        )));
    }
    for (idx, reason) in pair.capability_delta_reasons.iter().enumerate() {
        if reason.trim().is_empty() {
            return Err(GamError::Invariant(format!(
                "ContrastivePair.capability_delta_reasons[{idx}] must not be empty"
            )));
        }
        if reason.contains('\0') {
            return Err(GamError::Invariant(format!(
                "ContrastivePair.capability_delta_reasons[{idx}] contains NUL byte"
            )));
        }
        if let Some(kind) = detect_secret_kind(reason) {
            return Err(GamError::Invariant(format!(
                "secret leakage blocked in ContrastivePair.capability_delta_reasons[{idx}] ({kind})"
            )));
        }
    }
    Ok(())
}

/// Export validated [`ContrastivePair`]s as deterministic single-line JSONL for DPO/GRPO.
///
/// Each line contains every field of [`ContrastivePair`] verbatim plus `schema`,
/// `score_margin_bps`, and `pair_digest_sha256`. Rejects duplicate `pair_id`s,
/// invalid digests, ties/inversions, and any secret-leakage pattern.
pub fn export_dpo_jsonl(pairs: &[ContrastivePair]) -> Result<String, GamError> {
    let mut seen_ids = BTreeSet::new();
    let mut out = String::new();
    for pair in pairs {
        validate_contrastive_pair(pair)?;
        if !seen_ids.insert(pair.pair_id.as_str()) {
            return Err(GamError::Invariant(format!(
                "duplicate ContrastivePair.pair_id '{}'",
                pair.pair_id
            )));
        }
        let rec = DpoJsonlRecord {
            schema: DPO_PAIR_SCHEMA,
            pair_id: &pair.pair_id,
            domain: pair.domain,
            chosen_artifact_sha256: &pair.chosen_artifact_sha256,
            rejected_artifact_sha256: &pair.rejected_artifact_sha256,
            chosen_score_bps: pair.chosen_score_bps,
            rejected_score_bps: pair.rejected_score_bps,
            score_margin_bps: pair.chosen_score_bps - pair.rejected_score_bps,
            capability_delta_reasons: &pair.capability_delta_reasons,
            provenance_digest_sha256: &pair.provenance_digest_sha256,
            pair_digest_sha256: pair_digest_sha256(pair),
        };
        let line = serde_json::to_string(&rec)
            .map_err(|e| GamError::Serialization(format!("DPO JSONL encode failed: {e}")))?;
        out.push_str(&line);
        out.push('\n');
    }
    Ok(out)
}

fn push_len_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_be_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn is_tok_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn has_prefix_token(text: &str, prefix: &str, min_tail_len: usize) -> bool {
    let bytes = text.as_bytes();
    let p = prefix.as_bytes();
    let mut i = 0;
    while i + p.len() <= bytes.len() {
        if &bytes[i..i + p.len()] == p {
            let boundary_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            if boundary_ok {
                let mut end = i + p.len();
                while end < bytes.len() && is_tok_char(bytes[end]) {
                    end += 1;
                }
                if end - (i + p.len()) >= min_tail_len {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

fn has_aws_key_id(text: &str) -> bool {
    let bytes = text.as_bytes();
    for prefix in [b"AKIA", b"ASIA"] {
        let mut i = 0;
        while i + 20 <= bytes.len() {
            let boundary_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            if boundary_ok
                && &bytes[i..i + 4] == prefix
                && bytes[i + 4..i + 20]
                    .iter()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
                && (i + 20 == bytes.len() || !bytes[i + 20].is_ascii_alphanumeric())
            {
                return true;
            }
            i += 1;
        }
    }
    false
}

fn has_bearer_or_jwt(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let mut start = 0;
    while let Some(rel) = lower[start..].find("bearer ") {
        let pos = start + rel;
        let after = pos + 7;
        let boundary_ok = pos == 0 || !lower.as_bytes()[pos - 1].is_ascii_alphanumeric();
        if boundary_ok {
            let tail = text[after..].trim_start();
            let tok_len = tail
                .bytes()
                .take_while(|b| {
                    !b.is_ascii_whitespace()
                        && !matches!(*b, b'"' | b'\'' | b',' | b';' | b')')
                })
                .count();
            if tok_len >= 16 {
                return true;
            }
        }
        start = after;
    }
    for seg in text.split(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '"' | '\'' | ',' | ';' | '=' | ':' | '?' | '&' | '(' | ')' | '[' | ']' | '{' | '}'
            )
    }) {
        if seg.starts_with("eyJ") {
            let parts: Vec<&str> = seg.split('.').collect();
            if parts.len() == 3
                && parts.iter().all(|p| {
                    p.len() >= 8
                        && p.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                })
            {
                return true;
            }
        }
    }
    false
}

fn has_credential_assignment(text: &str) -> bool {
    const KEYS: &[&str] = &[
        "aws_secret_access_key",
        "api_key",
        "apikey",
        "api-key",
        "access_key",
        "secret_key",
        "secret_token",
        "session_token",
        "signing_key",
        "client_secret",
        "access_token",
        "refresh_token",
        "auth_token",
        "bearer_token",
        "private_key",
        "password",
        "passwd",
        "authorization",
        "secret",
        "token",
    ];
    let lower = text.to_ascii_lowercase();
    for key in KEYS {
        let mut start = 0;
        while let Some(rel) = lower[start..].find(key) {
            let pos = start + rel;
            let boundary_ok = if *key == "token" {
                pos == 0
                    || (!lower.as_bytes()[pos - 1].is_ascii_alphanumeric()
                        && lower.as_bytes()[pos - 1] != b'_')
            } else {
                true
            };
            if boundary_ok {
                let after = &lower[pos + key.len()..];
                let trimmed = after.trim_start_matches([' ', '\t', '"', '\'']);
                if let Some(rest) = trimmed.strip_prefix('=').or_else(|| trimmed.strip_prefix(':')) {
                    let val = rest.trim_start_matches([' ', '\t', '"', '\'']);
                    let val_len = val
                        .bytes()
                        .take_while(|b| {
                            !b.is_ascii_whitespace()
                                && !matches!(*b, b'"' | b'\'' | b',' | b';' | b')')
                        })
                        .count();
                    if val_len >= 6 {
                        return true;
                    }
                }
            }
            start = pos + key.len();
        }
    }
    false
}

/// Detect common secret/credential patterns without returning or logging the secret.
fn detect_secret_kind(text: &str) -> Option<&'static str> {
    if text.contains("-----BEGIN ") && text.contains("PRIVATE KEY") {
        return Some("pem_private_key");
    }
    if has_aws_key_id(text) {
        return Some("aws_access_key_id");
    }
    for (prefix, min_len, label) in [
        ("sk_live_", 16, "api_secret_prefix"),
        ("sk_test_", 16, "api_secret_prefix"),
        ("sk-", 16, "api_secret_prefix"),
        ("glpat-", 16, "gitlab_token"),
        ("AIza", 20, "google_api_key"),
        ("github_pat_", 16, "github_token"),
        ("ghp_", 16, "github_token"),
        ("gho_", 16, "github_token"),
        ("ghu_", 16, "github_token"),
        ("ghs_", 16, "github_token"),
        ("ghr_", 16, "github_token"),
        ("xoxb-", 10, "slack_token"),
        ("xoxp-", 10, "slack_token"),
        ("xoxa-", 10, "slack_token"),
        ("xoxs-", 10, "slack_token"),
        ("hf_", 16, "hf_token"),
    ] {
        if has_prefix_token(text, prefix, min_len) {
            return Some(label);
        }
    }
    if has_bearer_or_jwt(text) {
        return Some("bearer_or_jwt");
    }
    if has_credential_assignment(text) {
        return Some("credential_assignment");
    }
    None
}
