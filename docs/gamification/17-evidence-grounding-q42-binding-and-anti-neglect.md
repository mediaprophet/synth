# 17 — Evidence Grounding, `.q42` Binding & Anti-Neglect Verification

**Author / Architect:** Timothy Charles Holborn  
**Contact:** <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**Date:** 2 January 2027  
**Version:** 2.9 (Additive Specification — Closing the "Shelfware `.q42`" Gap, E1–E5)  
**License:** Copyright (c) 2027 Timothy Charles Holborn. Licensed under Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0) during active development, aligned with finite-recoupment Permissive Commons commercial licensing. Preserves the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## Executive Summary

Collecting multi-source research into a `.q42` vault is only **half** the job. A subtle, devastating failure mode frequently slips past Stage-1 checks:

> **The "Shelfware `.q42`" Problem:** An agent gathers real species facts, real Earth DEM/GIS watercourse maps, or real historical records into a `.q42` file to clear `STAGE-1:DISCOVER`—and then **ignores that `.q42` during `STAGE-4` authoring**, shipping a kangaroo with wrong dimensions or sliding gait, a Cotter River valley with invented hills and non-native *Liquidambar* trees, or a 19th-century street populated with modern vehicles and materials.

This specification separates **two distinct failure classes** and wires Synth's real evidence, GIS, species, RCC8, ASP, and Jøsang Subjective Logic morphisms into a closed **collect → bind → verify-on-output** loop:

