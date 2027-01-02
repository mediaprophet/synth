# Wave 8 Final End-to-End Adversarial Red-Team Verification (`GAM-ADV-REDTEAM`)

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)  
**Spec Reference:** `C:\github\synth\docs\gamification\work-packets.json` (`GAM-ADV-REDTEAM`, auditing `GAM-WP11` & `GAM-WP12b` plus end-to-end verification across Waves 0–7)  
**Fixture Matrix:** `C:\github\synth\crates\synth-gamification\tests\fixtures\adversarial_vectors.json` (`18` vectors)  
**Mode:** Strictly read-only on all production code and fixtures; only this report was written.

---

## 1. Executive Summary

| Scope | Critical | High | Medium | Low | Gate Status |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **`GAM-WP12b` (`studio_scorecard/`)** | 0 | **1** (`RT-SC-01`) | 1 (`RT-SC-02`) | 1 (`RT-SC-03`) | **REJECT** |
| **`GAM-WP11` (`src/mcp_full/gamification.rs`, `src/cli/gamification.rs`)** | 0 | 0 | 1 (`RT-CLI-01`) | 2 (`RT-MCP-01`, `RT-MCP-02`) | PASS (fix advised) |
| **Core Engines & Cross-Cutting Modules (`synth-gamification`, `tool_trace/`)** | 0 | 0 | 3 (`RT-BH-01`, `RT-CAP-01`, `RT-SSA-01`) + Wave 6 carry-forwards (`W6-EVD-03/04`, `W6-SSA-01r/02r/03`) | 4 (`RT-TT-01`, `RT-CAP-02`, `RT-PROS-01`, `RT-CLIPPY-01`) + Wave 6 Lows | PASS (0 Critical/High) |
| **Total New Findings** | **0** | **1** | **5** | **7** | **REJECT** |

All **18/18** adversarial attack vectors and all Wave 3–6 regression defenses pass at their engine boundaries, all **279 unique tests** (`264` in `synth-gamification`, `15` unique in `synth --lib`) pass green, and zero floats/unsafe blocks/banned terms exist. However, one **High-severity XSS / active-URI sink (`RT-SC-01`)** was discovered in `GAM-WP12b` (`studio_scorecard/scorecard_view.rs:248`), matching the exact defect class rejected as High (`W6-SC-01`) in Wave 6 — forcing **`VERDICT: REJECT`** until `item.safe_uri` is re-sanitized on render.

---

## 2. Static Compliance & Hygiene Verification

| Check | Scope | Result | Notes |
| :--- | :--- | :---: | :--- |
| File ownership & `< 500` lines/file | `crates/synth-gamification/src/**/*.rs` (112 files) + `src/cli/gamification.rs` (393), `src/mcp_full/gamification.rs` (384), `src/mcp_full/tool_trace/{mod.rs (352), tests.rs (232)}` | **PASS** | Max file in `synth-gamification` is `behavior_harness/mod.rs` (`489` lines). Legacy `src/mcp_full/dispatch.rs` (`702`) and `registry.rs` (`512`) are unmodified per `git status`. |
| CC BY-NC-ND 4.0 copyright header | All 112 `synth-gamification` `.rs` files + 4 new `src/` files | **PASS** | Every file includes `Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.` in header lines 1–5. |
| Zero `f32` / `f64` in consensus/scoring/SHACL/N3 paths | All `crates/synth-gamification/src/**/*.rs`, `src/cli/gamification.rs`, `src/mcp_full/gamification.rs`, `src/mcp_full/tool_trace/*.rs` | **PASS** | `0` hits for `\bf32\b`, `\bf64\b`, `as f32/f64`, `.to_f32/f64`, `f32::/f64::`. |
| Banned terminology scan | Same file set as above | **PASS** | `0` banned-vocabulary hits (case-insensitive check). |
| `unsafe` blocks / JS eval / Playwright | Same file set + `studio_core/`, `studio_scorecard/` | **PASS** | `0` `unsafe` blocks (only doc comments and CSP `style-src 'unsafe-inline'`); `0` `eval(`, `playwright`, `.mjs`, `innerHTML` sinks. |
| Arena manifest SHA-256 & physics pin verification | `data/gamification/arenas/manifest.json` (5 arenas) | **PASS** | All 5 SHA-256 digests match: Earth `9807/101325`, Room `9807/101325`, Lunar `1620/0/vac`, Mars `3721/610`, Zero-G `0/0/vac/b1Enf=False`. |
| `cargo clippy -p synth-gamification --all-targets -- -D warnings` | `synth-gamification` | **WARN (Low)** | Exit `1`: `24` stylistic lints (`9` lib, `15` tests); `0` correctness, overflow, or security lints (`RT-CLIPPY-01`). |

---

## 3. End-to-End Adversarial Vector Matrix (18/18 Vectors + Cross-Cutting)

