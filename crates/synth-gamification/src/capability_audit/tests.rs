// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Core unit tests for `capability_audit` (11 archetypes, rubric, P6, waivers).

use super::*;
use crate::types::{sha256_hex, ActorKind, ComplexityTier};

pub(super) fn obs_live(id: &str, level: ToolProficiencyLevel) -> ToolInvocationObservation {
    ToolInvocationObservation {
        tool_or_morphism_id: id.into(),
        tool_proficiency_level: level,
        tool_dataflow_live: true,
        tool_artifact_corroborated: true,
        is_diagnostic_call: false,
        schema_valid: true,
        wrong_execution_host: false,
        is_forbidden_bypass: false,
        is_pruned_exploration: false,
        ablation_rms_delta_bps: Some(680),
        structural_mass_delta_bps: None,
        texture_entropy_milli_bits: Some(4_200),
        observed_shortcut: None,
    }
}

pub(super) fn obs_dead(id: &str) -> ToolInvocationObservation {
    ToolInvocationObservation {
        tool_or_morphism_id: id.into(),
        tool_proficiency_level: ToolProficiencyLevel::L4_FullCapabilityMastery,
        tool_dataflow_live: false,
        tool_artifact_corroborated: false,
        is_diagnostic_call: false,
        schema_valid: true,
        wrong_execution_host: false,
        is_forbidden_bypass: false,
        is_pruned_exploration: false,
        ablation_rms_delta_bps: Some(12),
        structural_mass_delta_bps: None,
        texture_entropy_milli_bits: Some(350),
        observed_shortcut: Some("unused return handle".into()),
    }
}

pub(super) fn good_discovery() -> DiscoveryTelemetry {
    DiscoveryTelemetry {
        synth_find_called: true,
        synth_find_queries: vec!["xpbd vehicle suspension".into()],
        discovery_hit_overlap: 3,
        inherited_discovery_trace_sha256: None,
        operation_contracts_called: true,
        multi_arg_morphism_invoked: true,
        unverified_missing_tool_claim: false,
        wrong_execution_host_count: 0,
    }
}

pub(super) fn hero_full_observations() -> Vec<ToolInvocationObservation> {
    vec![
        obs_live("hypermedia.manifold.compile_10d_pbr", ToolProficiencyLevel::L4_FullCapabilityMastery),
        obs_live("synth_auto_realism", ToolProficiencyLevel::L4_FullCapabilityMastery),
        obs_live("synth_audit_image_pack", ToolProficiencyLevel::L4_FullCapabilityMastery),
        obs_live("synth_validate_model", ToolProficiencyLevel::L3_CompetentWired),
        obs_live("synth_verify_outputs", ToolProficiencyLevel::L3_CompetentWired),
        obs_live("hypermedia.surface.unwrap_slim", ToolProficiencyLevel::L3_CompetentWired),
        obs_live("hypermedia.surface.compute_mikktspace", ToolProficiencyLevel::L3_CompetentWired),
        obs_live("hypermedia.surface.cook_material_graph", ToolProficiencyLevel::L4_FullCapabilityMastery),
        obs_live("hypermedia.surface.bake_mesh_maps_cage", ToolProficiencyLevel::L3_CompetentWired),
        obs_live("synth_hero_materials", ToolProficiencyLevel::L4_FullCapabilityMastery),
    ]
}

