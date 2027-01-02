// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! Archetype classification, 36-technique realism catalog, cinematography rigs,
//! non-destructive `MAT5` optical defaults, `MM64` preset mapping, and procedural DAG recipes.

use asset_production_vibe::svt_dag_recipe::{
    DagNodeSpec, HardwareDensityTier, MaterialDagRecipe, MATERIAL_DAG_SCHEMA_V1,
};
use qualia_core_db::container_10d::{MaterialRecord, OpacityMode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as JsonValue};
use std::collections::BTreeMap;

/// Semantic realism archetype steering non-destructive `MAT5`, `MM64`, DAG, and rig defaults.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RealismArchetype {
    Auto, FoliageBotanical, BarkTimber, RockTerrain, WaterRiparian, SkinOrganic, FungiMycelium,
    ManufacturedPainted, BrushedMetal, GlassDielectric, IridescentChitinPlumage,
    ArchitecturalInterior, NightEmissive,
}

impl RealismArchetype {
    pub const ALL_NON_AUTO: &'static [Self] = &[
        Self::FoliageBotanical, Self::BarkTimber, Self::RockTerrain, Self::WaterRiparian,
        Self::SkinOrganic, Self::FungiMycelium, Self::ManufacturedPainted, Self::BrushedMetal,
        Self::GlassDielectric, Self::IridescentChitinPlumage, Self::ArchitecturalInterior, Self::NightEmissive,
    ];

    pub fn parse_preset(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "auto" => Ok(Self::Auto),
            "foliage_botanical" | "foliagebotanical" | "foliage" | "botanical" => Ok(Self::FoliageBotanical),
            "bark_timber" | "barktimber" | "bark" | "timber" | "wood" => Ok(Self::BarkTimber),
            "rock_terrain" | "rockterrain" | "rock" | "terrain" | "granite" => Ok(Self::RockTerrain),
            "water_riparian" | "waterriparian" | "water" | "riparian" => Ok(Self::WaterRiparian),
            "skin_organic" | "skinorganic" | "skin" | "organic" => Ok(Self::SkinOrganic),
            "fungi_mycelium" | "fungimycelium" | "fungi" | "fungus" | "mushroom" | "mycelium" | "sporocarp" => Ok(Self::FungiMycelium),
            "manufactured_painted" | "manufacturedpainted" | "manufactured" | "painted" | "paint" => Ok(Self::ManufacturedPainted),
            "brushed_metal" | "brushedmetal" | "metal" => Ok(Self::BrushedMetal),
            "glass_dielectric" | "glassdielectric" | "glass" | "dielectric" => Ok(Self::GlassDielectric),
            "iridescent_chitin_plumage" | "iridescentchitinplumage" | "iridescent" | "chitin" | "plumage" => Ok(Self::IridescentChitinPlumage),
            "architectural_interior" | "architecturalinterior" | "architectural" | "interior" => Ok(Self::ArchitecturalInterior),
            "night_emissive" | "nightemissive" | "night" | "emissive" => Ok(Self::NightEmissive),
            other => Err(format!("Unknown realism preset '{other}'. Expected auto or a valid RealismArchetype slug.")),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::FoliageBotanical => "foliage_botanical",
            Self::BarkTimber => "bark_timber",
            Self::RockTerrain => "rock_terrain",
            Self::WaterRiparian => "water_riparian",
            Self::SkinOrganic => "skin_organic",
            Self::FungiMycelium => "fungi_mycelium",
            Self::ManufacturedPainted => "manufactured_painted",
            Self::BrushedMetal => "brushed_metal",
            Self::GlassDielectric => "glass_dielectric",
            Self::IridescentChitinPlumage => "iridescent_chitin_plumage",
            Self::ArchitecturalInterior => "architectural_interior",
            Self::NightEmissive => "night_emissive",
        }
    }
}

const MADE_WORLD_TOKENS: &[&str] = &[
    "truck", "cab", "chassis", "wagon", "ute", "tram", "bus", "4x4", "6x4", "bev",
    "trailer", "van", "tray", "tyre", "tire", "windscreen", "glazing", "solar",
    "car", "vehicle", "sedan", "hull", "enamel", "paint",
];

const GLASS_TOKENS: &[&str] = &["glass", "glazing", "windscreen", "lens", "crystal", "ice"];
const METAL_TOKENS: &[&str] = &["metal", "steel", "brass", "copper", "aluminum", "iron"];

fn has_any_token(tokens: &[&str], words: &[&str]) -> bool {
    tokens.iter().any(|tok| {
        words.iter().any(|w| {
            *tok == *w || (w.len() >= 3 && tok.strip_suffix('s') == Some(*w))
        })
    })
}

/// True when a material's optical RGB/roughness matches opaque bark/timber (not foliage).
pub(crate) fn is_bark_rgb(mat: &MaterialRecord) -> bool {
    let [r, g, b, _] = mat.base_color;
    let is_legacy_white = mat.base_color.iter().take(3).all(|&c| (c - 1.0).abs() < 1e-4);
    let is_neutral = !is_legacy_white && (r - g).abs() < 0.03 && (g - b).abs() < 0.03;
    mat.opacity_mode == OpacityMode::Opaque
        && (r > g * 1.15 || is_neutral)
        && !is_green_foliage_rgb(mat)
        && mat.roughness >= 0.72
        && mat.metallic < 0.25
}

/// True when a material has a clear green-dominant botanical tint.
pub(crate) fn is_green_foliage_rgb(mat: &MaterialRecord) -> bool {
    let [r, g, b, _] = mat.base_color;
    g > r * 1.08 && g > b * 1.08
}

/// True when a material looks like dark-blue glossy automotive/architectural glazing.
fn is_dark_glossy_glass(mat: &MaterialRecord) -> bool {
    let [r, g, b, _] = mat.base_color;
    mat.roughness < 0.25 && mat.metallic < 0.25 && r < 0.08 && g < 0.14 && b < 0.20 && b > r * 1.20 && b > g * 1.05
}

