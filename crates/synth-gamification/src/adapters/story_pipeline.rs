// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Zero-float adapter for the 8-step `synth_story_*` storytelling pipeline,
//! 5-track `CausalConceptDAG` integrity, and ITU-R BT.1702 Harding safety
//! (Doc 08 Source 12).

use serde::{Deserialize, Serialize};

use crate::adapters::parity_harding::HARDING_MAX_FLASH_MILLI_HZ_EXCLUSIVE;
use crate::proof_bundle::DeterministicProofBundle;
use crate::types::{div_round_bankers_u128, sha256_hex, GamError, BPS_ONE};

/// Exact number of sequential stages in the `synth_story_*` pipeline.
pub const STORY_PIPELINE_TOTAL_STEPS: u8 = 8;

/// Canonical 8-step `synth_story_*` pipeline stages (`init` -> `assemble`).
pub const STORY_PIPELINE_STEPS: [&str; 8] = [
    "synth_story_init",
    "synth_story_ingest",
    "synth_story_adapt_audience",
    "synth_story_bible",
    "synth_story_script",
    "synth_story_previs",
    "synth_story_burst",
    "synth_story_assemble",
];

/// Integer-only telemetry report for an 8-step `synth_story_*` run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoryPipelineReport {
    pub steps_completed: u8,
    pub causal_dag_valid: bool,
    pub harding_peak_milli_hz: u64,
    pub qecp87_consent_valid: bool,
}

impl StoryPipelineReport {
    /// Validate invariants fail-closed (`steps_completed <= 8`).
    pub fn validate(&self) -> Result<(), GamError> {
        if self.steps_completed > STORY_PIPELINE_TOTAL_STEPS {
            return Err(GamError::Invariant(format!(
                "steps_completed ({}) exceeds {STORY_PIPELINE_TOTAL_STEPS}",
                self.steps_completed
            )));
        }
        Ok(())
    }

    /// Exact pipeline completion ratio in basis points (`0..=BPS_ONE`).
    pub fn completion_bps(&self) -> Result<u64, GamError> {
        self.validate()?;
        let ratio = div_round_bankers_u128(
            u128::from(self.steps_completed) * u128::from(BPS_ONE),
            u128::from(STORY_PIPELINE_TOTAL_STEPS),
        );
        Ok(ratio as u64)
    }
}

/// Fail-closed evaluation of a [`StoryPipelineReport`].
///
/// Requires all 8 `synth_story_*` steps completed, `causal_dag_valid == true`,
/// `qecp87_consent_valid == true`, and strict ITU-R BT.1702 flash safety
/// (`harding_peak_milli_hz < 3000 mHz`).
pub fn evaluate_story_pipeline(report: &StoryPipelineReport) -> Result<bool, GamError> {
    report.validate()?;
    Ok(report.steps_completed == STORY_PIPELINE_TOTAL_STEPS
        && report.causal_dag_valid
        && report.qecp87_consent_valid
        && report.harding_peak_milli_hz < HARDING_MAX_FLASH_MILLI_HZ_EXCLUSIVE)
}

/// Evaluate `report` and record its canonical SHA-256 sub-proof digest inside
/// `bundle`, marking `bundle.verified = false` fail-closed on failure.
pub fn apply_to_proof_bundle(
    report: &StoryPipelineReport,
    bundle: &mut DeterministicProofBundle,
) -> Result<bool, GamError> {
    let ok = evaluate_story_pipeline(report)?;
    if !ok {
        bundle.verified = false;
    }
    let encoded =
        serde_json::to_vec(report).map_err(|e| GamError::Serialization(e.to_string()))?;
    bundle
        .sub_proof_digests
        .insert("story_pipeline:report".into(), sha256_hex(&encoded));
    bundle.sealed_digest_sha256.clear();
    Ok(ok)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::is_valid_sha256_hex;

    fn clean_story() -> StoryPipelineReport {
        StoryPipelineReport {
            steps_completed: 8,
            causal_dag_valid: true,
            harding_peak_milli_hz: 2_999,
            qecp87_consent_valid: true,
        }
    }

    #[test]
    fn passes_when_all_8_steps_dag_consent_and_harding_under_3000() {
        let ok = clean_story();
        assert!(evaluate_story_pipeline(&ok).unwrap());
        assert_eq!(ok.completion_bps().unwrap(), BPS_ONE);
        assert_eq!(STORY_PIPELINE_STEPS.len(), 8);
    }

    #[test]
    fn fails_at_exact_3000_mhz_incomplete_steps_or_invalid_dag_consent() {
        let mut exact_3000 = clean_story();
        exact_3000.harding_peak_milli_hz = 3_000;
        assert!(!evaluate_story_pipeline(&exact_3000).unwrap());

        let mut seven_steps = clean_story();
        seven_steps.steps_completed = 7;
        assert!(!evaluate_story_pipeline(&seven_steps).unwrap());
        assert_eq!(seven_steps.completion_bps().unwrap(), 8_750);

        let mut bad_dag = clean_story();
        bad_dag.causal_dag_valid = false;
        assert!(!evaluate_story_pipeline(&bad_dag).unwrap());

        let mut no_consent = clean_story();
        no_consent.qecp87_consent_valid = false;
        assert!(!evaluate_story_pipeline(&no_consent).unwrap());
    }

    #[test]
    fn rejects_steps_over_8_and_updates_proof_bundle() {
        let mut over = clean_story();
        over.steps_completed = 9;
        assert!(matches!(
            evaluate_story_pipeline(&over),
            Err(GamError::Invariant(_))
        ));

        let mut failed = clean_story();
        failed.harding_peak_milli_hz = 3_000;
        let mut bundle = DeterministicProofBundle {
            bundle_id: "b-story".into(),
            objective_id: "obj-story".into(),
            provider_id: "prov-a".into(),
            verified: true,
            sealed_digest_sha256: sha256_hex(b"old"),
            ..Default::default()
        };
        assert!(!apply_to_proof_bundle(&failed, &mut bundle).unwrap());
        assert!(!bundle.verified);
        assert!(bundle.sealed_digest_sha256.is_empty());
        assert!(is_valid_sha256_hex(
            &bundle.sub_proof_digests["story_pipeline:report"]
        ));
    }
}
