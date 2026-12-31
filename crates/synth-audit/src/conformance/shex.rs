// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Stage 2: ShEx structural & streaming topology gate reusing
//! `qualia_core_db::modalities::logic::v19_shex_validator` (under `ecosystem`)
//! and enforcing fail-closed rejection of `owl:Thing`, `owl:Nothing`, `owl:sameAs`.

use serde::{Deserialize, Serialize};

use crate::conformance::graph::AuditGraphSession;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShexStageReport {
    pub conforms: bool,
    pub forbidden_iris: Vec<String>,
    pub diagnostics: Vec<String>,
}

fn is_forbidden_owl_iri(s: &str) -> bool {
    matches!(
        s,
        "owl:Thing"
            | "owl:Nothing"
            | "owl:sameAs"
            | "http://www.w3.org/2002/07/owl#Thing"
            | "http://www.w3.org/2002/07/owl#Nothing"
            | "http://www.w3.org/2002/07/owl#sameAs"
    ) || s.contains("owl#Thing")
        || s.contains("owl#Nothing")
        || s.contains("owl#sameAs")
}

/// Evaluate Stage 2 ShEx topology constraints and anti-dissociative OWL bans.
pub fn run_shex_stage(session: &AuditGraphSession) -> ShexStageReport {
    let mut forbidden_iris = Vec::new();
    let mut diagnostics = Vec::new();

    for f in &session.committed {
        for tok in [&f.subject, &f.predicate, &f.object] {
            if is_forbidden_owl_iri(tok) && !forbidden_iris.contains(tok) {
                forbidden_iris.push(tok.clone());
            }
        }
    }

    // Check required structural slots on lifted Chronicle containers.
    for hmc in session.subjects_of_type("qdb:ChronicleContainer") {
        if session.get_value(&hmc, "audit:hasOntologicalIndex") != Some("true") {
            diagnostics.push(format!(
                "ShEx <ChronicleHMCShape> violation on `{hmc}`: missing `audit:hasOntologicalIndex`"
            ));
        }
        if session.get_value(&hmc, "audit:crc32cValid") != Some("true") {
            diagnostics.push(format!(
                "ShEx <ChronicleHMCShape> violation on `{hmc}`: QBDL CRC-32C invalid"
            ));
        }
    }

    #[cfg(feature = "ecosystem")]
    {
        use qualia_core_db::modalities::logic::v19_n3_runtime::FactTriple;
        use qualia_core_db::modalities::logic::v19_shex_validator::validate_hmc_chronicle_facts;
        use qualia_core_db::modalities::logic::shacl::v19_validation::{
            verify_v19_shex_containers_schema, V19_CONTAINERS_SHEX,
        };

        match verify_v19_shex_containers_schema(V19_CONTAINERS_SHEX) {
            Ok(verified_shapes) => {
                let triples: Vec<FactTriple> = session
                    .committed
                    .iter()
                    .map(|f| {
                        if f.object_is_literal {
                            FactTriple::literal(&f.subject, &f.predicate, &f.object)
                        } else {
                            FactTriple::uri(&f.subject, &f.predicate, &f.object)
                        }
                    })
                    .collect();
                let rep = validate_hmc_chronicle_facts(&triples, verified_shapes);
                for iri in rep.rejected_forbidden_iris {
                    if !forbidden_iris.contains(&iri) {
                        forbidden_iris.push(iri);
                    }
                }
                for sr in rep.shape_results {
                    if !sr.passed {
                        for d in sr.diagnostics {
                            diagnostics.push(format!(
                                "ShEx {} on `{}` ({}): {}",
                                sr.shape, sr.node, d.predicate, d.message
                            ));
                        }
                    }
                }
            }
            Err(e) => {
                diagnostics.push(format!("ShEx schema verification failed closed: {e}"));
            }
        }
    }

    #[cfg(not(feature = "ecosystem"))]
    for hmc in session.subjects_of_type("qdb:ChronicleContainer") {
        for req_pred in [
            "qdb:verifyGraphDigest",
            "qhmc:hasOntologicalIndex",
            "qdb:infosphereContextLayers",
            "qdb:primaryArchivalAssets",
            "qdb:encapsulatesPlace",
            "qdb:encapsulatesWeave",
        ] {
            if session.get_value(&hmc, req_pred).is_none() {
                diagnostics.push(format!(
                    "ShEx <ChronicleHMCShape> violation on `{hmc}`: missing `{req_pred}`"
                ));
            }
        }
    }

    ShexStageReport {
        conforms: forbidden_iris.is_empty() && diagnostics.is_empty(),
        forbidden_iris,
        diagnostics,
    }
}
