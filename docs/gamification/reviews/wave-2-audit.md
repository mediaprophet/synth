# Wave 2 Independent Pre-Acceptance Audit & Adversarial Gate (`GAM-AUD-W2`)

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** CC BY-NC-ND 4.0  
**Auditor Role:** Independent Skeptical Auditor & Adversarial Reviewer (`GAM-AUD-W2`, read-only on production code & fixtures)  
**Target Directory:** `C:\github\synth\target-gamification`  
**Packets Audited:** `GAM-WP2`, `GAM-WP5`, `GAM-WP6`, `GAM-WP7`, `GAM-WP19` (16 Rust source files)  
**Date:** 2027-01-02  

---

## Executive Summary

All 16 Wave 2 files comply with CC BY-NC-ND 4.0 copyright headers, strict `< 500` lines/file limits (range: `160`–`426` lines), zero `f32`/`f64` floats, zero `unsafe` blocks, zero `todo!()`/`unimplemented!()`/`panic!()`, and zero banned terminology hits. All **61 unique unit tests** across the 16 audited modules passed under `CARGO_TARGET_DIR=C:\github\synth\target-gamification`.

However, adversarial inspection uncovered **6 High-severity defects** (plus 5 Medium and 10 Low findings) across `GAM-WP2`, `GAM-WP5`, `GAM-WP7`, and `GAM-WP19` — including a `camelCase` bypass of the Doc 11 §4.1 universal fail-closed waiver deny-list, a `red_flash_peak_milli_hz` bypass and `u64` overflow panic in H6 master JSON parsing, a missing `actual_artifact_sha256 == bundle.artifact_sha256` replay guard in `target_art.rs`, missing Rule 15 magenta/non-nocturnal black-void gates in `imaging_triage.rs`, and `[0, 20_000]` vs. ratified `[2_500, 17_500]` efficiency clamping plus unclamped multiplier inputs in `scoring.rs`. Only `GAM-WP6` clears standalone review with 0 Critical and 0 High defects.

Additionally, `cargo clippy -p synth-gamification --all-targets` is currently blocked by an **unrelated concurrent Wave 5 conflict** (`error[E0761]` on `arena_mechanics.rs` vs `arena_mechanics/mod.rs` at `src/lib.rs:7:1`).

### Per-Packet Verdicts

| Packet | Owned Files | Critical | High | Medium | Low | Packet Verdict |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: |
| **`GAM-WP2`** | `scoring.rs`, `slashes.rs` | 0 | 1 | 2 | 1 | **REJECT** |
| **`GAM-WP5`** | `adapters/target_art.rs`, `adapters/imaging_triage.rs` | 0 | 2 | 1 | 1 | **REJECT** |
| **`GAM-WP6`** | `adapters/neuro_symbolic.rs`, `adapters/parity_harding.rs` | 0 | 0 | 0 | 3 | **ACCEPT** |
| **`GAM-WP7`** | `adapters/quality_dfm.rs`, `adapters/h6_master.rs`, `adapters/codebase.rs` | 0 | 2 | 1 | 4 | **REJECT** |
| **`GAM-WP19`** | `triage_profiles.rs`, `adapters/{colab_burst,annotations_dailies,story_pipeline,multi_driver_audit,qap_qar,bioportal_gis}.rs` | 0 | 1 | 2 | 4 | **REJECT** |

---

## 1. Static Hygiene & Policy Compliance Matrix (All 16 Files)

| File | Lines (`< 500`) | Header (`CC BY-NC-ND 4.0`) | `f32`/`f64` | `unsafe` | Banned Vocab | `todo!`/`panic!` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `crates/synth-gamification/src/scoring.rs` | 423 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/slashes.rs` | 413 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/adapters/target_art.rs` | 325 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/adapters/imaging_triage.rs` | 264 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/adapters/neuro_symbolic.rs` | 300 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/adapters/parity_harding.rs` | 309 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/adapters/quality_dfm.rs` | 404 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/adapters/h6_master.rs` | 426 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/adapters/codebase.rs` | 279 (OK) | PASS | 0 | 0* | 0 | 0 |
| `crates/synth-gamification/src/triage_profiles.rs` | 278 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/adapters/colab_burst.rs` | 217 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/adapters/annotations_dailies.rs` | 202 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/adapters/story_pipeline.rs` | 160 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/adapters/multi_driver_audit.rs` | 201 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/adapters/qap_qar.rs` | 174 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/adapters/bioportal_gis.rs` | 166 (OK) | PASS | 0 | 0 | 0 | 0 |

*\*`codebase.rs:35` matches the word only inside a doc comment describing the zero-unsafe check; no `unsafe` block exists.*

`git status --short crates/synth-gamification` shows the standalone crate is untracked (`?? crates/synth-gamification/`), with all 16 files present at their packet-owned paths.

---

## 2. Test & Clippy Verification Results

All commands executed with `$env:CARGO_TARGET_DIR = "C:\github\synth\target-gamification"`.

### Targeted `cargo test -p synth-gamification --lib <module>` (Sequential)

