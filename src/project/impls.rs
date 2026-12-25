// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use super::{
    file_kind, Annotation, AnnotationStore, ListedFile, Project, ProjectFile, ANNOTATION_SCHEMA,
    MAX_FILE_BYTES, MAX_LISTED_FILES, SCHEMA,
};

impl Project {
    pub(super) fn from_root(root: PathBuf) -> Result<Self, String> {
        let root = root
            .canonicalize()
            .map_err(|e| format!("project path: {e}"))?;
        if !root.is_dir() {
            return Err("project path must be a directory".into());
        }
        let yaml_manifest = root.join("manifest.q42.yaml");
        let yaml_project = root.join("synth.project.yaml");
        let json_project = root.join("synth.project.json");
        let parsed: ProjectFile = if yaml_manifest.is_file() || yaml_project.is_file() {
            let ypath = if yaml_manifest.is_file() {
                &yaml_manifest
            } else {
                &yaml_project
            };
            let raw = fs::read(ypath).map_err(|e| e.to_string())?;
            let cfg = qualia_core_db::q42::yaml_ld_q42::extract_synth_project_from_yaml_ld(&raw)
                .map_err(|e| format!("{}: {e}", ypath.display()))?;
            ProjectFile {
                schema: SCHEMA.into(),
                name: cfg.name,
                brief: cfg.brief,
                sources: cfg.sources,
                working: cfg.working,
                delivered: cfg.delivered,
            }
        } else if json_project.is_file() {
            let raw = fs::read_to_string(&json_project).map_err(|e| e.to_string())?;
            serde_json::from_str(&raw).map_err(|e| format!("synth.project.json: {e}"))?
        } else {
            ProjectFile {
                schema: SCHEMA.into(),
                name: root
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("project")
                    .into(),
                brief: String::new(),
                sources: Vec::new(),
                working: "working".into(),
                delivered: "delivered".into(),
            }
        };
        let name = if parsed.name.trim().is_empty() {
            root.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("project")
                .to_string()
        } else {
            parsed.name
        };
        let working_rel = if parsed.working.trim().is_empty() {
            "working"
        } else {
            parsed.working.trim()
        };
        let delivered_rel = if parsed.delivered.trim().is_empty() {
            "delivered"
        } else {
            parsed.delivered.trim()
        };
        let working = resolve_dir(&root, working_rel, true)?;
        let delivered = resolve_dir(&root, delivered_rel, false)?;
        let mut sources = Vec::new();
        for rel in parsed.sources {
            let path = root.join(rel);
            if path.is_dir() || path.is_file() {
                sources.push(path);
            }
        }
        if sources.is_empty() {
            let production = root.join("master").join("production");
            if production.is_dir() {
                sources.push(production);
            }
        }
        let store = root.join(".synth");
        fs::create_dir_all(&store).map_err(|e| format!(".synth: {e}"))?;
        let _ = parsed.schema;
        Ok(Self {
            root,
            name,
            brief: parsed.brief,
            sources,
            working,
            delivered,
            store,
        })
    }

    pub fn annotation_path(&self) -> PathBuf {
        self.store.join("annotations.json")
    }

    pub fn list_lane(&self, lane: &str) -> Result<Vec<ListedFile>, String> {
        let dir = match lane {
            "working" => &self.working,
            "delivered" => &self.delivered,
            _ => return Err("lane must be working or delivered".into()),
        };
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        collect_files(dir, dir, lane, &mut out)?;
        out.sort_by(|a, b| a.rel.cmp(&b.rel));
        if out.len() > MAX_LISTED_FILES {
            out.truncate(MAX_LISTED_FILES);
        }
        Ok(out)
    }

    pub fn list_sources(&self) -> Vec<PathBuf> {
        let mut files = Vec::new();
        for src in &self.sources {
            if src.is_file() {
                files.push(src.clone());
            } else if src.is_dir() {
                if let Ok(rd) = fs::read_dir(src) {
                    for entry in rd.flatten() {
                        let path = entry.path();
                        if path.extension().and_then(|s| s.to_str()) == Some("vibe") {
                            files.push(path);
                        }
                    }
                }
            }
        }
        files.sort();
        files
    }

