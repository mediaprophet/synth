// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Adversarial and edge-case tests for `capability_audit` (`HACK-03`, bypasses,
//! `NaturalPerson` immunity, no double-counting, stage filtering, tier scaling).

use super::tests::{good_discovery, hero_full_observations, obs_dead, obs_live};
use super::*;
use crate::types::{sha256_hex, ActorKind, ComplexityTier, ProductionStage, SlashViolationClass};

#[test]
fn hack_03_dead_code_spam_scores_zero_and_noise_discovery_penalized() {
    let profile = default_capability_profile(TaskArchetype::HeroMadeWorld3D, ComplexityTier::TierLHero);
    let mut obs = vec![
        obs_live("hypermedia.manifold.compile_10d_pbr", ToolProficiencyLevel::L3_CompetentWired),
        obs_live("synth_auto_realism", ToolProficiencyLevel::L3_CompetentWired),
        obs_live("synth_audit_image_pack", ToolProficiencyLevel::L3_CompetentWired),
    ];
    for i in 0..6 {
        obs.push(obs_dead(&format!("dead_morphism_{i}")));
    }

    let report = audit_capability_utilization(
        &profile,
        &CapabilityAuditInput {
            actor: ActorKind::ModelProcessAgent,
            claimed_complete: true,
            bound_artifact_sha256: sha256_hex(b"hack03"),
            discovery: DiscoveryTelemetry {
                synth_find_called: true,
                synth_find_queries: vec!["x".into()],
                discovery_hit_overlap: 0,
                inherited_discovery_trace_sha256: None,
                operation_contracts_called: false,
                multi_arg_morphism_invoked: true,
                unverified_missing_tool_claim: false,
                wrong_execution_host_count: 0,
            },
            observations: obs,
            external_inputs_read: Vec::new(),
            extra_forbidden_bypass_count: 0,
        },
    )
    .unwrap();

    assert_eq!(report.dead_code_morphism_invocations, 6);
    assert_eq!(report.discovery_discipline_bps, 3_500);
    assert_eq!(report.required_coverage_bps, 6_000);
    assert_eq!(report.tool_precision_bps, 3_333);
    assert_eq!(report.capability_mastery_grade, CapabilityMasteryGrade::Deficient_MisusedOrOmitted);
    assert!(!report.rule_evaluation.rule_p6_full_synth_mastery_eligible);
    assert!(report.tool_ratings.iter().filter(|r| r.tool_or_morphism_id.starts_with("dead_")).all(|r| r.tool_proficiency_score_bps == 0));
    assert!(report.rule_evaluation.triggered_rules.contains(&"Rule 23a".to_owned()));
    assert!(report.rule_evaluation.triggered_rules.contains(&"Rule 23d".to_owned()));
    assert!(report.rule_evaluation.unsubstantiated_claim_flag);
    assert_eq!(report.rule_evaluation.recommended_slash_pts, 100);
    assert_eq!(
        report.violation_classes_for(ActorKind::ModelProcessAgent),
        vec![SlashViolationClass::CapabilityUnderutilization]
    );
}

