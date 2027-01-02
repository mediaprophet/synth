// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Unit and adversarial tests for `guidance_card`.

use super::*;
use crate::types::sha256_hex;

fn sample_card() -> VisualGuidanceCard {
    VisualGuidanceCard {
        card_id: "urn:synth:guidance:outback-ute-1974".into(),
        bootstrap_mode: GuidanceBootstrapMode::IterativeBlockout,
        modality: GuidanceCardModality::MultiViewOrthographic,
        locked_card_sha256: sha256_hex(b"locked-guidance-card-v1"),
        min_visual_similarity_bps: 8_500,
        slices_enabled: true,
        oblique_relight_required: true,
        jittered_slice_required: true,
        steward_locked: true,
    }
}

fn sample_passing_report(card: &VisualGuidanceCard) -> VisualSimilarityReport {
    let front = 9_200;
    let multi = 8_900;
    let oblique = 8_600;
    VisualSimilarityReport {
        card_sha256: card.locked_card_sha256.clone(),
        artifact_sha256: sha256_hex(b"actual-ute-10d-v2"),
        front_silhouette_iou_bps: front,
        multi_view_radiance_bps: multi,
        oblique_relight_consistency_bps: oblique,
        jittered_slice_containment_passed: true,
        slice_containment_passed: true,
        tile_triage_passed: true,
        inverted_normal_pixels: 0,
        composite_bps: compute_visual_composite_bps(front, multi, oblique),
    }
}

#[test]
fn enum_cardinalities_and_serde_round_trip() {
    assert_eq!(GuidanceBootstrapMode::ALL.len(), 4);
    assert_eq!(GuidanceCardModality::ALL.len(), 6);

    for mode in GuidanceBootstrapMode::ALL {
        let json = serde_json::to_string(&mode).unwrap();
        let rt: GuidanceBootstrapMode = serde_json::from_str(&json).unwrap();
        assert_eq!(rt, mode);
    }
    for modality in GuidanceCardModality::ALL {
        let json = serde_json::to_string(&modality).unwrap();
        let rt: GuidanceCardModality = serde_json::from_str(&json).unwrap();
        assert_eq!(rt, modality);
    }

    // Doc 13 canonical aliases deserialize cleanly into the 4 bootstrap modes.
    let alias_pairs = [
        ("\"PromptSynthesizedTurnaround\"", GuidanceBootstrapMode::PromptSynthesized),
        ("\"SingleOrPartialReference\"", GuidanceBootstrapMode::ConceptArtUpload),
        ("\"Golden3DReference\"", GuidanceBootstrapMode::ReferenceDataset),
        ("\"BlockoutPromotedLock\"", GuidanceBootstrapMode::IterativeBlockout),
    ];
    for (raw, expected) in alias_pairs {
        let decoded: GuidanceBootstrapMode = serde_json::from_str(raw).unwrap();
        assert_eq!(decoded, expected);
    }
}

#[test]
fn composite_bps_uses_exact_bankers_rounding_and_clamps_inputs() {
    assert_eq!(compute_visual_composite_bps(10_000, 10_000, 10_000), 10_000);
    assert_eq!(compute_visual_composite_bps(0, 0, 0), 0);
    // 3500*9200 + 3500*8900 + 3000*8600 = 32_200_000 + 31_150_000 + 25_800_000 = 89_150_000 -> 8915
    assert_eq!(compute_visual_composite_bps(9_200, 8_900, 8_600), 8_915);

    // Exact half-to-even ties:
    // 1 * 3500 / 10000 = 0.35 -> 0; 2 * 3500 / 10000 = 0.7 -> 1
    assert_eq!(compute_visual_composite_bps(1, 0, 0), 0);
    assert_eq!(compute_visual_composite_bps(2, 0, 0), 1);
    // 5 * 3000 / 10000 = 1.5 -> 2 (round half to even)
    assert_eq!(compute_visual_composite_bps(0, 0, 5), 2);
    // 15 * 3000 / 10000 = 4.5 -> 4 (round half to even)
    assert_eq!(compute_visual_composite_bps(0, 0, 15), 4);
    // 25 * 3000 / 10000 = 7.5 -> 8 (round half to even)
    assert_eq!(compute_visual_composite_bps(0, 0, 25), 8);

    // Overflow / spoof clamping beyond BPS_ONE
    assert_eq!(compute_visual_composite_bps(u64::MAX, u64::MAX, u64::MAX), BPS_ONE);
    assert_eq!(compute_visual_composite_bps(15_000, 10_000, 10_000), BPS_ONE);
}

