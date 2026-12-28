// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Fail-closed Stage-9 release receipt emitter and verifier binding:
//! 1. `synth qprod` `STAGE-9:SEAL-STREAM` 4 KB-aligned `QBDL` v1 Chronicle seal
//! 2. `synth-p64-forge` FIPS 204 `ML-DSA-65`-signed 4-view parity report
//! 3. `h6-master-export` ITU-R BT.1702 / `OUT-05` Harding `< 3.0 Hz` photosensitive safety
//!    cross-bound to `stage9_seal.hmc_sha256` BEFORE mutating the pipeline ledger.

use super::acceptance_gate::{verify_and_seal_chronicle_stage9, SealStreamReport};
use super::parity_harding_verify::sha256_hex;
pub use super::parity_harding_verify::{
    parse_exact_nonzero_bytes, parse_non_zero_sha256_value,
    sign_canonical_four_view_parity_mldsa65, verify_four_view_parity_json,
    verify_harding_safety_json, FourViewParityReceiptSummary, HardingFlashReceiptSummary,
    HARDING_STRICT_CEILING_HZ, PARITY_MIN_DEPTH_IOU_BPS, PARITY_MIN_MS_SSIM_BPS,
    PARITY_MIN_SILHOUETTE_IOU_BPS, PARITY_REPORT_MLDSA_CTX,
};
use super::stages::{QprodPipelineLedger, QprodStage};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

/// Canonical schema tag for a combined Stage-9 + 4-view parity + Harding `< 3.0 Hz` receipt.
pub const QPROD_STAGE9_RELEASE_RECEIPT_SCHEMA: &str = "qprod.stage9-release-receipt/v1.9";

/// Combined `synth qprod` Stage-9 + 4-view parity + Harding `< 3.0 Hz` release gate receipt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QprodStage9ReleaseReceipt {
    pub schema: String,
    pub chronicle_did: String,
    pub title: String,
    pub current_stage: String,
    pub acceptance_passed: bool,
    pub acceptance_digest_sha256: String,
    pub stage9_seal: SealStreamReport,
    pub four_view_parity: FourViewParityReceiptSummary,
    pub harding_safety: HardingFlashReceiptSummary,
    pub art_approval: String,
    pub gate_passed: bool,
    pub receipt_sha256: String,
}

fn escape_json_str(raw: &str) -> String {
    serde_json::to_string(raw).unwrap_or_else(|_| "\"\"".to_string())
}

