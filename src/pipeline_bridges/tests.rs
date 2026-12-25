// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

use super::*;
use crate::h6_master_export::{sha256_hex as h6_sha256_hex, QAC_SPATIAL_V1_MAGIC};
use serde_json::json;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_SEQ: AtomicU64 = AtomicU64::new(1);

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(label: &str) -> Self {
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "synth-pipeline-bridges-{label}-{}-{seq}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp test dir");
        Self(dir)
    }
    fn path(&self) -> &Path { &self.0 }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

fn s(v: &str) -> String { v.to_string() }

fn sample_burst_req(master: &Path, derived: &Path, backend: Value, maturity: &str, attested: bool) -> Value {
    json!({
        "requester_tier": "H0",
        "job": { "mode": "proof_render", "target_tier": "H4" },
        "backend": backend,
        "master_path": master.display().to_string(),
        "derived_cache_output_path": derived.display().to_string(),
        "read_only_master": true,
        "max_output_bytes": 65536,
        "maturity": {
            "source_master_maturity": maturity,
            "derived_cache_maturity": maturity,
            "human_steward_attested": attested,
            "attested_solely_by_probabilistic_agent": false,
            "uses_legacy_hex_color_fallback": false
        },
        "odrl_policy": {
            "policy_id": "PC-PAYDOWN-1.0",
            "free_for_natural_persons": true,
            "perpetual_fees_prohibited": true,
            "attribution_required": true
        }
    })
}

