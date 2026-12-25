// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! BioPortal REST API integration & No-Commodification-of-Life OWL -> Linked References + SHACL + N3Logic
//! streaming refactoring pipeline for Webizen AI Synth + QualiaDB.
//!
//! Implements the architecture specified in:
//! `C:\github\ontology\biomedical\BioPortal Ontology N3Logic and SHACL Pipeline.md`
//!
//! - Uses `Authorization: apikey token=YOUR_KEY` against `https://data.bioontology.org`
//!   (resolved from gitignored `.synth/secrets.json` entry `bioportal` or `BIOPORTAL_API_KEY`).
//! - Strips `owl:Thing`, `owl:Nothing`, and `owl:NamedIndividual` universal object-reification roots.
//! - Converts `owl:Class` into dereferenceable `skos:Concept` linked references (`_refs.ttl`).
//! - Converts `owl:Restriction` blank nodes into closed/contextual-world SHACL shapes (`_shapes.shacl.ttl`).
//! - Compiles class subsumption, transitive partonomies, symmetric/inverse properties into N3Logic (`_rules.n3`).
//! - Seals the resulting knowledge graph into a canonical `.q42` volume via QualiaDB's streaming engine.

use super::StandaloneSynthMcp;
use crate::operator::bookmarks;
use qualia_mcp::authoring::ToolError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

mod paths;
mod refactor;
mod remote;
mod shacl_shex;

pub use refactor::refactor_owl_to_linked_shacl_n3;

pub const BIOPORTAL_API_BASE: &str = "https://data.bioontology.org";
pub const DEFAULT_BIOMEDICAL_DIR: &str = r"C:\github\ontology\biomedical";

#[derive(Debug, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct BioPortalArg {
    pub action: Option<String>,
    pub acronym: Option<String>,
    pub q: Option<String>,
    pub source_path: Option<String>,
    pub out_dir: Option<String>,
    pub out_q42: Option<String>,
    pub class_iri: Option<String>,
    pub download_format: Option<String>,
    pub compile_q42: Option<bool>,
    pub refactor_owl: Option<bool>,
    pub ingest_to_graph: Option<bool>,
    pub segment_mib: Option<u64>,
    pub limit: Option<usize>,
    pub api_key: Option<String>,
    pub biomedical_dir: Option<String>,
}

