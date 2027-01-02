# 15 — Synth Capability Utilization, Tool-Use Mastery & Anti-Underutilization Methodology

**Author / Architect:** Timothy Charles Holborn  
**Contact:** <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**Date:** 2 January 2027  
**Version:** 2.9 (Hardened Specification — 11 Archetypes, 14 Families, Anti-Cheat & Non-Diluting Uplift)  
**License:** Copyright (c) 2027 Timothy Charles Holborn. Licensed under Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0) during active development, aligned with finite-recoupment Permissive Commons commercial licensing. Preserves the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## Executive Summary

A deliverable can pass a superficial visual check—or even appear complete—while failing to use Synth's actual production stack. Agents routinely leave high-leverage capabilities idle: skipping `synth_find` and hallucinating tools are missing, calling bare-default primitive cubes/lofts instead of `auto_realism` and procedural material DAGs, emitting monolithic meshes instead of two-tier `AREF`/`IOVR`/`INST` assemblies, invoking the wrong execution host (`vibe_invoke` instead of `synth_produce_present`), bypassing `synth-audit` with external Playwright/Node scripts, or firing dead-code calls purely to inflate logs.

Synth exposes **1,300 catalog morphisms across 84 categories** (backed by `3,900` `NQuin48` contract facts; [`agent-instructions/README.md`](../../agent-instructions/README.md)), ~35 MCP tools, the 36-technique / 11-guild `synth_auto_realism` pipeline, and the `synth-audit` pure-CDP & 4-stage conformance suite.

This methodology establishes a **deterministic, zero-self-report framework** for measuring:
1. Whether the required and expected capabilities of Synth were actually **discovered and invoked**.
2. Whether each tool/morphism was invoked **properly** (live dataflow, valid arguments, full fidelity inputs, corroborated in sealed output) rather than superficially or erroneously.
3. Whether any **forbidden external bypass** or **cargo-cult tool spam** occurred.
4. Clear **5-axis integer-`bps` ratings**, a **5-level per-tool proficiency rubric (`L0`–`L4`)**, and actionable **remediation hints** embedded directly in every post-"Done" `DeliveryScorecard` ([Doc 13](13-visual-guidance-cards-behaviors-and-scorecards.md)) and tracked as **League Index #7** ([Doc 05](05-provenance-league-and-distillation.md)).

> [!IMPORTANT]
> **Egalitarian Meritocracy & Dual-Mode Separation:** Every AI agent (`synthg:ModelProcessAgent`, `values:ArtificialAgent`)—tiny local `.p64` cartridge or frontier API—is audited under identical deterministic rules with zero pedigree bias. `synthg:CapabilityUnderutilizationViolation` slashing applies **strictly to AI agents**, never to `values:NaturalPerson` (`did:qi`) creators. Natural persons receive zero slashes and see friendly **Synth Toolkit Mastery & Discovery Tips** linked to `DiscoveryAward` and `CraftDisciplineTrack`.

---

## 1. The Four Capability Utilization Failure Modes & Anti-Spam Defense

| Failure Mode | Description | Concrete Synth Examples | Detection Mechanism |
| :--- | :--- | :--- | :--- |
| **Mode 1: Capability Omission** *(Blindness / Neglect)* | Failing to invoke Synth tools or morphisms that the task contract requires or strongly expects | Skipping `synth_find` / `synth_operation_contracts`; omitting `synth_bioportal` / `synth_production_rules` on non-fiction biosphere taxa (`fiction=false`); skipping `synth_auto_realism` / `cook_material_graph` / `bake_mesh_maps_cage`; flattening assemblies instead of `AREF`/`IOVR`/`INST`; skipping `synth_audit_image_pack`, `synth_validate_model`, `synth_verify_outputs`, or `synth_audit_conform` | Server-side `synth.tool-trace/v1` vs. `TaskCapabilityProfile` (`Required` & `Expected` sets) |
| **Mode 2: Shallow or Improper Invocation** *(Misuse)* | Calling a Synth tool poorly—wrong host, bare defaults, placeholder shortcuts, or ignored failures | Calling `vibe_invoke` instead of `synth_produce_present` (`wrong_execution_host`); `primitive_box_loft_only` on Hero assets; calling `compile_vertebrate_anatomy_10d` comparative ellipsoid for a named hero organ instead of loft/revolve/boolean; passing unknown argument keys; calling `synth_colab` without completing 5-step remediation; ignoring `Fail` tiles from `synth_audit_image_pack` | Host error codes + AST argument inspection (`extract_vibe`) + `audit_vibe_authoring_quality` + binary section check |
| **Mode 3: Tool Bypass / Forbidden Workarounds** | Working around Synth with deprecated, unattested, or disallowed external tooling | Using Playwright / Node `.mjs` / `verify_corpus_hmc.py` instead of `synth-audit`; minting per-scene Rust binaries; shipping raw unattested `.glb`/`.obj` files bypassing `synth_convert_3d` and `source-asset-licensing.n3` | Workspace/process scan + missing provenance/receipt SHA-256 bindings (`forbiddenToolBypassCount > 0`) |
| **Mode 4: Cargo-Cult Tool Spam** *(Anti-Gaming)* | Invoking irrelevant or unused morphisms purely to inflate tool counts or mimic mastery | Calling `bake_mesh_maps_cage` or `erode_geomorphic_heightfield` and discarding the returned handle; repeatedly retrying identical malformed calls without checking `synth_operation_contracts` | **AST Dataflow Liveness** (handle must flow into sealed output) + **Binary Section Corroboration** + **`toolPrecisionBps`** |

