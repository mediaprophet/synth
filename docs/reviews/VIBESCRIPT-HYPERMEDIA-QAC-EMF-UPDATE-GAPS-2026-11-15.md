# VibeScript, Hypermedia-Production, and Synth Update Gap Report (EMF v4, QAC v1, DICOM, and Sensing)

**Date:** 2026-11-15  
**Audited Branch:** `codex/production-integration-20261113` (and `vibe-script` `main`)  
**Canonical Cross-Repo Companion:** `C:/github/qualiaDB/docs/plans/emf-qac-evolution-2026-11-13/VIBESCRIPT-HYPERMEDIA-SYNTH-UPDATE-GAP-REPORT.md`  
**Audited Repo Commits at Time of Inspection:**

| Repository | Path | Inspected Commit | Relevant Update Scope Already Landed |
|---|---|---|---|
| `etalon` | `C:/github/etalon` | `b9c0d14` | EMF v4 & QAC v1 continuum solvers, signal DSP, volumetric shaders |
| `qualiaDB` | `C:/github/qualiaDB` | `91a4c3746` | EMF v4 (`Q42EMF64` v4), QAC v1 (`qac\0\0\0\0\0`), DICOM codecs & reconstruction, `sensing::acquisition`, `qualia-etalon-sensing-bridge`, `QualiaPortal` WASM bindings (`load_emf`, `new_qac_reader`), docs showcase (`crates/vibe*` untouched since `04cfa2ad2`) |
| `hypermedia-production` | `C:/github/hypermedia-production` | `7797fbd` | `electromagnetics_current/` (EMF v4 mode `0x0100` compile/verify/slice/raymarch/sonify) & `emf_qac_anatomy_bridge/` (Rust helper bundles) |
| `synth` | `C:/github/synth` | `639b24de` | `present_qac.rs` + `present_qac.js` `.qac` v1 HTML inspection cards |
| `vibe-script` | `C:/github/vibe-script` | `ed68237` | Still pinned in `tools/ci/engine-source.json` to `qualiaDB` `e2084243a5bc68d08e48d511c24c105b3b0d24b0` |

---

## Executive Summary

### Direct Answers

1. **Has the work updated VibeScript (`crates/vibe`, `vibescript-abi`, `etalon-vibe`, `C:/github/vibe-script`) to fully support the updated EMF v4, QAC v1, DICOM, and Sensing functionality?**  
   **No.** `qualiaDB` commit `91a4c3746` updated the core storage, DSP, medical, sensing, and WASM portal layers, **but did not update `crates/vibe` or `crates/vibescript-abi`** (last modified at `04cfa2ad2`). Likewise, the standalone `C:/github/vibe-script` tooling/LSP/docs repository remains pinned to an older `qualiaDB` commit (`e2084243a5bc68d08e48d511c24c105b3b0d24b0`). Standalone `.vibe` execution still sees only the original 11 providers / 30 `etalon-vibe` functions and has zero `Emf.*`, `Qac.*`, `Dicom.*`, or `Sensing.*` catalog invoke IDs.

2. **Has `hypermedia-production` (powering `synth`) been fully updated both for VibeScript updates and QAC v1 / EMF v4 updates?**  
   **Partially only.** `hypermedia-production` (`7797fbd`) routed five existing morphism paths (`compile_emf`, `verify_emf`, `render_spectral_slice`, `raymarch_vox0_dda` with `"emf"`, and `synthesize_tone` with `"emf"`) through `electromagnetics_current/` for EMF v4 mode `0x0100` (`instantaneous_E_B_v1`) and added `emf_qac_anatomy_bridge/` in Rust. However:
   - `emf_qac_anatomy_bridge` is **unreachable from `.vibe`** (`AssetHost::invoke_inner` never invokes it).
   - There are **zero `.qac` v1 production or verification morphisms** exposed to `.vibe` scripts.
   - `compile_emf_current` only writes EMF v4 mode `0x0100`, while `CurrentDocument::open` rejects modes `0x0102`, `0x0104`, `0x0105`, and `0x0107` (including mode `0x0107` emitted by `emf_qac_anatomy_bridge`).
   - Ontology and catalog metadata (`ontology/morphisms_04.rs`, `morphisms_07.rs`, `morphisms_01.rs`, `operations_catalog.rs`) still advertise legacy EMF v2/v3 signatures and codomains.
   - `synth` (`639b24de`) added `.qac` v1 presentation cards (`present_qac.rs`), **but standalone `.emf` HTML cards still validate via legacy `EmfContainerReader::parse` (`present_3d_integrity.rs:44-54`)**, causing EMF v4 `.emf` files to fail verification in `synth` HTML presentations.

