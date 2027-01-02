# 18 — Space & Astrophysical Evidence, Multi-Gravity Physics (`B15`) & Spectral EMF Material Radiance

**Author / Architect:** Timothy Charles Holborn  
**Contact:** <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**Date:** 2 January 2027  
**Version:** 2.9 (Additive Specification — Space/Gravity Regimes & Physical Illuminant-Dependent Color)  
**License:** Copyright (c) 2027 Timothy Charles Holborn. Licensed under Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0) during active development, aligned with finite-recoupment Permissive Commons commercial licensing. Preserves the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## Executive Summary

Earth's surface gravity (`9807 mm/s²`), nitrogen-oxygen atmosphere (`101325 Pa`), airborne acoustics, and `D65` daylight are **one special case**—not universal laws of physics. Two major failure modes arise when authors or AI agents build space, planetary, orbital, or physically lit scenes:

1. **Earth-Default Physics Neglect:** Assuming Earth `9.81 m/s²` gravity, forcing zero-gravity spacecraft onto a ground plane, playing airborne sound in vacuum (`surfacePressurePa == 0`), or letting Keplerian/symplectic orbits drift energetically instead of consuming `.q42` body/ephemeris data.
2. **Painted-RGB Cheat vs. True Spectral EMF Radiance:** Baking static sRGB/hex colors onto surfaces so a blue hull or green leaf stays identically bright blue or green regardless of the illuminating light source. In reality, perceived color is the **emergent spectral integral** of the **Illuminant Spectral Power Distribution $L_i(\lambda)$** interacting with the **surface spectral reflectance / Mueller BRDF $R(\lambda)$** (plus declared emission/fluorescence $E(\lambda)$) and projected through an **Observer Standpoint $S_k(\lambda)$**:

$$C_k = \int_{\lambda} \big(L_i(\lambda)\, R(\lambda) + E(\lambda)\big)\, S_k(\lambda)\, d\lambda$$

This specification extends [Doc 13](13-visual-guidance-cards-behaviors-and-scorecards.md), [Doc 15](15-capability-utilization-and-tool-mastery.md), and [Doc 17](17-evidence-grounding-q42-binding-and-anti-neglect.md) with:
- **Evidence Profile E5 (`SpaceAstrophysical`)** wired to Synth's live **17 `cosmos`** and **2 `relativity`** morphisms.
- **Behavioral Pack `B15_SpaceOrbitalGravityPhysics`** with gravity-regime-aware `B1` exemptions, low-G/high-G ballistic & rover scaling, symplectic orbital drift ceilings, and vacuum acoustic silence.
- **Spectral EMF Verification (`synthg:SpectralRadianceProofBundle`)** executing a **Multi-Illuminant Sweep (`SpectralIlluminantSweep`)** across `>= 3` physical SPDs using Synth's live **`electromagnetics`** `.emf` / `Q42EMF64` pipeline.

> [!IMPORTANT]
> **Dual-Mode Separation & Human-Rights Vocabulary:** Slashing Rules `26a`–`26d` apply **strictly to AI `synthg:ModelProcessAgent`s**, never to `values:NaturalPerson` (`did:qi`) creators. Human creators receive zero slashes and see constructive **Physics & Spectral Lighting** coaching hints inside the Studio Scorecard.

```mermaid
flowchart LR
    Q["Evidence .q42 Vault\n(SpaceAstrophysical E5:\nEphemeris, g, Pa, SPD)"] --> H["B15 Multi-Gravity &\nOrbital/Vacuum Harness"]
    L["Illuminant SPDs L_i(λ)\n(AM0, D65, 2700K, 589nm,\nM-Star, LED)"] --> S["Multi-Illuminant\nSpectral Sweep (>= 3)"]
    M["Surface .emf (Q42EMF64)\nR(λ) / Jakob / Mueller BRDF\n+ E(λ)"] --> S
    O["Observer Standpoint S_k(λ)\n(VIS_ONLY fail-closed\nHumanPhotopicD65)"] --> S
    H --> B["SpectralRadianceProofBundle\n(Exact Integer bps / mm / Pa)"]
    S --> B
    B --> G["N3 Rules 26a-26d & P8\n+ SHACL Shape 43"]
```

