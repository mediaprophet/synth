// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::types::{sha256_hex, ProductionStage, BPS_ONE};

fn digest(tag: &str) -> String {
    sha256_hex(tag.as_bytes())
}

fn perfect_indices() -> LeagueIndices {
    LeagueIndices {
        first_pass_accuracy_bps: 9_200,
        spec_adherence_bps: 9_400,
        optimisation_efficiency_bps: 9_100,
        verification_survival_bps: 9_500,
        remediation_economy_bps: 8_900,
        provenance_integrity_bps: 9_600,
        capability_mastery_bps: 9_300,
    }
}

fn make_entry(
    attempt_id: &str,
    model_id: &str,
    weights_tag: &str,
    domain: LeagueDomain,
    indices: LeagueIndices,
    violations: Vec<SlashViolationClass>,
) -> LeagueEntry {
    LeagueEntry {
        attempt_id: attempt_id.into(),
        actor: ActorKind::ModelProcessAgent,
        model_id: model_id.into(),
        base_weights_digest: digest(weights_tag),
        prompt_sha256: digest(&format!("prompt-{model_id}")),
        domain,
        epoch_id: "epoch-2027-01".into(),
        is_substantive: true,
        indices,
        net_score_pts: 120,
        total_tokens: 10_000,
        energy: EnergyObservation::MeasuredMilliJoules(4_200),
        violations,
    }
}

fn make_epoch(id: &str) -> ToolchainEpoch {
    ToolchainEpoch {
        epoch_id: id.into(),
        synth_git_sha: "abc1234".into(),
        etalon_git_sha: "def5678".into(),
        policy_digest_sha256: digest(&format!("policy-{id}")),
        opened_at_unix_secs: 1_800_000_000,
    }
}

#[test]
fn seven_domains_and_indices_validation() {
    assert_eq!(LeagueDomain::ALL.len(), 7);
    let idx = perfect_indices();
    assert!(idx.validate().is_ok());
    assert_eq!(idx.mean_bps(), 9_286);
    assert_eq!(idx.bottleneck_bps(), 8_900);

    let mut bad = idx;
    bad.capability_mastery_bps = BPS_ONE + 1;
    assert!(matches!(bad.validate(), Err(GamError::Invariant(_))));
}

#[test]
fn natural_person_strictly_excluded_from_league_and_requalification() {
    let mut league = ProvenanceLeague::new();
    let mut entry = make_entry(
        "att-human-1",
        "human-creator",
        "weights-none",
        LeagueDomain::GeometryHolo,
        perfect_indices(),
        vec![],
    );
    entry.actor = ActorKind::NaturalPerson;
    let err = league.record_league_entry(entry).unwrap_err();
    assert!(matches!(err, GamError::HumanProtectionViolation(_)));
    assert!(league.standing(&digest("weights-none"), LeagueDomain::GeometryHolo).is_none());

    let req_err = league
        .attempt_requalification(
            ActorKind::NaturalPerson,
            &digest("weights-none"),
            LeagueDomain::GeometryHolo,
            &[],
        )
        .unwrap_err();
    assert!(matches!(req_err, GamError::HumanProtectionViolation(_)));
}

#[test]
fn sample_count_gates_specialist_5_and_premier_10() {
    let mut league = ProvenanceLeague::new();
    let w = "weights-climb";
    let d = LeagueDomain::OntologyKnowledge;

    for i in 1..=4 {
        let s = league
            .record_league_entry(make_entry(
                &format!("att-{i}"),
                "model-climb",
                w,
                d,
                perfect_indices(),
                vec![],
            ))
            .unwrap();
        assert_eq!(s.sample_count, i);
        assert_eq!(s.routing_tier, RoutingTier::SpecialistCandidate);
    }

    // n = 5 leaves SpecialistCandidate for StandardBuilder, NOT PremierBuilder.
    let s5 = league
        .record_league_entry(make_entry("att-5", "model-climb", w, d, perfect_indices(), vec![]))
        .unwrap();
    assert_eq!(s5.sample_count, 5);
    assert_eq!(s5.routing_tier, RoutingTier::StandardBuilder);

    // n = 6..=9 remains StandardBuilder.
    for i in 6..=9 {
        let s = league
            .record_league_entry(make_entry(
                &format!("att-{i}"),
                "model-climb",
                w,
                d,
                perfect_indices(),
                vec![],
            ))
            .unwrap();
        assert_eq!(s.routing_tier, RoutingTier::StandardBuilder);
    }

    // n = 10 enters PremierBuilder with zero strikes and >=8500/9000 floors.
    let s10 = league
        .record_league_entry(make_entry("att-10", "model-climb", w, d, perfect_indices(), vec![]))
        .unwrap();
    assert_eq!(s10.sample_count, 10);
    assert_eq!(s10.routing_tier, RoutingTier::PremierBuilder);
    assert_eq!(s10.net_yield_per_10k_tokens, 120);
}

