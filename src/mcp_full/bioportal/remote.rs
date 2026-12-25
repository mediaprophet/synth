// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    paths, refactor, resolve_bioportal_api_key, BioPortalArg, BIOPORTAL_API_BASE,
    DEFAULT_BIOMEDICAL_DIR,
};
use crate::mcp_full::StandaloneSynthMcp;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn bioportal_get(url: &str, accept: &str) -> Result<ureq::Response, String> {
    let api_key = resolve_bioportal_api_key().ok_or_else(|| {
        "BioPortal API key not configured. Call synth_bioportal action=set_api_key or set BIOPORTAL_API_KEY.".to_string()
    })?;
    let agent = crate::pq_tls::agent(
        Duration::from_secs(120),
        5,
        "Webizen-AI-Synth/0.1 (+https://github.com/mediaprophet/synth)",
    );
    agent
        .get(url)
        .set("Authorization", &format!("apikey token={api_key}"))
        .set("Accept", accept)
        .call()
        .map_err(|e| format!("BioPortal request to {url} failed: {e}"))
}

pub(super) fn list_remote_bioportal_ontologies(
    filter: Option<&str>,
    limit: usize,
) -> Result<Value, String> {
    let url = format!("{BIOPORTAL_API_BASE}/ontologies");
    let resp = bioportal_get(&url, "application/json")?;
    let text = resp
        .into_string()
        .map_err(|e| format!("Failed reading BioPortal response: {e}"))?;
    let parsed: Value =
        serde_json::from_str(&text).map_err(|e| format!("Invalid BioPortal JSON: {e}"))?;
    let arr = parsed
        .as_array()
        .ok_or_else(|| "Expected JSON array from BioPortal /ontologies".to_string())?;
    let needle = filter.map(|s| s.to_ascii_lowercase());
    let mut matches = Vec::new();
    for item in arr {
        let acronym = item
            .get("acronym")
            .and_then(Value::as_str)
            .unwrap_or("");
        let name = item.get("name").and_then(Value::as_str).unwrap_or("");
        if let Some(ref q) = needle {
            if !acronym.to_ascii_lowercase().contains(q) && !name.to_ascii_lowercase().contains(q)
            {
                continue;
            }
        }
        matches.push(json!({
            "acronym": acronym,
            "name": name,
            "id": item.get("@id").and_then(Value::as_str).unwrap_or(""),
            "ontologyType": item.get("ontologyType").and_then(Value::as_str).unwrap_or(""),
            "download_url": format!("{BIOPORTAL_API_BASE}/ontologies/{acronym}/download?download_format=rdf"),
        }));
        if matches.len() >= limit {
            break;
        }
    }
    Ok(json!({
        "schema": "synth.bioportal.remote-list/v1",
        "total_catalog_ontologies": arr.len(),
        "returned": matches.len(),
        "filter": filter,
        "ontologies": matches,
    }))
}

