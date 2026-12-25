// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

use super::digest_validation::{
    default_shutter_angle_deg, default_target_lufs, validate_blake3_hex, BibleValidationIssue,
};
use crate::story::bible_and_script::StyleEmfBibleEntry;

/// Perceptual Oklch swatch bound to a physical `.emf` v4 chromophore URI (Vol I §4.2–4.3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OklchChromophoreSwatch {
    pub swatch_id: String,
    /// Perceptual lightness `L` in `[0.0, 1.0]`.
    pub lightness_l: f32,
    /// Perceptual chroma `C` in `[0.0, 0.45]`.
    pub chroma_c: f32,
    /// Perceptual hue angle `h` in `[0.0, 360.0]`.
    pub hue_deg: f32,
    /// Physical chromophore / spectral profile URI (e.g. `qualia://emf/chromophore/...`).
    pub chromophore_uri: String,
}

impl OklchChromophoreSwatch {
    pub fn validate(&self, owner_id: &str) -> Vec<BibleValidationIssue> {
        let mut issues = Vec::new();
        if self.swatch_id.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "OklchChromophoreSwatch",
                owner_id,
                "swatch_id must not be empty",
            ));
        }
        if !self.lightness_l.is_finite() || !(0.0..=1.0).contains(&self.lightness_l) {
            issues.push(BibleValidationIssue::new(
                "OklchChromophoreSwatch",
                owner_id,
                format!(
                    "swatch `{}` lightness_l must be finite in [0.0, 1.0] (got {})",
                    self.swatch_id, self.lightness_l
                ),
            ));
        }
        if !self.chroma_c.is_finite() || !(0.0..=0.45).contains(&self.chroma_c) {
            issues.push(BibleValidationIssue::new(
                "OklchChromophoreSwatch",
                owner_id,
                format!(
                    "swatch `{}` chroma_c must be finite in [0.0, 0.45] (got {})",
                    self.swatch_id, self.chroma_c
                ),
            ));
        }
        if !self.hue_deg.is_finite() || !(0.0..=360.0).contains(&self.hue_deg) {
            issues.push(BibleValidationIssue::new(
                "OklchChromophoreSwatch",
                owner_id,
                format!(
                    "swatch `{}` hue_deg must be finite in [0.0, 360.0] (got {})",
                    self.swatch_id, self.hue_deg
                ),
            ));
        }
        let uri = self.chromophore_uri.trim();
        if uri.is_empty() || uri.starts_with('#') || !uri.contains(':') {
            issues.push(BibleValidationIssue::new(
                "OklchChromophoreSwatch",
                owner_id,
                format!(
                    "swatch `{}` chromophore_uri `{}` must be a valid physical chromophore URI (not raw hex)",
                    self.swatch_id, self.chromophore_uri
                ),
            ));
        }
        issues
    }
}

/// Reference to a tetrahedral `.cube` 3D Show LUT with validated grid size (17/33/65) and BLAKE3.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CubeLut3dRef {
    pub lut_id: String,
    pub path: String,
    /// Must be one of the canonical tetrahedral LUT dimensions: `17`, `33`, or `65`.
    pub grid_size: u16,
    pub blake3_hex: String,
}

impl CubeLut3dRef {
    pub fn validate(&self, style_id: &str) -> Vec<BibleValidationIssue> {
        let mut issues = Vec::new();
        if self.lut_id.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "CubeLut3dRef",
                style_id,
                "lut_id must not be empty",
            ));
        }
        let path = self.path.trim();
        if path.is_empty() || !path.ends_with(".cube") {
            issues.push(BibleValidationIssue::new(
                "CubeLut3dRef",
                style_id,
                format!("CubeLut3dRef path `{}` must end with `.cube`", self.path),
            ));
        }
        if !matches!(self.grid_size, 17 | 33 | 65) {
            issues.push(BibleValidationIssue::new(
                "CubeLut3dRef",
                style_id,
                format!(
                    "CubeLut3dRef grid_size must be 17, 33, or 65 (got {})",
                    self.grid_size
                ),
            ));
        }
        if let Err(e) = validate_blake3_hex(&self.blake3_hex, "show_lut.blake3_hex") {
            issues.push(BibleValidationIssue::new("CubeLut3dRef", style_id, e));
        }
        issues
    }
}

