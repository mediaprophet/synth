// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! Zero-Prompt 36-Technique Automated 3D Realism, Cinematography & 11-Guild Biosphere Pipeline.
//!
//! Exports CLI (`synth auto-realism`) and MCP (`synth_auto_realism`) entry points backed by
//! canonical Holographic 10D v2 (`HOLO 0x0306`), `MAT5`, `MM64`, `TXVR 0x0412`, `KTX2` SVT,
//! `CIE 1931 XYZ -> Rec.2020 -> AgX` + `OUT-05` `< 3.0 Hz` Harding-guard rigs, and all 11
//! biosphere foliage, flora, fungi, lichen, bryophyte, and macroalgae guilds.

pub mod biosphere_guilds;
pub mod ecosystem_emit;
pub mod enrich;
pub mod presets;
pub mod sclerophyll;

#[cfg(test)]
mod tests;

use asset_production_vibe::svt_dag_recipe::HardwareDensityTier;
use biosphere_guilds::resolve_biosphere_guild_strict;
use enrich::{enrich_10d_file, AutoRealismOptions};
use presets::{recommend_scene_rig, technique_catalog, RealismArchetype};
use qualia_mcp::authoring::AuthoringTool;
use sclerophyll::resolve_sclerophyll_profile_strict;
use serde_json::{json, Value};
use std::path::PathBuf;

pub const AUTO_REALISM_USAGE: &str = "\
Usage:
  synth auto-realism --help
  synth auto-realism --list-techniques
  synth auto-realism --in <FILE.10d> --out-dir <NEW_DIR> [--preset <auto|...>] [--tier <H0..H6>] [--entity-uri <URI>] [--guild <SLUG>] [--out-hmc <FILE.hmc>] [--emit-open-masters] [--emit-exr]";

fn next_flag_val<'a>(args: &'a [String], i: usize, flag: &str) -> Result<&'a str, String> {
    args.get(i + 1)
        .map(String::as_str)
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| format!("{flag} requires a non-empty value"))
}

/// CLI entrypoint for `synth auto-realism`.
pub fn run_auto_realism_cli(args: &[String]) -> Result<(), String> {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{AUTO_REALISM_USAGE}");
        return Ok(());
    }
    if args.len() == 1 && args[0] == "--list-techniques" {
        let techniques = technique_catalog();
        let out = json!({
            "schema": "qualia.synth.auto-realism.techniques/v1",
            "count": techniques.len(),
            "techniques": techniques,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?
        );
        return Ok(());
    }

    let mut input_path: Option<PathBuf> = None;
    let mut out_dir: Option<PathBuf> = None;
    let mut preset = RealismArchetype::Auto;
    let mut tier = HardwareDensityTier::H1;
    let mut entity_uri: Option<String> = None;
    let mut sclerophyll_guild: Option<String> = None;
    let mut emit_exr_16bit = false;
    let mut emit_open_master_pngs = false;
    let mut out_hmc: Option<PathBuf> = None;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--list-techniques" => {
                return Err("--list-techniques cannot be combined with enrichment flags".into());
            }
            "--in" => {
                input_path = Some(PathBuf::from(next_flag_val(args, i, "--in")?));
                i += 2;
            }
            "--out-dir" => {
                out_dir = Some(PathBuf::from(next_flag_val(args, i, "--out-dir")?));
                i += 2;
            }
            "--preset" => {
                preset = RealismArchetype::parse_preset(next_flag_val(args, i, "--preset")?)?;
                i += 2;
            }
            "--tier" => {
                tier = HardwareDensityTier::parse(next_flag_val(args, i, "--tier")?)?;
                i += 2;
            }
            "--entity-uri" => {
                entity_uri = Some(next_flag_val(args, i, "--entity-uri")?.to_string());
                i += 2;
            }
            "--guild" => {
                sclerophyll_guild = Some(next_flag_val(args, i, "--guild")?.to_string());
                i += 2;
            }
            "--emit-exr" => {
                emit_exr_16bit = true;
                i += 1;
            }
            "--emit-open-masters" => {
                emit_open_master_pngs = true;
                i += 1;
            }
            "--out-hmc" => {
                out_hmc = Some(PathBuf::from(next_flag_val(args, i, "--out-hmc")?));
                i += 2;
            }
            other => {
                return Err(format!(
                    "Unknown `synth auto-realism` flag '{other}'.\n{AUTO_REALISM_USAGE}"
                ));
            }
        }
    }

    let report = enrich_10d_file(&AutoRealismOptions {
        input_path: input_path.ok_or_else(|| format!("Missing --in <FILE.10d>.\n{AUTO_REALISM_USAGE}"))?,
        out_dir: out_dir.ok_or_else(|| format!("Missing --out-dir <NEW_DIR>.\n{AUTO_REALISM_USAGE}"))?,
        preset,
        tier,
        entity_uri,
        emit_exr_16bit,
        emit_open_master_pngs,
        out_hmc,
        sclerophyll_guild,
    })?;
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
    );
    Ok(())
}

