// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Multi-threaded diagnostic imaging package: camera viewpoints, AOV modalities,
//! parallel PNG triage, pure-Rust light-box contact sheets, and `yaml-ld-q42/v2`
//! receipts bound to `PENDING_HUMAN_REVIEW`.

pub mod capture;
pub mod lightbox;
pub mod triage;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_2, PI};

pub use capture::{
    capture_10d_imaging_pack, run_batch_imaging_pack, triage_png_directory,
    validate_imaging_standpoint,
};
pub use lightbox::render_lightbox_png;
pub use triage::{triage_tiles_parallel, RawTile};

/// Canonical schema tag for JSON diagnostic imaging receipts.
pub const DIAGNOSTIC_IMAGING_SCHEMA: &str = "synth.diagnostic-imaging-package/v1";

/// Un-bypassable human review marker attached to every generated package.
pub const HUMAN_REVIEW_PENDING: &str = "PENDING_HUMAN_REVIEW";

/// Maximum camera pitch accepted by `webizen_render::NativeShot::validate()`.
pub const MAX_NATIVE_SHOT_PITCH_RAD: f32 = 1.45;

/// Minimum and maximum supported offscreen imaging resolutions (pixels per side).
pub const MIN_IMAGING_RESOLUTION: u32 = 128;
pub const MAX_IMAGING_RESOLUTION: u32 = 2048;

/// Standard diagnostic orbit viewpoints covering all six cardinal faces plus
/// front/back isometric three-quarter angles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImagingView {
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
    IsoFront,
    IsoBack,
}

impl ImagingView {
    /// Returns all eight standard diagnostic viewpoints in canonical order.
    pub fn all() -> &'static [ImagingView] {
        &[
            ImagingView::Front,
            ImagingView::Back,
            ImagingView::Left,
            ImagingView::Right,
            ImagingView::Top,
            ImagingView::Bottom,
            ImagingView::IsoFront,
            ImagingView::IsoBack,
        ]
    }

    /// Stable snake_case identifier for filenames, receipts, and headers.
    pub fn as_str(self) -> &'static str {
        match self {
            ImagingView::Front => "front",
            ImagingView::Back => "back",
            ImagingView::Left => "left",
            ImagingView::Right => "right",
            ImagingView::Top => "top",
            ImagingView::Bottom => "bottom",
            ImagingView::IsoFront => "iso_front",
            ImagingView::IsoBack => "iso_back",
        }
    }

    /// Parse a view name (case-insensitive, `-` and `_` treated equivalently).
    pub fn from_name(name: &str) -> Result<Self> {
        let norm = name.trim().to_ascii_lowercase().replace('-', "_");
        match norm.as_str() {
            "front" => Ok(ImagingView::Front),
            "back" | "rear" => Ok(ImagingView::Back),
            "left" => Ok(ImagingView::Left),
            "right" => Ok(ImagingView::Right),
            "top" | "above" | "dorsal" => Ok(ImagingView::Top),
            "bottom" | "below" | "ventral" => Ok(ImagingView::Bottom),
            "iso_front" | "isofront" | "three_quarter" | "3q_front" => Ok(ImagingView::IsoFront),
            "iso_back" | "isoback" | "3q_back" => Ok(ImagingView::IsoBack),
            other => bail!("unknown imaging view '{other}'"),
        }
    }

    /// Returns `(yaw_rad, pitch_rad)` with pitch strictly clamped inside `[-1.45, 1.45]`
    /// to satisfy `NativeShot::validate()`.
    pub fn yaw_pitch_rad(self) -> (f32, f32) {
        let (yaw, raw_pitch): (f32, f32) = match self {
            ImagingView::Front => (0.0, 0.08),
            ImagingView::Back => (PI, 0.08),
            ImagingView::Left => (-FRAC_PI_2, 0.08),
            ImagingView::Right => (FRAC_PI_2, 0.08),
            ImagingView::Top => (0.0, 1.42),
            ImagingView::Bottom => (0.0, -1.42),
            ImagingView::IsoFront => (0.72, 0.36),
            ImagingView::IsoBack => (0.72 + PI, 0.36),
        };
        (
            yaw,
            raw_pitch.clamp(-MAX_NATIVE_SHOT_PITCH_RAD, MAX_NATIVE_SHOT_PITCH_RAD),
        )
    }
}

