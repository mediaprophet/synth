// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Unit and adversarial tests for all 9 award archetypes, tier/bundle/league
//! caps, `AwardPack` inheritance, and progressive ladder high-water-marks.

use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::types::{sha256_hex, ActorKind, AwardTier, GamError, ProductionStage, UnitTag, BPS_ONE};

pub(super) fn base_award(
    id: &str,
    archetype: AwardArchetype,
    tier: AwardTier,
    pts: u128,
) -> CustomAwardDefinition {
    CustomAwardDefinition {
        id: id.into(),
        title: format!("Award {id}"),
        description: "Verified craft recognition.".into(),
        archetype,
        recipient_kind: RecipientKind::Any,
        rarity_tier: tier,
        scope: AwardScope::ProjectWide,
        unit_tag: UnitTag::ProductionPointUnit,
        bonus_points: pts,
        repeatable: false,
        max_grants_per_recipient: None,
        revocable_on_regression: true,
        authored_by_did: "did:qi:project-steward".into(),
        ratified_policy_digest: None,
        ecosystem_steward_did: None,
        badge_media: Some("assets/badges/test.svg".into()),
        ladder_steps: Vec::new(),
        criteria: AwardCriteria {
            require_verified_proof_bundle: true,
            ..Default::default()
        },
    }
}

pub(super) fn base_ctx() -> AwardEvaluationContext {
    AwardEvaluationContext {
        recipient_id: "did:qi:builder-agent".into(),
        recipient_actor: ActorKind::ModelProcessAgent,
        unit_tag: UnitTag::ProductionPointUnit,
        proof_bundle_verified: true,
        proof_bundle_digest: sha256_hex(b"proof-bundle-v1"),
        timestamp_unix: 1_800_000_000,
        ..Default::default()
    }
}

