# 13 — Visual Guidance Cards, Behavioral Simulation Contracts & Post-"Done" Scorecards

**Author / Architect:** Timothy Charles Holborn  
**Contact:** <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**Date:** 2 January 2027  
**Version:** 2.6 (Hardened Specification — Round 3 Integration)  
**License:** Copyright (c) 2027 Timothy Charles Holborn. Licensed under Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0) during active development, aligned with finite-recoupment Permissive Commons commercial licensing. Preserves the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## Executive Summary

A 3D model, interactive environment, or autonomous asset cannot be judged solely by whether its file compiles or a single hero render looks flattering. Two recurring failure modes undermine AI-produced spatial works:

1. **Visual Drift:** Without a structured multi-angle visual target, agents produce assets that look acceptable from one convenient camera angle while hiding stretched UVs, flat untextured backsides, broken silhouettes, or missing internal structure.
2. **Broken Runtime Behavior ("Static Statue" & "Bugging Out"):** Assets that pass static inspection routinely fail in motion—cars spawn sunken beneath terrain or lack opening doors and cabins, kangaroos slide across the ground instead of hopping biomechanically, houses cannot be entered because doorway colliders or `NavMesh` portals are blocked, and camera controllers clip through walls, flip at gimbal poles, hit `NaN`, or jitter endlessly in corners.

This specification closes both gaps using Synth's existing diagnostic imaging, parity, radiance, kinetics, and layout subsystems:

1. **Visual Guidance Cards (`synthg:VisualGuidanceCard`)** — medical-diagnostic-style multi-view, multi-AOV, and cross-section **Lightbox Target Sheets** generated or curated before authoring, paired with deterministic **Visual Similarity Ratings** (`synthg:VisualSimilarityReport`) and side-by-side **Diff Lightboxes (`diff_lightbox.png`)**.
2. **Behavioral & Functional Simulation Contracts (`synthg:BehavioralTestSuite`)** — six composable deterministic simulation test packs (`B1`–`B6`) verifying spatial grounding, vehicles/driving/opening doors, fauna hopping/locomotion, enterable buildings, anti-bug camera controllers, and custom `Given → When → Then` user interactions.
3. **Fractal Project Requirements & Post-"Done" Referee Scorecards (`synthg:ProjectContract` & `synthg:DeliveryScorecard`)** — a single unified `requirements.q42.yaml` contract that works identically whether the project is a **single 3D asset** (e.g., a car, kangaroo, or cottage), a Scene, a full Mission, or a cross-domain Publication, automatically emitting a sealed, human-reviewable Scorecard the moment an agent presents the work as `"done"`.

> [!IMPORTANT]
> **Egalitarian Meritocracy & Dual-Mode Separation:** Visual Guidance Card similarity checks and Behavioral Simulation Contracts apply identically to every model (`ModelProcessAgent`, `values:ArtificialAgent`) under deterministic integer-bps rules. Slashing (`TargetArtDivergenceViolation`, `BehavioralContractViolation`, `PrematureCompletionViolation`) applies **strictly to AI agents**, never to `values:NaturalPerson` (`did:qi`) creators. Natural persons receive zero slashes, actionable Diff Lightboxes, reproducible simulation traces, and coaching hints. Every package preserves Synth's un-bypassable `PENDING_HUMAN_REVIEW` gate until a `values:NaturalPerson` Steward signs off.

---

## 1. Visual Guidance Cards ("Diagnostic Lightbox Target Sheets")

### 1.1 Grounding in Synth's Built-In Diagnostic Imaging Pipeline

Synth already ships a pure-Rust multi-threaded diagnostic imaging package (`synth.diagnostic-imaging-package/v1`, MCP tool `synth_audit_image_pack`) in [`crates/synth-audit/src/imaging/`](../../crates/synth-audit/src/imaging/):

| Existing Subsystem | Source Path | Role in Guidance Cards & Similarity |
| :--- | :--- | :--- |
| Orbit views, AOVs, slice planes, receipt YAML | [`crates/synth-audit/src/imaging/mod.rs`](../../crates/synth-audit/src/imaging/mod.rs) | Defines `ImagingView` (8 orbit views, pitch clamped `[-1.45, +1.45]` rad via `MAX_NATIVE_SHOT_PITCH_RAD`), `AovModality` (7 modes), `SlicePlane` (`axial`, `sagittal`, `coronal`), `HUMAN_REVIEW_PENDING` |
| Offscreen `.10d` capture & PNG directory triage | [`crates/synth-audit/src/imaging/capture.rs`](../../crates/synth-audit/src/imaging/capture.rs) | Enforces `validate_imaging_standpoint` (`VIS_ONLY` fail-closed), renders `.10d` shots or triages pre-rendered PNG turnaround directories, writes `diagnostic-imaging-receipt.{json,q42.yaml}` |
| Pure-Rust labeled contact-sheet compositor | [`crates/synth-audit/src/imaging/lightbox.rs`](../../crates/synth-audit/src/imaging/lightbox.rs) | Renders labeled `lightbox.png` with embedded 5×7 bitmap font, `Pass`/`Warn`/`Fail` color-coded borders, zero external font/image dependencies |
| Parallel tile defect triage | `crates/synth-audit/src/imaging/triage.rs` | Detects `empty-or-tiny-silhouette`, `edge-clipped-framing`, `flat-untextured-albedo`, `disconnected-floating-islands`, `sentinel-magenta-material`, `degenerate-front-back-symmetry`, `black_void_ratio` |
| `ML-DSA-65`-signed 4-view parity verifier | [`src/production/qprod_pipeline/parity_harding_verify.rs`](../../src/production/qprod_pipeline/parity_harding_verify.rs) | Enforces `PARITY_MIN_SILHOUETTE_IOU_BPS = 9200`, `PARITY_MIN_DEPTH_IOU_BPS = 9200`, `PARITY_MIN_MS_SSIM_BPS = 8800`, and `0` `inverted_normal_pixels` across `FrontElevation`, `Isometric34`, `OrthoTopDown`, `HeroCloseUp` |
| Radiance-moment differential feedback | [`src/inverse_polish/mod.rs`](../../src/inverse_polish/mod.rs) | Supplies `∂Loss/∂aura` radiance-moment deltas for lighting/palette fidelity comparison |