| Module Filter | Tests Run | Result | Exit Code |
| :--- | :---: | :---: | :---: |
| `scoring` | 6 | 6 passed, 0 failed | 0 |
| `slashes` | 8* | 8 passed, 0 failed | 0 |
| `adapters::target_art` | 3 | 3 passed, 0 failed | 0 |
| `adapters::imaging_triage` | 5 | 5 passed, 0 failed | 0 |
| `adapters::neuro_symbolic` | 4 | 4 passed, 0 failed | 0 |
| `adapters::parity_harding` | 5 | 5 passed, 0 failed | 0 |
| `adapters::quality_dfm` | 3 | 3 passed, 0 failed | 0 |
| `adapters::h6_master` | 3 | 3 passed, 0 failed | 0 |
| `adapters::codebase` | 3 | 3 passed, 0 failed | 0 |
| `triage_profiles` | 4 | 4 passed, 0 failed | 0 |
| `adapters::colab_burst` | 4 | 4 passed, 0 failed | 0 |
| `adapters::annotations_dailies` | 3 | 3 passed, 0 failed | 0 |
| `adapters::story_pipeline` | 3 | 3 passed, 0 failed | 0 |
| `adapters::multi_driver_audit` | 3 | 3 passed, 0 failed | 0 |
| `adapters::qap_qar` | 3 | 3 passed, 0 failed | 0 |
| `adapters::bioportal_gis` | 3 | 3 passed, 0 failed | 0 |

*\*Substring filter `slashes` ran all 6 `slashes::tests::*` tests plus `scoring::tests::escrow_40_60_conservation_across_odd_remainders_and_slashes` and `scorecard::tests::natural_person_scorecard_has_zero_slashes_and_clean_coaching_view`. Unique unit tests in the 16 audited files: **61 / 61 passed**.*

### `cargo clippy -p synth-gamification --all-targets`

- **Result:** Exit code `1` — **blocked by unrelated Wave 5 file conflict**:
  `error[E0761]: file for module 'arena_mechanics' found at both "crates\synth-gamification\src\arena_mechanics.rs" and "crates\synth-gamification\src\arena_mechanics\mod.rs"` (`crates\synth-gamification\src\lib.rs:7:1`).
- Also observed unrelated Cargo workspace warning: `patch blitz-dom v0.3.0-beta.4 ... was not used in the crate graph`.
- Clippy could not complete on Wave 2 modules until the concurrent `arena_mechanics` refactor resolves; re-run `cargo clippy -p synth-gamification --all-targets` during re-audit.

---

## 3. Detailed Findings by Severity

### High Severity (Must Fix Before Acceptance)

#### H1 — `GAM-WP19`: `camelCase` / `kebab-case` Bypass of Universal Fail-Closed Waiver Deny-List
- **Location:** `crates/synth-gamification/src/triage_profiles.rs:13-26`, `145-148`, `169-174`
- **Issue:** `UNIVERSAL_FAIL_CLOSED_INVARIANTS` contains only `snake_case` literals (`"raymarch_max_steps"`, `"js_eval_calls"`, `"general_flash_peak_milli_hz"`, `"red_flash_peak_milli_hz"`, `"magenta_sentinel_ratio_bps"`, `"hud_overlap_px2"`, `"ast_stub_count"`, `"blind_edit_count"`, `"licensing_compliant"`, `"external_egress_requests"`, `"unit_conflation_firewall"`, `"natural_person_no_slash"`). `is_universal_fail_closed_invariant` only runs `.trim().to_ascii_lowercase()`.
- **Adversarial Vector:** Passing canonical RDF/ontology `camelCase` identifiers used across Doc 08 §1, Doc 11 §4.1, and `synth-scoring-rules.n3` — e.g. `"raymarchMaxSteps"`, `"jsEvalCalls"`, `"generalFlashPeakMilliHz"`, `"licensingCompliant"`, `"astStubCount"` — or `kebab-case` (`"js-eval-calls"`) returns `false`, so `validate_triage_profile_lock` returns `Ok(())` and admits waivers for universal safety invariants.
- **Remediation:** Canonicalize inputs by stripping `_`/`-`/whitespace after lowercasing (and comparing against stripped deny-list keys), and check `requested_waivers` against `default_waivable_capabilities(lock.intent_profile)` (fail-closed allow-list).

#### H2 — `GAM-WP7`: `parse_h6_master_json` Silently Ignores `red_flash_peak_milli_hz` (ITU-R BT.1702 Safety Bypass)
- **Location:** `crates/synth-gamification/src/adapters/h6_master.rs:244-248`
- **Issue:**
  ```rust
  let harding_peak_milli_hz = obj
      .get("harding_peak_milli_hz")
      .or_else(|| obj.get("general_flash_peak_milli_hz"))
      .and_then(Value::as_u64)
      .ok_or_else(|| GamError::MissingMandatoryMetric("harding_peak_milli_hz".into()))?;
  ```
- **Adversarial Vector:** A manifest omitting `harding_peak_milli_hz` and supplying `{"general_flash_peak_milli_hz": 1200, "red_flash_peak_milli_hz": 4500}` passes `eval_h6_master()` even though red flash exceeds the `3000 mHz` photosensitive seizure ceiling.
- **Remediation:** When `harding_peak_milli_hz` is omitted, inspect both `general_flash_peak_milli_hz` and `red_flash_peak_milli_hz` and take their `max` (failing closed if `red_flash_peak_milli_hz` is malformed or missing when required, and always taking `max` with any present `red_flash_peak_milli_hz` even when `harding_peak_milli_hz` is also supplied).