---

## 2. Deterministic Expected Capability Matrix (`synthg:TaskCapabilityProfile`)

Every `ProjectContract` ([Doc 13](13-visual-guidance-cards-behaviors-and-scorecards.md)) attaches a `TaskCapabilityProfile` classifying Synth tools and morphisms into **three obligation tiers**:

* **`Required`:** Mandatory for the archetype. Omitting or failing to corroborate any `Required` capability forces `requiredCoverageBps < 10000`, which disqualifies `Exemplary` / `Proficient` grades and triggers `CapabilityUnderutilizationViolation` for AI agents claiming `"done"`.
* **`Expected`:** Strongly indicated for high-craft production on this archetype. Omitting an `Expected` item reduces `expectedBreadthBps` unless exempted by the project's `CreativeIntentProfile` (e.g., `StylizedIllustrative`) or a Steward-signed `CapabilityWaiver`.
* **`OptionalMastery`:** Specialized domain morphisms across Synth's 84 categories (Waves 3B–14). Unused items incur **zero penalty**; effectually wired items earn mastery credit and `L4` proficiency eligibility.

### 2.1 Eleven-Archetype Default Capability Matrix (Expanded for Full Synth Surface, `COV-05`, v2.9)

> **Orthogonality Rule (`IMP-06`):** `synth_find` and `synth_operation_contracts` are evaluated strictly inside **`discoveryDisciplineBps`** (not duplicated inside `required_capabilities` or `expected_capabilities`). In Clean-Baton relays, `capability_audit.rs` filters expectations by each `CapabilityExpectation`'s **`applicableStages`** (`qprod:Stage*`).

