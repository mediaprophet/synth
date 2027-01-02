// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Zero-float adapter for `synth-audit` multi-runtime drivers (`AetherRsx`,
//! `EtalonGpu`, `ChromiumCdp`, `WebDriverBiDi`, `ChoraIpc`) and `vibe_runner`
//! zero-JS / zero-egress gates (Doc 08 Sources 5 & 13).

use serde::{Deserialize, Serialize};

use crate::proof_bundle::DeterministicProofBundle;
use crate::types::{div_round_bankers_u128, sha256_hex, GamError, BPS_ONE};

/// Total number of canonical runtime audit drivers in `synth-audit`.
pub const REQUIRED_AUDIT_DRIVERS: u8 = 5;

/// Bronze frame-time p95 ceiling (`33_333 us` = 30 fps) for `EtalonGpu` pass timing.
pub const MAX_ETALON_GPU_PASS_US: u64 = 33_333;

/// Five canonical runtime drivers verified by `synth-audit` (Doc 08 Source 13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AuditDriverKind {
    AetherRsx,
    EtalonGpu,
    ChromiumCdp,
    WebDriverBiDi,
    ChoraIpc,
}

impl AuditDriverKind {
    /// Canonical snake_case driver identifier used in `synth-audit` receipts.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AetherRsx => "aether_rsx",
            Self::EtalonGpu => "etalon_gpu",
            Self::ChromiumCdp => "chromium_cdp",
            Self::WebDriverBiDi => "webdriver_bidi",
            Self::ChoraIpc => "chora_ipc",
        }
    }

    /// All five canonical drivers in deterministic order.
    pub const fn all() -> [Self; 5] {
        [
            Self::AetherRsx,
            Self::EtalonGpu,
            Self::ChromiumCdp,
            Self::WebDriverBiDi,
            Self::ChoraIpc,
        ]
    }
}

/// Integer-only multi-driver runtime audit summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiDriverAuditReport {
    pub zero_js_eval: bool,
    pub zero_egress: bool,
    pub drivers_passed: u8,
    pub etalon_gpu_pass_us: u64,
    pub aether_accesskit_valid: bool,
}

impl MultiDriverAuditReport {
    /// Validate invariants fail-closed (`drivers_passed <= 5`).
    pub fn validate(&self) -> Result<(), GamError> {
        if self.drivers_passed > REQUIRED_AUDIT_DRIVERS {
            return Err(GamError::Invariant(format!(
                "drivers_passed ({}) exceeds {REQUIRED_AUDIT_DRIVERS}",
                self.drivers_passed
            )));
        }
        Ok(())
    }

    /// Exact driver pass ratio in basis points (`0..=BPS_ONE`).
    pub fn driver_pass_ratio_bps(&self) -> Result<u64, GamError> {
        self.validate()?;
        let ratio = div_round_bankers_u128(
            u128::from(self.drivers_passed) * u128::from(BPS_ONE),
            u128::from(REQUIRED_AUDIT_DRIVERS),
        );
        Ok(ratio as u64)
    }
}

/// Fail-closed evaluation of a [`MultiDriverAuditReport`].
///
/// Requires `zero_js_eval`, `zero_egress`, `aether_accesskit_valid`,
/// `drivers_passed == 5`, and `etalon_gpu_pass_us <= 33_333 us`.
pub fn evaluate_multi_driver_audit(report: &MultiDriverAuditReport) -> Result<bool, GamError> {
    report.validate()?;
    Ok(report.zero_js_eval
        && report.zero_egress
        && report.aether_accesskit_valid
        && report.drivers_passed == REQUIRED_AUDIT_DRIVERS
        && report.etalon_gpu_pass_us <= MAX_ETALON_GPU_PASS_US)
}

/// Evaluate `report`, propagate `zero_js_eval` into `bundle`, record the
/// canonical SHA-256 sub-proof digest, and mark `verified = false` on failure.
pub fn apply_to_proof_bundle(
    report: &MultiDriverAuditReport,
    bundle: &mut DeterministicProofBundle,
) -> Result<bool, GamError> {
    let ok = evaluate_multi_driver_audit(report)?;
    if !report.zero_js_eval {
        bundle.zero_js_eval = false;
    }
    if !ok {
        bundle.verified = false;
    }
    let encoded =
        serde_json::to_vec(report).map_err(|e| GamError::Serialization(e.to_string()))?;
    bundle
        .sub_proof_digests
        .insert("multi_driver_audit:report".into(), sha256_hex(&encoded));
    bundle.sealed_digest_sha256.clear();
    Ok(ok)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::is_valid_sha256_hex;

    fn clean_audit() -> MultiDriverAuditReport {
        MultiDriverAuditReport {
            zero_js_eval: true,
            zero_egress: true,
            drivers_passed: 5,
            etalon_gpu_pass_us: 16_000,
            aether_accesskit_valid: true,
        }
    }

    #[test]
    fn all_five_drivers_round_trip_and_clean_report_passes() {
        assert_eq!(AuditDriverKind::all().len(), 5);
        for drv in AuditDriverKind::all() {
            assert!(!drv.as_str().is_empty());
            let back: AuditDriverKind =
                serde_json::from_str(&serde_json::to_string(&drv).unwrap()).unwrap();
            assert_eq!(back, drv);
        }
        let ok = clean_audit();
        assert!(evaluate_multi_driver_audit(&ok).unwrap());
        assert_eq!(ok.driver_pass_ratio_bps().unwrap(), BPS_ONE);
    }

    #[test]
    fn fails_closed_on_js_eval_egress_missing_driver_or_slow_gpu() {
        let mut js = clean_audit();
        js.zero_js_eval = false;
        assert!(!evaluate_multi_driver_audit(&js).unwrap());

        let mut egress = clean_audit();
        egress.zero_egress = false;
        assert!(!evaluate_multi_driver_audit(&egress).unwrap());

        let mut four = clean_audit();
        four.drivers_passed = 4;
        assert!(!evaluate_multi_driver_audit(&four).unwrap());
        assert_eq!(four.driver_pass_ratio_bps().unwrap(), 8_000);

        let mut slow = clean_audit();
        slow.etalon_gpu_pass_us = MAX_ETALON_GPU_PASS_US + 1;
        assert!(!evaluate_multi_driver_audit(&slow).unwrap());

        let mut no_a11y = clean_audit();
        no_a11y.aether_accesskit_valid = false;
        assert!(!evaluate_multi_driver_audit(&no_a11y).unwrap());
    }

    #[test]
    fn rejects_invalid_driver_count_and_updates_proof_bundle() {
        let mut over = clean_audit();
        over.drivers_passed = 6;
        assert!(matches!(
            evaluate_multi_driver_audit(&over),
            Err(GamError::Invariant(_))
        ));

        let mut js_violation = clean_audit();
        js_violation.zero_js_eval = false;
        let mut bundle = DeterministicProofBundle {
            bundle_id: "b-drv".into(),
            objective_id: "obj-drv".into(),
            provider_id: "prov-a".into(),
            verified: true,
            zero_js_eval: true,
            sealed_digest_sha256: sha256_hex(b"old"),
            ..Default::default()
        };
        assert!(!apply_to_proof_bundle(&js_violation, &mut bundle).unwrap());
        assert!(!bundle.verified);
        assert!(!bundle.zero_js_eval);
        assert!(bundle.sealed_digest_sha256.is_empty());
        assert!(is_valid_sha256_hex(
            &bundle.sub_proof_digests["multi_driver_audit:report"]
        ));
    }
}
