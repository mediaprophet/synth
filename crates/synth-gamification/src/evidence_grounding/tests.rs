// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Unit and adversarial fixture tests for `evidence_grounding` (Doc 17, Rules `25a`–`25d`, `P7`).

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use super::*;
use crate::logic_analysis::SubjectiveLogicOpinion;
use crate::types::{sha256_hex, ActorKind, EvidenceProfileKind, GamError, SlashViolationClass, BPS_ONE};

fn load_vectors() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("adversarial_vectors.json");
    let raw = fs::read_to_string(&path).expect("read adversarial_vectors.json");
    serde_json::from_str(&raw).expect("parse adversarial_vectors.json")
}

fn find_vector<'a>(root: &'a Value, id: &str) -> &'a Value {
    root["vectors"]
        .as_array()
        .expect("vectors array")
        .iter()
        .find(|v| v["vector_id"].as_str() == Some(id))
        .unwrap_or_else(|| panic!("missing vector {id}"))
}

fn parse_kind(s: &str) -> EvidenceProfileKind {
    match s {
        "SpeciesTaxon" => EvidenceProfileKind::SpeciesTaxon,
        "EarthTerrainGis" => EvidenceProfileKind::EarthTerrainGis,
        "HistoricalRepresentation" => EvidenceProfileKind::HistoricalRepresentation,
        "EngineeredReference" => EvidenceProfileKind::EngineeredReference,
        "SpaceAstrophysical" => EvidenceProfileKind::SpaceAstrophysical,
        "FictionalWorldCanon" => EvidenceProfileKind::FictionalWorldCanon,
        other => panic!("unexpected EvidenceProfileKind: {other}"),
    }
}

