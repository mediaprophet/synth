// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    model_metadata_for_routine, resolve_confined_input_file, resolve_confined_input_path_only,
    sha256_hex, validate_safe_component, wellfair_human_anatomy_atlas_preset_json,
    ChainOfTitleDecision, ColabArg, ColabConversionContext, ColabHardwareProfile,
    ColabInputDescriptor, DEFAULT_DECIMATION_TRIS, MAX_DECIMATION_TRIS, MAX_IMAGE_INPUT_BYTES,
    MIN_DECIMATION_TRIS,
};
use crate::mcp_full::StandaloneSynthMcp;
use serde_json::{json, Value};
use std::fs;

#[allow(clippy::too_many_arguments)]
pub(super) fn stage_3d_inputs_and_params(
    mcp: Option<&StandaloneSynthMcp>,
    arg: &ColabArg,
    routine: &str,
    job_id: &str,
    auto_convert_default: bool,
    evidence_sha: Option<String>,
    hardware_profile: ColabHardwareProfile,
    inputs: &mut Vec<ColabInputDescriptor>,
    raw_input_files: &mut Vec<(String, Vec<u8>)>,
) -> Result<(Value, Option<ColabConversionContext>), String> {
    let resolution = arg.resolution.unwrap_or(1024);
    if !matches!(resolution, 512 | 1024 | 1536) {
        return Err("resolution must be 512, 1024, or 1536".into());
    }
    let decimation_target = arg.decimation_target.unwrap_or(DEFAULT_DECIMATION_TRIS);
    if !(MIN_DECIMATION_TRIS..=MAX_DECIMATION_TRIS).contains(&decimation_target) {
        return Err(format!(
            "decimation_target must be between {MIN_DECIMATION_TRIS} and {MAX_DECIMATION_TRIS} triangles to fit Synth's production16 mesh budget"
        ));
    }
    let texture_size = arg.texture_size.unwrap_or(2048);
    if !matches!(texture_size, 1024 | 2048 | 4096) {
        return Err("texture_size must be 1024, 2048, or 4096".into());
    }

    let auto_convert = auto_convert_default;
    let spdx = arg
        .spdx_license
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let attribution = arg
        .attribution_notice
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if auto_convert && (spdx.is_none() || attribution.is_none()) {
        return Err(
            "auto_convert_10d=true requires explicit spdx_license and attribution_notice for the input reference image(s)/mesh to enforce source-asset-licensing.n3 high-water-mark provenance"
                .into(),
        );
    }

    let mut requested_images: Vec<String> = Vec::new();
    if routine == "trellis2_image_to_3d" {
        let p = arg
            .image_path
            .as_deref()
            .ok_or("trellis2_image_to_3d requires image_path under SYNTH_INPUT_ROOT")?;
        requested_images.push(p.to_owned());
    } else if routine == "trellis2_multiview_to_3d" {
        let list = arg
            .image_paths
            .clone()
            .ok_or("trellis2_multiview_to_3d requires image_paths (2..=4 images)")?;
        if !(2..=4).contains(&list.len()) {
            return Err("trellis2_multiview_to_3d requires between 2 and 4 image_paths".into());
        }
        requested_images = list;
    } else if let Some(list) = arg.image_paths.clone() {
        if !(2..=4).contains(&list.len()) {
            return Err("image_paths must contain 2..=4 paths".into());
        }
        requested_images = list;
    } else if let Some(img) = arg.image_path.as_deref() {
        requested_images.push(img.to_owned());
    }

    for (idx, req_p) in requested_images.iter().enumerate() {
        let (canonical, bytes) =
            resolve_confined_input_file(mcp, req_p, MAX_IMAGE_INPUT_BYTES)?;
        let ext = canonical
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("png")
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
            return Err(format!("Unsupported reference image extension .{ext}; use png, jpg, or webp"));
        }
        let fname = format!("input_{idx:02}.{ext}");
        let sha = sha256_hex(&bytes);
        inputs.push(ColabInputDescriptor {
            role: format!("reference_image_{idx}"),
            filename: fname.clone(),
            sha256: sha,
            bytes: bytes.len(),
            base64_payload: None,
        });
        raw_input_files.push((fname, bytes));
    }

    if let Some(req_mesh) = arg.mesh_path.as_deref() {
        let (canonical, bytes) =
            resolve_confined_input_file(mcp, req_mesh, 128 * 1024 * 1024)?;
        let ext = canonical
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("glb")
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "glb" | "gltf" | "obj" | "stl") {
            return Err(format!("Unsupported mesh_path extension .{ext}; use glb, obj, or stl"));
        }
        let fname = format!("input_mesh.{ext}");
        let sha = sha256_hex(&bytes);
        inputs.push(ColabInputDescriptor {
            role: "input_mesh".into(),
            filename: fname.clone(),
            sha256: sha,
            bytes: bytes.len(),
            base64_payload: None,
        });
        raw_input_files.push((fname, bytes));
    }

    if routine == "hunyuan3d_shape_and_pbr" && requested_images.is_empty() {
        return Err("hunyuan3d_shape_and_pbr requires image_path (and optional mesh_path when mode='pbr_only')".into());
    }
    if routine == "partcrafter_decompose_3d" && requested_images.is_empty() && arg.mesh_path.is_none() {
        return Err("partcrafter_decompose_3d requires image_path or mesh_path under SYNTH_INPUT_ROOT".into());
    }
    if routine == "unirig_auto_skeleton" && arg.mesh_path.is_none() {
        return Err("unirig_auto_skeleton requires mesh_path (.glb/.obj under SYNTH_INPUT_ROOT)".into());
    }
    if routine == "domain_3d_master_wave" && requested_images.is_empty() && arg.mesh_path.is_none() {
        return Err("domain_3d_master_wave requires image_path, image_paths, or mesh_path under SYNTH_INPUT_ROOT".into());
    }

    let (model_id, _, _) = model_metadata_for_routine(routine);
    let preset_meta = if arg.wave_preset.as_deref() == Some("wellfair_human_anatomy_atlas") {
        Some(wellfair_human_anatomy_atlas_preset_json())
    } else {
        None
    };
    let params = json!({
        "model_id": model_id,
        "mode": arg.mode.as_deref().unwrap_or(match routine {
            "hunyuan3d_shape_and_pbr" => if arg.mesh_path.is_some() { "pbr_only" } else { "shape_and_pbr" },
            "partcrafter_decompose_3d" => "decompose",
            "unirig_auto_skeleton" => "rig",
            _ => "shape_and_pbr",
        }),
        "target_parts": arg.target_parts.unwrap_or(8).clamp(2, 64),
        "max_joints": arg.max_joints.unwrap_or(64).clamp(2, 256),
        "resolution": resolution,
        "seed": arg.seed.unwrap_or(42),
        "decimation_target": decimation_target,
        "texture_size": texture_size,
        "remesh": arg.remesh.unwrap_or(true),
        "export_ovoxel_summary": arg.export_ovoxel_summary.unwrap_or(routine.starts_with("trellis2_") || routine == "domain_3d_master_wave"),
        "wave_preset": arg.wave_preset,
        "preset_metadata": preset_meta,
        "quality_profile": arg.quality_profile.as_deref().unwrap_or("production16"),
        "resume_from_checkpoint": arg.resume_from_checkpoint.unwrap_or(true),
        "packets": arg.packets,
        "require_vulkan_ray_query": arg.require_vulkan_ray_query.unwrap_or(routine == "domain_3d_master_wave"),
        "require_nvdiffrast": arg.require_nvdiffrast.unwrap_or(false),
        "require_ovoxel": arg.require_ovoxel.unwrap_or(routine.starts_with("trellis2_") || routine == "domain_3d_master_wave"),
        "require_cuda": arg.require_cuda.unwrap_or(true),
        "execution_engine": arg.execution_engine.as_deref().unwrap_or("cuda"),
        "strata_layer": arg.strata_layer,
    });

    let conversion_context = Some(ColabConversionContext {
        auto_convert_10d: auto_convert,
        out_dir: arg.out_dir.clone(),
        slug: arg.slug.clone(),
        asset_uri: arg
            .asset_uri
            .clone()
            .unwrap_or_else(|| format!("urn:qualia:colab:{job_id}")),
        domain: arg.domain.clone(),
        domain_id: arg.domain_id.unwrap_or(1),
        taxon: arg.taxon.clone(),
        fiction: arg.fiction,
        evidence_q42: arg.evidence_q42.clone(),
        evidence_q42_sha256: evidence_sha,
        spdx_license: spdx.unwrap_or("CC-BY-NC-ND-4.0").to_owned(),
        creator: arg
            .creator
            .clone()
            .unwrap_or_else(|| "Timothy Charles Holborn".into()),
        attribution_notice: attribution
            .unwrap_or("Copyright (c) 2026 Timothy Charles Holborn")
            .to_owned(),
        origin_uri: arg.origin_uri.clone(),
        embed_full_source_bytes: arg.embed_full_source_bytes.unwrap_or(false),
        hardware_profile: Some(hardware_profile),
        wave_preset: arg.wave_preset.clone(),
    });
    Ok((params, conversion_context))
}

