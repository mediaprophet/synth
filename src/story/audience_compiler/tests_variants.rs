// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::story::ingest_and_audience::{CausalConceptDagDocument, IngestedClaimRecord};
use qualia_core_db::story_bible::{verify_story_q42_volume, AudiencePresetKind};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) fn unique_test_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "synth_audience_compiler_{tag}_{}_{nanos}",
        std::process::id()
    ))
}

fn parse_hex_rgb(hex: &str) -> [u8; 3] {
    let h = hex.trim_start_matches('#');
    assert_eq!(h.len(), 6, "expected 6-digit hex color, got `{hex}`");
    [
        u8::from_str_radix(&h[0..2], 16).unwrap(),
        u8::from_str_radix(&h[2..4], 16).unwrap(),
        u8::from_str_radix(&h[4..6], 16).unwrap(),
    ]
}

pub(super) fn build_shared_riparian_dag(sanctuary_tainted: bool) -> CausalConceptDagDocument {
    CausalConceptDagDocument {
        schema: "synth.story-concept-dag/v2".to_string(),
        project_did: "did:q42:story:cotter-creek-0x55".to_string(),
        claims: vec![
            IngestedClaimRecord {
                id: "Claim_001_CanopyRoot".to_string(),
                statement: "Riparian eucalypts cool stream water via canopy PAR shading."
                    .to_string(),
                track: "Empirical".to_string(),
                spdx_license: "CC-BY-NC-ND-4.0".to_string(),
                citation_uri: Some("https://dev.civics.au/evidence/riparian-01".to_string()),
                mandatory_core_causal: true,
                quantitative_claim: false,
                sanctuary_tainted_local_only: false,
                parent_ids: vec![],
                byte_span: Some([0, 62]),
                line_number: Some(1),
                qudt_unit_iri: None,
                branch: Some("A".to_string()),
            },
            IngestedClaimRecord {
                id: "Claim_002_ThermalDelta".to_string(),
                statement:
                    "Canopy shade reduces peak summer water temperature by 3.4 K along pools."
                        .to_string(),
                track: "Empirical".to_string(),
                spdx_license: "PC-PAYDOWN-1.0".to_string(),
                citation_uri: Some("https://dev.civics.au/evidence/riparian-02".to_string()),
                mandatory_core_causal: true,
                quantitative_claim: true,
                sanctuary_tainted_local_only: false,
                parent_ids: vec!["Claim_001_CanopyRoot".to_string()],
                byte_span: Some([63, 134]),
                line_number: Some(2),
                qudt_unit_iri: Some("http://qudt.org/vocab/unit/K".to_string()),
                branch: Some("A".to_string()),
            },
            IngestedClaimRecord {
                id: "Claim_003_FlowBudget".to_string(),
                statement: "Cooler baseflow maintains 12.5 m3/s stream discharge into wetland recharge."
                    .to_string(),
                track: "Empirical".to_string(),
                spdx_license: "CC-BY-4.0".to_string(),
                citation_uri: Some("https://dev.civics.au/evidence/riparian-03".to_string()),
                mandatory_core_causal: false,
                quantitative_claim: true,
                sanctuary_tainted_local_only: false,
                parent_ids: vec!["Claim_002_ThermalDelta".to_string()],
                byte_span: Some([135, 206]),
                line_number: Some(3),
                qudt_unit_iri: Some("http://qudt.org/vocab/unit/M3-PER-SEC".to_string()),
                branch: Some("A".to_string()),
            },
            IngestedClaimRecord {
                id: "Claim_004_CatchmentArea".to_string(),
                statement: "Riparian revegetation restores 42 hectares of shaded corridor in the upper catchment region."
                    .to_string(),
                track: "Empirical".to_string(),
                spdx_license: "CC-BY-4.0".to_string(),
                citation_uri: Some("https://dev.civics.au/evidence/riparian-04".to_string()),
                mandatory_core_causal: false,
                quantitative_claim: true,
                sanctuary_tainted_local_only: false,
                parent_ids: vec!["Claim_001_CanopyRoot".to_string()],
                byte_span: Some([207, 298]),
                line_number: Some(4),
                qudt_unit_iri: Some("http://qudt.org/vocab/unit/HA".to_string()),
                branch: Some("B".to_string()),
            },
            IngestedClaimRecord {
                id: "Claim_005_SeasonalTrend".to_string(),
                statement: "Annual summer temperature trend drops 2.1 K across the five-year restoration timeline."
                    .to_string(),
                track: "Empirical".to_string(),
                spdx_license: "PC-PAYDOWN-1.0".to_string(),
                citation_uri: Some("https://dev.civics.au/evidence/riparian-05".to_string()),
                mandatory_core_causal: false,
                quantitative_claim: true,
                sanctuary_tainted_local_only: false,
                parent_ids: vec!["Claim_002_ThermalDelta".to_string()],
                byte_span: Some([299, 392]),
                line_number: Some(5),
                qudt_unit_iri: Some("http://qudt.org/vocab/unit/K".to_string()),
                branch: Some("B".to_string()),
            },
            IngestedClaimRecord {
                id: "Claim_006_BankSedges".to_string(),
                statement: "Rooted sedges stabilize sandy creek banks against storm scour."
                    .to_string(),
                track: "Empirical".to_string(),
                spdx_license: "CC-BY-4.0".to_string(),
                citation_uri: Some("https://dev.civics.au/evidence/riparian-06".to_string()),
                mandatory_core_causal: false,
                quantitative_claim: false,
                sanctuary_tainted_local_only: false,
                parent_ids: vec!["Claim_001_CanopyRoot".to_string()],
                byte_span: None,
                line_number: Some(6),
                qudt_unit_iri: None,
                branch: None,
            },
            IngestedClaimRecord {
                id: "Claim_007_FishRefuge".to_string(),
                statement: "Shaded river pools shelter native fish during warm afternoons."
                    .to_string(),
                track: "Allegorical".to_string(),
                spdx_license: "CC-BY-NC-ND-4.0".to_string(),
                citation_uri: None,
                mandatory_core_causal: false,
                quantitative_claim: false,
                sanctuary_tainted_local_only: false,
                parent_ids: vec!["Claim_001_CanopyRoot".to_string()],
                byte_span: None,
                line_number: Some(7),
                qudt_unit_iri: None,
                branch: None,
            },
            IngestedClaimRecord {
                id: "Claim_008_CustodialStewardship".to_string(),
                statement: "Seasonal Country stewardship watches creek pools before summer heat."
                    .to_string(),
                track: "CulturalTradition".to_string(),
                spdx_license: "CC-BY-NC-ND-4.0".to_string(),
                citation_uri: Some("urn:qualia:tkbc:cotter-season-01".to_string()),
                mandatory_core_causal: false,
                quantitative_claim: false,
                sanctuary_tainted_local_only: sanctuary_tainted,
                parent_ids: vec!["Claim_001_CanopyRoot".to_string()],
                byte_span: None,
                line_number: Some(8),
                qudt_unit_iri: None,
                branch: None,
            },
            IngestedClaimRecord {
                id: "Claim_009_CommunityCare".to_string(),
                statement: "Neighbors plant young gum trees together along dry gravel bends."
                    .to_string(),
                track: "Allegorical".to_string(),
                spdx_license: "CC-BY-4.0".to_string(),
                citation_uri: None,
                mandatory_core_causal: false,
                quantitative_claim: false,
                sanctuary_tainted_local_only: false,
                parent_ids: vec!["Claim_001_CanopyRoot".to_string()],
                byte_span: None,
                line_number: Some(9),
                qudt_unit_iri: None,
                branch: None,
            },
            IngestedClaimRecord {
                id: "Claim_010_SoilMoisture".to_string(),
                statement: "Leaf litter slows evaporation and keeps streamside moss damp."
                    .to_string(),
                track: "Empirical".to_string(),
                spdx_license: "CC-BY-4.0".to_string(),
                citation_uri: Some("https://dev.civics.au/evidence/riparian-07".to_string()),
                mandatory_core_causal: false,
                quantitative_claim: false,
                sanctuary_tainted_local_only: false,
                parent_ids: vec!["Claim_001_CanopyRoot".to_string()],
                byte_span: None,
                line_number: Some(10),
                qudt_unit_iri: None,
                branch: None,
            },
        ],
        rejected_uncertain_residuals: vec![],
    }
}

