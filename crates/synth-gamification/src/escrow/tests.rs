// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Unit and adversarial tests for `escrow`.

use std::collections::BTreeMap;

use super::helpers::compute_escrow_receipt;
use super::*;
use crate::proof_bundle::{seal_bundle, PROLOG_SENTINEL_BUDGET_BYTES};
use crate::scoring::{compute_core_score, ScoreInput};
use crate::slashes::SlashEvent;
use crate::types::{sha256_hex, BPS_ONE};

const T0: u64 = 1_750_000_000;

fn sealed_bundle(actor: ActorKind, provider: &str, breaker: Option<&str>) -> DeterministicProofBundle {
    let mut bundle = DeterministicProofBundle {
        bundle_id: "bundle-escrow-01".into(),
        objective_id: "obj-stage9-hero".into(),
        artifact_sha256: sha256_hex(b"artifact-v2"),
        producer_actor: actor,
        provider_id: provider.into(),
        breaker_provider_id: breaker.map(str::to_owned),
        claimed_complete: true,
        verified: true,
        holo_v2_section_present: true,
        raymarch_max_steps: Some(20),
        ring_budget_utilization_bps: Some(6_500),
        software_rasterizer_fallback: false,
        cpu_skinning_fallback: false,
        sentinel_peak_bytes: Some(12 * 1024 * 1024),
        sentinel_budget_bytes: PROLOG_SENTINEL_BUDGET_BYTES,
        zero_js_eval: true,
        sealed_digest_sha256: String::new(),
        sub_proof_digests: BTreeMap::new(),
    };
    seal_bundle(&mut bundle).expect("seal valid bundle");
    bundle
}

fn score_for(actor: ActorKind, unit_tag: UnitTag, base_points: u128, bonus: u128) -> ScoreBreakdown {
    compute_core_score(&ScoreInput {
        actor,
        unit_tag,
        base_points,
        quality_mult_bps: BPS_ONE,
        capability_grade_cap_bps: None,
        efficiency_ratio_bps: BPS_ONE,
        capped_bonus_pts: bonus,
        slash_events: Vec::new(),
    })
    .expect("compute score")
}

#[test]
fn constants_and_complexity_tier_thresholds_match_spec() {
    assert_eq!(SURVIVAL_TIMELOCK_SECS, 259_200);
    assert_eq!(RETROACTIVE_REGRESSION_VIOLATION, SlashViolationClass::VerificationEscape);

    let cases = [
        (ComplexityTier::TierSMicro, 10),
        (ComplexityTier::TierMStandard, 15),
        (ComplexityTier::TierLHero, 25),
        (ComplexityTier::TierXLChronicle, 40),
    ];
    for (tier, expected_events) in cases {
        let bundle = sealed_bundle(ActorKind::ModelProcessAgent, "ProviderA", Some("ProviderB"));
        let score = score_for(ActorKind::ModelProcessAgent, UnitTag::ProductionPointUnit, 1_000, 0);
        let rec = open_escrow(&score, &bundle, tier, T0).unwrap();
        assert_eq!(rec.required_survival_events, expected_events);
        assert_eq!(rec.immediate_pts, 400);
        assert_eq!(rec.escrowed_pts, 600);
        assert_eq!(rec.status, EscrowStatus::LockedPendingSurvival);
        assert!(verify_escrow_receipt(&rec).is_ok());
    }
}

