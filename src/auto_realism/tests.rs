// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

use super::biosphere_guilds::{
    apply_biosphere_guild_mat5, resolve_biosphere_guild_strict, BiosphereGuild,
};
use super::enrich::{dedup_optical_materials, enrich_10d_file, AutoRealismOptions};
use super::presets::{
    apply_archetype_mat5_defaults, build_procedural_dag_recipe, canonical_dag_seed,
    infer_archetype, is_bark_rgb, is_green_foliage_rgb, recommend_scene_rig, technique_catalog,
    wave_matter_preset_name, RealismArchetype,
};
use super::sclerophyll::{
    apply_foliage_cutout_and_sclerophyll_mat5, compute_spherical_blended_cluster_normals,
    foliage_card_coverage_stats, rasterize_falcate_sprig_alpha_rgba8, resolve_sclerophyll_profile,
    resolve_sclerophyll_profile_strict, FoliageLeafHabit, SclerophyllBarkGuild,
};
use super::{auto_realism_tool, dispatch_auto_realism_mcp, run_auto_realism_cli};
use crate::upgrade_assets::discover::sha256_hex;
use asset_production_vibe::svt_dag_recipe::HardwareDensityTier;
use qualia_core_db::container_10d::{
    compute_whole_file_crc32c, decode_manifold_identity_v2, decode_mat5_matter_emf_sidecar_into,
    decode_material_section_into, parse_section_table, Container10dHeader, Mat5MatterEmfBinding,
    MaterialRecord, OpacityMode, SectionType, SubmeshRange, TypedFieldRecord, WaveMatterPreset,
    FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE, MAGIC_MAT5, MAGIC_MM64, MANIFOLD_IDENTITY_V2_MAX_FIELDS,
};
use qualia_core_db::render::assets::Mesh;
use qualia_core_db::render::compile_10d::compile_mesh_to_10d;
use serde_json::json;
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_SEQ: AtomicU64 = AtomicU64::new(1);

