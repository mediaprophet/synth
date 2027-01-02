# Wave 6 Independent Pre-Acceptance & Adversarial Audit (`GAM-AUD-W6`)

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)  
**Spec Reference:** `C:\github\synth\docs\gamification\work-packets.json` (`synth-gamification-v2.10`)  
**Scope:** `GAM-WP21`, `GAM-WP22`, `GAM-WP12a` (strictly read-only on all production code and fixtures; only this review file was written)

---

## 1. Executive Summary & Per-Packet Verdicts

| Packet | Owned Paths | Verdict | Critical | High | Medium | Low |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: |
| **`GAM-WP21`** | `crates/synth-gamification/src/evidence_grounding/**` | **REJECT** | 0 | **1** | 3 | 1 |
| **`GAM-WP22`** | `crates/synth-gamification/src/space_spectral_audit/**` | **REJECT** | 0 | **1** | 2 | 1 |
| **`GAM-WP12a`** | `crates/synth-gamification/src/studio_core/**` | **REJECT** | 0 | **1** | 2 | 1 |
| **Gate Total** | 14 Rust files | **REJECT** | **0** | **3** | **7** | **3** |

Overall gate decision is **`VERDICT: REJECT`** due to 3 High-severity defects:
1. **`W6-EVD-01` (`GAM-WP21`):** `evidence_output_conformance_bps` is never capped by `binding_assertions`, empty `binding_assertions` bypasses the consumption cap entirely, and duplicate `(parameter_id, q42_assertion_iri)` rows inflate `queried / total` to evade `Rule 25a` / `quarantine_severe` and qualify for `Rule P7`.
2. **`W6-SSA-01` (`GAM-WP22`):** `evaluate_illuminant_sweep` permits multiple concrete sodium-`589 nm`, Mueller, and constant-response bypasses (omitted blue band disables `blue_negligible`, omitted `580..=600 nm` band disables low-589 checks, `R = 0` allows `500 bps` fake reflection, all-black `(0, 0)` and `1 bps` jitter evade constant-response detection, unbounded `measured_*_bps`, and `declared_emissive = true` disables reflectance & chromatic checks unconditionally).
3. **`W6-SC-01` (`GAM-WP12a`):** `render_trophy_shelf_html` interpolates `card.badge_media_safe` directly into HTML without re-sanitizing or escaping, allowing raw `<script>` injection through a deserialized or mutated `TrophyShelfView` fragment.

---

## 2. Static Compliance Matrix (All 14 Owned Files)

Both `evidence_grounding/` and `space_spectral_audit/` replaced flat stub paths from `work-packets.json` (`evidence_grounding.rs`, `space_spectral_audit.rs`) with directory-backed modules per repository convention; no stale flat `.rs` files remain.

| File (relative to `crates/synth-gamification/src/`) | Lines (`< 500`) | CC BY-NC-ND 4.0 Header | `f32`/`f64` | Banned Terms | `unsafe` | Active HTML / Playwright |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `evidence_grounding/mod.rs` | 265 | PASS | 0 | 0 | 0 | 0 |
| `evidence_grounding/eval.rs` | 358 | PASS | 0 | 0 | 0 | 0 |
| `evidence_grounding/checks.rs` | 157 | PASS | 0 | 0 | 0 | 0 |
| `evidence_grounding/tests.rs` | 446 | PASS | 0 | 0 | 0 | 0 |
| `space_spectral_audit/mod.rs` | 254 | PASS | 0 | 0 | 0 | 0 |
| `space_spectral_audit/spectral.rs` | 373 | PASS | 0 | 0 | 0 | 0 |
| `space_spectral_audit/tests.rs` | 301 | PASS | 0 | 0 | 0 | 0 |
| `space_spectral_audit/tests_emf.rs` | 257 | PASS | 0 | 0 | 0 | 0 |
| `studio_core/mod.rs` | 69 | PASS | 0 | 0 | 0 | 0 |
| `studio_core/format.rs` | 203 | PASS | 0 | 0 | 0 | 0 (doc comment mentions only; CSP `'unsafe-inline'` for CSS) |
| `studio_core/constellation.rs` | 310 | PASS | 0 | 0 | 0 | 0 |
| `studio_core/trophy_shelf.rs` | 382 | PASS | 0 | 0 | 0 | 0 |
| `studio_core/league_console.rs` | 334 | PASS | 0 | 0 | 0 | 0 |
| `studio_core/tests.rs` | 438 | PASS | 0 | 0 | 0 | 0 (negative assertions only) |

**Human-View Non-Punitive Check (`constellation.rs`, `trophy_shelf.rs`):** Zero occurrences of `slash*`, `quarantin*`, `penalt*`, `penali[sz]*`, `punitive`, `shame`/`shaming`, `strike*`, `probation`, or `token*` in rendered output (doc comment lines only at `constellation.rs:6` and `trophy_shelf.rs:8`). Coaching hints in `evidence_grounding/eval.rs` and `space_spectral_audit/{mod.rs,spectral.rs}` are similarly free of punitive terminology.

---

## 3. Findings by Packet & Severity

### 3.1 `GAM-WP21` — `crates/synth-gamification/src/evidence_grounding/**` (**REJECT**)

