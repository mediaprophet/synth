// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! W3C WebDriver BiDi WebSocket JSON-RPC client (`ws://` and `wss://`) using
//! `tungstenite`, `rustls`, and `webpki-roots` (zero JavaScript evaluation).

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use serde_json::{json, Value};
use tungstenite::client::client_with_config;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Message, WebSocket};
use url::Url;

use crate::driver::{AuditDriver, DriverCapabilities, DriverKind};
use crate::telemetry_contract::{
    parse_from_json_str, WebizenAuditTelemetry, TELEMETRY_SCRIPT_ID,
};

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// Capability matrix for [`WebDriverBiDiDriver`].
pub fn capabilities() -> DriverCapabilities {
    DriverCapabilities {
        supports_navigation: true,
        supports_dom_selectors: true,
        supports_aria_snapshot: true,
        supports_screenshots: true,
        supports_telemetry: true,
        supports_wgsl_validation: false,
        supports_gpu_pass_timings: false,
        supports_aux_buffer_diff: false,
        supports_a11y_audit: false,
        zero_js_eval: true,
    }
}

enum BiDiStream {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl BiDiStream {
    fn set_read_timeout(&self, dur: Option<Duration>) -> io::Result<()> {
        match self {
            Self::Plain(s) => s.set_read_timeout(dur),
            Self::Tls(s) => s.sock.set_read_timeout(dur),
        }
    }

    fn set_write_timeout(&self, dur: Option<Duration>) -> io::Result<()> {
        match self {
            Self::Plain(s) => s.set_write_timeout(dur),
            Self::Tls(s) => s.sock.set_write_timeout(dur),
        }
    }
}

impl Read for BiDiStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(s) => s.read(buf),
            Self::Tls(s) => s.read(buf),
        }
    }
}

impl Write for BiDiStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Self::Plain(s) => s.write(buf),
            Self::Tls(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Plain(s) => s.flush(),
            Self::Tls(s) => s.flush(),
        }
    }
}

fn build_tls_client_config() -> Result<Arc<ClientConfig>> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let mut root_store = RootCertStore::empty();
    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let config = ClientConfig::builder()
        .with_root_certificates(root_store)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

/// Synchronous W3C WebDriver BiDi client implementing [`AuditDriver`].
pub struct WebDriverBiDiDriver {
    ws: WebSocket<BiDiStream>,
    next_id: u64,
    session_id: Option<String>,
    context_id: Option<String>,
    closed: bool,
}

impl WebDriverBiDiDriver {
    /// Connect to a `ws://` or `wss://` WebDriver BiDi endpoint and start a session.
    pub fn connect(ws_url: &str) -> Result<Self> {
        Self::connect_with_timeout(ws_url, DEFAULT_TIMEOUT)
    }

    /// Connect with a custom socket timeout and start a session with default capabilities.
    pub fn connect_with_timeout(ws_url: &str, timeout: Duration) -> Result<Self> {
        let mut driver = Self::connect_raw(ws_url, timeout)?;
        let _ = driver.start_session(json!({}))?;
        Ok(driver)
    }

