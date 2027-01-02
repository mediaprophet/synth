// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Host-side tamper-evident `synth.tool-trace/v1` JSONL emitter and input-origin
//! SHA-256 tracker. Strictly integer-only (zero floating-point types) with secret
//! redaction before hashing or persistence.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

pub const TOOL_TRACE_SCHEMA_VERSION: &str = "synth.tool-trace/v1";
pub const GENESIS_PREV_SHA256: &str =
    "0000000000000000000000000000000000000000000000000000000000000000";
pub const REDACTED_VALUE: &str = "[REDACTED]";

/// Single tamper-evident event in a `synth.tool-trace/v1` hash-linked JSONL log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolTraceEvent {
    pub seq: u64, pub schema: String, pub session_id: String, pub timestamp_unix_ms: u64,
    pub tool_name: String, pub host_kind: String, pub is_diagnostic_call: bool, pub schema_valid: bool,
    pub input_origin_sha256: String, pub output_handle_ids: Vec<String>,
    pub discovery_query: Option<String>, pub discovery_hits: Vec<String>,
    pub prev_entry_sha256: String, pub entry_sha256: String,
}

/// Caller-supplied fields sealed into a [`ToolTraceEvent`] by [`ToolTraceRecorder`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolTraceEventInput {
    pub timestamp_unix_ms: u64, pub tool_name: String, pub host_kind: String,
    pub is_diagnostic_call: bool, pub schema_valid: bool, pub input_origin_sha256: String,
    pub output_handle_ids: Vec<String>, pub discovery_query: Option<String>, pub discovery_hits: Vec<String>,
}

/// Append-only in-memory hash chain with optional JSONL file sink for a fresh session log.
#[derive(Debug, Clone)]
pub struct ToolTraceRecorder {
    session_id: String,
    events: Vec<ToolTraceEvent>,
    sink_path: Option<PathBuf>,
}

impl ToolTraceRecorder {
    pub fn new(session_id: impl Into<String>) -> Self {
        Self { session_id: session_id.into(), events: Vec::new(), sink_path: None }
    }

    /// Create a recorder backed by a freshly created JSONL session file.
    /// Fails closed if `session_id` is empty or `path` already exists (no duplicate genesis).
    pub fn with_file_sink(session_id: impl Into<String>, path: impl Into<PathBuf>) -> Result<Self, String> {
        let (session_id, path) = (session_id.into(), path.into());
        if session_id.trim().is_empty() { return Err("tool trace session_id must not be empty".to_owned()); }
        ensure_parent_dir(&path)?;
        OpenOptions::new().write(true).create_new(true).open(&path)
            .map_err(|e| format!("failed to create fresh tool trace file: {e}"))?;
        Ok(Self { session_id, events: Vec::new(), sink_path: Some(path) })
    }

    pub fn session_id(&self) -> &str { &self.session_id }
    pub fn events(&self) -> &[ToolTraceEvent] { &self.events }
    pub fn last_entry_sha256(&self) -> &str {
        self.events.last().map(|e| e.entry_sha256.as_str()).unwrap_or(GENESIS_PREV_SHA256)
    }

    /// Seal `input` onto the chain, flushing to the optional file sink before committing in memory.
    pub fn record(&mut self, input: ToolTraceEventInput) -> Result<ToolTraceEvent, String> {
        if self.session_id.trim().is_empty() {
            return Err("tool trace session_id must not be empty".to_owned());
        }
        if input.tool_name.trim().is_empty() || input.host_kind.trim().is_empty() {
            return Err("tool trace tool_name and host_kind must not be empty".to_owned());
        }
        if !is_valid_sha256_hex(&input.input_origin_sha256) {
            return Err("input_origin_sha256 must be 64 lowercase hex characters".to_owned());
        }
        let mut event = ToolTraceEvent {
            seq: self.events.len() as u64, schema: TOOL_TRACE_SCHEMA_VERSION.to_owned(),
            session_id: self.session_id.clone(), timestamp_unix_ms: input.timestamp_unix_ms,
            tool_name: input.tool_name, host_kind: input.host_kind,
            is_diagnostic_call: input.is_diagnostic_call, schema_valid: input.schema_valid,
            input_origin_sha256: input.input_origin_sha256, output_handle_ids: input.output_handle_ids,
            discovery_query: input.discovery_query, discovery_hits: input.discovery_hits,
            prev_entry_sha256: self.last_entry_sha256().to_owned(), entry_sha256: String::new(),
        };
        event.entry_sha256 = compute_entry_sha256(&event);
        if let Some(ref path) = self.sink_path { append_to_file(path, &event)?; }
        self.events.push(event.clone());
        Ok(event)
    }

