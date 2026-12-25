// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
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
mod layout;
pub mod sync;
#[cfg(test)]
mod tests;

pub use layout::{
    allocate_project_run, dispatch, ensure_workspace_skeleton, list_projects, sanitize_slug,
    status_json,
};
pub use sync::{run_cli, sync_client_configs};

use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub const WORKSPACE_SCHEMA: &str = "synth.workspace-config/v1";
pub const PROJECT_MARKER_FILE: &str = ".synth-project.json";
pub const RUN_MARKER_FILE: &str = ".synth-run.json";
pub const RUN_MARKER_SCHEMA: &str = "synth.workspace-run/v1";

pub(super) const SYNTH_STORE_GITIGNORE: &str = "# Local secrets and acquisition inbox. Never commit to GitHub.\nsecrets.json\nsecrets.*.json\n*.key\n*.pem\nupdate-seed.hex\n*-seed.hex\ninbox/\n";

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
