# Synth-Audit SOTA Implementation Plan

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)  
Full terms: [`LICENSE`](../LICENSE) and [Creative Commons Legal Code](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode).

---

## 1. Governance, Licensing & Hard Constraints

All work executed under this plan MUST satisfy every constraint below without exception:

1. **Zero-JavaScript Test Authoring & Pure-CDP Default:**
   - Test scripts and conformance suites are authored solely in **VibeScript (`.vibe`)**, evaluated via `qualiaDB`'s `vibe` crate (zero Node.js, npm, Playwright, or V8 required).
   - Default browser control uses pure native CDP (`DOM.*`, `CSS.*`, `Accessibility.*`, `Page.*`, `Network.*`, `Fetch.*`, `Input.*`, `Emulation.*`, `SystemInfo.*`, `Performance.*`, `Browser.*`, `Target.*`) with zero arbitrary `Runtime.evaluate` / `Runtime.callFunctionOn` calls.
   - Any runtime telemetry needed from WebGPU/WebGL2/WASM targets comes from a typed, read-only **Webizen Audit Telemetry Contract** (WP-3.1). A separately capability-leased `audit.browser.eval_readonly` mode may exist strictly for legacy third-party web pages, disabled by default and never silently invoked.
2. **No-ASCII / UTF-8+UTF-16 + CBOR-LD Policy:**
   - All textual files, manifests, shapes, and reports use UTF-8 (or UTF-16 where required). Binary semantic payloads inside `.10d`, `.q42`, `.hmc`, and `.qap` use deterministic CBOR / CBOR-LD (`CBLD`).
3. **7-Layer Multi-Scale Computational Hierarchy (`L0`–`L6`):**
   - Every `yaml-ld-q42/v2` manifest and receipt maps across `L0` (Continuum), `L1` (Rigid/Articulated PGA/XPBD/SKL2), `L2` (Soft-Body/Fluid), `L3` (Molecular/Chemical), `L4` (Cellular/Biological), `L5` (Ecological/Geomorphic), and `L6` (`L6QuantumPhysics` — encompassing quantum dynamics, quantum physics, and quantum chemistry).
4. **42 MiB Prolog Sentinel vs Streaming Container Budgets:**
   - The **42 MiB Prolog Sentinel** applies strictly to `.q42` symbolic reasoning hot-paths (`FixedArena` zero-heap evaluation).
   - Large binary media containers (`.10d`, `.hmc`, `.m64`, `.emf`, `.p64`) are verified via bounded streaming readers — never loaded unconditionally into RAM.
5. **Human-Rights Vocabulary:**
   - Protect the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)). Never use prohibited autonomy/political-absolutism terms flagged by the repository licensing rules; always use **human rights**, **human dignity**, **human agency**, **natural person**, **moral and material interests of the author**, **sanctuary / selfhood**, and **Permissive Commons**.
6. **Build & Process Isolation:**
   - ALWAYS set `$env:CARGO_TARGET_DIR = 'C:\github\_swarm\target-synth-audit'` (or a dedicated `_swarm` directory).
   - NEVER build into `C:\github\synth\target`, `target-studio`, or `target-prod`.
   - NEVER kill live `synth.exe`, `synth-mcp.exe`, or `world_server` on port `8800`.
   - NEVER commit, push, or publish without explicit user instruction.
7. **Un-Bypassable Human Review Gate:**
   - `AuditReceipt.human_review_status` MUST remain `"PENDING_HUMAN_REVIEW"` unless cryptographically verified by a natural-person reviewer's `QECP` (`Ed25519 + ML-DSA-87`) signature. No automated test run, AI agent, or CLI flag may self-approve human acceptance.
8. **Chora (MPL-2.0) Boundary:**
   - `C:\github\chora` (Servo-derived `webizen-WWW-engine`) remains a completely separate workspace and sibling worker process integrated solely over generic IPC. NEVER copy Qualia/Webizen code into `chora` or add `qualia-*`/`webizen-*` dependencies inside `chora`.
9. **Windows PowerShell 5.1 Compatibility:**
   - Verification commands use PowerShell 5.1 syntax (`;` and `$LASTEXITCODE`, never `&&` or `||`, no POSIX-only utilities).

---

## 2. Executive Objective & Baseline Inventory

### Objective
Transform `C:\github\synth\crates\synth-audit` (exposed as standalone `synth-audit`, `synth audit ...` CLI, and `synth_audit_*` MCP tools) from its initial v0.1 integration into a **comprehensive, general-purpose, state-of-the-art alternative to Playwright** that:
1. Beats Playwright on speed, determinism, zero-JS footprint, visual/accessibility verification, tracing, and multi-worker execution for general web applications.
2. Natively audits the entire ecosystem: `qualiaDB`, `etalon`, `hypermedia-production`, `Aether`, `webizen-website`, `synth`, `ecopunk`, `eco-intent`, `poiesis`, `wellfair`, `transport-cassettes`, and `qap-compiler`.
3. Enforces fail-closed **ShEx + N3Logic + SHACL** conformance across design specs, binary containers (`.hmc`, `.10d`, `.q42`, `.m64`, `.emf`, `.ktx2`, `.p64`, `.qac`, `.qap`, `.qar`), VibeScript programs (`.vibe`), and live browser / Etalon / Aether runtime telemetry.
4. Generates fast, multi-threaded **Diagnostic Imaging Packages** (multi-angle orthographic + oblique renders, multi-AOV modalities, parallel automated PNG triage, and a single labeled contact-sheet light-box) and enforces pre-scale **Anti-Placeholder PBR**, **Shared `AREF`/`INST` Sub-Assembly Reuse**, **1-Asset `QualiaPortal` PBR Capability Probe**, **3-Piece Golden Visual Benchmark**, and **193-Row Production Dossier (`ecopunk-model-claims-v2`)** gates before batch asset generation.

### Current Verified Baseline (Post-Incorporation)
- `cargo test --manifest-path c:\github\synth\Cargo.toml -p synth-audit`: 25/25 unit tests + live headless Chromium VibeScript E2E (`8.63s`, zero warnings).
- `synth-audit capabilities --json`: 80 `audit.*` capabilities registered.
- Real preflight smoke checks passed on `cotter-bend-river.hmc` (`QBDL`), `abs-cpi-canberra-quarterly.q42` (`Q42_v4`), and `eucalyptus-camaldulensis-rhizosphere.10d` (v2, `HOLO 0x0306`, `MAT5`, `SKL2`, `PROV`, `TXVR`).
- Root `cargo check --manifest-path c:\github\synth\Cargo.toml --no-default-features` exited `0` (zero warnings in `synth-audit`; 2 pre-existing warnings in unrelated `synth` modules).

### Adversarial Gap Inventory (Mapped to Files & Work Packets)