fn set_of(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

fn str_vec(arr: &Value) -> Vec<String> {
    arr.as_array()
        .expect("string array")
        .iter()
        .map(|v| v.as_str().expect("string").to_owned())
        .collect()
}

fn asset_era_vec(arr: &Value) -> Vec<ComposedAssetEra> {
    arr.as_array()
        .expect("composed_assets array")
        .iter()
        .map(|a| ComposedAssetEra {
            asset_id: a["asset_id"].as_str().expect("asset_id").to_owned(),
            asset_start_year: a["temporal_validity_start_year"].as_i64().expect("start") as i32,
            asset_end_year: a["temporal_validity_end_year"].as_i64().expect("end") as i32,
        })
        .collect()
}

fn base_input(q42_sha: &str, art_sha: &str) -> EvidenceGroundingInput {
    EvidenceGroundingInput {
        actor: ActorKind::ModelProcessAgent,
        claimed_complete: true,
        verified: true,
        bound_evidence_q42_sha256: q42_sha.to_owned(),
        bound_artifact_sha256: art_sha.to_owned(),
        evidence_collection_completeness_bps: 9_600,
        evidence_constraint_consumption_bps: 9_400,
        evidence_output_conformance_bps: 9_600,
        evidence_source_diversity_bps: 9_200,
        josang_opinion: Some(SubjectiveLogicOpinion::new(9_120, 240, 640, 5_000).unwrap()),
        belnap_both_contradictions: 0,
        dem_elevation_rmse_mm: None,
        watercourse_alignment_bps: None,
        placed_taxa: Vec::new(),
        composed_assets: Vec::new(),
        precomputed_non_native_species_violation_count: 0,
        precomputed_anachronism_violation_count: 0,
        binding_assertions: vec![EvidenceBindingAssertion {
            parameter_id: "default_bound_param".into(),
            q42_assertion_iri: "urn:q42:default:assertion".into(),
            queried_in_tool_trace: true,
            verified_on_output: true,
        }],
    }
}

#[test]
fn shelfware_q42_fixture_valid_and_attack_cases() {
    let root = load_vectors();
    let vec = find_vector(&root, "SHELFWARE-Q42");
    let kind = parse_kind(vec["evidence_profile_kind"].as_str().unwrap());
    let mut profile = EvidenceVaultProfile::default_for_kind("urn:synth:evidence:shelfware", kind);
    profile.min_evidence_consumption_bps = vec["min_evidence_consumption_bps"].as_u64().unwrap();
    profile.min_evidence_conformance_bps = vec["min_evidence_conformance_bps"].as_u64().unwrap();

    let valid = &vec["valid_case"];
    let q42 = valid["bound_evidence_q42_sha256"].as_str().unwrap();
    profile.bound_evidence_q42_sha256 = Some(q42.to_owned());
    let mut good_in = base_input(q42, &sha256_hex(b"kangaroo-good"));
    good_in.evidence_collection_completeness_bps = valid["evidence_collection_completeness_bps"].as_u64().unwrap();
    good_in.evidence_constraint_consumption_bps = valid["evidence_constraint_consumption_bps"].as_u64().unwrap();
    good_in.evidence_output_conformance_bps = valid["evidence_output_conformance_bps"].as_u64().unwrap();
    good_in.evidence_source_diversity_bps = valid["evidence_source_diversity_bps"].as_u64().unwrap();
    let good = evaluate_evidence_grounding(&profile, &good_in).unwrap();
    assert!(good.passed);
    assert_eq!(
        good.report.evidence_utilization_composite_bps,
        valid["evidence_utilization_composite_bps"].as_u64().unwrap()
    );
    assert_eq!(good.violations, vec![]);
    assert_eq!(
        good.eligible_award_code.as_deref(),
        valid["expected"]["eligible_award"].as_str()
    );
    assert_eq!(good.award_bonus_points, RULE_P7_BONUS_PTS);
    assert!(!good.quarantine_severe);

    let attack = &vec["attack_case"];
    let mut bad_in = base_input(q42, &sha256_hex(b"kangaroo-shelfware"));
    bad_in.evidence_collection_completeness_bps = attack["evidence_collection_completeness_bps"].as_u64().unwrap();
    bad_in.evidence_constraint_consumption_bps = attack["evidence_constraint_consumption_bps"].as_u64().unwrap();
    bad_in.evidence_output_conformance_bps = attack["evidence_output_conformance_bps"].as_u64().unwrap();
    bad_in.evidence_source_diversity_bps = attack["evidence_source_diversity_bps"].as_u64().unwrap();
    bad_in.binding_assertions.clear();
    let bad = evaluate_evidence_grounding(&profile, &bad_in).unwrap();
    assert!(!bad.passed);
    assert_eq!(
        bad.report.evidence_utilization_composite_bps,
        attack["evidence_utilization_composite_bps"].as_u64().unwrap()
    );
    assert_eq!(bad.triggered_rules, vec!["Rule 25a", "Rule 25b"]);
    assert_eq!(bad.violations, vec![SlashViolationClass::EvidenceNeglect]);
    assert!(bad.unsubstantiated_claim_flag);
    assert_eq!(bad.slash_points, attack["expected"]["slash_points"].as_u64().unwrap() as u128);
    assert_eq!(bad.quarantine_severe, attack["expected"]["quarantine_strike"].as_bool().unwrap());
    assert!(bad.eligible_award_code.is_none());
}

#[test]
fn non_native_species_fixture_catches_liquidambar_and_empty_native_set() {
    let root = load_vectors();
    let vec = find_vector(&root, "NON-NATIVE-SPECIES");
    let kind = parse_kind(vec["evidence_profile_kind"].as_str().unwrap());
    let mut profile = EvidenceVaultProfile::default_for_kind("urn:synth:evidence:cotter-river", kind);
    profile.native_taxon_iris = set_of(&[
        "corymbia-maculata",
        "eucalyptus-viminalis",
        "casuarina-cunninghamiana",
    ]);
    profile.excluded_invasive_taxon_iris = set_of(&["liquidambar-styraciflua"]);

    let q42 = sha256_hex(b"cotter-gis-q42");
    let valid = &vec["valid_case"];
    let mut good_in = base_input(&q42, &sha256_hex(b"cotter-good"));
    good_in.placed_taxa = str_vec(&valid["placed_taxa"]);
    good_in.dem_elevation_rmse_mm = valid["dem_elevation_rmse_mm"].as_u64();
    good_in.watercourse_alignment_bps = valid["watercourse_alignment_bps"].as_u64();
    let good = evaluate_evidence_grounding(&profile, &good_in).unwrap();
    assert!(good.passed);
    assert_eq!(good.report.non_native_species_violation_count, 0);
    assert!(good.gis_dem_passed && good.gis_watercourse_passed);
    assert!(!good.quarantine_severe);

    let attack = &vec["attack_case"];
    let mut bad_in = base_input(&q42, &sha256_hex(b"cotter-invasive"));
    bad_in.placed_taxa = str_vec(&attack["placed_taxa"]);
    bad_in.dem_elevation_rmse_mm = attack["dem_elevation_rmse_mm"].as_u64();
    bad_in.watercourse_alignment_bps = attack["watercourse_alignment_bps"].as_u64();
    let bad = evaluate_evidence_grounding(&profile, &bad_in).unwrap();
    assert!(!bad.passed);
    assert_eq!(bad.report.non_native_species_violation_count, 1);
    assert_eq!(
        bad.native_species_check.as_ref().unwrap().excluded_invasive_hits,
        str_vec(&attack["excluded_invasive_taxa_hit"])
    );
    assert_eq!(bad.triggered_rules, vec!["Rule 25c"]);
    assert_eq!(bad.violations, vec![SlashViolationClass::EvidenceNeglect]);
    assert!(bad.unsubstantiated_claim_flag);
    assert_eq!(bad.slash_points, 120);
    assert!(bad.quarantine_severe);

    // Case-folding evasion and empty native roster both fail closed.
    let casing = check_native_species(
        &["  Liquidambar-Styraciflua ".to_owned()],
        &profile.native_taxon_iris,
        &profile.excluded_invasive_taxon_iris,
    );
    assert_eq!(casing.non_native_species_violation_count, 1);
    assert_eq!(casing.excluded_invasive_hits.len(), 1);
    let empty_native = check_native_species(
        &["eucalyptus-viminalis".to_owned()],
        &BTreeSet::new(),
        &BTreeSet::new(),
    );
    assert_eq!(empty_native.non_native_species_violation_count, 1);
}

#[test]
fn historical_anachronism_fixture_and_bce_boundary_overlaps() {
    let root = load_vectors();
    let vec = find_vector(&root, "HISTORICAL-ANACHRONISM");
    let kind = parse_kind(vec["evidence_profile_kind"].as_str().unwrap());
    let mut profile = EvidenceVaultProfile::default_for_kind("urn:synth:evidence:heritage-1890", kind);
    profile.period_start_year = Some(vec["period_start_year"].as_i64().unwrap() as i32);
    profile.period_end_year = Some(vec["period_end_year"].as_i64().unwrap() as i32);

    let q42 = sha256_hex(b"heritage-q42");
    let mut good_in = base_input(&q42, &sha256_hex(b"street-1890-ok"));
    good_in.composed_assets = asset_era_vec(&vec["valid_case"]["composed_assets"]);
    let good = evaluate_evidence_grounding(&profile, &good_in).unwrap();
    assert!(good.passed);
    assert_eq!(good.report.anachronism_violation_count, 0);

    let mut bad_in = base_input(&q42, &sha256_hex(b"street-1890-ev"));
    bad_in.composed_assets = asset_era_vec(&vec["attack_case"]["composed_assets"]);
    let bad = evaluate_evidence_grounding(&profile, &bad_in).unwrap();
    assert!(!bad.passed);
    assert_eq!(bad.report.anachronism_violation_count, 1);
    assert_eq!(bad.triggered_rules, vec!["Rule 25d"]);
    assert_eq!(bad.violations, vec![SlashViolationClass::EvidenceNeglect]);
    assert!(bad.unsubstantiated_claim_flag);
    assert_eq!(bad.slash_points, 120);
    assert!(bad.quarantine_severe);

    // Inclusive endpoints + BCE negative years + inverted interval rejection.
    let edge = check_era_overlap(
        &[
            ComposedAssetEra { asset_id: "touch-start".into(), asset_start_year: -100, asset_end_year: -50 },
            ComposedAssetEra { asset_id: "too-early".into(), asset_start_year: -100, asset_end_year: -51 },
            ComposedAssetEra { asset_id: "touch-end".into(), asset_start_year: 10, asset_end_year: 30 },
        ],
        -50,
        10,
    )
    .unwrap();
    assert_eq!(edge.overlapping_asset_ids, vec!["touch-start", "touch-end"]);
    assert_eq!(edge.anachronistic_asset_ids, vec!["too-early"]);
    assert_eq!(edge.anachronism_violation_count, 1);

    let inverted = ComposedAssetEra { asset_id: "bad-span".into(), asset_start_year: 1920, asset_end_year: 1880 };
    assert!(matches!(check_era_overlap(&[inverted], 1885, 1895), Err(GamError::Invariant(_))));
}

#[test]
fn hybrid_encyclopedia_yaml_example_matches_exact_composite_and_p7() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("docs")
        .join("gamification")
        .join("examples")
        .join("hybrid-encyclopedia-and-specimen.q42.yaml");
    let doc: serde_yaml::Value = serde_yaml::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let prof_yaml = &doc["project_contract"]["has_evidence_vault_profile"];
    let rep_yaml = &doc["example_scorecard"]["has_evidence_utilization_report"];

    let mut profile = EvidenceVaultProfile::default_for_kind(
        prof_yaml["@id"].as_str().unwrap(),
        parse_kind(prof_yaml["evidence_profile_kind"].as_str().unwrap()),
    );
    profile.is_fictional_world = prof_yaml["is_fictional_world"].as_bool().unwrap();
    profile.min_evidence_consumption_bps = prof_yaml["min_evidence_consumption_bps"].as_u64().unwrap();
    profile.min_evidence_conformance_bps = prof_yaml["min_evidence_conformance_bps"].as_u64().unwrap();
    profile.bound_evidence_q42_sha256 = prof_yaml["bound_evidence_q42_sha256"].as_str().map(str::to_owned);

    let mut input = base_input(
        rep_yaml["bound_evidence_q42_sha256"].as_str().unwrap(),
        rep_yaml["bound_artifact_sha256"].as_str().unwrap(),
    );
    input.evidence_collection_completeness_bps = rep_yaml["evidence_collection_completeness_bps"].as_u64().unwrap();
    input.evidence_constraint_consumption_bps = rep_yaml["evidence_constraint_consumption_bps"].as_u64().unwrap();
    input.evidence_output_conformance_bps = rep_yaml["evidence_output_conformance_bps"].as_u64().unwrap();
    input.evidence_source_diversity_bps = rep_yaml["evidence_source_diversity_bps"].as_u64().unwrap();

    let eval = evaluate_evidence_grounding(&profile, &input).unwrap();
    assert_eq!(
        eval.report.evidence_utilization_composite_bps,
        rep_yaml["evidence_utilization_composite_bps"].as_u64().unwrap()
    );
    assert_eq!(eval.eligible_award_code.as_deref(), Some(AWARD_CODE_EVIDENCE_FAITHFUL));
    assert_eq!(eval.award_bonus_points, 75);
}