/// Deterministic 64-bit seed derived from archetype + quantized optical parameters (1/4096 step),
/// independent of `mat.id` so identical materials produce identical procedural DAGs and hit CAS.
pub fn canonical_dag_seed(arch: RealismArchetype, mat: &MaterialRecord) -> u64 {
    #[inline]
    fn q(v: f32) -> i64 {
        if v.is_finite() { (v.clamp(-1e6, 1e6) * 4096.0).round() as i64 } else { i64::MIN }
    }
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for &b in bytes {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    feed(arch.as_str().as_bytes());
    feed(&[mat.shading_model as u8, mat.opacity_mode as u8, u8::from(mat.thin_walled)]);
    for f in [
        mat.base_color[0], mat.base_color[1], mat.base_color[2], mat.base_color[3],
        mat.metallic, mat.roughness, mat.specular, mat.alpha_cutoff,
        mat.clearcoat_weight, mat.clearcoat_roughness, mat.subsurface_weight,
        mat.anisotropy_strength, mat.transmission_weight, mat.ior,
        mat.thin_film_nm, mat.height_scale,
    ] {
        feed(&q(f).to_le_bytes());
    }
    h
}

/// Deterministically infer a [`RealismArchetype`] from explicit hint, URI/slug tokens, and PBR properties.
pub fn infer_archetype(hint: RealismArchetype, entity_uri_or_slug: &str, mat: &MaterialRecord) -> RealismArchetype {
    if hint != RealismArchetype::Auto {
        return hint;
    }
    let lower = entity_uri_or_slug.to_ascii_lowercase();
    let tokens: Vec<&str> = lower.split(|c: char| !c.is_ascii_alphanumeric()).filter(|s| !s.is_empty()).collect();

    let is_made_world = has_any_token(&tokens, MADE_WORLD_TOKENS);
    let is_metal_slug = has_any_token(&tokens, METAL_TOKENS);

    if is_made_world {
        if mat.transmission_weight > 0.25 { return RealismArchetype::GlassDielectric; }
        if mat.emissive.iter().any(|&c| c > 0.5) { return RealismArchetype::NightEmissive; }
        if mat.metallic > 0.55 { return RealismArchetype::BrushedMetal; }
        if has_any_token(&tokens, GLASS_TOKENS) || is_dark_glossy_glass(mat) {
            return RealismArchetype::GlassDielectric;
        }
        return RealismArchetype::ManufacturedPainted;
    }

    const FUNGI_TOKENS: &[&str] = &[
        "fungi", "fungus", "mushroom", "mycelium", "sporocarp", "toadstool", "polypore", "conk",
        "agaricus", "amanita", "armillaria", "boletus", "cantharellus", "clathrus", "coprinus",
        "cordyceps", "cortinarius", "fomes", "ganoderma", "geastrum", "hericium", "hygrocybe",
        "lactarius", "laetiporus", "lepiota", "lycoperdon", "macrolepiota", "marasmius", "morchella",
        "mycena", "omphalotus", "panellus", "peziza", "phallus", "piptoporus", "pleurotus",
        "polyporus", "psilocybe", "ramaria", "russula", "schizophyllum", "scleroderma", "suillus",
        "trametes", "tremella", "tricholoma", "tuber", "xylaria",
    ];
    if has_any_token(&tokens, FUNGI_TOKENS)
        || (!is_metal_slug && has_any_token(&tokens, &["bracket"]))
    {
        return RealismArchetype::FungiMycelium;
    }

    const RULES: &[(&[&str], RealismArchetype)] = &[
        (&["lamp", "neon", "emissive", "lantern", "fire"], RealismArchetype::NightEmissive),
        (GLASS_TOKENS, RealismArchetype::GlassDielectric),
        (&["beetle", "wing", "feather", "plumage", "chitin", "opal"], RealismArchetype::IridescentChitinPlumage),
        // Botanical and bark/wood tokens precede water/river so e.g. "river-red-gum" never classifies as WaterRiparian.
        (&["bark", "wood", "timber", "trunk", "log", "firewood"], RealismArchetype::BarkTimber),
        (&[
            "leaf", "leaves", "foliage", "eucalypt", "eucalyptus", "gum", "gumtree", "corymbia",
            "flora", "grass", "moss", "fern", "lichen", "bryophyte", "sphagnum", "usnea",
            "oak", "acacia", "banksia", "pine", "tree",
        ], RealismArchetype::FoliageBotanical),
        (&["water", "river", "lake", "ocean", "stream", "pond", "kelp", "seaweed", "macrocystis"], RealismArchetype::WaterRiparian),
        (&["skin", "dermis", "organ", "fauna", "muscle", "petal"], RealismArchetype::SkinOrganic),
        (&["rock", "cliff", "granite", "terrain", "soil", "stone", "sand"], RealismArchetype::RockTerrain),
        (METAL_TOKENS, RealismArchetype::BrushedMetal),
        (&["interior", "room", "hall", "plaster", "brick"], RealismArchetype::ArchitecturalInterior),
        (MADE_WORLD_TOKENS, RealismArchetype::ManufacturedPainted),
    ];
    for &(words, arch) in RULES {
        if has_any_token(&tokens, words) {
            if arch == RealismArchetype::FoliageBotanical && is_bark_rgb(mat) {
                return RealismArchetype::BarkTimber;
            }
            return arch;
        }
    }
    if mat.transmission_weight > 0.25 { return RealismArchetype::GlassDielectric; }
    if mat.emissive.iter().any(|&c| c > 0.5) { return RealismArchetype::NightEmissive; }
    if mat.metallic > 0.55 { return RealismArchetype::BrushedMetal; }
    if is_dark_glossy_glass(mat) { return RealismArchetype::GlassDielectric; }
    let [r, g, b, _] = mat.base_color;
    let is_neutral = (r - g).abs() < 0.03 && (g - b).abs() < 0.03;
    if !is_neutral {
        if g > r * 1.15 && g > b * 1.15 { return RealismArchetype::FoliageBotanical; }
        if b > r * 1.20 && b > g * 1.05 && mat.roughness < 0.25 { return RealismArchetype::WaterRiparian; }
        if r > 0.35 && r > g * 1.20 && g > b * 1.08 && (0.40..=0.78).contains(&mat.roughness) { return RealismArchetype::SkinOrganic; }
        if r > g * 1.15 && g > b * 1.15 && mat.roughness >= 0.72 { return RealismArchetype::BarkTimber; }
    }
    RealismArchetype::ManufacturedPainted
}

/// Catalog metadata for one automated realism or cinematography technique.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RealismTechniqueSpec {
    pub id: u8,
    pub slug: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub classic_term_12: Option<u8>,
    pub pipeline_owner: &'static str,
    pub default_enabled: bool,
    pub summary: &'static str,
}

