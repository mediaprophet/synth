// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! Australian sclerophyll bark guilds, anti-Sweetgum taxonomic guard, non-destructive foliage
//! cutout `MAT5` defaults, and spherical-blended canopy normals.

mod sprig_raster;

pub use sprig_raster::{
    default_linear_foliage_rgb, foliage_card_coverage_stats, rasterize_falcate_sprig_alpha_rgba8,
    rasterize_falcate_sprig_pbr_maps, FoliageCardCoverageStats, SprigPbrMaps,
};

use qualia_core_db::container_10d::{MaterialRecord, OpacityMode};
use serde::{Deserialize, Serialize};

/// Ten canonical Australian sclerophyll bark guilds spanning *Eucalyptus*, *Corymbia*,
/// *Angophora*, *Melaleuca*, *Acacia*, and *Banksia* morphologies.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SclerophyllBarkGuild {
    GhostSmoothDecorticatingRibbon,
    ScribblyMothTrackSmooth,
    StringybarkLongFibrous,
    IronbarkKinoCorrugatedBlack,
    BoxTessellatedHalfStocking,
    BloodwoodScalyKino,
    MalleeMultiStemmedLignotuber,
    PaperbarkMelaleucaLaminated,
    AcaciaSmoothPhyllode,
    BanksiaSerratedRugose,
}

impl SclerophyllBarkGuild {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::GhostSmoothDecorticatingRibbon => "ghost_smooth_decorticating_ribbon",
            Self::ScribblyMothTrackSmooth => "scribbly_moth_track_smooth",
            Self::StringybarkLongFibrous => "stringybark_long_fibrous",
            Self::IronbarkKinoCorrugatedBlack => "ironbark_kino_corrugated_black",
            Self::BoxTessellatedHalfStocking => "box_tessellated_half_stocking",
            Self::BloodwoodScalyKino => "bloodwood_scaly_kino",
            Self::MalleeMultiStemmedLignotuber => "mallee_multi_stemmed_lignotuber",
            Self::PaperbarkMelaleucaLaminated => "paperbark_melaleuca_laminated",
            Self::AcaciaSmoothPhyllode => "acacia_smooth_phyllode",
            Self::BanksiaSerratedRugose => "banksia_serrated_rugose",
        }
    }

    pub fn parse_guild(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "ghost_smooth_decorticating_ribbon" | "ghost" | "ghost_gum" | "whitegum" | "river_red_gum" | "snow_gum" => Ok(Self::GhostSmoothDecorticatingRibbon),
            "scribbly_moth_track_smooth" | "scribbly" | "scribbly_gum" => Ok(Self::ScribblyMothTrackSmooth),
            "stringybark_long_fibrous" | "stringybark" => Ok(Self::StringybarkLongFibrous),
            "ironbark_kino_corrugated_black" | "ironbark" => Ok(Self::IronbarkKinoCorrugatedBlack),
            "box_tessellated_half_stocking" | "box_gum" | "box" => Ok(Self::BoxTessellatedHalfStocking),
            "bloodwood_scaly_kino" | "bloodwood" => Ok(Self::BloodwoodScalyKino),
            "mallee_multi_stemmed_lignotuber" | "mallee" => Ok(Self::MalleeMultiStemmedLignotuber),
            "paperbark_melaleuca_laminated" | "paperbark" | "melaleuca" | "callistemon" => Ok(Self::PaperbarkMelaleucaLaminated),
            "acacia_smooth_phyllode" | "acacia" | "wattle" => Ok(Self::AcaciaSmoothPhyllode),
            "banksia_serrated_rugose" | "banksia" => Ok(Self::BanksiaSerratedRugose),
            other => Err(format!("Unknown sclerophyll bark guild '{other}'")),
        }
    }
}

/// Authentic sclerophyll foliar leaf habits replacing star-lobed Sweetgum defaults.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FoliageLeafHabit {
    AdultFalcateLanceolatePendulous,
    JuvenileHeteroblasticGlaucousOrbicular,
    AcaciaPhyllodeFalcate,
    CasuarinaCladodeNeedle,
    BanksiaSerratedSclerophyll,
}

/// Botanical optical, geometric, and anti-Sweetgum defaults for an Australian sclerophyll guild.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AustralianSclerophyllProfile {
    pub guild: SclerophyllBarkGuild,
    pub leaf_habit: FoliageLeafHabit,
    pub blocks_liquidambar_default: bool,
    pub canopy_openness_range: [f32; 2],
    pub leaf_hang_deg_range: [f32; 2],
    pub bark_albedo_rgb: [f32; 3],
    pub bark_roughness: f32,
    pub bark_height_scale: f32,
    pub bark_anisotropy: f32,
    pub foliage_albedo_rgb: [f32; 3],
    pub foliage_roughness: f32,
    pub subsurface_weight: f32,
    pub subsurface_radius_rgb: [f32; 3],
    pub sheen_color: [f32; 3],
    pub sheen_roughness: f32,
    pub alpha_cutoff: f32,
    pub wind_note: &'static str,
    pub botanical_note: &'static str,
}

