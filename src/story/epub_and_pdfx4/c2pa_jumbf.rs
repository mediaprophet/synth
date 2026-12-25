// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::crypto::network::qecp::{
    encode_signed_bundle87, sign_qecp87_deterministic, verify_signed_bundle87, QecpProof87,
    QecpPublicKey87, QecpSecretKey87, QECP_BUNDLE87_WIRE_LEN,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::utils::hex_encode;

/// C2PA JUMBF superbox type UUID (`63327061-0011-0010-8000-00aa00389b71`).
pub const C2PA_JUMBF_UUID: [u8; 16] = [
    0x63, 0x32, 0x70, 0x61, 0x00, 0x11, 0x00, 0x10, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

const C2PA_JUMBF_QECP_CTX: &[u8] = b"qualia:synth:story:c2pa-2.1-jumbf:qecp87:v1";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct C2pa21AssertionInput {
    pub title: String,
    pub attribution: String,
    pub project_did: String,
    pub license_spdx: String,
    pub media_type: String,
    pub generator: String,
    pub assertions_json: serde_json::Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VerifiedC2pa21JumbfStore {
    pub c2pa_uuid: [u8; 16],
    pub label: String,
    pub manifest_json: serde_json::Value,
    pub c2ma_payload: Vec<u8>,
    pub signer_public_key: QecpPublicKey87,
    pub signer_fingerprint32: [u8; 32],
    pub asset_blake3_hex: String,
}

fn bmff_box(fourcc: [u8; 4], payload: &[u8]) -> Result<Vec<u8>, String> {
    let total = u32::try_from(8usize.saturating_add(payload.len()))
        .map_err(|_| "ISO-BMFF box exceeds 32-bit box size".to_string())?;
    let mut out = Vec::with_capacity(total as usize);
    out.extend_from_slice(&total.to_be_bytes());
    out.extend_from_slice(&fourcc);
    out.extend_from_slice(payload);
    Ok(out)
}

fn parse_bmff_box(slice: &[u8]) -> Result<([u8; 4], &[u8], usize), String> {
    if slice.len() < 8 {
        return Err("truncated ISO-BMFF box header (< 8 bytes)".to_string());
    }
    let size = u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]) as usize;
    if size < 8 || size > slice.len() {
        return Err(format!(
            "invalid ISO-BMFF box size {size} for available slice length {}",
            slice.len()
        ));
    }
    let fourcc = [slice[4], slice[5], slice[6], slice[7]];
    Ok((fourcc, &slice[8..size], size))
}

fn compute_c2pa_binding_digest(
    uuid: &[u8; 16],
    label_with_nul: &[u8],
    c2ma_payload: &[u8],
) -> blake3::Hash {
    let mut hasher = blake3::Hasher::new_derive_key("qualia:c2pa:2.1:jumbf:binding:v1");
    hasher.update(uuid);
    hasher.update(&(label_with_nul.len() as u32).to_be_bytes());
    hasher.update(label_with_nul);
    hasher.update(&(c2ma_payload.len() as u64).to_be_bytes());
    hasher.update(c2ma_payload);
    hasher.finalize()
}

