# Webizen AI Synth (`v0.0.41.34`)

Webizen AI Synth is the general-purpose VibeScript asset-production, spectral wave-optics studio, and multi-scene storytelling **development tool** (`produce`, `preview`, `compile`, `story`, `colab`, `mcp`, `operator`, `serve`). `QualiaPortal` plus the native/WASM world host is the visitor runtime.

The desktop operator and studio are [Aether](https://github.com/mediaprophet/Aether) applications (`aether` / `aether-native` — pure `aether-native` GPU/CPU softbuffer on Debian Linux with zero WebKit2GTK or JavaScriptCore dependencies, and native desktop tray integration on Windows and macOS). [QualiaDB](https://github.com/mediaprophet/qualiaDB) owns the VibeScript runtime, `.10d` / `.emf` / `.m64` / `.q42` / `.qac` / `.hmc` codecs, internal SPARQL, ShEx, N3Logic, SHACL, post-quantum cryptography (`QECP-87`), and host authority; [Etalon](https://github.com/mediaprophet/etalon) and [Anvil](https://github.com/mediaprophet/anvil) supply hardware-specialized WESL/WGSL/WebGL2 GPU and simulation execution providers (`H0`–`H5`); [Hypermedia-Production](https://github.com/mediaprophet/hypermedia-production) supplies the **1,186-morphism** domain studio across **84 categories**. Poet remains a separate authoring application; Synth consumes shared host contracts without embedding or modifying Poet's document model.

---

## Download & Post-Quantum Signed Releases

Tagged, CNSA 2.0 hybrid post-quantum signed installers and portable binaries are published at <https://github.com/mediaprophet/synth/releases>:

- **Windows (`x86_64`):** `WebizenAI-Synth-Setup-windows-x86_64.exe` (portable: `synth-windows-x86_64.exe`)
- **macOS (`aarch64` Apple Silicon):** `WebizenAI-Synth-macos-aarch64.dmg` (portable: `synth-macos-aarch64`)
- **Debian Bookworm Linux (`amd64` & `arm64`, `glibc <= 2.36`):** `webizen-ai-synth_0.0.41.34_amd64.deb` / `webizen-ai-synth_0.0.41.34_arm64.deb` (portable: `synth-linux-x86_64` / `synth-linux-aarch64`)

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

### 2. 1,186-Morphism Category-Theoretic Studio (`84` Categories, `3,558` `NQuin48` Triples)

`synth ontology`, `synth operations`, and `synth find <keyword>` (MCP `synth_find`) expose **1,186 general-purpose production morphisms** (`150` foundational seed morphisms + `1,036` four-volume domain expansion) across **84 canonical categories**, backed by **3,558 parity-verified `NQuin48` ontology contract triples** via `HypermediaOntologyProvider`:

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
| 1 | `synth story ingest-research` | `synth_story_ingest_research` | `SanctuaryScrubberGate` zero-raw-PII ingress (`<= 42 MiB` Prolog Sentinel) & source citation intake |
| 2 | `synth story audience-adapt` | `synth_story_audience_adapt` | Audience register, cultural/civic framing, and WCAG accessibility profile |
| 3 | `synth story compile-bible` | `synth_story_compile_bible` | Seals binary `story_bible.q42` (`Q42\0` v1) with SHACL continuity & zero-heap `QECP-87` natural-person voice/likeness consent verification |
| 4 | `synth story previs-plan` | `synth_story_previs_plan` | Multi-scene shot blocking, camera trajectories, timing, and WESL shader archetype bindings |
| 5 | `synth story colab-shot-batch` | `synth_story_colab_shot_batch` | Resumable Google Colab Ultra Wave v3 per-shot Drive checkpointing (`TRELLIS.2-4B`, `Hunyuan3D-2.1`, `PartCrafter`, `UniRig`, High-RAM `.q42`) |
| 6 | `synth story synthesize-shot` | `synth_story_synthesize_shot` | Emits real binary `OpenEXR 2.0` HDR16F frames, `.qac` v1 Ambisonic HOA audio (EBU R128 `-14`/`-23` LUFS + ITU-R BS.1770-4 true-peak), `Q42EMF64` v4 `.emf`, and `HOLO 0x0306` `.10d` |
| 7 | `synth story assemble-master` | `synth_story_assemble_master` | Seals `QBDL` v1 `StoryMaster.hmc`, unified `.q42`, frame-sequence ITU-R BT.1702 Harding PSE flash/red QC, and `QECP-87` signed C2PA / Permissive Commons (`PC-PAYDOWN-1.0`) receipt |
| 8 | `synth story export-derivatives` | `synth_story_export_derivatives` | Emits ISO-BMFF CMAF `.m4s` streaming segments, `EPUB 3.3` + SMIL 3.0 Media Overlays (`application/epub+zip`), and `PDF/X-4` print masters |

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
