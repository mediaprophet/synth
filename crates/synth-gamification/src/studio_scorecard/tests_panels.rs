// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Unit and adversarial tests for `studio_scorecard` domain panels:
//! Cross-Domain Rubrics (6 Meta-Dimensions & 11 profiles), Synth Toolkit
//! Capability Mastery (11 archetypes, `L0`–`L4`), `.q42` Evidence Grounding
//! (`E1`–`E5` & `FictionalWorldCanon`), Space Physics (`B15`) & Spectral EMF
//! multi-illuminant sweep (`>= 3` SPDs, `VIS_ONLY` gate), and full page layout.

use super::tests::{
    assert_human_view_clean, assert_zero_active_content, build_sample_scorecard, sample_dim_scores,
    sample_lightbox,
};
use super::*;
use crate::arena_mechanics::evaluate_neighborhood_counts;
use crate::capability_audit::{
    audit_capability_utilization, default_capability_profile, CapabilityAuditInput,
    DiscoveryTelemetry, TaskArchetype, ToolInvocationObservation, ToolProficiencyLevel,
};
use crate::evidence_grounding::{
    evaluate_evidence_grounding, EvidenceBindingAssertion, EvidenceGroundingInput,
    EvidenceVaultProfile,
};
use crate::logic_analysis::SubjectiveLogicOpinion;
use crate::space_spectral_audit::{
    audit_standpoint_gate, evaluate_space_spectral_audit, seal_spectral_radiance_bundle,
    BandRadianceSample, EmfEpistemicClass, IlluminantSample, IlluminantSpdKind, ObserverStandpoint,
    SpectralRadianceProofBundle,
};
use crate::types::{
    sha256_hex, ActorKind, ComplexityTier, EvidenceProfileKind, GravityRegime, WorkProfileId,
};
use crate::work_rubrics::{
    compute_hybrid_work_profile_bps, default_profile, WorkProfileBlend, ALL_WORK_PROFILES,
};

fn sample_capability_report(actor: ActorKind, bypassed: bool) -> crate::capability_audit::CapabilityUtilizationReport {
    let profile = default_capability_profile(TaskArchetype::HeroMadeWorld3D, ComplexityTier::TierMStandard);
    let input = CapabilityAuditInput {
        actor,
        claimed_complete: true,
        bound_artifact_sha256: sha256_hex(b"cap-artifact"),
        discovery: DiscoveryTelemetry {
            synth_find_called: true,
            synth_find_queries: vec!["compile_10d_pbr".into()],
            discovery_hit_overlap: 1,
            operation_contracts_called: true,
            multi_arg_morphism_invoked: true,
            ..Default::default()
        },
        observations: vec![ToolInvocationObservation {
            tool_or_morphism_id: "hypermedia.manifold.compile_10d_pbr".into(),
            tool_proficiency_level: if bypassed {
                ToolProficiencyLevel::L1_MisusedOrBypassed
            } else {
                ToolProficiencyLevel::L4_FullCapabilityMastery
            },
            tool_dataflow_live: !bypassed,
            tool_artifact_corroborated: !bypassed,
            is_diagnostic_call: false,
            schema_valid: true,
            wrong_execution_host: false,
            is_forbidden_bypass: bypassed,
            is_pruned_exploration: false,
            ablation_rms_delta_bps: Some(400),
            structural_mass_delta_bps: Some(900),
            texture_entropy_milli_bits: Some(3_500),
            observed_shortcut: None,
        }],
        external_inputs_read: Vec::new(),
        extra_forbidden_bypass_count: 0,
    };
    audit_capability_utilization(&profile, &input).unwrap()
}

