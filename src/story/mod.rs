//! Webizen AI Synth Multi-Scene Storytelling Orchestrator (`synth story` CLI + `synth_story_*` MCP).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

pub mod assembler;
pub mod audience_compiler;
pub mod audio_pipeline;
pub mod bible_and_script;
pub mod bible_schema;
pub mod breakdown_cube;
pub mod epub_and_pdfx4;
pub mod ingest_and_audience;
pub mod multimodal_ingest;
pub mod previs_and_burst;
pub mod previs_gpu;
pub mod project;
pub mod qac_emf_hmc;
pub mod script_sync;
pub mod video_cmaf_muxer;
pub mod wgsl_overlay_compositor;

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
            description: "Ingest research claims or source documents (--source) into a 5-Track Epistemic CausalConceptDAG + binary concept_dag.q42 with uncertain residual isolation, Branch A/B counterfactuals, QUDT units, and zero-heap Sentinel validation.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["project_dir"],
                "properties": {
                    "project_dir": {"type": "string", "maxLength": 4096},
                    "claims": {"type": "array", "maxItems": 64, "items": {"type": "object"}},
                    "source_path": {"type": "string", "maxLength": 4096},
                    "source_text": {"type": "string"},
                    "episteme": {"type": "string", "maxLength": 64},
                    "default_citation_uri": {"type": "string", "maxLength": 1024}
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
                    "profile": {"type": "string", "maxLength": 64},
                    "pacing_wpm": {"type": "integer", "minimum": 60, "maximum": 230},
                    "max_flash_hz": {"type": "number", "minimum": 0.5, "maximum": 2.95},
                    "retained_claim_ids": {"type": "array", "items": {"type": "string"}}
                }
            }),
        },
        AuthoringTool {
            name: "synth_story_bible".into(),
            description: "Seal CharacterSpec (cryptographic CNSA 2.0 QECP Ed25519 + ML-DSA-87 living-person voice/likeness consent vault, zero owl:Thing), parametric .emf StyleBibleSpec, LocationChronotopeSpec, and binary story_bible.q42.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["project_dir"],
                "properties": {
                    "project_dir": {"type": "string", "maxLength": 4096},
                    "action": {"type": "string", "maxLength": 64},
                    "characters": {"type": "array", "items": {"type": "object"}},
                    "styles_emf": {"type": "array", "items": {"type": "object"}},
                    "locations": {"type": "array", "items": {"type": "object"}}
                }
            }),
        },
        AuthoringTool {
            name: "synth_story_script".into(),
            description: "Bidirectionally synchronize Fountain / Final Draft .fdx and .vibe staging script ASTs (fountain_to_vibe or vibe_to_fountain) preserving custom .vibe camera blocking and enforcing STU-09 180-degree line-of-action continuity.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["project_dir"],
                "properties": {
                    "project_dir": {"type": "string", "maxLength": 4096},
                    "direction": {"type": "string", "enum": ["fountain_to_vibe", "vibe_to_fountain"]},
                    "fountain_source": {"type": "string"},
                    "fdx_source": {"type": "string"},
                    "vibe_source": {"type": "string"},
                    "existing_vibe_source": {"type": "string"}
                }
            }),
        },
        AuthoringTool {
            name: "synth_story_previs".into(),
            description: "Compile instant local Previs animatics (.otio in flicks, scratch_dialogue.qac v1) and binary 6-channel OpenEXR 2.0 Conditioning Guides (Depth, Normal, OpticalFlow, Pose, Cryptomatte, Sink 0 Rgba16Float BeautyProxy) with BLAKE3 dirty-shot caching.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["project_dir"],
                "properties": {
                    "project_dir": {"type": "string", "maxLength": 4096},
                    "scene": {"type": "string", "maxLength": 128},
                    "export_guides": {"type": "boolean"},
                    "sanctuary_tainted_scenes": {"type": "array", "items": {"type": "string"}}
                }
            }),
        },
        AuthoringTool {
            name: "synth_story_burst".into(),
            description: "Quote (--dry-run) or dispatch Colab Wave v3.0 / external burst synthesis behind the fail-closed SanctuaryScrubberGate, BurstBudgetGovernor ceilings, and binary OpenEXR < 3.0 Hz Harding quarantine validation.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["project_dir"],
                "properties": {
                    "project_dir": {"type": "string", "maxLength": 4096},
                    "provider": {"type": "string", "maxLength": 128},
                    "target": {"type": "string", "maxLength": 128},
                    "dry_run": {"type": "boolean"},
                    "max_budget_aud": {"type": "number", "minimum": 0.0},
                    "max_colab_cu": {"type": "number", "minimum": 0.0},
                    "simulated_inbound_flash_hz": {"type": "number"}
                }
            }),
        },
        AuthoringTool {
            name: "synth_story_assemble".into(),
            description: "Run cross-shot Reinhard-Oklab continuity harmonization (DeltaE00 < 1.2), J/L-cut QAC v1 audio mix, gate_story_v3 (< 3.0 Hz Harding + -23 LUFS BS.1770), Haar DWT Anchor92 watermark, 6 binary delivery masters (OpenEXR, CMAF, 9:16 EXR, QBDL .hmc, EPUB 3.3, PDF/X-4), and QECP-87-signed C2PA 2.1 receipt.".into(),
            input_schema: json!({
                "type": "object",
                "required": ["project_dir"],
                "properties": {
                    "project_dir": {"type": "string", "maxLength": 4096},
                    "measured_cross_shot_delta_e00": {"type": "number"},
                    "measured_max_flash_hz": {"type": "number"},
                    "integrated_lufs": {"type": "number"},
                    "true_peak_dbtp": {"type": "number"},
                    "embodiments": {"type": "array", "items": {"type": "string"}},
                    "outputs": {"type": "array", "items": {"type": "string"}}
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
            "Usage: synth story <init|ingest|adapt-audience|bible|script|previs|burst|assemble> [<DIR>] [--project-dir <DIR>] [--source <PATH>] [--episteme <TRACK>] [--profile <PRESET>] [--compile-vibe|--sync-fountain] [--target <PROVIDER>] [--dry-run] [--outputs <LIST>]"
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
            ));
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
            "--license" if i + 1 < args.len() => {
                payload.insert("license_spdx".into(), Value::String(args[i + 1].clone()));
                i += 2;
            }
            "--source" if i + 1 < args.len() => {
                payload.insert("source_path".into(), Value::String(args[i + 1].clone()));
                i += 2;
            }
            "--episteme" if i + 1 < args.len() => {
                payload.insert("episteme".into(), Value::String(args[i + 1].clone()));
                i += 2;
            }
            "--preset" | "--profile" if i + 1 < args.len() => {
                payload.insert("preset".into(), Value::String(args[i + 1].clone()));
                i += 2;
            }
            "--provider" | "--target" if i + 1 < args.len() => {
                payload.insert("provider".into(), Value::String(args[i + 1].clone()));
                i += 2;
            }
            "--scene" if i + 1 < args.len() => {
                payload.insert("scene".into(), Value::String(args[i + 1].clone()));
                i += 2;
            }
            "--outputs" if i + 1 < args.len() => {
                let list: Vec<Value> = args[i + 1]
                    .split(',')
                    .map(|s| Value::String(s.trim().to_string()))
                    .collect();
                payload.insert("outputs".into(), Value::Array(list));
                i += 2;
            }
            "--max-budget-aud" if i + 1 < args.len() => {
                let b: f64 = args[i + 1]
                    .parse()
                    .map_err(|_| "invalid --max-budget-aud".to_string())?;
                payload.insert("max_budget_aud".into(), json!(b));
                i += 2;
            }
            "--compile-vibe" => {
                payload.insert("direction".into(), Value::String("fountain_to_vibe".into()));
                i += 1;
            }
            "--sync-fountain" => {
                payload.insert("direction".into(), Value::String("vibe_to_fountain".into()));
                i += 1;
            }
            "--breakdown" | "--export-guides" => {
                payload.insert("export_guides".into(), Value::Bool(true));
                i += 1;
            }
            "--dry-run" => {
                payload.insert("dry_run".into(), Value::Bool(true));
                i += 1;
            }
            act @ ("add-character" | "add-style" | "add-location" | "lock") if sub == "bible" => {
                payload.insert("action".into(), Value::String(act.to_string()));
                i += 1;
            }
            positional if !positional.starts_with('-') && !payload.contains_key("project_dir") => {
                payload.insert("project_dir".into(), Value::String(positional.to_string()));
                i += 1;
            }
            other => {
                return Err(format!("unrecognized `synth story {sub}` flag `{other}`"));
            }
        }
    }

    let out = dispatch_story_mcp(tool_name, &Value::Object(payload))
        .ok_or_else(|| "internal story tool dispatch error".to_string())?
        .map_err(|e| format!("{}: {}", e.code, e.message))?;
    println!(
        "{}",
        serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?
    );
    Ok(())
}
