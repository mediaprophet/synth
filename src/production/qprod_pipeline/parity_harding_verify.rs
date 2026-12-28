// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Fail-closed JSON validators for `synth-p64-forge` 4-view parity reports and
//! `h6-master-export` ITU-R BT.1702 / `OUT-05` Harding `< 3.0 Hz` safety receipts.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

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

/// Verified 4-view parity summary bound into `QprodStage9ReleaseReceipt`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FourViewParityReceiptSummary {
    pub parity_receipt_sha256: String,
    pub source_scene_sha256: Option<String>,
    pub vibescript_sha256: Option<String>,
    pub rendered_views_sha256: Option<String>,
    pub issuer_pk_digest: Option<String>,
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
    pub master_sha256_hex: Option<String>,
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

/// Parse a non-zero 32-byte SHA-256 encoded either as a 64-char hex string or a 32-byte integer array.
pub fn parse_non_zero_sha256_value(val: &Value, field: &str) -> Result<String, String> {
    if let Some(s) = val.as_str() {
        let trimmed = s.trim();
        if trimmed.len() != 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("{field}: expected 64-char hex SHA-256, got '{trimmed}'"));
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.bytes().all(|b| b == b'0') {
            return Err(format!("{field}: all-zero SHA-256 digest is forbidden"));
        }
        return Ok(lower);
    }
    if let Some(arr) = val.as_array() {
        if arr.len() != 32 {
            return Err(format!("{field}: expected 32-byte array, got length {}", arr.len()));
        }
        let mut bytes = [0u8; 32];
        for (i, item) in arr.iter().enumerate() {
            let v = item
                .as_u64()
                .and_then(|n| u8::try_from(n).ok())
                .ok_or_else(|| format!("{field}[{i}]: expected u8 integer"))?;
            bytes[i] = v;
        }
        if bytes == [0u8; 32] {
            return Err(format!("{field}: all-zero 32-byte SHA-256 digest is forbidden"));
        }
        let mut out = String::with_capacity(64);
        for b in bytes {
            out.push_str(&format!("{b:02x}"));
        }
        return Ok(out);
    }
    Err(format!("{field}: expected 64-hex string or 32-byte array"))
}

fn validate_non_zero_mldsa65_sig(val: &Value) -> Result<(), String> {
    if let Some(s) = val.as_str() {
        let t = s.trim();
        if t.len() < 128 || t.len() % 2 != 0 || !t.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("mldsa65_sig: invalid hex signature encoding".into());
        }
        if t.bytes().all(|b| b == b'0') {
            return Err("mldsa65_sig: all-zero signature is forbidden".into());
        }
        return Ok(());
    }
    if let Some(arr) = val.as_array() {
        if arr.len() < 64 {
            return Err("mldsa65_sig: byte array too short".into());
        }
        let mut any_non_zero = false;
        for (i, item) in arr.iter().enumerate() {
            let b = item
                .as_u64()
                .and_then(|n| u8::try_from(n).ok())
                .ok_or_else(|| format!("mldsa65_sig[{i}]: expected u8"))?;
            if b != 0 {
                any_non_zero = true;
            }
        }
        if !any_non_zero {
            return Err("mldsa65_sig: all-zero signature is forbidden".into());
        }
        return Ok(());
    }
    Err("mldsa65_sig: expected hex string or byte array".into())
}