#[test]
fn all_eleven_archetypes_and_fourteen_families_present() {
    assert_eq!(TaskArchetype::ALL.len(), 11);
    assert_eq!(CapabilityFamily::ALL.len(), 14);
    for arch in TaskArchetype::ALL {
        let profile = default_capability_profile(arch, ComplexityTier::TierLHero);
        assert_eq!(profile.min_capability_utilization_bps, 7_500);
        assert!(profile.expectations.iter().any(|e| e.obligation_tier == CapabilityObligationTier::Required));
        assert!(profile.expectations.iter().any(|e| e.obligation_tier == CapabilityObligationTier::Expected));
        assert!(profile.expectations.iter().any(|e| e.obligation_tier == CapabilityObligationTier::OptionalMastery));
    }
    let space = default_capability_profile(TaskArchetype::SpaceAstrophysicalSpectralEmf, ComplexityTier::TierLHero);
    assert!(space.expectations.iter().any(|e| e.capability_id == "hypermedia.cosmos.*"));
    assert!(space.expectations.iter().any(|e| e.capability_id == "hypermedia.electromagnetics.seal_q42emf64_v4"));
    assert!(space.expectations.iter().any(|e| e.capability_id == "qualia.relativity.*"));
}

#[test]
fn proficiency_levels_and_mastery_grade_caps() {
    assert_eq!(ToolProficiencyLevel::L0_Omitted.base_score_bps(), 0);
    assert_eq!(ToolProficiencyLevel::L1_MisusedOrBypassed.base_score_bps(), 1_500);
    assert_eq!(ToolProficiencyLevel::L2_BareDefaultOrStub.base_score_bps(), 4_500);
    assert_eq!(ToolProficiencyLevel::L3_CompetentWired.base_score_bps(), 8_000);
    assert_eq!(ToolProficiencyLevel::L4_FullCapabilityMastery.base_score_bps(), 10_000);

    assert_eq!(CapabilityMasteryGrade::Exemplary_FullSynthMastery.quality_mult_cap_bps(), 20_000);
    assert_eq!(CapabilityMasteryGrade::Proficient_WellUtilized.quality_mult_cap_bps(), 12_500);
    assert_eq!(CapabilityMasteryGrade::Partial_Underutilized.quality_mult_cap_bps(), 10_000);
    assert_eq!(CapabilityMasteryGrade::Deficient_MisusedOrOmitted.quality_mult_cap_bps(), 10_000);
    assert_eq!(CapabilityMasteryGrade::Bypassed_Disqualified.quality_mult_cap_bps(), 10_000);
}

#[test]
fn exemplary_hero_and_rule_p6_award_eligibility() {
    let profile = default_capability_profile(TaskArchetype::HeroMadeWorld3D, ComplexityTier::TierLHero);
    let mut obs = hero_full_observations();
    obs.push(obs_live("hypermedia.surface.validate_pbr_albedo", ToolProficiencyLevel::L4_FullCapabilityMastery));
    let report = audit_capability_utilization(
        &profile,
        &CapabilityAuditInput {
            actor: ActorKind::ModelProcessAgent,
            claimed_complete: true,
            bound_artifact_sha256: sha256_hex(b"hero-ok"),
            discovery: good_discovery(),
            observations: obs,
            external_inputs_read: Vec::new(),
            extra_forbidden_bypass_count: 0,
        },
    )
    .unwrap();
    assert_eq!(report.discovery_discipline_bps, 10_000);
    assert_eq!(report.required_coverage_bps, 10_000);
    assert_eq!(report.expected_breadth_bps, 10_000);
    assert_eq!(report.core_mean_quality_bps, 9_000);
    assert_eq!(report.optional_mastery_uplift_bps, 250);
    assert_eq!(report.invocation_quality_bps, 9_250);
    assert_eq!(report.tool_precision_bps, 10_000);
    assert_eq!(report.capability_utilization_composite_bps, 9_812);
    assert_eq!(report.capability_mastery_grade, CapabilityMasteryGrade::Exemplary_FullSynthMastery);
    assert!(report.rule_evaluation.rule_p6_full_synth_mastery_eligible);
    assert_eq!(report.rule_evaluation.eligible_award_code.as_deref(), Some("full-synth-mastery"));
    assert!(report.violation_classes_for(ActorKind::ModelProcessAgent).is_empty());
    assert!(is_valid_sha256_hex(&report.report_digest_sha256));
}

