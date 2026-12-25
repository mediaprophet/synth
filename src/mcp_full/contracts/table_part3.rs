// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde_json::{json, Value};

pub(super) fn contract_shape(id: &str) -> Option<(&'static str, Value, Value)> {
    Some(match id {
        "qualia.geospatial.synthesize_corridor_and_isogloss" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.inference.compile_conditioning_and_q42_journal" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.network.sync_solid_pod_and_qdnf_peer" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.inference.transcode_p64_ternary_and_sieve" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.geometry.advanced_cg_arrangements_and_meshing" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.twin.evaluate_ethogram_and_entity_affordance" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.graph.prove_equivalence_scrub_and_rdf_star" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.governance.evaluate_semantic_instruments_and_tk_bc" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.cooperative.evaluate_nine_stage_lifecycle_and_abac" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.anatomy.seal_cardiac_m64_emf_and_work_graph" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"10d"},
            {"field":"matter","type":"encoded_resource","kind":"m64"},
            {"field":"emf","type":"encoded_resource","kind":"emf"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.wellfair.evaluate_personal_health_and_guardianship" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.economics.solve_macro_market_portfolio_and_engineering" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.wellfair.enact_safeguards_dead_mans_and_accountability" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.kinetics.solve_homeostatic_graph_flux" => ("record", json!([
            {"field":"nodes","type":"list","kind":"node_flux"},
            {"field":"edges","type":"list","kind":"edge_flux"},
            {"field":"motors","type":"list","kind":"pga_motor"},
        ]), Value::Null),
        "hypermedia.cosmos.deep_space_rf_link" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.geodesy.export_cog_zarr_netcdf4" => ("record", json!([
            {"field":"archive","type":"encoded_resource","kind":"zarr.zip"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"}
        ]), Value::Null),
        "qualia.category.compute_pushout_pullback_and_kan_extension" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"}
        ]), Value::Null),
        "hypermedia.radiance.path_trace_scene" => ("record", json!([
            {"field":"radiance","type":"typed_handle","kind":"radiance_lattice"},
            {"field":"aovs","type":"typed_handle","kind":"field_lattice"},
            {"field":"primal_pixel_luminance","type":"typed_handle","kind":"field_lattice"}
        ]), Value::Null),
        "hypermedia.kinetics.synthesize_laban_choreography" => ("record", json!([
            {"field":"clip","type":"typed_handle","kind":"animation_clip"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.compute.inspect_and_dequantize_p64" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
            {"field":"safetensors","type":"encoded_resource","kind":"safetensors"},
        ]), Value::Null),
        "qualia.interchange.transcode_scientific_cae_bio_and_qudt" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"}
        ]), Value::Null),
        "qualia.compute.dispatch_wgsl_forge" => ("record", json!([
            {"field":"output","type":"typed_handle","kind":"field_lattice"},
            {"field":"receipt","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "qualia.manifold.compile_ssm1_and_eont_affordances" => ("record", json!([
            {"field":"container_10d","type":"encoded_resource","kind":"10d"},
            {"field":"basis","type":"typed_handle","kind":"field_lattice"},
        ]), Value::Null),
        "qualia.topology.compute_persistent_homology_ddg" => ("record", json!([
            {"field":"barcode","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.acoustics.room_rir_and_hoa_render" => ("record", json!([
            {"field":"hoa","type":"encoded_resource","kind":"qac"},
            {"field":"binaural","type":"typed_handle","kind":"audio_multichannel","when":"an HRIR is supplied"},
            {"field":"primal_etc","type":"typed_handle","kind":"field_lattice"}
        ]), Value::Null),
        "hypermedia.surface.node_graph_eval" => ("record", json!([
            {"field":"materialx","type":"encoded_resource","kind":"mtlx"},
            {"field":"graph","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "hypermedia.geodesy.synthesize_volumetric_cloud" => ("record", json!([
            {"field":"density","type":"typed_handle","kind":"field_lattice"},
            {"field":"phase_lut","type":"typed_handle","kind":"field_lattice"},
            {"field":"preview","type":"typed_handle","kind":"radiance_lattice"},
        ]), Value::Null),
        "hypermedia.manifold.scatter_biome_instances" => ("record", json!([
            {"field":"scene","type":"typed_handle","kind":"scene_graph_10d"},
            {"field":"assembly","type":"encoded_resource","kind":"10d"},
        ]), Value::Null),
        "qualia.linguistics.analyze_spatiotemporal_semiotics" => ("record", json!([
            {"field":"drift_graph","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.geodesy.synthesize_ocean_spectrum" => ("record", json!([
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh"},
            {"field":"fields","type":"typed_handle","kind":"field_lattice"},
        ]), Value::Null),
        "qualia.compute.compile_p64_surrogate_cartridge" => ("record", json!([
            {"field":"p64","type":"encoded_resource","kind":"p64"},
            {"field":"p64_extension","type":"encoded_resource","kind":"p64ext"},
            {"field":"calibration_receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.acoustics.solve_continuum_wave_3d" => ("record", json!([
            {"field":"fields","type":"typed_handle","kind":"field_lattice"},
            {"field":"audio","type":"typed_handle","kind":"audio_multichannel"},
        ]), Value::Null),
        "hypermedia.kinetics.sew_and_drape_garment" => ("record", json!([
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh"},
            {"field":"strain","type":"typed_handle","kind":"tabular_cube"},
        ]), Value::Null),
        "qualia.vision.process_and_track" => ("record", json!([
            {"field":"tracks","type":"encoded_resource","kind":"json"},
            {"field":"evidence","type":"encoded_resource","kind":"q42"}
        ]), Value::Null),
        "hypermedia.locus.draft_cad_and_trace_vector" => ("record", json!([
            {"field":"profiles","type":"profile_handle_list"}
        ]), Value::Null),
        "hypermedia.kinetics.solve_shallow_water_25d" => ("record", json!([
            {"field":"water","type":"typed_handle","kind":"field_lattice"}
        ]), Value::Null),
        "qualia.rights.evaluate_agreement_and_pool" => ("record", json!([
            {"field":"attestation_receipt","type":"encoded_resource","kind":"q42"}
        ]), Value::Null),
        "hypermedia.geodesy.gp_spatial_analyze" => ("record", json!([
            {"field":"directions","type":"typed_handle","kind":"field_lattice","when":"solving D8 drainage"},
            {"field":"basins","type":"typed_handle","kind":"field_lattice","when":"solving watersheds"},
            {"field":"visibility","type":"typed_handle","kind":"field_lattice","when":"calculating a viewshed"},
            {"field":"hillshade","type":"typed_handle","kind":"field_lattice","when":"calculating hillshade"}
        ]), Value::Null),
        "hypermedia.geodesy.solve_geomorph_stage"
        | "hypermedia.manifold.accumulate_snow_lakes" => ("record", json!([]), Value::Null),
        "qualia.knowledge.query_q42_sparql_and_n3"
        | "qualia.knowledge.solve_causal_temporal_rcc8" => ("record", json!([]), Value::Null),
        "hypermedia.manifold.configure_interactive_cutaway" => ("record", json!([
            {"field":"descriptor","type":"encoded_resource","kind":"json"}
        ]), Value::Null),
        "hypermedia.manifold.bake_gaussian_surfels_10d" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"10d"},
            {"field":"turntable_preview","type":"typed_handle","kind":"radiance_lattice"}
        ]), Value::Null),
        "qualia.science.validate_c02_passivity_and_oracles"
        | "qualia.geometry.repair_polygon_soup_and_ddg_poisson" => ("record", json!([
            {"field":"certificate","type":"encoded_resource","kind":"q42"}
        ]), Value::Null),
        "qualia.q42.encode_spatial_predicates_and_situated_place_time" => ("record", json!([
            {"field":"q42","type":"encoded_resource","kind":"q42","when":"packing a coordinate or link"},
            {"field":"substrate","type":"encoded_resource","kind":"subq","when":"composing a model substrate"}
        ]), Value::Null),
        "qualia.solvers.evaluate_graph_opt_active_learning_and_special_fns" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
            {"field":"cube","type":"typed_handle","kind":"tabular_cube"}
        ]), Value::Null),
        "qualia.geospatial.evaluate_gis_gp_terrain_and_datacubes" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
            {"field":"field","type":"typed_handle","kind":"field_lattice","when":"op=decode_zarr_v3_zip"},
            {"field":"asset","type":"encoded_resource","kind":"10d","when":"sealing a datacube raster"}
        ]), Value::Null),
        "hypermedia.acoustics.bridge_qac_ultrasound_haptic_and_bioacoustics" => ("operation_specific", json!([
            {"field":"qac","type":"encoded_resource","kind":"qac","when":"writing ultrasound or haptic measurements"},
            {"field":"q42","type":"encoded_resource","kind":"q42","when":"detecting vocalizations"},
            {"field":"pcm_f32le","type":"encoded_resource","kind":"f32le","when":"rendering a tensor voice"}
        ]), Value::Null),
        "qualia.vision.super_resolve_and_compile_10d_observations" => ("record", json!([
            {"field":"voxels","type":"encoded_resource","kind":"f32le","when":"resampling an isotropic volume"},
            {"field":"image","type":"image_handle","when":"resolving an RGB raster"}
        ]), Value::Null),
        "hypermedia.kinetics.compile_skl2_rig" => ("record", json!([
            {"field":"container_10d","type":"encoded_resource","kind":"10d"},
            {"field":"rig","type":"typed_handle","kind":"skeletal_rig"}
        ]), Value::Null),
        "hypermedia.kinetics.simulate_vehicle_aero_hydro_6dof" => ("record", json!([
            {"field":"clip","type":"typed_handle","kind":"animation_clip"},
            {"field":"telemetry","type":"typed_handle","kind":"tabular_cube"}
        ]), Value::Null),
        "hypermedia.kinetics.solve_multibody_dca_ik"
        | "hypermedia.kinetics.bake_aeroelastic_wind" => ("record", json!([
            {"field":"clip","type":"typed_handle","kind":"animation_clip"}
        ]), Value::Null),
        "hypermedia.kinetics.fit_and_verify_articulation_sweep" => ("record", json!([
            {"field":"model","type":"encoded_resource","kind":"q42"},
            {"field":"receipt","type":"encoded_resource","kind":"json"}
        ]), Value::Null),
        "qualia.network.dispatch_qdnf_ilp_ebpf_and_os_services" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"10d","when":"sealing a GeoTIFF"},
            {"field":"receipt","type":"encoded_resource","kind":"q42","when":"sealing a GeoTIFF"}
        ]), Value::Null),
        "qualia.vibe.decompile_merge_and_legislate_cof" => ("operation_specific", json!([
            {"field":"source","type":"encoded_resource","kind":"vibe","when":"merging without conflicts"},
            {"field":"rgba8","type":"encoded_resource","kind":"rgba8","when":"transcoding KTX2"}
        ]), Value::Null),
        "hypermedia.chronicle.interchange_aaf_omf_mxf_and_yin_midi" => ("record", json!([
            {"field":"midi","type":"encoded_resource","kind":"mid","when":"transcribing monophonic audio"},
            {"field":"receipt","type":"encoded_resource","kind":"q42","when":"transcribing monophonic audio"}
        ]), Value::Null),
        "qualia.sensing.optimize_csi_privshield_and_bvp"
        | "hypermedia.kinetics.solve_explicit_dynamic_fem_and_buckling" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"}
        ]), Value::Null),
        "qualia.geospatial.erode_multires_rivers_and_ce_droplets" => ("operation_specific", json!([
            {"field":"maps","type":"typed_handle","kind":"field_lattice","when":"processing a river or droplet raster"},
            {"field":"asset","type":"encoded_resource","kind":"10d","when":"sealing an authored raster plane"}
        ]), Value::Null),
        "qualia.cooperative.reconcile_landed_cost_retainage_and_web_gis" => ("operation_specific", json!([
            {"field":"journal_draft","type":"encoded_resource","kind":"json","when":"allocating landed costs"},
            {"field":"receipt","type":"encoded_resource","kind":"q42","when":"allocating landed costs"}
        ]), Value::Null),
        "hypermedia.vector.compute_rolling_ball_concave_hull_and_offset" => ("operation_specific", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42","when":"evaluating signed Bézier metrics"}
        ]), Value::Null),
        "qualia.discourse.ingest_office_smartart_xlsb_ods_and_formcalc" => ("operation_specific", json!([
            {"field":"cube","type":"typed_handle","kind":"tabular_cube","when":"importing a worksheet"}
        ]), Value::Null),
        "hypermedia.image.segment_slic_grabcut_sky_and_roto_matte" => ("record", json!([
            {"field":"labels","type":"typed_handle","kind":"field_lattice","when":"segmenting superpixels"},
            {"field":"mask","type":"typed_handle","kind":"field_lattice","when":"filtering a mask"}
        ]), Value::Null),
        "hypermedia.kinetics.filter_gpu_vbd_contact_and_seam_links" => ("record", json!([
            {"field":"topology.gtop","type":"encoded_resource","kind":"gtop","when":"extracting seam links"},
            {"field":"receipt","type":"encoded_resource","kind":"q42","when":"extracting seam links"},
            {"field":"candidates","type":"encoded_resource","kind":"json","when":"filtering spatial contact on the native GPU"}
        ]), Value::Null),
        "hypermedia.image.roundtrip_psd_smart_filters_and_multi_app_brushes" => ("record", json!([
            {"field":"asset","type":"encoded_resource","when":"preserving a PSD or PSB"},
            {"field":"block","type":"encoded_resource","kind":"bin","when":"extracting a layer-info block"}
        ]), Value::Null),
        "qualia.container.pack_and_diff_hmc" => ("record", json!([
            {"field":"hmc","type":"encoded_resource","kind":"hmc"},
            {"field":"delta","type":"encoded_resource","kind":"q42","when":"baseline supplied"}
        ]), Value::Null),
        "qualia.math.solve_symbolic_cas_and_ode" => ("record", json!([
            {"field":"model","type":"encoded_resource","kind":"q42","when":"expression result"}
        ]), Value::Null),
        "qualia.statistics.evaluate_inference_and_econometrics"
        | "qualia.knowledge.evaluate_epistemic_jural_and_blackboard"
        | "hypermedia.physics.homogenize_multiphase_and_cartoon_kinetics" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"}
        ]), Value::Null),
        "qualia.epistemics.audit_research_and_grounding" => ("record", json!([
            {"field":"report","type":"encoded_resource","kind":"q42"}
        ]), Value::Null),
        "hypermedia.live.author_dmx_hbbtv_and_portal_world" => ("record", json!([
            {"field":"hmc","type":"encoded_resource","kind":"hmc"},
            {"field":"manifest","type":"encoded_resource","kind":"json"}
        ]), Value::Null),
        "qualia.topology.harbour_gtop_geometry_graphs" => ("record", json!([
            {"field":"gtop","type":"encoded_resource","kind":"gtop"},
            {"field":"cbld","type":"encoded_resource","kind":"cbld"}
        ]), Value::Null),
        "hypermedia.manifold.compile_10d" => ("encoded_resource", json!([]), Value::Null),
        "hypermedia.manifold.compile_10d_pbr" => ("encoded_resource", json!([{"field":"textures","type":"array","items":{"digest":"sha256","mime_type":"image MIME","resource":"encoded_resource"},"packaging":"automatically retained by files/v2 as textures/sha256/<digest>"}]), Value::Null),
        "hypermedia.manifold.sweep_assembly_profile" => ("record", json!([{"field":"container_10d","type":"encoded_resource","kind":"10d"}]), Value::Null),
        "hypermedia.surface.unwrap_slim" => ("record", json!([{"field":"container_10d","type":"encoded_resource","kind":"10d"},{"field":"mesh","type":"mesh_handle"},{"field":"source_vertices","type":"array","when":"mode=atlas"},{"field":"uvs","type":"array"}]), Value::Null),
        "hypermedia.chronicle.capture_deterministic_movie" => ("profile_dependent", json!([{"field":"manifest_resource","type":"encoded_resource","kind":"json","when":"profile=png-sequence","packaging":"leaf PNG/WAV dependencies automatically retained by files/v2"},{"field":"mp4","type":"encoded_resource","when":"profile=preview"}]), Value::Null),
        "hypermedia.surface.pack_pbr_set" => ("record", json!([{"field":"colour","type":"encoded_resource","kind":"png"},{"field":"normal","type":"encoded_resource","kind":"png"},{"field":"orm","type":"encoded_resource","kind":"png"}]), Value::Null),
        "hypermedia.surface.synthesize_maps" => ("record", json!([{"field":"colour","type":"rgba_handle"},{"field":"normal","type":"rgba_handle"},{"field":"orm","type":"rgba_handle"}]), json!({"operation":"hypermedia.surface.pack_pbr_set","arguments":{"colour":"$result.colour","normal":"$result.normal","orm":"$result.orm"}})),
        "hypermedia.radiance.pack_sprite_sheet" => ("record", json!([{"field":"png","type":"encoded_resource","kind":"png"},{"field":"image","type":"rgba_handle"},{"field":"frames","type":"array"}]), Value::Null),
        "hypermedia.surface.bake_pbr_materialx" => ("record", json!([{"field":"materialx_resource","type":"encoded_resource"},{"field":"psd_resource","type":"encoded_resource"},{"field":"ao_image","type":"rgba_handle"},{"field":"normal_image","type":"rgba_handle"}]), Value::Null),
        "hypermedia.radiance.create_rgba" | "hypermedia.layout.render_ui_sheet" => ("rgba_handle", json!([]), json!({"operation":"hypermedia.radiance.encode_rgba_png","arguments":{"image":"$result"}})),
        "hypermedia.radiance.encode_rgba_png" | "hypermedia.radiance.encode_rgb_png" | "hypermedia.locus.project_svg" | "hypermedia.acoustics.encode_wav" | "hypermedia.acoustics.encode_aac" | "hypermedia.electromagnetics.compile_emf" => ("encoded_resource", json!([]), Value::Null),
        // WP-10 EMF-first impostor, spectral standpoint, multi-backend shader, HMC embodiment & CAD TSDF/HLR morphisms (32 ops)
        "hypermedia.electromagnetics.synthesize_prospect_leaf_emf" => ("record", json!([
            {"field":"e0_visible_basis","type":"list","kind":"f32x4"},
            {"field":"e1_bio_optical","type":"list","kind":"f32x4"},
            {"field":"e2_polarimetric_rf","type":"list","kind":"f32x4"},
            {"field":"epistemic_class","type":"scalar","kind":"string"},
            {"field":"band_validity_mask","type":"scalar","kind":"u32"}
        ]), Value::Null),
        "hypermedia.electromagnetics.fit_spectral_basis_jakob" => ("record", json!([
            {"field":"coeffs","type":"list","kind":"f64x3"},
            {"field":"reconstructed_rgb","type":"list","kind":"f64x3"},
            {"field":"epistemic_class","type":"scalar","kind":"string"},
            {"field":"band_validity_mask","type":"scalar","kind":"u32"}
        ]), Value::Null),
        "hypermedia.electromagnetics.verify_mueller_surface_sheaf" => ("record", json!([
            {"field":"valid","type":"scalar","kind":"bool"},
            {"field":"passive","type":"scalar","kind":"bool"},
            {"field":"max_dop","type":"scalar","kind":"f64"},
            {"field":"violations","type":"list","kind":"string"}
        ]), Value::Null),
        "hypermedia.electromagnetics.project_observer_standpoint" => ("record", json!([
            {"field":"image","type":"encoded_resource","kind":"rgba8"},
            {"field":"standpoint","type":"scalar","kind":"string"},
            {"field":"epistemic_class","type":"scalar","kind":"string"},
            {"field":"band_validity_mask","type":"scalar","kind":"u32"}
        ]), Value::Null),
        "hypermedia.electromagnetics.solve_canopy_geometric_optical_emf" => ("record", json!([
            {"field":"gap_probability","type":"scalar","kind":"f64"},
            {"field":"canopy_par_albedo","type":"scalar","kind":"f64"},
            {"field":"canopy_nir_albedo","type":"scalar","kind":"f64"},
            {"field":"canopy_ndvi","type":"scalar","kind":"f64"},
            {"field":"fpar","type":"scalar","kind":"f64"}
        ]), Value::Null),
        "hypermedia.electromagnetics.evaluate_rf_vegetation_attenuation" => ("record", json!([
            {"field":"attenuation_db","type":"scalar","kind":"f64"},
            {"field":"specific_attenuation_db_per_m","type":"scalar","kind":"f64"},
            {"field":"linear_power_transmission","type":"scalar","kind":"f64"}
        ]), Value::Null),
        "hypermedia.surface.bind_emf_material_10d" => ("record", json!([
            {"field":"binding","type":"encoded_resource","kind":"memf"},
            {"field":"material_id","type":"scalar","kind":"u64"},
            {"field":"emf_digest_sha256","type":"scalar","kind":"string"},
            {"field":"epistemic_class","type":"scalar","kind":"string"},
            {"field":"validity_mask","type":"scalar","kind":"u8"}
        ]), Value::Null),
        "hypermedia.surface.synthesize_sggx_microflake_field" => ("record", json!([
            {"field":"sggx_covariance","type":"list","kind":"f64x6"},
            {"field":"projected_area","type":"scalar","kind":"f64"},
            {"field":"positive_definite","type":"scalar","kind":"bool"}
        ]), Value::Null),
        "hypermedia.surface.transcode_standpoint_compressed_atlas" => ("record", json!([
            {"field":"bc3","type":"encoded_resource","kind":"bc3","when":"codec=bc3 or all"},
            {"field":"etc2","type":"encoded_resource","kind":"etc2","when":"codec=etc2 or all"},
            {"field":"bc5","type":"encoded_resource","kind":"bc5","when":"codec=bc5 or all"},
            {"field":"eac_rg11","type":"encoded_resource","kind":"eac_rg11","when":"codec=eac_rg11 or all"}
        ]), Value::Null),
        "hypermedia.surface.pack_plane_split_blocks" => ("record", json!([
            {"field":"packed","type":"encoded_resource","kind":"psplit"},
            {"field":"compression_ratio","type":"scalar","kind":"f64"},
            {"field":"roundtrip_verified","type":"scalar","kind":"bool"}
        ]), Value::Null),
        "hypermedia.manifold.cluster_foliage_aggregate_lods" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"10d"},
            {"field":"lod5_positions_f32x3_le","type":"encoded_resource","kind":"bin"},
            {"field":"lod5_normals_f32x3_le","type":"encoded_resource","kind":"bin"},
            {"field":"lod5_uv0_f32x2_le","type":"encoded_resource","kind":"bin"},
            {"field":"lod5_cover_f32_le","type":"encoded_resource","kind":"bin"},
            {"field":"lod5_triangle_indices_u32_le","type":"encoded_resource","kind":"bin"}
        ]), Value::Null),
        "hypermedia.manifold.bake_raytraced_emf_impostor_10d" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"10d"},
            {"field":"impo_section","type":"encoded_resource","kind":"bin"},
            {"field":"emf_companion","type":"encoded_resource","kind":"emf"}
        ]), Value::Null),
        "hypermedia.manifold.compile_two_tier_forest_assembly" => ("record", json!([
            {"field":"stand_10d","type":"encoded_resource","kind":"10d"},
            {"field":"aref_section","type":"encoded_resource","kind":"aref"},
            {"field":"iovr_section","type":"encoded_resource","kind":"iovr"},
            {"field":"inst_section","type":"encoded_resource","kind":"inst"}
        ]), Value::Null),
        "hypermedia.manifold.verify_impostor_silhouette_psnr" => ("record", json!([
            {"field":"mean_silhouette_iou","type":"scalar","kind":"f64"},
            {"field":"holdout_depth_psnr_db","type":"scalar","kind":"f64"},
            {"field":"holdout_coverage_psnr_db","type":"scalar","kind":"f64"},
            {"field":"all_planes_64b_aligned","type":"scalar","kind":"bool"},
            {"field":"holo_0x0306_present","type":"scalar","kind":"bool"}
        ]), Value::Null),
        "hypermedia.manifold.upgrade_legacy_rgba_10d_to_emf" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"10d"},
            {"field":"epistemic_class","type":"scalar","kind":"string"},
            {"field":"band_validity_mask","type":"scalar","kind":"u32"},
            {"field":"holo_v2_present","type":"scalar","kind":"bool"}
        ]), Value::Null),
        "hypermedia.geodesy.pack_bayer_horizon_tiles" => ("record", json!([
            {"field":"tile_records","type":"encoded_resource","kind":"htil"},
            {"field":"tile_count","type":"scalar","kind":"u64"},
            {"field":"total_instances","type":"scalar","kind":"u64"}
        ]), Value::Null),
        "hypermedia.geodesy.build_canopy_shadow_pyramid" => ("record", json!([
            {"field":"pyramid","type":"encoded_resource","kind":"shpy"},
            {"field":"mip_count","type":"scalar","kind":"u64"},
            {"field":"mean_sun_transmittance","type":"scalar","kind":"f64"}
        ]), Value::Null),
        "qualia.biosphere.couple_ecophysiology_to_emf_override" => ("record", json!([
            {"field":"override_bytes_hex","type":"scalar","kind":"hex8b"},
            {"field":"override_u16x4","type":"list","kind":"u16x4"},
            {"field":"updated_e0_visible_basis","type":"list","kind":"f32x4"},
            {"field":"updated_e1_bio_optical","type":"list","kind":"f32x4"}
        ]), Value::Null),
        "qualia.biosphere.simulate_lidar_waveform_from_emf" => ("record", json!([
            {"field":"waveform_905nm_nir","type":"list","kind":"f64"},
            {"field":"waveform_1550nm_swir","type":"list","kind":"f64"},
            {"field":"lidar_moisture_index","type":"scalar","kind":"f64"}
        ]), Value::Null),
        "qualia.biosphere.audit_stand_biodiversity_allometry" => ("record", json!([
            {"field":"shannon_h_prime","type":"scalar","kind":"f64"},
            {"field":"pielou_evenness_j","type":"scalar","kind":"f64"},
            {"field":"simpson_diversity","type":"scalar","kind":"f64"},
            {"field":"wbe_rms_residual_m","type":"scalar","kind":"f64"}
        ]), Value::Null),
        "hypermedia.radiance.verify_multi_backend_shader_bundle" => ("record", json!([
            {"field":"valid","type":"scalar","kind":"bool"},
            {"field":"prism_validated","type":"scalar","kind":"bool"},
            {"field":"webgl2_sanitized","type":"scalar","kind":"bool"},
            {"field":"combined_texture_units","type":"scalar","kind":"u64","when":"webgl2_strict=true"}
        ]), Value::Null),
        "qualia.container.seal_multi_tier_hmc_embodiment" => ("record", json!([
            {"field":"manifest","type":"encoded_resource","kind":"yaml"},
            {"field":"manifest_sha256","type":"scalar","kind":"string"},
            {"field":"l6_quantum_physics_present","type":"scalar","kind":"bool"},
            {"field":"all_three_tiers_present","type":"scalar","kind":"bool"}
        ]), Value::Null),
        "hypermedia.radiance.render_multimodal_standpoint_sheet" => ("record", json!([
            {"field":"image","type":"encoded_resource","kind":"png"},
            {"field":"epistemic_class","type":"scalar","kind":"string"},
            {"field":"standpoints","type":"list","kind":"string"}
        ]), Value::Null),
        "qualia.container.audit_zero_heap_sentinel_budget" => ("record", json!([
            {"field":"prolog_sentinel_ok","type":"scalar","kind":"bool"},
            {"field":"ring_10d_ok","type":"scalar","kind":"bool"},
            {"field":"aggregate_ok","type":"scalar","kind":"bool"},
            {"field":"package_ok","type":"scalar","kind":"bool"},
            {"field":"all_budgets_ok","type":"scalar","kind":"bool"}
        ]), Value::Null),
        "hypermedia.interchange.export_gltf_glb_10d" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"glb"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"}
        ]), Value::Null),
        "hypermedia.manifold.audit_assembly_clearance" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"json"},
            {"field":"model","type":"encoded_resource","kind":"q42"},
            {"field":"status","type":"scalar","kind":"string"}
        ]), Value::Null),
        "hypermedia.manifold.compile_halfspace_convex_10d" => ("record", json!([
            {"field":"mesh","type":"mesh_handle"},
            {"field":"scene","type":"typed_handle","kind":"scene_graph_10d"},
            {"field":"assembly","type":"encoded_resource","kind":"10d"},
            {"field":"map","type":"encoded_resource","kind":"map","when":"emit_map=true"},
            {"field":"usda","type":"encoded_resource","kind":"usda","when":"emit_usda=true"}
        ]), Value::Null),
        "hypermedia.manifold.verify_cavity_enclosure_witness" => ("record", json!([
            {"field":"sealed","type":"scalar","kind":"bool"},
            {"field":"enclosed_volume_m3","type":"scalar","kind":"f64"},
            {"field":"witness_polyline","type":"list","kind":"vec3_f64"}
        ]), Value::Null),
        "hypermedia.manifold.fuse_sparse_colored_tsdf_10d" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"10d"},
            {"field":"mesh","type":"mesh_handle"},
            {"field":"sharp_feature_preserved","type":"scalar","kind":"bool"}
        ]), Value::Null),
        "hypermedia.manifold.consolidate_anisotropic_surfels_10d" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"10d"},
            {"field":"input_count","type":"scalar","kind":"u64"},
            {"field":"consolidated_count","type":"scalar","kind":"u64"}
        ]), Value::Null),
        "hypermedia.manifold.audit_deadload_structural_equilibrium" => ("record", json!([
            {"field":"stable","type":"scalar","kind":"bool"},
            {"field":"tipping_safety_factor","type":"scalar","kind":"f64"},
            {"field":"support_polygon_margin_m","type":"scalar","kind":"f64"},
            {"field":"part_verdicts","type":"list","kind":"record"}
        ]), Value::Null),
        "hypermedia.discourse.project_hlr_blueprint_svg" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"svg"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"}
        ]), Value::Null),
        _ => return None,
    })
}