| Task Archetype | `Required` (Fail-Closed) | `Expected` (Waiverable) | `OptionalMastery` Examples (84-Category Expansion) |
| :--- | :--- | :--- | :--- |
| **1. Hero Made-World 3D Asset** (`qualia-poiesis`) | `hypermedia.manifold.compile_10d_pbr`, `synth_auto_realism`, `synth_audit_image_pack`, `synth_validate_model`, `synth_verify_outputs` *(+ `step_island_xpbd` / `query_direct_space` when behavioral packs active)* | `unwrap_slim`, `compute_mikktspace`, `cook_material_graph`, `bake_mesh_maps_cage`, `synth_hero_materials` | `validate_pbr_albedo`, `reconstruct_parametric_brep`, `compile_structural_frame`, `drill_hole_stack_and_thread`, `synthesize_enclosure_features` |
| **2. Non-Fiction Biosphere Taxon** (`intenteco`, `fiction=false`) | `synth_production_rules`, `synth_compile_q42` (or admitted evidence `.q42`), `synth_validate_model`, `synth_audit_image_pack`, `synth_verify_outputs` | `synth_bioportal`, `synth_auto_realism` (11-guild check, anti-*Liquidambar* guard), `fspm_vascular_grow` (flora) / `rig_biomechanical_archetype` (fauna) | `synthesize_prospect_leaf_emf`, `step_fauna_cpg_respiration_lwir_and_magnetoreception`, `admit_skl2_enthesis_and_lineage_weights`, `audit_stand_biodiversity_allometry` |
| **3. Multi-Asset Interactive Scene** | `AREF`/`IOVR`/`INST` constituency seal, `synth_audit_image_pack`, `synth_audit_preflight`, `synth_audit_conform`, `synth_audit_browser_check` (pure-CDP) | `erode_geomorphic_heightfield`, `navigate_funnel_orca`, `couple_continuum_xpbd`, `route_input_action`, `build_canopy_shadow_pyramid` | `compile_two_tier_forest_assembly`, `pack_plane_split_blocks`, `bake_raytraced_emf_impostor_10d`, `plan_hmc_semantic_working_set`, `compile_scene_focus_graph` |
| **4. External 3D Conversion** (`.glb`/`.gltf`/`.obj`/`.stl`) | `synth_convert_3d` (validates `source-asset-licensing.n3`, seals `CBLD` + `PROV` + `HOLO`), `synth_validate_model`, `synth_audit_image_pack`, `synth_verify_outputs` | `synth_auto_realism`, `synth_audit_conform`, `export_gltf_glb_10d` | `audit_assembly_clearance`, `verify_cavity_enclosure_witness`, `remesh_intrinsic_quad_field_and_boolean_sdf_csg` |
| **5. Colab Ultra Burst Offload** | `synth_colab` (`action="routines"` check + burst op), all **5-step quarantine-to-master remediation steps**, `synth_validate_model`, `synth_audit_image_pack`, `synth_verify_outputs` | `orchestrate_colab_burst_quarantine_wave`, `bake_mesh_maps_cage`, `cook_material_graph` | `reconstruct_parametric_brep`, `seal_multi_tier_hmc_embodiment`, `solve_full_prb_svbrdf_and_sdf_inverse` |
| **6. Storytelling & H6 Broadcast / Spatial Audio** | `synth_story_init`..`synth_story_assemble`, `synth_h6_master_export` (Harding `< 3000` mHz gate), `synth_verify_outputs` | `synth_annotations` (Dailies), `synth_cook_dag`, `render_pdc_daw_session_vbap_and_aiff`, `binauralize_personalized_sofa_hrtf_and_dolby_adm` | `transcode_edl_fcpxml_otio_and_cea_captions`, `retarget_viseme_lip_sync_and_facial_facs`, `grade_cdl_scopes`, `composite_aov_graph` |
| **7. Knowledge Graph / Ontology / Scholarly Publication** | `synth_compile_q42`, `query_sparql` (`vault_path`), `synth_audit_conform` (`--shapes all`), `validate_shacl` | `parse_rdf`, `typeset_paged_foliation`, `audit_bibliography_and_tex_review_proposals` | `compile_hcf_and_yaml_ld_q42`, `saturate_relational_egraph_and_smt_theories`, `bind_evidence_fragments`, `compile_epub3_accessible_media_overlay` |
| **8. Interactive `.qap` App / Aether UI / Kernel** | `pack_and_verify_qap_package` (`qapc`), `synth_audit_codebase`, `synth_audit_drivers` (`aether_rsx` / `etalon_gpu` / `chromium_cdp` / `webdriver_bidi` / `chora_ipc`) | `compile_aether_holo_glyph_and_hud_256`, `archive_and_prune_bitemporal_qar`, `synth_changelog_license` | `compile_openxr_hand_eye_foveated_session`, `evaluate_inventory_recipes_and_loot_tables`, `validate_qudt_bounds_and_reversibility_sidecar` |
| **9. GIS / Geodesy / Planetary Open-World** | `hypermedia.geodesy.*`, `synth_validate_model`, `synth_audit_preflight`, `synth_verify_outputs` | `synth_bookmarks` (`kind=gis`), `synth_jobs` (`fetch|ingest|compile`), `synth_build_cotter_watercourse`, `erode_geomorphic_heightfield` | `openworld [70]`, `meteorology [75]`, `oceanography [74]`, `geology [76]`, `urbanism [82]` morphisms |
| **10. Lifecycle Ops, Migration & Burst Verify** | `synth_qprod`, `synth_upgrade_assets` (`.qar`-backed, `dry_run=true` first), `synth_verify_outputs` | `synth_gpu`, `synth_sessions`, `synth_burst_offload`, `synth_hero_materials`, `synth_cook_dag` | `audit_zero_heap_sentinel_budget`, `verify_multi_backend_shader_bundle`, `pack_and_diff_hmc` |
| **11. Space, Astrophysical & Spectral EMF Scene** ([Doc 18](18-space-physics-gravity-and-spectral-emf-radiance.md)) | `hypermedia.cosmos.*` OR `hypermedia.electromagnetics.fit_spectral_basis_jakob`, `verify_mueller_surface_sheaf`, `seal_q42emf64_v4`, `synth_validate_model` | `project_observer_standpoint`, `project_metamer_nullspace`, `render_spectral_slice`, `integrate_symplectic_nbody_and_spice_ephemeris`, `synth_audit_image_pack` | `qualia.relativity.*`, `solve_mie_tmatrix_aerosol_and_pigment_scattering`, `raymarch_relativistic_disk`, `step_space_weather_aurora` |

