// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Exact integer-`bps` grading, anti-spam rating, coverage, waiver matching,
//! provenance firewall, and Rules `23a`–`23d` / `P6` evaluators.

use std::collections::{BTreeMap, BTreeSet};

use crate::types::{div_round_bankers_u128, BPS_ONE};

use super::schema::{
    CapabilityExpectation, CapabilityMasteryGrade, CapabilityObligationTier, DiscoveryTelemetry,
    MissedCapabilityFinding, TaskCapabilityProfile, ToolInvocationObservation,
    ToolInvocationRating, ToolProficiencyLevel, DEFAULT_MIN_STRUCTURAL_MASS_DELTA_BPS,
    RULE_P6_MIN_COMPOSITE_BPS,
};

/// Pure exact-integer composite formula (`Doc 15 §3.2`).
pub fn compute_composite_bps(
    discovery_bps: u64,
    required_bps: u64,
    expected_bps: u64,
    quality_bps: u64,
    precision_bps: u64,
) -> u64 {
    let num = 1_000u128 * (discovery_bps as u128)
        + 3_000u128 * (required_bps as u128)
        + 2_000u128 * (expected_bps as u128)
        + 2_500u128 * (quality_bps as u128)
        + 1_500u128 * (precision_bps as u128);
    div_round_bankers_u128(num, BPS_ONE as u128).min(BPS_ONE as u128) as u64
}

/// Classify the 5 capability mastery grades (`Doc 15 §3.3`).
pub fn classify_mastery_grade(
    composite_bps: u64,
    required_coverage_bps: u64,
    forbidden_tool_bypass_count: u64,
    dead_code_morphism_invocations: u64,
    unverified_missing_tool_claim: bool,
) -> CapabilityMasteryGrade {
    if forbidden_tool_bypass_count > 0 {
        CapabilityMasteryGrade::Bypassed_Disqualified
    } else if composite_bps < 5_500
        || required_coverage_bps < BPS_ONE
        || unverified_missing_tool_claim
    {
        CapabilityMasteryGrade::Deficient_MisusedOrOmitted
    } else if composite_bps >= RULE_P6_MIN_COMPOSITE_BPS && dead_code_morphism_invocations == 0 {
        CapabilityMasteryGrade::Exemplary_FullSynthMastery
    } else if composite_bps >= 7_500 {
        CapabilityMasteryGrade::Proficient_WellUtilized
    } else {
        CapabilityMasteryGrade::Partial_Underutilized
    }
}

/// Match an invoked capability ID against an expectation pattern (exact or trailing `*`).
pub fn capability_id_matches(pattern: &str, candidate: &str) -> bool {
    let pat = pattern.trim();
    let cand = candidate.trim();
    if let Some(prefix) = pat.strip_suffix('*') {
        if prefix.is_empty() {
            return false;
        }
        if prefix.ends_with('.') {
            cand.starts_with(prefix) && cand.len() > prefix.len()
        } else {
            cand.starts_with(prefix)
        }
    } else {
        pat == cand
    }
}

pub(crate) fn check_external_input_firewall(
    profile: &TaskCapabilityProfile,
    read_paths: &[String],
) -> Vec<String> {
    if !profile.archetype.enforces_authored_input_firewall() {
        return Vec::new();
    }
    let approved: BTreeSet<String> = profile
        .approved_external_inputs
        .iter()
        .map(|p| norm_path(p))
        .collect();
    read_paths
        .iter()
        .filter(|raw| {
            let n = norm_path(raw);
            let is_mesh = [
                ".glb", ".gltf", ".obj", ".stl", ".fbx", ".dae", ".blend", ".usd", ".usdz", ".ply",
            ]
            .iter()
            .any(|ext| n.ends_with(ext));
            is_mesh && !approved.contains(&n)
        })
        .cloned()
        .collect()
}

fn norm_path(p: &str) -> String {
    p.trim().replace('\\', "/").to_ascii_lowercase()
}

