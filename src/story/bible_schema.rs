//! Webizen AI Synth — Volume I §4.2–4.4 Full Story Bible Schemas & Continuity State Ledger.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Protects the moral and material interests of natural-person authors (UDHR Art. 27(2) /
//! ICESCR Art. 15(1)(c)) and enforces fail-closed human-dignity consent and continuity gates.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use super::bible_and_script::{
    CharacterBibleEntry, LocationChronotopeEntry, StyleEmfBibleEntry,
};

// ============================================================================
// Digest Validation (SHA-256 & BLAKE3 — fail-closed against placeholder patterns)
// ============================================================================

/// Validates a 64-character hexadecimal digest (SHA-256 or BLAKE3) and rejects
/// synthetic/placeholder patterns (all-zeros, single-nibble fills, short periodic
/// repeats, sequential hex ramps, and zero-padded magic stubs).
pub fn validate_hex_digest_64(hex: &str, label: &str) -> Result<String, String> {
    let trimmed = hex.trim();
    if trimmed.len() != 64 {
        return Err(format!(
            "{label} must be exactly 64 hex characters (got {})",
            trimmed.len()
        ));
    }
    if !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("{label} contains non-hexadecimal characters"));
    }
    let lower = trimmed.to_ascii_lowercase();

    // Reject periodic repetitions of length 1, 2, 4, 8, or 16.
    for period in [1usize, 2, 4, 8, 16] {
        let unit = &lower[..period];
        if lower
            .as_bytes()
            .chunks_exact(period)
            .all(|chunk| chunk == unit.as_bytes())
        {
            return Err(format!(
                "{label} rejected: periodic placeholder pattern (period {period})"
            ));
        }
    }

    // Reject zero-padded stubs (e.g. `deadbeef000000...`).
    let zero_count = lower.bytes().filter(|&b| b == b'0').count();
    if zero_count >= 32 {
        return Err(format!(
            "{label} rejected: excessive zero nibbles ({zero_count}/64) indicates placeholder digest"
        ));
    }

    // Reject low-entropy synthetic fills (< 6 distinct hex digits across 64 nibbles).
    let mut seen = [false; 16];
    for b in lower.bytes() {
        let idx = match b {
            b'0'..=b'9' => (b - b'0') as usize,
            b'a'..=b'f' => (b - b'a' + 10) as usize,
            _ => unreachable!(),
        };
        seen[idx] = true;
    }
    let distinct = seen.iter().filter(|&&v| v).count();
    if distinct < 6 {
        return Err(format!(
            "{label} rejected: low-entropy placeholder digest ({distinct} distinct hex digits)"
        ));
    }

    // Reject ascending/descending hex ramp repetitions.
    if lower.matches("0123456789abcdef").count() >= 2
        || lower.matches("fedcba9876543210").count() >= 2
    {
        return Err(format!(
            "{label} rejected: sequential hex ramp placeholder digest"
        ));
    }

    Ok(lower)
}

/// Validates a 64-character SHA-256 hex digest with placeholder rejection.
pub fn validate_sha256_hex(hex: &str, label: &str) -> Result<String, String> {
    validate_hex_digest_64(hex, label)
}

/// Validates a 64-character BLAKE3 hex digest with placeholder rejection.
pub fn validate_blake3_hex(hex: &str, label: &str) -> Result<String, String> {
    validate_hex_digest_64(hex, label)
}

// ============================================================================
// §4.2 Character & Entity Continuity Bible (`story:CharacterSpec`)
// ============================================================================

fn default_turnaround_focal_mm() -> f32 {
    50.0
}

fn default_lora_weight() -> f32 {
    1.0
}

fn default_stride_cadence_hz() -> f32 {
    1.85
}

fn default_proxemic_radius_m() -> f32 {
    1.2
}

fn default_gesture_amplitude() -> f32 {
    1.0
}

fn default_shutter_angle_deg() -> f32 {
    180.0
}

fn default_target_lufs() -> f32 {
    -23.0
}

/// Calibrated multi-angle character turnaround plates with BLAKE3 content digests (Vol I §4.2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CharacterTurnaroundSheet {
    pub front_path: String,
    pub front_blake3: String,
    pub side_path: String,
    pub side_blake3: String,
    pub three_quarter_path: String,
    pub three_quarter_blake3: String,
    pub back_path: String,
    pub back_blake3: String,
    #[serde(default)]
    pub expression_sheet_path: Option<String>,
    #[serde(default)]
    pub expression_sheet_blake3: Option<String>,
    /// Calibration focal length in mm (`0.0` denotes orthographic projection).
    #[serde(default = "default_turnaround_focal_mm")]
    pub calibration_focal_mm: f32,
}

impl CharacterTurnaroundSheet {
    pub fn validate(&self, char_id: &str) -> Vec<BibleValidationIssue> {
        let mut issues = Vec::new();
        let angles = [
            ("front", &self.front_path, &self.front_blake3),
            ("side", &self.side_path, &self.side_blake3),
            (
                "three_quarter",
                &self.three_quarter_path,
                &self.three_quarter_blake3,
            ),
            ("back", &self.back_path, &self.back_blake3),
        ];
        for (angle, path, digest) in angles {
            if path.trim().is_empty() {
                issues.push(BibleValidationIssue::new(
                    "CharacterTurnaroundSheet",
                    char_id,
                    format!("turnaround `{angle}` path must not be empty"),
                ));
            }
            if let Err(e) = validate_blake3_hex(digest, &format!("turnaround.{angle}_blake3")) {
                issues.push(BibleValidationIssue::new(
                    "CharacterTurnaroundSheet",
                    char_id,
                    e,
                ));
            }
        }
        match (&self.expression_sheet_path, &self.expression_sheet_blake3) {
            (Some(p), Some(d)) => {
                if p.trim().is_empty() {
                    issues.push(BibleValidationIssue::new(
                        "CharacterTurnaroundSheet",
                        char_id,
                        "expression_sheet_path must not be empty when set",
                    ));
                }
                if let Err(e) = validate_blake3_hex(d, "turnaround.expression_sheet_blake3") {
                    issues.push(BibleValidationIssue::new(
                        "CharacterTurnaroundSheet",
                        char_id,
                        e,
                    ));
                }
            }
            (Some(_), None) | (None, Some(_)) => {
                issues.push(BibleValidationIssue::new(
                    "CharacterTurnaroundSheet",
                    char_id,
                    "expression_sheet_path and expression_sheet_blake3 must either both be present or both be absent",
                ));
            }
            (None, None) => {}
        }
        if !self.calibration_focal_mm.is_finite()
            || (self.calibration_focal_mm != 0.0
                && !(12.0..=300.0).contains(&self.calibration_focal_mm))
        {
            issues.push(BibleValidationIssue::new(
                "CharacterTurnaroundSheet",
                char_id,
                format!(
                    "calibration_focal_mm must be 0.0 (orthographic) or in [12.0, 300.0] (got {})",
                    self.calibration_focal_mm
                ),
            ));
        }
        issues
    }
}

/// Kind of pinned `.p64` or `.safetensors` conditioning model or adapter weight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum P64PinKind {
    EmbeddingDinov3,
    EmbeddingClip,
    EmbeddingSiglip,
    CharacterLora,
    VoiceAcousticVector,
    MotionBaseline,
}

impl P64PinKind {
    pub fn n3_iri(self) -> &'static str {
        match self {
            Self::EmbeddingDinov3 => "story:PinKindEmbeddingDinov3",
            Self::EmbeddingClip => "story:PinKindEmbeddingClip",
            Self::EmbeddingSiglip => "story:PinKindEmbeddingSiglip",
            Self::CharacterLora => "story:PinKindCharacterLora",
            Self::VoiceAcousticVector => "story:PinKindVoiceAcousticVector",
            Self::MotionBaseline => "story:PinKindMotionBaseline",
        }
    }
}

/// SHA-256-pinned `.p64` embedding or LoRA conditioning adapter (Vol I §4.2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct P64ModelPin {
    pub model_id: String,
    pub artifact_path: String,
    pub kind: P64PinKind,
    /// Strict 64-char SHA-256 hex digest (placeholder patterns are rejected fail-closed).
    pub sha256_hex: String,
    #[serde(default = "default_lora_weight")]
    pub adapter_weight: f32,
}

impl P64ModelPin {
    pub fn validate(&self, owner_id: &str) -> Vec<BibleValidationIssue> {
        let mut issues = Vec::new();
        if self.model_id.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "P64ModelPin",
                owner_id,
                "model_id must not be empty",
            ));
        }
        let path_trimmed = self.artifact_path.trim();
        if path_trimmed.is_empty()
            || !(path_trimmed.ends_with(".p64") || path_trimmed.ends_with(".safetensors"))
        {
            issues.push(BibleValidationIssue::new(
                "P64ModelPin",
                owner_id,
                format!(
                    "artifact_path `{}` must reference a `.p64` or `.safetensors` artifact",
                    self.artifact_path
                ),
            ));
        }
        if let Err(e) = validate_sha256_hex(
            &self.sha256_hex,
            &format!("p64_pin[{}].sha256_hex", self.model_id),
        ) {
            issues.push(BibleValidationIssue::new("P64ModelPin", owner_id, e));
        }
        if !self.adapter_weight.is_finite() || !(0.0..=2.0).contains(&self.adapter_weight) {
            issues.push(BibleValidationIssue::new(
                "P64ModelPin",
                owner_id,
                format!(
                    "adapter_weight must be finite in [0.0, 2.0] (got {})",
                    self.adapter_weight
                ),
            ));
        }
        issues
    }
}