const WIND_4FREQ: &str = "4-frequency hierarchical Euler-Bernoulli trunk/branch/branchlet/petiole sway with pendulous leaf flutter";
const ANTI_SWEETGUM: &str = "Blocks Liquidambar styraciflua star-lobed triangular leaf and horizontal dome canopy defaults; enforces pendulous open sclerophyll crown";

/// Construct the canonical [`AustralianSclerophyllProfile`] for `guild`.
pub fn profile_for_guild(guild: SclerophyllBarkGuild) -> AustralianSclerophyllProfile {
    let (habit, openness, hang, bark_rgb, bark_r, bark_h, bark_aniso, fol_rgb, fol_r) = match guild {
        SclerophyllBarkGuild::GhostSmoothDecorticatingRibbon => (FoliageLeafHabit::AdultFalcateLanceolatePendulous, [0.42, 0.64], [68.0, 88.0], [0.76, 0.74, 0.69], 0.78, 0.022, 0.14, [0.22, 0.34, 0.20], 0.72),
        SclerophyllBarkGuild::ScribblyMothTrackSmooth => (FoliageLeafHabit::AdultFalcateLanceolatePendulous, [0.38, 0.58], [64.0, 86.0], [0.68, 0.66, 0.63], 0.76, 0.028, 0.18, [0.20, 0.31, 0.19], 0.71),
        SclerophyllBarkGuild::StringybarkLongFibrous => (FoliageLeafHabit::AdultFalcateLanceolatePendulous, [0.30, 0.50], [60.0, 84.0], [0.29, 0.22, 0.16], 0.94, 0.075, 0.42, [0.18, 0.29, 0.16], 0.70),
        SclerophyllBarkGuild::IronbarkKinoCorrugatedBlack => (FoliageLeafHabit::AdultFalcateLanceolatePendulous, [0.34, 0.54], [66.0, 86.0], [0.10, 0.09, 0.09], 0.92, 0.090, 0.30, [0.19, 0.29, 0.22], 0.73),
        SclerophyllBarkGuild::BoxTessellatedHalfStocking => (FoliageLeafHabit::AdultFalcateLanceolatePendulous, [0.32, 0.52], [62.0, 85.0], [0.38, 0.35, 0.31], 0.90, 0.058, 0.24, [0.21, 0.32, 0.23], 0.74),
        SclerophyllBarkGuild::BloodwoodScalyKino => (FoliageLeafHabit::AdultFalcateLanceolatePendulous, [0.36, 0.56], [62.0, 84.0], [0.31, 0.23, 0.18], 0.89, 0.064, 0.20, [0.17, 0.30, 0.16], 0.69),
        SclerophyllBarkGuild::MalleeMultiStemmedLignotuber => (FoliageLeafHabit::JuvenileHeteroblasticGlaucousOrbicular, [0.40, 0.62], [50.0, 78.0], [0.44, 0.36, 0.28], 0.84, 0.042, 0.22, [0.24, 0.35, 0.28], 0.76),
        SclerophyllBarkGuild::PaperbarkMelaleucaLaminated => (FoliageLeafHabit::AdultFalcateLanceolatePendulous, [0.28, 0.46], [56.0, 80.0], [0.64, 0.58, 0.48], 0.88, 0.062, 0.34, [0.23, 0.33, 0.22], 0.71),
        SclerophyllBarkGuild::AcaciaSmoothPhyllode => (FoliageLeafHabit::AcaciaPhyllodeFalcate, [0.35, 0.55], [48.0, 76.0], [0.32, 0.29, 0.24], 0.82, 0.032, 0.20, [0.26, 0.34, 0.19], 0.73),
        SclerophyllBarkGuild::BanksiaSerratedRugose => (FoliageLeafHabit::BanksiaSerratedSclerophyll, [0.26, 0.44], [25.0, 62.0], [0.28, 0.25, 0.23], 0.93, 0.070, 0.18, [0.16, 0.27, 0.15], 0.68),
    };
    AustralianSclerophyllProfile {
        guild, leaf_habit: habit, blocks_liquidambar_default: true,
        canopy_openness_range: openness, leaf_hang_deg_range: hang,
        bark_albedo_rgb: bark_rgb, bark_roughness: bark_r, bark_height_scale: bark_h, bark_anisotropy: bark_aniso,
        foliage_albedo_rgb: fol_rgb, foliage_roughness: fol_r,
        subsurface_weight: 0.48, subsurface_radius_rgb: [0.36, 0.88, 0.24],
        sheen_color: [0.20, 0.26, 0.22], sheen_roughness: 0.58, alpha_cutoff: 0.42,
        wind_note: WIND_4FREQ, botanical_note: ANTI_SWEETGUM,
    }
}

