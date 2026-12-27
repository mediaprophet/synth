// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Zero-unsafe wire codecs for 224-byte `P64CartridgeManifestHeader` and 3,496-byte
//! `P64InvocationReceipt`, plus real `qualia-p64-scorer`, 4-view parity, 256-entity
//! ethology budget, and anti-substitution gate evaluators.

use std::time::Instant;
use qualia_p64_remuneration::{ComputeWeightTier, P64InvocationReceipt};
use qualia_p64_runtime::{
    q15_to_f16_bits, q_hash, ActiveCue64, BiomechanicalLimits, EthologyMobScheduler,
    HostFamilyArch, InstanceState64, P64CartridgeManifestHeader, P64ExecutionModality,
    SymbolicBusFrame, P64_MANIFEST_HEADER_BYTES, P64_MANIFEST_MAGIC,
    P64_MANIFEST_VERSION,
};
use qualia_p64_scorer::{
    score_rollout, BiomechRange, DomainRuleSet, EmfSampleBps, RolloutInput, RolloutScoreReport,
    TrunkRuleSet, REASON_ANTI_SUB_SUBSTITUTION, REASON_FORBIDDEN_OWL_TYPING,
};
use qualia_vault::{ct_eq_32, LeU128, ML_DSA_65_SIG_LEN};
use synth_transpile::{
    normalize_scene_ir, run_4_view_parity_gate, validate_anti_substitution, EpistemicMaturity,
    SceneIrDocument, SceneIrNode,
};
use crate::arena::{ArenaGateId, ArenaInput, GateOutcome};
use crate::forge::{
    canonical_ethology_cue, contains_marker_word, parse_emf_samples_from_text, retarget_bundle,
    strip_comments_keep_strings_iris, strip_prefix_lines, ForgeJobConfig, HostArchTag,
    BOTANICAL_FORBIDDEN_SUBS, BOTANICAL_MIXED_HUMAN_SUBS, EUCALYPTUS_TRAITS, FAUNA_BIO_CLASSES,
    FAUNA_FORBIDDEN_SUBS, FAUNA_TRAITS, WORD_BOUNDARY_CONIFER_SUBS,
};
use crate::sha256_tagged;

pub const INVOCATION_RECEIPT_BYTES: usize = 3_496;
pub const ETHOLOGY_ENTITY_COUNT: usize = 256;
pub const ETHOLOGY_FRAME_BUDGET_US: u128 = 16_667;
const EXPECTED_125_TICKS_US: u64 = 2_083_333;

#[inline]
pub fn gate(id: ArenaGateId, passed: bool, detail: impl Into<String>) -> GateOutcome {
    GateOutcome { gate: id, passed, detail: detail.into() }
}

/// Serializes a 224-byte `P64CartridgeManifestHeader` in canonical little-endian byte order.
pub fn encode_manifest_header_le(h: &P64CartridgeManifestHeader) -> [u8; P64_MANIFEST_HEADER_BYTES] {
    let mut o = [0u8; P64_MANIFEST_HEADER_BYTES];
    o[0..4].copy_from_slice(&h.magic); o[4..6].copy_from_slice(&h.version.to_le_bytes());
    o[6] = h.modality; o[7] = h.host_arch; o[8] = h.has_host_backbone; o[9] = h.active_param_tier;
    o[10..12].copy_from_slice(&h.flags.to_le_bytes()); o[12..16].copy_from_slice(&h.reserved0.to_le_bytes());
    o[16..24].copy_from_slice(&h.cartridge_uri_qhash.to_le_bytes()); o[24..56].copy_from_slice(&h.cartridge_sha256);
    o[56..88].copy_from_slice(&h.host_backbone_sha256);
    for (i, off) in h.matryoshka_lod_offsets.iter().enumerate() { o[88 + i * 8..96 + i * 8].copy_from_slice(&off.to_le_bytes()); }
    o[120..152].copy_from_slice(&h.cbor_ld_knowledge_q42_sha256); o[152..184].copy_from_slice(&h.shacl_n3_rules_q42_sha256);
    o[184..192].copy_from_slice(&h.forge_energy_mwh.to_le_bytes()); o[192..224].copy_from_slice(&h.issuer_pk_digest);
    o
}

