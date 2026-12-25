// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::production::{ProducerRegistry, ProductionLimits};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::thread;

pub(super) fn exchange(request: &[u8], body: Vec<u8>, mime: &'static str) -> Vec<u8> {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let want = request.len();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = vec![0u8; want.max(1)];
        let mut read = 0usize;
        while read < want {
            match stream.read(&mut buf[read..]) {
                Ok(0) | Err(_) => break,
                Ok(n) => read += n,
            }
        }
        let header = std::str::from_utf8(&buf[..read]).unwrap_or("");
        let range = header.lines().find_map(|line| {
            let (k, v) = line.split_once(':')?;
            if k.trim().eq_ignore_ascii_case("range") {
                Some(v.trim().to_string())
            } else {
                None
            }
        });
        write_ranged_bytes(stream, mime, &body, range.as_deref()).unwrap();
    });
    let mut client = TcpStream::connect(addr).unwrap();
    client.write_all(request).unwrap();
    let mut resp = Vec::new();
    client.read_to_end(&mut resp).unwrap();
    server.join().unwrap();
    resp
}

pub(super) fn http_split(resp: &[u8]) -> (&str, &[u8]) {
    let pos = resp.windows(4).position(|w| w == b"\r\n\r\n").expect("headers");
    let header = std::str::from_utf8(&resp[..pos]).unwrap();
    (header, &resp[pos + 4..])
}

#[test]
fn ranged_executable_assets_preserve_cross_origin_isolation() {
    for mime in ["text/html; charset=utf-8", "application/javascript", "application/wasm"] {
        for request in [
            b"GET /asset HTTP/1.1\r\n\r\n".as_slice(),
            b"GET /asset HTTP/1.1\r\nRange: bytes=0-3\r\n\r\n".as_slice(),
        ] {
            let response = exchange(request, b"abcdefgh".to_vec(), mime);
            let (headers, _) = http_split(&response);
            assert!(headers.contains("Cross-Origin-Opener-Policy: same-origin"));
            assert!(headers.contains("Cross-Origin-Embedder-Policy: require-corp"));
            assert!(headers.contains("Cross-Origin-Resource-Policy: same-origin"));
        }
    }
}

fn produce_hmc() -> (Vec<u8>, Vec<u8>) {
    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let mut session = registry
        .session("files", vec![], ProductionLimits::default())
        .unwrap();
    session
        .submit(
            r#"let mut asset = { files: [{ key: "slice.txt", kind: "txt", text: "ABCDEFGHIJKLMNOPQRSTUVWXYZ" }] };"#,
            &cancel,
        )
        .unwrap();
    let hmc = session.candidate().unwrap().bundle().to_vec();
    let reader = qualia_core_db::bundle::BundleReader::parse(&hmc).expect("HMC parses");
    let member = reader
        .get("outputs/slice.txt")
        .expect("HMC bag member")
        .to_vec();
    (hmc, member)
}

#[test]
fn range_request_on_produced_hmc_and_bag_member_returns_206_slice() {
    let (hmc, member) = produce_hmc();
    assert!(hmc.len() > 16, "produced HMC must be large enough to slice");
    assert_eq!(member, b"ABCDEFGHIJKLMNOPQRSTUVWXYZ");

    let resp = exchange(
        b"GET /project/file/working/pack.hmc HTTP/1.1\r\nHost: 127.0.0.1\r\nRange: bytes=0-15\r\nConnection: close\r\n\r\n",
        hmc.clone(),
        "application/octet-stream",
    );
    let (header, body) = http_split(&resp);
    assert!(
        header.starts_with("HTTP/1.1 206 Partial Content"),
        "produced HMC Range must be 206, got {header}"
    );
    assert!(header.to_ascii_lowercase().contains("accept-ranges: bytes"));
    assert!(header.contains("Content-Range: bytes 0-15/"));
    assert_eq!(body, &hmc[..16]);

    let resp = exchange(
        b"GET /project/file/working/slice.txt HTTP/1.1\r\nHost: 127.0.0.1\r\nRange: bytes=4-9\r\nConnection: close\r\n\r\n",
        member.clone(),
        "application/octet-stream",
    );
    let (header, body) = http_split(&resp);
    assert!(header.starts_with("HTTP/1.1 206 Partial Content"));
    assert!(header.contains("Content-Range: bytes 4-9/26"));
    assert_eq!(body, b"EFGHIJ");
}

#[test]
fn invalid_range_on_produced_hmc_is_not_200() {
    let (hmc, _) = produce_hmc();
    let total = hmc.len();
    let resp = exchange(
        format!(
            "GET /project/file/working/pack.hmc HTTP/1.1\r\nHost: 127.0.0.1\r\nRange: bytes={}-{}\r\nConnection: close\r\n\r\n",
            total + 8,
            total + 32
        )
        .as_bytes(),
        hmc,
        "application/octet-stream",
    );
    let (header, body) = http_split(&resp);
    assert!(
        !header.starts_with("HTTP/1.1 200"),
        "unsatisfiable Range must not 200, got {header}"
    );
    assert!(header.starts_with("HTTP/1.1 416 Range Not Satisfiable"));
    assert!(header.contains(&format!("Content-Range: bytes */{total}")));
    assert!(header.to_ascii_lowercase().contains("accept-ranges: bytes"));
    assert!(body.is_empty());
}

