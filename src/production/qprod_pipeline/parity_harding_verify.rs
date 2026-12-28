// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Fail-closed cryptographic validators for `synth-p64-forge` FIPS 204 `ML-DSA-65`-signed
//! 4-view parity reports and `h6-master-export` ITU-R BT.1702 / `OUT-05` Harding `< 3.0 Hz` receipts.

use qualia_core_db::crypto::network::mldsa::{
    keygen_from_seed, sign_deterministic, verify_with_context, MlDsaPublicKey, MlDsaSignature,
    MlDsaVariant,
};
use qualia_core_db::crypto::network::types::{ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Domain-separation context string for FIPS 204 `ML-DSA-65` 4-view parity signatures.
pub const PARITY_REPORT_MLDSA_CTX: &[u8] = b"synth-p64-forge/parity-report/v1";
const PARITY_REPORT_DIGEST_DOMAIN: &[u8] = b"synth-p64-forge/parity-digest/v1\0";

/// Strict ITU-R BT.1702 / `OUT-05` Harding ceiling (`< 3.0` flashes/sec).
pub const HARDING_STRICT_CEILING_HZ: f64 = 3.0;
/// `synth-transpile` 4-view silhouette IoU basis-points threshold (`92.00%`).
pub const PARITY_MIN_SILHOUETTE_IOU_BPS: u32 = 9_200;
/// `synth-transpile` 4-view depth IoU basis-points threshold (`92.00%`).
pub const PARITY_MIN_DEPTH_IOU_BPS: u32 = 9_200;
/// `synth-transpile` 4-view MS-SSIM basis-points threshold (`88.00%`).
pub const PARITY_MIN_MS_SSIM_BPS: u32 = 8_800;

const REQUIRED_PARITY_VIEWS: [&str; 4] = [
    "FrontElevation",
    "Isometric34",
    "OrthoTopDown",
    "HeroCloseUp",
];

#[derive(Debug, Clone, Copy)]
struct ParsedParityView {
    disc: u8,
    name: &'static str,
    silhouette_iou_bps: u32,
    depth_iou_bps: u32,
    ms_ssim_bps: u32,
    ref_foreground_pixels: u64,
    cand_foreground_pixels: u64,
    inverted_normal_pixels: u64,
}

/// Cryptographically verified 4-view parity summary bound into `QprodStage9ReleaseReceipt`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FourViewParityReceiptSummary {
    pub parity_receipt_sha256: String,
    pub source_scene_sha256: String,
    pub vibescript_sha256: String,
    pub rendered_views_sha256: String,
    pub issuer_pk_digest: String,
    pub mldsa65_signed: bool,
    pub view_count: usize,
    pub min_silhouette_iou_bps: u32,
    pub min_depth_iou_bps: u32,
    pub min_ms_ssim_bps: u32,
    pub total_inverted_normal_pixels: usize,
    pub thermal_sanity_passed: bool,
    pub all_passed: bool,
}

/// Verified ITU-R BT.1702 / `OUT-05` Harding `< 3.0 Hz` summary bound into `QprodStage9ReleaseReceipt`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HardingFlashReceiptSummary {
    pub harding_receipt_sha256: String,
    pub master_sha256_hex: String,
    pub fps: f64,
    pub frame_count: usize,
    pub general_flashes_peak_per_sec: f64,
    pub red_flashes_peak_per_sec: f64,
    pub ceiling_hz: f64,
    pub passed: bool,
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn hex_encode_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn decode_hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parse an exact-length non-zero byte buffer from a hex string or JSON `u8` array.
pub fn parse_exact_nonzero_bytes(
    val: &Value,
    expected_len: usize,
    field: &str,
) -> Result<Vec<u8>, String> {
    let bytes = if let Some(s) = val.as_str() {
        let t = s.trim();
        if t.len() != expected_len * 2 {
            return Err(format!(
                "{field}: expected {}-char hex ({expected_len} bytes), got {} chars",
                expected_len * 2,
                t.len()
            ));
        }
        let raw = t.as_bytes();
        let mut out = Vec::with_capacity(expected_len);
        for chunk in raw.chunks_exact(2) {
            let hi = decode_hex_nibble(chunk[0])
                .ok_or_else(|| format!("{field}: invalid hex digit"))?;
            let lo = decode_hex_nibble(chunk[1])
                .ok_or_else(|| format!("{field}: invalid hex digit"))?;
            out.push((hi << 4) | lo);
        }
        out
    } else if let Some(arr) = val.as_array() {
        if arr.len() != expected_len {
            return Err(format!(
                "{field}: expected {expected_len}-byte array, got {} elements",
                arr.len()
            ));
        }
        let mut out = Vec::with_capacity(expected_len);
        for (i, item) in arr.iter().enumerate() {
            let b = item
                .as_u64()
                .and_then(|n| u8::try_from(n).ok())
                .ok_or_else(|| format!("{field}[{i}]: expected u8 integer"))?;
            out.push(b);
        }
        out
    } else {
        return Err(format!("{field}: expected hex string or byte array"));
    };
    if bytes.iter().all(|&b| b == 0) {
        return Err(format!("{field}: all-zero byte buffer is forbidden"));
    }
    Ok(bytes)
}

