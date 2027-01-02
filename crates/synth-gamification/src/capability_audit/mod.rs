// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Deterministic Synth Capability Utilization Auditor (Doc 15 v2.9, Doc 18,
//! `HACK-03`): 11 task archetypes, 14 corroboration families, 5-level `L0`–`L4`
//! proficiency rubric, 5-axis exact integer-`bps` scoring, `Expected`-only
//! waivers, non-diluting `OptionalMastery` uplift, input-origin provenance
//! firewall, Rules `23a`–`23d` & `P6`, and strict `NaturalPerson` immunity.

pub mod matrix;
pub mod rules;
pub mod schema;
pub mod scoring;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_adversarial;

use std::collections::BTreeMap;

use crate::types::{div_round_bankers_u128, is_valid_sha256_hex, GamError, BPS_ONE};

pub use matrix::{
    default_capability_profile, scaled_capability_profile, CapabilityFamily, TaskArchetype,
};
pub use schema::{
    CapabilityAuditInput, CapabilityExpectation, CapabilityMasteryGrade, CapabilityObligationTier,
    CapabilityRuleEvaluation, CapabilityUtilizationReport, CapabilityWaiver, DiscoveryTelemetry,
    MissedCapabilityFinding, TaskCapabilityProfile, ToolInvocationObservation,
    ToolInvocationRating, ToolProficiencyLevel, AWARD_CODE_FULL_SYNTH_MASTERY,
    DEFAULT_MIN_ABLATION_RMS_DELTA_BPS, DEFAULT_MIN_STRUCTURAL_MASS_DELTA_BPS,
    DEFAULT_MIN_TEXTURE_ENTROPY_MILLI_BITS, MAX_OPTIONAL_UPLIFT_BPS, OPTIONAL_UPLIFT_L3_BPS,
    OPTIONAL_UPLIFT_L4_BPS, RULE_P6_MIN_COMPOSITE_BPS,
};
pub use scoring::{
    capability_id_matches, classify_mastery_grade, compute_composite_bps,
    is_canonical_diagnostic_tool, DIAGNOSTIC_TOOL_ALLOWLIST,
};