#[test]
fn malformed_and_suffix_ranges_fail_closed_or_slice() {
    let body = b"0123456789".to_vec();
    let resp = exchange(
        b"GET /project/file/working/file.bin HTTP/1.1\r\nRange: bytes=7-3\r\nConnection: close\r\n\r\n",
        body.clone(),
        "application/octet-stream",
    );
    assert!(http_split(&resp).0.starts_with("HTTP/1.1 416"));

    let resp = exchange(
        b"GET /project/file/working/file.bin HTTP/1.1\r\nRange: bytes=0-1,4-5\r\nConnection: close\r\n\r\n",
        body.clone(),
        "application/octet-stream",
    );
    assert!(http_split(&resp).0.starts_with("HTTP/1.1 416"));

    let resp = exchange(
        b"GET /project/file/working/file.bin HTTP/1.1\r\nRange: bytes=-4\r\nConnection: close\r\n\r\n",
        body,
        "application/octet-stream",
    );
    let (header, slice) = http_split(&resp);
    assert!(header.starts_with("HTTP/1.1 206 Partial Content"));
    assert_eq!(slice, b"6789");

    let resp = exchange(
        b"GET /project/file/working/file.bin HTTP/1.1\r\nRange:    \r\nConnection: close\r\n\r\n",
        b"0123456789".to_vec(),
        "application/octet-stream",
    );
    let (header, slice) = http_split(&resp);
    assert!(
        header.starts_with("HTTP/1.1 416 Range Not Satisfiable"),
        "whitespace-only Range must be 416, got {header}"
    );
    assert!(header.contains("Content-Range: bytes */10"));
    assert!(slice.is_empty());
}

fn range_http_working_dir() -> PathBuf {
    static INIT: OnceLock<PathBuf> = OnceLock::new();
    INIT.get_or_init(|| {
        if crate::project::current().is_none() {
            let path = std::env::temp_dir().join(format!(
                "synth-range-http-{}",
                std::process::id()
            ));
            std::fs::create_dir_all(&path).unwrap();
            crate::project::attach(Some(path)).unwrap();
        }
        crate::project::current()
            .expect("project attached for Range HTTP tests")
            .working
            .clone()
    })
    .clone()
}

fn unique_range_file(ext: &str) -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    format!(
        "range-{}-{}.{ext}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    )
}

fn exchange_handle_connection(file_name: &str, bytes: &[u8], extra_headers: &str) -> Vec<u8> {
    let working = range_http_working_dir();
    std::fs::write(working.join(file_name), bytes).unwrap();
    let request = format!(
        "GET /project/file/working/{file_name} HTTP/1.1\r\nHost: 127.0.0.1\r\n{extra_headers}Connection: close\r\n\r\n"
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        handle_connection(stream).unwrap();
    });
    let mut client = TcpStream::connect(addr).unwrap();
    client.write_all(request.as_bytes()).unwrap();
    let mut resp = Vec::new();
    client.read_to_end(&mut resp).unwrap();
    server.join().unwrap();
    resp
}

#[test]
fn handle_connection_range_on_project_file_is_206_missing_is_200_blank_is_416() {
    let (hmc, _) = produce_hmc();
    let total = hmc.len();
    assert!(total > 16, "produced HMC must be large enough to slice");

    let ranged = exchange_handle_connection(
        &unique_range_file("hmc"),
        &hmc,
        "Range: bytes=0-15\r\n",
    );
    let (header, body) = http_split(&ranged);
    assert!(
        header.starts_with("HTTP/1.1 206 Partial Content"),
        "handle_connection Range must be 206, got {header}"
    );
    assert!(header.to_ascii_lowercase().contains("accept-ranges: bytes"));
    assert!(header.contains(&format!("Content-Range: bytes 0-15/{total}")));
    assert_eq!(body, &hmc[..16]);

    let full = exchange_handle_connection(&unique_range_file("hmc"), &hmc, "");
    let (header, body) = http_split(&full);
    assert!(
        header.starts_with("HTTP/1.1 200 OK"),
        "missing Range through handle_connection must be 200, got {header}"
    );
    assert!(header.to_ascii_lowercase().contains("accept-ranges: bytes"));
    assert_eq!(body, hmc.as_slice());

    let blank = exchange_handle_connection(&unique_range_file("hmc"), &hmc, "Range:    \r\n");
    let (header, body) = http_split(&blank);
    assert!(
        header.starts_with("HTTP/1.1 416 Range Not Satisfiable"),
        "whitespace-only Range through handle_connection must be 416, got {header}"
    );
    assert!(header.contains(&format!("Content-Range: bytes */{total}")));
    assert!(body.is_empty());
}