/// Parse a non-zero 32-byte SHA-256 encoded either as a 64-char hex string or a 32-byte integer array.
pub fn parse_non_zero_sha256_value(val: &Value, field: &str) -> Result<String, String> {
    let raw = parse_exact_nonzero_bytes(val, 32, field)?;
    Ok(hex_encode_lower(&raw))
}

fn parse_and_validate_four_views(report_obj: &serde_json::Map<String, Value>) -> Result<Vec<ParsedParityView>, String> {
    let all_passed = report_obj
        .get("all_passed")
        .and_then(Value::as_bool)
        .ok_or("4-view parity report missing boolean 'all_passed'")?;
    let thermal_passed = report_obj
        .get("thermal_sanity_passed")
        .and_then(Value::as_bool)
        .ok_or("4-view parity report missing boolean 'thermal_sanity_passed'")?;
    if !all_passed || !thermal_passed {
        return Err(format!(
            "4-view parity gate failed: all_passed={all_passed}, thermal_sanity_passed={thermal_passed}"
        ));
    }

    let views = report_obj
        .get("views")
        .and_then(Value::as_array)
        .ok_or("4-view parity report missing 'views' array")?;
    if views.len() != 4 {
        return Err(format!("4-view parity report requires exactly 4 views, got {}", views.len()));
    }

    let mut ordered: BTreeMap<u8, ParsedParityView> = BTreeMap::new();
    for (idx, v) in views.iter().enumerate() {
        let vobj = v.as_object().ok_or_else(|| format!("views[{idx}] must be an object"))?;
        let view_raw = vobj
            .get("view")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("views[{idx}] missing 'view' name"))?;
        let (disc, static_name) = match view_raw {
            "FrontElevation" => (0u8, REQUIRED_PARITY_VIEWS[0]),
            "Isometric34" => (1u8, REQUIRED_PARITY_VIEWS[1]),
            "OrthoTopDown" => (2u8, REQUIRED_PARITY_VIEWS[2]),
            "HeroCloseUp" => (3u8, REQUIRED_PARITY_VIEWS[3]),
            _ => return Err(format!("views[{idx}] unknown ParityView '{view_raw}'")),
        };
        if ordered.contains_key(&disc) {
            return Err(format!("Duplicate ParityView '{static_name}' in 4-view parity report"));
        }
        let passed = vobj.get("passed").and_then(Value::as_bool).ok_or("missing passed")?;
        let u32_f = |k: &str| -> Result<u32, String> {
            vobj.get(k)
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| format!("views[{idx}] ({static_name}) missing '{k}'"))
        };
        let sil = u32_f("silhouette_iou_bps")?;
        let dep = u32_f("depth_iou_bps")?;
        let ssim = u32_f("ms_ssim_bps")?;
        let ref_px = vobj.get("ref_foreground_pixels").and_then(Value::as_u64).ok_or("missing ref_foreground_pixels")?;
        let cand_px = vobj.get("cand_foreground_pixels").and_then(Value::as_u64).ok_or("missing cand_foreground_pixels")?;
        let inv_nrm = vobj.get("inverted_normal_pixels").and_then(Value::as_u64).ok_or("missing inverted_normal_pixels")?;

        if !passed
            || ref_px == 0
            || cand_px == 0
            || inv_nrm != 0
            || sil < PARITY_MIN_SILHOUETTE_IOU_BPS
            || dep < PARITY_MIN_DEPTH_IOU_BPS
            || ssim < PARITY_MIN_MS_SSIM_BPS
        {
            return Err(format!(
                "4-view parity view '{static_name}' failed invariants (passed={passed}, sil={sil}, depth={dep}, ssim={ssim}, ref_px={ref_px}, cand_px={cand_px}, inv_nrm={inv_nrm})"
            ));
        }
        ordered.insert(
            disc,
            ParsedParityView {
                disc,
                name: static_name,
                silhouette_iou_bps: sil,
                depth_iou_bps: dep,
                ms_ssim_bps: ssim,
                ref_foreground_pixels: ref_px,
                cand_foreground_pixels: cand_px,
                inverted_normal_pixels: inv_nrm,
            },
        );
    }
    Ok(ordered.into_values().collect())
}

