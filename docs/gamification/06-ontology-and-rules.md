# 06 — Canonical Ontology, Shapes & N3Logic Rules Guide

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** CC BY-NC-ND 4.0 (aligned with finite-recoupment Permissive Commons commercial licensing; UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## 1. Namespace & Stack Design

The v2.9 ontology suite uses **RDFS + ShEx + N3Logic + SHACL**—matching QualiaDB's canonical core ontologies (`agent-accountability.n3`, `ontological-currencies.n3`, `source-asset-licensing.n3`) and executing inside the **42 MiB Prolog Sentinel** zero-heap `.q42` reasoning engine. Heavy OWL axioms (`owl:Thing`, `owl:Ontology`, `owl:ObjectProperty`) are intentionally excluded.

| Prefix | Namespace IRI | Role |
| :--- | :--- | :--- |
| `synthg:` | `https://ns.webcivics.net/synth/gamification#` | Missions, Scenes, Assets, Objectives, Target Artwork, Optimisation, Custom Awards, Proofs, Slashes & League |
| `qprod:` | `https://ns.civics.au/qualiadb/production#` | Canonical 9-stage `STAGE-1:DISCOVER`..`STAGE-9:SEAL-STREAM` state machine |
| `values:` | `https://ns.webcivics.net/values/` | `agent-accountability.n3` (`NaturalPerson`, `ArtificialAgent`, `Verification`, `UnsubstantiatedClaimFlag`, `SubstantiatedClaim`) |
| `oc:` | `https://ns.webcivics.net/ontological-currency/` | `ontological-currencies.n3` (`ResourceObservationUnit`, `ContributionProvenanceUnit`, `FiduciarySettlementUnit`, unit-conflation firewall) |
| `etalon:` | `https://ns.webcivics.net/etalon#` | GPU shader dispatch, curvature, raymarch & spectral/acoustic properties |
| `qdb:` | `https://ns.webcivics.net/qualiadb#` | `NQuinRecord`, `.q42`, `.qar`, `.10d` container references |
| `prov:` | `http://www.w3.org/ns/prov#` | W3C PROV-O lineage (`Entity`, `Activity`, `wasAssociatedWith`, `wasAttributedTo`) |
| `dcterms:` | `http://purl.org/dc/terms/` | Attribution, title, creator, created date, license |
| `oa:` | `http://www.w3.org/ns/oa#` | W3C Web Annotation anchors linking Target Artwork, research, and `.q42` |
| `sh:` | `http://www.w3.org/ns/shacl#` | Closed-world fail-closed validation shapes |
| `math:` | `http://www.w3.org/2000/10/swap/math#` | Deterministic integer/bps N3Logic comparisons & arithmetic |

---

## 2. Artifact Inventory

| File | Format | Purpose |
| :--- | :--- | :--- |
| [`ontology/synth-gamification.n3`](ontology/synth-gamification.n3) | Turtle / N3 (RDFS) | Core classes, properties, **14 `SlashEvent` subclasses**, **9 `CustomAwardDefinition` archetypes**, `VerificationSubReport` (`VisualSimilarityReport`, `BehavioralSimulationProofBundle`, `CapabilityUtilizationReport`, `EvidenceUtilizationReport`, `SpectralRadianceProofBundle`), `EvidenceVaultProfile`, `FuzzyTargetBand`, `SubjectiveLogicOpinion`, `TemporalFormulaCheck`, `ContractSatisfiabilityProof`, multi-gravity/vacuum properties, and exact SI `MilliHz`/`MmPerS2`/`Pa` properties |
| [`ontology/synth-gamification.shex`](ontology/synth-gamification.shex) | ShExC | Open-world / streaming shape validation for `Mission` → `Scene` → `Asset` → `ProductionObjective` DAGs, `ProjectContract`, `VisualGuidanceCard`, `BehavioralTestCase` (`B1`–`B15`), `DeliveryScorecard`, `CapabilityWaiver`, `EvidenceVaultProfile` (`E1`–`E5`), `SpectralRadianceProofBundle`, and `CustomAwardDefinition` |
| [`ontology/synth-gamification.shacl.ttl`](ontology/synth-gamification.shacl.ttl) | Turtle (SHACL) | Fail-closed integrity gatekeepers (**Shapes `1`–`43`**), unit-conflation firewall, `Human` no-slash & non-self-attestation guards, `CapabilityWaiverShape`, `MetaDimensionScoreShape`, `VerifiedNegativeFindingShape`, `CommonsNeighborhoodSetShape` (`>= 3`), `FuzzyTargetBandShape`, `SubjectiveLogicOpinionShape`, `ContractSatisfiabilityProofShape`, `EvidenceVaultProfileShape`, `EvidenceUtilizationReportShape`, and **`Shape 43: SpectralRadianceProofShape`** |
| [`ontology/synth-scoring-rules.n3`](ontology/synth-scoring-rules.n3) | N3Logic | Forward-chaining rules (**Rules `1`–`26d`, `C1`, `P1`–`P8`**) for automatic AI slashing (incl. two-sided Sealed-Bid `18a/18b`, contract-joined `19/23d/25a/25b`, `19b/19c` slice/triage/normals, `B2`–`B5` `20b–20e`/`21d–21f`, `24a` fuzzy band, `24b` LTL, `25c` non-native, `25d` anachronism, `26a–26d` spectral EMF & multi-gravity/orbital), `log:notEqualTo` Rule `12b`, counted `Rule P4`, guarded `Rule P5`, `Rule P6` (`full-synth-mastery`), `Rule P7` (`evidence-faithful-craftsman`), and **`Rule P8` (`spectral-and-cosmic-physicist`)** |
| [`examples/mission-and-awards.q42.yaml`](examples/mission-and-awards.q42.yaml) | `yaml-ld-q42` v2 | Complete worked example: *Cotter River Ecological Chronicle* (`L0`–`L6`, scenes, assets, `STAGE-1`..`STAGE-9` objectives, optimisation criteria, and **12 custom awards**) |
| [`examples/starter-first-spark.q42.yaml`](examples/starter-first-spark.q42.yaml) | `yaml-ld-q42` v2 | 15-minute cold-start onboarding Mission (*Chapter 0: First Spark*) |
| [`examples/asset-project-requirements-and-scorecard.q42.yaml`](examples/asset-project-requirements-and-scorecard.q42.yaml) | `yaml-ld-q42` v2 | Single-asset `ProjectContract` (*1974 Outback Ute*) with `VisualGuidanceCard`, `B1`/`B2`/`B5`, `TaskCapabilityProfile`, and Attempt #1 (Fail) → #2 (Pass) `DeliveryScorecard`s |
| [`examples/hybrid-encyclopedia-and-specimen.q42.yaml`](examples/hybrid-encyclopedia-and-specimen.q42.yaml) | `yaml-ld-q42` v2 | Hybrid `Publication` + `SingleAsset` example (*Red Kangaroo — Osphranter rufus*): `EncyclopediaReference` (`7000`) + `Spatial3DModel` (`3000`) with `B1`/`B3`/`B5` & Archetypes #2 + #7 |

See also **[08-benchmark-stats-and-telemetry-catalog.md](08-benchmark-stats-and-telemetry-catalog.md)** for all **14** real ecosystem telemetry sources mapped to these ontology properties, and **[09-benchmarking-methodology-and-calibration.md](09-benchmarking-methodology-and-calibration.md)** for environment fingerprinting, Golden Baselines, appeals, Toolchain Epochs, and blast-radius accounting.

---

## 3. Three-Stage Validation Pipeline (`ShEx` → `N3Logic` → `SHACL`)

Consistent with Synth's 4-stage `synth-audit conform` workflow:

1. **ShEx (`synth-gamification.shex`):** Validates structural DAG shape across streaming/partial manifests (`EXTRA rdf:type` for RDFS subclass tolerance, `gateAsset` on `GoldenBenchmarkGate`, `ResearchDossier`, `ArtBible`, `CreativeIntentProfile`, `QuestChain`, `AssetFamily`, `LookDevFork`, `SharedKitLibrary`, `CreativeBriefPacket`, `LocalizationPack`, `AwardPack`, `HumanCraftProfile`, `CraftPortfolioBundle`, and **9-archetype** `CustomAwardDefinition`).
2. **N3Logic (`synth-scoring-rules.n3`):** Runs **Skolemized, idempotent forward-chaining rules** inside QualiaDB's 42 MiB `FixedArena`—emitting `synthg:incurredViolationClass` (tiered `TokenChurnTier1/2/3`, `hostCdpTelemetryMismatchBps`, `annotationResolutionDeltaBps`, profile-inherited `VisualTriageProfile`, `QuarantineProbation` via `baseWeightsDigest`), separating `transitivelyDependsOn` + `hasDependencyCycle` (preferring $O(V+E)$ Kahn's sort in Rust!), and firing hardened positive `P1`–`P3` rules.
3. **SHACL (`synth-gamification.shacl.ttl`):** Enforces fail-closed invariants with **scoped proof subclasses** (`ResearchEvidenceProofShape`, `TargetArtProofShape`, `ShaderCraftProofShape`, `RuntimeCdpProofShape`, `ContainerSealProofShape`, `TargetArtParityProofShape`, `InclusiveDesignProofShape`, `ExhibitArchiveProofShape`), **`sh:minCount 1` on every mandatory metric**, `claimedComplete` cardinality-1, disjoint `breaker*` cardinality-1, per-tier award bonus caps (`40/75/120/180/250`), `AwardGrantShape`, `RoleAttributionShape`, `StageHandoffShape`, `AwardPackShape`, `StewardshipAward` `NaturalPerson`-only, and exact SI `MilliHz` naming.