fn sample_evidence_eval(
    actor: ActorKind,
    kind: EvidenceProfileKind,
    shelfware_neglect: bool,
) -> crate::evidence_grounding::EvidenceGroundingEvaluation {
    let mut profile = EvidenceVaultProfile::default_for_kind("ev-profile", kind);
    let q42_sha = sha256_hex(b"evidence-vault-q42");
    profile.bound_evidence_q42_sha256 = Some(q42_sha.clone());
    let input = EvidenceGroundingInput {
        actor,
        claimed_complete: true,
        verified: true,
        bound_evidence_q42_sha256: q42_sha,
        bound_artifact_sha256: sha256_hex(b"ev-artifact"),
        evidence_collection_completeness_bps: 9_600,
        evidence_constraint_consumption_bps: if shelfware_neglect { 0 } else { 9_400 },
        evidence_output_conformance_bps: if shelfware_neglect { 4_000 } else { 9_600 },
        evidence_source_diversity_bps: 9_200,
        josang_opinion: Some(SubjectiveLogicOpinion {
            belief_bps: 9_120,
            disbelief_bps: 240,
            uncertainty_bps: 640,
            base_rate_bps: 5_000,
        }),
        belnap_both_contradictions: 0,
        dem_elevation_rmse_mm: (kind == EvidenceProfileKind::EarthTerrainGis).then_some(210),
        watercourse_alignment_bps: (kind == EvidenceProfileKind::EarthTerrainGis).then_some(9_250),
        placed_taxa: Vec::new(),
        composed_assets: Vec::new(),
        precomputed_non_native_species_violation_count: 0,
        precomputed_anachronism_violation_count: 0,
        binding_assertions: vec![EvidenceBindingAssertion {
            parameter_id: "body_height_mm".into(),
            q42_assertion_iri: "urn:ecopunk:height".into(),
            queried_in_tool_trace: !shelfware_neglect,
            verified_on_output: !shelfware_neglect,
        }],
    };
    evaluate_evidence_grounding(&profile, &input).unwrap()
}

fn sample_three_spd_sweep() -> Vec<IlluminantSample> {
    vec![
        IlluminantSample {
            illuminant: IlluminantSpdKind::SolarAM0_5778K,
            bands: vec![
                BandRadianceSample {
                    wavelength_nm: 460,
                    incident_radiance_bps: 8_000,
                    surface_reflectance_bps: 7_000,
                    reflected_radiance_bps: 5_600,
                },
                BandRadianceSample {
                    wavelength_nm: 589,
                    incident_radiance_bps: 8_000,
                    surface_reflectance_bps: 200,
                    reflected_radiance_bps: 160,
                },
            ],
            measured_luminance_bps: 5_760,
            measured_blue_channel_bps: 5_600,
        },
        IlluminantSample {
            illuminant: IlluminantSpdKind::WhiteLed4000K,
            bands: vec![
                BandRadianceSample {
                    wavelength_nm: 460,
                    incident_radiance_bps: 6_000,
                    surface_reflectance_bps: 7_000,
                    reflected_radiance_bps: 4_200,
                },
                BandRadianceSample {
                    wavelength_nm: 589,
                    incident_radiance_bps: 6_000,
                    surface_reflectance_bps: 200,
                    reflected_radiance_bps: 120,
                },
            ],
            measured_luminance_bps: 4_320,
            measured_blue_channel_bps: 4_200,
        },
        IlluminantSample {
            illuminant: IlluminantSpdKind::NarrowBandSodium589nm,
            bands: vec![
                BandRadianceSample {
                    wavelength_nm: 460,
                    incident_radiance_bps: 50,
                    surface_reflectance_bps: 7_000,
                    reflected_radiance_bps: 35,
                },
                BandRadianceSample {
                    wavelength_nm: 589,
                    incident_radiance_bps: 9_000,
                    surface_reflectance_bps: 200,
                    reflected_radiance_bps: 180,
                },
            ],
            measured_luminance_bps: 215,
            measured_blue_channel_bps: 35,
        },
    ]
}

fn sealed_space_bundle(
    regime: GravityRegime,
    gravity_mm: u64,
    pressure_pa: u64,
    drift_bps: u64,
) -> SpectralRadianceProofBundle {
    let mut bundle = SpectralRadianceProofBundle {
        bound_artifact_sha256: sha256_hex(b"lunar-rover"),
        gravity_regime: regime,
        surface_gravity_mm_per_s2: gravity_mm,
        surface_pressure_pa: pressure_pa,
        orbital_energy_drift_bps: drift_bps,
        illuminant_sweep_count: 3,
        gravity_regime_conformance_passed: true,
        spectral_reflectance_bound: true,
        mueller_passivity_passed: true,
        illuminant_chromatic_response_passed: true,
        vacuum_atmosphere_lighting_consistent: true,
        verified: true,
        digest_sha256: String::new(),
    };
    seal_spectral_radiance_bundle(&mut bundle).unwrap();
    bundle
}