pub(super) fn download_bioportal_ontology(
    mcp: Option<&StandaloneSynthMcp>,
    acronym: &str,
    arg: &BioPortalArg,
) -> Result<Value, String> {
    let clean_acr: String = acronym
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if clean_acr.is_empty() {
        return Err("Invalid ontology acronym".into());
    }
    let dl_fmt = arg.download_format.as_deref().unwrap_or("rdf");
    let url = if dl_fmt == "native" || dl_fmt.is_empty() {
        format!("{BIOPORTAL_API_BASE}/ontologies/{clean_acr}/download")
    } else {
        format!("{BIOPORTAL_API_BASE}/ontologies/{clean_acr}/download?download_format={dl_fmt}")
    };

    let resp = bioportal_get(
        &url,
        "application/rdf+xml, text/turtle;q=0.9, application/owl+xml;q=0.9, */*;q=0.5",
    )?;
    let content_type = resp
        .header("Content-Type")
        .unwrap_or("application/rdf+xml")
        .to_owned();
    let disp = resp.header("Content-Disposition").unwrap_or("").to_owned();

    let ext = if disp.to_ascii_lowercase().contains(".ttl")
        || content_type.to_ascii_lowercase().contains("turtle")
    {
        "ttl"
    } else if disp.to_ascii_lowercase().contains(".n3")
        || content_type.to_ascii_lowercase().contains("n3")
    {
        "n3"
    } else {
        "owl"
    };

    let base_dir = if let Some(out) = arg.out_dir.as_deref() {
        PathBuf::from(out)
    } else {
        let bio_root = Path::new(
            arg.biomedical_dir
                .as_deref()
                .unwrap_or(DEFAULT_BIOMEDICAL_DIR),
        );
        if bio_root.is_dir() {
            bio_root.join(&clean_acr)
        } else if let Some(out_root) = crate::operator::workspace::effective_output_root() {
            out_root.join(&clean_acr)
        } else {
            PathBuf::from(&clean_acr)
        }
    };
    fs::create_dir_all(&base_dir).map_err(|e| format!("mkdir {}: {e}", base_dir.display()))?;
    let file_path = base_dir.join(format!("{}.{ext}", clean_acr.to_ascii_lowercase()));

    let mut reader = resp.into_reader();
    let mut out_file = BufWriter::new(
        File::create(&file_path)
            .map_err(|e| format!("create {}: {e}", file_path.display()))?,
    );
    let mut hasher = Sha256::new();
    let mut total_bytes = 0u64;
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("download stream read error: {e}"))?;
        if n == 0 {
            break;
        }
        total_bytes += n as u64;
        if total_bytes > 4 * 1024 * 1024 * 1024 {
            return Err("Downloaded ontology exceeds 4 GiB safety cap".into());
        }
        hasher.update(&buf[..n]);
        out_file
            .write_all(&buf[..n])
            .map_err(|e| format!("write {}: {e}", file_path.display()))?;
    }
    out_file.flush().map_err(|e| e.to_string())?;
    let sha = format!("{:x}", hasher.finalize());

    let mut refactor_result = None;
    if arg.refactor_owl.unwrap_or(true) {
        let stats = refactor::refactor_owl_to_linked_shacl_n3(
            &file_path,
            &clean_acr,
            &base_dir,
            arg.out_q42.as_deref(),
            arg.compile_q42.unwrap_or(true),
            arg.ingest_to_graph.unwrap_or(false),
            arg.segment_mib,
        )?;
        refactor_result = Some(stats);
    } else if arg.compile_q42.unwrap_or(false) {
        let q42_dest = match arg.out_q42.as_deref() {
            Some(name) => paths::resolve_q42_out(mcp, &base_dir, name),
            None => base_dir.join(format!("{}.q42", clean_acr.to_ascii_lowercase())),
        };
        let fmt = super::super::q42::infer_compile_format(None, Some(&file_path.to_string_lossy()))
            .map_err(|e| e.message)?;
        let (quins, lex_terms, q42_sha) = super::super::q42::compile_file_to_q42(
            &file_path,
            total_bytes,
            &q42_dest,
            fmt,
            Some(&format!(
                "https://bioportal.bioontology.org/ontologies/{clean_acr}"
            )),
            arg.ingest_to_graph.unwrap_or(false),
            arg.segment_mib,
            false,
        )
        .map_err(|e| e.message)?;
        return Ok(json!({
            "schema": "synth.bioportal.download/v1",
            "acronym": clean_acr,
            "source_url": url,
            "content_type": content_type,
            "downloaded_path": file_path.display().to_string(),
            "bytes": total_bytes,
            "sha256": sha,
            "q42_path": q42_dest.display().to_string(),
            "q42_quins": quins,
            "q42_lex_terms": lex_terms,
            "q42_sha256": q42_sha,
        }));
    }

    Ok(json!({
        "schema": "synth.bioportal.download/v1",
        "acronym": clean_acr,
        "source_url": url,
        "content_type": content_type,
        "downloaded_path": file_path.display().to_string(),
        "bytes": total_bytes,
        "sha256": sha,
        "refactor_owl": refactor_result,
    }))
}

fn percent_encode_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub(super) fn fetch_bioportal_class_mappings(
    acronym: &str,
    class_iri: &str,
) -> Result<Value, String> {
    let clean_acr: String = acronym
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let encoded_cls = percent_encode_component(class_iri);
    let url =
        format!("{BIOPORTAL_API_BASE}/ontologies/{clean_acr}/classes/{encoded_cls}/mappings");
    let resp = bioportal_get(&url, "application/json")?;
    let text = resp
        .into_string()
        .map_err(|e| format!("Failed reading BioPortal mappings: {e}"))?;
    let parsed: Value =
        serde_json::from_str(&text).map_err(|e| format!("Invalid BioPortal mappings JSON: {e}"))?;

    let mut skos_triples = Vec::new();
    if let Some(arr) = parsed.as_array() {
        for m in arr {
            let source = m
                .get("source")
                .and_then(Value::as_str)
                .unwrap_or("SKOS");
            let pred = if source.eq_ignore_ascii_case("LOOM") {
                "http://www.w3.org/2004/02/skos/core#closeMatch"
            } else {
                "http://www.w3.org/2004/02/skos/core#exactMatch"
            };
            if let Some(classes) = m.get("classes").and_then(Value::as_array) {
                for c in classes {
                    if let Some(target_id) = c.get("@id").and_then(Value::as_str) {
                        if target_id != class_iri {
                            skos_triples.push(format!("<{class_iri}> <{pred}> <{target_id}> ."));
                        }
                    }
                }
            }
        }
    }

    Ok(json!({
        "schema": "synth.bioportal.mappings/v1",
        "acronym": clean_acr,
        "class_iri": class_iri,
        "mapping_triples_count": skos_triples.len(),
        "skos_turtle": skos_triples.join("\n"),
        "raw_mappings": parsed,
    }))
}
