// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! VibeScript `Host` implementation for general-purpose, JavaScript-free auditing:
//! pure-CDP browser control, static/managed HTTP servers, native PNG visual diffing,
//! container/hygiene preflight, codebase RDF/tree-sitter auditing, and assertions.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value as JsonValue};
use vibe::{DiagCode, Diagnostic, Host, Span, Value};

use crate::browser::{
    analyze_png, assert_real_rendered_scene, check_fail_fast, diff_png_ratio, inspect_path,
    scan_hygiene, sha256_file, sha256_hex, BinarySnapshot, Browser, BrowserChannel, BrowserContext,
    ClickOptions, ContextOptions, DevicePreset, FailFastPolicy, GpuProfile, GotoOptions,
    HttpRequestOptions, LaunchOptions, ManagedServer, MouseButton, Page, RouteAction,
    SceneThresholds, ScreenshotOptions, SelectorState, StaticFileServer, StaticServerOptions,
    StructuredFailure, Viewport, WaitForSelectorOptions, WaitUntil,
};
use crate::codebase;
use crate::conformance::{
    self, evaluate_session, AuditFact, AuditGraphSession, ConformancePack,
};

/// Canonical catalog of all VibeScript audit capabilities (`capability.invoke`).
pub const AUDIT_CAPABILITIES: &[(&str, &str)] = &[
    ("audit.capabilities", "List all general-purpose VibeScript audit capabilities"),
    ("audit.server.start_static", "Start built-in HTTP/1.1 Range (206/416) + COEP static server"),
    ("audit.server.spawn", "Spawn a managed external server process and wait for ready_url"),
    ("audit.server.stop", "Stop a started static or managed server"),
    ("audit.browser.launch", "Launch Chromium/Edge natively (webgpu|webgl2|nogpu) with warm reuse"),
    ("audit.browser.close", "Close a launched browser handle"),
    ("audit.browser.version", "Read Chromium product version via CDP Browser.getVersion"),
    ("audit.browser.system_gpu", "Read hardware GPU adapter identity via CDP SystemInfo.getInfo"),
    ("audit.browser.new_page", "Open an isolated BrowserContext + pure-CDP Page"),
    ("audit.browser.close_page", "Close a page and its context"),
    ("audit.browser.set_viewport", "Resize page viewport"),
    ("audit.browser.set_fail_fast", "Configure synchronous fail-fast diagnostics policy"),
    ("audit.browser.goto", "Navigate page and wait for lifecycle (commit|domcontentloaded|load|networkidle)"),
    ("audit.browser.reload", "Reload page"),
    ("audit.browser.back", "Navigate back via CDP history"),
    ("audit.browser.forward", "Navigate forward via CDP history"),
    ("audit.browser.url", "Read current URL via CDP Page.getNavigationHistory"),
    ("audit.browser.title", "Read current title via CDP Page.getNavigationHistory"),
    ("audit.browser.content", "Read outer HTML via CDP DOM.getOuterHTML"),
    ("audit.browser.route_fulfill", "Intercept matching requests and fulfill with status/body"),
    ("audit.browser.route_abort", "Intercept matching requests and abort with error reason"),
    ("audit.browser.route_continue", "Intercept matching requests and pass through"),
    ("audit.browser.wait_selector", "Wait for CSS selector state (attached|visible|hidden|detached)"),
    ("audit.browser.wait_attribute", "Wait for element attribute value via pure CDP DOM"),
    ("audit.browser.wait_text", "Wait for element text via pure CDP DOM"),
    ("audit.browser.wait_ms", "Wait for a fixed duration in milliseconds"),
    ("audit.browser.click", "Click CSS selector center (or relative position)"),
    ("audit.browser.click_role", "Click element found via CDP Accessibility.queryAXTree"),
    ("audit.browser.click_text", "Click deepest element matching visible text"),
    ("audit.browser.fill", "Focus, clear, and type text via pure CDP Input.insertText"),
    ("audit.browser.check", "Ensure checkbox is checked using live AX state"),
    ("audit.browser.uncheck", "Ensure checkbox is unchecked using live AX state"),
    ("audit.browser.select_option", "Select <option> by value/text using pure CDP keyboard"),
    ("audit.browser.focus", "Focus element via CDP DOM.focus"),
    ("audit.browser.text", "Read element plain text via pure CDP DOM.getOuterHTML"),
    ("audit.browser.attribute", "Read element attribute via pure CDP DOM.getAttributes"),
    ("audit.browser.count", "Count elements matching CSS selector"),
    ("audit.browser.is_visible", "Check visibility via CDP CSS computed style + box model"),
    ("audit.browser.bounding_box", "Read element border box via CDP DOM.getBoxModel"),
    ("audit.browser.key_down", "Dispatch CDP keyDown"),
    ("audit.browser.key_up", "Dispatch CDP keyUp"),
    ("audit.browser.key_press", "Dispatch CDP keyDown + keyUp"),
    ("audit.browser.type_text", "Dispatch CDP Input.insertText"),
    ("audit.browser.mouse_move", "Dispatch stepped CDP mouseMoved events"),
    ("audit.browser.mouse_down", "Dispatch CDP mousePressed"),
    ("audit.browser.mouse_up", "Dispatch CDP mouseReleased"),
    ("audit.browser.mouse_click", "Dispatch CDP click at (x, y)"),
    ("audit.browser.mouse_wheel", "Dispatch CDP mouseWheel"),
    ("audit.browser.touch_tap", "Dispatch CDP touchStart + touchEnd"),
    ("audit.browser.screenshot", "Capture PNG screenshot via CDP Page.captureScreenshot"),
    ("audit.browser.element_screenshot", "Capture element-clipped PNG screenshot"),
    ("audit.screenshot.drop", "Evict a stored screenshot from the bounded in-memory LRU cache"),
    ("audit.browser.assert_scene", "Assert non-blank shaded scene thresholds on a PNG"),
    ("audit.browser.assert_luminance_bounds", "Assert blown-white, crushed-black, and optional luma_p50 histogram bounds on a PNG"),
    ("audit.browser.diff_screenshots", "Compute pixel-diff ratio between two stored screenshots"),
    ("audit.browser.metrics", "Read Chromium metrics via CDP Performance.getMetrics"),
    ("audit.browser.layout_overlap", "Measure bounding-box overlap among visible selectors"),
    ("audit.browser.viewport_coverage", "Measure viewport chrome coverage ratio"),
    ("audit.browser.telemetry", "Read captured console, pageerror, request, and response telemetry"),
    ("audit.browser.assert_zero_errors", "Assert zero console, pageerror, and HTTP >= min_status"),
    ("audit.browser.assert_zero_egress", "Assert zero requests left base_origin"),
    ("audit.browser.clear_telemetry", "Clear captured telemetry buffers"),
    ("audit.browser.download_click", "Click a locator and wait for download completion + SHA-256"),
    ("audit.http.request", "Execute a pure-Rust HTTP/1.1 request"),
    ("audit.preflight.inspect", "Inspect .10d v2, .hmc QBDL, .q42, or .ktx2 container"),
    ("audit.preflight.hygiene", "Scan file or dir for raw.githubusercontent.com or R2 leaks"),
    ("audit.preflight.snapshot", "Capture SHA-256 + mtime snapshot for zero-recompile proof"),
    ("audit.preflight.verify_unchanged", "Verify a BinarySnapshot has not changed on disk"),
    ("audit.visual.inspect_png", "Inspect PNG statistics from disk"),
    ("audit.visual.diff_png", "Compute pixel-diff ratio between two PNG files on disk"),
    ("audit.codebase.inventory", "Build or update RDF codebase manifest (.audit/manifest.ttl)"),
    ("audit.codebase.scan", "Scan files with tree-sitter and emit Turtle graphs"),
    ("audit.codebase.status", "Summarize codebase scan manifest status counts"),
    ("audit.codebase.compare", "Compare function coverage between two codebases"),
    ("audit.codebase.docs", "Generate authoritative audit-docs/ Markdown registry"),
    ("audit.codebase.exposure", "Audit cross-ecosystem morphism/capability exposure gaps"),
    ("audit.assert.true", "Assert boolean condition is true"),
    ("audit.assert.eq", "Assert two values are equal"),
    ("audit.assert.ne", "Assert two values are not equal"),
    ("audit.assert.gt", "Assert left numeric value > right"),
    ("audit.assert.lt", "Assert left numeric value < right"),
    ("audit.assert.contains", "Assert string contains substring"),
    ("audit.assert.soft", "Record a non-aborting soft check aggregated into AuditReceipt.soft_checks"),
    ("audit.conform.validate", "Run 4-stage ShEx/N3Logic/SHACL conformance on a file or directory"),
    ("audit.conform.session", "Run 4-stage ShEx/N3Logic/SHACL conformance on the in-process graph session"),
    ("audit.browser.aria_snapshot", "Capture deterministic YAML-like Accessibility tree snapshot"),
    ("audit.browser.unroute", "Remove route interceptors matching a URL glob pattern"),
    ("audit.browser.dblclick", "Double-click CSS selector via pure CDP"),
    ("audit.browser.hover", "Hover CSS selector via pure CDP"),
    ("audit.browser.drag_to", "Drag from source CSS selector to target CSS selector"),
    ("audit.browser.press_chord", "Dispatch a keyboard chord string (e.g. Control+Shift+I)"),
    ("audit.browser.read_telemetry_contract", "Parse typed read-only WebizenAuditTelemetry from DOM HTML"),
    ("audit.visual.perceptual_diff", "Compute CIEDE2000, SSIM, mask-aware pixel diff, and optional heatmap PNG"),
    ("audit.visual.check_flash_safety", "Verify Harding < 3 Hz flash safety across PNG frames (OUT-05)"),
    ("audit.trace.export_har", "Export captured page telemetry as HAR 1.2 JSON"),
    ("audit.driver.list", "List available multi-runtime AuditDriver backends"),
    ("audit.imaging.capture_pack", "Capture multi-angle/multi-AOV Diagnostic Imaging Package with parallel triage & light-box PNG"),
    ("audit.imaging.triage_dir", "Run parallel automated visual triage & light-box sheet over a PNG directory"),
    ("audit.portal.probe_pbr", "Verify QualiaPortal PBR/SSAO/HDR exports, loader usage, and WASM SHA-256"),
    ("audit.conform.quality", "Audit VibeScript authoring quality for CAD/PBR/terrain/botany/EMF morphisms"),
    ("audit.conform.benchmark_gate", "Evaluate the 3-piece Golden Visual Benchmark gate before batch scaling"),
    ("audit.conform.dossier", "Validate a 193-row ecopunk-model-claims-v2 production dossier"),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoftCheckRecord {
    pub label: String,
    pub passed: bool,
    pub message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AuditHostConfig {
    pub allowed_roots: Vec<PathBuf>,
    pub allow_spawn: bool,
    pub spawn_allowlist: Vec<String>,
    pub max_screenshots: usize,
    pub wall_timeout: Duration,
}

impl Default for AuditHostConfig {
    fn default() -> Self {
        Self {
            allowed_roots: vec![std::env::temp_dir()],
            allow_spawn: false,
            spawn_allowlist: Vec::new(),
            max_screenshots: 32,
            wall_timeout: Duration::from_secs(300),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditStepRecord {
    pub index: usize,
    pub capability: String,
    pub passed: bool,
    pub detail: JsonValue,
}

pub struct AuditVibeHost {
    base_dir: PathBuf,
    allowed_roots: Vec<PathBuf>,
    allow_spawn: bool,
    spawn_allowlist: Vec<String>,
    max_screenshots: usize,
    deadline: Instant,
    next_id: u64,
    static_servers: HashMap<String, StaticFileServer>,
    managed_servers: HashMap<String, ManagedServer>,
    browsers: HashMap<String, Browser>,
    warm_browser_keys: HashMap<String, String>,
    browser_contexts: HashMap<String, Vec<String>>,
    context_pages: HashMap<String, Vec<String>>,
    contexts: HashMap<String, BrowserContext>,
    pages: HashMap<String, Page>,
    page_contexts: HashMap<String, String>,
    page_policies: HashMap<String, FailFastPolicy>,
    screenshots: HashMap<String, Vec<u8>>,
    screenshot_order: VecDeque<String>,
    snapshots: HashMap<String, BinarySnapshot>,
    graph: AuditGraphSession,
    pub steps: Vec<AuditStepRecord>,
    pub soft_checks: Vec<SoftCheckRecord>,
    pub assertions_passed: usize,
    pub structured_failure: Option<StructuredFailure>,
}

fn canonicalize_root(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

impl AuditVibeHost {
    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        let base = base_dir.into();
        let cfg = AuditHostConfig {
            allowed_roots: vec![base.clone(), std::env::temp_dir()],
            ..Default::default()
        };
        Self::with_config(base, cfg)
    }

    pub fn with_config(base_dir: impl Into<PathBuf>, cfg: AuditHostConfig) -> Self {
        let base = base_dir.into();
        let mut roots: Vec<PathBuf> = cfg
            .allowed_roots
            .iter()
            .map(|r| canonicalize_root(r))
            .collect();
        if roots.is_empty() {
            roots.push(canonicalize_root(&base));
        }
        Self {
            base_dir: base,
            allowed_roots: roots,
            allow_spawn: cfg.allow_spawn,
            spawn_allowlist: cfg.spawn_allowlist,
            max_screenshots: cfg.max_screenshots.max(1),
            deadline: Instant::now() + cfg.wall_timeout,
            next_id: 1,
            static_servers: HashMap::new(),
            managed_servers: HashMap::new(),
            browsers: HashMap::new(),
            warm_browser_keys: HashMap::new(),
            browser_contexts: HashMap::new(),
            context_pages: HashMap::new(),
            contexts: HashMap::new(),
            pages: HashMap::new(),
            page_contexts: HashMap::new(),
            page_policies: HashMap::new(),
            screenshots: HashMap::new(),
            screenshot_order: VecDeque::new(),
            snapshots: HashMap::new(),
            graph: AuditGraphSession::new(),
            steps: Vec::new(),
            soft_checks: Vec::new(),
            assertions_passed: 0,
            structured_failure: None,
        }
    }

    fn alloc_id(&mut self, prefix: &str) -> String {
        let id = self.next_id;
        self.next_id += 1;
        format!("{prefix}_{id}")
    }

    fn resolve_path(&self, raw: &str) -> Result<PathBuf, String> {
        let p = Path::new(raw);
        let joined = if p.is_absolute() {
            p.to_path_buf()
        } else {
            self.base_dir.join(p)
        };
        let normalized = normalize_lexical(&joined);
        // Walk segments without following dangling symlinks (`symlink_metadata` catches broken links).
        let mut suffix: Vec<std::ffi::OsString> = Vec::new();
        let mut probe: &Path = normalized.as_path();
        let canonical = loop {
            if let Ok(meta) = std::fs::symlink_metadata(probe) {
                if meta.file_type().is_symlink() {
                    return Err(format!(
                        "symlink path '{}' rejected by sandbox policy",
                        raw
                    ));
                }
                let base = std::fs::canonicalize(probe)
                    .map_err(|e| format!("failed to canonicalize '{}': {e}", probe.display()))?;
                let mut rebuilt = base;
                for seg in suffix.iter().rev() {
                    rebuilt.push(seg);
                }
                break rebuilt;
            }
            match (probe.file_name(), probe.parent()) {
                (Some(name), Some(parent)) if !parent.as_os_str().is_empty() => {
                    suffix.push(name.to_os_string());
                    probe = parent;
                }
                _ => break normalized.clone(),
            }
        };
        if self.allowed_roots.iter().any(|root| canonical.starts_with(root)) {
            Ok(canonical)
        } else {
            Err(format!(
                "path '{}' escapes allowed sandbox roots",
                raw
            ))
        }
    }

    fn store_screenshot(&mut self, id: String, bytes: Vec<u8>) {
        self.screenshot_order.retain(|k| k != &id);
        self.screenshots.insert(id.clone(), bytes);
        self.screenshot_order.push_back(id);
        while self.screenshots.len() > self.max_screenshots {
            if let Some(evicted) = self.screenshot_order.pop_front() {
                self.screenshots.remove(&evicted);
            } else {
                break;
            }
        }
    }

    fn close_page_internal(&mut self, pid: &str) {
        if let Some(p) = self.pages.remove(pid) {
            let _ = p.close();
        }
        self.page_policies.remove(pid);
        if let Some(cid) = self.page_contexts.remove(pid) {
            if let Some(plist) = self.context_pages.get_mut(&cid) {
                plist.retain(|x| x != pid);
                if plist.is_empty() {
                    self.context_pages.remove(&cid);
                    if let Some(ctx) = self.contexts.remove(&cid) {
                        let _ = ctx.close();
                    }
                    for list in self.browser_contexts.values_mut() {
                        list.retain(|x| x != &cid);
                    }
                }
            }
        }
    }

    fn record_step(&mut self, capability: &str, passed: bool, detail: JsonValue) {
        let idx = self.steps.len();
        self.steps.push(AuditStepRecord {
            index: idx,
            capability: capability.to_string(),
            passed,
            detail,
        });
    }

    fn page(&self, args: &JsonValue) -> Result<Page, String> {
        let pid = req_str(args, "page")?;
        self.pages
            .get(&pid)
            .cloned()
            .ok_or_else(|| format!("unknown page handle '{pid}'"))
    }

    fn invoke_inner(&mut self, id: &str, args: &JsonValue) -> Result<JsonValue, String> {
        match id {
            "audit.capabilities" => {
                let caps: Vec<JsonValue> = AUDIT_CAPABILITIES
                    .iter()
                    .map(|(cid, desc)| json!({ "id": cid, "description": desc }))
                    .collect();
                Ok(json!({ "count": caps.len(), "capabilities": caps }))
            }
            "audit.server.start_static" => {
                let root = self.resolve_path(&req_str(args, "root")?)?;
                let port = opt_u64(args, "port").unwrap_or(0) as u16;
                let coep = opt_bool(args, "coep").unwrap_or(true);
                let mirror_faults = opt_bool(args, "mirror_faults").unwrap_or(false);
                let mirror_latency_ms = opt_u64(args, "mirror_latency_ms").unwrap_or(0);
                let mirror_hop_limit = opt_u64(args, "mirror_hop_limit").unwrap_or(3) as u32;
                let cors_allow_origin = if args.get("cors_allow_origin").is_some_and(JsonValue::is_null) {
                    None
                } else {
                    Some(opt_str(args, "cors_allow_origin").unwrap_or_else(|| "*".into()))
                };
                let mut extra_headers = BTreeMap::new();
                if let Some(obj) = args.get("extra_headers").and_then(JsonValue::as_object) {
                    for (k, v) in obj {
                        if let Some(vs) = v.as_str() {
                            extra_headers.insert(k.clone(), vs.to_string());
                        }
                    }
                }
                let mut mounts = Vec::new();
                if let Some(obj) = args.get("mounts").and_then(JsonValue::as_object) {
                    for (prefix, val) in obj {
                        let target_raw = val
                            .as_str()
                            .ok_or_else(|| format!("mount '{prefix}' target must be a string path"))?;
                        let resolved = self.resolve_path(target_raw)?;
                        mounts.push((prefix.clone(), resolved));
                    }
                }
                let srv = StaticFileServer::start(
                    &root,
                    StaticServerOptions {
                        port,
                        coep_coop_corp: coep,
                        extra_headers,
                        cors_allow_origin,
                        mirror_faults,
                        mirror_latency_ms,
                        mirror_hop_limit,
                        mounts,
                    },
                )
                .map_err(|e| e.to_string())?;
                let base_url = srv.base_url();
                let actual_port = srv.port();
                let handle = self.alloc_id("srv");
                self.static_servers.insert(handle.clone(), srv);
                Ok(json!({ "server": handle, "base_url": base_url, "port": actual_port }))
            }
            "audit.server.spawn" => {
                if !self.allow_spawn {
                    return Err("audit.server.spawn is disabled by sandbox policy (set allow_spawn=true and spawn_allowlist)".into());
                }
                let program = req_str(args, "program")?;
                let prog_canon = std::fs::canonicalize(&program)
                    .map_err(|e| format!("audit.server.spawn failed to resolve '{program}': {e}"))?;
                let allowed = self.spawn_allowlist.iter().any(|entry| {
                    let entry_path = Path::new(entry);
                    entry_path.is_absolute()
                        && std::fs::canonicalize(entry_path)
                            .map(|c| c == prog_canon)
                            .unwrap_or(false)
                });
                if !allowed {
                    return Err(format!(
                        "audit.server.spawn rejected '{program}': canonical path not in configured absolute spawn_allowlist"
                    ));
                }
                let ready_url = req_str(args, "ready_url")?;
                let cmd_args = opt_string_vec(args, "args");
                let cwd = opt_str(args, "cwd")
                    .map(|c| self.resolve_path(&c))
                    .transpose()?;
                let timeout_ms = opt_u64(args, "timeout_ms").unwrap_or(20_000);
                let mut env = BTreeMap::new();
                if let Some(obj) = args.get("env").and_then(JsonValue::as_object) {
                    for (k, v) in obj {
                        if let Some(vs) = v.as_str() {
                            env.insert(k.clone(), vs.to_string());
                        }
                    }
                }
                let srv = ManagedServer::spawn(
                    &program,
                    &cmd_args,
                    cwd.as_deref(),
                    &env,
                    &ready_url,
                    Duration::from_millis(timeout_ms),
                )
                .map_err(|e| e.to_string())?;
                let handle = self.alloc_id("srv");
                self.managed_servers.insert(handle.clone(), srv);
                Ok(json!({ "server": handle, "ready_url": ready_url }))
            }
            "audit.server.stop" => {
                let handle = req_str(args, "server")?;
                if let Some(mut s) = self.static_servers.remove(&handle) {
                    s.stop();
                } else if let Some(mut s) = self.managed_servers.remove(&handle) {
                    s.stop();
                } else {
                    return Err(format!("unknown server handle '{handle}'"));
                }
                Ok(json!({ "stopped": true }))
            }
            "audit.browser.launch" => {
                let backend = opt_str(args, "backend").unwrap_or_else(|| "webgl2".into());
                let gpu = GpuProfile::from_name(&backend).map_err(|e| e.to_string())?;
                let headless = opt_bool(args, "headless").unwrap_or(true);
                let persistent = opt_bool(args, "persistent_gpu_cache").unwrap_or(true);
                let channel = match opt_str(args, "channel").as_deref() {
                    Some("chrome") => BrowserChannel::Chrome,
                    Some("msedge") => BrowserChannel::MsEdge,
                    Some("chromium") => BrowserChannel::Chromium,
                    _ => BrowserChannel::Auto,
                };
                let reuse_key = format!("{}:{headless}:{channel:?}:{persistent}", gpu.bucket_name());
                if let Some(existing_id) = self.warm_browser_keys.get(&reuse_key).cloned() {
                    if let Some(b) = self.browsers.get(&existing_id) {
                        let version = b.version().unwrap_or_else(|_| "unknown".into());
                        return Ok(json!({ "browser": existing_id, "version": version, "reused": true }));
                    }
                }
                let mut opts = LaunchOptions::default()
                    .with_gpu_profile(gpu)
                    .with_headless(headless)
                    .with_channel(channel)
                    .with_persistent_gpu_cache(persistent);
                if let Some(luid) = opt_str(args, "adapter_luid") {
                    opts = opts.with_adapter_luid(luid);
                }
                let browser = Browser::launch(opts).map_err(|e| e.to_string())?;
                let version = browser.version().unwrap_or_else(|_| "unknown".into());
                let handle = self.alloc_id("br");
                self.browsers.insert(handle.clone(), browser);
                self.warm_browser_keys.insert(reuse_key, handle.clone());
                Ok(json!({ "browser": handle, "version": version, "reused": false }))
            }
            "audit.browser.close" => {
                let handle = req_str(args, "browser")?;
                if let Some(cids) = self.browser_contexts.remove(&handle) {
                    for cid in cids {
                        if let Some(pids) = self.context_pages.remove(&cid) {
                            for pid in pids {
                                self.page_policies.remove(&pid);
                                self.page_contexts.remove(&pid);
                                if let Some(p) = self.pages.remove(&pid) {
                                    let _ = p.close();
                                }
                            }
                        }
                        if let Some(ctx) = self.contexts.remove(&cid) {
                            let _ = ctx.close();
                        }
                    }
                }
                if let Some(b) = self.browsers.remove(&handle) {
                    self.warm_browser_keys.retain(|_, v| v != &handle);
                    let _ = b.close();
                }
                Ok(json!({ "closed": true }))
            }
            "audit.browser.version" => {
                let handle = req_str(args, "browser")?;
                let b = self.browsers.get(&handle).ok_or_else(|| format!("unknown browser '{handle}'"))?;
                Ok(json!({ "version": b.version().map_err(|e| e.to_string())? }))
            }
            "audit.browser.system_gpu" => {
                let page = self.page(args)?;
                serde_json::to_value(page.probe_system_gpu().map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())
            }
            "audit.browser.new_page" => {
                let bid = req_str(args, "browser")?;
                let b = self.browsers.get(&bid).ok_or_else(|| format!("unknown browser '{bid}'"))?.clone();
                let mut opts: ContextOptions = if opt_bool(args, "mobile").unwrap_or(false) {
                    DevicePreset::mobile_pixel8()
                } else {
                    DevicePreset::desktop_1280x720()
                };
                if let (Some(w), Some(h)) = (opt_u64(args, "width"), opt_u64(args, "height")) {
                    opts.viewport = Some(Viewport { width: w as u32, height: h as u32 });
                }
                let ctx = b.new_context(opts).map_err(|e| e.to_string())?;
                let page = ctx.new_page().map_err(|e| e.to_string())?;
                let cid = self.alloc_id("ctx");
                let pid = self.alloc_id("pg");
                self.contexts.insert(cid.clone(), ctx);
                self.pages.insert(pid.clone(), page);
                self.page_contexts.insert(pid.clone(), cid.clone());
                self.page_policies.insert(pid.clone(), FailFastPolicy::default());
                self.browser_contexts.entry(bid).or_default().push(cid.clone());
                self.context_pages.entry(cid).or_default().push(pid.clone());
                Ok(json!({ "page": pid }))
            }
            "audit.browser.close_page" => {
                let pid = req_str(args, "page")?;
                self.close_page_internal(&pid);
                Ok(json!({ "closed": true }))
            }
            "audit.browser.set_viewport" => {
                let page = self.page(args)?;
                let w = req_u64(args, "width")? as u32;
                let h = req_u64(args, "height")? as u32;
                page.set_viewport_size(w, h).map_err(|e| e.to_string())?;
                Ok(json!({ "width": w, "height": h }))
            }
            "audit.browser.set_fail_fast" => {
                let pid = req_str(args, "page")?;
                let page = self
                    .pages
                    .get(&pid)
                    .cloned()
                    .ok_or_else(|| format!("unknown page handle '{pid}'"))?;
                let enabled = opt_bool(args, "enabled").unwrap_or(true);
                if enabled {
                    let policy = if let Some(origin) = opt_str(args, "origin") {
                        FailFastPolicy::strict_with_origin(origin)
                    } else {
                        FailFastPolicy::default()
                    };
                    page.set_fail_fast(Some(policy.clone()));
                    self.page_policies.insert(pid, policy);
                } else {
                    page.set_fail_fast(None);
                    self.page_policies.remove(&pid);
                }
                Ok(json!({ "enabled": enabled }))
            }
            "audit.browser.goto" => {
                let page = self.page(args)?;
                let url = req_str(args, "url")?;
                let wait_until = match opt_str(args, "wait_until").as_deref() {
                    Some("commit") => WaitUntil::Commit,
                    Some("domcontentloaded") => WaitUntil::DomContentLoaded,
                    Some("networkidle") => WaitUntil::NetworkIdle,
                    _ => WaitUntil::Load,
                };
                let timeout = Duration::from_millis(opt_u64(args, "timeout_ms").unwrap_or(30_000));
                page.goto_with(&url, GotoOptions { wait_until, timeout: Some(timeout) })
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "url": url }))
            }
            "audit.browser.reload" => {
                let page = self.page(args)?;
                page.reload(GotoOptions::default()).map_err(|e| e.to_string())?;
                Ok(json!({ "reloaded": true }))
            }
            "audit.browser.back" => {
                let page = self.page(args)?;
                page.back().map_err(|e| e.to_string())?;
                Ok(json!({ "ok": true }))
            }
            "audit.browser.forward" => {
                let page = self.page(args)?;
                page.forward().map_err(|e| e.to_string())?;
                Ok(json!({ "ok": true }))
            }
            "audit.browser.url" => Ok(json!(self.page(args)?.url().map_err(|e| e.to_string())?)),
            "audit.browser.title" => Ok(json!(self.page(args)?.title().map_err(|e| e.to_string())?)),
            "audit.browser.content" => Ok(json!(self.page(args)?.content().map_err(|e| e.to_string())?)),
            "audit.browser.route_fulfill" => {
                let page = self.page(args)?;
                let pattern = req_str(args, "pattern")?;
                let status = opt_u64(args, "status").unwrap_or(200) as u16;
                let ct = opt_str(args, "content_type").unwrap_or_else(|| "text/plain".into());
                let body = opt_str(args, "body").unwrap_or_default().into_bytes();
                page.route(&pattern, move |_| RouteAction::fulfill(status, ct.clone(), body.clone()))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "pattern": pattern, "mode": "fulfill" }))
            }
            "audit.browser.route_abort" => {
                let page = self.page(args)?;
                let pattern = req_str(args, "pattern")?;
                let reason = opt_str(args, "reason").unwrap_or_else(|| "blockedbyclient".into());
                page.route(&pattern, move |_| RouteAction::abort(reason.clone()))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "pattern": pattern, "mode": "abort" }))
            }
            "audit.browser.route_continue" => {
                let page = self.page(args)?;
                let pattern = req_str(args, "pattern")?;
                page.route(&pattern, |_| RouteAction::continue_request())
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "pattern": pattern, "mode": "continue" }))
            }
            "audit.browser.wait_selector" => {
                let page = self.page(args)?;
                let sel = req_str(args, "selector")?;
                let state = match opt_str(args, "state").as_deref() {
                    Some("attached") => SelectorState::Attached,
                    Some("detached") => SelectorState::Detached,
                    Some("hidden") => SelectorState::Hidden,
                    _ => SelectorState::Visible,
                };
                let timeout = Duration::from_millis(opt_u64(args, "timeout_ms").unwrap_or(30_000));
                page.wait_for_selector(&sel, WaitForSelectorOptions { state, timeout: Some(timeout) })
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "selector": sel }))
            }
            "audit.browser.wait_attribute" => {
                let page = self.page(args)?;
                let sel = req_str(args, "selector")?;
                let attr = req_str(args, "attr")?;
                let expected = opt_str(args, "expected");
                let timeout = Duration::from_millis(opt_u64(args, "timeout_ms").unwrap_or(30_000));
                let val = page
                    .wait_for_attribute(&sel, &attr, expected.as_deref(), timeout)
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "value": val }))
            }
            "audit.browser.wait_text" => {
                let page = self.page(args)?;
                let sel = req_str(args, "selector")?;
                let expected = req_str(args, "text")?;
                let exact = opt_bool(args, "exact").unwrap_or(false);
                let timeout = Duration::from_millis(opt_u64(args, "timeout_ms").unwrap_or(30_000));
                let val = page
                    .wait_for_text(&sel, &expected, exact, timeout)
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "text": val }))
            }
            "audit.browser.wait_ms" => {
                let page = self.page(args)?;
                let ms = req_u64(args, "ms")?;
                page.wait_for_timeout(Duration::from_millis(ms));
                Ok(json!({ "ms": ms }))
            }
            "audit.browser.click" => {
                let page = self.page(args)?;
                let sel = req_str(args, "selector")?;
                let button = parse_button(opt_str(args, "button").as_deref());
                page.locator(&sel)
                    .click_with(ClickOptions { button, ..Default::default() })
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "clicked": sel }))
            }
            "audit.browser.click_role" => {
                let page = self.page(args)?;
                let role = req_str(args, "role")?;
                let name = opt_str(args, "name");
                let exact = opt_bool(args, "exact").unwrap_or(true);
                page.get_by_role(&role, name.as_deref(), exact)
                    .click()
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "role": role, "name": name }))
            }
            "audit.browser.click_text" => {
                let page = self.page(args)?;
                let text = req_str(args, "text")?;
                let exact = opt_bool(args, "exact").unwrap_or(true);
                page.get_by_text(&text, exact).click().map_err(|e| e.to_string())?;
                Ok(json!({ "text": text }))
            }
            "audit.browser.fill" => {
                let page = self.page(args)?;
                let sel = req_str(args, "selector")?;
                let value = req_str(args, "value")?;
                page.locator(&sel).fill(&value).map_err(|e| e.to_string())?;
                Ok(json!({ "filled": sel }))
            }
            "audit.browser.check" => {
                let page = self.page(args)?;
                let sel = req_str(args, "selector")?;
                page.locator(&sel).check().map_err(|e| e.to_string())?;
                Ok(json!({ "checked": sel }))
            }
            "audit.browser.uncheck" => {
                let page = self.page(args)?;
                let sel = req_str(args, "selector")?;
                page.locator(&sel).uncheck().map_err(|e| e.to_string())?;
                Ok(json!({ "unchecked": sel }))
            }
            "audit.browser.select_option" => {
                let page = self.page(args)?;
                let sel = req_str(args, "selector")?;
                let value = req_str(args, "value")?;
                page.locator(&sel).select_option(&value).map_err(|e| e.to_string())?;
                Ok(json!({ "selected": value }))
            }
            "audit.browser.focus" => {
                let page = self.page(args)?;
                let sel = req_str(args, "selector")?;
                page.locator(&sel).focus().map_err(|e| e.to_string())?;
                Ok(json!({ "focused": sel }))
            }
            "audit.browser.text" => {
                let page = self.page(args)?;
                let sel = req_str(args, "selector")?;
                Ok(json!(page.locator(&sel).text_content().map_err(|e| e.to_string())?))
            }
            "audit.browser.attribute" => {
                let page = self.page(args)?;
                let sel = req_str(args, "selector")?;
                let name = req_str(args, "name")?;
                Ok(json!(page.locator(&sel).get_attribute(&name).map_err(|e| e.to_string())?))
            }
            "audit.browser.count" => {
                let page = self.page(args)?;
                let sel = req_str(args, "selector")?;
                Ok(json!(page.locator(&sel).count().map_err(|e| e.to_string())?))
            }
            "audit.browser.is_visible" => {
                let page = self.page(args)?;
                let sel = req_str(args, "selector")?;
                Ok(json!(page.locator(&sel).is_visible().map_err(|e| e.to_string())?))
            }
            "audit.browser.bounding_box" => {
                let page = self.page(args)?;
                let sel = req_str(args, "selector")?;
                let bx = page.locator(&sel).bounding_box().map_err(|e| e.to_string())?;
                serde_json::to_value(bx).map_err(|e| e.to_string())
            }
            "audit.browser.key_down" => {
                let page = self.page(args)?;
                let key = req_str(args, "key")?;
                page.keyboard().down(&key).map_err(|e| e.to_string())?;
                Ok(json!({ "key": key }))
            }
            "audit.browser.key_up" => {
                let page = self.page(args)?;
                let key = req_str(args, "key")?;
                page.keyboard().up(&key).map_err(|e| e.to_string())?;
                Ok(json!({ "key": key }))
            }
            "audit.browser.key_press" => {
                let page = self.page(args)?;
                let key = req_str(args, "key")?;
                page.keyboard().press(&key).map_err(|e| e.to_string())?;
                Ok(json!({ "key": key }))
            }
            "audit.browser.type_text" => {
                let page = self.page(args)?;
                let text = req_str(args, "text")?;
                page.keyboard().type_text(&text).map_err(|e| e.to_string())?;
                Ok(json!({ "typed": text.len() }))
            }
            "audit.browser.mouse_move" => {
                let page = self.page(args)?;
                let x = req_f64(args, "x")?;
                let y = req_f64(args, "y")?;
                let steps = opt_u64(args, "steps").unwrap_or(1) as u32;
                page.mouse().move_to(x, y, steps).map_err(|e| e.to_string())?;
                Ok(json!({ "x": x, "y": y, "steps": steps }))
            }
            "audit.browser.mouse_down" => {
                let page = self.page(args)?;
                let button = parse_button(opt_str(args, "button").as_deref());
                page.mouse().down(button).map_err(|e| e.to_string())?;
                Ok(json!({ "ok": true }))
            }
            "audit.browser.mouse_up" => {
                let page = self.page(args)?;
                let button = parse_button(opt_str(args, "button").as_deref());
                page.mouse().up(button).map_err(|e| e.to_string())?;
                Ok(json!({ "ok": true }))
            }
            "audit.browser.mouse_click" => {
                let page = self.page(args)?;
                let x = req_f64(args, "x")?;
                let y = req_f64(args, "y")?;
                let button = parse_button(opt_str(args, "button").as_deref());
                page.mouse().click(x, y, button).map_err(|e| e.to_string())?;
                Ok(json!({ "x": x, "y": y }))
            }
            "audit.browser.mouse_wheel" => {
                let page = self.page(args)?;
                let dx = opt_f64(args, "dx").unwrap_or(0.0);
                let dy = opt_f64(args, "dy").unwrap_or(0.0);
                page.mouse().wheel(dx, dy).map_err(|e| e.to_string())?;
                Ok(json!({ "dx": dx, "dy": dy }))
            }
            "audit.browser.touch_tap" => {
                let page = self.page(args)?;
                let x = req_f64(args, "x")?;
                let y = req_f64(args, "y")?;
                page.touchscreen().tap(x, y).map_err(|e| e.to_string())?;
                Ok(json!({ "x": x, "y": y }))
            }
            "audit.browser.screenshot" => {
                let page = self.page(args)?;
                let shot_id = opt_str(args, "id").unwrap_or_else(|| self.alloc_id("shot"));
                let out_path = opt_str(args, "path")
                    .map(|p| self.resolve_path(&p))
                    .transpose()?;
                let full_page = opt_bool(args, "full_page").unwrap_or(false);
                let bytes = page
                    .screenshot(ScreenshotOptions { path: out_path.clone(), full_page, clip: None })
                    .map_err(|e| e.to_string())?;
                let sha = sha256_hex(&bytes);
                let stats = analyze_png(&bytes).map_err(|e| e.to_string())?;
                self.store_screenshot(shot_id.clone(), bytes);
                Ok(json!({
                    "id": shot_id,
                    "sha256": sha,
                    "path": out_path.map(|p| p.display().to_string()),
                    "stats": stats,
                }))
            }
            "audit.browser.element_screenshot" => {
                let page = self.page(args)?;
                let sel = req_str(args, "selector")?;
                let shot_id = opt_str(args, "id").unwrap_or_else(|| self.alloc_id("shot"));
                let out_path = opt_str(args, "path")
                    .map(|p| self.resolve_path(&p))
                    .transpose()?;
                let bytes = page.locator(&sel).screenshot(out_path.as_deref()).map_err(|e| e.to_string())?;
                let sha = sha256_hex(&bytes);
                let stats = analyze_png(&bytes).map_err(|e| e.to_string())?;
                self.store_screenshot(shot_id.clone(), bytes);
                Ok(json!({ "id": shot_id, "sha256": sha, "stats": stats }))
            }
            "audit.screenshot.drop" => {
                let shot_id = req_str(args, "id")?;
                let dropped = self.screenshots.remove(&shot_id).is_some();
                self.screenshot_order.retain(|k| k != &shot_id);
                Ok(json!({ "id": shot_id, "dropped": dropped }))
            }
            "audit.browser.assert_scene" => {
                let shot_id = req_str(args, "id")?;
                let bytes = self.screenshots.get(&shot_id).ok_or_else(|| format!("unknown screenshot '{shot_id}'"))?;
                let stats = analyze_png(bytes).map_err(|e| e.to_string())?;
                assert_real_rendered_scene(&shot_id, &stats, &SceneThresholds::default()).map_err(|e| e.to_string())?;
                self.assertions_passed += 1;
                serde_json::to_value(stats).map_err(|e| e.to_string())
            }
            "audit.browser.assert_luminance_bounds" => {
                let disk_bytes: Vec<u8>;
                let (label, bytes): (String, &[u8]) = match (args.get("id"), args.get("path")) {
                    (Some(_), Some(_)) => {
                        return Err("audit.browser.assert_luminance_bounds accepts either 'id' or 'path', not both".into());
                    }
                    (None, None) => {
                        return Err("audit.browser.assert_luminance_bounds requires either 'id' or 'path'".into());
                    }
                    (Some(v), None) => {
                        let shot_id = v
                            .as_str()
                            .ok_or_else(|| "field 'id' must be a string".to_string())?;
                        let b = self
                            .screenshots
                            .get(shot_id)
                            .map(Vec::as_slice)
                            .ok_or_else(|| format!("unknown screenshot '{shot_id}'"))?;
                        (shot_id.to_string(), b)
                    }
                    (None, Some(v)) => {
                        let raw_path = v
                            .as_str()
                            .ok_or_else(|| "field 'path' must be a string".to_string())?;
                        let resolved = self.resolve_path(raw_path)?;
                        disk_bytes = std::fs::read(&resolved)
                            .map_err(|e| format!("failed to read '{}': {e}", resolved.display()))?;
                        (resolved.display().to_string(), disk_bytes.as_slice())
                    }
                };
                let defaults = crate::browser::visual::LuminanceBoundsThresholds::default();
                let thresholds = crate::browser::visual::LuminanceBoundsThresholds {
                    max_blown_white_ratio: opt_finite_f64(args, "max_blown_white_ratio")?
                        .unwrap_or(defaults.max_blown_white_ratio),
                    max_crushed_black_ratio: opt_finite_f64(args, "max_crushed_black_ratio")?
                        .unwrap_or(defaults.max_crushed_black_ratio),
                    min_luma_p50: opt_finite_f64(args, "min_luma_p50")?,
                };
                let report = crate::browser::visual::assert_luminance_bounds(&label, bytes, &thresholds)
                    .map_err(|e| e.to_string())?;
                self.assertions_passed += 1;
                serde_json::to_value(report).map_err(|e| e.to_string())
            }
            "audit.browser.diff_screenshots" => {
                let before_id = req_str(args, "before")?;
                let after_id = req_str(args, "after")?;
                let threshold = opt_u64(args, "threshold").unwrap_or(6) as u16;
                let a = self.screenshots.get(&before_id).ok_or_else(|| format!("unknown screenshot '{before_id}'"))?;
                let b = self.screenshots.get(&after_id).ok_or_else(|| format!("unknown screenshot '{after_id}'"))?;
                let ratio = diff_png_ratio(a, b, threshold).map_err(|e| e.to_string())?;
                if let Some(min_diff) = opt_f64(args, "min_diff") {
                    if ratio < min_diff {
                        return Err(format!("diff_ratio {ratio} < min_diff {min_diff}"));
                    }
                    self.assertions_passed += 1;
                }
                Ok(json!({ "diff_ratio": ratio }))
            }
            "audit.browser.metrics" => {
                let page = self.page(args)?;
                serde_json::to_value(page.performance_metrics().map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())
            }
            "audit.browser.layout_overlap" => {
                let page = self.page(args)?;
                let sels = opt_string_vec(args, "selectors");
                let refs: Vec<&str> = sels.iter().map(String::as_str).collect();
                let report = page.measure_layout_overlap(&refs).map_err(|e| e.to_string())?;
                if let Some(max_px2) = opt_f64(args, "max_overlap_px2") {
                    if report.total_overlap_px2 > max_px2 {
                        return Err(format!("layout overlap {} px^2 > max {max_px2}", report.total_overlap_px2));
                    }
                    self.assertions_passed += 1;
                }
                serde_json::to_value(report).map_err(|e| e.to_string())
            }
            "audit.browser.viewport_coverage" => {
                let page = self.page(args)?;
                let sels = opt_string_vec(args, "selectors");
                let refs: Vec<&str> = sels.iter().map(String::as_str).collect();
                let ratio = page.measure_viewport_coverage(&refs).map_err(|e| e.to_string())?;
                if let Some(max_ratio) = opt_f64(args, "max_ratio") {
                    if ratio > max_ratio {
                        return Err(format!("viewport coverage {ratio} > max_ratio {max_ratio}"));
                    }
                    self.assertions_passed += 1;
                }
                Ok(json!({ "ratio": ratio }))
            }
            "audit.browser.telemetry" => {
                let page = self.page(args)?;
                serde_json::to_value(page.telemetry().snapshot()).map_err(|e| e.to_string())
            }
            "audit.browser.assert_zero_errors" => {
                let page = self.page(args)?;
                let min_status = opt_u64(args, "min_http_status").unwrap_or(400) as u16;
                let ce = page.telemetry().console_errors();
                let pe = page.telemetry().page_errors();
                let he = page.telemetry().http_errors(min_status);
                let fr = page.telemetry().failed_requests();
                if !ce.is_empty() || !pe.is_empty() || !he.is_empty() || !fr.is_empty() {
                    return Err(format!(
                        "errors detected: console={}, page={}, http={}, failed_requests={}",
                        ce.len(),
                        pe.len(),
                        he.len(),
                        fr.len()
                    ));
                }
                self.assertions_passed += 1;
                Ok(json!({ "passed": true }))
            }
            "audit.browser.assert_zero_egress" => {
                let page = self.page(args)?;
                let origin = req_str(args, "base_origin")?;
                let ext = page.telemetry().external_requests(&origin);
                if !ext.is_empty() {
                    return Err(format!("external egress detected: {} requests (first={})", ext.len(), ext[0].url));
                }
                self.assertions_passed += 1;
                Ok(json!({ "passed": true }))
            }
            "audit.browser.clear_telemetry" => {
                self.page(args)?.telemetry().clear();
                Ok(json!({ "cleared": true }))
            }
            "audit.browser.download_click" => {
                let page = self.page(args)?;
                let sel = req_str(args, "selector")?;
                let timeout = Duration::from_millis(opt_u64(args, "timeout_ms").unwrap_or(15_000));
                let dl = page
                    .wait_for_download(timeout, || page.locator(&sel).click())
                    .map_err(|e| e.to_string())?;
                let dest = opt_str(args, "save_as")
                    .map(|p| self.resolve_path(&p))
                    .transpose()?;
                let sha = if let Some(d) = &dest {
                    dl.save_as(d).map_err(|e| e.to_string())?;
                    sha256_file(d).map_err(|e| e.to_string())?
                } else {
                    sha256_file(&dl.path).map_err(|e| e.to_string())?
                };
                if let Some(exp) = opt_str(args, "expected_sha256") {
                    if sha != exp {
                        return Err(format!("download sha256 mismatch: expected {exp}, got {sha}"));
                    }
                    self.assertions_passed += 1;
                }
                Ok(json!({
                    "filename": dl.suggested_filename,
                    "sha256": sha,
                    "saved_to": dest.map(|p| p.display().to_string()),
                }))
            }
            "audit.http.request" => {
                use base64::Engine;
                let method = opt_str(args, "method").unwrap_or_else(|| "GET".into());
                let url = req_str(args, "url")?;
                let mut req_headers = Vec::new();
                if let Some(obj) = args.get("headers").and_then(JsonValue::as_object) {
                    for (k, v) in obj {
                        if let Some(vs) = v.as_str() {
                            req_headers.push((k.clone(), vs.to_string()));
                        }
                    }
                }
                let body = if let Some(b64) = opt_str(args, "body_base64") {
                    Some(
                        base64::engine::general_purpose::STANDARD
                            .decode(b64)
                            .map_err(|e| format!("invalid body_base64: {e}"))?,
                    )
                } else {
                    opt_str(args, "body").map(String::into_bytes)
                };
                let timeout = Duration::from_millis(opt_u64(args, "timeout_ms").unwrap_or(30_000).min(120_000));
                let follow_redirects = opt_u64(args, "follow_redirects").unwrap_or(5).min(10) as usize;
                let max_body_bytes = opt_u64(args, "max_bytes")
                    .map(|n| n.min(crate::browser::http::DEFAULT_MAX_BODY_BYTES as u64) as usize)
                    .unwrap_or(crate::browser::http::DEFAULT_MAX_BODY_BYTES);
                let client = crate::browser::HttpClient::new();
                let resp = client
                    .request_with_options(
                        &method,
                        &url,
                        &HttpRequestOptions {
                            headers: req_headers,
                            body,
                            timeout,
                            follow_redirects,
                            max_body_bytes,
                        },
                    )
                    .map_err(|e| e.to_string())?;
                if let Some(exp) = opt_u64(args, "expected_status") {
                    if resp.status != exp as u16 {
                        return Err(format!("HTTP {method} {url} status {} != expected {exp}", resp.status));
                    }
                    self.assertions_passed += 1;
                }
                let raw_headers: Vec<JsonValue> = resp
                    .raw_headers
                    .iter()
                    .map(|(k, v)| json!([k, v]))
                    .collect();
                if opt_bool(args, "return_base64").unwrap_or(false) {
                    Ok(json!({
                        "status": resp.status,
                        "headers": resp.headers,
                        "raw_headers": raw_headers,
                        "sha256": resp.sha256(),
                        "bytes": resp.body.len(),
                        "body_base64": base64::engine::general_purpose::STANDARD.encode(&resp.body),
                    }))
                } else {
                    Ok(json!({
                        "status": resp.status,
                        "headers": resp.headers,
                        "raw_headers": raw_headers,
                        "sha256": resp.sha256(),
                        "bytes": resp.body.len(),
                        "body": String::from_utf8_lossy(&resp.body).to_string(),
                    }))
                }
            }
            "audit.preflight.inspect" => {
                let path = self.resolve_path(&req_str(args, "path")?)?;
                let assert_valid = opt_bool(args, "assert_valid").unwrap_or(true);
                let (valid, report) = inspect_path(&path).map_err(|e| e.to_string())?;
                if assert_valid && !valid {
                    return Err(format!("preflight failed for '{}': {report}", path.display()));
                }
                if valid {
                    self.assertions_passed += 1;
                }
                Ok(report)
            }
            "audit.conform.validate" => {
                let path = self.resolve_path(&req_str(args, "path")?)?;
                let pack_name = opt_str(args, "shapes").unwrap_or_else(|| "all".into());
                let pack = ConformancePack::from_name(&pack_name).map_err(|e| e.to_string())?;
                let assert_conforms = opt_bool(args, "assert_conforms").unwrap_or(true);
                let rep = conformance::run_conformance(&path, pack).map_err(|e| e.to_string())?;
                let val = serde_json::to_value(&rep).map_err(|e| e.to_string())?;
                if assert_conforms && !rep.conforms {
                    return Err(format!("conformance failed for '{}': {val}", path.display()));
                }
                if rep.conforms {
                    self.assertions_passed += 1;
                }
                Ok(val)
            }
            "audit.conform.session" => {
                let pack_name = opt_str(args, "shapes").unwrap_or_else(|| "all".into());
                let pack = ConformancePack::from_name(&pack_name).map_err(|e| e.to_string())?;
                let assert_conforms = opt_bool(args, "assert_conforms").unwrap_or(true);
                let rep = evaluate_session("vibe-session", &mut self.graph, pack)
                    .map_err(|e| e.to_string())?;
                let val = serde_json::to_value(&rep).map_err(|e| e.to_string())?;
                if assert_conforms && !rep.conforms {
                    return Err(format!("session conformance failed: {val}"));
                }
                if rep.conforms {
                    self.assertions_passed += 1;
                }
                Ok(val)
            }
            "audit.browser.aria_snapshot" => {
                let snap = self.page(args)?.aria_snapshot().map_err(|e| e.to_string())?;
                Ok(json!({ "snapshot": snap }))
            }
            "audit.browser.unroute" => {
                let page = self.page(args)?;
                let pattern = req_str(args, "pattern")?;
                let removed = page.unroute(&pattern);
                Ok(json!({ "pattern": pattern, "removed": removed }))
            }
            "audit.browser.dblclick" => {
                let page = self.page(args)?;
                let sel = req_str(args, "selector")?;
                page.locator(&sel).dblclick().map_err(|e| e.to_string())?;
                Ok(json!({ "dblclicked": sel }))
            }
            "audit.browser.hover" => {
                let page = self.page(args)?;
                let sel = req_str(args, "selector")?;
                page.locator(&sel).hover().map_err(|e| e.to_string())?;
                Ok(json!({ "hovered": sel }))
            }
            "audit.browser.drag_to" => {
                let page = self.page(args)?;
                let from = req_str(args, "from")?;
                let to = req_str(args, "to")?;
                page.locator(&from).drag_to(&page.locator(&to)).map_err(|e| e.to_string())?;
                Ok(json!({ "from": from, "to": to }))
            }
            "audit.browser.press_chord" => {
                let page = self.page(args)?;
                let chord = req_str(args, "chord")?;
                page.keyboard().press_chord(&chord).map_err(|e| e.to_string())?;
                Ok(json!({ "chord": chord }))
            }
            "audit.browser.read_telemetry_contract" => {
                let page = self.page(args)?;
                let html = page.content().map_err(|e| e.to_string())?;
                let tel = crate::telemetry_contract::parse_from_dom_html(&html)
                    .map_err(|e| e.to_string())?;
                serde_json::to_value(tel).map_err(|e| e.to_string())
            }
            "audit.visual.perceptual_diff" => {
                let a = std::fs::read(self.resolve_path(&req_str(args, "before")?)?).map_err(|e| e.to_string())?;
                let b = std::fs::read(self.resolve_path(&req_str(args, "after")?)?).map_err(|e| e.to_string())?;
                let threshold = opt_u64(args, "threshold").unwrap_or(6) as u16;
                let emit_heatmap = opt_str(args, "heatmap_out").is_some();
                let opts = crate::browser::VisualDiffOptions {
                    channel_threshold: threshold,
                    ignore_rects: Vec::new(),
                    emit_heatmap,
                };
                let rep = crate::browser::perceptual_diff_png(&a, &b, &opts).map_err(|e| e.to_string())?;
                if let (Some(hm_path), Some(hm_bytes)) = (opt_str(args, "heatmap_out"), &rep.heatmap_png) {
                    let out = self.resolve_path(&hm_path)?;
                    std::fs::write(&out, hm_bytes).map_err(|e| e.to_string())?;
                }
                Ok(json!({
                    "width": rep.width,
                    "height": rep.height,
                    "pixel_diff_ratio": rep.pixel_diff_ratio,
                    "mean_delta_e2000": rep.mean_delta_e2000,
                    "ssim": rep.ssim,
                    "changed_pixels": rep.changed_pixels,
                    "total_pixels": rep.total_pixels,
                }))
            }
            "audit.visual.check_flash_safety" => {
                let paths = opt_string_vec(args, "frames");
                let fps = opt_f64(args, "fps").unwrap_or(60.0);
                let mut buffers = Vec::with_capacity(paths.len());
                for p in &paths {
                    buffers.push(std::fs::read(self.resolve_path(p)?).map_err(|e| e.to_string())?);
                }
                let refs: Vec<&[u8]> = buffers.iter().map(|b| b.as_slice()).collect();
                let rep = crate::browser::check_harding_flash_safety(&refs, fps)
                    .map_err(|e| e.to_string())?;
                if !rep.passed && opt_bool(args, "assert_pass").unwrap_or(true) {
                    return Err(format!("Harding flash safety failed: max_flashes_per_second={}", rep.max_flashes_per_second));
                }
                if rep.passed {
                    self.assertions_passed += 1;
                }
                serde_json::to_value(rep).map_err(|e| e.to_string())
            }
            "audit.trace.export_har" => {
                let page = self.page(args)?;
                let title = opt_str(args, "title").unwrap_or_else(|| "synth-audit".into());
                let har = crate::browser::export_har_1_2(&page.telemetry().snapshot(), &title);
                if let Some(p) = opt_str(args, "out") {
                    let out = self.resolve_path(&p)?;
                    std::fs::write(&out, serde_json::to_string_pretty(&har).map_err(|e| e.to_string())?)
                        .map_err(|e| e.to_string())?;
                }
                Ok(har)
            }
            "audit.driver.list" => {
                serde_json::to_value(crate::driver::list_driver_catalog()).map_err(|e| e.to_string())
            }
            "audit.imaging.capture_pack" => {
                let target = self.resolve_path(&req_str(args, "path")?)?;
                let out_dir = self.resolve_path(&req_str(args, "out_dir")?)?;
                let mut cfg = crate::imaging::DiagnosticImagingConfig::default();
                if let Some(r) = opt_u64(args, "resolution") {
                    cfg.resolution = r as u32;
                }
                if let Some(w) = opt_u64(args, "workers") {
                    cfg.workers = w as usize;
                }
                if let Some(s) = opt_str(args, "emf_standpoint") {
                    cfg.emf_standpoint = s;
                }
                if let Some(c) = opt_str(args, "emf_epistemic_class") {
                    cfg.emf_epistemic_class = c;
                }
                let rec = crate::imaging::capture_10d_imaging_pack(&target, &out_dir, &cfg)
                    .map_err(|e| e.to_string())?;
                serde_json::to_value(rec).map_err(|e| e.to_string())
            }
            "audit.imaging.triage_dir" => {
                let in_dir = self.resolve_path(&req_str(args, "path")?)?;
                let out_dir = self.resolve_path(&req_str(args, "out_dir")?)?;
                let mut cfg = crate::imaging::DiagnosticImagingConfig::default();
                if let Some(w) = opt_u64(args, "workers") {
                    cfg.workers = w as usize;
                }
                let rec = crate::imaging::triage_png_directory(&in_dir, &out_dir, &cfg)
                    .map_err(|e| e.to_string())?;
                serde_json::to_value(rec).map_err(|e| e.to_string())
            }
            "audit.portal.probe_pbr" => {
                let portal_js = self.resolve_path(&req_str(args, "portal_js")?)?;
                let wasm_path = match opt_str(args, "wasm_path") {
                    Some(w) => Some(self.resolve_path(&w)?),
                    None => None,
                };
                let rec = crate::portal_probe::run_static_portal_probe(
                    &portal_js,
                    wasm_path.as_deref(),
                    &[],
                )
                .map_err(|e| e.to_string())?;
                serde_json::to_value(rec).map_err(|e| e.to_string())
            }
            "audit.conform.quality" => {
                let p = self.resolve_path(&req_str(args, "path")?)?;
                let src = std::fs::read_to_string(&p).map_err(|e| e.to_string())?;
                let role_s = opt_str(args, "role").unwrap_or_else(|| "hero".into());
                let role = crate::conformance::quality::AssetRole::from_name(&role_s)
                    .map_err(|e| e.to_string())?;
                let rep = crate::conformance::quality::audit_vibe_authoring_quality(
                    &src,
                    &p.display().to_string(),
                    role,
                );
                serde_json::to_value(rep).map_err(|e| e.to_string())
            }
            "audit.conform.benchmark_gate" => {
                let spec: crate::conformance::quality::BenchmarkGateSpec =
                    serde_json::from_value(args.clone()).map_err(|e| e.to_string())?;
                let rep = crate::conformance::quality::evaluate_benchmark_gate(&spec);
                serde_json::to_value(rep).map_err(|e| e.to_string())
            }
            "audit.conform.dossier" => {
                let p = self.resolve_path(&req_str(args, "path")?)?;
                let rep = crate::conformance::dossier::inspect_dossier_file(&p)
                    .map_err(|e| e.to_string())?;
                serde_json::to_value(rep).map_err(|e| e.to_string())
            }
            "audit.preflight.hygiene" => {
                let path = self.resolve_path(&req_str(args, "path")?)?;
                let assert_valid = opt_bool(args, "assert_valid").unwrap_or(true);
                let findings = scan_hygiene(&path);
                let valid = findings.is_empty();
                let report = json!({ "path": path.display().to_string(), "valid": valid, "findings": findings });
                if assert_valid && !valid {
                    return Err(format!("hygiene check failed for '{}': {} findings", path.display(), findings.len()));
                }
                if valid {
                    self.assertions_passed += 1;
                }
                Ok(report)
            }
            "audit.preflight.snapshot" => {
                let path = self.resolve_path(&req_str(args, "path")?)?;
                let snap_id = opt_str(args, "id").unwrap_or_else(|| self.alloc_id("snap"));
                let snap = BinarySnapshot::capture(&path).map_err(|e| e.to_string())?;
                let out = serde_json::to_value(&snap).map_err(|e| e.to_string())?;
                self.snapshots.insert(snap_id, snap);
                Ok(out)
            }
            "audit.preflight.verify_unchanged" => {
                let snap_id = req_str(args, "id")?;
                let snap = self.snapshots.get(&snap_id).ok_or_else(|| format!("unknown snapshot '{snap_id}'"))?;
                snap.verify_unchanged().map_err(|e| e.to_string())?;
                self.assertions_passed += 1;
                Ok(json!({ "unchanged": true, "sha256": snap.sha256 }))
            }
            "audit.visual.inspect_png" => {
                let path = self.resolve_path(&req_str(args, "path")?)?;
                let bytes = std::fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
                let stats = analyze_png(&bytes).map_err(|e| e.to_string())?;
                if opt_bool(args, "assert_scene").unwrap_or(false) {
                    assert_real_rendered_scene(&path.display().to_string(), &stats, &SceneThresholds::default())
                        .map_err(|e| e.to_string())?;
                    self.assertions_passed += 1;
                }
                serde_json::to_value(stats).map_err(|e| e.to_string())
            }
            "audit.visual.diff_png" => {
                let a = std::fs::read(self.resolve_path(&req_str(args, "before")?)?).map_err(|e| e.to_string())?;
                let b = std::fs::read(self.resolve_path(&req_str(args, "after")?)?).map_err(|e| e.to_string())?;
                let threshold = opt_u64(args, "threshold").unwrap_or(6) as u16;
                let ratio = diff_png_ratio(&a, &b, threshold).map_err(|e| e.to_string())?;
                if let Some(min_diff) = opt_f64(args, "min_diff") {
                    if ratio < min_diff {
                        return Err(format!("diff_ratio {ratio} < min_diff {min_diff}"));
                    }
                    self.assertions_passed += 1;
                }
                Ok(json!({ "diff_ratio": ratio }))
            }
            "audit.codebase.inventory" => {
                let root = self.resolve_path(&req_str(args, "root")?)?;
                let out = opt_str(args, "out")
                    .map(|p| self.resolve_path(&p))
                    .transpose()?
                    .unwrap_or_else(|| root.join(".audit"));
                let mp = out.join("manifest.ttl");
                let prior = codebase::load_manifest(&mp).map_err(|e| e.to_string())?;
                let m = codebase::build_inventory(&root, &prior).map_err(|e| e.to_string())?;
                codebase::write_manifest(&m, &mp).map_err(|e| e.to_string())?;
                Ok(json!({ "dirs": m.dirs.len(), "files": m.files.len(), "manifest": mp.display().to_string() }))
            }
            "audit.codebase.scan" => {
                let root = self.resolve_path(&req_str(args, "root")?)?;
                let out = opt_str(args, "out")
                    .map(|p| self.resolve_path(&p))
                    .transpose()?
                    .unwrap_or_else(|| root.join(".audit"));
                let mp = out.join("manifest.ttl");
                let mut m = codebase::load_manifest(&mp).map_err(|e| e.to_string())?;
                if m.files.is_empty() && !mp.exists() {
                    m = codebase::build_inventory(&root, &m).map_err(|e| e.to_string())?;
                }
                let domains = codebase::load_domains_or_default(None).map_err(|e| e.to_string())?;
                let lib_name = m.root_name.clone();
                let filter = codebase::ScanFilter {
                    all: opt_bool(args, "all").unwrap_or(false),
                    dir: opt_str(args, "dir"),
                    lang: opt_str(args, "lang"),
                    max_files: opt_u64(args, "max").map(|n| n as usize),
                };
                let rep = codebase::scan_files(&root, &out, &mut m, &filter, &domains, &lib_name)
                    .map_err(|e| e.to_string())?;
                codebase::write_manifest(&m, &mp).map_err(|e| e.to_string())?;
                Ok(json!({ "selected": rep.selected, "processed": rep.processed, "failed": rep.failed, "skipped": rep.skipped }))
            }
            "audit.codebase.status" => {
                let root = self.resolve_path(&req_str(args, "root")?)?;
                let out = opt_str(args, "out")
                    .map(|p| self.resolve_path(&p))
                    .transpose()?
                    .unwrap_or_else(|| root.join(".audit"));
                let m = codebase::load_manifest(&out.join("manifest.ttl")).map_err(|e| e.to_string())?;
                let mut counts: BTreeMap<String, usize> = BTreeMap::new();
                for f in m.files.values() {
                    *counts.entry(f.status.to_string()).or_insert(0) += 1;
                }
                Ok(json!({ "total": m.files.len(), "counts": counts }))
            }
            "audit.codebase.compare" => {
                let reference = self.resolve_path(&req_str(args, "reference")?)?;
                let target = self.resolve_path(&req_str(args, "target")?)?;
                let ref_fns = codebase::collect_functions(&reference).map_err(|e| e.to_string())?;
                let tgt_fns = codebase::collect_functions(&target).map_err(|e| e.to_string())?;
                let rep = codebase::compare(ref_fns, tgt_fns);
                Ok(json!({
                    "covered": rep.covered,
                    "missing": rep.missing.len(),
                    "arity_mismatches": rep.arity_mismatches.len(),
                    "extra": rep.extra.len(),
                }))
            }
            "audit.codebase.docs" => {
                let root = self.resolve_path(&req_str(args, "root")?)?;
                let out = opt_str(args, "out")
                    .map(|p| self.resolve_path(&p))
                    .transpose()?
                    .unwrap_or_else(|| root.join("audit-docs"));
                let domains = codebase::load_domains_or_default(None).map_err(|e| e.to_string())?;
                let written = codebase::docs::generate_docs(&root, &out, &domains).map_err(|e| e.to_string())?;
                Ok(json!({ "written": written.len(), "out": out.display().to_string() }))
            }
            "audit.codebase.exposure" => {
                let mut providers = Vec::new();
                for p in opt_string_vec(args, "providers") {
                    providers.push(self.resolve_path(&p)?);
                }
                let mut synth_surfaces = Vec::new();
                for p in opt_string_vec(args, "synth_surfaces") {
                    synth_surfaces.push(self.resolve_path(&p)?);
                }
                let mut poet_surfaces = Vec::new();
                for p in opt_string_vec(args, "poet_surfaces") {
                    poet_surfaces.push(self.resolve_path(&p)?);
                }
                let mut study_docs = Vec::new();
                for p in opt_string_vec(args, "study_docs") {
                    study_docs.push(self.resolve_path(&p)?);
                }
                let out_dir = self.resolve_path(&req_str(args, "out")?)?;
                let rep = codebase::run_exposure_audit(&codebase::ExposureConfig {
                    providers,
                    synth_surfaces,
                    poet_surfaces,
                    study_docs,
                    out_dir,
                })
                .map_err(|e| e.to_string())?;
                Ok(json!({
                    "total_files_scanned": rep.total_files_scanned,
                    "total_pub_fns": rep.total_pub_fns,
                    "bucket_counts": rep.bucket_counts,
                }))
            }
            "audit.assert.true" => {
                let label = opt_str(args, "label").unwrap_or_else(|| "assert.true".into());
                let val = args.get("value").and_then(JsonValue::as_bool).unwrap_or(false);
                if !val {
                    return Err(format!("assertion '{label}' failed: expected true"));
                }
                self.assertions_passed += 1;
                Ok(json!({ "label": label, "passed": true }))
            }
            "audit.assert.eq" => {
                let label = opt_str(args, "label").unwrap_or_else(|| "assert.eq".into());
                let left = args
                    .get("left")
                    .ok_or_else(|| format!("assertion '{label}' missing required field 'left'"))?;
                let right = args
                    .get("right")
                    .ok_or_else(|| format!("assertion '{label}' missing required field 'right'"))?;
                if left != right {
                    return Err(format!("assertion '{label}' failed: {left} != {right}"));
                }
                self.assertions_passed += 1;
                Ok(json!({ "label": label, "passed": true }))
            }
            "audit.assert.ne" => {
                let label = opt_str(args, "label").unwrap_or_else(|| "assert.ne".into());
                let left = args
                    .get("left")
                    .ok_or_else(|| format!("assertion '{label}' missing required field 'left'"))?;
                let right = args
                    .get("right")
                    .ok_or_else(|| format!("assertion '{label}' missing required field 'right'"))?;
                if left == right {
                    return Err(format!("assertion '{label}' failed: {left} == {right}"));
                }
                self.assertions_passed += 1;
                Ok(json!({ "label": label, "passed": true }))
            }
            "audit.assert.soft" => {
                let label = opt_str(args, "label").unwrap_or_else(|| "assert.soft".into());
                let passed = args.get("value").and_then(JsonValue::as_bool).unwrap_or(false);
                let message = opt_str(args, "message");
                if passed {
                    self.assertions_passed += 1;
                }
                self.soft_checks.push(SoftCheckRecord {
                    label: label.clone(),
                    passed,
                    message: message.clone(),
                });
                Ok(json!({ "label": label, "passed": passed, "message": message }))
            }
            "audit.assert.gt" => {
                let label = opt_str(args, "label").unwrap_or_else(|| "assert.gt".into());
                let left = req_f64(args, "left")?;
                let right = req_f64(args, "right")?;
                if !(left > right) {
                    return Err(format!("assertion '{label}' failed: {left} <= {right}"));
                }
                self.assertions_passed += 1;
                Ok(json!({ "label": label, "passed": true }))
            }
            "audit.assert.lt" => {
                let label = opt_str(args, "label").unwrap_or_else(|| "assert.lt".into());
                let left = req_f64(args, "left")?;
                let right = req_f64(args, "right")?;
                if !(left < right) {
                    return Err(format!("assertion '{label}' failed: {left} >= {right}"));
                }
                self.assertions_passed += 1;
                Ok(json!({ "label": label, "passed": true }))
            }
            "audit.assert.contains" => {
                let label = opt_str(args, "label").unwrap_or_else(|| "assert.contains".into());
                let hay = req_str(args, "haystack")?;
                let needle = req_str(args, "needle")?;
                if !hay.contains(&needle) {
                    return Err(format!("assertion '{label}' failed: '{hay}' does not contain '{needle}'"));
                }
                self.assertions_passed += 1;
                Ok(json!({ "label": label, "passed": true }))
            }
            other => Err(format!("unknown synth-audit capability '{other}'")),
        }
    }
}

