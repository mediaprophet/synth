// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Directory-tree inventory: walks a root (honoring `.gitignore`), hashes
//! source/text files, skips binary artifacts, and merges results into the manifest.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use anyhow::{Context, Result};
use ignore::WalkBuilder;
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

use crate::codebase::hash::content_hash;
use crate::codebase::model::{mint_iri, DirEntry, FileEntry, FileStatus, Manifest};

/// Binary/artifact extensions excluded from text/codebase inventory and hashing.
const SKIP_EXTENSIONS: &[&str] = &[
    "10d", "hmc", "p64", "m64", "emf", "ktx2", "wasm", "png", "jpg", "jpeg", "webp", "exe",
    "dll", "lib", "rlib", "so", "dylib", "pdb", "zip",
];

fn should_skip_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| {
            let lower = ext.to_ascii_lowercase();
            SKIP_EXTENSIONS.contains(&lower.as_str())
        })
        .unwrap_or(false)
}

type HashCache = HashMap<PathBuf, (u64, String, String)>;

fn hash_cache() -> &'static Mutex<HashCache> {
    static CACHE: OnceLock<Mutex<HashCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn system_time_to_rfc3339(t: std::time::SystemTime) -> String {
    OffsetDateTime::from(t)
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string())
}

fn normalize_rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Walk `root`, build/refresh the manifest, preserving prior scan state.
///
/// - Binary/artifact extensions (`.10d`, `.hmc`, `.p64`, `.m64`, `.emf`, `.ktx2`,
///   `.wasm`, images, native binaries, `.zip`) are skipped.
/// - Reuses prior SHA-256 fast-path when `size` and `mtime` match in the
///   in-process cache (or `mtime` matches the persisted manifest entry when
///   `size` is not persisted in `FileEntry`).
/// - New files → `Pending`.
/// - Files whose content hash changed → `Stale` if previously `Processed`,
///   `Pending` otherwise.
/// - Unchanged files keep their status and timestamps.
/// - Paths that disappeared are dropped.
pub fn build_inventory(root: &Path, prior: &Manifest) -> Result<Manifest> {
    let root = root
        .canonicalize()
        .with_context(|| format!("scan root {} not found", root.display()))?;

    let root_name = if prior.root_name.is_empty() {
        root.file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "root".to_string())
    } else {
        prior.root_name.clone()
    };

    let mut m = Manifest {
        root_name,
        ..Default::default()
    };
    // Seed with prior IRIs: reused nodes keep theirs, fresh mints avoid them.
    let mut used_iris: HashSet<String> = prior
        .files
        .values()
        .map(|f| f.iri.clone())
        .chain(prior.dirs.values().map(|d| d.iri.clone()))
        .collect();

    // Root directory node.
    let root_iri = match prior.dirs.get("") {
        Some(d) => d.iri.clone(),
        None => mint_iri("d_", "", &mut used_iris),
    };
    used_iris.insert(root_iri.clone());
    m.dirs.insert(
        String::new(),
        DirEntry {
            iri: root_iri,
            rel_path: String::new(),
        },
    );

    let walker = WalkBuilder::new(&root)
        .hidden(true) // skip dotfiles/dirs (also skips our own .audit out dir)
        .build();

    for entry in walker {
        let entry = entry?;
        let path = entry.path();
        if path == root {
            continue;
        }
        let rel = normalize_rel(&root, path);
        let file_type = match entry.file_type() {
            Some(ft) => ft,
            None => continue,
        };

        if file_type.is_dir() {
            let iri = match prior.dirs.get(&rel) {
                Some(d) => d.iri.clone(),
                None => mint_iri("d_", &rel, &mut used_iris),
            };
            used_iris.insert(iri.clone());
            m.dirs.insert(rel.clone(), DirEntry { iri, rel_path: rel });
        } else if file_type.is_file() {
            if should_skip_file(path) {
                continue;
            }
            let metadata = entry.metadata().ok();
            let size = metadata.as_ref().map(|md| md.len());
            let modified = metadata
                .as_ref()
                .and_then(|md| md.modified().ok())
                .map(system_time_to_rfc3339)
                .unwrap_or_else(|| "1970-01-01T00:00:00Z".to_string());

            let prior_entry = prior.files.get(&rel);
            let cached_hash = size.and_then(|sz| {
                let guard = hash_cache().lock().ok()?;
                match guard.get(path) {
                    Some((cached_sz, cached_mtime, h))
                        if *cached_sz == sz && *cached_mtime == modified =>
                    {
                        Some(h.clone())
                    }
                    _ => None,
                }
            });
            let hash = if let Some(h) = cached_hash {
                h
            } else if let Some(old) = prior_entry.filter(|o| {
                !o.content_hash.is_empty()
                    && o.modified_at == modified
                    && modified != "1970-01-01T00:00:00Z"
            }) {
                let h = old.content_hash.clone();
                if let (Some(sz), Ok(mut guard)) = (size, hash_cache().lock()) {
                    guard.insert(path.to_path_buf(), (sz, modified.clone(), h.clone()));
                }
                h
            } else {
                let h = content_hash(path)
                    .with_context(|| format!("hashing {}", path.display()))?;
                if let (Some(sz), Ok(mut guard)) = (size, hash_cache().lock()) {
                    guard.insert(path.to_path_buf(), (sz, modified.clone(), h.clone()));
                }
                h
            };

            let language = Manifest::language_for(&rel);

            let (status, processed_at, graph_file, error, iri) = match prior_entry {
                Some(old) if old.content_hash == hash => (
                    old.status,
                    old.processed_at.clone(),
                    old.graph_file.clone(),
                    old.error.clone(),
                    old.iri.clone(),
                ),
                Some(old) => (
                    if old.status == FileStatus::Processed {
                        FileStatus::Stale
                    } else {
                        FileStatus::Pending
                    },
                    old.processed_at.clone(),
                    old.graph_file.clone(),
                    None,
                    old.iri.clone(),
                ),
                None => (
                    FileStatus::Pending,
                    None,
                    None,
                    None,
                    mint_iri("f_", &rel, &mut used_iris),
                ),
            };
            used_iris.insert(iri.clone());

            m.files.insert(
                rel.clone(),
                FileEntry {
                    iri,
                    rel_path: rel,
                    language,
                    content_hash: hash,
                    modified_at: modified,
                    status,
                    processed_at,
                    graph_file,
                    error,
                },
            );
        }
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_binary_and_artifact_extensions() {
        for name in [
            "scene.10d",
            "world.hmc",
            "weights.p64",
            "cell.m64",
            "field.emf",
            "tex.ktx2",
            "app.wasm",
            "shot.PNG",
            "photo.jpg",
            "photo.jpeg",
            "pic.webp",
            "bin.exe",
            "mod.dll",
            "arch.lib",
            "crate.rlib",
            "libfoo.so",
            "libfoo.dylib",
            "sym.pdb",
            "bundle.zip",
        ] {
            assert!(should_skip_file(Path::new(name)), "expected skip for {name}");
        }
        assert!(!should_skip_file(Path::new("lib.rs")));
        assert!(!should_skip_file(Path::new("suite.vibe")));
    }

    #[test]
    fn build_inventory_skips_binaries_and_reuses_unchanged_state() {
        let dir = std::env::temp_dir().join(format!("synth_audit_inv_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.rs"), "fn main() {}\n").unwrap();
        std::fs::write(dir.join("scene.10d"), b"binary10d").unwrap();
        std::fs::write(dir.join("shot.png"), b"fakepng").unwrap();

        let m1 = build_inventory(&dir, &Manifest::default()).unwrap();
        assert!(m1.files.contains_key("main.rs"));
        assert!(!m1.files.contains_key("scene.10d"));
        assert!(!m1.files.contains_key("shot.png"));

        let mut prior = m1;
        prior.files.get_mut("main.rs").unwrap().status = FileStatus::Processed;
        let m2 = build_inventory(&dir, &prior).unwrap();
        assert_eq!(m2.files["main.rs"].status, FileStatus::Processed);
        assert_eq!(
            m2.files["main.rs"].content_hash,
            prior.files["main.rs"].content_hash
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
