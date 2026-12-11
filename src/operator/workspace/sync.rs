//! Client MCP config synchronization and `synth workspace` CLI handler.
//!
//! Copyright (c) 2026 Timothy Charles Holborn
//! License: CC BY-NC-ND 4.0 (https://creativecommons.org/licenses/by-nc-nd/4.0/)

use super::{dispatch, user_home_dir, WorkspaceArg};
use serde_json::{json, Value};
use std::{fs, path::Path};

const CLI_USAGE: &str = "\
Usage:
  synth workspace [status]
  synth workspace set-root <OUTPUT_DIR> [--input-root <INPUT_DIR>] [--keep-runs <N>] [--no-redirect-legacy] [--sync-clients]
  synth workspace list-projects
  synth workspace new-run --project <SLUG> [--run-id <ID>] [--root <OUTPUT_DIR>]
  synth workspace clean [--dir <TARGET_DIR>] [--include-dxf] [--keep-runs <N>] [--apply]
  synth workspace relocate [--from <LEGACY_PRODUCTION_DIR>] [--to <OUTPUT_DIR>] [--no-purge] [--no-dxf] [--apply]

Notes:
  - `clean` and `relocate` run in dry-run mode unless `--apply` is passed.
  - `.synth/` (secrets, bookmarks, jobs, GPU config) and `projects/<slug>/staged/` are always protected.";

pub fn sync_client_configs(output_root: &Path, input_root: Option<&Path>) -> Vec<Value> {
    let mut updated = Vec::new();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out_str = output_root.display().to_string();
    let mut json_candidates = vec![
        repo.join(".agents").join("mcp_config.json"),
        repo.join("vendor")
            .join("codex")
            .join("synth-qualia.mcp_config.json"),
    ];
    if let Some(home) = user_home_dir() {
        json_candidates.push(home.join(".gemini").join("config").join("mcp_config.json"));
    }
    for jpath in json_candidates {
        if let Ok(raw) = fs::read_to_string(&jpath) {
            if let Ok(mut doc) = serde_json::from_str::<Value>(&raw) {
                let mut touched = false;
                if let Some(env_obj) = doc
                    .pointer_mut("/mcpServers/synth/env")
                    .and_then(Value::as_object_mut)
                {
                    env_obj.insert("SYNTH_OUTPUT_ROOT".into(), Value::String(out_str.clone()));
                    if let Some(ir) = input_root {
                        env_obj.insert(
                            "SYNTH_INPUT_ROOT".into(),
                            Value::String(ir.display().to_string()),
                        );
                    }
                    touched = true;
                }
                if touched {
                    if let Ok(bytes) = serde_json::to_vec_pretty(&doc) {
                        let ok = fs::write(&jpath, bytes).is_ok();
                        updated.push(json!({ "file": jpath.display().to_string(), "updated": ok }));
                    }
                }
            }
        }
    }
    for tpath in [
        repo.join(".grok").join("config.toml"),
        repo.join("vendor").join("grok").join("config.toml"),
        repo.join("vendor").join("grok").join("mcp.toml"),
    ] {
        if let Ok(raw) = fs::read_to_string(&tpath) {
            let escaped = out_str.replace('\\', "\\\\");
            let mut lines_out = Vec::new();
            let mut changed = false;
            for line in raw.lines() {
                if line.trim_start().starts_with("SYNTH_OUTPUT_ROOT") && line.contains('=') {
                    let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
                    lines_out.push(format!("{indent}SYNTH_OUTPUT_ROOT = \"{escaped}\""));
                    changed = true;
                } else {
                    lines_out.push(line.to_owned());
                }
            }
            if changed {
                let ok = fs::write(&tpath, lines_out.join("\n") + "\n").is_ok();
                updated.push(json!({ "file": tpath.display().to_string(), "updated": ok }));
            }
        }
    }
    updated
}