impl Drop for AuditVibeHost {
    fn drop(&mut self) {
        for (_, p) in self.pages.drain() {
            let _ = p.close();
        }
        for (_, c) in self.contexts.drain() {
            let _ = c.close();
        }
        for (_, b) in self.browsers.drain() {
            let _ = b.close();
        }
        for (_, mut s) in self.static_servers.drain() {
            s.stop();
        }
        for (_, mut s) in self.managed_servers.drain() {
            s.stop();
        }
    }
}

impl Host for AuditVibeHost {
    fn graph_query(&mut self, args: &[Value], take: u64, _span: Span) -> Result<Value, Diagnostic> {
        let s = args.first().map(vibe_to_json).and_then(|v| v.as_str().map(str::to_string));
        let p = args.get(1).map(vibe_to_json).and_then(|v| v.as_str().map(str::to_string));
        let o = args.get(2).map(vibe_to_json).and_then(|v| v.as_str().map(str::to_string));
        let limit = if take == 0 { 100 } else { take as usize };
        let rows = self
            .graph
            .query(s.as_deref(), p.as_deref(), o.as_deref(), limit);
        Ok(json_to_vibe(&AuditGraphSession::facts_as_json(&rows)))
    }

    fn graph_stage(&mut self, term: &Value, span: Span) -> Result<Value, Diagnostic> {
        let j = vibe_to_json(term);
        let subject = j
            .get("subject")
            .or_else(|| j.get("s"))
            .and_then(JsonValue::as_str)
            .ok_or_else(|| Diagnostic::new(DiagCode::E300, span, "graph_stage requires subject/s string"))?;
        let predicate = j
            .get("predicate")
            .or_else(|| j.get("p"))
            .and_then(JsonValue::as_str)
            .ok_or_else(|| Diagnostic::new(DiagCode::E300, span, "graph_stage requires predicate/p string"))?;
        let (object, is_lit) = match j.get("object").or_else(|| j.get("o")) {
            Some(JsonValue::String(s)) => {
                let lit = j.get("literal").and_then(JsonValue::as_bool).unwrap_or(false);
                (s.clone(), lit)
            }
            Some(JsonValue::Bool(b)) => (if *b { "true" } else { "false" }.to_string(), true),
            Some(JsonValue::Number(n)) => (n.to_string(), true),
            Some(other) => (other.to_string(), true),
            None => return Err(Diagnostic::new(DiagCode::E300, span, "graph_stage requires object/o")),
        };
        self.graph
            .stage(AuditFact {
                subject: subject.to_string(),
                predicate: predicate.to_string(),
                object,
                object_is_literal: is_lit,
            })
            .map_err(|e| Diagnostic::new(DiagCode::E300, span, e))?;
        Ok(json_to_vibe(&json!({ "staged": true, "pending": self.graph.staged.len() })))
    }

