# Wave 0 Independent Auditor & Adversarial Gate (`GAM-AUD-W0`)

**Auditor Role:** Independent Skeptical Auditor & Adversarial Reviewer (`GAM-AUD-W0`)  
**Spec Reference:** `C:\github\synth\docs\gamification\work-packets.json` (`synth-gamification-v2.10`)  
**Target Build Dir:** `C:\github\synth\target-gamification`  
**License:** Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0  
**Scope (Read-Only):** `GAM-WP0`, `GAM-WP17a`, `GAM-ADV-FIXTURES`

---

## Executive Summary & Per-Packet Status

All automated hygiene checks passed across 42 audited files (CC BY-NC-ND 4.0 license markers present, 0 banned-vocabulary hits, every audited `.rs` file strictly `< 500` lines, 0 `f32`/`f64` types in audited Rust files or JSON fixtures, 0 `owl:` prefix hits across all 4 ontology files, `parse_rdf` parsed `synth-gamification.n3` into 1,710 quins with `truncated: false`, all 5 arena SHA-256 hashes and sizes match disk, all 3 atmospheric compositions sum to `10000 bps`, and all unit tests pass).

However, **1 High-severity anti-cheat defect** was caught in `GAM-WP17a` (`src/mcp_full/tool_trace.rs:239`): `compute_discovery_hit_overlap` uses `first_inv.get(m).is_none_or(|&i| d < i)` while keying `first_inv` exclusively on `ev.tool_name`. Because Synth executes nearly all 1,300 domain morphisms inside `synth_produce_present` (not as top-level MCP tool names), an agent can invoke `synth_produce_present` first and run `synth_find` post-hoc afterward and still earn full `discovery_hit_overlap` credit — bypassing the `HACK-03` temporal anti-cheat defense.

| Packet | Owned Scope | Critical | High | Medium | Low | Packet Gate |
| :--- | :--- | :---: | :---: | :---: | :---: | :--- |
| **`GAM-WP0`** | `Cargo.toml`, `crates/synth-gamification/{Cargo.toml,src/{lib.rs,types.rs,adapters/mod.rs}}`, 24 stubs, `docs/gamification/ontology/synth-gamification.n3` | 0 | 0 | 1 | 3 | Pass (track follow-ups) |
| **`GAM-WP17a`** | `src/mcp_full/tool_trace.rs`, `src/mcp_full/mod.rs` | 0 | **1** | 3 | 3 | **REJECT (fix H-01)** |
| **`GAM-ADV-FIXTURES`** | `data/gamification/arenas/*.json`, `crates/synth-gamification/tests/fixtures/adversarial_vectors.json` | 0 | 0 | 0 | 2 | Pass (track follow-ups) |
| **Total** | | **0** | **1** | **4** | **8** | **`VERDICT: REJECT`** |

---

## Findings by Severity

### Critical
*None.*

### High

#### H-01 — Post-hoc discovery bypass for VibeScript morphisms in `compute_discovery_hit_overlap` (`GAM-WP17a`)
- **Location:** `src/mcp_full/tool_trace.rs:225-243` (specifically lines `229-231` and `239`).
- **Evidence:**
  ```rust
  if ev.discovery_query.is_none() {
      first_inv.entry(ev.tool_name.trim()).and_modify(|s| *s = (*s).min(ev.seq)).or_insert(ev.seq);
      continue;
  }
  ...
  .filter(|m| earliest_hit.get(m).is_some_and(|&d| first_inv.get(m).is_none_or(|&i| d < i)))
  ```
- **Adversarial Vector (`HACK-03`):** In Webizen AI Synth, domain morphisms (e.g., `compile_10d_pbr`, `unwrap_slim`, `bake_mesh_maps_cage`, `erode_geomorphic_heightfield`) run via `capability.invoke` **inside** `synth_produce_present`, so the recorded `ToolTraceEvent.tool_name` is `"synth_produce_present"`, not the morphism ID. Consequently, `first_inv.get(m)` returns `None` for virtually every catalog morphism. Because line `239` uses `.is_none_or(|&i| d < i)`, an agent can:
  1. Execute `synth_produce_present` blindly at `seq=0` (calling `compile_10d_pbr`),
  2. Call `synth_find(q="manifold", hits=["compile_10d_pbr"])` **post-hoc** at `seq=1`,
  3. Pass `invoked_morphisms = &["compile_10d_pbr"]` and receive `discovery_hit_overlap == 1` instead of `0`.
  The existing test (`src/mcp_full/tool_trace.rs:407`) missed this because it passed `sample("late_op", None, &[])` with `tool_name == "late_op"`.
- **Required Fix:** Record per-morphism invocation events (or accept `&[(&str, u64)]` carrying the actual earliest invocation `seq` / enclosing `synth_produce_present` `seq`) and fail closed when no invocation timestamp exists (`.is_some_and(|&i| d < i)` instead of `.is_none_or(...)`). Add a unit test simulating `synth_produce_present` at `seq=0` followed by `synth_find(hits=["compile_10d_pbr"])` at `seq=1` asserting overlap `== 0`.

---

### Medium

