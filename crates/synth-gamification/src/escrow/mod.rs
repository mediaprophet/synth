// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Dual-condition `40/60` escrow vesting (`72 h` time-lock plus
//! complexity-tiered substantive survival events), strict disjoint Breaker
//! receipt and identity gating, retroactive regression slashing for
//! `ModelProcessAgent` records, and unconditional `NaturalPerson` bypass
//! protection. Zero floating-point arithmetic is permitted in any escrow path.

mod helpers;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_regression;

use serde::{Deserialize, Serialize};

use crate::proof_bundle::{is_breaker_independent, DeterministicProofBundle};
use crate::scoring::{ScoreBreakdown, IMMEDIATE_VEST_BPS};
use crate::types::{
    check_point_unit_firewall, is_valid_sha256_hex, ActorKind, ComplexityTier, GamError,
    SlashViolationClass, UnitTag,
};

use self::helpers::{
    check_identities_independent, check_provider_matches, compute_escrow_receipt,
    constant_time_eq_bytes, derive_escrow_id, extract_breaker_receipt, is_disjoint_provider,
    mul_bps_round_bankers_u128, normalize_identity, normalize_opt_str,
};

/// Mandatory minimum escrow vesting time-lock (`72 h = 259_200 s`).
pub const SURVIVAL_TIMELOCK_SECS: u64 = 72 * 3600;

/// Optional `sub_proof_digests` key carrying a dedicated Breaker receipt SHA-256.
pub const BREAKER_RECEIPT_SUB_PROOF_KEY: &str = "breaker_receipt";

/// Canonical violation class associated with retroactive regression escapes.
pub const RETROACTIVE_REGRESSION_VIOLATION: SlashViolationClass =
    SlashViolationClass::VerificationEscape;

/// Lifecycle status of a single [`EscrowLedgerRecord`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EscrowStatus {
    LockedPendingSurvival,
    VestedReleased,
    SlashedRetroactive,
    BypassedHumanDirect,
}

/// Structured identity descriptor for enforcing multi-attribute Breaker
/// independence (`provider_id`, optional `model_family`, `base_weights_digest`,
/// and `agent_id`) via case-insensitive trimmed comparison.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BreakerIdentity {
    pub provider_id: String,
    #[serde(default)]
    pub model_family: Option<String>,
    #[serde(default)]
    pub base_weights_digest: Option<String>,
    #[serde(default)]
    pub agent_id: Option<String>,
}

/// Immutable-receipt ledger record tracking `40/60` escrow custody and vesting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EscrowLedgerRecord {
    pub escrow_id: String,
    pub attempt_id: String,
    pub actor: ActorKind,
    pub unit_tag: UnitTag,
    pub complexity_tier: ComplexityTier,
    pub immediate_pts: u128,
    pub escrowed_pts: u128,
    pub locked_at_unix_secs: u64,
    pub required_survival_events: u64,
    pub observed_survival_events: u64,
    pub producer_provider_id: String,
    pub breaker_provider_id: Option<String>,
    pub breaker_receipt_sha256: Option<String>,
    #[serde(default)]
    pub producer_identity: Option<BreakerIdentity>,
    #[serde(default)]
    pub breaker_identity: Option<BreakerIdentity>,
    pub regression_escape_detected: bool,
    pub status: EscrowStatus,
    pub receipt_sha256: String,
}

/// Open an escrow ledger record for a scored [`DeterministicProofBundle`].
///
/// - Enforces [`check_point_unit_firewall`] before any accounting.
/// - Rejects mismatched `score.actor` / `bundle.producer_actor` or broken
///   score conservation (`immediate_pts + escrowed_pts != net_score_pts`).
/// - [`ActorKind::NaturalPerson`]: immediate [`EscrowStatus::BypassedHumanDirect`]
///   with `escrowed_pts == 0`, zero lock, and zero slashes.
/// - [`ActorKind::ModelProcessAgent`]: requires `bundle.verified`, disjoint
///   case-insensitive trimmed `breaker_provider_id != provider_id`, an
///   unconditional valid `verify_bundle_seal(bundle)`, and a valid Breaker
///   receipt digest, then locks the exact `40/60` split derived from
///   `score.net_score_pts`.
pub fn open_escrow(
    score: &ScoreBreakdown,
    bundle: &DeterministicProofBundle,
    complexity_tier: ComplexityTier,
    locked_at_unix_secs: u64,
) -> Result<EscrowLedgerRecord, GamError> {
    open_escrow_inner(score, bundle, complexity_tier, locked_at_unix_secs, None)
}

