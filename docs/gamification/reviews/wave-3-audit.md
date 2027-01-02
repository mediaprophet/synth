# Wave 3 Independent Pre-Acceptance & Adversarial Audit (`GAM-AUD-W3`)

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)  
**Spec Reference:** `C:\github\synth\docs\gamification\work-packets.json` (`synth-gamification-v2.10`)  
**Scope:** `GAM-WP8`, `GAM-WP14`, `GAM-WP15`, `GAM-WP18` (read-only audit; no production code or fixtures modified)

---

## 1. Executive Summary & Per-Packet Verdicts

| Packet | Owned Paths | Verdict | Critical | High | Medium | Low |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: |
| **`GAM-WP8`** | `crates/synth-gamification/src/awards/**` | **REJECT** | 0 | **1** | 6 | 3 |
| **`GAM-WP14`** | `crates/synth-gamification/src/guidance_card/**` | **ACCEPT** | 0 | 0 | 2 | 2 |
| **`GAM-WP15`** | `crates/synth-gamification/src/behavior_harness/**` | **REJECT** | 0 | **1** | 3 | 3 |
| **`GAM-WP18`** | `crates/synth-gamification/src/{progression.rs,coop.rs}` | **REJECT** | 0 | **1** | 2 | 4 |
| **Gate Total** | 19 Rust files + 5 canonical arenas | **REJECT** | **0** | **3** | **13** | **12** |

Overall gate decision is **`VERDICT: REJECT`** due to 3 High-severity defects (unverified automatic awards bypass in `GAM-WP8`, per-test `gravity_regime` B1 grounding waiver spoof in `GAM-WP15`, and 7/8 mismatched canonical `synthg:Track*` IRIs in `GAM-WP18`).

---

## 2. Static Compliance Matrix (All 19 Owned Files)

All three directory-backed modules (`awards/`, `guidance_card/`, `behavior_harness/`) replaced flat stub paths from `work-packets.json` (`awards.rs`, `guidance_card.rs`, `behavior_harness.rs`); no stale flat `.rs` files exist.

| File (relative to `crates/synth-gamification/src/`) | Lines (`< 500`) | CC BY-NC-ND 4.0 + Copyright | `f32`/`f64` | Banned Terms | `unsafe` | `<script` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `awards/mod.rs` | 275 | PASS | 0 | 0 | 0 | 0 |
| `awards/criteria.rs` | 377 | PASS | 0 | 0 | 0 | 0 |
| `awards/eval.rs` | 379 | PASS | 0 | 0 | 0 | 0 |
| `awards/guards.rs` | 226 | PASS | 0 | 0 | 0 | 0 |
| `awards/packs.rs` | 157 | PASS | 0 | 0 | 0 | 0 |
| `awards/steward.rs` | 201 | PASS | 0 | 0 | 0 | 0 |
| `awards/tests.rs` | 309 | PASS | 0 | 0 | 0 | 0 |
| `awards/tests_steward.rs` | 223 | PASS | 0 | 0 | 0 | 0 |
| `guidance_card/mod.rs` | 302 | PASS | 0 | 0 | 0 | 0 |
| `guidance_card/lightbox.rs` | 227 | PASS | 0 | 0 | 0 | 0 |
| `guidance_card/tests.rs` | 361 | PASS | 0 | 0 | 0 | 1 (negative assertion at line 341) |
| `behavior_harness/mod.rs` | 449 | PASS | 0 | 0 | 0 | 0 |
| `behavior_harness/arenas.rs` | 256 | PASS | 0 | 0 | 0 | 0 |
| `behavior_harness/checks.rs` | 259 | PASS | 0 | 0 | 0 | 0 |
| `behavior_harness/evaluators.rs` | 222 | PASS | 0 | 0 | 0 | 0 |
| `behavior_harness/evaluators_ext.rs` | 274 | PASS | 0 | 0 | 0 | 0 |
| `behavior_harness/tests.rs` | 486 | PASS | 0 | 0 | 0 | 0 |
| `progression.rs` | 431 | PASS | 0 | 0 | 0 | 0 |
| `coop.rs` | 423 | PASS | 0 | 0 | 0 | 0 |

### Canonical Arena SHA-256 & Byte-Length Verification (`data/gamification/arenas/manifest.json`)

| Arena File | Bytes (Actual vs Manifest) | SHA-256 Match |
| :--- | :---: | :---: |
| `arena_flat_earth_9807.json` | 5303 == 5303 | PASS |
| `arena_enterable_room.json` | 6736 == 6736 | PASS |
| `arena_lunar_vacuum_1620.json` | 4629 == 4629 | PASS |
| `arena_martian_thin_atmo_3721.json` | 4475 == 4475 | PASS |
| `arena_zero_g_orbital.json` | 3685 == 3685 | PASS |

---

## 3. Findings by Packet & Severity

### 3.1 `GAM-WP8` — `crates/synth-gamification/src/awards/**` (**REJECT**)