    pub fn resolve_file(&self, lane: &str, rel: &str) -> Result<PathBuf, String> {
        let base = match lane {
            "working" => &self.working,
            "delivered" => &self.delivered,
            _ => return Err("lane must be working or delivered".into()),
        };
        if rel.is_empty() || rel.contains('\0') {
            return Err("empty path".into());
        }
        let joined = base.join(rel.replace('\\', "/"));
        let canon = joined
            .canonicalize()
            .map_err(|_| "file not in project".to_string())?;
        if !canon.starts_with(base) {
            return Err("file not in project".into());
        }
        if !canon.is_file() {
            return Err("not a file".into());
        }
        let meta = fs::metadata(&canon).map_err(|e| e.to_string())?;
        if meta.len() > MAX_FILE_BYTES {
            return Err("file exceeds 2304 MiB project file bound".into());
        }
        Ok(canon)
    }

    pub fn load_annotations(&self) -> Result<Vec<Annotation>, String> {
        let path = self.annotation_path();
        if !path.is_file() {
            return Ok(Vec::new());
        }
        let raw = fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let store: AnnotationStore =
            serde_json::from_str(&raw).map_err(|e| format!("annotations: {e}"))?;
        Ok(store.items)
    }

    pub fn add_annotation(&self, mut item: Annotation) -> Result<Annotation, String> {
        if item.file.trim().is_empty() {
            return Err("annotation needs a file".into());
        }
        if item.comment.trim().is_empty()
            && item.tags.is_empty()
            && item.links.is_empty()
            && item.rating == 0
        {
            return Err("write a comment, tag, rating, or link".into());
        }
        item.lane = match item.lane.as_str() {
            "delivered" => "delivered".into(),
            _ => "working".into(),
        };
        item.rating = item.rating.min(5);
        item.tags = item
            .tags
            .into_iter()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect();
        item.links.retain(|l| !l.url.trim().is_empty());
        if item.id.is_empty() {
            item.id = next_id();
        }
        if item.created_at.is_empty() {
            item.created_at = now_rfc3339();
        }
        let mut items = self.load_annotations()?;
        items.insert(0, item.clone());
        let store = AnnotationStore {
            schema: ANNOTATION_SCHEMA.into(),
            items,
        };
        let bytes = serde_json::to_vec_pretty(&store).map_err(|e| e.to_string())?;
        fs::write(self.annotation_path(), bytes).map_err(|e| e.to_string())?;
        Ok(item)
    }

    pub fn status_json(&self) -> Result<serde_json::Value, String> {
        let anns = self.load_annotations()?;
        let open_count = anns.iter().filter(|a| !a.addressed).count();
        Ok(json!({
            "schema": SCHEMA,
            "name": self.name,
            "brief": self.brief,
            "root": self.root,
            "working": self.working,
            "delivered": self.delivered,
            "working_files": self.list_lane("working")?,
            "delivered_files": self.list_lane("delivered")?,
            "sources": self.list_sources(),
            "open_annotations_count": open_count,
            "annotations": anns,
        }))
    }

    pub fn mark_annotation_addressed(&self, id: &str) -> Result<bool, String> {
        let mut items = self.load_annotations()?;
        let mut found = false;
        for item in &mut items {
            if item.id == id {
                item.addressed = true;
                found = true;
            }
        }
        if found {
            let store = AnnotationStore {
                schema: ANNOTATION_SCHEMA.into(),
                items,
            };
            let bytes = serde_json::to_vec_pretty(&store).map_err(|e| e.to_string())?;
            fs::write(self.annotation_path(), bytes).map_err(|e| e.to_string())?;
        }
        Ok(found)
    }
}

fn resolve_dir(root: &Path, rel: &str, create: bool) -> Result<PathBuf, String> {
    let path = root.join(rel);
    if create {
        fs::create_dir_all(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    if path.exists() {
        path.canonicalize()
            .map_err(|e| format!("{}: {e}", path.display()))
    } else {
        Ok(path)
    }
}

fn collect_files(
    base: &Path,
    dir: &Path,
    lane: &str,
    out: &mut Vec<ListedFile>,
) -> Result<(), String> {
    if out.len() >= MAX_LISTED_FILES {
        return Ok(());
    }
    let rd = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(_) => return Ok(()),
    };
    let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if out.len() >= MAX_LISTED_FILES {
            break;
        }
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            collect_files(base, &path, lane, out)?;
            continue;
        }
        if !path.is_file() {
            continue;
        }
        let rel = path
            .strip_prefix(base)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let kind = file_kind(&rel);
        let previewable = matches!(kind, "png" | "svg" | "jpg" | "html");
        out.push(ListedFile {
            lane: lane.into(),
            rel,
            bytes,
            kind: kind.into(),
            previewable,
        });
    }
    Ok(())
}

pub(super) fn next_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("ann-{nanos}")
}

fn now_rfc3339() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}