pub(super) fn stage_ontology_inputs_and_params(
    mcp: Option<&StandaloneSynthMcp>,
    arg: &ColabArg,
    routine: &str,
    chain_of_title: &ChainOfTitleDecision,
    inputs: &mut Vec<ColabInputDescriptor>,
    raw_input_files: &mut Vec<(String, Vec<u8>)>,
) -> Result<Value, String> {
    let out_q42 = if routine == "ontology_compile_q42" {
        arg.out_q42
            .as_deref()
            .ok_or("ontology_compile_q42 requires out_q42 (e.g. fma_refactored.q42)")?
    } else {
        arg.out_q42.as_deref().unwrap_or("ontology_factory.q42")
    };
    let valid_out_q42 = validate_safe_component(out_q42, "out_q42")?;
    if !valid_out_q42.ends_with(".q42") {
        return Err("out_q42 must end with .q42".into());
    }

    if let Some(local_src) = arg.source_path.as_deref() {
        let (canonical, len) =
            resolve_confined_input_path_only(mcp, local_src, 4 * 1024 * 1024 * 1024)?;
        let fname = canonical
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("ontology.owl")
            .to_owned();
        let valid_fname = validate_safe_component(&fname, "source_path filename")?;
        let sha = crate::mcp_full::q42::sha256_file(&canonical).map_err(|e| e.message)?;
        inputs.push(ColabInputDescriptor {
            role: "ontology_source".into(),
            filename: valid_fname.clone(),
            sha256: sha,
            bytes: len as usize,
            base64_payload: None,
        });
        if len <= 64 * 1024 * 1024 {
            let bytes = fs::read(&canonical).map_err(|e| e.to_string())?;
            raw_input_files.push((valid_fname, bytes));
        }
    } else if arg.acronym.is_none() && arg.source_url.is_none() {
        return Err(format!(
            "{routine} requires at least one of: acronym (BioPortal), source_url, or source_path"
        ));
    }

    if let Some(url) = arg.source_url.as_deref() {
        if !url.starts_with("https://") && !url.starts_with("http://") {
            return Err("source_url must start with https:// or http://".into());
        }
    }

    Ok(json!({
        "acronym": arg.acronym,
        "source_url": arg.source_url,
        "download_format": arg.download_format.as_deref().unwrap_or("owl"),
        "context_iri": arg.context_iri,
        "out_q42": valid_out_q42,
        "refactor_owl": arg.refactor_owl.unwrap_or(true),
        "segment_mib": arg.segment_mib,
        "ingest_to_graph": arg.ingest_to_graph.unwrap_or(false),
        "qualia_ingest_scratch": "/content/scratch",
        "wave_preset": arg.wave_preset,
        "resume_from_checkpoint": arg.resume_from_checkpoint.unwrap_or(true),
        "packets": arg.packets,
        "spdx_license": chain_of_title.spdx_license,
        "domain": arg.domain,
    }))
}

