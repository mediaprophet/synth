// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Digest sealing, Rules `25a`–`25d` / `P7` evaluation, and natural-person
//! coaching hints for `evidence_grounding` (Doc 17 v2.9).

use std::collections::BTreeSet;

use crate::types::{
    is_valid_sha256_hex, sha256_hex, EvidenceProfileKind, GamError, SlashViolationClass, BPS_ONE,
};

use super::checks::{
    check_era_overlap, check_native_species, compute_evidence_utilization_composite_bps,
    compute_ratio_bps,
};
use super::{
    EvidenceGroundingEvaluation, EvidenceGroundingInput, EvidenceUtilizationReport,
    EvidenceVaultProfile, AWARD_CODE_EVIDENCE_FAITHFUL, EVIDENCE_NEGLECT_SLASH_PTS,
    RULE_P7_BONUS_PTS, RULE_P7_MIN_COMPOSITE_BPS,
};

const REPORT_DIGEST_DOMAIN_TAG: &[u8] = b"synthg:evidence-report/v2\0";

fn constant_time_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    let max_len = a.len().max(b.len());
    for i in 0..max_len {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        diff |= usize::from(x ^ y);
    }
    diff == 0
}

fn push_len_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_be_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn push_opt_u64(out: &mut Vec<u8>, val: Option<u64>) {
    match val {
        None => out.push(0),
        Some(v) => {
            out.push(1);
            out.extend_from_slice(&v.to_be_bytes());
        }
    }
}

fn validate_digests_and_bindings(
    profile: &EvidenceVaultProfile,
    input: &EvidenceGroundingInput,
) -> Result<(u64, u64, u64, u64, u64), GamError> {
    if !is_valid_sha256_hex(&input.bound_evidence_q42_sha256) {
        return Err(GamError::InvalidDigest(
            "bound_evidence_q42_sha256 must be 64 lowercase hex".into(),
        ));
    }
    if !is_valid_sha256_hex(&input.bound_artifact_sha256) {
        return Err(GamError::InvalidDigest(
            "bound_artifact_sha256 must be 64 lowercase hex".into(),
        ));
    }
    if let Some(locked) = &profile.bound_evidence_q42_sha256 {
        if !constant_time_eq_bytes(locked.as_bytes(), input.bound_evidence_q42_sha256.as_bytes()) {
            return Err(GamError::InvalidDigest(
                "bound_evidence_q42_sha256 does not match locked EvidenceVaultProfile digest".into(),
            ));
        }
    }
    if let Some(op) = &input.josang_opinion {
        op.validate()?;
    }
    if let Some(w) = input.watercourse_alignment_bps {
        if w > BPS_ONE {
            return Err(GamError::Invariant(format!(
                "watercourse_alignment_bps ({w}) exceeds {BPS_ONE} bps"
            )));
        }
    }
    if input.evidence_constraint_consumption_bps > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "evidence_constraint_consumption_bps ({}) exceeds {BPS_ONE} bps",
            input.evidence_constraint_consumption_bps
        )));
    }
    if input.evidence_output_conformance_bps > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "evidence_output_conformance_bps ({}) exceeds {BPS_ONE} bps",
            input.evidence_output_conformance_bps
        )));
    }
    let mut seen_bindings = BTreeSet::new();
    let mut queried = 0u64;
    let mut conformed = 0u64;
    for a in &input.binding_assertions {
        let param_id = a.parameter_id.trim();
        let assertion_iri = a.q42_assertion_iri.trim();
        if param_id.is_empty() || assertion_iri.is_empty() {
            return Err(GamError::Invariant(
                "EvidenceBindingAssertion parameter_id and q42_assertion_iri must not be empty"
                    .into(),
            ));
        }
        if !seen_bindings.insert((param_id, assertion_iri)) {
            return Err(GamError::Invariant(format!(
                "duplicate EvidenceBindingAssertion for ({param_id}, {assertion_iri})"
            )));
        }
        if a.queried_in_tool_trace {
            queried += 1;
        }
        // Output conformance probes sealed artifacts independently of tool-trace queries.
        if a.verified_on_output {
            conformed += 1;
        }
    }
    let total = input.binding_assertions.len() as u64;
    let eff_consumption = if total > 0 {
        input
            .evidence_constraint_consumption_bps
            .min(compute_ratio_bps(queried, total)?)
    } else if input.claimed_complete && input.actor.is_slashable() {
        0
    } else {
        input.evidence_constraint_consumption_bps
    };
    let eff_conformance = if total > 0 {
        input
            .evidence_output_conformance_bps
            .min(compute_ratio_bps(conformed, total)?)
    } else {
        input.evidence_output_conformance_bps
    };
    Ok((total, queried, conformed, eff_consumption, eff_conformance))
}

