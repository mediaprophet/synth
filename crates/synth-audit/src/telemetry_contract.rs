// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Typed, read-only Webizen audit telemetry contract extracted from passive DOM
//! payloads (zero JavaScript evaluation).

use std::collections::BTreeMap;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::browser::probes::is_software_adapter;

/// Canonical schema identifier for embedded read-only Webizen audit telemetry.
pub const TELEMETRY_CONTRACT_SCHEMA: &str = "webizen.audit-telemetry/v1";

/// Expected HTML `<script>` element identifier carrying embedded JSON telemetry.
pub const TELEMETRY_SCRIPT_ID: &str = "webizen-audit-telemetry";

/// Negotiated GPU backend and isolation status reported by the runtime.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuNegotiationInfo {
    pub requested_backend: String,
    pub selected_backend: String,
    pub adapter_name: String,
    pub vendor: String,
    pub is_software_fallback: bool,
    pub cross_origin_isolated: bool,
}

/// Summary frame-timing distribution computed from frame delta samples (ms).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameTimingHistogram {
    pub sample_count: usize,
    pub avg_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
    pub fps_avg: f64,
    pub fps_min: f64,
}

impl FrameTimingHistogram {
    /// Compute summary statistics from frame delta samples in milliseconds.
    ///
    /// Non-finite and negative values are ignored. An empty or all-filtered
    /// slice yields zeroed metrics.
    pub fn from_frame_deltas_ms(deltas: &[f64]) -> Self {
        let mut sorted: Vec<f64> = deltas
            .iter()
            .copied()
            .filter(|d| d.is_finite() && *d >= 0.0)
            .collect();
        if sorted.is_empty() {
            return Self {
                sample_count: 0,
                avg_ms: 0.0,
                p95_ms: 0.0,
                p99_ms: 0.0,
                max_ms: 0.0,
                fps_avg: 0.0,
                fps_min: 0.0,
            };
        }
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let sample_count = sorted.len();
        let sum: f64 = sorted.iter().sum();
        let avg_ms = sum / sample_count as f64;
        let max_ms = sorted[sample_count - 1];
        let p95_ms = nearest_rank_percentile(&sorted, 0.95);
        let p99_ms = nearest_rank_percentile(&sorted, 0.99);
        let fps_avg = if avg_ms > 0.0 { 1000.0 / avg_ms } else { 0.0 };
        let fps_min = if max_ms > 0.0 { 1000.0 / max_ms } else { 0.0 };
        Self {
            sample_count,
            avg_ms,
            p95_ms,
            p99_ms,
            max_ms,
            fps_avg,
            fps_min,
        }
    }
}

fn nearest_rank_percentile(sorted: &[f64], p: f64) -> f64 {
    debug_assert!(!sorted.is_empty());
    let rank = (sorted.len() as f64 * p).ceil() as usize;
    let idx = rank.saturating_sub(1).min(sorted.len() - 1);
    sorted[idx]
}

/// Scene upload, physics, streaming, and integrity counters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RenderSceneCounters {
    pub meshes_uploaded: u64,
    pub placements_submitted: u64,
    pub physics_substeps: u64,
    pub cpu_skinning_fallback: bool,
    pub cpu_uploaded_vertices: u64,
    pub lru_evictions: u64,
    pub initial_pull_ratio: f64,
    pub merkle_verified_chunks: u64,
    pub quarantined_peers: u64,
}

/// Typed, read-only audit telemetry payload exposed by a running viewport.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WebizenAuditTelemetry {
    pub schema: String,
    pub gpu: GpuNegotiationInfo,
    pub frames: FrameTimingHistogram,
    pub scene: RenderSceneCounters,
    #[serde(default)]
    pub camera_position: Option<[f64; 3]>,
    #[serde(default)]
    pub extra: BTreeMap<String, Value>,
}

/// Parse and validate a [`WebizenAuditTelemetry`] payload directly from JSON.
pub fn parse_from_json_str(raw: &str) -> Result<WebizenAuditTelemetry> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        bail!("audit telemetry JSON payload is empty");
    }
    let telemetry: WebizenAuditTelemetry =
        serde_json::from_str(trimmed).context("deserialize WebizenAuditTelemetry JSON")?;
    if telemetry.schema != TELEMETRY_CONTRACT_SCHEMA {
        bail!(
            "unsupported telemetry schema '{}' (expected '{}')",
            telemetry.schema,
            TELEMETRY_CONTRACT_SCHEMA
        );
    }
    Ok(telemetry)
}

/// Extract and parse `<script type="application/json" id="webizen-audit-telemetry">...</script>`
/// from raw DOM HTML using pure Rust scanning (zero JavaScript evaluation).
pub fn parse_from_dom_html(html: &str) -> Result<WebizenAuditTelemetry> {
    parse_from_dom_html_opt(html)?.with_context(|| {
        format!(
            "missing <script type=\"application/json\" id=\"{TELEMETRY_SCRIPT_ID}\"> element in DOM HTML"
        )
    })
}

