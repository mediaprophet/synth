// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! `synth-audit` — General-purpose, JavaScript-free, VibeScript-driven codebase,
//! container preflight, and pure-CDP browser verification suite.

pub mod browser;
pub mod cli;
pub mod codebase;
pub mod conformance;
pub mod driver;
pub mod imaging;
pub mod neuro_symbolic_tracks;
pub mod portal_probe;
pub mod rdf;
pub mod runner;
pub mod telemetry_contract;
pub mod vibe_host;
pub mod vibe_runner;

pub use browser::{
    analyze_png, assert_real_rendered_scene, diff_png_ratio, inspect_10d_bytes, inspect_10d_file,
    inspect_hmc_bytes, inspect_hmc_file, inspect_ktx2_bytes, inspect_path, inspect_q42_bytes,
    inspect_q42_file, scan_hygiene, BinarySnapshot, Browser, BrowserContext, ContextOptions,
    DevicePreset, FailFastPolicy, GpuProfile, LaunchOptions, Page, StaticFileServer,
    StaticServerOptions, StructuredFailure, Viewport,
};
pub use conformance::{
    run_conformance, run_receipt_conformance, ConformancePack, ConformanceReport, ForensicDefect,
};
pub use driver::{list_driver_catalog, AuditDriver, DriverCapabilities, DriverInfo, DriverKind};
pub use neuro_symbolic_tracks::{
    format_suite_table, run_all_tracks, run_single_track, run_tracks_with_roots, MetricEntry,
    NeuroSymbolicSuiteReport, TrackReport, TrackStatus, NEURO_SYMBOLIC_TRACKS_SCHEMA,
};
pub use runner::{
    discover_vibe_scripts, export_junit_xml, export_sarif_2_1, run_neuro_symbolic_suite,
    run_vibe_suite, SuiteCaseResult, SuiteCaseStatus, SuiteRunReport, SuiteRunnerConfig,
};
pub use telemetry_contract::{
    FrameTimingHistogram, GpuNegotiationInfo, RenderSceneCounters, TelemetryGatePolicy,
    WebizenAuditTelemetry, TELEMETRY_CONTRACT_SCHEMA,
};
pub use vibe_host::{AuditStepRecord, AuditVibeHost, AUDIT_CAPABILITIES};
pub use vibe_runner::{
    ensure_passed, receipt_to_turtle, receipt_to_yaml_ld_q42, run_vibe_audit, run_vibe_audit_file,
    AuditReceipt, HUMAN_REVIEW_PENDING,
};
