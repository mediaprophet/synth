//! Comprehensive MCP bridge uniting QualiaDB's full 60-tool `qualia-mcp` suite
//! (`engine-tools`) with Synth's categorical ontology, VibeScript production,
//! and Antigravity HTML presentation (`synth.presentation-html/v1`).
use crate::production::{ProducerRegistry, ProductionLimits};
use crate::NativeOutputRoot;
use qualia_mcp::{
    authoring::{AuthoringBackend, AuthoringTool, ProtocolLimits, ToolError},
    dispatch::enforce_fiduciary_tool_dispatch,
    registry::stable_mcp_tools,
    types::{McpIntentFrame, RawToolPayload},
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
};

#[path = "mcp_full/production.rs"]
mod production;
#[path = "mcp_full/contracts.rs"]
mod contracts;
#[path = "mcp_full/catalog.rs"]
mod catalog;
#[cfg(not(target_arch = "wasm32"))]
#[path = "mcp_full/q42.rs"]
pub mod q42;
#[cfg(not(target_arch = "wasm32"))]
#[path = "mcp_full/bioportal.rs"]
pub mod bioportal;
#[cfg(not(target_arch = "wasm32"))]
#[path = "mcp_full/colab.rs"]
pub mod colab;


/// Convert `qualia_mcp::stable_mcp_tools()` descriptors into `AuthoringTool` entries.
pub fn qualia_engine_authoring_tools() -> Vec<AuthoringTool> {
    stable_mcp_tools()
        .iter()
        .map(|desc| {
            let schema: Value = serde_json::from_str(desc.input_schema)
                .unwrap_or_else(|_| json!({"type": "object", "properties": {}}));
            AuthoringTool {
                name: desc.name.to_owned(),
                description: desc.description.to_owned(),
                input_schema: schema,
            }
        })
        .collect()
}

/// Dispatch a tool call to `qualia_mcp::dispatch::enforce_fiduciary_tool_dispatch`
/// and normalize the output into a JSON object for `AuthoringServer`.
pub fn dispatch_qualia_engine_tool(name: &str, value: &Value) -> Option<Result<Value, ToolError>> {
    let normalized = name.replace('.', "_");
    let exists = stable_mcp_tools()
        .iter()
        .any(|t| t.name == name || t.name == normalized);
    if !exists {
        return None;
    }
    let tool_id = if stable_mcp_tools().iter().any(|t| t.name == name) {
        name
    } else {
        normalized.as_str()
    };
    let raw_args = serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec());
    let intent = McpIntentFrame::default();
    let payload = RawToolPayload {
        tool_name: tool_id.as_bytes(),
        arguments_raw: &raw_args,
    };
    Some(match enforce_fiduciary_tool_dispatch(payload, &intent) {
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(map)) => Ok(Value::Object(map)),
            Ok(other) => Ok(json!({ "status": "ok", "tool": tool_id, "result": other })),
            Err(_) => Ok(json!({ "status": "ok", "tool": tool_id, "text": text })),
        },
        Err(err) => {
            use qualia_mcp::types::McpSystemError as E;
            let code = match &err {
                E::InvalidParameters | E::ParseError => "invalid_arguments",
                E::ToolNotFound => "unknown_operation",
                E::ToolNotReady | E::FeatureNotEnabled => "operation_unavailable",
                E::ExecutionFailed(_) => "execution_failed",
                E::SanctuaryGateTriggered | E::IntentFrameViolation => "permission_denied",
            };
            let message: String = err.to_string().chars().take(3500).collect();
            Err(ToolError::new(code, message))
        },
    })
}

/// Standalone comprehensive MCP backend for `synth mcp` (Antigravity IDE, Antigravity 2.0,
/// and `vendor/antigravity-sdk-python` `McpStdioServer`), exposing all 60 QualiaDB MCP
/// tools plus Synth's standalone capabilities, ontology, and HTML presentation tools.
pub struct StandaloneSynthMcp {
    output_root: Option<NativeOutputRoot>,
    input_root: Option<production::InputRoot>,
}

impl Default for StandaloneSynthMcp {
    fn default() -> Self {
        Self {
            output_root: None,
            input_root: None,
        }
    }
}

impl StandaloneSynthMcp {
    pub fn with_input_root(mut self, root: &Path) -> Result<Self, String> {
        self.input_root = Some(production::InputRoot::admit(root)?);
        Ok(self)
    }
    pub fn with_output_root(mut self, root: NativeOutputRoot) -> Self {
        self.output_root = Some(root);
        self
    }

    /// Operator-configured native directory (`SYNTH_OUTPUT_ROOT` or `~/.synth/workspace.json`). Unset means writes are refused.
    pub fn from_process_env() -> Result<Self, String> {
        crate::session_admission::init_gpu_policy_on_startup();
        let mut mcp = Self::default();
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(out_dir) = crate::operator::workspace::effective_output_root() {
                mcp.output_root = Some(NativeOutputRoot::admit(&out_dir)?);
            }
            if let Some(in_dir) = crate::operator::workspace::effective_input_root() {
                mcp.input_root = Some(production::InputRoot::admit(&in_dir)?);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            if let Ok(raw) = std::env::var("SYNTH_OUTPUT_ROOT") {
                if !raw.trim().is_empty() {
                    mcp.output_root = Some(NativeOutputRoot::admit(Path::new(raw.trim()))?);
                }
            }
            if let Ok(raw) = std::env::var("SYNTH_INPUT_ROOT") {
                if !raw.trim().is_empty() {
                    mcp.input_root = Some(production::InputRoot::admit(Path::new(raw.trim()))?);
                }
            }
        }
        Ok(mcp)
    }

    fn confined_destination(&self, name: &str, ext: &str, err_msg: &str) -> Result<PathBuf, ToolError> {
        let root = self.output_root.as_ref().ok_or_else(|| {
            ToolError::new(
                "native_output_unconfigured",
                "Native output destination not configured",
            )
        })?;
        root.destination_with_ext(name, ext, err_msg)
            .map_err(|e| ToolError::new("native_output_refused", e))
    }

