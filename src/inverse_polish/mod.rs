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
}