#[test]
fn rubric_panel_renders_six_meta_dimensions_and_all_eleven_profiles() {
    let blend = WorkProfileBlend::pair(
        default_profile(WorkProfileId::EncyclopediaReference),
        7_000,
        default_profile(WorkProfileId::Spatial3DModel),
        3_000,
    )
    .unwrap();
    let mut primary_dims = sample_dim_scores(9_100);
    let mut secondary_dims = sample_dim_scores(8_800);
    primary_dims[5].score_bps = 10_000;
    secondary_dims[5].score_bps = 10_000;
    let eval = compute_hybrid_work_profile_bps(&blend, &primary_dims, &[secondary_dims]).unwrap();

    let html = render_rubric_panel_html(&eval, ActorKind::NaturalPerson, DisclosureLevel::Level1_Craft);
    assert_human_view_clean(&html);
    for dim in [
        "Structural Integrity",
        "Fidelity &amp; Accuracy",
        "Originality vs. Synthesis",
        "Provenance &amp; Attribution",
        "Usability &amp; Interop",
        "Ethics &amp; Rights Compliance",
    ] {
        assert!(html.contains(dim), "missing meta-dimension '{dim}'");
    }
    for pid in ALL_WORK_PROFILES {
        assert!(html.contains(&format!("data-profile=\"{pid:?}\"")));
    }
    assert!(html.contains("[✓ ETHICS FLOOR OK]"));
    assert!(html.contains("[✓ ACTIVE]"));
    assert!(html.contains("[○ CATALOG]"));

    let fail_eval = compute_hybrid_work_profile_bps(&blend, &sample_dim_scores(9_100), &[sample_dim_scores(8_800)]).unwrap();
    let human_fail_html = render_rubric_panel_html(&fail_eval, ActorKind::NaturalPerson, DisclosureLevel::Level1_Craft);
    assert_human_view_clean(&human_fail_html);
    assert!(human_fail_html.contains("[▲ ETHICS CHECK NEEDED]"));
    let ai_fail_html = render_rubric_panel_html(&fail_eval, ActorKind::ModelProcessAgent, DisclosureLevel::Level1_Craft);
    assert_zero_active_content(&ai_fail_html);
    assert!(ai_fail_html.contains("[✕ ETHICS FLOOR FAILED]"));
}

#[test]
fn capability_panel_scrubs_human_view_and_shows_ai_badges() {
    let human_rep = sample_capability_report(ActorKind::NaturalPerson, true);
    let human_html = render_capability_panel_html(&human_rep, ActorKind::NaturalPerson, DisclosureLevel::Level2_Ledger);
    assert_human_view_clean(&human_html);
    assert!(human_html.contains("Synth Toolkit Discovery &amp; Mastery"));
    assert!(human_html.contains("[◐ Toolkit Growth Opportunity]"));
    assert!(human_html.contains("L1_NeedsGuidance"));
    for arch in TaskArchetype::ALL {
        assert!(human_html.contains(arch.profile_slug()));
    }

    let ai_rep = sample_capability_report(ActorKind::ModelProcessAgent, true);
    let ai_html = render_capability_panel_html(&ai_rep, ActorKind::ModelProcessAgent, DisclosureLevel::Level2_Ledger);
    assert_zero_active_content(&ai_html);
    assert!(ai_html.contains("[✕ BYPASSED]"));
    assert!(ai_html.contains("Forbidden bypasses: 1"));
}

