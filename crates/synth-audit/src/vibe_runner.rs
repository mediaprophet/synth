// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! VibeScript audit runner and JSON / RDF Turtle / `yaml-ld-q42/v2` receipt exporters.

use std::path::Path;

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use vibe::{Budget, Engine, Env, Item};

use crate::browser::StructuredFailure;
use crate::rdf::{slugify, Term, TurtleWriter};
use crate::vibe_host::{
    vibe_to_json, AuditHostConfig, AuditStepRecord, AuditVibeHost, SoftCheckRecord,
};

pub const HUMAN_REVIEW_PENDING: &str = "PENDING_HUMAN_REVIEW";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditReceipt {
    pub schema: String,
    pub name: String,
    pub generated_at: String,
    pub human_review_status: String,
    pub passed: bool,
    pub assertions_passed: usize,
    pub steps: Vec<AuditStepRecord>,
    #[serde(default)]
    pub soft_checks: Vec<SoftCheckRecord>,
    pub result: JsonValue,
    #[serde(default)]
    pub structured_failure: Option<StructuredFailure>,
}

fn now_rfc3339() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".into())
}

/// Parse, check, and execute a JavaScript-free VibeScript audit program.
pub fn run_vibe_audit(source: &str, name: &str, base_dir: &Path) -> Result<AuditReceipt> {
    let base = base_dir.to_path_buf();
    let cfg = AuditHostConfig {
        allowed_roots: vec![base.clone()],
        ..Default::default()
    };
    run_vibe_audit_with_config(source, name, &base, cfg)
}

/// Parse, check, and execute a VibeScript audit program with explicit sandbox/timeout config.
pub fn run_vibe_audit_with_config(
    source: &str,
    name: &str,
    base_dir: &Path,
    config: AuditHostConfig,
) -> Result<AuditReceipt> {
    let program = vibe::load_program(source).map_err(|d| anyhow::anyhow!("VibeScript error: {d:?}"))?;
    let has_statements = program.items.iter().any(|i| matches!(i, Item::Statement(_)));
    let has_main = program
        .items
        .iter()
        .any(|i| matches!(i, Item::Function(f) if f.name == "main"));

    if has_statements && has_main {
        bail!(
            "ambiguous VibeScript program '{name}': contains both top-level statements and fn main(); use either top-level statements or fn main()"
        );
    }

    let mut host = AuditVibeHost::with_config(base_dir, config);
    let mut env = Env::default();

    let eval_res = if has_main {
        vibe::eval_function(&program, "main", vec![], &mut host, &mut env)
    } else {
        let mut engine = Engine::with_program(&mut host, Budget::from_steps(500_000), &program);
        engine.eval_program(&program, &mut env)
    };

    let all_soft_passed = host.soft_checks.iter().all(|c| c.passed);
    let (passed, result, structured_failure) = match eval_res {
        Ok(val) => {
            let mut fail = host.structured_failure.clone();
            if fail.is_none() && !all_soft_passed {
                if let Some(bad) = host.soft_checks.iter().find(|c| !c.passed) {
                    fail = Some(StructuredFailure::new(
                        "soft_check_failed",
                        bad.message.clone().unwrap_or_else(|| bad.label.clone()),
                        None,
                    ));
                }
            }
            (
                host.structured_failure.is_none() && all_soft_passed,
                vibe_to_json(&val),
                fail,
            )
        }
        Err(diag) => {
            let failure = host
                .structured_failure
                .clone()
                .unwrap_or_else(|| StructuredFailure::new("vibescript_error", format!("{diag:?}"), None));
            (false, JsonValue::Null, Some(failure))
        }
    };

    let receipt = AuditReceipt {
        schema: "synth.audit-receipt/v1".into(),
        name: name.into(),
        generated_at: now_rfc3339(),
        human_review_status: HUMAN_REVIEW_PENDING.into(),
        passed,
        assertions_passed: host.assertions_passed,
        steps: host.steps.clone(),
        soft_checks: host.soft_checks.clone(),
        result,
        structured_failure,
    };
    Ok(receipt)
}

/// Run a `.vibe` file from disk.
pub fn run_vibe_audit_file(path: &Path) -> Result<AuditReceipt> {
    let source = std::fs::read_to_string(path)?;
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("audit");
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    run_vibe_audit(&source, name, base_dir)
}

/// Compute deterministic SHA-256 hex digest over the receipt's canonical JSON payload.
pub fn receipt_sha256(receipt: &AuditReceipt) -> String {
    let bytes = serde_json::to_vec(receipt).unwrap_or_default();
    crate::browser::sha256_hex(&bytes)
}

