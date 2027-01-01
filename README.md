# Webizen AI Synth (`v0.0.41.38`)

Webizen AI Synth is the general-purpose VibeScript asset-production, spectral wave-optics studio, and multi-scene storytelling **development tool** (`produce`, `preview`, `compile`, `story`, `colab`, `mcp`, `operator`, `serve`). `QualiaPortal` plus the native/WASM world host is the visitor runtime.

The desktop operator and studio are [Aether](https://github.com/mediaprophet/Aether) applications (`aether` / `aether-native` — pure `aether-native` GPU/CPU softbuffer on Debian Linux with zero WebKit2GTK or JavaScriptCore dependencies, and native desktop tray integration on Windows and macOS). [QualiaDB](https://github.com/mediaprophet/qualiaDB) owns the VibeScript runtime, `.10d` / `.emf` / `.m64` / `.q42` / `.qac` / `.hmc` codecs, internal SPARQL, ShEx, N3Logic, SHACL, post-quantum cryptography (`QECP-87`), and host authority; [Etalon](https://github.com/mediaprophet/etalon) and [Anvil](https://github.com/mediaprophet/anvil) supply hardware-specialized WESL/WGSL/WebGL2 GPU and simulation execution providers (`H0`–`H5`); [Hypermedia-Production](https://github.com/mediaprophet/hypermedia-production) supplies the **1,300-morphism** domain studio across **84 categories**. Poet remains a separate authoring application; Synth consumes shared host contracts without embedding or modifying Poet's document model.

---

## Download & Post-Quantum Signed Releases

Tagged, CNSA 2.0 hybrid post-quantum signed installers and portable binaries are published at <https://github.com/mediaprophet/synth/releases>:

- **Windows (`x86_64`):** `WebizenAI-Synth-Setup-windows-x86_64.exe` (portable: `synth-windows-x86_64.exe`)
- **macOS (`aarch64` Apple Silicon):** `WebizenAI-Synth-macos-aarch64.dmg` (portable: `synth-macos-aarch64`)
- **Debian Bookworm Linux (`amd64` & `arm64`, `glibc <= 2.36`):** `webizen-ai-synth_0.0.41.38_amd64.deb` / `webizen-ai-synth_0.0.41.38_arm64.deb` (portable: `synth-linux-x86_64` / `synth-linux-aarch64`)

Every release artifact ships with `.sha256` and `.sig` sidecars signed using **QualiaDB `QECP-87` (`Ed25519 + ML-DSA-87`)** (`7,321`-byte `QECP\x01\x87` dual signature bundle under context `synth.release.sha256.v1`):

```text
synth update check
synth update upgrade
synth update verify --artifact synth-windows-x86_64.exe
synth update apply --artifact synth-windows-x86_64.exe
```

The operator workbench (`http://127.0.0.1:8787/operator`) and system tray **Upgrade** button run `synth update upgrade`. `apply` writes side-by-side (`synth.new.exe` on Windows) and never overwrites a locked running `synth.exe` or live MCP stdio binary. See [`docs/install.md`](docs/install.md).

---

## Architecture & Core Capabilities

### 1. Deterministic Replayable Production Pipeline

Every registered producer runs through the same deterministic, content-addressed pipeline:

```text
VibeScript source + retained input resources
    -> checked source session (bounded evaluation & memory budgets)
    -> chosen AssetProducer (domain validation & deterministic generation)
    -> validated output resources (.10d v2, .emf v4, .q42, .qac, .exr, .svg, .png)
    -> CBOR-LD provenance manifest + native QBDL v1 .hmc bundle
    -> strict byte-for-byte replay (reopen), save & export
```

- `production::ProductionSession` owns source revisions, bounded Vibe evaluation, resource budgets (`production16` admits `128 MiB` per `.10d` ring, `2 GiB` aggregate resources, and `2,304 MiB` package budget, while `.q42` symbolic hot-paths strictly obey the `42 MiB` zero-heap Prolog Sentinel), and candidate promotion.
- `AssetProducer` receives typed Vibe values and retained resources, validates its domain, and emits sealed containers without requiring custom host or packaging glue.
- `SynthHost` binds `ProductionSession::document_digest()` (covering producer version, source history, and retained input digests) to authenticated host sessions (`WebizenDesktopNative`, `HeadlessProd`, or disclosed `StandaloneFallback`) and manages structured workspace runs, garbage collection (`synth-workspace-clean.ps1`), and multi-agent session slots (`synth_sessions`).

### 2. 1,300-Morphism Category-Theoretic Studio (`84` Categories, `3,900` `NQuin48` Triples)

`synth ontology`, `synth operations`, and `synth find <keyword>` (MCP `synth_find`) expose **1,300 general-purpose production morphisms** (`150` foundational seed morphisms + `1,150` four-volume domain expansion) across **84 canonical categories**, backed by **3,900 parity-verified `NQuin48` ontology contract triples** via `HypermediaOntologyProvider`:

- **Holographic 10D v2 Primacy (`HOLO` `0x0306`):** Every sealed `.10d` container carries `M64HoloRecord` and `EulerianWavefieldRecord` continuous phase-space representations, scale-space harmonic LODs ($k = 0..K$), Hamiltonian stationary-action trajectories ($\delta S = 0$), and two-tier scene constituency (`AREF` Asset Reference Registry, `IOVR` Instance Override Table, and `INST` PGA $\text{SE}(3)$ Motor Transform Table).
- **7-Layer Multi-Scale Computational Hierarchy (`L0`–`L6`):** All `yaml-ld-q42` v2 manifests (`manifest.q42.yaml`) map across `L0` (Continuum), `L1` (Rigid/Articulated PGA/XPBD/SKL2), `L2` (Soft-Body/Fluid), `L3` (Molecular/Chemical), `L4` (Cellular/Biological), `L5` (Ecological/Geomorphic), and `L6` (`L6QuantumPhysics` — quantum dynamics, quantum physics, and quantum chemistry).
- **Anatomical, Pathological & Source-Licensing Validation:** `synth_validate_model` and `synth_bioportal` enforce 5-layer cavity SDF containment, intrinsic radial tissue depth $d \in [0, 1]$, barycentric UV entheses, `ShEx -> N3Logic -> SHACL` validation, and 4-regime dynamic pathology guards. `synth convert-3d` (`synth_convert_3d`) converts `.glb`/`.gltf`/`.obj`/`.stl` assets into Holographic 10D v2 `.10d` + `.q42` packages fail-closed against `source-asset-licensing.n3`.

Category reference tables live under [`agent-instructions/<category>.md`](agent-instructions/README.md). Agent contracts: [`AGENTS.md`](AGENTS.md) and [`GEMINI.md`](GEMINI.md).

### 3. 4-Layer `.emf` Spectral Wave-Optics & WESL Hardware Specialization

Rather than baking display-referred RGB hex triplets into scene physics, Synth and Etalon author and transport multi-spectral electromagnetic field profiles (`Q42EMF64` v4 `.emf`):

1. **`emf_core.wesl`:** 16-byte aligned 4-lane Hero Wavelength Spectral Sampling (`SpectralPacket` with R2 low-discrepancy temporal stratification), Stokes polarization vectors $S = (I, Q, U, V)$, and parametric Cauchy/Sellmeier complex IOR $\tilde{n}(\lambda) = n(\lambda) + i\kappa(\lambda)$.
2. **`emf_optics.wesl`:** Branchless lane-wise Snell dispersion, prismatic Total Internal Reflection (`select()`), and polarized complex Fresnel $R_s(\lambda), R_p(\lambda)$ reflection/transmission (including Brewster-angle glare suppression).
3. **`emf_shifts.wesl`:** Physical Beer-Lambert depth/moisture attenuation, thin-film optical-path interference, Rayleigh ($\lambda^{-4}$) & Mie aerosol scattering, PROSPECT-D foliar radiative transfer, and relativistic/kinematic Doppler shifts.
4. **`emf_observer.wesl` (3-Tier Boundary Collapse):**
   - **Sink 0 (Human HDR Display / Cinema):** Collapses to linear `Rgba16Float` (`CIE 1931 XYZ -> Rec.2020 -> AgX` tone mapping) with R2 temporal accumulation.
   - **Sink 1 (Biosphere & Non-Human Agents):** Emits integrated `[UV 300–400 nm, PAR 400–700 nm, NIR 700–1400 nm, Thermal LWIR 8–14 um]` flux in $\text{W/m}^2$.
   - **Sink 2 (Offline Scientific / Mastering):** Exports multi-spectral `Q42EMF64` v4 `.emf` field bricks and `OpenEXR 2.0` (`0x76, 0x2F, 0x31, 0x01`) HDR16F AOVs.

All **256 WESL shader archetypes (`0x00..0xFF`)** specialize across Anvil `H0`–`H5` GPU tiers and lower deterministically to Mobile **WebGL2 (`#version 300 es`, `<= 14` texture units)**.

### 4. 8-Tool Multi-Scene Storytelling, Linear Video & 3D CG Pipeline (`synth story`)

`synth story <subcommand>` and the corresponding `synth_story_*` MCP tools execute end-to-end linear video, 3D CG, spatial audio, and multi-format publishing:

| Step | CLI Subcommand | MCP Tool | Responsibility & Binary Deliverables |
| --- | --- | --- | --- |
| 1 | `synth story init` | `synth_story_init` | Initialize multi-scene storytelling workspace with `yaml-ld-q42` v2 manifest (`L0`–`L6QuantumPhysics`), `1/705,600,000 s` integer flick timebase, and QualiaDB Story Bible SHACL ontologies |
| 2 | `synth story ingest` | `synth_story_ingest` | Ingest research claims or sources (`--source`) into a 5-Track Epistemic `CausalConceptDAG` + binary `concept_dag.q42` with uncertain residual isolation, Branch A/B counterfactuals, QUDT units, and zero-heap Sentinel validation |
| 3 | `synth story adapt-audience` | `synth_story_adapt_audience` | Adapt `CausalConceptDAG` to a 5-axis `AudienceAdaptationProfile` (`EarlyChildhood`, `Citizen_Explainer`, `Practitioner_Technician`, `Executive_Brief`, `Trauma_Safe`) enforcing zero-heap SHACL causal proportionality and `< 3.0 Hz` Harding flash duty-of-care (`OUT-05`) |
| 4 | `synth story bible` | `synth_story_bible` | Seal `CharacterSpec` (cryptographic CNSA 2.0 `QECP` `Ed25519 + ML-DSA-87` living-person voice/likeness consent vault, zero `owl:Thing`), parametric `.emf` `StyleBibleSpec`, `LocationChronotopeSpec`, and binary `story_bible.q42` |
| 5 | `synth story script` | `synth_story_script` | Bidirectionally synchronize Fountain / Final Draft `.fdx` and `.vibe` staging script ASTs (`fountain_to_vibe` or `vibe_to_fountain`), preserving custom `.vibe` camera blocking and `STU-09` 180-degree line-of-action continuity |
| 6 | `synth story previs` | `synth_story_previs` | Compile local Previs animatics (`.otio` in flicks, `scratch_dialogue.qac` v1) and binary 6-channel `OpenEXR 2.0` Conditioning Guides (`Depth`, `Normal`, `OpticalFlow`, `Pose`, `Cryptomatte`, Sink 0 `Rgba16Float` `BeautyProxy`) with BLAKE3 dirty-shot caching |
| 7 | `synth story burst` | `synth_story_burst` | Quote (`--dry-run`) or dispatch Colab Wave v3.0 / external burst synthesis behind the fail-closed `SanctuaryScrubberGate`, `BurstBudgetGovernor` ceilings, and binary `OpenEXR` `< 3.0 Hz` Harding quarantine validation |
| 8 | `synth story assemble` | `synth_story_assemble` | Run cross-shot Reinhard-Oklab continuity harmonization (`DeltaE00 < 1.2`), J/L-cut `.qac` v1 audio mix, `gate_story_v3` (`< 3.0 Hz` Harding + `-23 LUFS` BS.1770), Haar DWT Anchor92 watermark, 6 binary delivery masters (`OpenEXR`, `CMAF`, `9:16 EXR`, `QBDL .hmc`, `EPUB 3.3`, `PDF/X-4`), and `QECP-87`-signed `C2PA 2.1` receipt |

### 5. SOTA Production & Migration Pipeline (`0.0.41.6` CLI & MCP)

| CLI Command | MCP Tool | Role & Contracts |
| --- | --- | --- |
| `synth qprod` | `synth_qprod` | 9-stage v1.9 `DISCOVER -> SEAL-STREAM` ledger (`WP-V19-04`) for Characterized Form, Characterized Place, Chronicle & Weave |
| `synth cook-dag` | `synth_cook_dag` | Read-only `H0`–`H6` procedural Material DAG tile cooker emitting SVT KTX2 pyramids / 16-bit `OpenEXR` without mutating the Master `.hmc` |
| `synth upgrade-assets` | `synth_upgrade_assets` | Batch `.10d`/`.hmc`/`.m64` migration with provisional `.qar` backups, `PNG->KTX2` cooking, domain-scoped flora/terrain fixes, and `M0`–`M3` `OntologicalIndex` verification (MCP defaults `dry_run=true`) |
| `synth build-cotter-watercourse` | `synth_build_cotter_watercourse` | Emit deterministic 610 m Cotter River spline-ribbon `.hmc` and optional Cotter Bend catchment `.m64` |
| `synth burst-offload` | `synth_burst_offload` | Read-only Master burst dispatch and derived-cache verification with CNSA 2.0 `QECP-87` provenance receipt (`WP-SOTA-20`) |
| `synth h6-master-export` | `synth_h6_master_export` | N-tile 16-bit `OpenEXR` export with `< 1 LSB` seam gate, `OUT-05` Harding `< 3.0 Hz` gate, CMAF manifest, and HOA/WFS `.qac` spatial audio master (`WP-SOTA-22`) |
| `synth hero-materials` | `synth_hero_materials` | 32-material hero catalog validate/compile & Phase 3 vertical slice packager (`WP-SOTA-19`) |
| `synth auto-realism` | `synth_auto_realism` | Zero-prompt 36-technique PBR/spectral/cinematography & 11-guild biosphere pipeline: all global foliage types, ferns, conifers, monocots, succulents, bryophytes, lichens, kelp, and fungi (`AgX` over `ACES`, anti-*Liquidambar* guard, chitin-glucan fungal BSSRDF + bioluminescence, `MAT5` + `MM64` + `KTX2`) |

### 6. `0.0.41.8` Stack Upgrade (`v0.0.41.38`)
Unified `0.0.41.8` pins (`qualiaDB@f4aab861`, `etalon@f447757b`, `hypermedia-production@dfd49304`, `Aether@733c0f4e`, `qap-compiler@dbb1ff55`, `vibe-script@b8903e6c`): Neuro-Symbolic Shader Synthesis (`NS-WP1`–`NS-WP6`), `etalon-wgsl-forge` uniformity taint analysis and arena-IR autodiff, `O(VertexFormats)` visibility-buffer cohorts, Wave 3 SCC crate extractions (`qualia-poet-host`), and `FOLLOWUP-SYNTH` Track 3 aura/unit guards.

### 7. `0.0.41.7` Platform Upgrades (`v0.0.41.35`)

- **Multi-Host `.p64` Specialist Runtime v5.0 (`--features p64-forge` / `crates/synth-p64-forge`):** `synth scaffold`, `synth forge`, and `synth arena` with externally-pinned `--energy-authority-pk-digest <64-hex>`, deterministic Gate 3 (`exact_ticks=125`, `exact_clock_us=2_083_333`), 8-profile Path C1 O-LoRA + Path C2 tokenizer-derived vocabulary pruning with inverse-mapped teacher distillation (`vendor/colab/synth_forge_train.py`), and `prism`-validated WGSL + `Q16.16` 9-operator kernels (`etalon-inference-kernel`).
- **QualiaDB v2.5 Security & Economics Foundation:** 24-round width-4 Hades/Poseidon-M31 Davies-Meyer `RLN-ZK` (`219` PQ ZKBoo rounds), non-custodial Sanctuary Issuer delegation, NUMS `FOUNDING_STEWARD_PK_DIGESTS` (`qualia-pouw-guilds`), Plonky3 `Mersenne31` STARK (`qualia-pouw`), CashVM `70/20/10` (`MuSig2` + stateful `FROST` DKG + `expected_policy_hash`), Tier-B `.hmc` `VibeCrestMetaBlock`, and dual-2027 CARF/DCRR fiscal boundary (`HDCW`).
- **Full UTF-8 / UTF-16 (No-ASCII Policy) Geospatial & Asset Codecs:** Pure-Rust TIFF, BigTIFF, Cloud-Optimized GeoTIFF (`OGC 19-008r4`), and JPEG2000/GeoJP2/GMLJP2 (`locus-geospatial-codecs` `42/42`) with `TiffFieldType::Utf8Text`, UTF-16LE/BE BOM, `GEO_TEXT_PARAMS`, and `GeoKeyValue::Text`, plus Unicode WESL graph identifiers (`prism`) and Unicode natural-person creator IRI slugging (`compile_10d.rs`).
- **Track C Rendering (`QMSH v2`, `MAT6`, Certified WESL Graphs & `O(delta)` Residency):** `QMSH v2` bit-level delta/Zstd meshlet arena with WGSL unpack, `MAT6` 6-layer spectral/thermal materials, Certified Unicode WESL Effect Graph sandbox, ReSTIR DI/VSM/VisBuffer/Radiance Cascades, 4D Stokes/FDTD/Plenoptic, NTC/4DGS autodiff/`H6MultiDisplay`, VRS/stereo/foveated XR/fulldome projections, and `O(delta)` `SlotResidencyStore` (`39.4 FPS` WebGL2 / `33.8 FPS` WebGPU on RTX 5070).

---

## Build & CLI Usage

Synth resolves sibling repositories checked out side-by-side (`../qualiaDB`, `../etalon`, `../anvil`, `../hypermedia-production`, and `../Aether`) matching the commits pinned in [`Cargo.toml`](Cargo.toml), [`.github/workflows/release.yml`](.github/workflows/release.yml), and [`provenance/current-dependencies.json`](provenance/current-dependencies.json).

### Windows (PowerShell)

```powershell
# Keep live MCP binaries in target/ and target-studio/ untouched by building into target-prod:
$env:CARGO_TARGET_DIR = "C:\github\synth\target-prod"
cargo build --locked --bin synth --features preview,native-ui
$synth = "C:\github\synth\target-prod\debug\synth.exe"
& $synth capabilities
& $synth profiles
& $synth find xpbd
```

### Linux & macOS (Bash)

```bash
cargo build --locked --target-dir target-prod --no-default-features --features preview,native-ui --bin synth
./target-prod/debug/synth capabilities
./target-prod/debug/synth operations
./target-prod/debug/synth mcp-tools
```

> **Create-only output rule:** `--out`, `--export-dir`, `--present`, and their MCP equivalents (`out_hmc`, `export_dir`, `present_html`, `out_q42`) are strictly create-only to guarantee provenance integrity. Supply a fresh output path on every run.

Example `.vibe` resource declaration (`files` producer):

```vibe
import "vibe:0.3/nquin" as nquin;
let parity = nquin.wire.compute_wire_parity([1, 2, 4, 8, 16]);
let mut asset = {
    files: [
        { key: "notes.txt", kind: "txt", text: "An authored resource" },
        { key: "data.bin", kind: "bin", bytes: [0, parity, 255] }
    ]
};
```

Agent adapters live under `vendor/` and `.agents/`:

- `.agents/mcp_config.json`, `.agents/plugins/synth-qualia/`, `vendor/antigravity/` — Antigravity IDE / CLI MCP & `<agent-embed>` interactive HTML presentation
- `vendor/codex/` — Codex MCP configuration & `synth-studio` skill
- `vendor/grok/` — Grok MCP configuration (`synth__*` namespace) & skill
- `vendor/colab/` — Google Colab Ultra Wave v3 burst worker & Drive checkpoint harness

---

## Rust Library API

```rust
use std::sync::atomic::AtomicBool;
use synth::production::{ProducerRegistry, ProductionLimits};

let registry = ProducerRegistry::with_builtins();
let cancel = AtomicBool::new(false);
let mut session = registry.session("files", vec![], ProductionLimits::default())?;
session.submit(source, &cancel)?;
let candidate = session.candidate().ok_or("No candidate")?;
let reopened = registry.reopen(candidate.bundle(), ProductionLimits::default(), &cancel)?;
```

Implement `AssetProducer` and call `registry.register(producer)` to add domain generators without altering `SynthHost` or container sealing. Strict `reopen` re-executes the exact recorded producer version and source history and verifies byte-for-byte container identity.

---

## Verification

```bash
cargo test --locked --target-dir target-prod --lib
python3 -m unittest vendor/colab/tests/test_colab_wave_v3.py
```

On Windows workstations, `./scripts/test-production.ps1` and `./scripts/test-asset-operations.ps1` additionally run full multi-format CLI sweeps across `.10d` v2, `.emf` v4, `.q42`, `.hmc`, SVG, PNG, WAV/QAC, and authenticated host sessions.

---

## Intellectual Property, Moral Rights & Licensing

**Copyright (c) 2026 Timothy Charles Holborn**  
<https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`

Governed by **Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`)** together with the Qualia Human-Rights & Permissive Commons framework (`PC-PAYDOWN-1.0`), protecting human dignity, human agency, natural-person consent, and the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)). Full terms: [`LICENSE`](LICENSE) and [`LICENSE-QUALIA`](LICENSE-QUALIA). Historical records under `HANDOFF.md`, `provenance/original-embedded-*`, and `docs/history/` are retained for provenance only.
