# Wave 5 Independent Pre-Acceptance Audit & Adversarial Gate (`GAM-AUD-W5`)

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)  
**Spec Reference:** `C:\github\synth\docs\gamification\work-packets.json` (`synth-gamification-v2.10`)  
**Scope:** `GAM-WP10`, `GAM-WP13`, `GAM-WP20` (17 Rust source files; read-only audit, zero production code or fixture edits)  
**Target Directory:** `C:\github\synth\target-gamification`  
**Date:** 2027-01-02

---

## 1. Executive Summary & Per-Packet Verdicts

All 17 Wave 5 files comply with CC BY-NC-ND 4.0 copyright headers, strict `< 500` lines/file limits (`159`–`447` lines), zero `f32`/`f64` floats, zero `unsafe` blocks, and zero banned terminology hits. No stale flat `.rs` stub files (`league.rs`, `distillation.rs`, `arena_mechanics.rs`, `logic_analysis.rs`) remain in `crates/synth-gamification/src/`. All **28 unique Wave 5 unit tests** passed under `CARGO_TARGET_DIR=C:\github\synth\target-gamification`, and `cargo clippy -p synth-gamification --all-targets` exited `0`.

However, adversarial review uncovered **3 High-severity defects** (plus 12 Medium and 8 Low findings) across `GAM-WP10` and `GAM-WP20`:
1. **`GAM-WP10` (`W5-LG-01`, High):** Sticky `non_punitive_rescore_active` permanently disables the `< 5000 bps` Quarantine floor for all subsequent brand-new tasks within the epoch after a non-punitive rescore.
2. **`GAM-WP10` (`W5-LG-02`, High):** Unvalidated `entry.epoch_id` hopping/rollback clears `rec.window` (resetting `sample_count` and hiding `< 5000 bps` history) and wipes `needs_toolchain_refresh` with any arbitrary string, and `rescore_for_epoch` overwrites existing immutable epochs.
3. **`GAM-WP20` (`W5-LA-01`, High):** `evaluate_logic_analysis` never asserts `band.representation_mode == input.representation_mode`, allowing a `PolygonalMesh` with a parent `HoloProxyEnvelope` to bypass `TargetBandFuzzy` and score `10_000 bps` (`WaivedHoloProxy`) on a `1`-triangle degenerate cube by supplying an `AnalyticHoloProxy` band.

`GAM-WP13` clears standalone review with **0 Critical and 0 High defects** (4 Medium / 5 Low follow-up hardening items).

| Packet | Owned Paths | Verdict | Critical | High | Medium | Low |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: |
| **`GAM-WP10`** | `crates/synth-gamification/src/{league/**,distillation/**}` | **REJECT** | 0 | **2** | 5 | 2 |
| **`GAM-WP13`** | `crates/synth-gamification/src/arena_mechanics/**` | **ACCEPT** | 0 | 0 | 4 | 5 |
| **`GAM-WP20`** | `crates/synth-gamification/src/logic_analysis/**` | **REJECT** | 0 | **1** | 3 | 1 |
| **Gate Total** | 17 Rust files | **REJECT** | **0** | **3** | **12** | **8** |

---

## 2. Static Compliance Matrix (All 17 Audited Files)

| File (relative to `crates/synth-gamification/src/`) | Lines (`< 500`) | CC BY-NC-ND 4.0 + Copyright | `f32`/`f64` | Banned Vocab | `unsafe` | `unwrap`/`expect`/`panic!` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `league/helpers.rs` | 214 (OK) | PASS | 0 | 0 | 0 | 0 |
| `league/mod.rs` | 352 (OK) | PASS | 0 | 0 | 0 | 1 (`expect` at line 303) |
| `league/schema.rs` | 342 (OK) | PASS | 0 | 0 | 0 | 0 |
| `league/tests.rs` | 447 (OK) | PASS | 0 | 0 | 0 | *(test file)* |
| `distillation/mod.rs` | 355 (OK) | PASS | 0 | 0 | 0 | 0 |
| `distillation/tests.rs` | 159 (OK) | PASS | 0 | 0 | 0 | *(test file)* |
| `arena_mechanics/glicko.rs` | 344 (OK) | PASS | 0 | 0 | 0 | 0 |
| `arena_mechanics/mod.rs` | 354 (OK) | PASS | 0 | 0 | 0 | 0 |
| `arena_mechanics/prosperity.rs` | 305 (OK) | PASS | 0 | 0 | 0 | 0 |
| `arena_mechanics/tests.rs` | 385 (OK) | PASS | 0 | 0 | 0 | *(test file)* |
| `arena_mechanics/tests_prosperity.rs` | 228 (OK) | PASS | 0 | 0 | 0 | *(test file)* |
| `logic_analysis/engines.rs` | 298 (OK) | PASS | 0 | 0 | 0 | 0 |
| `logic_analysis/engines_ext.rs` | 316 (OK) | PASS | 0 | 0 | 0 | 0 |
| `logic_analysis/fuzzy.rs` | 350 (OK) | PASS | 0 | 0 | 0 | 0 |
| `logic_analysis/mod.rs` | 251 (OK) | PASS | 0 | 0 | 0 | 0 |
| `logic_analysis/subjective.rs` | 199 (OK) | PASS | 0 | 0 | 0 | 0 |
| `logic_analysis/tests.rs` | 419 (OK) | PASS | 0 | 0 | 0 | *(test file)* |

---

## 3. Detailed Findings by Packet & Severity

