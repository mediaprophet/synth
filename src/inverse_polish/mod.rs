// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Inverse Semantic Polish (`∂Loss/∂aura`) and coupled world-model step gradients
//! (`∂State/∂Action` over `.emf`/`.m64`/`.10d` micro-simulations).

pub mod loss_moments;
pub mod vibe_delta_emit;

pub use loss_moments::{
    evaluate_moments, finite_diff_loss_grad, finite_diff_state_action_jacobian,
    jacobian_state_wrt_action, loss_and_vjp, step_coupled_sim, verify_loss_grad_parity,
    AppearanceGoal, CoupledSimAction, CoupledSimState, MomentWeights, PolishError, RadianceMoments,
    SimStepParams, SurfaceGrad, SurfaceState, DEFAULT_INCIDENT_IRRADIANCE_WM2, PARAM_NAMES,
    STEFAN_BOLTZMANN_SIGMA, WATER_IOR,
};
pub use vibe_delta_emit::{
    run_projected_polish, verify_emitted_bundle, AuraGradientDelta, DcProvAttribution,
    EmittedVibeAuraBundle, PolishConfig,
};

/// End-to-end Inverse Semantic Polish entrypoint verifying VJP integrity and emitting a
/// DC/PROV-sealed VibeScript `aura` delta bundle.
pub fn run_inverse_polish(
    initial: &SurfaceState,
    goal: &AppearanceGoal,
    cfg: &PolishConfig,
) -> Result<EmittedVibeAuraBundle, PolishError> {
    let bundle = run_projected_polish(initial, goal, cfg)?;
    verify_emitted_bundle(&bundle)?;
    Ok(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_attr() -> DcProvAttribution {
        DcProvAttribution {
            title: "Wet Basalt Inverse Polish".into(),
            creator: "Timothy Charles Holborn".into(),
            license: "CC-BY-NC-ND-4.0".into(),
            was_attributed_to: "urn:qualia:agent:synth-inverse-polish".into(),
            was_generated_by: "urn:qualia:activity:ns-wp6-polish".into(),
            generated_at_time: "2026-12-31T09:00:00Z".into(),
        }
    }

    #[test]
    fn analytic_vjp_matches_central_finite_differences_across_regimes() {
        let goal = AppearanceGoal::from_natural_language(
            "wet dark basalt rock, glossy, cool shadow",
            DEFAULT_INCIDENT_IRRADIANCE_WM2,
        )
        .unwrap();
        let states = [
            SurfaceState { albedo: 0.45, roughness: 0.65, moisture: 0.25, ior: 1.50, temperature_k: 300.0 },
            SurfaceState { albedo: 0.12, roughness: 0.20, moisture: 0.80, ior: 1.65, temperature_k: 282.0 },
            SurfaceState { albedo: 0.82, roughness: 0.90, moisture: 0.05, ior: 1.38, temperature_k: 318.0 },
        ];
        for s in states {
            let worst_rel = verify_loss_grad_parity(&s, &goal, 1.0e-6, 1.0e-4).unwrap();
            assert!(worst_rel < 1.0e-4, "expected rel_err < 1e-4, got {worst_rel}");
        }
    }

    #[test]
    fn coupled_sim_state_action_jacobian_matches_finite_differences() {
        let state = CoupledSimState {
            emf_irradiance: 750.0,
            m64_moisture: 0.42,
            m64_temperature_k: 298.0,
            holo10d_strain: 0.002,
        };
        let action = CoupledSimAction {
            d_irradiance: 120.0,
            d_irrigation: 0.15,
            d_thermal_load_w: 85.0,
            d_mechanical_impulse: 4.5,
        };
        let params = SimStepParams::default();
        let analytic = jacobian_state_wrt_action(&state, &action, &params).unwrap();
        let fd = finite_diff_state_action_jacobian(&state, &action, &params, 1.0e-4).unwrap();
        for row in 0..4 {
            for col in 0..4 {
                let a = analytic[row][col];
                let f = fd[row][col];
                let rel = (a - f).abs() / a.abs().max(f.abs()).max(1.0e-8);
                assert!(rel < 1.0e-4, "J[{row}][{col}] mismatch: analytic={a}, fd={f}, rel={rel}");
            }
        }
    }

    #[test]
    fn natural_language_polish_converges_and_seals_dc_prov_bundle() {
        let initial = SurfaceState {
            albedo: 0.55,
            roughness: 0.78,
            moisture: 0.05,
            ior: 1.45,
            temperature_k: 312.0,
        };
        let goal = AppearanceGoal::from_natural_language(
            "wet dark basalt rock, glossy, cool shadow",
            DEFAULT_INCIDENT_IRRADIANCE_WM2,
        )
        .unwrap();
        let cfg = PolishConfig {
            selector: "?rock a geo:Basalt".into(),
            learning_rate: 0.25,
            max_steps: 250,
            tolerance: 1.0e-4,
            attribution: sample_attr(),
        };
        let bundle = run_inverse_polish(&initial, &goal, &cfg).unwrap();
        assert!(bundle.final_loss < bundle.initial_loss * 0.05, "loss did not drop sharply: {} -> {}", bundle.initial_loss, bundle.final_loss);
        assert!(!bundle.deltas.is_empty());
        assert!(bundle.final_state.moisture > initial.moisture);
        assert!(bundle.final_state.roughness < initial.roughness);
        assert!(bundle.final_state.albedo <= 1.0 && bundle.final_state.ior >= 1.0);
        assert!(bundle.vibe_script.contains("// dcterms:license: CC-BY-NC-ND-4.0"));
        assert!(bundle.vibe_script.contains("// prov:digest: sha256:"));
        assert!(bundle.vibe_script.contains("// prov:sourceDigest: sha256:"));
        verify_emitted_bundle(&bundle).unwrap();

        // Tampering the emitted body must fail closed.
        let mut tampered = bundle;
        tampered.vibe_script.push_str("// rogue injection\n");
        assert!(matches!(verify_emitted_bundle(&tampered), Err(PolishError::DigestMismatch { .. })));
    }

    #[test]
    fn fails_closed_on_non_finite_out_of_domain_and_injection_inputs() {
        let valid_state = SurfaceState { albedo: 0.4, roughness: 0.5, moisture: 0.2, ior: 1.5, temperature_k: 295.0 };
        let valid_goal = AppearanceGoal::from_natural_language("dry matte sandstone", 900.0).unwrap();

        for bad in [
            SurfaceState { albedo: f64::NAN, ..valid_state },
            SurfaceState { roughness: f64::INFINITY, ..valid_state },
            SurfaceState { albedo: 1.25, ..valid_state },
            SurfaceState { albedo: -0.05, ..valid_state },
            SurfaceState { moisture: 1.01, ..valid_state },
            SurfaceState { ior: 0.95, ..valid_state },
            SurfaceState { temperature_k: -10.0, ..valid_state },
        ] {
            assert!(loss_and_vjp(&bad, &valid_goal).is_err());
        }

        assert!(AppearanceGoal::from_natural_language("", 1000.0).is_err());
        assert!(AppearanceGoal::from_natural_language("xyzzy", 1000.0).is_err());
        assert!(AppearanceGoal::from_natural_language("wet", -100.0).is_err());
        assert!(AppearanceGoal::from_natural_language("wet luminance=-0.5", 1000.0).is_err());
        assert!(AppearanceGoal::from_natural_language("wet specular=1.5", 1000.0).is_err());
        assert!(AppearanceGoal::from_natural_language("wet temp=NaN", 1000.0).is_err());

        for bad_sel in ["rock\n// injected", "rock /* evil */", "rock { x = 1; }", "rock\u{2028}break"] {
            let cfg = PolishConfig {
                selector: bad_sel.into(),
                learning_rate: 0.1,
                max_steps: 10,
                tolerance: 1e-4,
                attribution: sample_attr(),
            };
            assert!(run_inverse_polish(&valid_state, &valid_goal, &cfg).is_err(), "selector should fail: {bad_sel}");
        }

        let mut bad_attr = sample_attr();
        bad_attr.title = "safe */ injection".into();
        let cfg_inj = PolishConfig { selector: "rock".into(), learning_rate: 0.1, max_steps: 10, tolerance: 1e-4, attribution: bad_attr };
        assert!(matches!(run_inverse_polish(&valid_state, &valid_goal, &cfg_inj), Err(PolishError::InjectionDetected { .. })));

        let mut bad_ts = sample_attr();
        bad_ts.generated_at_time = "2026-02-30T12:00:00Z".into();
        let cfg_ts = PolishConfig { selector: "rock".into(), learning_rate: 0.1, max_steps: 10, tolerance: 1e-4, attribution: bad_ts };
        assert!(matches!(run_inverse_polish(&valid_state, &valid_goal, &cfg_ts), Err(PolishError::InvalidTimestamp { .. })));
    }

    #[test]
    fn rejects_bidi_cf_non_finite_bundle_fields_body_mismatch_and_bad_suffixes() {
        let valid_state = SurfaceState { albedo: 0.55, roughness: 0.78, moisture: 0.05, ior: 1.45, temperature_k: 312.0 };
        let valid_goal = AppearanceGoal::from_natural_language("wet dark basalt temp=295K", 1000.0).unwrap();
        assert!((valid_goal.target.thermal_eq_k - 295.0).abs() < 1e-9);
        assert!(AppearanceGoal::from_natural_language("wet temp=295k", 1000.0).is_ok());

        // Unit suffix rejection on non-temp keys and repeated K suffixes
        for bad_prompt in ["wet irradiance=1k", "wet luminance=0.5k", "wet specular=0.5K", "wet temp=300KKK"] {
            assert!(AppearanceGoal::from_natural_language(bad_prompt, 1000.0).is_err(), "should reject: {bad_prompt}");
        }

        // Bidi / invisible Cf characters rejected in header and selector
        for ch in ['\u{061C}', '\u{200B}', '\u{200F}', '\u{202A}', '\u{202E}', '\u{2066}', '\u{2069}', '\u{FEFF}'] {
            let mut attr = sample_attr();
            attr.title = format!("ok{ch}title");
            let cfg_h = PolishConfig { selector: "rock".into(), learning_rate: 0.1, max_steps: 5, tolerance: 1e-4, attribution: attr };
            assert!(matches!(run_inverse_polish(&valid_state, &valid_goal, &cfg_h), Err(PolishError::InjectionDetected { .. })));
            let cfg_s = PolishConfig { selector: format!("rock{ch}1"), learning_rate: 0.1, max_steps: 5, tolerance: 1e-4, attribution: sample_attr() };
            assert!(matches!(run_inverse_polish(&valid_state, &valid_goal, &cfg_s), Err(PolishError::InjectionDetected { .. })));
        }

        let cfg = PolishConfig { selector: "?rock a geo:Basalt".into(), learning_rate: 0.25, max_steps: 50, tolerance: 1e-4, attribution: sample_attr() };
        let good = run_inverse_polish(&valid_state, &valid_goal, &cfg).unwrap();

        // Non-finite bundle & delta fields must fail closed
        let mut nf1 = good.clone();
        nf1.initial_loss = f64::NAN;
        assert!(verify_emitted_bundle(&nf1).is_err());
        let mut nf2 = good.clone();
        nf2.final_loss = f64::INFINITY;
        assert!(verify_emitted_bundle(&nf2).is_err());
        let mut nf3 = good.clone();
        nf3.deltas[0].initial_value = f64::NAN;
        assert!(verify_emitted_bundle(&nf3).is_err());
        let mut nf4 = good.clone();
        nf4.deltas[0].gradient_final = f64::NEG_INFINITY;
        assert!(verify_emitted_bundle(&nf4).is_err());

        // Body tampered WITH recomputed matching source_sha256 must still fail deltas parity
        use sha2::{Digest, Sha256};
        let mut b = good;
        let forged_body = "select [ ?rock a geo:Basalt ] apply aura {\n  surface.albedo = 0.990000;\n}\n";
        let forged_hex = format!("{:x}", Sha256::digest(forged_body.as_bytes()));
        let marker = "// prov:sourceDigest: sha256:";
        let pos = b.vibe_script.find(marker).unwrap();
        b.vibe_script.truncate(pos);
        b.vibe_script.push_str(&format!("{marker}{forged_hex}\n\n{forged_body}"));
        b.source_sha256 = forged_hex;
        assert!(matches!(verify_emitted_bundle(&b), Err(PolishError::DigestMismatch { .. })));
    }

    #[test]
    fn r2_rejects_tampered_delta_desynced_state_duplicate_param_and_bad_initial() {
        let valid_state = SurfaceState { albedo: 0.55, roughness: 0.78, moisture: 0.05, ior: 1.45, temperature_k: 312.0 };
        let valid_goal = AppearanceGoal::from_natural_language("wet dark basalt temp=295K", 1000.0).unwrap();
        let cfg = PolishConfig { selector: "?rock a geo:Basalt".into(), learning_rate: 0.25, max_steps: 50, tolerance: 1e-4, attribution: sample_attr() };
        let good = run_inverse_polish(&valid_state, &valid_goal, &cfg).unwrap();

        // 1. Tampered delta arithmetic
        let mut t_delta = good.clone();
        t_delta.deltas[0].delta = 99_999.0;
        assert!(verify_emitted_bundle(&t_delta).is_err());

        // 2. Desynced final_state
        let mut t_state = good.clone();
        t_state.final_state.albedo = if good.final_state.albedo > 0.5 { 0.05 } else { 0.99 };
        assert!(verify_emitted_bundle(&t_state).is_err());

        // 3. Duplicate parameter entry
        let mut t_dup = good.clone();
        let dup = t_dup.deltas[0].clone();
        t_dup.deltas.push(dup);
        assert!(verify_emitted_bundle(&t_dup).is_err());

        // 4. Out-of-domain initial_value
        let mut t_init = good;
        t_init.deltas[0].initial_value = -0.5;
        assert!(verify_emitted_bundle(&t_init).is_err());
    }
}
