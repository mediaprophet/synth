// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Unit and adversarial tests for Doc 12 board-game arena mechanics.

use super::*;
use crate::types::{sha256_hex, ActorKind, GamError, SlashViolationClass, BPS_ONE};

fn digest(label: &[u8]) -> String {
    sha256_hex(label)
}

fn mk_bid(actor: ActorKind, bid_tokens: u128, confidence_bps: u64) -> SealedBidOffer {
    SealedBidOffer {
        bid_id: "bid-1".into(),
        bidder_actor: actor,
        bidder_id: "agent-a".into(),
        bid_estimated_tokens: bid_tokens,
        bid_estimated_seconds: 120,
        bid_confidence_bps: confidence_bps,
    }
}

fn mk_participant(
    id: &str,
    actor: ActorKind,
    family: &str,
    provider: &str,
    weights_tag: &[u8],
    rating_pts: u64,
    rd_pts: u64,
) -> GlickoParticipant {
    GlickoParticipant {
        agent_id: id.into(),
        actor,
        model_family: family.into(),
        provider_id: provider.into(),
        base_weights_digest: digest(weights_tag),
        rating: GlickoRating {
            rating_pts,
            rd_pts,
            volatility_bps: GLICKO_DEFAULT_VOLATILITY_BPS,
            zero_egress_verified: false,
        },
    }
}

#[test]
fn sealed_bid_enforces_strict_bounds_and_rejects_sandbagging() {
    let par = 1_000;
    // Exact lower bound (0.1x = 100) and upper bound (2x = 2000) succeed.
    let low = evaluate_sealed_bid(
        &mk_bid(ActorKind::ModelProcessAgent, 100, 8_000),
        par,
        100,
        true,
        false,
        SealedBidOutcome::Verified,
    )
    .unwrap();
    assert_eq!(low.min_allowed_tokens, 100);
    assert_eq!(low.max_allowed_tokens, 2_000);
    assert_eq!(low.token_accuracy_bps, BPS_ONE);
    assert_eq!(low.brier_accuracy_bps, 9_600);
    assert_eq!(low.calibration_score_bps, 9_800);
    assert!(low.violation_class.is_none());

    let high = evaluate_sealed_bid(
        &mk_bid(ActorKind::ModelProcessAgent, 2_000, 10_000),
        par,
        2_000,
        true,
        false,
        SealedBidOutcome::Verified,
    )
    .unwrap();
    assert_eq!(high.calibration_score_bps, BPS_ONE);
    assert_eq!(high.circuit_breaker_tokens, 5_000);
    assert!(!high.circuit_breaker_tripped);

    // Impossible spam bids (< 0.1x or 0) and sandbagging bids (> 2x) fail closed.
    for bad_bid in [0u128, 1, 99, 2_001, 10_000_000] {
        assert!(matches!(
            evaluate_sealed_bid(
                &mk_bid(ActorKind::ModelProcessAgent, bad_bid, 5_000),
                par,
                bad_bid,
                true,
                false,
                SealedBidOutcome::Verified,
            ),
            Err(GamError::Invariant(_))
        ));
    }

    // Zero par fails closed; small par clamps min_allowed_tokens to 1.
    assert!(matches!(
        evaluate_sealed_bid(
            &mk_bid(ActorKind::ModelProcessAgent, 1, 5_000),
            0,
            1,
            true,
            false,
            SealedBidOutcome::Verified,
        ),
        Err(GamError::DivisionByZero)
    ));
    assert!(matches!(
        evaluate_sealed_bid(
            &mk_bid(ActorKind::ModelProcessAgent, 0, 5_000),
            5,
            1,
            true,
            false,
            SealedBidOutcome::Verified,
        ),
        Err(GamError::Invariant(_))
    ));
    let tiny = evaluate_sealed_bid(
        &mk_bid(ActorKind::ModelProcessAgent, 1, 5_000),
        5,
        1,
        true,
        false,
        SealedBidOutcome::Verified,
    )
    .unwrap();
    assert_eq!(tiny.min_allowed_tokens, 1);
    assert_eq!(tiny.max_allowed_tokens, 10);

    // Out-of-range confidence fails closed; par overflow fails closed.
    assert!(matches!(
        evaluate_sealed_bid(
            &mk_bid(ActorKind::ModelProcessAgent, 1_000, BPS_ONE + 1),
            par,
            1_000,
            true,
            false,
            SealedBidOutcome::Verified,
        ),
        Err(GamError::Invariant(_))
    ));
    assert!(matches!(
        evaluate_sealed_bid(
            &mk_bid(ActorKind::ModelProcessAgent, u128::MAX / 2, 5_000),
            u128::MAX,
            u128::MAX / 2,
            true,
            false,
            SealedBidOutcome::Verified,
        ),
        Err(GamError::Invariant(_))
    ));
}

