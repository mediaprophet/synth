// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde_json::Value;
use std::path::{Path, PathBuf};

use super::{
    apply_artifact, keygen, sign_artifact, upgrade_latest_in, verify_artifact, UpdateArg,
};

pub fn dispatch(arg: UpdateArg) -> Result<Value, String> {
    let action = arg.action.as_deref().unwrap_or("check").to_ascii_lowercase();
    match action.as_str() {
        "check" => Ok(super::super::update_status(true)),
        "upgrade" => upgrade_latest_in(arg.dest.as_deref().map(Path::new)),
        "verify" => {
            let path = arg
                .artifact
                .as_deref()
                .ok_or("verify requires artifact=PATH")?;
            verify_artifact(Path::new(path), arg.sig.as_deref().map(Path::new))
        }
        "apply" => {
            let path = arg
                .artifact
                .as_deref()
                .ok_or("apply requires artifact=PATH")?;
            apply_artifact(
                Path::new(path),
                arg.sig.as_deref().map(Path::new),
                arg.dest.as_deref().map(Path::new),
            )
        }
        "sign" | "keygen" => Err(
            "sign and keygen stay on the CLI (`synth update sign` / `synth update keygen`) so the seed is not passed through MCP"
                .into(),
        ),
        other => Err(format!(
            "unknown update action `{other}` (check, upgrade, verify, apply)"
        )),
    }
}

/// `synth update check|upgrade|verify|apply|sign|keygen`
pub fn run_cli(args: &[String]) -> Result<(), String> {
    let action = args.first().map(String::as_str).unwrap_or("check");
    let mut artifact: Option<PathBuf> = None;
    let mut sig: Option<PathBuf> = None;
    let mut seed_file: Option<PathBuf> = None;
    let mut dest: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut force = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--artifact" => {
                i += 1;
                artifact = Some(PathBuf::from(
                    args.get(i).ok_or("Usage: synth update … --artifact PATH")?,
                ));
            }
            "--sig" => {
                i += 1;
                sig = Some(PathBuf::from(
                    args.get(i).ok_or("Usage: synth update … --sig PATH")?,
                ));
            }
            "--seed-file" => {
                i += 1;
                seed_file = Some(PathBuf::from(
                    args.get(i).ok_or("Usage: synth update sign --seed-file PATH")?,
                ));
            }
            "--dest" => {
                i += 1;
                dest = Some(PathBuf::from(
                    args.get(i).ok_or("Usage: synth update apply --dest DIR")?,
                ));
            }
            "--out" => {
                i += 1;
                out = Some(PathBuf::from(
                    args.get(i).ok_or("Usage: synth update keygen --out DIR")?,
                ));
            }
            "--force" => force = true,
            other => return Err(format!("Unknown `synth update` flag `{other}`")),
        }
        i += 1;
    }
    let payload = match action {
        "check" | "--help" | "help" => {
            if action != "check" {
                println!(
                    "Usage:\n  synth update check\n  synth update upgrade\n  synth update verify --artifact FILE [--sig FILE.sig]\n  synth update apply --artifact FILE [--sig FILE.sig] [--dest DIR]\n  synth update sign --artifact FILE [--seed-file PATH]\n  synth update keygen [--out DIR] [--force]"
                );
                return Ok(());
            }
            super::super::update_status(true)
        }
        "upgrade" => upgrade_latest_in(dest.as_deref())?,
        "verify" => {
            let path = artifact.ok_or("Usage: synth update verify --artifact FILE")?;
            verify_artifact(&path, sig.as_deref())?
        }
        "apply" => {
            let path = artifact.ok_or("Usage: synth update apply --artifact FILE")?;
            apply_artifact(&path, sig.as_deref(), dest.as_deref())?
        }
        "sign" => {
            let path = artifact.ok_or("Usage: synth update sign --artifact FILE")?;
            sign_artifact(&path, seed_file.as_deref())?
        }
        "keygen" => keygen(out.as_deref(), force)?,
        other => {
            return Err(format!(
                "Unknown `synth update` action `{other}` (check, upgrade, verify, apply, sign, keygen)"
            ))
        }
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?
    );
    Ok(())
}
