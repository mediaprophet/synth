//! Deterministic repository asset discovery, polynomial glob exclusions, symlink-safe
//! traversal, and structural `.10d`/`.hmc` pre-upgrade classification (`WP-SOTA-23`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use std::fs;
use std::path::{Path, PathBuf};

use qualia_core_db::bundle::{BundleReader, ONTOLOGICAL_INDEX_ENTRY_KEY};
use qualia_core_db::container_10d::{
    compute_whole_file_crc32c, decode_manifold_identity_v2, parse_section_table,
    Container10dHeader, SectionType, TypedFieldRecord, FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE,
    MAGIC_MAT5, MANIFOLD_IDENTITY_V2_MAX_FIELDS,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::production::verify_hmc_ontological_index_file_if_present;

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
        let (state, reasons) = inspect_asset_state(kind, &abs_path, &bytes, max_index_bytes);
        out.push(DiscoveredAsset { rel_path: rel, abs_path, kind, state, reasons, sha256_hex: sha });
    }
    Ok(out)
}

fn collect_sorted_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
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

fn inspect_asset_state(
    kind: AssetArtifactKind,
    abs_path: &Path,
    bytes: &[u8],
    max_index_bytes: u64,
) -> (AssetAuditState, Vec<String>) {
    match kind {
        AssetArtifactKind::Container10d => inspect_10d_state(bytes),
        AssetArtifactKind::BundleHmc => inspect_hmc_state(abs_path, bytes, max_index_bytes),
        AssetArtifactKind::ManifestQ42Yaml => inspect_q42_yaml_state(bytes),
        AssetArtifactKind::OntologyN3 | AssetArtifactKind::VibeScript => inspect_text_state(bytes),
    }
}

/// Structural `.10d` validator aligned with `asset_upgrader::upgrade_10d_bytes` (`HOLO` `0x0306`
/// in `MID2`, `PROC`, `PRV1`, and `MAT5` when materials are present; optional `MM64` sidecars live in `.hmc`).
fn inspect_10d_state(bytes: &[u8]) -> (AssetAuditState, Vec<String>) {
    let header = match Container10dHeader::parse(bytes) {
        Ok(h) => h,
        Err(e) => return (AssetAuditState::ParseError, vec![format!("invalid_10d_header: {e}")]),
    };
    let actual_crc = compute_whole_file_crc32c(bytes);
    if actual_crc != header.header_crc32c {
        return (AssetAuditState::ParseError, vec!["invalid_10d_crc32c".into()]);
    }
    let sections = match parse_section_table(bytes, &header) {
        Ok(s) if !s.is_empty() => s,
        Ok(_) => return (AssetAuditState::ParseError, vec!["empty_10d_section_table".into()]),
        Err(e) => {
            return (AssetAuditState::ParseError, vec![format!("invalid_10d_section_table: {e:?}")]);
        }
    };

    let (mut has_holo_v2, mut has_proc, mut has_prov, mut has_materials, mut mat_is_mat5) =
        (false, false, false, false, false);
    for desc in sections {
        let Some(sec_end) = desc.byte_offset.checked_add(desc.byte_length) else { continue; };
        let Some(sec) = bytes.get(desc.byte_offset as usize..sec_end as usize) else { continue; };
        match SectionType::from_u8(desc.section_type) {
            Some(SectionType::Materials) => {
                has_materials = true;
                mat_is_mat5 = sec.starts_with(&MAGIC_MAT5);
            }
            Some(SectionType::ProceduralSynthesis) => has_proc = true,
            Some(SectionType::ProvenanceSidecar) => has_prov = true,
            Some(SectionType::ManifoldIdentityV2) => {
                let mut fields = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
                if let Ok((_, count)) = decode_manifold_identity_v2(sec, &[], &mut fields) {
                    if fields[..count]
                        .iter()
                        .any(|f| f.kind == FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE)
                    {
                        has_holo_v2 = true;
                    }
                }
            }
            _ => {}
        }
    }

    let mut missing = Vec::new();
    if !has_holo_v2 { missing.push("missing_HOLO_0x0306".into()); }
    if !has_proc { missing.push("missing_PROC".into()); }
    if !has_prov { missing.push("missing_PRV1".into()); }
    if has_materials && !mat_is_mat5 { missing.push("missing_MAT5".into()); }
    if missing.is_empty() { (AssetAuditState::UpToDate, missing) } else { (AssetAuditState::NeedsUpgrade, missing) }
}

