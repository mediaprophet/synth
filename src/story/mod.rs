//! Webizen AI Synth Multi-Scene Storytelling Orchestrator (`synth story` CLI + `synth_story_*` MCP).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

pub mod assembler;
pub mod bible_and_script;
pub mod ingest_and_audience;
pub mod previs_and_burst;
pub mod project;

#[cfg(test)]
mod tests;

use qualia_mcp::authoring::{AuthoringTool, ToolError};
use serde_json::{json, Value};

pub fn story_mcp_tools() -> Vec<AuthoringTool> {
    vec![
        AuthoringTool {
            name: "synth_story_init".into(),
            description: "Initialize a multi-scene storytelling workspace with yaml-ld-q42 v2 manifest (L0..L6QuantumPhysics), 1/705,600,000 s integer flick timebase, and QualiaDB Story Bible SHACL ontologies.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["project_dir"],
                "properties": {
                    "project_dir": {"type": "string", "maxLength": 4096},
                    "slug": {"type": "string", "maxLength": 128},
                    "title": {"type": "string", "maxLength": 512},
                    "fps": {"type": "integer", "minimum": 12, "maximum": 120},
                    "license_spdx": {"type": "string", "maxLength": 128}
                }
            }),
        },
        AuthoringTool {
            name: "synth_story_ingest".into(),
            description: "Ingest research claims into a 5-Track Epistemic CausalConceptDAG with fail-closed chain-of-title licensing and Sphere::Selfhood Sanctuary TaintedLocalOnly tracking inside the 42 MiB zero-heap Sentinel.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["project_dir", "claims"],
                "properties": {
                    "project_dir": {"type": "string", "maxLength": 4096},
                    "claims": {"type": "array", "maxItems": 64, "items": {"type": "object"}}
                }
            }),
        },
        AuthoringTool {
            name: "synth_story_adapt_audience".into(),
            description: "Adapt the CausalConceptDAG to a 5-axis AudienceAdaptationProfile (EarlyChildhood, Citizen_Explainer, Practitioner_Technician, Executive_Brief, Trauma_Safe) enforcing zero-heap SHACL causal proportionality and < 3.0 Hz Harding flash duty-of-care (OUT-05).".into(),
            input_schema: json!({
                "type": "object",
                "required": ["project_dir"],
                "properties": {
                    "project_dir": {"type": "string", "maxLength": 4096},
                    "preset": {"type": "string", "maxLength": 64},
                    "pacing_wpm": {"type": "integer", "minimum": 60, "maximum": 230},
                    "max_flash_hz": {"type": "number", "minimum": 0.5, "maximum": 2.95},
                    "retained_claim_ids": {"type": "array", "items": {"type": "string"}}
                }
            }),
        },
        AuthoringTool {
            name: "synth_story_bible".into(),
            description: "Seal CharacterSpec (enforcing dual QECP Ed25519 + ML-DSA-87 living-person voice/likeness consent and forbidding owl:Thing), parametric .emf StyleBibleSpec (forbidding empirical hex-RGB truth), and LocationChronotopeSpec records.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["project_dir"],
                "properties": {
                    "project_dir": {"type": "string", "maxLength": 4096},
                    "characters": {"type": "array", "items": {"type": "object"}},
                    "styles_emf": {"type": "array", "items": {"type": "object"}},
                    "locations": {"type": "array", "items": {"type": "object"}}
                }
            }),
        },
        AuthoringTool {
            name: "synth_story_script".into(),
            description: "Bidirectionally synchronize Fountain screenplay and .vibe staging script ASTs without clobbering custom .vibe camera blocking in untouched scenes, enforcing STU-09 180-degree line-of-action continuity.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["project_dir"],
                "properties": {
                    "project_dir": {"type": "string", "maxLength": 4096},
                    "fountain_source": {"type": "string"},
                    "existing_vibe_source": {"type": "string"}
                }
            }),
        },
        AuthoringTool {
            name: "synth_story_previs".into(),
            description: "Compile instant local Previs animatics (.otio in flicks) and 6-channel Conditioning Guide AOV descriptors (Depth, Normal, OpticalFlow, Pose, Cryptomatte, Sink 0 Rgba16Float BeautyProxy) with per-shot SHA-256 dirty caching.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["project_dir"],
                "properties": {
                    "project_dir": {"type": "string", "maxLength": 4096},
                    "sanctuary_tainted_scenes": {"type": "array", "items": {"type": "string"}}
                }
            }),
        },
        AuthoringTool {
            name: "synth_story_burst".into(),
            description: "Quote (--dry-run) or dispatch Colab Wave v3.0 / external burst synthesis behind the fail-closed SanctuaryScrubberGate (zero TaintedLocalOnly egress), BurstBudgetGovernor ceilings, and inbound < 3.0 Hz Harding quarantine validation.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["project_dir"],
                "properties": {
                    "project_dir": {"type": "string", "maxLength": 4096},
                    "provider": {"type": "string", "maxLength": 128},
                    "dry_run": {"type": "boolean"},
                    "max_budget_aud": {"type": "number", "minimum": 0.0},
                    "max_colab_cu": {"type": "number", "minimum": 0.0},
                    "simulated_inbound_flash_hz": {"type": "number"}
                }
            }),
        },
        AuthoringTool {
            name: "synth_story_assemble".into(),
            description: "Run cross-shot Oklab continuity check (DeltaE00 < 1.2), fail-closed gate_story_v3 (< 3.0 Hz Harding + -23 LUFS EBU R128), package 6 multi-embodiment masters (including mobile WebGL2 <= 14 TU .hmc), and seal C2PA 2.1 + PC-PAYDOWN-1.0 receipt.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["project_dir"],
                "properties": {
                    "project_dir": {"type": "string", "maxLength": 4096},
                    "measured_cross_shot_delta_e00": {"type": "number"},
                    "measured_max_flash_hz": {"type": "number"},
                    "integrated_lufs": {"type": "number"},
                    "true_peak_dbtp": {"type": "number"},
                    "embodiments": {"type": "array", "items": {"type": "string"}}
                }
            }),
        },
    ]
}

