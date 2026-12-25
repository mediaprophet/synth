// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! CLI and MCP bridge for `WP-SOTA-22` `H6-Master` arbitrary-topology export
//! (`synth h6-master-export` / `synth_h6_master_export`).

use crate::h6_master_export::{
    export_h6_master_package, plan_h6_master_export, validate_single_filename,
    verify_output_distinct_from_master, verify_qac_spatial_master, ColorimetryProfile,
    H6MasterTopologyRequest, HardingGateMode, QacSpatialExportRequest, TemporalFrameStats,
    TileExrInput,
};
use qualia_mcp::authoring::AuthoringTool;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

use super::{
    ensure_no_overlap, opt_str_field, parse_json_object_file, read_regular_file_bounded,
    require_str_field,
};

const MAX_SPEC_JSON_BYTES: u64 = 128 * 1024 * 1024;
const MAX_QAC_VERIFY_BYTES: u64 = 512 * 1024 * 1024;

pub const H6_EXPORT_USAGE: &str = "\
Usage:
  synth h6-master-export plan --spec <FILE>
  synth h6-master-export export --spec <FILE> [--master <FILE>] [--out-dir <DIR>]
  synth h6-master-export verify-qac --qac <FILE> --expected-master-sha256 <HEX64>";

fn load_spec_value(args: &Value) -> Result<Value, String> {
    match (args.get("spec"), args.get("spec_path")) {
        (Some(inline), None) => {
            if !inline.is_object() {
                return Err("'spec' must be a JSON object".into());
            }
            Ok(inline.clone())
        }
        (None, Some(path_val)) => {
            let p = path_val
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or("'spec_path' must be a non-empty string")?;
            parse_json_object_file(Path::new(p), MAX_SPEC_JSON_BYTES, "spec_path")
        }
        (Some(_), Some(_)) => Err("Provide either 'spec' or 'spec_path', not both".into()),
        (None, None) => Err("Missing required 'spec' object or 'spec_path'".into()),
    }
}

fn parse_harding_mode(val: Option<&Value>) -> Result<HardingGateMode, String> {
    let Some(v) = val else {
        return Ok(HardingGateMode::FailClosed);
    };
    let raw = v
        .as_str()
        .ok_or("'harding_mode' must be a string (FailClosed | DeterministicAttenuate)")?;
    match raw.trim().to_ascii_lowercase().as_str() {
        "failclosed" | "fail_closed" | "fail-closed" => Ok(HardingGateMode::FailClosed),
        "deterministicattenuate" | "deterministic_attenuate" | "deterministic-attenuate" => {
            Ok(HardingGateMode::DeterministicAttenuate)
        }
        other => Err(format!(
            "Invalid harding_mode '{other}'. Expected FailClosed or DeterministicAttenuate."
        )),
    }
}

fn parse_u32_req(obj: &serde_json::Map<String, Value>, key: &str, ctx: &str) -> Result<u32, String> {
    let raw = obj
        .get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("{ctx}: missing or non-integer '{key}'"))?;
    u32::try_from(raw).map_err(|_| format!("{ctx}: '{key}' exceeds u32"))
}

fn parse_f32_finite(val: &Value, ctx: &str) -> Result<f32, String> {
    let raw = val
        .as_f64()
        .ok_or_else(|| format!("{ctx}: expected numeric value"))?;
    let f = raw as f32;
    if !f.is_finite() {
        return Err(format!("{ctx}: value must be finite f32"));
    }
    Ok(f)
}