/// Laban Movement Analysis (LMA) Effort & kinematic gait baseline (Vol I §4.2).
///
/// Each effort axis is normalized in `[-1.0, 1.0]`:
/// - `weight`: `-1.0` (Light) .. `+1.0` (Strong)
/// - `time`:   `-1.0` (Sustained) .. `+1.0` (Sudden)
/// - `space`:  `-1.0` (Indirect) .. `+1.0` (Direct)
/// - `flow`:   `-1.0` (Free) .. `+1.0` (Bound)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LabanEffortProfile {
    pub weight: f32,
    pub time: f32,
    pub space: f32,
    pub flow: f32,
    #[serde(default = "default_stride_cadence_hz")]
    pub stride_cadence_hz: f32,
    #[serde(default = "default_proxemic_radius_m")]
    pub proxemic_radius_m: f32,
    #[serde(default = "default_gesture_amplitude")]
    pub gesture_amplitude: f32,
}

impl LabanEffortProfile {
    pub fn validate(&self, char_id: &str) -> Vec<BibleValidationIssue> {
        let mut issues = Vec::new();
        for (axis, val) in [
            ("weight", self.weight),
            ("time", self.time),
            ("space", self.space),
            ("flow", self.flow),
        ] {
            if !val.is_finite() || !(-1.0..=1.0).contains(&val) {
                issues.push(BibleValidationIssue::new(
                    "LabanEffortProfile",
                    char_id,
                    format!("Laban `{axis}` must be finite in [-1.0, 1.0] (got {val})"),
                ));
            }
        }
        if !self.stride_cadence_hz.is_finite() || !(0.2..=4.0).contains(&self.stride_cadence_hz) {
            issues.push(BibleValidationIssue::new(
                "LabanEffortProfile",
                char_id,
                format!(
                    "stride_cadence_hz must be finite in [0.2, 4.0] (got {})",
                    self.stride_cadence_hz
                ),
            ));
        }
        if !self.proxemic_radius_m.is_finite() || !(0.2..=10.0).contains(&self.proxemic_radius_m) {
            issues.push(BibleValidationIssue::new(
                "LabanEffortProfile",
                char_id,
                format!(
                    "proxemic_radius_m must be finite in [0.2, 10.0] (got {})",
                    self.proxemic_radius_m
                ),
            ));
        }
        if !self.gesture_amplitude.is_finite() || !(0.0..=2.0).contains(&self.gesture_amplitude) {
            issues.push(BibleValidationIssue::new(
                "LabanEffortProfile",
                char_id,
                format!(
                    "gesture_amplitude must be finite in [0.0, 2.0] (got {})",
                    self.gesture_amplitude
                ),
            ));
        }
        issues
    }
}

/// Vocal timbre & prosody performance signature (Vol I §4.2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VocalTimbreProfile {
    pub profile_id: String,
    pub fundamental_hz: f32,
    pub formant_shift_semitones: f32,
    pub breathiness: f32,
    pub speaking_rate_wpm: u16,
    /// `true` for a pure-synthetic vocal-tract parameter vector; `false` when derived from a
    /// natural person's recorded voice (which requires a QECP-87 consent grant).
    pub is_synthetic_vocal_tract: bool,
    #[serde(default)]
    pub qac_reference_uri: Option<String>,
}

impl VocalTimbreProfile {
    pub fn validate(&self, char_id: &str) -> Vec<BibleValidationIssue> {
        let mut issues = Vec::new();
        if self.profile_id.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "VocalTimbreProfile",
                char_id,
                "vocal timbre profile_id must not be empty",
            ));
        }
        if !self.fundamental_hz.is_finite() || !(50.0..=600.0).contains(&self.fundamental_hz) {
            issues.push(BibleValidationIssue::new(
                "VocalTimbreProfile",
                char_id,
                format!(
                    "fundamental_hz must be finite in [50.0, 600.0] (got {})",
                    self.fundamental_hz
                ),
            ));
        }
        if !self.formant_shift_semitones.is_finite()
            || !(-12.0..=12.0).contains(&self.formant_shift_semitones)
        {
            issues.push(BibleValidationIssue::new(
                "VocalTimbreProfile",
                char_id,
                format!(
                    "formant_shift_semitones must be finite in [-12.0, 12.0] (got {})",
                    self.formant_shift_semitones
                ),
            ));
        }
        if !self.breathiness.is_finite() || !(0.0..=1.0).contains(&self.breathiness) {
            issues.push(BibleValidationIssue::new(
                "VocalTimbreProfile",
                char_id,
                format!(
                    "breathiness must be finite in [0.0, 1.0] (got {})",
                    self.breathiness
                ),
            ));
        }
        if !(60..=260).contains(&self.speaking_rate_wpm) {
            issues.push(BibleValidationIssue::new(
                "VocalTimbreProfile",
                char_id,
                format!(
                    "speaking_rate_wpm must be in [60, 260] (got {})",
                    self.speaking_rate_wpm
                ),
            ));
        }
        issues
    }
}

/// Full Volume I §4.2 Character Bible specification extending `CharacterBibleEntry`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CharacterBibleSpecV2 {
    #[serde(flatten)]
    pub core: CharacterBibleEntry,
    pub role_id: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub ssm1_morphology_uri: Option<String>,
    #[serde(default)]
    pub mrp1_facs52_uri: Option<String>,
    pub turnaround_sheet: CharacterTurnaroundSheet,
    #[serde(default)]
    pub model_pins: Vec<P64ModelPin>,
    pub laban_effort: LabanEffortProfile,
    pub vocal_timbre: VocalTimbreProfile,
    #[serde(default)]
    pub chromophore_swatches: Vec<OklchChromophoreSwatch>,
    /// Mandatory QECP-87 (`Ed25519 + ML-DSA-87`) signed consent bundle file path for living
    /// natural persons (or voice derived from a natural person).
    #[serde(default)]
    pub qecp87_consent_file_ref: Option<String>,
}

impl CharacterBibleSpecV2 {
    /// Returns the effective QECP-87 consent file reference from either `qecp87_consent_file_ref`
    /// or `core.qecp_consent_file`.
    pub fn effective_consent_file_ref(&self) -> Option<&str> {
        self.qecp87_consent_file_ref
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                self.core
                    .qecp_consent_file
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
            })
    }

    pub fn validate(&self) -> Vec<BibleValidationIssue> {
        let mut issues = Vec::new();
        let id = self.core.id.as_str();
        if id.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "CharacterBibleSpecV2",
                "<missing-id>",
                "character core.id must not be empty",
            ));
        }
        if self.core.name.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "CharacterBibleSpecV2",
                id,
                "character core.name must not be empty",
            ));
        }
        if self.role_id.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "CharacterBibleSpecV2",
                id,
                "role_id must not be empty",
            ));
        }

        // Human-dignity / living natural person guardrails (Vol I §1.3 & §4.2).
        if self.core.depicts_living_natural_person {
            if self.core.typed_as_owl_thing_or_artifact {
                issues.push(BibleValidationIssue::new(
                    "CharacterBibleSpecV2",
                    id,
                    "living natural person must be modeled via bio:NaturalPersonShape, never owl:Thing or PhysicalArtifact",
                ));
            }
            if self.core.consent_revoked {
                issues.push(BibleValidationIssue::new(
                    "CharacterBibleSpecV2",
                    id,
                    "consent_revoked is true for living natural person; failing closed",
                ));
            }
            if !(self.core.qecp_ed25519_verified && self.core.qecp_ml_dsa_87_verified) {
                issues.push(BibleValidationIssue::new(
                    "CharacterBibleSpecV2",
                    id,
                    "living natural person requires verified CNSA 2.0 QECP-87 (Ed25519 + ML-DSA-87) consent",
                ));
            }
            match self.effective_consent_file_ref() {
                Some(path) if path.trim().ends_with(".qecp") => {}
                Some(path) => {
                    issues.push(BibleValidationIssue::new(
                        "CharacterBibleSpecV2",
                        id,
                        format!(
                            "qecp87_consent_file_ref `{path}` must reference a signed `.qecp` consent bundle"
                        ),
                    ));
                }
                None => {
                    issues.push(BibleValidationIssue::new(
                        "CharacterBibleSpecV2",
                        id,
                        "living natural person requires mandatory QECP-87 `.qecp` consent file reference",
                    ));
                }
            }
        } else if !self.vocal_timbre.is_synthetic_vocal_tract {
            // Even for fictional avatars, a voice derived from a real performer requires consent.
            if self.core.consent_revoked {
                issues.push(BibleValidationIssue::new(
                    "CharacterBibleSpecV2",
                    id,
                    "voice performer consent is revoked; failing closed",
                ));
            }
            if !(self.core.qecp_ed25519_verified && self.core.qecp_ml_dsa_87_verified) {
                issues.push(BibleValidationIssue::new(
                    "CharacterBibleSpecV2",
                    id,
                    "living natural person requires verified CNSA 2.0 QECP-87 (Ed25519 + ML-DSA-87) consent",
                ));
            }
            match self.effective_consent_file_ref() {
                Some(path) if path.trim().ends_with(".qecp") => {}
                _ => {
                    issues.push(BibleValidationIssue::new(
                        "CharacterBibleSpecV2",
                        id,
                        "non-synthetic voice profile requires a QECP-87 `.qecp` performer consent file reference",
                    ));
                }
            }
        }

        issues.extend(self.turnaround_sheet.validate(id));
        for pin in &self.model_pins {
            issues.extend(pin.validate(id));
        }
        issues.extend(self.laban_effort.validate(id));
        issues.extend(self.vocal_timbre.validate(id));
        for swatch in &self.chromophore_swatches {
            issues.extend(swatch.validate(id));
        }
        issues
    }
}

// ============================================================================
// §4.3 Visual, Optical & Sonic Style Bible (`story:StyleBibleSpec`)
// ============================================================================

