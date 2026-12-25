// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Attached Synth project: working files, delivered files, and user annotations.

use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{path::{Path, PathBuf}, sync::OnceLock};

mod impls;
#[cfg(test)]
mod tests;

pub(super) const SCHEMA: &str = "synth.project/v1";
pub(super) const ANNOTATION_SCHEMA: &str = "synth.project.annotations/v1";
pub(super) const MAX_LISTED_FILES: usize = 400;
/// Matches the `production16` package budget (2,304 MiB); `/project/file/` streams directly from disk.
pub const MAX_FILE_BYTES: u64 = 2304 * 1024 * 1024;

static PROJECT: OnceLock<Project> = OnceLock::new();

#[derive(Debug, Clone)]
pub struct Project {
    pub root: PathBuf,
    pub name: String,
    pub brief: String,
    pub sources: Vec<PathBuf>,
    pub working: PathBuf,
    pub delivered: PathBuf,
    pub store: PathBuf,
}

#[derive(Debug, Deserialize)]
pub(super) struct ProjectFile {
    #[serde(default)]
    pub(super) schema: String,
    #[serde(default)]
    pub(super) name: String,
    #[serde(default)]
    pub(super) brief: String,
    #[serde(default)]
    pub(super) sources: Vec<String>,
    #[serde(default)]
    pub(super) working: String,
    #[serde(default)]
    pub(super) delivered: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnnotationLink {
    pub url: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Annotation {
    pub id: String,
    pub created_at: String,
    pub lane: String,
    pub file: String,
    #[serde(default)]
    pub aspect: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub rating: u8,
    #[serde(default)]
    pub comment: String,
    #[serde(default)]
    pub links: Vec<AnnotationLink>,
    #[serde(default)]
    pub camera_yaw: Option<f32>,
    #[serde(default)]
    pub camera_pitch: Option<f32>,
    #[serde(default)]
    pub camera_distance: Option<f32>,
    #[serde(default)]
    pub time_seconds: Option<f32>,
    #[serde(default)]
    pub frame_index: Option<u32>,
    #[serde(default)]
    pub screen_pin_uv: Option<[f32; 2]>,
    #[serde(default)]
    pub addressed: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct AnnotationStore {
    pub(super) schema: String,
    pub(super) items: Vec<Annotation>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ListedFile {
    pub lane: String,
    pub rel: String,
    pub bytes: u64,
    pub kind: String,
    pub previewable: bool,
}

pub fn dispatch_annotations_mcp(args: serde_json::Value) -> Result<serde_json::Value, String> {
    let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("list");
    let proj = if let Some(dir) = args.get("project_dir").and_then(|v| v.as_str()) {
        Project::from_root(PathBuf::from(dir))?
    } else if let Some(p) = current() {
        p.clone()
    } else {
        #[cfg(not(target_arch = "wasm32"))]
        let fallback = crate::operator::workspace::effective_output_root();
        #[cfg(target_arch = "wasm32")]
        let fallback = std::env::var("SYNTH_OUTPUT_ROOT")
            .ok()
            .map(|r| PathBuf::from(r.trim()));
        if let Some(root) = fallback {
            Project::from_root(root)?
        } else {
            return Err("No active project; pass project_dir or attach a project".into());
        }
    };

    match action {
        "list" => {
            let items = proj.load_annotations()?;
            let open_count = items.iter().filter(|a| !a.addressed).count();
            Ok(json!({
                "schema": ANNOTATION_SCHEMA,
                "project": proj.name,
                "open_annotations_count": open_count,
                "items": items
            }))
        }
        "mark_addressed" => {
            let id = args
                .get("id")
                .and_then(|v| v.as_str())
                .ok_or("id is required for mark_addressed")?;
            let found = proj.mark_annotation_addressed(id)?;
            Ok(json!({
                "status": if found { "addressed" } else { "not_found" },
                "id": id
            }))
        }
        "add" => {
            let mut input = args;
            let fields = input
                .as_object_mut()
                .ok_or("annotation args must be an object")?;
            fields.entry("id").or_insert_with(|| json!(""));
            fields.entry("created_at").or_insert_with(|| json!(""));
            fields.entry("lane").or_insert_with(|| json!("working"));
            let item: Annotation =
                serde_json::from_value(input).map_err(|e| format!("annotation args: {e}"))?;
            let saved = proj.add_annotation(item)?;
            Ok(json!({"status": "added", "annotation": saved}))
        }
        other => Err(format!(
            "Unknown action `{other}`; expected `list`, `add`, or `mark_addressed`"
        )),
    }
}

pub fn attach(path: Option<PathBuf>) -> Result<(), String> {
    let chosen = match path {
        Some(p) => p,
        None => match std::env::var("SYNTH_PROJECT") {
            Ok(v) if !v.trim().is_empty() => PathBuf::from(v),
            _ => {
                let cwd_file = std::env::current_dir()
                    .map_err(|e| e.to_string())?
                    .join("synth.project.json");
                if cwd_file.is_file() {
                    cwd_file
                        .parent()
                        .map(Path::to_path_buf)
                        .ok_or_else(|| "invalid project".to_string())?
                } else {
                    return Ok(());
                }
            }
        },
    };
    let project = Project::from_root(chosen)?;
    let _ = PROJECT.set(project);
    Ok(())
}

pub fn current() -> Option<&'static Project> {
    PROJECT.get()
}

pub fn file_kind(rel: &str) -> &'static str {
    match rel.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "png" | "ppm" => "png",
        "jpg" | "jpeg" => "jpg",
        "webp" => "webp",
        "svg" => "svg",
        "html" | "htm" => "html",
        "10d" => "10d",
        "emf" => "emf",
        // Presentation classification only: byte admission remains the codec's job.
        "qac" => "qac",
        "m64" => "m64",
        "e64" => "e64",
        "p64" => "p64",
        "hmc" => "hmc",
        "vibe" => "vibe",
        "wav" => "wav",
        "json" => "json",
        "q42" => "q42",
        _ => "file",
    }
}

pub fn mime_for(kind: &str) -> &'static str {
    match kind {
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "html" => "text/html; charset=utf-8",
        "wav" => "audio/wav",
        "json" => "application/json",
        _ => "application/octet-stream",
    }
}