/// Same as [`parse_from_dom_html`], returning `Ok(None)` when no telemetry
/// script element is present and `Err` when present but malformed.
pub fn parse_from_dom_html_opt(html: &str) -> Result<Option<WebizenAuditTelemetry>> {
    let Some(json_body) = extract_telemetry_script_body(html) else {
        return Ok(None);
    };
    parse_from_json_str(json_body).map(Some)
}

fn extract_telemetry_script_body(html: &str) -> Option<&str> {
    let lower = html.to_ascii_lowercase();
    let mut cursor = 0usize;
    while let Some(rel) = lower[cursor..].find("<script") {
        let tag_start = cursor + rel;
        let after_name = tag_start + "<script".len();
        let next_byte = lower.as_bytes().get(after_name).copied()?;
        if !next_byte.is_ascii_whitespace() && next_byte != b'>' && next_byte != b'/' {
            cursor = after_name;
            continue;
        }
        let open_end_rel = find_tag_close(&html[after_name..])?;
        let attrs_raw = &html[after_name..after_name + open_end_rel];
        let body_start = after_name + open_end_rel + 1;

        let close_rel = lower[body_start..].find("</script")?;
        let close_start = body_start + close_rel;
        let after_close_name = close_start + "</script".len();
        let close_end_rel = lower[after_close_name..].find('>')?;
        let next_cursor = after_close_name + close_end_rel + 1;

        let attrs = parse_html_attributes(attrs_raw);
        let id_ok = attrs
            .get("id")
            .map(|v| v == TELEMETRY_SCRIPT_ID)
            .unwrap_or(false);
        let type_ok = attrs
            .get("type")
            .map(|v| {
                let media_type = v.split(';').next().unwrap_or("").trim();
                media_type.eq_ignore_ascii_case("application/json")
            })
            .unwrap_or(false);

        if id_ok && type_ok {
            return Some(&html[body_start..close_start]);
        }
        cursor = next_cursor;
    }
    None
}

fn find_tag_close(slice: &str) -> Option<usize> {
    let bytes = slice.as_bytes();
    let mut i = 0usize;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return Some(i),
            None => {}
        }
        i += 1;
    }
    None
}

fn parse_html_attributes(raw: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b'/' {
            break;
        }
        let name_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' && bytes[i] != b'/' {
            i += 1;
        }
        let name = raw[name_start..i].to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            let val = if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let q = bytes[i];
                i += 1;
                let vstart = i;
                while i < bytes.len() && bytes[i] != q {
                    i += 1;
                }
                let s = &raw[vstart..i];
                if i < bytes.len() {
                    i += 1;
                }
                s.to_string()
            } else {
                let vstart = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                raw[vstart..i].to_string()
            };
            if !name.is_empty() {
                map.insert(name, val);
            }
        } else if !name.is_empty() {
            map.insert(name, String::new());
        }
    }
    map
}

/// Fail-closed gate policy evaluated against a [`WebizenAuditTelemetry`] snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TelemetryGatePolicy {
    pub require_backend_match: bool,
    pub require_hardware_gpu: bool,
    pub require_cross_origin_isolated: bool,
    pub min_fps_avg: Option<f64>,
    pub forbid_cpu_skinning_fallback: bool,
    pub max_initial_pull_ratio: Option<f64>,
}

impl TelemetryGatePolicy {
    /// Strict hardware-accelerated production audit gate policy.
    pub fn strict_hardware() -> Self {
        Self {
            require_backend_match: true,
            require_hardware_gpu: true,
            require_cross_origin_isolated: true,
            min_fps_avg: Some(30.0),
            forbid_cpu_skinning_fallback: true,
            max_initial_pull_ratio: Some(0.25),
        }
    }

    /// Evaluate the policy against `t`. Returns an empty `Vec` on pass or one
    /// concrete diagnostic message per violated rule.
    pub fn evaluate(&self, t: &WebizenAuditTelemetry) -> Vec<String> {
        let mut violations = Vec::new();
        if t.schema != TELEMETRY_CONTRACT_SCHEMA {
            violations.push(format!(
                "schema mismatch: got '{}' (expected '{}')",
                t.schema, TELEMETRY_CONTRACT_SCHEMA
            ));
        }
        if self.require_backend_match
            && !t
                .gpu
                .requested_backend
                .eq_ignore_ascii_case(&t.gpu.selected_backend)
        {
            violations.push(format!(
                "GPU backend mismatch: requested '{}' but selected '{}'",
                t.gpu.requested_backend, t.gpu.selected_backend
            ));
        }
        if self.require_hardware_gpu
            && (t.gpu.is_software_fallback || is_software_adapter(&t.gpu.adapter_name))
        {
            violations.push(format!(
                "software GPU fallback detected: adapter='{}' vendor='{}' is_software_fallback={}",
                t.gpu.adapter_name, t.gpu.vendor, t.gpu.is_software_fallback
            ));
        }
        if self.require_cross_origin_isolated && !t.gpu.cross_origin_isolated {
            violations.push("crossOriginIsolated is false (COOP/COEP headers missing)".to_string());
        }
        if let Some(min_fps) = self.min_fps_avg {
            if !t.frames.fps_avg.is_finite() || t.frames.fps_avg < min_fps {
                violations.push(format!(
                    "average FPS {:.2} is below required minimum {:.2}",
                    t.frames.fps_avg, min_fps
                ));
            }
        }
        if self.forbid_cpu_skinning_fallback && t.scene.cpu_skinning_fallback {
            violations.push(format!(
                "CPU skinning fallback active (cpu_uploaded_vertices={})",
                t.scene.cpu_uploaded_vertices
            ));
        }
        if let Some(max_ratio) = self.max_initial_pull_ratio {
            if !t.scene.initial_pull_ratio.is_finite() || t.scene.initial_pull_ratio > max_ratio {
                violations.push(format!(
                    "initial_pull_ratio {:.4} exceeds maximum {:.4}",
                    t.scene.initial_pull_ratio, max_ratio
                ));
            }
        }
        violations
    }
}

