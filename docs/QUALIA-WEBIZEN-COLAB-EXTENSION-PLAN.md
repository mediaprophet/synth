# Segment 1 Implementation Plan: QualiaDB / Webizen / Etalon Remote Burst & Colab Compute Extension

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**Interim License:** Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) — transitioning upon completion of [`C:\github\license`](../../license/CONTRACT-AND-IP-ARCHITECTURE.md) to the Webizen / Permissive Commons Bifurcated Human-Rights & Commercial-ROI Instrument Stack.  
**Status:** Implemented & Host-Qualified (`v0.2-implemented`, `CE-WP-1`..`CE-WP-6` landed and verified across `synth` `60/60` tests, `cooperative-projects` `17/17` tests, `vibe-script` `42/42` tests, `hypermedia-production` `432` morphisms / Provider `0.3.0`, and `etalon 0.0.3`; `target-prod\debug\{synth.exe, synth-mcp.exe}` rebuilt to parity `SHA-256: 6c1148db4743d3859c11ef9b7bcaea7a7ff4b165d74290ee83f323de69f32258`).  
**Companion Segment 2 Priority Workload:** [`C:\github\wellfair\ANATOMY_ATLAS_IMPLEMENTATION_PLAN.md`](../../wellfair/ANATOMY_ATLAS_IMPLEMENTATION_PLAN.md) (Master Human Anatomy Atlas & Personal Dyad Overhaul).

---

## 1. Purpose & Ecosystem Scope (Domain-Agnostic Compute Infrastructure)

The **QualiaDB / Webizen Colab Compute Extension (`qualia-colab-extension` / `synth-colab-harness`)** is **not** an anatomy-specific script or a thin wrapper around a single image-to-3D model. It is the **general-purpose, domain-agnostic heavy-compute and verification burst extension** for the entire QualiaDB / Webizen / Poet / Synth / Cooperative-Projects stack.

Local natural-person devices (laptops, desktops, mobile/edge devices) excel at responsive, local-first **Poet** authoring, **Etalon** real-time rendering, and **42 MiB Zero-Heap Prolog Sentinel** reasoning, while Google Colab (and compatible Bring-Your-Own Linux GPU/CPU/TPU burst nodes) supplies elastic `24–80 GB` VRAM, `~83 GB` System RAM, gigabit backbone I/O, and fast `/content/scratch` NVMe for workloads across **every** Webizen domain:

