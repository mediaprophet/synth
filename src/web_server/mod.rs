// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Local HTTP Studio & Capabilities Workbench Server (`http://127.0.0.1:8787`).
//!
//! Explicitly avoids QualiaDB / Webizen Desktop reserved ports (`8080`, `4242`, `9001`).
//! Serves the interactive 5-tab Synth Studio UI (`GET /`) for QualiaDB demo pages,
//! the project workbench (`GET /project`), QualiaPortal WASM (`GET /qualia/` from
//! `C:\\github\\qualiaDB\\docs`), and live JSON endpoints:
//! - `GET /api/status`
//! - `GET /operator` (rules, events, git tags, bookmarks; the Webizen AI Synth tray uses this page)
//! - `GET /api/operator` (`?fetch=1` checks remote git tags; never auto-replaces the exe)
//! - `GET|POST /api/update` (signed GitHub release check / upgrade / verify / apply; never overwrites locked exe)
//! - `GET|POST /api/bookmarks` (semantic RDF/SPARQL bookmarks in `.synth/`; secrets never returned)
//! - `GET|POST /api/jobs` (download / wrap / compile jobs; operator scheduler ticks due jobs)
//! - `GET /api/capabilities`
//! - `POST /api/produce`
//! - `POST /api/mcp/call`
//! - `POST /api/radiance/compose`
//! - `POST /api/hmc/bridge`
//! - `GET /synth/wasm-lite.js`
//! - `GET /qualia` (QualiaPortal docs index; files under `/qualia/`)
//! - `GET /api/project`
//! - `GET|POST /api/project/annotations`

use crate::project;
use std::{
    io::Read,
    net::{SocketAddr, TcpListener, TcpStream},
    process::Command,
    thread,
    time::Duration,
};

mod api_routes;
mod handlers;
mod http;
mod production_response;
mod qualia_docs;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_endpoints;
mod website;

// handlers::handle_produce is pub(in crate::web_server) directly
pub use qualia_docs::{confine_qualia_rel, qualia_docs_root};
pub(super) use qualia_docs::mime_for_qualia;
pub(super) use http::{write_http_response, write_ranged_bytes};
pub use website::configure_website_root;

pub const DEFAULT_STUDIO_PORT: u16 = 8787;
pub const WEBIZEN_RESERVED_PORTS: &[u16] = &[8080, 4242, 9001];

pub fn is_reserved_webizen_port(port: u16) -> bool {
    WEBIZEN_RESERVED_PORTS.contains(&port)
}

pub fn resolve_preferred_port(explicit: Option<u16>) -> Result<u16, String> {
    if let Some(p) = explicit {
        if is_reserved_webizen_port(p) {
            return Err(format!(
                "Port {p} is reserved for QualiaDB / Webizen Desktop (8080, 4242, 9001); use 8787+"
            ));
        }
        return Ok(p);
    }
    if let Ok(raw) = std::env::var("SYNTH_STUDIO_PORT") {
        if let Ok(p) = raw.trim().parse::<u16>() {
            if !is_reserved_webizen_port(p) && p > 0 {
                return Ok(p);
            }
        }
    }
    Ok(DEFAULT_STUDIO_PORT)
}

pub fn bind_studio_listener(preferred: Option<u16>) -> Result<(TcpListener, u16), String> {
    let base = resolve_preferred_port(preferred)?;
    if preferred.is_some() {
        let addr = SocketAddr::from(([127, 0, 0, 1], base));
        let listener = TcpListener::bind(addr)
            .map_err(|e| format!("Failed to bind 127.0.0.1:{base}: {e}"))?;
        let actual = listener.local_addr().map(|a| a.port()).unwrap_or(base);
        return Ok((listener, actual));
    }
    for candidate in base..=base.saturating_add(15) {
        if is_reserved_webizen_port(candidate) {
            continue;
        }
        let addr = SocketAddr::from(([127, 0, 0, 1], candidate));
        if let Ok(listener) = TcpListener::bind(addr) {
            let actual = listener.local_addr().map(|a| a.port()).unwrap_or(candidate);
            return Ok((listener, actual));
        }
    }
    Err(format!(
        "Could not bind any local Synth Studio port in {base}..={}",
        base.saturating_add(15)
    ))
}

pub fn open_in_system_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("cmd").args(["/C", "start", "", url]).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(url).spawn();
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}

