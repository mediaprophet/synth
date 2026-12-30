// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Live headless Chromium E2E test driven 100% by VibeScript (`.vibe`) over
//! pure native CDP with ZERO JavaScript evaluation anywhere in `synth-audit`.

use std::path::Path;

use synth_audit::browser::sha256_hex;
use synth_audit::{
    receipt_to_turtle, receipt_to_yaml_ld_q42, run_vibe_audit, HUMAN_REVIEW_PENDING,
};

const TEST_HTML: &str = r#"<!doctype html>
<html lang="en-AU">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <link rel="icon" href="data:,">
  <title>synth-audit VibeScript E2E</title>
  <style>
    html, body { margin: 0; padding: 0; background: #101820; color: #eee; font-family: sans-serif; }
    #hud-a { position: fixed; top: 8px; left: 8px; width: 120px; height: 32px; background: #224; }
    #hud-b { position: fixed; top: 8px; left: 160px; width: 120px; height: 32px; background: #242; }
    #controls { position: fixed; top: 52px; left: 8px; display: flex; gap: 6px; z-index: 5; }
    #status { position: fixed; bottom: 8px; left: 8px; }
    canvas { display: block; width: 100vw; height: 100vh; }
  </style>
</head>
<body>
  <div id="hud-a">HUD A</div>
  <div id="hud-b">HUD B</div>
  <div id="controls">
    <input id="name-input" type="text" value="">
    <input id="agree-box" type="checkbox">
    <select id="mode-select">
      <option value="observe">Observe</option>
      <option value="walk">Walk</option>
      <option value="drive">Drive</option>
    </select>
    <button id="apply-btn" type="button">Apply Mode</button>
    <a id="dl-link" href="/sample.bin" download="sample.bin">Download</a>
  </div>
  <div id="status" data-state="init">init</div>
  <canvas id="scene" width="1280" height="720" tabindex="0"></canvas>
  <script>
    const canvas = document.getElementById('scene');
    const ctx = canvas.getContext('2d');
    let ox = 0, oy = 0, zoom = 1;
    function render() {
      const w = canvas.width, h = canvas.height;
      const grad = ctx.createLinearGradient(0, 0, w, h);
      grad.addColorStop(0.0, '#123456');
      grad.addColorStop(0.25, '#2b6cb0');
      grad.addColorStop(0.5, '#3b7a57');
      grad.addColorStop(0.75, '#c87d32');
      grad.addColorStop(1.0, '#8e2430');
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, w, h);
      for (let i = 0; i < 12; i++) {
        const rg = ctx.createRadialGradient(120 + i * 95 + ox, 260 + Math.sin(i) * 140 + oy, 8, 120 + i * 95 + ox, 260 + Math.sin(i) * 140 + oy, 110);
        rg.addColorStop(0, `hsl(${i * 30}, 85%, 65%)`);
        rg.addColorStop(1, `hsla(${i * 30 + 140}, 70%, 25%, 0)`);
        ctx.fillStyle = rg;
        ctx.fillRect(0, 0, w, h);
      }
      ctx.fillStyle = '#f4d35e';
      ctx.beginPath();
      ctx.arc(320 + ox, 360 + oy, 72 * zoom, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = '#ee964b';
      ctx.fillRect(620 + ox, 220 + oy, 220, 220);
      requestAnimationFrame(render);
    }
    requestAnimationFrame(render);
    document.getElementById('apply-btn').addEventListener('click', () => {
      const n = document.getElementById('name-input').value;
      const a = document.getElementById('agree-box').checked;
      const m = document.getElementById('mode-select').value;
      ox += 60;
      const el = document.getElementById('status');
      el.textContent = `${n}|${a}|${m}`;
      el.setAttribute('data-state', m);
      console.log('applied', m);
    });
    canvas.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowRight' || e.key === 'd') ox += 35;
    });
    canvas.addEventListener('wheel', (e) => {
      zoom = Math.max(0.5, Math.min(2.5, zoom + (e.deltaY < 0 ? 0.25 : -0.15)));
    });
  </script>
</body>
</html>
"#;

