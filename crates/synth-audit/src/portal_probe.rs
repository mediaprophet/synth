// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! WP-6.2: 1-Asset QualiaPortal PBR / SSAO / HDR / Shadows Technical Capability Probe.
//!
//! Performs static WASM-bindgen JS export verification, loader texture-path checks,
//! real SHA-256 hashing of compiled WASM artifacts, and pixel-diff validation between
//! untextured and PBR-textured probe frames (zero JavaScript evaluation).

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::browser::visual::{diff_png_ratio, sha256_file};
use crate::vibe_runner::HUMAN_REVIEW_PENDING;

/// Schema identifier for QualiaPortal PBR capability probe receipts.
pub const PORTAL_PBR_PROBE_SCHEMA: &str = "synth.portal-pbr-probe/v1";

/// Required QualiaPortal JS/WASM exports for PBR, SSAO, HDR, shadows, sky, and water.
pub const REQUIRED_PORTAL_PBR_EXPORTS: &[&str] = &[
    "load_texture_encoded",
    "set_screen_space_ao_sample_count",
    "hdr_exposure_compensation",
    "set_white_balance",
    "set_shadows_enabled",
    "set_sky_preset",
    "set_water_surface",
];

/// Channel-delta threshold (`|dr| + |dg| + |db| >= 4`) used when comparing untextured vs PBR probe frames.
const PROBE_FRAME_CHANNEL_THRESHOLD: u16 = 4;

/// Result of checking a QualiaPortal JS glue file for required PBR/look-dev exports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortalExportCheck {
    pub present: Vec<String>,
    pub missing: Vec<String>,
    pub uses_colored_only_warning: bool,
}

/// Receipt emitted by `run_static_portal_probe` (schema `synth.portal-pbr-probe/v1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortalPbrProbeReceipt {
    pub schema: String,
    pub wasm_path: Option<String>,
    pub wasm_sha256: Option<String>,
    pub exports_verified: Vec<String>,
    pub missing_exports: Vec<String>,
    pub pbr_texture_modulation_diff: Option<f64>,
    pub ssao_available: bool,
    pub hdr_available: bool,
    pub shadows_available: bool,
    pub human_review_status: String,
    pub passed: bool,
    pub violations: Vec<String>,
}

#[inline]
fn is_js_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

/// Return `true` if `ident` appears in `haystack` bounded by non-identifier characters.
fn contains_identifier(haystack: &str, ident: &str) -> bool {
    if ident.is_empty() {
        return false;
    }
    let bytes = haystack.as_bytes();
    let ident_len = ident.len();
    let mut search_from = 0usize;
    while let Some(rel) = haystack[search_from..].find(ident) {
        let start = search_from + rel;
        let end = start + ident_len;
        let before_ok = start == 0 || !is_js_ident_byte(bytes[start - 1]);
        let after_ok = end == bytes.len() || !is_js_ident_byte(bytes[end]);
        if before_ok && after_ok {
            return true;
        }
        search_from = start + 1;
    }
    false
}

/// Return `false` when `source_text` invokes `load_assets_colored` without also referencing
/// `load_texture_encoded` (indicating a colored-only fallback path lacking PBR textures).
pub fn check_loader_uses_pbr_textures(source_text: &str) -> bool {
    let uses_colored = contains_identifier(source_text, "load_assets_colored");
    let uses_pbr_texture = contains_identifier(source_text, "load_texture_encoded");
    !(uses_colored && !uses_pbr_texture)
}

/// Read a QualiaPortal JS glue file and verify every entry in `REQUIRED_PORTAL_PBR_EXPORTS`
/// appears, flagging colored-only loaders (`load_assets_colored` without `load_texture_encoded`).
pub fn verify_portal_js_exports(js_path: &Path) -> Result<PortalExportCheck> {
    let text = std::fs::read_to_string(js_path)
        .with_context(|| format!("failed to read portal JS glue {}", js_path.display()))?;
    let mut present = Vec::new();
    let mut missing = Vec::new();
    for &export_name in REQUIRED_PORTAL_PBR_EXPORTS {
        if contains_identifier(&text, export_name) {
            present.push(export_name.to_string());
        } else {
            missing.push(export_name.to_string());
        }
    }
    let uses_colored_only_warning = !check_loader_uses_pbr_textures(&text);
    Ok(PortalExportCheck {
        present,
        missing,
        uses_colored_only_warning,
    })
}

