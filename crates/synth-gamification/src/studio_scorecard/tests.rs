// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Unit and adversarial tests for `studio_scorecard` core views:
//! Arena Board View, Dual-Persona Delivery Scorecard (`Level0`–`Level2`),
//! 3-column `diff_lightbox`, XSS escaping, zero active HTML/JS, WCAG 1.4.1
//! text+shape tags, and strict `NaturalPerson` punitive-term scrubbing.

use super::*;
use crate::arena_mechanics::{
    canonical_stress_deck, draw_stress_cards, evaluate_neighborhood_counts, WeightClass,
};
use crate::guidance_card::{
    build_diff_lightbox_manifest, GuidanceBootstrapMode, GuidanceCardModality,
    VisualGuidanceCard, VisualSimilarityReport,
};
use crate::scorecard::{
    evaluate_delivery_scorecard, CapabilityGateSummary, CapabilityMasteryLevel, LineItemStatus,
    ProjectContract, ProjectScope, ScorecardEvaluationInput, ScorecardLineItem,
};
use crate::slashes::SlashEvent;
use crate::types::{
    sha256_hex, ActorKind, ComplexityTier, SlashViolationClass, UnitTag, WorkProfileId,
};
use crate::work_rubrics::{
    default_profile, EvaluationSource, MetaDimensionScore, WorkProfileBlend, ALL_META_DIMENSIONS,
};

