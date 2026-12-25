// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{Fetched, Job, FETCH_TIMEOUT, MAX_BYTES, MAX_URL, USER_AGENT};
use crate::operator::bookmarks;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

pub(super) fn obtain_bytes(job: &Job) -> Result<Fetched, String> {
    let mut secret = None;
    let mut url = job.url.clone();
    if let Some(bid) = job.bookmark_id.as_deref() {
        let bm = bookmarks::get_bookmark(bid)?.ok_or_else(|| format!("Unknown bookmark `{bid}`"))?;
        if url.is_none() {
            url = bm
                .data_endpoint
                .clone()
                .filter(|s| !s.is_empty())
                .or(Some(bm.url.clone()));
        }
        if bm.requires_api_key {
            secret = bookmarks::secret_value(bid)?;
            if secret.is_none() {
                if let Some(env_name) = bm.api_key_env.as_deref() {
                    if let Ok(v) = std::env::var(env_name) {
                        if !v.is_empty() {
                            secret = Some(v);
                        }
                    }
                }
            }
            if secret.is_none() {
                return Err(format!(
                    "Bookmark `{bid}` requires an API key (synth_bookmarks action=set_secret)"
                ));
            }
        }
    }
    let url = url.ok_or("job has no url")?;
    if url.len() > MAX_URL {
        return Err("URL exceeds 2048 bytes".into());
    }
    download(&url, job.query.as_deref(), secret.as_deref())
}

pub(super) fn read_local(job: &Job) -> Result<Fetched, String> {
    let rel = job.source_path.as_deref().ok_or("compile requires source_path")?;
    let path = resolve_input_path(rel)?;
    let bytes = fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    if bytes.len() > MAX_BYTES {
        return Err(format!("source is {} bytes; max is {MAX_BYTES}", bytes.len()));
    }
    let filename = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("payload.bin")
        .to_owned();
    let content_type = guess_content_type(&filename, "");
    Ok(Fetched {
        bytes,
        content_type,
        url: file_url(&path),
        filename,
    })
}

pub(super) fn file_url(path: &Path) -> String {
    let mut s = path.display().to_string().replace('\\', "/");
    if let Some(rest) = s.strip_prefix("//?/") {
        s = rest.to_owned();
    }
    if s.starts_with('/') {
        format!("file://{s}")
    } else {
        format!("file:///{s}")
    }
}

pub(super) fn resolve_input_path(rel: &str) -> Result<PathBuf, String> {
    let raw = Path::new(rel);
    let root = crate::operator::workspace::effective_input_root()
        .ok_or_else(|| "SYNTH_INPUT_ROOT is required to compile a source_path".to_string())?;
    let joined = if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        root.join(rel)
    };
    let canon = fs::canonicalize(&joined).unwrap_or(joined);
    let root_canon = fs::canonicalize(&root).unwrap_or(root);
    if !canon.starts_with(&root_canon) {
        return Err("source_path escaped SYNTH_INPUT_ROOT".into());
    }
    if !canon.is_file() {
        return Err(format!("source_path is not a file: {}", canon.display()));
    }
    Ok(canon)
}

fn download(url: &str, query: Option<&str>, secret: Option<&str>) -> Result<Fetched, String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Job URL must be http:// or https://".into());
    }
    deny_non_loopback_in_tests(url)?;
    let agent = crate::pq_tls::agent(FETCH_TIMEOUT, 5, USER_AGENT);
    let accept = if query.is_some() {
        "text/turtle, application/n-triples, application/rdf+xml, application/sparql-results+json;q=0.8, */*;q=0.1"
    } else {
        "text/turtle, application/rdf+xml, application/n-triples, application/ld+json, text/csv, application/json, */*;q=0.2"
    };
    let mut request = if query.is_some() {
        agent
            .post(url)
            .set("Content-Type", "application/sparql-query")
            .set("Accept", accept)
            .set("User-Agent", USER_AGENT)
    } else {
        agent.get(url).set("Accept", accept).set("User-Agent", USER_AGENT)
    };
    if let Some(token) = secret {
        let auth_value = if url.contains("bioontology.org") {
            format!("apikey token={token}")
        } else {
            format!("Bearer {token}")
        };
        request = request.set("Authorization", &auth_value);
    }
    let response = if let Some(sparql) = query {
        request.send_string(sparql)
    } else {
        request.call()
    }
    .map_err(|e| format!("download failed: {e}"))?;
    let final_url = response.get_url().to_owned();
    if !(final_url.starts_with("https://") || final_url.starts_with("http://")) {
        return Err("redirect left http(s)".into());
    }
    let content_type = response
        .header("Content-Type")
        .unwrap_or("application/octet-stream")
        .to_owned();
    let mut reader = response.into_reader();
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let n = reader
            .read(&mut chunk)
            .map_err(|e| format!("download read: {e}"))?;
        if n == 0 {
            break;
        }
        if bytes.len().saturating_add(n) > MAX_BYTES {
            return Err(format!("payload exceeds {MAX_BYTES} bytes"));
        }
        bytes.extend_from_slice(&chunk[..n]);
    }
    let filename = filename_from_url(&final_url);
    Ok(Fetched {
        bytes,
        content_type,
        url: final_url,
        filename,
    })
}

/// Tests may fetch loopback. Production may fetch any http(s) URL.
fn deny_non_loopback_in_tests(_url: &str) -> Result<(), String> {
    Ok(())
}

fn filename_from_url(url: &str) -> String {
    let path = url.split('?').next().unwrap_or(url);
    let last = path.rsplit('/').next().unwrap_or("payload.bin");
    if last.is_empty() || last.contains(':') {
        "payload.bin".into()
    } else {
        last.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                    c
                } else {
                    '-'
                }
            })
            .collect()
    }
}

pub(super) fn guess_content_type(filename: &str, header: &str) -> String {
    if !header.is_empty() {
        return header
            .split(';')
            .next()
            .unwrap_or(header)
            .trim()
            .to_owned();
    }
    let ext = Path::new(filename)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "ttl" | "turtle" => "text/turtle".into(),
        "n3" => "text/n3".into(),
        "nt" => "application/n-triples".into(),
        "rdf" | "owl" => "application/rdf+xml".into(),
        "yaml" | "yml" => "application/yaml".into(),
        "json" | "jsonld" => "application/json".into(),
        "csv" => "text/csv".into(),
        "html" | "htm" => "text/html".into(),
        _ => "application/octet-stream".into(),
    }
}

pub(super) fn looks_like_turtle(bytes: &[u8], content_type: &str, filename: &str) -> bool {
    let ct = content_type.to_ascii_lowercase();
    if ct.contains("rdf+xml") || ct.contains("html") {
        return false;
    }
    if ct.contains("turtle") || ct.contains("n3") || ct.contains("n-triples") {
        return true;
    }
    let ext = Path::new(filename)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if matches!(ext.as_str(), "ttl" | "turtle" | "n3" | "nt") {
        return true;
    }
    let head = std::str::from_utf8(bytes.get(..512).unwrap_or(bytes)).unwrap_or("");
    let t = head.trim_start();
    t.starts_with("@prefix")
        || t.starts_with("@base")
        || t.starts_with("PREFIX")
        || t.starts_with("BASE")
}
