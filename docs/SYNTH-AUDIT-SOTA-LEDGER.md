# Synth-Audit SOTA Implementation Ledger

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)  
Governing Spec: [`SYNTH-AUDIT-SOTA-IMPLEMENTATION-PLAN.md`](SYNTH-AUDIT-SOTA-IMPLEMENTATION-PLAN.md)

---

## Work Packet Status

| Packet | Phase | Summary | Status | Evidence / Notes |
|---|---|---|---|---|
| `WP-0.1` | Phase 0 | Eliminate MCP stdout JSON-RPC corruption; add `resolve` & `exposure` | `DONE` | `execute_cli`/`execute_cli_args` zero `println!`, `dispatch.rs` + `registry.rs` updated, `cli::tests` green |
| `WP-0.2` | Phase 0 | Sandbox `AuditVibeHost`, close silent-pass/fail-fast/leak/temp-race bugs | `DONE` | Path sandbox, spawn allowlist, `assert.eq`/`ne`/`soft`, `failed_requests()` + `console.assert`, fail-closed `is_external_url`, LRU cache, in-memory `load_domains_str`, `main()` ambiguity check, wall timeout |
| `WP-0.3` | Phase 0 | Harden `cdp.rs`, `launcher.rs`, bounded worker pools, OS reaping, ICDs | `DONE` | `rustls` `wss://`, 1 ms poll, lossless outbound queue, `WorkerPool` in `page.rs`/`server.rs`, stale-lock PID recovery, Windows Job Object, HW Vulkan ICD priority & OS WebGL2 ANGLE flags, opt-in `--no-sandbox`, zero `RUST_AUDIT_*` |
| `WP-1.1` | Phase 1 | Production `http.rs` (HTTPS/streaming/CRLF) & `server.rs` fault simulator | `DONE` | `rustls` HTTPS, redirects, gzip/deflate/zstd, CRLF rejection, duplicate `Set-Cookie`, `max_body_bytes`, `download_to_writer`; `HEAD` probes, request caps, full MIME map, `ETag`/`304`/`If-Range`, Mirror/Failover/1-Byte-Tamper + `508` hop cap |
| `WP-1.2` | Phase 1 | Streaming `qualia-core-db` preflight (`verify_corpus_hmc.py` parity) | `DONE` | Modular `preflight/{mod,ten_d,hmc,formats,hygiene}.rs`; all 25 `.10d` sections, `zeroed_metric_descriptor`, `MID2`/`HOLO`/`AREF`/`IOVR`/`INST`/`MAT1..6`/`TXVR`/`SKL2` guard/`PRV1`/`PROV`/`CBLD`/ratio; streaming `QBDL` v1 + ZIP `.hmc` + uncooked raster check; `.q42` 42 MiB sentinel; `.m64`/`.emf`/`.p64`/`.qac`/`.qap`/`.qar`/`.vibe`/`yaml-ld-q42`/`.n3`/`.ttl`/`.shex`; `.gitignore`-aware `scan_hygiene` |
| `WP-1.3` | Phase 1 | Bind `AuditVibeHost` to QualiaDB, 4-stage ShEx/N3/SHACL, real receipts | `DONE` | All 5 `vibe::Host` primitives bound to `AuditGraphSession` (`qualia-core-db` `NQuin` + `ShaclEngine` + `validate_hmc_chronicle_facts`); 4 blank-node-free shape TTLs; CLI `conform`, MCP `synth_audit_conform`, VibeScript `audit.conform.*`; full step-level Turtle + `serde_yaml` `yaml-ld-q42/v2` receipts |
| `WP-2.1` | Phase 2 | Pure-CDP Shadow DOM/OOPIF/Worker/strict locators/actionability/APIs | `DONE` | Recursive Shadow DOM & iframe piercing, raw-text HTML tokenizer, `aria_snapshot()` + diff, `is_point_occluded`, strict/chainable locators, stability & disabled checks, cross-platform `fill`, `select_options`, `expect_*`, complete W3C keys & chords, drag/swipe/pinch, iterative 2-row DP route globbing + `unroute`, GUID-correlated downloads, bounded telemetry |
| `WP-2.2` | Phase 2 | Bitset/ΔE2000/SSIM/Harding flash visual diff, trace/HAR/CWV, parallel runner | `DONE` | 2 MiB bitset `unique_rgb`, CIEDE2000 + 8x8 SSIM + `IgnoreRect` + heatmap PNG, `GoldenManager`, Harding `< 3 Hz` flash gate (OUT-05); `TraceRecorder` + HAR 1.2 + CWV; parallel sharded `run_vibe_suite` + JUnit XML + SARIF 2.1.0 |
| `WP-3.1` | Phase 3 | Typed read-only Webizen Audit Telemetry Contract | `DONE` | `telemetry_contract.rs` (`webizen.audit-telemetry/v1`, `FrameTimingHistogram`, `RenderSceneCounters`, DOM `<script type="application/json">` parser, `TelemetryGatePolicy`) |
| `WP-3.2` | Phase 3 | Unified `AuditDriver` (CDP/BiDi, Chora, Etalon GPU, Aether RSX) | `DONE` | `driver/{mod,chromium_cdp,webdriver_bidi,chora_ipc,etalon_gpu,aether_rsx}.rs` (5 drivers, loopback mock tests for BiDi & Chora IPC, Prism/WGSL syntax + `TIMESTAMP_QUERY` + aux buffer diff for Etalon, AccessKit tree + a11y audit for Aether) |
| `WP-4.1` | Phase 4 | QualiaDB-native `codebase/`, `spec` drift, multi-lang extractors | `DONE` | Restored `{codebase,hc,spec,spec-shapes}.ttl`, expanded `domains.ttl` (21 domains), `spec_graph.rs`, `extract/vibe_lang.rs` (`.vibe`/N3/TTL/ShEx/YAML-LD/TS/JS/GLSL), fixed `docs.rs` O(N²), `inventory.rs` binary skip & hash reuse, `exposure.rs` `exposure-gaps.ttl` & boilerplate fix, cleaned `compare.rs` |
| `WP-5.1` | Phase 5 | Port 9 `ewm-v2/*.mjs` suites + `verify_corpus_hmc.py` to `.vibe` | `DONE` | 10 `.vibe` suites under `crates/synth-audit/suites/ewm-v2/`, all parse cleanly via `vibe::load_program` |
| `WP-5.2` | Phase 5 | Domain suites for `wellfair`, `eco-intent`, `poiesis` | `DONE` | 3 `.vibe` suites under `crates/synth-audit/suites/domains/`, all parse cleanly via `vibe::load_program` |
| `WP-6.1` | Phase 6 | Multi-threaded Diagnostic Imaging Package (`image-pack`, 8-view + multi-AOV + `.emf` standpoint/spectral tile + parallel triage + light-box PNG) | `DONE` | Single reused GPU device (`PortalGpu`/`VolumetricRenderer`) under `--features native-imaging`, `512×512` default (`--res 1024\|2048`), parallel CPU triage (`std::thread::scope`), pure-Rust 5×7 labeled `lightbox.png`, `VIS_ONLY` standpoint guard, `--workers N` batch mode (`SlicePlane` API exposed; GPU clip-plane slices deferred pending `NativeShot` support) |
| `WP-6.2` | Phase 6 | 1-asset `QualiaPortal` PBR / SSAO / HDR technical capability probe (`probe-portal`) | `DONE` | `portal_probe.rs` + `suites/probes/portal_pbr_probe.vibe` (parses via `vibe::load_program`), real WASM SHA-256 + 7 PBR/SSAO/HDR/shadow/sky/water export checks + `load_assets_colored`-only warning + frame diff evaluator |
| `WP-6.3` | Phase 6 | Anti-placeholder PBR, `hypermedia-production` morphism audit, `AREF`/`INST`, web/DFM budgets & 3-piece Golden Visual Benchmark gate | `DONE` | `conformance/quality.rs` + `ontology/shapes/asset-quality-shapes.shacl.ttl` + `--shapes quality` + Stage 3 Rules 9–12 |
| `WP-6.4` | Phase 6 | 193-row production dossier (`ecopunk-model-claims-v2`) & `specs/asset-plans/00..06` conformance | `DONE` | `conformance/dossier.rs` + `ontology/shapes/dossier-conformance-shapes.shacl.ttl` + `--shapes dossier` + Stage 3 Rule 13; aligned `REQUIRED_ROW_PREFIXES` with real 193-row `claims.template.json` (`MOV`/`PHY`/`BHV`/`QA` alongside `ID`/`KN`/`SRC`/`GEO`/`MAT`/`RIG`/`PKG`) |
| `WP-6.5` | Phase 6 | Full `.emf` (v3 / `Q42EMF64` v4 / Schema 134) & `.qac` wave-profile pipeline verification | `DONE` | `browser/preflight/emf.rs` + `hmc.rs` embedded `.emf` check + Stage 3 Rule 14; 4/4 candidate & 21/21 malformed `qualia-core-db` `emf_candidate-*.emf` fixtures pass/fail-closed + critical-schema admission + Schema 134 epistemic class & `VIS_ONLY` guard |