/// Emit canonical step-level RDF/Turtle triples for an `AuditReceipt`.
pub fn receipt_to_turtle(receipt: &AuditReceipt) -> String {
    let mut w = TurtleWriter::new().line_mode();
    let run_iri = format!("audit:srun_{}", slugify(&receipt.name));
    let digest = receipt_sha256(receipt);
    w.triple(&run_iri, "rdf:type", Term::iri("audit:SynthAuditRun"));
    w.triple(&run_iri, "audit:name", Term::lit(&receipt.name));
    w.triple(
        &run_iri,
        "audit:generatedAt",
        Term::typed(&receipt.generated_at, "xsd:dateTime"),
    );
    w.triple(&run_iri, "audit:humanReviewStatus", Term::lit(&receipt.human_review_status));
    w.triple(&run_iri, "audit:passed", Term::bool(receipt.passed));
    w.triple(&run_iri, "audit:assertionsPassed", Term::int(receipt.assertions_passed as i64));
    w.triple(&run_iri, "audit:stepCount", Term::int(receipt.steps.len() as i64));
    w.triple(&run_iri, "audit:receiptSha256", Term::lit(&digest));
    for step in &receipt.steps {
        let step_iri = format!("{run_iri}_step_{}", step.index);
        w.triple(&run_iri, "audit:hasStep", Term::iri(&step_iri));
        w.triple(&step_iri, "rdf:type", Term::iri("audit:AuditStep"));
        w.triple(&step_iri, "audit:stepIndex", Term::int(step.index as i64));
        w.triple(&step_iri, "audit:capability", Term::lit(&step.capability));
        w.triple(&step_iri, "audit:stepPassed", Term::bool(step.passed));
        w.triple(&step_iri, "audit:detailJson", Term::lit(&step.detail.to_string()));
    }
    for (i, sc) in receipt.soft_checks.iter().enumerate() {
        let sc_iri = format!("{run_iri}_soft_{i}");
        w.triple(&run_iri, "audit:hasSoftCheck", Term::iri(&sc_iri));
        w.triple(&sc_iri, "audit:label", Term::lit(&sc.label));
        w.triple(&sc_iri, "audit:passed", Term::bool(sc.passed));
        if let Some(msg) = &sc.message {
            w.triple(&sc_iri, "audit:message", Term::lit(msg));
        }
    }
    if let Some(f) = &receipt.structured_failure {
        let f_iri = format!("{run_iri}_failure");
        w.triple(&run_iri, "audit:hasFailure", Term::iri(&f_iri));
        w.triple(&f_iri, "audit:phase", Term::lit(&format!("{:?}", f.phase)));
        w.triple(&f_iri, "audit:category", Term::lit(&f.category));
        w.triple(&f_iri, "audit:message", Term::lit(&f.message));
        w.triple(&f_iri, "audit:owningHint", Term::lit(&f.owning_hint));
        if let Some(url) = &f.url {
            w.triple(&f_iri, "audit:url", Term::lit(url));
        }
    }
    w.render()
}

#[derive(Serialize)]
struct YamlLdReceipt<'a> {
    #[serde(rename = "@context")]
    context: serde_json::Value,
    #[serde(rename = "@id")]
    id: String,
    #[serde(rename = "@type")]
    kind: &'static str,
    schema: &'static str,
    name: &'a str,
    generated_at: &'a str,
    human_review_status: &'a str,
    passed: bool,
    assertions_passed: usize,
    step_count: usize,
    receipt_sha256: String,
    multiscale_layers: &'static [&'static str],
    steps: &'a [AuditStepRecord],
    soft_checks: &'a [SoftCheckRecord],
    result: &'a JsonValue,
    #[serde(skip_serializing_if = "Option::is_none")]
    structured_failure: &'a Option<StructuredFailure>,
}

