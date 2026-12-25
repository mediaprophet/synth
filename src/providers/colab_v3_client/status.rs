// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::routines::validate_blake3_hex_64;
use super::types::{ColabHardwareProfileV3, ColabV3ClientError, ColabV3Routine, ColabWaveStageV3};
use super::{
    COLAB_ARTIFACT_RECEIPT_SCHEMA_V3, COLAB_JOB_STATUS_SCHEMA_V3,
    COLAB_SHOT_CHECKPOINT_SCHEMA_V3, COLAB_V3_HARDING_MAX_FLASH_HZ,
    COLAB_V3_PROLOG_SENTINEL_MAX_BYTES, COLAB_WAVE_SCHEMA_V3,
};
use crate::mcp_full::colab::validate_safe_component;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShotCheckpointState {
    Pending,
    Running,
    Completed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShotCheckpointV3 {
    pub schema: String,
    pub job_id: String,
    pub routine: ColabV3Routine,
    pub scene_index: u32,
    pub shot_index: u32,
    pub duration_flicks: u64,
    #[serde(alias = "guide_hash")]
    pub guide_blake3: String,
    pub model_id: String,
    pub model_sha256: String,
    pub stage: ColabWaveStageV3,
    pub artifact_filename: String,
    pub artifact_blake3: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_sha256: Option<String>,
    pub artifact_bytes: u64,
    pub status: ShotCheckpointState,
    #[serde(default)]
    pub completed_at_epoch_s: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nvml_measured_joules: Option<f64>,
}

impl ShotCheckpointV3 {
    pub fn checkpoint_filename(scene_index: u32, shot_index: u32) -> String {
        format!("shot_{scene_index:02}_{shot_index:03}.checkpoint.json")
    }

    pub fn filename(&self) -> String {
        Self::checkpoint_filename(self.scene_index, self.shot_index)
    }

    pub fn validate(&self, expected_job_id: &str) -> Result<(), ColabV3ClientError> {
        if self.schema != COLAB_SHOT_CHECKPOINT_SCHEMA_V3 {
            return Err(ColabV3ClientError::ProtocolMismatch(format!(
                "unexpected shot checkpoint schema `{}` (expected `{COLAB_SHOT_CHECKPOINT_SCHEMA_V3}`)",
                self.schema
            )));
        }
        validate_safe_component(&self.job_id, "checkpoint.job_id")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;
        if self.job_id != expected_job_id {
            return Err(ColabV3ClientError::ProtocolMismatch(format!(
                "checkpoint job_id `{}` does not match `{expected_job_id}`",
                self.job_id
            )));
        }
        if self.scene_index == 0 || self.shot_index == 0 || self.duration_flicks == 0 {
            return Err(ColabV3ClientError::ProtocolMismatch(
                "checkpoint scene_index, shot_index, and duration_flicks must be > 0".into(),
            ));
        }
        validate_safe_component(&self.artifact_filename, "checkpoint.artifact_filename")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;
        validate_blake3_hex_64(&self.model_sha256, "checkpoint.model_sha256")?;
        validate_blake3_hex_64(&self.guide_blake3, "checkpoint.guide_blake3")?;
        if self.status == ShotCheckpointState::Completed {
            validate_blake3_hex_64(&self.artifact_blake3, "checkpoint.artifact_blake3")?;
            if let Some(ref s256) = self.artifact_sha256 {
                validate_blake3_hex_64(s256, "checkpoint.artifact_sha256")?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColabWaveV3StageProgress {
    pub stage_index: u8,
    pub stage: ColabWaveStageV3,
    pub status: String,
    #[serde(default)]
    pub wall_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nvml_measured_joules: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColabWaveV3MechanicalGate {
    pub gate_id: String,
    pub passed: bool,
    pub prolog_sentinel_42mib_zero_heap_verified: bool,
    pub peak_sentinel_arena_bytes: u64,
    pub harding_max_flash_hz: f64,
    pub ebu_r128_integrated_lufs: f64,
    pub sanctuary_zero_taint_verified: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webgl2_texture_units_used: Option<u32>,
    pub whole_file_crc32c_verified: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nvml_measured_joules: Option<f64>,
}

impl ColabWaveV3MechanicalGate {
    pub fn verify_pass(&self) -> Result<(), ColabV3ClientError> {
        if !self.passed {
            return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                "mechanical gate `{}` did not pass",
                self.gate_id
            )));
        }
        if !self.prolog_sentinel_42mib_zero_heap_verified
            || self.peak_sentinel_arena_bytes > COLAB_V3_PROLOG_SENTINEL_MAX_BYTES
        {
            return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                "42 MiB Prolog Sentinel violation: verified={}, peak_bytes={}",
                self.prolog_sentinel_42mib_zero_heap_verified, self.peak_sentinel_arena_bytes
            )));
        }
        if !self.harding_max_flash_hz.is_finite()
            || self.harding_max_flash_hz >= COLAB_V3_HARDING_MAX_FLASH_HZ
        {
            return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                "ITU-R BT.1702 Harding gate violation: max_flash_hz={} >= 3.0 Hz",
                self.harding_max_flash_hz
            )));
        }
        if !self.ebu_r128_integrated_lufs.is_finite()
            || (self.ebu_r128_integrated_lufs - (-23.0)).abs() > 1.0
        {
            return Err(ColabV3ClientError::ConsentOrSafetyRejected(format!(
                "EBU R128 loudness gate violation: integrated_lufs={} outside -23.0 +/- 1.0 LUFS",
                self.ebu_r128_integrated_lufs
            )));
        }
        if !self.sanctuary_zero_taint_verified {
            return Err(ColabV3ClientError::SanctuaryTainted(
                "mechanical gate sanctuary_zero_taint_verified reported false".into(),
            ));
        }
        if !self.whole_file_crc32c_verified {
            return Err(ColabV3ClientError::ConsentOrSafetyRejected(
                "mechanical gate whole_file_crc32c_verified reported false".into(),
            ));
        }
        Ok(())
    }
}