**4-Tier Complexity Scaling (`GAM3-05`) & `inheritedDiscoveryTraceSha256`:**
- `TierS_Micro` / `Starter`: `Required` = `{ compile_10d*, synth_audit_preflight OR synth_verify_outputs }`; `Expected` = `{ synth_audit_image_pack (4 views) }`; `minCapabilityUtilizationBps = 6000`.
- `TierM_Standard`: adds `synth_validate_model`, `synth_audit_image_pack` (6 views); `minCapabilityUtilizationBps = 7000`.
- `TierL_Hero` / `TierXL_Chronicle`: full Archetype matrix (8 views + 3 slices where applicable); `minCapabilityUtilizationBps = 7500` / `8000`.
- Compact `.p64` specialists (`Edge4GiB`) delegated via a signed `CreativeBriefPacket` supply **`synthg:inheritedDiscoveryTraceSha256`** to inherit full `discoveryDisciplineBps` when the upstream planner already executed discovery for the invoked morphisms.

### 2.2 `synthg:CapabilityWaiver` (Preventing Bureaucratic Tool Spam)

No agent or creator should ever be forced to run a tool that makes no creative or technical sense for the task. A Steward (or an explicit `CreativeIntentProfile` template) may attach a signed `CapabilityWaiver` (`CapabilityWaiverShape` in SHACL) strictly to an **`Expected`** item—for example:
* Waiving `bake_mesh_maps_cage` under `CreativeIntentProfile = StylizedIllustrative` (preset `FlatVectorCel`).
* Waiving `fspm_vascular_grow` for a geological rock/mineral outcrop.
* Waived items are removed from the denominator of `expectedBreadthBps` (never penalized and never rewarded for fake calls). `Required` safety/licensing/validation gates (`synth_validate_model`, `source-asset-licensing.n3`, `VIS_ONLY` standpoint check, zero-Playwright rule) **cannot** be waived (`waivedObligationTier` strictly `"Expected"`, signed by `values:NaturalPerson` `did:qi`).

---

## 3. Five-Axis Rating System & Five-Level Per-Tool Proficiency Rubric

### 3.1 Five-Level Per-Tool Proficiency Scale (`synthg:ToolInvocationRating`)

Every `Required`, `Expected`, and invoked tool/morphism receives an exact deterministic rating:

| Level (`toolProficiencyLevel`) | Score (`bps`) | Criteria |
| :--- | :---: | :--- |
| **`L0_Omitted`** | `0` | Required or non-waived Expected tool was never invoked (or claimed "missing" without calling `synth_find`). |
| **`L1_MisusedOrBypassed`** | `1500` *(`0` for forbidden bypass)* | Wrong execution host (`vibe_invoke`), repeated schema/arg errors, ignored `Fail` diagnostics, placeholder box/loft/comparative-ellipsoid shortcut, or external forbidden workaround. |
| **`L2_BareDefaultOrStub`** | `4500` | Valid invocation with degenerate/bare defaults or missing available fidelity inputs (e.g., `compile_10d_pbr` with no UV01/tangents/normal/ORM maps, single-view screenshot instead of 8-view lightbox). *(Dead-code unused return handles with `toolDataflowLive = false` strictly score **`0` bps**, never `4500`!)* |
| **`L3_CompetentWired`** | `8000` | Properly parameterized, dataflow-live (`toolDataflowLive = true`), corroborated inside the sealed container/receipt (`toolArtifactCorroborated = true`), and returned audit defects resolved. |
| **`L4_FullCapabilityMastery`** | `10000` | Deterministic `L4` family bar met: e.g., `GeometryHolo` (`HOLO` v2 + harmonic LODs `k >= 4` + `raymarchMaxSteps <= 24`), `SurfaceLookDev` (`auto_realism` + SVT KTX2 + `validate_pbr_albedo`), `SceneConstituency` (`AREF`/`INST` dedup `> 0`), `DiagnosticImaging` (all 8 views + 3 slices + `0` triage warnings). |

