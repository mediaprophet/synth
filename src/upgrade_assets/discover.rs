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

/// Infer `(org_hint, repo_slug)` from a repository `root` directory and optional `rel_path`,
/// consulting `plenum-manifest.json` / `manifest.q42.yaml` when present.
pub fn infer_repo_org_and_slug(root: &Path, rel_path: Option<&str>) -> (Option<String>, String) {
    let mut org_hint = root
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| {
            matches!(
                s.as_str(),
                "intenteco"
                    | "eco-intent"
                    | "qualia-poiesis"
                    | "poiesis"
                    | "humancentrichealth"
                    | "webcivics"
            )
        });
    let mut slug = root
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("asset")
        .to_string();

    if let Ok(plenum) = fs::read_to_string(root.join("plenum-manifest.json")) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&plenum) {
            if let Some(s) = val.get("slug").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                slug = s.to_string();
            }
            if org_hint.is_none() {
                if let Some(sr) = val.get("source_repo").and_then(|v| v.as_str()) {
                    org_hint = Some(sr.to_ascii_lowercase());
                } else if let Some(id) = val.get("@id").and_then(|v| v.as_str()) {
                    let id_l = id.to_ascii_lowercase();
                    if id_l.contains("humancentrichealth") {
                        org_hint = Some("humancentrichealth".into());
                    } else if id_l.contains("poiesis") {
                        org_hint = Some("qualia-poiesis".into());
                    } else if id_l.contains("ecopunk") || id_l.contains("intenteco") {
                        org_hint = Some("intenteco".into());
                    }
                }
            }
        }
    }

    if matches!(slug.as_str(), "repo" | "dist" | "." | "") {
        if let Some(rel) = rel_path {
            let fname = rel.rsplit('/').next().unwrap_or(rel);
            let stem = fname
                .strip_suffix(".m64")
                .or_else(|| fname.strip_suffix(".e64"))
                .or_else(|| fname.strip_suffix(".hmc"))
                .or_else(|| fname.strip_suffix(".10d"))
                .unwrap_or(fname);
            for suf in [
                "-strata",
                "-holo",
                "-tissue",
                "-shell",
                "-geodetic",
                "-pbr",
                "-aboveground-lod1",
                "-lod0",
                "-lod1",
                "-lod2",
            ] {
                if let Some(s) = stem.strip_suffix(suf) {
                    if !s.is_empty() {
                        slug = s.to_string();
                        break;
                    }
                }
            }
            if matches!(slug.as_str(), "repo" | "dist" | "." | "") && !stem.is_empty() {
                slug = stem.to_string();
            }
        }
    }
    (org_hint, slug)
}

/// Scan non-LOD `.10d` files (and `dist/textures/{bark,foliage}-*.png` if present) under `root`
/// to collect sibling donor flora bark/foliage texture SHA-256 digests (`WP-03`, `WP-11`, `WP-49`).
pub fn find_repo_donor_flora_textures(
    root: &Path,
) -> Option<asset_production_vibe::flora_lod_textures::FloraPbrTextureDigests> {
    use asset_production_vibe::flora_lod_textures::{
        extract_flora_textures_from_10d, FloraPbrTextureDigests,
    };
    let mut files = Vec::new();
    let _ = collect_sorted_files(root, &mut files);
    let mut combined = FloraPbrTextureDigests::default();

    for path in &files {
        let Ok(rel_os) = path.strip_prefix(root) else { continue; };
        let rel = rel_os.to_string_lossy().replace('\\', "/");
        if is_excluded_path(&rel, &[]) {
            continue;
        }
        let lower = rel.to_ascii_lowercase();
        if lower.ends_with(".10d") && !is_lod_10d_rel_path(&rel) {
            if let Ok(bytes) = fs::read(path) {
                if let Some(d) = extract_flora_textures_from_10d(&bytes) {
                    combined.merge_missing_from(&d);
                }
            }
        } else if lower.ends_with(".png") {
            let fname = lower.rsplit('/').next().unwrap_or("");
            let slot = match fname {
                "bark-albedo.png" => Some(0),
                "bark-normal.png" => Some(1),
                "bark-orm.png" => Some(2),
                "foliage-albedo.png" => Some(3),
                "foliage-normal.png" => Some(4),
                "foliage-orm.png" => Some(5),
                _ => None,
            };
            if let Some(slot_idx) = slot {
                if let Ok(bytes) = fs::read(path) {
                    let digest: [u8; 32] = Sha256::digest(&bytes).into();
                    match slot_idx {
                        0 if combined.bark_albedo == [0; 32] => combined.bark_albedo = digest,
                        1 if combined.bark_normal == [0; 32] => combined.bark_normal = digest,
                        2 if combined.bark_orm == [0; 32] => combined.bark_orm = digest,
                        3 if combined.foliage_albedo == [0; 32] => combined.foliage_albedo = digest,
                        4 if combined.foliage_normal == [0; 32] => combined.foliage_normal = digest,
                        5 if combined.foliage_orm == [0; 32] => combined.foliage_orm = digest,
                        _ => {}
                    }
                }
            }
        }
    }
    combined.has_any().then_some(combined)
}

