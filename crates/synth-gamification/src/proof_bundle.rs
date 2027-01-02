// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Deterministic zero-float proof bundle sealing, verification, mandatory
//! completion checks, and strict Breaker provider-independence guards.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::types::{is_valid_sha256_hex, sha256_hex, ActorKind, ComplexityTier, GamError, BPS_ONE};

/// Prolog Sentinel hot-path arena cap (`42 MiB`) for `.q42` symbolic reasoning.
pub const PROLOG_SENTINEL_BUDGET_BYTES: u64 = 42 * 1024 * 1024;

/// Exclusive upper bound on raymarch step counts for GPU TDR safety (`1..=31`).
pub const MAX_RAYMARCH_STEPS_EXCLUSIVE: u32 = 32;

const BUNDLE_DOMAIN_TAG: &[u8] = b"synthg:DeterministicProofBundle:v1\0";

fn default_sentinel_budget_bytes() -> u64 {
    PROLOG_SENTINEL_BUDGET_BYTES
}

/// Sealed, integer-only proof bundle backing `STAGE-5`..`STAGE-9` verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeterministicProofBundle {
    pub bundle_id: String,
    pub objective_id: String,
    pub artifact_sha256: String,
    pub producer_actor: ActorKind,
    pub provider_id: String,
    pub breaker_provider_id: Option<String>,
    pub claimed_complete: bool,
    pub verified: bool,
    pub holo_v2_section_present: bool,
    pub raymarch_max_steps: Option<u32>,
    pub ring_budget_utilization_bps: Option<u64>,
    pub software_rasterizer_fallback: bool,
    pub cpu_skinning_fallback: bool,
    pub sentinel_peak_bytes: Option<u64>,
    #[serde(default = "default_sentinel_budget_bytes")]
    pub sentinel_budget_bytes: u64,
    pub zero_js_eval: bool,
    #[serde(default)]
    pub sealed_digest_sha256: String,
    #[serde(default)]
    pub sub_proof_digests: BTreeMap<String, String>,
}

impl Default for DeterministicProofBundle {
    fn default() -> Self {
        Self {
            bundle_id: String::new(),
            objective_id: String::new(),
            artifact_sha256: String::new(),
            producer_actor: ActorKind::ModelProcessAgent,
            provider_id: String::new(),
            breaker_provider_id: None,
            claimed_complete: false,
            verified: false,
            holo_v2_section_present: false,
            raymarch_max_steps: None,
            ring_budget_utilization_bps: None,
            software_rasterizer_fallback: false,
            cpu_skinning_fallback: false,
            sentinel_peak_bytes: None,
            sentinel_budget_bytes: PROLOG_SENTINEL_BUDGET_BYTES,
            zero_js_eval: false,
            sealed_digest_sha256: String::new(),
            sub_proof_digests: BTreeMap::new(),
        }
    }
}

fn push_len_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_be_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn push_opt<T>(out: &mut Vec<u8>, opt: Option<T>, encode: impl FnOnce(&mut Vec<u8>, T)) {
    match opt {
        None => out.push(0),
        Some(v) => {
            out.push(1);
            encode(out, v);
        }
    }
}

fn canonical_bundle_payload(b: &DeterministicProofBundle) -> Vec<u8> {
    let mut out = Vec::with_capacity(256);
    out.extend_from_slice(BUNDLE_DOMAIN_TAG);
    push_len_str(&mut out, &b.bundle_id);
    push_len_str(&mut out, &b.objective_id);
    push_len_str(&mut out, &b.artifact_sha256);
    out.push(match b.producer_actor {
        ActorKind::NaturalPerson => 1,
        ActorKind::ModelProcessAgent => 2,
    });
    push_len_str(&mut out, &b.provider_id);
    push_opt(&mut out, b.breaker_provider_id.as_deref(), push_len_str);
    out.extend_from_slice(&[
        u8::from(b.claimed_complete),
        u8::from(b.verified),
        u8::from(b.holo_v2_section_present),
    ]);
    push_opt(&mut out, b.raymarch_max_steps, |o, v| o.extend_from_slice(&v.to_be_bytes()));
    push_opt(&mut out, b.ring_budget_utilization_bps, |o, v| o.extend_from_slice(&v.to_be_bytes()));
    out.extend_from_slice(&[
        u8::from(b.software_rasterizer_fallback),
        u8::from(b.cpu_skinning_fallback),
    ]);
    push_opt(&mut out, b.sentinel_peak_bytes, |o, v| o.extend_from_slice(&v.to_be_bytes()));
    out.extend_from_slice(&b.sentinel_budget_bytes.to_be_bytes());
    out.push(u8::from(b.zero_js_eval));
    out.extend_from_slice(&(b.sub_proof_digests.len() as u64).to_be_bytes());
    for (k, v) in &b.sub_proof_digests {
        push_len_str(&mut out, k);
        push_len_str(&mut out, v);
    }
    out
}