1. **`EvidenceOmissionViolation` (Class #6):** Never collected or compiled the required `.q42` evidence vault before authoring.
2. **`EvidenceNeglectViolation` (New Class #14):** Collected the `.q42` vault, **but failed to query/bind its assertions downstream or produced an output that contradicts them**.

> [!IMPORTANT]
> **Fiction vs. Non-Fiction (`isFictionalWorld`):** Non-fiction projects (`biosphere`, real-Earth `geodesy`, `historical`, `engineered`) enforce real-world sourced `.q42` vaults (`synth_production_rules`). Purely fictional worlds (`fiction = true`, `evidenceProfileKind = "FictionalWorldCanon"`) incur zero penalty for inventing fictional species or geography—while still verifying **internal self-consistency** against the author's own lore/world-bible `.q42`.
>
> **Dual-Mode Separation:** `EvidenceNeglectViolation` slashing applies **strictly to AI `ModelProcessAgent`s**, never to `values:NaturalPerson` (`did:qi`) creators. Natural persons receive zero slashes and see a gentle **Evidence Grounding & Fact-Check** card highlighting applied facts and unused `.q42` notes.

---

## 1. Five Canonical `.q42` Evidence Vault Profiles (`synthg:EvidenceVaultProfile`)

| Profile (`evidenceProfileKind`) | Core Synth Morphisms & Tools | Required Multi-Source `.q42` Facets | Downstream Output Conformance Checks (`.10d`/`.m64`/`.hmc`) |
| :--- | :--- | :--- | :--- |
| **`SpeciesTaxon`** *(E1 — Biosphere)* | `qualia.species.assemble_corpus`, `synth_bioportal`, `synth_production_rules`, `synth_compile_q42` | Multi-site taxonomy & citations, geographic range polygons, habitat/biome strata, morphometric size/mass `[min_mm, max_mm]`, anatomical structures (`FMA`/`UBERON`), ethology/locomotion gait, phenology, `TK`/`BC` labels | `.10d` AABB metric bounds match `.q42` morphometrics; anatomical radial layers match `FMA`/`UBERON`; `B3` gait matches `.q42` locomotion; scene placement lies inside native range via **RCC8** (`qualia.knowledge.solve_causal_temporal_rcc8`) |
| **`EarthTerrainGis`** *(E2 — Real-Earth Location)* | `synth_bookmarks kind=gis`, `synth_jobs`, `hypermedia.geodesy.*`, `hypermedia.locus.transcode_geospatial_vector` | WGS84 origin & bbox, DEM height-map elevation range & vertical datum, watercourse/hydrography thalweg polylines, soil/geology strata, climate zone, **native flora & fauna roster (`nativeTaxonIri`)**, excluded/invasive blocklist (anti-*Liquidambar*) | `.m64` origin & elevation RMSE (`demElevationRmseMm`) match DEM; channels align with `.q42` hydrography (`watercourseAlignmentBps >= 8500`) & flow downhill; **ASP closed-world check** confirms every placed biosphere `AREF` belongs to `nativeTaxonIri` (`nonNativeSpeciesViolationCount == 0`) |
| **`HistoricalRepresentation`** *(E3 — Period / Heritage)* | `bind_evidence_fragments`, `qualia.governance.validate_domain_shacl_and_tk_bc`, `synth_compile_q42` | Exact temporal span (`periodStartYear`, `periodEndYear`), locality, archival dimensions/materials/construction methods, period attire/vehicles/tools/flora, primary citations, **anachronism blocklist**, `TK`/`BC` cultural consent snapshots | Allen interval / ASP check confirms every composed `AREF` asset's `temporalValidityRange` overlaps `[periodStartYear, periodEndYear]` (`anachronismViolationCount == 0`); material & structural specs match archival assertions; `TK`/`BC` SHACL pass |
| **`EngineeredReference`** *(E4 — CAD / Science)* | `qualia.epistemics.audit_research_and_grounding`, `verify_verbatim_span_and_context_entailment` | CAD/blueprint tolerances, material/kinematic specs (wheelbase, door swing, clearance), safety standards, dataset/instrument lineage | `.10d` dimensions, `B2` kinematics, and material `.emf` properties conform directly to `.q42` engineering assertions |
| **`SpaceAstrophysical`** *(E5 — Space / Orbital / Spectral)* | `hypermedia.cosmos.*`, `qualia.relativity.*`, `hypermedia.electromagnetics.*`, `synth_compile_q42` | IAU/SPICE ephemeris & orbital elements, mass/radius/`surfaceGravityMmPerS2`, axial tilt/rotation, `surfacePressurePa` (`0` = vacuum), regolith/surface $R(\lambda)$, stellar illuminant SPD (`AM0`/M-star), magnetosphere & Gaia/Hipparcos frame | Symplectic `orbitalEnergyDriftBps <= 100`; `B15` gravity scaling & vacuum silence; `.emf` spectral reflectance & multi-illuminant chromatic sweep pass ([Doc 18](18-space-physics-gravity-and-spectral-emf-radiance.md)) |

*(A fifth literal **`FictionalWorldCanon`** checks internal lore self-consistency for `fiction = true` worlds without requiring external real-world citations.)*

---

## 2. Quantitative Evidence-to-Output Binding Engine (`synthg:EvidenceUtilizationReport`)

To prove a `.q42` vault was genuinely **used**—not merely parked beside the output—Synth enforces three tamper-evident links:

1. **`boundEvidenceQ42Sha256` Sealed in `CBLD`:** The exact SHA-256 of the source evidence `.q42` is embedded inside the output `.10d`/`.m64`/`.hmc` `CBLD` provenance section.
2. **Concrete `EvidenceBindingAssertion` Links (`parameter_id ← q42_assertion_iri`):** Proven via the host's `synth.tool-trace/v1` showing live `query_q42_sparql_and_n3` / `query_sparql` reads returning those exact assertions before `synth_produce_present` sealed the asset.
3. **Final-Output Conformance Probes:** Verifies the sealed geometry, terrain, taxa roster, era tags, and `B1`–`B14` behaviors actually satisfy each bound assertion.

```mermaid
flowchart LR
    S["Multi-Site / GIS / Archival\n& BioPortal Sources"] --> Q["Sealed Evidence .q42 Vault\n(boundEvidenceQ42Sha256)"]
    Q --> T["Host SPARQL / N3 / RCC8 / ASP\nBinding Trace (tool-trace/v1)"]
    T --> O["Sealed Output\n(.10d / .m64 / .hmc / .qac)"]
    Q --> V["Evidence Conformance Verifier\n(evidence_grounding.rs)"]
    O --> V
    T --> V
    V --> R["EvidenceUtilizationReport\n(4-axis bps + Jøsang Fusion)"]
    R --> SC["DeliveryScorecard & Rules 25a-25d / P7\n(PENDING_HUMAN_REVIEW)"]
```

### Exact Integer-`bps` Composite Formula (`u128` + `div_round_bankers_u128`)

| Metric (`camelCase` IRI / `snake_case` JSON) | Weight (`bps`) | What It Measures |
| :--- | :---: | :--- |
| **`evidenceCollectionCompletenessBps`** | `2500` | Required `.q42` profile facets populated with zero unresolved Belnap `Both` contradictions |
| **`evidenceConstraintConsumptionBps`** | `3000` | Fraction of applicable `.q42` assertions **queried & bound** into downstream `.vibe`/`.10d`/`.m64` parameters (directly defeats unread "shelfware `.q42`") |
| **`evidenceOutputConformanceBps`** | `3500` | Fraction of `.q42` assertions **verified true on the final sealed output** (morphometrics, DEM RMSE, watercourse alignment, native taxa, era overlap, gait) |
| **`evidenceSourceDiversityBps`** | `1000` | Multi-source corroboration fused via Jøsang Subjective Logic `(b, d, u, a)` ([Doc 16](16-qualiadb-logic-engines-and-non-monotonic-metrics.md)) |

```text
EvidenceUtilizationCompositeBps = div_round_bankers_u128(
    2500 * evidenceCollectionCompletenessBps
  + 3000 * evidenceConstraintConsumptionBps
  + 3500 * evidenceOutputConformanceBps
  + 1000 * evidenceSourceDiversityBps,
  10000
)
```

---

## 3. AI Accountability (Rules `25a`–`25d` & `P7`), Human Coaching & Scorecard Readout

### Deterministic N3Logic Rules (`ontology/synth-scoring-rules.n3`)

* **Rule 25a (`EvidenceNeglectViolation`, `-120 pts`, Quarantine-severe if `consumption == 0`):** AI claims complete with `evidenceConstraintConsumptionBps < minEvidenceConsumptionBps` joined from the locked `EvidenceVaultProfile`.
* **Rule 25b (`EvidenceNeglectViolation`, `-120 pts`):** AI claims complete with `evidenceOutputConformanceBps < minEvidenceConformanceBps` joined from the locked `EvidenceVaultProfile`.
* **Rule 25c (`EvidenceNeglectViolation`, `-120 pts`, Quarantine-severe):** AI claims complete with `nonNativeSpeciesViolationCount > 0`.
* **Rule 25d (`EvidenceNeglectViolation`, `-120 pts`, Quarantine-severe):** AI claims complete with `anachronismViolationCount > 0`.
* **Rule P7 (`evidence-faithful-craftsman` — Gold, `+75 pts`, `ProjectWide`):** Verified submission achieves `evidenceUtilizationCompositeBps >= 9000`, `nonNativeSpeciesViolationCount == 0`, and `anachronismViolationCount == 0`.

### Scorecard Block Example

```text
--------------------------------------------------------------------------------
7. EVIDENCE .q42 GROUNDING & CONFORMANCE (v2.8, Doc 17)  [✓ FAITHFUL: 9500 bps]
   Profile: SpeciesTaxon | boundEvidenceQ42: 4444..4444 | Fictional: false
   - Collection Completeness (2500):        9600 bps  (all facets, 0 Belnap Both)
   - Downstream Consumption (3000):         9400 bps  (47/50 assertions queried+bound)
   - Final Output Conformance (3500):       9600 bps  (AABB, FMA layers, B3 gait, RCC8 OK)
   - Multi-Source Diversity (1000):         9200 bps  (Jøsang b:9120 d:240 u:640)
   - GIS / Ecology / Era Guards:            nonNative: 0  |  anachronisms: 0
   - Award Eligible: evidence-faithful-craftsman (Gold +75 pts, Rule P7)
--------------------------------------------------------------------------------
```

---

## 4. Cross-References

- Hybrid Species Encyclopedia + 3D Specimen worked example: [`examples/hybrid-encyclopedia-and-specimen.q42.yaml`](examples/hybrid-encyclopedia-and-specimen.q42.yaml)
- 14-class AI slashing taxonomy: [`02-lifecycle-objectives-and-scoring.md`](02-lifecycle-objectives-and-scoring.md)
- QualiaDB 12-engine formal logic (RCC8, ASP, Jøsang, Paraconsistent): [`16-qualiadb-logic-engines-and-non-monotonic-metrics.md`](16-qualiadb-logic-engines-and-non-monotonic-metrics.md)
- Space & Astrophysical Evidence (E5), `B15` Multi-Gravity & Spectral EMF Radiance: [`18-space-physics-gravity-and-spectral-emf-radiance.md`](18-space-physics-gravity-and-spectral-emf-radiance.md)
- Canonical ontology & Rules `25a`–`25d` / `P7`: [`ontology/synth-gamification.n3`](ontology/synth-gamification.n3), [`ontology/synth-gamification.shacl.ttl`](ontology/synth-gamification.shacl.ttl), [`ontology/synth-scoring-rules.n3`](ontology/synth-scoring-rules.n3)