/// Virtual cinematography & curated optical lens kit (Vol I §4.3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpticalLensKitSpec {
    pub kit_id: String,
    pub focal_lengths_mm: Vec<f32>,
    pub t_stop: f32,
    /// `1.0` for spherical primes, `1.33`/`1.5`/`2.0` for anamorphic optics.
    pub anamorphic_squeeze: f32,
    pub sensor_width_mm: f32,
    pub sensor_height_mm: f32,
    #[serde(default = "default_shutter_angle_deg")]
    pub shutter_angle_deg: f32,
}

impl OpticalLensKitSpec {
    pub fn validate(&self, style_id: &str) -> Vec<BibleValidationIssue> {
        let mut issues = Vec::new();
        if self.kit_id.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "OpticalLensKitSpec",
                style_id,
                "kit_id must not be empty",
            ));
        }
        if self.focal_lengths_mm.is_empty() {
            issues.push(BibleValidationIssue::new(
                "OpticalLensKitSpec",
                style_id,
                "focal_lengths_mm must contain at least one calibrated focal length",
            ));
        }
        for &fl in &self.focal_lengths_mm {
            if !fl.is_finite() || !(8.0..=600.0).contains(&fl) {
                issues.push(BibleValidationIssue::new(
                    "OpticalLensKitSpec",
                    style_id,
                    format!("focal length must be finite in [8.0, 600.0] mm (got {fl})"),
                ));
            }
        }
        if !self.t_stop.is_finite() || !(0.95..=32.0).contains(&self.t_stop) {
            issues.push(BibleValidationIssue::new(
                "OpticalLensKitSpec",
                style_id,
                format!("t_stop must be finite in [0.95, 32.0] (got {})", self.t_stop),
            ));
        }
        if !self.anamorphic_squeeze.is_finite() || !(1.0..=2.5).contains(&self.anamorphic_squeeze) {
            issues.push(BibleValidationIssue::new(
                "OpticalLensKitSpec",
                style_id,
                format!(
                    "anamorphic_squeeze must be finite in [1.0, 2.5] (got {})",
                    self.anamorphic_squeeze
                ),
            ));
        }
        if !self.sensor_width_mm.is_finite() || !(4.0..=70.0).contains(&self.sensor_width_mm) {
            issues.push(BibleValidationIssue::new(
                "OpticalLensKitSpec",
                style_id,
                format!(
                    "sensor_width_mm must be finite in [4.0, 70.0] (got {})",
                    self.sensor_width_mm
                ),
            ));
        }
        if !self.sensor_height_mm.is_finite() || !(3.0..=56.0).contains(&self.sensor_height_mm) {
            issues.push(BibleValidationIssue::new(
                "OpticalLensKitSpec",
                style_id,
                format!(
                    "sensor_height_mm must be finite in [3.0, 56.0] (got {})",
                    self.sensor_height_mm
                ),
            ));
        }
        if !self.shutter_angle_deg.is_finite()
            || !(11.25..=360.0).contains(&self.shutter_angle_deg)
        {
            issues.push(BibleValidationIssue::new(
                "OpticalLensKitSpec",
                style_id,
                format!(
                    "shutter_angle_deg must be finite in [11.25, 360.0] (got {})",
                    self.shutter_angle_deg
                ),
            ));
        }
        issues
    }
}

/// Sonic & musical direction specification for `.qac` acoustic stems (Vol I §4.3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SonicDirectionQacSpec {
    pub reverb_rt60_s: f32,
    pub noise_floor_dbfs: f32,
    pub motif_bpm: f32,
    /// Target integrated loudness in LUFS (defaults to `-23.0` EBU R128 broadcast).
    #[serde(default = "default_target_lufs")]
    pub target_lufs: f32,
    #[serde(default)]
    pub musical_key: Option<String>,
    #[serde(default)]
    pub earcon_palette_uri: Option<String>,
}