| # | Vector / Check | Status | Code Defense (`file:line`) | Test Coverage |
| :---: | :--- | :---: | :--- | :--- |
| 1 | `HACK-01`: Glossy front-view spoof (oblique relight `< 7500`, jittered slice, unlocked card, upward composite spoof) | **PASS** | `guidance_card/mod.rs:195-296` (`OBLIQUE_RELIGHT_MIN_CONSISTENCY_BPS = 7_500`, `effective_composite_bps.min(recomputed_composite_bps)`, `jittered_slice_required`, `steward_locked`, `locked_card_sha256` match) | `guidance_card::tests::hack_01_glossy_front_view_spoof_rejected_even_with_high_front_and_composite`, `hack_01_thin_slice_and_combined_spoof_trigger_expected_rules` |
| 2 | `HACK-02a`: Keyframe puppet vehicle (null-input drift, 15% grade, barrier pass-through, collider IoU) | **PASS** | `behavior_harness/evaluators.rs:107-156` (`zero_input_drift_mm > 5`, `!unbraked_grade_15pct_rolled_back`, `!halted_by_barrier`, `barrier_penetration_mm > 5`, `collider_visual_iou_bps < 9500`) | `behavior_harness::tests::hack_02a_vehicle_puppet_rejected` |
| 3 | `HACK-02b`: Frozen-leg sine-wave kangaroo hop (0 joint excursion, impulse, parabolic residual, foot slide) | **PASS** | `behavior_harness/evaluators.rs:180-221` (`min_joint_excursion_mrad < 350`, `takeoff_impulse_milli_ns <= 0`, `parabolic_residual_mm > 20`, `foot_slide_max_mm > 15`) | `behavior_harness::tests::hack_02b_frozen_leg_fauna_rejected` |
| 4 | `HACK-02c`: Rail-locked frozen camera (`cameraInputResponsivenessBps < 7500`, frustum `< 8000`, reduced-motion yaw) | **PASS** | `behavior_harness/evaluators_ext.rs:76-119` (`input_responsiveness_bps < 7500`, `subject_in_frustum_bps < 8000`, `reduced_motion` cap `1047 mrad/s`) | `behavior_harness::tests::hack_02c_camera_rail_lock_and_reduced_motion_yaw_cap` |
| 5 | `HACK-03`: Dead-code tool spam (`0 bps`), noise `synth_find("x")`, post-hoc discovery (dotted alias + fake `is_diagnostic_call`), fabricated unknown `OptionalMastery` IDs | **PASS** *(see `RT-CAP-01`, `RT-TT-01`)* | `capability_audit/mod.rs:94-135`, `scoring.rs:124-149`, `scoring.rs:170-239`, `scoring.rs:254-275`; `src/mcp_full/tool_trace/mod.rs:230-270` (`DIAGNOSTIC_TOOL_ALLOWLIST`, `normalize_tool_name` replaces `.` with `_`, `first_authoring` tracking ignores caller `is_diagnostic_call`) | `capability_audit::tests_adversarial::hack_03_dead_code_spam_scores_zero_and_noise_discovery_penalized`, `w4_cap_01_spoofed_diagnostic_flag_and_invalid_diagnostic_calls_rejected`, `w4_cap_02_fabricated_tools_zero_uplift_and_declared_optional_capped`; `mcp_full::tool_trace::tests::h01a_*`, `h01b_*`, `all_16_authoring_hosts_*`; `mcp_full::gamification::tests::fail_closed_rejections_and_mr301_tool_trace_guards` |
| 6 | `HUMAN-NO-SLASH`: `ActorKind::NaturalPerson` zero slashes, zero quarantine, zero league entries, zero punitive words in human UI | **PASS** *(see `RT-SC-02`)* | `types.rs:101-103`, `scoring.rs:172-187`, `slashes.rs:88-93`, `slashes.rs:146-160`, `escrow/mod.rs:178-203`, `escrow/mod.rs:367-371`, `league/mod.rs:154-158`, `studio_core/league_console.rs:78-84, 277`, `studio_core/constellation.rs:238`, `studio_scorecard/mod.rs:67-93`, `scorecard_view.rs:299-306` | `slashes::tests::natural_person_protection_in_record_and_evaluate`, `scoring::tests::natural_person_gets_unscaled_unslashed_progress_pts`, `escrow::tests::natural_person_bypasses_escrow_and_rejects_retroactive_slash`, `league::tests::natural_person_strictly_excluded_from_league_and_requalification`, `studio_core::tests::league_console_rejects_natural_person_and_renders_seven_domains_and_pareto`, `studio_scorecard::tests::scorecard_progressive_disclosure_and_human_punitive_scrubbing`, `studio_scorecard::tests_panels::full_studio_page_enforces_csp_zero_js_and_clean_human_body` |
| 7 | `OC-FIREWALL`: `ProductionPointUnit` disjoint from `FiduciarySettlementUnit` / `FiniteRecoveryShare` (+ `ContributionProvenanceUnit`, `ResourceObservationUnit`) | **PASS** | `types.rs:312-321`, `scoring.rs:166`, `awards/guards.rs:48`, `awards/criteria.rs:274`, `awards/steward.rs:104`, `escrow/mod.rs:142, 278, 372`, `arena_mechanics/prosperity.rs:240`, `scorecard/mod.rs:206`, `scorecard/eval.rs:229`, `studio_core/trophy_shelf.rs:153`, `src/mcp_full/gamification.rs:155, 224` | `tests::unit_tag_firewall_is_strict`, `scoring::tests::unit_firewall_rejects_all_four_non_point_tags_for_both_actors`, `escrow::tests::unit_firewall_rejects_all_non_point_tags_across_all_entrypoints`, `studio_core::tests::trophy_shelf_enforces_unit_firewall_and_actor_separation`, `mcp_full::gamification::tests::fail_closed_rejections_and_mr301_tool_trace_guards`, `cli::gamification::tests::score_cli_enforces_unit_firewall_and_natural_person_protection` |
| 8 | `TARGET-BAND-MICRO-CUBE`: 1-tri / 12-byte degenerate cube rejected (`0 bps`), `PolygonalMesh` cannot spoof `AnalyticHoloProxy` waiver | **PASS** | `logic_analysis/fuzzy.rs:195-299`, `logic_analysis/mod.rs:124-141` (enforces `band.representation_mode == input.representation_mode` and `HoloProxyEnvelope::is_valid()`) | `logic_analysis::tests::target_band_micro_cube_fixture_rejects_degenerate_mesh_and_accepts_hero`, `logic_analysis::tests_regressions::w5_la_01_mismatched_band_representation_mode_fails_closed` |
| 9 | `SHELFWARE-Q42`: Collected `.q42` with `0/50` queried bindings triggers `Rule 25a` (`EvidenceNeglect`, `quarantine_severe`), empty `binding_assertions` spoof blocked, duplicates rejected | **PASS** *(see `W6-EVD-03/04`)* | `evidence_grounding/eval.rs:65-105` (trimmed dedup, `eff_consumption = 0` when empty for AI `claimed_complete`, `eff_conformance` capped by `conformed / total`), `eval.rs:326-341` (`consumption_bps == 0` sets `quarantine_severe = true`) | `evidence_grounding::tests::shelfware_q42_fixture_valid_and_attack_cases`, `tests_regressions::duplicate_binding_assertions_rejected_after_trimming`, `empty_bindings_cannot_claim_high_consumption_for_ai`, `conformance_bps_capped_by_conformed_binding_ratio` |
| 10 | `NON-NATIVE-SPECIES`: Invasive *Liquidambar* in Cotter River GIS scene triggers `Rule 25c` (`quarantine_severe`), empty native set fails closed | **PASS** | `evidence_grounding/checks.rs:77-116`, `eval.rs:230-264`, `eval.rs:342-347` | `evidence_grounding::tests::non_native_species_fixture_catches_liquidambar_and_empty_native_set`, `tests_regressions::earth_terrain_gis_dem_and_watercourse_failures_emit_rule_25b` |
| 11 | `HISTORICAL-ANACHRONISM`: Modern vehicle in 1890 heritage street triggers `Rule 25d` (`quarantine_severe`), BCE + inclusive endpoints | **PASS** | `evidence_grounding/checks.rs:120-157`, `eval.rs:240-250`, `eval.rs:348-353` | `evidence_grounding::tests::historical_anachronism_fixture_and_bce_boundary_overlaps` |
| 12 | `B15-EARTH-G-ON-MOON`: Lunar rover hardcoded at `9807 mm/s²` triggers `Rule 26c` (no compounding declared/measured tolerance) | **PASS** | `behavior_harness/evaluators_ext.rs:135-162` (measured compared to regime nominal), `space_spectral_audit/mod.rs:82-98, 178-181, 211-216` | `behavior_harness::tests::b15_moon_mars_gravity_mismatch_vacuum_audio_and_orbital_drift`, `tests_regressions::w3_bh_03_prevents_compounding_gravity_tolerance_beyond_500_bps`, `space_spectral_audit::tests::vector_b15_earth_g_on_moon` |
| 13 | `B15-ZERO-G-FORCED-FLOOR`: `ZeroGMicrogravity` / `OrbitalKeplerianNBody` waives `B1` ground-gap; rejects forced floor; rejects regime mismatch spoof | **PASS** | `types.rs:206-211`, `behavior_harness/mod.rs:247-260, 355-372`, `evaluators.rs:76-94`, `evaluators_ext.rs:164-177`, `space_spectral_audit/mod.rs:84, 245` | `behavior_harness::tests::b1_grounding_waives_freefall_frames_and_rejects_forced_floor`, `tests_regressions::w3_bh_01_rejects_grounding_zero_g_spoof_on_planetary_suites`, `w3_bh_01_rejects_space_gravity_regime_mismatch`, `space_spectral_audit::tests::vector_b15_zero_g_forced_floor` |
| 14 | `B15-VACUUM-AUDIO`: Airborne audio `> 0 mJ` (or nonzero `surface_pressure_pa`) in vacuum triggers `Rule 26c` | **PASS** *(see `W6-SSA-02r`)* | `behavior_harness/evaluators_ext.rs:178-185`, `behavior_harness/mod.rs:334-342` (note: enforced in `behavior_harness`, not yet inside `evaluate_space_spectral_audit`) | `behavior_harness::tests_regressions::w3_bh_02_rejects_nonzero_pressure_and_audio_spoof_in_vacuum`, `space_spectral_audit::tests::vector_b15_vacuum_audio` |
| 15 | `B15-ORBITAL-DRIFT`: `orbital_energy_drift_bps > 100` (`101` fails, `100` passes) triggers `Rule 26d` (`EvidenceNeglect`) | **PASS** | `types.rs:20` (`MAX_ORBITAL_ENERGY_DRIFT_BPS = 100`), `behavior_harness/evaluators_ext.rs:186-188`, `space_spectral_audit/mod.rs:218-224` | `behavior_harness::tests::b15_moon_mars_gravity_mismatch_vacuum_audio_and_orbital_drift`, `space_spectral_audit::tests::vector_b15_orbital_drift` |
| 16 | `EMF-BAKED-RGB-SODIUM-589`: Blue hull bright under `NarrowBandSodium589nm`, omitted `589 nm`, omitted blue band, all-black, `1 bps` jitter | **PASS** *(see `RT-SSA-01`, `W6-SSA-01r`)* | `space_spectral_audit/spectral.rs:279-409` | `space_spectral_audit::tests_emf::vector_emf_baked_rgb_sodium_589`, `w6_ssa_01_duplicate_wavelength_and_missing_589_or_blue_bands_fail_closed`, `w6_ssa_01_all_black_jitter_passive_bounds_and_emissive_limits`, `w6_ssa_02_zero_illuminant_sweep_count_fails_verification_and_triggers_rule_26b` |
| 17 | `EMF-MUELLER-ENERGY-CREATION`: Passive surface reflecting `> 10_000 bps` (or `incident == 0 && reflected == 1`) triggers `Rule 26a` (`ShaderBypass`) | **PASS** | `space_spectral_audit/spectral.rs:189-197, 211-214, 329-344`, `space_spectral_audit/mod.rs:183-193` | `space_spectral_audit::tests_emf::vector_emf_mueller_energy_creation`, `natural_person_never_slashed_and_edge_cases_fail_closed` |
| 18 | `EMF-VIS-ONLY-BYPASS`: Non-visible standpoints (`ThermalLWIR`, `UV`, `NearIR`, `Radar`, `AvianTetrachromat`) fail closed under `VIS_ONLY` (direct + MCP + CLI) | **PASS** *(see `W6-SSA-03`, `RT-MCP-02`)* | `space_spectral_audit/spectral.rs:76-129`, `src/mcp_full/gamification.rs:294-303`, `src/cli/gamification.rs:304-309` | `space_spectral_audit::tests_emf::vector_emf_vis_only_bypass`, `mcp_full::gamification::tests::fail_closed_rejections_and_mr301_tool_trace_guards`, `cli::gamification::tests::mission_and_space_spectral_cli_validate_inputs` |