#[test]
fn all_nine_archetypes_evaluate_and_map_curies() {
    let curies: BTreeSet<&str> = [
        AwardArchetype::MetricThreshold,
        AwardArchetype::BundleCompletion,
        AwardArchetype::ComparativeDelta,
        AwardArchetype::StreakConsistency,
        AwardArchetype::CrossStageCraft,
        AwardArchetype::ProgressiveLadder,
        AwardArchetype::RestorationStewardship,
        AwardArchetype::StewardCommendation,
        AwardArchetype::DiscoveryExploration,
    ]
    .into_iter()
    .map(AwardArchetype::curie)
    .collect();
    assert_eq!(curies.len(), 9);

    let mut ctx = base_ctx();
    ctx.metrics.insert("coherenceBps".into(), MetricValue::U64(9_500));
    ctx.metrics.insert("legacyHex".into(), MetricValue::Bool(false));
    ctx.completed_objectives_bps.insert("obj.a".into(), BPS_ONE);
    ctx.completed_objectives_bps.insert("obj.b".into(), BPS_ONE);
    ctx.baseline_deltas_bps.insert("perfGainBps".into(), 1_200);
    ctx.league_rank = Some(2);
    ctx.league_percentile_bps = Some(9_400);
    ctx.consecutive_clean_runs = 5;
    ctx.distinct_stages_passed.extend([
        ProductionStage::Discover,
        ProductionStage::Author,
        ProductionStage::Verify,
    ]);
    ctx.ladder_progress_count = 5;
    ctx.qualified_artifact_sha256 = Some(sha256_hex(b"holo-art"));
    ctx.restoration = Some(RestorationEvidence {
        before_sha256: sha256_hex(b"before-v1"),
        after_sha256: sha256_hex(b"after-v2"),
        before_sealed_unix: 100,
        campaign_start_unix: 200,
        before_author_id: "did:qi:original-author".into(),
        after_author_id: "did:qi:rescuer".into(),
        steward_debt_ticket_id: None,
    });

    // 1. MetricThreshold
    let mut a1 = base_award("a1", AwardArchetype::MetricThreshold, AwardTier::Gold, 100);
    a1.criteria.all_of = vec![
        MetricClause { metric: "coherenceBps".into(), op: CriteriaOp::Gte, value: MetricValue::U64(9_200) },
        MetricClause { metric: "legacyHex".into(), op: CriteriaOp::Eq, value: MetricValue::Bool(false) },
    ];
    a1.criteria.not_clauses = vec![
        MetricClause { metric: "legacyHex".into(), op: CriteriaOp::Eq, value: MetricValue::Bool(true) },
    ];
    assert!(evaluate_award_criteria(&a1, &ctx).unwrap());

    // 2. BundleCompletion
    let mut a2 = base_award("a2", AwardArchetype::BundleCompletion, AwardTier::Silver, 60);
    a2.criteria.required_objectives = vec!["obj.a".into(), "obj.b".into()];
    assert!(evaluate_award_criteria(&a2, &ctx).unwrap());
    ctx.completed_objectives_bps.insert("obj.b".into(), 9_999);
    assert!(!evaluate_award_criteria(&a2, &ctx).unwrap());
    ctx.completed_objectives_bps.insert("obj.b".into(), BPS_ONE);

    // 3. ComparativeDelta (rejects rank 0 and percentile > BPS_ONE)
    let mut a3 = base_award("a3", AwardArchetype::ComparativeDelta, AwardTier::Platinum, 120);
    a3.criteria.delta_vs_baseline = vec![DeltaClause { metric: "perfGainBps".into(), min_delta_bps: 1_000 }];
    a3.criteria.max_league_rank = Some(3);
    a3.criteria.min_league_percentile_bps = Some(9_000);
    assert!(evaluate_award_criteria(&a3, &ctx).unwrap());
    ctx.league_rank = Some(0);
    assert!(!evaluate_award_criteria(&a3, &ctx).unwrap());
    ctx.league_rank = Some(2);

    // 4. StreakConsistency (AI-only blocks NaturalPerson)
    let mut a4 = base_award("a4", AwardArchetype::StreakConsistency, AwardTier::Silver, 50);
    a4.recipient_kind = RecipientKind::ModelProcessAgent;
    a4.criteria.min_streak_len = 5;
    assert!(evaluate_award_criteria(&a4, &ctx).unwrap());
    let mut human_ctx = ctx.clone();
    human_ctx.recipient_actor = ActorKind::NaturalPerson;
    assert!(!evaluate_award_criteria(&a4, &human_ctx).unwrap());

    // 5. CrossStageCraft
    let mut a5 = base_award("a5", AwardArchetype::CrossStageCraft, AwardTier::Gold, 90);
    a5.criteria.stage_in = vec![ProductionStage::Discover, ProductionStage::Verify];
    a5.criteria.min_distinct_stages = 3;
    assert!(evaluate_award_criteria(&a5, &ctx).unwrap());

    // 6. ProgressiveLadder
    let mut a6 = base_award("a6", AwardArchetype::ProgressiveLadder, AwardTier::Platinum, 180);
    a6.ladder_steps = vec![
        LadderTierStep { tier: AwardTier::Bronze, target_count: 1, delta_bonus_points: 30, badge_media: None },
        LadderTierStep { tier: AwardTier::Silver, target_count: 5, delta_bonus_points: 40, badge_media: None },
        LadderTierStep { tier: AwardTier::Gold, target_count: 15, delta_bonus_points: 50, badge_media: None },
        LadderTierStep { tier: AwardTier::Platinum, target_count: 40, delta_bonus_points: 60, badge_media: None },
    ];
    assert!(evaluate_award_criteria(&a6, &ctx).unwrap());

    // 7. RestorationStewardship (anti-arsonist guard)
    let a7 = base_award("a7", AwardArchetype::RestorationStewardship, AwardTier::Gold, 90);
    assert!(evaluate_award_criteria(&a7, &ctx).unwrap());
    let mut self_arson = ctx.clone();
    self_arson.restoration.as_mut().unwrap().after_author_id = "DID:QI:ORIGINAL-AUTHOR".into();
    assert!(!evaluate_award_criteria(&a7, &self_arson).unwrap());
    let mut post_campaign = ctx.clone();
    post_campaign.restoration.as_mut().unwrap().before_sealed_unix = 250;
    assert!(!evaluate_award_criteria(&a7, &post_campaign).unwrap());
    post_campaign.restoration.as_mut().unwrap().steward_debt_ticket_id = Some("TICKET-42".into());
    assert!(evaluate_award_criteria(&a7, &post_campaign).unwrap());

    // 8. StewardCommendation rejected by automatic evaluator
    let mut a8 = base_award("a8", AwardArchetype::StewardCommendation, AwardTier::StewardOrCampaign, 200);
    a8.criteria.require_human_steward_signature = true;
    assert!(matches!(evaluate_award_criteria(&a8, &ctx), Err(GamError::Invariant(_))));

    // 9. DiscoveryExploration (<= 100 pts Zero-FOMO cap)
    let mut a9 = base_award("a9", AwardArchetype::DiscoveryExploration, AwardTier::Gold, 100);
    a9.criteria.reveal_criteria_opt_in = true;
    a9.criteria.at_least_k_of = Some(AtLeastKClauses {
        k: 1,
        clauses: vec![MetricClause { metric: "coherenceBps".into(), op: CriteriaOp::Gt, value: MetricValue::U64(9_000) }],
    });
    assert!(evaluate_award_criteria(&a9, &ctx).unwrap());
    let mut over_disc = a9;
    over_disc.bonus_points = 101;
    assert!(matches!(over_disc.validate(), Err(GamError::Invariant(_))));
}

