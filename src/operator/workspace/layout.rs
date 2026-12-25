// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use super::{
    effective_input_root, effective_output_root, gc, load_config, save_config, sync_client_configs,
    AllocatedRunLayout, WorkspaceArg, PROJECT_MARKER_FILE, RUN_MARKER_FILE, RUN_MARKER_SCHEMA,
    SYNTH_STORE_GITIGNORE, WORKSPACE_SCHEMA,
};

pub fn ensure_workspace_skeleton(root: &Path) -> Result<Value, String> {
    if root.as_os_str().is_empty() {
        return Err("Output root path cannot be empty".into());
    }
    fs::create_dir_all(root).map_err(|e| format!("create output_root {}: {e}", root.display()))?;
    let meta = fs::symlink_metadata(root).map_err(|e| e.to_string())?;
    if meta.file_type().is_symlink() || gc::is_reparse_point(&meta) {
        return Err("Output root must be a native directory, not a symlink or junction".into());
    }
    let synth_dir = root.join(".synth");
    fs::create_dir_all(&synth_dir).map_err(|e| format!("create .synth: {e}"))?;
    let gi = synth_dir.join(".gitignore");
    if !gi.is_file() {
        let _ = fs::write(&gi, SYNTH_STORE_GITIGNORE);
    }
    let spec = load_config().layout;
    for sub in [
        spec.projects_dir.as_str(),
        spec.colab_dir.as_str(),
        spec.scratch_dir.as_str(),
        spec.legacy_runs_dir.as_str(),
    ] {
        fs::create_dir_all(root.join(sub)).map_err(|e| format!("create {sub}: {e}"))?;
    }
    Ok(json!({
        "output_root": root.display().to_string(),
        "synth_store": synth_dir.display().to_string(),
        "projects_dir": root.join(&spec.projects_dir).display().to_string(),
        "colab_dir": root.join(&spec.colab_dir).display().to_string(),
        "scratch_dir": root.join(&spec.scratch_dir).display().to_string(),
    }))
}

pub fn sanitize_slug(raw: &str, label: &str) -> Result<String, String> {
    let s = raw.trim();
    if s.is_empty() || s.len() > 80 || s.starts_with('.') || s.starts_with('-') {
        return Err(format!(
            "Invalid {label} `{raw}`: use 1..80 alphanumeric/hyphen/underscore chars"
        ));
    }
    if !s
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(format!(
            "Invalid {label} `{raw}`: directory separators and special characters are refused"
        ));
    }
    Ok(s.to_owned())
}

fn generate_run_id() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let secs = (now / 1_000_000_000) as u64;
    let micros = ((now % 1_000_000_000) / 1_000) as u32;
    let pid = std::process::id();
    format!("run-{secs}-{micros:06}-{pid:x}")
}

pub fn allocate_project_run(
    root: &Path,
    project_raw: &str,
    run_id_raw: Option<&str>,
) -> Result<AllocatedRunLayout, String> {
    ensure_workspace_skeleton(root)?;
    let project = sanitize_slug(project_raw, "project slug")?;
    let run_id = match run_id_raw.map(str::trim).filter(|s| !s.is_empty()) {
        Some(custom) => sanitize_slug(custom, "run_id")?,
        None => generate_run_id(),
    };
    let spec = load_config().layout;
    let project_dir = root.join(&spec.projects_dir).join(&project);
    let staged_dir = project_dir.join(&spec.staged_dir);
    let runs_parent = project_dir.join(&spec.runs_dir);
    let run_dir = runs_parent.join(&run_id);
    if fs::symlink_metadata(&run_dir).is_ok() {
        return Err(format!(
            "Create-only run directory already exists: {}",
            run_dir.display()
        ));
    }
    fs::create_dir_all(&staged_dir).map_err(|e| format!("create staged_dir: {e}"))?;
    fs::create_dir_all(&run_dir).map_err(|e| format!("create run_dir: {e}"))?;

    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let proj_marker = project_dir.join(PROJECT_MARKER_FILE);
    if !proj_marker.is_file() {
        let _ = fs::write(
            &proj_marker,
            serde_json::to_vec_pretty(&json!({
                "schema": "synth.workspace-project/v1",
                "project": project,
                "created_at_unix": now_unix,
            }))
            .unwrap_or_default(),
        );
    }

    let artifacts_dir = run_dir.join("artifacts");
    let previews_dir = run_dir.join("previews");
    let receipts_dir = run_dir.join("receipts");
    let scratch_dir = run_dir.join("scratch");
    for d in [&artifacts_dir, &previews_dir, &receipts_dir, &scratch_dir] {
        fs::create_dir_all(d).map_err(|e| format!("create {}: {e}", d.display()))?;
    }
    fs::write(
        run_dir.join(RUN_MARKER_FILE),
        serde_json::to_vec_pretty(&json!({
            "schema": RUN_MARKER_SCHEMA,
            "project": project,
            "run_id": run_id,
            "created_at_unix": now_unix,
            "promoted": false,
        }))
        .unwrap_or_default(),
    )
    .map_err(|e| format!("write run marker: {e}"))?;

    Ok(AllocatedRunLayout {
        project,
        run_id,
        workspace_root: root.to_path_buf(),
        project_dir,
        staged_dir,
        run_dir,
        artifacts_dir,
        previews_dir,
        receipts_dir,
        scratch_dir,
    })
}