fn has_pair(tokens: &[&str], a: &str, b: &str) -> bool {
    tokens.windows(2).any(|w| w[0] == a && w[1] == b)
}

fn has_tok(tokens: &[&str], words: &[&str]) -> bool {
    tokens.iter().any(|t| words.contains(t))
}

/// Strict resolver: returns `Err` when an explicit `guild_override` is invalid, or `Ok(None)`
/// when no Australian sclerophyll taxon matches `taxon_or_slug`.
pub fn resolve_sclerophyll_profile_strict(
    taxon_or_slug: &str, guild_override: Option<&str>,
) -> Result<Option<AustralianSclerophyllProfile>, String> {
    if let Some(raw) = guild_override {
        return Ok(Some(profile_for_guild(SclerophyllBarkGuild::parse_guild(raw)?)));
    }
    let lower = taxon_or_slug.to_ascii_lowercase();
    let tok: Vec<&str> = lower.split(|c: char| !c.is_ascii_alphanumeric()).filter(|s| !s.is_empty()).collect();
    let guild = if has_tok(&tok, &["scribblygum"]) || has_pair(&tok, "scribbly", "gum") {
        Some(SclerophyllBarkGuild::ScribblyMothTrackSmooth)
    } else if has_tok(&tok, &["stringybark"]) {
        Some(SclerophyllBarkGuild::StringybarkLongFibrous)
    } else if has_tok(&tok, &["ironbark"]) {
        Some(SclerophyllBarkGuild::IronbarkKinoCorrugatedBlack)
    } else if has_tok(&tok, &["bloodwood", "angophora"]) {
        Some(SclerophyllBarkGuild::BloodwoodScalyKino)
    } else if has_tok(&tok, &["mallee"]) {
        Some(SclerophyllBarkGuild::MalleeMultiStemmedLignotuber)
    } else if has_tok(&tok, &["paperbark", "melaleuca", "callistemon"]) {
        Some(SclerophyllBarkGuild::PaperbarkMelaleucaLaminated)
    } else if has_tok(&tok, &["banksia", "xanthorrhoea"]) {
        Some(SclerophyllBarkGuild::BanksiaSerratedRugose)
    } else if has_tok(&tok, &["acacia", "wattle"]) {
        Some(SclerophyllBarkGuild::AcaciaSmoothPhyllode)
    } else if has_pair(&tok, "box", "gum") || has_pair(&tok, "yellow", "box") || has_pair(&tok, "grey", "box") || has_pair(&tok, "white", "box") {
        Some(SclerophyllBarkGuild::BoxTessellatedHalfStocking)
    } else if has_tok(&tok, &["casuarina", "allocasuarina"]) {
        let mut p = profile_for_guild(SclerophyllBarkGuild::AcaciaSmoothPhyllode);
        p.leaf_habit = FoliageLeafHabit::CasuarinaCladodeNeedle;
        return Ok(Some(p));
    } else if has_tok(&tok, &["eucalyptus", "corymbia", "gumtree", "whitegum", "aparrerinja"])
        || has_pair(&tok, "gum", "tree") || has_pair(&tok, "ghost", "gum")
        || has_pair(&tok, "white", "gum") || has_pair(&tok, "snow", "gum")
        || has_pair(&tok, "red", "gum")
    {
        Some(SclerophyllBarkGuild::GhostSmoothDecorticatingRibbon)
    } else {
        None
    };
    Ok(guild.map(profile_for_guild))
}

/// Resolve an [`AustralianSclerophyllProfile`] from taxon/slug tokens or an optional guild override.
pub fn resolve_sclerophyll_profile(
    taxon_or_slug: &str, guild_override: Option<&str>,
) -> Option<AustralianSclerophyllProfile> {
    resolve_sclerophyll_profile_strict(taxon_or_slug, guild_override).ok().flatten()
}