| Area / File | Key Verified Defects | Severity | Work Packet |
|---|---|---|---|
| `src/mcp_full/dispatch.rs`, `src/mcp_full/registry.rs`, `crates/synth-audit/src/cli.rs` | `dispatch.rs` calls `cli::run_cli_args` which prints human text via `println!` to stdout, corrupting MCP stdio JSON-RPC; throws away report output; `registry.rs` omits `"resolve"` and `"exposure"`. | P0 | WP-0.1 |
| `crates/synth-audit/Cargo.toml`, `src/vibe_host.rs` | Zero deps on `qualia-core-db`, `etalon`, `aether`, `asset-production-vibe`, `ciborium`, `rustls`. All 5 core `vibe::Host` primitives (`graph_query`, `graph_stage`, `graph_commit`, `aura_validate`, `pulse_publish`) unconditionally return `DiagCode::E300`. | P0 | WP-1.2, WP-1.3, WP-3.2 |
| `src/vibe_host.rs`, `src/browser/diagnostics.rs`, `src/browser/telemetry.rs`, `src/vibe_runner.rs` | Path traversal in `resolve_path`; unrestricted RCE in `audit.server.spawn`; `audit.assert.eq({})` passes silently; preflight/hygiene do not fail closed by default; `failed_requests()` & `console.assert` ignored by `assert_zero_errors`/`check_fail_fast`; `is_external_url` fails open on invalid URLs; cross-page fail-fast misattribution; orphaned handles on close; unbounded screenshot cache; `main()` skipped if any top-level stmt exists; no wall-clock timeout or soft assertions. | P0 | WP-0.2 |
| `src/browser/cdp.rs`, `src/browser/launcher.rs`, `src/browser/page.rs` | No `wss://` TLS; 10 ms read-timeout polling latency jitter; silent outbound frame drop on `WouldBlock`; unbounded `std::thread::spawn` per `Fetch.requestPaused`; stale `.synth-audit.lock` permanent DoS (no PID check); no Job Object / `PR_SET_PDEATHSIG` Chrome reaping; Linux Vulkan checks `lvp_icd`/`vk_swiftshader_icd` before hardware ICDs; macOS/Linux WebGL2 forced to SwiftShader; unconditional `--no-sandbox`; leftover `RUST_AUDIT_*`/`rust-audit` strings. | P0 | WP-0.3 |
| `src/browser/http.rs`, `src/browser/server.rs` | `http.rs` rejects `https://`; buffers multi-GiB responses in RAM; lacks redirects/decompression/pooling/multi-value headers/CRLF validation/WebSocket; `audit.http.request` drops custom headers. `server.rs` spawns unbounded threads; `probe_http_ok` uses `GET` instead of `HEAD`; missing ecosystem MIME types; no `ETag`/`304`/Ctrl-C/mirror-failover/1-byte-tamper fault simulator. | P0 | WP-1.1 |
| `src/browser/preflight.rs` | `.hmc` skips `ver==1`, flags, reserved zeroing, **whole-file CRC-32C (offset 36)**, CBOR TOC, entry SHA-256, `ontological_index.cborld`, ZIP `.hmc`, uncooked rasters. `.10d` checks 8/25 section types, slow bitwise CRC-32C, unchecked offset math, skips `MID2` length mismatch, `HOLO` bounds, `AREF`/`IOVR`/`INST`, `TXVR` finiteness, `MAT1..6`, static spurious `SKL2` guard, inner `PRV1`/`PROV`/`CBLD`, `non_render_ratio <= 0.15`. `.q42` accepts garbage/48 zero bytes. Missing `.m64`, `.emf`, `.p64`, `.qac`, `.qap`, `.qar`, `.vibe`, `yaml-ld-q42/v2`, `QECP-87`. Full-file RAM reads. Weak `scan_hygiene`. | P0 | WP-1.2 |
| `src/browser/dom.rs`, `src/browser/locator.rs`, `src/browser/input.rs`, `src/browser/browser.rs`, `src/browser/probes.rs` | No Shadow DOM piercing (dead `pierce: true` + full DOM dump every 60 ms); no `Target.setAutoAttach` (iframes/OOPIFs/Workers); `strip_html_to_text` leaks `<script>`/`<style>`; no `DOM.documentUpdated` invalidation; no strict locators/chaining/occlusion/stability checks; broken macOS `fill` & `<select multiple>`; incomplete keyboard table; `probe_system_gpu` doesn't report negotiated per-canvas WebGPU/WebGL2 adapter; no live rAF FPS histogram. | P0 | WP-2.1, WP-3.1 |
| `src/vibe_runner.rs` | `receipt_to_turtle` drops all steps/failures/URLs; `receipt_to_yaml_ld_q42` uses Rust `{:?}` `Debug` (invalid YAML), omits steps, `L0..L6`, digest, and `QECP` signature. | P1 | WP-1.3 |
| `src/browser/visual.rs`, `src/browser/route.rs`, `src/browser/telemetry.rs` | Heavy `HashSet<u32>` unique RGB; no ΔE2000/SSIM/heatmap/masks/golden/Harding `< 3 Hz` flash gate; hardcoded thresholds & crop not exposed. Recursive `O(P*T)` route glob matcher; no binary/header/Response-stage/unroute/`times`. `DownloadTracker` index bug; unbounded soak telemetry; no `encodedDataLength`. | P1 | WP-2.1, WP-2.2 |
| `src/codebase/*` | Stale `rust-audit` v0.1 fork; dropped `site.rs` & `ontology/{codebase,hc,spec,spec-shapes}.ttl`; `%TEMP%` race in `codebase/mod.rs:59`; only Rust/Python/WGSL (no `.vibe`/TS/JS/N3/TTL/ShEx/SPARQL/YAML-LD/GLSL); quadratic loop in `docs.rs:251`; name-only call pollution & missing `exposure-gaps.ttl` in `exposure.rs`; slow hashing in `inventory.rs`; narrow 8-domain `ontology/domains.ttl`; stale `compare.rs` comments. | P1 | WP-4.1 |
| Ecosystem E2E & Multi-Runtime | No `ewm-v2/*.mjs` parity; no `verify_corpus_hmc.py` parity; no Etalon headless GPU driver, Aether RSX AccessKit driver, Chora MPL worker driver, or WebDriver BiDi; no `wellfair`/`eco-intent`/`poiesis` conformance suites. | P2/P3 | WP-3.2, WP-5.1, WP-5.2 |

---

## 3. Normative 4-Stage Conformance Shapes Architecture (ShEx + N3Logic + SHACL)

Rather than duplicating ad-hoc validation in Python or custom Rust branches, `synth-audit` lifts every audited binary container, manifest, script, codebase scan, spec node, and runtime telemetry snapshot into a **single typed `NQuin48` audit graph** inside an in-process `qualia-core-db` session, and executes a **4-stage fail-closed pipeline**.

### 3.1 Existing Normative Assets & Engines Reused Directly
- **ShEx:**
  - `C:\github\qualiaDB\core-ontologies\v19-containers.shex` (`<ChronicleHMCShape>`, `<LivingPlaceSTEPShape>`, `<LivingFormSTEMEShape>`, `<WeaveCTHShape>`)
  - `qualia_core_db::modalities::logic::v19_shex_validator::validate_hmc_chronicle_n3` (already rejects `owl:Thing` and `owl:sameAs` fail-closed)
  - `C:\github\synth\src\model_validation\shex_n3_shacl.rs` (`verify_shex_shapemap_and_cyclic_topology`)
- **N3Logic:**
  - `C:\github\qualiaDB\core-ontologies\v19-n3logic-rules.n3`
  - `C:\github\qualiaDB\core-ontologies\p64-fundamentals-rules.n3`
  - `C:\github\qualiaDB\core-ontologies\v19-bridge.n3`
  - `C:\github\qualiaDB\core-ontologies\v19-nomenclature-lexicon.n3`
- **SHACL & Cross-Property Validators:**
  - `qualia_core_db::modalities::logic::shacl::validate::ShaclEngine`
  - `qualia_core_db::modalities::logic::shacl::shacl_compiler::ShaclCompiler`
  - `qualia_core_db::modalities::logic::geometry_asset_shacl::validate_geometry_manifest`
  - `qualia_core_db::bundle::ontological_validate::validate_ontological_index`
  - `qualia_core_db::container_10d::conformance::assert_layout_invariants`
  - `C:\github\qualiaDB\core-ontologies\{v19-shacl-shapes.n3, source-asset-licensing.n3, semantic-instrument-shapes.n3, natural-order-biometrics.shacl.n3, physical-anchor-custody.shacl.n3, synth-story-bible.shacl.n3}`
  - `C:\github\synth\src\model_validation\{plenum_readiness.rs, output_verify.rs, form_validator.rs}`
  - `C:\github\rust-audit\ontology\{spec.ttl, spec-shapes.ttl, hc.ttl, codebase.ttl}` (restored to `crates/synth-audit/ontology/`)

> **SPARQL Compatibility Rule:** Do not rely on `FILTER NOT EXISTS` in older SPARQL executors. Prefer `MINUS` and native `ShaclEngine` / `N3Logic` diagnostics for absence/negation checks.

### 3.2 Pipeline Execution Order

```mermaid
flowchart LR
  S1["Stage 1: Streaming Preflight & Fact Lifting"] --> S2["Stage 2: ShEx Topology & Union Gate"]
  S2 --> S3["Stage 3: N3Logic Cross-Asset Defect Rules"]
  S3 --> S4["Stage 4: SHACL Hard Gate & QECP Receipt"]
  S4 --> OUT["JSON + Step-Level Turtle + yaml-ld-q42/v2"]
```

1. **Stage 1 — Streaming Binary & Container Preflight (`lift.rs`):**
   - Validates `.10d`, `.hmc` (`QBDL` + ZIP), `.q42`, `.m64`, `.emf`, `.ktx2`, `.p64`, `.qac`, `.qap`, `.qar`, `.vibe`, `yaml-ld-q42/v2`, codebase ASTs, and live runtime telemetry via streaming `qualia-core-db` readers.
   - Emits deterministic RDF / `NQuin48` facts into the in-process audit graph (no blank nodes; every node uses a stable IRI or `did:`/`urn:`/`qualia://` identifier).
2. **Stage 2 — ShEx Structural & Streaming Topology Gate (`shex.rs`):**
   - Validates all `.hmc` Chronicle graphs against `v19-containers.shex`.
   - Verifies cyclic `AREF`/anatomy links, streaming `LoadedHmcPayload | WireframeStub` union completeness, and mandatory `.10d`/`.m64`/`.q42`/`.vibe` slots.
   - Fails closed on any `owl:Thing`, `owl:Nothing`, or `owl:sameAs`.
