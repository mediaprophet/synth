// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{fetch, now_secs, store, Fetched, Job, RunMeta};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

pub(super) fn execute_streaming_local_compile_job(
    job: &Job,
    source_path: &Path,
    file_len: u64,
    run_dir: &Path,
    started: u64,
) -> Result<RunMeta, String> {
    let filename = source_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("payload.owl")
        .to_owned();
    let content_type = fetch::guess_content_type(&filename, "");
    let url = fetch::file_url(source_path);
    let sha = crate::mcp_full::q42::sha256_file(source_path).map_err(|e| e.message)?;
    let ended = now_secs();
    let fake_fetched = Fetched {
        bytes: Vec::new(),
        content_type: content_type.clone(),
        url: url.clone(),
        filename: filename.clone(),
    };
    let wrap = wrap_turtle(job, &fake_fetched, &sha, started, ended, &filename);
    let wrap_path = run_dir.join("wrap.ttl");
    fs::write(&wrap_path, wrap.as_bytes()).map_err(|e| format!("wrap.ttl: {e}"))?;
    let manifest = json!({
        "schema": "synth.job-run/v1",
        "job_id": job.id,
        "kind": job.kind,
        "source_url": url,
        "content_type": content_type,
        "bytes": file_len,
        "sha256": sha,
        "payload": filename,
        "streamed_from_source": true,
        "started_at": started,
        "ended_at": ended,
        "licence_note": "Inbox is staging. Review licence and sensitivity before promoting a .q42.",
    });
    fs::write(
        run_dir.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("manifest.json: {e}"))?;

    let dest = run_dir.join("snapshot.q42");
    let fmt = crate::mcp_full::q42::infer_compile_format(None, Some(&filename))
        .map_err(|e| e.message)?;
    let (count, _lex_terms, _q42_sha) = crate::mcp_full::q42::compile_file_to_q42(
        source_path,
        file_len,
        &dest,
        fmt,
        Some(&format!("urn:synth:job:{}", job.id)),
        false,
        None,
        false,
    )
    .map_err(|e| e.message)?;
    let mut promoted = None;
    if let Some(name) = job.out_q42.as_deref() {
        promoted = promote_q42(&dest, name)?;
    }
    Ok(RunMeta {
        bytes: file_len as usize,
        content_type,
        sha256: Some(sha),
        source_url: Some(url),
        wrap_path: Some(wrap_path.display().to_string()),
        q42_path: Some(dest.display().to_string()),
        promoted_q42: promoted,
        quin_count: Some(count),
    })
}

pub(super) fn write_snapshot(
    run_dir: &Path,
    job: &Job,
    fetched: &Fetched,
    started: u64,
    compile: bool,
) -> Result<RunMeta, String> {
    let payload_name =
        if fetch::looks_like_turtle(&fetched.bytes, &fetched.content_type, &fetched.filename) {
            if fetched.filename.ends_with(".ttl")
                || fetched.filename.ends_with(".n3")
                || fetched.filename.ends_with(".nt")
            {
                fetched.filename.clone()
            } else {
                "payload.ttl".into()
            }
        } else {
            let name = if fetched.filename.is_empty() {
                "payload.bin".into()
            } else {
                fetched.filename.clone()
            };
            name
        };
    let payload_path = run_dir.join(&payload_name);
    fs::write(&payload_path, &fetched.bytes).map_err(|e| format!("payload write: {e}"))?;
    let sha = format!("{:x}", Sha256::digest(&fetched.bytes));
    let ended = now_secs();
    let wrap = wrap_turtle(job, fetched, &sha, started, ended, &payload_name);
    let wrap_path = run_dir.join("wrap.ttl");
    fs::write(&wrap_path, wrap.as_bytes()).map_err(|e| format!("wrap.ttl: {e}"))?;
    let manifest = json!({
        "schema": "synth.job-run/v1",
        "job_id": job.id,
        "kind": job.kind,
        "source_url": fetched.url,
        "content_type": fetched.content_type,
        "bytes": fetched.bytes.len(),
        "sha256": sha,
        "payload": payload_name,
        "started_at": started,
        "ended_at": ended,
        "licence_note": "Inbox is staging. Review licence and sensitivity before promoting a .q42.",
    });
    fs::write(
        run_dir.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("manifest.json: {e}"))?;

    let mut q42_path = None;
    let mut promoted = None;
    let mut quin_count = None;
    if compile {
        let dest = run_dir.join("snapshot.q42");
        let is_yaml = payload_name.ends_with(".yaml") || payload_name.ends_with(".yml");
        let count = if is_yaml {
            compile_yaml_with_wrap_to_q42(
                &fetched.bytes,
                wrap.as_bytes(),
                &dest,
                &format!("urn:synth:job:{}", job.id),
            )?
        } else if fetch::looks_like_turtle(&fetched.bytes, &fetched.content_type, &payload_name) {
            let mut combined = wrap.into_bytes();
            combined.extend_from_slice(b"\n\n# --- fetched graph ---\n\n");
            combined.extend_from_slice(&fetched.bytes);
            compile_ttl_to_q42(&combined, &dest, &format!("urn:synth:job:{}", job.id))?
        } else if let Ok(crate::mcp_full::q42::ResolvedCompileFormat::Rdf(rdf_fmt, _)) =
            crate::mcp_full::q42::infer_compile_format(None, Some(&payload_name))
        {
            compile_rdf_with_wrap_to_q42(
                &fetched.bytes,
                rdf_fmt,
                wrap.as_bytes(),
                &dest,
                &format!("urn:synth:job:{}", job.id),
            )?
        } else {
            compile_ttl_to_q42(wrap.as_bytes(), &dest, &format!("urn:synth:job:{}", job.id))?
        };
        quin_count = Some(count);
        q42_path = Some(dest.display().to_string());
        if let Some(name) = job.out_q42.as_deref() {
            promoted = promote_q42(&dest, name)?;
        }
    }
    Ok(RunMeta {
        bytes: fetched.bytes.len(),
        content_type: fetched.content_type.clone(),
        sha256: Some(sha),
        source_url: Some(fetched.url.clone()),
        wrap_path: Some(wrap_path.display().to_string()),
        q42_path,
        promoted_q42: promoted,
        quin_count,
    })
}

