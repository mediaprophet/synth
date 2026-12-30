// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Ephemeral port allocation, managed external server processes, and a
//! built-in HTTP/1.1 static file server with strict HTTP 206 byte-range
//! slicing, 416 rejection, OPTIONS preflight, and COOP/COEP/CORP isolation.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, ErrorKind, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};

use crate::browser::http::HttpClient;

/// Reserve an unused ephemeral TCP port on `127.0.0.1`.
pub fn reserve_ephemeral_port() -> Result<u16> {
    let listener = TcpListener::bind("127.0.0.1:0").context("bind ephemeral port")?;
    let port = listener.local_addr()?.port();
    drop(listener);
    Ok(port)
}

/// Probe whether `url` answers with an HTTP status `< 500` using `HEAD`
/// (falling back to `GET` only when the server returns `405 Method Not Allowed`).
pub fn probe_http_ok(url: &str, timeout: Duration) -> bool {
    let client = HttpClient::new();
    match client.request("HEAD", url, &[], None, timeout) {
        Ok(r) if r.status == 405 => client
            .request("GET", url, &[], None, timeout)
            .map(|g| g.status < 500)
            .unwrap_or(false),
        Ok(r) => r.status < 500,
        Err(_) => false,
    }
}

/// Poll `url` until it returns HTTP `< 500` or `timeout` elapses.
pub fn wait_for_http_ready(url: &str, timeout: Duration) -> Result<()> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if probe_http_ok(url, Duration::from_secs(1)) {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    bail!("timed out waiting for HTTP server ready at {url}");
}

/// A managed external server subprocess with captured stderr and graceful shutdown.
pub struct ManagedServer {
    child: Child,
    stderr_tail: Arc<Mutex<String>>,
    stopped: bool,
}

impl ManagedServer {
    pub fn spawn(
        program: &str,
        args: &[String],
        cwd: Option<&Path>,
        env: &BTreeMap<String, String>,
        ready_url: &str,
        timeout: Duration,
    ) -> Result<Self> {
        let mut cmd = Command::new(program);
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }
        for (k, v) in env {
            cmd.env(k, v);
        }

        let mut child = cmd
            .spawn()
            .with_context(|| format!("failed to spawn server '{program}'"))?;
        let stderr_tail = Arc::new(Mutex::new(String::new()));
        if let Some(stderr) = child.stderr.take() {
            let tail_clone = Arc::clone(&stderr_tail);
            thread::Builder::new()
                .name("audit-server-stderr".into())
                .spawn(move || {
                    let reader = BufReader::new(stderr);
                    for line in reader.lines().map_while(Result::ok) {
                        if let Ok(mut buf) = tail_clone.lock() {
                            buf.push_str(&line);
                            buf.push('\n');
                            if buf.len() > 16_000 {
                                let mut drain = buf.len() - 16_000;
                                while drain < buf.len() && !buf.is_char_boundary(drain) {
                                    drain += 1;
                                }
                                buf.drain(..drain);
                            }
                        }
                    }
                })
                .ok();
        }

