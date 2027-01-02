// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

pub(super) fn run_gpu_cli(args: &[String]) -> Result<(), String> {
    let mut cfg = crate::session_admission::load_gpu_selection_config();
    let mut modified = false;
    let mut parse_err: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "list" | "status" => {
                i += 1;
            }
            "set" => {
                i += 1;
            }
            "--prefer" | "--preference" if i + 1 < args.len() => {
                cfg.preference = args[i + 1].clone();
                modified = true;
                i += 2;
            }
            "--backend" if i + 1 < args.len() => {
                cfg.backend = args[i + 1].clone();
                modified = true;
                i += 2;
            }
            "--adapter" | "--name" if i + 1 < args.len() => {
                let v = args[i + 1].trim().to_string();
                cfg.adapter_name_filter = if v.is_empty() || v == "none" {
                    None
                } else {
                    Some(v)
                };
                modified = true;
                i += 2;
            }
            "--reject-igpu" => {
                cfg.reject_igpu = true;
                modified = true;
                i += 1;
            }
            "--allow-igpu" => {
                cfg.reject_igpu = false;
                if cfg.preference == "discrete-only" {
                    cfg.preference = "discrete".into();
                }
                modified = true;
                i += 1;
            }
            other => {
                parse_err = Some(format!(
                    "unknown `synth gpu` option `{other}` (Usage: synth gpu [list|set] [--prefer discrete-only|discrete|integrated|name:<gpu>] [--backend vulkan|cuda|dx12|metal|gl|auto] [--adapter <name>] [--reject-igpu|--allow-igpu])"
                ));
                break;
            }
        }
    }
    let res = if let Some(err) = parse_err {
        Err(err)
    } else if modified {
        crate::session_admission::save_and_apply_gpu_selection_config(cfg)
    } else {
        Ok(crate::session_admission::detect_runtime_and_gpu_profile(None))
    };
    res.map(|rep| println!("{}", serde_json::to_string_pretty(&rep).unwrap()))
}

pub(super) fn run_validate_model_cli(args: &[String]) -> Result<(), String> {
    if args.get(1..).is_some_and(|rest| rest.iter().any(|a| a == "--help" || a == "-h")) {
        println!("Usage: synth validate-model [--class <CLASS>] [--asset <FILE.10d>]\n  Run computational model form validation (REQ-8.1).");
        return Ok(());
    }
    let mut subject = "VascularPlant".to_string();
    let mut asset_path = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--class" if i + 1 < args.len() => {
                subject = args[i + 1].clone();
                i += 2;
            }
            "--asset" if i + 1 < args.len() => {
                asset_path = Some(args[i + 1].clone());
                i += 2;
            }
            _ => i += 1,
        }
    }
    crate::model_validation::validate_computational_model_form(serde_json::json!({
        "subject_class": subject,
        "asset_10d_path": asset_path
    }))
    .map(|rep| println!("{}", serde_json::to_string_pretty(&rep).unwrap()))
}

pub(super) fn run_convert_3d_cli(args: &[String]) -> Result<(), String> {
    if args.get(1..).is_some_and(|rest| rest.iter().any(|a| a == "--help" || a == "-h")) {
        println!("Usage: synth convert-3d --source <FILE> --out <DIR> --license <SPDX> --attribution <NOTICE> [--creator <NAME>] [--uri <URI>] [--quality-profile <PROFILE>] [--emit-open-master]");
        return Ok(());
    }
    let mut src = None;
    let mut out = None;
    let mut license = None;
    let mut creator = "Timothy Charles Holborn".to_string();
    let mut notice = None;
    let mut uri = "urn:qualia:converted:asset".to_string();
    let mut quality_profile: Option<String> = None;
    let mut emit_open_master = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--source" if i + 1 < args.len() => { src = Some(args[i + 1].clone()); i += 2; }
            "--out" if i + 1 < args.len() => { out = Some(args[i + 1].clone()); i += 2; }
            "--license" if i + 1 < args.len() => { license = Some(args[i + 1].clone()); i += 2; }
            "--creator" if i + 1 < args.len() => { creator = args[i + 1].clone(); i += 2; }
            "--attribution" if i + 1 < args.len() => { notice = Some(args[i + 1].clone()); i += 2; }
            "--uri" if i + 1 < args.len() => { uri = args[i + 1].clone(); i += 2; }
            "--quality-profile" if i + 1 < args.len() => { quality_profile = Some(args[i + 1].clone()); i += 2; }
            "--emit-open-master" => { emit_open_master = true; i += 1; }
            _ => i += 1,
        }
    }
    crate::model_validation::convert_3d_scene_or_asset_cli_or_mcp(serde_json::json!({
        "source_path": src,
        "out_dir": out,
        "spdx_license": license,
        "creator": creator,
        "attribution_notice": notice,
        "asset_uri": uri,
        "quality_profile": quality_profile,
        "emit_open_master_manifest": emit_open_master
    }))
    .map(|rep| println!("{}", serde_json::to_string_pretty(&rep).unwrap()))
}

pub(super) fn run_serve_cli(args: &[String]) -> Result<(), String> {
    let mut port: Option<u16> = None;
    let mut open_browser = false;
    let mut project: Option<std::path::PathBuf> = None;
    let mut idx = 1;
    let mut parse_err: Option<String> = None;
    while idx < args.len() {
        match args[idx].as_str() {
            "--open" => {
                open_browser = true;
                idx += 1;
            }
            "--port" => {
                if let Some(p_str) = args.get(idx + 1) {
                    match p_str.parse::<u16>() {
                        Ok(p) => port = Some(p),
                        Err(_) => {
                            parse_err = Some(format!("Invalid --port value: {p_str}"));
                            break;
                        }
                    }
                    idx += 2;
                } else {
                    parse_err = Some(
                        "Usage: synth serve [--port PORT] [--open] [--project DIR]".to_owned(),
                    );
                    break;
                }
            }
            "--project" => {
                if let Some(p) = args.get(idx + 1) {
                    project = Some(std::path::PathBuf::from(p));
                    idx += 2;
                } else {
                    parse_err = Some(
                        "Usage: synth serve [--port PORT] [--open] [--project DIR]".to_owned(),
                    );
                    break;
                }
            }
            other => {
                parse_err = Some(format!(
                    "Unknown `synth serve` flag `{other}` (Usage: synth serve [--port PORT] [--open] [--project DIR])"
                ));
                break;
            }
        }
    }
    if let Some(err) = parse_err {
        Err(err)
    } else {
        crate::project::attach(project).and_then(|_| {
            crate::web_server::serve_blocking(port, open_browser)
        })
    }
}
