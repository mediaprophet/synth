// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Stages A-D host-agnostic P64 forge bundle, dual Path C1/C2 compilation emitter,
//! multi-host re-targeting, and `qualia-p64-scorer` / `qualia-cli score-rollout` adapter.

use std::io::Write as _;
use std::process::{Command, Stdio};
use qualia_p64_remuneration::ComputeWeightTier;
use qualia_p64_runtime::{
    ActiveCue64, HostFamilyArch, P64CartridgeManifestHeader, P64ExecutionModality, SymbolicBusFrame,
    SymbolicFrameKind, MATRYOSHKA_LOD0_NOMINAL_BYTES, MATRYOSHKA_LOD3_NOMINAL_BYTES,
    P64_MANIFEST_MAGIC, P64_MANIFEST_VERSION,
};
use qualia_p64_scorer::{
    score_rollout, BiomechRange, DomainRuleSet, EmfSampleBps, RolloutInput, TrunkRuleSet,
    REASON_ANTI_SUB_SUBSTITUTION, REASON_FORBIDDEN_OWL_TYPING, REASON_INVALID_EVIDENCE_FLAG,
    REASON_MISSING_ABSTENTION, REASON_MISSING_PREFIX, REASON_MISSING_VIBE_BLOCK,
    REASON_SYNTAX_UNBALANCED,
};
use qualia_vault::{ct_eq_32, q_hash, NQuin};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use crate::{sha256_bytes, ForgeError};

pub const SCHEMA_SCORE_ROLLOUT: &str = "qualia.p64.rollout_score/v1";
const CARTRIDGE_SHA256_DOMAIN: &[u8] = b"p64-forge/cartridge-artifact/v2\0";
pub(crate) const EUCALYPTUS_TRAITS: [&str; 4] = [
    "PendulousFalcateLanceolate", "DoubleSidedAlphaCutoutTranslucency",
    "SmoothRibboningMottled", "GlaucousFinish",
];
// Note: qualia-p64-scorer matches forbidden_substitution_tokens as substrings, so
// word-boundary tokens ("pine", "pines", "fir") are checked via contains_marker_word
// to reject "pine"/"WhitePine" without false-positiving on "Alpine".
pub(crate) const BOTANICAL_FORBIDDEN_SUBS: [&str; 12] = [
    "conifer", "cone_tree", "cone-tree", "pinus", "pinaceae", "spruce", "cypress", "cedar",
    "humanoid", "mannequin", "46,XX", "46,XY",
];
pub(crate) const BOTANICAL_MIXED_HUMAN_SUBS: [&str; 10] = [
    "conifer", "cone_tree", "cone-tree", "pinus", "pinaceae", "spruce", "cypress", "cedar",
    "humanoid", "mannequin",
];
pub(crate) const WORD_BOUNDARY_CONIFER_SUBS: [&str; 3] = ["pine", "pines", "fir"];
pub(crate) const FAUNA_TRAITS: [&str; 1] = ["BipedalSaltatoryPentapedalWalk"];
pub(crate) const FAUNA_BIO_CLASSES: [&str; 1] = ["2n=16"];
pub(crate) const FAUNA_FORBIDDEN_SUBS: [&str; 4] = ["humanoid", "mannequin", "46,XX", "46,XY"];
const INVALID_EMF_SENTINEL: EmfSampleBps = EmfSampleBps {
    albedo_bps: 10_001, absorptivity_bps: 0, transmissivity_bps: 0,
};

/// Scorer-verified `10_000 bps` default VibeScript sample with `env:DraftScaffold` abstention.
pub const DEFAULT_VALID_VIBESCRIPT_SAMPLE: &str = "\
@prefix dcterms: <http://purl.org/dc/terms/> .
@prefix prov: <http://www.w3.org/ns/prov#> .
@prefix env: <https://ns.webcivics.net/qualia/environment#> .
@prefix flora: <https://ns.webcivics.net/biosphere/flora#> .
@prefix bio: <https://ns.webcivics.net/biosphere/biology#> .
@prefix lic: <https://ns.webcivics.net/license#> .

