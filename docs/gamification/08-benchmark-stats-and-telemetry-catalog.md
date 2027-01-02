# 08 — Real Ecosystem Benchmark Statistics & Telemetry Catalog

**Copyright (c) 2027 Timothy Charles Holborn** — <https://www.linkedin.com/in/ubiquitous/> | `timothy.holborn@gmail.com`  
**License:** CC BY-NC-ND 4.0 (aligned with finite-recoupment Permissive Commons commercial licensing; UDHR Article 27(2) / ICESCR Article 15(1)(c)).

---

## 1. Purpose

Earlier drafts described generic scoring categories without cataloging the **exact, already-implemented benchmark counters, binary preflight checks, physical conservation sweeps, visual triage statistics, and hardware/GPU telemetry** across Synth, `synth-audit`, Etalon, Hypermedia-Production, and QualiaDB.

This document is the authoritative, field-by-field catalog of **all 11 real ecosystem telemetry sources**. Every metric below is converted into an **exact integer-scaled canonical key** (basis points `bps` where `10000 = 100.00%`, milli-Hz `mHz`, micrometres `µm`, microseconds `µs`, `milli-LSB`, `px²`, `ns`, or raw integer counts) for deterministic `DeterministicProofBundle` sealing, AI slashing, Golden Baseline comparisons, and user-defined Custom Awards.

> **Canonical Naming & Integer Scaling Rule:** Source Rust structs may compute diagnostics using `f32`/`f64`. At ingestion into `synthg:DeterministicProofBundle`, every metric is deterministically quantized (`div_round_bankers` or explicit integer scaling) so scoring consensus, N3Logic rules, SHACL shapes, and SHA-256 receipts contain **zero floating-point values**. RDF properties use canonical `camelCase` (`synthg:usesLegacyHexFallback`, `synthg:generalFlashPeakMilliHz` — exact SI `MilliHz`, **never** `MHz`!), mapping 1-to-1 mechanically to `snake_case` JSON/Rust keys (`uses_legacy_hex_fallback`, `general_flash_peak_milli_hz`). Triage & aesthetic thresholds respect the asset's Steward-locked `CreativeIntentProfile` (5 regimes) and `VisualTriageProfile` (8 contexts) documented in **[Doc 11 §4](11-creative-direction-research-artbible-and-dailies.md)**.

---

## 2. Source 1 — Neuro-Symbolic 5-Track Benchmark Harness

* **Owner:** `crates/synth-audit/src/neuro_symbolic_tracks/` (`schema`: `synth.neuro-symbolic-tracks/v1`)
* **Stages / Roles:** `STAGE-4:CRAFT`, `STAGE-5:SUBSTANTIATE`, `STAGE-6:ACTUATE`, `STAGE-8:DERIVE` · `Hero`, `Biome`, `Standard`, `Probe`
* **Key Structs:** `NeuroSymbolicSuiteReport`, `TrackReport`, `MetricEntry`, `SlmAllocationReport`, `HmcMembraneRequest`, `ColorimetricContract`, `HmcColorOverride`

