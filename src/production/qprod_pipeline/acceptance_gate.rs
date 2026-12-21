// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Stage-2 -> Stage-7 acceptance audit gate (`qprod:SealReadyChronicleElementShape`)
//! and Stage-9 `QBDL` v1 4 KB-aligned Chronicle seal verification.

use super::stages::{QprodPipelineLedger, QprodStage};
use crate::production::ontological_verify::{
    verify_hmc_ontological_index_file, HmcOntologicalIndexReport,
    DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES,
};
use qualia_core_db::bundle::CommonsMaturityTier;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

/// Input parcel inventory audited at `STAGE-7:ACCEPT` against all 5 strata of
/// `qprod:SealReadyChronicleElementShape`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealReadyAuditInput {
    /// Stratum 1: Holographic `.10d` v2 spatial/geometric form parcel URI.
    pub geometry_10d_uri: Option<String>,
    /// Stratum 2a: Physical matter `.m64` parcel URI.
    pub matter_m64_uri: Option<String>,
    /// Stratum 2b: Full-spectrum `.emf` or `.qac` wavefield parcel URI.
    pub wavefield_emf_or_qac_uri: Option<String>,
    /// Stratum 3a: Temporal/kinetic `.vibe` weave parcel URI.
    pub temporal_vibe_uri: Option<String>,
    /// Stratum 3b: Explicit temporal/kinetic execution bounds declared.
    #[serde(default)]
    pub temporal_bounds_defined: bool,
    /// Stratum 4a: Semantic `.q42` knowledge volume URI.
    pub knowledge_q42_uri: Option<String>,
    /// Stratum 4b: W3C Web Annotation (`oa:`) anchor URIs bound to the `.q42` graph.
    #[serde(default)]
    pub oa_annotation_anchors: Vec<String>,
    /// Stratum 5a: `dcterms:creator` attribution identifier.
    pub dcterms_creator: Option<String>,
    /// Stratum 5b: `prov:wasAttributedTo` provenance link.
    pub prov_was_attributed_to: Option<String>,
    /// Stratum 5c: `odrl:Policy` / SPDX license identifier (e.g. `CC-BY-NC-ND-4.0`, `PC-PAYDOWN-1.0`).
    pub odrl_license_policy: Option<String>,
    /// Claimed Commons Maturity Tier (`M0`..=`M3`).
    pub maturity_tier: CommonsMaturityTier,
    /// True if attested solely by a probabilistic agent without natural-person specialist sign-off.
    #[serde(default)]
    pub attested_solely_by_probabilistic_agent: bool,
    /// True if any surface still relies on legacy sRGB HEX color fallbacks.
    #[serde(default)]
    pub uses_legacy_hex_color_fallback: bool,
    /// Natural-person specialist steward DID (required for `M2`/`M3`).
    pub human_steward_did: Option<String>,
}

/// Per-stratum diagnostic result for `qprod:SealReadyChronicleElementShape`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StratumCheckResult {
    pub stratum_index: u8,
    pub stratum_name: String,
    pub passed: bool,
    pub detail: String,
}

/// Deterministic audit report emitted by `STAGE-7:ACCEPT`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcceptanceAuditReport {
    pub shape_iri: String,
    pub passed: bool,
    pub maturity_tier: CommonsMaturityTier,
    pub strata: Vec<StratumCheckResult>,
    pub violations: Vec<String>,
    pub audit_sha256: String,
}

/// Verified seal receipt emitted by `STAGE-9:SEAL-STREAM`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealStreamReport {
    pub stage: String,
    pub chronicle_did: String,
    pub hmc_path: String,
    pub hmc_sha256: String,
    pub maturity_tier: String,
    pub page_aligned_4096: bool,
    pub total_bundle_bytes: u64,
    pub bytes_read: u64,
    pub range_reads: usize,
    pub tier_chunk_count: usize,
    pub entity_count: usize,
}

fn non_empty(opt: &Option<String>) -> bool {
    opt.as_deref().is_some_and(|s| !s.trim().is_empty())
}