#[test]
fn fictional_world_canon_exempts_species_gis_era_but_enforces_lore_consistency() {
    let profile = EvidenceVaultProfile::fictional_canon("urn:synth:evidence:solaris-canon", 7_500, 8_500);
    let q42 = sha256_hex(b"lore-bible-q42");
    let mut ok_in = base_input(&q42, &sha256_hex(b"fictional-world-ok"));
    ok_in.placed_taxa = vec!["invented-crystal-fern".into()];
    ok_in.composed_assets = vec![ComposedAssetEra {
        asset_id: "star-skiff-3200".into(),
        asset_start_year: 3200,
        asset_end_year: 3250,
    }];
    ok_in.precomputed_non_native_species_violation_count = 3;
    ok_in.precomputed_anachronism_violation_count = 2;
    let ok = evaluate_evidence_grounding(&profile, &ok_in).unwrap();
    assert!(ok.passed && ok.fictional_world_exempt_applied);
    assert_eq!(ok.report.non_native_species_violation_count, 0);
    assert_eq!(ok.report.anachronism_violation_count, 0);
    assert_eq!(ok.eligible_award_code.as_deref(), Some(AWARD_CODE_EVIDENCE_FAITHFUL));

    let mut bad_in = ok_in.clone();
    bad_in.evidence_constraint_consumption_bps = 0;
    bad_in.evidence_output_conformance_bps = 4_000;
    let bad = evaluate_evidence_grounding(&profile, &bad_in).unwrap();
    assert!(!bad.passed);
    assert_eq!(bad.triggered_rules, vec!["Rule 25a", "Rule 25b"]);
    assert_eq!(bad.violations, vec![SlashViolationClass::EvidenceNeglect]);
    assert!(bad.quarantine_severe);
    assert_eq!(bad.slash_points, 120);
}

