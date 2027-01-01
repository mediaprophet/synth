// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! Unified CLI and MCP bridges for Synth v0.0.41.36 pipelines:
//! `synth_qprod`, `synth_cook_dag`, `synth_upgrade_assets`, `synth_build_cotter_watercourse`,
//! `synth_burst_offload`, `synth_h6_master_export`, `synth_hero_materials`, and `synth_auto_realism`.

pub mod burst_cli_mcp;
pub mod h6_export_cli_mcp;
pub mod hero_materials_cli_mcp;
pub mod q42_cascaded_bridge;

#[cfg(test)]
mod tests;

pub use burst_cli_mcp::{
    burst_offload_tool, dispatch_burst_offload_mcp, run_burst_offload_cli, BURST_OFFLOAD_USAGE,
};
pub use h6_export_cli_mcp::{
    dispatch_h6_master_export_mcp, h6_master_export_tool, run_h6_master_export_cli,
    H6_EXPORT_USAGE,
};
pub use hero_materials_cli_mcp::{
    dispatch_hero_materials_mcp, hero_materials_tool, run_hero_materials_cli, HERO_MATERIALS_USAGE,
};

use crate::production::svt_cook::{
    cook_hmc_dag_from_path, run_cook_dag_slim_for_mcp, HmcDagCookRequest,
};
use crate::upgrade_assets::discover::{paths_overlap, sha256_hex};
use crate::upgrade_assets::{
    parse_subject_domain, run_upgrade_assets_with_backend, validate_args_path_isolation,
    DryRunInspectBackend, LiveAssetUpgradeBackend, UpgradeAssetsArgs,
};
use asset_production_vibe::cotter_watercourse::build_cotter_river_water_hmc;
use asset_production_vibe::hmc_toc_metadata::decode_hmc_entry_meta;
use asset_production_vibe::m64_domain_emitters::catchment_strata::{
    build_cotter_bend_catchment_m64, CotterCatchmentM64Config,
};
use asset_production_vibe::m64_domain_emitters::{validate_domain_m64_bytes, M64EntityDomain};
use asset_production_vibe::svt_dag_recipe::HardwareDensityTier;
use qualia_core_db::bundle::BundleReader;
use qualia_mcp::authoring::{AuthoringTool, ToolError};
use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MAX_COTTER_OPT_INPUT_BYTES: u64 = 64 * 1024 * 1024;

pub(crate) fn ensure_no_overlap(a: &Path, b: &Path, la: &str, lb: &str) -> Result<(), String> {
    if a.as_os_str().is_empty() || b.as_os_str().is_empty() {
        return Err(format!("{la} and {lb} must be non-empty paths"));
    }
    if paths_overlap(a, b) {
        return Err(format!(
            "Refusing overlapping paths: {lb} ('{}') must not equal, sit inside, or enclose {la} ('{}')",
            b.display(), a.display()
        ));
    }
    Ok(())
}

pub(crate) fn ensure_create_only_new(path: &Path, label: &str) -> Result<(), String> {
    if path.as_os_str().is_empty() || path.file_name().is_none() {
        return Err(format!("{label} must be a valid file path"));
    }
    if fs::symlink_metadata(path).is_ok() {
        return Err(format!("Refusing to overwrite existing {label}: '{}'", path.display()));
    }
    Ok(())
}

pub(crate) fn write_create_only(path: &Path, bytes: &[u8]) -> Result<(), String> {
    ensure_create_only_new(path, "output file")?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating output dir '{}': {e}", parent.display()))?;
    }
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)
        .map_err(|e| format!("Refusing to write output '{}': {e}", path.display()))?;
    file.write_all(bytes).and_then(|_| file.sync_all())
        .map_err(|e| format!("Failed writing output '{}': {e}", path.display()))
}

