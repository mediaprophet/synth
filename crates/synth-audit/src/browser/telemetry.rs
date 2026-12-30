// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Thread-safe CDP event, network, console, error, and download telemetry.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::browser::cdp::CdpEvent;

/// Default maximum number of entries retained per telemetry ring/vector.
pub const DEFAULT_MAX_TELEMETRY_ENTRIES: usize = 10_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsoleMessage {
    pub kind: String,
    pub text: String,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageError {
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkRequest {
    pub request_id: String,
    pub method: String,
    pub url: String,
    pub resource_type: String,
    #[serde(default)]
    pub redirect_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkResponse {
    pub request_id: String,
    pub url: String,
    pub status: u16,
    pub status_text: String,
    pub mime_type: String,
    pub headers: HashMap<String, String>,
    pub resource_type: String,
    #[serde(default)]
    pub encoded_data_length: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailedRequest {
    pub request_id: String,
    pub url: String,
    pub error_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadRecord {
    pub guid: String,
    pub url: String,
    pub suggested_filename: String,
    pub state: String,
    pub path: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct DownloadedFile {
    pub guid: String,
    pub url: String,
    pub suggested_filename: String,
    pub path: PathBuf,
}

impl DownloadedFile {
    pub fn save_as(&self, dest: &Path) -> Result<()> {
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(&self.path, dest).with_context(|| {
            format!(
                "failed to copy download {} -> {}",
                self.path.display(),
                dest.display()
            )
        })?;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkSummary {
    pub total_requests: usize,
    pub total_responses: usize,
    pub status_200: usize,
    pub status_206: usize,
    pub http_error_count: usize,
    pub failed_request_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetrySnapshot {
    pub console_messages: Vec<ConsoleMessage>,
    pub page_errors: Vec<PageError>,
    pub requests: Vec<NetworkRequest>,
    pub responses: Vec<NetworkResponse>,
    pub failed_requests: Vec<FailedRequest>,
    pub network_summary: NetworkSummary,
}

struct InnerTelemetry {
    max_entries: usize,
    console_messages: Vec<ConsoleMessage>,
    page_errors: Vec<PageError>,
    requests: Vec<NetworkRequest>,
    request_urls: HashMap<String, String>,
    responses: Vec<NetworkResponse>,
    failed_requests: Vec<FailedRequest>,
}

impl Default for InnerTelemetry {
    fn default() -> Self {
        Self {
            max_entries: DEFAULT_MAX_TELEMETRY_ENTRIES,
            console_messages: Vec::new(),
            page_errors: Vec::new(),
            requests: Vec::new(),
            request_urls: HashMap::new(),
            responses: Vec::new(),
            failed_requests: Vec::new(),
        }
    }
}

fn push_bounded<T>(vec: &mut Vec<T>, item: T, max_entries: usize) {
    if max_entries == 0 {
        return;
    }
    if vec.len() >= max_entries {
        let drop_count = vec.len() + 1 - max_entries;
        vec.drain(0..drop_count);
    }
    vec.push(item);
}

fn trim_to_cap<T>(vec: &mut Vec<T>, max_entries: usize) {
    if vec.len() > max_entries {
        let drop_count = vec.len() - max_entries;
        vec.drain(0..drop_count);
    }
}

fn json_encoded_length(v: Option<&Value>) -> u64 {
    let Some(val) = v else {
        return 0;
    };
    val.as_u64()
        .or_else(|| val.as_f64().map(|f| if f.is_finite() && f > 0.0 { f as u64 } else { 0 }))
        .unwrap_or(0)
}

#[derive(Clone, Default)]
pub struct PageTelemetry {
    inner: Arc<Mutex<InnerTelemetry>>,
}

/// Returns true if `raw_url` points outside `base_origin` (ignoring `data:`, `blob:`, `about:`).
/// Fails closed (`true`) when `raw_url` cannot be parsed as a valid URL.
pub fn is_external_url(raw_url: &str, base_origin: &str) -> bool {
    let Ok(u) = Url::parse(raw_url) else {
        return true;
    };
    if matches!(u.scheme(), "data" | "blob" | "about") {
        return false;
    }
    let Ok(base) = Url::parse(base_origin) else {
        return true;
    };
    u.origin() != base.origin()
}

fn format_remote_arg(arg: &Value) -> String {
    if let Some(s) = arg.get("value").and_then(Value::as_str) {
        return s.to_string();
    }
    if let Some(v) = arg.get("value") {
        return v.to_string();
    }
    if let Some(desc) = arg.get("description").and_then(Value::as_str) {
        return desc.to_string();
    }
    if let Some(t) = arg.get("type").and_then(Value::as_str) {
        return t.to_string();
    }
    arg.to_string()
}

impl PageTelemetry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a telemetry collector retaining at most `max_entries` per event vector.
    pub fn with_max_entries(max_entries: usize) -> Self {
        Self {
            inner: Arc::new(Mutex::new(InnerTelemetry {
                max_entries,
                ..InnerTelemetry::default()
            })),
        }
    }

    /// Return the configured maximum entry cap per telemetry vector.
    pub fn max_entries(&self) -> usize {
        self.inner
            .lock()
            .map(|g| g.max_entries)
            .unwrap_or(DEFAULT_MAX_TELEMETRY_ENTRIES)
    }

    /// Update the maximum entry cap per telemetry vector, immediately dropping oldest entries if needed.
    pub fn set_max_entries(&self, max_entries: usize) {
        if let Ok(mut g) = self.inner.lock() {
            g.max_entries = max_entries;
            trim_to_cap(&mut g.console_messages, max_entries);
            trim_to_cap(&mut g.page_errors, max_entries);
            trim_to_cap(&mut g.requests, max_entries);
            trim_to_cap(&mut g.responses, max_entries);
            trim_to_cap(&mut g.failed_requests, max_entries);
            if max_entries == 0 {
                g.request_urls.clear();
            } else if g.request_urls.len() > max_entries {
                let active: HashSet<String> = g.requests.iter().map(|r| r.request_id.clone()).collect();
                g.request_urls.retain(|k, _| active.contains(k));
            }
        }
    }

    pub fn record_event(&self, event: &CdpEvent) {
        let Ok(mut g) = self.inner.lock() else {
            return;
        };
        let cap = g.max_entries;
        match event.method.as_str() {
            "Runtime.consoleAPICalled" => {
                let kind = event
                    .params
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("log")
                    .to_string();
                let args = event
                    .params
                    .get("args")
                    .and_then(Value::as_array)
                    .map(|arr| arr.iter().map(format_remote_arg).collect::<Vec<_>>().join(" "))
                    .unwrap_or_default();
                let url = event
                    .params
                    .get("stackTrace")
                    .and_then(|st| st.get("callFrames"))
                    .and_then(Value::as_array)
                    .and_then(|frames| frames.first())
                    .and_then(|f| f.get("url"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                push_bounded(
                    &mut g.console_messages,
                    ConsoleMessage {
                        kind,
                        text: args,
                        url,
                    },
                    cap,
                );
            }
            "Log.entryAdded" => {
                if let Some(entry) = event.params.get("entry") {
                    let level = entry
                        .get("level")
                        .and_then(Value::as_str)
                        .unwrap_or("info")
                        .to_string();
                    let text = entry
                        .get("text")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let url = entry
                        .get("url")
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string);
                    push_bounded(
                        &mut g.console_messages,
                        ConsoleMessage {
                            kind: level,
                            text,
                            url,
                        },
                        cap,
                    );
                }
            }
            "Runtime.exceptionThrown" => {
                let details = event.params.get("exceptionDetails");
                let msg = details
                    .and_then(|d| {
                        d.get("exception")
                            .and_then(|e| e.get("description"))
                            .and_then(Value::as_str)
                            .or_else(|| d.get("text").and_then(Value::as_str))
                    })
                    .unwrap_or("uncaught exception")
                    .to_string();
                push_bounded(&mut g.page_errors, PageError { message: msg }, cap);
            }
            "Network.requestWillBeSent" => {
                let req_id = event
                    .params
                    .get("requestId")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let req = event.params.get("request");
                let method = req
                    .and_then(|r| r.get("method"))
                    .and_then(Value::as_str)
                    .unwrap_or("GET")
                    .to_string();
                let url = req
                    .and_then(|r| r.get("url"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let resource_type = event
                    .params
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let redirect_url = event
                    .params
                    .get("redirectResponse")
                    .and_then(|rr| rr.get("url"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                if cap > 0 && !req_id.is_empty() {
                    g.request_urls.insert(req_id.clone(), url.clone());
                }
                push_bounded(
                    &mut g.requests,
                    NetworkRequest {
                        request_id: req_id,
                        method,
                        url,
                        resource_type,
                        redirect_url,
                    },
                    cap,
                );
                if g.request_urls.len() > cap.saturating_mul(2).max(1) {
                    let active: HashSet<String> =
                        g.requests.iter().map(|r| r.request_id.clone()).collect();
                    g.request_urls.retain(|k, _| active.contains(k));
                }
            }
            "Network.responseReceived" => {
                let req_id = event
                    .params
                    .get("requestId")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let resource_type = event
                    .params
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                if let Some(resp) = event.params.get("response") {
                    let url = resp
                        .get("url")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let status = resp.get("status").and_then(Value::as_u64).unwrap_or(0) as u16;
                    let status_text = resp
                        .get("statusText")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let mime_type = resp
                        .get("mimeType")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let encoded_data_length = json_encoded_length(resp.get("encodedDataLength"));
                    let mut headers = HashMap::new();
                    if let Some(obj) = resp.get("headers").and_then(Value::as_object) {
                        for (k, v) in obj {
                            headers.insert(
                                k.to_ascii_lowercase(),
                                v.as_str().unwrap_or(&v.to_string()).to_string(),
                            );
                        }
                    }
                    push_bounded(
                        &mut g.responses,
                        NetworkResponse {
                            request_id: req_id,
                            url,
                            status,
                            status_text,
                            mime_type,
                            headers,
                            resource_type,
                            encoded_data_length,
                        },
                        cap,
                    );
                }
            }
            "Network.loadingFinished" => {
                let req_id = event
                    .params
                    .get("requestId")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if !req_id.is_empty() {
                    let encoded = json_encoded_length(event.params.get("encodedDataLength"));
                    if let Some(resp) = g.responses.iter_mut().rev().find(|r| r.request_id == req_id) {
                        if encoded > 0 || resp.encoded_data_length == 0 {
                            resp.encoded_data_length = encoded;
                        }
                    }
                }
            }
            "Network.loadingFailed" => {
                let req_id = event
                    .params
                    .get("requestId")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let error_text = event
                    .params
                    .get("errorText")
                    .and_then(Value::as_str)
                    .unwrap_or("loadingFailed")
                    .to_string();
                let url = g.request_urls.get(&req_id).cloned().unwrap_or_default();
                push_bounded(
                    &mut g.failed_requests,
                    FailedRequest {
                        request_id: req_id,
                        url,
                        error_text,
                    },
                    cap,
                );
            }
            _ => {}
        }
    }

    pub fn console_messages(&self) -> Vec<ConsoleMessage> {
        self.inner
            .lock()
            .map(|g| g.console_messages.clone())
            .unwrap_or_default()
    }

    pub fn console_errors(&self) -> Vec<ConsoleMessage> {
        self.console_messages()
            .into_iter()
            .filter(|m| m.kind == "error" || m.kind == "assert")
            .collect()
    }

    pub fn console_warnings(&self) -> Vec<ConsoleMessage> {
        self.console_messages()
            .into_iter()
            .filter(|m| m.kind == "warning")
            .collect()
    }

    pub fn page_errors(&self) -> Vec<PageError> {
        self.inner
            .lock()
            .map(|g| g.page_errors.clone())
            .unwrap_or_default()
    }

    pub fn requests(&self) -> Vec<NetworkRequest> {
        self.inner
            .lock()
            .map(|g| g.requests.clone())
            .unwrap_or_default()
    }

    pub fn responses(&self) -> Vec<NetworkResponse> {
        self.inner
            .lock()
            .map(|g| g.responses.clone())
            .unwrap_or_default()
    }

    pub fn http_errors(&self, min_status: u16) -> Vec<NetworkResponse> {
        self.responses()
            .into_iter()
            .filter(|r| r.status >= min_status)
            .collect()
    }

    pub fn failed_requests(&self) -> Vec<FailedRequest> {
        self.inner
            .lock()
            .map(|g| g.failed_requests.clone())
            .unwrap_or_default()
    }

    pub fn external_requests(&self, base_origin: &str) -> Vec<NetworkRequest> {
        self.requests()
            .into_iter()
            .filter(|r| is_external_url(&r.url, base_origin))
            .collect()
    }

    pub fn script_urls(&self) -> Vec<String> {
        self.requests()
            .into_iter()
            .filter(|r| r.resource_type.eq_ignore_ascii_case("script"))
            .map(|r| r.url)
            .collect()
    }

    pub fn responses_with_status(&self, status: u16) -> Vec<NetworkResponse> {
        self.responses()
            .into_iter()
            .filter(|r| r.status == status)
            .collect()
    }

    pub fn response_count(&self) -> usize {
        self.inner.lock().map(|g| g.responses.len()).unwrap_or(0)
    }

    pub fn clear(&self) {
        if let Ok(mut g) = self.inner.lock() {
            let cap = g.max_entries;
            *g = InnerTelemetry {
                max_entries: cap,
                ..InnerTelemetry::default()
            };
        }
    }

    pub fn snapshot(&self) -> TelemetrySnapshot {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let status_200 = g.responses.iter().filter(|r| r.status == 200).count();
        let status_206 = g.responses.iter().filter(|r| r.status == 206).count();
        let http_error_count = g.responses.iter().filter(|r| r.status >= 400).count();
        TelemetrySnapshot {
            console_messages: g.console_messages.clone(),
            page_errors: g.page_errors.clone(),
            requests: g.requests.clone(),
            responses: g.responses.clone(),
            failed_requests: g.failed_requests.clone(),
            network_summary: NetworkSummary {
                total_requests: g.requests.len(),
                total_responses: g.responses.len(),
                status_200,
                status_206,
                http_error_count,
                failed_request_count: g.failed_requests.len(),
            },
        }
    }
}

#[derive(Clone, Default)]
pub struct DownloadTracker {
    records: Arc<Mutex<Vec<DownloadRecord>>>,
}

impl DownloadTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn count(&self) -> usize {
        self.records.lock().map(|v| v.len()).unwrap_or(0)
    }

    /// Snapshot all currently tracked download GUIDs.
    pub fn snapshot_guids(&self) -> HashSet<String> {
        self.records
            .lock()
            .map(|list| list.iter().map(|d| d.guid.clone()).collect())
            .unwrap_or_default()
    }

    pub fn record_event(&self, event: &CdpEvent, download_dir: &Path) {
        let Ok(mut list) = self.records.lock() else {
            return;
        };
        match event.method.as_str() {
            "Browser.downloadWillBegin" | "Page.downloadWillBegin" => {
                let guid = event
                    .params
                    .get("guid")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let url = event
                    .params
                    .get("url")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let suggested = event
                    .params
                    .get("suggestedFilename")
                    .and_then(Value::as_str)
                    .unwrap_or("download.bin")
                    .to_string();
                if let Some(existing) = list.iter_mut().find(|d| d.guid == guid) {
                    existing.url = url;
                    existing.suggested_filename = suggested;
                } else {
                    list.push(DownloadRecord {
                        guid,
                        url,
                        suggested_filename: suggested,
                        state: "inProgress".to_string(),
                        path: None,
                    });
                }
            }
            "Browser.downloadProgress" | "Page.downloadProgress" => {
                let guid = event
                    .params
                    .get("guid")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let state = event
                    .params
                    .get("state")
                    .and_then(Value::as_str)
                    .unwrap_or("inProgress");
                if let Some(rec) = list.iter_mut().find(|d| d.guid == guid) {
                    rec.state = state.to_string();
                    if state == "completed" {
                        if let Some(fp) = event.params.get("filePath").and_then(Value::as_str) {
                            rec.path = Some(PathBuf::from(fp));
                        } else {
                            let candidate = download_dir.join(&rec.suggested_filename);
                            if candidate.exists() {
                                rec.path = Some(candidate);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn resolve_completed_file(rec: &DownloadRecord, download_dir: &Path) -> Option<DownloadedFile> {
        let path = rec
            .path
            .clone()
            .unwrap_or_else(|| download_dir.join(&rec.suggested_filename));
        if path.exists() {
            return Some(DownloadedFile {
                guid: rec.guid.clone(),
                url: rec.url.clone(),
                suggested_filename: rec.suggested_filename.clone(),
                path,
            });
        }
        // Fallback: check GUID file name created by some Chromium versions.
        let guid_path = download_dir.join(&rec.guid);
        if guid_path.exists() {
            return Some(DownloadedFile {
                guid: rec.guid.clone(),
                url: rec.url.clone(),
                suggested_filename: rec.suggested_filename.clone(),
                path: guid_path,
            });
        }
        None
    }

    /// Wait for a download whose `guid` is not present in `pre_existing` to complete.
    pub fn wait_for_completion_after_guids(
        &self,
        pre_existing: &HashSet<String>,
        download_dir: &Path,
        timeout: Duration,
    ) -> Result<DownloadedFile> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            let candidates: Vec<DownloadRecord> = self
                .records
                .lock()
                .map(|list| {
                    list.iter()
                        .filter(|d| !pre_existing.contains(&d.guid))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();

            let mut canceled_name: Option<String> = None;
            let mut has_active = false;
            for rec in &candidates {
                if rec.state == "completed" {
                    if let Some(file) = Self::resolve_completed_file(rec, download_dir) {
                        return Ok(file);
                    }
                    has_active = true;
                } else if rec.state == "canceled" {
                    canceled_name = Some(rec.suggested_filename.clone());
                } else {
                    has_active = true;
                }
            }
            if !has_active {
                if let Some(name) = canceled_name {
                    bail!("download '{name}' was canceled");
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        bail!("timed out waiting for download after {}ms", timeout.as_millis())
    }

    /// Wait for a new download to complete, correlating by `guid` rather than list index.
    pub fn wait_for_completion(
        &self,
        after_count: usize,
        download_dir: &Path,
        timeout: Duration,
    ) -> Result<DownloadedFile> {
        let pre_existing: HashSet<String> = self
            .records
            .lock()
            .map(|list| {
                list.iter()
                    .take(after_count)
                    .map(|d| d.guid.clone())
                    .collect()
            })
            .unwrap_or_default();
        self.wait_for_completion_after_guids(&pre_existing, download_dir, timeout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn external_url_detection_ignores_special_schemes() {
        assert!(!is_external_url("http://127.0.0.1:8080/a.js", "http://127.0.0.1:8080"));
        assert!(!is_external_url("data:image/png;base64,abc", "http://127.0.0.1:8080"));
        assert!(!is_external_url("blob:http://127.0.0.1:8080/123", "http://127.0.0.1:8080"));
        assert!(!is_external_url("about:blank", "http://127.0.0.1:8080"));
        assert!(is_external_url("https://raw.githubusercontent.com/a/b", "http://127.0.0.1:8080"));
        assert!(is_external_url("http://127.0.0.1:9999/other", "http://127.0.0.1:8080"));
    }

    #[test]
    fn telemetry_tracks_redirects_and_encoded_data_length() {
        let tel = PageTelemetry::new();
        tel.record_event(&CdpEvent {
            session_id: None,
            method: "Network.requestWillBeSent".into(),
            params: json!({
                "requestId": "req-1",
                "type": "Document",
                "request": { "method": "GET", "url": "http://127.0.0.1/new" },
                "redirectResponse": { "url": "http://127.0.0.1/old" }
            }),
        });
        tel.record_event(&CdpEvent {
            session_id: None,
            method: "Network.responseReceived".into(),
            params: json!({
                "requestId": "req-1",
                "type": "Document",
                "response": {
                    "url": "http://127.0.0.1/new",
                    "status": 200,
                    "statusText": "OK",
                    "mimeType": "text/html",
                    "headers": {},
                    "encodedDataLength": 128
                }
            }),
        });
        tel.record_event(&CdpEvent {
            session_id: None,
            method: "Network.loadingFinished".into(),
            params: json!({
                "requestId": "req-1",
                "encodedDataLength": 4096
            }),
        });

        let reqs = tel.requests();
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].redirect_url.as_deref(), Some("http://127.0.0.1/old"));
        let resps = tel.responses();
        assert_eq!(resps.len(), 1);
        assert_eq!(resps[0].encoded_data_length, 4096);
    }

    #[test]
    fn telemetry_bounds_vectors_and_preserves_cap_on_clear() {
        let tel = PageTelemetry::with_max_entries(3);
        for i in 0..7 {
            tel.record_event(&CdpEvent {
                session_id: None,
                method: "Runtime.consoleAPICalled".into(),
                params: json!({
                    "type": "log",
                    "args": [{ "value": format!("msg-{i}") }]
                }),
            });
            tel.record_event(&CdpEvent {
                session_id: None,
                method: "Network.requestWillBeSent".into(),
                params: json!({
                    "requestId": format!("r-{i}"),
                    "type": "Fetch",
                    "request": { "method": "GET", "url": format!("http://127.0.0.1/{i}") }
                }),
            });
        }
        let msgs = tel.console_messages();
        assert_eq!(msgs.len(), 3);
        assert_eq!(msgs[0].text, "msg-4");
        assert_eq!(msgs[2].text, "msg-6");
        assert_eq!(tel.requests().len(), 3);
        assert_eq!(tel.requests()[0].request_id, "r-4");

        tel.clear();
        assert_eq!(tel.max_entries(), 3);
        assert!(tel.console_messages().is_empty());

        tel.set_max_entries(2);
        assert_eq!(tel.max_entries(), 2);
    }

    #[test]
    fn network_structs_serde_default_for_new_fields() {
        let req: NetworkRequest = serde_json::from_str(
            r#"{"request_id":"1","method":"GET","url":"http://x","resource_type":"XHR"}"#,
        )
        .unwrap();
        assert_eq!(req.redirect_url, None);

        let resp: NetworkResponse = serde_json::from_str(
            r#"{"request_id":"1","url":"http://x","status":200,"status_text":"OK","mime_type":"text/plain","headers":{},"resource_type":"XHR"}"#,
        )
        .unwrap();
        assert_eq!(resp.encoded_data_length, 0);
    }

    #[test]
    fn download_tracker_correlates_by_guid_out_of_order() {
        let tmp_dir = std::env::temp_dir().join(format!("synth-audit-dl-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let file_path = tmp_dir.join("second.bin");
        std::fs::write(&file_path, b"payload").unwrap();

        let tracker = DownloadTracker::new();
        // Existing download before snapshot.
        tracker.record_event(
            &CdpEvent {
                session_id: None,
                method: "Browser.downloadWillBegin".into(),
                params: json!({ "guid": "g-old", "url": "http://x/old", "suggestedFilename": "old.bin" }),
            },
            &tmp_dir,
        );
        let before_guids = tracker.snapshot_guids();

        // Two new downloads; the second completes while the first is canceled.
        tracker.record_event(
            &CdpEvent {
                session_id: None,
                method: "Browser.downloadWillBegin".into(),
                params: json!({ "guid": "g-cancel", "url": "http://x/c", "suggestedFilename": "c.bin" }),
            },
            &tmp_dir,
        );
        tracker.record_event(
            &CdpEvent {
                session_id: None,
                method: "Browser.downloadProgress".into(),
                params: json!({ "guid": "g-cancel", "state": "canceled" }),
            },
            &tmp_dir,
        );
        tracker.record_event(
            &CdpEvent {
                session_id: None,
                method: "Browser.downloadWillBegin".into(),
                params: json!({ "guid": "g-ok", "url": "http://x/ok", "suggestedFilename": "second.bin" }),
            },
            &tmp_dir,
        );
        tracker.record_event(
            &CdpEvent {
                session_id: None,
                method: "Browser.downloadProgress".into(),
                params: json!({
                    "guid": "g-ok",
                    "state": "completed",
                    "filePath": file_path.to_string_lossy().to_string()
                }),
            },
            &tmp_dir,
        );

        let dl = tracker
            .wait_for_completion_after_guids(&before_guids, &tmp_dir, Duration::from_secs(1))
            .unwrap();
        assert_eq!(dl.guid, "g-ok");
        assert_eq!(dl.suggested_filename, "second.bin");

        let dl2 = tracker
            .wait_for_completion(1, &tmp_dir, Duration::from_secs(1))
            .unwrap();
        assert_eq!(dl2.guid, "g-ok");

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