fn validate_sub_proof_digests(digests: &BTreeMap<String, String>) -> Result<(), GamError> {
    for (k, v) in digests {
        if k.trim().is_empty() {
            return Err(GamError::InvalidDigest("sub_proof_digests key is empty".into()));
        }
        if !is_valid_sha256_hex(v) {
            return Err(GamError::InvalidDigest(format!(
                "sub_proof_digests[{k}] is not lowercase 64-hex SHA-256"
            )));
        }
    }
    Ok(())
}

fn validate_sentinel_budget(budget: u64) -> Result<(), GamError> {
    if budget == 0 || budget > PROLOG_SENTINEL_BUDGET_BYTES {
        return Err(GamError::Invariant(format!(
            "sentinel_budget_bytes {budget} outside 1..={PROLOG_SENTINEL_BUDGET_BYTES}"
        )));
    }
    Ok(())
}

fn constant_time_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b.iter()).fold(0u8, |acc, (&x, &y)| acc | (x ^ y)) == 0
}

/// Compute and write the canonical SHA-256 seal digest across all bundle fields
/// except `sealed_digest_sha256`, with `sub_proof_digests` sorted via `BTreeMap`.
pub fn seal_bundle(bundle: &mut DeterministicProofBundle) -> Result<String, GamError> {
    if bundle.bundle_id.trim().is_empty()
        || bundle.objective_id.trim().is_empty()
        || bundle.provider_id.trim().is_empty()
    {
        return Err(GamError::Invariant(
            "bundle_id, objective_id, and provider_id must not be empty".into(),
        ));
    }
    if !bundle.artifact_sha256.is_empty() && !is_valid_sha256_hex(&bundle.artifact_sha256) {
        return Err(GamError::InvalidDigest(format!(
            "artifact_sha256 is invalid: {}",
            bundle.artifact_sha256
        )));
    }
    validate_sentinel_budget(bundle.sentinel_budget_bytes)?;
    validate_sub_proof_digests(&bundle.sub_proof_digests)?;

    let digest = sha256_hex(&canonical_bundle_payload(bundle));
    bundle.sealed_digest_sha256 = digest.clone();
    Ok(digest)
}

/// Recompute the canonical SHA-256 digest and fail closed on tampering or bad hex.
pub fn verify_bundle_seal(bundle: &DeterministicProofBundle) -> Result<(), GamError> {
    if !is_valid_sha256_hex(&bundle.sealed_digest_sha256) {
        return Err(GamError::InvalidDigest(format!(
            "sealed_digest_sha256 is not valid lowercase 64-hex: {}",
            bundle.sealed_digest_sha256
        )));
    }
    if !bundle.artifact_sha256.is_empty() && !is_valid_sha256_hex(&bundle.artifact_sha256) {
        return Err(GamError::InvalidDigest(format!(
            "artifact_sha256 is invalid: {}",
            bundle.artifact_sha256
        )));
    }
    validate_sub_proof_digests(&bundle.sub_proof_digests)?;

    let expected = sha256_hex(&canonical_bundle_payload(bundle));
    if !constant_time_eq_bytes(expected.as_bytes(), bundle.sealed_digest_sha256.as_bytes()) {
        return Err(GamError::InvalidDigest(format!(
            "bundle seal mismatch: expected {expected}, got {}",
            bundle.sealed_digest_sha256
        )));
    }
    Ok(())
}

