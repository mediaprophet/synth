// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Pure-Rust HTTP/HTTPS client (`rustls` + `webpki-roots`) with CRLF injection
//! protection, redirect following, gzip/deflate/zstd decompression, multi-value
//! header preservation, bounded body limits, and streaming downloads.

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use flate2::read::{GzDecoder, ZlibDecoder};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use serde::de::DeserializeOwned;
use serde::Serialize;
use sha2::{Digest, Sha256};
use url::Url;

pub const DEFAULT_MAX_BODY_BYTES: usize = 64 * 1024 * 1024;
pub const DEFAULT_MAX_REDIRECTS: usize = 5;

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub status_text: String,
    pub headers: BTreeMap<String, String>,
    pub raw_headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }

    /// Return all values for `name` (case-insensitive), preserving duplicates like `Set-Cookie`.
    pub fn headers_all(&self, name: &str) -> Vec<&str> {
        let want = name.to_ascii_lowercase();
        self.raw_headers
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case(&want))
            .map(|(_, v)| v.as_str())
            .collect()
    }

    pub fn text(&self) -> Result<String> {
        String::from_utf8(self.body.clone()).context("response body is not valid UTF-8")
    }

    pub fn json<T: DeserializeOwned>(&self) -> Result<T> {
        serde_json::from_slice(&self.body).context("failed to parse JSON response body")
    }

    pub fn sha256(&self) -> String {
        let mut h = Sha256::new();
        h.update(&self.body);
        format!("{:x}", h.finalize())
    }
}

#[derive(Debug, Clone)]
pub struct HttpRequestOptions {
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    pub timeout: Duration,
    pub follow_redirects: usize,
    pub max_body_bytes: usize,
}

impl Default for HttpRequestOptions {
    fn default() -> Self {
        Self {
            headers: Vec::new(),
            body: None,
            timeout: Duration::from_secs(30),
            follow_redirects: DEFAULT_MAX_REDIRECTS,
            max_body_bytes: DEFAULT_MAX_BODY_BYTES,
        }
    }
}

enum HttpStream {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Read for HttpStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(s) => s.read(buf),
            Self::Tls(s) => s.read(buf),
        }
    }
}

impl Write for HttpStream {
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

fn validate_no_crlf(label: &str, value: &str) -> Result<()> {
    if value.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
        bail!("CRLF or NUL injection rejected in HTTP {label}");
    }
    Ok(())
}

fn build_tls_config() -> Result<Arc<ClientConfig>> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let mut root_store = RootCertStore::empty();
    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let cfg = ClientConfig::builder()
        .with_root_certificates(root_store)
        .with_no_client_auth();
    Ok(Arc::new(cfg))
}

fn connect_stream(parsed: &Url, timeout: Duration) -> Result<(HttpStream, String, u16)> {
    let scheme = parsed.scheme();
    if scheme != "http" && scheme != "https" {
        bail!("synth-audit HttpClient supports http:// and https:// only (got '{scheme}')");
    }
    let host = parsed
        .host_str()
        .with_context(|| format!("URL missing host: '{parsed}'"))?
        .to_string();
    let default_port = if scheme == "https" { 443 } else { 80 };
    let port = parsed.port_or_known_default().unwrap_or(default_port);

    let mut addr = format!("{host}:{port}");
    if host.contains(':') && !host.starts_with('[') {
        addr = format!("[{host}]:{port}");
    }
    let tcp = TcpStream::connect(&addr)
        .with_context(|| format!("HTTP connect failed to {addr}"))?;
    tcp.set_read_timeout(Some(timeout))?;
    tcp.set_write_timeout(Some(timeout))?;

    let stream = if scheme == "https" {
        let cfg = build_tls_config()?;
        let server_name = ServerName::try_from(host.clone())
            .map_err(|e| anyhow::anyhow!("invalid TLS server name '{host}': {e}"))?;
        let conn = ClientConnection::new(cfg, server_name).context("TLS client init failed")?;
        HttpStream::Tls(Box::new(StreamOwned::new(conn, tcp)))
    } else {
        HttpStream::Plain(tcp)
    };
    Ok((stream, host, port))
}

