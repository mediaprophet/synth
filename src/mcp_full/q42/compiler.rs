// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    infer_compile_format, sha256_file, CompileArg, ResolvedCompileFormat, MAX_INLINE_RDF_BYTES,
    MAX_STREAM_RDF_BYTES, STREAM_THRESHOLD_BYTES,
};
use crate::mcp_full::StandaloneSynthMcp;
use qualia_core_db::ingest::{streaming_import_rdf_with_report, IngestMode, IngestReport};
use qualia_core_db::query::ingest_job::IngestRdfFormat;
use qualia_mcp::authoring::ToolError;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::Path;

fn context_hash(iri: Option<&str>) -> u64 {
    match iri {
        Some(s) if !s.is_empty() => qualia_core_db::q_hash(s),
        _ => qualia_core_db::q_hash("urn:synth:compile_q42"),
    }
}

fn inspect_sealed_q42(dest: &Path) -> (usize, usize) {
    if let Ok(vol) = qualia_core_db::q42_volume::Q42Volume::open(dest) {
        let lex_count = vol.lex_view().map(|v| v.entry_count()).unwrap_or(0);
        let quins = qualia_core_db::q42_reader::read_q42_quins(dest)
            .map(|q| q.len())
            .unwrap_or(0);
        return (quins, lex_count);
    }
    let quins = qualia_core_db::ontology_loader::load_q42_file(dest);
    (quins.len(), 0)
}

fn maybe_ingest_q42_to_daemon_graph(dest: &Path, ingest_to_graph: bool) {
    if !ingest_to_graph {
        return;
    }
    let quins = qualia_core_db::ontology_loader::load_q42_file(dest);
    qualia_core_db::daemon_graph::extend_with_ontology_quins_slice(&quins);
}

/// Compile a local file path directly into `dest` `.q42` using QualiaDB's RDF/OWL/YAML-LD/Q42 pipeline.
pub fn compile_file_to_q42(
    source_file: &Path,
    file_len: u64,
    dest: &Path,
    format: ResolvedCompileFormat,
    context_iri: Option<&str>,
    ingest_to_graph: bool,
    segment_mib: Option<u64>,
    progress_stderr: bool,
) -> Result<(usize, usize, String), ToolError> {
    if dest.exists() {
        return Err(ToolError::new("native_output_refused", "Output already exists"));
    }
    let ctx = context_hash(context_iri);
    let lower_name = source_file.to_string_lossy().to_ascii_lowercase();
    let is_compressed =
        lower_name.ends_with(".gz") || lower_name.ends_with(".zst") || lower_name.ends_with(".zstd");

    match format {
        ResolvedCompileFormat::Q42 => {
            std::fs::copy(source_file, dest).map_err(|e| {
                ToolError::new("execution_failed", format!("cannot copy q42 volume: {e}"))
            })?;
            maybe_ingest_q42_to_daemon_graph(dest, ingest_to_graph);
            let (quin_count, lex_terms) = inspect_sealed_q42(dest);
            let sha = sha256_file(dest)?;
            Ok((quin_count, lex_terms, sha))
        }
        ResolvedCompileFormat::YamlLdQ42 => {
            let bytes = std::fs::read(source_file).map_err(|e| {
                ToolError::new("execution_failed", format!("cannot read yaml source: {e}"))
            })?;
            let (quins, lex, _shape) =
                qualia_core_db::q42::yaml_ld_q42::compile_yaml_ld_q42_auto(&bytes, ctx, 1)
                    .map_err(|e| {
                        ToolError::new("execution_failed", format!("yaml-ld-q42 parse failed: {e}"))
                    })?;
            if quins.is_empty() {
                return Err(ToolError::new(
                    "execution_failed",
                    "yaml-ld-q42 parsed to zero NQuins; refusing empty Q42 volume",
                ));
            }
            let lex_terms = lex.len();
            qualia_core_db::q42_volume::write_sorted_quins_volume_with_lex(dest, &quins, &lex, 0)
                .map_err(|e| ToolError::new("execution_failed", format!("Q42 write failed: {e}")))?;
            if ingest_to_graph {
                qualia_core_db::daemon_graph::extend_graph_lexicon(lex);
                qualia_core_db::daemon_graph::extend_with_ontology_quins_slice(&quins);
            }
            let sha = sha256_file(dest)?;
            Ok((quins.len(), lex_terms, sha))
        }
        ResolvedCompileFormat::Rdf(rdf_fmt, _) => {
            let use_streaming = file_len > STREAM_THRESHOLD_BYTES
                || is_compressed
                || segment_mib.is_some();
            if use_streaming {
                let max_seg = segment_mib.map(|m| m.saturating_mul(1024 * 1024));
                let report = if progress_stderr {
                    IngestReport::text_stderr(1)
                } else {
                    IngestReport::silent()
                };
                let written = streaming_import_rdf_with_report(
                    &source_file.to_string_lossy(),
                    &dest.to_string_lossy(),
                    IngestMode::Complete,
                    max_seg,
                    report,
                )
                .map_err(|e| ToolError::new("execution_failed", format!("QualiaDB streaming RDF ingest failed: {e}")))?;
                if written == 0 {
                    let _ = std::fs::remove_file(dest);
                    return Err(ToolError::new(
                        "execution_failed",
                        "RDF/OWL source parsed to zero triples; refusing empty Q42 volume",
                    ));
                }
                let lex_terms = qualia_core_db::q42_volume::Q42Volume::open(dest)
                    .ok()
                    .and_then(|v| v.lex_view().ok().map(|l| l.entry_count()))
                    .unwrap_or(0);
                maybe_ingest_q42_to_daemon_graph(dest, ingest_to_graph);
                let sha = sha256_file(dest)?;
                Ok((written as usize, lex_terms, sha))
            } else {
                let bytes = std::fs::read(source_file).map_err(|e| {
                    ToolError::new("execution_failed", format!("cannot read RDF source: {e}"))
                })?;
                compile_inline_bytes_to_q42(&bytes, dest, rdf_fmt, ctx, ingest_to_graph)
            }
        }
    }
}