#[test]
fn sealed_bid_rules_18a_18b_and_human_immunity() {
    let par = 1_000;
    let bid = mk_bid(ActorKind::ModelProcessAgent, 500, 9_000);

    // Exactly 2x (1000) does NOT trigger overrun violation.
    let exact_2x = evaluate_sealed_bid(&bid, par, 1_000, true, false, SealedBidOutcome::Verified)
        .unwrap();
    assert!(!exact_2x.overrun_detected);
    assert!(exact_2x.violation_class.is_none());
    assert_eq!(exact_2x.penalty_pts, 0);
    assert!(!exact_2x.escrow_forfeited);
    assert_eq!(exact_2x.token_accuracy_bps, 5_000);

    // Rule 18a: verified overrun (> 2x) -> Calibration (-40 pts, escrow forfeited).
    let r18a = evaluate_sealed_bid(&bid, par, 1_001, true, false, SealedBidOutcome::Verified)
        .unwrap();
    assert!(r18a.overrun_detected);
    assert_eq!(r18a.violation_class, Some(SlashViolationClass::Calibration));
    assert_eq!(r18a.rule, Some(CalibrationViolationRule::Rule18aVerifiedOverrun));
    assert_eq!(r18a.penalty_pts, CALIBRATION_RULE_18A_PENALTY_PTS);
    assert!(r18a.escrow_forfeited);
    assert!(!r18a.circuit_breaker_tripped);

    // Rule 18b: failed overrun (> 2x, circuit breaker tripped at > 2.5x = 1250) -> -75 pts.
    let r18b = evaluate_sealed_bid(&bid, par, 1_251, true, false, SealedBidOutcome::Failed)
        .unwrap();
    assert!(r18b.overrun_detected);
    assert!(r18b.circuit_breaker_tripped);
    assert_eq!(r18b.violation_class, Some(SlashViolationClass::Calibration));
    assert_eq!(r18b.rule, Some(CalibrationViolationRule::Rule18bFailedOverrun));
    assert_eq!(r18b.penalty_pts, CALIBRATION_RULE_18B_PENALTY_PTS);
    assert!(!r18b.escrow_forfeited);
    assert_eq!(r18b.brier_accuracy_bps, 1_900);

    // Steward-directed revision waives Rule 18a/18b.
    let waived = evaluate_sealed_bid(&bid, par, 2_000, true, true, SealedBidOutcome::Failed)
        .unwrap();
    assert!(waived.overrun_detected);
    assert!(waived.violation_class.is_none());
    assert_eq!(waived.penalty_pts, 0);

    // Incomplete draft (claimed_complete == false) emits no violation.
    let draft = evaluate_sealed_bid(&bid, par, 2_000, false, false, SealedBidOutcome::Failed)
        .unwrap();
    assert!(draft.violation_class.is_none());

    // NaturalPerson NEVER receives a Calibration violation or escrow forfeiture.
    let human_bid = mk_bid(ActorKind::NaturalPerson, 500, 10_000);
    let human = evaluate_sealed_bid(&human_bid, par, 5_000, true, false, SealedBidOutcome::Failed)
        .unwrap();
    assert!(human.overrun_detected);
    assert!(human.violation_class.is_none());
    assert!(human.rule.is_none());
    assert_eq!(human.penalty_pts, 0);
    assert!(!human.escrow_forfeited);
}

