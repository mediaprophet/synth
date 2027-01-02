// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Agent discovery index for Hypermedia morphisms and Synth MCP tools.
//!
//! Synth is the development tool (produce / preview / compile). QualiaPortal and
//! the world host are the visitor runtime. Agents look up work with `synth_find`
//! (`q=xpbd`, `q=nla`, `q=osm`) instead of guessing a third-engine name.

use crate::production::assets::ontology::{AgenticMorphismSpec, MORPHISMS};
use serde_json::{json, Value};

mod catalog_data;
#[cfg(test)]
mod tests;

use catalog_data::{EXTRA, NOTES, TOOLS, ToolHit};

const MAX_FIND_RESULTS: usize = 400;

pub const SCHEMA: &str = "synth.find/v1";
pub const PRODUCT_NAME: &str = "Webizen AI Synth";
/// Public release id. Cargo.toml stays SemVer `0.1.0` (Cargo rejects four-part versions).
pub const RELEASE_VERSION: &str = "0.0.41.40";
pub const ROLE: &str = "development tool (produce, preview, compile)";
pub const RUNTIME: &str = "QualiaPortal + world host";

pub fn product_card() -> Value {
    json!({
        "name": PRODUCT_NAME,
        "version": RELEASE_VERSION,
        "role": ROLE,
        "runtime": RUNTIME,
        "license": "CC-BY-NC-ND-4.0",
        "copyright": "Copyright (c) 2026 Timothy Charles Holborn",
        "build_identity": crate::session_admission::build_identity_and_drift_report(),
        "gpu_runtime_profile": crate::session_admission::detect_runtime_and_gpu_profile(None),
        "morphisms": MORPHISMS.len(),
        "find": "synth_find (q=xpbd|nla|ik|navmesh|camera|input|gis|osm|n3|sparql|hmc)",
        "invoke": "capability.invoke inside synth_produce_present source (production AssetHost)",
        "rdf": "N3 (N3Logic + SHACL); ttl/nt/yaml-ld-q42 also compile via synth_compile_q42",
        "sparql": "query_sparql over admitted Q42 ontologies (internal; not a public SPARQL HTTP server)",
        "scene_assets": "Add via external HMC / .10d / .q42 or convert 3D files with synth_convert_3d. The host does not rebuild.",
        "gis": "Produce-time geodesy morphisms are live. OSM/DEM/STAC ingest is opt-in later via synth_jobs + bookmarks kind=gis.",
        "categories": crate::production::assets::ontology::CATEGORIES
            .iter()
            .map(|c| c.id)
            .collect::<Vec<_>>(),
    })
}

pub fn mcp_instructions(input_configured: bool, output_configured: bool) -> String {
    format!(
        "Webizen AI Synth {version} is the development tool (produce/preview/compile). QualiaPortal + world host is the visitor runtime. \
Find QualiaDB/Etalon/Hypermedia work with synth_find q= (xpbd, nla, ik, navmesh, camera, input, gis, osm, n3, sparql, hmc). \
{count} morphisms are paged through synth_operations / synth_ontology_morphisms / synth_operation_contracts (default 40 summaries; pass category, id, q, offset, limit, detail=full). \
Execute morphisms using capability.invoke inside synth_produce_present (production AssetHost); vibe_invoke/vibe_catalog use a separate generic Poet snapshot. \
Author logic as N3 (N3Logic + SHACL); synth_compile_q42 seals .q42; query_sparql / query_graph / ingest_ontology / parse_rdf run on this same server over admitted Q42 ontologies. \
Add scene assets as external HMC/.10d/.q42 files (host does not rebuild). GIS maps bake through hypermedia.geodesy.* now; OSM/DEM/STAC ingest is opt-in later via synth_jobs and bookmarks kind=gis. \
Tool names use underscores. Input root configured: {input}; output root configured: {output}. Inspect returned PNG/SVG/native review files before judging quality.",
        version = RELEASE_VERSION,
        count = MORPHISMS.len(),
        input = input_configured,
        output = output_configured,
    )
}

pub fn morphism_matches(m: &AgenticMorphismSpec, tokens: &[String]) -> bool {
    if tokens.is_empty() {
        return true;
    }
    let hay = cached_morphism_haystack(m);
    tokens.iter().all(|t| hay.contains(t.as_str()))
}

fn cached_morphism_haystack(m: &AgenticMorphismSpec) -> &'static str {
    static HAYSTACKS: std::sync::OnceLock<std::collections::HashMap<&'static str, String>> =
        std::sync::OnceLock::new();
    let map = HAYSTACKS.get_or_init(|| {
        MORPHISMS
            .iter()
            .map(|spec| (spec.id, morphism_haystack(spec)))
            .collect()
    });
    map.get(m.id).map(String::as_str).unwrap_or(m.id)
}

