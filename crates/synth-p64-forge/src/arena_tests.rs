// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use super::*;
use crate::arena_codec::check_vibescript_botanical_karyotype;
use crate::forge::{
    emit_compile_job, evaluate_rollout_deterministic, parse_emf_samples_from_text, parse_unit_bps,
    retarget_bundle, run_forge, CompilePath, ForgeJobConfig, HostArchTag, RolloutScoreRequest,
    DEFAULT_VALID_VIBESCRIPT_SAMPLE,
};
use qualia_p64_runtime::{HostFamilyArch, P64_MANIFEST_HEADER_BYTES};
use qualia_vault::{VaultBranch, VaultMasterSeed, ML_DSA_65_PK_LEN};

const CLEAN_CANDIDATE_VIBESCRIPT: &str = "\
@prefix dcterms: <http://purl.org/dc/terms/> .
@prefix prov: <http://www.w3.org/ns/prov#> .
@prefix env: <https://ns.webcivics.net/qualia/environment#> .
@prefix flora: <https://ns.webcivics.net/biosphere/flora#> .
@prefix bio: <https://ns.webcivics.net/biosphere/biology#> .
@prefix lic: <https://ns.webcivics.net/license#> .

aura AlpineRidgeClearing {
    dcterms:title \"Alpine Ridge Clearing\"@en-AU ;
    prov:wasAttributedTo \"qualia://steward/alpine-guild\" ;
    env:maturityLevel env:DraftScaffold ;
    lic:usageFramework \"https://github.com/mediaprophet/license\" ;
    env:languageTag \"Ngunnawal\"@en-AU ;
    bio:karyotype \"2n=22\" ;
    flora:traits [
        flora:leaf flora:PendulousFalcateLanceolate ;
        flora:optics flora:DoubleSidedAlphaCutoutTranslucency ;
        flora:bark flora:SmoothRibboningMottled ;
        flora:finish flora:GlaucousFinish ;
    ] ;
}
aura HumanObserver {
    env:taxon \"Homo sapiens\" ;
    env:bioClass \"46,XX\" ;
}
";

fn test_keys() -> (ExpandedSigningKey<MlDsa65>, MlDsaVerifyingKey<MlDsa65>) {
    VaultMasterSeed::from_bytes([0x42u8; 32])
        .derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 7, b"arena-test")
}

fn test_node_pair() -> (
    ExpandedSigningKey<MlDsa65>, MlDsaVerifyingKey<MlDsa65>,
    ExpandedSigningKey<MlDsa65>, MlDsaVerifyingKey<MlDsa65>,
) {
    let master = VaultMasterSeed::from_bytes([0x42u8; 32]);
    let (sk_a, vk_a) = master.derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 1, b"arena-test/node-a");
    let (sk_b, vk_b) = master.derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 2, b"arena-test/node-b");
    (sk_a, vk_a, sk_b, vk_b)
}

fn test_energy_pin(seed_byte: u8) -> [u8; 32] {
    let (_, auth_vk) = VaultMasterSeed::from_bytes([seed_byte; 32])
        .derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 9, b"arena-energy-auth");
    issuer_pk_digest_of(&auth_vk)
}

fn sign_energy_att(job: &ForgeCompileJob, seed_byte: u8) -> SerializedEnergyAttestation {
    let (auth_sk, auth_vk) = VaultMasterSeed::from_bytes([seed_byte; 32])
        .derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 9, b"arena-energy-auth");
    let micro_id = [0xA1u8; 32];
    let att = SignedReforgeEnergyAttestation::sign(
        job.cartridge_sha256, effective_backbone_sha256(job), micro_id, job.forge_energy_mwh, &auth_sk,
    ).unwrap();
    SerializedEnergyAttestation {
        energy_microledger_id_hex: encode_hex_lower(&micro_id),
        reforge_energy_units: job.forge_energy_mwh,
        authority_pk_hex: encode_hex_lower(&encode_mldsa65_vk(&auth_vk)),
        pinned_authority_pk_digest_hex: encode_hex_lower(&att.authority_pk_digest),
        mldsa_sig_hex: encode_hex_lower(&att.mldsa_sig),
    }
}

