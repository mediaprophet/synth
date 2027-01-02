// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Zero-float adapter for the 5-track Neuro-Symbolic Evaluation & Benchmark
//! Harness (`synth.neuro-symbolic-tracks/v1`: T1 SOL, T2 Conservation & HMC
//! Membrane, T3 RLVR & SI Units, T4 `.p64` Throughput, T5 Authoring & Color).

use serde::{Deserialize, Serialize};

use crate::proof_bundle::DeterministicProofBundle;
use crate::types::{
    div_round_bankers_u128, is_valid_sha256_hex, sha256_hex, GamError, BPS_ONE,
};

/// Canonical schema identifier for 5-track neuro-symbolic reports.
pub const NEURO_SYMBOLIC_TRACKS_SCHEMA: &str = "synth.neuro-symbolic-tracks/v1";

/// Minimum valid neuro-symbolic track identifier (`T1`).
pub const MIN_TRACK_ID: u8 = 1;

/// Maximum valid neuro-symbolic track identifier (`T5`).
pub const MAX_TRACK_ID: u8 = 5;

/// Canonical names for Tracks 1..=5 of the neuro-symbolic benchmark harness.
pub const CANONICAL_TRACK_NAMES: [&str; 5] = [
    "T1-SOL-Shader-SLM-Occupancy",
    "T2-Conservation-Thermal-Membrane",
    "T3-RLVR-SI-Units-Advantage",
    "T4-P64-Throughput-Energy",
    "T5-Authoring-Colorimetry-PSO",
];

/// Integer-bps evaluation report for a single neuro-symbolic benchmark track (`1..=5`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeuroSymbolicTrackReport {
    pub track_id: u8,
    pub track_name: String,
    pub passed: bool,
    pub score_bps: u64,
    pub violation_count: u32,
    pub receipt_sha256: String,
}

/// Validate a slice of [`NeuroSymbolicTrackReport`] entries and compute their
/// exact mean integer-bps score via round-half-to-even (`div_round_bankers_u128`).
///
/// Enforces fail-closed invariants:
/// - `reports` must be non-empty.
/// - Every `track_id` must be in `1..=5` with no duplicates.
/// - Every `track_name` must be non-empty.
/// - Every `score_bps` must satisfy `score_bps <= BPS_ONE` (`10_000`).
/// - Every `receipt_sha256` must be a valid 64-character lowercase SHA-256 hex digest.
pub fn validate_track_reports(reports: &[NeuroSymbolicTrackReport]) -> Result<u64, GamError> {
    if reports.is_empty() {
        return Err(GamError::MissingMandatoryMetric(
            "neuro_symbolic_track_reports".into(),
        ));
    }

    let mut seen = [false; MAX_TRACK_ID as usize];
    let mut total_score_bps: u128 = 0;

    for report in reports {
        if !(MIN_TRACK_ID..=MAX_TRACK_ID).contains(&report.track_id) {
            return Err(GamError::Invariant(format!(
                "invalid neuro-symbolic track_id {} (expected {MIN_TRACK_ID}..={MAX_TRACK_ID})",
                report.track_id
            )));
        }
        let slot = (report.track_id - 1) as usize;
        if seen[slot] {
            return Err(GamError::Invariant(format!(
                "duplicate neuro-symbolic track_id {}",
                report.track_id
            )));
        }
        seen[slot] = true;

        if report.track_name.trim().is_empty() {
            return Err(GamError::MissingMandatoryMetric(format!(
                "track_name for track_id {}",
                report.track_id
            )));
        }
        if report.score_bps > BPS_ONE {
            return Err(GamError::Invariant(format!(
                "track {} score_bps ({}) exceeds BPS_ONE ({BPS_ONE})",
                report.track_id, report.score_bps
            )));
        }
        if !is_valid_sha256_hex(&report.receipt_sha256) {
            return Err(GamError::InvalidDigest(format!(
                "track {} receipt_sha256 invalid: {}",
                report.track_id, report.receipt_sha256
            )));
        }

        total_score_bps = total_score_bps.saturating_add(report.score_bps as u128);
    }

    let mean = div_round_bankers_u128(total_score_bps, reports.len() as u128);
    u64::try_from(mean)
        .map_err(|_| GamError::Invariant("mean neuro-symbolic score_bps overflows u64".into()))
}

