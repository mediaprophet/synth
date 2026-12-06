# Agentic category instructions

Read [`../AGENTS.md`](../AGENTS.md) first. This directory is the **per-category handbook** so agents load only the morphisms they need. `AGENTS.md` is the index (house rules, MCP tools, DCC mapping). `GEMINI.md` is the Antigravity always-on digest.

`OPERATIONS` and `ontology::MORPHISMS` must contain the same IDs (`1,186` morphisms = `150` baseline + `1,036` expansion, backed by `3,558` `NQuin48` triples across `84` categories). The per-category tables below describe the 150-operation baseline, and the **Expansion Discovery** section below indexes the 1,036 expansion morphisms (`WP-01`..`WP-49`, `WP-40` + Waves 3B–3E + Waves 4A–4J + Waves 5A–5F Volume IV Plenum + Waves 6A–11 Volume III Pillars 13–18 + Waves 12–14 Volume II Pillars 1–12). Use `synth_find` (`q=<keyword>`) or `synth_operations` for live discovery of all 1,186 morphisms and the [implementation ledger](../docs/CODEX-SWARM-IMPLEMENTATION-LEDGER.md) for expansion and audit status.

## Protocol

1. Call MCP `synth_find` / CLI `synth find <keyword>`.
2. Open **only** the matching file in this directory.
3. Read that file's ID + args table, crates, and produce-path notes.
4. Call `synth_operation_contracts` (`id=` or `q=`) for the typed output recipe.
5. Invoke every id with `capability.invoke` inside `synth_produce_present`. `vibe_invoke` is a different Poet snapshot.

## What each file contains

Every category file has the same shape:

- Title with morphism count
- Find keywords (`synth_find q=...`)
- Implementing Hypermedia crates
- Full morphism ID + argument table
- Caps, produce-path notes, and familiar-name aliases where they matter
- Cross-links to sibling categories
- Link back to this README and `../AGENTS.md`

Do not paste these tables into `AGENTS.md`. That file must stay an index so Antigravity's 24KB `GEMINI.md` budget is not blown by 150 ids.

## Files

