// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Adapter for Synth's 9-stage `qprod:*` (`STAGE-1:DISCOVER` .. `STAGE-9:SEAL-STREAM`)
//! production ledger and `STAGE-7:ACCEPT` audit summaries.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::types::{
    div_round_bankers_u128, is_valid_sha256_hex, ActorKind, ComplexityTier, GamError,
    ProductionStage, BPS_ONE,
};

/// Total number of canonical `qprod:*` stages.
pub const QPROD_STAGE_COUNT: u64 = 9;
/// Minimum expected strata count for `qprod:SealReadyChronicleElementShape`.
pub const QPROD_SEAL_READY_STRATA: u8 = 5;

struct StageSpec {
    stage: ProductionStage,
    canonical: &'static str,
    aliases: &'static [&'static str],
}

const STAGE_SPECS: [StageSpec; 9] = [
    StageSpec { stage: ProductionStage::Discover, canonical: "STAGE-1:DISCOVER", aliases: &["STAGE-1:DISCOVER", "STAGE1:DISCOVER", "QPROD:STAGE1DISCOVER", "DISCOVER", "STAGE-1", "STAGE1", "1"] },
    StageSpec { stage: ProductionStage::TargetArt, canonical: "STAGE-2:SPECIFY", aliases: &["STAGE-2:SPECIFY", "STAGE-2:TARGET-ART", "STAGE-2:TARGETART", "STAGE2:SPECIFY", "STAGE2:TARGET-ART", "QPROD:STAGE2SPECIFY", "SPECIFY", "TARGET-ART", "TARGETART", "STAGE-2", "STAGE2", "2"] },
    StageSpec { stage: ProductionStage::Plan, canonical: "STAGE-3:PLAN", aliases: &["STAGE-3:PLAN", "STAGE3:PLAN", "QPROD:STAGE3PLAN", "PLAN", "STAGE-3", "STAGE3", "3"] },
    StageSpec { stage: ProductionStage::Author, canonical: "STAGE-4:CRAFT", aliases: &["STAGE-4:CRAFT", "STAGE-4:AUTHOR", "STAGE4:CRAFT", "STAGE4:AUTHOR", "QPROD:STAGE4CRAFT", "CRAFT", "AUTHOR", "STAGE-4", "STAGE4", "4"] },
    StageSpec { stage: ProductionStage::Verify, canonical: "STAGE-5:SUBSTANTIATE", aliases: &["STAGE-5:SUBSTANTIATE", "STAGE-5:VERIFY", "STAGE5:SUBSTANTIATE", "STAGE5:VERIFY", "QPROD:STAGE5SUBSTANTIATE", "SUBSTANTIATE", "VERIFY", "STAGE-5", "STAGE5", "5"] },
    StageSpec { stage: ProductionStage::Actuate, canonical: "STAGE-6:ACTUATE", aliases: &["STAGE-6:ACTUATE", "STAGE6:ACTUATE", "QPROD:STAGE6ACTUATE", "ACTUATE", "STAGE-6", "STAGE6", "6"] },
    StageSpec { stage: ProductionStage::Accept, canonical: "STAGE-7:ACCEPT", aliases: &["STAGE-7:ACCEPT", "STAGE7:ACCEPT", "QPROD:STAGE7ACCEPT", "ACCEPT", "STAGE-7", "STAGE7", "7"] },
    StageSpec { stage: ProductionStage::Optimise, canonical: "STAGE-8:DERIVE", aliases: &["STAGE-8:DERIVE", "STAGE-8:OPTIMISE", "STAGE-8:OPTIMIZE", "STAGE8:DERIVE", "STAGE8:OPTIMISE", "QPROD:STAGE8DERIVE", "DERIVE", "OPTIMISE", "OPTIMIZE", "STAGE-8", "STAGE8", "8"] },
    StageSpec { stage: ProductionStage::SealStream, canonical: "STAGE-9:SEAL-STREAM", aliases: &["STAGE-9:SEAL-STREAM", "STAGE-9:SEALSTREAM", "STAGE-9:SEAL-AND-STREAM", "STAGE9:SEAL-STREAM", "QPROD:STAGE9SEAL-STREAM", "QPROD:STAGE9SEALANDSTREAM", "SEAL-STREAM", "SEALSTREAM", "SEAL-AND-STREAM", "SEAL", "STAGE-9", "STAGE9", "9"] },
];

