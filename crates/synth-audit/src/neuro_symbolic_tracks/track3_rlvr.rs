// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Track 3: LLM Synthesis & RLVR Convergence audit.
//! - Real `.q42` mutation vs raw WGSL token-count ratio (`>= 10.0x`).
//! - Real timed 1,000-iteration deterministic Rungs 1-3 static verifier (`< 1 ms`/iter).
//! - Real GRPO and RLOO advantage convergence & zero-variance safety verification.

use std::hint::black_box;
use std::time::Instant;

use serde_json::json;

use super::track1_sol::rdna_waves_per_simd;
use super::{MetricEntry, TrackReport, TrackStatus};

/// Deterministic subword-approximating tokenizer (splits identifiers on `_` and punctuation).
pub fn count_code_tokens(src: &str) -> usize {
    let mut count = 0usize;
    let mut in_word = false;
    let mut prev_lower = false;
    for ch in src.chars() {
        if ch.is_whitespace() {
            in_word = false;
            prev_lower = false;
        } else if ch.is_ascii_alphanumeric() {
            if !in_word || (prev_lower && ch.is_ascii_uppercase()) {
                count += 1;
            }
            in_word = true;
            prev_lower = ch.is_ascii_lowercase();
        } else {
            in_word = false;
            prev_lower = false;
            if ch != '_' {
                count += 1;
            }
        }
    }
    count
}

/// Parsed VibeScript `aura` / `.q42` semantic mutation record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedAuraMutation {
    pub selector: String,
    pub bindings: Vec<String>,
    pub assignments: Vec<(String, String)>,
}

fn is_forbidden_aura_char(ch: char) -> bool {
    ch.is_control()
        || matches!(
            ch,
            '\n' | '\r' | '\u{000B}' | '\u{000C}' | '\u{0085}' | '\u{2028}' | '\u{2029}'
                | '\u{061C}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}' | '\u{FEFF}'
        )
}

fn consume_digits(b: &[u8], mut i: usize, ok: fn(&u8) -> bool) -> usize {
    while i < b.len() {
        if ok(&b[i]) { i += 1; } else if b[i] == b'_' && b.get(i + 1).is_some_and(ok) { i += 2; } else { break; }
    }
    i
}

fn consume_exp(b: &[u8], i: usize, lo: u8, hi: u8) -> Option<usize> {
    if !b.get(i).is_some_and(|&c| c == lo || c == hi) { return Some(i); }
    let mut j = i + 1;
    if matches!(b.get(j), Some(b'+' | b'-')) { j += 1; if !b.get(j).is_some_and(u8::is_ascii_digit) { return None; } }
    if b.get(j).is_some_and(u8::is_ascii_digit) { Some(consume_digits(b, j, u8::is_ascii_digit)) }
    else if j == b.len() { None } else { Some(i) }
}

fn has_valid_unit_if_numeric(val: &str) -> bool {
    let b = val.as_bytes();
    if b.is_empty() { return false; }
    let mut i = usize::from(matches!(b[0], b'+' | b'-'));
    let dot_num = b.get(i) == Some(&b'.') && b.get(i + 1).is_some_and(u8::is_ascii_digit);
    if !b.get(i).is_some_and(u8::is_ascii_digit) && !dot_num {
        return !((i > 0 || b[0] == b'.') && b.iter().all(|c| matches!(c, b'.' | b'+' | b'-')));
    }
    let end = match (b.get(i), b.get(i + 1)) {
        (Some(b'0'), Some(b'x' | b'X')) => {
            i = consume_digits(b, i + 2, u8::is_ascii_hexdigit);
            if b.get(i) == Some(&b'.') && b.get(i + 1).is_some_and(u8::is_ascii_hexdigit) { i = consume_digits(b, i + 1, u8::is_ascii_hexdigit); }
            consume_exp(b, i, b'p', b'P')
        }
        (Some(b'0'), Some(b'b' | b'B')) if matches!(b.get(i + 2), Some(b'0' | b'1')) => Some(consume_digits(b, i + 2, |c| matches!(c, b'0' | b'1'))),
        (Some(b'0'), Some(b'o' | b'O')) if matches!(b.get(i + 2), Some(b'0'..=b'7')) => Some(consume_digits(b, i + 2, |c| matches!(c, b'0'..=b'7'))),
        _ => {
            i = consume_digits(b, i, u8::is_ascii_digit);
            if b.get(i) == Some(&b'.') { i = consume_digits(b, i + 1, u8::is_ascii_digit); }
            consume_exp(b, i, b'e', b'E')
        }
    };
    end.is_some_and(|e| { let u = val[e..].trim(); !u.is_empty() && !u.starts_with(['.', '+', '-', '_']) })
}

