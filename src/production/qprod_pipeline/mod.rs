// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Executable 9-stage `qprod:*` (`DISCOVER` -> `SEAL-STREAM`) production pipeline
//! with CLI (`synth qprod`) and JSON/MCP dispatch surfaces.

pub mod acceptance_gate;
pub mod stages;

#[cfg(test)]
mod tests;

pub use acceptance_gate::{
    apply_acceptance_gate, evaluate_acceptance_gate, verify_and_seal_chronicle_stage9,
    AcceptanceAuditReport, SealReadyAuditInput, SealStreamReport, StratumCheckResult,
};
pub use stages::{
    PlanBlueprint, QprodPipelineLedger, QprodStage, SpecifyBrief, StageTransitionRecord,
    SubjectKind, QPROD_LEDGER_SCHEMA, QPROD_NAMESPACE_IRI,
};

use qualia_core_db::bundle::CommonsMaturityTier;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Print v1.9 anti-dissociative CLI usage for `synth qprod`.
fn qprod_usage() -> &'static str {
    "Usage: synth qprod <subcommand> [options]\n\
     Subcommands:\n\
       init     --ledger FILE --did DID --title TITLE [--kind characterized-form|characterized-place|chronicle|weave|engineered-twin] [--maturity M0|M1|M2|M3] [--yaml-out FILE]\n\
       status   --ledger FILE [--format json|text]\n\
       advance  --ledger FILE [--to STAGE-X:...] [--actor NAME] [--note TEXT] [--brief-uri URI --brief-summary TEXT] [--blueprint-uri URI] [--parcel KEY]\n\
       accept   --ledger FILE --audit-json FILE\n\
       seal     --ledger FILE --hmc FILE [--max-index-bytes N] [--actor NAME]\n\
     v1.9 Terminology: Characterized Form (STEM-E), Characterized Place (STEP), Chronicle (HMC), Weave (CTH)."
}

fn require_arg(args: &[String], flag: &str) -> Result<String, String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == flag {
            return args
                .get(i + 1)
                .cloned()
                .ok_or_else(|| format!("Missing value for {flag}"));
        }
        i += 1;
    }
    Err(format!("Missing required flag {flag}"))
}

fn optional_arg(args: &[String], flag: &str) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == flag {
            return args.get(i + 1).cloned();
        }
        i += 1;
    }
    None
}

