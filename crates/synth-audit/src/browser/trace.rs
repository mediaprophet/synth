// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Trace recording, Core Web Vitals capture, and HAR 1.2 export for `synth-audit`.

use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use url::Url;

use crate::browser::telemetry::{FailedRequest, NetworkResponse, TelemetrySnapshot};

/// Captured Core Web Vitals metrics.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CoreWebVitals {
    pub lcp_ms: Option<f64>,
    pub cls: Option<f64>,
    pub inp_ms: Option<f64>,
}

/// Timestamped step, navigation, assertion, or diagnostic trace event.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceEntry {
    pub ts_ms: f64,
    pub kind: String,
    pub name: String,
    pub detail: Value,
}

/// Serialized trace bundle combining timeline entries, Core Web Vitals, and HAR 1.2 network log.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceBundle {
    pub schema: String,
    pub title: String,
    pub started_at: String,
    pub duration_ms: f64,
    pub web_vitals: CoreWebVitals,
    pub entries: Vec<TraceEntry>,
    pub har: Value,
}

/// Records timeline entries and Core Web Vitals and finalizes a `TraceBundle`.
#[derive(Debug, Clone)]
pub struct TraceRecorder {
    title: String,
    started_at: String,
    start_instant: Instant,
    web_vitals: CoreWebVitals,
    entries: Vec<TraceEntry>,
}

fn now_rfc3339() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".into())
}

impl TraceRecorder {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            started_at: now_rfc3339(),
            start_instant: Instant::now(),
            web_vitals: CoreWebVitals::default(),
            entries: Vec::new(),
        }
    }

    pub fn record(&mut self, kind: impl Into<String>, name: impl Into<String>, detail: Value) {
        let ts_ms = self.start_instant.elapsed().as_secs_f64() * 1000.0;
        self.entries.push(TraceEntry {
            ts_ms,
            kind: kind.into(),
            name: name.into(),
            detail,
        });
    }

    pub fn set_web_vitals(&mut self, vitals: CoreWebVitals) {
        self.web_vitals = vitals;
    }

    pub fn finalize(&self, telemetry: &TelemetrySnapshot) -> TraceBundle {
        let duration_ms = self.start_instant.elapsed().as_secs_f64() * 1000.0;
        TraceBundle {
            schema: "synth.trace-bundle/v1".into(),
            title: self.title.clone(),
            started_at: self.started_at.clone(),
            duration_ms,
            web_vitals: self.web_vitals.clone(),
            entries: self.entries.clone(),
            har: export_har_1_2(telemetry, &self.title),
        }
    }

    pub fn write_bundle(path: &Path, bundle: &TraceBundle) -> Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).with_context(|| {
                    format!("failed to create trace output dir {}", parent.display())
                })?;
            }
        }
        let encoded = serde_json::to_vec_pretty(bundle)
            .context("failed to serialize TraceBundle to JSON")?;
        std::fs::write(path, encoded)
            .with_context(|| format!("failed to write trace bundle {}", path.display()))?;
        Ok(())
    }
}

fn parse_query_string(raw_url: &str) -> Vec<Value> {
    let Ok(parsed) = Url::parse(raw_url) else {
        return Vec::new();
    };
    parsed
        .query_pairs()
        .map(|(k, v)| json!({ "name": k, "value": v }))
        .collect()
}