    /// Redact secrets in `raw_args`, hash the canonical JSON, and record the event.
    pub fn record_with_json_args(
        &mut self, mut input: ToolTraceEventInput, raw_args: &Value,
    ) -> Result<ToolTraceEvent, String> {
        input.input_origin_sha256 = hash_redacted_json(raw_args);
        self.record(input)
    }
}

fn ensure_parent_dir(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| format!("failed to create tool trace directory: {e}"))?;
    }
    Ok(())
}

/// Append a single sealed event as one newline-terminated JSONL record to `path`.
/// Callers must preserve chain continuity; use [`ToolTraceRecorder::with_file_sink`] for a fresh log.
pub fn append_to_file(path: &Path, event: &ToolTraceEvent) -> Result<(), String> {
    ensure_parent_dir(path)?;
    let mut line = serde_json::to_vec(event).map_err(|e| format!("failed to serialize tool trace event: {e}"))?;
    line.push(b'\n');
    let mut file = OpenOptions::new().create(true).append(true).open(path)
        .map_err(|e| format!("failed to open tool trace file: {e}"))?;
    file.write_all(&line).and_then(|()| file.flush())
        .map_err(|e| format!("failed to append tool trace event: {e}"))
}

/// Parse a JSONL file into events; callers should pass the result to [`verify_chain`] before use.
pub fn read_jsonl(path: &Path) -> Result<Vec<ToolTraceEvent>, String> {
    let file = fs::File::open(path).map_err(|e| format!("failed to open tool trace file: {e}"))?;
    let mut events = Vec::new();
    for (idx, line_res) in BufReader::new(file).lines().enumerate() {
        let line = line_res.map_err(|e| format!("failed to read line {}: {e}", idx + 1))?;
        if !line.trim().is_empty() {
            let ev: ToolTraceEvent = serde_json::from_str(&line)
                .map_err(|e| format!("invalid tool trace JSON on line {}: {e}", idx + 1))?;
            events.push(ev);
        }
    }
    Ok(events)
}

/// Compute lowercase 64-hex SHA-256 digest over arbitrary input/origin bytes.
pub fn compute_input_origin_sha256(bytes: &[u8]) -> String {
    hex_encode_lower(&Sha256::digest(bytes))
}

/// Redact secret-bearing keys, serialize canonically (sorted keys), and return SHA-256 hex.
pub fn hash_redacted_json(value: &Value) -> String {
    let redacted = redact_secret_fields(value);
    let mut buf = Vec::new();
    write_canonical_json(&redacted, &mut buf);
    compute_input_origin_sha256(&buf)
}

/// Recursively redact credential keys (`api_key`, `private_key`, `signing_key`, `access_key`,
/// `token`, `password`, `secret`, `authorization`, `bearer`, `cookie`, `credential`, `jwt`, and
/// case/acronym/separator variants) with [`REDACTED_VALUE`], preserving benign token metrics.
pub fn redact_secret_fields(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| {
                    let val = if is_secret_key(k) { Value::String(REDACTED_VALUE.to_owned()) } else { redact_secret_fields(v) };
                    (k.clone(), val)
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(redact_secret_fields).collect()),
        _ => value.clone(),
    }
}

/// Compute the canonical domain-separated SHA-256 digest of all fields except `entry_sha256`.
pub fn compute_entry_sha256(event: &ToolTraceEvent) -> String {
    let mut h = Sha256::new();
    h.update(b"synth.tool-trace/v1\0");
    h.update(event.seq.to_le_bytes());
    hash_str(&mut h, &event.schema);
    hash_str(&mut h, &event.session_id);
    h.update(event.timestamp_unix_ms.to_le_bytes());
    hash_str(&mut h, &event.tool_name);
    hash_str(&mut h, &event.host_kind);
    h.update([u8::from(event.is_diagnostic_call), u8::from(event.schema_valid)]);
    hash_str(&mut h, &event.input_origin_sha256);
    hash_str_slice(&mut h, &event.output_handle_ids);
    match &event.discovery_query {
        None => h.update([0u8]),
        Some(q) => { h.update([1u8]); hash_str(&mut h, q); }
    }
    hash_str_slice(&mut h, &event.discovery_hits);
    hash_str(&mut h, &event.prev_entry_sha256);
    hex_encode_lower(&h.finalize())
}