    fn graph_commit(&mut self, span: Span) -> Result<Value, Diagnostic> {
        let count = self
            .graph
            .commit()
            .map_err(|e| Diagnostic::new(DiagCode::E300, span, e))?;
        Ok(json_to_vibe(&json!({ "committed": count, "total": self.graph.committed.len() })))
    }

    fn aura_validate(&mut self, _node: &Value, shape: &Value, span: Span) -> Result<Value, Diagnostic> {
        let pack_name = match vibe_to_json(shape) {
            JsonValue::String(s) => s,
            JsonValue::Object(m) => m
                .get("pack")
                .or_else(|| m.get("shapes"))
                .and_then(JsonValue::as_str)
                .unwrap_or("all")
                .to_string(),
            _ => "all".to_string(),
        };
        let pack = ConformancePack::from_name(&pack_name)
            .map_err(|e| Diagnostic::new(DiagCode::E300, span, e.to_string()))?;
        let rep = evaluate_session("aura_validate", &mut self.graph, pack)
            .map_err(|e| Diagnostic::new(DiagCode::E300, span, e.to_string()))?;
        let val = serde_json::to_value(&rep)
            .map_err(|e| Diagnostic::new(DiagCode::E300, span, e.to_string()))?;
        Ok(json_to_vibe(&val))
    }

