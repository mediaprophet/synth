// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

pub(super) fn run_compile_q42_cli(args: &[String]) -> Result<(), String> {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "Usage: synth compile --source FILE --out OUT.q42 [--format owl|rdfxml|n3|ttl|nt|nq|trig|jsonld|yaml-ld-q42|q42] [--context-iri IRI] [--segment-mib MIB] [--ingest]\n  Compiles an ontology or RDF dataset (including multi-hundred-MB OWL/RDF/XML files like fma.owl) into a sealed .q42 volume via QualiaDB."
        );
        return Ok(());
    }
    let mut source: Option<String> = None;
    let mut out: Option<String> = None;
    let mut format: Option<String> = None;
    let mut context_iri: Option<String> = None;
    let mut segment_mib: Option<u64> = None;
    let mut ingest = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--source" | "--input" | "-s" | "-i" if i + 1 < args.len() => {
                source = Some(args[i + 1].clone());
                i += 2;
            }
            "--out" | "--out-q42" | "-o" if i + 1 < args.len() => {
                out = Some(args[i + 1].clone());
                i += 2;
            }
            "--format" | "-f" if i + 1 < args.len() => {
                format = Some(args[i + 1].clone());
                i += 2;
            }
            "--context-iri" | "--context" if i + 1 < args.len() => {
                context_iri = Some(args[i + 1].clone());
                i += 2;
            }
            "--segment-mib" if i + 1 < args.len() => {
                segment_mib = Some(
                    args[i + 1]
                        .parse::<u64>()
                        .map_err(|_| "--segment-mib must be a positive integer")?,
                );
                i += 2;
            }
            "--ingest" | "--ingest-to-graph" => {
                ingest = true;
                i += 1;
            }
            other if !other.starts_with('-') && source.is_none() => {
                source = Some(other.to_owned());
                i += 1;
            }
            other if !other.starts_with('-') && out.is_none() => {
                out = Some(other.to_owned());
                i += 1;
            }
            other => {
                return Err(format!(
                    "Unknown `synth compile` flag `{other}` (use `synth compile --help`)"
                ))
            }
        }
    }
    let src_str = source.ok_or("synth compile requires --source <FILE>")?;
    let out_str = out.ok_or("synth compile requires --out <OUT.q42>")?;
    let src_path = std::path::PathBuf::from(&src_str);
    if !src_path.is_file() {
        return Err(format!("Source file does not exist: {}", src_path.display()));
    }
    let file_len = std::fs::metadata(&src_path)
        .map(|m| m.len())
        .map_err(|e| e.to_string())?;
    let dest_path = if std::path::Path::new(&out_str).is_absolute()
        || out_str.contains('/')
        || out_str.contains('\\')
    {
        std::path::PathBuf::from(&out_str)
    } else if let Some(root) = crate::operator::workspace::effective_output_root() {
        root.join(&out_str)
    } else {
        std::path::PathBuf::from(&out_str)
    };
    if let Some(parent) = dest_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let resolved_fmt =
        crate::mcp_full::q42::infer_compile_format(format.as_deref(), Some(&src_str))
            .map_err(|e| e.message)?;
    let (quin_count, lex_terms, sha) = crate::mcp_full::q42::compile_file_to_q42(
        &src_path,
        file_len,
        &dest_path,
        resolved_fmt,
        context_iri.as_deref(),
        ingest,
        segment_mib,
        true,
    )
    .map_err(|e| e.message)?;
    let payload = serde_json::json!({
        "schema": "synth.compile-q42/v1",
        "source": src_path.display().to_string(),
        "format": resolved_fmt.label(),
        "path": dest_path.display().to_string(),
        "quin_count": quin_count,
        "lex_terms": lex_terms,
        "sha256": sha,
        "ingested_to_graph": ingest,
        "graph_quin_count": qualia_core_db::daemon_graph::graph_quin_count(),
        "query": {
            "tool": "query_sparql",
            "vault_path": dest_path.display().to_string(),
            "cli": format!("synth sparql --vault \"{}\" --query \"SELECT ?s ?p ?o WHERE {{ ?s ?p ?o }} LIMIT 20\"", dest_path.display()),
        }
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?
    );
    Ok(())
}

