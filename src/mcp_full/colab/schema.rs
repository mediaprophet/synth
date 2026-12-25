// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    sha256_hex, ColabToolchainPins, COLAB_TOOLCHAIN_CACHE_ROOT, COLAB_TOOLCHAIN_PINS_SCHEMA,
    EMBEDDED_COLAB_MANIFEST_PINS_JSON,
};
use serde_json::{json, Value};

pub fn colab_arg_schema_properties() -> Value {
    let raw = r#"{
        "action": {"type":"string","enum":["status","configure","routines","toolchain_pins","submit","schedule","list_schedules","tick_schedules","cancel_schedule","poll","ingest","promote_staged","list_jobs","cancel","export_notebook","colab_mcp_cells"]},
        "routine": {"type":"string","enum":["trellis2_image_to_3d","trellis2_multiview_to_3d","hunyuan3d_shape_and_pbr","partcrafter_decompose_3d","unirig_auto_skeleton","ontology_compile_q42","domain_3d_master_wave","ontology_factory_wave","multiscale_sim_bake_wave","model_vault_p64_wave"]},
        "hardware_profile": {"type":"string","enum":["profile_a_nvidia_gpu_cuda_vulkan","profile_b_high_ram_cpu","profile_c_google_tpu_openxla"]},
        "retry_interval_minutes": {"type":"integer","minimum":1,"maximum":1440,"description":"Retry interval in minutes when action=schedule waits for the required Colab GPU (default 5)"},
        "max_attempts": {"type":"integer","minimum":0,"maximum":10000,"description":"Optional max GPU probe attempts for action=schedule (0 = unlimited until cancelled or max_wait_minutes)"},
        "max_wait_minutes": {"type":"integer","minimum":0,"maximum":43200,"description":"Optional max total wait duration in minutes for action=schedule (0 = unlimited)"},
        "min_vram_gib": {"type":"integer","minimum":0,"maximum":256,"description":"Minimum GPU VRAM in GiB required before dispatching a scheduled job (defaults to the routine's catalog requirement)"},
        "preferred_gpus": {"type":"array","maxItems":16,"items":{"type":"string","maxLength":64},"description":"Optional list of acceptable GPU name substrings (case-insensitive, e.g. [\"A100\", \"L4\", \"H100\"])"},
        "force_probe": {"type":"boolean","description":"When action=tick_schedules, probe waiting jobs immediately even if next_attempt_at_epoch_s has not elapsed"},
        "wave_preset": {"type":"string","maxLength":96,"description":"Optional workload preset (e.g. wellfair_human_anatomy_atlas for Segment 2 Priority #1)"},
        "strata_layer": {"type":"string","maxLength":64,"description":"Optional 7-layer hierarchy target (L0..L6, L6QuantumPhysics)"},
        "execution_engine": {"type":"string","enum":["cuda","vulkan","cpu","openxla","jax"]},
        "require_vulkan_ray_query": {"type":"boolean"},
        "require_nvdiffrast": {"type":"boolean"},
        "require_ovoxel": {"type":"boolean"},
        "require_cuda": {"type":"boolean"},
        "wave_stages": {"type":"array","maxItems":6,"items":{"type":"string","enum":["01_ingest","02_geometry_lod","03_surface_emf","04_fields_m64_holo","05_qualia_seal","06_etalon_sentinel_gate"]}},
        "resume_from_checkpoint": {"type":"boolean"},
        "packets": {"type":"array","maxItems":64,"items":{"type":"object"}},
        "quality_profile": {"type":"string","enum":["preview","production16","exhibit"]},
        "approved_by_did": {"type":"string","maxLength":256,"description":"Natural-person steward/reviewer DID for action=promote_staged"},
        "transport": {"type":"string","enum":["auto","http","drive_queue"]},
        "endpoint_url": {"type":"string","maxLength":2048,"description":"HTTPS base URL for Colab worker (or http://127.0.0.1 for local tests)"},
        "api_token": {"type":"string","maxLength":512,"description":"Only with action=configure; saved to gitignored .synth/secrets.json"},
        "drive_queue_dir": {"type":"string","maxLength":4096,"description":"Local Google Drive sync directory (e.g. G:\\My Drive\\Synth-Colab-Ultra)"},
        "idle_timeout_minutes": {"type":"integer","minimum":1,"maximum":1440,"description":"Colab runtime.unassign() idle watchdog timeout in minutes (default 30)"},
        "job_id": {"type":"string","maxLength":96},
        "wait_secs": {"type":"integer","minimum":0,"maximum":3600},
        "image_path": {"type":"string","maxLength":4096,"description":"Reference image under SYNTH_INPUT_ROOT for trellis2_image_to_3d, hunyuan3d_shape_and_pbr, partcrafter_decompose_3d, or domain_3d_master_wave"},
        "image_paths": {"type":"array","minItems":2,"maxItems":4,"items":{"type":"string","maxLength":4096},"description":"2..4 reference images under SYNTH_INPUT_ROOT for trellis2_multiview_to_3d or domain_3d_master_wave"},
        "mesh_path": {"type":"string","maxLength":4096,"description":"Input 3D mesh (.glb/.obj) under SYNTH_INPUT_ROOT for hunyuan3d_shape_and_pbr (texture-only mode), partcrafter_decompose_3d, unirig_auto_skeleton, or domain_3d_master_wave"},
        "mode": {"type":"string","enum":["shape_and_pbr","pbr_only","decompose","rig"],"description":"Sub-mode for hunyuan3d_shape_and_pbr (shape_and_pbr | pbr_only), partcrafter_decompose_3d, or unirig_auto_skeleton"},
        "target_parts": {"type":"integer","minimum":2,"maximum":64,"description":"Target articulated/semantic part count for partcrafter_decompose_3d"},
        "max_joints": {"type":"integer","minimum":2,"maximum":256,"description":"Maximum skeletal joints for unirig_auto_skeleton (produces SKL1/SKL2 + KLOD0..KLOD3)"},
        "resolution": {"type":"integer","enum":[512,1024,1536]},
        "seed": {"type":"integer","minimum":0},
        "decimation_target": {"type":"integer","minimum":4000,"maximum":350000},
        "texture_size": {"type":"integer","enum":[1024,2048,4096]},
        "remesh": {"type":"boolean"},
        "export_ovoxel_summary": {"type":"boolean"},
        "auto_convert_10d": {"type":"boolean"},
        "out_dir": {"type":"string","maxLength":4096},
        "slug": {"type":"string","maxLength":96,"description":"Optional target slug under poiesis/<slug> or eco-intent/<slug>"},
        "asset_uri": {"type":"string","maxLength":1024},
        "domain": {"type":"string","maxLength":64},
        "domain_id": {"type":"integer","minimum":1},
        "taxon": {"type":"string","maxLength":128},
        "fiction": {"type":"boolean"},
        "evidence_q42": {"type":"string","maxLength":4096},
        "spdx_license": {"type":"string","maxLength":128},
        "creator": {"type":"string","maxLength":512},
        "attribution_notice": {"type":"string","maxLength":2048},
        "origin_uri": {"type":"string","maxLength":2048},
        "embed_full_source_bytes": {"type":"boolean"},
        "acronym": {"type":"string","maxLength":64},
        "source_url": {"type":"string","maxLength":2048},
        "source_path": {"type":"string","maxLength":4096},
        "download_format": {"type":"string","enum":["rdf","owl","ttl","n3","nt","csv"]},
        "context_iri": {"type":"string","maxLength":1024},
        "out_q42": {"type":"string","maxLength":96,"pattern":"^[A-Za-z0-9_-][A-Za-z0-9._-]*\\.q42$"},
        "refactor_owl": {"type":"boolean"},
        "ingest_to_graph": {"type":"boolean"},
        "segment_mib": {"type":"integer","minimum":1},
        "notebook_out_path": {"type":"string","maxLength":4096}
    }"#;
    serde_json::from_str(raw).unwrap_or_else(|_| json!({}))
}

