// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Fail-closed validation and exact integer-bps aggregation for
//! [`WorkAssessmentProfile`] and [`WorkProfileBlend`].

use std::collections::{BTreeMap, BTreeSet};

use crate::types::{div_round_bankers_u128, GamError, MetaDimensionId, BPS_ONE};

use super::{
    requires_citation_entailment_audit, HybridWorkRubricEvaluation, MetaDimensionScore,
    WorkAssessmentProfile, WorkProfileBlend, WorkRubricEvaluation, ALL_META_DIMENSIONS,
    MIN_ETHICS_WEIGHT_BPS, MIN_PROVENANCE_WEIGHT_BPS,
};

/// Fail-closed validation of a [`WorkAssessmentProfile`]:
/// - all 6 [`MetaDimensionId`] keys must be present,
/// - `EthicsAndRightsCompliance >= 500 bps` and `ProvenanceAndAttribution >= 500 bps`,
/// - exact sum across all 6 dimensions equals `10_000 bps`.
pub fn validate_work_profile(profile: &WorkAssessmentProfile) -> Result<u64, GamError> {
    let mut sum: u128 = 0;
    for dim in ALL_META_DIMENSIONS {
        let Some(&w) = profile.weights_bps.get(&dim) else {
            return Err(GamError::MissingMandatoryMetric(format!(
                "WorkAssessmentProfile {:?} missing meta-dimension {dim:?}",
                profile.profile_id
            )));
        };
        sum = sum.saturating_add(u128::from(w));
    }
    if profile.weights_bps.len() != ALL_META_DIMENSIONS.len() {
        return Err(GamError::Invariant(format!(
            "WorkAssessmentProfile {:?} contains unexpected meta-dimensions",
            profile.profile_id
        )));
    }
    let ethics_w = profile.weights_bps[&MetaDimensionId::EthicsAndRightsCompliance];
    if ethics_w < MIN_ETHICS_WEIGHT_BPS {
        return Err(GamError::Invariant(format!(
            "EthicsAndRightsCompliance weight {ethics_w} bps is below non-negotiable floor {MIN_ETHICS_WEIGHT_BPS} bps"
        )));
    }
    let prov_w = profile.weights_bps[&MetaDimensionId::ProvenanceAndAttribution];
    if prov_w < MIN_PROVENANCE_WEIGHT_BPS {
        return Err(GamError::Invariant(format!(
            "ProvenanceAndAttribution weight {prov_w} bps is below non-negotiable floor {MIN_PROVENANCE_WEIGHT_BPS} bps"
        )));
    }
    if sum != u128::from(BPS_ONE) {
        return Err(GamError::WeightSumMismatch {
            expected: BPS_ONE,
            actual: sum.min(u128::from(u64::MAX)) as u64,
        });
    }
    Ok(BPS_ONE)
}

/// Fail-closed validation of a [`WorkProfileBlend`].
pub fn validate_work_profile_blend(blend: &WorkProfileBlend) -> Result<u64, GamError> {
    let mut seen = BTreeSet::new();
    let mut weight_sum: u128 = 0;
    for entry in std::iter::once(&blend.primary).chain(blend.secondaries.iter()) {
        validate_work_profile(&entry.profile)?;
        if entry.profile_weight_bps == 0 {
            return Err(GamError::Invariant(format!(
                "profile {:?} in WorkProfileBlend must have positive weight",
                entry.profile.profile_id
            )));
        }
        if !seen.insert(entry.profile.profile_id) {
            return Err(GamError::Invariant(format!(
                "duplicate WorkProfileId {:?} in WorkProfileBlend",
                entry.profile.profile_id
            )));
        }
        weight_sum = weight_sum.saturating_add(u128::from(entry.profile_weight_bps));
    }
    if weight_sum != u128::from(BPS_ONE) {
        return Err(GamError::WeightSumMismatch {
            expected: BPS_ONE,
            actual: weight_sum.min(u128::from(u64::MAX)) as u64,
        });
    }
    Ok(BPS_ONE)
}

