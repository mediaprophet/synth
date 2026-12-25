// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{BioPortalArg, DEFAULT_BIOMEDICAL_DIR};
use crate::mcp_full::StandaloneSynthMcp;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub(super) fn list_local_biomedical(root: &Path) -> Result<Value, String> {
    if !root.is_dir() {
        return Err(format!("Biomedical ontology directory not found: {}", root.display()));
    }
    let mut items = Vec::new();
    let entries = fs::read_dir(root).map_err(|e| format!("read_dir {}: {e}", root.display()))?;
    let mut subdirs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    subdirs.sort();
    for dir in subdirs {
        let acronym = dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("ONT")
            .to_owned();
        let Ok(files) = fs::read_dir(&dir) else {
            continue;
        };
        for f in files.flatten() {
            let path = f.path();
            if !path.is_file() {
                continue;
            }
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !matches!(
                ext.as_str(),
                "owl" | "rdf" | "xml" | "ttl" | "turtle" | "n3" | "nt" | "nq" | "trig" | "jsonld" | "q42"
            ) {
                continue;
            }
            let bytes = f.metadata().map(|m| m.len()).unwrap_or(0);
            let q42_sibling = path.with_extension("q42");
            let refs_sibling = dir.join(format!("{acronym}_refs.ttl"));
            let shacl_sibling = dir.join(format!("{acronym}_shapes.shacl.ttl"));
            let n3_sibling = dir.join(format!("{acronym}_rules.n3"));
            items.push(json!({
                "acronym": acronym,
                "path": path.display().to_string(),
                "format": ext,
                "bytes": bytes,
                "mib": (bytes as f64 / 1_048_576.0 * 100.0).round() / 100.0,
                "q42_present": q42_sibling.is_file(),
                "refactored_present": refs_sibling.is_file() && shacl_sibling.is_file() && n3_sibling.is_file(),
            }));
        }
    }
    Ok(Value::Array(items))
}

pub(super) fn resolve_ontology_source(
    mcp: Option<&StandaloneSynthMcp>,
    arg: &BioPortalArg,
) -> Result<PathBuf, String> {
    if let Some(raw) = arg.source_path.as_deref() {
        let p = PathBuf::from(raw);
        if p.is_file() {
            return Ok(p);
        }
        if let Some(m) = mcp {
            if let Some(in_root) = m.input_root.as_ref() {
                if let Ok((canon, _)) = in_root.resolve_path(raw, 4 * 1024 * 1024 * 1024) {
                    return Ok(canon);
                }
            }
        }
        let resolved = qualia_mcp::tools::resolve_audit_path(Some(raw));
        if resolved.is_file() {
            return Ok(resolved);
        }
        return Err(format!("Ontology source_path not found: {raw}"));
    }
    if let Some(acr) = arg.acronym.as_deref() {
        let bio_root = Path::new(
            arg.biomedical_dir
                .as_deref()
                .unwrap_or(DEFAULT_BIOMEDICAL_DIR),
        );
        for candidate_dir in [
            bio_root.join(acr),
            bio_root.join(acr.to_ascii_uppercase()),
            bio_root.join(acr.to_ascii_lowercase()),
        ] {
            if candidate_dir.is_dir() {
                if let Ok(entries) = fs::read_dir(&candidate_dir) {
                    for e in entries.flatten() {
                        let p = e.path();
                        let ext = p
                            .extension()
                            .and_then(|s| s.to_str())
                            .unwrap_or("")
                            .to_ascii_lowercase();
                        if matches!(ext.as_str(), "owl" | "rdf" | "xml" | "ttl")
                            && !p
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .contains("_refs.")
                            && !p
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .contains("_shapes.")
                        {
                            return Ok(p);
                        }
                    }
                }
            }
        }
    }
    Err("Provide source_path or acronym of a local biomedical ontology".into())
}

pub(super) fn infer_acronym_from_path(path: &Path) -> String {
    if let Some(parent_name) = path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
    {
        if !parent_name.is_empty() && parent_name != "biomedical" && parent_name != "ontology" {
            return parent_name.to_ascii_uppercase();
        }
    }
    path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("ONT")
        .to_ascii_uppercase()
}

pub(super) fn resolve_output_dir(
    mcp: Option<&StandaloneSynthMcp>,
    arg: &BioPortalArg,
    src: &Path,
    acronym: &str,
) -> Result<PathBuf, String> {
    if let Some(out) = arg.out_dir.as_deref() {
        let pb = PathBuf::from(out);
        if pb.is_absolute() {
            fs::create_dir_all(&pb).map_err(|e| e.to_string())?;
            return Ok(pb);
        }
        if let Some(m) = mcp {
            if let Some(root) = m.output_root.as_ref() {
                if let Ok(dest) = root.destination_with_ext(out, "", "invalid out_dir") {
                    fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
                    return Ok(dest);
                }
            }
        }
        fs::create_dir_all(&pb).map_err(|e| e.to_string())?;
        return Ok(pb);
    }
    if let Some(out_root) = crate::operator::workspace::effective_output_root() {
        let dir = out_root.join(format!("biomedical-{}", acronym.to_ascii_lowercase()));
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        return Ok(dir);
    }
    let dir = src
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

pub(super) fn resolve_q42_out(mcp: Option<&StandaloneSynthMcp>, out_dir: &Path, name: &str) -> PathBuf {
    let pb = PathBuf::from(name);
    if pb.is_absolute() {
        return pb;
    }
    if let Some(m) = mcp {
        if let Some(root) = m.output_root.as_ref() {
            if let Ok(dest) = root.destination_with_ext(name, ".q42", "invalid out_q42") {
                return dest;
            }
        }
    }
    out_dir.join(name)
}
