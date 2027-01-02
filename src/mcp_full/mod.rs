// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Comprehensive MCP bridge uniting QualiaDB's full 92-tool `qualia-mcp` suite
//! (`engine-tools`) with Synth's categorical ontology, VibeScript production,
//! and Antigravity HTML presentation (`synth.presentation-html/v1`).

use crate::NativeOutputRoot;
use qualia_mcp::{
    authoring::{AuthoringBackend, AuthoringTool, ProtocolLimits, ToolError},
    dispatch::enforce_fiduciary_tool_dispatch,
    registry::stable_mcp_tools,
    types::{McpIntentFrame, RawToolPayload},
};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[cfg(not(target_arch = "wasm32"))]
pub mod bioportal;
mod catalog;
mod catalogue;
#[cfg(not(target_arch = "wasm32"))]
pub mod colab;
mod contracts;
mod dispatch;
pub mod gamification;
mod production;
#[cfg(not(target_arch = "wasm32"))]
pub mod q42;
mod registry;
#[cfg(test)]
mod tests;
pub mod tool_trace;

pub use catalogue::catalogue_json;

/// Convert `qualia_mcp::stable_mcp_tools()` descriptors into `AuthoringTool` entries.
pub fn qualia_engine_authoring_tools() -> Vec<AuthoringTool> {
    stable_mcp_tools()
        .iter()
        .map(|desc| {
            let schema: Value = serde_json::from_str(desc.input_schema)
                .unwrap_or_else(|_| json!({"type": "object", "properties": {}}));
            AuthoringTool {
                name: desc.name.to_owned(),
                description: desc.description.to_owned(),
                input_schema: schema,
            }
        })
        .collect()
}

/// Dispatch a tool call to `qualia_mcp::dispatch::enforce_fiduciary_tool_dispatch`
/// and normalize the output into a JSON object for `AuthoringServer`.
pub fn dispatch_qualia_engine_tool(name: &str, value: &Value) -> Option<Result<Value, ToolError>> {
    let normalized = name.replace('.', "_");
    let exists = stable_mcp_tools()
        .iter()
        .any(|t| t.name == name || t.name == normalized);
    if !exists {
        return None;
    }
    let tool_id = if stable_mcp_tools().iter().any(|t| t.name == name) {
        name
    } else {
        normalized.as_str()
    };
    let raw_args = serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec());
    let intent = McpIntentFrame::default();
    let payload = RawToolPayload {
        tool_name: tool_id.as_bytes(),
        arguments_raw: &raw_args,
    };
    Some(match enforce_fiduciary_tool_dispatch(payload, &intent) {
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(map)) => Ok(Value::Object(map)),
            Ok(other) => Ok(json!({ "status": "ok", "tool": tool_id, "result": other })),
            Err(_) => Ok(json!({ "status": "ok", "tool": tool_id, "text": text })),
        },
        Err(err) => {
            use qualia_mcp::types::McpSystemError as E;
            let code = match &err {
                E::InvalidParameters | E::ParseError => "invalid_arguments",
                E::ToolNotFound => "unknown_operation",
                E::ToolNotReady | E::FeatureNotEnabled => "operation_unavailable",
                E::ExecutionFailed(_) => "execution_failed",
                E::SanctuaryGateTriggered | E::IntentFrameViolation => "permission_denied",
            };
            let message: String = err.to_string().chars().take(3500).collect();
            Err(ToolError::new(code, message))
        }
    })
}

/// Standalone comprehensive MCP backend for `synth mcp` (Antigravity IDE, Antigravity 2.0,
/// and `vendor/antigravity-sdk-python` `McpStdioServer`), exposing all 92 QualiaDB MCP
/// tools plus Synth's standalone capabilities, ontology, and HTML presentation tools.
pub struct StandaloneSynthMcp {
    output_root: Option<NativeOutputRoot>,
    input_root: Option<production::InputRoot>,
    tool_trace: tool_trace::ToolTraceRecorder,
}

impl Default for StandaloneSynthMcp {
    fn default() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static TRACE_SESSION_SEQ: AtomicU64 = AtomicU64::new(1);
        let seq = TRACE_SESSION_SEQ.fetch_add(1, Ordering::Relaxed);
        Self {
            output_root: None,
            input_root: None,
            tool_trace: tool_trace::ToolTraceRecorder::new(format!("synth-mcp-{seq}")),
        }
    }
}

impl StandaloneSynthMcp {
    pub fn with_input_root(mut self, root: &Path) -> Result<Self, String> {
        self.input_root = Some(production::InputRoot::admit(root)?);
        Ok(self)
    }
    pub fn with_output_root(mut self, root: NativeOutputRoot) -> Self {
        self.output_root = Some(root);
        self
    }

    /// Operator-configured native directory (`SYNTH_OUTPUT_ROOT` or `~/.synth/workspace.json`). Unset means writes are refused.
    pub fn from_process_env() -> Result<Self, String> {
        crate::session_admission::init_gpu_policy_on_startup();
        let mut mcp = Self::default();
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(out_dir) = crate::operator::workspace::effective_output_root() {
                mcp.output_root = Some(NativeOutputRoot::admit(&out_dir)?);
            }
            if let Some(in_dir) = crate::operator::workspace::effective_input_root() {
                mcp.input_root = Some(production::InputRoot::admit(&in_dir)?);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            if let Ok(raw) = std::env::var("SYNTH_OUTPUT_ROOT") {
                if !raw.trim().is_empty() {
                    mcp.output_root = Some(NativeOutputRoot::admit(Path::new(raw.trim()))?);
                }
            }
            if let Ok(raw) = std::env::var("SYNTH_INPUT_ROOT") {
                if !raw.trim().is_empty() {
                    mcp.input_root = Some(production::InputRoot::admit(Path::new(raw.trim()))?);
                }
            }
        }
        Ok(mcp)
    }

