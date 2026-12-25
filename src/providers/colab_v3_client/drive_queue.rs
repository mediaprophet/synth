// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::http_helpers::now_epoch_secs;
use super::manifest::ColabWaveV3Manifest;
use super::routines::{compute_blake3_hex, compute_sha256_hex};
use super::status::{
    ColabWaveV3ArtifactReceipt, ColabWaveV3JobStatus, DriveQueueJobState, DriveQueuePollResult,
    ShotCheckpointV3, VerifiedDownloadedArtifact,
};
use super::types::ColabV3ClientError;
use super::COLAB_V3_MAX_ARTIFACT_BYTES;
use crate::mcp_full::colab::validate_safe_component;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

/// Atomically stage a `synth.colab-wave/v3` manifest into the local Google Drive sync queue
/// (`{queue_root}/pending/{job_id}/job.json`) after enforcing all fail-closed pre-flight gates.
pub fn submit_to_drive_queue(
    queue_dir: &Path,
    manifest: &ColabWaveV3Manifest,
) -> Result<PathBuf, ColabV3ClientError> {
    submit_to_drive_queue_with_files(queue_dir, manifest, &[])
}

/// Atomically stage a `synth.colab-wave/v3` manifest and auxiliary input files into the Drive queue.
pub fn submit_to_drive_queue_with_files(
    queue_dir: &Path,
    manifest: &ColabWaveV3Manifest,
    input_files: &[(&str, &[u8])],
) -> Result<PathBuf, ColabV3ClientError> {
    manifest.validate_preflight()?;
    let queue_base = resolve_drive_queue_base(queue_dir)?;
    let pending_root = queue_base.join("pending");
    let running_root = queue_base.join("running");
    let completed_root = queue_base.join("completed");
    let checkpoints_root = queue_base.join("checkpoints");
    for dir in [&pending_root, &running_root, &completed_root, &checkpoints_root] {
        fs::create_dir_all(dir)
            .map_err(|e| ColabV3ClientError::Io(format!("create `{}`: {e}", dir.display())))?;
    }

    let safe_job_id = validate_safe_component(&manifest.job_id, "job_id")
        .map_err(ColabV3ClientError::InvalidSafeComponent)?;
    let job_pending_dir = pending_root.join(&safe_job_id);
    fs::create_dir_all(&job_pending_dir).map_err(|e| {
        ColabV3ClientError::Io(format!("create `{}`: {e}", job_pending_dir.display()))
    })?;

    for (fname, bytes) in input_files {
        let safe_fname = validate_safe_component(fname, "input filename")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;
        atomic_write_bytes(&job_pending_dir.join(safe_fname), bytes)?;
    }

    let job_bytes = serde_json::to_vec_pretty(manifest)
        .map_err(|e| ColabV3ClientError::Json(format!("serialize manifest: {e}")))?;
    let job_json_path = job_pending_dir.join("job.json");
    atomic_write_bytes(&job_json_path, &job_bytes)?;
    Ok(job_json_path)
}