pub fn parse_tokens(q: &str) -> Vec<String> {
    q.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')))
        .filter(|t| t.len() >= 2)
        .map(|t| t.to_ascii_lowercase())
        .collect()
}

fn morphism_haystack(m: &AgenticMorphismSpec) -> String {
    let mut s = String::with_capacity(512);
    for part in [
        m.id,
        m.category,
        m.morphism,
        m.owner,
        m.summary,
        m.arguments,
        m.teleology,
        m.domain,
        m.codomain,
        m.units_and_frames,
    ] {
        s.push_str(part);
        s.push(' ');
    }
    for alias in m.aliases {
        s.push_str(alias);
        s.push(' ');
    }
    for alias in crate::production::assets::actuation::aliases_for_canonical(m.id) {
        s.push_str(alias);
        s.push(' ');
    }
    for other in m.composable_with {
        s.push_str(other);
        s.push(' ');
    }
    if let Some((_, extra)) = EXTRA.iter().find(|(id, _)| *id == m.id) {
        s.push_str(extra);
        s.push(' ');
    }
    // Discovery aliases for agents who still type a third-engine name.
    if m.category == "kinetics" || m.id.contains("route_input") || m.id.contains("compile_10d_pbr")
    {
        s.push_str(" godot unity");
    }
    if m.category == "manifold" || m.category == "locus" || m.category == "surface" {
        s.push_str(" blender cad");
    }
    s.to_ascii_lowercase()
}

fn tool_matches(tool: &ToolHit, tokens: &[String]) -> bool {
    if tokens.is_empty() {
        return true;
    }
    let hay = format!("{} {}", tool.name, tool.haystack).to_ascii_lowercase();
    tokens.iter().all(|t| hay.contains(t.as_str()) || tool.name.contains(t.as_str()))
}

pub fn search(q: &str, limit: usize) -> Value {
    let tokens = parse_tokens(q);
    let limit = limit.clamp(1, MAX_FIND_RESULTS);
    let morphisms: Vec<Value> = MORPHISMS
        .iter()
        .filter(|m| morphism_matches(m, &tokens))
        .take(limit)
        .map(|m| {
            json!({
                "id": m.id,
                "category": m.category,
                "summary": m.summary,
                "arguments": m.arguments,
                "owner": m.owner,
                "invoke": format!("capability.invoke(\"{}\", {{ ... }}) inside synth_produce_present", m.id),
            })
        })
        .collect();
    let tools: Vec<Value> = TOOLS
        .iter()
        .filter(|t| tool_matches(t, &tokens) || tokens.is_empty())
        .map(|t| {
            json!({
                "name": t.name,
                "invoke": t.invoke,
            })
        })
        .collect();
    let notes: Vec<&str> = NOTES
        .iter()
        .filter(|n| {
            tokens.is_empty()
                || tokens
                    .iter()
                    .any(|t| n.tokens.iter().any(|k| *k == t.as_str() || t.contains(k) || k.contains(t.as_str())))
        })
        .map(|n| n.text)
        .collect();
    json!({
        "schema": SCHEMA,
        "product": product_card(),
        "q": q,
        "tokens": tokens,
        "returned": morphisms.len(),
        "limit": limit,
        "morphisms": morphisms,
        "tools": tools,
        "notes": notes,
        "how_to_invoke": "capability.invoke inside synth_produce_present source. vibe_invoke is a different generic Poet snapshot.",
    })
}

pub fn categories_for_agents() -> Value {
    let mut body = crate::production::assets::ontology::categories_json();
    if let Some(cats) = body.get_mut("categories").and_then(Value::as_array_mut) {
        for cat in cats {
            let id = cat.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
            let examples: Vec<&str> = MORPHISMS
                .iter()
                .filter(|m| m.category == id)
                .take(6)
                .map(|m| m.id)
                .collect();
            cat["example_morphisms"] = json!(examples);
            cat["find"] = json!(format!("synth_find q={id}  or  synth_operations category={id}"));
        }
    }
    body["product"] = product_card();
    body["find"] = json!("synth_find q=xpbd|nla|ik|navmesh|gis|n3");
    body
}

pub fn find_arg_schema() -> Value {
    json!({
        "q": {
            "type": "string",
            "maxLength": 128,
            "description": "Keyword: xpbd, nla, ik, navmesh, camera, input, gis, osm, n3, sparql, hmc, q42, kinetics. Case-insensitive."
        },
        "limit": {
            "type": "integer",
            "minimum": 1,
            "maximum": MAX_FIND_RESULTS,
            "description": "Max morphism hits. Default 20."
        }
    })
}
