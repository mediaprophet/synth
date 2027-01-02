// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Zero-float adapter for WP-6.3 anti-placeholder authoring, web delivery
//! budgets, Design-for-Manufacturing (DFM) manifold checks, and the 3-piece
//! golden visual benchmark gate (`crates/synth-audit/src/conformance/quality.rs`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::proof_bundle::DeterministicProofBundle;
use crate::types::{
    checked_div_round_bankers_u128, is_valid_sha256_hex, sha256_hex, GamError, BPS_ONE,
};

/// Maximum web texture dimension in pixels (`2048 px`).
pub const MAX_WEB_TEXTURE_DIM_PX: u32 = 2_048;

/// Strict upper bound for a single web-delivered file (`25 MiB`).
pub const MAX_WEB_FILE_BYTES: u64 = 25 * 1024 * 1024;

/// Strict upper bound for a total web-delivered package (`250 MiB`).
pub const MAX_WEB_PACKAGE_BYTES: u64 = 250 * 1024 * 1024;

/// Minimum DFM wall thickness in micrometres (`800 um` = `0.8 mm`).
pub const MIN_DFM_WALL_UM: u32 = 800;

/// Gold DFM wall thickness target in micrometres (`1200 um` = `1.2 mm`).
pub const GOLD_DFM_WALL_UM: u32 = 1_200;

/// Platinum DFM wall thickness target in micrometres (`1600 um` = `1.6 mm`).
pub const PLATINUM_DFM_WALL_UM: u32 = 1_600;

/// Gold tier quality multiplier (`12500 bps` = `1.25x`).
pub const QUALITY_TIER_GOLD_BPS: u64 = 12_500;

/// Platinum tier quality multiplier (`14000 bps` = `1.40x`).
pub const QUALITY_TIER_PLATINUM_BPS: u64 = 14_000;

/// Integer-only quality, web delivery budget, DFM, and 3-piece golden gate report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualityDfmReport {
    pub pbr_albedo_valid: bool,
    pub manifold_watertight: bool,
    pub web_bundle_bytes: u64,
    pub web_budget_bytes: u64,
    pub dfm_wall_min_um: u32,
    pub golden_3piece_passed: bool,
}

impl QualityDfmReport {
    /// Fail-closed gate evaluating all mandatory quality, DFM, web budget,
    /// and 3-piece golden benchmark invariants.
    pub fn eval_quality_dfm(&self) -> bool {
        self.pbr_albedo_valid
            && self.manifold_watertight
            && self.web_budget_bytes > 0
            && self.web_budget_bytes <= MAX_WEB_PACKAGE_BYTES
            && self.web_bundle_bytes > 0
            && self.web_bundle_bytes <= self.web_budget_bytes
            && self.dfm_wall_min_um >= MIN_DFM_WALL_UM
            && self.golden_3piece_passed
    }

    /// Detailed fail-closed validation returning specific [`GamError`] diagnostics.
    pub fn validate(&self) -> Result<(), GamError> {
        if !self.pbr_albedo_valid {
            return Err(GamError::Invariant(
                "pbr_albedo_valid is false (PBR albedo out of physical range)".into(),
            ));
        }
        if !self.manifold_watertight {
            return Err(GamError::Invariant(
                "manifold_watertight is false (non-manifold or open mesh)".into(),
            ));
        }
        if self.web_budget_bytes == 0 {
            return Err(GamError::MissingMandatoryMetric(
                "web_budget_bytes must be > 0".into(),
            ));
        }
        if self.web_budget_bytes > MAX_WEB_PACKAGE_BYTES {
            return Err(GamError::Invariant(format!(
                "web_budget_bytes ({}) exceeds MAX_WEB_PACKAGE_BYTES ({MAX_WEB_PACKAGE_BYTES})",
                self.web_budget_bytes
            )));
        }
        if self.web_bundle_bytes == 0 {
            return Err(GamError::MissingMandatoryMetric(
                "web_bundle_bytes must be > 0".into(),
            ));
        }
        if self.web_bundle_bytes > self.web_budget_bytes {
            return Err(GamError::Invariant(format!(
                "web_bundle_bytes ({}) exceeds web_budget_bytes ({})",
                self.web_bundle_bytes, self.web_budget_bytes
            )));
        }
        if self.dfm_wall_min_um < MIN_DFM_WALL_UM {
            return Err(GamError::Invariant(format!(
                "dfm_wall_min_um ({}) is below minimum {MIN_DFM_WALL_UM} um",
                self.dfm_wall_min_um
            )));
        }
        if !self.golden_3piece_passed {
            return Err(GamError::Invariant(
                "golden_3piece_passed is false (3-piece golden gate incomplete)".into(),
            ));
        }
        Ok(())
    }