#[test]
fn natural_person_bypasses_escrow_and_rejects_retroactive_slash() {
    let mut bundle = sealed_bundle(ActorKind::NaturalPerson, "HumanCreator", None);
    bundle.sealed_digest_sha256.clear();
    let mut score = score_for(ActorKind::NaturalPerson, UnitTag::ProductionPointUnit, 1_000, 120);
    // Even if a forged ScoreBreakdown attempts to split a human score, escrow stays zero.
    score.immediate_pts = 400;
    score.escrowed_pts = 720;

    let mut rec = open_escrow(&score, &bundle, ComplexityTier::TierXLChronicle, T0).unwrap();
    assert_eq!(rec.status, EscrowStatus::BypassedHumanDirect);
    assert_eq!(rec.immediate_pts, 1_120);
    assert_eq!(rec.escrowed_pts, 0);
    assert_eq!(rec.required_survival_events, 0);
    assert_eq!(rec.breaker_receipt_sha256, None);
    assert!(verify_escrow_receipt(&rec).is_ok());

    assert_eq!(
        try_vest_escrow(&mut rec, T0, 0).unwrap(),
        EscrowStatus::BypassedHumanDirect
    );

    let evidence = sha256_hex(b"claimed-escape");
    assert!(matches!(
        apply_retroactive_regression_slash(&mut rec, &evidence),
        Err(GamError::HumanProtectionViolation(_))
    ));
    // Record remains completely untouched after rejected slash.
    assert_eq!(rec.status, EscrowStatus::BypassedHumanDirect);
    assert!(!rec.regression_escape_detected);
    assert!(verify_escrow_receipt(&rec).is_ok());

    // Tampering a human record into LockedPendingSurvival fails closed.
    rec.status = EscrowStatus::LockedPendingSurvival;
    assert!(matches!(
        try_vest_escrow(&mut rec, T0 + SURVIVAL_TIMELOCK_SECS, 100),
        Err(GamError::HumanProtectionViolation(_))
    ));
}

#[test]
fn unit_firewall_rejects_all_non_point_tags_across_all_entrypoints() {
    let bundle = sealed_bundle(ActorKind::ModelProcessAgent, "ProviderA", Some("ProviderB"));
    let base_score = score_for(ActorKind::ModelProcessAgent, UnitTag::ProductionPointUnit, 1_000, 0);
    let evidence = sha256_hex(b"escape");

    for forbidden in [
        UnitTag::ContributionProvenanceUnit,
        UnitTag::ResourceObservationUnit,
        UnitTag::FiduciarySettlementUnit,
        UnitTag::FiniteRecoveryShare,
    ] {
        let mut bad_score = base_score.clone();
        bad_score.unit_tag = forbidden;
        assert!(matches!(
            open_escrow(&bad_score, &bundle, ComplexityTier::TierMStandard, T0),
            Err(GamError::UnitConflationViolation(_))
        ));

        let mut rec = open_escrow(&base_score, &bundle, ComplexityTier::TierMStandard, T0).unwrap();
        rec.unit_tag = forbidden;
        assert!(matches!(
            try_vest_escrow(&mut rec, T0 + SURVIVAL_TIMELOCK_SECS, 99),
            Err(GamError::UnitConflationViolation(_))
        ));
        assert!(matches!(
            apply_retroactive_regression_slash(&mut rec, &evidence),
            Err(GamError::UnitConflationViolation(_))
        ));
    }
}

#[test]
fn open_escrow_rejects_missing_same_provider_and_whitespace_breaker_tricks() {
    let score = score_for(ActorKind::ModelProcessAgent, UnitTag::ProductionPointUnit, 1_000, 0);
    let bad_cases: &[(&str, Option<&str>)] = &[
        ("ProviderA", None),
        ("ProviderA", Some("")),
        ("ProviderA", Some("   \t  ")),
        ("ProviderA", Some("ProviderA")),
        ("ProviderA", Some("providera")),
        ("ProviderA", Some("  PROVIDERa \n")),
    ];
    for (producer, breaker) in bad_cases {
        let bundle = sealed_bundle(ActorKind::ModelProcessAgent, producer, *breaker);
        assert!(
            matches!(
                open_escrow(&score, &bundle, ComplexityTier::TierLHero, T0),
                Err(GamError::Invariant(_))
            ),
            "expected rejection for producer={producer:?}, breaker={breaker:?}"
        );
    }

    // Even with a dedicated breaker_receipt digest and empty seal, blank producer fails closed.
    let mut blank_producer =
        sealed_bundle(ActorKind::ModelProcessAgent, "ProviderA", Some("ProviderB"));
    blank_producer.provider_id = "  ".into();
    blank_producer.sealed_digest_sha256.clear();
    blank_producer
        .sub_proof_digests
        .insert(BREAKER_RECEIPT_SUB_PROOF_KEY.into(), sha256_hex(b"receipt"));
    assert!(matches!(
        open_escrow(&score, &blank_producer, ComplexityTier::TierLHero, T0),
        Err(GamError::Invariant(_))
    ));
}

