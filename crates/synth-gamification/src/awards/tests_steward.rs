// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Tests for QECP-87 Steward Commendations, natural-person revocation safety,
//! AI-only warning markers, league governance, repeatability, and adapters.

use super::tests::{base_award, base_ctx};
use super::*;
use crate::adapters::parity_harding::{HardingReport, Parity4ViewReport};
use crate::adapters::target_art::TargetArtParityReport;
use crate::proof_bundle::DeterministicProofBundle;
use crate::types::{sha256_hex, ActorKind, AwardTier, GamError, UnitTag};

struct MockQecp87Verifier {
    ed25519_ok: bool,
    ml_dsa_87_ok: bool,
    expected_digest: Option<String>,
}

impl StewardSignatureVerifier for MockQecp87Verifier {
    fn verify_qecp87(
        &self,
        _steward_did: &str,
        payload_digest_sha256: &str,
        _qecp87_sig_hex: &str,
    ) -> Result<Qecp87SignaturePresence, GamError> {
        if let Some(exp) = &self.expected_digest {
            if exp != payload_digest_sha256 {
                return Err(GamError::InvalidDigest("payload digest mismatch".into()));
            }
        }
        Ok(Qecp87SignaturePresence {
            ed25519_present_and_valid: self.ed25519_ok,
            ml_dsa_87_present_and_valid: self.ml_dsa_87_ok,
        })
    }
}

#[test]
fn qecp87_steward_commendation_blocks_ai_self_and_partial_sigs() {
    let mut award = base_award(
        "living-steward",
        AwardArchetype::StewardCommendation,
        AwardTier::StewardOrCampaign,
        200,
    );
    award.recipient_kind = RecipientKind::NaturalPerson;
    award.revocable_on_regression = false;
    award.criteria.require_human_steward_signature = true;

    let def_digest = award.definition_digest_sha256().unwrap();
    let expected_payload = steward_commendation_payload_digest(
        &def_digest,
        "did:qi:steward-alice",
        "did:qi:artisan-bob",
        "Exceptional ecological rigor",
        None,
        1_800_000_123,
    );
    let base_req = StewardCommendationRequest {
        grant_id: "sc-1".into(),
        award,
        unit_tag: UnitTag::ProductionPointUnit,
        steward_actor: ActorKind::NaturalPerson,
        steward_did: "did:qi:steward-alice".into(),
        recipient_id: "did:qi:artisan-bob".into(),
        recipient_actor: ActorKind::NaturalPerson,
        rationale: "Exceptional ecological rigor".into(),
        supporting_artifact_sha256: None,
        qecp87_sig_hex: "deadbeef01020304".into(),
        objective_base_points: None,
        prior_bundle_awarded_pts: 0,
        prior_league_delta_bonus_pts: 0,
        timestamp_unix: 1_800_000_123,
    };
    let ok_verifier = MockQecp87Verifier {
        ed25519_ok: true,
        ml_dsa_87_ok: true,
        expected_digest: Some(expected_payload),
    };

    let mut grant = grant_steward_commendation(&base_req, &ok_verifier).unwrap();
    assert_eq!(grant.points_awarded, 200);
    verify_grant_issuance_receipt(&grant).unwrap();

    // AI steward rejected.
    let mut ai_req = base_req.clone();
    ai_req.steward_actor = ActorKind::ModelProcessAgent;
    assert!(matches!(
        grant_steward_commendation(&ai_req, &ok_verifier),
        Err(GamError::HumanProtectionViolation(_))
    ));

    // Self-commendation rejected (case-insensitive).
    let mut self_req = base_req.clone();
    self_req.recipient_id = "DID:QI:STEWARD-ALICE".into();
    assert!(matches!(
        grant_steward_commendation(&self_req, &ok_verifier),
        Err(GamError::Invariant(_))
    ));

    // Missing Ed25519 or ML-DSA-87 component rejected fail-closed.
    let no_ed = MockQecp87Verifier { ed25519_ok: false, ml_dsa_87_ok: true, expected_digest: None };
    let no_pq = MockQecp87Verifier { ed25519_ok: true, ml_dsa_87_ok: false, expected_digest: None };
    assert!(matches!(grant_steward_commendation(&base_req, &no_ed), Err(GamError::Invariant(_))));
    assert!(matches!(grant_steward_commendation(&base_req, &no_pq), Err(GamError::Invariant(_))));

    // Unit-conflation firewall enforced.
    let mut bad_unit = base_req;
    bad_unit.unit_tag = UnitTag::FiduciarySettlementUnit;
    assert!(matches!(
        grant_steward_commendation(&bad_unit, &ok_verifier),
        Err(GamError::UnitConflationViolation(_))
    ));

    // NaturalPerson revocation via StewardWithdrawal keeps points_clawed_back == 0; AI withdrawal rejected.
    assert!(matches!(
        revoke_award(
            &mut grant,
            "rev-ai",
            RevocationKind::StewardWithdrawal,
            &sha256_hex(b"bad"),
            "AI attempt",
            "did:qi:ai",
            ActorKind::ModelProcessAgent,
            1_800_000_999,
        ),
        Err(GamError::HumanProtectionViolation(_))
    ));
    let rev = revoke_award(
        &mut grant,
        "rev-human-1",
        RevocationKind::StewardWithdrawal,
        &sha256_hex(b"withdrawal-nquin"),
        "Issued on superseded draft",
        "did:qi:steward-alice",
        ActorKind::NaturalPerson,
        1_800_000_999,
    )
    .unwrap();
    assert_eq!(rev.points_clawed_back, 0);
    verify_revocation_against_grant(&grant, &rev).unwrap();
    grant.points_awarded = 201;
    assert!(matches!(verify_grant_issuance_receipt(&grant), Err(GamError::InvalidDigest(_))));
}