/// Extract primary non-LOD `.10d` mesh AABB bounds `[min, max]` from `root` for `.m64` regeneration.
pub fn find_repo_primary_aabb(root: &Path) -> ([f32; 3], [f32; 3]) {
    let mut files = Vec::new();
    let _ = collect_sorted_files(root, &mut files);
    for path in &files {
        let Ok(rel_os) = path.strip_prefix(root) else { continue; };
        let rel = rel_os.to_string_lossy().replace('\\', "/");
        if rel.to_ascii_lowercase().ends_with(".10d")
            && !is_lod_10d_rel_path(&rel)
            && !is_excluded_path(&rel, &[])
        {
            if let Ok(bytes) = fs::read(path) {
                if let Ok(m) = qualia_core_db::render::compile_10d::decode_10d_mesh(&bytes) {
                    return (m.min, m.max);
                }
            }
        }
    }
    ([-0.6, 0.0, -0.6], [0.6, 2.0, 0.6])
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
    let strip_static_skeleton = repo_m64_dom
        == Some(asset_production_vibe::m64_domain_emitters::M64EntityDomain::GeologicalTerrain);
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
    root: &Path,
    rel_path: &str,
    abs_path: &Path,
    bytes: &[u8],
    max_index_bytes: u64,
    repo_donor_flora: Option<&asset_production_vibe::flora_lod_textures::FloraPbrTextureDigests>,
    strip_static_skeleton: bool,
) -> (AssetAuditState, Vec<String>) {
    match kind {
        AssetArtifactKind::Container10d => inspect_10d_state_with_context(
            Some(rel_path),
            bytes,
            repo_donor_flora,
            strip_static_skeleton,
        ),
        AssetArtifactKind::BundleHmc => inspect_hmc_state(root, rel_path, abs_path, bytes, max_index_bytes),
        AssetArtifactKind::M64 => inspect_m64_state(root, rel_path, bytes),
        AssetArtifactKind::ManifestQ42Yaml => inspect_q42_yaml_state(bytes),
        AssetArtifactKind::OntologyN3 | AssetArtifactKind::VibeScript => inspect_text_state(bytes),
    }
}

/// Structural `.10d` validator aligned with `asset_upgrader::upgrade_10d_bytes` (`HOLO` `0x0306`,
/// `PROC`, `PRV1`, `MAT5`, `TXVR` `0x0412` when textured, and sibling donor flora LOD texture checks).
fn inspect_10d_state_with_context(
    rel_path: Option<&str>,
    bytes: &[u8],
    donor_flora: Option<&asset_production_vibe::flora_lod_textures::FloraPbrTextureDigests>,
    strip_static_skeleton: bool,
) -> (AssetAuditState, Vec<String>) {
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

    let (
        mut has_holo_v2,
        mut has_proc,
        mut has_prov,
        mut has_materials,
        mut mat_is_mat5,
        mut has_skeletal_animation,
    ) = (false, false, false, false, false, false);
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
            Some(SectionType::SkeletalAnimation) => has_skeletal_animation = true,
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
    if strip_static_skeleton && has_skeletal_animation {
        missing.push("unexpected_static_terrain_or_water_skeleton".into());
    }

    let untextured = asset_production_vibe::flora_lod_textures::container_10d_missing_material_textures(bytes);
    if let Some(rel) = rel_path {
        if is_aboveground_flora_lod_10d_rel_path(rel)
            && untextured
            && donor_flora.is_some_and(|d| d.has_any())
        {
            missing.push("missing_flora_lod_textures".into());
        }
    }
    if !untextured && !asset_production_vibe::hmc_toc_metadata::has_10d_txvr_hints(bytes) {
        missing.push("missing_TXVR_0x0412".into());
    }

    if missing.is_empty() { (AssetAuditState::UpToDate, missing) } else { (AssetAuditState::NeedsUpgrade, missing) }
}