/// Evaluate one [`WorkAssessmentProfile`] against all 6 [`MetaDimensionScore`]s
/// using exact `u128` banker's rounding and fail-closed ethics gating.
pub fn compute_work_profile_composite_bps(
    profile: &WorkAssessmentProfile,
    scores: &[MetaDimensionScore],
) -> Result<WorkRubricEvaluation, GamError> {
    let weight_sum_bps = validate_work_profile(profile)?;
    let mut by_dim: BTreeMap<MetaDimensionId, &MetaDimensionScore> = BTreeMap::new();
    for entry in scores {
        ensure_dim_score_bounds(entry)?;
        if by_dim.insert(entry.dimension, entry).is_some() {
            return Err(GamError::Invariant(format!(
                "duplicate score for meta-dimension {:?}",
                entry.dimension
            )));
        }
    }

    let mut weighted_num: u128 = 0;
    let mut bottleneck_bps: u64 = BPS_ONE;
    let mut bottleneck_dim = ALL_META_DIMENSIONS[0];
    let mut ordered_scores = Vec::with_capacity(ALL_META_DIMENSIONS.len());
    let mut ethics_score: u64 = 0;

    for (idx, dim) in ALL_META_DIMENSIONS.iter().copied().enumerate() {
        let Some(score) = by_dim.get(&dim).copied() else {
            return Err(GamError::MissingMandatoryMetric(format!(
                "missing score for meta-dimension {dim:?}"
            )));
        };
        let weight = profile.weights_bps[&dim];
        weighted_num += u128::from(weight) * u128::from(score.score_bps);
        if idx == 0 || score.score_bps < bottleneck_bps {
            bottleneck_bps = score.score_bps;
            bottleneck_dim = dim;
        }
        if dim == MetaDimensionId::EthicsAndRightsCompliance {
            ethics_score = score.score_bps;
        }
        ordered_scores.push(score.clone());
    }

    let composite_bps = div_round_bankers_u128(weighted_num, u128::from(BPS_ONE)) as u64;
    let ethics_hard_floor_passed = ethics_score == BPS_ONE;

    Ok(WorkRubricEvaluation {
        profile_id: profile.profile_id,
        originality_polarity: profile.originality_polarity,
        weight_sum_bps,
        composite_bps,
        work_rubric_bottleneck_bps: bottleneck_bps,
        bottleneck_dimension: bottleneck_dim,
        ethics_hard_floor_passed,
        ready_for_sign_off: ethics_hard_floor_passed,
        citation_entailment_required: requires_citation_entailment_audit(profile.profile_id),
        dimension_scores: ordered_scores,
    })
}

/// Evaluate a hybrid multi-profile [`WorkProfileBlend`] with exact integer-bps
/// weighting, global bottleneck selection, and fail-closed ethics floor gating.
pub fn compute_hybrid_work_profile_bps(
    blend: &WorkProfileBlend,
    primary_scores: &[MetaDimensionScore],
    secondary_scores: &[Vec<MetaDimensionScore>],
) -> Result<HybridWorkRubricEvaluation, GamError> {
    let profile_weight_sum_bps = validate_work_profile_blend(blend)?;
    if secondary_scores.len() != blend.secondaries.len() {
        return Err(GamError::Invariant(format!(
            "expected {} secondary score sets, got {}",
            blend.secondaries.len(),
            secondary_scores.len()
        )));
    }

    let primary_eval = compute_work_profile_composite_bps(&blend.primary.profile, primary_scores)?;
    let mut weighted_num: u128 =
        u128::from(blend.primary.profile_weight_bps) * u128::from(primary_eval.composite_bps);
    let mut bottleneck_bps = primary_eval.work_rubric_bottleneck_bps;
    let mut bottleneck_profile = primary_eval.profile_id;
    let mut bottleneck_dimension = primary_eval.bottleneck_dimension;
    let mut ethics_hard_floor_passed = primary_eval.ethics_hard_floor_passed;
    let mut profile_composites = vec![(
        primary_eval.profile_id,
        blend.primary.profile_weight_bps,
        primary_eval.composite_bps,
    )];

    let mut secondaries_eval = Vec::with_capacity(blend.secondaries.len());
    for (entry, scores) in blend.secondaries.iter().zip(secondary_scores.iter()) {
        let eval = compute_work_profile_composite_bps(&entry.profile, scores)?;
        weighted_num += u128::from(entry.profile_weight_bps) * u128::from(eval.composite_bps);
        if eval.work_rubric_bottleneck_bps < bottleneck_bps {
            bottleneck_bps = eval.work_rubric_bottleneck_bps;
            bottleneck_profile = eval.profile_id;
            bottleneck_dimension = eval.bottleneck_dimension;
        }
        ethics_hard_floor_passed &= eval.ethics_hard_floor_passed;
        profile_composites.push((eval.profile_id, entry.profile_weight_bps, eval.composite_bps));
        secondaries_eval.push(eval);
    }

    let hybrid_composite_bps = div_round_bankers_u128(weighted_num, u128::from(BPS_ONE)) as u64;

    Ok(HybridWorkRubricEvaluation {
        primary: primary_eval,
        secondaries: secondaries_eval,
        profile_weight_sum_bps,
        hybrid_composite_bps,
        work_rubric_bottleneck_bps: bottleneck_bps,
        bottleneck_profile,
        bottleneck_dimension,
        ethics_hard_floor_passed,
        ready_for_sign_off: ethics_hard_floor_passed,
        profile_composites,
    })
}

fn ensure_dim_score_bounds(entry: &MetaDimensionScore) -> Result<(), GamError> {
    for (label, value) in [
        ("score_bps", Some(entry.score_bps)),
        ("automated_score_bps", entry.automated_score_bps),
        ("human_rubric_score_bps", entry.human_rubric_score_bps),
    ] {
        if let Some(v) = value {
            if v > BPS_ONE {
                return Err(GamError::Invariant(format!(
                    "meta-dimension {:?} {label} {v} exceeds {BPS_ONE}",
                    entry.dimension
                )));
            }
        }
    }
    Ok(())
}