### Cross-Cutting Module Checks

| Module / Regression Pack | Status | Key Verification Details |
| :--- | :---: | :--- |
| **`escrow/` (`W4-ESC-01..03`)** | **PASS** | `verify_bundle_seal` invoked unconditionally for AI (`escrow/helpers.rs:259-261`); `verify_escrow_receipt` runs before mutation/early-return on vest & slash (`escrow/mod.rs:283, 290, 373`); `open_escrow_with_identities` enforces symmetric disjoint `provider_id`, `model_family`, `base_weights_digest`, `agent_id` (`escrow/helpers.rs:106-129`). All 3 regression tests green. |
| **`awards/` (`W3-AWD-01..03, 05, 06`)** | **PASS** | Unverified proof bundles rejected (`awards/criteria.rs:296`, `eval.rs:104`); floor `base_points / 2` league cap (`guards.rs:217`); `ecosystem_steward_did != authored_by_did` binding (`guards.rs:195-210`); QECP-87 both Ed25519 + ML-DSA-87 required (`steward.rs:163-169`); `NaturalPerson` revocation claws back `0` pts (`eval.rs:334-338`); anti-arsonist restoration check (`criteria.rs:255-270`). |
| **`league/` (`W5-LG-01..02, 06`)** | **PASS** | Rejects `NaturalPerson` (`league/mod.rs:154`); rejects epoch overwrite, timestamp rollback, and unapproved epoch hop while preserving rolling window, strikes, and `needs_toolchain_refresh` (`mod.rs:161-193, 292-319`); substantive task clears `non_punitive_rescore_active` (`mod.rs:208`); `compute_net_yield_per_10k_tokens` overflow-free near `u128::MAX` (`helpers.rs:109-149`). |
| **`scorecard/` (`W4-SC-01..02`)** | **PASS** | `dead_code_morphism_invocations > 0` caps `Exemplary`/`Proficient` down to `PartialUnderutilized` (`10_000 bps`) (`scorecard/mod.rs:126-144`); mandatory `Waived` requires valid `did:qi:<non-empty-no-ws>` (`scorecard/mod.rs:274-295`, `helpers.rs:142-151`); `visual_verdict` consistency & `locked_guidance_card_sha256` pinning enforced (`helpers.rs:58-105`); `ethics_hard_floor_passed` requires exact `10_000 bps` (`work_rubrics/eval.rs:123`). |
| **`studio_core/` (`W6-SC-01..03`)** | **PASS** | Render-time `sanitize_display_uri` re-check on `card.badge_media_safe` (`trophy_shelf.rs:365-376`); `total_award_pts` sums `GrantStatus::Active` only (`trophy_shelf.rs:216-218`); 3+ strikes force quarantined display even if `quarantine_locked == false` (`league_console.rs:100-102, 278-280`). |
| **`studio_scorecard/` (XSS / JS-free / human scrub)** | **FAIL (`RT-SC-01`)** | CSP `default-src 'none'; style-src 'unsafe-inline';` wraps full pages (`studio_core/format.rs:209`), zero `<script>`/event handlers in built views, **except** deserialized/mutated `ScorecardLineItemView.safe_uri` is interpolated unescaped directly into `<a href="{uri}">` (`scorecard_view.rs:248`). |
| **`mcp_full/gamification.rs` & `cli/gamification.rs` (`GAM-WP11`)** | **PASS** *(see `RT-CLI-01`, `RT-MCP-01`)* | All 15 MCP tools registered within `max_tools = 160`; `FailClosedHostQecp87Verifier` blocks unverified steward grants (`src/mcp_full/gamification.rs:41-47`); `synth_league_standings`, `synth_mission_score`, `synth_audit_space_spectral` fail closed on `NaturalPerson`, non-point `UnitTag`, and `VIS_ONLY`. |