/// Verify monotonic `seq` from `0`, schema tag, single-session continuity, 64-hex digests,
/// genesis/chain linkage, and recomputed `entry_sha256`.
pub fn verify_chain(events: &[ToolTraceEvent]) -> Result<(), String> {
    let mut expected_prev = GENESIS_PREV_SHA256;
    let mut expected_session: Option<&str> = None;
    for (idx, ev) in events.iter().enumerate() {
        let expected_seq = idx as u64;
        if ev.seq != expected_seq { return Err(format!("seq discontinuity at index {idx}: expected {expected_seq}, got {}", ev.seq)); }
        if ev.schema != TOOL_TRACE_SCHEMA_VERSION { return Err(format!("unexpected schema at seq {}: {}", ev.seq, ev.schema)); }
        if ev.session_id.trim().is_empty() || ev.tool_name.trim().is_empty() || ev.host_kind.trim().is_empty() {
            return Err(format!("empty required string field at seq {}", ev.seq));
        }
        if expected_session.is_some_and(|s| s != ev.session_id) { return Err(format!("cross-session splice at seq {}", ev.seq)); }
        expected_session.get_or_insert(&ev.session_id);
        if !is_valid_sha256_hex(&ev.input_origin_sha256) || !is_valid_sha256_hex(&ev.prev_entry_sha256) || !is_valid_sha256_hex(&ev.entry_sha256) {
            return Err(format!("invalid SHA-256 hex digest at seq {}", ev.seq));
        }
        if !ct_eq_bytes(ev.prev_entry_sha256.as_bytes(), expected_prev.as_bytes()) {
            return Err(format!("broken prev_entry_sha256 chain link at seq {}", ev.seq));
        }
        if !ct_eq_bytes(ev.entry_sha256.as_bytes(), compute_entry_sha256(ev).as_bytes()) {
            return Err(format!("entry_sha256 mismatch at seq {}", ev.seq));
        }
        expected_prev = ev.entry_sha256.as_str();
    }
    Ok(())
}

/// Count distinct invoked morphisms appearing in prior valid discovery tool hits (fail-closed).
///
/// Events are classified strictly by canonical normalized `tool_name`, never trusting
/// caller-supplied `is_diagnostic_call` or `discovery_query` to suppress invocation tracking or
/// self-grant discovery (`H-01a`, `H-01b`). Every authoring host call updates `first_authoring`,
/// every non-discovery tool call updates `first_inv`, and only allow-listed, non-authoring,
/// schema-valid discovery events with a trimmed query of at least 2 characters populate
/// `first_disc`. Credit requires `disc_seq < min(first_inv[m], first_authoring)`.
pub fn compute_discovery_hit_overlap(events: &[ToolTraceEvent], invoked_morphisms: &[&str]) -> u64 {
    let (mut first_inv, mut first_disc) = (HashMap::<String, u64>::new(), HashMap::<String, u64>::new());
    let mut first_authoring: Option<u64> = None;
    for ev in events {
        if ev.schema != TOOL_TRACE_SCHEMA_VERSION { continue; }
        let tool = normalize_tool_name(&ev.tool_name);
        let is_authoring = is_authoring_host_call(&tool);
        let is_discovery = is_discovery_tool(&tool);
        if is_authoring { first_authoring = Some(first_authoring.map_or(ev.seq, |prev| prev.min(ev.seq))); }
        if !is_discovery {
            first_inv.entry(tool).and_modify(|s| *s = (*s).min(ev.seq)).or_insert(ev.seq);
            continue;
        }
        if is_authoring || !ev.schema_valid || !ev.discovery_query.as_deref().map(str::trim).is_some_and(|q| q.chars().count() >= 2) { continue; }
        for hit in ev.discovery_hits.iter().map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()) {
            first_disc.entry(hit).and_modify(|s| *s = (*s).min(ev.seq)).or_insert(ev.seq);
        }
    }
    invoked_morphisms.iter().map(|s| s.trim().to_ascii_lowercase()).filter(|m| !m.is_empty()).filter(|m| {
        let first_use = match (first_inv.get(m.as_str()).copied(), first_authoring) { (Some(a), Some(b)) => Some(a.min(b)), (a, b) => a.or(b) };
        first_disc.get(m.as_str()).is_some_and(|&d| first_use.is_some_and(|i| d < i))
    }).collect::<HashSet<_>>().len() as u64
}