/// Arbitrary Output Variable (AOV) diagnostic render modality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AovModality {
    Beauty,
    Albedo,
    Normal,
    Orm,
    Ao,
    Shadow,
    Indirect,
}

impl AovModality {
    /// Parse an AOV modality name case-insensitively.
    pub fn from_name(name: &str) -> Result<Self> {
        let norm = name.trim().to_ascii_lowercase().replace('-', "_");
        match norm.as_str() {
            "beauty" | "color" | "lit" => Ok(AovModality::Beauty),
            "albedo" | "basecolor" | "base_color" | "diffuse" => Ok(AovModality::Albedo),
            "normal" | "normals" => Ok(AovModality::Normal),
            "orm" | "roughness_metalness" => Ok(AovModality::Orm),
            "ao" | "ambient_occlusion" => Ok(AovModality::Ao),
            "shadow" | "shadows" => Ok(AovModality::Shadow),
            "indirect" | "gi" => Ok(AovModality::Indirect),
            other => bail!("unknown AOV modality '{other}'"),
        }
    }

    /// Stable lowercase identifier for filenames, receipts, and headers.
    pub fn as_str(self) -> &'static str {
        match self {
            AovModality::Beauty => "beauty",
            AovModality::Albedo => "albedo",
            AovModality::Normal => "normal",
            AovModality::Orm => "orm",
            AovModality::Ao => "ao",
            AovModality::Shadow => "shadow",
            AovModality::Indirect => "indirect",
        }
    }

    /// Default triage AOV trio (`beauty`, `albedo`, `normal`).
    pub fn default_triage() -> &'static [AovModality] {
        &[AovModality::Beauty, AovModality::Albedo, AovModality::Normal]
    }
}

/// Canonical orthogonal cross-section slice planes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlicePlane {
    Axial,
    Sagittal,
    Coronal,
}

impl SlicePlane {
    /// Stable lowercase identifier for slice plane names.
    pub fn as_str(self) -> &'static str {
        match self {
            SlicePlane::Axial => "axial",
            SlicePlane::Sagittal => "sagittal",
            SlicePlane::Coronal => "coronal",
        }
    }
}

/// Configuration for diagnostic imaging capture, triage, and batch execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticImagingConfig {
    pub resolution: u32,
    pub views: Vec<ImagingView>,
    pub modalities: Vec<AovModality>,
    pub slices: bool,
    pub workers: usize,
    pub max_islands: usize,
    pub emf_standpoint: String,
    pub emf_epistemic_class: String,
}

impl Default for DiagnosticImagingConfig {
    fn default() -> Self {
        Self {
            resolution: 512,
            views: ImagingView::all().to_vec(),
            modalities: AovModality::default_triage().to_vec(),
            slices: false,
            workers: 4,
            max_islands: 6,
            emf_standpoint: "HumanPhotopicD65".to_string(),
            emf_epistemic_class: "VIS_ONLY".to_string(),
        }
    }
}

impl DiagnosticImagingConfig {
    /// Validate configuration bounds before launching capture or triage.
    pub fn validate(&self) -> Result<()> {
        if !(MIN_IMAGING_RESOLUTION..=MAX_IMAGING_RESOLUTION).contains(&self.resolution) {
            bail!(
                "imaging resolution {} out of bounds ({MIN_IMAGING_RESOLUTION}..={MAX_IMAGING_RESOLUTION})",
                self.resolution
            );
        }
        if self.views.is_empty() {
            bail!("imaging config requires at least one view");
        }
        if self.modalities.is_empty() {
            bail!("imaging config requires at least one AOV modality");
        }
        Ok(())
    }
}