    pub fn synth_tools() -> Vec<AuthoringTool> {
        let object = |props: Value, required: Vec<&str>| {
            json!({
                "type": "object",
                "properties": props,
                "required": required,
                "additionalProperties": false
            })
        };
        vec![
            AuthoringTool {
                name: "synth_find".into(),
                description: "Find QualiaDB / Etalon / Hypermedia morphisms and Synth MCP tools by keyword. q=xpbd|nla|ik|navmesh|camera|input|gis|osm|n3|sparql|hmc|q42. Synth is the development tool; QualiaPortal is the visitor runtime.".into(),
                input_schema: object(crate::agent_index::find_arg_schema(), vec!["q"]),
            },
            AuthoringTool {
                name: "synth_capabilities".into(),
                description: "Webizen AI Synth product card (development tool, not the visitor runtime) plus admitted Vibe/Etalon providers and the SDK-to-Etalon NQuin48 parity probe".into(),
                input_schema: object(json!({}), vec![]),
            },
            AuthoringTool {
                name: "synth_ontology_categories".into(),
                description: "Inspect the admitted asset ontology categories with example morphism IDs. Use synth_find to search.".into(),
                input_schema: object(json!({}), vec![]),
            },
            AuthoringTool {
                name: "synth_ontology_morphisms".into(),
                description: format!(
                    "Inspect the {} asset production morphisms (paged: category, id, q, offset, limit, detail=ids|summary|full). Default 40 summaries. q=xpbd searches kinetics.",
                    crate::production::assets::OPERATIONS.len()
                ),
                input_schema: object(catalog::filter_schema(), vec![]),
            },
            AuthoringTool {
                name: "synth_operations".into(),
                description: format!(
                    "List the {} admitted QualiaDB/Etalon/Hypermedia asset operations (paged: category, id, q, offset, limit, detail=ids|summary|full). Default 40 summaries so Grok MCP does not overflow. Prefer synth_find for keyword lookup.",
                    crate::production::assets::OPERATIONS.len()
                ),
                input_schema: object(catalog::filter_schema(), vec![]),
            },
            AuthoringTool {
                name: "synth_profiles".into(),
                description: "List registered AssetProducer profiles and versions".into(),
                input_schema: object(json!({}), vec![]),
            },
            AuthoringTool {
                name: "synth_environment_bootstrap".into(),
                description: "Bootstrap Webizen AI Synth's self-produced tray & studio environment (examples/tray_environment.vibe), probe Webizen Desktop presence, and scan the local LLM model vault".into(),
                input_schema: object(json!({}), vec![]),
            },
            AuthoringTool {
                name: "synth_operation_contracts".into(),
                description: "Inspect execution host, handle lifetime and explicit encoded/record output recipes (paged). Recipes declare field extraction and encoding; never infer output types from namespaces.".into(),
                input_schema: object(catalog::filter_schema(), vec![]),
            },
            AuthoringTool {
                name: "synth_compile_q42".into(),
                description: "Compile OWL/RDF/XML (.owl/.rdf/.xml), N3 (preferred; N3Logic + SHACL), Turtle (.ttl), N-Triples (.nt), N-Quads (.nq), TriG (.trig), JSON-LD (.jsonld), CBOR-LD (.cborld), RDF/JSON (.rj), or yaml-ld-q42 (.yaml/.yml/.q42.yaml) — or copy an existing .q42 — from SYNTH_INPUT_ROOT (streamed up to 4 GiB via QualiaDB) or inline rdf_data, seal a create-only .q42 under SYNTH_OUTPUT_ROOT, optionally ingest the daemon graph. Query with query_sparql vault_path.".into(),
                input_schema: {
                    let mut schema = object(
                    json!({
                        "source_path": {"type":"string","maxLength":4096,"description":"OWL/RDF/XML/N3/TTL/NT/NQ/TriG/JSON-LD/YAML-LD-Q42/Q42 file (including .gz/.zst) under SYNTH_INPUT_ROOT."},
                        "rdf_data": {"type":"string","maxLength":16777216,"description":"Inline N3 (preferred), OWL/RDF/XML, Turtle, or yaml-ld-q42 when the agent fetched a datasource"},
                        "format": {"type":"string","enum":["owl","rdf","rdfxml","xml","ttl","turtle","n3","nt","ntriples","nq","nquads","trig","jsonld","json-ld","yaml","yml","yaml-ld-q42","yamlld","cbor","cborld","rj","rdfjson","q42"]},
                        "out_q42": {"type":"string","maxLength":96,"pattern":"^[A-Za-z0-9_-][A-Za-z0-9._-]*\\.q42$"},
                        "ingest_to_graph": {"type":"boolean"},
                        "context_iri": {"type":"string","maxLength":1024},
                        "segment_mib": {"type":"integer","minimum":1,"description":"Optional max segment size in MiB for multi-segment .q42 volume sets"}
                    }),
                    vec!["out_q42"],
                    );
                    schema["oneOf"] = json!([{ "required": ["source_path", "out_q42"] }, { "required": ["rdf_data", "out_q42"] }]);
                    schema
                },
            },
            AuthoringTool {
                name: "synth_operator_status".into(),
                description: "Operator snapshot: Ecopunk production rules, recent MCP events, local git describe/tags. Pass fetch=true to ls-remote origin tags. Never auto-replaces a locked synth.exe. Browser: GET /operator.".into(),
                input_schema: object(
                    json!({
                        "fetch": {"type":"boolean","description":"Also git ls-remote --tags origin. Reports only; never overwrites the running binary."}
                    }),
                    vec![],
                ),
            },
            AuthoringTool {
                name: "synth_production_rules".into(),
                description: "Evaluate Ecopunk production rules. Biosphere non-fiction taxa require sourced .q42 evidence before model/produce. compile_q42 and graph queries are the evidence path and stay allowed. Encyclopedia is Ecopunk.".into(),
                input_schema: object(
                    json!({
                        "domain": {"type":"string","maxLength":64},
                        "taxon": {"type":"string","maxLength":128},
                        "fiction": {"type":"boolean"},
                        "action": {"type":"string","maxLength":64},
                        "evidence_q42": {"type":"string","maxLength":4096}
                    }),
                    vec![],
                ),
            },
            AuthoringTool {
                name: "synth_bookmarks".into(),
                description: "Semantic bookmarks for N3/RDF dumps, SPARQL endpoints, and GIS sources (OSM/DEM/STAC later). Store public metadata in .synth/bookmarks.json. Agent enrichment: data_endpoint when the user pasted a landing page, requires_api_key / api_key_env when auth is needed. action=set_secret writes .synth/secrets.json (gitignored); list/get never return secret values. Fetch with synth_jobs into .synth/inbox; compile N3 with synth_compile_q42.".into(),
                input_schema: object(
                    json!({
                        "action": {"type":"string","enum":["list","get","upsert","forget","set_secret"]},
                        "id": {"type":"string","maxLength":96},
                        "url": {"type":"string","maxLength":2048,"description":"http(s) landing page, SPARQL endpoint, or RDF dump. Credential query params are stripped."},
                        "title": {"type":"string","maxLength":256},
                        "kind": {"type":"string","enum":["sparql","rdf","gis","rest","csv","page"]},
                        "data_endpoint": {"type":"string","maxLength":2048},
                        "formats": {"type":"array","maxItems":8,"items":{"type":"string","maxLength":32}},
                        "requires_api_key": {"type":"boolean"},
                        "api_key_env": {"type":"string","maxLength":128,"description":"Name of the env var or secret slot. Not the key itself."},
                        "auth": {"type":"string","maxLength":32},
                        "licence": {"type":"string","maxLength":256},
                        "notes": {"type":"string","maxLength":8192},
                        "agent_notes": {"type":"string","maxLength":8192},
                        "domain": {"type":"string","maxLength":64},
                        "tags": {"type":"array","maxItems":16,"items":{"type":"string","maxLength":64}},
                        "secret": {"type":"string","maxLength":4096,"description":"Only with action=set_secret. Written to gitignored .synth/secrets.json."}
                    }),
                    vec![],
                ),
            },
            AuthoringTool {
                name: "synth_bioportal".into(),
                description: "BioPortal Biomedical Ontology & No-Commodification-of-Life OWL -> Linked References + SHACL Shapes + N3Logic Rules + .q42 pipeline. Uses the API key stored in gitignored .synth/secrets.json (bookmark id='bioportal') or BIOPORTAL_API_KEY. Actions: status, set_api_key, list_local, list_remote, download, mappings, refactor_owl (strips owl:Thing/owl:NamedIndividual, converts owl:Class to skos:Concept linked references, compiles owl:Restriction to SHACL shapes and class/property axioms to N3Logic), compile_biomedical.".into(),
                input_schema: object(
                    json!({
                        "action": {"type":"string","enum":["status","set_api_key","list_local","list_remote","download","mappings","refactor_owl","compile_biomedical"]},
                        "acronym": {"type":"string","maxLength":64,"description":"BioPortal ontology acronym (e.g. FMA, UBERON, COGAT, AISM, ICF, PHAGE, PMO, SNMI)"},
                        "q": {"type":"string","maxLength":256,"description":"Optional filter query for list_remote"},
                        "source_path": {"type":"string","maxLength":4096,"description":"Local OWL/RDF/Turtle ontology file under SYNTH_INPUT_ROOT or ontology/biomedical/"},
                        "out_dir": {"type":"string","maxLength":4096,"description":"Output directory for refactored _refs.ttl, _shapes.shacl.ttl, _rules.n3, and .q42"},
                        "out_q42": {"type":"string","maxLength":96,"pattern":"^[A-Za-z0-9_-][A-Za-z0-9._-]*\\.q42$"},
                        "class_iri": {"type":"string","maxLength":2048,"description":"Class IRI for action=mappings"},
                        "download_format": {"type":"string","enum":["rdf","owl","ttl","csv"]},
                        "compile_q42": {"type":"boolean"},
                        "refactor_owl": {"type":"boolean"},
                        "ingest_to_graph": {"type":"boolean"},
                        "segment_mib": {"type":"integer","minimum":1},
                        "limit": {"type":"integer","minimum":1,"maximum":500},
                        "api_key": {"type":"string","maxLength":256,"description":"Only with action=set_api_key; written to gitignored .synth/secrets.json"},
                        "biomedical_dir": {"type":"string","maxLength":4096}
                    }),
                    vec![],
                ),
            },
            #[cfg(not(target_arch = "wasm32"))]
            AuthoringTool {
                name: "synth_colab".into(),
                description: "Google Colab Ultra Heavy-Compute Burst Extension (A100 40/80GB or L4 24GB + 83GB High-RAM). Dual transport: HTTPS tunnel (Bearer auth in gitignored .synth/secrets.json id='colab-ultra') or local Google Drive sync queue. Supports GPU-availability retry scheduling (action=schedule|list_schedules|tick_schedules|cancel_schedule with retry_interval_minutes, min_vram_gib, preferred_gpus, max_attempts, max_wait_minutes; ticked automatically by `synth operator` or foreground `--wait`). Routines: trellis2_image_to_3d & trellis2_multiview_to_3d (microsoft/TRELLIS.2-4B O-Voxel 512^3-1536^3 -> 4K PBR .glb + .ovoxel.json multi-segment M64HoloRecord clusters & VOX0 DAG nodes -> automatic Holographic .10d v2 HOLO 0x0306 + CBLD + PROV + .synth/changelog.json conversion) and ontology_compile_q42 (83GB High-RAM OWL/RDF/BioPortal -> .q42 volume compilation).".into(),
                input_schema: object(colab::colab_arg_schema_properties(), vec![]),
            },
            AuthoringTool {
                name: "synth_jobs".into(),
                description: "Downloader and scheduler. Fetch http(s) into .synth/inbox (gitignored staging), wrap PROV/DCT/DCAT, compile N3/Turtle to .q42. action=add|list|get|run|run_due|enable|disable|forget. kind=fetch|ingest|compile. GIS/OSM/DEM/STAC ingest is opt-in later; geodesy morphisms bake maps now. Operator ticks due jobs; synth mcp does not start the scheduler. Max 16 MiB. Secrets stay in .synth/secrets.json.".into(),
                input_schema: object(
                    json!({
                        "action": {"type":"string","enum":["list","get","add","upsert","forget","enable","disable","run","run_due"]},
                        "id": {"type":"string","maxLength":96},
                        "kind": {"type":"string","enum":["fetch","ingest","compile"]},
                        "title": {"type":"string","maxLength":256},
                        "url": {"type":"string","maxLength":2048,"description":"http(s) dump, SPARQL endpoint, or landing URL. Credential query params are rejected."},
                        "bookmark_id": {"type":"string","maxLength":96,"description":"Reuse a semantic bookmark URL / data_endpoint / secret."},
                        "source_path": {"type":"string","maxLength":4096,"description":"Local file under SYNTH_INPUT_ROOT for kind=compile."},
                        "query": {"type":"string","maxLength":32768,"description":"Optional SPARQL CONSTRUCT/DESCRIBE body (POST)."},
                        "out_q42": {"type":"string","maxLength":96,"pattern":"^[A-Za-z0-9_-][A-Za-z0-9._-]*\\.q42$"},
                        "interval_secs": {"type":"integer","minimum":0,"description":"0 = run once (manual or first due). Repeat uses max(interval, 60)."},
                        "enabled": {"type":"boolean"}
                    }),
                    vec![],
                ),
            },
            AuthoringTool {
                name: "synth_update".into(),
                description: "Check GitHub Releases, download+verify+apply the latest signed portable (action=upgrade), or verify/apply a local artifact. Signatures are Ed25519 over SHA-256 (context synth.release.sha256.v1). upgrade/apply copy to a sibling synth.new.exe and never overwrite a locked synth.exe. sign/keygen stay on the CLI.".into(),
                input_schema: object(
                    json!({
                        "action": {"type":"string","enum":["check","upgrade","verify","apply"]},
                        "artifact": {"type":"string","maxLength":4096},
                        "sig": {"type":"string","maxLength":4096},
                        "dest": {"type":"string","maxLength":4096,"description":"Directory to copy a verified artifact into. Defaults to the running binary's parent."}
                    }),
                    vec![],
                ),
            },
            AuthoringTool {
                name: "synth_annotations".into(),
                description: "List, add, or mark addressed spatial/temporal viewport annotations (.synth/annotations.json) so agents can close the visual/motion review feedback loop (REQ-2.4).".into(),
                input_schema: object(
                    json!({
                        "action": {"type":"string","enum":["list","add","mark_addressed"]},
                        "project_dir": {"type":"string","maxLength":4096},
                        "id": {"type":"string","maxLength":128},
                        "lane": {"type":"string","enum":["working","delivered"]},
                        "file": {"type":"string","maxLength":512},
                        "comment": {"type":"string","maxLength":8192},
                        "rating": {"type":"integer","minimum":0,"maximum":5},
                        "camera_yaw": {"type":"number"},
                        "camera_pitch": {"type":"number"},
                        "camera_distance": {"type":"number"},
                        "time_seconds": {"type":"number"},
                        "frame_index": {"type":"integer"}
                    }),
                    vec![],
                ),
            },
            AuthoringTool {
                name: "synth_sessions".into(),
                description: "Inspect multi-agent concurrent production sessions, resource admission slots (SYNTH_OUTPUT_ROOT/.synth/slots.json), and Local GPU / Port 4242 runtime profile (REQ-4 & REQ-5).".into(),
                input_schema: object(
                    json!({
                        "gpu_backend": {"type":"string","enum":["auto","vulkan","cuda","dx12","metal","gl","webgpu-wasm","webgl2-wasm","cpu"]}
                    }),
                    vec![],
                ),
            },
            #[cfg(not(target_arch = "wasm32"))]
            AuthoringTool {
                name: "synth_workspace".into(),
                description: "Configure Synth's external production output root (persisted in ~/.synth/workspace.json, e.g. C:\\synth-output, keeping heavy artefacts outside Git repos for clean backups), allocate structured project runs (projects/<project>/runs/<run-id>/{artifacts,previews,receipts,scratch} + staged/), run marker-verified garbage cleanup (dry-run by default; purges headless browser profiles, embedded Cargo .pdb/.rlib, .lock/.tmp/.dxf, and optional older unpromoted runs while protecting .synth/ and staged/), or relocate legacy repo production directories.".into(),
                input_schema: object(
                    json!({
                        "action": {"type":"string","enum":["status","set_root","new_run","list_projects","clean","relocate"]},
                        "output_root": {"type":"string","maxLength":4096,"description":"Target external production root (e.g. C:\\synth-output) for action=set_root|new_run|relocate"},
                        "input_root": {"type":"string","maxLength":4096,"description":"Optional default SYNTH_INPUT_ROOT (e.g. C:\\github) for action=set_root"},
                        "redirect_legacy_repo_production": {"type":"boolean","description":"Redirect legacy <repo>/synth/production SYNTH_OUTPUT_ROOT values to output_root (default true)"},
                        "default_keep_runs_per_project": {"type":"integer","minimum":0,"maximum":1000},
                        "sync_clients": {"type":"boolean","description":"Also update local MCP client config files (.agents/mcp_config.json, ~/.gemini/config/mcp_config.json, .grok/config.toml)"},
                        "project": {"type":"string","maxLength":80,"pattern":"^[A-Za-z0-9_][A-Za-z0-9_-]*$","description":"Project slug for action=new_run"},
                        "run_id": {"type":"string","maxLength":80,"pattern":"^[A-Za-z0-9_][A-Za-z0-9_-]*$","description":"Optional run identifier for action=new_run"},
                        "target_dir": {"type":"string","maxLength":4096,"description":"Optional target directory for action=clean (defaults to active output_root)"},
                        "from_dir": {"type":"string","maxLength":4096,"description":"Legacy production directory to relocate from (defaults to <repo>/production)"},
                        "apply": {"type":"boolean","description":"Execute deletions/moves when true; false (default) performs a safe dry-run"},
                        "include_dxf": {"type":"boolean","description":"Also clean intermediate .dxf scratch files"},
                        "include_embedded_builds": {"type":"boolean","description":"Clean embedded Cargo target dirs and .pdb/.rlib/.rmeta files (default true)"},
                        "include_browser_profiles": {"type":"boolean","description":"Clean headless Chrome/Chromium profile & shader cache directories (default true)"},
                        "include_temp_scratch": {"type":"boolean","description":"Clean .tmp/.lock/.pyc/__pycache__ and run scratch/ contents (default true)"},
                        "keep_latest_runs": {"type":"integer","minimum":0,"maximum":1000,"description":"Optional number of latest unpromoted .synth-run.json runs to retain per project"},
                        "purge_garbage_first": {"type":"boolean","description":"Purge garbage in from_dir before relocating (default true)"}
                    }),
                    vec![],
                ),
            },
            AuthoringTool {
                name: "synth_gpu".into(),
                description: "Inspect or select Synth's physical GPU adapter preference (default: discrete-only, refusing Intel/on-board integrated GPUs so the host desktop never throttles or locks up) and graphics/compute backend (default: vulkan; also cuda, dx12, metal, gl, auto). Persists in .synth/gpu-config.json.".into(),
                input_schema: object(
                    json!({
                        "action": {"type":"string","enum":["status","list","set"]},
                        "preference": {"type":"string","description":"discrete-only (default; blocks on-board iGPU), discrete, integrated, or name:<substring>"},
                        "backend": {"type":"string","enum":["vulkan","cuda","dx12","metal","gl","auto","cpu"]},
                        "reject_igpu": {"type":"boolean","description":"When true (default), strictly refuse DeviceType::IntegratedGpu adapters"},
                        "adapter_name_filter": {"type":"string","maxLength":128,"description":"Optional substring filter for adapter name (e.g. RTX, NVIDIA)"}
                    }),
                    vec![],
                ),
            },
            AuthoringTool {
                name: "synth_changelog_license".into(),
                description: "Inspect or update an asset's SVN-style signed revision changelog (.synth/changelog.json) and Dual-Regime Semantic License Contract (.synth/license-contract.json: PermissiveCommonsPaydown vs. PerpetualCreativeRoyalty vs. CC-BY-NC-ND-4.0) (REQ-6).".into(),
                input_schema: object(
                    json!({
                        "action": {"type":"string","enum":["inspect","set_license"]},
                        "project_dir": {"type":"string","maxLength":4096},
                        "asset_id": {"type":"string","maxLength":512},
                        "regime": {"type":"string","enum":["commons_paydown","perpetual_royalty","cc_by_nc_nd","qualia_cc_by_nc_nd","sanctuary"]},
                        "target_pool_t_cents": {"type":"integer","minimum":0},
                        "roi_multiplier": {"type":"number","minimum":1.0,"maximum":10.0},
                        "settled_s_cents": {"type":"integer","minimum":0},
                        "upstream_source_license": {"type":"string","maxLength":128}
                    }),
                    vec![],
                ),
            },
            AuthoringTool {
                name: "synth_validate_model".into(),
                description: "Validate an asset's computational model parameters (required physical/anatomical/kinetic fields by subject_class, ClaimBasis/EpistemicTier classification, 1..N reference bindings, QUDT bounds, 5-layer topological containment / radial tissue depth d in [0,1] / cavity SDF phi <= -eps / visceral tethering / enthesis UV lock & retinacular pulleys, 4-regime pathological mechanics with DOID/HP SHACL exception guard, ShEx ShapeMap streaming LoD & stratified cyclic recursion, and .10d HOLO/MSTR/CBLD/KLOD0..KLOD3 sections) (REQ-7 & REQ-8).".into(),
                input_schema: object(
                    json!({
                        "subject_class": {"type":"string","enum":["VascularPlant","Flora","VertebrateFauna","HumanAnatomy","MechanicalVehicle","MadeArtefact"]},
                        "asset_10d_path": {"type":"string","maxLength":4096},
                        "fields": {"type":"array","items":{"type":"object"}},
                        "topological_layers": {"type":"array","items":{"type":"object"},"description":"Optional radial tissue/botanical layer & pathological regime samples (entity_id, layer_kind, d_min, d_max, parent_cavity_id, suspended_by_id, enthesis_bindings, crosses_polyaxial_joint, retinaculum_or_compartment_id, diaphyseal_growth_s_range, max_cavity_sdf_phi_m, cavity_clearance_eps_m, max_enthesis_uv_drift_m, volume_det_f, pathology_regime, pathology_ontology_ref, is_encapsulated, boundary_behavior, authorized_exception, adipose_mean_cell_volume_pl, adipose_cell_density_per_mm3, retinacula_cutis_septa_tethers, tumor_to_host_stiffness_ratio, pathogen_causal_pathway, reaction_diffusion_pde_active, independent_rash_mesh_count)"},
                        "shex_nodes": {"type":"array","items":{"type":"object"},"description":"Optional ShEx ShapeMap nodes (node_id, shape, did, ontology_ref, stream_state=LoadedHmcPayload|WireframeStub, sdf_buffer_offset, ten_d_vector_ref, bounding_sphere_radius, chunk_endpoint, cyclic_links)"},
                        "data_ttl": {"type":"string","maxLength":1048576,"description":"Optional Turtle/N3 data graph to validate against shapes_ttl using QualiaDB's native SHACL + modality extensions engine"},
                        "shapes_ttl": {"type":"string","maxLength":1048576,"description":"Optional SHACL Turtle shapes (supporting sh:deonticObligate/Permit/Forbid, sh:valuesConsentNonCoerced, sh:valuesHarmBelowCeiling, sh:not owl:Thing, etc.)"}
                    }),
                    vec![],
                ),
            },
            AuthoringTool {
                name: "synth_verify_outputs".into(),
                description: "Run automated multi-format render and output verification (.10d CRC-32C/frustum bounds/KLOD, .png, .svg, .emf, .m64, .q42, .hmc, .mp4, .wav, .qac, .dxf) and return a pass|fail|error matrix (REQ-9).".into(),
                input_schema: object(
                    json!({
                        "export_dir": {"type":"string","maxLength":4096}
                    }),
                    vec![],
                ),
            },
            AuthoringTool {
                name: "synth_convert_3d".into(),
                description: "Convert an existing 3D formatted asset or multi-node scene (.glb/.gltf static or living scene with skins/anims/morphs, .obj, .stl, or legacy .10d) into a Holographic .10d v2 Mode-A Archetype + Mode-B scene instances + attested PRV1/CBLD source-licensing & provenance package (Phase 1).".into(),
                input_schema: object(
                    json!({
                        "source_path": {"type":"string","maxLength":4096},
                        "out_dir": {"type":"string","maxLength":4096},
                        "format": {"type":"string","enum":["glb","gltf","obj","stl","10d"]},
                        "asset_uri": {"type":"string","maxLength":1024},
                        "domain_id": {"type":"integer","minimum":1},
                        "spdx_license": {"type":"string","maxLength":128,"description":"Mandatory source license identifier (e.g. CC-BY-NC-ND-4.0, CC-BY-4.0, PC-PAYDOWN-1.0)"},
                        "creator": {"type":"string","maxLength":512},
                        "attribution_notice": {"type":"string","maxLength":2048,"description":"Mandatory UTF-8 attribution and copyright notice"},
                        "origin_uri": {"type":"string","maxLength":2048},
                        "embed_full_source_bytes": {"type":"boolean"},
                        "quality_profile": {"type":"string","enum":["preview","production16","authoring","exhibit"],"description":"Optional container budget profile (preview | production16 | authoring | exhibit). exhibit also emits the 3-Part Open Master Archive manifest."},
                        "epistemic_class": {"type":"string","enum":["VIS_ONLY","BIOPHYSICAL_PROSPECT","CalibratedMeasurement","EMPIRICAL","MODEL_ESTIMATE","HYPOTHESIS","COUNTERFACTUAL","FICTIONAL"],"description":"Optional EMF Schema 134 epistemic band class. Defaults to VIS_ONLY (fail-closed on non-visible standpoints)."},
                        "emit_open_master_manifest": {"type":"boolean","description":"Emit {stem}-open-master.json linking editable KLOD0..KLOD3 open masters, PBR/spectral maps, and N3/SHACL provenance alongside the sealed .10d v2."},
                        "emf_standpoint": {"type":"string","maxLength":64,"description":"Optional default EmfObserverStandpoint (default HumanPhotopicD65; VIS_ONLY rejects non-visible standpoints fail-closed)."}
                    }),
                    vec!["source_path","out_dir","spdx_license","attribution_notice"],
                ),
            },
            AuthoringTool {
                name: "synth_produce_present".into(),
                description: "Execute QualiaDB/Etalon/Hypermedia asset operations inside one bounded ProductionSession (development tool, not the visitor runtime). Bind local inputs under SYNTH_INPUT_ROOT; save create-only HMC/HTML and export resources under SYNTH_OUTPUT_ROOT. New scene assets are extra HMC/.10d/.q42 files; the host does not rebuild. Handles expire after source evaluation. Biosphere non-fiction (domain=biosphere, fiction=false) requires evidence_q42 or ecopunk/entities/taxa/{taxon}/*.q42.".into(),
                input_schema: {
                    let mut schema = object(
                    json!({
                        "source": {
                            "type": "string",
                            "maxLength": 4 * 1024 * 1024
                        },
                        "source_path": {"type":"string", "maxLength":4096, "description":"UTF-8 source file under SYNTH_INPUT_ROOT; provide exactly one of source and source_path."},
                        "profile": {"type": "string", "maxLength": 64},
                        "quality_profile": {"type":"string","enum":["preview","production16","authoring","exhibit"],"description":"Default production16/authoring admits a 128 MiB packed .10d ring, 2 GiB aggregate, and 2304 MiB package so raw CAD (boolean unions) can stay complicated. exhibit admits 512 MiB ring, 4 GiB aggregate, and 4608 MiB package for lossless multi-section .10d v2 / Open Master archives. Graphics container rings are separate from the 42 MiB Q42 Sentinel (which remains strictly enforced on .q42 reasoning hot-paths) and the p64/LLM VRAM ledger (6 GiB default). preview is the conservative 16/64/80 MiB leftover. Mesh size caps stay 200k/400k. Runtime cost uses hypermedia.manifold.simplify mode=optimize; that does not replace or degrade the source solid."},
                        "inputs": {"type": "array", "maxItems": ProductionLimits::default().resources,
                            "items": {"type": "object", "additionalProperties": false,
                                "required": ["key", "kind", "path"], "properties": {
                                    "key": {"type": "string", "maxLength": 1024},
                                    "kind": {"type": "string", "maxLength": 64},
                                    "path": {"type": "string", "maxLength": 4096}
                                }}},
                        "export_dir": {"type": "string", "maxLength": 96, "pattern": "^[A-Za-z0-9_-][A-Za-z0-9._-]*$"},
                        "preview_assets": {"type": "array", "maxItems": 8, "items": {"type": "string", "maxLength": 1024}, "description": "Exported .10d resource keys to render with native preview; requires export_dir."},
                        "receipt_json": {"type": "string", "maxLength": 96, "pattern": "^[A-Za-z0-9_-][A-Za-z0-9._-]*\\.json$"},
                        "out_hmc": {
                            "type": "string",
                            "maxLength": 96,
                            "pattern": "^[A-Za-z0-9_-][A-Za-z0-9._-]*\\.hmc$"
                        },
                        "present_html": {
                            "type": "string",
                            "maxLength": 96,
                            "pattern": "^[A-Za-z0-9_-][A-Za-z0-9._-]*\\.html$"
                        },
                        "domain": {"type":"string","maxLength":64,"description":"Encyclopedia domain. biosphere + fiction=false gates geometry until evidence .q42 exists."},
                        "taxon": {"type":"string","maxLength":128,"description":"Ecopunk taxon id, e.g. corymbia-aparrerinja"},
                        "fiction": {"type":"boolean"},
                        "evidence_q42": {"type":"string","maxLength":4096,"description":"Path to a sealed evidence .q42 (under SYNTH_INPUT_ROOT or absolute)"},
                        "session_id": {"type":"string","maxLength":128,"description":"Optional multi-agent session ID for slot lease management"},
                        "agent_id": {"type":"string","maxLength":128,"description":"Optional calling agent ID for slot attribution"},
                        "wait_ms": {"type":"integer","minimum":0,"maximum":15000,"description":"Optional FIFO wait time in ms when production slots are busy"},
                        "gpu_backend": {"type":"string","enum":["auto","vulkan","cuda","dx12","metal","gl","webgpu-wasm","webgl2-wasm","cpu"]},
                        "verify_outputs": {"type":"boolean","description":"Automatically run multi-format output verification (REQ-9.1) on export_dir"},
                        "project": {"type":"string","maxLength":80,"pattern":"^[A-Za-z0-9_][A-Za-z0-9_-]*$","description":"Optional project slug to allocate a structured run under <output_root>/projects/<project>/runs/<run-id>/{artifacts,previews,receipts,scratch}"},
                        "run_id": {"type":"string","maxLength":80,"pattern":"^[A-Za-z0-9_][A-Za-z0-9_-]*$","description":"Optional explicit run identifier when project is set"}
                    }),
                    vec![],
                    );
                    schema["oneOf"] = json!([{ "required": ["source"] }, { "required": ["source_path"] }]);
                    schema
                },
            },
        ]
    }
}

