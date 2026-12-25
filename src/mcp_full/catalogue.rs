// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use qualia_mcp::authoring::AuthoringBackend;

/// Return the JSON catalogue of all tools exposed by `synth mcp`.
pub fn catalogue_json() -> Value {
    let tools = StandaloneSynthMcp::default().tools();
    let asset_operations = crate::production::assets::catalogue();
    #[cfg(not(target_arch = "wasm32"))]
    let story_tools = crate::story::story_mcp_tools().len();
    #[cfg(target_arch = "wasm32")]
    let story_tools = 0usize;
    json!({
        "schema": "synth.comprehensive-mcp/v1",
        "total_tools": tools.len(),
        "synth_tools": StandaloneSynthMcp::synth_tools().len(),
        "story_tools": story_tools,
        "qualia_engine_tools": qualia_engine_authoring_tools().len(),
        "admitted_morphisms": crate::production::assets::OPERATIONS.len(),
        "identifier_safe_for_fastmcp": tools.iter().all(|t| !t.name.contains('.')),
        "tools": tools,
        "asset_operations": asset_operations,
    })
}