3. **Stage 3 — N3Logic Cross-Asset, Production & Runtime Defect Rules (`n3_rules.rs`):**
   - Evaluates declarative N3 rules that synthesize typed `audit:ForensicDefect` nodes with `audit:defectCode`, `audit:severity`, `audit:focusNode`, and `audit:remediationMorphism`.
   - Required rule set (minimum):
     1. **Missing TXVR scaling:** Textured `MAT5` (non-zero texture digests) without `TXVR 0x0412` → `audit:ForensicDefect("missing-txvr-scaling")`.
     2. **Spurious skeleton:** Static geomorphic, rigid, or celestial asset carrying `SKL2` or `SKL1` → `audit:ForensicDefect("spurious-skeleton")`.
     3. **Non-holographic `.10d`:** Missing `HOLO 0x0306`, raymarch steps `> 32`, or degenerate/non-finite AABB → `audit:ForensicDefect("non-holographic-10d")`.
     4. **Incomplete or uncooked `.hmc`:** Missing `manifest/ontological_index.cborld`, missing `manifest.q42.yaml` (`L0`–`L6`), missing `.q42`/`.m64`/`.vibe` (with no valid authorized `not_applicable_reason`), or uncooked `.png`/`.jpg` textures → `audit:ForensicDefect("incomplete-or-uncooked-hmc")`.
     5. **VibeScript error:** Bundled or audited `.vibe` with `vibe::check_program` diagnostics `> 0`, unresolved `capability.invoke` target, missing `requires [...]`, or stub handler → `audit:ForensicDefect("vibe-script-error")`.
     6. **Unattested maturity claim:** `commonsMaturityTier` ≥ `M2` with probabilistic-agent-only attestation or missing natural-person `QECP-87` signature → `audit:ForensicDefect("unattested-maturity-claim")`.
     7. **Runtime quality regression:** `backendRequested != backendSelected`, `softwareRasterizer == true` under hardware gate, `failedRequestCount > 0`, `consoleErrorCount > 0`, `externalEgressCount > 0`, `cpuSkinningFallback == true`, `initialPullRatio >= 0.15`, `fpsAvg < 60.0` on hardware gate, or `sceneEntropy < 2.5` → `audit:ForensicDefect("runtime-quality-regression")`.
     8. **Design-vs-implementation drift:** `spec:Node` at HEAD missing required `spec:implementedBy`, `spec:producesAsset`, or `spec:verifiedBy` link, or `spec:Revision` carrying unconfirmed `kind_AgentDrift` / `kind_OutOfScopeSubstitution` → `audit:ForensicDefect("design-spec-drift")`.
     9. **Untextured flat placeholder:** Asset lacking UV01/tangents/`MAT5` PBR texture maps (or authored via flat `load_assets_colored` instead of textured `load_texture_encoded`), `.vibe` scripts limited to 2-section `loft`/primitive boxes bypassing `hypermedia-production` CAD detailing (`bevel`, `inset`, `solidify`, `revolve`/`nurbs`, `extrude`, `subdivide_catmull_clark`, `compile_structural_frame`, `drill_hole_stack_and_thread`, `synthesize_enclosure_features`), PBR look-dev (`unwrap_slim`, `compute_mikktspace`, `cook_material_graph`, `bake_mesh_maps_cage`, `generate_mesh_mask`, `height_to_normal`, `validate_pbr_albedo`, `export_packed_texture_set`, `synth_hero_materials`, `synth_auto_realism`), eroded terrain (`erode_geomorphic_heightfield`), or botanical growth (`fspm_vascular_grow`), or failing Diagnostic Imaging entropy, silhouette coverage, or albedo-variance triage → `audit:ForensicDefect("untextured-flat-placeholder")`.
     10. **Monolithic SKU duplication / web budget breach:** Multi-SKU catalogue assets duplicating geometry instead of referencing shared `AREF`/`INST` mechanical sub-assemblies and shared `<= 2K` `MAT5` atlases, or exceeding web budgets (`< 25 MiB`/file, `< 250 MiB`/package, `<= 2048 px` texture cap) → `audit:ForensicDefect("monolithic-sku-duplication")` / `audit:ForensicDefect("web-budget-exceeded")`.
     11. **Unverified `QualiaPortal` PBR probe:** Asset family targeting `QualiaPortal` / `webizen-website` without a passing 1-asset runtime PBR/SSAO/HDR/shadow probe receipt pinned to the active WASM SHA-256 → `audit:ForensicDefect("unverified-portal-pbr-probe")`.
     12. **Unapproved batch scaling:** Bulk family generation (`> 3` assets) proceeding without a passing **3-Piece Golden Visual Benchmark** carrying Diagnostic Imaging triage + 4-stage conformance + verified natural-person `QECP-87` approval → `audit:ForensicDefect("unapproved-batch-scaling")`.
     13. **Incomplete or stale production dossier:** Missing/deleted rows from `ecopunk-model-claims-v2` catalogue `2026-10-24.2`, stale claims after source/binary SHA-256 changes, missing Diagnostic Imaging evidence links, or unassessed ecosystem reuse against `C:\github\poiesis` / `C:\github\eco-intent` → `audit:ForensicDefect("incomplete-or-stale-dossier")`.
     14. **Missing or invalid `.emf` wave profile:** `.hmc` or `.10d` asset declaring wave/optical/spectral profiles (`qdb:hasWaveProfiles` / `L0`–`L6` optical/EM/thermal strata) without a valid EMF v3 (`EmfV3DirectoryView`) or EMF v4 (`Q42EMF64`: 128B header + 128B directory + 8B TLV metadata + 64B-aligned payload envelope, Schema 134 `EmfObserverStandpoint` + epistemic band class with fail-closed `VIS_ONLY` enforcement), or failing header/directory CRC, bounds, padding, reserved-byte, or TLV checks → `audit:ForensicDefect("missing-or-invalid-emf")`.
4. **Stage 4 — Closed-World SHACL Hard Gate & Signed Receipt (`shacl.rs`):**
   - Executes `ShaclEngine` against composable, blank-node-free shape packs under `crates/synth-audit/ontology/shapes/`:
     - `hmc-production-shapes.shacl.ttl`
     - `vibe-runtime-shapes.shacl.ttl`
     - `spec-conformance-shapes.shacl.ttl`
     - `licensing-provenance-shapes.shacl.ttl`
     - `asset-quality-shapes.shacl.ttl` *(Phase 6 — `--shapes quality`)*
     - `dossier-conformance-shapes.shacl.ttl` *(Phase 6 — `--shapes dossier`)*
   - Any `ShaclSeverity::Violation` causes non-zero exit code and structured remediation output (matching `plenum_readiness.rs` remediation morphism cues).
   - Emits full JSON receipt, full step-level RDF Turtle, and valid `serde_yaml` `yaml-ld-q42/v2` with `L0`–`L6` hierarchy, SHA-256 digest, optional `QECP-87` signature, and immutable `PENDING_HUMAN_REVIEW`.

### 3.3 Starter Shape Pack Vocabulary

```turtle
@prefix sh:    <http://www.w3.org/ns/shacl#> .
@prefix xsd:   <http://www.w3.org/2001/XMLSchema#> .
@prefix audit: <https://ns.civics.au/synth-audit/core#> .
@prefix spec:  <https://ns.civics.au/synth-audit/spec#> .
@prefix qdb:   <https://ns.civics.au/qualiadb/core#> .
@prefix qhmc:  <https://ns.civics.au/qualiadb/hmc-index#> .
@prefix qprod: <https://ns.civics.au/qualiadb/production#> .
@prefix vibe:  <https://ns.civics.au/vibescript/runtime#> .

audit:HmcProductionShape a sh:NodeShape ;
  sh:targetClass qdb:ChronicleContainer ;
  sh:property audit:HmcCrcValidProp ;
  sh:property audit:HmcOntoIndexProp ;
  sh:property audit:HmcManifestQ42Prop ;
  sh:property audit:HmcQ42VaultProp ;
  sh:property audit:HmcNoUncookedRasterProp ;
  sh:property audit:HmcForensicDefectCountProp .

audit:HmcCrcValidProp a sh:PropertyShape ;
  sh:path audit:crc32cValid ;
  sh:datatype xsd:boolean ;
  sh:hasValue true ;
  sh:minCount 1 ;
  sh:message "HMC QBDL whole-file CRC-32C check failed." .

audit:HmcOntoIndexProp a sh:PropertyShape ;
  sh:path qhmc:hasOntologicalIndex ;
  sh:nodeKind sh:IRI ;
  sh:minCount 1 ;
  sh:message "HMC missing verifiable manifest/ontological_index.cborld." .

audit:HmcManifestQ42Prop a sh:PropertyShape ;
  sh:path audit:hasManifestQ42V2 ;
  sh:datatype xsd:boolean ;
  sh:hasValue true ;
  sh:minCount 1 ;
  sh:message "HMC missing yaml-ld-q42/v2 manifest declaring L0-L6 hierarchy." .

audit:HmcQ42VaultProp a sh:PropertyShape ;
  sh:path audit:hasQ42ProvenanceVault ;
  sh:datatype xsd:boolean ;
  sh:hasValue true ;
  sh:minCount 1 ;
  sh:message "HMC missing valid .q42 provenance/ontology vault." .

audit:HmcNoUncookedRasterProp a sh:PropertyShape ;
  sh:path audit:uncookedRasterCount ;
  sh:datatype xsd:integer ;
  sh:maxInclusive 0 ;
  sh:minCount 1 ;
  sh:message "HMC contains uncooked PNG/JPG rasters; cook to KTX2/SVT." .

audit:HmcForensicDefectCountProp a sh:PropertyShape ;
  sh:path audit:forensicDefectCount ;
  sh:datatype xsd:integer ;
  sh:maxInclusive 0 ;
  sh:minCount 1 ;
  sh:message "One or more N3Logic forensic defects were synthesized." .

audit:VibeScriptAuditShape a sh:NodeShape ;
  sh:targetClass vibe:ScriptArtifact ;
  sh:property audit:VibeDiagCountProp ;
  sh:property audit:VibeUnresolvedCapProp .

audit:VibeDiagCountProp a sh:PropertyShape ;
  sh:path audit:vibeDiagnosticCount ;
  sh:datatype xsd:integer ;
  sh:maxInclusive 0 ;
  sh:minCount 1 ;
  sh:message "VibeScript program has static check or parse diagnostics." .

audit:VibeUnresolvedCapProp a sh:PropertyShape ;
  sh:path audit:unresolvedCapabilityCount ;
  sh:datatype xsd:integer ;
  sh:maxInclusive 0 ;
  sh:minCount 1 ;
  sh:message "VibeScript references unregistered or stub capability." .

spec:ImplementedNodeConformanceShape a sh:NodeShape ;
  sh:targetClass spec:Node ;
  sh:property spec:ImplementedByProp ;
  sh:property spec:ProducesAssetProp ;
  sh:property spec:VerifiedByProp .

spec:ImplementedByProp a sh:PropertyShape ;
  sh:path spec:implementedBy ;
  sh:minCount 1 ;
  sh:message "Design spec:Node has no linked implementation symbol." .

spec:ProducesAssetProp a sh:PropertyShape ;
  sh:path spec:producesAsset ;
  sh:minCount 1 ;
  sh:message "Design spec:Node has no linked production artifact." .

spec:VerifiedByProp a sh:PropertyShape ;
  sh:path spec:verifiedBy ;
  sh:minCount 1 ;
  sh:message "Design spec:Node has no passing audit:Receipt verification." .
```

