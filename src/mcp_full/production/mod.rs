// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Scoped native input admission and durable production receipts for MCP.
use super::*;
use crate::production::{ProducerRegistry, ProductionLimits, Resource};
use serde::Deserialize;
use std::{fs, path::PathBuf, sync::atomic::AtomicBool};

mod helpers;
mod input_root;

pub(super) use input_root::InputRoot;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputBinding {
    key: String,
    kind: String,
    path: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProduceArg {
    source: Option<String>,
    source_path: Option<String>,
    profile: Option<String>,
    quality_profile: Option<String>,
    out_hmc: Option<String>,
    present_html: Option<String>,
    export_dir: Option<String>,
    receipt_json: Option<String>,
    #[serde(default)]
    inputs: Vec<InputBinding>,
    #[serde(default)]
    preview_assets: Vec<String>,
    domain: Option<String>,
    taxon: Option<String>,
    fiction: Option<bool>,
    evidence_q42: Option<String>,
    session_id: Option<String>,
    agent_id: Option<String>,
    wait_ms: Option<u64>,
    gpu_backend: Option<String>,
    verify_outputs: Option<bool>,
    strict_replay: Option<bool>,
    project: Option<String>,
    run_id: Option<String>,
}

pub(super) fn produce(mcp: &StandaloneSynthMcp, args: Value) -> Result<Value, ToolError> {
    let parsed: ProduceArg = serde_json::from_value(args)
        .map_err(|e| ToolError::new("invalid_arguments", format!("Invalid synth_produce_present arguments: {e}")))?;
    #[cfg(not(target_arch = "wasm32"))]
    crate::operator::enforce_produce(&crate::operator::RuleRequest {
        domain: parsed.domain.clone(),
        taxon: parsed.taxon.clone(),
        fiction: parsed.fiction,
        action: Some("produce".into()),
        evidence_q42: parsed.evidence_q42.clone(),
    })
    .map_err(|e| ToolError::new("production_rule_blocked", e))?;
    let quality_prof = parsed.quality_profile.as_deref().unwrap_or("production16");
    let limits = ProductionLimits::for_quality_profile(quality_prof)
        .map_err(|error| ToolError::new("invalid_arguments", error))?;
    if parsed.source.is_some() == parsed.source_path.is_some() {
        return Err(ToolError::new("invalid_arguments", "Provide exactly one of source or source_path"));
    }
    if parsed.inputs.len() > limits.resources || parsed.preview_assets.len() > 8 {
        return Err(ToolError::new("invalid_arguments", "Input or preview count exceeds budget"));
    }
    if !parsed.preview_assets.is_empty() && parsed.export_dir.is_none() {
        return Err(ToolError::new("invalid_arguments", "preview_assets requires export_dir"));
    }
    if parsed.project.is_some() && mcp.output_root.is_none() {
        return Err(ToolError::new("native_output_unconfigured", "Native output destination not configured"));
    }
    if parsed.project.is_none() {
        let _ = helpers::destination(mcp, parsed.out_hmc.as_deref(), ".hmc")?;
        let _ = helpers::destination(mcp, parsed.present_html.as_deref(), ".html")?;
        let _ = helpers::destination(mcp, parsed.export_dir.as_deref(), "")?;
        let _ = helpers::destination(mcp, parsed.receipt_json.as_deref(), ".json")?;
    }
    if !parsed.inputs.is_empty() && mcp.input_root.is_none() {
        return Err(ToolError::new("native_input_unconfigured", "Set SYNTH_INPUT_ROOT to admit local inputs"));
    }
    if parsed.source_path.is_some() && mcp.input_root.is_none() {
        return Err(ToolError::new("native_input_unconfigured", "Set SYNTH_INPUT_ROOT to admit local source"));
    }
    let proj_root_str = mcp
        .output_root
        .as_ref()
        .map(|r| r.canonical_path().to_string_lossy().into_owned());
    let slot_lease = match crate::session_admission::acquire_production_slot(
        parsed.session_id.as_deref(),
        parsed.agent_id.as_deref(),
        proj_root_str.as_deref(),
        quality_prof,
        parsed.wait_ms.unwrap_or(2000),
    ) {
        Ok(lease) => lease,
        Err(wait_payload) => return Ok(wait_payload),
    };
    struct SlotReleaseGuard(String);
    impl Drop for SlotReleaseGuard {
        fn drop(&mut self) {
            crate::session_admission::release_production_slot(&self.0);
        }
    }
    let _slot_guard = SlotReleaseGuard(slot_lease.session_id.clone());
    #[cfg(not(target_arch = "wasm32"))]
    let allocated_run = if let Some(proj_slug) = parsed.project.as_deref() {
        let base_root = mcp.output_root.as_ref().ok_or_else(|| {
            ToolError::new("native_output_unconfigured", "Native output destination not configured")
        })?;
        Some(
            crate::operator::workspace::allocate_project_run(
                base_root.canonical_path(),
                proj_slug,
                parsed.run_id.as_deref(),
            )
            .map_err(|e| ToolError::new("native_output_refused", e))?,
        )
    } else {
        None
    };
    #[cfg(target_arch = "wasm32")]
    let allocated_run: Option<()> = {
        let _ = (&parsed.project, &parsed.run_id);
        None
    };

    let (hmc, html, export, receipt_path, previews, destinations) = {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(ref run) = allocated_run {
            let art_root = NativeOutputRoot::admit(&run.artifacts_dir)
                .map_err(|e| ToolError::new("native_output_refused", e))?;
            let prev_root = NativeOutputRoot::admit(&run.previews_dir)
                .map_err(|e| ToolError::new("native_output_refused", e))?;
            let rec_root = NativeOutputRoot::admit(&run.receipts_dir)
                .map_err(|e| ToolError::new("native_output_refused", e))?;
            let msg = "Use a visible output name without directory components";
            let hmc = parsed
                .out_hmc
                .as_deref()
                .map(|n| art_root.destination_with_ext(n, ".hmc", msg))
                .transpose()
                .map_err(|e| ToolError::new("native_output_refused", e))?;
            let html = parsed
                .present_html
                .as_deref()
                .map(|n| prev_root.destination_with_ext(n, ".html", msg))
                .transpose()
                .map_err(|e| ToolError::new("native_output_refused", e))?;
            let export = parsed
                .export_dir
                .as_deref()
                .map(|n| art_root.destination_with_ext(n, "", msg))
                .transpose()
                .map_err(|e| ToolError::new("native_output_refused", e))?;
            let receipt_name = parsed
                .receipt_json
                .as_deref()
                .unwrap_or("production-receipt.json");
            let receipt_path = Some(
                rec_root
                    .destination_with_ext(receipt_name, ".json", msg)
                    .map_err(|e| ToolError::new("native_output_refused", e))?,
            );
            let mut destinations: Vec<PathBuf> =
                [&hmc, &html, &export, &receipt_path].into_iter().flatten().cloned().collect();
            let mut previews = Vec::new();
            for (index, key) in parsed.preview_assets.iter().enumerate() {
                if !key.ends_with(".10d") || parsed.preview_assets[..index].contains(key) {
                    return Err(ToolError::new("invalid_arguments", "Preview assets must be distinct .10d resource keys"));
                }
                let name = format!("{}-review-{index}", parsed.export_dir.as_deref().unwrap());
                let path = prev_root
                    .destination_with_ext(&name, "", msg)
                    .map_err(|e| ToolError::new("native_output_refused", e))?;
                destinations.push(path.clone());
                previews.push((key, path));
            }
            (hmc, html, export, receipt_path, previews, destinations)
        } else {
            helpers::default_destinations(mcp, &parsed)?
        }
        #[cfg(target_arch = "wasm32")]
        {
            helpers::default_destinations(mcp, &parsed)?
        }
    };
    for (index, path) in destinations.iter().enumerate() {
        if fs::symlink_metadata(path).is_ok() || destinations[..index].iter().any(|p| p.to_string_lossy().eq_ignore_ascii_case(&path.to_string_lossy())) {
            return Err(ToolError::new("native_output_refused", "Output already exists or destinations overlap"));
        }
    }
    let mut inputs = Vec::new();
    let mut input_records = Vec::new();
    let mut total = 0usize;
    for binding in &parsed.inputs {
        let root = mcp.input_root.as_ref().ok_or_else(|| ToolError::new("native_input_unconfigured", "Set SYNTH_INPUT_ROOT to admit local inputs"))?;
        let remaining = limits.total_resource_bytes.saturating_sub(total).min(limits.resource_bytes);
        let (path, bytes) = root.read(&binding.path, remaining)?;
        total = total.checked_add(bytes.len()).ok_or_else(|| ToolError::new("input_budget", "Input bytes overflow"))?;
        input_records.push(json!({"key": binding.key, "kind": binding.kind, "path": path, "bytes": bytes.len(), "sha256": helpers::digest(&bytes)}));
        inputs.push(Resource { key: binding.key.clone(), kind: binding.kind.clone(), bytes });
    }
    let admitted = limits.for_retained_inputs(&inputs).map_err(|e| ToolError::new("input_budget", e))?;
    let source = match (parsed.source.as_deref(), parsed.source_path.as_deref()) {
        (Some(source), None) => {
            if source.len() > admitted.source.submission_bytes { return Err(ToolError::new("input_budget", format!("Source {} bytes exceeds available {} bytes", source.len(), admitted.source.submission_bytes))); }
            source.to_owned()
        },
        (None, Some(path)) => {
            let root = mcp.input_root.as_ref().ok_or_else(|| ToolError::new("native_input_unconfigured", "Set SYNTH_INPUT_ROOT to admit local source"))?;
            let (_, bytes) = root.read(path, admitted.source.submission_bytes)?;
            String::from_utf8(bytes).map_err(|_| ToolError::new("invalid_arguments", "Source must be UTF-8"))?
        }
        _ => return Err(ToolError::new("invalid_arguments", "Provide exactly one of source or source_path")),
    };
    if source.len() > admitted.source.submission_bytes {
        return Err(ToolError::new("input_budget", format!("Source {} bytes exceeds available {} bytes", source.len(), admitted.source.submission_bytes)));
    }
    let effective = admitted.for_source_usage(source.len()).map_err(|e| ToolError::new("input_budget", e))?;
    let cancel = AtomicBool::new(false);
    let registry = ProducerRegistry::with_builtins();
    let mut session = registry.session(parsed.profile.as_deref().unwrap_or("files"), inputs, limits.clone())
        .map_err(|e| ToolError::new("session_error", e))?;
    session.submit(&source, &cancel).map_err(|e| ToolError::new("production_failed", e))?;
    let candidate = session.candidate().ok_or_else(|| ToolError::new("no_candidate", "No candidate produced"))?;
    let strict_replay = parsed.strict_replay.unwrap_or_else(|| {
        std::env::var("SYNTH_STRICT_REPLAY")
            .ok()
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
    });
    if strict_replay {
        registry
            .reopen(candidate.bundle(), limits.clone(), &cancel)
            .map_err(|e| ToolError::new("replay_failed", e))?;
    }
    for (key, _) in &previews {
        if !candidate.outputs().iter().any(|resource| resource.key == **key && resource.kind == "10d") {
            return Err(ToolError::new("invalid_arguments", "Preview key must identify an exported 10d resource"));
        }
    }
    if export.is_some() && candidate.outputs().iter().any(|r| r.key.eq_ignore_ascii_case(".synth") || r.key.to_ascii_lowercase().starts_with(".synth/")) {
        return Err(ToolError::new("native_output_refused", "The .synth export directory is reserved for source and receipts"));
    }
    // Render HTML before installing any outputs so presentation failures do not leave a half delivery.
    let html_bytes = html.as_ref().map(|_| crate::present::render_session_html(&session)).transpose()
        .map_err(|e| ToolError::new("present_render_failed", e))?;
    if let Some(path) = &hmc {
        qualia_core_db::poet_host::invoke::studio_store::checkpoint::save_bundle(path, candidate.bundle(),
            qualia_core_db::poet_host::invoke::studio_store::checkpoint::ExpectedFile::Absent, limits.package_bytes)
            .map_err(|e| ToolError::new("hmc_save_failed", e))?;
    }
    if let (Some(path), Some(content)) = (&html, html_bytes) {
        crate::present::write_presentation_file(path, &content, limits.package_bytes)
            .map_err(|e| ToolError::new("present_save_failed", e))?;
    }
    if let Some(directory) = &export {
        fs::create_dir(directory).map_err(|e| ToolError::new("export_failed", e.to_string()))?;
        for resource in candidate.outputs() {
            let path = directory.join(&resource.key);
            fs::create_dir_all(path.parent().unwrap()).map_err(|e| ToolError::new("export_failed", e.to_string()))?;
            helpers::write_new(&path, &resource.bytes)?;
        }
        fs::create_dir(directory.join(".synth")).map_err(|e| ToolError::new("export_failed", e.to_string()))?;
        helpers::write_new(&directory.join(".synth/source.vibe"), source.as_bytes())?;
    }
    let review_hmc = if !previews.is_empty() && hmc.is_none() {
        let path = export.as_ref().unwrap().join(".synth/candidate.hmc");
        helpers::write_new(&path, candidate.bundle())?;
        Some(path)
    } else { hmc.clone() };
    let resources: Vec<Value> = candidate.outputs().iter().map(|resource| json!({
        "key": resource.key, "kind": resource.kind, "bytes": resource.bytes.len(),
        "sha256": helpers::digest(&resource.bytes), "path": export.as_ref().map(|dir| dir.join(&resource.key))
    })).collect();
    let mut receipt = json!({
        "schema": "synth.production-receipt/v1", "execution_host": "synth.production",
        "handle_lifetime": "one source evaluation; only encoded resources in this receipt are durable",
        "producer": {"id": session.profile().0, "version": session.profile().1},
        "binary": helpers::binary_identity()?,
        "catalog": {"count": crate::production::assets::OPERATIONS.len(), "sha256": cached_catalog_sha256()},
        "source_sha256": helpers::digest(source.as_bytes()), "inputs": input_records,
        "hmc": {"sha256": candidate.sha256(), "bytes": candidate.bundle().len(), "path": review_hmc},
        "quality_profile": parsed.quality_profile.as_deref().unwrap_or("production16"),
        "limits": {"resource_bytes":limits.resource_bytes,"total_resource_bytes":limits.total_resource_bytes,"package_bytes":limits.package_bytes,"asset_work_units":limits.asset_work_units,
            "source_bytes":source.len(),"source_available_bytes":admitted.source.submission_bytes,
            "source_reservation_bytes":limits.total_resource_bytes - effective.total_resource_bytes,
            "source_reservation_kind":"conservative logical estimate, not an allocator bound",
            "evaluation_workspace_bytes":limits.evaluation.workspace_left,
            "combined_logical_budget_bytes":(limits.total_resource_bytes as u64).saturating_add(limits.evaluation.workspace_left),
            "accounting_scope":"per-revision logical component allowances; overlapping candidates and clones are not a process-peak or allocator bound",
            "source_work_units":limits.asset_work_units - effective.asset_work_units,
            "effective_asset_work_units":effective.asset_work_units,
            "evaluation_steps":effective.evaluation.steps_left,
            "effective_host_bytes":effective.total_resource_bytes,
            "standalone_wire_bytes":4*1024*1024},
        "resources": resources, "strict_replay_verified": strict_replay,
        "presentation_path": html, "native_reviews": [], "requested_reviews": previews.iter().map(|(key,path)| json!({"resource":key,"path":path,"status":"pending"})).collect::<Vec<_>>(),
        "review_status": if previews.is_empty() {"not_requested"} else {"pending"}, "visual_acceptance": "pending inspection",
        "gpu_runtime_profile": crate::session_admission::detect_runtime_and_gpu_profile(parsed.gpu_backend.as_deref()),
        "session_slot": json!(slot_lease),
    });
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(ref run) = allocated_run {
        receipt["workspace_run"] = json!(run);
    }
    // Persist provenance before GPU work. A failed review does not erase completed exports.
    helpers::save_receipt(export.as_deref(), receipt_path.as_deref(), &receipt)?;
    let mut reviews = Vec::new();
    for (key, path) in previews {
        let asset = export.as_ref().unwrap().join(key);
        match super::contracts::native_preview(&asset, &path, review_hmc.as_ref().unwrap(), &format!("outputs/{key}")) {
            Ok(()) => reviews.push(json!({"resource": key, "path": path, "receipt_path": path.join("review-receipt.json")})),
            Err(error) => {
                receipt["native_reviews"] = json!(reviews);
                receipt["review_status"] = json!("failed");
                receipt["review_error"] = json!({"code": error.code, "message": error.message});
                if let Some(directory) = &export {
                    helpers::write_new(&directory.join(".synth/review-completion.json"), &serde_json::to_vec_pretty(&receipt).map_err(|e| ToolError::new("receipt_failed", e.to_string()))?)?;
                }
                return Ok(json!({"status": "error", "error": {"code": error.code, "message": error.message}, "receipt": receipt,
                    "completed_outputs_preserved": true}));
            }
        }
    }
    receipt["native_reviews"] = json!(reviews);
    if !parsed.preview_assets.is_empty() { receipt["review_status"] = json!("rendered_pending_inspection"); }
    if let Some(directory) = &export {
        helpers::record_export_completion(
            directory,
            &mut receipt,
            &candidate,
            &source,
            &slot_lease.agent_id,
            parsed.taxon.as_deref(),
            parsed.gpu_backend.as_deref(),
            quality_prof,
            limits.asset_work_units.saturating_sub(effective.asset_work_units),
            (limits.total_resource_bytes - effective.total_resource_bytes) as u64,
        )?;
    }
    if parsed.verify_outputs == Some(true) {
        if let Some(directory) = &export {
            if let Ok(ver_report) = crate::model_validation::verify_multi_format_outputs(json!({
                "export_dir": directory.to_string_lossy()
            })) {
                receipt["output_verification"] = ver_report;
            }
        }
    }
    // The initial durable receipt records requested reviews as pending; review receipts are separate create-only files.
    let mut summary = crate::present::session_presentation_summary(&session, html.as_ref().map(|p| p.to_string_lossy()).as_deref())
        .map_err(|e| ToolError::new("summary_failed", e))?;
    summary["saved_hmc"] = json!(hmc);
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(ref run) = allocated_run {
        summary["workspace_run"] = json!(run);
    }
    summary["strict_replay_verified"] = json!(strict_replay);
    summary["open_annotations_count"] = json!(crate::project::current()
        .and_then(|p| p.load_annotations().ok())
        .map(|a| a.iter().filter(|x| !x.addressed).count())
        .unwrap_or(0));
    summary["receipt"] = receipt;
    Ok(summary)
}

fn cached_catalog_sha256() -> &'static str {
    static CATALOG_SHA256: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    CATALOG_SHA256.get_or_init(|| {
        helpers::digest(&serde_json::to_vec(&crate::production::assets::catalogue()).unwrap())
    })
}

/// Expose the 9-stage `qprod:*` production pipeline action (`init|status|advance|accept|seal`)
/// for MCP dispatch without altering existing `synth_produce_present` behavior.
#[allow(dead_code)]
pub(super) fn qprod_pipeline(args: Value) -> Result<Value, ToolError> {
    crate::production::qprod_pipeline::dispatch_qprod_pipeline_json(args)
        .map_err(|msg| ToolError::new("qprod_pipeline_error", msg))
}
