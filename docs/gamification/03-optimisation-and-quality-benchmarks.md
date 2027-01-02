# 03 — Optimisation & High-Fidelity Quality Benchmarks

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** CC BY-NC-ND 4.0 (aligned with finite-recoupment Permissive Commons commercial licensing; UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## 1. Principle: High Quality AND High Optimisation

A production deliverable in Synth earns **maximum quality multipliers** only when it clears **both** fidelity floors (visual, spectral, acoustic, topological, semantic) and optimisation budgets (geometry, container size, streaming hydration, GPU frame time, memory sentinel, and resource economy).

Each metric below maps to an integer / basis-points key inside `synthg:DeterministicProofBundle` and defines four tiers. For the complete field-by-field catalog of **all 11 real ecosystem telemetry sources** (including Neuro-Symbolic Tracks 1–5, imaging triage, WP-6.3 web/DFM/3-piece gate, and H6 EXR/QAC stats), see **[Doc 08 — Real Ecosystem Benchmark Stats & Telemetry Catalog](08-benchmark-stats-and-telemetry-catalog.md)**. For environment fingerprinting, Golden Baselines, multi-repeat statistics, and 4-axis Pareto scoring, see **[Doc 09 — Benchmarking Methodology & Calibration](09-benchmarking-methodology-and-calibration.md)**.

* **Fail (Slashed for AI / Blocked for Seal):** Fails mandatory pass floor.
* **Pass / Bronze (`10000 bps` multiplier):** Meets production floor; eligible for `STAGE-9:SEAL-STREAM`.
* **Silver (`11000 bps`) / Gold (`12500 bps`) / Platinum (`14000 bps`):** Achieves exemplary craftsmanship and optimisation headroom, also eligible to trigger user-defined Custom Awards (see [Doc 04](04-custom-awards-and-achievements.md)).

---

## 2. Six-Domain Quality & Optimisation Benchmark Matrix

### Domain A — Geometry, Holographic `.10d` v2 & Anatomical Topology

| Metric Key (`bps` or integer) | Pass Floor (Bronze) | Gold Target | Platinum Target | Measurement Source |
| :--- | :--- | :--- | :--- | :--- |
| `holo_v2_section_present` | `true` (`HOLO` `0x0306` present in every `.10d`) | `true` + `M64HoloRecord` | `true` + `M64HoloRecord` + `EulerianWavefieldRecord` | `synth_validate_model`, `synth-audit preflight` |
| `harmonic_lod_levels_k` | `>= 2` (`k=0..1`) | `>= 4` (`k=0..3`) | `>= 5` (`k=0..4+` surface microstructure) | `.10d` `HOLO` header inspection |
| `geometricCurvatureScoreBps` | `>= 7500` | `>= 8750` | `>= 9400` | Etalon surface/field curvature probe |
| `vertex_count` / `tri_count` (per leaf) | **`TargetBandFuzzy`** (`[hard_min, sweet_low, sweet_high, hard_max]`, [Doc 16](16-qualiadb-logic-engines-and-non-monotonic-metrics.md)); cap `<= 200_000` / `<= 400_000` | Inside `[sweet_low, sweet_high]` (`10000 bps` — shrinking below `sweet_low` **never** scores higher!) | `AnalyticHoloProxy` (`<= 12` proxy tris) or sweet-spot + high `fidelityPer10kTrisBps` | `synth_verify_outputs` (KLOD) |
| `simplify_optimize_delta_bps` | Valid watertight manifold (`hypermedia.manifold.simplify mode=optimize`) | `>= 2500` (25% size drop, `< 100 bps` silhouette loss) | `>= 4500` (45% drop, `< 50 bps` loss) | `hypermedia.manifold.simplify` receipt |
| `aref_inst_dedup_ratio_bps` (assemblies) | `>= 5000` (no duplicated identical leaves) | `>= 8000` | `>= 9500` (pure `AREF`/`IOVR`/`INST`) | `.10d` `AREF`/`IOVR`/`INST` section audit |
| `raymarch_max_steps` | `< 32` steps (GPU TDR safety) | `<= 24` steps | `<= 16` steps | `holographic_standalone.wgsl` probe |
| `cavity_sdf_containment` (biosphere anatomy) | `phi <= -epsilon`, `parent_cavity_id` + `suspended_by_id` | + radial `d in [0, 1]` ordering | + `det(F) in [0.85, 1.15]` volume preservation | `synth_validate_model` (`radial_topology`) |
| `max_enthesis_uv_drift_um` | `<= 100` µm (`1e-4` m), `>= 2` bindings | `<= 50` µm | `<= 10` µm | `synth_validate_model` |
| `non_render_ratio_bps` (`.10d` payload) | `<= 1500` (`MAX_NON_RENDER_RATIO = 0.15`) | `<= 800` | `<= 300` | `synth-audit preflight` (`ten_d.rs`) |
| `spurious_skl2_on_static` | `false` on static geomorphic/architectural assets | `false` | `false` | `synth-audit preflight` (`ten_d.rs`) |
| `primitive_box_loft_only` | `false` for `Hero`, `Vocational`, `Biome` | `false` + `>= 3` CAD/PBR morphisms | `false` + `>= 5` CAD/PBR + EMF | `synth-audit conform` (`quality.rs`) |
| `dfm_watertight` / `dfm_min_wall_um` / `dfm_self_intersections` (fabricated twins) | `true` / `>= 800` µm (`0.8 mm`) / `0` | `>= 1200` µm | `>= 1600` µm | `check_web_and_dfm_budgets` (`quality.rs`) |
| `texel_density_deviation_bps` / `uv_area_distortion_p95_bps` / `uv_pack_utilization_bps` | `<= 2500` / `<= 1500` / `>= 6500` | `<= 1500` / `<= 800` / `>= 7800` | `<= 750` / `<= 400` / `>= 8600` | `unwrap_slim` / `validate_pbr_albedo` |
| `uv_seam_gutter_px` / `uv_unintentional_overlap_bps` / `mikktspace_tangent_handedness_ok` / `pivot_grounding_convention_ok` | `>= 8 px` (2K) / `0` / `true` / `true` | `>= 16 px` | Zero bleed at `H3` | `pad_uv_seams`, `compute_mikktspace`, `INST` audit |
| `lod_max_silhouette_pop_bps` / `lod_mean_luma_shift_bps` / `lod_hysteresis_margin_bps` / `impostor_silhouette_psnr_milli_db` | `<= 350` / `<= 300` / `>= 500` / `>= 28_000` | `<= 150` / `<= 150` / `>= 33_000` | `<= 50` / `<= 50` / `>= 38_000` | `verify_semantic_lod_transition`, `verify_impostor_silhouette_psnr` |

> **Anti-Flattening Rule:** Any multi-asset Scene that copies leaf geometry inline instead of composing external leaf `.10d` containers via `AREF` / `IOVR` / `INST` fails `aref_inst_dedup_ratio_bps` and incurs `OptimisationBudgetViolation` for AI builders.

### Domain B — Target-Art Parity, Materials, Spectral Radiance & Imaging

| Metric Key | Pass Floor (Bronze) | Gold Target | Platinum Target | Measurement Source |
| :--- | :--- | :--- | :--- | :--- |
| `uses_legacy_hex_fallback` | `false` (strict spectral/AgX) | `false` | `false` | `evaluate_acceptance_gate` |
| `spectralAcousticCoherenceBps` | `>= 8000` | `>= 9000` | `>= 9600` | `.emf` / `.qac` waveband coherence probe |
| `targetArtParityBps` (when Target Art pack exists) | `>= 6500` | `>= 8200` | `>= 9200` | `inverse_polish` radiance-moment delta + multi-view silhouette IoU |
| `inverse_polish_rel_loss_bps` | `<= 2500` (75% drop vs. initial state) | `<= 1000` (90% drop) | `<= 500` (95% drop, VJP rel_err `< 1e-4`) | `src/inverse_polish` receipt |
| `auto_realism_guild_compliance` | Required techniques active (`AgX` over `ACES`, anti-*Liquidambar* guard where flora applies) | All domain-applicable techniques active | + Hero material slice verified (`synth_hero_materials`) | `synth_auto_realism` receipt |
| `svt_ktx2_mip_tail_efficiency_bps` | `H0`–`H6` DAG cooked; zero uncompressed raw bloat | `>= 6000` (60% compression vs. raw RGBA) | `>= 7500` + zero seam artifacts | `synth_cook_dag` receipt |
| `activeShaderDispatches` | `>= 1` (for shader-requiring tasks) | All declared pipelines bound & executed | Zero dead uniforms / zero redundant full-screen passes | Etalon pipeline telemetry |
| `min_silhouette_iou_bps` / `min_depth_iou_bps` / `min_ms_ssim_bps` (4-view `ML-DSA-65`) | `>= 9200` / `>= 9200` / `>= 8800` (`0` inverted normals) | `>= 9500` / `>= 9500` / `>= 9200` | `>= 9750` / `>= 9750` / `>= 9600` | `parity_harding_verify.rs` |
| `magenta_sentinel_ratio_bps` / `black_void_ratio_bps` / `border_touch_ratio_bps` | `< 100` / `< 3500` / `< 6500` | `0` / `< 500` / `< 1500` | `0` / `0` / `0` | `imaging/triage.rs` |
| `brdf_ceiling_violations` / `hmc_membrane_escapes` / `rdna_vgprs` / `rdna_waves_per_simd` | `0` / `0` / `<= 40` / `>= 6` | `<= 37` VGPRs / `>= 8` waves | `<= 28` VGPRs / `>= 10` waves | `neuro_symbolic_tracks` T1–T2 |
| `tier1_pso_hitches` / `tier2_pso_hitches` | `0` / `0` (`10_000` live polish edits) | `tier1_fps_equiv >= 1000` | `>= 10_000` + `100%` rogue colour reject | `neuro_symbolic_tracks` T5 |

### Domain C — Acoustics, Matter, Kinetics & Temporal Safety

| Metric Key | Pass Floor (Bronze) | Gold Target | Platinum Target | Measurement Source |
| :--- | :--- | :--- | :--- | :--- |
| `qac_lufs_and_spatial_ok` | `.qac` present, LUFS in target band, no clipping | + HOA/WFS spatial motor alignment | + Acoustic-EMF material coupling verified | `synth_verify_outputs`, `synth_h6_master_export` |
| `procedural_aero_acoustic_only` (`static_wind_loop_ref == None`) | `true` | `true` + Strouhal envelope validated | `true` + multi-band wavefield coupling | `h6_master_export/qac_spatial.rs` |
| `av_sync_max_offset_ms` / `qac_spatial_falloff_monotonic` / `true_peak_milli_dbtp` | `<= 33` / `true` / `<= -1000` | `<= 16` | `<= 8` + `>= 6 dB` ducking | 4-Layer Soundscape ([Doc 11 §6](11-creative-direction-research-artbible-and-dailies.md)) |
| `skl2_rom_calisthenics_passed` / `rom_self_intersection_tris` / `locomotion_foot_slide_max_mm` / `facs_viseme_sync_err_max_ms` | `true` / `0` / `<= 15` / `<= 40` | `<= 6 mm` / `<= 20 ms` | `<= 2 mm` / `<= 10 ms` + secondary passivity | 12-pose ROM & FACS/CPG checks |
| `cut_exposure_jump_milli_ev` / `scene_white_balance_drift_kelvin` | `<= 1500` / `<= 600 K` | `<= 750` / `<= 300 K` | `<= 350` / `<= 150 K` | Scene continuity vs. `ArtBible` ([Doc 11 §6](11-creative-direction-research-artbible-and-dailies.md)) |
| `exr_seam_max_milli_lsb` (`H6` EXR tiles) | `< 1000` (`< 1.0 LSB`) | `< 250` | `< 50` | `h6_master_export/exr_cmaf.rs` |
| `m64_field_continuity_ok` | `.m64` continuous, zero NaN/Inf | + terrain/hydrology bounds validated | + coupled `∂State/∂Action` Jacobian verified | `synth_validate_model`, `inverse_polish` |
| `max_ground_gap_mm` (grounded entities) | `<= 25` mm | `<= 10` mm | `<= 2` mm | `synth arena` Gate 3 (`ethology`) |
| `xpbd_skl2_substep_stability_ok` | Zero divergence across eval window | `<= 4` substeps at 60 Hz | `<= 2` substeps + GPU skinning active | `webizen.audit-telemetry/v1` |
| `harding_pse_max_flash_hz_milli` | `< 3000` (`< 3.0 Hz` strict cap) | `< 2000` (`< 2.0 Hz`) | `< 1000` (`< 1.0 Hz`) | `synth_story_adapt_audience`, `synth_h6_master_export` |
| `temporal_bounds_defined` | `true` for every `.vibe` weave | + deterministic tick rate declared | + zero frame-rate-dependent physics drift | `evaluate_acceptance_gate` |

### Domain D — Container, Streaming, Memory & Sentinel Optimisation

Synth enforces explicit budget profiles (from `AGENTS.md` / `synth_produce_present`). **The 42 MiB Prolog Sentinel applies strictly to `.q42` symbolic reasoning hot-paths**—never confuse it with graphics container rings or `.p64` VRAM budgets.

| Profile | Packed `.10d` Ring Cap | Aggregate Resources Cap | Package Cap | Primary Use |
| :--- | :---: | :---: | :---: | :--- |
| `preview` | 16 MiB | 64 MiB | 80 MiB | Fast thumbnail / widget / low-memory preview |
| `production16` / `authoring` (default) | 128 MiB | 2 GiB | 2,304 MiB | Standard high-detail asset & scene production |
| `exhibit` | 512 MiB | 4 GiB | 4,608 MiB | Lossless multi-section `.10d` v2 / Open Master archive |

| Metric Key | Pass Floor (Bronze) | Gold Target | Platinum Target | Measurement Source |
| :--- | :--- | :--- | :--- | :--- |
| `profile_budget_compliant` | Within declared profile ring / aggregate / package **and** inside `TargetBandFuzzy` `payloadBytes` envelope ([Doc 16 §1.4](16-qualiadb-logic-engines-and-non-monotonic-metrics.md) — smallest file does not win!) | Sweet spot + high fidelity-gated `fidelityPerMiBBps` | `10000 bps` fuzzy membership + NSGA-III non-dominated | `synth_produce_present`, `synth_verify_outputs` |
| `page_aligned_4096` (`QBDL`/`.hmc`) | `true` | `true` | `true` + aligned `.qap` 64-byte sub-entries | `qprod seal` (`SealStreamReport`) |
| `range_read_hydration_bps` (`bytes_read / total_bundle_bytes`) | `<= 5000` (loads header + visible slice without full-file pull) | `<= 2500` | `<= 1000` | `SealStreamReport` |
| `q42_sentinel_heap_allocs` | `0` allocs, `<= 42 MiB` `FixedArena` | `<= 21 MiB` arena peak | `<= 8 MiB` arena peak | QualiaDB `assert_zero_alloc` harness |
| `deterministic_sha256_replay` | `true` (2 independent runs match byte-for-byte) | `true` across 2 hosts/builds | `true` + `QECP-87` signed receipt | `synth produce` replay, `synth arena` Gate 5 |
| `qar_scratch_pruned_ratio_bps` | Superseded drafts archived to `.qar`, not hot `.q42` | `>= 8000` hot-path cleanliness | `10000` (zero stale scratch blobs in hot package) | `synth_upgrade_assets`, `.qar` ledger check |
| `license_cbld_sealed` | `source-asset-licensing.n3` + `CBLD` + `PROV` valid | + Open Master manifest emitted | + 4-stage `synth-audit conform --shapes all` clean | `synth_convert_3d`, `synth-audit conform` |

### Domain E — Runtime GPU & Pure-CDP Browser Telemetry (`synth-audit`)

All browser/runtime checks are **JavaScript-free** and driven via `synth-audit` pure-CDP drivers inspecting `<script id="webizen-audit-telemetry" type="application/json">` (`webizen.audit-telemetry/v1`).

| Metric Key | Pass Floor (Bronze) | Gold Target | Platinum Target | Measurement Source |
| :--- | :--- | :--- | :--- | :--- |
| `frame_time_p95_us` (1080p hardware GPU) | `<= 33_333` µs (30 fps) | `<= 16_666` µs (60 fps) | `<= 8_333` µs (120 fps) | `webizen.audit-telemetry/v1` |
| `frame_time_p99_us` (spike resilience) | `<= 50_000` µs | `<= 22_000` µs | `<= 12_000` µs | `webizen.audit-telemetry/v1` |
| `dual_backend_parity_bps` (`webgpu` vs `webgl2`) | `>= 9000` (both render non-empty, scene asserted) | `>= 9500` | `>= 9800` | `synth-audit vibe verify_dual_backend.vibe` |
| `external_egress_requests` | `0` (`--zero-egress`) | `0` | `0` | `synth-audit check` |
| `js_eval_calls` | `0` | `0` | `0` | `synth-audit check` |
| `lru_eviction_thrash_count` | `<= 5` per evaluation window | `0` | `0` | `webizen.audit-telemetry/v1` |
| `software_rasterizer_fallback` / `cpu_skinning_fallback` | `false` / `false` | `false` / `false` | `false` / `false` + `cross_origin_isolated == true` | `telemetry_contract.rs`, `browser/probes.rs` |
| `hud_total_overlap_px2` / `hud_viewport_coverage_bps` | `0` / `<= 3500` | `0` / `<= 2000` | `0` / `<= 1200` | `browser/probes.rs` |
| `web_delivery_caps` (`max_texture_dim_px` / `max_file_bytes` / `total_package_bytes`) | `<= 2048` / `< 25 MiB` / `< 250 MiB` | `<= 12 MiB` / `<= 125 MiB` | + `shared_aref_count >= 3` & `shared_atlas_count >= 3` | `conformance/quality.rs` |

### Domain F — Resource, Token & Energy Economy

Recorded as `oc:ResourceObservationUnit` receipts (and linked to `QarConstructAttemptCost` in `src/my_agents_provenance.rs`). Unknown measurements are tagged explicitly as `Unknown`—**never encoded as zero**.

| Metric Key | Pass Floor (Bronze) | Gold Target | Platinum Target | Measurement Source |
| :--- | :--- | :--- | :--- | :--- |
| `token_budget_ratio_bps` (`actual / par`) | `<= 20000` (AI slash above 2× par) | `<= 10000` (at/under par) | `<= 6500` (35%+ under par) | `pulse` runner telemetry |
| `wall_clock_ratio_bps` (`actual / par`) | `<= 20000` | `<= 10000` | `<= 7000` | `pulse` runner telemetry |
| `energy_millijoules_ratio_bps` | Measured & recorded (if `Unknown`, Domain F caps at Bronze `10000 bps` & delta bonus `0`) | `<= 10000` | `<= 7000` | `QarConstructAttemptCost` / hardware counter |
| `blind_edit_count` | `0` | `0` | `0` | `pulse` read-before-edit trace audit |
| `first_pass_substantiated` | Passes `STAGE-5`..`STAGE-7` in `<= 2` turns | First pass (`1` attempt) | First pass + zero Breaker findings | `EscrowLedgerRecord` |

---

## 3. Composite Quality Multiplier Computation (Proportional `|D_app|`, Integer `bps`)

To prevent gaming one metric or unfairly starving narrow-domain tasks (`STAGE-1`, `DomainQualiaKernel`), `QualityMultiplierBps` scales strictly over the **applicable domains `D_app`** (`|D_app| >= 1`) for the objective's `CreativeIntentProfile`:

| Tier | `QualityMultiplierBps` | Exact Integer Qualification Rule (`0` applicable metrics below Pass Floor) |
| :--- | :---: | :--- |
| **Fail** | `0` (blocked) | Any mandatory applicable metric below Pass Floor |
| **Pass / Bronze** | `10000` | All mandatory applicable metrics pass |
| **Silver** | `11000` | `gold_or_plat_count * 10000 >= 3333 * |D_app|` (`>= 1/3` applicable domains at Gold+) |
| **Gold** | `12500` | `gold_or_plat_count * 10000 >= 6667 * |D_app|` (`>= 2/3` applicable domains at Gold+) |
| **Platinum** | `14000` | `gold_or_plat_count == |D_app|` AND `plat_count * 10000 >= 5000 * |D_app|` (`>= 50%` at Platinum) |
| **Steward Excellence** | `15000` | Platinum + signed natural-person Steward commendation (`did:qi`) |

> **Trusted Host-Side CDP Verification:** `synth-audit` cross-checks DOM `webizen.audit-telemetry/v1` against host-side CDP truth (`SystemInfo.getInfo`, `Performance.getMetrics`, compositor timestamps) with a per-run nonce/HMAC. Any discrepancy `> 10%` triggers `PrematureCompletionViolation` (`-150 pts`).

---

## 4. Target-Artwork Parity Protocol (`STAGE-2` → `STAGE-6`)

Comparing finished 3D/Holographic assets against 2D concept/image-generation target artwork is notoriously subjective if left unanchored. Synth makes it structured and auditable:

1. At `STAGE-2:SPECIFY`, store the approved Target Artwork Pack under `assets/target-art/` with SHA-256 digests, camera angle labels, lighting exposure metadata, and `oa:` annotations describing key visual features (silhouette, material wetness/roughness, colour mood, focal hierarchy).
2. At `STAGE-6:ACTUATE`, render matching views (`front-view-assumed.png`, `side-view-assumed.png`, `three-quarter-view-assumed.png`, or matching Story `previs` camera).
3. Compute deterministic proxy metrics:
   * Radiance-moment delta (albedo/mean/variance/specular highlights via `src/inverse_polish/loss_moments.rs` — AgX-aligned, not naive raw RGB).
   * Silhouette & framing overlap (`IoU` in `bps`) for orthographic turnarounds.
   * Palette hue/luminance distribution earth-mover distance converted to `0..=10000 bps`.
4. Feed metrics + side-by-side contact sheet PNG into `STAGE-7:ACCEPT` so the natural-person Steward performs final aesthetic calibration with full evidence rather than guesswork.
