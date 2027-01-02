// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Unit and adversarial tests for `studio_core` (XSS escaping, zero-JS policy,
//! WCAG 1.4.1 shape+text redundancy, human-view non-punitive firewall, and
//! fail-closed `NaturalPerson` exclusion from the AI league console).

use std::collections::BTreeSet;

use super::*;
use crate::awards::{
    AwardArchetype, AwardCriteria, AwardGrant, AwardScope, CustomAwardDefinition, GrantStatus,
    LadderState,
};
use crate::league::{LeagueDomain, LeagueIndices, LeagueStanding, RoutingTier};
use crate::progression::{award_track_progress, CraftTrackId, HumanCraftProfile, MasteryTier};
use crate::types::{sha256_hex, ActorKind, AwardTier, GamError, UnitTag};

const ACTIVE_CONTENT_NEEDLES: [&str; 13] = [
    "<script",
    "</script",
    "onclick=",
    "onerror=",
    "onload=",
    "onmouseover=",
    "javascript:",
    "vbscript:",
    "data:text/html",
    "<iframe",
    "<object",
    "<embed",
    "<svg",
];

const HUMAN_FORBIDDEN_WORDS: [&str; 10] = [
    "slash",
    "quarantine",
    "penalty",
    "penalize",
    "penalise",
    "punitive",
    "shame",
    "strike",
    "probation",
    "token",
];

fn assert_zero_active_content(html: &str) {
    let lower = html.to_ascii_lowercase();
    for needle in ACTIVE_CONTENT_NEEDLES {
        assert!(
            !lower.contains(needle),
            "forbidden active HTML/JS token '{needle}' found in rendered HTML"
        );
    }
}

fn assert_human_view_clean(html: &str) {
    assert_zero_active_content(html);
    let lower = html.to_ascii_lowercase();
    for word in HUMAN_FORBIDDEN_WORDS {
        assert!(
            !lower.contains(word),
            "forbidden punitive word '{word}' leaked into human view"
        );
    }
}

fn sample_grant(
    grant_id: &str,
    award_id: &str,
    recipient_id: &str,
    actor: ActorKind,
    archetype: AwardArchetype,
    tier: AwardTier,
    status: GrantStatus,
) -> AwardGrant {
    AwardGrant {
        grant_id: grant_id.into(),
        award_id: award_id.into(),
        award_definition_digest_sha256: sha256_hex(award_id.as_bytes()),
        archetype,
        scope: AwardScope::ProjectWide,
        tier_granted: tier,
        recipient_id: recipient_id.into(),
        recipient_actor: actor,
        unit_tag: UnitTag::ProductionPointUnit,
        points_awarded: 40,
        substantiating_proof_bundle_digest: Some(sha256_hex(b"proof")),
        steward_did: None,
        qecp87_sig_digest_sha256: None,
        qualified_artifact_sha256: Some(sha256_hex(b"artifact")),
        initial_status: GrantStatus::Active,
        status,
        granted_at_unix: 1_767_225_600,
        revocable_on_regression: true,
        receipt_sha256: sha256_hex(grant_id.as_bytes()),
    }
}

fn sample_standing(
    seed: &[u8],
    model_id: &str,
    domain: LeagueDomain,
    indices: LeagueIndices,
    tier: RoutingTier,
    quarantine_locked: bool,
    energy_all_measured: bool,
) -> LeagueStanding {
    LeagueStanding {
        base_weights_digest: sha256_hex(seed),
        latest_model_id: model_id.into(),
        known_aliases: vec![format!("{model_id}-alias")],
        domain,
        epoch_id: "epoch-v1".into(),
        sample_count: 12,
        indices,
        net_yield_per_10k_tokens: 420,
        energy_all_measured,
        quarantine_strikes_in_window: u64::from(quarantine_locked) * 3,
        quarantine_locked,
        quarantine_inherited: quarantine_locked,
        probation_active: false,
        needs_toolchain_refresh: false,
        non_punitive_rescore_active: false,
        routing_tier: tier,
    }
}