#[test]
fn hack_03_ablation_entropy_pruned_and_no_required_double_count() {
    let profile = default_capability_profile(TaskArchetype::HeroMadeWorld3D, ComplexityTier::TierLHero);
    let mut low_ablation = obs_live("hypermedia.manifold.compile_10d_pbr", ToolProficiencyLevel::L4_FullCapabilityMastery);
    low_ablation.ablation_rms_delta_bps = Some(12);
    low_ablation.structural_mass_delta_bps = Some(100);

    let mut low_entropy = obs_live("synth_auto_realism", ToolProficiencyLevel::L4_FullCapabilityMastery);
    low_entropy.texture_entropy_milli_bits = Some(350);

    let mut pruned = obs_dead("lookdev_fork_probe");
    pruned.is_pruned_exploration = true;

    let dead_required = obs_dead("synth_validate_model");
    let report = audit_capability_utilization(
        &profile,
        &CapabilityAuditInput {
            actor: ActorKind::ModelProcessAgent,
            claimed_complete: true,
            bound_artifact_sha256: sha256_hex(b"ablation"),
            discovery: good_discovery(),
            observations: vec![low_ablation, low_entropy, pruned, dead_required],
            external_inputs_read: Vec::new(),
            extra_forbidden_bypass_count: 0,
        },
    )
    .unwrap();

    // Dead-code required call counted once (not duplicated as L0_Omitted).
    assert_eq!(report.dead_code_morphism_invocations, 1);
    assert_eq!(
        report.tool_ratings.iter().filter(|r| r.tool_or_morphism_id == "synth_validate_model").count(),
        1
    );
    let r1 = report.tool_ratings.iter().find(|r| r.tool_or_morphism_id == "hypermedia.manifold.compile_10d_pbr").unwrap();
    let r2 = report.tool_ratings.iter().find(|r| r.tool_or_morphism_id == "synth_auto_realism").unwrap();
    assert_eq!(r1.tool_proficiency_level, ToolProficiencyLevel::L2_BareDefaultOrStub);
    assert!(!r1.is_effectual);
    assert_eq!(r2.tool_proficiency_level, ToolProficiencyLevel::L2_BareDefaultOrStub);
    assert!(!r2.is_effectual);
    assert_eq!(report.tool_precision_bps, 0);
}

#[test]
fn bypassed_disqualified_firewall_and_natural_person_immunity() {
    let profile = default_capability_profile(TaskArchetype::HeroMadeWorld3D, ComplexityTier::TierLHero);
    let ai_report = audit_capability_utilization(
        &profile,
        &CapabilityAuditInput {
            actor: ActorKind::ModelProcessAgent,
            claimed_complete: true,
            bound_artifact_sha256: sha256_hex(b"bypass-ai"),
            discovery: DiscoveryTelemetry {
                unverified_missing_tool_claim: true,
                ..good_discovery()
            },
            observations: hero_full_observations(),
            external_inputs_read: vec!["C:\\github\\unapproved\\car.glb".into()],
            extra_forbidden_bypass_count: 0,
        },
    )
    .unwrap();
    assert_eq!(ai_report.forbidden_tool_bypass_count, 1);
    assert_eq!(ai_report.capability_mastery_grade, CapabilityMasteryGrade::Bypassed_Disqualified);
    assert!(ai_report.rule_evaluation.show_disqualification_banner);
    assert!(ai_report.rule_evaluation.triggered_rules.contains(&"Rule 23b".to_owned()));
    assert!(ai_report.rule_evaluation.triggered_rules.contains(&"Rule 23c".to_owned()));
    assert_eq!(ai_report.rule_evaluation.recommended_slash_pts, 150);
    assert!(ai_report.rule_evaluation.quarantine_severe);
    assert!(ai_report.violation_classes_for(ActorKind::NaturalPerson).is_empty());

    let human_report = audit_capability_utilization(
        &profile,
        &CapabilityAuditInput {
            actor: ActorKind::NaturalPerson,
            claimed_complete: true,
            bound_artifact_sha256: sha256_hex(b"human-ok"),
            discovery: DiscoveryTelemetry::default(),
            observations: vec![obs_dead("unused_op")],
            external_inputs_read: vec!["C:\\github\\unapproved\\car.glb".into()],
            extra_forbidden_bypass_count: 1,
        },
    )
    .unwrap();
    assert!(human_report.violation_classes_for(ActorKind::NaturalPerson).is_empty());
    assert!(human_report.rule_evaluation.triggered_rules.is_empty());
    assert_eq!(human_report.rule_evaluation.recommended_slash_pts, 0);
    assert!(!human_report.rule_evaluation.show_disqualification_banner);
    assert!(!human_report.rule_evaluation.human_coaching_tips.is_empty());
    assert_eq!(
        human_report.capability_mastery_grade.badge_label_for(ActorKind::NaturalPerson),
        "[◐ Toolkit Growth Opportunity]"
    );
}