/// Parse and verify the embedded pinned Linux `x86_64` toolchain bundle (`manifest-pins.json`).
pub fn load_and_verify_toolchain_pins() -> Result<ColabToolchainPins, String> {
    let pins: ColabToolchainPins = serde_json::from_str(EMBEDDED_COLAB_MANIFEST_PINS_JSON)
        .map_err(|e| format!("Invalid embedded vendor/colab/manifest-pins.json: {e}"))?;
    if pins.schema != COLAB_TOOLCHAIN_PINS_SCHEMA {
        return Err(format!(
            "Unexpected toolchain pins schema `{}` (expected `{COLAB_TOOLCHAIN_PINS_SCHEMA}`)",
            pins.schema
        ));
    }
    if pins.target_triple != "x86_64-unknown-linux-gnu" {
        return Err(format!(
            "Unsupported toolchain target_triple `{}` (expected `x86_64-unknown-linux-gnu`)",
            pins.target_triple
        ));
    }
    if pins.cache_root != COLAB_TOOLCHAIN_CACHE_ROOT {
        return Err(format!(
            "Unexpected toolchain cache_root `{}` (expected `{COLAB_TOOLCHAIN_CACHE_ROOT}`)",
            pins.cache_root
        ));
    }
    if !pins.qecp_verification.require_sha256
        || !pins.qecp_verification.require_qecp_signature
        || !pins.qecp_verification.algorithm.contains("Ed25519")
        || !pins.qecp_verification.algorithm.contains("ML-DSA-87")
    {
        return Err(
            "Toolchain pins must require SHA-256 + QECP hybrid (Ed25519 + ML-DSA-87) verification"
                .into(),
        );
    }
    for required_id in [
        "synth",
        "etalon-gate-validator",
        "qualia-core-db",
        "vibescript-abi",
        "qapc",
    ] {
        if !pins.binaries.iter().any(|b| b.id == required_id) {
            return Err(format!(
                "manifest-pins.json is missing required pinned component `{required_id}`"
            ));
        }
    }
    let etalon_pin = pins
        .binaries
        .iter()
        .find(|b| b.id == "etalon-gate-validator")
        .ok_or("Missing etalon-gate-validator pin")?;
    if etalon_pin.version != "0.0.3" {
        return Err(format!(
            "etalon-gate-validator pin version must be `0.0.3`, got `{}`",
            etalon_pin.version
        ));
    }
    for req_feat in ["cuda", "wgsl-forge-cuda", "coopmat", "vulkan", "RAY_QUERY", "nvml"] {
        if !etalon_pin.features.iter().any(|f| f == req_feat) {
            return Err(format!(
                "etalon-gate-validator pin is missing required feature `{req_feat}`"
            ));
        }
    }
    Ok(pins)
}