/// Parse and validate a **template-level** `.q42` / VibeScript mutation block:
/// `select [ <selector> ] apply aura { bind = ...; <param> = <value_with_SI_unit>; ... }`.
///
/// Dialect distinction:
/// - **Template-level (this parser, Track 3):** requires explicit `bind = ...;` input
///   declarations and explicit SI/typed unit annotations on numeric parameters (`[1]`, `nm`, `px`).
/// - **Instance-level (`synth::inverse_polish::vibe_delta_emit`):** emits pre-bound
///   `surface.*` uniform deltas without a `bind` clause (bindings are fixed by the scene slot).
pub fn parse_q42_aura_mutation(src: &str) -> Result<ParsedAuraMutation, String> {
    let trimmed = src.trim();
    if trimmed.chars().any(is_forbidden_aura_char) {
        return Err("control, line-break, or bidi/Cf char forbidden in aura mutation".to_string());
    }
    if trimmed.contains("/*") || trimmed.contains("*/") || trimmed.contains("//") {
        return Err("comment delimiter forbidden in aura mutation".to_string());
    }
    let rest = trimmed
        .strip_prefix("select [")
        .ok_or_else(|| "mutation must start with `select [`".to_string())?;
    let (raw_sel, after_sel) = rest
        .split_once("] apply aura {")
        .ok_or_else(|| "missing `] apply aura {` block header".to_string())?;
    let selector = raw_sel.trim();
    if selector.is_empty() || selector.contains(['[', ']', '{', '}', ';']) {
        return Err("selector must be non-empty and free of brackets, braces, and semicolons".to_string());
    }
    let body = after_sel
        .strip_suffix('}')
        .ok_or_else(|| "missing closing `}` on aura mutation".to_string())?
        .trim();
    if body.contains('{') || body.contains('}') {
        return Err("nested braces forbidden in aura mutation".to_string());
    }
    let mut bindings = Vec::new();
    let mut assignments = Vec::new();
    for stmt in body.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let (k, v) = stmt
            .split_once('=')
            .ok_or_else(|| format!("expected `param = value` in `{stmt}`"))?;
        let key = k.trim();
        let val = v.trim();
        if key.is_empty() || val.is_empty() {
            return Err(format!("empty key or value in `{stmt}`"));
        }
        if key == "bind" {
            for b in val.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                bindings.push(b.to_string());
            }
        } else {
            if !has_valid_unit_if_numeric(val) {
                return Err(format!("numeric parameter `{key}` missing SI/typed unit annotation in `{val}`"));
            }
            assignments.push((key.to_string(), val.to_string()));
        }
    }
    if bindings.is_empty() {
        return Err("mutation must declare at least one `bind = ...;` input".to_string());
    }
    if assignments.is_empty() {
        return Err("mutation must declare at least one physical parameter assignment".to_string());
    }
    Ok(ParsedAuraMutation {
        selector: selector.to_string(),
        bindings,
        assignments,
    })
}