#### H3 — `GAM-WP7`: Unchecked `u64` Addition Overflow in `parse_h6_master_json` Seam Conversion
- **Location:** `crates/synth-gamification/src/adapters/h6_master.rs:219`
- **Issue:** `let ceil_lsb = (milli + 999) / 1_000;` can overflow `u64` when `seam_report.max_delta_lsb_8bit` is parsed by `parse_decimal_scaled_u64(v, 3)` into a value in `(u64::MAX - 998)..=u64::MAX` (e.g., `18446744073709551.615`). In debug builds this panics (DoS crash); in release builds it wraps (`max(1)` prevents returning `0`, so eval still rejects, but the arithmetic itself overflows).
- **Remediation:** Use `milli.div_ceil(1_000)` (or `milli.saturating_add(999) / 1_000`).

#### H4 — `GAM-WP5`: Cross-Asset Proof Replay in `apply_target_art_to_proof_bundle`
- **Location:** `crates/synth-gamification/src/adapters/target_art.rs:151-169`
- **Issue:** Unlike sibling adapters `parity_harding.rs:116` and `colab_burst.rs:112`, `apply_target_art_to_proof_bundle` never checks `report.actual_artifact_sha256 == bundle.artifact_sha256` when `bundle.artifact_sha256` is non-empty.
- **Adversarial Vector:** An agent can submit a passing `TargetArtParityReport` computed for Asset A and apply it to Asset B's `DeterministicProofBundle`, receiving a `Ok(true)` verdict with no digest mismatch error.
- **Remediation:** Return `Err(GamError::InvalidDigest(_))` when `!bundle.artifact_sha256.is_empty() && bundle.artifact_sha256 != report.actual_artifact_sha256`.

#### H5 — `GAM-WP5`: Missing Rule 15 Magenta Sentinel & Non-Nocturnal Black-Void Gates in `imaging_triage.rs`
- **Location:** `crates/synth-gamification/src/adapters/imaging_triage.rs:40-48`, `79-111`
- **Issue:**
  1. `evaluate_tile_triage` enforces `foreground_black_void_ratio_bps >= 1_500` **only** when `report.profile == VisualTriageProfile::NocturnalLowKey` (lines 105–106). For all other 7 profiles — including `StandardDaylight` (`allows_dark_backdrop() == false`), `StudioTurntable`, `InteriorWarm`, `SpaceVacuum`, `Underwater`, `StylizedFlat`, and `MacroDetail` — even `foreground_black_void_ratio_bps = 10_000` (100% black void in the foreground subject) returns `Ok(true)`.
  2. `TileTriageReport` omits `magenta_sentinel_ratio_bps`, a Doc 11 §4.1 universal fail-closed invariant (`< 100 bps`, Rule 15 at `synth-scoring-rules.n3:470-480`).
- **Remediation:** Add `magenta_sentinel_ratio_bps` (fail at `>= 100` across all profiles) and enforce black-void ceilings for non-nocturnal profiles (e.g., `>= 3_500` for `IsolatedHeroObject` / `StandardDaylight` and foreground void checks across dark-backdrop profiles).

#### H6 — `GAM-WP2`: `scoring.rs` Efficiency Clamping Diverges From Doc 02 §3.1 (`[0, 20_000]` vs `[2_500, 17_500]`) & Leaves `ScoreInput` Multipliers Unclamped
- **Location:** `crates/synth-gamification/src/scoring.rs:120-132`, `174-189`, `384`, `387`
- **Issue:**
  1. `Doc 02 §3.1` mandates `EfficiencyRatioBps(A) = clamp(raw_ratio_bps, 2500, 17500)` (`[0.25x, 1.75x]`). Instead, `compute_efficiency_ratio_bps` clamps to **`[0, 20_000]`** (`0..=2.00x`). Existing tests (`scoring.rs:384` expecting `20_000` and `scoring.rs:387` expecting `100`) codify this divergence.
  2. `compute_core_score` (`scoring.rs:174-181`) neither clamps `input.efficiency_ratio_bps` to `[2_500, 17_500]` nor bounds `input.quality_mult_bps` to `<= 15_000` (`StewardExcellence`).
- **Adversarial Vector:** A caller passing `ScoreInput { quality_mult_bps: 1_000, efficiency_ratio_bps: 200_000, .. }` inflates a `0.10x` quality score up to the full `2.00x` (`20_000 bps`) combined ceiling; `compute_efficiency_ratio_bps(1_000, 400)` yields `20_000` (`2.00x`) instead of `17_500` (`1.75x`).
- **Remediation:** Clamp `compute_efficiency_ratio_bps` to `[2_500, 17_500]` (when `par_tokens > 0`; `0` on `GatesPassed == false`), validate/clamp `input.efficiency_ratio_bps` and `input.quality_mult_bps` inside `compute_core_score`, and update unit tests to match Doc 02 §3.1.

---

### Medium Severity

