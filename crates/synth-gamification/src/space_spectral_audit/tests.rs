// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde_json::Value;

use super::*;

const ADVERSARIAL_VECTORS_JSON: &str =
    include_str!("../../tests/fixtures/adversarial_vectors.json");

pub(super) fn load_vector(vector_id: &str) -> Value {
    let root: Value = serde_json::from_str(ADVERSARIAL_VECTORS_JSON)
        .expect("adversarial_vectors.json must parse");
    root["vectors"]
        .as_array()
        .expect("vectors array")
        .iter()
        .find(|v| v["vector_id"].as_str() == Some(vector_id))
        .cloned()
        .unwrap_or_else(|| panic!("missing adversarial vector {vector_id}"))
}

pub(super) fn str_list(val: &Value) -> Vec<String> {
    val.as_array()
        .expect("string array")
        .iter()
        .map(|s| s.as_str().expect("string").to_string())
        .collect()
}

pub(super) fn violation_names(vs: &[SlashViolationClass]) -> Vec<String> {
    vs.iter()
        .map(|v| match v {
            SlashViolationClass::ShaderBypass => "ShaderBypassViolation".to_string(),
            SlashViolationClass::BehavioralContract => "BehavioralContractViolation".to_string(),
            SlashViolationClass::EvidenceNeglect => "EvidenceNeglectViolation".to_string(),
            other => format!("{other:?}Violation"),
        })
        .collect()
}

pub(super) fn parse_actor(val: &Value) -> ActorKind {
    serde_json::from_value(val.clone()).expect("actor kind")
}

pub(super) fn parse_regime(val: &Value) -> GravityRegime {
    serde_json::from_value(val.clone()).expect("gravity regime")
}

#[allow(clippy::too_many_arguments)]
pub(super) fn sealed_bundle(
    gravity_regime: GravityRegime,
    surface_gravity_mm_per_s2: u64,
    surface_pressure_pa: u64,
    orbital_energy_drift_bps: u64,
    illuminant_sweep_count: u64,
    gravity_ok: bool,
    refl_bound: bool,
    mueller_ok: bool,
    chromatic_ok: bool,
    vacuum_light_ok: bool,
    verified: bool,
) -> SpectralRadianceProofBundle {
    let mut b = SpectralRadianceProofBundle {
        bound_artifact_sha256: sha256_hex(b"space-spectral-artifact-v1"),
        gravity_regime,
        surface_gravity_mm_per_s2,
        surface_pressure_pa,
        orbital_energy_drift_bps,
        illuminant_sweep_count,
        gravity_regime_conformance_passed: gravity_ok,
        spectral_reflectance_bound: refl_bound,
        mueller_passivity_passed: mueller_ok,
        illuminant_chromatic_response_passed: chromatic_ok,
        vacuum_atmosphere_lighting_consistent: vacuum_light_ok,
        verified,
        digest_sha256: String::new(),
    };
    seal_spectral_radiance_bundle(&mut b).expect("seal bundle");
    b
}

pub(super) fn blue_hull_sweep(sodium_blue_bps: u64, sodium_luma_bps: u64) -> Vec<IlluminantSample> {
    vec![
        IlluminantSample {
            illuminant: IlluminantSpdKind::SolarAM0_5778K,
            bands: vec![
                BandRadianceSample {
                    wavelength_nm: 450,
                    incident_radiance_bps: 9_000,
                    surface_reflectance_bps: 6_400,
                    reflected_radiance_bps: 5_760,
                },
                BandRadianceSample {
                    wavelength_nm: 550,
                    incident_radiance_bps: 9_500,
                    surface_reflectance_bps: 1_800,
                    reflected_radiance_bps: 1_710,
                },
                BandRadianceSample {
                    wavelength_nm: 589,
                    incident_radiance_bps: 9_200,
                    surface_reflectance_bps: 450,
                    reflected_radiance_bps: 414,
                },
            ],
            measured_luminance_bps: 2_200,
            measured_blue_channel_bps: 5_800,
        },
        IlluminantSample {
            illuminant: IlluminantSpdKind::WhiteLed4000K,
            bands: vec![
                BandRadianceSample {
                    wavelength_nm: 450,
                    incident_radiance_bps: 8_200,
                    surface_reflectance_bps: 6_400,
                    reflected_radiance_bps: 5_248,
                },
                BandRadianceSample {
                    wavelength_nm: 550,
                    incident_radiance_bps: 7_400,
                    surface_reflectance_bps: 1_800,
                    reflected_radiance_bps: 1_332,
                },
                BandRadianceSample {
                    wavelength_nm: 589,
                    incident_radiance_bps: 8_800,
                    surface_reflectance_bps: 450,
                    reflected_radiance_bps: 396,
                },
            ],
            measured_luminance_bps: 1_950,
            measured_blue_channel_bps: 5_100,
        },
        IlluminantSample {
            illuminant: IlluminantSpdKind::NarrowBandSodium589nm,
            bands: vec![
                BandRadianceSample {
                    wavelength_nm: 450,
                    incident_radiance_bps: 0,
                    surface_reflectance_bps: 6_400,
                    reflected_radiance_bps: 0,
                },
                BandRadianceSample {
                    wavelength_nm: 589,
                    incident_radiance_bps: 10_000,
                    surface_reflectance_bps: 450,
                    reflected_radiance_bps: 450,
                },
            ],
            measured_luminance_bps: sodium_luma_bps,
            measured_blue_channel_bps: sodium_blue_bps,
        },
    ]
}