fn spec(
    id: u8, slug: &'static str, name: &'static str, category: &'static str,
    classic_term_12: Option<u8>, pipeline_owner: &'static str, summary: &'static str,
) -> RealismTechniqueSpec {
    RealismTechniqueSpec { id, slug, name, category, classic_term_12, pipeline_owner, default_enabled: true, summary }
}

/// Returns all 36 automated realism techniques (12 classic + 16 SOTA + 5 sclerophyll + 3 biosphere guild techniques).
pub fn technique_catalog() -> Vec<RealismTechniqueSpec> {
    vec![
        spec(1, "procedural_noise", "Procedural Noise (fBm / Voronoi)", "surface", Some(1), "asset-production-vibe::svt_dag_cook", "Seamless toroidal fBm, Voronoi, and brick height fields baked into resolution-independent DAG masters."),
        spec(2, "normal_mapping", "Tangent-Space Normal Mapping", "surface", Some(2), "asset-production-vibe::svt_dag_cook", "OpenGL tangent-space normal maps with height packed in alpha across full KTX2 mip pyramids."),
        spec(3, "roughness_map", "Roughness Microfacet Map", "surface", Some(3), "asset-production-vibe::svt_dag_cook", "Spatially varying perceptual roughness packed into ORM green channel to break up uniform plastic glare."),
        spec(4, "ambient_occlusion", "Micro-Surface Ambient Occlusion", "surface", Some(4), "asset-production-vibe::svt_dag_cook", "Crevice darkening packed into ORM red channel coupled to procedural height valleys."),
        spec(5, "soft_directional_shadows", "Soft Directional Shadows", "lighting", Some(5), "etalon-render::shadows", "Cascaded PCSS directional shadows with contact-hardening penumbra filtering."),
        spec(6, "subsurface_scattering", "Subsurface Scattering (BSSRDF)", "optical", Some(6), "container_10d::material_mat5", "Dual-lobe chromatic BSSRDF radii and Henyey-Greenstein phase anisotropy for leaves, bark, petals, and skin."),
        spec(7, "planar_reflection_hiz_ssr", "Planar Reflection & Hi-Z SSR", "lighting", Some(7), "etalon-render::reflections", "Hybrid planar water/glass mirror pass paired with hierarchical-Z screen-space reflection tracing."),
        spec(8, "water_caustics", "Water Caustics & Refraction", "optical", Some(8), "etalon-render::water", "Snell-refracted underwater light focusing projected onto riverbed and shoreline geometry."),
        spec(9, "fresnel_rim_light", "Fresnel Rim Lighting", "optical", Some(9), "etalon-render::pbr", "Energy-conserving Schlick Fresnel grazing reflectance driven by dielectric/metal IOR."),
        spec(10, "volumetric_fog", "Volumetric Fog & Scattering", "atmosphere", Some(10), "etalon-render::atmosphere", "Froxel height fog with Mie/Rayleigh phase anisotropy and shadowed god-ray integration."),
        spec(11, "emissive_bloom", "HDR Emissive Bloom", "post", Some(11), "etalon-render::post", "Energy-preserving Dual-Kawase HDR bloom pyramid triggered above configurable EV threshold."),
        spec(12, "agx_tone_mapping", "CIE 1931 XYZ -> Rec.2020 -> AgX Tone Mapping", "post", Some(12), "etalon-render::color", "CIE 1931 XYZ -> Rec.2020 -> AgX replaces ACES to avoid red->orange and blue->purple hue skew on saturated primaries."),
        spec(13, "world_scale_triplanar_txvr", "World-Scale Triplanar UVs + TXVR", "surface", None, "hmc_toc_metadata::seal_10d_txvr_hints", "Metric box-planar/triplanar mapping with sealed TXVR (0x0412) texel density and alpha-coverage hints."),
        spec(14, "pom_height_mapping", "POM Height Mapping (normal_alpha_height)", "surface", None, "container_10d::material_mat5", "Parallax Occlusion Mapping driven by linear height packed in normal_map.a with MAT5_FLAG_NORMAL_ALPHA_HEIGHT."),
        spec(15, "clearcoat_wetness_varnish", "Clearcoat & Wetness Varnish", "optical", None, "container_10d::material_mat5", "Secondary dielectric clearcoat GGX lobe for automotive enamel, wet stone, dew, and varnish."),
        spec(16, "sggx_microflake_sheen", "SGGX Microflake Velvet / Botanical Sheen", "optical", None, "container_10d::material_mat5", "Charlie/SGGX grazing retroreflection fuzz for botanical leaves, bark moss, textiles, and dermis."),
        spec(17, "anisotropic_microfacet", "Anisotropic Microfacet Highlight", "optical", None, "container_10d::material_mat5", "Directional GGX tangent/bitangent elongation for brushed alloys, satin wood grain, and plumage."),
        spec(18, "thin_film_iridescence", "Thin-Film Iridescence", "optical", None, "container_10d::material_mat5", "Nanometre-scale optical interference shifts for beetle chitin, feathers, opal, and oil films."),
        spec(19, "beer_lambert_absorption", "Beer-Lambert Volume Absorption", "optical", None, "container_10d::material_mat5", "Exponential RGB attenuation over metric path depth in water, glass, ice, and resins."),
        spec(20, "mm64_radiative_thermal", "MM64 (.emf <-> .m64) Radiative-Thermal Coupling", "physics", None, "container_10d::material_m64_emf", "Energy-conserving 8-band rho+tau+alpha=1 and Kirchhoff LWIR emissivity sidecar coupled to Matter64 thermodynamics."),
        spec(21, "sky_ibl_ggx_multiscatter", "Split-Sum Sky IBL + GGX Multi-Scatter", "lighting", None, "etalon-render::ibl", "Directional cubemap Sky IBL with Kulla-Conty GGX multi-scattering energy compensation."),
        spec(22, "clustered_lights_ltc", "Clustered Multi-Light + LTC Area Lights", "lighting", None, "etalon-render::lights", "3D frustum-clustered local lights paired with Linearly Transformed Cosine polygonal area emitters."),
        spec(23, "ddgi_ray_query_bvh", "DDGI Probes + Hardware RAY_QUERY BVH Ladder", "lighting", None, "etalon-render::gi", "Dynamic diffuse GI irradiance probes delivering indirect color bleed backed by RAY_QUERY BVH traversal."),
        spec(24, "correlated_wind_motion", "6-Coupling Correlated Wind & Secondary Motion", "kinetics", None, "etalon-render::correlated_wind", "Spatially correlated gusts coupling sway, flutter, convective heat loss, and latent evaporation."),
        spec(25, "mshl_v2_holo_lods", "Watertight MSHL v2 / HOLO 0x0306 LODs", "geometry", None, "container_10d::holographic_phase_section", "Continuous scale-space harmonic LODs inside HOLO 0x0306 with watertight MSHL v2 meshlet cuts."),
        spec(26, "horplus_reverse_z_ev100", "Hor+ 6-DOF Camera + Reverse-Z + EV100", "camera", None, "etalon-render::camera", "Physical 6-DOF Hor+ projection, Reverse-Z infinite far plane, and luminance-adapted EV100 auto-exposure."),
        spec(27, "taa_cas_specular_aa", "Catmull-Rom 5-Tap TAA + CAS + Specular AA", "post", None, "etalon-render::aa", "History-clamped 5-tap Catmull-Rom TAA, Contrast Adaptive Sharpening, geometric specular AA, and alpha-coverage mips."),
        spec(28, "blue_noise_harding_guard", "Blue-Noise Dithering + OUT-05 Harding Guard", "post", None, "etalon-render::safety", "Triangular blue-noise debanding paired with ITU-R BT.1702 < 3.0 Hz Harding photosensitive flash guard."),
        spec(29, "alpha_cutout_sprig_dilation", "Alpha-Cutout Sprig Mask & RGB Border Dilation", "foliage", None, "auto_realism::sclerophyll", "Alpha-cutout sprig mask (cutoff ~0.42), alpha-coverage mips, and BFS RGB border dilation removing dark mip fringes."),
        spec(30, "double_sided_isobilateral_foliage", "Double-Sided Isobilateral Two-Face Foliage", "foliage", None, "auto_realism::sclerophyll", "Double-sided thin-walled rendering with glaucous matte roughness and isobilateral chlorophyll SSS/sheen."),
        spec(31, "spherical_blended_cluster_normals", "Spherical-Blended Canopy Cluster Normals", "foliage", None, "auto_realism::sclerophyll", "Blends outward canopy-cluster spherical normals with local leaf-card face normals for smooth volumetric crown shading."),
        spec(32, "four_freq_euler_bernoulli_wind", "4-Freq Petiole/Branchlet Euler-Bernoulli Wind", "kinetics", None, "auto_realism::sclerophyll", "4-frequency hierarchical trunk, branch, branchlet, and petiole Euler-Bernoulli wind with pendulous leaf flutter."),
        spec(33, "australian_sclerophyll_guard", "Australian Sclerophyll Anti-Sweetgum Guard", "taxonomy", None, "auto_realism::sclerophyll", "10 Australian bark guilds and heteroblastic leaf phases blocking Liquidambar styraciflua star-lobed dome defaults."),
        spec(34, "dorsiventral_senescence_foliar_optics", "Dorsiventral Leaf Optics & Seasonal Senescence", "foliage", None, "auto_realism::biosphere_guilds", "Distinct broadleaf, rainforest drip-tip, conifer needle, fern pinna, and monocot blade optics with seasonal senescence shifts."),
        spec(35, "mycological_chitin_bssrdf_bioluminescence", "Mycological Chitin-Glucan BSSRDF, Hymenophore Anisotropy & Bioluminescence", "mycology", None, "auto_realism::biosphere_guilds", "Solid chitin-glucan sporocarp warm amber BSSRDF, gill anisotropy, polypore vs viscid clearcoat, and optional 525 nm luciferin glow."),
        spec(36, "poikilohydric_bryophyte_lichen_kelp_regimes", "Poikilohydric Bryophyte/Lichen & Buoyant Kelp/Succulent Regimes", "biosphere", None, "auto_realism::biosphere_guilds", "Non-cutout cushion bryophytes, dry pruinose lichens, solid CAM hydrenchyma succulents, and wet mucilaginous macroalgae."),
    ]
}

