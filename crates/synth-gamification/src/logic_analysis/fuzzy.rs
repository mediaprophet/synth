// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Non-monotonic trapezoidal `TargetBandFuzzy` scoring, `RepresentationMode`
//! `HOLO` `0x0306` proxy gating, and fidelity-gated `ParetoRatioEfficiency`
//! (Doc 16 §1, Rule `24a`).

use serde::{Deserialize, Serialize};

use crate::types::{
    div_round_bankers_u128, ActorKind, ComplexityTier, GamError, MetricPolarity,
    RepresentationMode, SlashViolationClass, BPS_ONE,
};

/// Minimum `TargetBandFuzzy` membership (bps) expected by VibeScript `law triangle_band_ok`.
pub const MIN_FUZZY_LAW_MEMBERSHIP_BPS: u64 = 5_000;

/// Minimum harmonic LOD count `K` required for continuous `HOLO` `0x0306` validation.
pub const MIN_HOLO_HARMONIC_LOD_K: u32 = 4;

/// Minimum geometric curvature score (bps) required for continuous `HOLO` `0x0306` proxies.
pub const MIN_HOLO_CURVATURE_BPS: u64 = 8_500;

/// Exclusive upper bound on raymarch step count for Holographic `.10d` v2 proxies.
pub const MAX_HOLO_RAYMARCH_STEPS_EXCLUSIVE: u32 = 32;

/// Continuous Holographic `.10d` v2 (`HOLO` `0x0306`) envelope proof fields (Doc 16 §1.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoloProxyEnvelope {
    pub holo_v2_present: bool,
    pub harmonic_lod_levels_k: u32,
    pub geometric_curvature_score_bps: u64,
    pub raymarch_max_steps: u32,
}

impl HoloProxyEnvelope {
    /// Return `true` iff all continuous `HOLO` `0x0306` quality gates pass.
    pub fn is_valid(&self) -> bool {
        self.holo_v2_present
            && self.harmonic_lod_levels_k >= MIN_HOLO_HARMONIC_LOD_K
            && self.geometric_curvature_score_bps >= MIN_HOLO_CURVATURE_BPS
            && self.geometric_curvature_score_bps <= BPS_ONE
            && self.raymarch_max_steps < MAX_HOLO_RAYMARCH_STEPS_EXCLUSIVE
    }
}

/// Non-monotonic trapezoidal target band and metric polarity descriptor (Doc 16 §1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FuzzyTargetBand {
    pub metric_name: String,
    pub polarity: MetricPolarity,
    pub representation_mode: RepresentationMode,
    pub hard_min: u64,
    pub sweet_low: u64,
    pub sweet_high: u64,
    pub hard_max: u64,
    pub out_of_envelope_violation: SlashViolationClass,
}

impl FuzzyTargetBand {
    /// Construct a `TargetBandFuzzy` band defaulting to Rule `24a` (`OptimisationBudget`).
    pub fn target_band(
        metric_name: impl Into<String>,
        representation_mode: RepresentationMode,
        hard_min: u64,
        sweet_low: u64,
        sweet_high: u64,
        hard_max: u64,
    ) -> Result<Self, GamError> {
        let band = Self {
            metric_name: metric_name.into(),
            polarity: MetricPolarity::TargetBandFuzzy,
            representation_mode,
            hard_min,
            sweet_low,
            sweet_high,
            hard_max,
            out_of_envelope_violation: SlashViolationClass::OptimisationBudget,
        };
        band.validate()?;
        Ok(band)
    }

    /// Validate `hard_min <= sweet_low <= sweet_high <= hard_max` and `hard_max >= 1`.
    pub fn validate(&self) -> Result<(), GamError> {
        if self.hard_max < 1 {
            return Err(GamError::Invariant(format!(
                "fuzzy band '{}' requires hard_max >= 1, got {}",
                self.metric_name, self.hard_max
            )));
        }
        if !(self.hard_min <= self.sweet_low
            && self.sweet_low <= self.sweet_high
            && self.sweet_high <= self.hard_max)
        {
            return Err(GamError::Invariant(format!(
                "fuzzy band '{}' requires hard_min <= sweet_low <= sweet_high <= hard_max, got [{}, {}, {}, {}]",
                self.metric_name, self.hard_min, self.sweet_low, self.sweet_high, self.hard_max
            )));
        }
        Ok(())
    }

    /// Returns `true` for triangle/vertex/density metrics eligible for `AnalyticHoloProxy` waiver.
    pub fn is_polygon_floor_metric(&self) -> bool {
        matches!(
            self.metric_name.as_str(),
            "tri_count"
                | "triCount"
                | "vertex_count"
                | "vertexCount"
                | "tri_density_per_m2"
                | "triDensityPerM2"
        )
    }
}

