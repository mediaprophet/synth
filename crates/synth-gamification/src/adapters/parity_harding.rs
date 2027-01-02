// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Zero-float adapter for FIPS 204 `ML-DSA-65`-signed 4-view visual parity
//! reports and ITU-R BT.1702 / `OUT-05` Harding flash-rate safety gates.

use serde::{Deserialize, Serialize};

use crate::proof_bundle::DeterministicProofBundle;
use crate::types::{is_valid_sha256_hex, sha256_hex, GamError, BPS_ONE};

/// Strict ITU-R BT.1702 / `OUT-05` Harding ceiling in exact SI `MilliHz`:
/// `< 3000 mHz` (`< 3.0 Hz`). Exact `3000 mHz` MUST fail closed.
pub const HARDING_MAX_FLASH_MILLI_HZ_EXCLUSIVE: u64 = 3_000;

/// Exact number of canonical orthographic/perspective views required for 4-view parity.
pub const PARITY_REQUIRED_VIEWS: u8 = 4;

/// Maximum permitted seam pixel delta in LSB (`<= 1` LSB for 4-view seam parity).
pub const PARITY_MAX_PIXEL_DIFF_LSB: u16 = 1;

/// Maximum permitted cut exposure jump in `milli_ev` (`<= 1500` = `1.5 EV`, Doc 03 Bronze floor).
pub const HARDING_MAX_CUT_EXPOSURE_JUMP_MILLI_EV: u64 = 1_500;

/// Integer-scaled ITU-R BT.1702 / `OUT-05` Harding flash & scene-cut continuity report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardingReport {
    pub general_flash_peak_milli_hz: u64,
    pub red_flash_peak_milli_hz: u64,
    pub luminance_jump_bps: u64,
    pub cut_exposure_jump_milli_ev: u64,
}

/// Evaluate the strict ITU-R BT.1702 Harding photosensitive flash-rate gate.
///
/// Both `general_flash_peak_milli_hz` and `red_flash_peak_milli_hz` MUST be strictly
/// less than `HARDING_MAX_FLASH_MILLI_HZ_EXCLUSIVE` (`3_000 mHz`). Exact `3_000 mHz` fails.
pub fn evaluate_harding_gate(report: &HardingReport) -> bool {
    report.general_flash_peak_milli_hz < HARDING_MAX_FLASH_MILLI_HZ_EXCLUSIVE
        && report.red_flash_peak_milli_hz < HARDING_MAX_FLASH_MILLI_HZ_EXCLUSIVE
}

/// Validate `luminance_jump_bps <= BPS_ONE` and check both the strict `< 3000 mHz`
/// Harding flash gate and the `<= 1500 milli_ev` scene-cut exposure continuity floor.
pub fn evaluate_harding_with_continuity(report: &HardingReport) -> Result<bool, GamError> {
    if report.luminance_jump_bps > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "luminance_jump_bps ({}) exceeds BPS_ONE ({BPS_ONE})",
            report.luminance_jump_bps
        )));
    }
    Ok(evaluate_harding_gate(report)
        && report.cut_exposure_jump_milli_ev <= HARDING_MAX_CUT_EXPOSURE_JUMP_MILLI_EV)
}

/// Signed 4-view visual & seam parity report (`FrontElevation`, `Isometric34`,
/// `OrthoTopDown`, `HeroCloseUp`) bound to an artifact SHA-256 and `ML-DSA-65` signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parity4ViewReport {
    pub artifact_sha256: String,
    pub ml_dsa_65_sig_valid: bool,
    pub views_matched: u8,
    pub max_pixel_diff_lsb: u16,
}

/// Fail-closed validation of a [`Parity4ViewReport`].
///
/// Returns `Err(GamError::InvalidDigest)` if `artifact_sha256` is not a valid 64-char
/// lowercase SHA-256 hex digest. Otherwise returns `Ok(true)` iff:
/// - `ml_dsa_65_sig_valid` is `true`,
/// - `views_matched == 4`, and
/// - `max_pixel_diff_lsb <= 1`.
pub fn evaluate_parity_4view(report: &Parity4ViewReport) -> Result<bool, GamError> {
    if !is_valid_sha256_hex(&report.artifact_sha256) {
        return Err(GamError::InvalidDigest(format!(
            "parity 4-view artifact_sha256 invalid: {}",
            report.artifact_sha256
        )));
    }
    Ok(report.ml_dsa_65_sig_valid
        && report.views_matched == PARITY_REQUIRED_VIEWS
        && report.max_pixel_diff_lsb <= PARITY_MAX_PIXEL_DIFF_LSB)
}