*(Note: Starter shapes above use named PropertyShapes — zero blank nodes — matching `ShaclCompiler` / `spec-shapes.ttl` conventions. Asset-class conditionals such as `.m64` matter profile or `SKL2` rig requirements are encoded in N3Logic rules or class-targeted `sh:NodeShape`s, allowing explicit authorized `audit:notApplicableReason` without silent omissions.)*

---

## 4. Phased Implementation Plan

### Cargo Feature Architecture (`crates/synth-audit/Cargo.toml`)
- Keep `default = ["ecosystem"]`.
- `ecosystem` enables `qualia-core-db` (streaming containers, ShEx/N3Logic/SHACL, `QECP`), `serde_yaml`, `ciborium`, `rustls`, `webpki-roots`, and optional sub-features `driver-etalon`, `driver-aether`, and `driver-chora`.
- Standalone pure-web builds can opt out via `--no-default-features` while `synth` root enables full `ecosystem` integration.

---

### Phase 0 — Stop the Bleeding (Correctness, Security & MCP Protocol)

#### WP-0.1 — Eliminate MCP Stdio Protocol Corruption
- **Goal:** Zero `println!` / stdout contamination on any MCP or library call path; return complete structured JSON reports.
- **Files:**
  - `C:\github\synth\crates\synth-audit\src\cli.rs`
  - `C:\github\synth\src\mcp_full\dispatch.rs`
  - `C:\github\synth\src\mcp_full\registry.rs`
- **Changes:**
  - Refactor `cli.rs` into structured library functions returning `Result<serde_json::Value, String>` (`execute_cli_args(&[String]) -> Result<Value, String>`). Only `src/main.rs` and `synth audit` CLI frontend write to stdout.
  - Update `dispatch.rs` (`synth_audit_browser_check`, `synth_audit_codebase`, `synth_audit_preflight`, `synth_audit_vibe`, `synth_audit_capabilities`) to call the non-printing library entry points and return full structured JSON reports.
  - Add `"resolve"` and `"exposure"` to `synth_audit_codebase` action enum in `registry.rs`.
- **Verification (PowerShell 5.1):**
  ```powershell
  $env:CARGO_TARGET_DIR = 'C:\github\_swarm\target-synth-audit';
  cargo test --manifest-path c:\github\synth\Cargo.toml -p synth-audit;
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE };
  cargo test --manifest-path c:\github\synth\Cargo.toml --no-default-features mcp_full
  ```
- **Gate:** Stdio JSON-RPC round-trip test invoking all `synth_audit_*` tools parses every stdout line as a single valid JSON-RPC frame and returns full report payloads (including `resolve` and `exposure`).

#### WP-0.2 — Sandbox `AuditVibeHost` & Close Silent-Pass Bugs
- **Goal:** Eliminate path traversal, arbitrary RCE, silent-pass assertions, ignored network errors, cross-page misattribution, leaks, and temp-file races.
- **Files:**
  - `C:\github\synth\crates\synth-audit\src\vibe_host.rs`
  - `C:\github\synth\crates\synth-audit\src\vibe_runner.rs`
  - `C:\github\synth\crates\synth-audit\src\browser\diagnostics.rs`
  - `C:\github\synth\crates\synth-audit\src\browser\telemetry.rs`
  - `C:\github\synth\crates\synth-audit\src\codebase\mod.rs`
- **Changes:**
  - Confine `resolve_path` to explicit configured `allowed_roots` (canonicalize + reject `..` and symlink escapes fail-closed).
  - Gate `audit.server.spawn` behind explicit `allow_spawn: bool` (default `false`) + program allowlist.
  - Fix `audit.assert.eq` to require BOTH `left` and `right` keys; add `assert_valid: bool` defaulting to `true` on `audit.preflight.inspect` and `audit.preflight.hygiene`.
  - Include `telemetry.failed_requests()` (`Network.loadingFailed`) and `kind == "assert"` (`console.assert`) in `assert_zero_errors` and `check_fail_fast`.
  - Make `is_external_url` fail closed (`true`) on unparseable URLs.
  - Bind `capability_invoke` fail-fast checking strictly to the target page handle's configured `FailFastPolicy` (remove non-deterministic global `HashMap` scan).
  - Remove/close orphaned `pages` and `contexts` inside `audit.browser.close`; replace unbounded `self.screenshots` with an explicit LRU + `audit.screenshot.drop`.
  - Replace `%TEMP%\synth_audit_default_domains.ttl` write in `codebase/mod.rs` with in-memory `load_domains_str`.
  - Fix `vibe_runner.rs`: make `fn main()` dispatch deterministic (error on ambiguous top-level statements + `fn main()` or execute explicitly), add wall-clock timeout + cancellation token, and add soft assertions (`audit.assert.soft` / `record_check`) producing full pass/warn/fail lists.
- **Verification:**
  ```powershell
  $env:CARGO_TARGET_DIR = 'C:\github\_swarm\target-synth-audit';
  cargo test --manifest-path c:\github\synth\Cargo.toml -p synth-audit --lib vibe_host;
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE };
  cargo test --manifest-path c:\github\synth\Cargo.toml -p synth-audit --lib telemetry
  ```
- **Gate:** Unit tests explicitly verify: path escape rejected, `spawn` denied by default, `assert.eq({})` fails, `Network.loadingFailed` & `console.assert` fail `assert_zero_errors`, malformed URL treated as external, per-page fail-fast isolation, concurrent `load_domains_or_default`, closed browser cleans contexts, LRU evicts old screenshots, wall-clock timeout aborts runaway scripts, and soft checks aggregate without aborting early.

#### WP-0.3 — Harden `cdp.rs` & `launcher.rs`
- **Goal:** Eliminate polling jitter, dropped frames, unbounded threads, zombie Chrome processes, stale cache locks, software-rendering misdetection, and leftover branding.
- **Files:**
  - `C:\github\synth\crates\synth-audit\Cargo.toml`
  - `C:\github\synth\crates\synth-audit\src\browser\cdp.rs`
  - `C:\github\synth\crates\synth-audit\src\browser\launcher.rs`
  - `C:\github\synth\crates\synth-audit\src\browser\page.rs`
  - `C:\github\synth\crates\synth-audit\src\browser\browser.rs`
  - `C:\github\synth\crates\synth-audit\src\browser\server.rs`
  - `C:\github\synth\crates\synth-audit\src\codebase\core\exposure.rs`
- **Changes:**
  - Enable TLS (`wss://`) in `tungstenite` via `rustls` (reusing `synth`'s `rustls` + `webpki-roots`).
  - Replace 10 ms read-timeout poll loop with wakeable non-blocking I/O (or `tokio` async transport); buffer outbound frames on `WouldBlock`/`TimedOut` until flushed (never drop).
  - Replace unbounded `std::thread::spawn` in `page.rs` (`Fetch.requestPaused`) and `server.rs` with bounded, joined worker pools drained cleanly on shutdown.
  - Add OS PID-liveness check on `.synth-audit.lock` (reclaim dead-PID locks safely).
  - Attach Windows Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) / Linux `PR_SET_PDEATHSIG` for guaranteed child Chrome reaping; replace brittle `sleep(...)` waits with bounded process-exit polling.
  - Fix Linux Vulkan ICD ordering: check hardware ICDs first, placing `lvp_icd.json` and `vk_swiftshader_icd.json` strictly as software fallbacks.
  - Enable hardware WebGL2 on macOS (Metal) and hardware Linux (Vulkan/GL) instead of unconditionally passing SwiftShader flags.
  - Make `--no-sandbox` opt-in (`allow_no_sandbox: bool`, enabled only when explicitly required in containerized CI).
  - Scrub all leftover `RUST_AUDIT_*` env vars and `rust-audit-*` temp prefixes (rename to `SYNTH_AUDIT_*` / `synth-audit-*`).
- **Verification:**
  ```powershell
  $env:CARGO_TARGET_DIR = 'C:\github\_swarm\target-synth-audit';
  cargo test --manifest-path c:\github\synth\Cargo.toml -p synth-audit -- --nocapture
  ```
- **Gate:** Stale-lock crash-recovery test passes; 200-request concurrent `page.route` stress test completes with bounded threads and zero dropped responses; ICD selection unit tests confirm hardware ICD priority on Linux/Windows/macOS; repo grep confirms zero `RUST_AUDIT_` leftovers.

---

### Phase 1 — Real Networking, Streaming QualiaDB Preflight & 4-Stage Conformance