#[test]
fn synth_audit_src_contains_zero_js_eval_calls() {
    let src_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut stack = vec![src_root];
    let mut checked = 0usize;
    while let Some(dir) = stack.pop() {
        for ent in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = ent.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
                let txt = std::fs::read_to_string(&p).unwrap();
                assert!(
                    !txt.contains("Runtime.evaluate"),
                    "forbidden Runtime.evaluate found in {}",
                    p.display()
                );
                assert!(
                    !txt.contains("Runtime.callFunctionOn"),
                    "forbidden Runtime.callFunctionOn found in {}",
                    p.display()
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 10, "expected to scan >10 .rs files, scanned {checked}");
}

#[test]
fn vibescript_drives_pure_cdp_browser_audit_without_javascript() {
    let dir = std::env::temp_dir().join(format!("synth-audit-vibe-e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let sample_bytes = b"synth-audit-vibescript-download-2026".to_vec();
    let sample_sha = sha256_hex(&sample_bytes);
    std::fs::write(dir.join("index.html"), TEST_HTML).unwrap();
    std::fs::write(dir.join("sample.bin"), &sample_bytes).unwrap();
    let target_bin = dir.join("wasm-sim.bin");
    std::fs::write(&target_bin, b"unchanged-binary").unwrap();

    let script = format!(
        r##"module synth_audit_e2e;
requires [capability("capability.invoke")];

let srv = capability.invoke("audit.server.start_static", {{ root: ".", coep: true }});
let br = capability.invoke("audit.browser.launch", {{ backend: "webgl2", persistent_gpu_cache: false }});
let pg = capability.invoke("audit.browser.new_page", {{ browser: br.browser, width: 1280, height: 720 }});

let snap = capability.invoke("audit.preflight.snapshot", {{ path: "wasm-sim.bin", id: "bin0" }});
let _ff = capability.invoke("audit.browser.set_fail_fast", {{ page: pg.page, enabled: true, origin: srv.base_url }});
let _rf = capability.invoke("audit.browser.route_fulfill", {{ page: pg.page, pattern: "**/api/mock", status: 200, content_type: "text/plain", body: "vibe-ok" }});

let _go = capability.invoke("audit.browser.goto", {{ page: pg.page, url: srv.base_url, wait_until: "load" }});
let title = capability.invoke("audit.browser.title", {{ page: pg.page }});
let _a1 = capability.invoke("audit.assert.eq", {{ label: "title", left: title, right: "synth-audit VibeScript E2E" }});

let _ws = capability.invoke("audit.browser.wait_selector", {{ page: pg.page, selector: "#scene", state: "visible" }});
let before = capability.invoke("audit.browser.screenshot", {{ page: pg.page, id: "before" }});
let _sc = capability.invoke("audit.browser.assert_scene", {{ id: "before" }});

let _f = capability.invoke("audit.browser.fill", {{ page: pg.page, selector: "#name-input", value: "Tim" }});
let _ck = capability.invoke("audit.browser.check", {{ page: pg.page, selector: "#agree-box" }});
let _sel = capability.invoke("audit.browser.select_option", {{ page: pg.page, selector: "#mode-select", value: "drive" }});
let _clk = capability.invoke("audit.browser.click_role", {{ page: pg.page, role: "button", name: "Apply Mode", exact: true }});

let _wt = capability.invoke("audit.browser.wait_text", {{ page: pg.page, selector: "#status", text: "Tim|true|drive", exact: true, timeout_ms: 8000 }});
let _wa = capability.invoke("audit.browser.wait_attribute", {{ page: pg.page, selector: "#status", attr: "data-state", expected: "drive", timeout_ms: 5000 }});
let _ms = capability.invoke("audit.browser.wait_ms", {{ page: pg.page, ms: 250 }});

let _foc = capability.invoke("audit.browser.focus", {{ page: pg.page, selector: "#scene" }});
let _kp = capability.invoke("audit.browser.key_press", {{ page: pg.page, key: "ArrowRight" }});
let _wh = capability.invoke("audit.browser.mouse_wheel", {{ page: pg.page, dx: 0.0, dy: -240.0 }});
let _ms2 = capability.invoke("audit.browser.wait_ms", {{ page: pg.page, ms: 250 }});

let after = capability.invoke("audit.browser.screenshot", {{ page: pg.page, id: "after" }});
let diff = capability.invoke("audit.browser.diff_screenshots", {{ before: "before", after: "after", min_diff: 0.005 }});

let dl = capability.invoke("audit.browser.download_click", {{ page: pg.page, selector: "#dl-link", save_as: "dl.bin", expected_sha256: "{sample_sha}" }});
let gpu = capability.invoke("audit.browser.system_gpu", {{ page: pg.page }});
let metrics = capability.invoke("audit.browser.metrics", {{ page: pg.page }});
let ov = capability.invoke("audit.browser.layout_overlap", {{ page: pg.page, selectors: ["#hud-a", "#hud-b"], max_overlap_px2: 0.0 }});
let cov = capability.invoke("audit.browser.viewport_coverage", {{ page: pg.page, selectors: ["#hud-a", "#hud-b"], max_ratio: 0.25 }});

let _z1 = capability.invoke("audit.browser.assert_zero_errors", {{ page: pg.page }});
let _z2 = capability.invoke("audit.browser.assert_zero_egress", {{ page: pg.page, base_origin: srv.base_url }});
let _zr = capability.invoke("audit.preflight.verify_unchanged", {{ id: "bin0" }});

let _cp = capability.invoke("audit.browser.close_page", {{ page: pg.page }});
let _cb = capability.invoke("audit.browser.close", {{ browser: br.browser }});
let _cs = capability.invoke("audit.server.stop", {{ server: srv.server }});
"##
    );

    let receipt = run_vibe_audit(&script, "vibe-e2e", &dir).unwrap();
    assert!(
        receipt.passed,
        "VibeScript audit failed: {:?}\nsteps={:#?}",
        receipt.structured_failure,
        receipt.steps
    );
    assert_eq!(receipt.human_review_status, HUMAN_REVIEW_PENDING);
    assert!(receipt.assertions_passed >= 8);

    let ttl = receipt_to_turtle(&receipt);
    assert!(ttl.contains("audit:SynthAuditRun"));
    assert!(ttl.contains("audit:hasStep"));
    let yaml = receipt_to_yaml_ld_q42(&receipt);
    assert!(yaml.contains("yaml-ld-q42/v2"));
    assert!(yaml.contains("PENDING_HUMAN_REVIEW"));
    let _parsed: serde_yaml::Value =
        serde_yaml::from_str(yaml.trim_start_matches("%YAML 1.2\n---\n")).unwrap();

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn all_ported_vibe_suites_parse_cleanly() {
    let suites_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("suites");
    let files = synth_audit::discover_vibe_scripts(&suites_dir).unwrap();
    assert!(files.len() >= 13, "expected >= 13 .vibe suites, found {}", files.len());
    for file in &files {
        let src = std::fs::read_to_string(file).unwrap();
        vibe::load_program(&src)
            .unwrap_or_else(|d| panic!("failed to parse {}: {d:?}", file.display()));
    }
}
