// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Unified multi-runtime `AuditDriver` abstraction covering Chromium CDP,
//! W3C WebDriver BiDi, generic Chora worker IPC, Etalon GPU diagnostics, and
//! Aether RSX AccessKit trees (zero JavaScript evaluation).

pub mod aether_rsx;
pub mod chora_ipc;
pub mod chromium_cdp;
pub mod etalon_gpu;
pub mod webdriver_bidi;

use std::fmt;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::telemetry_contract::WebizenAuditTelemetry;

pub use aether_rsx::{AccessKitNode, AetherRsxDriver};
pub use chora_ipc::ChoraIpcDriver;
pub use chromium_cdp::ChromiumCdpDriver;
pub use etalon_gpu::EtalonGpuDriver;
pub use webdriver_bidi::WebDriverBiDiDriver;

/// Supported runtime driver backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DriverKind {
    ChromiumCdp,
    WebDriverBiDi,
    ChoraIpc,
    EtalonGpu,
    AetherRsx,
}

impl DriverKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ChromiumCdp => "chromium_cdp",
            Self::WebDriverBiDi => "webdriver_bidi",
            Self::ChoraIpc => "chora_ipc",
            Self::EtalonGpu => "etalon_gpu",
            Self::AetherRsx => "aether_rsx",
        }
    }
}

impl fmt::Display for DriverKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Feature matrix describing what an [`AuditDriver`] implementation supports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriverCapabilities {
    pub supports_navigation: bool,
    pub supports_dom_selectors: bool,
    pub supports_aria_snapshot: bool,
    pub supports_screenshots: bool,
    pub supports_telemetry: bool,
    pub supports_wgsl_validation: bool,
    pub supports_gpu_pass_timings: bool,
    pub supports_aux_buffer_diff: bool,
    pub supports_a11y_audit: bool,
    pub zero_js_eval: bool,
}

/// Measured duration of a single GPU render/compute pass against its budget.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GpuPassTiming {
    pub pass_name: String,
    pub gpu_ms: f64,
    pub budget_ms: f64,
}

/// Catalog entry summarizing a registered audit driver backend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriverInfo {
    pub kind: DriverKind,
    pub id: String,
    pub display_name: String,
    pub protocol: String,
    pub summary: String,
    pub capabilities: DriverCapabilities,
}

/// Common read-only-first automation and telemetry trait across audit runtimes.
pub trait AuditDriver {
    fn kind(&self) -> DriverKind;
    fn capabilities(&self) -> DriverCapabilities;
    fn navigate(&mut self, url: &str) -> Result<()>;
    fn click_selector(&mut self, selector: &str) -> Result<()>;
    fn fill_selector(&mut self, selector: &str, value: &str) -> Result<()>;
    fn text_of(&mut self, selector: &str) -> Result<String>;
    fn aria_snapshot(&mut self) -> Result<Value>;
    fn screenshot_png(&mut self) -> Result<Vec<u8>>;
    fn read_telemetry(&mut self) -> Result<Option<WebizenAuditTelemetry>>;
    fn close(&mut self) -> Result<()>;
}

/// Return metadata and capability matrices for all five supported audit drivers.
pub fn list_driver_catalog() -> Vec<DriverInfo> {
    vec![
        DriverInfo {
            kind: DriverKind::ChromiumCdp,
            id: DriverKind::ChromiumCdp.as_str().to_string(),
            display_name: "Chromium CDP (Pure Native)".to_string(),
            protocol: "Chrome DevTools Protocol (ws/wss)".to_string(),
            summary: "Pure-CDP DOM, CSS, Accessibility, Performance, Input, and PNG capture without JS evaluation.".to_string(),
            capabilities: chromium_cdp::capabilities(),
        },
        DriverInfo {
            kind: DriverKind::WebDriverBiDi,
            id: DriverKind::WebDriverBiDi.as_str().to_string(),
            display_name: "W3C WebDriver BiDi".to_string(),
            protocol: "WebDriver BiDi JSON-RPC (ws/wss)".to_string(),
            summary: "Cross-browser WebSocket BiDi client using standard session, browsingContext, and input commands.".to_string(),
            capabilities: webdriver_bidi::capabilities(),
        },
        DriverInfo {
            kind: DriverKind::ChoraIpc,
            id: DriverKind::ChoraIpc.as_str().to_string(),
            display_name: "Chora Worker IPC".to_string(),
            protocol: "Generic JSON-line TCP/IPC".to_string(),
            summary: "Generic copied-frame, input, and DOM IPC client for a sibling worker process.".to_string(),
            capabilities: chora_ipc::capabilities(),
        },
        DriverInfo {
            kind: DriverKind::EtalonGpu,
            id: DriverKind::EtalonGpu.as_str().to_string(),
            display_name: "Etalon GPU Diagnostics".to_string(),
            protocol: "In-process WGSL AST + Timestamp/Readback".to_string(),
            summary: "WGSL syntax validation, TIMESTAMP_QUERY pass budget checks, and f32 auxiliary buffer diffs.".to_string(),
            capabilities: etalon_gpu::capabilities(),
        },
        DriverInfo {
            kind: DriverKind::AetherRsx,
            id: DriverKind::AetherRsx.as_str().to_string(),
            display_name: "Aether RSX AccessKit".to_string(),
            protocol: "In-process AccessKit semantic tree".to_string(),
            summary: "Semantic tree queries, simulated focus/click/fill mutations, and accessible-name auditing.".to_string(),
            capabilities: aether_rsx::capabilities(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_contains_all_five_zero_js_drivers() {
        let catalog = list_driver_catalog();
        assert_eq!(catalog.len(), 5);
        for info in &catalog {
            assert!(info.capabilities.zero_js_eval, "driver {} must forbid JS eval", info.id);
            assert_eq!(info.id, info.kind.as_str());
        }
    }
}