/// Complete default cinematography, lighting, GI, camera, AgX, and safety rig recommendation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneCinematographyRig {
    pub schema: String, pub archetype: RealismArchetype, pub density_tier: String,
    pub techniques_active: usize, pub color_pipeline: String,
    pub sun_elevation_deg: f32, pub sun_azimuth_deg: f32, pub sun_irradiance_w_m2: f32,
    pub shadow_cascades: u32, pub pcss_softness_rad: f32, pub sky_ibl_intensity: f32,
    pub ggx_multiscatter_enabled: bool, pub clustered_lights_max: u32,
    pub ltc_area_lights_enabled: bool, pub ddgi_probe_spacing_m: f32,
    pub ray_query_bvh_enabled: bool, pub ssr_hiz_enabled: bool, pub water_caustics_enabled: bool,
    pub volumetric_fog_density: f32, pub fog_anisotropy_g: f32,
    pub bloom_threshold_ev: f32, pub bloom_intensity: f32,
    pub wind_speed_m_s: f32, pub wind_couplings: u8,
    pub camera_projection: String, pub vertical_fov_deg: f32, pub exposure_ev100_target: f32,
    pub taa_catmull_rom_cas: bool, pub blue_noise_dither: bool,
    pub harding_flash_guard_hz_max: f32, pub wave_matter_preset: String, pub vibe_snippet: String,
}