#[test]
fn tier_caps_500_bundle_cap_and_50_pct_league_cap() {
    for (tier, cap) in [
        (AwardTier::Bronze, 40),
        (AwardTier::Silver, 75),
        (AwardTier::Gold, 120),
        (AwardTier::Platinum, 180),
        (AwardTier::StewardOrCampaign, 250),
    ] {
        assert!(base_award("ok", AwardArchetype::MetricThreshold, tier, cap).validate().is_ok());
        assert!(base_award("bad", AwardArchetype::MetricThreshold, tier, cap + 1).validate().is_err());
    }

    assert_eq!(clamp_award_bonus_pts(AwardTier::Bronze, AwardScope::MissionLocal, AwardArchetype::MetricThreshold, 99, None, 0, 0).unwrap(), 40);
    assert_eq!(clamp_award_bonus_pts(AwardTier::Platinum, AwardScope::ProjectWide, AwardArchetype::DiscoveryExploration, 180, None, 0, 0).unwrap(), 100);
    assert_eq!(league_bonus_cap_pts(3), 1);
    assert_eq!(league_bonus_cap_pts(7), 3);
    assert_eq!(league_bonus_cap_pts(101), 50);
    assert_eq!(league_bonus_cap_pts(103), 51);
    assert_eq!(league_bonus_cap_pts(u128::MAX), u128::MAX / 2);
    assert_eq!(clamp_award_bonus_pts(AwardTier::Bronze, AwardScope::EcosystemLeague, AwardArchetype::MetricThreshold, 4, Some(7), 0, 0).unwrap(), 3);
    assert_eq!(clamp_award_bonus_pts(AwardTier::Gold, AwardScope::EcosystemLeague, AwardArchetype::MetricThreshold, 120, Some(200), 0, 20).unwrap(), 80);
    assert!(matches!(
        clamp_award_bonus_pts(AwardTier::Gold, AwardScope::EcosystemLeague, AwardArchetype::MetricThreshold, 50, None, 0, 0),
        Err(GamError::MissingMandatoryMetric(_))
    ));
    assert!(!is_eligible_for_ecosystem_league(AwardScope::ProjectWide));
    assert!(is_eligible_for_ecosystem_league(AwardScope::EcosystemLeague));

    // Combined bundle cap <= 500 pts across 4 x 180-pt Platinum awards (180 + 180 + 140 + 0).
    let mut awards = Vec::new();
    for i in 0..4 {
        let mut a = base_award(&format!("plat-{i}"), AwardArchetype::MetricThreshold, AwardTier::Platinum, 180);
        a.criteria.all_of = vec![MetricClause { metric: "ok".into(), op: CriteriaOp::Eq, value: MetricValue::Bool(true) }];
        awards.push(a);
    }
    let mut ctx = base_ctx();
    ctx.metrics.insert("ok".into(), MetricValue::Bool(true));
    let grants = evaluate_bundle_awards(&awards, &ctx).unwrap();
    let awarded: Vec<u128> = grants.iter().map(|g| g.points_awarded).collect();
    assert_eq!(awarded, vec![180, 180, 140, 0]);
    assert_eq!(awarded.into_iter().sum::<u128>(), MAX_COMBINED_BUNDLE_AWARD_PTS);
}

