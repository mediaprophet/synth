// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::story_bible::AudiencePresetKind;
use serde::{Deserialize, Serialize};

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

pub(super) mod audience_preset_serde {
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

impl VisualAbstractionEnvelope {
    pub(super) const fn label_for_ad(self) -> &'static str {
        match self {
            Self::PhotorealCinema => "photorealistic 3D camera stage",
            Self::Stylized3dAnimation => "stylized 3D animated scene",
            Self::Editorial2dMotionGraphics => "editorial 2D motion-graphics plate",
            Self::TechnicalCutawayCad => "technical CAD cutaway diagram",
            Self::SymbolicOrigamiSilhouette => "calm symbolic silhouette abstraction",
        }
    }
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
