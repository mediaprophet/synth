// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Deterministic Stress Deck draws, bounded Optimisation Push attempts (`<= 3`),
//! Prosperity Anti-Monopoly `CommonsNeighborhoodSet` (Rule P4), and commons pool
//! delegation firewall checks (Doc 12 §§2.8, 2.10, 3). Zero floating-point
//! arithmetic is permitted in any path.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::types::{
    check_point_unit_firewall, is_valid_sha256_hex, sha256_hex, ActorKind, GamError, UnitTag,
};

/// Maximum permitted press-your-luck Optimisation Push attempts (Doc 12 §2.8).
pub const MAX_OPTIMISATION_PUSH_ATTEMPTS: u8 = 3;

/// Minimum unique members required to complete a `CommonsNeighborhoodSet` (Rule P4).
pub const MIN_NEIGHBORHOOD_MEMBERS: u64 = 3;

/// Thirty-day same-origin exclusion window for slashed commons pool origins (`2_592_000 s`).
pub const COMMONS_POOL_EXCLUSION_SECS: u64 = 30 * 86_400;

const STRESS_DRAW_DOMAIN_TAG: &[u8] = b"synthg:StressDraw:v1\0";

/// Deterministic perturbation stress card drawn at actuation/seal (Doc 12 §2.10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StressDeckCard {
    pub card_id: String,
    pub title: String,
    pub probe_domain: String,
}

/// Return the seven canonical Doc 12 §2.10 stress deck cards in fixed order.
pub fn canonical_stress_deck() -> Vec<StressDeckCard> {
    let entries = [
        ("stress.dusk_storm_shift", "Dusk Storm Shift (3400 K + Rain)", "spectral_emf"),
        ("stress.webgl2_constrained", "Constrained WebGL2 Parity", "dual_backend_cdp"),
        ("stress.instance_crowd_10x", "10x INST Crowd Scaling", "aref_inst_lru"),
        ("stress.wind_strouhal_spike", "Peak Aero-Acoustic Wind Load", "procedural_qac"),
        ("stress.wet_grade_15pct", "Rain-Slick 15% Grade Traction", "behavior_b2"),
        ("stress.steep_scree_hop", "Uneven Loose Scree Hop", "behavior_b3"),
        ("stress.cluttered_corridor_camera", "Cluttered Corridor Camera", "behavior_b4_b5"),
    ];
    entries
        .into_iter()
        .map(|(id, title, domain)| StressDeckCard {
            card_id: id.into(),
            title: title.into(),
            probe_domain: domain.into(),
        })
        .collect()
}

/// Deterministically draw `count` unique stress cards seeded by lowercase 64-hex SHA-256.
pub fn draw_stress_cards(seed_sha256: &str, count: usize) -> Result<Vec<StressDeckCard>, GamError> {
    if !is_valid_sha256_hex(seed_sha256) {
        return Err(GamError::InvalidDigest(
            "stress deck seed_sha256 must be lowercase 64-hex SHA-256".into(),
        ));
    }
    let mut deck = canonical_stress_deck();
    if count == 0 || count > deck.len() {
        return Err(GamError::Invariant(format!(
            "stress card draw count {count} outside 1..={}",
            deck.len()
        )));
    }
    for i in 0..count {
        let mut preimage = Vec::with_capacity(STRESS_DRAW_DOMAIN_TAG.len() + seed_sha256.len() + 24);
        preimage.extend_from_slice(STRESS_DRAW_DOMAIN_TAG);
        preimage.extend_from_slice(seed_sha256.as_bytes());
        preimage.push(b':');
        preimage.extend_from_slice(i.to_string().as_bytes());
        let step_hex = sha256_hex(&preimage);
        let word = u64::from_str_radix(&step_hex[..16], 16)
            .map_err(|_| GamError::InvalidDigest("failed to parse stress draw word".into()))?;
        let remaining = deck.len() - i;
        let j = i + (word as usize % remaining);
        deck.swap(i, j);
    }
    deck.truncate(count);
    Ok(deck)
}

