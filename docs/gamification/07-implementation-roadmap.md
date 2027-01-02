# 07 — Phased Implementation Roadmap & Work Packets

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** CC BY-NC-ND 4.0 (aligned with finite-recoupment Permissive Commons commercial licensing; UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## 1. Implementation Strategy

Implementation builds incrementally on Synth's existing production infrastructure—never duplicating `qprod`, `synth-audit`, `inverse_polish`, `my_agents_provenance`, or `synth-p64-forge`:

| Phase | Milestone | Primary Outcomes |
| :--- | :--- | :--- |
| **Phase 0** | Ontology & `.q42` Vault | Compile `synth-gamification.n3`, `.shex`, `.shacl.ttl`, and `synth-scoring-rules.n3` into versioned `.q42` vault; verify `yaml-ld-q42` v2 Mission loader and unit-conflation firewall tests. |
| **Phase 1** | Core Scorer & Objective DAG | Rust integer/bps scoring engine (`div_round_bankers`), `Mission` → `Scene` → `Asset` → `ProductionObjective` DAG loader & roll-up bound to `QprodPipelineLedger` (`STAGE-1`..`STAGE-9`). |
| **Phase 2** | Deterministic Probes & Optimisation Collectors | Adapters collecting typed metrics into `DeterministicProofBundle` from `synth-audit`, `synth_validate_model`, `synth_verify_outputs`, `inverse_polish` (Target-Art parity), `synth_auto_realism`, AST/no_std/blind-edit `pulse` checks, and `oc:ResourceObservationUnit`. |
| **Phase 3** | Custom Awards & Achievements Engine | Declarative evaluator for all **9 custom award archetypes** + `AwardPack` inheritance, tier-bounded caps, scope isolation, `AwardGrant`/`AwardRevocation` NQuin48 records, `highestTierGranted` ladder high-water-mark, signed Steward commendations, and Synth-authored `.svg`/`.10d` badge media references. |
| **Phase 4** | Adversarial Breaker & Dual-Condition Escrow | Cross-provider Breaker runner (strict `AND` independence), Escape detection + automatic `STAGE-5` regression rule append, 40/60 escrow ledger, and complexity-tiered dual-condition survival (`72 h` time-lock + `10/15/25/40` substantive events). |
| **Phase 5** | Provenance League, CLI/MCP/Studio UI & `.p64` Forge Distillation | 7-domain league aggregator (**7 indices**), routing tiers & Three-Strike Quarantine, CLI/MCP tools, Dual-Persona Aether/Webizen Studio views, and contrastive DPO/GRPO export into `synth-p64-forge` (`arena`). |
| **Phase 6** | Arena Mechanics, Visual Guidance, `B1`–`B14` Harness, Cross-Domain Rubrics & Capability Mastery | `GAM-WP13`..`GAM-WP19`: Held-Out probes, Sealed-Bid, Glicko-2 + *Komi*, Prosperity Pool, `diff_lightbox.png` + oblique relighting, `B1`–`B14` behavioral simulator, 11 `WorkAssessmentProfile`s, host `synth.tool-trace/v1` emitter & `capability_audit.rs`, human `progression.rs`/`coop.rs`, and `triage_profiles.rs`/`colab_burst.rs`/`annotations_dailies.rs`. |

---

## 2. Proposed Rust Module Layout

Keep new modules directory-backed (`< 500` lines/file), integer-only in scoring consensus, and cleanly separated under a dedicated workspace crate `crates/synth-gamification/` (or `src/gamification/` pending architect decision below):

```text
crates/synth-gamification/
 ├── Cargo.toml                 # depends on qualia-core-db, qualia-cooperative-core, serde, sha2
 └── src/
      ├── lib.rs                # public API & schema constants
      ├── model.rs              # Mission, Scene, Asset, ProductionObjective, TargetArtworkPack
      ├── scoring.rs            # integer-bps NetScore, EfficiencyRatioBps, QualityMultiplierBps, roll-up
      ├── proof_bundle.rs       # DeterministicProofBundle + SHA-256 sealing + 6-domain metric checks
      ├── slashes.rs            # 13-class AI SlashEvent taxonomy, de-dup & cap + Human no-slash guard
      ├── awards.rs             # CustomAwardDefinition evaluator (9 archetypes + AwardPacks), grant & revocation
      ├── escrow.rs             # dual-condition 40/60 vesting (72 h + substantive survival events)
      ├── league.rs             # 7-domain leaderboards, 7 integer-bps indices, Quarantine inheritance & re-qualification
      ├── arena_mechanics.rs    # Glicko-2, Weight-Class Komi, Held-Out probes, Sealed-Bid, Commit-Reveal, Stress Deck, Prosperity Pool (Doc 12)
      ├── progression.rs        # 8 human craft discipline tracks, 6-tier zero-decay mastery curve (Doc 10)
      ├── coop.rs               # Clean-Baton StageHandoff, RoleAttribution, StudioCrew & non-FOMO StudioExpedition
      ├── triage_profiles.rs    # CreativeIntentProfile (5 regimes) & VisualTriageProfile (8 contexts, Doc 11)
      ├── guidance_card.rs      # VisualGuidanceCard lock, integer-bps similarity & diff_lightbox.png (Doc 13)
      ├── behavior_harness.rs   # Headless B1-B14 grounding/vehicle/fauna/building/camera/fluid/flight/cloth/UI/CRDT sim runner (Doc 13)
      ├── scorecard.rs          # Fractal ProjectContract & post-"Done" DeliveryScorecard generator (Doc 13)
      ├── work_rubrics.rs       # 6 Universal Meta-Dimensions & 11 WorkAssessmentProfile rubrics (Doc 14)
      ├── capability_audit.rs   # TaskCapabilityProfile, L0-L4 ratings, AST liveness & tool-trace audit (Doc 15)
      ├── logic_analysis.rs     # Fuzzy bands, SMT sat, LTL/CTL, ASP, ATMS, Josang, VAF, NSGA-III & GEV/conformal (Doc 16)
      ├── evidence_grounding.rs # .q42 consumption trace, RCC8 range, DEM RMSE, native-taxon & anachronism audit (Doc 17)
      ├── space_spectral_audit.rs # SpaceAstrophysical (E5), B15 multi-gravity/vacuum & multi-illuminant .emf sweep (Doc 18)
      ├── distillation.rs       # contrastive DPO/GRPO pair export bridged to synth-p64-forge Arena
      └── adapters/
           ├── qprod.rs               # binds STAGE-1..STAGE-9 & AcceptanceAuditReport
           ├── synth_audit.rs         # ingests preflight, conform, ten_d & webizen.audit-telemetry/v1 JSON
           ├── neuro_symbolic.rs      # ingests synth-audit neuro-symbolic Tracks 1-5 reports
           ├── imaging_triage.rs      # ingests imaging/triage.rs TileTriageResult & PngStats
           ├── parity_harding.rs      # ingests ML-DSA-65 4-view parity & ITU-R BT.1702 Harding reports
           ├── quality_dfm.rs         # ingests WP-6.3 authoring, web/DFM budgets & 3-piece golden gate
           ├── h6_master.rs           # ingests H6 EXR seam checks & procedural .qac spatial metadata
           ├── colab_burst.rs         # enforces 5-step synth_colab quarantine-to-master remediation
           ├── annotations_dailies.rs # binds annotations.json v2, A/B pin crops & revision exemptions
           ├── codebase.rs            # ingests synth-audit codebase, Cargo.lock & build RSS metrics
           ├── target_art.rs          # bridges inverse_polish moments + silhouette IoU
           ├── story_pipeline.rs      # ingests synth_story_* 8-step & CausalConceptDAG receipts (Doc 08 Source 12)
           ├── multi_driver_audit.rs  # ingests AetherRsx/EtalonGpu/BiDi/ChoraIpc & vibe_runner (Doc 08 Source 13)
           ├── qap_qar.rs             # ingests qapc .qap/.qar alignment & custody receipts (Doc 08 Source 14)
           ├── bioportal_gis.rs       # ingests synth_bioportal zero-OWL & GIS/OSM/DEM receipts (Doc 08 Source 14)
           └── provenance.rs          # bridges my_agents_provenance::QarConstructAttemptCost
```

---

## 3. Planned CLI, MCP & Studio UI Surface

### CLI (`synth`)

```text
synth mission init <dir> --archetype <starter-first-spark|biosphere-m3|made-world-twin|chronicle|qap|kernel> --title <title>
synth mission status <manifest.q42.yaml> [--json]
synth mission dailies <project-dir> [--pass blockout|lookdev|polish|final_master]
synth craft profile <did:qi> [--json]
synth score attempt <attempt.json> --manifest <manifest.q42.yaml> [--out-ledger <path>]
synth awards evaluate <mission-dir> [--grant-steward <award-id> --did <did:qi> --sig <hex>]
synth awards packs list
synth awards list <mission-dir> [--recipient <id>]
synth league standings [--domain <domain>] [--json]
synth league export-pairs --out <pairs.jsonl>
synth bench fingerprint [--json]
synth bench run [--track 1..5|all] [--cohort <id>] [--json]
synth bench compare <run.json> --baseline <golden-id> [--json]
synth bench auction <contract.json> --bid <bid.json>
synth bench stress <asset-dir> [--seed <hex>]
synth bench glicko [--domain <domain>] [--weight-class <class>] [--json]
synth bench rebaseline --epoch <id>
synth bench rescore --epoch <id> --non-punitive
synth project init <dir> --scope <single-asset|scene|mission|publication|application-qap|corpus-dataset> --profile <work-profile> [--wizard]
synth project bootstrap-guidance --from-prompt <text> --out <guidance/>
synth project migrate-contract <requirements.q42.yaml> --cdr <cdr.q42.yaml>
synth project compare-guidance <guidance-card.q42.yaml> <asset.10d> [--out-diff <diff_lightbox.png>] [--json]
synth project verify-behavior <requirements.q42.yaml> <asset.10d> [--pack B1..B14|all] [--json]
synth project scorecard <requirements.q42.yaml> <attempt.json> [--advisory] [--out-dir <dir>]
synth project audit-capabilities <requirements.q42.yaml> <run-dir> [--json]
synth project check-sat <requirements.q42.yaml> [--json]
synth project analyze-logic <scorecard.q42.yaml> [--json]
synth project audit-evidence <requirements.q42.yaml> <run-dir> [--json]
synth referee verify-proof <bundle.json>
```

### MCP Tools (`synth-mcp`)

| Tool | Purpose |
| :--- | :--- |
| `synth_mission_status` | Return Mission → Scene → Asset → Objective completion (`bps`), stage progress, and missing probes |
| `synth_mission_score` | Evaluate a `SubmissionAttempt` against its objective and emit `EscrowLedgerRecord` / `SlashEvent`s |
| `synth_awards_list` | List defined custom awards, criteria, earned grants, and revocations for a Mission/project |
| `synth_awards_grant_steward` | Record a signed natural-person Steward commendation (fails closed without valid `did:qi` signature) |
| `synth_league_standings` | Query rolling-window league standings, routing tiers, and quarantine status by domain |
| `synth_bench_fingerprint` | Capture `BenchmarkEnvironmentFingerprint` (GPU/driver/CPU/OS/git SHAs/viewport/profile) |
| `synth_bench_run` | Execute benchmark tracks & ingest receipts into integer-bps `DeterministicProofBundle` |
| `synth_bench_compare` | Compute delta-improvement bonus & 4-axis Pareto dominance against a versioned Golden Baseline |
| `synth_compare_guidance_card` | Capture produced `.10d` diagnostic lightbox, compute integer-bps `VisualSimilarityReport`, and emit `diff_lightbox.png` |
| `synth_verify_behaviors` | Execute deterministic headless `B1`–`B6` behavioral & camera-stability contracts and return pass/fail traces |
| `synth_project_scorecard` | Generate a sealed post-"Done" `DeliveryScorecard` (`scorecard.{json,q42.yaml}`, `PENDING_HUMAN_REVIEW`) for any project scope |
| `synth_audit_capability_use` | Audit `synth.tool-trace/v1`, `.vibe` AST dataflow liveness, and binary sections against `TaskCapabilityProfile` (`L0`–`L4` + 5-axis `bps`) |
| `synth_analyze_logic_scorecard` | Run QualiaDB's 12 formal logic, fuzzy target-band, LTL/CTL, Jøsang `(b,d,u,a)`, ATMS, VAF, NSGA-III & GEV/conformal engines ([Doc 16](16-qualiadb-logic-engines-and-non-monotonic-metrics.md)) |
| `synth_audit_evidence_grounding` | Verify `.q42` multi-source consumption trace, RCC8 range, DEM RMSE, native-taxon & era anachronisms ([Doc 17](17-evidence-grounding-q42-binding-and-anti-neglect.md)) |

### Aether / Webizen Studio Views (Dual-Persona Split, [Doc 10 §6](10-human-progression-coop-and-studio-ux.md))

* **Human Craft Studio (Default for `did:qi` creators — zero slashes/quarantine/token-shaming):**
  1. **7-Discipline Craft Constellation & Mission Map:** QuestChain Chapters (3-Piece Golden Slice as Act I), intra-stage checkpoints, Clean-Baton Handoff Inbox, and voluntary Session Focus Queue.
  2. **Next-Tier Delta Coaching & Dry-Run Drawer:** Live `synth.studio.next-tier-hints/v1` proximity cues + pre-flight stage-gate traffic lights + 4-pass Art-Direction Dailies A/B pin crops.
  3. **Custom Awards Trophy Shelf:** Interactive `.svg`/`.png`/`.10d` rotating trophies, Progressive Ladders, opt-in hidden criteria toggle, and AwardPack composer.
* **AI Operations & Provenance Console (Operator / Architect View):**
  4. **7-Domain Provenance League & 4-Axis Pareto Console:** Integer-bps standings, environment cohort selector, Slash/Escape root-cause inspector, Quarantine/re-qualification queue, and DPO/GRPO distillation export.

---

## 4. Disjoint Work-Packet Plan (`GAM-WP0` .. `GAM-WP22`, Machine-Readable: [`work-packets.json`](work-packets.json))

| Packet | Owner Scope / Path | Dependencies | Verification Command |
| :--- | :--- | :--- | :--- |
| **`GAM-WP0`** | Compile `docs/gamification/ontology/*` into `.q42` vault + syntax/SHACL smoke tests | None | `synth_compile_q42` + `synth-audit conform` |
| **`GAM-WP1`** | `model.rs` + `yaml-ld-q42` v2 Mission/Scene/Asset/Objective DAG loader (cycle detection, weight sum check) | `GAM-WP0` | `cargo test -p synth-gamification model` |
| **`GAM-WP2`** | `scoring.rs` + `slashes.rs` (integer-bps formulas, `div_round_bankers`, 10 AI slash classes, Human no-slash guard) | `GAM-WP1` | `cargo test -p synth-gamification scoring slashes` |
| **`GAM-WP3`** | `adapters/qprod.rs` + `adapters/provenance.rs` (bind `QprodPipelineLedger`, `AcceptanceAuditReport`, `QarConstructAttemptCost`) | `GAM-WP1` | `cargo test -p synth-gamification adapters` |
| **`GAM-WP4`** | `adapters/synth_audit.rs` + `proof_bundle.rs` (ingest preflight, conform, `ten_d.rs`, `webizen.audit-telemetry/v1`, container/Sentinel caps) | `GAM-WP2` | `cargo test -p synth-gamification proof_bundle` |
| **`GAM-WP5`** | `adapters/target_art.rs` + `adapters/imaging_triage.rs` (Target Artwork lock, `inverse_polish`, `TileTriageResult`, `PngStats`) | `GAM-WP4` | `cargo test -p synth-gamification target_art imaging_triage` |
| **`GAM-WP6`** | `adapters/neuro_symbolic.rs` + `adapters/parity_harding.rs` (Tracks 1–5, `ML-DSA-65` 4-view parity, ITU-R BT.1702 Harding) | `GAM-WP4` | `cargo test -p synth-gamification neuro_symbolic parity_harding` |
| **`GAM-WP7`** | `adapters/quality_dfm.rs` + `adapters/h6_master.rs` + `adapters/codebase.rs` (WP-6.3, web/DFM/3-piece gate, EXR seams, `.qac`, codebase/build RSS) | `GAM-WP4` | `cargo test -p synth-gamification quality_dfm h6_master codebase` |
| **`GAM-WP8`** | `awards.rs` (**9 custom award archetypes**, `AwardPack` inheritance, tier caps, scope isolation, `AwardGrant`/ladder high-water-mark/revocation) | `GAM-WP2`, `GAM-WP5`, `GAM-WP6` | `cargo test -p synth-gamification awards` |
| **`GAM-WP9`** | `escrow.rs` (dual-condition 40/60 vesting: `72 h` + `10/15/25/40` substantive events, retroactive regression slash, disjoint Breaker receipt) | `GAM-WP2`, `GAM-WP8` | `cargo test -p synth-gamification escrow` |
| **`GAM-WP10`** | `league.rs` + `distillation.rs` (environment cohorts, Golden Baselines, 4-axis Pareto, Quarantine, DPO/GRPO export to `synth-p64-forge`) | `GAM-WP7`, `GAM-WP9` | `cargo test -p synth-gamification league distillation` |
| **`GAM-WP11`** | CLI (`synth mission|score|awards|league|bench|referee`) + MCP (`synth_mission_*`, `synth_awards_*`, `synth_league_*`, `synth_bench_*`) | `GAM-WP3`..`GAM-WP10` | `cargo test -p synth` + live CLI smoke test |
| **`GAM-WP12a`** | Core Craft Studio UI (8-Track Constellation, Trophy Shelf, League Console) | `GAM-WP11`, `GAM-WP18`, `GAM-WP19` | `synth-audit check` (pure-CDP, zero JS eval, zero egress) |
| **`GAM-WP12b`** | Board View, 3-Col `diff_lightbox`, Dual-Persona Delivery Scorecard, Cross-Domain Rubric Editor & Toolkit Discovery Card | `GAM-WP13`..`GAM-WP17b` | `synth-audit check` (pure-CDP, zero JS eval, zero egress) |
| **`GAM-WP13`** | `arena_mechanics.rs` + `synth bench auction\|stress\|glicko` (Held-Out probes, Sealed-Bid calibration, Double-Blind Commit-Reveal, Glicko-2 + Weight-Class *Komi*, Stress/Chance/Community Chest decks, Optimisation Push, Prosperity Pool; [Doc 12](12-board-game-mechanics-and-benchmark-theory.md)) | `GAM-WP9`, `GAM-WP10` | `cargo test -p synth-gamification arena_mechanics` |
| **`GAM-WP14`** | `guidance_card.rs` + `lightbox.rs` 3-column diff mode + oblique relighting & jittered slices (`VisualGuidanceCard`, `VisualSimilarityReport`, `diff_lightbox.png`; [Doc 13 §1](13-visual-guidance-cards-behaviors-and-scorecards.md)) | `GAM-WP5`, `GAM-WP6` | `cargo test -p synth-gamification guidance_card` |
| **`GAM-WP15`** | `behavior_harness.rs` (deterministic headless `B1`–`B14` contracts + 5 canonical arenas + counterfactual anti-cheat; [Doc 13 §2](13-visual-guidance-cards-behaviors-and-scorecards.md)) | `GAM-WP4` | `cargo test -p synth-gamification behavior_harness` |
| **`GAM-WP16`** | `scorecard.rs` + `work_rubrics.rs` + `synth project` CLI/MCP + fixture math test (fractal `ProjectContract`, post-"Done" `DeliveryScorecard`, 6 Meta-Dimensions & **11** `WorkAssessmentProfile` rubrics; [Docs 13–14](14-cross-domain-work-assessment-rubrics.md)) | `GAM-WP14`, `GAM-WP15` | `cargo test -p synth-gamification scorecard work_rubrics` |
| **`GAM-WP17a`** | Host-side `synth.tool-trace/v1` emitter inside `synth-mcp` / `ProductionSession` (tamper-evident session metering, `input-origin` SHA-256) | `GAM-WP4` | `cargo test -p synth tool_trace` |
| **`GAM-WP17b`** | `capability_audit.rs` + `extract_vibe()` dataflow liveness + `audit_vibe_authoring_quality()` 84-category map + ablation gate + `synth project audit-capabilities` / `synth_audit_capability_use` ([Doc 15](15-capability-utilization-and-tool-mastery.md)) | `GAM-WP16`, `GAM-WP17a` | `cargo test -p synth-gamification capability_audit` |
| **`GAM-WP18`** | `progression.rs` + `coop.rs` (8 human craft tracks, zero-decay mastery, Clean-Baton handoffs, randomized `PeerReviewPool`, `StudioExpedition`, `CraftPortfolioBundle`; [Doc 10](10-human-progression-coop-and-studio-ux.md)) | `GAM-WP2`, `GAM-WP8` | `cargo test -p synth-gamification progression coop` |
| **`GAM-WP19`** | `triage_profiles.rs` + `adapters/{colab_burst,annotations_dailies,story_pipeline,multi_driver_audit,qap_qar,bioportal_gis}.rs` (Docs 08 & 11) | `GAM-WP4`, `GAM-WP5` | `cargo test -p synth-gamification triage_profiles adapters` |
| **`GAM-WP20`** | `logic_analysis.rs` + `synth project check-sat\|analyze-logic` + `synth_analyze_logic_scorecard` (Type-2 Fuzzy target bands, SMT pre-flight sat, LTL/CTL, ASP, ATMS, Jøsang, VAF, NSGA-III Pareto & GEV/conformal; [Doc 16](16-qualiadb-logic-engines-and-non-monotonic-metrics.md)) | `GAM-WP16`, `GAM-WP17b` | `cargo test -p synth-gamification logic_analysis` |
| **`GAM-WP21`** | `evidence_grounding.rs` + `synth project audit-evidence` + `synth_audit_evidence_grounding` (`.q42` binding trace, RCC8 range, DEM RMSE/watercourse, ASP native-taxon & Allen-interval anachronism audit; [Doc 17](17-evidence-grounding-q42-binding-and-anti-neglect.md)) | `GAM-WP17a`, `GAM-WP20` | `cargo test -p synth-gamification evidence_grounding` |
| **`GAM-WP22`** | `space_spectral_audit.rs` (Space `E5` evidence, `B15_SpaceOrbitalGravityPhysics` multi-gravity/vacuum scaling, `orbitalEnergyDriftBps <= 100`, multi-illuminant `.emf` spectral sweep, Mueller passivity & `VIS_ONLY` standpoint gate; [Doc 18](18-space-physics-gravity-and-spectral-emf-radiance.md)) | `GAM-WP16`, `GAM-WP21` | `cargo test -p synth-gamification space_spectral_audit` |

### 4.1 Wave-Ordered Parallel Sub-Agent Schedule & Mandatory Pre-Acceptance Auditor/Adversarial Gates

The canonical machine-readable execution DAG lives in [`work-packets.json`](work-packets.json) (**35 total packets** = **25 builder packets** + **1 adversarial fixture author** + **9 independent Auditor/Adversarial gate packets** across **Waves 0–8**):

* **Continuous Multi-Agent Concurrency:** Every wave schedules **`>= 2` concurrent agents** (`min_active_agents = 2`, `target_active_agents = 4`, `max_active_agents = 6`). Auditor/Adversarial gates for Wave `N` run **in parallel** with unblocked Wave `N+1` builders.
* **Strict Pre-Acceptance Gate:** No builder packet may be marked `done` until an independent Auditor / Adversarial sub-agent (distinct from the builder) inspects its diff, runs its verification command under `CARGO_TARGET_DIR=C:\github\synth\target-gamification`, and emits **`VERDICT: ACCEPT`**.
* **Zero File Collisions:** `GAM-WP0` pre-declares all module stubs in `crates/synth-gamification/src/lib.rs` and `adapters/mod.rs` so concurrent builders in Waves 1–6 edit strictly disjoint files.

| Wave | Concurrent Packets | Count | Gate Role |
| :---: | :--- | :---: | :--- |
| **0** | `GAM-WP0`, `GAM-WP17a`, `GAM-ADV-FIXTURES` | `3` | Crate stubs, host tool-trace, adversarial cheat fixtures |
| **1** | `GAM-AUD-W0`, `GAM-WP1`, `GAM-WP3`, `GAM-WP4` | `4` | Wave 0 Audit + DAG, qprod/prov, proof_bundle/synth_audit |
| **2** | `GAM-AUD-W1`, `GAM-WP2`, `GAM-WP5`, `GAM-WP6`, `GAM-WP7`, `GAM-WP19` | `6` | Wave 1 Audit + scoring/slashes + core/extended adapters |
| **3** | `GAM-AUD-W2`, `GAM-WP8`, `GAM-WP14`, `GAM-WP15`, `GAM-WP18` | `5` | Wave 2 Audit + awards, guidance_card, B1–B15 harness, progression/coop |
| **4** | `GAM-AUD-W3`, `GAM-WP9`, `GAM-WP16`, `GAM-WP17b` | `4` | Wave 3 Audit + escrow, scorecard/rubrics, capability_audit |
| **5** | `GAM-AUD-W4`, `GAM-WP10`, `GAM-WP13`, `GAM-WP20` | `4` | Wave 4 Audit + league/distill, arena_mechanics, logic_analysis |
| **6** | `GAM-AUD-W5`, `GAM-WP21`, `GAM-WP22`, `GAM-WP12a` | `4` | Wave 5 Audit + evidence_grounding, space_spectral_audit, core UI |
| **7** | `GAM-AUD-W6`, `GAM-WP11`, `GAM-WP12b` | `3` | Wave 6 Audit + full CLI/MCP wiring + scorecard UI |
| **8** | `GAM-AUD-FINAL`, `GAM-ADV-REDTEAM` | `2` | Final Compliance/Build Audit + End-to-End Red-Team Verifier |

---

## 5. Ratified Autonomous-Execution Defaults (Previously Open Decisions)

All 9 decisions are ratified as defaults inside [`work-packets.json`](work-packets.json) (`ratified_defaults`) for autonomous multi-agent execution (overridable before Wave 0):

1. **Crate Placement:** Ship as a standalone workspace crate `crates/synth-gamification/` (enabling reuse by `webizen-os-shell` and `synth-p64-forge`) vs. an internal module `src/gamification/` inside the `synth` crate?
2. **Survival Window Length:** Confirm complexity-tiered dual-condition survival defaults (`72 h` time-lock + `TierS: 10 / TierM: 15 / TierL: 25 / TierXL: 40` substantive dependency-closure events).
3. **Custom Award Bonus Caps & Promotion:** Confirm tier-bounded caps (`Bronze <= 40`, `Silver <= 75`, `Gold <= 120`, `Platinum <= 180`, `Steward/Campaign <= 250`), `<= 500 pts` combined per proof bundle, `<= 50%` objective `BasePoints` for league bonuses, and Ecosystem Steward ratification policy for `EcosystemLeague` scope.
4. **Target-Artwork Silhouette IoU Tooling:** Confirm whether `STAGE-6` orthographic silhouette IoU should be computed inside `hypermedia.radiance` (CPU/GPU image op) or `src/inverse_polish/`.
5. **QECP Signing Policy for Steward Commendations:** Confirm whether `StewardCommendationAward` requires hybrid `Ed25519 + ML-DSA-87` (`QECP-87`) immediately or permits `Ed25519` during local prototyping.
6. **Baseline League Minimum Sample (`n`):** Confirm `n = 5` minimum tasks before leaving `SpecialistCandidate` and `n = 10` before entering `PremierBuilder`.
7. **Unified 3-Layer Payout & 13-Class Slash Penalties:** Confirm `EffectiveQualityMultBps` cap rule (`IMP-01`/`GAM3-01`), `#11–#13` default penalties, and per-attempt non-fraud slash cap (`min(40% BasePoints, 250 pts)`).
8. **`synth.tool-trace/v1` Capture Boundary:** Confirm middleware placement inside `synth-mcp` + `ProductionSession` (`GAM-WP17a`) vs. external `synth-audit` wrapper.
9. **Canonical Test Arena Storage:** Confirm SHA-256-pinned `B1`–`B5` arena fixtures under `data/gamification/arenas/` in `synth` vs. `hypermedia-production`.
