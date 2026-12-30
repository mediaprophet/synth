// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Multiplexed native Chrome DevTools Protocol (CDP) WebSocket client.
//!
//! Supports both `ws://` and `wss://` (via `rustls` + `webpki-roots`), runs a
//! dedicated background I/O thread with 1 ms poll wakeups, and buffers outbound
//! frames on `WouldBlock`/`TimedOut` so commands are never silently dropped.

use std::collections::{HashMap, VecDeque};
use std::io::{self, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use serde_json::{json, Value};
use thiserror::Error;
use tungstenite::client::client_with_config;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Message, WebSocket};
use url::Url;

#[derive(Debug, Error)]
pub enum CdpError {
    #[error("invalid CDP WebSocket URL '{0}': {1}")]
    InvalidUrl(String, String),
    #[error("CDP transport error: {0}")]
    Transport(String),
    #[error("CDP connection closed")]
    Closed,
    #[error("CDP command '{method}' timed out after {timeout_ms}ms")]
    Timeout { method: String, timeout_ms: u64 },
    #[error("CDP protocol error for '{method}' ({code}): {message}")]
    Protocol {
        method: String,
        code: i64,
        message: String,
        data: Option<Value>,
    },
}

#[derive(Debug, Clone)]
pub struct CdpEvent {
    pub session_id: Option<String>,
    pub method: String,
    pub params: Value,
}

type EventCallback = Box<dyn Fn(&CdpEvent) + Send + Sync + 'static>;
type ResponseTx = mpsc::Sender<Result<Value, CdpError>>;

struct OutboundMsg {
    payload: String,
    id: Option<u64>,
    method: String,
    reply: Option<ResponseTx>,
}

struct ListenerEntry {
    id: u64,
    callback: Arc<EventCallback>,
}

enum CdpStream {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl CdpStream {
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

impl Read for CdpStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(s) => s.read(buf),
            Self::Tls(s) => s.read(buf),
        }
    }
}

