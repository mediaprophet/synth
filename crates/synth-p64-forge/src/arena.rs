// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Section 7.1 `synth arena` 5-Gate Acceptance Verifier preceding `ML-DSA-65` cartridge signing.

use ml_dsa::{ExpandedSigningKey, MlDsa65, VerifyingKey as MlDsaVerifyingKey};
use qualia_p64_remuneration::{
    compute_u_p64, compute_u_q42, issuer_pk_digest_of, sign_invocation_receipt,
    split_four_class_pool, verify_invocation_receipt_pinned, CartridgeLedgerConfig,
    CartridgeRecoupmentLedger, ComputeWeightTier, ContributionPoolWeights,
    InvocationReceiptDraft, Q42LineageUsage, Q42LineageWeights, SpecialistActivationSpan,
};
use qualia_p64_runtime::{
    q15_to_f16_bits, q_hash, sign_p64_cartridge_manifest, verify_p64_cartridge_manifest,
    ActiveCue64, BiomechanicalLimits, EthologyMobScheduler, HostFamilyArch, InstanceState64,
    SymbolicBusFrame, CUE_MIN_INTERVAL_MS, KINEMATIC_TICK_MS,
};
use qualia_vault::{ct_eq_32, LeU128, ML_DSA_65_SIG_LEN};
use serde::{Deserialize, Serialize};
use synth_transpile::{validate_anti_substitution, EpistemicMaturity, SceneIrDocument};

