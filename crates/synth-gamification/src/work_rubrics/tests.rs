// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Unit and adversarial tests for `work_rubrics`.

use std::collections::BTreeSet;

use super::*;
use crate::types::is_valid_sha256_hex;

fn mk_scores(vals: [u64; 6], source: EvaluationSource) -> Vec<MetaDimensionScore> {
    ALL_META_DIMENSIONS
        .iter()
        .copied()
        .zip(vals)
        .map(|(dim, v)| MetaDimensionScore::new(dim, v, source))
        .collect()
}

#[test]
fn all_11_canonical_profiles_sum_to_10000_and_meet_floors() {
    assert_eq!(ALL_WORK_PROFILES.len(), 11);
    let mut seen = BTreeSet::new();
    for id in ALL_WORK_PROFILES {
        assert!(seen.insert(id));
        let profile = default_profile(id);
        assert_eq!(validate_work_profile(&profile).unwrap(), BPS_ONE);
        assert!(profile.weights_bps[&MetaDimensionId::EthicsAndRightsCompliance] >= MIN_ETHICS_WEIGHT_BPS);
        assert!(profile.weights_bps[&MetaDimensionId::ProvenanceAndAttribution] >= MIN_PROVENANCE_WEIGHT_BPS);
        assert!(is_valid_sha256_hex(&profile.digest_sha256().unwrap()));
    }

    assert_eq!(
        default_profile(WorkProfileId::EncyclopediaReference).originality_polarity,
        OriginalityPolarity::NeutralSynthesisRequired
    );
    assert_eq!(
        default_profile(WorkProfileId::ScientificPaper).originality_polarity,
        OriginalityPolarity::NoveltyOrReplicationRequired
    );
    assert_eq!(
        default_profile(WorkProfileId::InteractiveQapSoftware).originality_polarity,
        OriginalityPolarity::SpecificationLocked
    );
    assert_eq!(
        default_profile(WorkProfileId::EngineeringCadDfmSimulation).originality_polarity,
        OriginalityPolarity::SpecificationLocked
    );
    assert!(requires_citation_entailment_audit(WorkProfileId::EncyclopediaReference));
    assert!(requires_citation_entailment_audit(WorkProfileId::ScientificPaper));
    assert!(!requires_citation_entailment_audit(WorkProfileId::Spatial3DModel));
}

#[test]
fn validates_floors_and_exact_weight_sum_fail_closed() {
    // Ethics below 500 bps rejected even when sum == 10_000.
    let mut low_ethics = default_profile(WorkProfileId::Spatial3DModel);
    low_ethics.weights_bps.insert(MetaDimensionId::EthicsAndRightsCompliance, 499);
    low_ethics.weights_bps.insert(MetaDimensionId::StructuralIntegrity, 3_001);
    assert!(matches!(validate_work_profile(&low_ethics), Err(GamError::Invariant(_))));

    // Provenance below 500 bps rejected even when sum == 10_000.
    let mut low_prov = default_profile(WorkProfileId::LiteraryBook);
    low_prov.weights_bps.insert(MetaDimensionId::ProvenanceAndAttribution, 499);
    low_prov.weights_bps.insert(MetaDimensionId::OriginalityVsSynthesis, 3_001);
    assert!(matches!(validate_work_profile(&low_prov), Err(GamError::Invariant(_))));

    // Boundary 500/500 passes.
    let boundary = build_weights(3_000, 3_000, 1_500, 500, 1_500, 500);
    let ok = default_profile(WorkProfileId::VisualFineArt).with_weights(boundary);
    assert!(ok.is_ok());

    // Sum mismatch rejected.
    let mut bad_sum = default_profile(WorkProfileId::Spatial3DModel);
    bad_sum.weights_bps.insert(MetaDimensionId::UsabilityAndInteroperability, 1_499);
    assert!(matches!(
        validate_work_profile(&bad_sum),
        Err(GamError::WeightSumMismatch { expected: 10_000, actual: 9_999 })
    ));

    // Missing dimension rejected.
    let mut missing = default_profile(WorkProfileId::Spatial3DModel);
    missing.weights_bps.remove(&MetaDimensionId::OriginalityVsSynthesis);
    assert!(matches!(
        validate_work_profile(&missing),
        Err(GamError::MissingMandatoryMetric(_))
    ));
}