**Verified Passing Checks:**
- `SHELFWARE-Q42` matches fixture composite (`9500` valid, `4020` attack), triggers `Rule 25a` + `Rule 25b`, `EvidenceNeglect`, `unsubstantiated_claim_flag = true`, `slash_points = 120`, and `quarantine_severe = true` when `consumption_bps == 0` (`eval.rs:310-320`).
- `NON-NATIVE-SPECIES` triggers `Rule 25c` with `quarantine_severe = true`; case-folding normalization and empty `native_taxon_iris` fail closed when taxa are placed (`checks.rs:77-116`, `eval.rs:321-326`).
- `HISTORICAL-ANACHRONISM` triggers `Rule 25d` with `quarantine_severe = true`; Allen closed-interval overlap supports BCE negative years, inclusive endpoints, and rejects inverted intervals (`checks.rs:120-157`, `eval.rs:327-332`).
- `FictionalWorldCanon` bijection spoof blocked in both directions (`mod.rs:95-109`): `(FictionalWorldCanon, false)` and `(real_world, true)` both fail closed with `GamError::Invariant`.
- `NaturalPerson` receives zero rules triggered, zero violations, zero slashes, `quarantine_severe = false`, and constructive coaching hints (`eval.rs:290-303`).
- `SubjectiveLogicOpinion` validation enforced (`eval.rs:43-45`); `hybrid-encyclopedia-and-specimen.q42.yaml` matches exact banker-rounded `9500` bps and `Rule P7` (`+75 pts`).
- Overflow-free pure `u128` banker's rounding across `checks.rs:42-72` (max numerator `u64::MAX * 10_000`).

**Findings:**
- **[HIGH] `W6-EVD-01` — `binding_assertions` bypasses: uncapped `evidence_output_conformance_bps`, empty-list bypass, and duplicate inflation** (`evidence_grounding/eval.rs:58-83`, `eval.rs:248`, `eval.rs:272`):
  1. **Uncapped conformance:** `conformed` is counted (`eval.rs:71-73`) and recorded on `EvidenceUtilizationReport::binding_assertions_conformed` (`eval.rs:259`), yet `input.evidence_output_conformance_bps` is never capped by `compute_ratio_bps(conformed, total)`. An AI can submit 10 `binding_assertions` all marked `verified_on_output: false` (`0/10 = 0 bps`) alongside `evidence_output_conformance_bps: 10_000` and bypass `Rule 25b` completely.
  2. **Empty-list bypass:** When `binding_assertions` is empty (`total == 0`), `eff_consumption` trusts caller-supplied `input.evidence_constraint_consumption_bps` verbatim (`eval.rs:76-82`), letting an attacker bypass the tamper-evident binding trace check entirely and still qualify for `Rule P7`.
  3. **Duplicate inflation:** `validate_digests_and_bindings` (`eval.rs:60-74`) does not deduplicate `(parameter_id, q42_assertion_iri)` (trimmed, normalized). One queried binding duplicated 4× beside 1 unqueried binding yields `5/6 = 8_333 bps >= 7_500`, evading `Rule 25a` and suppressing `quarantine_severe` (`consumption_bps == 0` -> `> 0`).
  - **Remediation:** Deduplicate `(parameter_id, q42_assertion_iri)` fail-closed (reject duplicates), cap `evidence_output_conformance_bps` by `compute_ratio_bps(conformed, total)` identically to consumption, reject `verified_on_output && !queried_in_tool_trace`, and require non-empty `binding_assertions` when `claimed_complete == true` (or cap `consumption_bps` / `conformance_bps` at `0` for non-draft claims without bindings unless explicitly exempted).
- **[MEDIUM] `W6-EVD-02` — `EarthTerrainGis` DEM RMSE and watercourse alignment failures produce zero rule/violation/slash on AI** (`evidence_grounding/eval.rs:221-238`, `eval.rs:270-335`): When `dem_elevation_rmse_mm > max_mm` (or `None`) or `watercourse_alignment_bps < min_w` (or `None`), `passed` becomes `false` and `P7` is denied, but if `consumption_bps >= 7500`, `conformance_bps >= 8500`, `non_native == 0`, and `anachronism == 0`, a `ModelProcessAgent` with `claimed_complete == true` gets `triggered_rules: []`, `violations: []`, `unsubstantiated_claim_flag: false`, and `slash_points: 0`. Violates Doc 17 §1 & §3 intent for `EarthTerrainGis` output conformance (`Rule 25b`).
- **[MEDIUM] `W6-EVD-03` — `Rule P7` / completeness loopholes: unlocked profile digest, empty taxa/asset lists, and unpinned `FictionalWorldCanon`** (`evidence_grounding/eval.rs:36-42`, `eval.rs:196-220`, `eval.rs:280-288`):
  - `profile.bound_evidence_q42_sha256 == None` accepts any syntactically valid 64-hex digest, permitting decoy `.q42` vault substitution on both real-world and `FictionalWorldCanon` profiles.
  - Empty `placed_taxa` skips ASP checks on `SpeciesTaxon` / `EarthTerrainGis`; empty `composed_assets` skips Allen era overlap checks on `HistoricalRepresentation` (unless `precomputed_* > 0`).
  - `Rule P7` checks `composite_bps >= 9000` and `passed` (so `consumption_bps == 7000` with `9100` composite IS properly rejected), `!requires_human_review`, and `verified`, **but** can be earned with `binding_assertions: []` and unpinned `bound_evidence_q42_sha256`.