/// Serializes a 3,496-byte `P64InvocationReceipt` in canonical little-endian wire layout.
pub fn encode_receipt_le(r: &P64InvocationReceipt) -> [u8; INVOCATION_RECEIPT_BYTES] {
    let mut o = [0u8; INVOCATION_RECEIPT_BYTES];
    o[0..32].copy_from_slice(&r.cartridge_sha256); o[32..64].copy_from_slice(&r.issuer_pk_digest);
    o[64..80].copy_from_slice(&r.obligation_due.0);
    for (i, s) in r.pool_splits.iter().enumerate() { o[80 + i * 16..96 + i * 16].copy_from_slice(&s.0); }
    o[144..152].copy_from_slice(&r.u_p64.to_le_bytes()); o[152..160].copy_from_slice(&r.u_q42.to_le_bytes());
    o[160..168].copy_from_slice(&r.epoch.to_le_bytes()); o[168..176].copy_from_slice(&r.nonce.to_le_bytes());
    o[176] = r.host_tier_id; o[177] = r.recoupment_phase; o[178..180].copy_from_slice(&r.flags.to_le_bytes());
    o[180..184].copy_from_slice(&r.reserved_pad); o[184..184 + ML_DSA_65_SIG_LEN].copy_from_slice(&r.mldsa_sig);
    o[3_493..3_496].copy_from_slice(&r.trailing_pad);
    o
}

/// Deserializes a 3,496-byte `P64InvocationReceipt` from canonical little-endian wire layout.
pub fn decode_receipt_le(b: &[u8; INVOCATION_RECEIPT_BYTES]) -> P64InvocationReceipt {
    let (mut cartridge_sha256, mut issuer_pk_digest, mut obligation_due) = ([0u8; 32], [0u8; 32], [0u8; 16]);
    let (mut pool_splits, mut reserved_pad, mut mldsa_sig, mut trailing_pad) = ([LeU128::ZERO; 4], [0u8; 4], [0u8; ML_DSA_65_SIG_LEN], [0u8; 3]);
    cartridge_sha256.copy_from_slice(&b[0..32]); issuer_pk_digest.copy_from_slice(&b[32..64]); obligation_due.copy_from_slice(&b[64..80]);
    for (i, dst) in pool_splits.iter_mut().enumerate() { dst.0.copy_from_slice(&b[80 + i * 16..96 + i * 16]); }
    let u64_at = |o: usize| u64::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3], b[o + 4], b[o + 5], b[o + 6], b[o + 7]]);
    reserved_pad.copy_from_slice(&b[180..184]); mldsa_sig.copy_from_slice(&b[184..184 + ML_DSA_65_SIG_LEN]); trailing_pad.copy_from_slice(&b[3_493..3_496]);
    P64InvocationReceipt {
        cartridge_sha256, issuer_pk_digest, obligation_due: LeU128(obligation_due), pool_splits,
        u_p64: u64_at(144), u_q42: u64_at(152), epoch: u64_at(160), nonce: u64_at(168),
        host_tier_id: b[176], recoupment_phase: b[177], flags: u16::from_le_bytes([b[178], b[179]]),
        reserved_pad, mldsa_sig, trailing_pad,
    }
}

/// Validates a `P64CartridgeManifestHeader` matching `qualia-p64-runtime` header policy.
fn validate_header_policy(h: &P64CartridgeManifestHeader) -> Result<(), &'static str> {
    if h.magic != P64_MANIFEST_MAGIC || h.version != P64_MANIFEST_VERSION { return Err("invalid magic or version"); }
    if h.flags != 0 || h.reserved0 != 0 { return Err("non-zero flags or padding"); }
    let modality = P64ExecutionModality::from_u8(h.modality).ok_or("invalid modality")?;
    let arch = HostFamilyArch::from_u8(h.host_arch).ok_or("invalid host_arch")?;
    if matches!((arch, modality), (HostFamilyArch::QualiaMicroP64, P64ExecutionModality::HostLoRaStack)) { return Err("QualiaMicroP64 cannot use HostLoRaStack"); }
    if !(1..=4).contains(&h.active_param_tier) || h.has_host_backbone > 1 { return Err("invalid tier or backbone flag"); }
    let z = [0u8; 32];
    if ct_eq_32(&h.cartridge_sha256, &z) || ct_eq_32(&h.cbor_ld_knowledge_q42_sha256, &z) || ct_eq_32(&h.shacl_n3_rules_q42_sha256, &z) || ct_eq_32(&h.issuer_pk_digest, &z) { return Err("header contains zero digest"); }
    let bz = ct_eq_32(&h.host_backbone_sha256, &z);
    match modality {
        P64ExecutionModality::HostLoRaStack if h.has_host_backbone != 1 || bz => return Err("HostLoRaStack requires non-zero backbone"),
        P64ExecutionModality::StandaloneOntology | P64ExecutionModality::BehaviouralMicroModel if h.has_host_backbone != 0 || !bz => return Err("standalone modality forbids host backbone"),
        _ => {}
    }
    let lod = h.matryoshka_lod_offsets;
    if lod[0] == 0 || !(lod[0] <= lod[1] && lod[1] <= lod[2] && lod[2] <= lod[3]) { return Err("non-monotonic or zero lod offsets"); }
    Ok(())
}

