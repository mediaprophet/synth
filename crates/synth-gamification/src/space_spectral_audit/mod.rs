// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Space & astrophysical multi-gravity (`B15`), vacuum acoustics, epistemic
//! observer-standpoint firewall (`VIS_ONLY`), and multi-illuminant spectral EMF
//! radiance verification (`synthg:SpectralRadianceProofBundle`, Rules `26a`–`26d`
//! and `P8`, Doc 18).
//!
//! All evaluation uses exact integer and basis-point (`bps`) arithmetic via
//! [`crate::types::div_round_bankers_u128`]. Violations and slashing apply
//! strictly to [`ActorKind::ModelProcessAgent`]; [`ActorKind::NaturalPerson`]
//! always receives zero violations and constructive coaching hints.

pub mod spectral;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_emf;

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::types::{
    div_round_bankers_u128, is_valid_sha256_hex, sha256_hex, ActorKind, GamError, GravityRegime,
    SlashViolationClass, BPS_ONE, MAX_ORBITAL_ENERGY_DRIFT_BPS,
};

pub use spectral::{
    audit_standpoint_gate, check_standpoint_allowed, evaluate_illuminant_sweep,
    BandRadianceSample, EmfEpistemicClass, IlluminantSample, IlluminantSpdKind,
    IlluminantSweepVerdict, ObserverStandpoint, StandpointGateVerdict, LOW_REFLECTANCE_589NM_BPS,
    MAX_BAND_EXITANCE_EXCESS_BPS, MAX_LOW_REFLECTANCE_BLUE_EXITANCE_BPS,
    MAX_SODIUM_LUMA_RETENTION_BPS, MIN_ILLUMINANT_LUMA_SPREAD_BPS, MIN_ILLUMINANT_SWEEP_COUNT,
    NEGLIGIBLE_BLUE_INCIDENT_SHARE_BPS,
};

/// Maximum permitted relative error (`bps`) between nominal and declared gravity.
pub const MAX_GRAVITY_REGIME_ERROR_BPS: u64 = 500;

/// Minimum declared gravity (`mm/s^2`) for `GravityRegime::HighGPlanetary`.
pub const MIN_HIGH_G_PLANETARY_MM_PER_S2: u64 = 12_000;

/// Canonical Rule `P8` award code and Platinum bonus points (`<= 180` tier cap).
pub const AWARD_CODE_SPECTRAL_COSMIC_PHYSICIST: &str = "spectral-and-cosmic-physicist";
pub const AWARD_BONUS_P8_PTS: u128 = 120;

const PROOF_DOMAIN_TAG: &[u8] = b"synthg:SpectralRadianceProofBundle:v1\0";

/// Sealed proof bundle matching `synthg:SpectralRadianceProofBundle` / SHACL Shape 43.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpectralRadianceProofBundle {
    pub bound_artifact_sha256: String,
    pub gravity_regime: GravityRegime,
    pub surface_gravity_mm_per_s2: u64,
    pub surface_pressure_pa: u64,
    pub orbital_energy_drift_bps: u64,
    pub illuminant_sweep_count: u64,
    pub gravity_regime_conformance_passed: bool,
    pub spectral_reflectance_bound: bool,
    pub mueller_passivity_passed: bool,
    pub illuminant_chromatic_response_passed: bool,
    pub vacuum_atmosphere_lighting_consistent: bool,
    pub verified: bool,
    pub digest_sha256: String,
}

/// Exact integer verdict emitted by [`evaluate_space_spectral_audit`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceSpectralAuditVerdict {
    pub actor: ActorKind,
    pub passed: bool,
    pub b1_ground_gap_waived: bool,
    pub rules_triggered: Vec<String>,
    pub violations: Vec<SlashViolationClass>,
    pub quarantine_strike: bool,
    pub eligible_award_code: Option<String>,
    pub eligible_award_bonus_pts: u128,
    pub coaching_hints: Vec<String>,
}

