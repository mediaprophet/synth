// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Regression tests for `GAM-AUD-W4` High defects (`W4-ESC-01`, `W4-ESC-02`, `W4-ESC-03`).

use std::collections::BTreeMap;

use super::helpers::compute_escrow_receipt;
use super::*;
use crate::proof_bundle::{seal_bundle, PROLOG_SENTINEL_BUDGET_BYTES};
use crate::scoring::{compute_core_score, ScoreInput};
use crate::types::{sha256_hex, BPS_ONE};

const T0: u64 = 1_750_000_000;

fn valid_sealed_bundle(producer: &str, breaker: Option<&str>) -> DeterministicProofBundle {
    let mut bundle = DeterministicProofBundle {
        bundle_id: "bundle-reg-01".into(),
        objective_id: "obj-reg-hero".into(),
        artifact_sha256: sha256_hex(b"artifact-reg-v2"),
        producer_actor: ActorKind::ModelProcessAgent,
        provider_id: producer.into(),
        breaker_provider_id: breaker.map(str::to_owned),
        claimed_complete: true,
        verified: true,
        holo_v2_section_present: true,
        raymarch_max_steps: Some(18),
        ring_budget_utilization_bps: Some(5_000),
        software_rasterizer_fallback: false,
        cpu_skinning_fallback: false,
        sentinel_peak_bytes: Some(10 * 1024 * 1024),
        sentinel_budget_bytes: PROLOG_SENTINEL_BUDGET_BYTES,
        zero_js_eval: true,
        sealed_digest_sha256: String::new(),
        sub_proof_digests: BTreeMap::new(),
    };
    seal_bundle(&mut bundle).expect("seal bundle");
    bundle
}

fn agent_score(base_points: u128) -> ScoreBreakdown {
    compute_core_score(&ScoreInput {
        actor: ActorKind::ModelProcessAgent,
        unit_tag: UnitTag::ProductionPointUnit,
        base_points,
        quality_mult_bps: BPS_ONE,
        capability_grade_cap_bps: None,
        efficiency_ratio_bps: BPS_ONE,
        capped_bonus_pts: 0,
        slash_events: Vec::new(),
    })
    .expect("score")
}

fn distinct_identities() -> (BreakerIdentity, BreakerIdentity) {
    (
        BreakerIdentity {
            provider_id: "ProviderA".into(),
            model_family: Some("family-alpha".into()),
            base_weights_digest: Some(sha256_hex(b"weights-alpha")),
            agent_id: Some("agent-builder-1".into()),
        },
        BreakerIdentity {
            provider_id: "ProviderB".into(),
            model_family: Some("family-beta".into()),
            base_weights_digest: Some(sha256_hex(b"weights-beta")),
            agent_id: Some("agent-breaker-1".into()),
        },
    )
}

#[test]
fn unsealed_bundle_with_breaker_sub_proof_rejected() {
    let score = agent_score(1_000);
    let mut bundle = valid_sealed_bundle("ProviderA", Some("ProviderB"));
    bundle
        .sub_proof_digests
        .insert(BREAKER_RECEIPT_SUB_PROOF_KEY.into(), sha256_hex(b"forged-breaker"));
    // Unsealed bundle with valid 64-hex breaker_receipt sub-proof must fail closed.
    bundle.sealed_digest_sha256.clear();
    assert!(matches!(
        open_escrow(&score, &bundle, ComplexityTier::TierLHero, T0),
        Err(GamError::InvalidDigest(_))
    ));

    let (p_id, b_id) = distinct_identities();
    assert!(matches!(
        open_escrow_with_identities(&score, &bundle, ComplexityTier::TierLHero, T0, &p_id, &b_id),
        Err(GamError::InvalidDigest(_))
    ));

    // Corrupt/tampered seal with breaker_receipt sub-proof also fails closed.
    seal_bundle(&mut bundle).unwrap();
    bundle.verified = true;
    bundle.provider_id = "ProviderA-Tampered".into();
    assert!(matches!(
        open_escrow(&score, &bundle, ComplexityTier::TierLHero, T0),
        Err(GamError::InvalidDigest(_))
    ));

    // Restoring and properly sealing admits the bundle and binds the sub-proof digest.
    bundle.provider_id = "ProviderA".into();
    seal_bundle(&mut bundle).unwrap();
    let rec = open_escrow(&score, &bundle, ComplexityTier::TierLHero, T0).unwrap();
    assert_eq!(
        rec.breaker_receipt_sha256.as_deref(),
        Some(sha256_hex(b"forged-breaker").as_str())
    );
}

