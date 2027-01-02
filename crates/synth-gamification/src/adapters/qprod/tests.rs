// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::types::sha256_hex;
use serde_json::json;

fn full_nine_stage_json() -> Value {
    let records: Vec<Value> = STAGE_SPECS
        .iter()
        .enumerate()
        .map(|(i, spec)| {
            json!({
                "stage": spec.canonical, "passed": true, "mandatory": true,
                "actor_id": "agent:codex-v1", "actor_kind": "ModelProcessAgent",
                "recorded_at_unix_s": 1_700_000_000u64 + (i as u64) * 60,
                "artifact_digest_sha256": sha256_hex(spec.canonical.as_bytes()), "note": "verified"
            })
        })
        .collect();
    json!({
        "chronicle_did": "did:qi:chronicle-cotter-01", "title": "Cotter Watercourse Twin",
        "complexity_tier": "TierLHero", "current_stage": "STAGE-9:SEAL-STREAM",
        "stage_records": records,
        "acceptance": {
            "passed": true, "strata_passed_count": 5, "total_strata": 5,
            "uses_legacy_hex_color_fallback": false,
            "human_steward_did": "did:qi:steward-timothy",
            "audit_sha256": sha256_hex(b"acceptance")
        },
        "sealed_hmc_sha256": sha256_hex(b"hmc-seal")
    })
}

fn make_record(stage: ProductionStage, passed: bool, mandatory: bool) -> QprodStageRecord {
    QprodStageRecord {
        stage,
        passed,
        mandatory,
        actor_id: "did:qi:builder".into(),
        actor_kind: ActorKind::NaturalPerson,
        recorded_at_unix_s: 100,
        artifact_digest_sha256: Some(sha256_hex(b"s")),
        note: None,
    }
}

#[test]
fn parses_canonical_and_alias_stage_codes() {
    assert_eq!(parse_stage_code("STAGE-1:DISCOVER").unwrap(), ProductionStage::Discover);
    assert_eq!(parse_stage_code("STAGE-2:SPECIFY").unwrap(), ProductionStage::TargetArt);
    assert_eq!(parse_stage_code("target_art").unwrap(), ProductionStage::TargetArt);
    assert_eq!(parse_stage_code("STAGE-4:CRAFT").unwrap(), ProductionStage::Author);
    assert_eq!(parse_stage_code("author").unwrap(), ProductionStage::Author);
    assert_eq!(parse_stage_code("STAGE-5:SUBSTANTIATE").unwrap(), ProductionStage::Verify);
    assert_eq!(parse_stage_code("STAGE-8:DERIVE").unwrap(), ProductionStage::Optimise);
    assert_eq!(parse_stage_code("STAGE-9:SEAL-STREAM").unwrap(), ProductionStage::SealStream);
    assert!(parse_stage_code("STAGE-10:UNKNOWN").is_err());
}

#[test]
fn accepts_valid_nine_stage_run_and_seal_readiness() {
    let snap = from_json_value(&full_nine_stage_json()).expect("valid 9-stage run");
    assert_eq!(snap.completion_bps, BPS_ONE);
    assert_eq!(snap.complexity_tier, ComplexityTier::TierLHero);
    assert!(snap.is_seal_ready());
}

#[test]
fn rejects_out_of_order_missing_and_failed_prerequisites() {
    assert!(validate_stage_progression(&[]).is_err());
    assert!(validate_stage_progression(&[
        make_record(ProductionStage::Discover, true, true),
        make_record(ProductionStage::Plan, true, true),
        make_record(ProductionStage::TargetArt, true, true),
    ])
    .is_err());
    assert!(validate_stage_progression(&[
        make_record(ProductionStage::Discover, true, true),
        make_record(ProductionStage::TargetArt, true, true),
        make_record(ProductionStage::Plan, true, true),
        make_record(ProductionStage::Author, false, true),
        make_record(ProductionStage::Verify, true, true),
        make_record(ProductionStage::Actuate, true, true),
    ])
    .is_err());
    assert!(validate_stage_progression(&[
        make_record(ProductionStage::Discover, true, true),
        make_record(ProductionStage::TargetArt, true, true),
        make_record(ProductionStage::Plan, true, true),
        make_record(ProductionStage::Author, true, true),
        make_record(ProductionStage::Verify, false, true),
        make_record(ProductionStage::SealStream, true, true),
    ])
    .is_err());
    assert!(validate_stage_progression(&[
        make_record(ProductionStage::Discover, true, true),
        make_record(ProductionStage::TargetArt, true, true),
        make_record(ProductionStage::Actuate, true, true),
    ])
    .is_err());
}