    /// Exact integer web budget utilization in basis points (`0..=BPS_ONE` when within budget).
    pub fn budget_utilization_bps(&self) -> Result<u64, GamError> {
        let num = (self.web_bundle_bytes as u128)
            .checked_mul(BPS_ONE as u128)
            .ok_or_else(|| GamError::Invariant("web_bundle_bytes utilization overflow".into()))?;
        let bps = checked_div_round_bankers_u128(num, self.web_budget_bytes as u128)?;
        u64::try_from(bps).map_err(|_| GamError::Invariant("utilization bps overflows u64".into()))
    }

    /// Return the achieved quality tier multiplier in basis points (`0`, `10000`, `12500`, `14000`).
    pub fn quality_tier_bps(&self) -> u64 {
        if !self.eval_quality_dfm() {
            return 0;
        }
        let util = self.budget_utilization_bps().unwrap_or(u64::MAX);
        if self.dfm_wall_min_um >= PLATINUM_DFM_WALL_UM && util <= 5_000 {
            QUALITY_TIER_PLATINUM_BPS
        } else if self.dfm_wall_min_um >= GOLD_DFM_WALL_UM && util <= 7_500 {
            QUALITY_TIER_GOLD_BPS
        } else {
            BPS_ONE
        }
    }
}

fn parse_decimal_scaled_u32(val: &Value, scale_pow10: u32) -> Result<u32, GamError> {
    let raw = val
        .as_number()
        .ok_or_else(|| GamError::Serialization("expected JSON number".into()))?
        .to_string();
    if raw.starts_with('-') {
        return Err(GamError::Invariant(format!("negative metric value: {raw}")));
    }
    let trimmed = raw.strip_prefix('+').unwrap_or(&raw);
    let (int_part, frac_part) = trimmed.split_once('.').unwrap_or((trimmed, ""));
    if int_part.is_empty()
        || !int_part.bytes().all(|b| b.is_ascii_digit())
        || !frac_part.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(GamError::Serialization(format!("malformed decimal number: {raw}")));
    }
    let mut digits = format!("{int_part}{frac_part}");
    let shift = scale_pow10 as isize - frac_part.len() as isize;
    let scaled: u128 = if shift >= 0 {
        digits.push_str(&"0".repeat(shift as usize));
        digits
            .parse::<u128>()
            .map_err(|_| GamError::Invariant(format!("integer overflow: {raw}")))?
    } else {
        let num = digits
            .parse::<u128>()
            .map_err(|_| GamError::Invariant(format!("integer overflow: {raw}")))?;
        let den = 10u128
            .checked_pow((-shift) as u32)
            .ok_or_else(|| GamError::Invariant(format!("scale overflow: {raw}")))?;
        checked_div_round_bankers_u128(num, den)?
    };
    u32::try_from(scaled).map_err(|_| GamError::Invariant(format!("u32 overflow: {raw}")))
}

fn req_bool(obj: &serde_json::Map<String, Value>, key: &str) -> Result<bool, GamError> {
    obj.get(key)
        .and_then(Value::as_bool)
        .ok_or_else(|| GamError::MissingMandatoryMetric(key.into()))
}