fn seal_report_digest(report: &EvidenceUtilizationReport) -> String {
    let mut buf = Vec::with_capacity(512);
    buf.extend_from_slice(REPORT_DIGEST_DOMAIN_TAG);
    push_len_str(&mut buf, &report.evaluates_evidence_profile);
    push_len_str(&mut buf, &format!("{:?}", report.evidence_profile_kind));
    buf.push(u8::from(report.is_fictional_world));
    push_len_str(&mut buf, &report.bound_evidence_q42_sha256);
    push_len_str(&mut buf, &report.bound_artifact_sha256);
    for v in [
        report.evidence_collection_completeness_bps,
        report.evidence_constraint_consumption_bps,
        report.evidence_output_conformance_bps,
        report.evidence_source_diversity_bps,
        report.evidence_utilization_composite_bps,
    ] {
        buf.extend_from_slice(&v.to_be_bytes());
    }
    buf.extend_from_slice(&report.non_native_species_violation_count.to_be_bytes());
    buf.extend_from_slice(&report.anachronism_violation_count.to_be_bytes());
    match report.josang_opinion {
        None => buf.push(0),
        Some(o) => {
            buf.push(1);
            for v in [o.belief_bps, o.disbelief_bps, o.uncertainty_bps, o.base_rate_bps] {
                buf.extend_from_slice(&v.to_be_bytes());
            }
        }
    }
    buf.extend_from_slice(&report.belnap_both_contradictions.to_be_bytes());
    push_opt_u64(&mut buf, report.dem_elevation_rmse_mm);
    push_opt_u64(&mut buf, report.watercourse_alignment_bps);
    for v in [
        report.binding_assertions_total,
        report.binding_assertions_queried,
        report.binding_assertions_conformed,
    ] {
        buf.extend_from_slice(&v.to_be_bytes());
    }
    buf.push(u8::from(report.verified));
    sha256_hex(&buf)
}

