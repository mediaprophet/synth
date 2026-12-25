// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! CLI and MCP bridge for `WP-SOTA-19` Ecopunk 32-material Hero Library loading, validation,
//! material/batch compilation, and Phase 3 Reference Vertical Slice `.hmc` packaging.

use asset_production_vibe::hero_materials::{
    compile_hero_material_batch, compile_hero_material_to_hmc, compile_phase3_vertical_slice_hmc,
    load_ecopunk_hero_catalog, validate_catalog, HeroCompileOptions, HeroMaterialCatalog,
};
use asset_production_vibe::svt_dag_recipe::HardwareDensityTier;
use qualia_mcp::authoring::AuthoringTool;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

use super::{
    ensure_create_only_new, ensure_no_overlap, opt_bool_field, opt_str_field,
    parse_opt_u32_field, require_str_field, write_create_only,
};

pub const HERO_MATERIALS_USAGE: &str = "\
Usage:
  synth hero-materials list --catalog-root <DIR>
  synth hero-materials validate --catalog-root <DIR>
  synth hero-materials compile-material --catalog-root <DIR> --material-id <ID> --out-dir <DIR> [--tier <H0..H6>] [--preset fast|production] [--resident-base-res <N>] [--tile-size <64|128|256>] [--include-exr16]
  synth hero-materials compile-batch --catalog-root <DIR> --out-dir <DIR> [--material-ids <ID1,ID2,...>] [--tier <H0..H6>] [--preset fast|production] [--resident-base-res <N>] [--tile-size <64|128|256>] [--include-exr16]
  synth hero-materials compile-vertical-slice --catalog-root <DIR> --out-dir <DIR> [--tier <H0..H6>] [--preset fast|production] [--resident-base-res <N>] [--tile-size <64|128|256>] [--include-exr16]";

fn validate_material_id_safe(id: &str) -> Result<&str, String> {
    if id.is_empty()
        || id.len() > 128
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(format!(
            "Invalid material_id '{id}': expected 1..128 ASCII letters, digits, '_', or '-'"
        ));
    }
    Ok(id)
}

fn ensure_catalog_dir(catalog_root: &Path) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(catalog_root)
        .map_err(|e| format!("Failed accessing catalog_root '{}': {e}", catalog_root.display()))?;
    if !meta.is_dir() {
        return Err(format!(
            "catalog_root '{}' must be a directory",
            catalog_root.display()
        ));
    }
    Ok(())
}

fn ensure_isolated_out_dir(catalog_root: &Path, out_dir: &Path) -> Result<(), String> {
    ensure_no_overlap(catalog_root, out_dir, "catalog_root", "out_dir")
}

fn build_compile_options(
    tier_raw: Option<&str>,
    preset_raw: Option<&str>,
    base_res_override: Option<u32>,
    tile_size_override: Option<u32>,
    include_exr16_override: Option<bool>,
) -> Result<HeroCompileOptions, String> {
    let tier = match tier_raw {
        Some(raw) => HardwareDensityTier::parse(raw)?,
        None => HardwareDensityTier::H1,
    };
    let mut opts = match preset_raw.unwrap_or("fast").to_ascii_lowercase().as_str() {
        "fast" => HeroCompileOptions::fast_for_tier(tier),
        "production" | "prod" => HeroCompileOptions::production_for_tier(tier),
        other => {
            return Err(format!(
                "Invalid compile preset '{other}'. Expected 'fast' or 'production'."
            ));
        }
    };
    if let Some(res) = base_res_override {
        if !(64..=2048).contains(&res) || !res.is_power_of_two() {
            return Err(format!(
                "Invalid resident_base_res {res}: must be a power of two in 64..=2048"
            ));
        }
        opts.resident_base_res = res;
    }
    if let Some(ts) = tile_size_override {
        if !matches!(ts, 64 | 128 | 256) || ts > opts.resident_base_res {
            return Err(format!(
                "Invalid tile_size {ts}: must be 64, 128, or 256 and <= resident_base_res ({})",
                opts.resident_base_res
            ));
        }
        opts.tile_size = ts;
    }
    if let Some(exr) = include_exr16_override {
        opts.include_exr16_master = exr;
    }
    Ok(opts)
}

fn summarize_catalog_list(catalog: &HeroMaterialCatalog) -> Value {
    let items: Vec<Value> = catalog
        .materials
        .iter()
        .map(|m| {
            json!({
                "material_id": m.material_id,
                "did": m.did,
                "numeric_matter_id": m.numeric_matter_id,
                "display_name": m.display_name,
                "family": m.family,
                "entity_domain": m.entity_domain,
                "maturity_tier": m.maturity.maturity_tier.as_canonical_tag(),
                "licence_class": m.licensing_odrl.licence_class,
            })
        })
        .collect();
    json!({
        "status": "ok",
        "action": "list",
        "material_count": catalog.materials.len(),
        "family_counts": catalog.family_counts,
        "vertical_slice_place_did": catalog.vertical_slice.place_did,
        "materials": items,
    })
}