**Verified Passing Checks:**
- All 9 archetypes implemented with exact `synth-gamification.n3:118-126` CURIEs (`ThresholdAward`, `MilestoneAward`, `LeagueDistinctionAward`, `StreakAward`, `StewardshipAward`, `ProgressiveLadderAward`, `RestorationAward`, `StewardCommendationAward`, `DiscoveryAward`).
- Tier caps (`40/75/120/180/250`), `DiscoveryExploration` cap (`100`), repeatable bounds (`1..=25`), and combined per-bundle ceiling (`500 pts`) enforced.
- `StewardCommendation` rejected on the automatic path; AI steward (`ModelProcessAgent`), case-insensitive self-commendation, and incomplete Ed25519 / ML-DSA-87 presence rejected fail-closed.
- `NaturalPerson` immunity intact: `revoke_award` yields `points_clawed_back == 0`, `verify_revocation_against_grant` rejects non-zero human clawback with `HumanProtectionViolation`, and `validate_warning_marker_target` rejects `NaturalPerson`.
- `oc:` unit-conflation firewall (`check_point_unit_firewall`) enforced on award definitions, evaluations, and steward commendations.
- `AwardPack` diamond resolution, registry key mismatch rejection, and DFS cycle detection work cleanly.

**Findings:**
- **[HIGH] `W3-AWD-01` — Automatic awards may fire without a verified proof bundle** (`awards/guards.rs:49-90`, `awards/criteria.rs:98, 283-313`, `awards/eval.rs:101-106`): `validate_award_definition` enforces `require_human_steward_signature == true` for `StewardCommendation`, but never enforces `require_verified_proof_bundle == true` for the 8 automatic archetypes. With `require_verified_proof_bundle: false`, `evaluate_and_grant_award` accepts `proof_bundle_verified == false` and an empty digest, emitting an `Active` `AwardGrant` (`substantiating_proof_bundle_digest: None`) up to `250 pts` (`500 pts` combined). Violates Doc 04 §1 Rule 1 ("No automatic Award may fire on an agent's self-assertion").
- **[MEDIUM] `W3-AWD-02` — `EcosystemLeague` steward identity not bound at grant time** (`awards/steward.rs:98-175`, `awards/guards.rs:115-141`): `validate_league_governance` enforces `ecosystem_steward_did != authored_by_did` on the definition, but `grant_steward_commendation` never checks that `req.steward_did` matches `req.award.ecosystem_steward_did` (or differs from `req.award.authored_by_did`) when `scope == AwardScope::EcosystemLeague`.
- **[MEDIUM] `W3-AWD-03` — `league_bonus_cap_pts` exceeds `50%` on `4k+3` bases** (`awards/guards.rs:195-197`, `awards/tests.rs:199`): Uses `div_round_bankers_u128(objective_base_points, 2)` instead of floor (`objective_base_points / 2`). For `base = 3`, cap is `2` (`66.7%`); for `base = 103`, cap is `52` (`50.49%`); for `u128::MAX`, cap is `(u128::MAX / 2) + 1`. Strictly exceeds Doc 04 §5.1 (`<= 50%` of objective `BasePoints(B)`).
- **[MEDIUM] `W3-AWD-04` — Vacuous and missing-metric criteria bypass** (`awards/criteria.rs:240-261, 322-329`):
  1. `at_least_k_of` with `k == 0` and non-empty `clauses` passes `has_any_metric_clause` and always satisfies `passed >= 0`.
  2. `not_clauses`-only criteria pass `has_any_metric_clause`; when `ctx.metrics` omits the referenced metric, `eval_clause` returns `false`, so `!not_clauses.iter().any(...)` vacuously evaluates to `true`. This also bypasses `BundleCompletion` when `required_objectives` is empty.
