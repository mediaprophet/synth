// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use serde_json::json;

const ALL_AUTHORING_HOSTS: &[&str] = &[
    "synth_produce_present", "produce_present", "vibe_invoke", "capability_invoke",
    "capability.invoke", "synth_convert_3d", "synth_colab", "synth_compile_q42",
    "synth_qprod", "synth_cook_dag", "synth_upgrade_assets", "synth_h6_master_export",
    "synth_burst_offload", "synth_auto_realism", "vibe_eval", "vibe_compile",
];

const ALL_DISCOVERY_TOOLS: &[&str] = &[
    "synth_find", "find", "synth_operation_contracts", "operation_contracts",
    "synth_operations", "synth_ontology_morphisms", "synth_ontology_categories",
    "synth_capabilities", "vibe_catalog",
];

fn sample(name: &str, query: Option<&str>, hits: &[&str]) -> ToolTraceEventInput {
    ToolTraceEventInput {
        timestamp_unix_ms: 1_798_861_200_000, tool_name: name.to_owned(), host_kind: "synth_mcp".to_owned(),
        is_diagnostic_call: query.is_some(), schema_valid: true,
        input_origin_sha256: compute_input_origin_sha256(name.as_bytes()),
        output_handle_ids: vec!["h1".to_owned()], discovery_query: query.map(str::to_owned),
        discovery_hits: hits.iter().map(|s| (*s).to_owned()).collect(),
    }
}

#[test]
fn chain_integrity_tamper_splice_and_deletion() {
    assert!(verify_chain(&[]).is_ok());
    let mut rec = ToolTraceRecorder::new("sess-1");
    rec.record(sample("synth_find", Some("manifold"), &["compile_10d_pbr"])).unwrap();
    rec.record(sample("synth_produce_present", None, &[])).unwrap();
    rec.record(sample("synth_verify_outputs", None, &[])).unwrap();
    assert_eq!(rec.events()[0].prev_entry_sha256, GENESIS_PREV_SHA256);
    assert!(verify_chain(rec.events()).is_ok());

    let mut bad_hex = sample("x", None, &[]); bad_hex.input_origin_sha256 = "not-hex".to_owned();
    assert!(rec.record(bad_hex).is_err());
    let mut tampered = rec.events().to_vec(); tampered[1].tool_name = "fake_tool".to_owned();
    assert!(verify_chain(&tampered).is_err());
    let mut bad_schema = rec.events().to_vec();
    bad_schema[0].schema = "synth.tool-trace/v9".to_owned();
    bad_schema[0].entry_sha256 = compute_entry_sha256(&bad_schema[0]);
    assert!(verify_chain(&bad_schema).is_err());
    let mut upper = rec.events().to_vec(); upper[0].entry_sha256 = upper[0].entry_sha256.to_ascii_uppercase();
    assert!(verify_chain(&upper).is_err());
    let mut splice_rec = ToolTraceRecorder::new("sess-other");
    let s0 = splice_rec.record(sample("a", None, &[])).unwrap();
    let mut s1 = rec.events()[1].clone();
    s1.prev_entry_sha256 = s0.entry_sha256.clone(); s1.entry_sha256 = compute_entry_sha256(&s1);
    assert!(verify_chain(&[s0, s1]).unwrap_err().contains("cross-session"));
    assert!(verify_chain(&rec.events()[1..]).is_err());
    let mut mid_del = rec.events().to_vec(); mid_del.remove(1);
    assert!(verify_chain(&mid_del).is_err());
}