/// Validate that all 5 canonical tracks (`1..=5`) are present and valid, returning
/// the exact mean integer-bps score across all 5 tracks.
pub fn validate_complete_suite(reports: &[NeuroSymbolicTrackReport]) -> Result<u64, GamError> {
    let mean = validate_track_reports(reports)?;
    if reports.len() != MAX_TRACK_ID as usize {
        return Err(GamError::MissingMandatoryMetric(format!(
            "expected all {MAX_TRACK_ID} neuro-symbolic tracks, got {}",
            reports.len()
        )));
    }
    Ok(mean)
}

/// Return `true` iff `reports` is valid, covers at least one track, and every track
/// passed with zero violations.
pub fn all_tracks_passed(reports: &[NeuroSymbolicTrackReport]) -> Result<bool, GamError> {
    validate_track_reports(reports)?;
    Ok(reports.iter().all(|r| r.passed && r.violation_count == 0))
}

/// Compute a deterministic, length-delimited SHA-256 digest over ordered track reports.
pub fn compute_suite_digest(reports: &[NeuroSymbolicTrackReport]) -> Result<String, GamError> {
    validate_track_reports(reports)?;
    let mut sorted: Vec<&NeuroSymbolicTrackReport> = reports.iter().collect();
    sorted.sort_by_key(|r| r.track_id);

    let mut buf = Vec::with_capacity(64 + sorted.len() * 128);
    buf.extend_from_slice(b"synthg:neuro-symbolic-tracks/v1\0");
    buf.extend_from_slice(&(sorted.len() as u64).to_be_bytes());
    for r in sorted {
        buf.push(r.track_id);
        buf.extend_from_slice(&(r.track_name.len() as u64).to_be_bytes());
        buf.extend_from_slice(r.track_name.as_bytes());
        buf.push(u8::from(r.passed));
        buf.extend_from_slice(&r.score_bps.to_be_bytes());
        buf.extend_from_slice(&r.violation_count.to_be_bytes());
        buf.extend_from_slice(r.receipt_sha256.as_bytes());
    }
    Ok(sha256_hex(&buf))
}