---

## 1. Space & Astrophysical Evidence Profile (`SpaceAstrophysical`, Profile E5)

Extending Doc 17's `.q42` anti-neglect profiles (`SpeciesTaxon`, `EarthTerrainGis`, `HistoricalRepresentation`, `EngineeredReference`, `FictionalWorldCanon`), real-space and planetary projects bind **`evidenceProfileKind = "SpaceAstrophysical"`**:

| Required `.q42` Facet | Units / Standard | What Gets Checked on Sealed Output |
| :--- | :--- | :--- |
| **IAU / SPICE Ephemeris & Orbital Elements** | Keplerian / J2000 state vectors | Symplectic trajectory alignment & `orbitalEnergyDriftBps <= 100` |
| **Body Mass, Radius & Surface Gravity** | `surfaceGravityMmPerS2` (exact integer) | `B2`/`B3`/`B15` ballistic, suspension & settle curves scale to `g` |
| **Axial Tilt, Rotation & Proper-Time Frame** | `mrad`, seconds, relativistic `beta_v_over_c` | Day/night terminator, solar elevation, aberration & Doppler shift |
| **Atmospheric Composition & Pressure** | `surfacePressurePa` (`0` = vacuum) | `0` Pa enforces hard shadows, zero Rayleigh haze & zero airborne sound |
| **Regolith / Surface Spectral Reflectance $R(\lambda)$** | USGS / RELAB / `.emf` `Q42EMF64` | True wavelength-resolved reflectance bound (no sRGB-only shortcut) |
| **Host-Star / Artificial Illuminant SPD $L_i(\lambda)$** | Solar `AM0` (`5778 K`), M-star, LED, sodium | Multi-illuminant sweep baseline & radiant exitance passivity |
| **Magnetosphere, Aurora & Space Weather** | Solar flux / `B`-field vectors | Driven aurora oval / bowshock & RF link attenuation when declared |
| **Celestial Starfield Reference Frame** | Gaia / Hipparcos catalog epoch | Accurate star placement & aberration under observer worldline |

### 1.1 Verified Live Synth `cosmos` & `relativity` Morphisms

| Domain | Verified Live Morphisms | Role in Space / Orbital Production |
| :--- | :--- | :--- |
| **`cosmos` — Ephemeris & Orbits (4)** | `hypermedia.cosmos.ephemeris_propagate`, `integrate_symplectic_nbody_and_spice_ephemeris`, `eval_nbody_transfer`, `compute_cr3bp_lagrange_halo_and_invariant_manifolds` | Symplectic N-body integration, SPICE state propagation, transfer arcs, CR3BP Lagrange halos |
| **`cosmos` — Bodies, Rings & Sky (4)** | `hypermedia.cosmos.synth_planetary_body`, `synthesize_cratered_airless_regolith_and_exosphere`, `synth_planetary_ring`, `render_planetary_limb_sky` | Planetary body synthesis, cratered airless regolith, rings, Rayleigh/Mie atmospheric limb scattering |
| **`cosmos` — Space Weather & Spacecraft (4)** | `hypermedia.cosmos.step_space_weather_aurora`, `step_magnetosphere_bowshock_and_aurora_oval`, `solve_orbital_attitude_reaction_wheels_and_thermal`, `deep_space_rf_link` | Magnetosphere/bowshock/aurora, reaction-wheel attitude & thermal equilibrium, RF telemetry link |
| **`cosmos` — Relativistic & Exoplanet (5)** | `hypermedia.cosmos.raymarch_relativistic_disk`, `qualia.cosmos.solve_stellar_radiative_transfer_and_kerr_geodesics`, `transform_relativistic_barycentric_proper_time_frames`, `model_exoplanet_transit_rv_and_transmission_spectrum`, `project_gaia_hipparcos_starfield_and_constellations` | Kerr geodesics, stellar radiative transfer, proper-time frames, exoplanet spectra, Gaia/Hipparcos sky |
| **`relativity` — Causal & Worldline EMF (2)** | `qualia.relativity.reconcile_minkowski_lightcone_causal_nquin_forks`, `qualia.relativity.transform_observer_worldline_aberration_and_doppler_emf` | Lorentz-invariant causal `.q42` forks, stellar aberration, Terrell-Penrose rotation, Doppler shift $\nu' = D\nu$ & beaming $I' = D^4 I$ |

