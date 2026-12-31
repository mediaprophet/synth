// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::production::ProducerRegistry;

impl StandaloneSynthMcp {
    pub(super) fn call_inner(&mut self, name: &str, args: Value) -> Result<Value, ToolError> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(story_res) = crate::story::dispatch_story_mcp(name, &args) {
            return story_res;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if crate::pipeline_bridges::is_pipeline_mcp_tool(name) {
            if let Some(pipeline_res) = crate::pipeline_bridges::dispatch_pipeline_mcp(name, args) {
                return pipeline_res;
            }
            unreachable!("is_pipeline_mcp_tool matched an unhandled tool name: {name}");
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
            #[cfg(not(target_arch = "wasm32"))]
            "synth_audit_capabilities" | "synth.audit.capabilities" => {
                let caps: Vec<Value> = synth_audit::AUDIT_CAPABILITIES
                    .iter()
                    .map(|(id, desc)| json!({ "id": id, "description": desc }))
                    .collect();
                Ok(json!({ "count": caps.len(), "capabilities": caps }))
            }
            #[cfg(not(target_arch = "wasm32"))]
            "synth_audit_vibe" | "synth.audit.vibe" => {
                let mut allowed_roots = Vec::new();
                if let Some(ref r) = self.input_root {
                    allowed_roots.push(r.canonical_path().to_path_buf());
                }
                if let Some(ref r) = self.output_root {
                    allowed_roots.push(r.canonical_path().to_path_buf());
                }
                if allowed_roots.is_empty() {
                    return Err(ToolError::new(
                        "native_input_unconfigured",
                        "Set SYNTH_INPUT_ROOT or SYNTH_OUTPUT_ROOT before running synth_audit_vibe",
                    ));
                }
                let default_base = self
                    .input_root
                    .as_ref()
                    .map(|r| r.canonical_path().to_path_buf())
                    .or_else(|| self.output_root.as_ref().map(|r| r.canonical_path().to_path_buf()))
                    .ok_or_else(|| ToolError::new("native_input_unconfigured", "no admitted root"))?;
                let base_dir = if let Some(raw_base) = args.get("base_dir").and_then(Value::as_str) {
                    self.resolve_audit_read_path(raw_base)?
                } else {
                    default_base
                };
                let name = args.get("name").and_then(Value::as_str).unwrap_or("mcp-audit");
                let cfg = synth_audit::vibe_host::AuditHostConfig {
                    allowed_roots,
                    allow_spawn: false,
                    spawn_allowlist: Vec::new(),
                    ..Default::default()
                };
                let receipt = if let Some(src) = args.get("source").and_then(Value::as_str) {
                    synth_audit::vibe_runner::run_vibe_audit_with_config(src, name, &base_dir, cfg)
                } else if let Some(p) = args.get("source_path").and_then(Value::as_str) {
                    let confined = self.resolve_audit_read_path(p)?;
                    let src = std::fs::read_to_string(&confined)
                        .map_err(|e| ToolError::new("audit_vibe_failed", format!("read source_path: {e}")))?;
                    let script_base = confined.parent().unwrap_or(&base_dir);
                    synth_audit::vibe_runner::run_vibe_audit_with_config(&src, name, script_base, cfg)
                } else {
                    return Err(ToolError::new("invalid_arguments", "provide source or source_path"));
                }
                .map_err(|e| ToolError::new("audit_vibe_failed", e.to_string()))?;
                serde_json::to_value(receipt).map_err(|e| ToolError::new("serialize_failed", e.to_string()))
            }
            #[cfg(not(target_arch = "wasm32"))]
            "synth_audit_preflight" | "synth.audit.preflight" => {
                let target = args
                    .get("target")
                    .and_then(Value::as_str)
                    .ok_or_else(|| ToolError::new("invalid_arguments", "target is required"))?;
                let confined = self.resolve_audit_read_path(target)?;
                let (_valid, val) = synth_audit::inspect_path(&confined)
                    .map_err(|e| ToolError::new("preflight_failed", e.to_string()))?;
                Ok(val)
            }
            #[cfg(not(target_arch = "wasm32"))]
            "synth_audit_conform" | "synth.audit.conform" => {
                let target = args
                    .get("target")
                    .and_then(Value::as_str)
                    .ok_or_else(|| ToolError::new("invalid_arguments", "target is required"))?;
                let confined = self.resolve_audit_read_path(target)?;
                let shapes = args.get("shapes").and_then(Value::as_str).unwrap_or("all");
                let pack = synth_audit::ConformancePack::from_name(shapes)
                    .map_err(|e| ToolError::new("invalid_arguments", e.to_string()))?;
                let rep = synth_audit::run_conformance(&confined, pack)
                    .map_err(|e| ToolError::new("conform_failed", e.to_string()))?;
                serde_json::to_value(rep).map_err(|e| ToolError::new("serialize_failed", e.to_string()))
            }
            #[cfg(not(target_arch = "wasm32"))]
            "synth_audit_run_suite" | "synth.audit.run_suite" => {
                let root = args
                    .get("root")
                    .and_then(Value::as_str)
                    .ok_or_else(|| ToolError::new("invalid_arguments", "root is required"))?;
                let confined = self.resolve_audit_read_path(root)?;
                let files = synth_audit::discover_vibe_scripts(&confined)
                    .map_err(|e| ToolError::new("suite_discover_failed", e.to_string()))?;
                let cfg = synth_audit::SuiteRunnerConfig {
                    files,
                    workers: args.get("workers").and_then(Value::as_u64).unwrap_or(4) as usize,
                    shard_index: args.get("shard_index").and_then(Value::as_u64).unwrap_or(0) as usize,
                    shard_total: args.get("shard_total").and_then(Value::as_u64).unwrap_or(1) as usize,
                    retries: args.get("retries").and_then(Value::as_u64).unwrap_or(0) as usize,
                    fail_fast: args.get("fail_fast").and_then(Value::as_bool).unwrap_or(false),
                    base_dir: None,
                    allow_roots: Vec::new(),
                };
                let rep = synth_audit::run_vibe_suite(&cfg)
                    .map_err(|e| ToolError::new("suite_run_failed", e.to_string()))?;
                serde_json::to_value(rep).map_err(|e| ToolError::new("serialize_failed", e.to_string()))
            }
            #[cfg(not(target_arch = "wasm32"))]
            "synth_audit_drivers" | "synth.audit.drivers" => {
                let drivers = synth_audit::list_driver_catalog();
                Ok(json!({ "count": drivers.len(), "drivers": drivers }))
            }
            #[cfg(not(target_arch = "wasm32"))]
            "synth_audit_image_pack" | "synth.audit.image_pack" => {
                let target = args
                    .get("target")
                    .and_then(Value::as_str)
                    .ok_or_else(|| ToolError::new("invalid_arguments", "target is required"))?;
                let out = args
                    .get("out")
                    .and_then(Value::as_str)
                    .ok_or_else(|| ToolError::new("invalid_arguments", "out is required"))?;
                let cli = synth_audit::cli::Cli {
                    cmd: synth_audit::cli::Cmd::ImagePack {
                        target: self.resolve_audit_read_path(target)?,
                        out: self.resolve_audit_write_path(out)?,
                        res: args.get("res").and_then(Value::as_u64).unwrap_or(512) as u32,
                        aovs: args
                            .get("aovs")
                            .and_then(Value::as_str)
                            .unwrap_or("beauty,albedo,normal")
                            .to_string(),
                        slices: args.get("slices").and_then(Value::as_bool).unwrap_or(false),
                        workers: args.get("workers").and_then(Value::as_u64).unwrap_or(4) as usize,
                        standpoint: args
                            .get("standpoint")
                            .and_then(Value::as_str)
                            .unwrap_or("HumanPhotopicD65")
                            .to_string(),
                        epistemic_class: args
                            .get("epistemic_class")
                            .and_then(Value::as_str)
                            .unwrap_or("VIS_ONLY")
                            .to_string(),
                        json: true,
                    },
                };
                synth_audit::cli::execute_cli(cli)
                    .map(|(v, _)| v)
                    .map_err(|e| ToolError::new("image_pack_failed", e.to_string()))
            }
            #[cfg(not(target_arch = "wasm32"))]
            "synth_audit_probe_portal" | "synth.audit.probe_portal" => {
                let portal_js = args
                    .get("portal_js")
                    .and_then(Value::as_str)
                    .ok_or_else(|| ToolError::new("invalid_arguments", "portal_js is required"))?;
                let wasm = match args.get("wasm").and_then(Value::as_str) {
                    Some(w) => Some(self.resolve_audit_read_path(w)?),
                    None => None,
                };
                let mut loaders = Vec::new();
                if let Some(arr) = args.get("loaders").and_then(Value::as_array) {
                    for p in arr.iter().filter_map(Value::as_str) {
                        loaders.push(self.resolve_audit_read_path(p)?);
                    }
                }
                let out = match args.get("out").and_then(Value::as_str) {
                    Some(p) => Some(self.resolve_audit_write_path(p)?),
                    None => None,
                };
                let cli = synth_audit::cli::Cli {
                    cmd: synth_audit::cli::Cmd::ProbePortal {
                        portal_js: self.resolve_audit_read_path(portal_js)?,
                        wasm,
                        loaders,
                        out,
                        json: true,
                    },
                };
                synth_audit::cli::execute_cli(cli)
                    .map(|(v, _)| v)
                    .map_err(|e| ToolError::new("probe_portal_failed", e.to_string()))
            }
            #[cfg(not(target_arch = "wasm32"))]
            "synth_audit_browser_check" | "synth.audit.browser.check" => {
                let raw_url = args
                    .get("url")
                    .and_then(Value::as_str)
                    .ok_or_else(|| ToolError::new("invalid_arguments", "url is required"))?;
                let url = validate_audit_http_url(raw_url)?;
                let backend = args
                    .get("backend")
                    .and_then(Value::as_str)
                    .unwrap_or("webgl2")
                    .to_string();
                if !matches!(backend.as_str(), "webgpu" | "webgl2" | "nogpu") {
                    return Err(ToolError::new(
                        "invalid_arguments",
                        format!("invalid backend '{backend}' (expected webgpu|webgl2|nogpu)"),
                    ));
                }
                let screenshot = match args.get("screenshot").and_then(Value::as_str) {
                    Some(p) => Some(self.resolve_audit_write_path(p)?),
                    None => None,
                };
                let cli = synth_audit::cli::Cli {
                    cmd: synth_audit::cli::Cmd::Check {
                        url,
                        backend,
                        headed: false,
                        viewport: None,
                        mobile: args.get("mobile").and_then(Value::as_bool).unwrap_or(false),
                        wait_selector: args.get("wait_selector").and_then(Value::as_str).map(str::to_string),
                        wait_attr: None,
                        wait_ms: 0,
                        screenshot,
                        assert_scene: args.get("assert_scene").and_then(Value::as_bool).unwrap_or(false),
                        strict_hardware: args.get("strict_hardware").and_then(Value::as_bool).unwrap_or(false),
                        zero_egress: args.get("zero_egress").and_then(Value::as_bool).unwrap_or(false),
                        fail_fast: args.get("fail_fast").and_then(Value::as_bool).unwrap_or(false),
                        out: None,
                        rdf: None,
                        yaml: None,
                    },
                };
                synth_audit::cli::execute_cli(cli)
                    .map(|(v, _written)| v)
                    .map_err(|e| ToolError::new("browser_check_failed", e.to_string()))
            }
            #[cfg(not(target_arch = "wasm32"))]
            "synth_audit_codebase" | "synth.audit.codebase" => {
                let action = args.get("action").and_then(Value::as_str).unwrap_or("status");
                let opt_out = match args.get("out").and_then(Value::as_str) {
                    Some(p) => Some(self.resolve_audit_write_path(p)?),
                    None => None,
                };
                let codebase_cmd = match action {
                    "inventory" => {
                        let root = args.get("root").and_then(Value::as_str)
                            .ok_or_else(|| ToolError::new("invalid_arguments", "root is required"))?;
                        synth_audit::cli::CodebaseCmd::Inventory {
                            root: self.resolve_audit_read_path(root)?,
                            out: opt_out,
                        }
                    }
                    "scan" => {
                        let root = args.get("root").and_then(Value::as_str)
                            .ok_or_else(|| ToolError::new("invalid_arguments", "root is required"))?;
                        synth_audit::cli::CodebaseCmd::Scan {
                            root: self.resolve_audit_read_path(root)?,
                            out: opt_out,
                            all: false,
                            dir: None,
                            lang: None,
                            max: None,
                        }
                    }
                    "status" => {
                        let root = args.get("root").and_then(Value::as_str)
                            .ok_or_else(|| ToolError::new("invalid_arguments", "root is required"))?;
                        synth_audit::cli::CodebaseCmd::Status {
                            root: self.resolve_audit_read_path(root)?,
                            out: opt_out,
                        }
                    }
                    "resolve" => {
                        let root = args.get("root").and_then(Value::as_str)
                            .ok_or_else(|| ToolError::new("invalid_arguments", "root is required"))?;
                        synth_audit::cli::CodebaseCmd::Resolve {
                            root: self.resolve_audit_read_path(root)?,
                            out: opt_out,
                        }
                    }
                    "docs" => {
                        let root = args.get("root").and_then(Value::as_str)
                            .ok_or_else(|| ToolError::new("invalid_arguments", "root is required"))?;
                        synth_audit::cli::CodebaseCmd::Docs {
                            root: self.resolve_audit_read_path(root)?,
                            out: opt_out,
                        }
                    }
                    "compare" => {
                        let root = args.get("root").and_then(Value::as_str)
                            .ok_or_else(|| ToolError::new("invalid_arguments", "root is required"))?;
                        let target = args.get("target").and_then(Value::as_str)
                            .ok_or_else(|| ToolError::new("invalid_arguments", "target is required for compare"))?;
                        synth_audit::cli::CodebaseCmd::Compare {
                            reference: self.resolve_audit_read_path(root)?,
                            target: self.resolve_audit_read_path(target)?,
                            out: opt_out,
                        }
                    }
                    "exposure" => {
                        let raw_providers = args.get("providers").and_then(Value::as_array)
                            .ok_or_else(|| ToolError::new("invalid_arguments", "providers array is required for exposure"))?;
                        let mut providers = Vec::new();
                        for p in raw_providers.iter().filter_map(Value::as_str) {
                            providers.push(self.resolve_audit_read_path(p)?);
                        }
                        if providers.is_empty() {
                            return Err(ToolError::new("invalid_arguments", "providers must contain at least one path"));
                        }
                        let mut synth_surfaces = Vec::new();
                        if let Some(arr) = args.get("synth_surfaces").and_then(Value::as_array) {
                            for p in arr.iter().filter_map(Value::as_str) {
                                synth_surfaces.push(self.resolve_audit_read_path(p)?);
                            }
                        }
                        let mut poet_surfaces = Vec::new();
                        if let Some(arr) = args.get("poet_surfaces").and_then(Value::as_array) {
                            for p in arr.iter().filter_map(Value::as_str) {
                                poet_surfaces.push(self.resolve_audit_read_path(p)?);
                            }
                        }
                        let mut study_docs = Vec::new();
                        if let Some(arr) = args.get("study_docs").and_then(Value::as_array) {
                            for p in arr.iter().filter_map(Value::as_str) {
                                study_docs.push(self.resolve_audit_read_path(p)?);
                            }
                        }
                        let out = opt_out
                            .ok_or_else(|| ToolError::new("invalid_arguments", "out is required for exposure"))?;
                        synth_audit::cli::CodebaseCmd::Exposure {
                            providers,
                            synth_surfaces,
                            poet_surfaces,
                            study_docs,
                            out,
                        }
                    }
                    other => {
                        return Err(ToolError::new(
                            "invalid_arguments",
                            format!("unknown codebase action '{other}'"),
                        ));
                    }
                };
                synth_audit::cli::execute_cli(synth_audit::cli::Cli {
                    cmd: synth_audit::cli::Cmd::Codebase { cmd: codebase_cmd },
                })
                .map(|(v, _written)| v)
                .map_err(|e| ToolError::new("codebase_audit_failed", e.to_string()))
            }
            _ => dispatch_qualia_engine_tool(name, &args).unwrap_or_else(|| {
                Err(ToolError::new("unknown_tool", "Tool is not in the advertised catalog; use underscore tool names"))
            }),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn resolve_audit_read_path(&self, raw: &str) -> Result<std::path::PathBuf, ToolError> {
        let mut roots = Vec::new();
        if let Some(ref r) = self.input_root {
            roots.push(r.canonical_path().to_path_buf());
        }
        if let Some(ref r) = self.output_root {
            roots.push(r.canonical_path().to_path_buf());
        }
        if roots.is_empty() {
            return Err(ToolError::new(
                "native_input_unconfigured",
                "Set SYNTH_INPUT_ROOT or SYNTH_OUTPUT_ROOT to confine audit paths",
            ));
        }
        let default_base = roots[0].clone();
        confine_audit_path(raw, &default_base, &roots, false)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn resolve_audit_write_path(&self, raw: &str) -> Result<std::path::PathBuf, ToolError> {
        let out_root = self.output_root.as_ref().ok_or_else(|| {
            ToolError::new(
                "native_output_unconfigured",
                "Set SYNTH_OUTPUT_ROOT to confine audit output paths",
            )
        })?;
        let base = out_root.canonical_path().to_path_buf();
        confine_audit_path(raw, &base, &[base.clone()], true)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn validate_audit_http_url(raw: &str) -> Result<String, ToolError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return Err(ToolError::new("invalid_arguments", "url must be 1..=2048 bytes"));
    }
    if trimmed.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
        return Err(ToolError::new("invalid_arguments", "url contains control characters"));
    }
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return Err(ToolError::new(
            "invalid_arguments",
            "only http:// and https:// URLs are permitted for synth_audit_browser_check",
        ));
    }
    Ok(trimmed.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn is_audit_reparse_point(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        let _ = meta;
        false
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn confine_audit_path(
    raw: &str,
    default_base: &std::path::Path,
    allowed_roots: &[std::path::PathBuf],
    allow_missing_leaf: bool,
) -> Result<std::path::PathBuf, ToolError> {
    let refused = |msg: String| ToolError::new("native_path_refused", msg);
    if raw.is_empty() || raw.len() > 4096 || raw.bytes().any(|b| b == 0 || b == b'\r' || b == b'\n') {
        return Err(refused("audit path is empty, too long, or contains control characters".into()));
    }
    let req = std::path::Path::new(raw);
    if req.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return Err(refused("audit path must not contain parent traversal ('..')".into()));
    }
    let joined = if req.is_absolute() {
        req.to_path_buf()
    } else {
        default_base.join(req)
    };
    let mut suffix: Vec<std::ffi::OsString> = Vec::new();
    let mut probe = joined.as_path();
    let canonical = loop {
        match std::fs::symlink_metadata(probe) {
            Ok(meta) => {
                if meta.file_type().is_symlink() || is_audit_reparse_point(&meta) {
                    return Err(refused(format!("symlink or reparse point rejected: '{raw}'")));
                }
                let base = probe
                    .canonicalize()
                    .map_err(|e| refused(format!("cannot canonicalize '{raw}': {e}")))?;
                let mut rebuilt = base;
                for seg in suffix.iter().rev() {
                    rebuilt.push(seg);
                }
                break rebuilt;
            }
            Err(_) if allow_missing_leaf => match (probe.file_name(), probe.parent()) {
                (Some(name), Some(parent)) if !parent.as_os_str().is_empty() => {
                    suffix.push(name.to_os_string());
                    probe = parent;
                }
                _ => return Err(refused(format!("audit output path has no admitted parent: '{raw}'"))),
            },
            Err(_) => {
                return Err(refused(format!("audit path does not exist: '{raw}'")));
            }
        }
    };
    if !allowed_roots.iter().any(|r| canonical.starts_with(r)) {
        return Err(refused(format!("audit path '{raw}' escapes configured roots")));
    }
    // Verify no ancestor between canonical and the matching admitted root is a link/junction.
    let matched_root = allowed_roots
        .iter()
        .find(|r| canonical.starts_with(r))
        .unwrap();
    let mut cur = canonical.as_path();
    while cur != matched_root.as_path() {
        if let Ok(meta) = std::fs::symlink_metadata(cur) {
            if meta.file_type().is_symlink() || is_audit_reparse_point(&meta) {
                return Err(refused(format!("audit path traverses link/junction: '{raw}'")));
            }
        }
        match cur.parent() {
            Some(p) if p != cur => cur = p,
            _ => break,
        }
    }
    Ok(canonical)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod audit_security_tests {
    use super::*;

    #[test]
    fn validate_audit_http_url_rejects_non_http_schemes() {
        assert!(validate_audit_http_url("https://127.0.0.1:8800/index.html").is_ok());
        assert!(validate_audit_http_url("http://localhost:8080/").is_ok());
        assert!(validate_audit_http_url("file:///C:/Windows/win.ini").is_err());
        assert!(validate_audit_http_url("chrome://settings").is_err());
        assert!(validate_audit_http_url("--headless").is_err());
        assert!(validate_audit_http_url("http://localhost:8080/\r\nX-Inject: 1").is_err());
    }

    #[test]
    fn synth_audit_preflight_fails_closed_without_roots_and_blocks_traversal() {
        let mut unconfigured = StandaloneSynthMcp::default();
        let err = unconfigured
            .call_inner("synth_audit_preflight", json!({ "target": "foo.hmc" }))
            .unwrap_err();
        assert_eq!(err.code, "native_input_unconfigured");

        let dir = std::env::temp_dir().join(format!("synth-mcp-audit-sbx-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let configured = StandaloneSynthMcp::default().with_input_root(&dir).unwrap();
        let mut mcp = configured;
        let err2 = mcp
            .call_inner("synth_audit_preflight", json!({ "target": "../outside.hmc" }))
            .unwrap_err();
        assert_eq!(err2.code, "native_path_refused");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