pub(crate) fn read_regular_file_bounded(path: &Path, max_bytes: u64, label: &str) -> Result<Vec<u8>, String> {
    let meta = fs::symlink_metadata(path)
        .map_err(|e| format!("Failed accessing {label} '{}': {e}", path.display()))?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err(format!("{label} '{}' must be a regular non-symlink file", path.display()));
    }
    if meta.len() > max_bytes {
        return Err(format!("{label} '{}' is {} bytes; exceeds limit of {max_bytes} bytes", path.display(), meta.len()));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|e| format!("Failed opening {label} '{}': {e}", path.display()))?
        .take(max_bytes + 1).read_to_end(&mut bytes)
        .map_err(|e| format!("Failed reading {label} '{}': {e}", path.display()))?;
    if bytes.len() as u64 > max_bytes {
        return Err(format!("{label} '{}' exceeded limit of {max_bytes} bytes while reading", path.display()));
    }
    Ok(bytes)
}

pub(crate) fn parse_json_object_file(path: &Path, max_bytes: u64, label: &str) -> Result<Value, String> {
    let bytes = read_regular_file_bounded(path, max_bytes, label)?;
    let val: Value = serde_json::from_slice(&bytes)
        .map_err(|e| format!("Invalid JSON in {label} '{}': {e}", path.display()))?;
    if !val.is_object() {
        return Err(format!("{label} '{}' must contain a JSON object", path.display()));
    }
    Ok(val)
}

pub(crate) fn require_str_field<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key).and_then(Value::as_str).filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("Missing required non-empty string field '{key}'"))
}

pub(crate) fn opt_str_field<'a>(args: &'a Value, key: &str) -> Result<Option<&'a str>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_str().filter(|s| !s.trim().is_empty()).map(Some)
            .ok_or_else(|| format!("Field '{key}' must be a non-empty string")),
    }
}

pub(crate) fn opt_bool_field(args: &Value, key: &str) -> Result<Option<bool>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_bool().map(Some).ok_or_else(|| format!("Field '{key}' must be a boolean")),
    }
}

pub(crate) fn parse_opt_u32_field(args: &Value, key: &str) -> Result<Option<u32>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let raw = v.as_u64().ok_or_else(|| format!("Field '{key}' must be a non-negative integer"))?;
            u32::try_from(raw).map(Some).map_err(|_| format!("Field '{key}' exceeds u32 range"))
        }
    }
}