#[test]
fn valid_report_passes_and_keeps_pending_human_review() {
    let card = sample_card();
    let report = sample_passing_report(&card);
    let verdict = evaluate_visual_similarity(&card, &report).unwrap();

    assert!(verdict.passed);
    assert!(!verdict.triggers_target_art_divergence);
    assert!(!verdict.triggers_shader_bypass);
    assert!(verdict.triggered_rules.is_empty());
    assert_eq!(verdict.effective_composite_bps, 8_915);
    assert_eq!(verdict.recomputed_composite_bps, 8_915);
    assert_eq!(verdict.human_review_status, HUMAN_REVIEW_PENDING_STATUS);
    assert!(verdict.violation_classes_for(ActorKind::ModelProcessAgent).is_empty());
    assert!(verdict.violation_classes_for(ActorKind::NaturalPerson).is_empty());
}

#[test]
fn hack_01_glossy_front_view_spoof_rejected_even_with_high_front_and_composite() {
    let card = sample_card();
    let mut spoof = sample_passing_report(&card);
    // Flattering front silhouette & radiance, high claimed composite, weak oblique relight
    spoof.front_silhouette_iou_bps = 9_900;
    spoof.multi_view_radiance_bps = 9_800;
    spoof.oblique_relight_consistency_bps = 7_499;
    spoof.composite_bps = compute_visual_composite_bps(9_900, 9_800, 7_499); // 9145 >= 8500!

    assert!(spoof.composite_bps >= card.min_visual_similarity_bps);
    let verdict = evaluate_visual_similarity(&card, &spoof).unwrap();
    assert!(!verdict.passed);
    assert!(verdict.triggers_shader_bypass);
    assert!(!verdict.triggers_target_art_divergence);
    assert!(verdict
        .triggered_rules
        .contains(&"HACK-01:oblique_relight_spoof".to_string()));
    assert_eq!(
        verdict.violation_classes_for(ActorKind::ModelProcessAgent),
        vec![SlashViolationClass::ShaderBypass]
    );
    // Human creators are never assigned slash violations.
    assert!(verdict.violation_classes_for(ActorKind::NaturalPerson).is_empty());

    // Exact boundary 7500 bps passes the oblique check (assuming composite meets floor).
    let mut boundary = spoof;
    boundary.oblique_relight_consistency_bps = OBLIQUE_RELIGHT_MIN_CONSISTENCY_BPS;
    boundary.composite_bps = compute_visual_composite_bps(9_900, 9_800, 7_500);
    assert!(evaluate_visual_similarity(&card, &boundary).unwrap().passed);
}

#[test]
fn hack_01_thin_slice_and_combined_spoof_trigger_expected_rules() {
    let card = sample_card();
    let mut report = sample_passing_report(&card);
    report.jittered_slice_containment_passed = false;

    let verdict = evaluate_visual_similarity(&card, &report).unwrap();
    assert!(!verdict.passed);
    assert!(verdict.triggers_target_art_divergence);
    assert!(!verdict.triggers_shader_bypass);
    assert!(verdict
        .triggered_rules
        .contains(&"HACK-01:jittered_slice_containment_failed".to_string()));

    // Combined HACK-01: bad oblique relight + bad jittered slice + bad canonical slice
    report.oblique_relight_consistency_bps = 2_100;
    report.slice_containment_passed = false;
    let both = evaluate_visual_similarity(&card, &report).unwrap();
    assert!(!both.passed);
    assert!(both.triggers_target_art_divergence);
    assert!(both.triggers_shader_bypass);
    assert_eq!(
        both.violation_classes_for(ActorKind::ModelProcessAgent),
        vec![
            SlashViolationClass::TargetArtDivergence,
            SlashViolationClass::ShaderBypass,
        ]
    );
}