/// Compute a deterministic SHA-256 receipt digest over a `(HardingReport, Parity4ViewReport)` pair.
pub fn compute_parity_harding_digest(
    harding: &HardingReport,
    parity: &Parity4ViewReport,
) -> Result<String, GamError> {
    if !is_valid_sha256_hex(&parity.artifact_sha256) {
        return Err(GamError::InvalidDigest(parity.artifact_sha256.clone()));
    }
    let mut buf = Vec::with_capacity(160);
    buf.extend_from_slice(b"synthg:parity-harding/v1\0");
    buf.extend_from_slice(&harding.general_flash_peak_milli_hz.to_be_bytes());
    buf.extend_from_slice(&harding.red_flash_peak_milli_hz.to_be_bytes());
    buf.extend_from_slice(&harding.luminance_jump_bps.to_be_bytes());
    buf.extend_from_slice(&harding.cut_exposure_jump_milli_ev.to_be_bytes());
    buf.extend_from_slice(parity.artifact_sha256.as_bytes());
    buf.push(u8::from(parity.ml_dsa_65_sig_valid));
    buf.push(parity.views_matched);
    buf.extend_from_slice(&parity.max_pixel_diff_lsb.to_be_bytes());
    Ok(sha256_hex(&buf))
}

/// Ingest a `(HardingReport, Parity4ViewReport)` pair into a [`DeterministicProofBundle`].
///
/// Rejects digest mismatches against a non-empty `bundle.artifact_sha256` fail-closed,
/// sets `bundle.verified = false` if either gate fails, records the receipt digest in
/// `sub_proof_digests["parity_harding"]`, and clears `sealed_digest_sha256`.
pub fn apply_to_proof_bundle(
    harding: &HardingReport,
    parity: &Parity4ViewReport,
    bundle: &mut DeterministicProofBundle,
) -> Result<bool, GamError> {
    let parity_ok = evaluate_parity_4view(parity)?;
    if !bundle.artifact_sha256.is_empty() && bundle.artifact_sha256 != parity.artifact_sha256 {
        return Err(GamError::InvalidDigest(format!(
            "parity artifact_sha256 ({}) does not match bundle artifact_sha256 ({})",
            parity.artifact_sha256, bundle.artifact_sha256
        )));
    }
    let harding_ok = evaluate_harding_with_continuity(harding)?;
    let all_ok = parity_ok && harding_ok;
    if !all_ok {
        bundle.verified = false;
    }
    let digest = compute_parity_harding_digest(harding, parity)?;
    bundle
        .sub_proof_digests
        .insert("parity_harding".into(), digest);
    bundle.sealed_digest_sha256.clear();
    Ok(all_ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_harding(gen_mhz: u64, red_mhz: u64) -> HardingReport {
        HardingReport {
            general_flash_peak_milli_hz: gen_mhz,
            red_flash_peak_milli_hz: red_mhz,
            luminance_jump_bps: 1_200,
            cut_exposure_jump_milli_ev: 500,
        }
    }

    fn mk_parity() -> Parity4ViewReport {
        Parity4ViewReport {
            artifact_sha256: sha256_hex(b"asset-10d-v2"),
            ml_dsa_65_sig_valid: true,
            views_matched: 4,
            max_pixel_diff_lsb: 1,
        }
    }

    #[test]
    fn harding_gate_exact_2999_passes_and_exact_3000_fails() {
        assert_eq!(HARDING_MAX_FLASH_MILLI_HZ_EXCLUSIVE, 3_000);

        // Exact 2999 mHz on both channels MUST pass
        assert!(evaluate_harding_gate(&mk_harding(2_999, 2_999)));
        assert!(evaluate_harding_gate(&mk_harding(0, 2_999)));

        // Exact 3000 mHz on general, red, or both MUST fail
        assert!(!evaluate_harding_gate(&mk_harding(3_000, 0)));
        assert!(!evaluate_harding_gate(&mk_harding(0, 3_000)));
        assert!(!evaluate_harding_gate(&mk_harding(3_000, 3_000)));
        assert!(!evaluate_harding_gate(&mk_harding(3_001, 2_500)));
        assert!(!evaluate_harding_gate(&mk_harding(u64::MAX, 0)));
    }

    #[test]
    fn harding_continuity_validates_luminance_bounds_and_cut_jump() {
        let ok = HardingReport {
            general_flash_peak_milli_hz: 2_999,
            red_flash_peak_milli_hz: 1_500,
            luminance_jump_bps: BPS_ONE,
            cut_exposure_jump_milli_ev: HARDING_MAX_CUT_EXPOSURE_JUMP_MILLI_EV,
        };
        assert!(evaluate_harding_with_continuity(&ok).unwrap());

        let high_cut = HardingReport {
            cut_exposure_jump_milli_ev: HARDING_MAX_CUT_EXPOSURE_JUMP_MILLI_EV + 1,
            ..ok
        };
        assert!(!evaluate_harding_with_continuity(&high_cut).unwrap());

        let invalid_luma = HardingReport {
            luminance_jump_bps: BPS_ONE + 1,
            ..ok
        };
        assert!(matches!(
            evaluate_harding_with_continuity(&invalid_luma),
            Err(GamError::Invariant(_))
        ));
    }

    #[test]
    fn parity_4view_gate_checks_digest_sig_views_and_lsb_boundary() {
        let p = mk_parity();
        assert!(evaluate_parity_4view(&p).unwrap());

        let zero_lsb = Parity4ViewReport {
            max_pixel_diff_lsb: 0,
            ..p.clone()
        };
        assert!(evaluate_parity_4view(&zero_lsb).unwrap());

        let two_lsb = Parity4ViewReport {
            max_pixel_diff_lsb: 2,
            ..p.clone()
        };
        assert!(!evaluate_parity_4view(&two_lsb).unwrap());

        let three_views = Parity4ViewReport {
            views_matched: 3,
            ..p.clone()
        };
        assert!(!evaluate_parity_4view(&three_views).unwrap());

        let five_views = Parity4ViewReport {
            views_matched: 5,
            ..p.clone()
        };
        assert!(!evaluate_parity_4view(&five_views).unwrap());

        let unsigned = Parity4ViewReport {
            ml_dsa_65_sig_valid: false,
            ..p.clone()
        };
        assert!(!evaluate_parity_4view(&unsigned).unwrap());

        let bad_digest = Parity4ViewReport {
            artifact_sha256: p.artifact_sha256.to_ascii_uppercase(),
            ..p.clone()
        };
        assert!(matches!(
            evaluate_parity_4view(&bad_digest),
            Err(GamError::InvalidDigest(_))
        ));

        let empty_digest = Parity4ViewReport {
            artifact_sha256: String::new(),
            ..p
        };
        assert!(matches!(
            evaluate_parity_4view(&empty_digest),
            Err(GamError::InvalidDigest(_))
        ));
    }

    #[test]
    fn apply_to_proof_bundle_enforces_artifact_match_and_fail_closed_seal() {
        let parity = mk_parity();
        let harding_ok = mk_harding(2_999, 2_500);
        let mut bundle = DeterministicProofBundle {
            bundle_id: "b-ph-1".into(),
            objective_id: "obj-ph-1".into(),
            artifact_sha256: parity.artifact_sha256.clone(),
            provider_id: "prov-a".into(),
            verified: true,
            zero_js_eval: true,
            sealed_digest_sha256: sha256_hex(b"prior-seal"),
            ..Default::default()
        };

        assert!(apply_to_proof_bundle(&harding_ok, &parity, &mut bundle).unwrap());
        assert!(bundle.verified);
        assert!(bundle.sealed_digest_sha256.is_empty());
        assert!(is_valid_sha256_hex(&bundle.sub_proof_digests["parity_harding"]));

        // Exact 3000 mHz Harding violation forces verified = false
        let harding_fail = mk_harding(3_000, 1_000);
        bundle.sealed_digest_sha256 = sha256_hex(b"re-sealed");
        assert!(!apply_to_proof_bundle(&harding_fail, &parity, &mut bundle).unwrap());
        assert!(!bundle.verified);
        assert!(bundle.sealed_digest_sha256.is_empty());

        // Mismatched artifact_sha256 between bundle and parity report fails closed with InvalidDigest
        let mismatched = Parity4ViewReport {
            artifact_sha256: sha256_hex(b"different-artifact"),
            ..parity
        };
        assert!(matches!(
            apply_to_proof_bundle(&harding_ok, &mismatched, &mut bundle),
            Err(GamError::InvalidDigest(_))
        ));
    }

    #[test]
    fn serde_round_trip_for_harding_and_parity_reports() {
        let h = mk_harding(2_999, 1_250);
        let h_rt: HardingReport =
            serde_json::from_str(&serde_json::to_string(&h).unwrap()).unwrap();
        assert_eq!(h_rt, h);

        let p = mk_parity();
        let p_rt: Parity4ViewReport =
            serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(p_rt, p);
    }
}
