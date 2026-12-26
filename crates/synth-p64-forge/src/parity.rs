// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! SHA-256-bound and `ML-DSA-65`-signed `ParityReport` envelopes verifying exact
//! source SceneIR, transpiled VibeScript, and rendered 4-view framebuffer digests.

use ml_dsa::{
    EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature,
    VerifyingKey as MlDsaVerifyingKey,
};
use qualia_p64_remuneration::issuer_pk_digest_of;
use qualia_vault::{ct_eq_32, ML_DSA_65_SIG_LEN};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use synth_transpile::{
    ParityReport, ParityView, ViewFrameBuffer, MIN_DEPTH_IOU_BPS, MIN_MS_SSIM_BPS,
    MIN_SILHOUETTE_IOU_BPS,
};

use crate::{sha256_bytes, ForgeError};

pub const PARITY_REPORT_MLDSA_CTX: &[u8] = b"synth-p64-forge/parity-report/v1";
const PARITY_REPORT_DIGEST_DOMAIN: &[u8] = b"synth-p64-forge/parity-digest/v1\0";
const RENDERED_VIEWS_SHA256_DOMAIN: &[u8] = b"synth-p64-forge/rendered-4views/v1\0";

pub mod hex_serde {
    use serde::{de, Deserializer, Serializer};
    use std::fmt;

    use crate::{decode_hex_exact, encode_hex_lower};
    use qualia_vault::ML_DSA_65_SIG_LEN;

    pub mod sig_mldsa65 {
        use super::*;

        pub fn serialize<S: Serializer>(v: &[u8; ML_DSA_65_SIG_LEN], s: S) -> Result<S::Ok, S::Error> {
            if s.is_human_readable() {
                s.serialize_str(&encode_hex_lower(v))
            } else {
                s.serialize_bytes(v.as_slice())
            }
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; ML_DSA_65_SIG_LEN], D::Error> {
            struct HexVisitor;
            impl<'de> de::Visitor<'de> for HexVisitor {
                type Value = [u8; ML_DSA_65_SIG_LEN];
                fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    write!(f, "{}-char hex ML-DSA-65 signature", ML_DSA_65_SIG_LEN * 2)
                }
                fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                    decode_hex_exact::<ML_DSA_65_SIG_LEN>(v, "mldsa65_sig").map_err(E::custom)
                }
            }
            struct BytesVisitor;
            impl<'de> de::Visitor<'de> for BytesVisitor {
                type Value = [u8; ML_DSA_65_SIG_LEN];
                fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    write!(f, "{ML_DSA_65_SIG_LEN} raw ML-DSA-65 signature bytes")
                }
                fn visit_bytes<E: de::Error>(self, v: &[u8]) -> Result<Self::Value, E> {
                    <[u8; ML_DSA_65_SIG_LEN]>::try_from(v)
                        .map_err(|_| E::custom(format!("expected {ML_DSA_65_SIG_LEN}-byte signature")))
                }
            }
            if d.is_human_readable() {
                d.deserialize_str(HexVisitor)
            } else {
                d.deserialize_bytes(BytesVisitor)
            }
        }
    }
}

const fn parity_view_disc(view: ParityView) -> u8 {
    match view {
        ParityView::FrontElevation => 0,
        ParityView::Isometric34 => 1,
        ParityView::OrthoTopDown => 2,
        ParityView::HeroCloseUp => 3,
    }
}

/// Computes a real `SHA-256` digest over all rendered 4-view framebuffers.
pub fn hash_rendered_views_sha256(views: &[ViewFrameBuffer]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(RENDERED_VIEWS_SHA256_DOMAIN);
    h.update((views.len() as u32).to_le_bytes());
    for v in views {
        h.update([parity_view_disc(v.view)]);
        h.update((v.side as u32).to_le_bytes());
        h.update((v.silhouette.len() as u32).to_le_bytes());
        h.update(&v.silhouette);
        h.update((v.linear_depth_q16.len() as u32).to_le_bytes());
        for d in &v.linear_depth_q16 {
            h.update(d.to_le_bytes());
        }
        h.update((v.luma_bps.len() as u32).to_le_bytes());
        for l in &v.luma_bps {
            h.update(l.to_le_bytes());
        }
        h.update((v.inverted_normal_pixels as u64).to_le_bytes());
    }
    let out = h.finalize();
    let mut digest = [0u8; 32];
    digest.copy_from_slice(&out);
    digest
}

/// Cryptographically bound parity report tying a `ParityReport` to actual source,
/// VibeScript, and rendered 4-view SHA-256 digests under a pinned `ML-DSA-65` key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoundParityReport {
    pub report: ParityReport,
    pub source_scene_sha256: [u8; 32],
    pub vibescript_sha256: [u8; 32],
    pub rendered_views_sha256: [u8; 32],
    pub issuer_pk_digest: [u8; 32],
    #[serde(with = "hex_serde::sig_mldsa65")]
    pub mldsa65_sig: [u8; ML_DSA_65_SIG_LEN],
}