| File | Category | Morphisms | Open when |
|---|---|---|---|
| [locus.md](locus.md) | locus | 15 | 2D profiles, splines, booleans, GIS vectors, WGS84 sketch |
| [manifold.md](manifold.md) | manifold | 27 | 3D CAD, `.10d`, booleans, loft/revolve, Camera3D albedo |
| [surface.md](surface.md) | surface | 8 | UV, MikkT, BSDF, PBR bake, MaterialX |
| [radiance.md](radiance.md) | radiance | 30 | PNG/PSD, grade, LUT, sprites, SDFGI |
| [glyph.md](glyph.md) | glyph | 7 | HarfBuzz, MSDF, Knuth-Plass |
| [layout.md](layout.md) | layout | 10 | Flex/grid, diegetic HUD, InputMap |
| [kinetics.md](kinetics.md) | kinetics | 16 | XPBD, DirectSpace, funnel+ORCA, NLA, IK |
| [acoustics.md](acoustics.md) | acoustics | 9 | Tone, WAV/AAC, spatial PGA audio |
| [electromagnetics.md](electromagnetics.md) | electromagnetics | 6 | `.emf` Q42EMF64, spectral slice, Wi-Fi CSI |
| [geodesy.md](geodesy.md) | geodesy | 7 | Terrain, `.m64`, DEM, kriging, GIS bake |
| [discourse.md](discourse.md) | discourse | 9 | PDF/DOCX/PPTX, charts, telemetry, anatomy pin |
| [chronicle.md](chronicle.md) | chronicle | 5 | MP4, spatial motors, fiduciary archive |
| [species.md](species.md) | species | 1 | `qualia.species.assemble_corpus` |
| [openworld.md](openworld.md) | openworld | 16 | `[70]` Planetary sectors, streaming LODs, biomes, weather, portals, crowds |
| [zoology.md](zoology.md) | zoology | 6 | `[71]` Vertebrate/invertebrate allometry, ecoacoustics, migration, energetics |
| [microbiology.md](microbiology.md) | microbiology | 5 | `[72]` Biofilms, chemotaxis, quorum sensing, bacteriophages, microbiome FBA |
| [genomics.md](genomics.md) | genomics | 8 | `[73]` Epigenomics, scRNA-seq, pangenomes, CRISPR, protein folding, metagenomics |
| [oceanography.md](oceanography.md) | oceanography | 4 | `[74]` Thermohaline circulation, coastal wave/tide surges, coral reefs, acoustics |
| [meteorology.md](meteorology.md) | meteorology | 4 | `[75]` Mesoscale NWP, convective storms, urban microclimate, aerosol dispersion |
| [geology.md](geology.md) | geology | 4 | `[76]` Plate tectonics, seismic stratigraphy, volcanic plumes, karst hydrology |
| [agronomy.md](agronomy.md) | agronomy | 2 | `[77]` Precision crop physiology, agroforestry, irrigation, soil carbon |
| [evolution.md](evolution.md) | evolution | 2 | `[78]` Phylogenetics, population genetics, speciation, co-evolution |
| [robotics.md](robotics.md) | robotics | 3 | `[79]` Whole-body MPC, SLAM/manipulation, swarm kinematics, soft actuators |
| [materials.md](materials.md) | materials | 4 | `[80]` Crystal/metamaterial homogenization, fatigue/fracture, corrosion, NDT |
| [ergonomics.md](ergonomics.md) | ergonomics | 2 | `[81]` Anthropometry, RULA/REBA posture, workspace reach, fatigue recovery |
| [urbanism.md](urbanism.md) | urbanism | 4 | `[82]` Parcel zoning, transit accessibility, solar/wind envelopes, district energy |
| [relativity.md](relativity.md) | relativity | 2 | `[83]` Post-Newtonian / Kerr geodesics, relativistic astrodynamics, clock sync |
| [chemosensory.md](chemosensory.md) | chemosensory | 3 | `[84]` Olfactory/gustatory receptor plumes, VOC diffusion, flavor matrices |

## Expansion discovery (`1,036` expansion morphisms -> `1,186 / 1,186` total across `84` categories)

Use the exact ID with `synth_operation_contracts` for the arguments and output handles. Search with `synth_find q=<keyword>` by `sdfb`, `cutaway`, `skl2`, `pack_and_diff_hmc`, `symbolic_cas`, `econometrics`, `blackboard`, `research_and_grounding`, `corridor`, `q42_journal`, `hbbtv`, `solid_pod`, `gtop`, `homogenize`, `advanced_cg`, `ternary`, `semantic_instruments`, `lifecycle_and_abac`, `cardiac_m64`, `passivity`, `bioacoustics`, `datacubes`, `cohort_access_gate`, `portfolio`, `ddg_poisson`, `super_resolve`, `situated_place_time`, `active_learning`, `decompile_merge`, `reconstruct_sar_isar_tomography`, `measure_semantic_sections`, `compile_scene_focus_graph`, `plan_hmc_semantic_working_set`, `rebase_hmc_review_anchors`, `audit_affordance_equivalence`, `verify_semantic_lod_transition`, `bind_timed_semantic_cues`, `bind_evidence_fragments`, `plan_semantic_viewpoints`, or `retarget_semantic_clip`. The [implementation ledger](../docs/CODEX-SWARM-IMPLEMENTATION-LEDGER.md) records branch coverage and outstanding work.

WP-30 through WP-40 search terms include `fresnel`, `signed_bezier_metrics`, `explicit_truss`, `rivers`, `seam_links`, `slic_superpixels`, `preserve_psd_layer_info`, `yin_midi`, `import_ods_sheet`, `allocate_landed_cost`, `section_metrology`, `focus_graph`, `working_set`, `review_anchors`, `affordance_equivalence`, `semantic_lod`, `timed_semantic_cues`, `evidence_fragments`, `semantic_viewpoints`, and `retarget_semantic_clip`.