/// Canonical `triCount` target band per complexity tier (Doc 16 §1.4).
pub fn canonical_tri_count_band(
    tier: ComplexityTier,
    representation_mode: RepresentationMode,
) -> FuzzyTargetBand {
    let (hmin, slow, shigh, hmax) = match tier {
        ComplexityTier::TierSMicro => (100, 400, 6_000, 18_000),
        ComplexityTier::TierMStandard => (1_500, 6_000, 35_000, 80_000),
        ComplexityTier::TierLHero => (15_000, 35_000, 120_000, 220_000),
        ComplexityTier::TierXLChronicle => (40_000, 90_000, 280_000, 400_000),
    };
    FuzzyTargetBand {
        metric_name: "tri_count".into(),
        polarity: MetricPolarity::TargetBandFuzzy,
        representation_mode,
        hard_min: hmin,
        sweet_low: slow,
        sweet_high: shigh,
        hard_max: hmax,
        out_of_envelope_violation: SlashViolationClass::OptimisationBudget,
    }
}

/// Canonical `.10d` `payloadBytes` target band per complexity tier (Doc 16 §1.4).
pub fn canonical_payload_bytes_band(
    tier: ComplexityTier,
    representation_mode: RepresentationMode,
) -> FuzzyTargetBand {
    let (hmin, slow, shigh, hmax) = match tier {
        ComplexityTier::TierSMicro => (52_429, 262_144, 4_194_304, 16_777_216),
        ComplexityTier::TierMStandard => (524_288, 1_572_864, 12_582_912, 33_554_432),
        ComplexityTier::TierLHero => (2_097_152, 4_194_304, 33_554_432, 67_108_864),
        ComplexityTier::TierXLChronicle => (8_388_608, 16_777_216, 100_663_296, 134_217_728),
    };
    FuzzyTargetBand {
        metric_name: "payload_bytes".into(),
        polarity: MetricPolarity::TargetBandFuzzy,
        representation_mode,
        hard_min: hmin,
        sweet_low: slow,
        sweet_high: shigh,
        hard_max: hmax,
        out_of_envelope_violation: SlashViolationClass::OptimisationBudget,
    }
}

/// Region occupied by an evaluated value relative to a [`FuzzyTargetBand`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BandZone {
    BelowHardMin,
    LowerRamp,
    SweetSpot,
    UpperRamp,
    AboveHardMax,
    WaivedHoloProxy,
}

/// Exact integer-bps result returned by [`evaluate_fuzzy_band`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FuzzyBandResult {
    pub metric_name: String,
    pub polarity: MetricPolarity,
    pub representation_mode: RepresentationMode,
    pub actual_value: u64,
    pub membership_bps: u64,
    pub zone: BandZone,
    pub waived_for_holo_proxy: bool,
    pub out_of_envelope: bool,
    pub meets_law_threshold: bool,
    pub rule_24a_triggered: bool,
    pub ai_violation: Option<SlashViolationClass>,
}

impl FuzzyBandResult {
    /// Return applied violation classes respecting strict [`ActorKind::NaturalPerson`] immunity.
    pub fn violations_for(&self, actor: ActorKind) -> Vec<SlashViolationClass> {
        if !actor.is_slashable() {
            return Vec::new();
        }
        self.ai_violation.into_iter().collect()
    }
}

fn ramp_up_bps(value: u64, hard_min: u64, sweet_low: u64) -> u64 {
    let num = (value - hard_min) as u128 * BPS_ONE as u128;
    let den = (sweet_low - hard_min) as u128;
    div_round_bankers_u128(num, den).min(BPS_ONE as u128) as u64
}

fn ramp_down_bps(value: u64, sweet_high: u64, hard_max: u64) -> u64 {
    let num = (hard_max - value) as u128 * BPS_ONE as u128;
    let den = (hard_max - sweet_high) as u128;
    div_round_bankers_u128(num, den).min(BPS_ONE as u128) as u64
}