#[test]
fn all_eight_mcp_tool_schemas_are_unique_underscore_and_strict() {
    let tools = pipeline_mcp_tools();
    assert_eq!(tools.len(), 8);
    let expected = [
        "synth_qprod", "synth_cook_dag", "synth_upgrade_assets",
        "synth_build_cotter_watercourse", "synth_burst_offload",
        "synth_h6_master_export", "synth_hero_materials",
        "synth_auto_realism",
    ];
    let mut seen = BTreeSet::new();
    for tool in &tools {
        assert!(expected.contains(&tool.name.as_str()), "unexpected tool {}", tool.name);
        assert!(seen.insert(tool.name.as_str()), "duplicate tool {}", tool.name);
        assert!(!tool.name.contains('.') && !tool.name.contains('-'));
        assert!(tool.name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'));
        assert!(!tool.description.trim().is_empty());
        let schema = tool.input_schema.as_object().expect("schema object");
        assert_eq!(schema.get("type").and_then(Value::as_str), Some("object"));
        assert_eq!(schema.get("additionalProperties").and_then(Value::as_bool), Some(false));
        assert!(schema.get("properties").is_some_and(Value::is_object));
    }
    assert!(dispatch_pipeline_mcp("synth_nonexistent_tool", json!({})).is_none());
}

#[test]
fn cli_help_and_unknown_subcommands_behave_cleanly() {
    for args in [vec![], vec![s("--help")], vec![s("-h")], vec![s("dispatch"), s("--help")]] {
        assert!(run_burst_offload_cli(&args).is_ok());
    }
    assert!(run_burst_offload_cli(&[s("unknown-op")]).is_err());

    for args in [vec![], vec![s("--help")], vec![s("-h")], vec![s("plan"), s("--help")]] {
        assert!(run_h6_master_export_cli(&args).is_ok());
    }
    assert!(run_h6_master_export_cli(&[s("unknown-op")]).is_err());

    for args in [vec![], vec![s("--help")], vec![s("-h")], vec![s("validate"), s("--help")]] {
        assert!(run_hero_materials_cli(&args).is_ok());
    }
    assert!(run_hero_materials_cli(&[s("unknown-op")]).is_err());
}

#[test]
fn burst_offload_dispatch_verify_and_path_isolation() {
    let tmp = TempDirGuard::new("burst");
    let master_path = tmp.path().join("oak.hmc");
    fs::write(&master_path, b"QBDL\x01\x00\x00\x00IMMUTABLE-MASTER-TEST-FIXTURE").unwrap();
    let derived_path = tmp.path().join("out").join("oak-h4.qdrv");
    let seed_hex = "42".repeat(32);

    let colab = json!({ "kind": "colab_burst", "tier": "A1", "endpoint_or_queue": "queue://local" });
    let ok = dispatch_pipeline_mcp("synth_burst_offload", json!({
        "action": "dispatch",
        "worker_seed_hex": seed_hex,
        "request": sample_burst_req(&master_path, &derived_path, colab, "M1", true),
    })).expect("tool exists").expect("dispatch ok");
    assert_eq!(ok["master_unchanged"], true);
    assert_eq!(ok["qecp_verified"], true);
    assert_eq!(ok["pre_master_sha256_hex"], ok["post_master_sha256_hex"]);
    assert_eq!(ok["qecp_algorithm"], "Ed25519+ML-DSA-87");
    let receipt_path = ok["receipt_path"].as_str().unwrap().to_string();

    let verified = dispatch_pipeline_mcp("synth.burst.offload", json!({
        "action": "verify",
        "master_path": master_path.display().to_string(),
        "derived_cache_path": derived_path.display().to_string(),
        "receipt_path": receipt_path,
        "trusted_pk_seed_hex": seed_hex,
    })).expect("dot-normalized tool exists").expect("verify ok");
    assert_eq!(verified["qecp_verified"], true);
    assert_eq!(verified["trusted_pk_pinned"], true);

    let ws = json!({ "kind": "local_workstation", "endpoint": "local://ws" });
    let err = dispatch_pipeline_mcp("synth_burst_offload", json!({
        "action": "dispatch",
        "worker_seed_hex": seed_hex,
        "request": sample_burst_req(&master_path, &master_path, ws.clone(), "M1", true),
    })).unwrap().unwrap_err();
    assert_eq!(err.code, "permission_denied");

    let err_dir = dispatch_burst_offload_mcp(json!({
        "action": "dispatch",
        "worker_seed_hex": seed_hex,
        "derived_cache_dir": tmp.path().display().to_string(),
        "request": sample_burst_req(&master_path, &tmp.path().join("other.qdrv"), ws.clone(), "M0", false),
    })).unwrap_err();
    assert!(err_dir.contains("overlap") || err_dir.contains("Refusing"));

    let err_zero = dispatch_burst_offload_mcp(json!({
        "action": "dispatch",
        "worker_seed_hex": "00".repeat(32),
        "request": sample_burst_req(&master_path, &tmp.path().join("z.qdrv"), ws, "M0", false),
    })).unwrap_err();
    assert!(err_zero.contains("all zeros"));
}

#[test]
fn h6_master_export_plan_export_isolation_and_qac_fail_closed() {
    let tmp = TempDirGuard::new("h6");
    let master_path = tmp.path().join("scene.hmc");
    let master_bytes = b"QBDL\x01\x00\x00\x00H6-MASTER-IMMUTABLE".to_vec();
    fs::write(&master_path, &master_bytes).unwrap();
    let master_sha = h6_sha256_hex(&master_bytes);

    let topology = json!({
        "master_width": 4, "master_height": 2, "tile_cols": 2, "tile_rows": 1,
        "host_count": 1, "gpu_count": 1, "display_count": 1, "overscan_fraction": 0.0,
        "master_sha256_hex": master_sha,
        "workers": [{ "host_index": 0, "adapter_index": 0, "ema_gpu_ms": 4.0, "online": true }]
    });
    let plan = dispatch_h6_master_export_mcp(json!({ "action": "plan", "spec": topology }))
        .expect("plan ok");
    assert_eq!(plan["plan"]["tile_count"], 2);

    let px = vec![json!([0.5, 0.5, 0.5, 1.0]); 4];
    let export_spec = json!({
        "topology": topology,
        "master_path": master_path.display().to_string(),
        "out_dir": tmp.path().join("export_out").display().to_string(),
        "fps": 24.0,
        "harding_mode": "FailClosed",
        "temporal_frames": [
            { "frame_index": 0, "mean_relative_luma": 0.25, "mean_red_chroma_delta": 0.0 },
            { "frame_index": 1, "mean_relative_luma": 0.26, "mean_red_chroma_delta": 0.0 }
        ],
        "tiles": [
            { "tile_id": 0, "col": 0, "row": 0, "width": 2, "height": 2, "linear_rgba": px },
            { "tile_id": 1, "col": 1, "row": 0, "width": 2, "height": 2, "linear_rgba": px }
        ]
    });
    let exported = dispatch_h6_master_export_mcp(json!({ "action": "export", "spec": export_spec.clone() }))
        .expect("export ok");
    assert_eq!(exported["verified_master_sha256_hex"], master_sha);
    assert_eq!(exported["cmaf_manifest"]["seam_report"]["passed"], true);

    let err = dispatch_pipeline_mcp("synth_h6_master_export", json!({
        "action": "export", "spec": export_spec, "out_dir": tmp.path().display().to_string()
    })).unwrap().unwrap_err();
    assert_eq!(err.code, "permission_denied");

    let bad_qac = tmp.path().join("bad.qac");
    let mut bad_bytes = QAC_SPATIAL_V1_MAGIC.to_vec();
    bad_bytes.extend_from_slice(&[0u8; 4]);
    fs::write(&bad_qac, bad_bytes).unwrap();
    assert!(dispatch_h6_master_export_mcp(json!({
        "action": "verify_qac", "qac_path": bad_qac.display().to_string(), "expected_master_sha256": master_sha
    })).is_err());

    let bad_spec = tmp.path().join("bad_spec.json");
    fs::write(&bad_spec, b"{not valid json").unwrap();
    assert!(run_h6_master_export_cli(&[s("plan"), s("--spec"), bad_spec.display().to_string()]).is_err());
}

#[test]
fn hero_materials_cook_dag_upgrade_assets_cotter_and_qprod_guards() {
    let tmp = TempDirGuard::new("guards");
    let catalog_dir = tmp.path().join("catalog");
    fs::create_dir_all(&catalog_dir).unwrap();

    let err_hm = dispatch_pipeline_mcp("synth_hero_materials", json!({
        "action": "compile_material",
        "catalog_root": catalog_dir.display().to_string(),
        "material_id": "safe_id",
        "out_dir": catalog_dir.join("out").display().to_string()
    })).unwrap().unwrap_err();
    assert_eq!(err_hm.code, "permission_denied");

    assert!(dispatch_hero_materials_mcp(json!({
        "action": "compile_material",
        "catalog_root": catalog_dir.display().to_string(),
        "material_id": "../escape",
        "out_dir": tmp.path().join("hm_out").display().to_string()
    })).is_err());

    let fake_hmc = tmp.path().join("master.hmc");
    fs::write(&fake_hmc, b"QBDL").unwrap();
    let err_cd = dispatch_pipeline_mcp("synth_cook_dag", json!({
        "hmc_path": fake_hmc.display().to_string(), "tier": "H3", "out_dir": tmp.path().display().to_string()
    })).unwrap().unwrap_err();
    assert_eq!(err_cd.code, "permission_denied");
    assert!(dispatch_pipeline_mcp("synth_cook_dag", json!({ "hmc_path": fake_hmc.display().to_string(), "tier": "H9" })).unwrap().is_err());
    assert!(dispatch_pipeline_mcp("synth_cook_dag", json!({ "hmc_path": fake_hmc.display().to_string(), "tier": "H2", "emit_exr_16bit": true })).unwrap().is_err());

    let repo = tmp.path().join("repo");
    fs::create_dir_all(&repo).unwrap();
    let legacy_n3 = repo.join("legacy.n3");
    let orig_text = b"@prefix ex: <https://example.org/> . ex:a ex:b \"legacy\" .\n";
    fs::write(&legacy_n3, orig_text).unwrap();
    let up = dispatch_pipeline_mcp("synth_upgrade_assets", json!({ "root": repo.display().to_string() }))
        .unwrap().expect("dry run ok");
    assert_eq!(up["dry_run"], true);
    assert_eq!(fs::read(&legacy_n3).unwrap(), orig_text);
    assert!(dispatch_pipeline_mcp("synth_upgrade_assets", json!({ "root": repo.display().to_string(), "dry_run": "false" })).unwrap().is_err());
    let err_arch = dispatch_pipeline_mcp("synth_upgrade_assets", json!({
        "root": repo.display().to_string(), "archive_dir": repo.join("arch").display().to_string()
    })).unwrap().unwrap_err();
    assert_eq!(err_arch.code, "permission_denied");

    assert!(dispatch_pipeline_mcp("synth_build_cotter_watercourse", json!({ "out_hmc": fake_hmc.display().to_string() })).unwrap().is_err());
    assert!(dispatch_pipeline_mcp("synth_build_cotter_watercourse", json!({ "out_hmc": tmp.path().join("new.hmc").display().to_string(), "chunks_per_axis": 17 })).unwrap().is_err());

    let ledger = tmp.path().join("qprod_ledger.json");
    let init = dispatch_pipeline_mcp("synth_qprod", json!({
        "action": "init", "ledger_path": ledger.display().to_string(),
        "chronicle_did": "did:q42:test:bridge", "title": "Bridge Test",
        "subject_kind": "CharacterizedForm", "target_maturity": "M1"
    })).unwrap().expect("qprod init ok");
    assert_eq!(init["status"], "ok");
    let st = dispatch_pipeline_mcp("synth_qprod", json!({ "action": "status", "ledger_path": ledger.display().to_string() }))
        .unwrap().expect("qprod status ok");
    assert_eq!(st["stage_code"], "STAGE-1:DISCOVER");
}