/// Deterministic SHA-256 over ALL fields of [`QprodStage9ReleaseReceipt`] (`MINOR #4`),
/// matching `webizen-website/publication/publish.py` byte-for-byte.
pub fn compute_release_receipt_digest(
    chronicle_did: &str,
    title: &str,
    current_stage: &str,
    acceptance_passed: bool,
    acceptance_digest_sha256: &str,
    seal: &SealStreamReport,
    parity: &FourViewParityReceiptSummary,
    harding: &HardingFlashReceiptSummary,
    art_approval: &str,
) -> String {
    let canonical = format!(
        concat!(
            "{{",
            "\"acceptance_digest_sha256\":{},",
            "\"acceptance_passed\":{},",
            "\"art_approval\":{},",
            "\"chronicle_did\":{},",
            "\"current_stage\":{},",
            "\"harding_ceiling_hz\":\"{:.6}\",",
            "\"harding_fps\":\"{:.6}\",",
            "\"harding_frame_count\":{},",
            "\"harding_general_flashes_peak_per_sec\":\"{:.6}\",",
            "\"harding_master_sha256_hex\":{},",
            "\"harding_passed\":{},",
            "\"harding_receipt_sha256\":{},",
            "\"harding_red_flashes_peak_per_sec\":\"{:.6}\",",
            "\"parity_all_passed\":{},",
            "\"parity_issuer_pk_digest\":{},",
            "\"parity_min_depth_iou_bps\":{},",
            "\"parity_min_ms_ssim_bps\":{},",
            "\"parity_min_silhouette_iou_bps\":{},",
            "\"parity_mldsa65_signed\":{},",
            "\"parity_receipt_sha256\":{},",
            "\"parity_rendered_views_sha256\":{},",
            "\"parity_source_scene_sha256\":{},",
            "\"parity_thermal_sanity_passed\":{},",
            "\"parity_total_inverted_normal_pixels\":{},",
            "\"parity_vibescript_sha256\":{},",
            "\"parity_view_count\":{},",
            "\"schema\":{},",
            "\"stage9_entity_count\":{},",
            "\"stage9_hmc_sha256\":{},",
            "\"stage9_maturity_tier\":{},",
            "\"stage9_page_aligned_4096\":{},",
            "\"stage9_stage\":{},",
            "\"stage9_tier_chunk_count\":{},",
            "\"stage9_total_bundle_bytes\":{},",
            "\"title\":{}",
            "}}"
        ),
        escape_json_str(acceptance_digest_sha256),
        acceptance_passed,
        escape_json_str(art_approval),
        escape_json_str(chronicle_did),
        escape_json_str(current_stage),
        harding.ceiling_hz,
        harding.fps,
        harding.frame_count,
        harding.general_flashes_peak_per_sec,
        escape_json_str(&harding.master_sha256_hex),
        harding.passed,
        escape_json_str(&harding.harding_receipt_sha256),
        harding.red_flashes_peak_per_sec,
        parity.all_passed,
        escape_json_str(&parity.issuer_pk_digest),
        parity.min_depth_iou_bps,
        parity.min_ms_ssim_bps,
        parity.min_silhouette_iou_bps,
        parity.mldsa65_signed,
        escape_json_str(&parity.parity_receipt_sha256),
        escape_json_str(&parity.rendered_views_sha256),
        escape_json_str(&parity.source_scene_sha256),
        parity.thermal_sanity_passed,
        parity.total_inverted_normal_pixels,
        escape_json_str(&parity.vibescript_sha256),
        parity.view_count,
        escape_json_str(QPROD_STAGE9_RELEASE_RECEIPT_SCHEMA),
        seal.entity_count,
        escape_json_str(&seal.hmc_sha256),
        escape_json_str(&seal.maturity_tier),
        seal.page_aligned_4096,
        escape_json_str(&seal.stage),
        seal.tier_chunk_count,
        seal.total_bundle_bytes,
        escape_json_str(title),
    );
    sha256_hex(canonical.as_bytes())
}

