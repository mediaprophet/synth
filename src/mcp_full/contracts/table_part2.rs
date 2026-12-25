// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde_json::{json, Value};

pub(super) fn contract_shape(id: &str) -> Option<(&'static str, Value, Value)> {
    Some(match id {
        "hypermedia.interchange.transcode_eda_spice_touchstone_odb" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.fabrication.certify_dfm_manifold" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "hypermedia.fabrication.synth_tpms_lattice" => ("record", json!([
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh"},
            {"field":"field","type":"typed_handle","kind":"field_lattice"},
            {"field":"receipt","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "hypermedia.fabrication.orient_nest_tree_support" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "hypermedia.fabrication.slice_and_toolpath" => ("record", json!([
            {"field":"masks","type":"encoded_resource","kind":"zip"},
            {"field":"receipt","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "hypermedia.fabrication.export_print_package" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"3mf","when":"format=3mf_core"},
            {"field":"asset","type":"encoded_resource","kind":"stl","when":"format=stl_binary"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.fabrication.certify_cmm_metrology_gdt" => ("record", json!([
            {"field":"cube","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.surface.transcode_layered_raster" => ("record", json!([
            {"field":"stack","type":"record","kind":"layered_raster_stack","when":"direction=import_stack"},
            {"field":"image","type":"encoded_resource","kind":"psd","when":"export_layered format=psd"},
            {"field":"image","type":"encoded_resource","kind":"psb","when":"export_layered format=psb"},
            {"field":"report","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "qualia.logic.check_cic_dependent_proof_kernel" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.environment.step_fire_and_soil_coupled" => ("record", json!([
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"ground_cover","type":"typed_handle","kind":"field_lattice"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.radiance.solve_mueller_polarimetry_and_thin_film" => ("record", json!([
            {"field":"mueller","type":"typed_handle","kind":"field_lattice"},
            {"field":"reflected_stokes","type":"typed_handle","kind":"field_lattice"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.radiance.synthesize_cgh_wave_diffraction" => ("record", json!([
            {"field":"field","type":"typed_handle","kind":"field_lattice"},
            {"field":"image","type":"typed_handle","kind":"radiance_lattice"},
            {"field":"phase_only_rad","type":"typed_handle","kind":"field_lattice","when":"phase synthesis requested"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.radiance.bake_refractive_caustics" => ("record", json!([
            {"field":"caustic_map","type":"typed_handle","kind":"radiance_lattice"},
            {"field":"irradiance","type":"typed_handle","kind":"field_lattice"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.anatomy.validate_topological_body" => ("record", json!([
            {"field":"report","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "qualia.botany.step_fspm_vascular_and_leaf" => ("record", json!([
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh"},
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"evidence","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.kinetics.solve_pyro_buoyancy_3d" => ("record", json!([
            {"field":"field","type":"typed_handle","kind":"field_lattice"},
        ]), Value::Null),
        "hypermedia.kinetics.solve_granular_mpm" => ("record", json!([
            {"field":"heightfield","type":"typed_handle","kind":"field_lattice"},
            {"field":"mean_stress_pressure_pa","type":"typed_handle","kind":"field_lattice"},
            {"field":"particles","type":"typed_handle","kind":"particle_set"},
        ]), Value::Null),
        "hypermedia.cosmos.raymarch_relativistic_disk" => ("record", json!([
            {"field":"spectral_radiance","type":"typed_handle","kind":"field_lattice"},
            {"field":"ray_geometry","type":"typed_handle","kind":"field_lattice"},
        ]), Value::Null),
        "hypermedia.fabrication.split_joinery_assembly" => ("record", json!([
            {"field":"parts","type":"typed_handle_array","kind":"attributed_mesh"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.anvil.attest_and_route_np64" => ("record", json!([
            {"field":"plan","type":"encoded_resource","kind":"json"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.sensing.simulate_hardware_sensor_twin" => ("record", json!([
            {"field":"observations","type":"typed_handle","kind":"field_lattice"},
            {"field":"point_cloud","type":"typed_handle","kind":"field_lattice","when":"hits > 0"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.storage.offload_zns_csd_and_qubo_commons" => ("record", json!([
            {"field":"plan","type":"encoded_resource","kind":"json","when":"mode=sequential_zone_plan"},
            {"field":"report","type":"encoded_resource","kind":"json","when":"mode=offline_qubo_anneal"},
            {"field":"matrix","type":"encoded_resource","kind":"bin","when":"mode=compile_qubo_constraint_fixture"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.provenance.encode_creation_tree_payload" => ("record", json!([
            {"field":"anchor","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.provenance.decode_stego_and_verify_lineage" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.physics.solve_piezoelectric_multiferroic_coupling" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.fabrication.simulate_molding_casting_and_composites" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.kinetics.solve_compliant_soft_robotics_origami" => ("record", json!([
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.geodesy.solve_glaciology_and_permafrost" => ("record", json!([
            {"field":"field","type":"typed_handle","kind":"field_lattice"},
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.geodesy.simulate_seismology_and_tsunami_coupling" => ("record", json!([
            {"field":"water","type":"typed_handle","kind":"field_lattice"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.environment.solve_limnology_estuarine_biogeochemistry" => ("record", json!([
            {"field":"field","type":"typed_handle","kind":"field_lattice"},
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.infrastructure.solve_geotechnical_slope_and_tunnel" => ("record", json!([
            {"field":"field","type":"typed_handle","kind":"field_lattice"},
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.radiance.raytrace_multi_element_optical_lens" => ("record", json!([
            {"field":"image","type":"typed_handle","kind":"radiance_lattice"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.provenance.verify_microstructure_puf_fuzzy" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42","when":"compare_registered_optical_capture"},
        ]), Value::Null),
        "qualia.accessibility.synthesize_sigml_sign_language_avatar" => ("record", json!([
            {"field":"clip","type":"typed_handle","kind":"animation_clip"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.interchange.transcode_musicxml_and_mei_scores" => ("record", json!([
            {"field":"score","type":"encoded_resource","kind":"musicxml|mei"},
            {"field":"q42","type":"encoded_resource","kind":"q42"},
            {"field":"receipt","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "hypermedia.manifold.fracture_voronoi_3d" => ("record", json!([
            {"field":"scene","type":"typed_handle","kind":"scene_graph_10d"},
            {"field":"assembly","type":"encoded_resource","kind":"10d"},
        ]), Value::Null),
        "hypermedia.layout.paginate_foliation_and_pdf_ua" => ("record", json!([
            {"field":"pdf","type":"encoded_resource","kind":"pdf"},
            {"field":"report","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "qualia.physics.solve_boltzmann_radiation_and_bateman" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.environment.solve_atmospheric_photochemistry_dispersion" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.acoustics.solve_inverse_rir_prb_and_bss" => ("record", json!([
            {"field":"audio","type":"typed_handle","kind":"audio_multichannel"},
            {"field":"qac","type":"encoded_resource","kind":"qac"},
            {"field":"q42","type":"encoded_resource","kind":"q42"},
            {"field":"receipt","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "hypermedia.geodesy.solve_elastic_fwi_adjoint_tomography" => ("record", json!([
            {"field":"field","type":"typed_handle","kind":"field_lattice"},
            {"field":"receivers","type":"typed_handle","kind":"field_lattice"},
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.medical.ingest_and_reconstruct_dicom" => ("record", json!([
            {"field":"field","type":"typed_handle","kind":"field_lattice"},
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.matter.solve_m64_thermochem_electro" => ("record", json!([
            {"field":"telemetry","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "hypermedia.fabrication.plan_cnc_subtractive_multiaxis" => ("record", json!([
            {"field":"residual_field","type":"typed_handle","kind":"field_lattice"},
            {"field":"preview","type":"encoded_resource","kind":"svg"},
            {"field":"receipt","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "qualia.anatomy.synthesize_invertebrate_and_ergonomic_10d" => ("record", json!([
            {"field":"scene","type":"typed_handle","kind":"scene_graph_10d"},
            {"field":"assembly","type":"encoded_resource","kind":"10d"},
            {"field":"rig","type":"typed_handle","kind":"skeletal_rig"},
            {"field":"container_10d","type":"encoded_resource","kind":"10d"},
            {"field":"report","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "qualia.sensing.bridge_etalon_nfc_radio_and_fusion" => ("record", json!([
            {"field":"report","type":"encoded_resource","kind":"json","when":"mode=synthetic_thermal_fusion"},
            {"field":"fixture","type":"encoded_resource","kind":"bin","when":"mode=encode_nfc1_fixture"},
            {"field":"receipt","type":"encoded_resource","kind":"q42","when":"mode=synthetic_thermal_fusion or verify_pinned_nfc1_fixture_receipt"},
        ]), Value::Null),
        "hypermedia.radiance.solve_adaptive_optics_and_nonlinear_nlse" => ("record", json!([
            {"field":"field","type":"typed_handle","kind":"field_lattice"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.ai.interpret_p64_sae_and_renyi_dp_federation" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.crypto.attest_vdf_roughtime_and_pq_threshold" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42","when":"check or verify mode"},
        ]), Value::Null),
        "hypermedia.radiance.solve_adjoint_prb_inverse_rendering" => ("record", json!([
            {"field":"fitted_luminance","type":"typed_handle","kind":"field_lattice"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.quantum.derive_hellmann_feynman_force_field" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.layout.decompile_tagged_pdf_ua" => ("record", json!([
            {"field":"document","type":"record","kind":"tagged_document"},
            {"field":"page","type":"record","kind":"page_layout","when":"source includes a retained page recipe"},
            {"field":"reflow_args","type":"record","kind":"pagination_arguments","when":"source includes a page recipe and font matches its digest"},
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.quantum.solve_dft_scf" => ("record", json!([
            {"field":"density_e_per_bohr3","type":"typed_handle","kind":"field_lattice"},
            {"field":"orbital_per_sqrt_bohr","type":"typed_handle","kind":"field_lattice"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.electromagnetics.solve_vlasov_maxwell_pic_plasma" => ("record", json!([
            {"field":"fields","type":"typed_handle","kind":"field_lattice"},
            {"field":"particles","type":"typed_handle","kind":"field_lattice"},
            {"field":"emf","type":"encoded_resource","kind":"emf"},
        ]), Value::Null),
        "qualia.quantum.solve_tdgl_cryogenic_superconductivity" => ("record", json!([
            {"field":"order_parameter","type":"typed_handle","kind":"field_lattice"},
            {"field":"flux_and_vortices","type":"typed_handle","kind":"field_lattice"},
            {"field":"current_x","type":"typed_handle","kind":"field_lattice"},
            {"field":"current_y","type":"typed_handle","kind":"field_lattice"},
            {"field":"link_x_phase_rad","type":"typed_handle","kind":"field_lattice"},
            {"field":"link_y_phase_rad","type":"typed_handle","kind":"field_lattice"},
        ]), Value::Null),
        "hypermedia.manifold.build_cluster_dag_and_impostor" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"10d"},
            {"field":"meshlet_positions_f32x3_le","type":"encoded_resource","kind":"bin"},
            {"field":"meshlet_triangle_indices_u16_le","type":"encoded_resource","kind":"bin"},
        ]), Value::Null),
        "hypermedia.electromagnetics.trace_rf_multipath_and_radar" => ("record", json!([
            {"field":"field","type":"typed_handle","kind":"field_lattice"},
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.chemistry.solve_reaction_network" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.quantum.evaluate_bio_coherence" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.vision.extract_biometrics_and_pose468" => ("record", json!([
            {"field":"clip","type":"typed_handle","kind":"animation_clip"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.chemistry.invert_flux_balance_and_rates" => ("record", json!([
            {"field":"cube","type":"typed_handle","kind":"tabular_cube","when":"op=directed_incidence_max_flow"},
            {"field":"forward_args","type":"record","kind":"normalized_exchange_arguments","when":"op=inverse_normalized_exchange"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.chemistry.step_molecular_dynamics" => ("record", json!([
            {"field":"trajectory","type":"typed_handle","kind":"field_lattice"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.electromagnetics.solve_adjoint_fdtd_inverse_design" => ("record", json!([
            {"field":"probe_history","type":"typed_handle","kind":"field_lattice"},
        ]), Value::Null),
        "qualia.medical.segment_volume_to_10d" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"10d"},
            {"field":"field","type":"encoded_resource","kind":"sdfb"},
            {"field":"report","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "qualia.medical.analyze_histopathology_and_radiomics" => ("record", json!([
            {"field":"labels","type":"typed_handle","kind":"field_lattice"},
            {"field":"report","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "qualia.crypto.prove_zk_deontic_pq_and_sanctuary" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.bio.solve_pbpk_pd_adme_clearance" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.biosphere.step_funga_and_trophic_web" => ("record", json!([
            {"field":"field","type":"typed_handle","kind":"field_lattice"},
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
            {"field":"flux_q42","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.anatomy.simulate_pathology_regime" => ("record", json!([
            {"field":"field","type":"typed_handle","kind":"field_lattice"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.neuro.solve_hodgkin_huxley_connectome_gtop" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.anatomy.synthesize_organ_system_10d" => ("record", json!([
            {"field":"scene","type":"typed_handle","kind":"scene_graph_10d"},
            {"field":"assembly","type":"encoded_resource","kind":"10d"},
            {"field":"hmc","type":"encoded_resource","kind":"hmc"},
            {"field":"report","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "qualia.wellfare.evaluate_clinical_burden_and_vault" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.anatomy.incise_resect_and_suture" => ("record", json!([
            {"field":"scene","type":"typed_handle","kind":"scene_graph_10d"},
            {"field":"assembly","type":"encoded_resource","kind":"10d"},
            {"field":"hmc","type":"encoded_resource","kind":"hmc"},
            {"field":"report","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "qualia.poet.bind_pulse_aura_hypermedia" => ("record", json!([
            {"field":"bound_session","type":"record","kind":"poet_event_binding"},
            {"field":"motion_trigger_receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.medical.export_dicom_seg_rtstruct" => ("record", json!([
            {"field":"seg","type":"encoded_resource","kind":"dcm"},
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.biology.fold_macromolecule_and_cell_sheet" => ("record", json!([
            {"field":"bead_accessibility","type":"typed_handle","kind":"field_lattice"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.bio.solve_grn_epigenetic_morphogenesis" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.fabrication.embed_digital_mesh_stego" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"10d","when":"prepare or embed mode"},
            {"field":"field","type":"encoded_resource","kind":"sdfb","when":"prepare or embed mode"},
            {"field":"creation_graph","type":"encoded_resource","kind":"q42","when":"prepare mode"},
            {"field":"receipt","type":"encoded_resource","kind":"q42","when":"embed or verify mode"},
            {"field":"lineage_receipt","type":"encoded_resource","kind":"q42","when":"embed or verify mode"},
        ]), Value::Null),
        "qualia.biosphere.step_funga_microbial_trophic_coupling" => ("record", json!([
            {"field":"field","type":"typed_handle","kind":"field_lattice"},
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
            {"field":"flux_q42","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.fabrication.embed_physical_print_stego" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"10d","when":"prepare mode"},
            {"field":"print_archive","type":"encoded_resource","kind":"3mf"},
            {"field":"finish_profile","type":"encoded_resource","kind":"json"},
            {"field":"creation_graph","type":"encoded_resource","kind":"q42","when":"prepare mode"},
            {"field":"receipt","type":"encoded_resource","kind":"q42","when":"embed or verify mode"},
            {"field":"lineage_receipt","type":"encoded_resource","kind":"q42","when":"embed or verify mode"},
        ]), Value::Null),
        "qualia.bio.simulate_immunology_wound_and_seir_network" => ("record", json!([
            {"field":"field","type":"typed_handle","kind":"field_lattice"},
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.crypto.evaluate_zk_mpc_and_vole_psi" => ("record", json!([
            {"field":"intersection_cardinality","type":"scalar","kind":"u64"},
            {"field":"verified_aggregate_sum","type":"scalar","kind":"u64"},
            {"field":"spdz_mac_verified","type":"scalar","kind":"bool"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.electromagnetics.reconstruct_sar_isar_tomography" => ("record", json!([
            {"field":"field","type":"typed_handle","kind":"field_lattice"},
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.manifold.measure_semantic_sections" => ("record", json!([
            {"field":"svg","type":"encoded_resource","kind":"svg"},
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.accessibility.compile_scene_focus_graph" => ("record", json!([
            {"field":"focus_graph","type":"encoded_resource","kind":"json"},
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.container.plan_hmc_semantic_working_set" => ("record", json!([
            {"field":"plan","type":"encoded_resource","kind":"json"},
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.provenance.rebase_hmc_review_anchors" => ("record", json!([
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.accessibility.audit_affordance_equivalence" => ("record", json!([
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.manifold.verify_semantic_lod_transition" => ("record", json!([
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.chronicle.bind_timed_semantic_cues" => ("record", json!([
            {"field":"vtt","type":"encoded_resource","kind":"vtt"},
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.discourse.bind_evidence_fragments" => ("record", json!([
            {"field":"annotation","type":"encoded_resource","kind":"json"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.radiance.plan_semantic_viewpoints" => ("record", json!([
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.kinetics.retarget_semantic_clip" => ("record", json!([
            {"field":"clip","type":"typed_handle","kind":"animation_clip"},
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        _ => return None,
    })
}
