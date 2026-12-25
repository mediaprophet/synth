// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{ProduceArg, StandaloneSynthMcp};
use crate::production::Candidate;
use qualia_mcp::authoring::ToolError;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub(super) fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(super) fn binary_identity() -> Result<Value, ToolError> {
    Ok(crate::session_admission::build_identity_and_drift_report())
}

pub(super) fn write_new(path: &Path, bytes: &[u8]) -> Result<(), ToolError> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| ToolError::new("native_output_failed", format!("Create-only output failed: {e}")))?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| ToolError::new("native_output_failed", e.to_string()))
}

pub(super) fn destination(
    mcp: &StandaloneSynthMcp,
    name: Option<&str>,
    ext: &str,
) -> Result<Option<PathBuf>, ToolError> {
    name.map(|name| {
        mcp.confined_destination(
            name,
            ext,
            "Use a visible output name without directory components",
        )
    })
    .transpose()
}

pub(super) type DestinationPlan<'a> = (
    Option<PathBuf>,
    Option<PathBuf>,
    Option<PathBuf>,
    Option<PathBuf>,
    Vec<(&'a String, PathBuf)>,
    Vec<PathBuf>,
);

pub(super) fn default_destinations<'a>(
    mcp: &StandaloneSynthMcp,
    parsed: &'a ProduceArg,
) -> Result<DestinationPlan<'a>, ToolError> {
    let hmc = destination(mcp, parsed.out_hmc.as_deref(), ".hmc")?;
    let html = destination(mcp, parsed.present_html.as_deref(), ".html")?;
    let export = destination(mcp, parsed.export_dir.as_deref(), "")?;
    let receipt_path = destination(mcp, parsed.receipt_json.as_deref(), ".json")?;
    let mut destinations: Vec<PathBuf> = [&hmc, &html, &export, &receipt_path]
        .into_iter()
        .flatten()
        .cloned()
        .collect();
    let mut previews = Vec::new();
    for (index, key) in parsed.preview_assets.iter().enumerate() {
        if !key.ends_with(".10d") || parsed.preview_assets[..index].contains(key) {
            return Err(ToolError::new(
                "invalid_arguments",
                "Preview assets must be distinct .10d resource keys",
            ));
        }
        let name = format!("{}-review-{index}", parsed.export_dir.as_deref().unwrap());
        let path = destination(mcp, Some(&name), "")?.unwrap();
        destinations.push(path.clone());
        previews.push((key, path));
    }
    Ok((hmc, html, export, receipt_path, previews, destinations))
}

pub(super) fn save_receipt(
    export: Option<&Path>,
    explicit: Option<&Path>,
    receipt: &Value,
) -> Result<(), ToolError> {
    let bytes = serde_json::to_vec_pretty(receipt)
        .map_err(|e| ToolError::new("receipt_failed", e.to_string()))?;
    if let Some(directory) = export {
        write_new(&directory.join(".synth/production-receipt.json"), &bytes)?;
    }
    if let Some(path) = explicit {
        write_new(path, &bytes)?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn record_export_completion(
    directory: &Path,
    receipt: &mut Value,
    candidate: &Candidate,
    source: &str,
    agent_id: &str,
    taxon: Option<&str>,
    gpu_backend: Option<&str>,
    quality_prof: &str,
    asset_work_units: u64,
    peak_ram_bytes: u64,
) -> Result<(), ToolError> {
    write_new(
        &directory.join(".synth/review-completion.json"),
        &serde_json::to_vec_pretty(receipt)
            .map_err(|e| ToolError::new("receipt_failed", e.to_string()))?,
    )?;
    let changed_deltas: Vec<crate::changelog_licensing::ChangedResourceDelta> = candidate
        .outputs()
        .iter()
        .map(|r| crate::changelog_licensing::ChangedResourceDelta {
            key: r.key.clone(),
            op: "Added".into(),
            old_sha256: None,
            new_sha256: Some(digest(&r.bytes)),
            bytes: r.bytes.len(),
        })
        .collect();
    let default_contract = crate::changelog_licensing::DualRegimeLicenseContract::for_regime(
        taxon.unwrap_or("urn:qualia:synth:asset"),
        crate::changelog_licensing::LicensingRegimeKind::PermissiveCommonsPaydown,
    );
    let _ = crate::changelog_licensing::append_revision_and_license(
        directory,
        taxon.unwrap_or("urn:qualia:synth:asset"),
        "Commit",
        crate::changelog_licensing::HumanActorRecord::default(),
        crate::changelog_licensing::SoftwareAgentRecord {
            agent_id: agent_id.to_owned(),
            ..Default::default()
        },
        crate::changelog_licensing::HarnessEnvironmentRecord {
            harness_name: "Webizen AI Synth MCP".into(),
            synth_version: crate::agent_index::RELEASE_VERSION.into(),
            synth_binary_sha256: receipt["binary"]["current_exe_sha256"]
                .as_str()
                .map(str::to_owned),
            gpu_backend: gpu_backend.unwrap_or("auto").to_owned(),
            quality_profile: quality_prof.to_owned(),
        },
        &digest(source.as_bytes()),
        Some(&candidate.sha256()),
        changed_deltas,
        crate::changelog_licensing::RevisionEconomicsTelemetry {
            asset_work_units,
            peak_ram_bytes,
            currency: "AUD".into(),
            work_status: "SelfFunded".into(),
            ..Default::default()
        },
        &default_contract,
        "Produced asset package via synth_produce_present",
    );
    Ok(())
}