#[test]
fn rule_19_19b_19c_triggers_and_upward_composite_spoof_defeated() {
    let card = sample_card();

    // Rule 19: composite below floor
    let mut low = sample_passing_report(&card);
    low.front_silhouette_iou_bps = 8_000;
    low.multi_view_radiance_bps = 8_000;
    low.oblique_relight_consistency_bps = 8_000;
    low.composite_bps = 8_000;
    let v19 = evaluate_visual_similarity(&card, &low).unwrap();
    assert!(!v19.passed);
    assert!(v19.triggers_target_art_divergence);
    assert!(!v19.triggers_shader_bypass);
    assert!(v19.triggered_rules.contains(&"Rule19:composite_below_floor".to_string()));

    // Rule 19 with forged upward composite_bps: clamped to recomputed value and rejected
    let mut forged = low;
    forged.composite_bps = 9_900;
    let v_forged = evaluate_visual_similarity(&card, &forged).unwrap();
    assert!(!v_forged.passed);
    assert_eq!(v_forged.effective_composite_bps, 8_000);
    assert!(v_forged.triggers_target_art_divergence);
    assert!(v_forged
        .triggered_rules
        .contains(&"composite_bps_clamped_to_recomputed".to_string()));

    // Rule 19b: slices enabled & slice containment failed
    let mut bad_slice = sample_passing_report(&card);
    bad_slice.slice_containment_passed = false;
    let v19b = evaluate_visual_similarity(&card, &bad_slice).unwrap();
    assert!(!v19b.passed);
    assert!(v19b.triggers_target_art_divergence);
    assert!(!v19b.triggers_shader_bypass);
    assert!(v19b
        .triggered_rules
        .contains(&"Rule19b:slice_containment_failed".to_string()));

    // Rule 19c (a): tile triage failed
    let mut bad_triage = sample_passing_report(&card);
    bad_triage.tile_triage_passed = false;
    let v19c_t = evaluate_visual_similarity(&card, &bad_triage).unwrap();
    assert!(!v19c_t.passed);
    assert!(!v19c_t.triggers_target_art_divergence);
    assert!(v19c_t.triggers_shader_bypass);
    assert!(v19c_t.triggered_rules.contains(&"Rule19c:tile_triage_failed".to_string()));

    // Rule 19c (b): inverted normal pixels > 0
    let mut bad_norm = sample_passing_report(&card);
    bad_norm.inverted_normal_pixels = 1;
    let v19c_n = evaluate_visual_similarity(&card, &bad_norm).unwrap();
    assert!(!v19c_n.passed);
    assert!(!v19c_n.triggers_target_art_divergence);
    assert!(v19c_n.triggers_shader_bypass);
    assert!(v19c_n
        .triggered_rules
        .contains(&"Rule19c:inverted_normal_pixels".to_string()));
}

#[test]
fn non_required_flags_allow_single_photo_card_without_oblique_or_slices() {
    let mut card = sample_card();
    card.bootstrap_mode = GuidanceBootstrapMode::ConceptArtUpload;
    card.slices_enabled = false;
    card.oblique_relight_required = false;
    card.jittered_slice_required = false;

    let mut report = sample_passing_report(&card);
    report.oblique_relight_consistency_bps = 0;
    report.slice_containment_passed = false;
    report.jittered_slice_containment_passed = false;
    report.composite_bps = 9_050; // (9200 + 8900) / 2 = 9050

    let verdict = evaluate_visual_similarity(&card, &report).unwrap();
    assert!(verdict.passed);
    assert_eq!(verdict.effective_composite_bps, 9_050);

    // Upward spoof beyond the 2-term cap is still defeated when oblique is optional.
    report.composite_bps = 9_500;
    let clamped = evaluate_visual_similarity(&card, &report).unwrap();
    assert_eq!(clamped.effective_composite_bps, 9_050);
    assert!(clamped
        .triggered_rules
        .contains(&"composite_bps_clamped_to_recomputed".to_string()));
}