/// Emit canonical UTF-8 `yaml-ld-q42/v2` receipt serialized via `serde_yaml`
/// with full step traces, `L0`–`L6` multiscale layers, SHA-256 digest, and
/// un-bypassable `PENDING_HUMAN_REVIEW`.
pub fn receipt_to_yaml_ld_q42(receipt: &AuditReceipt) -> String {
    let doc = YamlLdReceipt {
        context: serde_json::json!({
            "@vocab": "https://ns.civics.au/qualiadb/core#",
            "audit": "https://ns.civics.au/synth-audit/core#"
        }),
        id: format!("urn:synth:audit-receipt:{}", slugify(&receipt.name)),
        kind: "SynthAuditReceipt",
        schema: "yaml-ld-q42/v2",
        name: &receipt.name,
        generated_at: &receipt.generated_at,
        human_review_status: &receipt.human_review_status,
        passed: receipt.passed,
        assertions_passed: receipt.assertions_passed,
        step_count: receipt.steps.len(),
        receipt_sha256: receipt_sha256(receipt),
        multiscale_layers: crate::browser::preflight::formats::MULTISCALE_LAYERS,
        steps: &receipt.steps,
        soft_checks: &receipt.soft_checks,
        result: &receipt.result,
        structured_failure: &receipt.structured_failure,
    };
    let body = serde_yaml::to_string(&doc).unwrap_or_else(|_| "schema: yaml-ld-q42/v2\n".into());
    format!("%YAML 1.2\n---\n{body}")
}

pub fn ensure_passed(receipt: &AuditReceipt) -> Result<()> {
    if !receipt.passed {
        let msg = receipt
            .structured_failure
            .as_ref()
            .map(|f| format!("[{:?}] {}: {}", f.phase, f.category, f.message))
            .unwrap_or_else(|| "unknown failure".into());
        bail!("synth-audit '{}' failed: {msg}", receipt.name);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambiguous_top_level_and_main_is_rejected() {
        let src = r#"module test_ambig;
requires [capability("capability.invoke")];

let x = 1;
fn main() { return x; }
"#;
        let err = run_vibe_audit(src, "ambig", Path::new(".")).unwrap_err();
        assert!(err.to_string().contains("ambiguous"), "unexpected error: {err}");
    }

    #[test]
    fn soft_checks_aggregate_and_fail_receipt_without_early_abort() {
        let src = r#"module test_soft;
requires [capability("capability.invoke")];

let a = capability.invoke("audit.assert.soft", { label: "first", value: false, message: "bad1" });
let b = capability.invoke("audit.assert.soft", { label: "second", value: true });
let ok = capability.invoke("audit.assert.eq", { label: "both", left: b.passed, right: true });
"#;
        let receipt = run_vibe_audit(src, "soft", &std::env::temp_dir()).unwrap();
        assert!(!receipt.passed);
        assert_eq!(receipt.soft_checks.len(), 2);
        assert_eq!(receipt.assertions_passed, 2);
        assert_eq!(receipt.human_review_status, HUMAN_REVIEW_PENDING);
    }

    #[test]
    fn receipt_yaml_ld_and_turtle_serialize_full_steps_and_escaped_failures() {
        let receipt = AuditReceipt {
            schema: "synth.audit-receipt/v1".into(),
            name: "quote-\"test\"-λ".into(),
            generated_at: "2026-12-30T00:00:00Z".into(),
            human_review_status: HUMAN_REVIEW_PENDING.into(),
            passed: false,
            assertions_passed: 1,
            steps: vec![AuditStepRecord {
                index: 0,
                capability: "audit.browser.goto".into(),
                passed: true,
                detail: serde_json::json!({ "url": "http://127.0.0.1:8080" }),
            }],
            soft_checks: vec![SoftCheckRecord {
                label: "sc1".into(),
                passed: false,
                message: Some("line1\nline2 \"quoted\"".into()),
            }],
            result: serde_json::json!({ "ok": false }),
            structured_failure: Some(StructuredFailure::new(
                "console_error",
                "boom: \"bad\"\nnext line — λ",
                Some("http://127.0.0.1:8080/app.wasm".into()),
            )),
        };
        let yaml = receipt_to_yaml_ld_q42(&receipt);
        let parsed: serde_yaml::Value = serde_yaml::from_str(yaml.trim_start_matches("%YAML 1.2\n---\n")).unwrap();
        assert_eq!(parsed["schema"].as_str(), Some("yaml-ld-q42/v2"));
        assert_eq!(parsed["human_review_status"].as_str(), Some(HUMAN_REVIEW_PENDING));
        assert_eq!(parsed["multiscale_layers"].as_sequence().unwrap().len(), 7);
        assert_eq!(parsed["steps"].as_sequence().unwrap().len(), 1);
        assert!(parsed["receipt_sha256"].as_str().unwrap().len() == 64);

        let ttl = receipt_to_turtle(&receipt);
        assert!(ttl.contains("audit:hasStep"));
        assert!(ttl.contains("audit:hasSoftCheck"));
        assert!(ttl.contains("audit:hasFailure"));
        assert!(ttl.contains("audit:receiptSha256"));
    }
}