#### WP-1.1 — Production HTTP/HTTPS Client & Mirror/Tamper Fault Simulator
- **Goal:** Full HTTPS/streaming HTTP client and hardened `StaticFileServer` with `verify_wave5a_cp5a.mjs` fault-injection parity.
- **Files:**
  - `C:\github\synth\crates\synth-audit\src\browser\http.rs`
  - `C:\github\synth\crates\synth-audit\src\browser\server.rs`
  - `C:\github\synth\crates\synth-audit\src\vibe_host.rs`
- **Changes:**
  - Upgrade `http.rs` with `rustls` HTTPS + `webpki-roots`, configurable redirects, gzip/br/zstd decompression, streaming body reader (bounded memory + optional disk spool), multi-value headers (`Vec<(String, String)>`), connect/read timeouts, strict CRLF header-injection rejection, connection pooling, and WebSocket client support.
  - Expose `headers`, `binary`/`base64`, `follow_redirects`, and `max_bytes` on `audit.http.request` (enabling `Range: bytes=0-63` from VibeScript).
  - Upgrade `server.rs` with bounded worker pool, request-line/header size limits, `HEAD` in `probe_http_ok`, full ecosystem MIME table (`.ktx2`, `.glb`, `.gltf`, `.pmtiles`, `.cborld`, `.exr`, `.mp4`, `.ogg`, `.opus`, `.woff2`, `.xml`, `.owl`, `.rdf`), `ETag`/`If-Range`/`If-None-Match`/`304`, configurable CORS (not hardcoded `*`), graceful Ctrl-C shutdown, and built-in **Mirror/Tamper Fault Simulator** (`/mirror/primary` 503, `/mirror/secondary` failover, `/mirror/tampered` deterministic 1-byte flip, latency throttling, `X-Webizen-Mirror` hop-cap headers).
- **Verification:**
  ```powershell
  $env:CARGO_TARGET_DIR = 'C:\github\_swarm\target-synth-audit';
  cargo test --manifest-path c:\github\synth\Cargo.toml -p synth-audit --lib http;
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE };
  cargo test --manifest-path c:\github\synth\Cargo.toml -p synth-audit --lib server
  ```
- **Gate:** HTTPS loopback test, Range/206/416, 503 failover, deterministic 1-byte tamper, CRLF-injection rejection, duplicate `Set-Cookie` preservation, and `HEAD` probe tests all pass.

#### WP-1.2 — Streaming `qualia-core-db` Preflight (100% `verify_corpus_hmc.py` Parity)
- **Goal:** Eliminate hand-rolled parser drift and RAM spikes; validate every ecosystem container format fail-closed.
- **Files:**
  - `C:\github\synth\crates\synth-audit\Cargo.toml`
  - `C:\github\synth\crates\synth-audit\src\browser\preflight.rs` (split into directory module `src/preflight/` when > 500 lines: `mod.rs`, `ten_d.rs`, `hmc.rs`, `q42.rs`, `ktx2.rs`, `archives.rs`, `vibe_check.rs`, `hygiene.rs`)
- **Changes:**
  - Wire `qualia-core-db` (`container_10d`, `bundle`, `q42`, `crypto::network::qecp`), `ciborium`, `serde_yaml`, `flate2`/`zstd`/`zip` under default `ecosystem` feature.
  - `.10d`: cover all 25 `SectionType`s, table/SIMD CRC-32C, checked arithmetic everywhere, strict `MID2` length match, `HOLO 0x0306` finite AABB + `seg_cnt <= 4096` + `wf_cnt <= 1024`, `AREF`/`IOVR`/`INST`, `TXVR 0x0412` finite `uv_tpm > 0.0`, `MAT1..MAT6` digest extraction + `require_txvr_when_textured`, `SKL2`/`SKL1` CRC + bone-weight validity + static geomorphic/rigid/celestial spurious-skeleton guard, inner `PRV1`/`PROV`/`CBLD` decoding, inter-section zero-padding check, `non_render_ratio <= 0.15`.
  - `.hmc`: verify `QBDL` `ver == 1`, `BUNDLE_FLAG_PAGE_ALIGN_4096`, reserved header zeroing (`40..64`), whole-file CRC-32C (offset 36), CBOR TOC decode, per-entry SHA-256, `manifest/ontological_index.cborld` via `validate_ontological_index`, embedded `.10d`/`.q42`/`.ktx2`/`.vibe` recursive checks, ZIP `.hmc` support, and uncooked PNG/JPG raster rejection.
  - `.q42`: validate header CRC, lexicon, superblock, segment bounds, and 42 MiB Prolog Sentinel (reject garbage/zeroed 48-byte files).
  - `.ktx2`: verify `mip_count <= 32`, `level_index` bounds, `blen > 0`, `boff + blen <= len`, `vk_format`, and supercompression payload.
  - Add inspectors for `.m64`, `.emf`, `.p64` (streaming bounded read!), `.qac`, `.qap`, `.qar`, `.vibe` (`vibe::check_program` + authenticity + `requires [...]`), `yaml-ld-q42/v2` (canonical `https://ns.civics.au/`, `L0`–`L6`, prohibited vocab, Windows path leaks), `.n3`/`.ttl`/`.shex`, and `QECP` (`Ed25519 + ML-DSA-87`) signatures/delegation chains.
  - Upgrade `scan_hygiene` to respect `.gitignore`, scan `.toml`/`.html`/`.wgsl`/`.py`/`.sh`/`.ps1`/`.md`/`.yaml`/`.ttl`/`.n3`/`.vibe`, and catch prohibited autonomy vocabulary, legacy namespaces (`qualiadb.org`, `ecopunk.org`), Windows drive leaks, empty/all-zero SHA-256s, unpinned refs, and hardcoded secrets.
- **Verification:**
  ```powershell
  $env:CARGO_TARGET_DIR = 'C:\github\_swarm\target-synth-audit';
  cargo test --manifest-path c:\github\synth\Cargo.toml -p synth-audit --lib preflight;
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE };
  cargo run --quiet --manifest-path c:\github\synth\Cargo.toml -p synth-audit -- preflight C:\github\eco-intent\cotter-bend-river\dist\cotter-bend-river.hmc --json
  ```
- **Gate:** Side-by-side comparison against `C:\github\webizen-website\tooling\ci\verify_corpus_hmc.py` matches on corpus; negative mutation tests catch corrupted `.hmc` CRC, bad `MID2`, missing `TXVR`, static `SKL2`, tampered `.q42`, uncooked PNG, invalid `.vibe`, and hygiene leaks — zero OOM on multi-GiB containers.

#### WP-1.3 — In-Process QualiaDB Host Binding, 4-Stage Conformance & Real Receipts
- **Goal:** Bind all 5 `vibe::Host` graph/validation primitives, ship the 4-stage ShEx/N3Logic/SHACL conformance engine, and fix receipt serialization.
- **Files:**
  - `C:\github\synth\crates\synth-audit\src\vibe_host.rs`
  - `C:\github\synth\crates\synth-audit\src\vibe_runner.rs`
  - `C:\github\synth\crates\synth-audit\src\conformance\{mod.rs, lift.rs, shex.rs, n3_rules.rs, shacl.rs}`
  - `C:\github\synth\crates\synth-audit\ontology\shapes\{hmc-production-shapes.shacl.ttl, vibe-runtime-shapes.shacl.ttl, spec-conformance-shapes.shacl.ttl, licensing-provenance-shapes.shacl.ttl}`
  - `C:\github\synth\crates\synth-audit\src\cli.rs`
  - `C:\github\synth\src\mcp_full\{registry.rs, dispatch.rs}`
- **Changes:**
  - Implement real `graph_query`, `graph_stage`, `graph_commit`, `aura_validate`, `pulse_publish` on `AuditVibeHost` backed by an in-process `qualia-core-db` session (42 MiB sentinel respected).
  - Build `src/conformance/` executing Stage 1–4 from Section 3.
  - Expose CLI `synth audit conform <target> --shapes <pack> --json`, MCP tool `synth_audit_conform`, and VibeScript capabilities `audit.conform.validate`, `audit.conform.lift`, `audit.conform.report`.
  - Fix `receipt_to_turtle` to emit complete step/failure/URL/result/provenance triples; fix `receipt_to_yaml_ld_q42` to serialize via `serde_yaml` (never `{:?}`), embedding full steps, `L0`–`L6`, SHA-256 receipt digest, optional `QECP-87` signature, and immutable `PENDING_HUMAN_REVIEW`.
- **Verification:**
  ```powershell
  $env:CARGO_TARGET_DIR = 'C:\github\_swarm\target-synth-audit';
  cargo test --manifest-path c:\github\synth\Cargo.toml -p synth-audit --lib conformance;
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE };
  cargo test --manifest-path c:\github\synth\Cargo.toml -p synth-audit --lib vibe_runner
  ```
- **Gate:** Conformance tests fail closed on: missing `.q42`/`.m64`/`.vibe`, uncooked PNG, missing `TXVR` on textured `MAT5`, spurious `SKL2`, `owl:sameAs`, `M2` probabilistic-only claim, `.vibe` syntax/stub error, runtime error, and unconfirmed design-spec drift; emitted YAML round-trips cleanly via `serde_yaml` and Turtle parses cleanly.

---

### Phase 2 — Beat Playwright on General Web Automation

