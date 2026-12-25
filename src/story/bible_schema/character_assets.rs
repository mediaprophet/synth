// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

use super::digest_validation::{
    default_gesture_amplitude, default_lora_weight, default_proxemic_radius_m,
    default_stride_cadence_hz, default_turnaround_focal_mm, validate_blake3_hex,
    validate_sha256_hex, BibleValidationIssue,
};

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