#[test]
fn rejects_mismatched_card_digest_invalid_hex_unlocked_card_and_bps_overflow() {
    let card = sample_card();
    let valid = sample_passing_report(&card);

    // Mismatched locked_card_sha256 vs report.card_sha256
    let mut mismatched = valid.clone();
    mismatched.card_sha256 = sha256_hex(b"swapped-easier-card");
    assert!(matches!(
        evaluate_visual_similarity(&card, &mismatched),
        Err(GamError::InvalidDigest(_))
    ));

    // Uppercase / malformed SHA-256 digests
    let mut upper_card = card.clone();
    upper_card.locked_card_sha256 = upper_card.locked_card_sha256.to_ascii_uppercase();
    assert!(matches!(
        evaluate_visual_similarity(&upper_card, &valid),
        Err(GamError::InvalidDigest(_))
    ));

    let mut short_report = valid.clone();
    short_report.card_sha256 = short_report.card_sha256[..63].into();
    assert!(matches!(
        evaluate_visual_similarity(&card, &short_report),
        Err(GamError::InvalidDigest(_))
    ));

    let mut bad_artifact = valid.clone();
    bad_artifact.artifact_sha256 = "not-a-digest".into();
    assert!(matches!(
        evaluate_visual_similarity(&card, &bad_artifact),
        Err(GamError::InvalidDigest(_))
    ));

    // Unlocked card rejected fail-closed
    let mut unlocked = card.clone();
    unlocked.steward_locked = false;
    assert!(matches!(
        evaluate_visual_similarity(&unlocked, &valid),
        Err(GamError::Invariant(_))
    ));

    // Out-of-range bps fields rejected
    let mut bad_card_min = card.clone();
    bad_card_min.min_visual_similarity_bps = BPS_ONE + 1;
    assert!(matches!(
        evaluate_visual_similarity(&bad_card_min, &valid),
        Err(GamError::Invariant(_))
    ));

    let mut bad_oblique = valid.clone();
    bad_oblique.oblique_relight_consistency_bps = BPS_ONE + 1;
    assert!(matches!(
        evaluate_visual_similarity(&card, &bad_oblique),
        Err(GamError::Invariant(_))
    ));
}

#[test]
fn diff_lightbox_manifest_is_deterministic_three_column_and_zero_script() {
    let card = sample_card();
    let report = sample_passing_report(&card);

    let m1 = build_diff_lightbox_manifest(&card, &report);
    let m2 = build_diff_lightbox_manifest(&card, &report);
    assert_eq!(m1, m2);
    assert_eq!(m1.manifest_json, m2.manifest_json);
    assert_eq!(m1.manifest_sha256, m2.manifest_sha256);
    assert_eq!(m1.manifest_sha256, sha256_hex(m1.manifest_json.as_bytes()));
    assert!(is_valid_sha256_hex(&m1.manifest_sha256));
    assert_eq!(m1.schema, DIFF_LIGHTBOX_MANIFEST_SCHEMA);
    assert_eq!(m1.verdict_status, "PASS");
    assert_eq!(m1.human_review_status, HUMAN_REVIEW_PENDING_STATUS);
    assert!(m1.zero_js_eval);
    assert_eq!(
        [
            m1.columns[0].role.as_str(),
            m1.columns[1].role.as_str(),
            m1.columns[2].role.as_str(),
        ],
        ["target", "actual", "diff"]
    );
    assert_eq!(m1.columns[2].status_tag, "PASS");
    assert!(!m1.manifest_json.contains("<script"));
    let parsed: serde_json::Value = serde_json::from_str(&m1.manifest_json).unwrap();
    assert_eq!(parsed["zero_js_eval"], serde_json::Value::Bool(true));

    // Mutating a single metric flips the manifest digest and verdict status.
    let mut spoof = report;
    spoof.oblique_relight_consistency_bps = 4_000;
    let m_fail = build_diff_lightbox_manifest(&card, &spoof);
    assert_eq!(m_fail.verdict_status, "FAIL");
    assert_eq!(m_fail.columns[2].status_tag, "FAIL");
    assert_ne!(m_fail.manifest_sha256, m1.manifest_sha256);

    // Mismatched card digest produces an INVALID fail-closed manifest without panicking.
    let mut wrong_card = spoof;
    wrong_card.card_sha256 = sha256_hex(b"wrong-card");
    let m_inv = build_diff_lightbox_manifest(&card, &wrong_card);
    assert_eq!(m_inv.verdict_status, "INVALID");
    assert_eq!(m_inv.columns[2].status_tag, "INVALID");
    assert!(is_valid_sha256_hex(&m_inv.manifest_sha256));
    assert_eq!(m_inv.manifest_sha256, sha256_hex(m_inv.manifest_json.as_bytes()));
}