### Current Readiness Matrix

| Stack Layer | What Is Updated | What Is Missing / Stale | Gap IDs |
|---|---|---|---|
| **Etalon & QualiaDB Core** | EMF v4, QAC v1, DICOM, Sensing, `QualiaPortal` WASM (`load_emf`, `new_qac_reader`) | Ready as foundational engines | — |
| **VibeScript Engine (`qualiaDB/crates/vibe*`)** | Core `vibe` interpreter & ABI intact from `04cfa2ad2` | `etalon-vibe` frozen at 11 providers / 30 functions; `HypermediaOntologyProvider` not built-in; zero `Emf.*` / `Qac.*` / `Dicom.*` / `Sensing.*` `ALL_INVOKE_IDS` | `V1`, `V2`, `V3` |
| **VibeScript Tooling (`C:/github/vibe-script`)** | Existing LSP/docs/WASM build from `e2084243a5` | `tools/ci/engine-source.json` pinned behind `91a4c3746`; LSP, docs, and `docs/pkg/vibe/vibe_wasm_bg.wasm` stale | `V4` |
| **`hypermedia-production` Dispatch & Producers** | `electromagnetics_current/` for EMF v4 mode `0x0100`; Rust-only `emf_qac_anatomy_bridge/` | `emf_qac_anatomy_bridge` unwired in `invoke_inner`; zero `.qac` v1 morphisms; `compile_emf_current` / `CurrentDocument::open` lack multi-mode EMF v4 (`0x0102`/`0x0104`/`0x0105`/`0x0107`); zero DICOM / Sensing morphisms | `B1`, `B2`, `B3`, `B5` |
| **`hypermedia-production` Ontology & Catalog** | `HypermediaOntologyProvider` descriptor harness exists (`ontology/vibe_descriptors.rs`) | Stale EMF v2/v3 descriptions, params & codomains in `morphisms_04.rs`, `morphisms_07.rs`, `morphisms_01.rs`, `operations_catalog.rs`; `HypermediaOntologyProvider` uses `validate_only_stub` | `B4`, `V2` |
| **`synth` CLI / MCP / Presentation** | `.qac` v1 HTML inspection cards (`present_qac.rs` + `present_qac.js`) | `present_3d_integrity.rs` parses `.emf` with legacy v1–v3 `EmfContainerReader::parse`; `mcp_full/contracts.rs` omits `.emf` v4 & `.qac` v1 recipes; Portal host lacks `.qac` sibling pairing alongside `.10d`/`.emf`; binary & `audit-docs` need rebuild after fixes | `C1`, `C2`, `C3`, `C4` |

---

## Part 1 — VibeScript Engine & Tooling Update Gaps (`V1`–`V4`)

### Gap V1 — `crates/vibe` Was Not Updated in `91a4c3746` (`etalon-vibe` Frozen at 11 Providers / 30 Functions)

- **Locations:**
  - `C:/github/qualiaDB/crates/vibe/src/extension_registry/eval_router.rs` (`ExtensionRegistry::with_builtin_providers`, lines 44–92)
  - `C:/github/qualiaDB/crates/vibe/src/capability_schema/etalon_vibe_entries.rs` (lines 94–135)
- **Observed Behavior:**
  `crates/vibe` and `crates/vibescript-abi` were not modified after `04cfa2ad2`. `ExtensionRegistry::with_builtin_providers()` and `etalon_vibe_entries.rs` still register only the original 11 providers / 30 `etalon-vibe` functions. In particular:
  - `render` (`EtalonRenderProvider`) exposes only 4 functions: `project_10d_to_3d`, `sdf_torus_eval`, `skeletal_lerp_joint`, `brep_euler_characteristic`. None of the new `etalon-render` EMF v4, QAC v1, volumetric shader, or spectral capabilities are exposed.
  - `signal` (`EtalonSignalProvider`) exposes only 4 functions: `signal_rms_peak`, `cfar_cell_average`, `biquad_df1_step`, `region_mean_u8`. None of the new QAC v1 DSP (`stft`, `cqt`, `hoa`, `opus`, `flac`, `sofa_hrtf`) or RF/acoustic solver functions from `etalon` / `qualiaDB` are exposed.
  - `sense` (`EtalonSenseProvider`) exposes only 3 functions: `clock_stamp_drift_ns`, `spectrum_bin_hz`, `rssi_log_distance_m`. None of the new `qualia-etalon-sensing-bridge` or `sensing::acquisition` envelope/authority functions are exposed.