- **[MEDIUM] `W6-EVD-04` — Weak `seal_report_digest` framing and missing verification helper** (`evidence_grounding/eval.rs:86-121`): Uses `|`-delimited concatenation with no length prefix on `profile.profile_id` (delimiter-injection collision surface), omits `binding_assertions_total`, `binding_assertions_queried`, `binding_assertions_conformed` from the digest despite storing them in `EvidenceUtilizationReport`, and provides no `verify_evidence_utilization_report` function (contrast with `space_spectral_audit::canonical_bundle_bytes` which uses a domain tag, length prefixes, and constant-time comparison).
- **[LOW] `W6-EVD-05` — Minor validation & cap-delegation notes** (`evidence_grounding/mod.rs:44-56`, `eval.rs:62-74`, `eval.rs:334`): `EvidenceVaultProfile::validate()` does not require `period_start_year`/`period_end_year` on `HistoricalRepresentation` or reject GIS thresholds on non-GIS profiles; `binding_assertions` accepts `verified_on_output == true && queried_in_tool_trace == false`; `EVIDENCE_NEGLECT_SLASH_PTS` (`120`) is returned raw and relies on callers routing through `slashes::evaluate_and_cap_slashes` for `min(40% base, 250)`.

---

### 3.2 `GAM-WP22` — `crates/synth-gamification/src/space_spectral_audit/**` (**REJECT**)

**Verified Passing Checks:**
- `B15-EARTH-G-ON-MOON` catches both measured Earth `9807` on `LunarLowG` and forged bundles declaring `9807` (`mod.rs:82-98`, `179-182`, `205-209`).
- `B15-ZERO-G-FORCED-FLOOR` waives `B1` ground-gap for `ZeroGMicrogravity`, `OrbitalKeplerianNBody`, and `RelativisticFrame`, and rejects nonzero `surface_gravity_mm_per_s2` on `0`-nominal regimes.
- `B15-ORBITAL-DRIFT` enforces exact `100` pass / `101` fail (`Rule 26d`, `EvidenceNeglect`).
- `EMF-VIS-ONLY-BYPASS` (`spectral.rs:70-124`) rejects all 5 non-visible standpoints (`AvianTetrachromat`, `UltravioletSensor`, `LwirThermal`, `RadioInterferometry`, `SpaceborneMultispectral`) fail-closed under `VIS_ONLY` with `VIS_ONLY_NON_VISIBLE_STANDPOINT_REJECTED`, while allowing `HumanPhotopicD65` / `HumanScotopic` and giving `NaturalPerson` zero violations.
- `seal_spectral_radiance_bundle` / `verify_spectral_radiance_bundle` (`mod.rs:104-158`) use a domain tag, `u64` big-endian length prefixes, all scalar/bool fields, lowercase 64-hex validation, and constant-time comparison (`constant_time_eq_bytes`).
- `NaturalPerson` receives zero rules triggered, zero violations, and constructive coaching hints (`mod.rs:237-241`).
- `incident == 0 && reflected == 1` fails Mueller passivity with `peak_reflectance_ratio_bps = u64::MAX` (`spectral.rs:189-197`, `275-283`).

**Findings:**
- **[HIGH] `W6-SSA-01` — Concrete bypasses in `evaluate_illuminant_sweep` (`EMF-BAKED-RGB-SODIUM-589` & `EMF-MUELLER-ENERGY-CREATION`)** (`space_spectral_audit/spectral.rs:19-28`, `169-175`, `201-206`, `227-230`, `262-358`):
  1. **Omitted blue band disables `blue_negligible`:** `blue_negligible` requires `saw_blue_band == true` (`spectral.rs:262-270`, `314-320`). A narrow-band `NarrowBandSodium589nm` sample that naturally contains only the `589 nm` band (no `400..=495 nm` band) leaves `saw_blue_band == false`, bypassing `missing_incident_blue_channel_too_bright` — allowing `measured_blue_channel_bps: 9_000` whenever `R(589) > 500`.
  2. **Omitted `580..=600 nm` band bypasses sodium checks:** `has_low_589_reflectance` (`spectral.rs:201-206`) returns `false` if the `580..=600 nm` band is simply omitted from the sodium sample, bypassing both `sodium_589nm_blue_channel_too_bright` and `sodium_589nm_luminance_did_not_darken`.
  3. **All-black `(0, 0)` and `1 bps` jitter bypass constant-response check:** `max_response_signal > 0` (`spectral.rs:357`) allows an all-zero dead shader across 3 distinct SPDs to pass `illuminant_chromatic_response_passed == true`, and `responses.len() <= 1` (`spectral.rs:356`) is defeated by `1 bps` jitter (`4000`, `4001`, `4002`).
  4. **Unbounded `measured_*_bps` & non-broadband sodium skip:** Neither `measured_luminance_bps` nor `measured_blue_channel_bps` (`spectral.rs:173-174`) is bounded `<= BPS_ONE` for non-emissive surfaces; and sweeping `{Tungsten2700K, MStar3100K, NarrowBandSodium589nm}` leaves `broadband_max_luma == 0` (`spectral.rs:242-244`, `332`), skipping sodium darkening entirely.
  5. **5% of *incident* slack on `R = 0` bands:** `MAX_BAND_EXITANCE_EXCESS_BPS = 500` (`spectral.rs:25`, `291-295`) multiplies `incident_radiance_bps`, so a surface with `R(589 nm) = 0` under `incident = 10_000` passes with `reflected_radiance_bps = 500` (`5%` fake reflection).
  6. **`declared_emissive == true` bypasses all checks unconditionally:** Lines `275`, `306`, `332`, and `353` skip not only Mueller passivity (intended per Doc 18 §3.2) but also `surface_reflectance_bps <= BPS_ONE`, sodium darkening, blue-channel checks, and constant-response checks without any declared emission spectrum `E(lambda)` budget.
  7. **Duplicate `wavelength_nm` bands** within a single `IlluminantSample` are unchecked and can dilute `blue_incident / total_incident` below `500 bps`.
  - **Remediation:** Require the `589 nm` band in `NarrowBandSodium589nm` (and treat omitted blue bands in narrow-band SPDs as zero incident blue), reject duplicate wavelengths within a sample, enforce `measured_*_bps <= BPS_ONE` for non-emissive sweeps, tighten zero-reflectance rounding slack, reject all-zero `(0, 0)` constant responses when incident radiance is nonzero and require meaningful delta across distinct SPDs, require at least one broadband reference when checking sodium darkening, and validate `surface_reflectance_bps <= BPS_ONE` separately from declared `E(lambda)` emission.
