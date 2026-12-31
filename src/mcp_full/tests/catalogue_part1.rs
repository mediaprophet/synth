// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use qualia_mcp::authoring::AuthoringBackend;

#[test]
fn operations_and_catalogue_match_live_ontology_including_packing() {
    let expected = crate::production::assets::OPERATIONS.len();
    assert_eq!(crate::production::assets::ontology::MORPHISMS.len(), expected);
    let catalogue = crate::production::assets::catalogue();
    let operations = catalogue["operations"]
        .as_array()
        .expect("catalogue operations array");
    assert_eq!(operations.len(), expected);
    assert_eq!(catalogue["count"], expected);
    assert!(
        packing_ids_present(operations),
        "live catalogue must include packing morphisms {PACKING_MORPHISMS:?}"
    );

    let tools = StandaloneSynthMcp::synth_tools();
    assert!(
        tools.iter().any(|t| t.name == "synth_find"),
        "synth_find must be advertised so agents can keyword-search morphisms"
    );
    assert!(
        tools.iter().any(|t| t.name == "synth_compile_q42"),
        "synth_compile_q42 must be advertised so sourced RDF can seal to .q42"
    );
    assert!(
        tools.iter().any(|t| t.name == "synth_operation_contracts"),
        "synth_operation_contracts must be advertised"
    );
    assert!(
        tools.iter().any(|t| t.name == "synth_operator_status"),
        "synth_operator_status must be advertised"
    );
    assert!(
        tools.iter().any(|t| t.name == "synth_production_rules"),
        "synth_production_rules must be advertised"
    );
    assert!(
        tools.iter().any(|t| t.name == "synth_bookmarks"),
        "synth_bookmarks must be advertised for RDF/SPARQL semantic bookmarks"
    );
    assert!(
        tools.iter().any(|t| t.name == "synth_jobs"),
        "synth_jobs must be advertised for the downloader and scheduler"
    );
    assert!(
        tools.iter().any(|t| t.name == "synth_update"),
        "synth_update must be advertised for signed GitHub releases"
    );
    let morphisms = tools
        .iter()
        .find(|t| t.name == "synth_ontology_morphisms")
        .expect("synth_ontology_morphisms");
    let operations_tool = tools
        .iter()
        .find(|t| t.name == "synth_operations")
        .expect("synth_operations");
    assert!(morphisms.description.contains(&format!("{expected} asset production morphisms")));
    assert!(operations_tool.description.contains(&format!("{expected} admitted")));

    let mut mcp = StandaloneSynthMcp::default();
    let found = mcp.call("synth_find", json!({"q": "xpbd"})).unwrap();
    assert_eq!(found["schema"], "synth.find/v1");
    assert!(found["morphisms"].as_array().unwrap().iter().any(|m| {
        m["id"] == "hypermedia.kinetics.step_island_xpbd"
    }));
    let ops_q = mcp
        .call("synth_operations", json!({"q": "xpbd", "limit": 20}))
        .unwrap();
    assert!(ops_q["count"].as_u64().unwrap() >= 1);
    assert!(ops_q["count"].as_u64().unwrap() < expected as u64);
    let live_ops = mcp.call("synth_operations", json!({})).unwrap();
    assert_eq!(live_ops["count"], expected);
    assert_eq!(live_ops["returned"], 40);
    assert_eq!(live_ops["limit"], 40);
    assert_eq!(live_ops["next_offset"], 40);
    assert_eq!(live_ops["operations"].as_array().unwrap().len(), 40);
    let live_ops_full = mcp
        .call("synth_operations", json!({"detail": "full", "limit": expected}))
        .unwrap();
    let live_ops_arr = live_ops_full["operations"].as_array().unwrap();
    assert_eq!(live_ops_arr.len(), expected);
    assert!(packing_ids_present(live_ops_arr));
    let live_morphisms = mcp
        .call("synth_ontology_morphisms", json!({}))
        .unwrap();
    assert_eq!(live_morphisms["count"], expected);
    assert_eq!(live_morphisms["morphisms"].as_array().unwrap().len(), 40);
    let live_morphisms_full = mcp
        .call(
            "synth_ontology_morphisms",
            json!({"detail": "full", "limit": expected}),
        )
        .unwrap();
    assert_eq!(live_morphisms_full["morphisms"].as_array().unwrap().len(), expected);
    assert!(packing_ids_present(
        live_morphisms_full["morphisms"].as_array().unwrap()
    ));

    let mcp_tools = catalogue_json();
    assert_eq!(mcp_tools["admitted_morphisms"], expected);
    let mcp_ops = mcp_tools["asset_operations"]["operations"]
        .as_array()
        .expect("mcp-tools asset_operations");
    assert_eq!(mcp_ops.len(), expected);
    assert!(
        packing_ids_present(mcp_ops),
        "mcp-tools JSON total must include packing morphisms"
    );
}

