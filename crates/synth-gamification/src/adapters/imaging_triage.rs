// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Zero-float diagnostic imaging tile triage adapter and `VisualTriageProfile`
//! context gates (Doc 08 Source 3, Doc 11 §4, N3 Rule 15).

use serde::{Deserialize, Serialize};

use crate::proof_bundle::DeterministicProofBundle;
use crate::types::{div_round_bankers_u128, sha256_hex, GamError, BPS_ONE};

/// Rule 15 foreground black-void hard-fail threshold for `NocturnalLowKey`
/// scenes (`>= 1500 bps`, i.e., `>= 15.00%`).
pub const NOCTURNAL_FOREGROUND_BLACK_VOID_FAIL_BPS: u64 = 1_500;

/// Rule 15 foreground black-void hard-fail threshold for standard non-nocturnal,
/// non-space contexts (`>= 500 bps`, i.e., `>= 5.00%`).
pub const STANDARD_FOREGROUND_BLACK_VOID_FAIL_BPS: u64 = 500;

/// Eight context-specific visual triage profiles declared at `STAGE-2:SPECIFY`
/// and inherited fail-closed by `STAGE-6` imaging verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum VisualTriageProfile {
    StandardDaylight,
    NocturnalLowKey,
    StudioTurntable,
    InteriorWarm,
    Underwater,
    SpaceVacuum,
    StylizedFlat,
    MacroDetail,
}

impl VisualTriageProfile {
    /// Returns `true` for lighting environments where dark unoccluded sky or
    /// water backdrops are expected and must not fail whole-frame black void.
    pub const fn allows_dark_backdrop(self) -> bool {
        matches!(self, Self::NocturnalLowKey | Self::SpaceVacuum | Self::Underwater)
    }
}

/// Aggregated integer-only diagnostic tile triage telemetry for an asset's
/// multi-view imaging pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileTriageReport {
    pub profile: VisualTriageProfile,
    pub total_tiles: u32,
    pub failed_tiles: u32,
    pub inverted_normal_pixels: u64,
    pub foreground_black_void_ratio_bps: u64,
    #[serde(default)]
    pub magenta_sentinel_ratio_bps: u64,
    pub non_finite_pixels: u64,
    pub triage_passed: bool,
}

/// Compute exact integer foreground black-void ratio in basis points
/// (`0..=BPS_ONE`) using banker's rounding (`div_round_bankers_u128`).
pub fn compute_foreground_black_void_ratio_bps(
    foreground_pixels: u64,
    black_void_pixels: u64,
) -> Result<u64, GamError> {
    if black_void_pixels > foreground_pixels {
        return Err(GamError::Invariant(format!(
            "black_void_pixels ({black_void_pixels}) exceeds foreground_pixels ({foreground_pixels})"
        )));
    }
    if foreground_pixels == 0 {
        return Ok(0);
    }
    let ratio = div_round_bankers_u128(
        u128::from(black_void_pixels) * u128::from(BPS_ONE),
        u128::from(foreground_pixels),
    );
    Ok(ratio as u64)
}