    /// Open the WebSocket transport without automatically invoking `session.new`.
    pub fn connect_raw(ws_url: &str, timeout: Duration) -> Result<Self> {
        let parsed = Url::parse(ws_url)
            .with_context(|| format!("invalid WebDriver BiDi URL '{ws_url}'"))?;
        let scheme = parsed.scheme();
        if scheme != "ws" && scheme != "wss" {
            bail!("unsupported WebDriver BiDi scheme '{scheme}' (expected ws or wss)");
        }
        let host = parsed
            .host_str()
            .with_context(|| format!("missing host in WebDriver BiDi URL '{ws_url}'"))?;
        let port = parsed
            .port_or_known_default()
            .with_context(|| format!("missing port in WebDriver BiDi URL '{ws_url}'"))?;

        let tcp = TcpStream::connect((host, port))
            .with_context(|| format!("tcp connect {host}:{port}"))?;
        let _ = tcp.set_nodelay(true);
        tcp.set_read_timeout(Some(timeout))
            .context("set_read_timeout on BiDi socket")?;
        let _ = tcp.set_write_timeout(Some(timeout));

        let stream = if scheme == "wss" {
            let tls_cfg = build_tls_client_config()?;
            let server_name = ServerName::try_from(host.to_string())
                .map_err(|e| anyhow!("invalid TLS host '{host}': {e}"))?;
            let conn = ClientConnection::new(tls_cfg, server_name)
                .context("initialize TLS connection for BiDi")?;
            BiDiStream::Tls(Box::new(StreamOwned::new(conn, tcp)))
        } else {
            BiDiStream::Plain(tcp)
        };

        let mut config = WebSocketConfig::default();
        config.max_message_size = Some(128 * 1024 * 1024);
        config.max_frame_size = Some(64 * 1024 * 1024);

        let (ws, _resp) = client_with_config(ws_url, stream, Some(config))
            .map_err(|e| anyhow!("WebDriver BiDi handshake failed: {e}"))?;
        let _ = ws.get_ref().set_read_timeout(Some(timeout));
        let _ = ws.get_ref().set_write_timeout(Some(timeout));

        Ok(Self {
            ws,
            next_id: 1,
            session_id: None,
            context_id: None,
            closed: false,
        })
    }

    /// Return the active WebDriver BiDi session id, if started.
    pub fn session_id(&self) -> Option<&str> {
        self.session_id.as_deref()
    }

    /// Return the active browsing context id, if resolved.
    pub fn context_id(&self) -> Option<&str> {
        self.context_id.as_deref()
    }

    /// Explicitly override the active browsing context id.
    pub fn set_context_id(&mut self, context_id: impl Into<String>) {
        self.context_id = Some(context_id.into());
    }

    /// Send a raw WebDriver BiDi command and wait for its matching response frame.
    pub fn send_command(&mut self, method: &str, params: Value) -> Result<Value> {
        if self.closed {
            bail!("WebDriverBiDiDriver connection is closed");
        }
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let payload = json!({
            "id": id,
            "method": method,
            "params": params,
        })
        .to_string();

        self.ws
            .send(Message::Text(payload.into()))
            .map_err(|e| anyhow!("BiDi send '{method}' failed: {e}"))?;

        loop {
            match self.ws.read() {
                Ok(Message::Text(text)) => {
                    let msg: Value = serde_json::from_str(&text)
                        .with_context(|| format!("invalid JSON frame from BiDi server for '{method}'"))?;
                    if msg.get("id").and_then(Value::as_u64) != Some(id) {
                        continue;
                    }
                    if msg.get("type").and_then(Value::as_str) == Some("error") {
                        let code = msg
                            .get("error")
                            .and_then(Value::as_str)
                            .unwrap_or("unknown error");
                        let detail = msg
                            .get("message")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        bail!("BiDi command '{method}' failed ({code}): {detail}");
                    }
                    return Ok(msg.get("result").cloned().unwrap_or(Value::Null));
                }
                Ok(Message::Ping(data)) => {
                    let _ = self.ws.send(Message::Pong(data));
                }
                Ok(Message::Close(_)) => {
                    self.closed = true;
                    bail!("BiDi server closed connection while awaiting '{method}'");
                }
                Ok(_) => continue,
                Err(e) => {
                    self.closed = true;
                    bail!("BiDi read '{method}' failed: {e}");
                }
            }
        }
    }

    /// Call `session.new` and record the resulting session id and initial browsing context.
    pub fn start_session(&mut self, capabilities: Value) -> Result<String> {
        let res = self.send_command("session.new", json!({ "capabilities": capabilities }))?;
        let sid = res
            .get("sessionId")
            .and_then(Value::as_str)
            .context("session.new returned no sessionId")?
            .to_string();
        self.session_id = Some(sid.clone());

        if let Some(ctx) = self.discover_or_create_context()? {
            self.context_id = Some(ctx);
        }
        Ok(sid)
    }