fn compile_inline_bytes_to_q42(
    bytes: &[u8],
    dest: &Path,
    rdf_fmt: IngestRdfFormat,
    ctx: u64,
    ingest_to_graph: bool,
) -> Result<(usize, usize, String), ToolError> {
    let (quins, lex): (Vec<qualia_core_db::NQuin>, HashMap<u64, String>) =
        qualia_core_db::ontology_loader::parse_rdf_bytes_to_quins_and_lex(bytes, rdf_fmt, ctx)
            .map_err(|e| ToolError::new("execution_failed", format!("RDF parse failed: {e}")))?;
    if quins.is_empty() {
        return Err(ToolError::new(
            "execution_failed",
            "RDF parsed to zero triples; refusing empty Q42 volume",
        ));
    }
    let lex_terms = lex.len();
    qualia_core_db::q42_volume::write_sorted_quins_volume_with_lex(dest, &quins, &lex, 0)
        .map_err(|e| ToolError::new("execution_failed", format!("Q42 write failed: {e}")))?;
    if ingest_to_graph {
        qualia_core_db::daemon_graph::extend_graph_lexicon(lex);
        qualia_core_db::daemon_graph::extend_with_ontology_quins_slice(&quins);
    }
    let sha = sha256_file(dest)?;
    Ok((quins.len(), lex_terms, sha))
}