/// Deterministic canonical JSON bytes signed under [`PARITY_REPORT_MLDSA_CTX`].
pub(crate) fn build_canonical_parity_signing_bytes(
    source_sha: &str,
    vibe_sha: &str,
    views_sha: &str,
    issuer_pk_digest: &str,
    ordered_views: &[ParsedParityView],
) -> Vec<u8> {
    let view_entries: Vec<String> = ordered_views
        .iter()
        .map(|v| {
            format!(
                "{{\"cand_foreground_pixels\":{},\"depth_iou_bps\":{},\"inverted_normal_pixels\":{},\"ms_ssim_bps\":{},\"passed\":true,\"ref_foreground_pixels\":{},\"silhouette_iou_bps\":{},\"view\":\"{}\"}}",
                v.cand_foreground_pixels,
                v.depth_iou_bps,
                v.inverted_normal_pixels,
                v.ms_ssim_bps,
                v.ref_foreground_pixels,
                v.silhouette_iou_bps,
                v.name
            )
        })
        .collect();
    format!(
        "{{\"issuer_pk_digest\":\"{issuer_pk_digest}\",\"rendered_views_sha256\":\"{views_sha}\",\"report\":{{\"all_passed\":true,\"thermal_sanity_passed\":true,\"views\":[{}]}},\"source_scene_sha256\":\"{source_sha}\",\"vibescript_sha256\":\"{vibe_sha}\"}}",
        view_entries.join(",")
    )
    .into_bytes()
}

fn compute_p64_forge_blake3_digest(
    src: &[u8],
    vibe: &[u8],
    views_sha: &[u8],
    issuer_pk: &[u8],
    ordered_views: &[ParsedParityView],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(PARITY_REPORT_DIGEST_DOMAIN);
    h.update(src);
    h.update(vibe);
    h.update(views_sha);
    h.update(issuer_pk);
    h.update(&[1u8, 1u8]);
    h.update(&(ordered_views.len() as u32).to_le_bytes());
    for v in ordered_views {
        h.update(&[v.disc, 1u8]);
        h.update(&v.silhouette_iou_bps.to_le_bytes());
        h.update(&v.depth_iou_bps.to_le_bytes());
        h.update(&v.ms_ssim_bps.to_le_bytes());
        h.update(&v.ref_foreground_pixels.to_le_bytes());
        h.update(&v.cand_foreground_pixels.to_le_bytes());
        h.update(&v.inverted_normal_pixels.to_le_bytes());
    }
    *h.finalize().as_bytes()
}

/// Deterministically sign a 4-view parity report with FIPS 204 `ML-DSA-65` (`1,952`B PK + `3,309`B sig).
pub fn sign_canonical_four_view_parity_mldsa65(
    seed: &[u8; 32],
    report_val: &Value,
    source_scene_sha256: &str,
    vibescript_sha256: &str,
    rendered_views_sha256: &str,
) -> Result<Value, String> {
    let rep_obj = report_val
        .as_object()
        .ok_or("ParityReport value must be a JSON object")?;
    let ordered = parse_and_validate_four_views(rep_obj)?;
    let src = parse_non_zero_sha256_value(&Value::String(source_scene_sha256.into()), "source_scene_sha256")?;
    let vb = parse_non_zero_sha256_value(&Value::String(vibescript_sha256.into()), "vibescript_sha256")?;
    let rv = parse_non_zero_sha256_value(&Value::String(rendered_views_sha256.into()), "rendered_views_sha256")?;

    let (sk, pk) = keygen_from_seed(MlDsaVariant::MlDsa65, seed);
    let issuer_digest = sha256_hex(pk.as_bytes());
    let canonical_msg = build_canonical_parity_signing_bytes(&src, &vb, &rv, &issuer_digest, &ordered);
    let sig = sign_deterministic(&sk, &canonical_msg, PARITY_REPORT_MLDSA_CTX)
        .map_err(|_| "FIPS 204 ML-DSA-65 deterministic signing failed".to_string())?;

    Ok(json!({
        "report": report_val,
        "source_scene_sha256": src,
        "vibescript_sha256": vb,
        "rendered_views_sha256": rv,
        "issuer_pk_digest": issuer_digest,
        "mldsa65_pk": hex_encode_lower(pk.as_bytes()),
        "mldsa65_sig": hex_encode_lower(sig.as_bytes()),
    }))
}

