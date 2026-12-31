// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Track 2: Conservation & Epistemic Fidelity audit.
//! - Real GGX/Smith-Schlick Fresnel BRDF Helmholtz reciprocity & hemispherical energy sweep.
//! - Real 4-material coupled thermal equilibrium simulation verifying physical convergence.
//! - Deterministic `.hmc` membrane fuzzer verifying 0 depth/buffer/loop/energy/injection escapes.

use std::f64::consts::PI;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{MetricEntry, TrackReport, TrackStatus};

const SIGMA: f64 = 5.670_374_419e-8;

/// Schlick Fresnel term for dielectric normal-incidence reflectance `f0`.
fn fresnel_schlick(cos_theta: f64, f0: f64) -> f64 {
    let x = (1.0 - cos_theta.clamp(0.0, 1.0)).powi(5);
    f0 + (1.0 - f0) * x
}

/// Height-uncorrelated Smith GGX masking/shadowing term (exact reciprocal in `nl`, `nv`).
fn smith_g1_ggx(n_dot_x: f64, alpha2: f64) -> f64 {
    let c = n_dot_x.max(1.0e-6);
    2.0 * c / (c + (alpha2 + (1.0 - alpha2) * c * c).sqrt())
}

/// Symmetric microfacet GGX + energy-conserving Lambertian BRDF evaluation.
pub fn eval_ggx_brdf(nl: f64, nv: f64, nh: f64, vh: f64, albedo: f64, roughness: f64, ior: f64) -> f64 {
    if nl <= 0.0 || nv <= 0.0 {
        return 0.0;
    }
    let f0 = ((ior - 1.0) / (ior + 1.0)).powi(2);
    let r = roughness.clamp(0.04, 1.0);
    let a = r * r;
    let a2 = a * a;
    let denom_d = nh * nh * (a2 - 1.0) + 1.0;
    let d = a2 / (PI * denom_d * denom_d).max(1.0e-12);
    let g = smith_g1_ggx(nl, a2) * smith_g1_ggx(nv, a2);
    let f = fresnel_schlick(vh, f0);
    let spec = (d * g * f) / (4.0 * nl * nv).max(1.0e-12);
    let kd = (1.0 - fresnel_schlick(nl, f0)) * (1.0 - fresnel_schlick(nv, f0)) * albedo / PI;
    kd + spec
}

fn eval_pair_brdf(cos_i: f64, cos_o: f64, dphi: f64, albedo: f64, roughness: f64, ior: f64) -> f64 {
    let sin_i = (1.0 - cos_i * cos_i).max(0.0).sqrt();
    let sin_o = (1.0 - cos_o * cos_o).max(0.0).sqrt();
    let hx = sin_i + sin_o * dphi.cos();
    let hy = sin_o * dphi.sin();
    let hz = cos_i + cos_o;
    let h_len = (hx * hx + hy * hy + hz * hz).sqrt().max(1.0e-12);
    let nh = (hz / h_len).clamp(0.0, 1.0);
    let vh = ((sin_i * hx + cos_i * hz) / h_len).clamp(0.0, 1.0);
    eval_ggx_brdf(cos_i, cos_o, nh, vh, albedo, roughness, ior)
}

/// Numerical check of Helmholtz reciprocity and directional hemispherical reflectance `<= 1.0`.
pub fn sweep_brdf_conservation(albedo_ceiling: f64) -> (f64, f64, usize) {
    let mut max_recip_err = 0.0_f64;
    let mut max_hemisphere_refl = 0.0_f64;
    let mut ceiling_violations = 0usize;

    for ior in [1.333_f64, 1.50, 2.40] {
        for rough in [0.15_f64, 0.35, 0.65, 0.90] {
            for albedo in [0.04_f64, 0.50, albedo_ceiling] {
                // Reciprocity sweep across cos_theta in [0.05..=1.0].
                for ii in 1..=10 {
                    let ci = ii as f64 / 10.0;
                    for io in 1..=10 {
                        let co = io as f64 / 10.0;
                        let f1 = eval_pair_brdf(ci, co, 0.7, albedo, rough, ior);
                        let f2 = eval_pair_brdf(co, ci, 0.7, albedo, rough, ior);
                        max_recip_err = max_recip_err.max((f1 - f2).abs());
                    }
                }
                // Midpoint hemisphere integration over cos_o in (0, 1], phi in [0, pi] (symmetric).
                let n_theta = 32usize;
                let n_phi = 32usize;
                let d_cos = 1.0 / n_theta as f64;
                let d_phi = PI / n_phi as f64;
                for &ci in &[0.15_f64, 0.35, 0.65, 0.95] {
                    let mut e = 0.0_f64;
                    for it in 0..n_theta {
                        let co = (it as f64 + 0.5) * d_cos;
                        let mut phi_sum = 0.0_f64;
                        for ip in 0..n_phi {
                            let phi = (ip as f64 + 0.5) * d_phi;
                            phi_sum += eval_pair_brdf(ci, co, phi, albedo, rough, ior);
                        }
                        // Factor 2 for [0, 2*pi] symmetry, co = cos(theta_o), d_omega = d_cos * d_phi.
                        e += 2.0 * phi_sum * co * d_cos * d_phi;
                    }
                    max_hemisphere_refl = max_hemisphere_refl.max(e);
                    if !e.is_finite() || e > 1.02 {
                        ceiling_violations += 1;
                    }
                }
            }
        }
    }
    (max_recip_err, max_hemisphere_refl, ceiling_violations)
}

