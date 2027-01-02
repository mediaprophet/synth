// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Zero-float adapter for 4-pass staged Art-Direction Dailies over
//! `{project}/.synth/annotations.json` (`annotations/v2`, Doc 11 §7).

use serde::{Deserialize, Serialize};

use crate::proof_bundle::DeterministicProofBundle;
use crate::types::{div_round_bankers_u128, sha256_hex, GamError, BPS_ONE};

/// Four sequential creative review passes in `STAGE-7:ACCEPT` (25% progress each).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DailiesPass {
    Blockout,
    LookDev,
    Polish,
    FinalMaster,
}

impl DailiesPass {
    /// Cumulative stage progress in basis points (`2500`, `5000`, `7500`, `10000`).
    pub const fn progress_bps(self) -> u64 {
        match self {
            Self::Blockout => 2_500,
            Self::LookDev => 5_000,
            Self::Polish => 7_500,
            Self::FinalMaster => BPS_ONE,
        }
    }
}

/// Integer-only summary of annotation resolution during a creative dailies pass.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnnotationResolutionReport {
    pub pass: DailiesPass,
    pub total_annotations: u32,
    pub resolved_annotations: u32,
    pub resolution_delta_bps: u64,
    pub steward_directed_revision: bool,
}

impl AnnotationResolutionReport {
    /// Validate invariants fail-closed (`resolved <= total`, `delta_bps <= BPS_ONE`).
    pub fn validate(&self) -> Result<(), GamError> {
        if self.resolved_annotations > self.total_annotations {
            return Err(GamError::Invariant(format!(
                "resolved_annotations ({}) exceeds total_annotations ({})",
                self.resolved_annotations, self.total_annotations
            )));
        }
        if self.resolution_delta_bps > BPS_ONE {
            return Err(GamError::Invariant(format!(
                "resolution_delta_bps ({}) exceeds {BPS_ONE}",
                self.resolution_delta_bps
            )));
        }
        Ok(())
    }

    /// Exact integer resolution ratio in basis points (`0..=BPS_ONE`) via banker's rounding.
    /// Returns `BPS_ONE` when `total_annotations == 0`.
    pub fn resolution_ratio_bps(&self) -> Result<u64, GamError> {
        self.validate()?;
        if self.total_annotations == 0 {
            return Ok(BPS_ONE);
        }
        let ratio = div_round_bankers_u128(
            u128::from(self.resolved_annotations) * u128::from(BPS_ONE),
            u128::from(self.total_annotations),
        );
        Ok(ratio as u64)
    }

    /// Returns `true` when rework was explicitly directed by a natural-person
    /// Steward and produced measurable visual/metric delta, exempting the
    /// revision from `TokenChurnViolation` (Doc 11 §7).
    pub fn is_token_churn_exempt(&self) -> bool {
        self.steward_directed_revision
            && (self.total_annotations == 0 || self.resolution_delta_bps > 0)
    }
}

/// Fail-closed evaluation of an [`AnnotationResolutionReport`].
///
/// Rejects invalid counts/bounds with `Err(GamError::Invariant(_))`, and fails
/// (`Ok(false)`) when:
/// - Any annotation remains unresolved (`resolved_annotations < total_annotations`), or
/// - Annotations were marked resolved (`resolved_annotations > 0`) with zero
///   measurable visual/metric delta (`resolution_delta_bps == 0`, catching fake
///   `addressed: true` flips per Doc 11 §7).
pub fn evaluate_annotation_resolution(
    report: &AnnotationResolutionReport,
) -> Result<bool, GamError> {
    report.validate()?;
    if report.resolved_annotations < report.total_annotations {
        return Ok(false);
    }
    if report.resolved_annotations > 0 && report.resolution_delta_bps == 0 {
        return Ok(false);
    }
    Ok(true)
}