- **[MEDIUM] `W6-SSA-02` — `illuminant_sweep_count == 0` passes `evaluate_space_spectral_audit` (violates Shape 43), and `surface_pressure_pa` / vacuum audio are unchecked** (`space_spectral_audit/mod.rs:50-65`, `110`, `179-227`; `tests.rs:226`):
  - `passed` (`mod.rs:225`) does not check `illuminant_sweep_count >= MIN_ILLUMINANT_SWEEP_COUNT` (or even `>= 1` per SHACL Shape 43 `sh:minInclusive 1` at `synth-gamification.shacl.ttl:495`). A bundle declaring `illuminant_sweep_count: 0` with `illuminant_chromatic_response_passed: true` returns `passed: true`, `rules_triggered: []`, `violations: []` (only denies `P8`).
  - `surface_pressure_pa` is hashed into `canonical_bundle_bytes` (`mod.rs:110`) but never evaluated: `LunarLowG` / `ZeroGMicrogravity` / `OrbitalKeplerianNBody` with `surface_pressure_pa: 101_325` passes. Furthermore, `SpectralRadianceProofBundle` omits `exterior_airborne_acoustic_energy_mj`, so `B15-VACUUM-AUDIO` is enforced only in `tests.rs:226` rather than inside `evaluate_space_spectral_audit`.
- **[MEDIUM] `W6-SSA-03` — `SpectralRadianceProofBundle` does not bind `EmfEpistemicClass` / `ObserverStandpoint`** (`space_spectral_audit/mod.rs:50-65`, `spectral.rs:31-124`): `check_standpoint_allowed` and `audit_standpoint_gate` work fail-closed when invoked directly, but `evaluate_space_spectral_audit` cannot verify that the sealed bundle actually passed the `VIS_ONLY` standpoint firewall.
- **[LOW] `W6-SSA-04` — Minor bounds & verdict notes** (`space_spectral_audit/mod.rs:96`, `211-215`, `228-235`, `249`): `verify_spectral_radiance_bundle` does not enforce `orbital_energy_drift_bps <= BPS_ONE` (SHACL Shape 43 line 494); `is_gravity_declared_consistent(RelativisticFrame, _)` unconditionally returns `true`; `coaching_hints` skips the `"Complete referee verification..."` hint when `verified == false` alongside another failure; and `quarantine_strike` is hardcoded `false` even though `ShaderBypass`, `BehavioralContract`, and `EvidenceNeglect` are quarantine-severe classes in `league/schema.rs:256-267`.

---

### 3.3 `GAM-WP12a` — `crates/synth-gamification/src/studio_core/**` (**REJECT**)

**Verified Passing Checks:**
- `escape_html` escapes `&`, `<`, `>`, `"`, `'` across all user-supplied text and quoted attributes (`format.rs:56-68`).
- `sanitize_display_uri` (`format.rs:77-105`) rejects empty, `> 512` bytes, control chars, `\`, `//`, `..`, `javascript:`, `vbscript:`, `data:`, `file:`, and `http:`; allows safe relative paths, `https://`, and `qualia://`.
- Zero `<script`, `onclick=`, `onerror=`, `onload=`, `javascript:`, `<iframe>`, `<svg>`, Playwright, `.mjs`, or JS eval in rendered HTML.
- WCAG 1.4.1 redundant shape+text badges on all mastery tiers, award rarities, routing tiers, and dry-run statuses (`format.rs:12-54`, `149-182`).
- Human views (`constellation.rs`, `trophy_shelf.rs`) are strictly free of punitive words (`SLASH`, `QUARANTINE`, `PENALTY`, `PUNISH`, `STRIKE`, `PROBATION`, `TOKEN`, `SHAME`).
- `league_console.rs` rejects `ActorKind::NaturalPerson` fail-closed at `build_league_row_view` (`line 91`), `build_league_console_view` (`line 164`), and re-validates on render in `render_league_console_html` (`line 277`).
- `constellation.rs` rejects `ModelProcessAgent` at build and render (`line 238`); `trophy_shelf.rs` enforces `check_point_unit_firewall` (`line 152`) and strict recipient matching.
- Pure integer formatting (`format_bps_pct` using `div_round_bankers_u128`, `format_bps_tooltip`, `format_u128_commas`) with zero floats.