#[test]
fn secret_redaction_and_canonical_hashing() {
    let raw = json!({
        "q": "xpbd", "api_key": "sk-live-1", "tokenizer": "utf8",
        "token_count": 120, "token_budget": 4096, "tokens_in": 100, "tokens_out": 20,
        "max_tokens": 2048, "prompt_tokens": 80, "completion_tokens": 40, "tokenBudget": 8192,
        "nested": {
            "apiKey": "sk-live-2", "x-auth-token": "tok-1", "clientSecret": "sec-1",
            "password": "pw", "Authorization": "Bearer abc", "private_key": "pk-1",
            "signingKey": "sk-sign", "access_key": "ak-1", "bearer": "br-1",
            "set-cookie": "sid=1", "credential": "cred-1", "jwt": "eyJ.a.b",
            "HTTPAuthorization": "Basic xyz", "xAUTHTOKEN": "xtok-1"
        },
        "arr": [{ "secret": "s2", "safe": "ok" }]
    });
    let s = serde_json::to_string(&redact_secret_fields(&raw)).unwrap();
    for leaked in ["sk-live-1", "sk-live-2", "tok-1", "sec-1", "pw", "Bearer abc", "s2",
                   "pk-1", "sk-sign", "ak-1", "br-1", "sid=1", "cred-1", "eyJ.a.b", "Basic xyz", "xtok-1"] {
        assert!(!s.contains(leaked), "leaked secret: {leaked}");
    }
    for kept in ["\"tokenizer\":\"utf8\"", "\"safe\":\"ok\"", "\"token_count\":120",
                 "\"token_budget\":4096", "\"tokens_in\":100", "\"tokens_out\":20",
                 "\"max_tokens\":2048", "\"prompt_tokens\":80", "\"completion_tokens\":40", "\"tokenBudget\":8192"] {
        assert!(s.contains(kept), "benign metric redacted: {kept}");
    }
    assert_ne!(hash_redacted_json(&json!({"token_count": 100})), hash_redacted_json(&json!({"token_count": 50000})));
    assert_eq!(hash_redacted_json(&raw), hash_redacted_json(&json!({
        "tokenizer": "utf8", "token_count": 120, "token_budget": 4096, "tokens_in": 100, "tokens_out": 20,
        "max_tokens": 2048, "prompt_tokens": 80, "completion_tokens": 40, "tokenBudget": 8192,
        "arr": [{ "safe": "ok", "secret": "other" }],
        "nested": { "Authorization": "x", "password": "y", "clientSecret": "z", "x-auth-token": "w", "apiKey": "v",
                    "private_key": "1", "signingKey": "2", "access_key": "3", "bearer": "4",
                    "set-cookie": "5", "credential": "6", "jwt": "7", "HTTPAuthorization": "8", "xAUTHTOKEN": "9" },
        "api_key": "u", "q": "xpbd"
    })));
}

#[test]
fn discovery_hit_overlap_defeats_noise_and_post_hoc_spam() {
    let mut rec = ToolTraceRecorder::new("sess-2");
    rec.record(sample("synth_find", Some("x"), &["xpbd"])).unwrap();
    rec.record(sample("synth_find", Some("é"), &["accent_bypass"])).unwrap();
    rec.record(sample("synth_find", Some("manifold"), &["compile_10d_pbr", "unwrap_slim"])).unwrap();
    let mut invalid = sample("synth_find", Some("bad"), &["bake_mesh_maps_cage"]);
    invalid.schema_valid = false;
    rec.record(invalid).unwrap();
    rec.record(sample("late_op", None, &[])).unwrap();
    rec.record(sample("synth_find", Some("late"), &["late_op"])).unwrap();
    rec.record(sample("synth_produce_present", None, &[])).unwrap();
    let invoked = ["compile_10d_pbr", "compile_10d_pbr", "xpbd", "accent_bypass", "bake_mesh_maps_cage", "late_op"];
    assert_eq!(compute_discovery_hit_overlap(rec.events(), &invoked), 1);
}

#[test]
fn h01a_blocks_fake_diagnostic_flag_on_authoring_host() {
    let m = "compile_10d_pbr";
    let mut rec = ToolTraceRecorder::new("sess-h01a");
    let mut spoof = sample("synth_produce_present", None, &[]);
    spoof.is_diagnostic_call = true;
    rec.record(spoof).unwrap();
    rec.record(sample("synth_find", Some("manifold"), &[m])).unwrap();
    let mut real = sample("synth_produce_present", None, &[]);
    real.is_diagnostic_call = false;
    rec.record(real).unwrap();
    assert!(verify_chain(rec.events()).is_ok());
    assert_eq!(compute_discovery_hit_overlap(rec.events(), &[m]), 0);
}

#[test]
fn h01b_blocks_empty_query_and_self_discovery_spoofs() {
    let m = "compile_10d_pbr";
    // Sub-vector 1: empty discovery_query on authoring host at seq=0.
    let mut empty_q = ToolTraceRecorder::new("sess-h01b-empty");
    let mut ev0 = sample("synth_produce_present", Some(""), &[]);
    ev0.is_diagnostic_call = false;
    empty_q.record(ev0).unwrap();
    empty_q.record(sample("synth_find", Some("manifold"), &[m])).unwrap();
    empty_q.record(sample("synth_produce_present", None, &[])).unwrap();
    assert!(verify_chain(empty_q.events()).is_ok());
    assert_eq!(compute_discovery_hit_overlap(empty_q.events(), &[m]), 0);

    // Sub-vector 2: self-discovery spoof with zero real discovery calls.
    let mut self_disc = ToolTraceRecorder::new("sess-h01b-self");
    let mut spoof = sample("synth_produce_present", Some("manifold"), &[m]);
    spoof.is_diagnostic_call = false;
    self_disc.record(spoof).unwrap();
    self_disc.record(sample("synth_produce_present", None, &[])).unwrap();
    assert!(verify_chain(self_disc.events()).is_ok());
    assert_eq!(compute_discovery_hit_overlap(self_disc.events(), &[m]), 0);

    // Unlisted non-discovery tool cannot self-grant discovery or hide behind spoofed flags.
    let mut unlisted = ToolTraceRecorder::new("sess-h01b-unlisted");
    unlisted.record(sample("custom_tool", Some("manifold"), &[m])).unwrap();
    let mut late = sample("late_op", Some("spoof"), &["late_op"]);
    late.is_diagnostic_call = true;
    unlisted.record(late).unwrap();
    unlisted.record(sample("synth_find", Some("late"), &["late_op"])).unwrap();
    unlisted.record(sample("synth_produce_present", None, &[])).unwrap();
    assert_eq!(compute_discovery_hit_overlap(unlisted.events(), &[m, "late_op"]), 0);
}

