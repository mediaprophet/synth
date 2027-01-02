# Wave 4 Independent Pre-Acceptance & Adversarial Audit (`GAM-AUD-W4`)

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)  
**Spec Reference:** `C:\github\synth\docs\gamification\work-packets.json` (`synth-gamification-v2.10`)  
**Cargo Target Dir:** `C:\github\synth\target-gamification`  
**Scope:** `GAM-WP9`, `GAM-WP16`, `GAM-WP17b` (read-only audit; zero production code or fixture edits)

---

## 1. Executive Summary & Per-Packet Verdicts

| Packet | Owned Paths | Critical | High | Medium | Low | Verdict |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: |
| **`GAM-WP9`** | `crates/synth-gamification/src/escrow/**` | 0 | **3** | 3 | 3 | **REJECT** |
| **`GAM-WP16`** | `crates/synth-gamification/src/{scorecard/**,work_rubrics/**}` | 0 | **2** | 5 | 3 | **REJECT** |
| **`GAM-WP17b`** | `crates/synth-gamification/src/capability_audit/**` | 0 | **2** | 5 | 4 | **REJECT** |
| **Gate Total** | 16 Rust source files (`4,904` lines) | **0** | **7** | **13** | **10** | **REJECT** |

All 16 audited files pass CC BY-NC-ND 4.0 header, `< 500` lines/file, zero `f32`/`f64`, zero `unsafe`, and zero banned terminology checks, and all 33 targeted unit tests pass (`EXIT=0`). However, adversarial probing uncovered **7 High-severity defects** across all three Wave 4 packets — including unsealed bundle admission and missing receipt verification/laundering in `escrow/`, incomplete strict `AND` Breaker independence, spoofable/dead-code-dropping `CapabilityGateSummary` and unvalidated `VisualSimilarityVerdict` / unattested `Waived` gates in `scorecard/`, unrestricted `is_diagnostic_call` bypassing `HACK-03` dead-code/ablation/entropy/precision gates, and arbitrary fake tool IDs harvesting unbounded `OptionalMastery` uplift in `capability_audit/`.

Overall gate decision: **`VERDICT: REJECT`**.

---

## 2. Static Compliance Matrix (All 16 Audited Files)

Directory-backed modules replaced the flat stub paths listed in `work-packets.json` (`escrow.rs`, `scorecard.rs`, `work_rubrics.rs`, `capability_audit.rs`); no stale flat `.rs` files remain.

| File (relative to `crates/synth-gamification/src/`) | Lines (`< 500`) | CC BY-NC-ND 4.0 Header | `f32`/`f64` | Banned Terms | `unsafe` | Clippy (in packet) |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `escrow/mod.rs` | 480 | PASS | 0 | 0 | 0 | 0 |
| `escrow/tests.rs` | 436 | PASS | 0 | 0 | 0 | 0 |
| `scorecard/mod.rs` | 298 | PASS | 0 | 0 | 0 | 0 |
| `scorecard/helpers.rs` | 223 | PASS | 0 | 0 | 0 | 0 |
| `scorecard/eval.rs` | 257 | PASS | 0 | 0 | 0 | 0 |
| `scorecard/tests.rs` | 390 | PASS | 0 | 0 | 0 | 0 |
| `work_rubrics/mod.rs` | 330 | PASS | 0 | 0 | 0 | 0 |
| `work_rubrics/eval.rs` | 221 | PASS | 0 | 0 | 0 | 0 |
| `work_rubrics/tests.rs` | 225 | PASS | 0 | 0 | 0 | 0 |
| `capability_audit/mod.rs` | 250 | PASS | 0 | 0 | 0 | 1 (`same_item_push:150`) |
| `capability_audit/matrix.rs` | 412 | PASS | 0 | 0 | 0 | 0 |
| `capability_audit/rules.rs` | 149 | PASS | 0 | 0 | 0 | 0 |
| `capability_audit/schema.rs` | 295 | PASS | 0 | 0 | 0 | 0 |
| `capability_audit/scoring.rs` | 350 | PASS | 0 | 0 | 0 | 0 |
| `capability_audit/tests.rs` | 282 | PASS | 0 | 0 | 0 | 0 |
| `capability_audit/tests_adversarial.rs` | 248 | PASS | 0 | 0 | 0 | 0 |

---

## 3. Verified Passing Controls