pub(in crate::mcp_full) fn compile(mcp: &StandaloneSynthMcp, args: Value) -> Result<Value, ToolError> {
    let parsed: CompileArg = serde_json::from_value(args)
        .map_err(|_| ToolError::new("invalid_arguments", "Invalid compile_q42 arguments"))?;
    if parsed.source_path.is_some() == parsed.rdf_data.is_some() {
        return Err(ToolError::new(
            "invalid_arguments",
            "Provide exactly one of source_path or rdf_data",
        ));
    }
    let out_name = parsed.out_q42.as_deref().ok_or_else(|| {
        ToolError::new(
            "invalid_arguments",
            "out_q42 is required (create-only *.q42 under SYNTH_OUTPUT_ROOT)",
        )
    })?;
    let dest = mcp.confined_destination(
        out_name,
        ".q42",
        "Use a visible .q42 filename without directory components",
    )?;
    if dest.exists() {
        return Err(ToolError::new("native_output_refused", "Output already exists"));
    }

    let format = infer_compile_format(parsed.format.as_deref(), parsed.source_path.as_deref())?;
    let ctx = context_hash(parsed.context_iri.as_deref());

    let (quin_count, lex_terms, sha, source_label) = if let Some(path) = parsed.source_path.as_deref()
    {
        let root = mcp.input_root.as_ref().ok_or_else(|| {
            ToolError::new(
                "native_input_unconfigured",
                "SYNTH_INPUT_ROOT is required to compile a source_path",
            )
        })?;
        let (canonical, file_len) = root.resolve_path(path, MAX_STREAM_RDF_BYTES)?;
        let label = canonical.display().to_string();
        let (q_count, l_terms, sha_hex) = compile_file_to_q42(
            &canonical,
            file_len,
            &dest,
            format,
            parsed.context_iri.as_deref(),
            parsed.ingest_to_graph,
            parsed.segment_mib,
            false,
        )?;
        (q_count, l_terms, sha_hex, label)
    } else {
        let data = parsed.rdf_data.as_deref().unwrap_or("");
        if data.len() > MAX_INLINE_RDF_BYTES {
            return Err(ToolError::new(
                "invalid_arguments",
                format!("rdf_data is {} bytes; max is {MAX_INLINE_RDF_BYTES}", data.len()),
            ));
        }
        let bytes = data.as_bytes();
        let (q_count, l_terms, sha_hex) = match format {
            ResolvedCompileFormat::Q42 => {
                std::fs::write(&dest, bytes).map_err(|e| {
                    ToolError::new("execution_failed", format!("cannot write q42 copy: {e}"))
                })?;
                maybe_ingest_q42_to_daemon_graph(&dest, parsed.ingest_to_graph);
                let (q, l) = inspect_sealed_q42(&dest);
                (q, l, format!("{:x}", Sha256::digest(bytes)))
            }
            ResolvedCompileFormat::YamlLdQ42 => {
                let (quins, lex, _shape) =
                    qualia_core_db::q42::yaml_ld_q42::compile_yaml_ld_q42_auto(bytes, ctx, 1)
                        .map_err(|e| {
                            ToolError::new("execution_failed", format!("yaml-ld-q42 parse failed: {e}"))
                        })?;
                if quins.is_empty() {
                    return Err(ToolError::new(
                        "execution_failed",
                        "yaml-ld-q42 parsed to zero NQuins; refusing empty Q42 volume",
                    ));
                }
                let lex_terms = lex.len();
                qualia_core_db::q42_volume::write_sorted_quins_volume_with_lex(
                    &dest, &quins, &lex, 0,
                )
                .map_err(|e| ToolError::new("execution_failed", format!("Q42 write failed: {e}")))?;
                if parsed.ingest_to_graph {
                    qualia_core_db::daemon_graph::extend_graph_lexicon(lex);
                    qualia_core_db::daemon_graph::extend_with_ontology_quins_slice(&quins);
                }
                let sha = sha256_file(&dest)?;
                (quins.len(), lex_terms, sha)
            }
            ResolvedCompileFormat::Rdf(rdf_fmt, _) => {
                compile_inline_bytes_to_q42(bytes, &dest, rdf_fmt, ctx, parsed.ingest_to_graph)?
            }
        };
        (q_count, l_terms, sha_hex, "inline:rdf_data".into())
    };

    Ok(json!({
        "schema": "synth.compile-q42/v1",
        "source": source_label,
        "format": format.label(),
        "path": dest.display().to_string(),
        "quin_count": quin_count,
        "lex_terms": lex_terms,
        "sha256": sha,
        "ingested_to_graph": parsed.ingest_to_graph,
        "graph_quin_count": qualia_core_db::daemon_graph::graph_quin_count(),
        "query": {
            "tool": "query_sparql",
            "vault_path": dest.display().to_string(),
            "example": "SELECT ?s ?p ?o WHERE { ?s ?p ?o } LIMIT 20"
        }
    }))
}
