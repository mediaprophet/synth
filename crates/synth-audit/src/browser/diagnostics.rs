// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Synchronous fail-fast diagnostics, boot-phase attribution, and real-time
//! event streaming so boot/admission/shader/egress errors abort immediately
//! instead of hiding behind 60-90s `waitForFunction` timeouts.

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

use crate::browser::telemetry::PageTelemetry;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BootPhase {
    WasmPin,
    QecpCert,
    CartridgeMount,
    Q42Admit,
    WaterAdmit,
    AssetAdmit,
    GpuPipeline,
    FirstFrame,
    Network,
    Runtime,
}

impl BootPhase {
    pub fn owning_hint(self) -> &'static str {
        match self {
            Self::WasmPin => "site/pkg/native-world/wasm-chunk-pins.js or runtime-identity.q42.yaml",
            Self::QecpCert => "native/world-host/src/qecp_signatures/verify.rs",
            Self::CartridgeMount => "data/ewm/cartridges/*.cartridge.q42.yaml",
            Self::Q42Admit => "qualia-core-db::q42::volume / admission::q42",
            Self::WaterAdmit => "native/world-host/src/runtime/hmc_zone_loader",
            Self::AssetAdmit => "native/world-host/src/runtime/admission/verify.rs",
            Self::GpuPipeline => "etalon / prism / WGSL shader pipeline",
            Self::FirstFrame => "webizen-render / portal frame loop",
            Self::Network => "network firewall / HTTP 206 Range mirror layer",
            Self::Runtime => "world-host / application runtime",
        }
    }
}