/// Cryptographically validate a `synth-p64-forge` `BoundParityReport` JSON payload fail-closed.
/// Rejects unsigned bare `ParityReport` payloads and verifies exact 1,952B `ML-DSA-65` PK + 3,309B signature.
pub fn verify_four_view_parity_json(raw_bytes: &[u8]) -> Result<FourViewParityReceiptSummary, String> {
    let root: Value = serde_json::from_slice(raw_bytes)
        .map_err(|e| format!("Invalid 4-view parity JSON: {e}"))?;
    let obj = root
        .as_object()
        .ok_or_else(|| "4-view parity JSON must be an object".to_string())?;

    let report_obj = obj
        .get("report")
        .and_then(Value::as_object)
        .ok_or("Unsigned bare ParityReport rejected: signed BoundParityReport with 'report', 'mldsa65_pk', and 'mldsa65_sig' is mandatory")?;

    let req_bytes = |k: &str, len: usize| -> Result<Vec<u8>, String> {
        let v = obj.get(k).ok_or_else(|| format!("BoundParityReport missing '{k}'"))?;
        parse_exact_nonzero_bytes(v, len, k)
    };
    let src_bytes = req_bytes("source_scene_sha256", 32)?;
    let vb_bytes = req_bytes("vibescript_sha256", 32)?;
    let rv_bytes = req_bytes("rendered_views_sha256", 32)?;
    let issuer_bytes = req_bytes("issuer_pk_digest", 32)?;
    let pk_val = obj
        .get("mldsa65_pk")
        .or_else(|| obj.get("issuer_pk_hex"))
        .ok_or("BoundParityReport missing 1952-byte 'mldsa65_pk' public key")?;
    let pk_raw = parse_exact_nonzero_bytes(pk_val, ML_DSA_65_PK_LEN, "mldsa65_pk")?;
    let sig_raw = req_bytes("mldsa65_sig", ML_DSA_65_SIG_LEN)?;

    let src_hex = hex_encode_lower(&src_bytes);
    let vb_hex = hex_encode_lower(&vb_bytes);
    let rv_hex = hex_encode_lower(&rv_bytes);
    let issuer_hex = hex_encode_lower(&issuer_bytes);

    let pk_sha256_hex = sha256_hex(&pk_raw);
    let pk_blake3 = blake3::hash(&pk_raw);
    let matches_sha256 = issuer_hex == pk_sha256_hex;
    let matches_blake3 = issuer_bytes.as_slice() == pk_blake3.as_bytes();
    if !matches_sha256 && !matches_blake3 {
        return Err("BoundParityReport issuer_pk_digest does not match mldsa65_pk digest".into());
    }

    let ordered = parse_and_validate_four_views(report_obj)?;
    let pk = MlDsaPublicKey::try_from_slice(MlDsaVariant::MlDsa65, &pk_raw)
        .map_err(|_| "mldsa65_pk failed FIPS 204 ML-DSA-65 public-key decoding".to_string())?;
    let sig = MlDsaSignature::try_from_slice(MlDsaVariant::MlDsa65, &sig_raw)
        .map_err(|_| "mldsa65_sig failed FIPS 204 ML-DSA-65 signature decoding".to_string())?;

    let canonical_msg =
        build_canonical_parity_signing_bytes(&src_hex, &vb_hex, &rv_hex, &issuer_hex, &ordered);
    let verified_canonical =
        verify_with_context(&pk, &canonical_msg, PARITY_REPORT_MLDSA_CTX, &sig).is_ok();
    let verified_p64_digest = if !verified_canonical && matches_blake3 {
        let d = compute_p64_forge_blake3_digest(&src_bytes, &vb_bytes, &rv_bytes, &issuer_bytes, &ordered);
        verify_with_context(&pk, &d, PARITY_REPORT_MLDSA_CTX, &sig).is_ok()
    } else {
        false
    };
    if !verified_canonical && !verified_p64_digest {
        return Err("FIPS 204 ML-DSA-65 cryptographic signature verification FAILED on 4-view parity report".into());
    }

    let min_sil = ordered.iter().map(|v| v.silhouette_iou_bps).min().unwrap_or(0);
    let min_dep = ordered.iter().map(|v| v.depth_iou_bps).min().unwrap_or(0);
    let min_ssim = ordered.iter().map(|v| v.ms_ssim_bps).min().unwrap_or(0);

    Ok(FourViewParityReceiptSummary {
        parity_receipt_sha256: sha256_hex(raw_bytes),
        source_scene_sha256: src_hex,
        vibescript_sha256: vb_hex,
        rendered_views_sha256: rv_hex,
        issuer_pk_digest: issuer_hex,
        mldsa65_signed: true,
        view_count: 4,
        min_silhouette_iou_bps: min_sil,
        min_depth_iou_bps: min_dep,
        min_ms_ssim_bps: min_ssim,
        total_inverted_normal_pixels: 0,
        thermal_sanity_passed: true,
        all_passed: true,
    })
}