/// Press-your-luck optimisation push attempt beyond a banked proof (Doc 12 §2.8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptimisationPushAttempt {
    pub attempt_id: String,
    pub actor: ActorKind,
    pub banked_proof_sha256: String,
    pub push_attempt_index: u8,
    pub push_tokens_consumed: u128,
    pub forbidden_tool_bypass_count: u64,
    pub licensing_violation: bool,
    pub push_verified_improved: bool,
}

/// Deterministic verdict returned by [`evaluate_optimisation_push`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptimisationPushVerdict {
    pub accepted: bool,
    pub rollback_allowed: bool,
    pub active_banked_proof_sha256: Option<String>,
    pub tokens_charged_to_series: u128,
}

/// Validate a bounded (`1..=3`) AI optimisation push attempt and rollback eligibility.
pub fn evaluate_optimisation_push(
    push: &OptimisationPushAttempt,
) -> Result<OptimisationPushVerdict, GamError> {
    if !push.actor.is_slashable() {
        return Err(GamError::HumanProtectionViolation(
            "OptimisationPushAttempt applies only to ModelProcessAgent, not NaturalPerson".into(),
        ));
    }
    if push.attempt_id.trim().is_empty() {
        return Err(GamError::Invariant(
            "optimisation push attempt_id must not be empty".into(),
        ));
    }
    if !is_valid_sha256_hex(&push.banked_proof_sha256) {
        return Err(GamError::InvalidDigest(
            "optimisation push banked_proof_sha256 must be lowercase 64-hex SHA-256".into(),
        ));
    }
    if push.push_attempt_index == 0 || push.push_attempt_index > MAX_OPTIMISATION_PUSH_ATTEMPTS {
        return Err(GamError::Invariant(format!(
            "push_attempt_index {} outside 1..={MAX_OPTIMISATION_PUSH_ATTEMPTS}",
            push.push_attempt_index
        )));
    }
    let forfeited = push.forbidden_tool_bypass_count > 0 || push.licensing_violation;
    if forfeited {
        return Ok(OptimisationPushVerdict {
            accepted: false,
            rollback_allowed: false,
            active_banked_proof_sha256: None,
            tokens_charged_to_series: push.push_tokens_consumed,
        });
    }
    Ok(OptimisationPushVerdict {
        accepted: push.push_verified_improved,
        rollback_allowed: true,
        active_banked_proof_sha256: Some(push.banked_proof_sha256.clone()),
        tokens_charged_to_series: push.push_tokens_consumed,
    })
}

/// Prosperity Anti-Monopoly neighborhood completion record (Rule P4, Doc 12 §3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommonsNeighborhoodSet {
    pub set_id: String,
    pub total_members: u64,
    pub verified_members: u64,
    pub member_ids: Vec<String>,
    pub neighborhood_complete: bool,
}

/// Evaluate Rule P4 from pre-counted totals (`total >= 3 && verified == total`).
pub fn evaluate_neighborhood_counts(
    set_id: &str,
    total_members: u64,
    verified_members: u64,
) -> Result<CommonsNeighborhoodSet, GamError> {
    if set_id.trim().is_empty() {
        return Err(GamError::Invariant("neighborhood set_id must not be empty".into()));
    }
    if verified_members > total_members {
        return Err(GamError::Invariant(format!(
            "verified_members {verified_members} exceeds total_members {total_members}"
        )));
    }
    Ok(CommonsNeighborhoodSet {
        set_id: set_id.trim().into(),
        total_members,
        verified_members,
        member_ids: Vec::new(),
        neighborhood_complete: total_members >= MIN_NEIGHBORHOOD_MEMBERS
            && verified_members == total_members,
    })
}

/// Evaluate Rule P4 from member IDs with duplicate-ID Sybil resistance.
pub fn evaluate_neighborhood_members(
    set_id: &str,
    members: &[String],
    verified_members: &[String],
) -> Result<CommonsNeighborhoodSet, GamError> {
    if set_id.trim().is_empty() {
        return Err(GamError::Invariant("neighborhood set_id must not be empty".into()));
    }
    let mut member_set = BTreeSet::new();
    for m in members {
        let trimmed = m.trim();
        if trimmed.is_empty() {
            return Err(GamError::Invariant(
                "neighborhood member ID must not be empty".into(),
            ));
        }
        member_set.insert(trimmed.to_owned());
    }
    let mut verified_set = BTreeSet::new();
    for v in verified_members {
        let trimmed = v.trim();
        if !member_set.contains(trimmed) {
            return Err(GamError::Invariant(format!(
                "verified member '{trimmed}' is not registered in neighborhood '{set_id}'"
            )));
        }
        verified_set.insert(trimmed.to_owned());
    }
    let total = member_set.len() as u64;
    let verified = verified_set.len() as u64;
    Ok(CommonsNeighborhoodSet {
        set_id: set_id.trim().into(),
        total_members: total,
        verified_members: verified,
        member_ids: member_set.into_iter().collect(),
        neighborhood_complete: total >= MIN_NEIGHBORHOOD_MEMBERS && verified == total,
    })
}

