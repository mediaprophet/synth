// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Projected VJP gradient descent emitting inspectable, physically bounded VibeScript
//! `aura` deltas with canonical Dublin Core (`dcterms:*`) and W3C PROV (`prov:*`) headers.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::loss_moments::{
    check_finite, loss_and_vjp, AppearanceGoal, PolishError, SurfaceState, PARAM_NAMES,
};

const DC_PROV_KEYS: [&str; 6] = [
    "dcterms:title",
    "dcterms:creator",
    "dcterms:license",
    "prov:wasAttributedTo",
    "prov:wasGeneratedBy",
    "prov:generatedAtTime",
];

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() { return false; }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff = std::hint::black_box(diff | std::hint::black_box(x ^ y));
    }
    std::hint::black_box(diff) == 0
}

fn is_forbidden_line_break(ch: char) -> bool {
    matches!(ch, '\n' | '\r' | '\u{000B}' | '\u{000C}' | '\u{0085}' | '\u{2028}' | '\u{2029}')
}

fn is_forbidden_bidi_or_format(ch: char) -> bool {
    matches!(ch, '\u{061C}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
}

fn check_safe_header_text(field: &str, value: &str) -> Result<(), PolishError> {
    if value.trim().is_empty() {
        return Err(PolishError::InjectionDetected { field: field.into(), detail: "header field must not be empty".into() });
    }
    if value.chars().any(|c| is_forbidden_line_break(c) || is_forbidden_bidi_or_format(c) || c.is_control()) {
        return Err(PolishError::InjectionDetected { field: field.into(), detail: "control, line-break, or bidi/Cf char forbidden".into() });
    }
    if value.contains("/*") || value.contains("*/") || value.contains("//") {
        return Err(PolishError::InjectionDetected { field: field.into(), detail: "comment delimiter forbidden".into() });
    }
    Ok(())
}

fn check_safe_selector(selector: &str) -> Result<(), PolishError> {
    if selector.trim().is_empty() {
        return Err(PolishError::InvalidSelector { detail: "selector must not be empty".into() });
    }
    if selector.chars().any(|c| is_forbidden_line_break(c) || is_forbidden_bidi_or_format(c) || c.is_control()) {
        return Err(PolishError::InjectionDetected { field: "selector".into(), detail: "control, line-break, or bidi/Cf char forbidden".into() });
    }
    for pat in ["/*", "*/", "//", "{", "}", ";", "[", "]"] {
        if selector.contains(pat) {
            return Err(PolishError::InjectionDetected { field: "selector".into(), detail: format!("forbidden token `{pat}` in selector") });
        }
    }
    Ok(())
}

fn is_leap_year(year: u32) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

fn is_valid_rfc3339(ts: &str) -> bool {
    let b = ts.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return false;
    }
    let parse_digits = |slice: &[u8]| -> Option<u32> {
        let mut acc = 0u32;
        for &c in slice {
            if !c.is_ascii_digit() {
                return None;
            }
            acc = acc * 10 + u32::from(c - b'0');
        }
        Some(acc)
    };
    let (Some(year), Some(month), Some(day), Some(hour), Some(min), Some(sec)) = (
        parse_digits(&b[0..4]),
        parse_digits(&b[5..7]),
        parse_digits(&b[8..10]),
        parse_digits(&b[11..13]),
        parse_digits(&b[14..16]),
        parse_digits(&b[17..19]),
    ) else {
        return false;
    };
    if year == 0 || !(1..=12).contains(&month) || hour > 23 || min > 59 || sec > 59 {
        return false;
    }
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        _ => 28,
    };
    if day < 1 || day > max_day {
        return false;
    }
    let tz = &b[19..];
    if tz == b"Z" {
        return true;
    }
    if tz.len() == 6 && (tz[0] == b'+' || tz[0] == b'-') && tz[3] == b':' {
        if let (Some(oh), Some(om)) = (parse_digits(&tz[1..3]), parse_digits(&tz[4..6])) {
            return oh <= 23 && om <= 59;
        }
    }
    false
}

/// Dublin Core (`dcterms:*`) and W3C PROV (`prov:*`) metadata attached to emitted VibeScript deltas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DcProvAttribution {
    pub title: String,
    pub creator: String,
    pub license: String,
    pub was_attributed_to: String,
    pub was_generated_by: String,
    pub generated_at_time: String,
}

