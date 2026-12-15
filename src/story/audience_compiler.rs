//! Webizen AI Synth Volume I: Full Audience-Adaptive Rhetoric Engine (`FR-AUD-01..06`).
//!
//! Compiles a single verified `CausalConceptDagDocument` into audience-adapted editions across
//! the 5 canonical presets (`EarlyChildhood`, `CitizenExplainer`, `PractitionerTechnician`,
//! `ExecutiveBrief`, `TraumaSafe`) and custom BCP-47 locales (`en-AU`, `ar`, `ja`, `es`,
//! `aus-Indigenous`, etc.), preserving mandatory causal edges (`FR-AUD-01`), generating explicit
//! `AnalogyMapping` peel-back provenance (`FR-AUD-02`), compiling quantitative QUDT claims into
//! `VEC-*` shader directives with Oklch WCAG-AAA (`>= 7.0:1`) contrast pairs (`FR-AUD-03`),
//! emitting synchronized W3C TTML 2, WebVTT, ducked Audio Description, and
//! `SignLanguageAvatarSlot10d` companion bundles (`FR-AUD-04`), pre-binding UN CRC / CRPD
//! `GuardianshipBinding` metadata (`FR-AUD-05`), and building deterministic multi-audience
//! variant trees (`variants/{preset_slug}/`) with zero-heap SHACL verification (`FR-AUD-06`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::studio_story::studio_vfx_grade::linear_srgb_to_oklab;
use qualia_core_db::story_bible::{
    audit_story_bible_zero_heap, compile_concept_dag_to_q42_volume, verify_story_q42_volume,
    AudiencePresetKind, AudienceProportionalityClaim, ConceptDagCompilerNode, StoryBibleViolation,
    StoryProjectAuditInput, StoryViolationCode, FLICKS_PER_SECOND, MAX_CONCEPT_DAG_NODES,
};
use qualia_core_db::{q_hash, NQuin};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::ingest_and_audience::{
    to_q42_compiler_concepts, to_zero_heap_concepts, CausalConceptDagDocument, IngestedClaimRecord,
};
use super::project::{load_project_config, seconds_to_flicks};

pub const AUDIENCE_COMPILER_SCHEMA: &str = "synth.story-audience-compiler/v1";
pub const WCAG_AAA_CONTRAST_MIN: f64 = 7.0;
pub const HARDING_FLASH_LIMIT_HZ: f64 = 3.0;

pub const VEC_SHADER_BAR_COMPARISON: &str = "VEC-07";
pub const VEC_SHADER_SANKEY_FLOW: &str = "VEC-12";
pub const VEC_SHADER_CHOROPLETH_MAP: &str = "VEC-13";
pub const VEC_SHADER_SPARKLINE_TIMELINE: &str = "VEC-22";
pub const VEC_SHADER_KINETIC_CALLOUT: &str = "VEC-24";

pub fn audience_preset_canonical_name(preset: AudiencePresetKind) -> &'static str {
    match preset {
        AudiencePresetKind::EarlyChildhood => "EarlyChildhood",
        AudiencePresetKind::CitizenExplainer => "CitizenExplainer",
        AudiencePresetKind::PractitionerTechnician => "PractitionerTechnician",
        AudiencePresetKind::ExecutiveBrief => "ExecutiveBrief",
        AudiencePresetKind::TraumaSafe => "TraumaSafe",
    }
}

pub fn audience_preset_slug(preset: AudiencePresetKind) -> &'static str {
    match preset {
        AudiencePresetKind::EarlyChildhood => "early_childhood",
        AudiencePresetKind::CitizenExplainer => "citizen_explainer",
        AudiencePresetKind::PractitionerTechnician => "practitioner_technician",
        AudiencePresetKind::ExecutiveBrief => "executive_brief",
        AudiencePresetKind::TraumaSafe => "trauma_safe",
    }
}

pub fn parse_audience_preset_kind(name: &str) -> Result<AudiencePresetKind, String> {
    match name.trim().to_ascii_lowercase().replace('-', "_").as_str() {
        "early_childhood" | "earlychildhood" => Ok(AudiencePresetKind::EarlyChildhood),
        "citizen_explainer" | "citizenexplainer" | "citizen" => {
            Ok(AudiencePresetKind::CitizenExplainer)
        }
        "practitioner_technician" | "practitionertechnician" | "practitioner" => {
            Ok(AudiencePresetKind::PractitionerTechnician)
        }
        "executive_brief" | "executivebrief" | "executive" => {
            Ok(AudiencePresetKind::ExecutiveBrief)
        }
        "trauma_safe" | "traumasafe" => Ok(AudiencePresetKind::TraumaSafe),
        other => Err(format!(
            "unknown audience preset `{other}` (expected EarlyChildhood, CitizenExplainer, PractitionerTechnician, ExecutiveBrief, or TraumaSafe)"
        )),
    }
}