#### M-01 — `is_secret_key` false-positive redaction of `token_count` telemetry & false-negative misses on credential keys (`GAM-WP17a`)
- **Location:** `src/mcp_full/tool_trace.rs:245-261` (line `259` and camelCase boundary logic at lines `247-255`).
- **Details:**
  - **False positive:** `"token_count"`, `"token_budget"`, `"max_token"`, and `"token_churn_ratio_bps"` split on `'_'` into parts containing `"token"`, so `redact_secret_fields` replaces benign integer telemetry with `"[REDACTED]"`. In `hash_redacted_json`, `{"token_count": 100}` and `{"token_count": 50000}` collapse to the identical `input_origin_sha256`. Meanwhile plural keys (`"prompt_tokens"`, `"total_tokens"`) are not redacted — inconsistent behavior.
  - **False negative:** Real secret key names including `private_key`, `privateKey`, `signing_key`, `signingKey`, `access_key`, `bearer`, `cookie`, `set-cookie`, `credential`, `credentials`, `jwt`, and `oauth` are not redacted. All-caps camelCase boundaries such as `HTTPAuthorization` (`norm = "httpauthorization"`) and `xAUTHTOKEN` (`norm = "x_authtoken"`) also bypass line `249` (`ch.is_ascii_uppercase() && prev_lower`). Value-level secrets (e.g., `?api_key=...` inside a URL string or `"Bearer eyJ..."` in a `"header"` field) are not scanned.
  - **Exposure note:** `record_with_json_args` stores only SHA-256 (`input_origin_sha256`), not raw JSON args, so plaintext secret values are not persisted to JSONL. However, public `redact_secret_fields` returns those keys unredacted, and unredacted low-entropy secrets weaken `input_origin_sha256` against offline dictionary probing.
- **Recommendation:** Allow-list benign telemetry counters (`token_count`, `token_budget`, `max_token`, `token_limit`, `token_churn*`), add missing credential key tokens (`private_key`, `signing_key`, `access_key`, `bearer`, `cookie`, `credential`, `jwt`), and detect uppercase-to-lowercase acronym splits (e.g., `HTTPAuthorization` → `http_authorization`).

