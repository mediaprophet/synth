// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! Comprehensive 11-guild biosphere foliage, flora, fungi, lichen, bryophyte, and macroalgae
//! optical/constitutive guild resolution and non-destructive `MAT5` application.

use crate::auto_realism::sclerophyll::{
    profile_for_guild, resolve_sclerophyll_profile_strict, AustralianSclerophyllProfile,
    SclerophyllBarkGuild,
};
use qualia_core_db::container_10d::{MaterialRecord, OpacityMode};
use serde::{Deserialize, Serialize};

/// Eleven canonical biosphere botanical, mycological, and phycological realism guilds.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BiosphereGuild {
    AustralianSclerophyll,
    TemperateBroadleafDeciduous,
    TropicalRainforestMegaphyll,
    GymnospermConiferCycad,
    PteridophyteFern,
    MonocotGrassBambooPalm,
    SucculentCamXerophyte,
    BryophyteMossLiverwort,
    LichenSymbiosis,
    AquaticMacrophyteKelp,
    FungiMyceliumSporocarp,
}

impl BiosphereGuild {
    pub const ALL: &'static [Self] = &[
        Self::AustralianSclerophyll, Self::TemperateBroadleafDeciduous,
        Self::TropicalRainforestMegaphyll, Self::GymnospermConiferCycad,
        Self::PteridophyteFern, Self::MonocotGrassBambooPalm,
        Self::SucculentCamXerophyte, Self::BryophyteMossLiverwort,
        Self::LichenSymbiosis, Self::AquaticMacrophyteKelp, Self::FungiMyceliumSporocarp,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::AustralianSclerophyll => "australian_sclerophyll",
            Self::TemperateBroadleafDeciduous => "temperate_broadleaf_deciduous",
            Self::TropicalRainforestMegaphyll => "tropical_rainforest_megaphyll",
            Self::GymnospermConiferCycad => "gymnosperm_conifer_cycad",
            Self::PteridophyteFern => "pteridophyte_fern",
            Self::MonocotGrassBambooPalm => "monocot_grass_bamboo_palm",
            Self::SucculentCamXerophyte => "succulent_cam_xerophyte",
            Self::BryophyteMossLiverwort => "bryophyte_moss_liverwort",
            Self::LichenSymbiosis => "lichen_symbiosis",
            Self::AquaticMacrophyteKelp => "aquatic_macrophyte_kelp",
            Self::FungiMyceliumSporocarp => "fungi_mycelium_sporocarp",
        }
    }

    pub fn parse_guild(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "australian_sclerophyll" | "sclerophyll" => Ok(Self::AustralianSclerophyll),
            "temperate_broadleaf_deciduous" | "temperate_broadleaf" | "broadleaf" | "deciduous" => Ok(Self::TemperateBroadleafDeciduous),
            "tropical_rainforest_megaphyll" | "tropical_rainforest" | "rainforest" | "megaphyll" => Ok(Self::TropicalRainforestMegaphyll),
            "gymnosperm_conifer_cycad" | "gymnosperm" | "conifer" | "cycad" => Ok(Self::GymnospermConiferCycad),
            "pteridophyte_fern" | "pteridophyte" | "fern" => Ok(Self::PteridophyteFern),
            "monocot_grass_bamboo_palm" | "monocot" | "grass" | "bamboo" | "palm" => Ok(Self::MonocotGrassBambooPalm),
            "succulent_cam_xerophyte" | "succulent" | "xerophyte" => Ok(Self::SucculentCamXerophyte),
            "bryophyte_moss_liverwort" | "bryophyte" | "moss" | "liverwort" => Ok(Self::BryophyteMossLiverwort),
            "lichen_symbiosis" | "lichen" => Ok(Self::LichenSymbiosis),
            "aquatic_macrophyte_kelp" | "macrophyte" | "kelp" | "macroalgae" | "seaweed" => Ok(Self::AquaticMacrophyteKelp),
            "fungi_mycelium_sporocarp" | "fungi" | "fungus" | "mushroom" | "mycelium" | "sporocarp" => Ok(Self::FungiMyceliumSporocarp),
            other => Err(format!("Unknown biosphere guild '{other}'")),
        }
    }
}