| Track & Source File | Canonical Integer Metric Key | Pass Floor (Bronze) | Gold / Platinum Target | AI Slash Trigger | Custom Award Ready? |
| :--- | :--- | :--- | :--- | :--- | :---: |
| **T1 — SOL (`track1_sol.rs`, `wgsl_step_scan.rs`)** | `max_raymarch_steps` | `<= 31` (`MAX_RAYMARCH_STEPS_CAP`) | `<= 24` / `<= 16` | `OptimisationBudgetViolation` (`>= 32`) | Yes |
| T1 — SLM Aliasing | `slm_pre_alias_bytes` / `slm_post_alias_bytes` | `<= 32_768 B` (`SLM_DEVICE_CAP_BYTES`) | `<= 24_576 B` / `<= 16_384 B` | `OptimisationBudgetViolation` | Yes |
| T1 — SLM Savings | `slm_savings_ratio_bps` | `>= 0` | `>= 3000` / `>= 5000` | — | Yes |
| T1 — SLM Safety | `slm_overlap_violations` | `== 0` | `== 0` | `ArchitecturalPurityViolation` | Yes |
| T1 — RDNA VGPRs | `rdna_vgprs` (`base=12`, pool `256`, gran `4`) | `<= 40` (`RDNA_TARGET_VGPR_BUDGET`; unchk `96`) | `<= 37` / `<= 28` | `OptimisationBudgetViolation` | Yes |
| T1 — RDNA Occupancy | `rdna_waves_per_simd` (`min(16, 256/align4(vgprs))`) | `>= 6` (chk `37` VGPRs vs unchk `2`) | `>= 8` / `>= 10` | — | Yes |
| **T2 — Conservation (`track2_conservation.rs`)** | `brdf_max_recip_err_scaled` (`× 10^9`) | `<= 1000` (`1e-6`) | `<= 100` / `<= 10` | `ShaderBypassViolation` | Yes |
| T2 — BRDF Hemisphere | `brdf_max_hemisphere_refl_bps` | `<= 10200` (`1.02`) | `<= 10000` / `<= 9800` | `ShaderBypassViolation` | Yes |
| T2 — BRDF Ceiling | `brdf_ceiling_violations` | `== 0` | `== 0` | `ShaderBypassViolation` | Yes |
| T2 — Thermal Equilibrium | `thermal_equilibrium_converged` (`4`-mat, `|dT/dt| < 1e-4 K/s`, `[180..600 K]`, basalt > ceramic & wet limestone) | `true` | `true` | `ShaderBypassViolation` | Yes |
| T2 — Membrane Fuzzer | `hmc_membrane_escapes` (`128` adversarial vectors: depth read, out-of-scope buffer, `>31`/unbounded loop, flux `>15_000 W/m²`, control/bidi/comment injection, path traversal, missing DC/PROV) | `== 0` | `== 0` | `LicensingProvenanceViolation` | Yes |
| **T3 — RLVR (`track3_rlvr.rs`, `track3_units.rs`)** | `semantic_token_compression_x100` (`.q42`/`aura` vs raw WGSL) | `>= 1000` (`10.0×` full) | `>= 2500` / `>= 3800` (`38×–40.9×` delta) | — | Yes |
| T3 — Static Verifier | `rlvr_verify_ns_median` (Rungs 1–3, `1000` iters) | `< 1_000_000 ns` (`1 ms`) | `<= 10_000 ns` / `<= 1_000 ns` (~`818 ns`) | — | Yes |
| T3 — SI Units & Frames | `si_unit_violations` (9-dim `[m, kg, s, A, K, mol, cd, sr, nm]` + `WorldSpace`/`ViewSpace`) | `== 0` | `== 0` | `ArchitecturalPurityViolation` | Yes |
| T3 — Advantage Safety | `grpo_rloo_zero_var_safe` | `true` | `true` | — | No |
| **T4 — `.p64` Throughput (`track4_p64_throughput.rs`)** | `int4_parity_max_err_e6` / `int8_parity_max_err_e6` | `<= 1000` (`1e-3`) | `<= 100` / `<= 10` | `ArchitecturalPurityViolation` | Yes |
| T4 — Kernel Speedup | `int4_speedup_bps` / `int8_speedup_bps` (`fused` vs naive dequant+dot) | `>= 10000` (`1.0×`) | `>= 15000` / `>= 25000` | — | Yes |
| T4 — Throughput & Traffic | `fused_int4_tok_per_sec` / `int4_byte_reduction_bps` | `> naive` | `+25%` / `+50%` vs Golden Baseline | — | Yes |
| T4 — Energy Ratio | `j_per_tok_ratio_bps` (modeled `5.0 pJ/B` DRAM, `0.2 pJ/op` FMA) | `>= 10000` | `>= 15000` / `>= 25000` | — | Yes |
| **T5 — Authoring (`track5_authoring.rs`)** | `tier1_pso_hitches` / `tier2_pso_hitches` (`10_000` live polish edits) | `== 0` | `== 0` | `OptimisationBudgetViolation` | Yes |
| T5 — Rebuild Discipline | `tier1_fps_equiv` / `tier4_pso_rebuilds` (`STRUCTURAL_REBUILDS = 16`) | `tier1_fps_equiv >= 60` | `>= 1000` / `>= 10_000` | — | Yes |
| T5 — Colorimetric Guard | `rogue_color_overrides_rejected` (`ACEScg`/`AgX`, `ev ± 0.5`, `peak_nits <= 1000`, `max_diffuse_albedo <= 9000 bps`) | `100%` rejected | `100%` rejected | `AestheticDegradationViolation` | Yes |

