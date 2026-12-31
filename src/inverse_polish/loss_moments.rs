// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Differentiable radiance-moment loss (`∂Loss/∂param`), natural-language goal parsing,
//! and coupled `.emf`/`.m64`/`.10d` step Jacobians (`∂State/∂Action`).

use serde::{Deserialize, Serialize};
use std::fmt;

pub const STEFAN_BOLTZMANN_SIGMA: f64 = 5.670_374_419e-8;
pub const DEFAULT_INCIDENT_IRRADIANCE_WM2: f64 = 1_000.0;
pub const WATER_IOR: f64 = 1.333;
pub const PARAM_NAMES: [&str; 5] = ["albedo", "roughness", "moisture", "ior", "temperature_k"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PolishError {
    NonFiniteInput { field: String },
    OutOfDomain { field: String, value: String, reason: String },
    EmptyGoal,
    InvalidStepConfig { detail: String },
    InjectionDetected { field: String, detail: String },
    InvalidTimestamp { detail: String },
    InvalidSelector { detail: String },
    GradientCheckFailed { param: String, analytic: String, finite_diff: String, rel_err: String },
    DigestMismatch { field: String },
}

impl fmt::Display for PolishError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { field } => write!(f, "non-finite input for `{field}`"),
            Self::OutOfDomain { field, value, reason } => write!(f, "out-of-domain `{value}` for `{field}`: {reason}"),
            Self::EmptyGoal => write!(f, "appearance goal contains no recognized physical cue or numeric target"),
            Self::InvalidStepConfig { detail } => write!(f, "invalid polish configuration: {detail}"),
            Self::InjectionDetected { field, detail } => write!(f, "injection rejected in `{field}`: {detail}"),
            Self::InvalidTimestamp { detail } => write!(f, "invalid RFC 3339 timestamp: {detail}"),
            Self::InvalidSelector { detail } => write!(f, "invalid aura selector: {detail}"),
            Self::GradientCheckFailed { param, analytic, finite_diff, rel_err } => {
                write!(f, "gradient mismatch for `{param}`: analytic={analytic}, fd={finite_diff}, rel_err={rel_err}")
            }
            Self::DigestMismatch { field } => write!(f, "SHA-256 digest mismatch for `{field}`"),
        }
    }
}

impl std::error::Error for PolishError {}

pub(crate) fn check_finite(field: &str, v: f64) -> Result<f64, PolishError> {
    if v.is_finite() { Ok(v) } else { Err(PolishError::NonFiniteInput { field: field.into() }) }
}

fn check_range(field: &str, v: f64, lo: f64, hi: f64, reason: &str) -> Result<f64, PolishError> {
    check_finite(field, v)?;
    if v < lo || v > hi {
        Err(PolishError::OutOfDomain { field: field.into(), value: format!("{v}"), reason: reason.into() })
    } else {
        Ok(v)
    }
}

/// Physically bounded surface material state edited by inverse semantic polish.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SurfaceState {
    pub albedo: f64,
    pub roughness: f64,
    pub moisture: f64,
    pub ior: f64,
    pub temperature_k: f64,
}

impl SurfaceState {
    pub fn validate(&self) -> Result<(), PolishError> {
        check_range("surface.albedo", self.albedo, 0.0, 1.0, "must be in [0.0, 1.0]")?;
        check_range("surface.roughness", self.roughness, 0.0, 1.0, "must be in [0.0, 1.0]")?;
        check_range("surface.moisture", self.moisture, 0.0, 1.0, "must be in [0.0, 1.0]")?;
        check_range("surface.ior", self.ior, 1.0, 4.0, "must be in [1.0, 4.0]")?;
        check_range("surface.temperature_k", self.temperature_k, 1.0, 5_000.0, "must be in [1.0, 5000.0]")?;
        Ok(())
    }
    pub fn to_vec(self) -> [f64; 5] { [self.albedo, self.roughness, self.moisture, self.ior, self.temperature_k] }
    pub fn from_vec_projected(v: [f64; 5]) -> Result<Self, PolishError> {
        let s = Self {
            albedo: check_finite("surface.albedo", v[0])?.clamp(0.0, 1.0),
            roughness: check_finite("surface.roughness", v[1])?.clamp(0.0, 1.0),
            moisture: check_finite("surface.moisture", v[2])?.clamp(0.0, 1.0),
            ior: check_finite("surface.ior", v[3])?.clamp(1.0, 4.0),
            temperature_k: check_finite("surface.temperature_k", v[4])?.clamp(1.0, 5_000.0),
        };
        s.validate()?;
        Ok(s)
    }
    pub fn characteristic_scale() -> [f64; 5] { [1.0, 1.0, 1.0, 1.5, 400.0] }
}

