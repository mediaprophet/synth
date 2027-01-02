# 14 — Cross-Domain Work Assessment Rubrics & Meta-Dimensions

**Author / Architect:** Timothy Charles Holborn  
**Contact:** <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**Date:** 2 January 2027  
**Version:** 2.6 (Hardened Specification — 11 Canonical Work Profiles & Hybrid Routing)  
**License:** Copyright (c) 2027 Timothy Charles Holborn. Licensed under Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0) during active development, aligned with finite-recoupment Permissive Commons commercial licensing. Preserves the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## Executive Summary

Synth, QualiaDB, and Webizen produce more than 3D models: the ecosystem authors **books and monographs**, **visual fine art and spatial 3D models**, **encyclopedias and reference works**, and **scientific and scholarly papers**—often combined inside a single interactive project (for example, an *encyclopedia species entry accompanied by an anatomically verified 3D `.10d` specimen*).

To ensure every project's `ProjectContract` and post-"Done" `DeliveryScorecard` ([Doc 13](13-visual-guidance-cards-behaviors-and-scorecards.md)) evaluates heterogeneous works with institutional rigor and zero category errors, this document codifies:

1. **6 Universal Meta-Dimensions** (`synthg:MetaDimensionScore`, integer `bps` weights summing strictly to `10000`).
2. **11 Domain-Specific `WorkAssessmentProfile` Rubrics** covering Books (Fiction & Non-Fiction Monographs), Visual & Fine Arts, 3D & Spatial Models, Encyclopedias & Reference Works, Scientific & Scholarly Papers, Interactive `.qap` Software, Musical/Spatial-Audio Works (`.qac`), Film/Animation Chronicles, Datasets/Ontologies (`.q42`/`.qar`), and Engineering CAD/DFM Multi-Physics Simulations (`L0`–`L6`).
3. **Explicit `originalityPolarity`** (including `FidelityLocked` and `SpecificationLocked`) to prevent rubric inversion (e.g., rewarding neutral synthesis in Encyclopedias instead of penalizing lack of speculation, while honoring original voice in Books/Art and both novelty *and* rigorous replication/`VerifiedNegativeFinding` in Scientific Papers).
4. **Bottleneck-Aware Composite Scoring** ensuring high scores in style or usability can never conceal catastrophic failure in `EthicsAndRightsCompliance` or `StructuralIntegrity`.

---

## 1. The 6 Universal Meta-Dimensions

Every `WorkAssessmentProfile` maps domain-specific criteria onto the same six shared dimensions, each scored deterministically in integer basis points (`0..=10000`):

| Meta-Dimension (`synthg:metaDimensionId`) | Core Question | Books | Visual / Fine Art & 3D Models | Encyclopedias & Reference Works | Scientific & Scholarly Papers |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **`StructuralIntegrity`** | Is the work soundly constructed and coherent? | Narrative/argument arc, chapter flow, editorial apparatus | Composition; manifold topology, rig stability, behavioral soundness | Taxonomic hierarchy, cross-linking, disambiguation | Logical flow (IMRaD), mathematical/statistical soundness |
| **`FidelityAndAccuracy`** | Does it match reality, internal logic, or target specs? | Factual accuracy (non-fiction) or internal world consistency (fiction) | Anatomical, stylistic, Visual Guidance Card, or physical/dimensional fidelity | Consensus accuracy, proportional weight & coverage | Empirical validity, error bounds, calibration |
| **`OriginalityVsSynthesis`** | Does it match the genre's epistemic/creative mandate? | Fresh voice, perspective, or literary synthesis | Creative vision, stylistic or technical innovation | Neutral synthesis clarity (original speculation excluded) | Novel discovery, method, or replication/falsification value |
| **`ProvenanceAndAttribution`** | Is its lineage verifiable and properly credited? | Bibliography, notes, edition & source history | Artist lineage, asset dependencies, capture/source logs | Inline citations, revision/editor history | Prior-work citations, dataset/instrument lineage |
| **`UsabilityAndInteroperability`** | Can readers/systems cleanly consume and reuse it? | Readability, indexing, print/ebook/typeset formatting | Render/compute performance, LODs, open `.10d`/`.q42` standards | Searchability, disambiguation, layered reading level | Reproducible code/data, clear figures & unambiguous notation |
| **`EthicsAndRightsCompliance`** | Does it honor human rights, safety, and licensing? | Plagiarism checks, defamation/privacy review, licensing | Usage rights, `source-asset-licensing.n3`, cultural sensitivity, likeness consent | Copyright compliance, neutrality & non-promotional policies | Ethics approval, conflict-of-interest disclosure, data licensing |