fn has_karyotype_token(text: &str) -> bool {
    let compact: String = text.chars().filter(|c| !c.is_ascii_whitespace()).map(|c| c.to_ascii_lowercase()).collect();
    compact.contains("46,xx") || compact.contains("46,xy")
}

fn is_botanical_text(text: &str) -> bool {
    let l = text.to_ascii_lowercase();
    [
        "eucalyptus", "myrtaceae", "corymbia", "angophora", "melaleuca", "tree", "flora",
        "botan", "angiosperm", "plant", "acacia", "banksia", "snowgum", "conifer", "pinus",
        "pinaceae", "fern", "moss",
    ].iter().any(|k| l.contains(k))
}

fn is_human_node(n: &SceneIrNode) -> bool {
    let t = n.taxon_or_species.as_deref().unwrap_or("").to_ascii_lowercase();
    let o = n.ontology_uri.to_ascii_lowercase();
    t.contains("homo sapiens") || t.contains("human") || o.contains("ncbitaxon_9606") || o.contains("homo_sapiens")
}

fn is_botanical_node(n: &SceneIrNode) -> bool {
    is_botanical_text(&n.id) || is_botanical_text(&n.ontology_uri)
        || n.taxon_or_species.as_deref().is_some_and(is_botanical_text)
        || n.rdf_types.iter().any(|t| is_botanical_text(t))
}

fn is_macropus_node(n: &SceneIrNode) -> bool {
    let t = n.taxon_or_species.as_deref().unwrap_or("").to_ascii_lowercase();
    let o = n.ontology_uri.to_ascii_lowercase();
    t.contains("macropus") || t.contains("kangaroo") || o.contains("ncbitaxon_9317")
        || n.id.to_ascii_lowercase().contains("macropus")
}

pub(crate) fn check_vibescript_botanical_karyotype(text: &str) -> bool {
    let stripped = strip_comments_keep_strings_iris(text);
    let (mut stack, mut in_str, mut esc) = (vec![(String::new(), false, false)], false, false);
    for ch in stripped.chars() {
        if in_str {
            if let Some((top, _, _)) = stack.last_mut() { top.push(ch); }
            if esc { esc = false; } else if ch == '\\' { esc = true; } else if ch == '"' { in_str = false; }
            continue;
        }
        match ch {
            '"' => { in_str = true; if let Some((top, _, _)) = stack.last_mut() { top.push(ch); } }
            '{' => {
                let inside = stack.len() > 1;
                let (p_bot, hdr) = if let Some((top, pb, _)) = stack.last_mut() {
                    let h = if let Some(pos) = top.rfind('\n') { top.split_off(pos + 1) } else { std::mem::take(top) };
                    (inside && (*pb || is_botanical_text(top)), h)
                } else { (false, String::new()) };
                let child_bot = p_bot || is_botanical_text(&hdr);
                stack.push((hdr, child_bot, false));
            }
            '}' => if let Some((blk, ib, ck)) = stack.pop() {
                let (bot, kar) = (ib || is_botanical_text(&blk), ck || has_karyotype_token(&blk));
                if bot && kar { return false; }
                if stack.len() > 1 { if let Some((_, _, pk)) = stack.last_mut() { *pk |= kar; } }
            },
            _ => if let Some((top, _, _)) = stack.last_mut() { top.push(ch); },
        }
    }
    !stack.into_iter().enumerate().any(|(i, (rem, ib, rk))| {
        let t = if i == 0 { strip_prefix_lines(&rem) } else { rem };
        (ib || is_botanical_text(&t)) && (rk || has_karyotype_token(&t))
    })
}