fn clean_scene_ir_json() -> String {
    r#"{"schema_version":"qualia.scene_ir/v1","scene_id":"alpine_01","source_kind":"ThreeJsPlaywright","maturity":"DraftScaffold","author_id":"did:qualia:person:tim","source_uri":"qualia://scaffolds/a1.json","license_uri":"https://github.com/mediaprophet/license","coordinate_system":"y_up_etalon","behavioural_model_uri":"q42://cartridges/ethology/macropus_giganteus_v1.hmc#p64","lod_policy":"env:MatryoshkaProgressiveLoD","requested_eucalyptus_cohort":true,"requested_biological_classes":["46,XX"],"nodes":[{"id":"euca_1","position":[0.0,1.0,0.0],"scale":[1.0,1.0,1.0],"aabb_min":[-1.0,0.0,-1.0],"aabb_max":[1.0,2.0,1.0],"emf_tensor":[0.2,0.7,0.9,0.03,1480.0,0.16,4.1,294.0],"asset_uri":"qualia://assets/euca.m64","ontology_uri":"http://purl.obolibrary.org/obo/NCBITaxon_87675","biological_class":"2n=22","taxon_or_species":"Eucalyptus regnans","morphology_traits":["PendulousFalcateLanceolate","DoubleSidedAlphaCutoutTranslucency","SmoothRibboningMottled","GlaucousFinish"],"rdf_types":["biosphere:AngiospermTree"]},{"id":"observer_human_1","position":[2.3,0.85,0.0],"scale":[1.0,1.0,1.0],"aabb_min":[2.0,0.0,-0.5],"aabb_max":[2.6,1.7,0.5],"emf_tensor":[0.35,0.60,0.98,0.02,3470.0,0.37,4.5,310.15],"asset_uri":"qualia://assets/human_observer.m64","ontology_uri":"http://purl.obolibrary.org/obo/NCBITaxon_9606","biological_class":"46,XX","taxon_or_species":"Homo sapiens","morphology_traits":[],"rdf_types":["anatomy:HumanSubject"]}],"cohorts":[],"lights":[],"pulse_rules":[]}"#.to_owned()
}

fn base_arena_input() -> ArenaInput {
    let bundle = ForgeDomainBundle::from_raw_artifacts(
        "qualia://domains/alpine-ridge", b"facts", b"rules", b"episodes", 24, 6, 8,
    ).unwrap();
    let q4_sha = sha256_bytes(b"host/qwen4-35b-a3b/v5");
    let g4_sha = sha256_bytes(b"host/gemma4-26b-a4b/v5");
    let compile_job = emit_compile_job(
        &bundle, CompilePath::PathC1OLoRaStack, HostFamilyArch::Qwen4HybridGdnMoe,
        &ForgeJobConfig::c1_default(q4_sha),
    ).unwrap();
    let ea = sign_energy_att(&compile_job, 0x81);
    ArenaInput {
        domain_bundle: bundle, compile_job,
        candidate_vibescript: CLEAN_CANDIDATE_VIBESCRIPT.into(),
        candidate_think_trace: "<think>Normalized Etalon Y-up scene.</think>".into(),
        scene_ir_json: clean_scene_ir_json(), reference_scene_ir_json: None,
        secondary_host_backbone_sha256: Some(g4_sha),
        emf_samples_bps: vec![
            ArenaEmfSampleBps { albedo_bps: 2_000, absorptivity_bps: 7_000, transmissivity_bps: 300 },
            ArenaEmfSampleBps { albedo_bps: 3_500, absorptivity_bps: 6_000, transmissivity_bps: 200 },
        ],
        aabb_min_y_mm: 0, terrain_y_mm: 0, max_ground_gap_mm: Some(50),
        requested_mother_tongue_terms: vec!["Ngunnawal".into()],
        claims_promoted_maturity: false, inject_cue_rate_violation: false,
        activation_spans: vec![ArenaActivationSpan { tokens_or_cues: 50, alpha_bps: 10_000, tier_u8: 4 }],
        lineage_usage: ArenaLineageUsage { nquins_resolved: 10, n3_rules_fired: 4, hmc_media_uris_cited: 2 },
        pool_weights_bps: [4_000, 2_000, 1_500, 2_500], rate_per_unit: 100, peer_override_u_p64_delta: 0,
        recoupment_cap_units: None, floor_per_unit: None, maintenance_rate_per_unit: None, epoch: None,
        energy_attestation: Some(ea),
    }
}

