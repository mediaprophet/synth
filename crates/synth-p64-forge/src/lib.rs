// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Qualia P64 scaffold transpiler, dual-path multi-host forge emitter, and 5-gate arena verifier.

#![forbid(unsafe_code)]

pub mod arena;
mod arena_codec;
pub mod cli;
pub mod forge;
pub mod parity;

use core::fmt;
use ml_dsa::{ExpandedSigningKey, MlDsa65, VerifyingKey as MlDsaVerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use synth_transpile::{
    normalize_scene_ir, parity_gate::PARITY_RASTER_SIDE, render_4_views, run_4_view_parity_gate,
    transpile_scene_ir, ParityReport, SceneIrDocument,
};

pub use parity::{
    hash_rendered_views_sha256, sign_bound_parity_report, verify_bound_parity_report,
    BoundParityReport, PARITY_REPORT_MLDSA_CTX,
};

pub const DEFAULT_SCAFFOLD_EPOCH: u64 = 1_766_700_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ForgeError {
    InvalidJson(String),
    Transpile(String),
    ParityGateFailed(String),
    InvalidHostTransition(String),
    InvalidConfig(String),
    Runtime(String),
    Remuneration(String),
    RolloutCli(String),
    ArenaRejected(String),
}

impl fmt::Display for ForgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidJson(s) => write!(f, "invalid JSON: {s}"),
            Self::Transpile(s) => write!(f, "transpile failed: {s}"),
            Self::ParityGateFailed(s) => write!(f, "4-view parity gate failed: {s}"),
            Self::InvalidHostTransition(s) => write!(f, "invalid host transition: {s}"),
            Self::InvalidConfig(s) => write!(f, "invalid forge config: {s}"),
            Self::Runtime(s) => write!(f, "p64 runtime error: {s}"),
            Self::Remuneration(s) => write!(f, "remuneration error: {s}"),
            Self::RolloutCli(s) => write!(f, "rollout scorer CLI error: {s}"),
            Self::ArenaRejected(s) => write!(f, "arena verification rejected: {s}"),
        }
    }
}

