// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Parallel VibeScript audit suite runner with sharding, retries, flaky tracking,
//! JUnit XML export, and SARIF 2.1.0 export.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::vibe_host::AuditHostConfig;
use crate::vibe_runner::{run_vibe_audit_file, run_vibe_audit_with_config};

/// Configuration for running a batch of `.vibe` audit scripts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuiteRunnerConfig {
    pub files: Vec<PathBuf>,
    pub workers: usize,
    pub shard_index: usize,
    pub shard_total: usize,
    pub retries: usize,
    pub fail_fast: bool,
    #[serde(default)]
    pub base_dir: Option<PathBuf>,
    #[serde(default)]
    pub allow_roots: Vec<PathBuf>,
}

impl Default for SuiteRunnerConfig {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            workers: 1,
            shard_index: 0,
            shard_total: 1,
            retries: 0,
            fail_fast: false,
            base_dir: None,
            allow_roots: Vec::new(),
        }
    }
}

/// Outcome classification for a single suite case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SuiteCaseStatus {
    Pass,
    Fail,
    Flaky,
}

/// Outcome record for a single `.vibe` script execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuiteCaseResult {
    pub file: PathBuf,
    pub name: String,
    pub status: SuiteCaseStatus,
    pub attempts: usize,
    pub duration_ms: u64,
    pub error: Option<String>,
}

/// Aggregate report emitted by `run_vibe_suite`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuiteRunReport {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub flaky: usize,
    pub duration_ms: u64,
    pub cases: Vec<SuiteCaseResult>,
}

fn should_skip_dir(name: &str) -> bool {
    matches!(name, ".git" | "target" | "target-prod" | "node_modules")
}

fn walk_vibe_dir(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    let entries = std::fs::read_dir(dir)
        .with_context(|| format!("failed to read directory {}", dir.display()))?;
    let mut children: Vec<PathBuf> = Vec::new();
    for entry in entries {
        let entry = entry.with_context(|| format!("failed to read dir entry in {}", dir.display()))?;
        children.push(entry.path());
    }
    children.sort();
    for path in children {
        if path.is_dir() {
            let skip = path
                .file_name()
                .and_then(|s| s.to_str())
                .map(should_skip_dir)
                .unwrap_or(false);
            if !skip {
                walk_vibe_dir(&path, out)?;
            }
        } else if path
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| e.eq_ignore_ascii_case("vibe"))
            .unwrap_or(false)
        {
            out.push(path);
        }
    }
    Ok(())
}

/// Deterministically discover and sort all `.vibe` audit scripts under `root`.
pub fn discover_vibe_scripts(root: &Path) -> Result<Vec<PathBuf>> {
    if !root.exists() {
        bail!("VibeScript discovery path does not exist: {}", root.display());
    }
    if root.is_file() {
        let is_vibe = root
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| e.eq_ignore_ascii_case("vibe"))
            .unwrap_or(false);
        return Ok(if is_vibe {
            vec![root.to_path_buf()]
        } else {
            Vec::new()
        });
    }
    let mut out = Vec::new();
    walk_vibe_dir(root, &mut out)?;
    out.sort();
    Ok(out)
}

/// Partition `items` into deterministic round-robin shards.
/// Returns an empty vector if `shard_total == 0` or `shard_index >= shard_total`.
pub fn shard_slice<T: Clone>(items: &[T], shard_index: usize, shard_total: usize) -> Vec<T> {
    if shard_total == 0 || shard_index >= shard_total {
        return Vec::new();
    }
    items
        .iter()
        .enumerate()
        .filter(|(idx, _)| idx % shard_total == shard_index)
        .map(|(_, item)| item.clone())
        .collect()
}