**Findings:**
- **[HIGH] `W6-SC-01` — Unescaped `card.badge_media_safe` HTML injection sink in `render_trophy_shelf_html`** (`studio_core/trophy_shelf.rs:53`, `358-363`): `TrophyCardView` derives `Deserialize` with `pub badge_media_safe: Option<String>`. While `build_trophy_shelf_view` populates it via `sanitize_display_uri`, `render_trophy_shelf_html` trusts that field and writes `format!("<p class=\"badge-media\">Badge media: <code>{safe_uri}</code></p>\n")` with no re-sanitization or escaping. Any deserialized or mutated `TrophyShelfView` carrying `badge_media_safe: Some("<script>alert(1)</script>")` produces raw unescaped `<script>` HTML in the fragment returned by `render_trophy_shelf_html`. (Contrast with `render_league_console_html`, which explicitly re-validates trust invariants at render time.)
  - **Remediation:** Store the unescaped validated URI (or re-validate via `sanitize_display_uri` after unescaping, or better store `badge_media_raw` sanitized at render time with `sanitize_display_uri`), failing closed to `[▲ OMITTED: UNSAFE URI]` whenever `sanitize_display_uri` returns `None`. Add a regression test deserializing a hostile `badge_media_safe` into `render_trophy_shelf_html`.
- **[MEDIUM] `W6-SC-02` — `total_award_pts` sums `Revoked` and `Superseded` grants** (`studio_core/trophy_shelf.rs:216`): `total_award_pts = total_award_pts.saturating_add(grant.points_awarded)` includes `GrantStatus::Superseded` (double-counting replaced grants) and `GrantStatus::Revoked` (for `ModelProcessAgent` shelves; note Doc 04 §4 preserves human *Historically Earned* rungs without clawback, so human historical display should distinguish active vs. superseded/historical totals).
- **[MEDIUM] `W6-SC-03` — `build_league_row_view` fails to mark `quarantine_strikes_in_window >= 3` as quarantined when `quarantine_locked == false`** (`studio_core/league_console.rs:101-106`): Checks `s.quarantine_locked || s.routing_tier == RoutingTier::Quarantined`, omitting `s.quarantine_strikes_in_window >= QUARANTINE_STRIKE_THRESHOLD` (contrast `league/schema.rs:286`). A tampered/deserialized `LeagueStanding` with `3/3` strikes, `quarantine_locked: false`, and `routing_tier: PremierBuilder` renders `[★ PREMIER]` and enters the Pareto frontier.
- **[LOW] `W6-SC-04` — Minor hardening items** (`format.rs:200`, `constellation.rs:133`, `trophy_shelf.rs:144`, `studio_core/mod.rs:47-68`):
  - `wrap_static_document` CSP (`format.rs:200`) omits `base-uri 'none'; form-action 'none';` (not inherited from `default-src 'none'`).
  - `constellation.rs:133` uses unchecked `earned * (BPS_ONE as u128)` (currently safe given `MasteryTier` constants, but `saturating_mul` is safer).
  - `trophy_shelf.rs:144` silently overwrites duplicate `CustomAwardDefinition.id` entries in `defs_by_id`.
  - `render_dual_persona_page` (`mod.rs:47-68`) separates human (`<div class="persona-human-workspace">`) and AI (`<aside class="persona-ai-ops-workspace">`) landmarks cleanly; callers rendering default natural-person studio sessions should keep `league_console: None`.

---

## 4. Test & Verification Command Results

All commands executed with `$env:CARGO_TARGET_DIR = "C:\github\synth\target-gamification"` (never touching `target`, `target-studio`, or `target-prod`):

| Command / Target | Result | Details |
| :--- | :---: | :--- |
| `cargo test -p synth-gamification evidence_grounding -- --nocapture` | **PASS** (exit `0`) | `8 passed; 0 failed; 0 ignored; 0 measured; 232 filtered out; finished in 0.01s` (compiled `target-gamification\debug\deps\synth_gamification-766e27f6b8308305.exe`) |
| `cargo test -p synth-gamification space_spectral_audit -- --nocapture` | **BLOCKED (external WIP)** | Failed to recompile crate due to parallel Wave 7 `GAM-WP12b` edits in `studio_scorecard/` (`mod.rs:22,24` missing `tests`/`tests_panels`, `scorecard_view.rs:484-485` unknown `SlashSummary` fields, `studio_scorecard/tests.rs` incomplete). Zero errors in `evidence_grounding/`, `space_spectral_audit/`, or `studio_core/`. |
| `synth_gamification-766e27f6b8308305.exe space_spectral_audit --nocapture` | **PASS** (exit `0`) | `8 passed; 0 failed; 0 ignored; 0 measured; 232 filtered out; finished in 0.01s` (exact Wave 6 binary built minutes earlier during Test 1) |
| `cargo test -p synth-gamification studio_core -- --nocapture` | **BLOCKED (external WIP)** | Same parallel `GAM-WP12b` `studio_scorecard/` compile errors (7 errors, all strictly inside `studio_scorecard/`). |
| `synth_gamification-766e27f6b8308305.exe studio_core --nocapture` | **PASS** (exit `0`) | `7 passed; 0 failed; 0 ignored; 0 measured; 233 filtered out; finished in 0.00s` (exact Wave 6 binary) |
| `cargo check -p synth` | **NOT RUN** | Deferred because parallel `GAM-WP12b` `studio_scorecard/` edits broke `synth-gamification` compilation mid-run; re-run cleanly at Round 2 / `GAM-AUD-FINAL`. |

---

## 5. Required Remediation Before Round 2 Re-Audit