/// Compare an untextured reference PNG against a PBR-textured probe PNG using
/// `diff_png_ratio` with channel-delta threshold `4`, failing closed if `ratio < min_diff`.
pub fn evaluate_probe_frames(untextured_png: &[u8], pbr_png: &[u8], min_diff: f64) -> Result<f64> {
    if !min_diff.is_finite() || min_diff < 0.0 || min_diff > 1.0 {
        bail!("invalid min_diff threshold {min_diff} (expected finite value in 0.0..=1.0)");
    }
    let ratio = diff_png_ratio(untextured_png, pbr_png, PROBE_FRAME_CHANNEL_THRESHOLD)?;
    if ratio < min_diff {
        bail!(
            "PBR texture modulation diff {ratio:.5} is below required minimum {min_diff:.5} (textures may not be modulated)"
        );
    }
    Ok(ratio)
}

/// Run the static QualiaPortal PBR/SSAO/HDR/shadows capability probe:
/// - verifies required JS exports via `verify_portal_js_exports`,
/// - computes real SHA-256 of `wasm_path` (if provided) via `sha256_file`,
/// - scans optional `loader_sources` via `check_loader_uses_pbr_textures`,
/// - records violations and returns a receipt marked `PENDING_HUMAN_REVIEW`.
pub fn run_static_portal_probe(
    portal_js: &Path,
    wasm_path: Option<&Path>,
    loader_sources: &[PathBuf],
) -> Result<PortalPbrProbeReceipt> {
    let exports = verify_portal_js_exports(portal_js)?;
    let (wasm_path_str, wasm_sha256) = match wasm_path {
        Some(wp) => (
            Some(wp.display().to_string()),
            Some(sha256_file(wp)?),
        ),
        None => (None, None),
    };

    let mut violations = Vec::new();
    for miss in &exports.missing {
        violations.push(format!(
            "missing required QualiaPortal export '{miss}' in {}",
            portal_js.display()
        ));
    }
    if exports.uses_colored_only_warning {
        violations.push(format!(
            "portal JS '{}' references load_assets_colored without load_texture_encoded",
            portal_js.display()
        ));
    }

    for src_path in loader_sources {
        let text = std::fs::read_to_string(src_path)
            .with_context(|| format!("failed to read loader source {}", src_path.display()))?;
        if !check_loader_uses_pbr_textures(&text) {
            violations.push(format!(
                "loader source '{}' invokes load_assets_colored without load_texture_encoded",
                src_path.display()
            ));
        }
    }

    let has = |name: &str| exports.present.iter().any(|e| e == name);
    let ssao_available = has("set_screen_space_ao_sample_count");
    let hdr_available = has("hdr_exposure_compensation") && has("set_white_balance");
    let shadows_available = has("set_shadows_enabled");
    let passed = violations.is_empty();

    Ok(PortalPbrProbeReceipt {
        schema: PORTAL_PBR_PROBE_SCHEMA.to_string(),
        wasm_path: wasm_path_str,
        wasm_sha256,
        exports_verified: exports.present,
        missing_exports: exports.missing,
        pbr_texture_modulation_diff: None,
        ssao_available,
        hdr_available,
        shadows_available,
        human_review_status: HUMAN_REVIEW_PENDING.to_string(),
        passed,
        violations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn make_solid_png(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut enc = png::Encoder::new(Cursor::new(&mut buf), w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header().unwrap();
            let mut pixels = Vec::with_capacity((w * h * 4) as usize);
            for _ in 0..(w * h) {
                pixels.extend_from_slice(&rgba);
            }
            writer.write_image_data(&pixels).unwrap();
        }
        buf
    }

    fn full_mock_js() -> String {
        let mut out = String::new();
        for name in REQUIRED_PORTAL_PBR_EXPORTS {
            out.push_str(&format!("export function {name}() {{ return 0; }}\n"));
        }
        out
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "synth-audit-portal-probe-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn check_loader_flags_colored_only_and_accepts_pbr() {
        assert!(!check_loader_uses_pbr_textures(
            "pub fn load() { portal.load_assets_colored(buf); }"
        ));
        assert!(check_loader_uses_pbr_textures(
            "pub fn load() { portal.load_assets_colored(buf); portal.load_texture_encoded(tex); }"
        ));
        assert!(check_loader_uses_pbr_textures(
            "pub fn load() { portal.load_texture_encoded(tex); }"
        ));
        assert!(check_loader_uses_pbr_textures(
            "pub fn noop() { /* neither referenced */ }"
        ));
        // Longer unrelated identifier must not mask colored-only usage.
        assert!(!check_loader_uses_pbr_textures(
            "portal.load_assets_colored(a); portal.fake_load_texture_encoded_helper(b);"
        ));
    }

    #[test]
    fn verify_portal_js_exports_detects_present_missing_and_substring_trap() {
        let dir = temp_dir("exports");
        let full_path = dir.join("full.js");
        std::fs::write(&full_path, full_mock_js()).unwrap();
        let ok = verify_portal_js_exports(&full_path).unwrap();
        assert_eq!(ok.present.len(), REQUIRED_PORTAL_PBR_EXPORTS.len());
        assert!(ok.missing.is_empty());
        assert!(!ok.uses_colored_only_warning);

        let partial_path = dir.join("partial.js");
        std::fs::write(
            &partial_path,
            "export function custom_load_texture_encoded_stub() {}\n\
             export function set_shadows_enabled() {}\n\
             export function load_assets_colored() {}\n",
        )
        .unwrap();
        let partial = verify_portal_js_exports(&partial_path).unwrap();
        assert!(partial.present.contains(&"set_shadows_enabled".to_string()));
        assert!(partial.missing.contains(&"load_texture_encoded".to_string()));
        assert!(partial.missing.contains(&"set_screen_space_ao_sample_count".to_string()));
        assert!(partial.uses_colored_only_warning);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn evaluate_probe_frames_passes_modulated_and_fails_flat() {
        let untextured = make_solid_png(16, 16, [120, 120, 120, 255]);
        let identical = make_solid_png(16, 16, [120, 120, 120, 255]);
        let modulated = make_solid_png(16, 16, [140, 120, 120, 255]);

        let err = evaluate_probe_frames(&untextured, &identical, 0.01).unwrap_err();
        assert!(err.to_string().contains("below required minimum"));

        let ratio = evaluate_probe_frames(&untextured, &modulated, 0.5).unwrap();
        assert!((ratio - 1.0).abs() < 1e-6);

        let bad_thresh = evaluate_probe_frames(&untextured, &modulated, f64::NAN);
        assert!(bad_thresh.is_err());
    }

    #[test]
    fn run_static_portal_probe_hashes_wasm_and_checks_loaders() {
        let dir = temp_dir("static");
        let js_path = dir.join("portal.js");
        let wasm_path = dir.join("portal_bg.wasm");
        let good_loader = dir.join("loader_ok.rs");
        let bad_loader = dir.join("loader_bad.rs");

        std::fs::write(&js_path, full_mock_js()).unwrap();
        std::fs::write(&wasm_path, b"\x00asm\x01\x00\x00\x00test-payload").unwrap();
        std::fs::write(
            &good_loader,
            "portal.load_assets_colored(x); portal.load_texture_encoded(t);",
        )
        .unwrap();
        std::fs::write(&bad_loader, "portal.load_assets_colored(x);").unwrap();

        let expected_sha = sha256_file(&wasm_path).unwrap();

        let pass_receipt =
            run_static_portal_probe(&js_path, Some(&wasm_path), &[good_loader.clone()]).unwrap();
        assert_eq!(pass_receipt.schema, "synth.portal-pbr-probe/v1");
        assert_eq!(pass_receipt.human_review_status, "PENDING_HUMAN_REVIEW");
        assert_eq!(pass_receipt.wasm_sha256.as_deref(), Some(expected_sha.as_str()));
        assert!(pass_receipt.ssao_available);
        assert!(pass_receipt.hdr_available);
        assert!(pass_receipt.shadows_available);
        assert!(pass_receipt.pbr_texture_modulation_diff.is_none());
        assert!(pass_receipt.passed);
        assert!(pass_receipt.violations.is_empty());

        let fail_receipt =
            run_static_portal_probe(&js_path, None, &[good_loader, bad_loader]).unwrap();
        assert!(!fail_receipt.passed);
        assert!(fail_receipt.wasm_sha256.is_none());
        assert_eq!(fail_receipt.violations.len(), 1);
        assert!(fail_receipt.violations[0].contains("load_assets_colored"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
