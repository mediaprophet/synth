// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Internal helpers for scorecard validation, gate line items, bottleneck
//! selection, non-punitive coaching sanitization, and canonical SHA-256 sealing.

use std::collections::BTreeMap;

use crate::behavior_harness::verify_behavioral_proof_bundle;
use crate::guidance_card::VisualSimilarityVerdict;
use crate::types::{is_valid_sha256_hex, sha256_hex, GamError, BPS_ONE};

use super::{
    DeliveryScorecard, LineItemStatus, ScorecardEvaluationInput, ScorecardLineItem,
    ScorecardViewPersona, SCORECARD_DOMAIN_TAG,
};

pub(crate) fn collapse_line_item_passes(items: &[ScorecardLineItem]) -> BTreeMap<&str, bool> {
    let mut map: BTreeMap<&str, bool> = BTreeMap::new();
    for item in items {
        let passed = item.satisfies_gate();
        map.entry(item.requirement_id.as_str())
            .and_modify(|p| *p &= passed)
            .or_insert(passed);
    }
    map
}

pub(crate) fn ethics_line_item(passed: bool, profile_label: String) -> ScorecardLineItem {
    ScorecardLineItem {
        requirement_id: "ethics-hard-floor".into(),
        is_mandatory: true,
        status: if passed { LineItemStatus::Pass } else { LineItemStatus::Fail },
        offending_subpart_id: (!passed).then_some(profile_label),
        delta_to_pass_text: (!passed).then(|| "EthicsAndRightsCompliance must equal 10000 bps".into()),
        remediation_action: (!passed).then(|| "Resolve licensing, attribution, or rights compliance items.".into()),
        diagnostic_artifact_uri: None,
        steward_attestation_did: None,
    }
}

pub(crate) fn capability_line_item(passed: bool, actual: u64, min_bps: u64) -> ScorecardLineItem {
    ScorecardLineItem {
        requirement_id: "capability-mastery-gate".into(),
        is_mandatory: true,
        status: if passed { LineItemStatus::Pass } else { LineItemStatus::Fail },
        offending_subpart_id: None,
        delta_to_pass_text: (!passed).then(|| format!("composite {actual} bps vs min {min_bps} bps")),
        remediation_action: (!passed).then(|| "Invoke and wire required Synth capabilities before final submission.".into()),
        diagnostic_artifact_uri: None,
        steward_attestation_did: None,
    }
}

fn validate_visual_verdict(
    vis: &VisualSimilarityVerdict,
    bound_artifact_sha256: &str,
    locked_card_sha256: Option<&str>,
) -> Result<(), GamError> {
    if vis.card_id.trim().is_empty() {
        return Err(GamError::Invariant(
            "visual_verdict.card_id must not be empty".into(),
        ));
    }
    if !is_valid_sha256_hex(&vis.card_sha256) {
        return Err(GamError::InvalidDigest(
            "visual_verdict.card_sha256 must be lowercase 64-hex".into(),
        ));
    }
    if let Some(expected_card_sha) = locked_card_sha256 {
        if vis.card_sha256 != expected_card_sha {
            return Err(GamError::InvalidDigest(
                "visual_verdict.card_sha256 does not match contract.locked_guidance_card_sha256"
                    .into(),
            ));
        }
    }
    if !is_valid_sha256_hex(&vis.artifact_sha256) || vis.artifact_sha256 != bound_artifact_sha256 {
        return Err(GamError::InvalidDigest(
            "visual_verdict.artifact_sha256 does not match bound_artifact_sha256".into(),
        ));
    }
    if vis.recomputed_composite_bps > BPS_ONE || vis.effective_composite_bps > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "visual_verdict composite bps ({} / {}) exceeds {BPS_ONE}",
            vis.effective_composite_bps, vis.recomputed_composite_bps
        )));
    }
    if vis.effective_composite_bps > vis.recomputed_composite_bps {
        return Err(GamError::Invariant(format!(
            "visual_verdict.effective_composite_bps ({}) exceeds recomputed_composite_bps ({})",
            vis.effective_composite_bps, vis.recomputed_composite_bps
        )));
    }
    let expected_pass = !vis.triggers_target_art_divergence && !vis.triggers_shader_bypass;
    if vis.passed != expected_pass {
        return Err(GamError::Invariant(format!(
            "visual_verdict.passed ({}) contradicts rule flags (divergence={}, shader_bypass={})",
            vis.passed, vis.triggers_target_art_divergence, vis.triggers_shader_bypass
        )));
    }
    Ok(())
}