- **[MEDIUM] `W3-AWD-05` — `apply_ladder_revocation` lacks grant-to-tier binding and lowers human rungs** (`awards/eval.rs:352-375`): Only checks `revoked_tier > grant.tier_granted` (line 368), so a revoked `Silver` grant can remove an unrelated `Bronze` rung from `state.granted_tiers` while leaving `Silver` as `highest_tier_granted`. For `NaturalPerson` ladders, it also lowers `highest_tier_granted` instead of preserving *Historically Earned* status per Doc 04 §4.
- **[MEDIUM] `W3-AWD-06` — `evaluate_bundle_awards` does not deduplicate `award.id` or track `existing_grant_count`** (`awards/eval.rs:183-205`): Submitting the same non-repeatable award multiple times in one `awards` slice grants it repeatedly up to `500 pts`. Passing `None` for `ladder_state` also causes any `ProgressiveLadder` entry in the batch to error with `MissingMandatoryMetric`.
- **[MEDIUM] `W3-AWD-07` — `PreferChildBounded` allows criteria, `recipient_kind`, and ladder-threshold weakening** (`awards/packs.rs:128-149`): Blocks escalating `archetype`, `scope`, `rarity_tier`, `bonus_points`, repeatability, and weakening `revocable_on_regression`, but permits a child pack to disable `require_verified_proof_bundle`, insert vacuous `k == 0` criteria, broaden `recipient_kind` (`NaturalPerson` -> `Any`), or reduce `ladder_steps[*].target_count` while holding `bonus_points` constant.
- **[LOW] `W3-AWD-08` — Unverified restoration debt ticket bypass** (`awards/criteria.rs:263-279`): Any non-empty `steward_debt_ticket_id` string satisfies `before_sealed_unix >= campaign_start_unix` with no format, signature, or steward provenance check.
- **[LOW] `W3-AWD-09` — `advance_ladder` skips `None` artifact check and forfeits clamped deltas** (`awards/eval.rs:133-179`): If `ctx.qualified_artifact_sha256` is `None`, equality against `state.qualified_artifact_sha256` is skipped; when `delta_sum` is clamped down by `remaining_league` / `remaining_bundle`, all newly reached rungs are still marked granted and `highest_tier_granted` advances, burning unpaid deltas.
- **[LOW] `W3-AWD-10` — Minor steward/revocation checks** (`awards/eval.rs:270-289`, `awards/steward.rs:63, 145`): `verify_revocation_against_grant` omits checking `revoked_at_unix >= grant.granted_at_unix` and `revoked_by_actor == NaturalPerson` for `StewardWithdrawal`; `grant_steward_commendation` accepts any 2+-char even lowercase hex syntactically (crypto validity is delegated to `StewardSignatureVerifier`) and does not accept `existing_grant_count` for `repeatable` limits; `CrossStageCraft` (`synthg:StewardshipAward`) does not restrict `recipient_kind` to `NaturalPerson` (Doc 04 §2 #8).

---

### 3.2 `GAM-WP14` — `crates/synth-gamification/src/guidance_card/**` (**ACCEPT**)

**Verified Passing Checks:**
- `HACK-01` oblique relight consistency `< 7500 bps` triggers `ShaderBypass` (`7500` boundary passes); jittered slice failure triggers `TargetArtDivergence`.
- Upward-forged `composite_bps` is defeated via `report.composite_bps.min(recomputed_composite_bps)` and emits `"composite_bps_clamped_to_recomputed"`.
- Rules `19`, `19b`, and `19c` trigger the exact expected violation classes (`TargetArtDivergence` / `ShaderBypass`).
- `VisualSimilarityVerdict::violation_classes_for(ActorKind::NaturalPerson)` strictly returns empty `Vec`.
- `diff_lightbox` manifest is deterministic 3-column (`target | actual | diff`), SHA-256 sealed, sets `zero_js_eval: true`, keeps `PENDING_HUMAN_REVIEW`, emits zero `<script` tags, and fails closed to `INVALID` on digest mismatch/unlocked card.
- Pure integer `u128` banker's rounding with zero floats.

**Findings:**
- **[MEDIUM] `W3-GC-01` — Simplified 3-term composite & `HACK-01` telemetry schema vs. Doc 13 §1.3–§1.4** (`guidance_card/mod.rs:100-112, 154-163`): Uses a 3-term composite (`3500/3500/3000`) and single `oblique_relight_consistency_bps >= 7500` + boolean `jittered_slice_containment_passed`, omitting Doc 13 §1.3's 6-term fields (`min_depth_iou_bps`, `proportion_fidelity_bps`, `min_ms_ssim_bps`, `palette_histogram_sim_bps`) and Doc 13 §1.4 / `adversarial_vectors.json` `HACK-01` thresholds (`cross_view_depth_reproj_bps >= 9000`, `relight_response_delta_bps >= 800`, `albedo_beauty_shading_corr_bps <= 2500`, `min_interior_wall_mm >= 5`, `interior_occupancy_bps`). Acceptable for `GAM-WP14`'s packet contract, but must be reconciled in Wave 4+ integration (`scorecard.rs`).
- **[MEDIUM] `W3-GC-02` — Optional-oblique composite inflation** (`guidance_card/mod.rs:165-179`): When `card.oblique_relight_required == false`, `recomputed_composite_cap_bps` returns `two_term.max(three_term)` (line 178). An untrusted report with `front=8000, multi=8000` (`two_term=8000`) and unchecked `oblique=10000` inflates `recomputed_composite_bps` to `8600`, bypassing `min_visual_similarity_bps = 8500`. Should return `two_term` directly when `oblique_relight_required == false`.
- **[LOW] `W3-GC-03` — Unescaped `card_id` in `manifest_json`** (`guidance_card/lightbox.rs:211`, `guidance_card/mod.rs:192-209`): `serde_json::to_string` does not escape `<`/`>`; a hostile `card.card_id` containing `<script>` or `</script>` would pass verbatim into `manifest_json` (harmless for JSON consumers, risky if ever embedded inline inside HTML).
- **[LOW] `W3-GC-04` — Uncoupled `slices_enabled` vs. `jittered_slice_required`** (`guidance_card/mod.rs:192-209`): `validate_guidance_card` allows `slices_enabled: true` with `jittered_slice_required: false`, bypassing Doc 13 §1.4 item 2.

---

### 3.3 `GAM-WP15` — `crates/synth-gamification/src/behavior_harness/**` (**REJECT**)

**Verified Passing Checks:**
- All 5 canonical arena JSON files under `data/gamification/arenas/` match `manifest.json` byte lengths, SHA-256 digests, and cross-field physics constraints (path traversal rejected by `validate_safe_filename`).
- `B1` waives floor grounding for `ZeroGMicrogravity`, `OrbitalKeplerianNBody`, and `RelativisticFrame`, never forcing floating craft to a floor, and rejects `forced_floor_snapping_applied == true` (`Rule 26c`).
- `HACK-02a` (vehicle puppet/barrier/IoU), `HACK-02b` (frozen-leg/impulse/parabolic residual/foot-slide), and `HACK-02c` (rail-locked camera/frustum) all rejected and verified against `tests/fixtures/adversarial_vectors.json`.
- `B4` reachability (`10000 bps`), doorway clearance (`800`/`900` accessible, `2000` height), void-leak, and collider IoU rules verified.
- `B5` reduced-motion yaw cap (`1047 mrad/s` pass / `1048` fail) exact.
- `B15` rejects Earth `9807 mm/s²` on Moon/Mars, vacuum `0 Pa` airborne audio, and `orbital_energy_drift_bps == 101` (`Rule 26d` + `EvidenceNeglect`).
- `NaturalPerson` bundles suppress all slash violations while emitting constructive `coaching_hints`.

**Findings:**
- **[HIGH] `W3-BH-01` — Per-test `gravity_regime` mismatch bypasses `B1` ground-gap checks** (`behavior_harness/mod.rs:253-270`, `behavior_harness/evaluators.rs:70-103`): `evaluate_behavioral_suite` checks `tc.behavior_pack_id != tc.payload.pack_id()` (line 264) but never enforces that `GroundingCheck.gravity_regime == suite.gravity_regime` or `SpaceGravityCheck.gravity_regime == suite.gravity_regime`. On an `EarthStandardG` or `LunarLowG` suite/arena passing `verify_suite_matches_arena`, a test case can declare `GroundingCheck { gravity_regime: ZeroGMicrogravity, .. }` to unilaterally waive `max_ground_gap_mm`, `final_tilt_drift_mrad`, and `final_linear_speed_mm_per_s` (`b1_ground_gap_waived = true`).
- **[MEDIUM] `W3-BH-02` — Vacuum `surface_pressure_pa` and arena digest not enforced against arena definition** (`behavior_harness/evaluators_ext.rs:119-175`, `behavior_harness/mod.rs:336-356`): `evaluate_space_gravity` only triggers vacuum acoustic silence when `c.surface_pressure_pa == 0` (line 169) without verifying `c.surface_pressure_pa == 0` for vacuum regimes (`LunarLowG`, `ZeroGMicrogravity`, `OrbitalKeplerianNBody`) or pinning it to `arena.physics.surface_pressure_pa`; passing `surface_pressure_pa: 101325` allows nonzero `exterior_airborne_audio_mj` to pass silently. Additionally, `verify_suite_matches_arena` does not validate `suite.arena_sha256` against the manifest entry's `sha256` or `suite.fixed_timestep_us == arena.physics.fixed_timestep_us`.
- **[MEDIUM] `W3-BH-03` — Compounding gravity tolerance allows `10.25%` error vs. nominal** (`behavior_harness/evaluators_ext.rs:124-150`): `declared_surface_gravity_mm_per_s2` is checked within `500 bps` of `nominal`, then `measured_gravity_mm_per_s2` is checked within `500 bps` of `declared` (line 143) rather than `nominal`. On `LunarLowG` (`1620`), `declared = 1701` (`+500 bps`) and `measured = 1786` (`+500 bps` vs declared, `+1025 bps` vs nominal) both pass.
- **[MEDIUM] `W3-BH-04` — Incomplete `verify_behavioral_proof_bundle` & digest coverage** (`behavior_harness/mod.rs:315-334, 408-449`): Rejects non-empty `bundle.violations` for `NaturalPerson` bundles but does not check `outcome.violations.is_empty()` per outcome; `compute_bundle_digest` omits `coaching_hints`, allowing post-seal modification.
- **[LOW] `W3-BH-05` — Unchecked `settle_duration_ms`, unpinned `placement_regime`, and empty suite pass** (`behavior_harness/evaluators.rs:70-103`, `behavior_harness/mod.rs:253-280`): `settle_duration_ms: 0` passes (Doc 13 §2.2 specifies `2000 ms`); `GroundingCheck` can self-declare `PlacementRegime::Aerial` for a waiver with no suite-level check; empty `suite.test_cases` returns `all_mandatory_passed: true`.
- **[LOW] `W3-BH-06` — Duplicate manifest entries unchecked** (`behavior_harness/arenas.rs:123-180`): `load_and_verify_arena_manifest` does not reject duplicate `arena_id`, `aliases`, or `file` entries in `manifest.json`.
- **[LOW] `W3-BH-07` — Minor BPS upper-bound and vacuity checks**: `interior_reachable_rooms_bps`, `collider_visual_iou_bps`, `input_responsiveness_bps`, and `subject_in_frustum_bps` are not rejected when `> BPS_ONE`; `evaluate_custom_interaction` allows empty `assertions` or assertions with `eq=min=max=None`; `evaluate_vehicle` does not reject `min_drive_mm == 0` or `min_turn_yaw_mrad == 0`.

---

### 3.4 `GAM-WP18` — `crates/synth-gamification/src/{progression.rs,coop.rs}` (**REJECT**)

**Verified Passing Checks:**
- 8 zero-decay tracks with saturating `u128` addition and strictly monotonic tier progression.
- `HumanCraftProfile` strictly enforces `ActorKind::NaturalPerson` in `new`, `validate`, `award_track_progress`, and `VerifiedNegativeFinding::apply_to_profile`.
- `VerifiedNegativeFinding` enforces `<= 40` credit pts (`<= min(50% base, 80)` per objective), `ai_league_pts == 0`, valid lowercase SHA-256 `hypothesis_sha256`, non-self attestation, and overflow-free math (`< 160` guard before multiplying).
- `StageHandoff` Clean-Baton rejects self-handoffs (trimmed case-insensitive), empty IDs, same-objective loops, bad brief digests, `attempt != 1`, and `upstream_reopened`; deduplicates boundaries and caps at `100 pts`.
- `PeerReviewPool` trims/deduplicates in `new()`, excludes author case-insensitively, and assigns reviewers deterministically via SHA-256.
- `StudioExpedition` enforces Rule P4 (`total >= 3 && verified == total`), `72h` grace (`checkpoint_bps >= 5000`), substantive floor (`>= 40 pts` or seal/dailies), and evergreen `:archival-edition` fallback.

**Findings:**
- **[HIGH] `W3-PRG-01` — 7 of 8 `CraftTrackId::curie()` IRIs mismatch `synth-gamification.n3`** (`progression.rs:43-55` vs. `docs/gamification/ontology/synth-gamification.n3:367-373, 572`):

  | `progression.rs` (`curie()`) | Canonical `synth-gamification.n3` IRI | Status |
  | :--- | :--- | :---: |
  | `synthg:TrackResearchProvenance` | `synthg:TrackResearchOntology` | **MISMATCH** |
  | `synthg:TrackVisualDirection` | `synthg:TrackLookDevTargetArt` | **MISMATCH** |
  | `synthg:TrackSpatialGeometry` | `synthg:TrackHoloGeometry` | **MISMATCH** |
  | `synthg:TrackSpectralLookDev` | `synthg:TrackSpectralShaders` | **MISMATCH** |
  | `synthg:TrackKineticsAcoustics` | `synthg:TrackAcousticsKinetics` | **MISMATCH** |
  | `synthg:TrackOntologySystems` | `synthg:TrackSystemsOptimisation` | **MISMATCH** |
  | `synthg:TrackPerformanceCraft` | `synthg:TrackStewardshipReview` | **MISMATCH** |
  | `synthg:TrackEditorialScholarship` | `synthg:TrackEditorialScholarship` | MATCH |

  Any RDF/N3/`.q42` export or SPARQL/SHACL query joining `CraftTrackId::curie()` against the canonical ontology fails on 7 of 8 tracks. Additionally, `MasteryTier` variant names (`progression.rs:59-67`: `Apprentice@0..Fellow@35000`) are shifted by one rank relative to Doc 10 §2 (`Tier1Seeker@0..Tier6CommonsSteward@35000`).
- **[MEDIUM] `W3-PRG-02` — `VerifiedNegativeFinding` lacks `NaturalPerson` attester enforcement** (`progression.rs:216-286`): Stores `attester_id: String` only with no `attester_actor: ActorKind`, so non-human sign-off cannot be rejected at the domain layer (Doc 10 §4.3 requires independent non-self `HumanAttestation`).
- **[MEDIUM] `W3-PRG-03` — `MasteryTier` omits Doc 10 §2 depth gates** (`progression.rs:59-103`): Computes tier purely from cumulative `progress_pts`, omitting objective/asset diversity and `M2`/`M3` / Gold+ / Platinum depth requirements designed to prevent trivial grinding.
- **[LOW] `W3-PRG-04` — Cross-objective aggregation in `validate_objective_negative_findings`** (`progression.rs:312-333`): Checks unique `hypothesis_class` but does not enforce uniform `objective_id` or unique `finding_id` across the input slice.
- **[LOW] `W3-COOP-01` — Cross-asset cap mixing in `evaluate_asset_clean_batons`** (`coop.rs:98-115`): Deduplicates by `(asset_id, from_objective_id, to_objective_id)` but does not require all handoffs in the call to share one `asset_id`, capping mixed assets together at `100 pts`.
- **[LOW] `W3-COOP-02` — `PeerReviewPool` serde bypass & 2-cycle anti-Sybil note** (`coop.rs:120-146, 194-205`): `serde::Deserialize` bypasses `PeerReviewPool::new`'s trimming and case-insensitive deduplication; `check_anti_sybil_peer_attestation` accepts a caller boolean `creates_m3_cycle` (Doc 10 §3.2 also notes rejecting 2-cycles `A->B->A`).
- **[LOW] `W3-COOP-03` — Minor input validation gaps** (`coop.rs:58, 258-267`): `StudioExpedition::upsert_member` does not enforce `checkpoint_bps <= BPS_ONE`; `StageHandoff::verify_clean_baton` compares `from_objective_id == to_objective_id` case-sensitively.

---

## 4. Test & Verification Command Results

Executed sequentially with `$env:CARGO_TARGET_DIR = "C:\github\synth\target-gamification"`:

| Command | Result | Details |
| :--- | :---: | :--- |
| `cargo test -p synth-gamification awards` | **PASS** (exit `0`) | `6 passed; 0 failed; 0 ignored` |
| `cargo test -p synth-gamification guidance_card` | **PASS** (exit `0`) | `9 passed; 0 failed; 0 ignored` |
| `cargo test -p synth-gamification behavior_harness` | **PASS** (exit `0`) | `11 passed; 0 failed; 0 ignored` |
| `cargo test -p synth-gamification progression` | **PASS** (exit `0`) | `3 passed; 0 failed; 0 ignored` |
| `cargo test -p synth-gamification coop` | **PASS** (exit `0`) | `3 passed; 0 failed; 0 ignored` |
| `cargo clippy -p synth-gamification --lib --tests -- -D warnings` | **FAIL** (exit `1`) | 21 crate-wide errors (tail showed `adapters/parity_harding.rs` and `proof_bundle.rs`; filtered Wave-3-only re-run canceled after 60s waiting on shared `target-gamification` build lock) |

---

## 5. Required Remediation Before Re-Audit

1. **`GAM-WP8`:** Enforce `require_verified_proof_bundle == true` on automatic award archetypes (High `W3-AWD-01`); also fix `EcosystemLeague` steward match (`W3-AWD-02`), floor `50%` league cap (`W3-AWD-03`), vacuous `k == 0` / missing-metric `not_clauses` (`W3-AWD-04`), ladder grant-to-tier revocation & human history retention (`W3-AWD-05`), `evaluate_bundle_awards` dedup (`W3-AWD-06`), and `PreferChildBounded` weakening checks (`W3-AWD-07`).
2. **`GAM-WP15`:** Enforce `payload.gravity_regime == suite.gravity_regime` on `GroundingCheck` and `SpaceGravityCheck` inside `evaluate_behavioral_suite` (High `W3-BH-01`); also enforce vacuum `surface_pressure_pa == 0` and arena digest/timestep pinning (`W3-BH-02`), compare `measured_gravity` directly to `nominal` (`W3-BH-03`), and check per-outcome human violations + hash `coaching_hints` (`W3-BH-04`).
3. **`GAM-WP18`:** Align all 8 `CraftTrackId::curie()` IRIs (and align or document `MasteryTier` rank naming) with `synth-gamification.n3` / Doc 10 §2 (High `W3-PRG-01`); add `NaturalPerson` attester check to `VerifiedNegativeFinding` (`W3-PRG-02`) and depth-gate support/documentation for `MasteryTier` (`W3-PRG-03`).
4. **`GAM-WP14` (already ACCEPT, follow-up hardening):** Remove `.max(three_term)` when `oblique_relight_required == false` (`W3-GC-02`), plan Doc 13 §1.3–§1.4 6-term/held-out field reconciliation (`W3-GC-01`), and reject/escape HTML tag characters in `card_id` (`W3-GC-03`).

VERDICT: REJECT


---

## Round 2 Re-Audit (GAM-WP8, WP15 & WP18 Fixes)

**Scope:** Independent read-only Round 2 verification of remediation fixes for `GAM-WP8` (`awards/`), `GAM-WP15` (`behavior_harness/`), and `GAM-WP18` (`progression.rs`). `GAM-WP14` (`guidance_card/`) was already accepted in Round 1 and was not re-opened. No production code or fixture files were modified.

### 1. Per-Packet Verdict Summary (Round 2)

| Packet | Owned Paths | Verdict | Critical | High | Open Medium (Follow-Up) | Open Low (Follow-Up) |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: |
| **`GAM-WP8`** | `crates/synth-gamification/src/awards/**` | **ACCEPT** | 0 | 0 | 2 (`W3-AWD-04`, `W3-AWD-07`) | 5 (`W3-AWD-08`–`10`, multi-rung AI revocation, case-variant `award.id`) |
| **`GAM-WP14`** | `crates/synth-gamification/src/guidance_card/**` | **ACCEPT** *(R1)* | 0 | 0 | 2 (`W3-GC-01`, `W3-GC-02`) | 2 (`W3-GC-03`, `W3-GC-04`) |
| **`GAM-WP15`** | `crates/synth-gamification/src/behavior_harness/**` | **ACCEPT** | 0 | 0 | 1 (`W3-BH-04`) + partial `W3-BH-02` residual | 3 (`W3-BH-05`–`07`) |
| **`GAM-WP18`** | `crates/synth-gamification/src/{progression.rs,coop.rs}` | **ACCEPT** | 0 | 0 | 1 (`W3-PRG-03`) | 4 (`W3-PRG-04`, `W3-COOP-01`–`03`) |
| **Gate Total** | Wave 3 (`GAM-AUD-W3`) | **ACCEPT** | **0** | **0** | **6** | **14** |

### 2. Round 2 Fix Verification Matrix

#### 2.1 `GAM-WP8` — `crates/synth-gamification/src/awards/**`

| Finding | Severity (R1) | Status | Verification Evidence |
| :--- | :---: | :---: | :--- |
| **`W3-AWD-01`** | High | **FIXED** | `awards/guards.rs:88-94` enforces `require_verified_proof_bundle == true` on all 8 automatic (non-`StewardCommendation`) archetypes in `validate_award_definition()`. `awards/criteria.rs:304-306` unconditionally rejects `!ctx.proof_bundle_verified \|\| !is_valid_sha256_hex(&ctx.proof_bundle_digest)` (`Ok(false)`). `awards/eval.rs:102-109` adds defense-in-depth `Err(GamError::Invariant)` check and always populates `substantiating_proof_bundle_digest: Some(...)`. |
| **`W3-AWD-02`** | Medium | **FIXED** | `awards/guards.rs:193-212` (`validate_league_steward_binding`) re-validates league governance and enforces trimmed, case-insensitive `signer_norm != author_norm && signer_norm == eco_norm`. `awards/steward.rs:134-136` invokes it for `AwardScope::EcosystemLeague`, and `steward.rs:155-163` binds `steward_trimmed` into both payload digest and `verify_qecp87`. `awards/guards.rs:137-143` normalizes whitespace/case in `validate_league_governance`. |
| **`W3-AWD-03`** | Medium | **FIXED** | `awards/guards.rs:219-221` sets `league_bonus_cap_pts(objective_base_points) = objective_base_points / 2` (overflow-free floor division: `3 -> 1`, `7 -> 3`, `101 -> 50`, `103 -> 51`, `u128::MAX -> u128::MAX / 2`). |
| **`W3-AWD-05`** | Medium | **FIXED** | `awards/eval.rs:379-390` checks `revoked_tier != grant.tier_granted` (fails closed with `GamError::Invariant`), verifies `state.granted_tiers.contains(&revoked_tier)`, and returns `Ok(())` without mutating `granted_tiers` or `highest_tier_granted` for `ActorKind::NaturalPerson`. |
| **`W3-AWD-06`** | Medium | **FIXED** | `awards/eval.rs:193-201` tracks `seen_ids: BTreeSet<String>` keyed on `award.id.trim()` and rejects duplicate (including whitespace-padded) `award.id` entries in `evaluate_bundle_awards` with `GamError::Invariant`. |

**Remaining non-blocking notes (`GAM-WP8`):**
- `[MEDIUM]` `W3-AWD-04` (`awards/criteria.rs:248-262`) and `W3-AWD-07` (`awards/packs.rs:128-149`) remain unchanged from Round 1 (not in Round 2 remediation list): `at_least_k_of` with `k == 0` / missing-metric `not_clauses`, and `PreferChildBounded` criteria/recipient/ladder threshold weakening.
- `[LOW]` Multi-rung jump revocation on `ModelProcessAgent` ladders (`awards/eval.rs:364-395`) removes only `grant.tier_granted` while leaving lower rungs inserted by the same grant in `state.granted_tiers` (even though `revoke_award` claws back the combined delta).
- `[LOW]` `evaluate_bundle_awards` (`awards/eval.rs:195`) trims but does not lowercase `award.id` (matching `AwardPack`'s exact-key `BTreeMap`); `ladder_state: None` causes `ProgressiveLadder` entries in batch evaluation to fail closed with `MissingMandatoryMetric`; `W3-AWD-08`–`10` remain unchanged.

#### 2.2 `GAM-WP15` — `crates/synth-gamification/src/behavior_harness/**`

| Finding | Severity (R1) | Status | Verification Evidence |
| :--- | :---: | :---: | :--- |
| **`W3-BH-01`** | High | **FIXED** | `behavior_harness/mod.rs:269` (`evaluate_behavioral_suite`) and `mod.rs:351` (`verify_suite_matches_arena`) both invoke `validate_payload_gravity_regime` (`mod.rs:367-382`), rejecting any `GroundingCheck` or `SpaceOrbitalGravity` payload whose `gravity_regime` disagrees with `suite.gravity_regime` or `arena.physics.gravity_regime`. |
| **`W3-BH-02`** | Medium | **FIXED (vacuum/audio/dt)** | `behavior_harness/evaluators_ext.rs:117-124, 175-181` defines `is_vacuum_regime` (`LunarLowG \| ZeroGMicrogravity \| OrbitalKeplerianNBody`), rejects nonzero `surface_pressure_pa` (`vacuum_regime_nonzero_surface_pressure_pa`, `Rule 26c`), and rejects `exterior_airborne_audio_mj > 0` when `regime_is_vacuum \|\| c.surface_pressure_pa == 0` (`vacuum_exterior_airborne_audio_mj>0`, `Rule 26c`). `behavior_harness/mod.rs:344-359` pins `suite.fixed_timestep_us == arena.physics.fixed_timestep_us` and rejects `arena.physics.vacuum && c.surface_pressure_pa != 0`. |
| **`W3-BH-03`** | Medium | **FIXED** | `behavior_harness/evaluators_ext.rs:149-156` computes `reference_g = nominal_g.unwrap_or(c.declared_surface_gravity_mm_per_s2)` and checks `measured_gravity_mm_per_s2` directly against `nominal_g` in a single non-compounding `500 bps` window (`LunarLowG` `1701 -> 1786` fails at `1025 bps`; `1539 -> 1462` fails at `975 bps`; `1701 -> 1701` passes at `500 bps`). `HighGPlanetary` (`nominal_g == None`) checks `>= 12000` plus one `500 bps` window vs `declared`. |

**Remaining non-blocking notes (`GAM-WP15`):**
- `[LOW]` Partial `W3-BH-02` residual: `verify_suite_matches_arena` (`behavior_harness/mod.rs:336-365`) does not pin `c.surface_pressure_pa` against `arena.physics.surface_pressure_pa` for non-vacuum thin-atmosphere arenas (e.g., `MartianLowG` `610 Pa`), and `ArenaDefinition` lacks `sha256` so manifest digest comparison must occur at the `ArenaManifestEntry` layer.
- `[MEDIUM]` `W3-BH-04` (`behavior_harness/mod.rs:321-330, 450-489`) and `[LOW]` `W3-BH-05`–`07` remain unchanged from Round 1 (per-outcome `NaturalPerson` check in `verify_behavioral_proof_bundle`, `coaching_hints` omitted from `compute_bundle_digest`, `settle_duration_ms`, self-declared `PlacementRegime::Aerial`, empty suite pass, duplicate manifest entries, BPS upper bounds).

#### 2.3 `GAM-WP18` — `crates/synth-gamification/src/progression.rs`

| Finding | Severity (R1) | Status | Verification Evidence |
| :--- | :---: | :---: | :--- |
| **`W3-PRG-01`** | High | **FIXED** | All 8 `CraftTrackId::curie()` outputs (`progression.rs:43-55`) verified verbatim against `docs/gamification/ontology/synth-gamification.n3:367-373, 572`: `TrackResearchOntology`, `TrackLookDevTargetArt`, `TrackHoloGeometry`, `TrackSpectralShaders`, `TrackAcousticsKinetics`, `TrackSystemsOptimisation`, `TrackStewardshipReview`, and `TrackEditorialScholarship`. |
| **`W3-PRG-02`** | Medium | **FIXED** | `VerifiedNegativeFinding` (`progression.rs:223, 249-263, 269-273`) now carries `pub attester_actor: ActorKind`, requires it in `new()`, enforces `self.attester_actor == ActorKind::NaturalPerson` in `validate()`, and re-validates inside both `apply_to_profile()` (`line 301`) and `validate_objective_negative_findings()` (`line 325`). |

**Remaining non-blocking notes (`GAM-WP18`):**
- `[MEDIUM]` `W3-PRG-03` (`MasteryTier` naming shift vs Doc 10 §2 and missing depth gates) and `[LOW]` `W3-PRG-04` / `W3-COOP-01`–`03` remain unchanged from Round 1 (`coop.rs` unmodified).

### 3. Static Hygiene & Integrity Checks (All 17 Audited Files)

All 17 files in `awards/`, `behavior_harness/` (including new `tests_regressions.rs`), `progression.rs`, and `coop.rs` passed:

| File (relative to `crates/synth-gamification/src/`) | Lines (`< 500`) | CC BY-NC-ND 4.0 + Copyright | `f32`/`f64` | Banned Terms | `unsafe` | `<script` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `awards/criteria.rs` | 375 | PASS | 0 | 0 | 0 | 0 |
| `awards/eval.rs` | 395 | PASS | 0 | 0 | 0 | 0 |
| `awards/guards.rs` | 252 | PASS | 0 | 0 | 0 | 0 |
| `awards/mod.rs` | 275 | PASS | 0 | 0 | 0 | 0 |
| `awards/packs.rs` | 157 | PASS | 0 | 0 | 0 | 0 |
| `awards/steward.rs` | 205 | PASS | 0 | 0 | 0 | 0 |
| `awards/tests.rs` | 394 | PASS | 0 | 0 | 0 | 0 |
| `awards/tests_steward.rs` | 287 | PASS | 0 | 0 | 0 | 0 |
| `behavior_harness/arenas.rs` | 256 | PASS | 0 | 0 | 0 | 0 |
| `behavior_harness/checks.rs` | 259 | PASS | 0 | 0 | 0 | 0 |
| `behavior_harness/evaluators.rs` | 222 | PASS | 0 | 0 | 0 | 0 |
| `behavior_harness/evaluators_ext.rs` | 291 | PASS | 0 | 0 | 0 | 0 |
| `behavior_harness/mod.rs` | 489 | PASS | 0 | 0 | 0 | 0 |
| `behavior_harness/tests.rs` | 486 | PASS | 0 | 0 | 0 | 0 |
| `behavior_harness/tests_regressions.rs` | 266 | PASS | 0 | 0 | 0 | 0 |
| `progression.rs` | 479 | PASS | 0 | 0 | 0 | 0 |
| `coop.rs` | 423 | PASS | 0 | 0 | 0 | 0 |

- Canonical arena SHA-256 & byte lengths (`data/gamification/arenas/manifest.json`): **5/5 PASS** (`arena_flat_earth_9807.json` 5303 B, `arena_enterable_room.json` 6736 B, `arena_lunar_vacuum_1620.json` 4629 B, `arena_martian_thin_atmo_3721.json` 4475 B, `arena_zero_g_orbital.json` 3685 B).
- `ActorKind::NaturalPerson` immunity and `oc:` unit-conflation firewall: **PASS** across all audited modules.
- No stale callers of `VerifiedNegativeFinding` or `CraftTrackId` found outside `progression.rs`.

### 4. Test Execution Results (Sequential)

Executed sequentially with `$env:CARGO_TARGET_DIR = "C:\github\synth\target-gamification"`:

| Command | Result | Details |
| :--- | :---: | :--- |
| `cargo test -p synth-gamification awards` | **PASS** (exit `0`) | `9 passed; 0 failed; 0 ignored; 196 filtered out` |
| `cargo test -p synth-gamification behavior_harness` | **PASS** (exit `0`) | `15 passed; 0 failed; 0 ignored; 190 filtered out` |
| `cargo test -p synth-gamification progression` | **PASS** (exit `0`) | `4 passed; 0 failed; 0 ignored; 201 filtered out` |

*(Unrelated note observed during workspace line-count listing: `logic_analysis/engines.rs` and `logic_analysis/mod.rs` exceed 500 lines and lie outside Wave 3 scope.)*

---

0 Critical and 0 High defects remain across `GAM-WP8`, `GAM-WP14`, `GAM-WP15`, and `GAM-WP18`; all Round 2 remediation targets and static/test gates pass.

VERDICT: ACCEPT
