// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Unified CLI and non-printing library dispatcher for `synth-audit`, `synth audit ...`,
//! and MCP `synth_audit_*` handlers (zero `println!` on library/MCP paths).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use serde_json::{json, Value};

use crate::browser::{
    analyze_png, assert_real_rendered_scene, check_fail_fast, clear_gpu_cache, diff_png_ratio,
    inspect_path, sha256_hex, Browser, ContextOptions, DevicePreset, FailFastPolicy, GpuProfile,
    LaunchOptions, SceneThresholds, ScreenshotOptions, SelectorState, StaticFileServer,
    StaticServerOptions, Viewport, WaitForSelectorOptions,
};
use crate::codebase;
use crate::conformance::{run_conformance, ConformancePack};
use crate::vibe_host::{AuditStepRecord, AUDIT_CAPABILITIES};
use crate::vibe_runner::{
    ensure_passed, receipt_to_turtle, receipt_to_yaml_ld_q42, run_vibe_audit_file, AuditReceipt,
    HUMAN_REVIEW_PENDING,
};

#[derive(Parser)]
#[command(
    name = "synth-audit",
    version,
    about = "General-purpose, JavaScript-free, VibeScript-driven audit & pure-CDP browser tool"
)]
pub struct Cli {
    #[command(subcommand)]
    pub cmd: Cmd,
}