/// Parse a [`QualityDfmReport`] from JSON (accepts either `dfm_wall_min_um` or `min_wall_mm`
/// quantized deterministically with zero floating-point arithmetic).
pub fn parse_quality_dfm_json(raw: &str) -> Result<QualityDfmReport, GamError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(GamError::Serialization("empty quality_dfm JSON payload".into()));
    }
    let val: Value =
        serde_json::from_str(trimmed).map_err(|e| GamError::Serialization(e.to_string()))?;
    let obj = val
        .as_object()
        .ok_or_else(|| GamError::Serialization("quality_dfm payload must be JSON object".into()))?;

    let pbr_albedo_valid = req_bool(obj, "pbr_albedo_valid")?;
    let manifold_watertight = obj
        .get("manifold_watertight")
        .or_else(|| obj.get("watertight"))
        .and_then(Value::as_bool)
        .ok_or_else(|| GamError::MissingMandatoryMetric("manifold_watertight".into()))?;
    let web_bundle_bytes = obj
        .get("web_bundle_bytes")
        .or_else(|| obj.get("total_package_bytes"))
        .and_then(Value::as_u64)
        .ok_or_else(|| GamError::MissingMandatoryMetric("web_bundle_bytes".into()))?;
    let web_budget_bytes = match obj.get("web_budget_bytes") {
        Some(v) => v
            .as_u64()
            .ok_or_else(|| GamError::Serialization("web_budget_bytes must be u64".into()))?,
        None => MAX_WEB_PACKAGE_BYTES,
    };
    let dfm_wall_min_um = if let Some(um) = obj.get("dfm_wall_min_um") {
        let raw_um = um
            .as_u64()
            .ok_or_else(|| GamError::Serialization("dfm_wall_min_um must be integer".into()))?;
        u32::try_from(raw_um)
            .map_err(|_| GamError::Invariant("dfm_wall_min_um overflows u32".into()))?
    } else if let Some(mm) = obj.get("min_wall_mm") {
        parse_decimal_scaled_u32(mm, 3)?
    } else {
        return Err(GamError::MissingMandatoryMetric("dfm_wall_min_um".into()));
    };
    let golden_3piece_passed = req_bool(obj, "golden_3piece_passed")?;

    Ok(QualityDfmReport {
        pbr_albedo_valid,
        manifold_watertight,
        web_bundle_bytes,
        web_budget_bytes,
        dfm_wall_min_um,
        golden_3piece_passed,
    })
}

