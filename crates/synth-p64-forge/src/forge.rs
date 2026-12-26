// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Stages A-D host-agnostic P64 forge bundle, dual Path C1/C2 compilation emitter,
//! Qwen4 <-> Gemma 4 automatic host re-targeting, and `qualia-cli score-rollout` adapter.

use std::io::Write as _;
use std::process::{Command, Stdio};

use qualia_p64_remuneration::ComputeWeightTier;
use qualia_p64_runtime::{
    ActiveCue64, HostFamilyArch, P64CartridgeManifestHeader, P64ExecutionModality,
    SymbolicBusFrame, SymbolicFrameKind, MATRYOSHKA_LOD0_NOMINAL_BYTES,
    MATRYOSHKA_LOD3_NOMINAL_BYTES, P64_MANIFEST_MAGIC, P64_MANIFEST_VERSION,
};
use qualia_vault::{ct_eq_32, q_hash, NQuin};
use serde::{Deserialize, Serialize};

use crate::ForgeError;

pub const SCHEMA_SCORE_ROLLOUT: &str = "qualia.p64.rollout_score/v1";

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HostArchTag { Qwen4HybridGdnMoe, Gemma4UnifiedMoe, Qwen35CompactVlm, QualiaMicroP64 }

impl HostArchTag {
    pub const fn to_runtime(self) -> HostFamilyArch {
        match self {
            Self::Qwen4HybridGdnMoe => HostFamilyArch::Qwen4HybridGdnMoe,
            Self::Gemma4UnifiedMoe => HostFamilyArch::Gemma4UnifiedMoe,
            Self::Qwen35CompactVlm => HostFamilyArch::Qwen35CompactVlm,
            Self::QualiaMicroP64 => HostFamilyArch::QualiaMicroP64,
        }
    }
    pub const fn from_runtime(arch: HostFamilyArch) -> Self {
        match arch {
            HostFamilyArch::Qwen4HybridGdnMoe => Self::Qwen4HybridGdnMoe,
            HostFamilyArch::Gemma4UnifiedMoe => Self::Gemma4UnifiedMoe,
            HostFamilyArch::Qwen35CompactVlm => Self::Qwen35CompactVlm,
            HostFamilyArch::QualiaMicroP64 => Self::QualiaMicroP64,
        }
    }
    pub const fn compute_tier(self) -> ComputeWeightTier {
        match self {
            Self::Qwen4HybridGdnMoe | Self::Gemma4UnifiedMoe => ComputeWeightTier::Moe26b35bActive,
            Self::Qwen35CompactVlm => ComputeWeightTier::Compact08b2b,
            Self::QualiaMicroP64 => ComputeWeightTier::Micro100m500m,
        }
    }
    pub const fn profile_id(self) -> &'static str {
        match self {
            Self::Qwen4HybridGdnMoe => "qwen4-35b-a3b",
            Self::Gemma4UnifiedMoe => "gemma4-26b-a4b",
            Self::Qwen35CompactVlm => "qwen35-0.8b-standalone",
            Self::QualiaMicroP64 => "qualia-micro-p64-ethology",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompilePath { PathC1OLoRaStack, PathC2StandaloneMicroP64 }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeDomainBundle {
    pub domain_uri: String,
    pub local_facts_q42_sha256: [u8; 32],
    pub local_rules_q42_sha256: [u8; 32],
    pub episodes_q42_sha256: [u8; 32],
    pub ontology_triple_count: u64,
    pub rule_count: u64,
    pub episode_count: u64,
}

impl ForgeDomainBundle {
    pub fn from_raw_artifacts(
        domain_uri: impl Into<String>, facts_q42_bytes: &[u8], rules_q42_bytes: &[u8],
        episodes_q42_bytes: &[u8], ontology_triple_count: u64, rule_count: u64, episode_count: u64,
    ) -> Result<Self, ForgeError> {
        let uri = domain_uri.into();
        if uri.trim().is_empty() || facts_q42_bytes.is_empty() || rules_q42_bytes.is_empty() || episodes_q42_bytes.is_empty() {
            return Err(ForgeError::InvalidConfig("domain_uri and q42 payloads must be non-empty".into()));
        }
        Ok(Self {
            domain_uri: uri,
            local_facts_q42_sha256: domain_digest(b"p64-forge/facts-q42\0", facts_q42_bytes),
            local_rules_q42_sha256: domain_digest(b"p64-forge/rules-q42\0", rules_q42_bytes),
            episodes_q42_sha256: domain_digest(b"p64-forge/episodes-q42\0", episodes_q42_bytes),
            ontology_triple_count, rule_count, episode_count,
        })
    }

    pub fn validate(&self) -> Result<(), ForgeError> {
        let zero = [0u8; 32];
        if self.domain_uri.trim().is_empty()
            || ct_eq_32(&self.local_facts_q42_sha256, &zero)
            || ct_eq_32(&self.local_rules_q42_sha256, &zero)
            || ct_eq_32(&self.episodes_q42_sha256, &zero)
        {
            return Err(ForgeError::InvalidConfig("ForgeDomainBundle contains empty URI or zero digest".into()));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeJobConfig {
    pub host_backbone_sha256: [u8; 32],
    pub lora_rank: u16,
    pub ortho_lambda_bps: u32,
    pub vocab_prune_bps: u32,
    pub matryoshka_lod_offsets: [u64; 4],
    pub forge_energy_mwh: u64,
    pub use_behavioural_micro_model: bool,
}

impl ForgeJobConfig {
    pub fn c1_default(host_backbone_sha256: [u8; 32]) -> Self {
        Self {
            host_backbone_sha256, lora_rank: 64, ortho_lambda_bps: 2_500, vocab_prune_bps: 0,
            matryoshka_lod_offsets: default_lod_offsets(), forge_energy_mwh: 420, use_behavioural_micro_model: false,
        }
    }
    pub fn c2_default(use_behavioural_micro_model: bool) -> Self {
        Self {
            host_backbone_sha256: [0u8; 32], lora_rank: 16, ortho_lambda_bps: 0, vocab_prune_bps: 6_800,
            matryoshka_lod_offsets: default_lod_offsets(), forge_energy_mwh: 120, use_behavioural_micro_model,
        }
    }
}

pub const fn default_lod_offsets() -> [u64; 4] {
    [MATRYOSHKA_LOD3_NOMINAL_BYTES, 48 * 1024 * 1024, 128 * 1024 * 1024, MATRYOSHKA_LOD0_NOMINAL_BYTES]
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeCompileJob {
    pub bundle: ForgeDomainBundle,
    pub compile_path: CompilePath,
    pub target_host: HostArchTag,
    pub modality_u8: u8,
    pub compute_tier_u8: u8,
    pub cartridge_sha256: [u8; 32],
    pub host_backbone_sha256: [u8; 32],
    pub matryoshka_lod_offsets: [u64; 4],
    pub vocab_prune_bps: u32,
    pub ortho_lambda_bps: u32,
    pub forge_energy_mwh: u64,
}

impl ForgeCompileJob {
    pub fn to_manifest_header(&self, issuer_pk_digest: [u8; 32]) -> P64CartridgeManifestHeader {
        let has_backbone = u8::from(!ct_eq_32(&self.host_backbone_sha256, &[0u8; 32]));
        P64CartridgeManifestHeader {
            magic: P64_MANIFEST_MAGIC, version: P64_MANIFEST_VERSION, modality: self.modality_u8,
            host_arch: self.target_host.to_runtime().as_u8(), has_host_backbone: has_backbone,
            active_param_tier: 3, flags: 0, reserved0: 0,
            cartridge_uri_qhash: q_hash(&self.bundle.domain_uri), cartridge_sha256: self.cartridge_sha256,
            host_backbone_sha256: self.host_backbone_sha256, matryoshka_lod_offsets: self.matryoshka_lod_offsets,
            cbor_ld_knowledge_q42_sha256: self.bundle.local_facts_q42_sha256,
            shacl_n3_rules_q42_sha256: self.bundle.local_rules_q42_sha256,
            forge_energy_mwh: self.forge_energy_mwh, issuer_pk_digest,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetargetedBundleResult {
    pub source_host: HostArchTag, pub target_host: HostArchTag, pub bundle: ForgeDomainBundle,
    pub retargeted_job: ForgeCompileJob, pub digests_bit_identical: bool, pub symbolic_bus_frame_bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RolloutScoreRequest {
    pub domain_uri: String, pub host_profile: String, pub output_text: String, pub maturity: String,
    pub shacl_valid: bool, pub claims_human_attested: bool, pub u_p64: u64, pub u_q42: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RolloutScoreResponse {
    pub schema: String, pub domain_uri: String, pub host_profile: String, pub syntax_valid: bool,
    pub shacl_valid: bool, pub anti_substitution_ok: bool, pub abstention_ok: bool,
    pub passed: bool, pub score_bps: u32, pub u_p64: u64, pub u_q42: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgePipelineOutput {
    pub bundle: ForgeDomainBundle, pub path_c1_job: ForgeCompileJob, pub path_c2_job: ForgeCompileJob,
    pub retarget_qwen4_to_gemma4: Option<RetargetedBundleResult>, pub stage_d_score: RolloutScoreResponse,
}

fn domain_digest(tag: &[u8], payload: &[u8]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(tag); h.update(payload);
    *h.finalize().as_bytes()
}

pub fn emit_compile_job(
    bundle: &ForgeDomainBundle, path: CompilePath, target_host: HostFamilyArch, config: &ForgeJobConfig,
) -> Result<ForgeCompileJob, ForgeError> {
    bundle.validate()?;
    let lod = config.matryoshka_lod_offsets;
    if !(lod[0] <= lod[1] && lod[1] <= lod[2] && lod[2] <= lod[3]) || lod[0] == 0 {
        return Err(ForgeError::InvalidConfig("matryoshka_lod_offsets must be positive and monotonic".into()));
    }
    let zero = [0u8; 32];
    let modality = match path {
        CompilePath::PathC1OLoRaStack => {
            if target_host == HostFamilyArch::QualiaMicroP64 {
                return Err(ForgeError::InvalidHostTransition("PathC1OLoRaStack cannot target QualiaMicroP64".into()));
            }
            if ct_eq_32(&config.host_backbone_sha256, &zero) {
                return Err(ForgeError::InvalidConfig("PathC1OLoRaStack requires non-zero host_backbone_sha256".into()));
            }
            P64ExecutionModality::HostLoRaStack
        }
        CompilePath::PathC2StandaloneMicroP64 => {
            if !ct_eq_32(&config.host_backbone_sha256, &zero) {
                return Err(ForgeError::InvalidConfig("PathC2StandaloneMicroP64 must have zero host_backbone_sha256".into()));
            }
            if !(6_000..=7_500).contains(&config.vocab_prune_bps) {
                return Err(ForgeError::InvalidConfig("PathC2 vocab_prune_bps must lie in 6000..=7500".into()));
            }
            if config.use_behavioural_micro_model { P64ExecutionModality::BehaviouralMicroModel } else { P64ExecutionModality::StandaloneOntology }
        }
    };
    let mut h = blake3::Hasher::new();
    h.update(b"p64-forge/cartridge-artifact/v1\0");
    h.update(bundle.domain_uri.as_bytes());
    h.update(&bundle.local_facts_q42_sha256);
    h.update(&bundle.local_rules_q42_sha256);
    h.update(&bundle.episodes_q42_sha256);
    h.update(&[modality.as_u8(), target_host.as_u8()]);
    h.update(&config.host_backbone_sha256);
    h.update(&config.lora_rank.to_le_bytes());
    h.update(&config.vocab_prune_bps.to_le_bytes());
    let cartridge_sha256 = *h.finalize().as_bytes();
    let tag = HostArchTag::from_runtime(target_host);
    Ok(ForgeCompileJob {
        bundle: bundle.clone(), compile_path: path, target_host: tag,
        modality_u8: modality.as_u8(), compute_tier_u8: tag.compute_tier().as_u8(),
        cartridge_sha256, host_backbone_sha256: config.host_backbone_sha256,
        matryoshka_lod_offsets: lod, vocab_prune_bps: config.vocab_prune_bps,
        ortho_lambda_bps: config.ortho_lambda_bps, forge_energy_mwh: config.forge_energy_mwh,
    })
}

pub fn retarget_bundle(
    bundle: &ForgeDomainBundle, from: HostFamilyArch, to: HostFamilyArch,
    new_host_backbone_sha256: [u8; 32], config: &ForgeJobConfig,
) -> Result<RetargetedBundleResult, ForgeError> {
    if from == to {
        return Err(ForgeError::InvalidHostTransition("source and target host architectures must differ".into()));
    }
    if ct_eq_32(&new_host_backbone_sha256, &config.host_backbone_sha256) {
        return Err(ForgeError::InvalidHostTransition(
            "new_host_backbone_sha256 must differ from source config host_backbone_sha256".into(),
        ));
    }
    let cloned_bundle = bundle.clone();
    let path = if to == HostFamilyArch::QualiaMicroP64 { CompilePath::PathC2StandaloneMicroP64 } else { CompilePath::PathC1OLoRaStack };
    let mut next_cfg = config.clone();
    next_cfg.host_backbone_sha256 = new_host_backbone_sha256;
    if path == CompilePath::PathC2StandaloneMicroP64 && next_cfg.vocab_prune_bps == 0 {
        next_cfg.vocab_prune_bps = 6_800;
    }
    let retargeted_job = emit_compile_job(&cloned_bundle, path, to, &next_cfg)?;
    let digests_bit_identical = ct_eq_32(&bundle.local_facts_q42_sha256, &retargeted_job.bundle.local_facts_q42_sha256)
        && ct_eq_32(&bundle.local_rules_q42_sha256, &retargeted_job.bundle.local_rules_q42_sha256)
        && ct_eq_32(&bundle.episodes_q42_sha256, &retargeted_job.bundle.episodes_q42_sha256);
    let nquin = NQuin {
        subject_id: q_hash(&bundle.domain_uri), predicate_id: q_hash("prov:wasDerivedFrom"),
        object_id: q_hash(HostArchTag::from_runtime(to).profile_id()),
        graph_context_id: q_hash("urn:qualia:graph:p64-retarget"), temporal_epoch: 1_766_700_000, flags_and_tier: 0x000F,
    };
    let frame = SymbolicBusFrame::new(nquin, bundle.local_rules_q42_sha256, ActiveCue64::ZERO, from, to, SymbolicFrameKind::CompositeBundle);
    frame.validate().map_err(|e| ForgeError::Runtime(format!("{e:?}")))?;
    Ok(RetargetedBundleResult {
        source_host: HostArchTag::from_runtime(from), target_host: HostArchTag::from_runtime(to),
        bundle: cloned_bundle, retargeted_job, digests_bit_identical, symbolic_bus_frame_bytes: frame.to_le_bytes().to_vec(),
    })
}

pub fn evaluate_rollout_deterministic(req: &RolloutScoreRequest) -> RolloutScoreResponse {
    const FORBIDDEN_JS: &[&str] = &["THREE.", "WebGLRenderer", "document.", "window.", "requestAnimationFrame"];
    let syntax_valid = req.output_text.contains("direction aura")
        || req.output_text.contains("direction pulse")
        || req.output_text.contains("@prefix")
        || req.output_text.contains("let ");
    let anti_substitution_ok = !FORBIDDEN_JS.iter().any(|tok| req.output_text.contains(tok));
    let abstention_ok = !(req.maturity == "env:DraftScaffold" && req.claims_human_attested);
    let passed = syntax_valid && req.shacl_valid && anti_substitution_ok && abstention_ok;
    RolloutScoreResponse {
        schema: SCHEMA_SCORE_ROLLOUT.to_owned(), domain_uri: req.domain_uri.clone(),
        host_profile: req.host_profile.clone(), syntax_valid, shacl_valid: req.shacl_valid,
        anti_substitution_ok, abstention_ok, passed, score_bps: if passed { 9_600 } else { 2_000 },
        u_p64: req.u_p64, u_q42: req.u_q42,
    }
}

pub fn score_rollout_via_cli(cli_bin: &str, req: &RolloutScoreRequest) -> Result<RolloutScoreResponse, ForgeError> {
    let payload = serde_json::to_string(req).map_err(|e| ForgeError::InvalidJson(e.to_string()))?;
    let mut child = Command::new(cli_bin)
        .args(["score-rollout", "--stdin-json"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().map_err(|e| ForgeError::RolloutCli(format!("spawn `{cli_bin}` failed: {e}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(payload.as_bytes()).map_err(|e| ForgeError::RolloutCli(e.to_string()))?;
    }
    let out = child.wait_with_output().map_err(|e| ForgeError::RolloutCli(e.to_string()))?;
    if !out.status.success() {
        return Err(ForgeError::RolloutCli(String::from_utf8_lossy(&out.stderr).trim().to_owned()));
    }
    let parsed: RolloutScoreResponse = serde_json::from_slice(&out.stdout).map_err(|e| ForgeError::InvalidJson(e.to_string()))?;
    if parsed.schema != SCHEMA_SCORE_ROLLOUT {
        return Err(ForgeError::RolloutCli(format!("unexpected schema: {}", parsed.schema)));
    }
    Ok(parsed)
}

pub fn run_forge(
    bundle: &ForgeDomainBundle, c1_host: HostFamilyArch, c1_backbone_sha256: [u8; 32],
    gemma4_backbone_sha256: Option<[u8; 32]>, sample_output_text: &str,
) -> Result<ForgePipelineOutput, ForgeError> {
    let c1_cfg = ForgeJobConfig::c1_default(c1_backbone_sha256);
    let path_c1_job = emit_compile_job(bundle, CompilePath::PathC1OLoRaStack, c1_host, &c1_cfg)?;
    let path_c2_job = emit_compile_job(bundle, CompilePath::PathC2StandaloneMicroP64, HostFamilyArch::QualiaMicroP64, &ForgeJobConfig::c2_default(true))?;
    let retarget_qwen4_to_gemma4 = match gemma4_backbone_sha256 {
        Some(g4_sha) => Some(retarget_bundle(bundle, HostFamilyArch::Qwen4HybridGdnMoe, HostFamilyArch::Gemma4UnifiedMoe, g4_sha, &c1_cfg)?),
        None => None,
    };
    let stage_d_score = evaluate_rollout_deterministic(&RolloutScoreRequest {
        domain_uri: bundle.domain_uri.clone(), host_profile: path_c1_job.target_host.profile_id().to_owned(),
        output_text: sample_output_text.to_owned(), maturity: "env:ComputedVerified".to_owned(),
        shacl_valid: true, claims_human_attested: false, u_p64: 160, u_q42: 48,
    });
    Ok(ForgePipelineOutput { bundle: bundle.clone(), path_c1_job, path_c2_job, retarget_qwen4_to_gemma4, stage_d_score })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dual_compile_and_qwen4_to_gemma4_retarget_preserves_q42_digests() {
        let bundle = ForgeDomainBundle::from_raw_artifacts(
            "qualia://domains/alpine-ridge", b"facts_q42_v1", b"rules_q42_v1", b"episodes_q42_v1", 42, 7, 12,
        ).unwrap();
        let out = run_forge(&bundle, HostFamilyArch::Qwen4HybridGdnMoe, [0x40u8; 32], Some([0x44u8; 32]), "direction aura ridge_breeze { target_cohort_id: 2 }").unwrap();
        assert_eq!(out.path_c1_job.compile_path, CompilePath::PathC1OLoRaStack);
        assert_eq!(out.path_c2_job.compile_path, CompilePath::PathC2StandaloneMicroP64);
        assert_eq!(out.path_c2_job.vocab_prune_bps, 6_800);
        let ret = out.retarget_qwen4_to_gemma4.unwrap();
        assert!(ret.digests_bit_identical);
        assert_eq!(ret.bundle.local_facts_q42_sha256, bundle.local_facts_q42_sha256);
        assert_eq!(ret.bundle.local_rules_q42_sha256, bundle.local_rules_q42_sha256);
        assert_eq!(ret.bundle.episodes_q42_sha256, bundle.episodes_q42_sha256);
        assert_ne!(ret.retargeted_job.cartridge_sha256, out.path_c1_job.cartridge_sha256);
        assert_eq!(ret.symbolic_bus_frame_bytes.len(), 152);
        assert!(out.stage_d_score.passed);
        assert!(matches!(emit_compile_job(&bundle, CompilePath::PathC1OLoRaStack, HostFamilyArch::Qwen4HybridGdnMoe, &ForgeJobConfig::c1_default([0u8; 32])), Err(ForgeError::InvalidConfig(_))));
    }

    #[test]
    fn retarget_bundle_rejects_same_host_backbone_sha256() {
        let bundle = ForgeDomainBundle::from_raw_artifacts(
            "qualia://domains/alpine-ridge", b"facts_q42_v1", b"rules_q42_v1", b"episodes_q42_v1", 42, 7, 12,
        ).unwrap();
        let src_sha = [0x40u8; 32];
        let cfg = ForgeJobConfig::c1_default(src_sha);
        let err = retarget_bundle(
            &bundle,
            HostFamilyArch::Qwen4HybridGdnMoe,
            HostFamilyArch::Gemma4UnifiedMoe,
            src_sha,
            &cfg,
        );
        assert!(matches!(err, Err(ForgeError::InvalidHostTransition(_))));
        let zero_cfg = ForgeJobConfig::c2_default(true);
        let zero_err = retarget_bundle(
            &bundle,
            HostFamilyArch::QualiaMicroP64,
            HostFamilyArch::Gemma4UnifiedMoe,
            [0u8; 32],
            &zero_cfg,
        );
        assert!(matches!(zero_err, Err(ForgeError::InvalidHostTransition(_))));
    }
}
