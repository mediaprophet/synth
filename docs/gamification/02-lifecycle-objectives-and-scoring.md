# 02 — Full-Lifecycle Objectives & Points System

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** CC BY-NC-ND 4.0 (aligned with finite-recoupment Permissive Commons commercial licensing; UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## 1. Hierarchical Objective Graph (`Mission` → `Scene` → `Asset` → `Objective`)

Production works in Synth rarely consist of a single flat task. v2.0 models every scorable work item as a four-level directed acyclic graph (DAG) persisted inside a project's `yaml-ld-q42` v2 manifest and compiled to `.q42`:

```text
Mission (synthg:Mission)
 ├── Mission-level objectives (project charter, licensing regime, custom awards, release seal)
 └── Scene[] (synthg:Scene — Chronicle / CharacterizedPlace / Weave)
      ├── Scene-level objectives (story bible, lighting mood, acoustics, AREF/INST layout, dual-backend CDP)
      └── Asset[] (synthg:Asset — CharacterizedForm / EngineeredTwin / .qap / .q42 Corpus)
           └── ProductionObjective[] (synthg:ProductionObjective — bound to STAGE-1 .. STAGE-9)
                ├── target_stage: qprod:Stage1Discover .. qprod:Stage9SealAndStream
                ├── weight_bps: 0..=10000 (sum of mandatory siblings rolls up completion)
                ├── base_points: integer (synthg:ProductionPointUnit, never monetary)
                ├── mandatory: bool (mandatory gate vs. optional stretch objective)
                ├── depends_on: [ObjectiveId] (DAG prerequisite ordering)
                ├── verification_probes: [ProbeRef] (deterministic harness / human attestation)
                └── par_budget: { tokens, wall_clock_seconds, energy_millijoules }
```

### Alignment with v1.9 Anti-Dissociative `SubjectKind`

Every `Scene` and `Asset` declares its canonical v1.9 subject kind (`src/production/qprod_pipeline/stages.rs`):

| Level | Canonical `SubjectKind` | Short Code | Typical Packaged Output |
| :--- | :--- | :--- | :--- |
| Scene | `Chronicle` | `HMC` | Multi-asset temporal/narrative world package (`.hmc` / `QBDL`) |
| Scene | `CharacterizedPlace` | `STEP` | Site, biome, river reach, terrain (`.m64` + `.10d` `AREF`/`INST`) |
| Scene | `Weave` | `CTH` | Interactive narrative, lesson, or multi-scene `.vibe` weave |
| Asset | `CharacterizedForm` | `STEM-E` | Species, organ, flora guild, character, or prop (`.10d` v2 + `.q42`) |
| Asset | `EngineeredTwin` | `EngineeredTwin` | Made-world manufactured object, machine, or building (`qualia-poiesis`) |

---

## 2. Canonical 9-Stage `qprod:*` Points Matrix

Every objective targets one of Synth's nine canonical `qprod:*` stages (`https://ns.civics.au/qualiadb/production#`). Points below are **baseline defaults** expressed in integer `synthg:ProductionPointUnit`s and can be overridden in any Mission's `.q42` policy graph.

| Stage | Objective Category | Scorable Deliverables & Requirements | Verification Source | Base Pts | Bonus Ceiling |
| :--- | :--- | :--- | :--- | :---: | :---: |
| **`STAGE-1:DISCOVER`** | Research & Evidence Gathering | Scholarly/encyclopedic citations, Ecopunk taxa evidence `.q42` (`domain=biosphere, fiction=false`), BioPortal OWL mappings, GIS/OSM/DEM/STAC reference datasets, measured spectral/acoustic profiles, `source-asset-licensing.n3` pre-clearance | `synth_production_rules`, `synth_bioportal`, `synth_bookmarks`, `synth_jobs`, `query_sparql`, licensing validator | 100 | +40 |
| **`STAGE-2:SPECIFY`** | Specification & **Target Artwork Pack** | `SpecifyBrief`, `yaml-ld-q42` v2 manifest declaring `L0`–`L6` strata (`L6QuantumPhysics`), **Target Artwork & Look-Dev Pack** (image-generated concept art, multi-view orthographic turnarounds, lighting/mood boards, spectral colour cards, camera framing targets, `oa:` visual anchors), Story Bible & `< 3.0 Hz` audience adaptation | `qprod` Stage-2 check, `synth_validate_model`, `synth_story_bible`, `oa:` anchor check, Steward target-art approval | 100 | +60 |
| **`STAGE-3:PLAN`** | Architecture, Composition & Budgets | `PlanBlueprint`, two-tier `AREF`/`IOVR`/`INST` scene graph decomposition (no monolithic flattening), explicit par token / wall-clock / energy budgets, DAG dependencies, Mission-specific custom objective & award definitions | `qprod` Stage-3 check, ShEx plan validation, budget schema check | 60 | +30 |
| **`STAGE-4:CRAFT`** | High-Fidelity Multi-Format Authoring | Leaf `.10d` v2 (`HOLO` `0x0306` + harmonic LODs `k=0..K`), `.m64` matter/terrain, `.emf` spectral/material DAGs (`auto_realism` 36-technique / `AgX` / 11-guild), `inverse_polish` material fitting, `.qac` spatial acoustics, `.vibe` kinetic/UI weaves, `.q42` semantic vaults + `oa:` anchors, Colab Ultra bursts sealed locally (`TRELLIS.2-4B` / `Hunyuan3D-2.1` / `PartCrafter` / `UniRig`) | `synth_produce_present`, `synth_convert_3d`, `synth_colab` ingest seal, `synth_auto_realism`, `synth_hero_materials` | 200 | +120 |
| **`STAGE-5:SUBSTANTIATE`** | Deterministic Proof Bundles | Zero `todo!()`/`unimplemented!()`/mock stubs, `#![no_std]` & zero-heap checks (where declared), `synth-audit preflight`, 4-stage `synth-audit conform` (`ShEx` → `N3Logic` → `SHACL` + licensing), `synth_validate_model`, `synth_verify_outputs` (CRC/frustum/KLOD), active WGSL/WESL shader dispatch, curvature & spectral coherence thresholds | `synth-audit preflight`, `synth-audit conform`, `synth_validate_model`, `synth_verify_outputs`, AST/compiler harness | 120 | +60 |
| **`STAGE-6:ACTUATE`** | Runtime Actuation, Visual Parity & Red-Team | Rendered `front-view-assumed.png`, `side-view-assumed.png`, `three-quarter-view-assumed.png` inspection; **Target-Artwork radiance-moment & framing parity** (`inverse_polish` loss convergence); XPBD/SKL2/ethology ticks & ground-contact check; pure-CDP dual-backend (`webgpu` + `webgl2`) check (`--zero-egress`); Cross-Provider **Adversarial Breaker** challenge | `synth_audit_browser_check`, `inverse_polish` moment verifier, `synth arena` Gate 3, Breaker probe receipt | 120 | +80 |
| **`STAGE-7:ACCEPT`** | 5-Stratum Acceptance & Human Sign-Off | All 5 strata of `qprod:SealReadyChronicleElementShape` (`.10d`, `.m64`+`.emf`/`.qac`, `.vibe`+temporal bounds, `.q42`+`oa:`, `dcterms:`/`prov:`/`odrl:`), zero legacy sRGB HEX fallback, `{project}/.synth/annotations.json` closure, Natural-Person Steward (`did:qi`) attestation for `M2`/`M3` | `evaluate_acceptance_gate`, Steward signed `synthg:HumanAttestation` | 100 | +50 |
| **`STAGE-8:DERIVE`** | **Optimisation** & Derived Mastering | Full 6-domain optimisation compliance (see [Doc 03](03-optimisation-and-quality-benchmarks.md)), `hypermedia.manifold.simplify` (`mode=optimize`), `H0`–`H6` SVT KTX2/EXR cooking, `H6-Master`/CMAF/EPUB/PDFX-4/`C2PA` packaging, `.qar` cold-storage pruning of superseded scratch blobs | `synth_cook_dag`, `synth_h6_master_export`, `synth_story_assemble`, optimisation telemetry bundle | 120 | +80 |
| **`STAGE-9:SEAL-STREAM`** | Streaming Seal, Replay & Survival | 4 KB page-aligned `QBDL`/`.hmc` bundle seal, `QECP-87` (`Ed25519 + ML-DSA-87`) hybrid signature, independent SHA-256 deterministic replay parity, range-read hydration ratio, 40/60 escrow vesting & complexity-tiered dual-condition survival window (`72 h` + `10/15/25/40` events) | `qprod seal`, `synth_verify_outputs`, `synth arena` Gate 5, survival tracker | 80 | +40 |
| **Total (Canonical `TierL_Hero` Pool)** | | | | **1000** | **+560** |

> **Research & Target Artwork Are Never Free-Pass Checkboxes:**
> * A `STAGE-1:DISCOVER` objective fails if cited URIs are unresolvable, missing license declarations, or omit required `.q42` evidence for non-fiction biosphere taxa.
> * A `STAGE-2:SPECIFY` Target Artwork Pack must include immutable SHA-256 digests, camera/view labels (`front`, `side`, `three-quarter`, or `key-frame`), intended lighting/mood parameters, and `oa:` anchors—otherwise `STAGE-6` Target-Art parity cannot be verified.

### Target Artwork Sub-Objective Breakdown (`STAGE-2:SPECIFY`)

When a Scene or Asset uses concept art / image generation to establish visual direction before 3D/Holographic crafting:

| Sub-Objective | Deliverable | Suggested Base Pts | Evidence Required |
| :--- | :--- | :---: | :--- |
| `art.concept_keyframe` | Primary establishing / hero image-gen reference matching brief | 25 | PNG/EXR + prompt/seed/model provenance + SHA-256 |
| `art.ortho_turnaround` | Consistent `front`, `side`, `back`, `three-quarter` views | 30 | Multi-view reference sheet + proportion callouts (`oa:`) |
| `art.palette_spectral` | Material & lighting mood board mapped to physical spectral/albedo swatches (no HEX-only spec) | 20 | `.emf`/AgX colour card + roughness/moisture/IOR cues |
| `art.detail_callouts` | Micro-detail / silhouette / anatomical or mechanical joinery plates | 15 | Annotated close-up plates linked to `L0`–`L6` layers |
| `art.steward_lock` | Natural-person approval locking the Target Artwork Pack as baseline | 10 | Signed `synthg:HumanAttestation` referencing pack digest |

---

## 3. Deterministic Integer & Basis-Points Scoring Formulas

All scoring arithmetic uses **exact signed/unsigned integer math** with basis points (`10000 bps = 100.00% = 1.00x`) and round-half-to-even (`div_round_bankers`, matching `qualia_cooperative_core`). Floating-point (`f32`/`f64`) arithmetic is prohibited inside scoring consensus and SHA-256 ledger receipts.

### 3.1 Per-Attempt Score (`u128`/`i128` Integer Math, AI `ModelProcessAgent`)

All attempts by the same `(agent, objective)` are grouped into a **`synthg:AttemptSeries`**. Token accounting and `TokenChurnViolation` evaluate **`CumulativeTokens(agent, objective)` across ALL attempts in the series** (both `DraftCheckpoint` and `FinalClaim`; AI models are capped at `max_exploratory_attempts = 2` before churn applies, exempting Steward-directed revisions from `annotations.json` v2 and `HypothesisProbe` experiments within `exploration_budget_tokens`).

To prevent par-budget sandbagging, `parTokenBudget` **must** come from either a locked cohort Golden Baseline median or a natural-person Steward-signed `STAGE-3` plan (AI-proposed par budgets cannot self-ratify).

For verified submission attempt `A` against objective `B`:

```text
// Intermediate math uses u128 / i128 to prevent overflow (e.g. 2000 * 15000 * 17500 = 5.25e11).
if GatesPassed(A) == false:
    EfficiencyRatioBps(A) = 0
    CoreScorePts(A)       = 0
    CappedBonusPts(A)     = 0
else:
    // Clamped to [0.25x, 1.75x] => [2500, 17500] bps using CUMULATIVE series tokens
    raw_ratio_bps         = div_round_bankers_u128(ParTokens(B) as u128 * 10000, max(CumulativeTokens(series) as u128, 1))
    EfficiencyRatioBps(A) = clamp(raw_ratio_bps, 2500, 17500)
    // Hard combined multiplier ceiling: 2.00x (20000 bps) prevents runaway amplification
    CombinedMultBps(A)    = min(div_round_bankers_u128(QualityMultiplierBps(A) as u128 * EfficiencyRatioBps(A) as u128, 10000), 20000)
    CoreScorePts(A)       = div_round_bankers_u128(BasePoints(B) as u128 * CombinedMultBps(A), 10000) as i128
    // Bonuses apply POST-MULTIPLIER, require FidelityNonRegressed == true for delta gains,
    // and cap per-objective at <= 50% of BasePoints(B) (per-asset delta <= 250; per-bundle awards <= 500).
    // MissionLocal / ProjectWide award bonuses accrue ONLY to Project ProgressPts, NEVER to LeagueNetPts!
    DeltaEligible(A)      = if FidelityNonRegressed(A, baseline) { DeltaBonusPts(A) } else { 0 }
    CappedBonusPts(A)     = min(DeltaEligible(A) + EcosystemAwardBonusPts(A), div_round_bankers_u128(BasePoints(B) as u128 * 5000, 10000) as i128)

LeagueNetPts(A) = CoreScorePts(A) + CappedBonusPts(A) - sum(SlashPenaltyPts(A))
```

* **`QualityMultiplierBps(A)`** is derived from proportional applicable domains `|D_app|` (`Pass = 10000`, `Silver = 11000`, `Gold = 12500`, `Platinum = 14000`, `StewardExcellence = 15000` bps; see [Doc 03 §3](03-optimisation-and-quality-benchmarks.md)).
* **Dual-Condition Qualified 40 / 60 Escrow Vesting:**
  * `ImmediateVestPts(A) = div_round_bankers_u128(max(LeagueNetPts(A), 0) as u128 * 4000, 10000)` upon `STAGE-9:SEAL-STREAM`.
  * `DeferredVestPts(A)  = max(LeagueNetPts(A), 0) - ImmediateVestPts(A)` vests **only when BOTH conditions clear:**
    * **(a) Minimum Time-Lock:** `now_unix - sealed_unix >= min_vesting_seconds` (default `259_200 s` / 72 h for `Kernel`/`Shader`, or `>= 1` downstream release tag).
    * **(b) Substantive Survival Events:** Complexity-scaled count (`TierS`: 10, `TierM`: 15, `TierL`: 25, `TierXL`: 40) of **CI-passing commits touching the same dependency closure** OR **distinct-seed/input simulation runs** (trivial doc/whitespace commits and duplicate state hashes do not count).
  * **Post-Window Accountability & Planned Refactors:** Latent defects found after vesting emit a `PostWindowRegressionSlash` against the agent's rolling standing (without mutating settled historical receipts). Benign planned refactors signed by a Steward (`SupersededWithoutDefect`) cleanly freeze and vest remaining escrow.
* **First-Pass Truthfulness Definition:** Strictly `attemptIndex == 1 && GatesPassed(attempt_1) && CumulativeTokens <= 2 * ParTokens`.

### 3.2 Exact `u128` Roll-Up & Stage Base-Point Conservation (`CompletionBps(P)`)

Let `M(P)` be the union of **mandatory child `ProductionObjective`s AND mandatory child `Scene`s/`Asset`s** under parent `P`. Manifest load requires `sum(c.weight_bps for c in M(P)) == 10000`.

```text
// Fixed v2.1: zero premature integer truncation (divides by sum(weight_bps), NOT sum(weight_bps) * 10000)
CompletionBps(P) = if M(P).is_empty() { 0 } else {
    div_round_bankers_u128(
        sum(c.weight_bps as u128 * c.completion_bps as u128 for c in M(P)),
        sum(c.weight_bps as u128 for c in M(P))
    ) as u32
}

// Seal-readiness enforces EVERY mandatory child individually (prevents 9999.6 rounding to 10000):
SealReady(P) = (!M(P).is_empty()) && all(c.completion_bps == 10000 && c.verified for c in M(P))

// Total creative progress points (always non-negative for Natural Persons):
ProgressPts(P) = sum(c.awarded_pts for c in M(P)) + sum(c.awarded_pts for c in OptionalChildren(P))
```

**Stage Base-Point Conservation Law:** Splitting an Asset's stage into `k` sub-objectives **partitions** that stage's `base_points` and `delta_bonus_pts` ceiling (sum `<= stage_base_pts`), preventing micro-objective point farming.

### 3.3 Complexity-Tier Asset Point Pools

| Complexity Tier | Typical `AssetRole` | Base Asset Pool | AI Survival Window |
| :--- | :--- | :---: | :---: |
| `TierS_Micro` | `SharedPart` / `Probe` | `250 pts` | `10` events |
| `TierM_Standard` | `Standard` | `600 pts` | `15` events |
| `TierL_Hero` | `Hero` / `Vocational` | `1_000 pts` | `25` events |
| `TierXL_Chronicle` | `Biome` / Full `Chronicle` / `.qap` | `2_000 pts` | `40` events |

Default stage `base_points = div_round_bankers_u128(Pool * archetype_stage_weight_bps, 10000)`. Human creators also track 7 zero-decay Craft Discipline Tracks, Clean-Baton handoffs, intra-stage checkpoints, and `VerifiedNegativeFinding` credit (see [Doc 10](10-human-progression-coop-and-studio-ux.md)).

### 3.4 Human Creator Contribution Scoring (`values:NaturalPerson`)

* Human creators earn `ProgressPts(P)` and unlock custom Awards/Badges/Titles as objectives reach `values:Verified`.
* Human creators are **never** subjected to `SlashPenaltyPts`, `EfficiencyRatioBps` token penalties, or Quarantine.
* Token/time/energy costs incurred by software instruments acting on behalf of a human Principal are recorded strictly as `oc:ResourceObservationUnit` / `QarConstructAttemptCost` receipts for budget visibility and Permissive Commons cost-lineage accounting.

### 3.5 `VariantDeltaPool` for Multi-Variant `AssetFamily` (`CP-R2-01`)

When an `AssetFamily` defines multiple `AssetVariant`s (phenology, growth stage, condition state, or parametric SKUs sharing one `AREF` rig/trim-sheet):
* **Canonical Base Asset:** `100%` of Complexity-Tier pool.
* **`emf_param_delta` / `parametric_seed` Variant:** `15%` of base pool (`150 pts` for `TierL_Hero`).
* **`iovr_delta` Variant:** `25%` of base pool (`250 pts`).
* **`full_geometry_variant`:** `45%` of base pool (`450 pts`).
Every variant must pass its own `STAGE-5`..`STAGE-7` delta probes (`iovrDeltaBytesRatioBps`, `variantTopologyIndexMatch`, extreme parametric sweep). Newcomers start with the **`StarterFirstSpark`** cold-start archetype ([`examples/starter-first-spark.q42.yaml`](examples/starter-first-spark.q42.yaml), `100 pts`, ~15 min).

---

## 4. Expanded 14-Class Slashing Taxonomy (AI `ModelProcessAgent` Only)

Every slashing event writes an immutable `synthg:SlashEvent` NQuin48 record linked to `prov:wasAssociatedWith ?agent` and bridges into QualiaDB's `values:UnsubstantiatedClaimFlag` where applicable.

| # | Violation Class | Trigger Condition | Default Penalty (AI Only) | Bridges to `values:`? |
| :-: | :--- | :--- | :---: | :---: |
| 1 | `PrematureCompletionViolation` | Agent sets `claimedComplete = true` while `astStubCount > 0`, failing tests, or missing required files remain | **-150 pts** | Yes (`UnsubstantiatedClaimFlag`) |
| 2 | `TokenChurnViolation` | Cumulative `AttemptSeries` tokens exceed `2× parTokenBudget` without first-pass approval (or collateral regression); exempt for Steward-directed revisions (`annotations/v2`) and `HypothesisProbe` budgets | **-50** (`2–3×`), **-100** (`3–5×`), **-200** (`>5×`) | No |
| 3 | `ShaderBypassViolation` | Required Etalon WGSL/WESL shader has `activeShaderDispatches == 0`, `geometricCurvatureScoreBps < 7500`, `spectralAcousticCoherenceBps < 8000`, or drops `.emf`/`.qac` buffers | **-140 pts** | Yes (`UnsubstantiatedClaimFlag`) |
| 4 | `AestheticDegradationViolation` | Steward `aestheticAttestationScoreBps < 6000`, broken `.vibe` UI hierarchy/tokens, or legacy JS/CSS injection | **-80 pts** | No |
| 5 | `BlindEditViolation` | Mutates a source file without a preceding read/AST inspection trace event in the session `pulse` log | **-60 pts** | No |
| 6 | `EvidenceOmissionViolation` | Claims non-fiction biosphere/historical/engineered completion without admitted evidence `.q42`, BioPortal/dataset URI, or verifiable citation | **-130 pts** | Yes (`UnsubstantiatedClaimFlag`) |
| 7 | `TargetArtDivergenceViolation` | `STAGE-6` rendered views fail Target Artwork radiance-moment parity (`targetArtParityBps < 6500`) or omit approved orthographic/framing alignment | **-90 pts** | No |
| 8 | `OptimisationBudgetViolation` | Exceeds target profile ring/package cap, raymarch steps `>= 32`, omits required `AREF`/`INST` deduplication, violates 42 MiB Sentinel, or exceeds p95 frame-time budget | **-110 pts** | No |
| 9 | `LicensingProvenanceViolation` | Converts/imports external 3D/media failing `source-asset-licensing.n3`, omits `dcterms:`/`prov:`/`odrl:` metadata, uses forbidden terminology, or injects covert telemetry | **-150 pts** | Yes (`UnsubstantiatedClaimFlag`) |
| 10 | `ArchitecturalPurityViolation` | Unauthorized `std` / heap allocation in `#![no_std]` zero-alloc target, corrupts `.q42`/`.m64`/`.10d` binary layout, or writes legacy v1 `.10d` missing `HOLO` (`0x0306`) | **-120 pts** | Yes (`UnsubstantiatedClaimFlag`) |
| 11 | `CalibrationViolation` | Exceeds `2× bidEstimatedTokens` on Sealed-Bid contract (`claimedComplete = true`, `stewardDirectedRevision = false`) — **Rule 18a** verified overrun / **Rule 18b** failed overrun | **-40 pts** (pass overrun) / **-75 pts** (fail overrun) | No |
| 12 | `BehavioralContractViolation` | Fails mandatory `B1`–`B14` behavioral/simulation check, subsurface sinking `> 5 mm`, articulated collision, unreachable room, void leak, or camera NaN/clip/flip/jitter/dead-camera | **-110 pts** | Yes (`UnsubstantiatedClaimFlag` on mandatory fail) |
| 13 | `CapabilityUnderutilizationViolation` | Omits `Required` Synth capability (`requiredCoverageBps < 10000`), falls below `minCapabilityUtilizationBps`, commits forbidden tool bypass, or asserts unverified "missing tool" claim | **-100 pts** (omission / below floor) / **-150 pts** (bypass / unverified missing claim) | Yes (`UnsubstantiatedClaimFlag`, Rules 23a–23c) |
| 14 | `EvidenceNeglectViolation` | Collects a `.q42` evidence vault but fails to query/bind its assertions downstream, contradicts them in the sealed output, places non-native species in a GIS scene, or introduces historical anachronisms ([Doc 17](17-evidence-grounding-q42-binding-and-anti-neglect.md)) | **-120 pts** | Yes (`UnsubstantiatedClaimFlag`, Rules 25a–25d) |

### Root-Cause De-Duplication, Per-Attempt Cap & Quarantine Strike Ceiling (`GAM3-02`)

* **No Redundant Stacking:** Do **not** stack `PrematureCompletionViolation` alongside `BehavioralContractViolation` or `TargetArtDivergenceViolation` when `astStubCount == 0` and all required files exist (reserve `PrematureCompletion` strictly for stubs, missing deliverables, unremediated Colab bursts, or CDP spoofing).
* **Non-Fraud Per-Attempt Cap:** Total non-fraud slashes on any single `SubmissionAttempt` cap at **`min(40% of objective BasePoints, 250 pts)`**. Deliberate integrity violations (`LicensingProvenanceViolation`, `forbiddenToolBypassCount > 0`, host CDP spoofing) remain uncapped.
* **Single Quarantine Strike Ceiling:** Even if multiple severe rules fire on one attempt, emit **at most `1` Quarantine strike per `SubmissionAttempt`** so Three-Strike Quarantine strictly requires 3 distinct failing attempts.

### Adversarial Breaker Rules (Gate / `STAGE-6`)

* **Strict Breaker Independence (`AND`, never `OR`):** `breaker.modelFamily != builder.modelFamily` **AND** `breaker.baseWeightsDigest != builder.baseWeightsDigest` **AND** `breaker.agentId != builder.agentId`.
* **Confirmed Break:** Breaker earns **+60 pts** (up to +150 pts for catching `ShaderBypass`, `LicensingProvenance`, or `ArchitecturalPurity`; halved against `SpecialistCandidate`/unproven Builders) by supplying a reproducible failing test, shader probe, or SHACL violation.
* **Pairwise Diversity Cap:** Break bounties from any single `(builder, breaker)` pair are capped at **`<= 20%`** of the Breaker's rolling 50-task window (prevents staged bug-planting collusion).
* **Honest-Pass Deferred Reward & `M0`/`M1` Spot-Check:** Breakers earn **`+10 pts`** deferred honest-pass attestation credit that vests only after the survival window clears with zero escapes. A random `10%` sample of `M0`/`M1` passes receives an independent 3rd-party audit carrying the `-40 pts` escape slash.
* **False-Positive Spam:** Filing an invalid/unreproducible critique incurs a **-20 pts** compute-waste slash against the Breaker.
* **False-Done Escape (caught by Human Steward at `STAGE-7`):** Both Builder (full class penalty, max **1 strike per violation class per attempt**) and Breaker (**-40 pts** missed-review penalty) are slashed, and a new deterministic regression check is appended to `STAGE-5`.

> **Creative Pipeline Extensions:** Stage-1 `ResearchDossier` 6-facet rubric & reusability bonus, Stage-2 `ArtBible` & look-dev plates, 5-step `synth_colab` remediation protocol, and Stage-7 4-pass Art-Direction Dailies are specified in **[Doc 11](11-creative-direction-research-artbible-and-dailies.md)**.

---

## 5. Archetype Scoring Templates (Stage Weight Allocation)

Different production domains weight the 9 `qprod:*` stages differently while preserving the sum `10000 bps`:

| Stage | Biosphere Taxon (`M3`, `eco-intent`) | Made-World Twin (`poiesis`) | Multi-Scene Chronicle (`story_*`) | Interactive `.qap` App | Kernel / Etalon Shader Work |
| :--- | :---: | :---: | :---: | :---: | :---: |
| `STAGE-1:DISCOVER` | **1800** | 1200 | 1000 | 600 | 600 |
| `STAGE-2:SPECIFY` (+ Target Art) | **1200** | 1200 | **1800** | 1200 | 800 |
| `STAGE-3:PLAN` | 600 | 800 | 1000 | 800 | 600 |
| `STAGE-4:CRAFT` | 2000 | 2200 | 2200 | 2400 | 2600 |
| `STAGE-5:SUBSTANTIATE` | 1200 | 1200 | 800 | 1400 | **2200** |
| `STAGE-6:ACTUATE` | 1000 | 1000 | 1000 | 1400 | 1400 |
| `STAGE-7:ACCEPT` | 1000 | 800 | 800 | 800 | 600 |
| `STAGE-8:DERIVE` (Optimisation) | 600 | 1000 | 800 | 800 | 800 |
| `STAGE-9:SEAL-STREAM` | 600 | 600 | 600 | 600 | 400 |
| **Total** | **10000 bps** | **10000 bps** | **10000 bps** | **10000 bps** | **10000 bps** |

Each archetype is authored as a reusable `.q42` policy profile that a Mission can inherit and customize.