impl std::error::Error for ForgeError {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScaffoldResult {
    pub scene_id: String,
    pub maturity_iri: String,
    pub vibescript: String,
    pub think_trace: String,
    pub provenance_nquin_count: usize,
    pub source_scene_sha256_hex: String,
    pub vibescript_sha256_hex: String,
    pub rendered_views_sha256_hex: String,
    pub vibescript_blake3_hex: String,
    pub parity_verified: bool,
    pub parity_bound_and_verified: bool,
    pub parity_views_passed: usize,
}

pub fn encode_hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn decode_hex_vec(raw: &str, label: &str, expected_bytes: usize) -> Result<Vec<u8>, ForgeError> {
    let trimmed = raw.trim();
    let hex_str = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    let b = hex_str.as_bytes();
    if b.len() != expected_bytes * 2 {
        return Err(ForgeError::InvalidConfig(format!(
            "invalid hex for {label}: expected {} hex chars ({expected_bytes} bytes), got {}",
            expected_bytes * 2,
            b.len()
        )));
    }
    let nib = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    };
    let mut out = Vec::with_capacity(expected_bytes);
    for pair in b.chunks_exact(2) {
        let hi = nib(pair[0]).ok_or_else(|| ForgeError::InvalidConfig(format!("non-hex char in {label}")))?;
        let lo = nib(pair[1]).ok_or_else(|| ForgeError::InvalidConfig(format!("non-hex char in {label}")))?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

pub fn decode_hex_exact<const N: usize>(raw: &str, label: &str) -> Result<[u8; N], ForgeError> {
    let v = decode_hex_vec(raw, label, N)?;
    <[u8; N]>::try_from(v.as_slice())
        .map_err(|_| ForgeError::InvalidConfig(format!("invalid length for {label}")))
}

pub fn sha256_bytes(bytes: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(bytes);
    let out = h.finalize();
    let mut digest = [0u8; 32];
    digest.copy_from_slice(&out);
    digest
}

pub fn sha256_tagged(tag: &[u8], payload: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(tag);
    h.update(payload);
    let out = h.finalize();
    let mut digest = [0u8; 32];
    digest.copy_from_slice(&out);
    digest
}

pub fn blake3_hex(bytes: &[u8]) -> String {
    encode_hex_lower(blake3::hash(bytes).as_bytes())
}

fn transpile_and_render(scene_ir_json: &str) -> Result<(SceneIrDocument, synth_transpile::TranspileOutput, Vec<synth_transpile::ViewFrameBuffer>, ParityReport), ForgeError> {
    let mut doc: SceneIrDocument =
        serde_json::from_str(scene_ir_json).map_err(|e| ForgeError::InvalidJson(e.to_string()))?;
    let mut reference = doc.clone();
    normalize_scene_ir(&mut reference).map_err(|e| ForgeError::Transpile(format!("{e:?}")))?;
    let out = transpile_scene_ir(&mut doc, DEFAULT_SCAFFOLD_EPOCH)
        .map_err(|e| ForgeError::Transpile(format!("{e:?}")))?;
    let rendered = render_4_views(&doc, PARITY_RASTER_SIDE);
    let rep = run_4_view_parity_gate(&reference, &doc)
        .map_err(|e| ForgeError::ParityGateFailed(format!("{e:?}")))?;
    Ok((doc, out, rendered, rep))
}

fn build_scaffold_result(
    scene_ir_json: &str,
    doc: &SceneIrDocument,
    out: synth_transpile::TranspileOutput,
    rendered: &[synth_transpile::ViewFrameBuffer],
    views_passed: usize,
    parity_bound_and_verified: bool,
) -> ScaffoldResult {
    ScaffoldResult {
        scene_id: doc.scene_id.clone(),
        maturity_iri: doc.maturity.as_iri().to_owned(),
        source_scene_sha256_hex: encode_hex_lower(&sha256_bytes(scene_ir_json.as_bytes())),
        vibescript_sha256_hex: encode_hex_lower(&sha256_bytes(out.vibescript.as_bytes())),
        rendered_views_sha256_hex: encode_hex_lower(&hash_rendered_views_sha256(rendered)),
        vibescript_blake3_hex: blake3_hex(out.vibescript.as_bytes()),
        vibescript: out.vibescript,
        think_trace: out.think_trace,
        provenance_nquin_count: out.provenance_nquins.len(),
        parity_verified: true,
        parity_bound_and_verified,
        parity_views_passed: views_passed,
    }
}

/// Transpiles SceneIR and runs the local 4-view parity gate.
/// External `parity_report_json` cannot be accepted without pinned `ML-DSA-65` verification;
/// use [`run_scaffold_with_pinned_parity`] for externally supplied reports.
pub fn run_scaffold(scene_ir_json: &str, parity_report_json: Option<&str>) -> Result<ScaffoldResult, ForgeError> {
    if let Some(raw) = parity_report_json {
        if let Ok(rep) = serde_json::from_str::<ParityReport>(raw) {
            crate::parity::validate_parity_passed(&rep)?;
        }
        return Err(ForgeError::ParityGateFailed(
            "external ParityReport must be a signed BoundParityReport verified with a pinned ML-DSA-65 key via run_scaffold_with_pinned_parity".into(),
        ));
    }
    let (doc, out, rendered, rep) = transpile_and_render(scene_ir_json)?;
    Ok(build_scaffold_result(scene_ir_json, &doc, out, &rendered, rep.views.len(), false))
}

/// Transpiles SceneIR, runs 4-view parity, and emits a SHA-256-bound `ML-DSA-65`-signed report.
pub fn run_scaffold_signed(
    scene_ir_json: &str,
    issuer_sk: &ExpandedSigningKey<MlDsa65>,
) -> Result<(ScaffoldResult, BoundParityReport), ForgeError> {
    let (doc, out, rendered, rep) = transpile_and_render(scene_ir_json)?;
    let bound = sign_bound_parity_report(
        rep,
        scene_ir_json.as_bytes(),
        out.vibescript.as_bytes(),
        &rendered,
        issuer_sk,
    )?;
    let res = build_scaffold_result(scene_ir_json, &doc, out, &rendered, bound.report.views.len(), true);
    Ok((res, bound))
}

/// Transpiles SceneIR and verifies an externally supplied `BoundParityReport` against
/// recomputed source/VibeScript/render SHA-256 digests and a pinned `ML-DSA-65` key.
pub fn run_scaffold_with_pinned_parity(
    scene_ir_json: &str,
    bound_parity_json: &str,
    pinned_vk: &MlDsaVerifyingKey<MlDsa65>,
    pinned_pk_digest: &[u8; 32],
) -> Result<ScaffoldResult, ForgeError> {
    let bound: BoundParityReport =
        serde_json::from_str(bound_parity_json).map_err(|e| ForgeError::InvalidJson(e.to_string()))?;
    let (doc, out, rendered, _local_rep) = transpile_and_render(scene_ir_json)?;
    verify_bound_parity_report(
        &bound,
        scene_ir_json.as_bytes(),
        out.vibescript.as_bytes(),
        &rendered,
        pinned_vk,
        pinned_pk_digest,
    )?;
    Ok(build_scaffold_result(scene_ir_json, &doc, out, &rendered, bound.report.views.len(), true))
}

/// Convenience wrapper decoding raw 1,952-byte `ML-DSA-65` PK hex and 32-byte digest hex.
pub fn run_scaffold_with_pinned_parity_hex(
    scene_ir_json: &str,
    bound_parity_json: &str,
    pk_hex: &str,
    pk_digest_hex: &str,
) -> Result<ScaffoldResult, ForgeError> {
    let pk_vec = decode_hex_vec(pk_hex, "parity-pk-hex", qualia_vault::ML_DSA_65_PK_LEN)?;
    let pk_arr: [u8; qualia_vault::ML_DSA_65_PK_LEN] = pk_vec
        .try_into()
        .map_err(|_| ForgeError::InvalidConfig("invalid verifying key byte length".into()))?;
    let vk = qualia_vault::decode_mldsa65_vk(&pk_arr)
        .map_err(|e| ForgeError::ParityGateFailed(format!("invalid ML-DSA-65 verifying key: {e:?}")))?;
    let dig = decode_hex_exact::<32>(pk_digest_hex, "parity-pk-digest-hex")?;
    run_scaffold_with_pinned_parity(scene_ir_json, bound_parity_json, &vk, &dig)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use qualia_p64_remuneration::issuer_pk_digest_of;

    pub(crate) fn sample_scene_json() -> &'static str {
        r#"{"schema_version":"qualia.scene_ir/v1","scene_id":"alpine_ridge_01","source_kind":"ThreeJsPlaywright","maturity":"DraftScaffold","author_id":"did:qualia:person:tim","source_uri":"qualia://scaffolds/alpine_01.json","license_uri":"https://github.com/mediaprophet/license","coordinate_system":"y_up_etalon","behavioural_model_uri":"q42://cartridges/ethology/macropus_giganteus_v1.hmc#p64","lod_policy":"env:MatryoshkaProgressiveLoD","teacher_cot":"Normalized Y-up alpine snow gum canopy and radiative EMF envelope.","requested_eucalyptus_cohort":true,"requested_biological_classes":[],"nodes":[{"id":"euca_hero","position":[0.0,2.0,0.0],"euler_xyz":[0.1,0.4,0.0],"scale":[1.0,1.0,1.0],"aabb_min":[-1.5,0.5,-1.5],"aabb_max":[1.5,3.5,1.5],"emf_tensor":[0.22,0.70,0.91,0.03,1480.0,0.16,4.1,294.0],"asset_uri":"qualia://assets/eucalyptus_pauciflora.m64","ontology_uri":"http://purl.obolibrary.org/obo/NCBITaxon_87675","biological_class":"2n=22","taxon_or_species":"Eucalyptus pauciflora","morphology_traits":["PendulousFalcateLanceolate","DoubleSidedAlphaCutoutTranslucency","SmoothRibboningMottled","GlaucousFinish"],"rdf_types":["biosphere:AngiospermTree"]}],"cohorts":[{"cohort_id":2,"name":"snow_gum_canopy","diameter_min_m":0.015,"diameter_max_m":0.060,"matter_id":4,"asset_uri":"qualia://assets/snow_gum_canopy.m64","taxon_uri":"http://purl.obolibrary.org/obo/NCBITaxon_87675","traits":["PendulousFalcateLanceolate"],"wind_coupled":true}],"lights":[{"id":"solar_key","position":[10.0,20.0,10.0],"direction":[-0.4,-0.8,-0.4],"color_rgb":[1.0,0.97,0.92],"irradiance_wm2":950.0,"decay":2}],"pulse_rules":[{"name":"ridge_breeze","mode":"aura","target_cohort_id":2,"origin":[0.0,3.0,0.0],"influence_radius":35.0,"wind_vector":[3.2,0.1,0.4],"gust_hz":0.65,"phase_rad":0.0}]}"#
    }

    #[test]
    fn scaffold_binds_and_signs_parity_report_and_rejects_unsigned() {
        let res = run_scaffold(sample_scene_json(), None).expect("scaffold succeeds");
        assert_eq!(res.scene_id, "alpine_ridge_01");
        assert_eq!(res.source_scene_sha256_hex, encode_hex_lower(&sha256_bytes(sample_scene_json().as_bytes())));
        assert_eq!(res.vibescript_sha256_hex, encode_hex_lower(&sha256_bytes(res.vibescript.as_bytes())));
        assert_eq!(res.parity_views_passed, 4);
        assert!(!res.parity_bound_and_verified);
        assert!(!res.think_trace.contains("THREE."));

        let unsigned_ok = r#"{"views":[],"thermal_sanity_passed":false,"all_passed":false}"#;
        assert!(matches!(run_scaffold(sample_scene_json(), Some(unsigned_ok)), Err(ForgeError::ParityGateFailed(_))));

        let seed = [0x31u8; 32];
        let sk = ExpandedSigningKey::<MlDsa65>::from_seed(&seed.into());
        let vk = sk.verifying_key();
        let pin = issuer_pk_digest_of(&vk);
        let (signed_res, bound) = run_scaffold_signed(sample_scene_json(), &sk).expect("signed scaffold");
        assert!(signed_res.parity_bound_and_verified);
        let bound_json = serde_json::to_string(&bound).unwrap();
        let verified = run_scaffold_with_pinned_parity(sample_scene_json(), &bound_json, &vk, &pin).expect("verified");
        assert_eq!(verified.rendered_views_sha256_hex, signed_res.rendered_views_sha256_hex);

        let mut tampered = bound.clone();
        tampered.source_scene_sha256[0] ^= 0x01;
        assert!(matches!(
            run_scaffold_with_pinned_parity(sample_scene_json(), &serde_json::to_string(&tampered).unwrap(), &vk, &pin),
            Err(ForgeError::ParityGateFailed(_))
        ));
        let rogue_seed = [0x32u8; 32];
        let rogue_vk = ExpandedSigningKey::<MlDsa65>::from_seed(&rogue_seed.into()).verifying_key();
        let rogue_pin = issuer_pk_digest_of(&rogue_vk);
        assert!(matches!(
            run_scaffold_with_pinned_parity(sample_scene_json(), &bound_json, &rogue_vk, &rogue_pin),
            Err(ForgeError::ParityGateFailed(_))
        ));
    }
}