- **Required Update:**
  Extend `EtalonRenderProvider`, `EtalonSignalProvider`, and `EtalonSenseProvider` (and/or add dedicated EMF v4, QAC v1, DICOM, and Sensing `vibescript-abi` provider descriptors + `etalon_vibe_entries.rs` schemas) and register them in `ExtensionRegistry::with_builtin_providers()`.

### Gap V2 — `HypermediaOntologyProvider` Is Not Registered in `ExtensionRegistry::with_builtin_providers()` and Only Validates Shapes

- **Locations:**
  - `C:/github/hypermedia-production/crates/asset-production-vibe/src/ontology/vibe_descriptors.rs` (`HypermediaOntologyProvider`, line 246; `validate_only_stub`, lines 211–221)
  - `C:/github/qualiaDB/crates/vibe/src/extension_registry/eval_router.rs` (lines 44–92)
- **Observed Behavior:**
  `HypermediaOntologyProvider` exposes descriptor metadata for the hypermedia ontology inside `hypermedia-production`, **not** inside `qualiaDB/crates/vibe`'s `ExtensionRegistry::with_builtin_providers()`. Furthermore, `validate_only_stub` in `vibe_descriptors.rs` only validates argument schema shapes rather than dispatching live hypermedia morphisms when VibeScript executes outside `synth`'s `AssetHost`.
- **Required Update:**
  Decide and document the authoritative embedding boundary:
  - Ensure `synth` / `hypermedia-production` hosts bind both updated `vibe` built-ins and live `AssetHost` dispatch (removing any split between descriptor validation and live execution).
  - Where standalone `vibe` tooling (LSP / CLI / WASM playground) performs static checking or evaluation, keep `vibe` capability schemas synchronized with `HypermediaOntologyProvider` descriptors.

### Gap V3 — `crates/vibe/src/catalog/ids.rs` (`ALL_INVOKE_IDS`) Has Zero `Emf.*`, `Qac.*`, `Dicom.*`, or `Sensing.*` Invoke IDs

- **Locations:**
  - `C:/github/qualiaDB/crates/vibe/src/catalog/ids.rs` (lines 1–250)
  - `C:/github/qualiaDB/crates/vibe/src/catalog/mod.rs`
- **Observed Behavior:**
  `ALL_INVOKE_IDS` registers `Family.method` capability IDs for `ComputationalGeometry.*`, `ComputerVision.*`, `Statistics.*`, `MachineLearning.*`, `GraphDatabase.*`, etc., **but contains zero entries under `Emf.*`, `Qac.*`, `Dicom.*`, or `Sensing.*`**.
- **Required Update:**
  Add typed `Family.method` entries and corresponding dispatch handlers in `crates/vibe/src/catalog/` and `crates/vibe/src/bind/dispatch.rs` for:
  - `Emf.*` (EMF v4 header/profile inspection, multi-mode chunk encode/verify, spectral/magnitude projection)
  - `Qac.*` (QAC v1 container compile/verify/decode across modes `0x0100`–`0x0105`, STFT/CQT/HOA/SOFA HRTF DSP)
  - `Dicom.*` (DICOM codec decode/encode & volume/surface reconstruction bridges)
  - `Sensing.*` (`sensing::acquisition` envelope/authority checks & `qualia-etalon-sensing-bridge` bindings)

### Gap V4 — `C:/github/vibe-script` Tooling Repo Is Pinned to an Old `qualiaDB` Commit

- **Location:**
  - `C:/github/vibe-script/tools/ci/engine-source.json` (lines 1–7)
- **Observed Behavior:**
  `tools/ci/engine-source.json` is still pinned to `qualiaDB` commit `e2084243a5bc68d08e48d511c24c105b3b0d24b0` (`vibe-script` `ed68237`), which precedes `91a4c3746`. As a result, `vibe-lsp`, `vibe-docs`, `vibe-tooling`, and `docs/pkg/vibe/vibe_wasm_bg.wasm` do not have schemas, completions, diagnostics, or runtime bindings for EMF v4, QAC v1, DICOM, or Sensing.
