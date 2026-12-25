// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

mod gates;
mod scheduling;

pub(super) fn build_minimal_test_glb() -> Vec<u8> {
    let positions: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let indices: [u16; 3] = [0, 1, 2];
    let mut bin_chunk = Vec::new();
    for f in positions {
        bin_chunk.extend_from_slice(&f.to_le_bytes());
    }
    for idx in indices {
        bin_chunk.extend_from_slice(&idx.to_le_bytes());
    }
    while bin_chunk.len() % 4 != 0 {
        bin_chunk.push(0);
    }
    let gltf_json = json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "name": "TrellisRoot", "mesh": 0 }],
        "meshes": [{
            "name": "TrellisMesh",
            "primitives": [{
                "attributes": { "POSITION": 0 },
                "indices": 1
            }]
        }],
        "buffers": [{ "byteLength": bin_chunk.len() }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": 36 },
            { "buffer": 0, "byteOffset": 36, "byteLength": 6 }
        ],
        "accessors": [
            {
                "bufferView": 0,
                "componentType": 5126,
                "count": 3,
                "type": "VEC3",
                "min": [0.0, 0.0, 0.0],
                "max": [1.0, 1.0, 0.0]
            },
            {
                "bufferView": 1,
                "componentType": 5123,
                "count": 3,
                "type": "SCALAR"
            }
        ]
    });
    let mut json_bytes = serde_json::to_vec(&gltf_json).unwrap();
    while json_bytes.len() % 4 != 0 {
        json_bytes.push(b' ');
    }
    let total_len = 12 + 8 + json_bytes.len() + 8 + bin_chunk.len();
    let mut glb_bytes = Vec::with_capacity(total_len);
    glb_bytes.extend_from_slice(b"glTF");
    glb_bytes.extend_from_slice(&2u32.to_le_bytes());
    glb_bytes.extend_from_slice(&(total_len as u32).to_le_bytes());
    glb_bytes.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    glb_bytes.extend_from_slice(&0x4E4F534Au32.to_le_bytes());
    glb_bytes.extend_from_slice(&json_bytes);
    glb_bytes.extend_from_slice(&(bin_chunk.len() as u32).to_le_bytes());
    glb_bytes.extend_from_slice(&0x004E4942u32.to_le_bytes());
    glb_bytes.extend_from_slice(&bin_chunk);
    glb_bytes
}

pub(super) fn passing_mechanical_gate(nvml_joules: Option<f64>) -> ColabMechanicalGateReport {
    ColabMechanicalGateReport {
        vulkan_holo_raymarch_verified: true,
        multi_backend_wgsl_webgl2_verified: true,
        epistemic_vis_only_gate_verified: true,
        domain_invariant_sweeps_verified: true,
        prolog_sentinel_42mib_zero_heap_verified: true,
        whole_file_crc32c_verified: true,
        nvml_measured_joules: nvml_joules,
        peak_sentinel_arena_bytes: 12 * 1024 * 1024,
        webgl2_texture_units_used: Some(8),
        resident_asset_entry_gpu_bytes: Some(256),
        ieee_strict_no_contraction_verified: Some(true),
        impostor_silhouette_psnr_db: Some(38.4),
        gate_validator_binary_sha256: Some("0".repeat(64)),
        notes: Some("Verified on Colab A100".into()),
    }
}

#[test]
fn safe_component_blocks_traversal_and_separators() {
    assert!(validate_safe_component("colab-17000000-deadbeef", "job_id").is_ok());
    assert!(validate_safe_component("output_asset.glb", "filename").is_ok());
    assert!(validate_safe_component("../escape.glb", "filename").is_err());
    assert!(validate_safe_component("sub/dir.glb", "filename").is_err());
    assert!(validate_safe_component("sub\\dir.glb", "filename").is_err());
    assert!(validate_safe_component(".hidden", "filename").is_err());
    assert!(validate_safe_component("C:drive.glb", "filename").is_err());
}

#[test]
fn endpoint_url_requires_https_except_loopback() {
    assert!(validate_worker_endpoint_url("https://my-tunnel.trycloudflare.com").is_ok());
    assert!(validate_worker_endpoint_url("http://127.0.0.1:8099").is_ok());
    assert!(validate_worker_endpoint_url("http://localhost:8099").is_ok());
    assert!(validate_worker_endpoint_url("http://remote-host.example.com:8099").is_err());
    assert!(validate_worker_endpoint_url("https://host.example.com?token=secret").is_err());
}