---

## 3. Source 2 — 4-View Parity (`ML-DSA-65`-Signed) & ITU-R BT.1702 Harding Flash Safety

* **Owner:** `src/production/qprod_pipeline/parity_harding_verify.rs`, `src/h6_master_export/harding_gate.rs`
* **Stages / Roles:** `STAGE-6:ACTUATE`, `STAGE-7:ACCEPT`, `STAGE-8:DERIVE`, `STAGE-9:SEAL-STREAM` · `Hero`, `Vocational`, `Biome`, `Standard`
* **Key Structs:** `FourViewParityReceiptSummary`, `HardingFlashReceiptSummary`, `HardingSafetyReport`, `TemporalFrameStats`
* **Canonical Views:** `FrontElevation`, `Isometric34`, `OrthoTopDown`, `HeroCloseUp`

| Canonical Integer Metric Key | Pass Floor (Bronze) | Gold / Platinum Target | AI Slash Trigger | Custom Award Ready? |
| :--- | :--- | :--- | :--- | :---: |
| `min_silhouette_iou_bps` (all 4 views) | `>= 9200` (`PARITY_MIN_SILHOUETTE_IOU_BPS`) | `>= 9500` / `>= 9750` | `TargetArtDivergenceViolation` | Yes |
| `min_depth_iou_bps` (all 4 views) | `>= 9200` (`PARITY_MIN_DEPTH_IOU_BPS`) | `>= 9500` / `>= 9750` | `TargetArtDivergenceViolation` | Yes |
| `min_ms_ssim_bps` (all 4 views) | `>= 8800` (`PARITY_MIN_MS_SSIM_BPS`) | `>= 9200` / `>= 9600` | `TargetArtDivergenceViolation` | Yes |
| `total_inverted_normal_pixels` | `== 0` | `== 0` | `ShaderBypassViolation` | Yes |
| `thermal_sanity_passed` | `true` | `true` | `ShaderBypassViolation` | Yes |
| `mldsa65_signed` (`synth-p64-forge/parity-report/v1`) | `true` | `true` | `LicensingProvenanceViolation` | Yes |
| `general_flash_peak_milli_hz` (`\|dY\| >= 0.10`, darker `< 0.80`) | `< 3000` (`< 3.0 Hz`) | `< 2000` / `< 1000` | `OptimisationBudgetViolation` | Yes |
| `red_flash_peak_milli_hz` (`\|dR\| >= 0.20`) | `< 3000` (`< 3.0 Hz`) | `< 2000` / `< 1000` | `OptimisationBudgetViolation` | Yes |
| `harding_violations_detected` / `attenuated_frames` | `0` (`FailClosed`) | `0` / `0` | `OptimisationBudgetViolation` | Yes |

---

## 4. Source 3 — Diagnostic Imaging Pack Triage & Native Visual Statistics

* **Owner:** `crates/synth-audit/src/imaging/triage.rs`, `crates/synth-audit/src/browser/visual.rs`
* **Stages / Roles:** `STAGE-2:SPECIFY` (target art quality), `STAGE-6:ACTUATE` (rendered views) · All visual roles
* **Key Structs:** `PngStats`, `SceneThresholds`, `RawTile`, `TileTriageResult`