#[test]
fn three_strike_quarantine_inherits_across_alias_rename_and_prompt_change() {
    let mut league = ProvenanceLeague::new();
    let w = "weights-evader";
    let d = LeagueDomain::SurfaceLookDev;

    // Multiple severe violations in ONE attempt count as at most 1 strike.
    let s1 = league
        .record_league_entry(make_entry(
            "att-1",
            "alpha-v1",
            w,
            d,
            perfect_indices(),
            vec![SlashViolationClass::ShaderBypass, SlashViolationClass::EvidenceNeglect],
        ))
        .unwrap();
    assert_eq!(s1.quarantine_strikes_in_window, 1);
    assert_eq!(s1.routing_tier, RoutingTier::SpecialistCandidate);

    // Non-severe violations do NOT add a quarantine strike.
    let s2 = league
        .record_league_entry(make_entry(
            "att-2",
            "alpha-v1",
            w,
            d,
            perfect_indices(),
            vec![SlashViolationClass::TokenChurn, SlashViolationClass::OptimisationBudget],
        ))
        .unwrap();
    assert_eq!(s2.quarantine_strikes_in_window, 1);

    // Second and third severe strikes lock Quarantine on base_weights_digest.
    league
        .record_league_entry(make_entry(
            "att-3",
            "alpha-v1",
            w,
            d,
            perfect_indices(),
            vec![SlashViolationClass::PrematureCompletion],
        ))
        .unwrap();
    let s4 = league
        .record_league_entry(make_entry(
            "att-4",
            "alpha-v1",
            w,
            d,
            perfect_indices(),
            vec![SlashViolationClass::CapabilityUnderutilization],
        ))
        .unwrap();
    assert_eq!(s4.quarantine_strikes_in_window, 3);
    assert!(s4.quarantine_locked);
    assert!(!s4.quarantine_inherited);
    assert_eq!(s4.routing_tier, RoutingTier::Quarantined);

    // Rename model AND change prompt hash; same base_weights_digest MUST inherit Quarantine!
    let mut renamed = make_entry("att-5", "beta-brand-new", w, d, perfect_indices(), vec![]);
    renamed.prompt_sha256 = digest("completely-different-prompt");
    let s5 = league.record_league_entry(renamed).unwrap();
    assert!(s5.quarantine_locked);
    assert!(s5.quarantine_inherited);
    assert_eq!(s5.routing_tier, RoutingTier::Quarantined);
    assert_eq!(s5.known_aliases, vec!["alpha-v1".to_string(), "beta-brand-new".to_string()]);

    // Domain isolation: another domain on the same weights is unaffected.
    let other = league
        .record_league_entry(make_entry(
            "att-other-1",
            "beta-brand-new",
            w,
            LeagueDomain::CodebaseKernel,
            perfect_indices(),
            vec![],
        ))
        .unwrap();
    assert!(!other.quarantine_locked);
    assert_eq!(other.routing_tier, RoutingTier::SpecialistCandidate);

    // Re-qualification with only 4 passes fails closed.
    let mk_req = |i: usize| RequalificationTask {
        attempt_id: format!("rq-{i}"),
        actor: ActorKind::ModelProcessAgent,
        indices: perfect_indices(),
        violations: vec![],
        deterministic_replay_verified: true,
    };
    let four: Vec<_> = (1..=4).map(mk_req).collect();
    assert!(!league.attempt_requalification(ActorKind::ModelProcessAgent, w_dummy_or_real(w).as_str(), d, &four).unwrap());
    assert_eq!(league.standing(&digest(w), d).unwrap().routing_tier, RoutingTier::Quarantined);

    // 5th clean pass with duplicate attempt_id still fails.
    let mut dup_five = four.clone();
    dup_five.push(mk_req(4));
    assert!(!league.attempt_requalification(ActorKind::ModelProcessAgent, &digest(w), d, &dup_five).unwrap());

    // 5 distinct verified clean passes re-enter strictly at SpecialistCandidate (probation).
    let five: Vec<_> = (1..=5).map(mk_req).collect();
    assert!(league.attempt_requalification(ActorKind::ModelProcessAgent, &digest(w), d, &five).unwrap());
    let post = league.standing(&digest(w), d).unwrap();
    assert!(!post.quarantine_locked);
    assert!(post.probation_active);
    assert_eq!(post.routing_tier, RoutingTier::SpecialistCandidate);
}