#### WP-2.1 — Complete Pure-CDP DOM, Shadow DOM, OOPIF, Worker & Locator Engine
- **Goal:** Achieve strict Playwright parity (and better determinism) without JS eval.
- **Files:**
  - `C:\github\synth\crates\synth-audit\src\browser\{dom.rs, locator.rs, input.rs, browser.rs, page.rs, route.rs, telemetry.rs}`
  - `C:\github\synth\crates\synth-audit\src\vibe_host.rs`
- **Changes:**
  - Recursive `shadowRoots` + `contentDocument` piercing across CSS, ARIA, and text locators; eliminate 60 ms full-DOM dumps using targeted CDP queries + `DOM.documentUpdated` cache invalidation.
  - Enable `Target.setAutoAttach` for iframes, OOPIFs, WebWorkers, and SharedWorkers with session-routed commands.
  - Replace naive `strip_html_to_text` with a real HTML tokenizer ignoring `<script>`/`<style>`/comments and decoding numeric entities.
  - Strict locators (fail on `> 1` match unless `.first()`/`.nth()`/`.last()`), locator chaining, `.filter()`, `.and()`, `.or()`.
  - Full visibility (ancestor `display`/`visibility`/`opacity`, `clip-path`, `overflow`, `inert`, `disabled`, `pointer-events:none`, `aria-hidden`) + actionability checks (layout stability across frames + `DOM.getNodeForLocation` occlusion).
  - Cross-platform `fill` (`Meta+a` on macOS, verified final value), reliable `select_option` (value/label/index/multi/optgroup/ARIA listbox), complete W3C key/code/vk/modifier table + chord strings, `dblclick`, `hover`, `drag_to`, multi-touch pinch/swipe.
  - Add `aria_snapshot()` + AX tree diffing; auto-retrying `expect.*` assertions (`to_have_text`, `to_have_attribute`, `to_have_count`, `to_have_value`, `to_be_enabled`, `to_be_visible`).
  - Replace recursive `route.rs` glob matcher with linear/bounded iterative matcher; add binary/base64/file fulfill, custom headers, `requestStage: "Response"`, unroute, `times`, and `FetchAndTransform`.
  - Fix `DownloadTracker::wait_for_completion` correlation by download `guid` (not `list.get(after_count)`); record `encodedDataLength` & redirect chains; bound soak telemetry ring buffers.
  - Expose missing `Page` APIs to VibeScript: `wait_for_response`, `get_response_body`, `frames`, `cookies`, `storageState`, `dialogs`, `filechooser`, `clipboard`, `clock`, `device` presets, `extra_http_headers`, `offline`, `emulate_media`, `WebSocket`/`SSE`.
- **Verification:** Comprehensive fixture integration test suite covering Shadow DOM, nested iframes/OOPIFs, SVG, React controlled inputs, `<select multiple>`, disabled/obscured buttons, cross-platform chords, concurrent downloads, workers, and route tampering.

#### WP-2.2 — SOTA Visual, Performance, Trace & Parallel Runner
- **Goal:** Deterministic perceptual visual testing, deep trace/CWV diagnostics, and fast parallel VibeScript execution.
- **Files:**
  - `C:\github\synth\crates\synth-audit\src\browser\{visual.rs, probes.rs, trace.rs}`
  - `C:\github\synth\crates\synth-audit\src\runner.rs`
  - `C:\github\synth\crates\synth-audit\src\cli.rs`
- **Changes:**
  - Replace `HashSet<u32>` with 2 MiB `[u64; 1 << 18]` bitset for `unique_rgb`.
  - Add ΔE2000 + SSIM perceptual diff, diff-heatmap PNG generation, ignore masks, `--update-snapshots` golden baseline workflow, Harding `< 3 Hz` flash safety gate (OUT-05), WebP/EXR decoding, and VibeScript-configurable `SceneThresholds` + crop rects (`analyze_png_crop`).
  - Add `trace.rs`: `Page.startScreencast` + CDP action/event/network timeline bundle + HAR 1.2 export + Core Web Vitals (LCP, CLS, INP) + heap/DOM counters.
  - Add `runner.rs`: parallel multi-worker VibeScript test discovery, `--shard i/N`, `--retries`, flaky quarantine, JUnit XML + SARIF + `yaml-ld-q42/v2` outputs.
- **Verification:** Visual diff heatmap/mask/SSIM/Harding flash unit tests + 4-worker parallel shard integration test + trace/HAR round-trip test.

---

### Phase 3 — Typed Browser Telemetry Bridge & Multi-Backend `AuditDriver`

#### WP-3.1 — Webizen Audit Telemetry Contract
- **Goal:** Solve the browser telemetry blindfold cleanly while keeping test scripts 100% JS-free and default CDP free of arbitrary JS eval.
- **Files:**
  - `C:\github\synth\crates\synth-audit\src\telemetry_contract.rs`
  - `C:\github\webizen-website` (typed read-only telemetry emitter hook in engine, zero secrets)
  - `C:\github\synth\crates\synth-audit\src\vibe_host.rs`
- **Changes:**
  - Define versioned, read-only, typed **Webizen Audit Telemetry Contract** (CBOR/JSON over local loopback WebSocket or structured `<script type="application/json" id="webizen-audit-telemetry">` / `data-audit-*` mirror): negotiated WebGPU/WebGL2 adapter info, `selected_backend`, `requested_backend`, `crossOriginIsolated`, rAF frame-delta histogram (`avg_ms`, `p95_ms`, `p99_ms`, `max_ms`, `fps_avg`, `fps_min`), `meshesUploaded`, `placementsSubmitted`, physics substeps, vehicle telemetry, SKL2 GPU skinning counters (`cpu_skinning_fallback`, `cpu_uploaded_vertices`), LRU eviction count, federation Merkle/Range metrics, and camera state.
  - Optionally add `audit.browser.eval_readonly` behind explicit opt-in capability lease strictly for legacy third-party web pages (never used in ecosystem suites).
- **Gate:** Verified read-only contract round-trip against live browser canvas returning exact negotiated GPU adapter & live rAF histogram with zero `Runtime.evaluate`.

#### WP-3.2 — Unified `AuditDriver` Across All Ecosystem Runtimes
- **Goal:** Run identical `.vibe` test scripts across browsers and native QualiaDB/Etalon/Aether runtimes.
- **Files:**
  - `C:\github\synth\crates\synth-audit\src\driver\{mod.rs, chromium_cdp.rs, webdriver_bidi.rs, chora_ipc.rs, etalon_gpu.rs, aether_rsx.rs}`
- **Drivers:**
  1. **Chromium CDP + WebDriver BiDi:** Full modern browser matrix (Chromium, Firefox, WebKit).
  2. **Chora (MPL-2.0 sibling worker):** Generic IPC frame/input/DOM adapter (zero Qualia deps inside `C:\github\chora`).
  3. **Etalon Native Headless GPU (`driver-etalon`):** Offscreen rendering, `TIMESTAMP_QUERY` GPU pass timings, depth/normal/object-ID readback buffers, Prism WGSL validation.
  4. **Aether Native RSX (`driver-aether`):** AccessKit semantic tree locators + native input injection, enabling retirement of `C:\github\Aether\packages\playwright-tests`.
- **Gate:** Same `.vibe` smoke + visual/accessibility script passes on Chromium WebGPU, Chromium WebGL2, Etalon headless Vulkan, and Aether native RSX (where target applies).

---

### Phase 4 — Codebase & Design-Drift Intelligence

#### WP-4.1 — Upgrade `codebase/` From Stale `rust-audit` v0.1 to QualiaDB-Native
- **Goal:** Full multi-language semantic codebase auditing and live design-to-implementation drift detection.
- **Files:**
  - `C:\github\synth\crates\synth-audit\src\codebase\**`
  - `C:\github\synth\crates\synth-audit\ontology\{domains.ttl, codebase.ttl, hc.ttl, spec.ttl, spec-shapes.ttl}`
- **Changes:**
  - Restore `site.rs` and `ontology/{codebase,hc,spec,spec-shapes}.ttl`; wire in-process QualiaDB overlay + `.q42` compact store + `audit spec {ingest, record, log, blame, diff, drift, ask-gate, confirm}`.
  - Add tree-sitter extractors for **VibeScript (`.vibe`)**, TS/JS, N3/TTL/ShEx/SPARQL, YAML-LD, GLSL, and C/C++.
  - Fix `docs.rs` quadratic loop & reuse `.audit/manifest.ttl` incrementally; add mtime/size skip + binary exclusions in `inventory.rs`.
  - Fix `exposure.rs` module-qualified reachability (eliminate name-only cross-crate pollution), emit promised `exposure-gaps.ttl` (SHACL-validated), and fix `is_boilerplate_fn` hiding short domain morphisms.
  - Expand `ontology/domains.ttl` across PQC, GIS/geodesy, hydrology, ecology/flora/fauna, anatomy/pathology, acoustics/audio, quantum chemistry/DFT, thermodynamics, jural/deontic, fiduciary/tax, raymarching/HOLO, VibeScript, and Aether UI.
  - Replace stale `compare.rs` `QualiaDB v0.0.40.15` / `"UNVERIFIED"` comments with live QualiaDB vector checks.
- **Gate:** Incremental scan benchmark on `C:\github\qualiaDB`; `exposure-gaps.ttl` passes SHACL; `spec drift` test catches an unconfirmed `kind_OutOfScopeSubstitution` revision.

---

### Phase 5 — Full Ecosystem Suite Migration