fn parse_tiles(val: &Value) -> Result<Vec<TileExrInput>, String> {
    let arr = val
        .as_array()
        .ok_or("Export spec missing or non-array 'tiles'")?;
    if arr.is_empty() {
        return Err("Export spec 'tiles' must not be empty".into());
    }
    let mut out = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let ctx = format!("tiles[{idx}]");
        let obj = item
            .as_object()
            .ok_or_else(|| format!("{ctx}: must be a JSON object"))?;
        let tile_id = parse_u32_req(obj, "tile_id", &ctx)?;
        let col = parse_u32_req(obj, "col", &ctx)?;
        let row = parse_u32_req(obj, "row", &ctx)?;
        let width = parse_u32_req(obj, "width", &ctx)?;
        let height = parse_u32_req(obj, "height", &ctx)?;
        if width == 0 || height == 0 {
            return Err(format!("{ctx}: width and height must both be > 0"));
        }
        let expected_pixels = usize::try_from(width)
            .ok()
            .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
            .ok_or_else(|| format!("{ctx}: width*height overflow"))?;
        let px_arr = obj
            .get("linear_rgba")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("{ctx}: missing or non-array 'linear_rgba'"))?;
        if px_arr.len() != expected_pixels {
            return Err(format!(
                "{ctx}: linear_rgba length {} does not match {}x{} ({expected_pixels})",
                px_arr.len(),
                width,
                height
            ));
        }
        let mut linear_rgba = Vec::with_capacity(expected_pixels);
        for (p_idx, p_val) in px_arr.iter().enumerate() {
            let chan = p_val
                .as_array()
                .ok_or_else(|| format!("{ctx}.linear_rgba[{p_idx}]: expected [r,g,b,a]"))?;
            if chan.len() != 4 {
                return Err(format!(
                    "{ctx}.linear_rgba[{p_idx}]: expected 4 channels, got {}",
                    chan.len()
                ));
            }
            linear_rgba.push([
                parse_f32_finite(&chan[0], &format!("{ctx}.linear_rgba[{p_idx}][0]"))?,
                parse_f32_finite(&chan[1], &format!("{ctx}.linear_rgba[{p_idx}][1]"))?,
                parse_f32_finite(&chan[2], &format!("{ctx}.linear_rgba[{p_idx}][2]"))?,
                parse_f32_finite(&chan[3], &format!("{ctx}.linear_rgba[{p_idx}][3]"))?,
            ]);
        }
        out.push(TileExrInput {
            tile_id,
            col,
            row,
            width,
            height,
            linear_rgba,
        });
    }
    Ok(out)
}

fn ensure_out_dir_isolated(master_path: &Path, out_dir: &Path) -> Result<(), String> {
    ensure_no_overlap(master_path, out_dir, "master_path", "out_dir")?;
    verify_output_distinct_from_master(out_dir, master_path)?;
    verify_output_distinct_from_master(&out_dir.join("h6_master.cmaf.json"), master_path)?;
    Ok(())
}

fn execute_plan(spec_val: Value) -> Result<Value, String> {
    let req: H6MasterTopologyRequest = serde_json::from_value(spec_val)
        .map_err(|e| format!("Invalid H6MasterTopologyRequest JSON: {e}"))?;
    let plan = plan_h6_master_export(&req)?;
    Ok(json!({
        "status": "ok",
        "action": "plan",
        "plan": plan,
    }))
}

