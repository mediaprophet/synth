// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Stage 3: N3Logic-style cross-asset, production, and runtime forensic defect
//! rules synthesizing typed `audit:ForensicDefect` entries with remediation
//! morphisms and lifting `audit:forensicDefectCount` back into the graph.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::conformance::graph::{AuditFact, AuditGraphSession};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForensicDefect {
    pub code: String,
    pub focus_node: String,
    pub message: String,
    pub remediation_morphism: String,
}

/// Evaluate all cross-asset, production, scripting, maturity, and spec-drift rules.
/// Commits `audit:forensicDefectCount` for every evaluated subject node.
pub fn run_n3_rules_stage(session: &mut AuditGraphSession) -> Result<Vec<ForensicDefect>, String> {
    let mut defects = Vec::new();
    let mut subjects: BTreeSet<String> = BTreeSet::new();
    for f in &session.committed {
        subjects.insert(f.subject.clone());
    }

    let mut counts: Vec<(String, i64)> = Vec::new();

    for node in &subjects {
        let mut node_defects = 0i64;
        let types: Vec<String> = session
            .committed
            .iter()
            .filter(|f| f.subject == *node && (f.predicate == "a" || f.predicate == "rdf:type"))
            .map(|f| f.object.clone())
            .collect();

        // Rule 1 & 2 & 3 & 4 for `.10d` containers.
        if types.iter().any(|t| t == "qdb:Container10d") {
            let textured = session.get_value(node, "audit:materialTextured") == Some("true");
            let txvr = session
                .get_value(node, "audit:txvrRecords")
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(0);
            if textured && txvr == 0 {
                node_defects += 1;
                defects.push(ForensicDefect {
                    code: "missing-txvr-scaling".into(),
                    focus_node: node.clone(),
                    message: "Textured MAT5 material present without TXVR 0x0412 texel-density scaling".into(),
                    remediation_morphism: "hypermedia.manifold.compile_10d_pbr".into(),
                });
            }
            if session.get_value(node, "audit:hasHolo0x0306") != Some("true") {
                node_defects += 1;
                defects.push(ForensicDefect {
                    code: "non-holographic-10d".into(),
                    focus_node: node.clone(),
                    message: ".10d container missing valid HOLO 0x0306 phase-space section".into(),
                    remediation_morphism: "qualia.container_10d.upgrade_legacy_10d_to_holographic_v2".into(),
                });
            }
            if session.get_value(node, "audit:zeroedMetricDescriptor") == Some("true") {
                node_defects += 1;
                defects.push(ForensicDefect {
                    code: "zeroed-metric-descriptor".into(),
                    focus_node: node.clone(),
                    message: ".10d header bytes 20..52 (metric_descriptor) are all zero".into(),
                    remediation_morphism: "hypermedia.manifold.compile_10d_pbr".into(),
                });
            }
            let has_spurious_skl = session
                .committed
                .iter()
                .any(|f| f.subject == *node && f.predicate == "audit:violation" && f.object.contains("spurious_skeleton"));
            if has_spurious_skl {
                node_defects += 1;
                defects.push(ForensicDefect {
                    code: "spurious-skeleton".into(),
                    focus_node: node.clone(),
                    message: "Static geomorphic/architectural asset carries a spurious SKL2/SKL1 skeleton".into(),
                    remediation_morphism: "hypermedia.kinetics.strip_spurious_skeleton".into(),
                });
            }
        }

        // Rule 4: `.hmc` completeness / uncooked rasters.
        if types.iter().any(|t| t == "qdb:ChronicleContainer") {
            let uncooked = session
                .get_value(node, "audit:uncookedRasterCount")
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(0);
            if uncooked > 0 {
                node_defects += 1;
                defects.push(ForensicDefect {
                    code: "incomplete-or-uncooked-hmc".into(),
                    focus_node: node.clone(),
                    message: format!(".hmc contains {uncooked} uncooked PNG/JPG rasters"),
                    remediation_morphism: "hypermedia.surface.cook_ktx2_svt".into(),
                });
            }
            let emb_v = session
                .get_value(node, "audit:embeddedViolationCount")
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(0);
            if emb_v > 0 {
                node_defects += 1;
                defects.push(ForensicDefect {
                    code: "incomplete-or-uncooked-hmc".into(),
                    focus_node: node.clone(),
                    message: format!(".hmc contains {emb_v} invalid embedded container(s)"),
                    remediation_morphism: "synth.verify_outputs".into(),
                });
            }
            if session.get_value(node, "audit:crc32cValid") != Some("true") {
                node_defects += 1;
                defects.push(ForensicDefect {
                    code: "corrupt-hmc-crc32c".into(),
                    focus_node: node.clone(),
                    message: ".hmc QBDL whole-file CRC-32C check failed".into(),
                    remediation_morphism: "synth.qprod.reseal_hmc".into(),
                });
            }
            // Maturity tier attestation check.
            if let Some(tier) = session.get_value(node, "qprod:commonsMaturityTier") {
                let high = tier.contains("M2") || tier.contains("M3");
                let agent_only = session.get_value(node, "audit:probabilisticAgentOnly") == Some("true");
                // Require an explicitly verified cryptographic attestation flag — never trust a plain review-status string literal.
                let qecp_verified = session.get_value(node, "audit:qecpSignatureVerified") == Some("true");
                if high && (agent_only || !qecp_verified) {
                    node_defects += 1;
                    defects.push(ForensicDefect {
                        code: "unattested-maturity-claim".into(),
                        focus_node: node.clone(),
                        message: format!("Maturity tier '{tier}' claimed without signed natural-person attestation"),
                        remediation_morphism: "qualia.security.sign_qecp_review".into(),
                    });
                }
            }
        }

        // Rule 5: VibeScript static/capability errors.
        if types.iter().any(|t| t == "vibe:ScriptArtifact") {
            let diags = session
                .get_value(node, "audit:vibeDiagnosticCount")
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(0);
            let unres = session
                .get_value(node, "audit:unresolvedCapabilityCount")
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(0);
            if diags > 0 || unres > 0 {
                node_defects += 1;
                defects.push(ForensicDefect {
                    code: "vibe-script-error".into(),
                    focus_node: node.clone(),
                    message: format!("VibeScript has {diags} diagnostic(s) and {unres} unresolved capability call(s)"),
                    remediation_morphism: "qualia.vibe.check_program".into(),
                });
            }
        }

        // Rule 7: Runtime quality regression on AuditReceipt.
        if types.iter().any(|t| t == "audit:SynthAuditRun") {
            let passed = session.get_value(node, "audit:passed") == Some("true");
            let soft_fails = session
                .get_value(node, "audit:softCheckFailedCount")
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(0);
            if !passed || soft_fails > 0 {
                node_defects += 1;
                let msg = session
                    .get_value(node, "audit:failureMessage")
                    .unwrap_or("audit run failed")
                    .to_string();
                defects.push(ForensicDefect {
                    code: "runtime-quality-regression".into(),
                    focus_node: node.clone(),
                    message: format!("{msg} (soft_fails={soft_fails})"),
                    remediation_morphism: "synth.audit.browser_check".into(),
                });
            }
        }

        // Rule 8: Design-vs-implementation drift on spec:Node / spec:Revision.
        if types.iter().any(|t| t == "spec:Node") {
            let has_impl = session.get_value(node, "spec:implementedBy").is_some();
            let has_asset = session.get_value(node, "spec:producesAsset").is_some();
            let has_ver = session.get_value(node, "spec:verifiedBy").is_some();
            if !has_impl || !has_asset || !has_ver {
                node_defects += 1;
                defects.push(ForensicDefect {
                    code: "design-spec-drift".into(),
                    focus_node: node.clone(),
                    message: format!(
                        "spec:Node incomplete (implementedBy={has_impl}, producesAsset={has_asset}, verifiedBy={has_ver})"
                    ),
                    remediation_morphism: "synth.audit.codebase.resolve".into(),
                });
            }
        }
        if types.iter().any(|t| t == "spec:Revision") {
            let kind = session.get_value(node, "spec:revisionKind").unwrap_or("");
            let confirmed = session.get_value(node, "spec:humanConfirmed") == Some("true");
            if (kind.contains("AgentDrift") || kind.contains("OutOfScopeSubstitution")) && !confirmed {
                node_defects += 1;
                defects.push(ForensicDefect {
                    code: "design-spec-drift".into(),
                    focus_node: node.clone(),
                    message: format!("Unconfirmed '{kind}' revision requires natural-person review"),
                    remediation_morphism: "qualia.governance.confirm_spec_revision".into(),
                });
            }
        }

        counts.push((node.clone(), node_defects));
    }

    for (node, cnt) in counts {
        session.stage(AuditFact::int_lit(&node, "audit:forensicDefectCount", cnt))?;
    }
    session.commit()?;
    Ok(defects)
}