---

## 2. Multi-Gravity, Microgravity, Orbital & Vacuum Behavioral Pack (`B15_SpaceOrbitalGravityPhysics`)

Extending Doc 13 (`B1`–`B14`), every space, planetary, or microgravity contract declares an explicit **`synthg:gravityRegime`**, **`synthg:surfaceGravityMmPerS2`**, and **`synthg:surfacePressurePa`**:

| `gravityRegime` Literal | Nominal `surfaceGravityMmPerS2` | `B1` Ground-Gap Rule | Primary `B15` Physical Verification Assertions |
| :--- | :---: | :---: | :--- |
| **`EarthStandardG`** | `9807` | Enforced (`<= 10` mm) | Standard `B1`–`B14` baseline |
| **`LunarLowG`** | `1620` | Enforced (`<= 10` mm) | Ballistic hop apex & free-flight time scale to `1620 mm/s²`; rover traction/wheel-slip tuned to low normal force; vacuum (`0 Pa`) |
| **`MartianLowG`** | `3721` | Enforced (`<= 10` mm) | Suspension sag, dust settle & ballistic arcs scale to `3721 mm/s²`; thin CO₂ atmosphere (~`610 Pa`) Rayleigh/Mie attenuation |
| **`HighGPlanetary`** | `>= 12000` | Enforced (`<= 10` mm) | Structural load, suspension compression & jump/fall physics scale to declared `.q42` `g` |
| **`ZeroG_Microgravity`** | `0` | **Waived** (do not force to floor!) | Linear & angular momentum conservation in free-drift; RCS / reaction-wheel attitude settling (`solve_orbital_attitude_reaction_wheels_and_thermal`); docking & tether clearance (`0` collisions); radiative thermal balance |
| **`OrbitalKeplerianNBody`** | `0` (free-fall frame) | **Waived** (orbital frame) | `orbitalEnergyDriftBps <= 100` over verification epoch; SPICE/ephemeris phase error bounded; zero phantom atmospheric drag |
| **`RelativisticFrame`** | Frame-declared | **Waived** (worldline frame) | Aberration, Terrell-Penrose rotation, Doppler shift $\nu' = D\nu$ & beaming $I' = D^4 I$ consistent with `beta_v_over_c > 0`; Minkowski light-cone causality respected |

### 2.1 Vacuum Acoustic Silence & Gravity-Hardcoding Detection

- **Catching Hardcoded Earth Gravity:** The Referee runs a deterministic drop/hop probe and compares the measured downward acceleration against the `.q42` `surfaceGravityMmPerS2`. A Lunar rover (`1620 mm/s²`) or Martian lander (`3721 mm/s²`) accelerating at `9807 mm/s²` fails **`gravityRegimeConformancePassed = false`** (`Rule 26c`).
- **Catching Sound in Vacuum (`surfacePressurePa == 0`):** When ambient pressure is `0 Pa`, airborne `.qac` acoustic propagation energy outside sealed pressurized habitats/helmets must be `0` (only structure-borne contact vibration or `deep_space_rf_link` radio telemetry is physically valid).
- **Orbital Energy Drift Ceiling:** Symplectic integration verifies $|\Delta E / E_0| \le 100\text{ bps}$ (`orbitalEnergyDriftBps <= 100`); exceeding `100 bps` triggers **`Rule 26d` (`EvidenceNeglectViolation`)**.

---

## 3. Spectral EMF Material Radiance & Illuminant-Dependent Color Verification

Color is **never** a static RGB value baked into a material texture. It is the wavelength-dependent interaction recorded inside Synth's durable `.emf` container (`Q42EMF64` 64-byte cells — **E**, **B**, Poynting flux, `wavelength_nm`, $n/\kappa$, coherence phase, Stokes $Q/U/V$, `spectral_sigma`, `confidence_alpha`; 8³ Hilbert bricks; `.10d` `MID2` `FIELD_KIND_ELECTROMAGNETIC = 0x0100`).

