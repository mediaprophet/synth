// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Zero-float adapter for `qap-compiler` `.qap` (`QAP\0` v1) 64-byte alignment,
//! `QECP-87` signatures, Sanctuary Staging Quarantine, and `.qar` (`QAR\0` v1)
//! 4-timestamp *Evidence Act* chain-of-custody seals (Doc 08 Source 14).

use serde::{Deserialize, Serialize};

use crate::proof_bundle::DeterministicProofBundle;
use crate::types::{sha256_hex, GamError};

/// Mandatory 64-byte page alignment invariant for `.qap` and `.qar` entries.
pub const QAP_ENTRY_ALIGN_BYTES: u64 = 64;

/// Mandatory count of bitemporal/filesystem timestamps on `.qar` custody records.
pub const QAR_BITEMPORAL_TIMESTAMP_COUNT: u8 = 4;

/// Integer-only verification report for `.qap` application packages and `.qar`
/// evidentiary cold-storage archives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QapQarReport {
    pub qap_64b_aligned: bool,
    pub qecp87_sig_valid: bool,
    pub qar_chain_intact: bool,
    pub bitemporal_timestamps_present: bool,
    pub cbor_ld_tag_valid: bool,
    pub sanctuary_staging_quarantined: bool,
}

impl QapQarReport {
    /// Fail-closed validation returning specific [`GamError`] diagnostics for
    /// any violated `.qap`/`.qar` structural, cryptographic, or custody invariant.
    pub fn validate(&self) -> Result<(), GamError> {
        if !self.qap_64b_aligned {
            return Err(GamError::Invariant(
                "qap_64b_aligned is false (64-byte QAP_ENTRY_ALIGN violated)".into(),
            ));
        }
        if !self.qecp87_sig_valid {
            return Err(GamError::Invariant(
                "qecp87_sig_valid is false (Ed25519 + ML-DSA-87 signature invalid)".into(),
            ));
        }
        if !self.qar_chain_intact {
            return Err(GamError::Invariant(
                "qar_chain_intact is false (.qar cumulative custody link broken)".into(),
            ));
        }
        if !self.bitemporal_timestamps_present {
            return Err(GamError::MissingMandatoryMetric(
                "bitemporal_timestamps_present is false (4 Evidence Act timestamps required)"
                    .into(),
            ));
        }
        if !self.cbor_ld_tag_valid {
            return Err(GamError::Invariant(
                "cbor_ld_tag_valid is false (deterministic 0xD9 0x05 0x01 manifest required)"
                    .into(),
            ));
        }
        if !self.sanctuary_staging_quarantined {
            return Err(GamError::Invariant(
                "sanctuary_staging_quarantined is false (collect != activate violated)".into(),
            ));
        }
        Ok(())
    }
}

/// Fail-closed boolean evaluation of all `.qap`/`.qar` packaging and custody gates.
pub fn evaluate_qap_qar(report: &QapQarReport) -> bool {
    report.qap_64b_aligned
        && report.qecp87_sig_valid
        && report.qar_chain_intact
        && report.bitemporal_timestamps_present
        && report.cbor_ld_tag_valid
        && report.sanctuary_staging_quarantined
}

/// Evaluate `report` and attach its canonical SHA-256 sub-proof digest inside
/// `bundle`, marking `bundle.verified = false` fail-closed if any check fails.
pub fn apply_to_proof_bundle(
    report: &QapQarReport,
    bundle: &mut DeterministicProofBundle,
) -> Result<bool, GamError> {
    let ok = evaluate_qap_qar(report);
    if !ok {
        bundle.verified = false;
    }
    let encoded =
        serde_json::to_vec(report).map_err(|e| GamError::Serialization(e.to_string()))?;
    bundle
        .sub_proof_digests
        .insert("qap_qar:custody".into(), sha256_hex(&encoded));
    bundle.sealed_digest_sha256.clear();
    Ok(ok)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::is_valid_sha256_hex;

    fn clean_qap_qar() -> QapQarReport {
        QapQarReport {
            qap_64b_aligned: true,
            qecp87_sig_valid: true,
            qar_chain_intact: true,
            bitemporal_timestamps_present: true,
            cbor_ld_tag_valid: true,
            sanctuary_staging_quarantined: true,
        }
    }

    #[test]
    fn clean_qap_qar_passes_and_validates() {
        assert_eq!(QAP_ENTRY_ALIGN_BYTES, 64);
        assert_eq!(QAR_BITEMPORAL_TIMESTAMP_COUNT, 4);
        let ok = clean_qap_qar();
        assert!(evaluate_qap_qar(&ok));
        assert!(ok.validate().is_ok());
    }

    #[test]
    fn every_false_flag_fails_closed() {
        let mut r = clean_qap_qar();
        r.qap_64b_aligned = false;
        assert!(!evaluate_qap_qar(&r));
        assert!(matches!(r.validate(), Err(GamError::Invariant(_))));

        let mut r = clean_qap_qar();
        r.qecp87_sig_valid = false;
        assert!(!evaluate_qap_qar(&r));
        assert!(matches!(r.validate(), Err(GamError::Invariant(_))));

        let mut r = clean_qap_qar();
        r.qar_chain_intact = false;
        assert!(!evaluate_qap_qar(&r));
        assert!(matches!(r.validate(), Err(GamError::Invariant(_))));

        let mut r = clean_qap_qar();
        r.bitemporal_timestamps_present = false;
        assert!(!evaluate_qap_qar(&r));
        assert!(matches!(r.validate(), Err(GamError::MissingMandatoryMetric(_))));

        let mut r = clean_qap_qar();
        r.cbor_ld_tag_valid = false;
        assert!(!evaluate_qap_qar(&r));
        assert!(matches!(r.validate(), Err(GamError::Invariant(_))));

        let mut r = clean_qap_qar();
        r.sanctuary_staging_quarantined = false;
        assert!(!evaluate_qap_qar(&r));
        assert!(matches!(r.validate(), Err(GamError::Invariant(_))));
    }

    #[test]
    fn proof_bundle_marks_unverified_on_broken_custody() {
        let mut broken = clean_qap_qar();
        broken.qar_chain_intact = false;
        let mut bundle = DeterministicProofBundle {
            bundle_id: "b-qar".into(),
            objective_id: "obj-qar".into(),
            provider_id: "prov-a".into(),
            verified: true,
            sealed_digest_sha256: sha256_hex(b"old"),
            ..Default::default()
        };
        assert!(!apply_to_proof_bundle(&broken, &mut bundle).unwrap());
        assert!(!bundle.verified);
        assert!(bundle.sealed_digest_sha256.is_empty());
        assert!(is_valid_sha256_hex(&bundle.sub_proof_digests["qap_qar:custody"]));
    }
}
