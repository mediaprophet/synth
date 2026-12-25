// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::drive_queue::{
    collect_drive_queue_artifacts, poll_drive_queue_receipt, submit_to_drive_queue,
    validate_drive_queue_path, verify_and_optionally_persist_artifact,
};
use super::http_helpers::{
    map_ureq_result, read_bounded_response, validate_bearer_token, MAX_HTTP_STATUS_JSON_BYTES,
    USER_AGENT_V3,
};
use super::manifest::ColabWaveV3Manifest;
use super::routines::contains_sanctuary_taint_value;
use super::status::{
    ColabWaveV3ArtifactReceipt, ColabWaveV3JobStatus, DriveQueuePollResult, ResumeWaveV3Request,
    ShotCheckpointV3, VerifiedDownloadedArtifact,
};
use super::types::ColabV3ClientError;
use super::{
    COLAB_V3_DEFAULT_TIMEOUT_SECS, COLAB_V3_DOWNLOAD_TIMEOUT_SECS, COLAB_V3_MAX_ARTIFACT_BYTES,
    COLAB_WAVE_SCHEMA_V3,
};
use crate::mcp_full::colab::{
    resolve_colab_api_token, validate_safe_component, validate_worker_endpoint_url,
};
use serde_json::Value;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Real `synth.colab-wave/v3` HTTP (`:8099` Bearer) + Google Drive Queue client.
#[derive(Clone)]
pub struct ColabWaveV3Client {
    endpoint_url: Option<String>,
    bearer_token: Option<String>,
    drive_queue_dir: Option<PathBuf>,
    timeout: Duration,
    download_timeout: Duration,
    max_artifact_bytes: usize,
    agent: ureq::Agent,
    download_agent: ureq::Agent,
}

impl fmt::Debug for ColabWaveV3Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ColabWaveV3Client")
            .field("endpoint_url", &self.endpoint_url)
            .field(
                "bearer_token",
                &self.bearer_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("drive_queue_dir", &self.drive_queue_dir)
            .field("timeout", &self.timeout)
            .field("download_timeout", &self.download_timeout)
            .field("max_artifact_bytes", &self.max_artifact_bytes)
            .finish()
    }
}

impl ColabWaveV3Client {
    /// Construct an authenticated HTTP(S) client (`https://...` remote, or `http://127.0.0.1[:8099]` loopback).
    /// Fails closed if `bearer_token` is empty, contains control characters, or `endpoint_url` is invalid.
    pub fn new(
        endpoint_url: impl Into<String>,
        bearer_token: impl Into<String>,
    ) -> Result<Self, ColabV3ClientError> {
        let raw_url = endpoint_url.into();
        let validated_url =
            validate_worker_endpoint_url(&raw_url).map_err(ColabV3ClientError::InvalidEndpointUrl)?;
        let raw_token = bearer_token.into();
        let validated_token = validate_bearer_token(&raw_token)?;
        let timeout = Duration::from_secs(COLAB_V3_DEFAULT_TIMEOUT_SECS);
        let download_timeout = Duration::from_secs(COLAB_V3_DOWNLOAD_TIMEOUT_SECS);
        Ok(Self {
            endpoint_url: Some(validated_url),
            bearer_token: Some(validated_token),
            drive_queue_dir: None,
            timeout,
            download_timeout,
            max_artifact_bytes: COLAB_V3_MAX_ARTIFACT_BYTES,
            agent: crate::pq_tls::agent(timeout, 0, USER_AGENT_V3),
            download_agent: crate::pq_tls::agent(download_timeout, 0, USER_AGENT_V3),
        })
    }

    /// Construct an authenticated HTTP(S) client using `.synth/secrets.json` (`colab-ultra`) or `SYNTH_COLAB_TOKEN`.
    pub fn from_store(endpoint_url: impl Into<String>) -> Result<Self, ColabV3ClientError> {
        let token = resolve_colab_api_token().ok_or(ColabV3ClientError::MissingBearerToken)?;
        Self::new(endpoint_url, token)
    }

    /// Construct a Drive-queue-only client (HTTP requests will fail closed without endpoint & Bearer token).
    pub fn drive_queue_only(drive_queue_dir: impl AsRef<Path>) -> Result<Self, ColabV3ClientError> {
        let validated_dir = validate_drive_queue_path(drive_queue_dir.as_ref())?;
        let timeout = Duration::from_secs(COLAB_V3_DEFAULT_TIMEOUT_SECS);
        let download_timeout = Duration::from_secs(COLAB_V3_DOWNLOAD_TIMEOUT_SECS);
        Ok(Self {
            endpoint_url: None,
            bearer_token: None,
            drive_queue_dir: Some(validated_dir),
            timeout,
            download_timeout,
            max_artifact_bytes: COLAB_V3_MAX_ARTIFACT_BYTES,
            agent: crate::pq_tls::agent(timeout, 0, USER_AGENT_V3),
            download_agent: crate::pq_tls::agent(download_timeout, 0, USER_AGENT_V3),
        })
    }

