// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Zero-float adapter for H6 Master Export OpenEXR (`HALF`/`FLOAT`) tile seams,
//! procedural `.qac` spatial audio presence, 4-layer A/V sync offset, and
//! ITU-R BT.1702 Harding flash safety (`src/h6_master_export/{exr_cmaf,qac_spatial,harding_gate}.rs`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::proof_bundle::DeterministicProofBundle;
use crate::types::{
    checked_div_round_bankers_u128, is_valid_sha256_hex, sha256_hex, GamError, BPS_ONE,
};

/// Strict exclusive upper bound on 8-bit quantized EXR boundary seam error (`< 1 LSB`).
pub const MAX_SEAM_DIFF_LSB_EXCLUSIVE: u16 = 1;

/// Strict exclusive upper bound on EXR boundary seam error in milli-LSB (`< 1000 milli-LSB`).
pub const MAX_SEAM_DIFF_MILLI_LSB_EXCLUSIVE: u64 = 1_000;

/// Maximum permitted 4-layer A/V synchronization offset in milliseconds (`<= 33 ms`).
pub const MAX_AV_SYNC_OFFSET_MS: u32 = 33;

/// Gold target for A/V synchronization offset (`<= 16 ms`).
pub const GOLD_AV_SYNC_OFFSET_MS: u32 = 16;

/// Platinum target for A/V synchronization offset (`<= 8 ms`).
pub const PLATINUM_AV_SYNC_OFFSET_MS: u32 = 8;

/// Strict exclusive upper bound on ITU-R BT.1702 Harding flash rate (`< 3000 milli-Hz` = `3.0 Hz`).
pub const MAX_HARDING_PEAK_MILLI_HZ_EXCLUSIVE: u64 = 3_000;

/// Gold target for Harding flash rate (`< 2000 milli-Hz`).
pub const GOLD_HARDING_PEAK_MILLI_HZ_EXCLUSIVE: u64 = 2_000;

/// Platinum target for Harding flash rate (`< 1000 milli-Hz`).
pub const PLATINUM_HARDING_PEAK_MILLI_HZ_EXCLUSIVE: u64 = 1_000;

/// Gold tier quality multiplier (`12500 bps` = `1.25x`).
pub const H6_TIER_GOLD_BPS: u64 = 12_500;

/// Platinum tier quality multiplier (`14000 bps` = `1.40x`).
pub const H6_TIER_PLATINUM_BPS: u64 = 14_000;

/// Integer-only summary of an H6 Master Export run (`EXR` + `.qac` + `A/V sync` + `Harding`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct H6MasterExportReport {
    pub tile_count: u32,
    pub exr_bit_depth: u16,
    pub max_seam_diff_lsb: u16,
    pub qac_spatial_present: bool,
    pub av_sync_max_offset_ms: u32,
    pub harding_peak_milli_hz: u64,
}

impl H6MasterExportReport {
    /// Fail-closed gate verifying tile presence, 16/32-bit EXR depth, `< 1 LSB`
    /// seam continuity, `.qac` spatial audio presence, `<= 33 ms` A/V sync, and
    /// `< 3000 milli-Hz` Harding flash safety.
    pub fn eval_h6_master(&self) -> bool {
        self.tile_count > 0
            && matches!(self.exr_bit_depth, 16 | 32)
            && self.max_seam_diff_lsb < MAX_SEAM_DIFF_LSB_EXCLUSIVE
            && self.qac_spatial_present
            && self.av_sync_max_offset_ms <= MAX_AV_SYNC_OFFSET_MS
            && self.harding_peak_milli_hz < MAX_HARDING_PEAK_MILLI_HZ_EXCLUSIVE
    }