/// Summary of a `STAGE-7:ACCEPT` evaluation over `qprod:SealReadyChronicleElementShape`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcceptanceAuditSummary {
    pub passed: bool,
    pub strata_passed_count: u8,
    pub total_strata: u8,
    pub uses_legacy_hex_color_fallback: bool,
    pub human_steward_did: Option<String>,
    pub audit_sha256: Option<String>,
    #[serde(default)]
    pub violations: Vec<String>,
}

fn is_valid_steward_did(did: &str) -> bool {
    let trimmed = did.trim();
    if let Some(rest) = trimmed.strip_prefix("did:qi:") {
        !rest.is_empty() && !rest.chars().any(char::is_whitespace)
    } else if let Some(rest) = trimmed.strip_prefix("did:") {
        if let Some((method, id)) = rest.split_once(':') {
            !method.is_empty() && !id.is_empty() && !trimmed.chars().any(char::is_whitespace)
        } else {
            false
        }
    } else {
        false
    }
}

impl AcceptanceAuditSummary {
    /// Validate internal consistency, natural-person DID format, and SHA-256 digest.
    pub fn validate(&self) -> Result<(), GamError> {
        if self.total_strata == 0 || self.strata_passed_count > self.total_strata {
            return Err(GamError::Invariant(format!(
                "invalid strata counts: {}/{}",
                self.strata_passed_count, self.total_strata
            )));
        }
        if let Some(ref digest) = self.audit_sha256 {
            if !is_valid_sha256_hex(digest) {
                return Err(GamError::InvalidDigest(digest.clone()));
            }
        }
        if let Some(ref did) = self.human_steward_did {
            if !is_valid_steward_did(did) {
                return Err(GamError::Invariant(format!("invalid steward DID: {did}")));
            }
        }
        if self.passed
            && (self.strata_passed_count < self.total_strata
                || self.uses_legacy_hex_color_fallback
                || !self.violations.is_empty())
        {
            return Err(GamError::Invariant(
                "acceptance cannot pass with incomplete strata, legacy hex fallback, or violations"
                    .into(),
            ));
        }
        Ok(())
    }
}

/// Strongly-typed outcome record for a single `qprod:*` stage execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QprodStageRecord {
    pub stage: ProductionStage,
    pub passed: bool,
    pub mandatory: bool,
    pub actor_id: String,
    pub actor_kind: ActorKind,
    pub recorded_at_unix_s: u64,
    pub artifact_digest_sha256: Option<String>,
    pub note: Option<String>,
}

/// Strongly-typed snapshot of a 9-stage `qprod:*` pipeline run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QprodPipelineSnapshot {
    pub schema: String,
    pub chronicle_did: String,
    pub title: String,
    pub complexity_tier: ComplexityTier,
    pub current_stage: ProductionStage,
    pub stage_records: Vec<QprodStageRecord>,
    pub acceptance: Option<AcceptanceAuditSummary>,
    pub sealed_hmc_sha256: Option<String>,
    pub safeguard_halt_reason: Option<String>,
    pub completion_bps: u64,
}

impl QprodPipelineSnapshot {
    /// Validate stage progression, digests, acceptance summary, and exact completion bps.
    pub fn validate(&self) -> Result<(), GamError> {
        if self.chronicle_did.trim().is_empty() {
            return Err(GamError::MissingMandatoryMetric("chronicle_did".into()));
        }
        if self.title.trim().is_empty() {
            return Err(GamError::MissingMandatoryMetric("title".into()));
        }
        if self.completion_bps > BPS_ONE {
            return Err(GamError::Invariant(format!(
                "completion_bps ({}) exceeds BPS_ONE ({BPS_ONE})",
                self.completion_bps
            )));
        }
        if let Some(ref digest) = self.sealed_hmc_sha256 {
            if !is_valid_sha256_hex(digest) {
                return Err(GamError::InvalidDigest(digest.clone()));
            }
        }
        if let Some(ref acc) = self.acceptance {
            acc.validate()?;
        }
        validate_stage_progression(&self.stage_records)?;
        let expected_bps = compute_stage_completion_bps(&self.stage_records);
        if self.completion_bps != expected_bps {
            return Err(GamError::Invariant(format!(
                "completion_bps ({}) does not match computed stage completion ({expected_bps})",
                self.completion_bps
            )));
        }
        let max_ord = self.stage_records.iter().map(|r| stage_ordinal(r.stage)).max().unwrap_or(0);
        if stage_ordinal(self.current_stage) > max_ord {
            return Err(GamError::Invariant(format!(
                "current_stage {} exceeds recorded progression (max ordinal {max_ord})",
                stage_code(self.current_stage)
            )));
        }
        Ok(())
    }