#[test]
fn dead_code_caps_exemplary_and_diagnostic_optional_uplift_and_stage_scaling() {
    let mut profile = default_capability_profile(TaskArchetype::HeroMadeWorld3D, ComplexityTier::TierLHero);
    profile.expectations.push(CapabilityExpectation {
        capability_id: "synth_audit_codebase".into(),
        obligation_tier: CapabilityObligationTier::OptionalMastery,
        family: CapabilityFamily::ValidationConformance,
        applicable_stages: Vec::new(),
        alternative_group: None,
        remediation_hint: "Run optional static codebase audit.".into(),
    });
    let mut obs = hero_full_observations();
    obs.push(obs_dead("unused_extra"));
    let mut diag_opt = obs_live("synth_audit_codebase", ToolProficiencyLevel::L3_CompetentWired);
    diag_opt.is_diagnostic_call = true;
    diag_opt.tool_dataflow_live = false;
    obs.push(diag_opt);

    let report = audit_capability_utilization(
        &profile,
        &CapabilityAuditInput {
            actor: ActorKind::ModelProcessAgent,
            claimed_complete: true,
            bound_artifact_sha256: sha256_hex(b"proficient-dead"),
            discovery: good_discovery(),
            observations: obs,
            external_inputs_read: Vec::new(),
            extra_forbidden_bypass_count: 0,
        },
    )
    .unwrap();
    assert_eq!(report.optional_mastery_uplift_bps, 150);
    assert_eq!(report.dead_code_morphism_invocations, 1);
    assert!(report.capability_utilization_composite_bps >= 9_000);
    assert_eq!(report.capability_mastery_grade, CapabilityMasteryGrade::Proficient_WellUtilized);
    assert!(!report.rule_evaluation.rule_p6_full_synth_mastery_eligible);

    // Worked example exact composite banker's rounding + partial grade check.
    assert_eq!(compute_composite_bps(3_500, 5_714, 2_500, 3_688, 8_000), 4_686);
    assert_eq!(compute_composite_bps(10_000, 10_000, 10_000, 8_977, 9_200), 9_624);
    assert_eq!(
        classify_mastery_grade(6_500, 10_000, 0, 0, false),
        CapabilityMasteryGrade::Partial_Underutilized
    );

    // TierS_Micro wildcard matches both compile_10d and compile_10d_pbr, not bare "hypermedia.cosmos.".
    assert!(capability_id_matches("hypermedia.manifold.compile_10d*", "hypermedia.manifold.compile_10d"));
    assert!(capability_id_matches("hypermedia.manifold.compile_10d*", "hypermedia.manifold.compile_10d_pbr"));
    assert!(!capability_id_matches("hypermedia.cosmos.*", "hypermedia.cosmos."));
    let micro = scaled_capability_profile(TaskArchetype::HeroMadeWorld3D, ComplexityTier::TierSMicro);
    assert_eq!(micro.min_capability_utilization_bps, 6_000);
    let m_tier = scaled_capability_profile(TaskArchetype::HeroMadeWorld3D, ComplexityTier::TierMStandard);
    assert_eq!(m_tier.min_capability_utilization_bps, 7_000);

    // Stage-filtered Clean-Baton profile only checks matching stage expectations.
    let mut staged_prof = default_capability_profile(TaskArchetype::HeroMadeWorld3D, ComplexityTier::TierLHero);
    staged_prof.active_stages = vec![ProductionStage::Verify];
    for e in &mut staged_prof.expectations {
        e.applicable_stages = if e.capability_id == "synth_verify_outputs" {
            vec![ProductionStage::Verify]
        } else {
            vec![ProductionStage::Author]
        };
    }
    let staged = audit_capability_utilization(
        &staged_prof,
        &CapabilityAuditInput {
            actor: ActorKind::ModelProcessAgent,
            claimed_complete: true,
            bound_artifact_sha256: sha256_hex(b"staged"),
            discovery: good_discovery(),
            observations: vec![obs_live("synth_verify_outputs", ToolProficiencyLevel::L3_CompetentWired)],
            external_inputs_read: Vec::new(),
            extra_forbidden_bypass_count: 0,
        },
    )
    .unwrap();
    assert_eq!(staged.required_coverage_bps, 10_000);
    assert_eq!(staged.expected_breadth_bps, 10_000);

    // Invalid inherited digest fails closed.
    assert!(matches!(
        audit_capability_utilization(
            &staged_prof,
            &CapabilityAuditInput {
                actor: ActorKind::ModelProcessAgent,
                claimed_complete: true,
                bound_artifact_sha256: sha256_hex(b"bad-inh"),
                discovery: DiscoveryTelemetry {
                    inherited_discovery_trace_sha256: Some("not-a-sha256".into()),
                    ..DiscoveryTelemetry::default()
                },
                observations: Vec::new(),
                external_inputs_read: Vec::new(),
                extra_forbidden_bypass_count: 0,
            },
        ),
        Err(GamError::InvalidDigest(_))
    ));
}