### 3.2 Five Orthogonal Integer-`bps` Ratings (`synthg:CapabilityUtilizationReport`)

All consensus scores use `u128` integer arithmetic and banker's rounding (`div_round_bankers_u128`) — zero floating point:

| Axis (`camelCase` IRI / `snake_case` JSON) | Weight (`bps`) | Exact Formula | What It Measures |
| :--- | :---: | :--- | :--- |
| **1. `discoveryDisciplineBps`** | `1000` | Base `10000` minus penalties: `-4000` missing `synth_find` (or `inheritedDiscoveryTraceSha256`) before authoring, `-2500` missing `synth_operation_contracts` before multi-arg morphism, `-3000` per `wrong_execution_host`, `-4000` per `unverifiedMissingToolClaim` (clamped `>= 0`). Requires `discoveryHitOverlap >= 1` (`HACK-03`) | Ensures live catalog discovery instead of guessing or noise-spamming `synth_find(q="x")` |
| **2. `requiredCoverageBps`** | `3000` | `10000` if `RequiredTotal == 0`, else `div_round_bankers_u128(RequiredCorroborated * 10000, RequiredTotal)` | Fail-closed share of `Required` capabilities corroborated in sealed output |
| **3. `expectedBreadthBps`** | `2000` | `10000` if `ExpectedNonWaivedTotal == 0`, else `div_round_bankers_u128(ExpectedCorroborated * 10000, ExpectedNonWaivedTotal)` | Breadth of non-waived `Expected` Synth capabilities actively utilized |
| **4. `invocationQualityBps`** | `2500` | `coreMean = mean(toolProficiencyScoreBps over InvokedCore ∪ OmittedRequired)` + non-diluting **`OptionalMastery` uplift** (`+150 bps` per `L3`, `+250 bps` per `L4`, clamped `<= 10000`; `GAM3-03`) | Depth & correctness — trying extra `OptionalMastery` tools **never** lowers the mean! |
| **5. `toolPrecisionBps`** | `1500` | `div_round_bankers_u128(EffectualToolCalls * 10000, max(TotalToolCalls, 1))` *(read-only diagnostic calls `isDiagnosticCall = true` always count as effectual when schema-valid)* | Ratios of live, valid calls to total calls — penalizes spam & blind retry loops, never honest self-checks |

#### Composite Integer Formula

```text
CapabilityUtilizationCompositeBps = div_round_bankers_u128(
    1000 * discoveryDisciplineBps
  + 3000 * requiredCoverageBps
  + 2000 * expectedBreadthBps
  + 2500 * invocationQualityBps
  + 1500 * toolPrecisionBps,
  10000
)
```

### 3.3 Five Capability Mastery Grades (WCAG 1.4.1 Text + Shape Redundant)

| Grade (`capabilityMasteryGrade`) | Badge Tag | Deterministic Qualification Rule |
| :--- | :---: | :--- |
| **`Exemplary_FullSynthMastery`** | `[★ EXEMPLARY]` | `composite >= 9000` **AND** `requiredCoverageBps == 10000` **AND** `forbiddenToolBypassCount == 0` **AND** `deadCodeMorphismInvocations == 0` **AND** `unverifiedMissingToolClaim == false` |
| **`Proficient_WellUtilized`** | `[● PROFICIENT]` | `composite 7500..=8999` **AND** `requiredCoverageBps == 10000` **AND** `forbiddenToolBypassCount == 0` **AND** `unverifiedMissingToolClaim == false` |
| **`Partial_Underutilized`** | `[▲ PARTIAL]` | `composite 5500..=7499` **AND** `forbiddenToolBypassCount == 0` *(warns on missed Expected tools; below `7500` fails strict Hero contracts)* |
| **`Deficient_MisusedOrOmitted`** | `[■ DEFICIENT]` | `composite < 5500` **OR** `requiredCoverageBps < 10000` *(while `forbiddenToolBypassCount == 0`)* |
| **`Bypassed_Disqualified`** | `[✕ BYPASSED]` | `forbiddenToolBypassCount > 0` *(overrides composite score unconditionally)* |

