// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Tests for Stress Deck, Optimisation Push, Prosperity Rule P4, commons pool
//! firewall, and Pareto bottleneck axis scoring.

use std::collections::BTreeSet;

use super::*;
use crate::types::{sha256_hex, ActorKind, GamError, UnitTag};

fn digest(label: &[u8]) -> String {
    sha256_hex(label)
}

#[test]
fn stress_deck_determinism_and_optimisation_push_cap() {
    let seed = digest(b"season-42-seed");
    let d1 = draw_stress_cards(&seed, 4).unwrap();
    let d2 = draw_stress_cards(&seed, 4).unwrap();
    assert_eq!(d1, d2);
    assert_eq!(d1.len(), 4);
    let ids: BTreeSet<_> = d1.iter().map(|c| c.card_id.as_str()).collect();
    assert_eq!(ids.len(), 4);

    // Invalid seed or out-of-range counts fail closed.
    assert!(matches!(draw_stress_cards("bad-seed", 2), Err(GamError::InvalidDigest(_))));
    assert!(matches!(draw_stress_cards(&seed, 0), Err(GamError::Invariant(_))));
    assert!(matches!(draw_stress_cards(&seed, 8), Err(GamError::Invariant(_))));

    // Full deck draw preserves all 7 unique canonical cards.
    let all = draw_stress_cards(&seed, 7).unwrap();
    let all_ids: BTreeSet<_> = all.iter().map(|c| c.card_id.as_str()).collect();
    assert_eq!(all_ids.len(), 7);

    // Optimisation Push capped at 1..=3.
    let banked = digest(b"banked-silver");
    for idx in 1..=MAX_OPTIMISATION_PUSH_ATTEMPTS {
        let res = evaluate_optimisation_push(&OptimisationPushAttempt {
            attempt_id: format!("push-{idx}"),
            actor: ActorKind::ModelProcessAgent,
            banked_proof_sha256: banked.clone(),
            push_attempt_index: idx,
            push_tokens_consumed: 250,
            forbidden_tool_bypass_count: 0,
            licensing_violation: false,
            push_verified_improved: idx == 3,
        })
        .unwrap();
        assert!(res.rollback_allowed);
        assert_eq!(res.tokens_charged_to_series, 250);
        assert_eq!(res.active_banked_proof_sha256.as_deref(), Some(banked.as_str()));
        assert_eq!(res.accepted, idx == 3);
    }

    for bad_idx in [0u8, 4, 255] {
        assert!(matches!(
            evaluate_optimisation_push(&OptimisationPushAttempt {
                attempt_id: "push-bad".into(),
                actor: ActorKind::ModelProcessAgent,
                banked_proof_sha256: banked.clone(),
                push_attempt_index: bad_idx,
                push_tokens_consumed: 100,
                forbidden_tool_bypass_count: 0,
                licensing_violation: false,
                push_verified_improved: true,
            }),
            Err(GamError::Invariant(_))
        ));
    }

    // Forbidden tool bypass or licensing violation forfeits rollback while charging 100% tokens.
    let forfeit = evaluate_optimisation_push(&OptimisationPushAttempt {
        attempt_id: "push-bypass".into(),
        actor: ActorKind::ModelProcessAgent,
        banked_proof_sha256: banked.clone(),
        push_attempt_index: 2,
        push_tokens_consumed: 900,
        forbidden_tool_bypass_count: 1,
        licensing_violation: false,
        push_verified_improved: true,
    })
    .unwrap();
    assert!(!forfeit.accepted);
    assert!(!forfeit.rollback_allowed);
    assert!(forfeit.active_banked_proof_sha256.is_none());
    assert_eq!(forfeit.tokens_charged_to_series, 900);

    let lic_forfeit = evaluate_optimisation_push(&OptimisationPushAttempt {
        attempt_id: "push-lic".into(),
        actor: ActorKind::ModelProcessAgent,
        banked_proof_sha256: banked.clone(),
        push_attempt_index: 1,
        push_tokens_consumed: 400,
        forbidden_tool_bypass_count: 0,
        licensing_violation: true,
        push_verified_improved: true,
    })
    .unwrap();
    assert!(!lic_forfeit.rollback_allowed);
    assert!(lic_forfeit.active_banked_proof_sha256.is_none());

    // NaturalPerson rejected fail-closed.
    assert!(matches!(
        evaluate_optimisation_push(&OptimisationPushAttempt {
            attempt_id: "push-human".into(),
            actor: ActorKind::NaturalPerson,
            banked_proof_sha256: banked,
            push_attempt_index: 1,
            push_tokens_consumed: 10,
            forbidden_tool_bypass_count: 0,
            licensing_violation: false,
            push_verified_improved: false,
        }),
        Err(GamError::HumanProtectionViolation(_))
    ));
}

