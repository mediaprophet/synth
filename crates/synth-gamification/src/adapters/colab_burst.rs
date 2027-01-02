// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Zero-float adapter for the 5-step `synth_colab` quarantine-to-master
//! remediation protocol (Doc 11 §5, N3 Rule 17).

use serde::{Deserialize, Serialize};

use crate::proof_bundle::DeterministicProofBundle;
use crate::types::{is_valid_sha256_hex, sha256_hex, GamError, BPS_ONE};

/// Exact count of sequential remediation gates required before a Colab burst
/// asset may leave quarantine and mark `STAGE-4:CRAFT` complete (Rule 17).
pub const COLAB_REMEDIATION_REQUIRED_STEPS: u8 = 5;

/// Completion ceiling in bps (`25.00%`) while a Colab burst remains in
/// quarantine (`colab_remediation_steps_passed < 5`).
pub const COLAB_QUARANTINE_MAX_COMPLETION_BPS: u64 = 2_500;

/// Canonical 5-step quarantine-to-master remediation checklist names (Doc 11 §5).
pub const COLAB_REMEDIATION_STEP_NAMES: [&str; 5] = [
    "colab.01_staged_quarantine",
    "colab.02_topology_cleanup_retopo",
    "colab.03_uv_and_cage_rebake",
    "colab.04_albedo_delight_emf_fit",
    "colab.05_holo_seal_and_steward_promote",
];

/// Integer-only status report for a `synth_colab` generative 3D burst undergoing
/// quarantine-to-master remediation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColabBurstReport {
    pub colab_remediation_steps_passed: u8,
    pub quarantined: bool,
    pub holo_v2_sealed: bool,
    pub steward_approved_by_did: Option<String>,
    pub artifact_sha256: String,
}

impl ColabBurstReport {
    /// Validate field invariants fail-closed (`steps <= 5`, optional SHA-256 format).
    pub fn validate(&self) -> Result<(), GamError> {
        if self.colab_remediation_steps_passed > COLAB_REMEDIATION_REQUIRED_STEPS {
            return Err(GamError::Invariant(format!(
                "colab_remediation_steps_passed ({}) exceeds {COLAB_REMEDIATION_REQUIRED_STEPS}",
                self.colab_remediation_steps_passed
            )));
        }
        if !self.artifact_sha256.is_empty() && !is_valid_sha256_hex(&self.artifact_sha256) {
            return Err(GamError::InvalidDigest(format!(
                "colab artifact_sha256 invalid: {}",
                self.artifact_sha256
            )));
        }
        Ok(())
    }

    /// Maximum permitted completion progress in basis points (`0..=BPS_ONE`).
    ///
    /// Quarantined or partially remediated bursts (`steps < 5`) are capped at
    /// `2500 bps` (`25.00%`); full `10000 bps` requires all 5 steps, a valid
    /// Holographic `.10d` v2 seal, and natural-person Steward promotion.
    pub fn max_completion_bps(&self) -> Result<u64, GamError> {
        self.validate()?;
        if self.colab_remediation_steps_passed == 0 {
            return Ok(0);
        }
        if evaluate_colab_burst(self)? {
            Ok(BPS_ONE)
        } else {
            Ok(COLAB_QUARANTINE_MAX_COMPLETION_BPS)
        }
    }
}

/// Fail-closed evaluation of Rule 17 (`colab_remediation_steps_passed == 5`).
///
/// Returns `Ok(true)` iff all 5 remediation steps passed, `holo_v2_sealed` is
/// `true`, `artifact_sha256` is a valid digest, and a non-empty natural-person
/// `steward_approved_by_did` promoted the asset out of quarantine.
pub fn evaluate_colab_burst(report: &ColabBurstReport) -> Result<bool, GamError> {
    report.validate()?;
    let steward_ok = report
        .steward_approved_by_did
        .as_deref()
        .is_some_and(|did| !did.trim().is_empty());
    Ok(report.colab_remediation_steps_passed == COLAB_REMEDIATION_REQUIRED_STEPS
        && !report.quarantined
        && report.holo_v2_sealed
        && steward_ok
        && is_valid_sha256_hex(&report.artifact_sha256))
}

/// Returns `true` if `claimed_complete` asserts completion while Rule 17
/// remediation is incomplete (`PrematureCompletionViolation`).
pub fn is_premature_completion(
    report: &ColabBurstReport,
    claimed_complete: bool,
) -> Result<bool, GamError> {
    let complete = evaluate_colab_burst(report)?;
    Ok(claimed_complete && !complete)
}