Wave 3B EMF, Impostor, Multi-Backend & CAD TSDF/Enclosure expansion morphisms (`#251`–`#282`): `synthesize_prospect_leaf_emf`, `fit_spectral_basis_jakob`, `verify_mueller_surface_sheaf`, `project_observer_standpoint`, `solve_canopy_geometric_optical_emf`, `evaluate_rf_vegetation_attenuation`, `bind_emf_material_10d`, `synthesize_sggx_microflake_field`, `transcode_standpoint_compressed_atlas`, `pack_plane_split_blocks`, `cluster_foliage_aggregate_lods`, `bake_raytraced_emf_impostor_10d`, `compile_two_tier_forest_assembly`, `verify_impostor_silhouette_psnr`, `upgrade_legacy_rgba_10d_to_emf`, `pack_bayer_horizon_tiles`, `build_canopy_shadow_pyramid`, `couple_ecophysiology_to_emf_override`, `simulate_lidar_waveform_from_emf`, `audit_stand_biodiversity_allometry`, `verify_multi_backend_shader_bundle`, `seal_multi_tier_hmc_embodiment`, `render_multimodal_standpoint_sheet`, `audit_zero_heap_sentinel_budget`, `export_gltf_glb_10d`, `audit_assembly_clearance`, `compile_halfspace_convex_10d`, `verify_cavity_enclosure_witness`, `fuse_sparse_colored_tsdf_10d`, `consolidate_anisotropic_surfels_10d`, `audit_deadload_structural_equilibrium`, and `project_hlr_blueprint_svg`.

Wave 3C EMF-First Procedural Material DAG, FX-Map, SBS/MCMAT, Cage Mesh-Map Baking, UV Padding, Smart Masks, 3D Projection, Height-to-Normal, PBR Albedo Validation & Packed Texture Export (`#283`–`#292`): `cook_material_graph`, `eval_fx_pattern`, `transcode_sbs_mcmat`, `bake_mesh_maps_cage`, `pad_uv_seams`, `generate_mesh_mask`, `project_3d_pattern`, `height_to_normal`, `validate_pbr_albedo`, and `export_packed_texture_set`.

Wave 3D Parametric CAD, Cell Grids, Involute/Straight Shaft Splines, Mesh-to-BRep Reconstruction, Structural Frames, CNC Joinery/Dogbones, Hole Stacks/Threads, Molded Enclosures, Multibody Joint Dynamics, URDF/IGES/3MF Interchange & Weld/GD&T Drawings (`#293`–`#302`): `plan_cell_grid`, `synthesize_shaft_spline`, `reconstruct_parametric_brep`, `compile_structural_frame`, `plan_joinery_and_dogbones`, `drill_hole_stack_and_thread`, `synthesize_enclosure_features`, `solve_multibody_joints`, `export_urdf_and_iges`, and `compile_weld_and_gdt_drawing`.

Wave 3E Vector Illustration, Perspective Grids, Coons Gradient Meshes, Print Preflight & Tiling, Kashida/Type-on-Path Typography, OVERKILL & Island Hatching, DXF/EPS Interchange & Paper-Space CTB/STB Plotting (`#303`–`#310`): `interpolate_vector_blend`, `project_perspective_grid`, `synthesize_gradient_mesh`, `preflight_and_tile_print`, `shape_kashida_and_type_on_path`, `deduplicate_overkill_and_hatch`, `transcode_dxf_dwg_eps`, and `plot_paper_space_sheet`.

Wave 4A Biosphere Authoring Forge (24 Zero-Heap Cross-Kingdom & Multi-Physics Modules) & "My Agents" Non-Vendor 10D CBLD Provenance (`#311`–`#325`, `460 -> 475`): `step_arthropod_gait_and_cuticle_emf`, `admit_skl2_enthesis_and_lineage_weights`, `weld_multibranch_sdf_collar_junction`, `grow_mycelium_anastomosis_and_bioluminescence`, `step_slime_mold_splash_cup_and_lichen`, `evaluate_hydrometeor_icing_and_nakaya_snow`, `evaluate_orographic_wind_and_canopy_fsi`, `couple_hydro_capillary_intertidal_and_wakes`, `evaluate_atmo_electricity_aeolian_and_halos`, `step_pyro_botany_serotiny_and_pyrocumulus`, `step_pedology_thixotropy_cracks_and_bioturbation`, `step_fauna_cpg_respiration_lwir_and_magnetoreception`, `step_ecological_trampling_epizoochory_and_horizons`, `compile_taxa_catalog_and_holosonic_sector`, and `compile_my_agents_10d_cbld_lineage`.