pub(super) const ACTIVE_CONTENT_NEEDLES: [&str; 13] = [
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

pub(super) const HUMAN_FORBIDDEN_WORDS: [&str; 11] = [
    "slash",
    "quarantine",
    "penalty",
    "penalize",
    "penalise",
    "disqualified",
    "punitive",
    "shame",
    "strike",
    "probation",
    "escrow",
];

pub(super) fn assert_zero_active_content(html: &str) {
    let lower = html.to_ascii_lowercase();
    for needle in ACTIVE_CONTENT_NEEDLES {
        assert!(
            !lower.contains(needle),
            "forbidden active HTML/JS token '{needle}' found in rendered HTML"
        );
    }
}

pub(super) fn assert_human_view_clean(html: &str) {
    assert_zero_active_content(html);
    let lower = html.to_ascii_lowercase();
    for word in HUMAN_FORBIDDEN_WORDS {
        assert!(
            !lower.contains(word),
            "forbidden punitive word '{word}' leaked into human view:\n{html}"
        );
    }
}

pub(super) fn sample_contract() -> ProjectContract {
    ProjectContract {
        contract_id: "contract-outback-ute".into(),
        title: "Outback Ute 1974".into(),
        project_scope: ProjectScope::SingleAsset,
        governs_entity: "urn:poiesis:outback-ute-1974".into(),
        complexity_tier: ComplexityTier::TierLHero,
        unit_tag: UnitTag::ProductionPointUnit,
        base_points_pool: 1_000,
        par_token_budget: 25_000,
        license_spdx: "CC-BY-NC-ND-4.0".into(),
        attribution_notice: "Copyright (c) 2027 Timothy Charles Holborn".into(),
        work_profile_blend: WorkProfileBlend::single(default_profile(WorkProfileId::Spatial3DModel))
            .unwrap(),
        min_capability_utilization_bps: 7_500,
        visual_guidance_required: false,
        locked_guidance_card_sha256: None,
        behavioral_suite_required: false,
        human_review_required: true,
    }
}

pub(super) fn sample_dim_scores(score_bps: u64) -> Vec<MetaDimensionScore> {
    ALL_META_DIMENSIONS
        .into_iter()
        .map(|d| MetaDimensionScore::new(d, score_bps, EvaluationSource::AutomatedProbe))
        .collect()
}

pub(super) fn sample_lightbox(pass: bool) -> crate::guidance_card::DiffLightboxManifest {
    let card_sha = sha256_hex(b"card-outback-ute");
    let art_sha = sha256_hex(b"artifact-outback-ute");
    let card = VisualGuidanceCard {
        card_id: "card-<script>ute</script>".into(),
        bootstrap_mode: GuidanceBootstrapMode::ReferenceDataset,
        modality: GuidanceCardModality::MultiViewOrthographic,
        locked_card_sha256: card_sha.clone(),
        min_visual_similarity_bps: 8_500,
        slices_enabled: true,
        oblique_relight_required: true,
        jittered_slice_required: true,
        steward_locked: true,
    };
    let report = VisualSimilarityReport {
        card_sha256: card_sha,
        artifact_sha256: art_sha,
        front_silhouette_iou_bps: if pass { 9_200 } else { 7_000 },
        multi_view_radiance_bps: if pass { 9_000 } else { 6_500 },
        oblique_relight_consistency_bps: if pass { 8_800 } else { 4_000 },
        jittered_slice_containment_passed: pass,
        slice_containment_passed: pass,
        tile_triage_passed: pass,
        inverted_normal_pixels: if pass { 0 } else { 12 },
        composite_bps: if pass { 9_010 } else { 5_925 },
    };
    build_diff_lightbox_manifest(&card, &report)
}

pub(super) fn build_sample_scorecard(
    actor: ActorKind,
    failing: bool,
    inject_punitive_xss: bool,
) -> crate::scorecard::DeliveryScorecard {
    let mut dims = sample_dim_scores(if failing { 6_500 } else { 9_200 });
    // Keep ethics at 10_000 when passing; drop to 8_000 when failing.
    dims[5] = MetaDimensionScore::new(
        crate::types::MetaDimensionId::EthicsAndRightsCompliance,
        if failing { 8_000 } else { 10_000 },
        EvaluationSource::AutomatedProbe,
    );
    let item_status = if failing {
        LineItemStatus::Fail
    } else {
        LineItemStatus::Pass
    };
    let mut slash_events = Vec::new();
    if failing && actor.is_slashable() {
        slash_events.push(SlashEvent {
            event_id: "sl-1".into(),
            attempt_id: "att-2".into(),
            actor: ActorKind::ModelProcessAgent,
            violation_class: SlashViolationClass::TargetArtDivergence,
            root_cause_key: "rc-1".into(),
            raw_penalty_pts: 80,
            quarantine_severe: false,
            evidence_digest_sha256: sha256_hex(b"slash-ev-1"),
        });
    }
    let delta_text = if inject_punitive_xss {
        "SLASH QUARANTINE PENALTY DISQUALIFIED <script>alert(1)</script>".into()
    } else {
        "Check oblique rim shading".into()
    };
    let diag_uri = if inject_punitive_xss {
        "javascript:alert(1)".into()
    } else {
        "artifacts/diff_lightbox.png".into()
    };
    let mut card = evaluate_delivery_scorecard(
        &ScorecardEvaluationInput {
            scorecard_id: if inject_punitive_xss {
                "sc-<script>xss</script>".into()
            } else {
                "sc-attempt-2".into()
            },
            contract: sample_contract(),
            attempt_number: 2,
            submitted_by: "contributor-1".into(),
            actor_kind: actor,
            claimed_complete: true,
            bound_artifact_sha256: sha256_hex(b"artifact-outback-ute"),
            objective_line_items: vec![ScorecardLineItem {
                requirement_id: "req-shell-01".into(),
                is_mandatory: true,
                status: item_status,
                offending_subpart_id: failing.then(|| "subpart-door-l".into()),
                delta_to_pass_text: Some(delta_text),
                remediation_action: Some("Refine hinge clearance".into()),
                diagnostic_artifact_uri: Some(diag_uri),
                steward_attestation_did: None,
            }],
            visual_verdict: None,
            behavioral_bundle: None,
            primary_dimension_scores: dims,
            secondary_dimension_scores: Vec::new(),
            capability_gate: CapabilityGateSummary {
                composite_bps: if failing { 5_200 } else { 9_400 },
                required_coverage_bps: if failing { 7_500 } else { 10_000 },
                forbidden_tool_bypass_count: u64::from(failing),
                dead_code_morphism_invocations: 0,
                unverified_missing_tool_claim: false,
                mastery_level: if failing {
                    CapabilityMasteryLevel::BypassedDisqualified
                } else {
                    CapabilityMasteryLevel::ExemplaryFullSynthMastery
                },
                bound_artifact_sha256: Some(sha256_hex(b"artifact-outback-ute")),
                coaching_tips: vec![
                    "Use SLASH QUARANTINE PENALTY DISQUALIFIED? No, try 8-view lightbox!".into(),
                    "Bind physical reflectance in .emf material".into(),
                    "Inspect cross-section slices before sign-off".into(),
                ],
            },
            pareto_bottleneck_bps: if failing { 6_000 } else { 9_100 },
            quality_mult_bps: if failing { 10_000 } else { 14_000 },
            efficiency_ratio_bps: 10_000,
            capped_bonus_pts: 120,
            slash_events,
        },
        None,
    )
    .unwrap();
    if inject_punitive_xss && !actor.is_slashable() {
        // Simulate hostile upstream leakage attempting to sneak slash labels into a human card.
        card.slash_labels = vec!["SLASH_INJECTED".into(), "QUARANTINE_INJECTED".into()];
    }
    card
}

#[test]
fn scrub_human_punitive_text_handles_mixed_case_and_utf8() {
    let raw = "SlAsH! QUARANTINE & penalty — DISQUALIFIED (escrow/token/bypass) café ✓";
    let scrubbed = scrub_human_punitive_text(raw);
    assert_human_view_clean(&scrubbed);
    assert!(scrubbed.contains("café ✓"));
    assert_eq!(text_for_actor("SLASH PENALTY", ActorKind::ModelProcessAgent), "SLASH PENALTY");
}

#[test]
fn arena_board_view_renders_komi_stress_deck_and_prosperity_pool() {
    let seed = sha256_hex(b"arena-seed-1");
    let cards = draw_stress_cards(&seed, 3).unwrap();
    assert_eq!(cards.len(), 3);
    assert!(canonical_stress_deck().len() >= 7);

    let komi_entries = vec![
        KomiEntryInput {
            participant_id: "edge-<script>local</script>".into(),
            actor: ActorKind::ModelProcessAgent,
            weight_class: WeightClass::Edge4GiB,
            raw_score_bps: 7_800,
            zero_egress_verified: true,
            glicko_rating_pts: Some(1_540),
            glicko_rd_pts: Some(62),
        },
        KomiEntryInput {
            participant_id: "cloud-spoof".into(),
            actor: ActorKind::ModelProcessAgent,
            weight_class: WeightClass::Edge4GiB,
            raw_score_bps: 7_800,
            zero_egress_verified: false,
            glicko_rating_pts: None,
            glicko_rd_pts: None,
        },
    ];
    let pools = vec![
        evaluate_neighborhood_counts("pool-complete", 3, 3).unwrap(),
        evaluate_neighborhood_counts("pool-verifying", 4, 2).unwrap(),
        evaluate_neighborhood_counts("pool-tiny", 2, 2).unwrap(),
    ];

    let view = build_arena_board_view(
        "Cotter <script>Arena</script>",
        ActorKind::NaturalPerson,
        &komi_entries,
        Some(seed),
        &cards,
        &pools,
    )
    .unwrap();
    assert_eq!(view.komi_rows[0].komi_handicap_bps, 1_200);
    assert_eq!(view.komi_rows[0].adjusted_score_bps, 9_000);
    assert_eq!(view.komi_rows[1].komi_handicap_bps, 0);
    assert_eq!(view.komi_rows[1].adjusted_score_bps, 7_800);
    assert!(view.prosperity_pools[0].neighborhood_complete);
    assert!(!view.prosperity_pools[1].neighborhood_complete);
    assert!(!view.prosperity_pools[2].neighborhood_complete);

    let html = render_arena_board_html(&view).unwrap();
    assert_human_view_clean(&html);
    assert!(html.contains("&lt;script&gt;Arena&lt;/script&gt;"));
    assert!(html.contains("&lt;script&gt;local&lt;/script&gt;"));
    for marker in [
        "[✓ ZERO-EGRESS VERIFIED]",
        "[○ UNVERIFIED: +0 KOMI]",
        "[◆ STRESS CARD]",
        "[✓ COMPLETE: &gt;= 3 VERIFIED]".replace("&gt;", ">").as_str(),
        "[◐ VERIFYING MEMBERS]",
        "[▲ BELOW MINIMUM (3)]",
    ] {
        let expected = marker;
        assert!(html.contains(expected), "missing board marker '{expected}'");
    }
}

#[test]
fn scorecard_progressive_disclosure_and_human_punitive_scrubbing() {
    let sc = build_sample_scorecard(ActorKind::NaturalPerson, true, true);
    let lb = sample_lightbox(false);

    // Level 0: 3 calm cards, collapsible <details>, no Level1 tables or Level2 ledger.
    let v0 = build_scorecard_view(&sc, Some(&lb), DisclosureLevel::Level0_Intent);
    assert!(v0.slash_labels.is_empty());
    let h0 = render_scorecard_html(&v0).unwrap();
    assert_human_view_clean(&h0);
    assert!(h0.contains("scorecard-level0"));
    assert!(h0.contains("<details><summary>Try Next in Synth</summary>"));
    assert!(h0.contains("[▲ REWORK SUGGESTED]"));
    assert!(h0.contains("[◐ TOOLKIT GROWTH OPPORTUNITY]"));
    assert!(h0.contains("&lt;script&gt;xss&lt;/script&gt;"));
    assert!(!h0.contains("Requirement Line Items"));
    assert!(!h0.contains("Level 2 — Exact Ledger"));

    // Level 1: adds gates, line items (with unsafe URI blocked), and 3-col diff_lightbox.
    let v1 = build_scorecard_view(&sc, Some(&lb), DisclosureLevel::Level1_Craft);
    let h1 = render_scorecard_html(&v1).unwrap();
    assert_human_view_clean(&h1);
    assert!(h1.contains("Gate Summary"));
    assert!(h1.contains("Requirement Line Items"));
    assert!(h1.contains("[▲ OMITTED: UNSAFE URI]"));
    assert!(h1.contains("Column 1 — Target"));
    assert!(h1.contains("Column 2 — Actual"));
    assert!(h1.contains("Column 3 — Diff"));
    assert!(h1.contains("&lt;script&gt;ute&lt;/script&gt;"));
    assert!(!h1.contains("Level 2 — Exact Ledger"));

    // Level 2 for NaturalPerson: exact bps & digests, STILL zero punitive terms or escrow.
    let v2 = build_scorecard_view(&sc, Some(&lb), DisclosureLevel::Level2_Ledger);
    let h2 = render_scorecard_html(&v2).unwrap();
    assert_human_view_clean(&h2);
    assert!(h2.contains("Level 2 — Exact Ledger"));
    assert!(h2.contains("ProductionPointUnit"));
    assert!(h2.contains("/ 10,000 bps"));
    assert!(!h2.contains("SLASH_INJECTED"));
    assert!(!h2.contains("QUARANTINE_INJECTED"));
}

#[test]
fn scorecard_ai_level2_shows_exact_status_badges_escrow_and_slashes() {
    let sc = build_sample_scorecard(ActorKind::ModelProcessAgent, true, false);
    let lb = sample_lightbox(false);
    let v2 = build_scorecard_view(&sc, Some(&lb), DisclosureLevel::Level2_Ledger);
    let html = render_scorecard_html(&v2).unwrap();
    assert_zero_active_content(&html);
    assert!(html.contains("[✕ FAILED — REWORK REQUIRED]"));
    assert!(html.contains("[✕ FAIL]"));
    assert!(html.contains("[✕ BYPASSED]"));
    assert!(html.contains("Escrow Split (40/60)"));
    assert!(html.contains("Slash Summary"));
    assert!(html.contains("Total slashed: 80 pts"));
    assert!(html.contains("TargetArtDivergence"));
}

#[test]
fn deserialized_hostile_safe_uri_and_mutated_human_text_are_neutralized() {
    let sc = build_sample_scorecard(ActorKind::NaturalPerson, false, false);
    let base = build_scorecard_view(&sc, None, DisclosureLevel::Level2_Ledger);

    // Valid relative URI emits inert <code> rather than <a href>.
    let ok_html = render_scorecard_html(&base).unwrap();
    assert_human_view_clean(&ok_html);
    assert!(ok_html.contains("<code>artifacts/diff_lightbox.png</code>"));
    assert!(!ok_html.contains("<a href"));

    // Deserialized/mutated hostile safe_uri payloads (FINAL-SC-01).
    let base_json = serde_json::to_string(&base).unwrap();
    let hostile_payloads = [
        "javascript:alert(1)",
        "\" onclick=\"alert(1)",
        "\"><script>alert(1)</script><a href=\"",
        "vbscript:msgbox(1)",
        "data:text/html,<script>alert(1)</script>",
        "http://evil.example/x",
        "//evil.example/x",
        "https://example.org/../secret",
        "artifacts\\evil.png",
    ];
    for payload in hostile_payloads {
        let mut mutated: DeliveryScorecardView = serde_json::from_str(&base_json).unwrap();
        mutated.line_items[0].diagnostic_artifact_uri = Some("artifacts/ok.png".into());
        mutated.line_items[0].safe_uri = Some(payload.into());
        let html = render_scorecard_html(&mutated).unwrap();
        assert_human_view_clean(&html);
        assert!(!html.contains("<a href"), "raw <a href emitted for {payload}");
        assert!(html.contains("[▲ OMITTED: UNSAFE URI]"), "expected omit for {payload}");
    }

    // Matching hostile diagnostic_artifact_uri + safe_uri and orphan safe_uri fail closed.
    let mut both_bad: DeliveryScorecardView = serde_json::from_str(&base_json).unwrap();
    both_bad.line_items[0].diagnostic_artifact_uri = Some("https://example.org/../secret".into());
    both_bad.line_items[0].safe_uri = Some("https://example.org/../secret".into());
    assert!(render_scorecard_html(&both_bad).unwrap().contains("[▲ OMITTED: UNSAFE URI]"));

    let mut orphan: DeliveryScorecardView = serde_json::from_str(&base_json).unwrap();
    orphan.line_items[0].diagnostic_artifact_uri = None;
    orphan.line_items[0].safe_uri = Some("javascript:alert(1)".into());
    let orphan_html = render_scorecard_html(&orphan).unwrap();
    assert_human_view_clean(&orphan_html);
    assert!(orphan_html.contains("[▲ OMITTED: UNSAFE URI]"));

    // Valid URI containing '&' matches cached escaped safe_uri without double-escaping.
    let mut amp: DeliveryScorecardView = serde_json::from_str(&base_json).unwrap();
    amp.line_items[0].diagnostic_artifact_uri = Some("https://example.org/a?x=1&y=2".into());
    amp.line_items[0].safe_uri = Some("https://example.org/a?x=1&amp;y=2".into());
    let amp_html = render_scorecard_html(&amp).unwrap();
    assert_human_view_clean(&amp_html);
    assert!(amp_html.contains("<code>https://example.org/a?x=1&amp;y=2</code>"));

    // Mutated NaturalPerson prose fields & badges scrubbed/escaped at render time (FINAL-SC-02).
    let mut punitive: DeliveryScorecardView = serde_json::from_str(&base_json).unwrap();
    let poison = "SLASH QUARANTINE PENALTY <script>alert(1)</script>";
    punitive.scorecard_id = poison.into();
    punitive.project_contract_id = poison.into();
    punitive.human_review_status = poison.into();
    punitive.delivery_bottleneck_axis = poison.into();
    punitive.verdict_badge = poison.into();
    punitive.verdict_css = "\" onclick=\"alert(1)".into();
    punitive.coaching_hints = vec![poison.into()];
    punitive.line_items[0].requirement_id = poison.into();
    punitive.line_items[0].status_badge = poison.into();
    punitive.line_items[0].status_css = "\" onclick=\"alert(1)".into();
    punitive.line_items[0].delta_to_pass_text = Some(poison.into());
    punitive.line_items[0].remediation_action = Some(poison.into());
    punitive.slash_labels = vec!["SLASH_INJECTED".into()];
    let p_html = render_scorecard_html(&punitive).unwrap();
    assert_human_view_clean(&p_html);
    assert!(!p_html.contains("<a href"));
    assert!(p_html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
}
