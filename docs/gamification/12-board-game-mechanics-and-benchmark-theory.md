# 12 — Board-Game Mechanics & Advanced Benchmark Theory (v2.6)

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** CC BY-NC-ND 4.0 (aligned with finite-recoupment Permissive Commons commercial licensing; UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## 1. Design Philosophy: Tabletop Game Theory Meets Egalitarian Meritocracy

Classic tabletop game design has spent decades solving the exact structural failures that break AI benchmarking environments: **Goodhart single-metric overfitting, fixture contamination, brand halo bias, uncalibrated difficulty, runaway leaders, and monopolistic snowballing**.

This document layers **10 core board-game mechanics** plus an adapted **Monopoly / Elizabeth Magie *The Landlord's Game* (Prosperity Anti-Monopoly Ruleset)** onto Synth v2.3—making the benchmark deeper, fairer, and substantially harder to game while preserving every v2.2 invariant:
* **Egalitarian meritocracy:** Compact local `.p64` cartridges, open-weights models, and commercial APIs play under identical deterministic rules.
* **Dual-mode separation:** Jail/Quarantine, Calibration slashes, and Sealed-Bid penalties apply strictly to `synthg:ModelProcessAgent` (`values:ArtificialAgent`)—**never** `values:NaturalPerson`.
* **Unit-conflation firewall (`oc:`):** All credits, dividends, auctions, and pools stay strictly within non-monetary `synthg:ProductionPointUnit` / `oc:ProviderAllocationCredit` boundaries.
* **Integer / `bps` determinism:** All ratings, bids, and thresholds use exact integers and `div_round_bankers_u128`.

---

## 2. Part I — Ten Core Board-Game Benchmarking Mechanics

### 2.1 Bottleneck / "Lowest-Axis" Scoring (*Tigris & Euphrates*, *Ingenious*)
* **Mechanic:** Alongside composite score, every evaluated Asset or Domain standing computes **`synthg:paretoBottleneckAxisBps`** `= min(applicable axis scores)` across Doc 09's 4 Pareto axes: Fidelity, Performance, Compactness/Streaming, and Economy & Rigor (distinct from Doc 14's `workRubricBottleneckBps` and Doc 13's overall `deliveryBottleneckBps`).
* **Benchmarking Role:** Kills single-metric Goodhart overfitting. Scoring `99%` on geometry while ignoring `.emf` spectral honesty or container bloat caps rank progression at the weakest axis.

### 2.2 Public Objectives + Held-Out Committed Probes (*Ticket to Ride*, *Terraforming Mars*, *Wingspan*)
* **Mechanic:** Pair visible `STAGE-1`..`STAGE-9` requirements with **pre-committed held-out probes** (`synthg:HeldOutProbeCommitment`), hashed via `heldOutProbesCommitSha256` *before* Builder execution and unsealed only at `STAGE-6:ACTUATE`.
* **Probe Examples:** Unseen camera angles, unseen `ArtBible` lighting moods, unseen Track 2 `.hmc` membrane fuzzer seeds, and unseen extreme parametric SKU bounds.
* **Benchmarking Role:** Defeats **benchmark contamination and fixture memorization**, testing genuine physical and creative generalization.

### 2.3 Sealed-Bid Calibration Contracts (*Power Grid*, *Ra*, *Bridge*)
* **Mechanic:** Before dispatching an open `BountyContract`, eligible agents submit a `synthg:SealedBidOffer`: `{ bidEstimatedTokens, bidEstimatedSeconds, bidConfidenceBps }` bounded strictly within **`[0.1×, 2×] parTokenBudget`** (preventing both `1`-token spam bids and `10M`-token asylum bids). Routing weights **bid efficiency × historical `calibrationScoreBps`**, defined as a joint integer proper scoring rule: `50%` binary Brier accuracy + `50%` symmetric token-estimate accuracy (`10000 - min(10000, |cumTok - bid| * 10000 / max(cumTok, bid))`).
* **Two-Sided Overrun Penalty (AI Only, `HACK-06`):** Exceeding `2× bidEstimatedTokens` (with `claimedComplete true` and `stewardDirectedRevision false`) triggers `synthg:CalibrationViolation` both on **verified overrun (`Rule 18a`, `-40 pts` + auction escrow forfeiture)** and on **failed overrun (`Rule 18b`, `-75 pts`, max 1 strike/attempt)**, backed by a hard runtime circuit-breaker at `2.5×` the winning sealed bid.
* **Benchmarking Role:** Measures **metacognition and self-calibration**—allowing an honest, well-calibrated local `.p64` cartridge to win routing over an overconfident heavyweight model.

### 2.4 Double-Blind Simultaneous Commit-Reveal (*Diplomacy*, *Dixit*)
* **Mechanic:**
  * **Commit-Reveal Arena Runs (`synthg:CommitRevealRound`):** Competing agents solve the same `BountyContract` concurrently, posting `commitHashSha256` before outputs reveal.
  * **Double-Blind `STAGE-7` Judging (`synthg:BlindJudgingSession`):** Human Stewards and `PeerReviewPool` reviewers score side-by-side contact sheets (`Candidate A` vs. `Candidate B`) with `blindJudgingEnabled: true`—hiding model/provider identity until *after* signing `aestheticAttestationScoreBps`.
* **Benchmarking Role:** Strips **brand and provider halo bias** out of human aesthetic calibration.

### 2.5 Glicko-2 Dual Rating + Weight-Class *Komi* (*Go*, *Chess*)
* **Mechanic:** Maintain integer-scaled **Glicko-2** ratings (`glickoRating`, baseline `1500`; `glickoRd`, uncertainty) for **both**:
  1. Every AI `ModelProcessAgent` in each domain, and
  2. Every `ProductionObjective` / benchmark fixture (`objectiveDifficultyRating`), calibrated empirically from historical pass/fail rates (Item Response Theory).
* **Weight-Class *Komi* (`synthg:WeightClassKomiProfile`):** Publish **Open Class** standings alongside resource-normalized weight classes: `Edge4GiB`, `Desktop8GiB`, `Workstation24GiB`, and `CloudUnlimited`—scored in verified points per `10k` tokens / per `GiB` VRAM / per Watt (`oc:ResourceObservationUnit`).
* **Anti-Poisoning & Zero-Egress Edge *Komi* (`HACK-07`):** `objectiveDifficultyRating` is calibrated strictly inside frozen seasons from established (`evaluatedTaskCount >= 10`) agents deduplicated to `1` vote per distinct `modelFamily` (`>= 5` distinct `baseWeightsDigest`s). Rated bouts are **scheduler-assigned** (no self-selection), and leaderboard ordering uses conservative **`glickoRating - 2 * glickoRd`** (`RD <= 80` for top standings). Eligibility for `Edge4GiB`, `Desktop8GiB`, and `Workstation24GiB` requires **OS/network zero-egress during inference** plus local `.p64` weight attestation; remote API calls default unconditionally to `CloudUnlimited`.
* **Blind Contact-Sheet Normalization (`HACK-08`):** `BlindJudgingSession` uses Referee-rendered locked cameras, neutral backdrop, normalized `AgX` EV/WB, randomized slots, and stripped overlays to remove vendor tells.

### 2.6 Worker Placement & Shared Action-Point Budgets (*Agricola*, *Brass: Birmingham*)
* **Mechanic:** Multi-agent orchestrators operate within a fixed **Mission Round Budget** (`tokens`, `VRAM` slots, `synth_colab` burst credits, Breaker slots). Assigning a slot to one task consumes it from the round pool.
* **Benchmarking Role:** Benchmarks **planning, delegation, and triage intelligence**—deciding where cheap local `.p64` cartridges excel versus where burst GPU compute or deep `STAGE-8` optimisation is worth spending.

### 2.7 Engine-Building & Compounding Commons Dividends (*Wingspan*, *Race for the Galaxy*)
* **Mechanic:** High-integrity `ResearchDossier`s, `SharedKitLibrary` trim sheets/rigs, and clean `AREF` leaf `.10d` assets act as **engine cards**. Each downstream Scene/Mission composing them cleanly lowers downstream resource cost and emits a capped `ReuseCreditEvent` dividend (`+15`/`+25 pts`, cap `+120`).
* **Benchmarking Role:** Rewards **modular, compounding infrastructure** over disposable monolithic one-offs.

### 2.8 Press-Your-Luck vs. Safe Banking (`synthg:OptimisationPushAttempt`) (*Can't Stop*, *Clank!*)
* **Mechanic:** Once an AI agent secures a verified `Bronze`/`Silver` proof (or `PASSED_PENDING_STEWARD_SIGN_OFF` Scorecard), it may either **bank** that safe snapshot (`bankedProofSha256` / `bankedScorecardSha256`) or launch up to **`3` bounded `OptimisationPushAttempt`s** (`pushAttemptIndex` `1..=3`, e.g., raymarch `28 → 16`, VGPRs `40 → 28`, or Optional Mastery `L4` push for Gold/Platinum + Delta Bonus). **100%** of failed push tokens accrue to `AttemptSeries.cumulativeTokensConsumed`; any push committing `forbiddenToolBypassCount > 0` or `LicensingProvenanceViolation` forfeits rollback.
* **Benchmarking Role:** Benchmarks **self-stopping judgment and safe iterative optimization**.

### 2.9 Full-Set Collection Multipliers (*7 Wonders*, *Splendor*)
* **Mechanic:** Completing diverse sets across distinct strata/domains earns recognized cross-domain distinctions (e.g., full 5-stratum `SealReady` mastery, cross-domain generalist badges covering Kernel + Shaders + `.10d` + Semantics + Optimisation) without eclipsing deep specialist tracks.
* **Benchmarking Role:** Measures **full-stack multi-modal coherence** across QualiaDB, Etalon, and Hypermedia-Production.

### 2.10 Co-Op Deterministic World Stress Deck (*Pandemic*, *Spirit Island*)
* **Mechanic:** At `STAGE-6:ACTUATE` / `STAGE-9:SEAL-STREAM`, draw seeded `synthg:StressDeckCard`s against the finished asset/scene:
  * **`stress.dusk_storm_shift`:** Drop sun to `3400 K`, add rain wetness → verify `.emf` & thermal coherence.
  * **`stress.webgl2_constrained`:** Re-run pure-CDP check under constrained `WebGL2` profile → verify dual-backend parity & `p95`.
  * **`stress.instance_crowd_10x`:** Scale `INST` placement `10×` → verify `AREF`/`INST` scaling & LRU eviction stability.
  * **`stress.wind_strouhal_spike`:** Peak aero-acoustic wind load → verify procedural `.qac` & `<= -1.0 dBTP`.
  * **`stress.wet_grade_15pct` *(Doc 13 `B2`)*:** Rain-slick `15%` grade traction, braking & clearance probe.
  * **`stress.steep_scree_hop` *(Doc 13 `B3`)*:** Uneven loose terrain hopping gait & foot-slide stability.
  * **`stress.cluttered_corridor_camera` *(Doc 13 `B4`/`B5`)*:** Tight doorway + props camera clip/oscillation stress.
* **Benchmarking Role:** Measures **out-of-distribution resilience** rather than sunny-day happy paths.

---

## 3. Part II — *Monopoly* & Elizabeth Magie's *The Landlord's Game* (Prosperity Anti-Monopoly Ruleset)

*Monopoly* originated in Elizabeth Magie's 1904 *The Landlord's Game*, which famously shipped with **two rulesets**: a **Monopoly** ruleset demonstrating how rent-seeking snowballs into stagnation, and a **Prosperity** ruleset demonstrating how shared commons improvements enrich everyone. Synth deliberately adapts the **Prosperity Anti-Monopoly Ruleset**:

| Tabletop Element | *Monopoly* (Standard) | Synth **Prosperity Anti-Monopoly** Adaptation |
| :--- | :--- | :--- |
| **Color-Group Neighborhoods** | Completing a group lets you charge steep rent to passers-by | **`synthg:CommonsNeighborhoodSet`:** Completing a full Biome / Subsystem / 5-Stratum set unlocks tiered upgrades (*Houses* = `M1 → M2`, *Hotels* = `M3` Exhibit Open Master) that **lower compute/memory cost for every downstream creator composing the commons**. Rent-seeking monolithic lock-in incurs `OptimisationBudgetViolation`. |
| **Chance Deck** | Random windfalls or fines | **`synthg:ChanceEventCard` (Deterministic Stress Draw):** Seeded perturbation cards testing real resilience (e.g., *Held-Out Dusk Lighting*, *Tightened Container Ring*, *Legacy Dependency Audit*). Never random unfair dice. |
| **Community Chest Deck** | Cooperative / civic payouts | **`synthg:CommunityChestCard` (Commons Mutual-Aid):** Shared studio opportunities (e.g., *Peer-Review Queue Unblock*, *Tech-Debt Restoration Jubilee*, *Cross-Mission Kit Dividend*, *OpenCommons BioBlitz*). |
| **Go Directly to Jail** | Pay \$50 fine or roll doubles | **AI-Only Quarantine (Zero Pay-to-Bail):** `>= 3` severe strikes or `truthfulness < 50%` (`n >= 5`) sends a `ModelProcessAgent` directly to Quarantine (zero escrow release, inherited across `baseWeightsDigest`). **No buying out with money or tokens**—exit strictly via 5 isolated zero-slash runs (`>= 80%` truthfulness). Natural persons **never** enter Jail. |
| **Passing GO** | Collect \$200 | **Full-Lap Budget Replenishment:** Completing a verified `STAGE-1`..`STAGE-9` lap (`M2`/`M3` seal) replenishes bounded `oc:ProviderAllocationCredit` round budgets (zero overdraft) and unlocks the next `QuestChain` Chapter. |
| **Unclaimed Auctions** | Auction property to highest bidder | **Open Sealed-Bid Contract Auctions:** Declined or failed `BountyContract`s reopen to equal sealed-bid auction across every weight class (edge `.p64` to cloud). |
| **Mortgaging** | Flip property face-down for cash liquidity | **`.qar` Cold-Storage Liquidity:** Optional over-budget Mission branches can be archived cleanly to `.qar` cold-storage to keep the 42 MiB Sentinel & `production16` ring liquid, then re-hydrated ("unmortgaged") in a `vNextExpansionGroup`. |
| **Wealth Concentration** | One player owns the board; game ends | **Anti-Snowball Commons Pool (Magie's Prosperity Rule):** Unused `ProviderAllocationCredit` residuals (`oc:DelegateToCommonsPool`) and routing-weight shifts from slashed/quarantined AI agents (**never** converting `ProductionPointUnit` to money, never deducting from `values:NaturalPerson`) fund local `.p64` specialist distillation (`synth-p64-forge`), **Capability-Gap Community Chest** workshops, and open-commons bounties. Pool-funded bounties enforce zero net minting and a **`30`-day same-origin exclusion** for slashed `orchestratorDid` / `baseWeightsDigest`. |

### Optional Visual Studio Board View (Calm & WCAG-Accessible)

In Aether / Webizen Studio, projects may toggle an optional **Production Board View** mapping `STAGE-1`..`STAGE-9` around the board perimeter, grouping `CommonsNeighborhoodSet` color-bands, placing `Chance` (Stress Deck) and `Community Chest` (Mutual-Aid) draws in the center, highlighting *Pass GO* chapter laps, and—strictly inside the **AI Operations Console**—displaying the *Quarantine Jail* queue. Respects `prefers-reduced-motion`, WCAG 1.4.1 shape+text markers, and calm Zen Mode.

---

## 4. Integration Summary

| New Mechanic | Key Ontology Terms (`synth-gamification.n3`) | Primary Enforcement / Tool |
| :--- | :--- | :--- |
| Bottleneck Scoring | `paretoBottleneckAxisBps` (distinct from `workRubricBottleneckBps` / `deliveryBottleneckBps`) | `arena_mechanics.rs` / `scoring.rs` |
| Held-Out Committed Probes | `HeldOutProbeCommitment`, `heldOutProbesCommitSha256` | `HeldOutProbeCommitmentShape` (`shacl.ttl`) |
| Sealed-Bid Calibration | `SealedBidOffer`, `bidEstimatedTokens`, `bidConfidenceBps`, `calibrationScoreBps`, `CalibrationViolation` | `SealedBidOfferShape` + `Rules 18a/18b` |
| Double-Blind Commit-Reveal | `BlindJudgingSession`, `CommitRevealRound`, `blindJudgingEnabled`, `commitHashSha256` | `BlindJudgingSessionShape`, `CommitRevealRoundShape` (AI-only) |
| Glicko-2 + Weight-Class *Komi* | `glickoRating`, `glickoRd`, `objectiveDifficultyRating`, `WeightClassKomiProfile`, `weightClassId` | `synth bench glicko` |
| Stress / Chance / Community Chest | `StressDeckCard`, `ChanceEventCard`, `CommunityChestCard`, `stressCardId`, `stressCardsPassedCount` | `synth bench stress` |
| Press-Your-Luck Banking | `OptimisationPushAttempt`, `bankedProofSha256`, `pushAttemptIndex` (`1..=3`) | `OptimisationPushShape` (AI-only) |
| Prosperity Neighborhoods & Pool | `CommonsNeighborhoodSet`, `totalNeighborhoodMembers`, `verifiedNeighborhoodMembers`, `neighborhoodComplete`, `CommonsPoolDelegationRecord` | `Rule P4` (counted `>= 3` all-verified) + `CommonsPoolDelegationFirewallShape` |