- **Required Update:**
  After `Gap V1`–`Gap V3` land in `qualiaDB`, bump `C:/github/vibe-script/tools/ci/engine-source.json` to the updated `qualiaDB` revision and rebuild `vibe-lsp`, `vibe-docs`, `vibe-tooling`, and `docs/pkg/vibe/vibe_wasm_bg.wasm`.

---

## Part 2 — `hypermedia-production` (`crates/asset-production-vibe`) Update Gaps (`B1`–`B5`)

### What *Was* Updated in Commit `7797fbd`

- **`electromagnetics_current/` (`compile_host.rs`, `read_host.rs`, `raymarch_host.rs`, `sound_host.rs`, `document.rs`, `model.rs`, `projection.rs`, `sonification.rs`):**
  - `hypermedia.electromagnetics.compile_emf` routes to `compile_emf_current` (`electromagnetics_compile.rs:5`), emitting **EMF v4** (`Q42EMF64` version 4, mode `0x0100` `instantaneous_E_B_v1`) via `StructuralView` / `ProfileReader`.
  - `hypermedia.electromagnetics.verify_emf` routes to `verify_emf_current` (`electromagnetics_ops.rs:14`), opening `StructuralView::open(..., Family::EmfV4Candidate, ...)` and `ProfileReader::open`.
  - `hypermedia.electromagnetics.render_spectral_slice` routes to `render_current_emf_slice` (`electromagnetics_ops.rs:18`).
  - `hypermedia.electromagnetics.raymarch_vox0_dda` routes to `raymarch_current_emf` when `"emf"` is passed (`vox0_metamer.rs:24-25`).
  - `hypermedia.acoustics.synthesize_tone` with optional `"emf"` routes to `sonify_current_emf` (`sound.rs:63-66`).
- **`emf_qac_anatomy_bridge/` (`emf_qac_anatomy_bridge.rs`, `emf_v4_producer.rs`, `emf_v4_envelope.rs`, `qac_v1_producer.rs`, `qac_v1_envelope.rs`, `rig_metamer.rs`, `rig_fixtures.rs`, `inspection.rs`):**
  - Implements Rust functions `produce_vertebrate_emf_qac_vibe_bundle` (`emf_qac_anatomy_bridge.rs:26`) and `produce_botanical_emf_qac_vibe_bundle` (`emf_qac_anatomy_bridge.rs:90`), which build and verify 4-mode EMF v4 (`0x0100`, `0x0101`, `0x0103`, `0x0107`) and 4-mode QAC v1 (`0x0100`, `0x0101`, `0x0102`, `0x0104`) containers and call `host.admit_encoded("emf", ...)` / `host.admit_encoded("qac", ...)`.

### What Has *Not* Yet Been Updated or Wired

### Gap B1 — `emf_qac_anatomy_bridge` Is Unreachable From `.vibe` (`AssetHost::invoke_inner` Never Calls It)

- **Locations:**
  - `C:/github/hypermedia-production/crates/asset-production-vibe/src/lib.rs` (line 10; `invoke_inner` lines 230–446)
  - `C:/github/hypermedia-production/crates/asset-production-vibe/src/emf_qac_anatomy_bridge.rs` (`produce_vertebrate_emf_qac_vibe_bundle` line 26; `produce_botanical_emf_qac_vibe_bundle` line 90)
  - `C:/github/hypermedia-production/crates/asset-production-vibe/src/living_world_anatomy/botanical_vertebrate_10d.rs` (lines 20, 150)
  - `C:/github/hypermedia-production/crates/asset-production-vibe/src/living_world_anatomy/rig_ontology_continuum_frustum.rs` (line 28)
- **Observed Behavior:**
  Although `pub mod emf_qac_anatomy_bridge;` is exported in `lib.rs:10`, **`AssetHost::invoke_inner` never invokes it**. Neither `compile_vertebrate_anatomy_10d` (`botanical_vertebrate_10d.rs:150`), `compile_botanical_organ_10d` (`botanical_vertebrate_10d.rs:20`), nor `rig_biomechanical_archetype` (`rig_ontology_continuum_frustum.rs:28`) calls `emf_qac_anatomy_bridge`, and no morphism ID in `OPERATIONS` / `ALL_MORPHISMS` exposes it. Therefore, **no `.vibe` script can trigger the 4-mode EMF v4 + QAC v1 anatomy bridge**.