/// Perceptual Oklch swatch bound to a physical `.emf` v4 chromophore URI (Vol I §4.2–4.3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OklchChromophoreSwatch {
    pub swatch_id: String,
    /// Perceptual lightness `L` in `[0.0, 1.0]`.
    pub lightness_l: f32,
    /// Perceptual chroma `C` in `[0.0, 0.45]`.
    pub chroma_c: f32,
    /// Perceptual hue angle `h` in `[0.0, 360.0]`.
    pub hue_deg: f32,
    /// Physical chromophore / spectral profile URI (e.g. `qualia://emf/chromophore/...`).
    pub chromophore_uri: String,
}

impl OklchChromophoreSwatch {
    pub fn validate(&self, owner_id: &str) -> Vec<BibleValidationIssue> {
        let mut issues = Vec::new();
        if self.swatch_id.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "OklchChromophoreSwatch",
                owner_id,
                "swatch_id must not be empty",
            ));
        }
        if !self.lightness_l.is_finite() || !(0.0..=1.0).contains(&self.lightness_l) {
            issues.push(BibleValidationIssue::new(
                "OklchChromophoreSwatch",
                owner_id,
                format!(
                    "swatch `{}` lightness_l must be finite in [0.0, 1.0] (got {})",
                    self.swatch_id, self.lightness_l
                ),
            ));
        }
        if !self.chroma_c.is_finite() || !(0.0..=0.45).contains(&self.chroma_c) {
            issues.push(BibleValidationIssue::new(
                "OklchChromophoreSwatch",
                owner_id,
                format!(
                    "swatch `{}` chroma_c must be finite in [0.0, 0.45] (got {})",
                    self.swatch_id, self.chroma_c
                ),
            ));
        }
        if !self.hue_deg.is_finite() || !(0.0..=360.0).contains(&self.hue_deg) {
            issues.push(BibleValidationIssue::new(
                "OklchChromophoreSwatch",
                owner_id,
                format!(
                    "swatch `{}` hue_deg must be finite in [0.0, 360.0] (got {})",
                    self.swatch_id, self.hue_deg
                ),
            ));
        }
        let uri = self.chromophore_uri.trim();
        if uri.is_empty() || uri.starts_with('#') || !uri.contains(':') {
            issues.push(BibleValidationIssue::new(
                "OklchChromophoreSwatch",
                owner_id,
                format!(
                    "swatch `{}` chromophore_uri `{}` must be a valid physical chromophore URI (not raw hex)",
                    self.swatch_id, self.chromophore_uri
                ),
            ));
        }
        issues
    }
}

/// Reference to a tetrahedral `.cube` 3D Show LUT with validated grid size (17/33/65) and BLAKE3.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CubeLut3dRef {
    pub lut_id: String,
    pub path: String,
    /// Must be one of the canonical tetrahedral LUT dimensions: `17`, `33`, or `65`.
    pub grid_size: u16,
    pub blake3_hex: String,
}

impl CubeLut3dRef {
    pub fn validate(&self, style_id: &str) -> Vec<BibleValidationIssue> {
        let mut issues = Vec::new();
        if self.lut_id.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "CubeLut3dRef",
                style_id,
                "lut_id must not be empty",
            ));
        }
        let path = self.path.trim();
        if path.is_empty() || !path.ends_with(".cube") {
            issues.push(BibleValidationIssue::new(
                "CubeLut3dRef",
                style_id,
                format!("CubeLut3dRef path `{}` must end with `.cube`", self.path),
            ));
        }
        if !matches!(self.grid_size, 17 | 33 | 65) {
            issues.push(BibleValidationIssue::new(
                "CubeLut3dRef",
                style_id,
                format!(
                    "CubeLut3dRef grid_size must be 17, 33, or 65 (got {})",
                    self.grid_size
                ),
            ));
        }
        if let Err(e) = validate_blake3_hex(&self.blake3_hex, "show_lut.blake3_hex") {
            issues.push(BibleValidationIssue::new("CubeLut3dRef", style_id, e));
        }
        issues
    }
}

/// Virtual cinematography & curated optical lens kit (Vol I §4.3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpticalLensKitSpec {
    pub kit_id: String,
    pub focal_lengths_mm: Vec<f32>,
    pub t_stop: f32,
    /// `1.0` for spherical primes, `1.33`/`1.5`/`2.0` for anamorphic optics.
    pub anamorphic_squeeze: f32,
    pub sensor_width_mm: f32,
    pub sensor_height_mm: f32,
    #[serde(default = "default_shutter_angle_deg")]
    pub shutter_angle_deg: f32,
}

impl OpticalLensKitSpec {
    pub fn validate(&self, style_id: &str) -> Vec<BibleValidationIssue> {
        let mut issues = Vec::new();
        if self.kit_id.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "OpticalLensKitSpec",
                style_id,
                "kit_id must not be empty",
            ));
        }
        if self.focal_lengths_mm.is_empty() {
            issues.push(BibleValidationIssue::new(
                "OpticalLensKitSpec",
                style_id,
                "focal_lengths_mm must contain at least one calibrated focal length",
            ));
        }
        for &fl in &self.focal_lengths_mm {
            if !fl.is_finite() || !(8.0..=600.0).contains(&fl) {
                issues.push(BibleValidationIssue::new(
                    "OpticalLensKitSpec",
                    style_id,
                    format!("focal length must be finite in [8.0, 600.0] mm (got {fl})"),
                ));
            }
        }
        if !self.t_stop.is_finite() || !(0.95..=32.0).contains(&self.t_stop) {
            issues.push(BibleValidationIssue::new(
                "OpticalLensKitSpec",
                style_id,
                format!("t_stop must be finite in [0.95, 32.0] (got {})", self.t_stop),
            ));
        }
        if !self.anamorphic_squeeze.is_finite() || !(1.0..=2.5).contains(&self.anamorphic_squeeze) {
            issues.push(BibleValidationIssue::new(
                "OpticalLensKitSpec",
                style_id,
                format!(
                    "anamorphic_squeeze must be finite in [1.0, 2.5] (got {})",
                    self.anamorphic_squeeze
                ),
            ));
        }
        if !self.sensor_width_mm.is_finite() || !(4.0..=70.0).contains(&self.sensor_width_mm) {
            issues.push(BibleValidationIssue::new(
                "OpticalLensKitSpec",
                style_id,
                format!(
                    "sensor_width_mm must be finite in [4.0, 70.0] (got {})",
                    self.sensor_width_mm
                ),
            ));
        }
        if !self.sensor_height_mm.is_finite() || !(3.0..=56.0).contains(&self.sensor_height_mm) {
            issues.push(BibleValidationIssue::new(
                "OpticalLensKitSpec",
                style_id,
                format!(
                    "sensor_height_mm must be finite in [3.0, 56.0] (got {})",
                    self.sensor_height_mm
                ),
            ));
        }
        if !self.shutter_angle_deg.is_finite()
            || !(11.25..=360.0).contains(&self.shutter_angle_deg)
        {
            issues.push(BibleValidationIssue::new(
                "OpticalLensKitSpec",
                style_id,
                format!(
                    "shutter_angle_deg must be finite in [11.25, 360.0] (got {})",
                    self.shutter_angle_deg
                ),
            ));
        }
        issues
    }
}

/// Sonic & musical direction specification for `.qac` acoustic stems (Vol I §4.3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SonicDirectionQacSpec {
    pub reverb_rt60_s: f32,
    pub noise_floor_dbfs: f32,
    pub motif_bpm: f32,
    /// Target integrated loudness in LUFS (defaults to `-23.0` EBU R128 broadcast).
    #[serde(default = "default_target_lufs")]
    pub target_lufs: f32,
    #[serde(default)]
    pub musical_key: Option<String>,
    #[serde(default)]
    pub earcon_palette_uri: Option<String>,
}

impl SonicDirectionQacSpec {
    pub fn validate(&self, style_id: &str) -> Vec<BibleValidationIssue> {
        let mut issues = Vec::new();
        if !self.reverb_rt60_s.is_finite() || !(0.05..=12.0).contains(&self.reverb_rt60_s) {
            issues.push(BibleValidationIssue::new(
                "SonicDirectionQacSpec",
                style_id,
                format!(
                    "reverb_rt60_s must be finite in [0.05, 12.0] s (got {})",
                    self.reverb_rt60_s
                ),
            ));
        }
        if !self.noise_floor_dbfs.is_finite()
            || !(-120.0..=-30.0).contains(&self.noise_floor_dbfs)
        {
            issues.push(BibleValidationIssue::new(
                "SonicDirectionQacSpec",
                style_id,
                format!(
                    "noise_floor_dbfs must be finite in [-120.0, -30.0] dBFS (got {})",
                    self.noise_floor_dbfs
                ),
            ));
        }
        if !self.motif_bpm.is_finite() || !(30.0..=240.0).contains(&self.motif_bpm) {
            issues.push(BibleValidationIssue::new(
                "SonicDirectionQacSpec",
                style_id,
                format!(
                    "motif_bpm must be finite in [30.0, 240.0] (got {})",
                    self.motif_bpm
                ),
            ));
        }
        if !self.target_lufs.is_finite() || !(-30.0..=-10.0).contains(&self.target_lufs) {
            issues.push(BibleValidationIssue::new(
                "SonicDirectionQacSpec",
                style_id,
                format!(
                    "target_lufs must be finite in [-30.0, -10.0] LUFS (got {})",
                    self.target_lufs
                ),
            ));
        }
        issues
    }
}

/// Aesthetic & rendering execution modality (Vol I §4.3 & §6.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RenderModalityV2 {
    ModeACg3dNative,
    ModeBHybrid3dGuidedVideo,
    ModeCStylized2dMotionGraphics,
}

impl RenderModalityV2 {
    pub fn n3_iri(self) -> &'static str {
        match self {
            Self::ModeACg3dNative => "story:ModeCg3dNative",
            Self::ModeBHybrid3dGuidedVideo => "story:ModeHybrid3dGuidedVideo",
            Self::ModeCStylized2dMotionGraphics => "story:Mode2dMotionGraphics",
        }
    }
}