/// Standalone `.m64` validator checking domain-authentic record modes (`0x00`/`0x01`/`0x02`/`0x04`/`0x05`)
/// against `(org_hint, repo_slug)` so wrong-mode `16,512 B` `Mode 0x02` stamps and subterranean
/// `-301.5 m` `catchment-600m.m64` files are marked `NeedsUpgrade` (`WP-12`, `WP-14`, `WP-49`).
fn inspect_m64_state(root: &Path, rel_path: &str, bytes: &[u8]) -> (AssetAuditState, Vec<String>) {
    let (org_hint, slug) = infer_repo_org_and_slug(root, Some(rel_path));
    let Ok(expected_domain) = asset_production_vibe::m64_domain_emitters::classify_m64_entity_domain(
        org_hint.as_deref(),
        Some(&slug),
        None,
        None,
    ) else {
        return (AssetAuditState::NeedsUpgrade, vec!["unclassified_domain_m64".into()]);
    };
    match asset_production_vibe::m64_domain_emitters::validate_domain_m64_bytes(
        bytes,
        Some(expected_domain),
    ) {
        Ok(_) => (AssetAuditState::UpToDate, Vec::new()),
        Err(err) => (
            AssetAuditState::NeedsUpgrade,
            vec![format!("invalid_domain_m64({}): {err}", expected_domain.mode_tag())],
        ),
    }
}

