// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Comprehensive unit tests for the 9-stage `qprod:*` production pipeline,
//! Stage-7 acceptance audit gate, and Stage-9 `QBDL` v1 Chronicle verification.

use super::*;
use asset_production_vibe::hmc_chronicle_packager::{
    build_reference_multiscale_chronicle_request, package_canonical_chronicle_hmc,
};
use qualia_core_db::bundle::CommonsMaturityTier;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(label: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "synth-qprod-{label}-{}-{id}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn sample_valid_m2_audit() -> SealReadyAuditInput {
    SealReadyAuditInput {
        geometry_10d_uri: Some("urn:q42:parcel:eucalyptus-camaldulensis.10d".into()),
        matter_m64_uri: Some("urn:q42:parcel:eucalyptus-bark.m64".into()),
        wavefield_emf_or_qac_uri: Some("urn:q42:parcel:canopy-reflectance.emf".into()),
        temporal_vibe_uri: Some("urn:q42:parcel:wind-sway-weave.vibe".into()),
        temporal_bounds_defined: true,
        knowledge_q42_uri: Some("urn:q42:volume:river-red-gum.q42".into()),
        oa_annotation_anchors: vec!["oa:anchor:botany:specimen-001".into()],
        dcterms_creator: Some("did:qi:zNaturalPersonSteward001".into()),
        prov_was_attributed_to: Some("did:qi:zNaturalPersonSteward001".into()),
        odrl_license_policy: Some("PC-PAYDOWN-1.0".into()),
        maturity_tier: CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled,
        attested_solely_by_probabilistic_agent: false,
        uses_legacy_hex_color_fallback: false,
        human_steward_did: Some("did:qi:zNaturalPersonSteward001".into()),
    }
}

fn advance_to_stage7(ledger: &mut QprodPipelineLedger) {
    ledger.advance_to(QprodStage::Stage2Specify, "steward", "discover complete").unwrap();
    ledger
        .record_specify_brief(SpecifyBrief {
            brief_uri: "urn:q42:brief:river-red-gum-v1".into(),
            summary: "Characterized Form specification for Eucalyptus camaldulensis".into(),
            authored_by: "did:qi:zNaturalPersonSteward001".into(),
        })
        .unwrap();
    ledger.advance_to(QprodStage::Stage3Plan, "steward", "brief approved").unwrap();
    ledger
        .record_plan_blueprint(PlanBlueprint {
            blueprint_uri: "urn:q42:plan:river-red-gum-parcels".into(),
            planned_parcels: vec!["form.10d".into(), "bark.m64".into(), "canopy.emf".into()],
            authored_by: "did:qi:zNaturalPersonSteward001".into(),
        })
        .unwrap();
    ledger.advance_to(QprodStage::Stage4Craft, "steward", "enter craft").unwrap();
    ledger
        .advance_to(QprodStage::Stage5Substantiate, "steward", "bind physical parcels")
        .unwrap();
    ledger
        .advance_to(QprodStage::Stage6Actuate, "steward", "bind temporal weave")
        .unwrap();
    ledger
        .advance_to(QprodStage::Stage7Accept, "steward", "ready for acceptance")
        .unwrap();
}

#[test]
fn full_nine_stage_happy_path_with_qbdl_seal() {
    let dir = TempDirGuard::new("happy-path");
    let ledger_path = dir.path().join("ledger.json");
    let yaml_path = dir.path().join("ledger.q42.yaml");
    let hmc_path = dir.path().join("chronicle.hmc");

    let mut ledger = QprodPipelineLedger::init(
        "did:q42:chronicle:murray-river-red-gum",
        "Murray River Red Gum Characterized Form",
        SubjectKind::CharacterizedForm,
        CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled,
    )
    .unwrap();
    assert_eq!(ledger.current_stage, QprodStage::Stage1Discover);

    advance_to_stage7(&mut ledger);
    assert_eq!(ledger.current_stage, QprodStage::Stage7Accept);

    let report = apply_acceptance_gate(&mut ledger, &sample_valid_m2_audit()).unwrap();
    assert!(report.passed);
    assert_eq!(report.strata.len(), 5);
    assert!(report.strata.iter().all(|s| s.passed));
    assert!(ledger.acceptance_passed);

    ledger
        .advance_to(QprodStage::Stage8Derive, "steward", "derive progressive tiers")
        .unwrap();

    // Package a canonical 4 KB-aligned QBDL v1 Chronicle for Stage-9 verification.
    let req = build_reference_multiscale_chronicle_request(
        "did:q42:chronicle:murray-river-red-gum",
        CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled,
        1_703_936,
    );
    let packed = package_canonical_chronicle_hmc(&req).unwrap();
    std::fs::write(&hmc_path, &packed.bundle_bytes).unwrap();

    let seal_report =
        verify_and_seal_chronicle_stage9(&mut ledger, &hmc_path, Some(32_768), "steward").unwrap();
    assert_eq!(seal_report.stage, "STAGE-9:SEAL-STREAM");
    assert!(seal_report.page_aligned_4096);
    assert_eq!(seal_report.maturity_tier, "M2");
    assert_eq!(ledger.current_stage, QprodStage::Stage9SealAndStream);
    assert_eq!(ledger.history.len(), 8);

    ledger.save_json(&ledger_path).unwrap();
    ledger.save_yaml_ld_q42(&yaml_path).unwrap();
    let reloaded = QprodPipelineLedger::load_json(&ledger_path).unwrap();
    assert_eq!(reloaded, ledger);
    let yaml_text = std::fs::read_to_string(&yaml_path).unwrap();
    assert!(yaml_text.contains("STAGE-9:SEAL-STREAM"));
    assert!(yaml_text.contains("Characterized Form"));
}