/// Complete optical, geometric, and `MM64` preset specification for a [`BiosphereGuild`].
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BiosphereGuildProfile {
    pub guild: BiosphereGuild,
    pub display_name: &'static str,
    pub mm64_preset: &'static str,
    pub use_alpha_cutout: bool,
    pub alpha_cutoff: f32,
    pub thin_walled: bool,
    pub double_sided: bool,
    pub wind_animated: bool,
    pub base_roughness: f32,
    pub subsurface_weight: f32,
    pub subsurface_radius_rgb: [f32; 3],
    pub sheen_color: [f32; 3],
    pub sheen_roughness: f32,
    pub clearcoat_weight: f32,
    pub clearcoat_roughness: f32,
    pub anisotropy_strength: f32,
    pub ior: f32,
    pub bioluminescent_emissive_rgb: Option<[f32; 3]>,
    pub sclerophyll_profile: Option<AustralianSclerophyllProfile>,
    pub structural_note: &'static str,
}

fn tokens_of(raw: &str) -> Vec<String> {
    raw.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

fn has_tok(tok: &[String], words: &[&str]) -> bool {
    tok.iter().any(|t| words.contains(&t.as_str()))
}

fn has_pair(tok: &[String], a: &str, b: &str) -> bool {
    tok.windows(2).any(|w| w[0] == a && w[1] == b)
}

const FUNGI_TOKENS: &[&str] = &[
    "omphalotus", "mycena", "amanita", "agaricus", "armillaria", "boletus", "cantharellus",
    "clathrus", "coprinus", "cordyceps", "cortinarius", "fomes", "ganoderma", "geastrum",
    "hericium", "hygrocybe", "lactarius", "laetiporus", "lepiota", "lycoperdon", "macrolepiota",
    "marasmius", "morchella", "panellus", "peziza", "phallus", "pleurotus", "piptoporus",
    "polyporus", "psilocybe", "ramaria", "russula", "schizophyllum", "scleroderma", "suillus",
    "trametes", "tremella", "tricholoma", "tuber", "xylaria", "fungus", "fungi", "mushroom",
    "mycelium", "sporocarp", "toadstool", "polypore", "conk", "bracket",
];
const POLYPORE_TOKENS: &[&str] = &[
    "ganoderma", "trametes", "fomes", "piptoporus", "polyporus", "laetiporus", "polypore", "bracket", "conk",
];
const BIOLUM_TOKENS: &[&str] = &[
    "omphalotus", "panellus", "bioluminescent", "luciferin", "chlorophos",
];
const LICHEN_TOKENS: &[&str] = &["usnea", "xanthoria", "cladonia", "parmelia", "lichen"];
const BRYOPHYTE_TOKENS: &[&str] = &[
    "sphagnum", "dawsonia", "polytrichum", "bryum", "marchantia", "ceratodon", "funaria",
    "moss", "liverwort", "bryophyte", "hornwort",
];
const AQUATIC_TOKENS: &[&str] = &[
    "macrocystis", "ecklonia", "durvillaea", "sargassum", "laminaria", "kelp", "seaweed",
    "posidonia", "zostera", "halophila", "seagrass", "nymphaea", "nelumbo", "azolla", "lemna",
    "ulva", "macrophyte",
];
const SUCCULENT_TOKENS: &[&str] = &[
    "carpobrotus", "aloe", "agave", "opuntia", "cactus", "crassula", "euphorbia", "salicornia",
    "succulent", "xerophyte",
];
const FERN_TOKENS: &[&str] = &[
    "dicksonia", "cyathea", "blechnum", "asplenium", "adiantum", "platycerium", "pteridium",
    "polystichum", "osmunda", "marsilea", "fern", "pteridophyte", "fiddlehead",
];
const MONOCOT_TOKENS: &[&str] = &[
    "austrostipa", "themeda", "poa", "lolium", "microlaena", "rytidosperma", "lomandra",
    "doryanthes", "phragmites", "bambusa", "phyllostachys", "archontophoenix", "licuala",
    "livistona", "pandanus", "typha", "grass", "bamboo", "palm", "sedge", "reed", "monocot",
];
const GYMNOSPERM_TOKENS: &[&str] = &[
    "araucaria", "callitris", "wollemia", "pinus", "picea", "sequoia", "cycas", "macrozamia",
    "pine", "spruce", "conifer", "cycad", "gymnosperm",
];
const TROPICAL_TOKENS: &[&str] = &[
    "ficus", "monstera", "philodendron", "heliconia", "musa", "nepenthes", "banana",
    "rainforest", "megaphyll", "epiphyte", "tillandsia",
];
const TEMPERATE_TOKENS: &[&str] = &[
    "quercus", "acer", "fagus", "betula", "liquidambar", "nothofagus", "malus", "salix",
    "oak", "maple", "beech", "birch", "sweetgum", "deciduous", "broadleaf",
];

fn build_profile(guild: BiosphereGuild, tok: &[String], sp: Option<AustralianSclerophyllProfile>) -> BiosphereGuildProfile {
    match guild {
        BiosphereGuild::FungiMyceliumSporocarp => {
            let woody = has_tok(tok, POLYPORE_TOKENS);
            let biolum = has_tok(tok, BIOLUM_TOKENS) || has_pair(tok, "ghost", "fungus");
            BiosphereGuildProfile {
                guild, display_name: "Fungi / Mycelium / Sporocarp",
                mm64_preset: "fungal_chitin_sporocarp",
                use_alpha_cutout: false, alpha_cutoff: 0.5, thin_walled: false,
                double_sided: false, wind_animated: false,
                base_roughness: if woody { 0.84 } else { 0.42 },
                subsurface_weight: 0.62, subsurface_radius_rgb: [0.92, 0.68, 0.45],
                sheen_color: [0.22, 0.18, 0.14], sheen_roughness: 0.55,
                clearcoat_weight: if woody { 0.08 } else { 0.72 },
                clearcoat_roughness: if woody { 0.35 } else { 0.09 },
                anisotropy_strength: 0.52, ior: 1.46,
                bioluminescent_emissive_rgb: biolum.then_some([0.12, 0.86, 0.28]),
                sclerophyll_profile: None,
                structural_note: "Solid volumetric chitin-glucan sporocarp (no alpha cutout or thin-walled foliage flags); anisotropic hymenophore lamellae with warm amber/cream BSSRDF and optional 525 nm luciferin glow.",
            }
        }
        BiosphereGuild::LichenSymbiosis => {
            let p = has_tok(tok, &["usnea", "fruticose", "beard"]);
            BiosphereGuildProfile {
                guild, display_name: "Lichen Symbiosis", mm64_preset: "lichen_bryophyte_thallus",
                use_alpha_cutout: p, alpha_cutoff: 0.42, thin_walled: p, double_sided: p, wind_animated: p,
                base_roughness: 0.86, subsurface_weight: 0.28, subsurface_radius_rgb: [0.58, 0.64, 0.46],
                sheen_color: [0.30, 0.32, 0.28], sheen_roughness: 0.82, clearcoat_weight: 0.0, clearcoat_roughness: 0.0,
                anisotropy_strength: 0.0, ior: 1.44, bioluminescent_emissive_rgb: None, sclerophyll_profile: None,
                structural_note: "Poikilohydric mycobiont-photobiont thallus with high diffuse cortex roughness and dry pruinose sheen.",
            }
        }
        BiosphereGuild::BryophyteMossLiverwort => BiosphereGuildProfile {
            guild, display_name: "Bryophyte / Moss / Liverwort", mm64_preset: "lichen_bryophyte_thallus",
            use_alpha_cutout: false, alpha_cutoff: 0.5, thin_walled: false, double_sided: false, wind_animated: false,
            base_roughness: 0.72, subsurface_weight: 0.52, subsurface_radius_rgb: [0.42, 0.82, 0.24],
            sheen_color: [0.28, 0.42, 0.18], sheen_roughness: 0.44, clearcoat_weight: 0.32, clearcoat_roughness: 0.14,
            anisotropy_strength: 0.0, ior: 1.42, bioluminescent_emissive_rgb: None, sclerophyll_profile: None,
            structural_note: "Poikilohydric cushion bryophyte with velvety gametophyte sheen and capillary water-film clearcoat.",
        },
        BiosphereGuild::AquaticMacrophyteKelp => BiosphereGuildProfile {
            guild, display_name: "Aquatic Macrophyte / Kelp", mm64_preset: "aquatic_kelp_macrophyte",
            use_alpha_cutout: true, alpha_cutoff: 0.40, thin_walled: true, double_sided: true, wind_animated: true,
            base_roughness: 0.28, subsurface_weight: 0.58, subsurface_radius_rgb: [0.62, 0.74, 0.22],
            sheen_color: [0.16, 0.24, 0.12], sheen_roughness: 0.50, clearcoat_weight: 0.88, clearcoat_roughness: 0.06,
            anisotropy_strength: 0.18, ior: 1.38, bioluminescent_emissive_rgb: None, sclerophyll_profile: None,
            structural_note: "Buoyant submerged/floating mucilaginous blades with wet polysaccharide clearcoat and olive-amber fucoxanthin translucency.",
        },
        BiosphereGuild::SucculentCamXerophyte => BiosphereGuildProfile {
            guild, display_name: "Succulent / CAM Xerophyte", mm64_preset: "succulent_hydrenchyma",
            use_alpha_cutout: false, alpha_cutoff: 0.5, thin_walled: false, double_sided: false, wind_animated: false,
            base_roughness: 0.58, subsurface_weight: 0.68, subsurface_radius_rgb: [0.42, 0.86, 0.52],
            sheen_color: [0.28, 0.34, 0.32], sheen_roughness: 0.65, clearcoat_weight: 0.18, clearcoat_roughness: 0.24,
            anisotropy_strength: 0.0, ior: 1.44, bioluminescent_emissive_rgb: None, sclerophyll_profile: None,
            structural_note: "Thick water-storing hydrenchyma volume (solid, non-cutout) with deep jade BSSRDF and epicuticular waxy bloom.",
        },
        BiosphereGuild::PteridophyteFern => BiosphereGuildProfile {
            guild, display_name: "Pteridophyte / Fern", mm64_preset: "foliage_leaf",
            use_alpha_cutout: true, alpha_cutoff: 0.40, thin_walled: true, double_sided: true, wind_animated: true,
            base_roughness: 0.64, subsurface_weight: 0.54, subsurface_radius_rgb: [0.36, 0.86, 0.22],
            sheen_color: [0.22, 0.32, 0.16], sheen_roughness: 0.56, clearcoat_weight: 0.12, clearcoat_roughness: 0.22,
            anisotropy_strength: 0.0, ior: 1.42, bioluminescent_emissive_rgb: None, sclerophyll_profile: None,
            structural_note: "Arching pinnate fronds with delicate backlit pinna translucency and multi-tier rachis flexure.",
        },
        BiosphereGuild::MonocotGrassBambooPalm => BiosphereGuildProfile {
            guild, display_name: "Monocot / Grass / Bamboo / Palm", mm64_preset: "foliage_leaf",
            use_alpha_cutout: true, alpha_cutoff: 0.40, thin_walled: true, double_sided: true, wind_animated: true,
            base_roughness: 0.56, subsurface_weight: 0.48, subsurface_radius_rgb: [0.46, 0.82, 0.22],
            sheen_color: [0.24, 0.30, 0.16], sheen_roughness: 0.54, clearcoat_weight: 0.16, clearcoat_roughness: 0.18,
            anisotropy_strength: 0.58, ior: 1.46, bioluminescent_emissive_rgb: None, sclerophyll_profile: None,
            structural_note: "Parallel-veined silica-stiffened blades with longitudinal anisotropic highlight and sweeping wave sway.",
        },
        BiosphereGuild::GymnospermConiferCycad => BiosphereGuildProfile {
            guild, display_name: "Gymnosperm / Conifer / Cycad", mm64_preset: "foliage_leaf",
            use_alpha_cutout: true, alpha_cutoff: 0.38, thin_walled: true, double_sided: true, wind_animated: true,
            base_roughness: 0.54, subsurface_weight: 0.38, subsurface_radius_rgb: [0.30, 0.72, 0.20],
            sheen_color: [0.18, 0.24, 0.16], sheen_roughness: 0.62, clearcoat_weight: 0.22, clearcoat_roughness: 0.18,
            anisotropy_strength: 0.48, ior: 1.48, bioluminescent_emissive_rgb: None, sclerophyll_profile: None,
            structural_note: "Resinous anisotropic needle/fascicle sprays and thick cycad leaflets with tight alpha-coverage mip retention.",
        },
        BiosphereGuild::TropicalRainforestMegaphyll => BiosphereGuildProfile {
            guild, display_name: "Tropical Rainforest Megaphyll", mm64_preset: "foliage_leaf",
            use_alpha_cutout: true, alpha_cutoff: 0.42, thin_walled: true, double_sided: true, wind_animated: true,
            base_roughness: 0.44, subsurface_weight: 0.56, subsurface_radius_rgb: [0.34, 0.90, 0.20],
            sheen_color: [0.16, 0.24, 0.14], sheen_roughness: 0.52, clearcoat_weight: 0.55, clearcoat_roughness: 0.12,
            anisotropy_strength: 0.12, ior: 1.45, bioluminescent_emissive_rgb: None, sclerophyll_profile: None,
            structural_note: "Broad drip-tip megaphyll lamina with glossy wet cuticle clearcoat and bright dorsiventral chlorophyll transmission.",
        },
        BiosphereGuild::TemperateBroadleafDeciduous => BiosphereGuildProfile {
            guild, display_name: "Temperate Broadleaf Deciduous", mm64_preset: "foliage_leaf",
            use_alpha_cutout: true, alpha_cutoff: 0.42, thin_walled: true, double_sided: true, wind_animated: true,
            base_roughness: 0.48, subsurface_weight: 0.52, subsurface_radius_rgb: [0.42, 0.88, 0.22],
            sheen_color: [0.18, 0.26, 0.14], sheen_roughness: 0.58, clearcoat_weight: 0.20, clearcoat_roughness: 0.18,
            anisotropy_strength: 0.0, ior: 1.44, bioluminescent_emissive_rgb: None, sclerophyll_profile: None,
            structural_note: "Dorsiventral deciduous lamina supporting seasonal chlorophyll-to-anthocyanin/carotenoid senescence shifts.",
        },
        BiosphereGuild::AustralianSclerophyll => {
            let p = sp.unwrap_or_else(|| profile_for_guild(SclerophyllBarkGuild::GhostSmoothDecorticatingRibbon));
            BiosphereGuildProfile {
                guild, display_name: "Australian Sclerophyll", mm64_preset: "foliage_leaf",
                use_alpha_cutout: true, alpha_cutoff: p.alpha_cutoff, thin_walled: true,
                double_sided: true, wind_animated: true,
                base_roughness: p.foliage_roughness, subsurface_weight: p.subsurface_weight,
                subsurface_radius_rgb: p.subsurface_radius_rgb,
                sheen_color: p.sheen_color, sheen_roughness: p.sheen_roughness,
                clearcoat_weight: 0.0, clearcoat_roughness: 0.0,
                anisotropy_strength: 0.0, ior: 1.42,
                bioluminescent_emissive_rgb: None, sclerophyll_profile: Some(p),
                structural_note: "Pendulous open-crown Australian sclerophyll delegating to 10 bark guilds (blocks Liquidambar defaults).",
            }
        }
    }
}

/// Strictly resolve a [`BiosphereGuildProfile`] from taxon/slug tokens or an explicit biosphere/sclerophyll guild override.
pub fn resolve_biosphere_guild_strict(
    taxon_or_slug: &str, guild_override: Option<&str>,
) -> Result<Option<BiosphereGuildProfile>, String> {
    let tok = tokens_of(taxon_or_slug);
    if let Some(raw) = guild_override {
        if let Ok(g) = BiosphereGuild::parse_guild(raw) {
            let sp = if g == BiosphereGuild::AustralianSclerophyll {
                resolve_sclerophyll_profile_strict(taxon_or_slug, None)?
            } else {
                None
            };
            return Ok(Some(build_profile(g, &tok, sp)));
        }
        if let Ok(Some(sp)) = resolve_sclerophyll_profile_strict(taxon_or_slug, Some(raw)) {
            return Ok(Some(build_profile(BiosphereGuild::AustralianSclerophyll, &tok, Some(sp))));
        }
        return Err(format!("Unknown biosphere or sclerophyll guild '{raw}'"));
    }
    if has_tok(&tok, FUNGI_TOKENS) {
        return Ok(Some(build_profile(BiosphereGuild::FungiMyceliumSporocarp, &tok, None)));
    }
    if has_tok(&tok, LICHEN_TOKENS) {
        return Ok(Some(build_profile(BiosphereGuild::LichenSymbiosis, &tok, None)));
    }
    if has_tok(&tok, BRYOPHYTE_TOKENS) {
        return Ok(Some(build_profile(BiosphereGuild::BryophyteMossLiverwort, &tok, None)));
    }
    if has_tok(&tok, AQUATIC_TOKENS) {
        return Ok(Some(build_profile(BiosphereGuild::AquaticMacrophyteKelp, &tok, None)));
    }
    if has_tok(&tok, SUCCULENT_TOKENS) {
        return Ok(Some(build_profile(BiosphereGuild::SucculentCamXerophyte, &tok, None)));
    }
    if let Some(sp) = resolve_sclerophyll_profile_strict(taxon_or_slug, None)? {
        return Ok(Some(build_profile(BiosphereGuild::AustralianSclerophyll, &tok, Some(sp))));
    }
    if has_tok(&tok, FERN_TOKENS) {
        return Ok(Some(build_profile(BiosphereGuild::PteridophyteFern, &tok, None)));
    }
    if has_tok(&tok, MONOCOT_TOKENS) {
        return Ok(Some(build_profile(BiosphereGuild::MonocotGrassBambooPalm, &tok, None)));
    }
    if has_tok(&tok, GYMNOSPERM_TOKENS) {
        return Ok(Some(build_profile(BiosphereGuild::GymnospermConiferCycad, &tok, None)));
    }
    if has_tok(&tok, TROPICAL_TOKENS) {
        return Ok(Some(build_profile(BiosphereGuild::TropicalRainforestMegaphyll, &tok, None)));
    }
    if has_tok(&tok, TEMPERATE_TOKENS) {
        return Ok(Some(build_profile(BiosphereGuild::TemperateBroadleafDeciduous, &tok, None)));
    }
    Ok(None)
}

/// Non-destructively apply [`BiosphereGuildProfile`] optical parameters onto `mat`.
/// Preserves explicit author overrides and never forces alpha-cutout / `thin_walled` onto solid guilds.
pub fn apply_biosphere_guild_mat5(profile: &BiosphereGuildProfile, mat: &mut MaterialRecord) -> Vec<String> {
    let mut c = Vec::new();
    if profile.use_alpha_cutout {
        if mat.opacity_mode == OpacityMode::Opaque {
            mat.opacity_mode = OpacityMode::Mask; c.push("opacity_mode".into());
            if (mat.alpha_cutoff - 0.5).abs() <= 1e-6 {
                mat.alpha_cutoff = profile.alpha_cutoff; c.push("alpha_cutoff".into());
            }
        }
        if profile.double_sided && !mat.double_sided { mat.double_sided = true; c.push("double_sided".into()); }
        if profile.thin_walled && !mat.thin_walled { mat.thin_walled = true; c.push("thin_walled".into()); }
    }
    if profile.wind_animated && !mat.wind_animated { mat.wind_animated = true; c.push("wind_animated".into()); }
    if mat.roughness >= 0.99 { mat.roughness = profile.base_roughness; c.push("roughness".into()); }
    if mat.subsurface_weight == 0.0 && profile.subsurface_weight > 0.0 {
        mat.subsurface_weight = profile.subsurface_weight; c.push("subsurface_weight".into());
    }
    if (mat.subsurface_radius_rgb[0] - 1.0).abs() <= 1e-6
        && (mat.subsurface_radius_rgb[1] - 0.2).abs() <= 1e-6
        && (mat.subsurface_radius_rgb[2] - 0.1).abs() <= 1e-6
    {
        mat.subsurface_radius_rgb = profile.subsurface_radius_rgb; c.push("subsurface_radius_rgb".into());
    }
    if mat.sheen_color == [0.0, 0.0, 0.0] && profile.sheen_color.iter().any(|&v| v > 0.0) {
        mat.sheen_color = profile.sheen_color; c.push("sheen_color".into());
    }
    if (mat.sheen_roughness - 0.5).abs() <= 1e-6 && (profile.sheen_roughness - 0.5).abs() > 1e-6 {
        mat.sheen_roughness = profile.sheen_roughness; c.push("sheen_roughness".into());
    }
    if mat.clearcoat_weight == 0.0 && profile.clearcoat_weight > 0.0 {
        mat.clearcoat_weight = profile.clearcoat_weight; c.push("clearcoat_weight".into());
    }
    if mat.clearcoat_roughness == 0.0 && profile.clearcoat_roughness > 0.0 {
        mat.clearcoat_roughness = profile.clearcoat_roughness; c.push("clearcoat_roughness".into());
    }
    if mat.anisotropy_strength.abs() <= 1e-6 && profile.anisotropy_strength.abs() > 1e-6 {
        mat.anisotropy_strength = profile.anisotropy_strength; c.push("anisotropy_strength".into());
    }
    if (mat.ior - 1.5).abs() <= 1e-6 && (profile.ior - 1.5).abs() > 1e-6 {
        mat.ior = profile.ior; c.push("ior".into());
    }
    if mat.emissive == [0.0, 0.0, 0.0] {
        if let Some(rgb) = profile.bioluminescent_emissive_rgb {
            mat.emissive = rgb; c.push("emissive".into());
        }
    }
    if mat.detail_scale_m == 0.0 { mat.detail_scale_m = 0.06; c.push("detail_scale_m".into()); }
    if mat.detail_normal_strength == 0.0 { mat.detail_normal_strength = 0.36; c.push("detail_normal_strength".into()); }
    if mat.detail_roughness_strength == 0.0 { mat.detail_roughness_strength = 0.16; c.push("detail_roughness_strength".into()); }
    c
}