/// Validate an `h6-master-export` `h6_master.cmaf.json` fail-closed (`< 3.0 Hz` + mandatory `master_sha256_hex`).
pub fn verify_harding_safety_json(raw_bytes: &[u8]) -> Result<HardingFlashReceiptSummary, String> {
    let root: Value = serde_json::from_slice(raw_bytes)
        .map_err(|e| format!("Invalid Harding safety JSON: {e}"))?;
    let obj = root
        .as_object()
        .ok_or_else(|| "Harding safety JSON must be an object".to_string())?;

    let cmaf_node = obj.get("cmaf_manifest").and_then(Value::as_object).unwrap_or(obj);
    let master_sha = parse_non_zero_sha256_value(
        cmaf_node
            .get("master_sha256_hex")
            .ok_or("Harding safety receipt missing required 'master_sha256_hex' for Chronicle cross-binding")?,
        "master_sha256_hex",
    )?;
    if let Some(seam) = cmaf_node.get("seam_report").and_then(Value::as_object) {
        if seam.get("passed").and_then(Value::as_bool) != Some(true) {
            return Err("H6 master export seam_report.passed is not true".into());
        }
    }
    let harding_obj = cmaf_node
        .get("harding_safety")
        .and_then(Value::as_object)
        .unwrap_or(cmaf_node);

    let passed = harding_obj
        .get("passed")
        .and_then(Value::as_bool)
        .ok_or("Harding safety report missing boolean 'passed'")?;
    if !passed {
        return Err("OUT-05 Harding photosensitive safety report has passed=false".into());
    }
    let fps = harding_obj
        .get("fps")
        .and_then(Value::as_f64)
        .ok_or("Harding safety report missing numeric 'fps'")?;
    if !fps.is_finite() || fps <= 0.0 {
        return Err(format!("Harding safety report has invalid fps={fps}"));
    }
    let frame_count = harding_obj
        .get("frame_count")
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .ok_or("Harding safety report missing integer 'frame_count'")?;
    if frame_count < 2 {
        return Err(format!(
            "Harding safety report requires frame_count >= 2 temporal samples, got {frame_count}"
        ));
    }
    let gen_hz = harding_obj
        .get("general_flashes_peak_per_sec")
        .and_then(Value::as_f64)
        .ok_or("Harding safety report missing 'general_flashes_peak_per_sec'")?;
    let red_hz = harding_obj
        .get("red_flashes_peak_per_sec")
        .and_then(Value::as_f64)
        .ok_or("Harding safety report missing 'red_flashes_peak_per_sec'")?;
    if !gen_hz.is_finite() || !(0.0..HARDING_STRICT_CEILING_HZ).contains(&gen_hz) {
        return Err(format!(
            "OUT-05 Harding violation: general_flashes_peak_per_sec={gen_hz} must be in [0.0, 3.0) Hz"
        ));
    }
    if !red_hz.is_finite() || !(0.0..HARDING_STRICT_CEILING_HZ).contains(&red_hz) {
        return Err(format!(
            "OUT-05 Harding violation: red_flashes_peak_per_sec={red_hz} must be in [0.0, 3.0) Hz"
        ));
    }

    Ok(HardingFlashReceiptSummary {
        harding_receipt_sha256: sha256_hex(raw_bytes),
        master_sha256_hex: master_sha,
        fps,
        frame_count,
        general_flashes_peak_per_sec: gen_hz,
        red_flashes_peak_per_sec: red_hz,
        ceiling_hz: HARDING_STRICT_CEILING_HZ,
        passed: true,
    })
}