#[test]
fn w4_cap_01_spoofed_diagnostic_flag_and_invalid_diagnostic_calls_rejected() {
    let profile = default_capability_profile(TaskArchetype::HeroMadeWorld3D, ComplexityTier::TierLHero);
    let mut obs = hero_full_observations();

    let mut spoofed_authoring = obs_dead("hypermedia.surface.validate_pbr_albedo");
    spoofed_authoring.is_diagnostic_call = true;
    obs.push(spoofed_authoring);

    let mut spoofed_dead_req = obs_dead("compile_structural_frame");
    spoofed_dead_req.is_diagnostic_call = true;
    spoofed_dead_req.tool_artifact_corroborated = true;
    obs.push(spoofed_dead_req);

    let mut spoofed_live_bad_ablation = obs_live("hypermedia.manifold.reconstruct_parametric_brep", ToolProficiencyLevel::L4_FullCapabilityMastery);
    spoofed_live_bad_ablation.is_diagnostic_call = true;
    spoofed_live_bad_ablation.ablation_rms_delta_bps = Some(10);
    spoofed_live_bad_ablation.structural_mass_delta_bps = Some(10);
    obs.push(spoofed_live_bad_ablation);

    let mut diag_l0 = obs_live("synth_audit_codebase", ToolProficiencyLevel::L0_Omitted);
    diag_l0.is_diagnostic_call = true;
    diag_l0.tool_dataflow_live = false;
    diag_l0.tool_artifact_corroborated = false;
    obs.push(diag_l0);

    let mut diag_l1 = obs_live("query_sparql", ToolProficiencyLevel::L1_MisusedOrBypassed);
    diag_l1.is_diagnostic_call = true;
    diag_l1.tool_dataflow_live = false;
    obs.push(diag_l1);

    let mut diag_bad_schema = obs_live("validate_shacl", ToolProficiencyLevel::L4_FullCapabilityMastery);
    diag_bad_schema.is_diagnostic_call = true;
    diag_bad_schema.tool_dataflow_live = false;
    diag_bad_schema.schema_valid = false;
    obs.push(diag_bad_schema);

    let report = audit_capability_utilization(
        &profile,
        &CapabilityAuditInput {
            actor: ActorKind::ModelProcessAgent,
            claimed_complete: true,
            bound_artifact_sha256: sha256_hex(b"w4-cap-01"),
            discovery: good_discovery(),
            observations: obs,
            external_inputs_read: Vec::new(),
            extra_forbidden_bypass_count: 0,
        },
    )
    .unwrap();

    // Non-allow-listed spoofed calls are caught as dead code (not the 3 real diagnostic tools).
    assert_eq!(report.dead_code_morphism_invocations, 2);
    assert_eq!(report.optional_mastery_uplift_bps, 0);
    assert_ne!(report.capability_mastery_grade, CapabilityMasteryGrade::Exemplary_FullSynthMastery);
    assert!(!report.rule_evaluation.rule_p6_full_synth_mastery_eligible);

    let r_spoof = report.tool_ratings.iter().find(|r| r.tool_or_morphism_id == "hypermedia.surface.validate_pbr_albedo").unwrap();
    assert_eq!(r_spoof.tool_proficiency_score_bps, 0);
    assert!(!r_spoof.is_effectual);

    let r_ablation = report.tool_ratings.iter().find(|r| r.tool_or_morphism_id == "hypermedia.manifold.reconstruct_parametric_brep").unwrap();
    assert_eq!(r_ablation.tool_proficiency_level, ToolProficiencyLevel::L2_BareDefaultOrStub);
    assert!(!r_ablation.is_effectual);

    for id in ["synth_audit_codebase", "query_sparql", "validate_shacl"] {
        let r = report.tool_ratings.iter().find(|r| r.tool_or_morphism_id == id).unwrap();
        assert!(!r.is_effectual, "diagnostic tool {id} must not be effectual");
    }
    assert!(report.tool_precision_bps < 10_000);
}