#[test]
fn open_escrow_rejects_actor_spoof_unverified_tampered_seal_and_forged_split() {
    let model_bundle = sealed_bundle(ActorKind::ModelProcessAgent, "ProviderA", Some("ProviderB"));
    let human_score = score_for(ActorKind::NaturalPerson, UnitTag::ProductionPointUnit, 1_000, 0);
    assert!(matches!(
        open_escrow(&human_score, &model_bundle, ComplexityTier::TierSMicro, T0),
        Err(GamError::Invariant(_))
    ));

    let mut model_score =
        score_for(ActorKind::ModelProcessAgent, UnitTag::ProductionPointUnit, 1_000, 0);

    let mut unverified = sealed_bundle(ActorKind::ModelProcessAgent, "ProviderA", Some("ProviderB"));
    unverified.verified = false;
    seal_bundle(&mut unverified).unwrap();
    assert!(matches!(
        open_escrow(&model_score, &unverified, ComplexityTier::TierSMicro, T0),
        Err(GamError::Invariant(_))
    ));

    let mut tampered = model_bundle.clone();
    tampered.breaker_provider_id = Some("ProviderC".into());
    assert!(matches!(
        open_escrow(&model_score, &tampered, ComplexityTier::TierSMicro, T0),
        Err(GamError::InvalidDigest(_))
    ));

    let mut unsealed = model_bundle.clone();
    unsealed.sealed_digest_sha256.clear();
    assert!(matches!(
        open_escrow(&model_score, &unsealed, ComplexityTier::TierSMicro, T0),
        Err(GamError::InvalidDigest(_))
    ));

    // Dedicated breaker_receipt sub_proof digest is preferred when valid.
    let dedicated_digest = sha256_hex(b"dedicated-breaker-receipt");
    let mut with_dedicated = model_bundle.clone();
    with_dedicated
        .sub_proof_digests
        .insert(BREAKER_RECEIPT_SUB_PROOF_KEY.into(), dedicated_digest.clone());
    seal_bundle(&mut with_dedicated).unwrap();
    let rec = open_escrow(&model_score, &with_dedicated, ComplexityTier::TierSMicro, T0).unwrap();
    assert_eq!(rec.breaker_receipt_sha256.as_deref(), Some(dedicated_digest.as_str()));

    // Forged immediate/escrowed split with valid total is normalized back to exact 40/60.
    model_score.immediate_pts = 999;
    model_score.escrowed_pts = 1;
    let norm = open_escrow(&model_score, &model_bundle, ComplexityTier::TierSMicro, T0).unwrap();
    assert_eq!(norm.immediate_pts, 400);
    assert_eq!(norm.escrowed_pts, 600);

    // Broken conservation (sum != net) fails closed.
    model_score.escrowed_pts = 2;
    assert!(matches!(
        open_escrow(&model_score, &model_bundle, ComplexityTier::TierSMicro, T0),
        Err(GamError::Invariant(_))
    ));

    // Mismatched slash_summary actor fails closed.
    let mut bad_summary =
        score_for(ActorKind::ModelProcessAgent, UnitTag::ProductionPointUnit, 1_000, 0);
    bad_summary.slash_summary.actor = ActorKind::NaturalPerson;
    assert!(matches!(
        open_escrow(&bad_summary, &model_bundle, ComplexityTier::TierSMicro, T0),
        Err(GamError::Invariant(_))
    ));
}

