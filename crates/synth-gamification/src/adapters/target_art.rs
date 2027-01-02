// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Zero-float target-art parity evaluation and silhouette IoU calculation for
//! `STAGE-2:SPECIFY` -> `STAGE-6:ACTUATE` visual verification.

use serde::{Deserialize, Serialize};

use crate::proof_bundle::DeterministicProofBundle;
use crate::types::{div_round_bankers_u128, is_valid_sha256_hex, sha256_hex, GamError, BPS_ONE};

/// Default minimum `targetArtParityBps` floor (Doc 03 Domain B).
pub const DEFAULT_TARGET_ART_PARITY_MIN_BPS: u64 = 6_500;

/// Strict 4-view parity floor for `silhouette_iou_bps` (Doc 03 / Doc 08 / Doc 13).
pub const PARITY_MIN_SILHOUETTE_IOU_BPS: u64 = 9_200;

/// Documentary / scan color-checker delta-E 2000 ceiling (`3.000`, Doc 11).
pub const DOCUMENTARY_MAX_DELTA_E2000_MILLI: u64 = 3_000;

/// Deterministic integer-scaled target-art parity report comparing an authored
/// artifact against a Steward-locked target artwork pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetArtParityReport {
    pub target_pack_sha256: String,
    pub actual_artifact_sha256: String,
    pub silhouette_iou_bps: u64,
    pub radiance_parity_bps: u64,
    pub color_delta_e2000_milli: u64,
    pub views_checked: u32,
    pub passed: bool,
}

/// Compute exact integer silhouette Intersection-over-Union (IoU) in basis
/// points (`0..=BPS_ONE`) using banker's rounding (`div_round_bankers_u128`).
///
/// Rejects mismatched slice lengths and handles empty or all-`false` masks
/// cleanly without division by zero (returning `Ok(0)`).
pub fn compute_silhouette_iou_bps(
    target_mask: &[bool],
    actual_mask: &[bool],
) -> Result<u64, GamError> {
    if target_mask.len() != actual_mask.len() {
        return Err(GamError::Invariant(format!(
            "silhouette mask length mismatch: target={} actual={}",
            target_mask.len(),
            actual_mask.len()
        )));
    }
    if target_mask.is_empty() {
        return Ok(0);
    }

    let mut intersection: u128 = 0;
    let mut union: u128 = 0;
    for (&target_fg, &actual_fg) in target_mask.iter().zip(actual_mask.iter()) {
        if target_fg && actual_fg {
            intersection += 1;
        }
        if target_fg || actual_fg {
            union += 1;
        }
    }

    if union == 0 {
        return Ok(0);
    }

    let iou = div_round_bankers_u128(intersection * u128::from(BPS_ONE), union);
    Ok(iou as u64)
}

/// Compute equal-weighted composite target-art parity (`0..=BPS_ONE`) from
/// silhouette IoU and radiance parity using banker's rounding.
pub fn compute_target_art_composite_bps(
    silhouette_iou_bps: u64,
    radiance_parity_bps: u64,
) -> Result<u64, GamError> {
    if silhouette_iou_bps > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "silhouette_iou_bps {silhouette_iou_bps} exceeds {BPS_ONE}"
        )));
    }
    if radiance_parity_bps > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "radiance_parity_bps {radiance_parity_bps} exceeds {BPS_ONE}"
        )));
    }
    let avg = div_round_bankers_u128(
        u128::from(silhouette_iou_bps) + u128::from(radiance_parity_bps),
        2,
    );
    Ok(avg as u64)
}

/// Fail-closed validation of a [`TargetArtParityReport`] against integer
/// parity thresholds.
///
/// Validates lowercase 64-char SHA-256 hex digests on both `target_pack_sha256`
/// and `actual_artifact_sha256`, enforces `0..=BPS_ONE` bounds on bps metrics,
/// requires `views_checked > 0` and `report.passed == true`, and checks all
/// metric floors/ceilings.
pub fn evaluate_target_art_parity(
    report: &TargetArtParityReport,
    min_iou_bps: u64,
    min_radiance_bps: u64,
    max_delta_e_milli: u64,
) -> Result<bool, GamError> {
    if !is_valid_sha256_hex(&report.target_pack_sha256) {
        return Err(GamError::InvalidDigest(format!(
            "target_pack_sha256 is not valid lowercase 64-hex: {}",
            report.target_pack_sha256
        )));
    }
    if !is_valid_sha256_hex(&report.actual_artifact_sha256) {
        return Err(GamError::InvalidDigest(format!(
            "actual_artifact_sha256 is not valid lowercase 64-hex: {}",
            report.actual_artifact_sha256
        )));
    }
    if report.silhouette_iou_bps > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "silhouette_iou_bps {} exceeds {BPS_ONE}",
            report.silhouette_iou_bps
        )));
    }
    if report.radiance_parity_bps > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "radiance_parity_bps {} exceeds {BPS_ONE}",
            report.radiance_parity_bps
        )));
    }

    if !report.passed || report.views_checked == 0 {
        return Ok(false);
    }
    if report.silhouette_iou_bps < min_iou_bps {
        return Ok(false);
    }
    if report.radiance_parity_bps < min_radiance_bps {
        return Ok(false);
    }
    if report.color_delta_e2000_milli > max_delta_e_milli {
        return Ok(false);
    }

    Ok(true)
}