/// Emit a fail-closed [`QprodStage9ReleaseReceipt`].
/// Verifies ML-DSA-65 4-view parity, Harding `< 3.0 Hz`, and `harding.master_sha256_hex == hmc_sha256`
/// **BEFORE** calling [`verify_and_seal_chronicle_stage9`] so a failed gate never mutates `ledger`.
pub fn emit_stage9_release_receipt(
    ledger: &mut QprodPipelineLedger,
    hmc_override: Option<&Path>,
    parity_json_path: &Path,
    harding_json_path: &Path,
    max_index_bytes: Option<u64>,
    actor: impl Into<String>,
) -> Result<QprodStage9ReleaseReceipt, String> {
    if let Some(reason) = &ledger.safeguard_halt_reason {
        return Err(format!("Pipeline is paused under safeguard_halt: {reason}"));
    }
    if !ledger.acceptance_passed {
        return Err("Stage-9 release receipt requires STAGE-7:ACCEPT pass".into());
    }
    if !matches!(
        ledger.current_stage,
        QprodStage::Stage8Derive | QprodStage::Stage9SealAndStream
    ) {
        return Err(format!(
            "Stage-9 release receipt requires STAGE-8:DERIVE or STAGE-9:SEAL-STREAM (current stage is {})",
            ledger.current_stage.code()
        ));
    }
    let accept_sha = ledger
        .acceptance_digest_sha256
        .clone()
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("Pipeline ledger missing valid 64-hex acceptance_digest_sha256")?;
    parse_non_zero_sha256_value(&Value::String(accept_sha.clone()), "acceptance_digest_sha256")?;

    let resolved_hmc = match hmc_override {
        Some(p) => p.to_path_buf(),
        None => ledger
            .sealed_hmc_path
            .as_deref()
            .map(std::path::PathBuf::from)
            .ok_or("No --hmc path supplied and ledger has no sealed_hmc_path")?,
    };
    let hmc_raw = std::fs::read(&resolved_hmc)
        .map_err(|e| format!("Failed reading Chronicle .hmc '{}': {e}", resolved_hmc.display()))?;
    let pre_seal_hmc_sha256 = sha256_hex(&hmc_raw);

    // 1. Cryptographically verify ML-DSA-65 4-view parity BEFORE mutating ledger.
    let parity_bytes = std::fs::read(parity_json_path).map_err(|e| {
        format!(
            "Failed reading 4-view parity JSON '{}': {e}",
            parity_json_path.display()
        )
    })?;
    let parity = verify_four_view_parity_json(&parity_bytes)?;
    if !parity.mldsa65_signed {
        return Err("4-view parity receipt must carry a verified ML-DSA-65 signature".into());
    }

    // 2. Verify Harding < 3.0 Hz and cross-bind master_sha256_hex == hmc_sha256 BEFORE mutating ledger.
    let harding_bytes = std::fs::read(harding_json_path).map_err(|e| {
        format!(
            "Failed reading Harding safety JSON '{}': {e}",
            harding_json_path.display()
        )
    })?;
    let harding = verify_harding_safety_json(&harding_bytes)?;
    if harding.master_sha256_hex != pre_seal_hmc_sha256 {
        return Err(format!(
            "Cross-receipt binding FAILED: Harding master_sha256_hex ({}) != Chronicle .hmc SHA-256 ({pre_seal_hmc_sha256})",
            harding.master_sha256_hex
        ));
    }

    // 3. Verify 4 KB-aligned QBDL v1 OntologicalIndex and transition ledger to STAGE-9:SEAL-STREAM.
    let seal = verify_and_seal_chronicle_stage9(ledger, &resolved_hmc, max_index_bytes, actor)?;
    if ledger.current_stage != QprodStage::Stage9SealAndStream
        || !seal.page_aligned_4096
        || seal.hmc_sha256 != pre_seal_hmc_sha256
    {
        return Err("Stage-9 seal failed 4 KB alignment or SHA-256 consistency check".into());
    }

    let art_approval = "PENDING_HUMAN_REVIEW".to_string();
    let current_stage = ledger.current_stage.code().to_string();
    let receipt_sha256 = compute_release_receipt_digest(
        &ledger.chronicle_did,
        &ledger.title,
        &current_stage,
        true,
        &accept_sha,
        &seal,
        &parity,
        &harding,
        &art_approval,
    );

    Ok(QprodStage9ReleaseReceipt {
        schema: QPROD_STAGE9_RELEASE_RECEIPT_SCHEMA.into(),
        chronicle_did: ledger.chronicle_did.clone(),
        title: ledger.title.clone(),
        current_stage,
        acceptance_passed: true,
        acceptance_digest_sha256: accept_sha,
        stage9_seal: seal,
        four_view_parity: parity,
        harding_safety: harding,
        art_approval,
        gate_passed: true,
        receipt_sha256,
    })
}