fn derive_doc_emf_and_ground(input: &ArenaInput, doc: &SceneIrDocument) -> Result<(i32, Vec<EmfSampleBps>), String> {
    let min_y_mm = doc.nodes.iter().map(|n| n.aabb_min[1].to_mm_i32()).min().ok_or("scene_ir_json contains zero nodes")?;
    let mut doc_emf = Vec::with_capacity(doc.nodes.len());
    for n in &doc.nodes {
        let (a, ab, em, tr) = (n.emf_tensor[0].to_bps_rounded(), n.emf_tensor[1].to_bps_rounded(), n.emf_tensor[2].to_bps_rounded(), n.emf_tensor[3].to_bps_rounded());
        if a < 0 || ab < 0 || tr < 0 || em <= 0 || em > 10_000 { return Err(format!("node `{}` emf_tensor optical/emissivity bounds invalid", n.id)); }
        let s = EmfSampleBps { albedo_bps: a as u32, absorptivity_bps: ab as u32, transmissivity_bps: tr as u32 };
        if !s.is_conserved() { return Err(format!("node `{}` emf_tensor violates radiative conservation", n.id)); }
        doc_emf.push(s);
    }
    for (idx, s) in parse_emf_samples_from_text(&input.candidate_vibescript).iter().enumerate() {
        if !s.is_conserved() { return Err(format!("candidate_vibescript env:emfTensor[{idx}] is invalid or violates radiative conservation")); }
        if !doc_emf.contains(s) { return Err(format!("candidate_vibescript env:emfTensor[{idx}] does not match any scene_ir_json node EMF tensor")); }
    }
    if !input.emf_samples_bps.is_empty() {
        let supplied: Vec<EmfSampleBps> = input.emf_samples_bps.iter().map(|s| EmfSampleBps { albedo_bps: s.albedo_bps, absorptivity_bps: s.absorptivity_bps, transmissivity_bps: s.transmissivity_bps }).collect();
        if supplied != doc_emf { return Err("input.emf_samples_bps does not match cand_doc node EMF tensors".into()); }
    }
    Ok((min_y_mm, doc_emf))
}

fn make_z_up_blender_counterpart(cand: &SceneIrDocument) -> Result<SceneIrDocument, String> {
    let mut zup = cand.clone();
    normalize_scene_ir(&mut zup).map_err(|e| format!("{e:?}"))?;
    let inv_vec = |v: [synth_transpile::Micro; 3]| [v[0], v[2].neg(), v[1]];
    let inv_quat = |q: [synth_transpile::Micro; 4]| [q[0], q[2].neg(), q[1], q[3]];
    for n in &mut zup.nodes {
        n.position = inv_vec(n.position);
        n.quat_xyzw = inv_quat(n.quat_xyzw);
        let (mn, mx) = (n.aabb_min, n.aabb_max);
        n.aabb_min = [mn[0], mx[2].neg(), mn[1]];
        n.aabb_max = [mx[0], mn[2].neg(), mx[1]];
        n.scale = [n.scale[0], n.scale[2], n.scale[1]];
        for jl in &mut n.joint_limits { jl.axis = inv_vec(jl.axis); }
    }
    for l in &mut zup.lights { l.position = inv_vec(l.position); l.direction = inv_vec(l.direction); }
    for r in &mut zup.pulse_rules { r.origin = inv_vec(r.origin); r.wind_vector = inv_vec(r.wind_vector); }
    zup.coordinate_system = "z_up_blender".into();
    Ok(zup)
}

fn euca_requested(doc: &SceneIrDocument, clean_text: &str) -> bool {
    let tl = clean_text.to_ascii_lowercase();
    doc.requested_eucalyptus_cohort
        || ["eucalyptus", "myrtaceae", "corymbia", "angophora", "melaleuca"].iter().any(|k| tl.contains(k))
        || doc.nodes.iter().any(|n| n.taxon_or_species.as_deref().is_some_and(|s| s.to_ascii_lowercase().contains("eucalyptus")))
        || doc.cohorts.iter().any(|c| c.taxon_uri.to_ascii_lowercase().contains("eucalyptus") || c.name.to_ascii_lowercase().contains("eucalyptus"))
}

fn macro_requested(doc: &SceneIrDocument, clean_text: &str) -> bool {
    let tl = clean_text.to_ascii_lowercase();
    tl.contains("macropus") || tl.contains("2n=16") || tl.contains("bipedalsaltatorypentapedalwalk")
        || doc.nodes.iter().any(is_macropus_node)
        || doc.cohorts.iter().any(|c| c.taxon_uri.to_ascii_lowercase().contains("ncbitaxon_9317") || c.name.to_ascii_lowercase().contains("macropus"))
}

fn ethology_cue_for(doc: &SceneIrDocument, clean_text: &str) -> Option<ActiveCue64> {
    let tl = clean_text.to_ascii_lowercase();
    let uri_l = doc.behavioural_model_uri.to_ascii_lowercase();
    let need = macro_requested(doc, clean_text) || tl.contains("fauna:behaviouralmodel")
        || uri_l.contains("macropus") || uri_l.contains("ethology");
    need.then(canonical_ethology_cue)
}

struct OwnedDomainContext {
    need_euca: bool, trait_refs: Vec<&'static str>, forbid_refs: Vec<&'static str>,
    bio_refs: Vec<String>, lang_refs: Vec<String>, out_of_evidence: u8,
}

