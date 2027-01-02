# 01 — Architecture & Problem Statement

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** CC BY-NC-ND 4.0 (aligned with finite-recoupment Permissive Commons commercial licensing; UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## 1. Problem Statement: Sub-Standard Outputs, Missing Lifecycle Craft & Token-Churn Economics

In contemporary AI-assisted software, media, and world-building workflows, commercial API incentives reward high token throughput and prolonged multi-turn remediation loops rather than single-pass architectural and aesthetic precision. When producing rich multi-format hypermedia works in **Synth**, these incentives create two interacting categories of failure:

### 1.1 Software, Shader & Agent Conduct Failures (Carried Forward from v1.0)

* **Premature Completion ("False-Done" Declarations):** Artificial agents emit truncated code, `todo!()` / `unimplemented!()` stubs, mocked return constants, or disconnected state transitions while asserting completion. Under QualiaDB's `agent-accountability.n3`, an unsubstantiated completion claim is a `values:UnsubstantiatedClaimFlag` deception—never evidence of completion.
* **Token-Churn & Remediation Farming:** Fixing one defect silently introduces an adjacent defect (e.g., fixing a Rust type mismatch while stripping shader bindings or layout tokens), inflating token consumption, energy use, and wall-clock delay.
* **Shader Bypass & Blocky Geometric Fallbacks:** In Etalon and `.10d` / `.hmc` environment tasks, agents bypass required WGSL/WESL compute and fragment pipelines, substituting low-tessellation primitives, flat unlit materials, or baked CG shortcuts instead of continuous `HOLO` fields and `.emf` spectral / `.qac` acoustic physics.
* **Aesthetic, Style & Structural Degradation:** UI views, VibeScript (`.vibe`) components, and visual presentations lose visual hierarchy, typography discipline, or colour science fidelity, or introduce unauthorized legacy JavaScript/HTML/Playwright regressions while passing superficial syntax checks.
* **Blind Edits:** Agents mutate files without prior read/AST inspection events in their execution trace, risking silent overwrites of invariants and existing capabilities.

### 1.2 End-to-End Hypermedia Production Lifecycle Failures (Added in v2.0)

High-quality asset, scene, and mission production fails well before compilation if earlier or later lifecycle stages are skipped:

* **Unverified or Missing Research & Datasets (`STAGE-1:DISCOVER`):** Authoring biosphere taxa (`domain=biosphere`, `fiction=false`), heritage places, or engineered twins without admitted evidence `.q42` volumes, BioPortal OWL links, GIS/DEM/STAC reference layers, or calibrated spectral/acoustic measurements produces plausible-looking hallucinations.
* **Missing or Ignored Target Artwork (`STAGE-2:SPECIFY`):** Skipping concept art, orthographic multi-view turnarounds, lighting/mood boards, and spectral colour cards removes any visual ground truth for judging whether finished `.10d`/`.emf` assets actually match the intended aesthetic direction.
* **Triangle-Soup Flattening & Monolithic Assets (`STAGE-3:PLAN` / `STAGE-4:CRAFT`):** Duplicating leaf geometry into giant monolithic scene meshes instead of using two-tier `.10d` constituency (`AREF` / `IOVR` / `INST`), or emitting legacy v1 containers lacking `HOLO` (`0x0306`) phase-space records, defeats streaming efficiency and continuous LOD fidelity.
* **Legacy sRGB HEX Shortcuts & Missing 5-Strata Parcels (`STAGE-4` / `STAGE-7`):** Dropping `.m64` matter, `.emf`/`.qac` wavefields, temporal `.vibe` bounds, `.q42` + `oa:` annotation anchors, or rights provenance (`dcterms:`, `prov:`, `odrl:`) blocks `qprod:SealReadyChronicleElementShape` acceptance and violates spectral honesty (`uses_legacy_hex_fallback`).
* **Unoptimized Containers & Runtime Regressions (`STAGE-8:DERIVE` / `STAGE-9:SEAL-STREAM`):** Delivering bloated `.10d` rings that breach `production16` / `preview` / `exhibit` budgets, missing `H0`–`H6` SVT KTX2/EXR mip-tails, exceeding `< 32`-step raymarch limits (risking GPU TDR timeouts), missing 4 KB `QBDL` page alignment, leaving scratch blobs in hot `.q42` volumes instead of pruning to `.qar`, or failing dual-backend (`webgpu`/`webgl2`) frame-time targets.
* **Unlicensed or Unattributed Source Assets:** Converting external `.glb`/`.gltf`/`.obj`/`.stl` assets without passing `source-asset-licensing.n3` validation and sealing `CBLD` + `PROV` metadata compromises legal and moral-rights integrity.

---

## 2. Strategic Objective

Re-architect **Synth** around a **unified, lifecycle-complete Mission/Scene/Asset objective & gamification layer** backed by immutable QualiaDB `nquin` provenance ledgers (`.q42` / `.qar`):

1. **Every stage counts:** Research, target artwork, planning, multi-format crafting, deterministic verification, actuation, human acceptance, optimisation/derivation, and streaming seal all earn transparent, weighted objective points.
2. **Quality and optimisation are co-equal:** High visual/physical fidelity cannot be bought by violating memory, raymarch, container, or frame-time budgets—and passing budgets cannot be gamed by emitting blocky stubs.
3. **Users define what excellence looks like:** Studio leads, mission authors, and community stewards can declare custom Awards, Achievements, Badges, Titles, and Milestones tailored to any project, biome, story, or application.
4. **Trust is behaviourally derived:** Artificial agents earn routing priority and `.p64` distillation inclusion exclusively through substantiated, regression-surviving proofs.

---

## 3. Dual-Mode Architecture: AI Accountability vs. Natural-Person Craftsmanship

A foundational design invariant of v2.0 is the strict ontological and operational separation between **artificial software agents** and **natural persons**:

| Dimension | AI Model / Process Agent (`values:ArtificialAgent` / `synthg:ModelProcessAgent`) | Natural-Person Creator / Steward (`values:NaturalPerson`, `did:qi`) |
| :--- | :--- | :--- |
| **Role** | Executes metered synthesis, verification, optimisation, or Breaker tasks on behalf of a natural-person Principal (`acts_for_principal_did`). | Authors Missions, sets aesthetic/ethical direction, approves Target Artwork, signs `M2`/`M3` attestations, creates custom awards, and crafts assets. |
| **Scoring Focus** | Efficiency, first-pass truthfulness, shader/spectral fidelity, optimisation compliance, survival stability, cost per verified point. | Creative progress, objective completion, mastery milestones, research rigor, craft quality, collaborative stewardship. |
| **Slashing & Quarantine** | **Enabled.** Automatically slashed and eligible for Three-Strike Quarantine on verified violations (False-Done, Shader-Bypass, Token-Churn, etc.). | **Strictly Prohibited.** Human creators are **never** slashed, penalized with negative scores, or algorithmically quarantined. |
| **Awards & Recognition** | Eligible for verified benchmark distinctions (e.g., *Tier-1 Shader Specialist*) tied strictly to model revision hash + orchestration profile. | Eligible for all custom Awards, Achievements, Badges, Titles, and Steward Commendations, bound via `oc:ContributionProvenanceUnit` to preserve moral rights. |
| **Monetary Relationship** | Tracked via `oc:ResourceObservationUnit` (tokens, energy mJ, compute seconds) and `QarConstructAttemptCost` for project transparency. | **Unit-conflation firewall:** Gamification points and awards NEVER automatically constitute wages, shares, or personal debt without a separate ratified agreement digest (`oc:FiniteRecoveryShare` / `oc:FiduciarySettlementUnit`). |

---

## 4. Ecosystem Integration Architecture

The gamification layer does **not** invent a parallel verification engine, renderer, or database. It orchestrates and aggregates typed telemetry emitted by existing Synth, Hypermedia-Production, Etalon, and QualiaDB subsystems:

```mermaid
flowchart TD
    subgraph Authoring["Human & Mission Authoring (Stages 1–3)"]
        M["Mission / Scene / Asset Spec<br/>(yaml-ld-q42 v2 + Custom Awards)"]
        R["Research & Evidence<br/>(synth_bioportal, Ecopunk .q42,<br/>synth_bookmarks/jobs, licensing)"]
        T["Target Artwork Pack<br/>(Image-gen concepts, turnarounds,<br/>color cards, oa: anchors)"]
    end

    subgraph Pipeline["Synth Canonical 9-Stage qprod Pipeline"]
        Q["QprodPipelineLedger<br/>(STAGE-1:DISCOVER .. STAGE-9:SEAL-STREAM)"]
        C["Craft & Derive Subsystems<br/>(.10d v2 HOLO, auto_realism, inverse_polish,<br/>synth_colab, synth_story_*, H0–H6 SVT KTX2)"]
        P["my_agents_provenance.rs<br/>(DirectoryAssetReadinessContext,<br/>QarConstructAttemptCost)"]
    end

    subgraph Probes["Deterministic Verification Probes (Stages 5–6)"]
        A1["synth-audit<br/>(preflight, conform 4-stage ShEx/N3/SHACL,<br/>pure-CDP webizen.audit-telemetry/v1)"]
        A2["synth_validate_model &<br/>synth_verify_outputs<br/>(L0-L6, HOLO, CBLD, CRC/KLOD)"]
        A3["AST / #![no_std] / Zero-Alloc /<br/>Shader Dispatch / Raymarch Probes"]
        BR["Cross-Provider Adversarial Breaker<br/>(Red-team reproducible probes)"]
    end

    subgraph Human["Stage 7 Human Authority"]
        HA["Natural-Person Steward Attestation<br/>(did:qi, M2/M3 sign-off, annotations.json,<br/>custom Steward Distinctions)"]
    end

    subgraph Ledger["QualiaDB Immutable Ledger (.q42 / .qar)"]
        PB["DeterministicProofBundle<br/>(SHA-256 hashed, integer bps metrics)"]
        N3["N3Logic & SHACL Scoring Engine<br/>(synth-scoring-rules.n3,<br/>synth-gamification.shacl.ttl)"]
        EL["EscrowLedgerRecord &<br/>AwardGrant NQuin48 Records<br/>(40% immediate / 60% 72h + 10–40 events)"]
    end

    subgraph Outputs["Routing, UI & Distillation"]
        LT["Provenance League Table<br/>(7 domains, 7 integer-bps indices,<br/>13-class AI slash taxonomy)"]
        UI["Aether / Webizen Studio<br/>Scorecards, Award Shelves &<br/>Mission Progress Views"]
        PF["synth-p64-forge (synth arena)<br/>5-Gate Verifier & DPO/GRPO Pairs"]
    end

    M --> Q
    R --> Q
    T --> Q
    Q --> C
    P --> Q
    C --> A1
    C --> A2
    C --> A3
    A1 --> PB
    A2 --> PB
    A3 --> PB
    BR --> PB
    HA --> N3
    PB --> N3
    N3 --> EL
    EL --> LT
    EL --> UI
    LT --> PF
```

---

## 5. Core Architectural Invariants

1. **No Self-Certification:** An agent asserting completion enters `values:Unverified`. Only a hashed `synthg:DeterministicProofBundle` plus (where required by `M2`/`M3` or custom award rules) a natural-person `synthg:HumanAttestation` moves an objective to `values:Verified` / `values:SubstantiatedClaim`.
2. **Holographic 10D v2 Primacy (`HOLO` `0x0306`):** Continuous phase-space fields, harmonic LODs (`k=0..K`), and two-tier `AREF`/`IOVR`/`INST` scene assemblies are rewarded; triangle-soup flattening and legacy v1 wrappers are penalized.
3. **Zero JavaScript Eval / Zero Playwright:** All browser and runtime checks run through `synth-audit` pure-CDP drivers reading `webizen.audit-telemetry/v1` and enforcing `--zero-egress`.
4. **42 MiB Prolog Sentinel Isolation:** Symbolic `.q42` scoring rules and objective DAG evaluation run within the 42 MiB zero-heap `FixedArena` hot-path sentinel. Graphics containers (`.10d`, `.hmc`, `.emf`, `.m64`) and LLM weight vaults (`.p64`) are scored against their distinct explicit container budgets (`preview`, `production16`/`authoring`, `exhibit`).
5. **No-ASCII & CBOR-LD Binary Semantics:** All documentation, `yaml-ld-q42` v2 manifests, and N3/SHACL/ShEx files are UTF-8 (or UTF-16). Binary semantic proof bundles and ledger records inside `.10d`/`.q42`/`.hmc` use deterministic CBOR-LD (`CBLD`) and 48-byte `NQuin48` records.
6. **Deterministic Integer / Basis-Points Arithmetic:** Every score, multiplier, threshold, and ratio in the scoring ledger uses exact integer points and basis points (`bps`, where `10000 bps = 100.00% = 1.00x`) with banker's rounding (`div_round_bankers`), matching `oc:quantityCoefficient` / `oc:decimalScale` and `qualia_cooperative_core`. Zero `f64` floats may enter consensus scoring or SHA-256 ledger receipts.
7. **Human-Rights Vocabulary:** All docs, awards, ontologies, and error messages uphold human rights, human dignity, human agency, natural-person authorship, moral and material interests of the author, sanctuary/selfhood, and Permissive Commons principles.
8. **Zero-Decay & Anti-Dark-Pattern Invariant:** Human creators (`values:NaturalPerson`) never suffer inactivity rank decay, coercive login streaks, countdown FOMO timers, warning markers, slashing, or zero-sum human leaderboards (see [Doc 10](10-human-progression-coop-and-studio-ux.md)).
9. **Creative-Intent Scoping:** Validation rules adapt via Steward-locked `CreativeIntentProfile` (5 regimes) and `VisualTriageProfile` (8 contexts) while keeping universal safety, licensing, anti-stub, Harding `< 3.0 Hz`, and pure-CDP invariants always fail-closed (see [Doc 11](11-creative-direction-research-artbible-and-dailies.md)).
10. **Egalitarian Meritocracy:**
    * *Equal starting line & zero pedigree bias:* Every `ModelProcessAgent`—whether a compact local `.p64` specialist cartridge on home hardware, an open-weights model, or a frontier commercial API—competes under the exact same deterministic `SHACL`/`N3Logic` gates, `CreativeIntentProfile`, and `BenchmarkEnvironmentFingerprint` cohort rules.
    * *Craft & efficiency over brute-force compute/capital:* Normalizing by `Net Production Yield per 10k Tokens`, hardware cohorts, and the 4-axis Pareto Frontier allows lean, high-integrity local `.p64` specialists to outrank heavyweight commercial models purely on verified conduct.
    * *Equal human dignity & solo/studio parity:* Every natural person (`did:qi`)—whether a solo rural artist or a large studio—has equal access to `PeerReviewPool`, `OpenCommons` `StudioExpedition`s, zero-decay 7-discipline mastery, and portable `CraftPortfolioBundle`s with inalienable moral rights (UDHR Article 27(2) / ICESCR Article 15(1)(c)).
