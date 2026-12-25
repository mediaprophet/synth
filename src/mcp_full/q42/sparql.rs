// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::MAX_STREAM_RDF_BYTES;
use crate::mcp_full::StandaloneSynthMcp;
use qualia_mcp::authoring::ToolError;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Resolve a `.q42` vault path against CWD, `output_root`, `input_root`, and process env roots.
pub fn resolve_q42_vault_path(
    mcp: Option<&StandaloneSynthMcp>,
    raw: &str,
) -> PathBuf {
    let direct = qualia_mcp::tools::resolve_audit_path(Some(raw));
    if direct.exists() {
        return direct;
    }
    let rel = Path::new(raw);
    if !rel.is_absolute() {
        if let Some(m) = mcp {
            if let Some(out_root) = m.output_root.as_ref() {
                if let Ok(dest) = out_root.destination_with_ext(raw, ".q42", "invalid .q42 name") {
                    if dest.exists() {
                        return dest;
                    }
                }
            }
            if let Some(in_root) = m.input_root.as_ref() {
                if let Ok((canon, _)) = in_root.resolve_path(raw, MAX_STREAM_RDF_BYTES) {
                    return canon;
                }
            }
        }
    }
    direct
}

/// Query a remote or bookmarked HTTP(S) SPARQL endpoint.
pub fn query_remote_sparql_endpoint(
    endpoint_url: Option<&str>,
    bookmark_id: Option<&str>,
    query: &str,
    accept_format: Option<&str>,
) -> Result<Value, String> {
    let mut url = endpoint_url.map(str::to_owned);
    let mut secret = None;
    if let Some(bid) = bookmark_id {
        let bm = crate::operator::bookmarks::get_bookmark(bid)?
            .ok_or_else(|| format!("Unknown bookmark `{bid}`"))?;
        if url.is_none() {
            url = bm
                .data_endpoint
                .clone()
                .filter(|s| !s.is_empty())
                .or(Some(bm.url.clone()));
        }
        if bm.requires_api_key {
            secret = crate::operator::bookmarks::secret_value(bid)?;
            if secret.is_none() {
                if let Some(env_name) = bm.api_key_env.as_deref() {
                    if let Ok(v) = std::env::var(env_name) {
                        if !v.is_empty() {
                            secret = Some(v);
                        }
                    }
                }
            }
        }
    }
    let url = url.ok_or_else(|| "endpoint URL or bookmark_id is required".to_string())?;
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("SPARQL endpoint URL must start with http:// or https://".into());
    }
    let accept = match accept_format.unwrap_or("json").to_ascii_lowercase().as_str() {
        "xml" => "application/sparql-results+xml, application/rdf+xml;q=0.8, */*;q=0.1",
        "tsv" => "text/tab-separated-values, */*;q=0.1",
        "csv" => "text/csv, */*;q=0.1",
        "ntriples" | "nt" | "turtle" | "ttl" => {
            "application/n-triples, text/turtle;q=0.9, application/rdf+xml;q=0.8, */*;q=0.1"
        }
        _ => "application/sparql-results+json, application/json;q=0.9, text/turtle;q=0.8, application/n-triples;q=0.8, */*;q=0.1",
    };

    let agent = crate::pq_tls::agent(
        Duration::from_secs(30),
        5,
        "Webizen-AI-Synth/0.1 (+https://github.com/mediaprophet/synth)",
    );
    let mut req = agent
        .post(&url)
        .set("Content-Type", "application/sparql-query; charset=utf-8")
        .set("Accept", accept);
    if let Some(token) = secret.as_deref() {
        req = req.set("Authorization", &format!("Bearer {token}"));
    }
    let resp = req
        .send_string(query)
        .map_err(|e| format!("SPARQL endpoint request to {url} failed: {e}"))?;
    let content_type = resp
        .header("Content-Type")
        .unwrap_or("application/sparql-results+json")
        .to_owned();
    let text = resp
        .into_string()
        .map_err(|e| format!("Failed reading SPARQL endpoint response: {e}"))?;

    if let Ok(parsed_json) = serde_json::from_str::<Value>(&text) {
        let bindings_count = parsed_json
            .get("results")
            .and_then(|r| r.get("bindings"))
            .and_then(Value::as_array)
            .map(Vec::len);
        return Ok(json!({
            "endpoint": url,
            "content_type": content_type,
            "returned": bindings_count,
            "sparql_results": parsed_json,
        }));
    }

    Ok(json!({
        "endpoint": url,
        "content_type": content_type,
        "body": text,
    }))
}

/// Execute `query_sparql` across a local `.q42` vault, a remote/bookmarked SPARQL endpoint, or the daemon graph.
pub fn execute_sparql_tool(
    mcp: Option<&StandaloneSynthMcp>,
    args: Value,
) -> Result<Value, ToolError> {
    let query = args
        .get("query")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ToolError::new("invalid_arguments", "query is required"))?;
    let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(1_000) as usize;
    let format = args.get("format").and_then(Value::as_str);
    let endpoint = args.get("endpoint").and_then(Value::as_str);
    let bookmark_id = args.get("bookmark_id").and_then(Value::as_str);
    let vault_opt = args
        .get("vault_path")
        .or_else(|| args.get("q42_path"))
        .and_then(Value::as_str);

    if endpoint.is_some()
        || bookmark_id.is_some()
        || vault_opt.is_some_and(|v| v.starts_with("http://") || v.starts_with("https://"))
    {
        let ep = endpoint.or(vault_opt);
        return query_remote_sparql_endpoint(ep, bookmark_id, query, format)
            .map_err(|e| ToolError::new("execution_failed", e));
    }

    if let Some(raw_vault) = vault_opt {
        let resolved = resolve_q42_vault_path(mcp, raw_vault);
        return qualia_mcp::tools::query_q42_vault(&resolved, query, limit).map_err(|e| {
            ToolError::new(
                "execution_failed",
                format!("SPARQL query on {} failed: {e}", resolved.display()),
            )
        });
    }

    let raw_args = serde_json::to_vec(&args).unwrap_or_else(|_| b"{}".to_vec());
    let text = qualia_mcp::tools::query_sparql(&raw_args)
        .map_err(|e| ToolError::new("execution_failed", e.to_string()))?;
    serde_json::from_str::<Value>(&text)
        .map_err(|e| ToolError::new("execution_failed", e.to_string()))
}