impl DcProvAttribution {
    pub fn validate(&self) -> Result<(), PolishError> {
        for (key, val) in DC_PROV_KEYS.iter().zip(self.values()) {
            check_safe_header_text(key, val)?;
        }
        if !is_valid_rfc3339(&self.generated_at_time) {
            return Err(PolishError::InvalidTimestamp {
                detail: "expected Gregorian RFC 3339 timestamp YYYY-MM-DDTHH:MM:SS[Z|±HH:MM]".into(),
            });
        }
        Ok(())
    }

    fn values(&self) -> [&str; 6] {
        [
            &self.title,
            &self.creator,
            &self.license,
            &self.was_attributed_to,
            &self.was_generated_by,
            &self.generated_at_time,
        ]
    }
}

/// Configuration for bounded projected gradient descent in inverse semantic polish.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PolishConfig {
    pub selector: String,
    pub learning_rate: f64,
    pub max_steps: usize,
    pub tolerance: f64,
    pub attribution: DcProvAttribution,
}

impl PolishConfig {
    pub fn validate(&self) -> Result<(), PolishError> {
        check_safe_selector(&self.selector)?;
        check_finite("config.learning_rate", self.learning_rate)?;
        if self.learning_rate <= 0.0 || self.learning_rate > 10.0 {
            return Err(PolishError::InvalidStepConfig {
                detail: "learning_rate must be in (0.0, 10.0]".into(),
            });
        }
        if self.max_steps == 0 || self.max_steps > 10_000 {
            return Err(PolishError::InvalidStepConfig {
                detail: "max_steps must be in [1, 10000]".into(),
            });
        }
        check_finite("config.tolerance", self.tolerance)?;
        if self.tolerance < 0.0 {
            return Err(PolishError::InvalidStepConfig {
                detail: "tolerance must be non-negative".into(),
            });
        }
        self.attribution.validate()?;
        Ok(())
    }
}

/// Single inspectable, physically bounded `aura` parameter mutation emitted by inverse polish.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuraGradientDelta {
    pub selector: String,
    pub param: String,
    pub initial_value: f64,
    pub delta: f64,
    pub clamped_value: f64,
    pub gradient_final: f64,
    pub prov_ref: String,
}

/// Sealed bundle pairing emitted `AuraGradientDelta` records with verified DC/PROV VibeScript.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmittedVibeAuraBundle {
    pub deltas: Vec<AuraGradientDelta>,
    pub vibe_script: String,
    pub header_sha256: String,
    pub source_sha256: String,
    pub initial_loss: f64,
    pub final_loss: f64,
    pub steps_executed: usize,
    pub converged: bool,
    pub final_state: SurfaceState,
}

fn emit_header(attr: &DcProvAttribution) -> Result<(String, String), PolishError> {
    attr.validate()?;
    let mut canonical = String::new();
    for (k, v) in DC_PROV_KEYS.iter().zip(attr.values()) {
        canonical.push_str(&format!("// {k}: {v}\n"));
    }
    let header_sha = sha256_hex(canonical.as_bytes());
    canonical.push_str(&format!("// prov:digest: sha256:{header_sha}\n"));
    Ok((canonical, header_sha))
}

fn format_aura_body(selector: &str, deltas: &[AuraGradientDelta]) -> String {
    let mut body = format!("select [ {} ] apply aura {{\n", selector.trim());
    for d in deltas {
        body.push_str(&format!("  {} = {:.6};\n", d.param, d.clamped_value));
    }
    body.push_str("}\n");
    body
}

fn delta_prov_ref(header_sha256: &str, selector: &str, param: &str, init: f64, delta: f64, clamped: f64) -> String {
    let seed = format!("{header_sha256}|{selector}|{param}|{init:.9}|{delta:.9}|{clamped:.9}");
    format!("urn:qualia:prov:aura-delta:{}", &sha256_hex(seed.as_bytes())[..16])
}

