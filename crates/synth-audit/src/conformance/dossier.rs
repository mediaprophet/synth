// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! 193-row production dossier (`ecopunk-model-claims-v2`) and source-traced
//! asset plan conformance verification.

use std::collections::{BTreeSet, HashSet};
use std::path::{Component, Path};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::browser::visual::sha256_file;
use crate::conformance::graph::{AuditFact, AuditGraphSession};
use crate::rdf::slugify;

pub const EXPECTED_SCHEMA_VERSION: &str = "ecopunk-model-claims-v2";
pub const EXPECTED_CATALOGUE_VERSION: &str = "2026-10-24.2";
pub const MIN_CATALOGUE_ROWS: usize = 193;
pub const REQUIRED_ROW_PREFIXES: &[&str] = &[
    "ID", "KN", "SRC", "GEO", "MAT", "RIG", "MOV", "PHY", "BHV", "QA", "PKG",
];

const REQUIRED_PLAN_PREFIXES: &[&str] = &["00-", "01-", "02-", "03-", "04-", "05-", "06-"];
const ALLOWED_PLAN_EXTS: &[&str] = &["md", "yaml", "yml", "json"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DossierReport {
    pub path: String,
    pub schema_version: String,
    pub catalogue_version: String,
    pub catalogue_sha256: String,
    pub total_rows: usize,
    pub present_prefixes: Vec<String>,
    pub missing_prefixes: Vec<String>,
    pub stale_artifacts: Vec<String>,
    pub missing_rev_imaging_links: Vec<String>,
    pub unverified_human_approvals: Vec<String>,
    pub asset_plans_missing: Vec<String>,
    pub valid: bool,
    pub violations: Vec<String>,
}

fn is_lower_hex_sha256(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_safe_rel_path(rel: &str) -> bool {
    if rel.is_empty() {
        return false;
    }
    let p = Path::new(rel);
    if p.is_absolute() {
        return false;
    }
    p.components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

fn str_has_imaging_receipt(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    lower.contains("diagnostic-imaging-receipt")
        || (lower.contains("imaging") && lower.contains("receipt"))
}

fn value_has_imaging_receipt(entry: &Value) -> bool {
    match entry {
        Value::String(s) => str_has_imaging_receipt(s),
        Value::Object(map) => ["id", "path", "ref", "location", "kind", "name"]
            .iter()
            .filter_map(|k| map.get(*k).and_then(Value::as_str))
            .any(str_has_imaging_receipt),
        _ => false,
    }
}

fn check_artifact_freshness(
    deliverable_id: &str,
    rel_path: &str,
    expected_sha: &str,
    base_dir: &Path,
    stale_artifacts: &mut Vec<String>,
    violations: &mut Vec<String>,
) {
    if !is_safe_rel_path(rel_path) {
        let msg = format!("{deliverable_id}:{rel_path} (unsafe artifact path)");
        violations.push(format!("unsafe artifact_ref path: {msg}"));
        stale_artifacts.push(msg);
        return;
    }
    let full_path = base_dir.join(rel_path);
    if !full_path.is_file() {
        return;
    }
    let expected_lower = expected_sha.trim().to_ascii_lowercase();
    match sha256_file(&full_path) {
        Ok(actual) => {
            if actual != expected_lower {
                let msg = format!(
                    "{deliverable_id}:{rel_path} (expected {expected_lower}, actual {actual})"
                );
                violations.push(format!("stale artifact digest: {msg}"));
                stale_artifacts.push(msg);
            }
        }
        Err(err) => {
            let msg = format!("{deliverable_id}:{rel_path} (unreadable: {err})");
            violations.push(format!("artifact digest check failed: {msg}"));
            stale_artifacts.push(msg);
        }
    }
}

/// Read and inspect a `ecopunk-model-claims-v2` dossier JSON file on disk.
pub fn inspect_dossier_file(path: &Path) -> Result<DossierReport> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read dossier file {}", path.display()))?;
    let value: Value = serde_json::from_str(&raw)
        .with_context(|| format!("failed to parse dossier JSON {}", path.display()))?;
    Ok(inspect_dossier_json(
        &value,
        &path.display().to_string(),
        path.parent(),
    ))
}

/// Validate a parsed `ecopunk-model-claims-v2` dossier JSON document.
pub fn inspect_dossier_json(
    value: &Value,
    label: &str,
    base_dir: Option<&Path>,
) -> DossierReport {
    let mut violations = Vec::new();
    let mut stale_artifacts = Vec::new();
    let mut missing_rev_imaging_links = Vec::new();
    let mut unverified_human_approvals = Vec::new();

    let schema_version = value
        .get("schema_version")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if schema_version != EXPECTED_SCHEMA_VERSION {
        violations.push(format!(
            "schema_version mismatch: expected '{EXPECTED_SCHEMA_VERSION}', got '{schema_version}'"
        ));
    }

    let catalogue = value.get("catalogue").and_then(Value::as_object);
    let catalogue_version = catalogue
        .and_then(|c| c.get("version"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if catalogue_version != EXPECTED_CATALOGUE_VERSION {
        violations.push(format!(
            "catalogue.version mismatch: expected '{EXPECTED_CATALOGUE_VERSION}', got '{catalogue_version}'"
        ));
    }

    let catalogue_sha256 = catalogue
        .and_then(|c| c.get("sha256"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if !is_lower_hex_sha256(&catalogue_sha256) {
        violations.push(format!(
            "catalogue.sha256 must be a non-empty 64-character lowercase hex digest, got '{catalogue_sha256}'"
        ));
    }

    let mut present_set = BTreeSet::new();
    let mut seen_ids = HashSet::new();
    let mut total_rows = 0usize;

    match value.get("claims").and_then(Value::as_array) {
        None => {
            violations.push("missing or non-array 'claims' field".to_string());
        }
        Some(claims) => {
            total_rows = claims.len();
            if total_rows < MIN_CATALOGUE_ROWS {
                violations.push(format!(
                    "claims row count {total_rows} is below minimum {MIN_CATALOGUE_ROWS}"
                ));
            }

            for (idx, claim) in claims.iter().enumerate() {
                let deliverable_id = claim
                    .get("deliverable_id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                if deliverable_id.is_empty() {
                    violations.push(format!("claim[{idx}] missing non-empty deliverable_id"));
                    continue;
                }
                if !seen_ids.insert(deliverable_id.to_string()) {
                    violations.push(format!("duplicate deliverable_id '{deliverable_id}'"));
                }
                if let Some(prefix) = deliverable_id.split('-').next() {
                    if !prefix.is_empty() {
                        present_set.insert(prefix.to_string());
                    }
                }

                let Some(assessment) = claim.get("assessment").and_then(Value::as_object) else {
                    continue;
                };

                if let Some(dir) = base_dir {
                    let sibling_sha = assessment
                        .get("sha256")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    if let Some(refs) = assessment.get("artifact_refs").and_then(Value::as_array) {
                        for entry in refs {
                            match entry {
                                Value::Object(obj) => {
                                    let rel = obj
                                        .get("path")
                                        .and_then(Value::as_str)
                                        .map(str::trim)
                                        .unwrap_or("");
                                    let sha = obj
                                        .get("sha256")
                                        .and_then(Value::as_str)
                                        .map(str::trim)
                                        .filter(|s| !s.is_empty())
                                        .or(sibling_sha);
                                    if !rel.is_empty() {
                                        if let Some(expected_sha) = sha {
                                            check_artifact_freshness(
                                                deliverable_id,
                                                rel,
                                                expected_sha,
                                                dir,
                                                &mut stale_artifacts,
                                                &mut violations,
                                            );
                                        }
                                    }
                                }
                                Value::String(rel_raw) => {
                                    let rel = rel_raw.trim();
                                    if !rel.is_empty() {
                                        if let Some(expected_sha) = sibling_sha {
                                            check_artifact_freshness(
                                                deliverable_id,
                                                rel,
                                                expected_sha,
                                                dir,
                                                &mut stale_artifacts,
                                                &mut violations,
                                            );
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }

                if deliverable_id.starts_with("REV-") || deliverable_id.starts_with("QA-") {
                    let status = assessment
                        .get("claim_status")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_ascii_lowercase();

                    if matches!(status.as_str(), "passed" | "complete" | "approved" | "accepted") {
                        let has_imaging = assessment
                            .get("evidence_refs")
                            .and_then(Value::as_array)
                            .map(|refs| refs.iter().any(value_has_imaging_receipt))
                            .unwrap_or(false);
                        if !has_imaging {
                            missing_rev_imaging_links.push(deliverable_id.to_string());
                            violations.push(format!(
                                "{deliverable_id} has claim_status '{status}' without diagnostic imaging receipt in evidence_refs"
                            ));
                        }
                    }

                    if matches!(status.as_str(), "approved" | "human_approved" | "accepted") {
                        let verified = assessment
                            .get("qecp_signature_verified")
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        if !verified {
                            unverified_human_approvals.push(deliverable_id.to_string());
                            violations.push(format!(
                                "{deliverable_id} asserts claim_status '{status}' without qecp_signature_verified: true"
                            ));
                        }
                    }
                }
            }
        }
    }

    let missing_prefixes: Vec<String> = REQUIRED_ROW_PREFIXES
        .iter()
        .filter(|&&req| !present_set.contains(req))
        .map(|&req| req.to_string())
        .collect();
    for prefix in &missing_prefixes {
        violations.push(format!("missing required deliverable row prefix '{prefix}'"));
    }

    let present_prefixes: Vec<String> = present_set.into_iter().collect();
    let valid = violations.is_empty();

    DossierReport {
        path: label.to_string(),
        schema_version,
        catalogue_version,
        catalogue_sha256,
        total_rows,
        present_prefixes,
        missing_prefixes,
        stale_artifacts,
        missing_rev_imaging_links,
        unverified_human_approvals,
        asset_plans_missing: Vec::new(),
        valid,
        violations,
    }
}

/// Check that `plans_dir` contains non-empty `.md`, `.yaml`, `.yml`, or `.json`
/// files for every required plan prefix (`00-` through `06-`). Returns the
/// missing plan prefixes (empty when complete).
pub fn inspect_asset_plans_dir(plans_dir: &Path) -> Result<Vec<String>> {
    if !plans_dir.is_dir() {
        bail!("asset plans directory does not exist: {}", plans_dir.display());
    }
    let mut found = HashSet::new();
    let entries = std::fs::read_dir(plans_dir)
        .with_context(|| format!("failed to read asset plans directory {}", plans_dir.display()))?;
    for entry_res in entries {
        let entry = entry_res
            .with_context(|| format!("failed to iterate {}", plans_dir.display()))?;
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.is_file() || meta.len() == 0 {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !ALLOWED_PLAN_EXTS.contains(&ext.as_str()) {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        for &prefix in REQUIRED_PLAN_PREFIXES {
            if name.starts_with(prefix) {
                found.insert(prefix);
            }
        }
    }

    Ok(REQUIRED_PLAN_PREFIXES
        .iter()
        .filter(|&&prefix| !found.contains(prefix))
        .map(|&prefix| prefix.to_string())
        .collect())
}

/// Verify that declared `poiesis/<slug>` and `eco-intent/<slug>` reuse
/// references resolve on disk when the corresponding root directories are
/// provided. Returns any missing or unsafe references.
pub fn verify_ecosystem_reuse(
    refs: &[String],
    poiesis_root: Option<&Path>,
    eco_intent_root: Option<&Path>,
) -> Vec<String> {
    let mut missing = Vec::new();
    for raw in refs {
        let normalized = raw.trim().replace('\\', "/");
        if let Some(slug) = normalized.strip_prefix("poiesis/") {
            if let Some(root) = poiesis_root {
                if !is_safe_rel_path(slug) || !root.join(slug).exists() {
                    missing.push(raw.clone());
                }
            }
        } else if let Some(slug) = normalized.strip_prefix("eco-intent/") {
            if let Some(root) = eco_intent_root {
                if !is_safe_rel_path(slug) || !root.join(slug).exists() {
                    missing.push(raw.clone());
                }
            }
        }
    }
    missing
}

/// Stage and commit `audit:ProductionDossier` facts for SHACL validation.
pub fn lift_dossier_facts(
    report: &DossierReport,
    session: &mut AuditGraphSession,
) -> Result<String> {
    let id = format!("urn:synth-audit:dossier:{}", slugify(&report.path));
    session
        .stage_all([
            AuditFact::iri(&id, "a", "audit:ProductionDossier"),
            AuditFact::lit(&id, "audit:schemaVersion", &report.schema_version),
            AuditFact::lit(&id, "audit:catalogueVersion", &report.catalogue_version),
            AuditFact::lit(&id, "audit:catalogueSha256", &report.catalogue_sha256),
            AuditFact::int_lit(&id, "audit:totalDossierRows", report.total_rows as i64),
            AuditFact::int_lit(
                &id,
                "audit:staleArtifactCount",
                report.stale_artifacts.len() as i64,
            ),
            AuditFact::int_lit(
                &id,
                "audit:missingRevImagingCount",
                report.missing_rev_imaging_links.len() as i64,
            ),
            AuditFact::int_lit(
                &id,
                "audit:unverifiedHumanApprovalCount",
                report.unverified_human_approvals.len() as i64,
            ),
            AuditFact::int_lit(
                &id,
                "audit:missingPrefixCount",
                report.missing_prefixes.len() as i64,
            ),
            AuditFact::bool_lit(&id, "audit:valid", report.valid),
        ])
        .map_err(anyhow::Error::msg)?;

    for violation in &report.violations {
        session
            .stage(AuditFact::lit(&id, "audit:violation", violation))
            .map_err(anyhow::Error::msg)?;
    }
    session.commit().map_err(anyhow::Error::msg)?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::visual::sha256_hex;
    use serde_json::json;
    use std::path::PathBuf;

    fn test_temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "synth-audit-dossier-test-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    fn valid_sha() -> String {
        "a".repeat(64)
    }

    fn make_synthetic_dossier(rows: usize, prefixes: &[&str]) -> Value {
        let mut claims = Vec::with_capacity(rows);
        for i in 0..rows {
            let prefix = prefixes[i % prefixes.len()];
            claims.push(json!({
                "deliverable_id": format!("{prefix}-{:03}", i + 1),
                "assessment": {
                    "claim_status": "unassessed",
                    "artifact_refs": [],
                    "evidence_refs": []
                },
                "cases": []
            }));
        }
        json!({
            "schema_version": EXPECTED_SCHEMA_VERSION,
            "catalogue": {
                "id": "ecopunk-model-deliverables",
                "version": EXPECTED_CATALOGUE_VERSION,
                "sha256": valid_sha()
            },
            "claims": claims
        })
    }

    #[test]
    fn real_claims_template_parses_honestly() {
        let template_path = Path::new(
            r"C:\github\ecopunk\docs\planning\tech\assets\model-production-template\claims.template.json",
        );
        if !template_path.is_file() {
            return;
        }
        let report = inspect_dossier_file(template_path).expect("parse real claims.template.json");
        assert_eq!(report.schema_version, EXPECTED_SCHEMA_VERSION);
        assert_eq!(report.catalogue_version, EXPECTED_CATALOGUE_VERSION);
        assert!(is_lower_hex_sha256(&report.catalogue_sha256));
        assert!(
            report.total_rows >= MIN_CATALOGUE_ROWS,
            "expected >= {MIN_CATALOGUE_ROWS} rows, got {}",
            report.total_rows
        );
        // The real template contains 193 rows across 21 prefixes:
        // AUD, BHV, ENV, FAUNA, FILM, FLORA, GAME, GEO, HUM, ID, KN, MADE, MAT,
        // MICRO, MOV, PHY, PKG, QA, RIG, SRC, TOON.
        assert!(
            report.missing_prefixes.is_empty(),
            "unexpected missing prefixes in real claims.template.json: {:?}",
            report.missing_prefixes
        );
        assert!(report.valid, "unexpected violations: {:?}", report.violations);
        assert!(report.stale_artifacts.is_empty());
        assert!(report.missing_rev_imaging_links.is_empty());
        assert!(report.unverified_human_approvals.is_empty());
    }

    #[test]
    fn rejects_deleted_rows_below_minimum() {
        let doc = make_synthetic_dossier(MIN_CATALOGUE_ROWS - 1, REQUIRED_ROW_PREFIXES);
        let report = inspect_dossier_json(&doc, "deleted-rows.json", None);
        assert!(!report.valid);
        assert_eq!(report.total_rows, MIN_CATALOGUE_ROWS - 1);
        assert!(report
            .violations
            .iter()
            .any(|v| v.contains("below minimum 193")));
    }

    #[test]
    fn rejects_missing_required_prefix() {
        let subset: Vec<&str> = REQUIRED_ROW_PREFIXES
            .iter()
            .copied()
            .filter(|&p| p != "PKG")
            .collect();
        let doc = make_synthetic_dossier(MIN_CATALOGUE_ROWS, &subset);
        let report = inspect_dossier_json(&doc, "missing-prefix.json", None);
        assert!(!report.valid);
        assert_eq!(report.missing_prefixes, vec!["PKG".to_string()]);
    }

    #[test]
    fn rejects_stale_artifact_sha256_on_disk() {
        let dir = test_temp_dir("stale");
        let artifact = dir.join("mesh.10d");
        std::fs::write(&artifact, b"actual-bytes-v2").expect("write artifact");
        let stale_sha = sha256_hex(b"old-bytes-v1");

        let mut doc = make_synthetic_dossier(MIN_CATALOGUE_ROWS, REQUIRED_ROW_PREFIXES);
        doc["claims"][0]["assessment"]["artifact_refs"] = json!([
            { "path": "mesh.10d", "sha256": stale_sha }
        ]);
        let report = inspect_dossier_json(&doc, "stale.json", Some(&dir));
        let _ = std::fs::remove_dir_all(&dir);

        assert!(!report.valid);
        assert_eq!(report.stale_artifacts.len(), 1);
        assert!(report.stale_artifacts[0].contains("mesh.10d"));
    }

    #[test]
    fn rejects_rev_passed_without_imaging_receipt() {
        let mut doc = make_synthetic_dossier(MIN_CATALOGUE_ROWS, REQUIRED_ROW_PREFIXES);
        doc["claims"][9] = json!({
            "deliverable_id": "REV-01",
            "assessment": {
                "claim_status": "passed",
                "artifact_refs": [],
                "evidence_refs": ["logs/build-ok.txt"]
            },
            "cases": []
        });
        let report = inspect_dossier_json(&doc, "rev-no-imaging.json", None);
        assert!(!report.valid);
        assert_eq!(report.missing_rev_imaging_links, vec!["REV-01".to_string()]);
    }

    #[test]
    fn rejects_rev_approved_without_qecp_signature() {
        let mut doc = make_synthetic_dossier(MIN_CATALOGUE_ROWS, REQUIRED_ROW_PREFIXES);
        doc["claims"][9] = json!({
            "deliverable_id": "REV-02",
            "assessment": {
                "claim_status": "approved",
                "artifact_refs": [],
                "evidence_refs": ["receipts/diagnostic-imaging-receipt.json"],
                "qecp_signature_verified": false
            },
            "cases": []
        });
        let report = inspect_dossier_json(&doc, "rev-no-qecp.json", None);
        assert!(!report.valid);
        assert!(report.missing_rev_imaging_links.is_empty());
        assert_eq!(report.unverified_human_approvals, vec!["REV-02".to_string()]);
    }

    #[test]
    fn asset_plans_dir_catches_missing_03_and_05() {
        let dir = test_temp_dir("plans");
        for name in [
            "00-overview.md",
            "01-sources.yaml",
            "02-geometry.yml",
            "04-rig.json",
            "06-package.md",
        ] {
            std::fs::write(dir.join(name), b"content").expect("write plan file");
        }
        // Empty 03- file must be treated as missing.
        std::fs::write(dir.join("03-materials.md"), b"").expect("write empty plan file");

        let missing = inspect_asset_plans_dir(&dir).expect("inspect plans dir");
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(missing, vec!["03-".to_string(), "05-".to_string()]);
    }

    #[test]
    fn lifts_dossier_facts_and_checks_ecosystem_reuse() {
        let dir = test_temp_dir("reuse");
        let poiesis = dir.join("poiesis");
        let eco = dir.join("eco-intent");
        std::fs::create_dir_all(poiesis.join("anvil")).expect("create poiesis slug");
        std::fs::create_dir_all(eco.join("emu")).expect("create eco-intent slug");

        let missing = verify_ecosystem_reuse(
            &[
                "poiesis/anvil".to_string(),
                "poiesis/missing-thing".to_string(),
                "eco-intent/emu".to_string(),
                "eco-intent/missing-taxon".to_string(),
            ],
            Some(&poiesis),
            Some(&eco),
        );
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            missing,
            vec![
                "poiesis/missing-thing".to_string(),
                "eco-intent/missing-taxon".to_string(),
            ]
        );

        let doc = make_synthetic_dossier(MIN_CATALOGUE_ROWS, REQUIRED_ROW_PREFIXES);
        let report = inspect_dossier_json(&doc, "valid.json", None);
        assert!(report.valid);
        let mut session = AuditGraphSession::new();
        let iri = lift_dossier_facts(&report, &mut session).expect("lift dossier facts");
        assert!(iri.starts_with("urn:synth-audit:dossier:"));
        assert!(session
            .committed
            .iter()
            .any(|f| f.predicate == "audit:totalDossierRows" && f.object == "193"));
    }
}