fn execute_list(catalog_root: &Path) -> Result<Value, String> {
    ensure_catalog_dir(catalog_root)?;
    let catalog = load_ecopunk_hero_catalog(catalog_root)?;
    Ok(summarize_catalog_list(&catalog))
}

fn execute_validate(catalog_root: &Path) -> Result<Value, String> {
    ensure_catalog_dir(catalog_root)?;
    let catalog = load_ecopunk_hero_catalog(catalog_root)?;
    validate_catalog(&catalog)?;
    Ok(json!({
        "status": "ok",
        "action": "validate",
        "valid": true,
        "material_count": catalog.materials.len(),
        "family_counts": catalog.family_counts,
        "vertical_slice_place_did": catalog.vertical_slice.place_did,
        "cohort_count": catalog.vertical_slice.cohorts.len(),
        "thermal_assembly_count": catalog.vertical_slice.thermal_assemblies.len(),
    }))
}

fn execute_compile_material(
    catalog_root: &Path,
    material_id: &str,
    out_dir: &Path,
    opts: HeroCompileOptions,
) -> Result<Value, String> {
    let safe_id = validate_material_id_safe(material_id)?;
    ensure_catalog_dir(catalog_root)?;
    ensure_isolated_out_dir(catalog_root, out_dir)?;
    let hmc_path = out_dir.join(format!("{safe_id}.hmc"));
    let ten_d_path = out_dir.join(format!("{safe_id}.10d"));
    ensure_create_only_new(&hmc_path, "output .hmc")?;
    ensure_create_only_new(&ten_d_path, "output .10d")?;

    let catalog = load_ecopunk_hero_catalog(catalog_root)?;
    let entry = catalog
        .get(safe_id)
        .ok_or_else(|| format!("Unknown hero material_id '{safe_id}'"))?;
    let compiled = compile_hero_material_to_hmc(entry, opts)?;

    write_create_only(&hmc_path, &compiled.packed_hmc.bundle_bytes)?;
    write_create_only(&ten_d_path, &compiled.container_10d_bytes)?;

    Ok(json!({
        "status": "ok",
        "action": "compile_material",
        "material_id": compiled.material_id,
        "family": compiled.family,
        "density_tier": compiled.density_tier.as_str(),
        "master_dag_sha256": compiled.master_dag_sha256,
        "albedo_ktx2_sha256": compiled.albedo_ktx2_sha256,
        "normal_height_ktx2_sha256": compiled.normal_height_ktx2_sha256,
        "orm_ktx2_sha256": compiled.orm_ktx2_sha256,
        "exr16_sha256": compiled.exr16_sha256,
        "hmc_path": hmc_path.display().to_string(),
        "hmc_bytes": compiled.packed_hmc.total_bytes,
        "hmc_sha256": compiled.packed_hmc.sha256_hex,
        "container_10d_path": ten_d_path.display().to_string(),
        "container_10d_bytes": compiled.container_10d_bytes.len(),
    }))
}

fn execute_compile_batch(
    catalog_root: &Path,
    out_dir: &Path,
    material_ids: Option<&[String]>,
    opts: HeroCompileOptions,
) -> Result<Value, String> {
    ensure_catalog_dir(catalog_root)?;
    ensure_isolated_out_dir(catalog_root, out_dir)?;
    if let Some(ids) = material_ids {
        if ids.is_empty() {
            return Err("material_ids must not be empty when specified".into());
        }
        for id in ids {
            validate_material_id_safe(id)?;
        }
    }
    let catalog = load_ecopunk_hero_catalog(catalog_root)?;
    let selected_ids: Vec<&str> = match material_ids {
        Some(ids) => ids.iter().map(String::as_str).collect(),
        None => catalog
            .materials
            .iter()
            .map(|m| m.material_id.as_str())
            .collect(),
    };
    let manifest_path = out_dir.join("hero_material_batch_manifest.json");
    ensure_create_only_new(&manifest_path, "batch manifest")?;
    for id in &selected_ids {
        validate_material_id_safe(id)?;
        ensure_create_only_new(&out_dir.join(format!("{id}.hmc")), "batch output .hmc")?;
    }

    let id_filter = material_ids.map(|_| selected_ids.as_slice());
    let batch = compile_hero_material_batch(&catalog, id_filter, opts)?;
    let mut written_hmcs = Vec::with_capacity(batch.compiled_materials.len());
    for item in &batch.compiled_materials {
        let p = out_dir.join(format!("{}.hmc", item.material_id));
        write_create_only(&p, &item.packed_hmc.bundle_bytes)?;
        written_hmcs.push(json!({
            "material_id": item.material_id,
            "path": p.display().to_string(),
            "bytes": item.packed_hmc.total_bytes,
            "hmc_sha256": item.packed_hmc.sha256_hex,
            "master_dag_sha256": item.master_dag_sha256,
            "exr16_sha256": item.exr16_sha256,
        }));
    }
    write_create_only(&manifest_path, &batch.catalog_manifest_json)?;

    Ok(json!({
        "status": "ok",
        "action": "compile_batch",
        "density_tier": opts.density_tier.as_str(),
        "compiled_count": batch.compiled_materials.len(),
        "manifest_path": manifest_path.display().to_string(),
        "manifest_sha256": batch.catalog_manifest_sha256,
        "materials": written_hmcs,
    }))
}

