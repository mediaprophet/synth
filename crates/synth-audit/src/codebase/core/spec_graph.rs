// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Specification definition, SVN-style immutable revision history, provenance
//! linking (`implementedBy`, `producesAsset`, `verifiedBy`), human-principal
//! confirmation gate, and drift detection (`spec:` + `hc:` ontology alignment).

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::rdf::{slugify, Term, TurtleWriter};

/// Actor class aligned with `hc:HumanPrincipal` / `hc:SoftwareAgent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpecActorKind {
    HumanPrincipal,
    SoftwareAgent,
}

impl SpecActorKind {
    pub fn as_iri(self) -> &'static str {
        match self {
            SpecActorKind::HumanPrincipal => "hc:HumanPrincipal",
            SpecActorKind::SoftwareAgent => "hc:SoftwareAgent",
        }
    }
}

/// Classification of an immutable revision aligned with `spec:ChangeKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpecRevisionKind {
    Authoring,
    Refinement,
    AgentDrift,
    OutOfScopeSubstitution,
}

impl SpecRevisionKind {
    pub fn as_iri(self) -> &'static str {
        match self {
            SpecRevisionKind::Authoring => "spec:kind_Authoring",
            SpecRevisionKind::Refinement => "spec:kind_Refinement",
            SpecRevisionKind::AgentDrift => "spec:kind_AgentDrift",
            SpecRevisionKind::OutOfScopeSubstitution => "spec:kind_OutOfScopeSubstitution",
        }
    }

    pub fn requires_human_confirm(self) -> bool {
        matches!(
            self,
            SpecRevisionKind::AgentDrift | SpecRevisionKind::OutOfScopeSubstitution
        )
    }
}

/// Stable specification node whose identity never changes across revisions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecNode {
    pub id: String,
    pub doc_id: String,
    pub title: String,
    pub head_rev_id: Option<String>,
    pub implemented_by: BTreeSet<String>,
    pub produces_asset: BTreeSet<String>,
    pub verified_by: BTreeSet<String>,
}

/// Append-only revision attached to a `SpecNode`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecRevision {
    pub rev_id: String,
    pub node_id: String,
    pub revision_number: u64,
    pub predecessor: Option<String>,
    pub kind: SpecRevisionKind,
    pub actor: SpecActorKind,
    pub summary: String,
    pub statement_hash: String,
    pub confirmed: bool,
    pub confirmed_by: Option<SpecActorKind>,
}

/// Structured drift or completeness finding emitted by [`SpecGraph::detect_drift`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecDriftFinding {
    pub node_id: String,
    pub rev_id: Option<String>,
    pub code: String,
    pub message: String,
}

/// Comparison between two revisions in the append-only log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecDiff {
    pub from_rev: String,
    pub to_rev: String,
    pub same_node: bool,
    pub hash_changed: bool,
    pub from_kind: SpecRevisionKind,
    pub to_kind: SpecRevisionKind,
    pub from_summary: String,
    pub to_summary: String,
}

/// In-memory specification revision graph with Turtle export.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SpecGraph {
    nodes: BTreeMap<String, SpecNode>,
    revisions: Vec<SpecRevision>,
    rev_index: BTreeMap<String, usize>,
}