fn dispatch_cook_dag_mcp(args: Value) -> Result<Value, String> {
    let hmc_path = PathBuf::from(require_str_field(&args, "hmc_path")?);
    let tier = HardwareDensityTier::parse(require_str_field(&args, "tier")?)?;
    let emit_ktx2_base_res = parse_opt_u32_field(&args, "emit_ktx2_base_res")?;
    let emit_exr_16bit = opt_bool_field(&args, "emit_exr_16bit")?.unwrap_or(false);
    let slim_runtime = opt_bool_field(&args, "slim_runtime")?.unwrap_or(false);
    let emit_open_master = opt_bool_field(&args, "emit_open_master_manifest")?.unwrap_or(true);
    let master_10d_path = opt_str_field(&args, "master_10d_path")?.map(PathBuf::from);
    let asset_uri = opt_str_field(&args, "asset_uri")?
        .unwrap_or("https://ns.civics.au/qualiadb/assets/cook-dag");
    let out_dir = opt_str_field(&args, "out_dir")?.map(PathBuf::from);
    if (emit_ktx2_base_res.is_some() || emit_exr_16bit || slim_runtime) && out_dir.is_none() {
        return Err("'emit_ktx2_base_res', 'emit_exr_16bit', and 'slim_runtime' require 'out_dir'".into());
    }
    if let Some(ref od) = out_dir {
        ensure_no_overlap(&hmc_path, od, "hmc_path", "out_dir")?;
        if let Some(ref m10d) = master_10d_path {
            ensure_no_overlap(m10d, od, "master_10d_path", "out_dir")?;
        }
    }
    let slim_reports = if slim_runtime {
        let od = out_dir.as_deref().ok_or("'slim_runtime' requires 'out_dir'")?;
        run_cook_dag_slim_for_mcp(&hmc_path, master_10d_path.as_deref(), od, asset_uri, emit_open_master)?
    } else {
        Vec::new()
    };
    let mut outcome = cook_hmc_dag_from_path(&hmc_path, &HmcDagCookRequest {
        tier,
        dag_sha256: opt_str_field(&args, "dag_sha256")?.map(str::to_string),
        mip: parse_opt_u32_field(&args, "mip")?.unwrap_or(0),
        tile_x: parse_opt_u32_field(&args, "tile_x")?.unwrap_or(0),
        tile_y: parse_opt_u32_field(&args, "tile_y")?.unwrap_or(0),
        tile_size: parse_opt_u32_field(&args, "tile_size")?.unwrap_or(tier.default_tile_size()),
        udim_u: parse_opt_u32_field(&args, "udim_u")?.unwrap_or(0),
        udim_v: parse_opt_u32_field(&args, "udim_v")?.unwrap_or(0),
        emit_ktx2_base_res,
        emit_exr_16bit,
        out_dir,
    })?;
    for sr in &slim_reports {
        outcome.written_cache_files.push(sr.runtime_10d_path.clone());
        outcome.written_cache_files.push(sr.offline_master_path.clone());
        if let Some(mp) = &sr.open_master_manifest_path {
            outcome.written_cache_files.push(mp.clone());
        }
    }
    Ok(json!({
        "status": "ok",
        "master_hmc_sha256_before": outcome.master_hmc_sha256_before,
        "master_hmc_sha256_after": outcome.master_hmc_sha256_after,
        "master_unchanged": outcome.master_hmc_sha256_before == outcome.master_hmc_sha256_after,
        "dag_sha256": outcome.dag_sha256,
        "tier": outcome.tier.as_str(),
        "tier_profile": outcome.tier.tier_profile(),
        "target_resolution": outcome.target_resolution,
        "tile_width": outcome.tile.width,
        "tile_height": outcome.tile.height,
        "mip": outcome.tile.mip,
        "albedo_gradient_rms": outcome.albedo_gradient_rms,
        "high_freq_laplacian_energy": outcome.high_freq_laplacian_energy,
        "slim_runtime_reports": slim_reports,
        "written_cache_files": outcome.written_cache_files.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
    }))
}

fn dispatch_upgrade_assets_mcp(args: Value) -> Result<Value, String> {
    let root = PathBuf::from(require_str_field(&args, "root")?);
    let dry_run = opt_bool_field(&args, "dry_run")?.unwrap_or(true);
    let subject_domain = match opt_str_field(&args, "subject_domain")? {
        Some(raw) => parse_subject_domain(raw)?,
        None => asset_production_vibe::asset_upgrader::ManifestSubjectDomain::LivingTaxon,
    };
    let exclude_globs: Vec<String> = match args.get("exclude_globs") {
        None | Some(Value::Null) => Vec::new(),
        Some(v) => v.as_array().ok_or("'exclude_globs' must be an array of strings")?
            .iter().enumerate()
            .map(|(i, item)| item.as_str().map(str::to_string).ok_or_else(|| format!("exclude_globs[{i}] must be a string")))
            .collect::<Result<Vec<_>, _>>()?,
    };
    let parsed = UpgradeAssetsArgs {
        root, dry_run, subject_domain,
        archive_dir: opt_str_field(&args, "archive_dir")?.map(PathBuf::from),
        exclude_globs,
        report_json: opt_str_field(&args, "report_json")?.map(PathBuf::from),
        max_index_bytes: crate::production::DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES,
    };
    validate_args_path_isolation(&parsed)?;
    let summary = if parsed.dry_run {
        run_upgrade_assets_with_backend(&parsed, &DryRunInspectBackend)?
    } else {
        let backend = LiveAssetUpgradeBackend { subject_domain: parsed.subject_domain, ..LiveAssetUpgradeBackend::default() };
        run_upgrade_assets_with_backend(&parsed, &backend)?
    };
    serde_json::to_value(&summary).map_err(|e| format!("Failed serializing RepoMigrationSummary: {e}"))
}