/// Build the recommended [`SceneCinematographyRig`] for an archetype and hardware density tier.
pub fn recommend_scene_rig(arch: RealismArchetype, tier: HardwareDensityTier) -> SceneCinematographyRig {
    let resolved = if arch == RealismArchetype::Auto { RealismArchetype::ManufacturedPainted } else { arch };
    let (sun_el, sun_irrad, fog_d, fog_g, bloom_ev, bloom_i, wind, ev100, caustics) = match resolved {
        RealismArchetype::WaterRiparian => (28.0, 920.0, 0.0045, 0.68, 2.2, 0.08, 3.4, 13.8, true),
        RealismArchetype::FoliageBotanical | RealismArchetype::BarkTimber => (32.0, 880.0, 0.0032, 0.62, 2.5, 0.06, 2.8, 13.5, false),
        RealismArchetype::ArchitecturalInterior => (22.0, 420.0, 0.0018, 0.45, 1.8, 0.07, 0.0, 9.5, false),
        RealismArchetype::NightEmissive => (-6.0, 0.0, 0.0065, 0.72, 0.8, 0.22, 1.1, 4.5, false),
        RealismArchetype::RockTerrain => (24.0, 960.0, 0.0024, 0.58, 2.6, 0.05, 4.2, 14.2, false),
        RealismArchetype::SkinOrganic => (35.0, 620.0, 0.0012, 0.50, 2.4, 0.05, 0.6, 11.8, false),
        RealismArchetype::FungiMycelium => (18.0, 340.0, 0.0038, 0.66, 1.4, 0.14, 0.5, 7.8, false),
        RealismArchetype::BrushedMetal | RealismArchetype::GlassDielectric => (38.0, 850.0, 0.0010, 0.48, 2.0, 0.09, 0.4, 12.6, false),
        RealismArchetype::IridescentChitinPlumage => (42.0, 780.0, 0.0014, 0.54, 2.1, 0.08, 1.2, 12.8, false),
        RealismArchetype::ManufacturedPainted | RealismArchetype::Auto => (34.0, 860.0, 0.0015, 0.52, 2.2, 0.07, 1.0, 12.5, false),
    };
    let (cascades, ddgi_spacing, max_lights) = match tier {
        HardwareDensityTier::H0 | HardwareDensityTier::H1 => (2, 4.0, 64),
        HardwareDensityTier::H2 | HardwareDensityTier::H3 => (3, 2.0, 256),
        HardwareDensityTier::H4 | HardwareDensityTier::H5 | HardwareDensityTier::H6 => (4, 1.0, 1024),
    };
    let preset = wave_matter_preset_name(resolved);
    let vibe_snippet = format!(
        "let rig = {{ archetype: \"{}\", tier: \"{}\", color: \"XYZ->Rec2020->AgX\", sun_elevation_deg: {sun_el}, shadow_cascades: {cascades}, ddgi_spacing_m: {ddgi_spacing}, fog_density: {fog_d}, wind_m_s: {wind}, ev100: {ev100}, harding_max_hz: 3.0, mm64_preset: \"{preset}\" }};",
        resolved.as_str(), tier.as_str()
    );
    SceneCinematographyRig {
        schema: "qualia.synth.auto-realism.rig/v1".into(),
        archetype: resolved,
        density_tier: tier.as_str().into(),
        techniques_active: technique_catalog().len(),
        color_pipeline: "CIE 1931 XYZ -> Rec.2020 -> AgX (replaces ACES to avoid red->orange / blue->purple hue skew)".into(),
        sun_elevation_deg: sun_el, sun_azimuth_deg: 218.0, sun_irradiance_w_m2: sun_irrad,
        shadow_cascades: cascades, pcss_softness_rad: 0.0092,
        sky_ibl_intensity: if resolved == RealismArchetype::NightEmissive { 0.18 } else { 1.0 },
        ggx_multiscatter_enabled: true, clustered_lights_max: max_lights, ltc_area_lights_enabled: true,
        ddgi_probe_spacing_m: ddgi_spacing, ray_query_bvh_enabled: tier >= HardwareDensityTier::H2,
        ssr_hiz_enabled: true, water_caustics_enabled: caustics,
        volumetric_fog_density: fog_d, fog_anisotropy_g: fog_g,
        bloom_threshold_ev: bloom_ev, bloom_intensity: bloom_i,
        wind_speed_m_s: wind, wind_couplings: 6,
        camera_projection: "Hor+ 6-DOF Reverse-Z infinite".into(),
        vertical_fov_deg: 46.0, exposure_ev100_target: ev100,
        taa_catmull_rom_cas: true, blue_noise_dither: true,
        harding_flash_guard_hz_max: 3.0, wave_matter_preset: preset.into(), vibe_snippet,
    }
}