pub fn dispatch_story_mcp(name: &str, args: &Value) -> Option<Result<Value, ToolError>> {
    let normalized = name.replace('.', "_");
    let res = match normalized.as_str() {
        "synth_story_init" => project::init_story_project(args),
        "synth_story_ingest" => ingest_and_audience::ingest_story_sources(args),
        "synth_story_adapt_audience" => ingest_and_audience::adapt_story_audience(args),
        "synth_story_bible" => bible_and_script::manage_story_bible(args),
        "synth_story_script" => bible_and_script::sync_fountain_and_vibe_script(args),
        "synth_story_previs" => previs_and_burst::compile_local_previs(args),
        "synth_story_burst" => previs_and_burst::dispatch_story_burst(args),
        "synth_story_assemble" => assembler::assemble_story_master(args),
        _ => return None,
    };
    Some(res.map_err(|msg| {
        let code = if msg.contains("permission_denied") || msg.contains("Sanctuary") {
            "permission_denied"
        } else {
            "validation_failed"
        };
        ToolError::new(code, msg)
    }))
}

pub fn run_story_cli(args: &[String]) -> Result<(), String> {
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        println!(
            "Usage: synth story <init|ingest|adapt-audience|bible|script|previs|burst|assemble> --project-dir <DIR> [--json <INLINE_JSON>] [--dry-run] [--preset <PRESET>] [--provider <PROVIDER>]"
        );
        return Ok(());
    }
    let sub = args[0].as_str();
    let tool_name = match sub {
        "init" => "synth_story_init",
        "ingest" => "synth_story_ingest",
        "adapt-audience" | "adapt_audience" => "synth_story_adapt_audience",
        "bible" => "synth_story_bible",
        "script" => "synth_story_script",
        "previs" => "synth_story_previs",
        "burst" => "synth_story_burst",
        "assemble" => "synth_story_assemble",
        other => {
            return Err(format!(
                "unknown `synth story` subcommand `{other}` (expected init, ingest, adapt-audience, bible, script, previs, burst, or assemble)"
            ))
        }
    };

    let mut payload = serde_json::Map::new();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--json" if i + 1 < args.len() => {
                let parsed: Value = serde_json::from_str(&args[i + 1])
                    .map_err(|e| format!("invalid --json payload: {e}"))?;
                if let Value::Object(map) = parsed {
                    for (k, v) in map {
                        payload.insert(k, v);
                    }
                }
                i += 2;
            }
            "--project-dir" | "--dir" if i + 1 < args.len() => {
                payload.insert("project_dir".into(), Value::String(args[i + 1].clone()));
                i += 2;
            }
            "--slug" if i + 1 < args.len() => {
                payload.insert("slug".into(), Value::String(args[i + 1].clone()));
                i += 2;
            }
            "--title" if i + 1 < args.len() => {
                payload.insert("title".into(), Value::String(args[i + 1].clone()));
                i += 2;
            }
            "--preset" if i + 1 < args.len() => {
                payload.insert("preset".into(), Value::String(args[i + 1].clone()));
                i += 2;
            }
            "--provider" if i + 1 < args.len() => {
                payload.insert("provider".into(), Value::String(args[i + 1].clone()));
                i += 2;
            }
            "--max-budget-aud" if i + 1 < args.len() => {
                let b: f64 = args[i + 1]
                    .parse()
                    .map_err(|_| "invalid --max-budget-aud".to_string())?;
                payload.insert("max_budget_aud".into(), json!(b));
                i += 2;
            }
            "--dry-run" => {
                payload.insert("dry_run".into(), Value::Bool(true));
                i += 1;
            }
            _ => i += 1,
        }
    }

    let out = dispatch_story_mcp(tool_name, &Value::Object(payload))
        .expect("mapped story tool")
        .map_err(|e| e.message)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?
    );
    Ok(())
}
