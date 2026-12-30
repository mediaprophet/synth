// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Pure-CDP `Page` handle — ZERO JavaScript evaluation (`DOM.*`, `CSS.*`,
//! `Accessibility.*`, `Performance.*`, `Page.*`, `Network.*`, `Fetch.*`, `Input.*`).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde_json::{json, Value};

use crate::browser::browser::{Browser, ContextOptions, Viewport};
use crate::browser::cdp::{CdpConnection, CdpEvent};
use crate::browser::diagnostics::{enforce_fail_fast, FailFastPolicy};
use crate::browser::dom::{self, BoundingBox};
use crate::browser::http::HttpClient;
use crate::browser::input::{Keyboard, Mouse, MouseButton, Touchscreen};
use crate::browser::locator::{Locator, LocatorQuery};
use crate::browser::pool::WorkerPool;
use crate::browser::route::{dispatch_paused_request, RouteAction, RouteHandler, RouteRequest, RouteTable};
use crate::browser::telemetry::{DownloadTracker, DownloadedFile, NetworkResponse, PageTelemetry};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitUntil {
    Commit,
    DomContentLoaded,
    Load,
    NetworkIdle,
}

#[derive(Debug, Clone)]
pub struct GotoOptions {
    pub wait_until: WaitUntil,
    pub timeout: Option<Duration>,
}