    pub fn tool_trace_events(&self) -> &[tool_trace::ToolTraceEvent] {
        self.tool_trace.events()
    }

    pub fn record_tool_trace_event(
        &mut self,
        name: &str,
        input_origin_sha256: String,
        is_discovery: bool,
        discovery_query: Option<String>,
        result: &Result<Value, ToolError>,
    ) {
        let timestamp_unix_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let discovery_hits = if is_discovery {
            extract_discovery_hits(result)
        } else {
            Vec::new()
        };
        let output_handle_ids = result
            .as_ref()
            .ok()
            .and_then(|v| v.get("handle_id").and_then(Value::as_str))
            .map(|h| vec![h.to_owned()])
            .unwrap_or_default();
        let _ = self.tool_trace.record(tool_trace::ToolTraceEventInput {
            timestamp_unix_ms,
            tool_name: name.trim().to_owned(),
            host_kind: "synth_mcp".to_owned(),
            is_diagnostic_call: is_discovery,
            schema_valid: result.is_ok(),
            input_origin_sha256,
            output_handle_ids,
            discovery_query,
            discovery_hits,
        });
    }

    fn confined_destination(&self, name: &str, ext: &str, err_msg: &str) -> Result<PathBuf, ToolError> {
        let root = self.output_root.as_ref().ok_or_else(|| {
            ToolError::new(
                "native_output_unconfigured",
                "Native output destination not configured",
            )
        })?;
        root.destination_with_ext(name, ext, err_msg)
            .map_err(|e| ToolError::new("native_output_refused", e))
    }
}

impl AuthoringBackend for StandaloneSynthMcp {
    fn instructions(&self) -> Option<String> {
        Some(crate::agent_index::mcp_instructions(
            self.input_root.is_some(),
            self.output_root.is_some(),
        ))
    }
    fn tools(&self) -> Vec<AuthoringTool> {
        let mut all = Self::synth_tools();
        all.extend(gamification::gamification_authoring_tools());
        #[cfg(not(target_arch = "wasm32"))]
        all.extend(crate::story::story_mcp_tools());
        all.extend(qualia_engine_authoring_tools());
        all
    }

    fn call(&mut self, name: &str, args: Value) -> Result<Value, ToolError> {
        let input_origin_sha256 = tool_trace::hash_redacted_json(&args);
        let is_discovery = tool_trace::is_discovery_tool(name);
        let discovery_query = if is_discovery {
            args.get("q").and_then(Value::as_str).map(str::to_owned)
        } else {
            None
        };
        let result = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if let Some(gam_res) = gamification::dispatch_gamification_tool(name, &args) {
                gam_res
            } else {
                self.call_inner(name, args)
            }
        })) {
            Ok(res) => res,
            Err(_) => Err(ToolError::new(
                "internal_panic",
                format!("Tool `{name}` caught an internal panic; MCP daemon remains online"),
            )),
        };
        self.record_tool_trace_event(
            name,
            input_origin_sha256,
            is_discovery,
            discovery_query,
            &result,
        );
        #[cfg(not(target_arch = "wasm32"))]
        {
            let detail = result.as_ref().err().map(|e| e.message.as_str());
            crate::operator::record_event(name, result.is_ok(), detail);
        }
        result
    }
}

fn extract_discovery_hits(result: &Result<Value, ToolError>) -> Vec<String> {
    let Ok(val) = result else {
        return Vec::new();
    };
    let mut hits = Vec::new();
    for key in ["morphisms", "operations", "tools"] {
        if let Some(arr) = val.get(key).and_then(Value::as_array) {
            for item in arr.iter().take(64) {
                let id = item
                    .get("id")
                    .or_else(|| item.get("name"))
                    .and_then(Value::as_str);
                if let Some(s) = id.map(str::trim).filter(|s| !s.is_empty()) {
                    hits.push(s.to_owned());
                }
            }
        }
    }
    hits
}

/// Bounded standalone transport for the combined tool and full operation catalog.
/// Authoring admits result objects at one eighth of the wire budget before making
/// text+structured copies. The 1,300-morphism operation catalog (with full explicit
/// `ParamSpec` and QUDT v3.5.3 bounds) fits comfortably inside a 48 MiB wire budget
/// (6 MiB single-result ceiling at 1/8 framing) while keeping smaller test budgets
/// (such as 2 MiB) cleanly enforced.
pub fn comprehensive_protocol_limits() -> ProtocolLimits {
    ProtocolLimits {
        max_message_bytes: 48 * 1024 * 1024,
        max_tools: 160,
        max_id_bytes: 256,
    }
}

/// Run the standalone stdio MCP server (`synth mcp`) exposing all Synth + QualiaDB MCP tools.
pub fn run_standalone_stdio() -> Result<(), String> {
    qualia_mcp::authoring::run_stdio(
        StandaloneSynthMcp::from_process_env()?,
        comprehensive_protocol_limits(),
    )
    .map_err(|e| format!("Synth MCP transport ended: {e}"))
}