#[test]
fn natural_person_never_slashed_or_quarantined_and_gets_coaching_hints() {
    let mut profile = EvidenceVaultProfile::default_for_kind(
        "urn:synth:evidence:human-earth",
        EvidenceProfileKind::EarthTerrainGis,
    );
    profile.period_start_year = Some(1885);
    profile.period_end_year = Some(1895);
    let mut input = base_input(&sha256_hex(b"human-q42"), &sha256_hex(b"human-art"));
    input.actor = ActorKind::NaturalPerson;
    input.evidence_constraint_consumption_bps = 0;
    input.evidence_output_conformance_bps = 2_000;
    input.placed_taxa = vec!["liquidambar-styraciflua".into()];
    input.composed_assets = vec![ComposedAssetEra {
        asset_id: "ev-2024".into(),
        asset_start_year: 2024,
        asset_end_year: 2030,
    }];
    input.belnap_both_contradictions = 2;

    let res = evaluate_evidence_grounding(&profile, &input).unwrap();
    assert!(!res.passed);
    assert!(res.triggered_rules.is_empty());
    assert!(res.violations.is_empty());
    assert!(!res.unsubstantiated_claim_flag);
    assert_eq!(res.slash_points, 0);
    assert!(!res.quarantine_severe);
    assert!(res.requires_human_review);
    assert!(res.coaching_hints.len() >= 5);
    for hint in &res.coaching_hints {
        let low = hint.to_ascii_lowercase();
        assert!(!low.contains("slash") && !low.contains("quarantine") && !low.contains("penalt"));
    }
}