impl Write for CdpStream {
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

fn build_tls_client_config() -> Result<Arc<ClientConfig>, CdpError> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let mut root_store = RootCertStore::empty();
    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let config = ClientConfig::builder()
        .with_root_certificates(root_store)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

pub struct CdpConnection {
    next_id: AtomicU64,
    next_listener_id: AtomicU64,
    tx: mpsc::Sender<OutboundMsg>,
    listeners: Arc<Mutex<Vec<ListenerEntry>>>,
    closed: Arc<AtomicBool>,
    io_thread: Mutex<Option<JoinHandle<()>>>,
}

impl CdpConnection {
    /// Connect to a CDP WebSocket endpoint (`ws://` or `wss://`).
    pub fn connect(ws_url: &str) -> Result<Arc<Self>, CdpError> {
        let parsed = Url::parse(ws_url)
            .map_err(|e| CdpError::InvalidUrl(ws_url.into(), e.to_string()))?;
        let scheme = parsed.scheme();
        if scheme != "ws" && scheme != "wss" {
            return Err(CdpError::InvalidUrl(
                ws_url.into(),
                format!("unsupported scheme '{scheme}' (expected ws or wss)"),
            ));
        }
        let host = parsed
            .host_str()
            .ok_or_else(|| CdpError::InvalidUrl(ws_url.into(), "missing host".into()))?;
        let port = parsed
            .port_or_known_default()
            .ok_or_else(|| CdpError::InvalidUrl(ws_url.into(), "missing port".into()))?;

        let tcp = TcpStream::connect((host, port))
            .map_err(|e| CdpError::Transport(format!("tcp connect {host}:{port}: {e}")))?;
        let _ = tcp.set_nodelay(true);
        tcp.set_read_timeout(Some(Duration::from_secs(10)))
            .map_err(|e| CdpError::Transport(format!("set_read_timeout: {e}")))?;

        let stream = if scheme == "wss" {
            let tls_cfg = build_tls_client_config()?;
            let server_name = ServerName::try_from(host.to_string())
                .map_err(|e| CdpError::InvalidUrl(ws_url.into(), format!("invalid TLS host: {e}")))?;
            let conn = ClientConnection::new(tls_cfg, server_name)
                .map_err(|e| CdpError::Transport(format!("TLS init failed: {e}")))?;
            CdpStream::Tls(Box::new(StreamOwned::new(conn, tcp)))
        } else {
            CdpStream::Plain(tcp)
        };

        let mut config = WebSocketConfig::default();
        config.max_message_size = Some(128 * 1024 * 1024);
        config.max_frame_size = Some(64 * 1024 * 1024);

        let (ws, _resp) = client_with_config(ws_url, stream, Some(config))
            .map_err(|e| CdpError::Transport(format!("ws handshake failed: {e}")))?;

        // Low-latency poll timeout so outbound commands are serviced within ~1 ms.
        ws.get_ref()
            .set_read_timeout(Some(Duration::from_millis(1)))
            .map_err(|e| CdpError::Transport(format!("set_read_timeout(poll): {e}")))?;
        let _ = ws.get_ref().set_write_timeout(Some(Duration::from_millis(50)));

        let (tx, rx) = mpsc::channel::<OutboundMsg>();
        let listeners: Arc<Mutex<Vec<ListenerEntry>>> = Arc::new(Mutex::new(Vec::new()));
        let closed = Arc::new(AtomicBool::new(false));

        let listeners_bg = Arc::clone(&listeners);
        let closed_bg = Arc::clone(&closed);

        let handle = thread::Builder::new()
            .name("synth-audit-cdp".into())
            .spawn(move || io_loop(ws, rx, listeners_bg, closed_bg))
            .map_err(|e| CdpError::Transport(format!("spawn cdp thread: {e}")))?;

        Ok(Arc::new(Self {
            next_id: AtomicU64::new(1),
            next_listener_id: AtomicU64::new(1),
            tx,
            listeners,
            closed,
            io_thread: Mutex::new(Some(handle)),
        }))
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    /// Send a CDP command and wait for its JSON-RPC response.
    pub fn send(
        &self,
        session_id: Option<&str>,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, CdpError> {
        if self.is_closed() {
            return Err(CdpError::Closed);
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut msg = json!({
            "id": id,
            "method": method,
            "params": params,
        });
        if let Some(sid) = session_id {
            msg["sessionId"] = Value::String(sid.to_string());
        }
        let payload = msg.to_string();
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .send(OutboundMsg {
                payload,
                id: Some(id),
                method: method.to_string(),
                reply: Some(reply_tx),
            })
            .map_err(|_| CdpError::Closed)?;

        match reply_rx.recv_timeout(timeout) {
            Ok(res) => res,
            Err(mpsc::RecvTimeoutError::Timeout) => Err(CdpError::Timeout {
                method: method.to_string(),
                timeout_ms: timeout.as_millis() as u64,
            }),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(CdpError::Closed),
        }
    }

    /// Send a CDP command without waiting for a response (safe from event callbacks/shutdown).
    pub fn send_no_wait(
        &self,
        session_id: Option<&str>,
        method: &str,
        params: Value,
    ) -> Result<(), CdpError> {
        if self.is_closed() {
            return Err(CdpError::Closed);
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut msg = json!({
            "id": id,
            "method": method,
            "params": params,
        });
        if let Some(sid) = session_id {
            msg["sessionId"] = Value::String(sid.to_string());
        }
        self.tx
            .send(OutboundMsg {
                payload: msg.to_string(),
                id: None,
                method: method.to_string(),
                reply: None,
            })
            .map_err(|_| CdpError::Closed)
    }

    /// Register a listener invoked for every CDP event.
    ///
    /// Listeners must NOT block on `CdpConnection::send`; submit follow-up CDP
    /// work to a bounded `WorkerPool` instead.
    pub fn add_event_listener(
        &self,
        listener: Box<dyn Fn(&CdpEvent) + Send + Sync + 'static>,
    ) -> u64 {
        let id = self.next_listener_id.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut guard) = self.listeners.lock() {
            guard.push(ListenerEntry {
                id,
                callback: Arc::new(listener),
            });
        }
        id
    }

    pub fn remove_event_listener(&self, id: u64) {
        if let Ok(mut guard) = self.listeners.lock() {
            guard.retain(|e| e.id != id);
        }
    }

    /// Signal the I/O thread to close the WebSocket and join it.
    pub fn shutdown(&self) {
        self.closed.store(true, Ordering::Release);
        let handle = self.io_thread.lock().ok().and_then(|mut g| g.take());
        if let Some(h) = handle {
            let _ = h.join();
        }
    }
}

impl Drop for CdpConnection {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn is_would_block_or_timeout(err: &tungstenite::Error) -> bool {
    match err {
        tungstenite::Error::Io(io_err) => {
            matches!(io_err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
        }
        _ => false,
    }
}

fn io_loop(
    mut ws: WebSocket<CdpStream>,
    rx: mpsc::Receiver<OutboundMsg>,
    listeners: Arc<Mutex<Vec<ListenerEntry>>>,
    closed: Arc<AtomicBool>,
) {
    let mut pending: HashMap<u64, (String, ResponseTx)> = HashMap::new();
    let mut outbound_queue: VecDeque<(Option<u64>, Message)> = VecDeque::new();
    let mut needs_flush = false;

    while !closed.load(Ordering::Acquire) {
        // 1. Move any newly queued commands into the persistent outbound deque.
        while let Ok(out) = rx.try_recv() {
            if let (Some(id), Some(reply)) = (out.id, out.reply) {
                pending.insert(id, (out.method.clone(), reply));
            }
            outbound_queue.push_back((out.id, Message::Text(out.payload.into())));
        }

        // 2. Drain outbound deque without dropping frames on WouldBlock/WriteBufferFull.
        while let Some((id, msg)) = outbound_queue.pop_front() {
            match ws.write(msg) {
                Ok(()) => {
                    needs_flush = true;
                }
                Err(tungstenite::Error::WriteBufferFull(returned_msg)) => {
                    outbound_queue.push_front((id, *returned_msg));
                    needs_flush = true;
                    break;
                }
                Err(err) if is_would_block_or_timeout(&err) => {
                    // Fail closed rather than silently dropping a command or leaving waiters hung.
                    if let Some(id) = id {
                        if let Some((_, reply)) = pending.remove(&id) {
                            let _ = reply.send(Err(CdpError::Transport(format!(
                                "CDP write timed out: {err}"
                            ))));
                        }
                    }
                    closed.store(true, Ordering::Release);
                    break;
                }
                Err(err) => {
                    if let Some(id) = id {
                        if let Some((_, reply)) = pending.remove(&id) {
                            let _ = reply.send(Err(CdpError::Transport(err.to_string())));
                        }
                    }
                    closed.store(true, Ordering::Release);
                    break;
                }
            }
        }
        if needs_flush && !closed.load(Ordering::Acquire) {
            match ws.flush() {
                Ok(()) => needs_flush = false,
                Err(ref err) if is_would_block_or_timeout(err) => {}
                Err(_) => {
                    closed.store(true, Ordering::Release);
                    break;
                }
            }
        }
        if closed.load(Ordering::Acquire) {
            break;
        }

        // 3. Poll for an inbound frame.
        match ws.read() {
            Ok(Message::Text(text)) => {
                let parsed: Value = match serde_json::from_str(&text) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                if let Some(id) = parsed.get("id").and_then(Value::as_u64) {
                    if let Some((method, reply)) = pending.remove(&id) {
                        if let Some(err_obj) = parsed.get("error") {
                            let code = err_obj.get("code").and_then(Value::as_i64).unwrap_or(-1);
                            let message = err_obj
                                .get("message")
                                .and_then(Value::as_str)
                                .unwrap_or("unknown CDP error")
                                .to_string();
                            let data = err_obj.get("data").cloned();
                            let _ = reply.send(Err(CdpError::Protocol {
                                method,
                                code,
                                message,
                                data,
                            }));
                        } else {
                            let result = parsed.get("result").cloned().unwrap_or(Value::Null);
                            let _ = reply.send(Ok(result));
                        }
                    }
                } else if let Some(method) = parsed.get("method").and_then(Value::as_str) {
                    let event = CdpEvent {
                        session_id: parsed
                            .get("sessionId")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        method: method.to_string(),
                        params: parsed.get("params").cloned().unwrap_or(Value::Null),
                    };
                    let callbacks: Vec<Arc<EventCallback>> = listeners
                        .lock()
                        .map(|g| g.iter().map(|e| Arc::clone(&e.callback)).collect())
                        .unwrap_or_default();
                    for cb in callbacks {
                        cb(&event);
                    }
                }
            }
            Ok(Message::Ping(data)) => {
                outbound_queue.push_back((None, Message::Pong(data)));
            }
            Ok(Message::Close(_)) => {
                closed.store(true, Ordering::Release);
                break;
            }
            Ok(_) => {}
            Err(err) => {
                if is_would_block_or_timeout(&err) {
                    continue;
                }
                closed.store(true, Ordering::Release);
                break;
            }
        }
    }

    let _ = ws.close(None);
    for (_, (_, reply)) in pending.drain() {
        let _ = reply.send(Err(CdpError::Closed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use tungstenite::accept;

    #[test]
    fn cdp_rejects_non_ws_schemes() {
        let err = CdpConnection::connect("http://127.0.0.1:9222/foo").err().unwrap();
        assert!(matches!(err, CdpError::InvalidUrl(_, _)));
    }

    #[test]
    fn cdp_loopback_multiplexes_commands_and_events() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let srv = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut ws = accept(stream).unwrap();
            ws.send(Message::Text(
                json!({ "method": "Page.loadEventFired", "params": { "timestamp": 1.0 } })
                    .to_string()
                    .into(),
            ))
            .unwrap();
            for _ in 0..3 {
                if let Ok(Message::Text(txt)) = ws.read() {
                    let v: Value = serde_json::from_str(&txt).unwrap();
                    let id = v["id"].as_u64().unwrap();
                    ws.send(Message::Text(
                        json!({ "id": id, "result": { "echo": v["method"] } })
                            .to_string()
                            .into(),
                    ))
                    .unwrap();
                }
            }
        });

        let cdp = CdpConnection::connect(&format!("ws://127.0.0.1:{port}/devtools/browser/test")).unwrap();
        let saw_event = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&saw_event);
        cdp.add_event_listener(Box::new(move |ev| {
            if ev.method == "Page.loadEventFired" {
                flag.store(true, Ordering::Release);
            }
        }));
        for i in 0..3 {
            let res = cdp
                .send(None, &format!("Test.echo{i}"), json!({}), Duration::from_secs(5))
                .unwrap();
            assert_eq!(res["echo"], format!("Test.echo{i}"));
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while !saw_event.load(Ordering::Acquire) && std::time::Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(saw_event.load(Ordering::Acquire));
        cdp.shutdown();
        let _ = srv.join();
    }
}
