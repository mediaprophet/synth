// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Etalon GPU diagnostics [`AuditDriver`]: WGSL AST validation via
//! `tree-sitter-wgsl-bevy`, `TIMESTAMP_QUERY` pass budget checks, and
//! floating-point auxiliary buffer (depth / normal / object-ID) readback diffs.

use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use tree_sitter::{Language, Node, Parser};

use crate::driver::{AuditDriver, DriverCapabilities, DriverKind, GpuPassTiming};
use crate::telemetry_contract::WebizenAuditTelemetry;

/// Capability matrix for [`EtalonGpuDriver`].
pub fn capabilities() -> DriverCapabilities {
    DriverCapabilities {
        supports_navigation: false,
        supports_dom_selectors: false,
        supports_aria_snapshot: true,
        supports_screenshots: false,
        supports_telemetry: true,
        supports_wgsl_validation: true,
        supports_gpu_pass_timings: true,
        supports_aux_buffer_diff: true,
        supports_a11y_audit: false,
        zero_js_eval: true,
    }
}

/// In-process Etalon GPU diagnostic driver.
#[derive(Debug, Default)]
pub struct EtalonGpuDriver {
    pass_timings: Vec<GpuPassTiming>,
    last_telemetry: Option<WebizenAuditTelemetry>,
    closed: bool,
}

impl EtalonGpuDriver {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a GPU pass timing sample for budget reporting.
    pub fn record_pass_timing(&mut self, timing: GpuPassTiming) {
        self.pass_timings.push(timing);
    }

    /// Borrow all recorded GPU pass timings.
    pub fn pass_timings(&self) -> &[GpuPassTiming] {
        &self.pass_timings
    }

    /// Clear recorded GPU pass timings.
    pub fn clear_pass_timings(&mut self) {
        self.pass_timings.clear();
    }

    /// Attach a read-only telemetry snapshot captured from an Etalon session.
    pub fn set_telemetry(&mut self, telemetry: WebizenAuditTelemetry) {
        self.last_telemetry = Some(telemetry);
    }

    /// Validate WGSL shader source syntax using `tree_sitter_wgsl_bevy`.
    pub fn validate_wgsl_source(wgsl: &str) -> Result<()> {
        if wgsl.trim().is_empty() {
            bail!("WGSL source is empty");
        }
        let mut parser = Parser::new();
        parser
            .set_language(&Language::from(tree_sitter_wgsl_bevy::LANGUAGE))
            .map_err(|e| anyhow!("load WGSL tree-sitter grammar: {e}"))?;
        let tree = parser
            .parse(wgsl, None)
            .ok_or_else(|| anyhow!("WGSL parser returned no syntax tree"))?;
        let root = tree.root_node();
        if !root.has_error() {
            return Ok(());
        }
        let mut errors = Vec::new();
        collect_syntax_errors(&root, wgsl.as_bytes(), &mut errors);
        if errors.is_empty() {
            bail!("WGSL syntax error detected");
        }
        bail!("WGSL syntax validation failed: {}", errors.join("; "));
    }

    /// Evaluate `TIMESTAMP_QUERY` GPU pass durations against their budgets.
    ///
    /// Returns an empty `Vec` when every pass is finite, non-negative, and
    /// within budget.
    pub fn evaluate_pass_timings(timings: &[GpuPassTiming]) -> Vec<String> {
        let mut violations = Vec::new();
        for t in timings {
            if !t.gpu_ms.is_finite() || t.gpu_ms < 0.0 {
                violations.push(format!(
                    "pass '{}' has invalid gpu_ms={}",
                    t.pass_name, t.gpu_ms
                ));
                continue;
            }
            if !t.budget_ms.is_finite() || t.budget_ms < 0.0 {
                violations.push(format!(
                    "pass '{}' has invalid budget_ms={}",
                    t.pass_name, t.budget_ms
                ));
                continue;
            }
            if t.gpu_ms > t.budget_ms {
                violations.push(format!(
                    "pass '{}' exceeded budget: {:.3}ms > {:.3}ms (+{:.3}ms)",
                    t.pass_name,
                    t.gpu_ms,
                    t.budget_ms,
                    t.gpu_ms - t.budget_ms
                ));
            }
        }
        violations
    }

    /// Compare two `f32` auxiliary GPU readback buffers (depth, normal, or object ID).
    ///
    /// Returns the maximum absolute difference when within `tol`, or an error
    /// pinpointing the first/worst mismatch or length discrepancy.
    pub fn diff_aux_buffer_f32(
        label: &str,
        before: &[f32],
        after: &[f32],
        tol: f32,
    ) -> Result<f64> {
        if !tol.is_finite() || tol < 0.0 {
            bail!("aux buffer '{label}' tolerance must be finite and >= 0 (got {tol})");
        }
        if before.len() != after.len() {
            bail!(
                "aux buffer '{label}' length mismatch: before={} after={}",
                before.len(),
                after.len()
            );
        }
        let mut max_diff = 0.0f64;
        let mut worst_idx = 0usize;
        let mut worst_pair = (0.0f32, 0.0f32);
        for (idx, (&a, &b)) in before.iter().zip(after.iter()).enumerate() {
            let diff = if a.is_nan() && b.is_nan() {
                0.0
            } else if a.is_nan() || b.is_nan() {
                bail!("aux buffer '{label}' NaN mismatch at index {idx}: before={a} after={b}");
            } else if a == b {
                0.0
            } else {
                ((a as f64) - (b as f64)).abs()
            };
            if diff > max_diff {
                max_diff = diff;
                worst_idx = idx;
                worst_pair = (a, b);
            }
        }
        if !max_diff.is_finite() || max_diff > tol as f64 {
            bail!(
                "aux buffer '{label}' exceeded tolerance {tol}: max_diff={max_diff:.6} at index {worst_idx} (before={} after={})",
                worst_pair.0,
                worst_pair.1
            );
        }
        Ok(max_diff)
    }
}