/// MCP tool descriptor for `synth_auto_realism`.
pub fn auto_realism_tool() -> AuthoringTool {
    AuthoringTool {
        name: "synth_auto_realism".into(),
        description: "Zero-prompt 36-technique automated 3D realism, cinematography, and 11-guild biosphere foliage, flora, fungi, lichen, bryophyte, and macroalgae pipeline: non-destructively upgrades .10d assets to HOLO 0x0306 + MAT5 + TXVR 0x0412 + MM64, cooks missing procedural KTX2 SVT pyramids, inspects biosphere & sclerophyll guilds (blocking Liquidambar defaults), lists all 36 techniques, and recommends scene rigs.".into(),
        input_schema: json!({
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "action": {
                    "type": "string",
                    "enum": ["enrich", "list_techniques", "recommend_rig", "inspect_sclerophyll", "inspect_biosphere"]
                },
                "input_path": {"type": "string", "maxLength": 4096},
                "out_dir": {"type": "string", "maxLength": 4096},
                "preset": {
                    "type": "string",
                    "enum": [
                        "auto",
                        "foliage_botanical",
                        "bark_timber",
                        "rock_terrain",
                        "water_riparian",
                        "skin_organic",
                        "fungi_mycelium",
                        "manufactured_painted",
                        "brushed_metal",
                        "glass_dielectric",
                        "iridescent_chitin_plumage",
                        "architectural_interior",
                        "night_emissive"
                    ]
                },
                "tier": {"type": "string", "enum": ["H0", "H1", "H2", "H3", "H4", "H5", "H6"]},
                "entity_uri": {"type": "string", "maxLength": 2048},
                "biosphere_guild": {"type": "string", "maxLength": 128},
                "sclerophyll_guild": {"type": "string", "maxLength": 128},
                "emit_exr_16bit": {"type": "boolean"},
                "emit_open_master_pngs": {"type": "boolean"},
                "out_hmc": {"type": "string", "maxLength": 4096}
            }
        }),
    }
}

fn reject_unknown_keys(obj: &serde_json::Map<String, Value>) -> Result<(), String> {
    const ALLOWED: &[&str] = &[
        "action",
        "input_path",
        "out_dir",
        "preset",
        "tier",
        "entity_uri",
        "biosphere_guild",
        "sclerophyll_guild",
        "emit_exr_16bit",
        "emit_open_master_pngs",
        "out_hmc",
    ];
    for key in obj.keys() {
        if !ALLOWED.contains(&key.as_str()) {
            return Err(format!("Unknown field '{key}' in synth_auto_realism request"));
        }
    }
    Ok(())
}

fn opt_str<'a>(obj: &'a serde_json::Map<String, Value>, key: &str) -> Result<Option<&'a str>, String> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(Some(s.as_str())),
        Some(_) => Err(format!("Field '{key}' must be a non-empty string")),
    }
}