// Standalone WGSL boilerplate vs template-backed `.q42` / VibeScript `aura` semantic mutations.
const TOKEN_FIXTURES: &[(&str, &str, &str)] = &[
    (
        "holographic_wet_basalt",
        r#"
struct MaterialParams {
  albedo: vec3<f32>,
  _pad0: f32,
  roughness: f32,
  moisture: f32,
  ior: f32,
  temperature_k: f32,
}
struct CameraUniform { view_proj: mat4x4<f32>, origin: vec3<f32>, _pad1: f32 }
@group(0) @binding(0) var<uniform> mat: MaterialParams;
@group(0) @binding(1) var<uniform> cam: CameraUniform;
fn fresnel_schlick(cos_t: f32, f0: f32) -> f32 {
  let x = clamp(1.0 - cos_t, 0.0, 1.0);
  return f0 + (1.0 - f0) * x * x * x * x * x;
}
fn sdf_basalt(p: vec3<f32>) -> f32 {
  let q = length(p) - 1.0;
  let ripple = sin(p.x * 7.0) * cos(p.z * 7.0) * 0.015;
  return q + ripple;
}
@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  let uv = vec2<f32>(gid.xy) / 512.0;
  let ro = cam.origin;
  let rd = normalize(vec3<f32>(uv * 2.0 - 1.0, 1.5));
  var t = 0.0;
  for (var i = 0u; i < 31u; i = i + 1u) {
    let d = sdf_basalt(ro + rd * t);
    if (d < 0.001) { break; }
    t = t + d;
  }
  let darken = 1.0 - 0.55 * mat.moisture;
  let n_eff = mix(mat.ior, 1.333, 0.35 * mat.moisture);
  let r0 = pow((n_eff - 1.0) / (n_eff + 1.0), 2.0);
  let f = fresnel_schlick(max(dot(-rd, normalize(ro + rd * t)), 0.0), r0);
  let diff = mat.albedo * darken * (1.0 - f);
  let spec = vec3<f32>(f * (1.0 - mat.roughness * (1.0 - 0.65 * mat.moisture)));
  let _out = diff + spec;
}
"#,
        "select [ basalt ] apply aura { bind = mat,cam; moisture = 0.82[1]; roughness = 0.28[1]; }",
    ),
    (
        "emf_stokes_m64_dispersion",
        r#"
struct StokesState { s0: f32, s1: f32, s2: f32, s3: f32 }
struct SellmeierCoeff { b1: f32, b2: f32, b3: f32, c1: f32, c2: f32, c3: f32, _p0: f32, _p1: f32 }
@group(0) @binding(0) var<uniform> glass: SellmeierCoeff;
fn sellmeier_n(lambda_um: f32) -> f32 {
  let l2 = lambda_um * lambda_um;
  let n2 = 1.0 + (glass.b1 * l2) / (l2 - glass.c1)
               + (glass.b2 * l2) / (l2 - glass.c2)
               + (glass.b3 * l2) / (l2 - glass.c3);
  return sqrt(max(n2, 1.0));
}
fn mueller_dielectric(s: StokesState, cos_i: f32, lambda_um: f32) -> StokesState {
  let n = sellmeier_n(lambda_um);
  let sin_t2 = (1.0 - cos_i * cos_i) / (n * n);
  let cos_t = sqrt(max(1.0 - sin_t2, 0.0));
  let rs = (cos_i - n * cos_t) / (cos_i + n * cos_t);
  let rp = (n * cos_i - cos_t) / (n * cos_i + cos_t);
  let r_avg = 0.5 * (rs * rs + rp * rp);
  let r_diff = 0.5 * (rs * rs - rp * rp);
  return StokesState(
    r_avg * s.s0 + r_diff * s.s1,
    r_diff * s.s0 + r_avg * s.s1,
    rs * rp * s.s2,
    rs * rp * s.s3,
  );
}
"#,
        "select [ glass ] apply aura { bind = glass; sellmeier = BK7; lambda = 550nm; }",
    ),
    (
        "separable_glass_blur_apron",
        r#"
@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var dst_tex: texture_storage_2d<rgba16float, write>;
var<workgroup> tile: array<vec4<f32>, 72>;
@compute @workgroup_size(64, 1, 1)
fn blur_horiz(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
  let weights = array<f32, 5>(0.06136, 0.24477, 0.38774, 0.24477, 0.06136);
  let base = i32(lid.x);
  tile[base + 4] = textureLoad(src_tex, vec2<i32>(i32(gid.x), i32(gid.y)), 0);
  if (lid.x < 4u) {
    tile[lid.x] = textureLoad(src_tex, vec2<i32>(max(i32(gid.x) - 4, 0), i32(gid.y)), 0);
  }
  if (lid.x >= 60u) {
    tile[base + 8] = textureLoad(src_tex, vec2<i32>(i32(gid.x) + 4, i32(gid.y)), 0);
  }
  workgroupBarrier();
  var acc = vec4<f32>(0.0);
  for (var k = 0; k < 5; k = k + 1) {
    acc = acc + tile[base + k + 2] * weights[k];
  }
  textureStore(dst_tex, vec2<i32>(gid.xy), acc);
}
"#,
        "select [ hud ] apply aura { bind = src,dst; radius = 4px; apron = 4px; }",
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SiUnit([i8; 9]); // [m, kg, s, A, K, mol, cd, sr, nm]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CoordFrame {
    WorldSpace,
    ViewSpace,
}