fn send_request_raw(
    method: &str,
    parsed: &Url,
    default_headers: &BTreeMap<String, String>,
    req_headers: &[(String, String)],
    body: Option<&[u8]>,
    timeout: Duration,
) -> Result<(u16, String, BTreeMap<String, String>, Vec<(String, String)>, BufReader<HttpStream>)> {
    let method_upper = method.to_ascii_uppercase();
    validate_no_crlf("method", &method_upper)?;

    let (mut stream, host, port) = connect_stream(parsed, timeout)?;
    let mut target = parsed.path().to_string();
    if target.is_empty() {
        target.push('/');
    }
    if let Some(q) = parsed.query() {
        target.push('?');
        target.push_str(q);
    }
    validate_no_crlf("request-target", &target)?;

    let mut merged: BTreeMap<String, String> = BTreeMap::new();
    for (k, v) in default_headers {
        validate_no_crlf("header name", k)?;
        validate_no_crlf("header value", v)?;
        merged.insert(k.to_ascii_lowercase(), v.clone());
    }
    for (k, v) in req_headers {
        validate_no_crlf("header name", k)?;
        validate_no_crlf("header value", v)?;
        merged.insert(k.to_ascii_lowercase(), v.clone());
    }
    if !merged.contains_key("host") {
        let default_port = if parsed.scheme() == "https" { 443 } else { 80 };
        let host_hdr = if port == default_port {
            host
        } else {
            format!("{host}:{port}")
        };
        merged.insert("host".to_string(), host_hdr);
    }
    merged.insert("connection".to_string(), "close".to_string());
    if let Some(b) = body {
        merged.insert("content-length".to_string(), b.len().to_string());
    }

    let mut req = format!("{method_upper} {target} HTTP/1.1\r\n");
    for (k, v) in &merged {
        req.push_str(k);
        req.push_str(": ");
        req.push_str(v);
        req.push_str("\r\n");
    }
    req.push_str("\r\n");

    stream.write_all(req.as_bytes())?;
    if let Some(b) = body {
        stream.write_all(b)?;
    }
    stream.flush()?;

    const MAX_STATUS_LINE_BYTES: u64 = 16 * 1024;
    let mut reader = BufReader::new(stream);
    let mut status_line = String::new();
    let n = reader
        .by_ref()
        .take(MAX_STATUS_LINE_BYTES + 1)
        .read_line(&mut status_line)?;
    if n == 0 {
        bail!("empty HTTP response from {parsed}");
    }
    if n as u64 > MAX_STATUS_LINE_BYTES {
        bail!("HTTP status line exceeded {MAX_STATUS_LINE_BYTES}B limit");
    }
    let trimmed = status_line.trim_end_matches(['\r', '\n']);
    let mut parts = trimmed.splitn(3, ' ');
    let _http_ver = parts.next().unwrap_or("HTTP/1.1");
    let status: u16 = parts
        .next()
        .unwrap_or("0")
        .parse()
        .with_context(|| format!("invalid HTTP status line '{trimmed}'"))?;
    let status_text = parts.next().unwrap_or("").to_string();

    let mut headers = BTreeMap::new();
    let mut raw_headers = Vec::new();
    let mut header_bytes = 0usize;
    loop {
        let mut line = String::new();
        let read = reader.by_ref().take(64 * 1024 + 1).read_line(&mut line)?;
        if read == 0 {
            break;
        }
        if read > 64 * 1024 {
            bail!("HTTP response header line exceeded 64 KiB limit");
        }
        header_bytes = header_bytes.saturating_add(read);
        if header_bytes > 256 * 1024 {
            bail!("HTTP response headers exceeded 256 KiB limit");
        }
        let l = line.trim_end_matches(['\r', '\n']);
        if l.is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().to_string();
            headers.insert(key.clone(), val.clone());
            raw_headers.push((key, val));
        }
    }

    Ok((status, status_text, headers, raw_headers, reader))
}

fn read_bounded_to_end<R: Read>(mut reader: R, max_bytes: usize) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        if out.len().saturating_add(n) > max_bytes {
            bail!("HTTP response body exceeded max_body_bytes ({max_bytes})");
        }
        out.extend_from_slice(&buf[..n]);
    }
    Ok(out)
}