pub(super) fn stage_wave_inputs_and_params(
    mcp: Option<&StandaloneSynthMcp>,
    arg: &ColabArg,
    hardware_profile: ColabHardwareProfile,
    chain_of_title: &ChainOfTitleDecision,
    inputs: &mut Vec<ColabInputDescriptor>,
    raw_input_files: &mut Vec<(String, Vec<u8>)>,
) -> Result<Value, String> {
    if let Some(local_src) = arg.source_path.as_deref() {
        let (canonical, bytes) =
            resolve_confined_input_file(mcp, local_src, 128 * 1024 * 1024)?;
        let fname = canonical
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("wave_input.bin")
            .to_owned();
        let valid_fname = validate_safe_component(&fname, "source_path filename")?;
        let sha = sha256_hex(&bytes);
        inputs.push(ColabInputDescriptor {
            role: "wave_source".into(),
            filename: valid_fname.clone(),
            sha256: sha,
            bytes: bytes.len(),
            base64_payload: None,
        });
        raw_input_files.push((valid_fname, bytes));
    }
    if let Some(req_mesh) = arg.mesh_path.as_deref() {
        let (canonical, bytes) =
            resolve_confined_input_file(mcp, req_mesh, 128 * 1024 * 1024)?;
        let ext = canonical
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("glb")
            .to_ascii_lowercase();
        let fname = format!("input_mesh.{ext}");
        let sha = sha256_hex(&bytes);
        inputs.push(ColabInputDescriptor {
            role: "input_mesh".into(),
            filename: fname.clone(),
            sha256: sha,
            bytes: bytes.len(),
            base64_payload: None,
        });
        raw_input_files.push((fname, bytes));
    }

    let exec_engine = arg.execution_engine.as_deref().unwrap_or(
        if hardware_profile == ColabHardwareProfile::ProfileCGoogleTpuOpenxla {
            "openxla"
        } else if hardware_profile == ColabHardwareProfile::ProfileBHighRamCpu {
            "cpu"
        } else {
            "cuda"
        },
    );

    Ok(json!({
        "wave_preset": arg.wave_preset,
        "strata_layer": arg.strata_layer.as_deref().unwrap_or("L0-L6"),
        "execution_engine": exec_engine,
        "require_vulkan_ray_query": arg.require_vulkan_ray_query.unwrap_or(false),
        "require_nvdiffrast": arg.require_nvdiffrast.unwrap_or(false),
        "require_ovoxel": arg.require_ovoxel.unwrap_or(false),
        "require_cuda": arg.require_cuda.unwrap_or(false),
        "quality_profile": arg.quality_profile.as_deref().unwrap_or("production16"),
        "resume_from_checkpoint": arg.resume_from_checkpoint.unwrap_or(true),
        "packets": arg.packets,
        "spdx_license": chain_of_title.spdx_license,
        "domain": arg.domain,
    }))
}