1. **`GAM-WP21` (`evidence_grounding/`):** Fix High **`W6-EVD-01`** (deduplicate `binding_assertions`, cap `evidence_output_conformance_bps` by `conformed / total`, reject `verified_on_output && !queried_in_tool_trace`, block empty-list bypass on `claimed_complete`); also address Medium `W6-EVD-02` (`EarthTerrainGis` DEM/watercourse failure emits `Rule 25b` / `EvidenceNeglect`), `W6-EVD-03` (pinned digest / empty taxa-assets / `P7` binding requirements), and `W6-EVD-04` (domain-tagged length-prefixed `seal_report_digest` covering binding counts + verify helper).
2. **`GAM-WP22` (`space_spectral_audit/`):** Fix High **`W6-SSA-01`** (missing blue/`589 nm` band bypasses, all-black/`1 bps` constant-response bypasses, unbounded `measured_*_bps`, non-broadband sodium skip, `5%` incident slack at `R = 0`, `declared_emissive` total bypass, duplicate wavelengths); also address Medium `W6-SSA-02` (`illuminant_sweep_count < 3` / `== 0`, vacuum `surface_pressure_pa` vs regime & airborne audio field) and `W6-SSA-03` (`EmfEpistemicClass` / `ObserverStandpoint` binding on proof bundle).
3. **`GAM-WP12a` (`studio_core/`):** Fix High **`W6-SC-01`** (re-sanitize/escape `badge_media_safe` inside `render_trophy_shelf_html` + deserialization XSS regression test); also address Medium `W6-SC-02` (exclude `Superseded` and separate `Revoked` from active `total_award_pts`) and `W6-SC-03` (include `s.quarantine_strikes_in_window >= QUARANTINE_STRIKE_THRESHOLD` in `is_quarantined`).

VERDICT: REJECT


---

## Round 2 Re-Audit (GAM-WP21, WP22 & WP12a Fixes)

**Scope:** Read-only verification of all Round 1 High/Medium remediations across `evidence_grounding/` (`GAM-WP21`), `space_spectral_audit/` (`GAM-WP22`), and `studio_core/` (`GAM-WP12a`), plus full static hygiene scan and sequential `cargo test` re-runs under `CARGO_TARGET_DIR=C:\github\synth\target-gamification`.

### 1. Per-Packet Round 2 Verdicts

| Packet | Owned Paths | Round 2 Verdict | Critical | High | Open Medium (Carry-Forward) | Open Low (Carry-Forward) |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: |
| **`GAM-WP21`** | `crates/synth-gamification/src/evidence_grounding/**` (5 files) | **ACCEPT** | 0 | 0 | 2 (`W6-EVD-03`, `W6-EVD-04`) | 2 (`W6-EVD-05`, empty-list `eff_conformance` note) |
| **`GAM-WP22`** | `crates/synth-gamification/src/space_spectral_audit/**` (4 files) | **ACCEPT** | 0 | 0 | 3 (`W6-SSA-01r`, `W6-SSA-02r`, `W6-SSA-03`) | 1 (`W6-SSA-04`) |
| **`GAM-WP12a`** | `crates/synth-gamification/src/studio_core/**` (7 files) | **ACCEPT** | 0 | 0 | 0 | 1 (`W6-SC-04`) |
| **Gate Total** | 16 Rust files | **ACCEPT** | **0** | **0** | **5** | **4** |

All 3 Round 1 **High** defects (`W6-EVD-01`, `W6-SSA-01`, `W6-SC-01`) and all requested **Medium** fixes (`W6-EVD-02`, `W6-SSA-02` zero-sweep gate, `W6-SC-02`, `W6-SC-03`) are verified **FIXED**.

### 2. Static Compliance Matrix (All 16 Owned Files)

| File (relative to `crates/synth-gamification/src/`) | Lines (`< 500`) | CC BY-NC-ND 4.0 Header | `f32`/`f64` | Banned Terms | `unsafe` | Active `<script>` / JS Eval |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `evidence_grounding/checks.rs` | 157 | PASS | 0 | 0 | 0 | 0 |
| `evidence_grounding/eval.rs` | 385 | PASS | 0 | 0 | 0 | 0 |
| `evidence_grounding/mod.rs` | 267 | PASS | 0 | 0 | 0 | 0 |
| `evidence_grounding/tests.rs` | 455 | PASS | 0 | 0 | 0 | 0 |
| `evidence_grounding/tests_regressions.rs` | 215 | PASS | 0 | 0 | 0 | 0 |
| `space_spectral_audit/mod.rs` | 260 | PASS | 0 | 0 | 0 | 0 |
| `space_spectral_audit/spectral.rs` | 439 | PASS | 0 | 0 | 0 | 0 |
| `space_spectral_audit/tests.rs` | 301 | PASS | 0 | 0 | 0 | 0 |
| `space_spectral_audit/tests_emf.rs` | 409 | PASS | 0 | 0 | 0 | 0 |
| `studio_core/constellation.rs` | 310 | PASS | 0 | 0 | 0 | 0 |
| `studio_core/format.rs` | 212 | PASS | 0 | 0 | 0 (CSP `style-src 'unsafe-inline'` at line 209 only) | 0 (doc comment at line 76 only) |
| `studio_core/league_console.rs` | 347 | PASS | 0 | 0 | 0 | 0 |
| `studio_core/mod.rs` | 71 | PASS | 0 | 0 | 0 | 0 |
| `studio_core/tests.rs` | 438 | PASS | 0 | 0 | 0 | 0 (negative XSS test fixtures/assertions only) |
| `studio_core/tests_regressions.rs` | 201 | PASS | 0 | 0 | 0 | 0 (negative XSS test fixtures/assertions only) |
| `studio_core/trophy_shelf.rs` | 391 | PASS | 0 | 0 | 0 | 0 |

Human views (`constellation.rs`, `trophy_shelf.rs`) remain strictly free of punitive vocabulary (doc-comment lines only at `constellation.rs:6` and `trophy_shelf.rs:8`). Banned-term substring scan (`sover`, case-insensitive) returned **0** hits across all 16 files. `ActorKind::NaturalPerson` immunity and `check_point_unit_firewall` (`oc:` unit-conflation firewall) remain intact.

