# 16 — QualiaDB Formal Logic Engines & Non-Monotonic Geometry / Size Metrics

**Author / Architect:** Timothy Charles Holborn  
**Contact:** <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**Date:** 2 January 2027  
**Version:** 2.7 (Additive Specification — Non-Monotonic Target Bands & 12-Engine Algorithmic Referee)  
**License:** Copyright (c) 2027 Timothy Charles Holborn. Licensed under Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0) during active development, aligned with finite-recoupment Permissive Commons commercial licensing. Preserves the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## Executive Summary

Not every production metric is "bigger is better" or "smaller is better." If a scoring system blindly rewards the smallest file or fewest triangles, a stripped 12-triangle / 4 KB cube can outscore a richly crafted 68,400-triangle / 14.2 MiB Hero vehicle. Conversely, rewarding raw polygon count invites bloated geometry and wasted VRAM.

QualiaDB already ships a deep suite of formal logic, epistemic, argumentation, and statistical engines across `crates/qualia-core-db/src/modalities/` and Synth's catalog (`qualia.logic.*`, `qualia.epistemics.*`, `qualia.statistics.*`, `qualia.solvers.*`)—accessible directly through **N3Logic, SHACL, and VibeScript**.

This document defines:
1. **Four Canonical Metric Polarity Curves** (including non-monotonic **`TargetBandFuzzy`** "Goldilocks" envelopes and fidelity-gated **`ParetoRatioEfficiency`**) plus **`RepresentationMode`** so continuous Holographic `.10d` v2 fields and polygonal/hybrid meshes are evaluated fairly.
2. **Twelve Real QualiaDB Logic & Analytical Engines** wired into Synth's algorithmic Referee (SMT contract satisfiability, Type-1/Type-2 Fuzzy target bands, LTL/CTL temporal trace checking, Defeasible/Deontic norms, ASP closed-world closure, Jøsang Subjective Logic uncertainty fusion, Value-Based Argumentation, ATMS root-cause diagnosis, Paraconsistent conflict merging, STIT responsibility, NSGA-III Pareto, and Causal `do`-calculus / GEV tail / Conformal prediction).
3. **VibeScript + SHACL + N3Logic Authoring Pattern** showing how Referee rules invoke these engines deterministically with integer/`bps` outputs.

> [!IMPORTANT]
> **Egalitarian Meritocracy & Dual-Mode Separation:** All formal logic verdicts run deterministically with exact integer/`bps` outputs (`div_round_bankers_u128`). Slashing (`OptimisationBudgetViolation`, `BehavioralContractViolation`) applies **strictly to AI `ModelProcessAgent`s**, never to `values:NaturalPerson` (`did:qi`) creators. Conflicts or high uncertainty route safely to `PENDING_HUMAN_REVIEW`.

---

## 1. Non-Monotonic Geometry, Polygon/Triangle Count & File-Size Scoring ("Smallest File Does Not Win")

### 1.1 Four Canonical Metric Polarity Curves (`synthg:MetricPolarityCurve`)

| Polarity (`metricPolarityKind`) | Shape / Meaning | Canonical Examples |
| :--- | :--- | :--- |
| **`HigherIsBetter`** | Strictly reward higher values up to `10000 bps` / cap | `minSilhouetteIouBps`, `minMsSsimBps`, `arefInstDedupRatioBps`, `rdnaWavesPerSimd`, `capabilityUtilizationCompositeBps` |
| **`LowerIsBetter`** | Strictly penalize higher values (safety, defects, latency) | `cameraNanInfFrames == 0`, `frameTimeP95Us`, `raymarchMaxSteps < 32`, `nonRenderRatioBps`, `generalFlashPeakMilliHz < 3000` |
| **`TargetBandFuzzy`** *(Non-Monotonic)* | **"Goldilocks" trapezoidal / Type-2 fuzzy envelope** peaking at `10000 bps` inside `[sweet_low, sweet_high]`; shrinking *below* `sweet_low` reduces score to **`0`**! | `triCount`, `vertexCount`, `triDensityPerM2`, `payloadBytes` (file size), `texelDensityPxPerM`, `klodReductionRatioBps` |
| **`ParetoRatioEfficiency`** | Quality-per-resource ratio **strictly gated** behind `AllMandatoryGatesPassed` & minimum visual/behavioral fidelity floors | `fidelityPerMiBBps`, `fidelityPer10kTrisBps`, `fidelityPerMsBps` (tiny low-detail files are disqualified from winning efficiency!) |