#[test]
fn sealed_bid_handles_huge_u128_values_without_overflow() {
    let huge_par = u128::MAX / 4;
    let huge_bid = mk_bid(ActorKind::ModelProcessAgent, huge_par, 5_000);
    let exact_double = evaluate_sealed_bid(
        &huge_bid,
        huge_par,
        huge_par * 2,
        true,
        false,
        SealedBidOutcome::Verified,
    )
    .unwrap();
    assert_eq!(exact_double.token_accuracy_bps, 5_000);
    assert!(!exact_double.overrun_detected);
    assert!(exact_double.circuit_breaker_tokens > huge_par * 2);

    // u128::MAX / 2 == huge_par * 2 + 1 because u128::MAX == 3 (mod 4).
    let over_by_one = evaluate_sealed_bid(
        &huge_bid,
        huge_par,
        u128::MAX / 2,
        true,
        false,
        SealedBidOutcome::Verified,
    )
    .unwrap();
    assert_eq!(over_by_one.token_accuracy_bps, 5_000);
    assert!(over_by_one.overrun_detected);
    assert_eq!(over_by_one.rule, Some(CalibrationViolationRule::Rule18aVerifiedOverrun));
}

#[test]
fn circuit_breaker_near_u128_max_never_overflows() {
    assert_eq!(circuit_breaker_tokens_for_bid(0), 0);
    assert_eq!(circuit_breaker_tokens_for_bid(1), 2);
    assert_eq!(circuit_breaker_tokens_for_bid(3), 8);

    let max_fifth = u128::MAX / 5;
    let exact_base_max_even = max_fifth * 2;
    let exact_base_max_odd = exact_base_max_even + 1;
    // Previously panicked in debug on `(base + 2) & 1` when base == u128::MAX.
    assert_eq!(circuit_breaker_tokens_for_bid(exact_base_max_even), u128::MAX);
    assert_eq!(circuit_breaker_tokens_for_bid(exact_base_max_odd), u128::MAX);
    assert_eq!(circuit_breaker_tokens_for_bid(exact_base_max_odd + 1), u128::MAX);
    assert_eq!(circuit_breaker_tokens_for_bid(u128::MAX - 1), u128::MAX);
    assert_eq!(circuit_breaker_tokens_for_bid(u128::MAX), u128::MAX);

    // Banker's rounding just below saturation:
    // (2*(max_fifth - 1) + 1) * 5 / 2 = u128::MAX - 2.5 -> u128::MAX - 3 (even).
    assert_eq!(
        circuit_breaker_tokens_for_bid((max_fifth - 1) * 2 + 1),
        u128::MAX - 3
    );
    // (2*(max_fifth - 2) + 1) * 5 / 2 = u128::MAX - 7.5 -> u128::MAX - 7 (even).
    assert_eq!(
        circuit_breaker_tokens_for_bid((max_fifth - 2) * 2 + 1),
        u128::MAX - 7
    );

    // Reachable through evaluate_sealed_bid (par = u128::MAX / 2, bid = exact_base_max_odd).
    let reachable_par = u128::MAX / 2;
    let bid = mk_bid(ActorKind::ModelProcessAgent, exact_base_max_odd, 5_000);
    let eval = evaluate_sealed_bid(
        &bid,
        reachable_par,
        exact_base_max_odd,
        true,
        false,
        SealedBidOutcome::Verified,
    )
    .unwrap();
    assert_eq!(eval.circuit_breaker_tokens, u128::MAX);
    assert!(!eval.circuit_breaker_tripped);
}