/// Structural `.hmc` validator aligned with `asset_upgrader::upgrade_hmc_bytes`.
fn inspect_hmc_state(abs_path: &Path, bytes: &[u8], max_index_bytes: u64) -> (AssetAuditState, Vec<String>) {
    if bytes.len() >= 4 && &bytes[0..4] == b"PK\x03\x04" {
        return (
            AssetAuditState::NeedsUpgrade,
            vec!["legacy_zip_hmc".into(), "missing_4kb_qbdl".into(), "missing_ontological_index".into()],
        );
    }
    let bundle = match BundleReader::parse(bytes) {
        Ok(b) => b,
        Err(e) => return (AssetAuditState::ParseError, vec![format!("invalid_qbdl_hmc: {e}")]),
    };

    let mut missing = Vec::new();
    if !bundle.is_page_aligned_4096() {
        missing.push("missing_BUNDLE_FLAG_PAGE_ALIGN_4096".into());
    }
    let has_index_key = bundle.entry(ONTOLOGICAL_INDEX_ENTRY_KEY).is_some();
    match verify_hmc_ontological_index_file_if_present(abs_path, max_index_bytes) {
        Ok(Some(_)) if has_index_key => {}
        Ok(_) => missing.push("missing_manifest_ontological_index".into()),
        Err(e) => return (AssetAuditState::ParseError, vec![format!("ontological_index_error: {e}")]),
    }
    for entry in bundle.entries() {
        let lower = entry.key.to_ascii_lowercase();
        if lower.ends_with(".ktx2") && !entry.key.starts_with("textures/svt/") {
            missing.push("legacy_unkeyed_ktx2_texture".into());
            break;
        }
        if lower.ends_with(".exr") && !entry.key.starts_with("textures/exr/") {
            missing.push("legacy_unkeyed_exr_texture".into());
            break;
        }
    }
    for entry in bundle.entries() {
        if entry.key.to_ascii_lowercase().ends_with(".10d") || entry.kind == "10d" {
            if let Some(sub_bytes) = bundle.get(&entry.key) {
                let (sub_state, _) = inspect_10d_state(sub_bytes);
                if sub_state != AssetAuditState::UpToDate {
                    missing.push("legacy_embedded_10d".into());
                    break;
                }
            }
        }
    }
    if missing.is_empty() { (AssetAuditState::UpToDate, missing) } else { (AssetAuditState::NeedsUpgrade, missing) }
}

fn inspect_q42_yaml_state(bytes: &[u8]) -> (AssetAuditState, Vec<String>) {
    let txt = String::from_utf8_lossy(bytes);
    let mut missing = Vec::new();
    if !txt.contains("PC-PAYDOWN-1.0") { missing.push("missing_PC-PAYDOWN-1.0".into()); }
    if !txt.contains("maturity_tier") && !txt.contains("CommonsMaturityTier") {
        missing.push("missing_M0_M3_maturity".into());
    }
    if txt.contains(concat!("pay", "load_key")) && !txt.contains("parcel_key") {
        missing.push("legacy_key_rename_to_parcel_key".into());
    }
    if missing.is_empty() { (AssetAuditState::UpToDate, missing) } else { (AssetAuditState::NeedsUpgrade, missing) }
}

fn inspect_text_state(bytes: &[u8]) -> (AssetAuditState, Vec<String>) {
    let lower = String::from_utf8_lossy(bytes).to_ascii_lowercase();
    let mut reasons = Vec::new();
    if lower.contains(concat!("sover", "eign")) { reasons.push("prohibited_terminology_cleanup".into()); }
    if lower.contains(concat!("pay", "load_key")) && !lower.contains("parcel_key") {
        reasons.push("legacy_key_rename_to_parcel_key".into());
    }
    if reasons.is_empty() { (AssetAuditState::UpToDate, reasons) } else { (AssetAuditState::NeedsUpgrade, reasons) }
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