| Canonical Integer Metric Key | Pass Floor (Bronze) | Gold / Platinum Target | What Defect It Catches | AI Slash Trigger |
| :--- | :--- | :--- | :--- | :--- |
| `mean_luma_milli` (`0..=255000`) | `8_000..=248_000` | `35_000..=220_000` | Pure black / blown-out white frames | `AestheticDegradationViolation` |
| `std_luma_milli` | `>= 8_000` (`8.0`) | `>= 25_000` / `>= 40_000` | Flat untextured / single-colour renders | `ShaderBypassViolation` |
| `shannon_entropy_milli_bits` | `>= 2_500` (`2.5 bits`) | `>= 4_500` / `>= 6_000` | Degenerate gradient / empty backdrop | `AestheticDegradationViolation` |
| `unique_colors` (exact 24-bit RGB bitset) | `>= 256` (`>= 128` foreground) | `>= 2_048` / `>= 8_192` | Posterized / flat unshaded output | `ShaderBypassViolation` |
| `non_zero_alpha_ratio_bps` | `10000` (when opaque required) | `10000` | Missing background / transparent tear | `AestheticDegradationViolation` |
| `silhouette_coverage_bps` | `>= 300` (`3%` frame min) | `1500..=7500` | Tiny invisible or clipped subject | `TargetArtDivergenceViolation` |
| `border_touch_ratio_bps` | `< 6500` (warn `>= 3500`) | `< 1500` / `== 0` | Camera framing clipping asset edges | `TargetArtDivergenceViolation` |
| `albedo_rgb_stddev_milli` | `>= 6_000` (`6.0`) | `>= 15_000` / `>= 25_000` | Solid-fill untextured albedo | `ShaderBypassViolation` |
| `island_count` (4-connected BFS `>= 16 px`) | `== 1` (single asset) or declared part count | Exact match to planned parts | Floating detached geometry debris | `ArchitecturalPurityViolation` |
| `black_void_ratio_bps` | `< 3500` (warn `>= 1500`) | `< 500` / `== 0` | Unlit holes / backface culling voids | `ShaderBypassViolation` |
| `magenta_sentinel_ratio_bps` | `< 100` (`< 1%`) | `== 0` | Missing texture / shader fallback leak | `ShaderBypassViolation` |
| `front_back_diff_ratio_bps` | `>= 100` (`>= 1%` diff) | `>= 1000` | Flat card or degenerate mirrored fake | `PrematureCompletionViolation` |
| `sky_r_over_b_milli` | Sanity check vs. lighting mood | Matches `TargetArtworkPack` | Inverted dusk/day white balance | — |

---

## 5. Source 4 — WP-6.3 Anti-Placeholder Authoring, Web Delivery, DFM & 3-Piece Golden Gate

* **Owner:** `crates/synth-audit/src/conformance/quality.rs`
* **Stages / Roles:** `STAGE-3:PLAN`, `STAGE-4:CRAFT`, `STAGE-5:SUBSTANTIATE`, `STAGE-7:ACCEPT`, `STAGE-8:DERIVE` · `AssetRole`: `Hero`, `Vocational`, `Standard`, `Biome`, `SharedPart`, `Probe`
* **Key Structs:** `QualityAuditReport`, `BudgetCheckInput`, `BudgetCheckReport`, `BenchmarkGateSpec`, `BenchmarkPieceStatus`, `BenchmarkGateReport`