/// Commons Pool compute-credit delegation record (SHACL `CommonsPoolDelegationFirewallShape`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommonsPoolDelegationRecord {
    pub record_id: String,
    pub actor: ActorKind,
    pub unit_tag: UnitTag,
    pub source_agent_id: String,
    pub delegated_units: u128,
    pub source_slashed_at_unix_secs: Option<u64>,
    pub source_orchestrator_did: String,
    pub source_weights_digest: Option<String>,
    pub beneficiary_orchestrator_did: String,
    pub beneficiary_weights_digest: Option<String>,
    pub evaluated_at_unix_secs: u64,
}

/// Validate unit-tag firewall, non-`NaturalPerson` restriction, zero net minting,
/// and 30-day same-origin exclusion for slashed commons pool delegations.
pub fn validate_commons_pool_delegation(
    record: &CommonsPoolDelegationRecord,
    pool_available_units: u128,
) -> Result<u128, GamError> {
    check_point_unit_firewall(record.unit_tag)?;
    if !record.actor.is_slashable() {
        return Err(GamError::HumanProtectionViolation(
            "CommonsPoolDelegationRecord applies only to ModelProcessAgent, never NaturalPerson"
                .into(),
        ));
    }
    if record.record_id.trim().is_empty()
        || record.source_agent_id.trim().is_empty()
        || record.source_orchestrator_did.trim().is_empty()
        || record.beneficiary_orchestrator_did.trim().is_empty()
    {
        return Err(GamError::Invariant(
            "commons pool delegation identifiers and orchestrator DIDs must not be empty".into(),
        ));
    }
    if record.delegated_units == 0 || record.delegated_units > pool_available_units {
        return Err(GamError::Invariant(format!(
            "commons pool delegation {} violates zero-minting balance {}",
            record.delegated_units, pool_available_units
        )));
    }
    if let Some(ref d) = record.source_weights_digest {
        if !is_valid_sha256_hex(d) {
            return Err(GamError::InvalidDigest("invalid source_weights_digest".into()));
        }
    }
    if let Some(ref d) = record.beneficiary_weights_digest {
        if !is_valid_sha256_hex(d) {
            return Err(GamError::InvalidDigest("invalid beneficiary_weights_digest".into()));
        }
    }
    if let Some(slashed_at) = record.source_slashed_at_unix_secs {
        if record.evaluated_at_unix_secs < slashed_at {
            return Err(GamError::Invariant(
                "commons pool delegation evaluated_at_unix_secs predates source_slashed_at_unix_secs"
                    .into(),
            ));
        }
        let elapsed = record.evaluated_at_unix_secs - slashed_at;
        if elapsed < COMMONS_POOL_EXCLUSION_SECS {
            let same_orch = record
                .source_orchestrator_did
                .trim()
                .eq_ignore_ascii_case(record.beneficiary_orchestrator_did.trim());
            let same_weights = match (
                &record.source_weights_digest,
                &record.beneficiary_weights_digest,
            ) {
                (Some(s), Some(b)) => s == b,
                (None, None) => false,
                (Some(_), None) | (None, Some(_)) => {
                    return Err(GamError::Invariant(
                        "asymmetric missing weights digest rejected during 30-day commons pool exclusion check"
                            .into(),
                    ));
                }
            };
            if same_orch || same_weights {
                return Err(GamError::Invariant(
                    "slashed origin excluded from same-origin commons pool bounty for 30 days"
                        .into(),
                ));
            }
        }
    }
    Ok(pool_available_units - record.delegated_units)
}
