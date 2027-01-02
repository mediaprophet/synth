// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Unit tests covering `.vibe` codebase indexing (`inventory`, `scan`, `docs`, `exposure`)
//! and `AuditVibeHost` capabilities (`audit.assert.{true,lt,contains}`, `audit.driver.list`,
//! `audit.codebase.{scan,exposure}`, and `audit.visual.check_flash_safety`).

use std::collections::BTreeMap;
use std::path::PathBuf;

use synth_audit::codebase::{
    self,
    extract::vibe_lang::extract_vibe,
    FileStatus, Language, Manifest, ScanFilter,
};
use synth_audit::vibe_host::{AuditHostConfig, AuditVibeHost};
use synth_audit::run_vibe_audit;
use vibe::{Host, Span, Value};

fn make_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "synth_audit_ws3_{tag}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn encode_solid_rgba_png(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut buf, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..(width * height) {
            pixels.extend_from_slice(&rgba);
        }
        writer.write_image_data(&pixels).unwrap();
    }
    buf
}

#[test]
fn vibe_codebase_inventory_scan_docs_and_exposure_index_vibe_modules() {
    assert_eq!(Language::from_path("suites/check.vibe"), Some(Language::Vibe));
    assert_eq!(Manifest::language_for("suites/check.vibe").as_deref(), Some("vibe"));

    let dir = make_temp_dir("vibe_scan");
    let src_dir = dir.join("src");
    let vibe_dir = dir.join("vibe");
    std::fs::create_dir_all(&src_dir).unwrap();
    std::fs::create_dir_all(&vibe_dir).unwrap();

    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"demo-prov\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(
        src_dir.join("lib.rs"),
        "/// Compute geodesic arc distance across ellipsoid.\npub fn compute_geodesic_arc_distance(a: f64, b: f64) -> f64 {\n    let d = (a - b).abs();\n    let scale = 6_371_000.0;\n    d * scale\n}\n",
    )
    .unwrap();

    let vibe_src = r#"//! VibeScript verification suite.
module demo_vibe_suite;
using Animation;
requires [capability("capability.invoke"), capability("audit.assert.true")];

