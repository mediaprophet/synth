//! Synth Workspace Settings & Structured Project/Run Output Hierarchy.
//!
//! Copyright (c) 2026 Timothy Charles Holborn
//! License: CC BY-NC-ND 4.0 (https://creativecommons.org/licenses/by-nc-nd/4.0/)
//!
//! Persists the operator-nominated Synth production root (`~/.synth/workspace.json`,
//! e.g. `C:\synth-output`) outside Git source repositories so backups of `C:\github`
//! stay lean, and organizes produced artefacts into a deterministic hierarchy:
//! `<output_root>/projects/<project>/runs/<run-id>/{artifacts,previews,receipts,scratch}`
//! alongside `<output_root>/projects/<project>/staged/`, `<output_root>/colab/`,
//! `<output_root>/scratch/`, and `<output_root>/.synth/`.

pub mod gc;
pub mod sync;
#[cfg(test)]
mod tests;

pub use sync::{run_cli, sync_client_configs};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const WORKSPACE_SCHEMA: &str = "synth.workspace-config/v1";
pub const PROJECT_MARKER_FILE: &str = ".synth-project.json";
pub const RUN_MARKER_FILE: &str = ".synth-run.json";
pub const RUN_MARKER_SCHEMA: &str = "synth.workspace-run/v1";

const SYNTH_STORE_GITIGNORE: &str = "# Local secrets and acquisition inbox. Never commit to GitHub.\nsecrets.json\nsecrets.*.json\n*.key\n*.pem\nupdate-seed.hex\n*-seed.hex\ninbox/\n";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceLayoutSpec {
    pub projects_dir: String,
    pub runs_dir: String,
    pub staged_dir: String,
    pub colab_dir: String,
    pub scratch_dir: String,
    pub legacy_runs_dir: String,
    pub run_subdirs: Vec<String>,
}

impl Default for WorkspaceLayoutSpec {
    fn default() -> Self {
        Self {
            projects_dir: "projects".into(),
            runs_dir: "runs".into(),
            staged_dir: "staged".into(),
            colab_dir: "colab".into(),
            scratch_dir: "scratch".into(),
            legacy_runs_dir: "legacy-runs".into(),
            run_subdirs: vec![
                "artifacts".into(),
                "previews".into(),
                "receipts".into(),
                "scratch".into(),
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceConfig {
    pub schema: String,
    pub output_root: Option<String>,
    pub input_root: Option<String>,
    #[serde(default = "default_true")]
    pub redirect_legacy_repo_production: bool,
    #[serde(default = "default_keep_runs")]
    pub default_keep_runs_per_project: usize,
    #[serde(default)]
    pub layout: WorkspaceLayoutSpec,
}

fn default_true() -> bool {
    true
}
fn default_keep_runs() -> usize {
    5
}

impl Default for WorkspaceConfig {
    fn default() -> Self {
        Self {
            schema: WORKSPACE_SCHEMA.into(),
            output_root: None,
            input_root: None,
            redirect_legacy_repo_production: true,
            default_keep_runs_per_project: 5,
            layout: WorkspaceLayoutSpec::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AllocatedRunLayout {
    pub project: String,
    pub run_id: String,
    pub workspace_root: PathBuf,
    pub project_dir: PathBuf,
    pub staged_dir: PathBuf,
    pub run_dir: PathBuf,
    pub artifacts_dir: PathBuf,
    pub previews_dir: PathBuf,
    pub receipts_dir: PathBuf,
    pub scratch_dir: PathBuf,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct WorkspaceArg {
    pub action: Option<String>,
    pub output_root: Option<String>,
    pub input_root: Option<String>,
    pub redirect_legacy_repo_production: Option<bool>,
    pub default_keep_runs_per_project: Option<usize>,
    pub sync_clients: Option<bool>,
    pub project: Option<String>,
    pub run_id: Option<String>,
    pub target_dir: Option<String>,
    pub from_dir: Option<String>,
    pub apply: Option<bool>,
    pub include_dxf: Option<bool>,
    pub include_embedded_builds: Option<bool>,
    pub include_browser_profiles: Option<bool>,
    pub include_temp_scratch: Option<bool>,
    pub keep_latest_runs: Option<usize>,
    pub purge_garbage_first: Option<bool>,
}

pub fn user_home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
}

pub fn config_file_path() -> PathBuf {
    if let Ok(override_path) = std::env::var("SYNTH_WORKSPACE_CONFIG") {
        let trimmed = override_path.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    #[cfg(test)]
    {
        return std::env::temp_dir().join("synth-unconfigured-unit-test-workspace.json");
    }
    #[cfg(not(test))]
    {
        if let Some(home) = user_home_dir() {
            return home.join(".synth").join("workspace.json");
        }
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".synth")
            .join("workspace.json")
    }
}

pub fn load_config() -> WorkspaceConfig {
    let path = config_file_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut cfg) = serde_json::from_str::<WorkspaceConfig>(&raw) {
            cfg.schema = WORKSPACE_SCHEMA.into();
            return cfg;
        }
    }
    WorkspaceConfig::default()
}

pub fn save_config(cfg: &WorkspaceConfig) -> Result<PathBuf, String> {
    let path = config_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create config parent: {e}"))?;
    }
    let mut normalized = cfg.clone();
    normalized.schema = WORKSPACE_SCHEMA.into();
    let bytes =
        serde_json::to_vec_pretty(&normalized).map_err(|e| format!("serialize config: {e}"))?;
    fs::write(&path, bytes).map_err(|e| format!("write {}: {e}", path.display()))?;
    Ok(path)
}

pub fn is_legacy_repo_production_dir(p: &Path) -> bool {
    let repo_prod = Path::new(env!("CARGO_MANIFEST_DIR")).join("production");
    if p == repo_prod {
        return true;
    }
    let norm = p.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
    let trimmed = norm.trim_end_matches('/');
    trimmed.ends_with("/synth/production")
}

/// Resolve the active Synth output root, honoring explicit `SYNTH_OUTPUT_ROOT`
/// (unless it points at legacy `<repo>/synth/production` and workspace settings
/// redirect it to an external root such as `C:\synth-output`) and falling back to
/// `~/.synth/workspace.json`.
pub fn effective_output_root() -> Option<PathBuf> {
    let cfg = load_config();
    let configured = cfg
        .output_root
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);

    if let Ok(raw) = std::env::var("SYNTH_OUTPUT_ROOT") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let env_path = PathBuf::from(trimmed);
            if cfg.redirect_legacy_repo_production && is_legacy_repo_production_dir(&env_path) {
                if let Some(target) = configured {
                    if target != env_path {
                        let _ = ensure_workspace_skeleton(&target);
                        return Some(target);
                    }
                }
            }
            return Some(env_path);
        }
    }
    if let Some(target) = configured {
        let _ = ensure_workspace_skeleton(&target);
        return Some(target);
    }
    None
}

pub fn effective_input_root() -> Option<PathBuf> {
    if let Ok(raw) = std::env::var("SYNTH_INPUT_ROOT") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    load_config()
        .input_root
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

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
        "config_file": config_file_path().display().to_string(),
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
