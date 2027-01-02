// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Zero-float ingestion adapters for `synth-audit` `preflight`, `conform`,
//! `ten_d`, and `webizen.audit-telemetry/v1` JSON payloads.

mod parse;

use serde::{Deserialize, Serialize};

use crate::proof_bundle::DeterministicProofBundle;
use crate::types::{sha256_hex, GamError};

pub use parse::{
    parse_conform_json, parse_preflight_json, parse_ten_d_json, parse_webizen_telemetry_json,
};

/// Canonical schema string for embedded read-only Webizen audit telemetry.
pub const WEBIZEN_TELEMETRY_SCHEMA: &str = "webizen.audit-telemetry/v1";

/// Maximum permitted `.10d` non-render byte ratio (`0.15` = `1_500` bps).
pub const MAX_NON_RENDER_RATIO_BPS: u64 = 1_500;

/// Sticky sub-proof digest key recorded when any report checks and misses `HOLO 0x0306`.
pub const HOLO_MISSING_DIGEST_KEY: &str = "synth_audit:holo_missing";

/// Originating `synth-audit` JSON report family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SynthAuditSource {
    Preflight,
    Conform,
    TenD,
    WebizenTelemetry,
}

/// Typed, zero-float telemetry extracted from `synth-audit` reports.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SynthAuditTelemetry {
    pub source: Option<SynthAuditSource>,
    pub report_valid: Option<bool>,
    pub crc32c_valid: Option<bool>,
    pub holo_v2_present: bool,
    pub holo_v2_checked: bool,
    pub zeroed_metric_descriptor: bool,
    pub non_render_ratio_bps: Option<u64>,
    pub container_violations: u64,
    pub embedded_violations: u64,
    pub hygiene_findings: u64,
    pub uncooked_rasters: u64,
    pub raymarch_max_steps: Option<u32>,
    pub frame_time_p95_us: Option<u64>,
    pub vram_peak_bytes: Option<u64>,
    pub qbdl_page_aligned: Option<bool>,
    pub zero_egress_passed: Option<bool>,
    pub js_eval_detected: bool,
    pub shacl_violations: u64,
    pub shex_violations: u64,
    pub n3_violations: u64,
    pub aref_dedup_instances: u64,
    pub software_rasterizer_fallback: bool,
    pub cpu_skinning_fallback: bool,
    pub ring_budget_utilization_bps: Option<u64>,
    pub sentinel_peak_bytes: Option<u64>,
}

impl SynthAuditTelemetry {
    /// Returns `true` if any violation, missing required `HOLO 0x0306` section,
    /// container corruption, fallback, or forbidden JS eval flag was recorded.
    pub fn has_failures(&self) -> bool {
        self.js_eval_detected
            || (self.holo_v2_checked && !self.holo_v2_present)
            || self.report_valid == Some(false)
            || self.crc32c_valid == Some(false)
            || self.zeroed_metric_descriptor
            || self.container_violations > 0
            || self.embedded_violations > 0
            || self.hygiene_findings > 0
            || self.uncooked_rasters > 0
            || self
                .non_render_ratio_bps
                .is_some_and(|bps| bps > MAX_NON_RENDER_RATIO_BPS)
            || self.shacl_violations > 0
            || self.shex_violations > 0
            || self.n3_violations > 0
            || self.zero_egress_passed == Some(false)
            || self.qbdl_page_aligned == Some(false)
            || self.software_rasterizer_fallback
            || self.cpu_skinning_fallback
    }

    fn source_key(&self) -> &'static str {
        match self.source {
            Some(SynthAuditSource::Preflight) => "preflight",
            Some(SynthAuditSource::Conform) => "conform",
            Some(SynthAuditSource::TenD) => "ten_d",
            Some(SynthAuditSource::WebizenTelemetry) => "webizen",
            None => "combined",
        }
    }
}

/// Apply typed `SynthAuditTelemetry` to a `DeterministicProofBundle`.
/// Strictly propagates `js_eval_detected` -> `zero_js_eval = false` (sticky),
/// missing `HOLO 0x0306` -> `holo_v2_section_present = false` (sticky),
/// preserves failing `synth_audit:<source>` digests across passing retries,
/// and invalidates any previous seal digest.
pub fn apply_to_proof_bundle(
    telemetry: &SynthAuditTelemetry,
    bundle: &mut DeterministicProofBundle,
) -> Result<(), GamError> {
    let encoded =
        serde_json::to_vec(telemetry).map_err(|e| GamError::Serialization(e.to_string()))?;
    let digest = sha256_hex(&encoded);
    let source_key = format!("synth_audit:{}", telemetry.source_key());
    let failure_key = format!("{source_key}:failure");

    let missing_holo = telemetry.holo_v2_checked && !telemetry.holo_v2_present;
    let failed = telemetry.has_failures();
    let holo_already_failed = bundle.sub_proof_digests.contains_key(HOLO_MISSING_DIGEST_KEY);
    let source_already_failed = bundle.sub_proof_digests.contains_key(&failure_key);
    let any_prior_failure = holo_already_failed
        || bundle
            .sub_proof_digests
            .keys()
            .any(|k| k.starts_with("synth_audit:") && k.ends_with(":failure"));

    if telemetry.js_eval_detected {
        bundle.zero_js_eval = false;
    }
    if missing_holo || holo_already_failed {
        bundle.holo_v2_section_present = false;
        if missing_holo && !holo_already_failed {
            bundle
                .sub_proof_digests
                .insert(HOLO_MISSING_DIGEST_KEY.into(), digest.clone());
        }
    } else if telemetry.holo_v2_present {
        bundle.holo_v2_section_present = true;
    }
    if let Some(s) = telemetry.raymarch_max_steps {
        bundle.raymarch_max_steps = Some(bundle.raymarch_max_steps.map_or(s, |p| p.max(s)));
    }
    if let Some(u) = telemetry.ring_budget_utilization_bps {
        bundle.ring_budget_utilization_bps =
            Some(bundle.ring_budget_utilization_bps.map_or(u, |p| p.max(u)));
    }
    if let Some(pk) = telemetry.sentinel_peak_bytes {
        bundle.sentinel_peak_bytes = Some(bundle.sentinel_peak_bytes.map_or(pk, |p| p.max(pk)));
    }
    bundle.software_rasterizer_fallback |= telemetry.software_rasterizer_fallback;
    bundle.cpu_skinning_fallback |= telemetry.cpu_skinning_fallback;
    if failed || any_prior_failure {
        bundle.verified = false;
    }
    if failed {
        bundle
            .sub_proof_digests
            .entry(failure_key)
            .or_insert_with(|| digest.clone());
        bundle.sub_proof_digests.insert(source_key, digest);
    } else if source_already_failed {
        bundle
            .sub_proof_digests
            .insert(format!("{source_key}:retry_passed"), digest);
    } else {
        bundle.sub_proof_digests.insert(source_key, digest);
    }
    bundle.sealed_digest_sha256.clear();
    Ok(())
}

#[cfg(test)]
mod tests;