    /// Returns `true` iff all 9 stages passed with zero failed records, acceptance passed
    /// with at least [`QPROD_SEAL_READY_STRATA`] complete strata, no legacy hex fallback,
    /// valid natural-person steward DID, valid acceptance and seal SHA-256 digests, and no
    /// active safeguard halt.
    pub fn is_seal_ready(&self) -> bool {
        if self.safeguard_halt_reason.is_some() {
            return false;
        }
        let all_nine_passed = STAGE_SPECS.iter().all(|spec| {
            let mut count = 0usize;
            for r in self.stage_records.iter().filter(|r| r.stage == spec.stage) {
                if !r.passed {
                    return false;
                }
                count += 1;
            }
            count > 0
        });
        let acceptance_ok = self.acceptance.as_ref().is_some_and(|a| {
            a.passed
                && a.total_strata >= QPROD_SEAL_READY_STRATA
                && a.strata_passed_count == a.total_strata
                && !a.uses_legacy_hex_color_fallback
                && a.violations.is_empty()
                && a.human_steward_did.as_deref().is_some_and(is_valid_steward_did)
                && a.audit_sha256.as_deref().is_some_and(is_valid_sha256_hex)
        });
        let seal_ok = self.sealed_hmc_sha256.as_deref().is_some_and(is_valid_sha256_hex);
        all_nine_passed && acceptance_ok && seal_ok && self.validate().is_ok()
    }
}

/// Return the 1-based ordinal (`1..=9`) for a [`ProductionStage`].
pub const fn stage_ordinal(stage: ProductionStage) -> u8 {
    match stage {
        ProductionStage::Discover => 1,
        ProductionStage::TargetArt => 2,
        ProductionStage::Plan => 3,
        ProductionStage::Author => 4,
        ProductionStage::Verify => 5,
        ProductionStage::Actuate => 6,
        ProductionStage::Accept => 7,
        ProductionStage::Optimise => 8,
        ProductionStage::SealStream => 9,
    }
}

/// Return the canonical `STAGE-N:*` code for a [`ProductionStage`].
pub const fn stage_code(stage: ProductionStage) -> &'static str {
    STAGE_SPECS[(stage_ordinal(stage) - 1) as usize].canonical
}

/// Parse canonical `"STAGE-1:DISCOVER"` .. `"STAGE-9:SEAL-STREAM"` codes and aliases.
pub fn parse_stage_code(code: &str) -> Result<ProductionStage, GamError> {
    let norm = code.trim().to_ascii_uppercase().replace('_', "-");
    STAGE_SPECS
        .iter()
        .find(|spec| spec.aliases.contains(&norm.as_str()))
        .map(|spec| spec.stage)
        .ok_or_else(|| GamError::Invariant(format!("unknown qprod stage code: '{code}'")))
}

/// Fail-closed validation of monotonic stage ordering and prerequisite pass status.
///
/// Any earlier stage containing a `passed: false` record (even when `mandatory: false`)
/// blocks progression to later stages.
pub fn validate_stage_progression(records: &[QprodStageRecord]) -> Result<(), GamError> {
    if records.is_empty() {
        return Err(GamError::MissingMandatoryMetric("stage_records".into()));
    }
    let mut prev_ord: u8 = 0;
    let mut seen = [false; 9];
    let mut any_failed = [false; 9];
    let mut passed_any = [false; 9];

    for rec in records {
        if rec.actor_id.trim().is_empty() {
            return Err(GamError::MissingMandatoryMetric("stage_record.actor_id".into()));
        }
        if let Some(ref digest) = rec.artifact_digest_sha256 {
            if !is_valid_sha256_hex(digest) {
                return Err(GamError::InvalidDigest(digest.clone()));
            }
        }
        let ord = stage_ordinal(rec.stage);
        if ord < prev_ord {
            return Err(GamError::Invariant(format!(
                "non-monotonic stage order: {} follows stage {prev_ord}",
                stage_code(rec.stage)
            )));
        }
        for earlier_idx in 0..(ord as usize - 1) {
            if !seen[earlier_idx] || any_failed[earlier_idx] || !passed_any[earlier_idx] {
                return Err(GamError::Invariant(format!(
                    "cannot advance to {} while earlier stage {} is missing or failed",
                    stage_code(rec.stage),
                    STAGE_SPECS[earlier_idx].canonical
                )));
            }
        }
        let idx = (ord - 1) as usize;
        seen[idx] = true;
        if rec.passed {
            passed_any[idx] = true;
        } else {
            any_failed[idx] = true;
        }
        prev_ord = ord;
    }
    Ok(())
}