/// Non-destructively fill only unauthored/default `MAT5` optical parameters.
/// Explicit author overrides are never clobbered.
pub fn apply_archetype_mat5_defaults(arch: RealismArchetype, mat: &mut MaterialRecord) -> Vec<String> {
    let mut f = Vec::new();
    let z = |d: &mut f32, v: f32, n: &str, o: &mut Vec<String>| { if *d == 0.0 && v != 0.0 { *d = v; o.push(n.into()); } };
    let d = |p: &mut f32, def: f32, v: f32, n: &str, o: &mut Vec<String>| { if (*p - def).abs() <= 1e-6 && (v - def).abs() > 1e-6 { *p = v; o.push(n.into()); } };
    let c = |p: &mut [f32; 3], def: [f32; 3], v: [f32; 3], n: &str, o: &mut Vec<String>| {
        if (0..3).all(|i| (p[i] - def[i]).abs() <= 1e-6) && (0..3).any(|i| (v[i] - def[i]).abs() > 1e-6) { *p = v; o.push(n.into()); }
    };
    let (sss, wht, z3) = ([1.0, 0.2, 0.1], [1.0, 1.0, 1.0], [0.0, 0.0, 0.0]);
    match arch {
        RealismArchetype::FoliageBotanical => {
            z(&mut mat.subsurface_weight, 0.55, "subsurface_weight", &mut f); c(&mut mat.subsurface_radius_rgb, sss, [0.45, 0.85, 0.20], "subsurface_radius_rgb", &mut f);
            z(&mut mat.subsurface_anisotropy, 0.35, "subsurface_anisotropy", &mut f); c(&mut mat.sheen_color, z3, [0.18, 0.26, 0.12], "sheen_color", &mut f);
            d(&mut mat.sheen_roughness, 0.5, 0.62, "sheen_roughness", &mut f); d(&mut mat.ior, 1.5, 1.42, "ior", &mut f);
            z(&mut mat.detail_scale_m, 0.12, "detail_scale_m", &mut f); z(&mut mat.detail_normal_strength, 0.45, "detail_normal_strength", &mut f); z(&mut mat.detail_roughness_strength, 0.18, "detail_roughness_strength", &mut f);
        }
        RealismArchetype::BarkTimber => {
            z(&mut mat.height_scale, 0.045, "height_scale", &mut f); c(&mut mat.sheen_color, z3, [0.14, 0.12, 0.10], "sheen_color", &mut f);
            d(&mut mat.sheen_roughness, 0.5, 0.78, "sheen_roughness", &mut f); z(&mut mat.anisotropy_strength, 0.22, "anisotropy_strength", &mut f);
            d(&mut mat.ior, 1.5, 1.48, "ior", &mut f); z(&mut mat.detail_scale_m, 0.22, "detail_scale_m", &mut f);
            z(&mut mat.detail_normal_strength, 0.85, "detail_normal_strength", &mut f); z(&mut mat.detail_roughness_strength, 0.24, "detail_roughness_strength", &mut f);
        }
        RealismArchetype::RockTerrain => {
            z(&mut mat.height_scale, 0.06, "height_scale", &mut f); d(&mut mat.ior, 1.5, 1.55, "ior", &mut f);
            z(&mut mat.detail_scale_m, 0.40, "detail_scale_m", &mut f); z(&mut mat.detail_normal_strength, 0.90, "detail_normal_strength", &mut f); z(&mut mat.detail_roughness_strength, 0.22, "detail_roughness_strength", &mut f);
        }
        RealismArchetype::WaterRiparian => {
            z(&mut mat.transmission_weight, 0.92, "transmission_weight", &mut f); d(&mut mat.ior, 1.5, 1.333, "ior", &mut f);
            c(&mut mat.attenuation_color, wht, [0.22, 0.62, 0.68], "attenuation_color", &mut f); z(&mut mat.attenuation_distance, 3.2, "attenuation_distance", &mut f);
            z(&mut mat.clearcoat_weight, 0.35, "clearcoat_weight", &mut f); z(&mut mat.clearcoat_roughness, 0.04, "clearcoat_roughness", &mut f);
            d(&mut mat.clearcoat_ior, 1.5, 1.333, "clearcoat_ior", &mut f); z(&mut mat.detail_scale_m, 0.35, "detail_scale_m", &mut f); z(&mut mat.detail_normal_strength, 0.35, "detail_normal_strength", &mut f);
        }
        RealismArchetype::SkinOrganic => {
            z(&mut mat.subsurface_weight, 0.65, "subsurface_weight", &mut f); z(&mut mat.subsurface_anisotropy, 0.25, "subsurface_anisotropy", &mut f);
            c(&mut mat.sheen_color, z3, [0.25, 0.18, 0.16], "sheen_color", &mut f); d(&mut mat.sheen_roughness, 0.5, 0.68, "sheen_roughness", &mut f);
            d(&mut mat.ior, 1.5, 1.40, "ior", &mut f); z(&mut mat.detail_scale_m, 0.03, "detail_scale_m", &mut f);
            z(&mut mat.detail_normal_strength, 0.28, "detail_normal_strength", &mut f); z(&mut mat.detail_roughness_strength, 0.14, "detail_roughness_strength", &mut f);
        }
        RealismArchetype::FungiMycelium => {
            z(&mut mat.subsurface_weight, 0.62, "subsurface_weight", &mut f); c(&mut mat.subsurface_radius_rgb, sss, [0.92, 0.68, 0.45], "subsurface_radius_rgb", &mut f);
            z(&mut mat.anisotropy_strength, 0.52, "anisotropy_strength", &mut f); z(&mut mat.clearcoat_weight, 0.72, "clearcoat_weight", &mut f);
            z(&mut mat.clearcoat_roughness, 0.09, "clearcoat_roughness", &mut f); c(&mut mat.sheen_color, z3, [0.22, 0.18, 0.14], "sheen_color", &mut f);
            d(&mut mat.sheen_roughness, 0.5, 0.55, "sheen_roughness", &mut f); d(&mut mat.ior, 1.5, 1.46, "ior", &mut f);
            z(&mut mat.detail_scale_m, 0.05, "detail_scale_m", &mut f); z(&mut mat.detail_normal_strength, 0.36, "detail_normal_strength", &mut f); z(&mut mat.detail_roughness_strength, 0.16, "detail_roughness_strength", &mut f);
        }
        RealismArchetype::ManufacturedPainted | RealismArchetype::Auto => {
            z(&mut mat.clearcoat_weight, 0.85, "clearcoat_weight", &mut f); z(&mut mat.clearcoat_roughness, 0.08, "clearcoat_roughness", &mut f);
            d(&mut mat.clearcoat_ior, 1.5, 1.56, "clearcoat_ior", &mut f); z(&mut mat.detail_scale_m, 0.18, "detail_scale_m", &mut f);
            z(&mut mat.detail_normal_strength, 0.14, "detail_normal_strength", &mut f); z(&mut mat.detail_roughness_strength, 0.08, "detail_roughness_strength", &mut f);
        }
        RealismArchetype::BrushedMetal => {
            z(&mut mat.anisotropy_strength, 0.65, "anisotropy_strength", &mut f); z(&mut mat.detail_scale_m, 0.08, "detail_scale_m", &mut f);
            z(&mut mat.detail_normal_strength, 0.30, "detail_normal_strength", &mut f); z(&mut mat.detail_roughness_strength, 0.16, "detail_roughness_strength", &mut f);
        }
        RealismArchetype::GlassDielectric => {
            z(&mut mat.transmission_weight, 0.94, "transmission_weight", &mut f); d(&mut mat.ior, 1.5, 1.52, "ior", &mut f);
            c(&mut mat.attenuation_color, wht, [0.88, 0.96, 0.94], "attenuation_color", &mut f); z(&mut mat.attenuation_distance, 0.85, "attenuation_distance", &mut f);
            z(&mut mat.clearcoat_weight, 0.25, "clearcoat_weight", &mut f); z(&mut mat.clearcoat_roughness, 0.02, "clearcoat_roughness", &mut f);
        }
        RealismArchetype::IridescentChitinPlumage => {
            z(&mut mat.thin_film_nm, 420.0, "thin_film_nm", &mut f); z(&mut mat.clearcoat_weight, 0.72, "clearcoat_weight", &mut f);
            z(&mut mat.clearcoat_roughness, 0.12, "clearcoat_roughness", &mut f); z(&mut mat.anisotropy_strength, 0.45, "anisotropy_strength", &mut f);
            c(&mut mat.sheen_color, z3, [0.22, 0.42, 0.38], "sheen_color", &mut f); z(&mut mat.detail_scale_m, 0.04, "detail_scale_m", &mut f); z(&mut mat.detail_normal_strength, 0.32, "detail_normal_strength", &mut f);
        }
        RealismArchetype::ArchitecturalInterior => {
            z(&mut mat.height_scale, 0.032, "height_scale", &mut f); z(&mut mat.detail_scale_m, 0.50, "detail_scale_m", &mut f);
            z(&mut mat.detail_normal_strength, 0.55, "detail_normal_strength", &mut f); z(&mut mat.detail_roughness_strength, 0.18, "detail_roughness_strength", &mut f);
        }
        RealismArchetype::NightEmissive => {
            z(&mut mat.clearcoat_weight, 0.40, "clearcoat_weight", &mut f); z(&mut mat.clearcoat_roughness, 0.10, "clearcoat_roughness", &mut f);
            z(&mut mat.detail_scale_m, 0.10, "detail_scale_m", &mut f); z(&mut mat.detail_normal_strength, 0.15, "detail_normal_strength", &mut f);
        }
    }
    f
}