    fn discover_or_create_context(&mut self) -> Result<Option<String>> {
        if let Ok(tree) = self.send_command("browsingContext.getTree", json!({})) {
            if let Some(id) = tree
                .get("contexts")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .and_then(|c| c.get("context"))
                .and_then(Value::as_str)
            {
                return Ok(Some(id.to_string()));
            }
        }
        if let Ok(created) =
            self.send_command("browsingContext.create", json!({ "type": "tab" }))
        {
            if let Some(id) = created.get("context").and_then(Value::as_str) {
                return Ok(Some(id.to_string()));
            }
        }
        Ok(None)
    }

    fn require_context(&self) -> Result<String> {
        self.context_id
            .clone()
            .context("no active WebDriver BiDi browsing context")
    }

    /// Call `browsingContext.locateNodes` using a CSS selector.
    pub fn locate_nodes(&mut self, css_selector: &str) -> Result<Vec<Value>> {
        let ctx = self.require_context()?;
        let res = self.send_command(
            "browsingContext.locateNodes",
            json!({
                "context": ctx,
                "locator": {
                    "type": "css",
                    "value": css_selector,
                },
            }),
        )?;
        Ok(res
            .get("nodes")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }

    /// Call `input.performActions` in the active browsing context.
    pub fn perform_actions(&mut self, actions: Value) -> Result<Value> {
        let ctx = self.require_context()?;
        self.send_command(
            "input.performActions",
            json!({
                "context": ctx,
                "actions": actions,
            }),
        )
    }

    /// Call `session.end` if a session is currently active.
    pub fn end_session(&mut self) -> Result<()> {
        if self.session_id.take().is_some() && !self.closed {
            self.send_command("session.end", json!({}))?;
        }
        self.context_id = None;
        Ok(())
    }
}

fn extract_node_text(node: &Value) -> String {
    let mut out = String::new();
    collect_node_text(node, &mut out);
    out
}

fn collect_node_text(node: &Value, out: &mut String) {
    if let Some(txt) = node.get("text").and_then(Value::as_str) {
        out.push_str(txt);
    }
    let val = node.get("value").unwrap_or(node);
    if let Some(node_val) = val.get("nodeValue").and_then(Value::as_str) {
        out.push_str(node_val);
    }
    if let Some(children) = val.get("children").and_then(Value::as_array) {
        for child in children {
            collect_node_text(child, out);
        }
    }
}

impl AuditDriver for WebDriverBiDiDriver {
    fn kind(&self) -> DriverKind {
        DriverKind::WebDriverBiDi
    }

    fn capabilities(&self) -> DriverCapabilities {
        capabilities()
    }

    fn navigate(&mut self, url: &str) -> Result<()> {
        let ctx = self.require_context()?;
        self.send_command(
            "browsingContext.navigate",
            json!({
                "context": ctx,
                "url": url,
                "wait": "complete",
            }),
        )?;
        Ok(())
    }

    fn click_selector(&mut self, selector: &str) -> Result<()> {
        let nodes = self.locate_nodes(selector)?;
        let first = nodes
            .first()
            .with_context(|| format!("BiDi locateNodes matched no element for '{selector}'"))?;
        let shared_id = first
            .get("sharedId")
            .and_then(Value::as_str)
            .with_context(|| format!("BiDi node for '{selector}' lacks sharedId"))?;
        let actions = json!([
            {
                "type": "pointer",
                "id": "mouse",
                "parameters": { "pointerType": "mouse" },
                "actions": [
                    {
                        "type": "pointerMove",
                        "origin": {
                            "type": "element",
                            "element": { "sharedId": shared_id }
                        },
                        "x": 0,
                        "y": 0
                    },
                    { "type": "pointerDown", "button": 0 },
                    { "type": "pointerUp", "button": 0 }
                ]
            }
        ]);
        self.perform_actions(actions)?;
        Ok(())
    }

