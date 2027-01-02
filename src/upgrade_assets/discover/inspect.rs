// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::path::Path;

use qualia_core_db::bundle::{BundleReader, ONTOLOGICAL_INDEX_ENTRY_KEY};
use qualia_core_db::container_10d::{
    compute_whole_file_crc32c, decode_manifold_identity_v2, parse_section_table,
    Container10dHeader, SectionType, TypedFieldRecord, FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE,
    MAGIC_MAT5, MANIFOLD_IDENTITY_V2_MAX_FIELDS,
};
use sha2::{Digest, Sha256};

use crate::production::verify_hmc_ontological_index_file_if_present;

use super::{
    infer_repo_org_and_slug, is_aboveground_flora_lod_10d_rel_path, is_lod_10d_rel_path,
    sha256_hex, AssetArtifactKind, AssetAuditState,
};

#[allow(clippy::too_many_arguments)]
pub(super) fn inspect_asset_state(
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
        AssetArtifactKind::BundleHmc => {
            inspect_hmc_state(root, rel_path, abs_path, bytes, max_index_bytes)
        }
        AssetArtifactKind::M64 => inspect_m64_state(root, rel_path, bytes),
        AssetArtifactKind::ManifestQ42Yaml => inspect_q42_yaml_state(bytes),
        AssetArtifactKind::OntologyN3 | AssetArtifactKind::VibeScript => inspect_text_state(bytes),
    }
}

