// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde_json::Value;

use crate::story::ingest_and_audience::IngestedClaimRecord;

use super::qudt_detector::detect_qudt_unit_iri;
use super::types_and_claims::{build_claim_record, is_valid_iri_syntax, normalize_citation_iri};
use super::{
    DEFAULT_SPDX_LICENSE, DEFAULT_TRACK, QUDT_UNIT_HERTZ, QUDT_UNIT_KILOGRAM, QUDT_UNIT_PERCENT,
};

fn extract_json_str(obj: &serde_json::Map<String, Value>, keys: &[&str]) -> Option<String> {
    for &k in keys {
        if let Some(v) = obj.get(k).and_then(Value::as_str) {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn extract_wellfair_record_claim(
    idx_1based: usize,
    rec: &Value,
    vault_owner: Option<&str>,
    vault_persona: Option<&str>,
    vault_license: &str,
    default_cite: &str,
    default_track: &str,
) -> Result<IngestedClaimRecord, String> {
    let obj = rec
        .as_object()
        .ok_or_else(|| "WellFair vault record must be a JSON object".to_string())?;

    let id = extract_json_str(
        obj,
        &["id", "uuid", "record_id", "staging_id", "artifact_id"],
    );
    let title = extract_json_str(
        obj,
        &[
            "statement",
            "summary",
            "title",
            "label",
            "test_name",
            "description",
        ],
    );
    let notes = extract_json_str(
        obj,
        &[
            "notes",
            "dispute_reason",
            "wellbeing_impact",
            "hazards",
            "assistance_needs",
            "location_notes",
        ],
    );

    let owner = extract_json_str(obj, &["owner_did", "custodian_did", "patient_id"])
        .or_else(|| vault_owner.map(ToOwned::to_owned));
    let persona = extract_json_str(obj, &["persona_context", "sensitivity", "privacy_mode"])
        .or_else(|| vault_persona.map(ToOwned::to_owned));
    let epistemic = extract_json_str(obj, &["epistemic_status", "status"]);
    let record_kind = extract_json_str(obj, &["record_type", "kind", "event_type", "category"]);

    let mut summary_parts = Vec::new();
    if let Some(rk) = &record_kind {
        summary_parts.push(format!("type={rk}"));
    }
    if let Some(t) = &title {
        summary_parts.push(t.clone());
    }
    if let Some(n) = &notes {
        summary_parts.push(format!("notes={n}"));
    }
    if let Some(ep) = &epistemic {
        summary_parts.push(format!("epistemic_status={ep}"));
    }
    if let Some(p) = &persona {
        summary_parts.push(format!("custody_context={p}"));
    }
    if let Some(o) = &owner {
        summary_parts.push(format!("owner={o}"));
    }

    let mut explicit_unit = extract_json_str(obj, &["qudt_unit_iri", "unit", "units", "currency"])
        .and_then(|u| detect_qudt_unit_iri(&u));

    for (num_key, fallback_unit) in [
        ("weight", Some(QUDT_UNIT_KILOGRAM)),
        ("efficiency", Some(QUDT_UNIT_PERCENT)),
        ("body_fat", Some(QUDT_UNIT_PERCENT)),
        ("heart_rate", Some(QUDT_UNIT_HERTZ)),
        ("amount", None),
        ("value", None),
        ("sleep_duration", None),
        ("bmi", None),
    ] {
        if let Some(num) = obj.get(num_key).and_then(Value::as_f64) {
            let unit_str = extract_json_str(obj, &["unit", "currency"]).unwrap_or_default();
            if unit_str.is_empty() {
                summary_parts.push(format!("{num_key}={num}"));
            } else {
                summary_parts.push(format!("{num_key}={num} {unit_str}"));
            }
            if explicit_unit.is_none() {
                explicit_unit = fallback_unit.map(ToOwned::to_owned);
            }
        }
    }

    if summary_parts.is_empty() {
        return Err(
            "WellFair record object contained no recognizable narrative or fiduciary fields"
                .to_string(),
        );
    }

    let statement = format!("WellFair Sanctuary Vault: {}", summary_parts.join(" | "));
    let cite = extract_json_str(
        obj,
        &[
            "citation_uri",
            "canonical_library_uri",
            "pdf_attachment_uri",
            "source_uri",
        ],
    )
    .filter(|u| is_valid_iri_syntax(u))
    .unwrap_or_else(|| {
        id.as_deref()
            .filter(|i| is_valid_iri_syntax(i))
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| default_cite.to_string())
    });

    let license = extract_json_str(obj, &["spdx_license", "license"])
        .unwrap_or_else(|| vault_license.to_string());
    let track = extract_json_str(obj, &["track"]).unwrap_or_else(|| default_track.to_string());

    Ok(build_claim_record(
        idx_1based,
        id,
        statement,
        &track,
        &license,
        cite,
        Some(idx_1based),
        None,
        explicit_unit,
        true,
    ))
}

pub(super) fn extract_wellfair_internal(
    bytes: &[u8],
    source_uri: &str,
    default_track: &str,
    default_license: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    let raw = std::str::from_utf8(bytes)
        .map_err(|e| format!("WellFair vault JSON is not valid UTF-8: {e}"))?;
    let val: Value = serde_json::from_str(raw.strip_prefix('\u{FEFF}').unwrap_or(raw))
        .map_err(|e| format!("invalid WellFair vault JSON: {e}"))?;
    let default_cite = normalize_citation_iri(source_uri);

    let (records, vault_owner, vault_persona, vault_license) = match &val {
        Value::Array(arr) => (arr.clone(), None, None, default_license.to_string()),
        Value::Object(obj) => {
            let v_owner = extract_json_str(obj, &["owner_did", "custodian_did"]);
            let v_persona =
                extract_json_str(obj, &["persona_context", "sensitivity", "staging_state"]);
            let v_lic = extract_json_str(obj, &["spdx_license", "license"])
                .unwrap_or_else(|| default_license.to_string());
            let list_opt = [
                "records",
                "entries",
                "envelopes",
                "items",
                "observations",
                "life_events",
                "cases",
                "vault_records",
                "claims",
            ]
            .iter()
            .find_map(|k| obj.get(*k).and_then(Value::as_array).cloned());
            let recs = list_opt.unwrap_or_else(|| vec![val.clone()]);
            (recs, v_owner, v_persona, v_lic)
        }
        _ => {
            return Err(
                "WellFair vault JSON root must be a JSON object or array of records".to_string(),
            )
        }
    };

    if records.is_empty() {
        return Err("WellFair vault JSON contains zero records".to_string());
    }

    let mut claims = Vec::with_capacity(records.len());
    for rec in &records {
        let idx = claims.len() + 1;
        let claim = extract_wellfair_record_claim(
            idx,
            rec,
            vault_owner.as_deref(),
            vault_persona.as_deref(),
            &vault_license,
            &default_cite,
            default_track,
        )?;
        claims.push(claim);
    }
    Ok(claims)
}

/// Read local `WellFair` fiduciary vault JSON records with mandatory
/// `sanctuary_tainted_local_only = true` tagging across every extracted claim.
pub fn extract_claims_from_wellfair_vault_json(
    bytes: &[u8],
    source_uri: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    extract_wellfair_internal(bytes, source_uri, DEFAULT_TRACK, DEFAULT_SPDX_LICENSE)
}