impl AuthoringBackend for StandaloneSynthMcp {
    fn instructions(&self) -> Option<String> {
        Some(crate::agent_index::mcp_instructions(
            self.input_root.is_some(),
            self.output_root.is_some(),
        ))
    }
    fn tools(&self) -> Vec<AuthoringTool> {
        let mut all = Self::synth_tools();
        #[cfg(not(target_arch = "wasm32"))]
        all.extend(crate::story::story_mcp_tools());
        all.extend(qualia_engine_authoring_tools());
        all
    }

    fn call(&mut self, name: &str, args: Value) -> Result<Value, ToolError> {
        let result = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.call_inner(name, args)
        })) {
            Ok(res) => res,
            Err(_) => Err(ToolError::new(
                "internal_panic",
                format!("Tool `{name}` caught an internal panic; MCP daemon remains online"),
            )),
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let detail = result.as_ref().err().map(|e| e.message.as_str());
            crate::operator::record_event(name, result.is_ok(), detail);
        }
        result
    }
}

impl StandaloneSynthMcp {
    fn call_inner(&mut self, name: &str, args: Value) -> Result<Value, ToolError> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(story_res) = crate::story::dispatch_story_mcp(name, &args) {
            return story_res;
        }
        match name {
            "synth_find" | "synth.find" => {
                let q = args
                    .get("q")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| ToolError::new("invalid_arguments", "q is required (e.g. xpbd, nla, n3, gis)"))?;
                let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(20) as usize;
                Ok(crate::agent_index::search(q, limit))
            }
            "synth_capabilities" | "synth.capabilities" => {
                crate::vibe_runtime::inspect().map_err(|e| ToolError::new("capabilities_failed", e))
            }
            "synth_ontology_categories" | "synth.ontology.categories" => {
                Ok(crate::agent_index::categories_for_agents())
            }
            "synth_ontology_morphisms" | "synth.ontology.morphisms" => catalog::morphisms(args),
            "synth_operations" | "synth.operations" => catalog::operations(args),
            "synth_operation_contracts" => catalog::contracts(args),
            #[cfg(not(target_arch = "wasm32"))]
            "synth_compile_q42" | "synth.compile.q42" => q42::compile(self, args),
            #[cfg(not(target_arch = "wasm32"))]
            "query_sparql" | "synth_query_sparql" | "synth.query.sparql" => {
                q42::execute_sparql_tool(Some(self), args)
            }
            #[cfg(not(target_arch = "wasm32"))]
            "synth_operator_status" | "synth.operator.status" => {
                let fetch = args.get("fetch").and_then(Value::as_bool).unwrap_or(false);
                Ok(crate::operator::snapshot_with_fetch(fetch))
            }
            #[cfg(not(target_arch = "wasm32"))]
            "synth_production_rules" | "synth.production.rules" => {
                let req: crate::operator::RuleRequest = serde_json::from_value(args)
                    .map_err(|e| ToolError::new("invalid_arguments", format!("Invalid synth_production_rules arguments: {e}")))?;
                Ok(json!({
                    "rules": crate::operator::rules_json(),
                    "decision": crate::operator::evaluate_rules(&req).to_json(),
                }))
            }
            #[cfg(not(target_arch = "wasm32"))]
            "synth_bookmarks" | "synth.bookmarks" => {
                let req: crate::operator::bookmarks::BookmarkArg = serde_json::from_value(args)
                    .map_err(|e| ToolError::new("invalid_arguments", format!("Invalid synth_bookmarks arguments: {e}")))?;
                crate::operator::bookmarks::dispatch(req)
                    .map_err(|e| ToolError::new("bookmark_failed", e))
            }
            #[cfg(not(target_arch = "wasm32"))]
            "synth_bioportal" | "synth.bioportal" => {
                bioportal::dispatch_mcp(self, args)
            }
            #[cfg(not(target_arch = "wasm32"))]
            "synth_colab" | "synth.colab" => {
                colab::dispatch_mcp(self, args)
            }
            #[cfg(not(target_arch = "wasm32"))]
            "synth_jobs" | "synth.jobs" => {
                let req: crate::operator::jobs::JobArg = serde_json::from_value(args)
                    .map_err(|e| ToolError::new("invalid_arguments", format!("Invalid synth_jobs arguments: {e}")))?;
                crate::operator::jobs::dispatch(req)
                    .map_err(|e| ToolError::new("job_failed", e))
            }
            #[cfg(not(target_arch = "wasm32"))]
            "synth_workspace" | "synth.workspace" => {
                let req: crate::operator::workspace::WorkspaceArg = serde_json::from_value(args)
                    .map_err(|e| ToolError::new("invalid_arguments", format!("Invalid synth_workspace arguments: {e}")))?;
                let is_set_root = req.action.as_deref() == Some("set_root");
                let res = crate::operator::workspace::dispatch(req)
                    .map_err(|e| ToolError::new("workspace_failed", e))?;
                if is_set_root {
                    if let Some(out_dir) = crate::operator::workspace::effective_output_root() {
                        if let Ok(admitted) = NativeOutputRoot::admit(&out_dir) {
                            self.output_root = Some(admitted);
                        }
                    }
                    if let Some(in_dir) = crate::operator::workspace::effective_input_root() {
                        if let Ok(admitted) = production::InputRoot::admit(&in_dir) {
                            self.input_root = Some(admitted);
                        }
                    }
                }
                Ok(res)
            }
            #[cfg(not(target_arch = "wasm32"))]
            "synth_update" | "synth.update" => {
                let req: crate::operator::update::UpdateArg = serde_json::from_value(args)
                    .map_err(|e| ToolError::new("invalid_arguments", format!("Invalid synth_update arguments: {e}")))?;
                crate::operator::update::dispatch(req)
                    .map_err(|e| ToolError::new("update_failed", e))
            }
            "synth_annotations" | "synth.annotations" => {
                crate::project::dispatch_annotations_mcp(args)
                    .map_err(|e| ToolError::new("annotations_failed", e))
            }
            "synth_sessions" | "synth.sessions" => {
                let backend = args.get("gpu_backend").and_then(Value::as_str);
                Ok(json!({
                    "sessions": crate::session_admission::session_admission_status(),
                    "gpu_runtime_profile": crate::session_admission::detect_runtime_and_gpu_profile(backend),
                    "build_identity": crate::session_admission::build_identity_and_drift_report(),
                }))
            }
            "synth_gpu" | "synth.gpu" => {
                let action = args.get("action").and_then(Value::as_str).unwrap_or("status");
                let has_updates = args.get("preference").is_some()
                    || args.get("backend").is_some()
                    || args.get("reject_igpu").is_some()
                    || args.get("adapter_name_filter").is_some();
                if action == "set" || has_updates {
                    let mut cfg = crate::session_admission::load_gpu_selection_config();
                    if let Some(p) = args.get("preference").and_then(Value::as_str) {
                        cfg.preference = p.to_string();
                        if cfg.preference == "discrete-only" {
                            cfg.reject_igpu = true;
                        } else if cfg.preference == "integrated" {
                            cfg.reject_igpu = false;
                        }
                    }
                    if let Some(b) = args.get("backend").and_then(Value::as_str) {
                        cfg.backend = b.to_string();
                    }
                    if let Some(r) = args.get("reject_igpu").and_then(Value::as_bool) {
                        cfg.reject_igpu = r;
                    }
                    if let Some(f) = args.get("adapter_name_filter") {
                        cfg.adapter_name_filter = f
                            .as_str()
                            .map(str::trim)
                            .filter(|s| !s.is_empty() && *s != "none")
                            .map(str::to_string);
                    }
                    crate::session_admission::save_and_apply_gpu_selection_config(cfg)
                        .map_err(|e| ToolError::new("gpu_selection_failed", e))
                } else {
                    Ok(crate::session_admission::detect_runtime_and_gpu_profile(None))
                }
            }
            "synth_changelog_license" | "synth.changelog.license" => {
                crate::changelog_licensing::dispatch_changelog_license_mcp(args)
                    .map_err(|e| ToolError::new("changelog_license_failed", e))
            }
            "synth_validate_model" | "synth.validate.model" => {
                crate::model_validation::validate_computational_model_form(args)
                    .map_err(|e| ToolError::new("validate_model_failed", e))
            }
            "synth_verify_outputs" | "synth.verify.outputs" => {
                crate::model_validation::verify_multi_format_outputs(args)
                    .map_err(|e| ToolError::new("verify_outputs_failed", e))
            }
            "synth_convert_3d" | "synth.convert.3d" => {
                crate::model_validation::convert_3d_scene_or_asset_cli_or_mcp(args)
                    .map_err(|e| ToolError::new("convert_3d_failed", e))
            }
            "synth_profiles" | "synth.profiles" => {
                let profiles: Vec<Value> = ProducerRegistry::with_builtins()
                    .profiles()
                    .map(|(id, version)| json!({"id": id, "version": version}))
                    .collect();
                Ok(json!({"profiles": profiles}))
            }
            "synth_environment_bootstrap" | "synth.environment.bootstrap" => {
                crate::tray_env::environment_report_json()
                    .map_err(|e| ToolError::new("environment_bootstrap_failed", e))
            }
            "synth_produce_present" | "synth.produce.present" => {
                production::produce(self, args)
            }
            _ => dispatch_qualia_engine_tool(name, &args).unwrap_or_else(|| {
                Err(ToolError::new("unknown_tool", "Tool is not in the advertised catalog; use underscore tool names"))
            }),
        }
    }
}