/// Execute orbital verification pass.
effect fn verify_orbit_suite(dt: f64) -> Receipt {
    let spin = Animation.orbit_spin(dt);
    let arc = compute_geodesic_arc_distance(1.0, 0.5);
    let ok = capability.invoke("audit.assert.true", { label: "spin", value: true });
    return ok;
}
"#;
    std::fs::write(vibe_dir.join("verify_orbit.vibe"), vibe_src).unwrap();

    // 1. Direct symbol extraction checks `using Family;` and `Family.method(...)`
    let syms = extract_vibe(vibe_src);
    assert!(syms.iter().any(|s| s.kind == "using" && s.name == "Animation"));
    assert!(syms.iter().any(|s| s.kind == "workshop_call" && s.name == "Animation.orbit_spin"));
    assert!(syms.iter().any(|s| s.kind == "capability_invoke" && s.name == "audit.assert.true"));

    // 2. Inventory + Scan index `.vibe` alongside `.rs`
    let mut manifest = codebase::build_inventory(&dir, &Manifest::default()).unwrap();
    assert_eq!(
        manifest.files["vibe/verify_orbit.vibe"].language.as_deref(),
        Some("vibe")
    );
    let out_audit = dir.join(".audit");
    let domains = codebase::load_domains_or_default(None).unwrap();
    let rep = codebase::scan_files(
        &dir,
        &out_audit,
        &mut manifest,
        &ScanFilter::default(),
        &domains,
        "demo",
    )
    .unwrap();
    assert_eq!(rep.failed, 0);
    assert_eq!(rep.processed, 2);
    assert_eq!(
        manifest.files["vibe/verify_orbit.vibe"].status,
        FileStatus::Processed
    );

    let graph_rel = manifest.files["vibe/verify_orbit.vibe"]
        .graph_file
        .as_ref()
        .unwrap();
    let ttl = std::fs::read_to_string(out_audit.join(graph_rel)).unwrap();
    assert!(ttl.contains("audit:language \"vibe\""));
    assert!(ttl.contains("verify_orbit_suite"));
    assert!(ttl.contains("Animation.orbit_spin"));
    assert!(ttl.contains("capability.invoke.audit.assert.true"));

    // 3. Docs generation includes `.vibe` function in FUNCTIONS.md
    let docs_out = dir.join("audit-docs");
    codebase::docs::generate_docs(&dir, &docs_out, &domains).unwrap();
    let fns_md = std::fs::read_to_string(docs_out.join("FUNCTIONS.md")).unwrap();
    assert!(fns_md.contains("verify_orbit_suite"));
    assert!(fns_md.contains("vibe/verify_orbit.vibe"));

    // 4. Exposure audit recognizes `.vibe` surface calls reaching Rust provider `compute_geodesic_arc_distance`
    let exp_out = dir.join("exposure-out");
    let exp_rep = codebase::run_exposure_audit(&codebase::ExposureConfig {
        providers: vec![src_dir.clone()],
        synth_surfaces: vec![vibe_dir.clone()],
        poet_surfaces: Vec::new(),
        study_docs: Vec::new(),
        out_dir: exp_out,
    })
    .unwrap();
    assert_eq!(exp_rep.total_pub_fns, 1);
    assert_eq!(exp_rep.modules[0].synth_reached_fns, 1);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn host_capabilities_asserts_driver_list_codebase_and_flash_safety_execute_and_fail_closed() {
    let dir = make_temp_dir("host_caps");
    let prov_dir = dir.join("provider").join("src");
    let surf_dir = dir.join("surface");
    let audit_out = dir.join("scan-out");
    let exp_out = dir.join("exp-out");
    std::fs::create_dir_all(&prov_dir).unwrap();
    std::fs::create_dir_all(&surf_dir).unwrap();

    std::fs::write(
        prov_dir.join("lib.rs"),
        "/// Evaluate spectral transfer curve.\npub fn evaluate_spectral_transfer_curve(wavelength_nm: f64) -> f64 {\n    let norm = (wavelength_nm - 380.0) / 400.0;\n    norm.clamp(0.0, 1.0)\n}\n",
    )
    .unwrap();
    std::fs::write(
        surf_dir.join("check_spectrum.vibe"),
        "using Render;\npure fn probe(w: f64) -> f64 { return evaluate_spectral_transfer_curve(w); }\n",
    )
    .unwrap();

    // Write steady PNG sequence (0 flashes -> passes Harding < 3 Hz) and strobe PNG sequence (15 Hz at 30 fps -> fails!)
    for idx in 0..10 {
        let steady = encode_solid_rgba_png(32, 32, [60, 80, 100, 255]);
        std::fs::write(dir.join(format!("steady_{idx}.png")), steady).unwrap();

        let strobe_rgba = if idx % 2 == 0 {
            [0, 0, 0, 255]
        } else {
            [255, 255, 255, 255]
        };
        let strobe = encode_solid_rgba_png(32, 32, strobe_rgba);
        std::fs::write(dir.join(format!("strobe_{idx}.png")), strobe).unwrap();
    }

    // 1. Run end-to-end VibeScript audit exercising assert.{true,lt,contains}, driver.list, codebase.{scan,exposure}, visual.check_flash_safety
    let audit_script = r#"
requires [
  capability("capability.invoke"),
  capability("audit.assert.true"),
  capability("audit.assert.lt"),
  capability("audit.assert.contains"),
  capability("audit.driver.list"),
  capability("audit.codebase.scan"),
  capability("audit.codebase.exposure"),
  capability("audit.visual.check_flash_safety")
];

let t1 = capability.invoke("audit.assert.true", { label: "truth_gate", value: true });
let t2 = capability.invoke("audit.assert.lt", { label: "lt_gate", left: 2.5, right: 3.0 });
let t3 = capability.invoke("audit.assert.contains", {
  label: "substr_gate",
  haystack: "Webizen AI Synth VibeScript",
  needle: "VibeScript"
});
let drivers = capability.invoke("audit.driver.list", {});
let scan_res = capability.invoke("audit.codebase.scan", {
  root: "surface",
  out: "scan-out",
  lang: "vibe"
});
let exp_res = capability.invoke("audit.codebase.exposure", {
  providers: ["provider"],
  synth_surfaces: ["surface"],
  out: "exp-out"
});
let flash_ok = capability.invoke("audit.visual.check_flash_safety", {
  frames: ["steady_0.png", "steady_1.png", "steady_2.png", "steady_3.png"],
  fps: 30.0
});
"#;
    let receipt = run_vibe_audit(audit_script, "<ws3_host_caps>", &dir).unwrap();
    assert!(receipt.passed, "expected audit script to pass: {receipt:#?}");
    assert!(receipt.assertions_passed >= 4);
    assert!(audit_out.join("manifest.ttl").exists());
    assert!(exp_out.join("exposure-gaps.json").exists());

    let drivers_step = receipt
        .steps
        .iter()
        .find(|s| s.capability == "audit.driver.list")
        .unwrap();
    assert!(!drivers_step.detail.as_array().unwrap().is_empty());

    let scan_step = receipt
        .steps
        .iter()
        .find(|s| s.capability == "audit.codebase.scan")
        .unwrap();
    assert_eq!(scan_step.detail["processed"], 1);
    assert_eq!(scan_step.detail["failed"], 0);

    // 2. Verify negative fail-closed behavior on assertions and > 3 Hz Harding flash safety violation
    let cfg = AuditHostConfig {
        allowed_roots: vec![dir.clone()],
        ..Default::default()
    };
    let mut host = AuditVibeHost::with_config(&dir, cfg);
    let mut call_cap = |id: &str, args: serde_json::Value| {
        let v = synth_audit::vibe_host::json_to_vibe(&args);
        host.capability_invoke(id, &v, Span::point(0))
    };

    assert!(call_cap("audit.assert.true", serde_json::json!({ "value": false })).is_err());
    assert!(call_cap("audit.assert.lt", serde_json::json!({ "left": 5.0, "right": 5.0 })).is_err());
    assert!(call_cap(
        "audit.assert.contains",
        serde_json::json!({ "haystack": "abc", "needle": "xyz" })
    )
    .is_err());

    let strobe_frames: Vec<String> = (0..10).map(|i| format!("strobe_{i}.png")).collect();
    let flash_err = call_cap(
        "audit.visual.check_flash_safety",
        serde_json::json!({ "frames": strobe_frames, "fps": 30.0 }),
    )
    .unwrap_err();
    assert!(
        flash_err.message.contains("Harding flash safety failed"),
        "unexpected flash error: {}",
        flash_err.message
    );

    // With assert_pass: false, check_flash_safety returns report with passed == false without aborting
    let non_abort = call_cap(
        "audit.visual.check_flash_safety",
        serde_json::json!({
            "frames": (0..10).map(|i| format!("strobe_{i}.png")).collect::<Vec<_>>(),
            "fps": 30.0,
            "assert_pass": false
        }),
    )
    .unwrap();
    if let Value::Record(BTreeMap { .. }) = &non_abort {
        let j = synth_audit::vibe_host::vibe_to_json(&non_abort);
        assert_eq!(j["passed"], false);
    } else {
        panic!("expected Record from check_flash_safety");
    }

    let _ = std::fs::remove_dir_all(&dir);
}
