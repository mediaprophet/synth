//! Multi-scene production breakdown (`BreakdownScheduleCube`), virtual cinematography
//! (`CameraRigSpec` & `ShotListEntry` with real `.10d` stage-axis 180-degree line-of-action
//! verification), spatial/data callout overlays (`CalloutOverlaySpec`), and deterministic
//! Branch A / Branch B counterfactual fork points (`InteractiveForkPoint`) implementing
//! Volume I `FR-SCR-02` through `FR-SCR-05`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::q_hash;
pub use qualia_core_db::story_bible::{
    FLICKS_PER_SECOND, STORY_BRANCH_A_GRAPH, STORY_BRANCH_B_GRAPH,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::project::{frames_to_flicks, seconds_to_flicks};
use super::script_sync::ParsedSceneAst;

/// Minimum single-frame shot duration in flicks at 30 fps (`705_600_000 / 30 = 23_520_000`),
/// matching Volume I §6.1 `story:ShotSpecShape` (`sh:minInclusive 23520000`).
pub const MIN_SHOT_DURATION_FLICKS: u64 = FLICKS_PER_SECOND / 30;

// ============================================================================
// FR-SCR-02: BreakdownScheduleCube & MissingAssetGapReport
// ============================================================================

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum InteriorExterior {
    Interior,
    Exterior,
    InteriorExterior,
    Unspecified,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum TimeOfDay {
    Dawn,
    Morning,
    Day,
    Afternoon,
    Dusk,
    Sunset,
    Night,
    Continuous,
    Later,
    Unspecified,
}

impl TimeOfDay {
    /// Approximate solar elevation angle in degrees for `.emf` sky ephemeris seeding.
    pub fn default_solar_elevation_deg(self) -> f32 {
        match self {
            Self::Dawn => 4.0,
            Self::Morning => 24.0,
            Self::Day | Self::Continuous | Self::Later | Self::Unspecified => 52.0,
            Self::Afternoon => 34.0,
            Self::Dusk => -2.5,
            Self::Sunset => 1.5,
            Self::Night => -28.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CastBreakdownEntry {
    pub character_name: String,
    pub character_slug: String,
    pub character_asset_ref: String,
    pub line_count: usize,
    pub has_voiceover: bool,
    pub has_on_camera_dialogue: bool,
    pub wardrobe_states: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct WardrobeCue {
    pub character_slug: String,
    pub wardrobe_state: String,
    pub garment_asset_ref: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PropCue {
    pub prop_id: String,
    pub name: String,
    pub asset_ref: String,
    pub interactive: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum VfxKind {
    EmfSpectralOverlay,
    FluidOrWeather,
    PyroOrSmoke,
    ClothOrGroom,
    DestructionOrPhysics,
    DataVisualization,
    GeneralSim,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct VfxCue {
    pub vfx_id: String,
    pub kind: VfxKind,
    pub description: String,
    pub cache_asset_ref: Option<String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum AudioCueKind {
    Dialogue,
    VoiceOver,
    Foley,
    Ambience,
    Music,
    Adr,
    RoomTone,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AudioCue {
    pub cue_id: String,
    pub kind: AudioCueKind,
    pub speaker_or_source: String,
    pub description: String,
    pub estimated_duration_flicks: u64,
    pub stem_asset_ref: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SceneBreakdownRow {
    pub scene_id: String,
    pub heading: String,
    pub interior_exterior: InteriorExterior,
    pub location: String,
    pub location_slug: String,
    pub location_asset_ref: String,
    pub time_of_day: TimeOfDay,
    pub solar_elevation_deg: f32,
    pub duration_flicks: u64,
    pub cast: Vec<CastBreakdownEntry>,
    pub wardrobe: Vec<WardrobeCue>,
    pub props: Vec<PropCue>,
    pub vfx: Vec<VfxCue>,
    pub audio_foley: Vec<AudioCue>,
    pub referenced_assets: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct BreakdownScheduleCube {
    pub schema: String,
    pub project_id: String,
    pub flick_rate_per_second: u64,
    pub scene_count: usize,
    pub total_duration_flicks: u64,
    pub all_cast: Vec<String>,
    pub all_locations: Vec<String>,
    pub all_props: Vec<String>,
    pub all_vfx: Vec<String>,
    pub all_audio_stems: Vec<String>,
    pub all_asset_refs: Vec<String>,
    pub scenes: Vec<SceneBreakdownRow>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetExtension {
    TenD,
    Hmc,
    Qac,
}

impl AssetExtension {
    pub fn from_path(path: &str) -> Option<Self> {
        let lower = path.trim().to_ascii_lowercase();
        if lower.ends_with(".10d") {
            Some(Self::TenD)
        } else if lower.ends_with(".hmc") {
            Some(Self::Hmc)
        } else if lower.ends_with(".qac") {
            Some(Self::Qac)
        } else {
            None
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::TenD => ".10d",
            Self::Hmc => ".hmc",
            Self::Qac => ".qac",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum AssetCategory {
    CharacterRig,
    LocationStage,
    HeroProp,
    WardrobeGarment,
    VfxCache,
    AudioStem,
    SceneBundle,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum BootstrapPipeline {
    LocalQualiaHnswLookup,
    ProceduralHypermediaMorphism,
    ColabDomain3dMasterWave,
    LocalQacAudioSynthesis,
    HmcSceneBundleAssembly,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct MissingAssetBootstrapDescriptor {
    pub asset_ref: String,
    pub extension: AssetExtension,
    pub category: AssetCategory,
    pub referenced_by_scenes: Vec<String>,
    pub recommended_pipeline: BootstrapPipeline,
    pub suggested_command: String,
    pub recipe_digest_blake3: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct MissingAssetGapReport {
    pub schema: String,
    pub scanned_assets_dir: String,
    pub existing_assets: Vec<String>,
    pub total_referenced_assets: usize,
    pub present_count: usize,
    pub missing_count: usize,
    pub is_ready_for_render: bool,
    pub missing_assets: Vec<MissingAssetBootstrapDescriptor>,
}

fn slugify(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_underscore = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_underscore = false;
        } else if !prev_underscore && !out.is_empty() {
            out.push('_');
            prev_underscore = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        "unnamed".to_string()
    } else {
        out
    }
}

fn strip_character_extensions(raw: &str) -> (String, bool) {
    let upper = raw.trim().to_ascii_uppercase();
    let is_vo = upper.contains("(V.O.)") || upper.contains("(VO)");
    let base = raw
        .split('(')
        .next()
        .unwrap_or(raw)
        .trim()
        .to_string();
    (base, is_vo)
}

pub fn parse_scene_heading(heading: &str) -> (InteriorExterior, String, TimeOfDay) {
    let trimmed = heading.trim();
    let upper = trimmed.to_ascii_uppercase();
    let (int_ext, rest) = if upper.starts_with("INT/EXT.") {
        (InteriorExterior::InteriorExterior, trimmed[8..].trim())
    } else if upper.starts_with("INT./EXT.") {
        (InteriorExterior::InteriorExterior, trimmed[9..].trim())
    } else if upper.starts_with("INT.") {
        (InteriorExterior::Interior, trimmed[4..].trim())
    } else if upper.starts_with("EXT.") {
        (InteriorExterior::Exterior, trimmed[4..].trim())
    } else {
        (InteriorExterior::Unspecified, trimmed)
    };

    let (loc_raw, tod_raw) = if let Some((l, t)) = rest.rsplit_once(" - ") {
        (l.trim(), Some(t.trim()))
    } else if let Some((l, t)) = rest.rsplit_once(" — ") {
        (l.trim(), Some(t.trim()))
    } else {
        (rest.trim(), None)
    };

    let tod = match tod_raw.map(|s| s.to_ascii_uppercase()) {
        Some(ref s) if s.contains("DAWN") => TimeOfDay::Dawn,
        Some(ref s) if s.contains("MORNING") => TimeOfDay::Morning,
        Some(ref s) if s.contains("AFTERNOON") => TimeOfDay::Afternoon,
        Some(ref s) if s.contains("DUSK") => TimeOfDay::Dusk,
        Some(ref s) if s.contains("SUNSET") => TimeOfDay::Sunset,
        Some(ref s) if s.contains("NIGHT") => TimeOfDay::Night,
        Some(ref s) if s.contains("CONTINUOUS") => TimeOfDay::Continuous,
        Some(ref s) if s.contains("LATER") => TimeOfDay::Later,
        Some(ref s) if s.contains("DAY") => TimeOfDay::Day,
        _ => TimeOfDay::Unspecified,
    };

    let location = if loc_raw.is_empty() {
        "UNSPECIFIED STAGE".to_string()
    } else {
        loc_raw.to_string()
    };
    (int_ext, location, tod)
}

fn extract_prefixed_tokens(src: &str, prefix: &str) -> Vec<String> {
    let mut results = Vec::new();
    let mut cursor = 0usize;
    while let Some(pos) = src[cursor..].find(prefix) {
        let start = cursor + pos + prefix.len();
        let rest = &src[start..];
        let token: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/'))
            .collect();
        if !token.is_empty() {
            results.push(token);
        }
        cursor = start;
    }
    results
}

fn extract_explicit_asset_refs(src: &str) -> Vec<String> {
    let mut refs = Vec::new();
    for raw_tok in src.split(|c: char| {
        c.is_whitespace() || matches!(c, '"' | '\'' | '(' | ')' | '{' | '}' | ',' | ';' | '[' | ']')
    }) {
        let cleaned = raw_tok.trim();
        if AssetExtension::from_path(cleaned).is_some() {
            refs.push(cleaned.replace('\\', "/"));
        }
    }
    refs
}

fn classify_asset_category(asset_ref: &str, ext: AssetExtension) -> AssetCategory {
    let lower = asset_ref.to_ascii_lowercase();
    match ext {
        AssetExtension::Qac => AssetCategory::AudioStem,
        AssetExtension::Hmc => AssetCategory::SceneBundle,
        AssetExtension::TenD => {
            if lower.contains("character") || lower.contains("actor") || lower.contains("rig") {
                AssetCategory::CharacterRig
            } else if lower.contains("location") || lower.contains("stage") || lower.contains("set") {
                AssetCategory::LocationStage
            } else if lower.contains("wardrobe") || lower.contains("garment") {
                AssetCategory::WardrobeGarment
            } else if lower.contains("vfx") || lower.contains("sim") || lower.contains("cache") {
                AssetCategory::VfxCache
            } else {
                AssetCategory::HeroProp
            }
        }
    }
}

fn recommend_bootstrap_pipeline(
    category: AssetCategory,
    ext: AssetExtension,
) -> (BootstrapPipeline, String) {
    match ext {
        AssetExtension::Qac => (
            BootstrapPipeline::LocalQacAudioSynthesis,
            "synth story previs --synthesize-scratch-qac".to_string(),
        ),
        AssetExtension::Hmc => (
            BootstrapPipeline::HmcSceneBundleAssembly,
            "synth story assemble --outputs hmc".to_string(),
        ),
        AssetExtension::TenD => match category {
            AssetCategory::CharacterRig => (
                BootstrapPipeline::ColabDomain3dMasterWave,
                "synth colab burst --wave domain_3d_master_wave --rig unirig".to_string(),
            ),
            AssetCategory::LocationStage => (
                BootstrapPipeline::ProceduralHypermediaMorphism,
                "synth produce --morphism terrain_chronotope_stage_10d".to_string(),
            ),
            AssetCategory::WardrobeGarment => (
                BootstrapPipeline::ProceduralHypermediaMorphism,
                "synth produce --morphism drape_2d_sewing_patterns_and_garment_seams".to_string(),
            ),
            AssetCategory::VfxCache => (
                BootstrapPipeline::ProceduralHypermediaMorphism,
                "synth produce --morphism compile_vfx_field_cache_10d".to_string(),
            ),
            AssetCategory::HeroProp => (
                BootstrapPipeline::LocalQualiaHnswLookup,
                "synth find --hnsw-10d --fallback colab:domain_3d_master_wave".to_string(),
            ),
            AssetCategory::AudioStem | AssetCategory::SceneBundle => (
                BootstrapPipeline::LocalQualiaHnswLookup,
                "synth find --hnsw-10d".to_string(),
            ),
        },
    }
}

impl BreakdownScheduleCube {
    /// Build a complete multi-scene `BreakdownScheduleCube` (`FR-SCR-02`) from parsed scenes.
    pub fn from_scenes(project_id: impl Into<String>, scenes: &[ParsedSceneAst]) -> Self {
        let project_id = project_id.into();
        let mut rows = Vec::with_capacity(scenes.len());
        let mut all_cast = BTreeSet::new();
        let mut all_locations = BTreeSet::new();
        let mut all_props = BTreeSet::new();
        let mut all_vfx = BTreeSet::new();
        let mut all_audio_stems = BTreeSet::new();
        let mut all_asset_refs = BTreeSet::new();
        let mut total_duration_flicks = 0u64;

        for sc in scenes {
            let (int_ext, location, time_of_day) = parse_scene_heading(&sc.heading);
            let location_slug = slugify(&location);
            let location_asset_ref = format!("assets/locations/{location_slug}.10d");
            let scene_duration_flicks = seconds_to_flicks(sc.duration_seconds).max(MIN_SHOT_DURATION_FLICKS);
            total_duration_flicks = total_duration_flicks.saturating_add(scene_duration_flicks);

            let mut scene_assets = BTreeSet::new();
            scene_assets.insert(location_asset_ref.clone());
            all_locations.insert(location.clone());

            // 1. Cast & dialogue audio cues
            let mut cast_map: BTreeMap<String, CastBreakdownEntry> = BTreeMap::new();
            let mut audio_cues = Vec::new();

            for (idx, (raw_speaker, line_text)) in sc.dialogue_lines.iter().enumerate() {
                let (char_name, is_vo) = strip_character_extensions(raw_speaker);
                let char_slug = slugify(&char_name);
                let char_asset_ref = format!("assets/characters/{char_slug}.10d");
                scene_assets.insert(char_asset_ref.clone());
                all_cast.insert(char_name.clone());

                let entry = cast_map
                    .entry(char_slug.clone())
                    .or_insert_with(|| CastBreakdownEntry {
                        character_name: char_name.clone(),
                        character_slug: char_slug.clone(),
                        character_asset_ref: char_asset_ref.clone(),
                        line_count: 0,
                        has_voiceover: false,
                        has_on_camera_dialogue: false,
                        wardrobe_states: Vec::new(),
                    });
                entry.line_count += 1;
                if is_vo {
                    entry.has_voiceover = true;
                } else {
                    entry.has_on_camera_dialogue = true;
                }

                let words = line_text.split_whitespace().count().max(1);
                let est_flicks = seconds_to_flicks((words as f64) * 0.42).max(MIN_SHOT_DURATION_FLICKS);
                let stem_ref = format!(
                    "assets/audio/{}_{}_{:02}.qac",
                    slugify(&sc.scene_id),
                    char_slug,
                    idx + 1
                );
                scene_assets.insert(stem_ref.clone());
                all_audio_stems.insert(stem_ref.clone());
                audio_cues.push(AudioCue {
                    cue_id: format!("{}_dlg_{:02}", sc.scene_id, idx + 1),
                    kind: if is_vo {
                        AudioCueKind::VoiceOver
                    } else {
                        AudioCueKind::Dialogue
                    },
                    speaker_or_source: char_name,
                    description: line_text.clone(),
                    estimated_duration_flicks: est_flicks,
                    stem_asset_ref: stem_ref,
                });
            }

            // Room-tone ambience stem for every location
            let room_tone_ref = format!("assets/audio/room_tone_{location_slug}.qac");
            scene_assets.insert(room_tone_ref.clone());
            all_audio_stems.insert(room_tone_ref.clone());
            audio_cues.push(AudioCue {
                cue_id: format!("{}_room_tone", sc.scene_id),
                kind: AudioCueKind::RoomTone,
                speaker_or_source: location.clone(),
                description: format!("Room tone & spatial IR for {location}"),
                estimated_duration_flicks: scene_duration_flicks,
                stem_asset_ref: room_tone_ref,
            });

            // 2. Scan custom_vibe_blocking for wardrobe, props, VFX, foley/music, and explicit asset refs
            let blocking = &sc.custom_vibe_blocking;

            // Cast declarations in blocking (`character::Actor_001`)
            for tok in extract_prefixed_tokens(blocking, "character::") {
                let char_slug = slugify(&tok);
                let char_asset_ref = format!("assets/characters/{char_slug}.10d");
                scene_assets.insert(char_asset_ref.clone());
                all_cast.insert(tok.clone());
                cast_map
                    .entry(char_slug.clone())
                    .or_insert_with(|| CastBreakdownEntry {
                        character_name: tok,
                        character_slug: char_slug,
                        character_asset_ref: char_asset_ref,
                        line_count: 0,
                        has_voiceover: false,
                        has_on_camera_dialogue: false,
                        wardrobe_states: Vec::new(),
                    });
            }

            // Wardrobe cues (`wardrobe::WorkshopApron` or `wardrobe::actor_001/MuddyRaincoat`)
            let mut wardrobe_cues = Vec::new();
            for tok in extract_prefixed_tokens(blocking, "wardrobe::") {
                let (char_slug, state) = if let Some((c, w)) = tok.split_once('/') {
                    (slugify(c), w.to_string())
                } else {
                    let default_char = cast_map
                        .keys()
                        .next()
                        .cloned()
                        .unwrap_or_else(|| "ensemble".to_string());
                    (default_char, tok)
                };
                let garment_ref = format!("assets/wardrobe/{}.10d", slugify(&state));
                scene_assets.insert(garment_ref.clone());
                if let Some(c_entry) = cast_map.get_mut(&char_slug) {
                    if !c_entry.wardrobe_states.contains(&state) {
                        c_entry.wardrobe_states.push(state.clone());
                    }
                }
                wardrobe_cues.push(WardrobeCue {
                    character_slug: char_slug,
                    wardrobe_state: state,
                    garment_asset_ref: Some(garment_ref),
                });
            }

            // Props (`prop::Device_001_AermpSkid_10d`)
            let mut prop_cues = Vec::new();
            let mut seen_props = BTreeSet::new();
            for tok in extract_prefixed_tokens(blocking, "prop::") {
                let p_slug = slugify(&tok);
                if seen_props.insert(p_slug.clone()) {
                    let asset_ref = if tok.to_ascii_lowercase().ends_with(".10d") {
                        format!("assets/props/{}", tok.to_ascii_lowercase())
                    } else {
                        format!("assets/props/{p_slug}.10d")
                    };
                    scene_assets.insert(asset_ref.clone());
                    all_props.insert(tok.clone());
                    prop_cues.push(PropCue {
                        prop_id: format!("prop_{p_slug}"),
                        name: tok,
                        asset_ref,
                        interactive: blocking.contains("act::") || blocking.contains("socket::"),
                    });
                }
            }

            // VFX / Simulation cues (`emf::overlay`, `vfx::`, `sim::`, weather/physics keywords)
            let mut vfx_cues = Vec::new();
            for (i, tok) in extract_prefixed_tokens(blocking, "vfx::").into_iter().enumerate() {
                let v_slug = slugify(&tok);
                let cache_ref = format!("assets/vfx/{v_slug}.10d");
                scene_assets.insert(cache_ref.clone());
                all_vfx.insert(tok.clone());
                vfx_cues.push(VfxCue {
                    vfx_id: format!("{}_vfx_{:02}", sc.scene_id, i + 1),
                    kind: classify_vfx_kind(&tok),
                    description: tok,
                    cache_asset_ref: Some(cache_ref),
                });
            }
            if blocking.contains("emf::overlay") {
                let desc = "Spectral .emf overlay pass".to_string();
                all_vfx.insert(desc.clone());
                vfx_cues.push(VfxCue {
                    vfx_id: format!("{}_emf_overlay", sc.scene_id),
                    kind: VfxKind::EmfSpectralOverlay,
                    description: desc,
                    cache_asset_ref: None,
                });
            }
            for (i, tok) in extract_prefixed_tokens(blocking, "sim::").into_iter().enumerate() {
                let s_slug = slugify(&tok);
                let cache_ref = format!("assets/vfx/{s_slug}.10d");
                scene_assets.insert(cache_ref.clone());
                all_vfx.insert(tok.clone());
                vfx_cues.push(VfxCue {
                    vfx_id: format!("{}_sim_{:02}", sc.scene_id, i + 1),
                    kind: classify_vfx_kind(&tok),
                    description: tok,
                    cache_asset_ref: Some(cache_ref),
                });
            }

            // Foley / Ambience / Music cues from blocking
            for (i, tok) in extract_prefixed_tokens(blocking, "foley::").into_iter().enumerate() {
                let f_slug = slugify(&tok);
                let stem_ref = format!("assets/audio/foley_{f_slug}.qac");
                scene_assets.insert(stem_ref.clone());
                all_audio_stems.insert(stem_ref.clone());
                audio_cues.push(AudioCue {
                    cue_id: format!("{}_foley_{:02}", sc.scene_id, i + 1),
                    kind: AudioCueKind::Foley,
                    speaker_or_source: tok.clone(),
                    description: format!("Modal 10D foley cue: {tok}"),
                    estimated_duration_flicks: scene_duration_flicks,
                    stem_asset_ref: stem_ref,
                });
            }
            for (i, tok) in extract_prefixed_tokens(blocking, "music::").into_iter().enumerate() {
                let m_slug = slugify(&tok);
                let stem_ref = format!("assets/audio/music_{m_slug}.qac");
                scene_assets.insert(stem_ref.clone());
                all_audio_stems.insert(stem_ref.clone());
                audio_cues.push(AudioCue {
                    cue_id: format!("{}_music_{:02}", sc.scene_id, i + 1),
                    kind: AudioCueKind::Music,
                    speaker_or_source: tok.clone(),
                    description: format!("Score stem: {tok}"),
                    estimated_duration_flicks: scene_duration_flicks,
                    stem_asset_ref: stem_ref,
                });
            }
            for (i, tok) in extract_prefixed_tokens(blocking, "ambience::").into_iter().enumerate() {
                let a_slug = slugify(&tok);
                let stem_ref = format!("assets/audio/ambience_{a_slug}.qac");
                scene_assets.insert(stem_ref.clone());
                all_audio_stems.insert(stem_ref.clone());
                audio_cues.push(AudioCue {
                    cue_id: format!("{}_ambience_{:02}", sc.scene_id, i + 1),
                    kind: AudioCueKind::Ambience,
                    speaker_or_source: tok.clone(),
                    description: format!("Ambience bed: {tok}"),
                    estimated_duration_flicks: scene_duration_flicks,
                    stem_asset_ref: stem_ref,
                });
            }

            // Explicit `.10d` / `.hmc` / `.qac` references anywhere in blocking
            for explicit_ref in extract_explicit_asset_refs(blocking) {
                scene_assets.insert(explicit_ref);
            }

            for r in &scene_assets {
                all_asset_refs.insert(r.clone());
            }

            rows.push(SceneBreakdownRow {
                scene_id: sc.scene_id.clone(),
                heading: sc.heading.clone(),
                interior_exterior: int_ext,
                location,
                location_slug,
                location_asset_ref,
                time_of_day,
                solar_elevation_deg: time_of_day.default_solar_elevation_deg(),
                duration_flicks: scene_duration_flicks,
                cast: cast_map.into_values().collect(),
                wardrobe: wardrobe_cues,
                props: prop_cues,
                vfx: vfx_cues,
                audio_foley: audio_cues,
                referenced_assets: scene_assets.into_iter().collect(),
            });
        }

        Self {
            schema: "synth.story-breakdown-cube/v2".to_string(),
            project_id,
            flick_rate_per_second: FLICKS_PER_SECOND,
            scene_count: rows.len(),
            total_duration_flicks,
            all_cast: all_cast.into_iter().collect(),
            all_locations: all_locations.into_iter().collect(),
            all_props: all_props.into_iter().collect(),
            all_vfx: all_vfx.into_iter().collect(),
            all_audio_stems: all_audio_stems.into_iter().collect(),
            all_asset_refs: all_asset_refs.into_iter().collect(),
            scenes: rows,
        }
    }

    /// Scan `project_root/assets/` for all referenced `.10d`, `.hmc`, and `.qac` assets,
    /// returning a `MissingAssetGapReport` with actionable bootstrap descriptors.
    pub fn scan_missing_assets(&self, project_root: &Path) -> MissingAssetGapReport {
        let assets_dir = project_root.join("assets");
        let mut existing_files = BTreeSet::new();
        collect_supported_assets_recursive(project_root, &assets_dir, &mut existing_files);

        // Map each referenced asset -> list of scene_ids referencing it
        let mut ref_to_scenes: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for sc in &self.scenes {
            for asset_ref in &sc.referenced_assets {
                if AssetExtension::from_path(asset_ref).is_some() {
                    let norm = asset_ref.replace('\\', "/");
                    ref_to_scenes
                        .entry(norm)
                        .or_default()
                        .push(sc.scene_id.clone());
                }
            }
        }

        let total_referenced = ref_to_scenes.len();
        let mut missing_assets = Vec::new();
        let mut present_count = 0usize;

        for (asset_ref, scene_ids) in ref_to_scenes {
            let candidate_path = resolve_asset_candidate(project_root, &assets_dir, &asset_ref);
            let exists = candidate_path.is_file() || existing_files.contains(&asset_ref);
            if exists {
                present_count += 1;
                continue;
            }

            let Some(ext) = AssetExtension::from_path(&asset_ref) else {
                continue;
            };
            let category = classify_asset_category(&asset_ref, ext);
            let (pipeline, base_cmd) = recommend_bootstrap_pipeline(category, ext);

            let mut hasher = blake3::Hasher::new();
            hasher.update(self.project_id.as_bytes());
            hasher.update(b"|");
            hasher.update(asset_ref.as_bytes());
            hasher.update(b"|");
            for sid in &scene_ids {
                hasher.update(sid.as_bytes());
                hasher.update(b",");
            }
            let digest = hasher.finalize().to_hex().to_string();

            missing_assets.push(MissingAssetBootstrapDescriptor {
                asset_ref: asset_ref.clone(),
                extension: ext,
                category,
                referenced_by_scenes: scene_ids,
                recommended_pipeline: pipeline,
                suggested_command: format!("{base_cmd} --output \"{asset_ref}\""),
                recipe_digest_blake3: digest,
            });
        }

        let missing_count = missing_assets.len();
        MissingAssetGapReport {
            schema: "synth.missing-asset-gap-report/v1".to_string(),
            scanned_assets_dir: assets_dir.to_string_lossy().to_string(),
            existing_assets: existing_files.into_iter().collect(),
            total_referenced_assets: total_referenced,
            present_count,
            missing_count,
            is_ready_for_render: missing_count == 0,
            missing_assets,
        }
    }
}

fn classify_vfx_kind(token: &str) -> VfxKind {
    let lower = token.to_ascii_lowercase();
    if lower.contains("emf") || lower.contains("thermal") || lower.contains("infrared") {
        VfxKind::EmfSpectralOverlay
    } else if lower.contains("rain") || lower.contains("fluid") || lower.contains("water") {
        VfxKind::FluidOrWeather
    } else if lower.contains("pyro") || lower.contains("fire") || lower.contains("smoke") {
        VfxKind::PyroOrSmoke
    } else if lower.contains("cloth") || lower.contains("hair") || lower.contains("groom") {
        VfxKind::ClothOrGroom
    } else if lower.contains("destruct") || lower.contains("fracture") {
        VfxKind::DestructionOrPhysics
    } else if lower.contains("chart") || lower.contains("graph") || lower.contains("sankey") {
        VfxKind::DataVisualization
    } else {
        VfxKind::GeneralSim
    }
}

fn resolve_asset_candidate(project_root: &Path, assets_dir: &Path, asset_ref: &str) -> PathBuf {
    let p = Path::new(asset_ref);
    if p.is_absolute() {
        p.to_path_buf()
    } else if asset_ref.starts_with("assets/") {
        project_root.join(asset_ref)
    } else {
        assets_dir.join(asset_ref)
    }
}

fn collect_supported_assets_recursive(
    project_root: &Path,
    dir: &Path,
    out: &mut BTreeSet<String>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            collect_supported_assets_recursive(project_root, &path, out);
        } else if path.is_file() {
            let path_str = path.to_string_lossy();
            if AssetExtension::from_path(&path_str).is_some() {
                if let Ok(rel) = path.strip_prefix(project_root) {
                    out.insert(rel.to_string_lossy().replace('\\', "/"));
                } else {
                    out.insert(path_str.replace('\\', "/"));
                }
            }
        }
    }
}

/// Convenience builder for `BreakdownScheduleCube`.
pub fn build_breakdown_schedule_cube(
    project_id: &str,
    scenes: &[ParsedSceneAst],
) -> BreakdownScheduleCube {
    BreakdownScheduleCube::from_scenes(project_id, scenes)
}

// ============================================================================
// FR-SCR-03: CameraRigSpec, ShotListEntry & Real .10d Stage-Axis 180-Deg Rule
// ============================================================================

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum CameraRigType {
    Tripod,
    Dolly,
    Steadicam,
    Crane,
    Drone,
    Handheld,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ShotScale {
    ExtremeWide,
    WideEstablishing,
    MediumTwoShot,
    OverTheShoulder,
    CloseUp,
    ExtremeCloseUpInsert,
    IsometricCutaway,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CameraRigSpec {
    pub focal_length_mm: f32,
    pub sensor_width_mm: f32,
    pub f_stop: f32,
    pub position: [f32; 3],
    pub look_at: [f32; 3],
    pub rig_type: CameraRigType,
}

impl CameraRigSpec {
    /// Horizontal field of view in degrees from sensor width and focal length.
    pub fn horizontal_fov_deg(&self) -> f32 {
        if self.focal_length_mm <= 0.0 || self.sensor_width_mm <= 0.0 {
            return 0.0;
        }
        2.0 * (self.sensor_width_mm / (2.0 * self.focal_length_mm))
            .atan()
            .to_degrees()
    }

    /// Hyperfocal distance in meters for a given circle-of-confusion diameter in mm
    /// (typically `0.030` mm for 36mm full-frame sensors).
    pub fn hyperfocal_distance_m(&self, coc_mm: f32) -> f32 {
        if self.focal_length_mm <= 0.0 || self.f_stop <= 0.0 || coc_mm <= 0.0 {
            return 0.0;
        }
        let h_mm = (self.focal_length_mm * self.focal_length_mm) / (self.f_stop * coc_mm)
            + self.focal_length_mm;
        h_mm * 0.001
    }

    /// Planar XZ stage coordinates of the camera in `.10d` world space.
    pub fn position_xz(&self) -> [f64; 2] {
        [f64::from(self.position[0]), f64::from(self.position[2])]
    }

    /// Fail-closed optical and geometric validation of the virtual camera rig.
    pub fn validate(&self) -> Result<(), String> {
        if !self.focal_length_mm.is_finite() || self.focal_length_mm <= 0.0 {
            return Err("CameraRigSpec.focal_length_mm must be finite and > 0".to_string());
        }
        if !self.sensor_width_mm.is_finite() || self.sensor_width_mm <= 0.0 {
            return Err("CameraRigSpec.sensor_width_mm must be finite and > 0".to_string());
        }
        if !self.f_stop.is_finite() || self.f_stop <= 0.0 {
            return Err("CameraRigSpec.f_stop must be finite and > 0".to_string());
        }
        if !self.position.iter().all(|v| v.is_finite())
            || !self.look_at.iter().all(|v| v.is_finite())
        {
            return Err("CameraRigSpec position/look_at must be finite 3D coordinates".to_string());
        }
        let dx = self.look_at[0] - self.position[0];
        let dy = self.look_at[1] - self.position[1];
        let dz = self.look_at[2] - self.position[2];
        if (dx * dx + dy * dy + dz * dz) < 1e-8 {
            return Err("CameraRigSpec position and look_at cannot be coincident".to_string());
        }
        Ok(())
    }
}

/// Real 3D `.10d` conversational or action line-of-action between two stage actors.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StageAxis10d {
    pub actor_a_id: String,
    pub actor_a_pos: [f32; 3],
    pub actor_b_id: String,
    pub actor_b_pos: [f32; 3],
}

impl StageAxis10d {
    pub fn actor_a_xz(&self) -> [f64; 2] {
        [f64::from(self.actor_a_pos[0]), f64::from(self.actor_a_pos[2])]
    }

    pub fn actor_b_xz(&self) -> [f64; 2] {
        [f64::from(self.actor_b_pos[0]), f64::from(self.actor_b_pos[2])]
    }
}

/// Result of a real `.10d` stage-axis 180-degree line-of-action continuity check.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stage180CheckResult {
    pub passed: bool,
    pub degenerate_axis: bool,
    pub axis_length: f64,
    pub axis_angle_deg: f64,
    pub prev_signed_distance: f64,
    pub next_signed_distance: f64,
    pub mirrored_next_cam_xz: [f64; 2],
    pub diagnostic: String,
}

/// Real 3D `.10d` stage-axis 180-degree line-of-action continuity check (`FR-SCR-03`).
///
/// Computes the signed perpendicular distance of `prev_cam_xz` and `next_cam_xz` relative to
/// the actual rotated actor axis `actor_a_xz -> actor_b_xz` in `.10d` XZ stage coordinates.
/// Also computes `mirrored_next_cam_xz` by reflecting `next_cam_xz` across the exact rotated
/// axis so callers can auto-correct accidental axis crossings.
pub fn check_stage_180_rule(
    actor_a_xz: [f64; 2],
    actor_b_xz: [f64; 2],
    prev_cam_xz: [f64; 2],
    next_cam_xz: [f64; 2],
) -> Stage180CheckResult {
    let ax = actor_b_xz[0] - actor_a_xz[0];
    let az = actor_b_xz[1] - actor_a_xz[1];
    let axis_len = ax.hypot(az);

    if !axis_len.is_finite() || axis_len < 1e-6 {
        return Stage180CheckResult {
            passed: true,
            degenerate_axis: true,
            axis_length: axis_len,
            axis_angle_deg: 0.0,
            prev_signed_distance: 0.0,
            next_signed_distance: 0.0,
            mirrored_next_cam_xz: next_cam_xz,
            diagnostic: "Degenerate actor axis (< 1e-6 m): no defined 180-degree line of action"
                .to_string(),
        };
    }

    let ux = ax / axis_len;
    let uz = az / axis_len;
    // Left-hand unit normal in XZ plane: n = (-uz, ux)
    let nx = -uz;
    let nz = ux;

    let prev_signed = (prev_cam_xz[0] - actor_a_xz[0]) * nx + (prev_cam_xz[1] - actor_a_xz[1]) * nz;
    let next_signed = (next_cam_xz[0] - actor_a_xz[0]) * nx + (next_cam_xz[1] - actor_a_xz[1]) * nz;
    let axis_angle_deg = uz.atan2(ux).to_degrees();

    // Reflection of next_cam across the actor_a -> actor_b line
    let mirrored_next_cam_xz = [
        next_cam_xz[0] - 2.0 * next_signed * nx,
        next_cam_xz[1] - 2.0 * next_signed * nz,
    ];

    // Cameras sitting directly on the axis (within 1e-6 m) are neutral on-axis shots.
    let eps = 1e-6;
    let passed = prev_signed.abs() <= eps
        || next_signed.abs() <= eps
        || (prev_signed * next_signed) >= 0.0;

    let diagnostic = if passed {
        format!(
            "180-degree continuity OK along {:.2}-deg .10d axis (d_prev={:.3}m, d_next={:.3}m)",
            axis_angle_deg, prev_signed, next_signed
        )
    } else {
        format!(
            "STU-09 180-degree violation along {:.2}-deg .10d axis: camera crossed line of action (d_prev={:.3}m -> d_next={:.3}m); suggested mirrored XZ = [{:.3}, {:.3}]",
            axis_angle_deg, prev_signed, next_signed, mirrored_next_cam_xz[0], mirrored_next_cam_xz[1]
        )
    };

    Stage180CheckResult {
        passed,
        degenerate_axis: false,
        axis_length: axis_len,
        axis_angle_deg,
        prev_signed_distance: prev_signed,
        next_signed_distance: next_signed,
        mirrored_next_cam_xz,
        diagnostic,
    }
}

/// Reflect a camera XZ position across an arbitrary `.10d` actor line-of-action.
pub fn mirror_camera_across_stage_axis(
    actor_a_xz: [f64; 2],
    actor_b_xz: [f64; 2],
    cam_xz: [f64; 2],
) -> [f64; 2] {
    check_stage_180_rule(actor_a_xz, actor_b_xz, cam_xz, cam_xz).mirrored_next_cam_xz
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stage180Violation {
    pub scene_id: String,
    pub prev_shot_id: String,
    pub next_shot_id: String,
    pub check: Stage180CheckResult,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ShotListEntry {
    pub shot_id: String,
    pub scene_id: String,
    pub beat_id: String,
    pub scale: ShotScale,
    pub camera_rig: CameraRigSpec,
    pub stage_axis: Option<StageAxis10d>,
    pub is_neutral_bridge_shot: bool,
    pub start_flicks: u64,
    pub duration_flicks: u64,
    pub callouts: Vec<CalloutOverlaySpec>,
    pub fork_point: Option<InteractiveForkPoint>,
    pub recipe_digest_blake3: String,
}

impl ShotListEntry {
    pub fn end_flicks(&self) -> u64 {
        self.start_flicks.saturating_add(self.duration_flicks)
    }

    pub fn duration_seconds(&self) -> f64 {
        (self.duration_flicks as f64) / (FLICKS_PER_SECOND as f64)
    }

    /// Validate integer flick timing against Volume I §6.1 `story:ShotSpecShape`.
    pub fn validate_flick_timing(&self) -> Result<(), String> {
        if self.duration_flicks < MIN_SHOT_DURATION_FLICKS {
            return Err(format!(
                "Shot `{}` duration {} flicks is below minimum {} flicks (1 frame @ 30fps)",
                self.shot_id, self.duration_flicks, MIN_SHOT_DURATION_FLICKS
            ));
        }
        if self.start_flicks.checked_add(self.duration_flicks).is_none() {
            return Err(format!("Shot `{}` flick range overflows u64", self.shot_id));
        }
        Ok(())
    }

    /// Compute deterministic BLAKE3 dirty-shot recipe digest (`FR-PRV-05`).
    pub fn compute_recipe_digest(&self) -> String {
        let mut h = blake3::Hasher::new();
        h.update(self.shot_id.as_bytes());
        h.update(b"|");
        h.update(self.scene_id.as_bytes());
        h.update(b"|");
        h.update(self.beat_id.as_bytes());
        h.update(&self.start_flicks.to_le_bytes());
        h.update(&self.duration_flicks.to_le_bytes());
        h.update(&self.camera_rig.focal_length_mm.to_le_bytes());
        h.update(&self.camera_rig.sensor_width_mm.to_le_bytes());
        h.update(&self.camera_rig.f_stop.to_le_bytes());
        for c in self.camera_rig.position {
            h.update(&c.to_le_bytes());
        }
        for c in self.camera_rig.look_at {
            h.update(&c.to_le_bytes());
        }
        for co in &self.callouts {
            h.update(co.callout_id.as_bytes());
            h.update(&co.start_flicks.to_le_bytes());
            h.update(&co.duration_flicks.to_le_bytes());
        }
        if let Some(fp) = &self.fork_point {
            h.update(fp.deterministic_digest_blake3().as_bytes());
        }
        h.finalize().to_hex().to_string()
    }
}

/// Validate 180-degree line-of-action continuity across consecutive shots in the same scene
/// using each shot's real `.10d` `StageAxis10d`.
pub fn validate_shot_list_180_continuity(shots: &[ShotListEntry]) -> Vec<Stage180Violation> {
    let mut violations = Vec::new();
    let mut prev_by_scene: BTreeMap<&str, &ShotListEntry> = BTreeMap::new();

    for shot in shots {
        if shot.is_neutral_bridge_shot {
            // A neutral bridge shot intentionally resets the conversational axis.
            prev_by_scene.remove(shot.scene_id.as_str());
            continue;
        }
        if let Some(prev) = prev_by_scene.get(shot.scene_id.as_str()).copied() {
            if let Some(axis) = shot.stage_axis.as_ref().or(prev.stage_axis.as_ref()) {
                let res = check_stage_180_rule(
                    axis.actor_a_xz(),
                    axis.actor_b_xz(),
                    prev.camera_rig.position_xz(),
                    shot.camera_rig.position_xz(),
                );
                if !res.passed {
                    violations.push(Stage180Violation {
                        scene_id: shot.scene_id.clone(),
                        prev_shot_id: prev.shot_id.clone(),
                        next_shot_id: shot.shot_id.clone(),
                        check: res,
                    });
                }
            }
        }
        prev_by_scene.insert(shot.scene_id.as_str(), shot);
    }
    violations
}

/// Compile a flick-exact `Vec<ShotListEntry>` from parsed scenes and optional `.10d` stage axes.
pub fn compile_shot_list_from_scenes(
    scenes: &[ParsedSceneAst],
    stage_axes: &BTreeMap<String, StageAxis10d>,
    default_fps: u32,
) -> Vec<ShotListEntry> {
    let fps = default_fps.clamp(12, 120);
    let mut cursor_flicks = 0u64;
    let mut shots = Vec::with_capacity(scenes.len());

    for (idx, sc) in scenes.iter().enumerate() {
        let frames = ((sc.duration_seconds * f64::from(fps)).round() as u64).max(1);
        let duration_flicks = frames_to_flicks(frames, fps).max(MIN_SHOT_DURATION_FLICKS);
        let axis = stage_axes.get(&sc.scene_id).cloned();
        let look_at = if let Some(ref ax) = axis {
            [
                0.5 * (ax.actor_a_pos[0] + ax.actor_b_pos[0]),
                0.5 * (ax.actor_a_pos[1] + ax.actor_b_pos[1]) + 1.5,
                0.5 * (ax.actor_a_pos[2] + ax.actor_b_pos[2]),
            ]
        } else {
            [0.0, 1.5, 0.0]
        };

        let camera_rig = CameraRigSpec {
            focal_length_mm: 35.0,
            sensor_width_mm: 36.0,
            f_stop: 2.8,
            position: [sc.camera_xz[0] as f32, 1.6, sc.camera_xz[1] as f32],
            look_at,
            rig_type: CameraRigType::Dolly,
        };

        let mut entry = ShotListEntry {
            shot_id: format!("shot_{:03}_A", idx + 1),
            scene_id: sc.scene_id.clone(),
            beat_id: format!("beat_{:03}", idx + 1),
            scale: if idx == 0 {
                ShotScale::WideEstablishing
            } else {
                ShotScale::MediumTwoShot
            },
            camera_rig,
            stage_axis: axis,
            is_neutral_bridge_shot: false,
            start_flicks: cursor_flicks,
            duration_flicks,
            callouts: Vec::new(),
            fork_point: None,
            recipe_digest_blake3: String::new(),
        };
        entry.recipe_digest_blake3 = entry.compute_recipe_digest();
        cursor_flicks = cursor_flicks.saturating_add(duration_flicks);
        shots.push(entry);
    }

    shots
}

// ============================================================================
// FR-SCR-04: CalloutOverlaySpec (Graphic & Spatial Callout Layers)
// ============================================================================

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum CalloutOverlayKind {
    SpatialLeader3d,
    ExplodedBomOffset,
    StrataPeelM64,
    LowerThird,
    StatisticalChart,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CalloutOverlaySpec {
    pub callout_id: String,
    pub kind: CalloutOverlayKind,
    pub label: String,
    pub target_submesh_10d: Option<String>,
    pub anchor_world_xyz: Option<[f32; 3]>,
    pub explode_offset_m: Option<f32>,
    pub peel_strata_layers: Vec<String>,
    pub qudt_unit_iri: Option<String>,
    pub concept_node_iri: Option<String>,
    pub start_flicks: u64,
    pub duration_flicks: u64,
    pub audience_profiles: Vec<String>,
}

impl CalloutOverlaySpec {
    pub fn end_flicks(&self) -> u64 {
        self.start_flicks.saturating_add(self.duration_flicks)
    }

    /// Validate callout metadata, spatial anchors, and containment within its parent shot's flick range.
    pub fn validate(&self, shot_start_flicks: u64, shot_duration_flicks: u64) -> Result<(), String> {
        if self.callout_id.trim().is_empty() {
            return Err("CalloutOverlaySpec.callout_id cannot be empty".to_string());
        }
        if self.label.trim().is_empty() {
            return Err(format!("Callout `{}` label cannot be empty", self.callout_id));
        }
        if self.duration_flicks == 0 {
            return Err(format!(
                "Callout `{}` duration_flicks must be > 0",
                self.callout_id
            ));
        }
        let shot_end = shot_start_flicks.saturating_add(shot_duration_flicks);
        if self.start_flicks < shot_start_flicks || self.end_flicks() > shot_end {
            return Err(format!(
                "Callout `{}` flick window [{}..{}] exceeds parent shot window [{}..{}]",
                self.callout_id,
                self.start_flicks,
                self.end_flicks(),
                shot_start_flicks,
                shot_end
            ));
        }
        match self.kind {
            CalloutOverlayKind::SpatialLeader3d => {
                if self.target_submesh_10d.is_none() && self.anchor_world_xyz.is_none() {
                    return Err(format!(
                        "SpatialLeader3d callout `{}` requires `target_submesh_10d` or `anchor_world_xyz`",
                        self.callout_id
                    ));
                }
            }
            CalloutOverlayKind::ExplodedBomOffset => {
                let offset = self.explode_offset_m.unwrap_or(0.0);
                if !offset.is_finite() || offset <= 0.0 {
                    return Err(format!(
                        "ExplodedBomOffset callout `{}` requires positive finite `explode_offset_m`",
                        self.callout_id
                    ));
                }
            }
            CalloutOverlayKind::StrataPeelM64 => {
                if self.peel_strata_layers.is_empty() {
                    return Err(format!(
                        "StrataPeelM64 callout `{}` requires at least one layer in `peel_strata_layers`",
                        self.callout_id
                    ));
                }
            }
            CalloutOverlayKind::LowerThird | CalloutOverlayKind::StatisticalChart => {}
        }
        Ok(())
    }
}

// ============================================================================
// FR-SCR-05: InteractiveForkPoint (Branch A / Branch B Counterfactual Forks)
// ============================================================================

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum CounterfactualBranchId {
    BranchA,
    BranchB,
}

impl CounterfactualBranchId {
    pub fn graph_iri(self) -> &'static str {
        match self {
            Self::BranchA => STORY_BRANCH_A_GRAPH,
            Self::BranchB => STORY_BRANCH_B_GRAPH,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ObserverAffordance {
    GhostWitness,
    Addressee,
    CoActor,
    InspectStructure,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ForkBranchTarget {
    pub branch: CounterfactualBranchId,
    pub label: String,
    pub concept_dag_node_iri: String,
    pub concept_dag_node_hash: u64,
    pub branch_graph_iri: String,
    pub target_scene_id: String,
    pub target_shot_id: String,
    pub entry_flicks: u64,
}

impl ForkBranchTarget {
    pub fn new(
        branch: CounterfactualBranchId,
        label: impl Into<String>,
        concept_dag_node_iri: impl Into<String>,
        target_scene_id: impl Into<String>,
        target_shot_id: impl Into<String>,
        entry_flicks: u64,
    ) -> Self {
        let concept_dag_node_iri = concept_dag_node_iri.into();
        let concept_dag_node_hash = q_hash(&concept_dag_node_iri);
        Self {
            branch,
            label: label.into(),
            concept_dag_node_iri,
            concept_dag_node_hash,
            branch_graph_iri: branch.graph_iri().to_string(),
            target_scene_id: target_scene_id.into(),
            target_shot_id: target_shot_id.into(),
            entry_flicks,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct InteractiveForkPoint {
    pub fork_id: String,
    pub scene_id: String,
    pub trigger_flicks: u64,
    pub decision_window_flicks: u64,
    pub prompt_text: String,
    pub observer_affordance: ObserverAffordance,
    pub concept_dag_q42_path: String,
    pub branch_a: ForkBranchTarget,
    pub branch_b: ForkBranchTarget,
    pub default_linear_branch: CounterfactualBranchId,
}

impl InteractiveForkPoint {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        fork_id: impl Into<String>,
        scene_id: impl Into<String>,
        trigger_flicks: u64,
        decision_window_flicks: u64,
        prompt_text: impl Into<String>,
        observer_affordance: ObserverAffordance,
        concept_dag_q42_path: impl Into<String>,
        branch_a: ForkBranchTarget,
        branch_b: ForkBranchTarget,
        default_linear_branch: CounterfactualBranchId,
    ) -> Self {
        Self {
            fork_id: fork_id.into(),
            scene_id: scene_id.into(),
            trigger_flicks,
            decision_window_flicks,
            prompt_text: prompt_text.into(),
            observer_affordance,
            concept_dag_q42_path: concept_dag_q42_path.into(),
            branch_a,
            branch_b,
            default_linear_branch,
        }
    }

    /// Deterministic fallback branch used for Linear Video exports (`CanonicalLinearPath`)
    /// or when an interactive viewer lets the decision window expire.
    pub fn resolve_linear_fallback(&self) -> &ForkBranchTarget {
        match self.default_linear_branch {
            CounterfactualBranchId::BranchA => &self.branch_a,
            CounterfactualBranchId::BranchB => &self.branch_b,
        }
    }

    /// Resolve an interactive observer choice, falling back deterministically to
    /// `default_linear_branch` when `choice` is `None`.
    pub fn resolve_branch(&self, choice: Option<CounterfactualBranchId>) -> &ForkBranchTarget {
        match choice.unwrap_or(self.default_linear_branch) {
            CounterfactualBranchId::BranchA => &self.branch_a,
            CounterfactualBranchId::BranchB => &self.branch_b,
        }
    }

    /// Fail-closed validation of Branch A / Branch B bindings against `concept_dag.q42` nodes.
    pub fn validate(&self, known_concept_iris: Option<&BTreeSet<String>>) -> Result<(), String> {
        if self.fork_id.trim().is_empty() {
            return Err("InteractiveForkPoint.fork_id cannot be empty".to_string());
        }
        if self.scene_id.trim().is_empty() {
            return Err(format!("Fork `{}` scene_id cannot be empty", self.fork_id));
        }
        if self.decision_window_flicks == 0 {
            return Err(format!(
                "Fork `{}` decision_window_flicks must be > 0",
                self.fork_id
            ));
        }
        if !self.concept_dag_q42_path.ends_with(".q42") {
            return Err(format!(
                "Fork `{}` concept_dag_q42_path `{}` must point to a .q42 vault",
                self.fork_id, self.concept_dag_q42_path
            ));
        }
        if self.branch_a.branch != CounterfactualBranchId::BranchA {
            return Err(format!(
                "Fork `{}` branch_a must have CounterfactualBranchId::BranchA",
                self.fork_id
            ));
        }
        if self.branch_b.branch != CounterfactualBranchId::BranchB {
            return Err(format!(
                "Fork `{}` branch_b must have CounterfactualBranchId::BranchB",
                self.fork_id
            ));
        }
        if self.branch_a.branch_graph_iri != STORY_BRANCH_A_GRAPH {
            return Err(format!(
                "Fork `{}` branch_a graph IRI `{}` != `{STORY_BRANCH_A_GRAPH}`",
                self.fork_id, self.branch_a.branch_graph_iri
            ));
        }
        if self.branch_b.branch_graph_iri != STORY_BRANCH_B_GRAPH {
            return Err(format!(
                "Fork `{}` branch_b graph IRI `{}` != `{STORY_BRANCH_B_GRAPH}`",
                self.fork_id, self.branch_b.branch_graph_iri
            ));
        }
        if self.branch_a.concept_dag_node_iri.trim().is_empty()
            || self.branch_b.concept_dag_node_iri.trim().is_empty()
        {
            return Err(format!(
                "Fork `{}` Branch A and Branch B must bind non-empty concept_dag.q42 node IRIs",
                self.fork_id
            ));
        }
        if self.branch_a.concept_dag_node_iri == self.branch_b.concept_dag_node_iri {
            return Err(format!(
                "Fork `{}` Branch A and Branch B cannot bind the exact same concept_dag.q42 node `{}`",
                self.fork_id, self.branch_a.concept_dag_node_iri
            ));
        }
        if self.branch_a.concept_dag_node_hash != q_hash(&self.branch_a.concept_dag_node_iri) {
            return Err(format!(
                "Fork `{}` branch_a concept_dag_node_hash mismatch",
                self.fork_id
            ));
        }
        if self.branch_b.concept_dag_node_hash != q_hash(&self.branch_b.concept_dag_node_iri) {
            return Err(format!(
                "Fork `{}` branch_b concept_dag_node_hash mismatch",
                self.fork_id
            ));
        }
        if let Some(known) = known_concept_iris {
            if !known.contains(&self.branch_a.concept_dag_node_iri) {
                return Err(format!(
                    "Fork `{}` branch_a node `{}` not found in concept_dag.q42",
                    self.fork_id, self.branch_a.concept_dag_node_iri
                ));
            }
            if !known.contains(&self.branch_b.concept_dag_node_iri) {
                return Err(format!(
                    "Fork `{}` branch_b node `{}` not found in concept_dag.q42",
                    self.fork_id, self.branch_b.concept_dag_node_iri
                ));
            }
        }
        Ok(())
    }

    pub fn deterministic_digest_blake3(&self) -> String {
        let mut h = blake3::Hasher::new();
        h.update(self.fork_id.as_bytes());
        h.update(b"|");
        h.update(self.scene_id.as_bytes());
        h.update(&self.trigger_flicks.to_le_bytes());
        h.update(&self.decision_window_flicks.to_le_bytes());
        h.update(self.branch_a.concept_dag_node_iri.as_bytes());
        h.update(b"|");
        h.update(self.branch_b.concept_dag_node_iri.as_bytes());
        h.update(&[match self.default_linear_branch {
            CounterfactualBranchId::BranchA => 0u8,
            CounterfactualBranchId::BranchB => 1u8,
        }]);
        h.finalize().to_hex().to_string()
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::script_sync::parse_fountain_scenes;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "synth_breakdown_cube_{label}_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn test_breakdown_schedule_cube_full_extraction() {
        let fountain = "\
INT. WORKSHOP BAY - DUSK
/* synth:camera_xz=1.2, -3.5 */

NARRATOR (V.O.)
Thermal recovery halves municipal energy waste.

MECHANIC
Let us inspect the manifold pressure gauge now.

EXT. CREEK CROSSING - DAWN
/* synth:camera_xz=2.0, -4.0 */

MECHANIC
Notice how the stormwater swale slows runoff into the creek.
";
        let mut scenes = parse_fountain_scenes(fountain);
        assert_eq!(scenes.len(), 2);

        scenes[0].custom_vibe_blocking = "\
character::Actor_001
wardrobe::mechanic/WorkshopApron
prop::Device_001_AermpSkid_10d
emf::overlay(thermal_skid, pass::InfraredThermalGradient);
vfx::SteamPlume
foley::PumpHumAndRainPatter
music::WarmAcousticCello
assets/bundles/workshop_scene.hmc
"
        .to_string();

        scenes[1].custom_vibe_blocking = "\
wardrobe::mechanic/MuddyRaincoat
sim::StormwaterFluidRunoff
ambience::DawnCreekBirds
"
        .to_string();

        let cube = build_breakdown_schedule_cube("did:q42:story:thermal-demo", &scenes);
        assert_eq!(cube.scene_count, 2);
        assert_eq!(cube.flick_rate_per_second, 705_600_000);
        assert!(cube.total_duration_flicks > 0);

        let s0 = &cube.scenes[0];
        assert_eq!(s0.interior_exterior, InteriorExterior::Interior);
        assert_eq!(s0.location, "WORKSHOP BAY");
        assert_eq!(s0.time_of_day, TimeOfDay::Dusk);
        assert!((s0.solar_elevation_deg - (-2.5)).abs() < 1e-4);
        assert!(s0.cast.iter().any(|c| c.character_slug == "narrator" && c.has_voiceover));
        assert!(s0.cast.iter().any(|c| c.character_slug == "mechanic" && c.has_on_camera_dialogue));
        assert!(s0.wardrobe.iter().any(|w| w.wardrobe_state == "WorkshopApron"));
        assert!(s0.props.iter().any(|p| p.name == "Device_001_AermpSkid_10d"));
        assert!(s0.vfx.iter().any(|v| v.kind == VfxKind::EmfSpectralOverlay));
        assert!(s0.vfx.iter().any(|v| v.description == "SteamPlume"));
        assert!(s0.audio_foley.iter().any(|a| a.kind == AudioCueKind::Foley));
        assert!(s0.audio_foley.iter().any(|a| a.kind == AudioCueKind::Music));
        assert!(s0.audio_foley.iter().any(|a| a.kind == AudioCueKind::RoomTone));
        assert!(s0.referenced_assets.iter().any(|r| r == "assets/bundles/workshop_scene.hmc"));

        let s1 = &cube.scenes[1];
        assert_eq!(s1.interior_exterior, InteriorExterior::Exterior);
        assert_eq!(s1.location, "CREEK CROSSING");
        assert_eq!(s1.time_of_day, TimeOfDay::Dawn);
        assert!(s1.wardrobe.iter().any(|w| w.wardrobe_state == "MuddyRaincoat"));
        assert!(s1.vfx.iter().any(|v| v.kind == VfxKind::FluidOrWeather));
        assert!(s1.audio_foley.iter().any(|a| a.kind == AudioCueKind::Ambience));
    }

    #[test]
    fn test_missing_asset_gap_report_scans_assets_dir() {
        let tmp = unique_temp_dir("gap_scan");
        let scenes = vec![ParsedSceneAst {
            scene_id: "scene_01".to_string(),
            heading: "INT. SOLAR LAB - DAY".to_string(),
            dialogue_lines: vec![("ENGINEER".to_string(), "Battery voltage is nominal.".to_string())],
            custom_vibe_blocking: "\
prop::InverterRack
assets/bundles/solar_lab_master.hmc
foley::RelayClick
"
            .to_string(),
            duration_seconds: 4.0,
            camera_xz: [0.0, -3.0],
        }];

        let cube = BreakdownScheduleCube::from_scenes("did:q42:story:solar", &scenes);

        // Create only two of the referenced assets on disk
        let existing_char = tmp.join("assets/characters/engineer.10d");
        let existing_bundle = tmp.join("assets/bundles/solar_lab_master.hmc");
        fs::create_dir_all(existing_char.parent().unwrap()).unwrap();
        fs::create_dir_all(existing_bundle.parent().unwrap()).unwrap();
        fs::write(&existing_char, b"10D\0stub_payload").unwrap();
        fs::write(&existing_bundle, b"HMC\0stub_payload").unwrap();

        let report = cube.scan_missing_assets(&tmp);
        assert_eq!(report.present_count, 2);
        assert!(report.missing_count >= 4);
        assert!(!report.is_ready_for_render);
        assert!(report
            .missing_assets
            .iter()
            .any(|m| m.asset_ref == "assets/locations/solar_lab.10d"
                && m.extension == AssetExtension::TenD
                && m.category == AssetCategory::LocationStage));
        assert!(report
            .missing_assets
            .iter()
            .any(|m| m.asset_ref.contains("inverter")
                && m.extension == AssetExtension::TenD));
        assert!(report
            .missing_assets
            .iter()
            .any(|m| m.asset_ref == "assets/audio/foley_relayclick.qac"
                && m.extension == AssetExtension::Qac
                && m.recommended_pipeline == BootstrapPipeline::LocalQacAudioSynthesis));
        for desc in &report.missing_assets {
            assert_eq!(desc.recipe_digest_blake3.len(), 64);
            assert!(desc.suggested_command.contains(&desc.asset_ref));
        }

        // Now populate all missing assets and confirm report turns ready
        for desc in &report.missing_assets {
            let full = tmp.join(&desc.asset_ref);
            fs::create_dir_all(full.parent().unwrap()).unwrap();
            fs::write(&full, b"populated").unwrap();
        }
        let report_ready = cube.scan_missing_assets(&tmp);
        assert_eq!(report_ready.missing_count, 0);
        assert!(report_ready.is_ready_for_render);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_real_rotated_stage_axis_180_rule_and_auto_mirror() {
        // Rotated 53.13-degree diagonal actor axis in .10d XZ space:
        // Actor A at (1.0, 1.0), Actor B at (4.0, 5.0) => dir = (3, 4), unit normal = (-0.8, 0.6)
        let actor_a = [1.0, 1.0];
        let actor_b = [4.0, 5.0];

        // Camera 1 on positive-normal side: midpoint (2.5, 3.0) + 2.0 * (-0.8, 0.6) = (0.9, 4.2)
        let cam_1 = [0.9, 4.2];
        // Camera 2 also on positive-normal side: (0.1, 3.6)
        let cam_2_ok = [0.1, 3.6];
        // Camera 3 crosses to negative-normal side: midpoint (2.5, 3.0) - 2.0 * (-0.8, 0.6) = (4.1, 1.8)
        // Note: a naive hardcoded [0,0]->[2,0] X-axis check would FALSELY pass cam_1 (z=4.2 > 0) -> cam_3 (z=1.8 > 0)!
        let cam_3_violation = [4.1, 1.8];

        let ok = check_stage_180_rule(actor_a, actor_b, cam_1, cam_2_ok);
        assert!(ok.passed, "expected same-side cameras on rotated axis to pass");
        assert!((ok.axis_angle_deg - 53.1301).abs() < 0.01);
        assert!((ok.axis_length - 5.0).abs() < 1e-6);

        let fail = check_stage_180_rule(actor_a, actor_b, cam_1, cam_3_violation);
        assert!(!fail.passed, "expected rotated-axis crossing to be detected");
        assert!(fail.prev_signed_distance > 0.0);
        assert!(fail.next_signed_distance < 0.0);

        // Reflecting the violating camera across the rotated axis must restore 180-degree continuity
        let fixed = check_stage_180_rule(actor_a, actor_b, cam_1, fail.mirrored_next_cam_xz);
        assert!(fixed.passed, "mirrored camera across rotated axis must pass");
        assert!((fail.mirrored_next_cam_xz[0] - 0.9).abs() < 1e-6);
        assert!((fail.mirrored_next_cam_xz[1] - 4.2).abs() < 1e-6);

        // Verify ShotListEntry continuity validator with real StageAxis10d
        let axis = StageAxis10d {
            actor_a_id: "Actor_A".to_string(),
            actor_a_pos: [1.0, 0.0, 1.0],
            actor_b_id: "Actor_B".to_string(),
            actor_b_pos: [4.0, 0.0, 5.0],
        };
        let shot1 = ShotListEntry {
            shot_id: "shot_01".to_string(),
            scene_id: "scene_01".to_string(),
            beat_id: "beat_01".to_string(),
            scale: ShotScale::MediumTwoShot,
            camera_rig: CameraRigSpec {
                focal_length_mm: 35.0,
                sensor_width_mm: 36.0,
                f_stop: 2.8,
                position: [cam_1[0] as f32, 1.6, cam_1[1] as f32],
                look_at: [2.5, 1.5, 3.0],
                rig_type: CameraRigType::Steadicam,
            },
            stage_axis: Some(axis.clone()),
            is_neutral_bridge_shot: false,
            start_flicks: 0,
            duration_flicks: FLICKS_PER_SECOND * 3,
            callouts: Vec::new(),
            fork_point: None,
            recipe_digest_blake3: String::new(),
        };
        let mut shot2 = shot1.clone();
        shot2.shot_id = "shot_02".to_string();
        shot2.camera_rig.position = [cam_3_violation[0] as f32, 1.6, cam_3_violation[1] as f32];
        shot2.start_flicks = FLICKS_PER_SECOND * 3;

        let violations = validate_shot_list_180_continuity(&[shot1.clone(), shot2.clone()]);
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].prev_shot_id, "shot_01");
        assert_eq!(violations[0].next_shot_id, "shot_02");

        // Inserting a neutral bridge shot permits intentional axis crossing
        let mut bridge = shot1.clone();
        bridge.shot_id = "shot_bridge".to_string();
        bridge.is_neutral_bridge_shot = true;
        let cleared = validate_shot_list_180_continuity(&[shot1, bridge, shot2]);
        assert!(cleared.is_empty());
    }

    #[test]
    fn test_camera_rig_and_callout_validation() {
        let rig = CameraRigSpec {
            focal_length_mm: 50.0,
            sensor_width_mm: 36.0,
            f_stop: 2.0,
            position: [0.0, 1.6, -4.0],
            look_at: [0.0, 1.5, 0.0],
            rig_type: CameraRigType::Crane,
        };
        assert!(rig.validate().is_ok());
        assert!((rig.horizontal_fov_deg() - 39.59775).abs() < 0.01);
        assert!(rig.hyperfocal_distance_m(0.030) > 40.0);

        let callout = CalloutOverlaySpec {
            callout_id: "callout_heat_exchanger".to_string(),
            kind: CalloutOverlayKind::SpatialLeader3d,
            label: "Heat Exchanger Manifold (68.0 deg C)".to_string(),
            target_submesh_10d: Some("Device_001_AermpSkid_10d::socket::HeatExchanger".to_string()),
            anchor_world_xyz: Some([1.2, 0.8, 0.4]),
            explode_offset_m: None,
            peel_strata_layers: Vec::new(),
            qudt_unit_iri: Some("http://qudt.org/vocab/unit/DEG_C".to_string()),
            concept_node_iri: Some("urn:qualia:claim:0x55_cogenefficiency".to_string()),
            start_flicks: FLICKS_PER_SECOND,
            duration_flicks: FLICKS_PER_SECOND * 2,
            audience_profiles: vec!["Citizen_Explainer".to_string(), "Practitioner_Technician".to_string()],
        };
        assert!(callout.validate(0, FLICKS_PER_SECOND * 4).is_ok());
        // Out of parent shot bounds must fail closed
        assert!(callout.validate(0, FLICKS_PER_SECOND * 2).is_err());
    }

    #[test]
    fn test_interactive_fork_point_branch_ab_validation() {
        let branch_a = ForkBranchTarget::new(
            CounterfactualBranchId::BranchA,
            "Branch A: Status-Quo Administrative Observation",
            "urn:qualia:concept:civics:branch_a_status_quo",
            "scene_03a",
            "shot_03a_01",
            FLICKS_PER_SECOND * 12,
        );
        let branch_b = ForkBranchTarget::new(
            CounterfactualBranchId::BranchB,
            "Branch B: Community Grounds Infrastructure Deployment",
            "urn:qualia:concept:civics:branch_b_community_grounds",
            "scene_03b",
            "shot_03b_01",
            FLICKS_PER_SECOND * 12,
        );

        let fork = InteractiveForkPoint::new(
            "fork_civics_01",
            "scene_02",
            FLICKS_PER_SECOND * 10,
            FLICKS_PER_SECOND * 2,
            "Compare administrative status quo vs. community grounds infrastructure?",
            ObserverAffordance::CoActor,
            "ontology/concept_dag.q42",
            branch_a,
            branch_b,
            CounterfactualBranchId::BranchA,
        );

        let mut known_nodes = BTreeSet::new();
        known_nodes.insert("urn:qualia:concept:civics:branch_a_status_quo".to_string());
        known_nodes.insert("urn:qualia:concept:civics:branch_b_community_grounds".to_string());

        assert!(fork.validate(Some(&known_nodes)).is_ok());
        assert_eq!(
            fork.resolve_linear_fallback().branch,
            CounterfactualBranchId::BranchA
        );
        assert_eq!(
            fork.resolve_branch(Some(CounterfactualBranchId::BranchB))
                .target_scene_id,
            "scene_03b"
        );
        assert_eq!(fork.resolve_branch(None).target_scene_id, "scene_03a");
        assert_eq!(fork.deterministic_digest_blake3().len(), 64);

        // Missing node in concept_dag.q42 must fail closed
        let mut incomplete_nodes = BTreeSet::new();
        incomplete_nodes.insert("urn:qualia:concept:civics:branch_a_status_quo".to_string());
        assert!(fork.validate(Some(&incomplete_nodes)).is_err());

        // Identical Branch A and Branch B concept nodes must fail closed
        let mut bad_fork = fork.clone();
        bad_fork.branch_b.concept_dag_node_iri = bad_fork.branch_a.concept_dag_node_iri.clone();
        bad_fork.branch_b.concept_dag_node_hash = bad_fork.branch_a.concept_dag_node_hash;
        assert!(bad_fork.validate(None).is_err());
    }
}