impl BoundParityReport {
    pub fn signing_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(PARITY_REPORT_DIGEST_DOMAIN);
        h.update(&self.source_scene_sha256);
        h.update(&self.vibescript_sha256);
        h.update(&self.rendered_views_sha256);
        h.update(&self.issuer_pk_digest);
        h.update(&[
            u8::from(self.report.thermal_sanity_passed),
            u8::from(self.report.all_passed),
        ]);
        h.update(&(self.report.views.len() as u32).to_le_bytes());
        for v in &self.report.views {
            h.update(&[parity_view_disc(v.view), u8::from(v.passed)]);
            h.update(&v.silhouette_iou_bps.to_le_bytes());
            h.update(&v.depth_iou_bps.to_le_bytes());
            h.update(&v.ms_ssim_bps.to_le_bytes());
            h.update(&(v.ref_foreground_pixels as u64).to_le_bytes());
            h.update(&(v.cand_foreground_pixels as u64).to_le_bytes());
            h.update(&(v.inverted_normal_pixels as u64).to_le_bytes());
        }
        *h.finalize().as_bytes()
    }
}

pub(crate) fn validate_parity_passed(report: &ParityReport) -> Result<(), ForgeError> {
    if !report.all_passed || !report.thermal_sanity_passed || report.views.len() != 4 {
        return Err(ForgeError::ParityGateFailed(
            "ParityReport did not pass all 4 views + thermal sanity".into(),
        ));
    }
    let mut seen_mask = 0u8;
    for v in &report.views {
        let bit = 1u8 << parity_view_disc(v.view);
        if (seen_mask & bit) != 0 {
            return Err(ForgeError::ParityGateFailed(
                "ParityReport contains duplicate ParityView entries".into(),
            ));
        }
        seen_mask |= bit;
        if !v.passed
            || v.ref_foreground_pixels == 0
            || v.cand_foreground_pixels == 0
            || v.inverted_normal_pixels != 0
            || v.silhouette_iou_bps < MIN_SILHOUETTE_IOU_BPS
            || v.depth_iou_bps < MIN_DEPTH_IOU_BPS
            || v.ms_ssim_bps < MIN_MS_SSIM_BPS
        {
            return Err(ForgeError::ParityGateFailed(format!(
                "ParityReport view {:?} failed pixel, normal, or bps threshold invariants",
                v.view
            )));
        }
    }
    if seen_mask != 0b1111 {
        return Err(ForgeError::ParityGateFailed(
            "ParityReport must cover all 4 distinct ParityView variants".into(),
        ));
    }
    Ok(())
}

/// Binds and deterministically signs a `ParityReport` over actual source/render SHA-256 digests.
pub fn sign_bound_parity_report(
    report: ParityReport,
    source_scene_bytes: &[u8],
    vibescript_bytes: &[u8],
    rendered_views: &[ViewFrameBuffer],
    issuer_sk: &ExpandedSigningKey<MlDsa65>,
) -> Result<BoundParityReport, ForgeError> {
    validate_parity_passed(&report)?;
    let issuer_vk = issuer_sk.verifying_key();
    let mut bound = BoundParityReport {
        report,
        source_scene_sha256: sha256_bytes(source_scene_bytes),
        vibescript_sha256: sha256_bytes(vibescript_bytes),
        rendered_views_sha256: hash_rendered_views_sha256(rendered_views),
        issuer_pk_digest: issuer_pk_digest_of(&issuer_vk),
        mldsa65_sig: [0u8; ML_DSA_65_SIG_LEN],
    };
    let sig = issuer_sk
        .sign_deterministic(&bound.signing_digest(), PARITY_REPORT_MLDSA_CTX)
        .map_err(|_| ForgeError::ParityGateFailed("ML-DSA-65 signing failed for ParityReport".into()))?;
    bound.mldsa65_sig.copy_from_slice(sig.encode().as_slice());
    Ok(bound)
}