fn execute_export(
    spec_val: Value,
    master_override: Option<&Path>,
    out_dir_override: Option<&Path>,
) -> Result<Value, String> {
    let obj = spec_val
        .as_object()
        .ok_or("H6 export spec must be a JSON object")?;
    let master_path = match master_override {
        Some(p) => p.to_path_buf(),
        None => PathBuf::from(
            obj.get("master_path")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .ok_or("Missing required 'master_path' (in spec or override flag)")?,
        ),
    };
    let out_dir = match out_dir_override {
        Some(p) => p.to_path_buf(),
        None => PathBuf::from(
            obj.get("out_dir")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .ok_or("Missing required 'out_dir' (in spec or override flag)")?,
        ),
    };
    ensure_out_dir_isolated(&master_path, &out_dir)?;

    let topology_val = obj
        .get("topology")
        .cloned()
        .ok_or("Export spec missing required 'topology' (H6MasterTopologyRequest)")?;
    let topology: H6MasterTopologyRequest = serde_json::from_value(topology_val)
        .map_err(|e| format!("Invalid topology in H6 export spec: {e}"))?;
    let plan = plan_h6_master_export(&topology)?;

    let tiles = parse_tiles(obj.get("tiles").ok_or("Export spec missing required 'tiles'")?)?;
    let temporal_val = obj
        .get("temporal_frames")
        .cloned()
        .unwrap_or_else(|| json!([]));
    let temporal_frames: Vec<TemporalFrameStats> = serde_json::from_value(temporal_val)
        .map_err(|e| format!("Invalid temporal_frames in H6 export spec: {e}"))?;
    let fps_val = obj.get("fps").ok_or("Export spec missing required 'fps'")?;
    let fps = parse_f32_finite(fps_val, "fps")?;
    if fps <= 0.0 {
        return Err("Export spec 'fps' must be > 0".into());
    }
    let harding_mode = parse_harding_mode(obj.get("harding_mode"))?;
    let colorimetry: ColorimetryProfile = match obj.get("colorimetry") {
        Some(v) => serde_json::from_value(v.clone())
            .map_err(|e| format!("Invalid colorimetry profile: {e}"))?,
        None => ColorimetryProfile::default(),
    };

    let qac_owned: Option<(QacSpatialExportRequest, String)> = match obj.get("qac") {
        Some(qval) if !qval.is_null() => {
            let qobj = qval
                .as_object()
                .ok_or("Export spec 'qac' must be an object with 'request' and 'filename'")?;
            let qreq: QacSpatialExportRequest = serde_json::from_value(
                qobj.get("request")
                    .cloned()
                    .ok_or("Export spec 'qac' missing 'request'")?,
            )
            .map_err(|e| format!("Invalid QacSpatialExportRequest: {e}"))?;
            let fname = qobj
                .get("filename")
                .and_then(Value::as_str)
                .ok_or("Export spec 'qac' missing 'filename'")?;
            let safe_name = validate_single_filename(fname)?;
            verify_output_distinct_from_master(&out_dir.join(safe_name), &master_path)?;
            Some((qreq, safe_name.to_string()))
        }
        _ => None,
    };
    let qac_ref = qac_owned.as_ref().map(|(r, n)| (r, n.as_str()));

    let outcome = export_h6_master_package(
        &master_path,
        &plan,
        &tiles,
        &temporal_frames,
        fps,
        harding_mode,
        colorimetry,
        qac_ref,
        &out_dir,
    )?;

    Ok(json!({
        "status": "ok",
        "action": "export",
        "verified_master_sha256_hex": outcome.verified_master_sha256_hex,
        "cmaf_manifest_path": outcome.cmaf_manifest_path.display().to_string(),
        "cmaf_manifest": outcome.cmaf_manifest,
        "qac_report": outcome.qac_report,
        "plan": outcome.plan,
    }))
}

fn execute_verify_qac(qac_path: &Path, expected_master_sha256: &str) -> Result<Value, String> {
    let bytes = read_regular_file_bounded(qac_path, MAX_QAC_VERIFY_BYTES, "qac_path")?;
    let metadata = verify_qac_spatial_master(&bytes, expected_master_sha256)?;
    Ok(json!({
        "status": "ok",
        "action": "verify_qac",
        "qac_path": qac_path.display().to_string(),
        "metadata": metadata,
    }))
}

pub fn h6_master_export_tool() -> AuthoringTool {
    AuthoringTool {
        name: "synth_h6_master_export".into(),
        description: "Plan or export WP-SOTA-22 H6-Master arbitrary-topology lossless 16-bit OpenEXR tile grids with OUT-05 Harding <3 Hz safety, CMAF manifests, and arbitrary-channel .qac HOA/WFS spatial audio verification.".into(),
        input_schema: json!({
            "type": "object",
            "required": ["action"],
            "additionalProperties": false,
            "properties": {
                "action": {"type": "string", "enum": ["plan", "export", "verify_qac", "verify-qac"]},
                "spec": {"type": "object", "description": "Inline H6MasterTopologyRequest (for plan) or export spec object (for export)."},
                "spec_path": {"type": "string", "maxLength": 4096, "description": "Path to JSON spec file (for plan or export)."},
                "master_path": {"type": "string", "maxLength": 4096, "description": "Optional override for immutable Master path (for export)."},
                "out_dir": {"type": "string", "maxLength": 4096, "description": "Optional override for isolated output directory (for export)."},
                "qac_path": {"type": "string", "maxLength": 4096, "description": "Path to .qac spatial master file (for verify_qac)."},
                "expected_master_sha256": {"type": "string", "pattern": "^[0-9a-f]{64}$", "description": "Lowercase 64-hex SHA-256 of expected immutable Master (for verify_qac)."}
            }
        }),
    }
}

