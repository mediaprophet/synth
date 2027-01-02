# Wave 1 Independent Audit & Adversarial Gate (`GAM-AUD-W1`)

- **Copyright:** Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0
- **Spec / Plan:** `C:\github\synth\docs\gamification\work-packets.json` (`synth-gamification-v2.10`)
- **Packets Audited:** `GAM-WP1`, `GAM-WP3`, `GAM-WP4`
- **Cargo Target Dir:** `C:\github\synth\target-gamification`
- **Auditor Mode:** Read-only on all production code and fixtures; zero edits made outside this report.

---

## Executive Summary & Per-Packet Verdicts

| Packet | Owned Files Reviewed | Critical | High | Medium | Low | Verdict |
|---|---|---:|---:|---:|---:|---|
| **`GAM-WP1`** | `crates/synth-gamification/src/model/{mod,validate,tests}.rs` | 0 | 0 | 3 | 4 | **ACCEPT** (with tracked follow-ups) |
| **`GAM-WP3`** | `crates/synth-gamification/src/adapters/{qprod,provenance}.rs` | 0 | 2 | 2 | 4 | **REJECT** |
| **`GAM-WP4`** | `crates/synth-gamification/src/proof_bundle.rs`, `crates/synth-gamification/src/adapters/synth_audit.rs` | 0 | 2 | 6 | 5 | **REJECT** |
| **Gate Total (`GAM-AUD-W1`)** | 7 Rust source files (`2,595` total lines) | **0** | **4** | **11** | **13** | **REJECT** |

---

## Baseline Hygiene & Compliance Matrix

| File | Lines (`< 500`) | CC BY-NC-ND 4.0 Header | `f32`/`f64` | Banned Term Scan | `unwrap`/`expect`/`panic!` in prod code |
|---|---:|---|---|---|---|
| `crates/synth-gamification/src/model/mod.rs` | 277 | Present (line 1) | 0 hits | 0 hits | 0 |
| `crates/synth-gamification/src/model/validate.rs` | 322 | Present (line 1) | 0 hits | 0 hits | 0 |
| `crates/synth-gamification/src/model/tests.rs` | 394 | Present (line 1) | 0 hits | 0 hits | Tests only |
| `crates/synth-gamification/src/adapters/qprod.rs` | 445 | Present (line 1) | 0 hits | 0 hits | Tests only |
| `crates/synth-gamification/src/adapters/provenance.rs` | 344 | Present (line 1) | 0 hits | 0 hits | Tests only |
| `crates/synth-gamification/src/proof_bundle.rs` | 422 | Present (line 1) | 0 hits (comment only) | 0 hits | Tests only |
| `crates/synth-gamification/src/adapters/synth_audit.rs` | 441 | Present (line 1) | 0 hits (comments only) | 0 hits | Tests only |

- **Human protection & `oc:` unit firewall:** `ActorKind::NaturalPerson` is never marked slashable and is exempt from `base_weights_digest` in `provenance.rs:validate_attempt_cost`. `AttemptCostRecord::unit_tag()` strictly returns `UnitTag::ResourceObservationUnit`. (See Medium finding M-PROV-1 for JSON ingestion mismatch on `provider_id`/`model_id`.)
- **No-ASCII / UTF-8 note:** Each file contains 1 UTF-8 em-dash (`—`) inside the copyright header comment; all code and binary payloads remain UTF-8 clean.

---

## Verified Adversarial Controls (Passing)

1. **`model/` (`GAM-WP1`)**:
   - `O(V+E)` Kahn topological sort (`model/validate.rs:19-83`) catches self-loops, 2-cycles, indirect cycles, disconnected cycles, cross-level scene-to-asset cycles, empty IDs, duplicate IDs, and dangling `depends_on` references; deduplicates repeated dependency edges via `seen_deps`.
   - Weight sum validation (`model/validate.rs:92-112`) accumulates in `u128` with `checked_add` and `u64::try_from(total).unwrap_or(u64::MAX)`, preventing `u64` wraparound to `10_000`.
   - `compute_rollup_completion_bps` (`model/validate.rs:265-298`) uses `checked_div_round_bankers_u128` (exact half-to-even), returns `DivisionByZero` on zero weight sum, caps at `9_999` whenever any mandatory objective is `< 10_000` or `!verified`, and `is_seal_ready` returns `false` on empty mandatory sets or any unverified/incomplete mandatory item.
   - `inspect_q42_yaml_header` parses all 4 `docs/gamification/examples/*.q42.yaml` fixtures; `load_mission_yaml` validates both `Mission` fixtures (`mission-and-awards.q42.yaml`, `starter-first-spark.q42.yaml`) and fails closed on the 2 `ProjectContract` envelopes (`asset-project-requirements-and-scorecard.q42.yaml`, `hybrid-encyclopedia-and-specimen.q42.yaml`).