| Category | Canonical Integer / Bool Metric Key | Pass Floor (Bronze) | Gold / Platinum Target | AI Slash Trigger |
| :--- | :--- | :--- | :--- | :--- |
| **Anti-Placeholder `.vibe`** | `primitive_box_loft_only` | `false` (`Hero`, `Vocational`, `Biome`) | `false` | `ShaderBypassViolation` |
| Authoring Coverage | `cad_morphisms_count` (`bevel`, `inset`, `solidify`, `revolve`, `extrude`, `subdivide_catmull_clark`, `compile_structural_frame`, `drill_hole_stack_and_thread`, `synthesize_enclosure_features`) | `>= 1` (`Hero`/`Vocational`/`SharedPart`) | `>= 3` / `>= 5` | `ShaderBypassViolation` |
| PBR Look-Dev Coverage | `pbr_morphisms_count` (`unwrap_slim`, `compute_mikktspace`, `cook_material_graph`, `bake_mesh_maps_cage`, `generate_mesh_mask`, `height_to_normal`, `validate_pbr_albedo`, `export_packed_texture_set`, `synth_hero_materials`, `synth_auto_realism`, `cook_ktx2_svt`) | `>= 1` (all non-`Probe` roles) | `>= 3` / `>= 6` | `ShaderBypassViolation` |
| Biome / Flora Coverage | `terrain_botany_morphisms_count` (`erode_geomorphic_heightfield`, `fspm_vascular_grow`) | `>= 1` (`Biome`) | `>= 2` | `ShaderBypassViolation` |
| EMF Coverage | `emf_morphisms_count` (`compile_emf`, `emf_v4`, `emit_emf`, `wave_profile`) | Recommended (`Hero`/`Vocational`/`Biome`) | `>= 1` / `>= 2` | — |
| **Web Delivery Caps** | `max_texture_dim_px` | `<= 2048` (`MAX_WEB_TEXTURE_DIM`) | `<= 2048` + SVT KTX2 | `OptimisationBudgetViolation` |
| Single File / Package | `max_file_bytes` / `total_package_bytes` | `< 25 MiB` / `< 250 MiB` | `<= 12 MiB` / `<= 125 MiB` | `OptimisationBudgetViolation` |
| Family Reuse (`sku_count > 3`) | `shared_aref_count` / `shared_atlas_count` | Both `>= 1` | `>= 3` shared parts / atlases | `OptimisationBudgetViolation` |
| **DFM (Fabricated Twins)** | `dfm_watertight` | `true` | `true` | `ArchitecturalPurityViolation` |
| Wall Thickness | `dfm_min_wall_um` | `>= 800` (`0.8 mm`) | `>= 1200` / `>= 1600` | `ArchitecturalPurityViolation` |
| Manifold Cleanliness | `dfm_self_intersections` | `== 0` | `== 0` | `ArchitecturalPurityViolation` |
| **3-Piece Golden Gate** | `golden_gate_passed` (required if `family_size_planned > 3`: `>= 3` distinct pieces covering flagship/vehicle/rack + hero/module/asset + biome slice, each passing triage, conformance, human review & QECP sig) | `true` | `true` | Blocks family scaling |

---

## 6. Source 5 — Pure-CDP Browser, GPU Negotiation & HUD Layout Telemetry

* **Owner:** `crates/synth-audit/src/telemetry_contract.rs` (`webizen.audit-telemetry/v1`), `browser/probes.rs`, `browser/diagnostics.rs`, `browser/telemetry.rs`
* **Stages / Roles:** `STAGE-6:ACTUATE`, `STAGE-8:DERIVE` · Interactive scenes, `.qap` apps, Webizen portals
* **Key Structs:** `WebizenAuditTelemetry`, `GpuNegotiationInfo`, `FrameTimingHistogram`, `RenderSceneCounters`, `SystemGpuReport`, `PerformanceMetricsReport`, `HudOverlapReport`, `PageTelemetry`

| Canonical Integer / Bool Metric Key | Pass Floor (Bronze) | Gold / Platinum Target | AI Slash Trigger |
| :--- | :--- | :--- | :--- |
| `software_rasterizer_fallback` (`swiftshader`, `llvmpipe`, `softpipe`, `subzero`) | `false` | `false` | `OptimisationBudgetViolation` |
| `cross_origin_isolated` (COOP/COEP for SharedArrayBuffer) | `true` | `true` | `ArchitecturalPurityViolation` |
| `frame_time_avg_us` / `frame_time_p95_us` / `frame_time_p99_us` / `frame_time_max_us` | `p95 <= 33_333 µs` (30 fps), `p99 <= 50_000 µs` | `p95 <= 16_666 µs` (60 fps) / `<= 8_333 µs` (120 fps) | `OptimisationBudgetViolation` |
| `fps_avg_milli` / `fps_min_milli` | `fps_avg >= 30_000` | `>= 60_000` / `>= 120_000` | `OptimisationBudgetViolation` |
| `cpu_skinning_fallback` / `cpu_uploaded_vertices` | `false` / `0` (GPU SKL2 active) | `false` / `0` | `ShaderBypassViolation` |
| `lru_evictions` | `<= 5` per eval window | `== 0` | `OptimisationBudgetViolation` |
| `initial_pull_ratio_bps` | `<= 5000` | `<= 2500` / `<= 1000` | `OptimisationBudgetViolation` |
| `merkle_verified_chunks` / `quarantined_peers` | All chunks verified / `0` unexpected | `100%` / `0` | `LicensingProvenanceViolation` |
| `hud_total_overlap_px2` (scaled integer `× 10`) | `== 0` (`0.0 px²`) | `== 0` | `AestheticDegradationViolation` |
| `hud_viewport_coverage_bps` | `<= 3500` (scene remains visible) | `<= 2000` / `<= 1200` | `AestheticDegradationViolation` |
| `page_errors` / `console_errors` / `failed_requests` / `http_errors` / `external_requests` | All `== 0` (`--zero-egress`) | All `== 0` | `PrematureCompletionViolation` |
| `cdp_js_heap_used_bytes`, `cdp_layout_count`, `cdp_recalc_style_count`, `cdp_dom_nodes`, `cdp_task_duration_us` | Bounded regression delta vs. Golden Baseline | `<= -10%` vs. Golden Baseline | — |