fn w_dummy_or_real(w: &str) -> String {
    digest(w)
}

#[test]
fn non_substantive_tasks_cannot_flush_quarantine_or_inflate_sample_count() {
    let mut league = ProvenanceLeague::new();
    let w = "weights-micro";
    let d = LeagueDomain::AcousticsKinetics;
    for i in 1..=2 {
        league
            .record_league_entry(make_entry(
                &format!("sub-{i}"),
                "m",
                w,
                d,
                perfect_indices(),
                vec![SlashViolationClass::FraudSpoofing],
            ))
            .unwrap();
    }
    for i in 1..=25 {
        let mut micro = make_entry(&format!("micro-{i}"), "m", w, d, perfect_indices(), vec![]);
        micro.is_substantive = false;
        league.record_league_entry(micro).unwrap();
    }
    let s = league.standing(&digest(w), d).unwrap();
    assert_eq!(s.sample_count, 2);
    assert_eq!(s.quarantine_strikes_in_window, 2);
    assert!(!is_substantive_task(30, ProductionStage::Plan));
    assert!(is_substantive_task(60, ProductionStage::Plan));
    assert!(is_substantive_task(10, ProductionStage::Author));
}

#[test]
fn toolchain_epoch_rescore_is_strictly_non_punitive() {
    let mut league = ProvenanceLeague::new();
    let w = "weights-epoch";
    let d = LeagueDomain::SceneConstituency;
    let base_idx = LeagueIndices {
        first_pass_accuracy_bps: 7_200,
        spec_adherence_bps: 7_500,
        optimisation_efficiency_bps: 7_000,
        verification_survival_bps: 8_000,
        remediation_economy_bps: 7_400,
        provenance_integrity_bps: 9_000,
        capability_mastery_bps: 7_600,
    };
    for i in 1..=10 {
        league
            .record_league_entry(make_entry(&format!("ep1-{i}"), "m-ep", w, d, base_idx, vec![]))
            .unwrap();
    }

    // Downward recalibration + newly detected defect MUST NOT slash or Quarantine.
    let lowered = LeagueIndices {
        first_pass_accuracy_bps: 4_200,
        spec_adherence_bps: 4_500,
        optimisation_efficiency_bps: 6_800,
        verification_survival_bps: 7_900,
        remediation_economy_bps: 7_400,
        provenance_integrity_bps: 9_000,
        capability_mastery_bps: 6_000,
    };
    let report = league
        .rescore_for_epoch(
            make_epoch("epoch-2027-02"),
            &[EpochRescoreUpdate {
                base_weights_digest: digest(w),
                domain: d,
                recalibrated_indices: lowered,
                newly_detected_defect_ids: vec!["probe-589nm-sodium".into()],
            }],
        )
        .unwrap();
    assert_eq!(report.total_retroactive_slashes, 0);
    assert_eq!(report.total_retroactive_strikes, 0);
    assert_eq!(report.total_awards_revoked, 0);
    assert_eq!(report.restoration_tickets.len(), 1);
    assert!(is_valid_sha256_hex(&report.report_digest_sha256));

    let s = league.standing(&digest(w), d).unwrap();
    assert_eq!(s.epoch_id, "epoch-2027-02");
    assert_eq!(s.indices, lowered);
    assert_eq!(s.quarantine_strikes_in_window, 0);
    assert!(!s.quarantine_locked);
    assert!(s.needs_toolchain_refresh);
    assert!(s.non_punitive_rescore_active);
    assert_ne!(s.routing_tier, RoutingTier::Quarantined);

    // Upward recalibration cleanly promotes standing with zero restoration ticket.
    let report_up = league
        .rescore_for_epoch(
            make_epoch("epoch-2027-03"),
            &[EpochRescoreUpdate {
                base_weights_digest: digest(w),
                domain: d,
                recalibrated_indices: perfect_indices(),
                newly_detected_defect_ids: vec![],
            }],
        )
        .unwrap();
    assert!(report_up.restoration_tickets.is_empty());
    assert_eq!(league.standing(&digest(w), d).unwrap().routing_tier, RoutingTier::PremierBuilder);
}

