// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Executable 9-stage `qprod:*` (`DISCOVER` -> `SEAL-STREAM`) production pipeline
//! with CLI (`synth qprod`) and JSON/MCP dispatch surfaces.

pub mod acceptance_gate;
pub mod parity_harding_verify;
pub mod release_receipt;
pub mod stages;

#[cfg(test)]
mod release_receipt_tests;
#[cfg(test)]
mod tests;

pub use acceptance_gate::{
    apply_acceptance_gate, evaluate_acceptance_gate, verify_and_seal_chronicle_stage9,
    AcceptanceAuditReport, SealReadyAuditInput, SealStreamReport, StratumCheckResult,
};
pub use release_receipt::{
    emit_stage9_release_receipt, parse_non_zero_sha256_value, verify_four_view_parity_json,
    verify_harding_safety_json, verify_stage9_release_receipt_bytes, FourViewParityReceiptSummary,
    HardingFlashReceiptSummary, QprodStage9ReleaseReceipt, HARDING_STRICT_CEILING_HZ,
    PARITY_MIN_DEPTH_IOU_BPS, PARITY_MIN_MS_SSIM_BPS, PARITY_MIN_SILHOUETTE_IOU_BPS,
    QPROD_STAGE9_RELEASE_RECEIPT_SCHEMA,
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
       init           --ledger FILE --did DID --title TITLE [--kind characterized-form|characterized-place|chronicle|weave|engineered-twin] [--maturity M0|M1|M2|M3] [--yaml-out FILE]\n\
       status         --ledger FILE [--format json|text]\n\
       advance        --ledger FILE [--to STAGE-X:...] [--actor NAME] [--note TEXT] [--brief-uri URI --brief-summary TEXT] [--blueprint-uri URI] [--parcel KEY]\n\
       accept         --ledger FILE --audit-json FILE\n\
       seal           --ledger FILE --hmc FILE [--max-index-bytes N] [--actor NAME] [--parity-json FILE --harding-json FILE --receipt-out FILE]\n\
       emit-receipt   --ledger FILE --parity-json FILE --harding-json FILE --out FILE [--hmc FILE] [--max-index-bytes N] [--actor NAME]\n\
       verify-receipt --receipt FILE\n\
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

fn save_pretty_json<T: serde::Serialize>(path: &Path, val: &T) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating receipt directory '{}': {e}", parent.display()))?;
    }
    let text = serde_json::to_string_pretty(val).map_err(|e| e.to_string())?;
    std::fs::write(path, format!("{text}\n").as_bytes())
        .map_err(|e| format!("Failed writing receipt '{}': {e}", path.display()))
}