/// Infer the most likely ecosystem boot phase from a console/error/URL string.
pub fn infer_boot_phase(text: &str) -> BootPhase {
    let l = text.to_ascii_lowercase();
    if l.contains("wasm-chunk") || l.contains("wasm_sha") || l.contains("instantiate") || l.contains("wasm trap") {
        BootPhase::WasmPin
    } else if l.contains("qecp") || l.contains("ml-dsa") || l.contains("ed25519") || l.contains("delegation") || l.contains("revocation") {
        BootPhase::QecpCert
    } else if l.contains("cartridge") {
        BootPhase::CartridgeMount
    } else if l.contains(".q42") || l.contains("q42vol") || l.contains("nquin") || l.contains("n3logic") {
        BootPhase::Q42Admit
    } else if l.contains("water") || l.contains("cotter-water") {
        BootPhase::WaterAdmit
    } else if l.contains("prv1") || l.contains("txvr") || l.contains("holo") || l.contains("10d") || l.contains(".hmc") || l.contains("sha256") || l.contains("digest mismatch") {
        BootPhase::AssetAdmit
    } else if l.contains("wgsl") || l.contains("webgpu") || l.contains("webgl") || l.contains("device.lost") || l.contains("devicelost") || l.contains("validation error") || l.contains("prism") || l.contains("naga") || l.contains("shader") {
        BootPhase::GpuPipeline
    } else if l.contains("first-frame") || l.contains("first frame") || l.contains("frames <") {
        BootPhase::FirstFrame
    } else if l.contains("http") || l.contains("404") || l.contains("503") || l.contains("raw.githubusercontent") || l.contains("cors") || l.contains("coep") {
        BootPhase::Network
    } else {
        BootPhase::Runtime
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuredFailure {
    pub phase: BootPhase,
    pub category: String,
    pub message: String,
    pub url: Option<String>,
    pub owning_hint: String,
}

impl StructuredFailure {
    pub fn new(category: impl Into<String>, message: impl Into<String>, url: Option<String>) -> Self {
        let msg = message.into();
        let probe_text = match &url {
            Some(u) => format!("{msg} {u}"),
            None => msg.clone(),
        };
        let phase = infer_boot_phase(&probe_text);
        Self {
            phase,
            category: category.into(),
            message: msg,
            url,
            owning_hint: phase.owning_hint().to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailFastPolicy {
    pub fail_on_page_error: bool,
    pub fail_on_console_error: bool,
    pub fail_on_http_error_min: Option<u16>,
    pub fail_on_failed_request: bool,
    pub fail_on_external_origin: Option<String>,
    pub fail_on_gpu_device_lost: bool,
}

impl Default for FailFastPolicy {
    fn default() -> Self {
        Self {
            fail_on_page_error: true,
            fail_on_console_error: true,
            fail_on_http_error_min: Some(400),
            fail_on_failed_request: true,
            fail_on_external_origin: None,
            fail_on_gpu_device_lost: true,
        }
    }
}

impl FailFastPolicy {
    pub fn strict_with_origin(base_origin: impl Into<String>) -> Self {
        Self {
            fail_on_external_origin: Some(base_origin.into()),
            ..Default::default()
        }
    }
}

/// Inspect live telemetry synchronously; returns the first fatal violation if any.
pub fn check_fail_fast(
    telemetry: &PageTelemetry,
    policy: &FailFastPolicy,
) -> Option<StructuredFailure> {
    if policy.fail_on_page_error {
        if let Some(pe) = telemetry.page_errors().first() {
            return Some(StructuredFailure::new("pageerror", pe.message.clone(), None));
        }
    }
    if let Some(base_origin) = &policy.fail_on_external_origin {
        if let Some(ext) = telemetry.external_requests(base_origin).first() {
            return Some(StructuredFailure::new(
                "external_egress",
                format!("unexpected external {} request to {}", ext.method, ext.url),
                Some(ext.url.clone()),
            ));
        }
    }
    if policy.fail_on_failed_request {
        if let Some(fr) = telemetry.failed_requests().first() {
            return Some(StructuredFailure::new(
                "network_failed",
                format!("{} for {}", fr.error_text, fr.url),
                Some(fr.url.clone()),
            ));
        }
    }
    if let Some(min_status) = policy.fail_on_http_error_min {
        if let Some(resp) = telemetry.http_errors(min_status).first() {
            return Some(StructuredFailure::new(
                "http_error",
                format!("HTTP {} {} for {}", resp.status, resp.status_text, resp.url),
                Some(resp.url.clone()),
            ));
        }
    }
    if policy.fail_on_console_error {
        if let Some(ce) = telemetry.console_errors().first() {
            return Some(StructuredFailure::new(
                "console_error",
                ce.text.clone(),
                ce.url.clone(),
            ));
        }
    }
    if policy.fail_on_gpu_device_lost {
        for msg in telemetry.console_messages() {
            let l = msg.text.to_ascii_lowercase();
            if l.contains("device lost") || l.contains("devicelost") || l.contains("context lost") {
                return Some(StructuredFailure::new(
                    "gpu_device_lost",
                    msg.text,
                    msg.url,
                ));
            }
        }
    }
    None
}

/// Abort immediately with a structured JSON error message if `policy` is violated.
pub fn enforce_fail_fast(telemetry: &PageTelemetry, policy: &FailFastPolicy) -> Result<()> {
    if let Some(f) = check_fail_fast(telemetry, policy) {
        let json = serde_json::to_string(&f).unwrap_or_else(|_| f.message.clone());
        bail!("FAIL-FAST [{:?}] {}: {}", f.phase, f.category, json);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::cdp::CdpEvent;
    use serde_json::json;

    #[test]
    fn phase_attribution_matches_ecosystem_errors() {
        assert_eq!(infer_boot_phase("QECP Ed25519 delegation expired"), BootPhase::QecpCert);
        assert_eq!(infer_boot_phase("missing PRV1 provenance section in tree.10d"), BootPhase::AssetAdmit);
        assert_eq!(infer_boot_phase("WGSL shader validation error in prism"), BootPhase::GpuPipeline);
        assert_eq!(infer_boot_phase("Q42VOL header magic invalid"), BootPhase::Q42Admit);
        assert_eq!(infer_boot_phase("cartridge mount failed"), BootPhase::CartridgeMount);
    }

    #[test]
    fn fail_fast_catches_pageerror_and_egress_immediately() {
        let t = PageTelemetry::new();
        t.record_event(&CdpEvent {
            session_id: Some("s1".into()),
            method: "Network.requestWillBeSent".into(),
            params: json!({
                "requestId": "r1",
                "type": "Fetch",
                "request": { "method": "GET", "url": "https://raw.githubusercontent.com/leak/file.bin" }
            }),
        });
        let policy = FailFastPolicy::strict_with_origin("http://127.0.0.1:8080");
        let failure = check_fail_fast(&t, &policy).expect("expected fail-fast egress hit");
        assert_eq!(failure.category, "external_egress");
        assert_eq!(failure.phase, BootPhase::Network);
    }

    #[test]
    fn fail_fast_catches_network_loading_failed_and_console_assert() {
        let t = PageTelemetry::new();
        t.record_event(&CdpEvent {
            session_id: Some("s1".into()),
            method: "Network.requestWillBeSent".into(),
            params: json!({
                "requestId": "r2",
                "type": "Fetch",
                "request": { "method": "GET", "url": "http://127.0.0.1:8080/asset.wasm" }
            }),
        });
        t.record_event(&CdpEvent {
            session_id: Some("s1".into()),
            method: "Network.loadingFailed".into(),
            params: json!({
                "requestId": "r2",
                "errorText": "net::ERR_BLOCKED_BY_RESPONSE"
            }),
        });
        let f = check_fail_fast(&t, &FailFastPolicy::default()).expect("expected network_failed");
        assert_eq!(f.category, "network_failed");

        let t2 = PageTelemetry::new();
        t2.record_event(&CdpEvent {
            session_id: Some("s1".into()),
            method: "Runtime.consoleAPICalled".into(),
            params: json!({
                "type": "assert",
                "args": [{ "type": "string", "value": "Assertion failed: x > 0" }]
            }),
        });
        assert_eq!(t2.console_errors().len(), 1);
        let f2 = check_fail_fast(&t2, &FailFastPolicy::default()).expect("expected console_error");
        assert_eq!(f2.category, "console_error");
        assert!(crate::browser::is_external_url("not a valid url", "http://127.0.0.1:8080"));
    }
}
