// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Cross-ecosystem morphism and capability exposure scanner (`audit exposure`).
//!
//! Scans one or more provider repositories (e.g. `qualiaDB`, `etalon`,
//! `hypermedia-production`) using tree-sitter, traces call-graph and module
//! reachability from surface hosts (`asset-production-vibe`, `synth`,
//! `poet_host::invoke`, `vibe`), and cross-checks against specification/study
//! documents (`MISSING-MORPHISMS-STUDY.md`, `CODEX-SWARM-IMPLEMENTATION-PLAN.md`)
//! to surface unexposed and uncatalogued modules and public functions.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use crate::codebase::extract::{analyzer_for, vibe_lang::extract_vibe, ExtractedFunction};
use crate::codebase::model::Language;
use ignore::WalkBuilder;
use serde::Serialize;

use crate::codebase::read_source::read_source;
use crate::rdf::{slugify, Term, TurtleWriter};

/// Configuration for an `audit exposure` run.
#[derive(Debug, Clone)]
pub struct ExposureConfig {
    /// Provider repository roots to audit (e.g. `C:\github\qualiaDB`).
    pub providers: Vec<PathBuf>,
    /// Synth / `.vibe` asset-production host roots (e.g. `asset-production-vibe`, `synth/src`).
    pub synth_surfaces: Vec<PathBuf>,
    /// Poet / `vibe_invoke` host roots (e.g. `poet_host/invoke`, `crates/vibe/src`).
    pub poet_surfaces: Vec<PathBuf>,
    /// Markdown study / implementation plan files already cataloguing planned morphisms.
    pub study_docs: Vec<PathBuf>,
    /// Output directory for `EXPOSURE-GAPS.md`, `exposure-gaps.json`, and `exposure-gaps.ttl`.
    pub out_dir: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum ExposureBucket {
    /// Zero reach from Synth/AssetHost, zero reach from PoetHost, and not cited in study docs.
    CompletelyDarkAndUncatalogued,
    /// Reached by PoetHost (`vibe_invoke`), but zero reach from Synth/AssetHost and not cited in study docs.
    PoetOnlyUncataloguedInSynth,
    /// Module directory is partially cited in study docs, but this specific submodule file or its substantive fns are unreached & uncited.
    PartiallyCataloguedParentWithUncitedSubmodule,
    /// Reached by existing Synth/AssetHost or explicitly catalogued in the study docs.
    CoveredOrCatalogued,
}

#[derive(Debug, Clone, Serialize)]
pub struct SubstantiveFnGap {
    pub name: String,
    pub scope: Option<String>,
    pub signature: String,
    pub arity: u32,
    pub line: u32,
    pub end_line: u32,
    pub body_lines: u32,
    pub doc_summary: Option<String>,
    pub reached_by_synth: bool,
    pub reached_by_poet: bool,
    pub cited_in_study: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModuleExposureSummary {
    pub provider_repo: String,
    pub crate_name: String,
    pub rel_path: String,
    pub module_key: String,
    pub file_stem: String,
    pub bucket: ExposureBucket,
    pub total_pub_fns: usize,
    pub substantive_pub_fns: usize,
    pub synth_reached_fns: usize,
    pub poet_reached_fns: usize,
    pub study_cited_fns: usize,
    pub module_cited_in_study: bool,
    pub parent_dir_cited_in_study: bool,
    pub module_doc: Option<String>,
    pub uncatalogued_substantive_fns: Vec<SubstantiveFnGap>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExposureReport {
    pub total_files_scanned: usize,
    pub total_pub_fns: usize,
    pub total_substantive_pub_fns: usize,
    pub bucket_counts: BTreeMap<String, usize>,
    pub modules: Vec<ModuleExposureSummary>,
}

/// Fast directory filter skipping build artifacts, vendored/generated assets, and tests.
fn should_skip_dir(name: &str) -> bool {
    matches!(
        name,
        ".git"
            | ".audit"
            | ".cargo"
            | ".github"
            | ".vscode"
            | "target"
            | "node_modules"
            | "dist"
            | "pkg"
            | "production"
            | "tests"
            | "benches"
            | "examples"
            | "fixtures"
            | "test_data"
            | "audit-docs"
    ) || name.starts_with("target-")
        || name.starts_with("target_")
}

fn is_test_rel_path(rel: &str) -> bool {
    rel.contains("/tests/")
        || rel.contains("/benches/")
        || rel.contains("/examples/")
        || rel.ends_with("/tests.rs")
        || rel.ends_with("_test.rs")
        || rel.ends_with("_tests.rs")
        || rel.ends_with("/bench.rs")
}

/// Boilerplate / trivial method or trait-impl names that should not count as
/// standalone "missing domain morphisms".
fn is_boilerplate_fn(f: &ExtractedFunction) -> bool {
    let n = f.name.as_str();
    if n.starts_with("test_")
        || n.starts_with("with_")
        || n.starts_with("set_")
        || n.starts_with("get_")
        || n.starts_with("is_")
        || n.starts_with("has_")
        || n.starts_with("as_")
        || n.starts_with("into_")
        || n.starts_with("from_")
        || n.starts_with("try_")
        || n.starts_with("default_")
        || n.ends_with("_len")
        || n.ends_with("_count")
        || n.ends_with("_id")
        || n.ends_with("_name")
        || n.ends_with("_str")
    {
        return true;
    }
    if let Some(sc) = &f.scope {
        // Standard library trait implementations are not domain morphisms.
        for std_tr in [
            "impl fmt::",
            "impl std::fmt::",
            "impl core::fmt::",
            "impl Display ",
            "impl Debug ",
            "impl Default ",
            "impl Clone ",
            "impl From<",
            "impl TryFrom<",
            "impl Into<",
            "impl Deref ",
            "impl DerefMut ",
            "impl AsRef<",
            "impl PartialEq",
            "impl Eq ",
            "impl PartialOrd",
            "impl Ord ",
            "impl Hash ",
            "impl Drop ",
            "impl Error ",
            "impl std::error::Error",
            "impl Serialize",
            "impl Deserialize",
        ] {
            if sc.starts_with(std_tr) {
                return true;
            }
        }
    }
    matches!(
        n,
        "new"
            | "default"
            | "empty"
            | "clear"
            | "reset"
            | "len"
            | "is_empty"
            | "capacity"
            | "clone"
            | "fmt"
            | "eq"
            | "ne"
            | "cmp"
            | "partial_cmp"
            | "hash"
            | "deref"
            | "deref_mut"
            | "index"
            | "next"
            | "size_hint"
            | "build"
            | "builder"
            | "finish"
            | "id"
            | "name"
            | "label"
            | "kind"
            | "status"
            | "version"
            | "error"
            | "code"
            | "message"
            | "value"
            | "values"
            | "keys"
            | "iter"
            | "iter_mut"
            | "push"
            | "pop"
            | "insert"
            | "remove"
            | "contains"
            | "get"
            | "get_mut"
            | "set"
            | "read"
            | "write"
            | "flush"
            | "close"
            | "open"
            | "init"
            | "start"
            | "stop"
            | "run"
            | "step"
            | "update"
            | "to_bytes"
            | "from_bytes"
            | "to_string"
            | "to_vec"
            | "as_slice"
            | "as_mut_slice"
            | "main"
    ) && f.end_line.saturating_sub(f.line) < 12
}

/// Detect line ranges of `#[cfg(test)] mod ...` or `mod tests { ... }` in a Rust source file.
fn find_test_mod_start_line(src: &str) -> Option<u32> {
    let mut saw_cfg_test = false;
    for (idx, line) in src.lines().enumerate() {
        let t = line.trim();
        if t.starts_with("#[cfg(test)]") {
            saw_cfg_test = true;
        } else if (saw_cfg_test && t.starts_with("mod "))
            || t.starts_with("mod tests ")
            || t == "mod tests {"
            || t == "mod tests;"
        {
            return Some((idx + 1) as u32);
        } else if !t.is_empty() && !t.starts_with("#[") && !t.starts_with("//") {
            saw_cfg_test = false;
        }
    }
    None
}

/// Walk a root directory and collect all `.rs` and `.vibe` source files quickly.
fn collect_auditable_files(root: &Path) -> Result<Vec<(String, PathBuf, Language)>> {
    let root = root
        .canonicalize()
        .with_context(|| format!("canonicalizing {}", root.display()))?;
    let mut out = Vec::new();
    let walker = WalkBuilder::new(&root)
        .hidden(true)
        .filter_entry(|e| {
            if e.file_type().map(|ft| ft.is_dir()).unwrap_or(false) {
                let name = e.file_name().to_string_lossy();
                return !should_skip_dir(&name);
            }
            true
        })
        .build();

    for entry in walker {
        let Ok(entry) = entry else { continue };
        if !entry.file_type().map(|ft| ft.is_file()).unwrap_or(false) {
            continue;
        }
        let path = entry.path();
        let lang = match path.extension().and_then(|e| e.to_str()).and_then(Language::from_extension) {
            Some(l @ (Language::Rust | Language::Vibe)) => l,
            _ => continue,
        };
        let rel = path
            .strip_prefix(&root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        if lang == Language::Rust && is_test_rel_path(&rel) {
            continue;
        }
        out.push((rel, path.to_path_buf(), lang));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

/// Extract all identifiers and path tokens (`foo_bar`, `a::b::c`, `file.rs`) from a text blob.
fn extract_tokens_from_text(text: &str, ident_set: &mut HashSet<String>, path_substrings: &mut Vec<String>) {
    let mut cur = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            cur.push(ch);
        } else {
            if cur.len() >= 3 {
                ident_set.insert(cur.clone());
            }
            cur.clear();
        }
    }
    if cur.len() >= 3 {
        ident_set.insert(cur);
    }

    // Also collect backticked or path-like expressions (`a::b::c`, `a/b/c.rs`)
    for part in text.split(|c: char| c.is_whitespace() || matches!(c, '`' | '"' | '\'' | '(' | ')' | '[' | ']' | '{' | '}' | ',' | ';')) {
        let trimmed = part.trim_matches(|c: char| matches!(c, '.' | ':' | '/'));
        if (trimmed.contains("::") || trimmed.contains('/') || trimmed.ends_with(".rs")) && trimmed.len() >= 4 {
            path_substrings.push(trimmed.replace('\\', "/").replace("::", "/"));
        }
    }
}

fn ingest_vibe_symbols(
    src: &str,
    called_idents: &mut HashSet<String>,
    path_refs: &mut Vec<String>,
) {
    for sym in extract_vibe(src) {
        extract_tokens_from_text(&sym.name, called_idents, path_refs);
        called_idents.insert(sym.name);
    }
}

/// Scan a surface directory (`asset-production-vibe`, `synth`, `poet_host/invoke`, `vibe`, `.vibe` suites)
/// for all called function names, workshop calls, invoked capabilities, and referenced module/path tokens.
fn collect_surface_references(roots: &[PathBuf]) -> Result<(HashSet<String>, Vec<String>)> {
    let mut called_idents = HashSet::new();
    let mut path_refs = Vec::new();
    let rust_analyzer = analyzer_for("rust").expect("rust analyzer");
    let vibe_analyzer = analyzer_for("vibe").expect("vibe analyzer");

    for root in roots {
        if !root.exists() {
            continue;
        }
        if root.is_file() {
            if let Ok(src) = read_source(root) {
                extract_tokens_from_text(&src, &mut called_idents, &mut path_refs);
                if root.extension().and_then(|e| e.to_str()) == Some("vibe") {
                    ingest_vibe_symbols(&src, &mut called_idents, &mut path_refs);
                }
            }
            continue;
        }
        let files = collect_auditable_files(root)?;
        for (_rel, abs, lang) in files {
            let Ok(src) = read_source(&abs) else { continue };
            extract_tokens_from_text(&src, &mut called_idents, &mut path_refs);
            let analysis_res = match lang {
                Language::Vibe => {
                    ingest_vibe_symbols(&src, &mut called_idents, &mut path_refs);
                    vibe_analyzer.analyze(&src)
                }
                _ => rust_analyzer.analyze(&src),
            };
            if let Ok(analysis) = analysis_res {
                for f in analysis.functions {
                    for c in f.body.calls {
                        if let Some(q) = c.qualifier {
                            let norm_q = q.replace('\\', "/").replace("::", "/");
                            if norm_q.contains('/') {
                                path_refs.push(format!("{norm_q}/{}", c.name));
                            }
                            extract_tokens_from_text(&q, &mut called_idents, &mut path_refs);
                        }
                        extract_tokens_from_text(&c.name, &mut called_idents, &mut path_refs);
                        called_idents.insert(c.name);
                    }
                }
            }
        }
    }
    path_refs.sort();
    path_refs.dedup();
    Ok((called_idents, path_refs))
}

fn infer_crate_and_module(rel_path: &str) -> (String, String, String) {
    // Typical layout: `crates/<crate_name>/src/<mod_path>.rs`, `<repo>/crates/<crate_name>/src/<mod_path>.rs`, or `<repo>/src/<mod_path>.rs`
    let parts: Vec<&str> = rel_path.split('/').collect();
    let repo_prefix = if parts.len() >= 2 && (parts[0] == "geography-libraries" || parts[0] == "Unsorted_imports") {
        if parts.len() >= 3 && (parts[1] == "storytold" || parts[1] == "cooperative-projects") {
            Some(format!("{}/{}", parts[1], parts[2]))
        } else {
            Some(parts[1].to_string())
        }
    } else {
        None
    };

    let mut crate_name = repo_prefix.clone().unwrap_or_else(|| "root".to_string());
    let mut src_idx = None;
    for (i, p) in parts.iter().enumerate() {
        if *p == "src" && i >= 1 {
            let parent_crate = parts[i - 1].to_string();
            crate_name = match &repo_prefix {
                Some(rp) if !rp.ends_with(&parent_crate) => format!("{rp}::{parent_crate}"),
                _ => parent_crate,
            };
            src_idx = Some(i);
            break;
        }
    }
    let file_stem = parts
        .last()
        .unwrap_or(&"")
        .trim_end_matches(".rs")
        .to_string();
    let mod_rel = match src_idx {
        Some(i) if i + 1 < parts.len() => parts[i + 1..].join("/"),
        _ => rel_path.to_string(),
    };
    let mod_clean = mod_rel
        .trim_end_matches("/mod.rs")
        .trim_end_matches("/lib.rs")
        .trim_end_matches("/main.rs")
        .trim_end_matches(".rs")
        .replace('/', "::");
    let module_key = if mod_clean.is_empty() || mod_clean == "lib" || mod_clean == "mod" {
        crate_name.clone()
    } else {
        format!("{crate_name}::{mod_clean}")
    };
    (crate_name, module_key, file_stem)
}

pub fn run_exposure_audit(cfg: &ExposureConfig) -> Result<ExposureReport> {
    let (mut synth_idents, synth_paths) = collect_surface_references(&cfg.synth_surfaces)?;
    let (mut poet_idents, poet_paths) = collect_surface_references(&cfg.poet_surfaces)?;

    let mut study_idents = HashSet::new();
    let mut study_paths = Vec::new();
    let mut study_raw = String::new();
    for doc in &cfg.study_docs {
        if doc.exists() {
            if let Ok(text) = std::fs::read_to_string(doc) {
                extract_tokens_from_text(&text, &mut study_idents, &mut study_paths);
                study_raw.push_str(&text);
                study_raw.push('\n');
            }
        }
    }
    study_paths.sort();
    study_paths.dedup();

    let rust_analyzer = analyzer_for("rust").expect("rust analyzer");
    let vibe_analyzer = analyzer_for("vibe").expect("vibe analyzer");

    struct ParsedFile {
        provider_repo: String,
        crate_name: String,
        rel_path: String,
        module_key: String,
        file_stem: String,
        module_doc: Option<String>,
        pub_fns: Vec<ExtractedFunction>,
    }

    let mut parsed_files = Vec::new();
    // Intra-provider call graph: fn_name -> set of callee fn_names
    let mut intra_calls: HashMap<String, Vec<String>> = HashMap::new();

    for provider in &cfg.providers {
        if !provider.exists() {
            continue;
        }
        let repo_name = provider
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "repo".to_string());
        let files = collect_auditable_files(provider)?;
        for (rel_path, abs_path, lang) in files {
            // Skip poet_host/invoke itself when auditing qualiaDB provider capabilities
            if rel_path.contains("poet_host/invoke") {
                continue;
            }
            let Ok(src) = read_source(&abs_path) else { continue };
            let test_start = if lang == Language::Rust {
                find_test_mod_start_line(&src).unwrap_or(u32::MAX)
            } else {
                u32::MAX
            };
            let analysis_res = match lang {
                Language::Vibe => vibe_analyzer.analyze(&src),
                _ => rust_analyzer.analyze(&src),
            };
            let Ok(analysis) = analysis_res else { continue };

            let module_doc = analysis
                .comments
                .iter()
                .filter(|c| c.is_doc && !c.outer)
                .map(|c| c.text.trim())
                .find(|t| !t.is_empty())
                .map(|s| s.to_string());

            let mut pub_fns = Vec::new();
            for f in analysis.functions {
                if f.line >= test_start {
                    continue;
                }
                if !f.public {
                    continue;
                }
                // Record intra-provider call edges for 1-hop reachability propagation
                let callees: Vec<String> = f.body.calls.iter().map(|c| c.name.clone()).collect();
                if !callees.is_empty() {
                    intra_calls.entry(f.name.clone()).or_default().extend(callees);
                }
                pub_fns.push(f);
            }

            let (crate_name, module_key, file_stem) = infer_crate_and_module(&rel_path);
            parsed_files.push(ParsedFile {
                provider_repo: repo_name.clone(),
                crate_name,
                rel_path,
                module_key,
                file_stem,
                module_doc,
                pub_fns,
            });
        }
    }

    // 1-hop transitive propagation for Synth and Poet surfaces
    for _hop in 0..2 {
        let current_synth: Vec<String> = synth_idents.iter().cloned().collect();
        for caller in current_synth {
            if let Some(callees) = intra_calls.get(&caller) {
                for c in callees {
                    synth_idents.insert(c.clone());
                }
            }
        }
        let current_poet: Vec<String> = poet_idents.iter().cloned().collect();
        for caller in current_poet {
            if let Some(callees) = intra_calls.get(&caller) {
                for c in callees {
                    poet_idents.insert(c.clone());
                }
            }
        }
    }

    let mut total_pub_fns = 0usize;
    let mut total_substantive_pub_fns = 0usize;
    let mut modules = Vec::new();
    let mut bucket_counts: BTreeMap<String, usize> = BTreeMap::new();

    for pf in parsed_files {
        if pf.pub_fns.is_empty() {
            continue;
        }
        let crate_snake = pf.crate_name.replace('-', "_");
        let mod_slash = pf.module_key.replace("::", "/").replace('-', "_");
        let parent_dir = pf
            .rel_path
            .rfind('/')
            .map(|i| &pf.rel_path[..i])
            .unwrap_or(&pf.rel_path);
        let parent_tail = parent_dir
            .strip_prefix("crates/")
            .unwrap_or(parent_dir)
            .replace("/src/", "/");

        let module_cited_in_study = (pf.file_stem != "mod"
            && pf.file_stem != "lib"
            && pf.file_stem.len() >= 4
            && (study_idents.contains(&pf.file_stem)
                || study_raw.contains(&format!("{}.rs", pf.file_stem))
                || study_raw.contains(&pf.module_key)))
            || study_raw.contains(&pf.rel_path)
            || study_paths.iter().any(|p| {
                let p_norm = p.replace('-', "_");
                mod_slash.ends_with(&p_norm) || pf.rel_path.ends_with(p.as_str())
            })
            || (pf.file_stem == "lib" || pf.file_stem == "mod")
                && (study_raw.contains(&pf.crate_name) || study_raw.contains(&crate_snake));

        let parent_dir_cited_in_study = module_cited_in_study
            || study_raw.contains(parent_dir)
            || study_raw.contains(&parent_tail)
            || study_paths.iter().any(|p| parent_dir.ends_with(p.as_str()));

        let module_reached_by_synth_path = synth_paths
            .iter()
            .any(|p| pf.rel_path.ends_with(p.as_str()) || mod_slash.ends_with(&p.replace('-', "_")));
        let module_reached_by_poet_path = poet_paths
            .iter()
            .any(|p| pf.rel_path.ends_with(p.as_str()) || mod_slash.ends_with(&p.replace('-', "_")));

        let mut substantive_pub_fns = 0usize;
        let mut synth_reached_fns = 0usize;
        let mut poet_reached_fns = 0usize;
        let mut study_cited_fns = 0usize;
        let mut uncatalogued_substantive_fns = Vec::new();

        for f in &pf.pub_fns {
            total_pub_fns += 1;
            let is_sub = !is_boilerplate_fn(f);
            if is_sub {
                substantive_pub_fns += 1;
                total_substantive_pub_fns += 1;
            }
            let r_synth = synth_idents.contains(&f.name)
                || module_reached_by_synth_path
                || synth_paths.iter().any(|p| {
                    let p_norm = p.replace('-', "_");
                    p_norm.ends_with(&format!("/{}/{}", pf.file_stem, f.name))
                        || p_norm.ends_with(&format!("/{mod_slash}/{}", f.name))
                });
            let r_poet = poet_idents.contains(&f.name)
                || module_reached_by_poet_path
                || poet_paths.iter().any(|p| {
                    let p_norm = p.replace('-', "_");
                    p_norm.ends_with(&format!("/{}/{}", pf.file_stem, f.name))
                        || p_norm.ends_with(&format!("/{mod_slash}/{}", f.name))
                });
            let r_study = study_idents.contains(&f.name) || module_cited_in_study;

            if r_synth {
                synth_reached_fns += 1;
            }
            if r_poet {
                poet_reached_fns += 1;
            }
            if r_study {
                study_cited_fns += 1;
            }

            if is_sub && !r_synth && !study_idents.contains(&f.name) {
                let doc_summary = f
                    .doc
                    .as_deref()
                    .and_then(|d| d.lines().next())
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty());
                uncatalogued_substantive_fns.push(SubstantiveFnGap {
                    name: f.name.clone(),
                    scope: f.scope.clone(),
                    signature: f.signature.clone(),
                    arity: f.arity,
                    line: f.line,
                    end_line: f.end_line,
                    body_lines: f.end_line.saturating_sub(f.line) + 1,
                    doc_summary,
                    reached_by_synth: r_synth,
                    reached_by_poet: r_poet,
                    cited_in_study: r_study,
                });
            }
        }

        if substantive_pub_fns == 0 {
            continue;
        }

        let bucket = if synth_reached_fns > 0 || module_cited_in_study || study_cited_fns > 0 {
            ExposureBucket::CoveredOrCatalogued
        } else if poet_reached_fns > 0 {
            ExposureBucket::PoetOnlyUncataloguedInSynth
        } else if parent_dir_cited_in_study {
            ExposureBucket::PartiallyCataloguedParentWithUncitedSubmodule
        } else {
            ExposureBucket::CompletelyDarkAndUncatalogued
        };

        let bucket_label = format!("{bucket:?}");
        *bucket_counts.entry(bucket_label).or_insert(0) += 1;

        // Sort uncatalogued fns by body complexity descending
        uncatalogued_substantive_fns.sort_by(|a, b| b.body_lines.cmp(&a.body_lines).then(a.line.cmp(&b.line)));

        modules.push(ModuleExposureSummary {
            provider_repo: pf.provider_repo,
            crate_name: pf.crate_name,
            rel_path: pf.rel_path,
            module_key: pf.module_key,
            file_stem: pf.file_stem,
            bucket,
            total_pub_fns: pf.pub_fns.len(),
            substantive_pub_fns,
            synth_reached_fns,
            poet_reached_fns,
            study_cited_fns,
            module_cited_in_study,
            parent_dir_cited_in_study,
            module_doc: pf.module_doc,
            uncatalogued_substantive_fns,
        });
    }

    // Sort modules by Bucket priority, then by substantive_pub_fns descending
    modules.sort_by(|a, b| {
        a.bucket
            .cmp(&b.bucket)
            .then(b.uncatalogued_substantive_fns.len().cmp(&a.uncatalogued_substantive_fns.len()))
            .then(a.module_key.cmp(&b.module_key))
    });

    let report = ExposureReport {
        total_files_scanned: modules.len(),
        total_pub_fns,
        total_substantive_pub_fns,
        bucket_counts,
        modules,
    };

    write_exposure_outputs(&report, &cfg.out_dir)?;
    Ok(report)
}

fn write_exposure_outputs(report: &ExposureReport, out_dir: &Path) -> Result<()> {
    std::fs::create_dir_all(out_dir)?;

    let json_path = out_dir.join("exposure-gaps.json");
    std::fs::write(&json_path, serde_json::to_string_pretty(report)?)?;

    let mut md = String::new();
    md.push_str("# Cross-Ecosystem Morphism & Capability Exposure Audit (`synth-audit`)\n\n");
    md.push_str(&format!(
        "- **Substantive Source Modules Scanned:** `{}`\n\
         - **Total Public Functions Extracted:** `{}`\n\
         - **Substantive Public Functions (Non-Boilerplate):** `{}`\n\n",
        report.total_files_scanned, report.total_pub_fns, report.total_substantive_pub_fns
    ));

    md.push_str("## Bucket Summary\n\n");
    md.push_str("| Bucket | Module Count |\n|---|---:|\n");
    for (k, v) in &report.bucket_counts {
        md.push_str(&format!("| `{k}` | `{v}` |\n"));
    }
    md.push('\n');

    let mut per_crate: BTreeMap<String, (usize, usize, usize, usize)> = BTreeMap::new();
    for m in &report.modules {
        let entry = per_crate.entry(m.crate_name.clone()).or_insert((0, 0, 0, 0));
        entry.0 += 1;
        entry.1 += m.substantive_pub_fns;
        if m.bucket == ExposureBucket::CompletelyDarkAndUncatalogued {
            entry.2 += 1;
            entry.3 += m.uncatalogued_substantive_fns.len();
        }
    }
    md.push_str("## Per-Crate / Sub-Repository Summary\n\n");
    md.push_str("| Crate / Sub-Repo | Total Modules | Total Substantive `pub fn`s | Dark & Uncatalogued Modules | Dark & Uncatalogued `pub fn`s |\n");
    md.push_str("|---|---:|---:|---:|---:|\n");
    for (cr, (tot_m, tot_f, dark_m, dark_f)) in &per_crate {
        if *dark_m > 0 {
            md.push_str(&format!("| `{cr}` | `{tot_m}` | `{tot_f}` | `{dark_m}` | `{dark_f}` |\n"));
        }
    }
    md.push('\n');

    for target_bucket in [
        ExposureBucket::CompletelyDarkAndUncatalogued,
        ExposureBucket::PoetOnlyUncataloguedInSynth,
        ExposureBucket::PartiallyCataloguedParentWithUncitedSubmodule,
    ] {
        let matching: Vec<&ModuleExposureSummary> = report
            .modules
            .iter()
            .filter(|m| m.bucket == target_bucket)
            .collect();
        md.push_str(&format!(
            "## `{target_bucket:?}` ({} modules)\n\n",
            matching.len()
        ));
        md.push_str("| Module (`crate::path`) | Source File | Substantive `pub fn`s | Top Unexposed / Uncatalogued Functions (with Line Count & Doc) |\n");
        md.push_str("|---|---|---:|---|\n");
        for m in matching {
            let top_fns: Vec<String> = m
                .uncatalogued_substantive_fns
                .iter()
                .take(8)
                .map(|f| {
                    let doc = f
                        .doc_summary
                        .as_deref()
                        .map(|d| format!(" — *{}*", d.replace('|', "/")))
                        .unwrap_or_default();
                    format!("`{}` (`L{}-L{}`, {}L){}", f.name, f.line, f.end_line, f.body_lines, doc)
                })
                .collect();
            md.push_str(&format!(
                "| `{}` | `{}` | `{}` | {} |\n",
                m.module_key,
                m.rel_path,
                m.uncatalogued_substantive_fns.len(),
                top_fns.join("<br>")
            ));
        }
        md.push('\n');
    }

    std::fs::write(out_dir.join("EXPOSURE-GAPS.md"), md)?;

    let mut w = TurtleWriter::new().line_mode();
    w.triple("audit:exposureReport", "a", Term::iri("audit:ExposureReport"));
    w.triple(
        "audit:exposureReport",
        "audit:totalFilesScanned",
        Term::int(report.total_files_scanned as i64),
    );
    w.triple(
        "audit:exposureReport",
        "audit:totalPubFns",
        Term::int(report.total_pub_fns as i64),
    );
    w.triple(
        "audit:exposureReport",
        "audit:totalSubstantivePubFns",
        Term::int(report.total_substantive_pub_fns as i64),
    );
    for (idx, m) in report.modules.iter().enumerate() {
        let m_iri = format!("audit:expmod_{}_{}", idx, slugify(&m.module_key));
        w.triple(&m_iri, "a", Term::iri("audit:ExposureGap"));
        w.triple(&m_iri, "audit:name", Term::lit(&m.module_key));
        w.triple(&m_iri, "audit:relativePath", Term::lit(&m.rel_path));
        w.triple(&m_iri, "audit:bucket", Term::lit(format!("{:?}", m.bucket)));
        w.triple(
            &m_iri,
            "audit:uncataloguedCount",
            Term::int(m.uncatalogued_substantive_fns.len() as i64),
        );
        for f in &m.uncatalogued_substantive_fns {
            let f_iri = format!("{m_iri}_{}", slugify(&f.name));
            w.triple(&m_iri, "audit:hasFunction", Term::iri(&f_iri));
            w.triple(&f_iri, "a", Term::iri("audit:Function"));
            w.triple(&f_iri, "audit:name", Term::lit(&f.name));
            w.triple(&f_iri, "audit:line", Term::int(f.line as i64));
            w.triple(&f_iri, "audit:endLine", Term::int(f.end_line as i64));
            w.triple(&f_iri, "audit:arity", Term::int(f.arity as i64));
        }
    }
    std::fs::write(out_dir.join("exposure-gaps.ttl"), w.render())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_fn(name: &str, lines: u32) -> ExtractedFunction {
        ExtractedFunction {
            name: name.to_string(),
            signature: format!("pub fn {name}()"),
            line: 1,
            end_line: 1 + lines,
            kind: crate::codebase::extract::FunctionKind::Function,
            scope: None,
            doc: None,
            arity: 0,
            public: true,
            body: Default::default(),
        }
    }

    #[test]
    fn substantive_short_morphisms_are_not_hidden_as_boilerplate() {
        for name in ["solve", "compute", "evaluate", "apply", "parse", "encode", "decode"] {
            assert!(
                !is_boilerplate_fn(&dummy_fn(name, 4)),
                "short morphism '{name}' must not be filtered as boilerplate"
            );
        }
        assert!(is_boilerplate_fn(&dummy_fn("new", 4)));
        assert!(is_boilerplate_fn(&dummy_fn("len", 2)));
    }
}