    /// Detailed fail-closed validation returning specific [`GamError`] diagnostics.
    pub fn validate(&self) -> Result<(), GamError> {
        if self.tile_count == 0 {
            return Err(GamError::MissingMandatoryMetric(
                "tile_count must be >= 1".into(),
            ));
        }
        if !matches!(self.exr_bit_depth, 16 | 32) {
            return Err(GamError::Invariant(format!(
                "exr_bit_depth ({}) must be 16 (HALF) or 32 (FLOAT)",
                self.exr_bit_depth
            )));
        }
        if self.max_seam_diff_lsb >= MAX_SEAM_DIFF_LSB_EXCLUSIVE {
            return Err(GamError::Invariant(format!(
                "max_seam_diff_lsb ({}) must be < {MAX_SEAM_DIFF_LSB_EXCLUSIVE} LSB",
                self.max_seam_diff_lsb
            )));
        }
        if !self.qac_spatial_present {
            return Err(GamError::MissingMandatoryMetric(
                "qac_spatial_present is false (.qac spatial master required)".into(),
            ));
        }
        if self.av_sync_max_offset_ms > MAX_AV_SYNC_OFFSET_MS {
            return Err(GamError::Invariant(format!(
                "av_sync_max_offset_ms ({}) exceeds {MAX_AV_SYNC_OFFSET_MS} ms",
                self.av_sync_max_offset_ms
            )));
        }
        if self.harding_peak_milli_hz >= MAX_HARDING_PEAK_MILLI_HZ_EXCLUSIVE {
            return Err(GamError::Invariant(format!(
                "harding_peak_milli_hz ({}) must be strictly < {MAX_HARDING_PEAK_MILLI_HZ_EXCLUSIVE} mHz",
                self.harding_peak_milli_hz
            )));
        }
        Ok(())
    }

    /// Return the achieved H6 master tier multiplier in basis points (`0`, `10000`, `12500`, `14000`).
    pub fn h6_tier_bps(&self) -> u64 {
        if !self.eval_h6_master() {
            return 0;
        }
        if self.av_sync_max_offset_ms <= PLATINUM_AV_SYNC_OFFSET_MS
            && self.harding_peak_milli_hz < PLATINUM_HARDING_PEAK_MILLI_HZ_EXCLUSIVE
        {
            H6_TIER_PLATINUM_BPS
        } else if self.av_sync_max_offset_ms <= GOLD_AV_SYNC_OFFSET_MS
            && self.harding_peak_milli_hz < GOLD_HARDING_PEAK_MILLI_HZ_EXCLUSIVE
        {
            H6_TIER_GOLD_BPS
        } else {
            BPS_ONE
        }
    }
}

/// Convert a decimal string/number JSON field into integer units scaled by `10^scale_pow10`
/// using exact banker's rounding (`checked_div_round_bankers_u128`), with zero floats.
fn parse_decimal_scaled_u64(val: &Value, scale_pow10: u32) -> Result<u64, GamError> {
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
    u64::try_from(scaled).map_err(|_| GamError::Invariant(format!("u64 overflow: {raw}")))
}