/// Open an escrow ledger record while additionally enforcing full Breaker
/// independence across `provider_id`, and (when supplied) `model_family`,
/// `base_weights_digest`, and `agent_id` (case-insensitive trimmed).
///
/// For [`ActorKind::ModelProcessAgent`], both identity `provider_id` fields
/// must match `bundle.provider_id` and `bundle.breaker_provider_id`, and any
/// supplied optional attribute must be provided symmetrically and be distinct.
pub fn open_escrow_with_identities(
    score: &ScoreBreakdown,
    bundle: &DeterministicProofBundle,
    complexity_tier: ComplexityTier,
    locked_at_unix_secs: u64,
    producer_identity: &BreakerIdentity,
    breaker_identity: &BreakerIdentity,
) -> Result<EscrowLedgerRecord, GamError> {
    open_escrow_inner(
        score,
        bundle,
        complexity_tier,
        locked_at_unix_secs,
        Some((producer_identity, breaker_identity)),
    )
}

fn open_escrow_inner(
    score: &ScoreBreakdown,
    bundle: &DeterministicProofBundle,
    complexity_tier: ComplexityTier,
    locked_at_unix_secs: u64,
    identities: Option<(&BreakerIdentity, &BreakerIdentity)>,
) -> Result<EscrowLedgerRecord, GamError> {
    check_point_unit_firewall(score.unit_tag)?;

    if score.actor != bundle.producer_actor {
        return Err(GamError::Invariant(format!(
            "actor mismatch: score={:?}, bundle={:?}",
            score.actor, bundle.producer_actor
        )));
    }
    if score.slash_summary.actor != score.actor {
        return Err(GamError::Invariant(format!(
            "slash summary actor mismatch: score={:?}, summary={:?}",
            score.actor, score.slash_summary.actor
        )));
    }
    let attempt_id = bundle.bundle_id.trim();
    if attempt_id.is_empty() || bundle.objective_id.trim().is_empty() {
        return Err(GamError::Invariant(
            "bundle_id and objective_id must not be empty".into(),
        ));
    }
    let conserved = score
        .immediate_pts
        .checked_add(score.escrowed_pts)
        .ok_or_else(|| {
            GamError::Invariant("score immediate_pts + escrowed_pts overflowed u128".into())
        })?;
    if conserved != score.net_score_pts {
        return Err(GamError::Invariant(format!(
            "score conservation mismatch: {conserved} != {}",
            score.net_score_pts
        )));
    }

    let escrow_id = derive_escrow_id(bundle, score.actor, complexity_tier, locked_at_unix_secs);
    let producer_provider_id = bundle.provider_id.trim().to_owned();
    let breaker_provider_id = normalize_opt_str(bundle.breaker_provider_id.as_deref());

    let mut record = if !score.actor.is_slashable() {
        let breaker_receipt_sha256 = extract_breaker_receipt(bundle, false)?;
        EscrowLedgerRecord {
            escrow_id,
            attempt_id: attempt_id.to_owned(),
            actor: score.actor,
            unit_tag: score.unit_tag,
            complexity_tier,
            immediate_pts: score.net_score_pts,
            escrowed_pts: 0,
            locked_at_unix_secs,
            required_survival_events: 0,
            observed_survival_events: 0,
            producer_provider_id,
            breaker_provider_id,
            breaker_receipt_sha256,
            producer_identity: None,
            breaker_identity: None,
            regression_escape_detected: false,
            status: EscrowStatus::BypassedHumanDirect,
            receipt_sha256: String::new(),
        }
    } else {
        if !bundle.verified {
            return Err(GamError::Invariant(
                "cannot open ModelProcessAgent escrow for an unverified proof bundle".into(),
            ));
        }
        if !is_breaker_independent(bundle) {
            return Err(GamError::Invariant(
                "ModelProcessAgent escrow requires an independent non-empty breaker_provider_id disjoint from provider_id".into(),
            ));
        }
        let (producer_identity, breaker_identity) = match identities {
            None => (None, None),
            Some((producer_id, breaker_id)) => {
                check_provider_matches(
                    "producer_identity",
                    &producer_id.provider_id,
                    Some(&bundle.provider_id),
                )?;
                check_provider_matches(
                    "breaker_identity",
                    &breaker_id.provider_id,
                    bundle.breaker_provider_id.as_deref(),
                )?;
                check_identities_independent(producer_id, breaker_id)?;
                (
                    Some(normalize_identity(producer_id)),
                    Some(normalize_identity(breaker_id)),
                )
            }
        };
        let breaker_receipt_sha256 = extract_breaker_receipt(bundle, true)?;
        let immediate_pts = mul_bps_round_bankers_u128(score.net_score_pts, IMMEDIATE_VEST_BPS);
        let escrowed_pts = score.net_score_pts - immediate_pts;
        EscrowLedgerRecord {
            escrow_id,
            attempt_id: attempt_id.to_owned(),
            actor: score.actor,
            unit_tag: score.unit_tag,
            complexity_tier,
            immediate_pts,
            escrowed_pts,
            locked_at_unix_secs,
            required_survival_events: complexity_tier.survival_event_threshold(),
            observed_survival_events: 0,
            producer_provider_id,
            breaker_provider_id,
            breaker_receipt_sha256,
            producer_identity,
            breaker_identity,
            regression_escape_detected: false,
            status: EscrowStatus::LockedPendingSurvival,
            receipt_sha256: String::new(),
        }
    };

    record.receipt_sha256 = compute_escrow_receipt(&record);
    Ok(record)
}