#[test]
fn tampered_escrow_record_rejected_before_vest_or_slash() {
    let score = agent_score(1_550);
    let bundle = valid_sealed_bundle("ProviderA", Some("ProviderB"));
    let (p_id, b_id) = distinct_identities();
    let base =
        open_escrow_with_identities(&score, &bundle, ComplexityTier::TierLHero, T0, &p_id, &b_id)
            .unwrap();
    let evidence = sha256_hex(b"escape-proof");

    // 1. Backdating locked_at_unix_secs cannot unlock early or launder receipt_sha256.
    let mut backdated = base.clone();
    let orig_receipt = backdated.receipt_sha256.clone();
    backdated.locked_at_unix_secs = T0 - SURVIVAL_TIMELOCK_SECS;
    assert!(matches!(
        try_vest_escrow(&mut backdated, T0, 50),
        Err(GamError::InvalidDigest(_))
    ));
    assert_eq!(backdated.status, EscrowStatus::LockedPendingSurvival);
    assert_eq!(backdated.receipt_sha256, orig_receipt);
    assert_eq!(backdated.observed_survival_events, 0);

    // 2. Flipping regression_escape_detected = false on a re-sealed regressed record fails.
    let mut regressed = base.clone();
    regressed.regression_escape_detected = true;
    regressed.receipt_sha256 = compute_escrow_receipt(&regressed);
    let regressed_receipt = regressed.receipt_sha256.clone();
    regressed.regression_escape_detected = false;
    assert!(matches!(
        try_vest_escrow(&mut regressed, T0 + SURVIVAL_TIMELOCK_SECS, 50),
        Err(GamError::InvalidDigest(_))
    ));
    assert_eq!(regressed.receipt_sha256, regressed_receipt);
    assert_eq!(regressed.status, EscrowStatus::LockedPendingSurvival);

    // 3. Inflating escrowed_pts before slash or vest fails without mutation.
    let mut inflated = base.clone();
    inflated.escrowed_pts = 9_999;
    assert!(matches!(
        try_vest_escrow(&mut inflated, T0 + SURVIVAL_TIMELOCK_SECS, 50),
        Err(GamError::InvalidDigest(_))
    ));
    assert!(matches!(
        apply_retroactive_regression_slash(&mut inflated, &evidence),
        Err(GamError::InvalidDigest(_))
    ));
    assert_eq!(inflated.escrowed_pts, 9_999);
    assert_eq!(inflated.status, EscrowStatus::LockedPendingSurvival);
    assert_eq!(inflated.receipt_sha256, orig_receipt);

    // 4. Tampering an already-vested record fails on early-return branch too.
    let mut vested = base.clone();
    assert_eq!(
        try_vest_escrow(&mut vested, T0 + SURVIVAL_TIMELOCK_SECS, 25).unwrap(),
        EscrowStatus::VestedReleased
    );
    vested.immediate_pts += 500;
    assert!(matches!(
        try_vest_escrow(&mut vested, T0 + SURVIVAL_TIMELOCK_SECS + 10, 26),
        Err(GamError::InvalidDigest(_))
    ));

    // 5. Tampering an already-slashed record fails on early-return branch too.
    let mut slashed = base.clone();
    assert_eq!(apply_retroactive_regression_slash(&mut slashed, &evidence).unwrap(), 930);
    slashed.immediate_pts += 500;
    assert!(matches!(
        try_vest_escrow(&mut slashed, T0 + SURVIVAL_TIMELOCK_SECS + 10, 26),
        Err(GamError::InvalidDigest(_))
    ));

    // 6. Tampering a NaturalPerson BypassedHumanDirect record fails try_vest_escrow.
    let mut human_bundle = valid_sealed_bundle("HumanAuthor", None);
    human_bundle.producer_actor = ActorKind::NaturalPerson;
    seal_bundle(&mut human_bundle).unwrap();
    let human_score = compute_core_score(&ScoreInput {
        actor: ActorKind::NaturalPerson,
        unit_tag: UnitTag::ProductionPointUnit,
        base_points: 1_000,
        quality_mult_bps: BPS_ONE,
        capability_grade_cap_bps: None,
        efficiency_ratio_bps: BPS_ONE,
        capped_bonus_pts: 0,
        slash_events: Vec::new(),
    })
    .unwrap();
    let mut human_rec =
        open_escrow(&human_score, &human_bundle, ComplexityTier::TierSMicro, T0).unwrap();
    human_rec.immediate_pts = 9_999;
    assert!(matches!(
        try_vest_escrow(&mut human_rec, T0, 0),
        Err(GamError::InvalidDigest(_))
    ));
}

