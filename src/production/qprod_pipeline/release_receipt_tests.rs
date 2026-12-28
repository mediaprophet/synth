// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Unit tests for Stage-9 + `synth-p64-forge` 4-view parity + `h6-master-export`
//! ITU-R BT.1702 Harding `< 3.0 Hz` release receipt emission and fail-closed rejection.

use super::*;
use asset_production_vibe::hmc_chronicle_packager::{
    build_reference_multiscale_chronicle_request, package_canonical_chronicle_hmc,
};
use qualia_core_db::bundle::CommonsMaturityTier;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

struct TempReceiptDir(PathBuf);

impl TempReceiptDir {
    fn new(label: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "synth-qprod-receipt-{label}-{}-{id}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempReceiptDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn valid_bound_parity_json() -> Value {
    let digest = vec![0x42u8; 32];
    let sig_hex = "ab".repeat(3309);
    json!({
        "report": {
            "views": [
                {
                    "view": "FrontElevation",
                    "silhouette_iou_bps": 9_650,
                    "depth_iou_bps": 9_510,
                    "ms_ssim_bps": 9_240,
                    "ref_foreground_pixels": 1_024,
                    "cand_foreground_pixels": 1_018,
                    "inverted_normal_pixels": 0,
                    "passed": true
                },
                {
                    "view": "Isometric34",
                    "silhouette_iou_bps": 9_580,
                    "depth_iou_bps": 9_440,
                    "ms_ssim_bps": 9_180,
                    "ref_foreground_pixels": 1_210,
                    "cand_foreground_pixels": 1_206,
                    "inverted_normal_pixels": 0,
                    "passed": true
                },
                {
                    "view": "OrthoTopDown",
                    "silhouette_iou_bps": 9_710,
                    "depth_iou_bps": 9_600,
                    "ms_ssim_bps": 9_310,
                    "ref_foreground_pixels": 1_400,
                    "cand_foreground_pixels": 1_395,
                    "inverted_normal_pixels": 0,
                    "passed": true
                },
                {
                    "view": "HeroCloseUp",
                    "silhouette_iou_bps": 9_420,
                    "depth_iou_bps": 9_330,
                    "ms_ssim_bps": 8_990,
                    "ref_foreground_pixels": 1_650,
                    "cand_foreground_pixels": 1_648,
                    "inverted_normal_pixels": 0,
                    "passed": true
                }
            ],
            "thermal_sanity_passed": true,
            "all_passed": true
        },
        "source_scene_sha256": digest,
        "vibescript_sha256": digest,
        "rendered_views_sha256": digest,
        "issuer_pk_digest": digest,
        "mldsa65_sig": sig_hex
    })
}

fn valid_h6_cmaf_harding_json() -> Value {
    json!({
        "schema": "qualia.h6-master.cmaf/v1",
        "master_sha256_hex": "11".repeat(32),
        "harding_safety": {
            "fps": 60.0,
            "frame_count": 120,
            "general_flashes_peak_per_sec": 1.25,
            "red_flashes_peak_per_sec": 0.50,
            "violations_detected": 0,
            "attenuated_frames": 0,
            "passed": true
        },
        "seam_report": {
            "pairs_checked": 4,
            "max_delta_linear": 0.0005,
            "max_delta_lsb_8bit": 0.12,
            "passed": true
        }
    })
}

fn stage8_accepted_ledger_and_hmc(dir: &Path) -> (QprodPipelineLedger, PathBuf) {
    let mut ledger = QprodPipelineLedger::init(
        "did:q42:chronicle:cotter-eucalyptus-blakelyi",
        "Blakely Red Gum Characterized Form",
        SubjectKind::CharacterizedForm,
        CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled,
    )
    .unwrap();
    ledger.advance_to(QprodStage::Stage2Specify, "steward", "").unwrap();
    ledger
        .record_specify_brief(SpecifyBrief {
            brief_uri: "urn:q42:brief:blakelyi".into(),
            summary: "Blakely red gum specification".into(),
            authored_by: "did:qi:zNaturalPersonSteward001".into(),
        })
        .unwrap();
    ledger.advance_to(QprodStage::Stage3Plan, "steward", "").unwrap();
    ledger
        .record_plan_blueprint(PlanBlueprint {
            blueprint_uri: "urn:q42:plan:blakelyi".into(),
            planned_parcels: vec!["form.10d".into(), "bark.m64".into(), "canopy.emf".into()],
            authored_by: "did:qi:zNaturalPersonSteward001".into(),
        })
        .unwrap();
    ledger.advance_to(QprodStage::Stage4Craft, "steward", "").unwrap();
    ledger.advance_to(QprodStage::Stage5Substantiate, "steward", "").unwrap();
    ledger.advance_to(QprodStage::Stage6Actuate, "steward", "").unwrap();
    ledger.advance_to(QprodStage::Stage7Accept, "steward", "").unwrap();
    apply_acceptance_gate(
        &mut ledger,
        &SealReadyAuditInput {
            geometry_10d_uri: Some("urn:q42:parcel:blakelyi.10d".into()),
            matter_m64_uri: Some("urn:q42:parcel:blakelyi.m64".into()),
            wavefield_emf_or_qac_uri: Some("urn:q42:parcel:blakelyi.emf".into()),
            temporal_vibe_uri: Some("urn:q42:parcel:blakelyi.vibe".into()),
            temporal_bounds_defined: true,
            knowledge_q42_uri: Some("urn:q42:volume:blakelyi.q42".into()),
            oa_annotation_anchors: vec!["oa:anchor:botany:blakelyi-001".into()],
            dcterms_creator: Some("did:qi:zNaturalPersonSteward001".into()),
            prov_was_attributed_to: Some("did:qi:zNaturalPersonSteward001".into()),
            odrl_license_policy: Some("PC-PAYDOWN-1.0".into()),
            maturity_tier: CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled,
            attested_solely_by_probabilistic_agent: false,
            uses_legacy_hex_color_fallback: false,
            human_steward_did: Some("did:qi:zNaturalPersonSteward001".into()),
        },
    )
    .unwrap();
    ledger.advance_to(QprodStage::Stage8Derive, "steward", "").unwrap();

    let hmc_path = dir.join("blakelyi.hmc");
    let req = build_reference_multiscale_chronicle_request(
        "did:q42:chronicle:cotter-eucalyptus-blakelyi",
        CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled,
        1_703_936,
    );
    let packed = package_canonical_chronicle_hmc(&req).unwrap();
    std::fs::write(&hmc_path, &packed.bundle_bytes).unwrap();
    (ledger, hmc_path)
}

#[test]
fn emits_and_verifies_stage9_release_receipt_with_4view_parity_and_harding() {
    let dir = TempReceiptDir::new("pass");
    let (mut ledger, hmc_path) = stage8_accepted_ledger_and_hmc(dir.path());
    let parity_path = dir.path().join("parity.json");
    let harding_path = dir.path().join("h6_master.cmaf.json");
    std::fs::write(&parity_path, valid_bound_parity_json().to_string()).unwrap();
    std::fs::write(&harding_path, valid_h6_cmaf_harding_json().to_string()).unwrap();

    let receipt = emit_stage9_release_receipt(
        &mut ledger,
        Some(&hmc_path),
        &parity_path,
        &harding_path,
        Some(32_768),
        "steward",
    )
    .unwrap();
    assert_eq!(receipt.schema, QPROD_STAGE9_RELEASE_RECEIPT_SCHEMA);
    assert!(receipt.gate_passed);
    assert_eq!(receipt.art_approval, "PENDING_HUMAN_REVIEW");
    assert!(receipt.four_view_parity.mldsa65_signed);
    assert_eq!(receipt.four_view_parity.view_count, 4);
    assert!(receipt.harding_safety.general_flashes_peak_per_sec < 3.0);
    assert!(receipt.harding_safety.red_flashes_peak_per_sec < 3.0);

    let encoded = serde_json::to_vec_pretty(&receipt).unwrap();
    let verified = verify_stage9_release_receipt_bytes(&encoded).unwrap();
    assert_eq!(verified, receipt);

    // Tampering with receipt_sha256 or art_approval fails closed.
    let mut tampered = receipt.clone();
    tampered.art_approval = "APPROVED_WITHOUT_HUMAN".into();
    let bad_bytes = serde_json::to_vec(&tampered).unwrap();
    assert!(verify_stage9_release_receipt_bytes(&bad_bytes).is_err());
}

#[test]
fn rejects_4view_parity_failures_and_harding_strobe_at_or_above_3hz() {
    let mut bad_parity = valid_bound_parity_json();
    bad_parity["report"]["views"][1]["inverted_normal_pixels"] = json!(3);
    assert!(verify_four_view_parity_json(bad_parity.to_string().as_bytes()).is_err());

    let mut low_ssim = valid_bound_parity_json();
    low_ssim["report"]["views"][3]["ms_ssim_bps"] = json!(8_500);
    assert!(verify_four_view_parity_json(low_ssim.to_string().as_bytes()).is_err());

    let mut strobe_luma = valid_h6_cmaf_harding_json();
    strobe_luma["harding_safety"]["general_flashes_peak_per_sec"] = json!(3.0);
    assert!(verify_harding_safety_json(strobe_luma.to_string().as_bytes()).is_err());

    let mut strobe_red = valid_h6_cmaf_harding_json();
    strobe_red["harding_safety"]["red_flashes_peak_per_sec"] = json!(4.2);
    assert!(verify_harding_safety_json(strobe_red.to_string().as_bytes()).is_err());
}