/// Run bounded projected gradient descent from `initial` toward `goal`, emitting physically
/// valid VibeScript `aura` deltas with canonical DC/PROV attribution and SHA-256 digests.
pub fn run_projected_polish(
    initial: &SurfaceState,
    goal: &AppearanceGoal,
    cfg: &PolishConfig,
) -> Result<EmittedVibeAuraBundle, PolishError> {
    initial.validate()?;
    goal.validate()?;
    cfg.validate()?;

    let mut state = *initial;
    let (initial_loss, mut last_grad) = loss_and_vjp(&state, goal)?;
    let mut current_loss = initial_loss;
    let mut steps_executed = 0usize;
    let scales = SurfaceState::characteristic_scale();

    for _ in 0..cfg.max_steps {
        if current_loss <= cfg.tolerance { break; }
        let (g, x) = (last_grad.to_vec(), state.to_vec());
        let mut step_lr = cfg.learning_rate;
        let mut accepted = None;
        for _ in 0..16 {
            let mut next_v = [0.0_f64; 5];
            for i in 0..5 {
                let s = scales[i];
                next_v[i] = x[i] - step_lr * s * s * g[i];
            }
            let cand = SurfaceState::from_vec_projected(next_v)?;
            let (cand_loss, cand_grad) = loss_and_vjp(&cand, goal)?;
            if cand_loss.is_finite() && cand_loss <= current_loss {
                accepted = Some((cand, cand_loss, cand_grad));
                break;
            }
            step_lr *= 0.5;
        }
        match accepted {
            Some((cand, cand_loss, cand_grad)) => {
                let improvement = current_loss - cand_loss;
                state = cand;
                current_loss = cand_loss;
                last_grad = cand_grad;
                steps_executed += 1;
                if (improvement <= 1.0e-12 && current_loss <= cfg.tolerance) || improvement <= 1.0e-14 {
                    break;
                }
            }
            None => break,
        }
    }

    let (hdr_block, header_sha256) = emit_header(&cfg.attribution)?;
    let (init_v, final_v, final_g) = (initial.to_vec(), state.to_vec(), last_grad.to_vec());
    let sel = cfg.selector.trim();
    let mut deltas = Vec::new();
    for i in 0..5 {
        let delta = final_v[i] - init_v[i];
        if delta.abs() <= 1.0e-9 { continue; }
        let param_name = format!("surface.{}", PARAM_NAMES[i]);
        let prov_ref = delta_prov_ref(&header_sha256, sel, &param_name, init_v[i], delta, final_v[i]);
        deltas.push(AuraGradientDelta {
            selector: sel.to_string(),
            param: param_name,
            initial_value: init_v[i],
            delta,
            clamped_value: final_v[i],
            gradient_final: final_g[i],
            prov_ref,
        });
    }
    let body = format_aura_body(sel, &deltas);
    let source_sha256 = sha256_hex(body.as_bytes());
    let vibe_script = format!("{hdr_block}// prov:sourceDigest: sha256:{source_sha256}\n\n{body}");

    Ok(EmittedVibeAuraBundle {
        deltas,
        vibe_script,
        header_sha256,
        source_sha256,
        initial_loss,
        final_loss: current_loss,
        steps_executed,
        converged: current_loss <= cfg.tolerance,
        final_state: state,
    })
}

