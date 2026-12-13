use serde_json::json;

use super::*;

#[test]
fn cli_and_mcp_expose_exact_eight_story_tools_and_execute_full_pipeline() {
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

    // 2. synth_story_ingest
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
                    "parent_ids": ["Node_Alpha"]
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

    // 4. synth_story_bible (verify fail-closed rejection when ML-DSA-87 is false, then admit dual QECP)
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
    assert!(bad_bible.is_err(), "single-algo consent without ML-DSA-87 must fail closed");

    dispatch_story_mcp(
        "synth_story_bible",
        &json!({
            "project_dir": dir_str,
            "characters": [{
                "id": "Actor_001",
                "name": "Narrator",
                "depicts_living_natural_person": true,
                "qecp_ed25519_verified": true,
                "qecp_ml_dsa_87_verified": true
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
    .expect("dual QECP + .emf style bible succeeds");

    // 5. synth_story_script: verify non-clobbering Fountain <-> .vibe incremental AST sync!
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

    // Edit scene_02 dialogue in Fountain and verify scene_01 custom 85mm dolly blocking was preserved!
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
    assert!(
        synced_vibe_text.contains("focal_mm: 85.0, custom_dolly: true"),
        "incremental Fountain sync must preserve custom .vibe camera blocking in untouched scene_01"
    );

    // 6. synth_story_previs + dirty-shot cache check
    let prev1 = dispatch_story_mcp("synth_story_previs", &json!({ "project_dir": dir_str }))
        .expect("matched")
        .expect("previs 1 succeeds");
    assert_eq!(prev1["rebuilt_dirty_shots"], 2);
    let prev2 = dispatch_story_mcp("synth_story_previs", &json!({ "project_dir": dir_str }))
        .expect("matched")
        .expect("previs 2 succeeds");
    assert_eq!(prev2["cached_unchanged_shots"], 2);

    // 7. synth_story_burst: dry-run quote, budget ceiling enforcement, and SanctuaryScrubberGate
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
    assert!(over_budget.is_err(), "budget ceiling must fail closed");

    dispatch_story_mcp(
        "synth_story_burst",
        &json!({
            "project_dir": dir_str,
            "provider": "colab_wave_v3_profile_a1",
            "max_budget_aud": 10.0
        }),
    )
    .expect("matched")
    .expect("within-budget burst succeeds");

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
    assert!(blocked_taint.is_err(), "SanctuaryScrubberGate must block external burst on TaintedLocalOnly shots");

    // 8. synth_story_assemble: gate_story_v3 pass + 6 delivery embodiments + C2PA 2.1 / PC-PAYDOWN-1.0 receipt
    let asm = dispatch_story_mcp(
        "synth_story_assemble",
        &json!({
            "project_dir": dir_str,
            "measured_cross_shot_delta_e00": 0.54,
            "measured_max_flash_hz": 1.8,
            "integrated_lufs": -23.1,
            "true_peak_dbtp": -1.3
        }),
    )
    .expect("matched")
    .expect("assemble succeeds");
    assert_eq!(asm["gate_story_v3"], "passed");
    assert_eq!(asm["embodiment_count"], 6);

    let _ = std::fs::remove_dir_all(&tmp);
}