/// Spawns the local Synth Studio HTTP server on a background thread (`http://127.0.0.1:8787`)
/// and returns its bound localhost URL.
pub fn spawn_background_server(preferred_port: Option<u16>) -> Result<String, String> {
    let (listener, port) = bind_studio_listener(preferred_port)?;
    const MAX_CONCURRENT_HTTP: usize = 16;
    static IN_FLIGHT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let url = format!("http://127.0.0.1:{port}");
    thread::Builder::new()
        .name("synth-studio-http".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                if IN_FLIGHT.load(std::sync::atomic::Ordering::Relaxed) >= MAX_CONCURRENT_HTTP {
                    let _ = handle_connection(stream);
                    continue;
                }
                IN_FLIGHT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let _ = thread::Builder::new()
                    .name("synth-http-worker".into())
                    .stack_size(2 * 1024 * 1024)
                    .spawn(move || {
                        let _ = handle_connection(stream);
                        IN_FLIGHT.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
                    });
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(url)
}

/// Runs the local Synth Studio HTTP server in the foreground (`synth serve`).
pub fn serve_blocking(preferred_port: Option<u16>, open_browser: bool) -> Result<(), String> {
    let (listener, port) = bind_studio_listener(preferred_port)?;
    let url = format!("http://127.0.0.1:{port}");
    println!("Synth Studio & Capabilities Workbench listening on {url}");
    println!("(Non-conflicting with Webizen Desktop ports 8080 / 4242 / 9001)");
    #[cfg(not(target_arch = "wasm32"))]
    crate::operator::jobs::spawn_scheduler();
    if let Some(project) = project::current() {
        println!(
            "Project workbench: {url}/project  ({})",
            project.name
        );
        if open_browser {
            open_in_system_browser(&format!("{url}/project"));
        }
    } else if open_browser {
        open_in_system_browser(&url);
    }
    for stream in listener.incoming().flatten() {
        let _ = thread::Builder::new()
            .name("synth-http-worker".into())
            .stack_size(16 * 1024 * 1024)
            .spawn(move || {
                let _ = handle_connection(stream);
            });
    }
    Ok(())
}

/// Processes a single HTTP request over `stream` (256 KiB; 16 MiB for wasm-lite compose/bridge).
pub fn handle_connection(mut stream: TcpStream) -> Result<(), String> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    const SMALL_MAX: usize = 256 * 1024;
    let mut buf = Vec::with_capacity(8192);
    let mut chunk = [0u8; 8192];
    let mut header_end = None;
    let mut scan_from = 0usize;
    while buf.len() < SMALL_MAX {
        let want = chunk.len().min(SMALL_MAX - buf.len());
        match stream.read(&mut chunk[..want]) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if let Some(rel) = buf[scan_from..]
                    .windows(4)
                    .position(|w| w == b"\r\n\r\n")
                {
                    header_end = Some(scan_from + rel + 4);
                    break;
                }
                scan_from = buf.len().saturating_sub(3);
            }
            Err(_) => break,
        }
    }
    let mut read_total = buf.len();
    let Some(body_offset) = header_end else {
        return Err("Incomplete HTTP header".into());
    };
    let header_str = std::str::from_utf8(&buf[..body_offset])
        .map_err(|e| e.to_string())?
        .to_owned();
    let first_line = header_str.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_owned();
    let raw_path = parts.next().unwrap_or("/").to_owned();
    let path = raw_path
        .split('?')
        .next()
        .unwrap_or(raw_path.as_str())
        .to_owned();

    let header_value = |name: &str| {
        header_str.lines().find_map(|line| {
            let (k, v) = line.split_once(':')?;
            if k.trim().eq_ignore_ascii_case(name) {
                Some(v.trim().to_string())
            } else {
                None
            }
        })
    };
    let content_len = header_value("content-length")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    let range_header = header_value("range");

    let body_cap = match path.as_str() {
        "/api/radiance/compose" | "/api/hmc/bridge" if method == "POST" => {
            crate::wasm_lite::MAX_BODY_BYTES
        }
        _ => SMALL_MAX.saturating_sub(body_offset),
    };
    if content_len > body_cap {
        return write_http_response(
            stream,
            "200 OK",
            "application/json",
            br#"{"ok":false,"error":"Request body exceeds limit"}"#,
        );
    }
    let needed = body_offset.saturating_add(content_len);
    if needed > buf.len() {
        buf.resize(needed, 0);
    }
    while read_total < needed {
        match stream.read(&mut buf[read_total..needed]) {
            Ok(0) | Err(_) => break,
            Ok(n) => read_total += n,
        }
    }
    let body = &buf[body_offset..read_total.min(needed)];
    let content_type = header_value("content-type");
    handlers::route_request(
        stream,
        &method,
        &raw_path,
        &path,
        range_header.as_deref(),
        content_type.as_deref(),
        body,
    )
}
