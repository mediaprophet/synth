// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Network request interception (`page.route` / `context.route`) backed by
//! CDP `Fetch.enable` and `Fetch.requestPaused`.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde_json::{json, Value};

use crate::browser::cdp::CdpConnection;
use crate::browser::http::{HttpClient, HttpResponse};

#[derive(Debug, Clone)]
pub struct RouteRequest {
    pub request_id: String,
    pub url: String,
    pub method: String,
    pub headers: BTreeMap<String, String>,
    pub post_data: Option<String>,
    pub resource_type: String,
}

pub enum RouteAction {
    Continue {
        url: Option<String>,
        method: Option<String>,
        headers: Option<BTreeMap<String, String>>,
        post_data: Option<Vec<u8>>,
    },
    Abort {
        reason: String,
    },
    Fulfill {
        status: u16,
        headers: BTreeMap<String, String>,
        body: Vec<u8>,
    },
    FetchAndTransform(Box<dyn FnOnce(HttpResponse) -> RouteAction + Send>),
}

impl RouteAction {
    pub fn continue_request() -> Self {
        Self::Continue {
            url: None,
            method: None,
            headers: None,
            post_data: None,
        }
    }

    pub fn abort(reason: impl Into<String>) -> Self {
        Self::Abort {
            reason: reason.into(),
        }
    }

    pub fn fulfill(
        status: u16,
        content_type: impl Into<String>,
        body: impl Into<Vec<u8>>,
    ) -> Self {
        let mut headers = BTreeMap::new();
        headers.insert("content-type".to_string(), content_type.into());
        Self::fulfill_with_headers(status, headers, body)
    }

    pub fn fulfill_with_headers(
        status: u16,
        headers: BTreeMap<String, String>,
        body: impl Into<Vec<u8>>,
    ) -> Self {
        Self::Fulfill {
            status,
            headers,
            body: body.into(),
        }
    }
}

pub type RouteHandler = Arc<dyn Fn(&RouteRequest) -> RouteAction + Send + Sync + 'static>;

#[derive(Debug, Clone)]
pub struct RouteMatcher {
    pattern: String,
}

impl RouteMatcher {
    pub fn new(pattern: impl Into<String>) -> Self {
        Self {
            pattern: pattern.into(),
        }
    }