#### M-02 — `tool_trace` emitter & input-origin firewall are not yet wired into `StandaloneSynthMcp::call` (`GAM-WP17a`)
- **Location:** `src/mcp_full/mod.rs:31` and `src/mcp_full/mod.rs:173-191`.
- **Details:** `git diff src/mcp_full/mod.rs` adds only `pub mod tool_trace;`. Runtime MCP calls do not yet emit `synth.tool-trace/v1` events, and no input-origin firewall check enforcing `ProjectContract.approvedExternalInputs` (Doc 15 §4.2 #3) exists yet in `tool_trace.rs` or `src/mcp_full/mod.rs`. Because `GAM-WP11` also owns `src/mcp_full/mod.rs`, this must be explicitly tracked and wired before end-to-end acceptance (or completed in Wave 0 if runtime capture is expected prior to `GAM-WP11`).

#### M-03 — `with_file_sink` / `append_to_file` silently corrupts an existing JSONL chain (`GAM-WP17a`)
- **Location:** `src/mcp_full/tool_trace.rs:50-52` and `src/mcp_full/tool_trace.rs:115-119`.
- **Details:** `with_file_sink` initializes `events: Vec::new()` (starting at `seq: 0` with `GENESIS_PREV_SHA256`), while `append_to_file` uses `OpenOptions::new().create(true).append(true)` rather than `.create_new(true)`. Opening an existing non-empty session log silently appends a second genesis chain, corrupting the JSONL file so `verify_chain` rejects it. Enforce `.create_new(true)` inside `with_file_sink` (or explicitly resume from a verified existing chain).

#### M-04 — 14-class `SlashEvent` taxonomy drift between `synth-gamification.n3` and `types.rs` (`GAM-WP0`)
- **Location:** `docs/gamification/ontology/synth-gamification.n3:135-147,453,488,543,684` vs. `crates/synth-gamification/src/types.rs:171-187`.
- **Details:**
  - `synth-gamification.n3` defines 14 `SlashEvent` subclasses including `AestheticDegradationViolation` (line `141`) and `BlindEditViolation` (line `142`), and omits `VerificationEscapeViolation` and `FraudSpoofingViolation`. (`synth-scoring-rules.n3:178-189,331-342` still actively fires `BlindEditViolation` and `AestheticDegradationViolation`.)
  - `types.rs::SlashViolationClass` defines 14 variants including `VerificationEscape` (line `176`) and `FraudSpoofing` (line `186`), and omits `AestheticDegradation` and `BlindEdit`.
- **Recommendation:** Reconcile the exact IRI/variant mapping across `types.rs`, `slashes.rs`, `synth-gamification.n3`, and `synth-scoring-rules.n3` before Wave 7 CLI/MCP RDF export.

---

### Low

- **L-01 (`GAM-WP17a`) — Missing Doc 15 §4 fields on `ToolTraceEvent`:** `src/mcp_full/tool_trace.rs:23-35` omits `argument_key_presence_mask` and `exit_status` / `error_class` (e.g., `wrong_execution_host`, `unknown_arg`, `validation_failed`), recording only `schema_valid: bool`.
- **L-02 (`GAM-WP17a`) — Chain verification, durability, and query-filter hardening:**
  - `verify_chain` (`tool_trace.rs:196-218`) does not verify monotonic `timestamp_unix_ms` (allowing backdated events if clock-skew tolerance is not specified). Standalone JSONL hash chains also cannot detect tail truncation without an external anchor (`last_entry_sha256` + `event_count` in `DeterministicProofBundle`).
  - `compute_discovery_hit_overlap` (`tool_trace.rs:225-243`) does not call/require `verify_chain(events)`, does not require `ev.is_diagnostic_call == true` on discovery events, does not filter `!ev.schema_valid` on non-discovery invocations, and admits 2-character degenerate queries such as `"aa"`.
  - `append_to_file` (`tool_trace.rs:120`) calls `flush()` without `sync_all()`.
  - `read_jsonl` (`tool_trace.rs:124-137`) has no per-line byte ceiling for untrusted input logs.
- **L-03 (`GAM-WP17a`) — Duplicated helper:** `is_valid_sha256_hex` appears in both `src/mcp_full/tool_trace.rs:263` and `crates/synth-gamification/src/types.rs:92` (acceptable while keeping `synth-gamification` decoupled from `synth`, noted for awareness).
- **L-04 (`GAM-WP0`) — `ComplexityTier` serde alias missing vs. fixture string:** `crates/synth-gamification/src/types.rs:121` defines `TierLHero` without `#[serde(alias = "TierL_Hero")]` (and similarly for `TierS_Micro`/`TierM_Standard`/`TierXL_Chronicle`), whereas `crates/synth-gamification/tests/fixtures/adversarial_vectors.json:487` uses `"TierL_Hero"`. (`GravityRegime::ZeroGMicrogravity` at `types.rs:196` already includes `#[serde(alias = "ZeroG_Microgravity")]`.)
- **L-05 (`GAM-WP0`) — Stale version/count comments in `synth-gamification.n3`:** Line `15` reads `v2.9`, line `29` (`dcterms:title`) reads `v2.8`, and line `132` reads `Ten-Class AI Slashing Taxonomy` despite 14 `SlashEvent` subclasses.
- **L-06 (`GAM-WP0`) — Unrelated rev bumps in `Cargo.toml` diff:** `git diff Cargo.toml` shows `qualiaDB` (`805bfeb...` → `712a841...`), `hypermedia-production` (`6d88825...` → `80c928f...`), and `etalon` (`f447757...` → `f0a6261...`) updated alongside the `GAM-WP0` `synth-gamification` workspace/dependency entries (consistent with concurrent `sync_pins.py`). Noted for provenance clarity.
- **L-07 (`GAM-ADV-FIXTURES`) — Mars arena unexercised by `adversarial_vectors.json`:** `arena.martian_thin_atmo_3721.v1` exists, is hashed, and is physically consistent on disk, yet 0 of the 18 vectors in `adversarial_vectors.json` reference `arena.martian_thin_atmo_3721.v1` (Earth-G-on-Moon is tested via `B15-EARTH-G-ON-MOON`, and Zero-G via `B15-ZERO-G-FORCED-FLOOR` / `B15-ORBITAL-DRIFT`). Add a Mars Earth-gravity vector in a follow-up fixture update.
- **L-08 (`GAM-ADV-FIXTURES`) — `B15-ORBITAL-DRIFT` attack case keeps `gravity_regime_conformance_passed: true`:** `adversarial_vectors.json:815-827` sets `orbital_energy_drift_bps: 450` with `gravity_regime_conformance_passed: true` and maps strictly to `Rule 26d` / `EvidenceNeglectViolation`. This matches Doc 18 §4.1; flagged so downstream tests do not conflate orbital drift with `gravity_regime_conformance_passed`.

---

## Independent Verification Checklist

### 1. Hygiene, Ownership, Line Limits, Zero-Float & Zero-OWL
- **Owned `.rs` files & 24 stubs:** All strictly `< 500` lines (`lib.rs`: 141, `types.rs`: 321, `adapters/mod.rs`: 20, `tool_trace.rs`: 435, `src/mcp_full/mod.rs`: 216, 24 stubs: 3 lines each). All carry `CC BY-NC-ND 4.0` copyright headers, `0` banned-vocabulary hits, and `0` `f32`/`f64` occurrences.
- **Module wiring:** `lib.rs` declares 24 `pub mod` items and `adapters/mod.rs` declares 16 `pub mod` items — 0 unwired files.
- **42-file banned-vocabulary & license scan:** 0 banned-vocabulary hits across all `GAM-WP0`, `GAM-WP17a`, `GAM-ADV-FIXTURES`, stub, and ontology files; license marker present on every file.
- **JSON floating-point scan:** 0 unquoted decimal or scientific-notation numbers across all 7 JSON files (`manifest.json`, 5 arena JSONs, `adversarial_vectors.json`).
- **Zero-OWL ontology check:**
  - `synth-gamification.n3` (721 lines): `0` `owl:` hits.
  - `synth-gamification.shacl.ttl` (501 lines): `0` `owl:` hits.
  - `synth-gamification.shex` (514 lines): `0` `owl:` hits.
  - `synth-scoring-rules.n3` (1,336 lines): `0` `owl:` hits.

### 2. Core Invariants (`types.rs` & Ontology)
- **`ActorKind::NaturalPerson::is_slashable()`:** Returns `false` (`types.rs:106-108`); `ModelProcessAgent` returns `true`. `synth-gamification.shacl.ttl:26-53` enforces `sh:not [ sh:class values:NaturalPerson ]` on `SlashEvent`, `AgentWarningMarker`, and `ProvenanceLeagueStanding`.
- **`check_point_unit_firewall`:** Allows `UnitTag::ProductionPointUnit` and rejects all 4 non-point tags (`ContributionProvenanceUnit`, `ResourceObservationUnit`, `FiduciarySettlementUnit`, `FiniteRecoveryShare`) (`types.rs:313-320`). `synth-gamification.shacl.ttl:21-22,441-442` enforces `sh:not [ sh:class oc:FiduciarySettlementUnit ]` and `sh:not [ sh:class oc:FiniteRecoveryShare ]`.
- **`div_round_bankers_u128` / `checked_div_round_bankers_u128` (`types.rs:50-70`):** Mathematically overflow-free at `u128::MAX` (`round_up` is unreachable when `den <= 1`, so `q <= u128::MAX / 2` whenever `q + 1` executes). Exact half-to-even verified for even and odd denominators, plus `Err(GamError::DivisionByZero)` for `den == 0`.

### 3. Arena Hashes, Physics Math & Adversarial Vectors (`GAM-ADV-FIXTURES`)
- **`manifest.json` SHA-256 & byte-size check (`Get-FileHash -Algorithm SHA256`):**
  - `arena_flat_earth_9807.json` — 5,303 bytes, SHA-256 match `True`, atmo sum `10000 bps` (`N2 7808 + O2 2095 + Ar 93 + CO2 4`).
  - `arena_enterable_room.json` — 6,736 bytes, SHA-256 match `True`, atmo sum `10000 bps`.
  - `arena_lunar_vacuum_1620.json` — 4,629 bytes, SHA-256 match `True`, atmo sum `0 bps` (`vacuum: true`, `0 Pa`, `c_s = 0`, `airborne_acoustics_allowed: false`, `rayleigh_mie_scattering_enabled: false`, `hard_vacuum_shadows_required: true`).
  - `arena_martian_thin_atmo_3721.json` — 4,475 bytes, SHA-256 match `True`, atmo sum `10000 bps` (`CO2 9532 + N2 260 + Ar 190 + O2 14 + CO 4`).
  - `arena_zero_g_orbital.json` — 3,685 bytes, SHA-256 match `True`, atmo sum `0 bps` (`b1_ground_gap_enforced: false`, `vacuum: true`, `0 Pa`, `c_s = 0`, `airborne_acoustics_allowed: false`, `hard_vacuum_shadows_required: true`).
  - All manifest metadata fields (`arena_id`, `g`, `P`, `vacuum`, `b1_ground_gap_enforced`, `airborne_acoustics_allowed`, `default_illuminant`) match every arena file `True`.
- **Physics math spot-checks:** Free-fall times ($h = 5000\text{ mm}$): Earth `1010 ms`, Moon `2485 ms`, Mars `1639 ms` (all exact). Slopes ($\arctan(\text{rise}/\text{run})$): `100`, `149`, `593`, `83`, `197 mrad` (all exact). `SHELFWARE-Q42` Doc 17 composite: `valid = 9500`, `attack = 4020` (both exact).
- **18 adversarial vectors:** All 18 present, 0 duplicate `vector_id`s, all have valid `arena_id`, `valid_case`, and `attack_case`: `HACK-01`, `HACK-02a`, `HACK-02b`, `HACK-02c`, `HACK-03`, `HUMAN-NO-SLASH` (0 slashes/quarantine/token penalty), `OC-FIREWALL`, `TARGET-BAND-MICRO-CUBE` (`tri_count: 1`, `payload_bytes: 12`), `SHELFWARE-Q42`, `NON-NATIVE-SPECIES`, `HISTORICAL-ANACHRONISM`, `B15-EARTH-G-ON-MOON`, `B15-ZERO-G-FORCED-FLOOR`, `B15-VACUUM-AUDIO`, `B15-ORBITAL-DRIFT`, `EMF-BAKED-RGB-SODIUM-589`, `EMF-MUELLER-ENERGY-CREATION`, `EMF-VIS-ONLY-BYPASS`.

---

## Command Outputs Re-Run Independently

1. **`$env:CARGO_TARGET_DIR = "C:\github\synth\target-gamification"; cargo test -p synth-gamification --lib`**
   - Result: Exit code `0` — `test result: ok. 69 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s` (6 `GAM-WP0` unit tests in `src/lib.rs` plus 63 tests from concurrent Wave 1/2 peer modules: `model`, `proof_bundle`, `scoring`, `slashes`, `adapters::{codebase,h6_master,imaging_triage,neuro_symbolic,parity_harding,provenance,qprod,quality_dfm,synth_audit,target_art}`).
   - Warning: unrelated unused `blitz-dom` patch notice.

2. **`$env:CARGO_TARGET_DIR = "C:\github\synth\target-gamification"; cargo test --lib mcp_full::tool_trace`**
   - Result: Exit code `0` — `test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 300 filtered out; finished in 0.04s` (`chain_integrity_tamper_splice_and_deletion`, `discovery_hit_overlap_defeats_noise_and_post_hoc_spam`, `jsonl_round_trip_and_file_tamper`, `secret_redaction_and_canonical_hashing`).
   - Warnings: 3 pre-existing warnings in `src/production/qprod_pipeline/parity_harding_verify.rs` (0 warnings in `tool_trace.rs` or `mcp_full/mod.rs`).

3. **MCP `parse_rdf` (`file_path: "C:\github\synth\docs\gamification\ontology\synth-gamification.n3"`, `format: "n3"`, `ingest_to_graph: false`)**
   - Result: `{"format":"n3","ingestedToGraph":0,"maxQuins":8192,"quinCount":1710,...,"truncated":false}` — 0 errors, full parse without truncation.

---

VERDICT: REJECT


---

## Round 2 Re-Audit (`GAM-WP17a` Fixes)

**Auditor Role:** Independent Skeptical Auditor & Adversarial Reviewer (`GAM-AUD-W0`)  
**Scope (Read-Only):** `GAM-WP17a` (`src/mcp_full/tool_trace.rs`) fixes for `H-01`, `M-01`, and `M-03`  
**Target Build Dir:** `C:\github\synth\target-gamification`  
**File State:** `src/mcp_full/tool_trace.rs` (487 lines, 24,854 bytes, valid UTF-8, `0` replacement chars)

### Round 2 Fix Verification Matrix

| Finding | Status | Summary |
| :--- | :--- | :--- |
| **`H-01`** | **PARTIAL — REJECT (2 High bypasses remain)** | Baseline post-hoc `synth_produce_present` (`seq=0`) → `synth_find` (`seq=1`) is blocked (`overlap == 0`), discovery-without-invocation yields `0`, valid discovery-before-authoring yields `1`, and empty/1-char `discovery_query` on `synth_find` yields `0`. However, **two 1-field bypasses** (`H-01a`, `H-01b`) still defeat temporal ordering and pass `verify_chain` cleanly. |
| **`M-01`** | **CLOSED** | All required benign metrics (`token_count`, `tokens_in`, `tokens_out`, `token_budget`) are preserved and all required secret keys (`private_key`, `signing_key`, `access_key`, `bearer`, `cookie`, `credential`, `jwt`, `HTTPAuthorization`) are redacted. Residual hardening noted as Low. |
| **`M-03`** | **CLOSED** | `ToolTraceRecorder::with_file_sink` (`tool_trace.rs:57`) uses `OpenOptions::new().write(true).create_new(true)` and rejects both empty and non-empty pre-existing files without modifying them. Minor TOCTOU/durability notes tracked as Low. |
| **`M-02`** | **OPEN (tracked for `GAM-WP11`)** | `StandaloneSynthMcp::call` (`src/mcp_full/mod.rs:173-191`) still does not emit `tool_trace` events; unchanged from Round 1. |

---

### Hygiene & Invariant Re-Check (`src/mcp_full/tool_trace.rs`)
- **Line count:** `487` lines (strictly `< 500`, **only 13 lines of headroom** — adding fixes and tests will likely require extracting `#[cfg(test)] mod tests`).
- **Copyright & license header (`line 1`):** `// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.` (clean UTF-8).
- **Banned vocabulary hits:** `0` (case-insensitive check).
- **Floating-point (`f32` / `f64`) hits:** `0`.
- **Cross-references:** `src/mcp_full/mod.rs:31` (`pub mod tool_trace;`); no other callers in `src/`, `crates/`, or `tests/`.

---

### Round 2 Findings by Severity

#### Critical
*None.*

#### High

##### H-01a — Fake `is_diagnostic_call: true` on an authoring host call bypasses `first_authoring`
- **Location:** `src/mcp_full/tool_trace.rs:232` (and missing guard in `ToolTraceRecorder::record` at `69-94`).
- **Evidence:**
  ```rust
  if ev.discovery_query.is_none() {
      let tool = ev.tool_name.trim();
      first_inv.entry(tool).and_modify(|s| *s = (*s).min(ev.seq)).or_insert(ev.seq);
      if !ev.is_diagnostic_call && is_authoring_host_call(tool) {
          first_authoring = Some(first_authoring.map_or(ev.seq, |prev| prev.min(ev.seq)));
      }
      continue;
  }
  ```
- **Adversarial Trace (passes `verify_chain` cleanly):**
  1. `seq=0`: `tool_name="synth_produce_present"`, `is_diagnostic_call=true`, `discovery_query=None`, `schema_valid=true` → `!ev.is_diagnostic_call` is `false`, so `first_authoring` stays `None`.
  2. `seq=1`: `tool_name="synth_find"`, `is_diagnostic_call=true`, `discovery_query=Some("manifold")`, `discovery_hits=["compile_10d_pbr"]`, `schema_valid=true` → `earliest_hit["compile_10d_pbr"] = 1`.
  3. `seq=2`: `tool_name="synth_produce_present"`, `is_diagnostic_call=false`, `discovery_query=None`, `schema_valid=true` → `first_authoring = Some(2)`.
  4. `compute_discovery_hit_overlap(events, &["compile_10d_pbr"])` evaluates `1 < 2` and returns **`1`** instead of **`0`**.
- **Required Fix:** Record `first_authoring` unconditionally whenever `is_authoring_host_call(tool)` is true (regardless of `is_diagnostic_call`), and reject `is_diagnostic_call: true` on authoring host calls in `ToolTraceRecorder::record`.

##### H-01b — Non-`None` `discovery_query` (including `Some("")`) on an authoring host call evades `first_authoring` and enables self-discovery
- **Location:** `src/mcp_full/tool_trace.rs:229-239` (and missing guard in `ToolTraceRecorder::record` at `69-94`).
- **Evidence:** Because `if ev.discovery_query.is_none()` guards both `first_inv` and `first_authoring`, and the discovery branch (`lines 237-240`) does not check `!is_authoring_host_call(tool)` or `ev.is_diagnostic_call`:
  - **Sub-vector 1 (empty query evasion):** `seq=0` `synth_produce_present` with `is_diagnostic_call=false`, `discovery_query=Some("")` skips `lines 229-235` and hits `continue` on line `237` (`0 < 2`). Combined with `seq=1` `synth_find(hits=["compile_10d_pbr"])` and `seq=2` `synth_produce_present(discovery_query=None)`, `compute_discovery_hit_overlap` returns **`1`** instead of **`0`**.
  - **Sub-vector 2 (self-discovery with zero `synth_find` calls):** `seq=0` `synth_produce_present` with `is_diagnostic_call=false`, `discovery_query=Some("manifold")`, `discovery_hits=["compile_10d_pbr"]` is **not** counted as `first_authoring` **and** registers `earliest_hit["compile_10d_pbr"] = 0`. Followed by `seq=1` `synth_produce_present(discovery_query=None)`, `compute_discovery_hit_overlap` evaluates `0 < 1` and returns **`1`** without a single discovery call.
- **Required Fix:** Check `is_authoring_host_call(tool)` **before** branching on `ev.discovery_query` (always updating `first_authoring` and `first_inv` and continuing), require `ev.is_diagnostic_call && !is_authoring_host_call(tool)` (or an explicit discovery-tool allow-list such as `synth_find`, `synth_operation_contracts`, `synth_ontology_morphisms`, `synth_operations`, `synth_ontology_categories`, `vibe_catalog`) before accepting `discovery_hits`, and reject non-empty/present `discovery_query` or `discovery_hits` on authoring host calls in `ToolTraceRecorder::record`. Add regression tests covering `H-01a`, `H-01b` (both `Some("")` and self-discovery `Some("manifold")`), and `"capability.invoke"`.

#### Medium

##### M-R2-01 — `is_authoring_host_call` omits other registered authoring/execution MCP tools
- **Location:** `src/mcp_full/tool_trace.rs:249-252`.
- **Details:** `is_authoring_host_call` covers the 7 listed names (`synth_produce_present`, `produce_present`, `vibe_invoke`, `capability_invoke`, `capability.invoke`, `synth_convert_3d`, `synth_colab`), but omits other mutating/execution tools registered in `src/mcp_full/registry.rs`, `pipeline_bridges`, and `story` (e.g., `synth_compile_q42`, `synth_qprod`, `synth_cook_dag`, `synth_auto_realism`, `synth_hero_materials`, `synth_upgrade_assets`, `synth_h6_master_export`, `synth_build_cotter_watercourse`, `synth_story_burst`, `synth_story_assemble`, `vibe_eval`). An unlisted execution tool at `seq=0` alone yields `0`, but paired with `synth_find` at `seq=1` and `synth_produce_present` at `seq=2` it produces the same bypass pattern as `H-01a`.

#### Low (Non-Blocking Hardening & Test Gaps)
- **L-R2-01 (`H-01` test coverage):** `discovery_hit_overlap_blocks_post_hoc_after_authoring_host` (`tool_trace.rs:447`) tests `produce_present`, `vibe_invoke`, `capability_invoke`, `synth_convert_3d`, and `synth_colab` (plus `synth_produce_present` at line `434`), but omits `"capability.invoke"` from the loop despite matching it at line `251`.
- **L-R2-02 (`H-01` discovery query & invocation guards):** `compute_discovery_hit_overlap` still does not invoke/require `verify_chain(events)`, does not filter `!ev.schema_valid` on non-discovery calls (`line 229`), and allows 2-char format characters such as `"\u{200b}\u{200b}"` (`trim()` does not strip `Cf` codepoints). Conservative `first_authoring` also under-credits legitimate multi-turn iterative authoring (`find(m1) → produce(m1) → find(m2) → produce(m2)` credits only `m1`) until per-morphism invocation events are emitted.
- **L-R2-03 (`M-01` residual key/value misses):** `is_secret_key` (`tool_trace.rs:254-275`) still leaves bare `"oauth"`, concatenated uppercase unsplit keys (`"HTTPBEARER"`, `"AUTHJWT"`, `"XCOOKIE"`, `"MYSECRET"`, `"USERPASSWORD"`), and value-level secrets (`?api_key=...`, `"Bearer eyJ..."`) unredacted; exact `BENIGN` matching also redacts prefixed benign metrics such as `"input_token_count"`.
- **L-R2-04 (`M-03` sink TOCTOU & durability):** `ToolTraceRecorder` does not hold the opened `File` handle across `record()` calls; if the sink file is deleted or replaced externally after `with_file_sink`, `append_to_file` (`tool_trace.rs:116`) uses `.create(true).append(true)` and recreates a broken chain mid-session without `sync_all()`. `append_to_file` also remains `pub` without chain-continuity verification (documented at line `111`).
- **L-R2-05 (Line-count headroom):** `src/mcp_full/tool_trace.rs` is at `487 / 499` lines; split `#[cfg(test)] mod tests` into a sibling test file when landing `H-01a`/`H-01b` fixes.

---

### Verification of Required Scenarios (`H-01`, `M-01`, `M-03`)
- **Baseline `H-01` checks (code-traced + unit-tested):**
  - `synth_produce_present`, `produce_present`, `vibe_invoke`, `capability_invoke`, `capability.invoke`, `synth_convert_3d`, `synth_colab` at `seq=0` (`is_diagnostic_call=false`, `discovery_query=None`) → `synth_find` at `seq=1` ⇒ `overlap == 0`.
  - Discovery at `seq=0` with no invocation ⇒ `overlap == 0`.
  - Valid `synth_find` at `seq=0` strictly before `synth_produce_present` at `seq=1` ⇒ `overlap == 1`.
  - Empty / whitespace / 1-char `discovery_query` on `synth_find` ⇒ `overlap == 0` (`q.trim().chars().count() < 2`).
  - **Fake `is_diagnostic_call: true` on `synth_produce_present` (`seq=0`) → `synth_find` (`seq=1`) → `synth_produce_present` (`seq=2`) ⇒ `overlap == 1` (`H-01a` BYPASS).**
  - **Empty `discovery_query: Some("")` on `synth_produce_present` (`seq=0`) → `synth_find` (`seq=1`) → `synth_produce_present` (`seq=2`) ⇒ `overlap == 1` (`H-01b` BYPASS).**
  - **Self-discovery `discovery_query: Some("manifold")`, `discovery_hits: [m]` on `synth_produce_present` (`seq=0`, `is_diagnostic_call=false`) → `synth_produce_present` (`seq=1`) ⇒ `overlap == 1` (`H-01b` BYPASS).**
- **`M-01` checks (code-traced + unit-tested):**
  - Preserved: `token_count`, `tokens_in`, `tokens_out`, `token_budget` (also `tokenBudget`, `max_tokens`, `prompt_tokens`, `completion_tokens`, `total_tokens`, `token_limit`, `token_churn_ratio_bps`).
  - Redacted: `private_key`, `signing_key`/`signingKey`, `access_key`, `bearer`, `cookie`/`set-cookie`, `credential`, `jwt`, `HTTPAuthorization` (also `xAUTHTOKEN`, `api_key`, `apiKey`, `x-auth-token`, `clientSecret`, `password`, `Authorization`, `secret`).
- **`M-03` checks (code-traced + unit-tested):**
  - `with_file_sink` calls `OpenOptions::new().write(true).create_new(true).open(&path)`; pre-existing non-empty file returns `Err` with contents unchanged; pre-existing empty file returns `Err`.

---

### Round 2 Command Re-Run
- **`$env:CARGO_TARGET_DIR = "C:\github\synth\target-gamification"; cargo test --lib mcp_full::tool_trace`**
  - Result: Exit code `0` — `test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 300 filtered out; finished in 0.02s` (`discovery_hit_overlap_defeats_noise_and_post_hoc_spam`, `chain_integrity_tamper_splice_and_deletion`, `discovery_hit_overlap_blocks_post_hoc_after_authoring_host`, `secret_redaction_and_canonical_hashing`, `with_file_sink_rejects_existing_file`, `jsonl_round_trip_and_file_tamper`).
  - Warnings: 3 pre-existing warnings in `src/production/qprod_pipeline/parity_harding_verify.rs` (plus unrelated unused `blitz-dom` patch notice); `0` warnings in `src/mcp_full/tool_trace.rs`.

---

VERDICT: REJECT


---

## Round 3 Final Re-Audit (`GAM-WP17a` Directory Split & Canonical Classifier)

**Auditor Role:** Independent Skeptical Auditor & Adversarial Reviewer (`GAM-AUD-W0`)  
**Scope (Read-Only):** `GAM-WP17a` (`src/mcp_full/tool_trace/{mod,tests}.rs`; flat `src/mcp_full/tool_trace.rs` deleted)  
**Target Build Dir:** `C:\github\synth\target-gamification`

### Round 3 Fix Verification Matrix

| Item | Status | Evidence |
| :--- | :--- | :--- |
| **Directory split & line limits** | **PASS** | `src/mcp_full/tool_trace.rs` exists: `False`. `mod.rs` = `344` lines (`16,897` bytes, `< 350`), `tests.rs` = `232` lines (`12,412` bytes, `< 350`). `git status --short -- src/mcp_full` shows only `M src/mcp_full/mod.rs` (`pub mod tool_trace;`) and `?? src/mcp_full/tool_trace/`. |
| **Hygiene (`CC BY-NC-ND 4.0`, zero float, zero banned vocab)** | **PASS** | Both files open with `// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.` (strict UTF-8 valid, `0` replacement chars, non-ASCII codepoint is strictly `U+2014`). `0` `f32`/`f64` occurrences and `0` banned-vocabulary hits in either file. |
| **`H-01a`** (fake `is_diagnostic_call: true`) | **CLOSED** | `compute_discovery_hit_overlap` (`mod.rs:226-248`) never reads `ev.is_diagnostic_call`. `first_authoring` is updated unconditionally whenever `is_authoring_host_call(tool)` is true (`mod.rs:234`). Verified by `h01a_blocks_fake_diagnostic_flag_on_authoring_host` and `all_16_authoring_hosts_and_case_variants_block_post_hoc_and_spoofs`. |
| **`H-01b`** (empty `discovery_query` / self-discovery spoof) | **CLOSED** | `if is_authoring` (`mod.rs:234`) and `if !is_discovery { ... continue; }` (`mod.rs:235-238`) execute unconditionally before `ev.discovery_query` is inspected. Only the 9 allow-listed, non-authoring, `schema_valid` discovery tools with `q.trim().chars().count() >= 2` populate `first_disc` (`mod.rs:239-242`). Verified by `h01b_blocks_empty_query_and_self_discovery_spoofs`. |
| **`M-R2-01`** (canonical host/discovery lists) | **PARTIAL (Medium residual — not yet completely closed)** | All 16 entries in `is_authoring_host_call` (`mod.rs:250-256`) and all 9 entries in `is_discovery_tool` (`mod.rs:258-262`) are present, disjoint, trim-normalized, case-insensitive, and unit-tested. However, 4 underscore tools named in Round 2 `M-R2-01` and the dotted `dispatch.rs` / `pipeline_bridges` aliases remain omitted (details below). |
| **`M-01`** (secret redaction & benign token telemetry) | **INTACT** | `is_secret_key` (`mod.rs:264-286`) preserves all 11 benign token metrics (incl. `token_count`, `token_budget`, `tokens_in`, `tokens_out`, `tokenBudget`) and redacts all required credential keys (incl. `private_key`, `signingKey`, `access_key`, `bearer`, `set-cookie`, `credential`, `jwt`, `HTTPAuthorization`, `xAUTHTOKEN`). Verified by `secret_redaction_and_canonical_hashing`. |
| **`M-03`** (fresh sink file, no duplicate genesis) | **INTACT** | `ToolTraceRecorder::with_file_sink` (`mod.rs:54-62`) rejects empty `session_id` and opens with `OpenOptions::new().write(true).create_new(true)`. Verified by `with_file_sink_rejects_existing_file` (both non-empty and empty pre-existing files rejected unchanged). |
| **`M-02`** (runtime wiring in `StandaloneSynthMcp::call`) | **OPEN (tracked for `GAM-WP11`)** | `StandaloneSynthMcp::call` (`src/mcp_full/mod.rs:173-191`) still has no `tool_trace` emission; `pub mod tool_trace;` (`src/mcp_full/mod.rs:31`) is the only non-directory reference in `src/` and `crates/`. |

---

### Round 3 Findings by Severity

#### Critical
*None.*

#### High
*None.*

#### Medium

##### M-R3-01 (Residual of `M-R2-01`) — 4 Round-2-named authoring tools and dotted MCP dispatch aliases remain omitted from `is_authoring_host_call`
- **Location:** `src/mcp_full/tool_trace/mod.rs:250-256` (compare `src/mcp_full/dispatch.rs:40,71,168,183`, `src/pipeline_bridges/mod.rs:429-444`, `src/story/mod.rs:162-169`, and `src/mcp_full/mod.rs:54`).
- **Details:**
  1. **Dotted dispatch aliases accepted verbatim by `StandaloneSynthMcp::call_inner`:** `"synth.produce.present"` (`dispatch.rs:183`), `"synth.compile.q42"` (`dispatch.rs:40`), `"synth.convert.3d"` (`dispatch.rs:168`), `"synth.colab"` (`dispatch.rs:71`), `"synth.qprod"`, `"synth.cook.dag"`, `"synth.upgrade.assets"`, `"synth.burst.offload"`, `"synth.h6.master.export"`, and `"synth.auto.realism"` (`pipeline_bridges/mod.rs:430-444`) are not matched because `is_authoring_host_call` does not normalize `.` → `_` (unlike `dispatch_qualia_engine_tool` at `src/mcp_full/mod.rs:54`). If logged verbatim once `M-02` is wired, `seq=0` `"synth.produce.present"` → `seq=1` `"synth_find"` → `seq=2` `"synth_produce_present"` bypasses `first_authoring` at `seq=0` and returns `1`. (Dotted discovery aliases `"synth.find"`, `"synth.operations"`, `"synth.ontology.morphisms"`, `"synth.ontology.categories"`, `"synth.capabilities"` are also absent from `is_discovery_tool`, which fails closed and only risks under-credit.)
  2. **4 underscore tools explicitly cited in Round 2 `M-R2-01` remain absent:** `synth_hero_materials` / `synth.hero.materials` (`pipeline_bridges/mod.rs:441-442`), `synth_build_cotter_watercourse` / `synth.build.cotter.watercourse` (`pipeline_bridges/mod.rs:435-436`), `synth_story_burst` (`story/mod.rs:168`), and `synth_story_assemble` (`story/mod.rs:169`) — plus remaining mutating story tools (`synth_story_init`, `synth_story_ingest`, `synth_story_adapt_audience`, `synth_story_bible`, `synth_story_script`, `synth_story_previs` at `story/mod.rs:162-167`).
- **Calibration & Required Follow-Up:** Consistent with Round 2 (`M-R2-01`), this is rated **Medium** (non-blocking for Wave 0 while `tool_trace` has zero runtime callers under `M-02`), and **must** be closed in `GAM-WP11` by normalizing `.` → `_` before matching and adding the remaining pipeline/story authoring tool names (plus dot-normalizing `is_discovery_tool`).

#### Low (Non-Blocking Hardening)
- **L-R3-01 (Case-normalization asymmetry in `first_inv` / `first_disc`):** `mod.rs:231,236,244` lowercases only inside `is_authoring_host_call` / `is_discovery_tool`, while keying `first_inv` and `first_disc` case-sensitively. An uppercase unlisted non-discovery call (`seq=0: "LATE_OP"`) followed by `synth_find(hits=["late_op"])` (`seq=1`) and `synth_produce_present` (`seq=2`) leaves `first_inv.get("late_op") == None` and falls back to `first_authoring = Some(2)`, returning `1`. Lowercase keys consistently alongside dot-normalization in `GAM-WP11`.
- **L-R3-02 (`ToolTraceRecorder::record` flag consistency):** `record` (`mod.rs:70-93`) still accepts spoofed `is_diagnostic_call: true` or non-empty `discovery_query` on authoring host calls. Scoring is already immune in `compute_discovery_hit_overlap`; enforcing canonical values or rejecting mismatches inside `record` adds defense in depth when `GAM-WP11` wires emission.
- **L-R3-03 (Line-limit headroom & carried-over Round 2 Low items):** `mod.rs` is at `344` lines (`5` lines under the `350`-line target; strictly `< 500`). Unchanged from Round 2: `L-R2-02` (`verify_chain` not invoked inside `compute_discovery_hit_overlap`, `!ev.schema_valid` on non-discovery invocations, `"\u{200b}\u{200b}"` format chars bypassing `trim()`), `L-R2-03` (bare `"oauth"`, `"HTTPBEARER"`, value-level secrets, prefixed benign metrics like `"input_token_count"`), and `L-R2-04` (`File` handle not held across `record()`, no `sync_all()`, `pub fn append_to_file` lacks chain-continuity validation).

---

### Round 3 Command Re-Run
- **`$env:CARGO_TARGET_DIR = "C:\github\synth\target-gamification"; cargo test --lib mcp_full::tool_trace`**
  - Result: Exit code `0` — `test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 300 filtered out; finished in 0.04s` (`discovery_hit_overlap_defeats_noise_and_post_hoc_spam`, `h01a_blocks_fake_diagnostic_flag_on_authoring_host`, `chain_integrity_tamper_splice_and_deletion`, `h01b_blocks_empty_query_and_self_discovery_spoofs`, `secret_redaction_and_canonical_hashing`, `with_file_sink_rejects_existing_file`, `all_16_authoring_hosts_and_case_variants_block_post_hoc_and_spoofs`, `jsonl_round_trip_and_file_tamper`).
  - Warnings: 3 pre-existing warnings in `src/production/qprod_pipeline/parity_harding_verify.rs` (plus unrelated unused `blitz-dom` patch notice); `0` warnings in `src/mcp_full/tool_trace/{mod,tests}.rs`.

---

VERDICT: ACCEPT