/// Fail-closed evaluation of a [`TileTriageReport`].
///
/// Rejects invalid invariants (`foreground_black_void_ratio_bps > BPS_ONE`,
/// `magenta_sentinel_ratio_bps > BPS_ONE`, or `failed_tiles > total_tiles`)
/// with `Err(GamError::Invariant(_))`, and hard fails (`Ok(false)`) when
/// `total_tiles == 0`, `!triage_passed`, `inverted_normal_pixels > 0`,
/// `non_finite_pixels > 0`, `failed_tiles > 0`, `magenta_sentinel_ratio_bps > 0`,
/// or Rule 15 foreground black-void limits are breached (`>= 1500 bps` for
/// `NocturnalLowKey`, `>= 500 bps` for standard non-space contexts; only
/// `SpaceVacuum` permits dark sky/void backdrops beyond `1500 bps`).
pub fn evaluate_tile_triage(report: &TileTriageReport) -> Result<bool, GamError> {
    if report.foreground_black_void_ratio_bps > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "foreground_black_void_ratio_bps {} exceeds {BPS_ONE}",
            report.foreground_black_void_ratio_bps
        )));
    }
    if report.magenta_sentinel_ratio_bps > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "magenta_sentinel_ratio_bps {} exceeds {BPS_ONE}",
            report.magenta_sentinel_ratio_bps
        )));
    }
    if report.failed_tiles > report.total_tiles {
        return Err(GamError::Invariant(format!(
            "failed_tiles ({}) exceeds total_tiles ({})",
            report.failed_tiles, report.total_tiles
        )));
    }

    if report.total_tiles == 0 || !report.triage_passed {
        return Ok(false);
    }
    if report.inverted_normal_pixels > 0 {
        return Ok(false);
    }
    if report.non_finite_pixels > 0 {
        return Ok(false);
    }
    if report.failed_tiles > 0 {
        return Ok(false);
    }
    if report.magenta_sentinel_ratio_bps > 0 {
        return Ok(false);
    }

    let black_void_fail = match report.profile {
        VisualTriageProfile::SpaceVacuum => false,
        VisualTriageProfile::NocturnalLowKey => {
            report.foreground_black_void_ratio_bps >= NOCTURNAL_FOREGROUND_BLACK_VOID_FAIL_BPS
        }
        VisualTriageProfile::StandardDaylight
        | VisualTriageProfile::StudioTurntable
        | VisualTriageProfile::InteriorWarm
        | VisualTriageProfile::Underwater
        | VisualTriageProfile::StylizedFlat
        | VisualTriageProfile::MacroDetail => {
            report.foreground_black_void_ratio_bps >= STANDARD_FOREGROUND_BLACK_VOID_FAIL_BPS
        }
    };
    if black_void_fail {
        return Ok(false);
    }

    Ok(true)
}

