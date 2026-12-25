// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use crate::{
    present::render_session_html,
    present_capabilities::FullCapabilitiesSnapshot,
    present_project::render_project_html,
    production::{ProducerRegistry, ProductionLimits},
    project,
    tray_env::{environment_report_json, TRAY_ENVIRONMENT_SOURCE},
};
use qualia_mcp::authoring::AuthoringBackend;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{net::TcpStream, sync::atomic::AtomicBool};

#[cfg(not(target_arch = "wasm32"))]
use super::api_routes::handle_sparql_http;
use super::api_routes::{handle_annotation, serve_project_file};
use super::http::{write_html_coi, write_http_response, write_http_response_with};
use super::qualia_docs::{extra_static_headers, serve_qualia_index, serve_qualia_static};
use super::{production_response, website};

#[derive(Deserialize)]
struct ProduceRequest {
    source: String,
    profile: Option<String>,
    include_html: Option<bool>,
    include_resources: Option<bool>,
    include_package: Option<bool>,
}

#[derive(Deserialize)]
struct McpCallRequest {
    name: String,
    #[serde(default)]
    arguments: Value,
}

fn render_root_studio_html() -> Result<String, String> {
    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let mut session = registry.session("files", vec![], ProductionLimits::default())?;
    session.submit(TRAY_ENVIRONMENT_SOURCE, &cancel)?;
    render_session_html(&session)
}

pub(in crate::web_server) fn handle_produce(body: &[u8]) -> Value {
    let Ok(req) = serde_json::from_slice::<ProduceRequest>(body) else {
        return json!({ "ok": false, "error": "Invalid JSON body for /api/produce" });
    };
    let limits = ProductionLimits::default();
    let cancel = AtomicBool::new(false);
    let registry = ProducerRegistry::with_builtins();
    let mut session = match registry.session(
        req.profile.as_deref().unwrap_or("files"),
        vec![],
        limits.clone(),
    ) {
        Ok(s) => s,
        Err(e) => return json!({ "ok": false, "error": e }),
    };
    if let Err(e) = session.submit(&req.source, &cancel) {
        return json!({ "ok": false, "error": e });
    }
    let Some(candidate) = session.candidate() else {
        return json!({ "ok": false, "error": "No candidate produced" });
    };
    if let Err(e) = registry.reopen(candidate.bundle(), limits, &cancel) {
        return json!({ "ok": false, "error": format!("Strict replay check failed: {e}") });
    }
    let mut cards_html = String::new();
    for (idx, resource) in candidate.outputs().iter().enumerate().filter(|_| req.include_html.unwrap_or(true)) {
        cards_html.push_str(&crate::present::render_resource_card_in_set(
            idx + 1,
            resource,
            candidate.outputs(),
        ));
        cards_html.push('\n');
    }
    let doc_digest = session
        .document_digest()
        .map(|d| {
            d.iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        })
        .unwrap_or_default();
    let mut response = json!({
        "ok": true,
        "package_sha256": candidate.sha256(),
        "package_byte_length": candidate.bundle().len(),
        "strict_replay_verified": true,
        "document_digest": doc_digest,
        "resource_count": candidate.outputs().len(),
    });
    if req.include_html.unwrap_or(true) { response["cards_html"] = json!(cards_html); }
    if req.include_resources.unwrap_or(false) {
        response["resources"] = production_response::resources(candidate.outputs());
    }
    if req.include_package.unwrap_or(false) {
        response["package_base64"] = json!(crate::present::base64_encode(candidate.bundle()));
    }
    response
}

fn handle_mcp_call(body: &[u8]) -> Value {
    let Ok(req) = serde_json::from_slice::<McpCallRequest>(body) else {
        return json!({ "ok": false, "error": "Invalid JSON body for /api/mcp/call" });
    };
    let mut mcp = crate::mcp_full::StandaloneSynthMcp::from_process_env().unwrap_or_default();
    let args = if req.arguments.is_object() {
        req.arguments
    } else {
        json!({})
    };
    match mcp.call(&req.name, args) {
        Ok(res) => json!({ "ok": true, "tool": req.name, "result": res }),
        Err(err) => json!({ "ok": false, "tool": req.name, "error": err }),
    }
}