fn execute_case(
    file: &Path,
    retries: usize,
    base_dir: Option<&Path>,
    allow_roots: &[PathBuf],
) -> SuiteCaseResult {
    let start = Instant::now();
    let max_attempts = retries.saturating_add(1);
    let fallback_name = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("audit")
        .to_string();

    let mut name = fallback_name;
    let mut last_error: Option<String> = None;

    for attempt in 1..=max_attempts {
        let res = if base_dir.is_some() || !allow_roots.is_empty() {
            std::fs::read_to_string(file)
                .with_context(|| format!("failed to read {}", file.display()))
                .and_then(|src| {
                    let script_parent = file
                        .parent()
                        .filter(|p| !p.as_os_str().is_empty())
                        .map(PathBuf::from);
                    let run_base = base_dir
                        .map(PathBuf::from)
                        .or_else(|| script_parent.clone())
                        .unwrap_or_else(|| PathBuf::from("."));
                    let mut roots = vec![run_base.clone()];
                    if let Some(parent) = script_parent {
                        if !roots.contains(&parent) {
                            roots.push(parent);
                        }
                    }
                    for extra in allow_roots {
                        if !roots.contains(extra) {
                            roots.push(extra.clone());
                        }
                    }
                    run_vibe_audit_with_config(
                        &src,
                        &name,
                        &run_base,
                        AuditHostConfig {
                            allowed_roots: roots,
                            ..Default::default()
                        },
                    )
                })
        } else {
            run_vibe_audit_file(file)
        };
        match res {
            Ok(receipt) => {
                name = receipt.name.clone();
                if receipt.passed {
                    let status = if attempt == 1 {
                        SuiteCaseStatus::Pass
                    } else {
                        SuiteCaseStatus::Flaky
                    };
                    return SuiteCaseResult {
                        file: file.to_path_buf(),
                        name,
                        status,
                        attempts: attempt,
                        duration_ms: start.elapsed().as_millis() as u64,
                        error: if attempt == 1 { None } else { last_error },
                    };
                }
                last_error = Some(
                    receipt
                        .structured_failure
                        .as_ref()
                        .map(|f| format!("[{:?}] {}: {}", f.phase, f.category, f.message))
                        .unwrap_or_else(|| "audit receipt marked failed".into()),
                );
            }
            Err(err) => {
                last_error = Some(err.to_string());
            }
        }
    }

    SuiteCaseResult {
        file: file.to_path_buf(),
        name,
        status: SuiteCaseStatus::Fail,
        attempts: max_attempts,
        duration_ms: start.elapsed().as_millis() as u64,
        error: last_error,
    }
}

/// Run a sharded suite of `.vibe` scripts in parallel across bounded OS worker threads,
/// with configurable retries, flaky detection, and optional fail-fast termination.
pub fn run_vibe_suite(cfg: &SuiteRunnerConfig) -> Result<SuiteRunReport> {
    if cfg.shard_total == 0 {
        bail!("invalid shard_total (0); must be >= 1");
    }
    if cfg.shard_index >= cfg.shard_total {
        bail!(
            "invalid shard_index ({}) for shard_total ({}); must be < shard_total",
            cfg.shard_index,
            cfg.shard_total
        );
    }

    let suite_start = Instant::now();
    let selected = shard_slice(&cfg.files, cfg.shard_index, cfg.shard_total);
    if selected.is_empty() {
        return Ok(SuiteRunReport {
            total: 0,
            passed: 0,
            failed: 0,
            flaky: 0,
            duration_ms: suite_start.elapsed().as_millis() as u64,
            cases: Vec::new(),
        });
    }

    let worker_count = cfg.workers.max(1).min(selected.len());
    let next_idx = AtomicUsize::new(0);
    let stop = AtomicBool::new(false);
    let results: Mutex<Vec<(usize, SuiteCaseResult)>> = Mutex::new(Vec::with_capacity(selected.len()));

    std::thread::scope(|scope| {
        for _ in 0..worker_count {
            let selected_ref = &selected;
            let next_ref = &next_idx;
            let stop_ref = &stop;
            let results_ref = &results;
            let retries = cfg.retries;
            let fail_fast = cfg.fail_fast;
            let base_dir_ref = cfg.base_dir.as_deref();
            let allow_roots_ref = &cfg.allow_roots;

            scope.spawn(move || loop {
                if fail_fast && stop_ref.load(Ordering::Relaxed) {
                    break;
                }
                let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                if idx >= selected_ref.len() {
                    break;
                }
                if fail_fast && stop_ref.load(Ordering::Relaxed) {
                    break;
                }
                let case = execute_case(&selected_ref[idx], retries, base_dir_ref, allow_roots_ref);
                if fail_fast && case.status == SuiteCaseStatus::Fail {
                    stop_ref.store(true, Ordering::Relaxed);
                }
                if let Ok(mut guard) = results_ref.lock() {
                    guard.push((idx, case));
                }
            });
        }
    });

    let mut keyed = results.into_inner().unwrap_or_else(|e| e.into_inner());
    keyed.sort_by_key(|(idx, _)| *idx);
    let cases: Vec<SuiteCaseResult> = keyed.into_iter().map(|(_, c)| c).collect();

    let passed = cases.iter().filter(|c| c.status == SuiteCaseStatus::Pass).count();
    let failed = cases.iter().filter(|c| c.status == SuiteCaseStatus::Fail).count();
    let flaky = cases.iter().filter(|c| c.status == SuiteCaseStatus::Flaky).count();

    Ok(SuiteRunReport {
        total: cases.len(),
        passed,
        failed,
        flaky,
        duration_ms: suite_start.elapsed().as_millis() as u64,
        cases,
    })
}