/// Non-destructively apply alpha-cutout sprig, two-face isobilateral, glaucous matte, wind,
/// and sclerophyll bark defaults without overwriting explicit author overrides.
pub fn apply_foliage_cutout_and_sclerophyll_mat5(
    profile: Option<&AustralianSclerophyllProfile>, is_foliar_submesh: bool, mat: &mut MaterialRecord,
) -> Vec<String> {
    let mut changed = Vec::new();
    let is_legacy_white = mat.base_color.iter().take(3).all(|&c| (c - 1.0).abs() < 1e-4);
    if is_foliar_submesh {
        if mat.opacity_mode == OpacityMode::Opaque {
            mat.opacity_mode = OpacityMode::Mask;
            changed.push("opacity_mode".into());
            if (mat.alpha_cutoff - 0.5).abs() <= 1e-6 {
                mat.alpha_cutoff = profile.map_or(0.42, |p| p.alpha_cutoff);
                changed.push("alpha_cutoff".into());
            }
        }
        if !mat.double_sided { mat.double_sided = true; changed.push("double_sided".into()); }
        if !mat.wind_animated { mat.wind_animated = true; changed.push("wind_animated".into()); }
        if !mat.thin_walled { mat.thin_walled = true; changed.push("thin_walled".into()); }
        if mat.roughness >= 0.9 || mat.roughness <= 0.45 {
            mat.roughness = profile.map_or(0.72, |p| p.foliage_roughness).clamp(0.68, 0.76);
            changed.push("roughness".into());
        }
        if is_legacy_white {
            if let Some(p) = profile {
                mat.base_color = [p.foliage_albedo_rgb[0], p.foliage_albedo_rgb[1], p.foliage_albedo_rgb[2], 1.0];
                changed.push("base_color".into());
            }
        }
        if mat.subsurface_weight == 0.0 {
            mat.subsurface_weight = profile.map_or(0.48, |p| p.subsurface_weight);
            changed.push("subsurface_weight".into());
        }
        if (mat.subsurface_radius_rgb[0] - 1.0).abs() <= 1e-6
            && (mat.subsurface_radius_rgb[1] - 0.2).abs() <= 1e-6
            && (mat.subsurface_radius_rgb[2] - 0.1).abs() <= 1e-6
        {
            mat.subsurface_radius_rgb = profile.map_or([0.36, 0.88, 0.24], |p| p.subsurface_radius_rgb);
            changed.push("subsurface_radius_rgb".into());
        }
        if mat.sheen_color == [0.0, 0.0, 0.0] {
            mat.sheen_color = profile.map_or([0.20, 0.26, 0.22], |p| p.sheen_color);
            changed.push("sheen_color".into());
        }
        if (mat.sheen_roughness - 0.5).abs() <= 1e-6 {
            mat.sheen_roughness = profile.map_or(0.58, |p| p.sheen_roughness);
            changed.push("sheen_roughness".into());
        }
        if mat.detail_scale_m == 0.0 { mat.detail_scale_m = 0.08; changed.push("detail_scale_m".into()); }
        if mat.detail_normal_strength == 0.0 { mat.detail_normal_strength = 0.42; changed.push("detail_normal_strength".into()); }
    } else if let Some(p) = profile {
        if is_legacy_white {
            mat.base_color = [p.bark_albedo_rgb[0], p.bark_albedo_rgb[1], p.bark_albedo_rgb[2], 1.0];
            changed.push("base_color".into());
        }
        if mat.roughness >= 0.99 { mat.roughness = p.bark_roughness; changed.push("roughness".into()); }
        if mat.height_scale == 0.0 { mat.height_scale = p.bark_height_scale; changed.push("height_scale".into()); }
        if mat.anisotropy_strength == 0.0 { mat.anisotropy_strength = p.bark_anisotropy; changed.push("anisotropy_strength".into()); }
        if mat.detail_scale_m == 0.0 { mat.detail_scale_m = 0.22; changed.push("detail_scale_m".into()); }
        if mat.detail_normal_strength == 0.0 { mat.detail_normal_strength = 0.85; changed.push("detail_normal_strength".into()); }
    }
    changed
}

fn norm3_sph(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let l2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if l2.is_finite() && l2 > 1e-12 {
        let inv = 1.0 / l2.sqrt();
        [v[0] * inv, v[1] * inv, v[2] * inv]
    } else {
        fallback
    }
}

/// Blend outward canopy-cluster spherical normals with local leaf-card face normals.
pub fn compute_spherical_blended_cluster_normals(
    positions: &[[f32; 3]], face_normals: &[[f32; 3]], cluster_center: [f32; 3], spherical_weight: f32,
) -> Vec<[f32; 3]> {
    let w = if spherical_weight.is_finite() { spherical_weight.clamp(0.0, 1.0) } else { 0.70 };
    positions.iter().enumerate().map(|(i, p)| {
        let sph = norm3_sph([p[0] - cluster_center[0], p[1] - cluster_center[1], p[2] - cluster_center[2]], [0.0, 1.0, 0.0]);
        let loc = norm3_sph(face_normals.get(i).copied().unwrap_or(sph), sph);
        norm3_sph([sph[0] * w + loc[0] * (1.0 - w), sph[1] * w + loc[1] * (1.0 - w), sph[2] * w + loc[2] * (1.0 - w)], sph)
    }).collect()
}
