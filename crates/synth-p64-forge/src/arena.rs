// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Section 7.1 `synth arena` 5-Gate Acceptance Verifier preceding `ML-DSA-65` cartridge signing.

use ml_dsa::{ExpandedSigningKey, MlDsa65, VerifyingKey as MlDsaVerifyingKey};
use qualia_p64_remuneration::{
    compute_u_p64, compute_u_q42, issuer_pk_digest_of, sign_invocation_receipt_from_ledger,
    verify_invocation_receipt_pinned, CartridgeLedgerConfig, CartridgeRecoupmentLedger,
    ComputeWeightTier, ContributionPoolWeights, P64InvocationReceipt, Q42LineageUsage,
    Q42LineageWeights, SignedReforgeEnergyAttestation, SpecialistActivationSpan,
};
use qualia_p64_runtime::{
    encode_mldsa65_vk, q_hash, sign_p64_cartridge_manifest, verify_p64_cartridge_manifest,
};
use qualia_vault::{ct_eq_32, decode_mldsa65_vk, LeU128, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN};
use serde::{Deserialize, Serialize};

use crate::arena_codec::{
    decode_receipt_le, encode_manifest_header_le, encode_receipt_le,
    eval_gate1_scorer_and_parity, eval_gate2_dual_host_rule_parity,
    eval_gate3_ethology_256_budget, eval_gate4_anti_sub_and_abstention,
    INVOCATION_RECEIPT_BYTES,
};
use crate::forge::{ForgeCompileJob, ForgeDomainBundle};
use crate::{blake3_hex, decode_hex_exact, decode_hex_vec, encode_hex_lower, sha256_bytes, sha256_tagged, ForgeError};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArenaGateId {
    Gate1ZeroShotJsSuppression,
    Gate2CrossHostRulePortability,
    Gate3EthologyTickAndLodContinuity,
    Gate4AntiSubstitutionAndAbstention,
    Gate5DeterministicSettlementParity,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateOutcome {
    pub gate: ArenaGateId,
    pub passed: bool,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaActivationSpan {
    pub tokens_or_cues: u64,
    pub alpha_bps: u32,
    pub tier_u8: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaLineageUsage {
    pub nquins_resolved: u64,
    pub n3_rules_fired: u64,
    pub hmc_media_uris_cited: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaEmfSampleBps {
    pub albedo_bps: u32,
    pub absorptivity_bps: u32,
    pub transmissivity_bps: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerializedEnergyAttestation {
    pub energy_microledger_id_hex: String,
    pub reforge_energy_units: u64,
    pub authority_pk_hex: String,
    pub pinned_authority_pk_digest_hex: String,
    pub mldsa_sig_hex: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaInput {
    pub domain_bundle: ForgeDomainBundle,
    pub compile_job: ForgeCompileJob,
    pub candidate_vibescript: String,
    pub candidate_think_trace: String,
    pub scene_ir_json: String,
    #[serde(default)]
    pub reference_scene_ir_json: Option<String>,
    #[serde(default)]
    pub secondary_host_backbone_sha256: Option<[u8; 32]>,
    #[serde(default)]
    pub emf_samples_bps: Vec<ArenaEmfSampleBps>,
    #[serde(default)]
    pub aabb_min_y_mm: i32,
    #[serde(default)]
    pub terrain_y_mm: i32,
    #[serde(default)]
    pub max_ground_gap_mm: Option<u32>,
    pub requested_mother_tongue_terms: Vec<String>,
    pub claims_promoted_maturity: bool,
    #[cfg(test)]
    #[serde(default)]
    pub inject_cue_rate_violation: bool,
    pub activation_spans: Vec<ArenaActivationSpan>,
    pub lineage_usage: ArenaLineageUsage,
    pub pool_weights_bps: [u32; 4],
    pub rate_per_unit: u64,
    pub peer_override_u_p64_delta: u64,
    #[serde(default)]
    pub recoupment_cap_units: Option<u64>,
    #[serde(default)]
    pub floor_per_unit: Option<u64>,
    #[serde(default)]
    pub maintenance_rate_per_unit: Option<u64>,
    #[serde(default)]
    pub epoch: Option<u64>,
    #[serde(default)]
    pub energy_attestation: Option<SerializedEnergyAttestation>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedManifestArtifact {
    pub cartridge_sha256_hex: String,
    pub issuer_pk_digest_hex: String,
    pub issuer_pk_hex: String,
    pub signing_digest_hex: String,
    pub header_224_hex: String,
    pub mldsa65_sig_len: usize,
    pub mldsa65_sig_hex: String,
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
    pub node_a_receipt_bytes_len: usize,
    pub node_b_receipt_bytes_len: usize,
    pub node_a_receipt_sha256_hex: String,
    pub node_b_receipt_sha256_hex: String,
    pub node_a_receipt_digest_hex: String,
    pub node_b_receipt_digest_hex: String,
    pub signed_manifest: Option<SignedManifestArtifact>,
}

struct NodeSettlementArtifact {
    u_p64: u64,
    u_q42: u64,
    total_fee: LeU128,
    signing_digest: [u8; 32],
    wire_bytes: [u8; INVOCATION_RECEIPT_BYTES],
}

pub(crate) fn effective_backbone_sha256(job: &ForgeCompileJob) -> [u8; 32] {
    if job.host_backbone_sha256 == [0u8; 32] {
        sha256_tagged(b"synth-arena/standalone-runtime-anchor/v1\0", job.target_host.profile_id().as_bytes())
    } else { job.host_backbone_sha256 }
}

/// Verifies an `ML-DSA-65` energy attestation against externally supplied, non-zero
/// `pinned_metering_pk_digests` (never trusting `ea.pinned_authority_pk_digest_hex` as a pin).
pub fn verify_energy_attestation_pinned(
    job: &ForgeCompileJob,
    ea: &SerializedEnergyAttestation,
    pinned_metering_pk_digests: &[[u8; 32]],
) -> Result<(), String> {
    if job.forge_energy_mwh == 0 {
        return Err("compile_job.forge_energy_mwh must be > 0 before ML-DSA-65 signing".into());
    }
    if pinned_metering_pk_digests.is_empty() {
        return Err("external pinned_metering_pk_digests must be non-empty".into());
    }
    for p in pinned_metering_pk_digests {
        if ct_eq_32(p, &[0u8; 32]) {
            return Err("external pinned_metering_pk_digests must not contain zero digests".into());
        }
    }
    let micro_id = decode_hex_exact::<32>(&ea.energy_microledger_id_hex, "energy_microledger_id_hex").map_err(|e| e.to_string())?;
    let declared_dig = decode_hex_exact::<32>(&ea.pinned_authority_pk_digest_hex, "pinned_authority_pk_digest_hex").map_err(|e| e.to_string())?;
    if ct_eq_32(&micro_id, &[0u8; 32]) || ct_eq_32(&declared_dig, &[0u8; 32]) {
        return Err("energy_attestation microledger id and authority digest must be non-zero".into());
    }
    let pk_vec = decode_hex_vec(&ea.authority_pk_hex, "authority_pk_hex", ML_DSA_65_PK_LEN).map_err(|e| e.to_string())?;
    let pk_arr: [u8; ML_DSA_65_PK_LEN] = pk_vec.try_into().map_err(|_| "invalid authority PK length".to_owned())?;
    let auth_vk = decode_mldsa65_vk(&pk_arr).map_err(|e| format!("invalid metering authority VK: {e:?}"))?;
    let actual_dig = issuer_pk_digest_of(&auth_vk);
    let mut matched = 0u8;
    for p in pinned_metering_pk_digests {
        matched |= u8::from(ct_eq_32(&declared_dig, p));
    }
    if matched == 0 || !ct_eq_32(&declared_dig, &actual_dig) {
        return Err("energy_attestation authority_pk_digest is not in external pinned_metering_pk_digests".into());
    }
    let sig_vec = decode_hex_vec(&ea.mldsa_sig_hex, "energy mldsa_sig_hex", ML_DSA_65_SIG_LEN).map_err(|e| e.to_string())?;
    let sig_arr: [u8; ML_DSA_65_SIG_LEN] = sig_vec.try_into().map_err(|_| "invalid energy sig length".to_owned())?;
    let backbone = effective_backbone_sha256(job);
    let att = SignedReforgeEnergyAttestation {
        cartridge_sha256: job.cartridge_sha256,
        new_host_backbone_sha256: backbone,
        energy_microledger_id: micro_id,
        reforge_energy_units: ea.reforge_energy_units,
        authority_pk_digest: declared_dig,
        mldsa_sig: sig_arr,
    };
    att.verify_pinned(&job.cartridge_sha256, &backbone, &micro_id, job.forge_energy_mwh, &auth_vk, pinned_metering_pk_digests)
        .map_err(|e| format!("energy attestation verification failed: {e:?}"))
}

fn validate_external_pins(pinned_metering_pk_digests: &[[u8; 32]]) -> Result<(), ForgeError> {
    if pinned_metering_pk_digests.is_empty() {
        return Err(ForgeError::InvalidConfig("external pinned_metering_pk_digests must be non-empty".into()));
    }
    for p in pinned_metering_pk_digests {
        if ct_eq_32(p, &[0u8; 32]) {
            return Err(ForgeError::InvalidConfig("external pinned_metering_pk_digests must not contain zero digests".into()));
        }
    }
    Ok(())
}

fn verify_energy_attestation(input: &ArenaInput, pinned_metering_pk_digests: &[[u8; 32]]) -> Result<(), String> {
    if input.compile_job.forge_energy_mwh == 0 {
        return Err("compile_job.forge_energy_mwh must be > 0 before ML-DSA-65 signing".into());
    }
    let Some(ea) = &input.energy_attestation else {
        return Err("missing pinned ML-DSA-65 energy_attestation for Gate 5".into());
    };
    verify_energy_attestation_pinned(&input.compile_job, ea, pinned_metering_pk_digests)
}

fn receipts_economic_parity(a: &P64InvocationReceipt, b: &P64InvocationReceipt) -> bool {
    ct_eq_32(&a.cartridge_sha256, &b.cartridge_sha256)
        && a.obligation_due == b.obligation_due && a.pool_splits == b.pool_splits
        && a.u_p64 == b.u_p64 && a.u_q42 == b.u_q42 && a.epoch == b.epoch && a.nonce == b.nonce
        && a.host_tier_id == b.host_tier_id && a.recoupment_phase == b.recoupment_phase
        && a.flags == b.flags && a.reserved_pad == b.reserved_pad && a.trailing_pad == b.trailing_pad
}

fn execute_independent_node(
    node_label: &[u8],
    input: &ArenaInput,
    extra_u_p64: u64,
    issuer_sk: &ExpandedSigningKey<MlDsa65>,
    pinned_vk: &MlDsaVerifyingKey<MlDsa65>,
    pinned_pk_digest: &[u8; 32],
) -> Result<NodeSettlementArtifact, ForgeError> {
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

    let initial_backbone = effective_backbone_sha256(&input.compile_job);
    let host_tier = ComputeWeightTier::from_u8(input.compile_job.compute_tier_u8)
        .ok_or_else(|| ForgeError::Remuneration(format!("invalid host tier {}", input.compile_job.compute_tier_u8)))?;
    let pw_u16 = [
        u16::try_from(input.pool_weights_bps[0]).map_err(|_| ForgeError::Remuneration("pool weight[0] exceeds u16".into()))?,
        u16::try_from(input.pool_weights_bps[1]).map_err(|_| ForgeError::Remuneration("pool weight[1] exceeds u16".into()))?,
        u16::try_from(input.pool_weights_bps[2]).map_err(|_| ForgeError::Remuneration("pool weight[2] exceeds u16".into()))?,
        u16::try_from(input.pool_weights_bps[3]).map_err(|_| ForgeError::Remuneration("pool weight[3] exceeds u16".into()))?,
    ];
    let domain_ontology_qhash = q_hash(&input.domain_bundle.domain_uri);
    let mut ledger: CartridgeRecoupmentLedger<4, 2> = CartridgeRecoupmentLedger::new(CartridgeLedgerConfig {
        cartridge_sha256: input.compile_job.cartridge_sha256,
        initial_host_backbone_sha256: initial_backbone,
        pool_weights_bps: pw_u16,
        host_tier,
        domain_ontology_qhash,
        recoupment_cap_units: input.recoupment_cap_units.unwrap_or(1_000_000),
        thermodynamic_and_effort_floor_per_unit: LeU128::from_u64(input.floor_per_unit.unwrap_or(10)),
        commons_maintenance_rate_per_unit: LeU128::from_u64(input.maintenance_rate_per_unit.unwrap_or(2)),
    })
    .map_err(|e| ForgeError::Remuneration(format!("{e:?}")))?;

    let session_id = sha256_tagged(b"synth-arena/session/v1\0", &input.compile_job.cartridge_sha256);
    let epoch = input.epoch.unwrap_or(1_800_000_000);
    let rate = LeU128::from_u64(input.rate_per_unit);
    let acct = ledger
        .record_commercial_invocation_at_epoch(session_id, 1, u_p64, u_q42, rate, epoch)
        .map_err(|e| ForgeError::Remuneration(format!("{e:?}")))?;
    let w = ContributionPoolWeights::new(
        input.pool_weights_bps[0], input.pool_weights_bps[1],
        input.pool_weights_bps[2], input.pool_weights_bps[3],
    )
    .map_err(|e| ForgeError::Remuneration(format!("{e:?}")))?;
    let receipt = sign_invocation_receipt_from_ledger(
        &ledger, &acct, &w, session_id, u_p64, u_q42, epoch, host_tier, issuer_sk,
    )
    .map_err(|e| ForgeError::Remuneration(format!("{e:?}")))?;
    let wire_bytes = encode_receipt_le(&receipt);
    let decoded = decode_receipt_le(&wire_bytes);
    verify_invocation_receipt_pinned(&decoded, pinned_vk, pinned_pk_digest)
        .map_err(|e| ForgeError::Remuneration(format!("node {} local verify failed: {e:?}", String::from_utf8_lossy(node_label))))?;
    Ok(NodeSettlementArtifact {
        u_p64,
        u_q42,
        total_fee: acct.total_fee,
        signing_digest: decoded.signing_digest(),
        wire_bytes,
    })
}

/// Runs the 5-gate verifier requiring both distinct Node A/B keys and external metering pins.
pub fn run_arena_with_nodes_and_pins(
    input: &ArenaInput,
    node_a_sk: &ExpandedSigningKey<MlDsa65>,
    node_a_vk: &MlDsaVerifyingKey<MlDsa65>,
    node_b_sk: &ExpandedSigningKey<MlDsa65>,
    node_b_vk: &MlDsaVerifyingKey<MlDsa65>,
    pinned_metering_pk_digests: &[[u8; 32]],
) -> Result<ArenaReport, ForgeError> {
    if encode_mldsa65_vk(node_a_vk) == encode_mldsa65_vk(node_b_vk) {
        return Err(ForgeError::InvalidConfig("cross-verification nodes must use distinct ML-DSA-65 keypairs".into()));
    }
    validate_external_pins(pinned_metering_pk_digests)?;
    run_arena_inner(input, node_a_sk, node_a_vk, node_b_sk, node_b_vk, pinned_metering_pk_digests)
}

/// Runs the 5-gate verifier with distinct Node A/B keys, deriving the metering pin from `node_a_vk`.
pub fn run_arena_with_nodes(
    input: &ArenaInput,
    node_a_sk: &ExpandedSigningKey<MlDsa65>,
    node_a_vk: &MlDsaVerifyingKey<MlDsa65>,
    node_b_sk: &ExpandedSigningKey<MlDsa65>,
    node_b_vk: &MlDsaVerifyingKey<MlDsa65>,
) -> Result<ArenaReport, ForgeError> {
    let verifier_pin = [issuer_pk_digest_of(node_a_vk)];
    run_arena_with_nodes_and_pins(input, node_a_sk, node_a_vk, node_b_sk, node_b_vk, &verifier_pin)
}

/// Rejects single-key execution because Gate 5 requires distinct Node A and Node B keypairs.
pub fn run_arena(
    input: &ArenaInput,
    issuer_sk: &ExpandedSigningKey<MlDsa65>,
    issuer_vk: &MlDsaVerifyingKey<MlDsa65>,
) -> Result<ArenaReport, ForgeError> {
    run_arena_with_nodes(input, issuer_sk, issuer_vk, issuer_sk, issuer_vk)
}

fn run_arena_inner(
    input: &ArenaInput,
    node_a_sk: &ExpandedSigningKey<MlDsa65>,
    node_a_vk: &MlDsaVerifyingKey<MlDsa65>,
    node_b_sk: &ExpandedSigningKey<MlDsa65>,
    node_b_vk: &MlDsaVerifyingKey<MlDsa65>,
    pinned_metering_pk_digests: &[[u8; 32]],
) -> Result<ArenaReport, ForgeError> {
    let g1 = eval_gate1_scorer_and_parity(input);
    let g2 = eval_gate2_dual_host_rule_parity(input);
    let g3 = eval_gate3_ethology_256_budget(input);
    let g4 = eval_gate4_anti_sub_and_abstention(input);

    let pk_a_digest = issuer_pk_digest_of(node_a_vk);
    let pk_b_digest = issuer_pk_digest_of(node_b_vk);
    let node_a = execute_independent_node(b"A", input, 0, node_a_sk, node_a_vk, &pk_a_digest)?;
    let node_b = execute_independent_node(b"B", input, input.peer_override_u_p64_delta, node_b_sk, node_b_vk, &pk_b_digest)?;

    let rx_b_on_a = decode_receipt_le(&node_b.wire_bytes);
    let rx_a_on_b = decode_receipt_le(&node_a.wire_bytes);
    verify_invocation_receipt_pinned(&rx_b_on_a, node_b_vk, &pk_b_digest)
        .map_err(|e| ForgeError::Remuneration(format!("Node A cross-verify of B failed: {e:?}")))?;
    verify_invocation_receipt_pinned(&rx_a_on_b, node_a_vk, &pk_a_digest)
        .map_err(|e| ForgeError::Remuneration(format!("Node B cross-verify of A failed: {e:?}")))?;

    let fields_match = receipts_economic_parity(&rx_a_on_b, &rx_b_on_a)
        && node_a.total_fee == node_b.total_fee && node_a.u_p64 == node_b.u_p64 && node_a.u_q42 == node_b.u_q42;
    let energy_res = verify_energy_attestation(input, pinned_metering_pk_digests);
    let g5_ok = fields_match && energy_res.is_ok();
    let g5 = GateOutcome {
        gate: ArenaGateId::Gate5DeterministicSettlementParity,
        passed: g5_ok,
        detail: if let Err(msg) = &energy_res {
            msg.clone()
        } else if g5_ok {
            let distinct = !ct_eq_32(&pk_a_digest, &pk_b_digest);
            format!("2-node ledger-bound {INVOCATION_RECEIPT_BYTES}B InvocationReceipt economic parity (distinct_keys={distinct}) + pinned energy attestation verified (forge_energy_mwh={})", input.compile_job.forge_energy_mwh)
        } else {
            "2-node InvocationReceipt economic field divergence detected across Node A and Node B".into()
        },
    };
    let gates = vec![g1, g2, g3, g4, g5];
    let all_gates_passed = gates.iter().all(|g| g.passed);
    let signed_manifest = if all_gates_passed && energy_res.is_ok() {
        let hdr = input.compile_job.to_manifest_header(pk_a_digest);
        let (signed_hdr, sig) = sign_p64_cartridge_manifest(hdr, node_a_sk, node_a_vk)
            .map_err(|e| ForgeError::Runtime(format!("{e:?}")))?;
        verify_p64_cartridge_manifest(&signed_hdr, &sig, node_a_vk, &pk_a_digest)
            .map_err(|e| ForgeError::Runtime(format!("{e:?}")))?;
        let header_bytes = encode_manifest_header_le(&signed_hdr);
        let pk_bytes = encode_mldsa65_vk(node_a_vk);
        let sig_digest = signed_hdr.signing_digest();
        Some(SignedManifestArtifact {
            cartridge_sha256_hex: encode_hex_lower(&signed_hdr.cartridge_sha256),
            issuer_pk_digest_hex: encode_hex_lower(&pk_a_digest),
            issuer_pk_hex: encode_hex_lower(&pk_bytes),
            signing_digest_hex: encode_hex_lower(&sig_digest),
            header_224_hex: encode_hex_lower(&header_bytes),
            mldsa65_sig_len: ML_DSA_65_SIG_LEN,
            mldsa65_sig_hex: encode_hex_lower(&sig),
            mldsa65_sig_blake3_hex: blake3_hex(&sig),
            verified: true,
        })
    } else {
        None
    };
    Ok(ArenaReport {
        gates, all_gates_passed, node_a_u_p64: node_a.u_p64, node_a_u_q42: node_a.u_q42,
        node_a_total_fee_u128_str: node_a.total_fee.to_u128().to_string(),
        node_a_receipt_bytes_len: node_a.wire_bytes.len(), node_b_receipt_bytes_len: node_b.wire_bytes.len(),
        node_a_receipt_sha256_hex: encode_hex_lower(&sha256_bytes(&node_a.wire_bytes)),
        node_b_receipt_sha256_hex: encode_hex_lower(&sha256_bytes(&node_b.wire_bytes)),
        node_a_receipt_digest_hex: encode_hex_lower(&node_a.signing_digest),
        node_b_receipt_digest_hex: encode_hex_lower(&node_b.signing_digest),
        signed_manifest,
    })
}

/// Derives distinct Node A/B keys from `master_seed` and verifies Gate 5 against external pins.
pub fn run_arena_with_seed_and_pins(
    input: &ArenaInput,
    mut master_seed: [u8; 32],
    pinned_metering_pk_digests: &[[u8; 32]],
) -> Result<ArenaReport, ForgeError> {
    if ct_eq_32(&master_seed, &[0u8; 32]) {
        return Err(ForgeError::InvalidConfig("arena master_seed must be non-zero".into()));
    }
    let pin_res = validate_external_pins(pinned_metering_pk_digests);
    if let Err(e) = pin_res {
        for b in &mut master_seed { *b = 0; }
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
        std::hint::black_box(&master_seed);
        return Err(e);
    }
    let master = qualia_vault::VaultMasterSeed::from_bytes(master_seed);
    let (sk_a, vk_a) = master.derive_mldsa65_keypair(qualia_vault::VaultBranch::EsgsAndCommons, 1, b"synth-p64-arena/node-a");
    let (sk_b, vk_b) = master.derive_mldsa65_keypair(qualia_vault::VaultBranch::EsgsAndCommons, 2, b"synth-p64-arena/node-b");
    for b in &mut master_seed { *b = 0; }
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
    std::hint::black_box(&master_seed);
    run_arena_with_nodes_and_pins(input, &sk_a, &vk_a, &sk_b, &vk_b, pinned_metering_pk_digests)
}

/// Derives distinct Node A/B keys and the verifier's own metering pin from `master_seed`.
pub fn run_arena_with_seed(input: &ArenaInput, mut master_seed: [u8; 32]) -> Result<ArenaReport, ForgeError> {
    if ct_eq_32(&master_seed, &[0u8; 32]) {
        return Err(ForgeError::InvalidConfig("arena master_seed must be non-zero".into()));
    }
    let master = qualia_vault::VaultMasterSeed::from_bytes(master_seed);
    let (sk_a, vk_a) = master.derive_mldsa65_keypair(qualia_vault::VaultBranch::EsgsAndCommons, 1, b"synth-p64-arena/node-a");
    let (sk_b, vk_b) = master.derive_mldsa65_keypair(qualia_vault::VaultBranch::EsgsAndCommons, 2, b"synth-p64-arena/node-b");
    let (_, vk_meter) = master.derive_mldsa65_keypair(qualia_vault::VaultBranch::EsgsAndCommons, 3, b"synth-p64-arena/metering-authority");
    for b in &mut master_seed { *b = 0; }
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
    std::hint::black_box(&master_seed);
    let verifier_pin = [issuer_pk_digest_of(&vk_meter)];
    run_arena_with_nodes_and_pins(input, &sk_a, &vk_a, &sk_b, &vk_b, &verifier_pin)
}

#[cfg(test)]
#[path = "arena_tests.rs"]
mod tests;