Wave 4B Domain Codecs, Broadcast, Fiduciary, Office, Layered Raster, Geospatial Telemetry, PDF Compliance, Academic TeX, Deck Morph, PDC DAW, RF CSI, 32f Spatial, Vector Shape Builder & Studio Preview (`#326`–`#342`, `475 -> 492`): `decode_ogg_opus_and_aac`, `decode_h264_avc_and_dnxhr`, `mux_demux_mpegts_and_matroska_webm`, `transcode_edl_fcpxml_otio_and_cea_captions`, `consolidate_fiduciary_revrec_and_depreciation`, `transcode_office_html_markdown_rtf_xlsx`, `import_xcf_openraster_and_affinity`, `ingest_adsb_ais_filegdb_mif_and_mvt`, `process_pdf_acroform_xfdf_and_pades_sign`, `audit_bibliography_and_tex_review_proposals`, `animate_deck_morph_and_show_timeline`, `render_pdc_daw_session_vbap_and_aiff`, `reconstruct_rf_csi_densepose_and_fall`, `distort_resample_and_quantize_32f`, `recognize_gestures_and_shape_builder_planar`, `render_vector_gpu_hybrid_and_profile`, and `preview_bounded_pcm_and_pixel_surface`.

Wave 4C Tier-2 Core Containers & ABI Hygiene (`#343`–`#348`, `492 -> 498`): `pack_and_verify_qap_package`, `archive_and_prune_bitemporal_qar`, `seal_and_verify_qnf_evidence_bundle`, `backup_and_restore_shamir_q42j`, `compile_hcf_and_yaml_ld_q42`, and `validate_qudt_bounds_and_reversibility_sidecar`.

Wave 4D Tier-2 CNSA 2.0 Crypto, Governance, Cooperative, Poet, WellFair, Vision, `.p64` v4, Aether HUD & Colab Burst (`#349`–`#362`, `498 -> 512`): `encapsulate_xwing_mlkem768_and_sign_mldsa87`, `seal_anti_coercion_vault_v2`, `evaluate_bfv_homomorphic_circuit`, `validate_triad_and_relational_directory`, `meter_five_orthogonal_usage_and_six_currencies`, `settle_five_rail_wallet_and_iso20022`, `project_thoughtware_galaxy_and_utf_lexicon`, `model_maternal_fetal_dyad_and_birth_record`, `compile_visible_human_17system_atlas_10d`, `extract_consent_gated_rppg_evm_and_pad`, `enforce_dom_ax1_intenteco_poiesis_dossier`, `compile_p64_moe_and_deltanet_cartridge`, `compile_aether_holo_glyph_and_hud_256`, and `orchestrate_colab_burst_quarantine_wave`.

Wave 4E Tier-3 Structural Container & Format Inverses (`#363`–`#374`, `512 -> 524`): `import_svg_to_locus_and_gradient_tree`, `decompile_10d_to_workspace_handles`, `decompile_m64_to_heightfield_and_strata`, `decompile_emf_to_field_and_dipoles`, `decode_qac_and_flac_to_multichannel`, `unpack_hmc_and_apply_delta`, `import_lottie_and_retarget_vector`, `decompile_materialx_and_openpbr`, `import_urdf_sdf_and_3mf`, `import_ifc4x3_bim_to_10d`, `invert_lut_and_fit_color_profile`, and `decompile_docx_pptx_and_pdf_tables`.

