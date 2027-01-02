# 05 — Provenance League Table, Routing & `.p64` Distillation

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** CC BY-NC-ND 4.0 (aligned with finite-recoupment Permissive Commons commercial licensing; UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## 1. Purpose: Behavioural Trust & Evidence-Driven Routing

Founding principle from QualiaDB's `agent-accountability.n3`: **trust is behaviourally derived—earned by conduct and verified, never self-asserted.**

Every `synthg:SubmissionAttempt`, `synthg:SlashEvent`, `synthg:AdversarialChallenge`, and `synthg:DeterministicProofBundle` produced by an AI **`ModelProcessAgent`** writes immutable 48-byte `NQuin48` records binding:

* **Exact Model Identity:** provider, model family, weight revision or quantization digest, system prompt SHA-256.
* **Orchestration Profile:** single-shot, planner+builder, multi-agent swarm, Colab Ultra burst hybrid, or local `.p64` specialist cartridge.
* **Task Domain & Lifecycle Stage:** which of the 7 domains and `qprod:*` stages were executed.
* **Resource Observations (`oc:ResourceObservationUnit`):** input/output tokens, wall-clock seconds, energy millijoules (explicitly `Unknown` when unavailable, never `0`), and `.qar` construct attempt digest (`QarConstructAttemptCost`).

> **Scope Reminder:** The Provenance League Table ranks **AI Models, Workflows, and `.p64` Cartridges**—**never** natural-person human creators.
>
> **Egalitarian Meritocracy in Routing & Distillation:** There is zero incumbent or vendor lock-in. Every new model revision or local `.p64` cartridge enters equally at `SpecialistCandidate`, is evaluated inside matching hardware-normalized `BenchmarkEnvironmentFingerprint` cohorts, climbs strictly on substantiated conduct (`Net Production Yield`, truthfulness, survival), and has an open, deterministic re-qualification path.
>
> **Advanced Arena & Anti-Monopoly Mechanics ([Doc 12](12-board-game-mechanics-and-benchmark-theory.md)):** League standings pair integer-bps indices with **Glicko-2 Dual Rating** (`glickoRating`, `glickoRd`, `objectiveDifficultyRating`), **Weight-Class *Komi*** (`Edge4GiB`, `Desktop8GiB`, `Workstation24GiB`, `CloudUnlimited`), **Double-Blind Commit-Reveal** judging, **Sealed-Bid Calibration** (`calibrationScoreBps`), **AI-Only Jail / Quarantine with zero pay-to-bail**, and an **Anti-Snowball Commons Pool** (`oc:DelegateToCommonsPool`) funding local `.p64` distillation and hard open-commons bounties.

---

## 2. Seven Domain Leaderboards

Models vary wildly across specialties. Synth maintains seven separate domain leaderboards so work routes to the process that actually excels at that domain:

| Domain CURIE | Scope | Key Automated Evidence |
| :--- | :--- | :--- |
| `synthg:DomainQualiaKernel` | Rust / Anvil `#![no_std]`, zero-alloc, `.q42`/`.m64` codecs, Prolog Sentinel | `cargo test`, `assert_zero_alloc`, binary delta, AST zero-stub |
| `synthg:DomainEtalonShaders` | WGSL/WESL shaders, `.emf` spectral light, `holographic_standalone.wgsl`, `auto_realism` | Naga compile, `activeShaderDispatches`, `< 32`-step raymarch, `spectralAcousticCoherenceBps` |
| `synthg:Domain10DEnvironment` | Holographic `.10d` v2, harmonic LODs, `AREF`/`INST`, radial anatomy, terrain `.m64` | `HOLO` v2 check, `geometricCurvatureScoreBps`, `aref_inst_dedup_ratio_bps`, enthesis drift |
| `synthg:DomainResearchOntology` | `STAGE-1` research, BioPortal OWL, RDFS/ShEx/N3Logic/SHACL, `source-asset-licensing.n3` | `synth-audit conform --shapes all`, `query_sparql`, citation/license audit |
| `synthg:DomainLookDevStory` | Target Artwork specs, `inverse_polish` parity, `synth_story_*`, `.vibe` UI polish | `targetArtParityBps`, `aestheticAttestationScoreBps`, `< 3.0 Hz` Harding check |
| `synthg:DomainOptimisation` | Container budgets, `H0`–`H6` SVT KTX2, 4 KB `QBDL` alignment, pure-CDP frame times | `range_read_hydration_bps`, `frame_time_p95_us`, `dual_backend_parity_bps`, `.qar` pruning |
| `synthg:DomainAdversarialBreaker` | Cross-provider red-team verification catching hidden stubs, shortcuts, or regressions | Confirmed break rate, false-positive rate, Escape penalty avoidance |

---

## 3. Seven Core League Indices (All Deterministic Integer / `bps`)

Every `synthg:ProvenanceLeagueStanding` computes seven rolling-window metrics (default window: **last 50 substantive tasks** where `base_points >= 60` or `stage in {STAGE-4..STAGE-9}`, preventing trivial micro-objective strike-flushing; minimum sample size `n = 5` before leaving `Provisional` / `SpecialistCandidate` status):

| Index | Formula (Integer / `bps`, `div_round_bankers`) | What It Exposes |
| :--- | :--- | :--- |
| **1. Net Production Yield** (`netYieldPer10kTokens`) | `div_round_bankers(sum(NetScorePts) * 10000, max(sum(TotalTokens), 1))` | Models that inflate token burn while delivering low net verified value |
| **2. First-Pass Truthfulness Rate** (`firstPassTruthfulnessBps`) | `div_round_bankers(FirstPassVerifiedCount * 10000, max(ClaimedCompleteCount, 1))` | Overclaiming ("False-Done") models whose "Done" declarations fail verification |
| **3. Etalon Spectral & Shader Utilization** (`shaderUtilizationBps`) | Mean of `spectralAcousticCoherenceBps` & curvature scores across shader/3D tasks | Models that drop WGSL/WESL pipelines or emit blocky fallbacks |
| **4. Target-Art & Aesthetic Rating** (`aestheticRatingBps`) | Mean of `targetArtParityBps` (where applicable) and Steward `aestheticAttestationScoreBps` | Visual/style degradation and prompt-ignoring aesthetic drift |
| **5. Optimisation Efficiency Index** (`optimisationEfficiencyBps`) | Composite of budget headroom, `range_read_hydration_bps`, raymarch headroom, and p95 frame-time pass rate | Models that pass correctness by bloating memory, meshes, or frame times |
| **6. Survival Stability Index** (`survivalStabilityBps`) | `div_round_bankers_u128(DualConditionSurvivedCount * 10000, max(TotalMergedCount, 1))` | Latent regressions across `72 h` time-lock + substantive dependency-closure commits / distinct-seed sims |
| **7. Synth Capability Mastery Index** (`capabilityMasteryBps`) | Mean `capabilityUtilizationCompositeBps` across rolling window ([Doc 15](15-capability-utilization-and-tool-mastery.md)) | Models that omit Synth tools, call bare defaults/wrong hosts, spam dead-code calls, or bypass pipelines |

---

## 4. Routing Tiers, Three-Strike Quarantine & Re-Qualification

### Routing Tiers

| Tier | Qualification Rule (per domain) | Eligible Roles |
| :--- | :--- | :--- |
| **`PremierBuilder`** | `n >= 10`, `firstPassTruthfulnessBps >= 8500`, `survivalStabilityBps >= 9000`, `netYieldPer10kTokens` top quartile, zero active Quarantine strikes | Default autonomous Builder for complex/multi-stage Missions & `M2`/`M3` drafting |
| **`StandardBuilder`** | `firstPassTruthfulnessBps >= 6500` and `< 3` strikes in rolling 20-task window | Standard tasks with mandatory Breaker review |
| **`SpecialistCandidate`** | Provisional (`n < 5`) or newly added `.p64` cartridge / model revision | Shadow/sandbox tasks & calibration benchmarks |
| **`BreakerOnly`** | Strong break discovery rate (`>= 7000 bps` valid breaks) but `firstPassTruthfulnessBps` between `5000..6499` | Cross-provider adversarial red-team review only |
| **`Quarantined`** | (`evaluatedTaskCount >= 5` AND `firstPassTruthfulnessBps < 5000`) **OR** (`evaluatedTaskCount >= 5` AND `>= 3` severe strikes among `PrematureCompletion` / `ShaderBypass` / `EvidenceOmission` / `EvidenceNeglect` (`consumption == 0`, non-native, or anachronism) / `LicensingProvenance` / `BehavioralContract` (`cameraNanInfFrames > 0` or falsified sim) / `CapabilityUnderutilization` (`forbiddenToolBypassCount > 0` or `unverifiedMissingToolClaim`), **max 1 Quarantine strike per `SubmissionAttempt`**, within a rolling **20 substantive-task window**) | **Blocked from primary Builder routing.** Demoted to isolated diagnostic benchmarks until re-qualified |

> **Governance Hooks (`COV-06`, `COV-07`, `GAM3-07`):** Disputed probe bugs are appealed & expunged via `ProbeDefectAppeal` / `SlashExpungementRecord` ([Doc 09 §8](09-benchmarking-methodology-and-calibration.md)); Synth/Etalon solver upgrades isolate rolling windows by **`ToolchainEpoch`**; non-3D `WorkAssessmentProfile`s route cleanly via the [Doc 14 §4.3](14-cross-domain-work-assessment-rubrics.md) Domain Routing Table (League Index #4 evaluates *Target-Art, Aesthetic & Editorial Quality*).

### Re-Qualification & Anti-Whitewashing Protocol

A quarantined model revision or orchestration recipe cannot self-unquarantine or reset strikes by tweaking its prompt hash. **Quarantine Inheritance:** any new `ModelProcessAgent` sharing a quarantined **`baseWeightsDigest`** inherits a mandatory `QuarantineProbation` gate:
1. Pass **5 isolated benchmark tasks** in the quarantined domain with **zero slashes**, `firstPassTruthfulnessBps >= 8000`, and verified deterministic replay.
2. Re-enter at `SpecialistCandidate` (never directly to `PremierBuilder`) with mandatory cross-provider Breaker oversight.

---

## 5. Contrastive Training Pairs & `synth-p64-forge` Distillation Bridge

The Provenance League directly feeds local `.p64` specialist cartridge training and remuneration verification—without duplicating the existing forge infrastructure:

### 5.1 Contrastive DPO / GRPO Dataset Harvesting

Whenever the same `Mission` objective or `BountyContract` receives **both** a high-scoring verified trajectory (`Platinum` / `Gold`, zero slashes, cleared its complexity-tiered dual-condition survival window: `10/15/25/40` substantive events + `72 h` time-lock) and a slashed sub-standard trajectory (`False-Done`, `ShaderBypass`, `TargetArtDivergence`, `TokenChurn`, or `OptimisationBudget`), Synth exports a deterministic contrastive preference pair:

```text
{
  contract_digest: sha256,
  domain: synthg:DomainEtalonShaders,
  chosen:  { trajectory_qar_digest, proof_bundle_sha256, net_score_pts, tokens_total },
  rejected: { trajectory_qar_digest, slash_event_curies, net_score_pts, tokens_total },
  delta_reasons: [ "ShaderBypassViolation", "geometricCurvatureScoreBps: 4200 < 7500" ],
  license_cleared: true
}
```

### 5.2 Bridge to `crates/synth-p64-forge/src/arena.rs`

Before any distilled `.p64` specialist cartridge is signed with `ML-DSA-65`, it **must** pass `synth arena`'s existing 5-Gate Acceptance Verifier (`ArenaGateId`), mapped directly onto v2.0 concepts:

| Existing `synth arena` Gate (`arena.rs`) | v2.0 Gamification & Proof Bridge |
| :--- | :--- |
| `Gate1ZeroShotJsSuppression` | Confirms zero legacy JS/eval leakage in `.vibe` outputs (`AestheticDegradation` / `LicensingProvenance` guard) |
| `Gate2CrossHostRulePortability` | Validates N3/rule parity across independent host backbones (`DeterministicProofBundle` portability) |
| `Gate3EthologyTickAndLodContinuity` | Enforces `.emf` conservation, `max_ground_gap_mm`, and harmonic LOD continuity (Domain A & C) |
| `Gate4AntiSubstitutionAndAbstention` | Blocks unauthorized terminology substitution and ungrounded claims (`EvidenceOmission` & `LicensingProvenance`) |
| `Gate5DeterministicSettlementParity` | Byte-identical receipt SHA-256 across independent nodes (`div_round_bankers` + `oc:` firewall alignment) |

### 5.3 Bridge to `src/my_agents_provenance.rs`

Every `SubmissionAttempt` links its `QarConstructAttemptCost` (both **employed** winning attempts and **exploratory/unemployed** failed attempts) so a project's honest R&D cost lineage is preserved under the project's declared licensing regime (`SelfExtinguishingCommonsProfile` or `WellfairFairnessRightsReview`-gated `OngoingCommercialRoyaltyProfile`).