        let mut srv = Self {
            child,
            stderr_tail,
            stopped: false,
        };
        if let Err(err) = wait_for_http_ready(ready_url, timeout) {
            let tail = srv.stderr_tail();
            srv.stop();
            if tail.is_empty() {
                return Err(err);
            }
            bail!("{err}\n[server stderr]:\n{tail}");
        }
        Ok(srv)
    }

    pub fn stderr_tail(&self) -> String {
        self.stderr_tail
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    pub fn stop(&mut self) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for ManagedServer {
    fn drop(&mut self) {
        self.stop();
    }
}

#[derive(Debug, Clone)]
pub struct StaticServerOptions {
    pub port: u16,
    pub coep_coop_corp: bool,
    pub extra_headers: BTreeMap<String, String>,
    pub cors_allow_origin: Option<String>,
    pub mirror_faults: bool,
    pub mirror_latency_ms: u64,
    pub mirror_hop_limit: u32,
    pub mounts: Vec<(String, PathBuf)>,
}

impl Default for StaticServerOptions {
    fn default() -> Self {
        Self {
            port: 0,
            coep_coop_corp: true,
            extra_headers: BTreeMap::new(),
            cors_allow_origin: Some("*".into()),
            mirror_faults: false,
            mirror_latency_ms: 0,
            mirror_hop_limit: 3,
            mounts: Vec::new(),
        }
    }
}

/// Built-in static HTTP/1.1 file server with Range (`206`/`416`) and COEP/COOP/CORP headers.
pub struct StaticFileServer {
    port: u16,
    shutdown: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl StaticFileServer {
    pub fn start(root_dir: impl AsRef<Path>, opts: StaticServerOptions) -> Result<Self> {
        let root = std::fs::canonicalize(root_dir.as_ref())
            .with_context(|| format!("invalid static server root {}", root_dir.as_ref().display()))?;
        if let Some(origin) = &opts.cors_allow_origin {
            if origin.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
                bail!("CRLF or NUL injection rejected in cors_allow_origin");
            }
        }
        for (k, v) in &opts.extra_headers {
            if k.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0)
                || v.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0)
            {
                bail!("CRLF or NUL injection rejected in static server extra_headers");
            }
        }
    let mut opts = opts;
        let mut norm_mounts = Vec::with_capacity(opts.mounts.len());
        for (prefix, dir) in &opts.mounts {
            let trimmed = prefix.trim().trim_matches('/');
            if trimmed.is_empty() {
                bail!("invalid empty static server mount prefix '{prefix}'");
            }
            let canon_dir = std::fs::canonicalize(dir)
                .with_context(|| format!("invalid static server mount dir {}", dir.display()))?;
            norm_mounts.push((format!("{trimmed}/"), canon_dir));
        }
        norm_mounts.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
        opts.mounts = norm_mounts;
        let listener = TcpListener::bind(("127.0.0.1", opts.port))
            .with_context(|| format!("bind static server on 127.0.0.1:{}", opts.port))?;
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;

        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_bg = Arc::clone(&shutdown);
        let opts = Arc::new(opts);

        let handle = thread::Builder::new()
            .name("audit-static-server".into())
            .spawn(move || {
                let mut pool = crate::browser::pool::WorkerPool::new("synth-audit-http", 16, 128);
                while !shutdown_bg.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let root_c = root.clone();
                            let opts_c = Arc::clone(&opts);
                            let _ = pool.try_execute(move || {
                                let _ = handle_connection(stream, &root_c, &opts_c);
                            });
                        }
                        Err(err) if err.kind() == ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(10));
                        }
                        Err(_) => {
                            thread::sleep(Duration::from_millis(20));
                        }
                    }
                }
                pool.shutdown();
            })
            .context("spawn static server thread")?;

        Ok(Self {
            port,
            shutdown,
            handle: Some(handle),
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn stop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for StaticFileServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn mime_type_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("js" | "mjs" | "cjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json" | "jsonld") => "application/json; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("ktx2") => "image/ktx2",
        Some("exr") => "image/x-exr",
        Some("glb") => "model/gltf-binary",
        Some("gltf") => "model/gltf+json",
        Some("mp4") => "video/mp4",
        Some("ogg") => "audio/ogg",
        Some("opus") => "audio/opus",
        Some("woff2") => "font/woff2",
        Some("xml" | "owl") => "application/xml; charset=utf-8",
        Some("rdf") => "application/rdf+xml; charset=utf-8",
        Some("cborld") => "application/ld+cbor",
        Some("shex") => "text/shex; charset=utf-8",
        Some("ico") => "image/x-icon",
        Some("txt" | "md" | "vibe") => "text/plain; charset=utf-8",
        Some("ttl" | "n3" | "nq") => "text/turtle; charset=utf-8",
        Some("yaml" | "yml") => "application/yaml; charset=utf-8",
        Some("q42" | "hmc" | "10d" | "m64" | "emf" | "p64" | "qac" | "qap" | "qar" | "pmtiles" | "bin") => {
            "application/octet-stream"
        }
        _ => "application/octet-stream",
    }
}

