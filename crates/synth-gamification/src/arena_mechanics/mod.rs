// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Board-game arena mechanics and benchmark-theory enforcement (Doc 12):
//! - Bounded sealed-bid calibration (`[0.1x, 2x]` par, Rules `18a` / `18b`)
//! - Anti-poisoning integer Glicko-2 ratings + zero-egress weight-class *Komi*
//! - Double-blind commit-reveal with constant-time digest equality
//! - Deterministic SHA-256 Stress Deck draw & capped Optimisation Push (`<= 3`)
//! - Prosperity Anti-Monopoly `CommonsNeighborhoodSet` (Rule P4) & pool firewall
//! - Pareto bottleneck axis scoring (`paretoBottleneckAxisBps`)
//!
//! Zero floating-point arithmetic is permitted in any module path.

pub mod glicko;
pub mod prosperity;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_prosperity;

use serde::{Deserialize, Serialize};

pub use glicko::{
    apply_weight_class_komi, glicko_expected_score_bps, glicko_g_bps, update_glicko_pair,
    BoutOutcome, GlickoParticipant, GlickoRating, WeightClass, GLICKO_DEFAULT_RATING_PTS,
    GLICKO_DEFAULT_VOLATILITY_BPS, GLICKO_MAX_RATING_PTS, GLICKO_MAX_RD_PTS,
    GLICKO_MAX_VOLATILITY_BPS, GLICKO_MIN_RATING_PTS, GLICKO_MIN_RD_PTS,
    GLICKO_MIN_VOLATILITY_BPS, GLICKO_TOP_STANDING_MAX_RD_PTS,
};
pub use prosperity::{
    canonical_stress_deck, draw_stress_cards, evaluate_neighborhood_counts,
    evaluate_neighborhood_members, evaluate_optimisation_push, validate_commons_pool_delegation,
    CommonsNeighborhoodSet, CommonsPoolDelegationRecord, OptimisationPushAttempt,
    OptimisationPushVerdict, StressDeckCard, COMMONS_POOL_EXCLUSION_SECS,
    MAX_OPTIMISATION_PUSH_ATTEMPTS, MIN_NEIGHBORHOOD_MEMBERS,
};

use crate::types::{
    clamp_bps, div_round_bankers_u128, is_valid_sha256_hex, sha256_hex, ActorKind, GamError,
    SlashViolationClass, BPS_ONE,
};

/// Minimum allowed bid divisor (`0.1x` of `par_tokens`).
pub const SEALED_BID_MIN_PAR_DIV: u128 = 10;

/// Maximum allowed bid multiplier (`2x` of `par_tokens`).
pub const SEALED_BID_MAX_PAR_MULT: u128 = 2;

/// Overrun multiplier triggering Rules `18a` / `18b` (`> 2x bidEstimatedTokens`).
pub const SEALED_BID_OVERRUN_MULT: u128 = 2;

/// Canonical penalty for Rule `18a` verified sealed-bid overrun (plus escrow forfeiture).
pub const CALIBRATION_RULE_18A_PENALTY_PTS: u128 = 40;

/// Canonical penalty for Rule `18b` failed sealed-bid overrun.
pub const CALIBRATION_RULE_18B_PENALTY_PTS: u128 = 75;

const COMMIT_REVEAL_DOMAIN_TAG: &[u8] = b"synthg:CommitReveal:v1\0";

/// Constant-time equality over byte slices (does not short-circuit on mismatch).
fn constant_time_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= std::hint::black_box(x ^ y);
    }
    std::hint::black_box(diff) == 0
}

