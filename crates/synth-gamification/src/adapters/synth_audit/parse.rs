// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Fail-closed, integer-only JSON parsers for `synth-audit` reports.

use serde_json::Value;

use crate::types::{checked_div_round_bankers_u128, GamError};

use super::{SynthAuditSource, SynthAuditTelemetry, WEBIZEN_TELEMETRY_SCHEMA};

const QBDL_FLAG_PAGE_ALIGN_4096: u64 = 0x0001;
const SOFTWARE_ADAPTERS: &[&str] = &["swiftshader", "llvmpipe", "softpipe", "subzero"];
const JS_EVAL_TOKENS: &[&str] = &["js_eval", "js-eval", "js eval", "javascript eval"];
const EGRESS_TOKENS: &[&str] = &["external_egress", "external-egress", "zero_egress", "zero-egress"];

fn parse_json_object(raw: &str) -> Result<Value, GamError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(GamError::Serialization("empty JSON telemetry payload".into()));
    }
    let val: Value =
        serde_json::from_str(trimmed).map_err(|e| GamError::Serialization(e.to_string()))?;
    if !val.is_object() {
        return Err(GamError::Serialization("expected JSON object payload".into()));
    }
    Ok(val)
}

fn contains_any_ci(haystack: &str, needles: &[&str]) -> bool {
    let lower = haystack.to_ascii_lowercase();
    needles.iter().any(|tok| lower.contains(tok))
}

fn opt_array<'a>(val: &'a Value, key: &str) -> Result<&'a [Value], GamError> {
    match val.get(key) {
        None | Some(Value::Null) => Ok(&[]),
        Some(Value::Array(items)) => Ok(items.as_slice()),
        Some(_) => Err(GamError::Serialization(format!("'{key}' must be array"))),
    }
}

fn opt_u64(v: &Value, k: &str) -> Result<Option<u64>, GamError> {
    v.get(k)
        .filter(|x| !x.is_null())
        .map(|x| {
            x.as_u64()
                .ok_or_else(|| GamError::Serialization(format!("'{k}' must be u64")))
        })
        .transpose()
}

fn opt_u32(v: &Value, k: &str) -> Result<Option<u32>, GamError> {
    opt_u64(v, k)?
        .map(|n| u32::try_from(n).map_err(|_| GamError::Invariant(format!("'{k}' overflows u32"))))
        .transpose()
}

fn opt_bool(v: &Value, k: &str) -> Result<Option<bool>, GamError> {
    v.get(k)
        .filter(|x| !x.is_null())
        .map(|x| {
            x.as_bool()
                .ok_or_else(|| GamError::Serialization(format!("'{k}' must be bool")))
        })
        .transpose()
}

fn extract_steps_from_violations(violations: &[Value]) -> Option<u32> {
    violations.iter().filter_map(Value::as_str).find_map(|s| {
        s.strip_prefix("invalid_HOLO_raymarch_steps:")
            .and_then(|r| r.trim().parse::<u32>().ok())
    })
}

fn any_str_contains(items: &[Value], needle: &str) -> bool {
    items
        .iter()
        .any(|v| v.as_str().is_some_and(|s| s.contains(needle)))
}

fn any_str_contains_ci(items: &[Value], needle: &str) -> bool {
    let lower_needle = needle.to_ascii_lowercase();
    items.iter().any(|v| {
        v.as_str()
            .is_some_and(|s| s.to_ascii_lowercase().contains(&lower_needle))
    })
}

fn resolve_crc32c_valid(
    val: &Value,
    violations: &[Value],
    embedded: &[Value],
) -> Result<Option<bool>, GamError> {
    let explicit = opt_bool(val, "crc32c_valid")?;
    let crc_err = any_str_contains_ci(violations, "crc32c")
        || any_str_contains_ci(embedded, "crc32c");
    Ok(match (explicit, crc_err) {
        (Some(false), _) | (_, true) => Some(false),
        (Some(true), false) => Some(true),
        (None, false) => None,
    })
}

