use etalon_render::studio_story::studio_previs::OPENEXR_MAGIC;
use qualia_core_db::bundle::{BundleReader, BUNDLE_MAGIC};
use qualia_core_db::story_bible::{verify_story_q42_volume, SIGNED_VOICE_CONSENT_WIRE_LEN};
use serde_json::json;

use super::*;

#[test]
fn cli_and_mcp_expose_exact_eight_story_tools_and_execute_full_binary_pipeline() {
    let tools = story_mcp_tools();
    assert_eq!(tools.len(), 8);

    let tmp = std::env::temp_dir().join(format!("synth_story_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let dir_str = tmp.to_string_lossy().to_string();

    // 1. synth_story_init
    let init_res = dispatch_story_mcp(
        "synth_story_init",
        &json!({
            "project_dir": dir_str,
            "slug": "creek-restoration-0x55",
            "title": "Creek Restoration Civics Story",
            "fps": 24,
            "license_spdx": "CC-BY-NC-ND-4.0"
        }),
    )
    .expect("matched")
    .expect("init succeeds");
    assert_eq!(init_res["flick_rate_per_second"], 705_600_000u64);

    // 2A. Verify --source document ingestion with uncertain residual isolation & binary concept_dag.q42
    let doc_text = "# Cotter Creek Notes\n- Riparian eucalypts cool stream water via canopy PAR shading https://dev.civics.au/evidence/riparian-01\n- [Branch:B] Counterfactual clearing raises summer stream peak by 3.4 K https://dev.civics.au/evidence/riparian-02\n- [UNCERTAIN] Could unmeasured groundwater seepage alter autumn baseline?\n";
    let doc_ingest = dispatch_story_mcp(
        "synth_story_ingest",
        &json!({
            "project_dir": dir_str,
            "source_text": doc_text,
            "episteme": "Empirical"
        }),
    )
    .expect("matched")
    .expect("document source ingest succeeds");
    assert_eq!(doc_ingest["ingested_claim_count"], 2);
    assert_eq!(doc_ingest["rejected_uncertain_residuals"], 1);
    let dag_q42_bytes =
        std::fs::read(tmp.join("sources/concept_dag.q42")).expect("binary concept_dag.q42");
    let dag_receipt =
        verify_story_q42_volume(&dag_q42_bytes, None).expect("valid unified concept_dag.q42");
    assert!(dag_receipt.quin_count >= 8);

    // 2B. Structured claims ingest
    let ingest_res = dispatch_story_mcp(
        "synth_story_ingest",
        &json!({
            "project_dir": dir_str,
            "claims": [
                {
                    "id": "Node_Alpha",
                    "statement": "Riparian eucalypts cool stream water via canopy PAR shading.",
                    "track": "Empirical",
                    "spdx_license": "CC-BY-NC-ND-4.0",
                    "citation_uri": "https://dev.civics.au/evidence/riparian-01",
                    "mandatory_core_causal": true,
                    "quantitative_claim": false,
                    "sanctuary_tainted_local_only": false,
                    "parent_ids": []
                },
                {
                    "id": "Node_Beta_Quant",
                    "statement": "Canopy shade reduces peak summer water temperature by 3.4 K.",
                    "track": "Empirical",
                    "spdx_license": "PC-PAYDOWN-1.0",
                    "citation_uri": "https://dev.civics.au/evidence/riparian-02",
                    "mandatory_core_causal": true,
                    "quantitative_claim": true,
                    "sanctuary_tainted_local_only": false,
                    "parent_ids": ["Node_Alpha"],
                    "qudt_unit_iri": "http://qudt.org/vocab/unit/K",
                    "branch": "A"
                },
                {
                    "id": "Node_Gamma_Narrative",
                    "statement": "Local volunteers plant sedges along the bank.",
                    "track": "Allegorical",
                    "spdx_license": "CC-BY-4.0",
                    "citation_uri": null,
                    "mandatory_core_causal": false,
                    "quantitative_claim": false,
                    "sanctuary_tainted_local_only": false,
                    "parent_ids": ["Node_Alpha"]
                }
            ]
        }),
    )
    .expect("matched")
    .expect("ingest succeeds");
    assert_eq!(ingest_res["ingested_claim_count"], 3);

    // 3. synth_story_adapt_audience
    let aud_res = dispatch_story_mcp(
        "synth_story_adapt_audience",
        &json!({
            "project_dir": dir_str,
            "preset": "Citizen_Explainer",
            "pacing_wpm": 140,
            "max_flash_hz": 2.2
        }),
    )
    .expect("matched")
    .expect("audience adaptation succeeds");
    assert_eq!(aud_res["profile"]["duty_of_care_shader"], "OUT-05");

    // 4. synth_story_bible: fail-closed single-algo rejection, then real cryptographic QECP-87 consent vault + binary story_bible.q42
    let bad_bible = dispatch_story_mcp(
        "synth_story_bible",
        &json!({
            "project_dir": dir_str,
            "characters": [{
                "id": "Actor_001",
                "name": "Narrator",
                "depicts_living_natural_person": true,
                "qecp_ed25519_verified": true,
                "qecp_ml_dsa_87_verified": false
            }]
        }),
    )
    .expect("matched");
    assert!(
        bad_bible.is_err(),
        "single-algo consent without ML-DSA-87 must fail closed"
    );

    let spoofed_bible = dispatch_story_mcp(
        "synth_story_bible",
        &json!({
            "project_dir": dir_str,
            "characters": [{
                "id": "Actor_001",
                "name": "Narrator",
                "depicts_living_natural_person": true,
                "qecp_ed25519_verified": true,
                "qecp_ml_dsa_87_verified": true
            }]
        }),
    )
    .expect("matched");
    assert!(
        spoofed_bible.is_err(),
        "caller-supplied verified booleans without cryptographic QECP-87 consent bundle must fail closed"
    );

    let bible_res = dispatch_story_mcp(
        "synth_story_bible",
        &json!({
            "project_dir": dir_str,
            "characters": [{
                "id": "Actor_001",
                "name": "Narrator",
                "depicts_living_natural_person": true,
                "qecp_consent_seed_hex": "4242424242424242424242424242424242424242424242424242424242424242"
            }],
            "styles_emf": [{
                "id": "Style_Riparian_D65",
                "emf_surface_profile_uri": "qualia://emf/riparian-canopy.emf",
                "key_illuminant_kelvin": 5778,
                "uses_legacy_hex_color_truth": false
            }]
        }),
    )
    .expect("matched")
    .expect("cryptographic QECP-87 + .emf style bible succeeds");
    assert_eq!(bible_res["cryptographic_qecp87_consents_verified"], 1);
    let qecp_wire =
        std::fs::read(tmp.join("bible/consent/Actor_001.qecp")).expect("7385B QECP wire");
    assert_eq!(qecp_wire.len(), SIGNED_VOICE_CONSENT_WIRE_LEN);
    let bible_q42 =
        std::fs::read(tmp.join("bible/story_bible.q42")).expect("binary story_bible.q42");
    assert!(
        verify_story_q42_volume(&bible_q42, None)
            .unwrap()
            .is_unified_volume
    );

    // 5. synth_story_script: bidirectional Fountain <-> .vibe <-> .fdx round-trip without clobbering camera blocking!
    let custom_vibe = "// @synth-blocking-begin:scene_01\ncamera.rig({ focal_mm: 85.0, custom_dolly: true });\n// @synth-blocking-end\n";
    let fountain_v1 = "EXT. CREEK BANK - DAY\n\nNARRATOR\nShade keeps the water cool.\n\nEXT. CANOPY RIDGE - DUSK\n\nNARRATOR\nVolunteers restore the bank.\n";
    dispatch_story_mcp(
        "synth_story_script",
        &json!({
            "project_dir": dir_str,
            "fountain_source": fountain_v1,
            "existing_vibe_source": custom_vibe
        }),
    )
    .expect("matched")
    .expect("script sync succeeds");

    let fountain_v2 = "EXT. CREEK BANK - DAY\n\nNARRATOR\nShade keeps the water cool.\n\nEXT. CANOPY RIDGE - DUSK\n\nNARRATOR\nVolunteers restore the bank together at sunset.\n";
    dispatch_story_mcp(
        "synth_story_script",
        &json!({
            "project_dir": dir_str,
            "fountain_source": fountain_v2
        }),
    )
    .expect("matched")
    .expect("second script sync succeeds");
    let synced_vibe_text = std::fs::read_to_string(tmp.join("scripts/screenplay.vibe")).unwrap();
    assert!(synced_vibe_text.contains("focal_mm: 85.0, custom_dolly: true"));

    // Reverse sync: edit dialogue inside .vibe and round-trip back to Fountain & Final Draft .fdx!
    let edited_vibe = synced_vibe_text.replace(
        "Volunteers restore the bank together at sunset.",
        "Communities replant native sedges at golden hour.",
    );
    dispatch_story_mcp(
        "synth_story_script",
        &json!({
            "project_dir": dir_str,
            "direction": "vibe_to_fountain",
            "vibe_source": edited_vibe
        }),
    )
    .expect("matched")
    .expect("reverse .vibe -> Fountain/.fdx sync succeeds");
    let roundtripped_fountain =
        std::fs::read_to_string(tmp.join("scripts/screenplay.fountain")).unwrap();
    let roundtripped_fdx = std::fs::read_to_string(tmp.join("scripts/screenplay.fdx")).unwrap();
    assert!(roundtripped_fountain.contains("Communities replant native sedges at golden hour."));
    assert!(roundtripped_fdx.contains("<FinalDraft DocumentType=\"Script\""));
    assert!(roundtripped_fdx.contains("Communities replant native sedges at golden hour."));

    // 6. synth_story_previs: binary OpenEXR 2.0 6-AOV guides + scratch .qac v1 + BLAKE3 dirty-shot cache
    let prev1 = dispatch_story_mcp("synth_story_previs", &json!({ "project_dir": dir_str }))
        .expect("matched")
        .expect("previs 1 succeeds");
    assert_eq!(prev1["rebuilt_dirty_shots"], 2);
    let guide_exr =
        std::fs::read(tmp.join("previs/guides/shot_001_aov6.exr")).expect("binary guide .exr");
    assert_eq!(&guide_exr[0..4], &OPENEXR_MAGIC);
    let scratch_qac =
        std::fs::read(tmp.join("previs/scratch_dialogue.qac")).expect("binary scratch .qac");
    assert_eq!(&scratch_qac[0..8], b"qac\0\0\0\0\0");

    let prev2 = dispatch_story_mcp("synth_story_previs", &json!({ "project_dir": dir_str }))
        .expect("matched")
        .expect("previs 2 succeeds");
    assert_eq!(prev2["cached_unchanged_shots"], 2);

    // 7. synth_story_burst: dry-run quote, budget ceiling, binary OpenEXR quarantine promotion, and SanctuaryScrubberGate
    let quote = dispatch_story_mcp(
        "synth_story_burst",
        &json!({
            "project_dir": dir_str,
            "provider": "colab_wave_v3_profile_a1",
            "dry_run": true
        }),
    )
    .expect("matched")
    .expect("dry-run quote succeeds");
    assert_eq!(quote["status"], "dry_run_quote");

    let over_budget = dispatch_story_mcp(
        "synth_story_burst",
        &json!({
            "project_dir": dir_str,
            "provider": "colab_wave_v3_profile_a2",
            "max_budget_aud": 0.001
        }),
    )
    .expect("matched");
    assert!(over_budget.is_err());

    // Verify binary OpenEXR quarantine gate rejects 6.5 Hz strobe frames fail-closed!
    let strobe_burst = dispatch_story_mcp(
        "synth_story_burst",
        &json!({
            "project_dir": dir_str,
            "provider": "colab_wave_v3_profile_a1",
            "simulated_inbound_flash_hz": 6.5
        }),
    )
    .expect("matched");
    assert!(
        strobe_burst.is_err(),
        "6.5 Hz inbound burst must be rejected in quarantine"
    );

    let ok_burst = dispatch_story_mcp(
        "synth_story_burst",
        &json!({
            "project_dir": dir_str,
            "provider": "colab_wave_v3_profile_a1",
            "max_budget_aud": 10.0
        }),
    )
    .expect("matched")
    .expect("within-budget clean burst succeeds");
    assert_eq!(ok_burst["promoted_shots"], 2);
    let promoted_exr =
        std::fs::read(tmp.join("renders/shot_001/frame_000.exr")).expect("promoted .exr");
    assert_eq!(&promoted_exr[0..4], &OPENEXR_MAGIC);

    // Verify SanctuaryScrubberGate blocks external burst when scene_01 is marked TaintedLocalOnly
    dispatch_story_mcp(
        "synth_story_previs",
        &json!({
            "project_dir": dir_str,
            "sanctuary_tainted_scenes": ["scene_01"]
        }),
    )
    .expect("matched")
    .expect("tainted previs succeeds");
    let blocked_taint = dispatch_story_mcp(
        "synth_story_burst",
        &json!({
            "project_dir": dir_str,
            "provider": "colab_wave_v3_profile_a1"
        }),
    )
    .expect("matched");
    assert!(blocked_taint.is_err());

    // 8. synth_story_assemble: real Oklab continuity + J/L-cut QAC + gate_story_v3 + 6 binary delivery masters + QECP-87 C2PA receipt!
    let asm = dispatch_story_mcp("synth_story_assemble", &json!({ "project_dir": dir_str }))
        .expect("matched")
        .expect("assemble succeeds on real pixel/audio buffers");
    assert_eq!(asm["gate_story_v3"], "passed");
    assert_eq!(asm["embodiment_count"], 6);
    assert!(asm["oklab_continuity_delta_e00"].as_f64().unwrap() < 1.2);

    // Verify all 6 real binary embodiments on disk!
    let master_exr =
        std::fs::read(tmp.join("exports/creek-restoration-0x55_master_hdr16f.exr")).unwrap();
    assert_eq!(&master_exr[0..4], &OPENEXR_MAGIC);

    let init_mp4 = std::fs::read(tmp.join("exports/cmaf/init.mp4")).unwrap();
    assert_eq!(&init_mp4[4..8], b"ftyp");

    let vert_exr =
        std::fs::read(tmp.join("exports/creek-restoration-0x55_vertical_9x16.exr")).unwrap();
    assert_eq!(&vert_exr[0..4], &OPENEXR_MAGIC);

    let hmc_bytes = std::fs::read(tmp.join("exports/creek-restoration-0x55_plenum.hmc")).unwrap();
    assert_eq!(&hmc_bytes[0..4], &BUNDLE_MAGIC);
    let hmc_reader = BundleReader::parse(&hmc_bytes).expect("parse QBDL StoryMaster.hmc");
    assert!(hmc_reader.entry("geometry/story_stage.10d").is_some());
    assert!(hmc_reader.entry("fields/story_style.emf").is_some());
    assert!(hmc_reader.entry("audio/story_master.qac").is_some());
    assert!(hmc_reader.entry("ontology/story_bible.q42").is_some());

    let epub_bytes =
        std::fs::read(tmp.join("exports/creek-restoration-0x55_storybook.epub")).unwrap();
    assert_eq!(&epub_bytes[0..4], &[0x50, 0x4B, 0x03, 0x04]);
    assert!(std::str::from_utf8(&epub_bytes[30..58])
        .unwrap()
        .starts_with("mimetypeapplication/epub+zip"));
    assert!(
        epub_bytes
            .windows(b"OEBPS/audio/master.qac".len())
            .any(|w| w == b"OEBPS/audio/master.qac"),
        "EPUB 3.3 ZIP must pack OEBPS/audio/master.qac referenced by chapter1.smil"
    );

    let pdf_bytes =
        std::fs::read(tmp.join("exports/creek-restoration-0x55_graphic_novel_pdfx4.pdf")).unwrap();
    assert!(pdf_bytes.starts_with(b"%PDF-1.6"));
    assert!(pdf_bytes.ends_with(b"%%EOF\n"));

    let master_qac = std::fs::read(tmp.join("exports/creek-restoration-0x55_master.qac")).unwrap();
    assert_eq!(&master_qac[0..8], b"qac\0\0\0\0\0");

    let qecp_receipt =
        std::fs::read(tmp.join("exports/c2pa_permissive_commons_receipt.qecp")).unwrap();
    assert_eq!(&qecp_receipt[0..5], b"QECP\x01");

    let _ = std::fs::remove_dir_all(&tmp);
}
