// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::tests_variants::{build_shared_riparian_dag, unique_test_dir};
use super::*;
use crate::story::ingest_and_audience::{CausalConceptDagDocument, IngestedClaimRecord};
use qualia_core_db::story_bible::{verify_story_q42_volume, AudiencePresetKind};
use std::fs;

#[test]
fn all_five_presets_and_multilingual_rtl_indigenous_locales_compile_cleanly() {
    let tmp = unique_test_dir("five_presets_locales");
    let dag = build_shared_riparian_dag(true);

    let profiles = vec![
        AudienceProfileSpec::from_preset(AudiencePresetKind::EarlyChildhood, "aus-Indigenous")
            .unwrap(),
        AudienceProfileSpec::from_preset(AudiencePresetKind::CitizenExplainer, "ar").unwrap(),
        AudienceProfileSpec::from_preset(AudiencePresetKind::PractitionerTechnician, "ja")
            .unwrap(),
        AudienceProfileSpec::from_preset(AudiencePresetKind::ExecutiveBrief, "es-ES").unwrap(),
        AudienceProfileSpec::from_preset(AudiencePresetKind::TraumaSafe, "en-AU").unwrap(),
    ];

    let report = compile_multi_audience_variant_tree(&tmp, &dag, &profiles)
        .expect("all 5 canonical presets with RTL/ja/es/aus-Indigenous compile");
    assert_eq!(report.variant_count, 5);

    let indigenous = &report.variants[0];
    assert!(indigenous.profile.locale.indigenous_tk_bc_protocol);
    assert!(indigenous.guardianship_binding.tk_bc_custodial_gate_active);
    assert!(indigenous.sanctuary_local_execution_only);
    let ind_q42 = fs::read(&indigenous.files.variant_concept_dag_q42).unwrap();
    assert!(verify_story_q42_volume(&ind_q42, None).unwrap().sanctuary_flagged);

    let rtl = &report.variants[1];
    assert!(rtl.profile.locale.is_rtl);
    assert_eq!(rtl.profile.locale.script_direction, ScriptDirection::Rtl);
    assert_eq!(
        rtl.accessibility_bundle.sign_language_slot_10d.slot_anchor,
        "BottomLeft"
    );
    assert!(rtl
        .accessibility_bundle
        .captions_ttml_xml
        .contains("tts:direction=\"rtl\""));
    assert!(rtl
        .accessibility_bundle
        .captions_webvtt
        .contains("direction: rtl;"));

    let trauma = &report.variants[4];
    assert!(trauma.guardianship_binding.trauma_safe_visual_abstraction);
    assert!(trauma.guardianship_binding.max_flash_hz <= 1.5);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn fail_closed_gates_reject_strobe_copyleft_and_impossible_shacl_ratios() {
    let tmp = unique_test_dir("fail_closed");
    let mut bad_profile =
        AudienceProfileSpec::from_preset(AudiencePresetKind::CitizenExplainer, "en-AU").unwrap();
    bad_profile.max_flash_hz = 3.2;
    bad_profile.guardianship.max_flash_hz = 3.2;
    let dag = build_shared_riparian_dag(false);
    assert!(
        compile_multi_audience_variant_tree(&tmp, &dag, &[bad_profile]).is_err(),
        "Harding >= 3.0 Hz flash rate must fail closed"
    );

    let mut copyleft_dag = dag.clone();
    copyleft_dag.claims[0].spdx_license = "GPL-3.0-only".to_string();
    let ok_profile =
        AudienceProfileSpec::from_preset(AudiencePresetKind::CitizenExplainer, "en-AU").unwrap();
    assert!(
        compile_multi_audience_variant_tree(&tmp, &copyleft_dag, &[ok_profile.clone()]).is_err(),
        "copyleft license contamination must fail closed"
    );

    // 100% mandatory quantitative DAG cannot satisfy EarlyChildhood max_q_pm = 180 without dropping mandatory nodes
    let quant_only_dag = CausalConceptDagDocument {
        schema: "synth.story-concept-dag/v2".to_string(),
        project_did: "did:q42:story:quant-only".to_string(),
        claims: vec![IngestedClaimRecord {
            id: "Quant_Only_Mandatory".to_string(),
            statement: "Peak voltage drops 48 V under load.".to_string(),
            track: "Empirical".to_string(),
            spdx_license: "CC-BY-NC-ND-4.0".to_string(),
            citation_uri: Some("https://dev.civics.au/evidence/v-01".to_string()),
            mandatory_core_causal: true,
            quantitative_claim: true,
            sanctuary_tainted_local_only: false,
            parent_ids: vec![],
            byte_span: None,
            line_number: Some(1),
            qudt_unit_iri: Some("http://qudt.org/vocab/unit/V".to_string()),
            branch: None,
        }],
        rejected_uncertain_residuals: vec![],
    };
    let ec_profile =
        AudienceProfileSpec::from_preset(AudiencePresetKind::EarlyChildhood, "en-AU").unwrap();
    assert!(
        compile_multi_audience_variant_tree(&tmp, &quant_only_dag, &[ec_profile]).is_err(),
        "100% mandatory quantitative DAG must fail EarlyChildhood SHACL ratio check fail-closed"
    );

    let mut uncited_empirical_dag = dag.clone();
    uncited_empirical_dag.claims[0].citation_uri = None;
    assert!(
        compile_multi_audience_variant_tree(
            &tmp,
            &uncited_empirical_dag,
            &[ok_profile.clone()]
        )
        .is_err(),
        "Empirical claim without primary citation must fail closed"
    );

    let mut cyclic_dag = dag;
    cyclic_dag.claims[0].parent_ids = vec!["Claim_002_ThermalDelta".to_string()];
    assert!(
        compile_multi_audience_variant_tree(&tmp, &cyclic_dag, &[ok_profile]).is_err(),
        "Cyclic Concept DAG must fail closed"
    );

    assert!(
        solve_oklch_wcag_aaa_pair("impossible_midgray", 210.0, 0.02, 0.55, 0.0, 0.0, 140.0, 0.1, true)
            .is_err(),
        "Mid-gray background mathematically incapable of 7.0:1 must fail closed"
    );

    let _ = fs::remove_dir_all(&tmp);
}
