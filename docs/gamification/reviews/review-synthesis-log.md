# Multi-Specialist Review & Integration Synthesis Log

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** CC BY-NC-ND 4.0 (aligned with finite-recoupment Permissive Commons commercial licensing; UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## Round 1 Synthesis — v2.0 → v2.1 (2027-01-02)

Three independent specialist agents audited all 15 v2.0 files: **Adversarial Auditor (`ADV-01`..`ADV-10`)**, **Gamification Systems Designer (`GAM-REC-01`..`GAM-REC-09`)**, and **Creative Production Specialist (`CP-01`..`CP-10`)** — **29 findings total**.

### Adversarial Auditor (`ADV-01`..`ADV-10`)

| ID | Severity | Finding Summary | Disposition & Target Files |
| :--- | :---: | :--- | :--- |
| `ADV-01` | Critical | `CompletionBps(P)` integer truncation bug, missing Scene→Asset roll-up, `QualityMultiplierBps` domain starvation, `u128` overflow & missing higher-is-better delta formula | **Integrated:** Fixed `u128` formula & strict seal check in `02`; proportional `|D_app|` tiers in `03`; higher-is-better + cap in `09`; `10000 bps` scene weights in `mission-and-awards.q42.yaml` |
| `ADV-02` | Critical | SHACL fail-open missing `sh:minCount 1`, fail-closed `sh:hasValue` paralysis on base `DeterministicProofBundle`, RDFS domain collisions (`profileBudgetCompliant`, `hasAsset`), ShEx exact `rdf:type` | **Integrated:** Scoped proof subclasses + `sh:minCount 1` per scoped shape, `claimedComplete true` guard, `H6MasterReceipt` split, `gateAsset`, `EXTRA rdf:type` in `n3`/`shex`/`shacl.ttl` |
| `ADV-03` | Critical | Per-attempt token reset / `claimedComplete=false` farming, `parTokenBudget` sandbagging, micro-objective splitting, Rule 4 mismatch | **Integrated:** `AttemptSeries` cumulative accounting, `max_exploratory_attempts = 2`, Steward/Baseline par budgets, stage base-point conservation, weight-gated rolling windows, tiered Rule 4 (`02`, `05`, `n3`, `scoring-rules.n3`) |
| `ADV-04` | Critical | DOM telemetry spoofing, unmodeled/unsigned `BenchmarkEnvironmentFingerprint`, `Unknown` energy Pareto shield | **Integrated:** Trusted host CDP cross-check + nonce/HMAC, full fingerprint properties & canonical cohorts, conservative `Unknown` Bronze cap & Pareto dominance (`03`, `08`, `09`, `n3`, `shacl.ttl`) |
| `ADV-05` | Critical | Unauthenticated `EcosystemLeague` scope, `2.625×` multiplier laundering, overlapping award stacking, missing award props & N3 rules | **Integrated:** Post-multiplier capped bonuses, `MissionLocal`/`ProjectWide` league firewall, `<= 500 pts`/bundle cap, `maxGrantsPerRecipient`, `EcosystemLeague` ratification SHACL guard, positive N3 award rules (`02`, `04`, `n3`, `shacl.ttl`, `scoring-rules.n3`, `yaml`) |
| `ADV-06` | High | 1-byte cartridge-hash Breaker self-review, bug-planting farming, lazy `M0`/`M1` rubber-stamping, Quarantine whitewashing, unmodeled `AdversarialChallenge` | **Integrated:** `AND` independence rule + SHACL disjoint guard, `20%` pairwise cap, `+10 pts` deferred honest-pass vesting, `10%` `M0`/`M1` spot-check, `baseWeightsDigest` Quarantine inheritance (`02`, `05`, `n3`, `shacl.ttl`) |
| `ADV-07` | High | Missing SHACL human-protection & `M2`/`M3` guards, 1-strike instant Quarantine, multi-strike multiplication, missing `spectralAcousticCoherenceBps`/4-view/`dfmWatertight` checks, blank-node Sentinel hazard | **Integrated:** Added `NaturalPersonNoWarningMarkerShape`, `NaturalPersonNoLeagueShape`, `MaturityStewardGateShape`, hardened `HumanAttestationShape`, `dfmWatertight`, Skolemized idempotent N3 rules, `evaluatedTaskCount >= 5` guard, cycle detection (`06`, `n3`, `shacl.ttl`, `scoring-rules.n3`) |
| `ADV-08` | High | Survival window commit-spam/no-op sim flushing, cliff-edge commit 26, unmodeled `EscrowLedgerRecord` | **Integrated:** Dual-condition survival (`72 h` time-lock + `25` substantive commits/distinct-seed sims), `PostWindowRegressionSlash`, `SupersededWithoutDefect`, full `EscrowLedgerRecord` schema (`02`, `05`, `n3`, `shacl.ttl`) |
| `ADV-09` | High | `MHz` vs `MilliHz` $10^9\times$ SI bug, `camelCase`/`snake_case` split-brain (`uses_legacy_hex_color_fallback` vs `usesLegacyHexFallback`), undeclared props, placeholder SHA-256 | **Integrated:** Renamed to `MilliHz`, unified canonical naming rule, declared all missing props in `n3`, added `^[0-9a-f]{64}$` checks & fixture SHA-256 digests (`01`, `03`, `04`, `08`, `n3`, `shacl.ttl`, `yaml`) |
| `ADV-10` | High | Brittle global visual/geometric thresholds & 1-px noise / hidden-pebble Goodhart exploits | **Integrated:** 8 `VisualTriageProfile` contexts + anti-Goodhart frustum weighting & low-pass variance in `11`, `03`, `08`, `scoring-rules.n3` |

### Gamification Systems Designer (`GAM-REC-01`..`GAM-REC-09`)

| ID | Impact | Recommendation Summary | Disposition & Target Files |
| :--- | :---: | :--- | :--- |
| `GAM-REC-01` | High | 7 Human Craft Discipline Tracks, 6-tier zero-decay mastery curve, missing human SHACL guards | **Integrated:** `10`, `01`, `n3`, `shacl.ttl` |
| `GAM-REC-02` | High | Clean-Baton `StageHandoff`, `RoleAttribution`, `StudioCrew`, non-FOMO `StudioExpedition` | **Integrated:** `10`, `02`, `n3`, `shex`, `yaml` |
| `GAM-REC-03` | High | 4 new award archetypes (`ProgressiveLadder`, `Restoration`, `Stewardship`, `Discovery`) | **Integrated:** `04`, `n3`, `shex`, `shacl.ttl`, `yaml` |
| `GAM-REC-04` | High | Composable criteria DSL, reusable `AwardPack`s & positive N3Logic grant rules | **Integrated:** `04`, `06`, `scoring-rules.n3`, `yaml` |
| `GAM-REC-05` | High | Fix `CompletionBps` bug, derive points from `1000`-pt pool × archetype `weight_bps`, cap bonus inflation | **Integrated:** `02`, `03`, `04`, `09`, `yaml` |
| `GAM-REC-06` | High | Exploration sandboxes (`attemptMode`), intra-stage micro-checkpoints, `VerifiedNegativeFinding` credit | **Integrated:** `10`, `02`, `n3`, `yaml` |
| `GAM-REC-07` | High | Live Next-Tier Delta hints, pre-flight Dry-Run drawer, 3-tier calm celebrations, Dual-Persona Studio UX | **Integrated:** `10`, `07` |
| `GAM-REC-08` | Medium | `QuestChain` Chapters (3-Piece Gate as Chapter 1 win), Session Focus Goals, `ReleaseMilestone` credits reel | **Integrated:** `10`, `09`, `n3`, `shex`, `yaml` |
| `GAM-REC-09` | Medium | Stage-scoped proof subclasses & Complexity-Tier asset point pools (`TierS`–`TierXL`) | **Integrated:** `02`, `n3`, `shacl.ttl`, `yaml` |

### Creative Production Specialist (`CP-01`..`CP-10`)

| ID | Impact | Recommendation Summary | Disposition & Target Files |
| :--- | :---: | :--- | :--- |
| `CP-01` | High | Stage-1 `ResearchDossier` 6-facet rubric (incl. TK/BC Notices) & cross-asset reusability bonus | **Integrated:** `11`, `02`, `n3`, `shex`, `yaml` |
| `CP-02` | High | Scene/Mission `ArtBible`, 4 look-dev study plates & image-gen iteration provenance | **Integrated:** `11`, `02`, `n3`, `shex`, `yaml` |
| `CP-03` | High | `CreativeIntentProfile` (5 regimes) fixing global photorealism lock-in | **Integrated:** `11`, `03`, `08`, `n3`, `shex`, `shacl.ttl`, `scoring-rules.n3`, `yaml` |
| `CP-04` | High | Technical art hygiene (texel density, UV distortion/pack/gutter/overlap, MikkT, pivot/grounding) | **Integrated:** `03`, `08`, `n3`, `yaml` |
| `CP-05` | High | Cross-LOD transition continuity, pop/luma shift, hysteresis & impostor PSNR | **Integrated:** `03`, `08`, `n3`, `scoring-rules.n3` |
| `CP-06` | High | Mandatory 5-step `synth_colab` burst-to-craft quarantine & remediation protocol | **Integrated:** `11`, `02`, `07`, `n3`, `scoring-rules.n3` |
| `CP-07` | High | Shot-to-shot lighting/EV/WB continuity & 4-layer spatial `.qac` soundscape A/V sync | **Integrated:** `11`, `03`, `08`, `n3` |
| `CP-08` | High | 4-Pass Art-Direction Dailies over `annotations.json` v2, A/B pin crops & Steward-Directed Revision exemption | **Integrated:** `11`, `02`, `07`, `n3`, `scoring-rules.n3` |
| `CP-09` | Medium | Living asset ROM calisthenics, foot-slide, secondary-motion passivity & FACS viseme sync | **Integrated:** `03`, `08`, `n3` |
| `CP-10` | Medium | 8 Creative Craft custom awards (research, ArtBible, silhouette, LOD, Colab, audio, dailies, style) | **Integrated:** `04`, `yaml` |

---

## Round 2 Synthesis — v2.1 → v2.2 (2027-01-02)

Three fresh Round 2 specialist reviewers audited all 18 v2.1 files: **Adversarial Auditor R2 (`ADV-R2-01`..`ADV-R2-07`)**, **Gamification Systems Designer R2 (`GAM-R2-01`..`GAM-R2-07`)**, and **Creative Production Specialist R2 (`CP-R2-01`..`CP-R2-07`)** — **21 additional findings**, all integrated cleanly into **v2.2** (total **50 recommendations** across 2 rounds!).

### Adversarial Auditor R2 (`ADV-R2-01`..`ADV-R2-07`)

| ID | Severity | Finding Summary | Disposition & Target Files |
| :--- | :---: | :--- | :--- |
| `ADV-R2-01` | Critical | SHACL empty-set `sh:disjoint` bypass on `breaker*`, existential `claimedComplete` dual-value bypass, missing `ResearchEvidence`/`TargetArt`/`AwardGrant` shapes, flat `250` cap vs per-tier caps, `qecpSignatureValid true` missing | **Integrated:** Full `minCount 1; maxCount 1` on `breaker*` + `claimedComplete` + `stewardDirectedRevision`, per-tier `sh:or` bonus caps (`40/75/120/180/250`), `repeatable` guard, `StewardshipAwardHumanOnlyShape`, `AwardGrantShape`, `ResearchEvidenceProofShape`, `TargetArtProofShape`, `HumanAttestationShape` `qecpSignatureValid true` (`shacl.ttl`) |
| `ADV-R2-02` | Critical | Self-approved `stewardDirectedRevision` waiver, untiered Rule 4, unbounded `VerifiedNegativeFinding` / `HypothesisProbe` farming | **Integrated:** `StewardDirectedRevisionGuardShape`, tiered `TokenChurnTier1/2/3Violation` N3 rules (`2–3×`, `3–5×`, `>5×`), `explorationBudgetTokens <= 50% par`, pre-registered hypothesis hash & max `1`/class/`50%` objective cap (`10`, `n3`, `shacl.ttl`, `scoring-rules.n3`) |
| `ADV-R2-03` | Critical | Rule P3 `CleanBaton` self-handoff/ping-pong loophole, Rule P2 self-commendation, Rule P1 proof verification, undeclared `Domain*`/`Track*`/P1–P3 terms & missing `.shex` shapes | **Integrated:** Declared all `Domain*`, `Track*`, `eligibleForAwardCode`, `authorizesGrantFor` in `n3`; hardened Rules P1–P3 + `StageHandoffShape` disjoint contributors; added 12 new `.shex` shapes |
| `ADV-R2-04` | Critical | `visualTriageProfile` bypass in Rule 15, unmodeled replacement metrics (`NocturnalLowKey`, `Stylized`, etc.), unrestricted `intentional_departures` | **Integrated:** `VisualTriageProfileEnumShape` (`sh:in` 8 values), `NocturnalLowKey` Rule 15 clause (`foregroundBlackVoidRatioBps`), declared replacement metrics in `n3`, deny-list on `intentional_departures` & profile inheritance (`11`, `n3`, `shacl.ttl`, `scoring-rules.n3`) |
| `ADV-R2-05` | High | Arsonist-firefighter `RestorationAward` self-fix, `ProgressiveLadder` double-payout, unpinned `AwardPack`, dummy `EcosystemLeague` ratification | **Integrated:** Anti-arsonist rule (`before_sealed_unix < campaign_start`, `before_author != after_author`), `highestTierGranted`/`tierIndex`, `AwardPackShape` (`strictly_tighter_only`), `ecosystemStewardDid disjoint authoredByDid`, `# EXAMPLE_FIXTURE_ONLY` (`04`, `n3`, `shex`, `shacl.ttl`, `yaml`) |
| `ADV-R2-06` | High | Self-mutating Rule C1 quadratic arena blow-up without cycle detection, Rule 12 clause 2 missing `n>=5` & 4 severe classes, missing Quarantine inheritance rule, missing Rule 1b CDP spoof & zero-delta annotation triggers | **Integrated:** Non-mutating `transitivelyDependsOn` + `hasDependencyCycle` (Kahn's sort preferred in Rust), `quarantineStrikesInRolling20` + `n>=5`, Rule 12b `QuarantineProbation`, Rule 1b (`hostCdpTelemetryMismatchBps`, `annotationResolutionDeltaBps`) (`scoring-rules.n3`, `05`) |
| `ADV-R2-07` | Med-High | `960` vs `1000` pt table drift, duplicate `### 3.3`, bonus cap distinction, hardcoded `25`-commit wording, stale `"5"` archetypes, `FidelityNonRegressed` guard, YAML `par_budget_source` | **Integrated:** Fixed across `README`, `01`, `02`, `04`, `05`, `06`, `07`, `09`, `yaml` |

### Gamification Systems Designer R2 (`GAM-R2-01`..`GAM-R2-07`)

| ID | Impact | Recommendation Summary | Disposition & Target Files |
| :--- | :---: | :--- | :--- |
| `GAM-R2-01` | High | First-15-min cold-start onboarding (`Chapter 0: First Spark`), 3-level progressive disclosure, `Tier1Seeker` pips | **Integrated:** Created [`examples/starter-first-spark.q42.yaml`](../examples/starter-first-spark.q42.yaml), updated `02`, `07`, `10`, `n3` |
| `GAM-R2-02` | High | Solo creator fairness: `PeerReviewPool`, `M2_Provisional`, `PeerSpecHandoff`, `OpenCommons` `StudioExpedition` | **Integrated:** `10 §3.2`, `10 §3.4`, `n3`, `shacl.ttl` (`MaturityStewardGateShape`), `yaml` |
| `GAM-R2-03` | High | Plain-language `display-format/v1`, WCAG 1.4.1 shape+text redundancy, ARIA, `prefers-reduced-motion`, award tooltip fields | **Integrated:** `10 §6.1–§6.2`, `04 §5`, `n3` (`plainLanguageSummary`, `whyItMatters`, `howToEarnHint`, `badgeAltText`) |
| `GAM-R2-04` | High | Portable selective-disclosure `CraftPortfolioBundle` (`SD-CBOR-LD` 3-tier) & sanctuary `.q42`/`.qar` custody | **Integrated:** `10 §2.3`, `n3`, `shex` |
| `GAM-R2-05` | High | `ScopeEpoch` anti-cliff, cross-Mission ladder high-water-mark, 72 h expedition grace, `ReuseCreditEvent` | **Integrated:** `10 §3.4`, `10 §5.1`, `04`, `11 §2`, `n3`, `yaml` |
| `GAM-R2-06` | High | Role-to-track weighting firewall, 4 human-direction micro-credits, `Direct`/`Co-Crafted`/`Directed-AI`/`Curated-Archive` badges | **Integrated:** `10 §3.3`, `shacl.ttl` (`RoleAttributionHumanGuardShape`) |
| `GAM-R2-07` | Med-High | Rule P3/P1 closure, per-tier caps, human/coop shapes, `960→1000`, `### 3.4`, `5→9` archetype refs | **Integrated:** Closed across `README`, `02`, `04`, `06`, `07`, `shacl.ttl`, `scoring-rules.n3` |

### Creative Production Specialist R2 (`CP-R2-01`..`CP-R2-07`)

| ID | Impact | Recommendation Summary | Disposition & Target Files |
| :--- | :---: | :--- | :--- |
| `CP-R2-01` | High | `AssetFamily`/`AssetVariant` + `VariantDeltaPool` (`15%/25%/45%`), `iovrDeltaBytesRatioBps`, extreme parametric sweep | **Integrated:** `11 §8.1`, `02 §3.5`, `n3`, `shex`, `yaml` (*Living Family Architect*) |

---

## Round 3 Synthesis — v2.5 → v2.6 (2027-01-02)

Five specialized review agents audited all 24 v2.5 files: **Coverage Specialist (`COV-01`..`COV-10`)**, **Gamification Specialist (`GAM3-01`..`GAM3-09`)**, **White-Hat Hacker (`HACK-01`..`HACK-10`)**, **Improvements Specialist (`IMP-01`..`IMP-10`)**, and **Adversarial Specialist (`ADV3-01`..`ADV3-10`)** — **49 additional findings** (**99 total** logged across Rounds 1–3), integrated cleanly into **v2.6**.

### Coverage Specialist (`COV-01`..`COV-10`)

| ID | Severity | Finding Summary | Disposition & Target Files |
| :--- | :---: | :--- | :--- |
| `COV-01` | Critical | Missing fluid/buoyancy, flight, cloth/FSI/fracture, crowd/dialogue & weather/AV-sync packs | **Integrated:** Packs `B7`–`B11` (`13 §2.2`, `n3`, `shex`) |
| `COV-02` | Critical | Missing interactive UI/a11y nav, save/load/replay & CRDT state-sync contracts | **Integrated:** Packs `B12`–`B14` (`13 §2.2`, `n3`, `shex`) |
| `COV-03` | High | Static-3D-orbit-only `VisualGuidanceCard` | **Integrated:** 6 `guidanceCardModality` profiles (`13 §1.2`, `n3`, `shex`) |
| `COV-04` | Critical | 5 core deliverable classes missing `WorkAssessmentProfile` | **Integrated:** Expanded 6 → **11 canonical profiles** + `ApplicationQap`/`CorpusDataset` scopes (`14 §2`, `n3`, `shex`, `shacl.ttl`) |
| `COV-05` | Critical | Missing archetypes 8–10, 4 of 5 `synth-audit` drivers & 84-category map | **Integrated:** 10 archetypes / 14 families / 5 `DriverKind`s / `category-corroboration-map.q42.yaml` (`15 §2 & §4`) |
| `COV-06` | High | No Probe-Defect Appeal & Slash-Expungement protocol | **Integrated:** `09 §8`, `05 §4`, `n3`, `shex` |
| `COV-07` | High | Missing `ToolchainEpoch`, CDR contract migration & non-punitive re-scoring | **Integrated:** `09 §9`, `05 §4`, `07 §3`, `n3` |
| `COV-08` | Critical | Missing multi-asset `AREF`/`SharedKitLibrary` blast-radius & canary gate | **Integrated:** `09 §10` (`UpstreamDependencySuspended`, `2.0×` cap), `n3`, `shex` |
| `COV-09` | Medium | `Doc 08` missing Sources 12–14 & `Doc 07` missing adapters/WP17a split | **Integrated:** `08 §13`, `07 §2 & §4` (`GAM-WP17a`/`17b`) |
| `COV-10` | High | Unenforced `B2`–`B5`, `Doc 14` guardrails, `CapabilityWaiver`, `Rule P4` & enum drift | **Integrated:** Rules `20b–20e`/`21d–21f`/`P4`, Shapes `31–37`, canonical enums |

### Gamification Specialist (`GAM3-01`..`GAM3-09`)

| ID | Severity | Finding Summary | Disposition & Target Files |
| :--- | :---: | :--- | :--- |
| `GAM3-01` | Critical | Fragmented 4-scoreboard economy, `bottleneckAxisBps` split-brain & `894` YAML error | **Integrated:** Unified 3-layer scoring contract + split bottleneck IRIs (`13 §3.3`, `14 §4.2`, `12 §2.1`, `n3`, `yaml`) |
| `GAM3-02` | Critical | Uncapped multi-class slash stacking & unpriced `#11–#13` classes | **Integrated:** 13-class table, root-cause de-dup, `min(40%, 250)` cap, max 1 Quarantine strike/attempt (`02 §4`, `05 §4`) |
| `GAM3-03` | Critical | `OptionalMastery` dilution trap & `LookDevFork`/diagnostic call punishment | **Integrated:** Non-diluting `+150/+250` uplift, final-artifact AST scope, diagnostic exemption (`15 §3–§4`) |
| `GAM3-04` | High | Scorecard rubric fatigue & Dual-Persona leakage | **Integrated:** `Level0_Intent`–`Level2_Architect` Dual-Persona Scorecard (`13 §3.4`, `10 §6.1`) |
| `GAM3-05` | High | Missing complexity-tier scaling & `.p64` inherited discovery credit | **Integrated:** 4-tier scaling + `inheritedDiscoveryTraceSha256` (`15 §2.1`, `n3`) |
| `GAM3-06` | High | Onboarding cliff & missing pre-flight advisory Scorecard | **Integrated:** `DraftCheckpoint` advisory mode + `Lite`/`Standard`/`Hero` presets (`13 §3.3`, `07 §3`) |
| `GAM3-07` | High | Non-3D profiles lacked Human Craft Track & AI domain routing | **Integrated:** 8th track `TrackEditorialScholarship` + routing table (`10 §2`, `14 §4.3`, `n3`) |
| `GAM3-08` | High | Missing standard `AwardPack`s for Docs 13–15 | **Integrated:** `pack.synth-capability-mastery.v1`, `pack.behavioral-and-lightbox.v1`, `pack.cross-domain-rubrics.v1` (`04 §4`) |
| `GAM3-09` | Medium | Siloed Doc 12 ↔ Docs 13–15 loops & existential `Rule P4` bug | **Integrated:** Banked craft push, Capability-Gap Community Chest, 3 behavioral stress cards, counted `Rule P4` (`12`, `scoring-rules.n3`) |

### White-Hat Hacker (`HACK-01`..`HACK-10`)

| ID | Severity | Finding Summary | Disposition & Target Files |
| :--- | :---: | :--- | :--- |
| `HACK-01` | Critical | 8-view Potemkin facade, albedo cloning, midplane paper slices, incomplete Rule 19 | **Integrated:** Held-out oblique views + dual-light relight + jittered 3D slices + Rules `19b`/`19c` (`13 §1.4`, `scoring-rules.n3`) |
| `HACK-02` | Critical | Kinematic puppetry, sine-wave hopping, ghost NavMesh, dead frozen camera | **Integrated:** Held-out counterfactuals, limb work/impulse, collider parity, `cameraInputResponsivenessBps >= 7500` (`13 §2.3`, `scoring-rules.n3`) |
| `HACK-03` | Critical | Epsilon-weight dataflow laundering, `quality.rs` 1 mm bevel bypass, `synth_find` noise, `.glb` washing | **Integrated:** Constant-folded AST + causal ablation/entropy + `discoveryHitOverlap >= 1` + input-origin firewall (`15 §4.2`) |
| `HACK-04` | Critical | Missing `CapabilityWaiverShape`, self-declared `?minReq`, missing Rule 23c/P6/Ethics SHACL | **Integrated:** `CapabilityWaiverShape`, contract-joined Rules `19`/`23d`, `MetaDimensionScoreShape`, guarded Rule P5/P6 (`shacl.ttl`, `scoring-rules.n3`) |
| `HACK-05` | Critical | Existential 1-of-N `Rule P4` & slash-to-Commons-Pool laundering | **Integrated:** Counted `>= 3` M2/M3 `Rule P4` + zero-minting routing-weight pool + 30-day same-origin exclusion (`12 §3`, `shacl.ttl`, `scoring-rules.n3`) |
| `HACK-06` | High | Sealed-Bid `1`-token hijack & `10M`-token asylum | **Integrated:** `[0.1×, 2×] par` envelope, two-sided Rules `18a`/`18b`, `2.5×` breaker, joint 50/50 proper score (`12 §2.3`, `scoring-rules.n3`) |
| `HACK-07` | High | Glicko-2 IRT poisoning, RD smurfing, cloud-behind-edge *Komi* spoofing | **Integrated:** Frozen deduplicated IRT, scheduler-assigned bouts, `rating - 2*RD`, zero-egress local inference (`12 §2.5`) |
| `HACK-08` | High | Self-commendation hole, 3-node Sybil ring, blind-sheet tells, dummy-kit farming | **Integrated:** `sh:disjoint commendsRecipient`, randomized `PeerReviewPool` + 2/3-cycle ban, normalized blind sheets, distinct-author `ReuseCreditEvent` (`shacl.ttl`, `10 §3.2`, `04 §4`) |
| `HACK-09` | High | Citation stuffing, profile downgrade shopping, free-text `VerifiedNegativeFinding` | **Integrated:** 25% Breaker entailment check, locked contract digest, closed-enum `VerifiedNegativeFindingShape` + 0 AI League pts (`14 §4.2`, `10 §4.3`, `shacl.ttl`) |
| `HACK-10` | High | Unmetered local grinding, proof replay / TOCTOU swap, unbounded push arbitrage | **Integrated:** Referee-signed `boundArtifactSha256` across proofs, metered sessions, `pushAttemptIndex 1..=3` + 100% failed push tokens (`shacl.ttl`, `12 §2.8`) |

### Improvements Specialist (`IMP-01`..`IMP-10`)

| ID | Severity | Finding Summary | Disposition & Target Files |
| :--- | :---: | :--- | :--- |
| `IMP-01` | Critical | Disconnected `ProjectContract` & double-counted payout math | **Integrated:** `governsEntity` + unified 3-layer non-double-counting payout (`13 §3.3`, `n3`, `shex`, `yaml`) |
| `IMP-02` | Critical | `10→13` slash drift, `Rule P4`, missing v2.4–v2.5 SHACL/ShEx | **Integrated:** `02 §4`, `n3`, `shex`, `shacl.ttl`, `scoring-rules.n3` |
| `IMP-03` | High | Cold-start 8-view Guidance Card wall & 2D-vs-3D formula gap | **Integrated:** 3-level authoring wizard + 4 `guidanceBootstrapMode`s + 2D renormalization (`13 §1.2–§1.3, §3.3`) |
| `IMP-04` | High | Thin `ScorecardLineItem`, no attempt-delta diffs or sim strips | **Integrated:** Rich `ScorecardLineItem`, `AttemptDeltaReport`, `sim_contact_strip.png`, `annotations/v2` handoff (`13 §3.3`, `n3`, `shex`, `yaml`) |
| `IMP-05` | High | Invalid `CreativeIntentProfile` enums, `1047` vs `3142` yaw rate, class duplication | **Integrated:** Reconciled enums, dual yaw caps, `VisualGuidanceCard ⊑ TargetArtworkPack` (`13`, `15`, `n3`, `yaml`) |
| `IMP-06` | High | Double-penalty in `invocationQualityBps`, missing stage scoping, vague `L3`/`L4` | **Integrated:** Orthogonal 5 axes, `applicableStages`, deterministic `L4` table (`15 §2–§3`) |
| `IMP-07` | High | Missing hybrid-profile aggregation, auto/human split & non-3D fixture | **Integrated:** `HybridProjectCompositeBps`, `evaluationSource`, added `examples/hybrid-encyclopedia-and-specimen.q42.yaml` (`14 §4.2–§4.3`) |
| `IMP-08` | Medium | Unversioned test arenas, missing `SKL2` semantic bindings, unbounded `B6` | **Integrated:** 5 pinned arenas, `semantic_bindings`, `B6` sandbox caps (`13 §2.1–§2.2`, `yaml`) |
| `IMP-09` | High | 5 orphaned Rust modules, Phase 6 & UI dependency inversion | **Integrated:** Phase 6, `GAM-WP12a/12b`, `GAM-WP17a/17b`, `GAM-WP18`, `GAM-WP19`, Decisions 7–9 (`07`) |
| `IMP-10` | Medium | Ute YAML arithmetic drift (`8140/8940/9380`), `bottleneckAxisBps`, stale headers | **Integrated:** Exact recomputed `8289/9026/9379/1400/1550/620/930`, split bottleneck IRIs, synced `v2.6` headers (`01`, `04`, `06`, `07`, `13`, `README`, `yaml`) |

### Adversarial Specialist (`ADV3-01`..`ADV3-10`)

| ID | Severity | Finding Summary | Disposition & Target Files |
| :--- | :---: | :--- | :--- |
| `ADV3-01` | Critical | Rules 19 & 23d silently fail open reading thresholds from `?proof` | **Integrated:** Added `evaluatesGuidanceCard`/`evaluatesCapabilityProfile` & contract-joined Rules `19`/`23d` (`n3`, `shex`, `shacl.ttl`, `scoring-rules.n3`) |
| `ADV3-02` | Critical | `hasProofBundle sh:maxCount 1` deadlock & `CoreProofBundleShape` clash | **Integrated:** `VerificationSubReport` + `hasSubProof` across Rules `19`–`23d`/`P6` (`n3`, `shacl.ttl`, `scoring-rules.n3`) |
| `ADV3-03` | Critical | Existential `Rule P4` marks set complete on 1-of-N verified | **Integrated:** `totalNeighborhoodMembers`/`verifiedNeighborhoodMembers` counted `Rule P4` (`n3`, `shacl.ttl`, `scoring-rules.n3`) |
| `ADV3-04` | Critical | `DeliveryScorecardShape` & `Rule P5` fail open on `APPROVED_SEALED` & Doc 14 floors | **Integrated:** `sh:or` attestation + mandatory/ethics/weight-sum guards (`shacl.ttl`, `scoring-rules.n3`) |
| `ADV3-05` | Critical | 6 arithmetic/formula errors in Outback Ute YAML & Doc 13 wireframe | **Integrated:** Recomputed all scores with `div_round_bankers_u128` + complete 12-item `tool_ratings` (`yaml`, `13 §3.4`) |
| `ADV3-06` | Critical | Broken `@context` keys, invalid enums (`PhotorealDocumentary`, `FlatVectorCel`, `TierXL_Epic`), incomplete awards | **Integrated:** Added `@context` mappings, canonical enums, full award definitions (`yaml`, `13`, `15`) |
| `ADV3-07` | High | Waiver zero-denominator trap, Rule P6 firing alongside Rule 23c, dead-code `4500` clash | **Integrated:** `10000` on empty denominator, `unverifiedMissingToolClaim false` in P6/grades, `0 bps` dead code (`15 §3`, `shacl.ttl`, `scoring-rules.n3`) |
| `ADV3-08` | High | Rule 18 misfires pre-verdict; missing `sliceContainment`/triage/camera N3 rules | **Integrated:** Split `18a`/`18b`, added `19b`/`19c`/`21d–21f` (`scoring-rules.n3`, `shacl.ttl`) |
| `ADV3-09` | High | Yaw/foot-slide/ground-gap/raymarch `32` vs `<32` drift, duplicate `maxGroundGapMm`, `10→13` | **Integrated:** Fixed `31` raymarch, deleted dup `maxGroundGapMm`, aligned thresholds & `v2.6` headers (`02`, `08`, `13`, `n3`, `yaml`) |
| `ADV3-10` | High | Missing `CapabilityWaiverShape`, AI-only guards on Doc 12 shapes, `oc:` firewall, Rule 12b self-join | **Integrated:** `CapabilityWaiverShape`, AI-only `CommitReveal`/`OptimisationPush`, `CommonsPoolDelegationFirewallShape`, `log:notEqualTo` in Rule `12b` (`n3`, `shacl.ttl`, `scoring-rules.n3`) |
| `CP-R2-02` | High | Non-destructive `LookDevFork`s & `CreativeDecisionRecord` (CDR) pack-level change control | **Integrated:** `11 §8.2`, `n3`, `shex` |
| `CP-R2-03` | High | `InclusiveDesignProofBundle` (CVD ΔE2000, `wcagContrastRatioX100`, captions/AD/sign, vestibular) wired to `audience_compiler` | **Integrated:** `11 §9.1`, `n3`, `shacl.ttl`, `yaml` (*Inclusive Horizon Craftsman*) |
| `CP-R2-04` | High | `SharedKitLibrary` + `KitDocumentationCard` + cross-Mission adoption bonus (`+15`/`+25`, cap `+120`) | **Integrated:** `11 §8.3`, `11 §2`, `n3`, `shex`, `yaml` (*Commons Kitmaker*) |
| `CP-R2-05` | High | 4 standardized `CreativeBriefPacket` handoff templates + Rule P3 disjointness fix | **Integrated:** `10 §3.1`, `n3`, `shex`, `shacl.ttl`, `scoring-rules.n3` |
| `CP-R2-06` | High | `ExhibitArchiveProofBundle` (3-Part Open Master Archive parity + 4 delivery channels) & `MakingOfRetrospective` | **Integrated:** `11 §9.2`, `n3`, `shacl.ttl`, `yaml` (*Archival Exhibit Master*) |
| `CP-R2-07` | Med-High | `LocalizationPack` + explicit `annotations/v1 → v2` migration contract | **Integrated:** `11 §7`, `11 §9.3`, `n3`, `shex` |

Plus all 5 internal consistency catches from Creative R2 (stale `5` archetypes, duplicate `### 3.3`, stale `25`-commit text, 13 undeclared creative-pipeline `.n3` properties, and `# EXAMPLE_FIXTURE_ONLY` markers) are resolved in **v2.2**.