/// Structural `.hmc` validator aligned with `asset_upgrader::upgrade_hmc_bytes` (`WP-49`):
/// verifies 4 KB page alignment, `OntologicalIndex`, CBOR TOC `BundleEntry.meta` (`.emf`
/// `inline_envelope` + `.ktx2` `mip_prefix_lengths`), uncooked PNG/JPEG detection, embedded
/// `.10d` (`HOLO` v2 + `MAT5` + `TXVR` + flora LOD textures), and embedded `.m64` domain validity.
fn inspect_hmc_state(
    root: &Path,
    rel_path: &str,
    abs_path: &Path,
    bytes: &[u8],
    max_index_bytes: u64,
) -> (AssetAuditState, Vec<String>) {
    use asset_production_vibe::asset_upgrader::ktx2_hmc_cooker::{
        collect_10d_material_texture_semantics, cooked_ktx2_hmc_key, is_canonical_hmc_ktx2_key,
        is_cookable_raster_entry,
    };
    use asset_production_vibe::flora_lod_textures::{
        extract_flora_textures_from_10d, FloraPbrTextureDigests,
    };
    use asset_production_vibe::hmc_toc_metadata::{compute_ktx2_mip_prefixes, decode_hmc_entry_meta};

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

    let (org_hint, repo_slug) = infer_repo_org_and_slug(root, Some(rel_path));
    let expected_m64_dom = asset_production_vibe::m64_domain_emitters::classify_m64_entity_domain(
        org_hint.as_deref(),
        Some(&repo_slug),
        None,
        None,
    )
    .ok();

    let is_flora_hmc = expected_m64_dom
        == Some(asset_production_vibe::m64_domain_emitters::M64EntityDomain::Flora);
    let strip_static_skeleton = expected_m64_dom
        == Some(asset_production_vibe::m64_domain_emitters::M64EntityDomain::GeologicalTerrain);

    let mut hmc_donor_flora = FloraPbrTextureDigests::default();
    let mut referenced_mat_digests = std::collections::BTreeMap::new();
    let mut logical_ktx2_ids = std::collections::BTreeSet::new();

    for entry in bundle.entries() {
        let lower = entry.key.to_ascii_lowercase();
        if lower.ends_with(".10d") || entry.kind == "10d" {
            if let Some(sub_bytes) = bundle.get(&entry.key) {
                collect_10d_material_texture_semantics(sub_bytes, &mut referenced_mat_digests);
                if is_flora_hmc && !is_lod_10d_rel_path(&entry.key) {
                    if let Some(d) = extract_flora_textures_from_10d(sub_bytes) {
                        hmc_donor_flora.merge_missing_from(&d);
                    }
                }
            }
        }
    }

    let mut missing_unkeyed_tex = false;
    let mut missing_ktx2_prefixes = false;
    let mut missing_emf_envelope = false;
    let mut invalid_embedded_m64 = false;
    let mut legacy_embedded_10d = false;

    for entry in bundle.entries() {
        let lower = entry.key.to_ascii_lowercase();
        if lower.ends_with(".ktx2") || entry.kind == "image/ktx2" {
            if !is_canonical_hmc_ktx2_key(&entry.key) {
                missing_unkeyed_tex = true;
            }
            let decoded_meta = entry.meta.as_deref().and_then(|m| decode_hmc_entry_meta(m).ok());
            if let Some(ref dm) = decoded_meta {
                if let Some(ref lid) = dm.logical_texture_id {
                    logical_ktx2_ids.insert(lid.clone());
                }
            }
            if let Some(sub_bytes) = bundle.get(&entry.key) {
                if compute_ktx2_mip_prefixes(sub_bytes).is_ok()
                    && !decoded_meta.is_some_and(|m| !m.mip_prefix_lengths.is_empty())
                {
                    missing_ktx2_prefixes = true;
                }
            }
        } else if lower.ends_with(".exr") && !entry.key.starts_with("textures/exr/") {
            missing_unkeyed_tex = true;
        } else if lower.ends_with(".emf") || entry.kind == "emf" {
            let has_env = entry
                .meta
                .as_deref()
                .and_then(|m| decode_hmc_entry_meta(m).ok())
                .is_some_and(|m| m.inline_envelope.is_some());
            if !has_env {
                missing_emf_envelope = true;
            }
        } else if lower.ends_with(".m64") || entry.kind == "m64" {
            if let Some(sub_bytes) = bundle.get(&entry.key) {
                if asset_production_vibe::m64_domain_emitters::validate_domain_m64_bytes(
                    sub_bytes,
                    expected_m64_dom,
                )
                .is_err()
                {
                    invalid_embedded_m64 = true;
                }
            }
        } else if lower.ends_with(".10d") || entry.kind == "10d" {
            if let Some(sub_bytes) = bundle.get(&entry.key) {
                let donor = (is_flora_hmc && hmc_donor_flora.has_any()).then_some(&hmc_donor_flora);
                let (sub_state, _) = inspect_10d_state_with_context(
                    Some(&entry.key),
                    sub_bytes,
                    donor,
                    strip_static_skeleton,
                );
                if sub_state != AssetAuditState::UpToDate {
                    legacy_embedded_10d = true;
                }
            }
        }
    }

    let mut has_uncooked_png = false;
    for entry in bundle.entries() {
        if let Some(sub_bytes) = bundle.get(&entry.key) {
            let sha: [u8; 32] = Sha256::digest(sub_bytes).into();
            if is_cookable_raster_entry(&entry.key, &entry.kind, &sha, &referenced_mat_digests) {
                let sha_hex = sha256_hex(sub_bytes);
                let expected_ktx_key = cooked_ktx2_hmc_key(&sha_hex);
                if bundle.entry(&expected_ktx_key).is_none() && !logical_ktx2_ids.contains(&sha_hex) {
                    has_uncooked_png = true;
                    break;
                }
            }
        }
    }

    if missing_unkeyed_tex { missing.push("legacy_unkeyed_ktx2_texture".into()); }
    if missing_ktx2_prefixes { missing.push("missing_ktx2_toc_mip_prefixes".into()); }
    if has_uncooked_png { missing.push("uncooked_png_texture_missing_ktx2_pyramid".into()); }
    if missing_emf_envelope { missing.push("missing_emf_toc_inline_envelope".into()); }
    if invalid_embedded_m64 { missing.push("invalid_embedded_domain_m64".into()); }
    if legacy_embedded_10d { missing.push("legacy_embedded_10d".into()); }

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