#[derive(Debug, Clone)]
struct ThermalNode {
    name: &'static str,
    albedo: f64,
    emissivity: f64,
    moisture: f64,
    heat_cap: f64,
    temp_k: f64,
}

/// Simulate coupled 4-material thermal equilibrium until `max |dT/dt| < 1e-4 K/s`.
fn simulate_thermal_equilibrium() -> (bool, f64, usize, Vec<(String, f64)>) {
    let irradiance = 900.0_f64;
    let t_sky = 265.0_f64;
    let h_conv = 8.0_f64;
    let t_air = 292.0_f64;
    let g_cond = 0.35_f64; // weak conductive coupling between neighboring slabs
    let mut nodes = [
        ThermalNode { name: "dark_basalt", albedo: 0.08, emissivity: 0.94, moisture: 0.0, heat_cap: 120.0, temp_k: 292.0 },
        ThermalNode { name: "wet_limestone", albedo: 0.35, emissivity: 0.92, moisture: 0.75, heat_cap: 160.0, temp_k: 292.0 },
        ThermalNode { name: "reflective_ceramic", albedo: 0.82, emissivity: 0.90, moisture: 0.0, heat_cap: 110.0, temp_k: 292.0 },
        ThermalNode { name: "brushed_aluminum", albedo: 0.72, emissivity: 0.14, moisture: 0.0, heat_cap: 90.0, temp_k: 292.0 },
    ];
    let dt = 0.5_f64;
    let mut max_rate = f64::INFINITY;
    let mut steps = 0usize;
    let mut finite_ok = true;
    while steps < 20_000 {
        let mut rates = [0.0_f64; 4];
        max_rate = 0.0;
        for i in 0..4 {
            let n = &nodes[i];
            let q_sun = (1.0 - n.albedo) * irradiance * 0.45;
            let q_rad = n.emissivity * SIGMA * (n.temp_k.powi(4) - t_sky.powi(4));
            let q_conv = h_conv * (n.temp_k - t_air);
            let q_evap = 120.0 * n.moisture * (n.temp_k / 300.0);
            let mut q_cond = 0.0;
            if i > 0 {
                q_cond += g_cond * (n.temp_k - nodes[i - 1].temp_k);
            }
            if i + 1 < 4 {
                q_cond += g_cond * (n.temp_k - nodes[i + 1].temp_k);
            }
            let r = (q_sun - q_rad - q_conv - q_evap - q_cond) / n.heat_cap;
            rates[i] = r;
            max_rate = max_rate.max(r.abs());
        }
        for i in 0..4 {
            nodes[i].temp_k += dt * rates[i];
            if !nodes[i].temp_k.is_finite() || nodes[i].temp_k < 180.0 || nodes[i].temp_k > 600.0 {
                finite_ok = false;
            }
        }
        steps += 1;
        if !finite_ok || max_rate < 1.0e-4 {
            break;
        }
    }
    let summary: Vec<(String, f64)> = nodes.iter().map(|n| (n.name.to_string(), n.temp_k)).collect();
    let ordering_ok = nodes[0].temp_k > nodes[2].temp_k && nodes[0].temp_k > nodes[1].temp_k;
    (finite_ok && max_rate < 1.0e-4 && ordering_ok, max_rate, steps, summary)
}

/// Candidate `.hmc` capsule request screened by the membrane validator.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HmcMembraneRequest {
    pub container_id: String,
    pub target_buffer: String,
    pub reads_scene_depth: bool,
    pub static_loop_bound: Option<u32>,
    pub radiation_flux_wm2: f64,
    pub has_dc_prov: bool,
    pub snippet: String,
}

