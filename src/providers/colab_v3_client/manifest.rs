// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::http_helpers::now_epoch_secs;
use super::routines::{
    compute_blake3_hex, contains_sanctuary_taint_value, decode_hex_bytes, validate_blake3_hex_64,
    validate_routine_against_hardware_profile_v3,
};
use super::types::{
    ColabHardwareProfileV3, ColabV3ClientError, ColabV3Routine, ColabWaveStageV3,
    HardwareRoutingDecisionV3,
};
use super::{COLAB_V3_HARDING_MAX_FLASH_HZ, COLAB_WAVE_SCHEMA_V3};
use crate::mcp_full::colab::{validate_pre_flight_chain_of_title, validate_safe_component};
use qualia_core_db::q_hash;
use qualia_core_db::story_bible::{
    SignedVoiceConsentVaultEntry, CONSENT_SCOPE_EXTERNAL_BURST, CONSENT_SCOPE_LIKENESS_RENDER,
    CONSENT_SCOPE_VOICE_SYNTHESIS, SIGNED_VOICE_CONSENT_WIRE_LEN,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterConsentGrantV3 {
    #[serde(alias = "id")]
    pub character_id: String,
    #[serde(default)]
    pub depicts_living_natural_person: bool,
    #[serde(default)]
    pub qecp_ed25519_verified: bool,
    #[serde(default)]
    pub qecp_ml_dsa_87_verified: bool,
    #[serde(default)]
    pub revoked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qecp_bundle_blake3: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qecp_consent_wire_hex: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotSpecV3 {
    pub scene_index: u32,
    pub shot_index: u32,
    pub shot_id: String,
    pub duration_flicks: u64,
    #[serde(alias = "guide_hash")]
    pub guide_blake3: String,
    #[serde(default)]
    pub sanctuary_tainted_local_only: bool,
    #[serde(default)]
    pub cryptomatte_actor_ids: Vec<String>,
    #[serde(default)]
    pub conditioning_channels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_ast_blake3: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColabV3InputArtifact {
    pub role: String,
    pub filename: String,
    pub blake3: String,
    pub bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base64_payload: Option<String>,
}

fn default_max_flash_hz_v3() -> f64 {
    2.4
}

fn default_target_lufs_v3() -> f64 {
    -23.0
}

fn default_quality_profile_v3() -> String {
    "production16".to_owned()
}

fn default_idle_timeout_v3() -> u32 {
    30
}

fn default_stages_v3() -> Vec<ColabWaveStageV3> {
    ColabWaveStageV3::all().to_vec()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColabWaveV3Manifest {
    pub schema: String,
    pub job_id: String,
    pub project_did: String,
    pub routine: ColabV3Routine,
    pub hardware_profile: ColabHardwareProfileV3,
    pub created_at_epoch_s: u64,
    pub steward_did: String,
    #[serde(alias = "license")]
    pub spdx_license: String,
    #[serde(alias = "attribution")]
    pub attribution_notice: String,
    #[serde(default = "default_idle_timeout_v3")]
    pub idle_timeout_minutes: u32,
    #[serde(default)]
    pub sanctuary_tainted_local_only: bool,
    pub model_id: String,
    #[serde(default)]
    pub require_cinema_master_80gb: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_vram_gib: Option<u32>,
    #[serde(default = "default_max_flash_hz_v3")]
    pub max_flash_hz: f64,
    #[serde(default = "default_target_lufs_v3")]
    pub target_lufs: f64,
    #[serde(default = "default_quality_profile_v3")]
    pub quality_profile: String,
    #[serde(default = "default_stages_v3")]
    pub stages: Vec<ColabWaveStageV3>,
    #[serde(default)]
    pub characters: Vec<CharacterConsentGrantV3>,
    pub shots: Vec<ShotSpecV3>,
    #[serde(default)]
    pub inputs: Vec<ColabV3InputArtifact>,
    #[serde(default)]
    pub params: Value,
}

impl ColabWaveV3Manifest {
    pub fn new(
        job_id: impl Into<String>,
        project_did: impl Into<String>,
        routine: ColabV3Routine,
        hardware_profile: ColabHardwareProfileV3,
        model_id: impl Into<String>,
        steward_did: impl Into<String>,
        spdx_license: impl Into<String>,
        attribution_notice: impl Into<String>,
        shots: Vec<ShotSpecV3>,
    ) -> Self {
        Self {
            schema: COLAB_WAVE_SCHEMA_V3.to_owned(),
            job_id: job_id.into(),
            project_did: project_did.into(),
            routine,
            hardware_profile,
            created_at_epoch_s: now_epoch_secs(),
            steward_did: steward_did.into(),
            spdx_license: spdx_license.into(),
            attribution_notice: attribution_notice.into(),
            idle_timeout_minutes: default_idle_timeout_v3(),
            sanctuary_tainted_local_only: false,
            model_id: model_id.into(),
            require_cinema_master_80gb: false,
            min_vram_gib: None,
            max_flash_hz: default_max_flash_hz_v3(),
            target_lufs: default_target_lufs_v3(),
            quality_profile: default_quality_profile_v3(),
            stages: default_stages_v3(),
            characters: Vec::new(),
            shots,
            inputs: Vec::new(),
            params: Value::Object(serde_json::Map::new()),
        }
    }

    /// Fail-closed pre-flight validation before any HTTP egress or Google Drive upload.
    pub fn validate_preflight(&self) -> Result<HardwareRoutingDecisionV3, ColabV3ClientError> {
        if self.schema != COLAB_WAVE_SCHEMA_V3 {
            return Err(ColabV3ClientError::ProtocolMismatch(format!(
                "manifest schema `{}` does not match `{COLAB_WAVE_SCHEMA_V3}`",
                self.schema
            )));
        }
        validate_safe_component(&self.job_id, "job_id")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;

        if self.sanctuary_tainted_local_only || contains_sanctuary_taint_value(&self.params) {
            return Err(ColabV3ClientError::SanctuaryTainted(format!(
                "job `{}` carries Sphere::Selfhood `TaintedLocalOnly`; external burst blocked fail-closed",
                self.job_id
            )));
        }
        for shot in &self.shots {
            if shot.sanctuary_tainted_local_only {
                return Err(ColabV3ClientError::SanctuaryTainted(format!(
                    "shot `{}` (scene {} shot {}) carries `TaintedLocalOnly`; external burst blocked fail-closed",
                    shot.shot_id, shot.scene_index, shot.shot_index
                )));
            }
        }

        validate_pre_flight_chain_of_title(
            Some(&self.spdx_license),
            Some(&self.attribution_notice),
            None,
            None,
            None,
            true,
        )
        .map_err(ColabV3ClientError::ConsentOrSafetyRejected)?;

        if self.model_id.trim().is_empty() {
            return Err(ColabV3ClientError::ConsentOrSafetyRejected(
                "manifest model_id must not be empty".into(),
            ));
        }

        let now_unix = now_epoch_secs();
        for ch in &self.characters {
            if ch.depicts_living_natural_person {
                if !ch.qecp_ed25519_verified || !ch.qecp_ml_dsa_87_verified || ch.revoked {
                    return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                        "living NaturalPerson `{}` lacks non-revoked dual QECP (Ed25519 + ML-DSA-87) voice/likeness consent",
                        ch.character_id
                    )));
                }
                let wire_hex = ch.qecp_consent_wire_hex.as_deref().ok_or_else(|| {
                    ColabV3ClientError::ConsentOrSafetyRejected(format!(
                        "living NaturalPerson `{}` missing mandatory `qecp_consent_wire_hex` signed QECP-87 consent bundle",
                        ch.character_id
                    ))
                })?;
                let wire_bytes = decode_hex_bytes(wire_hex, "character.qecp_consent_wire_hex")
                    .map_err(|e| {
                        ColabV3ClientError::ConsentOrSafetyRejected(format!(
                            "living NaturalPerson `{}` malformed `qecp_consent_wire_hex`: {e}",
                            ch.character_id
                        ))
                    })?;
                if wire_bytes.len() != SIGNED_VOICE_CONSENT_WIRE_LEN {
                    return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                        "living NaturalPerson `{}` QECP consent wire length {} != expected {SIGNED_VOICE_CONSENT_WIRE_LEN} bytes",
                        ch.character_id,
                        wire_bytes.len()
                    )));
                }
                let entry = SignedVoiceConsentVaultEntry::decode_slice(&wire_bytes).map_err(|e| {
                    ColabV3ClientError::ConsentOrSafetyRejected(format!(
                        "living NaturalPerson `{}` failed QECP-87 consent wire decode: {e:?}",
                        ch.character_id
                    ))
                })?;
                let required_scope = match self.routine {
                    ColabV3Routine::SonicDialogueFoleyScoreWave => {
                        CONSENT_SCOPE_EXTERNAL_BURST | CONSENT_SCOPE_VOICE_SYNTHESIS
                    }
                    _ => CONSENT_SCOPE_EXTERNAL_BURST | CONSENT_SCOPE_LIKENESS_RENDER,
                };
                let claim =
                    entry.verify_to_consent_claim_zero_heap(now_unix, required_scope, None);
                if !claim.qecp_ed25519_verified || !claim.qecp_ml_dsa_87_verified {
                    return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                        "living NaturalPerson `{}` failed cryptographic CNSA 2.0 QECP-87 verification (Ed25519={}, ML-DSA-87={})",
                        ch.character_id, claim.qecp_ed25519_verified, claim.qecp_ml_dsa_87_verified
                    )));
                }
                if claim.consent_revoked {
                    return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                        "living NaturalPerson `{}` QECP-87 consent bundle is revoked, expired, or missing required scope flags",
                        ch.character_id
                    )));
                }
                if !claim.depicts_living_natural_person || claim.typed_as_owl_thing_or_artifact {
                    return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                        "living NaturalPerson `{}` QECP-87 consent grant violates living-person identity/dignity invariant",
                        ch.character_id
                    )));
                }
                if ch.character_id.trim().is_empty()
                    || claim.character_did_hash != q_hash(ch.character_id.trim())
                {
                    return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                        "living NaturalPerson `{}` QECP-87 consent bundle character_did_hash mismatch",
                        ch.character_id
                    )));
                }
                if self.project_did.trim().is_empty()
                    || claim.consent_scope_project_did_hash != q_hash(self.project_did.trim())
                {
                    return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                        "living NaturalPerson `{}` QECP-87 consent bundle project_did_hash does not match manifest.project_did `{}`",
                        ch.character_id, self.project_did
                    )));
                }
                if let Some(ref digest) = ch.qecp_bundle_blake3 {
                    let expected_b3 =
                        validate_blake3_hex_64(digest, "character.qecp_bundle_blake3")?;
                    let actual_b3 = compute_blake3_hex(&wire_bytes);
                    if !actual_b3.eq_ignore_ascii_case(&expected_b3) {
                        return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                            "living NaturalPerson `{}` qecp_bundle_blake3 mismatch: expected {expected_b3}, got {actual_b3}",
                            ch.character_id
                        )));
                    }
                }
            }
        }

        if !self.max_flash_hz.is_finite()
            || self.max_flash_hz <= 0.0
            || self.max_flash_hz >= COLAB_V3_HARDING_MAX_FLASH_HZ
        {
            return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                "ITU-R BT.1702 Harding duty-of-care violation: max_flash_hz={} must be in (0.0, 3.0) Hz",
                self.max_flash_hz
            )));
        }

        if self.shots.is_empty() {
            return Err(ColabV3ClientError::ConsentOrSafetyRejected(
                "manifest must specify at least one shot".into(),
            ));
        }
        for shot in &self.shots {
            validate_safe_component(&shot.shot_id, "shot_id")
                .map_err(ColabV3ClientError::InvalidSafeComponent)?;
            if shot.scene_index == 0 || shot.shot_index == 0 {
                return Err(ColabV3ClientError::ProtocolMismatch(format!(
                    "shot `{}` must use 1-based scene_index and shot_index",
                    shot.shot_id
                )));
            }
            if shot.duration_flicks == 0 {
                return Err(ColabV3ClientError::ProtocolMismatch(format!(
                    "shot `{}` duration_flicks must be > 0",
                    shot.shot_id
                )));
            }
            validate_blake3_hex_64(&shot.guide_blake3, "shot.guide_blake3")?;
            if let Some(ref prompt_hash) = shot.prompt_ast_blake3 {
                validate_blake3_hex_64(prompt_hash, "shot.prompt_ast_blake3")?;
            }
        }

        for inp in &self.inputs {
            validate_safe_component(&inp.filename, "input filename")
                .map_err(ColabV3ClientError::InvalidSafeComponent)?;
            validate_blake3_hex_64(&inp.blake3, "input.blake3")?;
        }

        let mut routing_probe = match &self.params {
            Value::Object(m) => Value::Object(m.clone()),
            _ => Value::Object(serde_json::Map::new()),
        };
        if let Some(obj) = routing_probe.as_object_mut() {
            obj.insert(
                "require_cinema_master_80gb".into(),
                Value::Bool(self.require_cinema_master_80gb),
            );
            obj.insert("model_id".into(), Value::String(self.model_id.clone()));
            if let Some(min_vram) = self.min_vram_gib {
                obj.insert("min_vram_gib".into(), Value::Number(min_vram.into()));
            }
        }

        validate_routine_against_hardware_profile_v3(
            self.routine.as_str(),
            self.hardware_profile,
            Some(&routing_probe),
        )
    }
}