fn normalize_tool_name(tool: &str) -> String {
    let norm = tool
        .trim()
        .to_ascii_lowercase()
        .replace("::", "_")
        .replace(['.', '-'], "_");
    if let Some(rest) = norm.strip_prefix("mcp_synth_synth_") {
        format!("synth_{rest}")
    } else if let Some(rest) = norm.strip_prefix("mcp_synth_") {
        format!("synth_{rest}")
    } else {
        norm
    }
}

pub(crate) fn is_authoring_host_call(tool: &str) -> bool {
    matches!(normalize_tool_name(tool).as_str(),
        "synth_produce_present" | "produce_present" | "vibe_invoke" | "capability_invoke"
        | "synth_convert_3d" | "synth_colab" | "synth_compile_q42" | "synth_qprod"
        | "synth_cook_dag" | "synth_upgrade_assets" | "synth_h6_master_export"
        | "synth_burst_offload" | "synth_auto_realism" | "synth_hero_materials"
        | "synth_build_cotter_watercourse" | "synth_story_init" | "synth_story_ingest"
        | "synth_story_adapt_audience" | "synth_story_bible" | "synth_story_script"
        | "synth_story_previs" | "synth_story_burst" | "synth_story_assemble"
        | "vibe_eval" | "vibe_compile")
}

pub(crate) fn is_discovery_tool(tool: &str) -> bool {
    matches!(normalize_tool_name(tool).as_str(),
        "synth_find" | "find" | "synth_operation_contracts" | "operation_contracts"
        | "synth_operations" | "synth_ontology_morphisms" | "synth_ontology_categories"
        | "synth_capabilities" | "vibe_catalog")
}

fn is_secret_key(key: &str) -> bool {
    const BENIGN: &[&str] = &[
        "token_count", "token_budget", "tokens_in", "tokens_out", "max_token", "max_tokens",
        "prompt_tokens", "completion_tokens", "total_tokens", "token_limit", "token_churn_ratio_bps",
    ];
    let chars: Vec<char> = key.chars().collect();
    let mut norm = String::with_capacity(key.len() + 4);
    for (i, &ch) in chars.iter().enumerate() {
        if !ch.is_ascii_alphanumeric() { norm.push('_'); continue; }
        let prev = i.checked_sub(1).map(|j| chars[j]);
        let next_lower = chars.get(i + 1).is_some_and(|c| c.is_ascii_lowercase());
        if ch.is_ascii_uppercase() && prev.is_some_and(|p| p.is_ascii_lowercase() || p.is_ascii_digit() || (p.is_ascii_uppercase() && next_lower)) {
            norm.push('_');
        }
        norm.push(ch.to_ascii_lowercase());
    }
    let parts: Vec<&str> = norm.split('_').filter(|p| !p.is_empty()).collect();
    if BENIGN.contains(&parts.join("_").as_str()) { return false; }
    let compact: String = parts.concat();
    ["apikey", "privatekey", "signingkey", "accesskey", "authtoken", "accesstoken"].iter().any(|s| compact.contains(s))
        || parts.windows(2).any(|w| w[1] == "key" && matches!(w[0], "api" | "private" | "signing" | "access"))
        || parts.iter().any(|p| matches!(*p, "token" | "tokens" | "password" | "passwd" | "passphrase" | "secret"
            | "secrets" | "authorization" | "bearer" | "cookie" | "cookies" | "credential" | "credentials" | "jwt"))
}

fn is_valid_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn ct_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b.iter()).fold(0u8, |acc, (&x, &y)| acc | (x ^ y)) == 0
}