fn collect_syntax_errors(node: &Node, src: &[u8], out: &mut Vec<String>) {
    if out.len() >= 8 {
        return;
    }
    if node.is_error() || node.is_missing() {
        let pos = node.start_position();
        let snippet = node
            .utf8_text(src)
            .unwrap_or("")
            .lines()
            .next()
            .unwrap_or("")
            .trim();
        let kind = if node.is_missing() { "missing" } else { "error" };
        if snippet.is_empty() {
            out.push(format!("{kind} at {}:{}", pos.row + 1, pos.column + 1));
        } else {
            out.push(format!(
                "{kind} at {}:{} near '{}'",
                pos.row + 1,
                pos.column + 1,
                snippet
            ));
        }
        return;
    }
    if node.has_error() {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            collect_syntax_errors(&child, src, out);
        }
    }
}

impl AuditDriver for EtalonGpuDriver {
    fn kind(&self) -> DriverKind {
        DriverKind::EtalonGpu
    }

    fn capabilities(&self) -> DriverCapabilities {
        capabilities()
    }

    fn navigate(&mut self, _url: &str) -> Result<()> {
        bail!("EtalonGpuDriver does not support URL navigation")
    }

    fn click_selector(&mut self, _selector: &str) -> Result<()> {
        bail!("EtalonGpuDriver does not support DOM click selectors")
    }

    fn fill_selector(&mut self, _selector: &str, _value: &str) -> Result<()> {
        bail!("EtalonGpuDriver does not support DOM fill selectors")
    }

    fn text_of(&mut self, _selector: &str) -> Result<String> {
        bail!("EtalonGpuDriver does not support DOM text queries")
    }

    fn aria_snapshot(&mut self) -> Result<Value> {
        let violations = Self::evaluate_pass_timings(&self.pass_timings);
        Ok(json!({
            "role": "gpu_diagnostics",
            "pass_timings": self.pass_timings,
            "violations": violations,
            "closed": self.closed,
        }))
    }

    fn screenshot_png(&mut self) -> Result<Vec<u8>> {
        bail!("EtalonGpuDriver does not capture full-window PNG screenshots")
    }

    fn read_telemetry(&mut self) -> Result<Option<WebizenAuditTelemetry>> {
        Ok(self.last_telemetry.clone())
    }

    fn close(&mut self) -> Result<()> {
        self.closed = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_wgsl_accepts_valid_shader_and_rejects_broken_syntax() {
        let valid = r#"
            @compute @workgroup_size(64)
            fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
                let x: f32 = f32(gid.x) * 0.5;
                _ = x;
            }
        "#;
        EtalonGpuDriver::validate_wgsl_source(valid).unwrap();

        let broken = "@compute @workgroup_size(64) fn main( { let x = ; }";
        let err = EtalonGpuDriver::validate_wgsl_source(broken).unwrap_err();
        assert!(err.to_string().contains("WGSL syntax"));

        let empty_err = EtalonGpuDriver::validate_wgsl_source("   \n\t ").unwrap_err();
        assert!(empty_err.to_string().contains("empty"));
    }

    #[test]
    fn pass_timings_budget_check_reports_overruns_and_invalid_values() {
        let timings = vec![
            GpuPassTiming {
                pass_name: "gbuffer".to_string(),
                gpu_ms: 2.1,
                budget_ms: 4.0,
            },
            GpuPassTiming {
                pass_name: "raymarch".to_string(),
                gpu_ms: 9.5,
                budget_ms: 6.0,
            },
            GpuPassTiming {
                pass_name: "post".to_string(),
                gpu_ms: f64::NAN,
                budget_ms: 2.0,
            },
        ];
        let violations = EtalonGpuDriver::evaluate_pass_timings(&timings);
        assert_eq!(violations.len(), 2);
        assert!(violations[0].contains("raymarch"));
        assert!(violations[1].contains("post"));
    }

    #[test]
    fn diff_aux_buffer_checks_tolerance_lengths_and_nans() {
        assert_eq!(
            EtalonGpuDriver::diff_aux_buffer_f32("empty", &[], &[], 0.0).unwrap(),
            0.0
        );
        let d = EtalonGpuDriver::diff_aux_buffer_f32("depth", &[0.1, 0.5], &[0.101, 0.5], 0.005)
            .unwrap();
        assert!((d - 0.001).abs() < 1e-6);

        assert!(EtalonGpuDriver::diff_aux_buffer_f32("depth", &[0.1], &[0.2], 0.01).is_err());
        assert!(EtalonGpuDriver::diff_aux_buffer_f32("normal", &[0.1, 0.2], &[0.1], 0.01).is_err());
        assert!(EtalonGpuDriver::diff_aux_buffer_f32("id", &[f32::NAN], &[1.0], 0.01).is_err());
    }

    #[test]
    fn driver_snapshot_reflects_recorded_timings() {
        let mut driver = EtalonGpuDriver::new();
        driver.record_pass_timing(GpuPassTiming {
            pass_name: "shadow".to_string(),
            gpu_ms: 1.25,
            budget_ms: 2.0,
        });
        let snap = driver.aria_snapshot().unwrap();
        assert_eq!(snap["role"], "gpu_diagnostics");
        assert_eq!(snap["violations"].as_array().unwrap().len(), 0);
        driver.close().unwrap();
    }
}