/// Validate a `synth-p64-forge` `BoundParityReport` (or `ParityReport`) JSON payload fail-closed.
pub fn verify_four_view_parity_json(raw_bytes: &[u8]) -> Result<FourViewParityReceiptSummary, String> {
    let root: Value = serde_json::from_slice(raw_bytes)
        .map_err(|e| format!("Invalid 4-view parity JSON: {e}"))?;
    let obj = root
        .as_object()
        .ok_or_else(|| "4-view parity JSON must be an object".to_string())?;

    let (report_obj, source_sha, vibe_sha, views_sha, issuer_sha, signed) =
        if let Some(rep_val) = obj.get("report") {
            let rep = rep_val
                .as_object()
                .ok_or_else(|| "BoundParityReport.report must be an object".to_string())?;
            let req_sha = |k: &str| -> Result<String, String> {
                parse_non_zero_sha256_value(
                    obj.get(k).ok_or_else(|| format!("BoundParityReport missing '{k}'"))?,
                    k,
                )
            };
            let src = req_sha("source_scene_sha256")?;
            let vb = req_sha("vibescript_sha256")?;
            let rv = req_sha("rendered_views_sha256")?;
            let pk = req_sha("issuer_pk_digest")?;
            let sig_val = obj
                .get("mldsa65_sig")
                .ok_or("BoundParityReport missing 'mldsa65_sig'")?;
            validate_non_zero_mldsa65_sig(sig_val)?;
            (rep, Some(src), Some(vb), Some(rv), Some(pk), true)
        } else {
            (obj, None, None, None, None, false)
        };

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

    let mut seen_views = BTreeSet::new();
    let mut min_sil = u32::MAX;
    let mut min_dep = u32::MAX;
    let mut min_ssim = u32::MAX;
    for (idx, v) in views.iter().enumerate() {
        let vobj = v.as_object().ok_or_else(|| format!("views[{idx}] must be an object"))?;
        let view_name = vobj
            .get("view")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("views[{idx}] missing 'view' name"))?;
        if !REQUIRED_PARITY_VIEWS.contains(&view_name) {
            return Err(format!("views[{idx}] unknown ParityView '{view_name}'"));
        }
        if !seen_views.insert(view_name.to_string()) {
            return Err(format!("Duplicate ParityView '{view_name}' in 4-view parity report"));
        }
        let passed = vobj.get("passed").and_then(Value::as_bool).ok_or("missing passed")?;
        let u32_f = |k: &str| -> Result<u32, String> {
            vobj.get(k)
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| format!("views[{idx}] ({view_name}) missing '{k}'"))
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
                "4-view parity view '{view_name}' failed invariants (passed={passed}, sil={sil}, depth={dep}, ssim={ssim}, ref_px={ref_px}, cand_px={cand_px}, inv_nrm={inv_nrm})"
            ));
        }
        min_sil = min_sil.min(sil);
        min_dep = min_dep.min(dep);
        min_ssim = min_ssim.min(ssim);
    }

    Ok(FourViewParityReceiptSummary {
        parity_receipt_sha256: sha256_hex(raw_bytes),
        source_scene_sha256: source_sha,
        vibescript_sha256: vibe_sha,
        rendered_views_sha256: views_sha,
        issuer_pk_digest: issuer_sha,
        mldsa65_signed: signed,
        view_count: 4,
        min_silhouette_iou_bps: min_sil,
        min_depth_iou_bps: min_dep,
        min_ms_ssim_bps: min_ssim,
        total_inverted_normal_pixels: 0,
        thermal_sanity_passed: true,
        all_passed: true,
    })
}

/// Validate an `h6-master-export` `h6_master.cmaf.json` (or standalone `HardingSafetyReport`) fail-closed (`< 3.0 Hz`).
pub fn verify_harding_safety_json(raw_bytes: &[u8]) -> Result<HardingFlashReceiptSummary, String> {
    let root: Value = serde_json::from_slice(raw_bytes)
        .map_err(|e| format!("Invalid Harding safety JSON: {e}"))?;
    let obj = root
        .as_object()
        .ok_or_else(|| "Harding safety JSON must be an object".to_string())?;

    let cmaf_node = obj.get("cmaf_manifest").and_then(Value::as_object).unwrap_or(obj);
    let (harding_obj, master_sha) = if let Some(hs) = cmaf_node.get("harding_safety") {
        let h_obj = hs.as_object().ok_or("cmaf_manifest.harding_safety must be an object")?;
        let m_sha = match cmaf_node.get("master_sha256_hex") {
            Some(v) => Some(parse_non_zero_sha256_value(v, "master_sha256_hex")?),
            None => None,
        };
        if let Some(seam) = cmaf_node.get("seam_report").and_then(Value::as_object) {
            if seam.get("passed").and_then(Value::as_bool) != Some(true) {
                return Err("H6 master export seam_report.passed is not true".into());
            }
        }
        (h_obj, m_sha)
    } else {
        (cmaf_node, None)
    };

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
