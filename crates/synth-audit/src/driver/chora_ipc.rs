// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Generic copied-frame, input, and DOM JSON-line IPC client for a sibling
//! browser-engine worker process (strictly generic protocol vocabulary).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::driver::{AuditDriver, DriverCapabilities, DriverKind};
use crate::telemetry_contract::WebizenAuditTelemetry as AuditTelemetry;

const DEFAULT_IPC_TIMEOUT: Duration = Duration::from_secs(30);

/// Capability matrix for [`ChoraIpcDriver`].
pub fn capabilities() -> DriverCapabilities {
    DriverCapabilities {
        supports_navigation: true,
        supports_dom_selectors: true,
        supports_aria_snapshot: true,
        supports_screenshots: true,
        supports_telemetry: false,
        supports_wgsl_validation: false,
        supports_gpu_pass_timings: false,
        supports_aux_buffer_diff: false,
        supports_a11y_audit: false,
        zero_js_eval: true,
    }
}

/// Generic JSON-line request frame sent to the sibling worker process.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IpcRequest {
    pub id: u64,
    pub op: String,
    pub params: Value,
}

/// Generic JSON-line response frame received from the sibling worker process.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IpcResponse {
    pub id: u64,
    pub ok: bool,
    #[serde(default)]
    pub result: Value,
    #[serde(default)]
    pub error: Option<String>,
}

/// JSON-line TCP/IPC client speaking only generic browser-worker operations:
/// `navigate`, `click`, `fill`, `get_text`, `aria_snapshot`, `capture_png`, `close`.
pub struct ChoraIpcDriver {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
    next_id: u64,
    closed: bool,
}

impl ChoraIpcDriver {
    /// Connect to a generic IPC worker listening on `addr` (e.g. `127.0.0.1:9400`).
    pub fn connect(addr: &str) -> Result<Self> {
        Self::connect_with_timeout(addr, DEFAULT_IPC_TIMEOUT)
    }

    /// Connect with explicit read/write socket timeouts.
    pub fn connect_with_timeout(addr: &str, timeout: Duration) -> Result<Self> {
        let stream =
            TcpStream::connect(addr).with_context(|| format!("connect to worker IPC {addr}"))?;
        Self::from_stream(stream, timeout)
    }

    /// Construct a client over an already-connected TCP stream.
    pub fn from_stream(stream: TcpStream, timeout: Duration) -> Result<Self> {
        let _ = stream.set_nodelay(true);
        stream
            .set_read_timeout(Some(timeout))
            .context("set_read_timeout on worker IPC stream")?;
        stream
            .set_write_timeout(Some(timeout))
            .context("set_write_timeout on worker IPC stream")?;
        let writer = stream
            .try_clone()
            .context("clone worker IPC stream for writing")?;
        Ok(Self {
            reader: BufReader::new(stream),
            writer,
            next_id: 1,
            closed: false,
        })
    }

    /// Send a generic JSON-line operation and await the matching response line.
    pub fn call(&mut self, op: &str, params: Value) -> Result<Value> {
        if self.closed {
            bail!("ChoraIpcDriver connection is closed");
        }
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);

        let req = IpcRequest {
            id,
            op: op.to_string(),
            params,
        };
        let mut line = serde_json::to_string(&req).context("serialize worker IPC request")?;
        line.push('\n');
        self.writer
            .write_all(line.as_bytes())
            .with_context(|| format!("write worker IPC op '{op}'"))?;
        self.writer
            .flush()
            .with_context(|| format!("flush worker IPC op '{op}'"))?;

        const MAX_IPC_LINE_BYTES: u64 = 16 * 1024 * 1024;
        let mut resp_line = String::new();
        let read_bytes = self
            .reader
            .by_ref()
            .take(MAX_IPC_LINE_BYTES + 1)
            .read_line(&mut resp_line)
            .with_context(|| format!("read worker IPC response for op '{op}'"))?;
        if read_bytes as u64 > MAX_IPC_LINE_BYTES {
            self.closed = true;
            bail!("worker IPC response exceeded {MAX_IPC_LINE_BYTES}B limit");
        }
        if read_bytes == 0 {
            self.closed = true;
            bail!("worker IPC stream closed while awaiting op '{op}'");
        }
        let resp: IpcResponse = serde_json::from_str(resp_line.trim())
            .with_context(|| format!("decode worker IPC response for op '{op}'"))?;
        if resp.id != id {
            bail!(
                "worker IPC response id mismatch for op '{op}': expected {id}, got {}",
                resp.id
            );
        }
        if !resp.ok {
            let reason = resp
                .error
                .unwrap_or_else(|| "worker reported failure".to_string());
            bail!("worker IPC op '{op}' failed: {reason}");
        }
        Ok(resp.result)
    }
}

impl AuditDriver for ChoraIpcDriver {
    fn kind(&self) -> DriverKind {
        DriverKind::ChoraIpc
    }

    fn capabilities(&self) -> DriverCapabilities {
        capabilities()
    }

    fn navigate(&mut self, url: &str) -> Result<()> {
        self.call("navigate", json!({ "url": url }))?;
        Ok(())
    }

