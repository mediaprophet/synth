// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Internal zero-float encoding, receipt hashing, Breaker identity validation,
//! and proof-bundle extraction helpers for `escrow`.

use crate::proof_bundle::{verify_bundle_seal, DeterministicProofBundle};
use crate::types::{
    div_round_bankers_u128, is_valid_sha256_hex, sha256_hex, ActorKind, ComplexityTier, GamError,
    UnitTag, BPS_ONE,
};

use super::{
    BreakerIdentity, EscrowLedgerRecord, EscrowStatus, BREAKER_RECEIPT_SUB_PROOF_KEY,
};

const ESCROW_ID_DOMAIN_TAG: &[u8] = b"synthg:EscrowId:v1\0";
const ESCROW_RECEIPT_DOMAIN_TAG: &[u8] = b"synthg:EscrowLedgerRecord:v2\0";

/// Exact overflow-free `round_bankers(amount * mult_bps / BPS_ONE)` on `u128`.
pub(crate) fn mul_bps_round_bankers_u128(amount: u128, mult_bps: u64) -> u128 {
    let den = BPS_ONE as u128;
    let m = mult_bps as u128;
    if let Some(prod) = amount.checked_mul(m) {
        return div_round_bankers_u128(prod, den);
    }
    let q = amount / den;
    let r = amount % den;
    let r_prod = r * m;
    let frac_q = r_prod / den;
    let frac_rem = r_prod % den;
    let main_q = match q.checked_mul(m).and_then(|v| v.checked_add(frac_q)) {
        Some(v) => v,
        None => return u128::MAX,
    };
    let half = den / 2;
    let round_up = frac_rem > half || (frac_rem == half && (main_q & 1) == 1);
    if round_up {
        main_q.saturating_add(1)
    } else {
        main_q
    }
}

pub(crate) fn is_disjoint_provider(producer: &str, breaker: Option<&str>) -> bool {
    let p = producer.trim().to_ascii_lowercase();
    if p.is_empty() {
        return false;
    }
    let Some(raw_breaker) = breaker else {
        return false;
    };
    let b = raw_breaker.trim().to_ascii_lowercase();
    !b.is_empty() && b != p
}