fn promote_q42(src: &Path, name: &str) -> Result<Option<String>, String> {
    let Some(root) = crate::operator::workspace::effective_output_root() else {
        return Ok(None);
    };
    store::validate_out_q42(name)?;
    let dest = root.join(name);
    if dest.exists() {
        return Ok(None);
    }
    fs::copy(src, &dest).map_err(|e| format!("promote q42: {e}"))?;
    Ok(Some(dest.display().to_string()))
}

fn compile_ttl_to_q42(bytes: &[u8], dest: &Path, context_iri: &str) -> Result<usize, String> {
    if dest.exists() {
        return Err("Q42 destination already exists".into());
    }
    let ctx = qualia_core_db::q_hash(context_iri);
    let (quins, lex): (
        Vec<qualia_core_db::NQuin>,
        std::collections::HashMap<u64, String>,
    ) = qualia_core_db::ontology_loader::parse_ttl_bytes_to_quins_and_lex(bytes, ctx)
        .map_err(|e| format!("RDF parse failed: {e}"))?;
    if quins.is_empty() {
        return Err("RDF parsed to zero triples; refusing empty Q42 volume".into());
    }
    qualia_core_db::q42_volume::write_sorted_quins_volume_with_lex(dest, &quins, &lex, 0)
        .map_err(|e| format!("Q42 write failed: {e}"))?;
    Ok(quins.len())
}

fn compile_rdf_with_wrap_to_q42(
    rdf_bytes: &[u8],
    rdf_fmt: qualia_core_db::query::ingest_job::IngestRdfFormat,
    wrap_ttl: &[u8],
    dest: &Path,
    context_iri: &str,
) -> Result<usize, String> {
    if dest.exists() {
        return Err("Q42 destination already exists".into());
    }
    let ctx = qualia_core_db::q_hash(context_iri);
    let (mut quins, mut lex) =
        qualia_core_db::ontology_loader::parse_rdf_bytes_to_quins_and_lex(rdf_bytes, rdf_fmt, ctx)
            .map_err(|e| format!("RDF/OWL parse failed: {e}"))?;
    if let Ok((wrap_quins, wrap_lex)) =
        qualia_core_db::ontology_loader::parse_ttl_bytes_to_quins_and_lex(wrap_ttl, ctx)
    {
        quins.extend(wrap_quins);
        lex.extend(wrap_lex);
    }
    if quins.is_empty() {
        return Err("RDF/OWL parsed to zero triples; refusing empty Q42 volume".into());
    }
    qualia_core_db::q42_volume::write_sorted_quins_volume_with_lex(dest, &quins, &lex, 0)
        .map_err(|e| format!("Q42 write failed: {e}"))?;
    Ok(quins.len())
}