    fn click_selector(&mut self, selector: &str) -> Result<()> {
        self.call("click", json!({ "selector": selector }))?;
        Ok(())
    }

    fn fill_selector(&mut self, selector: &str, value: &str) -> Result<()> {
        self.call("fill", json!({ "selector": selector, "value": value }))?;
        Ok(())
    }

    fn text_of(&mut self, selector: &str) -> Result<String> {
        let result = self.call("get_text", json!({ "selector": selector }))?;
        if let Some(s) = result.as_str() {
            return Ok(s.to_string());
        }
        result
            .get("text")
            .and_then(Value::as_str)
            .map(str::to_string)
            .with_context(|| format!("worker get_text for '{selector}' returned no text field"))
    }

    fn aria_snapshot(&mut self) -> Result<Value> {
        self.call("aria_snapshot", json!({}))
    }

    fn screenshot_png(&mut self) -> Result<Vec<u8>> {
        let result = self.call("capture_png", json!({}))?;
        let b64 = if let Some(s) = result.as_str() {
            s
        } else {
            result
                .get("png_base64")
                .and_then(Value::as_str)
                .context("worker capture_png returned no png_base64 field")?
        };
        BASE64
            .decode(b64)
            .context("decode base64 PNG from worker capture_png")
    }

    fn read_telemetry(&mut self) -> Result<Option<AuditTelemetry>> {
        Ok(None)
    }

    fn close(&mut self) -> Result<()> {
        if self.closed {
            return Ok(());
        }
        let _ = self.call("close", json!({}));
        self.closed = true;
        let _ = self.writer.shutdown(Shutdown::Both);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn worker_ipc_loopback_handles_generic_ops_and_errors() {
        let fake_png = b"\x89PNG\r\n\x1a\nframe".to_vec();
        let fake_png_b64 = BASE64.encode(&fake_png);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let srv = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut writer = stream;
            let mut line = String::new();
            loop {
                line.clear();
                if reader.read_line(&mut line).unwrap() == 0 {
                    break;
                }
                let req: IpcRequest = serde_json::from_str(line.trim()).unwrap();
                let resp = match req.op.as_str() {
                    "navigate" => IpcResponse {
                        id: req.id,
                        ok: true,
                        result: json!({ "url": req.params["url"] }),
                        error: None,
                    },
                    "click" | "fill" => IpcResponse {
                        id: req.id,
                        ok: true,
                        result: json!({}),
                        error: None,
                    },
                    "get_text" => IpcResponse {
                        id: req.id,
                        ok: true,
                        result: json!({ "text": "Hello worker" }),
                        error: None,
                    },
                    "aria_snapshot" => IpcResponse {
                        id: req.id,
                        ok: true,
                        result: json!({ "role": "document", "children": [] }),
                        error: None,
                    },
                    "capture_png" => IpcResponse {
                        id: req.id,
                        ok: true,
                        result: json!({ "png_base64": fake_png_b64 }),
                        error: None,
                    },
                    "fail_demo" => IpcResponse {
                        id: req.id,
                        ok: false,
                        result: Value::Null,
                        error: Some("boom".to_string()),
                    },
                    "close" => {
                        let out = serde_json::to_string(&IpcResponse {
                            id: req.id,
                            ok: true,
                            result: json!({}),
                            error: None,
                        })
                        .unwrap();
                        writeln!(writer, "{out}").unwrap();
                        break;
                    }
                    other => panic!("unexpected op: {other}"),
                };
                let out = serde_json::to_string(&resp).unwrap();
                writeln!(writer, "{out}").unwrap();
                writer.flush().unwrap();
            }
        });

        let mut driver =
            ChoraIpcDriver::connect_with_timeout(&addr.to_string(), Duration::from_secs(5))
                .unwrap();
        assert_eq!(driver.kind(), DriverKind::ChoraIpc);
        driver.navigate("https://example.invalid").unwrap();
        driver.click_selector("#go").unwrap();
        driver.fill_selector("#query", "rust").unwrap();
        assert_eq!(driver.text_of("#out").unwrap(), "Hello worker");
        assert_eq!(driver.aria_snapshot().unwrap()["role"], "document");
        assert_eq!(driver.screenshot_png().unwrap(), fake_png);
        assert!(driver.read_telemetry().unwrap().is_none());
        let err = driver.call("fail_demo", json!({})).unwrap_err();
        assert!(err.to_string().contains("boom"));
        driver.close().unwrap();
        srv.join().unwrap();
    }

    #[test]
    fn worker_ipc_rejects_mismatched_response_id() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let srv = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut writer = stream;
            let mut line = String::new();
            let _ = reader.read_line(&mut line).unwrap();
            let bad = IpcResponse {
                id: 999,
                ok: true,
                result: json!({}),
                error: None,
            };
            writeln!(writer, "{}", serde_json::to_string(&bad).unwrap()).unwrap();
        });

        let mut driver =
            ChoraIpcDriver::connect_with_timeout(&addr.to_string(), Duration::from_secs(5))
                .unwrap();
        let err = driver.navigate("https://example.invalid").unwrap_err();
        assert!(err.to_string().contains("id mismatch"));
        srv.join().unwrap();
    }
}