/// Full Volume I §4.3 Visual, Optical & Sonic Style Bible extending `StyleEmfBibleEntry`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StyleBibleSpecV2 {
    #[serde(flatten)]
    pub core: StyleEmfBibleEntry,
    pub working_color_space: String,
    pub highlight_rolloff: String,
    pub render_modality: RenderModalityV2,
    pub chromophore_swatches: Vec<OklchChromophoreSwatch>,
    pub show_lut: CubeLut3dRef,
    pub optical_lens_kit: OpticalLensKitSpec,
    pub sonic_direction: SonicDirectionQacSpec,
}

impl StyleBibleSpecV2 {
    pub fn validate(&self) -> Vec<BibleValidationIssue> {
        let mut issues = Vec::new();
        let id = self.core.id.as_str();
        if id.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "StyleBibleSpecV2",
                "<missing-id>",
                "style core.id must not be empty",
            ));
        }
        if self.core.emf_surface_profile_uri.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "StyleBibleSpecV2",
                id,
                "emf_surface_profile_uri must not be empty",
            ));
        }
        if self.core.uses_legacy_hex_color_truth {
            issues.push(BibleValidationIssue::new(
                "StyleBibleSpecV2",
                id,
                "legacy hex color truth is prohibited; use Oklch + .emf v4 spectral chromophores",
            ));
        }
        if !self.core.schema134_biophysical_valid {
            issues.push(BibleValidationIssue::new(
                "StyleBibleSpecV2",
                id,
                "schema134_biophysical_valid must be true for StyleBibleSpecV2 admission",
            ));
        }
        if !(1500..=20000).contains(&self.core.key_illuminant_kelvin) {
            issues.push(BibleValidationIssue::new(
                "StyleBibleSpecV2",
                id,
                format!(
                    "key_illuminant_kelvin must be in [1500, 20000] K (got {})",
                    self.core.key_illuminant_kelvin
                ),
            ));
        }
        if self.working_color_space.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "StyleBibleSpecV2",
                id,
                "working_color_space must not be empty (e.g. ACEScg)",
            ));
        }
        if self.highlight_rolloff.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "StyleBibleSpecV2",
                id,
                "highlight_rolloff must not be empty (e.g. AgX or ACES-2.0)",
            ));
        }
        if self.chromophore_swatches.is_empty() {
            issues.push(BibleValidationIssue::new(
                "StyleBibleSpecV2",
                id,
                "chromophore_swatches must contain at least one OklchChromophoreSwatch",
            ));
        }
        for swatch in &self.chromophore_swatches {
            issues.extend(swatch.validate(id));
        }
        issues.extend(self.show_lut.validate(id));
        issues.extend(self.optical_lens_kit.validate(id));
        issues.extend(self.sonic_direction.validate(id));
        issues
    }
}

// ============================================================================
// §4.4 Location, Chronotope & Continuity State Ledger
// ============================================================================

/// Persistent geodetic / topological stage location specification (Vol I §4.4).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LocationChronotopeSpecV2 {
    #[serde(flatten)]
    pub core: LocationChronotopeEntry,
    /// WGS84 ellipsoidal altitude in meters.
    pub altitude_m: f64,
    /// Solar azimuth in degrees `[0.0, 360.0]`.
    pub solar_azimuth_deg: f32,
    /// Solar elevation in degrees `[-90.0, 90.0]`.
    pub solar_elevation_deg: f32,
    pub season_biome_iri: String,
    pub acoustic_ir_path: String,
    pub stage_10d_ref: String,
    #[serde(default)]
    pub blocking_anchors: Vec<String>,
}

impl LocationChronotopeSpecV2 {
    pub fn validate(&self) -> Vec<BibleValidationIssue> {
        let mut issues = Vec::new();
        let id = self.core.id.as_str();
        if id.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                "<missing-id>",
                "location core.id must not be empty",
            ));
        }
        if self.core.name.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                "location core.name must not be empty",
            ));
        }
        if !self.core.latitude_deg.is_finite() || !(-90.0..=90.0).contains(&self.core.latitude_deg)
        {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                format!(
                    "WGS84 latitude_deg must be finite in [-90.0, 90.0] (got {})",
                    self.core.latitude_deg
                ),
            ));
        }
        if !self.core.longitude_deg.is_finite()
            || !(-180.0..=180.0).contains(&self.core.longitude_deg)
        {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                format!(
                    "WGS84 longitude_deg must be finite in [-180.0, 180.0] (got {})",
                    self.core.longitude_deg
                ),
            ));
        }
        if !self.altitude_m.is_finite() || !(-500.0..=9000.0).contains(&self.altitude_m) {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                format!(
                    "WGS84 altitude_m must be finite in [-500.0, 9000.0] (got {})",
                    self.altitude_m
                ),
            ));
        }
        if !self.solar_azimuth_deg.is_finite() || !(0.0..=360.0).contains(&self.solar_azimuth_deg) {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                format!(
                    "solar_azimuth_deg must be finite in [0.0, 360.0] (got {})",
                    self.solar_azimuth_deg
                ),
            ));
        }
        if !self.solar_elevation_deg.is_finite()
            || !(-90.0..=90.0).contains(&self.solar_elevation_deg)
        {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                format!(
                    "solar_elevation_deg must be finite in [-90.0, 90.0] (got {})",
                    self.solar_elevation_deg
                ),
            ));
        }
        if self.season_biome_iri.trim().is_empty() || !self.season_biome_iri.contains(':') {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                "season_biome_iri must be a non-empty IRI",
            ));
        }
        if self.acoustic_ir_path.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                "acoustic_ir_path must not be empty",
            ));
        }
        if self.core.room_tone_qac_uri.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                "room_tone_qac_uri must not be empty",
            ));
        }
        let stage = self.stage_10d_ref.trim();
        if stage.is_empty() || !stage.ends_with(".10d") {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                format!(
                    "stage_10d_ref `{}` must reference a `.10d` stage container",
                    self.stage_10d_ref
                ),
            ));
        }
        issues
    }
}

/// Per-scene physical ownership/placement record for a tracked prop.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PropOwnershipState {
    pub prop_id: String,
    /// Character ID or stage blocking anchor holding/bearing the prop.
    pub holder_or_location_id: String,
    pub present: bool,
    /// When `holder_or_location_id` changes between consecutive continuous scenes, this field
    /// MUST identify the prior holder/anchor to prove an intentional transfer rather than teleportation.
    #[serde(default)]
    pub transferred_from: Option<String>,
}

/// Per-scene physical wardrobe surface state (damage & wetness) for a character.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WardrobeSurfaceState {
    pub character_id: String,
    pub wardrobe_id: String,
    /// Surface wetness ratio in `[0.0, 1.0]`.
    pub wetness: f32,
    /// Surface wear/tear/mud damage ratio in `[0.0, 1.0]`.
    pub damage: f32,
    /// Explicit costume swap between scenes (permits wetness/damage reset without a time jump).
    #[serde(default)]
    pub explicit_wardrobe_change: bool,
}

/// Per-scene lighting & solar clock state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneLightingClock {
    /// Minutes since local midnight in `[0.0, 1440.0]`.
    pub time_of_day_minutes: f32,
    pub solar_elevation_deg: f32,
    pub weather_iri: String,
}

/// World-state snapshot for a single ordered scene in the Continuity State Ledger.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneContinuitySnapshot {
    pub scene_index: u32,
    pub scene_id: String,
    pub location_id: String,
    /// When `true`, declares an intentional temporal jump or continuity reset so lighting clock,
    /// prop ownership, and wardrobe surface states may legally reset.
    #[serde(default)]
    pub time_jump_reset: bool,
    pub lighting: SceneLightingClock,
    #[serde(default)]
    pub props: Vec<PropOwnershipState>,
    #[serde(default)]
    pub wardrobe_states: Vec<WardrobeSurfaceState>,
}

/// Machine-readable continuity contradiction codes emitted fail-closed by `ContinuityStateLedger`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContinuityViolationCode {
    NonMonotonicSceneOrder,
    PropTeleportedWithoutTransfer,
    PropVanishedWithoutReset,
    WardrobeDamageRegressedWithoutReset,
    WardrobeWetnessRegressedWithoutReset,
    LightingClockRegressedWithoutReset,
    UnknownLocationReference,
    UnknownCharacterReference,
    DuplicatePropInScene,
    DuplicateCharacterWardrobeInScene,
    InvalidStateRange,
}

/// A single fail-closed continuity violation between or within scenes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContinuityViolation {
    pub code: ContinuityViolationCode,
    pub scene_id: String,
    pub subject_id: String,
    pub detail: String,
}

/// Persistent multi-scene physical state ledger preventing continuity bloopers (Vol I §4.4).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ContinuityStateLedger {
    pub snapshots: Vec<SceneContinuitySnapshot>,
}