#[test]
fn award_pack_inheritance_diamond_cycle_and_duplicate_policies() {
    let mut base = base_award("shared-1", AwardArchetype::MetricThreshold, AwardTier::Gold, 100);
    base.criteria.all_of = vec![MetricClause { metric: "m".into(), op: CriteriaOp::Eq, value: MetricValue::Bool(true) }];
    let mut extra = base_award("extra-1", AwardArchetype::MetricThreshold, AwardTier::Bronze, 30);
    extra.criteria.all_of = base.criteria.all_of.clone();

    let mut reg = BTreeMap::new();
    reg.insert("A".into(), AwardPack { pack_id: "A".into(), version: "1".into(), inherits_from: vec![], awards: vec![base.clone()] });
    reg.insert("B".into(), AwardPack { pack_id: "B".into(), version: "1".into(), inherits_from: vec!["A".into()], awards: vec![] });
    reg.insert("C".into(), AwardPack { pack_id: "C".into(), version: "1".into(), inherits_from: vec!["A".into()], awards: vec![extra] });
    reg.insert("D".into(), AwardPack { pack_id: "D".into(), version: "1".into(), inherits_from: vec!["B".into(), "C".into()], awards: vec![] });

    let resolved = resolve_award_pack("D", &reg, DuplicateIdPolicy::FailClosed).unwrap();
    assert_eq!(resolved.awards.len(), 2);
    assert_eq!(resolved.merge_order, vec!["A", "B", "C", "D"]);

    // Registry key mismatch fails closed.
    reg.insert("spoof".into(), AwardPack { pack_id: "real".into(), version: "1".into(), inherits_from: vec![], awards: vec![] });
    assert!(matches!(resolve_award_pack("spoof", &reg, DuplicateIdPolicy::FailClosed), Err(GamError::Invariant(_))));

    // Duplicate ID policies.
    let mut tighter = base.clone();
    tighter.bonus_points = 80;
    reg.insert("E".into(), AwardPack { pack_id: "E".into(), version: "1".into(), inherits_from: vec!["A".into()], awards: vec![tighter] });
    assert!(matches!(resolve_award_pack("E", &reg, DuplicateIdPolicy::FailClosed), Err(GamError::Invariant(_))));
    assert_eq!(resolve_award_pack("E", &reg, DuplicateIdPolicy::PreferChildBounded).unwrap().awards["shared-1"].bonus_points, 80);

    // Escalating bonus or weakening revocability rejected under PreferChildBounded.
    let mut escalated = base.clone();
    escalated.bonus_points = 120;
    reg.insert("F".into(), AwardPack { pack_id: "F".into(), version: "1".into(), inherits_from: vec!["A".into()], awards: vec![escalated] });
    assert!(matches!(resolve_award_pack("F", &reg, DuplicateIdPolicy::PreferChildBounded), Err(GamError::Invariant(_))));
    let mut weakened = base;
    weakened.revocable_on_regression = false;
    reg.insert("G".into(), AwardPack { pack_id: "G".into(), version: "1".into(), inherits_from: vec!["A".into()], awards: vec![weakened] });
    assert!(matches!(resolve_award_pack("G", &reg, DuplicateIdPolicy::PreferChildBounded), Err(GamError::Invariant(_))));

    // Cycle fails closed.
    reg.get_mut("A").unwrap().inherits_from = vec!["D".into()];
    assert!(matches!(resolve_award_pack("D", &reg, DuplicateIdPolicy::FailClosed), Err(GamError::CycleDetected(_))));
}