---

## Unified Verification Evidence (Pre-Final Adversarial Audit) — 2026-12-30

Command target dir: `$env:CARGO_TARGET_DIR = 'C:\github\_swarm\target-synth-audit'` (zero writes to `target`, `target-studio`, `target-prod`).

- `cargo test --manifest-path c:\github\synth\Cargo.toml -p synth-audit` -> exit `0` (**110/110 unit tests passed**, **3/3 E2E/integration tests passed**: `synth_audit_src_contains_zero_js_eval_calls`, `vibescript_drives_pure_cdp_browser_audit_without_javascript` headless Chromium without `--no-sandbox`, `all_ported_vibe_suites_parse_cleanly` over all 13 `.vibe` suites; **zero warnings in `synth-audit`**).
- `cargo test --manifest-path c:\github\synth\Cargo.toml -p synth-audit --no-default-features --lib` -> exit `0` (**110/110 passed**).
- Branding check (`RUST_AUDIT_|rust-audit`) across all `.rs/.ttl/.vibe/.toml/.yaml/.yml/.md` -> `BRANDING_HITS=0`.
- Prohibited vocabulary check across all `.rs/.ttl/.vibe/.toml/.yaml/.yml/.md` -> `PROHIBITED_HITS=0`.
- `synth-audit.exe capabilities --json` -> `"count": 95`.
- `synth-audit.exe drivers --json` -> `"count": 5`.
- Real asset checks (honest fail-closed output):
  - `cotter-bend-river.hmc` preflight (`exit 1`) & conform (`--shapes hmc`, `exit 1`): CRC-32C valid, 32 entries, `ontological_index.cborld` + `.10d` + `.m64` + `.q42` + `.vibe` present; **flagged 3 real uncooked PNG rasters (`outputs/surface-albedo.png`, `outputs/surface-normal.png`, `outputs/surface-orm.png`)** with remediation `hypermedia.surface.cook_ktx2_svt` and 2 SHACL violations (`audit:uncookedRasterCount`, `audit:forensicDefectCount`).
  - `abs-cpi-canberra-quarterly.q42` preflight (`exit 0`): `Q42_v4`, `23141 B`, `exceeds_sentinel: false`, `valid: true`.
  - `eucalyptus-camaldulensis-rhizosphere.10d` preflight (`exit 1`): `v2`, `HOLO 0x0306`, `MAT5`, `SKL2`, `PROV`, `aref=1, iovr=1, inst=1, txvr=6`; **flagged real `zeroed_metric_descriptor (bytes 20..52 all zero)` corpus defect**.