#[test]
fn format_helpers_escape_xss_and_sanitize_uris_without_floats() {
    assert_eq!(
        escape_html("<script>alert('x' & \"y\")</script>"),
        "&lt;script&gt;alert(&#x27;x&#x27; &amp; &quot;y&quot;)&lt;/script&gt;"
    );
    assert_eq!(format_bps_pct(8_668), "86.7%");
    assert_eq!(format_bps_pct(0), "0.0%");
    assert_eq!(format_bps_pct(10_000), "100.0%");
    assert_eq!(format_bps_tooltip(8_668), "8,668 / 10,000 bps");
    assert_eq!(format_u128_commas(35_000), "35,000");

    assert!(sanitize_display_uri("assets/badges/gold.svg").is_some());
    assert!(sanitize_display_uri("https://example.org/badge.png").is_some());
    assert!(sanitize_display_uri("qualia://poiesis/badge.10d").is_some());
    for bad in [
        "",
        "javascript:alert(1)",
        "JavaScript:alert(1)",
        "vbscript:msgbox(1)",
        "data:text/html,<script>",
        "http://insecure.example/x.svg",
        "//evil.example/x.svg",
        "../secret/badge.svg",
        "assets\\badge.svg",
        "bad\nuri.svg",
    ] {
        assert!(sanitize_display_uri(bad).is_none(), "expected rejection for {bad:?}");
    }
}

#[test]
fn constellation_renders_all_eight_tracks_zero_decay_and_no_punitive_words() {
    let mut profile = HumanCraftProfile::new("did:qi:creator-1", ActorKind::NaturalPerson).unwrap();
    award_track_progress(&mut profile, CraftTrackId::TrackResearchProvenance, 120).unwrap();
    award_track_progress(&mut profile, CraftTrackId::TrackSpectralLookDev, 6_500).unwrap();
    award_track_progress(&mut profile, CraftTrackId::TrackEditorialScholarship, 35_000).unwrap();
    profile.clean_handoff_count = 4;
    profile.negative_findings_count = 1;
    profile.research_integrity_credit_pts = 40;

    let view = build_constellation_view(&profile).unwrap();
    assert_eq!(view.tracks.len(), 8);
    assert_eq!(view.tracks[0].tier, MasteryTier::Apprentice);
    assert_eq!(view.tracks[0].onboarding_pips.len(), 3);
    assert!(view.tracks[0].onboarding_pips[0].reached);
    assert!(!view.tracks[0].onboarding_pips[1].reached);
    assert_eq!(view.tracks[0].pts_to_next_tier, Some(380));
    assert_eq!(view.tracks[7].tier, MasteryTier::Fellow);
    assert_eq!(view.tracks[7].tier_progress_bps, 10_000);
    assert_eq!(view.tracks[7].pts_to_next_tier, None);

    let html = render_constellation_html(&view).unwrap();
    assert_human_view_clean(&html);
    for track in CraftTrackId::ALL {
        assert!(html.contains(track.curie()));
    }
    assert!(html.contains("[○ APPRENTICE]"));
    assert!(html.contains("[✴ SENIOR CRAFTSPERSON]"));
    assert!(html.contains("[❖ FELLOW]"));
    assert!(html.contains("[○ NOT STARTED]"));
    assert!(html.contains("[◐ ALMOST THERE]"));
    assert!(html.contains("[✓ READY]"));
    assert!(html.contains("role=\"progressbar\""));
    assert!(html.contains("130 pts to First Draft Check"));
}

#[test]
fn constellation_escapes_xss_saturates_u128_max_and_rejects_ai_actor() {
    let mut profile =
        HumanCraftProfile::new("<script>alert(1)</script>", ActorKind::NaturalPerson).unwrap();
    award_track_progress(&mut profile, CraftTrackId::TrackSpatialGeometry, u128::MAX).unwrap();
    let view = build_constellation_view(&profile).unwrap();
    let html = render_constellation_html(&view).unwrap();
    assert_human_view_clean(&html);
    assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));

    let mut mutated = view.clone();
    mutated.actor = ActorKind::ModelProcessAgent;
    assert!(matches!(
        render_constellation_html(&mutated),
        Err(GamError::HumanProtectionViolation(_))
    ));
}