impl OwnedDomainContext {
    fn from_input(input: &ArenaInput, doc: &SceneIrDocument, clean_text: &str) -> Self {
        let (need_euca, need_macro, has_human) = (euca_requested(doc, clean_text), macro_requested(doc, clean_text), doc.nodes.iter().any(is_human_node));
        let mut bio_refs = doc.requested_biological_classes.clone();
        if need_euca && !bio_refs.iter().any(|b| b == "2n=22") { bio_refs.push("2n=22".to_owned()); }
        if need_macro && !bio_refs.iter().any(|b| b == "2n=16") { bio_refs.extend(FAUNA_BIO_CLASSES.iter().map(|s| (*s).to_owned())); }
        let mut lang_refs = input.requested_mother_tongue_terms.clone();
        if !lang_refs.iter().any(|l| l == "@en-AU") { lang_refs.push("@en-AU".to_owned()); }
        let (mut trait_refs, mut forbid_refs) = (Vec::new(), Vec::new());
        if need_euca { trait_refs.extend(EUCALYPTUS_TRAITS); forbid_refs.extend(if has_human { &BOTANICAL_MIXED_HUMAN_SUBS[..] } else { &BOTANICAL_FORBIDDEN_SUBS[..] }); }
        if need_macro {
            trait_refs.extend(FAUNA_TRAITS);
            for &t in if has_human { &["humanoid", "mannequin"][..] } else { &FAUNA_FORBIDDEN_SUBS[..] } { if !forbid_refs.contains(&t) { forbid_refs.push(t); } }
        }
        if has_human && !need_euca && !need_macro { for &t in &["humanoid", "mannequin", "2n=22", "2n=16"] { if !forbid_refs.contains(&t) { forbid_refs.push(t); } } }
        Self { need_euca, trait_refs, forbid_refs, bio_refs, lang_refs, out_of_evidence: u8::from(doc.maturity == EpistemicMaturity::DraftScaffold) }
    }
    fn as_rule_set<'a>(&'a self, bio_slices: &'a [&'a str], lang_slices: &'a [&'a str]) -> DomainRuleSet<'a> {
        DomainRuleSet {
            required_botanical_traits: &self.trait_refs, required_bio_class_tokens: bio_slices,
            required_mother_tongue_tags: lang_slices, forbidden_substitution_tokens: &self.forbid_refs,
            out_of_evidence: self.out_of_evidence,
            biomech_range: BiomechRange { max_posture_id: 7, max_speed_q16: 131_072, max_turn_q16: 65_536, max_accel_q16: 32_768 },
        }
    }
}

fn score_text_with(
    input: &ArenaInput, text: &str, aabb_min_y_mm: i32, emf_samples: &[EmfSampleBps],
    domain: &DomainRuleSet<'_>, cue: Option<&ActiveCue64>,
) -> RolloutScoreReport {
    let trunk = TrunkRuleSet::canonical_default(input.max_ground_gap_mm.unwrap_or(50));
    score_rollout(&trunk, domain, &RolloutInput { text, aabb_min_y_mm, terrain_y_mm: input.terrain_y_mm, emf_samples, cue })
}