pub(crate) fn classify_observation_tier(
    exps: &[&CapabilityExpectation],
    id: &str,
) -> CapabilityObligationTier {
    let mut best = CapabilityObligationTier::OptionalMastery;
    for e in exps {
        if capability_id_matches(&e.capability_id, id) {
            if e.obligation_tier == CapabilityObligationTier::Required {
                return CapabilityObligationTier::Required;
            }
            if e.obligation_tier == CapabilityObligationTier::Expected {
                best = CapabilityObligationTier::Expected;
            }
        }
    }
    best
}

/// Canonical allow-list of read-only diagnostic tools eligible to skip
/// `tool_dataflow_live` and Hero ablation/entropy checks when flagged diagnostic.
pub const DIAGNOSTIC_TOOL_ALLOWLIST: &[&str] = &[
    "synth_find",
    "find",
    "synth_operation_contracts",
    "operation_contracts",
    "synth_operations",
    "synth_validate_model",
    "synth_verify_outputs",
    "synth_audit_preflight",
    "synth_audit_conform",
    "synth_audit_image_pack",
    "synth_audit_browser_check",
    "synth_audit_codebase",
    "synth_audit_drivers",
    "parse_rdf",
    "query_sparql",
    "validate_shacl",
];

/// Returns `true` strictly when `tool_or_morphism_id` is in
/// [`DIAGNOSTIC_TOOL_ALLOWLIST`] (never trusts arbitrary authoring tool names).
pub fn is_canonical_diagnostic_tool(tool_or_morphism_id: &str) -> bool {
    let id = tool_or_morphism_id.trim();
    DIAGNOSTIC_TOOL_ALLOWLIST.contains(&id)
}

pub(crate) fn is_effective_diagnostic_call(obs: &ToolInvocationObservation) -> bool {
    obs.is_diagnostic_call && is_canonical_diagnostic_tool(&obs.tool_or_morphism_id)
}

pub(crate) fn matched_optional_expectation_id<'a>(
    exps: &[&'a CapabilityExpectation],
    id: &str,
) -> Option<&'a str> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut wildcard_hit: Option<&'a str> = None;
    for e in exps {
        if e.obligation_tier == CapabilityObligationTier::OptionalMastery
            && capability_id_matches(&e.capability_id, trimmed)
        {
            if !e.capability_id.trim().ends_with('*') {
                return Some(e.capability_id.as_str());
            }
            if wildcard_hit.is_none() {
                wildcard_hit = Some(e.capability_id.as_str());
            }
        }
    }
    wildcard_hit
}

