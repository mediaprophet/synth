// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn unique_tmp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir =
        std::env::temp_dir().join(format!("synth-mv-{tag}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn convert_3d_exhibit_profile_emits_open_master_manifest_and_enforces_vis_only_fail_closed() {
    let root = unique_tmp_dir("exhibit");
    let obj_path = root.join("specimen.obj");
    fs::write(&obj_path, b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
    let ovoxel_sibling = root.join("specimen.ovoxel.json");
    fs::write(
        &ovoxel_sibling,
        br#"{"schema":"synth.ovoxel-volumetric-sidecar/v1","voxel_resolution":512}"#,
    )
    .unwrap();

    // Fail-closed: VIS_ONLY rejects non-visible standpoint before creating out_dir
    let blocked_out = root.join("blocked_out");
    let err = convert_3d_with_provenance(
        json!({
            "source_path": obj_path.to_string_lossy(),
            "out_dir": blocked_out.to_string_lossy(),
            "spdx_license": "CC-BY-NC-ND-4.0",
            "attribution_notice": "Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0",
            "quality_profile": "exhibit",
            "epistemic_class": "VIS_ONLY",
            "emf_standpoint": "FalseColorNdvi"
        }),
        Convert3dProvenanceOverrides::default(),
    )
    .expect_err("VIS_ONLY must reject non-visible standpoint fail-closed");
    assert!(err.contains("VIS_ONLY"));
    assert!(
        !blocked_out.exists(),
        "fail-closed error must not create out_dir"
    );

    // Exhibit profile automatically emits 3-Part Open Master Archive + VIS_ONLY EMF metadata
    let out_dir = root.join("exhibit_out");
    let receipt = convert_3d_with_provenance(
        json!({
            "source_path": obj_path.to_string_lossy(),
            "out_dir": out_dir.to_string_lossy(),
            "spdx_license": "CC-BY-NC-ND-4.0",
            "attribution_notice": "Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0",
            "asset_uri": "urn:qualia:test:exhibit-specimen",
            "quality_profile": "exhibit"
        }),
        Convert3dProvenanceOverrides::default(),
    )
    .expect("exhibit conversion succeeds");

    assert_eq!(receipt["quality_profile"], "exhibit");
    assert_eq!(receipt["emf_first_v4"]["epistemic_class"], "VIS_ONLY");
    assert_eq!(receipt["emf_first_v4"]["band_validity_mask"], 1);
    assert_eq!(receipt["emf_first_v4"]["fail_closed_non_visible"], true);
    assert_eq!(receipt["emf_first_v4"]["physiological_iovr_v2_bytes"], 8);
    assert_eq!(receipt["emf_first_v4"]["impostor_v2_tag"], "IMPO");
    assert_eq!(receipt["emf_first_v4"]["impostor_v2_plane_align_bytes"], 64);
    assert!(
        PathBuf::from(
            receipt["ovoxel_sidecar_path"]
                .as_str()
                .expect("auto-discovered ovoxel")
        )
        .is_file(),
        "companion .ovoxel.json must be auto-discovered and sealed"
    );
    assert!(
        PathBuf::from(
            receipt["provenance_q42_path"]
                .as_str()
                .expect("provenance_q42_path")
        )
        .is_file(),
        "companion -provenance.q42 must be compiled and sealed"
    );

    let om_path = PathBuf::from(
        receipt["open_master_manifest_path"]
            .as_str()
            .expect("open_master_manifest_path"),
    );
    assert!(om_path.is_file());
    let om_val: Value = serde_json::from_slice(&fs::read(&om_path).unwrap()).unwrap();
    assert_eq!(om_val["schema"], "synth.open-master-archive/v1");
    assert_eq!(om_val["prolog_sentinel_42mib_enforced_on_q42"], true);
    assert_eq!(
        om_val["part_1_editable_open_masters"]["klod_tiers"]["KLOD0"]["max_joints"],
        256
    );
    assert_eq!(
        om_val["part_3_sealed_qualia_embodiment"]["emf_first_v4_readiness"]["mat4_binding_tag"],
        "MEMF"
    );

    let manifest_yaml = fs::read_to_string(out_dir.join("manifest.q42.yaml")).unwrap();
    assert!(manifest_yaml.contains("quality_profile: \"exhibit\""));
    assert!(manifest_yaml.contains("epistemic_class: \"VIS_ONLY\""));
    assert!(manifest_yaml.contains("impostor_v2_plane_align_bytes: 64"));
    assert!(manifest_yaml.contains("specimen-open-master.json"));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn plenum_six_layer_readiness_passes_complete_fauna_and_blocks_missing_vbc1() {
    let complete = json!({
        "@id": "https://ecopunk.org/entity/taxa/macropus-giganteus",
        "asset_class": "fauna",
        "spatial_topology": {
            "bounding_sphere_m": 1.35,
            "aabb_min_m": [-0.3, 0.0, -1.2],
            "aabb_max_m": [0.3, 1.72, 0.45],
            "streaming": { "priority_weight": 0.85 },
            "render_profiles": { "holo": {}, "lod0": {}, "lod1": {}, "lod2": {}, "impostor": {} },
            "collision_hulls": { "simple": [{ "shape": "capsule" }] },
            "visibility_proxies": { "shadow_proxy": "dist/lods/lod2.10d", "sdf_gi_volume": {} }
        },
        "physics_matter": {
            "dynamics": { "mass_kg": 54.0, "friction_static": 0.75 },
            "surface_materials": [{ "tag": "ecopunk:MatMammalianPelage" }],
            "fracture_destructibility": { "destructible": false, "not_applicable_reason": "Non-violent fauna invariant" },
            "thermodynamics_weathering": { "thermal_emission_c": 36.2 }
        },
        "kinematics_animation": {
            "rig": { "section": "SKL1", "joint_count": 28 },
            "ik_targets": [{ "id": "ik_foot_l" }],
            "secondary_motion": { "spring_chains": [{ "joints": ["left_ear"] }] },
            "state_graph": {
                "clips": {
                    "rest":   { "duration_s": 4.8,   "propulsion_window": [0.0, 0.0] },
                    "walk":   { "duration_s": 1.333, "propulsion_window": [0.25, 0.68] },
                    "active": { "duration_s": 0.667, "propulsion_window": [0.36, 0.96] }
                }
            }
        },
        "interactions_affordances": {
            "trigger_volumes": [{ "id": "trig_wake" }],
            "smart_object_slots": [{ "affordance_iri": "ecopunk:InspectableSpecimen" }],
            "state_machine": {
                "script_abi": "vibe:0.2/actor-soa",
                "controller": "source/actuation.vibe",
                "controller_vbc": "dist/actuation.vbc"
            },
            "navigation_markup": { "navmesh_carve": "dynamic_obstacle" }
        },
        "sensory_spectral_acoustic": {
            "surface_optical": { "albedo": "a.png", "normal": "n.png", "orm": "o.png" },
            "overlay_receivers": { "accepts_decals": false },
            "acoustic_profile": { "cues": [{ "id": "cue.vocal" }], "acoustic_material": { "absorption": 0.42 } },
            "non_visual_stimuli": { "emf_entry": "dist/field.emf" }
        },
        "persistence_provenance": {
            "serialization": { "delta_fields": ["world_pos64"] },
            "ecology_lifecycle": { "activity_schedule": "crepuscular" },
            "provenance_rights": {
                "creator": "Timothy Charles Holborn",
                "license_spdx": "CC-BY-NC-ND-4.0",
                "qecp_signature_alg": "ed25519+ml-dsa-87"
            }
        }
    });
    let pass_report = evaluate_plenum_six_layer_readiness(&complete);
    assert_eq!(pass_report["promotion_gate"], "PASS");
    assert_eq!(pass_report["completeness_score_0_100"], 100);

    let mut incomplete = complete.clone();
    incomplete["interactions_affordances"]["state_machine"]["controller_vbc"] = Value::Null;
    let blocked = evaluate_plenum_six_layer_readiness(&incomplete);
    assert_eq!(blocked["promotion_gate"], "BLOCKED");
    assert_eq!(
        blocked["layers"]["L4_interactions_affordances"]["status"],
        "BLOCKED"
    );
    assert_eq!(
        blocked["layers"]["L4_interactions_affordances"]["cues"][0]["remediation_morphism"],
        "qualia.vibe.compile_vbc1"
    );
}

#[test]
fn multi_kingdom_form_validation_covers_fungi_lichen_bryophyte_herb_and_kelp() {
    let mk = |name: &str, value: Value| {
        json!({
            "name": name,
            "value": value,
            "claim_basis": "Derived"
        })
    };
    let fungi = validate_computational_model_form(json!({
        "subject_class": "Fungi",
        "fields": [
            mk("height_m", json!(0.14)),
            mk("cap_or_thallus_width_m", json!(0.18)),
            mk("mycelial_depth_or_span_m", json!(0.45)),
            mk("chitin_cell_wall_modulus_mpa", json!(28.0)),
            mk("turgor_pressure_mpa", json!(0.65)),
            mk("spore_dispersal_mechanism", json!("ballistospore_lamellae")),
            mk("kinematic_solver_regime", json!("hyphal_turgor_flex")),
            mk("multiscale_strata_l0_l6", json!(["L0", "L1", "L2", "L4", "L5"]))
        ],
        "topological_layers": [
            {"entity_id": "trama", "layer_kind": "medullary_trama_core", "d_min": 0.05, "d_max": 0.40},
            {"entity_id": "gills", "layer_kind": "hymenophore_lamellae_pores", "d_min": 0.72, "d_max": 0.92},
            {"entity_id": "cap", "layer_kind": "pileipellis_veil_cuticle", "d_min": 0.90, "d_max": 1.00},
            {"entity_id": "mycelium", "layer_kind": "hyphal_mycelium_rhizomorph", "d_min": 0.00, "d_max": 1.00}
        ]
    }))
    .expect("fungi form validation");
    assert_eq!(fungi["schema"], FORM_VALIDATION_SCHEMA);
    assert_eq!(fungi["status"], "pass", "{fungi}");
    assert_eq!(
        fungi["missing_required_fields"].as_array().unwrap().len(),
        0,
        "{fungi}"
    );
    assert_eq!(
        fungi["qudt_and_citation_violations"]
            .as_array()
            .unwrap()
            .len(),
        0,
        "{fungi}"
    );

    let fungi_inverted = validate_computational_model_form(json!({
        "subject_class": "Fungi",
        "fields": [],
        "topological_layers": [
            {"entity_id": "trama", "layer_kind": "medullary_trama_core", "d_min": 0.05, "d_max": 0.98},
            {"entity_id": "cap", "layer_kind": "pileipellis_veil_cuticle", "d_min": 0.90, "d_max": 0.95}
        ]
    }))
    .expect("fungi inverted check");
    assert_eq!(fungi_inverted["status"], "fail");
    assert!(
        !fungi_inverted["qudt_and_citation_violations"]
            .as_array()
            .unwrap()
            .is_empty(),
        "inverted fungal trama piercing pileipellis must fail closed"
    );

    for (cls, req) in [
        ("Lichen", "poikilohydric_hydration_ratio"),
        ("Bryophyte", "poikilohydric_hydration_ratio"),
        ("HerbaceousFlora", "root_or_rhizome_depth_m"),
        ("MacroalgaeKelp", "buoyancy_density_kg_m3"),
    ] {
        assert!(
            required_fields_for_subject_class(cls).contains(&req),
            "{cls} must require {req}"
        );
    }
    assert!(required_fields_for_subject_class("VascularPlant").contains(&"wood_density_kg_m3"));
    assert!(required_fields_for_subject_class("Flora").contains(&"wood_density_kg_m3"));
}