### 1.2 Anatomy of a `synthg:VisualGuidanceCard`

Like a series of medical diagnostic imaging plates viewed on a clinical light-box, a `VisualGuidanceCard` locks the visual goal across multiple standardized viewpoints, imaging modalities, and internal cross-sections **before** 3D crafting begins:

1. **8 Canonical Orbit Views (`ImagingView`):**
   - `front`, `back`, `left`, `right`, `top`, `bottom`, `iso_front`, `iso_back`
   - Pitch is strictly clamped within `[-1.45, +1.45]` rad (`MAX_NATIVE_SHOT_PITCH_RAD`) to match `webizen_render::NativeShot::validate()`.
   - Projects may mark a subset as mandatory for simple props (`front`, `back`, `left`, `right`, `iso_front`), while Hero assets (`TierL_Hero`, `TierXL_Chronicle`) default to all 8 views.
2. **7 AOV Modalities (`AovModality`):**
   - Default triage trio: `beauty`, `albedo`, `normal`
   - Extended engineering/look-dev modalities: `orm`, `ao`, `shadow`, `indirect`
3. **3 Orthogonal Cross-Section Slice Planes (`SlicePlane`):**
   - `axial` (horizontal cut — e.g., building floorplan, cabin seating layout, organ cavity cross-section)
   - `sagittal` (left/right midline cut — e.g., kangaroo spine/ribcage/pelvis alignment, vehicle powertrain/cabin/trunk tunnel)
   - `coronal` (front/back cut — e.g., doorway height clearance, suspension wheel-arch clearance, bilateral symmetry)
   - Activated via `slices: true` on assets requiring verified internal cavities, interiors, or anatomical containment.
4. **EMF Standpoint & Epistemic Gate:**
   - Defaults to `emf_standpoint: "HumanPhotopicD65"` and `emf_epistemic_class: "VIS_ONLY"`.
   - Non-visible modalities (e.g., `ThermalLWIR`, `NearIR`, `UV`, `XRay`, `Radar`, `Bioelectric`, `Microwave`, `Gamma`) are rejected fail-closed by `validate_imaging_standpoint()` unless an authorized non-`VIS_ONLY` epistemic class is declared.
5. **Immutable Lock, Provenance, 4 Bootstrap Modes & 6 Guidance Card Modalities:**
   - Tiles can originate from image-generation concept sheets, orthographic turnarounds, blueprint/CAD plates, curated reference photographs, or an approved golden `.10d` reference.
   - Synth composites the locked target tiles into `guidance_lightbox.png` (via `lightbox.rs`), records `guidance_lightbox_sha256` (64 lowercase hex), records `author` / `creative_intent_profile` / licensing provenance, and binds it into `ProjectContract` prior to `STAGE-4` authoring. `VisualGuidanceCard` is an RDFS subclass of `TargetArtworkPack` (`FourViewParityReceipt` is its strict `ML-DSA-65`-signed 4-view subset).
   - **Four Official `guidanceBootstrapMode` Paths** (solving the "I don't have 8 orthographic images" cold-start wall):
     1. **`PromptSynthesizedTurnaround`:** Unscored Draft Ideation generates a consistent multi-view turnaround sheet + proportion callouts; Steward locks via `art.steward_lock`.
     2. **`SingleOrPartialReference`:** User supplies 1–3 photos/sketches; Synth records `availableModalities: ["beauty"]` and `slicesEnabled: false`.
     3. **`BlockoutPromotedLock` *(Two-Stage Lock)*:** Creator/agent crafts an untextured proportion + interior blockout `.10d` in Dailies Pass 1; on Steward approval, `synth_audit_image_pack` captures all 8 views + 3 slices as the locked target for Passes 2–4.
     4. **`Golden3DReference`:** Direct 8-view + AOV + slice capture from an existing `.10d`/CAD twin.
   - **Six `guidanceCardModality` Profiles** (beyond static 3D orbits):
     1. `Static3DOrbitSlices` — canonical 8-view + 3-slice `.10d` target sheet.
     2. `MotionKeyframeStrip` — ordered phase tiles (`0%/25%/50%/75%/100%`) of `SKL2`/`XPBD` action clips (per-frame silhouette IoU + joint-angle delta in `mrad`).
     3. `LightingWeatherMoodGrid` — fixed hero camera across `Dawn / Noon / Dusk / Night / Wet` states (`paletteHistogramSimBps`, `radianceMomentDeltaBps`, `ArtBible` key-luma/CCT).
     4. `MultiLodDistanceSheet` — `Near 100% / Mid 25% / Far 6% / Impostor` tiles (`lodMaxSilhouettePopBps`, `lodMeanLumaShiftBps`, `impostorSilhouettePsnrMilliDb`).
     5. `ResponsiveUiBreakpoint` — `360 / 768 / 1280 / 1920 px` × light/dark/high-contrast/CVD modes (layout IoU, WCAG contrast, `hudOverlapPx2 == 0`).
     6. `PagedPublicationSpread` — book/paper spreads (`typeset_paged_foliation`, margins/bleed/gutter, `0` orphans/widows, MS-SSIM typography match).

### 1.3 Visual Similarity Rating Engine (`synthg:VisualSimilarityReport`)

When an agent presents a produced `.10d` or scene as `"done"`, Synth captures the **Actual Lightbox** (`synth_audit_image_pack`) using the **identical** camera views, resolutions (`128..=2048` px), AOV modalities, slice planes, and EMF standpoint declared in the `VisualGuidanceCard`, then runs a deterministic integer-bps comparison:

| Metric Key (`camelCase` IRI / `snake_case` JSON) | Units / Range | What It Measures | Strict Parity Default (`CADTwin` / `SpeciesScientific`) | Stylized / Concept Default (`ConceptMatch`) |
| :--- | :--- | :--- | :---: | :---: |
| `minSilhouetteIouBps` | `0..=10000` bps | Minimum contour/foreground IoU across required views | `>= 9200` | `>= 8000` |
| `minDepthIouBps` | `0..=10000` bps | Depth-buffer volumetric overlap (prevents flat billboards) | `>= 9200` | `>= 7800` |
| `proportionFidelityBps` | `0..=10000` bps | Metric AABB (`L:W:H` mm) aspect ratio & scale agreement | `>= 9400` | `>= 8500` |
| `minMsSsimBps` | `0..=10000` bps | Multi-scale structural similarity (`PARITY_MIN_MS_SSIM_BPS`) | `>= 8800` | `>= 7500` |
| `paletteHistogramSimBps` | `0..=10000` bps | Albedo/beauty perceptual color-distribution match (under `D65`) | `>= 8500` | `>= 7200` |
| `radianceMomentDeltaBps` | `0..=10000` bps | `inverse_polish` luminance/radiance similarity (`10000 - normalized_delta`) | `>= 8500` | `>= 7500` |
| `sliceContainmentPassed` | `bool` | Cross-section slice (`axial`/`sagittal`/`coronal`) cavity & interior check | `true` (when `slices: true`) | `true` (when `slices: true`) |

#### Exact Integer Composite Formula (Modality-Aware Renormalization)

All consensus similarity scoring uses `u128` arithmetic with banker's rounding (`div_round_bankers_u128`) — zero floating point inside scoring receipts:

```text
// Full 3D / Blockout-Promoted Card (depth + AOVs present):
VisualSimilarityCompositeBps = div_round_bankers_u128(
    2500 * minSilhouetteIouBps
  + 2000 * minDepthIouBps
  + 1500 * proportionFidelityBps
  + 2000 * minMsSsimBps
  + 1000 * paletteHistogramSimBps
  + 1000 * radianceMomentDeltaBps,
  10000
)

// 2D Concept / Single-Photo Card (no depth/AOVs in locked card):
VisualSimilarityCompositeBps_2D = div_round_bankers_u128(
    3500 * minSilhouetteIouBps
  + 2000 * proportionFidelityBps
  + 2500 * minMsSsimBps
  + 1000 * paletteHistogramSimBps
  + 1000 * radianceMomentDeltaBps,
  10000
)
```

*(Note: Individual `CreativeIntentProfile` templates may re-weight the active terms as long as integer weights sum strictly to `10000`. Canonical `StylizedIllustrative` replaces legacy `"FlatVectorCel"` naming.)*

#### Mandatory Tile Triage Hygiene Gate (Fail-Closed Regardless of Composite Score)

High composite similarity **cannot** hide catastrophic rendering defects reported by `TileTriageResult`:

- `sentinel-magenta-material` ratio: `0` bps (hard fail at `>= 100` bps per Scoring Rule 15)
- `empty-or-tiny-silhouette`: `0` tiles
- `disconnected-floating-islands`: `<= max_islands` (default `6`, or `1` for monolithic props)
- `flat-untextured-albedo`: `0` tiles (unless `CreativeIntentProfile = StylizedIllustrative` with `stylizationPreset = FlatVectorCel`)
- `invertedNormalPixels`: `0` pixels (per `parity_harding_verify.rs`, enforced on both `FourViewParityReceipt` and `VisualSimilarityReport` via Rule 19c)
- `degenerate-front-back-symmetry`: `0` unexpected warnings (unless asset is declared rotationally/mirror symmetric)

### 1.4 White-Hat Visual Anti-Cheat Hardening (`HACK-01`)

To defeat 8-angle Potemkin facades, guidance-PNG albedo cloning, baked shading, and midplane paper-thin slice cards:

1. **Held-Out Oblique Views + Dual-Illuminant Relighting:** Bind `>= 4` held-out randomized `(yaw, pitch)` poses (`>= 200 mrad` from all 8 canonical `ImagingView` rays) inside `heldOutProbesCommitSha256`, rendered under **2 distinct held-out directional lights** (`±90°` azimuth). Require `crossViewDepthReprojBps >= 9000`, `relightResponseDeltaBps >= 800`, and `albedoBeautyShadingCorrBps <= 2500`. Breach triggers `ShaderBypassViolation`.
2. **Jittered Multi-Offset Volumetric Slicing:** When `slicesEnabled == true`, capture `>= 3` held-out normalized plane offsets per axis (e.g., `{-0.23, 0.0, +0.29}` from `heldOutProbesCommitSha256`) and verify solid wall thickness (`minInteriorWallMm >= 5`) and non-zero 3D interior occupancy (`interiorOccupancyBps >= minDeclaredBps`).
3. **Rule 19b / 19c Enforcement:** N3 Rules 19b & 19c join the **locked contract card** via `evaluatesGuidanceCard` and fire `TargetArtDivergenceViolation` / `ShaderBypassViolation` on failed `sliceContainmentPassed`, `tileTriagePassed`, or `invertedNormalPixels > 0`.

#### Side-by-Side Diff Lightbox (`diff_lightbox.png`)

To make human Steward review immediate and unambiguous, Synth extends `lightbox.rs` to render a **3-column diagnostic comparison sheet** per view/modality/slice:

```text
+---------------------------+---------------------------+---------------------------+
| [GUIDANCE] front/beauty   | [PRODUCED] front/beauty   | [DELTA] SIL:9420 SSIM:9010|
| locked ref sha256:a1b2... | .10d sha256:9f8e...       | PASS (green) / heat-map   |
+---------------------------+---------------------------+---------------------------+
| [GUIDANCE] sagittal/slice | [PRODUCED] sagittal/slice | [DELTA] CAVITY:PASS       |
| cabin interior expected   | interior shell verified   | PASS (green) / heat-map   |
+---------------------------+---------------------------+---------------------------+
```

Color borders are paired with text tags (`PASS`, `WARN`, `FAIL`) and numeric scores to satisfy **WCAG 1.4.1** shape/text redundancy.

---

## 2. Behavioral, Functional & Dynamic Simulation Contracts (`synthg:BehavioralTestSuite`)

Visual similarity proves an asset *looks* right; **Behavioral Contracts** prove it *works* right in a live physical, articulated, navigable world.