fn dispatch_build_cotter_watercourse_mcp(args: Value) -> Result<Value, String> {
    let out_hmc = PathBuf::from(require_str_field(&args, "out_hmc")?);
    let out_catchment_m64 = opt_str_field(&args, "out_catchment_m64")?.map(PathBuf::from);
    let hydrology_q42 = opt_str_field(&args, "hydrology_q42")?.map(PathBuf::from);
    let water_optics_emf = opt_str_field(&args, "water_optics_emf")?.map(PathBuf::from);
    let chunks_per_axis = parse_opt_u32_field(&args, "chunks_per_axis")?.unwrap_or(1) as usize;
    if !(1..=16).contains(&chunks_per_axis) {
        return Err(format!("Field 'chunks_per_axis' ({chunks_per_axis}) must be within 1..=16"));
    }
    if let Some(ref m64_path) = out_catchment_m64 {
        ensure_no_overlap(&out_hmc, m64_path, "out_hmc", "out_catchment_m64")?;
        ensure_create_only_new(m64_path, "out_catchment_m64")?;
    }
    ensure_create_only_new(&out_hmc, "out_hmc")?;
    for (label, inp) in [("hydrology_q42", hydrology_q42.as_deref()), ("water_optics_emf", water_optics_emf.as_deref())] {
        if let Some(ip) = inp {
            ensure_no_overlap(ip, &out_hmc, label, "out_hmc")?;
            if let Some(ref m64_path) = out_catchment_m64 {
                ensure_no_overlap(ip, m64_path, label, "out_catchment_m64")?;
            }
        }
    }
    let q42_bytes = hydrology_q42.as_deref()
        .map(|p| read_regular_file_bounded(p, MAX_COTTER_OPT_INPUT_BYTES, "hydrology_q42")).transpose()?;
    let emf_bytes = water_optics_emf.as_deref()
        .map(|p| read_regular_file_bounded(p, MAX_COTTER_OPT_INPUT_BYTES, "water_optics_emf")).transpose()?;

    let hmc_bytes = build_cotter_river_water_hmc(q42_bytes.as_deref(), emf_bytes.as_deref())?;
    let reader = BundleReader::parse(&hmc_bytes)
        .map_err(|e| format!("Generated Cotter River .hmc failed BundleReader verification: {e}"))?;
    if !reader.is_page_aligned_4096() {
        return Err("Generated Cotter River .hmc missing 4096-byte page alignment".into());
    }
    let water_entry = reader.entry("geometry/water-surface.10d")
        .ok_or("Generated Cotter River .hmc missing geometry/water-surface.10d")?;
    let toc_meta = water_entry.meta.as_deref()
        .ok_or_else(|| "Generated Cotter River .hmc missing CBOR TOC BundleEntry.meta".to_string())
        .and_then(decode_hmc_entry_meta)?;
    if toc_meta.inline_envelope.is_none() {
        return Err("Generated Cotter River .hmc missing TOC inline_envelope".into());
    }
    let catchment_built = if out_catchment_m64.is_some() {
        let m64_bytes = build_cotter_bend_catchment_m64(&CotterCatchmentM64Config {
            chunks_per_axis, ..CotterCatchmentM64Config::default()
        })?;
        let summary = validate_domain_m64_bytes(&m64_bytes, Some(M64EntityDomain::GeologicalTerrain))?;
        Some((m64_bytes, summary))
    } else {
        None
    };

    write_create_only(&out_hmc, &hmc_bytes)?;
    let catchment_report = match (out_catchment_m64, catchment_built) {
        (Some(m64_path), Some((m64_bytes, summary))) => {
            write_create_only(&m64_path, &m64_bytes)?;
            json!({
                "path": m64_path.display().to_string(),
                "bytes": m64_bytes.len(),
                "sha256": sha256_hex(&m64_bytes),
                "chunk_count": summary.chunk_count,
                "total_records": summary.total_records,
                "chunk_record_mode": summary.chunk_record_mode,
                "elevation_datum_ahd_m": summary.elevation_datum[0],
                "spatial_origin_lat_lon": summary.spatial_origin,
            })
        }
        _ => Value::Null,
    };
    Ok(json!({
        "schema": "qualia.synth.cotter-watercourse/v1",
        "status": "ok",
        "hmc_path": out_hmc.display().to_string(),
        "hmc_bytes": hmc_bytes.len(),
        "hmc_sha256": sha256_hex(&hmc_bytes),
        "reach_z_range_m": [-305.0, 305.0],
        "bank_skirt_tuck_m": 0.8,
        "inline_envelope": toc_meta.inline_envelope,
        "catchment_m64": catchment_report,
    }))
}

