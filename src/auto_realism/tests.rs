// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

use super::biosphere_guilds::{
    apply_biosphere_guild_mat5, resolve_biosphere_guild_strict, BiosphereGuild,
};
use super::enrich::{enrich_10d_file, AutoRealismOptions};
use super::presets::{
    apply_archetype_mat5_defaults, build_procedural_dag_recipe, infer_archetype,
    recommend_scene_rig, technique_catalog, wave_matter_preset_name, RealismArchetype,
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
        sclerophyll_guild: None,
    });
    assert!(overlap_err.is_err());

    let report = enrich_10d_file(&AutoRealismOptions {
        input_path: src.clone(),
        out_dir: out_dir.clone(),
        preset: RealismArchetype::Auto,
        tier: HardwareDensityTier::H1,
        entity_uri: Some("urn:qualia:test:eucalypt-leaf".into()),
        emit_exr_16bit: false,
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
    assert_eq!(report.archetypes_applied, vec!["foliage_botanical"]);
    assert_eq!(report.cooked_ktx2_files.len(), 3);
    assert_eq!(report.cooked_png_files.len(), 3);
    assert_eq!(report.cooked_dag_recipes.len(), 1);
    assert!(report.cooked_ktx2_files.iter().all(|p| p.exists()));
    assert!(report.cooked_png_files.iter().all(|p| p.exists()));
    assert!(report.cooked_dag_recipes.iter().all(|p| p.exists() && p.to_string_lossy().ends_with(".q42.yaml")));
    assert!(report.realism_rig_path.to_string_lossy().ends_with("realism_rig.q42.yaml"));
    assert!(report.realism_rig_vibe_path.to_string_lossy().ends_with("realism_rig.vibe"));
    assert!(report.realism_rig_path.exists());
    assert!(report.realism_rig_vibe_path.exists());

    // Validate that cooked KTX2 texture for foliage cards has >= 1024x1024 resolution
    let ktx_info = asset_production_vibe::svt_ktx2::decode_and_validate_svt_ktx2(
        &fs::read(&report.cooked_ktx2_files[0]).expect("read cooked ktx2"),
    ).expect("validate cooked ktx2");
    assert!(ktx_info.pixel_width >= 1024);
    assert!(ktx_info.pixel_height >= 1024);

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
            // Unit-factor material lock: base_color = [1, 1, 1, 1], roughness = 1.0 (SHD-12)
            assert_eq!(m.base_color, [1.0, 1.0, 1.0, 1.0]);
            assert_eq!(m.roughness, 1.0);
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
        emit_exr_16bit: false, sclerophyll_guild: None,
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