#[test]
fn trophy_shelf_covers_all_rarities_ladder_hwm_and_hidden_discovery_toggle() {
    let recipient = "did:qi:<script>alice</script>";
    let discovery_id = "urn:synth:award:ghost-wavefield";
    let def = CustomAwardDefinition {
        id: discovery_id.into(),
        title: "Ghost in the <script>Wavefield</script>".into(),
        description: "SECRET_CRITERIA_PROXY_LEQ_12".into(),
        archetype: AwardArchetype::DiscoveryExploration,
        recipient_kind: crate::awards::RecipientKind::NaturalPerson,
        rarity_tier: AwardTier::Platinum,
        scope: AwardScope::ProjectWide,
        unit_tag: UnitTag::ProductionPointUnit,
        bonus_points: 80,
        repeatable: false,
        max_grants_per_recipient: None,
        revocable_on_regression: false,
        authored_by_did: "did:qi:steward".into(),
        ratified_policy_digest: None,
        ecosystem_steward_did: None,
        badge_media: Some("javascript:alert(1)".into()),
        ladder_steps: Vec::new(),
        criteria: AwardCriteria {
            require_verified_proof_bundle: true,
            ..Default::default()
        },
    };
    let grants = vec![
        sample_grant("g1", "a-bronze", recipient, ActorKind::NaturalPerson, AwardArchetype::MetricThreshold, AwardTier::Bronze, GrantStatus::Active),
        sample_grant("g2", "a-silver", recipient, ActorKind::NaturalPerson, AwardArchetype::BundleCompletion, AwardTier::Silver, GrantStatus::PendingSurvival),
        sample_grant("g3", "a-gold", recipient, ActorKind::NaturalPerson, AwardArchetype::CrossStageCraft, AwardTier::Gold, GrantStatus::Revoked),
        sample_grant("g4", discovery_id, recipient, ActorKind::NaturalPerson, AwardArchetype::DiscoveryExploration, AwardTier::Platinum, GrantStatus::Active),
        sample_grant("g5", "a-steward", recipient, ActorKind::NaturalPerson, AwardArchetype::StewardCommendation, AwardTier::StewardOrCampaign, GrantStatus::Superseded),
    ];
    let ladder = LadderState {
        recipient_id: recipient.into(),
        award_id: "urn:synth:award:holo-ladder".into(),
        qualified_artifact_sha256: sha256_hex(b"holo-art"),
        highest_tier_granted: Some(AwardTier::Gold),
        granted_tiers: BTreeSet::from([AwardTier::Bronze, AwardTier::Silver, AwardTier::Gold]),
        total_paid_pts: 235,
    };

    let hidden_view = build_trophy_shelf_view(
        recipient,
        ActorKind::NaturalPerson,
        &grants,
        std::slice::from_ref(&ladder),
        std::slice::from_ref(&def),
        false,
    )
    .unwrap();
    let hidden_html = render_trophy_shelf_html(&hidden_view).unwrap();
    assert_human_view_clean(&hidden_html);
    assert!(!hidden_html.contains("SECRET_CRITERIA_PROXY_LEQ_12"));
    assert!(hidden_html.contains("[○ HIDDEN CRITERIA: OPT-IN]"));
    assert!(hidden_html.contains("[▲ OMITTED: UNSAFE URI]"));
    assert!(hidden_html.contains("&lt;script&gt;alice&lt;/script&gt;"));
    assert!(hidden_html.contains("&lt;script&gt;Wavefield&lt;/script&gt;"));
    for tag in [
        "[● BRONZE]",
        "[⬡ SILVER]",
        "[✴ GOLD]",
        "[◆ PLATINUM]",
        "[❖ STEWARD]",
        "[◆ HISTORICALLY RECORDED]",
        "[○ SUPERSEDED]",
        "High-Water Mark",
    ] {
        assert!(hidden_html.contains(tag), "missing trophy tag {tag}");
    }

    let shown_view = build_trophy_shelf_view(
        recipient,
        ActorKind::NaturalPerson,
        &grants,
        &[ladder],
        &[def],
        true,
    )
    .unwrap();
    let shown_html = render_trophy_shelf_html(&shown_view).unwrap();
    assert_human_view_clean(&shown_html);
    assert!(shown_html.contains("SECRET_CRITERIA_PROXY_LEQ_12"));
    assert!(shown_html.contains("[✓ HIDDEN CRITERIA: SHOWN]"));
}

#[test]
fn trophy_shelf_enforces_unit_firewall_and_actor_separation() {
    let mut bad_unit = sample_grant(
        "g-unit",
        "a1",
        "did:qi:p",
        ActorKind::NaturalPerson,
        AwardArchetype::MetricThreshold,
        AwardTier::Bronze,
        GrantStatus::Active,
    );
    bad_unit.unit_tag = UnitTag::FiduciarySettlementUnit;
    assert!(matches!(
        build_trophy_shelf_view("did:qi:p", ActorKind::NaturalPerson, &[bad_unit], &[], &[], false),
        Err(GamError::UnitConflationViolation(_))
    ));

    let ai_grant = sample_grant(
        "g-ai",
        "a1",
        "did:qi:p",
        ActorKind::ModelProcessAgent,
        AwardArchetype::MetricThreshold,
        AwardTier::Bronze,
        GrantStatus::Active,
    );
    assert!(matches!(
        build_trophy_shelf_view("did:qi:p", ActorKind::NaturalPerson, &[ai_grant], &[], &[], false),
        Err(GamError::HumanProtectionViolation(_))
    ));
}