#### WP-5.1 — Port `webizen-website/tests/ewm-v2/*.mjs` & `verify_corpus_hmc.py` to `.vibe`
- Port all 9 `ewm-v2` scripts (`verify_dual_backend`, `verify_wave1_zero_recompile`, `verify_wave2_cp2`, `verify_wave3_cp3`, `verify_wave4_cp4`, `verify_wave4_continuum`, `verify_wave5a_cp5a`, `verify_ux_controls_and_foliage`, `verify_open_world`) plus corpus verification into `.vibe` suites executed by `synth-audit`.
- Maintain dual-run receipt parity against existing `.mjs`/`.py` checks before deprecating Playwright/Node scripts.

#### WP-5.2 — Domain Conformance Suites
- Author `.vibe` + shape-pack suites for:
  - `wellfair` (clinical/DOID/HP anatomy & pathology containment),
  - `eco-intent` (botanical/rhizosphere/flora LODs & `auto-realism` contracts),
  - `poiesis` (engineered twins + `source-asset-licensing.n3` provenance).

---

### Phase 6 — Diagnostic Imaging Packages, Anti-Placeholder PBR Gates & Production Dossier Conformance

#### WP-6.1 — Multi-Threaded Diagnostic Imaging Package (`synth audit image-pack` / `synth_audit_image_pack` / `audit.imaging.capture_pack`)
- **Goal:** Cut visual review turnaround from slow sequential 2048×2048 renders and Chromium boots down to ~1–3 seconds per asset using a radiology-inspired **Diagnostic Imaging Package** (multi-angle + multi-AOV series, parallel CPU triage, single labeled contact-sheet light-box).
- **Reuse & Files:**
  - Reuses `VolumetricRenderer` / `PortalGpu` offscreen AOV rendering (`C:\github\synth\src\native_preview\mod.rs`) with a single reused GPU device per asset (no device tear-down between angles/AOVs; zero Chromium/WASM boot overhead).
  - Reuses/extends pure-Rust 5×7 bitmap header compositing (`C:\github\synth\src\story\previs_gpu\contact_sheet.rs`) and PNG analytics (`crates/synth-audit/src/browser/visual.rs`).
  - New module: `crates/synth-audit/src/imaging/{mod.rs, capture.rs, triage.rs, lightbox.rs}`, wired into `cli.rs`, `vibe_host.rs`, `src/mcp_full/{registry,dispatch}.rs`.
- **Capture Series:**
  - Default fast triage resolution: `512×512` (opt-in `--res 1024|2048` for final high-res review).
  - **8 standard turnaround perspectives:** `front`, `back`, `left`, `right`, `top`, `bottom`, `iso-front`, `iso-back`.
  - **Diagnostic AOV modalities** rendered over the same reused GPU context: `beauty`, `albedo`, `normal`, `orm`, `ao` (opt-in `shadow`, `indirect`).
  - **`.emf` Standpoint & Spectral Verification:** Enforces Schema 134 `EmfObserverStandpoint` (e.g., `HumanPhotopicD65`, rejecting non-visible standpoints fail-closed on `VIS_ONLY` containers) and optionally renders a false-color spectral/thermal AOV tile via `qualia_core_db::render::portal::emf_preview` / `thermal_emf` when an `.emf` accompanies the `.10d`/`.hmc`.
  - **Phase 6b Cross-Section Slices (opt-in `--slices`):** axial, sagittal, and coronal clip-plane cross-sections for verifying internal anatomical cavity containment and mechanical enclosure fitment.
- **Multi-Threaded Automated Visual Triage (`std::thread::scope` / bounded worker pool, `< 100 ms` per package):**
  - Runs across all captured PNGs in parallel before human/agent inspection:
    - Alpha silhouette coverage (`< 3%` invisible/tiny/off-origin) and border-edge clipping (cropped/oversized).
    - Shannon entropy + 2 MiB bitset unique RGB diversity (blank/solid/flat placeholder detection).
    - Albedo variance check (catches untextured flat RGBA box-loft placeholders immediately).
    - 2D connected-component island analysis on silhouette mask (flags detached/floating limbs, foliage, or hardware parts).
    - Black-void / NaN / sentinel-pixel checks, normal-inversion cues, and degenerate front-vs-back identical projection checks.
- **Outputs:**
  - Individual view/AOV PNGs + **one labeled "Light-Box" Contact Sheet PNG** with green/amber/red pass/warn/fail tile borders and burned-in defect tags (one image load reveals every angle and defect).
  - `diagnostic-imaging-receipt.json` + valid `yaml-ld-q42/v2` receipt with `L0`–`L6` mapping, asset SHA-256, and immutable `PENDING_HUMAN_REVIEW`.
  - Parallel batch mode (`--workers N`) pipelining GPU capture with multi-threaded PNG encoding, triage, streaming preflight, 4-stage conformance, and contact-sheet assembly across directories and `.hmc` containers.
- **Verification:** Synthetic fixture tests catching blank, clipped, flat-albedo, floating-island, and inverted-normal renders + real multi-view `.10d` capture producing a valid labeled light-box PNG and triage receipt in parallel mode.

#### WP-6.2 — 1-Asset `QualiaPortal` PBR / SSAO / HDR Technical Capability Probe (`synth audit probe-portal` / `audit.portal.probe_pbr`)
- **Goal:** Verify exact live runtime shading behaviour of the bundled `qualia_bg.wasm` / `webizen_world_bg.wasm` *before* authoring asset specs or batches — eliminating flat `load_assets_colored` assumptions.
- **Files:** `crates/synth-audit/suites/probes/portal_pbr_probe.vibe` + `crates/synth-audit/src/portal_probe.rs` (wired into CLI/MCP).
- **Changes:**
  - Pure-CDP + VibeScript single-asset calibration probe verifying:
    - UV01 + `load_texture_encoded(digest, mime, encoded, role, cutoff)` for `albedo`, `normal`, `orm`, and alpha-cutout textures.
    - SSAO (`set_screen_space_ao_sample_count`), HDR exposure (`hdr_exposure_compensation`), white balance (`set_white_balance`), shadows (`set_shadows_enabled`), sky presets (`set_sky_preset`), and water surface shading (`set_water_geometry` / `set_water_surface`).
    - Diagnostic Imaging visual diff between untextured baseline and PBR-mapped probe proving textures, normals, and AO visibly modulate the rendered frame.
  - Emits a signed/SHA-256-pinned `portal-pbr-probe-receipt.json` bound to the exact `qualia_bg.wasm` / `webizen_world_bg.wasm` digest.
- **Verification:** Probe executes cleanly against a live `QualiaPortal` / `webizen-website` build and fails closed if PBR textures do not visibly alter the shaded frame.

#### WP-6.3 — Anti-Placeholder PBR, Shared `AREF`/`INST` Sub-Assembly & 3-Piece Golden Visual Benchmark Gate
- **Goal:** Prevent mass generation of flat, untextured box-loft placeholders and enforce modular industrial reuse and visual quality sign-off *before* scaling across large catalogues (e.g., 218-SKU libraries).
- **Files:**
  - `crates/synth-audit/ontology/shapes/asset-quality-shapes.shacl.ttl` (`--shapes quality`)
  - `crates/synth-audit/src/conformance/{lift.rs, n3_rules.rs, shacl.rs}`
  - `crates/synth-audit/src/vibe_host.rs` (`audit.conform.benchmark_gate`)
- **Enforced Contracts:**
  - **Anti-Placeholder PBR Geometry & Material Contract:** Requires UV01 + `MikkTSpace` tangents, `MAT5` PBR texture maps (`albedo`/`normal`/`orm`) + `TXVR 0x0412` texel-density scaling, non-trivial silhouette/CAD detail (rejects un-beveled untextured box-loft placeholders flagged by Diagnostic Imaging triage), and optional `load_texture_encoded` runtime binding rather than `load_assets_colored`.
  - **`hypermedia-production` Authoring-Morphism Audit:** Inspects `.vibe` AST `capability.invoke` calls via `vibe_lang::extract_vibe` to catch production/hero/vocational scripts that only invoke `loft`/primitive boxes with flat RGBA colors while bypassing `manifold.md` CAD detailing (`bevel`, `inset`, `solidify`, `revolve`/`nurbs`, `extrude`, `subdivide_catmull_clark`, `compile_structural_frame`, `drill_hole_stack_and_thread`, `synthesize_enclosure_features`), `surface.md` PBR look-dev (`unwrap_slim`, `compute_mikktspace`, `cook_material_graph`, `bake_mesh_maps_cage`, `generate_mesh_mask`, `height_to_normal`, `validate_pbr_albedo`, `export_packed_texture_set`, `synth_hero_materials`, `synth_auto_realism`), eroded terrain (`erode_geomorphic_heightfield`), and botanical growth (`fspm_vascular_grow`), emitting exact remediation morphism hints.
  - **Shared `AREF`/`INST` Sub-Assembly & `<= 2K` Material Atlas Reuse:** Multi-SKU catalogues must reference shared canonical mechanical sub-assemblies via `AREF`/`INST` (e.g., ~25 shared ICD hardware assemblies) and shared `<= 2K` `MAT5` atlases (e.g., ~16 calibrated materials) instead of duplicating geometry across isolated scripts.
  - **Dual-Target Delivery & Web Budget Gates:** Enforces `<= 2048×2048` textures, `< 25 MiB` per `.10d`/asset file, and `< 250 MiB` total web package budget under web delivery profiles, plus optional 1:24 printable DFM manifold/wall-thickness checks (per Plan `00`) when a fabrication target is declared.
  - **3-Piece Golden Visual Benchmark Gate:** Blocks batch scaling beyond 3 assets in a family until a 3-piece benchmark set passes Diagnostic Imaging triage + 4-stage conformance + natural-person `QECP-87` approval:
    1. 1 flagship vehicle/rack assembly,
    2. 1 hero module/cassette (bevels, recessed panels, hardware detail, baked `<= 2K` PBR maps, articulated parts), and
    3. 1 biome slice (real eroded heightfield via `erode_geomorphic_heightfield`, reused `eco-intent` flora + `poiesis` landmark, PBR terrain/road/water, SSAO/HDR lighting).