Wave 4F Tier-4 Categorical Spine, Zero-Heap SMT/E-Graph & Universal Interchange (`#375`–`#382`, `524 -> 532`): `compute_10d_gtop_pushout_and_multiscale_kan`, `saturate_relational_egraph_and_smt_theories`, `roundtrip_openusd_livrps_and_alembic`, `roundtrip_cgns_exodus_vtkhdf_sbml_and_edf`, `roundtrip_gerber_x3_odb_ipc2581_and_ac_spice`, `roundtrip_polyphonic_musicxml_mei_and_smufl`, `roundtrip_nurbs_step_ap242_pmi_brep`, and `transcode_arrow_parquet_and_duckdb_cube`.

Wave 4G Tier-3 Full 3D Differentiable Adjoint & Blind Inverse Duals (`#383`–`#394`, `532 -> 544`): `solve_full_prb_svbrdf_and_sdf_inverse`, `solve_3d_avm_fdtd_topology_inverse`, `separate_convolutive_ilrma_and_3d_rir_inverse`, `solve_3d_navier_stokes_and_contact_adjoint`, `solve_3d_viscoelastic_fwi_tomography`, `optimize_structural_simp_and_eigenmode_adjoint`, `invert_synthesizer_patch_and_articulatory_tract`, `invert_procedural_grammar_and_allometry`, `reconstruct_5axis_cnc_and_dexel_swept_volume`, `fit_ab_initio_forcefield_and_reaction_kinetics`, `invert_motion_capture_to_pga_dynamics`, and `inverse_cook_material_graph_params`.

Wave 4H Tier-4 Production Multi-Physics, Quantum, Clinical & Civic Replacements (`#395`–`#409`, `544 -> 559`): `solve_3d_boltzmann_sn_mc_and_cram_bateman`, `solve_3d3v_relativistic_pic_and_mhd`, `solve_3d_ab_initio_molecular_and_periodic_dft`, `step_all_atom_reactive_md_and_pme`, `reconstruct_clinical_dicom_mri_pet_ultrasound`, `solve_branched_hines_connectome_and_ephaptics`, `solve_whole_body_pbpk_ddi_and_organ_perfusion`, `fold_coarse_grained_biopolymer_and_morphoelastic_tissue`, `simulate_chemotactic_wound_repair_and_metapopulation_seir`, `simulate_anatomical_resection_and_cosserat_suture`, `simulate_3d_moldflow_cross_wlf_and_composite_drape`, `plan_5axis_cnc_trochoidal_and_collision_cam`, `solve_3d_full_stokes_glaciology_and_seismogenic_rupture`, `solve_network_traffic_epanet_gga_and_moc_surge`, and `transcribe_ueb_nemeth_braille_and_bt1702_hdr`.

Wave 4I Tier-5 Cinema VFX, 3DGS/2DGS, Quad Remesh, DQS Rigging, Viseme/FACS, Clustered RBD, Modal/Waveguide/HRTF Audio, Variable OpenType/COLRv1, EPUB 3.3 & OpenXR 1.1 (`#410`–`#425`, `559 -> 575`): `solve_sfm_slam_camera_matchmove`, `key_chroma_spill_and_deep_exr_merge`, `inpaint_patchmatch_and_poisson_seamless_clone`, `retouch_frequency_separation_and_liquify_cage`, `interpolate_optical_flow_frames_and_deflicker`, `train_and_prune_3dgs_2dgs_radiance_splats`, `denoise_oidn_svgf_aov_guided`, `remesh_intrinsic_quad_field_and_boolean_sdf_csg`, `solve_dual_quaternion_cage_and_jiggle_secondary`, `retarget_viseme_lip_sync_and_facial_facs`, `fracture_clustered_rbd_and_constraint_glue`, `synthesize_physical_modal_waveguide_and_granular`, `binauralize_personalized_sofa_hrtf_and_dolby_adm`, `compile_variable_opentype_and_colrv1_font`, `compile_epub3_accessible_media_overlay`, and `compile_openxr_hand_eye_foveated_session`.