pub(crate) fn rate_observation(
    obs: &ToolInvocationObservation,
    tier: CapabilityObligationTier,
    profile: &TaskCapabilityProfile,
) -> ToolInvocationRating {
    let is_diag = is_effective_diagnostic_call(obs);
    let (level, score, effectual, notes) = if obs.is_forbidden_bypass {
        (
            ToolProficiencyLevel::L1_MisusedOrBypassed,
            0,
            false,
            Some("forbidden external bypass".into()),
        )
    } else if !is_diag && !obs.tool_dataflow_live {
        (
            ToolProficiencyLevel::L1_MisusedOrBypassed,
            0,
            false,
            Some("dead-code unused return handle (HACK-03)".into()),
        )
    } else if obs.wrong_execution_host || !obs.schema_valid {
        (
            ToolProficiencyLevel::L1_MisusedOrBypassed,
            1_500,
            false,
            Some("wrong host or schema-invalid invocation".into()),
        )
    } else if matches!(
        obs.tool_proficiency_level,
        ToolProficiencyLevel::L3_CompetentWired | ToolProficiencyLevel::L4_FullCapabilityMastery
    ) {
        let ablation_missing = !is_diag
            && profile.min_ablation_rms_delta_bps > 0
            && obs.ablation_rms_delta_bps.is_none();
        let ablation_fail = !is_diag
            && profile.min_ablation_rms_delta_bps > 0
            && obs.ablation_rms_delta_bps.is_some_and(|rms| {
                rms < profile.min_ablation_rms_delta_bps
                    && obs.structural_mass_delta_bps.unwrap_or(0)
                        < DEFAULT_MIN_STRUCTURAL_MASS_DELTA_BPS
            });
        let entropy_missing = !is_diag
            && profile.min_texture_entropy_milli_bits > 0
            && obs.texture_entropy_milli_bits.is_none();
        let entropy_fail = !is_diag
            && profile.min_texture_entropy_milli_bits > 0
            && obs
                .texture_entropy_milli_bits
                .is_some_and(|ent| ent < profile.min_texture_entropy_milli_bits);
        if !obs.tool_artifact_corroborated {
            (
                ToolProficiencyLevel::L2_BareDefaultOrStub,
                4_500,
                false,
                Some("uncorroborated in sealed artifact".into()),
            )
        } else if ablation_missing {
            (
                ToolProficiencyLevel::L2_BareDefaultOrStub,
                4_500,
                false,
                Some("missing ablation_rms_delta_bps on L3/L4 authoring call (HACK-03)".into()),
            )
        } else if ablation_fail {
            (
                ToolProficiencyLevel::L2_BareDefaultOrStub,
                4_500,
                false,
                Some("ablation delta below threshold (HACK-03)".into()),
            )
        } else if entropy_missing {
            (
                ToolProficiencyLevel::L2_BareDefaultOrStub,
                4_500,
                false,
                Some("missing texture_entropy_milli_bits on L3/L4 authoring call (HACK-03)".into()),
            )
        } else if entropy_fail {
            (
                ToolProficiencyLevel::L2_BareDefaultOrStub,
                4_500,
                false,
                Some("texture entropy below Hero floor (HACK-03)".into()),
            )
        } else {
            let lvl = obs.tool_proficiency_level;
            (lvl, lvl.base_score_bps(), true, obs.observed_shortcut.clone())
        }
    } else {
        let lvl = obs.tool_proficiency_level;
        let eff = lvl >= ToolProficiencyLevel::L2_BareDefaultOrStub && obs.tool_artifact_corroborated;
        (lvl, lvl.base_score_bps(), eff, obs.observed_shortcut.clone())
    };
    ToolInvocationRating {
        tool_or_morphism_id: obs.tool_or_morphism_id.clone(),
        obligation_tier: tier,
        tool_proficiency_level: level,
        tool_proficiency_score_bps: score,
        tool_dataflow_live: obs.tool_dataflow_live,
        tool_artifact_corroborated: obs.tool_artifact_corroborated,
        is_effectual: effectual,
        notes,
    }
}

pub(crate) fn score_discovery(
    disc: &DiscoveryTelemetry,
    has_inherited: bool,
    wrong_hosts: u64,
) -> u64 {
    let mut score: i64 = BPS_ONE as i64;
    let has_non_noise_query = disc.synth_find_queries.is_empty()
        || disc
            .synth_find_queries
            .iter()
            .any(|q| q.trim().chars().count() >= 2);
    let discovery_ok = has_inherited
        || (disc.synth_find_called && disc.discovery_hit_overlap >= 1 && has_non_noise_query);
    if !discovery_ok {
        score -= 4_000;
    }
    if disc.multi_arg_morphism_invoked && !disc.operation_contracts_called && !has_inherited {
        score -= 2_500;
    }
    score -= (wrong_hosts.min(4) as i64) * 3_000;
    if disc.unverified_missing_tool_claim {
        score -= 4_000;
    }
    score.clamp(0, BPS_ONE as i64) as u64
}