2. **`adapters/qprod.rs` (`GAM-WP3`)**:
   - Monotonic stage ordering (`qprod.rs:218`) rejects out-of-order regressions (e.g., `Plan` followed by `TargetArt`), missing earlier stages, and advancing past a failed earlier stage (even if the earlier stage is marked `mandatory: false`, since `passed_any[earlier_idx]` remains `false`).
   - `stage_ordinal` maps `1..=9` contiguously; `parse_stage_code` rejects `0`, `10`, `-1`, and unknown codes; `stage_code` indexing is guaranteed in-bounds.
3. **`adapters/provenance.rs` (`GAM-WP3`)**:
   - `total_tokens()`, `cumulative_tokens_for_series()`, and `summarize_cost_series()` all use `u128::saturating_add` — zero panic/wraparound risk on extreme `u64::MAX` token, wall-time, or energy counts.
   - `validate_attempt_cost` exempts `ActorKind::NaturalPerson` from `base_weights_digest`, `provider_id`, and `model_id`, while requiring all three for `ActorKind::ModelProcessAgent`.
   - Malformed SHA-256 digests (uppercase, truncated, overlong, non-hex) are rejected via `is_valid_sha256_hex`.
   - `compute_cost_series_digest` uses domain separation (`b"synthg:attempt-cost-series/v1\0"`), length-prefixed strings, fixed-width LE integers, and explicit `Option` tags.
4. **`proof_bundle.rs` (`GAM-WP4`)**:
   - `canonical_bundle_payload` covers every field except `sealed_digest_sha256`, uses domain separation (`b"synthg:DeterministicProofBundle:v1\0"`), length-prefixed strings, `Option` tags, and sorted `BTreeMap` iteration; concatenation collisions are prevented.
   - `constant_time_eq_bytes` performs fixed-length 64-byte XOR-OR accumulation after validating exact 64-char lowercase hex.
   - `check_mandatory_fields_for_complete` enforces `sentinel_budget_bytes` in `1..=42 MiB`, `sentinel_peak_bytes <= sentinel_budget_bytes` (even when `claimed_complete == false`), `zero_js_eval == true`, `raymarch_max_steps` in `1..=31`, `ring_budget_utilization_bps <= 10_000`, `holo_v2_section_present == true`, valid `artifact_sha256`, and no software-rasterizer / CPU-skinning fallback.
   - `is_breaker_independent` enforces strict `AND` for ASCII IDs (rejects `None`, empty/whitespace producer or breaker, and case/whitespace-padded duplicates).
5. **`adapters/synth_audit.rs` (`GAM-WP4`)**:
   - `js_eval_detected` sets `bundle.zero_js_eval = false` stickily across subsequent clean telemetry applies, and clears `bundle.sealed_digest_sha256`.
   - `software_rasterizer_fallback` and `cpu_skinning_fallback` accumulate via `|=`; `raymarch_max_steps`, `ring_budget_utilization_bps`, and `sentinel_peak_bytes` accumulate monotonically via `.max(...)`.
   - `parse_json_decimal_scaled_u64` performs pure-integer scaling and `checked_div_round_bankers_u128` rounding with exponent/overflow bounds.

---

## Findings by Severity

### High (4 — Gate Blockers)

