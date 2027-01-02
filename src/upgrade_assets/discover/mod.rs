// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Deterministic repository asset discovery, polynomial glob exclusions, symlink-safe
//! traversal, and structural `.10d`/`.hmc` pre-upgrade classification (`WP-SOTA-23`).

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

mod inspect;
mod repo_context;

use inspect::inspect_asset_state;
pub use repo_context::{
    find_repo_donor_flora_textures, find_repo_primary_aabb, infer_repo_org_and_slug,
};

/// Default build, historical QA evidence, negative test fixture, and verbatim international-law
/// primary-text exclusions matching `LEGACY-ASSET-AUDIT-INVENTORY.md`.
pub const DEFAULT_EXCLUDE_GLOBS: &[&str] = &[
    "target/**",
    "**/target/**",
    "target-*/**",
    "**/target-*/**",
    ".git/**",
    "**/.git/**",
    "node_modules/**",
    "**/node_modules/**",
    ".cargo/**",
    "**/.cargo/**",
    "docs/qa/**",
    "**/docs/qa/**",
    "docs/production-core/**",
    "**/docs/production-core/**",
    "fixtures/**",
    "**/fixtures/**",
    "tests/**",
    "**/tests/**",
    "test/**",
    "**/test/**",
    "**/un-instruments/**",
    "**/regional/commonwealth-charter.n3",
];

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetArtifactKind {
    Container10d,
    BundleHmc,
    M64,
    ManifestQ42Yaml,
    OntologyN3,
    VibeScript,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetAuditState {
    UpToDate,
    NeedsUpgrade,
    ExcludedFixtureOrPrimaryText,
    ParseError,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredAsset {
    pub rel_path: String,
    pub abs_path: PathBuf,
    pub kind: AssetArtifactKind,
    pub state: AssetAuditState,
    pub reasons: Vec<String>,
    pub sha256_hex: String,
}

/// Polynomial-time (`O(P * T)`) glob matcher supporting `**`, `*`, and `?` with `\` -> `/`
/// normalization on both pattern and path (zero exponential backtracking on repeated `**`).
pub fn glob_matches(pattern: &str, path: &str) -> bool {
    let norm_pat = pattern.replace('\\', "/");
    let norm_path = path.replace('\\', "/");
    let p_segs: Vec<&str> = norm_pat
        .trim_start_matches("./")
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    let t_segs: Vec<&str> = norm_path
        .trim_start_matches("./")
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();

    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_p, mut star_t) = (None, 0usize);
    while ti < t_segs.len() {
        if pi < p_segs.len() && p_segs[pi] == "**" {
            while pi < p_segs.len() && p_segs[pi] == "**" {
                pi += 1;
            }
            if pi == p_segs.len() {
                return true;
            }
            star_p = Some(pi);
            star_t = ti;
        } else if pi < p_segs.len() && wild_match_segment(p_segs[pi], t_segs[ti]) {
            pi += 1;
            ti += 1;
        } else if let Some(sp) = star_p {
            star_t += 1;
            ti = star_t;
            pi = sp;
        } else {
            return false;
        }
    }
    while pi < p_segs.len() && p_segs[pi] == "**" {
        pi += 1;
    }
    pi == p_segs.len()
}

fn wild_match_segment(pat: &str, text: &str) -> bool {
    let (pb, tb) = (pat.as_bytes(), text.as_bytes());
    let (mut pi, mut ti, mut star_p, mut star_t) = (0usize, 0usize, None, 0usize);
    while ti < tb.len() {
        if pi < pb.len() && (pb[pi] == b'?' || pb[pi] == tb[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < pb.len() && pb[pi] == b'*' {
            star_p = Some(pi);
            pi += 1;
            star_t = ti;
        } else if let Some(sp) = star_p {
            pi = sp + 1;
            star_t += 1;
            ti = star_t;
        } else {
            return false;
        }
    }
    while pi < pb.len() && pb[pi] == b'*' {
        pi += 1;
    }
    pi == pb.len()
}

pub fn is_excluded_path(rel_path: &str, extra_excludes: &[String]) -> bool {
    DEFAULT_EXCLUDE_GLOBS.iter().any(|g| glob_matches(g, rel_path))
        || extra_excludes.iter().any(|g| glob_matches(g, rel_path))
}

fn classify_artifact_kind(path: &Path) -> Option<AssetArtifactKind> {
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    if name.ends_with(".10d") {
        Some(AssetArtifactKind::Container10d)
    } else if name.ends_with(".hmc") {
        Some(AssetArtifactKind::BundleHmc)
    } else if name.ends_with(".m64") || name.ends_with(".e64") {
        Some(AssetArtifactKind::M64)
    } else if name.ends_with(".q42.yaml") || name.ends_with(".q42.yml") {
        Some(AssetArtifactKind::ManifestQ42Yaml)
    } else if name.ends_with(".n3") {
        Some(AssetArtifactKind::OntologyN3)
    } else if name.ends_with(".vibe") {
        Some(AssetArtifactKind::VibeScript)
    } else {
        None
    }
}

/// Return `true` when `rel_path` targets a `.10d` LOD file (`lods/`, `*-lod1.10d`, `*-aboveground-lod1.10d`, `*-lod2.10d`).
pub fn is_lod_10d_rel_path(rel_path: &str) -> bool {
    let lower = rel_path.replace('\\', "/").to_ascii_lowercase();
    let fname = lower.rsplit('/').next().unwrap_or(lower.as_str());
    lower.starts_with("lods/")
        || lower.contains("/lods/")
        || matches!(fname, "lod0.10d" | "lod1.10d" | "lod2.10d")
        || fname.ends_with("-lod0.10d")
        || fname.ends_with("-lod1.10d")
        || fname.ends_with("-aboveground-lod1.10d")
        || fname.ends_with("-lod2.10d")
}

/// Return `true` when `rel_path` targets an aboveground flora LOD `.10d` (excluding underground `*rhizosphere*` root meshes).
pub fn is_aboveground_flora_lod_10d_rel_path(rel_path: &str) -> bool {
    is_lod_10d_rel_path(rel_path) && !rel_path.to_ascii_lowercase().contains("rhizosphere")
}

/// Deterministically discover and classify all candidate assets under `root` without following
/// directory or file symlinks. All filesystem read errors fail closed.
pub fn discover_and_classify_repo(
    root: &Path,
    extra_excludes: &[String],
    max_index_bytes: u64,
) -> Result<Vec<DiscoveredAsset>, String> {
    let root_meta = fs::symlink_metadata(root)
        .map_err(|e| format!("Failed inspecting upgrade root '{}': {e}", root.display()))?;
    if !root_meta.file_type().is_dir() {
        return Err(format!("Upgrade root '{}' is not a real directory", root.display()));
    }
    let mut files = Vec::new();
    collect_sorted_files(root, &mut files)?;
    let (repo_org_hint, repo_slug) = infer_repo_org_and_slug(root, None);
    let repo_m64_dom = asset_production_vibe::m64_domain_emitters::classify_m64_entity_domain(
        repo_org_hint.as_deref(),
        Some(&repo_slug),
        None,
        None,
    )
    .ok();
    let repo_donor_flora = if repo_m64_dom
        == Some(asset_production_vibe::m64_domain_emitters::M64EntityDomain::Flora)
    {
        find_repo_donor_flora_textures(root)
    } else {
        None
    };
    let strip_static_skeleton =
        asset_production_vibe::m64_domain_emitters::is_static_skeleton_free_domain_or_slug(
            repo_m64_dom,
            Some(&repo_slug),
        );
    let mut out = Vec::new();
    for abs_path in files {
        let Some(kind) = classify_artifact_kind(&abs_path) else {
            continue;
        };
        let rel = abs_path
            .strip_prefix(root)
            .map_err(|e| format!("Failed computing relative path: {e}"))?
            .to_string_lossy()
            .replace('\\', "/");
        let bytes = fs::read(&abs_path)
            .map_err(|e| format!("Failed reading '{}': {e}", abs_path.display()))?;
        let sha = sha256_hex(&bytes);
        if is_excluded_path(&rel, extra_excludes) {
            out.push(DiscoveredAsset {
                rel_path: rel,
                abs_path,
                kind,
                state: AssetAuditState::ExcludedFixtureOrPrimaryText,
                reasons: vec!["excluded_fixture_evidence_or_primary_text".into()],
                sha256_hex: sha,
            });
            continue;
        }
        let (state, reasons) = inspect_asset_state(
            kind,
            root,
            &rel,
            &abs_path,
            &bytes,
            max_index_bytes,
            repo_donor_flora.as_ref(),
            strip_static_skeleton,
        );
        out.push(DiscoveredAsset { rel_path: rel, abs_path, kind, state, reasons, sha256_hex: sha });
    }
    Ok(out)
}

pub(super) fn collect_sorted_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let read_iter = fs::read_dir(dir)
        .map_err(|e| format!("Failed reading directory '{}': {e}", dir.display()))?;
    let mut entries = Vec::new();
    for entry_res in read_iter {
        let entry = entry_res
            .map_err(|e| format!("Failed reading directory entry under '{}': {e}", dir.display()))?;
        entries.push(entry.path());
    }
    entries.sort();
    for path in entries {
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| format!("Failed inspecting '{}': {e}", path.display()))?;
        let ftype = meta.file_type();
        // Never follow file or directory symlinks (prevents cycles & external escape).
        if ftype.is_symlink() {
            continue;
        }
        if ftype.is_dir() {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if matches!(name, "target" | ".git" | "node_modules" | ".cargo")
                || name.starts_with("target-")
            {
                continue;
            }
            collect_sorted_files(&path, out)?;
        } else if ftype.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for b in Sha256::digest(bytes) {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Resolve the deepest existing ancestor via `fs::canonicalize` and lexically normalize remaining
/// non-existent tail components so equal, nested, and enclosing paths are reliably detected.
pub fn normalize_with_deepest_ancestor(path: &Path) -> PathBuf {
    use std::path::Component;
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(path)
    } else {
        path.to_path_buf()
    };
    let comps: Vec<Component<'_>> = abs.components().collect();
    let mut base_idx = 0usize;
    let mut resolved = PathBuf::new();
    for i in (1..=comps.len()).rev() {
        let prefix: PathBuf = comps[..i].iter().collect();
        if let Ok(canon) = fs::canonicalize(&prefix) {
            resolved = canon;
            base_idx = i;
            break;
        }
    }
    for comp in &comps[base_idx..] {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
                if let Ok(canon) = fs::canonicalize(&resolved) {
                    resolved = canon;
                }
            }
            other => resolved.push(other.as_os_str()),
        }
    }
    resolved
}

pub fn paths_overlap(a: &Path, b: &Path) -> bool {
    let na = normalize_with_deepest_ancestor(a);
    let nb = normalize_with_deepest_ancestor(b);
    na == nb || na.starts_with(&nb) || nb.starts_with(&na)
}