pub(crate) fn evaluate_coverage_and_findings(
    active_exps: &[&CapabilityExpectation],
    waived_ids: &[String],
    corroborated_obs: &[(String, ToolProficiencyLevel, u64)],
    raw_obs: &[ToolInvocationObservation],
    ratings: &mut Vec<ToolInvocationRating>,
) -> (u64, u64, usize, Vec<MissedCapabilityFinding>) {
    let mut missed = Vec::new();
    let mut omitted_required = 0usize;
    let (req_cov, req_uncovered) = eval_tier_slots(
        active_exps,
        CapabilityObligationTier::Required,
        &[],
        corroborated_obs,
    );
    for (exp, members) in req_uncovered {
        let already_invoked = members.iter().any(|m| {
            ratings
                .iter()
                .any(|r| capability_id_matches(&m.capability_id, &r.tool_or_morphism_id))
        });
        if !already_invoked {
            omitted_required += 1;
            ratings.push(ToolInvocationRating {
                tool_or_morphism_id: exp.capability_id.clone(),
                obligation_tier: CapabilityObligationTier::Required,
                tool_proficiency_level: ToolProficiencyLevel::L0_Omitted,
                tool_proficiency_score_bps: 0,
                tool_dataflow_live: false,
                tool_artifact_corroborated: false,
                is_effectual: false,
                notes: Some("omitted required capability".into()),
            });
        }
        missed.push(make_finding(exp, raw_obs));
    }
    let (exp_cov, exp_uncovered) = eval_tier_slots(
        active_exps,
        CapabilityObligationTier::Expected,
        waived_ids,
        corroborated_obs,
    );
    for (exp, _) in exp_uncovered {
        missed.push(make_finding(exp, raw_obs));
    }
    (req_cov, exp_cov, omitted_required, missed)
}

fn eval_tier_slots<'a>(
    active_exps: &[&'a CapabilityExpectation],
    tier: CapabilityObligationTier,
    waived_ids: &[String],
    corroborated: &[(String, ToolProficiencyLevel, u64)],
) -> (u64, Vec<(&'a CapabilityExpectation, Vec<&'a CapabilityExpectation>)>) {
    let mut slots: BTreeMap<String, Vec<&'a CapabilityExpectation>> = BTreeMap::new();
    for &e in active_exps {
        if e.obligation_tier != tier {
            continue;
        }
        if tier == CapabilityObligationTier::Expected
            && waived_ids.iter().any(|w| {
                capability_id_matches(&e.capability_id, w)
                    || capability_id_matches(w, &e.capability_id)
            })
        {
            continue;
        }
        let key = e
            .alternative_group
            .clone()
            .unwrap_or_else(|| format!("id:{}", e.capability_id));
        slots.entry(key).or_default().push(e);
    }
    if slots.is_empty() {
        return (BPS_ONE, Vec::new());
    }
    let mut satisfied = 0u128;
    let mut uncovered = Vec::new();
    for members in slots.into_values() {
        let hit = members.iter().any(|m| {
            corroborated
                .iter()
                .any(|(obs_id, _, _)| capability_id_matches(&m.capability_id, obs_id))
        });
        if hit {
            satisfied += 1;
        } else {
            uncovered.push((members[0], members));
        }
    }
    let total = satisfied + uncovered.len() as u128;
    let bps = div_round_bankers_u128(satisfied * (BPS_ONE as u128), total) as u64;
    (bps, uncovered)
}

fn make_finding(
    exp: &CapabilityExpectation,
    raw_obs: &[ToolInvocationObservation],
) -> MissedCapabilityFinding {
    let shortcut = raw_obs
        .iter()
        .find(|o| capability_id_matches(&exp.capability_id, &o.tool_or_morphism_id))
        .and_then(|o| o.observed_shortcut.clone())
        .unwrap_or_else(|| "capability omitted or uncorroborated in sealed output".into());
    MissedCapabilityFinding {
        suggested_tool_or_morphism_id: exp.capability_id.clone(),
        capability_obligation_tier: exp.obligation_tier,
        family: exp.family,
        observed_shortcut: shortcut,
        remediation_hint: format!("{} ({})", exp.remediation_hint, exp.family.instructions_ref()),
    }
}

pub(crate) fn is_waived_expected(waived_ids: &[String], candidate: &str) -> bool {
    waived_ids.iter().any(|w| capability_id_matches(w, candidate))
}