#[test]
fn compile_multi_audience_variant_tree_produces_three_verified_variants() {
    let tmp = unique_test_dir("three_variants");
    let dag = build_shared_riparian_dag(false);
    let profiles = vec![
        AudienceProfileSpec::from_preset(AudiencePresetKind::EarlyChildhood, "en-AU")
            .expect("EarlyChildhood profile"),
        AudienceProfileSpec::from_preset(AudiencePresetKind::CitizenExplainer, "en-AU")
            .expect("CitizenExplainer profile"),
        AudienceProfileSpec::from_preset(AudiencePresetKind::PractitionerTechnician, "en-AU")
            .expect("PractitionerTechnician profile"),
    ];

    let report = compile_multi_audience_variant_tree(&tmp, &dag, &profiles)
        .expect("multi-audience variant tree compilation succeeds");

    assert_eq!(report.variant_count, 3);
    assert!(report.all_variants_shacl_admitted);
    assert!(report.all_mandatory_causal_nodes_preserved);
    assert!(report.tree_manifest_path.is_file());

    for variant in &report.variants {
        assert!(variant.variant_dir.is_dir());
        assert!(variant.shacl_proportionality_admitted);
        assert!(variant.analogy_mapping.preserves_mandatory_causal_edges);
        assert!(
            variant.analogy_mapping.max_measured_fidelity_loss
                <= variant.analogy_mapping.fidelity_loss_bound
        );
        assert!(variant
            .retained_claim_ids
            .contains(&"Claim_001_CanopyRoot".to_string()));
        assert!(variant
            .retained_claim_ids
            .contains(&"Claim_002_ThermalDelta".to_string()));
        assert!(variant.guardianship_binding.max_flash_hz < 3.0);
        assert_eq!(variant.guardianship_binding.duty_of_care_shader, "OUT-05");

        // Verify binary .q42 volume on disk
        let q42_bytes = fs::read(&variant.files.variant_concept_dag_q42).unwrap();
        let q42_receipt =
            verify_story_q42_volume(&q42_bytes, None).expect("valid variant .q42");
        assert!(q42_receipt.is_unified_volume);
        assert_eq!(q42_receipt.quin_count, variant.variant_q42_quins);

        // Verify W3C TTML 2 XML
        let ttml = fs::read_to_string(&variant.files.captions_ttml).unwrap();
        assert!(ttml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
        assert!(ttml.contains("xmlns=\"http://www.w3.org/ns/ttml\""));
        assert!(ttml.contains("xml:lang=\"en-AU\""));
        assert!(ttml.contains("<styling>"));
        assert!(ttml.contains("<layout>"));
        assert!(ttml.contains("<p xml:id=\"cue_001\""));
        assert!(ttml.contains("</tt>"));

        // Verify WebVTT cues
        let vtt = fs::read_to_string(&variant.files.captions_vtt).unwrap();
        assert!(vtt.starts_with("WEBVTT"));
        assert!(vtt.contains("Language: en-AU"));
        assert!(vtt.contains("STYLE"));
        assert!(vtt.contains(" --> "));

        // Verify Ducked Audio Description & SignLanguageAvatarSlot10d
        assert!(
            variant
                .accessibility_bundle
                .audio_description
                .all_gaps_non_overlapping
        );
        assert!(
            !variant
                .accessibility_bundle
                .audio_description
                .cues
                .is_empty()
        );
        assert!(variant.files.audio_description_json.is_file());
        assert!(variant.files.sign_language_slot10d_json.is_file());
        assert!(
            variant
                .accessibility_bundle
                .sign_language_slot_10d
                .mrp1_facs_52_enabled
        );
        assert_eq!(
            variant
                .accessibility_bundle
                .sign_language_slot_10d
                .sign_language_bcp47,
            "asf-AU"
        );

        // Verify Oklch WCAG-AAA (>= 7.0:1) independently from serialized hex values
        let cap_pair = &variant.accessibility_bundle.caption_contrast_pair;
        let cap_cr = wcag_contrast_ratio_srgb_u8(
            parse_hex_rgb(&cap_pair.foreground_srgb_hex),
            parse_hex_rgb(&cap_pair.background_srgb_hex),
        );
        assert!(cap_cr >= 7.0, "caption contrast {cap_cr} < 7.0");

        assert!(variant.visual_encoding_plan.all_contrast_pairs_wcag_aaa);
        assert!(!variant.visual_encoding_plan.directives.is_empty());
        for dir in &variant.visual_encoding_plan.directives {
            let fg_cr = wcag_contrast_ratio_srgb_u8(
                parse_hex_rgb(&dir.oklch_contrast_pair.foreground_srgb_hex),
                parse_hex_rgb(&dir.oklch_contrast_pair.background_srgb_hex),
            );
            let ac_cr = wcag_contrast_ratio_srgb_u8(
                parse_hex_rgb(&dir.oklch_contrast_pair.accent_srgb_hex),
                parse_hex_rgb(&dir.oklch_contrast_pair.background_srgb_hex),
            );
            assert!(fg_cr >= 7.0, "directive fg contrast {fg_cr} < 7.0");
            assert!(ac_cr >= 7.0, "directive accent contrast {ac_cr} < 7.0");
        }

        // Enforce prohibited vocabulary absence across artifacts
        let forbidden = concat!("sov", "ereign");
        assert!(!ttml.to_ascii_lowercase().contains(forbidden));
        assert!(!vtt.to_ascii_lowercase().contains(forbidden));
    }

    // Verify distinct rhetorical adaptation and VEC-* coverage across tiers
    let ec = &report.variants[0];
    let ce = &report.variants[1];
    let pt = &report.variants[2];
    assert_eq!(ec.variant_dir_name, "early_childhood");
    assert_eq!(ce.variant_dir_name, "citizen_explainer");
    assert_eq!(pt.variant_dir_name, "practitioner_technician");
    assert!(ec.shacl_quant_permille <= 180);
    assert!((100..=480).contains(&ce.shacl_quant_permille));
    assert!((450..=950).contains(&pt.shacl_quant_permille));

    assert_ne!(
        ec.analogy_mapping.entries[0].adapted_statement,
        pt.analogy_mapping.entries[0].adapted_statement
    );
    assert!(ec.analogy_mapping.entries[0]
        .adapted_statement
        .contains("riverside gum trees"));
    assert!(pt.analogy_mapping.entries[1]
        .adapted_statement
        .contains("QUDT: http://qudt.org/vocab/unit/K"));

    // Citizen & Practitioner include all 4 VEC-* chart directives
    for expected_vec in [
        VEC_SHADER_BAR_COMPARISON,
        VEC_SHADER_SANKEY_FLOW,
        VEC_SHADER_CHOROPLETH_MAP,
        VEC_SHADER_SPARKLINE_TIMELINE,
    ] {
        assert!(
            pt.visual_encoding_plan
                .active_vec_shaders
                .contains(&expected_vec.to_string()),
            "missing {expected_vec} in PractitionerTechnician VEC plan"
        );
        assert!(
            ce.visual_encoding_plan
                .active_vec_shaders
                .contains(&expected_vec.to_string()),
            "missing {expected_vec} in CitizenExplainer VEC plan"
        );
    }

    let _ = fs::remove_dir_all(&tmp);
}
