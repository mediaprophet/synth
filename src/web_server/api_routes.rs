// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use crate::project::{self, Annotation, AnnotationLink};
use serde::Deserialize;
use serde_json::{json, Value};
use std::net::TcpStream;

use super::http::{percent_decode, write_http_response, write_ranged_file};

#[derive(Deserialize)]
struct AnnotationRequest {
    lane: Option<String>,
    file: String,
    aspect: Option<String>,
    tags: Option<Vec<String>>,
    rating: Option<u8>,
    comment: Option<String>,
    links: Option<Vec<AnnotationLink>>,
    camera_yaw: Option<f32>,
    camera_pitch: Option<f32>,
    camera_distance: Option<f32>,
    time_seconds: Option<f32>,
    frame_index: Option<u32>,
    screen_pin_uv: Option<[f32; 2]>,
}

fn parse_query_params(raw_query: &str) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    for pair in raw_query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let k_dec = percent_decode(&k.replace('+', " "));
        let v_dec = percent_decode(&v.replace('+', " "));
        out.insert(k_dec, v_dec);
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn handle_sparql_http(
    method: &str,
    raw_path: &str,
    content_type: Option<&str>,
    body: &[u8],
) -> Value {
    let query_str = raw_path.split_once('?').map(|(_, q)| q).unwrap_or("");
    let mut params = parse_query_params(query_str);
    let ct = content_type.unwrap_or("").to_ascii_lowercase();

    let mut args = if method == "POST" && ct.contains("application/json") {
        serde_json::from_slice::<Value>(body).unwrap_or_else(|_| json!({}))
    } else {
        if method == "POST" {
            if ct.contains("application/x-www-form-urlencoded") {
                if let Ok(form) = std::str::from_utf8(body) {
                    params.extend(parse_query_params(form));
                }
            } else if let Ok(raw_q) = std::str::from_utf8(body) {
                if !raw_q.trim().is_empty() && !params.contains_key("query") {
                    params.insert("query".into(), raw_q.to_owned());
                }
            }
        }
        json!({})
    };

    if let Some(obj) = args.as_object_mut() {
        for (k, v) in &params {
            match k.as_str() {
                "query" => {
                    obj.entry("query").or_insert_with(|| Value::String(v.clone()));
                }
                "vault" | "vault_path" | "q42_path" | "default-graph-uri" => {
                    obj.entry("vault_path").or_insert_with(|| Value::String(v.clone()));
                }
                "endpoint" => {
                    obj.entry("endpoint").or_insert_with(|| Value::String(v.clone()));
                }
                "bookmark" | "bookmark_id" => {
                    obj.entry("bookmark_id").or_insert_with(|| Value::String(v.clone()));
                }
                "format" => {
                    obj.entry("format").or_insert_with(|| Value::String(v.clone()));
                }
                "limit" => {
                    if let Ok(lim) = v.parse::<u64>() {
                        obj.entry("limit").or_insert_with(|| json!(lim));
                    }
                }
                _ => {}
            }
        }
    }

    let mcp = crate::mcp_full::StandaloneSynthMcp::from_process_env().ok();
    match crate::mcp_full::q42::execute_sparql_tool(mcp.as_ref(), args) {
        Ok(res) => json!({ "ok": true, "result": res }),
        Err(err) => json!({ "ok": false, "error": err }),
    }
}

pub(super) fn handle_annotation(body: &[u8]) -> Value {
    let Ok(req) = serde_json::from_slice::<AnnotationRequest>(body) else {
        return json!({ "ok": false, "error": "Invalid JSON body for annotation" });
    };
    let Some(project) = project::current() else {
        return json!({ "ok": false, "error": "No project attached" });
    };
    let item = Annotation {
        id: String::new(),
        created_at: String::new(),
        lane: req.lane.unwrap_or_else(|| "working".into()),
        file: req.file,
        aspect: req.aspect.unwrap_or_default(),
        tags: req.tags.unwrap_or_default(),
        rating: req.rating.unwrap_or(0),
        comment: req.comment.unwrap_or_default(),
        links: req.links.unwrap_or_default(),
        camera_yaw: req.camera_yaw,
        camera_pitch: req.camera_pitch,
        camera_distance: req.camera_distance,
        time_seconds: req.time_seconds,
        frame_index: req.frame_index,
        screen_pin_uv: req.screen_pin_uv,
        addressed: false,
    };
    match project.add_annotation(item) {
        Ok(saved) => json!({ "ok": true, "item": saved }),
        Err(err) => json!({ "ok": false, "error": err }),
    }
}

pub(super) fn serve_project_file(
    stream: TcpStream,
    path: &str,
    range_header: Option<&str>,
) -> Result<(), String> {
    let Some(project) = project::current() else {
        return write_http_response(
            stream,
            "404 Not Found",
            "application/json",
            br#"{"ok":false,"error":"No project attached"}"#,
        );
    };
    let rest = path.trim_start_matches("/project/file/");
    let Some((lane, rel_enc)) = rest.split_once('/') else {
        return write_http_response(
            stream,
            "400 Bad Request",
            "application/json",
            br#"{"ok":false,"error":"Path must be /project/file/{working|delivered}/..."}"#,
        );
    };
    let rel = percent_decode(rel_enc);
    match project.resolve_file(lane, &rel) {
        Ok(file) => {
            let kind = project::file_kind(&rel);
            write_ranged_file(stream, project::mime_for(kind), &file, range_header)
        }
        Err(err) => {
            let body = serde_json::to_vec(&json!({ "ok": false, "error": err }))
                .map_err(|e| e.to_string())?;
            write_http_response(stream, "404 Not Found", "application/json", &body)
        }
    }
}