pub fn pipeline_mcp_tools() -> Vec<AuthoringTool> {
    vec![
        AuthoringTool {
            name: "synth_qprod".into(),
            description: "Manage the 9-stage v1.9 qprod:* production pipeline ledger (init, status, advance, accept, seal) for Characterized Form (STEM-E), Characterized Place (STEP), Chronicle (HMC), Weave (CTH), and Engineered Twin.".into(),
            input_schema: json!({
                "type": "object", "required": ["action", "ledger_path"], "additionalProperties": false,
                "properties": {
                    "action": {"type": "string", "enum": ["init", "status", "advance", "accept", "seal"]},
                    "ledger_path": {"type": "string", "maxLength": 4096},
                    "chronicle_did": {"type": "string", "maxLength": 512},
                    "title": {"type": "string", "maxLength": 512},
                    "subject_kind": {"type": "string", "enum": ["CharacterizedForm", "CharacterizedPlace", "Chronicle", "Weave", "EngineeredTwin", "characterized-form", "characterized-place", "chronicle", "weave", "engineered-twin"]},
                    "target_maturity": {"type": "string", "enum": ["M0", "M1", "M2", "M3"]},
                    "yaml_out_path": {"type": "string", "maxLength": 4096},
                    "actor": {"type": "string", "maxLength": 256},
                    "note": {"type": "string", "maxLength": 4096},
                    "specify_brief": {"type": "object"}, "plan_blueprint": {"type": "object"},
                    "to_stage": {"type": "string", "maxLength": 64}, "audit": {"type": "object"},
                    "hmc_path": {"type": "string", "maxLength": 4096}, "max_index_bytes": {"type": "integer", "minimum": 1}
                }
            }),
        },
        AuthoringTool {
            name: "synth_cook_dag".into(),
            description: "Read-only on-demand procedural Material DAG / SVT tile cooker for an immutable Master .hmc bundle at tier H0..H6 (512..16384/UDIM) with Master SHA-256 verification and out_dir isolation.".into(),
            input_schema: json!({
                "type": "object", "required": ["hmc_path", "tier"], "additionalProperties": false,
                "properties": {
                    "hmc_path": {"type": "string", "maxLength": 4096},
                    "tier": {"type": "string", "enum": ["H0", "H1", "H2", "H3", "H4", "H5", "H6"]},
                    "dag_sha256": {"type": "string", "pattern": "^[0-9a-f]{64}$"},
                    "mip": {"type": "integer", "minimum": 0}, "tile_x": {"type": "integer", "minimum": 0},
                    "tile_y": {"type": "integer", "minimum": 0}, "tile_size": {"type": "integer", "minimum": 1},
                    "udim_u": {"type": "integer", "minimum": 0}, "udim_v": {"type": "integer", "minimum": 0},
                    "emit_ktx2_base_res": {"type": "integer", "minimum": 1}, "emit_exr_16bit": {"type": "boolean"},
                    "slim_runtime": {"type": "boolean"}, "emit_open_master_manifest": {"type": "boolean"},
                    "master_10d_path": {"type": "string", "maxLength": 4096},
                    "asset_uri": {"type": "string", "maxLength": 1024},
                    "out_dir": {"type": "string", "maxLength": 4096}
                }
            }),
        },
        AuthoringTool {
            name: "synth_upgrade_assets".into(),
            description: "Inspect or batch-upgrade legacy .10d/.hmc/.m64/.q42.yaml/.n3 assets with .qar backups and OntologicalIndex verification. Defaults to dry_run=true and enforces strict path isolation.".into(),
            input_schema: json!({
                "type": "object", "required": ["root"], "additionalProperties": false,
                "properties": {
                    "root": {"type": "string", "maxLength": 4096},
                    "dry_run": {"type": "boolean", "default": true},
                    "subject_domain": {"type": "string", "enum": ["living-taxon", "living_taxon", "stem-e", "manufactured-property", "manufactured_property", "engineered-twin"]},
                    "archive_dir": {"type": "string", "maxLength": 4096},
                    "exclude_globs": {"type": "array", "maxItems": 128, "items": {"type": "string", "maxLength": 512}},
                    "report_json": {"type": "string", "maxLength": 4096}
                }
            }),
        },
        AuthoringTool {
            name: "synth_build_cotter_watercourse".into(),
            description: "Generate deterministic 610 m Cotter River spline-ribbon .hmc and optional Cotter Bend catchment-600m.m64 with strict create-only output protection.".into(),
            input_schema: json!({
                "type": "object", "required": ["out_hmc"], "additionalProperties": false,
                "properties": {
                    "out_hmc": {"type": "string", "maxLength": 4096},
                    "out_catchment_m64": {"type": "string", "maxLength": 4096},
                    "hydrology_q42": {"type": "string", "maxLength": 4096},
                    "water_optics_emf": {"type": "string", "maxLength": 4096},
                    "chunks_per_axis": {"type": "integer", "minimum": 1, "maximum": 16}
                }
            }),
        },
        burst_offload_tool(),
        h6_master_export_tool(),
        hero_materials_tool(),
        crate::auto_realism::auto_realism_tool(),
    ]
}

