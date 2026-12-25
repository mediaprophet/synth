// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::ColabV3ClientError;
use std::io::Read;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) const USER_AGENT_V3: &str =
    "Webizen-AI-Synth-ColabV3/0.1 (+https://github.com/mediaprophet/synth)";
pub(super) const MAX_HTTP_STATUS_JSON_BYTES: usize = 32 * 1024 * 1024;
const MAX_HTTP_ERROR_BODY_BYTES: usize = 4096;

pub(super) fn validate_bearer_token(raw: &str) -> Result<String, ColabV3ClientError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ColabV3ClientError::MissingBearerToken);
    }
    if trimmed
        .bytes()
        .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    {
        return Err(ColabV3ClientError::InvalidEndpointUrl(
            "Bearer token must not contain whitespace or control characters".into(),
        ));
    }
    Ok(trimmed.to_owned())
}

pub(super) fn map_ureq_result(
    res: Result<ureq::Response, ureq::Error>,
    method: &str,
    path: &str,
) -> Result<ureq::Response, ColabV3ClientError> {
    match res {
        Ok(resp) => {
            let status = resp.status();
            if (200..300).contains(&status) {
                Ok(resp)
            } else {
                let detail = read_bounded_error_body(resp);
                Err(ColabV3ClientError::HttpStatus {
                    status,
                    method: method.to_owned(),
                    path: path.to_owned(),
                    detail,
                })
            }
        }
        Err(ureq::Error::Status(status, resp)) => {
            let detail = read_bounded_error_body(resp);
            Err(ColabV3ClientError::HttpStatus {
                status,
                method: method.to_owned(),
                path: path.to_owned(),
                detail,
            })
        }
        Err(ureq::Error::Transport(transport)) => Err(ColabV3ClientError::Transport(format!(
            "{method} {path} transport failure ({})",
            transport.kind()
        ))),
    }
}

fn read_bounded_error_body(resp: ureq::Response) -> String {
    let mut reader = resp.into_reader();
    let mut buf = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                let take = n.min(MAX_HTTP_ERROR_BODY_BYTES.saturating_sub(buf.len()));
                buf.extend_from_slice(&chunk[..take]);
                if buf.len() >= MAX_HTTP_ERROR_BODY_BYTES {
                    break;
                }
            }
        }
    }
    String::from_utf8_lossy(&buf).trim().to_owned()
}

pub(super) fn read_bounded_response(
    resp: ureq::Response,
    max_bytes: usize,
    label: &str,
) -> Result<Vec<u8>, ColabV3ClientError> {
    if let Some(cl_hdr) = resp.header("Content-Length") {
        if let Ok(len) = cl_hdr.trim().parse::<u64>() {
            if len > max_bytes as u64 {
                return Err(ColabV3ClientError::ArtifactSizeExceeded {
                    filename: label.to_owned(),
                    actual: len,
                    max: max_bytes as u64,
                });
            }
        }
    }
    let mut reader = resp.into_reader();
    let mut out = Vec::new();
    let mut chunk = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut chunk).map_err(|e| {
            ColabV3ClientError::Transport(format!("HTTP read failed for `{label}`: {e}"))
        })?;
        if n == 0 {
            break;
        }
        let next_len = out.len().saturating_add(n);
        if next_len > max_bytes {
            return Err(ColabV3ClientError::ArtifactSizeExceeded {
                filename: label.to_owned(),
                actual: next_len as u64,
                max: max_bytes as u64,
            });
        }
        out.extend_from_slice(&chunk[..n]);
    }
    Ok(out)
}

pub(super) fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