#[derive(Debug, Default, Clone)]
pub(super) struct BNodeRestriction {
    pub(super) is_restriction: bool,
    pub(super) on_property: Option<String>,
    pub(super) some_values_from: Option<String>,
    pub(super) all_values_from: Option<String>,
    pub(super) has_value: Option<String>,
    pub(super) min_count: Option<u64>,
    pub(super) max_count: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OwlRefactorStats {
    pub acronym: String,
    pub source_path: String,
    pub total_triples_scanned: u64,
    pub owl_thing_purged: u64,
    pub classes_converted_to_skos_concepts: u64,
    pub linked_reference_triples: u64,
    pub shacl_node_shapes: u64,
    pub shacl_property_shapes: u64,
    pub n3_subsumption_rules: u64,
    pub n3_property_algebra_rules: u64,
    pub refs_ttl_path: String,
    pub shacl_ttl_path: String,
    pub n3_rules_path: String,
    pub shex_path: String,
    pub q42_path: Option<String>,
    pub q42_quins_written: Option<u64>,
    pub q42_lex_terms: Option<usize>,
}

/// Resolve the BioPortal API key from `.synth/secrets.json` (`bioportal`) or `BIOPORTAL_API_KEY`.
pub fn resolve_bioportal_api_key() -> Option<String> {
    if let Ok(Some(sec)) = bookmarks::secret_value("bioportal") {
        if !sec.trim().is_empty() {
            return Some(sec.trim().to_owned());
        }
    }
    if let Ok(env_val) = std::env::var("BIOPORTAL_API_KEY") {
        if !env_val.trim().is_empty() {
            return Some(env_val.trim().to_owned());
        }
    }
    for candidate in [
        r"C:\github\synth\.synth\secrets.json",
        r"C:\github\synth\production\.synth\secrets.json",
    ] {
        if let Ok(bytes) = fs::read(candidate) {
            if let Ok(val) = serde_json::from_slice::<Value>(&bytes) {
                if let Some(s) = val
                    .get("keys")
                    .and_then(|k| k.get("bioportal"))
                    .and_then(|e| e.get("value"))
                    .and_then(Value::as_str)
                {
                    if !s.trim().is_empty() {
                        return Some(s.trim().to_owned());
                    }
                }
            }
        }
    }
    None
}

/// Save a BioPortal API key into `.synth/secrets.json` (gitignored) and ensure the `bioportal` bookmark exists.
pub fn store_bioportal_api_key(secret: &str) -> Result<Value, String> {
    let trimmed = secret.trim();
    if trimmed.is_empty() {
        return Err("API key must not be empty".into());
    }
    let _ = bookmarks::dispatch(bookmarks::BookmarkArg {
        action: Some("upsert".into()),
        id: Some("bioportal".into()),
        url: Some("https://bioportal.bioontology.org/ontologies".into()),
        data_endpoint: Some(BIOPORTAL_API_BASE.into()),
        kind: Some("rest".into()),
        title: Some("NCBO BioPortal Biomedical Ontology Repository".into()),
        requires_api_key: Some(true),
        api_key_env: Some("BIOPORTAL_API_KEY".into()),
        auth: Some("apikey_token".into()),
        domain: Some("biomedical".into()),
        formats: Some(vec![
            "rdfxml".into(),
            "owl".into(),
            "ttl".into(),
            "n3".into(),
            "jsonld".into(),
        ]),
        ..bookmarks::BookmarkArg::default()
    });
    bookmarks::dispatch(bookmarks::BookmarkArg {
        action: Some("set_secret".into()),
        id: Some("bioportal".into()),
        secret: Some(trimmed.to_owned()),
        api_key_env: Some("BIOPORTAL_API_KEY".into()),
        auth: Some("apikey_token".into()),
        ..bookmarks::BookmarkArg::default()
    })
}

pub fn dispatch_mcp(mcp: &StandaloneSynthMcp, args: Value) -> Result<Value, ToolError> {
    let parsed: BioPortalArg = serde_json::from_value(args)
        .map_err(|e| ToolError::new("invalid_arguments", format!("Invalid synth_bioportal arguments: {e}")))?;
    dispatch(Some(mcp), parsed).map_err(|e| ToolError::new("bioportal_failed", e))
}

pub fn dispatch(
    mcp: Option<&StandaloneSynthMcp>,
    arg: BioPortalArg,
) -> Result<Value, String> {
    let action = arg
        .action
        .as_deref()
        .unwrap_or("status")
        .trim()
        .to_ascii_lowercase();
    match action.as_str() {
        "status" => {
            let has_key = resolve_bioportal_api_key().is_some();
            let dir = arg
                .biomedical_dir
                .as_deref()
                .unwrap_or(DEFAULT_BIOMEDICAL_DIR);
            let local = paths::list_local_biomedical(Path::new(dir)).unwrap_or_else(|_| json!([]));
            Ok(json!({
                "schema": "synth.bioportal/v1",
                "endpoint": BIOPORTAL_API_BASE,
                "auth_header_format": "Authorization: apikey token=<BIOPORTAL_API_KEY>",
                "api_key_configured": has_key,
                "biomedical_dir": dir,
                "local_ontologies": local,
            }))
        }
        "set_api_key" | "set_secret" => {
            let key = arg
                .api_key
                .as_deref()
                .ok_or("set_api_key requires api_key")?;
            store_bioportal_api_key(key)
        }
        "list_local" => {
            let dir = arg
                .biomedical_dir
                .as_deref()
                .unwrap_or(DEFAULT_BIOMEDICAL_DIR);
            let items = paths::list_local_biomedical(Path::new(dir))?;
            Ok(json!({
                "schema": "synth.bioportal.local/v1",
                "biomedical_dir": dir,
                "count": items.as_array().map(Vec::len).unwrap_or(0),
                "ontologies": items,
            }))
        }
        "list_remote" | "search" => {
            let limit = arg.limit.unwrap_or(50).min(500);
            let filter = arg.q.as_deref().or(arg.acronym.as_deref());
            remote::list_remote_bioportal_ontologies(filter, limit)
        }
        "download" => {
            let acronym = arg
                .acronym
                .as_deref()
                .ok_or("download requires acronym (e.g. FMA, UBERON, MONDO, HP, CHEBI, GO)")?;
            remote::download_bioportal_ontology(mcp, acronym, &arg)
        }
        "mappings" => {
            let acronym = arg
                .acronym
                .as_deref()
                .ok_or("mappings requires acronym")?;
            let class_iri = arg
                .class_iri
                .as_deref()
                .ok_or("mappings requires class_iri")?;
            remote::fetch_bioportal_class_mappings(acronym, class_iri)
        }
        "refactor_owl" | "refactor" => {
            let src = paths::resolve_ontology_source(mcp, &arg)?;
            let acronym = arg
                .acronym
                .clone()
                .unwrap_or_else(|| paths::infer_acronym_from_path(&src));
            let out_dir = paths::resolve_output_dir(mcp, &arg, &src, &acronym)?;
            let compile_q42 = arg.compile_q42.unwrap_or(true);
            let ingest = arg.ingest_to_graph.unwrap_or(false);
            let stats = refactor_owl_to_linked_shacl_n3(
                &src,
                &acronym,
                &out_dir,
                arg.out_q42.as_deref(),
                compile_q42,
                ingest,
                arg.segment_mib,
            )?;
            Ok(json!({
                "schema": "synth.bioportal.refactor-owl/v1",
                "status": "ok",
                "policy": "No-commodification-of-life rule enforced: owl:Thing, owl:Nothing, and owl:NamedIndividual stripped; classes converted to skos:Concept linked references; owl:Restriction blank nodes converted to SHACL shapes; subsumption & transitive partonomies compiled to N3Logic; cyclic/streaming ShEx grammar emitted.",
                "owl_thing_stripped": stats.owl_thing_purged,
                "skos_concepts_minted": stats.classes_converted_to_skos_concepts,
                "shacl_shapes_emitted": stats.shacl_node_shapes + stats.shacl_property_shapes,
                "n3_rules_emitted": stats.n3_subsumption_rules + stats.n3_property_algebra_rules,
                "refs_ttl": stats.refs_ttl_path,
                "shapes_shacl_ttl": stats.shacl_ttl_path,
                "rules_n3": stats.n3_rules_path,
                "shex": stats.shex_path,
                "q42": {
                    "path": stats.q42_path,
                    "quin_count": stats.q42_quins_written,
                    "lex_terms": stats.q42_lex_terms,
                },
                "stats": stats,
            }))
        }
        "compile_biomedical" => compile_local_biomedical_catalogue(mcp, &arg),
        other => Err(format!(
            "Unknown synth_bioportal action `{other}` (use: status, set_api_key, list_local, list_remote, download, mappings, refactor_owl, compile_biomedical)"
        )),
    }
}

fn compile_local_biomedical_catalogue(
    mcp: Option<&StandaloneSynthMcp>,
    arg: &BioPortalArg,
) -> Result<Value, String> {
    let bio_root = Path::new(
        arg.biomedical_dir
            .as_deref()
            .unwrap_or(DEFAULT_BIOMEDICAL_DIR),
    );
    let local = paths::list_local_biomedical(bio_root)?;
    let arr = local.as_array().ok_or("Expected array")?;
    let filter_acr = arg.acronym.as_deref().map(|s| s.to_ascii_uppercase());
    let do_refactor = arg.refactor_owl.unwrap_or(true);
    let mut results = Vec::new();

    for entry in arr {
        let acr = entry
            .get("acronym")
            .and_then(Value::as_str)
            .unwrap_or("ONT");
        if let Some(ref want) = filter_acr {
            if !acr.eq_ignore_ascii_case(want) {
                continue;
            }
        }
        let path_str = entry.get("path").and_then(Value::as_str).unwrap_or("");
        let src = PathBuf::from(path_str);
        let out_dir = paths::resolve_output_dir(mcp, arg, &src, acr)?;
        if do_refactor && path_str.to_ascii_lowercase().ends_with(".owl") {
            let stats = refactor_owl_to_linked_shacl_n3(
                &src,
                acr,
                &out_dir,
                arg.out_q42.as_deref(),
                arg.compile_q42.unwrap_or(true),
                arg.ingest_to_graph.unwrap_or(false),
                arg.segment_mib,
            )?;
            results.push(json!({
                "acronym": acr,
                "mode": "refactored_linked_shacl_n3_q42",
                "stats": stats,
            }));
        } else {
            let file_len = fs::metadata(&src).map(|m| m.len()).unwrap_or(0);
            let q42_dest = out_dir.join(format!("{}.q42", acr.to_ascii_lowercase()));
            if q42_dest.exists() {
                let _ = fs::remove_file(&q42_dest);
            }
            let fmt = crate::mcp_full::q42::infer_compile_format(None, Some(path_str))
                .map_err(|e| e.message)?;
            let (quins, lex_terms, sha) = crate::mcp_full::q42::compile_file_to_q42(
                &src,
                file_len,
                &q42_dest,
                fmt,
                Some(&format!("https://bioportal.bioontology.org/ontologies/{acr}")),
                arg.ingest_to_graph.unwrap_or(false),
                arg.segment_mib,
                false,
            )
            .map_err(|e| e.message)?;
            results.push(json!({
                "acronym": acr,
                "mode": "direct_q42",
                "source": path_str,
                "q42_path": q42_dest.display().to_string(),
                "quin_count": quins,
                "lex_terms": lex_terms,
                "sha256": sha,
            }));
        }
    }

    Ok(json!({
        "schema": "synth.bioportal.compile-biomedical/v1",
        "count": results.len(),
        "results": results,
    }))
}
