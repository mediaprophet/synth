# 10 — Human Progression, Cooperative Crews & Studio UX

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** CC BY-NC-ND 4.0 (aligned with finite-recoupment Permissive Commons commercial licensing; UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## 1. Purpose

While AI `ModelProcessAgent` accountability requires deterministic slashing, quarantine, and token-efficiency gating, **human creators (`values:NaturalPerson`, `did:qi`) deserve intrinsic, energizing, non-coercive progression mechanics**. This specification defines:

1. **Eight Parallel Human Craft Discipline Tracks** with a **6-Tier Zero-Decay Mastery Curve**.
2. **Multi-Person & Human+AI Cooperative Mechanics** (`StageHandoff` Clean-Baton Bonus, `RoleAttribution`, `StudioCrew`, non-FOMO `StudioExpedition`).
3. **Exploration Sandboxes, Intra-Stage Micro-Checkpoints & Valid Negative Findings**.
4. **Quest Chains / Chapters & Three-Horizon Pacing**.
5. **Live "Next-Tier Delta" Coaching, Calm Celebrations & Dual-Persona Studio UX**.

> **Zero-Decay & Anti-Dark-Pattern Invariant:** No calendar-login streaks, no inactivity rank decay, no countdown FOMO timers locking core craft recognition, no human-vs-human zero-sum leaderboards, and **zero slashing or quarantine** against `values:NaturalPerson`. All progression points remain strictly non-monetary `synthg:ProductionPointUnit`s under the `oc:` unit-conflation firewall.
>
> **Egalitarian Meritocracy for Natural Persons:** The Human Craft Studio guarantees equal opportunity, solo-vs-studio parity (`PeerReviewPool`, `OpenCommons` expeditions), and zero pay-to-win or pedigree gates—merit and mastery are earned strictly through verified craft, honest research, and stewardship.

---

## 2. Eight Parallel Human Craft Discipline Tracks

Human creators grow organically in whichever crafts they practice—never forced into a single rigid ladder:

| Discipline Track CURIE | Primary Craft Focus | Primary `qprod` Stages |
| :--- | :--- | :--- |
| `synthg:TrackResearchOntology` | Taxa `.q42`, `ResearchDossier`, BioPortal OWL, GIS/DEM, licensing & citations | `STAGE-1`, `STAGE-5` |
| `synthg:TrackLookDevTargetArt` | Concept art, `ArtBible`, orthographic turnarounds, AgX colour cards, story bibles | `STAGE-2`, `STAGE-6` |
| `synthg:TrackHoloGeometry` | `.10d` v2 `HOLO`, harmonic LODs, anatomy, DFM, `AREF`/`INST`, UV/texel hygiene | `STAGE-3`, `STAGE-4` |
| `synthg:TrackSpectralShaders` | Etalon WGSL/WESL, `.emf` BRDFs, `auto_realism`, `inverse_polish` | `STAGE-4`, `STAGE-5` |
| `synthg:TrackAcousticsKinetics` | `.qac` 4-layer spatial audio, XPBD, SKL2 ROM, `.vibe` weaves | `STAGE-4`, `STAGE-6` |
| `synthg:TrackSystemsOptimisation` | Budgets, SVT KTX2, 4 KB `QBDL`, `.qar` pruning, CDP 60/120 fps, cross-LOD continuity | `STAGE-8`, `STAGE-9` |
| `synthg:TrackStewardshipReview` | `M2`/`M3` attestations, 4-pass Dailies `oa:` critiques, mentoring, award packs | `STAGE-2`, `STAGE-7` |
| `synthg:TrackEditorialScholarship` | Literary craft, encyclopedic neutrality, scientific methodology, typesetting, docs/UX & scholarly curation ([Doc 14](14-cross-domain-work-assessment-rubrics.md)) | `STAGE-1`, `STAGE-4`, `STAGE-7` |

### Six-Tier Logarithmic Mastery Curve (Per Track, Never Decays)

| Rank | Cumulative Verified Track Pts | Depth Requirement (Prevents Trivial Grinding) |
| :--- | :---: | :--- |
| `Tier1Seeker` | `0` | Any verified objective in track (**Onboarding Pips:** *Spark Earned* `100 pts` → *First Draft Check* `250 pts` → ready for `Tier2Apprentice`) |
| `Tier2Apprentice` | `500` | `>= 3` verified objectives across `>= 2` assets |
| `Tier3Practitioner` | `2_000` | `>= 1` `M2` / `M2_Provisional` or Silver+ objective in track |
| `Tier4Artisan` | `6_000` | `>= 3` Gold+ objectives across `>= 2` scenes/missions |
| `Tier5Master` | `15_000` | `>= 3` Platinum objectives + `>= 1` peer/steward-attested `M3` seal or Pareto frontier entry |
| `Tier6CommonsSteward` | `35_000` | `>= 2` `M3` seals + `>= 5` verified Stewardship/Review, `PeerReviewPool`, `ResearchDossier`/`SharedKitLibrary`, or Restoration contributions |

### 2.3 Portable `synthg:CraftPortfolioBundle` & Selective Disclosure

`HumanCraftProfile` and `DisciplineMasteryStanding` live inside the creator's **personal sanctuary `.q42`** (never locked inside one studio's server). To carry verified credentials across projects, grants, or organizations **without leaking private sanctuary paths, unpublished client URIs, prompts, annotations, or cost logs**, Synth exports `synthg:CraftPortfolioBundle` (`CBOR-LD` + `QECP-87` / `SD-CBOR-LD` salted Merkle disclosures) at three creator-chosen levels:

