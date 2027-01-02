// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Regression tests for `GAM-AUD-W5` findings (`W5-LG-01`, `W5-LG-02`, `W5-LG-06`).

use super::helpers::compute_net_yield_per_10k_tokens;
use super::*;
use crate::types::{sha256_hex, BPS_ONE};

fn digest(tag: &str) -> String {
    sha256_hex(tag.as_bytes())
}

fn indices_with_first_pass(first_pass_bps: u64) -> LeagueIndices {
    LeagueIndices {
        first_pass_accuracy_bps: first_pass_bps,
        spec_adherence_bps: 9_000,
        optimisation_efficiency_bps: 9_000,
        verification_survival_bps: 9_000,
        remediation_economy_bps: 9_000,
        provenance_integrity_bps: 9_000,
        capability_mastery_bps: 9_000,
    }
}

fn make_entry(
    attempt_id: &str,
    model_id: &str,
    weights_tag: &str,
    domain: LeagueDomain,
    epoch_id: &str,
    indices: LeagueIndices,
    violations: Vec<SlashViolationClass>,
) -> LeagueEntry {
    LeagueEntry {
        attempt_id: attempt_id.into(),
        actor: ActorKind::ModelProcessAgent,
        model_id: model_id.into(),
        base_weights_digest: digest(weights_tag),
        prompt_sha256: digest(&format!("prompt-{attempt_id}")),
        domain,
        epoch_id: epoch_id.into(),
        is_substantive: true,
        indices,
        net_score_pts: 100,
        total_tokens: 10_000,
        energy: EnergyObservation::MeasuredMilliJoules(2_500),
        violations,
    }
}

fn make_epoch(id: &str, opened_at_unix_secs: u64) -> ToolchainEpoch {
    ToolchainEpoch {
        epoch_id: id.into(),
        synth_git_sha: "abc1234".into(),
        etalon_git_sha: "def5678".into(),
        policy_digest_sha256: digest(&format!("policy-{id}")),
        opened_at_unix_secs,
    }
}

#[test]
fn w5_lg_01_new_tasks_after_rescore_clear_sticky_flag_and_enforce_quarantine() {
    let mut league = ProvenanceLeague::new();
    let w = "weights-sticky-rescore";
    let d = LeagueDomain::GeometryHolo;

    // 10 strong tasks in epoch-1 so overall rolling average would dilute 5 bad tasks.
    for i in 1..=10 {
        league
            .record_league_entry(make_entry(
                &format!("ep1-{i}"),
                "m-sticky",
                w,
                d,
                "epoch-2027-01",
                indices_with_first_pass(9_200),
                vec![],
            ))
            .unwrap();
    }

    // Non-punitive rescore lowers historical standing without quarantining.
    league
        .rescore_for_epoch(
            make_epoch("epoch-2027-02", 1_800_000_000),
            &[EpochRescoreUpdate {
                base_weights_digest: digest(w),
                domain: d,
                recalibrated_indices: indices_with_first_pass(4_200),
                newly_detected_defect_ids: vec!["defect-rescore-1".into()],
            }],
        )
        .unwrap();
    let rescored = league.standing(&digest(w), d).unwrap();
    assert!(rescored.non_punitive_rescore_active);
    assert!(rescored.needs_toolchain_refresh);
    assert!(!rescored.quarantine_locked);
    assert_ne!(rescored.routing_tier, RoutingTier::Quarantined);

    // First brand-new substantive task clears non_punitive_rescore_active while keeping refresh flag.
    let after_one = league
        .record_league_entry(make_entry(
            "ep2-1",
            "m-sticky",
            w,
            d,
            "epoch-2027-02",
            indices_with_first_pass(0),
            vec![],
        ))
        .unwrap();
    assert!(!after_one.non_punitive_rescore_active);
    assert!(after_one.needs_toolchain_refresh);
    assert!(!after_one.quarantine_locked);

    // 4 more 0-bps substantive tasks in epoch-2 trigger Quarantine immediately (even with 10 old 9200-bps tasks).
    for i in 2..=5 {
        league
            .record_league_entry(make_entry(
                &format!("ep2-{i}"),
                "m-sticky",
                w,
                d,
                "epoch-2027-02",
                indices_with_first_pass(0),
                vec![],
            ))
            .unwrap();
    }
    let locked = league.standing(&digest(w), d).unwrap();
    assert!(!locked.non_punitive_rescore_active);
    assert!(locked.quarantine_locked);
    assert_eq!(locked.routing_tier, RoutingTier::Quarantined);
}