fn compile_yaml_with_wrap_to_q42(
    yaml_bytes: &[u8],
    wrap_ttl: &[u8],
    dest: &Path,
    context_iri: &str,
) -> Result<usize, String> {
    if dest.exists() {
        return Err("Q42 destination already exists".into());
    }
    let ctx = qualia_core_db::q_hash(context_iri);
    let (mut quins, mut lex, _shape) =
        qualia_core_db::q42::yaml_ld_q42::compile_yaml_ld_q42_auto(yaml_bytes, ctx, 1)
            .map_err(|e| format!("yaml-ld-q42 parse failed: {e}"))?;
    if let Ok((wrap_quins, wrap_lex)) =
        qualia_core_db::ontology_loader::parse_ttl_bytes_to_quins_and_lex(wrap_ttl, ctx)
    {
        quins.extend(wrap_quins);
        lex.extend(wrap_lex);
    }
    if quins.is_empty() {
        return Err("yaml-ld-q42 parsed to zero NQuins; refusing empty Q42 volume".into());
    }
    qualia_core_db::q42_volume::write_sorted_quins_volume_with_lex(dest, &quins, &lex, 0)
        .map_err(|e| format!("Q42 write failed: {e}"))?;
    Ok(quins.len())
}

fn wrap_turtle(
    job: &Job,
    fetched: &Fetched,
    sha: &str,
    started: u64,
    ended: u64,
    payload_name: &str,
) -> String {
    let run_iri = format!("urn:synth:inbox:{}:{}", store::slug_id(&job.id), started);
    let activity = format!("urn:synth:activity:{}:{}", store::slug_id(&job.id), started);
    let source = turtle_iri(&fetched.url);
    let title = turtle_str(&job.title);
    let format = turtle_str(&fetched.content_type);
    let issued = iso8601_utc(ended);
    let started_s = iso8601_utc(started);
    let ended_s = iso8601_utc(ended);
    let payload = turtle_str(payload_name);
    format!(
        r#"@prefix dct: <http://purl.org/dc/terms/> .
@prefix dcat: <http://www.w3.org/ns/dcat#> .
@prefix prov: <http://www.w3.org/ns/prov#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix spdx: <http://spdx.org/rdf/terms#> .
@prefix foaf: <http://xmlns.com/foaf/0.1/> .

<{run_iri}> a dcat:Distribution, prov:Entity ;
    dct:title {title} ;
    dct:source {source} ;
    dct:format {format} ;
    dct:issued "{issued}"^^xsd:dateTime ;
    dct:identifier "sha256:{sha}" ;
    dcat:mediaType {format} ;
    dcat:byteSize {bytes} ;
    dcat:downloadURL {source} ;
    spdx:checksum [
        a spdx:Checksum ;
        spdx:algorithm <http://spdx.org/rdf/terms#checksumAlgorithm_sha256> ;
        spdx:checksumValue "{sha}"
    ] ;
    prov:wasGeneratedBy <{activity}> ;
    prov:wasDerivedFrom {source} ;
    dct:description {payload} .

<{activity}> a prov:Activity ;
    dct:title "synth job {kind}" ;
    prov:startedAtTime "{started_s}"^^xsd:dateTime ;
    prov:endedAtTime "{ended_s}"^^xsd:dateTime ;
    prov:used {source} ;
    prov:wasAssociatedWith <urn:synth:agent:webizen-ai-synth> .

<urn:synth:agent:webizen-ai-synth> a prov:SoftwareAgent, foaf:Agent ;
    foaf:name "Webizen AI Synth" .
"#,
        bytes = fetched.bytes.len(),
        kind = job.kind,
        sha = sha,
    )
}

fn turtle_str(s: &str) -> String {
    format!(
        "\"{}\"",
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "")
    )
}

fn turtle_iri(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .filter(|c| *c != '<' && *c != '>' && *c != ' ' && *c != '\n' && *c != '\r')
        .collect();
    format!("<{cleaned}>")
}

pub(crate) fn iso8601_utc(secs: u64) -> String {
    let days = (secs / 86400) as i64;
    let tod = secs % 86400;
    let hh = tod / 3600;
    let mm = (tod % 3600) / 60;
    let ss = tod % 60;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_097) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    format!("{year:04}-{month:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}