fn hash_str(h: &mut Sha256, s: &str) {
    h.update((s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

fn hash_str_slice(h: &mut Sha256, items: &[String]) {
    h.update((items.len() as u64).to_le_bytes());
    for item in items { hash_str(h, item); }
}

fn write_canonical_json(value: &Value, buf: &mut Vec<u8>) {
    match value {
        Value::Object(map) => {
            let sorted: BTreeMap<&str, &Value> = map.iter().map(|(k, v)| (k.as_str(), v)).collect();
            buf.push(b'{');
            for (i, (k, v)) in sorted.into_iter().enumerate() {
                if i > 0 { buf.push(b','); }
                let _ = serde_json::to_writer(&mut *buf, k);
                buf.push(b':');
                write_canonical_json(v, buf);
            }
            buf.push(b'}');
        }
        Value::Array(items) => {
            buf.push(b'[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 { buf.push(b','); }
                write_canonical_json(item, buf);
            }
            buf.push(b']');
        }
        scalar => { let _ = serde_json::to_writer(&mut *buf, scalar); }
    }
}

fn hex_encode_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod pol4_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn normalize_tool_name_catches_dash_colons_and_mcp_synth_prefix() {
        for h in [
            "mcp_synth_produce-present", "mcp_synth_synth_produce_present",
            "synth::produce::present", "mcp::synth::produce-present",
            "mcp_synth_convert-3d", "synth::compile::q42", "capability::invoke",
        ] {
            assert!(is_authoring_host_call(h), "expected authoring call: {h}");
            assert!(!is_discovery_tool(h), "authoring must not be discovery: {h}");
        }
        for d in [
            "mcp_synth_find", "mcp_synth_synth_find", "mcp_synth_operations",
            "mcp_synth_ontology_morphisms", "mcp_synth_capabilities", "synth::find",
        ] {
            assert!(is_discovery_tool(d), "expected discovery tool: {d}");
            assert!(!is_authoring_host_call(d), "discovery must not be authoring: {d}");
        }
        let sha = compute_input_origin_sha256(b"pol4");
        let mut rec = ToolTraceRecorder::new("sess-pol4");
        rec.record(ToolTraceEventInput { timestamp_unix_ms: 1, tool_name: "mcp_synth_produce-present".into(), host_kind: "synth_mcp".into(), is_diagnostic_call: true, schema_valid: true, input_origin_sha256: sha.clone(), output_handle_ids: vec![], discovery_query: None, discovery_hits: vec![] }).unwrap();
        rec.record(ToolTraceEventInput { timestamp_unix_ms: 2, tool_name: "mcp_synth_find".into(), host_kind: "synth_mcp".into(), is_diagnostic_call: true, schema_valid: true, input_origin_sha256: sha, output_handle_ids: vec![], discovery_query: Some("manifold".into()), discovery_hits: vec!["compile_10d_pbr".into()] }).unwrap();
        assert_eq!(compute_discovery_hit_overlap(rec.events(), &["compile_10d_pbr"]), 0);
    }

    #[test]
    fn redacts_plural_tokens_and_accesstoken_while_preserving_benign_metrics() {
        let raw = json!({
            "access_tokens": "sec-1", "auth_tokens": "sec-2", "accessTokens": "sec-3",
            "accesstoken": "sec-4", "xAccessToken": "sec-5", "tokens": "sec-6",
            "token_count": 1, "token_budget": 2, "tokens_in": 3, "tokens_out": 4,
            "max_token": 5, "max_tokens": 6, "prompt_tokens": 7, "completion_tokens": 8,
            "total_tokens": 9, "token_limit": 10, "token_churn_ratio_bps": 11,
        });
        let red = redact_secret_fields(&raw);
        for k in ["access_tokens", "auth_tokens", "accessTokens", "accesstoken", "xAccessToken", "tokens"] {
            assert_eq!(red[k], REDACTED_VALUE, "expected redaction for {k}");
        }
        for (k, v) in [
            ("token_count", 1), ("token_budget", 2), ("tokens_in", 3), ("tokens_out", 4),
            ("max_token", 5), ("max_tokens", 6), ("prompt_tokens", 7), ("completion_tokens", 8),
            ("total_tokens", 9), ("token_limit", 10), ("token_churn_ratio_bps", 11),
        ] {
            assert_eq!(red[k], v, "benign metric must be preserved: {k}");
        }
    }
}