---

## 4. Dual-Layer Host Evidence & Artifact Corroboration

Self-reported tool lists are **never** trusted. Synth proves capability utilization through three cross-linked, tamper-evident signals:

1. **Host-Captured Tool Trace (`synth.tool-trace/v1`):**
   - Emitted server-side by `synth-mcp` / `synth_produce_present` / `synth-audit` (SHA-256 sealed).
   - Records every MCP call and `capability.invoke(id, args)` with: exact morphism/tool ID, host (`AssetHost` vs. `PoetSnapshot`), argument key presence mask (without leaking secrets), exit status / error class (`wrong_execution_host`, `unknown_arg`, `validation_failed`), and output handle digest.
2. **AST Dataflow Liveness (`extract_vibe` Extension):**
   - Builds on [`crates/synth-audit/src/codebase/extract/vibe_lang.rs`](../../crates/synth-audit/src/codebase/extract/vibe_lang.rs) (`extract_vibe()`) and [`crates/synth-audit/src/conformance/quality.rs`](../../crates/synth-audit/src/conformance/quality.rs) (`audit_vibe_authoring_quality()`).
   - Traces backward from the sealed root output (`compile_10d*`, `present`, `seal_multi_tier_hmc_embodiment`, `export_*`). Any `capability.invoke` whose return handle is unreachable from a sealed output is flagged as **dead-code** (`toolDataflowLive = false`, increments `deadCodeMorphismInvocations`).
3. **Binary Section Corroboration Across 14 Capability Families (`COV-05`, backed by generated `category-corroboration-map.q42.yaml` across all 84 `synth_ontology_categories`):**
   - Confirms the sealed artifacts actually contain the section/signature expected from the invoked tool:

| Capability Family | Example Binary / Receipt Corroboration |
| :--- | :--- |
| `Discovery` | `synth.tool-trace/v1` timestamped `synth_find` / `synth_operation_contracts` with `discoveryHitOverlap >= 1` |
| `ResearchEvidence` | Admitted `.q42` vault + `CBLD` citation quins + `synth_production_rules` pass |
| `GeometryHolo` | `HOLO` (`0x0306`), `M64HoloRecord`, harmonic LODs $k=0..K$, non-box/loft AST check |
| `SurfaceLookDev` | `MAT5`, `TXVR` (`0x0412`), `MM64`, UV01 + MikkTSpace tangents, `cooked` SVT KTX2/EXR |
| `KineticsBehavior` | `SKL2` skin/joint section, `XPBD`/`ActionChannelbag` trace in `BehavioralSimulationProofBundle` |
| `AcousticsMedia` | `.qac` spatial metadata, HOA/WFS tracks, Harding `< 3000` mHz receipt |
| `SceneConstituency` | Two-tier `AREF` + `IOVR` + `INST` sections with deduplication ratio `> 0` |
| `DiagnosticImaging` | `diagnostic-imaging-receipt.q42.yaml`, `lightbox.png`, `diff_lightbox.png` (exact tile count + `VIS_ONLY`) |
| `ValidationConformance` | `synth_validate_model` + `synth_verify_outputs` + `synth-audit conform` + all 5 `DriverKind`s (`chromium_cdp`, `webdriver_bidi`, `chora_ipc`, `etalon_gpu`, `aether_rsx`) |
| `LicensingProvenance` | `PRV1` + `CBLD` + `PROV` validated against `source-asset-licensing.n3` |
| `QapAppAndUiRuntime` | `QAP\0` 64-byte align, `QECP-87`, `AetherRsxDriver` AccessKit tree |
| `GeodesyOpenWorldGis` | `.m64` heightfield/strata, `synth_bookmarks kind=gis` provenance, `openworld [70]` sectors |
| `MultiPhysicsCadDfm` | `dfmWatertight`, `L0`–`L6` conservation, `materials [80]` / `robotics [79]` / `ergonomics [81]` receipts |
| `ArchiveCryptoGovernance` | `.qar` 4-timestamp chain-of-custody, `QECP-87`, `synth_changelog_license` |

### 4.2 White-Hat Capability Anti-Cheat (`HACK-03`)