---

## 2. Default Weight Matrices & `originalityPolarity`

Weights across the 6 Meta-Dimensions are exact integers summing to **`10000` bps**. Projects may override weights in `requirements.q42.yaml` only within guardrails (`EthicsAndRightsCompliance >= 500` bps and `ProvenanceAndAttribution >= 500` bps fail-closed).

| `WorkAssessmentProfile` | `Structural` | `Fidelity` | `Originality / Synthesis` | `Provenance` | `Usability / Interop` | `Ethics / Rights` | `originalityPolarity` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| **`LiteraryBook` (Fiction)** | `2500` | `1500` | `2500` | `1000` | `1500` | `1000` | `OriginalVoicePreferred` |
| **`MonographNonFiction`** | `2000` | `2500` | `1500` | `2000` | `1000` | `1000` | `OriginalVoicePreferred` |
| **`VisualFineArt`** | `2000` | `1500` | `3000` | `1500` | `1000` | `1000` | `CreativeInnovationPreferred` |
| **`Spatial3DModel`** | `2500` | `2500` | `1000` | `1500` | `1500` | `1000` | `CreativeInnovationPreferred` *(or `FidelityLocked` for digital twins)* |
| **`EncyclopediaReference`** | `1500` | `2500` | `1000` *(synthesis)* | `2500` | `1500` | `1000` | `NeutralSynthesisRequired` |
| **`ScientificPaper`** | `2000` | `2500` | `1500` | `1500` | `1500` | `1000` | `NoveltyOrReplicationRequired` |
| **`InteractiveQapSoftware`** | `2500` | `2000` | `1000` | `1500` | `2000` | `1000` | `SpecificationLocked` |
| **`MusicalSpatialAudioWork`** | `2000` | `2000` | `2500` | `1000` | `1500` | `1000` | `CreativeInnovationPreferred` |
| **`FilmAnimationChronicle`** | `2500` | `2000` | `2000` | `1000` | `1500` | `1000` | `OriginalVoicePreferred` |
| **`DatasetOntologyCorpus`** | `2500` | `2500` | `500` *(synthesis)* | `2000` | `1500` | `1000` | `NeutralSynthesisRequired` |
| **`EngineeringCadDfmSimulation`** | `2500` | `3000` | `500` | `1500` | `1500` | `1000` | `SpecificationLocked` |

*(Additional `originalityPolarity` values: **`FidelityLocked`** requires faithful dimensional/taxonomic adherence for digital twins & specimen reconstructions; **`SpecificationLocked`** evaluates exact conformance to formal engineering/software/ABI specs rather than stylistic deviation.)*

### Why `originalityPolarity` Matters

Applying a single naive "originality" score across all works actively breaks evaluation:

- **`NeutralSynthesisRequired` (Encyclopedias & Reference Works):** Unsupported original claims or promotional advocacy **reduce** the score. High scores require objective tone, fair representation of consensus vs. contested viewpoints, and clear differentiation between primary evidence and synthesis.
- **`OriginalVoicePreferred` (Books & Monographs):** Rewards distinctiveness of perspective, stylistic craft, prose rhythm, and thoughtful engagement with or departure from genre conventions.
- **`CreativeInnovationPreferred` (Fine Art & Stylized 3D):** Rewards conceptual depth, perceptual impact, coherence between medium and message, and contextual dialogue with artistic/cultural traditions.
- **`NoveltyOrReplicationRequired` (Scientific & Scholarly Papers):** Rewards genuinely advancing theoretical or empirical understanding **AND** equally honors rigorous independent replication, falsification, and `synthg:VerifiedNegativeFinding` entries ([Doc 02](02-lifecycle-objectives-and-scoring.md)) so publication bias never corrupts the Provenance League.

---

## 3. Domain-Specific Detailed Criteria

### 3.1 Books (Literary, Trade Non-Fiction, & Monographs)

1. **Thesis, Theme, or Narrative Arc (`StructuralIntegrity`):** Clarity and ambition of the central premise; in fiction, plot structure, pacing, and narrative tension; in non-fiction, logical progression and cohesiveness of the core argument.
2. **Originality & Voice (`OriginalityVsSynthesis`):** Distinctiveness of perspective, stylistic craft, prose rhythm, and contribution to or departure from genre conventions.
3. **Depth & Evidentiary Support (`FidelityAndAccuracy`):**
   - *Non-Fiction:* Depth of research, primary/secondary source integration, fairness to counterarguments, factual accuracy.
   - *Fiction:* Psychological plausibility of characters, internal consistency of world-building, thematic resonance.