    fn fill_selector(&mut self, selector: &str, value: &str) -> Result<()> {
        self.click_selector(selector)?;
        let mut key_actions: Vec<Value> = vec![
            json!({ "type": "keyDown", "value": "\u{E009}" }),
            json!({ "type": "keyDown", "value": "a" }),
            json!({ "type": "keyUp", "value": "a" }),
            json!({ "type": "keyUp", "value": "\u{E009}" }),
            json!({ "type": "keyDown", "value": "\u{E003}" }),
            json!({ "type": "keyUp", "value": "\u{E003}" }),
        ];
        for ch in value.chars() {
            let s = ch.to_string();
            key_actions.push(json!({ "type": "keyDown", "value": s }));
            key_actions.push(json!({ "type": "keyUp", "value": s }));
        }
        let actions = json!([
            {
                "type": "key",
                "id": "keyboard",
                "actions": key_actions,
            }
        ]);
        self.perform_actions(actions)?;
        Ok(())
    }

    fn text_of(&mut self, selector: &str) -> Result<String> {
        let nodes = self.locate_nodes(selector)?;
        let first = nodes
            .first()
            .with_context(|| format!("BiDi locateNodes matched no element for '{selector}'"))?;
        Ok(extract_node_text(first).trim().to_string())
    }

    fn aria_snapshot(&mut self) -> Result<Value> {
        let nodes = self.locate_nodes(
            "[role], button, a, input, select, textarea, h1, h2, h3, [aria-label]",
        )?;
        Ok(json!({ "nodes": nodes }))
    }

    fn screenshot_png(&mut self) -> Result<Vec<u8>> {
        let ctx = self.require_context()?;
        let res = self.send_command(
            "browsingContext.captureScreenshot",
            json!({ "context": ctx }),
        )?;
        let b64 = res
            .get("data")
            .and_then(Value::as_str)
            .context("browsingContext.captureScreenshot returned no image data")?;
        BASE64
            .decode(b64)
            .context("decode base64 PNG from browsingContext.captureScreenshot")
    }

    fn read_telemetry(&mut self) -> Result<Option<WebizenAuditTelemetry>> {
        let selector = format!("script#{TELEMETRY_SCRIPT_ID}");
        let nodes = self.locate_nodes(&selector)?;
        let Some(first) = nodes.first() else {
            return Ok(None);
        };
        let raw = extract_node_text(first);
        if raw.trim().is_empty() {
            return Ok(None);
        }
        parse_from_json_str(&raw).map(Some)
    }