/// Fail-closed check for mandatory completion metrics and safety ceilings.
pub fn check_mandatory_fields_for_complete(
    bundle: &DeterministicProofBundle,
) -> Result<(), GamError> {
    validate_sentinel_budget(bundle.sentinel_budget_bytes)?;
    if let Some(peak) = bundle.sentinel_peak_bytes {
        if peak > bundle.sentinel_budget_bytes {
            return Err(GamError::Invariant(format!(
                "sentinel_peak_bytes {peak} exceeds sentinel_budget_bytes {}",
                bundle.sentinel_budget_bytes
            )));
        }
    }
    if !bundle.zero_js_eval {
        return Err(GamError::Invariant(
            "zero_js_eval is false (JavaScript evaluation is forbidden)".into(),
        ));
    }
    validate_sub_proof_digests(&bundle.sub_proof_digests)?;
    if !bundle.claimed_complete {
        return Ok(());
    }
    if !is_valid_sha256_hex(&bundle.artifact_sha256) {
        return Err(GamError::MissingMandatoryMetric("artifact_sha256".into()));
    }
    if !bundle.holo_v2_section_present {
        return Err(GamError::MissingMandatoryMetric("holo_v2_section_present".into()));
    }
    let Some(steps) = bundle.raymarch_max_steps else {
        return Err(GamError::MissingMandatoryMetric("raymarch_max_steps".into()));
    };
    if steps == 0 || steps >= MAX_RAYMARCH_STEPS_EXCLUSIVE {
        return Err(GamError::Invariant(format!(
            "raymarch_max_steps {steps} outside valid range 1..={}",
            MAX_RAYMARCH_STEPS_EXCLUSIVE - 1
        )));
    }
    let Some(util_bps) = bundle.ring_budget_utilization_bps else {
        return Err(GamError::MissingMandatoryMetric("ring_budget_utilization_bps".into()));
    };
    if util_bps > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "ring_budget_utilization_bps {util_bps} exceeds {BPS_ONE} bps"
        )));
    }
    if bundle.sentinel_peak_bytes.is_none() {
        return Err(GamError::MissingMandatoryMetric("sentinel_peak_bytes".into()));
    }
    if bundle.software_rasterizer_fallback {
        return Err(GamError::Invariant("software_rasterizer_fallback must be false".into()));
    }
    if bundle.cpu_skinning_fallback {
        return Err(GamError::Invariant("cpu_skinning_fallback must be false".into()));
    }
    Ok(())
}

/// Validate mandatory completion fields and return `tier`'s survival-event floor.
pub fn required_survival_events_for_complete(
    bundle: &DeterministicProofBundle,
    tier: ComplexityTier,
) -> Result<u64, GamError> {
    check_mandatory_fields_for_complete(bundle)?;
    Ok(tier.survival_event_threshold())
}