#[test]
fn warning_markers_league_governance_repeatability_and_adapters() {
    let human_marker = AgentWarningMarker {
        marker_id: "w1".into(),
        target_id: "did:qi:alice".into(),
        target_actor: ActorKind::NaturalPerson,
        marker_code: "ShaderBypassWarning".into(),
        evidence_digest_sha256: sha256_hex(b"ev"),
    };
    assert!(matches!(
        validate_warning_marker_target(&human_marker),
        Err(GamError::HumanProtectionViolation(_))
    ));
    let mut ai_marker = human_marker;
    ai_marker.target_actor = ActorKind::ModelProcessAgent;
    assert!(validate_warning_marker_target(&ai_marker).is_ok());

    // Repeatable bounds strictly 1..=25.
    let mut rep = base_award("rep-1", AwardArchetype::MetricThreshold, AwardTier::Bronze, 20);
    rep.repeatable = true;
    rep.max_grants_per_recipient = Some(26);
    assert!(rep.validate().is_err());
    rep.max_grants_per_recipient = Some(25);
    assert!(rep.validate().is_ok());

    // EcosystemLeague governance requires ratified policy digest and independent steward DID.
    let mut eco = base_award("eco-1", AwardArchetype::MetricThreshold, AwardTier::Gold, 100);
    eco.scope = AwardScope::EcosystemLeague;
    assert!(eco.validate().is_err());
    eco.ratified_policy_digest = Some(sha256_hex(b"policy"));
    eco.ecosystem_steward_did = Some("did:qi:project-steward".into());
    assert!(eco.validate().is_err());
    eco.ecosystem_steward_did = Some("did:qi:ecosystem-steward".into());
    assert!(eco.validate().is_ok());

    // Adapter metric ingestion helpers feed straight into criterion evaluation.
    let mut ctx = base_ctx();
    let bundle = DeterministicProofBundle {
        holo_v2_section_present: true,
        raymarch_max_steps: Some(16),
        ring_budget_utilization_bps: Some(4_500),
        zero_js_eval: true,
        ..Default::default()
    };
    let ta = TargetArtParityReport {
        target_pack_sha256: sha256_hex(b"tp"),
        actual_artifact_sha256: sha256_hex(b"aa"),
        silhouette_iou_bps: 9_600,
        radiance_parity_bps: 9_100,
        color_delta_e2000_milli: 900,
        views_checked: 4,
        passed: true,
    };
    let harding = HardingReport {
        general_flash_peak_milli_hz: 1_500,
        red_flash_peak_milli_hz: 1_200,
        luminance_jump_bps: 500,
        cut_exposure_jump_milli_ev: 300,
    };
    let parity = Parity4ViewReport {
        artifact_sha256: sha256_hex(b"aa"),
        ml_dsa_65_sig_valid: true,
        views_matched: 4,
        max_pixel_diff_lsb: 1,
    };
    insert_bundle_metrics(&mut ctx.metrics, &bundle);
    insert_target_art_metrics(&mut ctx.metrics, &ta);
    insert_parity_harding_metrics(&mut ctx.metrics, &harding, &parity);

    let mut combined = base_award("combo", AwardArchetype::MetricThreshold, AwardTier::Platinum, 120);
    combined.criteria.all_of = vec![
        MetricClause { metric: "raymarchMaxSteps".into(), op: CriteriaOp::Lte, value: MetricValue::U64(16) },
        MetricClause { metric: "minSilhouetteIouBps".into(), op: CriteriaOp::Gte, value: MetricValue::U64(9_500) },
        MetricClause { metric: "generalFlashPeakMilliHz".into(), op: CriteriaOp::Lt, value: MetricValue::U64(2_000) },
        MetricClause { metric: "mldsa65Signed".into(), op: CriteriaOp::Eq, value: MetricValue::Bool(true) },
    ];
    assert!(evaluate_award_criteria(&combined, &ctx).unwrap());
}