#[test]
fn doc13_outback_ute_spatial_3d_composite_and_bottleneck_match() {
    let profile = default_profile(WorkProfileId::Spatial3DModel);
    // Doc 13 §3.4 Attempt #2: 9300, 9026, 9100, 10000, 9250, 10000 -> 9379 bps.
    let scores = mk_scores(
        [9_300, 9_026, 9_100, 10_000, 9_250, 10_000],
        EvaluationSource::AutomatedProbe,
    );
    let eval = compute_work_profile_composite_bps(&profile, &scores).unwrap();
    assert_eq!(eval.composite_bps, 9_379);
    assert_eq!(eval.work_rubric_bottleneck_bps, 9_026);
    assert_eq!(eval.bottleneck_dimension, MetaDimensionId::FidelityAndAccuracy);
    assert!(eval.ethics_hard_floor_passed);
    assert!(eval.ready_for_sign_off);
}

#[test]
fn ethics_hard_floor_fails_closed_even_at_9999_bps() {
    let profile = default_profile(WorkProfileId::ScientificPaper);
    let scores = mk_scores(
        [10_000, 10_000, 10_000, 10_000, 10_000, 9_999],
        EvaluationSource::AutomatedProbe,
    );
    let eval = compute_work_profile_composite_bps(&profile, &scores).unwrap();
    assert_eq!(eval.composite_bps, 10_000); // rounded from 9999.9!
    assert_eq!(eval.work_rubric_bottleneck_bps, 9_999);
    assert_eq!(eval.bottleneck_dimension, MetaDimensionId::EthicsAndRightsCompliance);
    assert!(!eval.ethics_hard_floor_passed);
    assert!(!eval.ready_for_sign_off);
}

#[test]
fn hybrid_7000_3000_blend_matches_encyclopedia_and_specimen_example() {
    let primary = default_profile(WorkProfileId::EncyclopediaReference);
    let secondary = default_profile(WorkProfileId::Spatial3DModel)
        .with_polarity(OriginalityPolarity::FidelityLocked);
    assert_eq!(primary.originality_polarity, OriginalityPolarity::NeutralSynthesisRequired);
    assert_eq!(secondary.originality_polarity, OriginalityPolarity::FidelityLocked);

    let blend = WorkProfileBlend::pair(
        primary,
        DEFAULT_HYBRID_PRIMARY_WEIGHT_BPS,
        secondary,
        DEFAULT_HYBRID_SECONDARY_WEIGHT_BPS,
    )
    .unwrap();

    // Primary EncyclopediaReference (1500, 2500, 1000, 2500, 1500, 1000):
    // 1500*9200 + 2500*9400 + 1000*8800 + 2500*9800 + 1500*9300 + 1000*10000
    // = 13_800_000 + 23_500_000 + 8_800_000 + 24_500_000 + 13_950_000 + 10_000_000
    // = 94_550_000 -> 9455 bps!
    let primary_scores = mk_scores(
        [9_200, 9_400, 8_800, 9_800, 9_300, 10_000],
        EvaluationSource::HybridBlended,
    );
    // Secondary Spatial3DModel (2500, 2500, 1000, 1500, 1500, 1000):
    // 2500*9200 + 2500*9100 + 1000*9000 + 1500*9500 + 1500*9000 + 1000*10000
    // = 23_000_000 + 22_750_000 + 9_000_000 + 14_250_000 + 13_500_000 + 10_000_000
    // = 92_500_000 -> 9250 bps (or let's test exact 9260 bps -> 9396.5 banker's round to 9396!).
    // Increase Usability by +66? Wait: 1500*67 = 100_500; instead Structural 9240 -> +100_000 -> 9260!
    let secondary_scores = mk_scores(
        [9_240, 9_100, 9_000, 9_500, 9_000, 10_000],
        EvaluationSource::AutomatedProbe,
    );

    let hybrid = compute_hybrid_work_profile_bps(&blend, &primary_scores, &[secondary_scores]).unwrap();
    assert_eq!(hybrid.primary.composite_bps, 9_455);
    assert_eq!(hybrid.secondaries[0].composite_bps, 9_260);
    // (7000 * 9455 + 3000 * 9260) / 10000 = 93_965_000 / 10_000 = 9396.5 -> even 9396!
    assert_eq!(hybrid.hybrid_composite_bps, 9_396);
    assert_eq!(hybrid.work_rubric_bottleneck_bps, 8_800);
    assert_eq!(hybrid.bottleneck_profile, WorkProfileId::EncyclopediaReference);
    assert_eq!(hybrid.bottleneck_dimension, MetaDimensionId::OriginalityVsSynthesis);
    assert!(hybrid.ethics_hard_floor_passed);
    assert!(hybrid.ready_for_sign_off);
}