#[test]
fn same_family_or_weights_breaker_rejected() {
    let score = agent_score(1_000);
    let bundle = valid_sealed_bundle("ProviderA", Some("ProviderB"));
    let (base_p, base_b) = distinct_identities();

    // Valid fully distinct identities succeed and bind into the receipt.
    let mut ok = open_escrow_with_identities(
        &score,
        &bundle,
        ComplexityTier::TierSMicro,
        T0,
        &base_p,
        &base_b,
    )
    .unwrap();
    assert!(verify_escrow_receipt(&ok).is_ok());
    assert_eq!(ok.producer_identity, Some(base_p.clone()));
    assert_eq!(ok.breaker_identity, Some(base_b.clone()));
    assert_eq!(
        try_vest_escrow(&mut ok, T0 + SURVIVAL_TIMELOCK_SECS, 10).unwrap(),
        EscrowStatus::VestedReleased
    );

    // Same model_family (case-insensitive trimmed) rejected despite distinct provider_id.
    let mut same_family = base_b.clone();
    same_family.model_family = Some("  FAMILY-ALPHA  ".into());
    assert!(matches!(
        open_escrow_with_identities(&score, &bundle, ComplexityTier::TierSMicro, T0, &base_p, &same_family),
        Err(GamError::Invariant(_))
    ));

    // Same base_weights_digest (case-insensitive trimmed) rejected despite distinct family.
    let mut same_weights = base_b.clone();
    same_weights.base_weights_digest = Some(format!(
        "  {} ",
        base_p.base_weights_digest.as_deref().unwrap().to_ascii_uppercase()
    ));
    assert!(matches!(
        open_escrow_with_identities(&score, &bundle, ComplexityTier::TierSMicro, T0, &base_p, &same_weights),
        Err(GamError::Invariant(_))
    ));

    // Same agent_id (case-insensitive trimmed) rejected despite distinct family and weights.
    let mut same_agent = base_b.clone();
    same_agent.agent_id = Some("  AGENT-BUILDER-1 ".into());
    assert!(matches!(
        open_escrow_with_identities(&score, &bundle, ComplexityTier::TierSMicro, T0, &base_p, &same_agent),
        Err(GamError::Invariant(_))
    ));

    // Asymmetric omission (supplied only on one side) and whitespace-only values rejected.
    let mut omitted_family = base_b.clone();
    omitted_family.model_family = None;
    assert!(matches!(
        open_escrow_with_identities(&score, &bundle, ComplexityTier::TierSMicro, T0, &base_p, &omitted_family),
        Err(GamError::Invariant(_))
    ));
    let mut blank_weights = base_b.clone();
    blank_weights.base_weights_digest = Some("   ".into());
    assert!(matches!(
        open_escrow_with_identities(&score, &bundle, ComplexityTier::TierSMicro, T0, &base_p, &blank_weights),
        Err(GamError::Invariant(_))
    ));

    // Mismatched provider_id vs sealed bundle rejected.
    let mut mismatched_p = base_p.clone();
    mismatched_p.provider_id = "ProviderZ".into();
    assert!(matches!(
        open_escrow_with_identities(&score, &bundle, ComplexityTier::TierSMicro, T0, &mismatched_p, &base_b),
        Err(GamError::Invariant(_))
    ));

    // Backward-compatible open_escrow also rejects same provider_id (case-insensitive trimmed).
    let same_prov_bundle = valid_sealed_bundle("ProviderA", Some("  providera  "));
    assert!(matches!(
        open_escrow(&score, &same_prov_bundle, ComplexityTier::TierSMicro, T0),
        Err(GamError::Invariant(_))
    ));

    // Re-sealed record with colluding stored identity still rejected in try_vest_escrow.
    let mut colluding_rec = open_escrow_with_identities(
        &score,
        &bundle,
        ComplexityTier::TierSMicro,
        T0,
        &base_p,
        &base_b,
    )
    .unwrap();
    colluding_rec.breaker_identity = Some(same_family);
    colluding_rec.receipt_sha256 = compute_escrow_receipt(&colluding_rec);
    assert!(matches!(
        try_vest_escrow(&mut colluding_rec, T0 + SURVIVAL_TIMELOCK_SECS, 10),
        Err(GamError::Invariant(_))
    ));
    assert_eq!(colluding_rec.status, EscrowStatus::LockedPendingSurvival);
}
