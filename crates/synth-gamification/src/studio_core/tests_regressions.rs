// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Wave 6 audit regression tests for `studio_core` (`W6-SC-01`, `W6-SC-02`, `W6-SC-03`).

use super::*;
use crate::awards::{AwardArchetype, AwardGrant, AwardScope, GrantStatus};
use crate::league::{
    LeagueDomain, LeagueIndices, LeagueStanding, RoutingTier, QUARANTINE_STRIKE_THRESHOLD,
};
use crate::types::{sha256_hex, ActorKind, AwardTier, UnitTag};

fn reg_grant(grant_id: &str, status: GrantStatus, points: u128) -> AwardGrant {
    AwardGrant {
        grant_id: grant_id.into(),
        award_id: format!("award-{grant_id}"),
        award_definition_digest_sha256: sha256_hex(grant_id.as_bytes()),
        archetype: AwardArchetype::MetricThreshold,
        scope: AwardScope::ProjectWide,
        tier_granted: AwardTier::Gold,
        recipient_id: "did:qi:reg-human".into(),
        recipient_actor: ActorKind::NaturalPerson,
        unit_tag: UnitTag::ProductionPointUnit,
        points_awarded: points,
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

#[test]
fn w6_sc_01_trophy_shelf_neutralizes_mutated_and_deserialized_badge_media_xss() {
    let grants = vec![reg_grant("g-active", GrantStatus::Active, 50)];
    let mut view = build_trophy_shelf_view(
        "did:qi:reg-human",
        ActorKind::NaturalPerson,
        &grants,
        &[],
        &[],
        false,
    )
    .unwrap();

    for hostile_uri in [
        "<script>alert(1)</script>",
        "javascript:alert(1)",
        "<img src=x onerror=alert(1)>",
        "https://example.org/badge.png\" onclick=\"alert(1)",
    ] {
        view.trophies[0].badge_media_safe = Some(hostile_uri.to_owned());
        let json = serde_json::to_string(&view).unwrap();
        let deser: TrophyShelfView = serde_json::from_str(&json).unwrap();
        let html = render_trophy_shelf_html(&deser).unwrap();
        let lower = html.to_ascii_lowercase();
        assert!(!lower.contains("<script"), "XSS <script> leaked for {hostile_uri}");
        assert!(!lower.contains("javascript:"), "XSS javascript: leaked for {hostile_uri}");
        assert!(!lower.contains("onerror="), "XSS onerror= leaked for {hostile_uri}");
        assert!(!lower.contains("onclick="), "XSS onclick= leaked for {hostile_uri}");
        assert!(html.contains("[▲ OMITTED: UNSAFE URI]"));
    }

    // Valid URI with query ampersand survives render-time re-sanitization cleanly escaped once.
    view.trophies[0].badge_media_safe = Some("https://example.org/badge.svg?a=1&b=2".to_owned());
    let ok_html = render_trophy_shelf_html(&view).unwrap();
    assert!(ok_html.contains("<code>https://example.org/badge.svg?a=1&amp;b=2</code>"));
    assert!(!ok_html.contains("&amp;amp;"));
}

#[test]
fn w6_sc_02_trophy_shelf_total_award_pts_excludes_revoked_superseded_and_pending() {
    let grants = vec![
        reg_grant("g-active-1", GrantStatus::Active, 60),
        reg_grant("g-active-2", GrantStatus::Active, 25),
        reg_grant("g-pending", GrantStatus::PendingSurvival, 90),
        reg_grant("g-revoked", GrantStatus::Revoked, 120),
        reg_grant("g-superseded", GrantStatus::Superseded, 200),
    ];

    let view = build_trophy_shelf_view(
        "did:qi:reg-human",
        ActorKind::NaturalPerson,
        &grants,
        &[],
        &[],
        false,
    )
    .unwrap();
    assert_eq!(view.total_award_pts, 85);
    assert_eq!(view.trophies.len(), 5);

    let html = render_trophy_shelf_html(&view).unwrap();
    assert!(html.contains("Total Recognition: <strong>85 pts</strong>"));
    assert!(html.contains("[◆ HISTORICALLY RECORDED]"));
    assert!(html.contains("[○ SUPERSEDED]"));
}

#[test]
fn w6_sc_03_league_console_quarantines_three_strikes_even_when_lock_flag_is_false() {
    let hi = LeagueIndices {
        first_pass_accuracy_bps: 9_400,
        spec_adherence_bps: 9_200,
        optimisation_efficiency_bps: 9_100,
        verification_survival_bps: 9_500,
        remediation_economy_bps: 8_900,
        provenance_integrity_bps: 9_600,
        capability_mastery_bps: 9_300,
    };
    let clean_standing = LeagueStanding {
        base_weights_digest: sha256_hex(b"clean-model"),
        latest_model_id: "clean-premier".into(),
        known_aliases: Vec::new(),
        domain: LeagueDomain::GeometryHolo,
        epoch_id: "epoch-w6".into(),
        sample_count: 15,
        indices: hi,
        net_yield_per_10k_tokens: 500,
        energy_all_measured: true,
        quarantine_strikes_in_window: 0,
        quarantine_locked: false,
        quarantine_inherited: false,
        probation_active: false,
        needs_toolchain_refresh: false,
        non_punitive_rescore_active: false,
        routing_tier: RoutingTier::PremierBuilder,
    };
    let strike_spoofed = LeagueStanding {
        base_weights_digest: sha256_hex(b"strike-spoof"),
        latest_model_id: "strike-spoofed-premier".into(),
        quarantine_strikes_in_window: QUARANTINE_STRIKE_THRESHOLD,
        quarantine_locked: false,
        routing_tier: RoutingTier::PremierBuilder,
        ..clean_standing.clone()
    };

    let row_view = build_league_row_view(&LeagueRowInput {
        actor: ActorKind::ModelProcessAgent,
        standing: strike_spoofed.clone(),
    })
    .unwrap();
    assert!(row_view.is_quarantined);
    assert_eq!(row_view.routing_tier, RoutingTier::Quarantined);
    assert_eq!(row_view.routing_badge, "[✕ QUARANTINED]");

    let console = build_league_console_view(
        &[
            LeagueRowInput {
                actor: ActorKind::ModelProcessAgent,
                standing: clean_standing,
            },
            LeagueRowInput {
                actor: ActorKind::ModelProcessAgent,
                standing: strike_spoofed,
            },
        ],
        "epoch-w6",
    )
    .unwrap();
    assert_eq!(console.quarantined_count, 1);

    let geom = console
        .domains
        .iter()
        .find(|d| d.domain == LeagueDomain::GeometryHolo)
        .unwrap();
    let spoof_row = geom
        .rows
        .iter()
        .find(|r| r.latest_model_id == "strike-spoofed-premier")
        .unwrap();
    assert!(spoof_row.is_quarantined);
    assert!(!spoof_row.on_pareto_frontier);

    let html = render_league_console_html(&console).unwrap();
    assert!(html.contains("[✕ QUARANTINED]"));
    assert!(html.contains("[✕ EXCLUDED: QUARANTINED]"));
    assert!(html.contains("Strikes: 3/3"));

    // Mutated deserialized console row with 3 strikes and stale premier badge still renders quarantined.
    let mut tampered = console;
    let geom_mut = tampered
        .domains
        .iter_mut()
        .find(|d| d.domain == LeagueDomain::GeometryHolo)
        .unwrap();
    for r in &mut geom_mut.rows {
        if r.latest_model_id == "strike-spoofed-premier" {
            r.is_quarantined = false;
            r.routing_tier = RoutingTier::PremierBuilder;
            r.routing_badge = "[★ PREMIER]".into();
        }
    }
    let tampered_html = render_league_console_html(&tampered).unwrap();
    assert!(tampered_html.contains("strike-spoofed-premier"));
    assert!(tampered_html.contains("[✕ QUARANTINED]"));
    assert!(tampered_html.contains("[✕ EXCLUDED: QUARANTINED]"));
}

#[test]
fn pol3_uri_traversal_all_schemes_csp_directives_and_stale_quarantine_recount() {
    for bad in [
        "https://example.org/../secret",
        "qualia://poiesis/../secret",
        "https://example.org/%2e%2e/secret",
        "https://example.org/%2E%2E/secret",
        "qualia://poiesis/%2e%2E/secret",
        "assets/%2e%2e/badge.svg",
        "assets/.%2e/badge.svg",
        "assets/%2e./badge.svg",
    ] {
        assert!(
            format::validate_display_uri(bad).is_none(),
            "expected traversal rejection for {bad:?}"
        );
    }
    assert!(format::validate_display_uri("assets/v1..v2.png").is_some());
    assert!(format::validate_display_uri("https://example.org/badge.svg?a=1&b=2").is_some());

    let doc = wrap_static_document("CSP Check", "<p>ok</p>");
    assert!(doc.contains("default-src 'none'"));
    assert!(doc.contains("base-uri 'none';"));
    assert!(doc.contains("form-action 'none';"));

    let hi = LeagueIndices {
        first_pass_accuracy_bps: 9_400,
        spec_adherence_bps: 9_200,
        optimisation_efficiency_bps: 9_100,
        verification_survival_bps: 9_500,
        remediation_economy_bps: 8_900,
        provenance_integrity_bps: 9_600,
        capability_mastery_bps: 9_300,
    };
    let q_standing = LeagueStanding {
        base_weights_digest: sha256_hex(b"stale-q-model"),
        latest_model_id: "stale-q-model".into(),
        known_aliases: Vec::new(),
        domain: LeagueDomain::GeometryHolo,
        epoch_id: "epoch-pol3".into(),
        sample_count: 8,
        indices: hi,
        net_yield_per_10k_tokens: 400,
        energy_all_measured: true,
        quarantine_strikes_in_window: QUARANTINE_STRIKE_THRESHOLD,
        quarantine_locked: true,
        quarantine_inherited: false,
        probation_active: false,
        needs_toolchain_refresh: false,
        non_punitive_rescore_active: false,
        routing_tier: RoutingTier::Quarantined,
    };
    let mut console = build_league_console_view(
        &[LeagueRowInput {
            actor: ActorKind::ModelProcessAgent,
            standing: q_standing,
        }],
        "epoch-pol3",
    )
    .unwrap();
    console.quarantined_count = 0;
    let html = render_league_console_html(&console).unwrap();
    assert!(html.contains("Quarantined: <strong>1</strong>"));
}
