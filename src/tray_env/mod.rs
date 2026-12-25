// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Self-hosted Synth Tray & Studio environment produced by Synth itself.
//!
//! When Webizen Desktop (`127.0.0.1:8080` / `ws://127.0.0.1:4242`) is not running,
//! Synth runs locally as a resident Webizen AI Synth tray & studio host, using its own
//! VibeScript asset production pipeline (`examples/tray_environment.vibe`) to
//! construct its tray icons, vector emblem, radiance banner, 10D spatial beacon,
//! and acoustic readiness cues.

use crate::production::{ProducerRegistry, ProductionLimits, Resource};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::atomic::AtomicBool;

mod discovery;
#[cfg(test)]
mod tests;

pub use discovery::{
    collect_colab_burst_telemetry, collect_colab_burst_telemetry_from_root, discover_local_models,
    probe_webizen_desktop, resolve_vault_root,
};
use discovery::{base64_encode, hex};

pub const TRAY_ENVIRONMENT_SOURCE: &str = include_str!("../../examples/tray_environment.vibe");
pub const SWAMP_WALLABY_SOURCE: &str = include_str!("../../examples/swamp_wallaby.vibe");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HostRuntimeMode {
    StandaloneTray,
    AttachedToWebizenDesktop,
    WebizenDesktopNative,
}