    fn pulse_publish(&mut self, topic: &str, payload: &Value, _span: Span) -> Result<Value, Diagnostic> {
        let res = self.graph.publish_pulse(topic, vibe_to_json(payload));
        Ok(json_to_vibe(&res))
    }

    fn capability_resolve(&mut self, id: &str, _span: Span) -> Result<Value, Diagnostic> {
        let found = AUDIT_CAPABILITIES.iter().any(|(c, _)| *c == id);
        let mut rec = BTreeMap::new();
        rec.insert("id".into(), Value::String(id.into()));
        rec.insert("vibe_bound".into(), Value::Bool(found));
        rec.insert("host".into(), Value::String("synth-audit".into()));
        Ok(Value::Record(rec))
    }

    fn capability_invoke(&mut self, id: &str, args: &Value, span: Span) -> Result<Value, Diagnostic> {
        if Instant::now() > self.deadline {
            let err = format!("synth-audit wall-clock timeout exceeded before '{id}'");
            let failure = StructuredFailure::new("timeout", err.clone(), None);
            self.record_step(id, false, json!({ "error": err }));
            self.structured_failure = Some(failure);
            return Err(Diagnostic::new(DiagCode::E300, span, err));
        }
        let json_args = vibe_to_json(args);
        match self.invoke_inner(id, &json_args) {
            Ok(res) => {
                self.record_step(id, true, res.clone());
                Ok(json_to_vibe(&res))
            }
            Err(err) => {
                // Bind fail-fast strictly to the target page handle referenced by this call.
                let failure = json_args
                    .get("page")
                    .and_then(JsonValue::as_str)
                    .and_then(|pid| {
                        let p = self.pages.get(pid)?;
                        let policy = self.page_policies.get(pid)?;
                        check_fail_fast(p.telemetry(), policy)
                    })
                    .unwrap_or_else(|| StructuredFailure::new(id, err.clone(), None));
                self.record_step(
                    id,
                    false,
                    serde_json::to_value(&failure).unwrap_or_else(|_| json!({ "error": err })),
                );
                self.structured_failure = Some(failure);
                Err(Diagnostic::new(DiagCode::E300, span, err))
            }
        }
    }
}