    pub fn with_drive_queue_dir(
        mut self,
        drive_queue_dir: impl AsRef<Path>,
    ) -> Result<Self, ColabV3ClientError> {
        self.drive_queue_dir = Some(validate_drive_queue_path(drive_queue_dir.as_ref())?);
        Ok(self)
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        let bounded = timeout.max(Duration::from_secs(1));
        self.timeout = bounded;
        self.agent = crate::pq_tls::agent(bounded, 0, USER_AGENT_V3);
        self
    }

    pub fn with_download_timeout(mut self, timeout: Duration) -> Self {
        let bounded = timeout.max(Duration::from_secs(1));
        self.download_timeout = bounded;
        self.download_agent = crate::pq_tls::agent(bounded, 0, USER_AGENT_V3);
        self
    }

    pub fn with_max_artifact_bytes(mut self, max_bytes: usize) -> Self {
        self.max_artifact_bytes = max_bytes.max(1024);
        self
    }

    pub fn endpoint_url(&self) -> Option<&str> {
        self.endpoint_url.as_deref()
    }

    pub fn drive_queue_dir(&self) -> Option<&Path> {
        self.drive_queue_dir.as_deref()
    }

    fn require_http_auth(&self) -> Result<(&str, String), ColabV3ClientError> {
        let base_url = self
            .endpoint_url
            .as_deref()
            .ok_or(ColabV3ClientError::MissingEndpointUrl)?;
        let token = self
            .bearer_token
            .as_deref()
            .ok_or(ColabV3ClientError::MissingBearerToken)?;
        let clean = validate_bearer_token(token)?;
        Ok((base_url, format!("Bearer {clean}")))
    }

    /// Submit a `synth.colab-wave/v3` manifest over HTTP (`POST /v3/jobs`) with `Authorization: Bearer`.
    pub fn submit_manifest(
        &self,
        manifest: &ColabWaveV3Manifest,
    ) -> Result<ColabWaveV3JobStatus, ColabV3ClientError> {
        manifest.validate_preflight()?;
        let (base_url, auth_header) = self.require_http_auth()?;
        let path = "/v3/jobs";
        let full_url = format!("{base_url}{path}");
        let body = serde_json::to_string(manifest)
            .map_err(|e| ColabV3ClientError::Json(format!("serialize manifest: {e}")))?;

        let resp = map_ureq_result(
            self.agent
                .post(&full_url)
                .set("Authorization", &auth_header)
                .set("Content-Type", "application/json")
                .set("Accept", "application/json")
                .send_string(&body),
            "POST",
            path,
        )?;
        let raw = read_bounded_response(resp, MAX_HTTP_STATUS_JSON_BYTES, path)?;
        let status: ColabWaveV3JobStatus = serde_json::from_slice(&raw)
            .map_err(|e| ColabV3ClientError::Json(format!("parse POST /v3/jobs status: {e}")))?;
        status.validate(&manifest.job_id, self.max_artifact_bytes)?;
        Ok(status)
    }

    /// Poll a `synth.colab-wave/v3` job (`GET /v3/jobs/{id}`) with `Authorization: Bearer`.
    pub fn poll_job_status(
        &self,
        job_id: &str,
    ) -> Result<ColabWaveV3JobStatus, ColabV3ClientError> {
        let safe_job_id = validate_safe_component(job_id, "job_id")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;
        let (base_url, auth_header) = self.require_http_auth()?;
        let path = format!("/v3/jobs/{safe_job_id}");
        let full_url = format!("{base_url}{path}");

        let resp = map_ureq_result(
            self.agent
                .get(&full_url)
                .set("Authorization", &auth_header)
                .set("Accept", "application/json")
                .call(),
            "GET",
            &path,
        )?;
        let raw = read_bounded_response(resp, MAX_HTTP_STATUS_JSON_BYTES, &path)?;
        let status: ColabWaveV3JobStatus = serde_json::from_slice(&raw)
            .map_err(|e| ColabV3ClientError::Json(format!("parse GET {path} status: {e}")))?;
        status.validate(&safe_job_id, self.max_artifact_bytes)?;
        Ok(status)
    }