pub(super) fn toolchain_pins_report_json() -> Result<Value, String> {
    let pins = load_and_verify_toolchain_pins()?;
    Ok(json!({
        "schema": "synth.colab-toolchain-pins-report/v1",
        "status": "ok",
        "valid": true,
        "manifest_sha256": sha256_hex(EMBEDDED_COLAB_MANIFEST_PINS_JSON.as_bytes()),
        "cache_root": pins.cache_root,
        "target_triple": pins.target_triple,
        "pins": pins,
    }))
}

pub fn wellfair_human_anatomy_atlas_preset_json() -> Value {
    json!({
        "id": "wellfair_human_anatomy_atlas",
        "priority": "segment_2_priority_1",
        "title": "Wellfair Master Human Anatomy Atlas & Personal Dyad Overhaul",
        "target_repos": [r"C:\github\wellfair", r"C:\github\eco-intent\homo-sapiens"],
        "waves": ["domain_3d_master_wave", "ontology_factory_wave", "multiscale_sim_bake_wave"],
        "kinematic_lods": ["KLOD0", "KLOD1", "KLOD2", "KLOD3"],
        "morph_space": "SSM",
        "anti_white_out_chromophore_emf_v4": {
            "format": "Q42EMF64 v4",
            "layers": ["eumelanin", "pheomelanin", "oxy_deoxy_hemoglobin", "bilirubin", "carotene", "ita_angle_continuum"],
            "pigment_neutral_micro_surface": true
        },
        "fields_m64": {
            "lattices": ["parenchymal_density", "cortical_bmd_g_cm3", "trabecular_marrow_density"]
        },
        "ontology_corpora": ["Bio2RDF", "FMA", "UBERON", "CL", "SNOMED", "LOINC", "HPO", "DOID", "MONDO"],
        "clean_chain_of_title": {
            "permitted_sources": ["NIH Visible Human Project (0.33mm CT/MRI/Cryosection)", "1918 Gray/Lewis Public Domain", "ISO 7250-1", "Bio2RDF", "MIT/Apache-2.0 first-party compute"],
            "forbidden_sources": ["CC-BY-SA meshes (Z-Anatomy, BodyParts3D)", "third-party CC-BY-4.0 organ meshes (HuBMAP CCF/HRA, TotalSegmentator)"]
        },
        "offline_sanctuary_package": "Uniform signed air-gap .hmc + .q42 + .qar volume sets with zero on-demand organ network fetches"
    })
}