4. **Editorial & Structural Apparatus (`UsabilityAndInteroperability`):** Copyediting precision, chapter organization, typography/layout quality (e.g., Synth `hypermedia.layout.typeset_paged_foliation`), and usefulness of indexes, bibliographies, glossaries, and notes.
5. **Audience Fit & Accessibility (`UsabilityAndInteroperability` + `EthicsAndRightsCompliance`):** Alignment of tone, vocabulary, and prerequisite knowledge with the intended readership, plus WCAG/screen-reader accessibility and localization readiness.

### 3.2 Works of Art & 3D / Spatial Models

#### A. Visual & Fine Arts (`VisualFineArt`)
1. **Formal Composition (`StructuralIntegrity`):** Balance, proportion, scale, silhouette, color harmony/contrast, spatial depth, and focal hierarchy.
2. **Conceptual Depth & Intent (`OriginalityVsSynthesis`):** Strength of underlying idea, symbolism, emotional/perceptual impact, coherence between medium and message.
3. **Materiality & Craftsmanship (`FidelityAndAccuracy`):** Mastery of tools and medium, surface finish, archival stability (e.g., 3-Part Open Master Archive in Doc 11), and intentional handling of imperfections.
4. **Contextual Dialogue (`ProvenanceAndAttribution`):** Effective engagement with cultural, historical, environmental, or aesthetic traditions with respectful attribution.

#### B. 3D & Spatial Models (`Spatial3DModel` — paired with [Doc 13](13-visual-guidance-cards-behaviors-and-scorecards.md))
1. **Geometric & Topological Integrity (`StructuralIntegrity`):** Clean manifold geometry, purposeful edge flow, appropriate density/`HOLO` harmonic LODs, zero degenerate faces, self-intersections, or floating vertices, and real-world metric scale accuracy (`scaleBoundsMm`).
2. **Surface, Material & Physical Fidelity (`FidelityAndAccuracy`):** UV unwrapping & texel density, vertex normal integrity (`0` inverted normals), PBR/optical/thermal/acoustic material fidelity, and **Visual Guidance Card Similarity** (`VisualSimilarityCompositeBps` from Doc 13 §1.3).
3. **Articulation, Rigging & Dynamic Behavior (`StructuralIntegrity` + `FidelityAndAccuracy`):** Joint placement, weight-painting/deformation quality, kinematic constraints, and **Behavioral Simulation Contracts** (`B1` grounding, `B2` vehicle driving/doors, `B3` fauna hopping, `B4` building enterability, `B5` camera stability, `B6` custom interactions from Doc 13 §2.2).
4. **Technical Optimisation & Pipeline Readiness (`UsabilityAndInteroperability`):** LOD scaling, draw-call/memory efficiency (`production16`/`preview`/`exhibit`), clean `AREF`/`IOVR`/`INST` hierarchy, naming hygiene, open `.10d`/`.q42` interoperability, and embedded `CBLD` provenance metadata.

### 3.3 Encyclopedias & Reference Works (ALA/RUSA-Aligned, `EncyclopediaReference`)

1. **Scope, Breadth & Proportional Weight (`FidelityAndAccuracy`):** Clear inclusion criteria, completeness across the stated domain, and balanced depth proportional to topic significance without systemic omissions.
2. **Neutrality & Balance (`OriginalityVsSynthesis` = `NeutralSynthesisRequired`):** Objective, non-promotional tone separating consensus facts from contested interpretations and representing major viewpoints fairly.
3. **Authority & Verifiability (`ProvenanceAndAttribution`):** Inline attribution to verifiable, reputable sources (e.g., BioPortal OWL / Ecopunk `.q42` / primary citations), transparent editorial oversight, and distinction between primary evidence and synthesis.
4. **Currency & Revision Hygiene (`UsabilityAndInteroperability`):** Timeliness of entries, clear timestamps/bitemporal version histories (`.qar` cold-storage lineage), and mechanisms to update obsolete facts or correct errors.
5. **Navigability & Taxonomic Clarity (`StructuralIntegrity` + `UsabilityAndInteroperability`):** Logical categorization, cross-referencing, disambiguation, searchability, accessible lead summaries comprehensible to non-specialists, and structured indexes.

### 3.4 Scientific & Scholarly Papers (`ScientificPaper`)