pub fn vibe_to_json(v: &Value) -> JsonValue {
    match v {
        Value::Null => JsonValue::Null,
        Value::Bool(b) => JsonValue::Bool(*b),
        Value::I64(n) => json!(*n),
        Value::U64(n) => json!(*n),
        Value::F64(f) => json!(*f),
        Value::String(s) | Value::Iri(s) | Value::Blank(s) | Value::Var(s) => JsonValue::String(s.clone()),
        Value::Prefixed(pair) => JsonValue::String(format!("{}:{}", pair.0, pair.1)),
        Value::List(xs) => JsonValue::Array(xs.iter().map(vibe_to_json).collect()),
        Value::Record(map) => {
            let mut out = serde_json::Map::new();
            for (k, val) in map {
                out.insert(k.clone(), vibe_to_json(val));
            }
            JsonValue::Object(out)
        }
        other => JsonValue::String(format!("{other}")),
    }
}

pub fn json_to_vibe(j: &JsonValue) -> Value {
    match j {
        JsonValue::Null => Value::Null,
        JsonValue::Bool(b) => Value::Bool(*b),
        JsonValue::Number(n) => {
            if let Some(i) = n.as_i64() {
                Value::I64(i)
            } else if let Some(u) = n.as_u64() {
                Value::U64(u)
            } else {
                Value::F64(n.as_f64().unwrap_or(0.0))
            }
        }
        JsonValue::String(s) => Value::String(s.clone()),
        JsonValue::Array(arr) => Value::List(arr.iter().map(json_to_vibe).collect()),
        JsonValue::Object(map) => {
            let mut out = BTreeMap::new();
            for (k, v) in map {
                out.insert(k.clone(), json_to_vibe(v));
            }
            Value::Record(out)
        }
    }
}