fn execute_compile_vertical_slice(
    catalog_root: &Path,
    out_dir: &Path,
    opts: HeroCompileOptions,
) -> Result<Value, String> {
    ensure_catalog_dir(catalog_root)?;
    ensure_isolated_out_dir(catalog_root, out_dir)?;
    let hmc_path = out_dir.join("phase3_vertical_slice.hmc");
    let desc_path = out_dir.join("phase3_vertical_slice_descriptor.json");
    let mm64_path = out_dir.join("thermal_benchmark.mm64");
    ensure_create_only_new(&hmc_path, "vertical slice .hmc")?;
    ensure_create_only_new(&desc_path, "vertical slice descriptor")?;
    ensure_create_only_new(&mm64_path, "vertical slice .mm64")?;

    let catalog = load_ecopunk_hero_catalog(catalog_root)?;
    let vs = compile_phase3_vertical_slice_hmc(&catalog, opts)?;

    write_create_only(&hmc_path, &vs.packed_hmc.bundle_bytes)?;
    write_create_only(&desc_path, &vs.descriptor_json)?;
    write_create_only(&mm64_path, &vs.thermal_mm64_bytes)?;

    Ok(json!({
        "status": "ok",
        "action": "compile_vertical_slice",
        "place_did": vs.place_did,
        "density_tier": opts.density_tier.as_str(),
        "cohort_count": vs.cohort_descriptors.len(),
        "thermal_mm64_binding_count": vs.thermal_mm64_bindings.len(),
        "hmc_path": hmc_path.display().to_string(),
        "hmc_bytes": vs.packed_hmc.total_bytes,
        "hmc_sha256": vs.packed_hmc.sha256_hex,
        "descriptor_path": desc_path.display().to_string(),
        "thermal_mm64_path": mm64_path.display().to_string(),
        "thermal_mm64_bytes": vs.thermal_mm64_bytes.len(),
    }))
}

pub fn hero_materials_tool() -> AuthoringTool {
    AuthoringTool {
        name: "synth_hero_materials".into(),
        description: "Load, fail-closed validate, and compile the WP-SOTA-19 Ecopunk 32-material Hero Library and Phase 3 Reference Vertical Slice into canonical QBDL v1 .hmc Chronicles with strict create-only, non-overlapping output isolation.".into(),
        input_schema: json!({
            "type": "object",
            "required": ["action", "catalog_root"],
            "additionalProperties": false,
            "properties": {
                "action": {"type": "string", "enum": ["list", "validate", "compile_material", "compile-material", "compile_batch", "compile-batch", "compile_vertical_slice", "compile-vertical-slice"]},
                "catalog_root": {"type": "string", "maxLength": 4096},
                "material_id": {"type": "string", "maxLength": 128, "pattern": "^[A-Za-z0-9_-]+$"},
                "material_ids": {"type": "array", "minItems": 1, "maxItems": 256, "items": {"type": "string", "maxLength": 128, "pattern": "^[A-Za-z0-9_-]+$"}},
                "out_dir": {"type": "string", "maxLength": 4096},
                "tier": {"type": "string", "enum": ["H0", "H1", "H2", "H3", "H4", "H5", "H6"]},
                "preset": {"type": "string", "enum": ["fast", "production"]},
                "resident_base_res": {"type": "integer", "minimum": 64, "maximum": 2048},
                "tile_size": {"type": "integer", "enum": [64, 128, 256]},
                "include_exr16": {"type": "boolean"}
            }
        }),
    }
}