/// Bind [`QualityDfmReport`] evidence into a [`DeterministicProofBundle`] and invalidate
/// any stale seal digest.
pub fn apply_to_proof_bundle(
    report: &QualityDfmReport,
    bundle: &mut DeterministicProofBundle,
) -> Result<(), GamError> {
    if !report.eval_quality_dfm() {
        bundle.verified = false;
    }
    let encoded =
        serde_json::to_vec(report).map_err(|e| GamError::Serialization(e.to_string()))?;
    let digest = sha256_hex(&encoded);
    if !is_valid_sha256_hex(&digest) {
        return Err(GamError::InvalidDigest(digest));
    }
    bundle
        .sub_proof_digests
        .insert("quality_dfm".into(), digest);
    bundle.sealed_digest_sha256.clear();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proof_bundle::PROLOG_SENTINEL_BUDGET_BYTES;

    fn passing_report() -> QualityDfmReport {
        QualityDfmReport {
            pbr_albedo_valid: true,
            manifold_watertight: true,
            web_bundle_bytes: 12_000_000,
            web_budget_bytes: 25_000_000,
            dfm_wall_min_um: 800,
            golden_3piece_passed: true,
        }
    }

    #[test]
    fn pass_and_boundary_thresholds() {
        let base = passing_report();
        assert!(base.eval_quality_dfm());
        assert!(base.validate().is_ok());
        assert_eq!(base.budget_utilization_bps().unwrap(), 4_800);
        assert_eq!(base.quality_tier_bps(), BPS_ONE);

        // Exact web budget equality passes
        let at_budget = QualityDfmReport {
            web_bundle_bytes: 25_000_000,
            ..base.clone()
        };
        assert!(at_budget.eval_quality_dfm());
        assert_eq!(at_budget.budget_utilization_bps().unwrap(), BPS_ONE);

        // Gold and Platinum tiers
        let gold = QualityDfmReport {
            dfm_wall_min_um: 1_200,
            web_bundle_bytes: 18_750_000,
            ..base.clone()
        };
        assert_eq!(gold.quality_tier_bps(), QUALITY_TIER_GOLD_BPS);

        let platinum = QualityDfmReport {
            dfm_wall_min_um: 1_600,
            web_bundle_bytes: 12_500_000,
            ..base
        };
        assert_eq!(platinum.quality_tier_bps(), QUALITY_TIER_PLATINUM_BPS);
    }

    #[test]
    fn fail_boundaries_for_every_invariant() {
        let base = passing_report();

        let bad_pbr = QualityDfmReport {
            pbr_albedo_valid: false,
            ..base.clone()
        };
        assert!(!bad_pbr.eval_quality_dfm());
        assert!(bad_pbr.validate().is_err());

        let bad_manifold = QualityDfmReport {
            manifold_watertight: false,
            ..base.clone()
        };
        assert!(!bad_manifold.eval_quality_dfm());
        assert!(bad_manifold.validate().is_err());

        let over_budget = QualityDfmReport {
            web_bundle_bytes: base.web_budget_bytes + 1,
            ..base.clone()
        };
        assert!(!over_budget.eval_quality_dfm());
        assert!(over_budget.validate().is_err());

        let zero_budget = QualityDfmReport {
            web_budget_bytes: 0,
            ..base.clone()
        };
        assert!(!zero_budget.eval_quality_dfm());
        assert!(zero_budget.budget_utilization_bps().is_err());

        let zero_bundle = QualityDfmReport {
            web_bundle_bytes: 0,
            ..base.clone()
        };
        assert!(!zero_bundle.eval_quality_dfm());

        let thin_wall = QualityDfmReport {
            dfm_wall_min_um: 799,
            ..base.clone()
        };
        assert!(!thin_wall.eval_quality_dfm());
        assert_eq!(thin_wall.quality_tier_bps(), 0);

        let no_golden = QualityDfmReport {
            golden_3piece_passed: false,
            ..base
        };
        assert!(!no_golden.eval_quality_dfm());
    }

    #[test]
    fn json_parsing_with_decimal_mm_scaling_and_bundle_binding() {
        let raw = r#"{
            "pbr_albedo_valid": true,
            "watertight": true,
            "total_package_bytes": 1048576,
            "min_wall_mm": 0.85,
            "golden_3piece_passed": true
        }"#;
        let parsed = parse_quality_dfm_json(raw).unwrap();
        assert_eq!(parsed.dfm_wall_min_um, 850);
        assert_eq!(parsed.web_budget_bytes, MAX_WEB_PACKAGE_BYTES);
        assert!(parsed.eval_quality_dfm());

        // Banker's rounding half-to-even at 0.8005 mm -> 800 um, 0.8015 mm -> 802 um
        let even_down = parse_quality_dfm_json(
            r#"{"pbr_albedo_valid":true,"manifold_watertight":true,"web_bundle_bytes":100,"web_budget_bytes":200,"min_wall_mm":0.8005,"golden_3piece_passed":true}"#,
        ).unwrap();
        assert_eq!(even_down.dfm_wall_min_um, 800);
        let even_up = parse_quality_dfm_json(
            r#"{"pbr_albedo_valid":true,"manifold_watertight":true,"web_bundle_bytes":100,"web_budget_bytes":200,"min_wall_mm":0.8015,"golden_3piece_passed":true}"#,
        ).unwrap();
        assert_eq!(even_up.dfm_wall_min_um, 802);

        // Missing field and negative wall fail closed
        assert!(parse_quality_dfm_json(r#"{"pbr_albedo_valid":true}"#).is_err());
        assert!(parse_quality_dfm_json(
            r#"{"pbr_albedo_valid":true,"manifold_watertight":true,"web_bundle_bytes":100,"min_wall_mm":-1.0,"golden_3piece_passed":true}"#,
        ).is_err());

        // Proof bundle propagation clears previous seal and marks verified=false on failure
        let mut bundle = DeterministicProofBundle {
            bundle_id: "b-qd".into(),
            objective_id: "obj-qd".into(),
            artifact_sha256: sha256_hex(b"dfm"),
            provider_id: "prov-1".into(),
            verified: true,
            zero_js_eval: true,
            sentinel_budget_bytes: PROLOG_SENTINEL_BUDGET_BYTES,
            sealed_digest_sha256: sha256_hex(b"prior-seal"),
            ..Default::default()
        };
        let failing = QualityDfmReport {
            dfm_wall_min_um: 799,
            ..passing_report()
        };
        apply_to_proof_bundle(&failing, &mut bundle).unwrap();
        assert!(!bundle.verified);
        assert!(bundle.sealed_digest_sha256.is_empty());
        assert!(is_valid_sha256_hex(&bundle.sub_proof_digests["quality_dfm"]));
    }

    #[test]
    fn unbounded_web_budget_exceeding_max_package_bytes_is_rejected() {
        let over_cap = QualityDfmReport {
            web_bundle_bytes: MAX_WEB_PACKAGE_BYTES + 1,
            web_budget_bytes: MAX_WEB_PACKAGE_BYTES + 1,
            ..passing_report()
        };
        assert!(!over_cap.eval_quality_dfm());
        assert!(over_cap.validate().is_err());
        assert_eq!(over_cap.quality_tier_bps(), 0);

        let raw = format!(
            r#"{{"pbr_albedo_valid":true,"manifold_watertight":true,"web_bundle_bytes":1048576,"web_budget_bytes":{},"dfm_wall_min_um":800,"golden_3piece_passed":true}}"#,
            MAX_WEB_PACKAGE_BYTES + 1
        );
        let parsed = parse_quality_dfm_json(&raw).unwrap();
        assert!(!parsed.eval_quality_dfm());
        assert!(parsed.validate().is_err());
    }
}