impl HostRuntimeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::StandaloneTray => "Webizen AI Synth tray",
            Self::AttachedToWebizenDesktop => "Attached to Webizen Desktop",
            Self::WebizenDesktopNative => "Attached to Webizen Desktop (Native)",
        }
    }

    pub fn is_webizen_desktop_attached(self) -> bool {
        matches!(
            self,
            Self::AttachedToWebizenDesktop | Self::WebizenDesktopNative
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ColabBurstTelemetrySummary {
    #[serde(default)]
    pub transport: String,
    #[serde(default)]
    pub queued_count: usize,
    #[serde(default)]
    pub running_count: usize,
    #[serde(default)]
    pub completed_count: usize,
    #[serde(default)]
    pub failed_count: usize,
    #[serde(default)]
    pub hardware_profile: Option<String>,
    #[serde(default)]
    pub total_nvml_energy_joules: f64,
    #[serde(default)]
    pub nvml_telemetry_samples: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredModel {
    pub name: String,
    pub family: String,
    pub format: String,
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EcosystemStatus {
    pub total_mcp_tools: usize,
    pub vibe_sdk_families: usize,
    pub living_world_entries: usize,
    pub celestial_reference: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProducedEnvironment {
    pub schema: String,
    pub mode: HostRuntimeMode,
    pub webizen_http_online: bool,
    pub webizen_ws_online: bool,
    pub vault_root: String,
    pub candidate_digest_hex: String,
    pub document_digest_hex: String,
    pub resources: Vec<EnvironmentResourceSummary>,
    pub emblem_svg_data_uri: String,
    pub banner_png_data_uri: String,
    pub active_tray_icon_data_uri: String,
    pub ready_wav_data_uri: String,
    pub showcase_html: String,
    pub discovered_models: Vec<DiscoveredModel>,
    pub ecosystem: EcosystemStatus,
    #[serde(default)]
    pub colab_burst_telemetry: ColabBurstTelemetrySummary,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvironmentResourceSummary {
    pub key: String,
    pub kind: String,
    pub bytes: usize,
    pub sha256: String,
}

/// Queries the integrated QualiaDB 0.0.41 MCP tools (`etalon_vibe_sdk`,
/// `living_world_anatomy`, `cosmic_coordinates`) to verify live environment readiness.
pub fn query_ecosystem_summary() -> EcosystemStatus {
    use qualia_mcp::authoring::AuthoringBackend;
    let mut mcp = crate::mcp_full::StandaloneSynthMcp::default();
    let total_mcp_tools = mcp.tools().len();

    let sdk_families = mcp
        .call("etalon_vibe_sdk", json!({}))
        .ok()
        .and_then(|res| {
            res["provider_count"]
                .as_u64()
                .map(|n| n as usize)
                .or_else(|| res["providers"].as_array().map(Vec::len))
        })
        .unwrap_or(0);

    let living_entries = mcp
        .call("living_world_anatomy", json!({ "op": "catalog" }))
        .ok()
        .and_then(|res| {
            res["pin_count"]
                .as_u64()
                .map(|n| n as usize)
                .or_else(|| res["pins"].as_array().map(Vec::len))
        })
        .unwrap_or(0);

    let celestial_reference = mcp
        .call(
            "cosmic_coordinates",
            json!({ "op": "celestial_profile", "body": "earth" }),
        )
        .ok()
        .and_then(|res| res["body"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "earth".to_owned());

    EcosystemStatus {
        total_mcp_tools,
        vibe_sdk_families: sdk_families,
        living_world_entries: living_entries,
        celestial_reference,
    }
}

fn find_resource<'a>(resources: &'a [Resource], key: &str) -> Result<&'a Resource, String> {
    resources
        .iter()
        .find(|r| r.key == key)
        .ok_or_else(|| format!("Missing environment resource: {key}"))
}

/// Runs `synth` on `examples/tray_environment.vibe` to bootstrap its own visual,
/// spatial, and acoustic environment, returning the verified `ProducedEnvironment`.
pub fn bootstrap_environment() -> Result<ProducedEnvironment, String> {
    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let mut limits = ProductionLimits::default();
    limits.resources = 512;
    limits.total_resource_bytes = 128 * 1024 * 1024;
    limits.package_bytes = 160 * 1024 * 1024;
    let mut session = registry.session("files", vec![], limits)?;
    session.submit(TRAY_ENVIRONMENT_SOURCE, &cancel)?;

    let candidate = session
        .candidate()
        .ok_or("Environment candidate was not produced")?;
    let outputs = candidate.outputs();
    let doc_digest = session.document_digest()?;
    let candidate_digest = candidate.sha256();

    let (mode, webizen_http_online, webizen_ws_online) = probe_webizen_desktop();
    let (vault_path, discovered_models) = discover_local_models();
    let ecosystem = query_ecosystem_summary();
    let colab_burst_telemetry = collect_colab_burst_telemetry();

    let emblem = find_resource(outputs, "studio/emblem.svg")?;
    let banner = find_resource(outputs, "studio/banner.png")?;
    let standalone_icon = find_resource(outputs, "tray/icon_standalone.png")?;
    let attached_icon = find_resource(outputs, "tray/icon_attached.png")?;
    let ready_wav = find_resource(outputs, "audio/tray_ready.wav")?;
    let _complete_wav = find_resource(outputs, "audio/job_complete.wav")?;
    let _beacon = find_resource(outputs, "studio/beacon.10d")?;
    let _manifest = find_resource(outputs, "environment/manifest.json")?;

    let active_icon = if mode.is_webizen_desktop_attached() {
        attached_icon
    } else {
        standalone_icon
    };

    let summaries = outputs
        .iter()
        .map(|r| EnvironmentResourceSummary {
            key: r.key.clone(),
            kind: r.kind.clone(),
            bytes: r.bytes.len(),
            sha256: hex(&Sha256::digest(&r.bytes)),
        })
        .collect();

    let showcase_html = crate::present::render_session_html(&session)?;

    Ok(ProducedEnvironment {
        schema: "synth.tray-environment/v1".to_owned(),
        mode,
        webizen_http_online,
        webizen_ws_online,
        vault_root: vault_path.to_string_lossy().into_owned(),
        candidate_digest_hex: candidate_digest,
        document_digest_hex: hex(&doc_digest),
        resources: summaries,
        emblem_svg_data_uri: format!(
            "data:image/svg+xml;base64,{}",
            base64_encode(&emblem.bytes)
        ),
        banner_png_data_uri: format!("data:image/png;base64,{}", base64_encode(&banner.bytes)),
        active_tray_icon_data_uri: format!(
            "data:image/png;base64,{}",
            base64_encode(&active_icon.bytes)
        ),
        ready_wav_data_uri: format!("data:audio/wav;base64,{}", base64_encode(&ready_wav.bytes)),
        showcase_html,
        discovered_models,
        ecosystem,
        colab_burst_telemetry,
    })
}

/// JSON summary of the self-produced Synth Tray & Studio environment (for CLI/MCP inspection).
pub fn environment_report_json() -> Result<Value, String> {
    let env = bootstrap_environment()?;
    Ok(json!({
        "schema": env.schema,
        "mode": env.mode.label(),
        "webizen_desktop_attached": env.mode.is_webizen_desktop_attached(),
        "webizen_http_online": env.webizen_http_online,
        "webizen_ws_online": env.webizen_ws_online,
        "vault_root": env.vault_root,
        "candidate_digest_sha256": env.candidate_digest_hex,
        "document_digest_sha256": env.document_digest_hex,
        "resources": env.resources,
        "discovered_models": env.discovered_models,
        "ecosystem": env.ecosystem,
        "colab_burst_telemetry": env.colab_burst_telemetry,
    }))
}