#### M1 — `GAM-WP2`: `compute_core_score` Does Not Suppress `capped_bonus_pts` on Failed Gate or Enforce `50% Base / 500` Bonus Cap
- **Location:** `crates/synth-gamification/src/scoring.rs:174-189`
- **Issue:** If a caller passes `quality_mult_bps = 0` (Fail tier) with `capped_bonus_pts = 150`, `compute_core_score` pays out `net_score_pts = 150` despite Doc 02 §3.1 specifying `CappedBonusPts = 0` on failed gates. It also trusts callers to pre-cap `capped_bonus_pts <= min(50% * base_points, 500)`.
- **Remediation:** Enforce `capped_bonus_pts == 0` when `quality_mult_bps == 0` (or add explicit `gates_passed: bool` flag) and cap `capped_bonus_pts` defensively.

#### M2 — `GAM-WP2`: `LicensingProvenance` Is Subject to the Non-Fraud Cap (Cross-Module with `types.rs`)
- **Location:** `crates/synth-gamification/src/slashes.rs:199` (delegates to `crates/synth-gamification/src/types.rs:183`)
- **Issue:** Doc 02 §4 states deliberate integrity violations (`LicensingProvenanceViolation`, `forbiddenToolBypassCount > 0`, host CDP spoofing) remain uncapped, whereas `SlashViolationClass::is_fraud` matches strictly `FraudSpoofing`. Callers emitting `LicensingProvenance` directly get capped at `min(40% base, 250)`.
- **Remediation:** Document or align `is_fraud()` / uncapped predicate explicitly across `types.rs` and `slashes.rs` with a dedicated test covering `LicensingProvenance` uncapping behavior if intended.

#### M3 — `GAM-WP7`: Caller-Supplied `web_budget_bytes` Is Never Bounded by `MAX_WEB_PACKAGE_BYTES` (250 MiB)
- **Location:** `crates/synth-gamification/src/adapters/quality_dfm.rs:53-61`, `201-206`
- **Issue:** `parse_quality_dfm_json` accepts arbitrary `web_budget_bytes` up to `u64::MAX`, and `eval_quality_dfm()` / `validate()` never verify `web_budget_bytes <= MAX_WEB_PACKAGE_BYTES`. A JSON payload with `web_bundle_bytes: 900_000_000, web_budget_bytes: 1_000_000_000` returns `eval_quality_dfm() == true` (4× over the 250 MiB web cap). Also note Doc 03/08 specify `< 250 MiB` whereas line 58 allows `<=`.
- **Remediation:** Cap or reject `web_budget_bytes > MAX_WEB_PACKAGE_BYTES` (and confirm strict `<` vs `<=` policy for the 250 MiB ceiling).

#### M4 — `GAM-WP19` / `GAM-WP5`: Enum Taxonomy Drift vs. Doc 11 §4.2–4.3 & Lossy Round-Trip Mapping
- **Location:** `crates/synth-gamification/src/triage_profiles.rs:31-37`, `59-68`, `89-100`; `crates/synth-gamification/src/adapters/imaging_triage.rs:18-27`
- **Issue:** Doc 11 §4.2 defines `PhotorealBiosphere`, `StylizedIllustrative`, `EngineeredTwinPrecision`, `InteractiveQapUi`, `DocumentaryArchiveScan` (used in `examples/asset-project-requirements-and-scorecard.q42.yaml`). `triage_profiles.rs` replaces 4 of 5 names (`PhotorealGrounded`, `ArchivalScientific`, `AbstractExperimental`, `TechnicalDiagram`). Doc 11 §4.3 defines `IsolatedHeroObject`, `FullBleedEnvironment`, `NocturnalLowKey`, `MinimalistMonochrome`, `FoliageCanopy`, `SymmetricTwin`, `LocomotionMode`, `StaticAsset`; both `triage_profiles.rs` and `imaging_triage.rs` diverge, collapsing both `IsolatedHeroObject` and `FullBleedEnvironment` into `VisualTriageProfile::StandardDaylight` (`from_visual_triage_profile(Underwater) == None`), losing `allows_border_touch()` on round-trip.
- **Remediation:** Align both enums to the canonical Doc 11 §4.2–4.3 / ontology taxonomy (or maintain explicit lossless `#[serde(alias = ...)]` mappings with 1-to-1 coverage).

#### M5 — `GAM-WP19`: `validate_triage_profile_lock` Allows Arbitrary Non-Waivable Capabilities Outside `default_waivable_capabilities`
- **Location:** `crates/synth-gamification/src/triage_profiles.rs:163-176`
- **Issue:** Under `PhotorealGrounded` (where `default_waivable_capabilities` returns `&[]`), `requested_waivers: vec!["dfm_watertight", "invert_normal_check"]` passes `validate_triage_profile_lock` as `Ok(())`. Also `steward_did` checks only non-empty whitespace rather than `did:` prefix / natural-person structure.
- **Remediation:** Reject requested waivers not present in `default_waivable_capabilities(lock.intent_profile)` unless accompanied by an explicit Steward `intentional_departures` record, and validate DID format.

---

### Low Severity & Cleanup Notes