#[test]
fn weight_class_komi_requires_zero_egress_verification() {
    let raw = 8_000;
    // Verified local runs get tiered Komi handicaps.
    let edge = apply_weight_class_komi(raw, WeightClass::Edge4GiB, true);
    let desk = apply_weight_class_komi(raw, WeightClass::Desktop16GiB, true);
    let work = apply_weight_class_komi(raw, WeightClass::Workstation64GiB, true);
    let cloud = apply_weight_class_komi(raw, WeightClass::FrontierCluster, true);
    assert!(edge > desk && desk > work && work > cloud);
    assert_eq!(cloud, raw);

    // Cloud-proxy spoof claiming Edge4GiB without zero-egress receives ZERO handicap.
    assert_eq!(apply_weight_class_komi(raw, WeightClass::Edge4GiB, false), raw);
    assert_eq!(apply_weight_class_komi(raw, WeightClass::Desktop16GiB, false), raw);
    assert_eq!(apply_weight_class_komi(raw, WeightClass::Workstation64GiB, false), raw);
    // Clamps cleanly to BPS_ONE.
    assert_eq!(apply_weight_class_komi(9_900, WeightClass::Edge4GiB, true), BPS_ONE);
    assert_eq!(apply_weight_class_komi(15_000, WeightClass::FrontierCluster, false), BPS_ONE);
}

#[test]
fn glicko_math_symmetry_defaults_and_anti_poisoning_dampening() {
    let def = GlickoRating::default();
    assert_eq!(def.rating_pts, 1_500);
    assert_eq!(def.rd_pts, 350);
    assert_eq!(def.conservative_rating_pts(), 800);
    assert!(!def.is_top_standing_eligible());
    assert!(GlickoRating { rd_pts: 80, ..def.clone() }.is_top_standing_eligible());

    // Exact symmetry and accuracy checks on g(RD) and E(r_a | r_b, RD_b).
    assert_eq!(glicko_g_bps(30), 9_955);
    assert_eq!(glicko_g_bps(350), 6_691);
    assert_eq!(glicko_expected_score_bps(1_500, 1_500, 30), 5_000);
    assert_eq!(
        glicko_expected_score_bps(1_900, 1_500, 30)
            + glicko_expected_score_bps(1_500, 1_900, 30),
        BPS_ONE
    );
    let e_plus_400 = glicko_expected_score_bps(1_900, 1_500, 30);
    assert!((9_050..=9_120).contains(&e_plus_400));

    // Integer square root exact boundaries including u128::MAX.
    assert_eq!(glicko::isqrt_u128(0), 0);
    assert_eq!(glicko::isqrt_u128(1), 1);
    assert_eq!(glicko::isqrt_u128(2), 1);
    assert_eq!(glicko::isqrt_u128(16), 4);
    let root_max = glicko::isqrt_u128(u128::MAX);
    assert_eq!(root_max, u64::MAX as u128);

    // Anti-poisoning: established agent (RD=60) loses less against RD=350 poisoner than RD=60 peer.
    let est = mk_participant("est", ActorKind::ModelProcessAgent, "fam-a", "prov-a", b"wa", 1_600, 60);
    let peer = mk_participant("peer", ActorKind::ModelProcessAgent, "fam-b", "prov-b", b"wb", 1_600, 60);
    let poisoner = mk_participant("smurf", ActorKind::ModelProcessAgent, "fam-c", "prov-c", b"wc", 1_600, 350);

    let (vs_peer, _) = update_glicko_pair(&est, &peer, BoutOutcome::BWin, true).unwrap();
    let (vs_smurf, _) = update_glicko_pair(&est, &poisoner, BoutOutcome::BWin, true).unwrap();
    assert!(est.rating.rating_pts - vs_smurf.rating_pts < est.rating.rating_pts - vs_peer.rating_pts);
    assert!(vs_smurf.rd_pts >= GLICKO_MIN_RD_PTS && vs_smurf.rd_pts <= GLICKO_MAX_RD_PTS);
    assert!(vs_smurf.rd_pts >= vs_peer.rd_pts);

    // Equal-rated draw preserves ratings while tightening RD.
    let a = mk_participant("a", ActorKind::ModelProcessAgent, "fa", "pa", b"w1", 1_500, 200);
    let b = mk_participant("b", ActorKind::ModelProcessAgent, "fb", "pb", b"w2", 1_500, 200);
    let (na, nb) = update_glicko_pair(&a, &b, BoutOutcome::Draw, true).unwrap();
    assert_eq!(na.rating_pts, 1_500);
    assert_eq!(nb.rating_pts, 1_500);
    assert!(na.rd_pts < a.rating.rd_pts && nb.rd_pts < b.rating.rd_pts);

    // Self-play, same-provider, same-family, same-weights, self-selected & NaturalPerson all rejected.
    let cases = [
        (mk_participant("a", ActorKind::ModelProcessAgent, "fa", "pa", b"w1", 1_500, 100),
         mk_participant(" A ", ActorKind::ModelProcessAgent, "fb", "pb", b"w2", 1_500, 100), true),
        (mk_participant("a", ActorKind::ModelProcessAgent, "fa", "Prov-X", b"w1", 1_500, 100),
         mk_participant("b", ActorKind::ModelProcessAgent, "fb", " prov-x ", b"w2", 1_500, 100), true),
        (mk_participant("a", ActorKind::ModelProcessAgent, "Fam-X", "pa", b"w1", 1_500, 100),
         mk_participant("b", ActorKind::ModelProcessAgent, "fam-x", "pb", b"w2", 1_500, 100), true),
        (mk_participant("a", ActorKind::ModelProcessAgent, "fa", "pa", b"same", 1_500, 100),
         mk_participant("b", ActorKind::ModelProcessAgent, "fb", "pb", b"same", 1_500, 100), true),
        (mk_participant("a", ActorKind::ModelProcessAgent, "fa", "pa", b"w1", 1_500, 100),
         mk_participant("b", ActorKind::ModelProcessAgent, "fb", "pb", b"w2", 1_500, 100), false),
    ];
    for (p1, p2, assigned) in cases {
        assert!(matches!(
            update_glicko_pair(&p1, &p2, BoutOutcome::AWin, assigned),
            Err(GamError::Invariant(_))
        ));
    }
    let human = mk_participant("h", ActorKind::NaturalPerson, "human", "self", b"wh", 1_500, 100);
    assert!(matches!(
        update_glicko_pair(&human, &b, BoutOutcome::AWin, true),
        Err(GamError::HumanProtectionViolation(_))
    ));
    // Out-of-bounds RD rejected fail-closed.
    let bad_rd = mk_participant("x", ActorKind::ModelProcessAgent, "fx", "px", b"wx", 1_500, 29);
    assert!(matches!(
        update_glicko_pair(&bad_rd, &b, BoutOutcome::AWin, true),
        Err(GamError::Invariant(_))
    ));
}