impl ContinuityStateLedger {
    /// Detects all physical continuity contradictions across scenes:
    /// - Strictly increasing `scene_index`
    /// - Known location and character references (when non-empty registries are provided)
    /// - Lighting `time_of_day_minutes` monotonicity unless `time_jump_reset == true`
    /// - Prop ownership persistence (detects teleportation without `transferred_from` and
    ///   unexplained prop disappearance/vanishing between consecutive continuous scenes)
    /// - Wardrobe damage and wetness non-regression unless `time_jump_reset` or
    ///   `explicit_wardrobe_change` is declared
    pub fn detect_violations(
        &self,
        known_character_ids: &[&str],
        known_location_ids: &[&str],
    ) -> Vec<ContinuityViolation> {
        let mut violations = Vec::new();
        let char_set: BTreeSet<&str> = known_character_ids.iter().copied().collect();
        let loc_set: BTreeSet<&str> = known_location_ids.iter().copied().collect();

        let mut prev_scene_index: Option<u32> = None;
        let mut prev_time_of_day: Option<f32> = None;
        let mut prev_props: BTreeMap<String, PropOwnershipState> = BTreeMap::new();
        let mut prev_wardrobe: BTreeMap<String, WardrobeSurfaceState> = BTreeMap::new();

        for snap in &self.snapshots {
            if let Some(prev_idx) = prev_scene_index {
                if snap.scene_index <= prev_idx {
                    violations.push(ContinuityViolation {
                        code: ContinuityViolationCode::NonMonotonicSceneOrder,
                        scene_id: snap.scene_id.clone(),
                        subject_id: snap.scene_id.clone(),
                        detail: format!(
                            "scene_index {} is not strictly greater than previous scene_index {}",
                            snap.scene_index, prev_idx
                        ),
                    });
                }
            }

            if !loc_set.is_empty() && !loc_set.contains(snap.location_id.as_str()) {
                violations.push(ContinuityViolation {
                    code: ContinuityViolationCode::UnknownLocationReference,
                    scene_id: snap.scene_id.clone(),
                    subject_id: snap.location_id.clone(),
                    detail: format!(
                        "location_id `{}` is not registered in LocationChronotopeSpecV2",
                        snap.location_id
                    ),
                });
            }

            // Lighting clock range + monotonicity.
            let tod = snap.lighting.time_of_day_minutes;
            if !tod.is_finite() || !(0.0..=1440.0).contains(&tod) {
                violations.push(ContinuityViolation {
                    code: ContinuityViolationCode::InvalidStateRange,
                    scene_id: snap.scene_id.clone(),
                    subject_id: "lighting.time_of_day_minutes".to_string(),
                    detail: format!("time_of_day_minutes must be in [0.0, 1440.0] (got {tod})"),
                });
            } else if !snap.time_jump_reset {
                if let Some(prev_tod) = prev_time_of_day {
                    if tod + 1e-4 < prev_tod {
                        violations.push(ContinuityViolation {
                            code: ContinuityViolationCode::LightingClockRegressedWithoutReset,
                            scene_id: snap.scene_id.clone(),
                            subject_id: "lighting.time_of_day_minutes".to_string(),
                            detail: format!(
                                "time_of_day_minutes regressed from {prev_tod:.2} to {tod:.2} without time_jump_reset"
                            ),
                        });
                    }
                }
            }

            if !snap.lighting.solar_elevation_deg.is_finite()
                || !(-90.0..=90.0).contains(&snap.lighting.solar_elevation_deg)
            {
                violations.push(ContinuityViolation {
                    code: ContinuityViolationCode::InvalidStateRange,
                    scene_id: snap.scene_id.clone(),
                    subject_id: "lighting.solar_elevation_deg".to_string(),
                    detail: format!(
                        "solar_elevation_deg must be in [-90.0, 90.0] (got {})",
                        snap.lighting.solar_elevation_deg
                    ),
                });
            }

            // Prop ownership continuity.
            let mut seen_props = BTreeSet::new();
            let mut current_props: BTreeMap<String, PropOwnershipState> = BTreeMap::new();
            for prop in &snap.props {
                if !seen_props.insert(prop.prop_id.as_str()) {
                    violations.push(ContinuityViolation {
                        code: ContinuityViolationCode::DuplicatePropInScene,
                        scene_id: snap.scene_id.clone(),
                        subject_id: prop.prop_id.clone(),
                        detail: format!(
                            "prop `{}` appears multiple times in scene `{}`",
                            prop.prop_id, snap.scene_id
                        ),
                    });
                    continue;
                }
                if !snap.time_jump_reset {
                    if let Some(prev) = prev_props.get(&prop.prop_id) {
                        if prev.present && !prop.present {
                            violations.push(ContinuityViolation {
                                code: ContinuityViolationCode::PropVanishedWithoutReset,
                                scene_id: snap.scene_id.clone(),
                                subject_id: prop.prop_id.clone(),
                                detail: format!(
                                    "prop `{}` was present at `{}` in previous scene and vanished without time_jump_reset",
                                    prop.prop_id, prev.holder_or_location_id
                                ),
                            });
                        } else if prev.present
                            && prop.present
                            && prev.holder_or_location_id != prop.holder_or_location_id
                        {
                            let valid_transfer = prop
                                .transferred_from
                                .as_deref()
                                .map(|from| from == prev.holder_or_location_id)
                                .unwrap_or(false);
                            if !valid_transfer {
                                violations.push(ContinuityViolation {
                                    code: ContinuityViolationCode::PropTeleportedWithoutTransfer,
                                    scene_id: snap.scene_id.clone(),
                                    subject_id: prop.prop_id.clone(),
                                    detail: format!(
                                        "prop `{}` moved from `{}` to `{}` without matching transferred_from or time_jump_reset",
                                        prop.prop_id,
                                        prev.holder_or_location_id,
                                        prop.holder_or_location_id
                                    ),
                                });
                            }
                        }
                    }
                }
                current_props.insert(prop.prop_id.clone(), prop.clone());
            }

            // Detect props that were present in the previous continuous scene and omitted entirely.
            if !snap.time_jump_reset {
                for (prop_id, prev) in &prev_props {
                    if prev.present && !current_props.contains_key(prop_id) {
                        violations.push(ContinuityViolation {
                            code: ContinuityViolationCode::PropVanishedWithoutReset,
                            scene_id: snap.scene_id.clone(),
                            subject_id: prop_id.clone(),
                            detail: format!(
                                "prop `{prop_id}` tracked at `{}` in previous scene is missing from scene `{}` without time_jump_reset",
                                prev.holder_or_location_id, snap.scene_id
                            ),
                        });
                    }
                }
            }

            // Wardrobe damage & wetness continuity.
            let mut seen_chars = BTreeSet::new();
            let mut current_wardrobe: BTreeMap<String, WardrobeSurfaceState> = BTreeMap::new();
            for ws in &snap.wardrobe_states {
                if !seen_chars.insert(ws.character_id.as_str()) {
                    violations.push(ContinuityViolation {
                        code: ContinuityViolationCode::DuplicateCharacterWardrobeInScene,
                        scene_id: snap.scene_id.clone(),
                        subject_id: ws.character_id.clone(),
                        detail: format!(
                            "character `{}` has duplicate wardrobe state in scene `{}`",
                            ws.character_id, snap.scene_id
                        ),
                    });
                    continue;
                }
                if !char_set.is_empty() && !char_set.contains(ws.character_id.as_str()) {
                    violations.push(ContinuityViolation {
                        code: ContinuityViolationCode::UnknownCharacterReference,
                        scene_id: snap.scene_id.clone(),
                        subject_id: ws.character_id.clone(),
                        detail: format!(
                            "character `{}` is not registered in CharacterBibleSpecV2",
                            ws.character_id
                        ),
                    });
                }
                if !ws.wetness.is_finite() || !(0.0..=1.0).contains(&ws.wetness) {
                    violations.push(ContinuityViolation {
                        code: ContinuityViolationCode::InvalidStateRange,
                        scene_id: snap.scene_id.clone(),
                        subject_id: ws.character_id.clone(),
                        detail: format!("wardrobe wetness must be in [0.0, 1.0] (got {})", ws.wetness),
                    });
                }
                if !ws.damage.is_finite() || !(0.0..=1.0).contains(&ws.damage) {
                    violations.push(ContinuityViolation {
                        code: ContinuityViolationCode::InvalidStateRange,
                        scene_id: snap.scene_id.clone(),
                        subject_id: ws.character_id.clone(),
                        detail: format!("wardrobe damage must be in [0.0, 1.0] (got {})", ws.damage),
                    });
                }

                if !snap.time_jump_reset && !ws.explicit_wardrobe_change {
                    if let Some(prev_ws) = prev_wardrobe.get(&ws.character_id) {
                        if prev_ws.wardrobe_id == ws.wardrobe_id {
                            if ws.damage + 1e-4 < prev_ws.damage {
                                violations.push(ContinuityViolation {
                                    code: ContinuityViolationCode::WardrobeDamageRegressedWithoutReset,
                                    scene_id: snap.scene_id.clone(),
                                    subject_id: ws.character_id.clone(),
                                    detail: format!(
                                        "wardrobe `{}` damage regressed from {:.2} to {:.2} without explicit_wardrobe_change or time_jump_reset",
                                        ws.wardrobe_id, prev_ws.damage, ws.damage
                                    ),
                                });
                            }
                            if ws.wetness + 1e-4 < prev_ws.wetness {
                                violations.push(ContinuityViolation {
                                    code: ContinuityViolationCode::WardrobeWetnessRegressedWithoutReset,
                                    scene_id: snap.scene_id.clone(),
                                    subject_id: ws.character_id.clone(),
                                    detail: format!(
                                        "wardrobe `{}` wetness regressed from {:.2} to {:.2} without explicit_wardrobe_change or time_jump_reset",
                                        ws.wardrobe_id, prev_ws.wetness, ws.wetness
                                    ),
                                });
                            }
                        }
                    }
                }
                current_wardrobe.insert(ws.character_id.clone(), ws.clone());
            }

            prev_scene_index = Some(snap.scene_index);
            prev_time_of_day = Some(tod);
            prev_props = current_props;
            prev_wardrobe = current_wardrobe;
        }

        violations
    }

    /// Fail-closed validation returning `Err(violations)` whenever any contradiction exists.
    pub fn validate_fail_closed(
        &self,
        known_character_ids: &[&str],
        known_location_ids: &[&str],
    ) -> Result<(), Vec<ContinuityViolation>> {
        let violations = self.detect_violations(known_character_ids, known_location_ids);
        if violations.is_empty() {
            Ok(())
        } else {
            Err(violations)
        }
    }
}

// ============================================================================
// Story Bible V2 Bundle, Validation & Deterministic N3 Emission
// ============================================================================

/// Structured validation issue emitted when any Story Bible V2 invariant fails closed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BibleValidationIssue {
    pub scope: String,
    pub subject_id: String,
    pub message: String,
}

