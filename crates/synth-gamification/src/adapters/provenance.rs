// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Adapter for `QarConstructAttemptCost` and `AttemptSeries` resource-lineage accounting.
//!
//! All metrics recorded here represent `UnitTag::ResourceObservationUnit` observations;
//! natural persons are never slashed, quarantined, or token-penalized.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::types::{
    is_valid_sha256_hex, sha256_hex, ActorKind, GamError, UnitTag,
};

/// Canonical resource observation record mirroring `QarConstructAttemptCost` across
/// an `AttemptSeries` retry sequence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttemptCostRecord {
    pub attempt_id: String,
    pub actor_kind: ActorKind,
    pub provider_id: String,
    pub model_id: String,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub wall_time_ms: u64,
    pub energy_milli_joules: u64,
    pub bound_artifact_sha256: String,
    pub base_weights_digest: Option<String>,
}

impl AttemptCostRecord {
    /// Resource cost telemetry is strictly typed as `ResourceObservationUnit` and
    /// never conflated with `ProductionPointUnit` or monetary settlement units.
    pub const fn unit_tag(&self) -> UnitTag {
        UnitTag::ResourceObservationUnit
    }

    /// Overflow-safe total tokens (`tokens_in + tokens_out`) for this attempt.
    pub fn total_tokens(&self) -> u128 {
        (self.tokens_in as u128).saturating_add(self.tokens_out as u128)
    }
}

/// Aggregated summary of an `AttemptSeries` cost sequence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttemptSeriesCostSummary {
    pub attempt_count: usize,
    pub cumulative_tokens_in: u128,
    pub cumulative_tokens_out: u128,
    pub cumulative_tokens: u128,
    pub cumulative_wall_time_ms: u128,
    pub cumulative_energy_milli_joules: u128,
    pub series_digest_sha256: String,
    pub unit_tag: UnitTag,
}

/// Compute overflow-safe cumulative tokens (`tokens_in + tokens_out`) across all
/// attempts in an `AttemptSeries` using `u128::saturating_add`.
pub fn cumulative_tokens_for_series(records: &[AttemptCostRecord]) -> u128 {
    records
        .iter()
        .fold(0u128, |acc, r| acc.saturating_add(r.total_tokens()))
}

/// Validate a single [`AttemptCostRecord`] fail-closed.
///
/// - Requires non-empty `attempt_id`.
/// - Requires `bound_artifact_sha256` to be a valid 64-character lowercase SHA-256 hex digest.
/// - Validates `base_weights_digest` format whenever `Some(...)` is present.
/// - For [`ActorKind::ModelProcessAgent`], requires non-empty `provider_id`, `model_id`,
///   and `base_weights_digest` (`Some(...)`) to anchor quarantine/league identity.
/// - [`ActorKind::NaturalPerson`] never requires `base_weights_digest` and is never
///   subject to model quarantine or token penalties.
pub fn validate_attempt_cost(record: &AttemptCostRecord) -> Result<(), GamError> {
    if record.attempt_id.trim().is_empty() {
        return Err(GamError::MissingMandatoryMetric("attempt_id".into()));
    }
    if !is_valid_sha256_hex(&record.bound_artifact_sha256) {
        return Err(GamError::InvalidDigest(record.bound_artifact_sha256.clone()));
    }
    if let Some(ref weights_digest) = record.base_weights_digest {
        if !is_valid_sha256_hex(weights_digest) {
            return Err(GamError::InvalidDigest(weights_digest.clone()));
        }
    }
    if record.actor_kind == ActorKind::ModelProcessAgent {
        if record.provider_id.trim().is_empty() {
            return Err(GamError::MissingMandatoryMetric("provider_id".into()));
        }
        if record.model_id.trim().is_empty() {
            return Err(GamError::MissingMandatoryMetric("model_id".into()));
        }
        if record.base_weights_digest.is_none() {
            return Err(GamError::MissingMandatoryMetric(
                "base_weights_digest (required for ModelProcessAgent quarantine identity)".into(),
            ));
        }
    }
    Ok(())
}