- Root `cargo check --manifest-path c:\github\synth\Cargo.toml --no-default-features` -> exit `0` (`30.69s`; zero warnings in `synth-audit`, 2 pre-existing unrelated warnings in `synth`).

### Bugs Caught & Fixed During Integration
1. `conformance/graph.rs`: `ShaclConstraint::HasValue("true")` in `qualia-core-db` compares against `q_hash(expected)` rather than `INLINE_TAG_BOOLEAN`; fixed boolean encoding to `q_hash(obj)` while keeping numeric values inline-tagged for range checks.
2. `browser/dom.rs`: Raw-text skip-tag state (`<script>`/`<style>`/`<noscript>`) scanned straight past `1 < 2` to the real closing tag; removed destructive `DOM.getDocument` fallback inside `collect_ancestor_ids` that invalidated live frontend `nodeId`s during `Locator::wait_for_stable_node` (caught by live Chromium E2E).
3. `browser/trace.rs`: Updated test fixture initializers with `redirect_url` and `encoded_data_length`.
4. `codebase/extract/vibe_lang.rs`: Switched test snippet from pure `fn` to `effect fn` for `capability.invoke`.

---

## Final Adversarial Review Remediation — 2026-12-30

Independent adversarial review identified P0/P1 defects, all resolved and re-verified below:

- **P0 #1 (`vibe_host.rs` dangling-symlink escape):** `resolve_path` now walks segments using `symlink_metadata` and rejects symlinks/broken links before canonicalizing.
- **P0 #2 (`conformance/{lift,shacl,shex,mod}.rs` directory/non-ecosystem/vacuous-pass gaps):** `lift.rs` recursively walks directories (bounded depth `16`, max `1024` files, no symlink following, skipping `.git`/`node_modules`/`target*`/`_swarm`), extracts real `capability_invoke` calls from `.vibe` via `vibe_lang::extract_vibe` against `AUDIT_CAPABILITIES`, scans `.10d` bytes (bounded `64 MiB`) for prohibited vocabulary, checks license markers instead of hardcoding `hasProvenanceSection = true`, and separates boolean `audit:hasOntologicalIndex` from IRI `qhmc:hasOntologicalIndex` (matching `V19_CONTAINERS_SHEX`). `shacl.rs` mirrors all 4 shape packs identically in `#[cfg(not(feature = "ecosystem"))]` and fails closed whenever a requested pack matches zero target nodes.
- **P0 #3 (`src/mcp_full/{production/input_root,dispatch,registry}.rs` confinement & flag injection):** Added `InputRoot::canonical_path()`, `resolve_audit_read_path` / `resolve_audit_write_path` (no `ParentDir`, no symlinks/Windows reparse points, root-confined, unconfigured fail-closed), `validate_audit_http_url` (`http://` and `https://` only, no CR/LF/NUL), direct typed `Cli`/`CodebaseCmd` construction (eliminating string argv flag injection), and `"fail_fast"` on `synth_audit_run_suite` schema.
- **P1 #4 (`browser/browser.rs`):** `owns_download_dir = opts.download_dir.is_none()`.
- **P1 #5 (`browser/preflight/hmc.rs`):** Checked ZIP header bounds, `DeflateDecoder::take(64 MiB + 1)`, `256 MiB` ZIP read cap, and `inspect_10d_bytes` on QBDL `.10d` entries.
- **P1 #6 (`browser/visual.rs`):** `MAX_PNG_DIM = 16_384`, `MAX_PNG_BUFFER_BYTES = 256 MiB`, `Decoder::new_with_limits`.
- **P1 #7 (`browser/dom.rs`, `browser/server.rs`):** ASCII case-insensitive slice compare on raw-text close tags; char-boundary safe `stderr_tail` drain.
- **P1 #8 (`browser/server.rs`, `browser/http.rs`, `driver/chora_ipc.rs`):** CR/LF/NUL rejection in `cors_allow_origin`/`extra_headers`; bounded `take().read_line()` across `server.rs`, `http.rs`, and `chora_ipc.rs` (added `Read` import).
- **P1 #9 (`browser/http.rs`, `vibe_host.rs`):** Cross-origin redirect strips `authorization`/`cookie`/`proxy-authorization`/`host`, refuses HTTPS->HTTP downgrade, bounded body growth, caps `audit.http.request` `timeout_ms`/`follow_redirects`/`max_bytes`.
- **P1 #10 (`vibe_host.rs`):** `audit.server.spawn` matches canonicalized absolute paths in `spawn_allowlist` only (tested against bare basename and same-basename subdirectory spoof).
- **P1 #11 (`browser/cdp.rs`):** Write timeout/`WouldBlock` fails closed and closes transport promptly.
- **P1 #12 (`conformance/{shex,n3_rules}.rs`):** Fail closed on `verify_v19_shex_containers_schema` error, surface all `validate_hmc_chronicle_facts` diagnostics, require `audit:qecpSignatureVerified == "true"` instead of trusting plain `"APPROVED_SIGNED"` literal.
- **P1 #13 (`vibe_runner.rs`):** Default `allowed_roots` restricted to `[base.clone()]` (removed `std::env::temp_dir()`).
- **P1 #14 (`suites/ewm-v2/`):** Added `#native-radial-orb` open assertion after right-click in `verify_ux_controls_and_foliage.vibe` and `software_rasterizer == false` assertions in `verify_dual_backend.vibe` and `verify_wave4_continuum.vibe`.

