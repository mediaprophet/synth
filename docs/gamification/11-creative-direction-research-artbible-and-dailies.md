# 11 — Creative Direction: Research Dossiers, Art Bibles, Regimes & Dailies

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** CC BY-NC-ND 4.0 (aligned with finite-recoupment Permissive Commons commercial licensing; UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## 1. Purpose

Creative world-building cannot be graded like a rigid unit test. This specification bridges real studio craft with Synth's deterministic ledger across six areas:

1. **Stage-1 `ResearchDossier` 6-Facet Rubric & Cross-Asset Reusability Bonus**
2. **Stage-2 Mission/Scene `ArtBible`, 4 Look-Dev Study Plates & Image-Gen Provenance**
3. **Unified `CreativeIntentProfile` (5 Regimes) & `VisualTriageProfile` (8 Context Profiles)**
4. **5-Step `synth_colab` Burst-to-Craft Quarantine & Remediation Protocol**
5. **Multi-Format Scene Continuity & 4-Layer Spatial Soundscape A/V Sync**
6. **4-Pass Staged Art-Direction Dailies over `{project}/.synth/annotations.json` (`annotations/v2`)**

---

## 2. Stage-1 `ResearchDossier` Rubric & Reusability Bonus

Link presence (`evidenceAttached == true`) is necessary but insufficient for authoritative ecological, scientific, or heritage work. A `synthg:ResearchDossier` scores `researchDepthBps` (`0..=10000`) across six weighted facets (only archetype-applicable facets enter the denominator):

| Facet Sub-Objective | Base Weight | Deliverable Standard |
| :--- | :---: | :--- |
| `research.field_photo_pack` | 20 pts | Multi-angle field/photogrammetry refs with colour-checker / neutral grey card / scale-bar metadata & lighting tags (`overcast_diffuse`, `direct_sun`, `understory_shade`) |
| `research.morphometric_scale_sheet` | 20 pts | Calibrated SI orthographic measurements (height, span, ratios, wall thickness, allometric min/median/max in `mm`/`m`) bound to `.q42` |
| `research.cross_section_anatomy` | 15 pts | Botanical/anatomical/mechanical cross-sections & joinery plates (e.g., tissue layers `d in [0,1]` or exploded CAD assemblies) |
| `research.state_phenology_matrix` | 15 pts | Structured variations across season/phenology, weather/moisture (dry/wet/frost), and time-of-day linked to `.emf` deltas |
| `research.acoustic_reference` | 15 pts | Measured Room/Site Impulse Responses (RIR), field ecoacoustic recordings, or material-impact foley refs with calibration metadata |
| `research.cultural_licensing_context` | 15 pts | Historical/ecological provenance, `source-asset-licensing.n3` clearance, and—where Indigenous heritage applies—explicit **Traditional Knowledge & Biocultural (TK/BC) Notices/Labels** + phonological attribution (`align_phonological_ipa_prosody_and_first_nations_lexicon`) |

* **Cross-Mission Adoption Bonus (Replaces Ad-Hoc Same-Mission Counting):** Applies to both `ResearchDossier` and `SharedKitLibrary` (`synthg:ReuseCreditEvent`): **`+15 pts` per distinct verified reusing Scene/Mission (`+25 pts` when reused by a different `StudioCrew` or Mission)**, capped at **`+120 pts` per dossier/kit**. Same-asset self-citations and unverified `M0` drafts earn `0`; credits never claw back on downstream deprecation.

---

## 3. Stage-2 Mission/Scene `ArtBible` & 4 Look-Dev Study Plates

Individual assets can look great in isolation yet clash inside an assembled Scene.

### 3.1 Mission/Scene `synthg:ArtBible`

* **`colour_script_beats`:** Ordered lighting/time-of-day/emotional beats with target key-luma (`milli`), contrast ratio (`bps`), dominant/accent spectral swatches, and atmospheric turbidity.
* **`shape_language_rules`:** Ratio/silhouette grammar (e.g., `70/20/10` primary/secondary/tertiary massing, bevel/edge-softness conventions, visual rest areas).
* **`negative_style_guardrails`:** Explicit "do-not-do" anti-patterns (e.g., oversaturated neon foliage, plastic specular roughness `< 0.25` on dry bark, uncanny symmetry) recorded as `oa:` annotations for `STAGE-7`.

### 3.2 Four Additional Look-Dev Plates in `TargetArtworkPack`

| Plate Sub-Objective | Suggested Base | Requirement |
| :--- | :---: | :--- |
| `art.silhouette_and_value_thumbs` | 15 pts | 3-value grayscale thumbnail + multi-distance silhouette plate (`Near` 100%, `Mid` 25%, `Far` 6%, `32×32 px` icon test) |
| `art.lighting_rig_study` | 15 pts | Key / fill / rim study + neutral 18%-grey & chrome-ball look-dev turntable (`AgX`, fixed EV) so `STAGE-6` compares materials under matched lighting |
| `art.material_state_matrix` | 15 pts | Condition grid (**Dry vs. Wet**, **Young vs. Aged**, **Pristine vs. Damaged**) mapped to `.emf` parameter shifts |
| `art.expression_pose_motion_sheet` | 20 pts | For `SKL2` fauna/characters: bind pose + 3 signature action/ethology silhouettes + key expressions/FACS/CPG targets |

### 3.3 Image-Generation Iteration Provenance

Every image-generated plate records `{ generator_id, prompt_sha256, seed, curation_round, selected_over_candidates_count }`. **Draft ideation is unscored and never slashed**; only plates explicitly promoted via `art.steward_lock` become `STAGE-6` parity baselines.

---

## 4. `CreativeIntentProfile` (5 Regimes) & `VisualTriageProfile` (8 Contexts)

Global photorealistic thresholds unfairly penalize stylized art, clean machined CAD, minimalist UIs, nocturnal scenes, and wispy foliage—while inviting Goodhart noise exploits. Both profiles are declared at `STAGE-2:SPECIFY` and locked by the Steward.

### 4.1 Universal Fail-Closed Invariants (ALWAYS Active Across All 5 Regimes)

Zero `astStubCount`, zero `blindEditCount`, `licensingCompliant == true`, `externalEgressRequests == 0`, `jsEvalCalls == 0`, `raymarchMaxSteps < 32`, `generalFlashPeakMilliHz < 3000`, `redFlashPeakMilliHz < 3000`, `magentaSentinelRatioBps < 100`, `hudOverlapPx2 == 0`, `oc:` unit-conflation firewall, and `values:NaturalPerson` no-slash guard.

### 4.2 Five `CreativeIntentProfile` Regimes

| Regime | Replaces / Relaxes | Enforces Instead |
| :--- | :--- | :--- |
| **`PhotorealBiosphere`** | None (full default) | Full `.emf`/BRDF conservation, `auto_realism` flora/material guards, `geometricCurvatureScoreBps >= 7500`, radial anatomy topology |
| **`StylizedIllustrative`** | Relaxes raw `albedoRgbStddevMilli` & `uniqueColors >= 256` | `paletteAdherenceBps >= 8000` vs. `ArtBible`, `valueSeparationBps >= 7000`, silhouette IoU `>= 8800`, intentional non-photoreal shader dispatch (`>= 1`) |
| **`EngineeredTwinPrecision`** | Replaces organic curvature | SI dimensional tolerance (`max_dimensional_err_um`), bevel/chamfer fidelity, DFM (`dfmMinWallUm >= 800`, `dfmSelfIntersections == 0`, `dfmWatertight == true`), clearance/deadload audits |
| **`InteractiveQapUi`** | Replaces 3D curvature & aero-acoustics | `wcagContrastRatioX100 >= 450` (AA) / `>= 700` (AAA), MSDF/HarfBuzz glyph crispness, responsive breakpoints, `hudOverlapPx2 == 0`, keyboard/pointer/screen-reader parity |
| **`DocumentaryArchiveScan`** | Adapts parity to scan ground truth | `colorCheckerDeltaE2000Milli <= 3000`, scale-bar error `<= 50 bps`, lossless `exhibit` Open Master manifest, TK/BC/heritage provenance |

Any metric departure uses an explicit `intentional_departures: [{ metric, reason, approved_by_did }]` entry signed by a natural-person Steward (`did:qi`, non-self-signed). **Deny-List:** `intentional_departures` is strictly forbidden by SHACL from waiving any §4.1 Universal Fail-Closed Invariant (`astStubCount`, `blindEditCount`, `licensingCompliant`, `externalEgressRequests`, `jsEvalCalls`, `raymarchMaxSteps`, `generalFlashPeakMilliHz`, `redFlashPeakMilliHz`, `magentaSentinelRatioBps`, `hudOverlapPx2`). **Profile Inheritance:** `?proof` must inherit `creativeIntentRegime` & `visualTriageProfile` directly from the Steward-locked `STAGE-2` Asset/Scene digest—agent-overridden profile strings fail closed.

### 4.3 Eight Context-Specific `VisualTriageProfile` Overrides (Anti-False-Reject)

| Profile | Problem Solved | Exact Rule |
| :--- | :--- | :--- |
| **`IsolatedHeroObject`** | Default single asset | `islandCount == declared_parts`, `borderTouchRatioBps < 6500` |
| **`FullBleedEnvironment`** | Terrain reaches, interiors, sky domes, `HeroCloseUp` | Disables `borderTouch` & `OrthoTopDown` occlusion fail; enforces horizon/sky balance |
| **`NocturnalLowKey`** | Night, cave, deep-sea, bioluminescent, space scenes | Replaces absolute `blackVoidRatioBps < 3500` with **depth-masked foreground-geometry void check** (black night sky is NOT a void defect!) |
| **`MinimalistMonochrome`** | Sculptures, white plaster, monochrome line-art | Derives luma/colour bounds from locked `TargetArtworkPack` ± tolerance instead of `uniqueColors >= 256` |
| **`FoliageCanopy`** | Thin-needle trees (*Casuarina*), flocks, separated parts | Multi-scale blurred alpha IoU / Chamfer distance instead of brittle 1-px hard silhouette IoU; declared botanical island bounds |
| **`SymmetricTwin`** | Bowls, columns, wheels, radial fungi, pipes | Waives `frontBackDiffRatioBps >= 100` when `symmetryAxis` is declared |
| **`LocomotionMode`** | Flying birds, swimming fish, hanging canopies | `Grounded`: `maxGroundGapMm <= 25`; `Aquatic`/`Aerial`/`Suspended`: fluid/volume containment check |
| **`StaticAsset`** | Terrain, rocks, buildings | Waives `cpuSkinningFallback` & animation `temporal_bounds`; enforces `spurious_skl2_on_static == false` |

**Anti-Goodhart Guards:**
* Weight `arefInstDedupRatioBps` by **frustum-visible rendered geometry/field contribution** (ignores hidden underground pebbles).
* Pair `uniqueColors`/`albedoRgbStddevMilli` with **spatial-frequency low-pass variance** (catches 1-px RGB noise injected onto flat boxes to fake texture richness).

---

## 5. Five-Step `synth_colab` Burst-to-Craft Remediation Protocol

Raw generative 3D bursts (`TRELLIS.2-4B`, `Hunyuan3D-2.1`, `PartCrafter`, `UniRig`) may **never** mark `STAGE-4:CRAFT` complete directly:

1. **`colab.01_staged_quarantine`:** Ingest raw output strictly into quarantine with seed/model/checkpoint provenance (`synth_colab action=ingest`). Caps completion at **`2500 bps`**.
2. **`colab.02_topology_cleanup_retopo`:** Remove floating debris (`islandCount == planned`), repair non-manifold holes, decimate/quad-remesh (`hypermedia.manifold.simplify mode=optimize`), verify edge-loop flow for `UniRig` (`SKL2`).
3. **`colab.03_uv_and_cage_rebake`:** Clean UV unwrap (`unwrap_slim`), gutter padding (`pad_uv_seams`), and high-to-low cage bake (`bake_mesh_maps_cage`: Normal, AO, Curvature, Bent Normal, Height) into target texel density.
4. **`colab.04_albedo_delight_emf_fit`:** Strip baked lighting/shadows (`validate_pbr_albedo`, dielectric reflectance `[300..9000 bps]` in `PhotorealBiosphere`), convert to `.emf` material DAG, run `inverse_polish` vs. locked `TargetArtworkPack`.
5. **`colab.05_holo_seal_and_steward_promote`:** Re-seal as Holographic `.10d` v2 (`HOLO` `0x0306` + `CBLD` + `PROV`) and obtain natural-person `synth_colab action=promote_staged(approved_by_did)`.

AI claiming `STAGE-4` complete on a Colab-originated asset with `colabRemediationStepsPassed < 5` triggers `PrematureCompletionViolation` (`-150 pts`).

---

## 6. Scene Continuity & 4-Layer Spatial Soundscape A/V Sync

### Scene Lighting & Mood Continuity (Domain B)

| Metric | Pass Floor | Gold / Platinum Target |
| :--- | :--- | :--- |
| `cut_exposure_jump_milli_ev` (unmotivated cuts) | `<= 1500` (`1.5 EV`) | `<= 750` / `<= 350` |
| `scene_white_balance_drift_kelvin` (vs. `ArtBible`) | `<= 600 K` | `<= 300 K` / `<= 150 K` |
| `ambient_shadow_floor_consistent` | `true` across `AREF` assets under Scene HDRI | `true` |

### Four-Layer Spatial Soundscape & A/V Sync Contract (Domain C)

1. **Layer 1 — Procedural Aero-Acoustic / Weather Bed:** Strouhal synthesis (`proceduralAeroAcousticOnly == true`), `-32` to `-26 LUFS`.
2. **Layer 2 — Ecological / Architectural Ambience & RIR:** Coupled to `.10d`/`.m64` geometry & Stage-1 RIR, `-28` to `-22 LUFS`.
3. **Layer 3 — Kinetic Contact & Material Foley:** Triggered via `bind_timed_semantic_cues` synced to `XPBD`/`SKL2` contacts: **`avSyncMaxOffsetMs <= 33`** (Gold `<= 16`, Platinum `<= 8`).
4. **Layer 4 — Hero Foreground / Narration / Bioacoustics:** `>= 6 dB` ducking headroom, spatial PGA motor alignment, accessible captions/transcript parity.
* **Spatial Safety:** `qac_spatial_falloff_monotonic == true` and `true_peak_milli_dbtp <= -1000` (`<= -1.0 dBTP`).

---

## 7. Four-Pass Staged Art-Direction Dailies (`{project}/.synth/annotations.json` v2)

`STAGE-7:ACCEPT` operates as **4 iterative creative review passes** (`25%` progress each), extending Synth's existing `src/project/mod.rs` `Annotation` struct backward-compatibly:

1. **`blockout` (Pass 1):** Proportion, scale, pivot, and silhouette readability before sculpting/texturing.
2. **`lookdev` (Pass 2):** `.emf` material response, lighting mood, and Target-Artwork parity under matched rig.
3. **`polish` (Pass 3):** Micro-detail, cross-LOD continuity, `SKL2`/XPBD ROM motion, and 4-layer soundscape sync.
4. **`final_master` (Pass 4):** 5-stratum `SealReadyChronicleElementShape` + signed `did:qi` `M2`/`M3` attestation.

* **Backward-Compatible `annotations/v1 → v2` Migration:** Live Synth (`src/project/mod.rs`) writes `ANNOTATION_SCHEMA = "synth.project.annotations/v1"`. Legacy `v1` files load cleanly with safe defaults (`review_pass: null`, `severity: "note"` unless `rating <= 2` then `"polish"`, `directed_change_budget_tokens: 0`). `v2` adds optional `review_pass`, `severity` (`blocking|polish|note|praise`), `paint_over_uri`, `directed_change_budget_tokens`, `directed_by_attestation`, and `resolution_receipt_sha256`. Call `rebase_hmc_review_anchors` when topology changes.
* **Automated A/B Pin Crops:** Marking an annotation `addressed: true` triggers a Before/After render from the exact stored camera/frame plus a `256×256` zoomed crop centered on `screen_pin_uv` for 1-click Art Director sign-off.
* **Steward-Directed Revision Exemption (Anti-False-Churn):** Tokens spent resolving an explicit human `Annotation` (non-self-signed `HumanAttestation` required!) within `directed_change_budget_tokens` are **exempt from `TokenChurnViolation`**. Closing `100%` of `blocking` pins on the first revision pass earns **`CritiqueResponsivenessBonus` (`+10 pts`/pass, cap `+40 pts`)**. Marking an annotation `addressed: true` with zero measurable visual/metric delta (`annotationResolutionDeltaBps == 0`) triggers `PrematureCompletionViolation`.

---

## 8. Asset Families, Non-Destructive Branching & Shared Kits

### 8.1 Procedural, Parametric & Multi-Variant Asset Families (`AssetFamily` / `AssetVariant`)

* **`synthg:AssetFamily`** owns the shared `ResearchDossier`, base `ArtBible`/`TargetArtworkPack`, shared `AREF` rig/trim-sheet, and `GoldenBenchmarkGate` (`familySizePlanned`).
* **`synthg:AssetVariant`** declares `variantAxis` (`phenology|growth_stage|condition_state|parametric_sku|stylized_edition|lod_profile`), `overrideMode`, and draws from a **`VariantDeltaPool`**: Canonical Base earns `100%` of Complexity-Tier pool; `emf_param_delta` / `parametric_seed` earns **`15%`**; `iovr_delta` earns **`25%`**; `full_geometry_variant` earns **`45%`**.
* **Variant Parity:** `iovrDeltaBytesRatioBps` (`<= 2500` / Gold `<= 1200` / Plat `<= 500`), `variantTopologyIndexMatch == true`, and `parametric_bounds_sweep_passed == true` (stress renders at `min`/`median`/`max`).

### 8.2 Non-Destructive `LookDevFork`s & `CreativeDecisionRecord` (CDR)

* **`synthg:LookDevFork`** (`derivedFromParentAsset`, `parentBaselineSha256`, `forkPurpose`: `lighting_mood|stylized_edition|localization_edition|accessibility_edition|experimental_lookdev|editorial_cut`, `branchStatus`: `Sandbox|InReview|PromotedEdition|MergedToParent|ArchivedToQar`) **never** mutates its parent's `M2`/`M3` status, attestation, escrow, or awards. Only changed objectives earn delta points.
* **`synthg:CreativeDecisionRecord` (CDR):** Signed Steward pack-level revision (`previous_pack_digest → next_pack_digest`, `revision_reason`, `token_rework_budget`). Prior receipts become `SupersededByArtDirection` (never slashed or revoked), and rework within `token_rework_budget` is exempt from `TokenChurnViolation`.

### 8.3 Shared Asset Kits, Trim Sheets & Modular Libraries (`synthg:SharedKitLibrary`)

Covers `ModularMeshPack`, `TrimSheet`, `BotanicalCardAtlas`, `StudioLightRig`, `BaseRigTemplate`, `FoleyStemPack`, and `EmfMaterialLibrary`. Requires a **`KitDocumentationCard`** (grid snap `mm`, UV band map, real-world tile size, `tileSeamMaxMilliLsb < 250`, `cardOverdrawRatioBps <= 2000`, `RT60`/EV/CCT specs, `kitSemver`, migration note, license clearance) and qualifies for the Cross-Mission Adoption Bonus (`+15`/`+25 pts`, cap `+120`).

---

## 9. Inclusive Design, Open Master Archive Parity & Localization

### 9.1 `synthg:InclusiveDesignProofBundle` (Wired to `src/story/audience_compiler/`)

* **CVD Figure-Ground Readability:** `cvdMinDeltaE2000Milli >= 6000` (Gold `>= 10_000`, Plat `>= 15_000`) across deuteranopia/protanopia/tritanopia + `redundantNonColorCuePresent == true`.
* **Diegetic & Caption Typography:** `wcagContrastRatioX100 >= 450` (AA) / `>= 700` (AAA), `diegeticMinGlyphArcmin >= 12` (Gold `>= 18`), `scriptDirectionParityOk` (`ltr|rtl|ttb`).
* **Captions, AD & Sign Language:** `captionSpeakerIdCoverageBps == 10000`, `captionMaxCpsDeci <= 170` (`<= 120` EarlyChildhood), `audioDescriptionGapClean == true`, `signAvatarMaxFlashMilliHz < 3000`.
* **Vestibular Comfort:** `maxCamYawRateMradPerSec <= 1047` (`<= 60 °/s`), `maxCamAccelMmPerSec2 <= 2500`, `horizonRollDegMilli <= 2000`, `spatialPatternGratingOk == true`, `reducedMotionPresetAvailable == true`.

### 9.2 3-Part Open Master Archive Parity, Delivery Channels & `MakingOfRetrospective`

Aligned with `src/h6_master_export/open_master_packaging.rs` (`H6OpenMasterRuntimeReport`):
* `openMasterImmutabilityVerified == true`, `.runtime.10d` + `.10d.offline-master` + `{stem}-open-master.json`, editable `KLOD0..KLOD3` + raw PBR/spectral maps + N3/SHACL provenance retained, `wireReductionRatioBps`, `roundTripRebuildDigestMatch == true`.
* **Delivery Channels (`synthg:deliveryChannel`):** `FestivalCinema`, `MuseumKioskExhibit`, `PrintPublication` (`>= 300 DPI`, PDF/X-4), and `LongTermArchiveQar` (4 bitemporal timestamps + `SLH-DSA`/`QECP-87` fixity seal).
* **`synthg:MakingOfRetrospective`:** Structured `{ director_statement_utf8, key_creative_decisions[], abandoned_paths_and_verified_negatives[], credits_reel_ref, reproduction_recipe_uri, archival_steward_did }`.

### 9.3 `synthg:LocalizationPack`

Covers `localeBcp47`, `scriptDirection`, `localizedCaptionsUri`, `localizedAudioDescUri`, `localizedDiegeticSignageFork` (`LookDevFork`), `glossaryTermCoverageBps`, `signageTextOverflowCount == 0`, and mandatory `culturalReviewAttestation` where TK/BC Notices apply.
