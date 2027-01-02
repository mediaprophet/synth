// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! Fail-closed, non-destructive `.10d` automated realism enrichment pipeline.
//!
//! Upgrades an immutable master `.10d` to Holographic 10D v2 (`HOLO 0x0306` + `MAT5`), fills
//! missing `MAT5` optical parameters non-destructively, bakes tier-appropriate high-resolution
//! (`512` / `1024` / `2048`) procedural `KTX2` SVT mip pyramids alongside `PNG` open masters,
//! binds `>= 1024×1024` alpha-masked venation/normal/ORM+SSS sprig cards onto foliage (`SHD-11`),
//! enforces unit-factor material locks (`SHD-12`), seals `TXVR` (`0x0412`) hints, and emits
//! `MM64`, `realism_rig.q42.yaml` (`yaml-ld-q42/v2`), and `realism_rig.vibe`.

mod sprig_bake;

use self::sprig_bake::{bake_foliage_sprig_material_maps, bake_solid_dag_material_maps};
use crate::auto_realism::biosphere_guilds::{
    apply_biosphere_guild_mat5, resolve_biosphere_guild_strict, BiosphereGuild,
    BiosphereGuildProfile,
};
use crate::auto_realism::ecosystem_emit::{
    encode_dag_recipe_yaml_ld, encode_realism_rig_vibe, encode_realism_rig_yaml_ld,
};
use crate::auto_realism::presets::{
    apply_archetype_mat5_defaults, build_procedural_dag_recipe, canonical_dag_seed,
    infer_archetype, is_bark_rgb, is_green_foliage_rgb, recommend_scene_rig, technique_catalog,
    wave_matter_preset_name, RealismArchetype,
};
use crate::auto_realism::sclerophyll::{
    apply_foliage_cutout_and_sclerophyll_mat5, AustralianSclerophyllProfile,
    FoliageCardCoverageStats,
};
use crate::upgrade_assets::discover::{paths_overlap, sha256_hex};
use asset_production_vibe::asset_upgrader::{upgrade_10d_bytes, Upgrade10dOptions};
use asset_production_vibe::hmc_toc_metadata::seal_10d_txvr_hints;
use asset_production_vibe::svt_dag_cook::SvtPbrChannel;
use asset_production_vibe::svt_dag_recipe::HardwareDensityTier;
use qualia_core_db::bundle::{
    BundleWriter, CommonsMaturityTier, OntologicalEntityRecord, OntologicalIndex, TierChunkEntry,
};
use qualia_core_db::container_10d::{
    compute_whole_file_crc32c, decode_material_section_into, encode_container,
    encode_mat5_matter_emf_sidecar, encode_mat5_section, encoded_len_mat5,
    mat5_matter_emf_encoded_len, material_section_counts, parse_mesh_header, parse_section_table,
    seal_whole_file_crc32c, AlignmentTier, Container10dHeader, Mat5MatterEmfBinding,
    MaterialRecord, OpacityMode, SectionInput, SectionTableError, SectionType, SubmeshRange,
    WaveMatterPreset,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MAX_INPUT_10D_BYTES: u64 = 128 * 1024 * 1024;

/// Configuration for [`enrich_10d_file`].
#[derive(Clone, Debug)]
pub struct AutoRealismOptions {
    pub input_path: PathBuf,
    pub out_dir: PathBuf,
    pub preset: RealismArchetype,
    pub tier: HardwareDensityTier,
    pub entity_uri: Option<String>,
    pub emit_exr_16bit: bool,
    pub emit_open_master_pngs: bool,
    pub out_hmc: Option<PathBuf>,
    pub sclerophyll_guild: Option<String>,
}

/// Structured enrichment receipt emitted by [`enrich_10d_file`].
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AutoRealismReport {
    pub schema: String,
    pub input_sha256_before: String,
    pub input_sha256_after: String,
    pub master_immutable: bool,
    pub enriched_10d_path: PathBuf,
    pub mm64_sidecar_path: Option<PathBuf>,
    pub out_hmc_path: Option<PathBuf>,
    pub realism_rig_path: PathBuf,
    pub realism_rig_vibe_path: PathBuf,
    pub materials_before_dedup: usize,
    pub materials_deduplicated: usize,
    pub materials_processed: usize,
    pub archetypes_applied: Vec<String>,
    pub fields_auto_populated: Vec<String>,
    pub diagnostics: Vec<String>,
    pub cooked_ktx2_files: Vec<PathBuf>,
    pub cooked_png_files: Vec<PathBuf>,
    pub cooked_exr_files: Vec<PathBuf>,
    pub cooked_dag_recipes: Vec<PathBuf>,
    pub biosphere_profile: Option<BiosphereGuildProfile>,
    pub sclerophyll_profile: Option<AustralianSclerophyllProfile>,
    pub foliage_card_stats: Option<FoliageCardCoverageStats>,
    pub techniques_active: usize,
}

#[inline]
fn is_zero_digest(d: &[u8; 32]) -> bool {
    d.iter().all(|&b| b == 0)
}

fn read_validated_input_10d(path: &Path) -> Result<Vec<u8>, String> {
    if path.as_os_str().is_empty() { return Err("input_path must be non-empty".into()); }
    let meta = fs::symlink_metadata(path).map_err(|e| format!("Failed accessing '{}': {e}", path.display()))?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err(format!("input '{}' must be a regular non-symlink file", path.display()));
    }
    if !path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("10d")) {
        return Err(format!("input '{}' must have a .10d extension", path.display()));
    }
    if meta.len() == 0 || meta.len() > MAX_INPUT_10D_BYTES {
        return Err(format!("input '{}' size {} out of bounds (1..={MAX_INPUT_10D_BYTES})", path.display(), meta.len()));
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    fs::File::open(path).map_err(|e| format!("Failed opening '{}': {e}", path.display()))?
        .take(MAX_INPUT_10D_BYTES + 1).read_to_end(&mut bytes)
        .map_err(|e| format!("Failed reading '{}': {e}", path.display()))?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_INPUT_10D_BYTES {
        return Err(format!("input '{}' exceeded size limit while reading", path.display()));
    }
    Ok(bytes)
}