/// Fail-closed MCP dispatcher for `synth_auto_realism`.
pub fn dispatch_auto_realism_mcp(args: Value) -> Result<Value, String> {
    let obj = args
        .as_object()
        .ok_or("synth_auto_realism arguments must be a JSON object")?;
    reject_unknown_keys(obj)?;

    let action = opt_str(obj, "action")?.unwrap_or("enrich");
    let preset = match opt_str(obj, "preset")? {
        Some(raw) => RealismArchetype::parse_preset(raw)?,
        None => RealismArchetype::Auto,
    };
    let tier = match opt_str(obj, "tier")? {
        Some(raw) => HardwareDensityTier::parse(raw)?,
        None => HardwareDensityTier::H1,
    };

    match action {
        "list_techniques" => {
            let techniques = technique_catalog();
            Ok(json!({
                "status": "ok",
                "action": "list_techniques",
                "count": techniques.len(),
                "techniques": techniques,
            }))
        }
        "recommend_rig" => {
            let rig = recommend_scene_rig(preset, tier);
            Ok(json!({
                "status": "ok",
                "action": "recommend_rig",
                "rig": rig,
            }))
        }
        "inspect_biosphere" => {
            let slug = opt_str(obj, "entity_uri")?.unwrap_or("");
            let guild = opt_str(obj, "biosphere_guild")?.or(opt_str(obj, "sclerophyll_guild")?);
            let profile = resolve_biosphere_guild_strict(slug, guild)?;
            Ok(json!({
                "status": "ok",
                "action": "inspect_biosphere",
                "matched": profile.is_some(),
                "profile": profile,
            }))
        }
        "inspect_sclerophyll" => {
            let slug = opt_str(obj, "entity_uri")?.unwrap_or("");
            let guild = opt_str(obj, "sclerophyll_guild")?.or(opt_str(obj, "biosphere_guild")?);
            let profile = resolve_sclerophyll_profile_strict(slug, guild)?;
            Ok(json!({
                "status": "ok",
                "action": "inspect_sclerophyll",
                "matched": profile.is_some(),
                "profile": profile,
            }))
        }
        "enrich" => {
            let input_path = PathBuf::from(
                opt_str(obj, "input_path")?.ok_or("Missing required 'input_path' for enrich")?,
            );
            let out_dir = PathBuf::from(
                opt_str(obj, "out_dir")?.ok_or("Missing required 'out_dir' for enrich")?,
            );
            let entity_uri = opt_str(obj, "entity_uri")?.map(str::to_string);
            let sclerophyll_guild = opt_str(obj, "biosphere_guild")?
                .or(opt_str(obj, "sclerophyll_guild")?)
                .map(str::to_string);
            let emit_exr_16bit = match obj.get("emit_exr_16bit") {
                None | Some(Value::Null) => false,
                Some(Value::Bool(b)) => *b,
                Some(_) => return Err("Field 'emit_exr_16bit' must be a boolean".into()),
            };
            let emit_open_master_pngs = match obj.get("emit_open_master_pngs") {
                None | Some(Value::Null) => false,
                Some(Value::Bool(b)) => *b,
                Some(_) => return Err("Field 'emit_open_master_pngs' must be a boolean".into()),
            };
            let out_hmc = opt_str(obj, "out_hmc")?.map(PathBuf::from);
            let report = enrich_10d_file(&AutoRealismOptions {
                input_path,
                out_dir,
                preset,
                tier,
                entity_uri,
                emit_exr_16bit,
                emit_open_master_pngs,
                out_hmc,
                sclerophyll_guild,
            })?;
            Ok(json!({
                "status": "ok",
                "action": "enrich",
                "report": report,
            }))
        }
        other => Err(format!(
            "Unknown synth_auto_realism action '{other}'. Expected 'enrich', 'list_techniques', 'recommend_rig', 'inspect_sclerophyll', or 'inspect_biosphere'."
        )),
    }
}