| Ecosystem Domain | Target Repositories / Consumers | Workloads Supported via the Colab Extension |
|---|---|---|
| **1. Biosphere & Ecological Twin** | `C:\github\eco-intent\<species>`, `C:\github\ecopunk` | Flora, fauna, fungi, canopy/leaf `.emf` v4 optical biophysics, multi-tier `AREF`/`INST` forest/habitat assemblies, fire/soil/hydrology continuum bakes, GBIF/ALA `.q42` corpora. |
| **2. Made-World ("World of Man")** | `C:\github\poiesis\<thing>`, `C:\github\craft`, `Poet` | Architecture, civil infrastructure, industrial machinery, vehicles, garments, CAD/B-Rep/TSDF fusion, `PartCrafter` multi-node `AREF`/`INST` decomposition, structural deadload/clearance & aero/hydro 6-DOF bakes, delighted 4K PBR. |
| **3. Cosmos, Geodesy & Planetary** | `qualia-geospatial`, `hypermedia.geodesy`, `cosmos` | Global/regional DEM/bathymetry/kriging `.m64` terrain cubes, OSM/STAC/satellite datacubes, SAR/ISAR 3D tomography, space-weather & astrophysical radiative/magnetohydrodynamic `.emf` volumes. |
| **4. Human Anatomy & Wellbeing *(Priority #1 Workload)*** | `C:\github\wellfair`, `C:\github\eco-intent\homo-sapiens` | Ab-initio multi-resolution (`KLOD0..KLOD3`) whole-body anatomical masters, global `SSM` morph spaces, biophysical chromophore `.emf` beds, `.m64` parenchymal/bone density lattices, and federated offline `.hmc` packs ([Segment 2 Plan](../../wellfair/ANATOMY_ATLAS_IMPLEMENTATION_PLAN.md)). |
| **5. Multi-Domain Knowledge & Ontology Factory (`.q42` / `.qar`)** | `qualiaDB`, `C:\github\ontology`, `wellfair`, `civics.au`, `license` | High-RAM (`83 GB`) native `qualia-core-db` streaming refactoring (`owl:Thing` purge → `skos:Concept` + `ShEx` + `N3Logic` + `SHACL` → sharded `NQuin48` `.q42` + `.qar` archives) for `Bio2RDF`, BioPortal, legislation/case-law, standards, geospatial, and linguistic corpora. |
| **6. Multi-Scale Physics (`L0`–`L6`) & Local AI Vaults (`.p64`)** | `qualia-sim`, `qualia-inference-kernel`, `etalon-inference`, `qualia-q-forge` | Continuum/XPBD/VBD/CFD/acoustic simulation bakes (`L0`–`L5`), `L6QuantumPhysics` (`HF`/`DFT`/`Q-Forge` VQE statevector → `NQuin` topological pointers), and quantization/sealing of `.p64` local model vaults. |
| **7. Cooperative Multi-Person Projects** | `C:\github\cooperative-projects`, `Poet` | Distributed human contributors attaching **their own** personal/institutional Colab accounts or GPU workstations to claim, build, verify, sign, and settle disjoint work packets (`coop-plan` + `coop-ledger`). |

---

## 2. Core Platform Invariants

1. **100% Native QualiaDB & Etalon Engine Exclusivity:**
   - No third-party RDF/semantic stores (`oxigraph`, `rdflib`, `pyshacl`, `swipl-wasm`, `EYE`) are permitted on the Colab worker or local host.
   - All `.10d` v2 (`HOLO` `0x0306` + `VOX0` + `SDFB` + `SKL2` + `CBLD` + `PRV1`), `.m64`, `.emf` v4, `.q42` (`NQuin48` SuperBlocks), `.hmc` (64-byte page-aligned), `.p64`, `.qap`, and `.qar` containers are compiled and verified exclusively by the **pinned Linux `x86_64` QualiaDB + Etalon + VibeScript + Synth native Rust toolchain**.
2. **Strict Zero-Heap Hot-Path Compliance (`42 MiB Prolog Sentinel`):**
   - Every `.q42` shard and `.hmc` working-set index produced on Colab must pass `audit_zero_heap_sentinel_budget` before admission—verifying zero-copy `mmap` evaluation over 64-byte aligned `NQuin48` blocks and `FixedArena` scratch memory without `Vec`/`String` heap blowups.
3. **3-Part Open Master Archive + Native Qualia Embodiment Pattern:**
   - Across *all* 3D/physical domains (Biosphere, Made-World, Cosmos, Anatomy), heavy Colab routines emit **both**:
     - **Editable Open Masters** (`.glb`/`OpenUSD` `KLOD0..KLOD3` + 16-bit PBR/spectral maps + sparse field arrays + UTF-8 `yaml-ld-q42`/`N3`/`ShEx`/`SHACL` manifests) so human creators in **Poet** (and standard DCC/CAD tools) retain full editability and clean first-party relicensing control, **and**
     - **Sealed Native Qualia Containers** (`.10d` v2, `.m64`, `.emf`, `.q42`, `.hmc`, `.qar`) verified on Colab before transfer.
4. **Clean Chain-of-Title Gate & Anti-Digital-Slavery Economics:**
   - Fail-closed pre-flight check against [`source-asset-licensing.n3`](../../qualiaDB/core-ontologies/source-asset-licensing.n3) and [`CONTRACT-AND-IP-ARCHITECTURE.md`](../../license/CONTRACT-AND-IP-ARCHITECTURE.md) before spending Compute Units.
   - Hardware-measured compute time, peak VRAM/RAM, and **real NVIDIA `NVML` joule/wattage telemetry** (`nvml-wrapper`) bind into `.synth/changelog.json` (`RevisionEconomicsTelemetry`) under the natural person's `HumanActorRecord` DID—feeding directly into `Creator Interests and Investment Schedule` and `coop-ledger`'s 8-Ledger Finite Project Compensation pool ([`CONTRIBUTION-LIFECYCLE.md`](../../license/CONTRIBUTION-LIFECYCLE.md)).
5. **Host Authority & Sanctuary Quarantine (`collect != activate`):**
   - Remote Colab workers are untrusted burst executors, never identity/key custodians. Private Sanctuary health/personal keys never upload to Colab; returning artifacts land in confined staging (`.synth/inbox/colab/{job_id}/` or `sanctuary://staging/collected`), verified by SHA-256, CRC-32C, QECP signatures, and local gate checks before promotion.

---

## 3. Hardware Backend Matrix: NVIDIA CUDA / Tensor Cores / Vulkan vs. High-RAM CPU vs. Google Cloud TPUs

Google Colab exposes **three distinct hardware families**. The extension routes jobs by hardware capability rather than treating "Colab" as one uniform machine:

```mermaid
flowchart TB
    Dispatcher["Qualia / Webizen Burst Dispatcher\n(Webizen Desktop / Poet / Synth MCP / CLI)"]

    subgraph NvidiaGPU["Profile A: Colab NVIDIA GPU Runtimes (A100 40/80GB, L4 24GB)"]
        CUDA["QualiaDB + Etalon Native CUDA & Tensor Cores\n(--features cuda, wgsl-forge-cuda, coopmat, nvml)"]
        VK["Headless Etalon Vulkan Backend\n(HOLO <32-step Raymarch, Multi-Backend WGSL/WebGL2 Gate,\nOrthographic + Cutaway Preview Sheets)"]
        Py3D["Python/CUDA Heavy Compute\n(VTK/Open3D/bpy, TRELLIS.2 O-Voxel, Hunyuan3D PBR,\nPartCrafter AREF/INST, UniRig SKL2, Continuum Solvers)"]
    end

    subgraph HighRamCPU["Profile B: Colab High-RAM CPU Runtime (~83 GB RAM + NVMe /content/scratch)"]
        Q42Stream["Native qualia-core-db Streaming Engine\n(Bio2RDF, BioPortal, Legislation, GIS/OSM ->\nowl:Thing Purge + ShEx/N3/SHACL + Sharded .q42/.qar)"]
    end

    subgraph CloudTPU["Profile C: Colab Google TPU Runtimes (TPU v5e / v6e Trillium — OpenXLA Only)"]
        XLA["Optional Pure Dense XLA / JAX Tensor Jobs\n(L6QuantumPhysics HF/DFT Tensor Contractions,\nLarge Batch Embeddings / .p64 Pre-Compute — NO CUDA/Vulkan)"]
    end

    Dispatcher -->|"3D, SDF, PBR, Sim, Etalon Verify"| NvidiaGPU
    Dispatcher -->|"Multi-GB RDF/OWL -> .q42/.qar (Saves GPU Units)"| HighRamCPU
    Dispatcher -->|"Dense XLA Matrix / L6 Batch Only"| CloudTPU
```

- **Why NVIDIA `A100` / `L4` Is Primary for 3D, Simulation & Etalon:** "Tensor Cores" are matrix-multiply units *inside NVIDIA GPUs* (`A100` adds massive HBM2e + Tensor Cores; `L4` adds Tensor Cores + 3rd-gen hardware **RT Cores**). Enabling [`qualia-core-db`](../../qualiaDB/crates/qualia-core-db/Cargo.toml) features `cuda` (`cudarc`, `etalon-wgsl-forge/cuda`, `etalon-inference/cuda`), `wgsl-forge-cuda`, `coopmat` (Tensor Core cooperative matrices), `nvml` (exact hardware energy telemetry), and `vulkan` gives full native hardware acceleration to both QualiaDB/Etalon and Python CUDA models.
- **Why Google Cloud TPUs (`v5e`/`v6e`) Are Kept Separate:** Google TPUs are custom `OpenXLA` systolic arrays—they **do not support CUDA, Vulkan, raytracing, `nvdiffrast`, or O-Voxel kernels**. Routing 3D/Etalon jobs to a TPU fails; keeping `Profile C` explicitly tagged for pure XLA linear-algebra / `L6QuantumPhysics` contractions prevents misconfiguration.
- **Why `Profile B` (High-RAM CPU) Protects Compute Units:** Streaming and sorting multi-gigabyte `Bio2RDF`, legislative, or geospatial `.q42` volumes in native Rust is RAM- and NVMe-bound—running it on High-RAM CPU avoids burning A100 GPU Compute Units.

---

## 4. Two-Sided Qualification Harness Architecture (`synth-colab-harness`)

### 4.1 Current Gap in `vendor/colab/colab_worker.py`
Today's [`colab_worker.py`](../vendor/colab/colab_worker.py) and [`src/mcp_full/colab.rs`](../src/mcp_full/colab.rs) implement single-shot jobs (`trellis2_*`, `hunyuan3d_*`, `partcrafter_*`, `unirig_*`, `ontology_compile_q42`), but:
1. Its fallback `cargo build` cannot resolve local multi-repo sibling `[patch]` trees (`qualiaDB`, `etalon`, `hypermedia-production`, `vibescript-abi`, `Aether`),
2. `.ovoxel.json` and sidecars are written beside `.10d` rather than sealed directly into `.10d` v2 binary sections (`HOLO`, `VOX0`, `SDFB`, `SKL2`, `SSM`, `CBLD`),
3. It performs **zero on-Colab Etalon Vulkan rendering, WGSL multi-backend checks, kinematic sweep checks, or 42 MiB Sentinel zero-heap checks** before marking a job completed, and
4. It lacks stage-level NVMe → Google Drive checkpointing for multi-hour wave runs across 30-minute `IdleWatchdog` / 24-hour session boundaries.

### 4.2 Upgraded Harness Components (Work Packages `CE-WP-1` .. `CE-WP-6`)

1. **`CE-WP-1` — Pinned Linux `x86_64` Toolchain & ABI Release Bundle:**
   - Build and sign a single reproducible Linux `x86_64` bundle (`synth`, headless `etalon` Vulkan/CUDA validator, `qualia-core-db` CLI, `vibescript-abi` host, `qapc`) pinned to the exact workspace commit manifest (`manifest-pins.json`), cached in `/content/drive/MyDrive/Synth-Colab-Ultra/cache/bin/` and verified by SHA-256 + QECP signature at worker boot.
2. **`CE-WP-2` — Generalized Domain Job & Wave Protocol (`synth.colab-wave/v2`):**
   - Extend `synth_colab` beyond the 6 v1 routines to support declarative **Multi-Packet Waves** with stage-level atomic checkpointing (`01_ingest` → `02_geometry_lod` → `03_surface_emf` → `04_fields_m64_holo` → `05_qualia_seal` → `06_etalon_sentinel_gate`) across:
     - `domain_3d_master_wave` (Biosphere, Made-World/CAD, Anatomy, Geodesy/Cosmos),
     - `ontology_factory_wave` (streaming multi-source RDF/OWL/`Bio2RDF`/CSV/SPARQL → refactored `.q42` shard sets + `.qar`),
     - `multiscale_sim_bake_wave` (`L0`–`L6` continuum, `.emf` v4, `.m64`, `Q-Forge` / DFT),
     - `model_vault_p64_wave` (local `.p64` quantization & integrity sealing).
3. **`CE-WP-3` — Lossless EMF-First Multi-Section `.10d` v2 & `.hmc` Sealer Integration (`etalon 0.0.3` / `432` Morphisms / Provider `0.3.0`):**
   - Incorporate the newly landed EMF-First Pipeline Uplift primitives directly into `convert_3d_with_provenance` ([`src/model_validation.rs`](../src/model_validation.rs)) and `leaf_assembly_sealer`:
     - GPU-resident `.emf` v4 spectral planes (`MAT4`), 8-byte physiological `IOVR` (`OVERRIDE_FLAG_PHYSIOLOGICAL_EMF`), Schema 134 `EpistemicClass` (`VIS_ONLY` fail-closed vs. `BIOPHYSICAL_PROSPECT` / `CalibratedMeasurement`), and 64B-aligned `ImpostorSectionV2` (`IMPO`) baked via 2-level `AREF` (BLAS) + `INST` (TLAS) Vulkan `RAY_QUERY` (`bake_raytraced_emf_impostor_10d`),
     - Multi-segment `M64HoloRecord` (`0x0306`), `VOX0`, $8^3$ `SDFB` v3 TSDF + $3\times 3$ Hermite QEF (`fuse_sparse_colored_tsdf_10d`), anisotropic `SURF1` (`consolidate_anisotropic_surfels_10d`), screw-linear `SKL2` (`DualQuaternion::sclerp`), `SSM` morph modes, UV enthesis/joint bindings, and `CBLD` (`0x0305`) `NQuin48` links sealed **directly inside** `.10d` v2 sections and 64B-aligned `.hmc` containers, plus `QualityProfile::Exhibit` alongside `production16` and `preview`.
4. **`CE-WP-4` — On-Colab Mechanical Gatekeeper (`etalon-render 0.0.3` Vulkan + CUDA + `HotZeroHeap` Sentinel):**
   - Before any job transitions to `completed`, the pinned Linux gate binary executes the Wave 3B/5 verification morphisms directly on Colab's NVIDIA `A100`/`L4` GPU:
     - Multi-modal standpoint & 3-plane cutaway sheets (`render_multimodal_standpoint_sheet` across Wyman CIE CMFs + `EmfObserverStandpoint`),
     - Multi-backend WGSL → Vulkan/DX12/Metal/WebGPU/WebGL2 (`<= 14` texture units, Prism `Layouter` 256B `ResidentAssetEntryGpu`, `ieee_strict_math`/`NoContraction`) verification (`verify_multi_backend_shader_bundle`) and impostor PSNR (`verify_impostor_silhouette_psnr`),
     - Domain physical/topological invariant sweeps (`verify_cavity_enclosure_witness` 3D flood-fill breach witness + `SKL2` ROM / cavity-SDF / bowstring sweeps for Biosphere & Anatomy; `QuadBvh64` `audit_assembly_clearance` + `audit_deadload_structural_equilibrium` for Made-World; `HorizonTileRecord64` / CRS seam checks for Geodesy/Cosmos),
     - `seal_multi_tier_hmc_embodiment` + `audit_zero_heap_sentinel_budget` (`<= 42 MiB` Prolog Sentinel, Tier-1 `HotZeroHeap` 0-alloc & Tier-2 `ColdBounded` `GeometryWorkspace` compliance) + whole-file CRC-32C / `Q42\0` shard verification.
5. **`CE-WP-5` — `Poet` & `Webizen Desktop` Human-Centric Integration + `colab-mcp` Bridge:**
   - Surface burst queue status, `NVML` compute/joule cost telemetry, 3D preview sheets, and `rebase_hmc_review_anchors` spatial review directly inside **Poet** and **Webizen Desktop** (`HostRuntimeMode::WebizenDesktopNative`), while supporting zero-touch notebook provisioning via `colab_mcp_cells` + `colab-mcp`.
6. **`CE-WP-6` — Cooperative Bring-Your-Own-Colab Federation (`cooperative-projects.qap`):**
   - Allow multiple contributors in `coop-plan` / `pmsync` to bind their own Colab endpoints/Drive queues under their own DIDs, signing `HumanActorRecord` + `NVML`-backed `RevisionEconomicsTelemetry` receipts into Sanctuary Staging Quarantine (`pack_and_diff_hmc`) and `coop-ledger`'s 8-Ledger Finite Project Compensation pool.

---

## 5. Execution Order (Post-Stack-Update Gate)

1. **Hold Until In-Flight Core Updates Land:** Wait for active `qualiaDB`, `etalon`, `vibescript-abi`, `hypermedia-production`, and `synth` changes to finish, then pin revisions and execute `CE-WP-1` + `CE-WP-3` first.
2. **Qualify Platform Extension (`CE-WP-2` + `CE-WP-4`):** Prove one end-to-end `ontology_factory_wave` (`Profile B`) and one `domain_3d_master_wave` (`Profile A` with headless Etalon Vulkan + `cuda` + `nvml` + Sentinel verification).
3. **Launch Priority Workload ([Segment 2 — Human Anatomy Atlas](../../wellfair/ANATOMY_ATLAS_IMPLEMENTATION_PLAN.md)) Alongside Broader Domains:** Immediately run the Human Anatomy Atlas & `Bio2RDF` program as Priority #1 on the qualified extension, while making the exact same harness available for `eco-intent` (Biosphere), `poiesis` (Made-World), `cosmos`/`geodesy`, and `cooperative-projects`.