aura canopy_ambient {
    dcterms:title \"Alpine Ridge Canopy Ambient\"@en-AU ;
    prov:wasAttributedTo \"qualia://agent/synth-forge-v5\" ;
    env:maturityLevel env:DraftScaffold ;
    lic:usageFramework \"https://github.com/mediaprophet/license\" ;
    env:emfTensor [ 0.22, 0.68, 0.92, 0.04, 1520.0, 0.16, 4.10, 285.15 ] ;
    env:aabbMinYMm 0 ;
    env:terrainYMm 0 ;
    flora:taxon \"Eucalyptus pauciflora\" ;
    flora:leafMorphology flora:PendulousFalcateLanceolate ;
    flora:crownOpticalMode flora:DoubleSidedAlphaCutoutTranslucency ;
    flora:barkMorphology flora:SmoothRibboningMottled ;
    flora:surfaceFinish flora:GlaucousFinish ;
    bio:karyotype \"2n=22\" ;
    target_cohort_id: 0 ;
}
";

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HostArchTag { Qwen4HybridGdnMoe, Gemma4UnifiedMoe, Qwen35CompactVlm, QualiaMicroP64 }

impl HostArchTag {
    pub const fn to_runtime(self) -> HostFamilyArch {
        match self { Self::Qwen4HybridGdnMoe => HostFamilyArch::Qwen4HybridGdnMoe, Self::Gemma4UnifiedMoe => HostFamilyArch::Gemma4UnifiedMoe, Self::Qwen35CompactVlm => HostFamilyArch::Qwen35CompactVlm, Self::QualiaMicroP64 => HostFamilyArch::QualiaMicroP64 }
    }
    pub const fn from_runtime(arch: HostFamilyArch) -> Self {
        match arch { HostFamilyArch::Qwen4HybridGdnMoe => Self::Qwen4HybridGdnMoe, HostFamilyArch::Gemma4UnifiedMoe => Self::Gemma4UnifiedMoe, HostFamilyArch::Qwen35CompactVlm => Self::Qwen35CompactVlm, HostFamilyArch::QualiaMicroP64 => Self::QualiaMicroP64 }
    }
    pub fn from_cli_str(raw: &str) -> Result<Self, ForgeError> {
        match raw {
            "qwen4" | "qwen4-35b-a3b" | "qwen4-hybrid-gdn-moe" => Ok(Self::Qwen4HybridGdnMoe),
            "gemma4" | "gemma4-26b-a4b" | "gemma4-unified-moe" => Ok(Self::Gemma4UnifiedMoe),
            "qwen35" | "qwen35-0.8b-standalone" | "qwen35-compact-vlm" => Ok(Self::Qwen35CompactVlm),
            "micro" | "qualia-micro-p64" | "qualia-micro-p64-ethology" => Ok(Self::QualiaMicroP64),
            other => Err(ForgeError::InvalidConfig(format!("unknown --host `{other}` (expected qwen4|gemma4|qwen35|micro)"))),
        }
    }
    pub const fn compute_tier(self) -> ComputeWeightTier {
        match self { Self::Qwen4HybridGdnMoe | Self::Gemma4UnifiedMoe => ComputeWeightTier::Moe26b35bActive, Self::Qwen35CompactVlm => ComputeWeightTier::Compact08b2b, Self::QualiaMicroP64 => ComputeWeightTier::Micro100m500m }
    }
    pub const fn profile_id(self) -> &'static str {
        match self { Self::Qwen4HybridGdnMoe => "qwen4-35b-a3b", Self::Gemma4UnifiedMoe => "gemma4-26b-a4b", Self::Qwen35CompactVlm => "qwen35-0.8b-standalone", Self::QualiaMicroP64 => "qualia-micro-p64-ethology" }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompilePath { PathC1OLoRaStack, PathC2StandaloneMicroP64 }

mod tier_opt_serde {
    use qualia_p64_remuneration::ComputeWeightTier;
    use serde::{de, Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(v: &Option<ComputeWeightTier>, s: S) -> Result<S::Ok, S::Error> {
        match v { Some(t) => s.serialize_some(&t.as_u8()), None => s.serialize_none() }
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<ComputeWeightTier>, D::Error> {
        match Option::<u8>::deserialize(d)? {
            None => Ok(None),
            Some(u) => ComputeWeightTier::from_u8(u).map(Some).ok_or_else(|| de::Error::custom(format!("invalid tier {u}"))),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeDomainBundle {
    pub domain_uri: String, pub local_facts_q42_sha256: [u8; 32],
    pub local_rules_q42_sha256: [u8; 32], pub episodes_q42_sha256: [u8; 32],
    pub ontology_triple_count: u64, pub rule_count: u64, pub episode_count: u64,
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
            domain_uri: uri, local_facts_q42_sha256: sha256_bytes(facts_q42_bytes),
            local_rules_q42_sha256: sha256_bytes(rules_q42_bytes), episodes_q42_sha256: sha256_bytes(episodes_q42_bytes),
            ontology_triple_count, rule_count, episode_count,
        })
    }
    pub fn validate(&self) -> Result<(), ForgeError> {
        let z = [0u8; 32];
        if self.domain_uri.trim().is_empty() || ct_eq_32(&self.local_facts_q42_sha256, &z)
            || ct_eq_32(&self.local_rules_q42_sha256, &z) || ct_eq_32(&self.episodes_q42_sha256, &z)
        {
            return Err(ForgeError::InvalidConfig("ForgeDomainBundle contains empty URI or zero digest".into()));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeJobConfig {
    pub host_backbone_sha256: [u8; 32], pub lora_rank: u16, pub ortho_lambda_bps: u32,
    pub vocab_prune_bps: u32, pub matryoshka_lod_offsets: [u64; 4], pub forge_energy_mwh: u64,
    pub use_behavioural_micro_model: bool,
    #[serde(default, with = "tier_opt_serde")]
    pub compute_tier_override: Option<ComputeWeightTier>,
}

impl ForgeJobConfig {
    pub fn c1_default(host_backbone_sha256: [u8; 32]) -> Self {
        Self { host_backbone_sha256, lora_rank: 64, ortho_lambda_bps: 2_500, vocab_prune_bps: 0, matryoshka_lod_offsets: default_lod_offsets(), forge_energy_mwh: 420, use_behavioural_micro_model: false, compute_tier_override: None }
    }
    pub fn c2_default(use_behavioural_micro_model: bool) -> Self {
        Self { host_backbone_sha256: [0u8; 32], lora_rank: 16, ortho_lambda_bps: 0, vocab_prune_bps: 6_800, matryoshka_lod_offsets: default_lod_offsets(), forge_energy_mwh: 120, use_behavioural_micro_model, compute_tier_override: None }
    }
}

pub const fn default_lod_offsets() -> [u64; 4] {
    [MATRYOSHKA_LOD3_NOMINAL_BYTES, 48 * 1024 * 1024, 128 * 1024 * 1024, MATRYOSHKA_LOD0_NOMINAL_BYTES]
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeCompileJob {
    pub bundle: ForgeDomainBundle, pub compile_path: CompilePath, pub target_host: HostArchTag,
    pub modality_u8: u8, pub compute_tier_u8: u8, pub cartridge_sha256: [u8; 32],
    pub host_backbone_sha256: [u8; 32], pub matryoshka_lod_offsets: [u64; 4],
    pub vocab_prune_bps: u32, pub ortho_lambda_bps: u32, pub forge_energy_mwh: u64,
}

impl ForgeCompileJob {
    pub fn to_manifest_header(&self, issuer_pk_digest: [u8; 32]) -> P64CartridgeManifestHeader {
        let has_backbone = u8::from(!ct_eq_32(&self.host_backbone_sha256, &[0u8; 32]));
        P64CartridgeManifestHeader {
            magic: P64_MANIFEST_MAGIC, version: P64_MANIFEST_VERSION, modality: self.modality_u8,
            host_arch: self.target_host.to_runtime().as_u8(), has_host_backbone: has_backbone,
            active_param_tier: self.compute_tier_u8, flags: 0, reserved0: 0,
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
    pub primary_compile_path: CompilePath, pub bundle: ForgeDomainBundle,
    pub path_c1_job: Option<ForgeCompileJob>, pub path_c2_job: ForgeCompileJob,
    pub retarget_qwen4_to_gemma4: Option<RetargetedBundleResult>, pub stage_d_score: RolloutScoreResponse,
}

pub(crate) fn canonical_ethology_cue() -> ActiveCue64 {
    ActiveCue64 {
        source_entity_id: 1, valid_horizon_ms: 4_000, target_posture_id: 3, cue_flags: 1,
        acoustic_call_uri_hash: q_hash("qualia://call/forage"),
        locomotion_vector_q16: [65_536, 0, 16_384, 8_192], reserved: [0; 24],
    }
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
            if target_host == HostFamilyArch::QualiaMicroP64 { return Err(ForgeError::InvalidHostTransition("PathC1OLoRaStack cannot target QualiaMicroP64".into())); }
            if ct_eq_32(&config.host_backbone_sha256, &zero) { return Err(ForgeError::InvalidConfig("PathC1OLoRaStack requires non-zero host_backbone_sha256".into())); }
            if config.vocab_prune_bps != 0 { return Err(ForgeError::InvalidConfig("PathC1OLoRaStack requires vocab_prune_bps == 0".into())); }
            P64ExecutionModality::HostLoRaStack
        }
        CompilePath::PathC2StandaloneMicroP64 => {
            if !matches!(target_host, HostFamilyArch::QualiaMicroP64 | HostFamilyArch::Qwen35CompactVlm) { return Err(ForgeError::InvalidHostTransition("PathC2StandaloneMicroP64 requires QualiaMicroP64 or Qwen35CompactVlm".into())); }
            if !ct_eq_32(&config.host_backbone_sha256, &zero) { return Err(ForgeError::InvalidConfig("PathC2StandaloneMicroP64 must have zero host_backbone_sha256".into())); }
            if !(6_000..=7_500).contains(&config.vocab_prune_bps) { return Err(ForgeError::InvalidConfig("PathC2 vocab_prune_bps must lie in 6000..=7500".into())); }
            if config.use_behavioural_micro_model { P64ExecutionModality::BehaviouralMicroModel } else { P64ExecutionModality::StandaloneOntology }
        }
    };
    let tag = HostArchTag::from_runtime(target_host);
    let tier = match config.compute_tier_override {
        None => tag.compute_tier(),
        Some(t) if t == tag.compute_tier() || (target_host == HostFamilyArch::Qwen35CompactVlm && t == ComputeWeightTier::Mid4b12b) => t,
        Some(t) => return Err(ForgeError::InvalidConfig(format!("compute_tier_override {t:?} invalid for {tag:?}"))),
    };
    let mut h = Sha256::new();
    h.update(CARTRIDGE_SHA256_DOMAIN); h.update((bundle.domain_uri.len() as u64).to_le_bytes()); h.update(bundle.domain_uri.as_bytes());
    h.update(bundle.local_facts_q42_sha256); h.update(bundle.local_rules_q42_sha256); h.update(bundle.episodes_q42_sha256);
    h.update([modality.as_u8(), target_host.as_u8(), tier.as_u8()]); h.update(config.host_backbone_sha256);
    h.update(config.lora_rank.to_le_bytes()); h.update(config.vocab_prune_bps.to_le_bytes());
    let mut cartridge_sha256 = [0u8; 32]; cartridge_sha256.copy_from_slice(&h.finalize());
    Ok(ForgeCompileJob {
        bundle: bundle.clone(), compile_path: path, target_host: tag, modality_u8: modality.as_u8(),
        compute_tier_u8: tier.as_u8(), cartridge_sha256, host_backbone_sha256: config.host_backbone_sha256,
        matryoshka_lod_offsets: lod, vocab_prune_bps: config.vocab_prune_bps, ortho_lambda_bps: config.ortho_lambda_bps, forge_energy_mwh: config.forge_energy_mwh,
    })
}

pub fn retarget_bundle(
    bundle: &ForgeDomainBundle, from: HostFamilyArch, to: HostFamilyArch,
    new_host_backbone_sha256: [u8; 32], config: &ForgeJobConfig,
) -> Result<RetargetedBundleResult, ForgeError> {
    if from == to { return Err(ForgeError::InvalidHostTransition("source and target hosts must differ".into())); }
    if ct_eq_32(&new_host_backbone_sha256, &config.host_backbone_sha256) {
        return Err(ForgeError::InvalidHostTransition("new_host_backbone_sha256 must differ from source".into()));
    }
    let to_standalone = to == HostFamilyArch::QualiaMicroP64
        || (to == HostFamilyArch::Qwen35CompactVlm && ct_eq_32(&new_host_backbone_sha256, &[0u8; 32]));
    let path = if to_standalone { CompilePath::PathC2StandaloneMicroP64 } else { CompilePath::PathC1OLoRaStack };
    let mut next_cfg = config.clone();
    next_cfg.host_backbone_sha256 = new_host_backbone_sha256;
    if path == CompilePath::PathC1OLoRaStack { next_cfg.vocab_prune_bps = 0; }
    else if next_cfg.vocab_prune_bps == 0 { next_cfg.vocab_prune_bps = 6_800; }
    if next_cfg.compute_tier_override.is_some() { next_cfg.compute_tier_override = None; }
    let cloned_bundle = bundle.clone();
    let retargeted_job = emit_compile_job(&cloned_bundle, path, to, &next_cfg)?;
    let digests_bit_identical = ct_eq_32(&bundle.local_facts_q42_sha256, &retargeted_job.bundle.local_facts_q42_sha256)
        && ct_eq_32(&bundle.local_rules_q42_sha256, &retargeted_job.bundle.local_rules_q42_sha256)
        && ct_eq_32(&bundle.episodes_q42_sha256, &retargeted_job.bundle.episodes_q42_sha256);
    let nquin = NQuin {
        subject_id: q_hash(&bundle.domain_uri), predicate_id: q_hash("prov:wasDerivedFrom"),
        object_id: q_hash(HostArchTag::from_runtime(to).profile_id()),
        graph_context_id: q_hash("urn:qualia:graph:p64-retarget"), temporal_epoch: 1_766_700_000, flags_and_tier: 0x000F,
    };
    let frame = SymbolicBusFrame::new(nquin, bundle.local_rules_q42_sha256, canonical_ethology_cue(), from, to, SymbolicFrameKind::CompositeBundle);
    frame.validate().map_err(|e| ForgeError::Runtime(format!("{e:?}")))?;
    Ok(RetargetedBundleResult {
        source_host: HostArchTag::from_runtime(from), target_host: HostArchTag::from_runtime(to),
        bundle: cloned_bundle, retargeted_job, digests_bit_identical, symbolic_bus_frame_bytes: frame.to_le_bytes().to_vec(),
    })
}

pub(crate) fn contains_marker_word(text: &str, word: &str) -> bool {
    let (tb, wb) = (text.as_bytes(), word.as_bytes());
    if wb.len() > tb.len() { return false; }
    for i in 0..=(tb.len() - wb.len()) {
        if !tb[i..i + wb.len()].eq_ignore_ascii_case(wb) { continue; }
        let start_ok = i == 0 || !tb[i - 1].is_ascii_alphanumeric() || (tb[i - 1].is_ascii_lowercase() && tb[i].is_ascii_uppercase());
        let end = i + wb.len();
        let end_ok = end == tb.len() || !tb[end].is_ascii_alphanumeric() || (tb[end - 1].is_ascii_lowercase() && tb[end].is_ascii_uppercase());
        if start_ok && end_ok { return true; }
    }
    false
}

fn is_hex_color(b: &[u8], idx: usize) -> bool {
    let mut j = idx + 1;
    while j < b.len() && b[j].is_ascii_hexdigit() { j += 1; }
    matches!(j - (idx + 1), 3 | 4 | 6 | 8) && (j == b.len() || !(b[j].is_ascii_alphanumeric() || b[j] == b'_'))
}

fn lex_text(text: &str, mask_lits: bool) -> String {
    let (b, mut out, mut i, mut in_s, mut in_ts, mut esc, mut in_iri) = (text.as_bytes(), Vec::with_capacity(text.len()), 0usize, false, false, false, false);
    let push_lit = |o: &mut Vec<u8>, c: u8| o.push(if mask_lits { b' ' } else { c });
    while i < b.len() {
        let c = b[i];
        if in_ts {
            if esc { push_lit(&mut out, c); esc = false; }
            else if c == b'\\' { push_lit(&mut out, c); esc = true; }
            else if c == b'"' && b.get(i + 1) == Some(&b'"') && b.get(i + 2) == Some(&b'"') { for _ in 0..3 { push_lit(&mut out, b'"'); } in_ts = false; i += 3; continue; }
            else { push_lit(&mut out, c); }
            i += 1; continue;
        }
        if in_s { push_lit(&mut out, c); if esc { esc = false; } else if c == b'\\' { esc = true; } else if c == b'"' { in_s = false; } i += 1; continue; }
        if in_iri { push_lit(&mut out, c); if c == b'>' || c.is_ascii_whitespace() { in_iri = false; } i += 1; continue; }
        if c == b'/' && (i == 0 || b[i - 1] != b':') {
            if b.get(i + 1) == Some(&b'/') { while i < b.len() && b[i] != b'\n' { i += 1; } out.push(b' '); continue; }
            if b.get(i + 1) == Some(&b'*') {
                i += 2; let mut d = 1usize;
                while i < b.len() && d > 0 {
                    if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'*' { d += 1; i += 2; }
                    else if i + 1 < b.len() && b[i] == b'*' && b[i + 1] == b'/' { d -= 1; i += 2; } else { i += 1; }
                }
                out.push(b' '); continue;
            }
        }
        if c == b'#' && !is_hex_color(b, i) { while i < b.len() && b[i] != b'\n' { i += 1; } out.push(b' '); continue; }
        if c == b'"' && b.get(i + 1) == Some(&b'"') && b.get(i + 2) == Some(&b'"') { in_ts = true; for _ in 0..3 { push_lit(&mut out, b'"'); } i += 3; continue; }
        if c == b'"' { in_s = true; push_lit(&mut out, c); } else if c == b'<' { in_iri = true; push_lit(&mut out, c); } else { out.push(c); }
        i += 1;
    }
    String::from_utf8(out).unwrap_or_default()
}
/// Strips `//`, nested `/* */`, and `#` comments while preserving strings, `"""..."""`, `<...>` IRIs, `://`, and `#rgb`/`#rrggbb`.
pub(crate) fn strip_comments_keep_strings_iris(text: &str) -> String { lex_text(text, false) }
pub(crate) fn strip_prefix_lines(clean: &str) -> String {
    clean.lines().filter(|l| { let t = l.trim_start().to_ascii_lowercase(); !(t.starts_with("@prefix") || (t.starts_with("prefix") && t.as_bytes().get(6).is_some_and(u8::is_ascii_whitespace))) }).collect::<Vec<_>>().join("\n")
}

fn split_nonneg_decimal(raw: &str) -> Option<(&str, &str)> {
    let s = raw.trim();
    if s.is_empty() || s.starts_with('-') { return None; }
    let (i, f) = s.split_once('.').unwrap_or((s, ""));
    (!(i.is_empty() && f.is_empty()) && i.bytes().all(|b| b.is_ascii_digit()) && f.bytes().all(|b| b.is_ascii_digit())).then_some((i, f))
}

pub(crate) fn parse_unit_bps(raw: &str) -> Option<u32> {
    let (int_s, frac_s) = split_nonneg_decimal(raw)?;
    let int_v: u32 = if int_s.is_empty() { 0 } else { int_s.parse().ok()? };
    let fb = frac_s.as_bytes();
    let (mut frac_v, mut scale) = (0u32, 1_000u32);
    for &b in fb.iter().take(4) { frac_v += (b - b'0') as u32 * scale; scale /= 10; }
    if fb.get(4).is_some_and(|&d| d >= b'5') { frac_v += 1; }
    let bps = int_v.checked_mul(10_000)?.checked_add(frac_v)?;
    (bps <= 10_000).then_some(bps)
}

fn is_pos_decimal(raw: &str) -> bool {
    split_nonneg_decimal(raw).is_some_and(|(i, f)| i.bytes().any(|b| b != b'0') || f.bytes().any(|b| b != b'0'))
}

pub(crate) fn parse_emf_samples_from_text(text: &str) -> Vec<EmfSampleBps> {
    let masked_low = lex_text(text, true).to_ascii_lowercase();
    let (mut out, mut off, key) = (Vec::new(), 0usize, "env:emftensor");
    while let Some(rel) = masked_low[off..].find(key) {
        let (pos, end) = (off + rel, off + rel + key.len()); off = end;
        if (pos > 0 && matches!(masked_low.as_bytes()[pos - 1], b'a'..=b'z' | b'0'..=b'9' | b'_')) || masked_low.as_bytes().get(end).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_') { continue; }
        let after = &masked_low[end..];
        let Some(open) = after.find('[') else { out.push(INVALID_EMF_SENTINEL); break };
        let Some(close) = after[open + 1..].find(']') else { out.push(INVALID_EMF_SENTINEL); break };
        let nums: Vec<&str> = after[open + 1..open + 1 + close].split(',').map(str::trim).collect();
        let parsed = if nums.len() >= 8 {
            match (parse_unit_bps(nums[0]), parse_unit_bps(nums[1]), parse_unit_bps(nums[2]), parse_unit_bps(nums[3])) {
                (Some(a), Some(ab), Some(em), Some(tr)) if (1..=10_000).contains(&em) && nums[4..8].iter().all(|v| is_pos_decimal(v)) => EmfSampleBps { albedo_bps: a, absorptivity_bps: ab, transmissivity_bps: tr },
                _ => INVALID_EMF_SENTINEL,
            }
        } else { INVALID_EMF_SENTINEL };
        out.push(parsed); off = end + open + 1 + close + 1;
    }
    out
}

fn parse_i32_after_ci(masked_low: &str, key_low: &str) -> Option<i32> {
    let mut off = 0usize;
    while let Some(rel) = masked_low[off..].find(key_low) {
        let (pos, end) = (off + rel, off + rel + key_low.len()); off = end;
        if (pos > 0 && matches!(masked_low.as_bytes()[pos - 1], b'a'..=b'z' | b'0'..=b'9' | b'_')) || masked_low.as_bytes().get(end).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_') { continue; }
        let t = masked_low[end..].trim_start();
        let t = t.strip_prefix('=').or_else(|| t.strip_prefix(':')).unwrap_or(t).trim_start();
        let n_end = t.bytes().enumerate().position(|(i, b)| !(b.is_ascii_digit() || (i == 0 && b == b'-'))).unwrap_or(t.len());
        return (!t[..n_end].is_empty() && &t[..n_end] != "-").then(|| t[..n_end].parse::<i32>().ok()).flatten();
    }
    None
}

pub fn evaluate_rollout_deterministic(req: &RolloutScoreRequest) -> RolloutScoreResponse {
    let trunk = TrunkRuleSet::canonical_default(50);
    let (out_of_evidence, known_maturity) = match req.maturity.as_str() { "env:DraftScaffold" => (1u8, true), "env:ComputedVerified" | "env:HumanAttested" => (0u8, true), _ => (2u8, false) };
    let (clean, masked_low, dom_low) = (lex_text(&req.output_text, false), lex_text(&req.output_text, true).to_ascii_lowercase(), req.domain_uri.to_ascii_lowercase());
    let body_low = strip_prefix_lines(&clean).to_ascii_lowercase();
    let is_euca = ["eucalyptus", "myrtaceae", "corymbia", "angophora", "melaleuca", "snowgum", "snow_gum", "ncbitaxon_87675"].iter().any(|k| body_low.contains(k) || dom_low.contains(k)) || ["monaro-flora", "alpine-ridge", "eucalypt"].iter().any(|k| dom_low.contains(k));
    let is_macro = ["macropus", "kangaroo", "ethology", "ncbitaxon_9317", "bipedalsaltatorypentapedalwalk"].iter().any(|k| body_low.contains(k) || dom_low.contains(k));
    let cue = (is_macro || masked_low.contains("fauna:behaviouralmodel")).then(canonical_ethology_cue);
    let (mut req_traits, mut req_bio, mut forbid) = (Vec::new(), Vec::new(), Vec::new());
    if is_euca { req_traits.extend(EUCALYPTUS_TRAITS); req_bio.push("2n=22"); forbid.extend(BOTANICAL_FORBIDDEN_SUBS); }
    if is_macro { req_traits.extend(FAUNA_TRAITS); req_bio.push("2n=16"); for t in FAUNA_FORBIDDEN_SUBS { if !forbid.contains(&t) { forbid.push(t); } } }
    let (aabb_min_y_mm, terrain_y_mm) = match (parse_i32_after_ci(&masked_low, "env:aabbminymm"), parse_i32_after_ci(&masked_low, "env:terrainymm")) { (Some(a), Some(t)) => (a, t), _ => (1_000, 0) };
    let domain = DomainRuleSet { required_botanical_traits: &req_traits, required_bio_class_tokens: &req_bio, required_mother_tongue_tags: &["@en-AU"], forbidden_substitution_tokens: &forbid, out_of_evidence, biomech_range: BiomechRange { max_posture_id: 7, max_speed_q16: 131_072, max_turn_q16: 65_536, max_accel_q16: 32_768 } };
    let emf_samples = parse_emf_samples_from_text(&req.output_text);
    let rep = score_rollout(&trunk, &domain, &RolloutInput { text: &req.output_text, aabb_min_y_mm, terrain_y_mm, emf_samples: &emf_samples, cue: cue.as_ref() });
    let wb_sub = is_euca && WORD_BOUNDARY_CONIFER_SUBS.iter().any(|t| contains_marker_word(&clean, t));
    let syntax_valid = !rep.js_leak_rejected && (rep.reason_flags & (REASON_SYNTAX_UNBALANCED | REASON_MISSING_VIBE_BLOCK | REASON_MISSING_PREFIX | REASON_FORBIDDEN_OWL_TYPING)) == 0;
    let anti_substitution_ok = !wb_sub && !rep.js_leak_rejected && (rep.reason_flags & (REASON_ANTI_SUB_SUBSTITUTION | REASON_FORBIDDEN_OWL_TYPING)) == 0;
    let abstention_ok = known_maturity && (rep.reason_flags & (REASON_MISSING_ABSTENTION | REASON_INVALID_EVIDENCE_FLAG)) == 0 && !(req.maturity == "env:DraftScaffold" && req.claims_human_attested);
    let passed = rep.passed && !wb_sub && req.shacl_valid && abstention_ok;
    RolloutScoreResponse { schema: SCHEMA_SCORE_ROLLOUT.to_owned(), domain_uri: req.domain_uri.clone(), host_profile: req.host_profile.clone(), syntax_valid, shacl_valid: req.shacl_valid, anti_substitution_ok, abstention_ok, passed, score_bps: if passed { rep.total_bps } else { 0 }, u_p64: req.u_p64, u_q42: req.u_q42 }
}

pub fn score_rollout_via_cli(cli_bin: &str, req: &RolloutScoreRequest) -> Result<RolloutScoreResponse, ForgeError> {
    let payload = serde_json::to_string(req).map_err(|e| ForgeError::InvalidJson(e.to_string()))?;
    let mut child = Command::new(cli_bin).args(["score-rollout", "--stdin-json"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().map_err(|e| ForgeError::RolloutCli(format!("spawn `{cli_bin}` failed: {e}")))?;
    if let Some(mut stdin) = child.stdin.take() { stdin.write_all(payload.as_bytes()).map_err(|e| ForgeError::RolloutCli(e.to_string()))?; }
    let out = child.wait_with_output().map_err(|e| ForgeError::RolloutCli(e.to_string()))?;
    if !out.status.success() { return Err(ForgeError::RolloutCli(String::from_utf8_lossy(&out.stderr).trim().to_owned())); }
    let parsed: RolloutScoreResponse = serde_json::from_slice(&out.stdout).map_err(|e| ForgeError::InvalidJson(e.to_string()))?;
    if parsed.schema != SCHEMA_SCORE_ROLLOUT { return Err(ForgeError::RolloutCli(format!("unexpected schema: {}", parsed.schema))); }
    if parsed.score_bps > 10_000 || parsed.passed != (parsed.score_bps == 10_000) { return Err(ForgeError::RolloutCli(format!("inconsistent rollout verdict: passed={} score_bps={}", parsed.passed, parsed.score_bps))); }
    Ok(parsed)
}

pub fn run_forge(
    bundle: &ForgeDomainBundle, target_host: HostFamilyArch, host_backbone_sha256: [u8; 32],
    retarget_gemma4_sha256: Option<[u8; 32]>, sample_output_text: &str,
) -> Result<ForgePipelineOutput, ForgeError> {
    let is_micro = target_host == HostFamilyArch::QualiaMicroP64;
    let is_qwen35_standalone = target_host == HostFamilyArch::Qwen35CompactVlm && ct_eq_32(&host_backbone_sha256, &[0u8; 32]);
    let c2_cfg = ForgeJobConfig::c2_default(true);
    let path_c2_job = emit_compile_job(bundle, CompilePath::PathC2StandaloneMicroP64, if is_qwen35_standalone { target_host } else { HostFamilyArch::QualiaMicroP64 }, &c2_cfg)?;
    let (primary_compile_path, path_c1_job, retarget_cfg) = if is_micro || is_qwen35_standalone {
        if is_micro && !ct_eq_32(&host_backbone_sha256, &[0u8; 32]) {
            return Err(ForgeError::InvalidConfig("QualiaMicroP64 (Path C2) must have zero host_backbone_sha256".into()));
        }
        (CompilePath::PathC2StandaloneMicroP64, None, c2_cfg)
    } else {
        let c1_cfg = ForgeJobConfig::c1_default(host_backbone_sha256);
        let c1_job = emit_compile_job(bundle, CompilePath::PathC1OLoRaStack, target_host, &c1_cfg)?;
        (CompilePath::PathC1OLoRaStack, Some(c1_job), c1_cfg)
    };
    let retarget_qwen4_to_gemma4 = match retarget_gemma4_sha256 {
        Some(g4_sha) => Some(retarget_bundle(bundle, target_host, HostFamilyArch::Gemma4UnifiedMoe, g4_sha, &retarget_cfg)?),
        None => None,
    };
    let host_profile = HostArchTag::from_runtime(target_host).profile_id().to_owned();
    let stage_d_score = evaluate_rollout_deterministic(&RolloutScoreRequest {
        domain_uri: bundle.domain_uri.clone(), host_profile, output_text: sample_output_text.to_owned(),
        maturity: "env:DraftScaffold".to_owned(), shacl_valid: true, claims_human_attested: false, u_p64: 160, u_q42: 48,
    });
    Ok(ForgePipelineOutput { primary_compile_path, bundle: bundle.clone(), path_c1_job, path_c2_job, retarget_qwen4_to_gemma4, stage_d_score })
}