#[test]
fn optional_mastery_uplift_never_dilutes_core_mean() {
    let profile = default_capability_profile(TaskArchetype::HeroMadeWorld3D, ComplexityTier::TierLHero);
    let base_obs = hero_full_observations();
    let base = audit_capability_utilization(
        &profile,
        &CapabilityAuditInput {
            actor: ActorKind::ModelProcessAgent,
            claimed_complete: true,
            bound_artifact_sha256: sha256_hex(b"no-opt"),
            discovery: good_discovery(),
            observations: base_obs.clone(),
            external_inputs_read: Vec::new(),
            extra_forbidden_bypass_count: 0,
        },
    )
    .unwrap();
    let mut with_opts = base_obs;
    with_opts.push(obs_live("hypermedia.surface.validate_pbr_albedo", ToolProficiencyLevel::L3_CompetentWired));
    with_opts.push(obs_live("hypermedia.manifold.reconstruct_parametric_brep", ToolProficiencyLevel::L4_FullCapabilityMastery));
    with_opts.push(obs_live("compile_structural_frame", ToolProficiencyLevel::L2_BareDefaultOrStub));
    let opt = audit_capability_utilization(
        &profile,
        &CapabilityAuditInput {
            actor: ActorKind::ModelProcessAgent,
            claimed_complete: true,
            bound_artifact_sha256: sha256_hex(b"with-opt"),
            discovery: good_discovery(),
            observations: with_opts,
            external_inputs_read: Vec::new(),
            extra_forbidden_bypass_count: 0,
        },
    )
    .unwrap();
    assert_eq!(opt.core_mean_quality_bps, base.core_mean_quality_bps);
    assert_eq!(opt.optional_mastery_uplift_bps, 400);
    assert_eq!(opt.invocation_quality_bps, (base.core_mean_quality_bps + 400).min(BPS_ONE));
    assert!(opt.invocation_quality_bps >= base.invocation_quality_bps);
}

#[test]
fn capability_waiver_allows_expected_only_and_rejects_required() {
    let mut profile = default_capability_profile(TaskArchetype::HeroMadeWorld3D, ComplexityTier::TierLHero);
    profile.waivers.push(CapabilityWaiver {
        waived_capability_id: "hypermedia.surface.bake_mesh_maps_cage".into(),
        waived_obligation_tier: CapabilityObligationTier::Expected,
        waived_by_did: "did:qi:steward-0001".into(),
        waived_by_actor: ActorKind::NaturalPerson,
        attestation_digest_sha256: sha256_hex(b"att-1"),
        waiver_reason: "Stylized flat vector cel preset".into(),
    });
    let obs: Vec<_> = hero_full_observations()
        .into_iter()
        .filter(|o| o.tool_or_morphism_id != "hypermedia.surface.bake_mesh_maps_cage")
        .collect();
    let ok = audit_capability_utilization(
        &profile,
        &CapabilityAuditInput {
            actor: ActorKind::ModelProcessAgent,
            claimed_complete: true,
            bound_artifact_sha256: sha256_hex(b"waived-ok"),
            discovery: good_discovery(),
            observations: obs.clone(),
            external_inputs_read: Vec::new(),
            extra_forbidden_bypass_count: 0,
        },
    )
    .unwrap();
    assert_eq!(ok.expected_breadth_bps, 10_000);
    assert_eq!(ok.waived_expected_ids, vec!["hypermedia.surface.bake_mesh_maps_cage"]);

    let mk_input = |tag: &[u8]| CapabilityAuditInput {
        actor: ActorKind::ModelProcessAgent,
        claimed_complete: true,
        bound_artifact_sha256: sha256_hex(tag),
        discovery: good_discovery(),
        observations: obs.clone(),
        external_inputs_read: Vec::new(),
        extra_forbidden_bypass_count: 0,
    };
    let mut bad_req = profile.clone();
    bad_req.waivers.push(CapabilityWaiver {
        waived_capability_id: "synth_validate_model".into(),
        waived_obligation_tier: CapabilityObligationTier::Required,
        waived_by_did: "did:qi:steward-0001".into(),
        waived_by_actor: ActorKind::NaturalPerson,
        attestation_digest_sha256: sha256_hex(b"att-2"),
        waiver_reason: "Attempted bypass".into(),
    });
    assert!(matches!(audit_capability_utilization(&bad_req, &mk_input(b"bad-w")), Err(GamError::Invariant(_))));

    let mut spoof_req = profile.clone();
    spoof_req.waivers[0].waived_capability_id = "synth_validate_model".into();
    assert!(matches!(audit_capability_utilization(&spoof_req, &mk_input(b"spoof-w")), Err(GamError::Invariant(_))));

    let mut wildcard_waiver = profile.clone();
    wildcard_waiver.waivers[0].waived_capability_id = "synth_*".into();
    assert!(matches!(audit_capability_utilization(&wildcard_waiver, &mk_input(b"wc-w")), Err(GamError::Invariant(_))));

    let mut ai_waiver = profile;
    ai_waiver.waivers[0].waived_by_actor = ActorKind::ModelProcessAgent;
    assert!(matches!(audit_capability_utilization(&ai_waiver, &mk_input(b"ai-w")), Err(GamError::Invariant(_))));
}