pub fn list_projects(root: &Path) -> Value {
    let spec = load_config().layout;
    let projects_root = root.join(&spec.projects_dir);
    let mut items = Vec::new();
    if let Ok(rd) = fs::read_dir(&projects_root) {
        let mut names: Vec<String> = rd
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        for name in names {
            let pdir = projects_root.join(&name);
            let runs_count = fs::read_dir(pdir.join(&spec.runs_dir))
                .map(|r| r.flatten().filter(|e| e.path().is_dir()).count())
                .unwrap_or(0);
            let staged_count = fs::read_dir(pdir.join(&spec.staged_dir))
                .map(|r| r.flatten().count())
                .unwrap_or(0);
            items.push(json!({
                "project": name,
                "path": pdir.display().to_string(),
                "runs_count": runs_count,
                "staged_entries": staged_count,
            }));
        }
    }
    json!({
        "projects_root": projects_root.display().to_string(),
        "count": items.len(),
        "projects": items,
    })
}

pub fn status_json() -> Value {
    let cfg = load_config();
    let eff_out = effective_output_root();
    let eff_in = effective_input_root();
    let projects = eff_out
        .as_deref()
        .filter(|p| p.is_dir())
        .map(list_projects)
        .unwrap_or_else(|| json!({ "count": 0, "projects": [] }));
    json!({
        "schema": WORKSPACE_SCHEMA,
        "config_file": super::config_file_path().display().to_string(),
        "configured_output_root": cfg.output_root,
        "configured_input_root": cfg.input_root,
        "env_synth_output_root": std::env::var("SYNTH_OUTPUT_ROOT").ok(),
        "env_synth_input_root": std::env::var("SYNTH_INPUT_ROOT").ok(),
        "effective_output_root": eff_out.map(|p| p.display().to_string()),
        "effective_input_root": eff_in.map(|p| p.display().to_string()),
        "redirect_legacy_repo_production": cfg.redirect_legacy_repo_production,
        "default_keep_runs_per_project": cfg.default_keep_runs_per_project,
        "layout": cfg.layout,
        "projects_summary": projects,
    })
}

pub fn dispatch(arg: WorkspaceArg) -> Result<Value, String> {
    let action = arg.action.as_deref().unwrap_or("status");
    match action {
        "status" => Ok(status_json()),
        "list_projects" => {
            let root = effective_output_root()
                .ok_or("No active output_root configured; run `synth workspace set-root <DIR>`")?;
            Ok(list_projects(&root))
        }
        "set_root" => {
            let out_raw = arg
                .output_root
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or("output_root is required for action=set_root")?;
            let out_path = PathBuf::from(out_raw);
            let skeleton = ensure_workspace_skeleton(&out_path)?;
            let mut cfg = load_config();
            cfg.output_root = Some(out_path.display().to_string());
            if let Some(ir) = arg
                .input_root
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                cfg.input_root = Some(ir.to_owned());
            }
            if let Some(redir) = arg.redirect_legacy_repo_production {
                cfg.redirect_legacy_repo_production = redir;
            }
            if let Some(keep) = arg.default_keep_runs_per_project {
                cfg.default_keep_runs_per_project = keep;
            }
            let saved_to = save_config(&cfg)?;
            std::env::set_var("SYNTH_OUTPUT_ROOT", &out_path);
            let synced = if arg.sync_clients.unwrap_or(false) {
                let in_p = cfg.input_root.as_deref().map(PathBuf::from);
                sync_client_configs(&out_path, in_p.as_deref())
            } else {
                Vec::new()
            };
            Ok(json!({
                "ok": true,
                "action": "set_root",
                "config_file": saved_to.display().to_string(),
                "skeleton": skeleton,
                "synced_client_configs": synced,
                "status": status_json(),
            }))
        }
        "new_run" => {
            let root = arg
                .output_root
                .as_deref()
                .map(PathBuf::from)
                .or_else(effective_output_root)
                .ok_or("Configure output_root first with `synth workspace set-root <DIR>`")?;
            let proj = arg
                .project
                .as_deref()
                .ok_or("project slug is required for action=new_run")?;
            let run = allocate_project_run(&root, proj, arg.run_id.as_deref())?;
            Ok(json!({
                "ok": true,
                "action": "new_run",
                "run": run,
            }))
        }
        "clean" => {
            let target = arg
                .target_dir
                .as_deref()
                .map(PathBuf::from)
                .or_else(effective_output_root)
                .ok_or("Pass target_dir or configure output_root first")?;
            let opts = gc::CleanOptions {
                target_dir: target,
                apply: arg.apply.unwrap_or(false),
                include_dxf: arg.include_dxf.unwrap_or(false),
                include_embedded_builds: arg.include_embedded_builds.unwrap_or(true),
                include_browser_profiles: arg.include_browser_profiles.unwrap_or(true),
                include_temp_scratch: arg.include_temp_scratch.unwrap_or(true),
                keep_latest_runs: arg.keep_latest_runs,
            };
            gc::clean_workspace(&opts)
        }
        "relocate" => {
            let from_dir = arg
                .from_dir
                .as_deref()
                .map(PathBuf::from)
                .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("production"));
            let to_root = arg
                .output_root
                .as_deref()
                .map(PathBuf::from)
                .or_else(effective_output_root)
                .ok_or("Configure output_root first or pass output_root")?;
            let opts = gc::RelocateOptions {
                from_dir,
                to_root,
                purge_garbage_first: arg.purge_garbage_first.unwrap_or(true),
                include_dxf: arg.include_dxf.unwrap_or(true),
                apply: arg.apply.unwrap_or(false),
            };
            gc::relocate_legacy_production(&opts)
        }
        other => Err(format!(
            "Unknown synth_workspace action `{other}` (expected status|set_root|new_run|list_projects|clean|relocate)"
        )),
    }
}