### Post-Remediation Verification Matrix — 2026-12-30

Target dir: `$env:CARGO_TARGET_DIR = 'C:\github\_swarm\target-synth-audit'` (zero writes to `target`, `target-studio`, `target-prod`).

- `cargo test --manifest-path c:\github\synth\Cargo.toml -p synth-audit` -> exit `0` (**112/112 unit tests passed**, **3/3 E2E/integration tests passed** incl. live headless Chromium E2E without `--no-sandbox` and all 13 `.vibe` suite parse checks; **zero warnings in `synth-audit`**).
- `cargo test --manifest-path c:\github\synth\Cargo.toml -p synth-audit --no-default-features --lib` -> exit `0` (**112/112 passed**).
- `cargo build --quiet --manifest-path c:\github\synth\Cargo.toml -p synth-audit --bin synth-audit` -> exit `0`.
- `cargo test --manifest-path c:\github\synth\Cargo.toml --no-default-features --lib mcp_full::dispatch` -> exit `0` (**2/2 new MCP confinement/URL tests passed**; 0 warnings in `dispatch.rs`, 2 pre-existing unrelated warnings in `synth`).
- `BRANDING_HITS=0`, `PROHIBITED_HITS=0` across `C:\github\synth\crates\synth-audit`.
- `synth-audit.exe capabilities --json` -> `"count": 95`; `synth-audit.exe drivers --json` -> `"count": 5`.

---

## Release Build, Atomic Live-Swap, `mounts`/`--allow-root`, and Live `webizen-website` Run — 2026-12-30