fn is_lower_hex_non_empty(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Overflow-free `round_bankers(num * BPS_ONE / den)` for `0 <= num <= den` and `den >= 1`.
fn ratio_bps_round_bankers_u128(num: u128, den: u128) -> u64 {
    debug_assert!(den > 0 && num <= den);
    if let Some(scaled) = num.checked_mul(BPS_ONE as u128) {
        return div_round_bankers_u128(scaled, den) as u64;
    }
    let mut q_acc: u128 = 0;
    let mut rem: u128 = 0;
    for bit in (0..14).rev() {
        q_acc <<= 1;
        if rem >= den - rem {
            rem -= den - rem;
            q_acc += 1;
        } else {
            rem <<= 1;
        }
        if ((BPS_ONE >> bit) & 1) == 1 {
            if rem >= den - num {
                rem -= den - num;
                q_acc += 1;
            } else {
                rem += num;
            }
        }
    }
    let half = den / 2;
    let round_up = if den.is_multiple_of(2) {
        rem > half || (rem == half && (q_acc & 1) == 1)
    } else {
        rem > half
    };
    clamp_bps(if round_up { q_acc + 1 } else { q_acc } as u64)
}

/// Overflow-free banker's rounding for `round_bankers(bid * 5 / 2)` (`2.5x` circuit breaker).
fn circuit_breaker_tokens_for_bid(bid: u128) -> u128 {
    if let Some(prod) = bid.checked_mul(5) {
        return div_round_bankers_u128(prod, 2);
    }
    let q = bid / 2;
    let r = bid % 2;
    let base = match q.checked_mul(5) {
        Some(v) => v,
        None => return u128::MAX,
    };
    // r == 0 -> +0; r == 1 -> +2.5 (round half to even; base + 2 shares parity with base).
    let add = if r == 0 {
        0
    } else if (base & 1) == 1 {
        3
    } else {
        2
    };
    base.saturating_add(add)
}

/// Compute Doc 12 §2.1 `paretoBottleneckAxisBps = min(applicable axis scores)`.
pub fn pareto_bottleneck_axis_bps(axis_scores_bps: &[u64]) -> Result<u64, GamError> {
    let min_axis = axis_scores_bps
        .iter()
        .copied()
        .map(clamp_bps)
        .min()
        .ok_or_else(|| GamError::MissingMandatoryMetric("pareto axis scores".into()))?;
    Ok(min_axis)
}

/// Pre-dispatch sealed-bid calibration contract offer (Doc 12 §2.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedBidOffer {
    pub bid_id: String,
    pub bidder_actor: ActorKind,
    pub bidder_id: String,
    pub bid_estimated_tokens: u128,
    pub bid_estimated_seconds: u64,
    pub bid_confidence_bps: u64,
}

/// Attempt verification outcome fed into Rules `18a` / `18b`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SealedBidOutcome {
    Verified,
    Failed,
}

/// Which calibration rule fired on an overrun by a `ModelProcessAgent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalibrationViolationRule {
    Rule18aVerifiedOverrun,
    Rule18bFailedOverrun,
}

/// Deterministic outcome of [`evaluate_sealed_bid`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedBidEvaluation {
    pub min_allowed_tokens: u128,
    pub max_allowed_tokens: u128,
    pub circuit_breaker_tokens: u128,
    pub circuit_breaker_tripped: bool,
    pub overrun_detected: bool,
    pub violation_class: Option<SlashViolationClass>,
    pub rule: Option<CalibrationViolationRule>,
    pub penalty_pts: u128,
    pub escrow_forfeited: bool,
    pub brier_accuracy_bps: u64,
    pub token_accuracy_bps: u64,
    pub calibration_score_bps: u64,
}

/// Validate a sealed bid strictly inside `[par / 10, par * 2]` (min `1` token),
/// score the joint integer Brier + symmetric token proper scoring rule, and emit
/// Rule `18a` / `18b` `Calibration` violations strictly for `ModelProcessAgent`.
pub fn evaluate_sealed_bid(
    offer: &SealedBidOffer,
    par_tokens: u128,
    cumulative_tokens: u128,
    claimed_complete: bool,
    steward_directed_revision: bool,
    outcome: SealedBidOutcome,
) -> Result<SealedBidEvaluation, GamError> {
    if offer.bid_id.trim().is_empty() || offer.bidder_id.trim().is_empty() {
        return Err(GamError::Invariant(
            "sealed-bid bid_id and bidder_id must not be empty".into(),
        ));
    }
    if par_tokens == 0 {
        return Err(GamError::DivisionByZero);
    }
    if offer.bid_confidence_bps > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "bid_confidence_bps {} exceeds {}",
            offer.bid_confidence_bps, BPS_ONE
        )));
    }

    let min_allowed_tokens = (par_tokens / SEALED_BID_MIN_PAR_DIV).max(1);
    let max_allowed_tokens = par_tokens
        .checked_mul(SEALED_BID_MAX_PAR_MULT)
        .ok_or_else(|| GamError::Invariant("par_tokens * 2 overflowed u128".into()))?;
    if offer.bid_estimated_tokens < min_allowed_tokens
        || offer.bid_estimated_tokens > max_allowed_tokens
    {
        return Err(GamError::Invariant(format!(
            "sealed bid {} outside allowed [{min_allowed_tokens}, {max_allowed_tokens}] range",
            offer.bid_estimated_tokens
        )));
    }

    let circuit_breaker_tokens = circuit_breaker_tokens_for_bid(offer.bid_estimated_tokens);
    let circuit_breaker_tripped = cumulative_tokens > circuit_breaker_tokens;
    let overrun_detected = match offer.bid_estimated_tokens.checked_mul(SEALED_BID_OVERRUN_MULT) {
        Some(double_bid) => cumulative_tokens > double_bid,
        None => false,
    };

    let outcome_bps: u64 = match outcome {
        SealedBidOutcome::Verified => BPS_ONE,
        SealedBidOutcome::Failed => 0,
    };
    let p_diff = offer.bid_confidence_bps.abs_diff(outcome_bps) as u128;
    let brier_err_bps = div_round_bankers_u128(p_diff * p_diff, BPS_ONE as u128) as u64;
    let brier_accuracy_bps = BPS_ONE.saturating_sub(brier_err_bps);

    let token_denom = cumulative_tokens.max(offer.bid_estimated_tokens);
    let token_diff = cumulative_tokens.abs_diff(offer.bid_estimated_tokens);
    let token_err_bps = ratio_bps_round_bankers_u128(token_diff, token_denom);
    let token_accuracy_bps = BPS_ONE.saturating_sub(token_err_bps);

    let calibration_score_bps = div_round_bankers_u128(
        brier_accuracy_bps as u128 + token_accuracy_bps as u128,
        2,
    ) as u64;

    let (violation_class, rule, penalty_pts, escrow_forfeited) =
        if offer.bidder_actor.is_slashable()
            && claimed_complete
            && !steward_directed_revision
            && overrun_detected
        {
            match outcome {
                SealedBidOutcome::Verified => (
                    Some(SlashViolationClass::Calibration),
                    Some(CalibrationViolationRule::Rule18aVerifiedOverrun),
                    CALIBRATION_RULE_18A_PENALTY_PTS,
                    true,
                ),
                SealedBidOutcome::Failed => (
                    Some(SlashViolationClass::Calibration),
                    Some(CalibrationViolationRule::Rule18bFailedOverrun),
                    CALIBRATION_RULE_18B_PENALTY_PTS,
                    false,
                ),
            }
        } else {
            (None, None, 0, false)
        };

    Ok(SealedBidEvaluation {
        min_allowed_tokens,
        max_allowed_tokens,
        circuit_breaker_tokens,
        circuit_breaker_tripped,
        overrun_detected,
        violation_class,
        rule,
        penalty_pts,
        escrow_forfeited,
        brier_accuracy_bps,
        token_accuracy_bps,
        calibration_score_bps,
    })
}