1. **`GAM-WP7` (`adapters/quality_dfm.rs:171-175`, `249`):** Unused helper `fn req_u64` silenced via `let _ = req_u64;` inside `apply_to_proof_bundle`. Remove both the unused function and the silencer.
2. **`GAM-WP7` (`adapters/h6_master.rs:205-224`):** If JSON provides both `"max_seam_diff_lsb": 0` and `"seam_report": {"max_delta_lsb_8bit": 2.5}`, `parse_h6_master_json` short-circuits on `max_seam_diff_lsb` and ignores the failing `seam_report`. Prefer checking consistency or taking the worse (`max`) value.
3. **`GAM-WP7` (`adapters/quality_dfm.rs:130-157`):** `parse_decimal_scaled_u32` rejects scientific notation and errors on `> 38` fractional digits (fail-closed, harmless; asymmetric with `adapters/synth_audit.rs`).
4. **`GAM-WP7` (`adapters/codebase.rs:39`, `82-86`) & `GAM-WP19` (`adapters/multi_driver_audit.rs:95`):** Zero values for `max_file_lines`, `build_peak_rss_mib`, and `etalon_gpu_pass_us` pass without requiring a `files_scanned > 0` / `samples > 0` witness; `rss_budget_utilization_bps` uses `as u64` instead of `u64::try_from`.
5. **`GAM-WP2` (`slashes.rs:177`):** `root_cause_key` is trimmed but case-sensitive, so `"Door-Clip"` and `"door-clip"` do not deduplicate.
6. **`GAM-WP6` (`adapters/neuro_symbolic.rs:150-163`):** `apply_to_proof_bundle` permits partial track subsets (e.g., 1 of 5 tracks) instead of requiring `validate_complete_suite`; `track_name` is not matched against `CANONICAL_TRACK_NAMES`; `passed: true` with `score_bps: 0` is accepted.
7. **`GAM-WP6` (`adapters/parity_harding.rs:58, 72-82`) & `GAM-WP19` (`adapters/qap_qar.rs:21-28`, `adapters/colab_burst.rs:82-85`):** Upstream verification flags (`ml_dsa_65_sig_valid`, `qecp87_sig_valid`, `qap_64b_aligned`, `qar_chain_intact`, `cbor_ld_tag_valid`, `steward_approved_by_did`) are trusted booleans/non-empty strings because `synth-gamification/Cargo.toml` has no cryptographic crate. Document this trusted upstream boundary clearly. (Note: `parity_harding.rs:19,81` allows `max_pixel_diff_lsb <= 1` while `h6_master.rs:16,63` enforces strict `< 1` LSB — verified as expected.)
8. **`GAM-WP6` (`adapters/parity_harding.rs:55-61`):** `HardingReport` has no `harding_violations_detected` / `attenuated_frames` fields, and `Parity4ViewReport` delegates `inverted_normal_pixels` / IoU / MS-SSIM to sibling adapters (`imaging_triage.rs`, `target_art.rs`).
9. **`GAM-WP19` (`adapters/annotations_dailies.rs:77-80`):** `is_token_churn_exempt()` returns `true` when `steward_directed_revision && total_annotations > 0 && resolved_annotations == 0 && resolution_delta_bps > 0` (nonzero delta with 0 resolved pins); also lacks `directed_change_budget_tokens` tracking.
10. **`GAM-WP19` (`adapters/story_pipeline.rs:34, 70`) & Cross-Adapter Binding:** `StoryPipelineReport` carries a single `harding_peak_milli_hz` instead of separate general/red flash channels; additionally, `imaging_triage.rs`, `quality_dfm.rs`, `h6_master.rs`, `codebase.rs`, `annotations_dailies.rs`, `story_pipeline.rs`, `multi_driver_audit.rs`, `qap_qar.rs`, and `bioportal_gis.rs` lack an `artifact_sha256` field to cross-check against `bundle.artifact_sha256` on `apply_to_proof_bundle` (unlike `parity_harding.rs:116` and `colab_burst.rs:112`).

---

## 4. Verification Matrix Against Prompt Checklist