/// Pure-integer decimal parser scaling a non-negative JSON number by `10^scale_pow10`.
/// Uses round-half-to-even (`ceil = false`) or fail-closed ceiling (`ceil = true`).
fn parse_json_decimal_scaled_u64_mode(
    val: &Value,
    scale_pow10: u32,
    ceil: bool,
) -> Result<u64, GamError> {
    let s = val
        .as_number()
        .ok_or_else(|| GamError::Serialization("expected JSON number".into()))?
        .to_string();
    if s.starts_with('-') {
        return Err(GamError::Invariant(format!("negative telemetry number: {s}")));
    }
    let s = s.strip_prefix('+').unwrap_or(&s);
    let (mantissa, exp) = match s.find(['e', 'E']) {
        Some(i) => {
            let e: i64 = s[i + 1..]
                .parse()
                .map_err(|_| GamError::Serialization(format!("bad exponent: {s}")))?;
            if !(-32..=32).contains(&e) {
                return Err(GamError::Invariant(format!("exponent out of range: {s}")));
            }
            (&s[..i], e)
        }
        None => (s, 0i64),
    };
    let (int_part, frac_part) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if !int_part.bytes().all(|b| b.is_ascii_digit())
        || !frac_part.bytes().all(|b| b.is_ascii_digit())
        || (int_part.is_empty() && frac_part.is_empty())
    {
        return Err(GamError::Serialization(format!("malformed decimal: {s}")));
    }
    let mut sig = format!("{int_part}{frac_part}")
        .trim_start_matches('0')
        .to_string();
    if sig.is_empty() {
        return Ok(0);
    }
    let mut net_exp = exp + i64::from(scale_pow10) - frac_part.len() as i64;
    while sig.ends_with('0') && net_exp < 0 {
        sig.pop();
        net_exp += 1;
    }
    let scaled: u128 = if net_exp >= 0 {
        let zeros = usize::try_from(net_exp)
            .map_err(|_| GamError::Invariant(format!("overflow: {s}")))?;
        if sig.len() + zeros > 38 {
            return Err(GamError::Invariant(format!("overflow: {s}")));
        }
        let base = sig
            .parse::<u128>()
            .map_err(|_| GamError::Invariant(format!("overflow: {s}")))?;
        base.checked_mul(10u128.pow(zeros as u32))
            .ok_or_else(|| GamError::Invariant(format!("overflow: {s}")))?
    } else {
        let shift = (-net_exp) as u32;
        if shift > 38 {
            return Ok(u64::from(ceil));
        }
        let num = sig
            .parse::<u128>()
            .map_err(|_| GamError::Invariant(format!("precision overflow: {s}")))?;
        let den = 10u128.pow(shift);
        if ceil {
            let (q, r) = (num / den, num % den);
            q.checked_add(u128::from(r != 0))
                .ok_or_else(|| GamError::Invariant(format!("overflow: {s}")))?
        } else {
            checked_div_round_bankers_u128(num, den)?
        }
    };
    u64::try_from(scaled).map_err(|_| GamError::Invariant(format!("u64 overflow: {s}")))
}

#[cfg(test)]
pub(super) fn parse_json_decimal_scaled_u64(
    val: &Value,
    scale_pow10: u32,
) -> Result<u64, GamError> {
    parse_json_decimal_scaled_u64_mode(val, scale_pow10, false)
}

fn parse_opt_non_render_ratio_bps(val: &Value) -> Result<Option<u64>, GamError> {
    let from_bps = opt_u64(val, "non_render_ratio_bps")?;
    let from_ratio = val
        .get("non_render_ratio")
        .filter(|v| !v.is_null())
        .map(|v| parse_json_decimal_scaled_u64_mode(v, 4, true))
        .transpose()?;
    Ok(match (from_bps, from_ratio) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    })
}