/// Per-tile triage outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TileStatus {
    Pass,
    Warn,
    Fail,
}

impl TileStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            TileStatus::Pass => "pass",
            TileStatus::Warn => "warn",
            TileStatus::Fail => "fail",
        }
    }
}

/// Quantitative diagnostic metrics and defect tags for a single rendered tile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TileTriageResult {
    pub label: String,
    pub view: String,
    pub modality: String,
    pub status: TileStatus,
    pub silhouette_coverage: f64,
    pub border_touch_ratio: f64,
    pub entropy: f64,
    pub unique_rgb: usize,
    pub rgb_stddev: f64,
    pub island_count: usize,
    pub black_void_ratio: f64,
    pub magenta_sentinel_ratio: f64,
    pub defects: Vec<String>,
    pub width: u32,
    pub height: u32,
    pub sha256: String,
    pub file: Option<String>,
}

/// Sealed summary receipt for a diagnostic imaging package.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticImagingReceipt {
    pub schema: String,
    pub asset: String,
    pub asset_sha256: String,
    pub emf_standpoint: String,
    pub emf_epistemic_class: String,
    pub resolution: u32,
    pub human_review_status: String,
    pub triage_passed: bool,
    pub front_back_diff_ratio: Option<f64>,
    pub tiles: Vec<TileTriageResult>,
    pub defects: Vec<String>,
    pub lightbox_path: Option<String>,
    pub yaml_path: Option<String>,
}

impl DiagnosticImagingReceipt {
    /// Construct a new receipt with canonical schema and `PENDING_HUMAN_REVIEW`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        asset: String,
        asset_sha256: String,
        emf_standpoint: String,
        emf_epistemic_class: String,
        resolution: u32,
        triage_passed: bool,
        front_back_diff_ratio: Option<f64>,
        tiles: Vec<TileTriageResult>,
        defects: Vec<String>,
        lightbox_path: Option<String>,
        yaml_path: Option<String>,
    ) -> Self {
        Self {
            schema: DIAGNOSTIC_IMAGING_SCHEMA.to_string(),
            asset,
            asset_sha256,
            emf_standpoint,
            emf_epistemic_class,
            resolution,
            human_review_status: HUMAN_REVIEW_PENDING.to_string(),
            triage_passed,
            front_back_diff_ratio,
            tiles,
            defects,
            lightbox_path,
            yaml_path,
        }
    }
}

#[derive(Serialize)]
struct YamlLdDiagnosticImagingDoc<'a> {
    #[serde(rename = "@context")]
    context: serde_json::Value,
    #[serde(rename = "@id")]
    id: String,
    #[serde(rename = "@type")]
    kind: &'static str,
    schema: &'static str,
    source_schema: &'a str,
    asset: &'a str,
    asset_sha256: &'a str,
    emf_standpoint: &'a str,
    emf_epistemic_class: &'a str,
    resolution: u32,
    human_review_status: &'a str,
    triage_passed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_back_diff_ratio: Option<f64>,
    multiscale_layers: &'static [&'static str],
    defects: &'a [String],
    tiles: &'a [TileTriageResult],
    #[serde(skip_serializing_if = "Option::is_none")]
    lightbox_path: &'a Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    yaml_path: &'a Option<String>,
}