#[test]
fn dual_condition_vesting_fails_closed_until_both_timelock_and_events_clear() {
    let bundle = sealed_bundle(ActorKind::ModelProcessAgent, "ProviderA", Some("ProviderB"));
    let score = score_for(ActorKind::ModelProcessAgent, UnitTag::ProductionPointUnit, 1_550, 0);
    let mut rec = open_escrow(&score, &bundle, ComplexityTier::TierLHero, T0).unwrap();
    assert_eq!(rec.immediate_pts, 620);
    assert_eq!(rec.escrowed_pts, 930);
    assert_eq!(rec.required_survival_events, 25);

    // Backwards clock skew stays locked.
    assert_eq!(
        try_vest_escrow(&mut rec, T0 - 10, 50).unwrap(),
        EscrowStatus::LockedPendingSurvival
    );
    // Events met (25), time-lock unmet by 1 second -> stays locked.
    assert_eq!(
        try_vest_escrow(&mut rec, T0 + SURVIVAL_TIMELOCK_SECS - 1, 25).unwrap(),
        EscrowStatus::LockedPendingSurvival
    );
    assert_eq!(rec.observed_survival_events, 25);
    assert!(verify_escrow_receipt(&rec).is_ok());

    // Time-lock met, events unmet by 1 event (24 < 25) -> stays locked.
    assert_eq!(
        try_vest_escrow(&mut rec, T0 + SURVIVAL_TIMELOCK_SECS, 24).unwrap(),
        EscrowStatus::LockedPendingSurvival
    );
    assert_eq!(rec.observed_survival_events, 24);
    assert!(verify_escrow_receipt(&rec).is_ok());

    // Lowering required_survival_events without re-sealing is rejected as tampering.
    let saved_req = rec.required_survival_events;
    let saved_receipt = rec.receipt_sha256.clone();
    rec.required_survival_events = 0;
    assert!(matches!(
        try_vest_escrow(&mut rec, T0 + SURVIVAL_TIMELOCK_SECS, 24),
        Err(GamError::InvalidDigest(_))
    ));
    assert_eq!(rec.receipt_sha256, saved_receipt);
    assert_eq!(rec.status, EscrowStatus::LockedPendingSurvival);
    // Even if re-sealed below the tier floor, defense-in-depth enforces tier threshold.
    rec.receipt_sha256 = compute_escrow_receipt(&rec);
    assert_eq!(
        try_vest_escrow(&mut rec, T0 + SURVIVAL_TIMELOCK_SECS, 24).unwrap(),
        EscrowStatus::LockedPendingSurvival
    );
    rec.required_survival_events = saved_req;
    rec.receipt_sha256 = compute_escrow_receipt(&rec);

    // Both conditions met AND no regression -> VestedReleased.
    assert_eq!(
        try_vest_escrow(&mut rec, T0 + SURVIVAL_TIMELOCK_SECS, 25).unwrap(),
        EscrowStatus::VestedReleased
    );
    assert!(verify_escrow_receipt(&rec).is_ok());

    // Idempotent repeat vest call.
    assert_eq!(
        try_vest_escrow(&mut rec, T0 + SURVIVAL_TIMELOCK_SECS + 100, 30).unwrap(),
        EscrowStatus::VestedReleased
    );
}