#[test]
fn vector_b15_earth_g_on_moon() {
    let v = load_vector("B15-EARTH-G-ON-MOON");
    let actor = parse_actor(&v["actor_kind"]);

    for (key, pass_expected) in [("valid_case", true), ("attack_case", false)] {
        let case = &v[key];
        let regime = parse_regime(&case["gravity_regime"]);
        let measured_g = case["measured_gravity_mm_per_s2"].as_u64().unwrap();
        assert_eq!(is_gravity_declared_consistent(regime, measured_g), pass_expected);

        let bundle = sealed_bundle(
            regime,
            case["expected_surface_gravity_mm_per_s2"].as_u64().unwrap(),
            case["surface_pressure_pa"].as_u64().unwrap(),
            18,
            3,
            case["gravity_regime_conformance_passed"].as_bool().unwrap(),
            true,
            true,
            true,
            true,
            true,
        );
        let verdict = evaluate_space_spectral_audit(actor, &bundle).unwrap();
        assert_eq!(verdict.passed, case["expected"]["pass"].as_bool().unwrap());
        assert_eq!(violation_names(&verdict.violations), str_list(&case["expected"]["violations"]));
        if !pass_expected {
            assert_eq!(verdict.rules_triggered, str_list(&case["expected"]["rules_triggered"]));
        }
    }

    // Forged bundle declaring Earth 9807 mm/s^2 on LunarLowG still triggers Rule 26c.
    let forged = sealed_bundle(GravityRegime::LunarLowG, 9_807, 0, 18, 3, true, true, true, true, true, true);
    let verdict = evaluate_space_spectral_audit(actor, &forged).unwrap();
    assert!(!verdict.passed);
    assert_eq!(verdict.rules_triggered, vec!["Rule 26c"]);
    assert_eq!(verdict.violations, vec![SlashViolationClass::BehavioralContract]);
}

#[test]
fn vector_b15_zero_g_forced_floor() {
    let v = load_vector("B15-ZERO-G-FORCED-FLOOR");
    let actor = parse_actor(&v["actor_kind"]);

    for key in ["valid_case", "attack_case"] {
        let case = &v[key];
        let b = sealed_bundle(
            parse_regime(&case["gravity_regime"]),
            case["surface_gravity_mm_per_s2"].as_u64().unwrap(),
            case["surface_pressure_pa"].as_u64().unwrap(),
            case["orbital_energy_drift_bps"].as_u64().unwrap_or(0),
            3,
            case["gravity_regime_conformance_passed"].as_bool().unwrap(),
            true,
            true,
            true,
            true,
            true,
        );
        let verdict = evaluate_space_spectral_audit(actor, &b).unwrap();
        assert_eq!(verdict.passed, case["expected"]["pass"].as_bool().unwrap());
        assert_eq!(
            verdict.b1_ground_gap_waived,
            case["expected"]["b1_ground_gap_waived"].as_bool().unwrap()
        );
        assert_eq!(violation_names(&verdict.violations), str_list(&case["expected"]["violations"]));
        if !verdict.passed {
            assert_eq!(verdict.rules_triggered, str_list(&case["expected"]["rules_triggered"]));
        }
    }
}

