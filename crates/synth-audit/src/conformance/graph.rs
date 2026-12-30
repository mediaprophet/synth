// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! In-process audit graph session backing VibeScript's `graph_query`,
//! `graph_stage`, `graph_commit`, `aura_validate`, and `pulse_publish` host
//! primitives, enforcing the 42 MiB Prolog Sentinel on quin memory.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value as JsonValue};

use crate::browser::PROLOG_SENTINEL_MAX_BYTES;

/// Ground RDF/N3 fact triple stored inside `AuditGraphSession`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AuditFact {
    pub subject: String,
    pub predicate: String,
    pub object: String,
    pub object_is_literal: bool,
}

impl AuditFact {
    pub fn iri(s: impl Into<String>, p: impl Into<String>, o: impl Into<String>) -> Self {
        Self {
            subject: s.into(),
            predicate: p.into(),
            object: o.into(),
            object_is_literal: false,
        }
    }

    pub fn lit(s: impl Into<String>, p: impl Into<String>, o: impl Into<String>) -> Self {
        Self {
            subject: s.into(),
            predicate: p.into(),
            object: o.into(),
            object_is_literal: true,
        }
    }

    pub fn bool_lit(s: impl Into<String>, p: impl Into<String>, v: bool) -> Self {
        Self::lit(s, p, if v { "true" } else { "false" })
    }

    pub fn int_lit(s: impl Into<String>, p: impl Into<String>, v: i64) -> Self {
        Self::lit(s, p, v.to_string())
    }
}

/// Published Aura/Pulse telemetry event captured during an audit session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishedPulse {
    pub topic: String,
    pub payload: JsonValue,
}

/// In-process graph session supporting staged atomic commits, bounded pattern
/// queries, SHACL validation, and Pulse publication.
pub struct AuditGraphSession {
    pub staged: Vec<AuditFact>,
    pub committed: Vec<AuditFact>,
    pub intern: HashMap<u64, String>,
    pub pulses: Vec<PublishedPulse>,
    #[cfg(feature = "ecosystem")]
    pub quins: Vec<qualia_core_db::NQuin>,
}

impl Default for AuditGraphSession {
    fn default() -> Self {
        Self::new()
    }
}

impl AuditGraphSession {
    pub fn new() -> Self {
        Self {
            staged: Vec::new(),
            committed: Vec::new(),
            intern: HashMap::new(),
            pulses: Vec::new(),
            #[cfg(feature = "ecosystem")]
            quins: Vec::new(),
        }
    }

    pub fn stage(&mut self, fact: AuditFact) -> Result<(), String> {
        let projected = (self.committed.len() + self.staged.len() + 1).saturating_mul(48);
        if projected > PROLOG_SENTINEL_MAX_BYTES {
            return Err(format!(
                "42 MiB Prolog Sentinel exceeded: projected {projected}B > {PROLOG_SENTINEL_MAX_BYTES}B"
            ));
        }
        self.staged.push(fact);
        Ok(())
    }

    pub fn stage_all<I: IntoIterator<Item = AuditFact>>(&mut self, facts: I) -> Result<(), String> {
        for f in facts {
            self.stage(f)?;
        }
        Ok(())
    }

    pub fn commit(&mut self) -> Result<usize, String> {
        let count = self.staged.len();
        let drained: Vec<AuditFact> = self.staged.drain(..).collect();
        for f in drained {
            #[cfg(feature = "ecosystem")]
            {
                let sh = qualia_core_db::q_hash(&f.subject);
                let ph = qualia_core_db::q_hash(&f.predicate);
                let oh = encode_object(&f.object, f.object_is_literal);
                self.intern.entry(sh).or_insert_with(|| f.subject.clone());
                self.intern.entry(ph).or_insert_with(|| f.predicate.clone());
                if !f.object_is_literal {
                    self.intern.entry(oh).or_insert_with(|| f.object.clone());
                } else {
                    self.intern.entry(qualia_core_db::q_hash(&f.object)).or_insert_with(|| f.object.clone());
                }
                self.quins.push(qualia_core_db::NQuin {
                    subject: sh,
                    predicate: ph,
                    object: oh,
                    context: qualia_core_db::q_hash("urn:synth-audit:graph"),
                    metadata: 0,
                    parity: 0,
                });
            }
            self.committed.push(f);
        }
        Ok(count)
    }

    /// Query committed facts by optional `(subject, predicate, object)` wildcards.
    pub fn query(
        &self,
        subject: Option<&str>,
        predicate: Option<&str>,
        object: Option<&str>,
        take: usize,
    ) -> Vec<AuditFact> {
        let mut out = Vec::new();
        for f in &self.committed {
            if out.len() >= take {
                break;
            }
            if let Some(s) = subject {
                if !s.is_empty() && s != "*" && f.subject != s {
                    continue;
                }
            }
            if let Some(p) = predicate {
                if !p.is_empty() && p != "*" && f.predicate != p {
                    continue;
                }
            }
            if let Some(o) = object {
                if !o.is_empty() && o != "*" && f.object != o {
                    continue;
                }
            }
            out.push(f.clone());
        }
        out
    }

    pub fn publish_pulse(&mut self, topic: &str, payload: JsonValue) -> JsonValue {
        let seq = self.pulses.len() + 1;
        self.pulses.push(PublishedPulse {
            topic: topic.to_string(),
            payload: payload.clone(),
        });
        json!({ "published": true, "topic": topic, "sequence": seq })
    }

    pub fn facts_as_json(facts: &[AuditFact]) -> JsonValue {
        JsonValue::Array(
            facts
                .iter()
                .map(|f| {
                    json!({
                        "subject": f.subject,
                        "predicate": f.predicate,
                        "object": f.object,
                        "literal": f.object_is_literal,
                    })
                })
                .collect(),
        )
    }

    /// Lookup first literal/IRI value for `(subject, predicate)`.
    pub fn get_value(&self, subject: &str, predicate: &str) -> Option<&str> {
        self.committed
            .iter()
            .rev()
            .find(|f| f.subject == subject && f.predicate == predicate)
            .map(|f| f.object.as_str())
    }

    pub fn subjects_of_type(&self, class_iri: &str) -> Vec<String> {
        let mut out = Vec::new();
        for f in &self.committed {
            if (f.predicate == "a" || f.predicate == "rdf:type")
                && f.object == class_iri
                && !out.contains(&f.subject)
            {
                out.push(f.subject.clone());
            }
        }
        out
    }
}

#[cfg(feature = "ecosystem")]
fn encode_object(obj: &str, is_literal: bool) -> u64 {
    if !is_literal {
        return qualia_core_db::q_hash(obj);
    }
    // `ShaclConstraint::HasValue("true")` in `qualia-core-db` compares against `q_hash(expected)`,
    // so booleans are hashed lexically while numeric values use inline datatype tags for range checks.
    if obj == "true" || obj == "false" {
        return qualia_core_db::q_hash(obj);
    }
    if let Ok(i) = obj.parse::<i64>() {
        let masked = (i as u64) & qualia_core_db::frame_layout::INLINE_VALUE_MASK;
        return qualia_core_db::frame_layout::INLINE_TAG_INTEGER | masked;
    }
    if let Ok(f) = obj.parse::<f32>() {
        return qualia_core_db::frame_layout::pack_float_object(f);
    }
    qualia_core_db::q_hash(obj)
}