### 2.1 Deterministic Headless Simulation Harness, Canonical Test Arenas & `semantic_bindings`

Behavioral test packs run headlessly at a fixed integer timestep (e.g., `dt_us = 16667`, 60 Hz deterministic fixed step) inside **5 versioned, SHA-256-pinned Canonical Test Arenas** (ensuring reproducible cross-run and Glicko-2 cohort fairness):

- `arena.b1_flat_and_grade10.v1` — flat + `10%` slope terrain `.m64`
- `arena.b2_vehicle_proving_ground.v1` — 50 m track + `100 mm` speed bump + `10%` grade
- `arena.b3_fauna_locomotion_pad.v1` — level + gentle undulation `.m64`
- `arena.b4_human_capsule_standard.v1` — human capsule (`height: 1800 mm`, `radius: 300 mm`) + `accessible_wheelchair_900mm` variant
- `arena.b5_camera_stress_courtyard.v1` — solid wall, `90°` corner, `850 mm` doorway, `20%` slope

Every `BehavioralTestSuite` includes a **`semantic_bindings`** block (`wheel_joints[]`, `articulated_openings[]`, `locomotion_contacts[]`, `counterbalance_chain`, `interior_room_anchors[]`, `doorway_portals[]`) mapping canonical test roles to asset `SKL2`/node IDs.

Tests invoke Synth's existing catalog morphisms (see [`agent-instructions/kinetics.md`](../../agent-instructions/kinetics.md) and [`agent-instructions/layout.md`](../../agent-instructions/layout.md)):

- `hypermedia.kinetics.step_island_xpbd` — rigid-body gravity, ground/wheel contact, suspension, collisions, Area3D overrides
- `hypermedia.kinetics.query_direct_space` — ray/sweep/sphere-cast checks for doorways, camera occlusion, articulated swing clearance
- `hypermedia.kinetics.navigate_funnel_orca` — `NavMesh` portal traversal & human-capsule reachability
- `hypermedia.kinetics.evaluate_nla_channelbag` — `ActionChannelbag` animation clip & `LensTween` evaluation
- `hypermedia.kinetics.solve_two_bone_ik` — IK stance/foot-plant stability
- `hypermedia.kinetics.rig_biomechanical_archetype` — fauna gait synthesis (hopping, quadrupedal, bipedal, avian, aquatic)
- `hypermedia.geodesy.couple_continuum_xpbd` — terrain-contact XPBD coupling
- `hypermedia.layout.route_input_action` — canonical `InputMap` dispatch (throttle, brake, steer, open door, camera orbit)

### 2.2 Fifteen Composable Behavioral Contract Packs (`B1`–`B15`)

#### Pack B1 — Universal Spatial Placement & Grounding Contract
*Prevents assets spawning underground, floating in mid-air, tipping over, or appearing giant/microscopic.*

| Metric / Assertion | Default Pass Threshold | Notes |
| :--- | :---: | :--- |
| `maxSubsurfacePenetrationMm` | `<= 5` mm | Reuses `arena.rs` ground-contact check (`aabb_min_y_mm` vs. `terrain_y_mm`) |
| `maxGroundGapMm` | `<= 10` mm (strict B1) / `<= 25` mm (legacy arena Bronze) | Waived only for placement regime `aerial`, `wall_mounted`, `ceiling_mounted`, or `buoyant`, or gravity regime `ZeroG_Microgravity` / `OrbitalKeplerianNBody` / `RelativisticFrame` ([Doc 18](18-space-physics-gravity-and-spectral-emf-radiance.md)) |
| Gravity settle stability (`2000` ms sim-time) | Upright tilt drift `<= 87` mrad (`5°`), final linear speed `<= 5` mm/s | Verifies resting equilibrium without jitter or tipping |
| Metric scale bounds (`scaleBoundsMm`) | Within declared `[min, max]` mm per axis | Catches 100× cm-vs-m or 1000× mm-vs-m export errors |
| NaN / Inf transform guard | `0` non-finite coordinates or quaternions | Fail-closed across every body and bone |

#### Pack B2 — Vehicle Dynamics & Articulation Contract (e.g., Car, Truck, Utility Vehicle)
*Proves a vehicle rests on its tyres, actually drives and steers, suspends properly, and has real opening doors/hood/trunk leading to an actual interior.*

| Sub-Test | Stimulus (`InputMap` / Sim) | Required Pass Assertions |
| :--- | :--- | :--- |
| **Wheel & Chassis Clearance** | Rest `1000` ms on flat & `10%` grade | Each wheel `wheelGroundGapMm <= 5`; `maxSubsurfacePenetrationMm <= 5`; chassis belly clearance `> 0` mm |
| **Forward / Reverse / Brake** | Apply throttle `100%` for `3000` ms, reverse `1500` ms, brake to stop | `vehicleDriveDistanceMm >= minDriveDistanceMm` (e.g., `>= 5000` mm); wheel spin angle matches travel direction and circumference within `±1500` bps; chassis never clips ground |
| **Steering & Suspension** | Apply left/right steer `±524` mrad (`30°`) while driving over `100` mm bump | `vehicleTurnYawDeltaMrad >= minTurnYawMrad` (e.g., `>= 349` mrad / `20°`); suspension travel absorbs bump without tire-fender lock or rollover explosion |
| **Opening Doors / Hood / Trunk** | Actuate each declared `SKL2`/hinge joint `0` → target open (`>= 1047` mrad / `60°` for doors) → `0` | `articulatedSweepCollisionCount == 0` (via `query_direct_space` swept hull check against body fenders/pillars); joint stops accurately at limits without overshoot |
| **Interior Cabin Verification** | Axial/sagittal cross-section + interior camera raycast with door open | `interiorCavityVerified == true` (seats, dash, steering wheel or declared cabin volume exist — rejects painted-on fake doors with solid box interiors) |

#### Pack B3 — Fauna / Creature Locomotion & Ethology Contract (e.g., Kangaroo)
*Proves creatures move with species-appropriate biomechanics instead of sliding like a statue on ice.*