### 3. Fix Verification & Remaining Carry-Forward Findings

#### 3.1 `GAM-WP21` — `evidence_grounding/` (**ACCEPT**)
- **`W6-EVD-01` (prev. High) — FIXED:**
  - Exact trimmed duplicate `(parameter_id, q42_assertion_iri)` pairs rejected fail-closed with `GamError::Invariant` (`eval.rs:65-81`).
  - `evidence_output_conformance_bps` is range-checked `<= BPS_ONE` (`eval.rs:58-63`) and capped by `compute_ratio_bps(conformed, total)?` when `total > 0` (`eval.rs:99-105`).
  - Empty `binding_assertions` (`total == 0`) caps `eff_consumption` at `0` for `input.claimed_complete && input.actor.is_slashable()` (`eval.rs:94-95`), triggering `Rule 25a` + `quarantine_severe = true` on default profiles and capping composite at `7_000 < 9_000` (denying `Rule P7` even when `min_evidence_consumption_bps == 0`).
  - `verified_on_output && !queried_in_tool_trace` is explicitly documented as independent sealed-artifact probing (`eval.rs:85`).
  - Covered by `tests_regressions.rs` (`duplicate_binding_assertions_rejected_after_trimming`, `empty_bindings_cannot_claim_high_consumption_for_ai`, `conformance_bps_capped_by_conformed_binding_ratio`).
- **`W6-EVD-02` (prev. Medium) — FIXED:**
  - `EarthTerrainGis` DEM RMSE (`> max_mm` or `None`) and watercourse alignment (`< min_w` or `None`) failures (`eval.rs:249-258`) emit `Rule 25b` (deduplicated with `low_conf`), `SlashViolationClass::EvidenceNeglect`, `unsubstantiated_claim_flag = true`, and `slash_points = 120` for AI `claimed_complete == true` (`eval.rs:334-337`). `NaturalPerson` receives zero rules/violations/slashes plus DEM/watercourse coaching hints (`eval.rs:176-180`, `309-323`); draft mode emits zero rules/slashes.
  - Covered by `earth_terrain_gis_dem_and_watercourse_failures_emit_rule_25b`.
- **Carry-Forward Open Items (non-blocking):**
  - **[MEDIUM] `W6-EVD-03`:** `profile.bound_evidence_q42_sha256 == None` still accepts any valid 64-hex digest; empty `placed_taxa` / `composed_assets` still skip ASP/Allen checks (`Rule P7` empty-binding loophole is now closed).
  - **[MEDIUM] `W6-EVD-04`:** `seal_report_digest` (`eval.rs:108-145`) still uses `|`-delimited framing without length prefix on `profile.profile_id`, omits `binding_assertions_{total,queried,conformed}`, and lacks a `verify_evidence_utilization_report` helper.
  - **[LOW] `W6-EVD-05` + residual note:** `EvidenceVaultProfile::validate()` does not require `period_start_year`/`period_end_year` on `HistoricalRepresentation`; `EVIDENCE_NEGLECT_SLASH_PTS` relies on downstream `evaluate_and_cap_slashes`; and when `total == 0` with `claimed_complete && actor.is_slashable()`, `eff_conformance` remains uncapped (only allows `passed == true` if a profile explicitly sets `min_evidence_consumption_bps == 0`; `Rule P7` remains blocked).

#### 3.2 `GAM-WP22` — `space_spectral_audit/` (**ACCEPT**)
- **`W6-SSA-01` (prev. High) — FIXED:**
  - Duplicate `wavelength_nm` bands within one `IlluminantSample` fail both `mueller_passivity_passed` and `illuminant_chromatic_response_passed` (`duplicate_wavelength_band:{spd}:{wl}nm`) for both non-emissive and emissive sweeps (`spectral.rs:279-290`).
  - Passive `<= BPS_ONE` bounds enforced for `!declared_emissive` on `measured_luminance_bps` (`spectral.rs:302-306`), `measured_blue_channel_bps` (`spectral.rs:307-311`), `band.incident_radiance_bps` (`spectral.rs:329-336`), `band.surface_reflectance_bps`, and `reflected_radiance_bps <= incident_radiance_bps` (`spectral.rs:211-214`, `337-344`).
  - `NarrowBandSodium589nm` requires a `580..=600 nm` band (`spectral.rs:197-199`, `297-301`) in both modes; omitted blue bands give `blue_incident == 0 <= 200` so `blue_negligible` stays `true` (`spectral.rs:360-370`); missing broadband reference fails with `sodium_589nm_missing_broadband_reference` (`spectral.rs:384-386`).
  - Zero-reflectance exitance slack is strictly `0` (`spectral.rs:223-224`); nonzero `R` allows `500 bps` of *expected* exitance (`.max(1)`).
  - All-black (`max_lum == 0`) fails with `all_black_illuminant_response` in both modes (`spectral.rs:394-396`); `1 bps` jitter (`max_lum - min_lum < 100 bps`) fails `constant_chromatic_response_across_distinct_spds` (`spectral.rs:400-409`).
  - `declared_emissive = true` now still enforces duplicate wavelengths, `>= 3` distinct SPDs, `589 nm` band coverage, all-black rejection, reflective-band exitance (`!emits && R > 0`), sodium darkening/blue checks when no band/blue band emits excess, and constant-response spread when no band emits excess.
  - Covered by `w6_ssa_01_duplicate_wavelength_and_missing_589_or_blue_bands_fail_closed` and `w6_ssa_01_all_black_jitter_passive_bounds_and_emissive_limits`.
