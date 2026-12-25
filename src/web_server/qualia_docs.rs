// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::{
    net::TcpStream,
    path::{Component, Path, PathBuf},
};

use super::http::{percent_decode, write_html_coi, write_http_response, write_http_response_with};

/// QualiaPortal static files: `C:\github\qualiaDB\docs` served at `/qualia/` (alias `/vendor/qualia/`).
pub fn qualia_docs_root() -> Option<PathBuf> {
    if let Ok(raw) = std::env::var("SYNTH_QUALIA_DOCS") {
        let p = PathBuf::from(raw.trim());
        if let Ok(canon) = p.canonicalize() {
            if canon.is_dir() {
                return Some(canon);
            }
        }
    }
    let candidates = [
        PathBuf::from(r"C:\github\qualiaDB\docs"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("qualiaDB")
            .join("docs"),
    ];
    for c in candidates {
        if let Ok(canon) = c.canonicalize() {
            if canon.is_dir() {
                return Some(canon);
            }
        }
    }
    None
}

/// Path-confine a `/qualia/` relative path. Any `..` (including percent-encoded) is rejected.
pub fn confine_qualia_rel(rest: &str) -> Option<PathBuf> {
    let decoded = percent_decode(rest);
    if decoded.is_empty()
        || decoded.contains('\0')
        || decoded.contains('\\')
        || decoded.starts_with('/')
        || decoded.starts_with("..")
    {
        return None;
    }
    let mut clean = PathBuf::new();
    for comp in Path::new(&decoded).components() {
        match comp {
            Component::Normal(s) => {
                let s = s.to_str()?;
                if s == ".." || s.contains(':') {
                    return None;
                }
                clean.push(s);
            }
            Component::CurDir => {}
            _ => return None,
        }
    }
    if clean.as_os_str().is_empty() {
        None
    } else {
        Some(clean)
    }
}

pub(crate) fn mime_for_qualia(rel: &str) -> &'static str {
    let lower = rel.to_ascii_lowercase();
    if lower.ends_with(".js") || lower.ends_with(".mjs") {
        "text/javascript; charset=utf-8"
    } else if lower.ends_with(".wasm") {
        "application/wasm"
    } else if lower.ends_with(".json") {
        "application/json"
    } else if lower.ends_with(".html") || lower.ends_with(".htm") {
        "text/html; charset=utf-8"
    } else if lower.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".map") || lower.ends_with(".txt") || lower.ends_with(".md") {
        "text/plain; charset=utf-8"
    } else if lower.ends_with(".glsl") || lower.ends_with(".wgsl") {
        "text/plain; charset=utf-8"
    } else if lower.ends_with(".ttl") || lower.ends_with(".n3") {
        "text/turtle; charset=utf-8"
    } else if lower.ends_with(".nt") {
        "application/n-triples"
    } else if lower.ends_with(".nq") {
        "application/n-quads"
    } else {
        "application/octet-stream"
    }
}

pub(in crate::web_server) fn extra_static_headers(mime: &str) -> Vec<(&'static str, &'static str)> {
    let mut h = vec![("Cross-Origin-Resource-Policy", "same-origin")];
    let lower = mime.to_ascii_lowercase();
    if lower.starts_with("text/html") || lower.contains("javascript") || lower.contains("wasm") {
        h.push(("Cross-Origin-Opener-Policy", "same-origin"));
        h.push(("Cross-Origin-Embedder-Policy", "require-corp"));
    }
    h
}

pub(super) fn serve_qualia_static(stream: TcpStream, path: &str) -> Result<(), String> {
    let Some(rest) = path
        .strip_prefix("/qualia/")
        .or_else(|| path.strip_prefix("/vendor/qualia/"))
    else {
        return write_http_response(
            stream,
            "404 Not Found",
            "application/json",
            br#"{"ok":false,"error":"Not found"}"#,
        );
    };
    let Some(rel) = confine_qualia_rel(rest) else {
        return write_http_response(
            stream,
            "404 Not Found",
            "application/json",
            br#"{"ok":false,"error":"Not found"}"#,
        );
    };
    let Some(root) = qualia_docs_root() else {
        return write_http_response(
            stream,
            "404 Not Found",
            "application/json",
            br#"{"ok":false,"error":"QualiaDB docs not found"}"#,
        );
    };
    let joined = root.join(&rel);
    let Ok(canon) = joined.canonicalize() else {
        return write_http_response(
            stream,
            "404 Not Found",
            "application/json",
            br#"{"ok":false,"error":"Not found"}"#,
        );
    };
    if !canon.starts_with(&root) || !canon.is_file() {
        return write_http_response(
            stream,
            "404 Not Found",
            "application/json",
            br#"{"ok":false,"error":"Not found"}"#,
        );
    }
    let bytes = std::fs::read(&canon).map_err(|e| e.to_string())?;
    let rel_str = rel.to_string_lossy();
    let mime = mime_for_qualia(&rel_str);
    let extra = extra_static_headers(mime);
    write_http_response_with(stream, "200 OK", mime, &bytes, &extra)
}

fn list_qualia_docs(root: &Path, max: usize) -> Vec<String> {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if name == "." || name == ".." || name.contains("..") {
                continue;
            }
            let path = entry.path();
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                stack.push(path);
                continue;
            }
            if !meta.is_file() {
                continue;
            }
            let Ok(rel) = path.strip_prefix(root) else {
                continue;
            };
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if rel_str.is_empty()
                || rel_str.split('/').any(|c| c.is_empty() || c == "." || c == "..")
            {
                continue;
            }
            files.push(rel_str);
            if files.len() >= max {
                files.sort();
                return files;
            }
        }
    }
    files.sort();
    files
}

pub(super) fn serve_qualia_index(stream: TcpStream) -> Result<(), String> {
    let Some(root) = qualia_docs_root() else {
        return write_http_response(
            stream,
            "404 Not Found",
            "application/json",
            br#"{"ok":false,"error":"QualiaDB docs not found"}"#,
        );
    };
    let files = list_qualia_docs(&root, 200);
    let mut links = String::new();
    for rel in &files {
        let href = format!("/qualia/{rel}");
        links.push_str(&format!(
            "<li><a href=\"{safe_href}\">{safe_rel}</a></li>\n",
            safe_href = crate::present::escape_html(&href),
            safe_rel = crate::present::escape_html(rel),
        ));
    }
    let html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <title>QualiaPortal docs</title>
</head>
<body>
  <h1>QualiaPortal docs</h1>
  <p>Official painter: <code>load_10d</code> + sibling <code>load_emf</code>. Shell: <code>/qualia/js/qualia-shell.js</code>. WASM package: <code>pkg/qualia/qualia.js</code>.</p>
  <ul>
{links}
  </ul>
</body>
</html>
"#
    );
    write_html_coi(stream, html.as_bytes())
}