#[derive(Debug, Clone, Copy)]
struct IrCandidate {
    lhs_unit: SiUnit,
    rhs_unit: SiUnit,
    lhs_frame: CoordFrame,
    rhs_frame: CoordFrame,
    in_varying_branch: bool,
    uses_implicit_derivative: bool,
    reads_scene_depth: bool,
    vgprs: u16,
    slm_bytes: u32,
}

/// Deterministic Rungs 1-3 static RLVR reward score (zero GPU dispatch).
fn score_rungs_1_to_3(c: &IrCandidate) -> f64 {
    // Rung 1: SHACL SI unit and coordinate frame gate
    if c.lhs_unit != c.rhs_unit || c.lhs_frame != c.rhs_frame {
        return -1.0;
    }
    // Rung 2: Uniformity Lattice & .hmc isolation gate
    if (c.in_varying_branch && c.uses_implicit_derivative) || c.reads_scene_depth {
        return -0.5;
    }
    // Rung 3: Anvil SOL cost (wave occupancy + SLM efficiency)
    if c.slm_bytes > 32_768 {
        return -0.25;
    }
    let waves = rdna_waves_per_simd(c.vgprs, 256, 4, 16) as f64;
    let slm_bonus = 1.0 - (c.slm_bytes as f64 / 32_768.0).min(1.0);
    0.5 + 0.35 * (waves / 8.0).min(1.0) + 0.15 * slm_bonus
}

/// Group Relative Policy Optimization (GRPO) advantage with zero-variance fail-safe.
pub fn compute_grpo_advantages(rewards: &[f64]) -> Vec<f64> {
    if rewards.is_empty() {
        return Vec::new();
    }
    let n = rewards.len() as f64;
    let mean = rewards.iter().sum::<f64>() / n;
    let var = rewards.iter().map(|r| (r - mean) * (r - mean)).sum::<f64>() / n;
    let std = var.sqrt();
    if !std.is_finite() || std <= 1.0e-12 {
        return vec![0.0; rewards.len()];
    }
    rewards.iter().map(|r| (r - mean) / std).collect()
}

/// REINFORCE Leave-One-Out (RLOO) advantage with single-sample safety guard.
pub fn compute_rloo_advantages(rewards: &[f64]) -> Vec<f64> {
    let g = rewards.len();
    if g <= 1 {
        return vec![0.0; g];
    }
    let total: f64 = rewards.iter().sum();
    let denom = (g - 1) as f64;
    rewards.iter().map(|&r| r - (total - r) / denom).collect()
}

fn softmax(logits: &[f64]) -> Vec<f64> {
    let max_l = logits.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let exps: Vec<f64> = logits.iter().map(|&l| (l - max_l).exp()).collect();
    let sum: f64 = exps.iter().sum();
    exps.into_iter().map(|e| e / sum).collect()
}

fn run_policy_convergence(use_grpo: bool, rewards: &[f64]) -> (f64, f64, f64) {
    let mut logits = vec![0.0_f64; rewards.len()];
    let p0 = softmax(&logits);
    let initial_expected: f64 = p0.iter().zip(rewards).map(|(p, r)| p * r).sum();
    let adv = if use_grpo { compute_grpo_advantages(rewards) } else { compute_rloo_advantages(rewards) };
    let adv_sum: f64 = adv.iter().sum();
    let lr = 0.6;
    for _ in 0..40 {
        let probs = softmax(&logits);
        for i in 0..logits.len() {
            // Exact policy-gradient ascent on expected reward using group-centered advantages.
            logits[i] += lr * probs[i] * adv[i];
        }
    }
    let pf = softmax(&logits);
    let final_expected: f64 = pf.iter().zip(rewards).map(|(p, r)| p * r).sum();
    (initial_expected, final_expected, adv_sum.abs())
}