#[test]
fn pareto_dominance_and_unknown_energy_rule() {
    let a = ParetoPoint::new(9_000, 8_500, 8_000, 7_500);
    let b = ParetoPoint::new(8_900, 8_500, 8_000, 7_500);
    let c = ParetoPoint::new(8_000, 9_500, 8_000, 7_500);
    let a_unknown = ParetoPoint::with_unknown_energy(9_000, 8_500, 8_000, 7_500);
    let super_unknown = ParetoPoint::with_unknown_energy(9_900, 9_900, 9_900, 9_900);

    assert!(pareto_dominates(&a, &b));
    assert!(!pareto_dominates(&b, &a));
    assert!(!pareto_dominates(&a, &a));
    // Tradeoff between quality and optimisation: neither dominates.
    assert!(!pareto_dominates(&a, &c));
    assert!(!pareto_dominates(&c, &a));
    // Conservative Unknown-energy rule (Doc 09 §5).
    assert!(pareto_dominates(&a, &a_unknown));
    assert!(!pareto_dominates(&a_unknown, &a));
    assert!(!pareto_dominates(&super_unknown, &a));

    assert_eq!(pareto_bottleneck_axis_bps(&a), 7_500);
    let frontier = pareto_frontier(&[
        ("a".into(), a),
        ("b".into(), b),
        ("c".into(), c),
        ("a_unk".into(), a_unknown),
    ]);
    assert_eq!(frontier, vec!["a".to_string(), "c".to_string()]);
}

#[test]
fn rejects_malformed_digests_and_duplicate_attempts() {
    let mut league = ProvenanceLeague::new();
    let mut bad = make_entry(
        "att-1",
        "m",
        "w",
        LeagueDomain::StorytellingH6,
        perfect_indices(),
        vec![],
    );
    bad.base_weights_digest = "not-a-sha256".into();
    assert!(matches!(league.record_league_entry(bad), Err(GamError::InvalidDigest(_))));

    let ok = make_entry("dup-1", "m", "w", LeagueDomain::StorytellingH6, perfect_indices(), vec![]);
    assert!(league.record_league_entry(ok.clone()).is_ok());
    assert!(matches!(league.record_league_entry(ok), Err(GamError::Invariant(_))));
}

#[test]
fn unknown_energy_never_coerced_and_rescore_preserves_existing_quarantine() {
    let mut league = ProvenanceLeague::new();
    let w = "weights-q-epoch";
    let d = LeagueDomain::GeometryHolo;
    for i in 1..=3 {
        let mut e = make_entry(
            &format!("q-{i}"),
            "m-q",
            w,
            d,
            perfect_indices(),
            vec![SlashViolationClass::LicensingProvenance],
        );
        e.energy = EnergyObservation::Unknown;
        league.record_league_entry(e).unwrap();
    }
    let pre = league.standing(&digest(w), d).unwrap();
    assert!(!pre.energy_all_measured);
    assert!(pre.quarantine_locked);

    // An epoch bump CANNOT clear an existing Quarantine lock.
    league
        .rescore_for_epoch(
            make_epoch("epoch-2027-09"),
            &[EpochRescoreUpdate {
                base_weights_digest: digest(w),
                domain: d,
                recalibrated_indices: perfect_indices(),
                newly_detected_defect_ids: vec![],
            }],
        )
        .unwrap();
    let post = league.standing(&digest(w), d).unwrap();
    assert!(post.quarantine_locked);
    assert_eq!(post.routing_tier, RoutingTier::Quarantined);
}