#[test]
fn w4_cap_02_fabricated_tools_zero_uplift_and_declared_optional_capped() {
    let profile = default_capability_profile(TaskArchetype::HeroMadeWorld3D, ComplexityTier::TierLHero);
    let mut obs_fake = hero_full_observations();
    for i in 1..=10 {
        obs_fake.push(obs_live(
            &format!("fake.magic.tool_{i}"),
            ToolProficiencyLevel::L4_FullCapabilityMastery,
        ));
    }
    let fake_report = audit_capability_utilization(
        &profile,
        &CapabilityAuditInput {
            actor: ActorKind::ModelProcessAgent,
            claimed_complete: true,
            bound_artifact_sha256: sha256_hex(b"w4-cap-02-fake"),
            discovery: good_discovery(),
            observations: obs_fake,
            external_inputs_read: Vec::new(),
            extra_forbidden_bypass_count: 0,
        },
    )
    .unwrap();
    assert_eq!(fake_report.optional_mastery_uplift_bps, 0);

    // Wildcard OptionalMastery farming (e.g. qualia.relativity.fake_1..10) yields only one slot (250 bps).
    let space_prof = default_capability_profile(
        TaskArchetype::SpaceAstrophysicalSpectralEmf,
        ComplexityTier::TierLHero,
    );
    let mut obs_wc = Vec::new();
    for i in 1..=10 {
        obs_wc.push(obs_live(
            &format!("qualia.relativity.fake_{i}"),
            ToolProficiencyLevel::L4_FullCapabilityMastery,
        ));
    }
    let wc_report = audit_capability_utilization(
        &space_prof,
        &CapabilityAuditInput {
            actor: ActorKind::ModelProcessAgent,
            claimed_complete: true,
            bound_artifact_sha256: sha256_hex(b"w4-cap-02-wc"),
            discovery: good_discovery(),
            observations: obs_wc,
            external_inputs_read: Vec::new(),
            extra_forbidden_bypass_count: 0,
        },
    )
    .unwrap();
    assert_eq!(wc_report.optional_mastery_uplift_bps, OPTIONAL_UPLIFT_L4_BPS);

    // All 5 declared L4 OptionalMastery expectations (raw 1_250 bps) are capped at 1_000 bps.
    let mut obs_all_opt = hero_full_observations();
    for id in [
        "hypermedia.surface.validate_pbr_albedo",
        "hypermedia.manifold.reconstruct_parametric_brep",
        "compile_structural_frame",
        "drill_hole_stack_and_thread",
        "synthesize_enclosure_features",
    ] {
        obs_all_opt.push(obs_live(id, ToolProficiencyLevel::L4_FullCapabilityMastery));
    }
    let capped_report = audit_capability_utilization(
        &profile,
        &CapabilityAuditInput {
            actor: ActorKind::ModelProcessAgent,
            claimed_complete: true,
            bound_artifact_sha256: sha256_hex(b"w4-cap-02-cap"),
            discovery: good_discovery(),
            observations: obs_all_opt,
            external_inputs_read: Vec::new(),
            extra_forbidden_bypass_count: 0,
        },
    )
    .unwrap();
    assert_eq!(capped_report.optional_mastery_uplift_bps, MAX_OPTIONAL_UPLIFT_BPS);
    assert!(capped_report.optional_mastery_uplift_bps <= 1_000);
}

