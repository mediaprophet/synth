// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::{
    io::{self, Read, Seek, SeekFrom, Write},
    net::TcpStream,
    path::Path,
};

pub(crate) fn write_http_response(
    stream: TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> Result<(), String> {
    write_http_response_with(stream, status, content_type, body, &[])
}

pub(super) fn write_http_response_with(
    mut stream: TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
    extra_headers: &[(&str, &str)],
) -> Result<(), String> {
    let mut header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: http://127.0.0.1\r\nConnection: close\r\n",
        body.len()
    );
    for (name, value) in extra_headers {
        header.push_str(name);
        header.push_str(": ");
        header.push_str(value);
        header.push_str("\r\n");
    }
    header.push_str("\r\n");
    stream
        .write_all(header.as_bytes())
        .and_then(|_| stream.write_all(body))
        .and_then(|_| stream.flush())
        .map_err(|e| e.to_string())
}

/// Single RFC 7233 `bytes=` range (inclusive start/end). Anything else is unsatisfiable.
fn parse_single_byte_range_u64(header: &str, total: u64) -> Option<(u64, u64)> {
    let spec = header.trim();
    let eq = spec.find('=')?;
    if !spec[..eq].trim().eq_ignore_ascii_case("bytes") {
        return None;
    }
    let rest = spec[eq + 1..].trim();
    if rest.is_empty() || rest.contains(',') {
        return None;
    }
    let (start_s, end_s) = rest.split_once('-')?;
    let start_s = start_s.trim();
    let end_s = end_s.trim();
    if total == 0 {
        return None;
    }
    if start_s.is_empty() {
        let n: u64 = end_s.parse().ok()?;
        if n == 0 {
            return None;
        }
        let start = total.saturating_sub(n);
        return Some((start, total - 1));
    }
    let start: u64 = start_s.parse().ok()?;
    if start >= total {
        return None;
    }
    let end = if end_s.is_empty() {
        total - 1
    } else {
        let end: u64 = end_s.parse().ok()?;
        if end < start {
            return None;
        }
        end.min(total - 1)
    };
    Some((start, end))
}

fn parse_single_byte_range(header: &str, total: usize) -> Option<(usize, usize)> {
    parse_single_byte_range_u64(header, total as u64).map(|(s, e)| (s as usize, e as usize))
}

fn write_http_stream_with(
    mut stream: TcpStream,
    status: &str,
    content_type: &str,
    content_len: u64,
    extra_headers: &[(&str, &str)],
    body: &mut dyn Read,
) -> Result<(), String> {
    let mut header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {content_len}\r\nAccess-Control-Allow-Origin: http://127.0.0.1\r\nConnection: close\r\n",
    );
    for (name, value) in extra_headers {
        header.push_str(name);
        header.push_str(": ");
        header.push_str(value);
        header.push_str("\r\n");
    }
    header.push_str("\r\n");
    stream
        .write_all(header.as_bytes())
        .and_then(|_| io::copy(&mut body.take(content_len), &mut stream).map(|_| ()))
        .and_then(|_| stream.flush())
        .map_err(|e| e.to_string())
}

pub(super) fn write_ranged_file(
    stream: TcpStream,
    content_type: &str,
    path: &Path,
    range_header: Option<&str>,
) -> Result<(), String> {
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let total = file.metadata().map_err(|e| e.to_string())?.len();
    let coi = ["text/html", "application/javascript", "text/javascript", "application/wasm"]
        .iter()
        .any(|mime| content_type.starts_with(mime));
    match range_header {
        None => {
            let mut extra = vec![
                ("Accept-Ranges", "bytes"),
                ("Cross-Origin-Resource-Policy", "same-origin"),
            ];
            if coi {
                extra.push(("Cross-Origin-Opener-Policy", "same-origin"));
                extra.push(("Cross-Origin-Embedder-Policy", "require-corp"));
            }
            write_http_stream_with(stream, "200 OK", content_type, total, &extra, &mut file)
        }
        Some(header) => match parse_single_byte_range_u64(header, total) {
            Some((start, end)) => {
                let len = end - start + 1;
                file.seek(SeekFrom::Start(start)).map_err(|e| e.to_string())?;
                let content_range = format!("bytes {start}-{end}/{total}");
                let mut extra = vec![
                    ("Accept-Ranges", "bytes"),
                    ("Content-Range", content_range.as_str()),
                    ("Cross-Origin-Resource-Policy", "same-origin"),
                ];
                if coi {
                    extra.push(("Cross-Origin-Opener-Policy", "same-origin"));
                    extra.push(("Cross-Origin-Embedder-Policy", "require-corp"));
                }
                write_http_stream_with(
                    stream,
                    "206 Partial Content",
                    content_type,
                    len,
                    &extra,
                    &mut file,
                )
            }
            None => {
                let content_range = format!("bytes */{total}");
                write_http_response_with(
                    stream,
                    "416 Range Not Satisfiable",
                    "application/octet-stream",
                    b"",
                    &[
                        ("Accept-Ranges", "bytes"),
                        ("Content-Range", &content_range),
                    ],
                )
            }
        },
    }
}

pub(crate) fn write_ranged_bytes(
    stream: TcpStream,
    content_type: &str,
    body: &[u8],
    range_header: Option<&str>,
) -> Result<(), String> {
    let total = body.len();
    let coi = ["text/html", "application/javascript", "text/javascript", "application/wasm"]
        .iter().any(|mime| content_type.starts_with(mime));
    // Present Range (including empty/whitespace) is fail-closed 416; only a missing header is 200.
    match range_header {
        None => {
            let mut extra = vec![
                ("Accept-Ranges", "bytes"),
                ("Cross-Origin-Resource-Policy", "same-origin"),
            ];
            if coi {
                extra.push(("Cross-Origin-Opener-Policy", "same-origin"));
                extra.push(("Cross-Origin-Embedder-Policy", "require-corp"));
            }
            write_http_response_with(stream, "200 OK", content_type, body, &extra)
        }
        Some(header) => match parse_single_byte_range(header, total) {
            Some((start, end)) => {
                let content_range = format!("bytes {start}-{end}/{total}");
                let mut extra = vec![
                    ("Accept-Ranges", "bytes"),
                    ("Content-Range", content_range.as_str()),
                    ("Cross-Origin-Resource-Policy", "same-origin"),
                ];
                if coi {
                    extra.push(("Cross-Origin-Opener-Policy", "same-origin"));
                    extra.push(("Cross-Origin-Embedder-Policy", "require-corp"));
                }
                write_http_response_with(
                    stream,
                    "206 Partial Content",
                    content_type,
                    &body[start..=end],
                    &extra,
                )
            }
            None => {
                let content_range = format!("bytes */{total}");
                write_http_response_with(
                    stream,
                    "416 Range Not Satisfiable",
                    "application/octet-stream",
                    b"",
                    &[
                        ("Accept-Ranges", "bytes"),
                        ("Content-Range", &content_range),
                    ],
                )
            }
        },
    }
}

const HTML_COI_HEADERS: &[(&str, &str)] = &[
    ("Cross-Origin-Opener-Policy", "same-origin"),
    ("Cross-Origin-Embedder-Policy", "require-corp"),
    ("Cross-Origin-Resource-Policy", "same-origin"),
];

pub(super) fn write_html_coi(stream: TcpStream, body: &[u8]) -> Result<(), String> {
    write_http_response_with(
        stream,
        "200 OK",
        "text/html; charset=utf-8",
        body,
        HTML_COI_HEADERS,
    )
}

pub(super) fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(value) = u8::from_str_radix(hex, 16) {
                    out.push(value);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