- **Verification:** Negative tests fail flat untextured box-loft `.10d`, `> 2048 px` textures, `> 25 MiB` web assets, and unapproved `> 3`-asset batch manifests; compliant benchmark fixture passes.

#### WP-6.4 — 193-Row Production Dossier (`ecopunk-model-claims-v2`) & Source-Traced Asset Plan Conformance
- **Goal:** Enforce full traceability from source engineering documents and structured asset plans (`specs/asset-plans/00`–`06`) through the canonical 193-row per-model dossier (`ecopunk-model-claims-v2`, catalogue `2026-10-24.2`) to rendered Diagnostic Imaging evidence.
- **Files:**
  - `crates/synth-audit/ontology/shapes/dossier-conformance-shapes.shacl.ttl` (`--shapes dossier`)
  - `crates/synth-audit/src/conformance/{dossier.rs, lift.rs, n3_rules.rs, shacl.rs}`
  - `crates/synth-audit/src/vibe_host.rs` (`audit.conform.dossier`)
- **Enforced Checks:**
  - Parses `claims.json` (`ecopunk-model-claims-v2`, preserving pinned catalogue version `2026-10-24.2` & SHA-256) and lifts all row families (`ID`, `KN`, `SRC`, `GEO`, `MAT`, `RIG`, `ANIM`, `SIM`, `PERF`, `REV`, `PKG`) — fails closed on any deleted row or empty repeated-case inventory.
  - Verifies source-traced `specs/asset-plans/` completeness (`00` rendering/MAT5/budget contract, `01` shared `AREF`/`INST` sub-assembly library, `02` vehicles/racks, `03` intermodal hosts, `04` complete SKU matrix with Hero/Vocational/Standard tiers, `05` biomes/landmarks/flora/roads/water/weather, `06` completion & visual acceptance ledger).
  - Checks artifact SHA-256 freshness — automatically reopens/flags affected claims when `.10d`, `.hmc`, `.m64`, `.vibe`, or material digests change.
  - Validates declared reuse links against existing `C:\github\poiesis` and `C:\github\eco-intent` repositories rather than duplicating assets.
  - Requires bound Diagnostic Imaging Package receipts for visual-acceptance (`REV`) rows and enforces immutable `PENDING_HUMAN_REVIEW` unless verified by natural-person `QECP-87` signature.
- **Verification:** Tests catch deleted catalogue row, stale claim after asset byte change, missing `REV` Diagnostic Imaging link, and unconfirmed human approval claim; complete valid dossier fixture passes.

#### WP-6.5 — Full `.emf` (v3 / `Q42EMF64` v4 / Schema 134) & `.qac` Wave-Profile Pipeline Verification
- **Goal:** Ensure every asset production pipeline genuinely produces valid, standards-compliant `.emf` (and `.qac`) wave profiles rather than omitting them or passing only a minimal 64-byte magic check.
- **Files:**
  - `crates/synth-audit/src/browser/preflight/{formats.rs, hmc.rs}`
  - `crates/synth-audit/src/conformance/{lift.rs, shex.rs, n3_rules.rs, shacl.rs}`
  - `crates/synth-audit/ontology/shapes/hmc-production-shapes.shacl.ttl`
- **Changes:**
  - Upgrade `inspect_emf_file` / `inspect_emf_bytes` from the current 64-byte `EMF\0`/`EMF1` stub to full streaming validation using:
    - `qualia_core_db::q42::field_envelope` (**EMF v4 `Q42EMF64`:** 128B header + 128B directory + 8B TLV metadata + 64B-aligned payload envelope, header/directory CRCs, payload digests, zero reserved/padding bytes, non-overlapping bounds, modes `MODE_INSTANTANEOUS_E_B_V1`, `MODE_POLARIMETRIC_RAY_V1`, `MODE_SAMPLED_SPECTRUM_V1`, `MODE_BIOELECTRIC_DIPOLE_V1`), and
    - `qualia_core_db::bundle::stream::formats::emf_v3::EmfV3DirectoryView` (**EMF v3:** header/directory/extension tail + PCM closure).
  - Enforce **EMF Schema 134** epistemic band classes (`VIS_ONLY`, `BIOPHYSICAL_PROSPECT`, `CalibratedMeasurement`, `EMPIRICAL`, `MODEL_ESTIMATE`, `HYPOTHESIS`, `COUNTERFACTUAL`, `FICTIONAL`) and fail-closed rejection of non-visible `EmfObserverStandpoint`s on `VIS_ONLY` containers.
  - Upgrade `hmc.rs` and `conformance/lift.rs` to track `has_emf_entry` and `has_qac_entry`, stream-validate every embedded `.emf` entry inside QBDL/ZIP `.hmc` containers, emit `qdb:hasWaveProfiles`, `audit:hasValidEmfProfile`, and `audit:emfEpistemicClass` facts, and enforce them across Stage 2 ShEx (`<LivingFormSTEMEShape>` `qdb:hasWaveProfiles`), Stage 3 Rule 14 (`missing-or-invalid-emf`), and Stage 4 SHACL.
  - Run `inspect_emf_bytes` directly against `qualia-core-db`'s existing golden and adversarial malformed `.emf` fixture suites (`C:\github\qualiaDB\crates\qualia-core-db\src\q42\field_envelope\fixtures\{candidate,malformed}\emf_candidate-*.emf` and `adversarial_vectors/fixtures/{golden,malformed}/emf-*`).
- **Verification:** 100% pass on all `qualia-core-db` golden `.emf` fixtures, 100% fail-closed rejection on all malformed `emf_candidate-*.emf` vectors (header/directory CRC, payload overlap, padding, reserved bytes, TLV zero-key/padding/reserved, truncated, unknown codec, count overflow), plus `.hmc` round-trip tests catching missing or corrupted embedded `.emf` entries.

---

## 5. Milestone Verification Matrix & Definition of Done

| Phase | Mandatory Automated Gate | Zero-JS / Governance Check |
|---|---|---|
| Phase 0 | `synth-audit` tests + MCP stdio JSON-RPC framing test + 200-req route stress + stale-lock recovery + Linux/macOS/Windows GPU flag tests | `synth_audit_src_contains_zero_js_eval_calls` passes; zero `RUST_AUDIT_*` leftovers |
| Phase 1 | HTTPS/Range/503/failover/tamper tests + full corpus parity vs `verify_corpus_hmc.py` + negative mutation suite + 4-stage ShEx/N3/SHACL tests + valid `serde_yaml`/Turtle receipts | 42 MiB sentinel enforced on `.q42`; streaming reads on `.hmc`/`.p64`; `PENDING_HUMAN_REVIEW` immutable |
| Phase 2 | Shadow DOM/OOPIF/Worker/strict locator/actionability/keyboard/download fixtures + perceptual visual diff/Harding flash tests + 4-worker parallel shard + trace/HAR round-trip | Zero Node.js/Playwright binaries invoked |
| Phase 3 | Live Webizen telemetry contract test + cross-driver `.vibe` suite (Chromium WebGPU, WebGL2, Etalon headless Vulkan, Aether native RSX) | Zero `qualia-*` deps inside `C:\github\chora` |
| Phase 4 | Incremental `qualiaDB` codebase scan + `.vibe`/N3/TTL/TS/GLSL extraction + SHACL-valid `exposure-gaps.ttl` + `spec drift` test | Named blank-node-free shapes |
| Phase 5 | Dual-run receipt parity on all 9 `ewm-v2` gates + corpus + `wellfair`/`eco-intent`/`poiesis` domain suites | Final independent adversarial review passes with zero open P0/P1 defects |
| Phase 6 | `image-pack` 8-view/multi-AOV (incl. Schema 134 `.emf` standpoint/spectral tile) + parallel triage + labeled light-box PNG + batch `--workers N` + `probe-portal` live PBR/SSAO/HDR proof + `--shapes quality` anti-placeholder/`hypermedia-production` morphism audit/budget/DFM/`AREF`/`INST`/3-piece benchmark gate + `--shapes dossier` 193-row freshness & reuse gate + `.emf` v3/`Q42EMF64` v4/Schema 134 & adversarial fixture suite | Single-device reuse (no Chromium for native imaging); `VIS_ONLY` rejects non-visible standpoints fail-closed; `PENDING_HUMAN_REVIEW` immutable; natural-person `QECP-87` required before batch scaling |

**Overall Definition of Done:** Every work packet `WP-0.1` through `WP-6.5` has passing executed evidence (recorded with exact commands, exit codes, and artifact paths), zero warnings in `crates/synth-audit`, zero open P0/P1 findings in a final adversarial audit pass, and zero unapproved commits or human-review sign-offs. (`WP-0.1`–`WP-5.2` are implemented and verified; `WP-6.1`–`WP-6.5` form the next planned expansion phase.)