#### H-QPROD-1 — `compute_stage_completion_bps` counts failed non-mandatory stages as passed & `validate()` trusts untrusted `completion_bps` (`GAM-WP3`)
- **Location:** `crates/synth-gamification/src/adapters/qprod.rs:123-128`, `248-262`, `336`, `341-345`
- **Details:**
  - In `compute_stage_completion_bps`, when a stage has only failed records marked `mandatory: false`, `has_rec` becomes `true`, the guard `if !r.passed && r.mandatory { return false; }` does not trigger, and the function returns `true` — counting the failed stage as completed (`1/9 = 1111 bps`, and all 9 failed non-mandatory stages yield `10_000 bps`).
  - `from_json_value` accepts `mandatory: false` on canonical stages and allows `STAGE-9:SEAL-STREAM` to fail (`passed: false, mandatory: false`) with `completion_bps = 10_000` (since no stage 10 exists to trigger `validate_stage_progression`'s prerequisite check).
  - `QprodPipelineSnapshot::validate` only checks `completion_bps <= BPS_ONE` and never cross-checks `completion_bps` against `compute_stage_completion_bps(&self.stage_records)`. A JSON payload with 1 passed stage (`Discover`) and `"completion_bps": 10000` passes `from_json_value`.
- **Remediation:** Count a stage as passed in `compute_stage_completion_bps` only when at least one `passed: true` record exists and no mandatory record failed (or no failed latest record exists); reject `mandatory: false` for canonical mandatory `qprod:*` stages (or require `passed: true` on `STAGE-9`); cross-check `completion_bps` against computed value in `validate()` (or reject mismatches when `completion_bps > computed`). Add regression tests.

#### H-QPROD-2 — `parse_acceptance` is fail-open on omitted fields and wrong JSON types (`GAM-WP3`)
- **Location:** `crates/synth-gamification/src/adapters/qprod.rs:159`, `315-319`
- **Details:**
  - Passing `"acceptance": {"passed": true}` (omitting `strata_passed_count`, `total_strata`, `uses_legacy_hex_color_fallback`, `human_steward_did`, and `audit_sha256`) silently fabricates `strata_passed_count = 5`, `total_strata = 5`, and `uses_legacy_hex_color_fallback = false`, allowing `is_seal_ready()` to return `true` without strata evidence, Steward DID, or acceptance digest.
  - Passing `"uses_legacy_hex_color_fallback": "true"` (string) or `1` (integer) silently evaluates `.and_then(Value::as_bool).unwrap_or(false)` to `false`, bypassing the legacy-hex rejection gate (`AcceptanceAuditSummary::validate`).
  - `is_seal_ready()` checks only `a.passed`, without requiring `a.total_strata == QPROD_SEAL_READY_STRATA`, `a.human_steward_did.is_some()`, `a.audit_sha256.is_some()`, or per-stage `artifact_digest_sha256.is_some()`.
- **Remediation:** Require explicit `strata_passed_count`, `total_strata`, and boolean `uses_legacy_hex_color_fallback` (strict type check, error on wrong JSON type) when `passed == true`; enforce `total_strata >= QPROD_SEAL_READY_STRATA` (or exact equality) plus non-empty `human_steward_did` and `audit_sha256` for `is_seal_ready()`.

#### H-SA-1 — Missing `HOLO 0x0306` is neither a failure in `has_failures()` nor sticky-false in `apply_to_proof_bundle` (`GAM-WP4`)
- **Location:** `crates/synth-gamification/src/adapters/synth_audit.rs:53-59`, `337-341`, `355`
- **Details:**
  - `SynthAuditTelemetry::has_failures()` omits `self.holo_v2_checked && !self.holo_v2_present`. Applying a `ten_d` report with `has_holo_0x0306: false` leaves `bundle.verified == true`.
  - `apply_to_proof_bundle` unconditionally overwrites `bundle.holo_v2_section_present = telemetry.holo_v2_present` whenever `holo_v2_checked` is `true`, and overwrites `bundle.sub_proof_digests["synth_audit:ten_d"]`.
  - **Exploit path:** Apply failing `ten_d` #1 (`has_holo_0x0306: false`), then apply passing helper `ten_d` #2 (`has_holo_0x0306: true`). Result: `bundle.holo_v2_section_present == true`, `bundle.verified == true`, and the failing report's digest is wiped from `sub_proof_digests`.
- **Remediation:** Treat `holo_v2_checked && !holo_v2_present` as a failure in `has_failures()`, make `holo_v2_section_present = false` sticky once any checked report fails (or track per-artifact digests without overwriting prior failure entries). Add multi-report ordering regression tests.

#### H-SA-2 — `parse_ten_d_value` and `parse_preflight_json` ignore `valid: false`, `crc32c_valid: false`, `zeroed_metric_descriptor`, `non_render_ratio`, `uncooked_rasters`, and general `violations` (`GAM-WP4`)
- **Location:** `crates/synth-gamification/src/adapters/synth_audit.rs:155-183`, `191-235`
- **Cross-check against real emitters:**
  - `crates/synth-audit/src/browser/preflight/ten_d.rs:74-94` (`Container10dReport` emits `valid`, `has_holo_0x0306`, `zeroed_metric_descriptor`, `non_render_ratio`, `violations`).
  - `crates/synth-audit/src/browser/preflight/hmc.rs:27-49` (`HmcReport` emits `valid`, `format`, `flags`, `crc32c_valid`, `has_ontological_index`, `uncooked_rasters`, `embedded_violations`, `violations`).
- **Details:**
  - A corrupt `.10d` report `{"valid": false, "has_holo_0x0306": true, "zeroed_metric_descriptor": true, "non_render_ratio": 0.99, "violations": ["invalid_HOLO_header_crc32c", "invalid_HOLO_payload_crc32c"]}` parses with `has_failures() == false`, `holo_v2_present == true`, and leaves `bundle.verified == true`.
  - A tampered `QBDL` `.hmc` report `{"format": "QBDL", "flags": 1, "valid": false, "crc32c_valid": false, "violations": ["hmc_total_mismatch"], "uncooked_rasters": ["huge.png"]}` parses with `qbdl_page_aligned == Some(true)` and `has_failures() == false`, leaving `bundle.verified == true`.
- **Remediation:** Extract and propagate `valid`, `crc32c_valid`, `zeroed_metric_descriptor`, `non_render_ratio` (parsed via `parse_json_decimal_scaled_u64` against `1500 bps`), `uncooked_rasters`, `violations`, `embedded_violations`, and `hygiene_findings` into `SynthAuditTelemetry` and include them in `has_failures()` so corrupt containers always fail closed. Add regression tests using realistic failing `Container10dReport` and `HmcReport` payloads.

---

### Medium (11)

1. **M-MOD-1 (`GAM-WP1`) — `q42_sentinel_heap_allocs > 0` bypassed when `q42_sentinel_max_bytes == 0`**
   - **Location:** `crates/synth-gamification/src/model/validate.rs:162-166`
   - Guard checks `if profile.q42_sentinel_max_bytes > 0 && profile.q42_sentinel_heap_allocs > 0`. Because `q42_sentinel_max_bytes` defaults to `0` under `#[serde(default)]`, omitting it while setting `q42_sentinel_heap_allocs: 500` passes validation. Check `profile.q42_sentinel_heap_allocs > 0` unconditionally.
2. **M-MOD-2 (`GAM-WP1`) — `harding_pse_max_flash_milli_hz` unbounded & `raymarch_max_steps_lt == 0` allowed**
   - **Location:** `crates/synth-gamification/src/model/validate.rs:141-175`
   - `validate_optimisation_profile` never rejects `harding_pse_max_flash_milli_hz > 3_000` (photosensitive epilepsy safety ceiling), nor explicitly invalid `raymarch_max_steps_lt == 0`.
3. **M-MOD-3 (`GAM-WP1`) — Empty mission or mandatory empty `Scene`/`Asset` passes `validate_mission`**
   - **Location:** `crates/synth-gamification/src/model/validate.rs:92-112`, `190-258`
   - Because `validate_weight_sum` returns `Ok(())` when `has_any == false`, an entirely empty mission or a mandatory `Scene`/`Asset` with `weight_bps = 10_000` and zero mandatory children passes validation (`is_seal_ready` still safely returns `false`).
4. **M-PROV-1 (`GAM-WP3`) — `from_json_value` requires `provider_id` and `model_id` JSON keys for `NaturalPerson`**
   - **Location:** `crates/synth-gamification/src/adapters/provenance.rs:211-212`
   - Contradicts `validate_attempt_cost` (`provenance.rs:86-97`), which allows `NaturalPerson` to omit model/provider identity. Make `provider_id`/`model_id` optional in JSON for `NaturalPerson` (defaulting to `""`) while staying mandatory non-empty for `ModelProcessAgent`.
5. **M-PROV-2 (`GAM-WP3`) — `energy_milli_joules: u64` cannot represent `Unknown` without coercing to `0`**
   - **Location:** `crates/synth-gamification/src/adapters/provenance.rs:25`, `216`
   - Docs `05-provenance-league-and-distillation.md:17` and `03-optimisation-and-quality-benchmarks.md:121` explicitly mandate that unavailable energy measurements be recorded as `Unknown`, never `0`. Consider `Option<u64>`.
6. **M-PB-1 (`GAM-WP4`) — `is_breaker_independent` uses ASCII-only normalization (Unicode case/ZWSP bypass)**
   - **Location:** `crates/synth-gamification/src/proof_bundle.rs:261-271`
   - Uses `.trim().to_ascii_lowercase()`. Non-ASCII case variants (e.g. `"PröviderA"` vs `"prövidera"`) or invisible format chars (e.g. `"Provider\u{200B}A"` vs `"ProviderA"`) evaluate as unequal and return `true` (independent). Restrict `provider_id`/`breaker_provider_id` to canonical printable ASCII identifiers (or reject invisible/non-ASCII chars fail-closed).
7. **M-SA-1 (`GAM-WP4`) — `arr_slice` silently drops malformed non-array violation fields**
   - **Location:** `crates/synth-gamification/src/adapters/synth_audit.rs:89-91`
   - If `shex.forbidden_iris`, `shex.diagnostics`, `shacl.violations`, `ten_d.violations`, or `preflight.violations` is present with a non-array JSON type (e.g., string `"owl:sameAs"`), `arr_slice` silently returns `&[]` instead of failing closed with `GamError::Serialization`.
8. **M-SA-2 (`GAM-WP4`) — `parse_webizen_telemetry_json` skips `is_object()` checks on `gpu`, `frames`, `scene`, and `extra`**
   - **Location:** `crates/synth-gamification/src/adapters/synth_audit.rs:290-294`, `305`
   - Non-object values like `{"schema":"webizen.audit-telemetry/v1","gpu":false,"frames":false,"scene":false}` pass presence checks and silently yield `Ok(None)` in `opt_bool`/`opt_u64`.
9. **M-SA-3 (`GAM-WP4`) — `parse_webizen_telemetry_json` silently omits `p95_ms` when `sample_count > 0`**
   - **Location:** `crates/synth-gamification/src/adapters/synth_audit.rs:295-302`
   - When `frames.sample_count > 0` and `p95_ms` is absent or `null`, it returns `Ok` with `frame_time_p95_us: None` instead of failing closed.
10. **M-SA-4 (`GAM-WP4`) — `JS_EVAL_TOKENS` misses `"javascript_eval"`, `"javascript-eval"`, and `"jseval"`**
    - **Location:** `crates/synth-gamification/src/adapters/synth_audit.rs:16`
    - Current tokens: `&["js_eval", "js-eval", "js eval", "javascript eval"]`. Underscore/camelCase variants evade detection.
11. **M-SA-5 (`GAM-WP4`) — `has_failures()` does not flag `sentinel_peak_bytes > 42 MiB`, `ring_budget_utilization_bps > 10_000`, or `raymarch_max_steps >= 32`**
    - **Location:** `crates/synth-gamification/src/adapters/synth_audit.rs:53-59`, `342-353`
    - Defense-in-depth gap: callers checking `bundle.verified` without also calling `proof_bundle::check_mandatory_fields_for_complete` will not see `bundle.verified == false` when telemetry breaches the 42 MiB Sentinel ceiling, `10_000 bps` ring cap, or `< 32` raymarch bound.

---

### Low (13 — Hygiene, Consistency & Defense-in-Depth)

- **L-MOD-1** (`model/mod.rs:253-263`): If both top-level and `mission:` specify `scenes`, `objectives`, or `optimisation_profile`, `or_insert` silently ignores the top-level copy instead of rejecting conflicting definitions.
- **L-MOD-2** (`model/mod.rs:32-72`): `de_production_stage` and `de_complexity_tier` use narrower case-sensitive alias sets than `adapters/qprod.rs:parse_stage_code` / `parse_complexity_tier`.
- **L-MOD-3** (`model/validate.rs:265-311`): `is_seal_ready` and `compute_rollup_completion_bps` do not enforce prerequisite `depends_on` completion or deduplicate IDs if called directly outside `validate_mission`.
- **L-MOD-4** (`work-packets.json`): Lists `crates/synth-gamification/src/model.rs`, whereas actual layout is directory-backed `crates/synth-gamification/src/model/{mod,validate,tests}.rs` (clean `< 500` lines/file split). Also `verify` says `loads all 4 examples/*.q42.yaml fixtures`; in practice 2/4 are `Mission` schemas and 2/4 are `ProjectContract` envelopes (correctly tested via `inspect_q42_yaml_header` + fail-closed `load_mission_yaml`).
- **L-QPROD-1** (`adapters/qprod.rs:297`): `opt_str` maps empty/whitespace strings on `sealed_hmc_sha256`, `audit_sha256`, `artifact_digest_sha256`, and `human_steward_did` to `None` instead of failing closed.
- **L-QPROD-2** (`adapters/qprod.rs:151-156`, `237-239`): `mandatory_failed[idx]` is sticky and `is_seal_ready` rejects any stage with any `!passed` historical record, preventing retries of an earlier failed stage from ever sealing (safe/conservative, verify intentional vs retry workflow). Also `recorded_at_unix_s` monotonicity is not checked across stages.
- **L-QPROD-3** (`adapters/qprod.rs:308`): `parse_acceptance` accepts empty/whitespace strings inside `violations` (still blocks `passed: true` since non-empty vec).
- **L-QPROD-4** (`adapters/qprod.rs:299-302` / `336`): `mandatory` uses `.and_then(Value::as_bool).unwrap_or(true)` (fail-closed, but inconsistent with strict type rejection).
- **L-PROV-1** (`adapters/provenance.rs:181-200`): `req_str` trims whitespace before `validate_attempt_cost` (allowing padded hex in JSON while direct struct validation rejects it); whitespace `base_weights_digest` silently becomes `None` for `NaturalPerson`.
- **L-PB-1** (`proof_bundle.rs:146-151`): `constant_time_eq_bytes` is solid XOR-OR fold over validated 64-byte hex; `subtle::ConstantTimeEq` / `std::hint::black_box` would provide stronger compiler-optimization resistance.
- **L-PB-2** (`proof_bundle.rs:177-199`, `202-249`, `392-393`): `verify_bundle_seal` skips re-checking non-empty IDs and `validate_sentinel_budget` (defense-in-depth); `check_mandatory_fields_for_complete` does not require `verified == true` (callers must check both); test lines 392-393 emit `clippy::field_reassign_with_default`.
- **L-SA-1** (`adapters/synth_audit.rs:17`, `255`): `EGRESS_TOKENS` matches `"zero_egress"` as a raw substring, risking false-positives on benign diagnostic strings stating zero egress passed; `parse_webizen_telemetry_json` checks `extra.js_eval_calls` but omits top-level `js_eval_calls`.
- **L-SA-2** (`adapters/synth_audit.rs:111-153`, `177-178`): `serde_json` without `features = ["arbitrary_precision"]` decodes non-integer JSON numbers through IEEE-754 `f64` before `Number::to_string()` is inspected (note: `synth_audit.rs` itself contains zero float math). In `parse_ten_d_value`, `if aref > 0 && inst > 0 { inst } else { aref }` drops `inst` if `aref == 0 && inst > 0`.

---

## Verification Commands & Results

Executed with `$env:CARGO_TARGET_DIR = "C:\github\synth\target-gamification"`:

| Command | Result |
|---|---|
| `cargo test -p synth-gamification model` | **PASS** (`11 passed; 0 failed`) |
| `cargo test -p synth-gamification adapters::qprod` | **PASS** (`4 passed; 0 failed`) |
| `cargo test -p synth-gamification adapters::provenance` | **PASS** (`4 passed; 0 failed`) |
| `cargo test -p synth-gamification proof_bundle` | **PASS** (`13 passed; 0 failed`) |
| `cargo test -p synth-gamification adapters::synth_audit` | **PASS** (`4 passed; 0 failed`) |
| `cargo clippy -p synth-gamification --all-targets` | **0 errors**; in Wave 1 files, 1 warning (`proof_bundle.rs:392-393`, `clippy::field_reassign_with_default` in unit test) |
| Static line-count / header / float / banned-term scans | **PASS** (all files `< 500` lines, CC BY-NC-ND 4.0 headers present, 0 `f32`/`f64`, 0 banned-term hits) |
| `git status --short` (audited paths) | Untracked Wave 1 builder files only; zero auditor edits to production code or fixtures |

---

## Required Re-Audit Gate

Builder fixes required before re-running `GAM-AUD-W1`:
1. Fix **H-QPROD-1** and **H-QPROD-2** in `crates/synth-gamification/src/adapters/qprod.rs` (plus address M-PROV-1 / M-PROV-2 in `adapters/provenance.rs`).
2. Fix **H-SA-1** and **H-SA-2** in `crates/synth-gamification/src/adapters/synth_audit.rs` (plus address M-SA-1..M-SA-5 and M-PB-1 in `proof_bundle.rs`).
3. Re-submit Wave 1 with targeted regression tests covering every High and Medium vector above.

VERDICT: REJECT


---

## Round 2 Re-Audit (GAM-WP3 & GAM-WP4 Fixes)

- **Scope:** Re-audit of `GAM-WP3` (`H-QPROD-1`, `H-QPROD-2`) and `GAM-WP4` (`H-SA-1`, `H-SA-2`, `M-SA-1`, plus `proof_bundle.rs` clippy warning). `GAM-WP1` remained accepted from Round 1.
- **Cargo Target Dir:** `C:\github\synth\target-gamification`
- **Auditor Mode:** Read-only on all production code and fixtures; appended this section only.

### Round 2 Per-Packet Verdicts

| Packet | Audited Files | Critical | High | Remaining Medium (Non-Blocking) | Verdict |
|---|---|---:|---:|---:|---|
| **`GAM-WP1`** | `crates/synth-gamification/src/model/{mod,validate,tests}.rs` (Accepted Round 1) | 0 | 0 | 3 (`M-MOD-1..3`) | **ACCEPT** |
| **`GAM-WP3`** | `crates/synth-gamification/src/adapters/qprod/{mod,tests}.rs`, `adapters/provenance.rs` | 0 | 0 | 2 (`M-PROV-1..2`) | **ACCEPT** |
| **`GAM-WP4`** | `crates/synth-gamification/src/adapters/synth_audit/{mod,parse,tests}.rs`, `proof_bundle.rs` | 0 | 0 | 5 (`M-PB-1`, `M-SA-2..5`) | **ACCEPT** |
| **Gate Total (`GAM-AUD-W1` Round 2)** | 6 Round 2 files (`1,932` lines) + unchanged `model/` & `provenance.rs` | **0** | **0** | **10** | **ACCEPT** |

---

### Fix Closure Verification

| Finding | Status | Verification Evidence |
|---|---|---|
| **`H-QPROD-1`** | **CLOSED** | `adapters/qprod/mod.rs:265-282` (`compute_stage_completion_bps`) counts a stage only when at least one `passed: true` record exists and zero `passed: false` records exist (regardless of `mandatory`); `validate_stage_progression` (`mod.rs:219-258`) tracks `any_failed` across all records and blocks later stages on any earlier failure; `QprodPipelineSnapshot::validate` (`mod.rs:148-161`) strictly rejects any `completion_bps != expected_bps` and `current_stage > max_ord`; `opt_bool_default` (`mod.rs:329-339`) rejects non-boolean `mandatory`. Covered by `h_qprod_1_non_mandatory_failures_never_count_as_passed` and `h_qprod_1_validate_rejects_mismatched_completion_bps` in `adapters/qprod/tests.rs`. |
| **`H-QPROD-2`** | **CLOSED** | `parse_acceptance` (`adapters/qprod/mod.rs:357-389`) enforces strict required field & type checks via `req_bool` (`passed`, `uses_legacy_hex_color_fallback`) and `req_u8` (`strata_passed_count`, `total_strata`), rejecting omitted/null keys, string booleans, numeric booleans, and fractional strata counts; `is_seal_ready` (`mod.rs:170-196`) requires all 9 stages passing with zero failures, `total_strata >= QPROD_SEAL_READY_STRATA` (5), `strata_passed_count == total_strata`, `!uses_legacy_hex_color_fallback`, empty `violations`, valid `is_valid_steward_did`, valid `audit_sha256`, valid `sealed_hmc_sha256`, no safeguard halt, and `self.validate().is_ok()`. Covered by `h_qprod_2_acceptance_rejects_omitted_fields_and_wrong_types` and `h_qprod_2_is_seal_ready_requires_steward_did_digests_and_five_strata` in `adapters/qprod/tests.rs`. |
| **`H-SA-1`** | **CLOSED** | `SynthAuditTelemetry::has_failures` (`adapters/synth_audit/mod.rs:71-92`) includes `self.holo_v2_checked && !self.holo_v2_present`. `apply_to_proof_bundle` (`mod.rs:108-171`) makes `holo_v2_section_present = false` sticky via `HOLO_MISSING_DIGEST_KEY` (`"synth_audit:holo_missing"`), keeps `bundle.verified = false` across subsequent passing retries via `any_prior_failure`, preserves `synth_audit:<source>` and `synth_audit:<source>:failure` digests, and records passing retries separately under `synth_audit:<source>:retry_passed`. Covered by `h_sa_1_missing_holo_fails_closed_stays_sticky_and_preserves_failure_digest` in `adapters/synth_audit/tests.rs`. |
| **`H-SA-2`** | **CLOSED** | Cross-checked against `crates/synth-audit/src/browser/preflight/ten_d.rs:74-94` (`MAX_NON_RENDER_RATIO = 0.15`) and `hmc.rs:27-49`. Both `parse_ten_d_value` (`parse.rs:197-249`) and `parse_preflight_json` (`parse.rs:257-325`) now propagate `valid` (`report_valid`), `crc32c_valid` (including `"crc32c"` detection in `violations`/`embedded_violations` via `resolve_crc32c_valid`), `zeroed_metric_descriptor`, `non_render_ratio` (fail-closed ceiling scaling via `parse_json_decimal_scaled_u64_mode(v, 4, true)`, taking `max` with `non_render_ratio_bps`), `container_violations`, `embedded_violations`, `hygiene_findings`, and `uncooked_rasters` into `SynthAuditTelemetry::has_failures()`. Covered by `h_sa_2_corrupt_ten_d_and_hmc_preflight_reports_fail_closed` in `adapters/synth_audit/tests.rs`. |
| **`M-SA-1`** | **CLOSED** | `opt_array` (`adapters/synth_audit/parse.rs:34-40`) rejects any present non-null non-array field with `GamError::Serialization` across `violations`, `embedded_violations`, `hygiene_findings`, `uncooked_rasters`, `shex.forbidden_iris`, `shex.diagnostics`, and `shacl.violations` (`forensic_defects` already fails closed via `.and_then(Value::as_array).ok_or_else(...)`). Covered by `rejects_wrong_schema_empty_non_array_and_contradictory_payloads`. |
| **`proof_bundle.rs` clippy warning** | **CLOSED** | `proof_bundle.rs:392-395` replaced field reassignment after `Default::default()` with struct update syntax; `cargo clippy -p synth-gamification --all-targets` reports **0 warnings** across `proof_bundle.rs`, `adapters/qprod/*`, and `adapters/synth_audit/*`. |

---

### Round 2 Hygiene, Layout & Flat-File Deletion Checks

| File | Lines (`< 500`) | CC BY-NC-ND 4.0 Header | `f32`/`f64` | Banned Term Scan | `unwrap`/`expect`/`panic!` in prod code |
|---|---:|---|---|---|---|
| `crates/synth-gamification/src/adapters/qprod/mod.rs` | 458 | Present (line 1) | 0 hits | 0 hits | 0 |
| `crates/synth-gamification/src/adapters/qprod/tests.rs` | 261 | Present (line 1) | 0 hits | 0 hits | Tests only |
| `crates/synth-gamification/src/adapters/synth_audit/mod.rs` | 174 | Present (line 1) | 0 hits | 0 hits | 0 |
| `crates/synth-gamification/src/adapters/synth_audit/parse.rs` | 435 | Present (line 1) | 0 hits | 0 hits | 0 |
| `crates/synth-gamification/src/adapters/synth_audit/tests.rs` | 180 | Present (line 1) | 0 hits | 0 hits | Tests only |
| `crates/synth-gamification/src/proof_bundle.rs` | 424 | Present (line 1) | 0 hits | 0 hits | 0 |

- **Flat-file deletion verified:**
  - `crates/synth-gamification/src/adapters/qprod.rs` exists: `False`
  - `crates/synth-gamification/src/adapters/synth_audit.rs` exists: `False`
- **Human protection & `oc:` firewall:** Unchanged and intact (`ActorKind::NaturalPerson` never slashed/quarantined; `UnitTag::ResourceObservationUnit` preserved in `adapters/provenance.rs`).

---

### Remaining Non-Blocking Follow-Ups (Medium / Low)

- **Medium (unchanged from Round 1, outside Round 2 High-fix scope):**
  - `M-MOD-1..3` (`model/validate.rs`), `M-PROV-1..2` (`adapters/provenance.rs`), `M-PB-1` (`proof_bundle.rs:261-271`), `M-SA-2` (`parse.rs:394-396, 407` missing `is_object()` checks on `gpu`/`frames`/`scene`/`extra`), `M-SA-3` (`parse.rs:399-404` `p95_ms` optional when `sample_count > 0`), `M-SA-4` (`parse.rs:13` `JS_EVAL_TOKENS` missing underscore/hyphen/joined variants), `M-SA-5` (`mod.rs:71-92` `has_failures()` omits Sentinel/ring/raymarch bounds already enforced by `check_mandatory_fields_for_complete`).
- **Low (additional Round 2 observations):**
  - `adapters/qprod/mod.rs:293-296`: `parse_complexity_tier` silently defaults non-string, non-null values to `TierMStandard`.
  - `adapters/qprod/mod.rs:314-319` & `171`: `opt_str` maps whitespace-only strings to `None` (safe for `human_steward_did`/`audit_sha256`/`sealed_hmc_sha256` since `is_seal_ready` rejects `None`, but a whitespace-only `safeguard_halt_reason` silently clears the halt).
  - `adapters/qprod/mod.rs:170-196`: per-stage `artifact_digest_sha256` remains optional in `is_seal_ready()` (validated when present; `audit_sha256` and `sealed_hmc_sha256` are strictly required).
  - `adapters/synth_audit/parse.rs:258`: a synthetic combined preflight object containing both `has_holo_0x0306` and `qbdl_page_aligned`/`zero_egress_passed` dispatches only to `parse_ten_d_value`.

---

### Round 2 Verification Commands & Results

Executed with `$env:CARGO_TARGET_DIR = "C:\github\synth\target-gamification"`:

| Command | Result |
|---|---|
| `cargo test -p synth-gamification adapters::qprod` | **PASS** (`8 passed; 0 failed`) |
| `cargo test -p synth-gamification proof_bundle` | **PASS** (`14 passed; 0 failed`) |
| `cargo test -p synth-gamification adapters::synth_audit` | **PASS** (`6 passed; 0 failed`) |
| `cargo clippy -p synth-gamification --all-targets` | **PASS** (`0 errors`; **0 warnings** in `adapters/qprod/*`, `adapters/synth_audit/*`, and `proof_bundle.rs`; unrelated warnings remain in other crate modules) |
| Hygiene / flat-file deletion scans | **PASS** (all 6 files `< 500` lines, CC BY-NC-ND 4.0 headers present, 0 `f32`/`f64`, 0 banned-term hits, 0 prod `unwrap`/`expect`/`panic!`, flat `qprod.rs` and `synth_audit.rs` absent) |

VERDICT: ACCEPT