| Required Check | Status | Notes |
| :--- | :---: | :--- |
| CC BY-NC-ND 4.0 header, `< 500` lines, 0 floats, 0 banned vocab | **PASS** | All 16 files pass (`160`–`426` lines) |
| `NaturalPerson` zero-slash immunity + `HumanProtectionViolation` | **PASS** | Verified in `slashes.rs:115, 142-156` & `scoring.rs:156-171` |
| `oc:` unit-conflation firewall on all 4 non-point tags | **PASS** | Verified in `scoring.rs:151` (`check_point_unit_firewall` runs first) |
| `min(40%, 250)` non-fraud cap, fraud bypass, de-dup, max 1 strike | **PASS** | Overflow-free at `u128::MAX`; see M2 for `LicensingProvenance` note |
| Exact `40/60` conservation & `u128` overflow safety | **PASS** | `mul_bps_round_bankers_u128` & `scaled_rem_round_bankers_u128` exact |
| Doc 02 §3.1 efficiency clamp `[2500, 17500]` & `ScoreInput` bounds | **FAIL** | **H6** (`[0, 20_000]` + unclamped inputs), **M1** |
| `target_art.rs` empty mask returns `0` & bundle binding | **FAIL** | Empty/all-false mask returns `Ok(0)` PASS; missing bundle SHA-256 bind (**H4**) |
| `imaging_triage.rs` `inverted_normal_pixels > 0` & `NocturnalLowKey >= 1500` | **FAIL** | Both pass, but missing `magenta_sentinel_ratio_bps` & non-nocturnal void checks (**H5**) |
| `neuro_symbolic.rs` duplicate track ID rejection | **PASS** | `seen[slot]` bijection verified (`neuro_symbolic.rs:70`) |
| `parity_harding.rs` `2999` pass vs exact `3000` fail & 4-view `ML-DSA-65` | **PASS** | Both general & red channels strictly `< 3_000`; `artifact_sha256` bound |
| `quality_dfm.rs` 0-byte bundle fail-closed & dead code | **PASS** (with M3/L1) | 0-byte fails closed; fix unbounded `web_budget_bytes` (M3) & `let _ = req_u64;` (L1) |
| `h6_master.rs` strict `< 1 LSB` seam & red flash / overflow | **FAIL** | `< 1 LSB` passes on struct, but JSON parser ignores `red_flash_peak_milli_hz` (**H2**) & overflows `(milli + 999)` (**H3**) |
| `codebase.rs` `max_file_lines < 500` & sticky `zero_js_eval` | **PASS** | `499` passes, `500` fails, sticky-false verified |
| `triage_profiles.rs` universal fail-closed deny-list | **FAIL** | `camelCase`/`kebab-case` bypass (**H1**), taxonomy drift (**M4**), unchecked waivers (**M5**) |
| `colab_burst.rs` `< 5` steps premature completion | **PASS** | `0..=4` capped at `0`/`2500` bps and flagged premature |
| `annotations_dailies.rs` fake zero-delta rejection | **PASS** | `resolved > 0 && delta == 0` fails closed & disables churn exemption |
| `story_pipeline.rs` Harding `< 3000 mHz` | **PASS** | Reuses `HARDING_MAX_FLASH_MILLI_HZ_EXCLUSIVE` (`3_000`) |
| `multi_driver_audit.rs` 5 drivers & sticky `zero_js_eval` | **PASS** | Exact 5 drivers, `<= 33_333 us`, sticky-false |
| `qap_qar.rs` 64-byte alignment & QECP-87 | **PASS** | All 6 gates fail closed (upstream boolean boundary noted L7) |
| `bioportal_gis.rs` zero-OWL & non-native species | **PASS** | `zero_owl_bloat == false` & `non_native_species_count > 0` fail closed |
| `cargo clippy -p synth-gamification --all-targets` | **BLOCKED** | Unrelated Wave 5 `E0761` on `arena_mechanics` |

---

## 5. Required Fix Summary for Re-Audit

1. **`GAM-WP2`:** Fix `scoring.rs` efficiency clamp (`[2_500, 17_500]`), clamp/validate `ScoreInput` `efficiency_ratio_bps` and `quality_mult_bps`, handle `quality_mult_bps == 0` bonus suppression (H6, M1), and reconcile `LicensingProvenance` uncapping contract with Doc 02 §4 (M2).
2. **`GAM-WP5`:** Bind `report.actual_artifact_sha256` against `bundle.artifact_sha256` in `target_art.rs` (H4); add `magenta_sentinel_ratio_bps` and non-nocturnal black-void Rule 15 checks in `imaging_triage.rs` (H5).
3. **`GAM-WP7`:** Parse and take `max(general_flash_peak_milli_hz, red_flash_peak_milli_hz)` in `h6_master.rs` (H2); replace `(milli + 999) / 1_000` with `milli.div_ceil(1_000)` (H3); bound `web_budget_bytes <= MAX_WEB_PACKAGE_BYTES` (M3) and remove dead `req_u64` / `let _ = req_u64;` (L1) in `quality_dfm.rs`.
4. **`GAM-WP19`:** Normalize separators in `is_universal_fail_closed_invariant` so `camelCase`/`kebab-case` cannot bypass the deny-list (H1); validate `requested_waivers` against `default_waivable_capabilities` (M5); align `CreativeIntentProfile` / `TriageContext` / `VisualTriageProfile` with Doc 11 §4.2–4.3 (M4).
5. **Re-run** `cargo clippy -p synth-gamification --all-targets` once the concurrent Wave 5 `arena_mechanics` E0761 conflict clears.

VERDICT: REJECT


---

## Round 2 Re-Audit (GAM-WP2, WP5, WP7 & WP19 Fixes)

**Date:** 2027-01-02  
**Auditor Role:** Independent Skeptical Auditor & Adversarial Reviewer (`GAM-AUD-W2`, read-only on production code & fixtures)  
**Target Directory:** `C:\github\synth\target-gamification`  
**Scope:** Verify fixes in `scoring.rs`, `adapters/target_art.rs`, `adapters/imaging_triage.rs`, `adapters/h6_master.rs`, `adapters/quality_dfm.rs`, and `triage_profiles.rs` (`GAM-WP6` previously accepted in Round 1).

### Per-Packet Round 2 Verdicts