/// Compute exact integer completion bps (`0..=BPS_ONE`) across the 9 canonical stages.
///
/// Fail-closed rule: a stage counts as passed iff it has at least one `passed: true`
/// record and zero `passed: false` records (regardless of `mandatory`).
pub fn compute_stage_completion_bps(records: &[QprodStageRecord]) -> u64 {
    let passed_count = STAGE_SPECS
        .iter()
        .filter(|spec| {
            let mut saw_pass = false;
            for r in records.iter().filter(|r| r.stage == spec.stage) {
                if !r.passed {
                    return false;
                }
                saw_pass = true;
            }
            saw_pass
        })
        .count() as u128;
    div_round_bankers_u128(passed_count * BPS_ONE as u128, QPROD_STAGE_COUNT as u128) as u64
}

fn parse_actor_kind(v: Option<&Value>) -> Result<ActorKind, GamError> {
    let raw = v.and_then(Value::as_str).ok_or_else(|| GamError::MissingMandatoryMetric("actor_kind".into()))?;
    match raw.trim().to_ascii_lowercase().as_str() {
        "naturalperson" | "natural_person" | "values:naturalperson" => Ok(ActorKind::NaturalPerson),
        "modelprocessagent" | "model_process_agent" | "synthg:modelprocessagent" => Ok(ActorKind::ModelProcessAgent),
        _ => Err(GamError::Serialization(format!("unknown ActorKind: '{raw}'"))),
    }
}

fn parse_complexity_tier(v: Option<&Value>) -> Result<ComplexityTier, GamError> {
    let Some(raw) = v.and_then(Value::as_str) else {
        return Ok(ComplexityTier::TierMStandard);
    };
    match raw.trim().to_ascii_lowercase().replace('_', "").as_str() {
        "tiersmicro" | "tiers" => Ok(ComplexityTier::TierSMicro),
        "tiermstandard" | "tierm" => Ok(ComplexityTier::TierMStandard),
        "tierlhero" | "tierl" => Ok(ComplexityTier::TierLHero),
        "tierxlchronicle" | "tierxl" => Ok(ComplexityTier::TierXLChronicle),
        _ => Err(GamError::Serialization(format!("unknown ComplexityTier: '{raw}'"))),
    }
}

fn req_str(obj: &Map<String, Value>, key: &str) -> Result<String, GamError> {
    obj.get(key)
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| GamError::MissingMandatoryMetric(key.into()))
}

fn opt_str(obj: &Map<String, Value>, key: &str) -> Result<Option<String>, GamError> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok((!s.trim().is_empty()).then(|| s.trim().to_string())),
        Some(_) => Err(GamError::Serialization(format!("{key} must be a string"))),
    }
}

fn req_bool(obj: &Map<String, Value>, key: &str, metric_name: &str) -> Result<bool, GamError> {
    match obj.get(key) {
        None | Some(Value::Null) => Err(GamError::MissingMandatoryMetric(metric_name.into())),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(GamError::Serialization(format!("{metric_name} must be a boolean"))),
    }
}

fn opt_bool_default(
    obj: &Map<String, Value>,
    key: &str,
    metric_name: &str,
    default: bool,
) -> Result<bool, GamError> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(GamError::Serialization(format!("{metric_name} must be a boolean"))),
    }
}

fn req_u8(obj: &Map<String, Value>, key: &str, metric_name: &str) -> Result<u8, GamError> {
    match obj.get(key) {
        None | Some(Value::Null) => Err(GamError::MissingMandatoryMetric(metric_name.into())),
        Some(v) => v
            .as_u64()
            .and_then(|n| u8::try_from(n).ok())
            .ok_or_else(|| GamError::Serialization(format!("{metric_name} must be an unsigned u8 integer"))),
    }
}