#[test]
fn all_five_gates_pass_distinct_node_keys_and_receipt_parity() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let master = VaultMasterSeed::from_bytes([0x42u8; 32]);
            let (_, vk_a) = master.derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 1, b"synth-p64-arena/node-a");
            let pk_digest = issuer_pk_digest_of(&vk_a);
            let pk_bytes = encode_mldsa65_vk(&vk_a);
            let honest_pin = test_energy_pin(0x81);
            let input = base_arena_input();
            let rep = run_arena_with_seed_and_pins(&input, [0x42u8; 32], &[honest_pin]).unwrap();
            assert!(rep.all_gates_passed, "gates={:?}", rep.gates);
            assert_eq!(rep.gates.len(), 5);
            assert!(rep.gates[2].detail.contains("256 entities") && rep.gates[2].detail.contains("exact_ticks=125") && rep.gates[2].detail.contains("exact_clock_us=2083333"));
            assert!(rep.gates[4].detail.contains("distinct_keys=true"));
            assert_eq!((rep.node_a_receipt_bytes_len, rep.node_b_receipt_bytes_len), (INVOCATION_RECEIPT_BYTES, INVOCATION_RECEIPT_BYTES));
            assert_ne!(rep.node_a_receipt_sha256_hex, rep.node_b_receipt_sha256_hex);
            assert_ne!(rep.node_a_receipt_digest_hex, rep.node_b_receipt_digest_hex);
            let (sk, vk) = test_keys();
            let (sk_a, vk_a2, sk_b, vk_b) = test_node_pair();
            assert!(run_arena(&input, &sk, &vk).is_err());
            assert!(run_arena_with_nodes(&input, &sk, &vk, &sk, &vk).is_err());
            assert!(run_arena_with_nodes_and_pins(&input, &sk_a, &vk_a2, &sk_b, &vk_b, &[]).is_err());
            assert!(run_arena_with_nodes_and_pins(&input, &sk_a, &vk_a2, &sk_b, &vk_b, &[[0u8; 32]]).is_err());
            assert!(run_arena_with_seed_and_pins(&input, [0x42u8; 32], &[]).is_err());
            assert!(run_arena_with_seed_and_pins(&input, [0x42u8; 32], &[[0u8; 32]]).is_err());

            let sig = rep.signed_manifest.expect("ML-DSA-65 manifest signed");
            assert!(sig.verified && sig.issuer_pk_hex == encode_hex_lower(&pk_bytes));
            assert_eq!((sig.cartridge_sha256_hex, sig.issuer_pk_digest_hex), (encode_hex_lower(&input.compile_job.cartridge_sha256), encode_hex_lower(&pk_digest)));
            assert_eq!((sig.issuer_pk_hex.len(), sig.header_224_hex.len(), sig.mldsa65_sig_len, sig.mldsa65_sig_hex.len()), (ML_DSA_65_PK_LEN * 2, P64_MANIFEST_HEADER_BYTES * 2, ML_DSA_65_SIG_LEN, ML_DSA_65_SIG_LEN * 2));
            let raw_sig = crate::decode_hex_vec(&sig.mldsa65_sig_hex, "sig", ML_DSA_65_SIG_LEN).unwrap();
            assert_eq!(sig.mldsa65_sig_blake3_hex, blake3_hex(&raw_sig));
            assert_eq!(crate::decode_hex_exact::<32>(&sig.signing_digest_hex, "hdr").unwrap(), input.compile_job.to_manifest_header(pk_digest).signing_digest());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn each_gate_failure_and_red_team_bypass_blocks_mldsa65_signing() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let (sk_a, vk_a, sk_b, vk_b) = test_node_pair();
            let honest_pin = test_energy_pin(0x81);
            let assert_blocked = |inp: ArenaInput, gate_idx: usize, label: &str| {
                let r = run_arena_with_nodes_and_pins(&inp, &sk_a, &vk_a, &sk_b, &vk_b, &[honest_pin]).unwrap();
                assert!(!r.gates[gate_idx].passed && r.signed_manifest.is_none(), "{label} should fail gate {gate_idx}: {:?}", r.gates[gate_idx]);
            };

            // Gate 1: JS leak in vibescript/think, floating cand_doc node, EMF mismatch, think substitution.
            let mut g1 = base_arena_input(); g1.candidate_vibescript.push_str("\nnew THREE.Mesh();"); assert_blocked(g1, 0, "js vibe");
            let mut g1t = base_arena_input(); g1t.candidate_think_trace = "<think>document.createElement('canvas')</think>".into(); assert_blocked(g1t, 0, "js think");
            let mut g1ts = base_arena_input(); g1ts.candidate_think_trace = "<think>Substituting pinus stand.</think>".into(); assert_blocked(g1ts, 0, "think sub");
            let mut g1f = base_arena_input(); g1f.terrain_y_mm = -500; g1f.aabb_min_y_mm = -500; assert_blocked(g1f, 0, "spoofed aabb_min_y_mm");
            let mut g1e = base_arena_input(); g1e.emf_samples_bps[0].albedo_bps = 1_500; assert_blocked(g1e, 0, "emf mismatch");
            let mut g1r = base_arena_input(); g1r.reference_scene_ir_json = Some(clean_scene_ir_json().replace("\"aabb_max\":[1.0,2.0,1.0]", "\"aabb_max\":[3.0,6.0,3.0]")); assert_blocked(g1r, 0, "ref parity mismatch");

            // Gate 2: corrupted Q42 digest, mismatched tier, missing secondary host backbone.
            let mut g2 = base_arena_input(); g2.domain_bundle.local_rules_q42_sha256 = [0u8; 32]; assert_blocked(g2, 1, "zero q42");
            let mut g2t = base_arena_input(); g2t.compile_job.compute_tier_u8 = 3; assert_blocked(g2t, 1, "bad tier");
            let mut g2b = base_arena_input(); g2b.secondary_host_backbone_sha256 = None; assert_blocked(g2b, 1, "missing secondary backbone");

            // Gate 3: cue cadence violation.
            let mut g3 = base_arena_input(); g3.inject_cue_rate_violation = true; assert_blocked(g3, 2, "cue cadence");

            // Gate 4: conifer swap, botanical 46,XX/46,XY (including mixed human+botanical block & commented brace), omitted lang, abstention leak.
            let mut g4c = base_arena_input(); g4c.candidate_vibescript = CLEAN_CANDIDATE_VIBESCRIPT.replace("flora:GlaucousFinish ;", "flora:GlaucousFinish ;\n        flora:species \"WhitePine\" ;"); assert_blocked(g4c, 3, "whitepine");
            let mut g4b = base_arena_input(); g4b.scene_ir_json = g4b.scene_ir_json.replace("\"biological_class\":\"2n=22\"", "\"biological_class\":\"46,XY\""); assert_blocked(g4b, 3, "bot node 46,XY");
            let mut g4vk = base_arena_input(); g4vk.candidate_vibescript = CLEAN_CANDIDATE_VIBESCRIPT.replace("flora:SmoothRibboningMottled ;", "flora:SmoothRibboningMottled ;\n        env:bioClass \"46,XY\" ;"); assert_blocked(g4vk, 3, "vibe bot 46,XY");
            assert!(!check_vibescript_botanical_karyotype("aura Mixed { flora:taxon \"Myrtaceae\" ; env:taxon \"Homo sapiens\" ; env:bioClass \"46,XX\" ; }"));
            assert!(!check_vibescript_botanical_karyotype("aura Corymbia { // }\n env:bioClass \"46,XY\" ; }"));
            assert!(!check_vibescript_botanical_karyotype("/* flora:leaf */ aura Tree { /* } */ env:bioClass \"46,XX\" ; }"));
            assert!(!check_vibescript_botanical_karyotype("aura Euca { flora:taxon \"Eucalyptus\" ; child { env:bioClass \"46,XY\" ; } }"));
            assert!(!check_vibescript_botanical_karyotype("aura Clearing { child { env:bioClass \"46,XX\" ; } flora:taxon \"Eucalyptus\" ; }"));
            let mut g1_bad_txt_emf = base_arena_input(); g1_bad_txt_emf.emf_samples_bps = vec![]; g1_bad_txt_emf.candidate_vibescript = CLEAN_CANDIDATE_VIBESCRIPT.replace("aura AlpineRidgeClearing {", "aura AlpineRidgeClearing {\n    env:emfTensor [0.9, 0.9, 0.9, 0.1, 100.0, 0.1, 4.0, 290.0] ;"); assert_blocked(g1_bad_txt_emf, 0, "bad text emf with empty input");
            let mut g4a = base_arena_input(); g4a.candidate_vibescript = CLEAN_CANDIDATE_VIBESCRIPT.replace("env:DraftScaffold", "env:HumanAttested"); assert_blocked(g4a, 3, "abstention");
            let mut g4l = base_arena_input(); g4l.candidate_vibescript = CLEAN_CANDIDATE_VIBESCRIPT.replace("Ngunnawal", "EnglishOnly"); assert_blocked(g4l, 3, "lang");

            // Gate 5: 2-node divergence, zero forge_energy_mwh, missing/tampered/self-pinned energy attestation, zero signing seed.
            let mut g5 = base_arena_input(); g5.peer_override_u_p64_delta = 1;
            let r5 = run_arena_with_nodes_and_pins(&g5, &sk_a, &vk_a, &sk_b, &vk_b, &[honest_pin]).unwrap();
            assert!(!r5.gates[4].passed && r5.signed_manifest.is_none() && r5.node_a_receipt_sha256_hex != r5.node_b_receipt_sha256_hex);
            let mut g5e = base_arena_input(); g5e.compile_job.forge_energy_mwh = 0; assert_blocked(g5e, 4, "zero energy");
            let mut g5m = base_arena_input(); g5m.energy_attestation = None; assert_blocked(g5m, 4, "missing energy attestation");
            let mut g5t = base_arena_input(); g5t.energy_attestation.as_mut().unwrap().mldsa_sig_hex = "00".repeat(ML_DSA_65_SIG_LEN); assert_blocked(g5t, 4, "tampered energy attestation");
            // Adversarial self-pinned bypass: attacker signs forge_energy_mwh = 1 with throwaway key and embeds blake3(attacker_vk).
            let mut g5adv = base_arena_input();
            g5adv.compile_job.forge_energy_mwh = 1;
            let attacker_ea = sign_energy_att(&g5adv.compile_job, 0xEE);
            assert_eq!(attacker_ea.pinned_authority_pk_digest_hex, encode_hex_lower(&test_energy_pin(0xEE)));
            assert!(verify_energy_attestation_pinned(&g5adv.compile_job, &attacker_ea, &[]).is_err());
            assert!(verify_energy_attestation_pinned(&g5adv.compile_job, &attacker_ea, &[[0u8; 32]]).is_err());
            assert!(verify_energy_attestation_pinned(&g5adv.compile_job, &attacker_ea, &[honest_pin]).is_err());
            g5adv.energy_attestation = Some(attacker_ea);
            assert_blocked(g5adv.clone(), 4, "self-pinned attacker energy attestation");
            let r5_seed = run_arena_with_seed(&g5adv, [0x42u8; 32]).unwrap();
            assert!(!r5_seed.gates[4].passed && !r5_seed.all_gates_passed && r5_seed.signed_manifest.is_none());
            let mut g5mismatch = base_arena_input();
            g5mismatch.energy_attestation.as_mut().unwrap().pinned_authority_pk_digest_hex = encode_hex_lower(&test_energy_pin(0xEE));
            assert_blocked(g5mismatch, 4, "authority digest mismatch");
            assert!(run_arena_with_seed_and_pins(&base_arena_input(), [0u8; 32], &[honest_pin]).is_err());
            assert!(run_arena_with_seed(&base_arena_input(), [0u8; 32]).is_err());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn forge_hardening_emf_decimal_tiers_prune_and_macropus_domain() {
    let b = ForgeDomainBundle::from_raw_artifacts("qualia://domains/alpine-ridge", b"f", b"r", b"e", 42, 7, 12).unwrap();
    let (q4, g4) = (sha256_bytes(b"q4"), sha256_bytes(b"g4"));
    let out = run_forge(&b, HostFamilyArch::Qwen4HybridGdnMoe, q4, Some(g4), DEFAULT_VALID_VIBESCRIPT_SAMPLE).unwrap();
    assert_eq!((out.primary_compile_path, out.path_c1_job.unwrap().compute_tier_u8, out.path_c2_job.compute_tier_u8, out.stage_d_score.score_bps), (CompilePath::PathC1OLoRaStack, 4, 1, 10_000));
    assert_eq!((parse_unit_bps("."), parse_unit_bps("0.00004"), parse_unit_bps("0.00005"), parse_unit_bps("0.99995"), parse_unit_bps("1.00005")), (None, Some(0), Some(1), Some(10_000), None));
    for bad in [
        "env:emfTensor [0.2, 0.7, 0.9, 0.03]",
        "env:emfTensor [0.2, 0.7, 0.0, 0.03, 100, 0.1, 4.0, 290.0]",
        "env:emfTensor [0.2, 0.7, 0.9, 0.03, 0.0, 0.1, 4.0, 290.0]",
        "env:emfTensor [bad",
    ] { assert!(!parse_emf_samples_from_text(bad)[0].is_conserved(), "{bad}"); }
    assert!(parse_emf_samples_from_text("// env:emfTensor [bad]\n/* env:emfTensor [bad] */").is_empty());

    let mut bp = ForgeJobConfig::c1_default(q4); bp.vocab_prune_bps = 100;
    assert!(emit_compile_job(&b, CompilePath::PathC1OLoRaStack, HostFamilyArch::Qwen4HybridGdnMoe, &bp).is_err());
    let mut mc = ForgeJobConfig::c2_default(false); mc.compute_tier_override = Some(ComputeWeightTier::Mid4b12b);
    assert_eq!(emit_compile_job(&b, CompilePath::PathC2StandaloneMicroP64, HostFamilyArch::Qwen35CompactVlm, &mc).unwrap().compute_tier_u8, 3);
    assert_eq!(retarget_bundle(&b, HostFamilyArch::Qwen4HybridGdnMoe, HostFamilyArch::Qwen35CompactVlm, [0u8; 32], &ForgeJobConfig::c1_default(q4)).unwrap().retargeted_job.compile_path, CompilePath::PathC2StandaloneMicroP64);
    assert_eq!(retarget_bundle(&b, HostFamilyArch::QualiaMicroP64, HostFamilyArch::Gemma4UnifiedMoe, g4, &ForgeJobConfig::c2_default(true)).unwrap().retargeted_job.vocab_prune_bps, 0);
    assert!(!evaluate_rollout_deterministic(&RolloutScoreRequest { domain_uri: "qualia://domains/alpine-ridge".into(), host_profile: "qwen4-35b-a3b".into(), output_text: DEFAULT_VALID_VIBESCRIPT_SAMPLE.into(), maturity: "env:Unknown".into(), shacl_valid: true, claims_human_attested: false, u_p64: 10, u_q42: 5 }).passed);
    assert!(!evaluate_rollout_deterministic(&RolloutScoreRequest { domain_uri: "qualia://domains/alpine-ridge".into(), host_profile: "qwen4-35b-a3b".into(), output_text: DEFAULT_VALID_VIBESCRIPT_SAMPLE.replace("GlaucousFinish", "GlaucousFinish ;\n    flora:sp \"WhitePine\""), maturity: "env:DraftScaffold".into(), shacl_valid: true, claims_human_attested: false, u_p64: 10, u_q42: 5 }).passed);
    assert!(HostArchTag::from_cli_str("gema4").is_err() && HostArchTag::from_cli_str("micro").unwrap() == HostArchTag::QualiaMicroP64);
    assert!(matches!(retarget_bundle(&b, HostFamilyArch::Qwen4HybridGdnMoe, HostFamilyArch::Gemma4UnifiedMoe, q4, &ForgeJobConfig::c1_default(q4)), Err(ForgeError::InvalidHostTransition(_))));
    let mr_fail = evaluate_rollout_deterministic(&RolloutScoreRequest { domain_uri: "qualia://domains/alpine-ridge".into(), host_profile: "qwen4-35b-a3b".into(), output_text: DEFAULT_VALID_VIBESCRIPT_SAMPLE.replace("GlaucousFinish", ""), maturity: "env:DraftScaffold".into(), shacl_valid: true, claims_human_attested: false, u_p64: 10, u_q42: 5 });
    assert!(!mr_fail.passed && mr_fail.score_bps == 0);
    let macro_vibe = "@prefix dcterms: <http://purl.org/dc/terms/> .\n@prefix prov: <http://www.w3.org/ns/prov#> .\n@prefix env: <https://ns.webcivics.net/qualia/environment#> .\n@prefix lic: <https://ns.webcivics.net/license#> .\n@prefix fauna: <https://ns.webcivics.net/biosphere/fauna#> .\naura EasternGrey { dcterms:title \"Macropus\"@en-AU ; prov:wasAttributedTo \"q\" ; env:maturityLevel env:DraftScaffold ; lic:usageFramework \"cc\" ; env:emfTensor [0.28, 0.64, 0.95, 0.01, 3470.0, 0.22, 5.2, 309.65] ; env:aabbMinYMm 0 ; env:terrainYMm 0 ; fauna:gait fauna:BipedalSaltatoryPentapedalWalk ; fauna:k \"2n=16\" ; fauna:behaviouralModel <q42://m.hmc#p64> ; }";
    let mr = evaluate_rollout_deterministic(&RolloutScoreRequest { domain_uri: "qualia://domains/macropus".into(), host_profile: "micro".into(), output_text: macro_vibe.into(), maturity: "env:DraftScaffold".into(), shacl_valid: true, claims_human_attested: false, u_p64: 10, u_q42: 5 });
    assert!(mr.passed && mr.score_bps == 10_000, "macropus rollout should pass with ActiveCue64: {mr:?}");
    let pfx_only = "@prefix dcterms: <http://purl.org/dc/terms/> .\n@prefix prov: <http://www.w3.org/ns/prov#> .\n@prefix env: <https://ns.webcivics.net/qualia/environment#> .\n@prefix flora: <https://ns.webcivics.net/biosphere/flora#> .\n@prefix lic: <https://ns.webcivics.net/license#> .\naura Plain { dcterms:title \"Plain\"@en-AU ; prov:wasAttributedTo \"q\" ; env:maturityLevel env:DraftScaffold ; lic:usageFramework \"cc\" ; env:emfTensor [0.2, 0.6, 0.9, 0.1, 1000.0, 0.1, 2.0, 290.0] ; env:aabbMinYMm 0 ; env:terrainYMm 0 ; }";
    assert!(evaluate_rollout_deterministic(&RolloutScoreRequest { domain_uri: "qualia://domains/plain".into(), host_profile: "qwen4-35b-a3b".into(), output_text: pfx_only.into(), maturity: "env:DraftScaffold".into(), shacl_valid: true, claims_human_attested: false, u_p64: 10, u_q42: 5 }).passed);
    assert!(parse_emf_samples_from_text("/* outer /* inner */ env:emfTensor [bad] */").is_empty());
    assert!(!parse_emf_samples_from_text("ENV:EMFTENSOR [0.9, 0.9, 0.9, 0.1, 100.0, 0.1, 1.0, 290.0]")[0].is_conserved());
    assert!(parse_emf_samples_from_text("dcterms:title \"env:emfTensor [bad]\" ;").is_empty());
}

