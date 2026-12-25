// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde_json::{json, Value};

pub(super) fn contract_shape(id: &str) -> Option<(&'static str, Value, Value)> {
    Some(match id {
        "hypermedia.manifold.fit_holographic_v2" => ("encoded_resource", json!([]), Value::Null),
        "hypermedia.manifold.seal_sdf_brick_10d" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"10d"},
            {"field":"field","type":"encoded_resource","kind":"sdfb"}
        ]), Value::Null),
        "hypermedia.manifold.seal_leaf_assembly_10d"
        | "hypermedia.manifold.compose_assembly_10d" => ("record", json!([
            {"field":"assembly","type":"encoded_resource","kind":"10d"},
            {"field":"scene","type":"typed_handle","kind":"scene_graph_10d"}
        ]), Value::Null),
        "qualia.manifold.seal_10d_with_cbld_licensing" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"10d"},
            {"field":"license_q42","type":"encoded_resource","kind":"q42"},
            {"field":"manifest_q42_yaml","type":"encoded_resource","kind":"yaml"}
        ]), Value::Null),
        "hypermedia.radiance.compute_scopes_and_icc" => ("record", json!([
            {"field":"image","type":"image_handle","kind":"rgba16"},
            {"field":"scopes","type":"encoded_resource","kind":"json"}
        ]), Value::Null),
        "hypermedia.radiance.develop_raw_hdr_panorama" => ("record", json!([
            {"field":"image","type":"typed_handle","kind":"radiance_lattice"},
            {"field":"metadata","type":"encoded_resource","kind":"q42"}
        ]), Value::Null),
        "hypermedia.surface.paint_3d_texture" => ("record", json!([
            {"field":"maps","type":"image_handle_map","kind":"rgba16"}
        ]), Value::Null),
        "hypermedia.kinetics.bind_skin_and_morphs" => ("record", json!([
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh"},
            {"field":"container_10d","type":"encoded_resource","kind":"10d"},
            {"field":"rig","type":"typed_handle","kind":"skeletal_rig"}
        ]), Value::Null),
        "qualia.glyph.shape_opentype_sfnt" => ("record", json!([
            {"field":"outlines","type":"encoded_resource","kind":"svg"},
            {"field":"metrics","type":"encoded_resource","kind":"json"}
        ]), Value::Null),
        "qualia.governance.validate_domain_shacl_and_tk_bc" => ("record", json!([
            {"field":"provenance_receipt","type":"encoded_resource","kind":"q42"}
        ]), Value::Null),
        "hypermedia.manifold.transfer_attributes"
        | "hypermedia.radiance.composite_aov_graph" => ("typed_handle", json!([]), Value::Null),
        "hypermedia.kinetics.track_planar_and_animate_vector"
        | "hypermedia.kinetics.simulate_control_blocks_and_cpm" => ("encoded_resource", json!([]), Value::Null),
        "hypermedia.kinetics.evaluate_absm_blendspace" => ("record", json!([
            {"field":"clip","type":"typed_handle","kind":"animation_clip"}
        ]), Value::Null),
        "hypermedia.chronicle.evaluate_tabular_workbook_cube" => ("record", json!([
            {"field":"cube","type":"typed_handle","kind":"tabular_cube"},
            {"field":"observations","type":"encoded_resource","kind":"q42","when":"projecting numeric observations"}
        ]), Value::Null),
        "hypermedia.chronicle.encode_video_master" => ("record", json!([
            {"field":"movie","type":"encoded_resource","kind":"mov"},
            {"field":"receipt","type":"encoded_resource","kind":"json"}
        ]), Value::Null),
        "hypermedia.chronicle.decode_video_master" => ("record", json!([
            {"field":"frames","type":"image_handle_list"},
            {"field":"telemetry","type":"encoded_resource","kind":"json"}
        ]), Value::Null),
        "hypermedia.chronicle.reconstruct_multiview_3d" => ("record", json!([
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh"},
            {"field":"field","type":"typed_handle","kind":"field_lattice"}
        ]), Value::Null),
        "hypermedia.kinetics.build_navmesh" => ("record", json!([
            {"field":"navmesh","type":"typed_handle","kind":"field_lattice"}
        ]), Value::Null),
        "hypermedia.kinetics.step_vbd_soft_tissue" => ("record", json!([
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh"},
            {"field":"volume_det_f","type":"typed_handle","kind":"tabular_cube"}
        ]), Value::Null),
        "hypermedia.kinetics.solve_structural_fea_multiphysics" => ("record", json!([
            {"field":"displacement_m","type":"typed_handle","kind":"field_lattice","when":"solving Hex8 elasticity"},
            {"field":"centre_strain_and_stress_pa","type":"typed_handle","kind":"field_lattice","when":"solving Hex8 elasticity"},
            {"field":"vtu","type":"encoded_resource","kind":"vtu","when":"solving Hex8 elasticity"},
            {"field":"temperature_k","type":"typed_handle","kind":"field_lattice","when":"solving Quad4 conduction"}
        ]), Value::Null),
        "hypermedia.electromagnetics.solve_maxwell_yee_3d" => ("record", json!([
            {"field":"fields","type":"typed_handle","kind":"field_lattice"},
            {"field":"emf","type":"encoded_resource","kind":"emf"}
        ]), Value::Null),
        "hypermedia.kinetics.step_cartoon_kinetics" => ("record", json!([
            {"field":"clip","type":"typed_handle","kind":"animation_clip"},
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh"},
            {"field":"deformation_samples","type":"typed_handle","kind":"tabular_cube"}
        ]), Value::Null),
        "hypermedia.kinetics.solve_cosserat_strand" => ("record", json!([
            {"field":"strands","type":"typed_handle","kind":"curve_groom_bundle"},
            {"field":"frames","type":"encoded_resource","kind":"json"}
        ]), Value::Null),
        "hypermedia.manifold.colonize_branching_graph" => ("record", json!([
            {"field":"graph","type":"typed_handle","kind":"branch_graph_10d"}
        ]), Value::Null),
        "hypermedia.geodesy.simulate_ocean_water" => ("record", json!([
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh","when":"water surface is present"},
            {"field":"fields","type":"typed_handle","kind":"field_lattice"}
        ]), Value::Null),
        "hypermedia.cosmos.ephemeris_propagate" => ("record", json!([
            {"field":"trajectory","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"}
        ]), Value::Null),
        "qualia.physics.homogenize_to_continuum" => ("record", json!([]), Value::Null),
        "qualia.accessibility.synthesize_iso17049_tactile_braille" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"10d"},
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh"},
            {"field":"receipt","type":"encoded_resource","kind":"json"}
        ]), Value::Null),
        "qualia.category.solve_adjoint_inverse_morphism" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.kinetics.solve_cfd_flip_smoke" => ("record", json!([
            {"field":"field","type":"typed_handle","kind":"field_lattice"},
        ]), Value::Null),
        "hypermedia.acoustics.master_opus_flac_and_stems" => ("record", json!([
            {"field":"audio","type":"encoded_resource","kind":"flac","when":"op=encode_flac"},
            {"field":"audio","type":"typed_handle","kind":"audio_multichannel","when":"op=time_stretch_wsola"},
            {"field":"receipt","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "qualia.quantum.simulate_openqasm_circuit" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
            {"field":"state","type":"typed_handle","kind":"field_lattice"},
        ]), Value::Null),
        "hypermedia.geodesy.ingest_gis_corpus" => ("record", json!([
            {"field":"field","type":"typed_handle","kind":"field_lattice","when":"GeoTIFF, classic NetCDF, or Zarr v3 ZIP"},
            {"field":"vector_layers","type":"encoded_resource","kind":"json","when":"LAS"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
            {"field":"roundtrip_receipt","type":"encoded_resource","kind":"q42","when":"Zarr v3 ZIP"},
        ]), Value::Null),
        "hypermedia.geodesy.krige_subsurface_strata_m64" => ("record", json!([
            {"field":"estimate","type":"typed_handle","kind":"field_lattice"},
            {"field":"variance","type":"typed_handle","kind":"field_lattice"},
            {"field":"m64","type":"encoded_resource","kind":"m64","when":"a horizon is requested and admissible"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.topology.solve_cellular_sheaf_cohomology" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.narrative.solve_linear_logic_world_grammar" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.logic.solve_cdcl_smt_and_egraph_arena" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.chronicle.transcode_av1_cmaf_mxf" => ("record", json!([
            {"field":"video","type":"encoded_resource","kind":"mp4"},
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.chronicle.demux_and_parse_mxf_cmaf" => ("record", json!([
            {"field":"timeline","type":"encoded_resource","kind":"json"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.radiance.encode_exr_jxl_ktx2" => ("record", json!([
            {"field":"image","type":"encoded_resource","kind":"exr"},
            {"field":"report","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "hypermedia.radiance.import_exr_jxl_ktx2" => ("record", json!([
            {"field":"image","type":"typed_handle","kind":"radiance_lattice"},
            {"field":"report","type":"encoded_resource","kind":"json"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.manifold.compile_bim_ifc_mep" => ("record", json!([
            {"field":"ifc","type":"encoded_resource","kind":"ifc"},
            {"field":"graph","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.fabrication.unfold_sheet_and_cam_25d" => ("record", json!([
            {"field":"dxf","type":"encoded_resource","kind":"dxf"},
        ]), Value::Null),
        "qualia.privacy.redact_clinical_and_biometric_phi" => ("record", json!([
            {"field":"frames","type":"typed_handle_array","kind":"radiance_lattice","when":"mode=authored_raster_regions"},
            {"field":"image","type":"typed_handle","kind":"radiance_lattice","when":"mode=dicom_roi_raster on a native host"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.accessibility.certify_pse_cvd_and_plain_language" => ("record", json!([
            {"field":"image","type":"typed_handle","kind":"radiance_lattice","when":"simulate_cvd"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.acoustics.synthesize_midi_sf2" => ("record", json!([
            {"field":"audio","type":"typed_handle","kind":"audio_multichannel"},
            {"field":"receipt","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "qualia.acoustics.synthesize_articulatory_speech_and_holosonic" => ("record", json!([
            {"field":"audio","type":"typed_handle","kind":"audio_multichannel"},
            {"field":"qac","type":"encoded_resource","kind":"qac"},
            {"field":"receipt","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "hypermedia.manifold.retopologize_quad" => ("record", json!([
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh"},
        ]), Value::Null),
        "hypermedia.manifold.sculpt_multires" => ("record", json!([
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh"},
            {"field":"displacement_map16","type":"typed_handle","kind":"rgba16"},
        ]), Value::Null),
        "hypermedia.surface.groom_hair_and_pelage" => ("record", json!([
            {"field":"groom","type":"typed_handle","kind":"curve_groom_bundle"},
            {"field":"material","type":"typed_handle","kind":"material_graph"},
        ]), Value::Null),
        "qualia.anatomy.bind_enthesis_and_retinaculum" => ("record", json!([
            {"field":"binding","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "hypermedia.manifold.populate_allometric_vascular_c1" => ("record", json!([
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh"},
            {"field":"field","type":"typed_handle","kind":"field_lattice"},
            {"field":"report","type":"encoded_resource","kind":"json"},
        ]), Value::Null),
        "hypermedia.manifold.amplify_terminal_phyllotaxis" => ("record", json!([
            {"field":"assembly","type":"encoded_resource","kind":"10d"},
            {"field":"scene","type":"typed_handle","kind":"scene_graph_10d"},
        ]), Value::Null),
        "hypermedia.surface.stylize_npr_cartoon" => ("record", json!([
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh"},
            {"field":"material","type":"typed_handle","kind":"material_graph"},
            {"field":"materialx","type":"encoded_resource","kind":"mtlx"},
        ]), Value::Null),
        "hypermedia.radiance.render_gpu_hybrid" => ("record", json!([
            {"field":"radiance","type":"typed_handle","kind":"radiance_lattice"},
        ]), Value::Null),
        "qualia.rights.issue_pq_vc_and_agent_state" => ("record", json!([
            {"field":"claims","type":"array","when":"mode=prepare_mldsa65_asset_claims"},
            {"field":"receipt","type":"encoded_resource","kind":"q42","when":"mode=verify_mldsa65_asset_claims"},
        ]), Value::Null),
        "qualia.physics.couple_exergetic_port_hamiltonian_operad" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.category.compose_parametric_optics_crdc" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.kinetics.solve_tribology_ehl_and_wear" => ("record", json!([
            {"field":"field","type":"typed_handle","kind":"field_lattice"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.kinetics.solve_4dvar_fluid_and_contact_adjoint" => ("record", json!([
            {"field":"initial_conditions","type":"typed_handle","kind":"field_lattice"},
            {"field":"final_conditions","type":"typed_handle","kind":"field_lattice"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.kinetics.solve_free_surface_3d" => ("record", json!([
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh"},
            {"field":"surface_field","type":"typed_handle","kind":"field_lattice"},
            {"field":"particles","type":"typed_handle","kind":"particle_set"},
        ]), Value::Null),
        "hypermedia.cosmos.synth_planetary_body" => ("record", json!([
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh"},
            {"field":"asset","type":"encoded_resource","kind":"10d"},
            {"field":"radial_height","type":"typed_handle","kind":"field_lattice"},
        ]), Value::Null),
        "hypermedia.cosmos.render_planetary_limb_sky" => ("record", json!([
            {"field":"radiance","type":"typed_handle","kind":"radiance_lattice"},
            {"field":"transmittance","type":"typed_handle","kind":"radiance_lattice"},
        ]), Value::Null),
        "hypermedia.cosmos.synth_planetary_ring" => ("record", json!([
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh"},
            {"field":"asset","type":"encoded_resource","kind":"10d"},
            {"field":"radial_optics","type":"typed_handle","kind":"field_lattice"},
        ]), Value::Null),
        "hypermedia.cosmos.step_space_weather_aurora" => ("record", json!([
            {"field":"aurora","type":"typed_handle","kind":"field_lattice"},
        ]), Value::Null),
        "hypermedia.cosmos.eval_nbody_transfer" => ("record", json!([
            {"field":"trajectory","type":"typed_handle","kind":"tabular_cube"},
        ]), Value::Null),
        "hypermedia.manifold.step_cad_brep" => ("record", json!([
            {"field":"mesh","type":"typed_handle","kind":"attributed_mesh"},
            {"field":"bom_port_graph","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.manifold.export_step_ap242_brep" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"step"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.surface.simulate_weathering_and_wear" => ("record", json!([
            {"field":"state","type":"typed_handle","kind":"field_lattice"},
        ]), Value::Null),
        "hypermedia.interchange.transcode_openusd_openvdb_alembic" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"10d"},
            {"field":"field","type":"encoded_resource","kind":"sdfb"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.fabrication.reconstruct_toolpath_to_solid" => ("record", json!([
            {"field":"asset","type":"encoded_resource","kind":"10d"},
            {"field":"field","type":"encoded_resource","kind":"sdfb"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.rights.seal_qecp_and_work_graph" => ("record", json!([
            {"field":"receipt","type":"encoded_resource","kind":"q42","when":"verify mode"},
        ]), Value::Null),
        "hypermedia.fabrication.route_pcb_and_wire_harness" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "qualia.infrastructure.solve_microgrid_and_lca_commons" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.control.bridge_iec61131_plc_and_ros2_hil" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.infrastructure.solve_multimodal_transit_and_crowd" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.infrastructure.solve_hydraulic_pipe_and_stormwater" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        "hypermedia.chronicle.calibrate_icvfx_led_volume_stage" => ("record", json!([
            {"field":"table","type":"typed_handle","kind":"tabular_cube"},
            {"field":"receipt","type":"encoded_resource","kind":"q42"},
        ]), Value::Null),
        _ => return None,
    })
}