fn ensure_new_file(path: &Path, label: &str) -> Result<(), String> {
    if fs::symlink_metadata(path).is_ok() {
        return Err(format!("Refusing to overwrite existing {label}: '{}'", path.display()));
    }
    Ok(())
}

fn write_create_only(path: &Path, bytes: &[u8]) -> Result<(), String> {
    ensure_new_file(path, "output file")?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating dir '{}': {e}", parent.display()))?;
    }
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)
        .map_err(|e| format!("Refusing to write '{}': {e}", path.display()))?;
    file.write_all(bytes).and_then(|_| file.sync_all())
        .map_err(|e| format!("Failed writing '{}': {e}", path.display()))
}

fn write_cas(path: &Path, bytes: &[u8], seen: &mut BTreeSet<PathBuf>) -> Result<bool, String> {
    if seen.contains(path) { return Ok(false); }
    write_create_only(path, bytes)?;
    seen.insert(path.to_path_buf());
    Ok(true)
}

/// Resident PBR bake resolution and SVT tile size `(base_res, tile_size)` for `tier`:
/// `512×512` (`H0–H2`), `1024×1024` (`H3`), `2048×2048` (`H4–H6`).
pub fn tier_cook_dims(tier: HardwareDensityTier) -> (u32, u32) {
    match tier {
        HardwareDensityTier::H0 | HardwareDensityTier::H1 | HardwareDensityTier::H2 => (512, 256),
        HardwareDensityTier::H3 => (1024, 256),
        HardwareDensityTier::H4 | HardwareDensityTier::H5 | HardwareDensityTier::H6 => (2048, 256),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct MaterialOpticalKey {
    flags_u8: [u8; 4],
    bool_bits: u16,
    scalars_q: [i64; 33],
    tex_digests: [[u8; 32]; 7],
    transforms_q: [([i64; 5], u32); 6],
    samplers: [(u8, u8, u8, u8); 6],
}

#[inline]
fn quant_4096(v: f32) -> i64 {
    if v.is_finite() {
        (v.clamp(-1e6, 1e6) * 4096.0).round() as i64
    } else if v.is_nan() {
        i64::MIN
    } else if v.is_sign_positive() {
        i64::MAX
    } else {
        i64::MIN + 1
    }
}

fn material_optical_key(m: &MaterialRecord) -> MaterialOpticalKey {
    let bool_bits = u16::from(m.double_sided)
        | (u16::from(m.casts_shadow) << 1)
        | (u16::from(m.receives_shadow) << 2)
        | (u16::from(m.pickable) << 3)
        | (u16::from(m.multiply_vertex_color) << 4)
        | (u16::from(m.wind_animated) << 5)
        | (u16::from(m.emf_companion_bound) << 6)
        | (u16::from(m.thin_walled) << 7)
        | (u16::from(m.normal_alpha_height) << 8)
        | (u16::from(m.occlusion_red_height) << 9);
    MaterialOpticalKey {
        flags_u8: [m.shading_model as u8, m.opacity_mode as u8, m.epistemic_class, m.band_validity_mask],
        bool_bits,
        scalars_q: [
            quant_4096(m.base_color[0]), quant_4096(m.base_color[1]), quant_4096(m.base_color[2]), quant_4096(m.base_color[3]),
            quant_4096(m.emissive[0]), quant_4096(m.emissive[1]), quant_4096(m.emissive[2]),
            quant_4096(m.metallic), quant_4096(m.roughness), quant_4096(m.specular),
            quant_4096(m.normal_scale), quant_4096(m.occlusion_strength), quant_4096(m.alpha_cutoff),
            quant_4096(m.clearcoat_weight), quant_4096(m.clearcoat_roughness), quant_4096(m.clearcoat_ior),
            quant_4096(m.subsurface_weight),
            quant_4096(m.subsurface_radius_rgb[0]), quant_4096(m.subsurface_radius_rgb[1]), quant_4096(m.subsurface_radius_rgb[2]),
            quant_4096(m.subsurface_anisotropy),
            quant_4096(m.sheen_color[0]), quant_4096(m.sheen_color[1]), quant_4096(m.sheen_color[2]),
            quant_4096(m.sheen_roughness), quant_4096(m.anisotropy_strength), quant_4096(m.anisotropy_rotation),
            quant_4096(m.transmission_weight), quant_4096(m.ior),
            quant_4096(m.attenuation_color[0]), quant_4096(m.attenuation_color[1]), quant_4096(m.attenuation_color[2]),
            quant_4096(m.attenuation_distance),
        ],
        tex_digests: [
            m.base_color_texture, m.normal_texture, m.metallic_roughness_texture,
            m.occlusion_texture, m.emissive_texture, m.stylized_ramp_texture,
            m.emf_companion_blake3,
        ],
        transforms_q: std::array::from_fn(|i| {
            let t = m.texture_transforms[i];
            ([quant_4096(t.offset[0]), quant_4096(t.offset[1]), quant_4096(t.scale[0]), quant_4096(t.scale[1]), quant_4096(t.rotation)], t.tex_coord)
        }),
        samplers: std::array::from_fn(|i| {
            let s = m.texture_samplers[i];
            (s.wrap_s as u8, s.wrap_t as u8, s.mag_filter as u8, s.min_filter as u8)
        }),
    }
}

/// Merge duplicate `MaterialRecord`s with identical quantized optical parameters (`1/4096` step),
/// remapping `SubmeshRange.material_id` while preserving every `semantic_id`.
pub fn dedup_optical_materials(
    mats: Vec<MaterialRecord>,
    ranges: &mut [SubmeshRange],
) -> (Vec<MaterialRecord>, usize) {
    let before = mats.len();
    let mut by_key: BTreeMap<MaterialOpticalKey, u64> = BTreeMap::new();
    let mut remap: BTreeMap<u64, u64> = BTreeMap::new();
    let mut unique: Vec<MaterialRecord> = Vec::with_capacity(before);
    for mat in mats {
        let key = material_optical_key(&mat);
        if let Some(&canonical_id) = by_key.get(&key) {
            remap.insert(mat.id, canonical_id);
        } else {
            by_key.insert(key, mat.id);
            remap.insert(mat.id, mat.id);
            unique.push(mat);
        }
    }
    for r in ranges.iter_mut() {
        if let Some(&canonical_id) = remap.get(&r.material_id) {
            r.material_id = canonical_id;
        }
    }
    let removed = before.saturating_sub(unique.len());
    (unique, removed)
}

fn extract_mesh_and_materials(container: &[u8]) -> Result<(u32, Vec<MaterialRecord>, Vec<SubmeshRange>, bool, bool), String> {
    let header = Container10dHeader::parse(container).map_err(|e| format!("10d header: {e:?}"))?;
    let descs = parse_section_table(container, &header).map_err(|e| format!("10d table: {e:?}"))?;
    let (mut mesh_index_count, mut mat_slice, mut has_uv0) = (0u32, None, false);
    for desc in descs {
        let s = desc.byte_offset as usize;
        let e = s.checked_add(desc.byte_length as usize).filter(|&end| end <= container.len())
            .ok_or("10d section bounds overflow")?;
        match desc.typ() {
            Some(SectionType::QuantizedMesh) => {
                let (mh, _) = parse_mesh_header(&container[s..e]).map_err(|e| format!("10d mesh: {e:?}"))?;
                mesh_index_count = mh.triangle_count.checked_mul(3).ok_or("10d index overflow")?;
            }
            Some(SectionType::Materials) => mat_slice = Some(&container[s..e]),
            Some(SectionType::TextureCoordinates) => has_uv0 = desc.byte_length > 0,
            _ => {}
        }
    }
    if let Some(mslice) = mat_slice {
        let (mc, rc) = material_section_counts(mslice).map_err(|e| format!("10d material counts: {e:?}"))?;
        let mut mats = vec![MaterialRecord::legacy_default(); mc];
        let mut ranges = vec![SubmeshRange { first_index: 0, index_count: 0, material_id: 0, semantic_id: 0 }; rc];
        let (gm, gr) = decode_material_section_into(mslice, mesh_index_count, &mut mats, &mut ranges)
            .map_err(|e| format!("10d material decode: {e:?}"))?;
        mats.truncate(gm);
        ranges.truncate(gr);
        Ok((mesh_index_count, mats, ranges, true, has_uv0))
    } else {
        let mat = MaterialRecord::legacy_default();
        let ranges = if mesh_index_count >= 3 && mesh_index_count % 3 == 0 {
            vec![SubmeshRange { first_index: 0, index_count: mesh_index_count, material_id: mat.id, semantic_id: 0 }]
        } else {
            Vec::new()
        };
        Ok((mesh_index_count, vec![mat], ranges, false, has_uv0))
    }
}

fn rebuild_10d_with_mat5(
    container: &[u8], mats: &[MaterialRecord], ranges: &[SubmeshRange], mesh_index_count: u32,
) -> Result<Vec<u8>, String> {
    let header = Container10dHeader::parse(container).map_err(|e| format!("10d header: {e:?}"))?;
    let descs = parse_section_table(container, &header).map_err(|e| format!("10d table: {e:?}"))?;
    let mat5_len = encoded_len_mat5(mats.len(), ranges.len()).ok_or("MAT5 size overflow")?;
    let mut mat5_bytes = vec![0u8; mat5_len];
    let written = encode_mat5_section(mats, ranges, mesh_index_count, &mut mat5_bytes)
        .map_err(|e| format!("MAT5 encode: {e:?}"))?;
    mat5_bytes.truncate(written);

    let mut inputs: Vec<SectionInput<'_>> = Vec::with_capacity(descs.len() + 1);
    let mut replaced = false;
    for desc in descs {
        let st = desc.typ().ok_or("10d undefined section type")?;
        let tier = desc.tier().ok_or("10d undefined alignment tier")?;
        if st == SectionType::Materials {
            inputs.push(SectionInput {
                section_type: SectionType::Materials, alignment_tier: AlignmentTier::CacheLine,
                stride: 0, element_count: 0, payload: &mat5_bytes,
            });
            replaced = true;
        } else {
            let s = desc.byte_offset as usize;
            let e = s.checked_add(desc.byte_length as usize).filter(|&end| end <= container.len())
                .ok_or("10d section bounds overflow")?;
            inputs.push(SectionInput {
                section_type: st, alignment_tier: tier,
                stride: desc.stride, element_count: desc.element_count, payload: &container[s..e],
            });
        }
    }
    if !replaced {
        inputs.push(SectionInput {
            section_type: SectionType::Materials, alignment_tier: AlignmentTier::CacheLine,
            stride: 0, element_count: 0, payload: &mat5_bytes,
        });
    }
    let needed = match encode_container(&header, &inputs, &mut []) {
        Err(SectionTableError::OutputBufferTooSmall { needed, .. }) => needed,
        Ok(n) => n,
        Err(e) => return Err(format!("10d size probe: {e:?}")),
    };
    let mut out = vec![0u8; needed];
    let total = encode_container(&header, &inputs, &mut out).map_err(|e| format!("10d encode: {e:?}"))?;
    out.truncate(total);
    seal_whole_file_crc32c(&mut out);
    Ok(out)
}

fn enforce_shd11_foliage_card_flags(idx: usize, mat: &mut MaterialRecord, out: &mut Vec<String>) {
    if mat.opacity_mode != OpacityMode::Mask {
        mat.opacity_mode = OpacityMode::Mask;
        out.push(format!("mat[{idx}].opacity_mode"));
    }
    if (mat.alpha_cutoff - 0.5).abs() <= 1e-6 || mat.alpha_cutoff <= 0.0 || mat.alpha_cutoff >= 1.0 {
        mat.alpha_cutoff = 0.42;
        out.push(format!("mat[{idx}].alpha_cutoff"));
    }
    if !mat.double_sided {
        mat.double_sided = true;
        out.push(format!("mat[{idx}].double_sided"));
    }
    if !mat.wind_animated {
        mat.wind_animated = true;
        out.push(format!("mat[{idx}].wind_animated"));
    }
    if !mat.thin_walled {
        mat.thin_walled = true;
        out.push(format!("mat[{idx}].thin_walled"));
    }
}

fn enforce_shd12_unit_factor_lock(
    idx: usize,
    mat: &mut MaterialRecord,
    baked_orm: bool,
    has_uv0: bool,
    out: &mut Vec<String>,
    diagnostics: &mut Vec<String>,
) {
    if !has_uv0 {
        diagnostics.push(format!("mat[{idx}].shd12_skipped_missing_uv0"));
        return;
    }
    if !is_zero_digest(&mat.base_color_texture) && mat.base_color != [1.0, 1.0, 1.0, 1.0] {
        mat.base_color = [1.0, 1.0, 1.0, 1.0];
        out.push(format!("mat[{idx}].base_color_unit_factor_lock"));
    }
    if !is_zero_digest(&mat.metallic_roughness_texture) && (mat.roughness - 1.0).abs() > 1e-6 {
        mat.roughness = 1.0;
        out.push(format!("mat[{idx}].roughness_unit_factor_lock"));
    }
    if baked_orm && !is_zero_digest(&mat.metallic_roughness_texture)
        && mat.metallic > 0.0 && (mat.metallic - 1.0).abs() > 1e-6
    {
        mat.metallic = 1.0;
        out.push(format!("mat[{idx}].metallic_unit_factor_lock"));
    }
}

fn sanitize_did_segment(raw: &str) -> String {
    let s: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c.to_ascii_lowercase() } else { '-' })
        .collect();
    let trimmed = s.trim_matches('-');
    if trimmed.is_empty() { "asset".to_string() } else { trimmed.to_string() }
}