/// Attempt to vest a locked escrow once BOTH dual survival conditions clear.
///
/// Requires:
/// 1. `unit_tag == UnitTag::ProductionPointUnit`.
/// 2. Valid `verify_escrow_receipt(record)` before any read/return/mutation (`W4-ESC-02`).
/// 3. Valid disjoint Breaker provider ID (and stored identity attributes when present)
///    plus valid 64-hex Breaker receipt SHA-256.
/// 4. `now_unix_secs.saturating_sub(locked_at_unix_secs) >= SURVIVAL_TIMELOCK_SECS`.
/// 5. `substantive_events >= max(required_survival_events, complexity_tier.survival_event_threshold())`.
/// 6. `!regression_escape_detected`.
///
/// Fails closed (remains [`EscrowStatus::LockedPendingSurvival`]) if the time-lock,
/// substantive event threshold, or regression-free check is unmet.
pub fn try_vest_escrow(
    record: &mut EscrowLedgerRecord,
    now_unix_secs: u64,
    substantive_events: u64,
) -> Result<EscrowStatus, GamError> {
    check_point_unit_firewall(record.unit_tag)?;

    if !record.actor.is_slashable() {
        if record.status != EscrowStatus::BypassedHumanDirect || record.escrowed_pts != 0 {
            return Err(GamError::HumanProtectionViolation(
                "NaturalPerson escrow record must remain BypassedHumanDirect with zero escrow"
                    .into(),
            ));
        }
        verify_escrow_receipt(record)?;
        return Ok(EscrowStatus::BypassedHumanDirect);
    }

    verify_escrow_receipt(record)?;

    match record.status {
        EscrowStatus::BypassedHumanDirect => {
            return Err(GamError::Invariant(
                "ModelProcessAgent record cannot hold BypassedHumanDirect status".into(),
            ));
        }
        EscrowStatus::VestedReleased => return Ok(EscrowStatus::VestedReleased),
        EscrowStatus::SlashedRetroactive => return Ok(EscrowStatus::SlashedRetroactive),
        EscrowStatus::LockedPendingSurvival => {}
    }

    if !is_disjoint_provider(
        &record.producer_provider_id,
        record.breaker_provider_id.as_deref(),
    ) {
        return Err(GamError::Invariant(
            "cannot vest escrow without a disjoint non-empty breaker_provider_id".into(),
        ));
    }
    match (&record.producer_identity, &record.breaker_identity) {
        (None, None) => {}
        (Some(_), None) | (None, Some(_)) => {
            return Err(GamError::Invariant(
                "cannot vest escrow with asymmetric producer/breaker identities".into(),
            ));
        }
        (Some(p_id), Some(b_id)) => {
            check_provider_matches(
                "producer_identity",
                &p_id.provider_id,
                Some(&record.producer_provider_id),
            )?;
            check_provider_matches(
                "breaker_identity",
                &b_id.provider_id,
                record.breaker_provider_id.as_deref(),
            )?;
            check_identities_independent(p_id, b_id)?;
        }
    }
    match record.breaker_receipt_sha256.as_deref() {
        Some(digest) if is_valid_sha256_hex(digest) => {}
        _ => {
            return Err(GamError::InvalidDigest(
                "cannot vest escrow without a valid lowercase 64-hex breaker_receipt_sha256".into(),
            ));
        }
    }

    record.observed_survival_events = substantive_events;
    let elapsed_secs = now_unix_secs.saturating_sub(record.locked_at_unix_secs);
    let min_events = record
        .required_survival_events
        .max(record.complexity_tier.survival_event_threshold());

    if elapsed_secs >= SURVIVAL_TIMELOCK_SECS
        && substantive_events >= min_events
        && !record.regression_escape_detected
    {
        record.status = EscrowStatus::VestedReleased;
    } else {
        record.status = EscrowStatus::LockedPendingSurvival;
    }

    record.receipt_sha256 = compute_escrow_receipt(record);
    Ok(record.status)
}