/// Emit a canonical UTF-8 `yaml-ld-q42/v2` manifest serialized via `serde_yaml`
/// mapping `L0`–`L6` (including `L6QuantumPhysics`) and preserving
/// `PENDING_HUMAN_REVIEW`.
pub fn receipt_to_yaml_ld_q42(receipt: &DiagnosticImagingReceipt) -> Result<String> {
    let doc = YamlLdDiagnosticImagingDoc {
        context: serde_json::json!({
            "@vocab": "https://ns.civics.au/qualiadb/core#",
            "audit": "https://ns.civics.au/synth-audit/core#",
            "imaging": "https://ns.civics.au/synth-audit/imaging#"
        }),
        id: format!(
            "urn:synth:diagnostic-imaging:{}",
            slugify_id(&receipt.asset)
        ),
        kind: "DiagnosticImagingPackage",
        schema: "yaml-ld-q42/v2",
        source_schema: &receipt.schema,
        asset: &receipt.asset,
        asset_sha256: &receipt.asset_sha256,
        emf_standpoint: &receipt.emf_standpoint,
        emf_epistemic_class: &receipt.emf_epistemic_class,
        resolution: receipt.resolution,
        human_review_status: if receipt.human_review_status.is_empty() {
            HUMAN_REVIEW_PENDING
        } else {
            &receipt.human_review_status
        },
        triage_passed: receipt.triage_passed,
        front_back_diff_ratio: receipt.front_back_diff_ratio,
        multiscale_layers: crate::browser::preflight::formats::MULTISCALE_LAYERS,
        defects: &receipt.defects,
        tiles: &receipt.tiles,
        lightbox_path: &receipt.lightbox_path,
        yaml_path: &receipt.yaml_path,
    };
    let body = serde_yaml::to_string(&doc).context("failed to serialize imaging receipt YAML")?;
    Ok(format!("%YAML 1.2\n---\n{body}"))
}

fn slugify_id(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "asset".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_clamp_pitch_inside_native_shot_bounds() {
        assert_eq!(ImagingView::all().len(), 8);
        for &v in ImagingView::all() {
            let (yaw, pitch) = v.yaw_pitch_rad();
            assert!(yaw.is_finite());
            assert!(
                (-MAX_NATIVE_SHOT_PITCH_RAD..=MAX_NATIVE_SHOT_PITCH_RAD).contains(&pitch),
                "view {} pitch {pitch} out of bounds",
                v.as_str()
            );
            assert_eq!(ImagingView::from_name(v.as_str()).unwrap(), v);
        }
    }

    #[test]
    fn modalities_and_default_config_roundtrip() {
        let cfg = DiagnosticImagingConfig::default();
        assert_eq!(cfg.resolution, 512);
        assert_eq!(cfg.views.len(), 8);
        assert_eq!(cfg.modalities, AovModality::default_triage());
        assert_eq!(cfg.emf_standpoint, "HumanPhotopicD65");
        assert_eq!(cfg.emf_epistemic_class, "VIS_ONLY");
        cfg.validate().unwrap();
        for name in ["beauty", "albedo", "normal", "orm", "ao", "shadow", "indirect"] {
            let m = AovModality::from_name(name).unwrap();
            assert_eq!(m.as_str(), name);
        }
    }

    #[test]
    fn yaml_ld_q42_includes_l0_to_l6_and_pending_review() {
        let receipt = DiagnosticImagingReceipt::new(
            "test_asset.10d".into(),
            "00".repeat(32),
            "HumanPhotopicD65".into(),
            "VIS_ONLY".into(),
            512,
            true,
            Some(0.42),
            vec![],
            vec![],
            Some("lightbox.png".into()),
            Some("diagnostic-imaging-receipt.q42.yaml".into()),
        );
        let yaml = receipt_to_yaml_ld_q42(&receipt).unwrap();
        assert!(yaml.starts_with("%YAML 1.2\n---"));
        assert!(yaml.contains("L6QuantumPhysics"));
        assert!(yaml.contains("L0Continuum"));
        assert!(yaml.contains(HUMAN_REVIEW_PENDING));
        let parsed: serde_yaml::Value = serde_yaml::from_str(&yaml).unwrap();
        assert_eq!(parsed["schema"].as_str(), Some("yaml-ld-q42/v2"));
        assert_eq!(
            parsed["human_review_status"].as_str(),
            Some("PENDING_HUMAN_REVIEW")
        );
    }
}