#[test]
fn prosperity_neighborhood_rule_p4_and_commons_pool_firewall() {
    // Rule P4 counts: >= 3 && verified == total.
    assert!(!evaluate_neighborhood_counts("n-2", 2, 2).unwrap().neighborhood_complete);
    assert!(!evaluate_neighborhood_counts("n-3-part", 3, 2).unwrap().neighborhood_complete);
    assert!(evaluate_neighborhood_counts("n-3-full", 3, 3).unwrap().neighborhood_complete);
    assert!(matches!(
        evaluate_neighborhood_counts("n-bad", 3, 4),
        Err(GamError::Invariant(_))
    ));

    // Duplicate-ID Sybil stuffing collapses to 1 unique member -> incomplete.
    let sybil = evaluate_neighborhood_members(
        "n-sybil",
        &["a".into(), "a".into(), " a ".into()],
        &["a".into()],
    )
    .unwrap();
    assert_eq!(sybil.total_members, 1);
    assert!(!sybil.neighborhood_complete);

    let legit = evaluate_neighborhood_members(
        "n-legit",
        &["m1".into(), "m2".into(), "m3".into()],
        &["m3".into(), "m1".into(), "m2".into()],
    )
    .unwrap();
    assert_eq!(legit.total_members, 3);
    assert_eq!(legit.verified_members, 3);
    assert!(legit.neighborhood_complete);
    assert!(matches!(
        evaluate_neighborhood_members(
            "n-ghost",
            &["m1".into(), "m2".into(), "m3".into()],
            &["intruder".into()],
        ),
        Err(GamError::Invariant(_))
    ));

    // CommonsPoolDelegationRecord firewall, non-NaturalPerson, zero-minting & 30-day exclusion.
    let base = CommonsPoolDelegationRecord {
        record_id: "del-1".into(),
        actor: ActorKind::ModelProcessAgent,
        unit_tag: UnitTag::ProductionPointUnit,
        source_agent_id: "agent-slashed".into(),
        delegated_units: 200,
        source_slashed_at_unix_secs: Some(1_000_000),
        source_orchestrator_did: "did:qi:orch-a".into(),
        source_weights_digest: Some(digest(b"w-slashed")),
        beneficiary_orchestrator_did: "did:qi:orch-b".into(),
        beneficiary_weights_digest: Some(digest(b"w-clean")),
        evaluated_at_unix_secs: 1_000_000 + 86_400,
    };
    assert_eq!(validate_commons_pool_delegation(&base, 500).unwrap(), 300);

    for bad_tag in [
        UnitTag::FiduciarySettlementUnit,
        UnitTag::FiniteRecoveryShare,
        UnitTag::ContributionProvenanceUnit,
        UnitTag::ResourceObservationUnit,
    ] {
        let mut r = base.clone();
        r.unit_tag = bad_tag;
        assert!(matches!(
            validate_commons_pool_delegation(&r, 500),
            Err(GamError::UnitConflationViolation(_))
        ));
    }

    let mut human = base.clone();
    human.actor = ActorKind::NaturalPerson;
    assert!(matches!(
        validate_commons_pool_delegation(&human, 500),
        Err(GamError::HumanProtectionViolation(_))
    ));

    // Zero net minting and backdated clock fail closed.
    assert!(matches!(
        validate_commons_pool_delegation(&base, 199),
        Err(GamError::Invariant(_))
    ));
    let mut backdated = base.clone();
    backdated.evaluated_at_unix_secs = 999_999;
    assert!(matches!(
        validate_commons_pool_delegation(&backdated, 500),
        Err(GamError::Invariant(_))
    ));

    // Same orchestrator or same weights within 30 days rejected; at exactly 30 days allowed.
    let mut same_orch = base.clone();
    same_orch.beneficiary_orchestrator_did = " DID:QI:ORCH-A ".into();
    assert!(matches!(
        validate_commons_pool_delegation(&same_orch, 500),
        Err(GamError::Invariant(_))
    ));
    same_orch.evaluated_at_unix_secs = 1_000_000 + COMMONS_POOL_EXCLUSION_SECS;
    assert_eq!(validate_commons_pool_delegation(&same_orch, 500).unwrap(), 300);

    let mut same_weights = base.clone();
    same_weights.beneficiary_weights_digest = Some(digest(b"w-slashed"));
    assert!(matches!(
        validate_commons_pool_delegation(&same_weights, 500),
        Err(GamError::Invariant(_))
    ));

    // Asymmetric missing weights digest within 30 days fails closed (RT-PROS-01).
    let mut missing_beneficiary = base.clone();
    missing_beneficiary.beneficiary_weights_digest = None;
    assert!(matches!(
        validate_commons_pool_delegation(&missing_beneficiary, 500),
        Err(GamError::Invariant(_))
    ));
    let mut missing_source = base.clone();
    missing_source.source_weights_digest = None;
    assert!(matches!(
        validate_commons_pool_delegation(&missing_source, 500),
        Err(GamError::Invariant(_))
    ));
    // Both missing with distinct orchestrator DIDs stays permitted; after 30 days asymmetric passes.
    let mut both_missing = base;
    both_missing.source_weights_digest = None;
    both_missing.beneficiary_weights_digest = None;
    assert_eq!(validate_commons_pool_delegation(&both_missing, 500).unwrap(), 300);
    missing_beneficiary.evaluated_at_unix_secs = 1_000_000 + COMMONS_POOL_EXCLUSION_SECS;
    assert_eq!(
        validate_commons_pool_delegation(&missing_beneficiary, 500).unwrap(),
        300
    );

    assert_eq!(pareto_bottleneck_axis_bps(&[9_500, 7_200, 8_800, 12_000]).unwrap(), 7_200);
    assert!(matches!(
        pareto_bottleneck_axis_bps(&[]),
        Err(GamError::MissingMandatoryMetric(_))
    ));
}