pub(super) fn route_request(
    stream: TcpStream,
    method: &str,
    raw_path: &str,
    path: &str,
    range_header: Option<&str>,
    content_type: Option<&str>,
    body: &[u8],
) -> Result<(), String> {
    if method == "GET" && website::handles(path) {
        return website::serve(stream, path, range_header);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if method == "GET" && (path == "/operator" || path == "/operator/") {
        return write_html_coi(stream, crate::operator::page_html().as_bytes());
    }
    #[cfg(not(target_arch = "wasm32"))]
    if method == "GET" {
        if let Some(name) = path.strip_prefix("/operator/") {
            if let Some((mime, bytes)) = crate::operator::branding::asset(name) {
                return write_http_response(stream, "200 OK", mime, bytes);
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    if method == "POST" && path == "/api/operator/shutdown" {
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(150));
            std::process::exit(0);
        });
        return write_http_response(
            stream,
            "200 OK",
            "application/json",
            br#"{"ok":true,"stopping":true}"#,
        );
    }
    #[cfg(not(target_arch = "wasm32"))]
    if method == "GET" && path == "/api/workspace" {
        let payload = crate::operator::workspace::status_json();
        let bytes = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
        return write_http_response(stream, "200 OK", "application/json", &bytes);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if method == "POST" && path == "/api/workspace" {
        let payload = match serde_json::from_slice::<crate::operator::workspace::WorkspaceArg>(body)
        {
            Ok(arg) => crate::operator::workspace::dispatch(arg)
                .unwrap_or_else(|error| json!({ "ok": false, "error": error })),
            Err(err) => json!({ "ok": false, "error": format!("Invalid workspace JSON: {err}") }),
        };
        let bytes = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
        return write_http_response(stream, "200 OK", "application/json", &bytes);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if method == "GET" && path == "/api/gpu" {
        let payload = crate::session_admission::detect_runtime_and_gpu_profile(None);
        let bytes = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
        return write_http_response(stream, "200 OK", "application/json", &bytes);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if method == "POST" && path == "/api/gpu" {
        let mut cfg = crate::session_admission::load_gpu_selection_config();
        let payload = match serde_json::from_slice::<Value>(body) {
            Ok(val) => {
                if let Some(p) = val.get("preference").and_then(Value::as_str) {
                    cfg.preference = p.to_owned();
                }
                if let Some(b) = val.get("backend").and_then(Value::as_str) {
                    cfg.backend = b.to_owned();
                }
                if let Some(r) = val.get("reject_igpu").and_then(Value::as_bool) {
                    cfg.reject_igpu = r;
                }
                if val.get("adapter_name_filter").is_some() {
                    cfg.adapter_name_filter = val
                        .get("adapter_name_filter")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned);
                }
                crate::session_admission::save_and_apply_gpu_selection_config(cfg)
                    .unwrap_or_else(|error| json!({ "ok": false, "error": error }))
            }
            Err(err) => json!({ "ok": false, "error": format!("Invalid GPU config JSON: {err}") }),
        };
        let bytes = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
        return write_http_response(stream, "200 OK", "application/json", &bytes);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if method == "GET" && path == "/api/operator" {
        let fetch = raw_path.contains("fetch=1") || raw_path.contains("fetch=true");
        let payload = crate::operator::snapshot_with_fetch(fetch);
        let bytes = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
        return write_http_response(stream, "200 OK", "application/json", &bytes);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if method == "GET" && path == "/api/update" {
        let fetch = raw_path.contains("fetch=1") || raw_path.contains("fetch=true");
        let payload = crate::operator::update_status(fetch);
        let bytes = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
        return write_http_response(stream, "200 OK", "application/json", &bytes);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if method == "POST" && path == "/api/update" {
        let payload = match serde_json::from_slice::<crate::operator::update::UpdateArg>(body) {
            Ok(arg) => crate::operator::update::dispatch(arg)
                .unwrap_or_else(|error| json!({ "ok": false, "error": error })),
            Err(err) => json!({ "ok": false, "error": format!("Invalid update JSON: {err}") }),
        };
        let bytes = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
        return write_http_response(stream, "200 OK", "application/json", &bytes);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if method == "GET" && path == "/api/bookmarks" {
        let payload = crate::operator::bookmarks::dispatch(
            crate::operator::bookmarks::BookmarkArg {
                action: Some("list".into()),
                ..crate::operator::bookmarks::BookmarkArg::default()
            },
        )
        .unwrap_or_else(|error| json!({ "ok": false, "error": error }));
        let bytes = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
        return write_http_response(stream, "200 OK", "application/json", &bytes);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if method == "POST" && path == "/api/bookmarks" {
        let payload = match serde_json::from_slice::<crate::operator::bookmarks::BookmarkArg>(body) {
            Ok(arg) => crate::operator::bookmarks::dispatch(arg)
                .unwrap_or_else(|error| json!({ "ok": false, "error": error })),
            Err(err) => json!({ "ok": false, "error": format!("Invalid bookmark JSON: {err}") }),
        };
        let bytes = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
        return write_http_response(stream, "200 OK", "application/json", &bytes);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if method == "GET" && path == "/api/jobs" {
        let payload = crate::operator::jobs::dispatch(
            crate::operator::jobs::JobArg {
                action: Some("list".into()),
                ..crate::operator::jobs::JobArg::default()
            },
        )
        .unwrap_or_else(|error| json!({ "ok": false, "error": error }));
        let bytes = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
        return write_http_response(stream, "200 OK", "application/json", &bytes);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if (method == "GET" || method == "POST") && (path == "/sparql" || path == "/api/sparql") {
        let payload = handle_sparql_http(method, raw_path, content_type, body);
        let bytes = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
        return write_http_response(
            stream,
            "200 OK",
            "application/sparql-results+json; charset=utf-8",
            &bytes,
        );
    }
    #[cfg(not(target_arch = "wasm32"))]
    if method == "POST" && path == "/api/jobs" {
        let payload = match serde_json::from_slice::<crate::operator::jobs::JobArg>(body) {
            Ok(arg) => crate::operator::jobs::dispatch(arg)
                .unwrap_or_else(|error| json!({ "ok": false, "error": error })),
            Err(err) => json!({ "ok": false, "error": format!("Invalid job JSON: {err}") }),
        };
        let bytes = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
        return write_http_response(stream, "200 OK", "application/json", &bytes);
    }
    match (method, path) {
        ("GET", "/" | "/index.html") => {
            let html = render_root_studio_html()?;
            write_html_coi(stream, html.as_bytes())
        }
        ("GET", "/api/status") => {
            let report = environment_report_json()?;
            let bytes = serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?;
            write_http_response(stream, "200 OK", "application/json", &bytes)
        }
        ("GET", "/api/capabilities") => {
            let snap = FullCapabilitiesSnapshot::collect();
            let payload = json!({
                "mode": snap.mode_label,
                "vault_root": snap.vault_root,
                "discovered_models": snap.discovered_models,
                "categories": snap.categories,
                "morphisms": snap.morphisms,
                "mcp_tool_count": snap.mcp_tools.len(),
                "vibe_sdk": snap.vibe_sdk,
                "living_world": snap.living_world,
                "cosmic_earth": snap.cosmic_earth,
            });
            let bytes = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
            write_http_response(stream, "200 OK", "application/json", &bytes)
        }
        ("POST", "/api/produce") => {
            let res = handle_produce(body);
            let bytes = serde_json::to_vec(&res).map_err(|e| e.to_string())?;
            write_http_response(stream, "200 OK", "application/json", &bytes)
        }
        ("POST", "/api/mcp/call") => {
            let res = handle_mcp_call(body);
            let bytes = serde_json::to_vec(&res).map_err(|e| e.to_string())?;
            write_http_response(stream, "200 OK", "application/json", &bytes)
        }
        ("GET", "/synth/wasm-lite.js") => {
            let mime = "text/javascript; charset=utf-8";
            let extra = extra_static_headers(mime);
            write_http_response_with(
                stream,
                "200 OK",
                mime,
                crate::wasm_lite::WASM_LITE_JS.as_bytes(),
                &extra,
            )
        }
        ("POST", "/api/radiance/compose") => match crate::wasm_lite::compose_png(body) {
            Ok(png) => write_http_response(stream, "200 OK", "image/png", &png),
            Err(err) => {
                let bytes = serde_json::to_vec(&json!({ "ok": false, "error": err }))
                    .map_err(|e| e.to_string())?;
                write_http_response(stream, "200 OK", "application/json", &bytes)
            }
        },
        ("POST", "/api/hmc/bridge") => {
            let res = crate::wasm_lite::bridge_hmc(body);
            let bytes = serde_json::to_vec(&res).map_err(|e| e.to_string())?;
            write_http_response(stream, "200 OK", "application/json", &bytes)
        }
        ("GET", "/project" | "/project/") => {
            let html = render_project_html()?;
            write_html_coi(stream, html.as_bytes())
        }
        ("GET", "/api/project") => {
            let payload = match project::current() {
                Some(p) => p.status_json()?,
                None => json!({ "ok": false, "error": "No project attached. Use synth serve --project DIR" }),
            };
            let bytes = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
            write_http_response(stream, "200 OK", "application/json", &bytes)
        }
        ("GET", "/api/project/annotations") => {
            let payload = match project::current() {
                Some(p) => json!({ "ok": true, "items": p.load_annotations()? }),
                None => json!({ "ok": false, "error": "No project attached" }),
            };
            let bytes = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
            write_http_response(stream, "200 OK", "application/json", &bytes)
        }
        ("POST", "/api/project/annotations") => {
            let res = handle_annotation(body);
            let bytes = serde_json::to_vec(&res).map_err(|e| e.to_string())?;
            write_http_response(stream, "200 OK", "application/json", &bytes)
        }
        _ if method == "GET" && path.starts_with("/project/file/") => {
            serve_project_file(stream, path, range_header)
        }
        ("GET", "/qualia" | "/qualia/" | "/vendor/qualia" | "/vendor/qualia/") => {
            serve_qualia_index(stream)
        }
        _ if method == "GET"
            && (path.starts_with("/qualia/") || path.starts_with("/vendor/qualia/")) =>
        {
            serve_qualia_static(stream, path)
        }
        _ => write_http_response(
            stream,
            "404 Not Found",
            "application/json",
            br#"{"ok":false,"error":"Not found"}"#,
        ),
    }
}