#[test]
fn league_console_rejects_natural_person_and_renders_seven_domains_and_pareto() {
    let hi = LeagueIndices {
        first_pass_accuracy_bps: 9_200,
        spec_adherence_bps: 9_000,
        optimisation_efficiency_bps: 8_800,
        verification_survival_bps: 9_400,
        remediation_economy_bps: 8_500,
        provenance_integrity_bps: 9_500,
        capability_mastery_bps: 9_100,
    };
    let mid = LeagueIndices {
        first_pass_accuracy_bps: 7_500,
        spec_adherence_bps: 7_500,
        optimisation_efficiency_bps: 7_000,
        verification_survival_bps: 7_800,
        remediation_economy_bps: 7_200,
        provenance_integrity_bps: 8_000,
        capability_mastery_bps: 7_400,
    };
    let low = LeagueIndices {
        first_pass_accuracy_bps: 4_200,
        spec_adherence_bps: 4_500,
        optimisation_efficiency_bps: 4_000,
        verification_survival_bps: 4_100,
        remediation_economy_bps: 3_500,
        provenance_integrity_bps: 4_800,
        capability_mastery_bps: 4_000,
    };

    let human_row = LeagueRowInput {
        actor: ActorKind::NaturalPerson,
        standing: sample_standing(b"human", "did:qi:alice", LeagueDomain::GeometryHolo, hi, RoutingTier::PremierBuilder, false, true),
    };
    assert!(matches!(
        build_league_console_view(&[human_row], "epoch-v1"),
        Err(GamError::HumanProtectionViolation(_))
    ));

    let rows = vec![
        LeagueRowInput {
            actor: ActorKind::ModelProcessAgent,
            standing: sample_standing(b"m1", "model-<script>alpha</script>", LeagueDomain::SurfaceLookDev, hi, RoutingTier::PremierBuilder, false, true),
        },
        LeagueRowInput {
            actor: ActorKind::ModelProcessAgent,
            standing: sample_standing(b"m2", "model-beta", LeagueDomain::SurfaceLookDev, mid, RoutingTier::StandardBuilder, false, false),
        },
        LeagueRowInput {
            actor: ActorKind::ModelProcessAgent,
            standing: sample_standing(b"m3", "model-gamma", LeagueDomain::SurfaceLookDev, low, RoutingTier::Quarantined, true, false),
        },
    ];
    let console = build_league_console_view(&rows, "epoch-<script>2027</script>").unwrap();
    assert_eq!(console.domains.len(), 7);
    assert_eq!(console.quarantined_count, 1);

    let html = render_league_console_html(&console).unwrap();
    assert_zero_active_content(&html);
    assert!(html.contains("&lt;script&gt;alpha&lt;/script&gt;"));
    assert!(html.contains("&lt;script&gt;2027&lt;/script&gt;"));
    for domain in LeagueDomain::ALL {
        assert!(html.contains(domain.as_str()));
    }
    for marker in [
        "[★ PREMIER]",
        "[✓ STANDARD]",
        "[✕ QUARANTINED]",
        "[◆ PARETO FRONTIER]",
        "[○ DOMINATED]",
        "[↳ INHERITED]",
        "[✓ ENERGY MEASURED]",
        "[▲ ENERGY UNKNOWN]",
        "9,200 / 10,000 bps",
        "9,100 / 10,000 bps",
    ] {
        assert!(html.contains(marker), "missing league marker {marker}");
    }

    // Mutated actor after build must still fail closed on render.
    let mut tampered = console;
    let lookdev = tampered
        .domains
        .iter_mut()
        .find(|d| d.domain == LeagueDomain::SurfaceLookDev)
        .unwrap();
    lookdev.rows[0].actor = ActorKind::NaturalPerson;
    assert!(matches!(
        render_league_console_html(&tampered),
        Err(GamError::HumanProtectionViolation(_))
    ));
}

#[test]
fn dual_persona_page_sets_csp_and_separates_workspaces() {
    let profile = HumanCraftProfile::new("did:qi:solo", ActorKind::NaturalPerson).unwrap();
    let c_view = build_constellation_view(&profile).unwrap();
    let s_view = build_trophy_shelf_view("did:qi:solo", ActorKind::NaturalPerson, &[], &[], &[], false).unwrap();
    let l_view = build_league_console_view(&[], "epoch-1").unwrap();
    let page = render_dual_persona_page("Synth <script>Studio</script>", &c_view, Some(&s_view), Some(&l_view)).unwrap();
    assert_zero_active_content(&page);
    assert!(page.contains("default-src 'none'"));
    assert!(page.contains("&lt;script&gt;Studio&lt;/script&gt;"));
    assert!(page.contains("persona-human-workspace"));
    assert!(page.contains("persona-ai-ops-workspace"));
}