#[test]
fn routines_catalog_lists_all_six_canonical_routines_and_decision_matrix() {
    let cat = routines_catalog_json();
    assert!(cat["decision_matrix"].is_object());
    let arr = cat["routines"].as_array().expect("routines array");
    assert_eq!(arr.len(), 6);
    assert_eq!(arr[0]["id"], "trellis2_image_to_3d");
    assert_eq!(arr[1]["id"], "trellis2_multiview_to_3d");
    assert_eq!(arr[2]["id"], "hunyuan3d_shape_and_pbr");
    assert_eq!(arr[3]["id"], "partcrafter_decompose_3d");
    assert_eq!(arr[4]["id"], "unirig_auto_skeleton");
    assert_eq!(arr[5]["id"], "ontology_compile_q42");
}

#[test]
fn cli_rejects_plaintext_token_flag() {
    let err = run_cli(&[
        "configure".into(),
        "--url".into(),
        "https://example.trycloudflare.com".into(),
        "--token".into(),
        "secret123".into(),
    ])
    .expect_err("must reject --token on CLI");
    assert!(err.contains("--token-stdin"));
}

#[test]
fn biosphere_nonfiction_blocks_trellis2_without_evidence_and_allows_ontology_compile_q42() {
    // Non-fiction biosphere 3D generation without evidence_q42 must be blocked before spending Colab Compute Units
    let err = enforce_biosphere_gate_for_routine(
        None,
        "trellis2_image_to_3d",
        Some("biosphere"),
        Some("nonexistent-taxon-xyz"),
        Some(false),
        None,
    )
    .expect_err("biosphere non-fiction without evidence must block trellis2_image_to_3d");
    assert!(err.contains("requires sourced evidence"));

    // Conversely, ontology_compile_q42 is the evidence path (`compile_q42`) and must be allowed without prior evidence
    let ok = enforce_biosphere_gate_for_routine(
        None,
        "ontology_compile_q42",
        Some("biosphere"),
        Some("nonexistent-taxon-xyz"),
        Some(false),
        None,
    );
    assert!(ok.is_ok());
}