/// Strict HTTP `Range: bytes=start-end` parser (ASCII digits only).
pub fn parse_byte_range(header: &str, total_len: u64) -> Option<(u64, u64)> {
    let spec = header.trim().strip_prefix("bytes=")?;
    if spec.contains(',') {
        return None;
    }
    let (start_s, end_s) = spec.split_once('-')?;
    if total_len == 0 {
        return None;
    }
    if start_s.is_empty() {
        // Suffix byte range: bytes=-N
        if end_s.is_empty() || !end_s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let suffix: u64 = end_s.parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = total_len.saturating_sub(suffix);
        return Some((start, total_len - 1));
    }
    if !start_s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let start: u64 = start_s.parse().ok()?;
    if start >= total_len {
        return None;
    }
    if end_s.is_empty() {
        return Some((start, total_len - 1));
    }
    if !end_s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let end: u64 = end_s.parse().ok()?;
    if end < start {
        return None;
    }
    Some((start, end.min(total_len - 1)))
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn write_common_headers(out: &mut String, opts: &StaticServerOptions) {
    out.push_str("Accept-Ranges: bytes\r\n");
    if let Some(origin) = &opts.cors_allow_origin {
        out.push_str("Access-Control-Allow-Origin: ");
        out.push_str(origin);
        out.push_str("\r\n");
    }
    if opts.coep_coop_corp {
        out.push_str("Cross-Origin-Opener-Policy: same-origin\r\n");
        out.push_str("Cross-Origin-Embedder-Policy: require-corp\r\n");
        out.push_str("Cross-Origin-Resource-Policy: cross-origin\r\n");
    }
    for (k, v) in &opts.extra_headers {
        out.push_str(k);
        out.push_str(": ");
        out.push_str(v);
        out.push_str("\r\n");
    }
    out.push_str("Connection: close\r\n");
}

fn etag_for_meta(meta: &std::fs::Metadata) -> String {
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("\"{:x}-{:x}\"", meta.len(), mtime)
}

fn handle_connection(
    stream: TcpStream,
    root: &Path,
    opts: &StaticServerOptions,
) -> Result<()> {
    const MAX_REQ_LINE_BYTES: usize = 8 * 1024;
    const MAX_HEADER_BYTES: usize = 64 * 1024;
    const MAX_HEADERS: usize = 128;

    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let mut write_stream = stream.try_clone()?;
    let mut reader = BufReader::new(stream);

    let mut req_line = String::new();
    if (&mut reader)
        .take((MAX_REQ_LINE_BYTES + 1) as u64)
        .read_line(&mut req_line)?
        == 0
    {
        return Ok(());
    }
    if req_line.len() > MAX_REQ_LINE_BYTES {
        let mut resp = "HTTP/1.1 414 URI Too Long\r\nContent-Length: 0\r\n".to_string();
        write_common_headers(&mut resp, opts);
        resp.push_str("\r\n");
        write_stream.write_all(resp.as_bytes())?;
        return Ok(());
    }
    let trimmed = req_line.trim_end_matches(['\r', '\n']);
    let mut parts = trimmed.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_ascii_uppercase();
    let raw_target = parts.next().unwrap_or("/");

    let mut headers = BTreeMap::new();
    let mut total_hdr_bytes = 0usize;
    loop {
        let mut line = String::new();
        let rem = (MAX_HEADER_BYTES.saturating_sub(total_hdr_bytes) + 1) as u64;
        let n = (&mut reader).take(rem).read_line(&mut line)?;
        if n == 0 {
            break;
        }
        total_hdr_bytes += n;
        if total_hdr_bytes > MAX_HEADER_BYTES || headers.len() >= MAX_HEADERS {
            let mut resp = "HTTP/1.1 431 Request Header Fields Too Large\r\nContent-Length: 0\r\n".to_string();
            write_common_headers(&mut resp, opts);
            resp.push_str("\r\n");
            write_stream.write_all(resp.as_bytes())?;
            return Ok(());
        }
        let l = line.trim_end_matches(['\r', '\n']);
        if l.is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    if method == "OPTIONS" {
        let mut resp = "HTTP/1.1 204 No Content\r\n".to_string();
        resp.push_str("Access-Control-Allow-Methods: GET, HEAD, OPTIONS\r\n");
        resp.push_str("Access-Control-Allow-Headers: Range, Content-Type, X-Webizen-Mirror-Hops\r\n");
        write_common_headers(&mut resp, opts);
        resp.push_str("\r\n");
        write_stream.write_all(resp.as_bytes())?;
        return Ok(());
    }

    if method != "GET" && method != "HEAD" {
        let mut resp = "HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\n".to_string();
        write_common_headers(&mut resp, opts);
        resp.push_str("\r\n");
        write_stream.write_all(resp.as_bytes())?;
        return Ok(());
    }

    let path_only = raw_target.split('?').next().unwrap_or("/");
    let decoded = percent_decode(path_only);
    let mut rel = decoded.trim_start_matches('/');
    let mut mirror_tag: Option<&'static str> = None;
    let mut tamper_first_byte = false;

    if opts.mirror_faults {
        if let Some(hops_s) = headers.get("x-webizen-mirror-hops") {
            if let Ok(hops) = hops_s.trim().parse::<u32>() {
                if hops > opts.mirror_hop_limit {
                    let mut resp = "HTTP/1.1 508 Loop Detected\r\nX-Webizen-Mirror: hop-cap\r\nContent-Length: 0\r\n".to_string();
                    write_common_headers(&mut resp, opts);
                    resp.push_str("\r\n");
                    write_stream.write_all(resp.as_bytes())?;
                    return Ok(());
                }
            }
        }
        if opts.mirror_latency_ms > 0 {
            thread::sleep(Duration::from_millis(opts.mirror_latency_ms));
        }
        if rel.starts_with("mirror/primary/") {
            let mut resp = "HTTP/1.1 503 Service Unavailable\r\nX-Webizen-Mirror: primary-fault\r\nContent-Length: 0\r\n".to_string();
            write_common_headers(&mut resp, opts);
            resp.push_str("\r\n");
            write_stream.write_all(resp.as_bytes())?;
            return Ok(());
        } else if let Some(rest) = rel.strip_prefix("mirror/secondary/") {
            rel = rest;
            mirror_tag = Some("secondary-ok");
        } else if let Some(rest) = rel.strip_prefix("mirror/tampered/") {
            rel = rest;
            mirror_tag = Some("tampered");
            tamper_first_byte = true;
        }
    }

    let mut active_root = root;
    let mut sub_rel = rel;
    for (prefix, mount_dir) in &opts.mounts {
        if let Some(rest) = rel.strip_prefix(prefix.as_str()) {
            active_root = mount_dir.as_path();
            sub_rel = rest;
            break;
        } else if rel == prefix.trim_end_matches('/') {
            active_root = mount_dir.as_path();
            sub_rel = "";
            break;
        }
    }

    let mut candidate: PathBuf = active_root.to_path_buf();
    if !sub_rel.is_empty() {
        candidate.push(sub_rel);
    }
    if candidate.is_dir() {
        candidate.push("index.html");
    }

    let canonical = match std::fs::canonicalize(&candidate) {
        Ok(p) if p.starts_with(active_root) && p.is_file() => p,
        _ => {
            let body = b"Not Found";
            let mut resp = format!(
                "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n",
                body.len()
            );
            write_common_headers(&mut resp, opts);
            resp.push_str("\r\n");
            write_stream.write_all(resp.as_bytes())?;
            if method == "GET" {
                write_stream.write_all(body)?;
            }
            return Ok(());
        }
    };

    let meta = std::fs::metadata(&canonical)?;
    let total_len = meta.len();
    let etag = etag_for_meta(&meta);
    let content_type = mime_type_for_path(&canonical);
    let extra_mirror = mirror_tag
        .map(|t| format!("X-Webizen-Mirror: {t}\r\n"))
        .unwrap_or_default();

    if headers
        .get("if-none-match")
        .map(|v| v.trim() == etag || v.trim() == "*")
        .unwrap_or(false)
    {
        let mut resp = format!("HTTP/1.1 304 Not Modified\r\nETag: {etag}\r\n{extra_mirror}");
        write_common_headers(&mut resp, opts);
        resp.push_str("\r\n");
        write_stream.write_all(resp.as_bytes())?;
        return Ok(());
    }

    let if_range_ok = headers
        .get("if-range")
        .map(|v| v.trim() == etag)
        .unwrap_or(true);

    if if_range_ok {
        if let Some(range_hdr) = headers.get("range") {
            let Some((start, end)) = parse_byte_range(range_hdr, total_len) else {
                let mut resp = format!(
                    "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total_len}\r\nETag: {etag}\r\n{extra_mirror}Content-Length: 0\r\n"
                );
                write_common_headers(&mut resp, opts);
                resp.push_str("\r\n");
                write_stream.write_all(resp.as_bytes())?;
                return Ok(());
            };
            let len = end - start + 1;
            let mut resp = format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Type: {content_type}\r\nETag: {etag}\r\n{extra_mirror}Content-Range: bytes {start}-{end}/{total_len}\r\nContent-Length: {len}\r\n"
            );
            write_common_headers(&mut resp, opts);
            resp.push_str("\r\n");
            write_stream.write_all(resp.as_bytes())?;
            if method == "GET" {
                let mut file = std::fs::File::open(&canonical)?;
                file.seek(SeekFrom::Start(start))?;
                let mut remaining = len;
                let mut buf = [0u8; 64 * 1024];
                let mut first_chunk = true;
                while remaining > 0 {
                    let to_read = (remaining as usize).min(buf.len());
                    let n = file.read(&mut buf[..to_read])?;
                    if n == 0 {
                        break;
                    }
                    if first_chunk && tamper_first_byte {
                        buf[0] ^= 0xFF;
                    }
                    first_chunk = false;
                    write_stream.write_all(&buf[..n])?;
                    remaining -= n as u64;
                }
            }
            return Ok(());
        }
    }

    let mut resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nETag: {etag}\r\n{extra_mirror}Content-Length: {total_len}\r\n"
    );
    write_common_headers(&mut resp, opts);
    resp.push_str("\r\n");
    write_stream.write_all(resp.as_bytes())?;
    if method == "GET" {
        let mut file = std::fs::File::open(&canonical)?;
        let mut buf = [0u8; 64 * 1024];
        let mut first_chunk = true;
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            if first_chunk && tamper_first_byte {
                buf[0] ^= 0xFF;
            }
            first_chunk = false;
            write_stream.write_all(&buf[..n])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_range_parsing_is_strict() {
        assert_eq!(parse_byte_range("bytes=0-63", 1024), Some((0, 63)));
        assert_eq!(parse_byte_range("bytes=100-", 1024), Some((100, 1023)));
        assert_eq!(parse_byte_range("bytes=-16", 1024), Some((1008, 1023)));
        assert_eq!(parse_byte_range("bytes=0-10foo", 1024), None);
        assert_eq!(parse_byte_range("bytes=0x10-32", 1024), None);
        assert_eq!(parse_byte_range("bytes=-16foo", 1024), None);
        assert_eq!(parse_byte_range("bytes=2000-2010", 1024), None);
        assert_eq!(parse_byte_range("bytes=50-40", 1024), None);
    }

    #[test]
    fn static_server_serves_200_204_206_416_and_coep() {
        let dir = std::env::temp_dir().join(format!("synth-audit-srv-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let payload = b"0123456789abcdef0123456789ABCDEF";
        std::fs::write(dir.join("data.bin"), payload).unwrap();

        let mut srv = StaticFileServer::start(&dir, StaticServerOptions::default()).unwrap();
        let base = srv.base_url();
        let client = HttpClient::new();

        let get_res = client.get(&format!("{base}/data.bin")).unwrap();
        assert_eq!(get_res.status, 200);
        assert_eq!(get_res.body, payload);
        assert_eq!(get_res.header("accept-ranges"), Some("bytes"));
        assert_eq!(get_res.header("cross-origin-embedder-policy"), Some("require-corp"));
        assert_eq!(get_res.header("cross-origin-opener-policy"), Some("same-origin"));
        assert_eq!(get_res.header("cross-origin-resource-policy"), Some("cross-origin"));

        let head_res = client.head(&format!("{base}/data.bin")).unwrap();
        assert_eq!(head_res.status, 200);
        assert!(head_res.body.is_empty());
        assert_eq!(head_res.header("content-length"), Some("32"));

        let opt_res = client.options(&format!("{base}/data.bin")).unwrap();
        assert_eq!(opt_res.status, 204);
        assert_eq!(opt_res.header("access-control-allow-origin"), Some("*"));

        let rng_res = client
            .get_with_headers(&format!("{base}/data.bin"), &[("Range", "bytes=4-11")])
            .unwrap();
        assert_eq!(rng_res.status, 206);
        assert_eq!(rng_res.header("content-range"), Some("bytes 4-11/32"));
        assert_eq!(&rng_res.body, b"456789ab");

        let bad_res = client
            .get_with_headers(&format!("{base}/data.bin"), &[("Range", "bytes=0-10foo")])
            .unwrap();
        assert_eq!(bad_res.status, 416);

        let oob_res = client
            .get_with_headers(&format!("{base}/data.bin"), &[("Range", "bytes=100-200")])
            .unwrap();
        assert_eq!(oob_res.status, 416);

        let missing = client.get(&format!("{base}/nope.bin")).unwrap();
        assert_eq!(missing.status, 404);

        let etag = get_res.header("etag").expect("expected etag").to_string();
        let not_mod = client
            .get_with_headers(&format!("{base}/data.bin"), &[("If-None-Match", &etag)])
            .unwrap();
        assert_eq!(not_mod.status, 304);
        assert!(probe_http_ok(&format!("{base}/data.bin"), Duration::from_secs(2)));

        srv.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn static_server_mirror_fault_simulator_handles_503_failover_tamper_and_hop_cap() {
        let dir = std::env::temp_dir().join(format!("synth-audit-mirror-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let payload = b"ABCDEFGHIJKLMNOP";
        std::fs::write(dir.join("tile.bin"), payload).unwrap();

        let opts = StaticServerOptions {
            mirror_faults: true,
            mirror_hop_limit: 2,
            ..Default::default()
        };
        let mut srv = StaticFileServer::start(&dir, opts).unwrap();
        let base = srv.base_url();
        let client = HttpClient::new();

        let pri = client.get(&format!("{base}/mirror/primary/tile.bin")).unwrap();
        assert_eq!(pri.status, 503);
        assert_eq!(pri.header("x-webizen-mirror"), Some("primary-fault"));

        let sec = client
            .get_with_headers(&format!("{base}/mirror/secondary/tile.bin"), &[("Range", "bytes=0-3")])
            .unwrap();
        assert_eq!(sec.status, 206);
        assert_eq!(sec.header("x-webizen-mirror"), Some("secondary-ok"));
        assert_eq!(&sec.body, b"ABCD");

        let tam = client.get(&format!("{base}/mirror/tampered/tile.bin")).unwrap();
        assert_eq!(tam.status, 200);
        assert_eq!(tam.header("x-webizen-mirror"), Some("tampered"));
        assert_eq!(tam.body[0], payload[0] ^ 0xFF);
        assert_eq!(&tam.body[1..], &payload[1..]);

        let loop_res = client
            .get_with_headers(&format!("{base}/mirror/secondary/tile.bin"), &[("X-Webizen-Mirror-Hops", "5")])
            .unwrap();
        assert_eq!(loop_res.status, 508);

        srv.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn static_server_mounts_serve_subpaths_and_block_traversal() {
        let base_dir = std::env::temp_dir().join(format!("synth-audit-mnt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base_dir);
        let site = base_dir.join("site");
        let data = base_dir.join("data");
        std::fs::create_dir_all(&site).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(site.join("index.html"), b"<html>ok</html>").unwrap();
        std::fs::write(data.join("hello.txt"), b"mounted").unwrap();
        std::fs::write(base_dir.join("secret.txt"), b"nope").unwrap();

        let opts = StaticServerOptions {
            mounts: vec![("/data/".into(), data.clone())],
            ..Default::default()
        };
        let mut srv = StaticFileServer::start(&site, opts).unwrap();
        let base = srv.base_url();
        let client = HttpClient::new();

        let idx = client.get(&format!("{base}/")).unwrap();
        assert_eq!(idx.status, 200);
        assert_eq!(&idx.body, b"<html>ok</html>");

        let mnt = client.get(&format!("{base}/data/hello.txt")).unwrap();
        assert_eq!(mnt.status, 200);
        assert_eq!(&mnt.body, b"mounted");

        let esc = client.get(&format!("{base}/data/../secret.txt")).unwrap();
        assert_eq!(esc.status, 404);

        srv.stop();
        let _ = std::fs::remove_dir_all(&base_dir);
    }

    #[test]
    fn static_server_serves_large_multi_megabyte_file_without_truncation() {
        let dir = std::env::temp_dir().join(format!("synth-audit-big-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let big: Vec<u8> = (0..(2 * 1024 * 1024)).map(|i| (i % 251) as u8).collect();
        std::fs::write(dir.join("big.wasm"), &big).unwrap();

        let mut srv = StaticFileServer::start(&dir, StaticServerOptions::default()).unwrap();
        let base = srv.base_url();
        let client = HttpClient::new();
        let resp = client.get(&format!("{base}/big.wasm")).unwrap();
        assert_eq!(resp.status, 200);
        assert_eq!(resp.body.len(), big.len());
        assert_eq!(resp.body, big);

        srv.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