fn parse_ten_d_value(
    val: &Value,
    source: SynthAuditSource,
) -> Result<SynthAuditTelemetry, GamError> {
    let raw_holo = opt_bool(val, "has_holo_0x0306")?
        .or(opt_bool(val, "holo_v2_present")?)
        .ok_or_else(|| GamError::MissingMandatoryMetric("has_holo_0x0306".into()))?;
    let violations = opt_array(val, "violations")?;
    let embedded = opt_array(val, "embedded_violations")?;
    let hygiene = opt_array(val, "hygiene_findings")?;
    let uncooked = opt_array(val, "uncooked_rasters")?;
    let missing_holo = any_str_contains(violations, "missing_HOLO_0x0306")
        || any_str_contains(embedded, "missing_HOLO_0x0306");
    let zeroed_md = opt_bool(val, "zeroed_metric_descriptor")?.unwrap_or(false)
        || any_str_contains(violations, "zeroed_metric_descriptor")
        || any_str_contains(embedded, "zeroed_metric_descriptor");
    let report_valid = opt_bool(val, "valid")?;
    let crc32c_valid = resolve_crc32c_valid(val, violations, embedded)?;
    let non_render_ratio_bps = parse_opt_non_render_ratio_bps(val)?;
    let aref = opt_u64(val, "aref_records")?.unwrap_or(0);
    let inst = opt_u64(val, "inst_records")?.unwrap_or(0);
    let js_eval = opt_bool(val, "js_eval_detected")?.unwrap_or(false)
        || opt_u64(val, "js_eval_calls")?.unwrap_or(0) > 0
        || violations
            .iter()
            .chain(embedded.iter())
            .any(|v| v.as_str().is_some_and(|s| contains_any_ci(s, JS_EVAL_TOKENS)))
        || hygiene.iter().any(|v| contains_any_ci(&v.to_string(), JS_EVAL_TOKENS));
    Ok(SynthAuditTelemetry {
        source: Some(source),
        report_valid,
        crc32c_valid,
        holo_v2_present: raw_holo && !missing_holo,
        holo_v2_checked: true,
        zeroed_metric_descriptor: zeroed_md,
        non_render_ratio_bps,
        container_violations: violations.len() as u64,
        embedded_violations: embedded.len() as u64,
        hygiene_findings: hygiene.len() as u64,
        uncooked_rasters: uncooked.len() as u64,
        raymarch_max_steps: opt_u32(val, "holo_raymarch_steps")?
            .or(opt_u32(val, "raymarch_max_steps")?)
            .or_else(|| extract_steps_from_violations(violations)),
        vram_peak_bytes: opt_u64(val, "vram_peak_bytes")?,
        js_eval_detected: js_eval,
        aref_dedup_instances: opt_u64(val, "aref_dedup_instances")?
            .unwrap_or(if aref > 0 && inst > 0 { inst } else { aref }),
        ring_budget_utilization_bps: opt_u64(val, "ring_budget_utilization_bps")?,
        sentinel_peak_bytes: opt_u64(val, "sentinel_peak_bytes")?,
        ..Default::default()
    })
}

/// Parse a `synth-audit` `ten_d` (`Container10dReport`) JSON payload.
pub fn parse_ten_d_json(raw: &str) -> Result<SynthAuditTelemetry, GamError> {
    parse_ten_d_value(&parse_json_object(raw)?, SynthAuditSource::TenD)
}