    pub fn matches(&self, url: &str) -> bool {
        glob_match(&self.pattern, url)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GlobToken {
    AnyStar,
    SegmentStar,
    AnyChar,
    Literal(u8),
}

fn tokenize_glob(pattern: &[u8]) -> Vec<GlobToken> {
    let mut tokens = Vec::with_capacity(pattern.len());
    let mut i = 0;
    while i < pattern.len() {
        let tok = if i + 1 < pattern.len() && pattern[i] == b'*' && pattern[i + 1] == b'*' {
            i += 2;
            GlobToken::AnyStar
        } else if pattern[i] == b'*' {
            i += 1;
            GlobToken::SegmentStar
        } else if pattern[i] == b'?' {
            i += 1;
            GlobToken::AnyChar
        } else {
            let b = pattern[i];
            i += 1;
            GlobToken::Literal(b)
        };
        if matches!(
            (tokens.last().copied(), tok),
            (Some(GlobToken::AnyStar), GlobToken::AnyStar)
                | (Some(GlobToken::SegmentStar), GlobToken::SegmentStar)
        ) {
            continue;
        }
        tokens.push(tok);
    }
    tokens
}

/// Playwright-style wildcard matcher (`**` matches any chars including `/`, `*` matches non-`/`).
/// Uses iterative 2-row dynamic programming (zero recursion, `O(|text|)` memory).
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let tokens = tokenize_glob(pattern.as_bytes());
    let t = text.as_bytes();
    let n = t.len();

    let mut prev = vec![false; n + 1];
    let mut curr = vec![false; n + 1];
    prev[0] = true;

    for tok in tokens {
        match tok {
            GlobToken::AnyStar => {
                curr[0] = prev[0];
                for j in 1..=n {
                    curr[j] = prev[j] || curr[j - 1];
                }
            }
            GlobToken::SegmentStar => {
                curr[0] = prev[0];
                for j in 1..=n {
                    curr[j] = prev[j] || (t[j - 1] != b'/' && curr[j - 1]);
                }
            }
            GlobToken::AnyChar => {
                curr[0] = false;
                for j in 1..=n {
                    curr[j] = prev[j - 1];
                }
            }
            GlobToken::Literal(b) => {
                curr[0] = false;
                for j in 1..=n {
                    curr[j] = prev[j - 1] && t[j - 1] == b;
                }
            }
        }
        std::mem::swap(&mut prev, &mut curr);
    }

    prev[n]
}

struct RouteRule {
    matcher: RouteMatcher,
    handler: RouteHandler,
    remaining: Option<usize>,
}

#[derive(Clone, Default)]
pub struct RouteTable {
    rules: Arc<Mutex<Vec<RouteRule>>>,
}

impl RouteTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&self, pattern: &str, handler: RouteHandler, times: Option<usize>) {
        if let Ok(mut rules) = self.rules.lock() {
            // Newest route takes precedence (matches Playwright).
            rules.insert(
                0,
                RouteRule {
                    matcher: RouteMatcher::new(pattern),
                    handler,
                    remaining: times,
                },
            );
        }
    }

    /// Remove all routes registered with the exact `pattern` (unroute).
    /// Returns the number of removed rules.
    pub fn remove(&self, pattern: &str) -> usize {
        let Ok(mut rules) = self.rules.lock() else {
            return 0;
        };
        let before = rules.len();
        rules.retain(|rule| rule.matcher.pattern != pattern);
        before - rules.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rules.lock().map(|r| r.is_empty()).unwrap_or(true)
    }

    pub fn match_handler(&self, url: &str) -> Option<RouteHandler> {
        let mut rules = self.rules.lock().ok()?;
        let mut matched_idx = None;
        for (idx, rule) in rules.iter().enumerate() {
            if rule.matcher.matches(url) {
                matched_idx = Some(idx);
                break;
            }
        }
        let idx = matched_idx?;
        let handler = Arc::clone(&rules[idx].handler);
        if let Some(ref mut rem) = rules[idx].remaining {
            *rem = rem.saturating_sub(1);
            if *rem == 0 {
                rules.remove(idx);
            }
        }
        Some(handler)
    }
}

fn map_abort_reason(reason: &str) -> &'static str {
    match reason.to_ascii_lowercase().as_str() {
        "blockedbyclient" => "BlockedByClient",
        "blockedbyresponse" => "BlockedByResponse",
        "aborted" => "Aborted",
        "timedout" => "TimedOut",
        "accessdenied" => "AccessDenied",
        "addressunreachable" => "AddressUnreachable",
        "connectionaborted" => "ConnectionAborted",
        "connectionclosed" => "ConnectionClosed",
        "connectionfailed" => "ConnectionFailed",
        "connectionrefused" => "ConnectionRefused",
        "connectionreset" => "ConnectionReset",
        "internetdisconnected" => "InternetDisconnected",
        "namenotresolved" => "NameNotResolved",
        _ => "Failed",
    }
}

fn headers_to_cdp(headers: &BTreeMap<String, String>) -> Vec<Value> {
    headers
        .iter()
        .map(|(k, v)| json!({ "name": k, "value": v }))
        .collect()
}

