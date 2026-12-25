// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use qualia_mcp::authoring::AuthoringBackend;

#[test]
fn synth_2026_11_requirements_sessions_changelog_validation_verification_and_convert3d_pass() {
    let dir = unique_dir();
    let mut mcp = StandaloneSynthMcp::default()
        .with_output_root(NativeOutputRoot::admit(&dir).unwrap());

    // REQ-1, REQ-4, REQ-5: synth_sessions returns build_identity, gpu_runtime_profile, and session slots
    let sess = mcp.call("synth_sessions", json!({"gpu_backend": "vulkan"})).unwrap();
    assert_eq!(sess["build_identity"]["license"], "CC-BY-NC-ND-4.0");
    assert_eq!(sess["gpu_runtime_profile"]["selected_gpu_backend"], "vulkan");
    assert_eq!(sess["sessions"]["schema"], "synth.resource-admission-slots/v1");

    // REQ-6: synth_changelog_license sets & validates a Dual-Regime License Contract (SHACL roi_multiplier cap)
    let lic = mcp
        .call(
            "synth_changelog_license",
            json!({
                "action": "set_license",
                "project_dir": dir.to_string_lossy(),
                "asset_id": "urn:qualia:test:work",
                "regime": "commons_paydown",
                "target_pool_t_cents": 100000,
                "roi_multiplier": 2.5,
                "settled_s_cents": 40000
            }),
        )
        .unwrap();
    assert_eq!(lic["status"], "ok");
    assert_eq!(lic["remaining_recovery_cents"], 60000);
    assert_eq!(lic["is_commons_discharged"], false);

    // REQ-8: synth_validate_model checks required fields, ClaimBasis, and ReferenceBindings
    let form = mcp
        .call(
            "synth_validate_model",
            json!({
                "subject_class": "MechanicalVehicle",
                "fields": [
                    {"name": "length_m", "value": 4.95, "qudt_unit": "qudt:Meter", "claim_basis": "Measured", "references": [{"source_id": "spec-01", "kind": "standard"}]},
                    {"name": "width_m", "value": 1.85, "qudt_unit": "qudt:Meter", "claim_basis": "Measured", "references": [{"source_id": "spec-01", "kind": "standard"}]},
                    {"name": "height_m", "value": 1.92, "qudt_unit": "qudt:Meter", "claim_basis": "Measured", "references": [{"source_id": "spec-01", "kind": "standard"}]},
                    {"name": "dry_mass_kg", "value": 2150.0, "qudt_unit": "qudt:Kilogram", "claim_basis": "Measured", "references": [{"source_id": "spec-01", "kind": "standard"}]},
                    {"name": "youngs_modulus_mpa", "value": 210000.0, "claim_basis": "Derived"},
                    {"name": "yield_stress_mpa", "value": 350.0, "claim_basis": "Derived"},
                    {"name": "kinematic_solver_regime", "value": "ArticulatedRigidBodyDca", "claim_basis": "ModelAssumption"},
                    {"name": "multiscale_strata_l0_l6", "value": ["L0","L1","L2","L5","L6"], "claim_basis": "Described", "references": [{"source_id": "q42-01", "kind": "q42_assertion"}]}
                ]
            }),
        )
        .unwrap();
    assert_eq!(form["status"], "pass");
    assert_eq!(form["populated_required"], 8);

    // Phase 1 & REQ-9: synth_convert_3d converts an OBJ with CC-BY-NC-ND-4.0 license and synth_verify_outputs passes
    let obj_path = dir.join("source_tri.obj");
    std::fs::write(&obj_path, b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
    let conv_out = dir.join("converted_out");
    let conv = mcp
        .call(
            "synth_convert_3d",
            json!({
                "source_path": obj_path.to_string_lossy(),
                "out_dir": conv_out.to_string_lossy(),
                "spdx_license": "CC-BY-NC-ND-4.0",
                "creator": "Timothy Charles Holborn",
                "attribution_notice": "Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0",
                "asset_uri": "urn:qualia:test:converted_tri"
            }),
        )
        .unwrap();
    assert_eq!(conv["status"], "ok");
    assert_eq!(conv["changelog_head_rev"], 1);

    let ver = mcp
        .call(
            "synth_verify_outputs",
            json!({ "export_dir": conv_out.to_string_lossy() }),
        )
        .unwrap();
    assert_eq!(ver["overall_technical_status"], "pass");
    assert!(ver["checked_count"].as_u64().unwrap() >= 1);

    // Anatomical Modeling Constraints, ShEx Stratified Recursion, and 4-Regime Pathological Validation Gate
    let anat_ok = mcp
        .call(
            "synth_validate_model",
            json!({
                "subject_class": "HumanAnatomy",
                "fields": [
                    {"name": "height_or_length_m", "value": 1.75, "qudt_unit": "qudt:Meter", "claim_basis": "Measured", "references": [{"source_id": "fma:20394", "kind": "q42_assertion"}]},
                    {"name": "body_mass_kg", "value": 72.0, "qudt_unit": "qudt:Kilogram", "claim_basis": "Measured", "references": [{"source_id": "fma:20394", "kind": "q42_assertion"}]},
                    {"name": "cortical_bmd_g_cm3", "value": 1.85, "claim_basis": "Measured", "references": [{"source_id": "fma:5018", "kind": "q42_assertion"}]},
                    {"name": "kinematic_solver_regime", "value": "ArticulatedXpbdGeodesicRetinaculum", "claim_basis": "Described", "references": [{"source_id": "fma:71324", "kind": "q42_assertion"}]},
                    {"name": "joint_swing_twist_limits", "value": "6dof_screw_cones", "claim_basis": "Measured", "references": [{"source_id": "fma:35175", "kind": "q42_assertion"}]},
                    {"name": "musculotendon_actuation_pathways", "value": "barycentric_uv_enthesis_geodesic", "claim_basis": "Described", "references": [{"source_id": "fma:30316", "kind": "q42_assertion"}]},
                    {"name": "multiscale_strata_l0_l6", "value": ["L0","L1","L2","L3","L4","L5","L6"], "claim_basis": "Described", "references": [{"source_id": "fma:20394", "kind": "q42_assertion"}]}
                ],
                "topological_layers": [
                    {
                        "entity_id": "fma:Heart",
                        "ontology_ref": "http://purl.obolibrary.org/obo/UBERON_0000948",
                        "layer_kind": "internal_organ",
                        "d_min": 0.0,
                        "d_max": 0.15,
                        "parent_cavity_id": "did:qualia:anatomy:thoracic_cavity",
                        "suspended_by_id": "did:qualia:anatomy:fibrous_pericardium",
                        "max_cavity_sdf_phi_m": -0.004,
                        "cavity_clearance_eps_m": 0.001,
                        "volume_det_f": 1.00
                    },
                    {
                        "entity_id": "fma:Femur_periosteum",
                        "layer_kind": "periosteum_capsule",
                        "d_min": 0.00,
                        "d_max": 0.06,
                        "diaphyseal_growth_s_range": [0.0, 1.0]
                    },
                    {
                        "entity_id": "fma:Patellar_ligament",
                        "layer_kind": "ligament_deep_tendon",
                        "d_min": 0.06,
                        "d_max": 0.18,
                        "enthesis_bindings": ["did:qualia:anatomy:patella", "did:qualia:anatomy:tibia"],
                        "crosses_polyaxial_joint": true,
                        "retinaculum_or_compartment_id": "did:qualia:anatomy:extensor_retinaculum",
                        "max_enthesis_uv_drift_m": 0.00002
                    },
                    {
                        "entity_id": "fma:Rectus_femoris",
                        "layer_kind": "musculature",
                        "d_min": 0.18,
                        "d_max": 0.72,
                        "enthesis_bindings": ["did:qualia:anatomy:ilium_aiis", "did:qualia:anatomy:patella"],
                        "crosses_polyaxial_joint": true,
                        "retinaculum_or_compartment_id": "did:qualia:anatomy:fascia_lata_compartment",
                        "max_enthesis_uv_drift_m": 0.00001,
                        "volume_det_f": 1.01
                    },
                    {
                        "entity_id": "uberon:Subcutaneous_adipose_depot",
                        "layer_kind": "subcutis_fascia",
                        "d_min": 0.75,
                        "d_max": 0.90,
                        "pathology_regime": "adipose_hypertrophy_hyperplasia",
                        "pathology_ontology_ref": "http://purl.obolibrary.org/obo/CL_0000136",
                        "adipose_mean_cell_volume_pl": 620.0,
                        "adipose_cell_density_per_mm3": 1400.0,
                        "retinacula_cutis_septa_tethers": 48,
                        "visceral_ectopic_spillover_routed": true
                    },
                    {
                        "entity_id": "doid:Subcutaneous_lipoma_cyst",
                        "layer_kind": "subcutis_fascia",
                        "d_min": 0.78,
                        "d_max": 0.89,
                        "pathology_regime": "encapsulated_cyst_benign",
                        "pathology_ontology_ref": "http://purl.obolibrary.org/obo/DOID_3315",
                        "is_encapsulated": true,
                        "boundary_behavior": "displace_only",
                        "volume_det_f": 1.00
                    },
                    {
                        "entity_id": "doid:Invasive_ductal_carcinoma_margin",
                        "layer_kind": "musculature",
                        "d_min": 0.50,
                        "d_max": 0.96,
                        "pathology_regime": "malignant_invasive_neoplasm",
                        "pathology_ontology_ref": "http://purl.obolibrary.org/obo/DOID_3008",
                        "is_encapsulated": false,
                        "boundary_behavior": "invasive_spiculated",
                        "authorized_exception": "qualia:TissueInvasion",
                        "proliferation_kinetics": "gompertzian",
                        "tumor_to_host_stiffness_ratio": 4.5
                    },
                    {
                        "entity_id": "hp:Urticaria_reaction_diffusion_dermal_shell",
                        "layer_kind": "dermis_epidermis",
                        "d_min": 0.92,
                        "d_max": 1.00,
                        "pathology_regime": "cutaneous_pathogen_rash",
                        "pathology_ontology_ref": "http://purl.obolibrary.org/obo/HP_0001025",
                        "boundary_behavior": "manifold_reaction_diffusion",
                        "pathogen_causal_pathway": "systemic_visceral_ige_histamine_pulse",
                        "reaction_diffusion_pde_active": true,
                        "independent_rash_mesh_count": 0
                    }
                ],
                "shex_nodes": [
                    {
                        "node_id": "bone_t5",
                        "shape": "BoneOrgan",
                        "did": "did:qualia:anatomy:vertebra_t5",
                        "ontology_ref": "http://purl.obolibrary.org/obo/UBERON_0002347",
                        "stream_state": "LoadedHmcPayload",
                        "sdf_buffer_offset": 4096,
                        "ten_d_vector_ref": "qualia://anatomy/thorax/t5.10d",
                        "cyclic_links": ["joint_costovertebral_5"]
                    },
                    {
                        "node_id": "joint_costovertebral_5",
                        "shape": "SynovialJoint",
                        "did": "did:qualia:anatomy:costovertebral_joint_5",
                        "ontology_ref": "http://purl.obolibrary.org/obo/UBERON_0002221",
                        "stream_state": "WireframeStub",
                        "bounding_sphere_radius": 0.018,
                        "chunk_endpoint": "qualia://anatomy/thorax/costovertebral_5.hmc",
                        "cyclic_links": ["bone_t5", "bone_rib5"]
                    },
                    {
                        "node_id": "bone_rib5",
                        "shape": "BoneOrgan",
                        "did": "did:qualia:anatomy:rib_5",
                        "ontology_ref": "http://purl.obolibrary.org/obo/UBERON_0002228",
                        "stream_state": "LoadedHmcPayload",
                        "sdf_buffer_offset": 16384,
                        "ten_d_vector_ref": "qualia://anatomy/thorax/rib5.10d",
                        "cyclic_links": ["joint_costovertebral_5"]
                    }
                ]
            }),
        )
        .unwrap();
    assert_eq!(
        anat_ok["status"], "pass",
        "expected pass for valid 5-layer anatomy + DOID-authorized invasion + ShEx cyclic loop, got violations: {:?}",
        anat_ok["qudt_and_citation_violations"]
    );
    assert_eq!(
        anat_ok["topological_and_radial_invariants"]["pathology_regime_checks"],
        4
    );
    assert!(
        anat_ok["topological_and_radial_invariants"]["authorized_pathology_exceptions"]
            .as_array()
            .unwrap()
            .len()
            >= 1
    );
    assert_eq!(
        anat_ok["shex_shapemap_and_cyclic_topology"]["stratified_cyclic_links_verified"],
        4
    );

    let _ = std::fs::remove_dir_all(dir);
}