fn map_tool_error(tool: &str, msg: String) -> ToolError {
    let lower = msg.to_ascii_lowercase();
    let code = if lower.contains("overwrite")
        || lower.contains("overlap")
        || lower.contains("already exists")
        || lower.contains("permission_denied")
        || lower.contains("refusing")
        || lower.contains("mastermutation")
        || lower.contains("masteroverwrite")
        || lower.contains("must not equal")
    {
        "permission_denied"
    } else if lower.contains("missing required")
        || lower.contains("unknown ")
        || lower.contains("invalid ")
        || lower.contains("expected ")
    {
        "invalid_arguments"
    } else {
        return ToolError::new(format!("{tool}_failed"), msg);
    };
    ToolError::new(code, msg)
}

pub fn is_pipeline_mcp_tool(name: &str) -> bool {
    matches!(
        name,
        "synth_qprod"
            | "synth.qprod"
            | "synth_cook_dag"
            | "synth.cook.dag"
            | "synth_upgrade_assets"
            | "synth.upgrade.assets"
            | "synth_build_cotter_watercourse"
            | "synth.build.cotter.watercourse"
            | "synth_burst_offload"
            | "synth.burst.offload"
            | "synth_h6_master_export"
            | "synth.h6.master.export"
            | "synth_hero_materials"
            | "synth.hero.materials"
            | "synth_auto_realism"
            | "synth.auto.realism"
    )
}

pub fn dispatch_pipeline_mcp(name: &str, args: Value) -> Option<Result<Value, ToolError>> {
    let normalized = name.replace('.', "_");
    let (tool_key, res) = match normalized.as_str() {
        "synth_qprod" => ("qprod", crate::production::qprod_pipeline::dispatch_qprod_pipeline_json(args)),
        "synth_cook_dag" => ("cook_dag", dispatch_cook_dag_mcp(args)),
        "synth_upgrade_assets" => ("upgrade_assets", dispatch_upgrade_assets_mcp(args)),
        "synth_build_cotter_watercourse" => ("build_cotter_watercourse", dispatch_build_cotter_watercourse_mcp(args)),
        "synth_burst_offload" => ("burst_offload", dispatch_burst_offload_mcp(args)),
        "synth_h6_master_export" => ("h6_master_export", dispatch_h6_master_export_mcp(args)),
        "synth_hero_materials" => ("hero_materials", dispatch_hero_materials_mcp(args)),
        "synth_auto_realism" => ("auto_realism", crate::auto_realism::dispatch_auto_realism_mcp(args)),
        _ => return None,
    };
    Some(res.map_err(|msg| map_tool_error(tool_key, msg)))
}