pub(crate) fn normalize_opt_str(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Trim all identity fields while preserving `Some("")` so empty supplied
/// optional fields continue to fail closed under validation.
pub(crate) fn normalize_identity(identity: &BreakerIdentity) -> BreakerIdentity {
    BreakerIdentity {
        provider_id: identity.provider_id.trim().to_owned(),
        model_family: identity.model_family.as_deref().map(|s| s.trim().to_owned()),
        base_weights_digest: identity
            .base_weights_digest
            .as_deref()
            .map(|s| s.trim().to_owned()),
        agent_id: identity.agent_id.as_deref().map(|s| s.trim().to_owned()),
    }
}

fn check_required_distinct(label: &str, producer: &str, breaker: &str) -> Result<(), GamError> {
    let p = producer.trim().to_ascii_lowercase();
    let b = breaker.trim().to_ascii_lowercase();
    if p.is_empty() || b.is_empty() {
        return Err(GamError::Invariant(format!(
            "producer and breaker {label} must not be empty"
        )));
    }
    if p == b {
        return Err(GamError::Invariant(format!(
            "breaker {label} must be distinct from producer {label}"
        )));
    }
    Ok(())
}

fn check_optional_distinct(
    label: &str,
    producer: Option<&str>,
    breaker: Option<&str>,
) -> Result<(), GamError> {
    match (producer, breaker) {
        (None, None) => Ok(()),
        (Some(_), None) | (None, Some(_)) => Err(GamError::Invariant(format!(
            "asymmetric breaker independence attribute {label}: supply on both producer and breaker or neither"
        ))),
        (Some(p), Some(b)) => check_required_distinct(label, p, b),
    }
}

/// Enforce full case-insensitive trimmed independence across `provider_id` and
/// every supplied optional Breaker identity attribute (`W4-ESC-03`).
pub(crate) fn check_identities_independent(
    producer: &BreakerIdentity,
    breaker: &BreakerIdentity,
) -> Result<(), GamError> {
    check_required_distinct("provider_id", &producer.provider_id, &breaker.provider_id)?;
    check_optional_distinct(
        "model_family",
        producer.model_family.as_deref(),
        breaker.model_family.as_deref(),
    )?;
    check_optional_distinct(
        "base_weights_digest",
        producer.base_weights_digest.as_deref(),
        breaker.base_weights_digest.as_deref(),
    )?;
    check_optional_distinct(
        "agent_id",
        producer.agent_id.as_deref(),
        breaker.agent_id.as_deref(),
    )?;
    Ok(())
}

pub(crate) fn check_provider_matches(
    label: &str,
    identity_provider: &str,
    expected_provider: Option<&str>,
) -> Result<(), GamError> {
    let actual = identity_provider.trim().to_ascii_lowercase();
    let expected = expected_provider.map(|s| s.trim().to_ascii_lowercase());
    if actual.is_empty() || expected.as_deref() != Some(actual.as_str()) {
        return Err(GamError::Invariant(format!(
            "{label}.provider_id does not match escrow provider_id"
        )));
    }
    Ok(())
}

fn push_len_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_be_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn push_opt<T>(out: &mut Vec<u8>, opt: Option<T>, encode: impl FnOnce(&mut Vec<u8>, T)) {
    match opt {
        None => out.push(0),
        Some(v) => {
            out.push(1);
            encode(out, v);
        }
    }
}

fn push_identity(out: &mut Vec<u8>, id: &BreakerIdentity) {
    push_len_str(out, &id.provider_id);
    push_opt(out, id.model_family.as_deref(), push_len_str);
    push_opt(out, id.base_weights_digest.as_deref(), push_len_str);
    push_opt(out, id.agent_id.as_deref(), push_len_str);
}

fn actor_tag(actor: ActorKind) -> u8 {
    match actor {
        ActorKind::NaturalPerson => 1,
        ActorKind::ModelProcessAgent => 2,
    }
}

fn unit_tag_code(tag: UnitTag) -> u8 {
    match tag {
        UnitTag::ProductionPointUnit => 1,
        UnitTag::ContributionProvenanceUnit => 2,
        UnitTag::ResourceObservationUnit => 3,
        UnitTag::FiduciarySettlementUnit => 4,
        UnitTag::FiniteRecoveryShare => 5,
    }
}

fn tier_tag(tier: ComplexityTier) -> u8 {
    match tier {
        ComplexityTier::TierSMicro => 1,
        ComplexityTier::TierMStandard => 2,
        ComplexityTier::TierLHero => 3,
        ComplexityTier::TierXLChronicle => 4,
    }
}

fn status_tag(status: EscrowStatus) -> u8 {
    match status {
        EscrowStatus::LockedPendingSurvival => 1,
        EscrowStatus::VestedReleased => 2,
        EscrowStatus::SlashedRetroactive => 3,
        EscrowStatus::BypassedHumanDirect => 4,
    }
}

pub(crate) fn derive_escrow_id(
    bundle: &DeterministicProofBundle,
    actor: ActorKind,
    complexity_tier: ComplexityTier,
    locked_at_unix_secs: u64,
) -> String {
    let mut buf = Vec::with_capacity(128);
    buf.extend_from_slice(ESCROW_ID_DOMAIN_TAG);
    push_len_str(&mut buf, bundle.bundle_id.trim());
    push_len_str(&mut buf, bundle.objective_id.trim());
    push_len_str(&mut buf, bundle.provider_id.trim());
    buf.push(actor_tag(actor));
    buf.push(tier_tag(complexity_tier));
    buf.extend_from_slice(&locked_at_unix_secs.to_be_bytes());
    let digest = sha256_hex(&buf);
    format!("escrow-{}", &digest[..16])
}

pub(crate) fn compute_escrow_receipt(record: &EscrowLedgerRecord) -> String {
    let mut out = Vec::with_capacity(448);
    out.extend_from_slice(ESCROW_RECEIPT_DOMAIN_TAG);
    push_len_str(&mut out, &record.escrow_id);
    push_len_str(&mut out, &record.attempt_id);
    out.push(actor_tag(record.actor));
    out.push(unit_tag_code(record.unit_tag));
    out.push(tier_tag(record.complexity_tier));
    out.extend_from_slice(&record.immediate_pts.to_be_bytes());
    out.extend_from_slice(&record.escrowed_pts.to_be_bytes());
    out.extend_from_slice(&record.locked_at_unix_secs.to_be_bytes());
    out.extend_from_slice(&record.required_survival_events.to_be_bytes());
    out.extend_from_slice(&record.observed_survival_events.to_be_bytes());
    push_len_str(&mut out, &record.producer_provider_id);
    push_opt(&mut out, record.breaker_provider_id.as_deref(), push_len_str);
    push_opt(&mut out, record.breaker_receipt_sha256.as_deref(), push_len_str);
    push_opt(&mut out, record.producer_identity.as_ref(), push_identity);
    push_opt(&mut out, record.breaker_identity.as_ref(), push_identity);
    out.push(u8::from(record.regression_escape_detected));
    out.push(status_tag(record.status));
    sha256_hex(&out)
}

pub(crate) fn constant_time_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b.iter()).fold(0u8, |acc, (&x, &y)| acc | (x ^ y)) == 0
}

/// Extract the Breaker receipt digest from `bundle`.
///
/// When `required` is `true` (`ModelProcessAgent`), [`verify_bundle_seal`] is
/// invoked unconditionally before accepting any `sub_proof_digests` entry
/// (`W4-ESC-01`).
pub(crate) fn extract_breaker_receipt(
    bundle: &DeterministicProofBundle,
    required: bool,
) -> Result<Option<String>, GamError> {
    if required || !bundle.sealed_digest_sha256.is_empty() {
        verify_bundle_seal(bundle)?;
    }
    if let Some(raw) = bundle.sub_proof_digests.get(BREAKER_RECEIPT_SUB_PROOF_KEY) {
        if !is_valid_sha256_hex(raw) {
            return Err(GamError::InvalidDigest(format!(
                "sub_proof_digests[{BREAKER_RECEIPT_SUB_PROOF_KEY}] is not valid lowercase 64-hex SHA-256"
            )));
        }
        return Ok(Some(raw.clone()));
    }
    if !bundle.sealed_digest_sha256.is_empty() {
        return Ok(Some(bundle.sealed_digest_sha256.clone()));
    }
    if required {
        return Err(GamError::InvalidDigest(format!(
            "missing breaker receipt: seal bundle or provide sub_proof_digests[{BREAKER_RECEIPT_SUB_PROOF_KEY}]"
        )));
    }
    Ok(None)
}
