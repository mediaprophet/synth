# 09 — Benchmarking Methodology, Statistical Rigor & Calibration

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** CC BY-NC-ND 4.0 (aligned with finite-recoupment Permissive Commons commercial licensing; UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## 1. Why Raw Metrics Alone Are Not Benchmarks

A frame time of `12 ms` on a flagship discrete GPU cannot be compared against `28 ms` on an integrated laptop chip. Similarly, a single lucky timing run or a benchmark using unseeded random data produces noisy league standings that reward chance instead of engineering quality.

This document defines Synth's **empirical benchmarking & calibration protocol** that turns the 11 telemetry sources in [Doc 08](08-benchmark-stats-and-telemetry-catalog.md) into **reproducible, fair, cross-node verifiable scores**.

---

## 2. Environment Fingerprinting (`BenchmarkEnvironmentFingerprint`)

Every timed or hardware-sensitive `synthg:BenchmarkSuiteRun` **must** attach an immutable `BenchmarkEnvironmentFingerprint` before its numbers can influence league rankings or Golden Baseline deltas:

| Field | Example | Why Required |
| :--- | :--- | :--- |
| `gpu_adapter_name` / `vendor` | Discrete Vulkan GPU (non-software) | Prevents comparing hardware GPU vs. SwiftShader/integrated |
| `gpu_backend` | `vulkan` \| `dx12` \| `metal` \| `webgpu` \| `webgl2` | Separates API/driver overhead |
| `cpu_arch` / `physical_cores` | `x86_64` / `16` | Normalizes Track 4 CPU microbenchmarks & compile RSS |
| `system_ram_mib` / `vram_mib` | `65536` / `16384` | Guards container/budget profile validity |
| `os_and_driver` | OS version + GPU driver build | Tracks driver-induced regressions |
| `repo_git_shas` | `{ synth, etalon, qualiaDB, hypermedia_production }` | Guarantees single-source code provenance |
| `quality_profile` | `preview` \| `production16` \| `authoring` \| `exhibit` | Pairs metrics to exact budget profile |
| `viewport_px` | `1920x1080` (or `2048x2048` preview) | Normalizes fill-rate and pixel-diff stats |
| `build_profile` | `release` (`opt=3`) \| `dev` | Never mixes debug timing with release timing |

> **Comparison & Signing Rule:** Every `BenchmarkEnvironmentFingerprint` is signed (`runnerAttestationSig`) and bound to a standardized `canonicalCohortId` (e.g., `1920x1080`, `2048x2048`, `release`) registered in the `.q42` policy vault—preventing singleton cohort gaming. Delta-improvement bonuses compare runs **only within matching `canonicalCohortId` + `gpu_adapter_name` + `gpu_backend` + `viewport_px` + `build_profile` cohorts** (or same-process back-to-back ratios like `int4_speedup_bps`).

---

## 3. Canonical Golden Baselines & the 3-Piece Scaling Gate

### 3.1 Versioned Golden Baselines

Synth maintains versioned, SHA-256-locked Golden Baselines inside `.q42` so improvements and regressions are always measured against concrete reference points:

| Golden Baseline ID | Domain | Primary Reference Metrics |
| :--- | :--- | :--- |
| `gb.ns.track1.thermal10` | GPU / SOL | `rdna_vgprs = 37`, `rdna_waves_per_simd = 6`, `slm_overlap_violations = 0`, `max_raymarch_steps <= 31` |
| `gb.ns.track2.conservation` | Physics / Security | `brdf_ceiling_violations = 0`, `thermal_equilibrium_converged = true`, `hmc_membrane_escapes = 0` |
| `gb.ns.track3.rlvr` | LLM / VibeScript | `semantic_token_compression_x100 >= 1000` (full) / `>= 3800` (delta), `rlvr_verify_ns_median < 1_000_000` |
| `gb.ns.track4.int4_fused` | Edge `.p64` | `int4_parity_max_err_e6 <= 1000`, `int4_speedup_bps`, `int4_byte_reduction_bps`, `j_per_tok_ratio_bps` |
| `gb.ns.track5.two_speed` | Authoring / Colour | `tier1_pso_hitches = 0`, `tier2_pso_hitches = 0`, `rogue_color_overrides_rejected = 100%` |
| `gb.visual.wet_basalt` | Inverse Polish | `inverse_polish_rel_loss_bps <= 500`, `vjp_fd_rel_err_e6 < 100`, `jacobian_rel_err_e6 < 100` |
| `gb.scene.cotter_reach_01` | Biome / Chronicle | Full `M3` `AREF`/`INST` scene, `non_render_ratio_bps <= 1500`, dual-backend CDP, `exr_seam_max_milli_lsb < 1000` |
| `gb.sys.build_wave3` | Systems / Build | `peak_compile_rss_mib <= 6075` (`5.933 GiB`), `vibe_value_size_bytes <= 32`, `1` unique git rev/dep |

### 3.2 WP-6.3 Three-Piece Golden Visual Benchmark Gate

Before scaling **any** Mission asset family beyond `3` pieces (`family_size_planned > 3`), `evaluate_benchmark_gate` (`crates/synth-audit/src/conformance/quality.rs`) requires a **3-Piece Golden Suite**:

1. **Flagship / Vehicle / Rack Piece** (`vehicle` / `rack` / `flagship`),
2. **Hero Module / Cassette / Asset Piece** (`hero` / `module` / `cassette` / `asset`), and
3. **Biome Slice Piece** (`biome` / `slice`).

Every piece must simultaneously pass: `imaging_triage_passed`, `conformance_passed`, resolved `human_review_status` (`!= PENDING_HUMAN_REVIEW`), and `qecp_signature_verified`. In the Studio UX, clearing this gate is celebrated as completing **Chapter 1 (`Act I: The Three-Piece Golden Slice`)** of the Mission's `QuestChain` ([Doc 10 §5](10-human-progression-coop-and-studio-ux.md)).

---

## 4. Statistical Aggregation & Anti-Flake Rules

| Rule | Exact Specification | Rationale |
| :--- | :--- | :--- |
| **Warmup + Multi-Repeat** | Microbenchmarks run a mandatory warmup pass followed by `>= 6` timed repeats (`BENCH_REPEATS = 6`, matching `track4_p64_throughput.rs`). | Eliminates cold-cache / page-fault noise. |
| **Nearest-Rank Percentiles** | Frame timings compute `avg`, `p95`, `p99`, and `max` via deterministic nearest-rank percentile (`telemetry_contract.rs::nearest_rank_percentile`). | Avoids interpolation drift across implementations. |
| **Fixed Deterministic Seeds** | Fuzzers and synthetic fixtures use fixed explicit seeds (e.g., `0x9E37_79B9_7F4A_7C15` in Track 2, `0x51A7_C0DE_1234_5678` in Track 4). | Guarantees identical adversarial coverage on replay. |
| **Observation Quality Tagging** | Unknown hardware readings (e.g., missing energy counter) are tagged `Unknown` in `oc:ResourceObservationUnit` — **never coerced to `0`**. | Prevents fake "0 mJ" efficiency scores. |
| **Minimum Sample Sizes** | `n >= 5` tasks to exit `SpecialistCandidate`; `n >= 10` for `PremierBuilder`; rolling `50`-task window for league standings; rolling `20`-task window for Quarantine strikes. | Prevents single-task volatility from distorting routing. |
| **Integer-Only Ledger Math** | Quantize every metric into exact integers / `bps` with `div_round_bankers` before hashing or N3Logic evaluation. | Byte-identical SHA-256 receipts across x86_64 / ARM64 / WASM. |

---

## 5. Delta-Improvement & Pareto Frontier Scoring

To reward genuine engineering and artistic optimization beyond simply clearing Pass Floors, Synth supports **Delta-Improvement Bonus Points** (applied **post-multiplier**, capped at **`<= 100 pts` per objective** and **`<= 250 pts` per asset**, and only within `canonicalCohortId` when `FidelityNonRegressed == true` and `baseline_val > 0`):

```text
// Strictly-lower-is-better metric (e.g. nonRenderRatioBps, rdnaVgprs, frameTimeP95Us):
if candidate_val < baseline_val:
    improvement_bps = div_round_bankers_u128((baseline_val - candidate_val) as u128 * 10000, baseline_val as u128)
    raw_delta_pts   = min(div_round_bankers_u128(improvement_bps * 30, 1000), 100)

// Strictly-higher-is-better metric (e.g. rdnaWavesPerSimd, int4SpeedupBps, tier1FpsEquiv):
if candidate_val > baseline_val:
    improvement_bps = div_round_bankers_u128((candidate_val - baseline_val) as u128 * 10000, baseline_val as u128)
    raw_delta_pts   = min(div_round_bankers_u128(improvement_bps * 30, 1000), 100)

// Total across ALL improved metrics for one objective is capped at <= 100 pts:
DeltaBonusPts(objective) = min(sum(raw_delta_pts), 100)
```

> **Conservative `Unknown` Energy Rule:** When `energy_millijoules == Unknown`, Domain F is capped at Bronze (`10000 bps`), energy delta bonus is `0`, and on the 4-axis Pareto Frontier a measured peer strictly dominates an `Unknown` entry on that metric when all other axes are `>=`.

### Four-Axis Pareto Frontier

In Provenance League dashboards and Mission reviews, candidates are never collapsed into one opaque number alone. Synth publishes a **4-axis Pareto Frontier**:

1. **Fidelity Axis:** `min_silhouette_iou_bps`, `min_ms_ssim_bps`, `spectralAcousticCoherenceBps`, `geometricCurvatureScoreBps`, `aestheticAttestationScoreBps`.
2. **Performance Axis:** `frame_time_p95_us`, `rdna_waves_per_simd`, `max_raymarch_steps`, `int4_speedup_bps`, `tier1_fps_equiv`.
3. **Compactness & Streaming Axis:** `non_render_ratio_bps`, `range_read_hydration_bps`, `ring_budget_utilization_bps`, `aref_inst_dedup_ratio_bps`, `total_package_bytes`.
4. **Economy & Rigor Axis:** `netYieldPer10kTokens`, `firstPassTruthfulnessBps`, `survivalStabilityBps`, `j_per_tok_ratio_bps`, `hmc_membrane_escapes`.

A candidate **Pareto-dominates** another only when it is `>=` on all four axes and strictly `>` on at least one. Non-dominated solutions on the frontier are prime candidates for `synth-p64-forge` distillation and Custom Award recognition.

---

## 6. Continuous Calibration Loop (Escapes → New Probes)

1. **Capture Escape:** A Human Steward rejects a `STAGE-7:ACCEPT` artifact that passed `STAGE-5`/`STAGE-6` (or a regression fires during the artifact's complexity-tiered dual-condition survival window: `72 h` + `10/15/25/40` substantive events).
2. **Classify & Attribute:** Emit `SlashEvent` for AI Builder (and `-40 pts` escape slash for AI Breaker); zero penalty for Natural Persons.
3. **Codify Deterministic Check:** Add the missing metric or threshold (e.g., a new imaging triage check, SHACL constraint, or Track 2 fuzzer vector) to `STAGE-5:SUBSTANTIATE`.
4. **Version Policy Graph:** Bump the `.q42` policy digest—**never mutating historical `AwardGrant` or `EscrowLedgerRecord` digests**—so past scores stay auditable while future runs meet the tightened bar.
5. **Re-Calibrate Par Budgets:** Periodically recompute `parTokenBudget` and Golden Baselines from the median of verified `PremierBuilder` runs in matching environment cohorts.

---

## 7. Tabletop Benchmark-Theory Extensions ([Doc 12](12-board-game-mechanics-and-benchmark-theory.md))

For full anti-contamination, calibration, and anti-monopoly fairness, combine Sections 2–6 with:
* **Held-Out Committed Probes** (`heldOutProbesCommitSha256`) unsealed only at `STAGE-6`.
* **Glicko-2 Empirical Difficulty** (`objectiveDifficultyRating`) paired with **Weight-Class *Komi*** (`Edge4GiB`..`CloudUnlimited`).
* **Bottleneck ("Lowest-Axis") Scoring** (`paretoBottleneckAxisBps`) preventing single-metric Goodharting.
* **Deterministic Chance / World Stress Deck** (`stress.dusk_storm_shift`, `webgl2_constrained`, `instance_crowd_10x`, `wind_strouhal_spike`, `wet_grade_15pct`, `steep_scree_hop`, `cluttered_corridor_camera`).
* **Press-Your-Luck Safe Banking** (`OptimisationPushAttempt` rolling back to `bankedProofSha256` / `bankedScorecardSha256` on fidelity regression, max `3` pushes).

---

## 8. Probe-Defect Appeals & Immutable Slash Expungement (`COV-06`)

When a deterministic probe (`synth-audit`, `imaging/triage.rs`, `B1`–`B14` harness, `extract_vibe()`, or GPU driver) itself has a bug causing a false failure:
1. A creator or operator files a reproducible **`synthg:ProbeDefectAppeal`** bound to `boundContractDigest` + `boundArtifactSha256`. Filing freezes Quarantine escalation on that disputed strike (preserving `PENDING_HUMAN_REVIEW`).
2. A non-self-signed `did:qi` Maintainer/Steward records **`synthg:ProbeDefectRuling`** (`ConfirmedProbeBug` | `RejectedValidProbe` | `DriverEnvironmentFault`).
3. On `ConfirmedProbeBug`, Synth appends an immutable **`synthg:SlashExpungementRecord`** (zero ledger deletion), excludes the strike from `quarantineStrikesInRolling20`, recomputes `EscrowLedgerRecord` / `ProvenanceLeagueStanding`, may issue a time-bounded **`synthg:TemporaryProbeWaiver`** pinned to the broken `probeVersionSha256`, and adds a mandatory regression test for the probe fix.

---

## 9. Toolchain Epochs, CDR Contract Migration & Non-Punitive Re-Scoring (`COV-07`)

* **`synthg:ToolchainEpoch`:** Every material Synth/Etalon/solver upgrade opens a new epoch so rolling 50-task league windows and Glicko-2 pools never mix incompatible metric scales.
* **Golden Baseline Lifecycle:** Baselines track `Active | DeprecatedPendingRebaseline | ArchivedToQar`; stale driver/git-SHA baselines halt `DeltaBonusPts` until refreshed via `synth bench rebaseline --epoch <id>`.
* **Non-Punitive Regression Re-Scoring:** Running `synth bench rescore --epoch <id> --non-punitive` emits a `synthg:RegressionRescoreReport` flagging newly detectable defects on already-sealed assets as `NeedsToolchainRefresh` (opening `RestorationAward` tickets) **without** slashing historical agents or revoking prior human awards.
* **Mid-Project Contract Migration:** Updating a locked `VisualGuidanceCard` or `BehavioralTestSuite` mid-run requires a signed `CreativeDecisionRecord` (CDR) via `synth project migrate-contract`, preserving prior `AttemptSeries` and preventing false `TokenChurnViolation`.

---

## 10. Multi-Asset `AREF` / `SharedKitLibrary` Dependency Blast-Radius (`COV-08`)

* **Pre-Seal Canary Gate:** Updating any published `SharedKitLibrary` or `AREF`-referenced leaf `.10d` runs `STAGE-5`/`STAGE-6` + `B1`–`B5` canary checks against `min(3, directDependentScenesCount)` dependent Scenes prior to `STAGE-9:SEAL-STREAM`.
* **Downstream Fault Isolation:** Dependent Scenes broken solely by an upstream `AREF` hash change enter **`UpstreamDependencySuspended`** (zero slash, survival clock paused, awards untouched).
* **Bounded Upstream Blast-Radius Penalty (AI Only):** Emits `synthg:AssetDependencyImpactReport` attributing `1` canonical `PostWindowRegressionSlash` to the root-cause upstream AI commit with bounded scaling (`1.0×` for `1` broken dependent, `1.5×` for `2–5`, capped at **`2.0×`** for `>= 6`).
