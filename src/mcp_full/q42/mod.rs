// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Compile sourced OWL / RDF/XML / N3 / Turtle / N-Triples / N-Quads / TriG / JSON-LD / YAML-LD
//! into a sealed `.q42` volume under SYNTH_OUTPUT_ROOT using QualiaDB's streaming ingest engine,
//! and execute SPARQL queries against `.q42` volumes, the resident daemon graph, or SPARQL endpoints.
use qualia_core_db::query::ingest_job::IngestRdfFormat;
use qualia_mcp::authoring::ToolError;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;

mod compiler;
mod sparql;

pub use compiler::compile_file_to_q42;
pub(super) use compiler::compile;
pub use sparql::{execute_sparql_tool, query_remote_sparql_endpoint, resolve_q42_vault_path};

/// Inline `rdf_data` string cap (16 MiB).
pub(super) const MAX_INLINE_RDF_BYTES: usize = 16 * 1024 * 1024;
/// Streaming file cap for local ontologies such as `fma.owl` (4 GiB).
pub(super) const MAX_STREAM_RDF_BYTES: u64 = 4 * 1024 * 1024 * 1024;
/// Threshold above which local file compilation uses QualiaDB's multi-threaded streaming sorter.
pub(super) const STREAM_THRESHOLD_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct CompileArg {
    pub source_path: Option<String>,
    pub rdf_data: Option<String>,
    pub format: Option<String>,
    pub out_q42: Option<String>,
    #[serde(default)]
    pub ingest_to_graph: bool,
    pub context_iri: Option<String>,
    pub segment_mib: Option<u64>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct SparqlQueryArg {
    pub query: String,
    pub vault_path: Option<String>,
    pub q42_path: Option<String>,
    pub endpoint: Option<String>,
    pub bookmark_id: Option<String>,
    pub limit: Option<usize>,
    pub format: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolvedCompileFormat {
    Rdf(IngestRdfFormat, &'static str),
    YamlLdQ42,
    Q42,
}

impl ResolvedCompileFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Rdf(_, label) => label,
            Self::YamlLdQ42 => "yaml",
            Self::Q42 => "q42",
        }
    }
}

pub fn infer_compile_format(
    explicit: Option<&str>,
    path: Option<&str>,
) -> Result<ResolvedCompileFormat, ToolError> {
    if let Some(raw) = explicit {
        return match raw.trim().to_ascii_lowercase().as_str() {
            "owl" | "rdf" | "rdfxml" | "rdf/xml" | "xml" => {
                Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::RdfXml, "rdfxml"))
            }
            "ttl" | "turtle" => Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::Turtle, "ttl")),
            "n3" => Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::N3, "n3")),
            "nt" | "ntriples" | "n-triples" => {
                Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::NTriples, "nt"))
            }
            "nq" | "nquads" | "n-quads" => {
                Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::NQuads, "nq"))
            }
            "trig" => Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::TriG, "trig")),
            "jsonld" | "json-ld" | "json" => {
                Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::JsonLd, "jsonld"))
            }
            "yamlld" | "yaml-ld" => {
                Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::YamlLd, "yamlld"))
            }
            "yaml" | "yml" | "yaml-ld-q42" => Ok(ResolvedCompileFormat::YamlLdQ42),
            "cbor" | "cborld" | "cbor-ld" => {
                Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::CborLd, "cborld"))
            }
            "rj" | "rdfjson" | "rdf/json" => {
                Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::RdfJson, "rdfjson"))
            }
            "q42" => Ok(ResolvedCompileFormat::Q42),
            other => Err(ToolError::new(
                "invalid_arguments",
                format!(
                    "unsupported RDF/ontology format {other}; supported: owl, rdfxml, rdf, xml, n3, ttl, turtle, nt, ntriples, nq, nquads, trig, jsonld, yaml-ld-q42, yaml, cborld, rdfjson, q42"
                ),
            )),
        };
    }

    let raw_path = path.unwrap_or("inline.ttl").to_ascii_lowercase();
    let stem = raw_path
        .trim_end_matches(".gz")
        .trim_end_matches(".zst")
        .trim_end_matches(".zstd");
    let ext = Path::new(stem)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("ttl");
    match ext {
        "owl" | "rdf" | "xml" | "rdfxml" => {
            Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::RdfXml, "rdfxml"))
        }
        "ttl" | "turtle" => Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::Turtle, "ttl")),
        "n3" => Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::N3, "n3")),
        "nt" | "ntriples" => Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::NTriples, "nt")),
        "nq" | "nquads" => Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::NQuads, "nq")),
        "trig" => Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::TriG, "trig")),
        "jsonld" | "json" => Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::JsonLd, "jsonld")),
        "yamlld" => Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::YamlLd, "yamlld")),
        "yaml" | "yml" => Ok(ResolvedCompileFormat::YamlLdQ42),
        "cbor" | "cborld" => Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::CborLd, "cborld")),
        "rj" | "rdfjson" => Ok(ResolvedCompileFormat::Rdf(IngestRdfFormat::RdfJson, "rdfjson")),
        "q42" => Ok(ResolvedCompileFormat::Q42),
        other => Err(ToolError::new(
            "invalid_arguments",
            format!(
                "cannot infer format from extension .{other}; pass format=owl|rdfxml|n3|ttl|nt|nq|trig|jsonld|yaml-ld-q42|q42"
            ),
        )),
    }
}

pub fn sha256_file(path: &Path) -> Result<String, ToolError> {
    let mut file = std::fs::File::open(path)
        .map_err(|e| ToolError::new("execution_failed", format!("cannot open {}: {e}", path.display())))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| ToolError::new("execution_failed", format!("cannot read {}: {e}", path.display())))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}