pub(super) fn run_sparql_cli(args: &[String]) -> Result<(), String> {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "Usage: synth sparql --query \"SELECT ...\" [--vault FILE.q42] [--endpoint URL] [--bookmark ID] [--limit N] [--format json|xml|tsv|csv|ntriples]\n  Executes a SPARQL query against a .q42 volume, the resident daemon graph, or a remote/bookmarked SPARQL endpoint."
        );
        return Ok(());
    }
    let mut query: Option<String> = None;
    let mut vault: Option<String> = None;
    let mut endpoint: Option<String> = None;
    let mut bookmark: Option<String> = None;
    let mut limit: Option<u64> = None;
    let mut format: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--query" | "-q" if i + 1 < args.len() => {
                query = Some(args[i + 1].clone());
                i += 2;
            }
            "--vault" | "--vault-path" | "--q42" | "-v" if i + 1 < args.len() => {
                vault = Some(args[i + 1].clone());
                i += 2;
            }
            "--endpoint" | "-e" if i + 1 < args.len() => {
                endpoint = Some(args[i + 1].clone());
                i += 2;
            }
            "--bookmark" | "--bookmark-id" | "-b" if i + 1 < args.len() => {
                bookmark = Some(args[i + 1].clone());
                i += 2;
            }
            "--limit" | "-l" if i + 1 < args.len() => {
                limit = Some(
                    args[i + 1]
                        .parse::<u64>()
                        .map_err(|_| "--limit must be an integer")?,
                );
                i += 2;
            }
            "--format" | "-f" if i + 1 < args.len() => {
                format = Some(args[i + 1].clone());
                i += 2;
            }
            other if !other.starts_with('-') && query.is_none() => {
                query = Some(other.to_owned());
                i += 1;
            }
            other => {
                return Err(format!(
                    "Unknown `synth sparql` flag `{other}` (use `synth sparql --help`)"
                ))
            }
        }
    }
    let q = query.ok_or("synth sparql requires --query <SPARQL>")?;
    let mut req = serde_json::json!({ "query": q });
    if let Some(v) = vault {
        req["vault_path"] = serde_json::Value::String(v);
    }
    if let Some(ep) = endpoint {
        req["endpoint"] = serde_json::Value::String(ep);
    }
    if let Some(bm) = bookmark {
        req["bookmark_id"] = serde_json::Value::String(bm);
    }
    if let Some(lim) = limit {
        req["limit"] = serde_json::json!(lim);
    }
    if let Some(fmt) = format {
        req["format"] = serde_json::Value::String(fmt);
    }
    let mcp = crate::mcp_full::StandaloneSynthMcp::from_process_env().ok();
    let res = crate::mcp_full::q42::execute_sparql_tool(mcp.as_ref(), req)
        .map_err(|e| e.message)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&res).map_err(|e| e.to_string())?
    );
    Ok(())
}