#[test]
fn mock_drive_queue_trellis2_round_trip_seals_holographic_10d_v2_and_changelog() {
    use qualia_core_db::container_10d::{
        decode_container_manifold_identity, header::Container10dHeader,
        integrity::verify_whole_file_crc32c, TypedFieldRecord,
        FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE,
    };

    let _env_lock = crate::operator::TEST_ENV_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let prev_bookmark_root = std::env::var("SYNTH_BOOKMARK_ROOT").ok();

    let stamp = format!("test-colab-dq-{}-{}", std::process::id(), now_secs());
    let temp_base = std::env::temp_dir().join(&stamp);
    let drive_root = temp_base.join("drive");
    let out_10d_dir = temp_base.join("converted-10d");
    fs::create_dir_all(drive_root.join("queue").join("completed")).unwrap();

    let job_id = format!("colab-test-{}", std::process::id());
    let completed_job_dir = drive_root.join("queue").join("completed").join(&job_id);
    fs::create_dir_all(&completed_job_dir).unwrap();

    let glb_bytes = build_minimal_test_glb();
    let glb_sha = sha256_hex(&glb_bytes);
    fs::write(completed_job_dir.join("output.glb"), &glb_bytes).unwrap();

    let ovoxel_sidecar = json!({
        "schema": "synth.ovoxel-volumetric-sidecar/v1",
        "target_10d_sections": { "holo_field_kind": "0x0306", "vox0_section_type": 22 },
        "voxel_resolution": 1024,
        "voxel_size_m": 0.0009765625,
        "occupied_voxel_sample_count": 128,
        "aabb_min": [-0.5, -0.5, -0.5],
        "aabb_max": [0.5, 0.5, 0.5],
        "octant_density": [0.125, 0.125, 0.125, 0.125, 0.125, 0.125, 0.125, 0.125],
        "m64_holo_segments": [{
            "segment_index": 0,
            "local_origin": [0.0, 0.0, 0.0],
            "scale_bounds": [0.5, 0.5, 0.5],
            "sdf_harmonics_k0_k11": [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            "max_raymarch_steps": 24
        }],
        "vox0_dag_nodes": [{
            "child_mask": 0,
            "leaf_mask": 255,
            "coord": [0.0, 0.0, 0.0],
            "base_color_rgb": [0.8, 0.7, 0.6],
            "roughness": 0.4,
            "metallic": 0.1,
            "opacity": 1.0
        }]
    });
    let ovoxel_bytes = serde_json::to_vec_pretty(&ovoxel_sidecar).unwrap();
    let ovoxel_sha = sha256_hex(&ovoxel_bytes);
    fs::write(completed_job_dir.join("output.ovoxel.json"), &ovoxel_bytes).unwrap();

    let receipt = ColabJobReceipt {
        schema: COLAB_JOB_RECEIPT_SCHEMA.into(),
        job_id: job_id.clone(),
        routine: "trellis2_image_to_3d".into(),
        status: "completed".into(),
        error: None,
        hardware_profile: Some(ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan),
        colab_hardware: ColabHardwareTelemetry {
            gpu_name: "NVIDIA A100-SXM4-40GB".into(),
            vram_total_mib: 40960,
            vram_peak_mib: 22400,
            system_ram_total_mib: 85000,
            system_ram_peak_mib: 12000,
            cuda_version: "12.4".into(),
            torch_version: "2.5.1+cu124".into(),
        },
        timing: ColabTimingTelemetry {
            started_at_epoch_s: 1700000000,
            completed_at_epoch_s: 1700000022,
            wall_time_ms: 22000,
            estimated_energy_joules: Some(6600.0),
        },
        model_provenance: json!({
            "model_id": "microsoft/TRELLIS.2-4B",
            "model_license": "MIT",
            "seed": 42,
            "resolution": 1024
        }),
        outputs: vec![
            ColabOutputDescriptor {
                role: "mesh_glb".into(),
                filename: "output.glb".into(),
                sha256: glb_sha,
                bytes: glb_bytes.len() as u64,
            },
            ColabOutputDescriptor {
                role: "ovoxel_sidecar".into(),
                filename: "output.ovoxel.json".into(),
                sha256: ovoxel_sha,
                bytes: ovoxel_bytes.len() as u64,
            },
        ],
        ovoxel_summary: Some(ovoxel_sidecar),
        ..Default::default()
    };
    fs::write(
        completed_job_dir.join("receipt.json"),
        serde_json::to_vec_pretty(&receipt).unwrap(),
    )
    .unwrap();

    std::env::set_var("SYNTH_BOOKMARK_ROOT", &temp_base);
    let res = ingest::ingest_colab_job(
        None,
        ColabArg {
            action: Some("ingest".into()),
            job_id: Some(job_id.clone()),
            drive_queue_dir: Some(drive_root.to_string_lossy().into_owned()),
            out_dir: Some(out_10d_dir.to_string_lossy().into_owned()),
            spdx_license: Some("CC-BY-NC-ND-4.0".into()),
            creator: Some("Timothy Charles Holborn".into()),
            attribution_notice: Some("Copyright (c) 2026 Timothy Charles Holborn".into()),
            asset_uri: Some("urn:qualia:poiesis:test-colab-trellis2".into()),
            auto_convert_10d: Some(true),
            ..ColabArg::default()
        },
    )
    .expect("ingest_colab_job must succeed");

    assert_eq!(res["status"], "converted_10d_v2");
    assert_eq!(res["quarantine_state"], "collected_staged_quarantine");
    assert_eq!(res["sanctuary_quarantine"]["collect_not_activate"], true);

    let arch_path = PathBuf::from(
        res["convert_3d_receipt"]["archetype_10d_path"]
            .as_str()
            .expect("archetype_10d_path"),
    );
    assert!(arch_path.is_file());
    assert!(out_10d_dir.join("output.ovoxel.json").is_file());
    assert!(out_10d_dir.join("output-provenance.n3").is_file());
    assert!(out_10d_dir.join("manifest.q42.yaml").is_file());

    // Verify sealed .10d v2 CRC32C and HOLO 0x0306 presence
    let mut arch_bytes = fs::read(&arch_path).unwrap();
    assert!(verify_whole_file_crc32c(&mut arch_bytes).is_ok());
    let hdr = Container10dHeader::parse(&arch_bytes).unwrap();
    let mut scratch = [TypedFieldRecord::default(); 32];
    let mut fields = [TypedFieldRecord::default(); 32];
    let (_, fcount) =
        decode_container_manifold_identity(&arch_bytes, &hdr, &[], &mut scratch, &mut fields)
            .unwrap();
    assert!(fields[..fcount]
        .iter()
        .any(|f| f.kind == FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE));

    // Verify .synth/changelog.json records TRELLIS.2-4B SoftwareAgentRecord and Colab A100 HarnessEnvironmentRecord
    let cl_bytes = fs::read(out_10d_dir.join(".synth").join("changelog.json")).unwrap();
    let cl_val: Value = serde_json::from_slice(&cl_bytes).unwrap();
    let rev0 = &cl_val["revisions"][0];
    assert_eq!(rev0["agent"]["agent_id"], "microsoft/TRELLIS.2-4B");
    assert!(rev0["harness"]["gpu_backend"]
        .as_str()
        .unwrap()
        .contains("NVIDIA A100-SXM4-40GB"));
    assert_eq!(rev0["economics"]["wall_time_ms"], 22000);

    if let Some(prev) = prev_bookmark_root {
        std::env::set_var("SYNTH_BOOKMARK_ROOT", prev);
    } else {
        std::env::remove_var("SYNTH_BOOKMARK_ROOT");
    }
    let _ = fs::remove_dir_all(&temp_base);
}