pub fn dispatch_paused_request(
    cdp: Arc<CdpConnection>,
    session_id: String,
    request: RouteRequest,
    handler: RouteHandler,
) {
    let mut action = handler(&request);
    if let RouteAction::FetchAndTransform(transform) = action {
        let client = HttpClient::new();
        let req_headers: Vec<(&str, &str)> = request
            .headers
            .iter()
            .filter(|(k, _)| !k.eq_ignore_ascii_case("host") && !k.eq_ignore_ascii_case("content-length"))
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let body_bytes = request.post_data.as_deref().map(str::as_bytes);
        match client.request(
            &request.method,
            &request.url,
            &req_headers,
            body_bytes,
            Duration::from_secs(60),
        ) {
            Ok(resp) => action = transform(resp),
            Err(_) => {
                action = RouteAction::Abort {
                    reason: "failed".to_string(),
                };
            }
        }
    }

    match action {
        RouteAction::Continue {
            url,
            method,
            headers,
            post_data,
        } => {
            let mut params = json!({ "requestId": request.request_id });
            if let Some(u) = url {
                params["url"] = Value::String(u);
            }
            if let Some(m) = method {
                params["method"] = Value::String(m);
            }
            if let Some(h) = headers {
                params["headers"] = Value::Array(headers_to_cdp(&h));
            }
            if let Some(b) = post_data {
                params["postData"] = Value::String(BASE64.encode(b));
            }
            let _ = cdp.send_no_wait(Some(&session_id), "Fetch.continueRequest", params);
        }
        RouteAction::Abort { reason } => {
            let _ = cdp.send_no_wait(
                Some(&session_id),
                "Fetch.failRequest",
                json!({
                    "requestId": request.request_id,
                    "errorReason": map_abort_reason(&reason),
                }),
            );
        }
        RouteAction::Fulfill {
            status,
            headers,
            body,
        } => {
            let _ = cdp.send_no_wait(
                Some(&session_id),
                "Fetch.fulfillRequest",
                json!({
                    "requestId": request.request_id,
                    "responseCode": status,
                    "responseHeaders": headers_to_cdp(&headers),
                    "body": BASE64.encode(body),
                }),
            );
        }
        RouteAction::FetchAndTransform(_) => {
            let _ = cdp.send_no_wait(
                Some(&session_id),
                "Fetch.failRequest",
                json!({
                    "requestId": request.request_id,
                    "errorReason": "Failed",
                }),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_matcher_handles_playwright_patterns() {
        assert!(glob_match("**/*", "http://127.0.0.1:8080/foo/bar.js"));
        assert!(glob_match("**/api/produce", "http://127.0.0.1:8080/api/produce"));
        assert!(!glob_match("**/api/produce", "http://127.0.0.1:8080/api/other"));
        assert!(glob_match("http://127.0.0.1:8080/*.js", "http://127.0.0.1:8080/app.js"));
        assert!(!glob_match("http://127.0.0.1:8080/*.js", "http://127.0.0.1:8080/sub/app.js"));
        assert!(glob_match("**/worker.js", "http://127.0.0.1:8080/js/device-harness/worker.js"));
        assert!(glob_match("http://x/a?c", "http://x/abc"));
        assert!(!glob_match("http://x/a?c", "http://x/abbc"));
        assert!(glob_match("", ""));
        assert!(!glob_match("", "a"));
    }

    #[test]
    fn glob_matcher_handles_large_urls_without_recursion() {
        let long_path = "seg/".repeat(4000) + "leaf.wasm";
        let url = format!("https://example.local/{long_path}");
        assert!(glob_match("https://example.local/**/*.wasm", &url));
        assert!(!glob_match("https://example.local/**/*.js", &url));
        assert!(!glob_match("https://example.local/*.wasm", &url));
    }

    #[test]
    fn route_table_remove_and_fulfill_with_headers() {
        let table = RouteTable::new();
        let handler: RouteHandler = Arc::new(|_| {
            let mut headers = BTreeMap::new();
            headers.insert("content-type".into(), "application/json".into());
            headers.insert("x-audit-mock".into(), "1".into());
            RouteAction::fulfill_with_headers(201, headers, b"{}".to_vec())
        });
        table.add("**/api/a", Arc::clone(&handler), None);
        table.add("**/api/a", Arc::clone(&handler), Some(1));
        table.add("**/api/b", Arc::clone(&handler), None);

        assert_eq!(table.remove("**/api/a"), 2);
        assert_eq!(table.remove("**/api/a"), 0);
        assert!(table.match_handler("http://127.0.0.1/api/a").is_none());
        let matched = table.match_handler("http://127.0.0.1/api/b").unwrap();
        let req = RouteRequest {
            request_id: "1".into(),
            url: "http://127.0.0.1/api/b".into(),
            method: "GET".into(),
            headers: BTreeMap::new(),
            post_data: None,
            resource_type: "XHR".into(),
        };
        match matched(&req) {
            RouteAction::Fulfill { status, headers, body } => {
                assert_eq!(status, 201);
                assert_eq!(headers.get("x-audit-mock").map(String::as_str), Some("1"));
                assert_eq!(body, b"{}");
            }
            _ => panic!("expected Fulfill action"),
        }
    }
}