Wave 4J Tier-5 Extreme-Regime Physics, Kerr GRRT + IAU FITS 4.0, Open Quantum Lindblad/MPS & Phonological IPA/TK-BC Lexicon (`#426`–`#430`, `575 -> 580`): `solve_combustion_reacting_navier_stokes_soot`, `solve_non_newtonian_viscoelastic_foam_and_phase_field`, `solve_stellar_radiative_transfer_and_kerr_geodesics`, `solve_open_quantum_lindblad_and_tensor_network_mps`, and `align_phonological_ipa_prosody_and_first_nations_lexicon`.

Waves 5A–5F Volume IV Plenum Runtime (Pillars 19–24, `#431`–`#478`, `580 -> 628`, expanding ontology to all `84` categories `[70] openworld`..`[84] chemosensory`): Relativity/Astrodynamics/ECLSS (`plenum_pillar19`), EMF/Holography/BSDF/Haptics/Chemosensory (`plenum_pillar20`), Materials/GDSII/48V-DC/Battery/NDT (`plenum_pillar21`), Epigenomics/HD-EMG/Watershed/Spaceflight (`plenum_pillar22`), Fiduciary Law/Recoupment/SBOM/Heritage (`plenum_pillar23`), and Mindware/SNN/Anvil/DNA-Quartz Millennial Archives (`plenum_pillar24`).

Waves 6A–11 Volume III Open Worlds, Life Sciences, Continuum Physics, Formal Math, Knowledge/AI & Fiduciary Governance (Pillars 13–18, `#479`–`#804`, `628 -> 954`, 326 morphisms): Openworld/Geodesy/Geospatial/Cosmos/Earth/Urban (`vol3_pillar13a`, `vol3_pillar13b`, 62 morphisms), Multi-Kingdom Life Sciences/Genomics/Anatomy/Neuro/Botany/Zoology/Microbiology/Medical/WellFair/Agronomy/Evolution/Ergonomics (`vol3_pillar14`, 74 morphisms), Electromagnetics/Physics/Matter/Chemistry/Quantum/Sensing/Control/Robotics/Materials (`vol3_pillar15`, 41 morphisms), Formal Math/Statistics/Topology/Geometry/Science V&V/Solvers/Category/Logic/Vector/3D-Print+CAM Fabrication (`vol3_pillar16`, 45 morphisms), Knowledge/Inference/Epistemics/Q42/Graph/Linguistics/Narrative/Poet/Vibe/Vision/Image/Compute/AI (`vol3_pillar17`, 52 morphisms), and Fiduciary Governance/Human Rights/Cooperative/Economics/Privacy/PQ-Crypto/Provenance/Accessibility/Container/Network/Anvil/Storage/Interchange (`vol3_pillar18`, 52 morphisms).

Waves 12–14 Volume II Studio, Interactive & Digital Asset Production Pipelines (Pillars 1–12, `#805`–`#1,036`, `954 -> 1,186`, 232 morphisms): 2D Imaging/Radiance/Photo/Sprites, Vector/Locus/Barcodes/SVG, 3D Polygonal/Sculpt/UV/Garment/Hair/Photogrammetry, 3D Surface Look-Dev & Modular Rig (`vol2_pillars1_to_4_imaging_3d_surface`, 80 morphisms); Character Rigging/Mocap/FBX, 2D/3D Game Engine/AI/Rendering/Cook (canonical `#1064` `hypermedia.live.evaluate_inventory_recipes_and_loot_tables` with lossless alias `hypermedia.live.evaluate_inventory_crafting_and_loot_tables`), VFX Compositing/Deep-EXR/360/Stereo & Cinema RAW/NLE/MoGraph/AV1/Broadcast QC (`vol2_pillars5_to_8_rig_game_vfx_nle`, 78 morphisms); Audio DSP/Synths/Middleware/HRTF, DTP/Fonts/DataViz/UI Kits, Parametric CAD/B-Rep/Sheet-Metal/BIM Building & Construction & Interactive Hypermedia/Generative Conditioning/Croissant/XMP-C2PA Sidecars (`vol2_pillars9_to_12_audio_dtp_cad_hypermedia`, 74 morphisms).