#[test]
fn all_16_authoring_hosts_and_case_variants_block_post_hoc_and_spoofs() {
    let m = "hypermedia.manifold.compile_10d_pbr";
    assert_eq!(ALL_AUTHORING_HOSTS.len(), 16);
    assert_eq!(ALL_DISCOVERY_TOOLS.len(), 9);
    for host in ALL_AUTHORING_HOSTS {
        assert!(is_authoring_host_call(host), "missing authoring host: {host}");
        assert!(!is_discovery_tool(host), "overlap with discovery list: {host}");
        for variant in [(*host).to_owned(), format!("  {}  ", host.to_ascii_uppercase())] {
            // Plain post-hoc.
            let mut r = ToolTraceRecorder::new("sess-host");
            r.record(sample(&variant, None, &[])).unwrap();
            r.record(sample("synth_find", Some(m), &[m])).unwrap();
            assert_eq!(compute_discovery_hit_overlap(r.events(), &[m]), 0, "post-hoc bypass via {variant}");

            // Fake diagnostic flag + empty query + self-discovery spoof.
            let mut spoof = ToolTraceRecorder::new("sess-spoof");
            let mut e0 = sample(&variant, Some("manifold"), &[m]);
            e0.is_diagnostic_call = true;
            spoof.record(e0).unwrap();
            spoof.record(sample("synth_find", Some(m), &[m])).unwrap();
            spoof.record(sample("synth_produce_present", None, &[])).unwrap();
            assert_eq!(compute_discovery_hit_overlap(spoof.events(), &[m]), 0, "spoof bypass via {variant}");
        }
    }
    // Every allow-listed discovery tool works when strictly prior to authoring.
    for disc in ALL_DISCOVERY_TOOLS {
        assert!(is_discovery_tool(disc), "missing discovery tool: {disc}");
        assert!(!is_authoring_host_call(disc), "overlap with authoring list: {disc}");
        let mut r = ToolTraceRecorder::new("sess-disc");
        let mut d0 = sample(&format!("  {}  ", disc.to_ascii_uppercase()), Some("manifold"), &[m]);
        d0.is_diagnostic_call = false; // classification relies on tool_name, not flag
        r.record(d0).unwrap();
        r.record(sample("synth_produce_present", None, &[])).unwrap();
        assert_eq!(compute_discovery_hit_overlap(r.events(), &[m]), 1, "discovery failed for {disc}");
    }
    let mut untraced = ToolTraceRecorder::new("sess-none");
    untraced.record(sample("synth_find", Some(m), &[m])).unwrap();
    assert_eq!(compute_discovery_hit_overlap(untraced.events(), &[m]), 0);
}

#[test]
fn jsonl_round_trip_and_file_tamper() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("trace").join("session.jsonl");
    let mut rec = ToolTraceRecorder::with_file_sink("sess-rt", &path).unwrap();
    rec.record_with_json_args(sample("synth_find", Some("gis"), &["erode_geomorphic"]), &json!({"api_key": "secret-val", "q": "gis"})).unwrap();
    let ev2 = rec.record(sample("synth_verify_outputs", None, &[])).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert!(!text.contains("secret-val"));
    let loaded = read_jsonl(&path).unwrap();
    assert_eq!(loaded.len(), 2);
    assert!(verify_chain(&loaded).is_ok());

    let extra_path = dir.path().join("standalone.jsonl");
    append_to_file(&extra_path, &ev2).unwrap();
    assert_eq!(read_jsonl(&extra_path).unwrap(), vec![ev2]);

    fs::write(&path, text.replace("erode_geomorphic", "forged_hit")).unwrap();
    assert!(verify_chain(&read_jsonl(&path).unwrap()).is_err());
}

#[test]
fn with_file_sink_rejects_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("existing.jsonl");
    fs::write(&path, "{\"existing\":true}\n").unwrap();
    assert!(ToolTraceRecorder::with_file_sink("sess-dup", &path).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "{\"existing\":true}\n");
    let empty = dir.path().join("empty.jsonl");
    fs::write(&empty, "").unwrap();
    assert!(ToolTraceRecorder::with_file_sink("sess-empty", &empty).is_err());
}