### 3.1 `GAM-WP10` — `crates/synth-gamification/src/{league/**,distillation/**}` (**REJECT**)

**Verified Passing Checks:**
- `ActorKind::NaturalPerson` unconditionally rejected with `GamError::HumanProtectionViolation` in `record_league_entry` (`league/mod.rs:154`), `attempt_requalification` (`league/mod.rs:228`), and per requalification task (`league/mod.rs:245`).
- `n = 5` exits `SpecialistCandidate` to `StandardBuilder`, and `n = 10` enters `PremierBuilder` with `0` strikes and `>= 8500 / >= 9000 bps` floors (`league/schema.rs:280-303`).
- 3-strike Quarantine lock binds to `(base_weights_digest, domain)` and persists across alias rename, prompt-hash change, and `rescore_for_epoch` (`league/mod.rs:158-211`).
- Non-substantive entries (`is_substantive == false`) never push `false` into `quarantine_window`, preventing micro-task strike flushing.
- Non-punitive `rescore_for_epoch` issues `0` retroactive slashes, `0` strikes, and `0` award revocations, creating `RestorationTicket`s and flagging `needs_toolchain_refresh` (`league/mod.rs:272-343`).
- 4-axis Pareto dominance handles `EnergyObservation::Unknown` conservatively (`league/schema.rs:213-227`).
- DPO JSONL export rejects ties, inversions, scores `> BPS_ONE`, malformed/identical SHA-256 digests, duplicate `pair_id`s, and NUL bytes; error messages do not echo matched secret material (`distillation/mod.rs:106-198`).
- All 5 `synth-p64-forge` `ArenaBridgeGate` mappings present (`distillation/mod.rs:51-81`).

**Findings:**
- **[HIGH] `W5-LG-01` — Sticky `non_punitive_rescore_active` disables the `< 5000 bps` Quarantine floor for the entire epoch** (`league/mod.rs:197, 311`; `league/helpers.rs:54`; `league/schema.rs:296`):
  `rescore_for_epoch` sets `rec.non_punitive_rescore_active = true` and `rec.override_indices = Some(...)`. When subsequent brand-new substantive tasks arrive in the same epoch (`rec.epoch_id == entry.epoch_id`), line 197 clears `rec.override_indices = None` **but leaves `rec.non_punitive_rescore_active = true`**. An AI agent can submit 5 (or 50) new tasks at `0 bps` first-pass accuracy in that epoch and permanently bypass both `maybe_lock_quarantine` (`helpers.rs:54`) and `classify_routing_tier`'s `< 5000 bps` Quarantine rule (`schema.rs:296`).
  *Fix:* Clear `rec.non_punitive_rescore_active = false` whenever a fresh substantive task supersedes `override_indices` (or evaluate the Quarantine floor directly against the live post-rescore rolling window).
- **[HIGH] `W5-LG-02` — Unvalidated `entry.epoch_id` hopping/rollback wipes rolling window and `needs_toolchain_refresh`; epoch registry allows overwrite** (`league/mod.rs:188-195, 272-336`):
  `record_league_entry` never validates `entry.epoch_id` against `self.epochs` or `self.active_epoch_id`, and does not enforce monotonic progression. Switching `epoch_id` to any arbitrary non-empty string (or rolling back to an earlier epoch) hits `rec.epoch_id != entry.epoch_id`, executing `rec.window.clear()`, `rec.override_indices = None`, `rec.non_punitive_rescore_active = false`, and `rec.needs_toolchain_refresh = false`. An AI with 4 failing tasks resets `sample_count` to `0` before the `n >= 5` Quarantine trigger fires and silently drops its `needs_toolchain_refresh` flag. Separately, `rescore_for_epoch` (`league/mod.rs:336`) overwrites `self.epochs` without rejecting duplicate `epoch_id`s carrying different git SHAs or policy digests.
  *Fix:* Register/validate admitted `epoch_id`s against `self.epochs` (rejecting unknown or older epochs), preserve `needs_toolchain_refresh` until a verified refresh resolves it, and reject redefining an existing `epoch_id` with conflicting metadata.
- **[MEDIUM] `W5-LG-03` — `LeagueEntry` accepts bare `is_substantive: bool` without enforcing `is_substantive_task(base_points, stage)` and ignores 7/8 severe violation classes when `is_substantive == false`** (`league/mod.rs:38, 187-206`; `league/schema.rs:268`):
  `schema::is_substantive_task` is never called by `record_league_entry`; a caller setting `is_substantive: true` on trivial tasks can flush `quarantine_window`. Conversely, when `is_substantive == false`, only `SlashViolationClass::FraudSpoofing` records a strike (`league/mod.rs:206`), allowing `ShaderBypass`, `LicensingProvenance`, `EvidenceNeglect`, `BehavioralContract`, `CapabilityUnderutilization`, `EvidenceOmission`, and `PrematureCompletion` on micro-tasks to escape Quarantine tracking.
- **[MEDIUM] `W5-LG-04` — Re-qualification omits `rec.seen_attempt_ids` replay check and `probation_active` never clears** (`league/mod.rs:252, 265`; `league/helpers.rs:61`):
  `attempt_requalification` checks uniqueness only inside the input `tasks` slice (`distinct.insert`), neither rejecting pre-quarantine IDs already in `rec.seen_attempt_ids` nor inserting the 5 requalification IDs into `rec.seen_attempt_ids` (permitting replay across quarantine cycles). Also, `probation_active` is cleared only upon re-quarantine (`helpers.rs:61`), leaving a reformed agent unable to ever re-enter `PremierBuilder`.