/// Evaluate a [`FuzzyTargetBand`] at `actual_value` in exact integer `u128` math.
///
/// - Enforces `hard_min <= sweet_low <= sweet_high <= hard_max` and `hard_max >= 1`.
/// - Rejects [`MetricPolarity::ParetoRatioEfficiency`] (must use
///   [`evaluate_pareto_ratio_efficiency`] so mandatory gates cannot be bypassed).
/// - Inside `[sweet_low, sweet_high]` returns **`10_000 bps`**.
/// - Outside `[hard_min, hard_max]` (or `0 bps` after rounding on the ramp)
///   returns **`0 bps`** and flags Rule `24a` for AI actors.
pub fn evaluate_fuzzy_band(
    band: &FuzzyTargetBand,
    actual_value: u64,
) -> Result<FuzzyBandResult, GamError> {
    band.validate()?;
    if band.polarity == MetricPolarity::ParetoRatioEfficiency {
        return Err(GamError::Invariant(format!(
            "metric '{}' uses ParetoRatioEfficiency and requires evaluate_pareto_ratio_efficiency",
            band.metric_name
        )));
    }

    let (membership_bps, zone) = match band.polarity {
        MetricPolarity::TargetBandFuzzy => {
            if actual_value >= band.sweet_low && actual_value <= band.sweet_high {
                (BPS_ONE, BandZone::SweetSpot)
            } else if actual_value < band.hard_min {
                (0, BandZone::BelowHardMin)
            } else if actual_value > band.hard_max {
                (0, BandZone::AboveHardMax)
            } else if actual_value < band.sweet_low {
                (
                    ramp_up_bps(actual_value, band.hard_min, band.sweet_low),
                    BandZone::LowerRamp,
                )
            } else {
                (
                    ramp_down_bps(actual_value, band.sweet_high, band.hard_max),
                    BandZone::UpperRamp,
                )
            }
        }
        MetricPolarity::HigherIsBetter => {
            if actual_value >= band.sweet_low {
                (BPS_ONE, BandZone::SweetSpot)
            } else if actual_value < band.hard_min {
                (0, BandZone::BelowHardMin)
            } else {
                (
                    ramp_up_bps(actual_value, band.hard_min, band.sweet_low),
                    BandZone::LowerRamp,
                )
            }
        }
        MetricPolarity::LowerIsBetter => {
            if actual_value <= band.sweet_high {
                (BPS_ONE, BandZone::SweetSpot)
            } else if actual_value > band.hard_max {
                (0, BandZone::AboveHardMax)
            } else {
                (
                    ramp_down_bps(actual_value, band.sweet_high, band.hard_max),
                    BandZone::UpperRamp,
                )
            }
        }
        MetricPolarity::ParetoRatioEfficiency => unreachable!(),
    };

    let out_of_envelope = membership_bps == 0;
    let rule_24a = out_of_envelope && band.polarity == MetricPolarity::TargetBandFuzzy;
    let ai_violation = out_of_envelope.then_some(band.out_of_envelope_violation);

    Ok(FuzzyBandResult {
        metric_name: band.metric_name.clone(),
        polarity: band.polarity,
        representation_mode: band.representation_mode,
        actual_value,
        membership_bps,
        zone,
        waived_for_holo_proxy: false,
        out_of_envelope,
        meets_law_threshold: membership_bps >= MIN_FUZZY_LAW_MEMBERSHIP_BPS,
        rule_24a_triggered: rule_24a,
        ai_violation,
    })
}

/// Evaluate a [`FuzzyTargetBand`] with `RepresentationMode` `HOLO` `0x0306` envelope checking.
///
/// Only verified [`RepresentationMode::AnalyticHoloProxy`] assets with valid `HOLO` v2
/// envelopes waive polygon-count floors; invalid or spoofed proxy claims fail closed.
pub fn evaluate_fuzzy_band_with_mode(
    band: &FuzzyTargetBand,
    actual_value: u64,
    holo_envelope: Option<&HoloProxyEnvelope>,
) -> Result<FuzzyBandResult, GamError> {
    band.validate()?;
    let holo_ok = holo_envelope.is_some_and(HoloProxyEnvelope::is_valid);
    if band.representation_mode == RepresentationMode::AnalyticHoloProxy
        && band.is_polygon_floor_metric()
        && holo_ok
    {
        return Ok(FuzzyBandResult {
            metric_name: band.metric_name.clone(),
            polarity: band.polarity,
            representation_mode: band.representation_mode,
            actual_value,
            membership_bps: BPS_ONE,
            zone: BandZone::WaivedHoloProxy,
            waived_for_holo_proxy: true,
            out_of_envelope: false,
            meets_law_threshold: true,
            rule_24a_triggered: false,
            ai_violation: None,
        });
    }
    evaluate_fuzzy_band(band, actual_value)
}

/// Compute fidelity-gated `ParetoRatioEfficiency` (e.g. `bps / MiB` or `bps / 10k tris`).
///
/// Returns `Ok(None)` when mandatory gates fail or `fidelity_bps < min_fidelity_bps`,
/// disqualifying degenerate tiny low-detail files from winning efficiency.
pub fn evaluate_pareto_ratio_efficiency(
    all_mandatory_gates_passed: bool,
    fidelity_bps: u64,
    min_fidelity_bps: u64,
    resource_units: u64,
    resource_scale: u64,
) -> Result<Option<u64>, GamError> {
    if resource_units == 0 || resource_scale == 0 {
        return Err(GamError::DivisionByZero);
    }
    if !all_mandatory_gates_passed || fidelity_bps < min_fidelity_bps {
        return Ok(None);
    }
    let num = (fidelity_bps as u128) * (resource_scale as u128);
    let ratio = div_round_bankers_u128(num, resource_units as u128);
    Ok(Some(ratio.min(u64::MAX as u128) as u64))
}