fn read_chunked_body_bounded<R: BufRead>(reader: &mut R, max_bytes: usize) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let mut size_line = String::new();
        if reader.read_line(&mut size_line)? == 0 {
            break;
        }
        let hex = size_line.trim().split(';').next().unwrap_or("").trim();
        if hex.is_empty() {
            continue;
        }
        let size = usize::from_str_radix(hex, 16)
            .with_context(|| format!("invalid chunk size '{hex}'"))?;
        if size == 0 {
            let mut trailer = String::new();
            while reader.read_line(&mut trailer)? > 0 {
                if trailer.trim().is_empty() {
                    break;
                }
                trailer.clear();
            }
            break;
        }
        let new_len = out
            .len()
            .checked_add(size)
            .ok_or_else(|| anyhow::anyhow!("chunked body size overflow"))?;
        if new_len > max_bytes {
            bail!("HTTP chunked body exceeded max_body_bytes ({max_bytes})");
        }
        let mut chunk = read_bounded_to_end(reader.by_ref().take(size as u64), size)?;
        if chunk.len() != size {
            bail!("truncated HTTP chunked payload");
        }
        out.append(&mut chunk);
        let mut crlf = [0u8; 2];
        reader
            .read_exact(&mut crlf)
            .context("truncated chunked body CRLF trailer")?;
        if crlf != *b"\r\n" {
            bail!("invalid chunked body CRLF terminator");
        }
    }
    Ok(out)
}

fn maybe_decompress(
    body: Vec<u8>,
    content_encoding: Option<&str>,
    max_bytes: usize,
) -> Result<Vec<u8>> {
    let Some(enc) = content_encoding else {
        return Ok(body);
    };
    let e = enc.trim().to_ascii_lowercase();
    match e.as_str() {
        "" | "identity" => Ok(body),
        "gzip" | "x-gzip" => {
            let dec = GzDecoder::new(io::Cursor::new(body));
            read_bounded_to_end(dec, max_bytes)
        }
        "deflate" => {
            let dec = ZlibDecoder::new(io::Cursor::new(body));
            read_bounded_to_end(dec, max_bytes)
        }
        "zstd" => {
            let dec = zstd::stream::read::Decoder::new(io::Cursor::new(body))
                .context("init zstd decoder")?;
            read_bounded_to_end(dec, max_bytes)
        }
        _ => Ok(body),
    }
}

#[derive(Debug, Clone)]
pub struct HttpClient {
    pub default_timeout: Duration,
    pub default_headers: BTreeMap<String, String>,
    pub max_body_bytes: usize,
}

impl Default for HttpClient {
    fn default() -> Self {
        Self {
            default_timeout: Duration::from_secs(30),
            default_headers: BTreeMap::new(),
            max_body_bytes: DEFAULT_MAX_BODY_BYTES,
        }
    }
}