/// Evaluate `report` and record its canonical SHA-256 sub-proof digest inside
/// `bundle`, marking `bundle.verified = false` fail-closed if triage fails.
pub fn apply_triage_to_proof_bundle(
    report: &TileTriageReport,
    bundle: &mut DeterministicProofBundle,
) -> Result<bool, GamError> {
    let ok = evaluate_tile_triage(report)?;
    if !ok {
        bundle.verified = false;
    }
    let encoded =
        serde_json::to_vec(report).map_err(|e| GamError::Serialization(e.to_string()))?;
    bundle
        .sub_proof_digests
        .insert("imaging_triage:report".into(), sha256_hex(&encoded));
    bundle.sealed_digest_sha256.clear();
    Ok(ok)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::is_valid_sha256_hex;

    fn clean_report(profile: VisualTriageProfile) -> TileTriageReport {
        TileTriageReport {
            profile,
            total_tiles: 24,
            failed_tiles: 0,
            inverted_normal_pixels: 0,
            foreground_black_void_ratio_bps: 200,
            magenta_sentinel_ratio_bps: 0,
            non_finite_pixels: 0,
            triage_passed: true,
        }
    }

    #[test]
    fn all_eight_profiles_round_trip_and_pass_when_clean() {
        let profiles = [
            VisualTriageProfile::StandardDaylight,
            VisualTriageProfile::NocturnalLowKey,
            VisualTriageProfile::StudioTurntable,
            VisualTriageProfile::InteriorWarm,
            VisualTriageProfile::Underwater,
            VisualTriageProfile::SpaceVacuum,
            VisualTriageProfile::StylizedFlat,
            VisualTriageProfile::MacroDetail,
        ];
        assert_eq!(profiles.len(), 8);
        for profile in profiles {
            let report = clean_report(profile);
            assert!(evaluate_tile_triage(&report).unwrap());
            let round_trip: TileTriageReport =
                serde_json::from_str(&serde_json::to_string(&report).unwrap()).unwrap();
            assert_eq!(round_trip, report);
        }
        assert!(VisualTriageProfile::NocturnalLowKey.allows_dark_backdrop());
        assert!(VisualTriageProfile::SpaceVacuum.allows_dark_backdrop());
        assert!(VisualTriageProfile::Underwater.allows_dark_backdrop());
        assert!(!VisualTriageProfile::StandardDaylight.allows_dark_backdrop());
    }

    #[test]
    fn hard_fails_on_inverted_normals_non_finite_failed_tiles_and_false_flag() {
        let base = clean_report(VisualTriageProfile::StudioTurntable);

        let mut inv = base.clone();
        inv.inverted_normal_pixels = 1;
        assert!(!evaluate_tile_triage(&inv).unwrap());

        let mut non_fin = base.clone();
        non_fin.non_finite_pixels = 1;
        assert!(!evaluate_tile_triage(&non_fin).unwrap());

        let mut failed = base.clone();
        failed.failed_tiles = 1;
        assert!(!evaluate_tile_triage(&failed).unwrap());

        let mut upstream_false = base.clone();
        upstream_false.triage_passed = false;
        assert!(!evaluate_tile_triage(&upstream_false).unwrap());

        let mut zero_tiles = base.clone();
        zero_tiles.total_tiles = 0;
        assert!(!evaluate_tile_triage(&zero_tiles).unwrap());
    }

    #[test]
    fn rule_15_nocturnal_low_key_foreground_black_void_boundary() {
        let mut nocturnal = clean_report(VisualTriageProfile::NocturnalLowKey);
        nocturnal.foreground_black_void_ratio_bps = 1_499;
        assert!(evaluate_tile_triage(&nocturnal).unwrap());

        // Exact boundary 1500 bps triggers Rule 15 hard fail even when triage_passed == true.
        nocturnal.foreground_black_void_ratio_bps = 1_500;
        assert!(!evaluate_tile_triage(&nocturnal).unwrap());

        nocturnal.foreground_black_void_ratio_bps = 3_200;
        assert!(!evaluate_tile_triage(&nocturnal).unwrap());

        // SpaceVacuum permits dark sky/void backgrounds beyond 1500 bps when other gates pass.
        let mut space = clean_report(VisualTriageProfile::SpaceVacuum);
        space.foreground_black_void_ratio_bps = 1_500;
        assert!(evaluate_tile_triage(&space).unwrap());
        space.foreground_black_void_ratio_bps = BPS_ONE;
        assert!(evaluate_tile_triage(&space).unwrap());
    }

    #[test]
    fn rule_15_non_nocturnal_black_void_and_magenta_sentinel_fail_closed() {
        let mut daylight = clean_report(VisualTriageProfile::StandardDaylight);
        daylight.foreground_black_void_ratio_bps = BPS_ONE; // 10_000 bps (100% black void)
        assert!(!evaluate_tile_triage(&daylight).unwrap());

        let standard_profiles = [
            VisualTriageProfile::StandardDaylight,
            VisualTriageProfile::StudioTurntable,
            VisualTriageProfile::InteriorWarm,
            VisualTriageProfile::Underwater,
            VisualTriageProfile::StylizedFlat,
            VisualTriageProfile::MacroDetail,
        ];
        for profile in standard_profiles {
            let mut at_499 = clean_report(profile);
            at_499.foreground_black_void_ratio_bps = 499;
            assert!(evaluate_tile_triage(&at_499).unwrap());

            let mut at_500 = clean_report(profile);
            at_500.foreground_black_void_ratio_bps = 500;
            assert!(!evaluate_tile_triage(&at_500).unwrap());
        }

        // Any magenta missing-shader sentinel pixels (> 0 bps) fail across all profiles, including SpaceVacuum.
        for profile in [
            VisualTriageProfile::StandardDaylight,
            VisualTriageProfile::NocturnalLowKey,
            VisualTriageProfile::SpaceVacuum,
        ] {
            let mut magenta = clean_report(profile);
            magenta.magenta_sentinel_ratio_bps = 1;
            assert!(!evaluate_tile_triage(&magenta).unwrap());
        }

        // SpaceVacuum still enforces all non-void integrity gates.
        let mut space_bad_flag = clean_report(VisualTriageProfile::SpaceVacuum);
        space_bad_flag.triage_passed = false;
        assert!(!evaluate_tile_triage(&space_bad_flag).unwrap());

        let mut space_inv = clean_report(VisualTriageProfile::SpaceVacuum);
        space_inv.inverted_normal_pixels = 1;
        assert!(!evaluate_tile_triage(&space_inv).unwrap());

        let mut space_nan = clean_report(VisualTriageProfile::SpaceVacuum);
        space_nan.non_finite_pixels = 1;
        assert!(!evaluate_tile_triage(&space_nan).unwrap());

        let mut space_tiles = clean_report(VisualTriageProfile::SpaceVacuum);
        space_tiles.failed_tiles = 1;
        assert!(!evaluate_tile_triage(&space_tiles).unwrap());

        // Out-of-bounds magenta_sentinel_ratio_bps fails with GamError::Invariant.
        let mut bad_magenta = clean_report(VisualTriageProfile::StandardDaylight);
        bad_magenta.magenta_sentinel_ratio_bps = BPS_ONE + 1;
        assert!(matches!(
            evaluate_tile_triage(&bad_magenta),
            Err(GamError::Invariant(_))
        ));

        // Legacy JSON missing `magenta_sentinel_ratio_bps` deserializes cleanly via #[serde(default)].
        let legacy_json = r#"{
            "profile":"StandardDaylight",
            "total_tiles":12,
            "failed_tiles":0,
            "inverted_normal_pixels":0,
            "foreground_black_void_ratio_bps":100,
            "non_finite_pixels":0,
            "triage_passed":true
        }"#;
        let decoded: TileTriageReport = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(decoded.magenta_sentinel_ratio_bps, 0);
        assert!(evaluate_tile_triage(&decoded).unwrap());
    }

    #[test]
    fn rejects_invalid_invariants_and_computes_ratio_with_bankers_rounding() {
        let mut bad_bps = clean_report(VisualTriageProfile::StandardDaylight);
        bad_bps.foreground_black_void_ratio_bps = BPS_ONE + 1;
        assert!(matches!(
            evaluate_tile_triage(&bad_bps),
            Err(GamError::Invariant(_))
        ));

        let mut bad_tiles = clean_report(VisualTriageProfile::StandardDaylight);
        bad_tiles.total_tiles = 4;
        bad_tiles.failed_tiles = 5;
        assert!(matches!(
            evaluate_tile_triage(&bad_tiles),
            Err(GamError::Invariant(_))
        ));

        assert_eq!(compute_foreground_black_void_ratio_bps(0, 0).unwrap(), 0);
        assert_eq!(compute_foreground_black_void_ratio_bps(20_000, 1).unwrap(), 0);
        assert_eq!(compute_foreground_black_void_ratio_bps(20_000, 3).unwrap(), 2);
        assert_eq!(compute_foreground_black_void_ratio_bps(1_000, 150).unwrap(), 1_500);
        assert!(matches!(
            compute_foreground_black_void_ratio_bps(10, 11),
            Err(GamError::Invariant(_))
        ));
    }

    #[test]
    fn bundle_integration_marks_unverified_on_rule_15_failure() {
        let mut report = clean_report(VisualTriageProfile::NocturnalLowKey);
        report.foreground_black_void_ratio_bps = 1_500;
        let mut bundle = DeterministicProofBundle {
            bundle_id: "b-triage".into(),
            objective_id: "obj-triage".into(),
            provider_id: "prov-a".into(),
            verified: true,
            sealed_digest_sha256: sha256_hex(b"old"),
            ..Default::default()
        };
        assert!(!apply_triage_to_proof_bundle(&report, &mut bundle).unwrap());
        assert!(!bundle.verified);
        assert!(bundle.sealed_digest_sha256.is_empty());
        assert!(is_valid_sha256_hex(&bundle.sub_proof_digests["imaging_triage:report"]));
    }
}
