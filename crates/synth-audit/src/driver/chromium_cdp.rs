// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Pure-CDP Chromium [`AuditDriver`] backed by [`crate::browser::Page`]
//! (zero JavaScript evaluation).

use anyhow::{Context, Result};
use serde_json::{json, Value};

use crate::browser::{Browser, BrowserContext, ContextOptions, LaunchOptions, Page, ScreenshotOptions};
use crate::driver::{AuditDriver, DriverCapabilities, DriverKind};
use crate::telemetry_contract::{parse_from_dom_html_opt, WebizenAuditTelemetry};

/// Capability matrix for [`ChromiumCdpDriver`].
pub fn capabilities() -> DriverCapabilities {
    DriverCapabilities {
        supports_navigation: true,
        supports_dom_selectors: true,
        supports_aria_snapshot: true,
        supports_screenshots: true,
        supports_telemetry: true,
        supports_wgsl_validation: false,
        supports_gpu_pass_timings: false,
        supports_aux_buffer_diff: false,
        supports_a11y_audit: false,
        zero_js_eval: true,
    }
}

/// Pure-CDP browser driver wrapping [`Browser`], [`BrowserContext`], and [`Page`].
pub struct ChromiumCdpDriver {
    browser: Option<Browser>,
    context: Option<BrowserContext>,
    page: Option<Page>,
}

impl ChromiumCdpDriver {
    /// Launch a new headless Chromium instance, create a context, and open a page.
    pub fn launch(launch_opts: LaunchOptions, context_opts: ContextOptions) -> Result<Self> {
        let browser = Browser::launch(launch_opts).context("launch Chromium via pure CDP")?;
        let context = browser
            .new_context(context_opts)
            .context("create Chromium browser context")?;
        let page = context.new_page().context("open initial Chromium page")?;
        Ok(Self {
            browser: Some(browser),
            context: Some(context),
            page: Some(page),
        })
    }

    /// Wrap an existing [`Page`] without assuming ownership of its [`Browser`].
    pub fn from_page(page: Page) -> Self {
        Self {
            browser: None,
            context: None,
            page: Some(page),
        }
    }

    /// Wrap an owned [`Browser`], [`BrowserContext`], and [`Page`].
    pub fn from_browser_and_page(browser: Browser, context: BrowserContext, page: Page) -> Self {
        Self {
            browser: Some(browser),
            context: Some(context),
            page: Some(page),
        }
    }

    /// Borrow the active [`Page`] handle.
    pub fn page(&self) -> Result<&Page> {
        self.page
            .as_ref()
            .context("ChromiumCdpDriver has been closed")
    }

    /// Borrow the owned [`Browser`] handle, if this driver owns one.
    pub fn browser(&self) -> Option<&Browser> {
        self.browser.as_ref()
    }

    /// Extract optional embedded telemetry JSON from raw DOM HTML (zero JS eval).
    pub fn extract_optional_telemetry(html: &str) -> Result<Option<WebizenAuditTelemetry>> {
        parse_from_dom_html_opt(html)
    }
}

impl AuditDriver for ChromiumCdpDriver {
    fn kind(&self) -> DriverKind {
        DriverKind::ChromiumCdp
    }

    fn capabilities(&self) -> DriverCapabilities {
        capabilities()
    }

    fn navigate(&mut self, url: &str) -> Result<()> {
        self.page()?.goto(url)
    }

    fn click_selector(&mut self, selector: &str) -> Result<()> {
        self.page()?.click(selector)
    }

    fn fill_selector(&mut self, selector: &str, value: &str) -> Result<()> {
        self.page()?.locator(selector).fill(value)
    }

    fn text_of(&mut self, selector: &str) -> Result<String> {
        self.page()?
            .locator(selector)
            .text_content()?
            .with_context(|| format!("selector '{selector}' matched no element"))
    }

    fn aria_snapshot(&mut self) -> Result<Value> {
        self.page()?
            .send_cdp("Accessibility.getFullAXTree", json!({}))
    }

    fn screenshot_png(&mut self) -> Result<Vec<u8>> {
        self.page()?.screenshot(ScreenshotOptions::default())
    }

    fn read_telemetry(&mut self) -> Result<Option<WebizenAuditTelemetry>> {
        let html = self.page()?.content()?;
        Self::extract_optional_telemetry(&html)
    }

    fn close(&mut self) -> Result<()> {
        let mut first_err: Option<anyhow::Error> = None;
        if let Some(page) = self.page.take() {
            if let Err(err) = page.close() {
                first_err.get_or_insert(err);
            }
        }
        if let Some(ctx) = self.context.take() {
            if let Err(err) = ctx.close() {
                first_err.get_or_insert(err);
            }
        }
        if let Some(browser) = self.browser.take() {
            if let Err(err) = browser.close() {
                first_err.get_or_insert(err);
            }
        }
        match first_err {
            Some(err) => Err(err),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telemetry_contract::{
        FrameTimingHistogram, GpuNegotiationInfo, RenderSceneCounters, TELEMETRY_CONTRACT_SCHEMA,
        TELEMETRY_SCRIPT_ID,
    };
    use std::collections::BTreeMap;

    #[test]
    fn capabilities_declare_pure_cdp_zero_js() {
        let caps = capabilities();
        assert!(caps.zero_js_eval);
        assert!(caps.supports_navigation);
        assert!(caps.supports_dom_selectors);
        assert!(caps.supports_aria_snapshot);
        assert!(caps.supports_screenshots);
        assert!(caps.supports_telemetry);
    }

    #[test]
    fn extract_optional_telemetry_handles_absent_and_present_payloads() {
        assert!(ChromiumCdpDriver::extract_optional_telemetry("<html><body></body></html>")
            .unwrap()
            .is_none());

        let sample = WebizenAuditTelemetry {
            schema: TELEMETRY_CONTRACT_SCHEMA.to_string(),
            gpu: GpuNegotiationInfo {
                requested_backend: "webgpu".to_string(),
                selected_backend: "webgpu".to_string(),
                adapter_name: "RTX 4090".to_string(),
                vendor: "nvidia".to_string(),
                is_software_fallback: false,
                cross_origin_isolated: true,
            },
            frames: FrameTimingHistogram::from_frame_deltas_ms(&[16.0, 16.5]),
            scene: RenderSceneCounters {
                meshes_uploaded: 3,
                placements_submitted: 9,
                physics_substeps: 2,
                cpu_skinning_fallback: false,
                cpu_uploaded_vertices: 0,
                lru_evictions: 0,
                initial_pull_ratio: 0.05,
                merkle_verified_chunks: 4,
                quarantined_peers: 0,
            },
            camera_position: None,
            extra: BTreeMap::new(),
        };
        let html = format!(
            "<html><head><script type=\"application/json\" id=\"{TELEMETRY_SCRIPT_ID}\">{}</script></head></html>",
            serde_json::to_string(&sample).unwrap()
        );
        let parsed = ChromiumCdpDriver::extract_optional_telemetry(&html)
            .unwrap()
            .expect("expected telemetry");
        assert_eq!(parsed, sample);
    }
}
