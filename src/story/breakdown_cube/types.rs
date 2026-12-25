// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::story_bible::FLICKS_PER_SECOND;
use serde::{Deserialize, Serialize};

/// Minimum single-frame shot duration in flicks at 30 fps (`705_600_000 / 30 = 23_520_000`),
/// matching Volume I §6.1 `story:ShotSpecShape` (`sh:minInclusive 23520000`).
pub const MIN_SHOT_DURATION_FLICKS: u64 = FLICKS_PER_SECOND / 30;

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