fn build_enriched_hmc(
    stem: &str,
    canonical_uri: &str,
    primary_archetype: RealismArchetype,
    final_10d: &[u8],
    mm64_bytes: &[u8],
    svt_ktx2_blobs: &BTreeMap<String, Vec<u8>>,
    preserved_emf: Option<(&str, &[u8])>,
) -> Result<Vec<u8>, String> {
    let mut writer = BundleWriter::new().with_page_align_4096(true);
    let ten_d_key = format!("outputs/{stem}.enriched.10d");
    let mm64_key = format!("outputs/{stem}.mm64");
    writer
        .add_file(&ten_d_key, "10d", final_10d.to_vec(), None)
        .map_err(|e| format!("HMC add .10d: {e}"))?;
    writer
        .add_file(&mm64_key, "application/octet-stream", mm64_bytes.to_vec(), None)
        .map_err(|e| format!("HMC add .mm64: {e}"))?;
    for (ktx_key, ktx_bytes) in svt_ktx2_blobs {
        let entry_key = if ktx_key.starts_with("textures/") {
            ktx_key.clone()
        } else {
            format!("textures/svt/{ktx_key}.ktx2")
        };
        writer
            .add_file(entry_key, "image/ktx2", ktx_bytes.clone(), None)
            .map_err(|e| format!("HMC add ktx2 {ktx_key}: {e}"))?;
    }
    if let Some((emf_key, emf_bytes)) = preserved_emf {
        writer
            .add_file(emf_key, "emf", emf_bytes.to_vec(), None)
            .map_err(|e| format!("HMC add emf {emf_key}: {e}"))?;
    }

    // Embed compact ShEx/SHACL conformance entries: manifest.q42.yaml, ontology/provenance.q42,
    // and a domain-authentic matter/{stem}.m64 (never invoking DEM-requiring terrain emitters).
    let manifest_yaml = format!(
        "schema: yaml-ld-q42/v2\n\"@id\": {canonical_uri}\nslug: {stem}\nentity_uri: {canonical_uri}\nlicense_policy: PC-PAYDOWN-1.0\nmaturity_tier: M1\ndct:license: CC-BY-NC-ND-4.0\nmulti_scale_layers:\n  - L0Continuum\n  - L1RigidArticulatedPgaXpbd\n  - L2SoftBodyFluid\n  - L3MolecularChemical\n  - L4CellularBiological\n  - L5EcologicalGeomorphic\n  - L6QuantumPhysics\n"
    );
    writer
        .add_file("manifest.q42.yaml", "manifest", manifest_yaml.into_bytes(), None)
        .map_err(|e| format!("HMC add manifest.q42.yaml: {e}"))?;

    let q42_bytes = {
        use qualia_core_db::q42::q42_volume::write_sorted_quins_volume;
        use qualia_core_db::NQuin;
        let h64 = |tag: &str| -> u64 {
            let d = Sha256::digest(tag.as_bytes());
            u64::from_le_bytes([d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]])
        };
        let (s, p, o, c, m) = (
            h64(canonical_uri),
            h64("http://www.w3.org/ns/prov#wasGeneratedBy"),
            h64("urn:synth:auto-realism:v1"),
            h64(&format!("{canonical_uri}#provenance")),
            1u64,
        );
        let q = NQuin {
            subject: s,
            predicate: p,
            object: o,
            context: c,
            metadata: m,
            parity: NQuin::calculate_parity(s, p, o, c, m),
        };
        let tmp_q42 = std::env::temp_dir().join(format!(
            "synth_ar_prov_{}_{}.q42",
            std::process::id(),
            sanitize_did_segment(stem)
        ));
        let res = write_sorted_quins_volume(&tmp_q42, &[q])
            .and_then(|_| std::fs::read(&tmp_q42));
        let _ = std::fs::remove_file(&tmp_q42);
        res.map_err(|e| format!("HMC build ontology/provenance.q42: {e}"))?
    };
    writer
        .add_file("ontology/provenance.q42", "q42", q42_bytes, None)
        .map_err(|e| format!("HMC add ontology/provenance.q42: {e}"))?;

    let m64_domain = {
        use asset_production_vibe::m64_domain_emitters::M64EntityDomain;
        match primary_archetype {
            RealismArchetype::FoliageBotanical | RealismArchetype::BarkTimber => M64EntityDomain::Flora,
            _ => M64EntityDomain::MadeWorldShell,
        }
    };
    let m64_org = match m64_domain {
        asset_production_vibe::m64_domain_emitters::M64EntityDomain::Flora => "intenteco",
        _ => "qualia-poiesis",
    };
    let (aabb_min, aabb_max) = qualia_core_db::render::compile_10d::decode_10d_mesh(final_10d)
        .map(|m| (m.min, m.max))
        .unwrap_or(([-0.5, 0.0, -0.5], [0.5, 1.0, 0.5]));
    let m64_bytes = asset_production_vibe::m64_domain_emitters::regenerate_domain_m64_bytes(
        m64_domain,
        stem,
        Some(m64_org),
        aabb_min,
        aabb_max,
    )
    .map_err(|e| format!("HMC build matter/{stem}.m64: {e}"))?;
    writer
        .add_file(format!("matter/{stem}.m64"), "m64", m64_bytes, None)
        .map_err(|e| format!("HMC add matter/{stem}.m64: {e}"))?;
    let planned = writer.planned_entries().map_err(|e| format!("HMC planned entries: {e}"))?;
    let mut index = OntologicalIndex::new(
        format!("did:q42:synth:auto-realism:{}", sanitize_did_segment(stem)),
        CommonsMaturityTier::M0AgentSeededProvisionalSketch,
    );
    index.attested_solely_by_probabilistic_agent = true;
    index.entities.push(OntologicalEntityRecord {
        uri: canonical_uri.to_string(),
        kind: "STEM-E".into(),
        scale_min_m: 0.01,
        scale_max_m: 100.0,
        cohort_ids: Vec::new(),
    });
    for entry in &planned {
        if entry.key == ten_d_key {
            index.tier_chunk_table.push(TierChunkEntry {
                uri: canonical_uri.to_string(),
                tier: 0,
                entry_key: entry.key.clone(),
                byte_offset: entry.offset,
                byte_length: entry.length,
                sha256_hex: sha256_hex(final_10d),
            });
        } else if let Some(hex_key) = entry
            .key
            .strip_prefix("textures/svt/")
            .and_then(|s| s.strip_suffix(".ktx2"))
        {
            if let Some(bytes) = svt_ktx2_blobs.get(hex_key).or_else(|| svt_ktx2_blobs.get(&entry.key)) {
                let tex_uri = format!("{canonical_uri}#svt:{hex_key}");
                index.entities.push(OntologicalEntityRecord {
                    uri: tex_uri.clone(),
                    kind: "STEM-E".into(),
                    scale_min_m: 0.001,
                    scale_max_m: 100.0,
                    cohort_ids: Vec::new(),
                });
                index.tier_chunk_table.push(TierChunkEntry {
                    uri: tex_uri,
                    tier: 0,
                    entry_key: entry.key.clone(),
                    byte_offset: entry.offset,
                    byte_length: entry.length,
                    sha256_hex: sha256_hex(bytes),
                });
            }
        } else if entry.key.starts_with("textures/ktx2/") && entry.key.ends_with(".ktx2") {
            if let Some(bytes) = svt_ktx2_blobs.get(&entry.key) {
                let slot_hex = entry
                    .key
                    .strip_prefix("textures/ktx2/")
                    .and_then(|s| s.split('/').next())
                    .unwrap_or("ktx2");
                let tex_uri = format!("{canonical_uri}#ktx2:{slot_hex}");
                index.entities.push(OntologicalEntityRecord {
                    uri: tex_uri.clone(),
                    kind: "STEM-E".into(),
                    scale_min_m: 0.001,
                    scale_max_m: 100.0,
                    cohort_ids: Vec::new(),
                });
                index.tier_chunk_table.push(TierChunkEntry {
                    uri: tex_uri,
                    tier: 0,
                    entry_key: entry.key.clone(),
                    byte_offset: entry.offset,
                    byte_length: entry.length,
                    sha256_hex: sha256_hex(bytes),
                });
            }
        }
    }
    writer
        .add_ontological_index(&index)
        .map_err(|e| format!("HMC add OntologicalIndex: {e}"))?;
    writer.build().map_err(|e| format!("HMC build: {e}"))
}