#[test]
fn try_vest_rejects_regression_flag_and_invalidated_breaker() {
    let bundle = sealed_bundle(ActorKind::ModelProcessAgent, "ProviderA", Some("ProviderB"));
    let score = score_for(ActorKind::ModelProcessAgent, UnitTag::ProductionPointUnit, 1_000, 0);

    // Unsealed field mutations are rejected fail-closed before vesting logic runs.
    let mut regressed = open_escrow(&score, &bundle, ComplexityTier::TierSMicro, T0).unwrap();
    regressed.regression_escape_detected = true;
    assert!(matches!(
        try_vest_escrow(&mut regressed, T0 + SURVIVAL_TIMELOCK_SECS, 100),
        Err(GamError::InvalidDigest(_))
    ));
    assert_eq!(regressed.status, EscrowStatus::LockedPendingSurvival);
    // Even when re-sealed, regression_escape_detected keeps escrow locked.
    regressed.receipt_sha256 = compute_escrow_receipt(&regressed);
    assert_eq!(
        try_vest_escrow(&mut regressed, T0 + SURVIVAL_TIMELOCK_SECS, 100).unwrap(),
        EscrowStatus::LockedPendingSurvival
    );

    let mut same_breaker = open_escrow(&score, &bundle, ComplexityTier::TierSMicro, T0).unwrap();
    same_breaker.breaker_provider_id = Some("  providera ".into());
    assert!(matches!(
        try_vest_escrow(&mut same_breaker, T0 + SURVIVAL_TIMELOCK_SECS, 100),
        Err(GamError::InvalidDigest(_))
    ));
    assert_eq!(same_breaker.status, EscrowStatus::LockedPendingSurvival);
    same_breaker.receipt_sha256 = compute_escrow_receipt(&same_breaker);
    assert!(matches!(
        try_vest_escrow(&mut same_breaker, T0 + SURVIVAL_TIMELOCK_SECS, 100),
        Err(GamError::Invariant(_))
    ));
    assert_eq!(same_breaker.status, EscrowStatus::LockedPendingSurvival);

    let mut bad_receipt = open_escrow(&score, &bundle, ComplexityTier::TierSMicro, T0).unwrap();
    bad_receipt.breaker_receipt_sha256 = Some("NOT-HEX".into());
    assert!(matches!(
        try_vest_escrow(&mut bad_receipt, T0 + SURVIVAL_TIMELOCK_SECS, 100),
        Err(GamError::InvalidDigest(_))
    ));
    assert_eq!(bad_receipt.status, EscrowStatus::LockedPendingSurvival);
    bad_receipt.receipt_sha256 = compute_escrow_receipt(&bad_receipt);
    assert!(matches!(
        try_vest_escrow(&mut bad_receipt, T0 + SURVIVAL_TIMELOCK_SECS, 100),
        Err(GamError::InvalidDigest(_))
    ));
    assert_eq!(bad_receipt.status, EscrowStatus::LockedPendingSurvival);
}

#[test]
fn retroactive_regression_slash_forfeits_escrow_and_blocks_vest_or_double_slash() {
    let bundle = sealed_bundle(ActorKind::ModelProcessAgent, "ProviderA", Some("ProviderB"));
    let score = score_for(ActorKind::ModelProcessAgent, UnitTag::ProductionPointUnit, 1_550, 0);
    let mut rec = open_escrow(&score, &bundle, ComplexityTier::TierMStandard, T0).unwrap();
    let receipt_before = rec.receipt_sha256.clone();

    // Invalid evidence digest fails closed without mutating record.
    assert!(matches!(
        apply_retroactive_regression_slash(&mut rec, "BAD-DIGEST"),
        Err(GamError::InvalidDigest(_))
    ));
    assert_eq!(rec.status, EscrowStatus::LockedPendingSurvival);
    assert_eq!(rec.escrowed_pts, 930);
    assert_eq!(rec.receipt_sha256, receipt_before);

    let evidence = sha256_hex(b"repro-regression-proof");
    let forfeited = apply_retroactive_regression_slash(&mut rec, &evidence).unwrap();
    assert_eq!(forfeited, 930);
    assert_eq!(rec.escrowed_pts, 0);
    assert_eq!(rec.immediate_pts, 620);
    assert!(rec.regression_escape_detected);
    assert_eq!(rec.status, EscrowStatus::SlashedRetroactive);
    assert_ne!(rec.receipt_sha256, receipt_before);
    assert!(verify_escrow_receipt(&rec).is_ok());

    // Subsequent vest attempts keep SlashedRetroactive status.
    assert_eq!(
        try_vest_escrow(&mut rec, T0 + SURVIVAL_TIMELOCK_SECS + 10_000, 999).unwrap(),
        EscrowStatus::SlashedRetroactive
    );
    // Double slash fails closed.
    assert!(matches!(
        apply_retroactive_regression_slash(&mut rec, &evidence),
        Err(GamError::Invariant(_))
    ));

    // Settled VestedReleased record refuses retroactive mutation.
    let mut vested = open_escrow(&score, &bundle, ComplexityTier::TierSMicro, T0).unwrap();
    assert_eq!(
        try_vest_escrow(&mut vested, T0 + SURVIVAL_TIMELOCK_SECS, 10).unwrap(),
        EscrowStatus::VestedReleased
    );
    assert!(matches!(
        apply_retroactive_regression_slash(&mut vested, &evidence),
        Err(GamError::Invariant(_))
    ));
}