fn sha256_hex(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn normalize_node_slug(raw: &str) -> String {
    let s = slugify(&raw.to_ascii_lowercase());
    let trimmed = s.trim_matches(|c| c == '_' || c == '-');
    if trimmed.is_empty() {
        "node".to_string()
    } else if trimmed.len() > 64 {
        trimmed[..64].to_string()
    } else {
        trimmed.to_string()
    }
}

impl SpecGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn node(&self, node_id: &str) -> Option<&SpecNode> {
        self.nodes.get(node_id)
    }

    pub fn nodes(&self) -> impl Iterator<Item = &SpecNode> {
        self.nodes.values()
    }

    /// Ingest Markdown headings (`#`, `##`, `###`, ...) as specification nodes
    /// with initial revisions attributed to `actor`. Returns created/updated node IDs.
    pub fn ingest_markdown(
        &mut self,
        doc_id: &str,
        markdown: &str,
        actor: SpecActorKind,
    ) -> Vec<String> {
        let mut touched = Vec::new();
        let mut current_title: Option<String> = None;
        let mut body_lines: Vec<String> = Vec::new();

        let flush = |graph: &mut SpecGraph,
                     title_opt: &mut Option<String>,
                     lines: &mut Vec<String>,
                     out: &mut Vec<String>| {
            let Some(title) = title_opt.take() else {
                lines.clear();
                return;
            };
            let body = lines.join("\n").trim().to_string();
            lines.clear();
            let node_id = format!(
                "{}::{}",
                normalize_node_slug(doc_id),
                normalize_node_slug(&title)
            );
            let summary = if body.is_empty() {
                title.clone()
            } else {
                format!("{title}\n{body}")
            };
            let is_new = !graph.nodes.contains_key(&node_id);
            graph
                .nodes
                .entry(node_id.clone())
                .or_insert_with(|| SpecNode {
                    id: node_id.clone(),
                    doc_id: doc_id.to_string(),
                    title: title.clone(),
                    head_rev_id: None,
                    implemented_by: BTreeSet::new(),
                    produces_asset: BTreeSet::new(),
                    verified_by: BTreeSet::new(),
                });
            let kind = if is_new {
                SpecRevisionKind::Authoring
            } else {
                SpecRevisionKind::Refinement
            };
            let confirmed = actor == SpecActorKind::HumanPrincipal;
            let _ = graph.record_revision(&node_id, kind, actor, &summary, confirmed);
            out.push(node_id);
        };

        for line in markdown.lines() {
            let trimmed = line.trim_start();
            if trimmed.starts_with('#') {
                let hashes = trimmed.chars().take_while(|&c| c == '#').count();
                let rest = trimmed[hashes..].trim();
                if hashes >= 1 && hashes <= 6 && !rest.is_empty() {
                    flush(self, &mut current_title, &mut body_lines, &mut touched);
                    current_title = Some(rest.to_string());
                    continue;
                }
            }
            if current_title.is_some() {
                body_lines.push(line.to_string());
            }
        }
        flush(self, &mut current_title, &mut body_lines, &mut touched);

        // Fallback if markdown had content without headings.
        if touched.is_empty() && !markdown.trim().is_empty() {
            let node_id = normalize_node_slug(doc_id);
            self.nodes
                .entry(node_id.clone())
                .or_insert_with(|| SpecNode {
                    id: node_id.clone(),
                    doc_id: doc_id.to_string(),
                    title: doc_id.to_string(),
                    head_rev_id: None,
                    implemented_by: BTreeSet::new(),
                    produces_asset: BTreeSet::new(),
                    verified_by: BTreeSet::new(),
                });
            let confirmed = actor == SpecActorKind::HumanPrincipal;
            let _ = self.record_revision(
                &node_id,
                SpecRevisionKind::Authoring,
                actor,
                markdown.trim(),
                confirmed,
            );
            touched.push(node_id);
        }

        touched
    }

    /// Record an immutable revision on `node_id`.
    ///
    /// Security invariant: a `SoftwareAgent` cannot self-confirm `AgentDrift`
    /// or `OutOfScopeSubstitution` — `confirmed` is forced to `false` for those
    /// kinds when authored by a `SoftwareAgent`.
    pub fn record_revision(
        &mut self,
        node_id: &str,
        kind: SpecRevisionKind,
        actor: SpecActorKind,
        summary: &str,
        confirmed: bool,
    ) -> Result<String> {
        let node = self.nodes.entry(node_id.to_string()).or_insert_with(|| SpecNode {
            id: node_id.to_string(),
            doc_id: "manual".to_string(),
            title: node_id.to_string(),
            head_rev_id: None,
            implemented_by: BTreeSet::new(),
            produces_asset: BTreeSet::new(),
            verified_by: BTreeSet::new(),
        });

        let revision_number = self
            .revisions
            .iter()
            .filter(|r| r.node_id == node_id)
            .count() as u64
            + 1;
        let predecessor = node.head_rev_id.clone();
        let rev_id = format!("r{}_{}", self.revisions.len() + 1, normalize_node_slug(node_id));
        let effective_confirmed = if kind.requires_human_confirm() && actor == SpecActorKind::SoftwareAgent {
            false
        } else {
            confirmed && actor == SpecActorKind::HumanPrincipal
        };
        let confirmed_by = if effective_confirmed {
            Some(SpecActorKind::HumanPrincipal)
        } else {
            None
        };

        let rev = SpecRevision {
            rev_id: rev_id.clone(),
            node_id: node_id.to_string(),
            revision_number,
            predecessor,
            kind,
            actor,
            summary: summary.to_string(),
            statement_hash: sha256_hex(summary),
            confirmed: effective_confirmed,
            confirmed_by,
        };
        node.head_rev_id = Some(rev_id.clone());
        let idx = self.revisions.len();
        self.revisions.push(rev);
        self.rev_index.insert(rev_id.clone(), idx);
        Ok(rev_id)
    }

    pub fn link_symbol(&mut self, node_id: &str, symbol: &str) -> Result<()> {
        let Some(node) = self.nodes.get_mut(node_id) else {
            bail!("unknown spec node '{node_id}'");
        };
        node.implemented_by.insert(symbol.to_string());
        Ok(())
    }

    pub fn link_asset(&mut self, node_id: &str, asset_path: &str) -> Result<()> {
        let Some(node) = self.nodes.get_mut(node_id) else {
            bail!("unknown spec node '{node_id}'");
        };
        node.produces_asset.insert(asset_path.to_string());
        Ok(())
    }

    pub fn link_receipt(&mut self, node_id: &str, receipt_id: &str) -> Result<()> {
        let Some(node) = self.nodes.get_mut(node_id) else {
            bail!("unknown spec node '{node_id}'");
        };
        node.verified_by.insert(receipt_id.to_string());
        Ok(())
    }

    /// Return all revisions for `node_id` in chronological order.
    pub fn blame(&self, node_id: &str) -> Vec<&SpecRevision> {
        self.revisions
            .iter()
            .filter(|r| r.node_id == node_id)
            .collect()
    }

    /// Return the full append-only revision log.
    pub fn log(&self) -> &[SpecRevision] {
        &self.revisions
    }

    /// Compare two recorded revisions.
    pub fn diff(&self, from_rev: &str, to_rev: &str) -> Result<SpecDiff> {
        let Some(&i_from) = self.rev_index.get(from_rev) else {
            bail!("unknown revision '{from_rev}'");
        };
        let Some(&i_to) = self.rev_index.get(to_rev) else {
            bail!("unknown revision '{to_rev}'");
        };
        let a = &self.revisions[i_from];
        let b = &self.revisions[i_to];
        Ok(SpecDiff {
            from_rev: a.rev_id.clone(),
            to_rev: b.rev_id.clone(),
            same_node: a.node_id == b.node_id,
            hash_changed: a.statement_hash != b.statement_hash,
            from_kind: a.kind,
            to_kind: b.kind,
            from_summary: a.summary.clone(),
            to_summary: b.summary.clone(),
        })
    }

    /// Detect unconfirmed drift revisions and incomplete node bindings
    /// (`implemented_by`, `produces_asset`, `verified_by`).
    pub fn detect_drift(&self) -> Vec<SpecDriftFinding> {
        let mut findings = Vec::new();
        for rev in &self.revisions {
            if rev.kind.requires_human_confirm() && !rev.confirmed {
                let code = match rev.kind {
                    SpecRevisionKind::AgentDrift => "unconfirmed-agent-drift",
                    SpecRevisionKind::OutOfScopeSubstitution => "unconfirmed-out-of-scope-substitution",
                    _ => "unconfirmed-revision",
                };
                findings.push(SpecDriftFinding {
                    node_id: rev.node_id.clone(),
                    rev_id: Some(rev.rev_id.clone()),
                    code: code.to_string(),
                    message: format!(
                        "revision '{}' ({:?}) by {:?} requires HumanPrincipal confirmation",
                        rev.rev_id, rev.kind, rev.actor
                    ),
                });
            }
        }

        for node in self.nodes.values() {
            if node.implemented_by.is_empty() {
                findings.push(SpecDriftFinding {
                    node_id: node.id.clone(),
                    rev_id: node.head_rev_id.clone(),
                    code: "missing-implemented-by".to_string(),
                    message: format!("spec:Node '{}' has no implemented_by link", node.id),
                });
            }
            if node.produces_asset.is_empty() {
                findings.push(SpecDriftFinding {
                    node_id: node.id.clone(),
                    rev_id: node.head_rev_id.clone(),
                    code: "missing-produces-asset".to_string(),
                    message: format!("spec:Node '{}' has no produces_asset link", node.id),
                });
            }
            if node.verified_by.is_empty() {
                findings.push(SpecDriftFinding {
                    node_id: node.id.clone(),
                    rev_id: node.head_rev_id.clone(),
                    code: "missing-verified-by".to_string(),
                    message: format!("spec:Node '{}' has no verified_by receipt link", node.id),
                });
            }
        }
        findings
    }

    /// Gate check for `node_id`: returns `Ok(())` only if there are no unconfirmed
    /// drift revisions and all three provenance links exist.
    pub fn ask_gate(&self, node_id: &str) -> Result<(), Vec<String>> {
        if !self.nodes.contains_key(node_id) {
            return Err(vec![format!("unknown spec node '{node_id}'")]);
        }
        let reasons: Vec<String> = self
            .detect_drift()
            .into_iter()
            .filter(|f| f.node_id == node_id)
            .map(|f| format!("[{}] {}", f.code, f.message))
            .collect();
        if reasons.is_empty() {
            Ok(())
        } else {
            Err(reasons)
        }
    }

    /// Confirm a revision. Only `SpecActorKind::HumanPrincipal` is permitted to confirm.
    pub fn confirm_revision(&mut self, rev_id: &str, actor: SpecActorKind) -> Result<()> {
        if actor != SpecActorKind::HumanPrincipal {
            bail!(
                "only HumanPrincipal may confirm revision '{rev_id}'; SoftwareAgent confirmation rejected"
            );
        }
        let Some(&idx) = self.rev_index.get(rev_id) else {
            bail!("unknown revision '{rev_id}'");
        };
        let rev = &mut self.revisions[idx];
        rev.confirmed = true;
        rev.confirmed_by = Some(SpecActorKind::HumanPrincipal);
        Ok(())
    }

    /// Export the specification graph in canonical line-mode Turtle using `spec:` and `hc:`.
    pub fn to_turtle(&self) -> String {
        let mut w = TurtleWriter::new().line_mode();
        w.add_prefix("spec", "https://audit.dev/spec#");
        w.add_prefix("hc", "https://audit.dev/human-centric#");

        for node in self.nodes.values() {
            let n_iri = format!("spec:node_{}", normalize_node_slug(&node.id));
            w.triple(&n_iri, "a", Term::iri("spec:Node"));
            w.triple(&n_iri, "spec:nodeSlug", Term::lit(normalize_node_slug(&node.id)));
            w.triple(&n_iri, "rdfs:label", Term::lit(&node.title));
            if let Some(head) = &node.head_rev_id {
                w.triple(&n_iri, "spec:hasHead", Term::iri(format!("spec:rev_{}", slugify(head))));
            }
            for sym in &node.implemented_by {
                w.triple(&n_iri, "spec:implementedBy", Term::lit(sym));
            }
            for asset in &node.produces_asset {
                w.triple(&n_iri, "spec:producesAsset", Term::lit(asset));
            }
            for rec in &node.verified_by {
                w.triple(&n_iri, "spec:verifiedBy", Term::lit(rec));
            }
            let has_unconfirmed_drift = self
                .revisions
                .iter()
                .any(|r| r.node_id == node.id && r.kind.requires_human_confirm() && !r.confirmed);
            let status = if has_unconfirmed_drift {
                "disputed"
            } else if node.implemented_by.is_empty()
                || node.produces_asset.is_empty()
                || node.verified_by.is_empty()
            {
                "active"
            } else {
                "confirmed"
            };
            w.triple(&n_iri, "spec:nodeStatus", Term::lit(status));
        }

        for rev in &self.revisions {
            let r_iri = format!("spec:rev_{}", slugify(&rev.rev_id));
            let n_iri = format!("spec:node_{}", normalize_node_slug(&rev.node_id));
            w.triple(&r_iri, "a", Term::iri("spec:Revision"));
            w.triple(&r_iri, "spec:revisionOf", Term::iri(&n_iri));
            w.triple(&n_iri, "spec:hasRevision", Term::iri(&r_iri));
            w.triple(&r_iri, "spec:revisionNumber", Term::int(rev.revision_number as i64));
            if let Some(pred) = &rev.predecessor {
                w.triple(&r_iri, "spec:predecessor", Term::iri(format!("spec:rev_{}", slugify(pred))));
            }
            w.triple(&r_iri, "spec:changeKind", Term::iri(rev.kind.as_iri()));
            w.triple(&r_iri, "spec:attributedTo", Term::iri(rev.actor.as_iri()));
            w.triple(&r_iri, "spec:statementText", Term::lit(&rev.summary));
            w.triple(&r_iri, "spec:statementHash", Term::lit(&rev.statement_hash));
            w.triple(
                &r_iri,
                "spec:requiresUserConfirm",
                Term::bool(rev.kind.requires_human_confirm() && !rev.confirmed),
            );
        }

        w.render()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ingest_markdown_and_link_lifecycle_passes_gate() {
        let mut g = SpecGraph::new();
        let md = "# Rendering\nMust support holographic 10D v2.\n\n## Audio\nBinaural HRTF output.\n";
        let ids = g.ingest_markdown("spec.md", md, SpecActorKind::HumanPrincipal);
        assert_eq!(ids.len(), 2);

        let n = &ids[0];
        assert!(g.ask_gate(n).is_err());
        g.link_symbol(n, "qualia_core_db::container_10d::upgrade_legacy_10d_to_holographic_v2").unwrap();
        g.link_asset(n, "scene.10d").unwrap();
        g.link_receipt(n, "receipt_001").unwrap();
        assert!(g.ask_gate(n).is_ok());

        let ttl = g.to_turtle();
        assert!(ttl.contains("spec:Node"));
        assert!(ttl.contains("spec:implementedBy"));
        assert!(ttl.contains("spec:producesAsset"));
        assert!(ttl.contains("spec:verifiedBy"));
        assert!(ttl.contains("spec:nodeStatus \"confirmed\""));
    }

    #[test]
    fn agent_cannot_confirm_drift_and_human_can() {
        let mut g = SpecGraph::new();
        let ids = g.ingest_markdown("plan.md", "# Core\nKeep pure CDP.", SpecActorKind::HumanPrincipal);
        let n = &ids[0];
        g.link_symbol(n, "cdp::Client").unwrap();
        g.link_asset(n, "report.q42").unwrap();
        g.link_receipt(n, "rcpt_1").unwrap();

        // Agent tries to sneak in confirmed=true on AgentDrift — must stay unconfirmed.
        let r2 = g
            .record_revision(
                n,
                SpecRevisionKind::AgentDrift,
                SpecActorKind::SoftwareAgent,
                "Substitute mock response",
                true,
            )
            .unwrap();
        assert!(g.detect_drift().iter().any(|f| f.code == "unconfirmed-agent-drift"));
        assert!(g.ask_gate(n).is_err());

        // SoftwareAgent confirmation MUST be rejected.
        assert!(g.confirm_revision(&r2, SpecActorKind::SoftwareAgent).is_err());
        assert!(g.ask_gate(n).is_err());

        // HumanPrincipal confirmation succeeds and clears gate.
        g.confirm_revision(&r2, SpecActorKind::HumanPrincipal).unwrap();
        assert!(g.ask_gate(n).is_ok());

        let blame = g.blame(n);
        assert_eq!(blame.len(), 2);
        assert_eq!(blame[1].predecessor.as_deref(), Some(blame[0].rev_id.as_str()));

        let diff = g.diff(&blame[0].rev_id, &blame[1].rev_id).unwrap();
        assert!(diff.same_node);
        assert!(diff.hash_changed);
        assert_eq!(g.log().len(), 2);
    }

    #[test]
    fn detect_drift_flags_out_of_scope_substitution_and_missing_links() {
        let mut g = SpecGraph::new();
        let r = g
            .record_revision(
                "node_x",
                SpecRevisionKind::OutOfScopeSubstitution,
                SpecActorKind::SoftwareAgent,
                "Deferred to later phase",
                false,
            )
            .unwrap();
        let codes: Vec<String> = g.detect_drift().into_iter().map(|f| f.code).collect();
        assert!(codes.contains(&"unconfirmed-out-of-scope-substitution".to_string()));
        assert!(codes.contains(&"missing-implemented-by".to_string()));
        assert!(codes.contains(&"missing-produces-asset".to_string()));
        assert!(codes.contains(&"missing-verified-by".to_string()));
        assert!(!r.is_empty());
    }
}
