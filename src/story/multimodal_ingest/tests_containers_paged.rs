// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::story_bible::{
    audit_story_bible_zero_heap, compile_concept_dag_to_q42_volume,
    compile_story_bible_to_q42_volume, verify_story_q42_volume, ConceptDagCompilerNode,
    EpistemicTrack, StoryBibleViolation, StoryBibleVolumeSpec, StoryLicenseRegime,
    StoryProjectAuditInput, StoryViolationCode, FLICKS_PER_SECOND, MAX_CONCEPT_DAG_NODES,
};
use qualia_core_db::{q_hash, NQuin};
use serde_json::json;
use std::fs;

use crate::story::ingest_and_audience::to_zero_heap_concepts;
use crate::story::qac_emf_hmc::{
    encode_story_pcm_to_qac_v1, encode_story_stage_holo_10d, encode_story_style_emf_v4,
    pack_story_plenum_hmc, synthesize_jl_cut_calibrated_pcm,
};

use super::container_10d_hmc::extract_claims_from_10d_or_hmc;
use super::paged_ingest::ingest_multimodal_source_paged;
use super::q42_reader::extract_claims_from_q42_or_n3;
use super::types_and_claims::{MultimodalIngestOptions, SourceModality};
use super::wellfair_vault::extract_claims_from_wellfair_vault_json;
use super::{QUDT_UNIT_HERTZ, QUDT_UNIT_KELVIN, QUDT_UNIT_M3_PER_SEC};

#[test]
fn real_q42_and_n3_and_qbdl_hmc_extraction() {
    let project_iri = "urn:qualia:story:project:cotter-test";
    let nodes = vec![
        ConceptDagCompilerNode {
            concept_iri: "urn:qualia:story:concept:Claim_001".to_string(),
            parent_iris: Vec::new(),
            citation_iri: Some("https://dev.civics.au/evidence/01".to_string()),
            qudt_unit_iri: Some(QUDT_UNIT_KELVIN.to_string()),
            branch_graph_iri: None,
            license: StoryLicenseRegime::QualiaAuthorMoralRightsCcByNcNd4,
            track: EpistemicTrack::Empirical,
            mandatory_core_causal: true,
            sanctuary_tainted: false,
        },
        ConceptDagCompilerNode {
            concept_iri: "urn:qualia:story:concept:Claim_002".to_string(),
            parent_iris: vec!["urn:qualia:story:concept:Claim_001".to_string()],
            citation_iri: Some("https://dev.civics.au/evidence/02".to_string()),
            qudt_unit_iri: Some(QUDT_UNIT_M3_PER_SEC.to_string()),
            branch_graph_iri: None,
            license: StoryLicenseRegime::PermissiveCommonsPaydown1,
            track: EpistemicTrack::Empirical,
            mandatory_core_causal: false,
            sanctuary_tainted: false,
        },
    ];
    let (dag_q42, _) =
        compile_concept_dag_to_q42_volume(project_iri, &nodes, false).expect("concept_dag.q42");
    let q42_claims =
        extract_claims_from_q42_or_n3(&dag_q42, "sources/concept_dag.q42").expect("Q42 read");
    assert_eq!(q42_claims.len(), 2);
    assert_eq!(
        q42_claims[0].qudt_unit_iri.as_deref(),
        Some(QUDT_UNIT_KELVIN)
    );
    assert_eq!(
        q42_claims[1].qudt_unit_iri.as_deref(),
        Some(QUDT_UNIT_M3_PER_SEC)
    );

    let n3 = b"@prefix ex: <https://dev.civics.au/vocab#> .\n@prefix qudt: <http://qudt.org/schema/qudt/> .\nex:Gauge01 qudt:unit <http://qudt.org/vocab/unit/M3-PER-SEC> ; ex:flow \"14.2 m3/s\" .\n";
    let n3_claims = extract_claims_from_q42_or_n3(n3, "stream.n3").expect("N3 extracted");
    assert_eq!(n3_claims.len(), 2);
    assert_eq!(
        n3_claims[0].qudt_unit_iri.as_deref(),
        Some(QUDT_UNIT_M3_PER_SEC)
    );

    let stage_10d = encode_story_stage_holo_10d(project_iri).expect("stage 10d");
    let ten_d_claims =
        extract_claims_from_10d_or_hmc(&stage_10d, "story_stage.10d").expect(".10d extracted");
    assert!(ten_d_claims.iter().any(|c| c.statement.contains("PRV1")));
    assert!(ten_d_claims.iter().any(|c| c.statement.contains("MID2")));
    assert!(ten_d_claims
        .iter()
        .any(|c| c.statement.contains("HOLO 0x0306")));

    let style_emf = encode_story_style_emf_v4(5778, 1.77, 0.01).expect("style emf");
    let pcm = synthesize_jl_cut_calibrated_pcm(&[FLICKS_PER_SECOND], 48_000, 0.08);
    let qac = encode_story_pcm_to_qac_v1(&pcm, 2, 48_000, 0, "test").expect("qac");
    let (bible_q42, _) = compile_story_bible_to_q42_volume(&StoryBibleVolumeSpec {
        project_iri: project_iri.to_string(),
        sanctuary_restricted: false,
        concepts: nodes,
        characters: Vec::new(),
        styles: Vec::new(),
        locations: Vec::new(),
        shots: Vec::new(),
    })
    .expect("bible q42");
    let hmc = pack_story_plenum_hmc(
        project_iri,
        &stage_10d,
        &style_emf,
        &qac,
        &bible_q42,
        &dag_q42,
    )
    .expect("QBDL .hmc packed");

    let hmc_claims =
        extract_claims_from_10d_or_hmc(&hmc, "StoryMaster.hmc").expect("HMC extracted");
    assert!(hmc_claims
        .iter()
        .any(|c| c.statement.contains("QBDL SemanticModel")));
    assert!(hmc_claims
        .iter()
        .any(|c| c.statement.contains("geometry/story_stage.10d")));
    assert!(hmc_claims
        .iter()
        .any(|c| c.statement.contains("HOLO 0x0306")));
}

