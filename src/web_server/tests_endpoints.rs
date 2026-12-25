// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::tests::http_split;
use super::*;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

fn exchange_raw(request: &[u8]) -> Vec<u8> {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        handle_connection(stream).unwrap();
    });
    let mut client = TcpStream::connect(addr).unwrap();
    client.write_all(request).unwrap();
    let mut resp = Vec::new();
    client.read_to_end(&mut resp).unwrap();
    server.join().unwrap();
    resp
}

#[test]
fn confine_qualia_rel_rejects_parent_and_encoded_dotdot() {
    assert!(confine_qualia_rel("js/qualia-shell.js").is_some());
    assert!(confine_qualia_rel("../Cargo.toml").is_none());
    assert!(confine_qualia_rel("js/../../src/lib.rs").is_none());
    assert!(confine_qualia_rel("%2e%2e/Cargo.toml").is_none());
    assert!(confine_qualia_rel("js/%2e%2e/%2e%2e/src/web_server.rs").is_none());
    assert!(confine_qualia_rel("js\\qualia-shell.js").is_none());
}

#[test]
fn get_qualia_shell_js_is_200_js_and_path_escape_is_404() {
    assert!(
        qualia_docs_root().is_some(),
        "QualiaDB docs must exist at C:\\github\\qualiaDB\\docs (or SYNTH_QUALIA_DOCS)"
    );
    let resp = exchange_raw(
        b"GET /qualia/js/qualia-shell.js HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
    );
    let (header, body) = http_split(&resp);
    assert!(
        header.starts_with("HTTP/1.1 200 OK"),
        "GET /qualia/js/qualia-shell.js must be 200, got {header}"
    );
    let header_l = header.to_ascii_lowercase();
    assert!(
        header_l.contains("content-type: text/javascript"),
        "qualia-shell.js MIME must be javascript, got {header}"
    );
    let text = std::str::from_utf8(body).unwrap_or("");
    assert!(
        text.contains("loadQualiaPortal"),
        "qualia-shell.js body must export loadQualiaPortal"
    );
    assert!(header_l.contains("cross-origin-resource-policy: same-origin"));
    assert!(
        header_l.contains("cross-origin-opener-policy: same-origin"),
        "JS must send COOP for SharedArrayBuffer, got {header}"
    );
    assert!(
        header_l.contains("cross-origin-embedder-policy: require-corp"),
        "JS must send COEP for SharedArrayBuffer, got {header}"
    );

    for escape in [
        "GET /qualia/../Cargo.toml HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
        "GET /qualia/js/../../Cargo.toml HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
        "GET /qualia/%2e%2e/Cargo.toml HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
        "GET /qualia/js/%2e%2e/%2e%2e/src/lib.rs HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
    ] {
        let resp = exchange_raw(escape.as_bytes());
        let (header, _) = http_split(&resp);
        assert!(
            header.starts_with("HTTP/1.1 404"),
            "path escape must be 404, got {header} for {escape}"
        );
    }
}