- **Required Update:**
  Wire `emf_qac_anatomy_bridge` into `AssetHost::invoke_inner` (either via explicit options/outputs on the `living_world_anatomy` morphisms or via dedicated morphisms added in lockstep across `OPERATIONS` and `ALL_MORPHISMS`).

### Gap B2 — Zero `.qac` v1 Production or Verification Morphisms in `AssetHost` / `OPERATIONS` / `ALL_MORPHISMS`

- **Locations:**
  - `C:/github/hypermedia-production/crates/asset-production-vibe/src/sound.rs`
  - `C:/github/hypermedia-production/crates/asset-production-vibe/src/acoustics_ops.rs`
  - `C:/github/hypermedia-production/crates/asset-production-vibe/src/acoustics_discourse_chronicle_ext.rs`
  - `C:/github/hypermedia-production/crates/asset-production-vibe/src/operations_catalog.rs`
  - `C:/github/hypermedia-production/crates/asset-production-vibe/src/ontology/morphisms_01.rs`
- **Observed Behavior:**
  The `acoustics` category currently handles only in-memory mono `f32` (`Artifact::Audio`), `.wav` (`encode_wav`), and `.aac` (`encode_aac`). There is **no morphism** in `OPERATIONS`, `ALL_MORPHISMS`, or `AssetHost::invoke_inner` to compile, encode, or verify a `.qac` v1 (`qac\0\0\0\0\0`) container from a `.vibe` script — covering none of the QAC v1 modes (`0x0100` PCM/float, `0x0101` HOA, `0x0102` STFT/CQT, `0x0103` Opus/FLAC, `0x0104` SOFA HRTF, `0x0105` acoustic field).
- **Required Update:**
  Add `.qac` v1 production and verification morphisms (for example `hypermedia.acoustics.compile_qac` and `hypermedia.acoustics.verify_qac`, or equivalent QAC-enabled acoustics endpoints) backed by `qualia_core_db::qac_v1` / `qac_v1_producer` / `StructuralView::open(..., Family::QacV1Candidate, ...)`, and register them in lockstep in `OPERATIONS` (`operations_catalog.rs`), `ALL_MORPHISMS` (`ontology/morphisms_*.rs`), and `AssetHost::invoke_inner`.
  > **Invariant reminder:** Maintain `OPERATIONS.len() == ontology::MORPHISMS.len()` in lockstep (currently 148) whenever adding morphisms.

### Gap B3 — `compile_emf_current` Only Supports Mode `0x0100`, and `CurrentDocument::open` Rejects Modes `0x0102`, `0x0104`, `0x0105`, `0x0107`

- **Locations:**
  - `C:/github/hypermedia-production/crates/asset-production-vibe/src/electromagnetics_current/compile_host.rs` (lines 17–19)
  - `C:/github/hypermedia-production/crates/asset-production-vibe/src/electromagnetics_current/document.rs` (lines 139–144)
- **Observed Behavior:**
  1. `compile_emf_current` explicitly rejects `interpretation` and `audio_tracks` with:
     `Err("Current instantaneous-field producer does not yet emit acquisition/audio/other interpretation profiles; source parameters were not consumed")`
     and can only author EMF v4 mode `0x0100` (`instantaneous_E_B_v1`).
  2. `CurrentDocument::open` (`document.rs:139-144`) only decodes modes `0x0100` (`instantaneous_E_B_v1`), `0x0101` (`polarimetric_ray_v1`), `0x0103` (`sampled_spectrum_v1`), and `0x0106` (validity mask). It rejects modes `0x0102` (`radiative_transfer_v1`), `0x0104` (`sh_field_coeffs_v1`), `0x0105` (`constitutive_medium_v1`), and `0x0107` (`bioelectric_dipole_v1`) with:
     `Err("Unsupported current EMF typed mode")`.
  3. **Cross-gap hazard:** Because `emf_qac_anatomy_bridge` writes mode `0x0107` (`bioelectric_dipole_v1`) alongside `0x0100`, `0x0101`, and `0x0103`, passing an anatomy-bridge `.emf` file into `verify_emf_current`, `render_current_emf_slice`, `raymarch_current_emf`, or `sonify_current_emf` will fail inside `CurrentDocument::open` until `0x0107` is decoded.
