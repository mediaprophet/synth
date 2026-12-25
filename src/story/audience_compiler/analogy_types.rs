// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::story_bible::AudiencePresetKind;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CausalPolarity {
    PositiveDirect,
    NegativeInverse,
    ThresholdGate,
    Equivalence,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnalogyNodeEntry {
    pub concept_id: String,
    pub concept_iri: String,
    pub source_statement: String,
    pub source_track: String,
    pub mandatory_core_causal: bool,
    pub quantitative_claim: bool,
    pub qudt_unit_iri: Option<String>,
    pub domain_analogy_title: String,
    pub adapted_statement: String,
    pub interactive_peel_back_fact: String,
    pub citation_uri: Option<String>,
    pub analogy_fidelity_loss: f64,
    pub quantitative_scale_ratio_preserved: bool,
    pub causal_polarity: CausalPolarity,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalogyEdgeVerification {
    pub parent_concept_id: String,
    pub child_concept_id: String,
    pub parent_retained: bool,
    pub child_retained: bool,
    pub is_mandatory_causal_edge: bool,
    pub source_polarity: CausalPolarity,
    pub adapted_polarity: CausalPolarity,
    pub polarity_preserved: bool,
    pub proportion_ratio_preserved: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnalogyMapping {
    pub schema: String,
    pub preset_slug: String,
    pub locale_bcp47: String,
    pub fidelity_loss_bound: f64,
    pub max_measured_fidelity_loss: f64,
    pub preserves_mandatory_causal_edges: bool,
    pub mandatory_causal_edge_count: usize,
    pub preserved_mandatory_causal_edge_count: usize,
    pub entries: Vec<AnalogyNodeEntry>,
    pub edge_verifications: Vec<AnalogyEdgeVerification>,
}

pub fn preset_fidelity_loss_bound(preset: AudiencePresetKind) -> f64 {
    match preset {
        AudiencePresetKind::PractitionerTechnician => 0.05,
        AudiencePresetKind::ExecutiveBrief => 0.15,
        AudiencePresetKind::CitizenExplainer => 0.25,
        AudiencePresetKind::TraumaSafe => 0.30,
        AudiencePresetKind::EarlyChildhood => 0.38,
    }
}

pub fn detect_causal_polarity(statement: &str) -> CausalPolarity {
    let lower = statement.to_ascii_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let neg_tokens = [
        "cool", "cools", "cooled", "cooler", "cooling", "reduce", "reduces", "reduced",
        "reducing", "lower", "lowers", "lowered", "lowering", "drop", "drops", "dropped",
        "dropping", "decrease", "decreases", "decreased", "decreasing", "mitigate", "mitigates",
        "prevent", "prevents", "attenuate", "attenuates", "lessen", "lessens", "buffer", "buffers",
        "slow", "slows",
    ];
    let pos_tokens = [
        "raise", "raises", "raised", "raising", "increase", "increases", "increased",
        "increasing", "warm", "warms", "warmed", "warming", "amplify", "amplifies", "cause",
        "causes", "caused", "drive", "drives", "accelerate", "accelerates", "restore",
        "restores", "restored", "deliver", "delivers", "feed", "feeds",
    ];
    let gate_tokens = ["requires", "threshold", "exceeds", "below"];

    let has_neg = words.iter().any(|w| neg_tokens.contains(w));
    let has_pos = words.iter().any(|w| pos_tokens.contains(w));
    let has_gate = words.iter().any(|w| gate_tokens.contains(w)) || lower.contains("only if");

    if has_neg && !has_pos {
        CausalPolarity::NegativeInverse
    } else if has_pos && !has_neg {
        CausalPolarity::PositiveDirect
    } else if has_gate {
        CausalPolarity::ThresholdGate
    } else if has_neg {
        CausalPolarity::NegativeInverse
    } else {
        CausalPolarity::Equivalence
    }
}

pub(super) fn replace_case_insensitive_phrase(
    input: &str,
    needle: &str,
    replacement: &str,
) -> (String, usize) {
    let lower_in = input.to_ascii_lowercase();
    let lower_needle = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;
    let mut hits = 0usize;

    while let Some(pos) = lower_in[cursor..].find(&lower_needle) {
        let abs = cursor + pos;
        let before_ok = abs == 0
            || !input[..abs]
                .chars()
                .next_back()
                .map(|c| c.is_ascii_alphanumeric())
                .unwrap_or(false);
        let after_idx = abs + needle.len();
        let after_ok = after_idx >= input.len()
            || !input[after_idx..]
                .chars()
                .next()
                .map(|c| c.is_ascii_alphanumeric())
                .unwrap_or(false);
        if before_ok && after_ok {
            out.push_str(&input[cursor..abs]);
            out.push_str(replacement);
            cursor = after_idx;
            hits += 1;
        } else {
            out.push_str(&input[cursor..abs + 1]);
            cursor = abs + 1;
        }
    }
    out.push_str(&input[cursor..]);
    (out, hits)
}

pub(super) fn extract_numeric_literals(statement: &str) -> Vec<f64> {
    let mut values = Vec::new();
    for raw_tok in statement.split_whitespace() {
        if raw_tok.starts_with("http://")
            || raw_tok.starts_with("https://")
            || raw_tok.starts_with("urn:")
        {
            continue;
        }
        let cleaned = raw_tok.trim_matches(|c: char| {
            matches!(c, '(' | ')' | '[' | ']' | ',' | ';' | ':' | '"' | '\'')
        });
        if cleaned.is_empty() {
            continue;
        }
        let trimmed_unit = cleaned.trim_end_matches(|c: char| {
            matches!(c, '.' | '%' | 'K' | 'V' | 'W' | 's' | 'm' | '°' | 'C')
        });
        if trimmed_unit.is_empty() {
            continue;
        }
        if let Ok(val) = trimmed_unit.parse::<f64>() {
            if val.is_finite() {
                values.push(val);
            }
        }
    }
    values
}