fn collect_repeated_arg(args: &[String], flag: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == flag {
            if let Some(val) = args.get(i + 1) {
                out.push(val.clone());
                i += 2;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn parse_maturity(raw: &str) -> Result<CommonsMaturityTier, String> {
    CommonsMaturityTier::from_canonical_tag(raw.trim())
        .ok_or_else(|| format!("Invalid maturity tier '{raw}'. Expected M0, M1, M2, or M3."))
}

/// CLI entrypoint for `synth qprod init|status|advance|accept|seal`.
pub fn run_qprod_cli(args: &[String]) -> Result<(), String> {
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        println!("{}", qprod_usage());
        return Ok(());
    }
    let sub = args[0].as_str();
    let rest = &args[1..];
    match sub {
        "init" => {
            let ledger_path = PathBuf::from(require_arg(rest, "--ledger")?);
            let did = require_arg(rest, "--did")?;
            let title = require_arg(rest, "--title")?;
            let kind = match optional_arg(rest, "--kind") {
                Some(raw) => SubjectKind::parse_v19(&raw)?,
                None => SubjectKind::CharacterizedForm,
            };
            let maturity = match optional_arg(rest, "--maturity") {
                Some(raw) => parse_maturity(&raw)?,
                None => CommonsMaturityTier::M1StructurallyAndCohortParameterized,
            };
            let ledger = QprodPipelineLedger::init(did, title, kind, maturity)?;
            ledger.save_json(&ledger_path)?;
            if let Some(yaml_out) = optional_arg(rest, "--yaml-out") {
                ledger.save_yaml_ld_q42(Path::new(&yaml_out))?;
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&ledger).map_err(|e| e.to_string())?
            );
            Ok(())
        }
        "status" => {
            let ledger_path = PathBuf::from(require_arg(rest, "--ledger")?);
            let ledger = QprodPipelineLedger::load_json(&ledger_path)?;
            let format = optional_arg(rest, "--format").unwrap_or_else(|| "json".into());
            if format.eq_ignore_ascii_case("text") {
                println!(
                    "Chronicle: {} ({})\nSubject:   {} [{}]\nStage:     {} ({})\nMaturity:  {}\nAccepted:  {}",
                    ledger.title,
                    ledger.chronicle_did,
                    ledger.subject_kind.display_label(),
                    ledger.subject_kind.short_code(),
                    ledger.current_stage.code(),
                    ledger.current_stage.curie(),
                    ledger.target_maturity.as_canonical_tag(),
                    ledger.acceptance_passed
                );
            } else {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&ledger).map_err(|e| e.to_string())?
                );
            }
            Ok(())
        }
        "advance" => {
            let ledger_path = PathBuf::from(require_arg(rest, "--ledger")?);
            let mut ledger = QprodPipelineLedger::load_json(&ledger_path)?;
            let actor = optional_arg(rest, "--actor").unwrap_or_else(|| "synth-operator".into());
            let note = optional_arg(rest, "--note").unwrap_or_default();

            if let Some(brief_uri) = optional_arg(rest, "--brief-uri") {
                let summary = optional_arg(rest, "--brief-summary")
                    .unwrap_or_else(|| format!("Specification brief for {}", ledger.title));
                ledger.record_specify_brief(SpecifyBrief {
                    brief_uri,
                    summary,
                    authored_by: actor.clone(),
                })?;
            }
            if let Some(blueprint_uri) = optional_arg(rest, "--blueprint-uri") {
                let parcels = collect_repeated_arg(rest, "--parcel");
                ledger.record_plan_blueprint(PlanBlueprint {
                    blueprint_uri,
                    planned_parcels: parcels,
                    authored_by: actor.clone(),
                })?;
            }
            if let Some(target_raw) = optional_arg(rest, "--to") {
                let target = QprodStage::parse_code(&target_raw)?;
                ledger.advance_to(target, actor, note)?;
            } else {
                ledger.advance_next(actor, note)?;
            }
            ledger.save_json(&ledger_path)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&ledger).map_err(|e| e.to_string())?
            );
            Ok(())
        }
        "accept" => {
            let ledger_path = PathBuf::from(require_arg(rest, "--ledger")?);
            let audit_path = PathBuf::from(require_arg(rest, "--audit-json")?);
            let mut ledger = QprodPipelineLedger::load_json(&ledger_path)?;
            let raw = std::fs::read_to_string(&audit_path)
                .map_err(|e| format!("Failed reading audit JSON '{}': {e}", audit_path.display()))?;
            let audit_input: SealReadyAuditInput = serde_json::from_str(&raw)
                .map_err(|e| format!("Invalid SealReadyAuditInput JSON: {e}"))?;
            let report = apply_acceptance_gate(&mut ledger, &audit_input)?;
            ledger.save_json(&ledger_path)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
            );
            Ok(())
        }
        "seal" => {
            let ledger_path = PathBuf::from(require_arg(rest, "--ledger")?);
            let hmc_path = PathBuf::from(require_arg(rest, "--hmc")?);
            let actor = optional_arg(rest, "--actor").unwrap_or_else(|| "synth-operator".into());
            let max_bytes = optional_arg(rest, "--max-index-bytes")
                .map(|s| {
                    s.parse::<u64>()
                        .map_err(|_| "--max-index-bytes must be a positive integer".to_string())
                })
                .transpose()?;
            let mut ledger = QprodPipelineLedger::load_json(&ledger_path)?;
            let report = verify_and_seal_chronicle_stage9(&mut ledger, &hmc_path, max_bytes, actor)?;
            ledger.save_json(&ledger_path)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
            );
            Ok(())
        }
        other => Err(format!(
            "Unknown `synth qprod` subcommand '{other}'.\n{}",
            qprod_usage()
        )),
    }
}