/// Build a binary **ISO-BMFF JUMBF** (`jumb` -> `jumd` with C2PA UUID `63327061-0011-0010-8000-00aa00389b71`
/// -> `c2ma` manifest assertions JSON -> `c2cs` signature box) signed with the author's real
/// **CNSA 2.0 QECP-87 (`Ed25519 + ML-DSA-87`)** key (`QecpSecretKey87`).
pub fn build_c2pa_21_jumbf_store(
    spec: &C2pa21AssertionInput,
    asset_bytes: &[u8],
    secret_key: &QecpSecretKey87,
) -> Result<Vec<u8>, String> {
    let pk = secret_key
        .public_key()
        .map_err(|e| format!("QECP-87 derive public key failed: {e:?}"))?;
    let pk_fp = pk.fingerprint32();
    let pk_fp_hex = hex_encode(&pk_fp);
    let asset_blake3_hex = blake3::hash(asset_bytes).to_hex().to_string();
    let asset_sha256_hex = hex_encode(Sha256::digest(asset_bytes).as_slice());

    let manifest_val = serde_json::json!({
        "c2pa_version": "2.1",
        "claim_generator": spec.generator,
        "title": spec.title,
        "attribution": spec.attribution,
        "project_did": spec.project_did,
        "license_spdx": spec.license_spdx,
        "media_type": spec.media_type,
        "permissive_commons_regime": "PC-PAYDOWN-1.0",
        "human_rights_grounding": ["UDHR_Art1", "UDHR_Art12", "UDHR_Art27_2", "ICESCR_Art15_1_c"],
        "signature_suite": "CNSA-2.0-QECP-87-Ed25519+ML-DSA-87",
        "signer_fingerprint_blake3": pk_fp_hex,
        "asset_bytes_len": asset_bytes.len(),
        "asset_blake3": asset_blake3_hex,
        "asset_sha256": asset_sha256_hex,
        "assertions": spec.assertions_json,
    });
    let c2ma_payload = serde_json::to_vec(&manifest_val).map_err(|e| e.to_string())?;

    let label_with_nul = b"c2pa\0";
    let mut jumd_payload = Vec::with_capacity(16 + 1 + label_with_nul.len());
    jumd_payload.extend_from_slice(&C2PA_JUMBF_UUID);
    jumd_payload.push(0x03u8); // toggles: requestable (0x01) | label present (0x02)
    jumd_payload.extend_from_slice(label_with_nul);

    let binding_digest =
        compute_c2pa_binding_digest(&C2PA_JUMBF_UUID, label_with_nul, &c2ma_payload);
    let mut proof = QecpProof87::zeroed();
    sign_qecp87_deterministic(
        secret_key,
        binding_digest.as_bytes(),
        C2PA_JUMBF_QECP_CTX,
        &mut proof,
    )
    .map_err(|e| format!("QECP-87 sign C2PA 2.1 JUMBF failed: {e:?}"))?;
    let mut c2cs_bundle = [0u8; QECP_BUNDLE87_WIRE_LEN];
    encode_signed_bundle87(&pk, &proof, &mut c2cs_bundle);

    let jumd_box = bmff_box(*b"jumd", &jumd_payload)?;
    let c2ma_box = bmff_box(*b"c2ma", &c2ma_payload)?;
    let c2cs_box = bmff_box(*b"c2cs", &c2cs_bundle)?;

    let mut super_body = Vec::with_capacity(jumd_box.len() + c2ma_box.len() + c2cs_box.len());
    super_body.extend_from_slice(&jumd_box);
    super_body.extend_from_slice(&c2ma_box);
    super_body.extend_from_slice(&c2cs_box);
    let jumbf = bmff_box(*b"jumb", &super_body)?;

    // Self-verify before returning
    let _ = verify_c2pa_21_jumbf_store(&jumbf, Some(asset_bytes), Some(&pk))?;
    Ok(jumbf)
}