1. **Novelty & Significance (`OriginalityVsSynthesis` = `NoveltyOrReplicationRequired`):** Advances theoretical understanding, introduces a new method, replicates/falsifies an important claim (incl. `VerifiedNegativeFinding`), or solves a meaningful empirical problem.
2. **Methodological Rigor & Validity (`StructuralIntegrity` + `FidelityAndAccuracy`):** Sound experimental, observational, or formal proof design; appropriate sample sizes and statistical controls; mitigation of confounding variables and biases.
3. **Reproducibility & Transparency (`UsabilityAndInteroperability`):** Sufficient detail for independent replication, supported by accessible raw/processed data, exact parameter configurations, `BenchmarkEnvironmentFingerprint` ([Doc 09](09-benchmarking-methodology-and-calibration.md)), and source code/formal specs.
4. **Grounding in Prior Literature (`ProvenanceAndAttribution`):** Comprehensive and accurate citation of foundational and competing work, precise term definitions, and honest discussion of limitations, anomalies, and scope boundaries.
5. **Clarity & Presentation (`StructuralIntegrity` + `UsabilityAndInteroperability`):** Logical organization (e.g., IMRaD — Introduction, Methods, Results, Discussion), unambiguous mathematical/technical notation, and accurate, self-explanatory figures/tables.

---

## 4. Binding Rubrics into `ProjectContract` & `DeliveryScorecard`

### 4.1 Hybrid / Composite Projects

Real Webizen works often blend formats. A `ProjectContract` declares one `primaryWorkProfile` and zero or more `secondaryWorkProfiles`—for example:

- **Species Encyclopedia Entry + Interactive 3D Specimen:** `primaryWorkProfile: EncyclopediaReference` + `secondaryWorkProfiles: [Spatial3DModel]` (enforcing both ALA/RUSA citation neutrality and Doc 13's Guidance Card + `B3` hopping/locomotion checks).
- **Scientific Paper + Interactive Simulation Appendix:** `primaryWorkProfile: ScientificPaper` + `secondaryWorkProfiles: [Spatial3DModel]` (enforcing IMRaD/reproducibility alongside `B1`/`B5` simulation stability).
- **Illustrated Non-Fiction Monograph:** `primaryWorkProfile: MonographNonFiction` + `secondaryWorkProfiles: [VisualFineArt]`.

### 4.2 Deterministic Aggregation, Hybrid Formula & Bottleneck Rule

Each `MetaDimensionScore` records `evaluationSource` (`AutomatedProbe` | `HumanRubric` | `HybridBlended`), optional `automatedScoreBps` / `humanRubricScoreBps`, and exact integer `weightBps` (enforced via `MetaDimensionScoreShape`: `EthicsAndRightsCompliance >= 500`, `ProvenanceAndAttribution >= 500`, `sum == 10000`). AI slashing triggers strictly on automated failures or signed non-self `HumanAttestation` verdicts.

```text
WorkProfileCompositeBps = div_round_bankers_u128(
    sum(dim.weight_bps * dim.score_bps),
    10000
)

// Hybrid primary + secondary profiles (weights sum strictly to 10000; default 7000 / 3000):
HybridProjectCompositeBps = div_round_bankers_u128(
    sum(p.profile_weight_bps * p.work_profile_composite_bps),
    10000
)
```

Consistent with **Bottleneck Scoring** ([Doc 12](12-board-game-mechanics-and-benchmark-theory.md)):
- The Scorecard highlights the **lowest-scoring Meta-Dimension across all active profiles** as the disambiguated **`synthg:workRubricBottleneckBps`** (distinct from Doc 09/12's `paretoBottleneckAxisBps` and Doc 13's overall `deliveryBottleneckBps`).
- **Ethics & Rights Hard Floor:** Any active profile scoring `< 10000` on mandatory `source-asset-licensing.n3`, plagiarism/attribution checks, or ethics/consent approvals sets `ethicsHardFloorPassed = false` and **blocks** `PASSED_PENDING_STEWARD_SIGN_OFF` (`DeliveryScorecardShape`).
- **Anti-Citation-Stuffing Entailment Spot-Check (`HACK-09`):** For `EncyclopediaReference` and `ScientificPaper`, every factual claim binds `(claim_span_sha256, source_iri, evidence_quote_or_quin)` in `.q42`. An independent cross-provider Breaker audits a random `25%` sample (min `5` claims); any non-entailing or fabricated citation triggers `EvidenceOmissionViolation` + `UnsubstantiatedClaimFlag`.
- **Locked Profile Digest:** `workProfileId`, `originalityPolarity`, and `creativeIntentRegime` are locked in `ProjectContract` SHA-256 before execution; downgrading mid-run requires a `ScopeEpoch` bump and proportional `base_points_pool` reduction.

### 4.3 Automated-vs-Human Probe Mapping & Track/Domain Routing (`IMP-07`, `GAM3-07`)

| `WorkAssessmentProfile` | Key Automated Synth Probes (`AutomatedProbe`) | Human Craft Discipline Track Split (`Doc 10`, sums `10000`) | AI Provenance League Domain (`Doc 05`) |
| :--- | :--- | :--- | :--- |
| `LiteraryBook` | `typeset_paged_foliation`, `compile_epub3_accessible_media_overlay`, WCAG/a11y checks | `TrackEditorialScholarship` (`7000`) + `TrackLookDevTargetArt` (`3000`) | `DomainLookDevStory` |
| `MonographNonFiction` | `audit_bibliography_and_tex_review_proposals`, `typeset_paged_foliation`, `bind_evidence_fragments` | `TrackResearchOntology` (`5000`) + `TrackEditorialScholarship` (`5000`) | `DomainResearchOntology` |
| `VisualFineArt` | `synth_audit_image_pack`, `cvdMinDeltaE2000Milli`, Open Master Archive check | `TrackLookDevTargetArt` (`7000`) + `TrackSpectralShaders` (`3000`) | `DomainLookDevStory` |
| `Spatial3DModel` | `synth_validate_model`, `synth_verify_outputs`, Doc 13 Lightbox + `B1`–`B9` | `TrackHoloGeometry` / `TrackSpectralShaders` / `TrackAcousticsKinetics` | `Domain10DEnvironment` / `DomainEtalonShaders` |
| `EncyclopediaReference` | `query_sparql`, `validate_shacl`, `.qar` bitemporal check, 25% Breaker entailment audit | `TrackResearchOntology` (`5000`) + `TrackEditorialScholarship` (`5000`) | `DomainResearchOntology` |
| `ScientificPaper` | `BenchmarkEnvironmentFingerprint`, `audit_bibliography_and_tex_review_proposals`, 25% entailment audit | `TrackResearchOntology` (`5000`) + `TrackEditorialScholarship` (`5000`) | `DomainResearchOntology` |
| `InteractiveQapSoftware` | `qapc` `QAP\0` 64-byte align, `QECP-87`, `cargo test`, `B12`–`B14`, `AetherRsxDriver` | `TrackQualiaKernel` (`6000`) + `TrackEditorialScholarship` (`4000`, UX/docs) | `DomainQualiaKernel` |
| `MusicalSpatialAudioWork` | `.qac` metadata, `truePeakMilliDbtp`, `avSyncMaxOffsetMs`, Harding `< 3000 mHz` | `TrackAcousticsKinetics` (`10000`) | `DomainLookDevStory` |
| `FilmAnimationChronicle` | `synth_story_*`, `synth_h6_master_export`, Harding `< 3000 mHz`, `C2PA` | `TrackLookDevTargetArt` (`5000`) + `TrackAcousticsKinetics` (`5000`) | `DomainLookDevStory` |
| `DatasetOntologyCorpus` | `synth_compile_q42`, `synth-audit conform --shapes all`, 42 MiB Sentinel, `CBLD` | `TrackResearchOntology` (`10000`) | `DomainResearchOntology` |
| `EngineeringCadDfmSimulation` | `dfmWatertight`, `dfmMinWallUm`, `B1`–`B2`/`B7`–`B9`, `L0`–`L6` conservation checks | `TrackHoloGeometry` (`5000`) + `TrackQualiaKernel` (`5000`) | `Domain10DEnvironment` / `DomainOptimisation` |

### 4.4 Dual-Mode Separation

Just like Doc 13, cross-domain evaluation applies fairly to everyone under an **egalitarian meritocracy**: automated provenance, rights, reproducibility, and structural failures can slash `synthg:ModelProcessAgent` scores inside the Provenance League, whereas `values:NaturalPerson` creators receive zero slashes and constructive rubric feedback across all 6 Meta-Dimensions.

---

## 5. Cross-References

- Visual Guidance Cards, Behavioral Simulation Contracts & Post-"Done" Scorecards: [`13-visual-guidance-cards-behaviors-and-scorecards.md`](13-visual-guidance-cards-behaviors-and-scorecards.md)
- Stage-1 Research Dossier & ArtBible: [`11-creative-direction-research-artbible-and-dailies.md`](11-creative-direction-research-artbible-and-dailies.md)
- Bottleneck Scoring & Board-Game Calibration: [`12-board-game-mechanics-and-benchmark-theory.md`](12-board-game-mechanics-and-benchmark-theory.md)
- Human Progression & Verified Negative Findings: [`10-human-progression-coop-and-studio-ux.md`](10-human-progression-coop-and-studio-ux.md)
- Worked Single-Asset Example: [`examples/asset-project-requirements-and-scorecard.q42.yaml`](examples/asset-project-requirements-and-scorecard.q42.yaml)