/// Execute the full deterministic capability utilization audit (`Doc 15`, `Doc 18`, `HACK-03`).
pub fn audit_capability_utilization(
    profile: &TaskCapabilityProfile,
    input: &CapabilityAuditInput,
) -> Result<CapabilityUtilizationReport, GamError> {
    if profile.min_capability_utilization_bps > BPS_ONE {
        return Err(GamError::Invariant("min_capability_utilization_bps exceeds 10000".into()));
    }
    if !is_valid_sha256_hex(&input.bound_artifact_sha256) {
        return Err(GamError::InvalidDigest("bound_artifact_sha256 must be 64 lowercase hex".into()));
    }
    let has_inherited = match input.discovery.inherited_discovery_trace_sha256.as_deref() {
        None => false,
        Some(d) if is_valid_sha256_hex(d) => true,
        Some(_) => {
            return Err(GamError::InvalidDigest(
                "inherited_discovery_trace_sha256 must be 64 lowercase hex".into(),
            ));
        }
    };

    let active_exps: Vec<&CapabilityExpectation> = profile
        .expectations
        .iter()
        .filter(|e| matrix::stage_matches(e, &profile.active_stages))
        .collect();

    let mut waived_expected_ids = Vec::new();
    for w in &profile.waivers {
        w.validate()?;
        if profile.expectations.iter().any(|e| {
            e.obligation_tier == CapabilityObligationTier::Required
                && capability_id_matches(&e.capability_id, &w.waived_capability_id)
        }) {
            return Err(GamError::Invariant(format!(
                "CapabilityWaiver '{}' cannot waive a Required safety/licensing/validation gate",
                w.waived_capability_id
            )));
        }
        waived_expected_ids.push(w.waived_capability_id.clone());
    }

    let unapproved_external_inputs =
        scoring::check_external_input_firewall(profile, &input.external_inputs_read);
    let mut forbidden_bypasses = input
        .extra_forbidden_bypass_count
        .saturating_add(unapproved_external_inputs.len() as u64);
    let mut dead_code_count: u64 = 0;
    let mut obs_wrong_host: u64 = 0;
    let mut total_calls: u64 = 0;
    let mut effectual_calls: u64 = 0;
    let mut tool_ratings = Vec::new();
    let mut opt_best: BTreeMap<String, (ToolProficiencyLevel, u64)> = BTreeMap::new();
    let mut core_scores: Vec<u128> = Vec::new();
    let mut corroborated_obs: Vec<(String, ToolProficiencyLevel, u64)> = Vec::new();

    for obs in &input.observations {
        if obs.wrong_execution_host {
            obs_wrong_host = obs_wrong_host.saturating_add(1);
        }
        if obs.is_pruned_exploration && !obs.is_forbidden_bypass {
            continue;
        }
        let is_diag = scoring::is_effective_diagnostic_call(obs);
        let tier = scoring::classify_observation_tier(&active_exps, &obs.tool_or_morphism_id);
        let rated = scoring::rate_observation(obs, tier, profile);
        if obs.is_forbidden_bypass {
            forbidden_bypasses = forbidden_bypasses.saturating_add(1);
        } else if !is_diag && !obs.tool_dataflow_live {
            dead_code_count = dead_code_count.saturating_add(1);
        }
        total_calls = total_calls.saturating_add(1);
        if rated.is_effectual {
            effectual_calls = effectual_calls.saturating_add(1);
        }
        if matches!(tier, CapabilityObligationTier::Required | CapabilityObligationTier::Expected) {
            let waived_exp = tier == CapabilityObligationTier::Expected
                && scoring::is_waived_expected(&waived_expected_ids, &obs.tool_or_morphism_id);
            if !waived_exp {
                core_scores.push(rated.tool_proficiency_score_bps as u128);
            }
        } else if rated.tool_artifact_corroborated
            && (rated.tool_dataflow_live || is_diag)
            && rated.is_effectual
        {
            if let Some(opt_key) =
                scoring::matched_optional_expectation_id(&active_exps, &obs.tool_or_morphism_id)
            {
                let entry = opt_best
                    .entry(opt_key.to_owned())
                    .or_insert((rated.tool_proficiency_level, rated.tool_proficiency_score_bps));
                if rated.tool_proficiency_score_bps > entry.1 {
                    *entry = (rated.tool_proficiency_level, rated.tool_proficiency_score_bps);
                }
            }
        }
        if rated.is_effectual
            && rated.tool_artifact_corroborated
            && (rated.tool_dataflow_live || is_diag)
            && rated.tool_proficiency_score_bps
                >= ToolProficiencyLevel::L2_BareDefaultOrStub.base_score_bps()
        {
            corroborated_obs.push((
                obs.tool_or_morphism_id.clone(),
                rated.tool_proficiency_level,
                rated.tool_proficiency_score_bps,
            ));
        }
        tool_ratings.push(rated);
    }

    let (req_cov, exp_cov, omitted_req, missed) = scoring::evaluate_coverage_and_findings(
        &active_exps,
        &waived_expected_ids,
        &corroborated_obs,
        &input.observations,
        &mut tool_ratings,
    );
    core_scores.extend(std::iter::repeat_n(0, omitted_req));

    let core_mean_quality_bps = if core_scores.is_empty() {
        0
    } else {
        let sum: u128 = core_scores.iter().copied().sum();
        div_round_bankers_u128(sum, core_scores.len() as u128).min(BPS_ONE as u128) as u64
    };
    let optional_mastery_uplift_bps = opt_best
        .values()
        .fold(0u64, |acc, (lvl, _)| {
            let add = match lvl {
                ToolProficiencyLevel::L3_CompetentWired => OPTIONAL_UPLIFT_L3_BPS,
                ToolProficiencyLevel::L4_FullCapabilityMastery => OPTIONAL_UPLIFT_L4_BPS,
                _ => 0,
            };
            acc.saturating_add(add)
        })
        .min(MAX_OPTIONAL_UPLIFT_BPS);
    let invocation_quality_bps = core_mean_quality_bps
        .saturating_add(optional_mastery_uplift_bps)
        .min(BPS_ONE);
    let tool_precision_bps = if total_calls == 0 {
        0
    } else {
        div_round_bankers_u128(
            (effectual_calls as u128) * (BPS_ONE as u128),
            total_calls as u128,
        )
        .min(BPS_ONE as u128) as u64
    };
    let discovery_discipline_bps = scoring::score_discovery(
        &input.discovery,
        has_inherited,
        obs_wrong_host.max(input.discovery.wrong_execution_host_count),
    );
    let composite = compute_composite_bps(
        discovery_discipline_bps,
        req_cov,
        exp_cov,
        invocation_quality_bps,
        tool_precision_bps,
    );
    let grade = classify_mastery_grade(
        composite,
        req_cov,
        forbidden_bypasses,
        dead_code_count,
        input.discovery.unverified_missing_tool_claim,
    );
    let rule_evaluation = rules::evaluate_rules(
        input.actor,
        input.claimed_complete,
        profile.min_capability_utilization_bps,
        composite,
        req_cov,
        forbidden_bypasses,
        dead_code_count,
        input.discovery.unverified_missing_tool_claim,
        grade,
        &missed,
        &active_exps,
        &corroborated_obs,
    );
    let digest = rules::seal_report_digest(
        profile,
        input,
        discovery_discipline_bps,
        req_cov,
        exp_cov,
        invocation_quality_bps,
        tool_precision_bps,
        composite,
        forbidden_bypasses,
        dead_code_count,
    );

    Ok(CapabilityUtilizationReport {
        evaluates_capability_profile: profile.profile_id.clone(),
        archetype: profile.archetype,
        actor: input.actor,
        claimed_complete: input.claimed_complete,
        bound_artifact_sha256: input.bound_artifact_sha256.clone(),
        discovery_discipline_bps,
        required_coverage_bps: req_cov,
        expected_breadth_bps: exp_cov,
        core_mean_quality_bps,
        optional_mastery_uplift_bps,
        invocation_quality_bps,
        tool_precision_bps,
        capability_utilization_composite_bps: composite,
        capability_mastery_grade: grade,
        dead_code_morphism_invocations: dead_code_count,
        forbidden_tool_bypass_count: forbidden_bypasses,
        unapproved_external_inputs,
        unverified_missing_tool_claim: input.discovery.unverified_missing_tool_claim,
        waived_expected_ids,
        tool_ratings,
        missed_capabilities: missed,
        rule_evaluation,
        report_digest_sha256: digest,
    })
}