impl SonicDirectionQacSpec {
    pub fn validate(&self, style_id: &str) -> Vec<BibleValidationIssue> {
        let mut issues = Vec::new();
        if !self.reverb_rt60_s.is_finite() || !(0.05..=12.0).contains(&self.reverb_rt60_s) {
            issues.push(BibleValidationIssue::new(
                "SonicDirectionQacSpec",
                style_id,
                format!(
                    "reverb_rt60_s must be finite in [0.05, 12.0] s (got {})",
                    self.reverb_rt60_s
                ),
            ));
        }
        if !self.noise_floor_dbfs.is_finite()
            || !(-120.0..=-30.0).contains(&self.noise_floor_dbfs)
        {
            issues.push(BibleValidationIssue::new(
                "SonicDirectionQacSpec",
                style_id,
                format!(
                    "noise_floor_dbfs must be finite in [-120.0, -30.0] dBFS (got {})",
                    self.noise_floor_dbfs
                ),
            ));
        }
        if !self.motif_bpm.is_finite() || !(30.0..=240.0).contains(&self.motif_bpm) {
            issues.push(BibleValidationIssue::new(
                "SonicDirectionQacSpec",
                style_id,
                format!(
                    "motif_bpm must be finite in [30.0, 240.0] (got {})",
                    self.motif_bpm
                ),
            ));
        }
        if !self.target_lufs.is_finite() || !(-30.0..=-10.0).contains(&self.target_lufs) {
            issues.push(BibleValidationIssue::new(
                "SonicDirectionQacSpec",
                style_id,
                format!(
                    "target_lufs must be finite in [-30.0, -10.0] LUFS (got {})",
                    self.target_lufs
                ),
            ));
        }
        issues
    }
}

/// Aesthetic & rendering execution modality (Vol I §4.3 & §6.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RenderModalityV2 {
    ModeACg3dNative,
    ModeBHybrid3dGuidedVideo,
    ModeCStylized2dMotionGraphics,
}

impl RenderModalityV2 {
    pub fn n3_iri(self) -> &'static str {
        match self {
            Self::ModeACg3dNative => "story:ModeCg3dNative",
            Self::ModeBHybrid3dGuidedVideo => "story:ModeHybrid3dGuidedVideo",
            Self::ModeCStylized2dMotionGraphics => "story:Mode2dMotionGraphics",
        }
    }
}

/// Full Volume I §4.3 Visual, Optical & Sonic Style Bible extending `StyleEmfBibleEntry`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StyleBibleSpecV2 {
    #[serde(flatten)]
    pub core: StyleEmfBibleEntry,
    pub working_color_space: String,
    pub highlight_rolloff: String,
    pub render_modality: RenderModalityV2,
    pub chromophore_swatches: Vec<OklchChromophoreSwatch>,
    pub show_lut: CubeLut3dRef,
    pub optical_lens_kit: OpticalLensKitSpec,
    pub sonic_direction: SonicDirectionQacSpec,
}

impl StyleBibleSpecV2 {
    pub fn validate(&self) -> Vec<BibleValidationIssue> {
        let mut issues = Vec::new();
        let id = self.core.id.as_str();
        if id.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "StyleBibleSpecV2",
                "<missing-id>",
                "style core.id must not be empty",
            ));
        }
        if self.core.emf_surface_profile_uri.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "StyleBibleSpecV2",
                id,
                "emf_surface_profile_uri must not be empty",
            ));
        }
        if self.core.uses_legacy_hex_color_truth {
            issues.push(BibleValidationIssue::new(
                "StyleBibleSpecV2",
                id,
                "legacy hex color truth is prohibited; use Oklch + .emf v4 spectral chromophores",
            ));
        }
        if !self.core.schema134_biophysical_valid {
            issues.push(BibleValidationIssue::new(
                "StyleBibleSpecV2",
                id,
                "schema134_biophysical_valid must be true for StyleBibleSpecV2 admission",
            ));
        }
        if !(1500..=20000).contains(&self.core.key_illuminant_kelvin) {
            issues.push(BibleValidationIssue::new(
                "StyleBibleSpecV2",
                id,
                format!(
                    "key_illuminant_kelvin must be in [1500, 20000] K (got {})",
                    self.core.key_illuminant_kelvin
                ),
            ));
        }
        if self.working_color_space.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "StyleBibleSpecV2",
                id,
                "working_color_space must not be empty (e.g. ACEScg)",
            ));
        }
        if self.highlight_rolloff.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "StyleBibleSpecV2",
                id,
                "highlight_rolloff must not be empty (e.g. AgX or ACES-2.0)",
            ));
        }
        if self.chromophore_swatches.is_empty() {
            issues.push(BibleValidationIssue::new(
                "StyleBibleSpecV2",
                id,
                "chromophore_swatches must contain at least one OklchChromophoreSwatch",
            ));
        }
        for swatch in &self.chromophore_swatches {
            issues.extend(swatch.validate(id));
        }
        issues.extend(self.show_lut.validate(id));
        issues.extend(self.optical_lens_kit.validate(id));
        issues.extend(self.sonic_direction.validate(id));
        issues
    }
}
