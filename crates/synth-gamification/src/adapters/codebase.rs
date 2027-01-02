// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Zero-float adapter for cross-stack codebase hygiene, module line limits
//! (`< 500` lines/file), build peak RSS (`<= 7168 MiB`), human-rights vocabulary
//! compliance, and Playwright / JS-eval suppression (`synth-audit codebase`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::proof_bundle::DeterministicProofBundle;
use crate::types::{
    div_round_bankers_u128, is_valid_sha256_hex, sha256_hex, GamError, BPS_ONE,
};

/// Strict exclusive upper bound on lines per Rust source file (`< 500` lines).
pub const MAX_FILE_LINES_EXCLUSIVE: u32 = 500;

/// Maximum permitted peak compile RSS in MiB (`<= 7168 MiB` = `7 GiB` CI runner ceiling).
pub const MAX_BUILD_PEAK_RSS_MIB: u64 = 7_168;

/// Gold target peak compile RSS in MiB (`<= 6144 MiB` = `6 GiB`).
pub const GOLD_BUILD_PEAK_RSS_MIB: u64 = 6_144;

/// Integer-only codebase hygiene, build memory, vocabulary, and zero-JS-eval audit report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodebaseAuditReport {
    pub max_file_lines: u32,
    pub unsafe_blocks: u32,
    pub build_peak_rss_mib: u64,
    pub forbidden_vocab_hits: u32,
    pub playwright_or_js_eval_hits: u32,
}

impl CodebaseAuditReport {
    /// Fail-closed gate verifying `< 500` lines/file, zero `unsafe` blocks,
    /// `<= 7168 MiB` build peak RSS, zero forbidden vocabulary hits, and zero
    /// Playwright / JS-eval hits.
    pub fn eval_codebase_hygiene(&self) -> bool {
        self.max_file_lines < MAX_FILE_LINES_EXCLUSIVE
            && self.unsafe_blocks == 0
            && self.build_peak_rss_mib <= MAX_BUILD_PEAK_RSS_MIB
            && self.forbidden_vocab_hits == 0
            && self.playwright_or_js_eval_hits == 0
    }

    /// Detailed fail-closed validation returning specific [`GamError`] diagnostics.
    pub fn validate(&self) -> Result<(), GamError> {
        if self.max_file_lines >= MAX_FILE_LINES_EXCLUSIVE {
            return Err(GamError::Invariant(format!(
                "max_file_lines ({}) must be strictly < {MAX_FILE_LINES_EXCLUSIVE}",
                self.max_file_lines
            )));
        }
        if self.unsafe_blocks > 0 {
            return Err(GamError::Invariant(format!(
                "unsafe_blocks ({}) must be 0",
                self.unsafe_blocks
            )));
        }
        if self.build_peak_rss_mib > MAX_BUILD_PEAK_RSS_MIB {
            return Err(GamError::Invariant(format!(
                "build_peak_rss_mib ({}) exceeds CI ceiling {MAX_BUILD_PEAK_RSS_MIB} MiB",
                self.build_peak_rss_mib
            )));
        }
        if self.forbidden_vocab_hits > 0 {
            return Err(GamError::HumanProtectionViolation(format!(
                "forbidden_vocab_hits ({}) must be 0 (use human-rights agreement vocabulary)",
                self.forbidden_vocab_hits
            )));
        }
        if self.playwright_or_js_eval_hits > 0 {
            return Err(GamError::Invariant(format!(
                "playwright_or_js_eval_hits ({}) must be 0 (use synth-audit pure-CDP)",
                self.playwright_or_js_eval_hits
            )));
        }
        Ok(())
    }

    /// Exact integer build RSS utilization against the `7168 MiB` ceiling in basis points.
    pub fn rss_budget_utilization_bps(&self) -> u64 {
        let num = (self.build_peak_rss_mib as u128).saturating_mul(BPS_ONE as u128);
        div_round_bankers_u128(num, MAX_BUILD_PEAK_RSS_MIB as u128) as u64
    }
}

fn req_u64_alias(
    obj: &serde_json::Map<String, Value>,
    primary: &str,
    alias: &str,
) -> Result<u64, GamError> {
    obj.get(primary)
        .or_else(|| obj.get(alias))
        .and_then(Value::as_u64)
        .ok_or_else(|| GamError::MissingMandatoryMetric(primary.into()))
}

fn req_u32_alias(
    obj: &serde_json::Map<String, Value>,
    primary: &str,
    alias: &str,
) -> Result<u32, GamError> {
    let v = req_u64_alias(obj, primary, alias)?;
    u32::try_from(v).map_err(|_| GamError::Invariant(format!("{primary} overflows u32")))
}

/// Parse a [`CodebaseAuditReport`] from JSON (`synth-audit codebase` or build telemetry).
pub fn parse_codebase_audit_json(raw: &str) -> Result<CodebaseAuditReport, GamError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(GamError::Serialization("empty codebase JSON payload".into()));
    }
    let val: Value =
        serde_json::from_str(trimmed).map_err(|e| GamError::Serialization(e.to_string()))?;
    let obj = val
        .as_object()
        .ok_or_else(|| GamError::Serialization("codebase payload must be JSON object".into()))?;

    let max_file_lines = req_u32_alias(obj, "max_file_lines", "module_loc_max")?;
    let unsafe_blocks = req_u32_alias(obj, "unsafe_blocks", "unsafe_count")?;
    let build_peak_rss_mib = req_u64_alias(obj, "build_peak_rss_mib", "peak_compile_rss_mib")?;
    let forbidden_vocab_hits =
        req_u32_alias(obj, "forbidden_vocab_hits", "banned_vocabulary_hits")?;
    let playwright_or_js_eval_hits =
        req_u32_alias(obj, "playwright_or_js_eval_hits", "js_eval_hits")?;

    Ok(CodebaseAuditReport {
        max_file_lines,
        unsafe_blocks,
        build_peak_rss_mib,
        forbidden_vocab_hits,
        playwright_or_js_eval_hits,
    })
}