/// Maps each archetype to a verified `etalon_render::spectral::matter64_emf::WaveMatterPreset::by_name` slug.
pub fn wave_matter_preset_name(arch: RealismArchetype) -> &'static str {
    match arch {
        RealismArchetype::FoliageBotanical | RealismArchetype::SkinOrganic => "foliage_leaf",
        RealismArchetype::FungiMycelium => "fungal_chitin_sporocarp",
        RealismArchetype::BarkTimber => "eucalypt_bark",
        RealismArchetype::RockTerrain | RealismArchetype::ArchitecturalInterior => "granite_rock",
        RealismArchetype::WaterRiparian | RealismArchetype::GlassDielectric => "liquid_water_interior",
        RealismArchetype::IridescentChitinPlumage | RealismArchetype::NightEmissive => "carbon_black_enamel_panel",
        RealismArchetype::ManufacturedPainted | RealismArchetype::BrushedMetal | RealismArchetype::Auto => "titanium_white_enamel_panel",
    }
}

fn node(id: &str, op: &str, params: Vec<(&str, JsonValue)>, inputs: Vec<&str>) -> DagNodeSpec {
    DagNodeSpec {
        id: id.to_string(),
        op: op.to_string(),
        params: params.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
        inputs: inputs.into_iter().map(str::to_string).collect(),
    }
}