---

## 7. Source 6 — `.10d` v2 & `.hmc` / `QBDL` Container Binary Preflight

* **Owner:** `crates/synth-audit/src/browser/preflight/ten_d.rs`, `src/model_validation/output_verify.rs`
* **Stages / Roles:** `STAGE-5:SUBSTANTIATE`, `STAGE-8:DERIVE`, `STAGE-9:SEAL-STREAM` · All `.10d`/`.hmc` assets
* **Key Structs:** `Container10dReport`, `HmcSvtIntegrityReport`, `HmcOntologicalIndexReport`

| Canonical Integer / Bool Metric Key | Pass Floor (Bronze) | Gold / Platinum Target | AI Slash Trigger |
| :--- | :--- | :--- | :--- |
| `has_holo_0x0306` (version `1`, CRC-32C header + payload valid, finite non-inverted AABB) | `true` | `true` | `ArchitecturalPurityViolation` |
| `holo_segment_count` / `holo_wavefield_count` | `<= 4096` / `<= 1024` | Bounded to asset scale | `OptimisationBudgetViolation` |
| `holo_raymarch_steps` | `1..=31` (`< 32` for TDR safety; matches SHACL `sh:maxExclusive 32`) | `<= 24` / `<= 16` | `OptimisationBudgetViolation` |
| `has_prv1` / `has_mat5` / `material_textured` | `true` | `true` | `LicensingProvenanceViolation` / `ShaderBypassViolation` |
| `spurious_skl2_on_static` (`infer_is_static_asset`) | `false` | `false` | `OptimisationBudgetViolation` |
| `aref_records` / `iovr_records` / `inst_records` / `txvr_records` | `aref >= 1` on multi-asset scenes | High reuse, zero duplicated leaves | `OptimisationBudgetViolation` |
| `zeroed_metric_descriptor` | `false` | `false` | `ArchitecturalPurityViolation` |
| **`non_render_ratio_bps`** (`MAX_NON_RENDER_RATIO = 0.15`) | `<= 1500` (`<= 15%`) | `<= 800` / `<= 300` | `OptimisationBudgetViolation` |
| `hmc_mat4_texture_digests_verified`, `svt_ktx2_verified`, `exr_16bit_verified`, `material_dag_verified` | All declared entries verified | `100%` | `ArchitecturalPurityViolation` |
| `onto_bytes_read`, `onto_range_reads`, `onto_entity_count`, `onto_meronymy_link_count`, `onto_tier_chunk_count`, `onto_structural_cohort_count`, `onto_waveband_coverage_count`, `onto_transduction_link_count`, `page_aligned_4096` | `page_aligned_4096 == true`, range-read under cap | `range_read_hydration_bps <= 2500` | `OptimisationBudgetViolation` |

---

## 8. Source 7 — H6 Master Export, EXR Tile Seams & Procedural `.qac` Spatial Audio

* **Owner:** `src/h6_master_export/exr_cmaf.rs`, `src/h6_master_export/qac_spatial.rs`
* **Stages / Roles:** `STAGE-8:DERIVE`, `STAGE-9:SEAL-STREAM` · Chronicles, hero films, `exhibit` masters
* **Key Structs:** `ColorimetryProfile`, `SeamCheckReport`, `H6CmafMasterManifest`, `QacSpatialMetadata`, `AeroAcousticEnvelopeSample`