/// Validate every record in an `AttemptSeries` and compute a deterministic summary.
pub fn summarize_cost_series(records: &[AttemptCostRecord]) -> Result<AttemptSeriesCostSummary, GamError> {
    if records.is_empty() {
        return Err(GamError::MissingMandatoryMetric("attempt_series_records".into()));
    }
    let mut cumulative_tokens_in: u128 = 0;
    let mut cumulative_tokens_out: u128 = 0;
    let mut cumulative_wall_time_ms: u128 = 0;
    let mut cumulative_energy_milli_joules: u128 = 0;
    for rec in records {
        validate_attempt_cost(rec)?;
        cumulative_tokens_in = cumulative_tokens_in.saturating_add(rec.tokens_in as u128);
        cumulative_tokens_out = cumulative_tokens_out.saturating_add(rec.tokens_out as u128);
        cumulative_wall_time_ms = cumulative_wall_time_ms.saturating_add(rec.wall_time_ms as u128);
        cumulative_energy_milli_joules =
            cumulative_energy_milli_joules.saturating_add(rec.energy_milli_joules as u128);
    }
    Ok(AttemptSeriesCostSummary {
        attempt_count: records.len(),
        cumulative_tokens_in,
        cumulative_tokens_out,
        cumulative_tokens: cumulative_tokens_in.saturating_add(cumulative_tokens_out),
        cumulative_wall_time_ms,
        cumulative_energy_milli_joules,
        series_digest_sha256: compute_cost_series_digest(records),
        unit_tag: UnitTag::ResourceObservationUnit,
    })
}

fn push_len_prefixed(buf: &mut Vec<u8>, bytes: &[u8]) {
    buf.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    buf.extend_from_slice(bytes);
}

/// Compute a deterministic, length-delimited SHA-256 hex digest over an `AttemptSeries`.
pub fn compute_cost_series_digest(records: &[AttemptCostRecord]) -> String {
    let mut buf = Vec::with_capacity(64 + records.len() * 192);
    buf.extend_from_slice(b"synthg:attempt-cost-series/v1\0");
    buf.extend_from_slice(&(records.len() as u64).to_le_bytes());
    for rec in records {
        push_len_prefixed(&mut buf, rec.attempt_id.as_bytes());
        let actor_tag = match rec.actor_kind {
            ActorKind::NaturalPerson => 0u8,
            ActorKind::ModelProcessAgent => 1u8,
        };
        buf.push(actor_tag);
        push_len_prefixed(&mut buf, rec.provider_id.as_bytes());
        push_len_prefixed(&mut buf, rec.model_id.as_bytes());
        buf.extend_from_slice(&rec.tokens_in.to_le_bytes());
        buf.extend_from_slice(&rec.tokens_out.to_le_bytes());
        buf.extend_from_slice(&rec.wall_time_ms.to_le_bytes());
        buf.extend_from_slice(&rec.energy_milli_joules.to_le_bytes());
        push_len_prefixed(&mut buf, rec.bound_artifact_sha256.as_bytes());
        match &rec.base_weights_digest {
            None => buf.push(0u8),
            Some(digest) => {
                buf.push(1u8);
                push_len_prefixed(&mut buf, digest.as_bytes());
            }
        }
    }
    sha256_hex(&buf)
}

fn parse_actor_kind(v: Option<&Value>) -> Result<ActorKind, GamError> {
    let raw = v
        .and_then(Value::as_str)
        .ok_or_else(|| GamError::MissingMandatoryMetric("actor_kind".into()))?;
    match raw.trim().to_ascii_lowercase().as_str() {
        "naturalperson" | "natural_person" | "values:naturalperson" => Ok(ActorKind::NaturalPerson),
        "modelprocessagent" | "model_process_agent" | "synthg:modelprocessagent" => {
            Ok(ActorKind::ModelProcessAgent)
        }
        _ => Err(GamError::Serialization(format!("unknown ActorKind: '{raw}'"))),
    }
}

fn req_u64(obj: &serde_json::Map<String, Value>, key: &str) -> Result<u64, GamError> {
    obj.get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| GamError::MissingMandatoryMetric(key.into()))
}

fn req_str(obj: &serde_json::Map<String, Value>, key: &str) -> Result<String, GamError> {
    obj.get(key)
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .ok_or_else(|| GamError::MissingMandatoryMetric(key.into()))
}