fn parse_button(s: Option<&str>) -> MouseButton {
    match s.unwrap_or("left").to_ascii_lowercase().as_str() {
        "right" => MouseButton::Right,
        "middle" => MouseButton::Middle,
        _ => MouseButton::Left,
    }
}

fn req_str(v: &JsonValue, key: &str) -> Result<String, String> {
    v.get(key)
        .and_then(JsonValue::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("missing string field '{key}'"))
}

fn opt_str(v: &JsonValue, key: &str) -> Option<String> {
    v.get(key).and_then(JsonValue::as_str).map(str::to_string)
}

fn opt_bool(v: &JsonValue, key: &str) -> Option<bool> {
    v.get(key).and_then(JsonValue::as_bool)
}

fn opt_u64(v: &JsonValue, key: &str) -> Option<u64> {
    v.get(key).and_then(|x| {
        x.as_u64().or_else(|| x.as_i64().and_then(|i| (i >= 0).then_some(i as u64)))
    })
}

fn req_u64(v: &JsonValue, key: &str) -> Result<u64, String> {
    opt_u64(v, key).ok_or_else(|| format!("missing integer field '{key}'"))
}

fn opt_f64(v: &JsonValue, key: &str) -> Option<f64> {
    v.get(key).and_then(JsonValue::as_f64)
}