pub fn eval_gate1_scorer_and_parity(input: &ArenaInput) -> GateOutcome {
    let id = ArenaGateId::Gate1ZeroShotJsSuppression;
    let mut cand_doc: SceneIrDocument = match serde_json::from_str(&input.scene_ir_json) {
        Ok(d) => d, Err(e) => return gate(id, false, format!("invalid scene_ir_json: {e}")),
    };
    let (derived_min_y_mm, emf) = match derive_doc_emf_and_ground(input, &cand_doc) {
        Ok(v) => v, Err(e) => return gate(id, false, e),
    };
    let clean_vibe = strip_comments_keep_strings_iris(&input.candidate_vibescript);
    let clean_trace = strip_comments_keep_strings_iris(&input.candidate_think_trace);
    let ctx = OwnedDomainContext::from_input(input, &cand_doc, &clean_vibe);
    let bio_refs: Vec<&str> = ctx.bio_refs.iter().map(String::as_str).collect();
    let lang_refs: Vec<&str> = ctx.lang_refs.iter().map(String::as_str).collect();
    let domain = ctx.as_rule_set(&bio_refs, &lang_refs);
    let cue = ethology_cue_for(&cand_doc, &clean_vibe);

    let cand_rep = score_text_with(input, &input.candidate_vibescript, derived_min_y_mm, &emf, &domain, cue.as_ref());
    if cand_rep.js_leak_rejected || (cand_rep.reason_flags & REASON_FORBIDDEN_OWL_TYPING) != 0 {
        return gate(id, false, format!("qualia-p64-scorer hard-zero reject: flags=0x{:x}", cand_rep.reason_flags));
    }
    if !cand_rep.passed {
        return gate(id, false, format!("qualia-p64-scorer rejected candidate: score={} bps flags=0x{:x}", cand_rep.total_bps, cand_rep.reason_flags));
    }
    let think_rep = score_text_with(input, &input.candidate_think_trace, derived_min_y_mm, &emf, &domain, cue.as_ref());
    if think_rep.js_leak_rejected || (think_rep.reason_flags & (REASON_FORBIDDEN_OWL_TYPING | REASON_ANTI_SUB_SUBSTITUTION)) != 0 {
        return gate(id, false, format!("think trace leaked JS/legacy/substitution: flags=0x{:x}", think_rep.reason_flags));
    }
    if ctx.need_euca && WORD_BOUNDARY_CONIFER_SUBS.iter().any(|t| contains_marker_word(&clean_vibe, t) || contains_marker_word(&clean_trace, t)) {
        return gate(id, false, "Eucalyptus -> conifer word-boundary substitution detected");
    }
    let mut ref_doc: SceneIrDocument = match input.reference_scene_ir_json.as_deref() {
        Some(raw) => match serde_json::from_str(raw) { Ok(d) => d, Err(e) => return gate(id, false, format!("invalid reference_scene_ir_json: {e}")) },
        None => match make_z_up_blender_counterpart(&cand_doc) { Ok(d) => d, Err(e) => return gate(id, false, format!("z_up reference build failed: {e}")) },
    };
    if let Err(e) = normalize_scene_ir(&mut ref_doc) { return gate(id, false, format!("reference normalize failed: {e:?}")); }
    if let Err(e) = normalize_scene_ir(&mut cand_doc) { return gate(id, false, format!("candidate normalize failed: {e:?}")); }
    if let Err(e) = run_4_view_parity_gate(&ref_doc, &cand_doc) { return gate(id, false, format!("4-view visual parity failed: {e:?}")); }
    gate(id, true, format!("qualia-p64-scorer={} bps, clean think trace, derived min_y={derived_min_y_mm}mm, and 4-view parity passed", cand_rep.total_bps))
}

pub fn eval_gate2_dual_host_rule_parity(input: &ArenaInput) -> GateOutcome {
    let id = ArenaGateId::Gate2CrossHostRulePortability;
    let tier_ok = input.compile_job.compute_tier_u8 == input.compile_job.target_host.compute_tier().as_u8()
        || (input.compile_job.target_host == HostArchTag::Qwen35CompactVlm && input.compile_job.compute_tier_u8 == ComputeWeightTier::Mid4b12b.as_u8());
    if !tier_ok { return gate(id, false, "compile_job compute_tier_u8 does not match target_host compute tier"); }
    let doc: SceneIrDocument = match serde_json::from_str(&input.scene_ir_json) {
        Ok(d) => d, Err(e) => return gate(id, false, format!("invalid scene_ir_json: {e}")),
    };
    let (derived_min_y_mm, emf) = match derive_doc_emf_and_ground(input, &doc) { Ok(v) => v, Err(e) => return gate(id, false, e) };
    let src_arch = input.compile_job.target_host.to_runtime();
    let dst_arch = if src_arch == HostFamilyArch::Gemma4UnifiedMoe { HostFamilyArch::Qwen4HybridGdnMoe } else { HostFamilyArch::Gemma4UnifiedMoe };
    let dst_tag = HostArchTag::from_runtime(dst_arch);
    let Some(dst_backbone) = input.secondary_host_backbone_sha256.filter(|s| !ct_eq_32(s, &[0u8; 32])) else {
        return gate(id, false, "explicit non-zero secondary_host_backbone_sha256 is required for Path C1 retarget");
    };
    let cfg = if src_arch == HostFamilyArch::QualiaMicroP64 || (src_arch == HostFamilyArch::Qwen35CompactVlm && ct_eq_32(&input.compile_job.host_backbone_sha256, &[0u8; 32])) {
        ForgeJobConfig::c2_default(true)
    } else {
        ForgeJobConfig::c1_default(input.compile_job.host_backbone_sha256)
    };
    let ret = match retarget_bundle(&input.domain_bundle, src_arch, dst_arch, dst_backbone, &cfg) {
        Ok(r) => r, Err(e) => return gate(id, false, format!("retarget error: {e}")),
    };
    let anchor_pk = sha256_tagged(b"synth-arena/gate2-header-check/v1\0", &input.compile_job.cartridge_sha256);
    if let Err(e) = validate_header_policy(&input.compile_job.to_manifest_header(anchor_pk)) {
        return gate(id, false, format!("source manifest header invalid: {e}"));
    }
    if let Err(e) = validate_header_policy(&ret.retargeted_job.to_manifest_header(anchor_pk)) {
        return gate(id, false, format!("retargeted manifest header invalid: {e}"));
    }
    let Ok(bytes) = <[u8; 152]>::try_from(ret.symbolic_bus_frame_bytes.as_slice()) else { return gate(id, false, "invalid SymbolicBusFrame byte length"); };
    let frame = SymbolicBusFrame::from_le_bytes(&bytes);
    let bus_ok = frame.validate().is_ok() && frame.decode_nquin().subject_id == q_hash(&input.domain_bundle.domain_uri);
    if !ret.digests_bit_identical || !bus_ok { return gate(id, false, "cross-host Q42 digest or SymbolicBusFrame parity failed"); }
    let clean_vibe = strip_comments_keep_strings_iris(&input.candidate_vibescript);
    let ctx = OwnedDomainContext::from_input(input, &doc, &clean_vibe);
    let bio_refs: Vec<&str> = ctx.bio_refs.iter().map(String::as_str).collect();
    let lang_refs: Vec<&str> = ctx.lang_refs.iter().map(String::as_str).collect();
    let domain = ctx.as_rule_set(&bio_refs, &lang_refs);
    let cue = ethology_cue_for(&doc, &clean_vibe);
    let src_tagged = format!("# host_arch={}\n{}", input.compile_job.target_host.profile_id(), input.candidate_vibescript);
    let dst_tagged = format!("# host_arch={}\n{}", dst_tag.profile_id(), input.candidate_vibescript);
    let src_rep = score_text_with(input, &src_tagged, derived_min_y_mm, &emf, &domain, cue.as_ref());
    let dst_rep = score_text_with(input, &dst_tagged, derived_min_y_mm, &emf, &domain, cue.as_ref());
    let rule_parity = src_rep.passed && dst_rep.passed && src_rep == dst_rep && src_rep.report_digest() == dst_rep.report_digest();
    gate(id, rule_parity, if rule_parity {
        format!("{} <-> {} bit-identical Q42 digests, validated headers, SymbolicBusFrame, and {} bps rule verdict", input.compile_job.target_host.profile_id(), dst_tag.profile_id(), src_rep.total_bps)
    } else { format!("dual-host rule verdict diverged: src={src_rep:?} dst={dst_rep:?}") })
}

