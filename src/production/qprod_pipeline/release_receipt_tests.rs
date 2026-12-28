// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Unit tests for Stage-9 + real FIPS 204 `ML-DSA-65`-signed `synth-p64-forge` 4-view parity +
//! `h6-master-export` ITU-R BT.1702 Harding `< 3.0 Hz` cross-bound release receipt emission.

use super::*;
use asset_production_vibe::hmc_chronicle_packager::{
    build_reference_multiscale_chronicle_request, package_canonical_chronicle_hmc,
};
use qualia_core_db::bundle::CommonsMaturityTier;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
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

fn sample_parity_report_body() -> Value {
    json!({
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
    })
}

fn real_signed_bound_parity_json(seed_byte: u8) -> Value {
    sign_canonical_four_view_parity_mldsa65(
        &[seed_byte; 32],
        &sample_parity_report_body(),
        &"21".repeat(32),
        &"32".repeat(32),
        &"43".repeat(32),
    )
    .unwrap()
}

fn valid_h6_cmaf_harding_json(master_sha256_hex: &str) -> Value {
    json!({
        "schema": "qualia.h6-master.cmaf/v1",
        "master_sha256_hex": master_sha256_hex,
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

fn stage8_accepted_ledger_and_hmc(dir: &Path) -> (QprodPipelineLedger, PathBuf, String) {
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
    let hmc_sha256 = format!("{:x}", Sha256::digest(&packed.bundle_bytes));
    std::fs::write(&hmc_path, &packed.bundle_bytes).unwrap();
    (ledger, hmc_path, hmc_sha256)
}

#[test]
fn emits_and_verifies_stage9_release_receipt_with_real_mldsa65_and_cross_bound_hmc() {
    let dir = TempReceiptDir::new("pass");
    let (mut ledger, hmc_path, hmc_sha) = stage8_accepted_ledger_and_hmc(dir.path());
    let parity_path = dir.path().join("parity.json");
    let harding_path = dir.path().join("h6_master.cmaf.json");
    std::fs::write(&parity_path, real_signed_bound_parity_json(0x53).to_string()).unwrap();
    std::fs::write(
        &harding_path,
        valid_h6_cmaf_harding_json(&hmc_sha).to_string(),
    )
    .unwrap();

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
    assert_eq!(receipt.harding_safety.master_sha256_hex, hmc_sha);
    assert!(receipt.harding_safety.general_flashes_peak_per_sec < 3.0);
    assert!(receipt.harding_safety.red_flashes_peak_per_sec < 3.0);

    let encoded = serde_json::to_vec_pretty(&receipt).unwrap();
    let verified = verify_stage9_release_receipt_bytes(&encoded).unwrap();
    assert_eq!(verified, receipt);

    // Tampering with title, min_ms_ssim_bps, fps, or art_approval invalidates receipt_sha256.
    let mut bad_title = receipt.clone();
    bad_title.title = "Tampered Title".into();
    assert!(verify_stage9_release_receipt_bytes(&serde_json::to_vec(&bad_title).unwrap()).is_err());

    let mut bad_ssim = receipt.clone();
    bad_ssim.four_view_parity.min_ms_ssim_bps = 9_999;
    assert!(verify_stage9_release_receipt_bytes(&serde_json::to_vec(&bad_ssim).unwrap()).is_err());

    let mut bad_fps = receipt.clone();
    bad_fps.harding_safety.fps = 24.0;
    assert!(verify_stage9_release_receipt_bytes(&serde_json::to_vec(&bad_fps).unwrap()).is_err());

    let mut unsigned_flag = receipt;
    unsigned_flag.four_view_parity.mldsa65_signed = false;
    assert!(verify_stage9_release_receipt_bytes(&serde_json::to_vec(&unsigned_flag).unwrap()).is_err());
}

#[test]
fn rejects_forged_mldsa65_unsigned_bare_report_mismatched_hmc_and_preserves_stage8_ledger() {
    let dir = TempReceiptDir::new("negatives");
    let (mut ledger, hmc_path, hmc_sha) = stage8_accepted_ledger_and_hmc(dir.path());
    let ledger_path = dir.path().join("ledger.json");
    ledger.save_json(&ledger_path).unwrap();

    // 1. Unsigned bare ParityReport JSON is rejected fail-closed.
    assert!(verify_four_view_parity_json(sample_parity_report_body().to_string().as_bytes()).is_err());

    // 2. Forged 3,309-byte ML-DSA-65 signature ("ab"*3309) is rejected fail-closed.
    let mut forged = real_signed_bound_parity_json(0x53);
    forged["mldsa65_sig"] = json!("ab".repeat(3309));
    assert!(verify_four_view_parity_json(forged.to_string().as_bytes()).is_err());

    // 3. Modifying a single metric after real ML-DSA-65 signing fails cryptographic verification.
    let mut metric_tamper = real_signed_bound_parity_json(0x53);
    metric_tamper["report"]["views"][0]["silhouette_iou_bps"] = json!(9_651);
    assert!(verify_four_view_parity_json(metric_tamper.to_string().as_bytes()).is_err());

    // 4. Mismatched harding.master_sha256_hex fails BEFORE mutating ledger from Stage8Derive.
    let parity_p = dir.path().join("parity_ok.json");
    let harding_mismatch_p = dir.path().join("harding_wrong_master.json");
    std::fs::write(&parity_p, real_signed_bound_parity_json(0x53).to_string()).unwrap();
    std::fs::write(
        &harding_mismatch_p,
        valid_h6_cmaf_harding_json(&"99".repeat(32)).to_string(),
    )
    .unwrap();

    let err = emit_stage9_release_receipt(
        &mut ledger,
        Some(&hmc_path),
        &parity_p,
        &harding_mismatch_p,
        Some(32_768),
        "steward",
    )
    .unwrap_err();
    assert!(err.contains("Cross-receipt binding FAILED"), "got: {err}");
    assert_eq!(ledger.current_stage, QprodStage::Stage8Derive);
    assert!(ledger.sealed_hmc_path.is_none());

    // 5. Harding >= 3.0 Hz fails BEFORE mutating ledger from Stage8Derive.
    let harding_strobe_p = dir.path().join("harding_strobe.json");
    let mut strobe = valid_h6_cmaf_harding_json(&hmc_sha);
    strobe["harding_safety"]["general_flashes_peak_per_sec"] = json!(3.0);
    std::fs::write(&harding_strobe_p, strobe.to_string()).unwrap();
    assert!(emit_stage9_release_receipt(
        &mut ledger,
        Some(&hmc_path),
        &parity_p,
        &harding_strobe_p,
        Some(32_768),
        "steward",
    )
    .is_err());
    assert_eq!(ledger.current_stage, QprodStage::Stage8Derive);

    // 6. CLI & MCP `seal` without parity/harding flags fail closed (zero bypass).
    let cli_err = run_qprod_cli(&[
        "seal".into(),
        "--ledger".into(),
        ledger_path.display().to_string(),
        "--hmc".into(),
        hmc_path.display().to_string(),
    ]);
    assert!(cli_err.is_err());
    let mcp_err = dispatch_qprod_pipeline_json(json!({
        "action": "seal",
        "ledger_path": ledger_path.display().to_string(),
        "hmc_path": hmc_path.display().to_string()
    }));
    assert!(mcp_err.is_err());
}