pub fn dispatch_h6_master_export_mcp(args: Value) -> Result<Value, String> {
    let action = require_str_field(&args, "action")?;
    match action {
        "plan" => execute_plan(load_spec_value(&args)?),
        "export" => {
            let spec = load_spec_value(&args)?;
            let master_ov = opt_str_field(&args, "master_path")?.map(PathBuf::from);
            let out_ov = opt_str_field(&args, "out_dir")?.map(PathBuf::from);
            execute_export(spec, master_ov.as_deref(), out_ov.as_deref())
        }
        "verify_qac" | "verify-qac" => {
            let qac_path = PathBuf::from(require_str_field(&args, "qac_path")?);
            let expected_sha = require_str_field(&args, "expected_master_sha256")?;
            execute_verify_qac(&qac_path, expected_sha)
        }
        other => Err(format!(
            "Unknown synth_h6_master_export action '{other}'. Expected plan, export, or verify_qac."
        )),
    }
}

fn next_flag_val<'a>(args: &'a [String], i: usize, flag: &str) -> Result<&'a str, String> {
    args.get(i + 1)
        .map(String::as_str)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| format!("{flag} requires a non-empty value"))
}

pub fn run_h6_master_export_cli(args: &[String]) -> Result<(), String> {
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        println!("{H6_EXPORT_USAGE}");
        return Ok(());
    }
    let out = match args[0].as_str() {
        "plan" => {
            if args[1..].iter().any(|a| a == "--help" || a == "-h") {
                println!("{H6_EXPORT_USAGE}");
                return Ok(());
            }
            let mut spec_path = None;
            let mut i = 1usize;
            while i < args.len() {
                match args[i].as_str() {
                    "--spec" => { spec_path = Some(PathBuf::from(next_flag_val(args, i, "--spec")?)); i += 2; }
                    other => return Err(format!("Unknown `synth h6-master-export plan` flag '{other}'.\n{H6_EXPORT_USAGE}")),
                }
            }
            let spec_val = parse_json_object_file(
                &spec_path.ok_or("Missing required --spec <FILE>")?,
                MAX_SPEC_JSON_BYTES,
                "--spec",
            )?;
            execute_plan(spec_val)?
        }
        "export" => {
            if args[1..].iter().any(|a| a == "--help" || a == "-h") {
                println!("{H6_EXPORT_USAGE}");
                return Ok(());
            }
            let (mut spec_path, mut master_ov, mut out_ov) = (None, None, None);
            let mut i = 1usize;
            while i < args.len() {
                match args[i].as_str() {
                    "--spec" => { spec_path = Some(PathBuf::from(next_flag_val(args, i, "--spec")?)); i += 2; }
                    "--master" => { master_ov = Some(PathBuf::from(next_flag_val(args, i, "--master")?)); i += 2; }
                    "--out-dir" => { out_ov = Some(PathBuf::from(next_flag_val(args, i, "--out-dir")?)); i += 2; }
                    other => return Err(format!("Unknown `synth h6-master-export export` flag '{other}'.\n{H6_EXPORT_USAGE}")),
                }
            }
            let spec_val = parse_json_object_file(
                &spec_path.ok_or("Missing required --spec <FILE>")?,
                MAX_SPEC_JSON_BYTES,
                "--spec",
            )?;
            execute_export(spec_val, master_ov.as_deref(), out_ov.as_deref())?
        }
        "verify-qac" | "verify_qac" => {
            if args[1..].iter().any(|a| a == "--help" || a == "-h") {
                println!("{H6_EXPORT_USAGE}");
                return Ok(());
            }
            let (mut qac_path, mut expected_sha) = (None, None);
            let mut i = 1usize;
            while i < args.len() {
                match args[i].as_str() {
                    "--qac" => { qac_path = Some(PathBuf::from(next_flag_val(args, i, "--qac")?)); i += 2; }
                    "--expected-master-sha256" => { expected_sha = Some(next_flag_val(args, i, "--expected-master-sha256")?.to_string()); i += 2; }
                    other => return Err(format!("Unknown `synth h6-master-export verify-qac` flag '{other}'.\n{H6_EXPORT_USAGE}")),
                }
            }
            execute_verify_qac(
                &qac_path.ok_or("Missing required --qac <FILE>")?,
                &expected_sha.ok_or("Missing required --expected-master-sha256 <HEX64>")?,
            )?
        }
        other => {
            return Err(format!(
                "Unknown `synth h6-master-export` subcommand '{other}'.\n{H6_EXPORT_USAGE}"
            ));
        }
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?
    );
    Ok(())
}