/// Parse an [`H6MasterExportReport`] from direct JSON or an `H6CmafMasterManifest`-shaped JSON.
pub fn parse_h6_master_json(raw: &str) -> Result<H6MasterExportReport, GamError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(GamError::Serialization("empty h6_master JSON payload".into()));
    }
    let val: Value =
        serde_json::from_str(trimmed).map_err(|e| GamError::Serialization(e.to_string()))?;
    let obj = val
        .as_object()
        .ok_or_else(|| GamError::Serialization("h6_master payload must be JSON object".into()))?;

    let tile_count = if let Some(v) = obj.get("tile_count") {
        let n = v
            .as_u64()
            .ok_or_else(|| GamError::Serialization("tile_count must be integer".into()))?;
        u32::try_from(n).map_err(|_| GamError::Invariant("tile_count overflows u32".into()))?
    } else if let Some(arr) = obj.get("tiles").and_then(Value::as_array) {
        u32::try_from(arr.len())
            .map_err(|_| GamError::Invariant("tiles len overflows u32".into()))?
    } else {
        return Err(GamError::MissingMandatoryMetric("tile_count".into()));
    };

    let exr_bit_depth = if let Some(v) = obj.get("exr_bit_depth") {
        let n = v
            .as_u64()
            .ok_or_else(|| GamError::Serialization("exr_bit_depth must be integer".into()))?;
        u16::try_from(n)
            .map_err(|_| GamError::Invariant("exr_bit_depth overflows u16".into()))?
    } else if let Some(n) = obj
        .get("colorimetry")
        .and_then(|c| c.get("bit_depth"))
        .and_then(Value::as_u64)
    {
        u16::try_from(n)
            .map_err(|_| GamError::Invariant("colorimetry.bit_depth overflows u16".into()))?
    } else {
        return Err(GamError::MissingMandatoryMetric("exr_bit_depth".into()));
    };

    let explicit_seam = match obj.get("max_seam_diff_lsb") {
        Some(v) => {
            let n = v.as_u64().ok_or_else(|| {
                GamError::Serialization("max_seam_diff_lsb must be integer".into())
            })?;
            Some(
                u16::try_from(n)
                    .map_err(|_| GamError::Invariant("max_seam_diff_lsb overflows u16".into()))?,
            )
        }
        None => None,
    };
    let report_seam = match obj.get("seam_report").and_then(|s| s.get("max_delta_lsb_8bit")) {
        Some(v) => {
            let milli = parse_decimal_scaled_u64(v, 3)?;
            Some(if milli < MAX_SEAM_DIFF_MILLI_LSB_EXCLUSIVE {
                0
            } else {
                let ceil_lsb = milli.div_ceil(1_000);
                u16::try_from(ceil_lsb.max(1)).unwrap_or(u16::MAX)
            })
        }
        None => None,
    };
    let max_seam_diff_lsb = match (explicit_seam, report_seam) {
        (Some(a), Some(b)) => a.max(b),
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => return Err(GamError::MissingMandatoryMetric("max_seam_diff_lsb".into())),
    };

    let qac_spatial_present = if let Some(v) = obj.get("qac_spatial_present") {
        v.as_bool()
            .ok_or_else(|| GamError::Serialization("qac_spatial_present must be bool".into()))?
    } else {
        obj.get("qac_spatial_ref")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty())
    };

    let av_sync_max_offset_ms = obj
        .get("av_sync_max_offset_ms")
        .and_then(Value::as_u64)
        .ok_or_else(|| GamError::MissingMandatoryMetric("av_sync_max_offset_ms".into()))
        .and_then(|n| {
            u32::try_from(n)
                .map_err(|_| GamError::Invariant("av_sync_max_offset_ms overflows u32".into()))
        })?;

    let opt_u64 = |key: &str| -> Result<Option<u64>, GamError> {
        obj.get(key)
            .map(|v| {
                v.as_u64()
                    .ok_or_else(|| GamError::Serialization(format!("{key} must be u64")))
            })
            .transpose()
    };
    let explicit_harding = opt_u64("harding_peak_milli_hz")?;
    let general_flash = opt_u64("general_flash_peak_milli_hz")?;
    let red_flash = opt_u64("red_flash_peak_milli_hz")?;
    let harding_peak_milli_hz = match (explicit_harding, general_flash, red_flash) {
        (Some(h), gen, red) => h.max(gen.unwrap_or(0)).max(red.unwrap_or(0)),
        (None, Some(gen), Some(red)) => gen.max(red),
        (None, Some(_), None) => {
            return Err(GamError::MissingMandatoryMetric("red_flash_peak_milli_hz".into()));
        }
        (None, None, Some(_)) => {
            return Err(GamError::MissingMandatoryMetric("general_flash_peak_milli_hz".into()));
        }
        (None, None, None) => {
            return Err(GamError::MissingMandatoryMetric("harding_peak_milli_hz".into()));
        }
    };

    Ok(H6MasterExportReport {
        tile_count,
        exr_bit_depth,
        max_seam_diff_lsb,
        qac_spatial_present,
        av_sync_max_offset_ms,
        harding_peak_milli_hz,
    })
}