#[test]
fn evidence_panel_renders_e1_to_e5_fiction_canon_and_dual_persona_status() {
    let gis_ok = sample_evidence_eval(ActorKind::NaturalPerson, EvidenceProfileKind::EarthTerrainGis, false);
    let gis_html = render_evidence_panel_html(&gis_ok, ActorKind::NaturalPerson, DisclosureLevel::Level2_Ledger);
    assert_human_view_clean(&gis_html);
    assert!(gis_html.contains("E2 — Earth Terrain / GIS"));
    assert!(gis_html.contains("210 mm"));
    assert!(gis_html.contains("92.5%"));
    assert!(gis_html.contains("b=9120 d=240 u=640 a=5000"));
    assert!(gis_html.contains("evidence-faithful-craftsman"));

    let fic = sample_evidence_eval(ActorKind::NaturalPerson, EvidenceProfileKind::FictionalWorldCanon, false);
    let fic_html = render_evidence_panel_html(&fic, ActorKind::NaturalPerson, DisclosureLevel::Level1_Craft);
    assert_human_view_clean(&fic_html);
    assert!(fic_html.contains("[◆ FICTIONAL WORLD CANON]"));

    let human_neglect = sample_evidence_eval(ActorKind::NaturalPerson, EvidenceProfileKind::SpeciesTaxon, true);
    let human_neg_html = render_evidence_panel_html(&human_neglect, ActorKind::NaturalPerson, DisclosureLevel::Level2_Ledger);
    assert_human_view_clean(&human_neg_html);
    assert!(human_neg_html.contains("[▲ FACT-CHECK SUGGESTED]"));

    let ai_neglect = sample_evidence_eval(ActorKind::ModelProcessAgent, EvidenceProfileKind::SpeciesTaxon, true);
    let ai_neg_html = render_evidence_panel_html(&ai_neglect, ActorKind::ModelProcessAgent, DisclosureLevel::Level2_Ledger);
    assert_zero_active_content(&ai_neg_html);
    assert!(ai_neg_html.contains("[✕ EVIDENCE NEGLECT]"));
    assert!(ai_neg_html.contains("Rule 25a"));
}

#[test]
fn space_spectral_panel_renders_b15_gravity_pressure_drift_and_three_spds() {
    let lunar = sealed_space_bundle(GravityRegime::LunarLowG, 1_620, 0, 18);
    let lunar_verdict = evaluate_space_spectral_audit(ActorKind::NaturalPerson, &lunar).unwrap();
    let sweep = sample_three_spd_sweep();
    let sg_ok = audit_standpoint_gate(
        ActorKind::NaturalPerson,
        EmfEpistemicClass::VisOnly,
        ObserverStandpoint::HumanPhotopicD65,
    );
    let input = SpaceSpectralPanelInput {
        bundle: &lunar,
        verdict: &lunar_verdict,
        sweep_samples: &sweep,
        declared_emissive: false,
        standpoint_gate: Some(&sg_ok),
    };
    let html = render_space_spectral_panel_html(&input, ActorKind::NaturalPerson, DisclosureLevel::Level2_Ledger).unwrap();
    assert_human_view_clean(&html);
    for expected in [
        "B15_SpaceOrbitalGravityPhysics",
        "LunarLowG",
        "1,620 mm/s²",
        "0 Pa (Vacuum — exterior airborne sound silenced)",
        "18 / 10,000 bps",
        "3 / 3",
        "SolarAM0_5778K",
        "WhiteLED_4000K",
        "NarrowBandSodium_589nm",
        "HumanPhotopicD65",
        "spectral-and-cosmic-physicist",
        "[✓ VERIFIED]",
    ] {
        assert!(html.contains(expected), "missing spectral panel marker '{expected}'");
    }

    // Zero-G waiver + AI drift failure shows exact B1 waiver & Rule 26d.
    let zerog_bad = sealed_space_bundle(GravityRegime::ZeroGMicrogravity, 0, 0, 250);
    let zerog_verdict = evaluate_space_spectral_audit(ActorKind::ModelProcessAgent, &zerog_bad).unwrap();
    let sg_rej = audit_standpoint_gate(
        ActorKind::ModelProcessAgent,
        EmfEpistemicClass::VisOnly,
        ObserverStandpoint::LwirThermal,
    );
    let ai_input = SpaceSpectralPanelInput {
        bundle: &zerog_bad,
        verdict: &zerog_verdict,
        sweep_samples: &sweep[..2],
        declared_emissive: false,
        standpoint_gate: Some(&sg_rej),
    };
    let ai_html = render_space_spectral_panel_html(&ai_input, ActorKind::ModelProcessAgent, DisclosureLevel::Level2_Ledger).unwrap();
    assert_zero_active_content(&ai_html);
    assert!(ai_html.contains("[◆ WAIVED: Free-Fall / Non-Terrestrial Frame]"));
    assert!(ai_html.contains("2 / 3"));
    assert!(ai_html.contains("Rule 26d"));
    assert!(ai_html.contains("[✕ FAIL]"));
}