| Packet | Re-Audited Files | Critical | High | Medium (open) | Low (open) | Verdict |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: |
| **`GAM-WP2`** | `scoring.rs` | 0 | 0 | 3 | 1 | **ACCEPT** |
| **`GAM-WP5`** | `adapters/target_art.rs`, `adapters/imaging_triage.rs` | 0 | 0 | 2 | 2 | **ACCEPT** |
| **`GAM-WP6`** | *(accepted in Round 1)* | 0 | 0 | 0 | 3 | **ACCEPT** |
| **`GAM-WP7`** | `adapters/h6_master.rs`, `adapters/quality_dfm.rs` | 0 | 0 | 0 | 1 | **ACCEPT** |
| **`GAM-WP19`** | `triage_profiles.rs` | 0 | 0 | 1 | 2 | **ACCEPT** |

### 1. Static Hygiene & Policy Compliance Matrix (Re-Audited Files)

| File | Lines (`< 500`) | Header (`CC BY-NC-ND 4.0`) | `f32`/`f64` | `unsafe` | `todo!`/`unimplemented!`/`panic!` | Banned Vocab |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `crates/synth-gamification/src/scoring.rs` | 467 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/adapters/target_art.rs` | 360 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/adapters/imaging_triage.rs` | 372 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/adapters/h6_master.rs` | 440 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/adapters/quality_dfm.rs` | 424 (OK) | PASS | 0 | 0 | 0 | 0 |
| `crates/synth-gamification/src/triage_profiles.rs` | 390 (OK) | PASS | 0 | 0 | 0 | 0 |

### 2. Resolution Audit of Round 1 Findings

| Round 1 ID | File & Lines | Status | Verification Notes |
| :--- | :--- | :---: | :--- |
| **H1** | `triage_profiles.rs:146-163, 180-199` | **FIXED** | `normalize_identifier` strips `_`, `-`, and whitespace and lowercases before matching `UNIVERSAL_FAIL_CLOSED_INVARIANTS`. Tested against 20 `camelCase`/`PascalCase`/`kebab-case`/uppercase/mixed-separator bypass attempts. |
| **H2** | `adapters/h6_master.rs:253-275` | **FIXED** | `opt_u64` strictly parses `harding_peak_milli_hz`, `general_flash_peak_milli_hz`, and `red_flash_peak_milli_hz` (rejecting non-u64/`null`), max-merges all present channels, and returns `Err(GamError::MissingMandatoryMetric(_))` if only one of general/red is supplied without `harding_peak_milli_hz`. |
| **H3** | `adapters/h6_master.rs:129-163, 223` | **FIXED** | `(milli + 999) / 1_000` replaced with overflow-safe `milli.div_ceil(1_000)` and `u16::try_from(ceil_lsb.max(1)).unwrap_or(u16::MAX)`. `u64::MAX` / `18446744073709551` test passes with zero panic. |
| **H4** | `adapters/target_art.rs:155-171` | **FIXED** | `apply_target_art_to_proof_bundle` rejects `!bundle.artifact_sha256.is_empty() && bundle.artifact_sha256 != report.actual_artifact_sha256` with `Err(GamError::InvalidDigest(_))` before mutating `bundle.verified`, `sealed_digest_sha256`, or `sub_proof_digests`. |
| **H5** | `adapters/imaging_triage.rs:13, 17, 50-51, 94-98, 119-139` | **FIXED** | Adds `magenta_sentinel_ratio_bps` with hard fail at `> 0` across all 8 profiles (stricter than Rule 15 `< 100 bps`), validates `<= BPS_ONE`, and enforces `STANDARD_FOREGROUND_BLACK_VOID_FAIL_BPS = 500` across all 6 non-nocturnal/non-space profiles (`StandardDaylight`, `StudioTurntable`, `InteriorWarm`, `Underwater`, `StylizedFlat`, `MacroDetail`) plus `>= 1_500` on `NocturnalLowKey`. |
| **H6** | `scoring.rs:15, 18, 21, 127-144, 186-201` | **FIXED** | Efficiency clamped to `[2_500, 17_500]` bps in both `compute_efficiency_ratio_bps` (returns `0` when `par_tokens == 0`, overflow-free at `u128::MAX`) and `compute_core_score`. `quality_mult_bps` clamped to `MAX_COMBINED_MULT_BPS` (`20_000`, matching `capability_audit/schema.rs:78`), `combined_mult` capped at `20_000`, and `effective_q == 0` zeroes `combined_mult`, `gross_core`, and `effective_bonus`. |
| **M3** | `adapters/quality_dfm.rs:22, 57, 81-86, 206` | **FIXED** | `eval_quality_dfm()` and `validate()` reject `web_budget_bytes > MAX_WEB_PACKAGE_BYTES` (`250 * 1024 * 1024`); omitted JSON `web_budget_bytes` defaults to `MAX_WEB_PACKAGE_BYTES`. |
| **M5** | `triage_profiles.rs:117-144, 185-197` | **FIXED** | `validate_triage_profile_lock` checks every entry in `requested_waivers` against `default_waivable_capabilities(lock.intent_profile)` fail-closed (no collisions between waivable lists and universal deny-list). |
| **L1** | `adapters/quality_dfm.rs` | **FIXED** | Dead `fn req_u64` and `let _ = req_u64;` completely removed (0 hits). |
| **L2** | `adapters/h6_master.rs:229-233` | **FIXED** | `explicit_seam` and `report_seam` are both parsed unconditionally and merged via `a.max(b)`. |