/// Poll the local Google Drive sync queue for a `synth.colab-wave/v3` job receipt and shot checkpoints.
pub fn poll_drive_queue_receipt(
    queue_dir: &Path,
    job_id: &str,
) -> Result<DriveQueuePollResult, ColabV3ClientError> {
    let safe_job_id = validate_safe_component(job_id, "job_id")
        .map_err(ColabV3ClientError::InvalidSafeComponent)?;
    let queue_base = resolve_drive_queue_base(queue_dir)?;
    let checkpoints = load_drive_shot_checkpoints(&queue_base, &safe_job_id)?;

    let completed_dir = queue_base.join("completed").join(&safe_job_id);
    let receipt_path = completed_dir.join("receipt.json");
    if receipt_path.is_file() {
        let bytes = fs::read(&receipt_path).map_err(|e| {
            ColabV3ClientError::Io(format!("read `{}`: {e}", receipt_path.display()))
        })?;
        let status: ColabWaveV3JobStatus = serde_json::from_slice(&bytes).map_err(|e| {
            ColabV3ClientError::Json(format!("parse `{}`: {e}", receipt_path.display()))
        })?;
        status.validate(&safe_job_id, COLAB_V3_MAX_ARTIFACT_BYTES)?;
        return Ok(DriveQueuePollResult {
            job_id: safe_job_id,
            queue_state: DriveQueueJobState::Completed,
            status: Some(status),
            checkpoints,
            artifact_dir: Some(completed_dir),
        });
    }

    let running_dir = queue_base.join("running").join(&safe_job_id);
    if running_dir.is_dir() {
        let partial_status = running_dir
            .join("status.json")
            .is_file()
            .then(|| fs::read(running_dir.join("status.json")))
            .transpose()
            .map_err(|e| ColabV3ClientError::Io(format!("read running status.json: {e}")))?
            .map(|b| serde_json::from_slice::<ColabWaveV3JobStatus>(&b))
            .transpose()
            .map_err(|e| ColabV3ClientError::Json(format!("parse running status.json: {e}")))?;
        if let Some(ref st) = partial_status {
            st.validate(&safe_job_id, COLAB_V3_MAX_ARTIFACT_BYTES)?;
        }
        return Ok(DriveQueuePollResult {
            job_id: safe_job_id,
            queue_state: DriveQueueJobState::Running,
            status: partial_status,
            checkpoints,
            artifact_dir: Some(running_dir),
        });
    }

    let pending_job = queue_base.join("pending").join(&safe_job_id).join("job.json");
    if pending_job.is_file() {
        return Ok(DriveQueuePollResult {
            job_id: safe_job_id,
            queue_state: DriveQueueJobState::Pending,
            status: None,
            checkpoints,
            artifact_dir: None,
        });
    }

    if !checkpoints.is_empty() {
        return Ok(DriveQueuePollResult {
            job_id: safe_job_id,
            queue_state: DriveQueueJobState::Preempted,
            status: None,
            checkpoints,
            artifact_dir: None,
        });
    }

    Ok(DriveQueuePollResult {
        job_id: safe_job_id,
        queue_state: DriveQueueJobState::NotFound,
        status: None,
        checkpoints: Vec::new(),
        artifact_dir: None,
    })
}

/// Verify completion gate and BLAKE3 digests for all Drive-queue completed artifacts before copying to `dest_dir`.
pub fn collect_drive_queue_artifacts(
    queue_dir: &Path,
    status: &ColabWaveV3JobStatus,
    dest_dir: &Path,
) -> Result<Vec<VerifiedDownloadedArtifact>, ColabV3ClientError> {
    status.validate(&status.job_id, COLAB_V3_MAX_ARTIFACT_BYTES)?;
    status.verify_completed_with_gate()?;
    let queue_base = resolve_drive_queue_base(queue_dir)?;
    let completed_dir = queue_base.join("completed").join(&status.job_id);
    if !completed_dir.is_dir() {
        return Err(ColabV3ClientError::Io(format!(
            "completed Drive queue directory `{}` does not exist",
            completed_dir.display()
        )));
    }

    let mut verified = Vec::with_capacity(status.artifacts.len());
    for receipt in &status.artifacts {
        receipt.validate(&status.job_id, COLAB_V3_MAX_ARTIFACT_BYTES)?;
        let safe_fname = validate_safe_component(&receipt.filename, "artifact filename")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;
        let src_path = completed_dir.join(&safe_fname);
        let meta = fs::metadata(&src_path).map_err(|e| {
            ColabV3ClientError::Io(format!("stat `{}`: {e}", src_path.display()))
        })?;
        if meta.len() > COLAB_V3_MAX_ARTIFACT_BYTES as u64 {
            return Err(ColabV3ClientError::ArtifactSizeExceeded {
                filename: safe_fname,
                actual: meta.len(),
                max: COLAB_V3_MAX_ARTIFACT_BYTES as u64,
            });
        }
        let bytes = fs::read(&src_path).map_err(|e| {
            ColabV3ClientError::Io(format!("read `{}`: {e}", src_path.display()))
        })?;
        verified.push(verify_and_optionally_persist_artifact(
            receipt,
            &status.job_id,
            bytes,
            Some(dest_dir),
        )?);
    }
    Ok(verified)
}