mod audience_preset_serde {
    use super::{audience_preset_canonical_name, parse_audience_preset_kind, AudiencePresetKind};
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(preset: &AudiencePresetKind, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(audience_preset_canonical_name(*preset))
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<AudiencePresetKind, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        parse_audience_preset_kind(&raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScriptDirection {
    Ltr,
    Rtl,
    Ttb,
}

impl ScriptDirection {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ltr => "ltr",
            Self::Rtl => "rtl",
            Self::Ttb => "ttb",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EpistemicRhetoricalMode {
    DocumentaryDirect,
    AllegoricalFable,
    CounterfactualComparison,
    ProceduralHowTo,
    DramaticCharacterDriven,
    DataEssayScrollytelling,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VisualAbstractionEnvelope {
    PhotorealCinema,
    Stylized3dAnimation,
    Editorial2dMotionGraphics,
    TechnicalCutawayCad,
    SymbolicOrigamiSilhouette,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VestibularMotionClass {
    UltraCalmStatic,
    GentleStandard,
    DynamicKinetic,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocaleMetadata {
    pub bcp47_tag: String,
    pub language_subtag: String,
    pub script_subtag: Option<String>,
    pub region_subtag: Option<String>,
    pub script_direction: ScriptDirection,
    pub is_rtl: bool,
    pub indigenous_tk_bc_protocol: bool,
    pub decimal_separator: char,
    pub thousands_separator: char,
    pub prefers_non_anglocentric_q42lex: bool,
    pub sign_language_bcp47: String,
}

impl LocaleMetadata {
    pub fn from_bcp47(raw_tag: &str) -> Result<Self, String> {
        let trimmed = raw_tag.trim();
        if trimmed.is_empty() {
            return Err("BCP-47 locale tag must not be empty".to_string());
        }
        let normalized_input = trimmed.replace('_', "-");
        let parts: Vec<&str> = normalized_input.split('-').collect();
        if parts.is_empty()
            || parts
                .iter()
                .any(|p| p.is_empty() || p.len() > 16 || !p.bytes().all(|b| b.is_ascii_alphanumeric()))
        {
            return Err(format!("invalid BCP-47 locale tag `{raw_tag}`"));
        }
        let lang = parts[0].to_ascii_lowercase();
        if !(2..=8).contains(&lang.len()) || !lang.bytes().all(|b| b.is_ascii_alphabetic()) {
            return Err(format!(
                "invalid BCP-47 primary language subtag in `{raw_tag}`"
            ));
        }

        let mut script_subtag: Option<String> = None;
        let mut region_subtag: Option<String> = None;
        let mut canonical_parts = vec![lang.clone()];
        let mut idx = 1usize;

        if idx < parts.len()
            && parts[idx].len() == 4
            && parts[idx].bytes().all(|b| b.is_ascii_alphabetic())
        {
            let mut chars = parts[idx].chars();
            let first = chars.next().unwrap().to_ascii_uppercase();
            let rest: String = chars.map(|c| c.to_ascii_lowercase()).collect();
            let script = format!("{first}{rest}");
            canonical_parts.push(script.clone());
            script_subtag = Some(script);
            idx += 1;
        }

        if idx < parts.len()
            && ((parts[idx].len() == 2 && parts[idx].bytes().all(|b| b.is_ascii_alphabetic()))
                || (parts[idx].len() == 3 && parts[idx].bytes().all(|b| b.is_ascii_digit())))
        {
            let region = parts[idx].to_ascii_uppercase();
            canonical_parts.push(region.clone());
            region_subtag = Some(region);
            idx += 1;
        }

        let mut has_vertical_ext = false;
        let mut has_indigenous_marker = matches!(lang.as_str(), "aus" | "pjt" | "wbp" | "kld" | "yol");

        while idx < parts.len() {
            let sub = parts[idx];
            let lower = sub.to_ascii_lowercase();
            if lower == "vert" || lower == "vertical" {
                has_vertical_ext = true;
            }
            if lower == "indigenous" || lower == "firstnations" || lower == "tkbc" {
                has_indigenous_marker = true;
                canonical_parts.push("Indigenous".to_string());
            } else {
                canonical_parts.push(sub.to_string());
            }
            idx += 1;
        }

        let rtl_languages = [
            "ar", "arc", "azb", "ckb", "dv", "fa", "he", "iw", "khw", "ks", "ku", "lrc", "mzn",
            "nqo", "pnb", "ps", "sd", "syr", "ug", "ur", "yi",
        ];
        let rtl_scripts = ["Arab", "Hebr", "Syrc", "Thaa", "Nkoo", "Adlm"];
        let is_rtl = rtl_languages.contains(&lang.as_str())
            || script_subtag
                .as_deref()
                .map(|s| rtl_scripts.contains(&s))
                .unwrap_or(false);

        let script_direction = if is_rtl {
            ScriptDirection::Rtl
        } else if has_vertical_ext && matches!(lang.as_str(), "ja" | "zh" | "ko" | "mn") {
            ScriptDirection::Ttb
        } else {
            ScriptDirection::Ltr
        };

        let (decimal_separator, thousands_separator) = match (lang.as_str(), region_subtag.as_deref()) {
            ("es", Some("ES" | "AR" | "CL" | "CO" | "PE" | "UY")) => (',', '.'),
            ("fr" | "de" | "it" | "nl" | "pt", _) => (',', '.'),
            ("ar", _) => ('.', ','),
            _ => ('.', ','),
        };

        let sign_language_bcp47 = match (lang.as_str(), region_subtag.as_deref()) {
            ("en", Some("AU" | "NZ")) | ("aus", _) => "asf-AU",
            ("en", Some("GB")) => "bfi",
            ("en", _) => "ase",
            ("ar", _) => "ar-SL",
            ("ja", _) => "jsl",
            ("es", Some("MX")) => "mfs",
            ("es", _) => "lse",
            ("fr", _) => "fsl",
            _ if has_indigenous_marker => "asf-AU",
            _ => "ase",
        }
        .to_string();

        Ok(Self {
            bcp47_tag: canonical_parts.join("-"),
            language_subtag: lang.clone(),
            script_subtag,
            region_subtag,
            script_direction,
            is_rtl,
            indigenous_tk_bc_protocol: has_indigenous_marker,
            decimal_separator,
            thousands_separator,
            prefers_non_anglocentric_q42lex: lang != "en" || has_indigenous_marker,
            sign_language_bcp47,
        })
    }

    pub fn dir_slug(&self) -> String {
        self.bcp47_tag
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GuardianshipBinding {
    pub schema: String,
    pub human_rights_instruments: Vec<String>,
    pub duty_of_care_shader: String,
    pub max_flash_hz: f64,
    pub max_acoustic_spl_db: f32,
    pub trauma_safe_visual_abstraction: bool,
    pub psychosocial_trigger_filter_enabled: bool,
    pub age_band_rating: String,
    pub minimum_age_years: u8,
    pub sanctuary_local_execution_only: bool,
    pub tk_bc_custodial_gate_active: bool,
    pub xmp_c2pa_metadata_sidecar: Value,
}

impl GuardianshipBinding {
    pub fn for_preset(
        preset: AudiencePresetKind,
        locale: &LocaleMetadata,
        sanctuary_tainted: bool,
    ) -> Self {
        let (_, _, _, _, max_flash_mhz) = preset.shacl_bounds();
        let max_flash_hz = f64::from(max_flash_mhz) / 1000.0;
        let (age_band_rating, minimum_age_years, max_spl_db, trauma_abs, trigger_filter) =
            match preset {
                AudiencePresetKind::EarlyChildhood => {
                    ("UN_CRC_Age_05_08_Guided".to_string(), 5u8, 72.0f32, true, true)
                }
                AudiencePresetKind::CitizenExplainer => {
                    ("General_AllAges_Civic".to_string(), 10, 78.0, false, false)
                }
                AudiencePresetKind::PractitionerTechnician => (
                    "Practitioner_16Plus_Technical".to_string(),
                    16,
                    82.0,
                    false,
                    false,
                ),
                AudiencePresetKind::ExecutiveBrief => {
                    ("Policy_Executive_18Plus".to_string(), 18, 78.0, false, false)
                }
                AudiencePresetKind::TraumaSafe => (
                    "UN_CRPD_TraumaSafe_GuardianReviewed".to_string(),
                    12,
                    70.0,
                    true,
                    true,
                ),
            };

        let mut instruments = vec![
            "UN_CRC_Art3".to_string(),
            "UN_CRC_Art13".to_string(),
            "UN_CRC_Art17".to_string(),
            "UN_CRPD_Art9".to_string(),
            "UN_CRPD_Art21".to_string(),
            "UDHR_Art1".to_string(),
            "UDHR_Art12".to_string(),
            "UDHR_Art27_2".to_string(),
            "ICESCR_Art15_1_c".to_string(),
        ];
        if locale.indigenous_tk_bc_protocol {
            instruments.push("UNDRIP_Art31_TK_BC_Custody".to_string());
        }

        let effective_trauma_abs = trauma_abs || sanctuary_tainted;
        let xmp_sidecar = build_guardianship_xmp_c2pa_sidecar(
            preset,
            locale,
            max_flash_hz,
            &age_band_rating,
            minimum_age_years,
            effective_trauma_abs,
            sanctuary_tainted,
            &instruments,
        );

        Self {
            schema: "synth.story-guardianship-binding/v1".to_string(),
            human_rights_instruments: instruments,
            duty_of_care_shader: "OUT-05".to_string(),
            max_flash_hz,
            max_acoustic_spl_db: max_spl_db,
            trauma_safe_visual_abstraction: effective_trauma_abs,
            psychosocial_trigger_filter_enabled: trigger_filter || sanctuary_tainted,
            age_band_rating,
            minimum_age_years,
            sanctuary_local_execution_only: sanctuary_tainted,
            tk_bc_custodial_gate_active: locale.indigenous_tk_bc_protocol,
            xmp_c2pa_metadata_sidecar: xmp_sidecar,
        }
    }

    pub fn with_sanctuary_taint(
        mut self,
        preset: AudiencePresetKind,
        locale: &LocaleMetadata,
        sanctuary_tainted: bool,
    ) -> Self {
        if sanctuary_tainted {
            self.sanctuary_local_execution_only = true;
            self.trauma_safe_visual_abstraction = true;
            self.psychosocial_trigger_filter_enabled = true;
        }
        self.xmp_c2pa_metadata_sidecar = build_guardianship_xmp_c2pa_sidecar(
            preset,
            locale,
            self.max_flash_hz,
            &self.age_band_rating,
            self.minimum_age_years,
            self.trauma_safe_visual_abstraction,
            self.sanctuary_local_execution_only,
            &self.human_rights_instruments,
        );
        self
    }

    pub fn verify(&self, preset: AudiencePresetKind) -> Result<(), String> {
        if !self.max_flash_hz.is_finite()
            || self.max_flash_hz <= 0.0
            || self.max_flash_hz >= HARDING_FLASH_LIMIT_HZ
        {
            return Err(format!(
                "GuardianshipBinding duty-of-care violation: max_flash_hz={} must be in (0.0, 3.0)",
                self.max_flash_hz
            ));
        }
        let (_, _, _, _, preset_max_mhz) = preset.shacl_bounds();
        let millihz = (self.max_flash_hz * 1000.0).round();
        if millihz > f64::from(preset_max_mhz) {
            return Err(format!(
                "GuardianshipBinding max_flash_hz={} exceeds preset {:?} ceiling {} Hz",
                self.max_flash_hz,
                preset,
                f64::from(preset_max_mhz) / 1000.0
            ));
        }
        if self.duty_of_care_shader != "OUT-05" {
            return Err(format!(
                "GuardianshipBinding duty_of_care_shader must be OUT-05, got `{}`",
                self.duty_of_care_shader
            ));
        }
        if self.age_band_rating.trim().is_empty() {
            return Err("GuardianshipBinding requires non-empty age_band_rating".to_string());
        }
        let has_crc = self
            .human_rights_instruments
            .iter()
            .any(|i| i.starts_with("UN_CRC_"));
        let has_crpd = self
            .human_rights_instruments
            .iter()
            .any(|i| i.starts_with("UN_CRPD_"));
        if !has_crc || !has_crpd {
            return Err(
                "GuardianshipBinding must bind both UN_CRC and UN_CRPD instruments".to_string(),
            );
        }
        if preset == AudiencePresetKind::TraumaSafe && !self.trauma_safe_visual_abstraction {
            return Err(
                "TraumaSafe GuardianshipBinding requires trauma_safe_visual_abstraction=true"
                    .to_string(),
            );
        }
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn build_guardianship_xmp_c2pa_sidecar(
    preset: AudiencePresetKind,
    locale: &LocaleMetadata,
    max_flash_hz: f64,
    age_band_rating: &str,
    minimum_age_years: u8,
    trauma_safe_visual_abstraction: bool,
    sanctuary_local_execution_only: bool,
    instruments: &[String],
) -> Value {
    json!({
        "c2pa:assertion_label": "org.qualiadb.synth.guardianship.v1",
        "xmp:Rights": "Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0",
        "safety:photosensitiveFlashHzMax": max_flash_hz,
        "safety:dutyOfCareShader": "OUT-05",
        "safety:traumaSafeVisualAbstraction": trauma_safe_visual_abstraction,
        "safety:ageThresholdYears": minimum_age_years,
        "civics:guardianshipAgeBandRating": age_band_rating,
        "civics:humanRightsInstruments": instruments,
        "story:audiencePreset": audience_preset_canonical_name(preset),
        "story:bcp47Locale": locale.bcp47_tag,
        "story:scriptDirection": locale.script_direction.as_str(),
        "sanctuary:TaintedLocalOnly": sanctuary_local_execution_only,
        "tkbc:custodialProtocolActive": locale.indigenous_tk_bc_protocol,
        "q42lex:nonAnglocentricAlignment": locale.prefers_non_anglocentric_q42lex,
    })
}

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

// ============================================================================
// Oklch Color Science & Exact WCAG 2.2 AAA (>= 7.0:1) Contrast Engine
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OklchColor {
    pub l: f64,
    pub c: f64,
    pub h_deg: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OklchWcagAaaPair {
    pub role: String,
    pub foreground_oklch: OklchColor,
    pub background_oklch: OklchColor,
    pub accent_oklch: OklchColor,
    pub foreground_linear_srgb: [f32; 3],
    pub background_linear_srgb: [f32; 3],
    pub accent_linear_srgb: [f32; 3],
    pub foreground_srgb_hex: String,
    pub background_srgb_hex: String,
    pub accent_srgb_hex: String,
    pub contrast_ratio: f64,
    pub accent_contrast_ratio: f64,
    pub wcag_aaa_verified: bool,
}

pub fn oklch_to_oklab(c: OklchColor) -> [f64; 3] {
    let rad = c.h_deg.to_radians();
    [c.l, c.c * rad.cos(), c.c * rad.sin()]
}

pub fn oklab_to_linear_srgb_unclamped(lab: [f64; 3]) -> [f64; 3] {
    let l_ = lab[0] + 0.3963377774 * lab[1] + 0.2158037573 * lab[2];
    let m_ = lab[0] - 0.1055613458 * lab[1] - 0.0638541728 * lab[2];
    let s_ = lab[0] - 0.0894841775 * lab[1] - 1.2914855480 * lab[2];
    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;
    [
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    ]
}

fn in_unit_srgb_gamut(rgb: [f64; 3]) -> bool {
    rgb[0] >= -1.0e-6
        && rgb[0] <= 1.0 + 1.0e-6
        && rgb[1] >= -1.0e-6
        && rgb[1] <= 1.0 + 1.0e-6
        && rgb[2] >= -1.0e-6
        && rgb[2] <= 1.0 + 1.0e-6
}

pub fn gamut_map_oklch_to_linear_srgb(color: OklchColor) -> (OklchColor, [f32; 3]) {
    let l = color.l.clamp(0.0, 1.0);
    let h = color.h_deg.rem_euclid(360.0);
    let req_c = color.c.max(0.0);

    if l <= 1.0e-6 {
        return (
            OklchColor {
                l: 0.0,
                c: 0.0,
                h_deg: h,
            },
            [0.0, 0.0, 0.0],
        );
    }
    if l >= 1.0 - 1.0e-6 {
        return (
            OklchColor {
                l: 1.0,
                c: 0.0,
                h_deg: h,
            },
            [1.0, 1.0, 1.0],
        );
    }

    let raw = oklab_to_linear_srgb_unclamped(oklch_to_oklab(OklchColor { l, c: req_c, h_deg: h }));
    if in_unit_srgb_gamut(raw) {
        let lin = [
            raw[0].clamp(0.0, 1.0) as f32,
            raw[1].clamp(0.0, 1.0) as f32,
            raw[2].clamp(0.0, 1.0) as f32,
        ];
        let _ = linear_srgb_to_oklab(lin);
        return (OklchColor { l, c: req_c, h_deg: h }, lin);
    }

    let mut lo = 0.0f64;
    let mut hi = req_c;
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        let probe = oklab_to_linear_srgb_unclamped(oklch_to_oklab(OklchColor {
            l,
            c: mid,
            h_deg: h,
        }));
        if in_unit_srgb_gamut(probe) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let mapped_raw =
        oklab_to_linear_srgb_unclamped(oklch_to_oklab(OklchColor { l, c: lo, h_deg: h }));
    let lin = [
        mapped_raw[0].clamp(0.0, 1.0) as f32,
        mapped_raw[1].clamp(0.0, 1.0) as f32,
        mapped_raw[2].clamp(0.0, 1.0) as f32,
    ];
    let _ = linear_srgb_to_oklab(lin);
    (OklchColor { l, c: lo, h_deg: h }, lin)
}

pub fn linear_srgb_to_srgb_u8(lin: [f32; 3]) -> [u8; 3] {
    let encode = |u: f32| -> u8 {
        let c = f64::from(u.clamp(0.0, 1.0));
        let srgb = if c <= 0.0031308 {
            12.92 * c
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (srgb.clamp(0.0, 1.0) * 255.0).round() as u8
    };
    [encode(lin[0]), encode(lin[1]), encode(lin[2])]
}

pub fn srgb_u8_to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

pub fn wcag_relative_luminance_from_srgb_u8(rgb: [u8; 3]) -> f64 {
    let linearize = |v: u8| -> f64 {
        let s = f64::from(v) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    let r = linearize(rgb[0]);
    let g = linearize(rgb[1]);
    let b = linearize(rgb[2]);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub fn wcag_contrast_ratio_srgb_u8(fg: [u8; 3], bg: [u8; 3]) -> f64 {
    let y1 = wcag_relative_luminance_from_srgb_u8(fg);
    let y2 = wcag_relative_luminance_from_srgb_u8(bg);
    let (hi, lo) = if y1 >= y2 { (y1, y2) } else { (y2, y1) };
    (hi + 0.05) / (lo + 0.05)
}

fn solve_oklch_foreground_against_bg(
    hue_deg: f64,
    desired_chroma: f64,
    bg_u8: [u8; 3],
    prefer_light_fg: bool,
    target_min_contrast: f64,
) -> Option<(OklchColor, [f32; 3], [u8; 3], f64)> {
    let mut best: Option<(OklchColor, [f32; 3], [u8; 3], f64)> = None;
    let chroma_scales = [1.0, 0.75, 0.5, 0.25, 0.0];

    for scale in chroma_scales {
        let c = desired_chroma * scale;
        let steps = 80usize;
        for step in 0..=steps {
            let t = (step as f64) / (steps as f64);
            let l = if prefer_light_fg {
                0.76 + t * 0.235
            } else {
                0.46 - t * 0.44
            };
            let (mapped, lin) = gamut_map_oklch_to_linear_srgb(OklchColor {
                l,
                c,
                h_deg: hue_deg,
            });
            let u8_rgb = linear_srgb_to_srgb_u8(lin);
            let cr = wcag_contrast_ratio_srgb_u8(u8_rgb, bg_u8);
            if cr >= target_min_contrast {
                return Some((mapped, lin, u8_rgb, cr));
            }
            if cr >= WCAG_AAA_CONTRAST_MIN {
                let replace = match &best {
                    Some((_, _, _, best_cr)) => cr > *best_cr,
                    None => true,
                };
                if replace {
                    best = Some((mapped, lin, u8_rgb, cr));
                }
            }
        }
    }
    best
}

#[allow(clippy::too_many_arguments)]
pub fn solve_oklch_wcag_aaa_pair(
    role: &str,
    fg_hue_deg: f64,
    fg_chroma: f64,
    bg_l: f64,
    bg_chroma: f64,
    bg_hue_deg: f64,
    accent_hue_deg: f64,
    accent_chroma: f64,
    dark_background: bool,
) -> Result<OklchWcagAaaPair, String> {
    let (bg_oklch, bg_lin) = gamut_map_oklch_to_linear_srgb(OklchColor {
        l: bg_l,
        c: bg_chroma,
        h_deg: bg_hue_deg,
    });
    let bg_u8 = linear_srgb_to_srgb_u8(bg_lin);

    let (fg_oklch, fg_lin, fg_u8, fg_cr) = solve_oklch_foreground_against_bg(
        fg_hue_deg,
        fg_chroma,
        bg_u8,
        dark_background,
        9.0,
    )
    .ok_or_else(|| {
        format!(
            "cannot achieve WCAG-AAA >= 7.0:1 foreground contrast on background {} for `{role}`",
            srgb_u8_to_hex(bg_u8)
        )
    })?;

    let (ac_oklch, ac_lin, ac_u8, ac_cr) = solve_oklch_foreground_against_bg(
        accent_hue_deg,
        accent_chroma,
        bg_u8,
        dark_background,
        7.35,
    )
    .ok_or_else(|| {
        format!(
            "cannot achieve WCAG-AAA >= 7.0:1 accent contrast on background {} for `{role}`",
            srgb_u8_to_hex(bg_u8)
        )
    })?;

    Ok(OklchWcagAaaPair {
        role: role.to_string(),
        foreground_oklch: fg_oklch,
        background_oklch: bg_oklch,
        accent_oklch: ac_oklch,
        foreground_linear_srgb: fg_lin,
        background_linear_srgb: bg_lin,
        accent_linear_srgb: ac_lin,
        foreground_srgb_hex: srgb_u8_to_hex(fg_u8),
        background_srgb_hex: srgb_u8_to_hex(bg_u8),
        accent_srgb_hex: srgb_u8_to_hex(ac_u8),
        contrast_ratio: fg_cr,
        accent_contrast_ratio: ac_cr,
        wcag_aaa_verified: fg_cr >= WCAG_AAA_CONTRAST_MIN && ac_cr >= WCAG_AAA_CONTRAST_MIN,
    })
}

fn build_preset_contrast_pair(
    preset: AudiencePresetKind,
    role: &str,
    series_idx: usize,
) -> Result<OklchWcagAaaPair, String> {
    // Okabe-Ito-derived CVD-safe Oklch hues spaced for distinct series readability
    let series_hues = [205.0, 148.0, 52.0, 312.0, 260.0, 95.0];
    let accent_hue = series_hues[series_idx % series_hues.len()];
    match preset {
        AudiencePresetKind::EarlyChildhood => solve_oklch_wcag_aaa_pair(
            role,
            252.0,
            0.03,
            0.975,
            0.015,
            88.0,
            accent_hue,
            0.13,
            false,
        ),
        AudiencePresetKind::CitizenExplainer => solve_oklch_wcag_aaa_pair(
            role,
            188.0,
            0.02,
            0.18,
            0.022,
            232.0,
            accent_hue,
            0.12,
            true,
        ),
        AudiencePresetKind::PractitionerTechnician => solve_oklch_wcag_aaa_pair(
            role,
            205.0,
            0.018,
            0.15,
            0.016,
            242.0,
            accent_hue,
            0.14,
            true,
        ),
        AudiencePresetKind::ExecutiveBrief => solve_oklch_wcag_aaa_pair(
            role,
            248.0,
            0.025,
            0.97,
            0.010,
            95.0,
            accent_hue,
            0.12,
            false,
        ),
        AudiencePresetKind::TraumaSafe => solve_oklch_wcag_aaa_pair(
            role,
            185.0,
            0.014,
            0.21,
            0.012,
            220.0,
            accent_hue,
            0.075,
            true,
        ),
    }
}

// ============================================================================
// FR-AUD-02: AnalogyMapping & Mandatory Causal Edge Preservation
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CausalPolarity {
    PositiveDirect,
    NegativeInverse,
    ThresholdGate,
    Equivalence,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnalogyNodeEntry {
    pub concept_id: String,
    pub concept_iri: String,
    pub source_statement: String,
    pub source_track: String,
    pub mandatory_core_causal: bool,
    pub quantitative_claim: bool,
    pub qudt_unit_iri: Option<String>,
    pub domain_analogy_title: String,
    pub adapted_statement: String,
    pub interactive_peel_back_fact: String,
    pub citation_uri: Option<String>,
    pub analogy_fidelity_loss: f64,
    pub quantitative_scale_ratio_preserved: bool,
    pub causal_polarity: CausalPolarity,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalogyEdgeVerification {
    pub parent_concept_id: String,
    pub child_concept_id: String,
    pub parent_retained: bool,
    pub child_retained: bool,
    pub is_mandatory_causal_edge: bool,
    pub source_polarity: CausalPolarity,
    pub adapted_polarity: CausalPolarity,
    pub polarity_preserved: bool,
    pub proportion_ratio_preserved: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnalogyMapping {
    pub schema: String,
    pub preset_slug: String,
    pub locale_bcp47: String,
    pub fidelity_loss_bound: f64,
    pub max_measured_fidelity_loss: f64,
    pub preserves_mandatory_causal_edges: bool,
    pub mandatory_causal_edge_count: usize,
    pub preserved_mandatory_causal_edge_count: usize,
    pub entries: Vec<AnalogyNodeEntry>,
    pub edge_verifications: Vec<AnalogyEdgeVerification>,
}

pub fn preset_fidelity_loss_bound(preset: AudiencePresetKind) -> f64 {
    match preset {
        AudiencePresetKind::PractitionerTechnician => 0.05,
        AudiencePresetKind::ExecutiveBrief => 0.15,
        AudiencePresetKind::CitizenExplainer => 0.25,
        AudiencePresetKind::TraumaSafe => 0.30,
        AudiencePresetKind::EarlyChildhood => 0.38,
    }
}

pub fn detect_causal_polarity(statement: &str) -> CausalPolarity {
    let lower = statement.to_ascii_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let neg_tokens = [
        "cool", "cools", "cooled", "cooler", "cooling", "reduce", "reduces", "reduced",
        "reducing", "lower", "lowers", "lowered", "lowering", "drop", "drops", "dropped",
        "dropping", "decrease", "decreases", "decreased", "decreasing", "mitigate", "mitigates",
        "prevent", "prevents", "attenuate", "attenuates", "lessen", "lessens", "buffer", "buffers",
        "slow", "slows",
    ];
    let pos_tokens = [
        "raise", "raises", "raised", "raising", "increase", "increases", "increased",
        "increasing", "warm", "warms", "warmed", "warming", "amplify", "amplifies", "cause",
        "causes", "caused", "drive", "drives", "accelerate", "accelerates", "restore",
        "restores", "restored", "deliver", "delivers", "feed", "feeds",
    ];
    let gate_tokens = ["requires", "threshold", "exceeds", "below"];

    let has_neg = words.iter().any(|w| neg_tokens.contains(w));
    let has_pos = words.iter().any(|w| pos_tokens.contains(w));
    let has_gate = words.iter().any(|w| gate_tokens.contains(w)) || lower.contains("only if");

    if has_neg && !has_pos {
        CausalPolarity::NegativeInverse
    } else if has_pos && !has_neg {
        CausalPolarity::PositiveDirect
    } else if has_gate {
        CausalPolarity::ThresholdGate
    } else if has_neg {
        CausalPolarity::NegativeInverse
    } else {
        CausalPolarity::Equivalence
    }
}

fn replace_case_insensitive_phrase(input: &str, needle: &str, replacement: &str) -> (String, usize) {
    let lower_in = input.to_ascii_lowercase();
    let lower_needle = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;
    let mut hits = 0usize;

    while let Some(pos) = lower_in[cursor..].find(&lower_needle) {
        let abs = cursor + pos;
        let before_ok = abs == 0
            || !input[..abs]
                .chars()
                .next_back()
                .map(|c| c.is_ascii_alphanumeric())
                .unwrap_or(false);
        let after_idx = abs + needle.len();
        let after_ok = after_idx >= input.len()
            || !input[after_idx..]
                .chars()
                .next()
                .map(|c| c.is_ascii_alphanumeric())
                .unwrap_or(false);
        if before_ok && after_ok {
            out.push_str(&input[cursor..abs]);
            out.push_str(replacement);
            cursor = after_idx;
            hits += 1;
        } else {
            out.push_str(&input[cursor..abs + 1]);
            cursor = abs + 1;
        }
    }
    out.push_str(&input[cursor..]);
    (out, hits)
}

fn extract_numeric_literals(statement: &str) -> Vec<f64> {
    let mut values = Vec::new();
    for raw_tok in statement.split_whitespace() {
        if raw_tok.starts_with("http://")
            || raw_tok.starts_with("https://")
            || raw_tok.starts_with("urn:")
        {
            continue;
        }
        let cleaned = raw_tok.trim_matches(|c: char| {
            matches!(c, '(' | ')' | '[' | ']' | ',' | ';' | ':' | '"' | '\'')
        });
        if cleaned.is_empty() {
            continue;
        }
        let trimmed_unit = cleaned.trim_end_matches(|c: char| {
            matches!(c, '.' | '%' | 'K' | 'V' | 'W' | 's' | 'm' | '°' | 'C')
        });
        if trimmed_unit.is_empty() {
            continue;
        }
        if let Ok(val) = trimmed_unit.parse::<f64>() {
            if val.is_finite() {
                values.push(val);
            }
        }
    }
    values
}

fn build_analogy_for_claim(
    claim: &IngestedClaimRecord,
    profile: &AudienceProfileSpec,
) -> Result<AnalogyNodeEntry, String> {
    let source_polarity = detect_causal_polarity(&claim.statement);
    let mut adapted = claim.statement.trim().to_string();
    let mut substitutions = 0usize;

    let glossary: &[(&str, &str)] = match profile.preset {
        AudiencePresetKind::EarlyChildhood => &[
            ("riparian eucalypts", "riverside gum trees"),
            ("riparian", "riverside"),
            ("eucalypts", "gum trees"),
            ("canopy PAR shading", "leafy tree umbrellas"),
            ("PAR shading", "bright sun-blocking shade"),
            ("PAR", "sunlight energy"),
            ("coronary artery stenosis", "a narrow pathway for blood"),
            ("administrative overhead", "paperwork detour"),
            ("m3/s", "buckets of water each second"),
            ("sub-catchments", "creek valleys"),
            ("catchment", "creek valley"),
            ("hectares", "park-sized patches"),
            ("peak summer water temperature", "hottest summer stream heat"),
            ("water temperature", "stream heat"),
            ("thermal discharge", "heated water flow"),
            ("sedges", "river reeds"),
            ("revegetation", "replanting"),
        ],
        AudiencePresetKind::CitizenExplainer => &[
            ("canopy PAR shading", "leafy canopy shade blocking solar heat"),
            ("PAR shading", "canopy shade blocking solar heat"),
            ("coronary artery stenosis", "narrowed coronary artery flow"),
            ("sub-catchments", "local creek sub-basins"),
            ("thermal discharge", "heated water runoff"),
            ("m3/s", "cubic metres per second"),
        ],
        AudiencePresetKind::PractitionerTechnician => &[],
        AudiencePresetKind::ExecutiveBrief => &[
            ("canopy PAR shading", "canopy solar-radiation interception"),
            ("riparian eucalypts", "riparian eucalypt corridor"),
        ],
        AudiencePresetKind::TraumaSafe => &[
            ("fatal", "high-consequence"),
            ("lethal", "critical-safety"),
            ("bleeding", "fluid loss"),
            ("trauma", "acute stressor"),
            ("crisis", "elevated-care situation"),
            ("catastrophic", "high-magnitude"),
        ],
    };

    for &(src_term, dst_term) in glossary {
        let (next, hits) = replace_case_insensitive_phrase(&adapted, src_term, dst_term);
        adapted = next;
        substitutions += hits;
    }

    let domain_analogy_title = match profile.preset {
        AudiencePresetKind::EarlyChildhood => {
            if claim.quantitative_claim {
                format!("Story Scale Picture: {}", claim.id)
            } else {
                format!("Living Creek Fable: {}", claim.id)
            }
        }
        AudiencePresetKind::CitizenExplainer => {
            format!("Civic Everyday Analogy: {}", claim.id)
        }
        AudiencePresetKind::PractitionerTechnician => {
            format!("Empirical QUDT Record: {}", claim.id)
        }
        AudiencePresetKind::ExecutiveBrief => {
            format!("Policy Decision Anchor: {}", claim.id)
        }
        AudiencePresetKind::TraumaSafe => {
            format!("Calm Symbolic Abstraction: {}", claim.id)
        }
    };

    let locale_prefix = if profile.locale.indigenous_tk_bc_protocol {
        "[TK/BC Custodial Protocol] "
    } else if profile.locale.is_rtl {
        "\u{200F}"
    } else {
        ""
    };

    let unit_note = match (profile.preset, &claim.qudt_unit_iri) {
        (AudiencePresetKind::PractitionerTechnician, Some(u)) => format!(" [QUDT: {u}]"),
        (AudiencePresetKind::ExecutiveBrief, Some(u)) => {
            let short = u.rsplit('/').next().unwrap_or(u.as_str());
            format!(" [Unit: {short}]")
        }
        _ => String::new(),
    };

    let register_prefix = match profile.preset {
        AudiencePresetKind::EarlyChildhood => "Story beat: ",
        AudiencePresetKind::CitizenExplainer => "",
        AudiencePresetKind::PractitionerTechnician => "[Empirical] ",
        AudiencePresetKind::ExecutiveBrief => "[Key Finding] ",
        AudiencePresetKind::TraumaSafe => "[Calm View] ",
    };

    let full_adapted = format!("{locale_prefix}{register_prefix}{adapted}{unit_note}");
    let adapted_polarity = detect_causal_polarity(&full_adapted);
    if adapted_polarity != source_polarity {
        return Err(format!(
            "AnalogyMapping polarity inversion detected for `{}`: {:?} -> {:?}",
            claim.id, source_polarity, adapted_polarity
        ));
    }

    let source_nums = extract_numeric_literals(&claim.statement);
    let adapted_nums = extract_numeric_literals(&adapted);
    let proportion_preserved = if source_nums.is_empty() {
        true
    } else {
        source_nums.len() == adapted_nums.len()
            && source_nums
                .iter()
                .zip(adapted_nums.iter())
                .all(|(a, b)| (a - b).abs() <= 1.0e-9)
    };

    let word_count = claim.statement.split_whitespace().count().max(1) as f64;
    let subst_ratio = ((substitutions as f64) / word_count).min(1.0);
    let tier_base_loss = match profile.preset {
        AudiencePresetKind::PractitionerTechnician => 0.01,
        AudiencePresetKind::ExecutiveBrief => 0.06,
        AudiencePresetKind::CitizenExplainer => 0.09,
        AudiencePresetKind::TraumaSafe => 0.12,
        AudiencePresetKind::EarlyChildhood => 0.16,
    };
    let quant_paraphrase_loss = if claim.quantitative_claim
        && matches!(
            profile.preset,
            AudiencePresetKind::EarlyChildhood | AudiencePresetKind::TraumaSafe
        ) {
        0.04
    } else {
        0.0
    };
    let fidelity_loss = (tier_base_loss + 0.14 * subst_ratio + quant_paraphrase_loss).min(0.99);

    let concept_iri = if claim.id.contains(':') {
        claim.id.clone()
    } else {
        format!("urn:qualia:story:concept:{}", claim.id)
    };
    let peel_back = match (&claim.citation_uri, &claim.qudt_unit_iri) {
        (Some(cite), Some(unit)) => {
            format!("{} [QUDT: {unit} | Cite: {cite}]", claim.statement)
        }
        (Some(cite), None) => format!("{} [Cite: {cite}]", claim.statement),
        (None, Some(unit)) => format!("{} [QUDT: {unit}]", claim.statement),
        (None, None) => claim.statement.clone(),
    };

    Ok(AnalogyNodeEntry {
        concept_id: claim.id.clone(),
        concept_iri,
        source_statement: claim.statement.clone(),
        source_track: claim.track.clone(),
        mandatory_core_causal: claim.mandatory_core_causal,
        quantitative_claim: claim.quantitative_claim,
        qudt_unit_iri: claim.qudt_unit_iri.clone(),
        domain_analogy_title,
        adapted_statement: full_adapted,
        interactive_peel_back_fact: peel_back,
        citation_uri: claim.citation_uri.clone(),
        analogy_fidelity_loss: fidelity_loss,
        quantitative_scale_ratio_preserved: proportion_preserved,
        causal_polarity: source_polarity,
    })
}

pub fn build_analogy_mapping(
    dag: &CausalConceptDagDocument,
    retained_mask: u64,
    profile: &AudienceProfileSpec,
) -> Result<AnalogyMapping, String> {
    let fidelity_loss_bound = preset_fidelity_loss_bound(profile.preset);
    let mut retained_ids = BTreeSet::new();
    let mut entries = Vec::new();
    let mut entry_by_id: BTreeMap<String, AnalogyNodeEntry> = BTreeMap::new();
    let mut max_measured_loss = 0.0f64;

    for (idx, claim) in dag.claims.iter().take(MAX_CONCEPT_DAG_NODES).enumerate() {
        if ((retained_mask >> idx) & 1) == 1 {
            let entry = build_analogy_for_claim(claim, profile)?;
            max_measured_loss = max_measured_loss.max(entry.analogy_fidelity_loss);
            retained_ids.insert(claim.id.clone());
            entry_by_id.insert(claim.id.clone(), entry.clone());
            entries.push(entry);
        }
    }

    let claim_by_id: BTreeMap<&str, &IngestedClaimRecord> = dag
        .claims
        .iter()
        .take(MAX_CONCEPT_DAG_NODES)
        .map(|c| (c.id.as_str(), c))
        .collect();

    let mut edge_verifications = Vec::new();
    let mut mandatory_edge_count = 0usize;
    let mut preserved_mandatory_edge_count = 0usize;

    for child in dag.claims.iter().take(MAX_CONCEPT_DAG_NODES) {
        for parent_id in &child.parent_ids {
            let parent_claim = claim_by_id.get(parent_id.as_str()).copied();
            let _parent_mandatory = parent_claim
                .map(|p| p.mandatory_core_causal)
                .unwrap_or(false);
            let is_mandatory_edge = child.mandatory_core_causal;
            let parent_retained = retained_ids.contains(parent_id);
            let child_retained = retained_ids.contains(&child.id);

            let src_pol = detect_causal_polarity(&child.statement);
            let (ad_pol, prop_ok) = match entry_by_id.get(&child.id) {
                Some(e) => (e.causal_polarity, e.quantitative_scale_ratio_preserved),
                None => (src_pol, false),
            };
            let polarity_preserved = src_pol == ad_pol;
            let edge_ok = parent_retained && child_retained && polarity_preserved && prop_ok;

            if is_mandatory_edge {
                mandatory_edge_count += 1;
                if edge_ok {
                    preserved_mandatory_edge_count += 1;
                }
            }

            edge_verifications.push(AnalogyEdgeVerification {
                parent_concept_id: parent_id.clone(),
                child_concept_id: child.id.clone(),
                parent_retained,
                child_retained,
                is_mandatory_causal_edge: is_mandatory_edge,
                source_polarity: src_pol,
                adapted_polarity: ad_pol,
                polarity_preserved,
                proportion_ratio_preserved: prop_ok,
            });
        }
    }

    let all_nodes_within_bound = max_measured_loss <= fidelity_loss_bound;
    let all_mandatory_nodes_retained = dag
        .claims
        .iter()
        .take(MAX_CONCEPT_DAG_NODES)
        .all(|c| !c.mandatory_core_causal || retained_ids.contains(&c.id));
    let preserves_mandatory_causal_edges = all_mandatory_nodes_retained
        && mandatory_edge_count == preserved_mandatory_edge_count
        && entries.iter().all(|e| e.quantitative_scale_ratio_preserved)
        && all_nodes_within_bound;

    Ok(AnalogyMapping {
        schema: "synth.story-analogy-mapping/v1".to_string(),
        preset_slug: profile.preset_slug.clone(),
        locale_bcp47: profile.locale.bcp47_tag.clone(),
        fidelity_loss_bound,
        max_measured_fidelity_loss: max_measured_loss,
        preserves_mandatory_causal_edges,
        mandatory_causal_edge_count: mandatory_edge_count,
        preserved_mandatory_causal_edge_count: preserved_mandatory_edge_count,
        entries,
        edge_verifications,
    })
}

// ============================================================================
// FR-AUD-03: DataVisualEncodingPlan -> VEC-* Shader Directives + WCAG-AAA
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataChartKind {
    SankeyFlow,
    ChoroplethMap,
    SparklineTimeline,
    BarComparison,
}

impl DataChartKind {
    pub const fn vec_shader_id(self) -> &'static str {
        match self {
            Self::BarComparison => VEC_SHADER_BAR_COMPARISON,
            Self::SankeyFlow => VEC_SHADER_SANKEY_FLOW,
            Self::ChoroplethMap => VEC_SHADER_CHOROPLETH_MAP,
            Self::SparklineTimeline => VEC_SHADER_SPARKLINE_TIMELINE,
        }
    }

    pub const fn kernel_slug(self) -> &'static str {
        match self {
            Self::SankeyFlow => "sankey_flow",
            Self::ChoroplethMap => "choropleth_map",
            Self::SparklineTimeline => "sparkline_timeline",
            Self::BarComparison => "bar_comparison",
        }
    }

    pub const fn etalon_shader_symbol(self) -> &'static str {
        match self {
            Self::SankeyFlow => "etalon.vec.sankey_alluvial_cubic_ribbon",
            Self::ChoroplethMap => "etalon.vec.choropleth_cartographic_plate",
            Self::SparklineTimeline => "etalon.vec.sparkline_temporal_ribbon",
            Self::BarComparison => "etalon.vec.bar_comparison_proportional_glyph",
        }
    }

    pub const fn hypermedia_morphism_id(self) -> &'static str {
        match self {
            Self::SankeyFlow => "hypermedia.discourse.render_hierarchical_flow_and_network_diagram",
            Self::ChoroplethMap => "hypermedia.discourse.render_thematic_cartographic_map_sheet",
            Self::SparklineTimeline => "hypermedia.discourse.render_statistical_and_scientific_plot",
            Self::BarComparison => "hypermedia.discourse.render_statistical_and_scientific_plot",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DataVisualEncodingDirective {
    pub claim_id: String,
    pub chart_kind: DataChartKind,
    pub vec_shader_id: String,
    pub vec_kernel_name: String,
    pub etalon_shader_symbol: String,
    pub hypermedia_morphism_id: String,
    pub supporting_callout_shader: String,
    pub qudt_unit_iri: String,
    pub extracted_values: Vec<f64>,
    pub branch_tag: Option<String>,
    pub show_uncertainty_ribbon: bool,
    pub show_qudt_annotations: bool,
    pub physicalized_3d_stage_card: bool,
    pub oklch_contrast_pair: OklchWcagAaaPair,
    pub source_claim_blake3: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DataVisualEncodingPlan {
    pub schema: String,
    pub preset_slug: String,
    pub locale_bcp47: String,
    pub directive_count: usize,
    pub all_contrast_pairs_wcag_aaa: bool,
    pub min_contrast_ratio: f64,
    pub active_vec_shaders: Vec<String>,
    pub directives: Vec<DataVisualEncodingDirective>,
}

fn classify_chart_kind(claim: &IngestedClaimRecord, preset: AudiencePresetKind) -> DataChartKind {
    let lower = claim.statement.to_ascii_lowercase();
    let unit_lower = claim
        .qudt_unit_iri
        .as_deref()
        .unwrap_or("")
        .to_ascii_lowercase();

    let is_flow = lower.contains("flow")
        || lower.contains("budget")
        || lower.contains("allocation")
        || lower.contains("discharge")
        || lower.contains("transfer")
        || lower.contains("flux")
        || lower.contains("inflow")
        || unit_lower.contains("per-sec")
        || unit_lower.contains("watt")
        || unit_lower.contains("joule");
    let is_spatial = lower.contains("catchment")
        || lower.contains("basin")
        || lower.contains("region")
        || lower.contains("zone")
        || lower.contains("corridor")
        || lower.contains("hectare")
        || lower.contains("map")
        || lower.contains("spatial")
        || unit_lower.contains("ha")
        || unit_lower.contains("m2")
        || unit_lower.contains("km2");
    let is_timeline = lower.contains("timeline")
        || lower.contains("trend")
        || lower.contains("series")
        || lower.contains("seasonal")
        || lower.contains("annual")
        || lower.contains("monthly")
        || lower.contains("over time")
        || lower.contains("century")
        || lower.contains("decade");

    if preset == AudiencePresetKind::EarlyChildhood && !is_flow {
        DataChartKind::BarComparison
    } else if is_flow {
        DataChartKind::SankeyFlow
    } else if is_spatial {
        DataChartKind::ChoroplethMap
    } else if is_timeline {
        DataChartKind::SparklineTimeline
    } else {
        DataChartKind::BarComparison
    }
}

pub fn build_data_visual_encoding_plan(
    dag: &CausalConceptDagDocument,
    retained_mask: u64,
    profile: &AudienceProfileSpec,
) -> Result<DataVisualEncodingPlan, String> {
    let mut directives = Vec::new();
    let mut active_shaders = BTreeSet::new();
    let mut min_cr = f64::INFINITY;

    let mut series_idx = 0usize;
    for (idx, claim) in dag.claims.iter().take(MAX_CONCEPT_DAG_NODES).enumerate() {
        if ((retained_mask >> idx) & 1) == 0 {
            continue;
        }
        if !claim.quantitative_claim && claim.qudt_unit_iri.is_none() {
            continue;
        }
        let chart_kind = classify_chart_kind(claim, profile.preset);
        let contrast = build_preset_contrast_pair(
            profile.preset,
            &format!("{}_{}", chart_kind.kernel_slug(), claim.id),
            series_idx,
        )?;
        series_idx += 1;
        min_cr = min_cr
            .min(contrast.contrast_ratio)
            .min(contrast.accent_contrast_ratio);

        let vec_id = chart_kind.vec_shader_id().to_string();
        active_shaders.insert(vec_id.clone());
        active_shaders.insert(VEC_SHADER_KINETIC_CALLOUT.to_string());

        let extracted_values = extract_numeric_literals(&claim.statement);
        let claim_digest = blake3::hash(
            format!(
                "{}|{}|{}",
                claim.id,
                claim.statement,
                claim.qudt_unit_iri.as_deref().unwrap_or("")
            )
            .as_bytes(),
        )
        .to_hex()
        .to_string();

        directives.push(DataVisualEncodingDirective {
            claim_id: claim.id.clone(),
            chart_kind,
            vec_shader_id: vec_id,
            vec_kernel_name: chart_kind.kernel_slug().to_string(),
            etalon_shader_symbol: chart_kind.etalon_shader_symbol().to_string(),
            hypermedia_morphism_id: chart_kind.hypermedia_morphism_id().to_string(),
            supporting_callout_shader: VEC_SHADER_KINETIC_CALLOUT.to_string(),
            qudt_unit_iri: claim
                .qudt_unit_iri
                .clone()
                .unwrap_or_else(|| "http://qudt.org/vocab/unit/UNITLESS".to_string()),
            extracted_values,
            branch_tag: claim.branch.clone(),
            show_uncertainty_ribbon: matches!(
                profile.preset,
                AudiencePresetKind::PractitionerTechnician | AudiencePresetKind::ExecutiveBrief
            ),
            show_qudt_annotations: profile.preset != AudiencePresetKind::EarlyChildhood,
            physicalized_3d_stage_card: matches!(
                profile.preset,
                AudiencePresetKind::EarlyChildhood | AudiencePresetKind::CitizenExplainer
            ),
            oklch_contrast_pair: contrast,
            source_claim_blake3: claim_digest,
        });
    }

    if directives.is_empty() {
        min_cr = build_preset_contrast_pair(profile.preset, "baseline_caption_check", 0)?.contrast_ratio;
    }

    let all_aaa = directives.iter().all(|d| {
        d.oklch_contrast_pair.wcag_aaa_verified
            && d.oklch_contrast_pair.contrast_ratio >= WCAG_AAA_CONTRAST_MIN
            && d.oklch_contrast_pair.accent_contrast_ratio >= WCAG_AAA_CONTRAST_MIN
    });

    Ok(DataVisualEncodingPlan {
        schema: "synth.story-data-visual-encoding-plan/v1".to_string(),
        preset_slug: profile.preset_slug.clone(),
        locale_bcp47: profile.locale.bcp47_tag.clone(),
        directive_count: directives.len(),
        all_contrast_pairs_wcag_aaa: all_aaa,
        min_contrast_ratio: min_cr,
        active_vec_shaders: active_shaders.into_iter().collect(),
        directives,
    })
}

// ============================================================================
// FR-AUD-04: AccessibilityCompanionBundle (TTML 2, WebVTT, AD, SignLanguage)
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimedCaptionCue {
    pub cue_id: String,
    pub concept_id: String,
    pub start_flick: u64,
    pub end_flick: u64,
    pub start_timecode: String,
    pub end_timecode: String,
    pub speaker: String,
    pub text: String,
    pub wrapped_lines: Vec<String>,
    pub direction: ScriptDirection,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioDescriptionCue {
    pub cue_id: String,
    pub concept_id: String,
    pub start_flick: u64,
    pub end_flick: u64,
    pub start_timecode: String,
    pub end_timecode: String,
    pub duration_seconds: f64,
    pub description_text: String,
    pub sidechain_duck_db: f32,
    pub duck_attack_ms: u16,
    pub duck_release_ms: u16,
    pub dialogue_gap_verified: bool,
    pub locale_bcp47: String,
    pub sanctuary_local_only: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioDescriptionTrack {
    pub schema: String,
    pub morphism_id: String,
    pub locale_bcp47: String,
    pub dialogue_to_bed_snr_db: f32,
    pub all_gaps_non_overlapping: bool,
    pub cues: Vec<AudioDescriptionCue>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SignLanguageCue {
    pub cue_id: String,
    pub concept_id: String,
    pub start_flick: u64,
    pub end_flick: u64,
    pub start_timecode: String,
    pub end_timecode: String,
    pub sign_language_bcp47: String,
    pub gloss_tokens: Vec<String>,
    pub handshape_cadence_hz: f32,
    pub max_motion_flash_hz: f32,
    pub source_text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SignLanguageAvatarSlot10d {
    pub schema: String,
    pub slot_id: String,
    pub skl2_rig_uri: String,
    pub mrp1_facs_52_enabled: bool,
    pub slot_anchor: String,
    pub viewport_rect_norm: [f64; 4],
    pub sign_language_bcp47: String,
    pub script_direction: ScriptDirection,
    pub max_motion_flash_hz: f32,
    pub cues: Vec<SignLanguageCue>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AccessibilityCompanionBundle {
    pub schema: String,
    pub preset_slug: String,
    pub locale_bcp47: String,
    pub total_duration_flicks: u64,
    pub caption_contrast_pair: OklchWcagAaaPair,
    pub captions_ttml_xml: String,
    pub captions_webvtt: String,
    pub audio_description: AudioDescriptionTrack,
    pub sign_language_slot_10d: SignLanguageAvatarSlot10d,
    pub timed_caption_cues: Vec<TimedCaptionCue>,
}

pub fn flicks_to_timecode_ms(flicks: u64) -> String {
    let half_ms_flicks = (FLICKS_PER_SECOND as u128) / 2000;
    let total_ms =
        (((flicks as u128) * 1000 + half_ms_flicks) / (FLICKS_PER_SECOND as u128)) as u64;
    let ms = total_ms % 1000;
    let total_sec = total_ms / 1000;
    let s = total_sec % 60;
    let m = (total_sec / 60) % 60;
    let h = total_sec / 3600;
    format!("{h:02}:{m:02}:{s:02}.{ms:03}")
}

fn xml_escape_text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn wrap_caption_lines(text: &str, max_chars_per_line: usize) -> Vec<String> {
    let clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.is_empty() {
        return vec![String::new()];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in clean.split_whitespace() {
        let next_len = if current.is_empty() {
            word.len()
        } else {
            current.len() + 1 + word.len()
        };
        if next_len > max_chars_per_line && !current.is_empty() {
            lines.push(current);
            current = word.to_string();
        } else {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn extract_sign_gloss_tokens(text: &str) -> Vec<String> {
    let stopwords = [
        "the", "a", "an", "of", "by", "to", "in", "on", "at", "via", "for", "and", "or", "is",
        "are", "that", "this", "along",
    ];
    let mut tokens = Vec::new();
    for raw in text.split_whitespace() {
        let trimmed = raw.trim_matches(|c: char| {
            matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | '(' | ')' | '[' | ']' | '"')
        });
        if trimmed.is_empty()
            || trimmed.starts_with("http://")
            || trimmed.starts_with("https://")
            || trimmed.starts_with("urn:")
            || trimmed.starts_with('[')
        {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if stopwords.contains(&lower.as_str()) {
            continue;
        }
        tokens.push(trimmed.to_ascii_uppercase());
    }
    if tokens.is_empty() {
        tokens.push("SIGN_BEAT".to_string());
    }
    tokens
}

pub fn build_accessibility_companion_bundle(
    project_did: &str,
    title: &str,
    fps: u32,
    analogy_mapping: &AnalogyMapping,
    visual_plan: &DataVisualEncodingPlan,
    profile: &AudienceProfileSpec,
    sanctuary_tainted: bool,
) -> Result<AccessibilityCompanionBundle, String> {
    let caption_contrast = build_preset_contrast_pair(profile.preset, "captions_ui_overlay", 0)?;
    if !caption_contrast.wcag_aaa_verified {
        return Err("caption Oklch contrast failed WCAG-AAA >= 7.0:1 verification".to_string());
    }

    let visual_by_claim: BTreeMap<&str, &DataVisualEncodingDirective> = visual_plan
        .directives
        .iter()
        .map(|d| (d.claim_id.as_str(), d))
        .collect();

    let mut caption_cues = Vec::with_capacity(analogy_mapping.entries.len());
    let mut ad_cues = Vec::with_capacity(analogy_mapping.entries.len());
    let mut sign_cues = Vec::with_capacity(analogy_mapping.entries.len());

    let mut cursor_flick: u64 = 0;
    let wpm = f64::from(profile.pacing_wpm.max(60));
    let min_hold_flicks = seconds_to_flicks(profile.min_shot_hold_seconds).max(FLICKS_PER_SECOND);
    let pause_sec_base = f64::from(profile.comprehension_pause_ms.max(800)) / 1000.0;
    let gap_pad_flicks = seconds_to_flicks(0.15).max(1);

    for (idx, entry) in analogy_mapping.entries.iter().enumerate() {
        let cue_num = idx + 1;
        let word_count = entry.adapted_statement.split_whitespace().count().max(3) as f64;
        let spoken_sec = (word_count * 60.0 / wpm).max(profile.min_shot_hold_seconds);
        let spoken_flicks = seconds_to_flicks(spoken_sec).max(min_hold_flicks);

        let cap_start = cursor_flick;
        let cap_end = cap_start.saturating_add(spoken_flicks);
        let safe_vtt_text = entry.adapted_statement.replace("-->", "->");
        let wrapped = wrap_caption_lines(&safe_vtt_text, 44);

        let speaker_label = match profile.preset {
            AudiencePresetKind::EarlyChildhood => "Storyteller",
            AudiencePresetKind::PractitionerTechnician => "Technical Brief",
            _ => "Narrator",
        }
        .to_string();

        caption_cues.push(TimedCaptionCue {
            cue_id: format!("cue_{cue_num:03}"),
            concept_id: entry.concept_id.clone(),
            start_flick: cap_start,
            end_flick: cap_end,
            start_timecode: flicks_to_timecode_ms(cap_start),
            end_timecode: flicks_to_timecode_ms(cap_end),
            speaker: speaker_label,
            text: safe_vtt_text.clone(),
            wrapped_lines: wrapped,
            direction: profile.locale.script_direction,
        });

        let gloss_tokens = extract_sign_gloss_tokens(&entry.adapted_statement);
        let cadence_hz = ((wpm / 60.0) * 0.72).min(profile.max_flash_hz * 0.85) as f32;
        sign_cues.push(SignLanguageCue {
            cue_id: format!("sign_{cue_num:03}"),
            concept_id: entry.concept_id.clone(),
            start_flick: cap_start,
            end_flick: cap_end,
            start_timecode: flicks_to_timecode_ms(cap_start),
            end_timecode: flicks_to_timecode_ms(cap_end),
            sign_language_bcp47: profile.locale.sign_language_bcp47.clone(),
            gloss_tokens,
            handshape_cadence_hz: cadence_hz,
            max_motion_flash_hz: (profile.max_flash_hz as f32).min(2.9),
            source_text: safe_vtt_text,
        });

        let ad_text = if let Some(dir) = visual_by_claim.get(entry.concept_id.as_str()) {
            format!(
                "Visual plate {} ({}) displays {} in high-contrast Oklch {} on {} ({}).",
                dir.vec_shader_id,
                dir.vec_kernel_name,
                entry.domain_analogy_title,
                dir.oklch_contrast_pair.accent_srgb_hex,
                dir.oklch_contrast_pair.background_srgb_hex,
                dir.qudt_unit_iri,
            )
        } else {
            format!(
                "Scene visual hold on {}: {}.",
                entry.domain_analogy_title,
                profile.visual_abstraction.label_for_ad(),
            )
        };
        let ad_words = ad_text.split_whitespace().count().max(4) as f64;
        let ad_sec = (ad_words * 60.0 / (wpm * 1.05)).max(pause_sec_base);
        let total_gap_flicks = seconds_to_flicks(ad_sec + 0.35).max(seconds_to_flicks(1.6));
        let ad_start = cap_end.saturating_add(gap_pad_flicks);
        let ad_end = cap_end
            .saturating_add(total_gap_flicks)
            .saturating_sub(gap_pad_flicks);
        let ad_dur_s = ((ad_end.saturating_sub(ad_start)) as f64) / (FLICKS_PER_SECOND as f64);

        ad_cues.push(AudioDescriptionCue {
            cue_id: format!("ad_{cue_num:03}"),
            concept_id: entry.concept_id.clone(),
            start_flick: ad_start,
            end_flick: ad_end,
            start_timecode: flicks_to_timecode_ms(ad_start),
            end_timecode: flicks_to_timecode_ms(ad_end),
            duration_seconds: ad_dur_s,
            description_text: ad_text,
            sidechain_duck_db: -profile.dialogue_to_bed_snr_db.abs(),
            duck_attack_ms: 85,
            duck_release_ms: 240,
            dialogue_gap_verified: false,
            locale_bcp47: profile.locale.bcp47_tag.clone(),
            sanctuary_local_only: sanctuary_tainted,
        });

        cursor_flick = cap_end.saturating_add(total_gap_flicks);
    }

    for ad in &mut ad_cues {
        let overlaps_caption = caption_cues
            .iter()
            .any(|cap| ad.start_flick < cap.end_flick && ad.end_flick > cap.start_flick);
        ad.dialogue_gap_verified = !overlaps_caption && ad.end_flick > ad.start_flick;
    }
    let all_gaps_non_overlapping = ad_cues.iter().all(|c| c.dialogue_gap_verified);

    let ttml_xml = render_w3c_ttml2_xml(
        project_did,
        title,
        fps,
        profile,
        &caption_contrast,
        &caption_cues,
    );
    let webvtt = render_webvtt_captions(title, profile, &caption_contrast, &caption_cues);

    let audio_description = AudioDescriptionTrack {
        schema: "synth.story-audio-description/v1".to_string(),
        morphism_id: "hypermedia.acoustics.synthesize_ducked_audio_description_track".to_string(),
        locale_bcp47: profile.locale.bcp47_tag.clone(),
        dialogue_to_bed_snr_db: profile.dialogue_to_bed_snr_db,
        all_gaps_non_overlapping,
        cues: ad_cues,
    };

    let (slot_anchor, viewport_rect_norm) = if profile.locale.is_rtl {
        ("BottomLeft".to_string(), [0.02, 0.56, 0.22, 0.36])
    } else {
        ("BottomRight".to_string(), [0.76, 0.56, 0.22, 0.36])
    };

    let sign_language_slot_10d = SignLanguageAvatarSlot10d {
        schema: "synth.story-sign-language-slot10d/v1".to_string(),
        slot_id: format!("sign_slot_{}", profile.preset_slug),
        skl2_rig_uri: "qualia://10d/avatars/sign_interpreter_skl2_mrp1.10d".to_string(),
        mrp1_facs_52_enabled: true,
        slot_anchor,
        viewport_rect_norm,
        sign_language_bcp47: profile.locale.sign_language_bcp47.clone(),
        script_direction: profile.locale.script_direction,
        max_motion_flash_hz: (profile.max_flash_hz as f32).min(2.9),
        cues: sign_cues,
    };

    Ok(AccessibilityCompanionBundle {
        schema: "synth.story-accessibility-bundle/v1".to_string(),
        preset_slug: profile.preset_slug.clone(),
        locale_bcp47: profile.locale.bcp47_tag.clone(),
        total_duration_flicks: cursor_flick,
        caption_contrast_pair: caption_contrast,
        captions_ttml_xml: ttml_xml,
        captions_webvtt: webvtt,
        audio_description,
        sign_language_slot_10d,
        timed_caption_cues: caption_cues,
    })
}

impl VisualAbstractionEnvelope {
    const fn label_for_ad(self) -> &'static str {
        match self {
            Self::PhotorealCinema => "photorealistic 3D camera stage",
            Self::Stylized3dAnimation => "stylized 3D animated scene",
            Self::Editorial2dMotionGraphics => "editorial 2D motion-graphics plate",
            Self::TechnicalCutawayCad => "technical CAD cutaway diagram",
            Self::SymbolicOrigamiSilhouette => "calm symbolic silhouette abstraction",
        }
    }
}

fn render_w3c_ttml2_xml(
    project_did: &str,
    title: &str,
    fps: u32,
    profile: &AudienceProfileSpec,
    contrast: &OklchWcagAaaPair,
    cues: &[TimedCaptionCue],
) -> String {
    let dir_attr = if profile.locale.is_rtl { "rtl" } else { "ltr" };
    let text_align = if profile.locale.is_rtl { "end" } else { "center" };
    let mut xml = String::new();
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str(&format!(
        "<tt xmlns=\"http://www.w3.org/ns/ttml\" xmlns:ttp=\"http://www.w3.org/ns/ttml#parameter\" xmlns:tts=\"http://www.w3.org/ns/ttml#styling\" xmlns:ttm=\"http://www.w3.org/ns/ttml#metadata\" ttp:contentProfiles=\"http://www.w3.org/ns/ttml/profile/imsc1.1/text\" ttp:timeBase=\"media\" ttp:frameRate=\"{}\" xml:lang=\"{}\">\n",
        fps.max(1),
        xml_escape_text(&profile.locale.bcp47_tag)
    ));
    xml.push_str("  <head>\n");
    xml.push_str("    <metadata>\n");
    xml.push_str(&format!(
        "      <ttm:title>{} ({})</ttm:title>\n",
        xml_escape_text(title),
        xml_escape_text(&profile.preset_slug)
    ));
    xml.push_str(&format!(
        "      <ttm:desc>Project {}; Guardianship {}; WCAG-AAA {:.2}:1; MaxFlash {:.2} Hz</ttm:desc>\n",
        xml_escape_text(project_did),
        xml_escape_text(&profile.guardianship.age_band_rating),
        contrast.contrast_ratio,
        profile.guardianship.max_flash_hz
    ));
    xml.push_str("      <ttm:copyright>Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0</ttm:copyright>\n");
    xml.push_str("    </metadata>\n");
    xml.push_str("    <styling>\n");
    xml.push_str(&format!(
        "      <style xml:id=\"s_wcag_aaa\" tts:color=\"{}\" tts:backgroundColor=\"{}\" tts:fontFamily=\"sansSerif\" tts:fontSize=\"100%\" tts:lineHeight=\"125%\" tts:direction=\"{}\" tts:textAlign=\"{}\"/>\n",
        contrast.foreground_srgb_hex, contrast.background_srgb_hex, dir_attr, text_align
    ));
    xml.push_str(&format!(
        "      <style xml:id=\"s_accent\" tts:color=\"{}\" tts:backgroundColor=\"{}\" tts:fontWeight=\"bold\"/>\n",
        contrast.accent_srgb_hex, contrast.background_srgb_hex
    ));
    xml.push_str("    </styling>\n");
    xml.push_str("    <layout>\n");
    xml.push_str("      <region xml:id=\"r_caption\" tts:origin=\"8% 78%\" tts:extent=\"84% 16%\" tts:displayAlign=\"after\"/>\n");
    xml.push_str("    </layout>\n");
    xml.push_str("  </head>\n");
    xml.push_str(&format!(
        "  <body region=\"r_caption\" style=\"s_wcag_aaa\">\n    <div xml:id=\"div_{}\">\n",
        xml_escape_text(&profile.preset_slug)
    ));
    for cue in cues {
        let joined_lines = cue
            .wrapped_lines
            .iter()
            .map(|l| xml_escape_text(l))
            .collect::<Vec<_>>()
            .join("<br/>");
        xml.push_str(&format!(
            "      <p xml:id=\"{}\" begin=\"{}\" end=\"{}\" ttm:agent=\"{}\">{}</p>\n",
            xml_escape_text(&cue.cue_id),
            cue.start_timecode,
            cue.end_timecode,
            xml_escape_text(&cue.speaker),
            joined_lines
        ));
    }
    xml.push_str("    </div>\n  </body>\n</tt>\n");
    xml
}

fn render_webvtt_captions(
    title: &str,
    profile: &AudienceProfileSpec,
    contrast: &OklchWcagAaaPair,
    cues: &[TimedCaptionCue],
) -> String {
    let mut vtt = String::new();
    vtt.push_str(&format!(
        "WEBVTT - {} ({})\n",
        title.replace('\n', " "),
        profile.preset_slug
    ));
    vtt.push_str(&format!("Kind: captions\nLanguage: {}\n", profile.locale.bcp47_tag));
    vtt.push_str(&format!(
        "X-Script-Direction: {}\nX-Guardianship-Age-Band: {}\n\n",
        profile.locale.script_direction.as_str(),
        profile.guardianship.age_band_rating
    ));
    vtt.push_str("STYLE\n::cue {\n");
    vtt.push_str(&format!("  color: {};\n", contrast.foreground_srgb_hex));
    vtt.push_str(&format!(
        "  background-color: {};\n",
        contrast.background_srgb_hex
    ));
    vtt.push_str(&format!(
        "  direction: {};\n",
        if profile.locale.is_rtl { "rtl" } else { "ltr" }
    ));
    vtt.push_str("}\n\n");

    let align_setting = if profile.locale.is_rtl {
        "align:end line:85%"
    } else {
        "align:center line:85%"
    };
    for cue in cues {
        vtt.push_str(&format!("{}\n", cue.cue_id));
        vtt.push_str(&format!(
            "{} --> {} {align_setting}\n",
            cue.start_timecode, cue.end_timecode
        ));
        for line in &cue.wrapped_lines {
            vtt.push_str(line);
            vtt.push('\n');
        }
        vtt.push('\n');
    }
    vtt
}

// ============================================================================
// FR-AUD-01 & FR-AUD-06: Proportionality Solver & Multi-Audience Variant Tree
// ============================================================================

fn close_ancestors(mut mask: u64, parent_masks: &[u64]) -> u64 {
    let n = parent_masks.len().min(MAX_CONCEPT_DAG_NODES);
    loop {
        let prev = mask;
        for (i, &pm) in parent_masks.iter().take(n).enumerate() {
            if ((mask >> i) & 1) == 1 {
                mask |= pm;
            }
        }
        if mask == prev {
            break;
        }
    }
    mask
}

fn build_parent_masks(claims: &[IngestedClaimRecord]) -> Vec<u64> {
    let n = claims.len().min(MAX_CONCEPT_DAG_NODES);
    let mut parent_masks = vec![0u64; n];
    for (i, claim) in claims.iter().take(n).enumerate() {
        let mut pm = 0u64;
        for pid in &claim.parent_ids {
            if let Some(pos) = claims.iter().take(n).position(|c| &c.id == pid) {
                pm |= 1u64 << pos;
            }
        }
        parent_masks[i] = pm;
    }
    parent_masks
}

fn ancestor_quant_count(idx: usize, parent_masks: &[u64], quant_mask: u64) -> u32 {
    let closure = close_ancestors(1u64 << idx, parent_masks);
    (closure & quant_mask).count_ones()
}

pub fn select_proportional_concept_mask(
    claims: &[IngestedClaimRecord],
    preset: AudiencePresetKind,
) -> u64 {
    let n = claims.len().min(MAX_CONCEPT_DAG_NODES);
    if n == 0 {
        return 0;
    }
    let parent_masks = build_parent_masks(claims);
    let mut mandatory_seed = 0u64;
    let mut quant_mask = 0u64;

    for (i, c) in claims.iter().take(n).enumerate() {
        if c.mandatory_core_causal {
            mandatory_seed |= 1u64 << i;
        }
        if c.quantitative_claim {
            quant_mask |= 1u64 << i;
        }
    }
    let mandatory_mask = close_ancestors(mandatory_seed, &parent_masks);
    let mand_quant_count = (mandatory_mask & quant_mask).count_ones();
    let (_, _, min_q_pm, max_q_pm, _) = preset.shacl_bounds();
    let target_q_pm = ((u32::from(min_q_pm) + u32::from(max_q_pm)) / 2) as i32;

    let mut opt_quant: Vec<usize> = (0..n)
        .filter(|&i| ((mandatory_mask >> i) & 1) == 0 && ((quant_mask >> i) & 1) == 1)
        .collect();
    let mut opt_qual: Vec<usize> = (0..n)
        .filter(|&i| ((mandatory_mask >> i) & 1) == 0 && ((quant_mask >> i) & 1) == 0)
        .collect();

    // Order qualitative candidates with fewest quantitative ancestors first so low-quant tiers can satisfy bounds cleanly.
    opt_qual.sort_by_key(|&i| (ancestor_quant_count(i, &parent_masks, quant_mask), i));
    opt_quant.sort_by_key(|&i| (ancestor_quant_count(i, &parent_masks, quant_mask), i));

    let mut best_mask: Option<u64> = None;
    let mut best_score: Option<(i32, i32, i32)> = None;

    for k_q in 0..=opt_quant.len() {
        for k_n in 0..=opt_qual.len() {
            let mut m = mandatory_mask;
            for &qi in &opt_quant[..k_q] {
                m |= 1u64 << qi;
            }
            for &ni in &opt_qual[..k_n] {
                m |= 1u64 << ni;
            }
            let closed = close_ancestors(m, &parent_masks);
            let tot = closed.count_ones().max(1);
            let q = (closed & quant_mask).count_ones();
            let pm = ((q * 1000) / tot) as u16;
            if pm < min_q_pm || pm > max_q_pm {
                continue;
            }
            let dist = -(i32::from(pm) - target_q_pm).abs();
            let score = match preset {
                AudiencePresetKind::EarlyChildhood => {
                    let only_mand_q = i32::from(q <= mand_quant_count);
                    (only_mand_q, tot as i32, -(i32::from(pm)))
                }
                AudiencePresetKind::PractitionerTechnician => (q as i32, tot as i32, dist),
                _ => (tot as i32, q as i32, dist),
            };
            let is_better = match best_score {
                Some(prev) => score > prev,
                None => true,
            };
            if is_better {
                best_score = Some(score);
                best_mask = Some(closed);
            }
        }
    }

    best_mask.unwrap_or(mandatory_mask)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledVariantFiles {
    pub profile_json: PathBuf,
    pub analogy_mapping_json: PathBuf,
    pub data_visual_encoding_json: PathBuf,
    pub captions_ttml: PathBuf,
    pub captions_vtt: PathBuf,
    pub audio_description_json: PathBuf,
    pub sign_language_slot10d_json: PathBuf,
    pub guardianship_binding_json: PathBuf,
    pub variant_concept_dag_q42: PathBuf,
    pub variant_manifest_json: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompiledAudienceVariant {
    pub profile: AudienceProfileSpec,
    pub variant_dir_name: String,
    pub variant_dir: PathBuf,
    pub retained_concept_mask_u64: u64,
    pub retained_claim_ids: Vec<String>,
    pub mandatory_causal_claim_ids: Vec<String>,
    pub shacl_proportionality_admitted: bool,
    pub shacl_quant_permille: u16,
    pub analogy_mapping: AnalogyMapping,
    pub visual_encoding_plan: DataVisualEncodingPlan,
    pub accessibility_bundle: AccessibilityCompanionBundle,
    pub guardianship_binding: GuardianshipBinding,
    pub variant_q42_blake3: String,
    pub variant_q42_quins: usize,
    pub sanctuary_local_execution_only: bool,
    pub files: CompiledVariantFiles,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MultiAudienceVariantTreeReport {
    pub schema: String,
    pub project_did: String,
    pub source_dag_blake3: String,
    pub variant_count: usize,
    pub all_variants_shacl_admitted: bool,
    pub all_mandatory_causal_nodes_preserved: bool,
    pub tree_manifest_path: PathBuf,
    pub variants: Vec<CompiledAudienceVariant>,
}

fn sanitize_iri_segment(raw: &str) -> String {
    let s: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() {
        "story".to_string()
    } else {
        s
    }
}

#[derive(Default)]
pub struct AudienceAdaptationEngine;

impl AudienceAdaptationEngine {
    pub fn compile_single_variant(
        &self,
        project_did: &str,
        project_title: &str,
        project_slug: &str,
        fps: u32,
        dag: &CausalConceptDagDocument,
        profile: &AudienceProfileSpec,
        variant_dir_name: &str,
        variant_dir: &Path,
    ) -> Result<CompiledAudienceVariant, String> {
        if dag.claims.is_empty() || dag.claims.len() > MAX_CONCEPT_DAG_NODES {
            return Err(format!(
                "Concept DAG claim count {} must be in 1..={MAX_CONCEPT_DAG_NODES}",
                dag.claims.len()
            ));
        }
        profile.validate_against_shacl_bounds()?;

        let retained_mask = select_proportional_concept_mask(&dag.claims, profile.preset);
        let nodes = to_zero_heap_concepts(&dag.claims);

        let aud_claim = [AudienceProportionalityClaim {
            preset: profile.preset,
            _pad0: 0,
            pacing_wpm: profile.pacing_wpm,
            max_flash_millihz: (profile.max_flash_hz * 1000.0).round().max(0.0) as u16,
            _pad1: 0,
            retained_concept_mask_u64: retained_mask,
        }];
        let input = StoryProjectAuditInput {
            project_did_hash: q_hash(project_did),
            flick_rate_per_second: FLICKS_PER_SECOND,
            active_arena_bytes: 0,
            concepts: &nodes,
            characters: &[],
            styles: &[],
            audiences: &aud_claim,
            shots: &[],
        };
        let mut violations = [StoryBibleViolation {
            code: StoryViolationCode::SentinelArenaBudgetExceeded,
            subject_did_hash: 0,
        }; 16];
        let mut quins = [NQuin::default(); 4];
        let verdict = audit_story_bible_zero_heap(&input, &mut violations, &mut quins);
        if !verdict.admitted {
            let codes: Vec<String> = violations[..verdict.violation_count.min(16)]
                .iter()
                .map(|v| format!("{:?}", v.code))
                .collect();
            let (min_wpm, max_wpm, min_q_pm, max_q_pm, _) = profile.preset.shacl_bounds();
            return Err(format!(
                "variant `{variant_dir_name}` failed 42 MiB Sentinel SHACL audit: {} (bounds: wpm={min_wpm}..={max_wpm}, quant_permille={min_q_pm}..={max_q_pm})",
                codes.join(", ")
            ));
        }

        let mut retained_claims = Vec::new();
        let mut retained_claim_ids = Vec::new();
        let mut mandatory_causal_claim_ids = Vec::new();
        let mut quant_retained = 0u32;

        for (idx, claim) in dag.claims.iter().take(MAX_CONCEPT_DAG_NODES).enumerate() {
            if claim.mandatory_core_causal {
                mandatory_causal_claim_ids.push(claim.id.clone());
            }
            if ((retained_mask >> idx) & 1) == 1 {
                retained_claims.push(claim.clone());
                retained_claim_ids.push(claim.id.clone());
                if claim.quantitative_claim {
                    quant_retained += 1;
                }
            }
        }
        let retained_total = (retained_claims.len() as u32).max(1);
        let shacl_quant_permille = ((quant_retained * 1000) / retained_total) as u16;
        let variant_sanctuary_tainted = retained_claims
            .iter()
            .any(|c| c.sanctuary_tainted_local_only);

        let guardianship_binding = profile.guardianship.clone().with_sanctuary_taint(
            profile.preset,
            &profile.locale,
            variant_sanctuary_tainted,
        );
        guardianship_binding.verify(profile.preset)?;

        let mut resolved_profile = profile.clone();
        resolved_profile.guardianship = guardianship_binding.clone();

        let analogy_mapping = build_analogy_mapping(dag, retained_mask, &resolved_profile)?;
        if !analogy_mapping.preserves_mandatory_causal_edges {
            return Err(format!(
                "variant `{variant_dir_name}` failed FR-AUD-01/02 mandatory causal edge or fidelity preservation (preserved {}/{}, max_loss={:.3} <= bound={:.3})",
                analogy_mapping.preserved_mandatory_causal_edge_count,
                analogy_mapping.mandatory_causal_edge_count,
                analogy_mapping.max_measured_fidelity_loss,
                analogy_mapping.fidelity_loss_bound,
            ));
        }

        let visual_encoding_plan =
            build_data_visual_encoding_plan(dag, retained_mask, &resolved_profile)?;
        if !visual_encoding_plan.all_contrast_pairs_wcag_aaa {
            return Err(format!(
                "variant `{variant_dir_name}` failed WCAG-AAA >= 7.0:1 Oklch contrast verification"
            ));
        }

        let accessibility_bundle = build_accessibility_companion_bundle(
            project_did,
            project_title,
            fps,
            &analogy_mapping,
            &visual_encoding_plan,
            &resolved_profile,
            variant_sanctuary_tainted,
        )?;

        let variant_project_iri = format!(
            "urn:qualia:story:project:{}:variant:{}",
            sanitize_iri_segment(project_slug),
            sanitize_iri_segment(variant_dir_name)
        );
        let q42_nodes: Vec<ConceptDagCompilerNode> = to_q42_compiler_concepts(&retained_claims);
        let (q42_bytes, q42_receipt) = compile_concept_dag_to_q42_volume(
            &variant_project_iri,
            &q42_nodes,
            variant_sanctuary_tainted,
        )
        .map_err(|e| format!("compile variant binary .q42 failed: {e}"))?;
        let verified_q42 = verify_story_q42_volume(
            &q42_bytes,
            Some((q42_receipt.lexicon_terms, q42_receipt.quin_count)),
        )
        .map_err(|e| format!("verify variant binary .q42 failed: {e}"))?;
        let q42_blake3 = blake3::hash(&q42_bytes).to_hex().to_string();

        fs::create_dir_all(variant_dir)
            .map_err(|e| format!("create variant dir `{}` failed: {e}", variant_dir.display()))?;

        let files = CompiledVariantFiles {
            profile_json: variant_dir.join("audience_profile.json"),
            analogy_mapping_json: variant_dir.join("analogy_mapping.json"),
            data_visual_encoding_json: variant_dir.join("data_visual_encoding.json"),
            captions_ttml: variant_dir.join("captions.ttml"),
            captions_vtt: variant_dir.join("captions.vtt"),
            audio_description_json: variant_dir.join("audio_description.json"),
            sign_language_slot10d_json: variant_dir.join("sign_language_avatar_slot10d.json"),
            guardianship_binding_json: variant_dir.join("guardianship_binding.json"),
            variant_concept_dag_q42: variant_dir.join("variant_concept_dag.q42"),
            variant_manifest_json: variant_dir.join("variant_manifest.json"),
        };

        write_pretty_json(&files.profile_json, &resolved_profile)?;
        write_pretty_json(&files.analogy_mapping_json, &analogy_mapping)?;
        write_pretty_json(&files.data_visual_encoding_json, &visual_encoding_plan)?;
        fs::write(
            &files.captions_ttml,
            accessibility_bundle.captions_ttml_xml.as_bytes(),
        )
        .map_err(|e| e.to_string())?;
        fs::write(
            &files.captions_vtt,
            accessibility_bundle.captions_webvtt.as_bytes(),
        )
        .map_err(|e| e.to_string())?;
        write_pretty_json(
            &files.audio_description_json,
            &accessibility_bundle.audio_description,
        )?;
        write_pretty_json(
            &files.sign_language_slot10d_json,
            &accessibility_bundle.sign_language_slot_10d,
        )?;
        write_pretty_json(&files.guardianship_binding_json, &guardianship_binding)?;
        fs::write(&files.variant_concept_dag_q42, &q42_bytes).map_err(|e| e.to_string())?;

        let manifest = json!({
            "schema": AUDIENCE_COMPILER_SCHEMA,
            "project_did": project_did,
            "variant_dir_name": variant_dir_name,
            "preset": audience_preset_canonical_name(resolved_profile.preset),
            "preset_slug": resolved_profile.preset_slug,
            "locale_bcp47": resolved_profile.locale.bcp47_tag,
            "script_direction": resolved_profile.locale.script_direction.as_str(),
            "retained_concept_mask_u64": retained_mask,
            "retained_claim_ids": retained_claim_ids,
            "mandatory_causal_claim_ids": mandatory_causal_claim_ids,
            "shacl_proportionality_admitted": true,
            "shacl_quant_permille": shacl_quant_permille,
            "preserves_mandatory_causal_edges": analogy_mapping.preserves_mandatory_causal_edges,
            "active_vec_shaders": visual_encoding_plan.active_vec_shaders,
            "wcag_aaa_min_contrast_ratio": visual_encoding_plan.min_contrast_ratio,
            "duty_of_care_shader": guardianship_binding.duty_of_care_shader,
            "max_flash_hz": guardianship_binding.max_flash_hz,
            "age_band_rating": guardianship_binding.age_band_rating,
            "sanctuary_local_execution_only": variant_sanctuary_tainted,
            "variant_q42_blake3": q42_blake3,
            "variant_q42_quins": verified_q42.quin_count,
            "variant_q42_sanctuary_flagged": verified_q42.sanctuary_flagged,
            "total_duration_flicks": accessibility_bundle.total_duration_flicks,
            "xmp_c2pa_metadata_sidecar": guardianship_binding.xmp_c2pa_metadata_sidecar,
        });
        write_pretty_json(&files.variant_manifest_json, &manifest)?;

        Ok(CompiledAudienceVariant {
            profile: resolved_profile,
            variant_dir_name: variant_dir_name.to_string(),
            variant_dir: variant_dir.to_path_buf(),
            retained_concept_mask_u64: retained_mask,
            retained_claim_ids,
            mandatory_causal_claim_ids,
            shacl_proportionality_admitted: true,
            shacl_quant_permille,
            analogy_mapping,
            visual_encoding_plan,
            accessibility_bundle,
            guardianship_binding,
            variant_q42_blake3: q42_blake3,
            variant_q42_quins: verified_q42.quin_count,
            sanctuary_local_execution_only: variant_sanctuary_tainted,
            files,
        })
    }

    pub fn compile_multi_audience_variant_tree(
        &self,
        project_root: &Path,
        dag: &CausalConceptDagDocument,
        profiles: &[AudienceProfileSpec],
    ) -> Result<MultiAudienceVariantTreeReport, String> {
        if profiles.is_empty() {
            return Err("compile_multi_audience_variant_tree requires at least one AudienceProfileSpec".to_string());
        }
        let maybe_cfg = load_project_config(project_root).ok();
        let project_did = maybe_cfg
            .as_ref()
            .map(|c| c.project_did.clone())
            .unwrap_or_else(|| dag.project_did.clone());
        let project_slug = maybe_cfg
            .as_ref()
            .map(|c| c.slug.clone())
            .unwrap_or_else(|| {
                dag.project_did
                    .rsplit(':')
                    .next()
                    .unwrap_or("story")
                    .to_string()
            });
        let project_title = maybe_cfg
            .as_ref()
            .map(|c| c.title.clone())
            .unwrap_or_else(|| format!("Webizen Synth Story ({project_slug})"));
        let fps = maybe_cfg.as_ref().map(|c| c.default_fps).unwrap_or(24);

        let mut slug_counts: BTreeMap<String, usize> = BTreeMap::new();
        for p in profiles {
            *slug_counts.entry(p.preset_slug.clone()).or_insert(0) += 1;
        }

        let variants_root = project_root.join("variants");
        fs::create_dir_all(&variants_root).map_err(|e| {
            format!(
                "create variants root `{}` failed: {e}",
                variants_root.display()
            )
        })?;

        let mut used_dir_names = BTreeSet::new();
        let mut variants = Vec::with_capacity(profiles.len());
        for profile in profiles {
            let count = slug_counts
                .get(&profile.preset_slug)
                .copied()
                .unwrap_or(1);
            let dir_name = if count == 1 {
                profile.preset_slug.clone()
            } else {
                format!("{}_{}", profile.preset_slug, profile.locale.dir_slug())
            };
            if !used_dir_names.insert(dir_name.clone()) {
                return Err(format!(
                    "duplicate variant directory name `{dir_name}` in compile_multi_audience_variant_tree"
                ));
            }
            let variant_dir = variants_root.join(&dir_name);
            let compiled = self.compile_single_variant(
                &project_did,
                &project_title,
                &project_slug,
                fps,
                dag,
                profile,
                &dir_name,
                &variant_dir,
            )?;
            variants.push(compiled);
        }

        let dag_json = serde_json::to_vec(dag).map_err(|e| e.to_string())?;
        let source_dag_blake3 = blake3::hash(&dag_json).to_hex().to_string();
        let all_shacl = variants.iter().all(|v| v.shacl_proportionality_admitted);
        let all_mandatory = variants.iter().all(|v| {
            v.analogy_mapping.preserves_mandatory_causal_edges
                && v.mandatory_causal_claim_ids
                    .iter()
                    .all(|m| v.retained_claim_ids.contains(m))
        });
        if !all_shacl || !all_mandatory {
            return Err("multi-audience variant tree failed SHACL or mandatory causal check".to_string());
        }

        let tree_manifest_path = variants_root.join("variant_tree_manifest.json");
        let summary_entries: Vec<Value> = variants
            .iter()
            .map(|v| {
                json!({
                    "variant_dir_name": v.variant_dir_name,
                    "variant_dir": v.variant_dir.to_string_lossy(),
                    "preset": audience_preset_canonical_name(v.profile.preset),
                    "locale_bcp47": v.profile.locale.bcp47_tag,
                    "script_direction": v.profile.locale.script_direction.as_str(),
                    "retained_claim_count": v.retained_claim_ids.len(),
                    "mandatory_causal_claim_ids": v.mandatory_causal_claim_ids,
                    "shacl_quant_permille": v.shacl_quant_permille,
                    "preserves_mandatory_causal_edges": v.analogy_mapping.preserves_mandatory_causal_edges,
                    "active_vec_shaders": v.visual_encoding_plan.active_vec_shaders,
                    "wcag_aaa_min_contrast_ratio": v.visual_encoding_plan.min_contrast_ratio,
                    "variant_q42_blake3": v.variant_q42_blake3,
                    "variant_q42_quins": v.variant_q42_quins,
                    "sanctuary_local_execution_only": v.sanctuary_local_execution_only,
                    "captions_ttml": v.files.captions_ttml.to_string_lossy(),
                    "captions_vtt": v.files.captions_vtt.to_string_lossy(),
                    "audio_description_json": v.files.audio_description_json.to_string_lossy(),
                    "sign_language_slot10d_json": v.files.sign_language_slot10d_json.to_string_lossy(),
                    "guardianship_binding_json": v.files.guardianship_binding_json.to_string_lossy(),
                })
            })
            .collect();

        let tree_manifest = json!({
            "schema": "synth.story-variant-tree-manifest/v1",
            "project_did": project_did,
            "source_dag_blake3": source_dag_blake3,
            "variant_count": variants.len(),
            "all_variants_shacl_admitted": all_shacl,
            "all_mandatory_causal_nodes_preserved": all_mandatory,
            "variants": summary_entries,
        });
        write_pretty_json(&tree_manifest_path, &tree_manifest)?;

        Ok(MultiAudienceVariantTreeReport {
            schema: "synth.story-variant-tree-manifest/v1".to_string(),
            project_did,
            source_dag_blake3,
            variant_count: variants.len(),
            all_variants_shacl_admitted: all_shacl,
            all_mandatory_causal_nodes_preserved: all_mandatory,
            tree_manifest_path,
            variants,
        })
    }
}

pub fn compile_multi_audience_variant_tree(
    project_root: &Path,
    dag: &CausalConceptDagDocument,
    profiles: &[AudienceProfileSpec],
) -> Result<MultiAudienceVariantTreeReport, String> {
    AudienceAdaptationEngine.compile_multi_audience_variant_tree(project_root, dag, profiles)
}

pub fn adapt_multi_audience_tree(args: &Value) -> Result<Value, String> {
    let dir_str = args
        .get("project_dir")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing `project_dir`".to_string())?;
    let root = Path::new(dir_str);
    let dag_raw = fs::read_to_string(root.join("sources/concept_dag.json"))
        .map_err(|e| format!("read sources/concept_dag.json failed (run ingest first): {e}"))?;
    let dag: CausalConceptDagDocument = serde_json::from_str(&dag_raw)
        .map_err(|e| format!("parse concept_dag.json failed: {e}"))?;

    let default_locale = args
        .get("locale")
        .and_then(Value::as_str)
        .unwrap_or("en-AU");

    let profiles: Vec<AudienceProfileSpec> = match args.get("profiles").and_then(Value::as_array) {
        Some(arr) if !arr.is_empty() => arr
            .iter()
            .map(|item| {
                if let Some(name) = item.as_str() {
                    let preset = parse_audience_preset_kind(name)?;
                    AudienceProfileSpec::from_preset(preset, default_locale)
                } else {
                    let preset_name = item
                        .get("preset")
                        .and_then(Value::as_str)
                        .ok_or_else(|| "profile entry missing `preset`".to_string())?;
                    let loc = item
                        .get("locale")
                        .and_then(Value::as_str)
                        .unwrap_or(default_locale);
                    let preset = parse_audience_preset_kind(preset_name)?;
                    let mut spec = AudienceProfileSpec::from_preset(preset, loc)?;
                    if let Some(wpm) = item.get("pacing_wpm").and_then(Value::as_u64) {
                        spec.pacing_wpm = wpm as u16;
                    }
                    if let Some(hz) = item.get("max_flash_hz").and_then(Value::as_f64) {
                        spec.max_flash_hz = hz;
                        spec.guardianship.max_flash_hz = hz;
                    }
                    Ok(spec)
                }
            })
            .collect::<Result<Vec<_>, String>>()?,
        _ => AudienceProfileSpec::canonical_presets(default_locale)?,
    };

    let report = compile_multi_audience_variant_tree(root, &dag, &profiles)?;
    serde_json::to_value(&report).map_err(|e| e.to_string())
}

fn write_pretty_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    fs::write(path, bytes).map_err(|e| format!("write `{}` failed: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_test_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "synth_audience_compiler_{tag}_{}_{nanos}",
            std::process::id()
        ))
    }

    fn parse_hex_rgb(hex: &str) -> [u8; 3] {
        let h = hex.trim_start_matches('#');
        assert_eq!(h.len(), 6, "expected 6-digit hex color, got `{hex}`");
        [
            u8::from_str_radix(&h[0..2], 16).unwrap(),
            u8::from_str_radix(&h[2..4], 16).unwrap(),
            u8::from_str_radix(&h[4..6], 16).unwrap(),
        ]
    }

    fn build_shared_riparian_dag(sanctuary_tainted: bool) -> CausalConceptDagDocument {
        CausalConceptDagDocument {
            schema: "synth.story-concept-dag/v2".to_string(),
            project_did: "did:q42:story:cotter-creek-0x55".to_string(),
            claims: vec![
                IngestedClaimRecord {
                    id: "Claim_001_CanopyRoot".to_string(),
                    statement: "Riparian eucalypts cool stream water via canopy PAR shading."
                        .to_string(),
                    track: "Empirical".to_string(),
                    spdx_license: "CC-BY-NC-ND-4.0".to_string(),
                    citation_uri: Some("https://dev.civics.au/evidence/riparian-01".to_string()),
                    mandatory_core_causal: true,
                    quantitative_claim: false,
                    sanctuary_tainted_local_only: false,
                    parent_ids: vec![],
                    byte_span: Some([0, 62]),
                    line_number: Some(1),
                    qudt_unit_iri: None,
                    branch: Some("A".to_string()),
                },
                IngestedClaimRecord {
                    id: "Claim_002_ThermalDelta".to_string(),
                    statement:
                        "Canopy shade reduces peak summer water temperature by 3.4 K along pools."
                            .to_string(),
                    track: "Empirical".to_string(),
                    spdx_license: "PC-PAYDOWN-1.0".to_string(),
                    citation_uri: Some("https://dev.civics.au/evidence/riparian-02".to_string()),
                    mandatory_core_causal: true,
                    quantitative_claim: true,
                    sanctuary_tainted_local_only: false,
                    parent_ids: vec!["Claim_001_CanopyRoot".to_string()],
                    byte_span: Some([63, 134]),
                    line_number: Some(2),
                    qudt_unit_iri: Some("http://qudt.org/vocab/unit/K".to_string()),
                    branch: Some("A".to_string()),
                },
                IngestedClaimRecord {
                    id: "Claim_003_FlowBudget".to_string(),
                    statement: "Cooler baseflow maintains 12.5 m3/s stream discharge into wetland recharge."
                        .to_string(),
                    track: "Empirical".to_string(),
                    spdx_license: "CC-BY-4.0".to_string(),
                    citation_uri: Some("https://dev.civics.au/evidence/riparian-03".to_string()),
                    mandatory_core_causal: false,
                    quantitative_claim: true,
                    sanctuary_tainted_local_only: false,
                    parent_ids: vec!["Claim_002_ThermalDelta".to_string()],
                    byte_span: Some([135, 206]),
                    line_number: Some(3),
                    qudt_unit_iri: Some("http://qudt.org/vocab/unit/M3-PER-SEC".to_string()),
                    branch: Some("A".to_string()),
                },
                IngestedClaimRecord {
                    id: "Claim_004_CatchmentArea".to_string(),
                    statement: "Riparian revegetation restores 42 hectares of shaded corridor in the upper catchment region."
                        .to_string(),
                    track: "Empirical".to_string(),
                    spdx_license: "CC-BY-4.0".to_string(),
                    citation_uri: Some("https://dev.civics.au/evidence/riparian-04".to_string()),
                    mandatory_core_causal: false,
                    quantitative_claim: true,
                    sanctuary_tainted_local_only: false,
                    parent_ids: vec!["Claim_001_CanopyRoot".to_string()],
                    byte_span: Some([207, 298]),
                    line_number: Some(4),
                    qudt_unit_iri: Some("http://qudt.org/vocab/unit/HA".to_string()),
                    branch: Some("B".to_string()),
                },
                IngestedClaimRecord {
                    id: "Claim_005_SeasonalTrend".to_string(),
                    statement: "Annual summer temperature trend drops 2.1 K across the five-year restoration timeline."
                        .to_string(),
                    track: "Empirical".to_string(),
                    spdx_license: "PC-PAYDOWN-1.0".to_string(),
                    citation_uri: Some("https://dev.civics.au/evidence/riparian-05".to_string()),
                    mandatory_core_causal: false,
                    quantitative_claim: true,
                    sanctuary_tainted_local_only: false,
                    parent_ids: vec!["Claim_002_ThermalDelta".to_string()],
                    byte_span: Some([299, 392]),
                    line_number: Some(5),
                    qudt_unit_iri: Some("http://qudt.org/vocab/unit/K".to_string()),
                    branch: Some("B".to_string()),
                },
                IngestedClaimRecord {
                    id: "Claim_006_BankSedges".to_string(),
                    statement: "Rooted sedges stabilize sandy creek banks against storm scour."
                        .to_string(),
                    track: "Empirical".to_string(),
                    spdx_license: "CC-BY-4.0".to_string(),
                    citation_uri: Some("https://dev.civics.au/evidence/riparian-06".to_string()),
                    mandatory_core_causal: false,
                    quantitative_claim: false,
                    sanctuary_tainted_local_only: false,
                    parent_ids: vec!["Claim_001_CanopyRoot".to_string()],
                    byte_span: None,
                    line_number: Some(6),
                    qudt_unit_iri: None,
                    branch: None,
                },
                IngestedClaimRecord {
                    id: "Claim_007_FishRefuge".to_string(),
                    statement: "Shaded river pools shelter native fish during warm afternoons."
                        .to_string(),
                    track: "Allegorical".to_string(),
                    spdx_license: "CC-BY-NC-ND-4.0".to_string(),
                    citation_uri: None,
                    mandatory_core_causal: false,
                    quantitative_claim: false,
                    sanctuary_tainted_local_only: false,
                    parent_ids: vec!["Claim_001_CanopyRoot".to_string()],
                    byte_span: None,
                    line_number: Some(7),
                    qudt_unit_iri: None,
                    branch: None,
                },
                IngestedClaimRecord {
                    id: "Claim_008_CustodialStewardship".to_string(),
                    statement: "Seasonal Country stewardship watches creek pools before summer heat."
                        .to_string(),
                    track: "CulturalTradition".to_string(),
                    spdx_license: "CC-BY-NC-ND-4.0".to_string(),
                    citation_uri: Some("urn:qualia:tkbc:cotter-season-01".to_string()),
                    mandatory_core_causal: false,
                    quantitative_claim: false,
                    sanctuary_tainted_local_only: sanctuary_tainted,
                    parent_ids: vec!["Claim_001_CanopyRoot".to_string()],
                    byte_span: None,
                    line_number: Some(8),
                    qudt_unit_iri: None,
                    branch: None,
                },
                IngestedClaimRecord {
                    id: "Claim_009_CommunityCare".to_string(),
                    statement: "Neighbors plant young gum trees together along dry gravel bends."
                        .to_string(),
                    track: "Allegorical".to_string(),
                    spdx_license: "CC-BY-4.0".to_string(),
                    citation_uri: None,
                    mandatory_core_causal: false,
                    quantitative_claim: false,
                    sanctuary_tainted_local_only: false,
                    parent_ids: vec!["Claim_001_CanopyRoot".to_string()],
                    byte_span: None,
                    line_number: Some(9),
                    qudt_unit_iri: None,
                    branch: None,
                },
                IngestedClaimRecord {
                    id: "Claim_010_SoilMoisture".to_string(),
                    statement: "Leaf litter slows evaporation and keeps streamside moss damp."
                        .to_string(),
                    track: "Empirical".to_string(),
                    spdx_license: "CC-BY-4.0".to_string(),
                    citation_uri: Some("https://dev.civics.au/evidence/riparian-07".to_string()),
                    mandatory_core_causal: false,
                    quantitative_claim: false,
                    sanctuary_tainted_local_only: false,
                    parent_ids: vec!["Claim_001_CanopyRoot".to_string()],
                    byte_span: None,
                    line_number: Some(10),
                    qudt_unit_iri: None,
                    branch: None,
                },
            ],
            rejected_uncertain_residuals: vec![],
        }
    }

    #[test]
    fn compile_multi_audience_variant_tree_produces_three_verified_variants() {
        let tmp = unique_test_dir("three_variants");
        let dag = build_shared_riparian_dag(false);
        let profiles = vec![
            AudienceProfileSpec::from_preset(AudiencePresetKind::EarlyChildhood, "en-AU")
                .expect("EarlyChildhood profile"),
            AudienceProfileSpec::from_preset(AudiencePresetKind::CitizenExplainer, "en-AU")
                .expect("CitizenExplainer profile"),
            AudienceProfileSpec::from_preset(AudiencePresetKind::PractitionerTechnician, "en-AU")
                .expect("PractitionerTechnician profile"),
        ];

        let report = compile_multi_audience_variant_tree(&tmp, &dag, &profiles)
            .expect("multi-audience variant tree compilation succeeds");

        assert_eq!(report.variant_count, 3);
        assert!(report.all_variants_shacl_admitted);
        assert!(report.all_mandatory_causal_nodes_preserved);
        assert!(report.tree_manifest_path.is_file());

        for variant in &report.variants {
            assert!(variant.variant_dir.is_dir());
            assert!(variant.shacl_proportionality_admitted);
            assert!(variant.analogy_mapping.preserves_mandatory_causal_edges);
            assert!(
                variant.analogy_mapping.max_measured_fidelity_loss
                    <= variant.analogy_mapping.fidelity_loss_bound
            );
            assert!(variant
                .retained_claim_ids
                .contains(&"Claim_001_CanopyRoot".to_string()));
            assert!(variant
                .retained_claim_ids
                .contains(&"Claim_002_ThermalDelta".to_string()));
            assert!(variant.guardianship_binding.max_flash_hz < 3.0);
            assert_eq!(variant.guardianship_binding.duty_of_care_shader, "OUT-05");

            // Verify binary .q42 volume on disk
            let q42_bytes = fs::read(&variant.files.variant_concept_dag_q42).unwrap();
            let q42_receipt =
                verify_story_q42_volume(&q42_bytes, None).expect("valid variant .q42");
            assert!(q42_receipt.is_unified_volume);
            assert_eq!(q42_receipt.quin_count, variant.variant_q42_quins);

            // Verify W3C TTML 2 XML
            let ttml = fs::read_to_string(&variant.files.captions_ttml).unwrap();
            assert!(ttml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
            assert!(ttml.contains("xmlns=\"http://www.w3.org/ns/ttml\""));
            assert!(ttml.contains("xml:lang=\"en-AU\""));
            assert!(ttml.contains("<styling>"));
            assert!(ttml.contains("<layout>"));
            assert!(ttml.contains("<p xml:id=\"cue_001\""));
            assert!(ttml.contains("</tt>"));

            // Verify WebVTT cues
            let vtt = fs::read_to_string(&variant.files.captions_vtt).unwrap();
            assert!(vtt.starts_with("WEBVTT"));
            assert!(vtt.contains("Language: en-AU"));
            assert!(vtt.contains("STYLE"));
            assert!(vtt.contains(" --> "));

            // Verify Ducked Audio Description & SignLanguageAvatarSlot10d
            assert!(
                variant
                    .accessibility_bundle
                    .audio_description
                    .all_gaps_non_overlapping
            );
            assert!(
                !variant
                    .accessibility_bundle
                    .audio_description
                    .cues
                    .is_empty()
            );
            assert!(variant.files.audio_description_json.is_file());
            assert!(variant.files.sign_language_slot10d_json.is_file());
            assert!(
                variant
                    .accessibility_bundle
                    .sign_language_slot_10d
                    .mrp1_facs_52_enabled
            );
            assert_eq!(
                variant
                    .accessibility_bundle
                    .sign_language_slot_10d
                    .sign_language_bcp47,
                "asf-AU"
            );

            // Verify Oklch WCAG-AAA (>= 7.0:1) independently from serialized hex values
            let cap_pair = &variant.accessibility_bundle.caption_contrast_pair;
            let cap_cr = wcag_contrast_ratio_srgb_u8(
                parse_hex_rgb(&cap_pair.foreground_srgb_hex),
                parse_hex_rgb(&cap_pair.background_srgb_hex),
            );
            assert!(cap_cr >= 7.0, "caption contrast {cap_cr} < 7.0");

            assert!(variant.visual_encoding_plan.all_contrast_pairs_wcag_aaa);
            assert!(!variant.visual_encoding_plan.directives.is_empty());
            for dir in &variant.visual_encoding_plan.directives {
                let fg_cr = wcag_contrast_ratio_srgb_u8(
                    parse_hex_rgb(&dir.oklch_contrast_pair.foreground_srgb_hex),
                    parse_hex_rgb(&dir.oklch_contrast_pair.background_srgb_hex),
                );
                let ac_cr = wcag_contrast_ratio_srgb_u8(
                    parse_hex_rgb(&dir.oklch_contrast_pair.accent_srgb_hex),
                    parse_hex_rgb(&dir.oklch_contrast_pair.background_srgb_hex),
                );
                assert!(fg_cr >= 7.0, "directive fg contrast {fg_cr} < 7.0");
                assert!(ac_cr >= 7.0, "directive accent contrast {ac_cr} < 7.0");
            }

            // Enforce prohibited vocabulary absence across artifacts
            let forbidden = concat!("sov", "ereign");
            assert!(!ttml.to_ascii_lowercase().contains(forbidden));
            assert!(!vtt.to_ascii_lowercase().contains(forbidden));
        }

        // Verify distinct rhetorical adaptation and VEC-* coverage across tiers
        let ec = &report.variants[0];
        let ce = &report.variants[1];
        let pt = &report.variants[2];
        assert_eq!(ec.variant_dir_name, "early_childhood");
        assert_eq!(ce.variant_dir_name, "citizen_explainer");
        assert_eq!(pt.variant_dir_name, "practitioner_technician");
        assert!(ec.shacl_quant_permille <= 180);
        assert!((100..=480).contains(&ce.shacl_quant_permille));
        assert!((450..=950).contains(&pt.shacl_quant_permille));

        assert_ne!(
            ec.analogy_mapping.entries[0].adapted_statement,
            pt.analogy_mapping.entries[0].adapted_statement
        );
        assert!(ec.analogy_mapping.entries[0]
            .adapted_statement
            .contains("riverside gum trees"));
        assert!(pt.analogy_mapping.entries[1]
            .adapted_statement
            .contains("QUDT: http://qudt.org/vocab/unit/K"));

        // Citizen & Practitioner include all 4 VEC-* chart directives
        for expected_vec in [
            VEC_SHADER_BAR_COMPARISON,
            VEC_SHADER_SANKEY_FLOW,
            VEC_SHADER_CHOROPLETH_MAP,
            VEC_SHADER_SPARKLINE_TIMELINE,
        ] {
            assert!(
                pt.visual_encoding_plan
                    .active_vec_shaders
                    .contains(&expected_vec.to_string()),
                "missing {expected_vec} in PractitionerTechnician VEC plan"
            );
            assert!(
                ce.visual_encoding_plan
                    .active_vec_shaders
                    .contains(&expected_vec.to_string()),
                "missing {expected_vec} in CitizenExplainer VEC plan"
            );
        }

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn all_five_presets_and_multilingual_rtl_indigenous_locales_compile_cleanly() {
        let tmp = unique_test_dir("five_presets_locales");
        let dag = build_shared_riparian_dag(true);

        let profiles = vec![
            AudienceProfileSpec::from_preset(AudiencePresetKind::EarlyChildhood, "aus-Indigenous")
                .unwrap(),
            AudienceProfileSpec::from_preset(AudiencePresetKind::CitizenExplainer, "ar").unwrap(),
            AudienceProfileSpec::from_preset(AudiencePresetKind::PractitionerTechnician, "ja")
                .unwrap(),
            AudienceProfileSpec::from_preset(AudiencePresetKind::ExecutiveBrief, "es-ES").unwrap(),
            AudienceProfileSpec::from_preset(AudiencePresetKind::TraumaSafe, "en-AU").unwrap(),
        ];

        let report = compile_multi_audience_variant_tree(&tmp, &dag, &profiles)
            .expect("all 5 canonical presets with RTL/ja/es/aus-Indigenous compile");
        assert_eq!(report.variant_count, 5);

        let indigenous = &report.variants[0];
        assert!(indigenous.profile.locale.indigenous_tk_bc_protocol);
        assert!(indigenous.guardianship_binding.tk_bc_custodial_gate_active);
        assert!(indigenous.sanctuary_local_execution_only);
        let ind_q42 = fs::read(&indigenous.files.variant_concept_dag_q42).unwrap();
        assert!(verify_story_q42_volume(&ind_q42, None).unwrap().sanctuary_flagged);

        let rtl = &report.variants[1];
        assert!(rtl.profile.locale.is_rtl);
        assert_eq!(rtl.profile.locale.script_direction, ScriptDirection::Rtl);
        assert_eq!(
            rtl.accessibility_bundle.sign_language_slot_10d.slot_anchor,
            "BottomLeft"
        );
        assert!(rtl
            .accessibility_bundle
            .captions_ttml_xml
            .contains("tts:direction=\"rtl\""));
        assert!(rtl
            .accessibility_bundle
            .captions_webvtt
            .contains("direction: rtl;"));

        let trauma = &report.variants[4];
        assert!(trauma.guardianship_binding.trauma_safe_visual_abstraction);
        assert!(trauma.guardianship_binding.max_flash_hz <= 1.5);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn fail_closed_gates_reject_strobe_copyleft_and_impossible_shacl_ratios() {
        let tmp = unique_test_dir("fail_closed");
        let mut bad_profile =
            AudienceProfileSpec::from_preset(AudiencePresetKind::CitizenExplainer, "en-AU").unwrap();
        bad_profile.max_flash_hz = 3.2;
        bad_profile.guardianship.max_flash_hz = 3.2;
        let dag = build_shared_riparian_dag(false);
        assert!(
            compile_multi_audience_variant_tree(&tmp, &dag, &[bad_profile]).is_err(),
            "Harding >= 3.0 Hz flash rate must fail closed"
        );

        let mut copyleft_dag = dag.clone();
        copyleft_dag.claims[0].spdx_license = "GPL-3.0-only".to_string();
        let ok_profile =
            AudienceProfileSpec::from_preset(AudiencePresetKind::CitizenExplainer, "en-AU").unwrap();
        assert!(
            compile_multi_audience_variant_tree(&tmp, &copyleft_dag, &[ok_profile.clone()]).is_err(),
            "copyleft license contamination must fail closed"
        );

        // 100% mandatory quantitative DAG cannot satisfy EarlyChildhood max_q_pm = 180 without dropping mandatory nodes
        let quant_only_dag = CausalConceptDagDocument {
            schema: "synth.story-concept-dag/v2".to_string(),
            project_did: "did:q42:story:quant-only".to_string(),
            claims: vec![IngestedClaimRecord {
                id: "Quant_Only_Mandatory".to_string(),
                statement: "Peak voltage drops 48 V under load.".to_string(),
                track: "Empirical".to_string(),
                spdx_license: "CC-BY-NC-ND-4.0".to_string(),
                citation_uri: Some("https://dev.civics.au/evidence/v-01".to_string()),
                mandatory_core_causal: true,
                quantitative_claim: true,
                sanctuary_tainted_local_only: false,
                parent_ids: vec![],
                byte_span: None,
                line_number: Some(1),
                qudt_unit_iri: Some("http://qudt.org/vocab/unit/V".to_string()),
                branch: None,
            }],
            rejected_uncertain_residuals: vec![],
        };
        let ec_profile =
            AudienceProfileSpec::from_preset(AudiencePresetKind::EarlyChildhood, "en-AU").unwrap();
        assert!(
            compile_multi_audience_variant_tree(&tmp, &quant_only_dag, &[ec_profile]).is_err(),
            "100% mandatory quantitative DAG must fail EarlyChildhood SHACL ratio check fail-closed"
        );

        let mut uncited_empirical_dag = dag.clone();
        uncited_empirical_dag.claims[0].citation_uri = None;
        assert!(
            compile_multi_audience_variant_tree(
                &tmp,
                &uncited_empirical_dag,
                &[ok_profile.clone()]
            )
            .is_err(),
            "Empirical claim without primary citation must fail closed"
        );

        let mut cyclic_dag = dag;
        cyclic_dag.claims[0].parent_ids = vec!["Claim_002_ThermalDelta".to_string()];
        assert!(
            compile_multi_audience_variant_tree(&tmp, &cyclic_dag, &[ok_profile]).is_err(),
            "Cyclic Concept DAG must fail closed"
        );

        assert!(
            solve_oklch_wcag_aaa_pair("impossible_midgray", 210.0, 0.02, 0.55, 0.0, 0.0, 140.0, 0.1, true)
                .is_err(),
            "Mid-gray background mathematically incapable of 7.0:1 must fail closed"
        );

        let _ = fs::remove_dir_all(&tmp);
    }
}