/// Strictly parse and cryptographically verify a binary **ISO-BMFF JUMBF** C2PA 2.1 store signed with
/// **CNSA 2.0 QECP-87 (`Ed25519 + ML-DSA-87`)**, failing closed on any box framing, UUID, asset digest,
/// fingerprint, or dual-signature mismatch.
pub fn verify_c2pa_21_jumbf_store(
    jumbf_bytes: &[u8],
    expected_asset_bytes: Option<&[u8]>,
    pinned_public_key: Option<&QecpPublicKey87>,
) -> Result<VerifiedC2pa21JumbfStore, String> {
    let (top_fourcc, super_body, top_consumed) = parse_bmff_box(jumbf_bytes)?;
    if top_fourcc != *b"jumb" {
        return Err(format!(
            "expected top-level `jumb` JUMBF superbox, found `{}`",
            String::from_utf8_lossy(&top_fourcc)
        ));
    }
    if top_consumed != jumbf_bytes.len() {
        return Err("trailing bytes outside top-level `jumb` JUMBF superbox".to_string());
    }

    let mut cursor = 0usize;
    let mut saw_jumd = false;
    let mut uuid_out = [0u8; 16];
    let mut label_with_nul: Option<&[u8]> = None;
    let mut c2ma_payload: Option<&[u8]> = None;
    let mut c2cs_payload: Option<&[u8]> = None;

    while cursor < super_body.len() {
        let (fourcc, payload, consumed) = parse_bmff_box(&super_body[cursor..])?;
        if cursor == 0 && fourcc != *b"jumd" {
            return Err("first child box inside `jumb` superbox MUST be `jumd`".to_string());
        }
        match &fourcc {
            b"jumd" => {
                if saw_jumd {
                    return Err("duplicate `jumd` box in JUMBF superbox".to_string());
                }
                if payload.len() < 18 {
                    return Err("malformed `jumd` description box (< 18 bytes)".to_string());
                }
                if payload[0..16] != C2PA_JUMBF_UUID {
                    return Err("`jumd` UUID does not match C2PA 2.1 UUID".to_string());
                }
                if (payload[16] & 0x02) == 0 {
                    return Err("`jumd` missing required label-present toggle bit".to_string());
                }
                let raw_label = &payload[17..];
                if !raw_label.ends_with(&[0u8])
                    || raw_label[..raw_label.len() - 1].contains(&0u8)
                {
                    return Err("`jumd` label is not cleanly NUL-terminated UTF-8".to_string());
                }
                let _ = std::str::from_utf8(&raw_label[..raw_label.len() - 1])
                    .map_err(|_| "`jumd` label contains invalid UTF-8".to_string())?;
                uuid_out.copy_from_slice(&payload[0..16]);
                label_with_nul = Some(raw_label);
                saw_jumd = true;
            }
            b"c2ma" => {
                if c2ma_payload.is_some() {
                    return Err("duplicate `c2ma` box in JUMBF superbox".to_string());
                }
                c2ma_payload = Some(payload);
            }
            b"c2cs" => {
                if c2cs_payload.is_some() {
                    return Err("duplicate `c2cs` signature box in JUMBF superbox".to_string());
                }
                c2cs_payload = Some(payload);
            }
            other => {
                return Err(format!(
                    "unexpected JUMBF child box `{}`",
                    String::from_utf8_lossy(other)
                ));
            }
        }
        cursor += consumed;
    }

    let raw_label = label_with_nul.ok_or_else(|| "missing `jumd` box".to_string())?;
    let c2ma = c2ma_payload.ok_or_else(|| "missing `c2ma` manifest assertions box".to_string())?;
    let c2cs = c2cs_payload.ok_or_else(|| "missing `c2cs` QECP-87 signature box".to_string())?;

    let manifest_json: serde_json::Value = serde_json::from_slice(c2ma)
        .map_err(|e| format!("parse `c2ma` manifest JSON failed: {e}"))?;
    if manifest_json.get("c2pa_version").and_then(|v| v.as_str()) != Some("2.1") {
        return Err("C2PA `c2ma` payload missing `c2pa_version == \"2.1\"`".to_string());
    }
    let recorded_blake3 = manifest_json
        .get("asset_blake3")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "C2PA `c2ma` missing `asset_blake3`".to_string())?
        .to_string();
    let recorded_sha256 = manifest_json
        .get("asset_sha256")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "C2PA `c2ma` missing `asset_sha256`".to_string())?
        .to_string();
    let recorded_len = manifest_json
        .get("asset_bytes_len")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| "C2PA `c2ma` missing `asset_bytes_len`".to_string())?;
    let recorded_fp_hex = manifest_json
        .get("signer_fingerprint_blake3")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "C2PA `c2ma` missing `signer_fingerprint_blake3`".to_string())?
        .to_string();

    if let Some(asset) = expected_asset_bytes {
        if asset.len() as u64 != recorded_len {
            return Err(format!(
                "C2PA asset byte length mismatch: manifest={}, actual={}",
                recorded_len,
                asset.len()
            ));
        }
        let actual_b3 = blake3::hash(asset).to_hex().to_string();
        if actual_b3 != recorded_blake3 {
            return Err(format!(
                "C2PA asset BLAKE3 mismatch: manifest={recorded_blake3}, actual={actual_b3}"
            ));
        }
        let actual_sha = hex_encode(Sha256::digest(asset).as_slice());
        if actual_sha != recorded_sha256 {
            return Err(format!(
                "C2PA asset SHA-256 mismatch: manifest={recorded_sha256}, actual={actual_sha}"
            ));
        }
    }

    let binding_digest = compute_c2pa_binding_digest(&uuid_out, raw_label, c2ma);
    let expected_fp = pinned_public_key.map(QecpPublicKey87::fingerprint32);
    let verified_pk = verify_signed_bundle87(
        c2cs,
        binding_digest.as_bytes(),
        C2PA_JUMBF_QECP_CTX,
        expected_fp.as_ref(),
    )
    .map_err(|e| format!("C2PA `c2cs` QECP-87 dual-signature verification failed: {e:?}"))?;

    let verified_fp = verified_pk.fingerprint32();
    if hex_encode(&verified_fp) != recorded_fp_hex {
        return Err(
            "C2PA `c2cs` signer public key fingerprint does not match `c2ma` manifest".to_string(),
        );
    }
    if let Some(pinned) = pinned_public_key {
        if &verified_pk != pinned {
            return Err("C2PA `c2cs` signer public key does not match pinned key".to_string());
        }
    }

    let label = std::str::from_utf8(&raw_label[..raw_label.len() - 1])
        .unwrap_or("c2pa")
        .to_string();
    Ok(VerifiedC2pa21JumbfStore {
        c2pa_uuid: uuid_out,
        label,
        manifest_json,
        c2ma_payload: c2ma.to_vec(),
        signer_public_key: verified_pk,
        signer_fingerprint32: verified_fp,
        asset_blake3_hex: recorded_blake3.to_string(),
    })
}