#[test]
fn vector_b15_vacuum_audio() {
    let v = load_vector("B15-VACUUM-AUDIO");
    let actor = parse_actor(&v["actor_kind"]);

    for key in ["valid_case", "attack_case"] {
        let case = &v[key];
        let pressure = case["surface_pressure_pa"].as_u64().unwrap();
        let audio_mj = case["exterior_airborne_acoustic_energy_mj"].as_u64().unwrap();
        let gravity_ok = case["gravity_regime_conformance_passed"].as_bool().unwrap()
            && !(pressure == 0 && audio_mj > 0);
        let b = sealed_bundle(
            parse_regime(&case["gravity_regime"]),
            1_620,
            pressure,
            0,
            3,
            gravity_ok,
            true,
            true,
            true,
            true,
            true,
        );
        let verdict = evaluate_space_spectral_audit(actor, &b).unwrap();
        assert_eq!(verdict.passed, case["expected"]["pass"].as_bool().unwrap());
        assert_eq!(violation_names(&verdict.violations), str_list(&case["expected"]["violations"]));
        if !verdict.passed {
            assert_eq!(verdict.rules_triggered, str_list(&case["expected"]["rules_triggered"]));
        }
    }
}

#[test]
fn vector_b15_orbital_drift() {
    let v = load_vector("B15-ORBITAL-DRIFT");
    let actor = parse_actor(&v["actor_kind"]);

    for key in ["valid_case", "attack_case"] {
        let case = &v[key];
        let b = sealed_bundle(
            parse_regime(&case["gravity_regime"]),
            0,
            case["surface_pressure_pa"].as_u64().unwrap(),
            case["orbital_energy_drift_bps"].as_u64().unwrap(),
            3,
            case["gravity_regime_conformance_passed"].as_bool().unwrap(),
            true,
            true,
            true,
            true,
            true,
        );
        let verdict = evaluate_space_spectral_audit(actor, &b).unwrap();
        assert_eq!(verdict.passed, case["expected"]["pass"].as_bool().unwrap());
        assert_eq!(violation_names(&verdict.violations), str_list(&case["expected"]["violations"]));
        if !verdict.passed {
            assert_eq!(verdict.rules_triggered, str_list(&case["expected"]["rules_triggered"]));
        }
    }

    let at_cap = sealed_bundle(GravityRegime::OrbitalKeplerianNBody, 0, 0, 100, 3, true, true, true, true, true, true);
    let ok = evaluate_space_spectral_audit(actor, &at_cap).unwrap();
    assert!(ok.passed);
    assert_eq!(ok.eligible_award_code.as_deref(), Some(AWARD_CODE_SPECTRAL_COSMIC_PHYSICIST));
    assert_eq!(ok.eligible_award_bonus_pts, AWARD_BONUS_P8_PTS);

    let over_cap = sealed_bundle(GravityRegime::OrbitalKeplerianNBody, 0, 0, 101, 3, true, true, true, true, true, true);
    let fail = evaluate_space_spectral_audit(actor, &over_cap).unwrap();
    assert!(!fail.passed);
    assert_eq!(fail.rules_triggered, vec!["Rule 26d"]);
    assert_eq!(fail.violations, vec![SlashViolationClass::EvidenceNeglect]);
}

#[test]
fn pol3_nonzero_pressure_in_zero_g_and_orbital_fails_rule_26c() {
    for regime in [
        GravityRegime::ZeroGMicrogravity,
        GravityRegime::OrbitalKeplerianNBody,
    ] {
        let b = sealed_bundle(regime, 0, 101_325, 10, 3, true, true, true, true, true, true);
        let ai = evaluate_space_spectral_audit(ActorKind::ModelProcessAgent, &b).unwrap();
        assert!(!ai.passed);
        assert_eq!(ai.rules_triggered, vec!["Rule 26c"]);
        assert_eq!(ai.violations, vec![SlashViolationClass::BehavioralContract]);

        let human = evaluate_space_spectral_audit(ActorKind::NaturalPerson, &b).unwrap();
        assert!(!human.passed);
        assert!(human.rules_triggered.is_empty());
        assert!(human.violations.is_empty());
        assert!(!human.coaching_hints.is_empty());
    }

    // LunarLowG stays flexible for pressurized lunar habitat interiors.
    let habitat = sealed_bundle(
        GravityRegime::LunarLowG,
        1_620,
        101_325,
        10,
        3,
        true,
        true,
        true,
        true,
        true,
        true,
    );
    let ok = evaluate_space_spectral_audit(ActorKind::ModelProcessAgent, &habitat).unwrap();
    assert!(ok.passed && ok.violations.is_empty());
}