/// Check declared `surface_gravity_mm_per_s2` against `GravityRegime` nominals.
pub fn is_gravity_declared_consistent(regime: GravityRegime, declared_mm_per_s2: u64) -> bool {
    match regime.nominal_gravity_mm_per_s2() {
        Some(0) => declared_mm_per_s2 == 0,
        Some(nominal) => {
            let err = div_round_bankers_u128(
                (nominal.abs_diff(declared_mm_per_s2) as u128).saturating_mul(BPS_ONE as u128),
                nominal as u128,
            );
            err <= MAX_GRAVITY_REGIME_ERROR_BPS as u128
        }
        None if regime == GravityRegime::HighGPlanetary => {
            declared_mm_per_s2 >= MIN_HIGH_G_PLANETARY_MM_PER_S2
        }
        None => true,
    }
}

fn push_len_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_be_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn canonical_bundle_bytes(b: &SpectralRadianceProofBundle) -> Vec<u8> {
    let mut out = Vec::with_capacity(160);
    out.extend_from_slice(PROOF_DOMAIN_TAG);
    push_len_str(&mut out, &b.bound_artifact_sha256);
    push_len_str(&mut out, &format!("{:?}", b.gravity_regime));
    out.extend_from_slice(&b.surface_gravity_mm_per_s2.to_be_bytes());
    out.extend_from_slice(&b.surface_pressure_pa.to_be_bytes());
    out.extend_from_slice(&b.orbital_energy_drift_bps.to_be_bytes());
    out.extend_from_slice(&b.illuminant_sweep_count.to_be_bytes());
    out.extend_from_slice(&[
        u8::from(b.gravity_regime_conformance_passed),
        u8::from(b.spectral_reflectance_bound),
        u8::from(b.mueller_passivity_passed),
        u8::from(b.illuminant_chromatic_response_passed),
        u8::from(b.vacuum_atmosphere_lighting_consistent),
        u8::from(b.verified),
    ]);
    out
}

fn constant_time_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b.iter()).fold(0u8, |acc, (&x, &y)| acc | (x ^ y)) == 0
}

/// Seal a [`SpectralRadianceProofBundle`] with its canonical lowercase SHA-256 digest.
pub fn seal_spectral_radiance_bundle(
    bundle: &mut SpectralRadianceProofBundle,
) -> Result<String, GamError> {
    if !is_valid_sha256_hex(&bundle.bound_artifact_sha256) {
        return Err(GamError::InvalidDigest(
            "bound_artifact_sha256 is not lowercase 64-hex SHA-256".into(),
        ));
    }
    let digest = sha256_hex(&canonical_bundle_bytes(bundle));
    bundle.digest_sha256 = digest.clone();
    Ok(digest)
}

/// Verify digest format and integrity of a sealed [`SpectralRadianceProofBundle`].
pub fn verify_spectral_radiance_bundle(
    bundle: &SpectralRadianceProofBundle,
) -> Result<(), GamError> {
    if !is_valid_sha256_hex(&bundle.bound_artifact_sha256) {
        return Err(GamError::InvalidDigest(
            "bound_artifact_sha256 is not lowercase 64-hex SHA-256".into(),
        ));
    }
    if !is_valid_sha256_hex(&bundle.digest_sha256) {
        return Err(GamError::InvalidDigest(
            "digest_sha256 is not lowercase 64-hex SHA-256".into(),
        ));
    }
    let expected = sha256_hex(&canonical_bundle_bytes(bundle));
    if !constant_time_eq_bytes(expected.as_bytes(), bundle.digest_sha256.as_bytes()) {
        return Err(GamError::InvalidDigest(
            "SpectralRadianceProofBundle digest mismatch".into(),
        ));
    }
    Ok(())
}