- **[MEDIUM] `W5-LG-05` — Taxonomy & tier drift vs. `synth-gamification.n3` and Doc 05 §2–§4** (`league/schema.rs:41, 146, 280-303` vs. `docs/gamification/ontology/synth-gamification.n3:356-364`):
  None of the 7 `LeagueDomain` variants (`GeometryHolo`, `SurfaceLookDev`, `AcousticsKinetics`, `SceneConstituency`, `OntologyKnowledge`, `CodebaseKernel`, `StorytellingH6`) match the canonical ontology IRIs (`DomainQualiaKernel`, `DomainEtalonShaders`, `Domain10DEnvironment`, `DomainResearchOntology`, `DomainLookDevStory`, `DomainOptimisation`, `DomainAdversarialBreaker`), and no `curie()` mapping exists. `RoutingTier` omits `BreakerOnly`; `PremierBuilder` omits the top-quartile `netYieldPer10kTokens` check; `LeagueIndices` renames Doc 05 §3 Indices #3/#4/#5.
- **[MEDIUM] `W5-LG-06` — Overflow-fallback bug in `compute_net_yield_per_10k_tokens` returns `1` instead of `10_000`** (`league/helpers.rs:94-114`):
  At `total_net_pts = u128::MAX - 1` and `total_tokens = u128::MAX`, `checked_mul(10_000)` returns `None`, `q = 0`, `r = u128::MAX - 1`, and line 101 runs `r.saturating_mul(mult)` → `u128::MAX`, producing `main_q = u128::MAX / u128::MAX = 1` instead of exact `10_000` (off by `10,000×`). Reuse the overflow-free binary shift-and-add algorithm from `arena_mechanics/mod.rs:76-105`.
- **[MEDIUM] `W5-DIST-01` — Secret-leakage scanner bypasses in `distillation/mod.rs`** (`distillation/mod.rs:255, 263, 280, 330`):
  1. `has_bearer_or_jwt` (`line 255`) calls `lower.find("bearer ")` only once instead of looping: `"bearer x bearer RealSecretToken1234567890"` bypasses detection.
  2. JWT scanning (`line 263`) splits only on whitespace/`"`/`'`/`,`, missing `token=eyJhbGciOi...`.
  3. `KEYS` (`line 280`) omits `aws_secret_access_key`, `access_key`, `session_token`, and `token`.
  4. Prefix list (`line 330`) checks `"sk-"` but omits `"sk_live_"`, `"sk_test_"`, and `"glpat-"`.
- **[LOW] `W5-DIST-02` — Empty `capability_delta_reasons` and missing `license_cleared` / survival-window fields** (`distillation/mod.rs:25-33, 144`):
  `validate_contrastive_pair` accepts `capability_delta_reasons: vec![]` and does not represent Doc 05 §5.1's `license_cleared: true` / zero-slash / dual-condition survival gates.