### 1.2 Exact Integer-`bps` Trapezoidal Fuzzy Membership Formula

Grounded in QualiaDB's `modalities/fuzzy.rs` & `fuzzy_type2.rs`, evaluated in pure `u128` integer math with banker's rounding:

```text
// Four ordered bounds: hard_min <= sweet_low <= sweet_high <= hard_max
if val <= hard_min || val >= hard_max   ->     0 bps   (out-of-envelope FAIL -> Rule 24a)
if val in [sweet_low, sweet_high]       -> 10000 bps   (optimal peak; smaller gives 0 bonus!)
if val in (hard_min, sweet_low)         -> div_round_bankers_u128((val - hard_min) * 10000, sweet_low - hard_min)
if val in (sweet_high, hard_max)        -> div_round_bankers_u128((hard_max - val) * 10000, hard_max - sweet_high)
```

*Why this solves "smallest file wins":* A stripped 1,200-tri / 380 KB Hero shell falls below `hard_min` and scores **`0 bps`** (`OptimisationBudgetViolation` for AI). A rich 68,400-tri / 14.2 MiB Hero Ute sits inside `[sweet_low, sweet_high]` and scores **`10000 bps`**, beating both the stripped shell and a bloated 210k-tri / 60 MiB asset!

### 1.3 `RepresentationMode`: Continuous `HOLO` vs. Polygonal vs. Hybrid

Because Synth prioritizes Holographic `.10d` v2 (`HOLO` `0x0306`), polygon-count rules MUST respect how the asset is represented:

| `representationMode` | Primary Geometry / Complexity Check | Triangle Count Rule |
| :--- | :--- | :--- |
| **`AnalyticHoloProxy`** | `HOLO` `0x0306` present, `harmonic_lod_levels_k >= 4`, `geometricCurvatureScoreBps >= 8500`, `raymarchMaxSteps < 32` | Waived from polygon floor! Synthesized 12-triangle bounding-box proxy lens (`decode_load_10d`) is ideal |
| **`PolygonalMesh`** | Manifold watertight mesh, edge flow, `KLOD0 → KLOD3` step ratios, `triDensityPerM2` | Full `TargetBandFuzzy` envelope on `triCount`, `vertexCount`, and `triDensityPerM2` |
| **`HybridHoloMesh`** | `HOLO` `0x0306` continuous fields + polygonal/articulated `SKL2` shell (e.g., vehicles, rigged fauna, enterable buildings) | `TargetBandFuzzy` envelope scaled to articulated/shell scope + `HOLO` harmonic field check |

### 1.4 Canonical Geometry & File-Size Target-Band Table (`PolygonalMesh` / `HybridHoloMesh`)

| Complexity Tier | `triCount` `[hard_min, sweet_low, sweet_high, hard_max]` | `payloadBytes` (`.10d` MiB) `[hard_min, sweet_low, sweet_high, hard_max]` | `triDensityPerM2` (sweet) | `texelDensity` (`px/m` @ 2K) | `KLOD0→KLOD3` reduction |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **`TierS_Micro`** (Prop) | `[100, 400, 6_000, 18_000]` | `[0.05, 0.25, 4, 16]` MiB | `400 – 4,000` | `512 – 1024` | `>= 6000 bps` |
| **`TierM_Standard`** | `[1_500, 6_000, 35_000, 80_000]` | `[0.5, 1.5, 12, 32]` MiB | `800 – 6,000` | `512 – 1024` | `>= 6500 bps` |
| **`TierL_Hero`** | `[15_000, 35_000, 120_000, 220_000]` | `[2, 4, 32, 64]` MiB | `2,000 – 15,000` | `1024 – 2048` | `>= 7000 bps` |
| **`TierXL_Chronicle`** | `[40_000, 90_000, 280_000, 400_000]` | `[8, 16, 96, 128]` MiB | `3,000 – 25,000` | `1024 – 2048` | `>= 7500 bps` |

