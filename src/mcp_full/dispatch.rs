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
        if let Some(pipeline_res) = crate::pipeline_bridges::dispatch_pipeline_mcp(name, args.clone()) {
            return pipeline_res;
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