    /// Resume a preempted `synth.colab-wave/v3` job from per-shot checkpoints (`POST /v3/jobs/{id}/resume`).
    pub fn resume_from_checkpoints(
        &self,
        job_id: &str,
        checkpoints: &[ShotCheckpointV3],
        extra_params: Option<Value>,
    ) -> Result<ColabWaveV3JobStatus, ColabV3ClientError> {
        let safe_job_id = validate_safe_component(job_id, "job_id")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;
        if let Some(ref p) = extra_params {
            if contains_sanctuary_taint_value(p) {
                return Err(ColabV3ClientError::SanctuaryTainted(format!(
                    "resume `{safe_job_id}` rejected: Sanctuary `TaintedLocalOnly` flag detected in params"
                )));
            }
        }
        for cp in checkpoints {
            cp.validate(&safe_job_id)?;
        }

        let (base_url, auth_header) = self.require_http_auth()?;
        let path = format!("/v3/jobs/{safe_job_id}/resume");
        let full_url = format!("{base_url}{path}");
        let payload = ResumeWaveV3Request {
            schema: COLAB_WAVE_SCHEMA_V3.to_owned(),
            job_id: safe_job_id.clone(),
            checkpoints: checkpoints.to_vec(),
            params: extra_params,
        };
        let body = serde_json::to_string(&payload)
            .map_err(|e| ColabV3ClientError::Json(format!("serialize resume request: {e}")))?;

        let resp = map_ureq_result(
            self.agent
                .post(&full_url)
                .set("Authorization", &auth_header)
                .set("Content-Type", "application/json")
                .set("Accept", "application/json")
                .send_string(&body),
            "POST",
            &path,
        )?;
        let raw = read_bounded_response(resp, MAX_HTTP_STATUS_JSON_BYTES, &path)?;
        let status: ColabWaveV3JobStatus = serde_json::from_slice(&raw)
            .map_err(|e| ColabV3ClientError::Json(format!("parse POST {path} status: {e}")))?;
        status.validate(&safe_job_id, self.max_artifact_bytes)?;
        Ok(status)
    }

    /// Download a remote artifact (`GET /v3/jobs/{id}/artifacts/{name}`) and verify BLAKE3 (+ optional SHA-256)
    /// fail-closed before atomically committing to `dest_dir`.
    pub fn download_verified_artifact(
        &self,
        job_id: &str,
        receipt: &ColabWaveV3ArtifactReceipt,
        dest_dir: Option<&Path>,
    ) -> Result<VerifiedDownloadedArtifact, ColabV3ClientError> {
        let safe_job_id = validate_safe_component(job_id, "job_id")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;
        receipt.validate(&safe_job_id, self.max_artifact_bytes)?;
        let safe_filename = validate_safe_component(&receipt.filename, "artifact filename")
            .map_err(ColabV3ClientError::InvalidSafeComponent)?;

        let (base_url, auth_header) = self.require_http_auth()?;
        let path = format!("/v3/jobs/{safe_job_id}/artifacts/{safe_filename}");
        let full_url = format!("{base_url}{path}");

        let resp = map_ureq_result(
            self.download_agent
                .get(&full_url)
                .set("Authorization", &auth_header)
                .set("Accept", "application/octet-stream")
                .call(),
            "GET",
            &path,
        )?;
        let bytes = read_bounded_response(resp, self.max_artifact_bytes, &safe_filename)?;

        verify_and_optionally_persist_artifact(receipt, &safe_job_id, bytes, dest_dir)
    }

    /// Verify the completion mechanical gate and download + BLAKE3-verify every artifact in `status`.
    pub fn download_all_verified_artifacts(
        &self,
        status: &ColabWaveV3JobStatus,
        dest_dir: &Path,
    ) -> Result<Vec<VerifiedDownloadedArtifact>, ColabV3ClientError> {
        status.validate(&status.job_id, self.max_artifact_bytes)?;
        status.verify_completed_with_gate()?;
        let mut out = Vec::with_capacity(status.artifacts.len());
        for art in &status.artifacts {
            out.push(self.download_verified_artifact(&status.job_id, art, Some(dest_dir))?);
        }
        Ok(out)
    }

    pub fn submit_to_drive_queue(
        &self,
        queue_dir: &Path,
        manifest: &ColabWaveV3Manifest,
    ) -> Result<PathBuf, ColabV3ClientError> {
        submit_to_drive_queue(queue_dir, manifest)
    }

    pub fn poll_drive_queue_receipt(
        &self,
        queue_dir: &Path,
        job_id: &str,
    ) -> Result<DriveQueuePollResult, ColabV3ClientError> {
        poll_drive_queue_receipt(queue_dir, job_id)
    }

    pub fn collect_drive_queue_artifacts(
        &self,
        queue_dir: &Path,
        status: &ColabWaveV3JobStatus,
        dest_dir: &Path,
    ) -> Result<Vec<VerifiedDownloadedArtifact>, ColabV3ClientError> {
        collect_drive_queue_artifacts(queue_dir, status, dest_dir)
    }
}