/// Non-destructively enrich a master `.10d` into a distinct `out_dir` across all 36 techniques and 11 biosphere guilds.
pub fn enrich_10d_file(opts: &AutoRealismOptions) -> Result<AutoRealismReport, String> {
    if opts.out_dir.as_os_str().is_empty() { return Err("out_dir must be non-empty".into()); }
    if paths_overlap(&opts.input_path, &opts.out_dir) {
        return Err(format!(
            "Refusing overlapping paths: out_dir ('{}') must not equal, sit inside, or enclose input_path ('{}')",
            opts.out_dir.display(), opts.input_path.display()
        ));
    }
    if let Ok(meta) = fs::symlink_metadata(&opts.out_dir) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(format!("out_dir '{}' must be a regular directory", opts.out_dir.display()));
        }
    }
    if let Some(ref uri) = opts.entity_uri {
        if uri.trim().is_empty() || uri.chars().any(char::is_control) {
            return Err("entity_uri must be a clean non-empty IRI".into());
        }
    }
    let input_bytes = read_validated_input_10d(&opts.input_path)?;
    let input_sha256_before = sha256_hex(&input_bytes);
    let stem = opts.input_path.file_stem().and_then(|s| s.to_str()).filter(|s| !s.is_empty()).unwrap_or("asset");
    let canonical_uri = opts.entity_uri.clone().unwrap_or_else(|| format!("urn:sha256:{input_sha256_before}"));
    let infer_hint = opts.entity_uri.as_deref().map_or_else(|| stem.to_string(), |u| format!("{u} {stem}"));
    let biosphere_profile = resolve_biosphere_guild_strict(&infer_hint, opts.sclerophyll_guild.as_deref())?;
    let sclerophyll_profile = biosphere_profile.as_ref().and_then(|b| b.sclerophyll_profile.clone());
    let mut foliage_card_stats = None;

    let enriched_10d_path = opts.out_dir.join(format!("{stem}.enriched.10d"));
    let mm64_path = opts.out_dir.join(format!("{stem}.mm64"));
    let rig_path = opts.out_dir.join("realism_rig.q42.yaml");
    let rig_vibe_path = opts.out_dir.join("realism_rig.vibe");
    ensure_new_file(&enriched_10d_path, "enriched .10d")?;
    ensure_new_file(&mm64_path, "MM64 sidecar")?;
    ensure_new_file(&rig_path, "realism_rig.q42.yaml")?;
    ensure_new_file(&rig_vibe_path, "realism_rig.vibe")?;
    if let Some(ref hmc_path) = opts.out_hmc {
        if paths_overlap(&opts.input_path, hmc_path) {
            return Err(format!(
                "Refusing overlapping out_hmc path '{}' with input_path '{}'",
                hmc_path.display(), opts.input_path.display()
            ));
        }
        ensure_new_file(hmc_path, "out_hmc bundle")?;
    }

    let upgraded = upgrade_10d_bytes(&input_bytes, &Upgrade10dOptions {
        entity_uri: canonical_uri.clone(), seal_txvr_hints: true, ..Upgrade10dOptions::default()
    }).map_err(|e| format!("Holographic 10D v2 upgrade failed: {e}"))?;
    let (mesh_index_count, raw_mats, mut ranges, had_materials, has_uv0) =
        extract_mesh_and_materials(&upgraded.bytes)?;
    let materials_before_dedup = raw_mats.len();
    let (mut mats, materials_deduplicated) = dedup_optical_materials(raw_mats, &mut ranges);
    let is_multi_material = mats.len() > 1;

    let (base_res, tile_size) = tier_cook_dims(opts.tier);
    let (target_res, tier_profile) = (opts.tier.target_resolution(), opts.tier.tier_profile());
    let mut max_cooked_res = base_res;
    let (mut archetypes_applied, mut fields_auto_populated, mut diagnostics) =
        (Vec::with_capacity(mats.len()), Vec::new(), Vec::new());
    let (mut cooked_ktx2_files, mut cooked_png_files, mut cooked_exr_files, mut cooked_dag_recipes) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut mm64_bindings, mut written_cas) = (Vec::with_capacity(mats.len()), BTreeSet::new());
    let mut svt_ktx2_blobs: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut primary_archetype = RealismArchetype::ManufacturedPainted;

    for (idx, mat) in mats.iter_mut().enumerate() {
        let arch = infer_archetype(opts.preset, &infer_hint, mat);
        if idx == 0 { primary_archetype = arch; }
        archetypes_applied.push(arch.as_str().to_string());
        let is_legacy_white = mat.base_color.iter().take(3).all(|&c| (c - 1.0).abs() < 1e-4);
        let suppress_tree_stem_cutout = mat.opacity_mode == OpacityMode::Opaque
            && (is_bark_rgb(mat)
                || (is_multi_material && !is_legacy_white && !is_green_foliage_rgb(mat)));
        let is_foliar = !suppress_tree_stem_cutout
            && (arch == RealismArchetype::FoliageBotanical
                || mat.wind_animated
                || mat.opacity_mode == OpacityMode::Mask);
        let mut solid_stem_override = false;
        let apply_generic_mat5 = if let Some(ref bp) = biosphere_profile {
            if bp.guild == BiosphereGuild::AustralianSclerophyll {
                for field in apply_foliage_cutout_and_sclerophyll_mat5(bp.sclerophyll_profile.as_ref(), is_foliar, mat) {
                    fields_auto_populated.push(format!("mat[{idx}].{field}"));
                }
                true
            } else if bp.use_alpha_cutout && !is_foliar {
                solid_stem_override = true;
                true
            } else {
                for field in apply_biosphere_guild_mat5(bp, mat) {
                    fields_auto_populated.push(format!("mat[{idx}].{field}"));
                }
                false
            }
        } else {
            if is_foliar {
                for field in apply_foliage_cutout_and_sclerophyll_mat5(None, true, mat) {
                    fields_auto_populated.push(format!("mat[{idx}].{field}"));
                }
            }
            true
        };
        if apply_generic_mat5 {
            for field in apply_archetype_mat5_defaults(arch, mat) {
                fields_auto_populated.push(format!("mat[{idx}].{field}"));
            }
        }

        let guild_allows_cutout = biosphere_profile.as_ref().is_none_or(|bp| bp.use_alpha_cutout);
        let is_alpha_foliage_card = mat.opacity_mode == OpacityMode::Mask
            || (is_foliar && guild_allows_cutout && arch != RealismArchetype::BarkTimber);
        if is_alpha_foliage_card {
            enforce_shd11_foliage_card_flags(idx, mat, &mut fields_auto_populated);
        }

        let (need_base, need_normal, need_orm) = (
            is_zero_digest(&mat.base_color_texture),
            is_zero_digest(&mat.normal_texture),
            is_zero_digest(&mat.metallic_roughness_texture),
        );
        if need_base || need_normal || need_orm {
            let dag_seed = canonical_dag_seed(arch, mat);
            let recipe = build_procedural_dag_recipe(arch, mat, dag_seed)?;
            let recipe_bytes = recipe.to_canonical_json_bytes()?;
            let recipe_sha = sha256_hex(&recipe_bytes);
            let dag_yaml = encode_dag_recipe_yaml_ld(&recipe_bytes, &recipe_sha)?;
            let dag_path = opts.out_dir.join("materials").join("dag").join(format!("{recipe_sha}.q42.yaml"));
            if write_cas(&dag_path, &dag_yaml, &mut written_cas)? { cooked_dag_recipes.push(dag_path); }

            let baked = if is_alpha_foliage_card {
                bake_foliage_sprig_material_maps(
                    mat, biosphere_profile.as_ref(), base_res, target_res,
                    tile_size, tier_profile, &recipe_sha, dag_seed,
                    opts.emit_open_master_pngs, opts.emit_exr_16bit,
                )?
            } else {
                bake_solid_dag_material_maps(
                    &recipe, &recipe_sha, base_res, target_res,
                    tile_size, tier_profile, opts.emit_open_master_pngs, opts.emit_exr_16bit,
                )?
            };
            max_cooked_res = max_cooked_res.max(baked.resolution);
            if foliage_card_stats.is_none() {
                foliage_card_stats = baked.foliage_stats;
            }

            for (ch, bind_slot, field_name, pair) in [
                (SvtPbrChannel::Albedo, need_base, "base_color_texture", &baked.albedo),
                (SvtPbrChannel::NormalHeight, need_normal, "normal_texture", &baked.normal),
                (SvtPbrChannel::Orm, need_orm, "metallic_roughness_texture", &baked.orm),
            ] {
                let digest: [u8; 32] = Sha256::digest(&pair.ktx2_bytes).into();
                let mut ktx_hex = String::with_capacity(64);
                for b in &digest {
                    use std::fmt::Write;
                    let _ = write!(&mut ktx_hex, "{b:02x}");
                }
                let ktx_path = opts.out_dir.join("textures").join("svt").join(format!("{ktx_hex}.ktx2"));
                if write_cas(&ktx_path, &pair.ktx2_bytes, &mut written_cas)? {
                    cooked_ktx2_files.push(ktx_path);
                    if opts.out_hmc.is_some() {
                        svt_ktx2_blobs.entry(ktx_hex.clone()).or_insert_with(|| pair.ktx2_bytes.clone());
                    }
                }
                if opts.emit_open_master_pngs {
                    if let Some(ref png_bytes) = pair.png_bytes {
                        let png_path = opts.out_dir.join("textures").join("png").join(format!("{}.png", sha256_hex(png_bytes)));
                        if write_cas(&png_path, png_bytes, &mut written_cas)? { cooked_png_files.push(png_path); }
                    }
                }
                if bind_slot {
                    match ch {
                        SvtPbrChannel::Albedo => mat.base_color_texture = digest,
                        SvtPbrChannel::NormalHeight => mat.normal_texture = digest,
                        SvtPbrChannel::Orm => {
                            mat.metallic_roughness_texture = digest;
                            if is_zero_digest(&mat.occlusion_texture) && !mat.occlusion_red_height {
                                mat.occlusion_texture = digest;
                            }
                        }
                    }
                    fields_auto_populated.push(format!("mat[{idx}].{field_name}"));
                }
            }
            if let Some(exr) = baked.exr_16bit {
                let exr_path = opts.out_dir.join("textures").join("exr").join(format!("{}.exr", sha256_hex(&exr)));
                if write_cas(&exr_path, &exr, &mut written_cas)? { cooked_exr_files.push(exr_path); }
            }
        }

        enforce_shd12_unit_factor_lock(idx, mat, need_orm, has_uv0, &mut fields_auto_populated, &mut diagnostics);

        if mat.height_scale > 0.0 && !is_zero_digest(&mat.normal_texture) && !mat.occlusion_red_height && !mat.normal_alpha_height {
            mat.normal_alpha_height = true;
            fields_auto_populated.push(format!("mat[{idx}].normal_alpha_height"));
        }
        let pname = if solid_stem_override {
            wave_matter_preset_name(arch)
        } else {
            biosphere_profile
                .as_ref()
                .map_or_else(|| wave_matter_preset_name(arch), |bp| bp.mm64_preset)
        };
        let preset = WaveMatterPreset::by_name(pname).ok_or_else(|| format!("Unknown WaveMatterPreset '{pname}'"))?;
        mm64_bindings.push(Mat5MatterEmfBinding::from_preset(mat.id, &preset));
    }

    let mut final_10d = if had_materials || (!ranges.is_empty() && mesh_index_count > 0) {
        rebuild_10d_with_mat5(&upgraded.bytes, &mats, &ranges, mesh_index_count)?
    } else {
        upgraded.bytes
    };
    match seal_10d_txvr_hints(&final_10d, max_cooked_res.min(u16::MAX as u32) as u16) {
        Ok((sealed, count)) => { if count > 0 { final_10d = sealed; } }
        Err(e) => return Err(format!("Failed sealing TXVR (0x0412) hints on enriched .10d: {e}")),
    }
    let final_hdr = Container10dHeader::parse(&final_10d).map_err(|e| format!("post-enrichment header: {e:?}"))?;
    if compute_whole_file_crc32c(&final_10d) != final_hdr.header_crc32c {
        return Err("post-enrichment 10d whole-file CRC-32C mismatch".into());
    }
    write_create_only(&enriched_10d_path, &final_10d)?;

    let mm64_len = mat5_matter_emf_encoded_len(mm64_bindings.len()).ok_or("MM64 size overflow")?;
    let mut mm64_bytes = vec![0u8; mm64_len];
    let mm64_written = encode_mat5_matter_emf_sidecar(&mm64_bindings, &mut mm64_bytes)
        .map_err(|e| format!("MM64 encode: {e:?}"))?;
    mm64_bytes.truncate(mm64_written);
    write_create_only(&mm64_path, &mm64_bytes)?;

    let out_hmc_path = if let Some(ref hmc_path) = opts.out_hmc {
        let mut preserved_emf: Option<(String, Vec<u8>)> = None;
        let mut wanted_hexes: BTreeSet<String> = BTreeSet::new();
        for mat in &mats {
            for d in [
                mat.base_color_texture,
                mat.normal_texture,
                mat.metallic_roughness_texture,
                mat.occlusion_texture,
                mat.emissive_texture,
            ] {
                if !is_zero_digest(&d) {
                    let mut h = String::with_capacity(64);
                    for b in d {
                        use std::fmt::Write;
                        let _ = write!(&mut h, "{b:02x}");
                    }
                    let already_present = svt_ktx2_blobs.contains_key(&h)
                        || svt_ktx2_blobs.keys().any(|k| k.contains(&h));
                    if !already_present {
                        wanted_hexes.insert(h);
                    }
                }
            }
        }
        if let Some(in_dir) = opts.input_path.parent().filter(|p| !p.as_os_str().is_empty()) {
            // Check sibling unpacked textures first.
            let mut still_missing = Vec::new();
            for h in &wanted_hexes {
                let candidates = [
                    in_dir.join("textures").join("svt").join(format!("{h}.ktx2")),
                    in_dir.join("textures").join("ktx2").join(h).join("zstd.ktx2"),
                    in_dir.join("textures").join("ktx2").join(h).join("rgba8.ktx2"),
                ];
                let mut found = false;
                for c in &candidates {
                    if let Ok(bytes) = fs::read(c) {
                        svt_ktx2_blobs.entry(h.clone()).or_insert(bytes);
                        found = true;
                        break;
                    }
                }
                if !found {
                    still_missing.push(h.clone());
                }
            }
            // Fall back to sibling .hmc (stripping -pbr / .enriched suffix) for missing KTX2s and embedded .emf.
            let base_stem = stem
                .strip_suffix(".enriched")
                .or_else(|| stem.strip_suffix("-pbr"))
                .unwrap_or(stem);
            let sibling_hmc = in_dir.join(format!("{base_stem}.hmc"));
            if (!still_missing.is_empty() || preserved_emf.is_none()) && sibling_hmc.is_file() {
                if let Ok(hmc_raw) = fs::read(&sibling_hmc) {
                    use qualia_core_db::bundle::{BundleReadLimits, BundleReader};
                    if let Ok(reader) = BundleReader::parse_with_limits(&hmc_raw, BundleReadLimits::default()) {
                        for entry in reader.entries() {
                            let lower = entry.key.to_ascii_lowercase();
                            if preserved_emf.is_none() && (lower.ends_with(".emf") || entry.kind == "emf") {
                                if let Some(b) = reader.get(&entry.key) {
                                    preserved_emf = Some((entry.key.clone(), b.to_vec()));
                                }
                            }
                            if !still_missing.is_empty() && (lower.ends_with(".ktx2") || entry.kind == "image/ktx2") {
                                if let Some(b) = reader.get(&entry.key) {
                                    let b_sha = sha256_hex(b);
                                    if still_missing.iter().any(|h| entry.key.contains(h) || b_sha == *h) {
                                        let key = if entry.key.starts_with("textures/") {
                                            entry.key.clone()
                                        } else {
                                            b_sha.clone()
                                        };
                                        svt_ktx2_blobs.entry(key).or_insert_with(|| b.to_vec());
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        let hmc_bytes = build_enriched_hmc(
            stem,
            &canonical_uri,
            primary_archetype,
            &final_10d,
            &mm64_bytes,
            &svt_ktx2_blobs,
            preserved_emf.as_ref().map(|(k, v)| (k.as_str(), v.as_slice())),
        )?;
        write_create_only(hmc_path, &hmc_bytes)?;
        Some(hmc_path.clone())
    } else {
        None
    };

    let rig = recommend_scene_rig(primary_archetype, opts.tier);
    write_create_only(&rig_path, &encode_realism_rig_yaml_ld(&canonical_uri, &rig)?)?;
    write_create_only(&rig_vibe_path, &encode_realism_rig_vibe(&rig))?;

    let input_sha256_after = {
        use std::io::{BufReader, Read};
        let f = fs::File::open(&opts.input_path).map_err(|e| format!("re-open input: {e}"))?;
        let mut r = BufReader::with_capacity(64 * 1024, f);
        let mut hasher = Sha256::new();
        let mut chunk = [0u8; 64 * 1024];
        loop {
            let n = r.read(&mut chunk).map_err(|e| format!("re-read input: {e}"))?;
            if n == 0 {
                break;
            }
            hasher.update(&chunk[..n]);
        }
        let d = hasher.finalize();
        let mut s = String::with_capacity(64);
        for b in d {
            use std::fmt::Write;
            let _ = write!(&mut s, "{b:02x}");
        }
        s
    };
    let master_immutable = input_sha256_after == input_sha256_before;
    if !master_immutable { return Err("Source master .10d SHA-256 changed during enrichment".into()); }

    Ok(AutoRealismReport {
        schema: "qualia.synth.auto-realism.report/v1".into(),
        input_sha256_before, input_sha256_after, master_immutable,
        enriched_10d_path, mm64_sidecar_path: Some(mm64_path), out_hmc_path,
        realism_rig_path: rig_path, realism_rig_vibe_path: rig_vibe_path,
        materials_before_dedup, materials_deduplicated,
        materials_processed: mats.len(), archetypes_applied, fields_auto_populated, diagnostics,
        cooked_ktx2_files, cooked_png_files, cooked_exr_files, cooked_dag_recipes,
        biosphere_profile, sclerophyll_profile, foliage_card_stats,
        techniques_active: {
            static COUNT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
            *COUNT.get_or_init(|| technique_catalog().len())
        },
    })
}