pub(crate) fn validate_eval_inputs(input: &ScorecardEvaluationInput) -> Result<(), GamError> {
    if input.scorecard_id.trim().is_empty() || input.submitted_by.trim().is_empty() {
        return Err(GamError::MissingMandatoryMetric(
            "scorecard_id and submitted_by must not be empty".into(),
        ));
    }
    if input.attempt_number == 0 {
        return Err(GamError::Invariant("attempt_number must be >= 1".into()));
    }
    if !is_valid_sha256_hex(&input.bound_artifact_sha256) {
        return Err(GamError::InvalidDigest("bound_artifact_sha256 invalid".into()));
    }
    for (label, v) in [
        ("capability_gate.composite_bps", input.capability_gate.composite_bps),
        ("capability_gate.required_coverage_bps", input.capability_gate.required_coverage_bps),
        ("pareto_bottleneck_bps", input.pareto_bottleneck_bps),
    ] {
        if v > BPS_ONE {
            return Err(GamError::Invariant(format!("{label} {v} exceeds {BPS_ONE}")));
        }
    }
    if let Some(cap_sha) = &input.capability_gate.bound_artifact_sha256 {
        if !is_valid_sha256_hex(cap_sha) || cap_sha != &input.bound_artifact_sha256 {
            return Err(GamError::InvalidDigest(
                "capability_gate.bound_artifact_sha256 does not match bound_artifact_sha256".into(),
            ));
        }
    }
    for item in &input.objective_line_items {
        if item.is_mandatory
            && item.status == LineItemStatus::Waived
            && !item.has_valid_steward_attestation()
        {
            return Err(GamError::Invariant(format!(
                "mandatory line item '{}' cannot be Waived without a valid did:qi steward_attestation_did",
                item.requirement_id
            )));
        }
    }
    if let Some(vis) = &input.visual_verdict {
        validate_visual_verdict(
            vis,
            &input.bound_artifact_sha256,
            input.contract.locked_guidance_card_sha256.as_deref(),
        )?;
    }
    if let Some(bundle) = &input.behavioral_bundle {
        verify_behavioral_proof_bundle(bundle)?;
        if bundle.artifact_sha256 != input.bound_artifact_sha256 {
            return Err(GamError::InvalidDigest(
                "behavioral_bundle.artifact_sha256 does not match bound_artifact_sha256".into(),
            ));
        }
        if bundle.actor_kind != input.actor_kind {
            return Err(GamError::Invariant(
                "behavioral_bundle.actor_kind does not match scorecard actor_kind".into(),
            ));
        }
    }
    Ok(())
}

pub(crate) fn eval_visual_gate(
    input: &ScorecardEvaluationInput,
    line_items: &mut Vec<ScorecardLineItem>,
) -> (bool, Option<u64>) {
    match &input.visual_verdict {
        Some(v) => {
            line_items.push(ScorecardLineItem {
                requirement_id: "visual-guidance-card".into(),
                is_mandatory: input.contract.visual_guidance_required,
                status: if v.passed { LineItemStatus::Pass } else { LineItemStatus::Fail },
                offending_subpart_id: (!v.passed).then(|| v.card_id.clone()),
                delta_to_pass_text: (!v.passed).then(|| v.triggered_rules.join(", ")),
                remediation_action: (!v.passed).then(|| "Inspect diff_lightbox.png and refine silhouette, lighting, or internal slices.".into()),
                diagnostic_artifact_uri: Some("diff_lightbox.png".into()),
                steward_attestation_did: None,
            });
            (!input.contract.visual_guidance_required || v.passed, Some(v.effective_composite_bps))
        }
        None if input.contract.visual_guidance_required => {
            line_items.push(ScorecardLineItem {
                requirement_id: "visual-guidance-card".into(),
                is_mandatory: true,
                status: LineItemStatus::Fail,
                offending_subpart_id: None,
                delta_to_pass_text: Some("missing VisualSimilarityVerdict".into()),
                remediation_action: Some("Capture actual lightbox against locked VisualGuidanceCard.".into()),
                diagnostic_artifact_uri: None,
                steward_attestation_did: None,
            });
            (false, None)
        }
        None => (true, None),
    }
}