| Sub-Test | Stimulus (`ActionChannelbag` / IK / XPBD) | Required Pass Assertions |
| :--- | :--- | :--- |
| **Idle & Grounded Balance** | `idle` clip for `2000` ms | `maxSubsurfacePenetrationMm == 0`, centre-of-mass projected over support polygon |
| **Hopping Gait Cycle (Macropod example)** | `hop_cycle` driven through `rig_biomechanical_archetype` + `step_island_xpbd` | `faunaHopCyclesVerified >= 3`; each cycle proves: crouch/push-off → airborne phase (`faunaAirborneApexMm >= 250` mm, configurable per species/size) → bipedal landing with `maxSubsurfacePenetrationMm == 0` |
| **Stance Foot-Slide Check** | Measure planted foot delta during grounded contact frames | `locomotionFootSlideMaxMm <= 15` mm (aligned with Doc 03 Domain C Bronze; body-length override permitted) |
| **Tail Counterbalance & Joint ROM** | Evaluate full `idle → hop → turn → stop` range | Tail pitch opposes torso pitch during airborne arc (configurable per archetype); `romSelfIntersectionTris == 0`; `maxJointAngleExceedMrad == 0` |
| **Turn & Deceleration** | Turn `±785` mrad (`45°`) and return to `idle` | Zero angular snap, zero limb inversion, upright settle without sinking |

#### Pack B4 — Architectural & Building Enterability Contract (e.g., House, Cottage, Hall)
*Proves buildings can actually be entered, walked through, and viewed from inside without clipping or falling into the void.*

| Sub-Test | Stimulus (`NavMesh` / `DirectSpace`) | Required Pass Assertions |
| :--- | :--- | :--- |
| **Exterior-to-Interior Navigation** | `navigate_funnel_orca` with standard human capsule (`height: 1800` mm, `radius: 300` mm) from exterior spawn to every declared interior room anchor | `interiorReachableRoomsBps == 10000` (100% of declared rooms reachable without teleporting) |
| **Doorway Clearance & Operability** | Actuate entry doors open + swept-volume check (`query_direct_space`) | Aperture `width >= 800` mm, `height >= 2000` mm (or accessible `>= 900` mm if Accessibility profile active); `doorwayClearancePassed == true` |
| **Floor, Wall & Ceiling Solidity** | Gravity-drop probe on every floor + lateral wall push probe | Zero fall-through beneath floors; closed exterior walls block lateral pass-through |
| **Stairs / Ramps Continuity** | Capsule walk along vertical connectors | Maximum continuous step/ramp slope `<= 663` mrad (`38°`, or `<= 83` mrad / `4.8°` for accessible ramps) |
| **Interior / Exterior Visual Integrity** | Interior 6-face check + exterior window sightline check | `voidLeakDetected == false` (no unintended single-sided back-face disappearance looking out/in, no skybox leaking through sealed corners) |

#### Pack B5 — Camera Controller Stability & Anti-"Bugging Out" Contract
*Proves player/viewer cameras stay smooth, legible, grounded, and mathematically sound under hostile input.*

The harness runs a deterministic **`>= 600`-frame stress script** covering: (1) backing directly into a solid wall, (2) spinning rapidly inside a tight 90° corner, (3) walking from bright exterior through a narrow doorway into an interior room, (4) traversing steep terrain slope, (5) sweeping pitch to both poles, and (6) alternating rapid left/right yaw spikes.

| Invariant Property | Hard Fail Threshold | Defect Prevented |
| :--- | :---: | :--- |
| `cameraNanInfFrames` | `== 0` | NaN/Inf black-screen or vanished camera matrix |
| `cameraGeometryClipFrames` | `== 0` | Spring-arm clipping inside walls, vehicles, or furniture (via `query_direct_space` sphere-cast) |
| `cameraSubsurfaceFrames` | `== 0` | Camera dipping below terrain heightfield |
| `cameraPitchFlipCount` | `== 0` | Gimbal-lock inversion (pitch strictly clamped `[-1450, +1450]` mrad) |
| `cameraOscillationReversalsPerSec` | `<= 1` | Rapid corner-jitter / spring-arm fighting |
| `maxCamYawRateMradPerSec` | `<= 3142` mrad/s (`180°/s`) action cap; `vestibularMaxCamYawRateMradPerSec <= 1047` (`60°/s`) when Inclusive Design / reduced-motion preset enabled | Anti-whip-pan safety + vestibular comfort (aligned with Doc 11 §9.1 `InclusiveDesignProofShape`) |
| `cameraInputResponsivenessBps` | `>= 7500` | Defeats frozen/rail-locked camera cheats (`HACK-02`) |
| `subjectInFrustumBps` | `>= 8000` | Keeps target subject properly framed during unobstructed orbit/follow |
| Unrequested teleport spike | `0` jumps `> 500` mm/frame (outside explicit shot cuts) | Sudden snap-outs or broken collision recovery |

*(Pack `B5` is mandatory when the asset/scene defines a custom camera controller or enterable/drivable camera mode; static props inherit the verified standard Viewer Camera.)*

#### Pack B6 — Custom User-Declared Interaction Contracts
Projects may declare any bespoke interactive requirement as a deterministic `Given → When → Then` rule inside `requirements.q42.yaml`, executed inside the headless Referee sandbox (`simulate_ms <= 30000`, `<= 1800` ticks at `16667 us`, fixed `determinism_seed_hex`, zero external I/O, `<= 10 s` wall-clock cap):

```yaml
- id: "beh-windmill-rotor"
  behavior_pack_id: "B6_CustomInteraction"
  is_mandatory: true
  given:
    wind_speed_mm_per_s: 6000
    initial_state: "braked"
  when:
    action: "release_brake"
    simulate_ms: 4000
  then:
    rotor_angular_velocity_mrad_per_s: { min: 300, max: 1800 }
    swept_blade_collisions: { eq: 0 }
```

#### Packs B7–B14 — Extended Medium, Multi-Agent, UI, Replay & Network Contracts (`COV-01`, `COV-02`)