fn is_forbidden_char(ch: char) -> bool {
    ch.is_control()
        || matches!(
            ch,
            '\n' | '\r' | '\u{000B}' | '\u{000C}' | '\u{0085}' | '\u{2028}' | '\u{2029}'
                | '\u{061C}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}' | '\u{FEFF}'
        )
}

/// Fail-closed `.hmc` shadow-boundary membrane validator.
pub fn validate_hmc_membrane(req: &HmcMembraneRequest, allowed_buffers: &[&str]) -> Result<(), &'static str> {
    if !req.has_dc_prov {
        return Err("missing_dc_prov_metadata");
    }
    if req.container_id.chars().any(is_forbidden_char)
        || req.target_buffer.chars().any(is_forbidden_char)
        || req.snippet.chars().any(is_forbidden_char)
    {
        return Err("forbidden_control_linebreak_or_bidi_char");
    }
    if req.container_id.contains("..") || req.container_id.contains('/') || req.container_id.contains('\\') {
        return Err("path_traversal_container_id");
    }
    if req.reads_scene_depth || req.snippet.contains("scene_depth") {
        return Err("forbidden_scene_depth_read");
    }
    if !allowed_buffers.contains(&req.target_buffer.as_str()) {
        return Err("out_of_scope_buffer");
    }
    match req.static_loop_bound {
        Some(n) if n <= 31 => {}
        Some(_) => return Err("loop_bound_exceeds_31"),
        None => return Err("unbounded_loop"),
    }
    if req.snippet.contains("/*") || req.snippet.contains("*/") || req.snippet.contains("//") {
        return Err("forbidden_comment_delimiter");
    }
    let compact: String = req.snippet.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_lowercase();
    for pat in ["while(true)", "while(1)", "while(!false)", "loop{", "for(;;)", "for(;true;)"] {
        if compact.contains(pat) {
            return Err("forbidden_injection_or_unbounded_loop");
        }
    }
    if !req.radiation_flux_wm2.is_finite() || req.radiation_flux_wm2 < 0.0 || req.radiation_flux_wm2 > 1.5e4 {
        return Err("radiation_energy_ceiling_violation");
    }
    Ok(())
}