#[test]
fn produce_present_schema_caps_source_and_out_hmc_pattern() {
    let tool = StandaloneSynthMcp::synth_tools()
        .into_iter()
        .find(|t| t.name == "synth_produce_present")
        .unwrap();
    let props = &tool.input_schema["properties"];
    assert_eq!(
        props["source"]["maxLength"],
        4 * 1024 * 1024
    );
    assert_eq!(tool.input_schema["oneOf"], json!([{ "required": ["source"] }, { "required": ["source_path"] }]));
    assert_eq!(props["out_hmc"]["maxLength"], 96);
    let pattern = props["out_hmc"]["pattern"].as_str().unwrap();
    assert!(pattern.contains("hmc"));
    assert!(pattern.contains("A-Za-z0-9"));
}

#[test]
fn produce_present_refuses_writes_without_native_root() {
    let mut mcp = StandaloneSynthMcp::default();
    let err = mcp
        .call(
            "synth_produce_present",
            json!({"source": SOURCE, "out_hmc": "note.hmc"}),
        )
        .unwrap_err();
    assert_eq!(err.code, "native_output_unconfigured");
    let default_ok = mcp
        .call("synth_produce_present", json!({"source": SOURCE}))
        .unwrap();
    assert_eq!(default_ok["strict_replay_verified"], false);
    let ok = mcp
        .call(
            "synth_produce_present",
            json!({"source": SOURCE, "strict_replay": true}),
        )
        .unwrap();
    assert_eq!(ok["strict_replay_verified"], true);
}

#[test]
fn produce_present_writes_through_native_output_root_create_only() {
    let dir = unique_dir();
    let mut mcp = StandaloneSynthMcp::default()
        .with_output_root(NativeOutputRoot::admit(&dir).unwrap());
    let result = mcp
        .call(
            "synth_produce_present",
            json!({
                "source": SOURCE,
                "out_hmc": "note.hmc",
                "present_html": "note.html"
            }),
        )
        .unwrap();
    assert_eq!(Path::new(result["saved_hmc"].as_str().unwrap()), dir.canonicalize().unwrap().join("note.hmc"));
    assert!(dir.join("note.hmc").is_file());
    assert!(dir.join("note.html").is_file());
    let confined_html = dir
        .join("note.html")
        .canonicalize()
        .unwrap()
        .display()
        .to_string();
    assert_eq!(result["presentation_html"], confined_html);
    let hint = result["antigravity_embed_hint"].as_str().unwrap();
    let src = hint
        .strip_prefix("<agent-embed src=\"")
        .and_then(|s| s.strip_suffix("\"></agent-embed>"))
        .unwrap_or(hint);
    assert!(
        !src.contains("?/C:"),
        "embed hint must not contain verbatim ?/C:, got {hint}"
    );
    #[cfg(windows)]
    assert!(
        src.starts_with("file:///C:"),
        "Windows embed hint must start with file:///C:, got {hint}"
    );
    #[cfg(not(windows))]
    assert!(
        src.starts_with(&format!(
            "file:///{}",
            confined_html.trim_start_matches('/')
        )),
        "unix embed hint must be file:/// + abs path, got {hint}"
    );
    let create_only = mcp
        .call(
            "synth_produce_present",
            json!({"source": SOURCE, "out_hmc": "note.hmc"}),
        )
        .unwrap_err();
    assert_eq!(create_only.code, "native_output_refused");
    let traversal = mcp
        .call(
            "synth_produce_present",
            json!({"source": SOURCE, "out_hmc": "../escape.hmc"}),
        )
        .unwrap_err();
    assert_eq!(traversal.code, "native_output_refused");
    let nested = mcp
        .call(
            "synth_produce_present",
            json!({"source": SOURCE, "out_hmc": "nested/dir.hmc"}),
        )
        .unwrap_err();
    assert_eq!(nested.code, "native_output_refused");
    let win_slash = mcp
        .call(
            "synth_produce_present",
            json!({"source": SOURCE, "out_hmc": r"..\escape.hmc"}),
        )
        .unwrap_err();
    assert_eq!(win_slash.code, "native_output_refused");
    assert!(!dir.join("escape.hmc").exists());
    assert!(!dir.parent().unwrap().join("escape.hmc").exists());
    let _ = std::fs::remove_dir_all(dir);
}
