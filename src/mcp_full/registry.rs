// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::production::ProductionLimits;

impl StandaloneSynthMcp {
    pub fn synth_tools() -> Vec<AuthoringTool> {
        let object = |props: Value, required: Vec<&str>| {
            json!({
                "type": "object",
                "properties": props,
                "required": required,
                "additionalProperties": false
            })
        };
        let mut tools = vec![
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
                description: "Check GitHub Releases, download+verify+apply the latest signed portable (action=upgrade), or verify/apply a local artifact. Signatures use QualiaDB CNSA 2.0 QECP-87 (Ed25519 + ML-DSA-87) over SHA-256 (context synth.release.sha256.v1). upgrade/apply copy to a sibling synth.new.exe and never overwrite a locked synth.exe. sign/keygen stay on the CLI.".into(),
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
                description: "Validate an asset's computational model parameters across woody/herbaceous flora, pteridophytes, monocots, succulents, bryophytes, lichens, macroalgae/kelp, fungi/mycelium, fauna/human anatomy, and made artefacts (required fields by subject_class, ClaimBasis/EpistemicTier classification, 1..N reference bindings, QUDT bounds, 5-layer topological containment / radial tissue depth d in [0,1] / cavity SDF phi <= -eps / visceral tethering / enthesis UV lock & retinacular pulleys, 4-regime pathological mechanics with DOID/HP SHACL exception guard, ShEx ShapeMap streaming LoD & stratified cyclic recursion, and .10d HOLO/MSTR/CBLD/KLOD0..KLOD3 sections) (REQ-7 & REQ-8).".into(),
                input_schema: object(
                    json!({
                        "subject_class": {"type":"string","enum":["VascularPlant","Flora","HerbaceousFlora","Pteridophyte","MonocotFlora","SucculentFlora","Bryophyte","Lichen","MacroalgaeKelp","Fungi","Mycelium","VertebrateFauna","HumanAnatomy","MechanicalVehicle","MadeArtefact"]},
                        "asset_10d_path": {"type":"string","maxLength":4096},
                        "fields": {"type":"array","items":{"type":"object"}},
                        "topological_layers": {"type":"array","items":{"type":"object"},"description":"Optional radial tissue/botanical layer & pathological regime samples (entity_id, layer_kind, d_min, d_max, parent_cavity_id, suspended_by_id, enthesis_bindings, crosses_polyaxial_joint, retinaculum_or_compartment_id, diaphyseal_growth_s_range, max_cavity_sdf_phi_m, cavity_clearance_eps_m, max_enthesis_uv_drift_m, volume_det_f, pathology_regime, pathology_ontology_ref, is_encapsulated, boundary_behavior, authorized_exception, adipose_mean_cell_volume_pl, adipose_cell_density_per_mm3, retinacula_cutis_septa_tethers, tumor_to_host_stiffness_ratio, pathogen_causal_pathway, reaction_diffusion_pde_active, independent_rash_mesh_count)"},
                        "shex_nodes": {"type":"array","items":{"type":"object"},"description":"Optional ShEx ShapeMap nodes (node_id, shape, did, ontology_ref, stream_state=LoadedHmcPayload|WireframeStub, sdf_buffer_offset, ten_d_vector_ref, bounding_sphere_radius, chunk_endpoint, cyclic_links)"},
                        "data_ttl": {"type":"string","maxLength":1048576,"description":"Optional Turtle/N3 data graph to validate against shapes_ttl using QualiaDB's native SHACL + modality extensions engine"},
                        "shapes_ttl": {"type":"string","maxLength":1048576,"description":"Optional SHACL Turtle shapes (supporting sh:deonticObligate/Permit/Forbid, sh:valuesConsentNonCoerced, sh:valuesHarmBelowCeiling, sh:not owl:Thing, etc.)"},
                        "plenum_manifest": {"type":"object","description":"Optional 6-layer Plenum asset manifest (hmc-asset-schema/v2) evaluated by evaluate_plenum_six_layer_readiness"}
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
        ];
        #[cfg(not(target_arch = "wasm32"))]
        tools.extend(crate::pipeline_bridges::pipeline_mcp_tools());
        #[cfg(not(target_arch = "wasm32"))]
        tools.extend([
            AuthoringTool {
                name: "synth_audit_capabilities".into(),
                description: "List all JavaScript-free VibeScript capabilities exposed by synth-audit (browser, server, visual, preflight, codebase, assertions)".into(),
                input_schema: object(json!({}), vec![]),
            },
            AuthoringTool {
                name: "synth_audit_vibe".into(),
                description: "Execute a general-purpose, JavaScript-free VibeScript (.vibe) audit script over pure native CDP, container preflight, visual diff, HTTP, and codebase auditing".into(),
                input_schema: object(
                    json!({
                        "source": {"type": "string", "maxLength": 262144},
                        "source_path": {"type": "string", "maxLength": 4096},
                        "name": {"type": "string", "maxLength": 128},
                        "base_dir": {"type": "string", "maxLength": 4096}
                    }),
                    vec![],
                ),
            },
            AuthoringTool {
                name: "synth_audit_preflight".into(),
                description: "Pure-Rust streaming ecosystem container & hygiene preflight (.10d v2, .hmc QBDL/ZIP, .q42, .ktx2, .m64, .emf, .p64, .qac, .qap, .qar, .vibe, yaml-ld-q42, hygiene)".into(),
                input_schema: object(json!({ "target": {"type": "string", "maxLength": 4096} }), vec!["target"]),
            },
            AuthoringTool {
                name: "synth_audit_conform".into(),
                description: "Run the 4-stage fail-closed ShEx + N3Logic + SHACL conformance pipeline on a container, script, manifest, or directory".into(),
                input_schema: object(
                    json!({
                        "target": {"type": "string", "maxLength": 4096},
                        "shapes": {"type": "string", "enum": ["all", "hmc", "vibe", "spec", "licensing", "quality", "dossier"]}
                    }),
                    vec!["target"],
                ),
            },
            AuthoringTool {
                name: "synth_audit_run_suite".into(),
                description: "Run a directory of VibeScript (.vibe) audit suites in parallel with optional sharding and retries".into(),
                input_schema: object(
                    json!({
                        "root": {"type": "string", "maxLength": 4096},
                        "workers": {"type": "integer", "minimum": 1, "maximum": 32},
                        "shard_index": {"type": "integer", "minimum": 0},
                        "shard_total": {"type": "integer", "minimum": 1},
                        "retries": {"type": "integer", "minimum": 0, "maximum": 5},
                        "fail_fast": {"type": "boolean"}
                    }),
                    vec!["root"],
                ),
            },
            AuthoringTool {
                name: "synth_audit_drivers".into(),
                description: "List available multi-runtime AuditDriver backends (Chromium CDP, WebDriver BiDi, Chora IPC, Etalon GPU, Aether RSX)".into(),
                input_schema: object(json!({}), vec![]),
            },
            AuthoringTool {
                name: "synth_audit_image_pack".into(),
                description: "Generate a multi-threaded Diagnostic Imaging Package (8-view + multi-AOV + parallel PNG triage + labeled light-box contact sheet PNG) from a .10d asset or PNG directory".into(),
                input_schema: object(
                    json!({
                        "target": {"type": "string", "maxLength": 4096},
                        "out": {"type": "string", "maxLength": 4096},
                        "res": {"type": "integer", "minimum": 128, "maximum": 2048},
                        "aovs": {"type": "string", "maxLength": 256},
                        "slices": {"type": "boolean"},
                        "workers": {"type": "integer", "minimum": 1, "maximum": 32},
                        "standpoint": {"type": "string", "maxLength": 128},
                        "epistemic_class": {"type": "string", "maxLength": 64}
                    }),
                    vec!["target", "out"],
                ),
            },
            AuthoringTool {
                name: "synth_audit_probe_portal".into(),
                description: "Verify QualiaPortal PBR/SSAO/HDR JS exports, loader usage, and WASM SHA-256 before batch asset authoring".into(),
                input_schema: object(
                    json!({
                        "portal_js": {"type": "string", "maxLength": 4096},
                        "wasm": {"type": "string", "maxLength": 4096},
                        "loaders": {"type": "array", "items": {"type": "string", "maxLength": 4096}},
                        "out": {"type": "string", "maxLength": 4096}
                    }),
                    vec!["portal_js"],
                ),
            },
            AuthoringTool {
                name: "synth_audit_browser_check".into(),
                description: "Run a pure-CDP, JavaScript-free browser check with optional scene validity, strict hardware GPU, zero-egress firewall, and fail-fast diagnostics".into(),
                input_schema: object(
                    json!({
                        "url": {"type": "string", "maxLength": 2048},
                        "backend": {"type": "string", "enum": ["webgpu", "webgl2", "nogpu"]},
                        "mobile": {"type": "boolean"},
                        "wait_selector": {"type": "string", "maxLength": 512},
                        "screenshot": {"type": "string", "maxLength": 4096},
                        "assert_scene": {"type": "boolean"},
                        "strict_hardware": {"type": "boolean"},
                        "zero_egress": {"type": "boolean"},
                        "fail_fast": {"type": "boolean"}
                    }),
                    vec!["url"],
                ),
            },
            AuthoringTool {
                name: "synth_audit_codebase".into(),
                description: "Run tree-sitter codebase RDF auditing (inventory|scan|status|resolve|compare|docs|exposure)".into(),
                input_schema: object(
                    json!({
                        "action": {"type": "string", "enum": ["inventory", "scan", "status", "resolve", "compare", "docs", "exposure"]},
                        "root": {"type": "string", "maxLength": 4096},
                        "target": {"type": "string", "maxLength": 4096},
                        "out": {"type": "string", "maxLength": 4096},
                        "providers": {"type": "array", "items": {"type": "string", "maxLength": 4096}},
                        "synth_surfaces": {"type": "array", "items": {"type": "string", "maxLength": 4096}},
                        "poet_surfaces": {"type": "array", "items": {"type": "string", "maxLength": 4096}},
                        "study_docs": {"type": "array", "items": {"type": "string", "maxLength": 4096}}
                    }),
                    vec!["action"],
                ),
            },
        ]);
        tools
    }
}