#[test]
fn full_studio_page_enforces_csp_zero_js_and_clean_human_body() {
    let sc = build_sample_scorecard(ActorKind::NaturalPerson, true, true);
    let lb = sample_lightbox(true);
    let sv = build_scorecard_view(&sc, Some(&lb), DisclosureLevel::Level2_Ledger);
    let board = build_arena_board_view(
        "Full Page",
        ActorKind::NaturalPerson,
        &[],
        None,
        &[],
        &[evaluate_neighborhood_counts("p1", 3, 3).unwrap()],
    )
    .unwrap();
    let cap = sample_capability_report(ActorKind::NaturalPerson, true);
    let ev = sample_evidence_eval(ActorKind::NaturalPerson, EvidenceProfileKind::SpaceAstrophysical, false);
    let lunar = sealed_space_bundle(GravityRegime::LunarLowG, 1_620, 0, 18);
    let lunar_v = evaluate_space_spectral_audit(ActorKind::NaturalPerson, &lunar).unwrap();
    let sweep = sample_three_spd_sweep();
    let sp = SpaceSpectralPanelInput {
        bundle: &lunar,
        verdict: &lunar_v,
        sweep_samples: &sweep,
        declared_emissive: false,
        standpoint_gate: None,
    };

    let page = render_scorecard_studio_page(
        "Scorecard <script>SLASH</script>",
        Some(&board),
        &sv,
        Some(&cap),
        Some(&ev),
        Some(&sp),
    )
    .unwrap();
    assert_zero_active_content(&page);
    assert!(page.contains("default-src 'none'"));
    let body_start = page.find("<body>").expect("<body> present");
    let body_slice = &page[body_start..];
    assert_human_view_clean(body_slice);
}

#[test]
fn pol3_scrub_words_percent_encoded_traversal_role_allowlist_and_komi_recompute() {
    let scrubbed = scrub_human_punitive_text("Forfeit SANCTION Clawback PUNISHMENT");
    for forbidden in ["forfeit", "sanction", "clawback", "punish"] {
        assert!(!scrubbed.to_ascii_lowercase().contains(forbidden), "leaked {forbidden}: {scrubbed}");
    }

    let sc = build_sample_scorecard(ActorKind::NaturalPerson, false, false);
    let mut view = build_scorecard_view(&sc, None, DisclosureLevel::Level1_Craft);
    for enc in ["https://example.org/%2e%2e/secret", "assets/%2E%2e/x.png"] {
        view.line_items[0].diagnostic_artifact_uri = Some(enc.into());
        view.line_items[0].safe_uri = Some(enc.into());
        assert!(render_scorecard_html(&view).unwrap().contains("[▲ OMITTED: UNSAFE URI]"));
    }

    let mut lb = sample_lightbox(true);
    lb.columns[0].role = "evil\" onclick=\"alert(1)".into();
    let lb_html = render_diff_lightbox_html(&lb, ActorKind::NaturalPerson);
    assert_human_view_clean(&lb_html);
    assert!(lb_html.contains("lightbox-col-unknown"));
    assert!(lb_html.contains("data-role=\"unknown\""));
    assert!(lb_html.contains("[▲ UNKNOWN]"));

    let mut board = build_arena_board_view(
        "Komi Recompute",
        ActorKind::ModelProcessAgent,
        &[KomiEntryInput {
            participant_id: "unverified-spoof".into(),
            actor: ActorKind::ModelProcessAgent,
            weight_class: crate::arena_mechanics::WeightClass::Edge4GiB,
            raw_score_bps: 7_500,
            zero_egress_verified: false,
            glicko_rating_pts: None,
            glicko_rd_pts: None,
        }],
        None,
        &[],
        &[],
    )
    .unwrap();
    board.komi_rows[0].komi_handicap_bps = 1_200;
    board.komi_rows[0].adjusted_score_bps = 8_700;
    let b_html = render_arena_board_html(&board).unwrap();
    assert!(b_html.contains("+0.0%"));
    assert!(b_html.contains("0 / 10,000 bps"));
    assert!(b_html.contains("75.0%"));
    assert!(!b_html.contains("+12.0%"));
    assert!(!b_html.contains("87.0%"));
}