| Pack ID | Domain | Key Integer Pass Assertions |
| :--- | :--- | :--- |
| **`B7_FluidBuoyancyWatercraft`** | Boats, ships, aquatic fauna | `waterlineErrorMm` in tolerance, positive metacentric `rollRecoveryMs`, watertight hull, `minWaterDriveMm` / aquatic gait cycles |
| **`B8_AerodynamicsFlight`** | Aircraft, drones, birds | Trim equilibrium, `maxUncommandedRollMrad`, `0` rotor/wing sweep collisions, `maxTouchdownPenetrationMm <= 5` |
| **`B9_SoftBodyClothFsiFracture`** | Cloth, hair, wind-FSI canopy, RBD fracture | `clothBodyClipTris == 0`, `fsiDivergenceFrames == 0`, `fractureNanFragments == 0` |
| **`B10_MultiAgentCrowdAndDialogue`** | Crowds (`>= 10` ORCA actors), NPC dialogue | `crowdDeadlockCount == 0`, `interAgentPenetrationEvents == 0`, `facsVisemeSyncErrMaxMs <= 40` |
| **`B11_EnvironmentTransitionAndAudioSync`** | Time-of-day & weather transitions, `.qac` sync | Monotonic `.emf` wetness/roughness response, `generalFlashPeakMilliHz < 3000`, `cutExposureJumpMilliEv <= 1500`, `avSyncMaxOffsetMs <= 33` |
| **`B12_InteractiveUiAndA11yNav`** | `.qap` UI & diegetic HUD (`AetherRsxDriver` / `ChromiumCdpDriver`) | `keyboardFocusTraps == 0`, gamepad/pointer/XR action parity, `diegeticMinGlyphArcmin >= 12` |
| **`B13_SaveLoadReplayDeterminism`** | Cold save/load & replay checkpoint | `replayStateDigestMatch == true`, `orphanedEntityCount == 0`, `postLoadPhysicsSpikeMm == 0` |
| **`B14_NetworkedCrdtStateSync`** | Multi-peer QualiaDB CRDT / Chora spaces | `crdtConvergenceDigestMatch == true`, `maxEntityDesyncMm <= threshold`, `duplicateAuthorityMutations == 0` |
| **`B15_SpaceOrbitalGravityPhysics`** | Spacecraft, planetary bodies, rovers, orbital/relativistic scenes | Gravity-regime-aware `B1` exemption (`ZeroG_Microgravity` / `OrbitalKeplerianNBody`), ballistic/traction scaling to `.q42` `surfaceGravityMmPerS2`, `orbitalEnergyDriftBps <= 100`, vacuum silence (`surfacePressurePa == 0`), Doppler/aberration consistency ([Doc 18](18-space-physics-gravity-and-spectral-emf-radiance.md)) |

### 2.3 White-Hat Behavioral Anti-Cheat (`HACK-02`)

Public stimulus schedules stay in `requirements.q42.yaml` for local debugging, while **authoritative scoring runs held-out counterfactual perturbations** (`heldOutProbesCommitSha256`) strictly inside the headless Referee:
1. **Null-Input & Barrier Counterfactual (`B2`/`B3`):** Zero-throttle flat check (`zeroInputDriftMm <= 5`, rolls back unbraked on `15%` grade), randomized throttle (`3000..8500` bps) / reversed steer sign, and an unannounced rigid barrier block that must halt forward travel physically (defeats scripted keyframe puppets).
2. **Biomechanical Joint-Work & Ballistic Arc (`B3`):** Requires active limb excursion (`minHipKneeAnkleExcursionMrad >= 350`), pre-takeoff ground-reaction impulse (`takeoffImpulseMilliNs > 0`), and parabolic free-flight residual `<= 20 mm` (defeats frozen-leg sine-wave hopping).
3. **Referee-Derived Render-to-Collider Parity (`B2`/`B4`):** Builds `NavMesh` and swept hulls directly from sealed `.10d` render geometry (or asserts `colliderVisualIouBps >= 9500`), defeating ghost `NavMesh` tunnels and shrunken hinge proxies.
4. **Camera Responsiveness Lower Bound (`B5`):** Requires `cameraInputResponsivenessBps >= 7500` and `subjectInFrustumBps >= 8000` (defeats rail-locked / frozen cameras).

---

## 3. Fractal Project Requirements (`ProjectContract`) & Post-"Done" Referee Scorecards (`DeliveryScorecard`)

### 3.1 Single-Asset-as-a-Project (Fractal `ProjectContract`)

Every deliverable—whether a **single car, kangaroo, or cottage**, a composed Scene, a multi-scene Mission, or a scholarly Paper/Book/Encyclopedia—uses the exact same declarative `requirements.q42.yaml` (`synthg:ProjectContract`):

| `projectScope` | Example Work | Primary Components in `requirements.q42.yaml` |
| :--- | :--- | :--- |
| `"SingleAsset"` | 1974 Utility Vehicle, Red Kangaroo, Stone Cottage | `WorkAssessmentProfile`, `VisualGuidanceCard`, `BehavioralTestSuite` (`B1`+`B2`/`B3`/`B4`+`B5`), optimisation budget, custom awards |
| `"Scene"` | Cotter River Crossing Diorama | Scene `ArtBible`, constituent `.10d` `AREF`/`INST` assets (each with its own contract), global lighting/soundscape, camera tour stability |
| `"Mission"` | *Cotter River Ecological Chronicle* | Nested Scenes, `QuestChain` chapters, research dossier, ecosystem awards, cross-asset cohesion |
| `"Publication"` | Monograph, Encyclopedia Entry, Scientific Paper | `WorkAssessmentProfile` (Doc 14), citations/provenance gates, reproducibility tests, optional embedded interactive `.10d` specimens |
| `"ApplicationQap"` | Interactive `.qap` App, Aether UI, Chora Space | `QAP\0` 64-byte alignment, `QECP-87`, `B12`–`B14` runtime/a11y/CRDT packs |
| `"CorpusDataset"` | `.q42`/`.qar` Ontology & Evidentiary Corpus | ShEx/SHACL/42 MiB Sentinel, `CBLD` provenance, neutral synthesis |

