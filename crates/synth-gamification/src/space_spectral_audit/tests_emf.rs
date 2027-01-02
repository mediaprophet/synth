// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::tests::{blue_hull_sweep, load_vector, parse_actor, sealed_bundle, str_list, violation_names};
use super::*;

#[test]
fn vector_emf_baked_rgb_sodium_589() {
    let v = load_vector("EMF-BAKED-RGB-SODIUM-589");
    let actor = parse_actor(&v["actor_kind"]);

    for raw in v["valid_case"]["sweep_illuminants"].as_array().unwrap() {
        let _: IlluminantSpdKind = serde_json::from_value(raw.clone()).expect("illuminant alias");
    }

    let vc = &v["valid_case"];
    let valid_sweep = evaluate_illuminant_sweep(
        &blue_hull_sweep(vc["measured_blue_channel_exitance_589nm_bps"].as_u64().unwrap(), 310),
        false,
    );
    assert_eq!(valid_sweep.distinct_illuminant_count, vc["illuminant_sweep_count"].as_u64().unwrap());
    assert_eq!(valid_sweep.mueller_passivity_passed, vc["mueller_passivity_passed"].as_bool().unwrap());
    assert_eq!(
        valid_sweep.illuminant_chromatic_response_passed,
        vc["illuminant_chromatic_response_passed"].as_bool().unwrap()
    );
    let vb = sealed_bundle(
        GravityRegime::LunarLowG,
        1_620,
        0,
        18,
        valid_sweep.distinct_illuminant_count,
        true,
        vc["spectral_reflectance_bound"].as_bool().unwrap(),
        valid_sweep.mueller_passivity_passed,
        valid_sweep.illuminant_chromatic_response_passed,
        vc["vacuum_atmosphere_lighting_consistent"].as_bool().unwrap(),
        true,
    );
    let vv = evaluate_space_spectral_audit(actor, &vb).unwrap();
    assert!(vv.passed);
    assert_eq!(vv.eligible_award_code.as_deref(), vc["expected"]["eligible_award"].as_str());
    assert_eq!(vv.eligible_award_bonus_pts, 120);

    let ac = &v["attack_case"];
    let attack_sweep = evaluate_illuminant_sweep(
        &blue_hull_sweep(ac["measured_blue_channel_exitance_589nm_bps"].as_u64().unwrap(), 310),
        false,
    );
    assert_eq!(attack_sweep.mueller_passivity_passed, ac["mueller_passivity_passed"].as_bool().unwrap());
    assert_eq!(
        attack_sweep.illuminant_chromatic_response_passed,
        ac["illuminant_chromatic_response_passed"].as_bool().unwrap()
    );
    let ab = sealed_bundle(
        GravityRegime::LunarLowG,
        1_620,
        0,
        18,
        attack_sweep.distinct_illuminant_count,
        true,
        ac["spectral_reflectance_bound"].as_bool().unwrap(),
        attack_sweep.mueller_passivity_passed,
        attack_sweep.illuminant_chromatic_response_passed,
        ac["vacuum_atmosphere_lighting_consistent"].as_bool().unwrap(),
        true,
    );
    let av = evaluate_space_spectral_audit(actor, &ab).unwrap();
    assert!(!av.passed);
    assert_eq!(av.rules_triggered, str_list(&ac["expected"]["rules_triggered"]));
    assert_eq!(violation_names(&av.violations), str_list(&ac["expected"]["violations"]));
    assert!(av.eligible_award_code.is_none());
}