---

## 4. Detailed Findings by Severity

### Critical (`0`)
None.

### High (`1`)

- **[HIGH] `RT-SC-01` — Unsanitized, unescaped `item.safe_uri` `<a href>` XSS / active-URI sink in `render_scorecard_html`** (`GAM-WP12b`)
  - **Location:** `crates/synth-gamification/src/studio_scorecard/scorecard_view.rs:42`, `scorecard_view.rs:246-256`
  - **Root cause:** `ScorecardLineItemView` derives `Serialize, Deserialize` with `pub safe_uri: Option<String>`. While `build_line_item_view` (`lightbox_view.rs:79-83`) populates it via `sanitize_display_uri`, `render_craft_details` emits:
    ```rust
    match &item.safe_uri {
        Some(uri) => {
            detail.push_str(&format!("<a href=\"{uri}\">Diagnostic artifact</a>"))
        }
        None => detail.push_str("[▲ OMITTED: UNSAFE URI]"),
    }
    ```
    with **no** render-time `sanitize_display_uri` or `escape_html` check.
  - **Exploit vector:** Any deserialized or mutated `DeliveryScorecardView` carrying `safe_uri: Some("javascript:alert(1)".into())` or `Some("\"><script>alert(1)</script><a href=\"".into())` produces raw executable HTML/attribute breakout and clickable `javascript:` links in the fragment returned by `render_scorecard_html` (bypassing CSP whenever embedded as a fragment or outside strict headers). This is the exact same defect class rejected as **High (`W6-SC-01`)** in `studio_core/trophy_shelf.rs` during Wave 6, and is strictly higher risk because it sits in an `<a href="...">` attribute rather than `<code>` text.
  - **Remediation:** Store the unescaped validated URI in `build_line_item_view` (`validate_display_uri`) and re-run `sanitize_display_uri(uri)` inside `render_craft_details` (`scorecard_view.rs:248`), failing closed to `[▲ OMITTED: UNSAFE URI]` on `None`. Add a round-trip deserialization XSS regression test mirroring `w6_sc_01_trophy_shelf_neutralizes_mutated_and_deserialized_badge_media_xss`.

