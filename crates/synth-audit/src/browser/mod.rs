// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Pure-CDP, JavaScript-free browser automation, visual diff, Range/COEP server,
//! and ecosystem container/hygiene preflight suite.

pub mod browser;
pub mod cdp;
pub mod diagnostics;
pub mod dom;
pub mod http;
pub mod input;
pub mod launcher;
pub mod locator;
pub mod page;
pub mod pool;
pub mod preflight;
pub mod probes;
pub mod route;
pub mod server;
pub mod telemetry;
pub mod trace;
pub mod visual;

pub use browser::{Browser, BrowserContext, ContextOptions, DevicePreset, Viewport};
pub use cdp::{CdpConnection, CdpError, CdpEvent};
pub use diagnostics::{
    check_fail_fast, enforce_fail_fast, infer_boot_phase, BootPhase, FailFastPolicy,
    StructuredFailure,
};
pub use dom::{
    aria_snapshot, diff_aria_snapshots, format_ax_tree_snapshot, is_point_occluded, BoundingBox,
};
pub use http::{HttpClient, HttpRequestOptions, HttpResponse};
pub use input::{key_descriptor, parse_chord, KeyDescriptor, Keyboard, Mouse, MouseButton, Touchscreen};
pub use launcher::{
    clear_gpu_cache, default_gpu_cache_root, launch_args_for_profile, resolve_chrome_executable,
    wipe_web_state_keep_gpu_shaders, BrowserChannel, GpuProfile, LaunchOptions,
};
pub use locator::{boxes_stable, ClickOptions, Locator, LocatorQuery, SelectOption};
pub use page::{GotoOptions, Page, ScreenshotOptions, SelectorState, WaitForSelectorOptions, WaitUntil};
pub use preflight::{
    compute_zeroed_field_crc32c, crc32c, crc32c_file_zeroed, crc32c_update, digest_hex,
    infer_is_static_asset, inspect_10d_bytes, inspect_10d_file, inspect_hmc_bytes,
    inspect_hmc_file, inspect_ktx2_bytes, inspect_path, inspect_q42_bytes, inspect_q42_file,
    scan_hygiene, BinarySnapshot, Container10dReport, FormatReport, HmcReport, HygieneFinding,
    Ktx2Report, Q42Report, PROLOG_SENTINEL_MAX_BYTES,
};
pub use probes::{is_software_adapter, HudOverlapPair, HudOverlapReport, PerformanceMetricsReport, SystemGpuReport};
pub use route::{glob_match, RouteAction, RouteMatcher, RouteRequest, RouteTable};
pub use server::{
    parse_byte_range, probe_http_ok, reserve_ephemeral_port, wait_for_http_ready, ManagedServer,
    StaticFileServer, StaticServerOptions,
};
pub use telemetry::{
    is_external_url, ConsoleMessage, DownloadRecord, DownloadTracker, DownloadedFile,
    FailedRequest, NetworkRequest, NetworkResponse, NetworkSummary, PageError, PageTelemetry,
    TelemetrySnapshot, DEFAULT_MAX_TELEMETRY_ENTRIES,
};
pub use trace::{export_har_1_2, CoreWebVitals, TraceBundle, TraceEntry, TraceRecorder};
pub use visual::{
    analyze_png, analyze_png_crop, assert_real_rendered_scene, check_harding_flash_safety,
    decode_png_rgba, diff_png_ratio, perceptual_diff_png, sha256_file, sha256_hex, GoldenManager,
    HardingFlashReport, IgnoreRect, PngStats, SceneThresholds, VisualDiffOptions, VisualDiffReport,
};