* **Tier A — Summary Claim:** Verified Track, Mastery Rank, aggregate tier counts, award titles, original `awardScope` chip (`MissionLocal`/`ProjectWide`/`Organization`/`EcosystemLeague`), and issuer `did:qi`.
* **Tier B — Redacted Proof Claim:** Adds salted Merkle commitments to `awardDefinitionDigest`, `proofBundleSha256`, timestamp, and non-revoked status—cryptographically verifiable without exposing private `.10d` geometry or client metadata.
* **Tier C — Public Exhibit:** Full links to published `M3` open commons `.10d`/`.hmc` releases and `oc:ContributionProvenanceUnit` moral-rights credits.
* **Right to Curate & Archival Survival:** Creators may hide any award from public exports (never deletes moral-rights provenance). Closed/archived Missions preserve snapshots inside `.qar` so credentials stay verifiable long-term.

---

## 3. Multi-Person & Human+AI Cooperative Mechanics

### 3.1 Clean-Baton Stage Handoff (`synthg:StageHandoff`) & `CreativeBriefPacket`

Real Synth productions are relays (`STAGE-1` researcher → `STAGE-2` look-dev artist → `STAGE-4` 3D/shader/audio crafter → `STAGE-7` steward → `STAGE-8` optimiser). When Stage `N` completes and Stage `N+1` is executed by a **distinct contributor** (`fromAuthor != toAuthor`), `?to dependsOnObjective ?from`, passes `STAGE-5`/`STAGE-6` on **Attempt 1**, and **Stage `N` was not reopened**:

* **Both** upstream and downstream contributors earn a **Clean-Baton Bonus (`+25 pts` capped per unique `(from, to)` stage boundary, max `<= 100 pts` per asset)** and increment `cleanHandoffCount`.
* **Four Standardized `synthg:CreativeBriefPacket` Templates** (universal header `{ packet_kind, from_did, to_did, locked_inputs_digests[], do_not_break_invariants[], known_risks_and_open_questions[], target_metrics_bps{}, packet_sha256 }`):
  1. **`ResearcherToConceptArtist` (`STAGE-1 → STAGE-2`):** SI morphometrics, anatomy/silhouette callouts, phenological states, grey-card photo tags, TK/BC sensitivities, licensing URI.
  2. **`ConceptArtistTo3DShaderTd` (`STAGE-2 → STAGE-3/4`):** Locked orthographic turnarounds + `targetArtViewSha256`, `CreativeIntentProfile`, `VisualTriageProfile`, `ArtBible` `.emf`/AgX swatches, key/fill/rim EV/CCT, wetness/wear grid, part-count `islandCount`, `SKL2` motion sheet.
  3. **`LookDevToOptimiser` (`STAGE-4 → STAGE-8`):** Immutable open-master `.10d` SHA-256, texel density tiers, do-not-decimate mask, raymarch/VGPR hotspots, `AREF`/`IOVR`/`INST` candidates, LOD switch distances, budget profile, baseline screenshots.
  4. **`BuilderToSoundDesigner` (`STAGE-4/6 → .qac`):** Material acoustic IDs & moisture map, geometry bounds & Stage-1 RIR refs, `XPBD`/`SKL2` contact cue IDs + flicks timing, falloff bounds, Strouhal wind/weather envelope, speaker-labeled script & Layer-4 ducking target (`>= 6 dB`).

### 3.2 Solo Creator Fairness: `PeerReviewPool`, `M2_Provisional` & `PeerSpecHandoff`