pub(crate) fn eval_behavioral_gate(
    input: &ScorecardEvaluationInput,
    line_items: &mut Vec<ScorecardLineItem>,
) -> bool {
    match &input.behavioral_bundle {
        Some(b) => {
            for o in &b.outcomes {
                line_items.push(ScorecardLineItem {
                    requirement_id: o.test_id.clone(),
                    is_mandatory: o.is_mandatory,
                    status: if o.passed { LineItemStatus::Pass } else { LineItemStatus::Fail },
                    offending_subpart_id: None,
                    delta_to_pass_text: (!o.failed_checks.is_empty()).then(|| o.failed_checks.join(", ")),
                    remediation_action: o.coaching_hints.first().cloned(),
                    diagnostic_artifact_uri: None,
                    steward_attestation_did: None,
                });
            }
            !input.contract.behavioral_suite_required || b.all_mandatory_passed
        }
        None if input.contract.behavioral_suite_required => {
            line_items.push(ScorecardLineItem {
                requirement_id: "behavioral-test-suite".into(),
                is_mandatory: true,
                status: LineItemStatus::Fail,
                offending_subpart_id: None,
                delta_to_pass_text: Some("missing BehavioralSimulationProofBundle".into()),
                remediation_action: Some("Run headless behavioral verification pack before submission.".into()),
                diagnostic_artifact_uri: None,
                steward_attestation_did: None,
            });
            false
        }
        None => true,
    }
}

pub(crate) fn compute_delivery_bottleneck(
    visual_required: bool,
    visual_bps: Option<u64>,
    work_meta_bps: u64,
    capability_bps: u64,
    pareto_bps: u64,
) -> (String, u64) {
    let mut best = ("work_meta", work_meta_bps);
    if let Some(v) = visual_bps.or(visual_required.then_some(0)) {
        if v < best.1 {
            best = ("visual", v);
        }
    }
    if capability_bps < best.1 {
        best = ("capability", capability_bps);
    }
    if pareto_bps < best.1 {
        best = ("pareto", pareto_bps);
    }
    (best.0.into(), best.1)
}

pub(crate) fn collect_coaching_hints(
    input: &ScorecardEvaluationInput,
    persona: ScorecardViewPersona,
    bottleneck_axis: &str,
) -> Vec<String> {
    let mut hints = Vec::new();
    hints.push(format!("Focus next on improving the {bottleneck_axis} dimension."));
    if let Some(bundle) = &input.behavioral_bundle {
        hints.extend(bundle.coaching_hints.iter().cloned());
    }
    hints.extend(input.capability_gate.coaching_tips.iter().cloned());
    if persona == ScorecardViewPersona::HumanCreatorView {
        sanitize_human_hints(&hints)
    } else {
        hints
    }
}

pub(crate) fn sanitize_human_hints(hints: &[String]) -> Vec<String> {
    const FORBIDDEN: [&str; 4] = ["slash", "quarantine", "penal", "disqualif"];
    hints
        .iter()
        .filter(|h| {
            let low = h.to_ascii_lowercase();
            !FORBIDDEN.iter().any(|w| low.contains(w))
        })
        .cloned()
        .collect()
}

pub(crate) fn compute_scorecard_digest(card: &DeliveryScorecard) -> Result<String, GamError> {
    let mut copy = card.clone();
    copy.sealed_digest_sha256 = String::new();
    let encoded = serde_json::to_vec(&copy).map_err(|e| GamError::Serialization(e.to_string()))?;
    let mut buf = Vec::with_capacity(SCORECARD_DOMAIN_TAG.len() + 8 + encoded.len());
    buf.extend_from_slice(SCORECARD_DOMAIN_TAG);
    buf.extend_from_slice(&(encoded.len() as u64).to_be_bytes());
    buf.extend_from_slice(&encoded);
    Ok(sha256_hex(&buf))
}