| Canonical Integer / Bool Metric Key | Pass Floor (Bronze) | Gold / Platinum Target | AI Slash Trigger |
| :--- | :--- | :--- | :--- |
| `h6_colorimetry_bt2020_linear_half` (`BT.2020`, `Linear-Scene-Referred-HALF`, `D65`, `16`-bit, `STU-10-HeroWavelength-4Band`) | `true` | `true` | `AestheticDegradationViolation` |
| **`exr_seam_max_milli_lsb`** (`max_delta_lsb_8bit × 1000`) | `< 1000` (`< 1.0 LSB`) | `< 250` / `< 50` | `AestheticDegradationViolation` |
| **`procedural_aero_acoustic_only`** (`static_wind_loop_ref == None`) | `true` | `true` | `ShaderBypassViolation` |
| `qac_channel_count`, `qac_sample_rate_hz`, `qac_waveband_covered` | Matches declared layout (HOA/WFS) | Full multi-band coupling verified | `OptimisationBudgetViolation` |

---

## 9. Source 8 — Anatomical Radial Topology & 4-Regime Pathology

* **Owner:** `src/model_validation/radial_topology.rs`, `src/model_validation/shex_n3_shacl.rs`
* **Stages / Roles:** `STAGE-4:CRAFT`, `STAGE-5:SUBSTANTIATE` · Biosphere fauna/flora/medical `CharacterizedForm`
* **Key Metrics:** `cavity_sdf_contained` (`phi <= -epsilon`), `suspended_by_id_present`, `radial_depth_ordered` (`d ∈ [0..10000 bps]`: periosteum `0..800` → ligament `500..2000` → muscle `1500..7500` → subcutis `7500..9200` → dermis `9200..10000`), `det_f_volume_bps` (`8500..=11500`), `max_enthesis_uv_drift_um` (`<= 100 µm`, `>= 2` bindings), `retinaculum_pulleys_present`, `independent_rash_mesh_count` (`== 0`), `doid_hp_exception_authorized`.

---

## 10. Source 9 — Inverse Semantic Polish & Coupled World-Model Gradients

* **Owner:** `src/inverse_polish/mod.rs`, `loss_moments.rs`, `vibe_delta_emit.rs`
* **Stages / Roles:** `STAGE-4:CRAFT`, `STAGE-6:ACTUATE` · Target-Artwork material fitting & `.emf`/`.m64`/`.10d` coupling
* **Key Metrics:** `inverse_polish_rel_loss_bps` (`final_loss / initial_loss <= 2500`, Platinum `<= 500`), `vjp_fd_rel_err_e6` (`< 100` = `1e-4`), `jacobian_state_action_rel_err_e6` (`< 100` = `1e-4`), `dc_prov_digest_valid` (`true`, tamper-fail-closed).

---

## 11. Source 10 — `.p64` Forge 5-Gate Arena & Provenance Cost Lineage

* **Owner:** `crates/synth-p64-forge/src/arena.rs`, `src/my_agents_provenance.rs`
* **Stages / Roles:** `STAGE-5:SUBSTANTIATE`..`STAGE-9:SEAL-STREAM` & `.p64` cartridge signing
* **Key Metrics:** `arena_gate1_js_suppression`..`arena_gate5_settlement_parity` (all `true`), `max_ground_gap_mm` (`<= 25` mm, Gold `<= 10`, Platinum `<= 2`), `u_p64`, `u_q42`, `nquins_resolved`, `n3_rules_fired`, `hmc_media_uris_cited`, `QarConstructAttemptCost` (`human_effort_minutes`, `expense_cents`, `energy_millijoules`, `employed_in_final_asset`), `DirectoryAssetReadinessContext` valid.

---

## 12. Source 11 — Cross-Stack Codebase, Systems & Build Benchmarks

* **Owner:** `synth-audit codebase` (`crates/synth-audit/src/codebase/`) and `qualiaDB/docs/plans/optimisation-audit-2026-12-31/`
* **Stages / Roles:** `DomainQualiaKernel`, `DomainOptimisation`, CI & release gates