pub(super) fn run_bioportal_cli(args: &[String]) -> Result<(), String> {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "Usage:\n  synth bioportal status\n  synth bioportal set-key <API_KEY>\n  synth bioportal list-local [--dir C:\\github\\ontology\\biomedical]\n  synth bioportal list-remote [--q QUERY] [--limit N]\n  synth bioportal download <ACRONYM> [--out-dir DIR] [--no-refactor] [--no-q42]\n  synth bioportal mappings <ACRONYM> <CLASS_IRI>\n  synth bioportal refactor <ACRONYM_OR_SOURCE_PATH> [--out-dir DIR] [--no-q42] [--ingest]\n  synth bioportal compile-biomedical [--acronym ACR] [--out-dir DIR] [--no-refactor]"
        );
        return Ok(());
    }
    let sub = args.first().map(String::as_str).unwrap_or("status");
    let mut req = serde_json::json!({});
    match sub {
        "status" => {
            req["action"] = serde_json::json!("status");
        }
        "set-key" | "set_api_key" => {
            let key = args
                .get(1)
                .ok_or("Usage: synth bioportal set-key <API_KEY>")?;
            req["action"] = serde_json::json!("set_api_key");
            req["api_key"] = serde_json::json!(key);
        }
        "list-local" | "list_local" => {
            req["action"] = serde_json::json!("list_local");
            if let Some(pos) = args.iter().position(|a| a == "--dir") {
                if let Some(d) = args.get(pos + 1) {
                    req["biomedical_dir"] = serde_json::json!(d);
                }
            }
        }
        "list-remote" | "list_remote" => {
            req["action"] = serde_json::json!("list_remote");
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--q" | "-q" if i + 1 < args.len() => {
                        req["q"] = serde_json::json!(args[i + 1]);
                        i += 2;
                    }
                    "--limit" | "-l" if i + 1 < args.len() => {
                        if let Ok(n) = args[i + 1].parse::<u64>() {
                            req["limit"] = serde_json::json!(n);
                        }
                        i += 2;
                    }
                    other if !other.starts_with('-') => {
                        req["q"] = serde_json::json!(other);
                        i += 1;
                    }
                    _ => i += 1,
                }
            }
        }
        "download" => {
            let acr = args
                .get(1)
                .ok_or("Usage: synth bioportal download <ACRONYM> [--out-dir DIR]")?;
            req["action"] = serde_json::json!("download");
            req["acronym"] = serde_json::json!(acr);
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--out-dir" | "-o" if i + 1 < args.len() => {
                        req["out_dir"] = serde_json::json!(args[i + 1]);
                        i += 2;
                    }
                    "--format" | "-f" if i + 1 < args.len() => {
                        req["download_format"] = serde_json::json!(args[i + 1]);
                        i += 2;
                    }
                    "--no-refactor" => {
                        req["refactor_owl"] = serde_json::json!(false);
                        i += 1;
                    }
                    "--no-q42" => {
                        req["compile_q42"] = serde_json::json!(false);
                        i += 1;
                    }
                    "--ingest" => {
                        req["ingest_to_graph"] = serde_json::json!(true);
                        i += 1;
                    }
                    _ => i += 1,
                }
            }
        }
        "mappings" => {
            let acr = args
                .get(1)
                .ok_or("Usage: synth bioportal mappings <ACRONYM> <CLASS_IRI>")?;
            let iri = args
                .get(2)
                .ok_or("Usage: synth bioportal mappings <ACRONYM> <CLASS_IRI>")?;
            req["action"] = serde_json::json!("mappings");
            req["acronym"] = serde_json::json!(acr);
            req["class_iri"] = serde_json::json!(iri);
        }
        "refactor" | "refactor-owl" | "refactor_owl" => {
            let target = args
                .get(1)
                .ok_or("Usage: synth bioportal refactor <ACRONYM_OR_SOURCE_PATH> [--out-dir DIR]")?;
            req["action"] = serde_json::json!("refactor_owl");
            if std::path::Path::new(target).exists() || target.contains('/') || target.contains('\\') || target.contains('.') {
                req["source_path"] = serde_json::json!(target);
            } else {
                req["acronym"] = serde_json::json!(target);
            }
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--out-dir" | "-o" if i + 1 < args.len() => {
                        req["out_dir"] = serde_json::json!(args[i + 1]);
                        i += 2;
                    }
                    "--out-q42" if i + 1 < args.len() => {
                        req["out_q42"] = serde_json::json!(args[i + 1]);
                        i += 2;
                    }
                    "--no-q42" => {
                        req["compile_q42"] = serde_json::json!(false);
                        i += 1;
                    }
                    "--ingest" => {
                        req["ingest_to_graph"] = serde_json::json!(true);
                        i += 1;
                    }
                    _ => i += 1,
                }
            }
        }
        "compile-biomedical" | "compile_biomedical" => {
            req["action"] = serde_json::json!("compile_biomedical");
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--acronym" | "-a" if i + 1 < args.len() => {
                        req["acronym"] = serde_json::json!(args[i + 1]);
                        i += 2;
                    }
                    "--out-dir" | "-o" if i + 1 < args.len() => {
                        req["out_dir"] = serde_json::json!(args[i + 1]);
                        i += 2;
                    }
                    "--dir" if i + 1 < args.len() => {
                        req["biomedical_dir"] = serde_json::json!(args[i + 1]);
                        i += 2;
                    }
                    "--no-refactor" => {
                        req["refactor_owl"] = serde_json::json!(false);
                        i += 1;
                    }
                    "--ingest" => {
                        req["ingest_to_graph"] = serde_json::json!(true);
                        i += 1;
                    }
                    other if !other.starts_with('-') => {
                        req["acronym"] = serde_json::json!(other);
                        i += 1;
                    }
                    _ => i += 1,
                }
            }
        }
        other => {
            return Err(format!(
                "Unknown `synth bioportal` subcommand `{other}` (use `synth bioportal --help`)"
            ))
        }
    }
    let mcp = crate::mcp_full::StandaloneSynthMcp::from_process_env()
        .unwrap_or_else(|_| crate::mcp_full::StandaloneSynthMcp::default());
    let res = crate::mcp_full::bioportal::dispatch_mcp(&mcp, req).map_err(|e| e.message)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&res).map_err(|e| e.to_string())?
    );
    Ok(())
}