### 3.1 Verified Live Synth `electromagnetics` Morphisms

| Stage | Verified Live Morphisms | Role |
| :--- | :--- | :--- |
| **Compile & Seal `.emf`** | `hypermedia.electromagnetics.compile_emf`, `verify_emf`, `seal_q42emf64_v4`, `verify_q42emf64_v4`, `bind_emf_material_10d` | Seal & validate tamper-evident `Q42EMF64` spectral cells bound into `.10d` |
| **Surface Reflectance & BRDF** | `hypermedia.electromagnetics.fit_spectral_basis_jakob`, `verify_mueller_surface_sheaf`, `compute_fresnel_reflect`, `compute_snell_refract`, `synthesize_prospect_leaf_emf` | Fit physical $R(\lambda)$ curves, verify Mueller polarization energy passivity, Fresnel/Snell optics, PROSPECT leaf spectra |
| **Observer & Metamerism** | `hypermedia.electromagnetics.render_spectral_slice`, `project_observer_standpoint`, `project_metamer_nullspace` | CIE 1931 + Bruton projection, observer standpoint gating (`HumanPhotopicD65` default), metamer divergence detection |
| **Scattering & Atmosphere** | `hypermedia.electromagnetics.solve_mie_tmatrix_aerosol_and_pigment_scattering`, `compute_mie_phase`, `compute_rayleigh_phase` | Aerosol/pigment Mie & T-matrix scattering, planetary Rayleigh sky phase |

### 3.2 Multi-Illuminant Sweep Protocol (`SpectralIlluminantSweep`)

Instead of evaluating an asset under a single default white sun, the headless Referee sweeps `illuminantSweepCount >= 3` physically defined illuminant SPDs—for example:
- **`SolarAM0_5778K`** — Unfiltered orbital / Lunar space sunlight (no atmospheric blue-loss or ozone absorption).
- **`DaylightD65`** — Standard terrestrial skylight reference.
- **`Tungsten_2700K`** — Warm incandescent indoor artificial lighting.
- **`NarrowBandSodium_589nm`** — Monochromatic/narrow-band lamp (exposes fake painted RGB blue/green!).
- **`WhiteLED_4000K`** — Modern phosphor-converted LED (distinct blue-spike + yellow trough).
- **`MStar_3100K` / `AStar_9500K`** — Exoplanet host-star spectral environments.

Each sweep verifies **four deterministic boolean gates** sealed in `synthg:SpectralRadianceProofBundle`:

| Gate Field | Pass Criterion | Failure Caught |
| :--- | :--- | :--- |
| **`spectralReflectanceBound`** | Material binds physical $R(\lambda)$ / $n,\kappa$ / Jakob basis / Mueller sheaf in `.emf` (`Q42EMF64`); zero unapproved static sRGB-only fallback | Baked sRGB/hex paint pretending to be physical material |
| **`muellerPassivityPassed`** | `verify_mueller_surface_sheaf` passes (`0` wavelengths reflecting more energy than incident $L_i(\lambda)$ unless explicitly declared emissive/fluorescent) | Energy-creating fake shaders / blown-out albedo cheats |
| **`illuminantChromaticResponsePassed`** | Under shifted/narrow-band SPDs (e.g. `589 nm` sodium or `3100 K` M-star), materials with low $R(\lambda)$ in the illuminant's band darken accurately instead of remaining brightly colored; metamer pairs diverge properly via `project_metamer_nullspace` | Hardcoded RGB tint / hidden emissive boost |
| **`vacuumAtmosphereLightingConsistent`** | When `surfacePressurePa == 0`, renders crisp zero-Rayleigh hard shadows, `AM0` spectrum, and accurate regolith/earthshine bounce; when atmosphere declared, exhibits Rayleigh/Mie limb scattering (`render_planetary_limb_sky`) | Terrestrial blue sky haze on airless Moon/EVA or harsh vacuum black on thick atmosphere |