/// JSON/MCP action dispatcher for the 9-stage `qprod:*` pipeline.
pub fn dispatch_qprod_pipeline_json(args: Value) -> Result<Value, String> {
    let action = args
        .get("action")
        .and_then(Value::as_str)
        .ok_or_else(|| "Missing required 'action' (init|status|advance|accept|seal)".to_string())?;
    let ledger_path = PathBuf::from(
        args.get("ledger_path")
            .and_then(Value::as_str)
            .ok_or_else(|| "Missing required 'ledger_path'".to_string())?,
    );

    match action {
        "init" => {
            let did = args
                .get("chronicle_did")
                .and_then(Value::as_str)
                .ok_or_else(|| "Missing 'chronicle_did'".to_string())?;
            let title = args
                .get("title")
                .and_then(Value::as_str)
                .ok_or_else(|| "Missing 'title'".to_string())?;
            let kind = match args.get("subject_kind").and_then(Value::as_str) {
                Some(k) => SubjectKind::parse_v19(k)?,
                None => SubjectKind::CharacterizedForm,
            };
            let maturity = match args.get("target_maturity").and_then(Value::as_str) {
                Some(m) => parse_maturity(m)?,
                None => CommonsMaturityTier::M1StructurallyAndCohortParameterized,
            };
            let ledger = QprodPipelineLedger::init(did, title, kind, maturity)?;
            ledger.save_json(&ledger_path)?;
            if let Some(yaml_path) = args.get("yaml_out_path").and_then(Value::as_str) {
                ledger.save_yaml_ld_q42(Path::new(yaml_path))?;
            }
            Ok(json!({ "status": "ok", "ledger": ledger }))
        }
        "status" => {
            let ledger = QprodPipelineLedger::load_json(&ledger_path)?;
            Ok(json!({
                "status": "ok",
                "subject_label": ledger.subject_kind.display_label(),
                "stage_code": ledger.current_stage.code(),
                "ledger": ledger
            }))
        }
        "advance" => {
            let mut ledger = QprodPipelineLedger::load_json(&ledger_path)?;
            let actor = args
                .get("actor")
                .and_then(Value::as_str)
                .unwrap_or("synth-mcp");
            let note = args.get("note").and_then(Value::as_str).unwrap_or("");
            if let Some(brief_val) = args.get("specify_brief") {
                let brief: SpecifyBrief = serde_json::from_value(brief_val.clone())
                    .map_err(|e| format!("Invalid specify_brief: {e}"))?;
                ledger.record_specify_brief(brief)?;
            }
            if let Some(plan_val) = args.get("plan_blueprint") {
                let plan: PlanBlueprint = serde_json::from_value(plan_val.clone())
                    .map_err(|e| format!("Invalid plan_blueprint: {e}"))?;
                ledger.record_plan_blueprint(plan)?;
            }
            if let Some(to_raw) = args.get("to_stage").and_then(Value::as_str) {
                let target = QprodStage::parse_code(to_raw)?;
                ledger.advance_to(target, actor, note)?;
            } else {
                ledger.advance_next(actor, note)?;
            }
            ledger.save_json(&ledger_path)?;
            Ok(json!({ "status": "ok", "ledger": ledger }))
        }
        "accept" => {
            let mut ledger = QprodPipelineLedger::load_json(&ledger_path)?;
            let audit_val = args
                .get("audit")
                .cloned()
                .ok_or_else(|| "Missing required 'audit' object".to_string())?;
            let audit_input: SealReadyAuditInput = serde_json::from_value(audit_val)
                .map_err(|e| format!("Invalid SealReadyAuditInput: {e}"))?;
            let report = apply_acceptance_gate(&mut ledger, &audit_input)?;
            ledger.save_json(&ledger_path)?;
            Ok(json!({ "status": "ok", "acceptance_report": report, "ledger": ledger }))
        }
        "seal" => {
            let mut ledger = QprodPipelineLedger::load_json(&ledger_path)?;
            let hmc = args
                .get("hmc_path")
                .and_then(Value::as_str)
                .ok_or_else(|| "Missing required 'hmc_path'".to_string())?;
            let actor = args
                .get("actor")
                .and_then(Value::as_str)
                .unwrap_or("synth-mcp");
            let max_bytes = args.get("max_index_bytes").and_then(Value::as_u64);
            let report =
                verify_and_seal_chronicle_stage9(&mut ledger, Path::new(hmc), max_bytes, actor)?;
            ledger.save_json(&ledger_path)?;
            Ok(json!({ "status": "ok", "seal_report": report, "ledger": ledger }))
        }
        other => Err(format!(
            "Unknown qprod pipeline action '{other}'. Expected init|status|advance|accept|seal."
        )),
    }
}