#[test]
fn progressive_ladder_high_water_mark_delta_only_and_revocation() {
    let art_sha = sha256_hex(b"ladder-artifact-v1");
    let mut ladder = base_award("holo-ladder", AwardArchetype::ProgressiveLadder, AwardTier::Platinum, 180);
    ladder.ladder_steps = vec![
        LadderTierStep { tier: AwardTier::Bronze, target_count: 1, delta_bonus_points: 30, badge_media: None },
        LadderTierStep { tier: AwardTier::Silver, target_count: 5, delta_bonus_points: 40, badge_media: None },
        LadderTierStep { tier: AwardTier::Gold, target_count: 15, delta_bonus_points: 50, badge_media: None },
        LadderTierStep { tier: AwardTier::Platinum, target_count: 40, delta_bonus_points: 60, badge_media: None },
    ];
    let mut state = LadderState::new("did:qi:builder-agent", "holo-ladder", &art_sha).unwrap();
    let mut ctx = base_ctx();
    ctx.qualified_artifact_sha256 = Some(art_sha);

    ctx.ladder_progress_count = 5;
    let g1 = evaluate_and_grant_award("g-1", &ladder, &ctx, Some(&mut state)).unwrap().unwrap();
    assert_eq!((g1.tier_granted, g1.points_awarded), (AwardTier::Silver, 70));
    assert_eq!(state.highest_tier_granted, Some(AwardTier::Silver));

    ctx.ladder_progress_count = 1;
    assert!(evaluate_and_grant_award("g-2", &ladder, &ctx, Some(&mut state)).unwrap().is_none());
    assert_eq!(state.highest_tier_granted, Some(AwardTier::Silver));

    ctx.ladder_progress_count = 15;
    let mut g3 = evaluate_and_grant_award("g-3", &ladder, &ctx, Some(&mut state)).unwrap().unwrap();
    assert_eq!((g3.tier_granted, g3.points_awarded, state.total_paid_pts), (AwardTier::Gold, 50, 120));

    let rev = revoke_award(
        &mut g3,
        "rev-1",
        RevocationKind::Regression,
        &sha256_hex(b"causal-nquin"),
        "LOD pop regression",
        "did:qi:steward",
        ActorKind::NaturalPerson,
        1_800_000_500,
    )
    .unwrap();
    assert_eq!(rev.points_clawed_back, 50);
    // Reject mismatched grant key on ladder revocation.
    assert!(matches!(apply_ladder_revocation(&mut state, &g1, &rev, AwardTier::Gold), Err(GamError::Invariant(_))));
    apply_ladder_revocation(&mut state, &g3, &rev, AwardTier::Gold).unwrap();
    assert_eq!(state.highest_tier_granted, Some(AwardTier::Silver));
}

#[test]
fn w3_awd_01_unverified_proof_bundle_rejected_fail_closed() {
    let mut a = base_award("auto-unverified", AwardArchetype::MetricThreshold, AwardTier::Platinum, 180);
    a.criteria.all_of = vec![MetricClause { metric: "ok".into(), op: CriteriaOp::Eq, value: MetricValue::Bool(true) }];
    a.criteria.require_verified_proof_bundle = false;

    let mut unverified_ctx = base_ctx();
    unverified_ctx.proof_bundle_verified = false;
    unverified_ctx.proof_bundle_digest = String::new();
    unverified_ctx.metrics.insert("ok".into(), MetricValue::Bool(true));

    assert!(matches!(a.validate(), Err(GamError::Invariant(_))));
    assert!(matches!(evaluate_award_criteria(&a, &unverified_ctx), Err(GamError::Invariant(_))));
    assert!(matches!(evaluate_and_grant_award("g-unv", &a, &unverified_ctx, None), Err(GamError::Invariant(_))));
    assert!(matches!(evaluate_bundle_awards(&[a.clone()], &unverified_ctx), Err(GamError::Invariant(_))));

    // Even when the definition requires verification, unverified or invalid-digest contexts never grant.
    a.criteria.require_verified_proof_bundle = true;
    assert!(!evaluate_award_criteria(&a, &unverified_ctx).unwrap());
    assert!(evaluate_and_grant_award("g-unv-2", &a, &unverified_ctx, None).unwrap().is_none());
    let mut bad_digest_ctx = unverified_ctx;
    bad_digest_ctx.proof_bundle_verified = true;
    bad_digest_ctx.proof_bundle_digest = "not-a-sha256".into();
    assert!(evaluate_and_grant_award("g-bad-dig", &a, &bad_digest_ctx, None).unwrap().is_none());

    // Valid verified bundle issues grant carrying the exact substantiating digest.
    let mut ok_ctx = base_ctx();
    ok_ctx.metrics.insert("ok".into(), MetricValue::Bool(true));
    let grant = evaluate_and_grant_award("g-ok", &a, &ok_ctx, None).unwrap().unwrap();
    assert_eq!(grant.substantiating_proof_bundle_digest.as_deref(), Some(ok_ctx.proof_bundle_digest.as_str()));
}