#[test]
fn wellfair_fiduciary_vault_json_forces_sanctuary_taint_and_blocks_burst() {
    let vault_json = serde_json::to_vec(&json!({
        "vault_id": "sanctuary://vault/clinical-biometrics",
        "owner_did": "did:webizen:person:alex-mercer",
        "persona_context": "PersonalSanctuaryPersona",
        "spdx_license": "CC-BY-NC-ND-4.0",
        "records": [
            {
                "id": "urn:wellfair:life_event:001",
                "record_type": "LifeEventReport",
                "title": "Resting heart rate & sleep recovery log",
                "heart_rate": 64.0,
                "unit": "Hz",
                "sensitivity": "Restricted"
            },
            {
                "id": "urn:wellfair:disputed_diagnosis:002",
                "record_type": "DisputedDiagnosisReport",
                "title": "Disputed autonomic classification",
                "epistemic_status": "Disputed",
                "dispute_reason": "Owner disputes third-party attribution"
            }
        ]
    }))
    .unwrap();

    let claims = extract_claims_from_wellfair_vault_json(
        &vault_json,
        "sanctuary://vault/clinical-biometrics.json",
    )
    .expect("WellFair vault extracted");
    assert_eq!(claims.len(), 2);
    assert!(claims.iter().all(|c| c.sanctuary_tainted_local_only));
    assert_eq!(claims[0].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_HERTZ));

    let concepts = to_zero_heap_concepts(&claims);
    let shot = [qualia_core_db::story_bible::ShotAuditRecord {
        shot_did_hash: q_hash("shot_001"),
        character_did_hash: q_hash("char_001"),
        style_did_hash: q_hash("style_001"),
        start_flick: 0,
        duration_flicks: FLICKS_PER_SECOND,
        concept_source_mask_u64: 0b1,
        requests_external_cloud_burst: true,
        line_of_action_180_valid: true,
        direct_sanctuary_taint: false,
        _pad: [0; 5],
    }];
    let mut violations = [StoryBibleViolation {
        code: StoryViolationCode::SentinelArenaBudgetExceeded,
        subject_did_hash: 0,
    }; 8];
    let mut quins = [NQuin::default(); 4];
    let verdict = audit_story_bible_zero_heap(
        &StoryProjectAuditInput {
            project_did_hash: q_hash("did:q42:story:wellfair-test"),
            flick_rate_per_second: FLICKS_PER_SECOND,
            active_arena_bytes: 0,
            concepts: &concepts,
            characters: &[],
            styles: &[],
            audiences: &[],
            shots: &shot,
        },
        &mut violations,
        &mut quins,
    );
    assert!(!verdict.admitted);
    assert_eq!(
        violations[0].code,
        StoryViolationCode::SanctuaryTaintedExternalBurstForbidden
    );
}

#[test]
fn paged_q42_batching_lifts_64_claim_cap_deterministically() {
    let tmp = std::env::temp_dir().join(format!(
        "synth_multimodal_paged_test_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let mut csv = String::from("sample_id,temp_k,flow_m3_s,unit\n");
    for idx in 1..=140 {
        let temp = 285.0 + (idx as f64) * 0.1;
        let flow = 5.0 + (idx as f64) * 0.05;
        let unit = if idx % 2 == 0 { "K" } else { "m3/s" };
        csv.push_str(&format!("Sample_{idx:03},{temp:.2},{flow:.2},{unit}\n"));
    }
    let csv_path = tmp.join("long_series.csv");
    fs::write(&csv_path, csv.as_bytes()).unwrap();

    let proj_dir = tmp.join("project");
    let opts = MultimodalIngestOptions::default();
    let receipt_a = ingest_multimodal_source_paged(&csv_path, &proj_dir, &opts)
        .expect("140-row CSV paged ingest succeeds");
    let receipt_b = ingest_multimodal_source_paged(&csv_path, &proj_dir, &opts)
        .expect("second deterministic paged ingest succeeds");

    assert_eq!(receipt_a, receipt_b);
    assert_eq!(receipt_a.modality, SourceModality::Csv);
    assert_eq!(receipt_a.total_claim_count, 140);
    assert_eq!(
        receipt_a.max_nodes_per_sentinel_batch,
        MAX_CONCEPT_DAG_NODES
    );
    assert_eq!(receipt_a.batch_count, 3);
    assert_eq!(receipt_a.batches[0].claim_count, 64);
    assert_eq!(receipt_a.batches[1].claim_count, 64);
    assert_eq!(receipt_a.batches[2].claim_count, 12);
    assert_eq!(
        receipt_a.source_blake3_hex,
        blake3::hash(csv.as_bytes()).to_hex().to_string()
    );

    for batch in &receipt_a.batches {
        assert!(batch.claim_count <= MAX_CONCEPT_DAG_NODES);
        let q42_bytes = fs::read(&batch.q42_path).expect("paged .q42 on disk");
        let verified = verify_story_q42_volume(
            &q42_bytes,
            Some((batch.q42_lexicon_terms, batch.q42_quin_count)),
        )
        .expect("paged .q42 verified");
        assert!(verified.is_unified_volume);
    }

    let _ = fs::remove_dir_all(&tmp);
}