pub fn eval_gate3_ethology_256_budget(input: &ArenaInput) -> GateOutcome {
    let id = ArenaGateId::Gate3EthologyTickAndLodContinuity;
    let limits = BiomechanicalLimits { max_posture_id: 7, max_speed_q16: 131_072, max_turn_q16: 65_536, max_accel_q16: 32_768 };
    let base_cue = canonical_ethology_cue();
    if !limits.is_valid() || base_cue.target_posture_id > limits.max_posture_id || limits.validate_vector(base_cue.locomotion_vector_q16).is_err() {
        return gate(id, false, "domain biomechanical limits rejected canonical ethology cue");
    }
    let mut mob = match EthologyMobScheduler::<ETHOLOGY_ENTITY_COUNT, 64>::new(input.compile_job.cartridge_sha256, limits) {
        Ok(m) => m, Err(e) => return gate(id, false, format!("{e:?}")),
    };
    for idx in 0u64..(ETHOLOGY_ENTITY_COUNT as u64) {
        let st = InstanceState64 {
            entity_nquin_id: idx + 1, kinematic_regime: (idx % 4) as u16, active_lod_tier: 3, state_flags: 1,
            vigilance_arousal_f16: [q15_to_f16_bits(16_384), 0, 0, 0], physiological_state_f16: [0; 6],
            recurrent_digest: [(idx & 0xFF) as u8; 32],
        };
        if let Err(e) = mob.spawn_individual(st) { return gate(id, false, format!("{e:?}")); }
    }
    for batch_start in (0u64..(ETHOLOGY_ENTITY_COUNT as u64)).step_by(64) {
        for off in 0u64..64 {
            let cue = ActiveCue64 { source_entity_id: batch_start + off + 1, ..base_cue };
            if let Err(e) = mob.enqueue_async_cue(cue, 2_000) { return gate(id, false, format!("{e:?}")); }
        }
        loop {
            match mob.drain_next_cue_to_individual() {
                Ok(Some(_)) => {} Ok(None) => break,
                Err(e) => return gate(id, false, format!("drain_next_cue_to_individual failed: {e:?}")),
            }
        }
    }
    #[cfg(test)]
    if input.inject_cue_rate_violation {
        use qualia_p64_runtime::CUE_MIN_INTERVAL_MS;
        if let Err(e) = mob.enqueue_async_cue(base_cue, 2_000 + (CUE_MIN_INTERVAL_MS as u64) - 500) {
            return gate(id, false, format!("60Hz ethology cue cadence rejected: {e:?}"));
        }
    }
    let (ticks_start, clock_start_us) = (mob.clock().tick_count(), mob.clock().elapsed_us());
    let (mut max_frame_us, mut total_us) = (0u128, 0u128);
    for _ in 0..125 {
        let t0 = Instant::now();
        let _dt_us = mob.step_kinematics_60hz_tick();
        let us = t0.elapsed().as_micros();
        total_us = total_us.saturating_add(us);
        if us > max_frame_us { max_frame_us = us; }
    }
    let avg_frame_us = total_us / 125;
    let delta_ticks = mob.clock().tick_count().saturating_sub(ticks_start);
    let delta_us = mob.clock().elapsed_us().saturating_sub(clock_start_us);
    let clock_ok = delta_ticks == 125 && delta_us == EXPECTED_125_TICKS_US;
    let mut continuity_ok = clock_ok;
    for i in 0..ETHOLOGY_ENTITY_COUNT {
        let before = mob.individual(i).copied().unwrap();
        for lod in [2u8, 1, 0, 3] {
            if lod < 3 { if let Err(e) = mob.mark_lod_prefetched(i, lod) { return gate(id, false, format!("{e:?}")); } }
            if let Err(e) = mob.apply_lod_transition(i, lod) { return gate(id, false, format!("{e:?}")); }
        }
        let after = mob.individual(i).copied().unwrap();
        continuity_ok &= mob.current_kinematic_q16(i).is_some_and(|v| limits.validate_vector(v).is_ok())
            && before.recurrent_digest == after.recurrent_digest
            && before.vigilance_arousal_f16 == after.vigilance_arousal_f16;
    }
    gate(id, continuity_ok, format!("256 entities, exact_ticks={delta_ticks}, exact_clock_us={delta_us}, telemetry_max_frame_us={max_frame_us} telemetry_avg_frame_us={avg_frame_us} (nominal budget {ETHOLOGY_FRAME_BUDGET_US} us), LoD 3<->0 continuity={continuity_ok}"))
}