fn req_u64(obj: &Map<String, Value>, key: &str, metric_name: &str) -> Result<u64, GamError> {
    match obj.get(key) {
        None | Some(Value::Null) => Err(GamError::MissingMandatoryMetric(metric_name.into())),
        Some(v) => v
            .as_u64()
            .ok_or_else(|| GamError::Serialization(format!("{metric_name} must be an unsigned u64 integer"))),
    }
}

fn parse_acceptance(v: &Value) -> Result<AcceptanceAuditSummary, GamError> {
    let obj = v.as_object().ok_or_else(|| GamError::Serialization("acceptance must be an object".into()))?;
    let passed = req_bool(obj, "passed", "acceptance.passed")?;
    let strata_passed_count = req_u8(obj, "strata_passed_count", "acceptance.strata_passed_count")?;
    let total_strata = req_u8(obj, "total_strata", "acceptance.total_strata")?;
    let uses_legacy_hex_color_fallback = req_bool(
        obj,
        "uses_legacy_hex_color_fallback",
        "acceptance.uses_legacy_hex_color_fallback",
    )?;
    let violations = match obj.get("violations") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(arr)) => arr
            .iter()
            .map(|x| {
                x.as_str()
                    .map(ToString::to_string)
                    .ok_or_else(|| GamError::Serialization("violation must be string".into()))
            })
            .collect::<Result<Vec<_>, _>>()?,
        Some(_) => return Err(GamError::Serialization("violations must be an array".into())),
    };
    let summary = AcceptanceAuditSummary {
        passed,
        strata_passed_count,
        total_strata,
        uses_legacy_hex_color_fallback,
        human_steward_did: opt_str(obj, "human_steward_did")?,
        audit_sha256: opt_str(obj, "audit_sha256")?,
        violations,
    };
    summary.validate()?;
    Ok(summary)
}

/// Parse and fail-closed validate a [`QprodPipelineSnapshot`] from untyped JSON.
pub fn from_json_value(v: &Value) -> Result<QprodPipelineSnapshot, GamError> {
    let obj = v.as_object().ok_or_else(|| GamError::Serialization("qprod snapshot must be an object".into()))?;
    let raw_records = obj
        .get("stage_records")
        .and_then(Value::as_array)
        .ok_or_else(|| GamError::MissingMandatoryMetric("stage_records".into()))?;
    let mut stage_records = Vec::with_capacity(raw_records.len());
    for entry in raw_records {
        let r = entry.as_object().ok_or_else(|| GamError::Serialization("stage_record must be an object".into()))?;
        stage_records.push(QprodStageRecord {
            stage: parse_stage_code(&req_str(r, "stage")?)?,
            passed: req_bool(r, "passed", "stage_record.passed")?,
            mandatory: opt_bool_default(r, "mandatory", "stage_record.mandatory", true)?,
            actor_id: req_str(r, "actor_id")?,
            actor_kind: parse_actor_kind(r.get("actor_kind"))?,
            recorded_at_unix_s: req_u64(r, "recorded_at_unix_s", "stage_record.recorded_at_unix_s")?,
            artifact_digest_sha256: opt_str(r, "artifact_digest_sha256")?,
            note: opt_str(r, "note")?,
        });
    }
    let acceptance = obj.get("acceptance").filter(|x| !x.is_null()).map(parse_acceptance).transpose()?;
    let completion_bps = match obj.get("completion_bps") {
        None | Some(Value::Null) => compute_stage_completion_bps(&stage_records),
        Some(n) => n
            .as_u64()
            .ok_or_else(|| GamError::Serialization("completion_bps must be an integer".into()))?,
    };
    let snapshot = QprodPipelineSnapshot {
        schema: opt_str(obj, "schema")?.unwrap_or_else(|| "qprod.pipeline-ledger/v1.9".into()),
        chronicle_did: req_str(obj, "chronicle_did")?,
        title: req_str(obj, "title")?,
        complexity_tier: parse_complexity_tier(obj.get("complexity_tier"))?,
        current_stage: parse_stage_code(&req_str(obj, "current_stage")?)?,
        stage_records,
        acceptance,
        sealed_hmc_sha256: opt_str(obj, "sealed_hmc_sha256")?,
        safeguard_halt_reason: opt_str(obj, "safeguard_halt_reason")?,
        completion_bps,
    };
    snapshot.validate()?;
    Ok(snapshot)
}

#[cfg(test)]
mod tests;