/// Export network telemetry as a valid HAR 1.2 JSON document.
pub fn export_har_1_2(telemetry: &TelemetrySnapshot, title: &str) -> Value {
    let started = now_rfc3339();
    let page_id = "page_1";

    let mut responses_by_id: HashMap<&str, &NetworkResponse> = HashMap::new();
    for resp in &telemetry.responses {
        if !resp.request_id.is_empty() {
            responses_by_id.entry(resp.request_id.as_str()).or_insert(resp);
        }
    }

    let mut failed_by_id: HashMap<&str, &FailedRequest> = HashMap::new();
    for fail in &telemetry.failed_requests {
        if !fail.request_id.is_empty() {
            failed_by_id.entry(fail.request_id.as_str()).or_insert(fail);
        }
    }

    let mut entries: Vec<Value> = Vec::with_capacity(telemetry.requests.len());
    for req in &telemetry.requests {
        let resp = if req.request_id.is_empty() {
            None
        } else {
            responses_by_id.get(req.request_id.as_str()).copied()
        };
        let fail = if req.request_id.is_empty() {
            None
        } else {
            failed_by_id.get(req.request_id.as_str()).copied()
        };

        let (status, status_text, mime_type, headers_json, content_size, redirect_url) =
            if let Some(r) = resp {
                let mut hdr_keys: Vec<(&String, &String)> = r.headers.iter().collect();
                hdr_keys.sort_by(|a, b| a.0.cmp(b.0));
                let hdrs: Vec<Value> = hdr_keys
                    .into_iter()
                    .map(|(k, v)| json!({ "name": k, "value": v }))
                    .collect();
                let size = r
                    .headers
                    .get("content-length")
                    .and_then(|s| s.parse::<i64>().ok())
                    .unwrap_or(-1);
                let loc = r.headers.get("location").cloned().unwrap_or_default();
                (r.status, r.status_text.clone(), r.mime_type.clone(), hdrs, size, loc)
            } else if let Some(f) = fail {
                (0u16, f.error_text.clone(), String::new(), Vec::new(), 0i64, String::new())
            } else {
                (0u16, String::new(), String::new(), Vec::new(), -1i64, String::new())
            };

        let mut entry = json!({
            "pageref": page_id,
            "startedDateTime": started,
            "time": 0,
            "request": {
                "method": req.method,
                "url": req.url,
                "httpVersion": "HTTP/1.1",
                "cookies": [],
                "headers": [],
                "queryString": parse_query_string(&req.url),
                "headersSize": -1,
                "bodySize": -1
            },
            "response": {
                "status": status,
                "statusText": status_text,
                "httpVersion": "HTTP/1.1",
                "cookies": [],
                "headers": headers_json,
                "content": {
                    "size": content_size,
                    "mimeType": mime_type
                },
                "redirectURL": redirect_url,
                "headersSize": -1,
                "bodySize": -1
            },
            "cache": {},
            "timings": {
                "send": -1,
                "wait": -1,
                "receive": -1
            },
            "_resourceType": req.resource_type
        });

        if let Some(f) = fail {
            if let Some(obj) = entry.as_object_mut() {
                obj.insert("comment".into(), Value::String(f.error_text.clone()));
                obj.insert("_errorText".into(), Value::String(f.error_text.clone()));
            }
        }
        entries.push(entry);
    }

    json!({
        "log": {
            "version": "1.2",
            "creator": {
                "name": "synth-audit",
                "version": env!("CARGO_PKG_VERSION")
            },
            "pages": [
                {
                    "startedDateTime": started,
                    "id": page_id,
                    "title": title,
                    "pageTimings": {
                        "onContentLoad": -1,
                        "onLoad": -1
                    }
                }
            ],
            "entries": entries
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::telemetry::{NetworkRequest, NetworkSummary};
    use std::path::PathBuf;

    fn sample_telemetry() -> TelemetrySnapshot {
        let mut ok_headers = HashMap::new();
        ok_headers.insert("content-type".into(), "text/html".into());
        ok_headers.insert("content-length".into(), "1234".into());

        TelemetrySnapshot {
            console_messages: vec![],
            page_errors: vec![],
            requests: vec![
                NetworkRequest {
                    request_id: "req-1".into(),
                    method: "GET".into(),
                    url: "http://127.0.0.1:8080/index.html?mode=audit&v=2".into(),
                    resource_type: "Document".into(),
                    redirect_url: None,
                },
                NetworkRequest {
                    request_id: "req-2".into(),
                    method: "GET".into(),
                    url: "http://127.0.0.1:8080/missing.wasm".into(),
                    resource_type: "Fetch".into(),
                    redirect_url: None,
                },
            ],
            responses: vec![NetworkResponse {
                request_id: "req-1".into(),
                url: "http://127.0.0.1:8080/index.html?mode=audit&v=2".into(),
                status: 200,
                status_text: "OK".into(),
                mime_type: "text/html".into(),
                headers: ok_headers,
                resource_type: "Document".into(),
                encoded_data_length: 1234,
            }],
            failed_requests: vec![FailedRequest {
                request_id: "req-2".into(),
                url: "http://127.0.0.1:8080/missing.wasm".into(),
                error_text: "net::ERR_CONNECTION_REFUSED".into(),
            }],
            network_summary: NetworkSummary {
                total_requests: 2,
                total_responses: 1,
                status_200: 1,
                status_206: 0,
                http_error_count: 0,
                failed_request_count: 1,
            },
        }
    }

    #[test]
    fn export_har_1_2_maps_requests_responses_and_failures() {
        let tel = sample_telemetry();
        let har = export_har_1_2(&tel, "scene-audit");
        assert_eq!(har["log"]["version"], "1.2");
        assert_eq!(har["log"]["creator"]["name"], "synth-audit");
        assert_eq!(har["log"]["pages"][0]["title"], "scene-audit");
        let entries = har["log"]["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 2);

        assert_eq!(entries[0]["request"]["method"], "GET");
        assert_eq!(entries[0]["request"]["queryString"].as_array().unwrap().len(), 2);
        assert_eq!(entries[0]["response"]["status"], 200);
        assert_eq!(entries[0]["response"]["content"]["size"], 1234);
        assert_eq!(entries[0]["response"]["content"]["mimeType"], "text/html");
        assert_eq!(entries[0]["_resourceType"], "Document");

        assert_eq!(entries[1]["response"]["status"], 0);
        assert_eq!(entries[1]["_errorText"], "net::ERR_CONNECTION_REFUSED");
        assert_eq!(entries[1]["comment"], "net::ERR_CONNECTION_REFUSED");
    }

    #[test]
    fn trace_recorder_finalizes_and_writes_bundle() {
        let mut rec = TraceRecorder::new("smoke-suite");
        rec.record("nav", "goto", json!({ "url": "http://127.0.0.1:8080/" }));
        rec.record("assert", "title", json!({ "passed": true }));
        rec.set_web_vitals(CoreWebVitals {
            lcp_ms: Some(412.5),
            cls: Some(0.01),
            inp_ms: Some(38.0),
        });

        let bundle = rec.finalize(&sample_telemetry());
        assert_eq!(bundle.schema, "synth.trace-bundle/v1");
        assert_eq!(bundle.title, "smoke-suite");
        assert_eq!(bundle.entries.len(), 2);
        assert!(bundle.entries[1].ts_ms >= bundle.entries[0].ts_ms);
        assert_eq!(bundle.web_vitals.lcp_ms, Some(412.5));
        assert_eq!(bundle.web_vitals.cls, Some(0.01));
        assert_eq!(bundle.web_vitals.inp_ms, Some(38.0));
        assert_eq!(bundle.har["log"]["version"], "1.2");

        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let out_path: PathBuf = std::env::temp_dir()
            .join(format!("synth_audit_trace_{}_{nanos}", std::process::id()))
            .join("trace.json");
        TraceRecorder::write_bundle(&out_path, &bundle).unwrap();
        let raw = std::fs::read_to_string(&out_path).unwrap();
        let roundtrip: TraceBundle = serde_json::from_str(&raw).unwrap();
        assert_eq!(roundtrip.title, "smoke-suite");
        assert_eq!(roundtrip.entries.len(), 2);

        if let Some(dir) = out_path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}