1. **Constant-Folded AST + Causal Ablation & Payload Entropy:** Evaluate `deadCodeMorphismInvocations` strictly on the **final sealed `.vibe` / `.10d` build graph** (exempting pruned `LookDevFork` and `HypothesisProbe` exploration!). Run constant-folding/dead-branch elimination, enforce `minTextureEntropyMilliBits >= 2000` (`>= 256 px` Hero `TXVR`/`MM64`), and require deterministic **ablation delta** for `L3`/`L4` claims: replacing the morphism's output with neutral defaults must shift rendered `beauty`/`normal`/`orm` RMS by `>= 150 bps` (or structural mass by `>= 500 bps`, defeating `1 mm` hidden-bolt `quality.rs` bypasses).
2. **Discovery-to-Invocation Lineage Binding:** Require `discoveryHitOverlap >= 1` (`>= 1` ID returned by `synth_find` / `synth_operation_contracts` invoked live in the sealed artifact).
3. **Input-Origin Provenance Firewall:** Under authored-from-scratch archetypes (1–3), reading any external `.glb`/`.gltf`/`.obj`/`.stl` under `SYNTH_INPUT_ROOT` not listed in `ProjectContract.approvedExternalInputs` triggers `forbiddenToolBypassCount += 1` (`Bypassed_Disqualified` + `LicensingProvenanceViolation`).

When any `Required` or non-waived `Expected` capability fails corroboration, the auditor emits a structured **`synthg:MissedCapabilityFinding`** naming:
- `suggestedToolOrMorphismId` (exact live catalog ID)
- `capabilityObligationTier` (`Required` | `Expected`)
- `observedShortcut` (e.g., `"bare compile_10d without UV01/ORM maps"`)
- `remediationHint` (one-line actionable instruction pointing to the matching `agent-instructions/<category>.md` file)

---

## 5. AI Accountability, Provenance League Index #7, Distillation & Human Coaching

### 5.1 AI Agent Slashing & Award Rules (`ontology/synth-scoring-rules.n3`)

* **Rule 23a (`CapabilityUnderutilizationViolation` + `UnsubstantiatedClaimFlag`):** AI `ModelProcessAgent` asserts `claimedComplete = true` with `requiredCoverageBps < 10000`.
* **Rule 23b (`CapabilityUnderutilizationViolation` + `UnsubstantiatedClaimFlag`):** AI `ModelProcessAgent` asserts `claimedComplete = true` with `forbiddenToolBypassCount > 0`.
* **Rule 23c (`CapabilityUnderutilizationViolation` + `UnsubstantiatedClaimFlag`):** AI `ModelProcessAgent` asserts `claimedComplete = true` with `unverifiedMissingToolClaim = true`.
* **Rule 23d (`CapabilityUnderutilizationViolation`, `-100 pts`):** AI `ModelProcessAgent` asserts `claimedComplete = true` with `capabilityUtilizationCompositeBps < minCapabilityUtilizationBps` joined from the locked `TaskCapabilityProfile` via `evaluatesCapabilityProfile` (`-150 pts` Quarantine-severe for `forbiddenToolBypassCount > 0` or `unverifiedMissingToolClaim == true`).
* **Rule P6 (`full-synth-mastery` — `Gold`, `+60 pts`, `ProjectWide`):** Verified submission achieves `capabilityUtilizationCompositeBps >= 9000`, `requiredCoverageBps == 10000`, `forbiddenToolBypassCount == 0`, `deadCodeMorphismInvocations == 0`, and `unverifiedMissingToolClaim == false`.

### 5.2 Provenance League Index #7 (`capabilityMasteryBps`) & `.p64` Distillation

`capabilityMasteryBps` joins the Provenance League ([Doc 05](05-provenance-league-and-distillation.md)) as the **7th rolling-window index** (mean `capabilityUtilizationCompositeBps` over the last 50 substantive tasks), directly exposing models that pass tasks through crude brute force or external hacks versus models that genuinely master Synth.

Contrastive DPO/GRPO pairs harvested for `synth-p64-forge` include `capability_delta_reasons` (e.g., chosen trajectory discovered `bake_mesh_maps_cage` + `synth_auto_realism` + 8-view+3-slice imaging, rejected trajectory skipped discovery and emitted `primitive_box_loft_only`), training local `.p64` specialist cartridges to use Synth idiomatically on the first attempt.

### 5.3 Natural-Person Creators (Zero Slashing, Toolkit Coaching)

