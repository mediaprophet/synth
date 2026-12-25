// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::story_bible::AudiencePresetKind;
use serde::{Deserialize, Serialize};

use super::guardianship::GuardianshipBinding;
use super::profile::{
    audience_preset_serde, audience_preset_slug, EpistemicRhetoricalMode, LocaleMetadata,
    VestibularMotionClass, VisualAbstractionEnvelope, HARDING_FLASH_LIMIT_HZ,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudienceProfileSpec {
    #[serde(with = "audience_preset_serde")]
    pub preset: AudiencePresetKind,
    pub preset_slug: String,
    pub developmental_tier: String,
    pub rhetorical_mode: EpistemicRhetoricalMode,
    pub visual_abstraction: VisualAbstractionEnvelope,
    pub locale: LocaleMetadata,
    pub pacing_wpm: u16,
    pub min_shot_hold_seconds: f64,
    pub comprehension_pause_ms: u32,
    pub dialogue_to_bed_snr_db: f32,
    pub max_flash_hz: f64,
    pub vestibular_motion_class: VestibularMotionClass,
    pub enable_audio_description: bool,
    pub enable_sign_language_slot: bool,
    pub prefer_high_contrast_wcag_aaa: bool,
    pub guardianship: GuardianshipBinding,
}

impl AudienceProfileSpec {
    pub fn from_preset(preset: AudiencePresetKind, bcp47_locale: &str) -> Result<Self, String> {
        let locale = LocaleMetadata::from_bcp47(bcp47_locale)?;
        let (min_wpm, max_wpm, _, _, max_flash_mhz) = preset.shacl_bounds();
        let default_wpm = match preset {
            AudiencePresetKind::EarlyChildhood => (min_wpm + max_wpm) / 2,
            AudiencePresetKind::CitizenExplainer => 135.clamp(min_wpm, max_wpm),
            AudiencePresetKind::PractitionerTechnician => 160.clamp(min_wpm, max_wpm),
            AudiencePresetKind::ExecutiveBrief => 152.clamp(min_wpm, max_wpm),
            AudiencePresetKind::TraumaSafe => 110.clamp(min_wpm, max_wpm),
        };
        let (
            developmental_tier,
            rhetorical_mode,
            visual_abstraction,
            min_shot_hold_seconds,
            comprehension_pause_ms,
            dialogue_to_bed_snr_db,
            vestibular_motion_class,
        ) = match preset {
            AudiencePresetKind::EarlyChildhood => (
                "EarlyChildhood (5-8)",
                EpistemicRhetoricalMode::AllegoricalFable,
                VisualAbstractionEnvelope::Stylized3dAnimation,
                4.2,
                1600,
                12.0,
                VestibularMotionClass::UltraCalmStatic,
            ),
            AudiencePresetKind::CitizenExplainer => (
                "YoungAdult_GeneralPublic",
                EpistemicRhetoricalMode::DocumentaryDirect,
                VisualAbstractionEnvelope::Editorial2dMotionGraphics,
                3.0,
                1200,
                10.5,
                VestibularMotionClass::GentleStandard,
            ),
            AudiencePresetKind::PractitionerTechnician => (
                "Practitioner_Technician",
                EpistemicRhetoricalMode::ProceduralHowTo,
                VisualAbstractionEnvelope::TechnicalCutawayCad,
                3.5,
                1000,
                9.5,
                VestibularMotionClass::GentleStandard,
            ),
            AudiencePresetKind::ExecutiveBrief => (
                "Executive_Policymaker",
                EpistemicRhetoricalMode::DataEssayScrollytelling,
                VisualAbstractionEnvelope::Editorial2dMotionGraphics,
                2.5,
                900,
                10.0,
                VestibularMotionClass::GentleStandard,
            ),
            AudiencePresetKind::TraumaSafe => (
                "TraumaInformed_LowArousal",
                EpistemicRhetoricalMode::DocumentaryDirect,
                VisualAbstractionEnvelope::SymbolicOrigamiSilhouette,
                4.5,
                1800,
                12.5,
                VestibularMotionClass::UltraCalmStatic,
            ),
        };

        let guardianship = GuardianshipBinding::for_preset(preset, &locale, false);

        Ok(Self {
            preset,
            preset_slug: audience_preset_slug(preset).to_string(),
            developmental_tier: developmental_tier.to_string(),
            rhetorical_mode,
            visual_abstraction,
            locale,
            pacing_wpm: default_wpm,
            min_shot_hold_seconds,
            comprehension_pause_ms,
            dialogue_to_bed_snr_db,
            max_flash_hz: f64::from(max_flash_mhz) / 1000.0,
            vestibular_motion_class,
            enable_audio_description: true,
            enable_sign_language_slot: true,
            prefer_high_contrast_wcag_aaa: true,
            guardianship,
        })
    }

    pub fn canonical_presets(bcp47_locale: &str) -> Result<Vec<Self>, String> {
        let kinds = [
            AudiencePresetKind::EarlyChildhood,
            AudiencePresetKind::CitizenExplainer,
            AudiencePresetKind::PractitionerTechnician,
            AudiencePresetKind::ExecutiveBrief,
            AudiencePresetKind::TraumaSafe,
        ];
        kinds
            .into_iter()
            .map(|k| Self::from_preset(k, bcp47_locale))
            .collect()
    }

    pub fn validate_against_shacl_bounds(&self) -> Result<(), String> {
        let (min_wpm, max_wpm, _, _, max_flash_mhz) = self.preset.shacl_bounds();
        if self.pacing_wpm < min_wpm || self.pacing_wpm > max_wpm {
            return Err(format!(
                "pacing_wpm {} for `{}` is outside SHACL bounds [{min_wpm}, {max_wpm}]",
                self.pacing_wpm, self.preset_slug
            ));
        }
        if !self.min_shot_hold_seconds.is_finite() || self.min_shot_hold_seconds < 1.5 {
            return Err(format!(
                "min_shot_hold_seconds {} for `{}` must be >= 1.5 s (FR-AUD-04)",
                self.min_shot_hold_seconds, self.preset_slug
            ));
        }
        if !self.max_flash_hz.is_finite()
            || self.max_flash_hz <= 0.0
            || self.max_flash_hz >= HARDING_FLASH_LIMIT_HZ
        {
            return Err(format!(
                "max_flash_hz {} for `{}` violates Harding < 3.0 Hz duty-of-care",
                self.max_flash_hz, self.preset_slug
            ));
        }
        let mhz = (self.max_flash_hz * 1000.0).round() as u16;
        if mhz > max_flash_mhz {
            return Err(format!(
                "max_flash_hz {} for `{}` exceeds preset ceiling {} Hz",
                self.max_flash_hz,
                self.preset_slug,
                f64::from(max_flash_mhz) / 1000.0
            ));
        }
        self.guardianship.verify(self.preset)?;
        Ok(())
    }
}