/// Analytical reverse-mode gradient `∂Loss/∂SurfaceState`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SurfaceGrad {
    pub d_albedo: f64,
    pub d_roughness: f64,
    pub d_moisture: f64,
    pub d_ior: f64,
    pub d_temperature_k: f64,
}

impl SurfaceGrad {
    pub fn to_vec(self) -> [f64; 5] {
        [self.d_albedo, self.d_roughness, self.d_moisture, self.d_ior, self.d_temperature_k]
    }
}

/// Observable radiance and thermal equilibrium moments.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RadianceMoments {
    pub mean_luminance: f64,
    pub specular_ratio: f64,
    pub thermal_eq_k: f64,
    pub incident_irradiance: f64,
}

impl RadianceMoments {
    pub fn validate(&self) -> Result<(), PolishError> {
        check_range("target.mean_luminance", self.mean_luminance, 0.0, 10.0, "must be in [0.0, 10.0]")?;
        check_range("target.specular_ratio", self.specular_ratio, 0.0, 1.0, "must be in [0.0, 1.0]")?;
        check_range("target.thermal_eq_k", self.thermal_eq_k, 1.0, 5_000.0, "must be in [1.0, 5000.0]")?;
        check_range("target.incident_irradiance", self.incident_irradiance, 1.0e-3, 1.0e6, "must be positive")?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MomentWeights {
    pub w_luminance: f64,
    pub w_specular: f64,
    pub w_thermal: f64,
}

impl Default for MomentWeights {
    fn default() -> Self { Self { w_luminance: 2.0, w_specular: 2.0, w_thermal: 1.0 } }
}

impl MomentWeights {
    pub fn validate(&self) -> Result<(), PolishError> {
        check_range("weights.w_luminance", self.w_luminance, 0.0, 1.0e4, "must be non-negative")?;
        check_range("weights.w_specular", self.w_specular, 0.0, 1.0e4, "must be non-negative")?;
        check_range("weights.w_thermal", self.w_thermal, 0.0, 1.0e4, "must be non-negative")?;
        if self.w_luminance + self.w_specular + self.w_thermal <= 0.0 {
            return Err(PolishError::InvalidStepConfig { detail: "at least one moment weight must be positive".into() });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppearanceGoal {
    pub label: String,
    pub target: RadianceMoments,
    pub weights: MomentWeights,
    pub natural_language_prompt: Option<String>,
}

const NL_CUES: &[(&str, f64, f64, f64)] = &[
    ("wet", -0.11, 0.30, -8.0), ("damp", -0.06, 0.16, -4.0), ("dry", 0.08, -0.08, 6.0),
    ("basalt", -0.12, 0.04, 5.0), ("volcanic", -0.10, 0.03, 6.0), ("sandstone", 0.14, -0.06, 8.0),
    ("limestone", 0.16, -0.04, 2.0), ("marble", 0.18, 0.22, -3.0), ("chalky", 0.20, -0.10, -2.0),
    ("dark", -0.12, 0.0, 4.0), ("bright", 0.16, 0.0, -3.0), ("glossy", 0.0, 0.32, 0.0),
    ("polished", 0.02, 0.35, 0.0), ("matte", 0.0, -0.14, 0.0), ("frosted", 0.06, -0.05, -6.0),
    ("cool", 0.0, 0.0, -12.0), ("shadow", -0.04, 0.0, -8.0), ("warm", 0.02, 0.0, 14.0),
    ("sunlit", 0.08, 0.05, 18.0),
];

impl AppearanceGoal {
    pub fn validate(&self) -> Result<(), PolishError> {
        if self.label.trim().is_empty() { return Err(PolishError::EmptyGoal); }
        self.target.validate()?;
        self.weights.validate()
    }

    /// Parse a natural-language appearance goal (with optional explicit `key=value` overrides).
    /// Fails closed on empty/unknown prompts or negative, non-finite, or out-of-domain overrides.
    pub fn from_natural_language(prompt: &str, base_irradiance: f64) -> Result<Self, PolishError> {
        check_range("base_irradiance", base_irradiance, 1.0e-3, 1.0e6, "must be positive")?;
        let trimmed = prompt.trim();
        if trimmed.is_empty() { return Err(PolishError::EmptyGoal); }
        let lower = trimmed.to_lowercase();
        let (mut lum, mut spec, mut temp_k, mut matched) = (0.28_f64, 0.18_f64, 293.15_f64, false);
        for (word, dl, ds, dt) in NL_CUES {
            if lower.split(|c: char| !c.is_alphanumeric()).any(|tok| tok == *word) {
                lum += dl;
                spec += ds;
                temp_k += dt;
                matched = true;
            }
        }
        // Clamp heuristic cue accumulation before applying strict fail-closed explicit overrides.
        lum = lum.clamp(0.03, 0.95);
        spec = spec.clamp(0.02, 0.95);
        temp_k = temp_k.clamp(250.0, 340.0);
        let mut irradiance = base_irradiance;
        for token in trimmed.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
            if let Some((k, raw_v)) = token.split_once('=') {
                let key = k.trim().to_lowercase();
                let raw_t = raw_v.trim();
                let val_str = if matches!(key.as_str(), "temp" | "temp_k" | "temperature_k") {
                    raw_t.strip_suffix('K').or_else(|| raw_t.strip_suffix('k')).unwrap_or(raw_t)
                } else {
                    raw_t
                };
                let val: f64 = val_str.parse().map_err(|_| PolishError::OutOfDomain {
                    field: key.clone(), value: raw_v.into(), reason: "expected finite number".into(),
                })?;
                check_finite(&key, val)?;
                match key.as_str() {
                    "luminance" | "lum" => lum = val,
                    "specular" | "spec" => spec = val,
                    "temp" | "temp_k" | "temperature_k" => temp_k = val,
                    "irradiance" => irradiance = val,
                    other => return Err(PolishError::OutOfDomain {
                        field: other.into(), value: raw_v.into(), reason: "unknown target key".into(),
                    }),
                }
                matched = true;
            }
        }
        if !matched { return Err(PolishError::EmptyGoal); }
        check_range("target.mean_luminance", lum, 0.0, 10.0, "must be non-negative")?;
        check_range("target.specular_ratio", spec, 0.0, 1.0, "must be in [0.0, 1.0]")?;
        check_range("target.incident_irradiance", irradiance, 1.0e-3, 1.0e6, "must be positive")?;
        let target = RadianceMoments {
            mean_luminance: lum * (irradiance / DEFAULT_INCIDENT_IRRADIANCE_WM2),
            specular_ratio: spec,
            thermal_eq_k: temp_k,
            incident_irradiance: irradiance,
        };
        let goal = Self {
            label: format!("nl:{}", trimmed.chars().take(48).collect::<String>()),
            target,
            weights: MomentWeights::default(),
            natural_language_prompt: Some(trimmed.into()),
        };
        goal.validate()?;
        Ok(goal)
    }
}

struct ForwardTape {
    darken: f64, n_eff: f64, f_frac: f64, r0: f64, diff_refl: f64,
    om_r: f64, spec_gloss: f64, coat_w: f64, spec_lobe: f64, denom: f64,
    q_raw: f64, q_net: f64, t_rad: f64, irr_scale: f64,
    moments: RadianceMoments,
}

fn forward_tape(state: &SurfaceState, irr: f64) -> Result<ForwardTape, PolishError> {
    state.validate()?;
    check_range("incident_irradiance", irr, 1.0e-3, 1.0e6, "must be positive")?;
    let (a, r, m, n, t) = (state.albedo, state.roughness, state.moisture, state.ior, state.temperature_k);
    let darken = 1.0 - 0.55 * m;
    let n_eff = n * (1.0 - 0.35 * m) + WATER_IOR * (0.35 * m);
    let f_frac = (n_eff - 1.0) / (n_eff + 1.0);
    let r0 = f_frac * f_frac;
    let rough_eff = r * (1.0 - 0.65 * m);
    let diff_refl = a * darken * (1.0 - r0);
    let om_r = 1.0 - rough_eff;
    let spec_gloss = om_r * om_r;
    let coat_w = 0.3 + 0.7 * m;
    let spec_lobe = r0 + (1.0 - r0) * 0.25 * spec_gloss * coat_w;
    let denom = diff_refl + spec_lobe + 1.0e-6;
    let irr_scale = irr / DEFAULT_INCIDENT_IRRADIANCE_WM2;
    let mean_luminance = (diff_refl + 0.5 * spec_lobe) * irr_scale;
    let specular_ratio = spec_lobe / denom;
    let alpha_abs = 0.05 + 0.90 * (1.0 - (diff_refl + 0.5 * r0));
    let q_raw = 260.0 + alpha_abs * 0.35 * irr - 120.0 * m * (t / 300.0);
    let q_net = if q_raw > 1.0 { q_raw } else { 1.0 };
    let t_rad = (q_net / (0.92 * STEFAN_BOLTZMANN_SIGMA)).powf(0.25);
    let thermal_eq_k = 0.25 * t + 0.75 * t_rad;
    let moments = RadianceMoments { mean_luminance, specular_ratio, thermal_eq_k, incident_irradiance: irr };
    check_finite("moments.mean_luminance", mean_luminance)?;
    check_finite("moments.specular_ratio", specular_ratio)?;
    check_finite("moments.thermal_eq_k", thermal_eq_k)?;
    Ok(ForwardTape { darken, n_eff, f_frac, r0, diff_refl, om_r, spec_gloss, coat_w, spec_lobe, denom, q_raw, q_net, t_rad, irr_scale, moments })
}

/// Forward coupled radiance-and-thermal moment model.
pub fn evaluate_moments(state: &SurfaceState, incident_irradiance: f64) -> Result<RadianceMoments, PolishError> {
    Ok(forward_tape(state, incident_irradiance)?.moments)
}

/// Evaluate scalar radiance-moment loss and its exact reverse-mode analytical VJP (`∂Loss/∂state`).
pub fn loss_and_vjp(state: &SurfaceState, goal: &AppearanceGoal) -> Result<(f64, SurfaceGrad), PolishError> {
    goal.validate()?;
    let irr = goal.target.incident_irradiance;
    let ft = forward_tape(state, irr)?;
    let (r, m, n, t) = (state.roughness, state.moisture, state.ior, state.temperature_k);
    let el = ft.moments.mean_luminance - goal.target.mean_luminance;
    let es = ft.moments.specular_ratio - goal.target.specular_ratio;
    let et = (ft.moments.thermal_eq_k - goal.target.thermal_eq_k) / 100.0;
    let loss = 0.5 * (goal.weights.w_luminance * el * el + goal.weights.w_specular * es * es + goal.weights.w_thermal * et * et);

    let (adj_l, adj_s, adj_th) = (goal.weights.w_luminance * el, goal.weights.w_specular * es, goal.weights.w_thermal * et * 0.01);
    let mut adj_t = 0.25 * adj_th;
    let adj_q_net = if ft.q_raw > 1.0 { 0.75 * adj_th * 0.25 * (ft.t_rad / ft.q_net) } else { 0.0 };
    let mut adj_m = (-adj_q_net) * 120.0 * (t / 300.0);
    adj_t += (-adj_q_net) * 120.0 * (m / 300.0);
    let adj_alpha = adj_q_net * 0.35 * irr;
    let adj_diff = adj_alpha * (-0.90) + adj_l * ft.irr_scale + adj_s * (-ft.spec_lobe) / (ft.denom * ft.denom);
    let mut adj_r0 = adj_alpha * (-0.45);
    let adj_spec = adj_l * 0.5 * ft.irr_scale + adj_s * (ft.diff_refl + 1.0e-6) / (ft.denom * ft.denom);
    adj_r0 += adj_spec * (1.0 - 0.25 * ft.spec_gloss * ft.coat_w);
    adj_m += adj_spec * (1.0 - ft.r0) * 0.25 * ft.spec_gloss * 0.7;
    let adj_rough_eff = adj_spec * (1.0 - ft.r0) * 0.25 * ft.coat_w * (-2.0 * ft.om_r);
    let adj_r = adj_rough_eff * (1.0 - 0.65 * m);
    adj_m += adj_rough_eff * (-0.65 * r);
    let adj_a = adj_diff * ft.darken * (1.0 - ft.r0);
    adj_r0 += adj_diff * (-state.albedo * ft.darken);
    adj_m += adj_diff * state.albedo * (1.0 - ft.r0) * (-0.55);
    let np1 = ft.n_eff + 1.0;
    let adj_n_eff = adj_r0 * (2.0 * ft.f_frac) * (2.0 / (np1 * np1));
    adj_m += adj_n_eff * (0.35 * (WATER_IOR - n));
    Ok((loss, SurfaceGrad { d_albedo: adj_a, d_roughness: adj_r, d_moisture: adj_m, d_ior: adj_n_eff * (1.0 - 0.35 * m), d_temperature_k: adj_t }))
}

/// Central finite-difference gradient check over [`evaluate_moments`].
pub fn finite_diff_loss_grad(state: &SurfaceState, goal: &AppearanceGoal, eps: f64) -> Result<SurfaceGrad, PolishError> {
    check_range("eps", eps, 1.0e-9, 1.0e-2, "must be in [1e-9, 1e-2]")?;
    state.validate()?;
    goal.validate()?;
    let loss_fn = |s: &SurfaceState| -> Result<f64, PolishError> {
        let m = evaluate_moments(s, goal.target.incident_irradiance)?;
        let (el, es, et) = (m.mean_luminance - goal.target.mean_luminance, m.specular_ratio - goal.target.specular_ratio, (m.thermal_eq_k - goal.target.thermal_eq_k) / 100.0);
        Ok(0.5 * (goal.weights.w_luminance * el * el + goal.weights.w_specular * es * es + goal.weights.w_thermal * et * et))
    };
    let (base, scales) = (state.to_vec(), [1.0, 1.0, 1.0, 1.0, 100.0]);
    let mut g = [0.0_f64; 5];
    for i in 0..5 {
        let h = eps * scales[i];
        let (mut p, mut n) = (base, base);
        p[i] += h;
        n[i] -= h;
        let sp = SurfaceState { albedo: p[0], roughness: p[1], moisture: p[2], ior: p[3], temperature_k: p[4] };
        let sn = SurfaceState { albedo: n[0], roughness: n[1], moisture: n[2], ior: n[3], temperature_k: n[4] };
        g[i] = (loss_fn(&sp)? - loss_fn(&sn)?) / (2.0 * h);
    }
    Ok(SurfaceGrad { d_albedo: g[0], d_roughness: g[1], d_moisture: g[2], d_ior: g[3], d_temperature_k: g[4] })
}

/// Verify analytical VJP parity against central finite differences.
pub fn verify_loss_grad_parity(state: &SurfaceState, goal: &AppearanceGoal, eps: f64, max_rel_err: f64) -> Result<f64, PolishError> {
    let (_, analytic) = loss_and_vjp(state, goal)?;
    let fd = finite_diff_loss_grad(state, goal, eps)?;
    let mut worst = 0.0_f64;
    for (i, (&a, &f)) in analytic.to_vec().iter().zip(fd.to_vec().iter()).enumerate() {
        let rel = (a - f).abs() / a.abs().max(f.abs()).max(1.0e-8);
        worst = worst.max(rel);
        if rel > max_rel_err {
            return Err(PolishError::GradientCheckFailed {
                param: PARAM_NAMES[i].into(), analytic: format!("{a:.8e}"), finite_diff: format!("{f:.8e}"), rel_err: format!("{rel:.8e}"),
            });
        }
    }
    Ok(worst)
}

/// Coupled `.emf` / `.m64` / `.10d` micro-simulation state (`∂State/∂Action`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CoupledSimState {
    pub emf_irradiance: f64,
    pub m64_moisture: f64,
    pub m64_temperature_k: f64,
    pub holo10d_strain: f64,
}

impl CoupledSimState {
    pub fn validate(&self) -> Result<(), PolishError> {
        check_range("sim.emf_irradiance", self.emf_irradiance, 0.0, 1.0e6, "must be non-negative")?;
        check_range("sim.m64_moisture", self.m64_moisture, 0.0, 1.0, "must be in [0.0, 1.0]")?;
        check_range("sim.m64_temperature_k", self.m64_temperature_k, 1.0, 5_000.0, "must be in [1.0, 5000.0]")?;
        check_range("sim.holo10d_strain", self.holo10d_strain, -1.0, 1.0, "must be in [-1.0, 1.0]")?;
        Ok(())
    }
    pub fn to_vec(self) -> [f64; 4] { [self.emf_irradiance, self.m64_moisture, self.m64_temperature_k, self.holo10d_strain] }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CoupledSimAction {
    pub d_irradiance: f64,
    pub d_irrigation: f64,
    pub d_thermal_load_w: f64,
    pub d_mechanical_impulse: f64,
}

impl CoupledSimAction {
    pub fn validate(&self) -> Result<(), PolishError> {
        check_finite("action.d_irradiance", self.d_irradiance)?;
        check_finite("action.d_irrigation", self.d_irrigation)?;
        check_finite("action.d_thermal_load_w", self.d_thermal_load_w)?;
        check_finite("action.d_mechanical_impulse", self.d_mechanical_impulse)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SimStepParams {
    pub dt_s: f64,
    pub heat_capacity_j_per_k: f64,
    pub evap_coeff: f64,
    pub strain_stiffness: f64,
    pub strain_damping: f64,
    pub thermal_expansion_coeff: f64,
}

impl Default for SimStepParams {
    fn default() -> Self {
        Self { dt_s: 0.1, heat_capacity_j_per_k: 450.0, evap_coeff: 0.002, strain_stiffness: 120.0, strain_damping: 0.85, thermal_expansion_coeff: 1.2e-5 }
    }
}

impl SimStepParams {
    pub fn validate(&self) -> Result<(), PolishError> {
        check_range("params.dt_s", self.dt_s, 1.0e-6, 100.0, "must be positive")?;
        check_range("params.heat_capacity_j_per_k", self.heat_capacity_j_per_k, 1.0e-3, 1.0e9, "must be positive")?;
        check_range("params.evap_coeff", self.evap_coeff, 0.0, 10.0, "must be non-negative")?;
        check_range("params.strain_stiffness", self.strain_stiffness, 1.0e-3, 1.0e9, "must be positive")?;
        check_range("params.strain_damping", self.strain_damping, 0.0, 1.0, "must be in [0.0, 1.0]")?;
        check_range("params.thermal_expansion_coeff", self.thermal_expansion_coeff, 0.0, 1.0, "must be non-negative")?;
        Ok(())
    }
}

/// Advance the coupled `.emf`/`.m64`/`.10d` micro-simulation by one differentiable step.
pub fn step_coupled_sim(state: &CoupledSimState, action: &CoupledSimAction, params: &SimStepParams) -> Result<CoupledSimState, PolishError> {
    state.validate()?;
    action.validate()?;
    params.validate()?;
    let dt = params.dt_s;
    let next_irr = state.emf_irradiance + dt * action.d_irradiance;
    let evap_rate = params.evap_coeff * (state.m64_temperature_k / 300.0) * (1.0 + 0.001 * next_irr);
    let next_m = state.m64_moisture + dt * (action.d_irrigation - evap_rate * state.m64_moisture);
    let rad_loss = 0.85 * STEFAN_BOLTZMANN_SIGMA * (state.m64_temperature_k.powi(4) - 290.0_f64.powi(4));
    let next_t = state.m64_temperature_k + (dt / params.heat_capacity_j_per_k) * (0.65 * next_irr + action.d_thermal_load_w - rad_loss - 220.0 * next_m);
    let eff_stiffness = params.strain_stiffness * (1.0 - 0.30 * next_m);
    let next_strain = state.holo10d_strain * params.strain_damping + dt * (action.d_mechanical_impulse / eff_stiffness) + params.thermal_expansion_coeff * (next_t - state.m64_temperature_k);
    let next = CoupledSimState { emf_irradiance: next_irr, m64_moisture: next_m, m64_temperature_k: next_t, holo10d_strain: next_strain };
    next.validate()?;
    Ok(next)
}

/// Exact analytical `4×4` step Jacobian `J[row][col] = ∂State_{t+1}[row] / ∂Action_t[col]`.
pub fn jacobian_state_wrt_action(state: &CoupledSimState, action: &CoupledSimAction, params: &SimStepParams) -> Result<[[f64; 4]; 4], PolishError> {
    let next = step_coupled_sim(state, action, params)?;
    let dt = params.dt_s;
    let eff_stiffness = params.strain_stiffness * (1.0 - 0.30 * next.m64_moisture);
    let k_heat = dt / params.heat_capacity_j_per_k;
    let d_m_da0 = -dt * state.m64_moisture * params.evap_coeff * (state.m64_temperature_k / 300.0) * 0.001 * dt;
    let d_t_da0 = k_heat * (0.65 * dt - 220.0 * d_m_da0);
    let d_t_da1 = k_heat * (-220.0 * dt);
    let d_mech_dm = dt * action.d_mechanical_impulse * (0.30 * params.strain_stiffness) / (eff_stiffness * eff_stiffness);
    Ok([
        [dt, 0.0, 0.0, 0.0],
        [d_m_da0, dt, 0.0, 0.0],
        [d_t_da0, d_t_da1, k_heat, 0.0],
        [d_mech_dm * d_m_da0 + params.thermal_expansion_coeff * d_t_da0, d_mech_dm * dt + params.thermal_expansion_coeff * d_t_da1, params.thermal_expansion_coeff * k_heat, dt / eff_stiffness],
    ])
}

/// Central finite-difference verification of `∂State/∂Action`.
pub fn finite_diff_state_action_jacobian(state: &CoupledSimState, action: &CoupledSimAction, params: &SimStepParams, eps: f64) -> Result<[[f64; 4]; 4], PolishError> {
    check_range("eps", eps, 1.0e-9, 1.0e-2, "must be in [1e-9, 1e-2]")?;
    let mut jac = [[0.0_f64; 4]; 4];
    for col in 0..4usize {
        let (mut ap, mut an) = (*action, *action);
        match col {
            0 => { ap.d_irradiance += eps; an.d_irradiance -= eps; }
            1 => { ap.d_irrigation += eps; an.d_irrigation -= eps; }
            2 => { ap.d_thermal_load_w += eps; an.d_thermal_load_w -= eps; }
            _ => { ap.d_mechanical_impulse += eps; an.d_mechanical_impulse -= eps; }
        }
        let (sp, sn) = (step_coupled_sim(state, &ap, params)?.to_vec(), step_coupled_sim(state, &an, params)?.to_vec());
        for (row, jac_row) in jac.iter_mut().enumerate() {
            jac_row[col] = (sp[row] - sn[row]) / (2.0 * eps);
        }
    }
    Ok(jac)
}
