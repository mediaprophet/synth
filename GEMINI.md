# Webizen AI Synth -- Antigravity digest

Read `AGENTS.md` in this directory before claiming a tool is missing or writing a `.vibe`. This file is the always-on digest so Antigravity stays inside its rules budget.

**Morphism tables live in `agent-instructions/<category>.md`.** Open only the file you need. Index: `agent-instructions/README.md`. Do not load every category file.

**Webizen AI Synth 0.0.41.37 is the development tool** (produce, preview, compile). QualiaPortal plus the world host is the visitor runtime. Do not mint a per-scene Rust file. Do not treat Synth as the player.

## First session

1. Call MCP `synth_find` with `q=` for the work (`xpbd`, `nla`, `ik`, `navmesh`, `camera`, `input`, `gis`, `osm`, `n3`, `sparql`, `hmc`).
2. Open `agent-instructions/<category>.md` for the returned id. House rules and DCC mapping stay in `AGENTS.md`.
3. Invoke morphisms with `capability.invoke` **inside** `synth_produce_present` source. `vibe_invoke` is a different Poet snapshot.
4. Inspect returned PNG / SVG / native review files. A file existing is not a visual review.

CLI: `synth find xpbd`. Catalog tools are paged (default 40 summaries; pass `category`, `id`, `q`, `offset`, `limit`, `detail=ids|summary|full`). Count is **1,300** (`150` base + `1,150` expansion across `84` categories and `3,900` `NQuin48` triples). Trust `AGENTS.md` over a stale MCP binary that still says 114, 148, 150, 390, 400, 432, 442, 452, 460, 475, 492, 498, 512, 524, 532, 544, 559, 580, or 1186.

## MCP (Antigravity names are unprefixed)

Workspace config: `.agents/mcp_config.json`. Plugin: `.agents/plugins/synth-qualia/`. SDK adapter: `vendor/antigravity/synth_local.py`. Global: `~/.gemini/config/mcp_config.json`.

Spawn `C:\github\synth\target-prod\debug\synth-mcp.exe mcp` with `SYNTH_INPUT_ROOT=C:\github` and `SYNTH_OUTPUT_ROOT=C:\github\synth\production`. Do not rebuild `target` or `target-studio`. Do not kill live MCP children.

| Job | Tool |
|---|---|
| Find | `synth_find` |
| Produce HMC / `.10d` | `synth_produce_present` (`quality_profile=production16`) |
| N3 -> Q42 | `synth_compile_q42` then `query_sparql` `vault_path` |
| SPARQL / RDF | `query_sparql`, `query_graph`, `ingest_ontology`, `parse_rdf` |
| Bookmark GIS/N3 | `synth_bookmarks` (`kind=gis\|rdf\|sparql`) |
| Fetch | `synth_jobs` (`kind=fetch\|ingest\|compile`) |
| Contracts | `synth_operation_contracts` |
| Validate Model (10D v2 / L0-L6) | `synth_validate_model` |
| Verify sealed outputs | `synth_verify_outputs` (`export_dir`) |
| Convert 3D (`.glb`/`.obj`/`.stl` -> `.10d` v2 + license `.q42`) | `synth_convert_3d` |
| Colab Ultra Burst (`TRELLIS.2-4B` / `Hunyuan3D-2.1` / `PartCrafter` / `UniRig` / High-RAM `.q42`) | `synth_colab` (`action=routines` for decision guide) |
| Storytelling (8-step pipeline) | `synth_story_init`, `synth_story_ingest`, `synth_story_adapt_audience`, `synth_story_bible`, `synth_story_script`, `synth_story_previs`, `synth_story_burst`, `synth_story_assemble` (CLI `synth story ...`) |
| SOTA Production & Migration | `synth_qprod` (`qprod`), `synth_cook_dag` (`cook-dag`), `synth_upgrade_assets` (`upgrade-assets`), `synth_build_cotter_watercourse` (`build-cotter-watercourse`), `synth_burst_offload` (`burst-offload`), `synth_h6_master_export` (`h6-master-export`), `synth_hero_materials` (`hero-materials`), `synth_auto_realism` (`auto-realism`: 36-technique PBR/cinematography & 11-guild foliage/flora/fungi/lichen/bryophyte/kelp pipeline) |
| BioPortal OWL | `synth_bioportal` |
| Audit / Browser / Conformance | `synth_audit_preflight`, `synth_audit_conform`, `synth_audit_browser_check`, `synth_audit_vibe`, `synth_audit_run_suite`, `synth_audit_codebase`, `synth_audit_drivers`, `synth_audit_capabilities` (CLI: `synth-audit` / `synth audit`; JS-free replacement for Playwright & Python verifiers) |
| GPU adapter | `synth_gpu` |
| Function registry | grep `C:\github\hypermedia-production\audit-docs\FUNCTIONS.md` |
| Operator | `synth_operator_status` / `GET /operator` |

Present HTML is Antigravity-ready (`<agent-embed>`, Auxiliary Pane). Author logic as **N3**. Add scene assets as external HMC / `.10d` / `.q42`.
- **Holographic 10D v2 Primacy:** Every `.10d` carries `HOLO` (`0x0306`, `M64HoloRecord` + `EulerianWavefieldRecord`), scale-space harmonic LODs $k=0..K$, Hamiltonian stationary-action trajectories ($\delta S = 0$), and two-tier constituency (`AREF`/`IOVR`/`INST`).
- **7-Layer Hierarchy & No-ASCII:** `yaml-ld-q42` v2 manifests declare `L0`–`L6` (`L6` = `L6QuantumPhysics` covering quantum dynamics, quantum physics, and quantum chemistry). Use UTF-8/UTF-16 text and CBOR-LD (`CBLD`) binary sections.
- **Anatomical & Pathological Topology (`synth_validate_model` / `synth_bioportal`):** Enforce cavity SDF containment ($\phi_{\text{cavity}} \le -\epsilon$ + serous `suspended_by_id`), intrinsic radial tissue depth $d \in [0, 1]$ (`periosteum_capsule` $[0,0.08] \to$ `dermis_epidermis` $[0.92,1.0]$), barycentric UV entheses + polyaxial retinacular pulleys, 3-stage `ShEx` (cyclic loops & streaming `.hmc` `LoadedHmcPayload|WireframeStub`) $\to$ `N3Logic` $\to$ `SHACL` validation, and 4-regime pathology (adipose $V_{\text{cell}}/\rho_{\text{cell}}$ with `retinacula cutis` septa, `"displace_only"` cysts, `DOID`/`HP`-authorized invasive neoplasms, and 0-mesh 2D reaction-diffusion rashes). Details: `agent-instructions/species.md`.
- **Orgs, Human Rights & Licensing:** Made-world things live under `C:\github\poiesis\<thing-slug>\` (`qualia-poiesis`); biosphere taxa live under `C:\github\eco-intent\<species-slug>\` (`intenteco`). External 3D conversions must validate against `source-asset-licensing.n3` via `synth_convert_3d`. Qualia repositories are strictly `CC BY-NC-ND 4.0` protecting the moral and material interests of the author (UDHR Art. 27 / ICESCR Art. 15). Never use the word `"sovereign"` or `"self-sovereign"`; use human-rights agreement vocabulary (**human rights**, **human dignity**, **human agency**, **natural person**, **moral rights**). House rules: `AGENTS.md`. Category files: `agent-instructions/<category>.md`.