Solo indie creators and community researchers are never trapped behind team-only gates:

* **Reciprocal Cross-Studio `PeerReviewPool` (`synthg:PeerExchangeAttestation`):** Opt-in randomized server-side matching across independent solo creators (`reviewer.did != author.did`, optional double-blind rubric, conflict/TK-BC opt-out) for `M2`/`M3` attestations, `art.steward_lock`, and Dailies. Anti-Sybil guard (`HACK-08`): cap pairwise `(author, reviewer)` credit at `<= 2` attestations per 90 days, reject any 2-cycle (`A→B→A`) or 3-cycle (`A→B→C→A`) for `M3` / `Tier6CommonsSteward`, and require `>= 2` established distinct stewards for `EcosystemLeague` ratification. Reviewing 1 peer asset boosts queue priority (non-coercive; never bans creators who pause).
* **`M2_Provisional` (Solo Deterministic Tier):** Clears all `STAGE-5`/`STAGE-6` checks + independent AI `BreakerAudit` (clearly labeled *Deterministic Self-Published M2*, accepted for `Tier3Practitioner`). `M3` Commons Seals continue to require an independent natural-person `did:qi` attestation via studio steward OR `PeerReviewPool`.
* **`PeerSpecHandoff` (`+25 pts` cap):** Lets solo creators earn handoff bonuses when handing a crisp `CreativeBriefPacket` to an external `PeerReviewPool` reviewer or `BreakerAudit` that passes Attempt 1.

### 3.3 Explicit Human+AI `RoleAttribution` & Track Weighting Firewall

Every verified objective records `synthg:RoleAttribution` entries (`contributionShareBps` sum `<= 10000`). **AI throughput never inflates human `DirectCraft` mastery:**

| `contributionRole` | Track Receiving Mastery Pts | `DirectCraft` Count? | AI `LeagueNetPts`? |
| :--- | :--- | :---: | :---: |
| `DirectCraft` (human) | Primary craft track (`HoloGeometry`, `SpectralShaders`, etc.) at `100%` share | **Yes** | No |
| `CreativeDirection` (human) | `TrackLookDevTargetArt` or `TrackStewardshipReview` (*Directed* facet) | **No** | No |
| `ResearchCuration` (human) | `TrackResearchOntology` | **No** | No |
| `StewardReview` (human) | `TrackStewardshipReview` | **No** | No |
| `AssistedExecution` (AI) | **0 bps** to human `DirectCraft` mastery | **No** | **Yes** (slashed + League) |
| `BreakerAudit` (AI) | **0 bps** to human mastery | **No** | **Yes** (Breaker League) |

* **Four Non-Slashing "Human Direction of AI" Micro-Recognitions:** `ClearBriefCredit` (`+20` cap, AI passes Attempt 1 from crisp human brief), `PrecisionDailyPinCredit` (`+15` cap, pin resolves blocker in 1 pass), `SentinelEyeCredit` (`+25` cap, human catches False-Done Escape at `STAGE-7`), and `BurstToCraftCredit` (5-step `synth_colab` remediation completed).
* **Transparent Co-Creation Badges** on every `ReleaseMilestone` credits reel & `CraftPortfolioBundle`: `Direct`, `Co-Crafted`, `Directed-AI`, or `Curated-Archive`.

### 3.4 Non-FOMO Cooperative `StudioExpedition` (`OpenCommons` | `StudioOnly`)

Time-boxed collective campaigns track a **shared community progress bar** (never individual human leaderboards) with `participationScope: "OpenCommons" | "StudioOnly"` so solo creators can join directly from their personal sanctuary:

* **Substantive Contribution Floor:** `>= 1` verified contribution (`>= 40 base_pts` or `>= 1` completed `M2`/`M3` / Dailies pass review) earns the *Live Expedition Seal* (smaller contributors still receive full `ProgressPts` + credits reel listing).
* **72-Hour In-Flight Grace Window:** Objectives at `>= 5000 bps` checkpoints before `window_end_unix` get 72 hours after close to finish for the Live Seal.
* **Evergreen Fallback Rule:** After close, a dedicated **`{expedition_id}:archival-edition`** seal remains permanently earnable.

---

## 4. Exploration Sandboxes, Intra-Stage Checkpoints & Valid Negative Findings

To eliminate the all-or-nothing cliff on multi-hour creative/engineering tasks and encourage honest experimentation:

### 4.1 Explicit Attempt Intent (`synthg:attemptMode`)