/// Parse a `synth-audit` `preflight` JSON payload (`.10d`, `.hmc`/QBDL, or hygiene).
pub fn parse_preflight_json(raw: &str) -> Result<SynthAuditTelemetry, GamError> {
    let val = parse_json_object(raw)?;
    if val.get("has_holo_0x0306").is_some() || val.get("holo_v2_present").is_some() {
        return parse_ten_d_value(&val, SynthAuditSource::Preflight);
    }
    let violations = opt_array(&val, "violations")?;
    let embedded = opt_array(&val, "embedded_violations")?;
    let hygiene = opt_array(&val, "hygiene_findings")?;
    let uncooked = opt_array(&val, "uncooked_rasters")?;
    let format = val.get("format").and_then(Value::as_str);
    let qbdl_page_aligned = match opt_bool(&val, "qbdl_page_aligned")?
        .or(opt_bool(&val, "page_aligned_4096")?)
    {
        Some(v) => Some(v),
        None if format == Some("QBDL") => {
            let align_err = any_str_contains(violations, "alignment");
            Some((opt_u64(&val, "flags")?.unwrap_or(0) & QBDL_FLAG_PAGE_ALIGN_4096) != 0 && !align_err)
        }
        None if format == Some("ZIP_HMC") => Some(false),
        None => None,
    };
    let report_valid = opt_bool(&val, "valid")?;
    let crc32c_valid = resolve_crc32c_valid(&val, violations, embedded)?;
    let zero_egress_passed = opt_bool(&val, "zero_egress_passed")?;
    if qbdl_page_aligned.is_none()
        && zero_egress_passed.is_none()
        && val.get("hygiene_findings").is_none()
        && val.get("valid").is_none()
        && val.get("crc32c_valid").is_none()
        && val.get("violations").is_none()
        && val.get("embedded_violations").is_none()
        && val.get("uncooked_rasters").is_none()
    {
        return Err(GamError::Serialization("unrecognized preflight JSON payload shape".into()));
    }
    let missing_holo = any_str_contains(violations, "missing_HOLO_0x0306")
        || any_str_contains(embedded, "missing_HOLO_0x0306");
    let zeroed_md = opt_bool(&val, "zeroed_metric_descriptor")?.unwrap_or(false)
        || any_str_contains(violations, "zeroed_metric_descriptor")
        || any_str_contains(embedded, "zeroed_metric_descriptor");
    let non_render_ratio_bps = parse_opt_non_render_ratio_bps(&val)?;
    let js_eval = opt_bool(&val, "js_eval_detected")?.unwrap_or(false)
        || opt_u64(&val, "js_eval_calls")?.unwrap_or(0) > 0
        || violations
            .iter()
            .chain(embedded.iter())
            .any(|v| v.as_str().is_some_and(|s| contains_any_ci(s, JS_EVAL_TOKENS)))
        || hygiene.iter().any(|v| contains_any_ci(&v.to_string(), JS_EVAL_TOKENS));
    Ok(SynthAuditTelemetry {
        source: Some(SynthAuditSource::Preflight),
        report_valid,
        crc32c_valid,
        holo_v2_checked: missing_holo,
        zeroed_metric_descriptor: zeroed_md,
        non_render_ratio_bps,
        container_violations: violations.len() as u64,
        embedded_violations: embedded.len() as u64,
        hygiene_findings: hygiene.len() as u64,
        uncooked_rasters: uncooked.len() as u64,
        raymarch_max_steps: opt_u32(&val, "raymarch_max_steps")?,
        vram_peak_bytes: opt_u64(&val, "vram_peak_bytes")?,
        qbdl_page_aligned,
        zero_egress_passed,
        js_eval_detected: js_eval,
        aref_dedup_instances: opt_u64(&val, "aref_dedup_instances")?.unwrap_or(0),
        sentinel_peak_bytes: opt_u64(&val, "sentinel_peak_bytes")?,
        ..Default::default()
    })
}

/// Parse a `synth-audit` 4-stage `conform` (`ConformanceReport`) JSON payload.
pub fn parse_conform_json(raw: &str) -> Result<SynthAuditTelemetry, GamError> {
    let val = parse_json_object(raw)?;
    let conforms =
        opt_bool(&val, "conforms")?.ok_or_else(|| GamError::MissingMandatoryMetric("conforms".into()))?;
    let shex = val
        .get("shex")
        .filter(|v| v.is_object())
        .ok_or_else(|| GamError::MissingMandatoryMetric("shex".into()))?;
    let shacl = val
        .get("shacl")
        .filter(|v| v.is_object())
        .ok_or_else(|| GamError::MissingMandatoryMetric("shacl".into()))?;
    let defects = val
        .get("forensic_defects")
        .and_then(Value::as_array)
        .ok_or_else(|| GamError::MissingMandatoryMetric("forensic_defects".into()))?;

    let shex_forbidden = opt_array(shex, "forbidden_iris")?;
    let shex_diag = opt_array(shex, "diagnostics")?;
    let shacl_list = opt_array(shacl, "violations")?;
    let shex_v = (shex_forbidden.len() + shex_diag.len()) as u64;
    let shex_violations = shex_v.max(u64::from(!opt_bool(shex, "conforms")?.unwrap_or(false)));
    let mut shacl_violations =
        (shacl_list.len() as u64).max(u64::from(!opt_bool(shacl, "conforms")?.unwrap_or(false)));
    let n3_violations = defects.len() as u64;
    if !conforms && shex_violations == 0 && shacl_violations == 0 && n3_violations == 0 {
        shacl_violations = 1;
    }
    let missing_holo = defects
        .iter()
        .any(|d| d.get("code").and_then(Value::as_str) == Some("non-holographic-10d"));
    let all_text = serde_json::json!({
        "d": defects, "sd": shex_diag, "sv": shacl_list,
    })
    .to_string();
    let js_eval = opt_bool(&val, "js_eval_detected")?.unwrap_or(false)
        || opt_u64(&val, "js_eval_calls")?.unwrap_or(0) > 0
        || contains_any_ci(&all_text, JS_EVAL_TOKENS);
    let zero_egress_passed = opt_bool(&val, "zero_egress_passed")?
        .or_else(|| contains_any_ci(&all_text, EGRESS_TOKENS).then_some(false));
    Ok(SynthAuditTelemetry {
        source: Some(SynthAuditSource::Conform),
        holo_v2_checked: missing_holo,
        raymarch_max_steps: opt_u32(&val, "raymarch_max_steps")?,
        vram_peak_bytes: opt_u64(&val, "vram_peak_bytes")?,
        zero_egress_passed,
        js_eval_detected: js_eval,
        shacl_violations,
        shex_violations,
        n3_violations,
        ..Default::default()
    })
}