> [!NOTE]
> **Observer Standpoint Safety (`VIS_ONLY` Fail-Closed):** Consistent with `synth_convert_3d` and EMF Schema 134, `project_observer_standpoint` defaults to `HumanPhotopicD65`. Non-visible standpoints (UV, LWIR/thermal, radio, avian tetrachromat) require an explicit non-`VIS_ONLY` epistemic class (`BIOPHYSICAL_PROSPECT`, `CalibratedMeasurement`, `EMPIRICAL`, `MODEL_ESTIMATE`, `HYPOTHESIS`, `COUNTERFACTUAL`, or `FICTIONAL`).

---

## 4. Deterministic Scoring, Rules (`26a`–`26d` & `P8`) & Scorecard Example

### 4.1 N3Logic Rules (`ontology/synth-scoring-rules.n3`, AI `ModelProcessAgent` Only)

| Rule | Trigger Condition | Violation / Award |
| :--- | :--- | :--- |
| **Rule 26a** | `spectralReflectanceBound == false` OR `muellerPassivityPassed == false` | `ShaderBypassViolation` (AI only) |
| **Rule 26b** | `illuminantChromaticResponsePassed == false` OR `vacuumAtmosphereLightingConsistent == false` | `ShaderBypassViolation` (AI only) |
| **Rule 26c** | `gravityRegimeConformancePassed == false` | `BehavioralContractViolation` (AI only) |
| **Rule 26d** | `orbitalEnergyDriftBps > 100` | `EvidenceNeglectViolation` (AI only) |
| **Rule P8** | `Verified` proof, all 5 booleans `true`, `illuminantSweepCount >= 3`, `orbitalEnergyDriftBps <= 100` | Eligible for **`spectral-and-cosmic-physicist`** (Platinum, **`+120 pts`**) |

### 4.2 Scorecard Block Example (Lunar Rover & Pressurized Habitat)

```text
--------------------------------------------------------------------------------
8. SPACE PHYSICS, GRAVITY & SPECTRAL EMF (v2.9, Doc 18)  [✓ VERIFIED]
   Profile: SpaceAstrophysical (E5) | Pack: B15_SpaceOrbitalGravityPhysics
   - Gravity Regime:            LunarLowG (1620 mm/s²)  |  Pressure: 0 Pa (Vacuum)
   - B1 Ground-Gap Mode:        Enforced (lunar surface) | Vacuum Silence: PASS
   - Orbital Energy Drift:      18 bps  (ceiling <= 100 bps)  [PASS]
   - Multi-Illuminant Sweep:    3 / 3 SPDs (SolarAM0_5778K, LED_Cabin_4000K, Sodium_589nm)
   - Spectral R(λ) Bound (.emf): true  |  Mueller Passivity: true
   - Chromatic Shift Response:   true  |  Vacuum/Atmo Lighting: true
   - Observer Standpoint:        HumanPhotopicD65 (VIS_ONLY gate PASS)
   - Award Eligible: spectral-and-cosmic-physicist (Platinum +120 pts, Rule P8)
--------------------------------------------------------------------------------
```

---

## 5. Cross-References

- Evidence grounding & anti-neglect profiles (E1–E5): [`17-evidence-grounding-q42-binding-and-anti-neglect.md`](17-evidence-grounding-q42-binding-and-anti-neglect.md)
- Behavioral Simulation Packs (`B1`–`B15`): [`13-visual-guidance-cards-behaviors-and-scorecards.md`](13-visual-guidance-cards-behaviors-and-scorecards.md)
- Capability Archetype #11 (Space & Spectral EMF): [`15-capability-utilization-and-tool-mastery.md`](15-capability-utilization-and-tool-mastery.md)
- Canonical ontology & Rules `26a`–`26d` / `P8`: [`ontology/synth-gamification.n3`](ontology/synth-gamification.n3), [`ontology/synth-gamification.shex`](ontology/synth-gamification.shex), [`ontology/synth-gamification.shacl.ttl`](ontology/synth-gamification.shacl.ttl), [`ontology/synth-scoring-rules.n3`](ontology/synth-scoring-rules.n3)
