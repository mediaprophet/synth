// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::story_bible::AudiencePresetKind;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::profile::{
    audience_preset_canonical_name, LocaleMetadata, HARDING_FLASH_LIMIT_HZ,
};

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