    fn close(&mut self) -> Result<()> {
        let end_res = self.end_session();
        if !self.closed {
            self.closed = true;
            let _ = self.ws.close(None);
        }
        end_res
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;
    use tungstenite::accept;

    use crate::telemetry_contract::{
        FrameTimingHistogram, GpuNegotiationInfo, RenderSceneCounters, TELEMETRY_CONTRACT_SCHEMA,
    };
    use std::collections::BTreeMap;

    #[test]
    fn bidi_rejects_non_ws_schemes() {
        let err = WebDriverBiDiDriver::connect_raw("http://127.0.0.1:4444", Duration::from_secs(1))
            .err()
            .unwrap();
        assert!(err.to_string().contains("unsupported WebDriver BiDi scheme"));
    }

    #[test]
    fn bidi_loopback_mock_exercises_full_command_lifecycle() {
        let sample_telemetry = WebizenAuditTelemetry {
            schema: TELEMETRY_CONTRACT_SCHEMA.to_string(),
            gpu: GpuNegotiationInfo {
                requested_backend: "vulkan".to_string(),
                selected_backend: "vulkan".to_string(),
                adapter_name: "Test Hardware GPU".to_string(),
                vendor: "test".to_string(),
                is_software_fallback: false,
                cross_origin_isolated: true,
            },
            frames: FrameTimingHistogram::from_frame_deltas_ms(&[16.0, 16.0]),
            scene: RenderSceneCounters {
                meshes_uploaded: 5,
                placements_submitted: 10,
                physics_substeps: 1,
                cpu_skinning_fallback: false,
                cpu_uploaded_vertices: 0,
                lru_evictions: 0,
                initial_pull_ratio: 0.1,
                merkle_verified_chunks: 2,
                quarantined_peers: 0,
            },
            camera_position: Some([0.0, 1.0, 2.0]),
            extra: BTreeMap::new(),
        };
        let telemetry_json = serde_json::to_string(&sample_telemetry).unwrap();
        let fake_png = b"\x89PNG\r\n\x1a\nfake".to_vec();
        let fake_png_b64 = BASE64.encode(&fake_png);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let srv = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut ws = accept(stream).unwrap();
            // Send an unsolicited event first to verify filtering.
            ws.send(Message::Text(
                json!({ "type": "event", "method": "log.entryAdded", "params": {} })
                    .to_string()
                    .into(),
            ))
            .unwrap();

            loop {
                let msg = match ws.read() {
                    Ok(Message::Text(txt)) => txt,
                    Ok(Message::Close(_)) | Err(_) => break,
                    _ => continue,
                };
                let req: Value = serde_json::from_str(&msg).unwrap();
                let id = req["id"].as_u64().unwrap();
                let method = req["method"].as_str().unwrap();
                let result = match method {
                    "session.new" => json!({ "sessionId": "bidi-sess-1", "capabilities": {} }),
                    "browsingContext.getTree" => json!({
                        "contexts": [{ "context": "ctx-1", "url": "about:blank" }]
                    }),
                    "browsingContext.navigate" => {
                        assert_eq!(req["params"]["context"], "ctx-1");
                        json!({ "navigation": "nav-1", "url": req["params"]["url"] })
                    }
                    "browsingContext.locateNodes" => {
                        let sel = req["params"]["locator"]["value"].as_str().unwrap();
                        if sel == format!("script#{TELEMETRY_SCRIPT_ID}") {
                            json!({
                                "nodes": [{
                                    "type": "node",
                                    "sharedId": "node-tel",
                                    "value": {
                                        "children": [{
                                            "type": "node",
                                            "value": { "nodeValue": telemetry_json }
                                        }]
                                    }
                                }]
                            })
                        } else {
                            json!({
                                "nodes": [{
                                    "type": "node",
                                    "sharedId": "node-1",
                                    "value": {
                                        "children": [{
                                            "type": "node",
                                            "value": { "nodeValue": "Ready" }
                                        }]
                                    }
                                }]
                            })
                        }
                    }
                    "input.performActions" => json!({}),
                    "browsingContext.captureScreenshot" => json!({ "data": fake_png_b64 }),
                    "session.end" => json!({}),
                    other => {
                        ws.send(Message::Text(
                            json!({ "type": "error", "id": id, "error": "unknown command", "message": other })
                                .to_string()
                                .into(),
                        ))
                        .unwrap();
                        continue;
                    }
                };
                ws.send(Message::Text(
                    json!({ "type": "success", "id": id, "result": result })
                        .to_string()
                        .into(),
                ))
                .unwrap();
                if method == "session.end" {
                    break;
                }
            }
        });

        let mut driver = WebDriverBiDiDriver::connect_with_timeout(
            &format!("ws://127.0.0.1:{port}/session"),
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(driver.session_id(), Some("bidi-sess-1"));
        assert_eq!(driver.context_id(), Some("ctx-1"));
        driver.navigate("https://example.invalid/app").unwrap();
        driver.click_selector("#submit").unwrap();
        driver.fill_selector("#name", "Ada").unwrap();
        assert_eq!(driver.text_of("#status").unwrap(), "Ready");
        assert!(driver.aria_snapshot().unwrap()["nodes"].is_array());
        assert_eq!(driver.screenshot_png().unwrap(), fake_png);
        assert_eq!(driver.read_telemetry().unwrap(), Some(sample_telemetry));
        driver.close().unwrap();
        srv.join().unwrap();
    }
}