/// Cryptographically and physically verify an emitted `EmittedVibeAuraBundle`.
pub fn verify_emitted_bundle(bundle: &EmittedVibeAuraBundle) -> Result<(), PolishError> {
    bundle.final_state.validate()?;
    check_finite("bundle.initial_loss", bundle.initial_loss)?;
    check_finite("bundle.final_loss", bundle.final_loss)?;
    if bundle.initial_loss < 0.0 || bundle.final_loss < 0.0 {
        return Err(PolishError::OutOfDomain { field: "bundle.loss".into(), value: format!("{}/{}", bundle.initial_loss, bundle.final_loss), reason: "loss must be non-negative".into() });
    }
    let mut seen_params = std::collections::BTreeSet::new();
    for d in &bundle.deltas {
        check_safe_selector(&d.selector)?;
        check_finite("delta.initial_value", d.initial_value)?;
        check_finite("delta.delta", d.delta)?;
        check_finite("delta.clamped_value", d.clamped_value)?;
        check_finite("delta.gradient_final", d.gradient_final)?;
        if !seen_params.insert(d.param.as_str()) {
            return Err(PolishError::OutOfDomain { field: d.param.clone(), value: "duplicate".into(), reason: "duplicate aura parameter in deltas".into() });
        }
        let (lo, hi, state_val, msg) = match d.param.as_str() {
            "surface.albedo" => (0.0, 1.0, bundle.final_state.albedo, "must remain in [0.0, 1.0]"),
            "surface.roughness" => (0.0, 1.0, bundle.final_state.roughness, "must remain in [0.0, 1.0]"),
            "surface.moisture" => (0.0, 1.0, bundle.final_state.moisture, "must remain in [0.0, 1.0]"),
            "surface.ior" => (1.0, 4.0, bundle.final_state.ior, "must remain in [1.0, 4.0]"),
            "surface.temperature_k" => (1.0, 5_000.0, bundle.final_state.temperature_k, "must remain in [1.0, 5000.0]"),
            other => return Err(PolishError::OutOfDomain { field: other.into(), value: format!("{}", d.clamped_value), reason: "unknown aura parameter".into() }),
        };
        if !(lo..=hi).contains(&d.initial_value) {
            return Err(PolishError::OutOfDomain { field: format!("{}.initial_value", d.param), value: format!("{}", d.initial_value), reason: msg.into() });
        }
        if !(lo..=hi).contains(&d.clamped_value) {
            return Err(PolishError::OutOfDomain { field: d.param.clone(), value: format!("{}", d.clamped_value), reason: msg.into() });
        }
        if ((d.clamped_value - d.initial_value) - d.delta).abs() > 1.0e-9 {
            return Err(PolishError::DigestMismatch { field: "delta.arithmetic".into() });
        }
        if (state_val - d.clamped_value).abs() > 1.0e-9 {
            return Err(PolishError::DigestMismatch { field: "bundle.final_state".into() });
        }
        let expected_ref = delta_prov_ref(&bundle.header_sha256, d.selector.trim(), &d.param, d.initial_value, d.delta, d.clamped_value);
        if !constant_time_eq(d.prov_ref.as_bytes(), expected_ref.as_bytes()) {
            return Err(PolishError::DigestMismatch { field: "delta.prov_ref".into() });
        }
    }

    let mut rem = bundle.vibe_script.as_str();
    let mut canonical = String::new();
    for key in DC_PROV_KEYS {
        let end = rem.find('\n').ok_or_else(|| PolishError::DigestMismatch { field: key.into() })?;
        let line = &rem[..end];
        let val = line.strip_prefix(&format!("// {key}: ")).ok_or_else(|| PolishError::DigestMismatch { field: key.into() })?;
        check_safe_header_text(key, val)?;
        if key == "prov:generatedAtTime" && !is_valid_rfc3339(val) {
            return Err(PolishError::InvalidTimestamp { detail: "header timestamp invalid".into() });
        }
        canonical.push_str(line);
        canonical.push('\n');
        rem = &rem[end + 1..];
    }
    let d_end = rem.find('\n').ok_or_else(|| PolishError::DigestMismatch { field: "prov:digest".into() })?;
    let d_hex = rem[..d_end].strip_prefix("// prov:digest: sha256:").ok_or_else(|| PolishError::DigestMismatch { field: "prov:digest".into() })?;
    let expected_hdr = sha256_hex(canonical.as_bytes());
    if !constant_time_eq(d_hex.as_bytes(), expected_hdr.as_bytes()) || !constant_time_eq(bundle.header_sha256.as_bytes(), expected_hdr.as_bytes()) {
        return Err(PolishError::DigestMismatch { field: "prov:digest".into() });
    }
    rem = &rem[d_end + 1..];
    let src_rest = rem.strip_prefix("// prov:sourceDigest: sha256:").ok_or_else(|| PolishError::DigestMismatch { field: "prov:sourceDigest".into() })?;
    if src_rest.len() < 66 || &src_rest.as_bytes()[64..66] != b"\n\n" {
        return Err(PolishError::DigestMismatch { field: "prov:sourceDigest".into() });
    }
    let s_hex = &src_rest.as_bytes()[..64];
    let body = &src_rest[66..];
    let expected_src = sha256_hex(body.as_bytes());
    if !constant_time_eq(s_hex, expected_src.as_bytes()) || !constant_time_eq(bundle.source_sha256.as_bytes(), expected_src.as_bytes()) {
        return Err(PolishError::DigestMismatch { field: "prov:sourceDigest".into() });
    }
    let body_sel = if let Some(first) = bundle.deltas.first() {
        if bundle.deltas.iter().any(|d| d.selector.trim() != first.selector.trim()) {
            return Err(PolishError::InvalidSelector { detail: "inconsistent selector across deltas".into() });
        }
        first.selector.trim()
    } else {
        body.strip_prefix("select [ ").and_then(|r| r.split_once(" ] apply aura {\n}\n")).map(|(s, tail)| if tail.is_empty() { s } else { "" }).unwrap_or("")
    };
    check_safe_selector(body_sel)?;
    let expected_body = format_aura_body(body_sel, &bundle.deltas);
    if !constant_time_eq(body.as_bytes(), expected_body.as_bytes()) {
        return Err(PolishError::DigestMismatch { field: "aura.body".into() });
    }
    Ok(())
}
