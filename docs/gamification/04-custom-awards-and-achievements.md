# 04 — User-Defined Custom Awards, Achievements & Badges

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** CC BY-NC-ND 4.0 (aligned with finite-recoupment Permissive Commons commercial licensing; UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## 1. Purpose & Design Principles

Every Mission, Studio, Ecological Project (`eco-intent`), Made-World Collection (`qualia-poiesis`), or Story Chronicle defines excellence differently. Rather than hard-coding a fixed global trophy list, **Synth v2.0 lets users, project stewards, and communities declare their own custom Awards, Achievements, Badges, Titles, and Milestones** directly in `yaml-ld-q42` v2 or N3, compiled into `.q42` vaults and evaluated deterministically.

### Core Rules for Custom Awards

1. **Substantiation Required:** No automatic Award may fire on an agent's self-assertion. Every automatic grant requires `values:verificationStatus values:Verified` / `values:SubstantiatedClaim` backed by a hashed `synthg:DeterministicProofBundle`.
2. **Human Authority for Discretionary Honours:** Steward Commendations require a cryptographically signed `synthg:HumanAttestation` from an authorized natural person (`did:qi`). Artificial agents may **nominate** but can never self-grant or solely issue a Steward Distinction.
3. **Unit-Conflation Firewall (`oc:`):** Awards and bonus achievement points are `synthg:ProductionPointUnit` recognition artifacts. They **never** automatically mint `oc:FiduciarySettlementUnit`, `oc:FiniteRecoveryShare`, equity, or personal debt without a separate ratified agreement digest.
4. **Recipient Fairness:**
   * **Natural Persons (`values:NaturalPerson`)** can hold all positive Awards, Badges, Titles, and Milestones. Once earned on valid evidence, personal moral-rights attribution (`oc:ContributionProvenanceUnit`) persists even if an asset later evolves.
   * **AI Models / Process Agents (`values:ArtificialAgent`)** earn version-pinned benchmark distinctions tied strictly to their exact model hash + orchestration recipe, and also carry public warning/quarantine markers (never applied to humans).

---

## 2. Nine Custom Award Archetypes

Add 4 progression, rescue, mentoring, and ethical-discovery archetypes alongside the 5 core archetypes:

| Archetype | Class CURIE | Evaluation Mechanism | Typical Use Case |
| :--- | :--- | :--- | :--- |
| **1. Threshold / Mastery** | `synthg:ThresholdAward` | Fires when integer/bps metrics in a verified proof bundle meet/exceed bounds | *Spectral Purist* (`spectralAcousticCoherenceBps >= 9500`, `usesLegacyHexFallback == false`) |
| **2. Milestone / Composite** | `synthg:MilestoneAward` | Fires when listed `ProductionObjective`s, Scenes, or stages reach `10000 bps` | *Cotter River Archivist* (all 4 riverbank species reach `M3`) |
| **3. Streak / Survival** | `synthg:StreakAward` | Fires when an AI recipient hits `N` consecutive clean runs or survival events | *First-Pass Virtuoso* (5 consecutive clean AI attempts; zero human login streaks!) |
| **4. Comparative / League** | `synthg:LeagueDistinctionAward` | Fires for top-K / percentile AI standing in a domain over a closed epoch | *Quarter-Champion: Etalon Shaders* |
| **5. Steward Commendation** | `synthg:StewardCommendationAward` | Fires strictly on signed natural-person `HumanAttestation` (`did:qi`) | *Living Field Steward* |
| **6. Progressive Ladder** | `synthg:ProgressiveLadderAward` | Single evolving award (`Bronze → Silver → Gold → Platinum`) paying **tier deltas only** | *Holographic Craft Ladder* (`1 / 5 / 15 / 40` verified `HOLO` v2 assets) |
| **7. Restoration / Debt Rescue** | `synthg:RestorationAward` | Requires before/after SHA-256 proofs clearing legacy/defect/monolith issues | *Legacy Rescuer* (v1 `.10d` → `HOLO` v2, or monolith `-500` LOC) |
| **8. Stewardship & Mentoring** | `synthg:StewardshipAward` | Natural persons only; quality-gated by downstream `M3` pass rate | *Commons Mentor* (`>= 10` substantive reviews leading to `M3` seals) |
| **9. Discovery (Zero-FOMO)** | `synthg:DiscoveryAward` | Hidden/curiosity Pareto or elegance unlock with **opt-in "Show Criteria" toggle** (`<= 100 pts`) | *Ghost in the Wavefield* (`<= 12` proxy tris + `curvature >= 9400` + `raymarch <= 16`) |

> **AI-Only Counter-Markers (`synthg:AgentWarningMarker`):** For `values:ArtificialAgent` only, Synth may emit non-positive benchmark status markers such as `ThreeStrikeQuarantineMarker` or `ShaderBypassWarning`. These are **disallowed** by SHACL against `values:NaturalPerson` targets.

---

## 3. Metadata, Tiers, Scopes & Visual Badges

Every `synthg:CustomAwardDefinition` specifies:

| Field | Allowed Values / Format | Notes |
| :--- | :--- | :--- |
| `id` | Stable IRI (`urn:synth:award:...` or project namespace) | Immutable once granted; new rules use a bumped version |
| `title` / `description` | UTF-8 text | Plain human-rights-aligned language |
| `archetype` | `ThresholdAward` \| `MilestoneAward` \| `StreakAward` \| `LeagueDistinctionAward` \| `StewardCommendationAward` \| `ProgressiveLadderAward` \| `RestorationAward` \| `StewardshipAward` \| `DiscoveryAward` | Determines evaluation engine path (**9 archetypes**) |
| `recipient_kind` | `NaturalPerson` \| `ModelProcessAgent` \| `TeamOrProject` \| `Any` | SHACL blocks warning markers for `NaturalPerson` |
| `rarity_tier` | `Bronze` \| `Silver` \| `Gold` \| `Platinum` \| `StewardDistinction` | Displays visual framing in Aether/Webizen Studio |
| `scope` | `MissionLocal` \| `ProjectWide` \| `Organization` \| `EcosystemLeague` | Controls who can author and where it displays |
| `bonus_points` | **Tier-bounded integer:** Bronze `<= 40`, Silver `<= 75`, Gold `<= 120`, Platinum `<= 180`, Steward/Campaign `<= 250` | Combined automatic award cap `<= 500 pts` per `DeterministicProofBundle` |
| `repeatable` | `bool` (**requires** `max_grants_per_recipient: 1..=25` when `true`) | Prevents unbounded repeat farming |
| `ratified_policy_digest` | Required 64-hex SHA-256 + `ecosystem_steward_did` when `scope == EcosystemLeague` | SHACL-enforced; blocks self-promotion into global League |
| `revocable_on_regression` | `bool` | If `true`, survival-window failure marks grant `Revoked` with causal `nquin` link |
| `badge_media` | Optional `.svg`, `.png`, or Holographic `.10d` trophy URI | Can be produced right inside Synth via `synth_produce_present`! |
| `authored_by_did` | `did:qi:...` (natural-person steward or ratified org steward) | Provenance & authority signature |

### Authoring Custom Awards in `yaml-ld-q42` v2

Project leads can author custom awards right beside their Mission objectives (full example in [`examples/mission-and-awards.q42.yaml`](examples/mission-and-awards.q42.yaml)):

```yaml
custom_awards:
  - id: "urn:synth:award:cotter:spectral-accuracy-gold"
    title: "Spectral Honesty — Gold"
    description: "Zero legacy sRGB HEX fallbacks, .emf coherence >= 9200 bps, and Target-Artwork parity >= 8500 bps."
    archetype: "ThresholdAward"
    recipient_kind: "Any"
    rarity_tier: "Gold"
    scope: "ProjectWide"
    bonus_points: 75
    repeatable: true
    max_grants_per_recipient: 10
    revocable_on_regression: true
    badge_media: "assets/badges/spectral-honesty-gold.svg"
    criteria:
      require_verified_proof_bundle: true
      all_of:
        - { metric: "uses_legacy_hex_fallback", op: "eq", value: false }
        - { metric: "spectral_acoustic_coherence_bps", op: "gte", value: 9200 }
        - { metric: "target_art_parity_bps", op: "gte", value: 8500 }

  - id: "urn:synth:award:cotter:streamlined-hologram"
    title: "Streamlined Hologram Craft"
    description: "Delivered a full HOLO v2 .10d asset with raymarch <= 16 steps and <= 50% of production16 ring cap."
    archetype: "ThresholdAward"
    recipient_kind: "Any"
    rarity_tier: "Platinum"
    scope: "MissionLocal"
    bonus_points: 100
    repeatable: true
    revocable_on_regression: true
    badge_media: "assets/badges/streamlined-hologram.10d"
    criteria:
      require_verified_proof_bundle: true
      all_of:
        - { metric: "holo_v2_section_present", op: "eq", value: true }
        - { metric: "raymarch_max_steps", op: "lte", value: 16 }
        - { metric: "ring_budget_utilization_bps", op: "lte", value: 5000 }
        - { metric: "geometricCurvatureScoreBps", op: "gte", value: 9000 }
```

---

## 4. Worked Examples Across the Full Production Lifecycle

| Award Title | Archetype | Lifecycle Stage(s) | Exact Criteria |
| :--- | :--- | :--- | :--- |
| **Evidence-First Archivist** | Milestone | `STAGE-1:DISCOVER` | Admitted `.q42` evidence volume + BioPortal OWL link + `source-asset-licensing.n3` clean + zero `EvidenceOmissionViolation` |
| **True-to-Vision Look-Dev** | Threshold | `STAGE-2` → `STAGE-6` | Steward-locked Target Artwork Pack + `targetArtParityBps >= 8800` across `front`, `side`, and `three-quarter` views + `inverse_polish` loss drop `>= 9000 bps` |
| **Two-Tier Scene Architect** | Threshold | `STAGE-3` / `STAGE-4` / `STAGE-8` | Multi-asset scene with `aref_inst_dedup_ratio_bps >= 9000`, zero flattened identical leaves, 4 KB `QBDL` aligned |
| **Pure-CDP Zero-Egress Sentinel** | Threshold | `STAGE-5` / `STAGE-6` | `synth-audit check` passes both `webgpu` and `webgl2` (`dual_backend_parity_bps >= 9500`), `external_egress_requests == 0`, `js_eval_calls == 0`, `frame_time_p95_us <= 16666` |
| **First-Pass Virtuoso** (AI only) | Streak | `STAGE-1`..`STAGE-9` | 5 consecutive `ModelProcessAgent` attempts passing `STAGE-5`..`STAGE-7` on attempt 1 with `token_budget_ratio_bps <= 10000` and zero slashes |
| **Living Field Steward** | Steward Commendation | `STAGE-7:ACCEPT` | Signed natural-person `HumanAttestation` recognizing exceptional ecological fidelity or artistic care in an `M3` Chronicle |
| **4-View ML-DSA Parity Master** | Threshold | `STAGE-6:ACTUATE` | `mldsa65_signed == true`, `min_silhouette_iou_bps >= 9500`, `min_depth_iou_bps >= 9500`, `min_ms_ssim_bps >= 9200`, `total_inverted_normal_pixels == 0` |
| **Zero-Leak Visual Triage** | Threshold | `STAGE-6:ACTUATE` | `magenta_sentinel_ratio_bps == 0`, `black_void_ratio_bps == 0`, `border_touch_ratio_bps == 0`, `front_back_diff_ratio_bps >= 1000`, `island_count == planned` |
| **RDNA Occupancy & SLM Craftsman** | Threshold | `STAGE-5` / `STAGE-8` | Track 1: `max_raymarch_steps <= 24`, `slm_overlap_violations == 0`, `slm_savings_ratio_bps >= 3000`, `rdna_vgprs <= 37`, `rdna_waves_per_simd >= 6` |
| **Three-Piece Golden Gatekeeper** | Milestone | `STAGE-3` / `STAGE-7` | WP-6.3 `golden_gate_passed == true` (flagship + hero + biome slice all pass triage, conformance, human review & QECP sig) |
| **Procedural Aero-Acoustic Purist** | Threshold | `STAGE-8:DERIVE` | `proceduralAeroAcousticOnly == true` (no static wind loops), `exrSeamMaxMilliLsb < 250`, `generalFlashPeakMilliHz < 2000` |
| **DFM Fabrication Twin** | Threshold | `STAGE-5:SUBSTANTIATE` | `dfm_watertight == true`, `dfm_min_wall_um >= 1200`, `dfm_self_intersections == 0`, `non_render_ratio_bps <= 800` |

### Reusable `AwardPack`s & Composable Criteria DSL

Instead of copy-pasting boilerplate across Missions, projects inherit versioned packs (`pack.core-lifecycle.v1`, `pack.biosphere-m3.v1`, `pack.poiesis-dfm.v1`, `pack.etalon-shader.v1`, `pack.story-chronicle.v1`, `pack.studio-coop.v1`) via `inherits_award_packs:`. Criteria support `all_of`, `any_of`, `at_least_k_of: { k, clauses }`, `not`, `delta_vs_baseline_bps`, `stage_in`, and `asset_role_in`.

### Eight Additional Creative Craft Custom Awards

| Award Title | Archetype | Tier / Bonus | Criteria |
| :--- | :--- | :---: | :--- |
| **Fieldwork Reference Architect** | Milestone | Silver (`+60`) | `ResearchDossier` (`researchDepthBps >= 8500`, TK/BC/licensing clear) reused by `>= 3` verified Assets/Scenes |
| **Cohesive World Bible** | Milestone | Gold (`+80`) | Steward-locked Scene `ArtBible` where children clear `scene_white_balance_drift_kelvin <= 300` & `texel_density_deviation_bps <= 1500` |
| **Silhouette at a Glance** | Threshold | Silver (`+50`) | `art.silhouette_and_value_thumbs` pass, `minSilhouetteIouBps >= 9400`, `lodMaxSilhouettePopBps <= 150` |
| **Seamless Horizon Craftsman** | Threshold | Gold (`+90`) | `harmonic_lod_levels_k >= 4`, `lodMaxSilhouettePopBps <= 50`, `lod_mean_luma_shift_bps <= 50`, `impostor_silhouette_psnr_milli_db >= 33000` |
| **Colab-to-Master Alchemist** | Milestone | Gold (`+85`) | Full 5-step `synth_colab` remediation + `uvAreaDistortionP95Bps <= 800` + Steward `promote_staged` |
| **Living Soundscape Weaver** | Threshold | Gold (`+95`) | 4-layer `.qac`, `proceduralAeroAcousticOnly == true`, `avSyncMaxOffsetMs <= 16`, monotonic falloff, captions |
| **Dailies Virtuoso** | Streak | Silver (`+60`) | `100%` `blocking` `annotations/v2` pins closed across all 4 passes with A/B camera-matched crops |
| **Stylistic Visionary** | Threshold + Lock | Platinum (`+110`) | `StylizedIllustrative` / `InteractiveQapUi` under locked `CreativeIntentProfile`, `paletteAdherenceBps >= 9000` (or `wcagContrastRatioX100 >= 700`), `aestheticAttestationScoreBps >= 9000` |
| **Living Family Architect** | Milestone | Gold (`+85`) | `AssetFamily` (`>= 4` variants) passing `iovrDeltaBytesRatioBps <= 1200`, `variantTopologyIndexMatch == true`, and all-extreme parametric sweeps |
| **Inclusive Horizon Craftsman** | Threshold | Gold (`+90`) | `cvdMinDeltaE2000Milli >= 10000`, `wcagContrastRatioX100 >= 700`, `100%` speaker-ID captions, AD gap clean, vestibular bounds & `reducedMotionPresetAvailable == true` |
| **Commons Kitmaker** | Progressive Ladder | Bronze→Plat (`180` total) | `1 / 3 / 8 / 20` verified cross-Mission adoptions of a documented `SharedKitLibrary` item |
| **Archival Exhibit Master** | Milestone | Platinum (`+120`) | 3-Part Open Master Archive parity (`H6OpenMasterRuntimeReport`) + `>= 2` verified `deliveryChannel` packages + Steward-signed `MakingOfRetrospective` |

### Three Additional v2.6 Versioned `AwardPack`s (`GAM3-08`)

1. **`pack.synth-capability-mastery.v1` (Doc 15):**
   * *Full Synth Mastery* (`full-synth-mastery`, `ThresholdAward`, Gold **`+60 pts`**, `ProjectWide`, Rule P6): verified submission with `capabilityUtilizationCompositeBps >= 9000`, `requiredCoverageBps == 10000`, `forbiddenToolBypassCount == 0`, `deadCodeMorphismInvocations == 0`, `unverifiedMissingToolClaim == false`.
   * *84-Category Tool Explorer* (`ProgressiveLadderAward`, Bronze→Platinum `180 pts` total): `5 / 15 / 35 / 60` distinct Synth capability categories verified at `L3+` (`toolDataflowLive = true`, `toolArtifactCorroborated = true`).
   * *First-Try Clean-Sweep* (`ThresholdAward`, Gold `+90`): `Attempt #1` passes Visual + all mandatory Behavioral packs + `Exemplary_FullSynthMastery` with zero slashes and zero rework.
   * *Zero-Waste Craftsman* (`ThresholdAward`, Silver `+60`): `toolPrecisionBps == 10000`, `deadCodeMorphismInvocations == 0`, `>= 1` `OptionalMastery` morphism corroborated at `L4`.
2. **`pack.behavioral-and-lightbox.v1` (Doc 13):**
   * *Living World Engineer* (`MilestoneAward`, Gold `+95`): cleared `B1` + domain pack (`B2`/`B3`/`B4`/`B7`/`B8`) + `B5` Camera Stability with `0` clips, `0` subsurface mm, `sliceContainmentPassed == true`.
   * *Simulation Bug-Hunter* (`ThresholdAward`, Silver `+70`): Breaker or Steward catches escaping `B1`–`B14` defect or forbidden bypass with reproducible trace.
   * *Iterative Craftsmanship* (`RestorationAward`, Human-Only, Bronze `+40`): `NaturalPerson` turns initial `diff_lightbox` or `B1`–`B5` rework draft into a Gold+ sealed pass.
3. **`pack.cross-domain-rubrics.v1` (Doc 14):**
   * *Neutral Encyclopedist* (`ThresholdAward`, Silver `+65`): `EncyclopediaReference` (`NeutralSynthesisRequired`), `ProvenanceAndAttribution >= 9500`, zero unverified speculation flags.
   * *Replicator's Honour* (`DiscoveryAward`, Gold `+80`): `ScientificPaper` delivering verified independent replication or `VerifiedNegativeFinding` with full `BenchmarkEnvironmentFingerprint`.
   * *Multi-Modal Polymath* (`MilestoneAward`, Platinum `+120`): hybrid `ProjectContract` combining non-3D `primaryWorkProfile` + `Spatial3DModel` at `deliveryBottleneckBps >= 8500`.

> **Cross-Author Substantive Floor on `ReuseCreditEvent` (`HACK-08`):** `SharedKitLibrary` / `ReuseCreditEvent` dividends count **only** when the consuming `M2`/`M3` Scene/Mission has a distinct `did:qi` author (`consumerDid != kitAuthorDid`) and the reused `AREF` asset represents `>= 200 bps` visible frustum coverage or verified structural dependency weight.

> **Anti-Arsonist Guard for `RestorationAward`:** Before/after proofs must verify `before_sealed_unix < campaign_start_unix` (or a Steward-issued legacy debt ticket) and `before_author_id != after_author_id`. An agent can never intentionally break and immediately "fix" its own artifact for bonus points.
> **Ladder High-Water-Mark & Deduplication:** `ProgressiveLadderAward` keys progress by `(recipient_did, canonical_award_pack_id, qualified_artifact_sha256)` and records `highestTierGranted` so rungs never double-pay; human rungs keep *Historically Earned* status without point clawback.

---

## 5. Anti-Gaming & Integrity Safeguards

1. **Tier-Bounded Bonus Caps & Per-Bundle Ceiling:** Automatic awards cap by tier (`Bronze <= 40`, `Silver <= 75`, `Gold <= 120`, `Platinum <= 180`, `Steward/Campaign <= 250`). Note the distinction: **per-objective** AI league bonuses (`DeltaBonusPts + EcosystemAwardBonusPts`) cap at `<= 50%` of objective `BasePoints(B)`, while **combined per-`DeterministicProofBundle`** custom awards (including non-league project awards) cap at **`<= 500 pts`**.
2. **Scope Isolation & League Firewall:** `MissionLocal` and `ProjectWide` awards never enter `LeagueNetPts` or global `EcosystemLeague` rankings. `EcosystemLeague` scope requires SHACL-verified `ratifiedPolicyDigest` + registered `ecosystemStewardDid` (`!= authoredByDid`) signing the exact `awardDefinitionDigest`.
3. **Plain-Language Accessibility Metadata:** Awards include `plainLanguageSummary`, `whyItMatters`, `howToEarnHint`, `badgeAltText`, and WCAG 1.4.1 shape+text rarity badges ([Doc 10 §6.2](10-human-progression-coop-and-studio-ux.md)).
4. **Immutable Audit Trail:** Every `synthg:AwardGrant` stores:
   * `awardDefinitionDigest` (SHA-256 of criteria at grant time — editing criteria later never rewrites history silently).
   * `substantiatingProofBundle` (or `signedStewardAttestation`).
   * `grantTimestampUnix` and `grantStatus` (`Active` | `PendingSurvival` | `Revoked` | `Superseded`).
5. **Revocation Discipline:** If an award has `revocable_on_regression: true` and a later commit triggers a regression traced via `nquin` lineage to that artifact, an immutable `AwardRevocation` record transitions status to `Revoked` without deleting history.
6. **No Dark-Pattern Engagement Hooks:** Awards celebrate verifiable craft, scientific rigor, accessibility (`< 3.0 Hz`), and optimisation—never raw screen time, token burn, click counts, or exploitative streak coercion.