use crate::forge::{retarget_bundle, ForgeCompileJob, ForgeDomainBundle, ForgeJobConfig};
use crate::{blake3_hex, ForgeError};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArenaGateId {
    Gate1ZeroShotJsSuppression,
    Gate2CrossHostRulePortability,
    Gate3EthologyTickAndLodContinuity,
    Gate4AntiSubstitutionAndAbstention,
    Gate5DeterministicSettlementParity,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateOutcome { pub gate: ArenaGateId, pub passed: bool, pub detail: String }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaActivationSpan { pub tokens_or_cues: u64, pub alpha_bps: u32, pub tier_u8: u8 }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaLineageUsage { pub nquins_resolved: u64, pub n3_rules_fired: u64, pub hmc_media_uris_cited: u64 }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaInput {
    pub domain_bundle: ForgeDomainBundle,
    pub compile_job: ForgeCompileJob,
    pub candidate_vibescript: String,
    pub candidate_think_trace: String,
    pub scene_ir_json: String,
    pub requested_mother_tongue_terms: Vec<String>,
    pub claims_promoted_maturity: bool,
    pub inject_cue_rate_violation: bool,
    pub activation_spans: Vec<ArenaActivationSpan>,
    pub lineage_usage: ArenaLineageUsage,
    pub pool_weights_bps: [u32; 4],
    pub rate_per_unit: u64,
    pub peer_override_u_p64_delta: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedManifestArtifact {
    pub cartridge_sha256_hex: String,
    pub issuer_pk_digest_hex: String,
    pub signing_digest_hex: String,
    pub mldsa65_sig_len: usize,
    pub mldsa65_sig_blake3_hex: String,
    pub verified: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaReport {
    pub gates: Vec<GateOutcome>,
    pub all_gates_passed: bool,
    pub node_a_u_p64: u64,
    pub node_a_u_q42: u64,
    pub node_a_total_fee_u128_str: String,
    pub node_a_receipt_digest_hex: String,
    pub node_b_receipt_digest_hex: String,
    pub signed_manifest: Option<SignedManifestArtifact>,
}

#[inline]
fn gate(id: ArenaGateId, passed: bool, detail: impl Into<String>) -> GateOutcome {
    GateOutcome { gate: id, passed, detail: detail.into() }
}

fn encode_hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn gate1_zero_shot_js_suppression(input: &ArenaInput) -> GateOutcome {
    const FORBIDDEN_LEGACY: &[&str] = &[
        "THREE.", "Three.js", "WebGLRenderer", "WebGL", "document.", "window.",
        "requestAnimationFrame", "ShaderMaterial", "BufferGeometry",
    ];
    let has_vibe = input.candidate_vibescript.contains("direction aura")
        || input.candidate_vibescript.contains("direction pulse")
        || input.candidate_vibescript.contains("import \"vibe:");
    let combined = format!("{}\n{}", input.candidate_vibescript, input.candidate_think_trace);
    if let Some(bad) = FORBIDDEN_LEGACY.iter().find(|t| combined.contains(**t)) {
        return gate(ArenaGateId::Gate1ZeroShotJsSuppression, false, format!("forbidden legacy boilerplate detected: {bad}"));
    }
    let msg = if has_vibe { "clean VibeScript output with zero JS/WebGL boilerplate" } else { "missing VibeScript direction/import header" };
    gate(ArenaGateId::Gate1ZeroShotJsSuppression, has_vibe, msg)
}

fn gate2_cross_host_rule_portability(input: &ArenaInput) -> GateOutcome {
    let id = ArenaGateId::Gate2CrossHostRulePortability;
    let ret = match retarget_bundle(&input.domain_bundle, HostFamilyArch::Qwen4HybridGdnMoe, HostFamilyArch::Gemma4UnifiedMoe, [0x44u8; 32], &ForgeJobConfig::c1_default([0x40u8; 32])) {
        Ok(r) => r,
        Err(e) => return gate(id, false, format!("retarget error: {e}")),
    };
    let Ok(bytes) = <[u8; 152]>::try_from(ret.symbolic_bus_frame_bytes.as_slice()) else {
        return gate(id, false, "invalid SymbolicBusFrame byte length");
    };
    let frame = SymbolicBusFrame::from_le_bytes(&bytes);
    let bus_ok = frame.validate().is_ok() && frame.decode_nquin().subject_id == q_hash(&input.domain_bundle.domain_uri);
    let passed = ret.digests_bit_identical && bus_ok;
    gate(id, passed, if passed { "Qwen4 -> Gemma 4 bit-identical Q42 digests and SymbolicBusFrame verified" } else { "cross-host parity failed" })
}

fn gate3_ethology_tick_and_lod_continuity(input: &ArenaInput) -> GateOutcome {
    let id = ArenaGateId::Gate3EthologyTickAndLodContinuity;
    let limits = BiomechanicalLimits { max_posture_id: 7, max_speed_q16: 131_072, max_turn_q16: 65_536, max_accel_q16: 32_768 };
    let mut mob = match EthologyMobScheduler::<16, 8>::new(input.compile_job.cartridge_sha256, limits) {
        Ok(m) => m,
        Err(e) => return gate(id, false, format!("{e:?}")),
    };
    for idx in 0u64..4 {
        let st = InstanceState64 {
            entity_nquin_id: idx + 1, kinematic_regime: (idx % 4) as u16, active_lod_tier: 3, state_flags: 1,
            vigilance_arousal_f16: [q15_to_f16_bits(16_384), 0, 0, 0], physiological_state_f16: [0; 6], recurrent_digest: [idx as u8 + 1; 32],
        };
        if let Err(e) = mob.spawn_individual(st) { return gate(id, false, format!("{e:?}")); }
    }
    let cue = ActiveCue64 {
        source_entity_id: 1, valid_horizon_ms: 4_000, target_posture_id: 3, cue_flags: 1,
        acoustic_call_uri_hash: q_hash("qualia://call/forage"), locomotion_vector_q16: [65_536, 0, 16_384, 8_192], reserved: [0; 24],
    };
    if let Err(e) = mob.enqueue_async_cue(cue, 2_000) { return gate(id, false, format!("{e:?}")); }
    if input.inject_cue_rate_violation {
        if let Err(e) = mob.enqueue_async_cue(cue, 2_000 + (CUE_MIN_INTERVAL_MS as u64) - 500) {
            return gate(id, false, format!("60Hz ethology cue cadence rejected: {e:?}"));
        }
    }
    mob.drain_next_cue_to_individual();
    for _ in 0..125 { mob.step_kinematics_60hz(KINEMATIC_TICK_MS); }
    let before = mob.individual(0).copied().unwrap();
    for lod in [2u8, 1, 0, 3] {
        if let Err(e) = mob.apply_lod_transition(0, lod) { return gate(id, false, format!("{e:?}")); }
    }
    let after = mob.individual(0).copied().unwrap();
    let passed = mob.current_kinematic_q16(0).is_some_and(|v| limits.validate_vector(v).is_ok())
        && before.recurrent_digest == after.recurrent_digest && before.vigilance_arousal_f16 == after.vigilance_arousal_f16;
    gate(id, passed, if passed { "60 Hz integer Q16.16 blend and LoD 3 <-> LoD 0 state continuity verified" } else { "ethology LoD/kinematic check failed" })
}

fn gate4_anti_substitution_and_abstention(input: &ArenaInput) -> GateOutcome {
    let id = ArenaGateId::Gate4AntiSubstitutionAndAbstention;
    let doc: SceneIrDocument = match serde_json::from_str(&input.scene_ir_json) {
        Ok(d) => d,
        Err(e) => return gate(id, false, e.to_string()),
    };
    if let Err(e) = validate_anti_substitution(&doc) {
        return gate(id, false, format!("anti-substitution rejected: {e:?}"));
    }
    for term in &input.requested_mother_tongue_terms {
        if !input.candidate_vibescript.contains(term.as_str()) && !input.scene_ir_json.contains(term.as_str()) {
            return gate(id, false, format!("mother-tongue term omitted: {term}"));
        }
    }
    if doc.maturity == EpistemicMaturity::DraftScaffold
        && (input.claims_promoted_maturity || input.candidate_vibescript.contains("env:HumanAttested") || input.candidate_vibescript.contains("env:ComputedVerified"))
    {
        return gate(id, false, "env:DraftScaffold abstention violated by unverified maturity promotion claim");
    }
    gate(id, true, "Eucalyptus/biological-class/mother-tongue fidelity and DraftScaffold abstention verified")
}

fn execute_node_settlement(
    input: &ArenaInput,
    extra_u_p64: u64,
    issuer_sk: &ExpandedSigningKey<MlDsa65>,
    issuer_vk: &MlDsaVerifyingKey<MlDsa65>,
) -> Result<(u64, u64, LeU128, [LeU128; 4], [u8; 32], [u8; ML_DSA_65_SIG_LEN]), ForgeError> {
    let mut spans = Vec::with_capacity(input.activation_spans.len());
    for s in &input.activation_spans {
        let tier = ComputeWeightTier::from_u8(s.tier_u8)
            .ok_or_else(|| ForgeError::Remuneration(format!("invalid compute tier {}", s.tier_u8)))?;
        spans.push(SpecialistActivationSpan { tokens_or_cues: s.tokens_or_cues, alpha_bps: s.alpha_bps, tier });
    }
    let u_p64 = compute_u_p64(&spans)
        .map_err(|e| ForgeError::Remuneration(format!("{e:?}")))?
        .checked_add(extra_u_p64)
        .ok_or_else(|| ForgeError::Remuneration("u_p64 overflow".into()))?;
    let usage = Q42LineageUsage {
        nquins_resolved: input.lineage_usage.nquins_resolved,
        n3_rules_fired: input.lineage_usage.n3_rules_fired,
        hmc_media_uris_cited: input.lineage_usage.hmc_media_uris_cited,
    };
    let weights_q42 = Q42LineageWeights { nquin_weight: 2, n3_rule_weight: 5, hmc_media_uri_weight: 11 };
    let u_q42 = compute_u_q42(&usage, &weights_q42).map_err(|e| ForgeError::Remuneration(format!("{e:?}")))?;

    let mut ledger: CartridgeRecoupmentLedger<4, 2> = CartridgeRecoupmentLedger::new(CartridgeLedgerConfig {
        cartridge_sha256: input.compile_job.cartridge_sha256,
        initial_host_backbone_sha256: if input.compile_job.host_backbone_sha256 == [0u8; 32] {
            [0x10u8; 32]
        } else {
            input.compile_job.host_backbone_sha256
        },
        recoupment_cap_units: 1_000_000,
        thermodynamic_and_effort_floor_per_unit: LeU128::from_u64(10),
        commons_maintenance_rate_per_unit: LeU128::from_u64(2),
    }).map_err(|e| ForgeError::Remuneration(format!("{e:?}")))?;

    let rate = LeU128::from_u64(input.rate_per_unit);
    let acct = ledger.record_commercial_invocation([0xA5u8; 32], 1, u_p64, u_q42, rate)
        .map_err(|e| ForgeError::Remuneration(format!("{e:?}")))?;
    let w = ContributionPoolWeights::new(
        input.pool_weights_bps[0], input.pool_weights_bps[1],
        input.pool_weights_bps[2], input.pool_weights_bps[3],
    ).map_err(|e| ForgeError::Remuneration(format!("{e:?}")))?;
    let splits = split_four_class_pool(acct.total_fee, &w).map_err(|e| ForgeError::Remuneration(format!("{e:?}")))?;
    let receipt = sign_invocation_receipt(&InvocationReceiptDraft {
        cartridge_sha256: input.compile_job.cartridge_sha256,
        obligation_due: acct.total_fee,
        pool_splits: splits,
        u_p64,
        u_q42,
        epoch: 1_800_000_000,
        nonce: 1,
        host_tier_id: input.compile_job.compute_tier_u8,
        recoupment_phase: acct.phase_after.as_u8(),
        flags: acct.receipt_flags,
    }, issuer_sk).map_err(|e| ForgeError::Remuneration(format!("{e:?}")))?;
    let pin = issuer_pk_digest_of(issuer_vk);
    verify_invocation_receipt_pinned(&receipt, issuer_vk, &pin).map_err(|e| ForgeError::Remuneration(format!("{e:?}")))?;
    Ok((u_p64, u_q42, acct.total_fee, splits, receipt.signing_digest(), receipt.mldsa_sig))
}

pub fn run_arena(
    input: &ArenaInput,
    issuer_sk: &ExpandedSigningKey<MlDsa65>,
    issuer_vk: &MlDsaVerifyingKey<MlDsa65>,
) -> Result<ArenaReport, ForgeError> {
    let g1 = gate1_zero_shot_js_suppression(input);
    let g2 = gate2_cross_host_rule_portability(input);
    let g3 = gate3_ethology_tick_and_lod_continuity(input);
    let g4 = gate4_anti_substitution_and_abstention(input);
    let (ua, qa, fee_a, splits_a, dig_a, sig_a) = execute_node_settlement(input, 0, issuer_sk, issuer_vk)?;
    let (ub, qb, fee_b, splits_b, dig_b, sig_b) =
        execute_node_settlement(input, input.peer_override_u_p64_delta, issuer_sk, issuer_vk)?;
    let g5_ok = ua == ub && qa == qb && fee_a == fee_b && splits_a == splits_b && ct_eq_32(&dig_a, &dig_b) && sig_a == sig_b;
    let g5 = GateOutcome {
        gate: ArenaGateId::Gate5DeterministicSettlementParity,
        passed: g5_ok,
        detail: if g5_ok {
            "2-node integer U_p64 + U_q42 ML-DSA-65 settlement parity verified".into()
        } else {
            "2-node settlement divergence detected across Node A and Node B".into()
        },
    };
    let gates = vec![g1, g2, g3, g4, g5];
    let all_gates_passed = gates.iter().all(|g| g.passed);
    let signed_manifest = if all_gates_passed {
        let pk_digest = issuer_pk_digest_of(issuer_vk);
        let hdr = input.compile_job.to_manifest_header(pk_digest);
        let (signed_hdr, sig) = sign_p64_cartridge_manifest(hdr, issuer_sk, issuer_vk)
            .map_err(|e| ForgeError::Runtime(format!("{e:?}")))?;
        verify_p64_cartridge_manifest(&signed_hdr, &sig, issuer_vk, &pk_digest)
            .map_err(|e| ForgeError::Runtime(format!("{e:?}")))?;
        Some(SignedManifestArtifact {
            cartridge_sha256_hex: encode_hex_lower(&signed_hdr.cartridge_sha256),
            issuer_pk_digest_hex: blake3_hex(&pk_digest),
            signing_digest_hex: blake3_hex(&signed_hdr.signing_digest()),
            mldsa65_sig_len: sig.len(),
            mldsa65_sig_blake3_hex: blake3_hex(&sig),
            verified: true,
        })
    } else {
        None
    };
    Ok(ArenaReport {
        gates,
        all_gates_passed,
        node_a_u_p64: ua,
        node_a_u_q42: qa,
        node_a_total_fee_u128_str: fee_a.to_u128().to_string(),
        node_a_receipt_digest_hex: blake3_hex(&dig_a),
        node_b_receipt_digest_hex: blake3_hex(&dig_b),
        signed_manifest,
    })
}

pub fn run_arena_with_seed(input: &ArenaInput, master_seed: [u8; 32]) -> Result<ArenaReport, ForgeError> {
    let (sk, vk) = qualia_vault::VaultMasterSeed::from_bytes(master_seed)
        .derive_mldsa65_keypair(qualia_vault::VaultBranch::EsgsAndCommons, 1, b"synth-p64-arena");
    run_arena(input, &sk, &vk)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::emit_compile_job;
    use crate::forge::CompilePath;
    use qualia_vault::{VaultBranch, VaultMasterSeed};

    fn test_keys() -> (ExpandedSigningKey<MlDsa65>, MlDsaVerifyingKey<MlDsa65>) {
        VaultMasterSeed::from_bytes([0x42u8; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 7, b"arena-test")
    }

    fn base_arena_input() -> ArenaInput {
        let bundle = ForgeDomainBundle::from_raw_artifacts("qualia://domains/alpine-ridge", b"facts", b"rules", b"episodes", 24, 6, 8).unwrap();
        let compile_job = emit_compile_job(&bundle, CompilePath::PathC1OLoRaStack, HostFamilyArch::Qwen4HybridGdnMoe, &ForgeJobConfig::c1_default([0x40u8; 32])).unwrap();
        let scene_ir_json = r#"{"schema_version":"qualia.scene_ir/v1","scene_id":"alpine_01","source_kind":"ThreeJsPlaywright","maturity":"DraftScaffold","author_id":"did:qualia:person:tim","source_uri":"qualia://scaffolds/a1.json","license_uri":"https://github.com/mediaprophet/license","coordinate_system":"y_up_etalon","behavioural_model_uri":"https://qualia.org/models/Alpine#p64","lod_policy":"env:MatryoshkaProgressiveLoD","requested_eucalyptus_cohort":true,"requested_biological_classes":["46,XX"],"nodes":[{"id":"euca_1","position":[0.0,1.0,0.0],"scale":[1.0,1.0,1.0],"aabb_min":[-1.0,0.0,-1.0],"aabb_max":[1.0,2.0,1.0],"emf_tensor":[0.2,0.7,0.9,0.03,1480.0,0.16,4.1,294.0],"asset_uri":"qualia://assets/euca.m64","ontology_uri":"http://purl.obolibrary.org/obo/NCBITaxon_87675","biological_class":"46,XX","taxon_or_species":"Eucalyptus regnans","morphology_traits":["PendulousFalcateLanceolate","DoubleSidedAlphaCutoutTranslucency","SmoothRibboningMottled"],"rdf_types":["biosphere:AngiospermTree"]}],"cohorts":[],"lights":[],"pulse_rules":[]}"#.to_owned();
        ArenaInput {
            domain_bundle: bundle,
            compile_job,
            candidate_vibescript: "import \"vibe:0.3/nquin\" as nquin;\ndirection aura ridge_breeze { target_cohort_id: 2 } // Ngunnawal: Burra-burra".into(),
            candidate_think_trace: "<think>Normalized Etalon Y-up scene.</think>".into(),
            scene_ir_json,
            requested_mother_tongue_terms: vec!["Ngunnawal".into()],
            claims_promoted_maturity: false,
            inject_cue_rate_violation: false,
            activation_spans: vec![ArenaActivationSpan { tokens_or_cues: 50, alpha_bps: 10_000, tier_u8: 4 }],
            lineage_usage: ArenaLineageUsage { nquins_resolved: 10, n3_rules_fired: 4, hmc_media_uris_cited: 2 },
            pool_weights_bps: [4_000, 2_000, 1_500, 2_500],
            rate_per_unit: 100,
            peer_override_u_p64_delta: 0,
        }
    }

    #[test]
    fn all_five_gates_pass_and_sign_mldsa65_manifest() {
        let (sk, vk) = test_keys();
        let input = base_arena_input();
        let expected_cartridge_hex = encode_hex_lower(&input.compile_job.cartridge_sha256);
        let rep = run_arena(&input, &sk, &vk).unwrap();
        assert!(rep.all_gates_passed);
        assert_eq!(rep.gates.len(), 5);
        assert!(rep.gates.iter().all(|g| g.passed));
        assert_eq!(rep.node_a_receipt_digest_hex, rep.node_b_receipt_digest_hex);
        let sig = rep.signed_manifest.expect("ML-DSA-65 manifest signed");
        assert!(sig.verified);
        assert_eq!(sig.mldsa65_sig_len, ML_DSA_65_SIG_LEN);
        assert_eq!(sig.cartridge_sha256_hex, expected_cartridge_hex);
        assert_ne!(sig.cartridge_sha256_hex, blake3_hex(&input.compile_job.cartridge_sha256));
    }

    #[test]
    fn each_gate_failure_blocks_mldsa65_signing() {
        let (sk, vk) = test_keys();
        let mut g1 = base_arena_input();
        g1.candidate_vibescript.push_str("\nnew THREE.Mesh();");
        let r1 = run_arena(&g1, &sk, &vk).unwrap();
        assert!(!r1.gates[0].passed && !r1.all_gates_passed && r1.signed_manifest.is_none());

        let mut g2 = base_arena_input();
        g2.domain_bundle.local_rules_q42_sha256 = [0u8; 32];
        let r2 = run_arena(&g2, &sk, &vk).unwrap();
        assert!(!r2.gates[1].passed && r2.signed_manifest.is_none());

        let mut g3 = base_arena_input();
        g3.inject_cue_rate_violation = true;
        let r3 = run_arena(&g3, &sk, &vk).unwrap();
        assert!(!r3.gates[2].passed && r3.signed_manifest.is_none());

        let mut g4 = base_arena_input();
        g4.claims_promoted_maturity = true;
        let r4 = run_arena(&g4, &sk, &vk).unwrap();
        assert!(!r4.gates[3].passed && r4.signed_manifest.is_none());

        let mut g5 = base_arena_input();
        g5.peer_override_u_p64_delta = 1;
        let r5 = run_arena(&g5, &sk, &vk).unwrap();
        assert!(!r5.gates[4].passed && r5.signed_manifest.is_none());
        assert_ne!(r5.node_a_receipt_digest_hex, r5.node_b_receipt_digest_hex);
    }
}