fn default_artifact_receipt_schema_v3() -> String {
    COLAB_ARTIFACT_RECEIPT_SCHEMA_V3.to_owned()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColabWaveV3ArtifactReceipt {
    #[serde(default = "default_artifact_receipt_schema_v3")]
    pub schema: String,
    #[serde(default)]
    pub job_id: String,
    pub role: String,
    pub filename: String,
    pub bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blake3: Option<String>,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene_index: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot_index: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_at_epoch_s: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_path: Option<PathBuf>,
}

impl ColabWaveV3ArtifactReceipt {
    pub fn validate(&self, expected_job_id: &str, max_bytes: usize) -> Result<(), ColabV3ClientError> {
        if !self.job_id.is_empty() && self.job_id != expected_job_id {
            return Err(ColabV3ClientError::ProtocolMismatch(format!(
                "artifact receipt job_id `{}` does not match `{expected_job_id}`",
                self.job_id
            )));
        }
        validate_safe_component(&self.filename, "artifact filename")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;
        if self.bytes > max_bytes as u64 {
            return Err(ColabV3ClientError::ArtifactSizeExceeded {
                filename: self.filename.clone(),
                actual: self.bytes,
                max: max_bytes as u64,
            });
        }
        validate_blake3_hex_64(&self.sha256, "artifact.sha256")?;
        if let Some(ref b3) = self.blake3 {
            validate_blake3_hex_64(b3, "artifact.blake3")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColabWaveV3JobState {
    Queued,
    Running,
    Preempted,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColabWaveV3JobStatus {
    pub schema: String,
    pub job_id: String,
    pub routine: ColabV3Routine,
    pub hardware_profile: ColabHardwareProfileV3,
    pub status: ColabWaveV3JobState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_stage: Option<ColabWaveStageV3>,
    #[serde(default)]
    pub stage_checkpoints: Vec<ColabWaveV3StageProgress>,
    #[serde(default)]
    pub shot_checkpoints: Vec<ShotCheckpointV3>,
    #[serde(default)]
    pub artifacts: Vec<ColabWaveV3ArtifactReceipt>,
    #[serde(default)]
    pub resumed_shots: u32,
    #[serde(default)]
    pub synthesized_shots: u32,
    #[serde(default)]
    pub total_shots: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mechanical_gate: Option<ColabWaveV3MechanicalGate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default)]
    pub updated_at_epoch_s: u64,
}

impl ColabWaveV3JobStatus {
    pub fn validate(&self, expected_job_id: &str, max_artifact_bytes: usize) -> Result<(), ColabV3ClientError> {
        if self.schema != COLAB_JOB_STATUS_SCHEMA_V3 && self.schema != COLAB_WAVE_SCHEMA_V3 {
            return Err(ColabV3ClientError::ProtocolMismatch(format!(
                "unexpected status schema `{}` (expected `{COLAB_JOB_STATUS_SCHEMA_V3}` or `{COLAB_WAVE_SCHEMA_V3}`)",
                self.schema
            )));
        }
        validate_safe_component(&self.job_id, "job_id")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;
        if self.job_id != expected_job_id {
            return Err(ColabV3ClientError::ProtocolMismatch(format!(
                "returned job_id `{}` does not match expected `{expected_job_id}`",
                self.job_id
            )));
        }
        for cp in &self.shot_checkpoints {
            cp.validate(expected_job_id)?;
        }
        for art in &self.artifacts {
            art.validate(expected_job_id, max_artifact_bytes)?;
        }
        Ok(())
    }

    pub fn verify_completed_with_gate(&self) -> Result<(), ColabV3ClientError> {
        if self.status != ColabWaveV3JobState::Completed {
            return Err(ColabV3ClientError::ProtocolMismatch(format!(
                "job `{}` is {:?}, not completed",
                self.job_id, self.status
            )));
        }
        let gate = self.mechanical_gate.as_ref().ok_or_else(|| {
            ColabV3ClientError::ConsentOrSafetyRejected(format!(
                "completed job `{}` missing mandatory `mechanical_gate` report",
                self.job_id
            ))
        })?;
        gate.verify_pass()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResumeWaveV3Request {
    pub schema: String,
    pub job_id: String,
    pub checkpoints: Vec<ShotCheckpointV3>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedDownloadedArtifact {
    pub receipt: ColabWaveV3ArtifactReceipt,
    pub bytes: Vec<u8>,
    pub computed_blake3: String,
    pub computed_sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DriveQueueJobState {
    Pending,
    Running,
    Preempted,
    Completed,
    NotFound,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DriveQueuePollResult {
    pub job_id: String,
    pub queue_state: DriveQueueJobState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<ColabWaveV3JobStatus>,
    #[serde(default)]
    pub checkpoints: Vec<ShotCheckpointV3>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_dir: Option<PathBuf>,
}