### 3. Remaining Open Findings (Non-Blocking: 0 Critical, 0 High)

#### Medium Severity
1. **`GAM-WP2` (`scoring.rs:186` vs. Doc 02 §3.1):** `bounded_q` caps `input.quality_mult_bps` at `MAX_COMBINED_MULT_BPS` (`20_000`), consistent with `capability_audit/schema.rs:78` (`Exemplary_FullSynthMastery => 20_000`), whereas Doc 02 §3.1 lists `StewardExcellence = 15_000`. Reconcile the spec and `schema.rs` / `scoring.rs` ceiling.
2. **`GAM-WP2` (`scoring.rs:188, 196` — partial M1):** `effective_q == 0` bonus suppression is fixed, but `capped_bonus_pts` upper cap (`<= min(50% * base_points, 500)`) is still trusted to the caller, and passing `efficiency_ratio_bps: 0` with `effective_q > 0` clamps up to `2_500` instead of modelling an explicit `gates_passed: bool` flag.
3. **`GAM-WP2` (`slashes.rs:199` / `types.rs:183` — carried M2):** Outside Round 2 scope; `LicensingProvenance` remains subject to the non-fraud cap (`min(40% base, 250)`).
4. **`GAM-WP5` (`adapters/imaging_triage.rs:50-51, 313-325`):** `#[serde(default)]` on `magenta_sentinel_ratio_bps` preserves legacy-JSON compatibility but silently defaults omitted JSON fields to `0` (passing the gate). Prefer requiring this universal invariant explicitly in v2 schema deserialization.
5. **`GAM-WP5` (`adapters/imaging_triage.rs:124`):** `VisualTriageProfile::SpaceVacuum` exempts `foreground_black_void_ratio_bps` up to `10_000 bps` (100% black foreground), conflating unlit vacuum sky backdrop with foreground albedo/shading failure. Consider separating whole-frame sky void from foreground unlit-hole checks.
6. **`GAM-WP19` / `GAM-WP5` (`triage_profiles.rs:31-37, 59-68, 89-100` — carried M4):** Enum taxonomy drift vs. Doc 11 §4.2–4.3 and lossy `FullBleedEnvironment`/`Underwater` mapping remain deferred for API compatibility.

#### Low Severity & Hardening Notes
1. **`GAM-WP2` (`scoring.rs:112`):** Only clippy warning in the 6 re-audited files: `clippy::manual_is_multiple_of` (`den % 2 == 0` → `den.is_multiple_of(2)`).
2. **`GAM-WP5` (`adapters/target_art.rs:163` & `adapters/imaging_triage.rs`):** Empty `bundle.artifact_sha256` skips the replay digest check in `target_art.rs` (matching sibling adapters), and `TileTriageReport` still lacks an `artifact_sha256` field to cross-check against `bundle.artifact_sha256`.
3. **`GAM-WP7` (`adapters/quality_dfm.rs:57`):** Allows `web_budget_bytes <= MAX_WEB_PACKAGE_BYTES` (`250 MiB`); Doc 03/08 specify `< 250 MiB`.
4. **`GAM-WP19` (`triage_profiles.rs:146-151, 181`):** Standalone `is_universal_fail_closed_invariant` does not strip `.`, `:`, namespace prefixes (e.g. `synthg:`), or zero-width characters (e.g. `\u{200B}`), though `validate_triage_profile_lock` remains airtight fail-closed via the exact `default_waivable_capabilities` allow-list. `steward_did` checks non-empty whitespace rather than `did:` format.

### 4. Sequential Test & Clippy Results (Round 2)

All commands executed with `$env:CARGO_TARGET_DIR = "C:\github\synth\target-gamification"`.

| Command / Filter | Tests Run | Result | Exit Code |
| :--- | :---: | :---: | :---: |
| `cargo test -p synth-gamification --lib scoring` | 7 | 7 passed, 0 failed | 0 |
| `cargo test -p synth-gamification --lib adapters::target_art` | 4 | 4 passed, 0 failed | 0 |
| `cargo test -p synth-gamification --lib adapters::imaging_triage` | 6 | 6 passed, 0 failed | 0 |
| `cargo test -p synth-gamification --lib adapters::h6_master` | 4 | 4 passed, 0 failed | 0 |
| `cargo test -p synth-gamification --lib adapters::quality_dfm` | 4 | 4 passed, 0 failed | 0 |
| `cargo test -p synth-gamification --lib triage_profiles` | 6 | 6 passed, 0 failed | 0 |
| `cargo clippy -p synth-gamification --all-targets` | — | Passed (24 crate-wide warnings; only 1 in re-audited files: `scoring.rs:112` `manual_is_multiple_of`; prior Wave 5 `E0761` cleared) | 0 |

Total re-audited unit tests: **31 / 31 passed** (`+7` new regression tests since Round 1).

VERDICT: ACCEPT