#[test]
fn root_and_project_stay_200() {
    let root = exchange_raw(b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    let (header, body) = http_split(&root);
    assert!(
        header.starts_with("HTTP/1.1 200 OK"),
        "/ must stay 200, got {header}"
    );
    let header_l = header.to_ascii_lowercase();
    assert!(header_l.contains("content-type: text/html"));
    assert!(header_l.contains("cross-origin-opener-policy: same-origin"));
    assert!(header_l.contains("cross-origin-embedder-policy: require-corp"));
    let html = std::str::from_utf8(body).unwrap_or("");
    assert!(html.contains("/qualia/js/qualia-shell.js"));

    let project =
        exchange_raw(b"GET /project HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    let (header, body) = http_split(&project);
    assert!(
        header.starts_with("HTTP/1.1 200 OK"),
        "/project must stay 200, got {header}"
    );
    let header_l = header.to_ascii_lowercase();
    assert!(header_l.contains("content-type: text/html"));
    assert!(header_l.contains("cross-origin-opener-policy: same-origin"));
    assert!(header_l.contains("cross-origin-embedder-policy: require-corp"));
    let html = std::str::from_utf8(body).unwrap_or("");
    assert!(html.contains("/qualia/js/qualia-shell.js"));
    assert!(html.contains("webgpu-snapshot"));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn operator_page_and_api_are_200() {
    let page =
        exchange_raw(b"GET /operator HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    let (header, body) = http_split(&page);
    assert!(
        header.starts_with("HTTP/1.1 200 OK"),
        "/operator must stay 200, got {header}"
    );
    let html = std::str::from_utf8(body).unwrap_or("");
    assert!(html.contains("Webizen AI Synth"));
    assert!(html.contains("/operator/emblem.svg"));
    assert!(html.contains("/operator/icon.png"));
    assert!(html.contains("/api/operator/shutdown"));
    assert!(html.contains("system tray"));
    assert!(html.contains("/api/operator"));
    assert!(html.contains("/api/bookmarks"));
    assert!(html.contains("Semantic bookmarks"));
    assert!(html.contains("/api/jobs"));
    assert!(html.contains("Jobs"));
    assert!(html.contains("GitHub Releases"));
    assert!(html.contains("synth update verify"));
    assert!(html.contains("id=\"upgrade-btn\""));
    assert!(html.contains("Upgrade"));
    assert!(html.contains("/api/update"));
    assert!(html.contains("action:'upgrade'"));

    let api = exchange_raw(
        b"GET /api/operator HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
    );
    let (header, body) = http_split(&api);
    assert!(
        header.starts_with("HTTP/1.1 200 OK"),
        "/api/operator must stay 200, got {header}"
    );
    let json: serde_json::Value = serde_json::from_slice(body).expect("operator JSON");
    assert_eq!(json["schema"], "synth.operator-status/v1");
    assert_eq!(json["encyclopedia"], "ecopunk");
    assert_eq!(json["update"]["auto_replace"], false);
    assert_eq!(
        json["update"]["signing"]["public_key_hex"],
        crate::operator::update::RELEASE_PUBLIC_KEY_HEX.trim()
    );
    assert!(json["bookmarks"].is_object());
    assert!(json["jobs"].is_object());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn bookmarks_http_upserts_sparql_url_without_storing_query_secrets() {
    let _lock = crate::operator::TEST_ENV_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let root = std::env::temp_dir().join(format!(
        "synth-http-bookmarks-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    std::env::set_var("SYNTH_BOOKMARK_ROOT", root.to_str().unwrap());
    let body = br#"{"action":"upsert","url":"https://query.wikidata.org/sparql?token=nope"}"#;
    let req = format!(
        "POST /api/bookmarks HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        std::str::from_utf8(body).unwrap()
    );
    let resp = exchange_raw(req.as_bytes());
    let (header, resp_body) = http_split(&resp);
    assert!(
        header.starts_with("HTTP/1.1 200 OK"),
        "/api/bookmarks POST must stay 200, got {header}"
    );
    let json: serde_json::Value = serde_json::from_slice(resp_body).expect("bookmark JSON");
    assert_eq!(json["ok"], true);
    assert_eq!(json["item"]["kind"], "sparql");
    assert_eq!(json["item"]["url"], "https://query.wikidata.org/sparql");
    assert_eq!(json["item"]["requires_api_key"], true);
    let listed = exchange_raw(
        b"GET /api/bookmarks HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
    );
    let (_, listed_body) = http_split(&listed);
    let listed_json: serde_json::Value = serde_json::from_slice(listed_body).unwrap();
    let text = listed_json.to_string();
    assert!(!text.contains("nope"));
    assert_eq!(listed_json["count"], 1);
    std::env::remove_var("SYNTH_BOOKMARK_ROOT");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn mime_for_qualia_webp_is_image_webp_not_jpeg() {
    assert_eq!(mime_for_qualia("shot.webp"), "image/webp");
    assert_eq!(mime_for_qualia("shot.WEBP"), "image/webp");
    assert_eq!(mime_for_qualia("shot.jpg"), "image/jpeg");
    assert_eq!(mime_for_qualia("shot.jpeg"), "image/jpeg");
    assert_eq!(mime_for_qualia("shell.js"), "text/javascript; charset=utf-8");
    assert_eq!(mime_for_qualia("portal.wasm"), "application/wasm");
    assert_eq!(mime_for_qualia("rdf-holograph.vert.glsl"), "text/plain; charset=utf-8");
    assert_eq!(mime_for_qualia("graph.ttl"), "text/turtle; charset=utf-8");
    assert_eq!(mime_for_qualia("graph.nt"), "application/n-triples");
}

#[test]
fn extra_static_headers_coep_on_js_wasm_and_html() {
    for mime in [
        "text/html; charset=utf-8",
        "text/javascript; charset=utf-8",
        "application/javascript",
        "application/wasm",
    ] {
        let h = super::qualia_docs::extra_static_headers(mime);
        let joined: Vec<_> = h.iter().map(|(k, v)| format!("{k}: {v}")).collect();
        let blob = joined.join("\n").to_ascii_lowercase();
        assert!(blob.contains("cross-origin-resource-policy: same-origin"), "{mime}");
        assert!(blob.contains("cross-origin-opener-policy: same-origin"), "{mime}");
        assert!(blob.contains("cross-origin-embedder-policy: require-corp"), "{mime}");
    }
    let png = super::qualia_docs::extra_static_headers("image/png");
    let blob = png
        .iter()
        .map(|(k, v)| format!("{k}: {v}"))
        .collect::<Vec<_>>()
        .join("\n")
        .to_ascii_lowercase();
    assert!(blob.contains("cross-origin-resource-policy: same-origin"));
    assert!(!blob.contains("cross-origin-embedder-policy"));
}

#[test]
fn get_qualia_index_is_200_html_with_coep() {
    assert!(
        qualia_docs_root().is_some(),
        "QualiaDB docs must exist at C:\\github\\qualiaDB\\docs (or SYNTH_QUALIA_DOCS)"
    );
    let resp =
        exchange_raw(b"GET /qualia/ HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    let (header, body) = http_split(&resp);
    assert!(
        header.starts_with("HTTP/1.1 200 OK"),
        "GET /qualia/ must be 200, got {header}"
    );
    let header_l = header.to_ascii_lowercase();
    assert!(header_l.contains("content-type: text/html"));
    assert!(header_l.contains("cross-origin-embedder-policy: require-corp"));
    assert!(header_l.contains("cross-origin-opener-policy: same-origin"));
    let html = std::str::from_utf8(body).unwrap_or("");
    assert!(
        html.contains("pkg/qualia") || html.contains("qualia.js"),
        "index must mention pkg/qualia or qualia.js"
    );
    assert!(html.contains("QualiaPortal docs"));
    assert!(html.contains("load_10d"));
    assert!(html.contains("load_emf"));

    let bare =
        exchange_raw(b"GET /qualia HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    let (header, _) = http_split(&bare);
    assert!(
        header.starts_with("HTTP/1.1 200 OK"),
        "GET /qualia must be 200, got {header}"
    );
}

#[test]
fn get_wasm_lite_js_is_200_javascript_with_coep() {
    let resp = exchange_raw(
        b"GET /synth/wasm-lite.js HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
    );
    let (header, body) = http_split(&resp);
    assert!(
        header.starts_with("HTTP/1.1 200 OK"),
        "GET /synth/wasm-lite.js must be 200, got {header}"
    );
    let header_l = header.to_ascii_lowercase();
    assert!(
        header_l.contains("content-type: text/javascript"),
        "wasm-lite.js MIME must be javascript, got {header}"
    );
    assert!(header_l.contains("cross-origin-embedder-policy: require-corp"));
    assert!(header_l.contains("cross-origin-opener-policy: same-origin"));
    let text = std::str::from_utf8(body).unwrap_or("");
    assert!(text.contains("composeToOpfs"));
    assert!(text.contains("getDirectory"));
    assert!(text.contains("ingestHmc"));
}

fn exchange_post(path: &str, body: &[u8]) -> Vec<u8> {
    let req = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let mut bytes = req.into_bytes();
    bytes.extend_from_slice(body);
    exchange_raw(&bytes)
}

#[test]
fn post_radiance_compose_invalid_json_is_ok_false() {
    let resp = exchange_post("/api/radiance/compose", b"not-json");
    let (header, body) = http_split(&resp);
    assert!(header.starts_with("HTTP/1.1 200 OK"), "got {header}");
    let v: serde_json::Value = serde_json::from_slice(body).expect("json");
    assert_eq!(v["ok"], false);
    assert!(v.get("error").is_some());
}

#[test]
fn post_hmc_bridge_empty_files_is_error() {
    let resp = exchange_post("/api/hmc/bridge", br#"{"files":[]}"#);
    let (header, body) = http_split(&resp);
    assert!(header.starts_with("HTTP/1.1 200 OK"), "got {header}");
    let v: serde_json::Value = serde_json::from_slice(body).expect("json");
    assert_eq!(v["ok"], false);
    let err = v["error"].as_str().unwrap_or("");
    assert!(!err.is_empty(), "empty files must return an error");
}