#[test]
fn disk_p64_pilots_pass_scorer_and_all_five_arena_gates() {
    let pilots_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/p64_pilots");
    let vibe = std::fs::read_to_string(pilots_dir.join("monaro_flora/monaro_snow_gum_clearing.vibe")).unwrap();
    let flora_rules = std::fs::read_to_string(pilots_dir.join("monaro_flora/monaro_flora_rules.n3")).unwrap();
    let dense_n3 = std::fs::read_to_string(pilots_dir.join("dense_ontology_gemma4/dense_ontology_specialist.n3")).unwrap();
    let macro_n3 = std::fs::read_to_string(pilots_dir.join("macropus_ethology/macropus_giganteus_ethology.n3")).unwrap();
    assert!(flora_rules.contains("2n=22") && flora_rules.contains("p64:forbiddenSubstitution"));
    assert!(flora_rules.lines().filter(|l| !l.contains("p64:forbiddenSubstitution") && !l.contains("sh:message")).all(|l| !l.contains("46,XX") && !l.contains("46,XY")));
    assert!(vibe.contains("2n=22") && !vibe.contains("46,XX") && !vibe.contains("46,XY"));
    assert!(dense_n3.contains("917504") && dense_n3.contains("https://ns.webcivics.net/"));
    assert!(macro_n3.contains("2n=16") && macro_n3.contains("https://ns.webcivics.net/"));
    assert!(macro_n3.contains("fauna:cueIntervalMs 2000 .") && !macro_n3.contains("fauna:cueIntervalMs 250"));
    assert_eq!(crate::forge::strip_prefix_lines("PREFIX : <https://ns.webcivics.net/qualia/environment#>\nPREFIX env: <https://ns.webcivics.net/qualia/environment#>\n@prefix x: <https://x#> .\nprefix_keep 1 ;\naura A {}"), "prefix_keep 1 ;\naura A {}");

    let (sk_a, vk_a, sk_b, vk_b) = test_node_pair();
    let honest_pin = test_energy_pin(0x81);
    let bundle = ForgeDomainBundle::from_raw_artifacts("https://ns.webcivics.net/biosphere/flora/monaro-snow-gum", vibe.as_bytes(), flora_rules.as_bytes(), macro_n3.as_bytes(), 24, 6, 8).unwrap();
    let (q4_sha, g4_sha) = (sha256_bytes(b"host/qwen4-35b-a3b/v5"), sha256_bytes(b"host/gemma4-26b-a4b/v5"));
    let compile_job = emit_compile_job(&bundle, CompilePath::PathC1OLoRaStack, HostFamilyArch::Qwen4HybridGdnMoe, &ForgeJobConfig::c1_default(q4_sha)).unwrap();
    let mut input = base_arena_input();
    input.domain_bundle = bundle;
    input.energy_attestation = Some(sign_energy_att(&compile_job, 0x81));
    input.compile_job = compile_job; input.candidate_vibescript = vibe;
    input.secondary_host_backbone_sha256 = Some(g4_sha); input.requested_mother_tongue_terms = vec![];
    input.emf_samples_bps[0] = ArenaEmfSampleBps { albedo_bps: 2_200, absorptivity_bps: 6_800, transmissivity_bps: 400 };
    let mut doc: serde_json::Value = serde_json::from_str(&input.scene_ir_json).unwrap();
    doc["maturity"] = serde_json::json!("ComputedVerified");
    doc["requested_biological_classes"] = serde_json::json!([]);
    doc["nodes"][0]["emf_tensor"] = serde_json::json!([0.22, 0.68, 0.92, 0.04, 1520.0, 0.16, 4.1, 285.15]);
    input.scene_ir_json = serde_json::to_string(&doc).unwrap();
    let rep = run_arena_with_nodes_and_pins(&input, &sk_a, &vk_a, &sk_b, &vk_b, &[honest_pin]).unwrap();
    assert!(rep.all_gates_passed && rep.signed_manifest.is_some() && rep.gates[0].detail.contains("10000 bps"), "gates={:?}", rep.gates);
}