/// Evaluate `report` and attach its canonical SHA-256 sub-proof digest to
/// `bundle`, forcing `bundle.verified = false` fail-closed on incomplete remediation.
pub fn apply_to_proof_bundle(
    report: &ColabBurstReport,
    bundle: &mut DeterministicProofBundle,
) -> Result<bool, GamError> {
    let ok = evaluate_colab_burst(report)?;
    if !bundle.artifact_sha256.is_empty()
        && !report.artifact_sha256.is_empty()
        && bundle.artifact_sha256 != report.artifact_sha256
    {
        return Err(GamError::InvalidDigest(format!(
            "colab artifact_sha256 ({}) mismatches bundle ({})",
            report.artifact_sha256, bundle.artifact_sha256
        )));
    }
    if !ok {
        bundle.verified = false;
    }
    let encoded =
        serde_json::to_vec(report).map_err(|e| GamError::Serialization(e.to_string()))?;
    bundle
        .sub_proof_digests
        .insert("colab_burst:remediation".into(), sha256_hex(&encoded));
    bundle.sealed_digest_sha256.clear();
    Ok(ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remediated_report() -> ColabBurstReport {
        ColabBurstReport {
            colab_remediation_steps_passed: 5,
            quarantined: false,
            holo_v2_sealed: true,
            steward_approved_by_did: Some("did:qi:natural-person-steward".into()),
            artifact_sha256: sha256_hex(b"remediated-holo-v2"),
        }
    }

    #[test]
    fn rule_17_requires_exact_five_steps_steward_promotion_and_holo_seal() {
        let ok = remediated_report();
        assert!(evaluate_colab_burst(&ok).unwrap());
        assert_eq!(ok.max_completion_bps().unwrap(), BPS_ONE);
        assert!(!is_premature_completion(&ok, true).unwrap());

        for steps in 0..5 {
            let mut partial = remediated_report();
            partial.colab_remediation_steps_passed = steps;
            assert!(!evaluate_colab_burst(&partial).unwrap());
            assert!(is_premature_completion(&partial, true).unwrap());
            let cap = partial.max_completion_bps().unwrap();
            assert_eq!(cap, if steps == 0 { 0 } else { 2_500 });
        }
    }

    #[test]
    fn fails_closed_when_still_quarantined_unsealed_or_missing_steward() {
        let mut q = remediated_report();
        q.quarantined = true;
        assert!(!evaluate_colab_burst(&q).unwrap());

        let mut unsealed = remediated_report();
        unsealed.holo_v2_sealed = false;
        assert!(!evaluate_colab_burst(&unsealed).unwrap());

        let mut no_steward = remediated_report();
        no_steward.steward_approved_by_did = Some("  ".into());
        assert!(!evaluate_colab_burst(&no_steward).unwrap());

        let mut no_hash = remediated_report();
        no_hash.artifact_sha256.clear();
        assert!(!evaluate_colab_burst(&no_hash).unwrap());
    }

    #[test]
    fn rejects_invalid_step_counts_and_bad_digests() {
        let mut over = remediated_report();
        over.colab_remediation_steps_passed = 6;
        assert!(matches!(
            evaluate_colab_burst(&over),
            Err(GamError::Invariant(_))
        ));

        let mut bad_hex = remediated_report();
        bad_hex.artifact_sha256 = "not-a-sha256".into();
        assert!(matches!(
            evaluate_colab_burst(&bad_hex),
            Err(GamError::InvalidDigest(_))
        ));
    }

    #[test]
    fn proof_bundle_marks_unverified_when_remediation_incomplete() {
        let mut partial = remediated_report();
        partial.colab_remediation_steps_passed = 4;
        let mut bundle = DeterministicProofBundle {
            bundle_id: "b-colab".into(),
            objective_id: "obj-colab".into(),
            provider_id: "prov-a".into(),
            verified: true,
            sealed_digest_sha256: sha256_hex(b"old"),
            ..Default::default()
        };
        assert!(!apply_to_proof_bundle(&partial, &mut bundle).unwrap());
        assert!(!bundle.verified);
        assert!(bundle.sealed_digest_sha256.is_empty());
        assert!(is_valid_sha256_hex(
            &bundle.sub_proof_digests["colab_burst:remediation"]
        ));
    }
}