- **[LOW] `W5-LG-07` — Minor cleanup & bounds notes** (`league/mod.rs:303`; `league/helpers.rs:51, 105`; `league/schema.rs:213, 285`; `distillation/mod.rs:304, 306`):
  `league/mod.rs:303` uses `.expect("validated key present")` (safe after line 284 `contains_key`, avoidable via `let Some(rec) = ...`). Three strikes lock Quarantine even when `sample_count < 5` (stricter than Rule 12's `n >= 5`, safe and explicitly tested). `rescore_for_epoch` updates `override_indices` while leaving pre-epoch entries in `rec.window` driving `net_yield_per_10k_tokens` and `energy_all_measured`. `pareto_dominates` does not reject axes `> BPS_ONE`. Clippy suggests `den.is_multiple_of(2)` (`league/helpers.rs:105`) and char arrays (`distillation/mod.rs:304, 306`).

---

### 3.2 `GAM-WP13` — `crates/synth-gamification/src/arena_mechanics/**` (**ACCEPT**)

**Verified Passing Checks:**
- Sealed-bid bounds strictly enforce `[par / 10, par * 2]` (min `1`), Rules `18a` (`-40`, escrow forfeited) and `18b` (`-75`, not forfeited) trigger strictly at `> 2x bid`, `2.5x` circuit breaker flag fires accurately, joint 50/50 Brier + symmetric token proper scoring uses overflow-free `ratio_bps_round_bankers_u128`, and `NaturalPerson` receives `0` violations, `0` penalty, and `escrow_forfeited: false` (`arena_mechanics/mod.rs:170-265`).
- `apply_weight_class_komi` grants `0 bps` handicap when `zero_egress_verified == false`, defeating cloud-proxy spoofing (`arena_mechanics/glicko.rs:137-143`).
- `update_glicko_pair` enforces `scheduler_assigned == true`, rejects `NaturalPerson`, self-play, same-provider, same-model-family (trimmed, case-insensitive), and identical `base_weights_digest`, and dampens provisional opponents (`RD > 80`) (`arena_mechanics/glicko.rs:199-344`).
- `verify_reveal` uses domain-separated length-prefixed SHA-256 and non-short-circuiting `constant_time_eq_bytes` with `std::hint::black_box`, rejecting `NaturalPerson` (`arena_mechanics/mod.rs:60-68, 300-354`).
- Deterministic 7-card Stress Deck matches Doc 12 §2.10 IDs verbatim; `OptimisationPushAttempt` enforces `1..=3`, rejects `NaturalPerson`, charges `100%` of push tokens, and forfeits rollback on bypass/licensing violation (`arena_mechanics/prosperity.rs:35-156`).
- `CommonsNeighborhoodSet` Rule P4 requires `total >= 3 && verified == total` with trimmed deduplication; `CommonsPoolDelegationRecord` enforces `check_point_unit_firewall` (all 4 non-point tags rejected), non-`NaturalPerson`, zero net minting, monotonic clock, and 30-day (`2_592_000 s`) same-origin exclusion (`arena_mechanics/prosperity.rs:186-304`).

**Findings (0 Critical, 0 High — Non-Blocking Hardening Follow-Ups):**
- **[MEDIUM] `W5-AM-01` — Overflow panic in `circuit_breaker_tokens_for_bid` on valid `u128` boundary input** (`arena_mechanics/mod.rs:110-126`):
  Because `u128::MAX % 5 == 0`, setting `par_tokens = bid = (u128::MAX / 5) * 2 + 1` passes `par_tokens.checked_mul(2)` and range validation, fails `bid.checked_mul(5)`, sets `base = Some(u128::MAX)`, and panics at line 123 on `((base + 2) & 1) == 1` (wraps silently in release). Replace with `(base & 1) == 1`.
- **[MEDIUM] `W5-AM-02` — Fail-open omission of `beneficiary_weights_digest` bypasses 30-day `baseWeightsDigest` exclusion** (`arena_mechanics/prosperity.rs:292-295`):
  When `elapsed < COMMONS_POOL_EXCLUSION_SECS` and `source_weights_digest` is `Some(w)`, passing `beneficiary_weights_digest: None` under a fresh `beneficiary_orchestrator_did` causes `same_weights` to evaluate `false`. Require `beneficiary_weights_digest` (fail closed) when `source_weights_digest.is_some()` inside the 30-day exclusion window.
- **[MEDIUM] `W5-AM-03` — Case-sensitive member deduplication in Rule P4 `evaluate_neighborhood_members`** (`arena_mechanics/prosperity.rs:186-214`):
  Unlike `glicko.rs:315,320,325` and `prosperity.rs:291` (which normalize ASCII case), `member_set.insert(trimmed.to_owned())` treats `"Agent-A"`, `"agent-a"`, and `"AGENT-A"` as 3 distinct members, partially bypassing Sybil resistance.
- **[MEDIUM] `W5-AM-04` — Weak minimum nonce length in `compute_commit_sha256`** (`arena_mechanics/mod.rs:300-305`):
  Accepts 1-character `nonce_hex` (e.g., `"0"`, 4 bits of entropy), weakening the hiding property of commit-reveal against pre-reveal payload brute-forcing. Recommend enforcing `>= 32` lowercase hex chars (128 bits).
- **[LOW] `W5-AM-05` — Floor division on `min_allowed_tokens`** (`arena_mechanics/mod.rs:210`): `par_tokens / 10` permits `1` when `par_tokens == 15` (`0.067x` vs `>= 0.1x`); consider `par_tokens.div_ceil(10)`.
- **[LOW] `W5-AM-06` — Unbound caller trust booleans** (`arena_mechanics/mod.rs:192, 251`; `arena_mechanics/glicko.rs:137`): `steward_directed_revision` and `zero_egress_verified` are bare booleans; host wiring (`GAM-WP11`) must bind QECP-87 `HumanAttestation` and OS/network zero-egress attestation digests before passing `true`.
- **[LOW] `W5-AM-07` — `WeightClass` naming drift & volatility model** (`arena_mechanics/glicko.rs:63, 281`): `Desktop16GiB`/`Workstation64GiB`/`FrontierCluster` differ from Doc 12 §2.5 (`Desktop8GiB`/`Workstation24GiB`/`CloudUnlimited`); volatility update uses bounded step adjustment (`+40/-10 bps`) rather than full Glicko-2 Illinois root-finding (zero-float deterministic tradeoff).
- **[LOW] `W5-AM-08` — Unchecked input `rating_pts` & standalone `glicko_g_bps(u64::MAX)` overflow** (`arena_mechanics/glicko.rs:168, 199`): `validate_participant` validates `rd_pts` (`30..=350`) and `volatility_bps` (`<= 10_000`) but does not reject out-of-range `rating_pts` (output is clamped to `[100, 4000]`). Calling public `glicko_g_bps` directly with `rd_pts > 10^15` overflows `rd * rd * G_FACTOR_E12` (unreachable via `update_glicko_pair`).
- **[LOW] `W5-AM-09` — `NaturalPerson` return asymmetry & minor clippy lint** (`arena_mechanics/mod.rs:101, 249`): `evaluate_sealed_bid` returns `Ok(...)` with zero penalties for `NaturalPerson`, whereas `verify_reveal`, `evaluate_optimisation_push`, and `SealedBidOfferShape` reject `NaturalPerson` explicitly (safe immunity either way). Clippy suggests `den.is_multiple_of(2)` at `arena_mechanics/mod.rs:101`.

---

### 3.3 `GAM-WP20` — `crates/synth-gamification/src/logic_analysis/**` (**REJECT**)

**Verified Passing Checks:**
- `TARGET-BAND-MICRO-CUBE` fixture (`tests/fixtures/adversarial_vectors.json`) matches canonical `TierLHero` bounds verbatim; degenerate `1`-triangle / `12`-byte micro-cube scores `0 bps` (`BelowHardMin`), triggers `Rule 24a` + `OptimisationBudget` for AI, and returns empty violations for `NaturalPerson` (`logic_analysis/fuzzy.rs:111-154, 224-295`).
- `AnalyticHoloProxy` polygon-floor waiver rejects missing/invalid `HOLO` v2 envelopes (`holo_v2_present == false`, `k < 4`, curvature `< 8500`, `raymarch_max_steps >= 32`); `payload_bytes` is never waived (`logic_analysis/fuzzy.rs:37-42, 302-325`).
- Jøsang Subjective Logic validates `b + d + u == 10_000` and `base_rate_bps <= 10_000`, handles vacuous identity and dogmatic limits cleanly, and `fuse_opinions_cumulative` is mathematically symmetric/commutative and preserves exact `sum == 10_000` via residual reconciliation (`logic_analysis/subjective.rs:1-199`).
- `SmtContractProof::validate` fails closed on empty ID, malformed digest, or `smt_contract_satisfiable == false` with unsat core output (`logic_analysis/engines.rs:13-47`).
- LTL/CTL `Rule 24b` applies `BehavioralContract` strictly to `ModelProcessAgent`, zero violations for `NaturalPerson` (`logic_analysis/engines.rs:70-100`).
- Belnap lattice join is non-explosive (`True ⊔ False = Both`, `requires_human_review = true`, `has_paraconsistent_conflict = true`); ATMS collapses subsumed nogoods cleanly; VAF handles blocking defeat and ties; ASP rejects required∩forbidden contradictions; Deontic rejects indefeasible waivers; STIT enforces UDHR Art. 27(2) moral authorship separation (`logic_analysis/engines.rs`, `logic_analysis/engines_ext.rs`).
- NSGA-III dominance is gate-aware: passing candidate strictly dominates failing `[10_000, 10_000, 10_000]` candidate (`logic_analysis/engines_ext.rs:183-262`).

**Findings:**
- **[HIGH] `W5-LA-01` — `representation_mode` mismatch allows `PolygonalMesh` to bypass `TargetBandFuzzy` via `AnalyticHoloProxy` band spoof** (`logic_analysis/mod.rs:101-128`; `logic_analysis/fuzzy.rs:302-325`):
  `evaluate_logic_analysis` checks `holo_proxy_envelope` against `input.representation_mode` (`lines 101-121`), then invokes `evaluate_fuzzy_band_with_mode(band, *val, input.holo_proxy_envelope.as_ref())` (`line 128`), which waives polygon-floor metrics whenever **`band.representation_mode`** is `AnalyticHoloProxy` (`fuzzy.rs:309`) without verifying `band.representation_mode == input.representation_mode`. If `input.representation_mode == PolygonalMesh` with a parent/sibling `HoloProxyEnvelope`, a `1`-triangle mesh supplying a band tagged `AnalyticHoloProxy` receives `membership_bps: 10_000`, `zone: WaivedHoloProxy`, and `all_checks_passed: true` (`violations: []`).
  *Fix:* Reject (or override) any band in `evaluate_logic_analysis` where `band.representation_mode != input.representation_mode` fail-closed with `GamError::Invariant`.
- **[MEDIUM] `W5-LA-02` — Unbounded `Nsga3ParetoPoint::objectives_bps` and `fidelity_bps`** (`logic_analysis/engines_ext.rs:183-262`; `logic_analysis/fuzzy.rs:334-350`):
  Neither `Nsga3ParetoPoint::dominates` nor `compute_pareto_frontier` checks `objective <= BPS_ONE`; a candidate claiming `u64::MAX` dominates every valid `<= 10_000 bps` point. `evaluate_pareto_ratio_efficiency` similarly omits checking `fidelity_bps <= BPS_ONE`.
- **[MEDIUM] `W5-LA-03` — Empty/whitespace `waived_by_exception_id` waives failed defeasible deontic norms** (`logic_analysis/engines_ext.rs:95, 102`):
  `evaluate_deontic_gates` checks `g.waived_by_exception_id.is_some()` rather than requiring a non-empty trimmed exception ID, allowing `Some("")` or `Some("   ")` to convert a failed norm into `waived_norm_ids` with `all_satisfied == true`.
- **[MEDIUM] `W5-LA-04` — Unambiguous `BelnapTruthValue::False` leaves `all_checks_passed == true`** (`logic_analysis/mod.rs:165`):
  Only `belnap_summary.has_paraconsistent_conflict` (`Both`) flips `all_passed = false`; an unambiguous `False` evidence merge reports `merged: False`, `requires_human_review: false`, and `all_checks_passed: true`. Confirm intent or fail `all_checks_passed` on `BelnapTruthValue::False`.
- **[LOW] `W5-LA-05` — Boundary & spec-nuance notes** (`logic_analysis/fuzzy.rs:37, 234`; `logic_analysis/engines.rs:85, 184`; `logic_analysis/engines_ext.rs:288`; `logic_analysis/mod.rs:217`; `logic_analysis/subjective.rs:185`; `logic_analysis/tests.rs:295`):
  1. `HoloProxyEnvelope::is_valid()` allows `raymarch_max_steps == 0` (`0 < 32`, consistent with SHACL Shape 5).
  2. Zero-width ramps `[x, x, y, y]` return `10_000 bps` at `val == hard_min` / `val == hard_max` instead of Doc 16 §1.2's `<= hard_min || >= hard_max -> 0 bps`.
  3. `ConformalIntervalBps::validate_and_evaluate` omits `observed_bps <= BPS_ONE`, and `evaluate_logic_analysis` ignores `!c.in_interval` (checking only `gev_tail_within_limit`).
  4. `evaluate_temporal_checks` gates Rule `24b` on `is_mandatory` (matching the comment at `synth-scoring-rules.n3:894`, though the N3 antecedent omits `?check synthg:isMandatory true`).
  5. `compute_atms_minimal_causes` yields `minimal_root_cause_count == 0` when a contradiction carries an empty assumption set (`minimal_nogoods == [{}]`).
  6. Sequential integer rounding in `fuse_many_opinions_cumulative` across 3+ opinions can vary by `±1–2 bps` depending on order (pairwise fusion is strictly commutative).
  7. Clippy flags `bool_comparison` in `logic_analysis/tests.rs:295`.

---

## 4. Test & Clippy Verification Results (Sequential)

Executed with `$env:CARGO_TARGET_DIR = "C:\github\synth\target-gamification"`:

| Command | Result | Details |
| :--- | :---: | :--- |
| `cargo test -p synth-gamification league` | **PASS** (exit `0`) | `14 passed; 0 failed; 0 ignored; 213 filtered out` (`8` `league::tests::*` + `6` cross-module substring hits) |
| `cargo test -p synth-gamification distillation` | **PASS** (exit `0`) | `5 passed; 0 failed; 0 ignored; 222 filtered out` |
| `cargo test -p synth-gamification arena_mechanics` | **PASS** (exit `0`) | `8 passed; 0 failed; 0 ignored; 221 filtered out` |
| `cargo test -p synth-gamification logic_analysis` | **PASS** (exit `0`) | `7 passed; 0 failed; 0 ignored; 230 filtered out` |
| `cargo clippy -p synth-gamification --all-targets` | **PASS** (exit `0`) | 12 lib / 26 test crate-wide warnings; 5 in Wave 5 files (`arena_mechanics/mod.rs:101`, `distillation/mod.rs:304,306`, `league/helpers.rs:105`, `logic_analysis/tests.rs:295`) |

*Transient concurrent build notes observed (outside Wave 5 scope, resolved on final runs):* an initial `cargo test` run failed with `E0583` before Wave 6 `GAM-WP21` added `evidence_grounding/mod.rs`, and intermediate `logic_analysis` runs hit concurrent Wave 4 remediation errors in `escrow/tests.rs` (`E0425`), `scorecard/tests.rs` (`E0063`), and `scorecard/tests_regressions.rs` (`E0599`) before all settled and `logic_analysis` passed cleanly (`7/7`).

---

## 5. Required Remediation Before Re-Audit

1. **`GAM-WP10`:**
   - Clear `rec.non_punitive_rescore_active` when new substantive tasks overwrite `override_indices` (**High `W5-LG-01`**).
   - Validate `entry.epoch_id` against registered epochs monotonically, preserve `needs_toolchain_refresh` across unverified epoch changes, and reject overwriting an existing `epoch_id` with conflicting metadata (**High `W5-LG-02`**).
   - Address `W5-LG-03` (derive/check `is_substantive_task` & track all 8 severe classes on micro-tasks), `W5-LG-04` (`seen_attempt_ids` replay guard on requalification & probation graduation path), `W5-LG-05` (align `LeagueDomain` CURIEs & `BreakerOnly`), `W5-LG-06` (overflow-free `compute_net_yield_per_10k_tokens`), and `W5-DIST-01` (multi-`bearer `, `token=eyJ...`, `aws_secret_access_key`/`access_key`/`token`, `sk_live_`/`sk_test_`/`glpat-`).
2. **`GAM-WP20`:**
   - Enforce `band.representation_mode == input.representation_mode` inside `evaluate_logic_analysis` (**High `W5-LA-01`**).
   - Address `W5-LA-02` (`<= BPS_ONE` on `Nsga3ParetoPoint` and `fidelity_bps`), `W5-LA-03` (reject blank `waived_by_exception_id`), and confirm/fix `W5-LA-04` (Belnap `False` handling in `all_checks_passed`).
3. **`GAM-WP13` (already ACCEPT — recommended follow-up hardening):**
   - Replace `(base + 2) & 1` with `base & 1` (`W5-AM-01`), fail closed when `beneficiary_weights_digest` is omitted inside the 30-day exclusion window (`W5-AM-02`), case-fold `evaluate_neighborhood_members` (`W5-AM-03`), and enforce minimum entropy on `nonce_hex` (`W5-AM-04`).

VERDICT: REJECT


---

## Round 2 Re-Audit (GAM-WP10 & GAM-WP20 Fixes)

**Scope:** Re-verification of remediation fixes for `GAM-WP10` (`crates/synth-gamification/src/{league/**,distillation/**}`) and `GAM-WP20` (`crates/synth-gamification/src/logic_analysis/**`) — 14 Rust source files (read-only audit; zero production code or fixture edits). `GAM-WP13` (`arena_mechanics/**`) was accepted in Round 1 and not re-opened.  
**Target Directory:** `C:\github\synth\target-gamification`  
**Date:** 2027-01-02

### 1. Per-Packet Round 2 Verdicts

| Packet | Owned Paths | Round 1 | Round 2 Verdict | Critical | High | Open Medium (Carryover) | Low |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`GAM-WP10`** | `crates/synth-gamification/src/{league/**,distillation/**}` | REJECT | **ACCEPT** | 0 | 0 | 3 (`W5-LG-03`, `W5-LG-04`, `W5-LG-05`) | 3 (`W5-DIST-02`, `W5-DIST-03`, `W5-LG-08`) |
| **`GAM-WP20`** | `crates/synth-gamification/src/logic_analysis/**` | REJECT | **ACCEPT** | 0 | 0 | 1 (`W5-LA-02`) | 2 (`W5-LA-05`, clippy test lints) |
| **Gate Total (R2)** | 14 Rust files | REJECT | **ACCEPT** | **0** | **0** | **4** | **5** |

### 2. Targeted Fix Verification

| Finding ID | Prior Sev. | Status | Evidence & Adversarial Probe Result |
| :--- | :---: | :---: | :--- |
| **`W5-LG-01`** | High | **RESOLVED** | `league/mod.rs:212` clears `rec.non_punitive_rescore_active = false` alongside `rec.override_indices = None` on every substantive entry while preserving `rec.needs_toolchain_refresh`. `league/helpers.rs:48-81` checks both `overall_below_floor` and `epoch_below_floor` (`epoch_samples >= 5 && epoch_first_pass_bps < 5_000`), locking Quarantine even when diluted by 10 prior-epoch `9_200 bps` tasks. Non-substantive entries leave the flag and `override_indices` intact while still striking `FraudSpoofing`. |
| **`W5-LG-02`** | High | **RESOLVED** | `league/mod.rs:159-184` rejects any `entry.epoch_id != active_epoch_id` before mutating or creating `self.records`, preventing unapproved epoch hopping, rollbacks, and phantom record creation. `league/mod.rs:206-215` preserves `rec.window`, `rec.quarantine_window`, and `rec.needs_toolchain_refresh` across approved epoch transitions (recording snapshots into `historical_snapshots`). `league/mod.rs:288-319` rejects duplicate/existing `epoch_id`s across `self.epochs`, `self.active_epoch_id`, `r.epoch_id`, and `r.historical_snapshots`, and rejects backward `opened_at_unix_secs`. |
| **`W5-LG-06`** | Medium | **RESOLVED** | `league/helpers.rs:108-151` replaces `r.saturating_mul(mult)` with an overflow-free 14-bit binary shift-and-add loop (`BPS_ONE < 2^14`, `0 <= rem < den`, exact `den.is_multiple_of(2)` banker's rounding). Verified mathematically overflow-free and tested at `(u128::MAX - 1, u128::MAX) == 10_000`, `(u128::MAX, u128::MAX) == 10_000`, and `(u128::MAX, 1) == u128::MAX`. |
| **`W5-DIST-01`** | Medium | **RESOLVED** | `distillation/mod.rs:253-388`: `has_bearer_or_jwt` loops across all `"bearer "` matches (catching `"bearer x bearer RealSecretToken1234567890"`) and splits JWT candidates on `=`, `?`, `&`, `:`, `;`, brackets, quotes, and whitespace (catching `callback?token=eyJ...`); `KEYS` includes `aws_secret_access_key`, `access_key`, `session_token`, and `token` (with non-alphanumeric/non-underscore boundary guard avoiding `max_token:` false positives); prefix list includes `sk_live_`, `sk_test_`, and `glpat-`. Errors emit only static category strings with zero secret echoing. |
| **`W5-LA-01`** | High | **RESOLVED** | `logic_analysis/mod.rs:126-133` rejects any fuzzy band where `band.representation_mode != input.representation_mode` fail-closed with `Err(GamError::Invariant(_))` for both `ModelProcessAgent` and `NaturalPerson`, closing the `PolygonalMesh` + `AnalyticHoloProxy` band spoof (plus reverse and `HybridHoloMesh` mismatches). Matched `PolygonalMesh` continues to refuse waiver even with a valid `HoloProxyEnvelope`; matched `AnalyticHoloProxy` with valid `HOLO` v2 still waives polygon-floor metrics only. |
| **`W5-LA-03`** | Medium | **RESOLVED** | `logic_analysis/engines_ext.rs:94-101` rejects any `waived_by_exception_id` where `id.trim().is_empty()` with `Err(GamError::Invariant(_))` across all `(satisfied, indefeasible)` combinations (including `""`, `"   \t\n"`, and Unicode whitespace). Non-blank defeasible waivers remain accepted; indefeasible waivers remain rejected. |
| **`W5-LA-04`** | Medium | **RESOLVED** | `logic_analysis/mod.rs:171-175` sets `all_passed = false` when either `belnap_summary.has_paraconsistent_conflict` (`Both`) or `belnap_summary.merged == BelnapTruthValue::False` (covering `[False]` and `[False, Unknown]`), while preserving `requires_human_review = false` for unambiguous `False`, `true` for `Both`/`Unknown`, and zero violations for `NaturalPerson`. |

### 3. Static Hygiene Matrix (14 Re-Audited Files)

All 14 files pass `< 500` lines, CC BY-NC-ND 4.0 copyright headers, zero `f32`/`f64`, zero banned vocabulary, zero `unsafe`, zero `unwrap`/`expect`/`panic!` in non-test files (Round 1's `.expect` at old `league/mod.rs:303` was replaced with `let Some(rec) = ... else { return Err(...) }`), and zero stale flat stubs.

| File (relative to `crates/synth-gamification/src/`) | Lines (`< 500`) | CC BY-NC-ND 4.0 | `f32`/`f64` | Banned Vocab | `unsafe` | `unwrap`/`expect`/`panic!` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `distillation/mod.rs` | 393 (OK) | PASS | 0 | 0 | 0 | 0 |
| `distillation/tests.rs` | 199 (OK) | PASS | 0 | 0 | 0 | *(test file)* |
| `league/helpers.rs` | 254 (OK) | PASS | 0 | 0 | 0 | 0 |
| `league/mod.rs` | 409 (OK) | PASS | 0 | 0 | 0 | 0 |
| `league/schema.rs` | 342 (OK) | PASS | 0 | 0 | 0 | 0 |
| `league/tests.rs` | 447 (OK) | PASS | 0 | 0 | 0 | *(test file)* |
| `league/tests_regressions.rs` | 326 (OK) | PASS | 0 | 0 | 0 | *(test file)* |
| `logic_analysis/engines.rs` | 298 (OK) | PASS | 0 | 0 | 0 | 0 |
| `logic_analysis/engines_ext.rs` | 325 (OK) | PASS | 0 | 0 | 0 | 0 |
| `logic_analysis/fuzzy.rs` | 350 (OK) | PASS | 0 | 0 | 0 | 0 |
| `logic_analysis/mod.rs` | 261 (OK) | PASS | 0 | 0 | 0 | 0 |
| `logic_analysis/subjective.rs` | 199 (OK) | PASS | 0 | 0 | 0 | 0 |
| `logic_analysis/tests.rs` | 419 (OK) | PASS | 0 | 0 | 0 | *(test file)* |
| `logic_analysis/tests_regressions.rs` | 198 (OK) | PASS | 0 | 0 | 0 | *(test file)* |

*Human-protection & unit-firewall spot-check:* `ActorKind::NaturalPerson` remains unconditionally rejected with `GamError::HumanProtectionViolation` in `league/mod.rs` (`record_league_entry`, `attempt_requalification`, per-task requalification), receives zero violations in `logic_analysis/mod.rs:235-237` and `logic_analysis/fuzzy.rs`, and retains UDHR Art. 27(2) moral authorship separation in `logic_analysis/engines_ext.rs:155-166`. No `oc:` unit-conflation bypass exists in any re-audited module.

### 4. Non-Blocking Carryover & Minor Notes

- **Carryover Medium (unchanged from Round 1, non-blocking for R2 gate):** `W5-LG-03` (`is_substantive_task` not yet enforced inside `record_league_entry` & non-substantive micro-tasks only strike on `FraudSpoofing`), `W5-LG-04` (`seen_attempt_ids` replay check on requalification & `probation_active` graduation), `W5-LG-05` (`LeagueDomain` / `RoutingTier` alignment with `synth-gamification.n3`), `W5-LA-02` (`<= BPS_ONE` upper bound on `Nsga3ParetoPoint::objectives_bps` and `evaluate_pareto_ratio_efficiency` `fidelity_bps`).
- **Low / Cleanup:**
  - `W5-DIST-02` & `W5-LA-05`: unchanged from Round 1.
  - `W5-DIST-03` (new, Low): `distillation/mod.rs:206-226, 272-279` — `is_tok_char` omits `.` (rare short-prefix dotted `glpat-<short>.01.<rest>` tokens), and JWT splitting omits `/`, `|`, `#` when not preceded by `token=`.
  - `W5-LG-08` (new, Low): `league/mod.rs:306-318` uses `<` rather than `<=` on `opened_at_unix_secs` (permits same-second sequential epochs while still blocking overwrite and timestamp rollback).
  - Test-only clippy lints: `logic_analysis/tests.rs:295` (`bool_comparison`) and `logic_analysis/tests_regressions.rs:145` (`clone_on_ref_ptr`/unnecessary `clone` before `std::slice::from_ref`). Zero clippy warnings in any non-test file across `league/`, `distillation/`, and `logic_analysis/` (Round 1 warnings in `league/helpers.rs:105` and `distillation/mod.rs:304,306` are resolved).

### 5. Sequential Test & Clippy Verification Results

Executed sequentially with `$env:CARGO_TARGET_DIR = "C:\github\synth\target-gamification"`:

| Command | Exit | Details |
| :--- | :---: | :--- |
| `cargo test -p synth-gamification league` | `0` | `19 passed; 0 failed; 0 ignored; 245 filtered out` (`9` `league::tests::*`, `4` `league::tests_regressions::*`, `6` cross-module substring hits) |
| `cargo test -p synth-gamification distillation` | `0` | `6 passed; 0 failed; 0 ignored; 258 filtered out` (`5` `distillation::tests::*`, `1` `w5_dist_01`) |
| `cargo test -p synth-gamification logic_analysis` | `0` | `10 passed; 0 failed; 0 ignored; 254 filtered out` (`7` `logic_analysis::tests::*`, `3` `logic_analysis::tests_regressions::*`) |
| `cargo clippy -p synth-gamification --all-targets --message-format=short` | `0` | `0` errors; `0` warnings in production code under `league/`, `distillation/`, `logic_analysis/` (`2` test-only style warnings noted above) |

All three Round 1 High defects (`W5-LG-01`, `W5-LG-02`, `W5-LA-01`) and all four targeted Medium defects (`W5-LG-06`, `W5-DIST-01`, `W5-LA-03`, `W5-LA-04`) are verified resolved with regression coverage, zero new regressions, and full hygiene compliance.

VERDICT: ACCEPT
