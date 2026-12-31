//! Unit tests for Synth Workspace settings, project/run layout, GC, and legacy relocation.

use super::*;
use serde_json::json;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

struct WorkspaceTestEnv {
    base: PathBuf,
    prev_cfg: Option<String>,
    prev_out: Option<String>,
    prev_in: Option<String>,
    _lock: std::sync::MutexGuard<'static, ()>,
}

impl WorkspaceTestEnv {
    fn new(tag: &str) -> Self {
        let lock = crate::operator::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!(
            "synth-ws-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&base).unwrap();
        let prev_cfg = std::env::var("SYNTH_WORKSPACE_CONFIG").ok();
        let prev_out = std::env::var("SYNTH_OUTPUT_ROOT").ok();
        let prev_in = std::env::var("SYNTH_INPUT_ROOT").ok();
        std::env::set_var("SYNTH_WORKSPACE_CONFIG", base.join("workspace.json"));
        std::env::remove_var("SYNTH_OUTPUT_ROOT");
        std::env::remove_var("SYNTH_INPUT_ROOT");
        Self {
            base,
            prev_cfg,
            prev_out,
            prev_in,
            _lock: lock,
        }
    }
}

impl Drop for WorkspaceTestEnv {
    fn drop(&mut self) {
        match &self.prev_cfg {
            Some(v) => std::env::set_var("SYNTH_WORKSPACE_CONFIG", v),
            None => std::env::remove_var("SYNTH_WORKSPACE_CONFIG"),
        }
        match &self.prev_out {
            Some(v) => std::env::set_var("SYNTH_OUTPUT_ROOT", v),
            None => std::env::remove_var("SYNTH_OUTPUT_ROOT"),
        }
        match &self.prev_in {
            Some(v) => std::env::set_var("SYNTH_INPUT_ROOT", v),
            None => std::env::remove_var("SYNTH_INPUT_ROOT"),
        }
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn set_root_persists_skeleton_and_redirects_legacy_repo_production() {
    let env = WorkspaceTestEnv::new("set-root");
    let ext_out = env.base.join("synth-output");
    let in_root = env.base.join("github-in");
    fs::create_dir_all(&in_root).unwrap();

    let res = dispatch(WorkspaceArg {
        action: Some("set_root".into()),
        output_root: Some(ext_out.display().to_string()),
        input_root: Some(in_root.display().to_string()),
        ..WorkspaceArg::default()
    })
    .unwrap();
    assert_eq!(res["ok"], true);
    assert!(ext_out.join("projects").is_dir());
    assert!(ext_out.join("colab").is_dir());
    assert!(ext_out.join("scratch").is_dir());
    assert!(ext_out.join("legacy-runs").is_dir());
    assert!(ext_out.join(".synth").join(".gitignore").is_file());

    // Simulate stale client config pointing SYNTH_OUTPUT_ROOT at `<repo>/synth/production`
    let fake_legacy = env.base.join("synth").join("production");
    std::env::set_var("SYNTH_OUTPUT_ROOT", &fake_legacy);
    assert_eq!(effective_output_root().unwrap(), ext_out);

    // Explicit non-legacy SYNTH_OUTPUT_ROOT override is respected
    let custom_override = env.base.join("custom-override");
    fs::create_dir_all(&custom_override).unwrap();
    std::env::set_var("SYNTH_OUTPUT_ROOT", &custom_override);
    assert_eq!(effective_output_root().unwrap(), custom_override);
}

#[test]
fn allocate_project_run_creates_structured_hierarchy_and_refuses_traversal() {
    let env = WorkspaceTestEnv::new("alloc-run");
    let root = env.base.join("synth-output");

    assert!(allocate_project_run(&root, "../escape", None).is_err());
    assert!(allocate_project_run(&root, "good-proj", Some("bad/run")).is_err());

    let run = allocate_project_run(&root, "corymbia-aparrerinja", Some("run-001")).unwrap();
    assert!(run.staged_dir.is_dir());
    assert!(run.artifacts_dir.is_dir());
    assert!(run.previews_dir.is_dir());
    assert!(run.receipts_dir.is_dir());
    assert!(run.scratch_dir.is_dir());
    assert!(run.project_dir.join(PROJECT_MARKER_FILE).is_file());
    assert!(run.run_dir.join(RUN_MARKER_FILE).is_file());

    // Create-only: duplicate run_id is refused
    assert!(allocate_project_run(&root, "corymbia-aparrerinja", Some("run-001")).is_err());
}

#[test]
fn clean_workspace_purges_garbage_and_prunes_unpromoted_runs_while_protecting_secrets_and_staged() {
    let env = WorkspaceTestEnv::new("clean");
    let root = env.base.join("synth-output");
    let r1 = allocate_project_run(&root, "eco-tree", Some("run-01")).unwrap();
    let r2 = allocate_project_run(&root, "eco-tree", Some("run-02")).unwrap();
    let r3 = allocate_project_run(&root, "eco-tree", Some("run-03")).unwrap();

    // Stamp deterministic creation timestamps and mark run-01 as promoted (must NOT be pruned)
    fs::write(
        r1.run_dir.join(RUN_MARKER_FILE),
        serde_json::to_vec(&json!({
            "schema": RUN_MARKER_SCHEMA,
            "project": "eco-tree",
            "run_id": "run-01",
            "created_at_unix": 100,
            "promoted": true
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        r2.run_dir.join(RUN_MARKER_FILE),
        serde_json::to_vec(&json!({
            "schema": RUN_MARKER_SCHEMA,
            "project": "eco-tree",
            "run_id": "run-02",
            "created_at_unix": 200,
            "promoted": false
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        r3.run_dir.join(RUN_MARKER_FILE),
        serde_json::to_vec(&json!({
            "schema": RUN_MARKER_SCHEMA,
            "project": "eco-tree",
            "run_id": "run-03",
            "created_at_unix": 300,
            "promoted": false
        }))
        .unwrap(),
    )
    .unwrap();

    // Protected files
    let secret_file = root.join(".synth").join("secrets.json");
    fs::write(&secret_file, br#"{"token":"keep-me"}"#).unwrap();
    let staged_asset = r3.staged_dir.join("master.10d");
    fs::write(&staged_asset, b"HOLO-MASTER").unwrap();
    let good_artifact = r3.artifacts_dir.join("tree.hmc");
    fs::write(&good_artifact, b"HMC-BUNDLE").unwrap();

    // Garbage files & folders
    let browser_prof = root.join("legacy-runs").join("wave1").join("browser-profile");
    fs::create_dir_all(&browser_prof).unwrap();
    fs::write(browser_prof.join("Cache.bin"), vec![7u8; 4096]).unwrap();

    let cargo_embed = root.join("legacy-runs").join("wave1").join("target");
    fs::create_dir_all(&cargo_embed).unwrap();
    fs::write(cargo_embed.join("CACHEDIR.TAG"), b"Signature: 8a477f597d28d172789f06886806bc55").unwrap();
    fs::write(cargo_embed.join("dummy.pdb"), vec![9u8; 2048]).unwrap();

    let stray_dxf = root.join("legacy-runs").join("wave1").join("mesh.dxf");
    fs::write(&stray_dxf, b"0\nSECTION\n").unwrap();
    fs::write(r3.scratch_dir.join("temp.bin"), b"scratch").unwrap();

    // Dry-run leaves everything untouched
    let dry = dispatch(WorkspaceArg {
        action: Some("clean".into()),
        target_dir: Some(root.display().to_string()),
        include_dxf: Some(true),
        keep_latest_runs: Some(1),
        apply: Some(false),
        ..WorkspaceArg::default()
    })
    .unwrap();
    assert_eq!(dry["mode"], "dry_run");
    assert!(browser_prof.exists());
    assert!(r2.run_dir.exists());

    // Apply cleans garbage + prunes run-02 (keeping latest 1 unpromoted run-03, plus promoted run-01)
    let applied = dispatch(WorkspaceArg {
        action: Some("clean".into()),
        target_dir: Some(root.display().to_string()),
        include_dxf: Some(true),
        keep_latest_runs: Some(1),
        apply: Some(true),
        ..WorkspaceArg::default()
    })
    .unwrap();
    assert_eq!(applied["ok"], true);
    assert_eq!(applied["mode"], "applied");
    assert!(!browser_prof.exists());
    assert!(!cargo_embed.exists());
    assert!(!stray_dxf.exists());
    assert!(!r2.run_dir.exists());
    assert!(r1.run_dir.exists(), "promoted run-01 must be preserved");
    assert!(r3.run_dir.exists(), "latest run-03 must be preserved");
    assert!(r3.scratch_dir.is_dir() && !r3.scratch_dir.join("temp.bin").exists());
    assert!(secret_file.is_file(), ".synth/secrets.json must be preserved");
    assert!(staged_asset.is_file(), "staged/ master must be preserved");
    assert!(good_artifact.is_file(), "artifacts/ HMC must be preserved");
}

#[test]
fn relocate_legacy_production_purges_garbage_and_moves_waves_to_external_root() {
    let env = WorkspaceTestEnv::new("relocate");
    let legacy = env.base.join("legacy-production");
    let ext_root = env.base.join("synth-output");
    fs::create_dir_all(legacy.join(".synth")).unwrap();
    fs::write(legacy.join(".synth").join("bookmarks.json"), b"{}").unwrap();
    fs::create_dir_all(legacy.join("colab-neural").join("job1")).unwrap();
    fs::write(legacy.join("colab-neural").join("job1").join("mesh.10d"), b"10D").unwrap();
    fs::create_dir_all(legacy.join("anatomy-wave1").join("browser-profile")).unwrap();
    fs::write(legacy.join("anatomy-wave1").join("browser-profile").join("blob"), b"junk").unwrap();
    fs::write(legacy.join("anatomy-wave1").join("heart.10d"), b"HEART").unwrap();

    let rep = dispatch(WorkspaceArg {
        action: Some("relocate".into()),
        from_dir: Some(legacy.display().to_string()),
        output_root: Some(ext_root.display().to_string()),
        apply: Some(true),
        ..WorkspaceArg::default()
    })
    .unwrap();
    assert_eq!(rep["ok"], true);
    assert!(ext_root.join(".synth").join("bookmarks.json").is_file());
    assert!(ext_root.join("colab").join("colab-neural").join("job1").join("mesh.10d").is_file());
    assert!(ext_root.join("legacy-runs").join("anatomy-wave1").join("heart.10d").is_file());
    assert!(!ext_root.join("legacy-runs").join("anatomy-wave1").join("browser-profile").exists());
}

#[test]
fn mcp_synth_workspace_and_project_scoped_produce_present_work_end_to_end() {
    use qualia_mcp::authoring::AuthoringBackend;
    let env = WorkspaceTestEnv::new("mcp-e2e");
    let ext_root = env.base.join("synth-output");
    let mut mcp = crate::mcp_full::StandaloneSynthMcp::default();

    let set_res = mcp
        .call(
            "synth_workspace",
            json!({
                "action": "set_root",
                "output_root": ext_root.display().to_string()
            }),
        )
        .unwrap();
    assert_eq!(set_res["ok"], true);

    let prod = mcp
        .call(
            "synth_produce_present",
            json!({
                "source": r#"let mut asset = { files: [{ key: "hello.txt", kind: "txt", text: "structured-run" }] };"#,
                "project": "demo-proj",
                "run_id": "run-mcp-01",
                "out_hmc": "demo.hmc",
                "export_dir": "export",
                "present_html": "demo.html",
                "strict_replay": true
            }),
        )
        .unwrap();
    assert_eq!(prod["strict_replay_verified"], true);
    let run_dir = ext_root
        .join("projects")
        .join("demo-proj")
        .join("runs")
        .join("run-mcp-01");
    assert!(run_dir.join("artifacts").join("demo.hmc").is_file());
    assert!(run_dir.join("artifacts").join("export").join("hello.txt").is_file());
    assert!(run_dir.join("previews").join("demo.html").is_file());
    assert!(run_dir.join("receipts").join("production-receipt.json").is_file());
}