/// Verifies source/VibeScript/render SHA-256 bindings and pinned `ML-DSA-65` signature.
pub fn verify_bound_parity_report(
    bound: &BoundParityReport,
    source_scene_bytes: &[u8],
    vibescript_bytes: &[u8],
    rendered_views: &[ViewFrameBuffer],
    pinned_vk: &MlDsaVerifyingKey<MlDsa65>,
    pinned_pk_digest: &[u8; 32],
) -> Result<(), ForgeError> {
    validate_parity_passed(&bound.report)?;
    if !ct_eq_32(&bound.source_scene_sha256, &sha256_bytes(source_scene_bytes)) {
        return Err(ForgeError::ParityGateFailed("source_scene_sha256 mismatch".into()));
    }
    if !ct_eq_32(&bound.vibescript_sha256, &sha256_bytes(vibescript_bytes)) {
        return Err(ForgeError::ParityGateFailed("vibescript_sha256 mismatch".into()));
    }
    if !ct_eq_32(&bound.rendered_views_sha256, &hash_rendered_views_sha256(rendered_views)) {
        return Err(ForgeError::ParityGateFailed("rendered_views_sha256 mismatch".into()));
    }
    let actual_pk_digest = issuer_pk_digest_of(pinned_vk);
    if !ct_eq_32(&actual_pk_digest, pinned_pk_digest)
        || !ct_eq_32(&bound.issuer_pk_digest, pinned_pk_digest)
    {
        return Err(ForgeError::ParityGateFailed("ParityReport issuer key digest mismatch".into()));
    }
    let enc_sig = EncodedSignature::<MlDsa65>::try_from(bound.mldsa65_sig.as_slice())
        .map_err(|_| ForgeError::ParityGateFailed("invalid ML-DSA-65 signature encoding".into()))?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc_sig)
        .ok_or_else(|| ForgeError::ParityGateFailed("invalid ML-DSA-65 signature bytes".into()))?;
    if !pinned_vk.verify_with_context(&bound.signing_digest(), PARITY_REPORT_MLDSA_CTX, &sig) {
        return Err(ForgeError::ParityGateFailed("ML-DSA-65 signature verification failed".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use synth_transpile::{ViewParityMetrics, ALL_PARITY_VIEWS};

    fn valid_report() -> ParityReport {
        ParityReport {
            views: ALL_PARITY_VIEWS
                .iter()
                .map(|&view| ViewParityMetrics {
                    view,
                    silhouette_iou_bps: MIN_SILHOUETTE_IOU_BPS,
                    depth_iou_bps: MIN_DEPTH_IOU_BPS,
                    ms_ssim_bps: MIN_MS_SSIM_BPS,
                    ref_foreground_pixels: 120,
                    cand_foreground_pixels: 120,
                    inverted_normal_pixels: 0,
                    passed: true,
                })
                .collect(),
            thermal_sanity_passed: true,
            all_passed: true,
        }
    }

    #[test]
    fn rejects_duplicate_views_empty_fg_inverted_normals_and_low_thresholds() {
        assert!(validate_parity_passed(&valid_report()).is_ok());

        let mut dup = valid_report();
        dup.views[3].view = ParityView::FrontElevation;
        assert!(validate_parity_passed(&dup).is_err());

        let mut ref0 = valid_report();
        ref0.views[0].ref_foreground_pixels = 0;
        assert!(validate_parity_passed(&ref0).is_err());

        let mut cand0 = valid_report();
        cand0.views[1].cand_foreground_pixels = 0;
        assert!(validate_parity_passed(&cand0).is_err());

        let mut inv = valid_report();
        inv.views[2].inverted_normal_pixels = 1;
        assert!(validate_parity_passed(&inv).is_err());

        let mut low_sil = valid_report();
        low_sil.views[0].silhouette_iou_bps = MIN_SILHOUETTE_IOU_BPS - 1;
        assert!(validate_parity_passed(&low_sil).is_err());

        let mut low_depth = valid_report();
        low_depth.views[1].depth_iou_bps = MIN_DEPTH_IOU_BPS - 1;
        assert!(validate_parity_passed(&low_depth).is_err());

        let mut low_ssim = valid_report();
        low_ssim.views[2].ms_ssim_bps = MIN_MS_SSIM_BPS - 1;
        assert!(validate_parity_passed(&low_ssim).is_err());
    }

    #[test]
    fn signing_digest_binds_foreground_and_inverted_normal_counts() {
        let sk = ExpandedSigningKey::<MlDsa65>::from_seed(&[0x51u8; 32].into());
        let vk = sk.verifying_key();
        let pin = issuer_pk_digest_of(&vk);
        let bound = sign_bound_parity_report(valid_report(), b"src", b"vibe", &[], &sk).unwrap();
        let base_digest = bound.signing_digest();
        assert!(verify_bound_parity_report(&bound, b"src", b"vibe", &[], &vk, &pin).is_ok());

        let mut t_ref = bound.clone();
        t_ref.report.views[0].ref_foreground_pixels += 1;
        assert_ne!(t_ref.signing_digest(), base_digest);
        assert!(verify_bound_parity_report(&t_ref, b"src", b"vibe", &[], &vk, &pin).is_err());

        let mut t_cand = bound.clone();
        t_cand.report.views[0].cand_foreground_pixels += 1;
        assert_ne!(t_cand.signing_digest(), base_digest);
        assert!(verify_bound_parity_report(&t_cand, b"src", b"vibe", &[], &vk, &pin).is_err());

        let mut t_inv = bound.clone();
        t_inv.report.views[0].inverted_normal_pixels = 1;
        assert_ne!(t_inv.signing_digest(), base_digest);
        assert!(verify_bound_parity_report(&t_inv, b"src", b"vibe", &[], &vk, &pin).is_err());
    }
}