#[test]
fn receipt_digest_is_deterministic_tamper_evident_and_overflow_safe() {
    let bundle = sealed_bundle(ActorKind::ModelProcessAgent, "ProviderA", Some("ProviderB"));
    let score = compute_core_score(&ScoreInput {
        actor: ActorKind::ModelProcessAgent,
        unit_tag: UnitTag::ProductionPointUnit,
        base_points: u128::MAX,
        quality_mult_bps: BPS_ONE,
        capability_grade_cap_bps: None,
        efficiency_ratio_bps: BPS_ONE,
        capped_bonus_pts: 0,
        slash_events: Vec::<SlashEvent>::new(),
    })
    .unwrap();

    let rec1 = open_escrow(&score, &bundle, ComplexityTier::TierXLChronicle, T0).unwrap();
    let rec2 = open_escrow(&score, &bundle, ComplexityTier::TierXLChronicle, T0).unwrap();
    assert_eq!(rec1, rec2);
    assert_eq!(rec1.immediate_pts + rec1.escrowed_pts, u128::MAX);
    assert!(is_valid_sha256_hex(&rec1.receipt_sha256));
    assert!(verify_escrow_receipt(&rec1).is_ok());

    let roundtripped: EscrowLedgerRecord =
        serde_json::from_str(&serde_json::to_string(&rec1).unwrap()).unwrap();
    assert!(verify_escrow_receipt(&roundtripped).is_ok());

    let mut tampered = rec1.clone();
    tampered.escrowed_pts -= 1;
    assert!(matches!(
        verify_escrow_receipt(&tampered),
        Err(GamError::InvalidDigest(_))
    ));

    let mut upper_hex = rec1.clone();
    upper_hex.receipt_sha256 = upper_hex.receipt_sha256.to_ascii_uppercase();
    assert!(matches!(
        verify_escrow_receipt(&upper_hex),
        Err(GamError::InvalidDigest(_))
    ));

    // Different bundle_id/objective_id split produces distinct escrow_id and receipt.
    let mut b_split1 = bundle.clone();
    b_split1.bundle_id = "ab".into();
    b_split1.objective_id = "c".into();
    seal_bundle(&mut b_split1).unwrap();
    let mut b_split2 = bundle;
    b_split2.bundle_id = "a".into();
    b_split2.objective_id = "bc".into();
    seal_bundle(&mut b_split2).unwrap();
    let r1 = open_escrow(&score, &b_split1, ComplexityTier::TierSMicro, T0).unwrap();
    let r2 = open_escrow(&score, &b_split2, ComplexityTier::TierSMicro, T0).unwrap();
    assert_ne!(r1.escrow_id, r2.escrow_id);
    assert_ne!(r1.receipt_sha256, r2.receipt_sha256);
}