*(For `production16` default cap, `hard_max` never exceeds Synth's `400,000` tris / `200,000` verts leaf cap or `128 MiB` ring cap; `exhibit` permits lossless higher caps up to `512 MiB` ring.)*

---

## 2. Twelve Real QualiaDB Logic, Epistemic & Statistical Engines

```mermaid
flowchart TD
    C["ProjectContract + Target Bands\n(requirements.q42.yaml)"] --> SMT["1. CDCL / SMT & E-Graph\nPre-Flight Satisfiability Proof"]
    SMT -->|UNSAT: warn Steward| ERR["Contradictory Spec Caught\nBefore Spending Tokens"]
    SMT -->|SAT: valid contract| RUN["Artifact + Lightbox + B1-B14 Traces\n+ Tool Trace"]
    RUN --> FZ["2. Type-1/Type-2 Fuzzy\n(TargetBandFuzzy)"]
    RUN --> LTL["3. LTL/CTL Timed Automata\n(B1-B14 Trace Proofs)"]
    RUN --> ASP["4. ASP / Stratified Datalog\n(Closed-World Completeness)"]
    RUN --> DEF["5. Defeasible & Deontic\n(Waivers vs. Hard Norms)"]
    RUN --> ATMS["6. Abductive ATMS\n(Minimal Root-Cause De-Dup)"]
    RUN --> STIT["7. STIT Agency & Responsibility\n(Human vs. AI & Blast-Radius)"]
    FZ --> SL["8. Jøsang Subjective Logic (b,d,u,a)\n& GUM Uncertainty Fusion"]
    LTL --> SL
    ASP --> SL
    DEF --> PARA["9. Paraconsistent Conflict Merge\n(Non-Explosive -> Human Review)"]
    SL --> VAF["10. Value-Based Argumentation\n(Size vs. Quality & Appeals)"]
    SL --> NSGA["11. NSGA-III Pareto & MOBO\n(Fidelity-Gated Frontier)"]
    RUN --> STAT["12. Causal do-Calculus, GEV Tail\n& Split Conformal Bounds"]
    VAF --> SC["DeliveryScorecard + Provenance League\n(PENDING_HUMAN_REVIEW)"]
    NSGA --> SC
    ATMS --> SC
    STIT --> SC
    STAT --> SC
```

| # | QualiaDB Engine | Real Module / Morphism / MCP Tool | Role in Synth Scoring & Benchmarking |
| :-: | :--- | :--- | :--- |
| **1** | **Type-1 / Type-2 Fuzzy Logic & Quantifiers** | `modalities/fuzzy.rs`, `fuzzy_type2.rs`, `fuzzy_quantifiers.rs`, `fuzzy_rdf_schema.rs` | Scores non-monotonic `TargetBandFuzzy` envelopes for `triCount`, `vertexCount`, `payloadBytes`, `texelDensity`, and `KLOD` ratios |
| **2** | **Multi-Objective Pareto / NSGA-III & MOBO** | `qualia.solvers.optimize_multiobjective_pareto_nsga3_and_mobo` | Exact non-dominated frontier ranking across Fidelity, Geometry/Size Efficiency, Performance, Streaming & Capability Mastery |
| **3** | **CDCL / SMT & Relational E-Graphs** | `qualia.logic.solve_cdcl_smt_and_egraph_arena`, `saturate_relational_egraph_and_smt_theories` | **Pre-flight `ContractSatisfiabilityProof`** (catches impossible specs like `triCount <= 500` + `silhouette >= 9800` before spending tokens!) + shader equivalence |
| **4** | **LTL / CTL Temporal Logic & Timed Automata** | `modalities/temporal_ltl.rs`, `ctl.rs`, `qualia.logic.model_check_ltl_ctl_and_timed_automata`, `evaluate_modality("ltl")` | Formal temporal verification of `B1`–`B14` traces (e.g., `G(camera_clip == 0 ∧ nan == 0)`, `G(throttle → F[<=500ms](vel > 0))`, `G(hop_takeoff → (airborne U (landed ∧ sink == 0)))`) |
| **5** | **Defeasible & Deontic Logic** | `modalities/defeasible.rs`, `deontic_compose.rs`, `meta_deontic.rs`, `n3_deontic_bridge.rs`, `qualia.logic.resolve_defeasible_deontic_obligation_permission_norms`, `deontic_govern` | Formalizes Obligations (`O`), Permissions (`P`), Prohibitions (`F`), defeasible `CapabilityWaiver` / `CreativeIntentProfile` exceptions vs. indefeasible licensing/`PENDING_HUMAN_REVIEW` |
| **6** | **Answer Set Programming (ASP) & Stratified Datalog** | `modalities/asp.rs`, `qualia.logic.evaluate_stratified_datalog_and_answer_set_programming`, `evaluate_modality("asp")` | True closed-world negation-as-failure (`not verified(X)`) for universal `CommonsNeighborhoodSet` checks, `Required` capability coverage, and transitive `AREF` closure |
| **7** | **Jøsang Subjective Logic & GUM Uncertainty** | `qualia.epistemics.fuse_josang_subjective_logic_dependent_sources`, `modalities/evidential_etau.rs`, `trace_vim_gum_metrological_calibration_uncertainty` | Fuses dependent probes into integer-`bps` `(belief b, disbelief d, uncertainty u, base_rate a)` with `b + d + u == 10000` (distinguishes proven-good, proven-bad, and high-uncertainty needing Steward review) |
| **8** | **Value-Based & Bipolar Argumentation** | `modalities/argumentation/vaf.rs`, `bipolar.rs`, `dialectical.rs` | Formal dialectical adjudication of Quality-vs-Size trade-offs and `ProbeDefectAppeal`s (`COV-06`), emitting readable attack/support trees |
| **9** | **Abductive Reasoning & ATMS** | `modalities/abductive/atms.rs`, `qualia.epistemics.stress_test_premise_fragility_and_abductive_hypotheses` | Minimal root-cause diagnosis collapsing correlated symptom failures into root causes (powers `GAM3-02` Root-Cause De-Duplication!) |
| **10** | **Paraconsistent Logic** | `evaluate_modality(modality="paraconsistent")` | Non-explosive merging of contradictory multi-probe or multi-reviewer evidence, routing real conflicts cleanly to `PENDING_HUMAN_REVIEW` |
| **11** | **STIT Agency & Responsibility Logic** | `modalities/stit.rs`, `responsibility.rs` | Separates natural-person moral authorship (`values:NaturalPerson`) from AI instrumental causation (`ModelProcessAgent`) and upstream vs. downstream `AREF` blast-radius responsibility (`COV-08`) |
| **12** | **Causal `do`-Calculus, GEV/GPD Tails & Split Conformal Prediction** | `qualia.statistics.discover_causal_dag_and_estimate_do_calculus_effects`, `fit_extreme_value_gev_gpd_and_vine_copulas`, `calibrate_split_adaptive_conformal_prediction_sets` | Distribution-free confidence bounds on Golden Baseline deltas, GEV `p99` frame-spike tails, and causal proof that an invoked Synth tool drove observed fidelity/perf gain (`HACK-03`) |

---

## 3. Authoring via SHACL + N3Logic + VibeScript

QualiaDB's `crates/vibe` supplies first-class `law` declarations, dimensional SI `quantity` types, and `capability.invoke` bindings to the engines above. SHACL integrates via `validate_shacl`, `shacl_route`, and `shacl_degrade_violations` (gracefully degrading non-safety checks when running offline/constrained):

```vibe
// Referee check inside synth_produce_present / synth-gamification logic_analysis.rs
law triangle_band_ok(tri_count, band) {
    // Non-monotonic TargetBandFuzzy: smallest stripped mesh scores 0 bps!
    band.membership_bps >= 5000
}

let sat = capability.invoke("qualia.logic.solve_cdcl_smt_and_egraph_arena", {
    constraints: contract_constraints,
    mode: "check_sat"
})

let ltl = capability.invoke("qualia.logic.model_check_ltl_ctl_and_timed_automata", {
    trace: sim_trace,
    formulas: [
        "G(camera_clip == 0 && camera_nan == 0)",
        "G(throttle -> F[<=500ms](vel_mm_s > 0))",
        "G(hop_takeoff -> (airborne U (landed && sink_mm == 0)))",
        "G(door_open_cmd -> F[<=1500ms](door_mrad >= 1047 && sweep_collisions == 0))"
    ]
})

let opinion = capability.invoke("qualia.epistemics.fuse_josang_subjective_logic_dependent_sources", {
    opinions: [visual_op, behavioral_op, capability_op, triage_op]
})
```

---

## 4. Enhanced Scorecard & Benchmark Readout Example

```text
--------------------------------------------------------------------------------
6. GEOMETRY / SIZE TARGET BANDS & QUALIADB FORMAL LOGIC (v2.7, Doc 16)
   Representation Mode: HybridHoloMesh  |  SMT Contract Pre-Flight: [✓ SAT]
   - triCount (Hero [15k, 35k, 120k, 220k]):   68,400 tris   -> 10000 bps [SWEET]
       (counter-example: stripped 1,200-tri shell            ->     0 bps [FAIL])
   - payloadBytes (.10d [2, 4, 32, 64] MiB):   14.2 MiB      -> 10000 bps [SWEET]
       (counter-example: stripped 0.38 MiB shell             ->     0 bps [FAIL])
   - Fidelity-Gated Pareto Ratios (post-gate): 636 bps/MiB | 1319 bps/10k tris
   - LTL / CTL Temporal Trace Proofs:          4 / 4 satisfied (Rule 24b OK)
   - Jøsang Subjective Opinion (b,d,u,a):      (b:9120, d:240, u:640, a:5000) [SUM=10000]
   - ATMS Minimal Root-Cause Count:            0 (Attempt #1 collapsed 4 symptoms -> 2 causes)
   - Value-Based Argumentation Verdict:        SUPPORTED (no blocking attacks)
   - GEV Frame-Time Tail (p99) / Conformal:    14,800 us (< 16,667) | [8840..9210 bps]
   - NSGA-III Pareto Status:                   NON-DOMINATED (Frontier Rank 1)
--------------------------------------------------------------------------------
```

---

## 5. Cross-References

- Domain A/D/E optimisation benchmarks: [`03-optimisation-and-quality-benchmarks.md`](03-optimisation-and-quality-benchmarks.md)
- Visual Guidance Cards, `B1`–`B14` Behaviors & Delivery Scorecards: [`13-visual-guidance-cards-behaviors-and-scorecards.md`](13-visual-guidance-cards-behaviors-and-scorecards.md)
- Capability Utilization & Causal Ablation Anti-Cheat: [`15-capability-utilization-and-tool-mastery.md`](15-capability-utilization-and-tool-mastery.md)
- Canonical ontology & Rules `24a`/`24b`: [`ontology/synth-gamification.n3`](ontology/synth-gamification.n3), [`ontology/synth-gamification.shacl.ttl`](ontology/synth-gamification.shacl.ttl), [`ontology/synth-scoring-rules.n3`](ontology/synth-scoring-rules.n3)