pub(super) fn verify_and_optionally_persist_artifact(
    receipt: &ColabWaveV3ArtifactReceipt,
    safe_job_id: &str,
    bytes: Vec<u8>,
    dest_dir: Option<&Path>,
) -> Result<VerifiedDownloadedArtifact, ColabV3ClientError> {
    let safe_filename = validate_safe_component(&receipt.filename, "artifact filename")
        .map_err(ColabV3ClientError::InvalidSafeComponent)?;
    let actual_blake3 = compute_blake3_hex(&bytes);
    if let Some(ref expected_b3) = receipt.blake3 {
        if !actual_blake3.eq_ignore_ascii_case(expected_b3) {
            return Err(ColabV3ClientError::Blake3DigestMismatch {
                filename: safe_filename,
                expected: expected_b3.to_ascii_lowercase(),
                actual: actual_blake3,
            });
        }
    }
    let actual_sha256 = compute_sha256_hex(&bytes);
    if !actual_sha256.eq_ignore_ascii_case(&receipt.sha256) {
        return Err(ColabV3ClientError::Sha256DigestMismatch {
            filename: safe_filename,
            expected: receipt.sha256.to_ascii_lowercase(),
            actual: actual_sha256,
        });
    }
    if bytes.len() as u64 != receipt.bytes {
        return Err(ColabV3ClientError::ProtocolMismatch(format!(
            "artifact `{safe_filename}` byte length {} does not match receipt {}",
            bytes.len(),
            receipt.bytes
        )));
    }

    let mut verified_receipt = receipt.clone();
    verified_receipt.job_id = safe_job_id.to_owned();
    verified_receipt.blake3 = Some(actual_blake3.clone());
    verified_receipt.sha256 = actual_sha256.clone();
    verified_receipt.verified_at_epoch_s = Some(now_epoch_secs());

    if let Some(dir) = dest_dir {
        fs::create_dir_all(dir)
            .map_err(|e| ColabV3ClientError::Io(format!("create `{}`: {e}", dir.display())))?;
        let dest_path = dir.join(&safe_filename);
        atomic_write_bytes(&dest_path, &bytes)?;
        verified_receipt.local_path = Some(dest_path);
    }

    Ok(VerifiedDownloadedArtifact {
        receipt: verified_receipt,
        bytes,
        computed_blake3: actual_blake3,
        computed_sha256: actual_sha256,
    })
}

fn load_drive_shot_checkpoints(
    queue_base: &Path,
    safe_job_id: &str,
) -> Result<Vec<ShotCheckpointV3>, ColabV3ClientError> {
    let cp_dir = queue_base.join("checkpoints").join(safe_job_id);
    if !cp_dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut paths: Vec<PathBuf> = fs::read_dir(&cp_dir)
        .map_err(|e| ColabV3ClientError::Io(format!("read_dir `{}`: {e}", cp_dir.display())))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|p| {
            p.is_file()
                && p.file_name()
                    .and_then(OsStr::to_str)
                    .is_some_and(|name| {
                        name.starts_with("shot_") && name.ends_with(".checkpoint.json")
                    })
        })
        .collect();
    paths.sort();

    let mut checkpoints = Vec::with_capacity(paths.len());
    for path in paths {
        let bytes = fs::read(&path)
            .map_err(|e| ColabV3ClientError::Io(format!("read `{}`: {e}", path.display())))?;
        let cp: ShotCheckpointV3 = serde_json::from_slice(&bytes)
            .map_err(|e| ColabV3ClientError::Json(format!("parse `{}`: {e}", path.display())))?;
        cp.validate(safe_job_id)?;
        checkpoints.push(cp);
    }
    Ok(checkpoints)
}

pub(super) fn validate_drive_queue_path(path: &Path) -> Result<PathBuf, ColabV3ClientError> {
    let s = path.to_string_lossy();
    if s.trim().is_empty() || s.contains("..") {
        return Err(ColabV3ClientError::InvalidSafeComponent(
            "drive_queue_dir must be non-empty and must not contain '..'".into(),
        ));
    }
    Ok(path.to_path_buf())
}

fn resolve_drive_queue_base(queue_dir: &Path) -> Result<PathBuf, ColabV3ClientError> {
    let validated = validate_drive_queue_path(queue_dir)?;
    let is_direct_queue_dir = validated.file_name() == Some(OsStr::new("queue"))
        || validated.join("pending").is_dir()
        || validated.join("completed").is_dir()
        || validated.join("running").is_dir();
    if is_direct_queue_dir {
        Ok(validated)
    } else {
        Ok(validated.join("queue"))
    }
}

fn atomic_write_bytes(target: &Path, bytes: &[u8]) -> Result<(), ColabV3ClientError> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| ColabV3ClientError::Io(format!("create `{}`: {e}", parent.display())))?;
    }
    let mut tmp_name = target
        .file_name()
        .unwrap_or_else(|| OsStr::new("artifact"))
        .to_os_string();
    tmp_name.push(format!(".{}.tmp", std::process::id()));
    let tmp_path = target.with_file_name(tmp_name);
    fs::write(&tmp_path, bytes)
        .map_err(|e| ColabV3ClientError::Io(format!("write `{}`: {e}", tmp_path.display())))?;
    if let Err(err) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(ColabV3ClientError::Io(format!(
            "rename `{}` -> `{}`: {err}",
            tmp_path.display(),
            target.display()
        )));
    }
    Ok(())
}
