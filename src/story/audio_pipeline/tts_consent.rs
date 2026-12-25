// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::q_hash;
use qualia_core_db::story_bible::{
    SignedVoiceConsentVaultEntry, CONSENT_SCOPE_VOICE_SYNTHESIS, SIGNED_VOICE_CONSENT_WIRE_LEN,
};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use super::buffer_resample::AudioBufferF32;

/// Local offline TTS engine selection (`piper`, `kokoro-cli`, or `SYNTH_OFFLINE_TTS_BIN`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OfflineTtsEngine {
    Auto,
    Piper,
    KokoroCli,
    CustomEnvBin,
}

impl OfflineTtsEngine {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto(SYNTH_OFFLINE_TTS_BIN|piper|kokoro-cli)",
            Self::Piper => "piper",
            Self::KokoroCli => "kokoro-cli",
            Self::CustomEnvBin => "SYNTH_OFFLINE_TTS_BIN",
        }
    }
}

/// Cryptographic human-dignity consent specification for TTS voice synthesis.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OfflineTtsConsentSpec {
    /// When `true`, voice derives from a living natural person and MUST verify a `7,385`-byte
    /// CNSA 2.0 QECP-87 (`Ed25519 + ML-DSA-87`) `.qecp` consent bundle.
    pub depicts_living_natural_person: bool,
    pub qecp87_consent_file: Option<PathBuf>,
    pub expected_project_did: Option<String>,
    pub expected_character_did: Option<String>,
    pub verification_unix_override: Option<u64>,
}

/// Offline TTS synthesis request; never falls back to synthetic sine waves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OfflineTtsRequest {
    pub text: String,
    pub engine: OfflineTtsEngine,
    pub model_path: PathBuf,
    pub binary_override: Option<PathBuf>,
    pub speaker_id: Option<String>,
    pub length_scale: f32,
    pub output_wav_path: Option<PathBuf>,
    pub consent: OfflineTtsConsentSpec,
}

/// Structured fail-closed diagnostic emitted when consent, binary, model, or subprocess fails.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfflineTtsDiagnostic {
    pub code: String,
    pub engine_attempted: String,
    pub searched_binaries: Vec<String>,
    pub model_path: String,
    pub consent_verified: bool,
    pub binary_found: bool,
    pub model_found: bool,
    pub message: String,
}

impl fmt::Display for OfflineTtsDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{}] {} (engine={}, model={}, consent_verified={}, binary_found={}, model_found={}, searched={:?})",
            self.code,
            self.message,
            self.engine_attempted,
            self.model_path,
            self.consent_verified,
            self.binary_found,
            self.model_found,
            self.searched_binaries
        )
    }
}

impl std::error::Error for OfflineTtsDiagnostic {}

impl From<OfflineTtsDiagnostic> for String {
    fn from(d: OfflineTtsDiagnostic) -> Self {
        d.to_string()
    }
}

/// Verified offline TTS synthesis result at canonical `48 kHz` studio rate.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OfflineTtsResult {
    pub engine_used: String,
    pub binary_path: PathBuf,
    pub model_path: PathBuf,
    pub consent_verified: bool,
    pub native_sample_rate_hz: u32,
    pub audio_48khz: AudioBufferF32,
    pub wav_blake3_hex: String,
}

/// Fail-closed QECP-87 (`Ed25519 + ML-DSA-87`) consent verification for TTS voices.
pub fn verify_offline_tts_consent(
    consent: &OfflineTtsConsentSpec,
) -> Result<bool, OfflineTtsDiagnostic> {
    if !consent.depicts_living_natural_person && consent.qecp87_consent_file.is_none() {
        return Ok(false);
    }

    let make_err = |code: &str, msg: String| OfflineTtsDiagnostic {
        code: code.to_string(),
        engine_attempted: "qecp87-consent-gate".to_string(),
        searched_binaries: Vec::new(),
        model_path: consent
            .qecp87_consent_file
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
        consent_verified: false,
        binary_found: false,
        model_found: false,
        message: msg,
    };

    let consent_path = consent.qecp87_consent_file.as_ref().ok_or_else(|| {
        make_err(
            "TTS_CONSENT_REQUIRED",
            "living natural-person voice synthesis requires a signed QECP-87 `.qecp` consent bundle"
                .to_string(),
        )
    })?;

    let wire = fs::read(consent_path).map_err(|e| {
        make_err(
            "TTS_CONSENT_FILE_UNREADABLE",
            format!(
                "failed to read QECP-87 consent bundle `{}`: {e}",
                consent_path.display()
            ),
        )
    })?;

    if wire.len() != SIGNED_VOICE_CONSENT_WIRE_LEN {
        return Err(make_err(
            "TTS_CONSENT_MALFORMED",
            format!(
                "QECP-87 consent bundle `{}` must be {SIGNED_VOICE_CONSENT_WIRE_LEN} bytes (got {})",
                consent_path.display(),
                wire.len()
            ),
        ));
    }

    let decoded = SignedVoiceConsentVaultEntry::decode_slice(&wire).map_err(|e| {
        make_err(
            "TTS_CONSENT_DECODE_FAILED",
            format!("QECP-87 consent decode failed closed: {e:?}"),
        )
    })?;

    let now_unix = consent.verification_unix_override.unwrap_or_else(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(1_800_000_000)
    });

    let claim =
        decoded.verify_to_consent_claim_zero_heap(now_unix, CONSENT_SCOPE_VOICE_SYNTHESIS, None);

    if !(claim.qecp_ed25519_verified && claim.qecp_ml_dsa_87_verified) {
        return Err(make_err(
            "TTS_CONSENT_SIGNATURE_FAILED",
            "CNSA 2.0 dual-signature verification (Ed25519 + ML-DSA-87) failed closed".to_string(),
        ));
    }
    if claim.typed_as_owl_thing_or_artifact {
        return Err(make_err(
            "TTS_CONSENT_ONTOLOGY_VIOLATION",
            "living natural person cannot be typed as owl:Thing or PhysicalArtifact".to_string(),
        ));
    }
    if claim.consent_revoked {
        return Err(make_err(
            "TTS_CONSENT_REVOKED_OR_EXPIRED",
            "QECP-87 voice consent grant is revoked, expired, or lacks VOICE_SYNTHESIS scope"
                .to_string(),
        ));
    }
    if let Some(proj_did) = &consent.expected_project_did {
        if claim.consent_scope_project_did_hash != q_hash(proj_did) {
            return Err(make_err(
                "TTS_CONSENT_PROJECT_SCOPE_MISMATCH",
                format!("QECP-87 consent is not scoped to project `{proj_did}`"),
            ));
        }
    }
    if let Some(char_did) = &consent.expected_character_did {
        if claim.character_did_hash != q_hash(char_did) {
            return Err(make_err(
                "TTS_CONSENT_CHARACTER_MISMATCH",
                format!("QECP-87 consent does not match character `{char_did}`"),
            ));
        }
    }

    Ok(true)
}
