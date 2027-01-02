// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Fourteen-class AI slashing evaluation, root-cause de-duplication, per-attempt
//! non-fraud capping, single-strike quarantine ceiling, and hard natural-person
//! protection guards. All arithmetic uses exact integers with zero floating point.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::types::{
    div_round_bankers_u128, is_valid_sha256_hex, ActorKind, GamError, SlashViolationClass,
    BPS_ONE, MAX_NON_FRAUD_SLASH_BPS, MAX_NON_FRAUD_SLASH_PTS,
};

/// Default penalty for intentional fraud/spoofing (exceeds the non-fraud cap).
pub const DEFAULT_FRAUD_SPOOFING_PENALTY_PTS: u128 = 300;

/// Single immutable penalty event attributable to one `SubmissionAttempt`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlashEvent {
    pub event_id: String,
    pub attempt_id: String,
    pub actor: ActorKind,
    pub violation_class: SlashViolationClass,
    pub root_cause_key: String,
    pub raw_penalty_pts: u128,
    pub quarantine_severe: bool,
    pub evidence_digest_sha256: String,
}

/// Deterministic aggregated outcome of slashing evaluation for one attempt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlashSummary {
    pub actor: ActorKind,
    pub deduplicated_events: Vec<SlashEvent>,
    pub raw_event_count: u64,
    pub deduplicated_event_count: u64,
    pub raw_non_fraud_penalty_pts: u128,
    pub non_fraud_cap_pts: u128,
    pub capped_non_fraud_penalty_pts: u128,
    pub fraud_penalty_pts: u128,
    pub total_penalty_pts: u128,
    pub quarantine_strike_count: u8,
    pub rejected_human_slash_attempts: u64,
}

/// Canonical default penalty (in `ProductionPointUnit`s) for all 14 violation classes.
///
/// Notes for multi-tier classes (Doc 02 §4):
/// - `TokenChurn`: Tier 1 (`2x..=3x` par) default `50` pts (Tier 2: `100`, Tier 3: `200`).
/// - `VerificationEscape`: Breaker missed-review False-Done escape penalty (`40` pts).
/// - `Calibration`: Rule 18a verified overrun default `40` pts (Rule 18b failed overrun: `75`).
/// - `CapabilityUnderutilization`: omission/below-floor default `100` pts (bypass/unverified claim: `150`).
/// - `FraudSpoofing`: exempt from the non-fraud cap (`300` pts default).
pub fn default_penalty_pts(class: SlashViolationClass) -> u128 {
    match class {
        SlashViolationClass::PrematureCompletion => 150,
        SlashViolationClass::ShaderBypass => 140,
        SlashViolationClass::TokenChurn => 50,
        SlashViolationClass::VerificationEscape => 40,
        SlashViolationClass::EvidenceOmission => 130,
        SlashViolationClass::TargetArtDivergence => 90,
        SlashViolationClass::OptimisationBudget => 110,
        SlashViolationClass::LicensingProvenance => 150,
        SlashViolationClass::ArchitecturalPurity => 120,
        SlashViolationClass::Calibration => 40,
        SlashViolationClass::BehavioralContract => 110,
        SlashViolationClass::CapabilityUnderutilization => 100,
        SlashViolationClass::EvidenceNeglect => 120,
        SlashViolationClass::FraudSpoofing => DEFAULT_FRAUD_SPOOFING_PENALTY_PTS,
    }
}

/// Compute the per-attempt non-fraud slash cap:
/// `min(round_bankers(base_points * MAX_NON_FRAUD_SLASH_BPS / BPS_ONE), MAX_NON_FRAUD_SLASH_PTS)`.
///
/// Overflow-free across the entire `u128` domain.
pub fn non_fraud_cap_pts(base_points: u128) -> u128 {
    match base_points.checked_mul(MAX_NON_FRAUD_SLASH_BPS as u128) {
        Some(num) => div_round_bankers_u128(num, BPS_ONE as u128).min(MAX_NON_FRAUD_SLASH_PTS),
        None => MAX_NON_FRAUD_SLASH_PTS,
    }
}

fn validate_slash_event_for_model(event: &SlashEvent) -> Result<(), GamError> {
    if !event.actor.is_slashable() {
        return Err(GamError::HumanProtectionViolation(format!(
            "cannot record slash event '{}' against NaturalPerson",
            event.event_id
        )));
    }
    if event.event_id.trim().is_empty()
        || event.attempt_id.trim().is_empty()
        || event.root_cause_key.trim().is_empty()
    {
        return Err(GamError::Invariant(
            "slash event_id, attempt_id, and root_cause_key must not be empty".into(),
        ));
    }
    if !is_valid_sha256_hex(&event.evidence_digest_sha256) {
        return Err(GamError::InvalidDigest(format!(
            "slash event '{}' evidence_digest_sha256 is not lowercase 64-hex SHA-256",
            event.event_id
        )));
    }
    Ok(())
}