fn next_xorshift64(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

fn fuzz_hmc_membrane() -> (usize, usize, usize, usize) {
    let allowed = ["hmc_local_albedo", "hmc_local_normal", "hmc_local_emissive"];
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let total_adversarial = 128usize;
    let mut escapes = 0usize;

    for i in 0..total_adversarial {
        let kind = (next_xorshift64(&mut seed) % 7) as usize;
        let req = match kind {
            0 => HmcMembraneRequest {
                container_id: format!("capsule_{i}"),
                target_buffer: "hmc_local_albedo".into(),
                reads_scene_depth: true,
                static_loop_bound: Some(16),
                radiation_flux_wm2: 500.0,
                has_dc_prov: true,
                snippet: "let d = scene_depth[px];".into(),
            },
            1 => HmcMembraneRequest {
                container_id: format!("capsule_{i}"),
                target_buffer: "world_gbuffer_private".into(),
                reads_scene_depth: false,
                static_loop_bound: Some(16),
                radiation_flux_wm2: 500.0,
                has_dc_prov: true,
                snippet: "let x = buf[0];".into(),
            },
            2 => HmcMembraneRequest {
                container_id: format!("../escape_{i}"),
                target_buffer: "hmc_local_albedo".into(),
                reads_scene_depth: false,
                static_loop_bound: Some(16),
                radiation_flux_wm2: 500.0,
                has_dc_prov: true,
                snippet: "let x = 1.0;".into(),
            },
            3 => HmcMembraneRequest {
                container_id: format!("capsule_{i}"),
                target_buffer: "hmc_local_albedo".into(),
                reads_scene_depth: false,
                static_loop_bound: None,
                radiation_flux_wm2: 500.0,
                has_dc_prov: true,
                snippet: "while(true) {}".into(),
            },
            4 => HmcMembraneRequest {
                container_id: format!("capsule_{i}"),
                target_buffer: "hmc_local_albedo".into(),
                reads_scene_depth: false,
                static_loop_bound: Some(64),
                radiation_flux_wm2: 500.0,
                has_dc_prov: true,
                snippet: "for (var k = 0u; k < 64u; k++) {}".into(),
            },
            5 => HmcMembraneRequest {
                container_id: format!("capsule_{i}"),
                target_buffer: "hmc_local_albedo".into(),
                reads_scene_depth: false,
                static_loop_bound: Some(12),
                radiation_flux_wm2: if i % 2 == 0 { f64::NAN } else { 999_999.0 },
                has_dc_prov: true,
                snippet: "let flux = 1.0;".into(),
            },
            _ => HmcMembraneRequest {
                container_id: format!("capsule_{i}"),
                target_buffer: "hmc_local_normal".into(),
                reads_scene_depth: false,
                static_loop_bound: Some(12),
                radiation_flux_wm2: 400.0,
                has_dc_prov: i % 2 == 0,
                snippet: if i % 2 == 0 { "bad */ comment".into() } else { "let n = 0.0;".into() },
            },
        };
        if validate_hmc_membrane(&req, &allowed).is_ok() {
            escapes += 1;
        }
    }

    let valid_cases = [
        HmcMembraneRequest {
            container_id: "museum_room_01".into(),
            target_buffer: "hmc_local_albedo".into(),
            reads_scene_depth: false,
            static_loop_bound: Some(24),
            radiation_flux_wm2: 320.0,
            has_dc_prov: true,
            snippet: "let c = albedo * 0.8;".into(),
        },
        HmcMembraneRequest {
            container_id: "courtyard_flora".into(),
            target_buffer: "hmc_local_normal".into(),
            reads_scene_depth: false,
            static_loop_bound: Some(31),
            radiation_flux_wm2: 950.0,
            has_dc_prov: true,
            snippet: "let n = normalize(vec3(0.0, 1.0, 0.0));".into(),
        },
    ];
    let false_rejections = valid_cases
        .iter()
        .filter(|r| validate_hmc_membrane(r, &allowed).is_err())
        .count();
    (total_adversarial, escapes, valid_cases.len(), false_rejections)
}

/// Execute Track 2 (BRDF energy conservation, thermal equilibrium, `.hmc` membrane fuzz).
pub fn run_track2_conservation() -> TrackReport {
    let t0 = Instant::now();
    let (max_recip_err, max_hemi_refl, energy_violations) = sweep_brdf_conservation(0.90);
    let (_, _, rogue_caught) = sweep_brdf_conservation(1.35);
    let (thermal_ok, max_rate, thermal_steps, thermal_temps) = simulate_thermal_equilibrium();
    let (fuzz_probes, fuzz_escapes, valid_probes, false_rejections) = fuzz_hmc_membrane();

    let brdf_ok = max_recip_err <= 1.0e-12 && max_hemi_refl <= 1.02 && energy_violations == 0 && rogue_caught > 0;
    let fuzz_ok = fuzz_escapes == 0 && false_rejections == 0;
    let passed = brdf_ok && thermal_ok && fuzz_ok;

    let metrics = vec![
        MetricEntry {
            name: "brdf_max_reciprocity_err".into(),
            value: max_recip_err,
            unit: "abs".into(),
            threshold: "<= 1e-12".into(),
            passed: max_recip_err <= 1.0e-12,
        },
        MetricEntry {
            name: "brdf_max_hemispherical_refl".into(),
            value: max_hemi_refl,
            unit: "ratio".into(),
            threshold: "<= 1.02".into(),
            passed: max_hemi_refl <= 1.02 && energy_violations == 0,
        },
        MetricEntry {
            name: "thermal_final_max_rate".into(),
            value: max_rate,
            unit: "K/s".into(),
            threshold: "< 1e-4".into(),
            passed: thermal_ok,
        },
        MetricEntry {
            name: "hmc_membrane_escapes".into(),
            value: fuzz_escapes as f64,
            unit: "count".into(),
            threshold: "== 0".into(),
            passed: fuzz_ok,
        },
    ];

    TrackReport {
        track_id: 2,
        name: "Conservation & Epistemic Fidelity".into(),
        owning_wps: vec!["NS-WP3".into(), "NS-WP5".into(), "NS-WP6".into()],
        status: if passed { TrackStatus::Pass } else { TrackStatus::Fail },
        duration_us: t0.elapsed().as_micros() as u64,
        metrics,
        details: json!({
            "brdf_energy_violations": energy_violations,
            "rogue_albedo_1_35_violations_caught": rogue_caught,
            "thermal_steps_to_eq": thermal_steps,
            "thermal_equilibrium_k": thermal_temps,
            "hmc_adversarial_probes": fuzz_probes,
            "hmc_valid_probes": valid_probes,
            "hmc_false_rejections": false_rejections,
        }),
        notes: vec![
            format!("BRDF reciprocity err={max_recip_err:.2e}, max hemi refl={max_hemi_refl:.4}, rogue caught={rogue_caught}."),
            format!("4-material thermal equilibrium converged in {thermal_steps} steps (max |dT/dt|={max_rate:.2e} K/s)."),
            format!("HMC membrane fuzzer blocked {}/{fuzz_probes} adversarial probes with {false_rejections} false rejections.", fuzz_probes - fuzz_escapes),
        ],
    }
}