#[test]
fn rejects_entering_craft_without_specify_brief_or_plan_blueprint() {
    let mut ledger = QprodPipelineLedger::init(
        "did:q42:chronicle:missing-brief",
        "Incomplete Characterized Place",
        SubjectKind::CharacterizedPlace,
        CommonsMaturityTier::M1StructurallyAndCohortParameterized,
    )
    .unwrap();
    ledger.advance_to(QprodStage::Stage2Specify, "steward", "").unwrap();
    ledger.advance_to(QprodStage::Stage3Plan, "steward", "").unwrap();

    let err_brief = ledger
        .advance_to(QprodStage::Stage4Craft, "steward", "skip brief")
        .unwrap_err();
    assert!(err_brief.contains("STAGE-2:SPECIFY brief"), "got: {err_brief}");

    ledger
        .record_specify_brief(SpecifyBrief {
            brief_uri: "urn:q42:brief:place-01".into(),
            summary: "Place specification".into(),
            authored_by: "steward".into(),
        })
        .unwrap();

    let err_plan = ledger
        .advance_to(QprodStage::Stage4Craft, "steward", "skip blueprint")
        .unwrap_err();
    assert!(err_plan.contains("STAGE-3:PLAN blueprint"), "got: {err_plan}");
}

#[test]
fn rejects_skipping_stage7_accept_and_non_sequential_jumps() {
    let mut ledger = QprodPipelineLedger::init(
        "did:q42:chronicle:skip-accept",
        "Unaccepted Weave",
        SubjectKind::Weave,
        CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled,
    )
    .unwrap();

    // Cannot jump directly from Stage 1 to Stage 4.
    let jump_err = ledger
        .advance_to(QprodStage::Stage4Craft, "steward", "jump")
        .unwrap_err();
    assert!(jump_err.contains("Ordered stage violation"), "got: {jump_err}");

    advance_to_stage7(&mut ledger);

    // Cannot enter STAGE-8:DERIVE without passing STAGE-7:ACCEPT.
    let derive_err = ledger
        .advance_to(QprodStage::Stage8Derive, "steward", "bypass accept")
        .unwrap_err();
    assert!(derive_err.contains("STAGE-7:ACCEPT"), "got: {derive_err}");

    // Cannot execute Stage-9 seal before passing Stage-7.
    let seal_err =
        verify_and_seal_chronicle_stage9(&mut ledger, Path::new("missing.hmc"), None, "steward")
            .unwrap_err();
    assert!(seal_err.contains("STAGE-7:ACCEPT"), "got: {seal_err}");
}

#[test]
fn rejects_m2_and_m3_probabilistic_agent_self_attestation() {
    let mut ledger = QprodPipelineLedger::init(
        "did:q42:chronicle:ai-self-attest",
        "Self-Attested Form",
        SubjectKind::CharacterizedForm,
        CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled,
    )
    .unwrap();
    advance_to_stage7(&mut ledger);

    for tier in [
        CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled,
        CommonsMaturityTier::M3SpecialistAndCommunityAttestedBenchmark,
    ] {
        let mut audit = sample_valid_m2_audit();
        audit.maturity_tier = tier;
        audit.attested_solely_by_probabilistic_agent = true;
        let err = apply_acceptance_gate(&mut ledger, &audit).unwrap_err();
        assert!(err.contains("probabilistic agent"), "got: {err}");
        assert!(!ledger.acceptance_passed);
    }
}

#[test]
fn rejects_m2_and_m3_legacy_hex_color_fallback() {
    let mut ledger = QprodPipelineLedger::init(
        "did:q42:chronicle:legacy-hex",
        "Legacy HEX Form",
        SubjectKind::CharacterizedForm,
        CommonsMaturityTier::M3SpecialistAndCommunityAttestedBenchmark,
    )
    .unwrap();
    advance_to_stage7(&mut ledger);

    for tier in [
        CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled,
        CommonsMaturityTier::M3SpecialistAndCommunityAttestedBenchmark,
    ] {
        let mut audit = sample_valid_m2_audit();
        audit.maturity_tier = tier;
        audit.uses_legacy_hex_color_fallback = true;
        let err = apply_acceptance_gate(&mut ledger, &audit).unwrap_err();
        assert!(err.contains("legacy HEX"), "got: {err}");
        assert!(!ledger.acceptance_passed);
    }
}