/// Run the 5-track neuro-symbolic evaluation harness through the suite runner API.
pub fn run_neuro_symbolic_suite(
    shader_roots: &[PathBuf],
    track_filter: Option<u8>,
) -> Result<crate::neuro_symbolic_tracks::NeuroSymbolicSuiteReport> {
    let roots = if shader_roots.is_empty() {
        crate::neuro_symbolic_tracks::default_shader_roots()
    } else {
        shader_roots.to_vec()
    };
    crate::neuro_symbolic_tracks::run_tracks_with_roots(&roots, track_filter)
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Export a `SuiteRunReport` as valid, XML-escaped JUnit XML.
pub fn export_junit_xml(report: &SuiteRunReport) -> String {
    let total_secs = (report.duration_ms as f64) / 1000.0;
    let mut out = String::new();
    let _ = writeln!(out, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>");
    let _ = writeln!(
        out,
        "<testsuites tests=\"{}\" failures=\"{}\" errors=\"0\" time=\"{:.3}\">",
        report.total, report.failed, total_secs
    );
    let _ = writeln!(
        out,
        "  <testsuite name=\"synth-audit\" tests=\"{}\" failures=\"{}\" skipped=\"0\" time=\"{:.3}\">",
        report.total, report.failed, total_secs
    );

    for case in &report.cases {
        let name = xml_escape(&case.name);
        let classname = xml_escape(&case.file.to_string_lossy());
        let secs = (case.duration_ms as f64) / 1000.0;
        match case.status {
            SuiteCaseStatus::Pass => {
                let _ = writeln!(
                    out,
                    "    <testcase name=\"{name}\" classname=\"{classname}\" time=\"{secs:.3}\" />"
                );
            }
            SuiteCaseStatus::Flaky => {
                let detail = case
                    .error
                    .as_deref()
                    .unwrap_or("passed after retry");
                let escaped_detail = xml_escape(detail);
                let _ = writeln!(
                    out,
                    "    <testcase name=\"{name}\" classname=\"{classname}\" time=\"{secs:.3}\">"
                );
                let _ = writeln!(
                    out,
                    "      <system-out>flaky: passed after {} attempts ({escaped_detail})</system-out>",
                    case.attempts
                );
                let _ = writeln!(out, "    </testcase>");
            }
            SuiteCaseStatus::Fail => {
                let msg = case.error.as_deref().unwrap_or("audit failed");
                let escaped_msg = xml_escape(msg);
                let _ = writeln!(
                    out,
                    "    <testcase name=\"{name}\" classname=\"{classname}\" time=\"{secs:.3}\">"
                );
                let _ = writeln!(
                    out,
                    "      <failure message=\"{escaped_msg}\" type=\"AuditFailure\">{escaped_msg}</failure>"
                );
                let _ = writeln!(out, "    </testcase>");
            }
        }
    }

    let _ = writeln!(out, "  </testsuite>");
    let _ = writeln!(out, "</testsuites>");
    out
}

/// Export a `SuiteRunReport` as valid SARIF 2.1.0 JSON.
pub fn export_sarif_2_1(report: &SuiteRunReport) -> Value {
    let mut results = Vec::new();
    for case in &report.cases {
        let (rule_id, level, default_msg) = match case.status {
            SuiteCaseStatus::Pass => continue,
            SuiteCaseStatus::Fail => ("SA-FAIL", "error", "Audit script failed"),
            SuiteCaseStatus::Flaky => ("SA-FLAKY", "warning", "Audit script passed after retry"),
        };
        let uri = case.file.to_string_lossy().replace('\\', "/");
        let text = case.error.as_deref().unwrap_or(default_msg);
        results.push(json!({
            "ruleId": rule_id,
            "level": level,
            "message": { "text": text },
            "locations": [
                {
                    "physicalLocation": {
                        "artifactLocation": {
                            "uri": uri
                        }
                    }
                }
            ],
            "properties": {
                "caseName": case.name,
                "status": case.status,
                "attempts": case.attempts,
                "duration_ms": case.duration_ms
            }
        }));
    }

    json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [
            {
                "tool": {
                    "driver": {
                        "name": "synth-audit",
                        "version": env!("CARGO_PKG_VERSION"),
                        "rules": [
                            {
                                "id": "SA-FAIL",
                                "name": "AuditScriptFailed",
                                "shortDescription": { "text": "VibeScript audit script failed" },
                                "defaultConfiguration": { "level": "error" }
                            },
                            {
                                "id": "SA-FLAKY",
                                "name": "AuditScriptFlaky",
                                "shortDescription": { "text": "VibeScript audit script passed only after retry" },
                                "defaultConfiguration": { "level": "warning" }
                            }
                        ]
                    }
                },
                "results": results
            }
        ]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_dir(prefix: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("{prefix}_{}_{nanos}", std::process::id()))
    }

    #[test]
    fn shard_slice_partitions_exhaustively_and_disjointly() {
        let items = vec![0, 1, 2, 3, 4, 5, 6];
        let mut combined = Vec::new();
        for i in 0..3 {
            combined.extend(shard_slice(&items, i, 3));
        }
        combined.sort();
        assert_eq!(combined, items);
        assert!(shard_slice(&items, 0, 0).is_empty());
        assert!(shard_slice(&items, 3, 3).is_empty());
    }

    #[test]
    fn discovers_and_runs_vibe_suite_in_parallel() {
        let dir = unique_temp_dir("synth_audit_runner");
        let sub = dir.join("nested");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::create_dir_all(dir.join("target")).unwrap();

        let pass_a = dir.join("a_pass.vibe");
        let fail_b = sub.join("b_fail.vibe");
        let ignored = dir.join("target").join("ignored.vibe");
        let txt = dir.join("notes.txt");

        let pass_src = r#"module pass_case;
requires [capability("capability.invoke")];
let ok = capability.invoke("audit.assert.eq", { label: "one", left: 1, right: 1 });
"#;
        let fail_src = r#"module fail_case;
requires [capability("capability.invoke")];
let bad = capability.invoke("audit.assert.eq", { label: "nope", left: 1, right: 2 });
"#;
        std::fs::write(&pass_a, pass_src).unwrap();
        std::fs::write(&fail_b, fail_src).unwrap();
        std::fs::write(&ignored, pass_src).unwrap();
        std::fs::write(&txt, "ignore me").unwrap();

        let found = discover_vibe_scripts(&dir).unwrap();
        assert_eq!(found.len(), 2);
        assert!(found[0] < found[1]);

        let report = run_vibe_suite(&SuiteRunnerConfig {
            files: found,
            workers: 2,
            shard_index: 0,
            shard_total: 1,
            retries: 1,
            fail_fast: false,
            base_dir: None,
            allow_roots: Vec::new(),
        })
        .unwrap();
        assert_eq!(report.total, 2);
        assert_eq!(report.passed, 1);
        assert_eq!(report.failed, 1);
        assert_eq!(report.flaky, 0);
        assert_eq!(report.cases[0].status, SuiteCaseStatus::Pass);
        assert_eq!(report.cases[0].attempts, 1);
        assert_eq!(report.cases[1].status, SuiteCaseStatus::Fail);
        assert_eq!(report.cases[1].attempts, 2);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn junit_and_sarif_export_escape_and_classify_correctly() {
        let report = SuiteRunReport {
            total: 3,
            passed: 1,
            failed: 1,
            flaky: 1,
            duration_ms: 1520,
            cases: vec![
                SuiteCaseResult {
                    file: PathBuf::from("tests/pass.vibe"),
                    name: "pass_case".into(),
                    status: SuiteCaseStatus::Pass,
                    attempts: 1,
                    duration_ms: 120,
                    error: None,
                },
                SuiteCaseResult {
                    file: PathBuf::from("tests\\flaky.vibe"),
                    name: "flaky_case".into(),
                    status: SuiteCaseStatus::Flaky,
                    attempts: 2,
                    duration_ms: 400,
                    error: Some("transient <timeout> & \"retry\"".into()),
                },
                SuiteCaseResult {
                    file: PathBuf::from("tests/fail.vibe"),
                    name: "fail_\"case\" <1>".into(),
                    status: SuiteCaseStatus::Fail,
                    attempts: 3,
                    duration_ms: 1000,
                    error: Some("expected <a> == <b> & 'ok'".into()),
                },
            ],
        };

        let xml = export_junit_xml(&report);
        assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
        assert!(xml.contains("tests=\"3\" failures=\"1\""));
        assert!(xml.contains("&lt;a&gt; == &lt;b&gt; &amp; &apos;ok&apos;"));
        assert!(xml.contains("fail_&quot;case&quot; &lt;1&gt;"));
        assert!(xml.contains("<system-out>flaky: passed after 2 attempts"));

        let sarif = export_sarif_2_1(&report);
        assert_eq!(sarif["version"], "2.1.0");
        assert_eq!(sarif["runs"][0]["tool"]["driver"]["name"], "synth-audit");
        let results = sarif["runs"][0]["results"].as_array().unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0]["ruleId"], "SA-FLAKY");
        assert_eq!(results[0]["level"], "warning");
        assert_eq!(
            results[0]["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
            "tests/flaky.vibe"
        );
        assert_eq!(results[1]["ruleId"], "SA-FAIL");
        assert_eq!(results[1]["level"], "error");
    }
}