/// Verify a serialized [`QprodStage9ReleaseReceipt`] fail-closed, including cross-receipt binding
/// and recomputing `receipt_sha256` across all fields.
pub fn verify_stage9_release_receipt_bytes(raw_bytes: &[u8]) -> Result<QprodStage9ReleaseReceipt, String> {
    let receipt: QprodStage9ReleaseReceipt = serde_json::from_slice(raw_bytes)
        .map_err(|e| format!("Invalid QprodStage9ReleaseReceipt JSON: {e}"))?;
    if receipt.schema != QPROD_STAGE9_RELEASE_RECEIPT_SCHEMA {
        return Err(format!("Unsupported release receipt schema '{}'", receipt.schema));
    }
    if !receipt.gate_passed || !receipt.acceptance_passed {
        return Err("Release receipt reports gate_passed=false or acceptance_passed=false".into());
    }
    if receipt.current_stage != QprodStage::Stage9SealAndStream.code()
        || receipt.stage9_seal.stage != QprodStage::Stage9SealAndStream.code()
        || !receipt.stage9_seal.page_aligned_4096
        || receipt.stage9_seal.total_bundle_bytes == 0
    {
        return Err("Release receipt fails STAGE-9:SEAL-STREAM 4 KB alignment invariants".into());
    }
    parse_non_zero_sha256_value(&Value::String(receipt.acceptance_digest_sha256.clone()), "acceptance_digest_sha256")?;
    let hmc_sha = parse_non_zero_sha256_value(&Value::String(receipt.stage9_seal.hmc_sha256.clone()), "stage9_seal.hmc_sha256")?;

    let p = &receipt.four_view_parity;
    parse_non_zero_sha256_value(&Value::String(p.parity_receipt_sha256.clone()), "parity_receipt_sha256")?;
    parse_non_zero_sha256_value(&Value::String(p.source_scene_sha256.clone()), "source_scene_sha256")?;
    parse_non_zero_sha256_value(&Value::String(p.vibescript_sha256.clone()), "vibescript_sha256")?;
    parse_non_zero_sha256_value(&Value::String(p.rendered_views_sha256.clone()), "rendered_views_sha256")?;
    parse_non_zero_sha256_value(&Value::String(p.issuer_pk_digest.clone()), "issuer_pk_digest")?;
    if !p.mldsa65_signed
        || !p.all_passed
        || !p.thermal_sanity_passed
        || p.view_count != 4
        || p.total_inverted_normal_pixels != 0
        || p.min_silhouette_iou_bps < PARITY_MIN_SILHOUETTE_IOU_BPS
        || p.min_depth_iou_bps < PARITY_MIN_DEPTH_IOU_BPS
        || p.min_ms_ssim_bps < PARITY_MIN_MS_SSIM_BPS
    {
        return Err("Release receipt 4-view parity summary violates ML-DSA-65 or threshold invariants".into());
    }

    let h = &receipt.harding_safety;
    parse_non_zero_sha256_value(&Value::String(h.harding_receipt_sha256.clone()), "harding_receipt_sha256")?;
    let master_sha = parse_non_zero_sha256_value(&Value::String(h.master_sha256_hex.clone()), "master_sha256_hex")?;
    if master_sha != hmc_sha {
        return Err(format!(
            "Release receipt cross-binding mismatch: harding.master_sha256_hex ({master_sha}) != stage9_seal.hmc_sha256 ({hmc_sha})"
        ));
    }
    if !h.passed
        || !h.fps.is_finite()
        || h.fps <= 0.0
        || h.frame_count < 2
        || !(0.0..HARDING_STRICT_CEILING_HZ).contains(&h.general_flashes_peak_per_sec)
        || !(0.0..HARDING_STRICT_CEILING_HZ).contains(&h.red_flashes_peak_per_sec)
    {
        return Err("Release receipt Harding safety summary violates < 3.0 Hz invariants".into());
    }

    let expected = compute_release_receipt_digest(
        &receipt.chronicle_did,
        &receipt.title,
        &receipt.current_stage,
        receipt.acceptance_passed,
        &receipt.acceptance_digest_sha256,
        &receipt.stage9_seal,
        &receipt.four_view_parity,
        &receipt.harding_safety,
        &receipt.art_approval,
    );
    if receipt.receipt_sha256 != expected {
        return Err(format!(
            "Release receipt SHA-256 tamper detected (expected {expected}, got {})",
            receipt.receipt_sha256
        ));
    }
    Ok(receipt)
}