| Metric Key | Target / Floor | Reference Benchmark (2026-12-31 Wave 3–4 Audit) |
| :--- | :--- | :--- |
| `module_loc_max` | `< 500` LOC target / `< 1200` monolith ceiling | `313` files `>= 1200` LOC baseline tracked down |
| `clone_density_per_kloc` | Trend strictly non-increasing vs. baseline | `14,775` `.clone()` / `3.52M` LOC cross-stack baseline |
| `lock_contention_count` (`Mutex`/`RwLock`) | Zero hot-path lock acquisitions in `FixedArena` | `563` Mutex / `95` RwLock baseline |
| `cargo_lock_duplicate_pkgs` | Trend down; **zero** git-rev split brain (`OPT-BLD-01`) | Strictly `1` canonical rev per git dep across 7 repos |
| `peak_compile_rss_mib` | `<= 7168 MiB` (`<= 7 GiB` CI runner ceiling) | `11.805 GiB → 5.933 GiB` (`OPT-BLD-04`) |
| `vibe_value_size_bytes` | `<= 32 B` | `104 B → 32 B` (`OPT-VIBE-01`) |
| `nquin_parity_5field_ok` | `true` (all 5 fields XOR-verified) | `OPT-QDB-01` |
| `q42_sentinel_heap_allocs` / `bytes` | `0` allocs / `<= 42 MiB` | `FixedArena` `assert_zero_alloc` |
| `wasm_egraph_arena_bytes` | `<= 1.5 MiB` | `NS-WP3` bounded compactor |

---

## 13. Sources 12–14 — Storytelling, Multi-Runtime Drivers & `.qap`/`.qar`/BioPortal (`COV-09`)

* **Source 12 — `synth_story_*` 8-Step Pipeline:** `CausalConceptDAG` 5-track integrity, flicks determinism, `QECP-87` consent Story Bible, Fountain/`.fdx`↔`.vibe` round-trip, 6-ch `OpenEXR` previs, and `C2PA`/EPUB/PDFX-4 assembly (`story_pipeline.rs`).
* **Source 13 — `synth-audit` Multi-Runtime Drivers & `vibe_runner` (`crates/synth-audit/src/driver/`):** All 5 `DriverKind`s (`chromium_cdp`, `webdriver_bidi`, `chora_ipc`, `etalon_gpu` `GpuPassTiming` quantized to `us`, and `aether_rsx` AccessKit tree checks) plus sharded `vibe_runner` suite metrics (`multi_driver_audit.rs`).
* **Source 14 — `qap-compiler` (`.qap`/`.qar`) & `synth_bioportal`:** `QAP\0` 64-byte alignment, CBOR-LD `0xD9 0x05 0x01`, Sanctuary Staging Quarantine (`collect != activate`), `.qar` 4-timestamp *Evidence Act* chain-of-custody, and `synth_bioportal` zero-OWL refactor verification (`qap_qar.rs`, `bioportal_gis.rs`).

---

## 14. Extended Creative-Pipeline Metrics (Cross-Reference)

Technical art hygiene (`texelDensityDeviationBps`, `uvAreaDistortionP95Bps`, `uvPackUtilizationBps`, `uvSeamGutterPx`, `pivotGroundingConventionOk`), cross-LOD continuity (`lodMaxSilhouettePopBps`, `lodMeanLumaShiftBps`, `impostorSilhouettePsnrMilliDb`), `synth_colab` remediation (`colabRemediationStepsPassed`), scene lighting continuity (`cutExposureJumpMilliEv`, `sceneWhiteBalanceDriftKelvin`), 4-layer A/V sync (`avSyncMaxOffsetMs`, `truePeakMilliDbtp`), and living-asset ROM/FACS motion (`romSelfIntersectionTris`, `locomotionFootSlideMaxMm`, `facsVisemeSyncErrMaxMs`) are specified in **[Doc 03](03-optimisation-and-quality-benchmarks.md)** and **[Doc 11](11-creative-direction-research-artbible-and-dailies.md)**. Host-side CDP cross-verification (nonce/HMAC anti-spoofing against DOM telemetry injection) is enforced on all Domain E metrics.