/// Parse a `webizen.audit-telemetry/v1` JSON payload using pure integer math.
pub fn parse_webizen_telemetry_json(raw: &str) -> Result<SynthAuditTelemetry, GamError> {
    let val = parse_json_object(raw)?;
    let schema = val
        .get("schema")
        .and_then(Value::as_str)
        .ok_or_else(|| GamError::MissingMandatoryMetric("schema".into()))?;
    if schema != WEBIZEN_TELEMETRY_SCHEMA {
        return Err(GamError::Invariant(format!(
            "unsupported telemetry schema '{schema}' (expected '{WEBIZEN_TELEMETRY_SCHEMA}')"
        )));
    }
    let gpu = val.get("gpu").ok_or_else(|| GamError::MissingMandatoryMetric("gpu".into()))?;
    let frames = val.get("frames").ok_or_else(|| GamError::MissingMandatoryMetric("frames".into()))?;
    let scene = val.get("scene").ok_or_else(|| GamError::MissingMandatoryMetric("scene".into()))?;
    let adapter = gpu.get("adapter_name").and_then(Value::as_str).unwrap_or("");
    let sw_fallback = opt_bool(gpu, "is_software_fallback")?.unwrap_or(false)
        || contains_any_ci(adapter, SOFTWARE_ADAPTERS);
    let frame_time_p95_us = if opt_u64(frames, "sample_count")?.unwrap_or(0) > 0 {
        match frames.get("p95_ms") {
            Some(v) if !v.is_null() => Some(parse_json_decimal_scaled_u64_mode(v, 3, false)?),
            _ => None,
        }
    } else {
        None
    };
    let cpu_fallback = opt_bool(scene, "cpu_skinning_fallback")?.unwrap_or(false)
        || opt_u64(scene, "cpu_uploaded_vertices")?.unwrap_or(0) > 0;
    let extra = val.get("extra").unwrap_or(&Value::Null);
    let js_eval = opt_bool(extra, "js_eval_detected")?.unwrap_or(false)
        || opt_bool(&val, "js_eval_detected")?.unwrap_or(false)
        || opt_u64(extra, "js_eval_calls")?.unwrap_or(0) > 0;
    let ext_ok = opt_u64(extra, "external_requests")?.map(|c| c == 0);
    let zero_egress_passed = match (opt_bool(extra, "zero_egress_passed")?, ext_ok) {
        (Some(a), Some(b)) => Some(a && b),
        (a, b) => a.or(b),
    };
    Ok(SynthAuditTelemetry {
        source: Some(SynthAuditSource::WebizenTelemetry),
        raymarch_max_steps: opt_u32(extra, "raymarch_max_steps")?,
        frame_time_p95_us,
        vram_peak_bytes: opt_u64(extra, "vram_peak_bytes")?,
        zero_egress_passed,
        js_eval_detected: js_eval,
        software_rasterizer_fallback: sw_fallback,
        cpu_skinning_fallback: cpu_fallback,
        ring_budget_utilization_bps: opt_u64(extra, "ring_budget_utilization_bps")?,
        sentinel_peak_bytes: opt_u64(extra, "sentinel_peak_bytes")?,
        ..Default::default()
    })
}