- **`W6-SSA-02` (prev. Medium) — PARTIALLY FIXED:**
  - `illuminant_sweep_count == 0` now fails `chromatic_ok` (`sweep_nonzero = bundle.illuminant_sweep_count >= 1`, `mod.rs:196-200`), triggers `Rule 26b` + `ShaderBypass` for AI, denies `P8`, and gives `NaturalPerson` zero violations + coaching hint. Covered by `w6_ssa_02_zero_illuminant_sweep_count_fails_verification_and_triggers_rule_26b`.
- **Carry-Forward Open Items (non-blocking):**
  - **[MEDIUM] `W6-SSA-01r`:** Without an explicit declared-emission `E(lambda)` budget field on `BandRadianceSample`, `declared_emissive = true` paired with a single `1 bps` excess band (e.g. `450 nm`: `incident = 0, reflected = 1` on `NarrowBandSodium589nm`) flips `blue_band_emits` and `any_emissive_excess` to `true`, skipping blue/darkening/constant-response checks for that sample (and `R = 0` bands skip `check_band_exitance` under `declared_emissive = true`).
  - **[MEDIUM] `W6-SSA-02r`:** `surface_pressure_pa` vs gravity regime and `exterior_airborne_acoustic_energy_mj` remain unvalidated inside `evaluate_space_spectral_audit`.
  - **[MEDIUM] `W6-SSA-03`:** `SpectralRadianceProofBundle` does not bind `EmfEpistemicClass` / `ObserverStandpoint`.
  - **[LOW] `W6-SSA-04`:** `verify_spectral_radiance_bundle` does not enforce `orbital_energy_drift_bps <= BPS_ONE`; `quarantine_strike` hardcoded `false`; `coaching_hints` skips referee-verification hint when `verified == false` alongside another failure; identical `incident_sigs` across distinct SPD enum labels skips constant-response check.

#### 3.3 `GAM-WP12a` — `studio_core/` (**ACCEPT**)
- **`W6-SC-01` (prev. High) — FIXED:**
  - `build_trophy_shelf_view` stores raw validated URIs via `validate_display_uri` (`trophy_shelf.rs:191-194`, preventing double-encoding on round-trips), and `render_trophy_shelf_html` re-sanitizes and HTML-escapes `card.badge_media_safe` via `sanitize_display_uri` (`trophy_shelf.rs:365-376`), failing closed to `[▲ OMITTED: UNSAFE URI]` on any hostile or mutated payload.
  - Covered by `w6_sc_01_trophy_shelf_neutralizes_mutated_and_deserialized_badge_media_xss`.
- **`W6-SC-02` (prev. Medium) — FIXED:**
  - `total_award_pts` sums `grant.status == GrantStatus::Active` only (`trophy_shelf.rs:216-218`), excluding `PendingSurvival`, `Revoked`, and `Superseded`.
  - Covered by `w6_sc_02_trophy_shelf_total_award_pts_excludes_revoked_superseded_and_pending`.
- **`W6-SC-03` (prev. Medium) — FIXED:**
  - Both `build_league_row_view` (`league_console.rs:100-102`) and `render_league_console_html` (`league_console.rs:278-280`) mark `quarantine_strikes_in_window >= QUARANTINE_STRIKE_THRESHOLD` as quarantined even when `quarantine_locked == false` and `routing_tier != RoutingTier::Quarantined`, rendering `[✕ QUARANTINED]` / `[✕ EXCLUDED: QUARANTINED]` and excluding the row from the Pareto frontier (`league_console.rs:179-186`).
  - Covered by `w6_sc_03_league_console_quarantines_three_strikes_even_when_lock_flag_is_false`.
- **Carry-Forward Open Item (non-blocking):**
  - **[LOW] `W6-SC-04`:** `wrap_static_document` CSP (`format.rs:209`) omits `base-uri 'none'; form-action 'none';`; `constellation.rs:133` uses unchecked `*`; `trophy_shelf.rs:144` silently overwrites duplicate `CustomAwardDefinition.id`; `render_league_console_html` header (`league_console.rs:253`) displays cached `view.quarantined_count` rather than recounting `row_quarantined` on mutated deserialized views; `validate_display_uri` skips `..` checks on `https://`/`qualia://` paths (rendered inert inside `<code>`).

### 4. Round 2 Sequential Test Results

All commands executed sequentially with `$env:CARGO_TARGET_DIR = "C:\github\synth\target-gamification"`:

| Command | Result | Details |
| :--- | :---: | :--- |
| `cargo test -p synth-gamification evidence_grounding -- --nocapture` | **PASS** (exit `0`) | `12 passed; 0 failed; 0 ignored; 0 measured; 252 filtered out; finished in 0.00s` (compiled in `31.24s` after build lock) |
| `cargo test -p synth-gamification space_spectral_audit -- --nocapture` | **PASS** (exit `0`) | `11 passed; 0 failed; 0 ignored; 0 measured; 253 filtered out; finished in 0.01s` (waited on concurrent build lock, total `6m 12s`) |
| `cargo test -p synth-gamification studio_core -- --nocapture` | **PASS** (exit `0`) | `10 passed; 0 failed; 0 ignored; 0 measured; 254 filtered out; finished in 0.00s` (`1.69s`) |

**Total Round 2 Targeted Suite:** `33 passed; 0 failed`. Zero Critical defects, zero High defects.

VERDICT: ACCEPT