impl HttpClient {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, url: &str) -> Result<HttpResponse> {
        self.request("GET", url, &[], None, self.default_timeout)
    }

    pub fn get_with_headers(
        &self,
        url: &str,
        headers: &[(&str, &str)],
    ) -> Result<HttpResponse> {
        self.request("GET", url, headers, None, self.default_timeout)
    }

    pub fn head(&self, url: &str) -> Result<HttpResponse> {
        self.request("HEAD", url, &[], None, self.default_timeout)
    }

    pub fn options(&self, url: &str) -> Result<HttpResponse> {
        self.request("OPTIONS", url, &[], None, self.default_timeout)
    }

    pub fn post_json<T: Serialize>(&self, url: &str, body: &T) -> Result<HttpResponse> {
        let bytes = serde_json::to_vec(body).context("serialize JSON request body")?;
        self.request(
            "POST",
            url,
            &[("Content-Type", "application/json")],
            Some(&bytes),
            self.default_timeout,
        )
    }

    pub fn post_bytes(
        &self,
        url: &str,
        content_type: &str,
        body: &[u8],
    ) -> Result<HttpResponse> {
        self.request(
            "POST",
            url,
            &[("Content-Type", content_type)],
            Some(body),
            self.default_timeout,
        )
    }

    pub fn request(
        &self,
        method: &str,
        raw_url: &str,
        headers: &[(&str, &str)],
        body: Option<&[u8]>,
        timeout: Duration,
    ) -> Result<HttpResponse> {
        let opts = HttpRequestOptions {
            headers: headers
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect(),
            body: body.map(|b| b.to_vec()),
            timeout,
            follow_redirects: DEFAULT_MAX_REDIRECTS,
            max_body_bytes: self.max_body_bytes,
        };
        self.request_with_options(method, raw_url, &opts)
    }

    pub fn request_with_options(
        &self,
        method: &str,
        raw_url: &str,
        opts: &HttpRequestOptions,
    ) -> Result<HttpResponse> {
        let mut cur_url = Url::parse(raw_url).with_context(|| format!("invalid URL '{raw_url}'"))?;
        let mut cur_method = method.to_ascii_uppercase();
        let mut cur_body = opts.body.clone();
        let mut redirects_left = opts.follow_redirects;

        let mut cur_headers = opts.headers.clone();
        loop {
            let (status, status_text, headers, raw_headers, mut reader) = send_request_raw(
                &cur_method,
                &cur_url,
                &self.default_headers,
                &cur_headers,
                cur_body.as_deref(),
                opts.timeout,
            )?;

            if matches!(status, 301 | 302 | 303 | 307 | 308) && redirects_left > 0 {
                if let Some(loc) = headers.get("location") {
                    let next_url = cur_url
                        .join(loc)
                        .with_context(|| format!("invalid redirect Location '{loc}'"))?;
                    if cur_url.scheme() == "https" && next_url.scheme() == "http" {
                        bail!("refusing insecure HTTPS->HTTP redirect downgrade to '{next_url}'");
                    }
                    if next_url.origin() != cur_url.origin() {
                        cur_headers.retain(|(k, _)| {
                            let kl = k.to_ascii_lowercase();
                            !matches!(kl.as_str(), "authorization" | "cookie" | "proxy-authorization" | "host")
                        });
                    }
                    cur_url = next_url;
                    if status == 303 || ((status == 301 || status == 302) && cur_method == "POST") {
                        cur_method = "GET".to_string();
                        cur_body = None;
                    }
                    redirects_left -= 1;
                    continue;
                }
            }

            let raw_body = if cur_method == "HEAD"
                || status == 204
                || status == 304
                || (100..200).contains(&status)
            {
                Vec::new()
            } else if headers
                .get("transfer-encoding")
                .map(|v| v.to_ascii_lowercase().contains("chunked"))
                .unwrap_or(false)
            {
                read_chunked_body_bounded(&mut reader, opts.max_body_bytes)?
            } else if let Some(len_str) = headers.get("content-length") {
                let len: usize = len_str
                    .parse()
                    .with_context(|| format!("invalid Content-Length '{len_str}'"))?;
                if len > opts.max_body_bytes {
                    bail!(
                        "HTTP Content-Length {len} exceeds max_body_bytes ({})",
                        opts.max_body_bytes
                    );
                }
                let buf = read_bounded_to_end(reader.by_ref().take(len as u64), opts.max_body_bytes)?;
                if buf.len() != len {
                    bail!("truncated HTTP body: expected {len} bytes, got {}", buf.len());
                }
                buf
            } else {
                read_bounded_to_end(&mut reader, opts.max_body_bytes)?
            };

            let body = maybe_decompress(
                raw_body,
                headers.get("content-encoding").map(String::as_str),
                opts.max_body_bytes,
            )?;

            return Ok(HttpResponse {
                status,
                status_text,
                headers,
                raw_headers,
                body,
            });
        }
    }

    /// Stream an HTTP/HTTPS GET response directly into `writer` without buffering the whole body in RAM.
    pub fn download_to_writer<W: Write>(
        &self,
        raw_url: &str,
        headers: &[(&str, &str)],
        writer: &mut W,
        timeout: Duration,
        max_bytes: u64,
    ) -> Result<(u16, u64, String)> {
        let parsed = Url::parse(raw_url).with_context(|| format!("invalid URL '{raw_url}'"))?;
        let req_headers: Vec<(String, String)> = headers
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        let (status, _status_text, resp_headers, _raw, mut reader) = send_request_raw(
            "GET",
            &parsed,
            &self.default_headers,
            &req_headers,
            None,
            timeout,
        )?;
        if let Some(len) = resp_headers
            .get("content-length")
            .and_then(|v| v.parse::<u64>().ok())
        {
            if len > max_bytes {
                bail!("download Content-Length {len} exceeds max_bytes ({max_bytes})");
            }
        }
        let mut hasher = Sha256::new();
        let mut written = 0u64;
        let mut buf = [0u8; 64 * 1024];
        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            written = written.saturating_add(n as u64);
            if written > max_bytes {
                bail!("download stream exceeded max_bytes ({max_bytes})");
            }
            hasher.update(&buf[..n]);
            writer.write_all(&buf[..n])?;
        }
        writer.flush()?;
        Ok((status, written, format!("{:x}", hasher.finalize())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn rejects_crlf_injection_in_headers_and_method() {
        let client = HttpClient::new();
        assert!(client
            .request("GET", "http://127.0.0.1:1/", &[("X-Bad", "ok\r\nEvil: 1")], None, Duration::from_secs(1))
            .is_err());
        assert!(client
            .request("GET\r\n", "http://127.0.0.1:1/", &[], None, Duration::from_secs(1))
            .is_err());
    }

    #[test]
    fn preserves_duplicate_set_cookie_and_follows_redirect() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let srv = thread::spawn(move || {
            for i in 0..2 {
                let (mut s, _) = listener.accept().unwrap();
                let mut buf = [0u8; 1024];
                let _ = s.read(&mut buf);
                if i == 0 {
                    let resp = "HTTP/1.1 302 Found\r\nLocation: /final\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                    s.write_all(resp.as_bytes()).unwrap();
                } else {
                    let body = b"redirected-ok";
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nSet-Cookie: a=1\r\nSet-Cookie: b=2\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    s.write_all(resp.as_bytes()).unwrap();
                    s.write_all(body).unwrap();
                }
            }
        });
        let resp = HttpClient::new()
            .get(&format!("http://127.0.0.1:{port}/start"))
            .unwrap();
        assert_eq!(resp.status, 200);
        assert_eq!(resp.text().unwrap(), "redirected-ok");
        assert_eq!(resp.headers_all("set-cookie"), vec!["a=1", "b=2"]);
        let _ = srv.join();
    }

    #[test]
    fn decompresses_gzip_and_zstd_and_enforces_max_body_bytes() {
        use flate2::write::GzEncoder;
        use flate2::Compression;

        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        gz.write_all(b"hello gzip world").unwrap();
        let gz_bytes = gz.finish().unwrap();
        assert_eq!(
            maybe_decompress(gz_bytes.clone(), Some("gzip"), 1024).unwrap(),
            b"hello gzip world"
        );
        assert!(maybe_decompress(gz_bytes, Some("gzip"), 4).is_err());

        let zs_bytes = zstd::stream::encode_all(io::Cursor::new(b"hello zstd world"), 1).unwrap();
        assert_eq!(
            maybe_decompress(zs_bytes, Some("zstd"), 1024).unwrap(),
            b"hello zstd world"
        );
    }

    #[test]
    fn rejects_invalid_chunk_crlf_terminator() {
        let mut cur = io::Cursor::new(b"4\r\nabcdXX0\r\n\r\n".to_vec());
        assert!(read_chunked_body_bounded(&mut cur, 1024).is_err());

        let mut ok = io::Cursor::new(b"4\r\nabcd\r\n0\r\n\r\n".to_vec());
        assert_eq!(read_chunked_body_bounded(&mut ok, 1024).unwrap(), b"abcd");
    }

    #[test]
    fn rejects_oversized_content_length_before_allocating() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let srv = thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0u8; 512];
            let _ = s.read(&mut buf);
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 99999999999\r\nConnection: close\r\n\r\n")
                .unwrap();
        });
        let opts = HttpRequestOptions {
            max_body_bytes: 1024,
            ..Default::default()
        };
        assert!(HttpClient::new()
            .request_with_options("GET", &format!("http://127.0.0.1:{port}/huge"), &opts)
            .is_err());
        let _ = srv.join();
    }
}