#[test]
fn h_qprod_1_non_mandatory_failures_never_count_as_passed() {
    // All 9 stages failing with mandatory: false must yield 0 bps.
    let all_failed: Vec<QprodStageRecord> =
        STAGE_SPECS.iter().map(|s| make_record(s.stage, false, false)).collect();
    assert_eq!(compute_stage_completion_bps(&all_failed), 0);

    // Mixed pass + non-mandatory fail on the same stage must fail closed.
    let mixed = vec![
        make_record(ProductionStage::Discover, true, true),
        make_record(ProductionStage::Discover, false, false),
    ];
    assert_eq!(compute_stage_completion_bps(&mixed), 0);

    // Non-mandatory failure on earlier stage blocks progression to later stage.
    let blocked = vec![
        make_record(ProductionStage::Discover, true, true),
        make_record(ProductionStage::Discover, false, false),
        make_record(ProductionStage::TargetArt, true, true),
    ];
    assert!(validate_stage_progression(&blocked).is_err());

    // Stage 9 failing with mandatory: false yields 8_889 bps and is not seal-ready.
    let mut stage9_failed = full_nine_stage_json();
    stage9_failed["stage_records"][8]["passed"] = json!(false);
    stage9_failed["stage_records"][8]["mandatory"] = json!(false);
    let snap = from_json_value(&stage9_failed).expect("parse with computed completion");
    assert_eq!(snap.completion_bps, 8_889);
    assert!(!snap.is_seal_ready());

    // Supplying inflated completion_bps = 10_000 on failed Stage 9 must be rejected.
    stage9_failed["completion_bps"] = json!(10_000);
    assert!(matches!(from_json_value(&stage9_failed), Err(GamError::Invariant(_))));
}

#[test]
fn h_qprod_1_validate_rejects_mismatched_completion_bps() {
    // Inflated completion_bps on 1 passed stage.
    let mut inflated = full_nine_stage_json();
    inflated["stage_records"] = json!([inflated["stage_records"][0].clone()]);
    inflated["current_stage"] = json!("STAGE-1:DISCOVER");
    inflated["completion_bps"] = json!(10_000);
    assert!(matches!(from_json_value(&inflated), Err(GamError::Invariant(_))));

    // Deflated completion_bps on 9 passed stages.
    let mut deflated = full_nine_stage_json();
    deflated["completion_bps"] = json!(5_000);
    assert!(matches!(from_json_value(&deflated), Err(GamError::Invariant(_))));

    // Direct struct validate() also rejects mismatch.
    let mut snap = from_json_value(&full_nine_stage_json()).unwrap();
    snap.completion_bps = 9_999;
    assert!(matches!(snap.validate(), Err(GamError::Invariant(_))));

    // Exact match for 1 stage (1_111 bps) passes.
    inflated["completion_bps"] = json!(1_111);
    assert_eq!(from_json_value(&inflated).unwrap().completion_bps, 1_111);

    // Non-boolean mandatory field is strictly rejected.
    let mut bad_mand = full_nine_stage_json();
    bad_mand["stage_records"][0]["mandatory"] = json!("false");
    assert!(matches!(from_json_value(&bad_mand), Err(GamError::Serialization(_))));
}