fn opt_finite_f64(v: &JsonValue, key: &str) -> Result<Option<f64>, String> {
    match v.get(key) {
        None => Ok(None),
        Some(val) => {
            let n = val
                .as_f64()
                .ok_or_else(|| format!("field '{key}' must be a finite number"))?;
            if !n.is_finite() {
                return Err(format!("field '{key}' must be a finite number, got {n}"));
            }
            Ok(Some(n))
        }
    }
}

fn req_f64(v: &JsonValue, key: &str) -> Result<f64, String> {
    opt_f64(v, key).ok_or_else(|| format!("missing numeric field '{key}'"))
}

fn opt_string_vec(v: &JsonValue, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(JsonValue::as_array)
        .map(|arr| arr.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_path_blocks_traversal_escape() {
        let sandbox = std::env::temp_dir().join(format!("synth-audit-sbx-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&sandbox);
        std::fs::create_dir_all(&sandbox).unwrap();
        let host = AuditVibeHost::with_config(
            &sandbox,
            AuditHostConfig {
                allowed_roots: vec![sandbox.clone()],
                ..Default::default()
            },
        );
        assert!(host.resolve_path("ok/file.txt").is_ok());
        assert!(host.resolve_path("../../etc/passwd").is_err());
        assert!(host.resolve_path("C:\\Windows\\System32\\cmd.exe").is_err());
        let _ = std::fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn spawn_denied_by_default_and_assert_eq_requires_both_args() {
        let mut host = AuditVibeHost::new(std::env::temp_dir());
        assert!(host
            .invoke_inner(
                "audit.server.spawn",
                &json!({ "program": "cmd.exe", "ready_url": "http://127.0.0.1:1" })
            )
            .is_err());
        assert!(host.invoke_inner("audit.assert.eq", &json!({})).is_err());
        assert!(host.invoke_inner("audit.assert.eq", &json!({ "left": 1 })).is_err());
        assert!(host.invoke_inner("audit.assert.ne", &json!({})).is_err());
        assert!(host
            .invoke_inner("audit.assert.eq", &json!({ "left": 42, "right": 42 }))
            .is_ok());
    }

    #[test]
    fn preflight_assert_valid_defaults_true_and_lru_evicts() {
        let dir = std::env::temp_dir().join(format!("synth-audit-pf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let bad = dir.join("bad.hmc");
        std::fs::write(&bad, b"NOPE").unwrap();
        let mut host = AuditVibeHost::with_config(
            &dir,
            AuditHostConfig {
                allowed_roots: vec![dir.clone()],
                max_screenshots: 2,
                ..Default::default()
            },
        );
        assert!(host
            .invoke_inner("audit.preflight.inspect", &json!({ "path": bad.to_string_lossy() }))
            .is_err());
        assert!(host
            .invoke_inner(
                "audit.preflight.inspect",
                &json!({ "path": bad.to_string_lossy(), "assert_valid": false })
            )
            .is_ok());
        host.store_screenshot("s1".into(), vec![1]);
        host.store_screenshot("s2".into(), vec![2]);
        host.store_screenshot("s3".into(), vec![3]);
        assert!(!host.screenshots.contains_key("s1"));
        assert!(host.screenshots.contains_key("s2"));
        assert!(host.screenshots.contains_key("s3"));
        let drop_res = host.invoke_inner("audit.screenshot.drop", &json!({ "id": "s2" })).unwrap();
        assert_eq!(drop_res["dropped"], true);
        assert!(!host.screenshots.contains_key("s2"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn soft_assertions_record_without_aborting_and_wall_timeout_fails() {
        let mut host = AuditVibeHost::new(std::env::temp_dir());
        let r1 = host
            .invoke_inner("audit.assert.soft", &json!({ "label": "ok", "value": true }))
            .unwrap();
        let r2 = host
            .invoke_inner("audit.assert.soft", &json!({ "label": "bad", "value": false, "message": "oops" }))
            .unwrap();
        assert_eq!(r1["passed"], true);
        assert_eq!(r2["passed"], false);
        assert_eq!(host.soft_checks.len(), 2);

        let mut expired = AuditVibeHost::with_config(
            std::env::temp_dir(),
            AuditHostConfig {
                wall_timeout: Duration::from_secs(0),
                ..Default::default()
            },
        );
        std::thread::sleep(Duration::from_millis(5));
        assert!(expired
            .capability_invoke("audit.capabilities", &Value::Record(BTreeMap::new()), Span::point(0))
            .is_err());
    }

    #[test]
    fn spawn_allowlist_rejects_bare_basename_spoofing() {
        let dir = std::env::temp_dir().join(format!("synth-audit-spwn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let spoof_dir = dir.join("spoof");
        std::fs::create_dir_all(&spoof_dir).unwrap();
        let full = dir.join("fake_server.exe");
        let spoof = spoof_dir.join("fake_server.exe");
        std::fs::write(&full, b"").unwrap();
        std::fs::write(&spoof, b"").unwrap();
        let mut host = AuditVibeHost::with_config(
            &dir,
            AuditHostConfig {
                allowed_roots: vec![dir.clone()],
                allow_spawn: true,
                spawn_allowlist: vec![full.to_string_lossy().to_string()],
                ..Default::default()
            },
        );
        // Bare basename must not match by filename alone.
        let err_bare = host
            .invoke_inner(
                "audit.server.spawn",
                &json!({ "program": "fake_server.exe", "ready_url": "http://127.0.0.1:1" }),
            )
            .unwrap_err();
        assert!(
            err_bare.contains("failed to resolve") || err_bare.contains("spawn_allowlist"),
            "unexpected bare error: {err_bare}"
        );
        // A different canonical file sharing the same basename must also be rejected.
        let err_spoof = host
            .invoke_inner(
                "audit.server.spawn",
                &json!({ "program": spoof.to_string_lossy(), "ready_url": "http://127.0.0.1:1" }),
            )
            .unwrap_err();
        assert!(err_spoof.contains("spawn_allowlist"), "unexpected spoof error: {err_spoof}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn assert_luminance_bounds_capability_enforces_thresholds() {
        let mut encoder_buf = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut encoder_buf, 8, 8);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            let mut px = vec![0u8; 8 * 8 * 4];
            for chunk in px.chunks_exact_mut(4) {
                chunk.copy_from_slice(&[253, 253, 253, 255]);
            }
            w.write_image_data(&px).unwrap();
        }
        let mut host = AuditVibeHost::new(std::env::temp_dir());
        host.store_screenshot("clip".into(), encoder_buf);
        let err = host
            .invoke_inner(
                "audit.browser.assert_luminance_bounds",
                &json!({ "id": "clip", "max_blown_white_ratio": 0.08, "max_crushed_black_ratio": 0.25 }),
            )
            .unwrap_err();
        assert!(err.contains("blown_white_ratio"), "unexpected err: {err}");
    }

    #[test]
    fn assert_luminance_bounds_supports_path_mode_and_rejects_nan_and_ambiguous_args() {
        let encode_solid = |rgb: [u8; 3]| -> Vec<u8> {
            let mut buf = Vec::new();
            {
                let mut enc = png::Encoder::new(&mut buf, 8, 8);
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                let mut w = enc.write_header().unwrap();
                let mut px = vec![0u8; 8 * 8 * 4];
                for chunk in px.chunks_exact_mut(4) {
                    chunk.copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
                }
                w.write_image_data(&px).unwrap();
            }
            buf
        };

        let dir = std::env::temp_dir().join(format!("synth-audit-luma-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ok_path = dir.join("balanced.png");
        let blown_path = dir.join("blown.png");
        std::fs::write(&ok_path, encode_solid([120, 125, 115])).unwrap();
        std::fs::write(&blown_path, encode_solid([253, 253, 253])).unwrap();

        let mut host = AuditVibeHost::with_config(
            &dir,
            AuditHostConfig {
                allowed_roots: vec![dir.clone()],
                ..Default::default()
            },
        );
        host.store_screenshot("mem".into(), encode_solid([120, 125, 115]));

        // Path mode passes on balanced PNG and fails on blown-white PNG.
        let ok = host
            .invoke_inner(
                "audit.browser.assert_luminance_bounds",
                &json!({ "path": "balanced.png", "min_luma_p50": 40.0 }),
            )
            .expect("balanced PNG via path should pass");
        assert_eq!(ok["passed"], true);

        let err = host
            .invoke_inner(
                "audit.browser.assert_luminance_bounds",
                &json!({ "path": "blown.png", "max_blown_white_ratio": 0.08 }),
            )
            .unwrap_err();
        assert!(err.contains("blown_white_ratio"), "unexpected err: {err}");

        // Reject neither, both, traversal escape, non-numeric, and NaN via capability_invoke.
        assert!(host
            .invoke_inner("audit.browser.assert_luminance_bounds", &json!({}))
            .is_err());
        assert!(host
            .invoke_inner(
                "audit.browser.assert_luminance_bounds",
                &json!({ "id": "mem", "path": "balanced.png" })
            )
            .is_err());
        assert!(host
            .invoke_inner(
                "audit.browser.assert_luminance_bounds",
                &json!({ "path": "../../escape.png" })
            )
            .is_err());
        assert!(host
            .invoke_inner(
                "audit.browser.assert_luminance_bounds",
                &json!({ "path": "balanced.png", "max_blown_white_ratio": "bad" })
            )
            .is_err());

        let mut nan_args = BTreeMap::new();
        nan_args.insert("path".into(), Value::String("balanced.png".into()));
        nan_args.insert("max_blown_white_ratio".into(), Value::F64(f64::NAN));
        let nan_diag = host
            .capability_invoke(
                "audit.browser.assert_luminance_bounds",
                &Value::Record(nan_args),
                Span::point(0),
            )
            .unwrap_err();
        assert!(
            nan_diag.message.contains("finite number"),
            "unexpected nan diag: {}",
            nan_diag.message
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