- **Required Update:**
  - Support decoding modes `0x0102`, `0x0104`, `0x0105`, and `0x0107` in `CurrentDocument::open` (`electromagnetics_current/document.rs`) and surface per-mode counts/diagnostics in `verify_emf_current` (`read_host.rs`).
  - Extend `compile_emf_current` (or add typed EMF v4 mode parameters) so `.vibe` scripts can author multi-mode EMF v4 profiles (`0x0100`–`0x0107`) rather than only `0x0100`.

### Gap B4 — Stale EMF v2/v3 Ontology & Catalog Contracts in `ontology/morphisms_04.rs`, `morphisms_07.rs`, `morphisms_01.rs`, and `operations_catalog.rs`

- **Locations:**
  - `C:/github/hypermedia-production/crates/asset-production-vibe/src/ontology/morphisms_04.rs` (lines 58–135)
  - `C:/github/hypermedia-production/crates/asset-production-vibe/src/ontology/morphisms_07.rs`
  - `C:/github/hypermedia-production/crates/asset-production-vibe/src/ontology/morphisms_01.rs`
  - `C:/github/hypermedia-production/crates/asset-production-vibe/src/operations_catalog.rs` (line 33, lines 108–112, line 218)
- **Observed Mismatches Between Docs/Schemas and Runtime:**
  1. `hypermedia.electromagnetics.compile_emf` (`morphisms_04.rs:67-69`): Still documents `"Optional v3 interpretation retains exact physical time... audio_tracks... default without interpretation writes v2"`, even though `compile_emf_current` now writes EMF v4 (`container_version = 4`, `profile = "instantaneous_E_B_v1"`) and **fails closed** on `interpretation` and `audio_tracks`.
  2. `hypermedia.electromagnetics.verify_emf` (`morphisms_04.rs:93`): Still documents the legacy v2/v3 codomain `{valid, container_version, cell_integrity, extension_integrity, extension, audio_track_count, audio_payload_bytes, audio_integrity, chunk_count, voxel_size_meters, total_energy_density, max_poynting_flux}`, whereas `verify_emf_current` (`read_host.rs:116-192`) actually returns:
     `{valid, clocks, frames, index_digest_blake3, container_version: 4, chunk_count, physical_chunk_count, payload_integrity, metadata_integrity, field_records, ray_records, spectrum_records, valid_records, max_abs_e_component_v_per_m, max_e_magnitude_v_per_m, energy_density_j_per_m3: null, energy_scope, provenance}`.
  3. `hypermedia.electromagnetics.render_spectral_slice` (`morphisms_04.rs:119-121`): Still claims `"CIE 1931 spectral wavelength mapping, exponential energy tone-mapping, and Stokes polarization modulation"`, whereas `render_current_emf_slice` renders `"electric_magnitude_slice_palette_v1"`.
  4. `hypermedia.electromagnetics.raymarch_vox0_dda` (`operations_catalog.rs:218`, `morphisms_07.rs`): Still claims `"Sealed .emf or harmonic Vox0 brick + ADM 3+1 lensing mass + Stokes filter"`, whereas `raymarch_current_emf` (`raymarch_host.rs:17-18`) rejects `deflection_mass != 0.0` and projects `"electric_magnitude_grid_alpha_dda_v1"`.
  5. `hypermedia.acoustics.synthesize_tone` (`operations_catalog.rs:33`, `morphisms_01.rs`): Omits documentation/signature for the new optional `emf` argument (`sound.rs:40, 63-93`) and its returned derivative metadata (`derivative_profile: "electric_magnitude_normalized_amplitude_modulation_v1"`).
- **Required Update:**
  Update `operations_catalog.rs` and `ontology/morphisms_{01,04,07}.rs` so argument lists (`fields()`), codomain schemas, and descriptions match the actual EMF v4 (and planned QAC v1) runtime contracts.

### Gap B5 — Zero DICOM (`dicom_codecs`, `dicom_reconstruct`) or Sensing (`sensing::acquisition`, `qualia-etalon-sensing-bridge`) Morphisms