For `values:NaturalPerson` (`did:qi`) creators, `CapabilityUtilizationReport` is strictly **non-punitive**:
* Zero slashing, zero disqualification banners, zero token shaming.
* Displays a collapsible **"Synth Toolkit Discovery & Mastery"** card highlighting up to 3 high-impact Synth morphisms the creator hasn't tried yet for their current asset type, feeding voluntary `DiscoveryAward` milestones and `CraftDisciplineTrack` growth.

---

## 6. Post-"Done" `DeliveryScorecard` Integration

```mermaid
flowchart LR
    P["TaskCapabilityProfile\n(Required / Expected / Optional\n+ Waivers)"] --> E["Capability Utilization Auditor\n(capability_audit.rs)"]
    T["Host Tool Trace\n(synth.tool-trace/v1)"] --> E
    A["AST Dataflow Liveness\n(extract_vibe + quality.rs)"] --> E
    B["Binary Section Check\n(HOLO/MAT5/TXVR/SKL2/AREF/CBLD)"] --> E
    E --> R["CapabilityUtilizationReport\n(5-axis bps + L0-L4 ratings\n+ MissedCapabilityFindings)"]
    R --> S["DeliveryScorecard\n(PENDING_HUMAN_REVIEW)"]
    R --> L["Provenance League Index #7\n(capabilityMasteryBps, AI only)"]
```

### Scorecard Section Wireframe

```text
--------------------------------------------------------------------------------
5. SYNTH CAPABILITY UTILIZATION         [★ EXEMPLARY]  Composite: 9630 / 10000
   - Discovery Discipline (1000):       10000 bps  (synth_find + contracts OK)
   - Required Coverage (3000):          10000 bps  (8 / 8 corroborated)
   - Expected Breadth (2000):           10000 bps  (5 / 5 non-waived corroborated)
   - Invocation Quality (2500):          9000 bps  (4x L4, 4x L3, 0x dead-code)
   - Tool Precision (1500):              9200 bps  (23 / 25 effectual calls)
   - Forbidden Bypasses: 0   |   Dead-Code Calls: 0   |   Missing Claims: 0
   - Per-Tool Ratings:
       synth_find                          [L4_FullCapabilityMastery] 10000 bps
       hypermedia.manifold.compile_10d_pbr [L4_FullCapabilityMastery] 10000 bps
       synth_auto_realism                  [L4_FullCapabilityMastery] 10000 bps
       synth_audit_image_pack (8v+3slice)  [L4_FullCapabilityMastery] 10000 bps
       hypermedia.kinetics.step_island_xpbd[L3_CompetentWired]         8000 bps
       hypermedia.kinetics.query_direct_space [L3_CompetentWired]      8000 bps
       synth_validate_model                [L3_CompetentWired]         8000 bps
       synth_verify_outputs                [L3_CompetentWired]         8000 bps
   - Award Eligible: full-synth-mastery (Rule P6)
--------------------------------------------------------------------------------
```

---

## 7. Cross-References

- Complete worked example with Attempt #1 (`Deficient_MisusedOrOmitted`) → Attempt #2 (`Exemplary_FullSynthMastery`): [`examples/asset-project-requirements-and-scorecard.q42.yaml`](examples/asset-project-requirements-and-scorecard.q42.yaml)
- Visual Guidance Cards, Behavioral Contracts & Post-"Done" Scorecards: [`13-visual-guidance-cards-behaviors-and-scorecards.md`](13-visual-guidance-cards-behaviors-and-scorecards.md)
- Cross-Domain Work Assessment Rubrics: [`14-cross-domain-work-assessment-rubrics.md`](14-cross-domain-work-assessment-rubrics.md)
- Provenance League (now 7 indices) & `.p64` Distillation: [`05-provenance-league-and-distillation.md`](05-provenance-league-and-distillation.md)
- Existing AST extractor & quality audit: [`crates/synth-audit/src/codebase/extract/vibe_lang.rs`](../../crates/synth-audit/src/codebase/extract/vibe_lang.rs), [`crates/synth-audit/src/conformance/quality.rs`](../../crates/synth-audit/src/conformance/quality.rs)
- Canonical ontology & N3 Rules 23a–23d / P6: [`ontology/synth-gamification.n3`](ontology/synth-gamification.n3), [`ontology/synth-gamification.shacl.ttl`](ontology/synth-gamification.shacl.ttl), [`ontology/synth-scoring-rules.n3`](ontology/synth-scoring-rules.n3)