#[test]
fn commit_reveal_roundtrip_and_fail_closed_attacks() {
    let nonce = "a1b2c3d4e5f60718";
    let payload = digest(b"artifact-v1");
    let commit = compute_commit_sha256(nonce, &payload).unwrap();
    let entry = CommitRevealEntry {
        round_id: "round-1".into(),
        actor: ActorKind::ModelProcessAgent,
        participant_id: "agent-a".into(),
        commit_sha256: commit.clone(),
        revealed_nonce_hex: Some(nonce.into()),
        revealed_payload_sha256: Some(payload.clone()),
    };
    verify_reveal(&entry).unwrap();

    // Tampered payload, empty nonce, missing nonce, uppercase nonce, and NaturalPerson rejected.
    let mut bad_payload = entry.clone();
    bad_payload.revealed_payload_sha256 = Some(digest(b"artifact-tampered"));
    assert!(matches!(verify_reveal(&bad_payload), Err(GamError::InvalidDigest(_))));

    let mut empty_nonce = entry.clone();
    empty_nonce.revealed_nonce_hex = Some(String::new());
    assert!(matches!(verify_reveal(&empty_nonce), Err(GamError::InvalidDigest(_))));

    let mut missing_nonce = entry.clone();
    missing_nonce.revealed_nonce_hex = None;
    assert!(matches!(verify_reveal(&missing_nonce), Err(GamError::InvalidDigest(_))));

    assert!(matches!(
        compute_commit_sha256("DEADBEEF", &payload),
        Err(GamError::InvalidDigest(_))
    ));
    assert!(matches!(
        compute_commit_sha256("01ab", "not-a-digest"),
        Err(GamError::InvalidDigest(_))
    ));

    let mut human = entry;
    human.actor = ActorKind::NaturalPerson;
    assert!(matches!(verify_reveal(&human), Err(GamError::HumanProtectionViolation(_))));
}
