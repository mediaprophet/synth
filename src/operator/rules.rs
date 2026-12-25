// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::Deserialize;
use serde_json::{json, Value};
use std::{fs, path::Path};

use super::workspace;

const EMBEDDED_RULES: &str = include_str!("production-rules.json");

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct RuleRequest {
    pub domain: Option<String>,
    pub taxon: Option<String>,
    pub fiction: Option<bool>,
    pub action: Option<String>,
    pub evidence_q42: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RuleDecision {
    pub allowed: bool,
    pub rule_id: Option<String>,
    pub code: &'static str,
    pub message: String,
    pub require: Vec<String>,
}

impl RuleDecision {
    pub fn to_json(&self) -> Value {
        json!({
            "schema": "synth.production-rule-decision/v1",
            "allowed": self.allowed,
            "rule_id": self.rule_id,
            "code": self.code,
            "message": self.message,
            "require": self.require,
            "encyclopedia": "ecopunk",
        })
    }
}

pub(super) fn rules_document() -> Value {
    if let Some(root) = workspace::effective_input_root() {
        let path = root.join("ecopunk/docs/production-rules.json");
        if let Ok(bytes) = fs::read(&path) {
            if let Ok(value) = serde_json::from_slice::<Value>(&bytes) {
                return value;
            }
        }
    }
    serde_json::from_str(EMBEDDED_RULES).unwrap_or_else(|_| json!({ "rules": [] }))
}

fn is_biosphere_nonfiction(req: &RuleRequest) -> bool {
    let domain = req.domain.as_deref().unwrap_or("").to_ascii_lowercase();
    domain == "biosphere" && req.fiction != Some(true)
}

fn evidence_present(req: &RuleRequest) -> bool {
    if let Some(path) = req.evidence_q42.as_deref() {
        if Path::new(path).is_file() {
            return true;
        }
        if let Some(root) = workspace::effective_input_root() {
            if root.join(path).is_file() {
                return true;
            }
        }
    }
    if let Some(taxon) = req.taxon.as_deref() {
        if taxon.is_empty() {
            return false;
        }
        if let Some(root) = workspace::effective_input_root() {
            let dir = root.join("ecopunk/entities/taxa").join(taxon);
            if dir.is_dir() {
                if let Ok(entries) = fs::read_dir(&dir) {
                    for entry in entries.flatten() {
                        if entry.path().extension().and_then(|s| s.to_str()) == Some("q42") {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

/// Evaluate encyclopedia production rules. `compile_q42` / graph queries are the evidence path.
pub fn evaluate_rules(req: &RuleRequest) -> RuleDecision {
    let action = req.action.as_deref().unwrap_or("model").to_ascii_lowercase();
    let doc = rules_document();
    let Some(rules) = doc["rules"].as_array() else {
        return RuleDecision {
            allowed: true,
            rule_id: None,
            code: "ok",
            message: "No production rules loaded".into(),
            require: vec![],
        };
    };
    for rule in rules {
        let when = &rule["when"];
        if when["domain"].as_str() != Some("biosphere") {
            continue;
        }
        if !is_biosphere_nonfiction(req) {
            continue;
        }
        let allowed_without: Vec<&str> = rule["allowed_without_evidence"]
            .as_array()
            .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect())
            .unwrap_or_default();
        if allowed_without.iter().any(|a| *a == action) {
            return RuleDecision {
                allowed: true,
                rule_id: rule["id"].as_str().map(str::to_owned),
                code: "ok",
                message: format!("Action `{action}` is the evidence path for biosphere work"),
                require: vec![],
            };
        }
        if evidence_present(req) {
            return RuleDecision {
                allowed: true,
                rule_id: rule["id"].as_str().map(str::to_owned),
                code: "ok",
                message: "Biosphere evidence (.q42) is present".into(),
                require: vec![],
            };
        }
        let require: Vec<String> = rule["require"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        return RuleDecision {
            allowed: false,
            rule_id: rule["id"].as_str().map(str::to_owned),
            code: "production_rule_blocked",
            message: format!(
                "Biosphere non-fiction taxon{} requires sourced evidence before `{action}`",
                req.taxon
                    .as_deref()
                    .map(|t| format!(" `{t}`"))
                    .unwrap_or_default()
            ),
            require,
        };
    }
    RuleDecision {
        allowed: true,
        rule_id: None,
        code: "ok",
        message: "No matching production rule".into(),
        require: vec![],
    }
}

pub fn enforce_produce(req: &RuleRequest) -> Result<(), String> {
    let decision = evaluate_rules(req);
    if decision.allowed {
        return Ok(());
    }
    let steps = decision.require.join(" ");
    Err(format!("{} — {}", decision.message, steps))
}

pub fn rules_json() -> Value {
    rules_document()
}