/// Strict `AND` independence check: requires non-empty `breaker_provider_id`
/// and normalized lowercase inequality against non-empty `provider_id`.
pub fn is_breaker_independent(bundle: &DeterministicProofBundle) -> bool {
    let producer = bundle.provider_id.trim().to_ascii_lowercase();
    if producer.is_empty() {
        return false;
    }
    let Some(raw_breaker) = bundle.breaker_provider_id.as_deref() else {
        return false;
    };
    let breaker = raw_breaker.trim().to_ascii_lowercase();
    !breaker.is_empty() && breaker != producer
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_bundle() -> DeterministicProofBundle {
        let mut sub_proof_digests = BTreeMap::new();
        sub_proof_digests.insert("b_conform".into(), sha256_hex(b"conform-ok"));
        sub_proof_digests.insert("a_preflight".into(), sha256_hex(b"preflight-ok"));
        DeterministicProofBundle {
            bundle_id: "bundle-001".into(),
            objective_id: "obj-stage5-hero".into(),
            artifact_sha256: sha256_hex(b"artifact-bytes"),
            producer_actor: ActorKind::ModelProcessAgent,
            provider_id: "ProviderA".into(),
            breaker_provider_id: Some("ProviderB".into()),
            claimed_complete: true,
            verified: true,
            holo_v2_section_present: true,
            raymarch_max_steps: Some(24),
            ring_budget_utilization_bps: Some(7_500),
            software_rasterizer_fallback: false,
            cpu_skinning_fallback: false,
            sentinel_peak_bytes: Some(PROLOG_SENTINEL_BUDGET_BYTES),
            sentinel_budget_bytes: PROLOG_SENTINEL_BUDGET_BYTES,
            zero_js_eval: true,
            sealed_digest_sha256: String::new(),
            sub_proof_digests,
        }
    }

    #[test]
    fn seal_verify_and_tamper_detection_fail_closed() {
        let mut b = valid_bundle();
        let digest = seal_bundle(&mut b).unwrap();
        assert!(is_valid_sha256_hex(&digest));
        assert!(verify_bundle_seal(&b).is_ok());

        let mut reordered = b.clone();
        reordered.sub_proof_digests = b.sub_proof_digests.iter().rev().map(|(k, v)| (k.clone(), v.clone())).collect();
        assert!(verify_bundle_seal(&reordered).is_ok());

        let decoded: DeterministicProofBundle = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        assert!(verify_bundle_seal(&decoded).is_ok());

        let mut tampered = b.clone();
        tampered.raymarch_max_steps = Some(25);
        assert!(matches!(verify_bundle_seal(&tampered), Err(GamError::InvalidDigest(_))));

        let mut actor_tampered = b.clone();
        actor_tampered.producer_actor = ActorKind::NaturalPerson;
        assert!(matches!(verify_bundle_seal(&actor_tampered), Err(GamError::InvalidDigest(_))));

        let mut bad_hex = b.clone();
        bad_hex.sealed_digest_sha256 = bad_hex.sealed_digest_sha256.to_ascii_uppercase();
        assert!(matches!(verify_bundle_seal(&bad_hex), Err(GamError::InvalidDigest(_))));

        let mut bad_sub = b.clone();
        bad_sub.sub_proof_digests.insert("c_bad".into(), "not-a-digest".into());
        assert!(matches!(seal_bundle(&mut bad_sub), Err(GamError::InvalidDigest(_))));
    }

    #[test]
    fn mandatory_fields_and_sentinel_boundary_fail_closed() {
        let ok = valid_bundle();
        assert!(check_mandatory_fields_for_complete(&ok).is_ok());
        assert_eq!(required_survival_events_for_complete(&ok, ComplexityTier::TierLHero).unwrap(), 25);

        let mut no_steps = ok.clone();
        no_steps.raymarch_max_steps = None;
        assert!(matches!(check_mandatory_fields_for_complete(&no_steps), Err(GamError::MissingMandatoryMetric(f)) if f == "raymarch_max_steps"));

        let mut bad_steps = ok.clone();
        bad_steps.raymarch_max_steps = Some(32);
        assert!(matches!(check_mandatory_fields_for_complete(&bad_steps), Err(GamError::Invariant(_))));

        let mut no_ring = ok.clone();
        no_ring.ring_budget_utilization_bps = None;
        assert!(matches!(check_mandatory_fields_for_complete(&no_ring), Err(GamError::MissingMandatoryMetric(f)) if f == "ring_budget_utilization_bps"));

        let mut bad_ring = ok.clone();
        bad_ring.ring_budget_utilization_bps = Some(BPS_ONE + 1);
        assert!(matches!(check_mandatory_fields_for_complete(&bad_ring), Err(GamError::Invariant(_))));

        let mut bad_sha = ok.clone();
        bad_sha.artifact_sha256 = "DEAD".into();
        assert!(matches!(check_mandatory_fields_for_complete(&bad_sha), Err(GamError::MissingMandatoryMetric(f)) if f == "artifact_sha256"));

        let mut no_holo = ok.clone();
        no_holo.holo_v2_section_present = false;
        assert!(matches!(check_mandatory_fields_for_complete(&no_holo), Err(GamError::MissingMandatoryMetric(f)) if f == "holo_v2_section_present"));

        let mut over_sentinel = ok.clone();
        over_sentinel.sentinel_peak_bytes = Some(PROLOG_SENTINEL_BUDGET_BYTES + 1);
        assert!(matches!(check_mandatory_fields_for_complete(&over_sentinel), Err(GamError::Invariant(_))));

        let mut inflated_cap = ok.clone();
        inflated_cap.sentinel_budget_bytes = PROLOG_SENTINEL_BUDGET_BYTES + 1;
        assert!(matches!(check_mandatory_fields_for_complete(&inflated_cap), Err(GamError::Invariant(_))));

        let mut js_eval = ok.clone();
        js_eval.zero_js_eval = false;
        assert!(matches!(check_mandatory_fields_for_complete(&js_eval), Err(GamError::Invariant(_))));

        let mut sw = ok.clone();
        sw.software_rasterizer_fallback = true;
        assert!(matches!(check_mandatory_fields_for_complete(&sw), Err(GamError::Invariant(_))));

        let draft = DeterministicProofBundle {
            zero_js_eval: true,
            ..Default::default()
        };
        assert!(check_mandatory_fields_for_complete(&draft).is_ok());
    }

    #[test]
    fn breaker_independence_is_strict_and_case_insensitive() {
        let mut b = valid_bundle();
        assert!(is_breaker_independent(&b));
        b.breaker_provider_id = None;
        assert!(!is_breaker_independent(&b));
        b.breaker_provider_id = Some("  providera  ".into());
        assert!(!is_breaker_independent(&b));
        b.breaker_provider_id = Some("   ".into());
        assert!(!is_breaker_independent(&b));
        b.breaker_provider_id = Some("providerb".into());
        b.provider_id = "  ".into();
        assert!(!is_breaker_independent(&b));
    }

    #[test]
    fn field_concatenation_cannot_collide_in_canonical_payload() {
        let mut a = valid_bundle();
        a.bundle_id = "ab".into();
        a.objective_id = "c".into();
        let mut b = valid_bundle();
        b.bundle_id = "a".into();
        b.objective_id = "bc".into();
        assert_ne!(seal_bundle(&mut a).unwrap(), seal_bundle(&mut b).unwrap());
    }
}