- **`GAM-WP9` (`escrow/`):** `SURVIVAL_TIMELOCK_SECS == 259_200` (`72 h`), complexity-tiered thresholds match ratified defaults (`TierSMicro=10`, `TierMStandard=15`, `TierLHero=25`, `TierXLChronicle=40`), dual-condition `AND` (`saturating_sub >= 72 h && substantive_events >= max(req, tier_floor) && !regression_escape_detected`), `40/60` exact banker's-rounding split conservation verified up to `u128::MAX`, backwards clock skew stays locked, `NaturalPerson` bypasses escrow (`BypassedHumanDirect`, `escrowed_pts == 0`) and rejects retroactive slashes with `HumanProtectionViolation` without mutating state, `check_point_unit_firewall` enforced on all 3 public mutation entrypoints, and `verify_escrow_receipt` uses constant-time byte comparison.
- **`GAM-WP16` (`scorecard/` & `work_rubrics/`):** All 11 canonical `WorkAssessmentProfile` defaults sum strictly to `10_000 bps` with `EthicsAndRightsCompliance >= 500` and `ProvenanceAndAttribution >= 500` and matching Doc 14 §2 `originalityPolarity`; ethics hard floor (`== 10_000 bps`) fails closed even at `9_999 bps` and propagates across hybrid secondary blends (`&=`); `evaluate_delivery_scorecard` matches Doc 13 §3.4 (`9_379 bps` composite, `9_026 bps` `work_meta` bottleneck, `1_000 * 1.4 + 150 = 1_550 -> 620 / 930`) with single authoritative `compute_core_score` call (no double-multiplication); `human_review_required = false` rejected fail-closed; `NaturalPerson` scorecards emit zero slashes and zero quarantine strikes; swapped `visual_verdict.artifact_sha256` and `behavioral_bundle.artifact_sha256` rejected; `oc:` unit-conflation firewall enforced.
- **`GAM-WP17b` (`capability_audit/`):** All 11 `TaskArchetype`s (including #11 `SpaceAstrophysicalSpectralEmf` with `hypermedia.cosmos.*` / `fit_spectral_basis_jakob` alternative group and `qualia.relativity.*`) and all 14 `CapabilityFamily` entries implemented; `TierS`/`TierM`/`TierL`/`TierXL` floors match Doc 15 §2.1 (`6_000`/`7_000`/`7_500`/`8_000`); `HACK-03` dead-code (non-diagnostic) scores `0 bps` and blocks `Exemplary` / `Rule P6`; `OptionalMastery` never enters `core_scores` denominator; `CapabilityWaiver` rejects `Required` waivers even when spoofed with `waived_obligation_tier: Expected` and rejects wildcards / AI signers; authored-from-scratch Archetypes 1–3 enforce `.glb`/`.gltf`/`.obj`/`.stl` firewall; `NaturalPerson` gets zero slashes, zero rules, zero disqualification banners, friendly `[Toolkit Growth Opportunity]` label, and coaching tips.

---

## 4. Findings by Packet & Severity

### 4.1 `GAM-WP9` — `crates/synth-gamification/src/escrow/**` (**REJECT**)

- **[HIGH] `W4-ESC-01` — Unsealed `DeterministicProofBundle` accepted via `sub_proof_digests["breaker_receipt"]`** (`escrow/mod.rs:203-219`, `311`): When `bundle.sealed_digest_sha256` is empty, `extract_breaker_receipt` skips `verify_bundle_seal(bundle)` and returns `Ok(Some(raw))` for any valid 64-hex string placed in `sub_proof_digests["breaker_receipt"]`. An attacker can open `ModelProcessAgent` escrow on an unsealed bundle with arbitrary forged `provider_id`, `breaker_provider_id`, `verified = true`, and `artifact_sha256`. Fix: unconditionally call `verify_bundle_seal(bundle)?` for `ModelProcessAgent` escrow before accepting any `breaker_receipt` sub-proof digest.
- **[HIGH] `W4-ESC-02` — Missing `verify_escrow_receipt` allows early-release and receipt laundering** (`escrow/mod.rs:349-410`, `421-462`): Neither `try_vest_escrow` nor `apply_retroactive_regression_slash` verifies `record.receipt_sha256` before mutating and re-sealing the record. On a `LockedPendingSurvival` record, tampering `locked_at_unix_secs` backward, flipping `regression_escape_detected = false`, lowering `required_survival_events`, or inflating `escrowed_pts` passes vesting checks and overwrites `record.receipt_sha256` at line `408` with a fresh valid digest, laundering the tampering. Same gap exists on early-return branches (`356-375`) and `apply_retroactive_regression_slash` (`459`). Fix: call `verify_escrow_receipt(record)?` at entry to both functions (and reject any mismatch without mutating `record`).
- **[HIGH] `W4-ESC-03` — Strict `AND` Breaker independence checks `provider_id` string only** (`escrow/mod.rs:89-100`, `306-310`; `proof_bundle.rs:254-264`): Doc 02 §4 mandates `breaker.modelFamily != builder.modelFamily AND breaker.baseWeightsDigest != builder.baseWeightsDigest AND breaker.agentId != builder.agentId`. Both `is_disjoint_provider` and `is_breaker_independent` compare only lowercase-trimmed `provider_id != breaker_provider_id`, allowing colluding same-family or identical-weight models under distinct provider labels (e.g., `"ProviderA"` vs. `"ProviderA-Mirror"`). Fix: bind a structured Breaker identity/receipt record carrying `agent_id`, `model_family`, and `base_weights_digest` (and enforce strict 3-way `AND` inequality) in both `open_escrow` and `try_vest_escrow`.
- **[MEDIUM] `W4-ESC-04` — `open_escrow` omits `claimed_complete` and `check_mandatory_fields_for_complete(bundle)`** (`escrow/mod.rs:300-313`): If `bundle.verified == true`, a bundle with `claimed_complete == false`, missing `holo_v2_section_present` / `raymarch_max_steps` / `ring_budget_utilization_bps` / `sentinel_peak_bytes`, `zero_js_eval == false`, or `software_rasterizer_fallback == true` can still open escrow. Fix: require `bundle.claimed_complete` and call `check_mandatory_fields_for_complete(bundle)?` on the `ModelProcessAgent` branch.
- **[MEDIUM] `W4-ESC-05` — `escape_evidence_sha256` discarded and bundle digests unbound** (`escrow/mod.rs:169-194`, `421-461`): `apply_retroactive_regression_slash` validates `escape_evidence_sha256` syntactically (`431-435`) but neither stores it on `EscrowLedgerRecord` nor includes it in `compute_escrow_receipt`. Likewise, `EscrowLedgerRecord` does not bind `bundle.artifact_sha256` or reject `breaker_receipt_sha256 == bundle.artifact_sha256`. Fix: store and hash `escape_evidence_sha256` (as `Option<String>`), `artifact_sha256`, and `bundle_sealed_digest_sha256`, and reject `breaker_receipt == artifact_sha256`.
- **[MEDIUM] `W4-ESC-06` — Unattested raw `substantive_events: u64`** (`escrow/mod.rs:349-353`, `393-402`): Accepts any caller-supplied `u64` without binding deduplicated CI dependency-closure commits or distinct-seed simulation receipts (Doc 02 §3.1). Also overwrites `observed_survival_events` downward if called again with a smaller pending count. Fix: take attested distinct survival event digests (or monotonic high-water counter backed by verified receipt digest).
- **[LOW] `W4-ESC-07` — Forged `NaturalPerson` `ScoreBreakdown` penalties unchecked** (`escrow/mod.rs:280-299`): `open_escrow` does not assert `score.slash_summary.total_penalty_pts == 0 && score.slash_summary.quarantine_strike_count == 0` when `!score.actor.is_slashable()`.
- **[LOW] `W4-ESC-08` — 64-bit truncated `escrow_id`** (`escrow/mod.rs:166`): Truncating SHA-256 to 16 hex chars reduces collision resistance relative to full 64-hex or 32-hex IDs.
- **[LOW] `W4-ESC-09` — Misleading error variant for mismatched actor/status** (`escrow/mod.rs:437-441`): Returns `HumanProtectionViolation` even when `record.actor == ModelProcessAgent` if `status == BypassedHumanDirect` (compare `try_vest_escrow:366`, which returns `Invariant`).

---

### 4.2 `GAM-WP16` — `crates/synth-gamification/src/{scorecard/**,work_rubrics/**}` (**REJECT**)

- **[HIGH] `W4-SC-01` — Unsealed `CapabilityGateSummary` drops `dead_code_morphism_invocations` (quality cap bypass)** (`scorecard/mod.rs:83-138`; `scorecard/eval.rs:37`, `53-57`, `88`): `scorecard` maintains a duplicate local `CapabilityMasteryLevel` enum rather than consuming `crate::capability_audit::CapabilityUtilizationReport`, omits `dead_code_morphism_invocations`, and performs zero digest or `bound_artifact_sha256` verification on `capability_gate`. A `ModelProcessAgent` with `composite_bps = 9_100`, `required_coverage_bps = 10_000`, `forbidden_tool_bypass_count = 0`, and `dead_code_morphism_invocations = 6` bypasses the `Proficient` `12_500 bps` cap and receives uncapped `ExemplaryFullSynthMastery` payout (and callers can fabricate arbitrary `composite_bps` values). Fix: bind `CapabilityUtilizationReport` (or a verified digest + `dead_code_morphism_invocations` + `bound_artifact_sha256` check) and reuse `capability_audit::CapabilityMasteryGrade` directly.
- **[HIGH] `W4-SC-02` — Unvalidated `VisualSimilarityVerdict` consistency & unattested mandatory `LineItemStatus::Waived`** (`scorecard/helpers.rs:71-77`, `94-110`; `scorecard/mod.rs:60-74`; `scorecard/eval.rs:39-43`):
  1. `validate_eval_inputs` checks only `vis.artifact_sha256 == input.bound_artifact_sha256`. It does not validate `is_valid_sha256_hex(&vis.card_sha256)`, does not pin `vis.card_sha256` to a locked `ProjectContract` card digest, does not enforce `vis.effective_composite_bps <= vis.recomputed_composite_bps <= BPS_ONE`, and does not verify `vis.passed == (!vis.triggers_target_art_divergence && !vis.triggers_shader_bypass)`. A contradictory `{ passed: true, triggers_shader_bypass: true, effective_composite_bps: 0 }` verdict passes the visual gate.
  2. `LineItemStatus::is_gate_passing` returns `true` for `Waived` with zero Steward DID or `CapabilityWaiver`-style attestation, letting any mandatory objective (e.g., licensing or `VIS_ONLY` gate) pass silently if marked `Waived`.
- **[MEDIUM] `W4-SC-03` — `capped_bonus_pts` not capped inside `evaluate_delivery_scorecard`** (`scorecard/eval.rs:111-115`): Forwards caller-supplied `input.capped_bonus_pts` straight to `compute_core_score` (which treats it as pre-capped) without enforcing `<= floor(base_points_pool / 2)` or the ratified `<= 500 pts` combined per-bundle cap (Doc 02 §3.1).
- **[MEDIUM] `W4-SC-04` — Incomplete human-coaching sanitization vs. Doc 13 §3.4** (`scorecard/helpers.rs:202-211`): `FORBIDDEN` blocks only `["slash", "quarantine", "penal", "disqualif"]`, allowing `"escrow"`, `"violation"`, `"token churn"`, `"strike"`, `"forfeit"`, `"vesting"`, `"fine"`, `"fraud"`, and `"ban"` into `HumanCreatorView` coaching hints.
- **[MEDIUM] `W4-SC-05` — `eval_behavioral_gate` trusts `b.all_mandatory_passed` without checking `b.outcomes`** (`scorecard/helpers.rs:127-145`): When `behavioral_suite_required == true`, an empty `b.outcomes` or a forged summary bool (`all_mandatory_passed: true` alongside a failing mandatory outcome) passes the gate. Verify `!b.outcomes.is_empty()` and `b.outcomes.iter().filter(|o| o.is_mandatory).all(|o| o.passed)`.
- **[MEDIUM] `W4-SC-06` — `compute_attempt_delta` skips contract/order/seal checks and hides deleted requirements** (`scorecard/eval.rs:172-206`): Does not verify `prev.project_contract_id == curr.project_contract_id`, `curr.attempt_number > prev.attempt_number`, or `verify_scorecard_seal(prev)`. Deleting a failing requirement in `curr` drops it from `still_failing_ids` and `newly_regressed_ids`.
- **[MEDIUM] `W4-WR-01` — `MetaDimensionScore` skips consistency check between `score_bps` and source subfields** (`work_rubrics/eval.rs:205-221`): Only checks `<= BPS_ONE` independently; an `EthicsAndRightsCompliance` entry with `score_bps: 10_000`, `automated_score_bps: Some(0)`, `evaluation_source: AutomatedProbe` passes the ethics hard floor silently. Enforce `score_bps == automated` / `human` (or bounded reconciliation for `HybridBlended`, taking `min` for ethics hard-floor checks).
- **[LOW] `W4-SC-07` — Quality cap / punitive enum name still attached to `NaturalPerson` `DeliveryScorecard`** (`scorecard/eval.rs:88`, `149-156`): Sets `applied_quality_cap_bps = Some(10_000)`/`Some(12_500)` and `CapabilityMasteryLevel::BypassedDisqualified` on human scorecards (ignored by payout math, but leaks ops semantics outside `human_view_summary`).
- **[LOW] `W4-SC-08` — `verify_scorecard_seal` omits internal payout consistency checks** (`scorecard/eval.rs:226-256`): Does not assert `card.score_breakdown.actor == card.actor_kind` or `immediate_pts + escrowed_pts == net_score_pts`.
- **[LOW] `W4-SC-09` — Vacuous empty `objective_line_items` & pre-computed `efficiency_ratio_bps`** (`scorecard/eval.rs:39-43`, `104-110`): Empty `objective_line_items` returns `mandatory_objectives_passed = true`; `efficiency_ratio_bps` and `quality_mult_bps` are trusted pre-computed rather than derived from `contract.par_token_budget` and actual token spend.

---

### 4.3 `GAM-WP17b` — `crates/synth-gamification/src/capability_audit/**` (**REJECT**)

- **[HIGH] `W4-CAP-01` — Unrestricted `is_diagnostic_call` bypasses `HACK-03` dead-code, ablation, entropy, and precision gates** (`capability_audit/mod.rs:103-105`, `116-119`, `127-130`; `capability_audit/scoring.rs:148-166`): `is_diagnostic_call` is an unvalidated caller boolean with no allow-list of actual read-only diagnostic tools (e.g., `synth_validate_model`, `synth_verify_outputs`, `synth_audit_*`, `query_sparql`, `parse_rdf`, `validate_shacl`, `synth_production_rules`). Setting `is_diagnostic_call: true` on non-diagnostic authoring calls (e.g., `compile_10d_pbr` or `dead_morphism_0`):
  1. skips `dead_code_count` (`!obs.is_diagnostic_call && !obs.tool_dataflow_live`),
  2. skips `ablation_fail` and `entropy_fail` (`!obs.is_diagnostic_call && ...`),
  3. marks even `L0_Omitted` / `L1_MisusedOrBypassed` with `tool_artifact_corroborated: false` as `is_effectual: true` (yielding `10_000 bps` `tool_precision_bps`), and
  4. allows `tool_dataflow_live: false` calls to count as corroborated for `required_coverage_bps`, `expected_breadth_bps`, and `optional_mastery_uplift_bps`.  
  Fix: derive diagnostic eligibility strictly from a canonical read-only tool allow-list (never trusting a bare boolean on authoring morphisms), and never mark `L0_Omitted`, `L1_MisusedOrBypassed`, or uncorroborated failed calls `is_effectual: true`.
- **[HIGH] `W4-CAP-02` — Arbitrary fabricated tool IDs farm unbounded `OptionalMastery` uplift** (`capability_audit/mod.rs:99`, `116-125`, `159-169`; `capability_audit/scoring.rs:104-119`): `classify_observation_tier` falls back to `CapabilityObligationTier::OptionalMastery` for any unknown string (including fabricated names or `""`). Submitting 20 invented `L4` entries (`"fake.op.1"`..`"fake.op.20"`) grants `+5_000 bps` `optional_mastery_uplift_bps`, elevating bare `L2` core work straight to `invocation_quality_bps = 10_000`. Fix: grant `OptionalMastery` uplift strictly to distinct IDs declared as `OptionalMastery` in `profile.expectations` (or admitted by a verified catalog allow-list), and cap total `optional_mastery_uplift_bps`.
- **[MEDIUM] `W4-CAP-03` — Noise `synth_find` bypass on empty / 2-char queries and unverified `discovery_hit_overlap`** (`capability_audit/scoring.rs:215-221`): `disc.synth_find_queries.is_empty()` evaluates `has_non_noise_query = true`; `vec!["x", "xx"]` passes `.any(|q| q.trim().chars().count() >= 2)` with zero spam penalty; and `discovery_hit_overlap >= 1` is trusted even with zero live `observations`. Fix: require `!synth_find_queries.is_empty()`, require substantive query length (and penalize spam ratios), and cross-check returned hit IDs against live corroborated observations.
- **[MEDIUM] `W4-CAP-04` — Fail-open ablation & texture entropy when `Option` fields are `None`** (`capability_audit/scoring.rs:157-166`): Omitting `ablation_rms_delta_bps: None` or `texture_entropy_milli_bits: None` skips `HACK-03` checks and awards full `L3`/`L4` credit (`8_000`/`10_000 bps`). Fix: fail closed (cap at `L2_BareDefaultOrStub`, ineffectual) when required Hero ablation/entropy metrics are absent on applicable non-diagnostic authoring calls.
- **[MEDIUM] `W4-CAP-05` — Duplicate-observation flooding dilutes `core_mean_quality_bps` and `tool_precision_bps`** (`capability_audit/mod.rs:106-115`): Unlike `opt_best`, `core_scores` and `total_calls`/`effectual_calls` do not deduplicate repeated invocations of the same capability ID. One `L2` (`4_500`) call plus 10 duplicate `L4` (`10_000`) entries raises `core_mean_quality_bps` from `4_500` to `9_500` and drowns out failed calls in `tool_precision_bps`.
- **[MEDIUM] `W4-CAP-06` — External input firewall extension evasion** (`capability_audit/scoring.rs:75-102`): `norm_path` checks literal `.ends_with(ext)` only for `[".glb", ".gltf", ".obj", ".stl"]`, missing URI query/fragment suffixes (`car.glb?raw=1`, `car.glb#mesh`) and related external mesh formats (`.fbx`, `.dae`, `.ply`, `.usd`, `.usdz`, `.blend`). Fix: strip query/fragment segments, normalize path traversal (`..`), and broaden mesh extension matching.
- **[MEDIUM] `W4-CAP-07` — Incomplete, pipe-delimited `seal_report_digest` (no verifier helper)** (`capability_audit/rules.rs:120-149`): Concatenates raw `|`-separated fields (collision if `profile_id` contains `|`) and omits `tool_ratings`, `missed_capabilities`, `waived_expected_ids`, `unapproved_external_inputs`, `optional_mastery_uplift_bps`, `core_mean_quality_bps`, `capability_mastery_grade`, and `rule_evaluation`, allowing post-audit mutation of `recommended_slash_pts` or `eligible_award_code` without changing `report_digest_sha256`. Fix: length-prefixed encoding over all report fields plus a `verify_report_digest` helper.
- **[LOW] `W4-CAP-08` — `CapabilityWaiver` DID suffix & expectation existence gaps** (`capability_audit/schema.rs:138-159`; `capability_audit/mod.rs:64-76`): `"did:qi:"` (empty suffix) passes `starts_with("did:qi:")`, `attestation_digest_sha256` is syntax-checked only (no signature binding), and waivers targeting unknown IDs not declared `Expected` in `profile.expectations` are silently appended to `waived_expected_ids`.
- **[LOW] `W4-CAP-09` — `Rule P6` omits `claimed_complete` / verification guard** (`capability_audit/rules.rs:32-37`): `rule_p6_full_synth_mastery_eligible` can return `true` even when `claimed_complete == false` (compare `synth-scoring-rules.n3:946-965`, which requires `values:Verified`).
- **[LOW] `W4-CAP-10` — Empty/whitespace `tool_or_morphism_id` allowed** (`capability_audit/mod.rs:92-125`): Should reject empty/whitespace tool IDs fail-closed.
- **[LOW] `W4-CAP-11` — Clippy warning `same_item_push`** (`capability_audit/mod.rs:150:9`): Replace `for _ in 0..omitted_req { core_scores.push(0); }` with `core_scores.extend(std::iter::repeat_n(0, omitted_req))`.

---

## 5. Test & Clippy Command Results

All commands executed with `$env:CARGO_TARGET_DIR = "C:\github\synth\target-gamification"`:

| Command | Exit Code | Result |
| :--- | :---: | :--- |
| `cargo test -p synth-gamification escrow -- --nocapture` | `0` | `11 passed; 0 failed; 0 ignored; 187 filtered out` (`0.00s`) |
| `cargo test -p synth-gamification scorecard -- --nocapture` | `0` | `6 passed; 0 failed; 0 ignored; 192 filtered out` (`0.01s`) |
| `cargo test -p synth-gamification work_rubrics -- --nocapture` | `0` | `6 passed; 0 failed; 0 ignored; 192 filtered out` (`0.00s`) |
| `cargo test -p synth-gamification capability_audit -- --nocapture` | `0` | `10 passed; 0 failed; 0 ignored; 188 filtered out` (`0.00s`) |
| `cargo clippy -p synth-gamification --all-targets` | `0` | `12` lib warnings / `24` test warnings crate-wide; **only 1 warning in audited Wave 4 files** (`capability_audit/mod.rs:150:9`, `clippy::same_item_push`) |

*(Unrelated workspace warning observed on all cargo invocations: `patch blitz-dom v0.3.0-beta.4 ... was not used in the crate graph`.)*

---

## 6. Required Remediation Before Re-Audit

1. **`GAM-WP9`:** Always verify `verify_bundle_seal` on `ModelProcessAgent` escrow (`W4-ESC-01`), call `verify_escrow_receipt` before mutating/re-sealing in `try_vest_escrow` and `apply_retroactive_regression_slash` (`W4-ESC-02`), enforce full 3-field strict `AND` Breaker independence (`model_family`, `base_weights_digest`, `agent_id`) (`W4-ESC-03`), call `check_mandatory_fields_for_complete` (`W4-ESC-04`), persist/hash `escape_evidence_sha256` & `artifact_sha256` (`W4-ESC-05`), and address event-attestation/dedup (`W4-ESC-06`).
2. **`GAM-WP16`:** Integrate `capability_audit::CapabilityUtilizationReport` (or verified digest + `dead_code_morphism_invocations` + artifact binding) (`W4-SC-01`), validate `VisualSimilarityVerdict` internal consistency + locked `card_sha256` and require signed Steward attestation for mandatory `Waived` line items (`W4-SC-02`), enforce `capped_bonus_pts` caps (`W4-SC-03`), expand `sanitize_human_hints` (`W4-SC-04`), cross-check `behavioral_bundle.outcomes` (`W4-SC-05`), harden `compute_attempt_delta` (`W4-SC-06`), and reconcile `MetaDimensionScore` source subfields (`W4-WR-01`).
3. **`GAM-WP17b`:** Replace caller-trusted `is_diagnostic_call` with a canonical read-only tool allow-list and block `L0`/`L1`/uncorroborated effectual credit (`W4-CAP-01`), restrict `OptionalMastery` uplift to declared `profile.expectations` with a cap (`W4-CAP-02`), tighten `score_discovery` empty/noise/overlap checks (`W4-CAP-03`), fail closed on missing Hero ablation/entropy metrics (`W4-CAP-04`), deduplicate repeated tool IDs (`W4-CAP-05`), harden `check_external_input_firewall` (`W4-CAP-06`), seal all report fields length-prefixed with a verifier helper (`W4-CAP-07`), and fix the `same_item_push` Clippy warning (`W4-CAP-11`).

VERDICT: REJECT


---

## Round 2 Re-Audit (GAM-WP9, WP16 & WP17b Fixes)

**Scope:** Independent read-only Round 2 verification of all 7 Round 1 High defects across `GAM-WP9` (`escrow/`), `GAM-WP16` (`scorecard/`), and `GAM-WP17b` (`capability_audit/`), plus `clippy::same_item_push` and hygiene/test gates.  
**Cargo Target Dir:** `C:\github\synth\target-gamification`  
**Production Code / Fixtures Modified:** None (read-only audit).

### 1. Per-Finding Verification Matrix (All 7 Round 1 High Defects)

| ID | Module | Round 2 Status | Evidence & Exact Citations |
| :--- | :--- | :---: | :--- |
| **`W4-ESC-01`** | `escrow/` | **PASS** | `escrow/helpers.rs:253-279` (`extract_breaker_receipt`): executes `if required \|\| !bundle.sealed_digest_sha256.is_empty() { verify_bundle_seal(bundle)?; }` before reading `sub_proof_digests["breaker_receipt"]`; `escrow/mod.rs:226` passes `required = true` for `ModelProcessAgent`. Unsealed or tampered bundles fail closed with `Err(GamError::InvalidDigest(_))`. Covered by `escrow/tests_regression.rs:71-106`. |
| **`W4-ESC-02`** | `escrow/` | **PASS** | `escrow/mod.rs:274-301` (`try_vest_escrow`) calls `verify_escrow_receipt(record)?` before all status early returns (`BypassedHumanDirect`, `VestedReleased`, `SlashedRetroactive`) and before mutating `record`. `escrow/mod.rs:368-383` (`apply_retroactive_regression_slash`) enforces `NaturalPerson` immunity and `check_point_unit_firewall`, then calls `verify_escrow_receipt(record)?` before evidence validation, status matching, or mutation. `escrow/helpers.rs:219-243` (`compute_escrow_receipt`) length-prefixes and hashes all 17 non-receipt fields including `producer_identity` and `breaker_identity` under `synthg:EscrowLedgerRecord:v2\0`. Covered by `escrow/tests_regression.rs:108-203`. |
| **`W4-ESC-03`** | `escrow/` | **PASS** *(residual Medium noted)* | `escrow/mod.rs:51-61` (`BreakerIdentity`), `114-127` (`open_escrow_with_identities`), `205-225`, `309-330`; `escrow/helpers.rs:60-139` (`normalize_identity`, `check_identities_independent`, `check_provider_matches`). Enforces case-insensitive trimmed inequality on `provider_id` and every supplied `model_family`, `base_weights_digest`, and `agent_id`, rejects asymmetric `(Some, None)` and whitespace-only values, binds identity `provider_id`s to `bundle`, hashes both identities into `receipt_sha256`, and re-checks them in `try_vest_escrow`. Covered by `escrow/tests_regression.rs:205-302`. |
| **`W4-SC-01`** | `scorecard/` | **PASS** *(residual Medium noted)* | `scorecard/mod.rs:88-181`: adds `dead_code_morphism_invocations: u32` and `bound_artifact_sha256: Option<String>` on `CapabilityGateSummary`, implements `From<&CapabilityUtilizationReport>` with saturating `u32::try_from(...).unwrap_or(u32::MAX)` conversion (no wraparound to `0`), and `CapabilityMasteryLevel::effective_for` downgrades `dead_code_morphism_invocations > 0` to `PartialUnderutilized` (`10_000 bps` cap) while calling `.max(gate.mastery_level)` so upstream stricter grades are never upgraded. `scorecard/helpers.rs:124-131` rejects mismatched/malformed `bound_artifact_sha256` when present. Covered by `scorecard/tests_regressions.rs:52-154`. |
| **`W4-SC-02`** | `scorecard/` | **PASS** *(residual Medium noted)* | `scorecard/mod.rs:72-78` (`LineItemStatus::is_gate_passing` returns `true` only for `Pass`), `253-274` (`has_valid_steward_attestation` requires `did:qi:<non-empty-no-whitespace>`; `satisfies_gate` gates mandatory `Waived`), `scorecard/helpers.rs:132-148` (rejects unattested mandatory `Waived` fail-closed), `scorecard/eval.rs:39-43` & `176-177` (uses `satisfies_gate`). `scorecard/helpers.rs:51-101` (`validate_visual_verdict`) checks non-empty `card_id`, lowercase 64-hex `card_sha256`, optional `contract.locked_guidance_card_sha256` pinning (`scorecard/mod.rs:199,224-230`), `artifact_sha256` match, `effective_composite_bps <= recomputed_composite_bps <= BPS_ONE`, and `passed == (!triggers_target_art_divergence && !triggers_shader_bypass)`. Covered by `scorecard/tests_regressions.rs:156-294`. |
| **`W4-CAP-01`** | `capability_audit/` | **PASS** | `capability_audit/scoring.rs:124-155`: defines `DIAGNOSTIC_TOOL_ALLOWLIST` (16 strictly read-only discovery/validation/audit/SPARQL/SHACL tools; no authoring/compile/conversion tools) and `is_effective_diagnostic_call(obs)` (`obs.is_diagnostic_call && is_canonical_diagnostic_tool(...)`). `capability_audit/mod.rs:101-147` and `scoring.rs:178-259` enforce dead-code counting, ablation/entropy gating, and non-effectual rating for spoofed authoring calls, and never mark `L0_Omitted`, `L1_MisusedOrBypassed`, `!schema_valid`, `wrong_execution_host`, or uncorroborated calls `is_effectual: true`. Covered by `capability_audit/tests_adversarial.rs:254-322`. |
| **`W4-CAP-02`** | `capability_audit/` | **PASS** *(residual Low/Medium noted)* | `capability_audit/schema.rs:20` (`MAX_OPTIONAL_UPLIFT_BPS = 1_000`), `capability_audit/scoring.rs:157-176` (`matched_optional_expectation_id`), `capability_audit/mod.rs:119-133,164-174`. Unknown/fabricated tool IDs return `None` (`0 bps` uplift), wildcard `OptionalMastery` expectations collapse into one slot per declared pattern (`qualia.relativity.fake_1..10` -> `250 bps`), and total uplift is clamped to `1_000 bps`. Covered by `capability_audit/tests_adversarial.rs:324-396`. |
| **`W4-CAP-11`** | `capability_audit/` | **PASS** | `capability_audit/mod.rs:155`: replaced `same_item_push` loop with `core_scores.extend(std::iter::repeat_n(0, omitted_req))`. Zero Clippy warnings across all audited Wave 4 modules (`CLIPPY_EXIT=0`). |

### 2. Residual Hardening Notes & Open Pre-Existing Non-High Findings

No **Critical** or **High** defects remain against the Round 2 fix scope. The following **Medium / Low** hardening items are recorded for subsequent waves (not blocking Round 2 acceptance):

- **[MEDIUM] `W4-ESC-03r` (`escrow/helpers.rs:103-105`, `escrow/mod.rs:114-127`):** `open_escrow_with_identities` permits `(None, None)` on all three optional `BreakerIdentity` attributes (`model_family`, `base_weights_digest`, `agent_id`) for closed-weight providers, leaving only `provider_id` checked when all three are omitted; `base_weights_digest` also lacks `is_valid_sha256_hex` normalization (so `"sha256:<hex>"` vs `"<hex>"` compares unequal). Legacy `open_escrow` passes `identities = None`.
- **[MEDIUM] `W4-SC-01r` (`scorecard/mod.rs:152-164`, `scorecard/helpers.rs:124-131`):** `CapabilityGateSummary.bound_artifact_sha256` is `Option<String>` (omitting it as `None` skips artifact binding for legacy JSON compat), and `CapabilityUtilizationReport.report_digest_sha256` is not yet carried or verified on `CapabilityGateSummary`. Also note minor grade-alignment divergence: `capability_audit::classify_mastery_grade` (`scoring.rs:47-51`) maps `dead_code > 0 && composite >= 7_500` to `Proficient` (`12_500 bps`), while `scorecard::CapabilityMasteryLevel::effective_for` (`mod.rs:138-140`) is strictly more conservative (`PartialUnderutilized`, `10_000 bps` cap).
- **[MEDIUM] `W4-SC-02r` (`scorecard/mod.rs:253-264`, `scorecard/helpers.rs:51-101`):** `ScorecardLineItem::has_valid_steward_attestation` checks `did:qi:` syntax only (no `attestation_digest_sha256`, `ActorKind::NaturalPerson` binding, or control-char rejection, unlike `capability_audit::CapabilityWaiver`). `validate_visual_verdict` does not reject non-empty `triggered_rules` when `passed == true`, does not require `locked_guidance_card_sha256.is_some()` when `contract.visual_guidance_required == true`, and does not assert `human_review_status == HUMAN_REVIEW_PENDING_STATUS`.
- **[LOW] `W4-CAP-02r` (`capability_audit/mod.rs:110-112,134-144`):** Unknown corroborated `L4` tool IDs earn `0 bps` `optional_mastery_uplift_bps` (fixed), but still increment `total_calls` / `effectual_calls` in `tool_precision_bps` (mitigated in production by host-witnessed `tool_dataflow_live` and `tool_artifact_corroborated`).
- **[LOW] `W4-ESC-01r` (`escrow/helpers.rs:253-279`):** For `NaturalPerson` (`required = false`), an unsealed bundle with empty `sealed_digest_sha256` still reads a valid 64-hex `sub_proof_digests["breaker_receipt"]` (no payout impact because `NaturalPerson` takes `BypassedHumanDirect` with `escrowed_pts == 0`).
- **Pre-existing Round 1 Medium/Low items still open (outside Round 2 High-fix scope):** `W4-ESC-04`–`W4-ESC-09`, `W4-SC-03`–`W4-SC-09`, `W4-WR-01`, `W4-CAP-03`–`W4-CAP-10`.

### 3. Static Compliance Matrix (Round 2 — 16 Audited Files + 3 `work_rubrics` Files)

| File (relative to `crates/synth-gamification/src/`) | Lines (`< 500`) | CC BY-NC-ND 4.0 Header | `f32`/`f64` | `unsafe` | Banned Terms | Clippy Warnings |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `escrow/helpers.rs` | 280 | PASS | 0 | 0 | 0 | 0 |
| `escrow/mod.rs` | 431 | PASS | 0 | 0 | 0 | 0 |
| `escrow/tests.rs` | 468 | PASS | 0 | 0 | 0 | 0 |
| `escrow/tests_regression.rs` | 302 | PASS | 0 | 0 | 0 | 0 |
| `scorecard/eval.rs` | 257 | PASS | 0 | 0 | 0 | 0 |
| `scorecard/helpers.rs` | 299 | PASS | 0 | 0 | 0 | 0 |
| `scorecard/mod.rs` | 375 | PASS | 0 | 0 | 0 | 0 |
| `scorecard/tests.rs` | 396 | PASS | 0 | 0 | 0 | 0 |
| `scorecard/tests_regressions.rs` | 294 | PASS | 0 | 0 | 0 | 0 |
| `capability_audit/matrix.rs` | 412 | PASS | 0 | 0 | 0 | 0 |
| `capability_audit/mod.rs` | 259 | PASS | 0 | 0 | 0 | 0 |
| `capability_audit/rules.rs` | 149 | PASS | 0 | 0 | 0 | 0 |
| `capability_audit/schema.rs` | 297 | PASS | 0 | 0 | 0 | 0 |
| `capability_audit/scoring.rs` | 402 | PASS | 0 | 0 | 0 | 0 |
| `capability_audit/tests.rs` | 282 | PASS | 0 | 0 | 0 | 0 |
| `capability_audit/tests_adversarial.rs` | 408 | PASS | 0 | 0 | 0 | 0 |
| `work_rubrics/eval.rs` *(unchanged)* | 221 | PASS | 0 | 0 | 0 | 0 |
| `work_rubrics/mod.rs` *(unchanged)* | 330 | PASS | 0 | 0 | 0 | 0 |
| `work_rubrics/tests.rs` *(unchanged)* | 225 | PASS | 0 | 0 | 0 | 0 |

Invariants re-confirmed: `ActorKind::NaturalPerson` immunity intact across all three modules (zero slashes, zero quarantine, zero escrow, friendly coaching/labels); `check_point_unit_firewall` enforced on all `escrow` entrypoints, `ProjectContract::validate`, and `verify_scorecard_seal`.

### 4. Round 2 Test & Clippy Command Results

All commands executed sequentially with `$env:CARGO_TARGET_DIR = "C:\github\synth\target-gamification"`:

| Command | Exit Code | Result |
| :--- | :---: | :--- |
| `cargo test -p synth-gamification escrow -- --nocapture` | `0` | `14 passed; 0 failed; 0 ignored; 223 filtered out` (`0.00s`; includes 2 `scoring::tests::*escrow*` + 12 `escrow::*`) |
| `cargo test -p synth-gamification scorecard -- --nocapture` | `0` | `10 passed; 0 failed; 0 ignored; 227 filtered out` (`0.01s`) |
| `cargo test -p synth-gamification capability_audit -- --nocapture` | `0` | `12 passed; 0 failed; 0 ignored; 225 filtered out` (`0.00s`) |
| `cargo clippy -p synth-gamification --all-targets --message-format=short` (filtered to `escrow\|scorecard\|capability_audit\|work_rubrics`) | `0` | **0 warnings** in audited Wave 4 files (`clippy::same_item_push` resolved) |

*(Unrelated workspace warning observed on cargo invocations: `patch blitz-dom v0.3.0-beta.4 ... was not used in the crate graph`.)*

### 5. Round 2 Verdict Summary

| Packet | Critical | High | Round 2 Verdict |
| :--- | :---: | :---: | :---: |
| **`GAM-WP9` (`escrow/`)** | 0 | 0 | **ACCEPT** |
| **`GAM-WP16` (`scorecard/`)** | 0 | 0 | **ACCEPT** |
| **`GAM-WP17b` (`capability_audit/`)** | 0 | 0 | **ACCEPT** |

VERDICT: ACCEPT
