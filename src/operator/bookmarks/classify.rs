// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::path::Path;

use super::{Bookmark, MAX_BOOKMARKS, MAX_URL};

const SECRET_QUERY_KEYS: &[&str] = &[
    "api_key",
    "apikey",
    "access_token",
    "token",
    "key",
    "password",
    "secret",
    "auth",
    "authorization",
    "jwt",
];

pub(super) fn slug_id(url: &str) -> String {
    let rest = url
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let mut out = String::new();
    for ch in rest.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if matches!(ch, '.' | '/' | '-' | '_' | ':') {
            if !out.ends_with('-') {
                out.push('-');
            }
        }
        if out.len() >= 80 {
            break;
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        "bookmark".into()
    } else {
        trimmed.to_owned()
    }
}

pub(super) fn unique_id(preferred: &str, existing: &[Bookmark], skip: Option<&str>) -> String {
    let base = if preferred.is_empty() {
        "bookmark".into()
    } else {
        preferred
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect::<String>()
            .trim_matches('-')
            .to_owned()
    };
    let taken = |id: &str| {
        existing
            .iter()
            .any(|b| b.id == id && skip != Some(b.id.as_str()))
    };
    if !taken(&base) {
        return base;
    }
    for n in 2..=MAX_BOOKMARKS + 2 {
        let candidate = format!("{base}-{n}");
        if !taken(&candidate) {
            return candidate;
        }
    }
    format!("{base}-x")
}

/// Strip credential query parameters. Returns (cleaned url, saw_secret_param).
pub fn sanitize_url(raw: &str) -> Result<(String, bool), String> {
    let trimmed = raw.trim();
    if trimmed.len() > MAX_URL {
        return Err("URL exceeds 2048 bytes".into());
    }
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("Bookmark URL must be http:// or https://".into());
    }
    if trimmed.contains([' ', '\n', '\r', '\t']) {
        return Err("Bookmark URL must not contain whitespace".into());
    }
    let (base, query) = match trimmed.split_once('?') {
        Some((b, q)) => (b, Some(q)),
        None => (trimmed, None),
    };
    let Some(query) = query else {
        return Ok((base.to_owned(), false));
    };
    let mut kept = Vec::new();
    let mut saw_secret = false;
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let key = pair.split('=').next().unwrap_or(pair).to_ascii_lowercase();
        if SECRET_QUERY_KEYS.iter().any(|k| *k == key) {
            saw_secret = true;
            continue;
        }
        kept.push(pair);
    }
    if kept.is_empty() {
        Ok((base.to_owned(), saw_secret))
    } else {
        Ok((format!("{base}?{}", kept.join("&")), saw_secret))
    }
}

/// Classify a URL from its shape. Does not fetch.
pub fn classify(url: &str) -> (String, Vec<String>, Option<String>, bool) {
    let (without_query, _) = url.split_once('?').unwrap_or((url, ""));
    let path = without_query
        .split("://")
        .nth(1)
        .and_then(|rest| rest.split_once('/').map(|(_, p)| p))
        .unwrap_or("");
    let lower = without_query.to_ascii_lowercase();
    let ext = Path::new(path)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if lower.contains("/sparql") || path.eq_ignore_ascii_case("sparql") || lower.ends_with("/sparql")
    {
        return (
            "sparql".into(),
            vec!["sparql".into()],
            Some(without_query.to_owned()),
            false,
        );
    }
    if lower.contains("openstreetmap.org")
        || lower.contains("://osm.org")
        || lower.contains("www.osm.org")
        || lower.contains("/planet.osm")
        || ext == "osm"
        || ext == "pbf"
        || lower.contains("opentopography.org")
        || lower.contains("/stac/")
        || lower.contains("stac.cloud")
    {
        return (
            "gis".into(),
            vec!["osm".into(), "geotiff".into(), "stac".into()],
            Some(without_query.to_owned()),
            false,
        );
    }
    match ext.as_str() {
        "ttl" | "turtle" => (
            "rdf".into(),
            vec!["ttl".into()],
            Some(without_query.to_owned()),
            false,
        ),
        "n3" => (
            "rdf".into(),
            vec!["n3".into()],
            Some(without_query.to_owned()),
            false,
        ),
        "nt" | "nq" => (
            "rdf".into(),
            vec![ext],
            Some(without_query.to_owned()),
            false,
        ),
        "rdf" | "owl" | "xml" => (
            "rdf".into(),
            vec!["rdfxml".into()],
            Some(without_query.to_owned()),
            false,
        ),
        "jsonld" | "json-ld" => (
            "rdf".into(),
            vec!["jsonld".into()],
            Some(without_query.to_owned()),
            false,
        ),
        "csv" | "tsv" => (
            "csv".into(),
            vec![ext],
            Some(without_query.to_owned()),
            false,
        ),
        _ => ("page".into(), vec![], None, true),
    }
}

pub(super) fn bounded_text(
    label: &str,
    value: Option<String>,
    max: usize,
) -> Result<Option<String>, String> {
    match value {
        None => Ok(None),
        Some(s) if s.len() <= max => Ok(Some(s)),
        Some(_) => Err(format!("{label} exceeds {max} bytes")),
    }
}