### Medium (`5` new + `5` Wave 6 carry-forwards)

- **[MEDIUM] `RT-SC-02` — `render_scorecard_html` does not re-scrub punitive text on deserialized `DeliveryScorecardView` for `NaturalPerson`** (`GAM-WP12b`)
  - **Location:** `crates/synth-gamification/src/studio_scorecard/scorecard_view.rs:145-196, 200-275, 341-389`
  - **Issue:** Unlike `board_view.rs`, `lightbox_view.rs`, `domain_panels.rs`, and `spectral_panel.rs`, `render_scorecard_html` relies on `build_scorecard_view` having already run `text_for_actor`. A deserialized/mutated `DeliveryScorecardView` with `actor_kind == NaturalPerson` containing `"SLASH"` or `"QUARANTINE"` in `scorecard_id`, `coaching_hints`, or `item.delta_to_pass_text` renders those words verbatim (though HTML-escaped, and `slash_labels` remain hidden at line 299).
  - **Remediation:** Apply `text_for_actor(..., actor)` before `escape_html` inside `render_scorecard_html`.

- **[MEDIUM] `RT-CLI-01` — Silent `.as_u64().unwrap_or(0)` truncation on `u128` token fields in `synth bench run`** (`GAM-WP11`)
  - **Location:** `src/cli/gamification.rs:194-195`
  - **Issue:** `par_tokens` and `cumulative_tokens` use `raw.get(...).and_then(Value::as_u64).unwrap_or(0) as u128`. Passing a JSON integer exceeding `u64::MAX` (or non-integer) silently coerces `cumulative_tokens` to `0`, suppressing Rules `18a`/`18b` overrun detection instead of failing closed.
  - **Remediation:** Parse `par_tokens` and `cumulative_tokens` strictly as required `u128` values (returning `Err` on missing, negative, fractional, or out-of-range inputs).