impl Default for TelemetryGatePolicy {
    fn default() -> Self {
        Self::strict_hardware()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_telemetry() -> WebizenAuditTelemetry {
        let deltas: Vec<f64> = (0..100).map(|_| 16.0).collect();
        WebizenAuditTelemetry {
            schema: TELEMETRY_CONTRACT_SCHEMA.to_string(),
            gpu: GpuNegotiationInfo {
                requested_backend: "vulkan".to_string(),
                selected_backend: "vulkan".to_string(),
                adapter_name: "NVIDIA RTX 4090".to_string(),
                vendor: "nvidia".to_string(),
                is_software_fallback: false,
                cross_origin_isolated: true,
            },
            frames: FrameTimingHistogram::from_frame_deltas_ms(&deltas),
            scene: RenderSceneCounters {
                meshes_uploaded: 42,
                placements_submitted: 128,
                physics_substeps: 4,
                cpu_skinning_fallback: false,
                cpu_uploaded_vertices: 0,
                lru_evictions: 1,
                initial_pull_ratio: 0.12,
                merkle_verified_chunks: 16,
                quarantined_peers: 0,
            },
            camera_position: Some([1.0, 2.0, 3.0]),
            extra: BTreeMap::new(),
        }
    }

    #[test]
    fn histogram_handles_empty_and_percentiles() {
        let empty = FrameTimingHistogram::from_frame_deltas_ms(&[]);
        assert_eq!(empty.sample_count, 0);
        assert_eq!(empty.fps_avg, 0.0);

        let deltas: Vec<f64> = (1..=100).map(|i| i as f64).collect();
        let h = FrameTimingHistogram::from_frame_deltas_ms(&deltas);
        assert_eq!(h.sample_count, 100);
        assert!((h.avg_ms - 50.5).abs() < 1e-9);
        assert_eq!(h.p95_ms, 95.0);
        assert_eq!(h.p99_ms, 99.0);
        assert_eq!(h.max_ms, 100.0);
        assert!((h.fps_min - 10.0).abs() < 1e-9);
    }

    #[test]
    fn parse_from_dom_html_handles_reordered_attributes_and_quotes() {
        let telemetry = sample_telemetry();
        let payload = serde_json::to_string(&telemetry).unwrap();
        let html = format!(
            "<!doctype html><html><head>\
             <script id='{TELEMETRY_SCRIPT_ID}' type=\"application/json; charset=utf-8\">{payload}</script>\
             </head><body></body></html>"
        );
        let parsed = parse_from_dom_html(&html).unwrap();
        assert_eq!(parsed, telemetry);
    }

    #[test]
    fn parse_from_dom_html_opt_returns_none_when_absent() {
        let html = "<html><body><script type=\"application/json\" id=\"other\">{}</script></body></html>";
        assert!(parse_from_dom_html_opt(html).unwrap().is_none());
        assert!(parse_from_dom_html(html).is_err());
    }

    #[test]
    fn parse_rejects_wrong_schema() {
        let mut telemetry = sample_telemetry();
        telemetry.schema = "wrong.schema/v0".to_string();
        let payload = serde_json::to_string(&telemetry).unwrap();
        let html = format!(
            "<script type=\"application/json\" id=\"{TELEMETRY_SCRIPT_ID}\">{payload}</script>"
        );
        let err = parse_from_dom_html(&html).unwrap_err().to_string();
        assert!(err.contains("unsupported telemetry schema"));
    }

    #[test]
    fn strict_policy_passes_good_snapshot_and_reports_all_violations() {
        let policy = TelemetryGatePolicy::strict_hardware();
        let good = sample_telemetry();
        assert!(policy.evaluate(&good).is_empty());

        let mut bad = good;
        bad.gpu.selected_backend = "gl".to_string();
        bad.gpu.adapter_name = "SwiftShader".to_string();
        bad.gpu.is_software_fallback = true;
        bad.gpu.cross_origin_isolated = false;
        bad.frames = FrameTimingHistogram::from_frame_deltas_ms(&[100.0]);
        bad.scene.cpu_skinning_fallback = true;
        bad.scene.initial_pull_ratio = 0.8;

        let violations = policy.evaluate(&bad);
        assert_eq!(violations.len(), 6, "unexpected violations: {violations:?}");
    }
}
