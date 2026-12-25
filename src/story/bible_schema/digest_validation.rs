// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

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

pub(super) fn default_turnaround_focal_mm() -> f32 {
    50.0
}

pub(super) fn default_lora_weight() -> f32 {
    1.0
}

pub(super) fn default_stride_cadence_hz() -> f32 {
    1.85
}

pub(super) fn default_proxemic_radius_m() -> f32 {
    1.2
}

pub(super) fn default_gesture_amplitude() -> f32 {
    1.0
}

pub(super) fn default_shutter_angle_deg() -> f32 {
    180.0
}

pub(super) fn default_target_lufs() -> f32 {
    -23.0
}
