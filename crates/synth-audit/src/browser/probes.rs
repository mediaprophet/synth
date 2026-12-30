// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Pure-CDP GPU identity, Chromium performance metrics, and layout probes (ZERO JavaScript).

use std::collections::BTreeMap;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::browser::dom;
use crate::browser::page::Page;

pub const SOFTWARE_ADAPTER_PATTERNS: &[&str] = &["swiftshader", "llvmpipe", "softpipe", "subzero"];

pub fn is_software_adapter(adapter: &str) -> bool {
    let lower = adapter.to_ascii_lowercase();
    SOFTWARE_ADAPTER_PATTERNS.iter().any(|p| lower.contains(p))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemGpuReport {
    pub gl_renderer: String,
    pub devices: Vec<Value>,
    pub software_rasterizer: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceMetricsReport {
    pub metrics: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HudOverlapPair {
    pub a: String,
    pub b: String,
    pub area_px2: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HudOverlapReport {
    pub total_overlap_px2: f64,
    pub visible_count: usize,
    pub pairs: Vec<HudOverlapPair>,
}

impl Page {
    /// Query hardware GPU adapter identity via pure CDP `SystemInfo.getInfo`.
    pub fn probe_system_gpu(&self) -> Result<SystemGpuReport> {
        let info = self.browser().system_info()?;
        let gpu = info.get("gpu");
        let gl_renderer = gpu
            .and_then(|g| g.get("auxAttributes"))
            .and_then(|a| a.get("glRenderer"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let devices = gpu
            .and_then(|g| g.get("devices"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let devices_text = serde_json::to_string(&devices).unwrap_or_default();
        let software_rasterizer =
            is_software_adapter(&gl_renderer) || is_software_adapter(&devices_text);
        Ok(SystemGpuReport {
            gl_renderer,
            devices,
            software_rasterizer,
        })
    }

    /// Collect Chromium performance metrics via pure CDP `Performance.getMetrics`.
    pub fn performance_metrics(&self) -> Result<PerformanceMetricsReport> {
        let resp = self.send_cdp("Performance.getMetrics", serde_json::json!({}))?;
        let mut metrics = BTreeMap::new();
        if let Some(arr) = resp.get("metrics").and_then(Value::as_array) {
            for item in arr {
                if let (Some(k), Some(v)) = (
                    item.get("name").and_then(Value::as_str),
                    item.get("value").and_then(Value::as_f64),
                ) {
                    metrics.insert(k.to_string(), v);
                }
            }
        }
        Ok(PerformanceMetricsReport { metrics })
    }

    /// Measure pairwise bounding-box overlap for visible elements via pure CDP DOM/CSS.
    pub fn measure_layout_overlap(&self, selectors: &[&str]) -> Result<HudOverlapReport> {
        let cdp = self.cdp();
        let sid = self.session_id();
        let t = self.default_timeout();
        let mut visible: Vec<(String, i64, dom::BoundingBox)> = Vec::new();
        for sel in selectors {
            for nid in dom::query_selector_all(cdp, sid, sel, t)? {
                if dom::is_node_visible(cdp, sid, nid, t).unwrap_or(false) {
                    if let Ok(Some(rect)) = dom::get_box_model(cdp, sid, nid, t) {
                        visible.push(((*sel).to_string(), nid, rect));
                    }
                }
            }
        }
        let mut pairs = Vec::new();
        let mut total = 0.0f64;
        for i in 0..visible.len() {
            for j in (i + 1)..visible.len() {
                if visible[i].1 == visible[j].1 {
                    continue;
                }
                let a = &visible[i].2;
                let b = &visible[j].2;
                let dx = (a.x + a.width).min(b.x + b.width) - a.x.max(b.x);
                let dy = (a.y + a.height).min(b.y + b.height) - a.y.max(b.y);
                if dx > 0.0 && dy > 0.0 {
                    let area = dx * dy;
                    if area > 1.0 {
                        total += area;
                        pairs.push(HudOverlapPair {
                            a: visible[i].0.clone(),
                            b: visible[j].0.clone(),
                            area_px2: (area * 10.0).round() / 10.0,
                        });
                    }
                }
            }
        }
        Ok(HudOverlapReport {
            total_overlap_px2: (total * 10.0).round() / 10.0,
            visible_count: visible.len(),
            pairs,
        })
    }

    /// Estimate the fraction of the viewport covered by visible chrome elements via pure CDP DOM/CSS.
    pub fn measure_viewport_coverage(&self, selectors: &[&str]) -> Result<f64> {
        let vp = self.viewport_size().unwrap_or_default();
        let vw = vp.width.max(1);
        let vh = vp.height.max(1);
        let scale = 2u32;
        let gw = (vw + scale - 1) / scale;
        let gh = (vh + scale - 1) / scale;
        let mut grid = vec![0u8; (gw * gh) as usize];

        let cdp = self.cdp();
        let sid = self.session_id();
        let t = self.default_timeout();
        for sel in selectors {
            for nid in dom::query_selector_all(cdp, sid, sel, t)? {
                if !dom::is_node_visible(cdp, sid, nid, t).unwrap_or(false) {
                    continue;
                }
                let Ok(Some(r)) = dom::get_box_model(cdp, sid, nid, t) else {
                    continue;
                };
                let x0 = ((r.x / scale as f64).floor().max(0.0) as u32).min(gw);
                let y0 = ((r.y / scale as f64).floor().max(0.0) as u32).min(gh);
                let x1 = (((r.x + r.width) / scale as f64).ceil().max(0.0) as u32).min(gw);
                let y1 = (((r.y + r.height) / scale as f64).ceil().max(0.0) as u32).min(gh);
                for y in y0..y1 {
                    let row = (y * gw) as usize;
                    for x in x0..x1 {
                        grid[row + x as usize] = 1;
                    }
                }
            }
        }
        let covered: usize = grid.iter().map(|&b| b as usize).sum();
        let ratio = covered as f64 / grid.len().max(1) as f64;
        Ok((ratio * 10_000.0).round() / 10_000.0)
    }
}