---

## 4. Key Fixes Over the v1.0 Draft

* Removed `owl:Ontology`, `owl:ObjectProperty`, and `owl:DatatypeProperty` in favor of lightweight RDFS (`rdfs:Class`, `rdf:Property`) compatible with QualiaDB's `.q42` Sentinel.
* Fixed markdown-escaped N3 syntax errors (`\=\>`, `https\:`, `\(`) so every file parses cleanly.
* Replaced floating-point decimals (`0.75`, `0.80`, `0.60`, `0.50`) with **exact integer basis points** (`7500`, `8000`, `6000`, `5000` `xsd:integer`).
* Added explicit `values:NaturalPerson` vs. `values:ArtificialAgent` disjointness and no-slash protection for humans.
* Added explicit `oc:FiduciarySettlementUnit` unit-conflation firewall for `synthg:ProductionPointUnit`.
* Added first-class `Mission`, `Scene`, `Asset`, `ProductionObjective`, `TargetArtworkPack`, `OptimisationProfile`, `CustomAwardDefinition`, and `AwardGrant` classes across all 9 `qprod:*` stages.

---

## 5. Compiling & Querying in Synth

```powershell
# Compile ontology + rules into a create-only .q42 volume (via MCP synth_compile_q42)
# source_path: synth/docs/gamification/ontology/synth-gamification.n3
# out_q42:     gamification/synth-gamification-v2.q42

# Validate a Mission manifest + sealed outputs via synth-audit (zero JS eval / zero Playwright)
synth-audit conform <mission-dir> --shapes all --json
```
