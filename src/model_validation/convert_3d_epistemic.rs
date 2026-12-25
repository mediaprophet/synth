// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde_json::Value;

#[derive(Debug, Clone, Copy)]
pub(super) struct EmfEpistemicProfile {
    pub(super) canonical_class: &'static str,
    pub(super) schema_134_class: &'static str,
    pub(super) emf_source_class: &'static str,
    pub(super) band_validity_mask: u32,
    pub(super) band_validity_mask_hex: &'static str,
    pub(super) fail_closed_non_visible: bool,
}

pub(super) fn parse_emf_epistemic_profile(raw: Option<&str>) -> Result<EmfEpistemicProfile, String> {
    match raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("VIS_ONLY")
    {
        "VIS_ONLY" | "UpliftedRgbPrior" | "InferredMetamericVisibleOnly" => Ok(EmfEpistemicProfile {
            canonical_class: "VIS_ONLY",
            schema_134_class: "ModelEstimate",
            emf_source_class: "UpliftedRgbPrior",
            band_validity_mask: 0x0001,
            band_validity_mask_hex: "0x0001",
            fail_closed_non_visible: true,
        }),
        "BIOPHYSICAL_PROSPECT"
        | "ConstitutiveBiophysicalModel"
        | "MODEL_ESTIMATE"
        | "ModelEstimate" => Ok(EmfEpistemicProfile {
            canonical_class: "BIOPHYSICAL_PROSPECT",
            schema_134_class: "ModelEstimate",
            emf_source_class: "ConstitutiveBiophysicalModel",
            band_validity_mask: 0x001F,
            band_validity_mask_hex: "0x001F",
            fail_closed_non_visible: false,
        }),
        "CalibratedMeasurement" | "EMPIRICAL" | "Empirical" => Ok(EmfEpistemicProfile {
            canonical_class: "CalibratedMeasurement",
            schema_134_class: "Empirical",
            emf_source_class: "CalibratedMeasurement",
            band_validity_mask: 0x001F,
            band_validity_mask_hex: "0x001F",
            fail_closed_non_visible: false,
        }),
        "HYPOTHESIS" | "Hypothesis" => Ok(EmfEpistemicProfile {
            canonical_class: "HYPOTHESIS",
            schema_134_class: "Hypothesis",
            emf_source_class: "UpliftedRgbPrior",
            band_validity_mask: 0x0001,
            band_validity_mask_hex: "0x0001",
            fail_closed_non_visible: true,
        }),
        "COUNTERFACTUAL" | "Counterfactual" => Ok(EmfEpistemicProfile {
            canonical_class: "COUNTERFACTUAL",
            schema_134_class: "Counterfactual",
            emf_source_class: "UpliftedRgbPrior",
            band_validity_mask: 0x0001,
            band_validity_mask_hex: "0x0001",
            fail_closed_non_visible: true,
        }),
        "FICTIONAL" | "Fictional" => Ok(EmfEpistemicProfile {
            canonical_class: "FICTIONAL",
            schema_134_class: "Fictional",
            emf_source_class: "UpliftedRgbPrior",
            band_validity_mask: 0x0001,
            band_validity_mask_hex: "0x0001",
            fail_closed_non_visible: true,
        }),
        other => Err(format!(
            "Unsupported epistemic_class '{other}'; expected VIS_ONLY, BIOPHYSICAL_PROSPECT, CalibratedMeasurement, EMPIRICAL, MODEL_ESTIMATE, HYPOTHESIS, COUNTERFACTUAL, or FICTIONAL"
        )),
    }
}

pub(super) fn validate_emf_standpoint_for_epistemic(
    raw: Option<&str>,
    epistemic: &EmfEpistemicProfile,
) -> Result<&'static str, String> {
    let req = raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("HumanPhotopicD65");
    let (canonical, requires_non_visible) = match req {
        "HumanPhotopicD65" | "HumanPhotopic" | "Photopic" => ("HumanPhotopicD65", false),
        "HumanScotopic" | "Scotopic" => ("HumanScotopic", false),
        "PollinatorUvTrichromat" | "PollinatorUv" => ("PollinatorUvTrichromat", true),
        "FalseColorNdvi" | "Ndvi" => ("FalseColorNdvi", true),
        "SwirMoisture1600Nm" | "SwirMoisture" => ("SwirMoisture1600Nm", true),
        "ThermalLwIr8To14Um" | "ThermalLwir" => ("ThermalLwIr8To14Um", true),
        "StokesDoLP" | "StokesPolarization" => ("StokesDoLP", true),
        other => {
            return Err(format!(
                "Unsupported emf_standpoint '{other}'; expected HumanPhotopicD65, HumanScotopic, PollinatorUvTrichromat, FalseColorNdvi, SwirMoisture1600Nm, ThermalLwIr8To14Um, or StokesDoLP"
            ));
        }
    };
    if epistemic.fail_closed_non_visible && requires_non_visible {
        return Err(format!(
            "Fail-closed epistemic gate ({}) rejected non-visible emf_standpoint '{canonical}' (band_validity_mask={})",
            epistemic.canonical_class, epistemic.band_validity_mask_hex
        ));
    }
    Ok(canonical)
}

pub(super) fn resolve_convert_quality_profile(
    explicit: Option<&str>,
    harness_fallback: Option<&str>,
) -> Result<String, String> {
    let raw = explicit
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| harness_fallback.map(str::trim).filter(|s| !s.is_empty()))
        .unwrap_or("production16");
    let _ = crate::production::ProductionLimits::for_quality_profile(raw)?;
    Ok(if raw.eq_ignore_ascii_case("exhibit") {
        "exhibit".to_owned()
    } else {
        raw.to_owned()
    })
}

/// Optional overrides when converting a 3D asset from an automated remote/local pipeline
/// (such as `synth_colab` running `microsoft/TRELLIS.2-4B` on Google Colab Ultra).
#[derive(Debug, Clone, Default)]
pub struct Convert3dProvenanceOverrides {
    pub human_actor: Option<crate::changelog_licensing::HumanActorRecord>,
    pub software_agent: Option<crate::changelog_licensing::SoftwareAgentRecord>,
    pub harness: Option<crate::changelog_licensing::HarnessEnvironmentRecord>,
    pub economics: Option<crate::changelog_licensing::RevisionEconomicsTelemetry>,
    pub epistemic_horizon_q42_sha256: Option<String>,
    pub ovoxel_sidecar_json: Option<Value>,
    pub summary_override: Option<String>,
}