/// Evaluate `report` and attach its canonical SHA-256 sub-proof digest inside
/// `bundle`, clearing `sealed_digest_sha256` and marking `verified = false` on failure.
pub fn apply_to_proof_bundle(
    report: &AnnotationResolutionReport,
    bundle: &mut DeterministicProofBundle,
) -> Result<bool, GamError> {
    let ok = evaluate_annotation_resolution(report)?;
    if !ok {
        bundle.verified = false;
    }
    let encoded =
        serde_json::to_vec(report).map_err(|e| GamError::Serialization(e.to_string()))?;
    bundle
        .sub_proof_digests
        .insert("annotations_dailies:resolution".into(), sha256_hex(&encoded));
    bundle.sealed_digest_sha256.clear();
    Ok(ok)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::is_valid_sha256_hex;

    fn mk_report(
        pass: DailiesPass,
        total: u32,
        resolved: u32,
        delta_bps: u64,
        steward_directed: bool,
    ) -> AnnotationResolutionReport {
        AnnotationResolutionReport {
            pass,
            total_annotations: total,
            resolved_annotations: resolved,
            resolution_delta_bps: delta_bps,
            steward_directed_revision: steward_directed,
        }
    }

    #[test]
    fn passes_progress_and_clean_resolution() {
        assert_eq!(DailiesPass::Blockout.progress_bps(), 2_500);
        assert_eq!(DailiesPass::LookDev.progress_bps(), 5_000);
        assert_eq!(DailiesPass::Polish.progress_bps(), 7_500);
        assert_eq!(DailiesPass::FinalMaster.progress_bps(), 10_000);

        let clean = mk_report(DailiesPass::LookDev, 6, 6, 420, true);
        assert!(evaluate_annotation_resolution(&clean).unwrap());
        assert_eq!(clean.resolution_ratio_bps().unwrap(), BPS_ONE);
        assert!(clean.is_token_churn_exempt());

        let zero_pins = mk_report(DailiesPass::Blockout, 0, 0, 0, false);
        assert!(evaluate_annotation_resolution(&zero_pins).unwrap());
        assert!(!zero_pins.is_token_churn_exempt());
    }

    #[test]
    fn catches_zero_delta_fake_resolution_and_unresolved_pins() {
        let fake_fix = mk_report(DailiesPass::Polish, 4, 4, 0, true);
        assert!(!evaluate_annotation_resolution(&fake_fix).unwrap());
        assert!(!fake_fix.is_token_churn_exempt());

        let partial = mk_report(DailiesPass::FinalMaster, 4, 3, 1_200, true);
        assert!(!evaluate_annotation_resolution(&partial).unwrap());
        assert_eq!(partial.resolution_ratio_bps().unwrap(), 7_500);
    }

    #[test]
    fn rejects_invalid_invariants_and_updates_proof_bundle() {
        let bad_counts = mk_report(DailiesPass::Blockout, 2, 3, 100, false);
        assert!(matches!(
            evaluate_annotation_resolution(&bad_counts),
            Err(GamError::Invariant(_))
        ));

        let bad_delta = mk_report(DailiesPass::Blockout, 2, 2, BPS_ONE + 1, false);
        assert!(matches!(
            evaluate_annotation_resolution(&bad_delta),
            Err(GamError::Invariant(_))
        ));

        let fake_fix = mk_report(DailiesPass::LookDev, 2, 2, 0, false);
        let mut bundle = DeterministicProofBundle {
            bundle_id: "b-dailies".into(),
            objective_id: "obj-dailies".into(),
            provider_id: "prov-a".into(),
            verified: true,
            sealed_digest_sha256: sha256_hex(b"old"),
            ..Default::default()
        };
        assert!(!apply_to_proof_bundle(&fake_fix, &mut bundle).unwrap());
        assert!(!bundle.verified);
        assert!(bundle.sealed_digest_sha256.is_empty());
        assert!(is_valid_sha256_hex(
            &bundle.sub_proof_digests["annotations_dailies:resolution"]
        ));
    }
}