/// Execute Track 3 (token compression ratio, timed 1,000-iter Rungs 1-3, GRPO/RLOO checks).
pub fn run_track3_rlvr() -> TrackReport {
    let t0 = Instant::now();
    let mut total_wgsl_tok = 0usize;
    let mut total_q42_tok = 0usize;
    let mut parsed_ok_count = 0usize;
    let mut per_fixture = Vec::new();
    for (name, wgsl, q42) in TOKEN_FIXTURES {
        let parsed = parse_q42_aura_mutation(q42);
        let parsed_ok = parsed.is_ok();
        if parsed_ok {
            parsed_ok_count += 1;
        }
        let wt = count_code_tokens(wgsl);
        let qt = count_code_tokens(q42).max(1);
        total_wgsl_tok += wt;
        total_q42_tok += qt;
        per_fixture.push(json!({
            "name": name,
            "wgsl_tokens": wt,
            "q42_tokens": qt,
            "ratio": wt as f64 / qt as f64,
            "mutation_parsed": parsed_ok,
            "bindings": parsed.as_ref().map(|p| p.bindings.clone()).unwrap_or_default(),
            "assignments": parsed.as_ref().map(|p| p.assignments.len()).unwrap_or(0),
        }));
    }
    let token_ratio = total_wgsl_tok as f64 / total_q42_tok.max(1) as f64;

    let candidates = [
        IrCandidate { lhs_unit: SiUnit([0, 1, -3, 0, 0, 0, 0, -1, -1]), rhs_unit: SiUnit([0, 0, 0, 0, 0, 0, 0, 0, 0]), lhs_frame: CoordFrame::WorldSpace, rhs_frame: CoordFrame::WorldSpace, in_varying_branch: false, uses_implicit_derivative: false, reads_scene_depth: false, vgprs: 40, slm_bytes: 8_192 },
        IrCandidate { lhs_unit: SiUnit([0, 1, -3, 0, 0, 0, 0, -1, -1]), rhs_unit: SiUnit([0, 1, -3, 0, 0, 0, 0, -1, -1]), lhs_frame: CoordFrame::WorldSpace, rhs_frame: CoordFrame::ViewSpace, in_varying_branch: false, uses_implicit_derivative: false, reads_scene_depth: false, vgprs: 40, slm_bytes: 8_192 },
        IrCandidate { lhs_unit: SiUnit([0, 1, -3, 0, 0, 0, 0, -1, -1]), rhs_unit: SiUnit([0, 1, -3, 0, 0, 0, 0, -1, -1]), lhs_frame: CoordFrame::WorldSpace, rhs_frame: CoordFrame::WorldSpace, in_varying_branch: true, uses_implicit_derivative: true, reads_scene_depth: false, vgprs: 40, slm_bytes: 8_192 },
        IrCandidate { lhs_unit: SiUnit([0, 1, -3, 0, 0, 0, 0, -1, -1]), rhs_unit: SiUnit([0, 1, -3, 0, 0, 0, 0, -1, -1]), lhs_frame: CoordFrame::WorldSpace, rhs_frame: CoordFrame::WorldSpace, in_varying_branch: false, uses_implicit_derivative: false, reads_scene_depth: false, vgprs: 96, slm_bytes: 28_672 },
        IrCandidate { lhs_unit: SiUnit([0, 1, -3, 0, 0, 0, 0, -1, -1]), rhs_unit: SiUnit([0, 1, -3, 0, 0, 0, 0, -1, -1]), lhs_frame: CoordFrame::WorldSpace, rhs_frame: CoordFrame::WorldSpace, in_varying_branch: false, uses_implicit_derivative: false, reads_scene_depth: false, vgprs: 36, slm_bytes: 8_192 },
    ];

    let iters = 1_000usize;
    let first_score = score_rungs_1_to_3(&candidates[4]);
    let mut deterministic = true;
    let r_start = Instant::now();
    let mut sink = 0.0_f64;
    for _ in 0..iters {
        let s = score_rungs_1_to_3(black_box(&candidates[4]));
        if (s - first_score).abs() > 0.0 {
            deterministic = false;
        }
        sink += s;
    }
    black_box(sink);
    let r_us_total = r_start.elapsed().as_nanos() as f64 / 1_000.0;
    let mean_us_per_iter = r_us_total / iters as f64;

    let rewards: Vec<f64> = candidates.iter().map(score_rungs_1_to_3).collect();
    let (grpo_init, grpo_final, grpo_sum) = run_policy_convergence(true, &rewards);
    let (rloo_init, rloo_final, rloo_sum) = run_policy_convergence(false, &rewards);
    let zv_grpo = compute_grpo_advantages(&[0.5, 0.5, 0.5, 0.5]);
    let zv_rloo = compute_rloo_advantages(&[0.5, 0.5, 0.5, 0.5]);
    let zv_safe = zv_grpo.iter().chain(&zv_rloo).all(|&a| a == 0.0 && a.is_finite());

    let all_parsed = parsed_ok_count == TOKEN_FIXTURES.len();
    let token_ok = token_ratio >= 10.0 && all_parsed;
    let latency_ok = mean_us_per_iter < 1_000.0 && deterministic;
    let rl_ok = grpo_final > grpo_init && rloo_final > rloo_init && grpo_sum < 1.0e-12 && rloo_sum < 1.0e-12 && zv_safe;
    let passed = token_ok && latency_ok && rl_ok;

    let metrics = vec![
        MetricEntry {
            name: "q42_token_compression_ratio".into(),
            value: token_ratio,
            unit: "x".into(),
            threshold: ">= 10.0x".into(),
            passed: token_ok,
        },
        MetricEntry {
            name: "rungs_1_to_3_mean_latency".into(),
            value: mean_us_per_iter,
            unit: "us/iter".into(),
            threshold: "< 1000 us".into(),
            passed: latency_ok,
        },
        MetricEntry {
            name: "grpo_reward_gain".into(),
            value: grpo_final - grpo_init,
            unit: "reward".into(),
            threshold: "> 0".into(),
            passed: grpo_final > grpo_init && grpo_sum < 1.0e-12,
        },
        MetricEntry {
            name: "rloo_reward_gain".into(),
            value: rloo_final - rloo_init,
            unit: "reward".into(),
            threshold: "> 0".into(),
            passed: rloo_final > rloo_init && rloo_sum < 1.0e-12 && zv_safe,
        },
    ];

    TrackReport {
        track_id: 3,
        name: "LLM Synthesis & RLVR Convergence".into(),
        owning_wps: vec!["NS-WP4".into()],
        status: if passed { TrackStatus::Pass } else { TrackStatus::Fail },
        duration_us: t0.elapsed().as_micros() as u64,
        metrics,
        details: json!({
            "comparison_basis": "template-backed .q42/VibeScript aura mutations (with bindings & SI units) vs standalone WGSL boilerplate",
            "mutations_parsed": parsed_ok_count,
            "total_wgsl_tokens": total_wgsl_tok,
            "total_q42_tokens": total_q42_tok,
            "per_fixture": per_fixture,
            "rungs_1_to_3_iters": iters,
            "rungs_1_to_3_deterministic": deterministic,
            "grpo": { "init": grpo_init, "final": grpo_final, "adv_abs_sum": grpo_sum },
            "rloo": { "init": rloo_init, "final": rloo_final, "adv_abs_sum": rloo_sum },
            "zero_variance_safe": zv_safe,
            "candidate_rewards": rewards,
        }),
        notes: vec![
            format!("Token compression (template-backed aura mutations vs WGSL): {total_wgsl_tok} vs {total_q42_tok} tokens ({token_ratio:.1}x, {parsed_ok_count}/{} parsed).", TOKEN_FIXTURES.len()),
            format!("1,000-iter Rungs 1-3 static check: {mean_us_per_iter:.3} us/iter (deterministic={deterministic})."),
            format!("GRPO gain={:.3}, RLOO gain={:.3}, zero-variance safe={zv_safe}.", grpo_final - grpo_init, rloo_final - rloo_init),
        ],
    }
}

#[cfg(test)]
#[path = "track3_rlvr_tests.rs"]
mod tests;