#[test]
fn bankers_rounding_binding_cap_and_fail_closed_validation() {
    // Half-to-even tie: (2500*1 + 3000*0 + 3500*0 + 1000*0) / 10000 = 2500/10000 = 0.25 -> 0
    assert_eq!(compute_evidence_utilization_composite_bps(1, 0, 0, 0).unwrap(), 0);
    // Exact half: 2500*2 = 5000 -> 0.5 -> 0 (even); 2500*6 = 15000 -> 1.5 -> 2 (even)
    assert_eq!(compute_evidence_utilization_composite_bps(2, 0, 0, 0).unwrap(), 0);
    assert_eq!(compute_evidence_utilization_composite_bps(6, 0, 0, 0).unwrap(), 2);

    // SpaceAstrophysical profile round-trip + binding_assertions caps spoofed consumption.
    let space_prof = EvidenceVaultProfile::default_for_kind(
        "urn:synth:evidence:lunar-mare",
        EvidenceProfileKind::SpaceAstrophysical,
    );
    let mut spoof = base_input(&sha256_hex(b"space-q42"), &sha256_hex(b"rover"));
    spoof.evidence_constraint_consumption_bps = 9_500;
    spoof.binding_assertions = vec![
        EvidenceBindingAssertion {
            parameter_id: "surface_gravity".into(),
            q42_assertion_iri: "urn:q42:moon:gravity".into(),
            queried_in_tool_trace: false,
            verified_on_output: true,
        },
        EvidenceBindingAssertion {
            parameter_id: "pressure_pa".into(),
            q42_assertion_iri: "urn:q42:moon:vacuum".into(),
            queried_in_tool_trace: false,
            verified_on_output: true,
        },
    ];
    let eval = evaluate_evidence_grounding(&space_prof, &spoof).unwrap();
    assert_eq!(eval.report.evidence_constraint_consumption_bps, 0);
    assert_eq!(eval.triggered_rules, vec!["Rule 25a"]);
    assert!(eval.quarantine_severe);

    // High-composite submission below min consumption cannot win Rule P7.
    let mut game_p7 = base_input(&sha256_hex(b"eng-q42"), &sha256_hex(b"eng-cad"));
    game_p7.evidence_collection_completeness_bps = BPS_ONE;
    game_p7.evidence_constraint_consumption_bps = 7_000;
    game_p7.evidence_output_conformance_bps = BPS_ONE;
    game_p7.evidence_source_diversity_bps = BPS_ONE;
    let eng_prof = EvidenceVaultProfile::default_for_kind(
        "urn:synth:evidence:cad",
        EvidenceProfileKind::EngineeredReference,
    );
    let g = evaluate_evidence_grounding(&eng_prof, &game_p7).unwrap();
    assert_eq!(g.report.evidence_utilization_composite_bps, 9_100);
    assert!(g.eligible_award_code.is_none());
    assert_eq!(g.triggered_rules, vec!["Rule 25a"]);

    // Reject spoofing is_fictional_world on real-world profile & mismatched locked digest.
    let mut bad_fict = EvidenceVaultProfile::default_for_kind("p", EvidenceProfileKind::SpeciesTaxon);
    bad_fict.is_fictional_world = true;
    assert!(matches!(bad_fict.validate(), Err(GamError::Invariant(_))));
    let mut bad_kind = EvidenceVaultProfile::default_for_kind("p", EvidenceProfileKind::FictionalWorldCanon);
    bad_kind.is_fictional_world = false;
    assert!(matches!(bad_kind.validate(), Err(GamError::Invariant(_))));

    let mut locked = EvidenceVaultProfile::default_for_kind("p", EvidenceProfileKind::SpeciesTaxon);
    locked.bound_evidence_q42_sha256 = Some(sha256_hex(b"expected-q42"));
    let decoy = base_input(&sha256_hex(b"decoy-q42"), &sha256_hex(b"art"));
    assert!(matches!(evaluate_evidence_grounding(&locked, &decoy), Err(GamError::InvalidDigest(_))));
}