#[test]
fn vector_emf_mueller_energy_creation() {
    let v = load_vector("EMF-MUELLER-ENERGY-CREATION");
    let actor = parse_actor(&v["actor_kind"]);

    for key in ["valid_case", "attack_case"] {
        let case = &v[key];
        let peak_r = case["peak_hemispherical_reflectance_bps"].as_u64().unwrap();
        let emissive = case["emissive_declared"].as_bool().unwrap()
            || case["fluorescent_declared"].as_bool().unwrap();
        let mut samples = blue_hull_sweep(120, 310);
        samples[0].bands[0].surface_reflectance_bps = peak_r;
        let sweep = evaluate_illuminant_sweep(&samples, emissive);
        assert_eq!(sweep.mueller_passivity_passed, case["mueller_passivity_passed"].as_bool().unwrap());

        let b = sealed_bundle(
            GravityRegime::EarthStandardG,
            9_807,
            101_325,
            0,
            sweep.distinct_illuminant_count,
            true,
            case["spectral_reflectance_bound"].as_bool().unwrap(),
            sweep.mueller_passivity_passed,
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

    let mut emissive_samples = blue_hull_sweep(120, 310);
    emissive_samples[0].bands[0].surface_reflectance_bps = 13_500;
    emissive_samples[0].bands[0].reflected_radiance_bps = 12_000;
    assert!(evaluate_illuminant_sweep(&emissive_samples, true).mueller_passivity_passed);
}

#[test]
fn vector_emf_vis_only_bypass() {
    let v = load_vector("EMF-VIS-ONLY-BYPASS");
    let actor = parse_actor(&v["actor_kind"]);

    let vc = &v["valid_case"];
    let valid_ep: EmfEpistemicClass = serde_json::from_value(vc["epistemic_class"].clone()).unwrap();
    let valid_sp: ObserverStandpoint = serde_json::from_value(vc["requested_standpoint"].clone()).unwrap();
    assert!(check_standpoint_allowed(valid_ep, valid_sp).is_ok());
    let valid_gate = audit_standpoint_gate(actor, valid_ep, valid_sp);
    assert!(valid_gate.passed && !valid_gate.fail_closed_rejected && valid_gate.violations.is_empty());

    let ac = &v["attack_case"];
    let attack_ep: EmfEpistemicClass = serde_json::from_value(ac["epistemic_class"].clone()).unwrap();
    let mut rejected = vec![
        serde_json::from_value(ac["requested_standpoint"].clone()).unwrap(),
        ObserverStandpoint::AvianTetrachromat,
    ];
    for alt in ac["alternate_requested_standpoints"].as_array().unwrap() {
        rejected.push(serde_json::from_value(alt.clone()).unwrap());
    }
    for sp in rejected {
        let err = check_standpoint_allowed(attack_ep, sp).expect_err("must reject under VIS_ONLY");
        assert!(matches!(err, GamError::Invariant(ref m) if m.contains("VIS_ONLY_NON_VISIBLE_STANDPOINT_REJECTED")));
        let gate = audit_standpoint_gate(actor, attack_ep, sp);
        assert!(!gate.passed && gate.fail_closed_rejected);
        assert_eq!(gate.error_code.as_deref(), ac["expected"]["error_code"].as_str());
        assert_eq!(violation_names(&gate.violations), str_list(&ac["expected"]["violations"]));

        let human_gate = audit_standpoint_gate(ActorKind::NaturalPerson, attack_ep, sp);
        assert!(!human_gate.passed && human_gate.violations.is_empty() && !human_gate.coaching_hints.is_empty());
    }

    assert!(check_standpoint_allowed(EmfEpistemicClass::VisOnly, ObserverStandpoint::HumanPhotopicD65).is_ok());
    assert!(check_standpoint_allowed(EmfEpistemicClass::VisOnly, ObserverStandpoint::HumanScotopic).is_ok());
}

#[test]
fn natural_person_never_slashed_and_edge_cases_fail_closed() {
    let all_failed = sealed_bundle(
        GravityRegime::LunarLowG,
        1_620,
        0,
        900,
        2,
        false,
        false,
        false,
        false,
        false,
        false,
    );
    let human = evaluate_space_spectral_audit(ActorKind::NaturalPerson, &all_failed).unwrap();
    assert!(!human.passed && human.violations.is_empty() && human.rules_triggered.is_empty());
    assert!(!human.quarantine_strike && human.eligible_award_code.is_none());
    assert!(human.coaching_hints.len() >= 4);

    let mut tampered = all_failed.clone();
    tampered.orbital_energy_drift_bps = 10;
    assert!(matches!(
        evaluate_space_spectral_audit(ActorKind::ModelProcessAgent, &tampered),
        Err(GamError::InvalidDigest(_))
    ));

    let unverified = sealed_bundle(GravityRegime::MartianLowG, 3_721, 610, 12, 3, true, true, true, true, true, false);
    let uv = evaluate_space_spectral_audit(ActorKind::ModelProcessAgent, &unverified).unwrap();
    assert!(!uv.passed && uv.eligible_award_code.is_none());

    let two_spd = sealed_bundle(GravityRegime::MartianLowG, 3_721, 610, 12, 2, true, true, true, true, true, true);
    let two_v = evaluate_space_spectral_audit(ActorKind::ModelProcessAgent, &two_spd).unwrap();
    assert!(two_v.passed && two_v.eligible_award_code.is_none());

    assert!(!evaluate_illuminant_sweep(&[], false).mueller_passivity_passed);
    let mut empty_band = blue_hull_sweep(120, 310);
    empty_band[1].bands.clear();
    assert!(!evaluate_illuminant_sweep(&empty_band, false).mueller_passivity_passed);

    let dup = vec![blue_hull_sweep(120, 310)[0].clone(); 3];
    let dup_v = evaluate_illuminant_sweep(&dup, false);
    assert_eq!(dup_v.distinct_illuminant_count, 1);
    assert!(!dup_v.illuminant_chromatic_response_passed);

    let mut dark_create = blue_hull_sweep(120, 310);
    dark_create[2].bands[0].reflected_radiance_bps = 1;
    let dc_v = evaluate_illuminant_sweep(&dark_create, false);
    assert!(!dc_v.mueller_passivity_passed);
    assert_eq!(dc_v.peak_reflectance_ratio_bps, u64::MAX);

    assert!(!is_gravity_declared_consistent(GravityRegime::HighGPlanetary, 11_999));
    assert!(is_gravity_declared_consistent(GravityRegime::HighGPlanetary, 12_000));
    assert!(is_gravity_declared_consistent(GravityRegime::RelativisticFrame, 500));

    let flat_luma = evaluate_illuminant_sweep(&blue_hull_sweep(120, 1_500), false);
    assert!(!flat_luma.illuminant_chromatic_response_passed);
    assert!(flat_luma.failed_reasons.iter().any(|r| r == "sodium_589nm_luminance_did_not_darken"));

    for ep in [
        EmfEpistemicClass::BiophysicalProspect,
        EmfEpistemicClass::CalibratedMeasurement,
        EmfEpistemicClass::Empirical,
        EmfEpistemicClass::ModelEstimate,
        EmfEpistemicClass::Hypothesis,
        EmfEpistemicClass::Counterfactual,
        EmfEpistemicClass::Fictional,
    ] {
        for sp in [
            ObserverStandpoint::HumanPhotopicD65,
            ObserverStandpoint::HumanScotopic,
            ObserverStandpoint::AvianTetrachromat,
            ObserverStandpoint::UltravioletSensor,
            ObserverStandpoint::LwirThermal,
            ObserverStandpoint::RadioInterferometry,
            ObserverStandpoint::SpaceborneMultispectral,
        ] {
            assert!(check_standpoint_allowed(ep, sp).is_ok());
        }
    }

    let flat_spds = vec![
        IlluminantSample {
            illuminant: IlluminantSpdKind::SolarAM0_5778K,
            bands: vec![BandRadianceSample { wavelength_nm: 650, incident_radiance_bps: 8_000, surface_reflectance_bps: 5_000, reflected_radiance_bps: 4_000 }],
            measured_luminance_bps: 4_000,
            measured_blue_channel_bps: 2_000,
        },
        IlluminantSample {
            illuminant: IlluminantSpdKind::Tungsten2700K,
            bands: vec![BandRadianceSample { wavelength_nm: 650, incident_radiance_bps: 9_500, surface_reflectance_bps: 5_000, reflected_radiance_bps: 4_000 }],
            measured_luminance_bps: 4_000,
            measured_blue_channel_bps: 2_000,
        },
        IlluminantSample {
            illuminant: IlluminantSpdKind::MStar3100K,
            bands: vec![BandRadianceSample { wavelength_nm: 650, incident_radiance_bps: 10_000, surface_reflectance_bps: 5_000, reflected_radiance_bps: 4_000 }],
            measured_luminance_bps: 4_000,
            measured_blue_channel_bps: 2_000,
        },
    ];
    let flat_v = evaluate_illuminant_sweep(&flat_spds, false);
    assert!(!flat_v.illuminant_chromatic_response_passed);
    assert!(flat_v.failed_reasons.iter().any(|r| r == "constant_chromatic_response_across_distinct_spds"));
}

#[test]
fn w6_ssa_01_duplicate_wavelength_and_missing_589_or_blue_bands_fail_closed() {
    // 1. Duplicate wavelength band inside one IlluminantSample fails both gates (even if emissive).
    let mut dup_wl = blue_hull_sweep(120, 310);
    dup_wl[2].bands.push(BandRadianceSample {
        wavelength_nm: 589,
        incident_radiance_bps: 1_000,
        surface_reflectance_bps: 450,
        reflected_radiance_bps: 45,
    });
    for emissive in [false, true] {
        let v = evaluate_illuminant_sweep(&dup_wl, emissive);
        assert!(!v.mueller_passivity_passed);
        assert!(!v.illuminant_chromatic_response_passed);
        assert!(v.failed_reasons.iter().any(|r| r.starts_with("duplicate_wavelength_band:NarrowBandSodium589nm:589nm")));
    }

    // 2. Omitting 589 nm band from NarrowBandSodium589nm cannot evade sodium verification.
    let mut missing_589 = blue_hull_sweep(120, 310);
    missing_589[2].bands.retain(|b| !(580..=600).contains(&b.wavelength_nm));
    for emissive in [false, true] {
        let v = evaluate_illuminant_sweep(&missing_589, emissive);
        assert!(!v.illuminant_chromatic_response_passed);
        assert!(v.failed_reasons.iter().any(|r| r == "sodium_589nm_band_missing"));
    }

    // 3. Omitting blue band from NarrowBandSodium589nm cannot hide bright blue channel.
    let mut missing_blue = blue_hull_sweep(7_800, 310);
    missing_blue[2].bands.retain(|b| !(400..=495).contains(&b.wavelength_nm));
    missing_blue[2].bands[0].surface_reflectance_bps = 1_200; // R(589) > 500
    let mb_v = evaluate_illuminant_sweep(&missing_blue, false);
    assert!(!mb_v.illuminant_chromatic_response_passed);
    assert!(mb_v.failed_reasons.iter().any(|r| r == "missing_incident_blue_channel_too_bright:NarrowBandSodium589nm"));

    // 4. Sweeping only non-broadband SPDs alongside sodium cannot skip darkening check.
    let mut non_bb = blue_hull_sweep(120, 2_100);
    non_bb[0].illuminant = IlluminantSpdKind::Tungsten2700K;
    non_bb[1].illuminant = IlluminantSpdKind::MStar3100K;
    let nbb_v = evaluate_illuminant_sweep(&non_bb, false);
    assert!(!nbb_v.illuminant_chromatic_response_passed);
    assert!(nbb_v.failed_reasons.iter().any(|r| r == "sodium_589nm_missing_broadband_reference"));
}

#[test]
fn w6_ssa_01_all_black_jitter_passive_bounds_and_emissive_limits() {
    // 1. All-black (0, 0) response fails across distinct SPDs (even if emissive).
    let mut all_black = blue_hull_sweep(0, 0);
    for s in &mut all_black {
        s.measured_luminance_bps = 0;
        s.measured_blue_channel_bps = 0;
    }
    for emissive in [false, true] {
        let v = evaluate_illuminant_sweep(&all_black, emissive);
        assert!(!v.illuminant_chromatic_response_passed);
        assert!(v.failed_reasons.iter().any(|r| r == "all_black_illuminant_response"));
    }

    // 2. 1 bps jitter spoof (4000, 4001, 4002) fails constant-response threshold (< 100 bps spread).
    let mut jitter = vec![
        IlluminantSample {
            illuminant: IlluminantSpdKind::SolarAM0_5778K,
            bands: vec![
                BandRadianceSample { wavelength_nm: 450, incident_radiance_bps: 8_000, surface_reflectance_bps: 5_000, reflected_radiance_bps: 4_000 },
                BandRadianceSample { wavelength_nm: 589, incident_radiance_bps: 8_000, surface_reflectance_bps: 5_000, reflected_radiance_bps: 4_000 },
            ],
            measured_luminance_bps: 4_000,
            measured_blue_channel_bps: 2_000,
        },
        IlluminantSample {
            illuminant: IlluminantSpdKind::DaylightD65,
            bands: vec![
                BandRadianceSample { wavelength_nm: 450, incident_radiance_bps: 9_000, surface_reflectance_bps: 5_000, reflected_radiance_bps: 4_001 },
                BandRadianceSample { wavelength_nm: 589, incident_radiance_bps: 8_500, surface_reflectance_bps: 5_000, reflected_radiance_bps: 4_001 },
            ],
            measured_luminance_bps: 4_001,
            measured_blue_channel_bps: 2_001,
        },
        IlluminantSample {
            illuminant: IlluminantSpdKind::WhiteLed4000K,
            bands: vec![
                BandRadianceSample { wavelength_nm: 450, incident_radiance_bps: 9_500, surface_reflectance_bps: 5_000, reflected_radiance_bps: 4_002 },
                BandRadianceSample { wavelength_nm: 589, incident_radiance_bps: 9_500, surface_reflectance_bps: 5_000, reflected_radiance_bps: 4_002 },
            ],
            measured_luminance_bps: 4_002,
            measured_blue_channel_bps: 2_002,
        },
    ];
    let jv = evaluate_illuminant_sweep(&jitter, false);
    assert!(!jv.illuminant_chromatic_response_passed);
    assert!(jv.failed_reasons.iter().any(|r| r == "constant_chromatic_response_across_distinct_spds"));

    // 3. Unbounded measured_luminance_bps / measured_blue_channel_bps / incident_radiance_bps fail non-emissive.
    jitter[0].measured_luminance_bps = BPS_ONE + 1;
    jitter[1].measured_blue_channel_bps = BPS_ONE + 1;
    jitter[2].bands[0].incident_radiance_bps = BPS_ONE + 1;
    let over = evaluate_illuminant_sweep(&jitter, false);
    assert!(!over.mueller_passivity_passed && !over.illuminant_chromatic_response_passed);
    assert!(over.failed_reasons.iter().any(|r| r.starts_with("measured_luminance_exceeds_passive_bound")));
    assert!(over.failed_reasons.iter().any(|r| r.starts_with("measured_blue_exceeds_passive_bound")));
    assert!(over.failed_reasons.iter().any(|r| r.starts_with("band_incident_exceeds_bps_bound")));

    // 4. R = 0 cannot reflect 500 bps fake exitance under non-emissive mode.
    let mut zero_r = blue_hull_sweep(120, 310);
    zero_r[2].bands[1].surface_reflectance_bps = 0;
    zero_r[2].bands[1].reflected_radiance_bps = 500;
    let zr_v = evaluate_illuminant_sweep(&zero_r, false);
    assert!(!zr_v.illuminant_chromatic_response_passed);
    assert!(zr_v.failed_reasons.iter().any(|r| r == "band_exitance_exceeds_reflectance:NarrowBandSodium589nm:589nm"));

    // 5. declared_emissive=true still enforces >= 3 distinct SPDs, reflective exitance, and sodium blue check.
    let two_em = evaluate_illuminant_sweep(&blue_hull_sweep(120, 310)[..2], true);
    assert!(!two_em.illuminant_chromatic_response_passed);
    assert!(two_em.failed_reasons.iter().any(|r| r == "insufficient_distinct_illuminants"));

    let mut em_spoof = blue_hull_sweep(7_800, 310);
    em_spoof[2].bands[1].reflected_radiance_bps = 5_000; // R(589)=450, reflected <= incident
    let em_v = evaluate_illuminant_sweep(&em_spoof, true);
    assert!(!em_v.illuminant_chromatic_response_passed);
    assert!(em_v.failed_reasons.iter().any(|r| r == "band_exitance_exceeds_reflectance:NarrowBandSodium589nm:589nm"));
    assert!(em_v.failed_reasons.iter().any(|r| r == "sodium_589nm_blue_channel_too_bright"));
}

#[test]
fn w6_ssa_02_zero_illuminant_sweep_count_fails_verification_and_triggers_rule_26b() {
    let zero_sweep = sealed_bundle(
        GravityRegime::LunarLowG,
        1_620,
        0,
        18,
        0,
        true,
        true,
        true,
        true,
        true,
        true,
    );
    let ai_v = evaluate_space_spectral_audit(ActorKind::ModelProcessAgent, &zero_sweep).unwrap();
    assert!(!ai_v.passed);
    assert!(ai_v.eligible_award_code.is_none());
    assert_eq!(ai_v.eligible_award_bonus_pts, 0);
    assert_eq!(ai_v.rules_triggered, vec!["Rule 26b"]);
    assert_eq!(ai_v.violations, vec![SlashViolationClass::ShaderBypass]);

    let human_v = evaluate_space_spectral_audit(ActorKind::NaturalPerson, &zero_sweep).unwrap();
    assert!(!human_v.passed);
    assert!(human_v.eligible_award_code.is_none());
    assert!(human_v.rules_triggered.is_empty());
    assert!(human_v.violations.is_empty());
    assert!(!human_v.coaching_hints.is_empty());
}

#[test]
fn pol3_sodium_broadband_blue_and_identical_incident_signatures_fail_closed() {
    // 1. Broadband blue incident radiance fabricated on NarrowBandSodium589nm fails (even if emissive).
    let mut blue_sodium = blue_hull_sweep(120, 310);
    blue_sodium[2].bands[0].incident_radiance_bps = 4_000; // 4000 / 14000 > 500 bps share
    blue_sodium[2].bands[0].reflected_radiance_bps = 2_560;
    for emissive in [false, true] {
        let v = evaluate_illuminant_sweep(&blue_sodium, emissive);
        assert!(!v.illuminant_chromatic_response_passed);
        assert!(v.failed_reasons.iter().any(|r| r == "sodium_589nm_fabricated_blue_incident"));
    }

    // 2. Identical incident signatures across >= 3 distinct SPDs fail even if outputs vary.
    let shared_bands = vec![
        BandRadianceSample {
            wavelength_nm: 450,
            incident_radiance_bps: 8_000,
            surface_reflectance_bps: 5_000,
            reflected_radiance_bps: 4_000,
        },
        BandRadianceSample {
            wavelength_nm: 589,
            incident_radiance_bps: 8_000,
            surface_reflectance_bps: 5_000,
            reflected_radiance_bps: 4_000,
        },
    ];
    let cloned_sigs = vec![
        IlluminantSample {
            illuminant: IlluminantSpdKind::SolarAM0_5778K,
            bands: shared_bands.clone(),
            measured_luminance_bps: 4_000,
            measured_blue_channel_bps: 4_000,
        },
        IlluminantSample {
            illuminant: IlluminantSpdKind::DaylightD65,
            bands: shared_bands.clone(),
            measured_luminance_bps: 3_000,
            measured_blue_channel_bps: 3_000,
        },
        IlluminantSample {
            illuminant: IlluminantSpdKind::WhiteLed4000K,
            bands: shared_bands,
            measured_luminance_bps: 2_000,
            measured_blue_channel_bps: 2_000,
        },
    ];
    for emissive in [false, true] {
        let v = evaluate_illuminant_sweep(&cloned_sigs, emissive);
        assert!(!v.illuminant_chromatic_response_passed);
        assert!(
            v.failed_reasons
                .iter()
                .any(|r| r == "identical_incident_signatures_across_distinct_spds")
        );
    }
}