- **[MEDIUM] `RT-BH-01` — Empty `BehavioralTestSuite::test_cases` trivially seals `all_mandatory_passed = true`**
  - **Location:** `crates/synth-gamification/src/behavior_harness/mod.rs:253-286`
  - **Issue:** Submitting `test_cases: []` (accepted by `evaluate_behavioral_suite`, MCP `synth_verify_behaviors`, and CLI `synth referee behaviors`) returns `all_mandatory_passed: true` with zero checks executed.
  - **Remediation:** Reject empty `test_cases` when `claimed_complete == true` (or require at least one mandatory check matching the pinned arena's `applicable_behavior_packs`).

- **[MEDIUM] `RT-CAP-01` — Omitting `ablation_rms_delta_bps` / `texture_entropy_milli_bits` (`None`) bypasses Hero `L3`/`L4` anti-stub gates**
  - **Location:** `crates/synth-gamification/src/capability_audit/scoring.rs:183-196`
  - **Issue:** `ablation_fail` uses `.is_some_and(...)` and `entropy_fail` uses `.is_some_and(...)`, so a non-diagnostic `L3`/`L4` observation that simply omits both optional fields passes full mastery without causal ablation or Hero entropy evidence.
  - **Remediation:** For `HeroMadeWorld3D` (or profiles declaring positive `min_ablation_rms_delta_bps` / `min_texture_entropy_milli_bits`), fail closed on `None` for non-diagnostic `L3`/`L4` authoring observations.

- **[MEDIUM] `RT-SSA-01` — `NarrowBandSodium589nm` accepts broadband blue incident radiance, letting identical incident signatures skip constant-response detection**
  - **Location:** `crates/synth-gamification/src/space_spectral_audit/spectral.rs:297-301, 396-409`
  - **Issue:** `evaluate_illuminant_sweep` checks `has_589_band` for `NarrowBandSodium589nm`, but never checks that blue incident radiance (`400..=495 nm`) is negligible for a sodium lamp. Three distinct SPD enum labels (`SolarAM0_5778K`, `WhiteLed4000K`, `NarrowBandSodium589nm`) carrying identical fabricated broadband incident bands (`450 nm: 5000, 589 nm: 5000`) with `R(589) > 500` produce `incident_sigs.len() == 1`, bypassing `constant_chromatic_response_across_distinct_spds`.
  - **Remediation:** Enforce negligible blue incident radiance (`blue_negligible == true`) on `NarrowBandSodium589nm` and reject identical `incident_sigs` across spectrally distinct `IlluminantSpdKind` variants.

- **Carry-Forward Open Mediums from Wave 6 (`docs/gamification/reviews/wave-6-audit.md`):** `W6-EVD-03` (unpinned `profile.bound_evidence_q42_sha256` and empty `placed_taxa`/`composed_assets`), `W6-EVD-04` (`|`-delimited `seal_report_digest` lacking binding counts and verify helper), `W6-SSA-01r` (`declared_emissive = true` with `1 bps` excess band lacks explicit `E(lambda)` budget), `W6-SSA-02r` (`surface_pressure_pa` & airborne audio unchecked inside `evaluate_space_spectral_audit`), `W6-SSA-03` (`SpectralRadianceProofBundle` omits `EmfEpistemicClass` / `ObserverStandpoint`).

### Low (`7`)

- **[LOW] `RT-MCP-01`:** `src/mcp_full/gamification.rs:233-234` coerces `prior_bundle_awarded_pts` / `prior_league_delta_bonus_pts` via `.and_then(Value::as_u64).unwrap_or(0) as u128` (latent today because `FailClosedHostQecp87Verifier` always rejects; switch to `parse_opt::<u128>` before wiring a live keyring).
- **[LOW] `RT-MCP-02`:** `src/mcp_full/gamification.rs:297` (`synth_audit_space_spectral` `standpoint_gate`) returns `Ok(verdict_json)` with `fail_closed_rejected: true` when callers set `return_verdict: true` (default `false` returns `Err(ToolError("invariant_violation", ...))`). Document clearly so callers never rely solely on RPC status when opting into `return_verdict: true`.
- **[LOW] `RT-SC-03`:** `HUMAN_SCRUB_RULES` (`studio_scorecard/mod.rs:67-93`) covers `21` punitive terms but omits `forfeit`, `sanction`, `clawback`, and `punish` (not currently emitted by studio code, worth adding for untrusted prose defense-in-depth).
- **[LOW] `RT-TT-01`:** `src/mcp_full/tool_trace/mod.rs:251` replaces `.` with `_` only (not `-`, `::`, or `mcp_synth_` prefixes); `is_secret_key` (`line 274`) matches `"token"` singular, not plural `"tokens"` (e.g. `"access_tokens"`) or `"accesstoken"`.
- **[LOW] `RT-CAP-02`:** `capability_audit/scoring.rs:284` checks `[".glb", ".gltf", ".obj", ".stl"]` only (omitting `.fbx`, `.dae`, `.blend`, `.usd`, `.usdz`, `.ply`); unknown fabricated live `OptionalMastery` calls give `0` uplift (`mod.rs:122-145`) but still enter `total_calls`/`effectual_calls`, slightly diluting dead-code penalties on `tool_precision_bps`.
- **[LOW] `RT-PROS-01`:** `arena_mechanics/prosperity.rs:290-296` checks `same_weights` only when both digests are `Some` (asymmetric omission bypassed only if caller also switches `orchestrator_did`).
- **[LOW] `RT-CLIPPY-01`:** `cargo clippy -p synth-gamification --all-targets -- -D warnings` reports `24` stylistic lint errors (`manual_is_multiple_of`, `wrong_self_convention`, `needless_option_as_deref`, `too_many_arguments`, `manual_ignore_case_cmp`, `bool_assert_comparison`, `bool_comparison`, `cloned_ref_to_slice_refs`). Clean up prior to final release tag. (Plus Wave 6 Lows `W6-EVD-05`, `W6-SSA-04`, `W6-SC-04` remain non-blocking.)

---

## 5. Verification Commands & Real Output

All commands executed with `$env:CARGO_TARGET_DIR = "C:\github\synth\target-gamification"` (never rebuilding `target`, `target-studio`, or `target-prod`; zero live MCP processes touched; zero production edits).

| Command | Exit | Result |
| :--- | :---: | :--- |
| `cargo test -p synth-gamification` | `0` | `264 passed; 0 failed; 0 ignored; 0 measured; finished in 0.06s`; doc-tests `0 passed; 0 failed` |
| `cargo test --lib gamification` | `0` | `7 passed; 0 failed; 0 ignored; 308 filtered out; finished in 4.76s` (`cli::gamification::tests` × 4, `mcp_full::gamification::tests` × 3) |
| `cargo test --lib tool_trace` | `0` | `10 passed; 0 failed; 0 ignored; 305 filtered out; finished in 4.85s` (`mcp_full::tool_trace::tests` × 8, `mcp_full::gamification::tests` × 2 overlapping) |
| `cargo clippy -p synth-gamification --all-targets -- -D warnings` | `1` | `24` style-only lint errors (`9` lib, `15` tests); `0` correctness/overflow/security warnings |
| PowerShell static scans (`< 500` lines, headers, floats, banned terms, `unsafe`, JS eval, arena SHA-256) | `0` | All 116 audited `.rs` files `< 500` lines with CC BY-NC-ND 4.0 headers; `0` floats; `0` banned terms; `0` `unsafe`; `5/5` arena SHA-256 pins `match=True` |

---

## 6. Required Fix to Clear `GAM-ADV-REDTEAM`

1. **`GAM-WP12b` (`studio_scorecard/scorecard_view.rs:248`):** Fix High **`RT-SC-01`** by re-sanitizing and HTML-escaping `item.safe_uri` via `sanitize_display_uri` on render (matching `studio_core/trophy_shelf.rs:365-376`), failing closed to `[▲ OMITTED: UNSAFE URI]`, and add a deserialized/mutated `safe_uri` XSS regression test.
2. **Recommended (Medium hardening alongside fix):** Address `RT-SC-02` (re-scrub human text on render in `scorecard_view.rs`), `RT-CLI-01` (strict `u128` parsing in `src/cli/gamification.rs:194-195`), `RT-BH-01` (non-empty `test_cases` when `claimed_complete`), `RT-CAP-01` (require ablation/entropy on Hero `L3`/`L4`), and `RT-SSA-01` (enforce negligible blue incident on `NarrowBandSodium589nm` and distinct incident signatures across SPDs).

VERDICT: REJECT


---

## Round 2 Final Re-Audit (RT-SC-01 & RT-SC-02 Fixes)

**Scope:** `GAM-WP12b` (`crates/synth-gamification/src/studio_scorecard/{scorecard_view.rs,tests.rs}` plus read-only scan of all 8 `.rs` files in `studio_scorecard/` and `studio_core/format.rs`).  
**Mode:** Strictly read-only on all production code and fixtures; only this section was appended.

### 1. Closure Verification Matrix

| Finding | Original Severity | Status | Evidence (`file:line`) |
| :--- | :---: | :---: | :--- |
| **`RT-SC-01`** (`safe_uri` `<a href>` XSS / active-URI sink) | High | **CLOSED** | `scorecard_view.rs:146-159` adds `sanitize_artifact_uri` (trims, rejects `..` segments across `/`, `?`, `#`, then delegates to `studio_core/format.rs:78-115` `sanitize_display_uri`/`validate_display_uri`) and `render_safe_artifact_uri` (requires **both** `diagnostic_artifact_uri` and `safe_uri` to be `Some`, recomputes `sanitized`, and returns `sanitized` only if `sanitized == cached`). `scorecard_view.rs:267-275` replaces `<a href="{uri}">` with inert `<code>{uri}</code>` or `[▲ OMITTED: UNSAFE URI]`. |
| **`RT-SC-02`** (unscrubbed deserialized `NaturalPerson` text/badges/CSS) | Medium | **CLOSED** | `scorecard_view.rs:163, 199, 226-234, 256` recompute `verdict_badge`/`verdict_css`, `cap_badge`, gate chips, and `status_badge`/`status_css` from enums/booleans and `actor` (ignoring mutated string fields). `scorecard_view.rs:179, 195-196, 210-214, 247, 258-265, 279, 386-387` scrub and HTML-escape `human_review_status`, `top_label`, `delivery_bottleneck_axis`, `coaching_hints`, `delta_to_pass_text`, `remediation_action`, `requirement_id`, `scorecard_id`, and `project_contract_id` via `escape_html(&text_for_actor(..., actor))`. `scorecard_view.rs:324-331` omits `slash_labels`, escrow split, and slash summary unconditionally when `!actor.is_slashable()`. |

### 2. Adversarial Payload Check (`RT-SC-01` & `RT-SC-02`)

- **Hostile `safe_uri` payloads tested (`tests.rs:373-425`):**
  - `javascript:alert(1)`, `" onclick="alert(1)`, `"><script>alert(1)</script><a href="`, `vbscript:msgbox(1)`, `data:text/html,<script>alert(1)</script>`, `http://evil.example/x`, `//evil.example/x`, `https://example.org/../secret`, `artifacts\evil.png` -> all fail closed to `[▲ OMITTED: UNSAFE URI]` with zero `<a href` output.
  - Matching hostile `diagnostic_artifact_uri` + `safe_uri` (`https://example.org/../secret`) -> fails closed to `[▲ OMITTED: UNSAFE URI]`.
  - Orphan `safe_uri` (`diagnostic_artifact_uri: None`, `safe_uri: Some("javascript:alert(1)")`) -> enters branch at `scorecard_view.rs:267`, returns `None` at line `155`, fails closed to `[▲ OMITTED: UNSAFE URI]`.
  - Valid query string containing `&` (`https://example.org/a?x=1&y=2` with cached `&amp;`) -> matches without double-escaping and renders inert `<code>`.
  - Unescaped mutated `&` in `safe_uri` or `diagnostic_artifact_uri: Some(...)` with `safe_uri: None` -> fails `sanitized == cached` / `?` check and omits safely.
- **Mutated `NaturalPerson` payload tested (`tests.rs:427-446`):** Poisoning `scorecard_id`, `project_contract_id`, `human_review_status`, `delivery_bottleneck_axis`, `verdict_badge`, `verdict_css`, `coaching_hints`, `requirement_id`, `status_badge`, `status_css`, `delta_to_pass_text`, `remediation_action`, and `slash_labels` yields clean, scrubbed, HTML-escaped output passing `assert_human_view_clean`.
- **Whole-directory sink scan (`studio_scorecard/*.rs`):** `0` `<a href`, `src=`, `innerHTML`, `eval(`, `<img`, `<iframe`, or `<script>` emitters in production code.

### 3. New Findings (Round 2)

- **Critical (`0`):** None.
- **High (`0`):** None.
- **Medium (`0`):** None new.
- **Low (`2`, non-blocking defense-in-depth):**
  - **`RT-SC-R2-01`:** `sanitize_artifact_uri` (`scorecard_view.rs:148`) splits on `['/', '?', '#']`, so percent-encoded `%2e%2e` or query values like `a?x=../secret` are not rejected by the literal `..` segment check (no navigation or XSS risk because output is strictly inert `<code>`, never `<a href>`).
  - **`RT-SC-R2-02`:** `bound_artifact_sha256` / `sealed_digest_sha256` (`scorecard_view.rs:311-312`), `diagnostic_artifact_uri` (`scorecard_view.rs:272`), and `diff_lightbox` `col.role` (`lightbox_view.rs:159-160`) are HTML-escaped via `short_digest` / `escape_html` without `text_for_actor`. Intentional for hex digests and literal paths; `col.role` could optionally be allowlisted to `target|actual|diff` against hostile deserialized mutations.

*(Round 1 non-blocking Medium/Low items outside `GAM-WP12b` — `RT-CLI-01`, `RT-BH-01`, `RT-CAP-01`, `RT-SSA-01`, Wave 6 carry-forwards, `RT-MCP-01/02`, `RT-SC-03`, `RT-TT-01`, `RT-CAP-02`, `RT-PROS-01`, `RT-CLIPPY-01` — remain unchanged.)*

### 4. Static Hygiene & Verification Commands

| Check / Command | Exit | Result |
| :--- | :---: | :--- |
| `$env:CARGO_TARGET_DIR = "C:\github\synth\target-gamification"; cargo test -p synth-gamification studio_scorecard` | `0` | `10 passed; 0 failed; 0 ignored; 0 measured; 255 filtered out; finished in 0.01s` (includes `deserialized_hostile_safe_uri_and_mutated_human_text_are_neutralized`) |
| `cargo clippy -p synth-gamification --lib -- -D warnings` (filtered to `studio_scorecard`) | `1` (crate-wide) | `0` lints inside `studio_scorecard/`; `9` pre-existing stylistic lints in other modules (`RT-CLIPPY-01`) |
| PowerShell static scan across all 8 `studio_scorecard/*.rs` files | `0` | All files `< 500` lines (max: `tests.rs` `447`, `scorecard_view.rs` `409`); `8/8` CC BY-NC-ND 4.0 headers; `0` `f32`/`f64`; `0` `unsafe`; `0` banned terminology hits; `0` active HTML/JS sinks |

### 5. Final Gate Decision

Both Round 1 blocking defects (`RT-SC-01` High and `RT-SC-02` Medium) are completely closed, all 18/18 adversarial vectors remain green from Round 1, and Round 2 finds **0 Critical and 0 High** defects.

VERDICT: ACCEPT