/// Build a canonical, validated procedural `MaterialDagRecipe` tailored to `arch` and `mat`.
pub fn build_procedural_dag_recipe(arch: RealismArchetype, mat: &MaterialRecord, seed: u64) -> Result<MaterialDagRecipe, String> {
    let (fbm_scale, octaves, cell_scale, normal_i, ao_floor, r_lo, r_hi, fallback_rgb) = match arch {
        RealismArchetype::FoliageBotanical => (6.0, 6.0, 12.0, 2.2, 0.55, 0.36, 0.62, [0.16, 0.34, 0.12]),
        RealismArchetype::BarkTimber => (4.0, 7.0, 8.0, 4.8, 0.38, 0.72, 0.96, [0.28, 0.21, 0.15]),
        RealismArchetype::RockTerrain => (5.0, 7.0, 10.0, 5.2, 0.42, 0.68, 0.94, [0.36, 0.34, 0.31]),
        RealismArchetype::WaterRiparian => (4.0, 5.0, 8.0, 1.4, 0.90, 0.02, 0.10, [0.06, 0.24, 0.32]),
        RealismArchetype::SkinOrganic => (8.0, 5.0, 18.0, 1.6, 0.68, 0.38, 0.60, [0.64, 0.44, 0.36]),
        RealismArchetype::FungiMycelium => (7.0, 5.0, 14.0, 2.8, 0.62, 0.34, 0.56, [0.76, 0.64, 0.48]),
        RealismArchetype::BrushedMetal => (12.0, 6.0, 24.0, 1.8, 0.78, 0.18, 0.42, [0.72, 0.74, 0.76]),
        RealismArchetype::GlassDielectric => (3.0, 3.0, 6.0, 0.6, 0.94, 0.02, 0.08, [0.85, 0.93, 0.92]),
        RealismArchetype::IridescentChitinPlumage => (9.0, 6.0, 20.0, 2.6, 0.64, 0.18, 0.40, [0.10, 0.22, 0.20]),
        RealismArchetype::ArchitecturalInterior => (4.0, 6.0, 8.0, 3.8, 0.46, 0.64, 0.90, [0.58, 0.54, 0.49]),
        RealismArchetype::NightEmissive => (6.0, 4.0, 10.0, 1.2, 0.80, 0.16, 0.38, [0.18, 0.16, 0.15]),
        RealismArchetype::ManufacturedPainted | RealismArchetype::Auto => (6.0, 5.0, 14.0, 1.1, 0.82, 0.20, 0.42, [0.46, 0.48, 0.52]),
    };
    let is_legacy_white = mat.base_color.iter().take(3).all(|&c| (c - 1.0).abs() < 1e-4);
    let base = if is_legacy_white { fallback_rgb } else { [mat.base_color[0].clamp(0.0, 1.0), mat.base_color[1].clamp(0.0, 1.0), mat.base_color[2].clamp(0.0, 1.0)] };
    let lo = [base[0] * 0.72, base[1] * 0.72, base[2] * 0.72, 1.0];
    let hi = [(base[0] * 1.12).min(1.0), (base[1] * 1.12).min(1.0), (base[2] * 1.12).min(1.0), 1.0];
    let metal = mat.metallic.clamp(0.0, 1.0);
    let second_op = if arch == RealismArchetype::ArchitecturalInterior {
        node("cell_detail", "brick", vec![("rows", json!(4.0)), ("cols", json!(2.0)), ("mortar", json!(0.05))], vec![])
    } else {
        node("cell_detail", "noise_voronoi", vec![("scale", json!(cell_scale))], vec![])
    };
    let height_src = if arch == RealismArchetype::BarkTimber { "bark_grain" } else { "height_mix" };
    let mut nodes = vec![
        node("macro_fbm", "fbm", vec![("scale", json!(fbm_scale)), ("octaves", json!(octaves)), ("persistence", json!(0.55))], vec![]),
        second_op,
        node("height_mix", "blend", vec![("mode", json!("overlay")), ("opacity", json!(0.65))], vec!["macro_fbm", "cell_detail"]),
    ];
    if arch == RealismArchetype::BarkTimber {
        nodes.push(node("bark_grain", "directional_blur", vec![("radius", json!(2.0)), ("angle_deg", json!(90.0))], vec!["height_mix"]));
    }
    nodes.extend([
        node("height_out", "levels", vec![("in_low", json!(0.15)), ("in_high", json!(0.85)), ("gamma", json!(1.0)), ("out_low", json!(0.05)), ("out_high", json!(0.95))], vec![height_src]),
        node("normal_out", "normal", vec![("intensity", json!(normal_i))], vec!["height_out"]),
        node("albedo_base", "gradient_map", vec![("low_color", json!(lo)), ("high_color", json!(hi))], vec!["height_out"]),
        node("ao_out", "levels", vec![("in_low", json!(0.0)), ("in_high", json!(1.0)), ("gamma", json!(1.0)), ("out_low", json!(ao_floor)), ("out_high", json!(1.0))], vec!["height_out"]),
        node("rough_out", "levels", vec![("in_low", json!(0.0)), ("in_high", json!(1.0)), ("gamma", json!(1.0)), ("out_low", json!(r_lo)), ("out_high", json!(r_hi))], vec!["height_out"]),
        node("metal_out", "uniform_color", vec![("color", json!([metal, metal, metal, 1.0]))], vec![]),
        node("ao_rough_tmp", "channels_shuffle", vec![("map", json!("r0,r1,0,1"))], vec!["ao_out", "rough_out"]),
        node("orm_out", "channels_shuffle", vec![("map", json!("r0,g0,r1,1"))], vec!["ao_rough_tmp", "metal_out"]),
    ]);
    let channel_bindings = BTreeMap::from([
        ("albedo".into(), "albedo_base".into()), ("normal".into(), "normal_out".into()),
        ("height".into(), "height_out".into()), ("orm".into(), "orm_out".into()),
    ]);
    let recipe = MaterialDagRecipe {
        schema: MATERIAL_DAG_SCHEMA_V1.to_string(),
        seed: (seed ^ (seed >> 32)) as u32,
        normal_convention: "opengl".to_string(),
        udim_cols: 1, udim_rows: 1, params: BTreeMap::new(), nodes, channel_bindings,
    };
    recipe.validate()?;
    Ok(recipe)
}