fn make_temp_dir(label: &str) -> PathBuf {
    let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "synth-auto-realism-{label}-{}-{seq}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

fn minimal_10d_bytes() -> Vec<u8> {
    let mesh = Mesh {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        triangles: vec![[0, 1, 2]],
        min: [0.0, 0.0, 0.0],
        max: [1.0, 1.0, 0.0],
    };
    compile_mesh_to_10d(&mesh).expect("compile minimal valid .10d")
}

#[test]
fn technique_catalog_lists_36_unique_techniques_with_agx_and_harding() {
    let cat = technique_catalog();
    assert_eq!(cat.len(), 36);

    let ids: BTreeSet<u8> = cat.iter().map(|t| t.id).collect();
    let slugs: BTreeSet<&str> = cat.iter().map(|t| t.slug).collect();
    let classics: BTreeSet<u8> = cat.iter().filter_map(|t| t.classic_term_12).collect();
    assert_eq!(ids.len(), 36);
    assert_eq!(slugs.len(), 36);
    assert_eq!(classics.len(), 12);
    assert!((1..=12).all(|n| classics.contains(&n)));

    let agx = cat.iter().find(|t| t.slug == "agx_tone_mapping").expect("AgX entry");
    assert!(agx.name.contains("AgX"));
    assert!(agx.summary.contains("ACES"));
    assert!(agx.summary.contains("Rec.2020"));

    let harding = cat.iter().find(|t| t.slug == "blue_noise_harding_guard").expect("Harding entry");
    assert!(harding.summary.contains("< 3.0 Hz"));
    assert!(harding.summary.contains("ITU-R BT.1702"));

    for &arch in RealismArchetype::ALL_NON_AUTO {
        let name = wave_matter_preset_name(arch);
        assert!(WaveMatterPreset::by_name(name).is_some(), "missing WaveMatterPreset '{name}'");
        let parsed = RealismArchetype::parse_preset(arch.as_str()).expect("roundtrip preset");
        assert_eq!(parsed, arch);
    }
}

#[test]
fn infer_archetype_classifies_tokens_and_material_properties() {
    let def = MaterialRecord::legacy_default();
    assert_eq!(infer_archetype(RealismArchetype::Auto, "urn:flora:eucalypt-leaf", &def), RealismArchetype::FoliageBotanical);
    assert_eq!(infer_archetype(RealismArchetype::Auto, "urn:flora:eucalypt-bark", &def), RealismArchetype::BarkTimber);
    assert_eq!(infer_archetype(RealismArchetype::Auto, "cotter-granite-cliff", &def), RealismArchetype::RockTerrain);
    assert_eq!(infer_archetype(RealismArchetype::Auto, "cotter-river-water", &def), RealismArchetype::WaterRiparian);
    assert_eq!(infer_archetype(RealismArchetype::Auto, "human-dermis-cheek", &def), RealismArchetype::SkinOrganic);
    assert_eq!(infer_archetype(RealismArchetype::Auto, "optics-crystal-lens", &def), RealismArchetype::GlassDielectric);
    assert_eq!(infer_archetype(RealismArchetype::Auto, "jewel-beetle-chitin", &def), RealismArchetype::IridescentChitinPlumage);
    assert_eq!(infer_archetype(RealismArchetype::Auto, "brushed-aluminum-trim", &def), RealismArchetype::BrushedMetal);
    assert_eq!(infer_archetype(RealismArchetype::Auto, "sedan-enamel-panel", &def), RealismArchetype::ManufacturedPainted);
    assert_eq!(infer_archetype(RealismArchetype::Auto, "civic-hall-plaster", &def), RealismArchetype::ArchitecturalInterior);
    assert_eq!(infer_archetype(RealismArchetype::Auto, "street-lantern-glow", &def), RealismArchetype::NightEmissive);

    // Ensure substring false positives in ontology paths do not misfire.
    assert_eq!(infer_archetype(RealismArchetype::Auto, "https://ns.civics.au/ontology/panel", &def), RealismArchetype::ManufacturedPainted);

    let mut metal_mat = def;
    metal_mat.metallic = 0.9;
    assert_eq!(infer_archetype(RealismArchetype::Auto, "part-001", &metal_mat), RealismArchetype::BrushedMetal);

    let mut glass_mat = def;
    glass_mat.transmission_weight = 0.8;
    assert_eq!(infer_archetype(RealismArchetype::Auto, "part-002", &glass_mat), RealismArchetype::GlassDielectric);

    let mut green_mat = def;
    green_mat.base_color = [0.1, 0.5, 0.1, 1.0];
    assert_eq!(infer_archetype(RealismArchetype::Auto, "part-003", &green_mat), RealismArchetype::FoliageBotanical);

    assert_eq!(
        infer_archetype(RealismArchetype::RockTerrain, "urn:flora:leaf", &green_mat),
        RealismArchetype::RockTerrain
    );
}

#[test]
fn apply_archetype_mat5_defaults_preserves_author_overrides() {
    let mut mat = MaterialRecord::legacy_default();
    mat.subsurface_weight = 0.12;
    mat.ior = 1.61;
    mat.detail_scale_m = 0.77;

    let filled = apply_archetype_mat5_defaults(RealismArchetype::FoliageBotanical, &mut mat);
    assert!((mat.subsurface_weight - 0.12).abs() < 1e-6);
    assert!((mat.ior - 1.61).abs() < 1e-6);
    assert!((mat.detail_scale_m - 0.77).abs() < 1e-6);
    assert!(!filled.iter().any(|f| f == "subsurface_weight"));
    assert!(!filled.iter().any(|f| f == "ior"));
    assert!(!filled.iter().any(|f| f == "detail_scale_m"));

    assert!(filled.iter().any(|f| f == "subsurface_anisotropy"));
    assert!(filled.iter().any(|f| f == "sheen_color"));
    assert!(mat.subsurface_anisotropy > 0.0);

    let recipe = build_procedural_dag_recipe(RealismArchetype::BarkTimber, &mat, 42).expect("valid DAG");
    assert!(recipe.validate().is_ok());
    let rig = recommend_scene_rig(RealismArchetype::WaterRiparian, HardwareDensityTier::H3);
    assert_eq!(rig.techniques_active, 36);
    assert!(rig.water_caustics_enabled);
    assert!(rig.color_pipeline.contains("AgX"));
    assert!((rig.harding_flash_guard_hz_max - 3.0).abs() < 1e-6);
}

#[test]
fn enrich_10d_file_roundtrips_and_rejects_overlapping_paths() {
    let tmp = make_temp_dir("roundtrip");
    let src = tmp.join("eucalypt-leaf.10d");
    let out_dir = tmp.join("enriched_out");
    let orig_bytes = minimal_10d_bytes();
    let orig_sha = sha256_hex(&orig_bytes);
    fs::write(&src, &orig_bytes).expect("write minimal .10d");

    // Overlapping output directory must fail closed.
    let overlap_err = enrich_10d_file(&AutoRealismOptions {
        input_path: src.clone(),
        out_dir: tmp.clone(),
        preset: RealismArchetype::Auto,
        tier: HardwareDensityTier::H1,
        entity_uri: None,
        emit_exr_16bit: false,
        emit_open_master_pngs: false,
        out_hmc: None,
        sclerophyll_guild: None,
    });
    assert!(overlap_err.is_err());

    let out_hmc = tmp.join("eucalypt-leaf.hmc");
    let report = enrich_10d_file(&AutoRealismOptions {
        input_path: src.clone(),
        out_dir: out_dir.clone(),
        preset: RealismArchetype::Auto,
        tier: HardwareDensityTier::H1,
        entity_uri: Some("urn:qualia:test:eucalypt-leaf".into()),
        emit_exr_16bit: false,
        emit_open_master_pngs: false,
        out_hmc: Some(out_hmc.clone()),
        sclerophyll_guild: Some("ghost_gum".into()),
    })
    .expect("enrich minimal .10d");

    assert!(report.master_immutable);
    assert_eq!(report.input_sha256_before, orig_sha);
    assert_eq!(report.input_sha256_after, orig_sha);
    assert_eq!(sha256_hex(&fs::read(&src).unwrap()), orig_sha);
    assert_eq!(report.techniques_active, 36);
    assert!(report.sclerophyll_profile.as_ref().is_some_and(|p| p.blocks_liquidambar_default));
    assert!(report.foliage_card_stats.as_ref().is_some_and(|s| s.zero_rgb_transparent_pixels == 0));
    assert_eq!(report.materials_processed, 1);
    assert_eq!(report.materials_before_dedup, 1);
    assert_eq!(report.materials_deduplicated, 0);
    assert_eq!(report.archetypes_applied, vec!["foliage_botanical"]);
    assert_eq!(report.cooked_ktx2_files.len(), 3);
    assert!(report.cooked_png_files.is_empty(), "open-master PNG emission must be opt-in (default false)");
    assert_eq!(report.cooked_dag_recipes.len(), 1);
    assert!(report.cooked_ktx2_files.iter().all(|p| p.exists()));
    assert!(report.cooked_dag_recipes.iter().all(|p| p.exists() && p.to_string_lossy().ends_with(".q42.yaml")));
    assert!(report.realism_rig_path.to_string_lossy().ends_with("realism_rig.q42.yaml"));
    assert!(report.realism_rig_vibe_path.to_string_lossy().ends_with("realism_rig.vibe"));
    assert!(report.realism_rig_path.exists());
    assert!(report.realism_rig_vibe_path.exists());

    // SHD-12 must be skipped cleanly when UV01 (SectionType::TextureCoordinates) is absent.
    assert!(
        report.diagnostics.iter().any(|d| d.contains("shd12_skipped_missing_uv0")),
        "expected shd12_skipped_missing_uv0 diagnostic, got {:?}", report.diagnostics
    );

    // --out-hmc produces a valid 4 KB-aligned QBDL bundle with OntologicalIndex + enriched .10d + SVT KTX2.
    assert_eq!(report.out_hmc_path.as_ref(), Some(&out_hmc));
    assert!(out_hmc.exists());
    let onto_rep = crate::production::verify_hmc_ontological_index_file(
        &out_hmc,
        crate::production::DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES,
    )
    .expect("verify out_hmc OntologicalIndex");
    assert!(onto_rep.page_aligned_4096);
    assert!(onto_rep.tier_chunk_count >= 4, "expected .10d + 3 ktx2 entries in tier_chunk_table");
    let hmc_bytes = fs::read(&out_hmc).expect("read out_hmc");
    let bundle = qualia_core_db::bundle::BundleReader::parse(&hmc_bytes).expect("parse QBDL bundle");
    assert!(bundle.entry("outputs/eucalypt-leaf.enriched.10d").is_some());
    assert!(bundle.entry("outputs/eucalypt-leaf.mm64").is_some());
    assert!(bundle.entry("manifest.q42.yaml").is_some());
    assert!(bundle.entry("ontology/provenance.q42").is_some());
    assert!(bundle.entries().iter().any(|e| e.key.ends_with(".m64")));
    let svt_entries = bundle.entries().iter().filter(|e| e.key.starts_with("textures/svt/") && e.key.ends_with(".ktx2")).count();
    assert_eq!(svt_entries, 3);

    // Validate that cooked KTX2 texture for foliage cards respects tier H1 base_res (512x512)
    // and satisfies strict Khronos KTX2 §3.10 parsing in etalon-render::Ktx2Document.
    let ktx_bytes = fs::read(&report.cooked_ktx2_files[0]).expect("read cooked ktx2");
    let ktx_info = asset_production_vibe::svt_ktx2::decode_and_validate_svt_ktx2(&ktx_bytes)
        .expect("validate cooked ktx2");
    etalon_render::texture_codec::ktx2::Ktx2Document::parse(&ktx_bytes)
        .expect("cooked SVT KTX2 must parse in etalon-render Ktx2Document");
    assert_eq!(ktx_info.pixel_width, 512);
    assert_eq!(ktx_info.pixel_height, 512);

    let enriched_bytes = fs::read(&report.enriched_10d_path).expect("read enriched .10d");
    let hdr = Container10dHeader::parse(&enriched_bytes).expect("valid 10d header");
    assert_eq!(compute_whole_file_crc32c(&enriched_bytes), hdr.header_crc32c);
    let descs = parse_section_table(&enriched_bytes, &hdr).expect("valid section table");

    let mut has_mat5 = false;
    let mut has_holo = false;
    for d in descs {
        let slice = &enriched_bytes[d.byte_offset as usize..(d.byte_offset + d.byte_length) as usize];
        if d.typ() == Some(SectionType::Materials) {
            has_mat5 = slice.starts_with(&MAGIC_MAT5);
            let mut mats = vec![MaterialRecord::legacy_default(); 1];
            let mut ranges = vec![SubmeshRange { first_index: 0, index_count: 0, material_id: 0, semantic_id: 0 }; 1];
            let (gm, _) = decode_material_section_into(slice, 3, &mut mats, &mut ranges).expect("decode MAT5");
            assert_eq!(gm, 1);
            let m = &mats[0];
            // Foliage optics gate flags: op=Mask (1), ds=true, wind=true (SHD-11)
            assert_eq!(m.opacity_mode, OpacityMode::Mask);
            assert!(m.double_sided);
            assert!(m.wind_animated);
            assert!(m.thin_walled);
            // SHD-12 skipped when UV01 absent, so sclerophyll roughness (0.72) is preserved (not locked to 1.0).
            assert!((m.roughness - 1.0).abs() > 1e-3, "roughness must not be locked to 1.0 without UV01, got {}", m.roughness);
        } else if d.typ() == Some(SectionType::ManifoldIdentityV2) {
            let mut fields = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
            let (_, cnt) = decode_manifold_identity_v2(slice, &[], &mut fields).expect("decode MID2");
            has_holo = fields[..cnt].iter().any(|f| f.kind == FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE);
        }
    }
    assert!(has_mat5, "enriched .10d must contain MAT5 Materials section");
    assert!(has_holo, "enriched .10d must contain HOLO 0x0306 field");

    let mm64_path = report.mm64_sidecar_path.expect("mm64 sidecar path");
    let mm64_bytes = fs::read(&mm64_path).expect("read mm64 sidecar");
    assert!(mm64_bytes.starts_with(&MAGIC_MM64));

    let rig_text = fs::read_to_string(&report.realism_rig_path).expect("read rig yaml");
    assert!(rig_text.starts_with("%YAML 1.2"));
    let rig_doc: serde_yaml::Value = serde_yaml::from_str(&rig_text).expect("parse rig yaml-ld-q42");
    assert_eq!(rig_doc["schema"].as_str(), Some("yaml-ld-q42/v2"));
    assert_eq!(rig_doc["rig"]["techniques_active"].as_u64(), Some(36));
    assert_eq!(rig_doc["rig"]["archetype"].as_str(), Some("foliage_botanical"));
    let rig_vibe = fs::read_to_string(&report.realism_rig_vibe_path).expect("read rig vibe");
    assert!(rig_vibe.contains("module realism_rig;"));
    assert!(rig_vibe.contains("pure fn techniques_active()"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn biosphere_11_guilds_fungi_biolum_and_mm64_roundtrip() {
    let def = MaterialRecord::legacy_default();
    assert_eq!(infer_archetype(RealismArchetype::Auto, "omphalotus-nidiformis", &def), RealismArchetype::FungiMycelium);
    assert_eq!(infer_archetype(RealismArchetype::Auto, "trametes-versicolor", &def), RealismArchetype::FungiMycelium);

    let cases = [
        ("omphalotus-nidiformis", BiosphereGuild::FungiMyceliumSporocarp, "fungal_chitin_sporocarp"),
        ("trametes-versicolor", BiosphereGuild::FungiMyceliumSporocarp, "fungal_chitin_sporocarp"),
        ("carpobrotus-rossii", BiosphereGuild::SucculentCamXerophyte, "succulent_hydrenchyma"),
        ("macrocystis-pyrifera", BiosphereGuild::AquaticMacrophyteKelp, "aquatic_kelp_macrophyte"),
        ("sphagnum-cristatum", BiosphereGuild::BryophyteMossLiverwort, "lichen_bryophyte_thallus"),
        ("usnea-barbata", BiosphereGuild::LichenSymbiosis, "lichen_bryophyte_thallus"),
        ("quercus-robur", BiosphereGuild::TemperateBroadleafDeciduous, "foliage_leaf"),
        ("monstera-deliciosa", BiosphereGuild::TropicalRainforestMegaphyll, "foliage_leaf"),
        ("pinus-radiata", BiosphereGuild::GymnospermConiferCycad, "foliage_leaf"),
        ("dicksonia-antarctica", BiosphereGuild::PteridophyteFern, "foliage_leaf"),
        ("themeda-triandra", BiosphereGuild::MonocotGrassBambooPalm, "foliage_leaf"),
        ("corymbia-aparrerinja", BiosphereGuild::AustralianSclerophyll, "foliage_leaf"),
    ];
    for (slug, expected_guild, expected_preset) in cases {
        let bp = resolve_biosphere_guild_strict(slug, None).expect("resolve ok").expect("matched");
        assert_eq!(bp.guild, expected_guild, "slug={slug}");
        assert_eq!(bp.mm64_preset, expected_preset, "slug={slug}");
        assert!(WaveMatterPreset::by_name(bp.mm64_preset).is_some());
        assert_eq!(BiosphereGuild::parse_guild(bp.guild.as_str()).unwrap(), expected_guild);
    }

    let ghost_f = resolve_biosphere_guild_strict("omphalotus-nidiformis", None).unwrap().unwrap();
    let mut fm = def;
    fm.subsurface_weight = 0.0;
    apply_biosphere_guild_mat5(&ghost_f, &mut fm);
    assert_eq!(fm.opacity_mode, OpacityMode::Opaque);
    assert!(!fm.thin_walled);
    assert!(fm.subsurface_radius_rgb[0] > fm.subsurface_radius_rgb[1] && fm.subsurface_radius_rgb[1] > fm.subsurface_radius_rgb[2]);
    assert!((fm.emissive[1] - 0.86).abs() < 1e-4);

    // Author override preservation
    let mut authored = def;
    authored.roughness = 0.33;
    authored.emissive = [1.0, 0.5, 0.0];
    apply_biosphere_guild_mat5(&ghost_f, &mut authored);
    assert!((authored.roughness - 0.33).abs() < 1e-6);
    assert_eq!(authored.emissive, [1.0, 0.5, 0.0]);

    let polypore = resolve_biosphere_guild_strict("trametes-versicolor", None).unwrap().unwrap();
    assert!(polypore.base_roughness >= 0.80 && polypore.clearcoat_weight <= 0.10);
    assert!(polypore.bioluminescent_emissive_rgb.is_none());

    let kelp = resolve_biosphere_guild_strict("macrocystis-pyrifera", None).unwrap().unwrap();
    assert!(kelp.clearcoat_weight >= 0.80);

    let mut succ = def;
    let sp = resolve_biosphere_guild_strict("carpobrotus-rossii", None).unwrap().unwrap();
    apply_biosphere_guild_mat5(&sp, &mut succ);
    assert_eq!(succ.opacity_mode, OpacityMode::Opaque);
    assert!(!succ.thin_walled);

    // Full .10d enrichment seals fungal_chitin_sporocarp MM64 sidecar.
    let tmp = make_temp_dir("fungi");
    let src = tmp.join("omphalotus-nidiformis.10d");
    let out_dir = tmp.join("out");
    fs::write(&src, minimal_10d_bytes()).expect("write fungi .10d");
    let rep = enrich_10d_file(&AutoRealismOptions {
        input_path: src, out_dir, preset: RealismArchetype::Auto,
        tier: HardwareDensityTier::H1, entity_uri: Some("urn:qualia:test:omphalotus-nidiformis".into()),
        emit_exr_16bit: false, emit_open_master_pngs: false, out_hmc: None, sclerophyll_guild: None,
    }).expect("enrich fungi .10d");
    assert_eq!(rep.biosphere_profile.as_ref().unwrap().guild, BiosphereGuild::FungiMyceliumSporocarp);
    assert_eq!(rep.techniques_active, 36);
    let mm_bytes = fs::read(rep.mm64_sidecar_path.unwrap()).expect("read fungi mm64");
    let mut buf = [Mat5MatterEmfBinding::from_preset(1, &WaveMatterPreset::granite_rock()); 1];
    assert_eq!(decode_mat5_matter_emf_sidecar_into(&mm_bytes, &mut buf).unwrap(), 1);
    assert_eq!(buf[0].matter64, WaveMatterPreset::fungal_chitin_sporocarp().matter);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn sclerophyll_guard_normals_and_dilated_sprig_work() {
    let gum = resolve_sclerophyll_profile("gumtree", None).expect("gumtree");
    assert!(gum.blocks_liquidambar_default);
    assert_eq!(gum.guild, SclerophyllBarkGuild::GhostSmoothDecorticatingRibbon);
    let ghost = resolve_sclerophyll_profile("corymbia-aparrerinja", None).expect("ghost gum");
    assert!(ghost.blocks_liquidambar_default);
    assert_eq!(resolve_sclerophyll_profile("scribbly-gum", None).expect("scribbly").guild, SclerophyllBarkGuild::ScribblyMothTrackSmooth);
    assert_eq!(resolve_sclerophyll_profile("ironbark", None).expect("ironbark").guild, SclerophyllBarkGuild::IronbarkKinoCorrugatedBlack);
    assert!(resolve_sclerophyll_profile("oak", None).is_none());
    assert!(resolve_sclerophyll_profile("steel-bolt", None).is_none());
    assert!(resolve_sclerophyll_profile_strict("oak", Some("bogus_guild")).is_err());

    let mut mat = MaterialRecord::legacy_default();
    let changed = apply_foliage_cutout_and_sclerophyll_mat5(Some(&ghost), true, &mut mat);
    assert_eq!(mat.opacity_mode, OpacityMode::Mask);
    assert!(mat.double_sided && mat.wind_animated && mat.thin_walled);
    assert!((0.68..=0.76).contains(&mat.roughness));
    assert!(mat.subsurface_weight > 0.4 && mat.sheen_color[1] > 0.0);
    assert!(changed.iter().any(|c| c == "opacity_mode"));

    let normals = compute_spherical_blended_cluster_normals(
        &[[1.0, 2.0, 0.0], [0.0, 3.0, 1.0]], &[[0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], [0.0, 1.0, 0.0], 0.70,
    );
    for n in normals {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        assert!(len.is_finite() && (len - 1.0).abs() < 1e-4 && n[1] > 0.0);
    }

    let px = rasterize_falcate_sprig_alpha_rgba8(64, 64, FoliageLeafHabit::AdultFalcateLanceolatePendulous, 7);
    let stats = foliage_card_coverage_stats(64, 64, FoliageLeafHabit::AdultFalcateLanceolatePendulous, &px);
    assert!(stats.opaque_pixels > 100 && stats.transparent_pixels > 100);
    assert_eq!(stats.zero_rgb_transparent_pixels, 0);

    // High-resolution 1024x1024 sprig card rasterization with cutouts and non-flat std > 10
    let px_1024 = rasterize_falcate_sprig_alpha_rgba8(1024, 1024, FoliageLeafHabit::AdultFalcateLanceolatePendulous, 7);
    let stats_1024 = foliage_card_coverage_stats(1024, 1024, FoliageLeafHabit::AdultFalcateLanceolatePendulous, &px_1024);
    assert!(stats_1024.opaque_pixels > 1000);
    assert!(stats_1024.transparent_pixels > 1000);
    assert_eq!(stats_1024.zero_rgb_transparent_pixels, 0);

    let opaque_greens: Vec<f64> = px_1024.iter().filter(|p| p[3] > 0).map(|p| p[1] as f64).collect();
    assert!(!opaque_greens.is_empty());
    let mean = opaque_greens.iter().sum::<f64>() / opaque_greens.len() as f64;
    let variance = opaque_greens.iter().map(|&g| (g - mean).powi(2)).sum::<f64>() / opaque_greens.len() as f64;
    let std_dev = variance.sqrt();
    assert!(std_dev > 10.0, "foliage sprig green channel std_dev {std_dev} <= 10.0");
}

#[test]
fn cli_and_mcp_entry_points_validate_inputs() {
    assert!(run_auto_realism_cli(&["--help".into()]).is_ok());
    assert!(run_auto_realism_cli(&["--list-techniques".into()]).is_ok());
    assert!(run_auto_realism_cli(&["--bogus-flag".into()]).is_err());

    let tool = auto_realism_tool();
    assert_eq!(tool.name, "synth_auto_realism");
    assert_eq!(tool.input_schema["additionalProperties"], false);

    let list = dispatch_auto_realism_mcp(json!({"action": "list_techniques"})).expect("list ok");
    assert_eq!(list["count"], 36);

    let rig = dispatch_auto_realism_mcp(json!({
        "action": "recommend_rig",
        "preset": "water_riparian",
        "tier": "H4"
    }))
    .expect("rig ok");
    assert_eq!(rig["rig"]["techniques_active"], 36);
    assert_eq!(rig["rig"]["water_caustics_enabled"], true);

    let sc = dispatch_auto_realism_mcp(json!({
        "action": "inspect_sclerophyll",
        "entity_uri": "corymbia-aparrerinja"
    }))
    .expect("inspect ok");
    assert_eq!(sc["matched"], true);
    assert_eq!(sc["profile"]["blocks_liquidambar_default"], true);

    let bio = dispatch_auto_realism_mcp(json!({
        "action": "inspect_biosphere",
        "entity_uri": "omphalotus-nidiformis"
    }))
    .expect("inspect biosphere ok");
    assert_eq!(bio["matched"], true);
    assert_eq!(bio["profile"]["guild"], "fungi_mycelium_sporocarp");
    assert_eq!(bio["profile"]["mm64_preset"], "fungal_chitin_sporocarp");

    assert!(dispatch_auto_realism_mcp(json!({"action": "invalid_op"})).is_err());
    assert!(dispatch_auto_realism_mcp(json!({"action": "list_techniques", "extra": 1})).is_err());
}

#[test]
fn cab_chassis_material_dedup_collapses_190_to_14_and_preserves_semantic_ids() {
    let mut mats = Vec::with_capacity(190);
    let mut ranges = Vec::with_capacity(190);
    for i in 0..190u64 {
        let bucket = i % 14;
        let mut m = MaterialRecord::legacy_default();
        m.id = 1000 + i;
        // Tiny sub-1/4096 float jitter must collapse into the same canonical optical record.
        let jitter = ((i / 14) as f32) * 1e-6;
        m.base_color = [(bucket as f32) / 16.0 + jitter, 0.25, 0.40, 1.0];
        m.roughness = 0.1 + (bucket as f32) * 0.05;
        mats.push(m);
        ranges.push(SubmeshRange {
            first_index: (i as u32) * 3,
            index_count: 3,
            material_id: m.id,
            semantic_id: 500 + i,
        });
    }

    let (deduped, removed) = dedup_optical_materials(mats.clone(), &mut ranges);
    assert_eq!(deduped.len(), 14);
    assert_eq!(removed, 176);

    let valid_ids: BTreeSet<u64> = deduped.iter().map(|m| m.id).collect();
    for (i, r) in ranges.iter().enumerate() {
        assert_eq!(r.semantic_id, 500 + i as u64, "semantic_id must be preserved");
        assert!(valid_ids.contains(&r.material_id), "material_id must remap to canonical entry");
        let expected_id = 1000 + (i as u64 % 14);
        assert_eq!(r.material_id, expected_id);
    }

    // Canonical DAG seed must ignore mat.id and sub-1/4096 jitter so identical materials hit written_cas.
    let s1 = canonical_dag_seed(RealismArchetype::ManufacturedPainted, &mats[0]);
    let s2 = canonical_dag_seed(RealismArchetype::ManufacturedPainted, &mats[14]);
    assert_eq!(s1, s2);
    let mut clone_diff_id = mats[0];
    clone_diff_id.id = 999_999;
    let sc = canonical_dag_seed(RealismArchetype::ManufacturedPainted, &clone_diff_id);
    assert_eq!(s1, sc);
    let r1 = build_procedural_dag_recipe(RealismArchetype::ManufacturedPainted, &mats[0], s1).unwrap();
    let r2 = build_procedural_dag_recipe(RealismArchetype::ManufacturedPainted, &clone_diff_id, sc).unwrap();
    assert_eq!(r1.to_canonical_json_bytes().unwrap(), r2.to_canonical_json_bytes().unwrap());
}

#[test]
fn presets_classify_automotive_glass_river_red_gum_and_tight_tokens_accurately() {
    let mut dark_blue_glass = MaterialRecord::legacy_default();
    dark_blue_glass.base_color = [0.032, 0.068, 0.11, 1.0];
    dark_blue_glass.roughness = 0.05;
    dark_blue_glass.metallic = 0.0;
    dark_blue_glass.transmission_weight = 0.0;

    assert_eq!(
        infer_archetype(RealismArchetype::Auto, "cab-chassis-n80-4x4-crew", &dark_blue_glass),
        RealismArchetype::GlassDielectric
    );
    assert_ne!(
        infer_archetype(RealismArchetype::Auto, "cab-chassis-n80-4x4-crew", &dark_blue_glass),
        RealismArchetype::WaterRiparian
    );
    assert_eq!(
        infer_archetype(RealismArchetype::Auto, "part-999", &dark_blue_glass),
        RealismArchetype::GlassDielectric
    );

    let def = MaterialRecord::legacy_default();
    let gum_arch = infer_archetype(RealismArchetype::Auto, "river-red-gum", &def);
    assert_ne!(gum_arch, RealismArchetype::WaterRiparian);
    assert!(gum_arch == RealismArchetype::FoliageBotanical || gum_arch == RealismArchetype::BarkTimber);

    let mut bark_mat = def;
    bark_mat.base_color = [0.42, 0.28, 0.18, 1.0];
    bark_mat.roughness = 0.85;
    assert_eq!(
        infer_archetype(RealismArchetype::Auto, "river-red-gum", &bark_mat),
        RealismArchetype::BarkTimber
    );

    // Tightened token matching avoids false-positive prefix collisions.
    assert_ne!(infer_archetype(RealismArchetype::Auto, "firewood", &def), RealismArchetype::NightEmissive);
    assert_eq!(infer_archetype(RealismArchetype::Auto, "firewood", &def), RealismArchetype::BarkTimber);
    assert_ne!(infer_archetype(RealismArchetype::Auto, "rocket", &def), RealismArchetype::RockTerrain);
    assert_ne!(infer_archetype(RealismArchetype::Auto, "steel-bracket", &def), RealismArchetype::FungiMycelium);
    assert_eq!(infer_archetype(RealismArchetype::Auto, "steel-bracket", &def), RealismArchetype::BrushedMetal);
    assert_ne!(infer_archetype(RealismArchetype::Auto, "chassis-oak-tray", &def), RealismArchetype::FoliageBotanical);
}

#[test]
fn enrich_shd12_skips_without_uv0_and_png_emission_is_opt_in() {
    let tmp = make_temp_dir("opt-in-png-and-uv0");
    let src = tmp.join("cab-chassis-n80-4x4-crew.10d");
    let out_no_png = tmp.join("out_no_png");
    let out_with_png = tmp.join("out_with_png");
    fs::write(&src, minimal_10d_bytes()).expect("write minimal .10d");

    let rep_default = enrich_10d_file(&AutoRealismOptions {
        input_path: src.clone(),
        out_dir: out_no_png,
        preset: RealismArchetype::Auto,
        tier: HardwareDensityTier::H1,
        entity_uri: None,
        emit_exr_16bit: false,
        emit_open_master_pngs: false,
        out_hmc: None,
        sclerophyll_guild: None,
    })
    .expect("enrich without open masters");
    assert!(rep_default.cooked_png_files.is_empty());
    assert!(rep_default.diagnostics.iter().any(|d| d.contains("shd12_skipped_missing_uv0")));

    let rep_png = enrich_10d_file(&AutoRealismOptions {
        input_path: src,
        out_dir: out_with_png,
        preset: RealismArchetype::Auto,
        tier: HardwareDensityTier::H1,
        entity_uri: None,
        emit_exr_16bit: false,
        emit_open_master_pngs: true,
        out_hmc: None,
        sclerophyll_guild: None,
    })
    .expect("enrich with open masters");
    assert_eq!(rep_png.cooked_png_files.len(), 3);
    assert!(rep_png.cooked_png_files.iter().all(|p| p.exists()));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn neutral_silver_grey_bark_stays_opaque_bark_not_foliage() {
    let mut silver_bark = MaterialRecord::legacy_default();
    silver_bark.opacity_mode = OpacityMode::Opaque;
    silver_bark.base_color = [0.56, 0.55, 0.54, 1.0];
    silver_bark.roughness = 0.86;
    silver_bark.metallic = 0.0;
    assert!(is_bark_rgb(&silver_bark));
    assert!(!is_green_foliage_rgb(&silver_bark));
    assert_eq!(
        infer_archetype(RealismArchetype::Auto, "corymbia-aparrerinja", &silver_bark),
        RealismArchetype::BarkTimber
    );

    let mut green_leaf = MaterialRecord::legacy_default();
    green_leaf.opacity_mode = OpacityMode::Opaque;
    green_leaf.base_color = [0.18, 0.42, 0.14, 1.0];
    green_leaf.roughness = 0.78;
    green_leaf.metallic = 0.0;
    assert!(is_green_foliage_rgb(&green_leaf));
    assert!(!is_bark_rgb(&green_leaf));

    // Legacy unauthored white default must NOT be misclassified as bark.
    let legacy = MaterialRecord::legacy_default();
    assert!(!is_bark_rgb(&legacy));

    // High-metallic grey must NOT be misclassified as bark.
    let mut metal_grey = silver_bark;
    metal_grey.metallic = 0.50;
    assert!(!is_bark_rgb(&metal_grey));

    // Single-material enrichment preserves Opaque mode on neutral silver-grey bark.
    let tmp = make_temp_dir("silver-bark");
    let src = tmp.join("ghost-gum-trunk.10d");
    let out_dir = tmp.join("out");
    let base_bytes = minimal_10d_bytes();
    let base_hdr = Container10dHeader::parse(&base_bytes).expect("base hdr");
    let base_descs = parse_section_table(&base_bytes, &base_hdr).expect("base table");
    let ranges = vec![SubmeshRange {
        first_index: 0,
        index_count: 3,
        material_id: silver_bark.id,
        semantic_id: 1,
    }];
    let mat5_len = qualia_core_db::container_10d::encoded_len_mat5(1, ranges.len()).expect("len");
    let mut mat5_bytes = vec![0u8; mat5_len];
    let written = qualia_core_db::container_10d::encode_mat5_section(
        &[silver_bark],
        &ranges,
        3,
        &mut mat5_bytes,
    )
    .expect("encode MAT5");
    mat5_bytes.truncate(written);
    let mut inputs: Vec<qualia_core_db::container_10d::SectionInput<'_>> =
        Vec::with_capacity(base_descs.len() + 1);
    for d in base_descs {
        let st = d.typ().expect("sec type");
        if st == SectionType::Materials {
            continue;
        }
        let s = d.byte_offset as usize;
        let e = s + d.byte_length as usize;
        inputs.push(qualia_core_db::container_10d::SectionInput {
            section_type: st,
            alignment_tier: d.tier().expect("tier"),
            stride: d.stride,
            element_count: d.element_count,
            payload: &base_bytes[s..e],
        });
    }
    inputs.push(qualia_core_db::container_10d::SectionInput {
        section_type: SectionType::Materials,
        alignment_tier: qualia_core_db::container_10d::AlignmentTier::CacheLine,
        stride: 0,
        element_count: 0,
        payload: &mat5_bytes,
    });
    let needed = match qualia_core_db::container_10d::encode_container(&base_hdr, &inputs, &mut []) {
        Err(qualia_core_db::container_10d::SectionTableError::OutputBufferTooSmall {
            needed, ..
        }) => needed,
        Ok(n) => n,
        Err(e) => panic!("size probe failed: {e:?}"),
    };
    let mut with_mat = vec![0u8; needed];
    let total = qualia_core_db::container_10d::encode_container(&base_hdr, &inputs, &mut with_mat)
        .expect("encode container");
    with_mat.truncate(total);
    qualia_core_db::container_10d::seal_whole_file_crc32c(&mut with_mat);
    fs::write(&src, with_mat).expect("write silver bark .10d");

    let rep = enrich_10d_file(&AutoRealismOptions {
        input_path: src,
        out_dir,
        preset: RealismArchetype::Auto,
        tier: HardwareDensityTier::H1,
        entity_uri: Some("urn:qualia:test:corymbia-aparrerinja".into()),
        emit_exr_16bit: false,
        emit_open_master_pngs: false,
        out_hmc: None,
        sclerophyll_guild: None,
    })
    .expect("enrich silver bark .10d");
    assert_eq!(rep.archetypes_applied, vec!["bark_timber"]);
    let enriched = fs::read(&rep.enriched_10d_path).expect("read enriched");
    let hdr = Container10dHeader::parse(&enriched).expect("hdr");
    let mut checked_mat = false;
    for d in parse_section_table(&enriched, &hdr).expect("sections") {
        if d.typ() == Some(SectionType::Materials) {
            let slice = &enriched[d.byte_offset as usize..(d.byte_offset + d.byte_length) as usize];
            let mut mats = vec![MaterialRecord::legacy_default(); 1];
            let mut rgs = vec![SubmeshRange { first_index: 0, index_count: 0, material_id: 0, semantic_id: 0 }; 1];
            decode_material_section_into(slice, 3, &mut mats, &mut rgs).expect("decode MAT5");
            assert_eq!(mats[0].opacity_mode, OpacityMode::Opaque);
            checked_mat = true;
        }
    }
    assert!(checked_mat, "expected MAT5 Materials section in enriched .10d");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn pteridophyte_fern_preserves_solid_opaque_caudex_while_masking_fronds() {
    let mut caudex = MaterialRecord::legacy_default();
    caudex.id = 1;
    caudex.opacity_mode = OpacityMode::Opaque;
    caudex.base_color = [0.34, 0.22, 0.14, 1.0];
    caudex.roughness = 0.88;
    caudex.metallic = 0.0;

    let mut frond = MaterialRecord::legacy_default();
    frond.id = 2;
    frond.opacity_mode = OpacityMode::Opaque;
    frond.base_color = [0.16, 0.42, 0.14, 1.0];
    frond.roughness = 0.62;
    frond.metallic = 0.0;

    let mesh = Mesh {
        positions: vec![
            [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0],
            [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [0.5, 2.0, 0.0],
        ],
        triangles: vec![[0, 1, 2], [3, 4, 5]],
        min: [0.0, 0.0, 0.0],
        max: [1.0, 2.0, 0.0],
    };
    let base_bytes = compile_mesh_to_10d(&mesh).expect("compile 2-tri .10d");
    let base_hdr = Container10dHeader::parse(&base_bytes).expect("hdr");
    let base_descs = parse_section_table(&base_bytes, &base_hdr).expect("table");
    let ranges = vec![
        SubmeshRange { first_index: 0, index_count: 3, material_id: 1, semantic_id: 1 },
        SubmeshRange { first_index: 3, index_count: 3, material_id: 2, semantic_id: 2 },
    ];
    let mat5_len = qualia_core_db::container_10d::encoded_len_mat5(2, 2).expect("len");
    let mut mat5_bytes = vec![0u8; mat5_len];
    let written = qualia_core_db::container_10d::encode_mat5_section(&[caudex, frond], &ranges, 6, &mut mat5_bytes)
        .expect("encode MAT5");
    mat5_bytes.truncate(written);
    let mut inputs: Vec<qualia_core_db::container_10d::SectionInput<'_>> = Vec::with_capacity(base_descs.len() + 1);
    for d in base_descs {
        let st = d.typ().expect("sec type");
        if st == SectionType::Materials { continue; }
        let s = d.byte_offset as usize;
        let e = s + d.byte_length as usize;
        inputs.push(qualia_core_db::container_10d::SectionInput {
            section_type: st,
            alignment_tier: d.tier().expect("tier"),
            stride: d.stride,
            element_count: d.element_count,
            payload: &base_bytes[s..e],
        });
    }
    inputs.push(qualia_core_db::container_10d::SectionInput {
        section_type: SectionType::Materials,
        alignment_tier: qualia_core_db::container_10d::AlignmentTier::CacheLine,
        stride: 0,
        element_count: 0,
        payload: &mat5_bytes,
    });
    let needed = match qualia_core_db::container_10d::encode_container(&base_hdr, &inputs, &mut []) {
        Err(qualia_core_db::container_10d::SectionTableError::OutputBufferTooSmall { needed, .. }) => needed,
        Ok(n) => n,
        Err(e) => panic!("probe: {e:?}"),
    };
    let mut raw = vec![0u8; needed];
    let total = qualia_core_db::container_10d::encode_container(&base_hdr, &inputs, &mut raw).expect("encode");
    raw.truncate(total);
    qualia_core_db::container_10d::seal_whole_file_crc32c(&mut raw);

    let tmp = make_temp_dir("fern-caudex");
    let src = tmp.join("dicksonia-antarctica.10d");
    let out_dir = tmp.join("out");
    fs::write(&src, raw).expect("write fern .10d");
    let rep = enrich_10d_file(&AutoRealismOptions {
        input_path: src,
        out_dir,
        preset: RealismArchetype::Auto,
        tier: HardwareDensityTier::H1,
        entity_uri: Some("https://ns.civics.au/entity/taxa/dicksonia-antarctica".into()),
        emit_exr_16bit: false,
        emit_open_master_pngs: false,
        out_hmc: None,
        sclerophyll_guild: None,
    }).expect("enrich fern");
    assert_eq!(rep.biosphere_profile.as_ref().unwrap().guild, BiosphereGuild::PteridophyteFern);
    assert_eq!(rep.archetypes_applied, vec!["bark_timber", "foliage_botanical"]);
    let enriched = fs::read(&rep.enriched_10d_path).expect("read enriched");
    let hdr = Container10dHeader::parse(&enriched).expect("hdr");
    let mut mats = vec![MaterialRecord::legacy_default(); 2];
    let mut rgs = vec![SubmeshRange { first_index: 0, index_count: 0, material_id: 0, semantic_id: 0 }; 2];
    for d in parse_section_table(&enriched, &hdr).expect("sections") {
        if d.typ() == Some(SectionType::Materials) {
            let slice = &enriched[d.byte_offset as usize..(d.byte_offset + d.byte_length) as usize];
            decode_material_section_into(slice, 6, &mut mats, &mut rgs).expect("decode MAT5");
        }
    }
    assert_eq!(mats[0].opacity_mode, OpacityMode::Opaque);
    assert!(!mats[0].double_sided);
    assert!(!mats[0].thin_walled);
    assert_eq!(mats[1].opacity_mode, OpacityMode::Mask);
    assert!(mats[1].double_sided && mats[1].thin_walled);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn auto_realism_out_hmc_preserves_sibling_ktx2_and_emf_on_already_textured_10d() {
    use qualia_core_db::bundle::{BundleReadLimits, BundleReader, BundleWriter};
    use sha2::{Digest, Sha256};

    let tmp = make_temp_dir("preserve-ktx2-emf");
    let in_dir = tmp.join("asset");
    let out_dir = tmp.join("out");
    fs::create_dir_all(&in_dir).expect("mkdir");
    let src = in_dir.join("hero-pbr.10d");
    let hmc_out = out_dir.join("hero.hmc");

    let ktx2_bytes = b"\xABKTX 20\xBB\r\n\x1a\nsibling-ktx2-fixture".to_vec();
    let ktx2_digest: [u8; 32] = Sha256::digest(&ktx2_bytes).into();
    let ktx2_hex = sha256_hex(&ktx2_bytes);
    let emf_bytes = b"EMF\0fake-wavefield-payload-for-test".to_vec();

    let mut mat = MaterialRecord::legacy_default();
    mat.id = 7;
    mat.base_color_texture = ktx2_digest;
    mat.normal_texture = ktx2_digest;
    mat.metallic_roughness_texture = ktx2_digest;
    let base_bytes = minimal_10d_bytes();
    let base_hdr = Container10dHeader::parse(&base_bytes).expect("hdr");
    let base_descs = parse_section_table(&base_bytes, &base_hdr).expect("table");
    let ranges = vec![SubmeshRange { first_index: 0, index_count: 3, material_id: 7, semantic_id: 1 }];
    let mat5_len = qualia_core_db::container_10d::encoded_len_mat5(1, 1).expect("len");
    let mut mat5_bytes = vec![0u8; mat5_len];
    let written = qualia_core_db::container_10d::encode_mat5_section(&[mat], &ranges, 3, &mut mat5_bytes).expect("mat5");
    mat5_bytes.truncate(written);
    let mut inputs: Vec<qualia_core_db::container_10d::SectionInput<'_>> = Vec::with_capacity(base_descs.len() + 1);
    for d in base_descs {
        let st = d.typ().expect("sec");
        if st == SectionType::Materials { continue; }
        let s = d.byte_offset as usize;
        let e = s + d.byte_length as usize;
        inputs.push(qualia_core_db::container_10d::SectionInput {
            section_type: st, alignment_tier: d.tier().expect("tier"),
            stride: d.stride, element_count: d.element_count, payload: &base_bytes[s..e],
        });
    }
    inputs.push(qualia_core_db::container_10d::SectionInput {
        section_type: SectionType::Materials,
        alignment_tier: qualia_core_db::container_10d::AlignmentTier::CacheLine,
        stride: 0, element_count: 0, payload: &mat5_bytes,
    });
    let needed = match qualia_core_db::container_10d::encode_container(&base_hdr, &inputs, &mut []) {
        Err(qualia_core_db::container_10d::SectionTableError::OutputBufferTooSmall { needed, .. }) => needed,
        Ok(n) => n,
        Err(e) => panic!("probe: {e:?}"),
    };
    let mut raw = vec![0u8; needed];
    let total = qualia_core_db::container_10d::encode_container(&base_hdr, &inputs, &mut raw).expect("encode");
    raw.truncate(total);
    qualia_core_db::container_10d::seal_whole_file_crc32c(&mut raw);
    fs::write(&src, raw).expect("write src 10d");

    // Sibling hero.hmc carries both the KTX2 and an embedded .emf.
    let ktx2_key = format!("textures/ktx2/{ktx2_hex}/zstd.ktx2");
    let mut bw = BundleWriter::new().with_page_align_4096(true);
    bw.add_file(&ktx2_key, "image/ktx2", ktx2_bytes.clone(), None).unwrap();
    bw.add_file("outputs/hero-field.emf", "emf", emf_bytes.clone(), None).unwrap();
    fs::write(in_dir.join("hero.hmc"), bw.build().unwrap()).expect("write sibling hmc");

    enrich_10d_file(&AutoRealismOptions {
        input_path: src,
        out_dir,
        preset: RealismArchetype::Auto,
        tier: HardwareDensityTier::H1,
        entity_uri: Some("https://ns.civics.au/entities/hero".into()),
        emit_exr_16bit: false,
        emit_open_master_pngs: false,
        out_hmc: Some(hmc_out.clone()),
        sclerophyll_guild: None,
    }).expect("enrich with sibling hmc");

    let out_bytes = fs::read(&hmc_out).expect("read out hmc");
    let reader = BundleReader::parse_with_limits(&out_bytes, BundleReadLimits::default()).expect("parse out hmc");
    assert_eq!(reader.get(&ktx2_key).expect("preserved ktx2"), ktx2_bytes.as_slice());
    assert_eq!(reader.get("outputs/hero-field.emf").expect("preserved emf"), emf_bytes.as_slice());
    assert!(reader.get("manifest.q42.yaml").is_some());
    assert!(reader.get("ontology/provenance.q42").is_some());
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn dag_recipe_yaml_ld_uses_canonical_civics_namespace() {
    let bytes = super::ecosystem_emit::encode_dag_recipe_yaml_ld(
        br#"{"schema":"qualia.material_dag/v1","nodes":[]}"#,
        "deadbeef",
    ).expect("encode dag yaml");
    let text = String::from_utf8(bytes).expect("utf8");
    assert!(text.contains("https://ns.civics.au/qualiadb/core#"));
    assert!(text.contains("https://ns.civics.au/qualiadb/synth#"));
}