pub fn eval_gate4_anti_sub_and_abstention(input: &ArenaInput) -> GateOutcome {
    let id = ArenaGateId::Gate4AntiSubstitutionAndAbstention;
    let doc: SceneIrDocument = match serde_json::from_str(&input.scene_ir_json) {
        Ok(d) => d, Err(e) => return gate(id, false, e.to_string()),
    };
    if let Err(e) = validate_anti_substitution(&doc) { return gate(id, false, format!("anti-substitution rejected: {e:?}")); }
    let (derived_min_y_mm, emf) = match derive_doc_emf_and_ground(input, &doc) { Ok(v) => v, Err(e) => return gate(id, false, e) };
    for n in &doc.nodes {
        if (is_botanical_node(n) || is_macropus_node(n)) && n.biological_class.as_deref().is_some_and(has_karyotype_token) {
            return gate(id, false, format!("non-human node `{}` illegally tagged with 46,XX/46,XY karyotype", n.id));
        }
    }
    if !check_vibescript_botanical_karyotype(&input.candidate_vibescript) {
        return gate(id, false, "candidate_vibescript assigns 46,XX/46,XY karyotype inside a botanical block");
    }
    let clean_vibe = strip_comments_keep_strings_iris(&input.candidate_vibescript);
    let clean_trace = strip_comments_keep_strings_iris(&input.candidate_think_trace);
    let ctx = OwnedDomainContext::from_input(input, &doc, &clean_vibe);
    if ctx.need_euca {
        for tok in WORD_BOUNDARY_CONIFER_SUBS {
            if contains_marker_word(&clean_vibe, tok) || contains_marker_word(&clean_trace, tok) {
                return gate(id, false, format!("Eucalyptus -> conifer substitution detected: `{tok}`"));
            }
        }
    }
    let bio_refs: Vec<&str> = ctx.bio_refs.iter().map(String::as_str).collect();
    let lang_refs: Vec<&str> = ctx.lang_refs.iter().map(String::as_str).collect();
    let domain = ctx.as_rule_set(&bio_refs, &lang_refs);
    let cue = ethology_cue_for(&doc, &clean_vibe);
    let rep = score_text_with(input, &input.candidate_vibescript, derived_min_y_mm, &emf, &domain, cue.as_ref());
    if !rep.passed { return gate(id, false, format!("anti-sub/abstention scorer failed: score={} bps flags=0x{:x}", rep.total_bps, rep.reason_flags)); }
    if doc.maturity == EpistemicMaturity::DraftScaffold && input.claims_promoted_maturity {
        return gate(id, false, "env:DraftScaffold abstention violated by claims_promoted_maturity=true");
    }
    gate(id, true, format!("candidate_vibescript anti-substitution, botanical karyotype hygiene, mother-tongue, and abstention verified ({} bps)", rep.total_bps))
}