/// Parse and validate an [`AttemptCostRecord`] from a JSON object (rejects non-integer numbers).
pub fn from_json_value(v: &Value) -> Result<AttemptCostRecord, GamError> {
    let obj = v
        .as_object()
        .ok_or_else(|| GamError::Serialization("attempt cost record must be an object".into()))?;
    let base_weights_digest = match obj.get("base_weights_digest") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        Some(_) => {
            return Err(GamError::Serialization(
                "base_weights_digest must be a string or null".into(),
            ))
        }
    };
    let record = AttemptCostRecord {
        attempt_id: req_str(obj, "attempt_id")?,
        actor_kind: parse_actor_kind(obj.get("actor_kind"))?,
        provider_id: req_str(obj, "provider_id")?,
        model_id: req_str(obj, "model_id")?,
        tokens_in: req_u64(obj, "tokens_in")?,
        tokens_out: req_u64(obj, "tokens_out")?,
        wall_time_ms: req_u64(obj, "wall_time_ms")?,
        energy_milli_joules: req_u64(obj, "energy_milli_joules")?,
        bound_artifact_sha256: req_str(obj, "bound_artifact_sha256")?,
        base_weights_digest,
    };
    validate_attempt_cost(&record)?;
    Ok(record)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn valid_ai_attempt(id: &str, tokens_in: u64, tokens_out: u64) -> AttemptCostRecord {
        AttemptCostRecord {
            attempt_id: id.into(),
            actor_kind: ActorKind::ModelProcessAgent,
            provider_id: "entity:colab-ultra".into(),
            model_id: "model:synth-coder-v2".into(),
            tokens_in,
            tokens_out,
            wall_time_ms: 4_250,
            energy_milli_joules: 18_500,
            bound_artifact_sha256: sha256_hex(id.as_bytes()),
            base_weights_digest: Some(sha256_hex(b"weights-v2")),
        }
    }

    #[test]
    fn cumulative_tokens_summation_is_overflow_safe() {
        let series = vec![
            valid_ai_attempt("att-1", 1_200, 800),
            valid_ai_attempt("att-2", 950, 1_050),
            valid_ai_attempt("att-3", 500, 500),
        ];
        assert_eq!(cumulative_tokens_for_series(&series), 5_000);

        // Overflow saturation at u128::MAX across pathological counts
        let huge_a = valid_ai_attempt("huge-1", u64::MAX, u64::MAX);
        let huge_b = valid_ai_attempt("huge-2", u64::MAX, u64::MAX);
        let sum = cumulative_tokens_for_series(&[huge_a, huge_b]);
        assert_eq!(sum, (u64::MAX as u128) * 4);
    }

    #[test]
    fn model_process_agent_requires_base_weights_digest_while_natural_person_does_not() {
        let mut ai = valid_ai_attempt("att-ai", 100, 50);
        assert!(validate_attempt_cost(&ai).is_ok());
        assert!(ai.actor_kind.is_slashable());

        ai.base_weights_digest = None;
        assert!(matches!(
            validate_attempt_cost(&ai),
            Err(GamError::MissingMandatoryMetric(_))
        ));

        let human = AttemptCostRecord {
            attempt_id: "att-human-1".into(),
            actor_kind: ActorKind::NaturalPerson,
            provider_id: "sanctuary:local".into(),
            model_id: String::new(),
            tokens_in: 0,
            tokens_out: 0,
            wall_time_ms: 90_000,
            energy_milli_joules: 1_200,
            bound_artifact_sha256: sha256_hex(b"human-craft"),
            base_weights_digest: None,
        };
        assert!(validate_attempt_cost(&human).is_ok());
        assert!(!human.actor_kind.is_slashable());
        assert_eq!(human.unit_tag(), UnitTag::ResourceObservationUnit);
    }

    #[test]
    fn rejects_malformed_sha256_digests_and_computes_deterministic_series_digest() {
        let mut bad_artifact = valid_ai_attempt("att-bad", 10, 20);
        bad_artifact.bound_artifact_sha256 = "DEAD".repeat(16);
        assert!(matches!(
            validate_attempt_cost(&bad_artifact),
            Err(GamError::InvalidDigest(_))
        ));

        let mut bad_weights = valid_ai_attempt("att-bad-w", 10, 20);
        bad_weights.base_weights_digest = Some("short".into());
        assert!(matches!(
            validate_attempt_cost(&bad_weights),
            Err(GamError::InvalidDigest(_))
        ));

        let s1 = vec![
            valid_ai_attempt("att-1", 300, 200),
            valid_ai_attempt("att-2", 400, 100),
        ];
        let mut s2 = s1.clone();
        let d1 = compute_cost_series_digest(&s1);
        assert!(is_valid_sha256_hex(&d1));
        assert_eq!(d1, compute_cost_series_digest(&s2));

        s2[1].tokens_out = 101;
        assert_ne!(d1, compute_cost_series_digest(&s2));

        let summary = summarize_cost_series(&s1).expect("valid series");
        assert_eq!(summary.cumulative_tokens, 1_000);
        assert_eq!(summary.series_digest_sha256, d1);
        assert_eq!(summary.unit_tag, UnitTag::ResourceObservationUnit);
    }

    #[test]
    fn json_ingestion_rejects_fractional_numbers() {
        let payload = json!({
            "attempt_id": "att-json",
            "actor_kind": "ModelProcessAgent",
            "provider_id": "entity:colab",
            "model_id": "model:qwen",
            "tokens_in": 100.5,
            "tokens_out": 50,
            "wall_time_ms": 1000,
            "energy_milli_joules": 500,
            "bound_artifact_sha256": sha256_hex(b"json-art"),
            "base_weights_digest": sha256_hex(b"json-w")
        });
        assert!(from_json_value(&payload).is_err());
    }
}