#[test]
fn hybrid_ethics_failure_in_secondary_blocks_sign_off_and_rejects_bad_blends() {
    let blend = WorkProfileBlend::pair(
        default_profile(WorkProfileId::EncyclopediaReference),
        7_000,
        default_profile(WorkProfileId::Spatial3DModel),
        3_000,
    )
    .unwrap();
    let p_ok = mk_scores([10_000; 6], EvaluationSource::AutomatedProbe);
    let s_bad_ethics = mk_scores(
        [10_000, 10_000, 10_000, 10_000, 10_000, 9_500],
        EvaluationSource::AutomatedProbe,
    );
    let hybrid = compute_hybrid_work_profile_bps(&blend, &p_ok, &[s_bad_ethics]).unwrap();
    assert!(!hybrid.ethics_hard_floor_passed);
    assert!(!hybrid.ready_for_sign_off);
    assert_eq!(hybrid.work_rubric_bottleneck_bps, 9_500);
    assert_eq!(hybrid.bottleneck_profile, WorkProfileId::Spatial3DModel);

    // Bad blend weight sum.
    assert!(matches!(
        WorkProfileBlend::pair(
            default_profile(WorkProfileId::EncyclopediaReference),
            7_000,
            default_profile(WorkProfileId::Spatial3DModel),
            2_500,
        ),
        Err(GamError::WeightSumMismatch { expected: 10_000, actual: 9_500 })
    ));

    // Duplicate profile in blend.
    assert!(matches!(
        WorkProfileBlend::pair(
            default_profile(WorkProfileId::Spatial3DModel),
            5_000,
            default_profile(WorkProfileId::Spatial3DModel),
            5_000,
        ),
        Err(GamError::Invariant(_))
    ));

    // Out-of-range and duplicate dimension scores rejected.
    let mut bad_score = mk_scores([9_000; 6], EvaluationSource::AutomatedProbe);
    bad_score[0].score_bps = 10_001;
    assert!(matches!(
        compute_work_profile_composite_bps(&default_profile(WorkProfileId::LiteraryBook), &bad_score),
        Err(GamError::Invariant(_))
    ));
    let mut dup_score = mk_scores([9_000; 6], EvaluationSource::AutomatedProbe);
    dup_score[1].dimension = dup_score[0].dimension;
    assert!(matches!(
        compute_work_profile_composite_bps(&default_profile(WorkProfileId::LiteraryBook), &dup_score),
        Err(GamError::Invariant(_))
    ));
    assert!(matches!(
        compute_hybrid_work_profile_bps(&blend, &p_ok, &[]),
        Err(GamError::Invariant(_))
    ));
}