pub fn dispatch_hero_materials_mcp(args: Value) -> Result<Value, String> {
    let action = require_str_field(&args, "action")?;
    let catalog_root = PathBuf::from(require_str_field(&args, "catalog_root")?);
    let build_opts = || {
        build_compile_options(
            opt_str_field(&args, "tier")?,
            opt_str_field(&args, "preset")?,
            parse_opt_u32_field(&args, "resident_base_res")?,
            parse_opt_u32_field(&args, "tile_size")?,
            opt_bool_field(&args, "include_exr16")?,
        )
    };
    match action {
        "list" => execute_list(&catalog_root),
        "validate" => execute_validate(&catalog_root),
        "compile_material" | "compile-material" => {
            let material_id = require_str_field(&args, "material_id")?;
            let out_dir = PathBuf::from(require_str_field(&args, "out_dir")?);
            execute_compile_material(&catalog_root, material_id, &out_dir, build_opts()?)
        }
        "compile_batch" | "compile-batch" => {
            let out_dir = PathBuf::from(require_str_field(&args, "out_dir")?);
            let ids: Option<Vec<String>> = match args.get("material_ids") {
                None => None,
                Some(v) => {
                    let arr = v
                        .as_array()
                        .ok_or("'material_ids' must be an array of strings")?;
                    let mut list = Vec::with_capacity(arr.len());
                    for (idx, item) in arr.iter().enumerate() {
                        let s = item
                            .as_str()
                            .ok_or_else(|| format!("material_ids[{idx}] must be a string"))?;
                        list.push(s.to_string());
                    }
                    Some(list)
                }
            };
            execute_compile_batch(&catalog_root, &out_dir, ids.as_deref(), build_opts()?)
        }
        "compile_vertical_slice" | "compile-vertical-slice" => {
            let out_dir = PathBuf::from(require_str_field(&args, "out_dir")?);
            execute_compile_vertical_slice(&catalog_root, &out_dir, build_opts()?)
        }
        other => Err(format!(
            "Unknown synth_hero_materials action '{other}'. Expected list, validate, compile_material, compile_batch, or compile_vertical_slice."
        )),
    }
}

fn next_flag_val<'a>(args: &'a [String], i: usize, flag: &str) -> Result<&'a str, String> {
    args.get(i + 1)
        .map(String::as_str)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| format!("{flag} requires a non-empty value"))
}

pub fn run_hero_materials_cli(args: &[String]) -> Result<(), String> {
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        println!("{HERO_MATERIALS_USAGE}");
        return Ok(());
    }
    let sub = args[0].as_str();
    if args[1..].iter().any(|a| a == "--help" || a == "-h") {
        println!("{HERO_MATERIALS_USAGE}");
        return Ok(());
    }
    let (mut catalog_root, mut material_id, mut material_ids, mut out_dir) = (None, None, None, None);
    let (mut tier, mut preset, mut base_res, mut tile_size, mut exr16) = (None, None, None, None, None);
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--catalog-root" => { catalog_root = Some(PathBuf::from(next_flag_val(args, i, "--catalog-root")?)); i += 2; }
            "--material-id" => { material_id = Some(next_flag_val(args, i, "--material-id")?.to_string()); i += 2; }
            "--material-ids" => {
                let raw = next_flag_val(args, i, "--material-ids")?;
                material_ids = Some(raw.split(',').map(|s| s.trim().to_string()).collect::<Vec<_>>());
                i += 2;
            }
            "--out-dir" => { out_dir = Some(PathBuf::from(next_flag_val(args, i, "--out-dir")?)); i += 2; }
            "--tier" => { tier = Some(next_flag_val(args, i, "--tier")?.to_string()); i += 2; }
            "--preset" => { preset = Some(next_flag_val(args, i, "--preset")?.to_string()); i += 2; }
            "--resident-base-res" => { base_res = Some(next_flag_val(args, i, "--resident-base-res")?.parse().map_err(|_| "Invalid --resident-base-res")?); i += 2; }
            "--tile-size" => { tile_size = Some(next_flag_val(args, i, "--tile-size")?.parse().map_err(|_| "Invalid --tile-size")?); i += 2; }
            "--include-exr16" => { exr16 = Some(true); i += 1; }
            other => return Err(format!("Unknown `synth hero-materials {sub}` flag '{other}'.\n{HERO_MATERIALS_USAGE}")),
        }
    }
    let root = catalog_root.ok_or("Missing required --catalog-root <DIR>")?;
    let opts = || build_compile_options(tier.as_deref(), preset.as_deref(), base_res, tile_size, exr16);
    let out = match sub {
        "list" => execute_list(&root)?,
        "validate" => execute_validate(&root)?,
        "compile-material" | "compile_material" => {
            execute_compile_material(&root, &material_id.ok_or("Missing required --material-id")?, &out_dir.ok_or("Missing required --out-dir")?, opts()?)?
        }
        "compile-batch" | "compile_batch" => {
            execute_compile_batch(&root, &out_dir.ok_or("Missing required --out-dir")?, material_ids.as_deref(), opts()?)?
        }
        "compile-vertical-slice" | "compile_vertical_slice" => {
            execute_compile_vertical_slice(&root, &out_dir.ok_or("Missing required --out-dir")?, opts()?)?
        }
        other => return Err(format!("Unknown `synth hero-materials` subcommand '{other}'.\n{HERO_MATERIALS_USAGE}")),
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?
    );
    Ok(())
}
