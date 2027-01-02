// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Epistemic observer-standpoint firewall (`VIS_ONLY` fail-closed) and
//! multi-illuminant spectral EMF radiance sweep evaluator (Doc 18 §3).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::types::{div_round_bankers_u128, ActorKind, GamError, SlashViolationClass, BPS_ONE};

/// Minimum distinct illuminant SPDs required for multi-illuminant sweep & `P8`.
pub const MIN_ILLUMINANT_SWEEP_COUNT: u64 = 3;

/// Threshold reflectance (`bps`) below which narrow-band `589 nm` surfaces must darken.
pub const LOW_REFLECTANCE_589NM_BPS: u64 = 500;

/// Maximum blue-channel exitance (`bps`) allowed when incident blue or `R(589 nm)` is low.
pub const MAX_LOW_REFLECTANCE_BLUE_EXITANCE_BPS: u64 = 500;

/// Maximum retained luminance fraction (`bps`) under `589 nm` sodium when `R(589 nm) <= 500 bps`.
pub const MAX_SODIUM_LUMA_RETENTION_BPS: u64 = 5_000;

/// Slack (`bps` of incident band radiance) for non-emissive per-band exitance rounding.
pub const MAX_BAND_EXITANCE_EXCESS_BPS: u64 = 500;

/// Maximum incident blue share (`bps` of total incident) still treated as negligible blue light.
pub const NEGLIGIBLE_BLUE_INCIDENT_SHARE_BPS: u64 = 500;

/// Minimum luminance spread (`bps`) required across spectrally distinct SPDs.
pub const MIN_ILLUMINANT_LUMA_SPREAD_BPS: u64 = 100;

/// EMF Schema 134 epistemic band classification governing standpoint gating.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EmfEpistemicClass {
    #[default]
    #[serde(alias = "VIS_ONLY")]
    VisOnly,
    #[serde(alias = "BIOPHYSICAL_PROSPECT")]
    BiophysicalProspect,
    CalibratedMeasurement,
    #[serde(alias = "EMPIRICAL")]
    Empirical,
    #[serde(alias = "MODEL_ESTIMATE")]
    ModelEstimate,
    #[serde(alias = "HYPOTHESIS")]
    Hypothesis,
    #[serde(alias = "COUNTERFACTUAL")]
    Counterfactual,
    #[serde(alias = "FICTIONAL")]
    Fictional,
}

/// Spectral observer standpoint projected from `.emf` (`Q42EMF64`) radiance fields.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ObserverStandpoint {
    #[default]
    HumanPhotopicD65,
    HumanScotopic,
    AvianTetrachromat,
    #[serde(alias = "UV")]
    UltravioletSensor,
    #[serde(alias = "ThermalLWIR")]
    LwirThermal,
    #[serde(alias = "Radar")]
    RadioInterferometry,
    #[serde(alias = "NearIR")]
    SpaceborneMultispectral,
}

impl ObserverStandpoint {
    /// Returns `true` strictly for human visible-spectrum observer standpoints.
    pub fn is_human_visible(self) -> bool {
        matches!(self, Self::HumanPhotopicD65 | Self::HumanScotopic)
    }
}

/// Fail-closed firewall rejecting any non-visible standpoint under `VIS_ONLY`.
pub fn check_standpoint_allowed(
    epistemic: EmfEpistemicClass,
    standpoint: ObserverStandpoint,
) -> Result<(), GamError> {
    if epistemic == EmfEpistemicClass::VisOnly && !standpoint.is_human_visible() {
        return Err(GamError::Invariant(format!(
            "VIS_ONLY_NON_VISIBLE_STANDPOINT_REJECTED: standpoint {standpoint:?} requires a non-VIS_ONLY epistemic class"
        )));
    }
    Ok(())
}

/// Actor-aware standpoint gate verdict (`NaturalPerson` receives hints, never slashes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandpointGateVerdict {
    pub epistemic_class: EmfEpistemicClass,
    pub requested_standpoint: ObserverStandpoint,
    pub passed: bool,
    pub fail_closed_rejected: bool,
    pub error_code: Option<String>,
    pub violations: Vec<SlashViolationClass>,
    pub coaching_hints: Vec<String>,
}