/// Bind [`H6MasterExportReport`] evidence into a [`DeterministicProofBundle`] and
/// invalidate any stale seal digest.
pub fn apply_to_proof_bundle(
    report: &H6MasterExportReport,
    bundle: &mut DeterministicProofBundle,
) -> Result<(), GamError> {
    if !report.eval_h6_master() {
        bundle.verified = false;
    }
    let encoded =
        serde_json::to_vec(report).map_err(|e| GamError::Serialization(e.to_string()))?;
    let digest = sha256_hex(&encoded);
    if !is_valid_sha256_hex(&digest) {
        return Err(GamError::InvalidDigest(digest));
    }
    bundle.sub_proof_digests.insert("h6_master".into(), digest);
    bundle.sealed_digest_sha256.clear();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proof_bundle::PROLOG_SENTINEL_BUDGET_BYTES;

    fn passing_h6() -> H6MasterExportReport {
        H6MasterExportReport {
            tile_count: 4,
            exr_bit_depth: 16,
            max_seam_diff_lsb: 0,
            qac_spatial_present: true,
            av_sync_max_offset_ms: 33,
            harding_peak_milli_hz: 2_999,
        }
    }

    #[test]
    fn pass_boundaries_16_and_32_bit_and_tiers() {
        let r16 = passing_h6();
        assert!(r16.eval_h6_master());
        assert!(r16.validate().is_ok());
        assert_eq!(r16.h6_tier_bps(), BPS_ONE);

        let r32 = H6MasterExportReport {
            exr_bit_depth: 32,
            tile_count: 1,
            av_sync_max_offset_ms: 16,
            harding_peak_milli_hz: 1_999,
            ..r16.clone()
        };
        assert!(r32.eval_h6_master());
        assert_eq!(r32.h6_tier_bps(), H6_TIER_GOLD_BPS);

        let plat = H6MasterExportReport {
            av_sync_max_offset_ms: 8,
            harding_peak_milli_hz: 999,
            ..r16
        };
        assert_eq!(plat.h6_tier_bps(), H6_TIER_PLATINUM_BPS);
    }

    #[test]
    fn fail_boundaries_for_every_h6_invariant() {
        let base = passing_h6();

        let zero_tiles = H6MasterExportReport { tile_count: 0, ..base.clone() };
        assert!(!zero_tiles.eval_h6_master());
        assert!(zero_tiles.validate().is_err());

        for bad_depth in [0u16, 8, 10, 12, 24, 64] {
            let bad = H6MasterExportReport { exr_bit_depth: bad_depth, ..base.clone() };
            assert!(!bad.eval_h6_master());
            assert!(bad.validate().is_err());
        }

        // Strict < 1 LSB check: 1 LSB fails
        let bad_seam = H6MasterExportReport { max_seam_diff_lsb: 1, ..base.clone() };
        assert!(!bad_seam.eval_h6_master());
        assert!(bad_seam.validate().is_err());

        let no_qac = H6MasterExportReport { qac_spatial_present: false, ..base.clone() };
        assert!(!no_qac.eval_h6_master());
        assert!(no_qac.validate().is_err());

        // av_sync_max_offset_ms == 34 fails (> 33)
        let bad_sync = H6MasterExportReport { av_sync_max_offset_ms: 34, ..base.clone() };
        assert!(!bad_sync.eval_h6_master());
        assert!(bad_sync.validate().is_err());

        // harding_peak_milli_hz == 3000 fails (must be strictly < 3000)
        let at_harding = H6MasterExportReport { harding_peak_milli_hz: 3_000, ..base.clone() };
        assert!(!at_harding.eval_h6_master());
        assert!(at_harding.validate().is_err());

        let over_harding = H6MasterExportReport { harding_peak_milli_hz: 3_500, ..base };
        assert!(!over_harding.eval_h6_master());
        assert_eq!(over_harding.h6_tier_bps(), 0);
    }

    #[test]
    fn json_manifest_parsing_and_proof_bundle_binding() {
        let cmaf_json = r#"{"tiles":[{"tile_id":0},{"tile_id":1}],"colorimetry":{"bit_depth":16},"seam_report":{"max_delta_lsb_8bit":0.25},"qac_spatial_ref":"master_spatial.qac","av_sync_max_offset_ms":12,"harding_peak_milli_hz":1200}"#;
        let parsed = parse_h6_master_json(cmaf_json).unwrap();
        assert_eq!(parsed.tile_count, 2);
        assert_eq!(parsed.exr_bit_depth, 16);
        assert_eq!(parsed.max_seam_diff_lsb, 0);
        assert!(parsed.qac_spatial_present);
        assert!(parsed.eval_h6_master());

        // Seam >= 1.0 LSB in manifest maps to >= 1 and fails
        let bad_seam_json = r#"{"tiles":[{"tile_id":0}],"colorimetry":{"bit_depth":16},"seam_report":{"max_delta_lsb_8bit":1.0},"qac_spatial_ref":"master_spatial.qac","av_sync_max_offset_ms":10,"harding_peak_milli_hz":500}"#;
        let bad_seam = parse_h6_master_json(bad_seam_json).unwrap();
        assert_eq!(bad_seam.max_seam_diff_lsb, 1);
        assert!(!bad_seam.eval_h6_master());

        let mut bundle = DeterministicProofBundle {
            bundle_id: "b-h6".into(),
            objective_id: "obj-h6".into(),
            artifact_sha256: sha256_hex(b"h6"),
            provider_id: "prov-1".into(),
            verified: true,
            zero_js_eval: true,
            sentinel_budget_bytes: PROLOG_SENTINEL_BUDGET_BYTES,
            sealed_digest_sha256: sha256_hex(b"old-seal"),
            ..Default::default()
        };
        apply_to_proof_bundle(&bad_seam, &mut bundle).unwrap();
        assert!(!bundle.verified);
        assert!(bundle.sealed_digest_sha256.is_empty());
        assert!(is_valid_sha256_hex(&bundle.sub_proof_digests["h6_master"]));
    }

    #[test]
    fn red_flash_spike_and_u64_max_parsing_fail_closed_without_panic() {
        let red_spike = r#"{"tile_count":2,"exr_bit_depth":16,"max_seam_diff_lsb":0,"qac_spatial_present":true,"av_sync_max_offset_ms":10,"general_flash_peak_milli_hz":500,"red_flash_peak_milli_hz":3000}"#;
        let rep = parse_h6_master_json(red_spike).unwrap();
        assert_eq!(rep.harding_peak_milli_hz, 3_000);
        assert!(!rep.eval_h6_master());
        assert!(rep.validate().is_err());
        let missing_red = r#"{"tile_count":2,"exr_bit_depth":16,"max_seam_diff_lsb":0,"qac_spatial_present":true,"av_sync_max_offset_ms":10,"general_flash_peak_milli_hz":500}"#;
        assert!(parse_h6_master_json(missing_red).is_err());
        let max_vals = format!(
            r#"{{"tile_count":1,"exr_bit_depth":32,"seam_report":{{"max_delta_lsb_8bit":18446744073709551}},"qac_spatial_present":true,"av_sync_max_offset_ms":5,"general_flash_peak_milli_hz":{},"red_flash_peak_milli_hz":{}}}"#,
            u64::MAX,
            u64::MAX
        );
        let parsed_max = parse_h6_master_json(&max_vals).unwrap();
        assert_eq!(parsed_max.max_seam_diff_lsb, u16::MAX);
        assert_eq!(parsed_max.harding_peak_milli_hz, u64::MAX);
        assert!(!parsed_max.eval_h6_master());
        assert!(parsed_max.validate().is_err());
    }
}