/// Evaluate all 5 strata of `qprod:SealReadyChronicleElementShape` plus fail-closed
/// `M2`/`M3` human-attestation and spectral-honesty invariants.
pub fn evaluate_acceptance_gate(
    ledger: &QprodPipelineLedger,
    input: &SealReadyAuditInput,
) -> AcceptanceAuditReport {
    let mut violations = Vec::new();

    if ledger.specify_brief.is_none() {
        violations.push("Missing Stage-2 specification brief in pipeline ledger".into());
    }
    if ledger.plan_blueprint.is_none() {
        violations.push("Missing Stage-3 parcel blueprint in pipeline ledger".into());
    }

    // Stratum 1: .10d Holographic spatial/geometric form
    let s1_ok = non_empty(&input.geometry_10d_uri)
        && input
            .geometry_10d_uri
            .as_deref()
            .is_some_and(|u| u.to_ascii_lowercase().contains(".10d"));
    let s1_detail = if s1_ok {
        format!(
            "Holographic .10d parcel present ({})",
            input.geometry_10d_uri.as_deref().unwrap_or_default()
        )
    } else {
        let msg = "Stratum 1 (.10d): missing Holographic .10d spatial parcel URI".to_string();
        violations.push(msg.clone());
        msg
    };

    // Stratum 2: .m64 matter + .emf/.qac wavefield
    let s2_m64 = non_empty(&input.matter_m64_uri);
    let s2_wave = non_empty(&input.wavefield_emf_or_qac_uri);
    let s2_ok = s2_m64 && s2_wave;
    let s2_detail = if s2_ok {
        format!(
            "Physical matter (.m64) and wavefield (.emf/.qac) bound ({} + {})",
            input.matter_m64_uri.as_deref().unwrap_or_default(),
            input.wavefield_emf_or_qac_uri.as_deref().unwrap_or_default()
        )
    } else {
        let msg = "Stratum 2 (.m64/.emf/.qac): requires both .m64 matter and .emf or .qac wavefield parcel URIs".to_string();
        violations.push(msg.clone());
        msg
    };

    // Stratum 3: Temporal / .vibe bounds
    let s3_ok = non_empty(&input.temporal_vibe_uri) && input.temporal_bounds_defined;
    let s3_detail = if s3_ok {
        format!(
            "Temporal/kinetic .vibe weave and bounds declared ({})",
            input.temporal_vibe_uri.as_deref().unwrap_or_default()
        )
    } else {
        let msg = "Stratum 3 (temporal/.vibe): requires .vibe parcel URI and explicit temporal_bounds_defined=true".to_string();
        violations.push(msg.clone());
        msg
    };

    // Stratum 4: .q42 + oa: annotation anchors
    let has_valid_oa = input
        .oa_annotation_anchors
        .iter()
        .any(|a| !a.trim().is_empty());
    let s4_ok = non_empty(&input.knowledge_q42_uri) && has_valid_oa;
    let s4_detail = if s4_ok {
        format!(
            "Knowledge .q42 volume ({}) linked with {} oa: anchor(s)",
            input.knowledge_q42_uri.as_deref().unwrap_or_default(),
            input.oa_annotation_anchors.len()
        )
    } else {
        let msg = "Stratum 4 (.q42 + oa:): requires .q42 volume URI and at least one oa: annotation anchor".to_string();
        violations.push(msg.clone());
        msg
    };

    // Stratum 5: dcterms: / prov: / odrl: license & provenance
    let s5_ok = non_empty(&input.dcterms_creator)
        && non_empty(&input.prov_was_attributed_to)
        && non_empty(&input.odrl_license_policy);
    let s5_detail = if s5_ok {
        format!(
            "Rights & provenance verified (dcterms:creator={}, odrl={})",
            input.dcterms_creator.as_deref().unwrap_or_default(),
            input.odrl_license_policy.as_deref().unwrap_or_default()
        )
    } else {
        let msg = "Stratum 5 (dcterms:/prov:/odrl:): requires dcterms:creator, prov:wasAttributedTo, and odrl:Policy license".to_string();
        violations.push(msg.clone());
        msg
    };

    // Fail-closed M2/M3 maturity & honesty invariants
    if input.maturity_tier >= CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled {
        if input.attested_solely_by_probabilistic_agent {
            violations.push(format!(
                "Fail-closed maturity violation: {} cannot be attested solely by a probabilistic agent",
                input.maturity_tier.as_canonical_tag()
            ));
        }
        if !non_empty(&input.human_steward_did) {
            violations.push(format!(
                "Fail-closed maturity violation: {} requires a natural-person human_steward_did",
                input.maturity_tier.as_canonical_tag()
            ));
        }
        if input.uses_legacy_hex_color_fallback {
            violations.push(format!(
                "Fail-closed spectral violation: {} forbids legacy HEX color fallback",
                input.maturity_tier.as_canonical_tag()
            ));
        }
    }

    let strata = vec![
        StratumCheckResult {
            stratum_index: 1,
            stratum_name: "Spatial Form (.10d)".into(),
            passed: s1_ok,
            detail: s1_detail,
        },
        StratumCheckResult {
            stratum_index: 2,
            stratum_name: "Matter & Wavefields (.m64/.emf/.qac)".into(),
            passed: s2_ok,
            detail: s2_detail,
        },
        StratumCheckResult {
            stratum_index: 3,
            stratum_name: "Temporal & Kinetic Bounds (.vibe)".into(),
            passed: s3_ok,
            detail: s3_detail,
        },
        StratumCheckResult {
            stratum_index: 4,
            stratum_name: "Semantic Graph & Annotations (.q42 + oa:)".into(),
            passed: s4_ok,
            detail: s4_detail,
        },
        StratumCheckResult {
            stratum_index: 5,
            stratum_name: "Rights & Provenance (dcterms:/prov:/odrl:)".into(),
            passed: s5_ok,
            detail: s5_detail,
        },
    ];

    let passed = violations.is_empty();
    let digest_material = serde_json::json!({
        "chronicle_did": ledger.chronicle_did,
        "input": input,
        "passed": passed,
        "violations": violations,
    });
    let audit_sha256 = format!(
        "{:x}",
        Sha256::digest(digest_material.to_string().as_bytes())
    );

    AcceptanceAuditReport {
        shape_iri: "qprod:SealReadyChronicleElementShape".into(),
        passed,
        maturity_tier: input.maturity_tier,
        strata,
        violations,
        audit_sha256,
    }
}