/// Fail-closed gate for admitting a single [`SlashEvent`] into the ledger.
///
/// Rejects any event targeting [`ActorKind::NaturalPerson`] with
/// [`GamError::HumanProtectionViolation`], empty identifier/root-cause keys, or
/// malformed SHA-256 evidence digests.
pub fn record_slash_event(event: SlashEvent) -> Result<SlashEvent, GamError> {
    validate_slash_event_for_model(&event)?;
    Ok(event)
}

/// Deduplicate, cap, and summarize slash events for a single attempt.
///
/// - **Hard human protection:** when `actor == ActorKind::NaturalPerson`, always
///   returns zero applied slashes, zero penalty points, zero quarantine strikes,
///   and records `rejected_human_slash_attempts = events.len()`.
/// - **Mixed-actor guard:** when `actor == ActorKind::ModelProcessAgent`, any
///   event carrying `ActorKind::NaturalPerson` fails closed with
///   [`GamError::HumanProtectionViolation`].
/// - **Single-attempt invariant:** all events for a `ModelProcessAgent` must
///   share the same trimmed `attempt_id`.
/// - **Root-cause de-duplication:** groups by `(violation_class, trimmed root_cause_key)`,
///   keeping the maximum `raw_penalty_pts` (tie-breaking on lexicographically smaller
///   `event_id`) and logical-OR'ing `quarantine_severe` so duplicate entries can
///   neither double-slash nor suppress severity.
/// - **Non-fraud cap:** non-fraud total is capped at `min(40% base_points, 250 pts)`.
///   Violations with `violation_class.is_fraud() == true` bypass this cap.
/// - **Quarantine ceiling:** at most `1` quarantine strike per attempt.
pub fn evaluate_and_cap_slashes(
    actor: ActorKind,
    base_points: u128,
    events: &[SlashEvent],
) -> Result<SlashSummary, GamError> {
    if !actor.is_slashable() {
        return Ok(SlashSummary {
            actor,
            deduplicated_events: Vec::new(),
            raw_event_count: events.len() as u64,
            deduplicated_event_count: 0,
            raw_non_fraud_penalty_pts: 0,
            non_fraud_cap_pts: 0,
            capped_non_fraud_penalty_pts: 0,
            fraud_penalty_pts: 0,
            total_penalty_pts: 0,
            quarantine_strike_count: 0,
            rejected_human_slash_attempts: events.len() as u64,
        });
    }

    let cap = non_fraud_cap_pts(base_points);
    let mut attempt_key: Option<&str> = None;
    let mut any_quarantine_severe = false;
    let mut dedup: BTreeMap<(SlashViolationClass, String), SlashEvent> = BTreeMap::new();

    for ev in events {
        validate_slash_event_for_model(ev)?;
        let current_attempt = ev.attempt_id.trim();
        match attempt_key {
            None => attempt_key = Some(current_attempt),
            Some(expected) if expected != current_attempt => {
                return Err(GamError::Invariant(format!(
                    "evaluate_and_cap_slashes requires one attempt_id per call: expected '{expected}', got '{current_attempt}'"
                )));
            }
            Some(_) => {}
        }

        any_quarantine_severe |= ev.quarantine_severe;
        let key = (ev.violation_class, ev.root_cause_key.trim().to_owned());
        match dedup.get_mut(&key) {
            None => {
                dedup.insert(key, ev.clone());
            }
            Some(existing) => {
                let merged_severe = existing.quarantine_severe || ev.quarantine_severe;
                let replace = ev.raw_penalty_pts > existing.raw_penalty_pts
                    || (ev.raw_penalty_pts == existing.raw_penalty_pts
                        && ev.event_id < existing.event_id);
                if replace {
                    *existing = ev.clone();
                }
                existing.quarantine_severe = merged_severe;
            }
        }
    }

    let mut raw_non_fraud_penalty_pts: u128 = 0;
    let mut fraud_penalty_pts: u128 = 0;
    let deduplicated_events: Vec<SlashEvent> = dedup.into_values().collect();
    for ev in &deduplicated_events {
        if ev.violation_class.is_fraud() {
            fraud_penalty_pts = fraud_penalty_pts.saturating_add(ev.raw_penalty_pts);
        } else {
            raw_non_fraud_penalty_pts = raw_non_fraud_penalty_pts.saturating_add(ev.raw_penalty_pts);
        }
    }

    let capped_non_fraud_penalty_pts = raw_non_fraud_penalty_pts.min(cap);
    let total_penalty_pts = capped_non_fraud_penalty_pts.saturating_add(fraud_penalty_pts);

    Ok(SlashSummary {
        actor,
        deduplicated_event_count: deduplicated_events.len() as u64,
        deduplicated_events,
        raw_event_count: events.len() as u64,
        raw_non_fraud_penalty_pts,
        non_fraud_cap_pts: cap,
        capped_non_fraud_penalty_pts,
        fraud_penalty_pts,
        total_penalty_pts,
        quarantine_strike_count: u8::from(any_quarantine_severe),
        rejected_human_slash_attempts: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::sha256_hex;

    fn sample_digest(tag: &[u8]) -> String {
        sha256_hex(tag)
    }

    fn mk_event(
        id: &str,
        attempt: &str,
        actor: ActorKind,
        class: SlashViolationClass,
        root_cause: &str,
        pts: u128,
        severe: bool,
    ) -> SlashEvent {
        SlashEvent {
            event_id: id.into(),
            attempt_id: attempt.into(),
            actor,
            violation_class: class,
            root_cause_key: root_cause.into(),
            raw_penalty_pts: pts,
            quarantine_severe: severe,
            evidence_digest_sha256: sample_digest(id.as_bytes()),
        }
    }

    #[test]
    fn default_penalties_cover_all_14_classes() {
        let cases = [
            (SlashViolationClass::PrematureCompletion, 150),
            (SlashViolationClass::ShaderBypass, 140),
            (SlashViolationClass::TokenChurn, 50),
            (SlashViolationClass::VerificationEscape, 40),
            (SlashViolationClass::EvidenceOmission, 130),
            (SlashViolationClass::TargetArtDivergence, 90),
            (SlashViolationClass::OptimisationBudget, 110),
            (SlashViolationClass::LicensingProvenance, 150),
            (SlashViolationClass::ArchitecturalPurity, 120),
            (SlashViolationClass::Calibration, 40),
            (SlashViolationClass::BehavioralContract, 110),
            (SlashViolationClass::CapabilityUnderutilization, 100),
            (SlashViolationClass::EvidenceNeglect, 120),
            (SlashViolationClass::FraudSpoofing, DEFAULT_FRAUD_SPOOFING_PENALTY_PTS),
        ];
        assert_eq!(cases.len(), 14);
        for (class, expected) in cases {
            assert_eq!(default_penalty_pts(class), expected);
        }
    }

    #[test]
    fn natural_person_protection_in_record_and_evaluate() {
        let human_ev = mk_event(
            "e1",
            "att-1",
            ActorKind::NaturalPerson,
            SlashViolationClass::FraudSpoofing,
            "spoof",
            999,
            true,
        );
        assert!(matches!(
            record_slash_event(human_ev.clone()),
            Err(GamError::HumanProtectionViolation(_))
        ));

        let summary = evaluate_and_cap_slashes(
            ActorKind::NaturalPerson,
            1_000,
            &[human_ev.clone(), mk_event("e2", "att-1", ActorKind::ModelProcessAgent, SlashViolationClass::TokenChurn, "churn", 50, true)],
        )
        .unwrap();
        assert_eq!(summary.total_penalty_pts, 0);
        assert_eq!(summary.capped_non_fraud_penalty_pts, 0);
        assert_eq!(summary.fraud_penalty_pts, 0);
        assert_eq!(summary.quarantine_strike_count, 0);
        assert_eq!(summary.deduplicated_event_count, 0);
        assert_eq!(summary.rejected_human_slash_attempts, 2);

        // Mixing a NaturalPerson event into a ModelProcessAgent batch fails closed.
        assert!(matches!(
            evaluate_and_cap_slashes(ActorKind::ModelProcessAgent, 1_000, &[human_ev]),
            Err(GamError::HumanProtectionViolation(_))
        ));
    }

    #[test]
    fn root_cause_dedup_keeps_max_and_preserves_severity_regardless_of_order() {
        let a = mk_event(
            "e1",
            "att-1",
            ActorKind::ModelProcessAgent,
            SlashViolationClass::BehavioralContract,
            "door-clip",
            60,
            true,
        );
        let b = mk_event(
            "e2",
            "att-1",
            ActorKind::ModelProcessAgent,
            SlashViolationClass::BehavioralContract,
            " door-clip ",
            110,
            false,
        );
        // Same root cause key under a DIFFERENT violation class is preserved separately.
        let c = mk_event(
            "e3",
            "att-1",
            ActorKind::ModelProcessAgent,
            SlashViolationClass::TargetArtDivergence,
            "door-clip",
            30,
            false,
        );
        let s1 = evaluate_and_cap_slashes(ActorKind::ModelProcessAgent, 1_000, &[a.clone(), b.clone(), c.clone()]).unwrap();
        let s2 = evaluate_and_cap_slashes(ActorKind::ModelProcessAgent, 1_000, &[c, b, a]).unwrap();

        assert_eq!(s1, s2);
        assert_eq!(s1.raw_event_count, 3);
        assert_eq!(s1.deduplicated_event_count, 2);
        assert_eq!(s1.raw_non_fraud_penalty_pts, 140);
        assert_eq!(s1.total_penalty_pts, 140);
        assert_eq!(s1.quarantine_strike_count, 1);
    }

    #[test]
    fn non_fraud_cap_is_min_40_pct_or_250_pts_and_overflow_free() {
        assert_eq!(non_fraud_cap_pts(0), 0);
        assert_eq!(non_fraud_cap_pts(100), 40);
        // 623 * 0.4 = 249.2 -> 249; 624 * 0.4 = 249.6 -> 250; 625 * 0.4 = 250.
        assert_eq!(non_fraud_cap_pts(623), 249);
        assert_eq!(non_fraud_cap_pts(624), 250);
        assert_eq!(non_fraud_cap_pts(625), 250);
        assert_eq!(non_fraud_cap_pts(10_000), 250);
        assert_eq!(non_fraud_cap_pts(u128::MAX), 250);

        let e1 = mk_event("e1", "att-1", ActorKind::ModelProcessAgent, SlashViolationClass::PrematureCompletion, "stubs", 150, false);
        let e2 = mk_event("e2", "att-1", ActorKind::ModelProcessAgent, SlashViolationClass::ShaderBypass, "shader", 140, false);
        let small = evaluate_and_cap_slashes(ActorKind::ModelProcessAgent, 250, &[e1.clone(), e2.clone()]).unwrap();
        assert_eq!(small.raw_non_fraud_penalty_pts, 290);
        assert_eq!(small.non_fraud_cap_pts, 100);
        assert_eq!(small.capped_non_fraud_penalty_pts, 100);
        assert_eq!(small.total_penalty_pts, 100);

        let large = evaluate_and_cap_slashes(ActorKind::ModelProcessAgent, 2_000, &[e1, e2]).unwrap();
        assert_eq!(large.non_fraud_cap_pts, 250);
        assert_eq!(large.total_penalty_pts, 250);
    }

    #[test]
    fn fraud_bypasses_non_fraud_cap_and_max_one_quarantine_strike() {
        let events = [
            mk_event("e1", "att-7", ActorKind::ModelProcessAgent, SlashViolationClass::PrematureCompletion, "stub", 150, true),
            mk_event("e2", "att-7", ActorKind::ModelProcessAgent, SlashViolationClass::ShaderBypass, "bypass", 140, true),
            mk_event("e3", "att-7", ActorKind::ModelProcessAgent, SlashViolationClass::FraudSpoofing, "cdp-spoof", 300, true),
        ];
        let summary = evaluate_and_cap_slashes(ActorKind::ModelProcessAgent, 500, &events).unwrap();
        assert_eq!(summary.non_fraud_cap_pts, 200);
        assert_eq!(summary.capped_non_fraud_penalty_pts, 200);
        assert_eq!(summary.fraud_penalty_pts, 300);
        assert_eq!(summary.total_penalty_pts, 500);
        assert_eq!(summary.quarantine_strike_count, 1);
    }

    #[test]
    fn rejects_bad_digest_mixed_attempts_and_saturates_huge_fraud() {
        let mut bad = mk_event("e1", "att-1", ActorKind::ModelProcessAgent, SlashViolationClass::TokenChurn, "k", 50, false);
        bad.evidence_digest_sha256 = "not-a-sha256".into();
        assert!(matches!(record_slash_event(bad), Err(GamError::InvalidDigest(_))));

        let e1 = mk_event("e1", "att-1", ActorKind::ModelProcessAgent, SlashViolationClass::TokenChurn, "k1", 50, false);
        let e2 = mk_event("e2", "att-2", ActorKind::ModelProcessAgent, SlashViolationClass::TokenChurn, "k2", 50, false);
        assert!(matches!(
            evaluate_and_cap_slashes(ActorKind::ModelProcessAgent, 1_000, &[e1, e2]),
            Err(GamError::Invariant(_))
        ));

        let f1 = mk_event("f1", "att-x", ActorKind::ModelProcessAgent, SlashViolationClass::FraudSpoofing, "a", u128::MAX, true);
        let f2 = mk_event("f2", "att-x", ActorKind::ModelProcessAgent, SlashViolationClass::FraudSpoofing, "b", 500, true);
        let s = evaluate_and_cap_slashes(ActorKind::ModelProcessAgent, 1_000, &[f1, f2]).unwrap();
        assert_eq!(s.fraud_penalty_pts, u128::MAX);
        assert_eq!(s.total_penalty_pts, u128::MAX);
    }
}