| Mode | Behaviour | Token Accounting | Slashing |
| :--- | :--- | :--- | :--- |
| **`DraftCheckpoint`** | Advisory dry-run updating progress bars & Next-Tier Hints | Counted inside `AttemptSeries` cumulative total (AI capped at `max_exploratory_attempts = 2` free before `TokenChurnViolation` applies) | Never triggers `PrematureCompletionViolation` |
| **`HypothesisProbe`** | Structured experiment with **pre-registered `hypothesis_statement_sha256`** | Metered against `explorationBudgetTokens <= 50%` of `parTokenBudget` (hard cap prevents budget-laundering) | Exempt from `TokenChurnViolation` within `explorationBudgetTokens` |
| **`FinalClaim`** (`claimedComplete = true`) | Full `STAGE-5`..`STAGE-9` verification, escrow vesting & awards | Cumulative `AttemptSeries` total vs. `parTokenBudget` | Full AI slashing taxonomy active |

### 4.2 Intra-Stage Micro-Checkpoints (25 / 50 / 75 / 100%)

Long objectives (`base_points >= 100`) may declare 3–4 deterministic `checkpoints` whose `weight_bps` sum to `10000` so human creators get crisp, verifiable flow-state feedback during multi-hour craft sessions.

### 4.3 Verified Negative Findings (`synthg:VerifiedNegativeFinding`)

In science, licensing, and optimisation, proving an approach does **not** work saves huge downstream effort. When a contributor documents a **reproducible negative finding** backed by a pre-registered `hypothesis_statement_sha256`, hashed proof bundle, and **Steward/peer reproducibility sign-off** (`values:Verified`):

* Awards **`25%` of objective `base_points` (capped at `40 pts` per finding)** as `ResearchIntegrityCredit`,
* **Anti-Farming & AI League Exclusion (`HACK-09`):** `negativeFindingHypothesisClass` is restricted to a closed 6-class SHACL enum (`VerifiedNegativeFindingShape`: `ShaderPrecisionLimit`, `PhysicalInfeasibility`, `LicensingIncompatibility`, `MemoryBoundExceeded`, `BiologicalTaxonConflict`, `NumericalInstability`), maximum **`1` paid finding per distinct class** and **`<= 50%` of objective `base_points` (or `<= 80 pts`) total per objective**, with independent non-self `HumanAttestation` sign-off. **`ResearchIntegrityCredit` grants `0` positive points to AI `ModelProcessAgent` Provenance League `netYieldPer10kTokens`** (honest-abstention zero-slash protection only).
* Waives `TokenChurnViolation` within `explorationBudgetTokens`,
* Counts toward the *Dead-End Cartographer / Scientific Honesty* award.

---

## 5. Quest Chains, Chapters & Multi-Horizon Pacing

To prevent infinite-backlog fatigue on large worlds, Missions organize work into three autonomous, non-coercive horizons:

1. **Session Focus Goal (15–90 min):** Creator voluntarily pins 1–3 objectives/checkpoints; finishing triggers a calm Session Recap (zero guilt if unfinished).
2. **Chapter / `QuestChain` (`synthg:QuestChain`):** Ordered thematic arcs inside a Mission:
   * ***Chapter 0: First Spark* (~15 min cold-start, `StarterFirstSpark`, [`examples/starter-first-spark.q42.yaml`](examples/starter-first-spark.q42.yaml)):** 3-step scaffold (`brief + ref → 1 .10d v2 prop → preflight + pin = 100 pts + First Spark Bronze badge`). No manual `bps` editing required.
   * *Chapter 1: The Three-Piece Golden Slice* (reframes WP-6.3's 3-Piece Golden Visual Benchmark Gate as an exciting **Act I Milestone**!).
   * *Chapter 2: Riparian Canopy & Hydrology*
   * *Chapter 3: Fauna & Spatial Acoustics*
   * *Chapter 4: Living Chronicle Master*
3. **Release Milestone (`synthg:ReleaseMilestone`):** Packages verified `M2`/`M3` assets into a sealed `.hmc`/`.qap` release receipt with an auto-assembled **Attribution & Craft Credits Reel** honoring every human contributor (`oc:ContributionProvenanceUnit`) and verified AI model revision, plus **Co-Creation Provenance Badge** (`Direct` / `Co-Crafted` / `Directed-AI` / `Curated-Archive`).

### 5.1 Mid-Project Scope Changes (`synthg:ScopeEpoch`)

* Newly added mid-flight mandatory objectives prefer a **`vNextExpansionGroup`** (optional for `v1`, mandatory for `v2`).
* When an in-place scope change is required, bump `scope_epoch` (`v1 → v2`) and render dual non-shocking bars (*"Original v1 Scope: 90% (9/10)"* + *"Added v2 Scope: +2 objectives"*).
* Removed verified objectives become `DeprecatedAfterVerification` — **100% of human earned `ProgressPts` and Track points persist**.

---

## 6. Live "Next-Tier Delta" Coaching, Accessibility & Dual-Persona Studio UX

### 6.1 Three-Level Progressive Disclosure & Plain-Language Display (`synth.studio.display-format/v1`)

Raw integer ledger units remain canonical on disk, while UI surfaces (including post-"Done" `DeliveryScorecard`s from [Doc 13 §3.4](13-visual-guidance-cards-behaviors-and-scorecards.md)) use a plain-language display layer with 3 disclosure levels (**Level 0 Intent** default percentages & 3 calm cards → **Level 1 Craft** checkpoints/profiles/AwardPacks/Toolkit Mastery pips → **Level 2 Ledger** opt-in exact `bps`/`MilliHz`/SHACL/SHA-256 & AI Ops Console):

| Ledger Unit | Raw Example | Plain-Language Display (Level 0/1) | Level 2 Tooltip |
| :--- | :---: | :--- | :--- |
| `bps` | `8668` | `86.7%` (`0.8% below Gold`) | `8,668 / 10,000 bps` |
| `MilliHz` | `1800` | `1.8 flashes/s (safe: under 3/s)` | `1,800 MilliHz` |
| `Us` | `16666` | `16.7 ms (~60 fps smooth)` | `16,666 µs p95` |
| `MilliLsb` | `250` | `0.25 shade step (invisible seam)` | `250 milli-LSB` |
| `MilliEv` | `750` | `0.75 stop brightness shift` | `750 milli-EV` |
| `Um` | `800` | `0.8 mm wall` | `800 µm` |
| `MilliDbtp` | `-1000` | `-1.0 dB peak headroom` | `-1,000 milli-dBTP` |
| `X100` | `3800` | `38× more compact` | `3,800 x100` |

### 6.2 WCAG 1.4.1 Colour-Blind-Safe Dry-Run Checklist & Rarity Shapes

* **Dry-Run Status (never colour-only):** `✓ Ready` (solid circle), `◐ Almost there` (half-ring), `▲ Needs attention` (triangle outline), `○ Not started` (dotted ring).
* **Award Rarity Shapes:** `Bronze` (Circle), `Silver` (Hexagon), `Gold` (8-point seal), `Platinum` (Diamond star), `StewardDistinction` (Laurel crest) — always paired with a text label, `plainLanguageSummary`, `whyItMatters`, `howToEarnHint`, and `badgeAltText`.
* **Keyboard, Screen-Reader & Reduced Motion:** `Tab`-focusable `.10d` Trophy Cards & `256×256` A/B crops; `aria-live="polite"` Meso announcements; `prefers-reduced-motion` freezes rotating `.10d` trophies to crisp static orthographic views.

### 6.3 Three-Tier Calm Celebration Architecture (Harding `< 3.0 Hz` Safe)

| Tier | Trigger Examples | Default Studio Cue | Focus / Zen Mode |
| :--- | :--- | :--- | :--- |
| **Micro** | Checkpoint hit, probe green | Quiet inline progress fill + dot (no toast) | Silent inline dot |
| **Meso** | Stage done, Clean Baton, Bronze/Silver/Gold | Non-modal corner card (auto-dismiss 4s, no flashing) | Batched in session recap |
| **Macro** | `M3` Seal, Platinum Award, Mastery Rank Up, Mission Done | Inspectable `.10d` Trophy Card + Target-Art vs. Final card + credits receipt | Held in Summary Drawer |

### 6.4 Strict Dual-Persona Workspace Split

* **Human Craft Studio (Default for `did:qi` creators):** *7-Discipline Craft Constellation*, *Active Missions & Chapters*, *Handoff Inbox*, *Next-Tier Coaching Hints*, and *Interactive `.10d` Trophy Shelf*. **Zero slashes, zero quarantine badges, zero token-shaming.**
* **AI Operations & Provenance Console (Operator / Architect View):** *7-Domain Provenance League*, *4-Axis Pareto Frontier*, *Slash & Escape Root-Cause Inspector*, *Three-Strike Quarantine & Re-Qualification Queue*, and *DPO/GRPO Distillation Harvest*.