/// Verify a sealed [`EvidenceUtilizationReport`] digest using constant-time byte
/// comparison and enforce any pinned `bound_evidence_q42_sha256` on `profile`.
pub fn verify_evidence_report_digest(
    report: &EvidenceUtilizationReport,
    profile: Option<&EvidenceVaultProfile>,
) -> Result<(), GamError> {
    if !is_valid_sha256_hex(&report.bound_evidence_q42_sha256)
        || !is_valid_sha256_hex(&report.bound_artifact_sha256)
        || !is_valid_sha256_hex(&report.report_digest_sha256)
    {
        return Err(GamError::InvalidDigest(
            "evidence report SHA-256 field must be 64 lowercase hex".into(),
        ));
    }
    if let Some(prof) = profile {
        prof.validate()?;
        if let Some(pinned) = &prof.bound_evidence_q42_sha256 {
            if !constant_time_eq_bytes(pinned.as_bytes(), report.bound_evidence_q42_sha256.as_bytes())
            {
                return Err(GamError::InvalidDigest(
                    "report bound_evidence_q42_sha256 does not match pinned profile digest".into(),
                ));
            }
        }
        if prof.profile_id != report.evaluates_evidence_profile
            || prof.evidence_profile_kind != report.evidence_profile_kind
            || prof.is_fictional_world != report.is_fictional_world
        {
            return Err(GamError::Invariant(
                "evidence report profile metadata does not match supplied EvidenceVaultProfile"
                    .into(),
            ));
        }
    }
    if let Some(op) = &report.josang_opinion {
        op.validate()?;
    }
    let expected = seal_report_digest(report);
    if !constant_time_eq_bytes(expected.as_bytes(), report.report_digest_sha256.as_bytes()) {
        return Err(GamError::InvalidDigest(
            "evidence report digest mismatch".into(),
        ));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn build_coaching_hints(
    profile: &EvidenceVaultProfile,
    consumption_bps: u64,
    conformance_bps: u64,
    low_cons: bool,
    low_conf: bool,
    non_native_count: u32,
    anachronism_count: u32,
    gis_ok: bool,
    requires_human_review: bool,
) -> Vec<String> {
    let mut hints = Vec::new();
    if low_cons {
        hints.push(format!(
            "Apply more collected .q42 notes during authoring ({consumption_bps}/{} bps used).",
            profile.min_evidence_consumption_bps
        ));
    }
    if low_conf {
        hints.push(format!(
            "Check output alignment against your .q42 reference facts ({conformance_bps}/{} bps matched).",
            profile.min_evidence_conformance_bps
        ));
    }
    if non_native_count > 0 {
        hints.push(format!(
            "Fact-check note: {non_native_count} placed species entry(s) fall outside the native roster."
        ));
    }
    if anachronism_count > 0 {
        hints.push(format!(
            "Fact-check note: {anachronism_count} composed asset(s) lie outside the chosen period span."
        ));
    }
    if !gis_ok {
        hints.push(
            "Fact-check note: verify terrain DEM elevation and watercourse alignment against GIS notes."
                .into(),
        );
    }
    if requires_human_review {
        hints.push("Review conflicting source notes flagged as Belnap Both before sealing.".into());
    }
    if hints.is_empty() {
        hints.push("Evidence grounding looks consistent across all checked .q42 facets.".into());
    }
    hints
}

/// Evaluate `.q42` evidence grounding, native-taxon ASP, Allen-interval eras, and
/// Doc 17 Rules `25a`–`25d` / `P7` with strict [`crate::types::ActorKind::NaturalPerson`] immunity.
pub fn evaluate_evidence_grounding(
    profile: &EvidenceVaultProfile,
    input: &EvidenceGroundingInput,
) -> Result<EvidenceGroundingEvaluation, GamError> {
    profile.validate()?;
    let (total_b, queried_b, conformed_b, consumption_bps, conformance_bps) =
        validate_digests_and_bindings(profile, input)?;
    let composite_bps = compute_evidence_utilization_composite_bps(
        input.evidence_collection_completeness_bps,
        consumption_bps,
        conformance_bps,
        input.evidence_source_diversity_bps,
    )?;

    let fictional_exempt = profile.is_fictional_world;
    let mut native_species_check = None;
    let mut era_overlap_check = None;
    let (non_native_count, anachronism_count, gis_dem_passed, gis_watercourse_passed) =
        if fictional_exempt {
            (0u32, 0u32, true, true)
        } else {
            let checked_nn = if !input.placed_taxa.is_empty() {
                let res = check_native_species(
                    &input.placed_taxa,
                    &profile.native_taxon_iris,
                    &profile.excluded_invasive_taxon_iris,
                );
                let c = res.non_native_species_violation_count;
                native_species_check = Some(res);
                c
            } else {
                0
            };
            let checked_ana = if !input.composed_assets.is_empty() {
                let (Some(s), Some(e)) = (profile.period_start_year, profile.period_end_year) else {
                    return Err(GamError::Invariant(
                        "composed_assets check requires period_start_year and period_end_year".into(),
                    ));
                };
                let res = check_era_overlap(&input.composed_assets, s, e)?;
                let c = res.anachronism_violation_count;
                era_overlap_check = Some(res);
                c
            } else {
                0
            };
            let is_gis = profile.evidence_profile_kind == EvidenceProfileKind::EarthTerrainGis;
            let dem_ok = match (is_gis, profile.max_dem_elevation_rmse_mm, input.dem_elevation_rmse_mm) {
                (true, Some(max_mm), Some(actual_mm)) => actual_mm <= max_mm,
                (true, Some(_), None) => false,
                _ => true,
            };
            let water_ok = match (is_gis, profile.min_watercourse_alignment_bps, input.watercourse_alignment_bps) {
                (true, Some(min_w), Some(actual_w)) => actual_w >= min_w,
                (true, Some(_), None) => false,
                _ => true,
            };
            (
                checked_nn.max(input.precomputed_non_native_species_violation_count),
                checked_ana.max(input.precomputed_anachronism_violation_count),
                dem_ok,
                water_ok,
            )
        };

    let mut report = EvidenceUtilizationReport {
        evaluates_evidence_profile: profile.profile_id.clone(),
        evidence_profile_kind: profile.evidence_profile_kind,
        is_fictional_world: fictional_exempt,
        bound_evidence_q42_sha256: input.bound_evidence_q42_sha256.clone(),
        bound_artifact_sha256: input.bound_artifact_sha256.clone(),
        evidence_collection_completeness_bps: input.evidence_collection_completeness_bps,
        evidence_constraint_consumption_bps: consumption_bps,
        evidence_output_conformance_bps: conformance_bps,
        evidence_source_diversity_bps: input.evidence_source_diversity_bps,
        evidence_utilization_composite_bps: composite_bps,
        non_native_species_violation_count: non_native_count,
        anachronism_violation_count: anachronism_count,
        josang_opinion: input.josang_opinion,
        belnap_both_contradictions: input.belnap_both_contradictions,
        dem_elevation_rmse_mm: input.dem_elevation_rmse_mm,
        watercourse_alignment_bps: input.watercourse_alignment_bps,
        binding_assertions_total: total_b,
        binding_assertions_queried: queried_b,
        binding_assertions_conformed: conformed_b,
        verified: input.verified,
        report_digest_sha256: String::new(),
    };
    report.report_digest_sha256 = seal_report_digest(&report);

    let low_cons = consumption_bps < profile.min_evidence_consumption_bps;
    let low_conf = conformance_bps < profile.min_evidence_conformance_bps;
    let passed = !low_cons
        && !low_conf
        && non_native_count == 0
        && anachronism_count == 0
        && gis_dem_passed
        && gis_watercourse_passed;
    let requires_human_review = input.belnap_both_contradictions > 0;
    let p7_ok = input.verified
        && passed
        && !requires_human_review
        && composite_bps >= RULE_P7_MIN_COMPOSITE_BPS;
    let (eligible_award_code, award_bonus_points) = if p7_ok {
        (Some(AWARD_CODE_EVIDENCE_FAITHFUL.to_owned()), RULE_P7_BONUS_PTS)
    } else {
        (None, 0)
    };

    let (triggered_rules, violations, flag, slash_points, quarantine_severe, coaching_hints) =
        if !input.actor.is_slashable() {
            let hints = build_coaching_hints(
                profile,
                consumption_bps,
                conformance_bps,
                low_cons,
                low_conf,
                non_native_count,
                anachronism_count,
                gis_dem_passed && gis_watercourse_passed,
                requires_human_review,
            );
            (Vec::new(), Vec::new(), false, 0, false, hints)
        } else {
            let mut rules = Vec::new();
            let mut viols = BTreeSet::new();
            let mut flg = false;
            let mut sev = false;
            if input.claimed_complete {
                if low_cons {
                    rules.push("Rule 25a".to_owned());
                    viols.insert(SlashViolationClass::EvidenceNeglect);
                    flg = true;
                    sev |= consumption_bps == 0;
                }
                if low_conf || !gis_dem_passed || !gis_watercourse_passed {
                    rules.push("Rule 25b".to_owned());
                    viols.insert(SlashViolationClass::EvidenceNeglect);
                    flg = true;
                }
                if !fictional_exempt && non_native_count > 0 {
                    rules.push("Rule 25c".to_owned());
                    viols.insert(SlashViolationClass::EvidenceNeglect);
                    flg = true;
                    sev = true;
                }
                if !fictional_exempt && anachronism_count > 0 {
                    rules.push("Rule 25d".to_owned());
                    viols.insert(SlashViolationClass::EvidenceNeglect);
                    flg = true;
                    sev = true;
                }
            }
            let pts = if viols.is_empty() { 0 } else { EVIDENCE_NEGLECT_SLASH_PTS };
            (rules, viols.into_iter().collect(), flg, pts, sev, Vec::new())
        };

    Ok(EvidenceGroundingEvaluation {
        report,
        actor: input.actor,
        claimed_complete: input.claimed_complete,
        passed,
        triggered_rules,
        violations,
        unsubstantiated_claim_flag: flag,
        slash_points,
        quarantine_severe,
        eligible_award_code,
        award_bonus_points,
        requires_human_review,
        gis_dem_passed,
        gis_watercourse_passed,
        fictional_world_exempt_applied: fictional_exempt,
        coaching_hints,
        native_species_check,
        era_overlap_check,
    })
}