/// Ingest validated neuro-symbolic track reports into a [`DeterministicProofBundle`].
/// Fails `bundle.verified = false` if any track failed or recorded violations, binds
/// the deterministic suite digest into `sub_proof_digests["neuro_symbolic"]`, and
/// clears `sealed_digest_sha256` so the bundle must be re-sealed.
pub fn apply_to_proof_bundle(
    reports: &[NeuroSymbolicTrackReport],
    bundle: &mut DeterministicProofBundle,
) -> Result<u64, GamError> {
    let mean_bps = validate_track_reports(reports)?;
    let suite_digest = compute_suite_digest(reports)?;
    if reports.iter().any(|r| !r.passed || r.violation_count > 0) {
        bundle.verified = false;
    }
    bundle
        .sub_proof_digests
        .insert("neuro_symbolic".into(), suite_digest);
    bundle.sealed_digest_sha256.clear();
    Ok(mean_bps)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_track(track_id: u8, passed: bool, score_bps: u64, violations: u32) -> NeuroSymbolicTrackReport {
        let name = CANONICAL_TRACK_NAMES
            .get((track_id.saturating_sub(1)) as usize)
            .copied()
            .unwrap_or("T-Unknown")
            .to_string();
        NeuroSymbolicTrackReport {
            track_id,
            track_name: name,
            passed,
            score_bps,
            violation_count: violations,
            receipt_sha256: sha256_hex(format!("track-{track_id}").as_bytes()),
        }
    }

    #[test]
    fn validates_all_five_tracks_and_computes_exact_bankers_mean() {
        let all_five = vec![
            mk_track(5, true, 10_000, 0),
            mk_track(1, true, 9_500, 0),
            mk_track(3, true, 9_250, 0),
            mk_track(2, true, 9_750, 0),
            mk_track(4, true, 9_000, 0),
        ];
        // Sum = 47_500; 47_500 / 5 = 9_500
        assert_eq!(validate_track_reports(&all_five).unwrap(), 9_500);
        assert_eq!(validate_complete_suite(&all_five).unwrap(), 9_500);
        assert!(all_tracks_passed(&all_five).unwrap());

        // Banker's rounding half-to-even verification:
        // (10_000 + 9_999) / 2 = 9999.5 -> 10_000 (even)
        let round_up_even = vec![mk_track(1, true, 10_000, 0), mk_track(2, true, 9_999, 0)];
        assert_eq!(validate_track_reports(&round_up_even).unwrap(), 10_000);

        // (10_000 + 9_997) / 2 = 9998.5 -> 9_998 (even)
        let round_down_even = vec![mk_track(1, true, 10_000, 0), mk_track(2, true, 9_997, 0)];
        assert_eq!(validate_track_reports(&round_down_even).unwrap(), 9_998);

        // (8_001 + 8_002) / 2 = 8001.5 -> 8_002 (even)
        let tie_odd_q = vec![mk_track(1, true, 8_001, 0), mk_track(2, true, 8_002, 0)];
        assert_eq!(validate_track_reports(&tie_odd_q).unwrap(), 8_002);
    }

    #[test]
    fn rejects_empty_out_of_range_duplicate_and_over_bps_tracks() {
        assert!(matches!(
            validate_track_reports(&[]),
            Err(GamError::MissingMandatoryMetric(_))
        ));

        let track0 = vec![mk_track(0, true, 9_000, 0)];
        assert!(matches!(validate_track_reports(&track0), Err(GamError::Invariant(_))));

        let track6 = vec![mk_track(6, true, 9_000, 0)];
        assert!(matches!(validate_track_reports(&track6), Err(GamError::Invariant(_))));

        let dup = vec![mk_track(2, true, 9_000, 0), mk_track(2, true, 8_500, 0)];
        assert!(matches!(validate_track_reports(&dup), Err(GamError::Invariant(_))));

        let mut blank_name = mk_track(1, true, 9_000, 0);
        blank_name.track_name = "   ".into();
        assert!(matches!(
            validate_track_reports(&[blank_name]),
            Err(GamError::MissingMandatoryMetric(_))
        ));

        let over_bps = vec![mk_track(1, true, BPS_ONE + 1, 0)];
        assert!(matches!(validate_track_reports(&over_bps), Err(GamError::Invariant(_))));

        let subset = vec![mk_track(1, true, 9_000, 0), mk_track(2, true, 9_000, 0)];
        assert!(validate_track_reports(&subset).is_ok());
        assert!(matches!(
            validate_complete_suite(&subset),
            Err(GamError::MissingMandatoryMetric(_))
        ));
    }

    #[test]
    fn rejects_invalid_sha256_digests_and_marks_failed_bundle_unverified() {
        let mut upper_hex = mk_track(1, true, 9_500, 0);
        upper_hex.receipt_sha256 = upper_hex.receipt_sha256.to_ascii_uppercase();
        assert!(matches!(
            validate_track_reports(&[upper_hex]),
            Err(GamError::InvalidDigest(_))
        ));

        let mut short_hex = mk_track(1, true, 9_500, 0);
        short_hex.receipt_sha256 = "abcd".into();
        assert!(matches!(
            validate_track_reports(&[short_hex]),
            Err(GamError::InvalidDigest(_))
        ));

        let suite_a = vec![
            mk_track(1, true, 9_800, 0),
            mk_track(2, false, 4_000, 2),
        ];
        let suite_b = vec![suite_a[1].clone(), suite_a[0].clone()];
        assert_eq!(
            compute_suite_digest(&suite_a).unwrap(),
            compute_suite_digest(&suite_b).unwrap()
        );
        assert!(!all_tracks_passed(&suite_a).unwrap());

        let mut bundle = DeterministicProofBundle {
            bundle_id: "b-ns-1".into(),
            objective_id: "obj-ns-1".into(),
            artifact_sha256: sha256_hex(b"art"),
            provider_id: "prov-a".into(),
            verified: true,
            zero_js_eval: true,
            sealed_digest_sha256: sha256_hex(b"old-seal"),
            ..Default::default()
        };
        let mean = apply_to_proof_bundle(&suite_a, &mut bundle).unwrap();
        assert_eq!(mean, 6_900);
        assert!(!bundle.verified);
        assert!(bundle.sealed_digest_sha256.is_empty());
        assert!(is_valid_sha256_hex(&bundle.sub_proof_digests["neuro_symbolic"]));
    }

    #[test]
    fn json_round_trip_preserves_exact_integer_fields() {
        let rep = mk_track(3, true, 9_650, 0);
        let encoded = serde_json::to_string(&rep).unwrap();
        let decoded: NeuroSymbolicTrackReport = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, rep);
        assert_eq!(validate_track_reports(&[decoded]).unwrap(), 9_650);
    }
}