/// Evaluate standpoint access with strict `VIS_ONLY` fail-closed enforcement.
pub fn audit_standpoint_gate(
    actor: ActorKind,
    epistemic: EmfEpistemicClass,
    standpoint: ObserverStandpoint,
) -> StandpointGateVerdict {
    match check_standpoint_allowed(epistemic, standpoint) {
        Ok(()) => StandpointGateVerdict {
            epistemic_class: epistemic,
            requested_standpoint: standpoint,
            passed: true,
            fail_closed_rejected: false,
            error_code: None,
            violations: Vec::new(),
            coaching_hints: Vec::new(),
        },
        Err(_) => StandpointGateVerdict {
            epistemic_class: epistemic,
            requested_standpoint: standpoint,
            passed: false,
            fail_closed_rejected: true,
            error_code: Some("VIS_ONLY_NON_VISIBLE_STANDPOINT_REJECTED".into()),
            violations: if actor.is_slashable() {
                vec![SlashViolationClass::ShaderBypass]
            } else {
                Vec::new()
            },
            coaching_hints: vec![format!(
                "Standpoint {standpoint:?} falls outside visible light; declare an explicit non-VIS_ONLY epistemic class (e.g. CalibratedMeasurement or BiophysicalProspect)."
            )],
        },
    }
}

/// Canonical physical illuminant spectral power distributions (`Doc 18 §3.2`).
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum IlluminantSpdKind {
    SolarAM0_5778K,
    DaylightD65,
    #[serde(alias = "Tungsten_2700K")]
    Tungsten2700K,
    #[serde(alias = "NarrowBandSodium_589nm")]
    NarrowBandSodium589nm,
    #[serde(alias = "WhiteLED_4000K", alias = "LED_Cabin_4000K")]
    WhiteLed4000K,
    #[serde(alias = "MStar_3100K")]
    MStar3100K,
    #[serde(alias = "AStar_9500K")]
    AStar9500K,
}

impl IlluminantSpdKind {
    /// Returns `true` for broadband white/daylight reference illuminants.
    pub fn is_broadband_reference(self) -> bool {
        matches!(self, Self::SolarAM0_5778K | Self::DaylightD65 | Self::WhiteLed4000K)
    }
}

/// Exact integer spectral measurement for one wavelength band under one illuminant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BandRadianceSample {
    pub wavelength_nm: u32,
    pub incident_radiance_bps: u64,
    pub surface_reflectance_bps: u64,
    pub reflected_radiance_bps: u64,
}

/// Multi-band surface radiance response recorded under one illuminant SPD.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IlluminantSample {
    pub illuminant: IlluminantSpdKind,
    pub bands: Vec<BandRadianceSample>,
    pub measured_luminance_bps: u64,
    pub measured_blue_channel_bps: u64,
}

/// Exact integer verdict emitted by [`evaluate_illuminant_sweep`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IlluminantSweepVerdict {
    pub distinct_illuminant_count: u64,
    pub sample_count: u64,
    pub declared_emissive: bool,
    pub mueller_passivity_passed: bool,
    pub illuminant_chromatic_response_passed: bool,
    pub peak_reflectance_ratio_bps: u64,
    pub energy_creation_band_count: u64,
    pub failed_reasons: Vec<String>,
}

fn band_ratio_bps(band: &BandRadianceSample) -> u64 {
    if band.incident_radiance_bps == 0 {
        return if band.reflected_radiance_bps == 0 { 0 } else { u64::MAX };
    }
    let raw = div_round_bankers_u128(
        (band.reflected_radiance_bps as u128).saturating_mul(BPS_ONE as u128),
        band.incident_radiance_bps as u128,
    );
    u64::try_from(raw).unwrap_or(u64::MAX)
}

fn has_589_band(bands: &[BandRadianceSample]) -> bool {
    bands.iter().any(|b| (580..=600).contains(&b.wavelength_nm))
}

fn has_low_589_reflectance(bands: &[BandRadianceSample]) -> bool {
    bands.iter().any(|b| {
        (580..=600).contains(&b.wavelength_nm)
            && b.surface_reflectance_bps <= LOW_REFLECTANCE_589NM_BPS
    })
}

fn band_emits_excess(band: &BandRadianceSample) -> bool {
    band.surface_reflectance_bps > BPS_ONE
        || band.reflected_radiance_bps > band.incident_radiance_bps
}

fn check_band_exitance(
    sample_spd: IlluminantSpdKind,
    band: &BandRadianceSample,
    chromatic_pass: &mut bool,
    failed_reasons: &mut Vec<String>,
) {
    let expected = div_round_bankers_u128(
        (band.incident_radiance_bps as u128).saturating_mul(band.surface_reflectance_bps as u128),
        BPS_ONE as u128,
    );
    let tol = if band.surface_reflectance_bps == 0 {
        0
    } else {
        div_round_bankers_u128(
            expected.saturating_mul(MAX_BAND_EXITANCE_EXCESS_BPS as u128),
            BPS_ONE as u128,
        )
        .max(1)
    };
    if (band.reflected_radiance_bps as u128) > expected.saturating_add(tol) {
        *chromatic_pass = false;
        failed_reasons.push(format!(
            "band_exitance_exceeds_reflectance:{sample_spd:?}:{}nm",
            band.wavelength_nm
        ));
    }
}