- **Observed Behavior:**
  None of the 148 catalog operations in `crates/asset-production-vibe` expose `qualiaDB`'s newly landed DICOM codecs/reconstruction or `sensing::acquisition` / `qualia-etalon-sensing-bridge` workflows to `.vibe` scripts.
- **Required Update:**
  If `.vibe` production workflows must author/ingest DICOM studies or verified Sensing envelopes directly via `synth`, add dedicated morphisms (and matching ontology/catalog entries) in `crates/asset-production-vibe`.

---

## Part 3 — `synth` CLI, MCP, and Presentation Update Gaps (`C1`–`C4`)

### What *Was* Updated in Commit `639b24de`

- `src/present_qac.rs` + `src/present_qac.js` + `src/present.rs:58, 138-140` + `src/present_project.rs` + `src/project.rs`: `.qac` v1 (`qac\0\0\0\0\0`) assets in a `ProductionSession` or project folder now render a dedicated paint-free HTML inspection card using `StructuralView::open(..., Family::QacV1Candidate, ...)`, `signal::admit`, `AdmittedEnvelope::open_alloc`, and `QualiaPortal.new_qac_reader()` while refusing legacy `Q4AU`/`UA4Q`.

### What Has *Not* Yet Been Updated

### Gap C1 — Standalone `.emf` HTML Presentation Cards Fail Verification on EMF v4 Containers

- **Locations:**
  - `C:/github/synth/src/present.rs` (lines 174–179)
  - `C:/github/synth/src/present_3d.rs`
  - `C:/github/synth/src/present_3d_integrity.rs` (lines 44–54)
- **Observed Behavior:**
  Standalone `.emf` resources in `synth` HTML presentations are routed through `crate::present_3d::render_m64_or_emf_card_body` (`present.rs:174-179`), which calls `present_3d_integrity::inspect` (`present_3d_integrity.rs:44-54`). That inspector calls `qualia_core_db::q42::emf_container::EmfContainerReader::parse(bytes)`, which **only parses legacy EMF v1/v2/v3 headers** (`header_size == 64`, `version` 1..=3).  
  When `hypermedia.electromagnetics.compile_emf` emits an EMF v4 container (`header_size == 128`, `version == 4`), `present_3d_integrity::inspect` fails verification with `"Verification refused by format reader"`.
- **Required Update:**
  Update `present_3d_integrity::inspect` (and card summary rendering in `present_3d.rs`) to detect and inspect EMF v4 containers via `qualia_core_db::container_framing::StructuralView::open(bytes, Family::EmfV4Candidate, ...)` and `qualia_core_db::emf_v4::ProfileReader::open(...)` (matching the pattern used for `.qac` v1 in `present_qac.rs`).

### Gap C2 — `src/mcp_full/contracts.rs` Operation Output Recipes Omit EMF v4 and QAC v1

- **Location:**
  - `C:/github/synth/src/mcp_full/contracts.rs` (lines 7–20)
- **Observed Behavior:**
  `operation_output_recipe` defines explicit output recipes for `compile_10d`, `compile_10d_pbr`, `unwrap_slim`, `encode_wav`, etc., but falls back to `"operation_specific"` for `compile_emf`, `verify_emf`, `render_spectral_slice`, `synthesize_tone` (EMF sonification), and lacks any recipe for `.qac` v1 or anatomy-bridge bundles.
- **Required Update:**
  Add explicit output/inspection recipes in `src/mcp_full/contracts.rs` for EMF v4 operations, QAC v1 operations, and anatomy/bundle outputs.

### Gap C3 — Missing `.10d` + Sibling `.qac` Pairing in `present.rs` / `present_portal.rs`

- **Locations:**
  - `C:/github/synth/src/present.rs` (lines 150–173)
  - `C:/github/synth/src/present_portal.rs`
- **Observed Behavior:**
  `present.rs` checks for sibling `.emf` next to `.10d` (`sibling_with_ext(&mesh_url, "emf")`) when constructing `QualiaPortal` cards, **but does not pair or surface sibling `.qac` v1 containers alongside `.10d` / `.emf`** in the Portal card.
- **Required Update:**
  Pair sibling `.qac` assets alongside `.10d` and `.emf` in `present.rs` and `present_portal.rs` (wire to `QualiaPortal.new_qac_reader()` / audio inspection UI as appropriate).

### Gap C4 — Rebuild Producer Binary (`synth.exe`) and Regenerate `audit-docs` After Wiring