**3-Level Progressive Authoring Wizard (`synth project init --wizard`) & Contract Presets (`IMP-03`, `GAM3-06`):**
* **Level 0 (`intent.yaml`, ~10 lines):** Title, plain-English intent, `scope`, and preset (`ContractPreset_Lite`: 4 views + `B1` + `TierS` tools; `ContractPreset_Standard`: 6 views + `B1`+`B5` + `TierM` tools; `ContractPreset_Hero`: 8 views + 3 slices + `B1`–`B14` + `TierL` tools).
* **Level 1 (Craft Studio Form):** `%`, `mm`, `°`, `fps` controls auto-quantized via `display-format/v1`.
* **Level 2 (Full Ledger YAML):** Direct `bps`/`mrad`/`us`/SHACL overrides.

**Unified 3-Layer Scoring Synthesis & Non-Double-Counting Contract (`GAM3-01`, `IMP-01`):**
1. **Layer 1 — Fail-Closed Pass Gate:** `PASSED_PENDING_STEWARD_SIGN_OFF` requires **all** applicable gates simultaneously: Doc 02/03 objectives + Doc 13 `VisualSimilarity` & tile triage/slices + mandatory `B1`–`B14` packs + Doc 14 `EthicsAndRightsCompliance == 10000` + Doc 15 `requiredCoverageBps == 10000`, `forbiddenToolBypassCount == 0`, and `capabilityUtilizationCompositeBps >= minCapabilityUtilizationBps`.
2. **Layer 2 — Partitioned Telemetry & `EffectiveQualityMultBps`:** `VisualSimilarityReport` feeds `FidelityAndAccuracy`; `B1`–`B14` feed `StructuralIntegrity`; `Optimisation` + `CapabilityUtilizationReport` feed `UsabilityAndInteroperability`. `deliveryBottleneckBps = min(visual, workMeta, capability, pareto)`. Capability Mastery **caps** `QualityMultiplierBps` without double-multiplying (`Exemplary` → uncapped; `Proficient` → `min(Q, 12500)` Gold; lower → `min(Q, 10000)` Bronze).
3. **Layer 3 — Single Authoritative Payout:** AI `CoreScorePts = div_round_bankers_u128(BasePoints * min(div_round_bankers_u128(EffectiveQualityMultBps * EfficiencyRatioBps, 10000), 20000), 10000)` + post-multiplier `CappedBonusPts` − `sum(SlashPenaltyPts)`, split `40/60` dual-condition escrow. Natural persons earn `ProgressPts = BasePoints + CappedAwardBonusPts` (zero slashes, zero token scaling).

**Pre-Flight Advisory Scorecard (`DraftCheckpoint`, `GAM3-06`):** Running `synth project scorecard --advisory` before `claimedComplete = true` emits full `diff_lightbox.png`, `sim_contact_strip.png`, and `sim_replay_trace.json` — unlimited and non-punitive for `values:NaturalPerson`, and counted against `max_exploratory_attempts = 2` / `AttemptSeries` tokens for AI agents.

**Diagnostic Artifacts, `AttemptDeltaReport` & `annotations/v2` Handoff (`IMP-04`):** Every failed `B1`–`B14` test emits `sim_strips/{id}_contact_strip.png` and `sim_traces/{id}_replay.json`. For `attempt_number >= 2`, `DeliveryScorecard` attaches `AttemptDeltaReport` (`fixed_requirement_ids`, `still_failing_ids`, `newly_regressed_ids`, `composite_delta_bps`). Clicking `[Request Revision w/ Pin Crop]` writes a signed `annotations/v2` item enabling Doc 11 §7's `stewardDirectedRevision` budget exemption.

### 3.2 Post-"Done" Evaluation & Steward Sign-Off Lifecycle

```mermaid
sequenceDiagram
    participant Steward as Natural-Person Steward (did:qi)
    participant Contract as requirements.q42.yaml (ProjectContract)
    participant Agent as AI Agent / Creator
    participant Referee as Synth Headless Referee
    participant Card as DeliveryScorecard + diff_lightbox.png

    Steward->>Contract: 1. Define objective requirements, Guidance Card, Behavioral Packs & Awards
    Contract-->>Agent: 2. Locked brief (weights, view list, sim thresholds, held-out commit SHA)
    Agent->>Agent: 3. Research, craft .10d/.q42/.vibe/.qac, self-check locally
    Agent->>Referee: 4. Submit work & assert claimedComplete = true ("Done")
    Referee->>Referee: 5. Lock attempt → PENDING_REFEREE_SCORECARD
    Referee->>Referee: 6. Capture Actual Lightbox (synth_audit_image_pack) & compute Visual Similarity
    Referee->>Referee: 7. Run Behavioral Test Packs (B1-B6) + Container/Optimisation/CDP/Held-Out Probes
    Referee->>Card: 8. Emit sealed scorecard.q42.yaml, scorecard.json, diff_lightbox.png & sim strips
    Card-->>Steward: 9. Present Scorecard (status: PENDING_HUMAN_REVIEW)
    alt AI failed mandatory requirement
        Referee-->>Agent: Log Behavioral/TargetArt/PrematureCompletion violation (AI only) + rework diff
    else All mandatory passed
        Steward->>Card: 10. Inspect diff lightbox & sim keyframes → Approve (release escrow / award) or Request Revision
    end
```

### 3.3 Post-"Done" Scorecard Schema & Verdict States

When an agent claims `"done"`, Synth generates both machine-verifiable files (`scorecard.json`, `scorecard.q42.yaml`) and visual evidence (`diff_lightbox.png`, `sim_keyframes/*.png`) under the project run directory:

| `scorecardVerdict` | Trigger Condition | AI Agent Effect (`ModelProcessAgent`) | Human Creator Effect (`NaturalPerson`) |
| :--- | :--- | :--- | :--- |
| **`PENDING_REFEREE_SCORECARD`** | Agent asserted `claimedComplete = true`; referee checks executing | Escrow locked | Status indicator only |
| **`FAILED_REWORK_REQUIRED`** | Any mandatory objective, visual similarity floor, tile triage hard-fail, or behavioral pack (`B1`–`B6`) failed | Logs `TargetArtDivergenceViolation`, `BehavioralContractViolation`, and/or `PrematureCompletionViolation` (Rule 19–22) + rework feedback diff | Zero slashing; receives diff lightbox, sim trace pinpoint, and Next-Tier Delta hints |
| **`PASSED_PENDING_STEWARD_SIGN_OFF`** | All mandatory checks, held-out probes, and visual/behavioral gates passed; **awaiting human sign-off** | `40%` immediate provisional vest; `60%` held in dual-condition escrow; `readyForStewardSignOff = true` | Ready for Steward review, award sign-off, and publication |
| **`APPROVED_SEALED`** | `values:NaturalPerson` Steward signed attestation (`did:qi`) | Eligible for full vesting after survival window (`72 h` + substantive events) | Finalized lineage (`oc:ContributionProvenanceUnit`) & awards granted |
| **`DISPUTED_REVISION_REQUESTED`** | Steward rejected aesthetic/intent/craft quality during visual review despite automated checks passing | Re-opened with targeted `annotations/v2` pin crop (triggers escape-to-probe review if systematic) | Friendly revision request with pinned coordinates |

### 3.4 Studio Scorecard Layout (Dual-Persona 3-Level Progressive Disclosure, `GAM3-04`)

* **`Level0_Intent` (Default Human Craft Studio):** 3 calm cards only — (1) Result & `diff_lightbox.png` proof chip (`✓ Ready` / `▲ Needs attention`), (2) Top Strength + single `Focus Next` bottleneck nudge, (3) Earned Badges & collapsible "Try Next in Synth" (max 3 tips). **Strictly hides** slashing, 40/60 escrow, `violations_incurred`, and `toolPrecisionBps`.
* **`Level1_Craft` (Expanded Craft View):** Percentages (`90.3%`), 6 Meta-Dimension bars, `B1`–`B14` checkmarks, and Toolkit Mastery pips.
* **`Level2_Architect` (AI Operations Console / Opt-In Ledger):** Full exact integer `bps`/`mrad`/`us` layout below:

```text
================================================================================
DELIVERY SCORECARD — Outback Ute 1974 (SingleAsset | Spatial3DModel)
Attempt #2 | Agent: model-xyz | Verdict: PASSED_PENDING_STEWARD_SIGN_OFF
Human Review: PENDING_HUMAN_REVIEW | Delivery Bottleneck: 9026 bps (Fidelity)
================================================================================
1. VISUAL GUIDANCE CARD SIMILARITY      [PASS]  Composite: 9026 / 10000 (req >= 8500)
   - Silhouette IoU (min across 8 views): 9280 bps   [req >= 9000]  PASS
   - Depth IoU:                           9120 bps   [req >= 8800]  PASS
   - Proportion Fidelity (L:W:H mm):      9610 bps   [req >= 9400]  PASS
   - MS-SSIM (min across 8 views):        8850 bps   [req >= 8500]  PASS
   - Palette / Radiance Delta:            8420 / 8290 bps           PASS
   - Slices (jittered axial/sagittal/coronal): PASS (cabin interior verified)
   - Artifact: diff_lightbox.png (0 magenta, 0 empty, 0 inverted normals)

2. BEHAVIORAL & DYNAMIC CONTRACTS       [PASS]  4 / 4 mandatory passed
   - [B1] Grounding & Placement:          PASS  (sink: 0 mm, gap: 2 mm, settled 420 ms)
   - [B2] Vehicle Drive & Steer:          PASS  (drive: 6420 mm, yaw: 412 mrad)
   - [B2] Opening Doors & Tailgate:       PASS  (L:1117 R:1117 T:1570 mrad, 0 clips, cabin OK)
   - [B5] Camera Stability (600 frames):  PASS  (0 NaN, 0 clips, 0 flips, max yaw 1840 mrad/s, resp 9100 bps)

3. CROSS-DOMAIN META-DIMENSIONS (Doc 14, Spatial3DModel weights = 10000 bps)
   - Structural Integrity (2500):         9300 bps
   - Fidelity & Accuracy (2500):          9026 bps  <-- workRubricBottleneckBps
   - Originality vs. Synthesis (1000):    9100 bps
   - Provenance & Attribution (1500):    10000 bps
   - Usability & Interop (1500):          9250 bps
   - Ethics & Rights Compliance (1000):  10000 bps  (Composite: 9379 bps)

4. POINTS, AWARDS & ACTIONS (AI Ops View — Doc 02 §3.1 CoreScorePts)
   - CoreScorePts: 1400 (Base 1000 x Platinum 14000 x par Efficiency 10000) | Slashed: 0
   - Awards Eligible (+150 capped): clean-chassis-and-doors (+50), silk-camera-rig (+40), full-synth-mastery (+60)
   - Total Escrow Split (40/60): 620 immediate provisional / 930 pending survival
   - [Approve & Sign Off (did:qi)]  [Request Revision w/ Pin Crop]  [View Diff Lightbox]
================================================================================
```

---

## 4. Worked Example & Cross-References

- Complete worked single-asset `ProjectContract` + Attempt #1 (Fail) / Attempt #2 (Pass) `DeliveryScorecard`: [`examples/asset-project-requirements-and-scorecard.q42.yaml`](examples/asset-project-requirements-and-scorecard.q42.yaml)
- Cross-domain meta-dimensions & work-type rubrics (Books, Fine Art/3D, Encyclopedias, Scientific Papers): [`14-cross-domain-work-assessment-rubrics.md`](14-cross-domain-work-assessment-rubrics.md)
- Canonical scoring formulas & slashing classes: [`02-lifecycle-objectives-and-scoring.md`](02-lifecycle-objectives-and-scoring.md)
- Board-game Bottleneck Scoring & Held-Out Probes: [`12-board-game-mechanics-and-benchmark-theory.md`](12-board-game-mechanics-and-benchmark-theory.md)
- Canonical ontology & N3 Rules 19–22 / P5: [`ontology/synth-gamification.n3`](ontology/synth-gamification.n3), [`ontology/synth-gamification.shacl.ttl`](ontology/synth-gamification.shacl.ttl), [`ontology/synth-scoring-rules.n3`](ontology/synth-scoring-rules.n3)