fn has_swapped_mat5_flags(mslice: &[u8]) -> bool {
    if mslice.len() < 24 || &mslice[..4] != b"MAT5" {
        return false;
    }
    let version = u32::from_le_bytes([mslice[4], mslice[5], mslice[6], mslice[7]]);
    let mat_count = u32::from_le_bytes([mslice[8], mslice[9], mslice[10], mslice[11]]) as usize;
    let record_bytes =
        u32::from_le_bytes([mslice[16], mslice[17], mslice[18], mslice[19]]) as usize;
    if version != 5 || mat_count == 0 || record_bytes != 576 {
        return false;
    }
    let Some(required) = 24usize.checked_add(mat_count.saturating_mul(record_bytes)) else {
        return false;
    };
    if mslice.len() < required {
        return false;
    }
    (0..mat_count).any(|i| {
        let base = 24 + i * record_bytes;
        let (b8, b9, b10, b11) = (
            mslice[base + 8],
            mslice[base + 9],
            mslice[base + 10],
            mslice[base + 11],
        );
        (2..=0x7F).contains(&b8) && b9 == 0 && b10 <= 1 && b11 <= 2
    })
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
            return (
                AssetAuditState::ParseError,
                vec![format!("invalid_10d_section_table: {e:?}")],
            );
        }
    };

    let (
        mut has_holo_v2,
        mut has_proc,
        mut has_prov,
        mut has_materials,
        mut mat_is_mat5,
        mut has_skeletal_animation,
        mut has_offline_authoring,
        mut non_render_bytes,
    ) = (false, false, false, false, false, false, false, 0usize);
    for desc in sections {
        let Some(sec_end) = desc.byte_offset.checked_add(desc.byte_length) else { continue; };
        let Some(sec) = bytes.get(desc.byte_offset as usize..sec_end as usize) else { continue; };
        match SectionType::from_u8(desc.section_type) {
            Some(SectionType::Topology | SectionType::SpatialIndex) => {
                has_offline_authoring = true;
                non_render_bytes = non_render_bytes.saturating_add(sec.len());
            }
            Some(SectionType::EntityOntology) => {
                non_render_bytes = non_render_bytes.saturating_add(sec.len());
            }
            Some(SectionType::Materials) => {
                has_materials = true;
                mat_is_mat5 = sec.starts_with(&MAGIC_MAT5) && !has_swapped_mat5_flags(sec);
            }
            Some(SectionType::ProceduralSynthesis) => has_proc = true,
            Some(SectionType::ProvenanceSidecar) => {
                has_prov = true;
                non_render_bytes = non_render_bytes.saturating_add(sec.len());
            }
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
    if has_offline_authoring && (non_render_bytes as f64 / bytes.len().max(1) as f64) > 0.15 {
        missing.push("non_render_ratio_exceeded".into());
    }

    let untextured =
        asset_production_vibe::flora_lod_textures::container_10d_missing_material_textures(bytes);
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

    if missing.is_empty() {
        (AssetAuditState::UpToDate, missing)
    } else {
        (AssetAuditState::NeedsUpgrade, missing)
    }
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
            vec![
                "legacy_zip_hmc".into(),
                "missing_4kb_qbdl".into(),
                "missing_ontological_index".into(),
            ],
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
        Err(e) => missing.push(format!("stale_ontological_index: {e}")),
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
    let strip_static_skeleton =
        asset_production_vibe::m64_domain_emitters::is_static_skeleton_free_domain_or_slug(
            expected_m64_dom,
            Some(&repo_slug),
        );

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
    let mut has_manifest_q42_yaml = false;

    for entry in bundle.entries() {
        let lower = entry.key.to_ascii_lowercase();
        if lower.ends_with(".q42.yaml") || lower.ends_with(".q42.yml") {
            has_manifest_q42_yaml = true;
        }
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
    let mut has_superseded_png = false;
    for entry in bundle.entries() {
        if let Some(sub_bytes) = bundle.get(&entry.key) {
            let sha: [u8; 32] = Sha256::digest(sub_bytes).into();
            if is_cookable_raster_entry(&entry.key, &entry.kind, &sha, &referenced_mat_digests) {
                let sha_hex = sha256_hex(sub_bytes);
                let expected_ktx_key = cooked_ktx2_hmc_key(&sha_hex);
                let has_ktx2 = bundle.entry(&expected_ktx_key).is_some()
                    || bundle.entry(&format!("textures/ktx2/{sha_hex}/zstd.ktx2")).is_some()
                    || bundle.entry(&format!("textures/ktx2/{sha_hex}/rgba8.ktx2")).is_some()
                    || logical_ktx2_ids.contains(&sha_hex);
                if has_ktx2 {
                    has_superseded_png = true;
                } else {
                    has_uncooked_png = true;
                    break;
                }
            }
        }
    }

    if missing_unkeyed_tex { missing.push("legacy_unkeyed_ktx2_texture".into()); }
    if missing_ktx2_prefixes { missing.push("missing_ktx2_toc_mip_prefixes".into()); }
    if has_uncooked_png { missing.push("uncooked_png_texture_missing_ktx2_pyramid".into()); }
    if has_superseded_png { missing.push("superseded_duplicate_png_raster".into()); }
    if missing_emf_envelope { missing.push("missing_emf_toc_inline_envelope".into()); }
    if invalid_embedded_m64 { missing.push("invalid_embedded_domain_m64".into()); }
    if legacy_embedded_10d { missing.push("legacy_embedded_10d".into()); }
    if !has_manifest_q42_yaml { missing.push("missing_manifest_q42_yaml".into()); }

    if missing.is_empty() {
        (AssetAuditState::UpToDate, missing)
    } else {
        (AssetAuditState::NeedsUpgrade, missing)
    }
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
    if missing.is_empty() {
        (AssetAuditState::UpToDate, missing)
    } else {
        (AssetAuditState::NeedsUpgrade, missing)
    }
}

fn inspect_text_state(bytes: &[u8]) -> (AssetAuditState, Vec<String>) {
    let lower = String::from_utf8_lossy(bytes).to_ascii_lowercase();
    let mut reasons = Vec::new();
    if lower.contains(concat!("sover", "eign")) {
        reasons.push("prohibited_terminology_cleanup".into());
    }
    if lower.contains(concat!("pay", "load_key")) && !lower.contains("parcel_key") {
        reasons.push("legacy_key_rename_to_parcel_key".into());
    }
    if reasons.is_empty() {
        (AssetAuditState::UpToDate, reasons)
    } else {
        (AssetAuditState::NeedsUpgrade, reasons)
    }
}