/// Bounded standalone transport for the combined tool and full operation catalog.
/// Authoring admits result objects at one eighth of the wire budget before making
/// text+structured copies. The 1,186-morphism operation catalog (with full explicit
/// `ParamSpec` and QUDT v3.5.3 bounds) fits comfortably inside a 48 MiB wire budget
/// (6 MiB single-result ceiling at 1/8 framing) while keeping smaller test budgets
/// (such as 2 MiB) cleanly enforced.
pub fn comprehensive_protocol_limits() -> ProtocolLimits {
    ProtocolLimits {
        max_message_bytes: 48 * 1024 * 1024,
        max_tools: 128,
        max_id_bytes: 256,
    }
}

/// Run the standalone stdio MCP server (`synth mcp`) exposing all Synth + QualiaDB MCP tools.
pub fn run_standalone_stdio() -> Result<(), String> {
    qualia_mcp::authoring::run_stdio(
        StandaloneSynthMcp::from_process_env()?,
        comprehensive_protocol_limits(),
    )
    .map_err(|e| format!("Synth MCP transport ended: {e}"))
}

/// Return the JSON catalogue of all tools exposed by `synth mcp`.
pub fn catalogue_json() -> Value {
    let tools = StandaloneSynthMcp::default().tools();
    let asset_operations = crate::production::assets::catalogue();
    json!({
        "schema": "synth.comprehensive-mcp/v1",
        "total_tools": tools.len(),
        "synth_tools": StandaloneSynthMcp::synth_tools().len(),
        "qualia_engine_tools": qualia_engine_authoring_tools().len(),
        "admitted_morphisms": crate::production::assets::OPERATIONS.len(),
        "identifier_safe_for_fastmcp": tools.iter().all(|t| !t.name.contains('.')),
        "tools": tools,
        "asset_operations": asset_operations,
    })
}