/// Simultaneous commit-reveal entry for AI-only arena rounds (Doc 12 §2.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitRevealEntry {
    pub round_id: String,
    pub actor: ActorKind,
    pub participant_id: String,
    pub commit_sha256: String,
    pub revealed_nonce_hex: Option<String>,
    pub revealed_payload_sha256: Option<String>,
}

/// Compute domain-separated SHA-256 commitment over lowercase hex nonce and payload digest.
pub fn compute_commit_sha256(nonce_hex: &str, payload_sha256: &str) -> Result<String, GamError> {
    if !is_lower_hex_non_empty(nonce_hex) {
        return Err(GamError::InvalidDigest(
            "commit-reveal nonce_hex must be non-empty lowercase hexadecimal".into(),
        ));
    }
    if !is_valid_sha256_hex(payload_sha256) {
        return Err(GamError::InvalidDigest(
            "commit-reveal payload_sha256 must be lowercase 64-hex SHA-256".into(),
        ));
    }
    let mut preimage = Vec::with_capacity(
        COMMIT_REVEAL_DOMAIN_TAG.len() + 8 + nonce_hex.len() + 1 + payload_sha256.len(),
    );
    preimage.extend_from_slice(COMMIT_REVEAL_DOMAIN_TAG);
    preimage.extend_from_slice(&(nonce_hex.len() as u64).to_le_bytes());
    preimage.extend_from_slice(nonce_hex.as_bytes());
    preimage.push(b':');
    preimage.extend_from_slice(payload_sha256.as_bytes());
    Ok(sha256_hex(&preimage))
}

/// Verify a revealed commit-reveal entry using constant-time digest equality.
pub fn verify_reveal(entry: &CommitRevealEntry) -> Result<(), GamError> {
    if !entry.actor.is_slashable() {
        return Err(GamError::HumanProtectionViolation(
            "CommitRevealRound applies only to ModelProcessAgent, not NaturalPerson".into(),
        ));
    }
    if entry.round_id.trim().is_empty() || entry.participant_id.trim().is_empty() {
        return Err(GamError::Invariant(
            "commit-reveal round_id and participant_id must not be empty".into(),
        ));
    }
    if !is_valid_sha256_hex(&entry.commit_sha256) {
        return Err(GamError::InvalidDigest(
            "commit-reveal commit_sha256 must be lowercase 64-hex SHA-256".into(),
        ));
    }
    let nonce = entry
        .revealed_nonce_hex
        .as_deref()
        .ok_or_else(|| GamError::InvalidDigest("missing revealed_nonce_hex".into()))?;
    let payload = entry
        .revealed_payload_sha256
        .as_deref()
        .ok_or_else(|| GamError::InvalidDigest("missing revealed_payload_sha256".into()))?;
    let expected = compute_commit_sha256(nonce, payload)?;
    if !constant_time_eq_bytes(expected.as_bytes(), entry.commit_sha256.as_bytes()) {
        return Err(GamError::InvalidDigest(
            "commit-reveal digest mismatch".into(),
        ));
    }
    Ok(())
}