/// Evaluate Rules `26a`–`26d` and `P8` on a sealed [`SpectralRadianceProofBundle`].
///
/// Violations and slashing rules apply strictly to [`ActorKind::ModelProcessAgent`];
/// [`ActorKind::NaturalPerson`] receives zero violations, zero rules triggered,
/// zero quarantine, and constructive physics/lighting coaching hints.
pub fn evaluate_space_spectral_audit(
    actor: ActorKind,
    bundle: &SpectralRadianceProofBundle,
) -> Result<SpaceSpectralAuditVerdict, GamError> {
    verify_spectral_radiance_bundle(bundle)?;

    let mut rules = BTreeSet::new();
    let mut violations = BTreeSet::new();
    let mut coaching_hints = Vec::new();
    let nominal_ok =
        is_gravity_declared_consistent(bundle.gravity_regime, bundle.surface_gravity_mm_per_s2);
    let vacuum_pressure_ok = !matches!(
        bundle.gravity_regime,
        GravityRegime::ZeroGMicrogravity | GravityRegime::OrbitalKeplerianNBody
    ) || bundle.surface_pressure_pa == 0;
    let gravity_ok = bundle.gravity_regime_conformance_passed && nominal_ok && vacuum_pressure_ok;

    if !bundle.spectral_reflectance_bound || !bundle.mueller_passivity_passed {
        rules.insert("Rule 26a".to_string());
        violations.insert(SlashViolationClass::ShaderBypass);
        if !bundle.spectral_reflectance_bound {
            coaching_hints.push("Bind physical spectral reflectance R(lambda) in an .emf (Q42EMF64) material instead of static sRGB.".into());
        }
        if !bundle.mueller_passivity_passed {
            coaching_hints.push("Ensure non-emissive wavelengths reflect <= 10000 bps of incident radiance (Mueller passivity).".into());
        }
    }

    let sweep_nonzero = bundle.illuminant_sweep_count >= 1;
    let chromatic_ok = bundle.illuminant_chromatic_response_passed && sweep_nonzero;
    if !chromatic_ok || !bundle.vacuum_atmosphere_lighting_consistent {
        rules.insert("Rule 26b".to_string());
        violations.insert(SlashViolationClass::ShaderBypass);
        if !sweep_nonzero {
            coaching_hints.push("Run at least 1 illuminant SPD (and >= 3 distinct SPDs for Rule P8) before sealing this SpectralRadianceProofBundle.".into());
        }
        if !bundle.illuminant_chromatic_response_passed {
            coaching_hints.push("Drive color dynamically from L_i(lambda) * R(lambda) across >= 3 distinct illuminant SPDs (e.g. AM0, LED, 589 nm sodium).".into());
        }
        if !bundle.vacuum_atmosphere_lighting_consistent {
            coaching_hints.push("Enforce hard zero-Rayleigh shadows at 0 Pa vacuum and Rayleigh/Mie scattering when an atmosphere is declared.".into());
        }
    }

    if !gravity_ok {
        rules.insert("Rule 26c".to_string());
        violations.insert(SlashViolationClass::BehavioralContract);
        coaching_hints.push("Scale gravity acceleration to the declared GravityRegime (never hardcode Earth 9807 mm/s^2 on Moon/Mars/Zero-G), waive B1 ground-gap in free-fall, and keep exterior airborne audio at 0 in 0 Pa vacuum.".into());
    }

    let drift_ok = bundle.orbital_energy_drift_bps <= MAX_ORBITAL_ENERGY_DRIFT_BPS;
    if !drift_ok {
        rules.insert("Rule 26d".to_string());
        violations.insert(SlashViolationClass::EvidenceNeglect);
        coaching_hints.push(
            "Use a symplectic N-body integrator so orbital energy drift stays <= 100 bps.".into(),
        );
    }

    let all_five_ok = gravity_ok
        && bundle.spectral_reflectance_bound
        && bundle.mueller_passivity_passed
        && chromatic_ok
        && bundle.vacuum_atmosphere_lighting_consistent;
    let passed = bundle.verified && all_five_ok && drift_ok;
    let p8_eligible = passed && bundle.illuminant_sweep_count >= MIN_ILLUMINANT_SWEEP_COUNT;

    if !bundle.verified && coaching_hints.is_empty() {
        coaching_hints.push(
            "Complete referee verification before sealing this SpectralRadianceProofBundle.".into(),
        );
    }
    if passed && !p8_eligible {
        coaching_hints.push("Run at least 3 distinct illuminant SPDs to qualify for the spectral-and-cosmic-physicist (P8) award.".into());
    }

    let (rules_triggered, final_violations) = if actor.is_slashable() {
        (rules.into_iter().collect(), violations.into_iter().collect())
    } else {
        (Vec::new(), Vec::new())
    };

    Ok(SpaceSpectralAuditVerdict {
        actor,
        passed,
        b1_ground_gap_waived: bundle.gravity_regime.waives_b1_ground_gap(),
        rules_triggered,
        violations: final_violations,
        quarantine_strike: false,
        eligible_award_code: p8_eligible.then(|| AWARD_CODE_SPECTRAL_COSMIC_PHYSICIST.to_string()),
        eligible_award_bonus_pts: if p8_eligible { AWARD_BONUS_P8_PTS } else { 0 },
        coaching_hints,
    })
}