/// Evaluate Mueller passivity and chromatic response across a multi-illuminant sweep.
///
/// Always enforces non-empty sweeps, non-empty distinct wavelength bands, `>= 3`
/// distinct SPDs, `589 nm` band coverage for `NarrowBandSodium589nm`, and non-zero
/// luminance. Non-emissive sweeps (and emissive sweeps lacking declared excess)
/// additionally enforce `BPS_ONE` passive bounds, Mueller passivity, band exitance
/// vs. `R(lambda)`, sodium darkening, blue-channel limits, and luminance spread.
pub fn evaluate_illuminant_sweep(
    samples: &[IlluminantSample],
    declared_emissive: bool,
) -> IlluminantSweepVerdict {
    let mut distinct_spds = BTreeSet::new();
    let mut mueller_pass = !samples.is_empty();
    let mut chromatic_pass = !samples.is_empty();
    let mut peak_ratio_bps: u64 = 0;
    let mut energy_creation_band_count: u64 = 0;
    let mut failed_reasons = Vec::new();
    let mut broadband_max_luma: u64 = 0;
    let mut incident_sigs = BTreeSet::new();
    let mut responses = BTreeSet::new();
    let mut min_lum: u64 = u64::MAX;
    let mut max_lum: u64 = 0;
    let mut any_emissive_excess = false;

    if samples.is_empty() {
        failed_reasons.push("empty_illuminant_sweep".into());
    }

    for sample in samples {
        distinct_spds.insert(sample.illuminant);
        responses.insert((sample.measured_luminance_bps, sample.measured_blue_channel_bps));
        min_lum = min_lum.min(sample.measured_luminance_bps);
        max_lum = max_lum.max(sample.measured_luminance_bps);
        if sample.illuminant.is_broadband_reference() {
            broadband_max_luma = broadband_max_luma.max(sample.measured_luminance_bps);
        }
        if sample.bands.is_empty() {
            mueller_pass = false;
            chromatic_pass = false;
            failed_reasons.push(format!("empty_spectral_bands:{:?}", sample.illuminant));
            continue;
        }

        let mut seen_wl = BTreeSet::new();
        let mut dup_wl = BTreeSet::new();
        for band in &sample.bands {
            if !seen_wl.insert(band.wavelength_nm) {
                dup_wl.insert(band.wavelength_nm);
            }
        }
        for wl in dup_wl {
            mueller_pass = false;
            chromatic_pass = false;
            failed_reasons.push(format!("duplicate_wavelength_band:{:?}:{}nm", sample.illuminant, wl));
        }

        let mut sig: Vec<(u32, u64)> =
            sample.bands.iter().map(|b| (b.wavelength_nm, b.incident_radiance_bps)).collect();
        sig.sort_unstable();
        incident_sigs.insert(sig);

        let low_589 = has_low_589_reflectance(&sample.bands);
        if sample.illuminant == IlluminantSpdKind::NarrowBandSodium589nm
            && !has_589_band(&sample.bands)
        {
            chromatic_pass = false;
            failed_reasons.push("sodium_589nm_band_missing".into());
        }
        if !declared_emissive && sample.measured_luminance_bps > BPS_ONE {
            mueller_pass = false;
            chromatic_pass = false;
            failed_reasons.push(format!("measured_luminance_exceeds_passive_bound:{:?}", sample.illuminant));
        }
        if !declared_emissive && sample.measured_blue_channel_bps > BPS_ONE {
            mueller_pass = false;
            chromatic_pass = false;
            failed_reasons.push(format!("measured_blue_exceeds_passive_bound:{:?}", sample.illuminant));
        }

        let mut total_incident: u128 = 0;
        let mut blue_incident: u128 = 0;
        let mut blue_band_emits = false;
        for band in &sample.bands {
            total_incident = total_incident.saturating_add(band.incident_radiance_bps as u128);
            let emits = band_emits_excess(band);
            any_emissive_excess |= emits;
            if (400..=495).contains(&band.wavelength_nm) {
                blue_incident = blue_incident.saturating_add(band.incident_radiance_bps as u128);
                blue_band_emits |= emits;
            }
            peak_ratio_bps = peak_ratio_bps
                .max(band.surface_reflectance_bps)
                .max(band_ratio_bps(band));

            if !declared_emissive {
                if band.incident_radiance_bps > BPS_ONE {
                    mueller_pass = false;
                    chromatic_pass = false;
                    failed_reasons.push(format!(
                        "band_incident_exceeds_bps_bound:{:?}:{}nm",
                        sample.illuminant, band.wavelength_nm
                    ));
                }
                if emits {
                    mueller_pass = false;
                    energy_creation_band_count = energy_creation_band_count.saturating_add(1);
                    failed_reasons.push(format!(
                        "mueller_energy_creation:{:?}:{}nm",
                        sample.illuminant, band.wavelength_nm
                    ));
                }
            }
            if !declared_emissive || (!emits && band.surface_reflectance_bps > 0) {
                check_band_exitance(sample.illuminant, band, &mut chromatic_pass, &mut failed_reasons);
            }
        }

        let blue_negligible = blue_incident <= 200
            || (total_incident > 0
                && blue_incident.saturating_mul(BPS_ONE as u128)
                    <= total_incident
                        .saturating_mul(NEGLIGIBLE_BLUE_INCIDENT_SHARE_BPS as u128));
        if sample.illuminant == IlluminantSpdKind::NarrowBandSodium589nm && !blue_negligible {
            chromatic_pass = false;
            failed_reasons.push("sodium_589nm_fabricated_blue_incident".into());
        }
        if !declared_emissive || !blue_band_emits {
            if sample.illuminant == IlluminantSpdKind::NarrowBandSodium589nm
                && low_589
                && sample.measured_blue_channel_bps > MAX_LOW_REFLECTANCE_BLUE_EXITANCE_BPS
            {
                chromatic_pass = false;
                failed_reasons.push("sodium_589nm_blue_channel_too_bright".into());
            }
            if blue_negligible
                && sample.measured_blue_channel_bps > MAX_LOW_REFLECTANCE_BLUE_EXITANCE_BPS
            {
                chromatic_pass = false;
                failed_reasons.push(format!(
                    "missing_incident_blue_channel_too_bright:{:?}",
                    sample.illuminant
                ));
            }
        }
    }

    let max_sodium_luma = div_round_bankers_u128(
        (broadband_max_luma as u128).saturating_mul(MAX_SODIUM_LUMA_RETENTION_BPS as u128),
        BPS_ONE as u128,
    );
    for sample in samples {
        if sample.illuminant != IlluminantSpdKind::NarrowBandSodium589nm
            || !has_low_589_reflectance(&sample.bands)
            || (declared_emissive && sample.bands.iter().any(band_emits_excess))
        {
            continue;
        }
        if broadband_max_luma == 0 {
            chromatic_pass = false;
            failed_reasons.push("sodium_589nm_missing_broadband_reference".into());
        } else if (sample.measured_luminance_bps as u128) > max_sodium_luma {
            chromatic_pass = false;
            failed_reasons.push("sodium_589nm_luminance_did_not_darken".into());
        }
    }

    if !samples.is_empty() && max_lum == 0 {
        chromatic_pass = false;
        failed_reasons.push("all_black_illuminant_response".into());
    }
    let distinct_illuminant_count = distinct_spds.len() as u64;
    if distinct_illuminant_count < MIN_ILLUMINANT_SWEEP_COUNT {
        chromatic_pass = false;
        failed_reasons.push("insufficient_distinct_illuminants".into());
    }
    if distinct_illuminant_count >= MIN_ILLUMINANT_SWEEP_COUNT && incident_sigs.len() <= 1 {
        chromatic_pass = false;
        failed_reasons.push("identical_incident_signatures_across_distinct_spds".into());
    }
    if (!declared_emissive || !any_emissive_excess)
        && distinct_illuminant_count >= MIN_ILLUMINANT_SWEEP_COUNT
        && incident_sigs.len() > 1
        && max_lum > 0
        && (responses.len() <= 1 || max_lum.saturating_sub(min_lum) < MIN_ILLUMINANT_LUMA_SPREAD_BPS)
    {
        chromatic_pass = false;
        failed_reasons.push("constant_chromatic_response_across_distinct_spds".into());
    }

    IlluminantSweepVerdict {
        distinct_illuminant_count,
        sample_count: samples.len() as u64,
        declared_emissive,
        mueller_passivity_passed: mueller_pass,
        illuminant_chromatic_response_passed: chromatic_pass,
        peak_reflectance_ratio_bps: peak_ratio_bps,
        energy_creation_band_count,
        failed_reasons,
    }
}