#[test]
fn w5_lg_02_rejects_epoch_overwrite_rollback_and_hopping_preserving_strikes() {
    let mut league = ProvenanceLeague::new();
    let w = "weights-epoch-hop";
    let d = LeagueDomain::CodebaseKernel;

    // 4 failing tasks + 2 severe strikes in epoch-1.
    for i in 1..=4 {
        let violations = if i <= 2 {
            vec![SlashViolationClass::ShaderBypass]
        } else {
            vec![]
        };
        league
            .record_league_entry(make_entry(
                &format!("ep1-{i}"),
                "m-hop",
                w,
                d,
                "epoch-2027-01",
                indices_with_first_pass(1_000),
                violations,
            ))
            .unwrap();
    }
    assert_eq!(league.standing(&digest(w), d).unwrap().sample_count, 4);
    assert_eq!(
        league
            .standing(&digest(w), d)
            .unwrap()
            .quarantine_strikes_in_window,
        2
    );

    // Unapproved epoch hop MUST be rejected without clearing rolling window or strikes.
    let err = league
        .record_league_entry(make_entry(
            "hop-1",
            "m-hop",
            w,
            d,
            "epoch-rogue-99",
            indices_with_first_pass(9_500),
            vec![],
        ))
        .unwrap_err();
    assert!(matches!(err, GamError::Invariant(_)));
    let after_hop = league.standing(&digest(w), d).unwrap();
    assert_eq!(after_hop.epoch_id, "epoch-2027-01");
    assert_eq!(after_hop.sample_count, 4);
    assert_eq!(after_hop.quarantine_strikes_in_window, 2);

    // Re-registering initial epoch-2027-01 via rescore_for_epoch MUST be rejected.
    let dup_init = league
        .rescore_for_epoch(
            make_epoch("epoch-2027-01", 1_800_000_000),
            &[EpochRescoreUpdate {
                base_weights_digest: digest(w),
                domain: d,
                recalibrated_indices: indices_with_first_pass(9_000),
                newly_detected_defect_ids: vec![],
            }],
        )
        .unwrap_err();
    assert!(matches!(dup_init, GamError::Invariant(_)));

    // Advance formally to epoch-2027-02 with a defect ticket.
    league
        .rescore_for_epoch(
            make_epoch("epoch-2027-02", 1_800_000_100),
            &[EpochRescoreUpdate {
                base_weights_digest: digest(w),
                domain: d,
                recalibrated_indices: indices_with_first_pass(4_000),
                newly_detected_defect_ids: vec!["defect-2".into()],
            }],
        )
        .unwrap();

    // Overwriting existing epoch-2027-02 (even with different SHA/metadata) MUST be rejected.
    let mut conflicting = make_epoch("epoch-2027-02", 1_800_000_200);
    conflicting.synth_git_sha = "deadbeef".into();
    assert!(matches!(
        league.rescore_for_epoch(conflicting, &[]),
        Err(GamError::Invariant(_))
    ));

    // Timestamp rollback in a new epoch MUST be rejected.
    assert!(matches!(
        league.rescore_for_epoch(make_epoch("epoch-2027-03", 1_799_999_999), &[]),
        Err(GamError::Invariant(_))
    ));

    // Entry rollback to epoch-2027-01 MUST be rejected and preserve refresh flag + strikes.
    let rollback = league
        .record_league_entry(make_entry(
            "rb-1",
            "m-hop",
            w,
            d,
            "epoch-2027-01",
            indices_with_first_pass(9_500),
            vec![],
        ))
        .unwrap_err();
    assert!(matches!(rollback, GamError::Invariant(_)));
    let kept = league.standing(&digest(w), d).unwrap();
    assert_eq!(kept.epoch_id, "epoch-2027-02");
    assert_eq!(kept.sample_count, 4);
    assert_eq!(kept.quarantine_strikes_in_window, 2);
    assert!(kept.needs_toolchain_refresh);

    // Approved empty-batch epoch advance keeps prior rolling window, strikes, and refresh flag.
    league
        .rescore_for_epoch(make_epoch("epoch-2027-03", 1_800_000_200), &[])
        .unwrap();
    // Overwriting historical epoch-2027-02 is still rejected after epoch-2027-03 opens.
    assert!(matches!(
        league.rescore_for_epoch(make_epoch("epoch-2027-02", 1_800_000_300), &[]),
        Err(GamError::Invariant(_))
    ));
    let after_ep3 = league
        .record_league_entry(make_entry(
            "ep3-5",
            "m-hop",
            w,
            d,
            "epoch-2027-03",
            indices_with_first_pass(1_000),
            vec![SlashViolationClass::EvidenceNeglect],
        ))
        .unwrap();
    assert_eq!(after_ep3.sample_count, 5);
    assert_eq!(after_ep3.quarantine_strikes_in_window, 3);
    assert!(after_ep3.needs_toolchain_refresh);
    assert!(after_ep3.quarantine_locked);
    assert_eq!(after_ep3.routing_tier, RoutingTier::Quarantined);
}

#[test]
fn w5_lg_02_unapproved_epoch_does_not_create_phantom_record() {
    let mut league = ProvenanceLeague::new();
    league
        .record_league_entry(make_entry(
            "a1",
            "m-a",
            "weights-a",
            LeagueDomain::GeometryHolo,
            "epoch-2027-01",
            indices_with_first_pass(9_000),
            vec![],
        ))
        .unwrap();
    let err = league
        .record_league_entry(make_entry(
            "b1",
            "m-b",
            "weights-b",
            LeagueDomain::GeometryHolo,
            "epoch-unapproved",
            indices_with_first_pass(9_000),
            vec![],
        ))
        .unwrap_err();
    assert!(matches!(err, GamError::Invariant(_)));
    assert!(league
        .standing(&digest("weights-b"), LeagueDomain::GeometryHolo)
        .is_none());
}

#[test]
fn w5_lg_06_net_yield_per_10k_tokens_exact_near_u128_max() {
    assert_eq!(
        compute_net_yield_per_10k_tokens(u128::MAX - 1, u128::MAX),
        BPS_ONE as u128
    );
    assert_eq!(
        compute_net_yield_per_10k_tokens(u128::MAX, u128::MAX),
        BPS_ONE as u128
    );
    assert_eq!(
        compute_net_yield_per_10k_tokens(u128::MAX - 1, u128::MAX - 1),
        BPS_ONE as u128
    );
    assert_eq!(
        compute_net_yield_per_10k_tokens((u128::MAX - 1) / 2, u128::MAX - 1),
        (BPS_ONE as u128) / 2
    );
    assert_eq!(compute_net_yield_per_10k_tokens(u128::MAX, 1), u128::MAX);
    assert_eq!(compute_net_yield_per_10k_tokens(0, 0), 0);
}