pub fn run_cli(args: &[String]) -> Result<(), String> {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{CLI_USAGE}");
        return Ok(());
    }
    let sub = args.first().map(String::as_str).unwrap_or("status");
    let mut req = WorkspaceArg::default();
    match sub {
        "status" => {
            req.action = Some("status".into());
        }
        "list-projects" | "projects" => {
            req.action = Some("list_projects".into());
        }
        "set-root" | "set_root" => {
            req.action = Some("set_root".into());
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--out" | "--output-root" if i + 1 < args.len() => {
                        req.output_root = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--input-root" if i + 1 < args.len() => {
                        req.input_root = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--keep-runs" if i + 1 < args.len() => {
                        req.default_keep_runs_per_project = Some(
                            args[i + 1]
                                .parse::<usize>()
                                .map_err(|_| "--keep-runs must be a non-negative integer")?,
                        );
                        i += 2;
                    }
                    "--no-redirect-legacy" => {
                        req.redirect_legacy_repo_production = Some(false);
                        i += 1;
                    }
                    "--redirect-legacy" => {
                        req.redirect_legacy_repo_production = Some(true);
                        i += 1;
                    }
                    "--sync-clients" => {
                        req.sync_clients = Some(true);
                        i += 1;
                    }
                    positional if !positional.starts_with("--") && req.output_root.is_none() => {
                        req.output_root = Some(positional.to_owned());
                        i += 1;
                    }
                    other => return Err(format!("Unknown `synth workspace set-root` argument `{other}`\n{CLI_USAGE}")),
                }
            }
        }
        "new-run" | "new_run" => {
            req.action = Some("new_run".into());
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--project" if i + 1 < args.len() => {
                        req.project = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--run-id" if i + 1 < args.len() => {
                        req.run_id = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--root" | "--output-root" if i + 1 < args.len() => {
                        req.output_root = Some(args[i + 1].clone());
                        i += 2;
                    }
                    positional if !positional.starts_with("--") && req.project.is_none() => {
                        req.project = Some(positional.to_owned());
                        i += 1;
                    }
                    other => return Err(format!("Unknown `synth workspace new-run` argument `{other}`\n{CLI_USAGE}")),
                }
            }
        }
        "clean" | "gc" => {
            req.action = Some("clean".into());
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--dir" | "--target-dir" if i + 1 < args.len() => {
                        req.target_dir = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--include-dxf" => {
                        req.include_dxf = Some(true);
                        i += 1;
                    }
                    "--keep-runs" if i + 1 < args.len() => {
                        req.keep_latest_runs = Some(
                            args[i + 1]
                                .parse::<usize>()
                                .map_err(|_| "--keep-runs must be a non-negative integer")?,
                        );
                        i += 2;
                    }
                    "--no-browser-profiles" => {
                        req.include_browser_profiles = Some(false);
                        i += 1;
                    }
                    "--no-embedded-builds" => {
                        req.include_embedded_builds = Some(false);
                        i += 1;
                    }
                    "--no-temp-scratch" => {
                        req.include_temp_scratch = Some(false);
                        i += 1;
                    }
                    "--apply" => {
                        req.apply = Some(true);
                        i += 1;
                    }
                    "--dry-run" => {
                        req.apply = Some(false);
                        i += 1;
                    }
                    other => return Err(format!("Unknown `synth workspace clean` argument `{other}`\n{CLI_USAGE}")),
                }
            }
        }
        "relocate" => {
            req.action = Some("relocate".into());
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--from" if i + 1 < args.len() => {
                        req.from_dir = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--to" | "--output-root" if i + 1 < args.len() => {
                        req.output_root = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--no-purge" => {
                        req.purge_garbage_first = Some(false);
                        i += 1;
                    }
                    "--no-dxf" => {
                        req.include_dxf = Some(false);
                        i += 1;
                    }
                    "--apply" => {
                        req.apply = Some(true);
                        i += 1;
                    }
                    "--dry-run" => {
                        req.apply = Some(false);
                        i += 1;
                    }
                    other => return Err(format!("Unknown `synth workspace relocate` argument `{other}`\n{CLI_USAGE}")),
                }
            }
        }
        other => return Err(format!("Unknown `synth workspace` subcommand `{other}`\n{CLI_USAGE}")),
    }
    let out = dispatch(req)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?
    );
    Ok(())
}