/// Run the `STAGE-7:ACCEPT` gate on a ledger positioned at `Stage7Accept`.
pub fn apply_acceptance_gate(
    ledger: &mut QprodPipelineLedger,
    input: &SealReadyAuditInput,
) -> Result<AcceptanceAuditReport, String> {
    if let Some(reason) = &ledger.safeguard_halt_reason {
        return Err(format!(
            "Pipeline is paused under safeguard_halt: {reason}"
        ));
    }
    if ledger.current_stage != QprodStage::Stage7Accept {
        return Err(format!(
            "Acceptance gate requires pipeline stage STAGE-7:ACCEPT (current stage is {})",
            ledger.current_stage.code()
        ));
    }
    let report = evaluate_acceptance_gate(ledger, input);
    if report.passed {
        ledger.acceptance_passed = true;
        ledger.acceptance_digest_sha256 = Some(report.audit_sha256.clone());
        Ok(report)
    } else {
        ledger.acceptance_passed = false;
        ledger.acceptance_digest_sha256 = None;
        Err(format!(
            "STAGE-7:ACCEPT rejected ({}): {}",
            report.shape_iri,
            report.violations.join("; ")
        ))
    }
}

/// Verify a 4 KB-aligned `QBDL` v1 `.hmc` Chronicle via [`verify_hmc_ontological_index_file`]
/// and seal the pipeline at `STAGE-9:SEAL-STREAM`.
pub fn verify_and_seal_chronicle_stage9(
    ledger: &mut QprodPipelineLedger,
    hmc_path: &Path,
    max_index_bytes: Option<u64>,
    actor: impl Into<String>,
) -> Result<SealStreamReport, String> {
    if let Some(reason) = &ledger.safeguard_halt_reason {
        return Err(format!(
            "Pipeline is paused under safeguard_halt: {reason}"
        ));
    }
    if !ledger.acceptance_passed {
        return Err(
            "Cannot execute STAGE-9:SEAL-STREAM before passing STAGE-7:ACCEPT gate".into(),
        );
    }
    if !matches!(
        ledger.current_stage,
        QprodStage::Stage8Derive | QprodStage::Stage9SealAndStream
    ) {
        return Err(format!(
            "STAGE-9:SEAL-STREAM requires pipeline at STAGE-8:DERIVE or STAGE-9:SEAL-STREAM (current stage is {})",
            ledger.current_stage.code()
        ));
    }

    let budget = max_index_bytes.unwrap_or(DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES);
    let idx_report: HmcOntologicalIndexReport =
        verify_hmc_ontological_index_file(hmc_path, budget)?;
    if !idx_report.page_aligned_4096 {
        return Err("Chronicle .hmc failed 4 KB page alignment check for STAGE-9:SEAL-STREAM".into());
    }

    let hmc_bytes = std::fs::read(hmc_path)
        .map_err(|e| format!("Failed reading .hmc '{}' for seal digest: {e}", hmc_path.display()))?;
    let hmc_sha256 = format!("{:x}", Sha256::digest(&hmc_bytes));

    if ledger.current_stage == QprodStage::Stage8Derive {
        ledger.advance_to(
            QprodStage::Stage9SealAndStream,
            actor,
            format!(
                "Sealed 4 KB-aligned QBDL v1 Chronicle ({}, {})",
                idx_report.chronicle_did, idx_report.maturity_tier
            ),
        )?;
    }

    let path_str = hmc_path.to_string_lossy().to_string();
    ledger.sealed_hmc_path = Some(path_str.clone());
    ledger.sealed_hmc_sha256 = Some(hmc_sha256.clone());

    Ok(SealStreamReport {
        stage: QprodStage::Stage9SealAndStream.code().into(),
        chronicle_did: idx_report.chronicle_did,
        hmc_path: path_str,
        hmc_sha256,
        maturity_tier: idx_report.maturity_tier,
        page_aligned_4096: idx_report.page_aligned_4096,
        total_bundle_bytes: idx_report.total_bundle_bytes,
        bytes_read: idx_report.bytes_read,
        range_reads: idx_report.range_reads,
        tier_chunk_count: idx_report.tier_chunk_count,
        entity_count: idx_report.entity_count,
    })
}