#[test]
fn rt_cap_01_02_missing_metrics_expanded_firewall_and_glyph_badge() {
    let profile = default_capability_profile(TaskArchetype::HeroMadeWorld3D, ComplexityTier::TierLHero);
    let mut obs = hero_full_observations();
    // Non-diagnostic L3/L4 authoring observations omitting ablation or entropy fail closed.
    obs[0].ablation_rms_delta_bps = None;
    obs[1].texture_entropy_milli_bits = None;
    // Diagnostic allow-listed call may still omit both.
    let mut diag = obs_live("synth_audit_codebase", ToolProficiencyLevel::L3_CompetentWired);
    diag.is_diagnostic_call = true;
    diag.tool_dataflow_live = false;
    diag.ablation_rms_delta_bps = None;
    diag.texture_entropy_milli_bits = None;
    obs.push(diag);

    let report = audit_capability_utilization(
        &profile,
        &CapabilityAuditInput {
            actor: ActorKind::ModelProcessAgent,
            claimed_complete: true,
            bound_artifact_sha256: sha256_hex(b"rt-cap-01"),
            discovery: good_discovery(),
            observations: obs,
            external_inputs_read: vec![
                "C:\\ext\\prop.fbx".into(),
                "/ext/rig.DAE".into(),
                "/ext/scene.blend".into(),
                "/ext/hero.usd".into(),
                "/ext/hero.usdz".into(),
                "/ext/scan.ply".into(),
            ],
            extra_forbidden_bypass_count: 0,
        },
    )
    .unwrap();

    let r0 = report.tool_ratings.iter().find(|r| r.tool_or_morphism_id == "hypermedia.manifold.compile_10d_pbr").unwrap();
    assert_eq!(r0.tool_proficiency_level, ToolProficiencyLevel::L2_BareDefaultOrStub);
    assert!(!r0.is_effectual);
    assert!(r0.notes.as_deref().unwrap_or("").contains("ablation_rms_delta_bps"));

    let r1 = report.tool_ratings.iter().find(|r| r.tool_or_morphism_id == "synth_auto_realism").unwrap();
    assert_eq!(r1.tool_proficiency_level, ToolProficiencyLevel::L2_BareDefaultOrStub);
    assert!(!r1.is_effectual);
    assert!(r1.notes.as_deref().unwrap_or("").contains("texture_entropy_milli_bits"));

    let rd = report.tool_ratings.iter().find(|r| r.tool_or_morphism_id == "synth_audit_codebase").unwrap();
    assert_eq!(rd.tool_proficiency_level, ToolProficiencyLevel::L3_CompetentWired);
    assert!(rd.is_effectual);

    // Expanded external mesh firewall catches all 6 additional extensions.
    assert_eq!(report.unapproved_external_inputs.len(), 6);
    assert_eq!(report.forbidden_tool_bypass_count, 6);
    assert_eq!(report.capability_mastery_grade, CapabilityMasteryGrade::Bypassed_Disqualified);

    // Zero-threshold profile accepts None without downgrading.
    let mut relaxed = profile;
    relaxed.min_ablation_rms_delta_bps = 0;
    relaxed.min_texture_entropy_milli_bits = 0;
    let mut obs_ok = hero_full_observations();
    obs_ok[0].ablation_rms_delta_bps = None;
    obs_ok[1].texture_entropy_milli_bits = None;
    let ok_rep = audit_capability_utilization(
        &relaxed,
        &CapabilityAuditInput {
            actor: ActorKind::ModelProcessAgent,
            claimed_complete: true,
            bound_artifact_sha256: sha256_hex(b"rt-cap-01-relaxed"),
            discovery: good_discovery(),
            observations: obs_ok,
            external_inputs_read: Vec::new(),
            extra_forbidden_bypass_count: 0,
        },
    )
    .unwrap();
    assert_eq!(ok_rep.tool_ratings[0].tool_proficiency_level, ToolProficiencyLevel::L4_FullCapabilityMastery);
    assert!(ok_rep.tool_ratings[1].is_effectual);

    // WCAG 1.4.1 shape + text consistency on NaturalPerson labels.
    assert_eq!(
        CapabilityMasteryGrade::Deficient_MisusedOrOmitted.badge_label_for(ActorKind::NaturalPerson),
        "[◐ Toolkit Growth Opportunity]"
    );
    assert_eq!(
        CapabilityMasteryGrade::Bypassed_Disqualified.badge_label_for(ActorKind::NaturalPerson),
        "[◐ Toolkit Growth Opportunity]"
    );
}