#[cfg(test)]
#[path = "mcp_full/tests.rs"]
mod interface_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    const SOURCE: &str =
        r#"let mut asset = { files: [{ key: "note.txt", kind: "txt", text: "native-root" }] };"#;

    fn unique_dir() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "synth-mcp-out-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    const PACKING_MORPHISMS: &[&str] = &[
        "hypermedia.radiance.pack_sprite_sheet",
        "hypermedia.radiance.pack_nine_slice",
        "hypermedia.surface.pack_pbr_set",
    ];

    fn packing_ids_present(operations: &[Value]) -> bool {
        PACKING_MORPHISMS.iter().all(|id| {
            operations.iter().any(|op| op["id"].as_str() == Some(*id))
        })
    }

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
        let ok = mcp
            .call("synth_produce_present", json!({"source": SOURCE}))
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

    #[test]
    fn synth_2026_11_requirements_sessions_changelog_validation_verification_and_convert3d_pass() {
        let dir = unique_dir();
        let mut mcp = StandaloneSynthMcp::default()
            .with_output_root(NativeOutputRoot::admit(&dir).unwrap());

        // REQ-1, REQ-4, REQ-5: synth_sessions returns build_identity, gpu_runtime_profile, and session slots
        let sess = mcp.call("synth_sessions", json!({"gpu_backend": "vulkan"})).unwrap();
        assert_eq!(sess["build_identity"]["license"], "CC-BY-NC-ND-4.0");
        assert_eq!(sess["gpu_runtime_profile"]["selected_gpu_backend"], "vulkan");
        assert_eq!(sess["sessions"]["schema"], "synth.resource-admission-slots/v1");

        // REQ-6: synth_changelog_license sets & validates a Dual-Regime License Contract (SHACL roi_multiplier cap)
        let lic = mcp
            .call(
                "synth_changelog_license",
                json!({
                    "action": "set_license",
                    "project_dir": dir.to_string_lossy(),
                    "asset_id": "urn:qualia:test:work",
                    "regime": "commons_paydown",
                    "target_pool_t_cents": 100000,
                    "roi_multiplier": 2.5,
                    "settled_s_cents": 40000
                }),
            )
            .unwrap();
        assert_eq!(lic["status"], "ok");
        assert_eq!(lic["remaining_recovery_cents"], 60000);
        assert_eq!(lic["is_commons_discharged"], false);

        // REQ-8: synth_validate_model checks required fields, ClaimBasis, and ReferenceBindings
        let form = mcp
            .call(
                "synth_validate_model",
                json!({
                    "subject_class": "MechanicalVehicle",
                    "fields": [
                        {"name": "length_m", "value": 4.95, "qudt_unit": "qudt:Meter", "claim_basis": "Measured", "references": [{"source_id": "spec-01", "kind": "standard"}]},
                        {"name": "width_m", "value": 1.85, "qudt_unit": "qudt:Meter", "claim_basis": "Measured", "references": [{"source_id": "spec-01", "kind": "standard"}]},
                        {"name": "height_m", "value": 1.92, "qudt_unit": "qudt:Meter", "claim_basis": "Measured", "references": [{"source_id": "spec-01", "kind": "standard"}]},
                        {"name": "dry_mass_kg", "value": 2150.0, "qudt_unit": "qudt:Kilogram", "claim_basis": "Measured", "references": [{"source_id": "spec-01", "kind": "standard"}]},
                        {"name": "youngs_modulus_mpa", "value": 210000.0, "claim_basis": "Derived"},
                        {"name": "yield_stress_mpa", "value": 350.0, "claim_basis": "Derived"},
                        {"name": "kinematic_solver_regime", "value": "ArticulatedRigidBodyDca", "claim_basis": "ModelAssumption"},
                        {"name": "multiscale_strata_l0_l6", "value": ["L0","L1","L2","L5","L6"], "claim_basis": "Described", "references": [{"source_id": "q42-01", "kind": "q42_assertion"}]}
                    ]
                }),
            )
            .unwrap();
        assert_eq!(form["status"], "pass");
        assert_eq!(form["populated_required"], 8);

        // Phase 1 & REQ-9: synth_convert_3d converts an OBJ with CC-BY-NC-ND-4.0 license and synth_verify_outputs passes
        let obj_path = dir.join("source_tri.obj");
        std::fs::write(&obj_path, b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        let conv_out = dir.join("converted_out");
        let conv = mcp
            .call(
                "synth_convert_3d",
                json!({
                    "source_path": obj_path.to_string_lossy(),
                    "out_dir": conv_out.to_string_lossy(),
                    "spdx_license": "CC-BY-NC-ND-4.0",
                    "creator": "Timothy Charles Holborn",
                    "attribution_notice": "Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0",
                    "asset_uri": "urn:qualia:test:converted_tri"
                }),
            )
            .unwrap();
        assert_eq!(conv["status"], "ok");
        assert_eq!(conv["changelog_head_rev"], 1);

        let ver = mcp
            .call(
                "synth_verify_outputs",
                json!({ "export_dir": conv_out.to_string_lossy() }),
            )
            .unwrap();
        assert_eq!(ver["overall_technical_status"], "pass");
        assert!(ver["checked_count"].as_u64().unwrap() >= 1);

        // Anatomical Modeling Constraints, ShEx Stratified Recursion, and 4-Regime Pathological Validation Gate
        let anat_ok = mcp
            .call(
                "synth_validate_model",
                json!({
                    "subject_class": "HumanAnatomy",
                    "fields": [
                        {"name": "height_or_length_m", "value": 1.75, "qudt_unit": "qudt:Meter", "claim_basis": "Measured", "references": [{"source_id": "fma:20394", "kind": "q42_assertion"}]},
                        {"name": "body_mass_kg", "value": 72.0, "qudt_unit": "qudt:Kilogram", "claim_basis": "Measured", "references": [{"source_id": "fma:20394", "kind": "q42_assertion"}]},
                        {"name": "cortical_bmd_g_cm3", "value": 1.85, "claim_basis": "Measured", "references": [{"source_id": "fma:5018", "kind": "q42_assertion"}]},
                        {"name": "kinematic_solver_regime", "value": "ArticulatedXpbdGeodesicRetinaculum", "claim_basis": "Described", "references": [{"source_id": "fma:71324", "kind": "q42_assertion"}]},
                        {"name": "joint_swing_twist_limits", "value": "6dof_screw_cones", "claim_basis": "Measured", "references": [{"source_id": "fma:35175", "kind": "q42_assertion"}]},
                        {"name": "musculotendon_actuation_pathways", "value": "barycentric_uv_enthesis_geodesic", "claim_basis": "Described", "references": [{"source_id": "fma:30316", "kind": "q42_assertion"}]},
                        {"name": "multiscale_strata_l0_l6", "value": ["L0","L1","L2","L3","L4","L5","L6"], "claim_basis": "Described", "references": [{"source_id": "fma:20394", "kind": "q42_assertion"}]}
                    ],
                    "topological_layers": [
                        {
                            "entity_id": "fma:Heart",
                            "ontology_ref": "http://purl.obolibrary.org/obo/UBERON_0000948",
                            "layer_kind": "internal_organ",
                            "d_min": 0.0,
                            "d_max": 0.15,
                            "parent_cavity_id": "did:qualia:anatomy:thoracic_cavity",
                            "suspended_by_id": "did:qualia:anatomy:fibrous_pericardium",
                            "max_cavity_sdf_phi_m": -0.004,
                            "cavity_clearance_eps_m": 0.001,
                            "volume_det_f": 1.00
                        },
                        {
                            "entity_id": "fma:Femur_periosteum",
                            "layer_kind": "periosteum_capsule",
                            "d_min": 0.00,
                            "d_max": 0.06,
                            "diaphyseal_growth_s_range": [0.0, 1.0]
                        },
                        {
                            "entity_id": "fma:Patellar_ligament",
                            "layer_kind": "ligament_deep_tendon",
                            "d_min": 0.06,
                            "d_max": 0.18,
                            "enthesis_bindings": ["did:qualia:anatomy:patella", "did:qualia:anatomy:tibia"],
                            "crosses_polyaxial_joint": true,
                            "retinaculum_or_compartment_id": "did:qualia:anatomy:extensor_retinaculum",
                            "max_enthesis_uv_drift_m": 0.00002
                        },
                        {
                            "entity_id": "fma:Rectus_femoris",
                            "layer_kind": "musculature",
                            "d_min": 0.18,
                            "d_max": 0.72,
                            "enthesis_bindings": ["did:qualia:anatomy:ilium_aiis", "did:qualia:anatomy:patella"],
                            "crosses_polyaxial_joint": true,
                            "retinaculum_or_compartment_id": "did:qualia:anatomy:fascia_lata_compartment",
                            "max_enthesis_uv_drift_m": 0.00001,
                            "volume_det_f": 1.01
                        },
                        {
                            "entity_id": "uberon:Subcutaneous_adipose_depot",
                            "layer_kind": "subcutis_fascia",
                            "d_min": 0.75,
                            "d_max": 0.90,
                            "pathology_regime": "adipose_hypertrophy_hyperplasia",
                            "pathology_ontology_ref": "http://purl.obolibrary.org/obo/CL_0000136",
                            "adipose_mean_cell_volume_pl": 620.0,
                            "adipose_cell_density_per_mm3": 1400.0,
                            "retinacula_cutis_septa_tethers": 48,
                            "visceral_ectopic_spillover_routed": true
                        },
                        {
                            "entity_id": "doid:Subcutaneous_lipoma_cyst",
                            "layer_kind": "subcutis_fascia",
                            "d_min": 0.78,
                            "d_max": 0.89,
                            "pathology_regime": "encapsulated_cyst_benign",
                            "pathology_ontology_ref": "http://purl.obolibrary.org/obo/DOID_3315",
                            "is_encapsulated": true,
                            "boundary_behavior": "displace_only",
                            "volume_det_f": 1.00
                        },
                        {
                            "entity_id": "doid:Invasive_ductal_carcinoma_margin",
                            "layer_kind": "musculature",
                            "d_min": 0.50,
                            "d_max": 0.96,
                            "pathology_regime": "malignant_invasive_neoplasm",
                            "pathology_ontology_ref": "http://purl.obolibrary.org/obo/DOID_3008",
                            "is_encapsulated": false,
                            "boundary_behavior": "invasive_spiculated",
                            "authorized_exception": "qualia:TissueInvasion",
                            "proliferation_kinetics": "gompertzian",
                            "tumor_to_host_stiffness_ratio": 4.5
                        },
                        {
                            "entity_id": "hp:Urticaria_reaction_diffusion_dermal_shell",
                            "layer_kind": "dermis_epidermis",
                            "d_min": 0.92,
                            "d_max": 1.00,
                            "pathology_regime": "cutaneous_pathogen_rash",
                            "pathology_ontology_ref": "http://purl.obolibrary.org/obo/HP_0001025",
                            "boundary_behavior": "manifold_reaction_diffusion",
                            "pathogen_causal_pathway": "systemic_visceral_ige_histamine_pulse",
                            "reaction_diffusion_pde_active": true,
                            "independent_rash_mesh_count": 0
                        }
                    ],
                    "shex_nodes": [
                        {
                            "node_id": "bone_t5",
                            "shape": "BoneOrgan",
                            "did": "did:qualia:anatomy:vertebra_t5",
                            "ontology_ref": "http://purl.obolibrary.org/obo/UBERON_0002347",
                            "stream_state": "LoadedHmcPayload",
                            "sdf_buffer_offset": 4096,
                            "ten_d_vector_ref": "qualia://anatomy/thorax/t5.10d",
                            "cyclic_links": ["joint_costovertebral_5"]
                        },
                        {
                            "node_id": "joint_costovertebral_5",
                            "shape": "SynovialJoint",
                            "did": "did:qualia:anatomy:costovertebral_joint_5",
                            "ontology_ref": "http://purl.obolibrary.org/obo/UBERON_0002221",
                            "stream_state": "WireframeStub",
                            "bounding_sphere_radius": 0.018,
                            "chunk_endpoint": "qualia://anatomy/thorax/costovertebral_5.hmc",
                            "cyclic_links": ["bone_t5", "bone_rib5"]
                        },
                        {
                            "node_id": "bone_rib5",
                            "shape": "BoneOrgan",
                            "did": "did:qualia:anatomy:rib_5",
                            "ontology_ref": "http://purl.obolibrary.org/obo/UBERON_0002228",
                            "stream_state": "LoadedHmcPayload",
                            "sdf_buffer_offset": 16384,
                            "ten_d_vector_ref": "qualia://anatomy/thorax/rib5.10d",
                            "cyclic_links": ["joint_costovertebral_5"]
                        }
                    ]
                }),
            )
            .unwrap();
        assert_eq!(
            anat_ok["status"], "pass",
            "expected pass for valid 5-layer anatomy + DOID-authorized invasion + ShEx cyclic loop, got violations: {:?}",
            anat_ok["qudt_and_citation_violations"]
        );
        assert_eq!(
            anat_ok["topological_and_radial_invariants"]["pathology_regime_checks"],
            4
        );
        assert!(
            anat_ok["topological_and_radial_invariants"]["authorized_pathology_exceptions"]
                .as_array()
                .unwrap()
                .len()
                >= 1
        );
        assert_eq!(
            anat_ok["shex_shapemap_and_cyclic_topology"]["stratified_cyclic_links_verified"],
            4
        );

        let _ = std::fs::remove_dir_all(dir);
    }
}