#[test]
fn space_spectral_archetype_11_wildcards_and_alternative_group() {
    let profile = default_capability_profile(
        TaskArchetype::SpaceAstrophysicalSpectralEmf,
        ComplexityTier::TierXLChronicle,
    );
    assert_eq!(profile.min_capability_utilization_bps, 8_000);
    let obs = vec![
        obs_live("hypermedia.cosmos.ephemeris_propagate", ToolProficiencyLevel::L4_FullCapabilityMastery),
        obs_live("hypermedia.electromagnetics.verify_mueller_surface_sheaf", ToolProficiencyLevel::L4_FullCapabilityMastery),
        obs_live("hypermedia.electromagnetics.seal_q42emf64_v4", ToolProficiencyLevel::L4_FullCapabilityMastery),
        obs_live("synth_validate_model", ToolProficiencyLevel::L3_CompetentWired),
        obs_live("hypermedia.electromagnetics.project_observer_standpoint", ToolProficiencyLevel::L4_FullCapabilityMastery),
        obs_live("hypermedia.electromagnetics.project_metamer_nullspace", ToolProficiencyLevel::L3_CompetentWired),
        obs_live("hypermedia.electromagnetics.render_spectral_slice", ToolProficiencyLevel::L4_FullCapabilityMastery),
        obs_live("hypermedia.cosmos.integrate_symplectic_nbody_and_spice_ephemeris", ToolProficiencyLevel::L4_FullCapabilityMastery),
        obs_live("synth_audit_image_pack", ToolProficiencyLevel::L4_FullCapabilityMastery),
        obs_live("qualia.relativity.transform_observer_worldline_aberration_and_doppler_emf", ToolProficiencyLevel::L4_FullCapabilityMastery),
    ];
    let report = audit_capability_utilization(
        &profile,
        &CapabilityAuditInput {
            actor: ActorKind::ModelProcessAgent,
            claimed_complete: true,
            bound_artifact_sha256: sha256_hex(b"space-emf"),
            discovery: DiscoveryTelemetry {
                inherited_discovery_trace_sha256: Some(sha256_hex(b"upstream-trace")),
                ..DiscoveryTelemetry::default()
            },
            observations: obs,
            external_inputs_read: Vec::new(),
            extra_forbidden_bypass_count: 0,
        },
    )
    .unwrap();
    assert_eq!(report.discovery_discipline_bps, 10_000);
    assert_eq!(report.required_coverage_bps, 10_000);
    assert_eq!(report.expected_breadth_bps, 10_000);
    assert_eq!(report.optional_mastery_uplift_bps, 250);
    assert_eq!(report.capability_mastery_grade, CapabilityMasteryGrade::Exemplary_FullSynthMastery);
    assert!(report.rule_evaluation.rule_p6_full_synth_mastery_eligible);
}