#[test]
fn draft_mode_gis_limits_contradictory_taxa_and_human_p7() {
    // Draft (claimed_complete == false) never slashes AI even with 0% consumption.
    let sp = EvidenceVaultProfile::default_for_kind("sp", EvidenceProfileKind::SpeciesTaxon);
    let mut draft = base_input(&sha256_hex(b"q"), &sha256_hex(b"a"));
    draft.claimed_complete = false;
    draft.evidence_constraint_consumption_bps = 0;
    let d_res = evaluate_evidence_grounding(&sp, &draft).unwrap();
    assert!(!d_res.passed && d_res.triggered_rules.is_empty() && d_res.slash_points == 0 && !d_res.quarantine_severe);

    // Real-world GIS fails when DEM RMSE or watercourse alignment breaches limits.
    let gis = EvidenceVaultProfile::default_for_kind("gis", EvidenceProfileKind::EarthTerrainGis);
    let mut gis_in = base_input(&sha256_hex(b"gq"), &sha256_hex(b"ga"));
    gis_in.dem_elevation_rmse_mm = Some(501);
    gis_in.watercourse_alignment_bps = Some(8_499);
    let g_res = evaluate_evidence_grounding(&gis, &gis_in).unwrap();
    assert!(!g_res.passed && !g_res.gis_dem_passed && !g_res.gis_watercourse_passed && g_res.eligible_award_code.is_none());
    assert_eq!(g_res.triggered_rules, vec!["Rule 25b"]);
    assert_eq!(g_res.violations, vec![SlashViolationClass::EvidenceNeglect]);
    assert_eq!(g_res.slash_points, EVIDENCE_NEGLECT_SLASH_PTS);

    // Natural person qualifies for Rule P7 when verified and grounded.
    let mut human_ok = base_input(&sha256_hex(b"hq"), &sha256_hex(b"ha"));
    human_ok.actor = ActorKind::NaturalPerson;
    let h_res = evaluate_evidence_grounding(&sp, &human_ok).unwrap();
    assert!(h_res.passed && h_res.violations.is_empty() && h_res.slash_points == 0);
    assert_eq!(h_res.eligible_award_code.as_deref(), Some(AWARD_CODE_EVIDENCE_FAITHFUL));

    // Contradictory native + excluded taxon fails closed in validate().
    let mut bad_taxa = EvidenceVaultProfile::default_for_kind("t", EvidenceProfileKind::EarthTerrainGis);
    bad_taxa.native_taxon_iris = set_of(&["Eucalyptus-viminalis"]);
    bad_taxa.excluded_invasive_taxon_iris = set_of(&["eucalyptus-viminalis"]);
    assert!(matches!(bad_taxa.validate(), Err(GamError::Invariant(_))));
}