#[test]
fn w3_awd_02_ecosystem_league_steward_binding_and_eval_checks() {
    let mut eco_auto = base_award("eco-auto", AwardArchetype::MetricThreshold, AwardTier::Gold, 100);
    eco_auto.scope = AwardScope::EcosystemLeague;
    eco_auto.ratified_policy_digest = Some(sha256_hex(b"policy-eco"));
    eco_auto.criteria.all_of = vec![MetricClause {
        metric: "ok".into(),
        op: CriteriaOp::Eq,
        value: MetricValue::Bool(true),
    }];
    let mut ctx = base_ctx();
    ctx.metrics.insert("ok".into(), MetricValue::Bool(true));
    ctx.objective_base_points = Some(200);

    // Empty or author-equal ecosystem_steward_did fails closed during evaluation and grant.
    eco_auto.ecosystem_steward_did = Some("   ".into());
    assert!(matches!(evaluate_award_criteria(&eco_auto, &ctx), Err(GamError::Invariant(_))));
    assert!(matches!(evaluate_and_grant_award("ge-1", &eco_auto, &ctx, None), Err(GamError::Invariant(_))));
    eco_auto.ecosystem_steward_did = Some("DID:QI:PROJECT-STEWARD".into());
    assert!(matches!(evaluate_award_criteria(&eco_auto, &ctx), Err(GamError::Invariant(_))));
    eco_auto.ecosystem_steward_did = Some("did:qi:ecosystem-steward".into());
    assert!(evaluate_and_grant_award("ge-2", &eco_auto, &ctx, None).unwrap().is_some());

    // StewardCommendation in EcosystemLeague binds signer DID to ecosystem_steward_did.
    let mut eco_sc = base_award(
        "eco-commendation",
        AwardArchetype::StewardCommendation,
        AwardTier::StewardOrCampaign,
        50,
    );
    eco_sc.scope = AwardScope::EcosystemLeague;
    eco_sc.ratified_policy_digest = Some(sha256_hex(b"policy-sc"));
    eco_sc.ecosystem_steward_did = Some("  DID:QI:Ecosystem-Steward  ".into());
    eco_sc.criteria.require_human_steward_signature = true;

    let ok_verifier = MockQecp87Verifier {
        ed25519_ok: true,
        ml_dsa_87_ok: true,
        expected_digest: None,
    };
    let mut req = StewardCommendationRequest {
        grant_id: "sc-eco-1".into(),
        award: eco_sc,
        unit_tag: UnitTag::ProductionPointUnit,
        steward_actor: ActorKind::NaturalPerson,
        steward_did: "did:qi:other-steward".into(),
        recipient_id: "did:qi:artisan-bob".into(),
        recipient_actor: ActorKind::NaturalPerson,
        rationale: "League distinction review".into(),
        supporting_artifact_sha256: None,
        qecp87_sig_hex: "01020304".into(),
        objective_base_points: Some(200),
        prior_bundle_awarded_pts: 0,
        prior_league_delta_bonus_pts: 0,
        timestamp_unix: 1_800_000_200,
    };
    assert!(matches!(grant_steward_commendation(&req, &ok_verifier), Err(GamError::Invariant(_))));
    req.steward_did = "did:qi:project-steward".into();
    assert!(matches!(grant_steward_commendation(&req, &ok_verifier), Err(GamError::Invariant(_))));
    req.steward_did = "did:qi:ecosystem-steward".into();
    let grant = grant_steward_commendation(&req, &ok_verifier).unwrap();
    assert_eq!(grant.points_awarded, 50);
}