#[derive(Subcommand)]
pub enum Cmd {
    /// Execute a JavaScript-free VibeScript (`.vibe`) audit script.
    Vibe {
        script: PathBuf,
        #[arg(long)]
        base_dir: Option<PathBuf>,
        #[arg(long = "allow-root")]
        allow_roots: Vec<PathBuf>,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        rdf: Option<PathBuf>,
        #[arg(long)]
        yaml: Option<PathBuf>,
    },
    /// Run a pure-CDP browser check (zero JavaScript evaluation).
    Check {
        url: String,
        #[arg(long, default_value = "webgl2")]
        backend: String,
        #[arg(long)]
        headed: bool,
        #[arg(long)]
        viewport: Option<String>,
        #[arg(long)]
        mobile: bool,
        #[arg(long)]
        wait_selector: Option<String>,
        #[arg(long)]
        wait_attr: Option<String>,
        #[arg(long, default_value_t = 0)]
        wait_ms: u64,
        #[arg(long)]
        screenshot: Option<PathBuf>,
        #[arg(long)]
        assert_scene: bool,
        #[arg(long)]
        strict_hardware: bool,
        #[arg(long)]
        zero_egress: bool,
        #[arg(long)]
        fail_fast: bool,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        rdf: Option<PathBuf>,
        #[arg(long)]
        yaml: Option<PathBuf>,
    },
    /// Pure-Rust streaming ecosystem preflight (.10d v2, .hmc QBDL/ZIP, .q42, .ktx2, .m64, .emf, .p64, .qac, .qap, .qar, .vibe, yaml-ld-q42, hygiene).
    Preflight {
        target: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Run the 4-stage fail-closed ShEx + N3Logic + SHACL conformance pipeline.
    Conform {
        target: PathBuf,
        #[arg(long, default_value = "all")]
        shapes: String,
        #[arg(long)]
        json: bool,
    },
    /// Run a directory of `.vibe` audit suites in parallel with sharding, retries, JUnit, and SARIF export.
    Run {
        root: PathBuf,
        #[arg(long)]
        base_dir: Option<PathBuf>,
        #[arg(long = "allow-root")]
        allow_roots: Vec<PathBuf>,
        #[arg(long, default_value_t = 4)]
        workers: usize,
        #[arg(long, default_value_t = 0)]
        shard_index: usize,
        #[arg(long, default_value_t = 1)]
        shard_total: usize,
        #[arg(long, default_value_t = 0)]
        retries: usize,
        #[arg(long)]
        fail_fast: bool,
        #[arg(long)]
        junit: Option<PathBuf>,
        #[arg(long)]
        sarif: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// List available multi-runtime `AuditDriver` backends.
    Drivers {
        #[arg(long)]
        json: bool,
    },
    /// Generate a multi-threaded Diagnostic Imaging Package (8-view + multi-AOV + parallel triage + light-box PNG).
    ImagePack {
        target: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 512)]
        res: u32,
        #[arg(long, default_value = "beauty,albedo,normal")]
        aovs: String,
        #[arg(long)]
        slices: bool,
        #[arg(long, default_value_t = 4)]
        workers: usize,
        #[arg(long, default_value = "HumanPhotopicD65")]
        standpoint: String,
        #[arg(long, default_value = "VIS_ONLY")]
        epistemic_class: String,
        #[arg(long)]
        json: bool,
    },
    /// Run a static/WASM-pinned QualiaPortal PBR/SSAO/HDR capability probe.
    ProbePortal {
        #[arg(long)]
        portal_js: PathBuf,
        #[arg(long)]
        wasm: Option<PathBuf>,
        #[arg(long = "loader")]
        loaders: Vec<PathBuf>,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Compute pixel-diff ratio between two PNG files.
    Diff {
        before: PathBuf,
        after: PathBuf,
        #[arg(long, default_value_t = 6)]
        threshold: u16,
        #[arg(long)]
        min_diff: Option<f64>,
        #[arg(long)]
        json: bool,
    },
    /// Inspect PNG statistics (luma, entropy, RGB diversity, alpha, sky R/B ratio).
    Inspect {
        image: PathBuf,
        #[arg(long)]
        assert_scene: bool,
        #[arg(long)]
        json: bool,
    },
    /// Start built-in HTTP/1.1 static server with 206 Range and optional COEP/COOP/CORP.
    Serve {
        root: PathBuf,
        #[arg(long, default_value_t = 8080)]
        port: u16,
        #[arg(long)]
        coep: bool,
    },
    /// List all VibeScript audit capabilities.
    Capabilities {
        #[arg(long)]
        json: bool,
    },
    /// Run the 5-track neuro-symbolic benchmark harness (SOL, conservation, RLVR, .p64, authoring).
    NeuroSymbolic {
        /// Optional single track selector (`1..=5`). Runs all 5 tracks when omitted.
        #[arg(long)]
        track: Option<u8>,
        /// Additional directories scanned for `.wgsl`/`.wesl` raymarch step caps.
        #[arg(long = "shader-root")]
        shader_roots: Vec<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Clear persistent Chromium GPU shader cache (~/.cache/synth-audit-gpu).
    CacheClear,
    /// Codebase RDF/tree-sitter auditing commands.
    Codebase {
        #[command(subcommand)]
        cmd: CodebaseCmd,
    },
}

#[derive(Subcommand)]
pub enum CodebaseCmd {
    Inventory {
        root: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    Scan {
        root: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        all: bool,
        #[arg(long)]
        dir: Option<String>,
        #[arg(long)]
        lang: Option<String>,
        #[arg(long)]
        max: Option<usize>,
    },
    Status {
        root: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    Resolve {
        root: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    Compare {
        reference: PathBuf,
        target: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    Docs {
        root: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    Exposure {
        #[arg(long = "provider", required = true)]
        providers: Vec<PathBuf>,
        #[arg(long = "synth-surface")]
        synth_surfaces: Vec<PathBuf>,
        #[arg(long = "poet-surface")]
        poet_surfaces: Vec<PathBuf>,
        #[arg(long = "study-doc")]
        study_docs: Vec<PathBuf>,
        #[arg(long)]
        out: PathBuf,
    },
}

fn parse_viewport(spec: &str) -> Result<Viewport> {
    let (w, h) = spec
        .split_once(['x', 'X'])
        .with_context(|| format!("invalid viewport '{spec}' (expected WxH)"))?;
    Ok(Viewport {
        width: w.trim().parse()?,
        height: h.trim().parse()?,
    })
}

fn write_receipt(
    receipt: &AuditReceipt,
    out: Option<PathBuf>,
    rdf: Option<PathBuf>,
    yaml: Option<PathBuf>,
) -> Result<Vec<PathBuf>> {
    let mut written = Vec::new();
    if let Some(p) = out {
        if let Some(parent) = p.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        std::fs::write(&p, serde_json::to_string_pretty(receipt)?)?;
        written.push(p);
    }
    if let Some(p) = rdf {
        if let Some(parent) = p.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        std::fs::write(&p, receipt_to_turtle(receipt))?;
        written.push(p);
    }
    if let Some(p) = yaml {
        if let Some(parent) = p.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        std::fs::write(&p, receipt_to_yaml_ld_q42(receipt))?;
        written.push(p);
    }
    Ok(written)
}

/// Non-printing structured dispatcher safe for MCP stdio JSON-RPC handlers.
pub fn execute_cli_args(args: &[String]) -> Result<Value, String> {
    let mut full = vec!["synth-audit".to_string()];
    full.extend(args.iter().cloned());
    let cli = Cli::try_parse_from(full).map_err(|e| e.to_string())?;
    if matches!(cli.cmd, Cmd::Serve { .. }) {
        return Err("Cmd::Serve is an interactive foreground server and cannot run via execute_cli_args".into());
    }
    execute_cli(cli).map(|(val, _)| val).map_err(|e| e.to_string())
}

/// Execute a parsed CLI command without printing anything to stdout.
/// Returns `(structured_json, written_paths)`.
pub fn execute_cli(cli: Cli) -> Result<(Value, Vec<PathBuf>)> {
    match cli.cmd {
        Cmd::Vibe {
            script,
            base_dir,
            allow_roots,
            out,
            rdf,
            yaml,
        } => {
            let receipt = if base_dir.is_some() || !allow_roots.is_empty() {
                let src = std::fs::read_to_string(&script)
                    .with_context(|| format!("failed to read VibeScript {}", script.display()))?;
                let name = script
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("audit");
                let script_parent = script
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .map(PathBuf::from);
                let run_base = base_dir
                    .clone()
                    .or_else(|| script_parent.clone())
                    .unwrap_or_else(|| PathBuf::from("."));
                let mut roots = vec![run_base.clone()];
                if let Some(parent) = script_parent {
                    if !roots.contains(&parent) {
                        roots.push(parent);
                    }
                }
                for extra in allow_roots {
                    if !roots.contains(&extra) {
                        roots.push(extra);
                    }
                }
                let cfg = crate::vibe_host::AuditHostConfig {
                    allowed_roots: roots,
                    ..Default::default()
                };
                crate::vibe_runner::run_vibe_audit_with_config(&src, name, &run_base, cfg)?
            } else {
                run_vibe_audit_file(&script)?
            };
            let written = write_receipt(&receipt, out, rdf, yaml)?;
            ensure_passed(&receipt)?;
            Ok((serde_json::to_value(&receipt)?, written))
        }
        Cmd::Check {
            url,
            backend,
            headed,
            viewport,
            mobile,
            wait_selector,
            wait_attr,
            wait_ms,
            screenshot,
            assert_scene,
            strict_hardware,
            zero_egress,
            fail_fast,
            out,
            rdf,
            yaml,
        } => {
            let gpu = GpuProfile::from_name(&backend)?;
            let browser = Browser::launch(
                LaunchOptions::default()
                    .with_gpu_profile(gpu)
                    .with_headless(!headed),
            )?;
            let mut ctx_opts: ContextOptions = if mobile {
                DevicePreset::mobile_pixel8()
            } else {
                DevicePreset::desktop_1440x900()
            };
            if let Some(vp) = viewport {
                ctx_opts.viewport = Some(parse_viewport(&vp)?);
            }
            let ctx = browser.new_context(ctx_opts)?;
            let page = ctx.new_page()?;
            let policy = if zero_egress {
                FailFastPolicy::strict_with_origin(&url)
            } else {
                FailFastPolicy::default()
            };
            if fail_fast {
                page.set_fail_fast(Some(policy.clone()));
            }

            let mut steps = Vec::new();
            let mut assertions = 0usize;
            let mut passed = true;

            page.goto(&url)?;
            steps.push(AuditStepRecord {
                index: 0,
                capability: "audit.browser.goto".into(),
                passed: true,
                detail: json!({ "url": url }),
            });

            if let Some(sel) = wait_selector {
                page.wait_for_selector(
                    &sel,
                    WaitForSelectorOptions {
                        state: SelectorState::Visible,
                        timeout: Some(Duration::from_secs(30)),
                    },
                )?;
                steps.push(AuditStepRecord {
                    index: steps.len(),
                    capability: "audit.browser.wait_selector".into(),
                    passed: true,
                    detail: json!({ "selector": sel }),
                });
            }
            if let Some(spec) = wait_attr {
                let (sel, rest) = spec
                    .split_once(':')
                    .context("--wait-attr expects SEL:ATTR or SEL:ATTR=VAL")?;
                let (attr, exp) = rest
                    .split_once('=')
                    .map(|(a, v)| (a, Some(v)))
                    .unwrap_or((rest, None));
                page.wait_for_attribute(sel, attr, exp, Duration::from_secs(30))?;
                steps.push(AuditStepRecord {
                    index: steps.len(),
                    capability: "audit.browser.wait_attribute".into(),
                    passed: true,
                    detail: json!({ "selector": sel, "attribute": attr, "expected": exp }),
                });
            }
            if wait_ms > 0 {
                page.wait_for_timeout(Duration::from_millis(wait_ms));
            }
            if strict_hardware {
                let gpu_rep = page.probe_system_gpu()?;
                if gpu_rep.software_rasterizer {
                    passed = false;
                } else {
                    assertions += 1;
                }
                steps.push(AuditStepRecord {
                    index: steps.len(),
                    capability: "audit.browser.system_gpu".into(),
                    passed: !gpu_rep.software_rasterizer,
                    detail: serde_json::to_value(gpu_rep)?,
                });
            }
            if screenshot.is_some() || assert_scene {
                let bytes = page.screenshot(ScreenshotOptions {
                    path: screenshot.clone(),
                    full_page: false,
                    clip: None,
                })?;
                let stats = analyze_png(&bytes)?;
                let sha = sha256_hex(&bytes);
                if assert_scene {
                    let ok = assert_real_rendered_scene("check", &stats, &SceneThresholds::default())
                        .is_ok();
                    if ok {
                        assertions += 1;
                    } else {
                        passed = false;
                    }
                    steps.push(AuditStepRecord {
                        index: steps.len(),
                        capability: "audit.browser.assert_scene".into(),
                        passed: ok,
                        detail: json!({ "sha256": sha, "stats": stats }),
                    });
                } else {
                    steps.push(AuditStepRecord {
                        index: steps.len(),
                        capability: "audit.browser.screenshot".into(),
                        passed: true,
                        detail: json!({ "sha256": sha, "stats": stats }),
                    });
                }
            }
            let ce = page.telemetry().console_errors();
            let cw = page.telemetry().console_warnings();
            let pe = page.telemetry().page_errors();
            let he = page.telemetry().http_errors(400);
            let fr = page.telemetry().failed_requests();
            let ext = if zero_egress {
                page.telemetry().external_requests(&url)
            } else {
                Vec::new()
            };
            if !ce.is_empty()
                || !pe.is_empty()
                || !he.is_empty()
                || !fr.is_empty()
                || (zero_egress && !ext.is_empty())
            {
                passed = false;
            } else {
                assertions += 1;
            }
            let failure = if !passed {
                check_fail_fast(page.telemetry(), &policy)
            } else {
                None
            };
            let now = time::OffsetDateTime::now_utc()
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap_or_else(|_| "1970-01-01T00:00:00Z".into());
            let receipt = AuditReceipt {
                schema: "synth.audit-receipt/v1".into(),
                name: format!("check-{url}"),
                generated_at: now,
                human_review_status: HUMAN_REVIEW_PENDING.into(),
                passed,
                assertions_passed: assertions,
                steps,
                soft_checks: Vec::new(),
                result: json!({
                    "console_errors": ce.len(),
                    "console_warnings": cw.len(),
                    "page_errors": pe.len(),
                    "http_errors": he.len(),
                    "failed_requests": fr.len(),
                    "external_requests": ext.len()
                }),
                structured_failure: failure,
            };
            let _ = page.close();
            let _ = ctx.close();
            let _ = browser.close();
            let written = write_receipt(&receipt, out, rdf, yaml)?;
            ensure_passed(&receipt)?;
            Ok((serde_json::to_value(&receipt)?, written))
        }
        Cmd::Preflight { target, .. } => {
            let (valid, report) = inspect_path(&target)?;
            if !valid {
                bail!("preflight failed for {}: {report}", target.display());
            }
            Ok((report, Vec::new()))
        }
        Cmd::Conform { target, shapes, .. } => {
            let pack = ConformancePack::from_name(&shapes)?;
            let rep = run_conformance(&target, pack)?;
            let val = serde_json::to_value(&rep)?;
            if !rep.conforms {
                bail!("conformance failed for {}: {val}", target.display());
            }
            Ok((val, Vec::new()))
        }
        Cmd::Run {
            root,
            base_dir,
            allow_roots,
            workers,
            shard_index,
            shard_total,
            retries,
            fail_fast,
            junit,
            sarif,
            ..
        } => {
            let files = crate::runner::discover_vibe_scripts(&root)?;
            let rep = crate::runner::run_vibe_suite(&crate::runner::SuiteRunnerConfig {
                files,
                workers,
                shard_index,
                shard_total,
                retries,
                fail_fast,
                base_dir,
                allow_roots,
            })?;
            let mut written = Vec::new();
            if let Some(p) = junit {
                std::fs::write(&p, crate::runner::export_junit_xml(&rep))?;
                written.push(p);
            }
            if let Some(p) = sarif {
                std::fs::write(&p, serde_json::to_string_pretty(&crate::runner::export_sarif_2_1(&rep))?)?;
                written.push(p);
            }
            let val = serde_json::to_value(&rep)?;
            if rep.failed > 0 {
                bail!("suite run had {} failed case(s): {val}", rep.failed);
            }
            Ok((val, written))
        }
        Cmd::Drivers { .. } => {
            let drivers = crate::driver::list_driver_catalog();
            Ok((json!({ "count": drivers.len(), "drivers": drivers }), Vec::new()))
        }
        Cmd::ImagePack {
            target,
            out,
            res,
            aovs,
            slices,
            workers,
            standpoint,
            epistemic_class,
            ..
        } => {
            let mut modalities = Vec::new();
            for part in aovs.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                modalities.push(crate::imaging::AovModality::from_name(part)?);
            }
            if modalities.is_empty() {
                modalities = crate::imaging::AovModality::default_triage().to_vec();
            }
            let cfg = crate::imaging::DiagnosticImagingConfig {
                resolution: res,
                modalities,
                slices,
                workers,
                emf_standpoint: standpoint,
                emf_epistemic_class: epistemic_class,
                ..Default::default()
            };
            let receipt = if target.is_dir() {
                crate::imaging::triage_png_directory(&target, &out, &cfg)?
            } else {
                crate::imaging::capture_10d_imaging_pack(&target, &out, &cfg)?
            };
            let val = serde_json::to_value(&receipt)?;
            let mut written = vec![out.join("diagnostic-imaging-receipt.json")];
            if let Some(lb) = &receipt.lightbox_path {
                written.push(PathBuf::from(lb));
            }
            if let Some(yp) = &receipt.yaml_path {
                written.push(PathBuf::from(yp));
            }
            if !receipt.triage_passed {
                bail!(
                    "diagnostic imaging triage flagged defects for {}: {:?}",
                    target.display(),
                    receipt.defects
                );
            }
            Ok((val, written))
        }
        Cmd::ProbePortal {
            portal_js,
            wasm,
            loaders,
            out,
            ..
        } => {
            let receipt = crate::portal_probe::run_static_portal_probe(
                &portal_js,
                wasm.as_deref(),
                &loaders,
            )?;
            let val = serde_json::to_value(&receipt)?;
            let mut written = Vec::new();
            if let Some(p) = out {
                if let Some(parent) = p.parent() {
                    if !parent.as_os_str().is_empty() {
                        std::fs::create_dir_all(parent)?;
                    }
                }
                std::fs::write(&p, serde_json::to_string_pretty(&val)?)?;
                written.push(p);
            }
            if !receipt.passed {
                bail!("portal PBR probe failed: {:?}", receipt.violations);
            }
            Ok((val, written))
        }
        Cmd::Diff {
            before,
            after,
            threshold,
            min_diff,
            ..
        } => {
            let a = std::fs::read(&before)?;
            let b = std::fs::read(&after)?;
            let ratio = diff_png_ratio(&a, &b, threshold)?;
            let ok = min_diff.map(|m| ratio >= m).unwrap_or(true);
            let out = json!({ "diff_ratio": ratio, "threshold": threshold, "passed": ok });
            if !ok {
                bail!("diff_ratio {ratio} < min_diff {}", min_diff.unwrap_or(0.0));
            }
            Ok((out, Vec::new()))
        }
        Cmd::Inspect {
            image,
            assert_scene,
            ..
        } => {
            let bytes = std::fs::read(&image)?;
            let stats = analyze_png(&bytes)?;
            let scene_res = if assert_scene {
                assert_real_rendered_scene(
                    &image.display().to_string(),
                    &stats,
                    &SceneThresholds::default(),
                )
            } else {
                Ok(())
            };
            let out = json!({
                "sha256": sha256_hex(&bytes),
                "stats": stats,
                "scene_valid": scene_res.is_ok(),
            });
            scene_res?;
            Ok((out, Vec::new()))
        }
        Cmd::Serve { .. } => {
            bail!("Cmd::Serve must be invoked through run(), not execute_cli()")
        }
        Cmd::Capabilities { .. } => {
            let list: Vec<_> = AUDIT_CAPABILITIES
                .iter()
                .map(|(id, d)| json!({ "id": id, "description": d }))
                .collect();
            Ok((json!({ "count": list.len(), "capabilities": list }), Vec::new()))
        }
        Cmd::NeuroSymbolic {
            track,
            shader_roots,
            ..
        } => {
            let rep = crate::runner::run_neuro_symbolic_suite(&shader_roots, track)?;
            let val = serde_json::to_value(&rep)?;
            if !rep.passed {
                bail!(
                    "neuro-symbolic harness failed ({}/{} tracks passed): {val}",
                    rep.tracks_passed,
                    rep.tracks_total
                );
            }
            Ok((val, Vec::new()))
        }
        Cmd::CacheClear => {
            let dir = clear_gpu_cache(None)?;
            Ok((json!({ "cleared": true, "path": dir.display().to_string() }), Vec::new()))
        }
        Cmd::Codebase { cmd } => match cmd {
            CodebaseCmd::Inventory { root, out } => {
                let out = out.unwrap_or_else(|| root.join(".audit"));
                let mp = out.join("manifest.ttl");
                let prior = codebase::load_manifest(&mp)?;
                let m = codebase::build_inventory(&root, &prior)?;
                codebase::write_manifest(&m, &mp)?;
                Ok((
                    json!({
                        "action": "inventory",
                        "dirs": m.dirs.len(),
                        "files": m.files.len(),
                        "manifest": mp.display().to_string(),
                    }),
                    vec![mp],
                ))
            }
            CodebaseCmd::Scan {
                root,
                out,
                all,
                dir,
                lang,
                max,
            } => {
                let out = out.unwrap_or_else(|| root.join(".audit"));
                let mp = out.join("manifest.ttl");
                let mut m = codebase::load_manifest(&mp)?;
                if m.files.is_empty() && !mp.exists() {
                    m = codebase::build_inventory(&root, &m)?;
                }
                let domains = codebase::load_domains_or_default(None)?;
                let lib_name = m.root_name.clone();
                let rep = codebase::scan_files(
                    &root,
                    &out,
                    &mut m,
                    &codebase::ScanFilter {
                        all,
                        dir,
                        lang,
                        max_files: max,
                    },
                    &domains,
                    &lib_name,
                )?;
                codebase::write_manifest(&m, &mp)?;
                Ok((
                    json!({
                        "action": "scan",
                        "selected": rep.selected,
                        "processed": rep.processed,
                        "failed": rep.failed,
                        "skipped": rep.skipped,
                        "manifest": mp.display().to_string(),
                    }),
                    vec![mp],
                ))
            }
            CodebaseCmd::Status { root, out } => {
                let out = out.unwrap_or_else(|| root.join(".audit"));
                let m = codebase::load_manifest(&out.join("manifest.ttl"))?;
                let mut counts: BTreeMap<String, usize> = BTreeMap::new();
                for f in m.files.values() {
                    *counts.entry(f.status.to_string()).or_insert(0) += 1;
                }
                Ok((
                    json!({
                        "action": "status",
                        "total": m.files.len(),
                        "counts": counts,
                    }),
                    Vec::new(),
                ))
            }
            CodebaseCmd::Resolve { root, out } => {
                let out = out.unwrap_or_else(|| root.join(".audit"));
                let m = codebase::load_manifest(&out.join("manifest.ttl"))?;
                let stats = codebase::resolve::write_resolved(&root, &out, &m)?;
                Ok((
                    json!({
                        "action": "resolve",
                        "resolved_sites": stats.resolved_sites,
                        "total_sites": stats.total_sites,
                        "edges": stats.edges,
                    }),
                    Vec::new(),
                ))
            }
            CodebaseCmd::Compare {
                reference,
                target,
                out,
            } => {
                let out = out.unwrap_or_else(|| target.join(".audit").join("compare"));
                std::fs::create_dir_all(&out)?;
                let rep = codebase::compare(
                    codebase::collect_functions(&reference)?,
                    codebase::collect_functions(&target)?,
                );
                let paths = vec![
                    out.join("compare.ttl"),
                    out.join("gaps.ttl"),
                    out.join("gaps.n3"),
                    out.join("gaps.sparql"),
                ];
                std::fs::write(
                    &paths[0],
                    codebase::compare_turtle(&rep.ref_lib, &rep.target_lib),
                )?;
                std::fs::write(&paths[1], codebase::gaps_turtle(&rep))?;
                std::fs::write(&paths[2], codebase::gaps_n3())?;
                std::fs::write(
                    &paths[3],
                    codebase::gaps_sparql(&rep.ref_lib.name, &rep.target_lib.name),
                )?;
                Ok((
                    json!({
                        "action": "compare",
                        "covered": rep.covered,
                        "missing": rep.missing.len(),
                        "arity_mismatches": rep.arity_mismatches.len(),
                        "extra": rep.extra.len(),
                        "out": out.display().to_string(),
                    }),
                    paths,
                ))
            }
            CodebaseCmd::Docs { root, out } => {
                let out = out.unwrap_or_else(|| root.join("audit-docs"));
                let domains = codebase::load_domains_or_default(None)?;
                let written = codebase::docs::generate_docs(&root, &out, &domains)?;
                Ok((
                    json!({
                        "action": "docs",
                        "written": written.len(),
                        "out": out.display().to_string(),
                    }),
                    written,
                ))
            }
            CodebaseCmd::Exposure {
                providers,
                synth_surfaces,
                poet_surfaces,
                study_docs,
                out,
            } => {
                let rep = codebase::run_exposure_audit(&codebase::ExposureConfig {
                    providers,
                    synth_surfaces,
                    poet_surfaces,
                    study_docs,
                    out_dir: out.clone(),
                })?;
                Ok((
                    json!({
                        "action": "exposure",
                        "total_files_scanned": rep.total_files_scanned,
                        "total_pub_fns": rep.total_pub_fns,
                        "bucket_counts": rep.bucket_counts,
                        "out": out.display().to_string(),
                    }),
                    Vec::new(),
                ))
            }
        },
    }
}

/// Entrypoint invoked by `synth audit <args...>` and multicall `synth-audit`.
pub fn run_cli_args(args: &[String]) -> Result<(), String> {
    let mut full = vec!["synth-audit".to_string()];
    full.extend(args.iter().cloned());
    let cli = match Cli::try_parse_from(full) {
        Ok(cli) => cli,
        Err(err)
            if matches!(
                err.kind(),
                clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion
            ) =>
        {
            err.print().map_err(|e| e.to_string())?;
            return Ok(());
        }
        Err(err) => return Err(err.to_string()),
    };
    run(cli).map_err(|e| e.to_string())
}

/// Interactive CLI runner (the ONLY function in `synth-audit` allowed to `println!`).
pub fn run(cli: Cli) -> Result<()> {
    if let Cmd::Serve { root, port, coep } = cli.cmd {
        let srv = StaticFileServer::start(
            &root,
            StaticServerOptions {
                port,
                coep_coop_corp: coep,
                ..Default::default()
            },
        )?;
        println!(
            "serving {} at {} (coep={})",
            root.display(),
            srv.base_url(),
            coep
        );
        loop {
            std::thread::sleep(Duration::from_secs(3600));
        }
    }

    let as_json = matches!(
        &cli.cmd,
        Cmd::Preflight { json: true, .. }
            | Cmd::Conform { json: true, .. }
            | Cmd::Run { json: true, .. }
            | Cmd::Drivers { json: true }
            | Cmd::Diff { json: true, .. }
            | Cmd::Inspect { json: true, .. }
            | Cmd::Capabilities { json: true }
            | Cmd::NeuroSymbolic { json: true, .. }
    );
    let is_caps_text = matches!(&cli.cmd, Cmd::Capabilities { json: false });
    let is_ns_table = matches!(&cli.cmd, Cmd::NeuroSymbolic { json: false, .. });
    let (val, written) = execute_cli(cli)?;
    for p in written {
        if !as_json {
            println!("wrote {}", p.display());
        }
    }
    if as_json {
        println!("{}", serde_json::to_string_pretty(&val)?);
    } else if is_caps_text {
        for (id, d) in AUDIT_CAPABILITIES {
            println!("{id:<36} {d}");
        }
    } else if is_ns_table {
        let rep: crate::neuro_symbolic_tracks::NeuroSymbolicSuiteReport =
            serde_json::from_value(val)?;
        print!("{}", crate::neuro_symbolic_tracks::format_suite_table(&rep));
    } else {
        println!("{}", serde_json::to_string_pretty(&val)?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn execute_cli_args_returns_structured_json_without_stdout() {
        let caps = execute_cli_args(&["capabilities".into(), "--json".into()]).unwrap();
        assert!(caps["count"].as_u64().unwrap_or(0) >= 80);

        let dir = std::env::temp_dir().join(format!("synth-audit-cli-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/lib.rs"), "pub fn hello() -> i32 { 1 }\n").unwrap();

        let root_s = dir.to_string_lossy().to_string();
        let inv = execute_cli_args(&["codebase".into(), "inventory".into(), root_s.clone()]).unwrap();
        assert_eq!(inv["action"], "inventory");
        assert!(inv["files"].as_u64().unwrap_or(0) >= 1);

        let st = execute_cli_args(&["codebase".into(), "status".into(), root_s.clone()]).unwrap();
        assert_eq!(st["action"], "status");
        assert!(st["counts"].is_object());

        let res = execute_cli_args(&["codebase".into(), "resolve".into(), root_s]).unwrap();
        assert_eq!(res["action"], "resolve");

        assert!(execute_cli_args(&["serve".into(), dir.to_string_lossy().into()]).is_err());
        assert!(execute_cli_args(&["unknown-subcommand".into()]).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn execute_cli_args_runs_neuro_symbolic_tracks() {
        let all = execute_cli_args(&["neuro-symbolic".into(), "--json".into()]).unwrap();
        assert_eq!(all["schema"], "synth.neuro-symbolic-tracks/v1");
        assert_eq!(all["tracks_total"], 5);
        assert_eq!(all["passed"], true);

        let one = execute_cli_args(&[
            "neuro-symbolic".into(),
            "--track".into(),
            "1".into(),
            "--json".into(),
        ])
        .unwrap();
        assert_eq!(one["tracks_total"], 1);
        assert_eq!(one["tracks"][0]["track_id"], 1);

        assert!(execute_cli_args(&[
            "neuro-symbolic".into(),
            "--track".into(),
            "9".into(),
            "--json".into(),
        ])
        .is_err());
    }
}