/// Bind [`CodebaseAuditReport`] evidence into a [`DeterministicProofBundle`].
/// Sticky-clears `zero_js_eval` if `playwright_or_js_eval_hits > 0`, marks
/// `verified = false` on any hygiene failure, and invalidates any prior seal.
pub fn apply_to_proof_bundle(
    report: &CodebaseAuditReport,
    bundle: &mut DeterministicProofBundle,
) -> Result<(), GamError> {
    if report.playwright_or_js_eval_hits > 0 {
        bundle.zero_js_eval = false;
    }
    if !report.eval_codebase_hygiene() {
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
        .insert("codebase_hygiene".into(), digest);
    bundle.sealed_digest_sha256.clear();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proof_bundle::PROLOG_SENTINEL_BUDGET_BYTES;

    fn passing_codebase() -> CodebaseAuditReport {
        CodebaseAuditReport {
            max_file_lines: 499,
            unsafe_blocks: 0,
            build_peak_rss_mib: 5_933,
            forbidden_vocab_hits: 0,
            playwright_or_js_eval_hits: 0,
        }
    }

    #[test]
    fn pass_boundaries_and_rss_bps() {
        let ok = passing_codebase();
        assert!(ok.eval_codebase_hygiene());
        assert!(ok.validate().is_ok());
        assert_eq!(ok.rss_budget_utilization_bps(), 8_277);

        let at_rss_ceiling = CodebaseAuditReport {
            build_peak_rss_mib: MAX_BUILD_PEAK_RSS_MIB,
            ..ok
        };
        assert!(at_rss_ceiling.eval_codebase_hygiene());
        assert_eq!(at_rss_ceiling.rss_budget_utilization_bps(), BPS_ONE);
    }

    #[test]
    fn fail_boundaries_for_every_hygiene_invariant() {
        let base = passing_codebase();

        // max_file_lines == 500 fails (strict < 500)
        let at_500 = CodebaseAuditReport {
            max_file_lines: 500,
            ..base.clone()
        };
        assert!(!at_500.eval_codebase_hygiene());
        assert!(at_500.validate().is_err());

        let with_unsafe = CodebaseAuditReport {
            unsafe_blocks: 1,
            ..base.clone()
        };
        assert!(!with_unsafe.eval_codebase_hygiene());
        assert!(with_unsafe.validate().is_err());

        let over_rss = CodebaseAuditReport {
            build_peak_rss_mib: MAX_BUILD_PEAK_RSS_MIB + 1,
            ..base.clone()
        };
        assert!(!over_rss.eval_codebase_hygiene());
        assert!(over_rss.validate().is_err());

        let vocab_hit = CodebaseAuditReport {
            forbidden_vocab_hits: 1,
            ..base.clone()
        };
        assert!(!vocab_hit.eval_codebase_hygiene());
        assert!(matches!(
            vocab_hit.validate(),
            Err(GamError::HumanProtectionViolation(_))
        ));

        let js_hit = CodebaseAuditReport {
            playwright_or_js_eval_hits: 1,
            ..base
        };
        assert!(!js_hit.eval_codebase_hygiene());
        assert!(js_hit.validate().is_err());
    }

    #[test]
    fn json_parsing_and_sticky_js_eval_proof_bundle_propagation() {
        let raw = r#"{
            "module_loc_max": 420,
            "unsafe_blocks": 0,
            "peak_compile_rss_mib": 5933,
            "forbidden_vocab_hits": 0,
            "js_eval_hits": 0
        }"#;
        let parsed = parse_codebase_audit_json(raw).unwrap();
        assert_eq!(parsed.max_file_lines, 420);
        assert_eq!(parsed.build_peak_rss_mib, 5_933);
        assert!(parsed.eval_codebase_hygiene());

        assert!(parse_codebase_audit_json("").is_err());
        assert!(parse_codebase_audit_json(r#"{"max_file_lines":100}"#).is_err());

        let mut bundle = DeterministicProofBundle {
            bundle_id: "b-cb".into(),
            objective_id: "obj-cb".into(),
            artifact_sha256: sha256_hex(b"cb"),
            provider_id: "prov-1".into(),
            verified: true,
            zero_js_eval: true,
            sentinel_budget_bytes: PROLOG_SENTINEL_BUDGET_BYTES,
            sealed_digest_sha256: sha256_hex(b"old-seal"),
            ..Default::default()
        };
        let js_bad = CodebaseAuditReport {
            playwright_or_js_eval_hits: 2,
            ..passing_codebase()
        };
        apply_to_proof_bundle(&js_bad, &mut bundle).unwrap();
        assert!(!bundle.zero_js_eval);
        assert!(!bundle.verified);
        assert!(bundle.sealed_digest_sha256.is_empty());
        assert!(is_valid_sha256_hex(&bundle.sub_proof_digests["codebase_hygiene"]));

        // Subsequent clean report does not restore zero_js_eval
        apply_to_proof_bundle(&passing_codebase(), &mut bundle).unwrap();
        assert!(!bundle.zero_js_eval);
    }
}