- **Locations:**
  - `C:/github/synth/target-prod/debug/synth.exe` (or active MCP server binary)
  - `C:/github/hypermedia-production/audit-docs`
- **Observed Behavior:**
  Prebuilt binaries and generated documentation indices reflect code only up to their last build/generation timestamp (`audit-docs` still carries its earlier timestamp).
- **Required Update:**
  Once code fixes land, rebuild `synth.exe` (into `target-prod`, not `target` or `target-studio`, and without killing a live MCP server prematurely) and regenerate `C:/github/hypermedia-production/audit-docs` via `rust-audit`.

---

## Part 4 — Prioritized Remediation Roadmap (`UP-01` – `UP-08`)

Execute in dependency order so downstream tooling, ontologies, and binaries stabilize on top of finalized contracts:

| Packet | Repo(s) | Scope & Target Files | Depends On | Planned Verification (to run upon implementation) |
|---|---|---|---|---|
| **UP-01** | `hypermedia-production` | Support EMF v4 modes `0x0102`, `0x0104`, `0x0105`, `0x0107` in `electromagnetics_current/document.rs` and multi-mode authoring in `electromagnetics_current/compile_host.rs` + `read_host.rs` | — | `cargo test -p asset-production-vibe` |
| **UP-02** | `hypermedia-production` | Add `.qac` v1 compile/verify morphisms (`sound.rs` / `acoustics_ops.rs` + `qac_v1_producer`) and wire `emf_qac_anatomy_bridge` (`produce_*_emf_qac_vibe_bundle`) into `lib.rs::AssetHost::invoke_inner` and `living_world_anatomy/` | `UP-01` | `cargo test -p asset-production-vibe` |
| **UP-03** | `synth` | Fix EMF v4 inspection in `src/present_3d_integrity.rs` + `src/present_3d.rs` via `StructuralView::open(..., Family::EmfV4Candidate, ...)` / `ProfileReader::open`; add `mcp_full/contracts.rs` recipes for EMF v4 & QAC v1; pair sibling `.qac` in `present.rs` / `present_portal.rs` | `UP-01`, `UP-02` | `cargo test` in `C:/github/synth`; inspect generated `.emf` & `.qac` cards via `synth produce` |
| **UP-04** | `hypermedia-production` | Reconcile `operations_catalog.rs` and `ontology/morphisms_{01,04,07}.rs` with EMF v4 & QAC v1 contracts; keep `OPERATIONS.len() == ALL_MORPHISMS.len()` invariant passing | `UP-01`, `UP-02` | `cargo test -p asset-production-vibe` (including catalog/ontology count parity tests) |
| **UP-05** | `qualiaDB` (`crates/vibe*`) | Expand `EtalonRenderProvider`, `EtalonSignalProvider`, `EtalonSenseProvider` in `crates/vibe/src/extension_registry/eval_router.rs` & `capability_schema/etalon_vibe_entries.rs`; add `Emf.*`, `Qac.*`, `Dicom.*`, `Sensing.*` invoke IDs in `catalog/ids.rs` + `bind/dispatch.rs` | — | `cargo test -p vibe -p vibescript-abi -p etalon-vibe` |
| **UP-06** | `qualiaDB` + `hypermedia-production` | Wire `HypermediaOntologyProvider` / hypermedia capability schemas cleanly with `vibe`'s `ExtensionRegistry` (closing `validate_only_stub` vs host execution gap) | `UP-04`, `UP-05` | Cross-crate VibeScript integration tests |
| **UP-07** | `hypermedia-production` | Add DICOM (`dicom_codecs`, `dicom_reconstruct`) and Sensing (`sensing::acquisition`, `qualia-etalon-sensing-bridge`) morphisms + ontology/catalog entries if required for `.vibe` production scripts | `UP-05` | `cargo test -p asset-production-vibe` |
| **UP-08** | `vibe-script`, `hypermedia-production`, `synth` | Bump `C:/github/vibe-script/tools/ci/engine-source.json`, rebuild `vibe-lsp` / `vibe-docs` / `vibe-tooling` / `vibe_wasm_bg.wasm`, regenerate `hypermedia-production/audit-docs`, rebuild `target-prod/debug/synth.exe` | `UP-01`–`UP-07` | End-to-end `.vibe` -> `synth produce` -> HTML preview verification |