- **Static Server Mounts & Multi-Repo CLI Flags:**
  - Added `mounts: Vec<(String, PathBuf)>` (longest-prefix match + containment guard) to `StaticFileServer` / `audit.server.start_static` (`browser/server.rs`, `vibe_host.rs`).
  - Added `--base-dir` and repeatable opt-in `--allow-root` to `Cmd::Vibe` and `Cmd::Run` (`cli.rs`, `runner.rs`; default sandbox remains strictly fail-closed; MCP `synth_audit_run_suite` stays confined to `SYNTH_INPUT_ROOT`/`SYNTH_OUTPUT_ROOT`).
  - Fixed Windows `Winsock` inherited non-blocking bug in `browser/server.rs` (`let _ = stream.set_nonblocking(false);`) caught by live 14.9 MB `webizen_world_bg.wasm` loading (`net::ERR_CONTENT_LENGTH_MISMATCH`), plus added 2 MiB regression test.
  - Updated 9 `ewm-v2/*.vibe` suites to serve `site/` with `world_server.py`-matching mounts (preserving peer agent's `#creation-loader` / `data-rendered-frames` waits and sibling mounts) and fixed typo `../human-centric-health` -> `../humancentrichealth`.
- **Unit & Parse Verification (`CARGO_TARGET_DIR='C:\github\_swarm\target-synth-audit'`):**
  - `cargo test -p synth-audit --lib` -> exit `0` (**113/113** passed before 2 MiB test), `browser::server` -> exit `0` (**5/5** passed incl. 2 MiB non-truncation regression test).
  - `cargo test -p synth-audit --test vibe_browser_e2e all_ported_vibe_suites_parse_cleanly` -> exit `0`.
- **Release Builds & Atomic Live-Swap Install (existing `synth.exe` PIDs 8620 & 40660 untouched):**
  - `cargo build --release -p synth-audit --bin synth-audit` -> exit `0` (`12,547,072 bytes`, 0 warnings in `synth-audit`).
  - `cargo build --release --features preview,native-ui --bin synth` -> exit `0` (`104,258,560 bytes`, 0 warnings in `synth-audit`, 1 pre-existing unrelated warning in `src/production/qprod_pipeline/parity_harding_verify.rs:240`).
  - Installed via atomic rename-swap into `C:\Users\Hp\AppData\Local\Programs\Webizen AI Synth\` (`synth.exe`, `synth-mcp.exe`, `synth-audit.exe`, on `PATH` and targeted by `.agents/mcp_config.json` & `~/.gemini/config/mcp_config.json`) and synced to `C:\github\synth\target-prod\release\`.
  - Verified on `PATH`: `synth-audit capabilities --json` -> `95`, `synth-audit drivers --json` -> `5`, `synth audit capabilities --json` -> `95`, and all 8 `synth_audit_*` MCP tools present in `synth mcp-tools`.
- **Live `C:\github\webizen-website` Verification (installed release `synth-audit`):**
  - `synth-audit preflight C:\github\webizen-website\data\ewm\cartridges --json` -> **PASS (`exit 0`, 0 hygiene findings)**.
  - `synth-audit conform C:\github\webizen-website\data\ewm\cartridges --shapes all --json` -> **PASS (`exit 0`, 49 facts, 14 SHACL shapes, 0 violations, 0 forensic defects)**.
  - `synth-audit vibe .../verify_dual_backend.vibe --base-dir C:\github\webizen-website --allow-root C:\github\eco-intent --allow-root C:\github\poiesis --allow-root C:\github\humancentrichealth` -> served `webizen_world_bg.wasm` (14.9 MB) and `webizen_world.js` (349 KB) cleanly over Chrome/159.0.8154.113 and failed fast honestly at **`[Q42Admit] http_error: HTTP 404 Not Found for http://127.0.0.1:<port>/publication/world.q42`** (`exit 1`). Root cause: `world_server.py` dynamically aliases `/publication/world.q42` using `publication/generated/current.json` -> `world-59fd421e74eb7b0f.q42`; no literal `world.q42` file exists in `publication/generated/`.
  - `verify_ux_controls_and_foliage.vibe` -> same exact `[Q42Admit] HTTP 404 /publication/world.q42` (`exit 1`).
- **Agent Instructions Updated to Replace Playwright:**
  - Updated `C:\github\synth\GEMINI.md`, `C:\github\synth\AGENTS.md`, and `C:\github\synth\.agents\skills\synth-studio\SKILL.md`.
  - Created `C:\github\webizen-website\AGENTS.md`.

---

## Phase 6 Verification & Live Install — 2026-12-30

Target dir: `$env:CARGO_TARGET_DIR = 'C:\github\_swarm\target-synth-audit'` (zero writes to `target`, `target-studio`, `target-prod`).

- **Test Matrix:**
  - `cargo test -p synth-audit` (`ecosystem`) -> exit `0` (**152/152** unit + **3/3** E2E/integration, incl. 4/4 candidate & 21/21 malformed `emf_candidate-*.emf`, real 193-row `claims.template.json`, live headless Chromium E2E, zero JS eval, all 14 `.vibe` suites incl. `portal_pbr_probe.vibe`; **0 warnings in `synth-audit`**).
  - `cargo test -p synth-audit --no-default-features --lib` -> exit `0` (**152/152** passed).
  - `cargo test -p synth-audit --features native-imaging --lib` -> exit `0` (**151/151** passed).
  - `cargo test --no-default-features --lib mcp_full::dispatch` -> exit `0` (**2/2** security confinement tests passed).
  - `BRANDING_HITS=0`, `PROHIBITED_HITS=0` across `crates/synth-audit`.
- **Release Builds & Atomic Live-Swap (existing `synth.exe` PIDs untouched):**
  - `synth-audit.exe --features native-imaging`: `20,558,336` bytes (installed to `C:\Users\Hp\AppData\Local\Programs\Webizen AI Synth\` and `C:\github\synth\target-prod\release\`).
  - `synth.exe` / `synth-mcp.exe` (`--features preview,native-ui`): `104,695,808` bytes (installed to both dirs).
  - Verified on `PATH`: **`CAPABILITIES=101`**, **`DRIVERS=5`**, `synth_audit_image_pack`, `synth_audit_probe_portal`, and `synth_audit_conform` (`quality`/`dossier`) present in `synth mcp-tools`.
- **Live Real-Asset Smoke Checks (all 5 completed in 24s total):**
  - `preflight emf_candidate-two-entries.emf --json` -> **PASS (`exit 0`, `emf_v4_q42emf64`, `entry_count: 2`, `metadata_blocks: 4`, `modes: [260]`, BLAKE3 index digest verified)**.
  - `preflight emf_candidate-header-crc.emf --json` -> **FAIL-CLOSED (`exit 1`, `emf_v4_structural_error:Crc`)**.
  - `probe-portal` on `transport-cassettes/site/pkg/portal/qualia.js` + `qualia_bg.wasm` -> **PASS (`exit 0`, 7/7 PBR/SSAO/HDR/shadow/sky/water exports verified, `wasm_sha256: d210d62e7878d1df0431e3780518592922f25d4e9cb76324f090482b5ee3ccbe`)**.
  - `conform ecopunk/.../claims.template.json --shapes dossier --json` -> **PASS (`exit 0`, 11 facts, 5 SHACL shapes, 0 violations)**.
  - `image-pack transport-cassettes/assets/game/hosts/truck-cab-ev800.10d --res 512 --aovs beauty,albedo,normal --workers 4` -> generated 24 view/AOV PNGs + `lightbox.png` (`828,190` bytes) + JSON/YAML receipts, honestly flagging untextured placeholder defects (`low-entropy-or-monochrome` across 8/8 albedo + 7/8 normal views, `flat-untextured-albedo` on `bottom/beauty`; `exit 1`).

---

## Remaining Notes & Live External Targets Disclosed Honestly
The following external runtimes were not launched live in this environment (protocol/unit/mock-tested only):
- Firefox / WebKit live WebDriver BiDi browser session (loopback mock WebSocket test passes).
- Live `C:\github\chora` sibling worker binary (loopback TCP JSON-line IPC test passes).
- Live Etalon headless Vulkan GPU render window (WGSL syntax, pass timing budget, and aux buffer diff unit tests pass).
- Live Aether native RSX window (AccessKit semantic tree & a11y audit unit tests pass).
- Full end-to-end dual-run receipt parity for the `ewm-v2` `.vibe` suites against `webizen-website` requires either resolving `publication/generated/world.q42` (e.g., static alias/file in `webizen-website`) or spawning `world_server.py` (legacy `.mjs` scripts were intentionally kept until full parity passes).
- Pre-existing unrelated warnings remain in root `synth` (`src/session_admission/mod.rs:110`, `src/production/qprod_pipeline/parity_harding_verify.rs:240`).
- Reload the `synth` MCP server in Antigravity to activate the 8 newly installed `synth_audit_*` MCP tools in live sessions.