/// Retroactively slash a locked `ModelProcessAgent` escrow on verified escape evidence.
///
/// - Rejects [`ActorKind::NaturalPerson`] immediately with
///   [`GamError::HumanProtectionViolation`] without mutating `record`.
/// - Enforces [`check_point_unit_firewall`], [`verify_escrow_receipt`] (`W4-ESC-02`),
///   and valid lowercase 64-hex SHA-256 digest for `escape_evidence_sha256` without
///   mutating `record` on error.
/// - Refuses to double-slash or mutate an already-vested settled escrow.
/// - Marks [`EscrowStatus::SlashedRetroactive`], forfeits `escrowed_pts` (setting
///   it to `0`), refreshes `receipt_sha256`, and returns the forfeited points.
pub fn apply_retroactive_regression_slash(
    record: &mut EscrowLedgerRecord,
    escape_evidence_sha256: &str,
) -> Result<u128, GamError> {
    if !record.actor.is_slashable() {
        return Err(GamError::HumanProtectionViolation(
            "NaturalPerson cannot receive a retroactive regression slash".into(),
        ));
    }
    check_point_unit_firewall(record.unit_tag)?;
    verify_escrow_receipt(record)?;
    if !is_valid_sha256_hex(escape_evidence_sha256) {
        return Err(GamError::InvalidDigest(format!(
            "escape_evidence_sha256 is not valid lowercase 64-hex SHA-256: {escape_evidence_sha256}"
        )));
    }

    match record.status {
        EscrowStatus::BypassedHumanDirect => {
            return Err(GamError::HumanProtectionViolation(
                "cannot retroactively slash a BypassedHumanDirect record".into(),
            ));
        }
        EscrowStatus::SlashedRetroactive => {
            return Err(GamError::Invariant(
                "escrow record is already SlashedRetroactive".into(),
            ));
        }
        EscrowStatus::VestedReleased => {
            return Err(GamError::Invariant(
                "cannot mutate settled VestedReleased escrow; emit a PostWindowRegressionSlash instead".into(),
            ));
        }
        EscrowStatus::LockedPendingSurvival => {}
    }

    let forfeited = record.escrowed_pts;
    record.escrowed_pts = 0;
    record.regression_escape_detected = true;
    record.status = EscrowStatus::SlashedRetroactive;
    record.receipt_sha256 = compute_escrow_receipt(record);
    Ok(forfeited)
}

/// Recompute and verify `record.receipt_sha256` using constant-time comparison.
pub fn verify_escrow_receipt(record: &EscrowLedgerRecord) -> Result<(), GamError> {
    if !is_valid_sha256_hex(&record.receipt_sha256) {
        return Err(GamError::InvalidDigest(format!(
            "escrow receipt_sha256 is not valid lowercase 64-hex SHA-256: {}",
            record.receipt_sha256
        )));
    }
    let expected = compute_escrow_receipt(record);
    if !constant_time_eq_bytes(expected.as_bytes(), record.receipt_sha256.as_bytes()) {
        return Err(GamError::InvalidDigest(format!(
            "escrow receipt mismatch: expected {expected}, got {}",
            record.receipt_sha256
        )));
    }
    Ok(())
}