/// CLI entrypoint for `synth qprod init|status|advance|accept|seal|emit-receipt|verify-receipt`.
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
            let parity_opt = optional_arg(rest, "--parity-json").map(PathBuf::from);
            let harding_opt = optional_arg(rest, "--harding-json").map(PathBuf::from);
            let receipt_out = optional_arg(rest, "--receipt-out").map(PathBuf::from);
            let mut ledger = QprodPipelineLedger::load_json(&ledger_path)?;
            if parity_opt.is_some() || harding_opt.is_some() || receipt_out.is_some() {
                let parity_p = parity_opt.ok_or(
                    "Stage-9 release receipt emission requires both --parity-json and --harding-json",
                )?;
                let harding_p = harding_opt.ok_or(
                    "Stage-9 release receipt emission requires both --parity-json and --harding-json",
                )?;
                let receipt = emit_stage9_release_receipt(
                    &mut ledger,
                    Some(&hmc_path),
                    &parity_p,
                    &harding_p,
                    max_bytes,
                    actor,
                )?;
                ledger.save_json(&ledger_path)?;
                if let Some(ref out_p) = receipt_out {
                    save_pretty_json(out_p, &receipt)?;
                }
                println!(
                    "{}",
                    serde_json::to_string_pretty(&receipt).map_err(|e| e.to_string())?
                );
            } else {
                let report =
                    verify_and_seal_chronicle_stage9(&mut ledger, &hmc_path, max_bytes, actor)?;
                ledger.save_json(&ledger_path)?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
                );
            }
            Ok(())
        }
        "emit-receipt" => {
            let ledger_path = PathBuf::from(require_arg(rest, "--ledger")?);
            let parity_path = PathBuf::from(require_arg(rest, "--parity-json")?);
            let harding_path = PathBuf::from(require_arg(rest, "--harding-json")?);
            let out_path = PathBuf::from(require_arg(rest, "--out")?);
            let hmc_opt = optional_arg(rest, "--hmc").map(PathBuf::from);
            let actor = optional_arg(rest, "--actor").unwrap_or_else(|| "synth-operator".into());
            let max_bytes = optional_arg(rest, "--max-index-bytes")
                .map(|s| {
                    s.parse::<u64>()
                        .map_err(|_| "--max-index-bytes must be a positive integer".to_string())
                })
                .transpose()?;
            let mut ledger = QprodPipelineLedger::load_json(&ledger_path)?;
            let receipt = emit_stage9_release_receipt(
                &mut ledger,
                hmc_opt.as_deref(),
                &parity_path,
                &harding_path,
                max_bytes,
                actor,
            )?;
            ledger.save_json(&ledger_path)?;
            save_pretty_json(&out_path, &receipt)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&receipt).map_err(|e| e.to_string())?
            );
            Ok(())
        }
        "verify-receipt" => {
            let receipt_path = PathBuf::from(require_arg(rest, "--receipt")?);
            let raw = std::fs::read(&receipt_path).map_err(|e| {
                format!("Failed reading Stage-9 release receipt '{}': {e}", receipt_path.display())
            })?;
            let verified = verify_stage9_release_receipt_bytes(&raw)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&verified).map_err(|e| e.to_string())?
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
        .ok_or_else(|| {
            "Missing required 'action' (init|status|advance|accept|seal|emit_receipt|verify_receipt)".to_string()
        })?;
    if action == "verify_receipt" || action == "verify-receipt" {
        let rp = args
            .get("receipt_path")
            .and_then(Value::as_str)
            .ok_or("Missing required 'receipt_path'")?;
        let raw = std::fs::read(rp)
            .map_err(|e| format!("Failed reading Stage-9 release receipt '{rp}': {e}"))?;
        let receipt = verify_stage9_release_receipt_bytes(&raw)?;
        return Ok(json!({ "status": "ok", "release_receipt": receipt }));
    }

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
            let parity_opt = args.get("parity_json_path").and_then(Value::as_str);
            let harding_opt = args.get("harding_json_path").and_then(Value::as_str);
            let receipt_out = args.get("receipt_out_path").and_then(Value::as_str);
            if parity_opt.is_some() || harding_opt.is_some() || receipt_out.is_some() {
                let pp = parity_opt.ok_or("Missing required 'parity_json_path' for Stage-9 release receipt")?;
                let hp = harding_opt.ok_or("Missing required 'harding_json_path' for Stage-9 release receipt")?;
                let receipt = emit_stage9_release_receipt(
                    &mut ledger,
                    Some(Path::new(hmc)),
                    Path::new(pp),
                    Path::new(hp),
                    max_bytes,
                    actor,
                )?;
                ledger.save_json(&ledger_path)?;
                if let Some(out_p) = receipt_out {
                    save_pretty_json(Path::new(out_p), &receipt)?;
                }
                let seal_report = receipt.stage9_seal.clone();
                Ok(json!({
                    "status": "ok",
                    "seal_report": seal_report,
                    "release_receipt": receipt,
                    "ledger": ledger
                }))
            } else {
                let report =
                    verify_and_seal_chronicle_stage9(&mut ledger, Path::new(hmc), max_bytes, actor)?;
                ledger.save_json(&ledger_path)?;
                Ok(json!({ "status": "ok", "seal_report": report, "ledger": ledger }))
            }
        }
        "emit_receipt" | "emit-receipt" => {
            let mut ledger = QprodPipelineLedger::load_json(&ledger_path)?;
            let hmc_opt = args.get("hmc_path").and_then(Value::as_str).map(PathBuf::from);
            let pp = args
                .get("parity_json_path")
                .and_then(Value::as_str)
                .ok_or("Missing required 'parity_json_path'")?;
            let hp = args
                .get("harding_json_path")
                .and_then(Value::as_str)
                .ok_or("Missing required 'harding_json_path'")?;
            let actor = args
                .get("actor")
                .and_then(Value::as_str)
                .unwrap_or("synth-mcp");
            let max_bytes = args.get("max_index_bytes").and_then(Value::as_u64);
            let receipt = emit_stage9_release_receipt(
                &mut ledger,
                hmc_opt.as_deref(),
                Path::new(pp),
                Path::new(hp),
                max_bytes,
                actor,
            )?;
            ledger.save_json(&ledger_path)?;
            if let Some(out_p) = args.get("receipt_out_path").and_then(Value::as_str) {
                save_pretty_json(Path::new(out_p), &receipt)?;
            }
            Ok(json!({ "status": "ok", "release_receipt": receipt, "ledger": ledger }))
        }
        other => Err(format!(
            "Unknown qprod pipeline action '{other}'. Expected init|status|advance|accept|seal|emit_receipt|verify_receipt."
        )),
    }
}