#[test]
fn w3_awd_05_06_bundle_dedup_and_ladder_revocation_binding() {
    let mut a = base_award("dup-award", AwardArchetype::MetricThreshold, AwardTier::Bronze, 40);
    a.criteria.all_of = vec![MetricClause { metric: "ok".into(), op: CriteriaOp::Eq, value: MetricValue::Bool(true) }];
    let mut padded = a.clone();
    padded.id = " dup-award ".into();
    let mut ctx = base_ctx();
    ctx.metrics.insert("ok".into(), MetricValue::Bool(true));
    assert!(matches!(evaluate_bundle_awards(&[a.clone(), a.clone()], &ctx), Err(GamError::Invariant(_))));
    assert!(matches!(evaluate_bundle_awards(&[a, padded], &ctx), Err(GamError::Invariant(_))));

    // W3-AWD-05: revoked Silver grant cannot strip an unrelated Bronze rung.
    let art_sha = sha256_hex(b"ladder-bind-art");
    let mut ladder = base_award("bind-ladder", AwardArchetype::ProgressiveLadder, AwardTier::Gold, 120);
    ladder.ladder_steps = vec![
        LadderTierStep { tier: AwardTier::Bronze, target_count: 1, delta_bonus_points: 30, badge_media: None },
        LadderTierStep { tier: AwardTier::Silver, target_count: 5, delta_bonus_points: 40, badge_media: None },
    ];
    let mut ai_state = LadderState::new("did:qi:builder-agent", "bind-ladder", &art_sha).unwrap();
    let mut l_ctx = base_ctx();
    l_ctx.qualified_artifact_sha256 = Some(art_sha.clone());
    l_ctx.ladder_progress_count = 1;
    let _bronze = evaluate_and_grant_award("lb-1", &ladder, &l_ctx, Some(&mut ai_state)).unwrap().unwrap();
    l_ctx.ladder_progress_count = 5;
    let mut silver = evaluate_and_grant_award("lb-2", &ladder, &l_ctx, Some(&mut ai_state)).unwrap().unwrap();
    let s_rev = revoke_award(
        &mut silver, "rev-s", RevocationKind::Regression, &sha256_hex(b"reg-s"),
        "Silver regression", "did:qi:steward", ActorKind::NaturalPerson, 1_800_000_600,
    ).unwrap();
    assert!(matches!(apply_ladder_revocation(&mut ai_state, &silver, &s_rev, AwardTier::Bronze), Err(GamError::Invariant(_))));
    assert!(ai_state.granted_tiers.contains(&AwardTier::Bronze));
    apply_ladder_revocation(&mut ai_state, &silver, &s_rev, AwardTier::Silver).unwrap();
    assert_eq!(ai_state.highest_tier_granted, Some(AwardTier::Bronze));

    // W3-AWD-05: NaturalPerson ladder keeps Historically Earned rungs on revocation.
    let mut h_state = LadderState::new("did:qi:human-artist", "bind-ladder", &art_sha).unwrap();
    let mut h_ctx = l_ctx;
    h_ctx.recipient_id = "did:qi:human-artist".into();
    h_ctx.recipient_actor = ActorKind::NaturalPerson;
    let mut h_silver = evaluate_and_grant_award("lh-1", &ladder, &h_ctx, Some(&mut h_state)).unwrap().unwrap();
    let h_rev = revoke_award(
        &mut h_silver, "rev-h", RevocationKind::Regression, &sha256_hex(b"reg-h"),
        "Later asset update", "did:qi:steward", ActorKind::NaturalPerson, 1_800_000_700,
    ).unwrap();
    assert_eq!(h_rev.points_clawed_back, 0);
    apply_ladder_revocation(&mut h_state, &h_silver, &h_rev, AwardTier::Silver).unwrap();
    assert_eq!(h_state.highest_tier_granted, Some(AwardTier::Silver));
    assert!(h_state.granted_tiers.contains(&AwardTier::Silver));
}