impl Default for GotoOptions {
    fn default() -> Self {
        Self { wait_until: WaitUntil::Load, timeout: None }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ScreenshotOptions {
    pub path: Option<PathBuf>,
    pub full_page: bool,
    pub clip: Option<BoundingBox>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectorState {
    Attached,
    Visible,
    Hidden,
    Detached,
}

#[derive(Debug, Clone)]
pub struct WaitForSelectorOptions {
    pub state: SelectorState,
    pub timeout: Option<Duration>,
}

impl Default for WaitForSelectorOptions {
    fn default() -> Self {
        Self { state: SelectorState::Visible, timeout: None }
    }
}

struct PageInner {
    browser: Browser,
    cdp: Arc<CdpConnection>,
    target_id: String,
    session_id: String,
    viewport: Mutex<Option<Viewport>>,
    default_timeout: Mutex<Duration>,
    telemetry: PageTelemetry,
    downloads: DownloadTracker,
    download_dir: PathBuf,
    routes: RouteTable,
    fetch_enabled: AtomicBool,
    listener_id: Mutex<Option<u64>>,
    closed: AtomicBool,
    last_network_activity: Arc<Mutex<Instant>>,
    dom_content_loaded: Arc<AtomicBool>,
    load_fired: Arc<AtomicBool>,
    fail_fast: Mutex<Option<FailFastPolicy>>,
    http_client: HttpClient,
    fetch_pool: Arc<Mutex<WorkerPool>>,
}

#[derive(Clone)]
pub struct Page {
    inner: Arc<PageInner>,
}

impl Page {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn init(
        browser: Browser,
        target_id: String,
        session_id: String,
        browser_context_id: Option<String>,
        opts: ContextOptions,
        routes: RouteTable,
        download_dir: PathBuf,
    ) -> Result<Self> {
        let cdp = browser.cdp();
        let telemetry = PageTelemetry::new();
        let downloads = DownloadTracker::new();
        let last_network_activity = Arc::new(Mutex::new(Instant::now()));
        let dom_content_loaded = Arc::new(AtomicBool::new(false));
        let load_fired = Arc::new(AtomicBool::new(false));

        let fetch_pool = Arc::new(Mutex::new(WorkerPool::new("synth-audit-fetch", 8, 64)));
        let inner = Arc::new(PageInner {
            browser,
            cdp: Arc::clone(&cdp),
            target_id,
            session_id: session_id.clone(),
            viewport: Mutex::new(opts.viewport.clone()),
            default_timeout: Mutex::new(opts.default_timeout),
            telemetry: telemetry.clone(),
            downloads: downloads.clone(),
            download_dir: download_dir.clone(),
            routes: routes.clone(),
            fetch_enabled: AtomicBool::new(false),
            listener_id: Mutex::new(None),
            closed: AtomicBool::new(false),
            last_network_activity: Arc::clone(&last_network_activity),
            dom_content_loaded: Arc::clone(&dom_content_loaded),
            load_fired: Arc::clone(&load_fired),
            fail_fast: Mutex::new(None),
            http_client: HttpClient::new(),
            fetch_pool: Arc::clone(&fetch_pool),
        });

        let sid_filter = session_id.clone();
        let cdp_ev = Arc::clone(&cdp);
        let dl_dir_ev = download_dir.clone();
        let listener_id = cdp.add_event_listener(Box::new(move |ev: &CdpEvent| {
            if ev.method.starts_with("Browser.download") {
                downloads.record_event(ev, &dl_dir_ev);
                return;
            }
            if ev.session_id.as_deref() != Some(sid_filter.as_str()) {
                return;
            }
            if ev.method.starts_with("Page.download") {
                downloads.record_event(ev, &dl_dir_ev);
                return;
            }
            match ev.method.as_str() {
                "Page.domContentEventFired" => dom_content_loaded.store(true, Ordering::Release),
                "Page.loadEventFired" => load_fired.store(true, Ordering::Release),
                "Network.requestWillBeSent" | "Network.responseReceived" | "Network.loadingFinished" => {
                    if let Ok(mut t) = last_network_activity.lock() {
                        *t = Instant::now();
                    }
                }
                "Fetch.requestPaused" => {
                    let req_id = ev.params.get("requestId").and_then(Value::as_str).unwrap_or("").to_string();
                    let req_obj = ev.params.get("request");
                    let url = req_obj.and_then(|r| r.get("url")).and_then(Value::as_str).unwrap_or("").to_string();
                    let method = req_obj.and_then(|r| r.get("method")).and_then(Value::as_str).unwrap_or("GET").to_string();
                    let mut headers = BTreeMap::new();
                    if let Some(hobj) = req_obj.and_then(|r| r.get("headers")).and_then(Value::as_object) {
                        for (k, v) in hobj {
                            headers.insert(k.clone(), v.as_str().unwrap_or("").to_string());
                        }
                    }
                    let post_data = req_obj.and_then(|r| r.get("postData")).and_then(Value::as_str).map(str::to_string);
                    let resource_type = ev.params.get("resourceType").and_then(Value::as_str).unwrap_or("").to_string();
                    let cdp_c = Arc::clone(&cdp_ev);
                    let sid_c = sid_filter.clone();
                    if let Some(handler) = routes.match_handler(&url) {
                        let req = RouteRequest { request_id: req_id.clone(), url, method, headers, post_data, resource_type };
                        let queued = fetch_pool
                            .lock()
                            .map(|pool| {
                                let cdp_j = Arc::clone(&cdp_c);
                                let sid_j = sid_c.clone();
                                pool.try_execute(move || {
                                    dispatch_paused_request(cdp_j, sid_j, req, handler);
                                })
                            })
                            .unwrap_or(false);
                        if !queued {
                            let _ = cdp_c.send_no_wait(
                                Some(&sid_c),
                                "Fetch.failRequest",
                                json!({ "requestId": req_id, "errorReason": "Failed" }),
                            );
                        }
                    } else {
                        let _ = cdp_c.send_no_wait(Some(&sid_c), "Fetch.continueRequest", json!({ "requestId": req_id }));
                    }
                    return;
                }
                _ => {}
            }
            telemetry.record_event(ev);
        }));
        if let Ok(mut lid) = inner.listener_id.lock() {
            *lid = Some(listener_id);
        }

        let page = Self { inner };
        let t = Duration::from_secs(15);

        page.cdp_send("Page.enable", json!({}), t)?;
        page.cdp_send("DOM.enable", json!({}), t)?;
        page.cdp_send("CSS.enable", json!({}), t)?;
        page.cdp_send("Accessibility.enable", json!({}), t)?;
        page.cdp_send("Performance.enable", json!({}), t)?;
        // Passive telemetry only (consoleAPICalled / exceptionThrown) — never invokes JS eval.
        page.cdp_send("Runtime.enable", json!({}), t)?;
        page.cdp_send("Network.enable", json!({}), t)?;
        page.cdp_send("Log.enable", json!({}), t)?;
        let _ = page.cdp_send("Page.setLifecycleEventsEnabled", json!({ "enabled": true }), t);
        let _ = page.cdp_send(
            "Target.setAutoAttach",
            json!({ "autoAttach": true, "waitForDebuggerOnStart": false, "flatten": true }),
            t,
        );

        if let Some(vp) = &opts.viewport {
            page.apply_viewport(vp, opts.device_scale_factor, opts.is_mobile)?;
        }
        if let Some(ua) = &opts.user_agent {
            page.cdp_send("Emulation.setUserAgentOverride", json!({ "userAgent": ua }), t)?;
        }
        if let Some(locale) = &opts.locale {
            let _ = page.cdp_send("Emulation.setLocaleOverride", json!({ "locale": locale }), t);
        }
        if let Some(rm) = &opts.reduced_motion {
            let _ = page.cdp_send(
                "Emulation.setEmulatedMedia",
                json!({ "features": [{ "name": "prefers-reduced-motion", "value": rm }] }),
                t,
            );
        }
        if opts.has_touch {
            let _ = page.cdp_send("Emulation.setTouchEmulationEnabled", json!({ "enabled": true, "maxTouchPoints": 5 }), t);
        }
        if !opts.extra_http_headers.is_empty() {
            page.cdp_send("Network.setExtraHTTPHeaders", json!({ "headers": opts.extra_http_headers }), t)?;
        }
        if opts.offline {
            page.cdp_send(
                "Network.emulateNetworkConditions",
                json!({ "offline": true, "latency": 0, "downloadThroughput": 0, "uploadThroughput": 0 }),
                t,
            )?;
        }
        if opts.accept_downloads {
            let mut dl_params = json!({
                "behavior": "allow",
                "downloadPath": download_dir.to_string_lossy(),
                "eventsEnabled": true,
            });
            if let Some(cid) = &browser_context_id {
                dl_params["browserContextId"] = Value::String(cid.clone());
            }
            let _ = cdp.send(None, "Browser.setDownloadBehavior", dl_params, t);
        }
        if !page.inner.routes.is_empty() {
            page.enable_fetch_interception()?;
        }

        Ok(page)
    }

    pub(crate) fn browser(&self) -> &Browser {
        &self.inner.browser
    }

    pub(crate) fn cdp(&self) -> &CdpConnection {
        &self.inner.cdp
    }

    pub(crate) fn session_id(&self) -> &str {
        &self.inner.session_id
    }

    fn apply_viewport(&self, vp: &Viewport, dpr: f64, is_mobile: bool) -> Result<()> {
        self.cdp_send(
            "Emulation.setDeviceMetricsOverride",
            json!({
                "width": vp.width,
                "height": vp.height,
                "deviceScaleFactor": dpr,
                "mobile": is_mobile,
            }),
            Duration::from_secs(10),
        )?;
        Ok(())
    }

    fn enable_fetch_interception(&self) -> Result<()> {
        if self.inner.fetch_enabled.swap(true, Ordering::AcqRel) {
            return Ok(());
        }
        self.cdp_send(
            "Fetch.enable",
            json!({ "patterns": [{ "urlPattern": "*", "requestStage": "Request" }] }),
            Duration::from_secs(10),
        )?;
        Ok(())
    }

    pub fn cdp_send(&self, method: &str, params: Value, timeout: Duration) -> Result<Value> {
        Ok(self.inner.cdp.send(Some(&self.inner.session_id), method, params, timeout)?)
    }

    pub fn send_cdp(&self, method: &str, params: Value) -> Result<Value> {
        self.cdp_send(method, params, self.default_timeout())
    }

    pub fn default_timeout(&self) -> Duration {
        self.inner.default_timeout.lock().map(|g| *g).unwrap_or(Duration::from_secs(30))
    }

    pub fn set_default_timeout(&self, timeout: Duration) {
        if let Ok(mut g) = self.inner.default_timeout.lock() {
            *g = timeout;
        }
    }

    pub fn set_fail_fast(&self, policy: Option<FailFastPolicy>) {
        if let Ok(mut g) = self.inner.fail_fast.lock() {
            *g = policy;
        }
    }

    pub fn fail_fast_policy(&self) -> Option<FailFastPolicy> {
        self.inner.fail_fast.lock().ok().and_then(|g| g.clone())
    }

    pub fn close(&self) -> Result<()> {
        if self.inner.closed.swap(true, Ordering::AcqRel) {
            return Ok(());
        }
        if let Ok(mut lid) = self.inner.listener_id.lock() {
            if let Some(id) = lid.take() {
                self.inner.cdp.remove_event_listener(id);
            }
        }
        if let Ok(mut pool) = self.inner.fetch_pool.lock() {
            pool.shutdown();
        }
        let _ = self.inner.cdp.send(
            None,
            "Target.closeTarget",
            json!({ "targetId": self.inner.target_id }),
            Duration::from_secs(5),
        );
        Ok(())
    }

    pub fn viewport_size(&self) -> Option<Viewport> {
        self.inner.viewport.lock().ok().and_then(|g| g.clone())
    }

    pub fn set_viewport_size(&self, width: u32, height: u32) -> Result<()> {
        let vp = Viewport { width, height };
        self.apply_viewport(&vp, 1.0, false)?;
        if let Ok(mut g) = self.inner.viewport.lock() {
            *g = Some(vp);
        }
        Ok(())
    }

    pub fn route<F>(&self, pattern: &str, handler: F) -> Result<()>
    where
        F: Fn(&RouteRequest) -> RouteAction + Send + Sync + 'static,
    {
        let h: RouteHandler = Arc::new(handler);
        self.inner.routes.add(pattern, h, None);
        self.enable_fetch_interception()
    }

    pub fn unroute(&self, pattern: &str) -> usize {
        self.inner.routes.remove(pattern)
    }

    pub fn aria_snapshot(&self) -> Result<String> {
        dom::aria_snapshot(&self.inner.cdp, &self.inner.session_id, self.default_timeout())
    }

    pub fn goto(&self, url: &str) -> Result<()> {
        self.goto_with(url, GotoOptions::default())
    }

    pub fn goto_with(&self, url: &str, opts: GotoOptions) -> Result<()> {
        let timeout = opts.timeout.unwrap_or_else(|| self.default_timeout());
        self.inner.dom_content_loaded.store(false, Ordering::Release);
        self.inner.load_fired.store(false, Ordering::Release);
        if let Ok(mut t) = self.inner.last_network_activity.lock() {
            *t = Instant::now();
        }
        let resp = self.cdp_send("Page.navigate", json!({ "url": url }), timeout)?;
        if let Some(err_txt) = resp.get("errorText").and_then(Value::as_str) {
            bail!("navigation to '{url}' failed: {err_txt}");
        }
        self.wait_for_lifecycle(opts.wait_until, timeout)
    }

    pub fn reload(&self, opts: GotoOptions) -> Result<()> {
        let timeout = opts.timeout.unwrap_or_else(|| self.default_timeout());
        self.inner.dom_content_loaded.store(false, Ordering::Release);
        self.inner.load_fired.store(false, Ordering::Release);
        self.cdp_send("Page.reload", json!({}), timeout)?;
        self.wait_for_lifecycle(opts.wait_until, timeout)
    }

    pub fn back(&self) -> Result<()> {
        let hist = self.cdp_send("Page.getNavigationHistory", json!({}), self.default_timeout())?;
        let idx = hist.get("currentIndex").and_then(Value::as_i64).unwrap_or(0);
        if idx > 0 {
            if let Some(eid) = hist.get("entries").and_then(Value::as_array).and_then(|e| e.get((idx - 1) as usize)).and_then(|x| x.get("id")).and_then(Value::as_i64) {
                self.cdp_send("Page.navigateToHistoryEntry", json!({ "entryId": eid }), self.default_timeout())?;
            }
        }
        Ok(())
    }

    pub fn forward(&self) -> Result<()> {
        let hist = self.cdp_send("Page.getNavigationHistory", json!({}), self.default_timeout())?;
        let idx = hist.get("currentIndex").and_then(Value::as_i64).unwrap_or(0);
        if let Some(eid) = hist.get("entries").and_then(Value::as_array).and_then(|e| e.get((idx + 1) as usize)).and_then(|x| x.get("id")).and_then(Value::as_i64) {
            self.cdp_send("Page.navigateToHistoryEntry", json!({ "entryId": eid }), self.default_timeout())?;
        }
        Ok(())
    }

    fn wait_for_lifecycle(&self, wait_until: WaitUntil, timeout: Duration) -> Result<()> {
        if wait_until == WaitUntil::Commit {
            return Ok(());
        }
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Some(policy) = self.fail_fast_policy() {
                enforce_fail_fast(&self.inner.telemetry, &policy)?;
            }
            match wait_until {
                WaitUntil::Commit => return Ok(()),
                WaitUntil::DomContentLoaded => {
                    if self.inner.dom_content_loaded.load(Ordering::Acquire) {
                        return Ok(());
                    }
                }
                WaitUntil::Load => {
                    if self.inner.load_fired.load(Ordering::Acquire) {
                        return Ok(());
                    }
                }
                WaitUntil::NetworkIdle => {
                    if self.inner.load_fired.load(Ordering::Acquire) {
                        let idle = self.inner.last_network_activity.lock().map(|t| t.elapsed() >= Duration::from_millis(500)).unwrap_or(false);
                        if idle {
                            return Ok(());
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        bail!("timed out waiting for navigation lifecycle ({wait_until:?})")
    }

    fn current_history_entry(&self) -> Result<(String, String)> {
        let hist = self.cdp_send("Page.getNavigationHistory", json!({}), self.default_timeout())?;
        let idx = hist.get("currentIndex").and_then(Value::as_u64).unwrap_or(0) as usize;
        let entry = hist.get("entries").and_then(Value::as_array).and_then(|e| e.get(idx));
        let url = entry.and_then(|e| e.get("url")).and_then(Value::as_str).unwrap_or("").to_string();
        let title = entry.and_then(|e| e.get("title")).and_then(Value::as_str).unwrap_or("").to_string();
        Ok((url, title))
    }

    /// Current page URL via pure CDP `Page.getNavigationHistory` (zero JS).
    pub fn url(&self) -> Result<String> {
        Ok(self.current_history_entry()?.0)
    }

    /// Current page title via pure CDP `Page.getNavigationHistory` (zero JS).
    pub fn title(&self) -> Result<String> {
        Ok(self.current_history_entry()?.1)
    }

    /// Serialized DOM HTML via pure CDP `DOM.getOuterHTML` (zero JS).
    pub fn content(&self) -> Result<String> {
        let root_id = dom::get_document_root(&self.inner.cdp, &self.inner.session_id, self.default_timeout())?;
        dom::get_outer_html(&self.inner.cdp, &self.inner.session_id, root_id, self.default_timeout())
    }

    pub fn frames(&self) -> Result<Value> {
        self.cdp_send("Page.getFrameTree", json!({}), self.default_timeout())
    }

    pub fn wait_for_selector(&self, selector: &str, opts: WaitForSelectorOptions) -> Result<()> {
        let timeout = opts.timeout.unwrap_or_else(|| self.default_timeout());
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Some(policy) = self.fail_fast_policy() {
                enforce_fail_fast(&self.inner.telemetry, &policy)?;
            }
            let ids = dom::query_selector_all(&self.inner.cdp, &self.inner.session_id, selector, self.default_timeout()).unwrap_or_default();
            let ok = match opts.state {
                SelectorState::Attached => !ids.is_empty(),
                SelectorState::Detached => ids.is_empty(),
                SelectorState::Visible => ids.first().map(|&id| dom::is_node_visible(&self.inner.cdp, &self.inner.session_id, id, self.default_timeout()).unwrap_or(false)).unwrap_or(false),
                SelectorState::Hidden => ids.first().map(|&id| !dom::is_node_visible(&self.inner.cdp, &self.inner.session_id, id, self.default_timeout()).unwrap_or(false)).unwrap_or(true),
            };
            if ok {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(60));
        }
        bail!("timed out waiting for selector '{selector}' ({:?})", opts.state)
    }

    pub fn wait_for_attribute(
        &self,
        selector: &str,
        attr: &str,
        expected: Option<&str>,
        timeout: Duration,
    ) -> Result<Option<String>> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Some(policy) = self.fail_fast_policy() {
                enforce_fail_fast(&self.inner.telemetry, &policy)?;
            }
            if let Ok(Some(val)) = self.locator(selector).get_attribute(attr) {
                if expected.map(|e| val == e).unwrap_or(true) {
                    return Ok(Some(val));
                }
            }
            std::thread::sleep(Duration::from_millis(60));
        }
        bail!("timed out waiting for attribute '{attr}' on '{selector}' (expected={expected:?})")
    }

    pub fn wait_for_text(
        &self,
        selector: &str,
        expected: &str,
        exact: bool,
        timeout: Duration,
    ) -> Result<String> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Some(policy) = self.fail_fast_policy() {
                enforce_fail_fast(&self.inner.telemetry, &policy)?;
            }
            if let Ok(Some(txt)) = self.locator(selector).text_content() {
                let matched = if exact { txt == expected } else { txt.contains(expected) };
                if matched {
                    return Ok(txt);
                }
            }
            std::thread::sleep(Duration::from_millis(60));
        }
        bail!("timed out waiting for text '{expected}' on '{selector}'")
    }

    pub fn wait_for_timeout(&self, duration: Duration) {
        std::thread::sleep(duration);
    }

    pub fn wait_for_response<F>(&self, predicate: F, timeout: Duration) -> Result<NetworkResponse>
    where
        F: Fn(&NetworkResponse) -> bool,
    {
        let start_idx = self.inner.telemetry.response_count();
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Some(policy) = self.fail_fast_policy() {
                enforce_fail_fast(&self.inner.telemetry, &policy)?;
            }
            if let Some(found) = self.inner.telemetry.responses().into_iter().skip(start_idx).find(|r| predicate(r)) {
                return Ok(found);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        bail!("timed out waiting for matching HTTP response after {}ms", timeout.as_millis())
    }

    pub fn get_response_body(&self, request_id: &str) -> Result<Vec<u8>> {
        let resp = self.cdp_send("Network.getResponseBody", json!({ "requestId": request_id }), self.default_timeout())?;
        let body = resp.get("body").and_then(Value::as_str).unwrap_or("");
        if resp.get("base64Encoded").and_then(Value::as_bool).unwrap_or(false) {
            BASE64.decode(body).context("decode base64 CDP response body")
        } else {
            Ok(body.as_bytes().to_vec())
        }
    }

    pub fn wait_for_download<F>(&self, timeout: Duration, trigger: F) -> Result<DownloadedFile>
    where
        F: FnOnce() -> Result<()>,
    {
        let before = self.inner.downloads.count();
        trigger()?;
        self.inner.downloads.wait_for_completion(before, &self.inner.download_dir, timeout)
    }

    pub fn locator(&self, selector: &str) -> Locator {
        Locator::new(self.clone(), LocatorQuery::Css(selector.to_string()))
    }

    pub fn get_by_role(&self, role: &str, name: Option<&str>, exact: bool) -> Locator {
        Locator::new(self.clone(), LocatorQuery::ByRole { role: role.to_string(), name: name.map(str::to_string), exact })
    }

    pub fn get_by_text(&self, text: &str, exact: bool) -> Locator {
        Locator::new(self.clone(), LocatorQuery::ByText { text: text.to_string(), exact })
    }

    pub fn click(&self, selector: &str) -> Result<()> {
        self.locator(selector).click()
    }

    pub fn get_attribute(&self, selector: &str, name: &str) -> Result<Option<String>> {
        self.locator(selector).get_attribute(name)
    }

    pub fn keyboard(&self) -> Keyboard {
        Keyboard::new(Arc::clone(&self.inner.cdp), self.inner.session_id.clone(), self.default_timeout())
    }

    pub fn mouse(&self) -> Mouse {
        Mouse::new(Arc::clone(&self.inner.cdp), self.inner.session_id.clone(), self.default_timeout())
    }

    pub fn touchscreen(&self) -> Touchscreen {
        Touchscreen::new(Arc::clone(&self.inner.cdp), self.inner.session_id.clone(), self.default_timeout())
    }

    pub fn mouse_click(&self, x: f64, y: f64, button: MouseButton) -> Result<()> {
        self.mouse().click(x, y, button)
    }

    pub fn screenshot(&self, opts: ScreenshotOptions) -> Result<Vec<u8>> {
        let mut params = json!({ "format": "png", "fromSurface": true });
        if opts.full_page {
            params["captureBeyondViewport"] = json!(true);
        }
        if let Some(clip) = opts.clip {
            params["clip"] = json!({ "x": clip.x, "y": clip.y, "width": clip.width, "height": clip.height, "scale": 1.0 });
        }
        let resp = self.cdp_send("Page.captureScreenshot", params, self.default_timeout())?;
        let data_b64 = resp.get("data").and_then(Value::as_str).context("Page.captureScreenshot returned no image data")?;
        let bytes = BASE64.decode(data_b64).context("decode PNG screenshot base64")?;
        if let Some(path) = opts.path {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent)?;
                }
            }
            std::fs::write(&path, &bytes).with_context(|| format!("write screenshot {}", path.display()))?;
        }
        Ok(bytes)
    }

    pub fn telemetry(&self) -> &PageTelemetry {
        &self.inner.telemetry
    }

    pub fn request(&self) -> &HttpClient {
        &self.inner.http_client
    }
}