#[test]
fn h_qprod_2_acceptance_rejects_omitted_fields_and_wrong_types() {
    // Minimal {"passed": true} must fail closed instead of fabricating 5/5 and false.
    let mut minimal = full_nine_stage_json();
    minimal["acceptance"] = json!({ "passed": true });
    assert!(matches!(from_json_value(&minimal), Err(GamError::MissingMandatoryMetric(_))));

    for omitted in [
        "strata_passed_count",
        "total_strata",
        "uses_legacy_hex_color_fallback",
        "passed",
    ] {
        let mut missing = full_nine_stage_json();
        missing["acceptance"].as_object_mut().unwrap().remove(omitted);
        assert!(
            matches!(from_json_value(&missing), Err(GamError::MissingMandatoryMetric(_))),
            "expected MissingMandatoryMetric when omitting {omitted}"
        );
    }

    // Wrong JSON types must return Serialization error, never coerce to false.
    for bad_val in [json!("true"), json!("false"), json!(1), json!(0), json!([])] {
        let mut bad_hex = full_nine_stage_json();
        bad_hex["acceptance"]["uses_legacy_hex_color_fallback"] = bad_val.clone();
        assert!(
            matches!(from_json_value(&bad_hex), Err(GamError::Serialization(_))),
            "expected Serialization error for legacy hex value {bad_val}"
        );
    }

    let mut bad_passed = full_nine_stage_json();
    bad_passed["acceptance"]["passed"] = json!("true");
    assert!(matches!(from_json_value(&bad_passed), Err(GamError::Serialization(_))));

    let mut bad_strata = full_nine_stage_json();
    bad_strata["acceptance"]["strata_passed_count"] = json!("5");
    assert!(matches!(from_json_value(&bad_strata), Err(GamError::Serialization(_))));

    let mut bad_total = full_nine_stage_json();
    bad_total["acceptance"]["total_strata"] = json!(5.0);
    assert!(matches!(from_json_value(&bad_total), Err(GamError::Serialization(_))));
}

#[test]
fn h_qprod_2_is_seal_ready_requires_steward_did_digests_and_five_strata() {
    // Missing Steward DID blocks seal readiness.
    let mut no_did = full_nine_stage_json();
    no_did["acceptance"].as_object_mut().unwrap().remove("human_steward_did");
    assert!(!from_json_value(&no_did).unwrap().is_seal_ready());

    // Malformed / empty-suffix DIDs are rejected at validate().
    for bad_did in ["did:qi:", "did:qi:   ", "did:", "did:web:", "did::id", "not-a-did"] {
        let mut v = full_nine_stage_json();
        v["acceptance"]["human_steward_did"] = json!(bad_did);
        assert!(from_json_value(&v).is_err(), "expected error for bad DID '{bad_did}'");
    }

    // Missing acceptance audit digest blocks seal readiness.
    let mut no_audit_sha = full_nine_stage_json();
    no_audit_sha["acceptance"].as_object_mut().unwrap().remove("audit_sha256");
    assert!(!from_json_value(&no_audit_sha).unwrap().is_seal_ready());

    // Missing sealed_hmc_sha256 blocks seal readiness.
    let mut no_seal = full_nine_stage_json();
    no_seal.as_object_mut().unwrap().remove("sealed_hmc_sha256");
    assert!(!from_json_value(&no_seal).unwrap().is_seal_ready());

    // Fewer than 5 strata blocks seal readiness even if 4/4 passed.
    let mut four_strata = full_nine_stage_json();
    four_strata["acceptance"]["strata_passed_count"] = json!(4);
    four_strata["acceptance"]["total_strata"] = json!(4);
    assert!(!from_json_value(&four_strata).unwrap().is_seal_ready());

    // 6/6 strata passes seal readiness.
    let mut six_strata = full_nine_stage_json();
    six_strata["acceptance"]["strata_passed_count"] = json!(6);
    six_strata["acceptance"]["total_strata"] = json!(6);
    assert!(from_json_value(&six_strata).unwrap().is_seal_ready());
}

#[test]
fn rejects_invalid_digests_fractional_completion_and_legacy_hex() {
    let mut bad_digest = full_nine_stage_json();
    bad_digest["sealed_hmc_sha256"] = json!("not-a-sha256");
    assert!(matches!(from_json_value(&bad_digest), Err(GamError::InvalidDigest(_))));

    let mut bad_accept = full_nine_stage_json();
    bad_accept["acceptance"]["uses_legacy_hex_color_fallback"] = json!(true);
    assert!(from_json_value(&bad_accept).is_err());

    let mut float_bps = full_nine_stage_json();
    float_bps["completion_bps"] = json!(9999.5);
    assert!(from_json_value(&float_bps).is_err());
}