/// Evaluate `report` and record its canonical SHA-256 sub-proof digest inside
/// `bundle`, marking `bundle.verified = false` fail-closed if parity fails.
///
/// Rejects cross-asset proof replay fail-closed with [`GamError::InvalidDigest`]
/// whenever `bundle.artifact_sha256` is non-empty and differs from
/// `report.actual_artifact_sha256`.
pub fn apply_target_art_to_proof_bundle(
    report: &TargetArtParityReport,
    min_iou_bps: u64,
    min_radiance_bps: u64,
    max_delta_e_milli: u64,
    bundle: &mut DeterministicProofBundle,
) -> Result<bool, GamError> {
    let ok = evaluate_target_art_parity(report, min_iou_bps, min_radiance_bps, max_delta_e_milli)?;
    if !bundle.artifact_sha256.is_empty()
        && bundle.artifact_sha256 != report.actual_artifact_sha256
    {
        return Err(GamError::InvalidDigest(format!(
            "target-art actual_artifact_sha256 ({}) does not match bundle artifact_sha256 ({})",
            report.actual_artifact_sha256, bundle.artifact_sha256
        )));
    }
    if !ok {
        bundle.verified = false;
    }
    let encoded =
        serde_json::to_vec(report).map_err(|e| GamError::Serialization(e.to_string()))?;
    bundle
        .sub_proof_digests
        .insert("target_art:parity".into(), sha256_hex(&encoded));
    bundle.sealed_digest_sha256.clear();
    Ok(ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_report() -> TargetArtParityReport {
        TargetArtParityReport {
            target_pack_sha256: sha256_hex(b"target-pack-v1"),
            actual_artifact_sha256: sha256_hex(b"actual-10d-v2"),
            silhouette_iou_bps: 9_450,
            radiance_parity_bps: 8_900,
            color_delta_e2000_milli: 1_200,
            views_checked: 4,
            passed: true,
        }
    }

    #[test]
    fn silhouette_iou_exact_bankers_and_empty_masks() {
        assert_eq!(
            compute_silhouette_iou_bps(&[true, true, false], &[true, true, false]).unwrap(),
            BPS_ONE
        );
        assert_eq!(
            compute_silhouette_iou_bps(&[true, false], &[false, true]).unwrap(),
            0
        );
        assert_eq!(
            compute_silhouette_iou_bps(&[true, true, false, false], &[true, false, false, false])
                .unwrap(),
            5_000
        );
        // 1/3 -> 3333.33... -> 3333; 2/3 -> 6666.66... -> 6667
        assert_eq!(
            compute_silhouette_iou_bps(&[true, true, true], &[true, false, false]).unwrap(),
            3_333
        );
        assert_eq!(
            compute_silhouette_iou_bps(&[true, true, true], &[true, true, false]).unwrap(),
            6_667
        );

        // Exact half-to-even tie-breaking: 1*10000 / 20000 = 0.5 -> 0; 3*10000 / 20000 = 1.5 -> 2.
        let mut target = vec![true; 20_000];
        let mut actual_one = vec![false; 20_000];
        actual_one[0] = true;
        assert_eq!(compute_silhouette_iou_bps(&target, &actual_one).unwrap(), 0);
        actual_one[1] = true;
        actual_one[2] = true;
        assert_eq!(compute_silhouette_iou_bps(&target, &actual_one).unwrap(), 2);
        target[0] = true;

        // Empty slices and all-false masks return 0 cleanly without panicking.
        assert_eq!(compute_silhouette_iou_bps(&[], &[]).unwrap(), 0);
        assert_eq!(
            compute_silhouette_iou_bps(&[false, false, false], &[false, false, false]).unwrap(),
            0
        );

        // Mismatched lengths fail closed.
        assert!(matches!(
            compute_silhouette_iou_bps(&[true, false], &[true]),
            Err(GamError::Invariant(_))
        ));
        assert!(matches!(
            compute_silhouette_iou_bps(&[true], &[]),
            Err(GamError::Invariant(_))
        ));
    }

    #[test]
    fn evaluate_parity_validates_digests_bounds_and_fails_closed() {
        let base = valid_report();
        assert!(evaluate_target_art_parity(&base, 9_200, 8_500, 1_500).unwrap());

        // Exact boundary passes.
        assert!(evaluate_target_art_parity(&base, 9_450, 8_900, 1_200).unwrap());

        // Adversarial spoof: upstream marked passed=true, but a threshold fails.
        assert!(!evaluate_target_art_parity(&base, 9_451, 8_900, 1_200).unwrap());
        assert!(!evaluate_target_art_parity(&base, 9_450, 8_901, 1_200).unwrap());
        assert!(!evaluate_target_art_parity(&base, 9_450, 8_900, 1_199).unwrap());

        // Unreachable threshold > BPS_ONE fails closed as false.
        assert!(!evaluate_target_art_parity(&base, BPS_ONE + 1, 0, u64::MAX).unwrap());

        // passed=false fails closed even when metrics satisfy floors.
        let mut not_passed = base.clone();
        not_passed.passed = false;
        assert!(!evaluate_target_art_parity(&not_passed, 0, 0, u64::MAX).unwrap());

        // Zero views checked fails closed.
        let mut zero_views = base.clone();
        zero_views.views_checked = 0;
        assert!(!evaluate_target_art_parity(&zero_views, 0, 0, u64::MAX).unwrap());

        // Invalid digests rejected with GamError::InvalidDigest.
        let mut upper_target = base.clone();
        upper_target.target_pack_sha256 = upper_target.target_pack_sha256.to_ascii_uppercase();
        assert!(matches!(
            evaluate_target_art_parity(&upper_target, 0, 0, u64::MAX),
            Err(GamError::InvalidDigest(_))
        ));

        let mut short_actual = base.clone();
        short_actual.actual_artifact_sha256 = short_actual.actual_artifact_sha256[..63].into();
        assert!(matches!(
            evaluate_target_art_parity(&short_actual, 0, 0, u64::MAX),
            Err(GamError::InvalidDigest(_))
        ));

        // Out-of-range BPS rejected with GamError::Invariant.
        let mut bad_iou = base.clone();
        bad_iou.silhouette_iou_bps = BPS_ONE + 1;
        assert!(matches!(
            evaluate_target_art_parity(&bad_iou, 0, 0, u64::MAX),
            Err(GamError::Invariant(_))
        ));

        let mut bad_rad = base.clone();
        bad_rad.radiance_parity_bps = BPS_ONE + 1;
        assert!(matches!(
            evaluate_target_art_parity(&bad_rad, 0, 0, u64::MAX),
            Err(GamError::Invariant(_))
        ));
    }

    #[test]
    fn composite_and_bundle_integration_round_trip() {
        assert_eq!(compute_target_art_composite_bps(9_451, 8_900).unwrap(), 9_176);
        assert_eq!(compute_target_art_composite_bps(9_450, 8_901).unwrap(), 9_176);
        assert_eq!(compute_target_art_composite_bps(9_450, 8_900).unwrap(), 9_175);
        assert!(matches!(
            compute_target_art_composite_bps(BPS_ONE + 1, 0),
            Err(GamError::Invariant(_))
        ));

        let report = valid_report();
        let json = serde_json::to_string(&report).unwrap();
        let decoded: TargetArtParityReport = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, report);

        let mut bundle = DeterministicProofBundle {
            bundle_id: "b-ta".into(),
            objective_id: "obj-ta".into(),
            artifact_sha256: report.actual_artifact_sha256.clone(),
            provider_id: "prov-a".into(),
            verified: true,
            sealed_digest_sha256: sha256_hex(b"old"),
            ..Default::default()
        };
        assert!(!apply_target_art_to_proof_bundle(&report, 9_500, 8_500, 2_000, &mut bundle).unwrap());
        assert!(!bundle.verified);
        assert!(bundle.sealed_digest_sha256.is_empty());
        assert!(is_valid_sha256_hex(&bundle.sub_proof_digests["target_art:parity"]));
    }

    #[test]
    fn bundle_rejects_cross_asset_artifact_digest_replay() {
        let report = valid_report();
        let old_seal = sha256_hex(b"sealed-b");
        let mut bundle = DeterministicProofBundle {
            bundle_id: "b-other-asset".into(),
            objective_id: "obj-other".into(),
            artifact_sha256: sha256_hex(b"different-asset-10d-v2"),
            provider_id: "prov-a".into(),
            verified: true,
            sealed_digest_sha256: old_seal.clone(),
            ..Default::default()
        };

        let err = apply_target_art_to_proof_bundle(&report, 9_200, 8_500, 1_500, &mut bundle)
            .expect_err("replaying another asset's target-art report must fail closed");
        assert!(matches!(err, GamError::InvalidDigest(_)));
        assert!(bundle.verified);
        assert_eq!(bundle.sealed_digest_sha256, old_seal);
        assert!(!bundle.sub_proof_digests.contains_key("target_art:parity"));
    }
}