#[test]
fn rejects_missing_each_of_the_five_seal_ready_strata() {
    let mut ledger = QprodPipelineLedger::init(
        "did:q42:chronicle:strata-check",
        "Strata Verification Chronicle",
        SubjectKind::Chronicle,
        CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled,
    )
    .unwrap();
    advance_to_stage7(&mut ledger);

    let mut s1 = sample_valid_m2_audit();
    s1.geometry_10d_uri = None;
    assert!(apply_acceptance_gate(&mut ledger, &s1)
        .unwrap_err()
        .contains("Stratum 1"));

    let mut s2 = sample_valid_m2_audit();
    s2.matter_m64_uri = None;
    assert!(apply_acceptance_gate(&mut ledger, &s2)
        .unwrap_err()
        .contains("Stratum 2"));

    let mut s3 = sample_valid_m2_audit();
    s3.temporal_bounds_defined = false;
    assert!(apply_acceptance_gate(&mut ledger, &s3)
        .unwrap_err()
        .contains("Stratum 3"));

    let mut s4 = sample_valid_m2_audit();
    s4.oa_annotation_anchors.clear();
    assert!(apply_acceptance_gate(&mut ledger, &s4)
        .unwrap_err()
        .contains("Stratum 4"));

    let mut s5 = sample_valid_m2_audit();
    s5.odrl_license_policy = None;
    assert!(apply_acceptance_gate(&mut ledger, &s5)
        .unwrap_err()
        .contains("Stratum 5"));
}

#[test]
fn rejects_legacy_zip_hmc_at_stage9_seal() {
    let dir = TempDirGuard::new("legacy-zip");
    let fake_zip_path = dir.path().join("legacy.hmc");
    std::fs::write(&fake_zip_path, b"PK\x03\x04".repeat(32)).unwrap();

    let mut ledger = QprodPipelineLedger::init(
        "did:q42:chronicle:legacy-zip-test",
        "Legacy ZIP Rejection Test",
        SubjectKind::Chronicle,
        CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled,
    )
    .unwrap();
    advance_to_stage7(&mut ledger);
    apply_acceptance_gate(&mut ledger, &sample_valid_m2_audit()).unwrap();
    ledger.advance_to(QprodStage::Stage8Derive, "steward", "").unwrap();

    let err = verify_and_seal_chronicle_stage9(&mut ledger, &fake_zip_path, Some(32_768), "steward")
        .unwrap_err();
    assert!(err.contains("Legacy ZIP"), "got: {err}");
    assert_eq!(ledger.current_stage, QprodStage::Stage8Derive);
}

#[test]
fn enforces_v19_subject_kinds_and_safeguard_halt() {
    assert_eq!(
        SubjectKind::parse_v19("Characterized Form").unwrap(),
        SubjectKind::CharacterizedForm
    );
    assert_eq!(
        SubjectKind::parse_v19("Characterized Place").unwrap(),
        SubjectKind::CharacterizedPlace
    );
    assert_eq!(
        SubjectKind::parse_v19("Chronicle").unwrap(),
        SubjectKind::Chronicle
    );
    assert_eq!(SubjectKind::parse_v19("Weave").unwrap(), SubjectKind::Weave);
    assert!(SubjectKind::parse_v19("3D Asset").is_err());

    let mut ledger = QprodPipelineLedger::init(
        "did:q42:chronicle:halt-test",
        "Safeguard Halt Test",
        SubjectKind::CharacterizedForm,
        CommonsMaturityTier::M1StructurallyAndCohortParameterized,
    )
    .unwrap();
    ledger.engage_safeguard_halt("ecological review pause").unwrap();
    let err = ledger.advance_next("steward", "try advance").unwrap_err();
    assert!(err.contains("safeguard_halt"), "got: {err}");
}

#[test]
fn mcp_json_dispatch_roundtrip() {
    let dir = TempDirGuard::new("mcp-roundtrip");
    let ledger_path = dir.path().join("mcp-ledger.json");
    let lp = ledger_path.to_string_lossy().to_string();

    let init_res = dispatch_qprod_pipeline_json(json!({
        "action": "init",
        "ledger_path": lp,
        "chronicle_did": "did:q42:chronicle:mcp-test",
        "title": "MCP Dispatched Characterized Place",
        "subject_kind": "Characterized Place",
        "target_maturity": "M1"
    }))
    .unwrap();
    assert_eq!(init_res["status"], "ok");
    assert_eq!(init_res["ledger"]["current_stage"], "STAGE-1:DISCOVER");

    let status_res = dispatch_qprod_pipeline_json(json!({
        "action": "status",
        "ledger_path": lp
    }))
    .unwrap();
    assert_eq!(status_res["subject_label"], "Characterized Place");
    assert_eq!(status_res["stage_code"], "STAGE-1:DISCOVER");

    let adv_res = dispatch_qprod_pipeline_json(json!({
        "action": "advance",
        "ledger_path": lp,
        "to_stage": "STAGE-2:SPECIFY",
        "actor": "mcp-steward",
        "specify_brief": {
            "brief_uri": "urn:q42:brief:mcp-place",
            "summary": "Place brief",
            "authored_by": "mcp-steward"
        }
    }))
    .unwrap();
    assert_eq!(adv_res["ledger"]["current_stage"], "STAGE-2:SPECIFY");
}