impl BibleValidationIssue {
    pub fn new(
        scope: impl Into<String>,
        subject_id: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            scope: scope.into(),
            subject_id: subject_id.into(),
            message: message.into(),
        }
    }
}

/// Complete Volume I §4.2–4.4 Story Bible V2 document.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StoryBibleV2Bundle {
    pub project_iri: String,
    pub characters: Vec<CharacterBibleSpecV2>,
    pub styles: Vec<StyleBibleSpecV2>,
    pub locations: Vec<LocationChronotopeSpecV2>,
    pub continuity_ledger: ContinuityStateLedger,
}

/// Deterministic N3 emission receipt for `.q42` compilation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BibleV2EmissionReport {
    pub n3_document: String,
    pub triple_count: usize,
    pub blake3_digest_hex: String,
}

fn escape_n3_literal(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}

fn emit_triple(buf: &mut String, count: &mut usize, s: &str, p: &str, o: &str) {
    let _ = writeln!(buf, "{s} {p} {o} .");
    *count += 1;
}

/// Validates all Story Bible V2 schemas (characters, turnaround sheets, SHA-256 `.p64`/LoRA pins,
/// Laban effort, vocal timbre, QECP-87 consent, Oklch chromophore swatches, `.cube` 3D LUTs,
/// optical lens kits, `.qac` sonic direction, geodetic chronotopes, and `ContinuityStateLedger`)
/// and emits deterministic Notation3 (`.n3`) triples ready for `.q42` compilation.
pub fn validate_and_emit_bible_v2_n3(
    bundle: &StoryBibleV2Bundle,
) -> Result<BibleV2EmissionReport, Vec<BibleValidationIssue>> {
    let mut issues = Vec::new();

    if bundle.project_iri.trim().is_empty() || !bundle.project_iri.contains(':') {
        issues.push(BibleValidationIssue::new(
            "StoryBibleV2Bundle",
            "<project>",
            "project_iri must be a non-empty IRI",
        ));
    }
    if bundle.styles.is_empty() {
        issues.push(BibleValidationIssue::new(
            "StoryBibleV2Bundle",
            &bundle.project_iri,
            "StoryBibleV2Bundle requires at least one StyleBibleSpecV2 (Vol I §6.1)",
        ));
    }

    for ch in &bundle.characters {
        issues.extend(ch.validate());
    }
    for st in &bundle.styles {
        issues.extend(st.validate());
    }
    for loc in &bundle.locations {
        issues.extend(loc.validate());
    }

    let char_ids: Vec<&str> = bundle
        .characters
        .iter()
        .map(|c| c.core.id.as_str())
        .collect();
    let loc_ids: Vec<&str> = bundle
        .locations
        .iter()
        .map(|l| l.core.id.as_str())
        .collect();
    for cv in bundle
        .continuity_ledger
        .detect_violations(&char_ids, &loc_ids)
    {
        issues.push(BibleValidationIssue::new(
            format!("ContinuityStateLedger::{:?}", cv.code),
            format!("{}::{}", cv.scene_id, cv.subject_id),
            cv.detail,
        ));
    }

    if !issues.is_empty() {
        return Err(issues);
    }

    // Emit deterministic N3 triples.
    let mut n3 = String::with_capacity(4096);
    n3.push_str("@prefix story: <https://ns.webcivics.net/synth-story#> .\n");
    n3.push_str("@prefix bio:   <https://qualiadb.org/ontology/human-rights#> .\n");
    n3.push_str("@prefix emf:   <https://ns.webcivics.net/emf#> .\n");
    n3.push_str("@prefix qac:   <https://ns.webcivics.net/qac#> .\n");
    n3.push_str("@prefix geo:   <http://www.w3.org/2003/01/geo/wgs84_pos#> .\n");
    n3.push_str("@prefix xsd:   <http://www.w3.org/2001/XMLSchema#> .\n\n");

    let mut count = 0usize;
    let proj_iri = format!("<{}>", bundle.project_iri.trim());
    emit_triple(&mut n3, &mut count, &proj_iri, "a", "story:StoryProject");

    // Characters (sorted by core.id for strict determinism).
    let mut chars_sorted: Vec<&CharacterBibleSpecV2> = bundle.characters.iter().collect();
    chars_sorted.sort_by(|a, b| a.core.id.cmp(&b.core.id));

    for ch in chars_sorted {
        let c_iri = format!("<urn:qualia:story:character:{}>", ch.core.id.trim());
        emit_triple(&mut n3, &mut count, &proj_iri, "story:hasCharacter", &c_iri);
        emit_triple(&mut n3, &mut count, &c_iri, "a", "story:CharacterSpec");
        if ch.core.depicts_living_natural_person {
            emit_triple(&mut n3, &mut count, &c_iri, "a", "bio:NaturalPerson");
        }
        emit_triple(
            &mut n3,
            &mut count,
            &c_iri,
            "story:characterName",
            &format!("\"{}\"", escape_n3_literal(&ch.core.name)),
        );
        emit_triple(
            &mut n3,
            &mut count,
            &c_iri,
            "story:roleId",
            &format!("\"{}\"", escape_n3_literal(&ch.role_id)),
        );
        if let Some(consent_ref) = ch.effective_consent_file_ref() {
            emit_triple(
                &mut n3,
                &mut count,
                &c_iri,
                "story:qecp87ConsentFile",
                &format!("\"{}\"", escape_n3_literal(consent_ref)),
            );
        }

        // Turnaround sheet digests.
        let ts = &ch.turnaround_sheet;
        for (pred, digest) in [
            ("story:turnaroundFrontBlake3", &ts.front_blake3),
            ("story:turnaroundSideBlake3", &ts.side_blake3),
            (
                "story:turnaroundThreeQuarterBlake3",
                &ts.three_quarter_blake3,
            ),
            ("story:turnaroundBackBlake3", &ts.back_blake3),
        ] {
            emit_triple(
                &mut n3,
                &mut count,
                &c_iri,
                pred,
                &format!("\"{}\"", digest.trim().to_ascii_lowercase()),
            );
        }

        // Laban effort profile.
        let lab = &ch.laban_effort;
        emit_triple(
            &mut n3,
            &mut count,
            &c_iri,
            "story:labanWeight",
            &format!("\"{:.4}\"^^xsd:float", lab.weight),
        );
        emit_triple(
            &mut n3,
            &mut count,
            &c_iri,
            "story:labanTime",
            &format!("\"{:.4}\"^^xsd:float", lab.time),
        );
        emit_triple(
            &mut n3,
            &mut count,
            &c_iri,
            "story:labanSpace",
            &format!("\"{:.4}\"^^xsd:float", lab.space),
        );
        emit_triple(
            &mut n3,
            &mut count,
            &c_iri,
            "story:labanFlow",
            &format!("\"{:.4}\"^^xsd:float", lab.flow),
        );

        // Vocal timbre profile.
        let vt = &ch.vocal_timbre;
        emit_triple(
            &mut n3,
            &mut count,
            &c_iri,
            "qac:vocalFundamentalHz",
            &format!("\"{:.2}\"^^xsd:float", vt.fundamental_hz),
        );
        emit_triple(
            &mut n3,
            &mut count,
            &c_iri,
            "qac:speakingRateWpm",
            &format!("\"{}\"^^xsd:integer", vt.speaking_rate_wpm),
        );

        // Pinned .p64 / LoRA weights (sorted by model_id).
        let mut pins_sorted: Vec<&P64ModelPin> = ch.model_pins.iter().collect();
        pins_sorted.sort_by(|a, b| a.model_id.cmp(&b.model_id));
        for pin in pins_sorted {
            let p_iri = format!(
                "<urn:qualia:story:pin:{}:{}>",
                ch.core.id.trim(),
                pin.model_id.trim()
            );
            emit_triple(&mut n3, &mut count, &c_iri, "story:hasModelPin", &p_iri);
            emit_triple(&mut n3, &mut count, &p_iri, "a", pin.kind.n3_iri());
            emit_triple(
                &mut n3,
                &mut count,
                &p_iri,
                "story:sha256Digest",
                &format!("\"{}\"", pin.sha256_hex.trim().to_ascii_lowercase()),
            );
        }
    }

    // Styles (sorted by core.id).
    let mut styles_sorted: Vec<&StyleBibleSpecV2> = bundle.styles.iter().collect();
    styles_sorted.sort_by(|a, b| a.core.id.cmp(&b.core.id));

    for st in styles_sorted {
        let s_iri = format!("<urn:qualia:story:style:{}>", st.core.id.trim());
        emit_triple(&mut n3, &mut count, &proj_iri, "story:hasStyleBible", &s_iri);
        emit_triple(&mut n3, &mut count, &s_iri, "a", "story:StyleBibleSpec");
        emit_triple(
            &mut n3,
            &mut count,
            &s_iri,
            "story:renderExecutionMode",
            st.render_modality.n3_iri(),
        );
        emit_triple(
            &mut n3,
            &mut count,
            &s_iri,
            "emf:surfaceProfileUri",
            &format!("<{}>", st.core.emf_surface_profile_uri.trim()),
        );
        emit_triple(
            &mut n3,
            &mut count,
            &s_iri,
            "story:showLutGridSize",
            &format!("\"{}\"^^xsd:integer", st.show_lut.grid_size),
        );
        emit_triple(
            &mut n3,
            &mut count,
            &s_iri,
            "story:showLutBlake3",
            &format!("\"{}\"", st.show_lut.blake3_hex.trim().to_ascii_lowercase()),
        );
        emit_triple(
            &mut n3,
            &mut count,
            &s_iri,
            "story:opticalTStop",
            &format!("\"{:.2}\"^^xsd:float", st.optical_lens_kit.t_stop),
        );
        emit_triple(
            &mut n3,
            &mut count,
            &s_iri,
            "story:opticalAnamorphicSqueeze",
            &format!(
                "\"{:.2}\"^^xsd:float",
                st.optical_lens_kit.anamorphic_squeeze
            ),
        );
        emit_triple(
            &mut n3,
            &mut count,
            &s_iri,
            "qac:targetLufs",
            &format!("\"{:.2}\"^^xsd:float", st.sonic_direction.target_lufs),
        );
        emit_triple(
            &mut n3,
            &mut count,
            &s_iri,
            "qac:reverbRt60Seconds",
            &format!("\"{:.3}\"^^xsd:float", st.sonic_direction.reverb_rt60_s),
        );

        let mut swatches_sorted: Vec<&OklchChromophoreSwatch> =
            st.chromophore_swatches.iter().collect();
        swatches_sorted.sort_by(|a, b| a.swatch_id.cmp(&b.swatch_id));
        for sw in swatches_sorted {
            let sw_iri = format!(
                "<urn:qualia:story:swatch:{}:{}>",
                st.core.id.trim(),
                sw.swatch_id.trim()
            );
            emit_triple(&mut n3, &mut count, &s_iri, "emf:hasChromophoreSwatch", &sw_iri);
            emit_triple(
                &mut n3,
                &mut count,
                &sw_iri,
                "emf:chromophoreUri",
                &format!("<{}>", sw.chromophore_uri.trim()),
            );
            emit_triple(
                &mut n3,
                &mut count,
                &sw_iri,
                "emf:oklchCoords",
                &format!(
                    "\"L={:.4},C={:.4},h={:.2}\"",
                    sw.lightness_l, sw.chroma_c, sw.hue_deg
                ),
            );
        }
    }

    // Locations (sorted by core.id).
    let mut locs_sorted: Vec<&LocationChronotopeSpecV2> = bundle.locations.iter().collect();
    locs_sorted.sort_by(|a, b| a.core.id.cmp(&b.core.id));

    for loc in locs_sorted {
        let l_iri = format!("<urn:qualia:story:location:{}>", loc.core.id.trim());
        emit_triple(&mut n3, &mut count, &proj_iri, "story:hasLocation", &l_iri);
        emit_triple(
            &mut n3,
            &mut count,
            &l_iri,
            "a",
            "story:LocationChronotopeSpec",
        );
        emit_triple(
            &mut n3,
            &mut count,
            &l_iri,
            "geo:lat",
            &format!("\"{:.6}\"^^xsd:double", loc.core.latitude_deg),
        );
        emit_triple(
            &mut n3,
            &mut count,
            &l_iri,
            "geo:long",
            &format!("\"{:.6}\"^^xsd:double", loc.core.longitude_deg),
        );
        emit_triple(
            &mut n3,
            &mut count,
            &l_iri,
            "geo:alt",
            &format!("\"{:.2}\"^^xsd:double", loc.altitude_m),
        );
        emit_triple(
            &mut n3,
            &mut count,
            &l_iri,
            "story:seasonBiome",
            &format!("<{}>", loc.season_biome_iri.trim()),
        );
        emit_triple(
            &mut n3,
            &mut count,
            &l_iri,
            "story:stage10dRef",
            &format!("\"{}\"", escape_n3_literal(&loc.stage_10d_ref)),
        );
    }

    // Continuity State Ledger snapshots (already validated strictly increasing by scene_index).
    for snap in &bundle.continuity_ledger.snapshots {
        let sc_iri = format!("<urn:qualia:story:scene:{}>", snap.scene_id.trim());
        emit_triple(
            &mut n3,
            &mut count,
            &proj_iri,
            "story:hasContinuitySnapshot",
            &sc_iri,
        );
        emit_triple(
            &mut n3,
            &mut count,
            &sc_iri,
            "story:sceneIndex",
            &format!("\"{}\"^^xsd:nonNegativeInteger", snap.scene_index),
        );
        emit_triple(
            &mut n3,
            &mut count,
            &sc_iri,
            "story:timeOfDayMinutes",
            &format!("\"{:.2}\"^^xsd:float", snap.lighting.time_of_day_minutes),
        );

        let mut props_sorted: Vec<&PropOwnershipState> = snap.props.iter().collect();
        props_sorted.sort_by(|a, b| a.prop_id.cmp(&b.prop_id));
        for prop in props_sorted {
            let pr_iri = format!(
                "<urn:qualia:story:prop_state:{}:{}>",
                snap.scene_id.trim(),
                prop.prop_id.trim()
            );
            emit_triple(&mut n3, &mut count, &sc_iri, "story:hasPropState", &pr_iri);
            emit_triple(
                &mut n3,
                &mut count,
                &pr_iri,
                "story:holderOrLocation",
                &format!("\"{}\"", escape_n3_literal(&prop.holder_or_location_id)),
            );
        }
    }

    let digest_hex = blake3::hash(n3.as_bytes()).to_hex().to_string();
    Ok(BibleV2EmissionReport {
        n3_document: n3,
        triple_count: count,
        blake3_digest_hex: digest_hex,
    })
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    fn real_blake3(seed: &str) -> String {
        blake3::hash(seed.as_bytes()).to_hex().to_string()
    }

    fn real_sha256(seed: &str) -> String {
        let digest = Sha256::digest(seed.as_bytes());
        let mut hex = String::with_capacity(64);
        for b in digest {
            let _ = write!(&mut hex, "{b:02x}");
        }
        hex
    }

    fn sample_valid_bundle() -> StoryBibleV2Bundle {
        let character = CharacterBibleSpecV2 {
            core: CharacterBibleEntry {
                id: "Actor_001".to_string(),
                name: "Dr. Maren Vance".to_string(),
                depicts_living_natural_person: true,
                typed_as_owl_thing_or_artifact: false,
                qecp_ed25519_verified: true,
                qecp_ml_dsa_87_verified: true,
                consent_revoked: false,
                consent_scope_project_did: Some("did:q42:story:cotter-creek".to_string()),
                skl2_rig_uri: Some("bible/characters/Actor_001/rig.10d".to_string()),
                qecp_consent_seed_hex: None,
                qecp_consent_file: Some("bible/consent/Actor_001.qecp".to_string()),
            },
            role_id: "role:HydrologistGuide".to_string(),
            capabilities: vec![
                "cap:BipedalLocomotion".to_string(),
                "cap:VisemeSpeech52".to_string(),
                "cap:PrecisionGrasp".to_string(),
            ],
            ssm1_morphology_uri: Some("bible/characters/Actor_001/body.ssm1.10d".to_string()),
            mrp1_facs52_uri: Some("bible/characters/Actor_001/face.mrp1.10d".to_string()),
            turnaround_sheet: CharacterTurnaroundSheet {
                front_path: "bible/characters/Actor_001/turn_front.exr".to_string(),
                front_blake3: real_blake3("Actor_001:turn_front.exr"),
                side_path: "bible/characters/Actor_001/turn_side.exr".to_string(),
                side_blake3: real_blake3("Actor_001:turn_side.exr"),
                three_quarter_path: "bible/characters/Actor_001/turn_3q.exr".to_string(),
                three_quarter_blake3: real_blake3("Actor_001:turn_3q.exr"),
                back_path: "bible/characters/Actor_001/turn_back.exr".to_string(),
                back_blake3: real_blake3("Actor_001:turn_back.exr"),
                expression_sheet_path: Some(
                    "bible/characters/Actor_001/facs_sheet.exr".to_string(),
                ),
                expression_sheet_blake3: Some(real_blake3("Actor_001:facs_sheet.exr")),
                calibration_focal_mm: 50.0,
            },
            model_pins: vec![
                P64ModelPin {
                    model_id: "dinov3_actor_001".to_string(),
                    artifact_path: "bible/characters/Actor_001/dinov3.p64".to_string(),
                    kind: P64PinKind::EmbeddingDinov3,
                    sha256_hex: real_sha256("dinov3_actor_001_weights_v1"),
                    adapter_weight: 1.0,
                },
                P64ModelPin {
                    model_id: "lora_actor_001".to_string(),
                    artifact_path: "bible/characters/Actor_001/identity_lora.safetensors"
                        .to_string(),
                    kind: P64PinKind::CharacterLora,
                    sha256_hex: real_sha256("lora_actor_001_weights_v1"),
                    adapter_weight: 0.85,
                },
            ],
            laban_effort: LabanEffortProfile {
                weight: 0.2,
                time: -0.35,
                space: 0.65,
                flow: -0.15,
                stride_cadence_hz: 1.8,
                proxemic_radius_m: 1.25,
                gesture_amplitude: 0.8,
            },
            vocal_timbre: VocalTimbreProfile {
                profile_id: "voice_actor_001".to_string(),
                fundamental_hz: 192.0,
                formant_shift_semitones: 0.0,
                breathiness: 0.18,
                speaking_rate_wpm: 132,
                is_synthetic_vocal_tract: false,
                qac_reference_uri: Some("bible/characters/Actor_001/voice_ref.qac".to_string()),
            },
            chromophore_swatches: vec![OklchChromophoreSwatch {
                swatch_id: "skin_ita38".to_string(),
                lightness_l: 0.66,
                chroma_c: 0.09,
                hue_deg: 54.0,
                chromophore_uri: "qualia://emf/chromophore/eumelanin-ita38".to_string(),
            }],
            qecp87_consent_file_ref: Some("bible/consent/Actor_001.qecp".to_string()),
        };

        let style = StyleBibleSpecV2 {
            core: StyleEmfBibleEntry {
                id: "Style_Dusk_ACEScg".to_string(),
                emf_surface_profile_uri: "qualia://emf/riparian-dusk-v4.emf".to_string(),
                key_illuminant_kelvin: 4200,
                uses_legacy_hex_color_truth: false,
                schema134_biophysical_valid: true,
            },
            working_color_space: "ACEScg".to_string(),
            highlight_rolloff: "AgX".to_string(),
            render_modality: RenderModalityV2::ModeBHybrid3dGuidedVideo,
            chromophore_swatches: vec![
                OklchChromophoreSwatch {
                    swatch_id: "eucalypt_bark".to_string(),
                    lightness_l: 0.52,
                    chroma_c: 0.04,
                    hue_deg: 82.0,
                    chromophore_uri: "qualia://emf/chromophore/eucalyptus-bark-v4".to_string(),
                },
                OklchChromophoreSwatch {
                    swatch_id: "creek_slate".to_string(),
                    lightness_l: 0.34,
                    chroma_c: 0.05,
                    hue_deg: 218.0,
                    chromophore_uri: "qualia://emf/chromophore/basalt-wet-v4".to_string(),
                },
            ],
            show_lut: CubeLut3dRef {
                lut_id: "AgX_WarmDusk_33".to_string(),
                path: "bible/styles/AgX_WarmDusk_33.cube".to_string(),
                grid_size: 33,
                blake3_hex: real_blake3("AgX_WarmDusk_33.cube"),
            },
            optical_lens_kit: OpticalLensKitSpec {
                kit_id: "PrimeKit_Spherical_T18".to_string(),
                focal_lengths_mm: vec![24.0, 35.0, 50.0, 85.0],
                t_stop: 1.8,
                anamorphic_squeeze: 1.0,
                sensor_width_mm: 36.0,
                sensor_height_mm: 24.0,
                shutter_angle_deg: 180.0,
            },
            sonic_direction: SonicDirectionQacSpec {
                reverb_rt60_s: 0.85,
                noise_floor_dbfs: -64.0,
                motif_bpm: 78.0,
                target_lufs: -23.0,
                musical_key: Some("D minor".to_string()),
                earcon_palette_uri: Some("bible/styles/earcons.qac".to_string()),
            },
        };

        let location = LocationChronotopeSpecV2 {
            core: LocationChronotopeEntry {
                id: "Loc_CotterCreek_Pad".to_string(),
                name: "Cotter Creek Reserve Pad".to_string(),
                latitude_deg: -35.3248,
                longitude_deg: 148.9401,
                room_tone_qac_uri: "bible/locations/cotter_creek_ambience.qac".to_string(),
            },
            altitude_m: 486.5,
            solar_azimuth_deg: 262.4,
            solar_elevation_deg: 6.5,
            season_biome_iri: "urn:qualia:biome:temperate-riparian-autumn".to_string(),
            acoustic_ir_path: "bible/locations/cotter_creek_valley_ir.qac".to_string(),
            stage_10d_ref: "bible/locations/cotter_creek_pad.10d".to_string(),
            blocking_anchors: vec![
                "anchor::Table_02".to_string(),
                "anchor::WeirOverlook".to_string(),
            ],
        };

        let ledger = ContinuityStateLedger {
            snapshots: vec![
                SceneContinuitySnapshot {
                    scene_index: 1,
                    scene_id: "Scene_01_Arrival".to_string(),
                    location_id: "Loc_CotterCreek_Pad".to_string(),
                    time_jump_reset: false,
                    lighting: SceneLightingClock {
                        time_of_day_minutes: 1020.0,
                        solar_elevation_deg: 8.0,
                        weather_iri: "atmo:LightRainDusk".to_string(),
                    },
                    props: vec![PropOwnershipState {
                        prop_id: "Prop_ThermalProbe".to_string(),
                        holder_or_location_id: "Actor_001".to_string(),
                        present: true,
                        transferred_from: None,
                    }],
                    wardrobe_states: vec![WardrobeSurfaceState {
                        character_id: "Actor_001".to_string(),
                        wardrobe_id: "wardrobe:FieldRaincoat".to_string(),
                        wetness: 0.25,
                        damage: 0.05,
                        explicit_wardrobe_change: false,
                    }],
                },
                SceneContinuitySnapshot {
                    scene_index: 2,
                    scene_id: "Scene_02_Measurement".to_string(),
                    location_id: "Loc_CotterCreek_Pad".to_string(),
                    time_jump_reset: false,
                    lighting: SceneLightingClock {
                        time_of_day_minutes: 1035.0,
                        solar_elevation_deg: 5.5,
                        weather_iri: "atmo:LightRainDusk".to_string(),
                    },
                    props: vec![PropOwnershipState {
                        prop_id: "Prop_ThermalProbe".to_string(),
                        holder_or_location_id: "anchor::Table_02".to_string(),
                        present: true,
                        transferred_from: Some("Actor_001".to_string()),
                    }],
                    wardrobe_states: vec![WardrobeSurfaceState {
                        character_id: "Actor_001".to_string(),
                        wardrobe_id: "wardrobe:FieldRaincoat".to_string(),
                        wetness: 0.45,
                        damage: 0.10,
                        explicit_wardrobe_change: false,
                    }],
                },
            ],
        };

        StoryBibleV2Bundle {
            project_iri: "urn:qualia:story:project:cotter-creek".to_string(),
            characters: vec![character],
            styles: vec![style],
            locations: vec![location],
            continuity_ledger: ledger,
        }
    }

    #[test]
    fn valid_story_bible_v2_serializes_validates_and_emits_deterministic_n3() {
        let bundle = sample_valid_bundle();

        // Round-trip JSON serialization.
        let json_str = serde_json::to_string_pretty(&bundle).expect("serialize StoryBibleV2Bundle");
        let parsed: StoryBibleV2Bundle =
            serde_json::from_str(&json_str).expect("deserialize StoryBibleV2Bundle");

        let report_a = validate_and_emit_bible_v2_n3(&bundle).expect("valid bundle passes");
        let report_b = validate_and_emit_bible_v2_n3(&parsed).expect("round-trip bundle passes");

        assert_eq!(report_a.blake3_digest_hex, report_b.blake3_digest_hex);
        assert_eq!(report_a.triple_count, report_b.triple_count);
        assert!(report_a.triple_count >= 35);
        assert!(report_a.n3_document.contains("bio:NaturalPerson"));
        assert!(report_a.n3_document.contains("story:showLutGridSize \"33\"^^xsd:integer"));
        assert!(report_a.n3_document.contains("qac:targetLufs \"-23.00\"^^xsd:float"));
        assert!(report_a.n3_document.contains("story:hasContinuitySnapshot"));
    }

    #[test]
    fn continuity_ledger_detects_prop_teleportation_vanishing_and_clock_regression() {
        let mut bundle = sample_valid_bundle();

        // Break 1: Prop teleports to Table_02 without `transferred_from`.
        bundle.continuity_ledger.snapshots[1].props[0].transferred_from = None;
        // Break 2: Wardrobe damage spontaneously heals without reset or wardrobe change.
        bundle.continuity_ledger.snapshots[1].wardrobe_states[0].damage = 0.0;
        // Break 3: Lighting clock goes backwards without `time_jump_reset`.
        bundle.continuity_ledger.snapshots[1].lighting.time_of_day_minutes = 990.0;

        let err = validate_and_emit_bible_v2_n3(&bundle)
            .expect_err("continuity contradictions must fail closed");
        let scopes: Vec<&str> = err.iter().map(|i| i.scope.as_str()).collect();
        assert!(
            scopes
                .iter()
                .any(|s| s.contains("PropTeleportedWithoutTransfer")),
            "expected PropTeleportedWithoutTransfer, got {scopes:?}"
        );
        assert!(
            scopes
                .iter()
                .any(|s| s.contains("WardrobeDamageRegressedWithoutReset")),
            "expected WardrobeDamageRegressedWithoutReset, got {scopes:?}"
        );
        assert!(
            scopes
                .iter()
                .any(|s| s.contains("LightingClockRegressedWithoutReset")),
            "expected LightingClockRegressedWithoutReset, got {scopes:?}"
        );

        // Break 4: Prop vanishes completely in Scene 2 without `time_jump_reset`.
        let mut missing_bundle = sample_valid_bundle();
        missing_bundle.continuity_ledger.snapshots[1].props.clear();
        let err_missing = validate_and_emit_bible_v2_n3(&missing_bundle)
            .expect_err("vanished prop must fail closed");
        assert!(err_missing
            .iter()
            .any(|i| i.scope.contains("PropVanishedWithoutReset")));
    }

    #[test]
    fn placeholder_sha256_and_invalid_lut_grid_are_rejected_fail_closed() {
        let placeholders = [
            "0000000000000000000000000000000000000000000000000000000000000000",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef",
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            "deadbeef00000000000000000000000000000000000000000000000000000000",
            "not-a-valid-hex-hash",
        ];

        for bad in placeholders {
            let mut bundle = sample_valid_bundle();
            bundle.characters[0].model_pins[0].sha256_hex = bad.to_string();
            let err = validate_and_emit_bible_v2_n3(&bundle)
                .expect_err("placeholder SHA-256 must fail closed");
            assert!(
                err.iter().any(|i| i.scope == "P64ModelPin"),
                "expected P64ModelPin rejection for `{bad}`, got {err:?}"
            );
        }

        // Also verify invalid LUT grid size (e.g. 32 instead of 17/33/65) fails closed.
        let mut bad_lut = sample_valid_bundle();
        bad_lut.styles[0].show_lut.grid_size = 32;
        let err = validate_and_emit_bible_v2_n3(&bad_lut)
            .expect_err("non-canonical LUT grid size must fail closed");
        assert!(err.iter().any(|i| i.scope == "CubeLut3dRef"));
    }

    #[test]
    fn living_natural_person_without_qecp87_consent_fails_closed() {
        let mut bundle = sample_valid_bundle();
        bundle.characters[0].qecp87_consent_file_ref = None;
        bundle.characters[0].core.qecp_consent_file = None;
        let err = validate_and_emit_bible_v2_n3(&bundle)
            .expect_err("living natural person without QECP-87 consent must fail closed");
        assert!(err
            .iter()
            .any(|i| i.scope == "CharacterBibleSpecV2" && i.message.contains("QECP-87")));
    }
}
