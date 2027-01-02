// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{catalogue, output_recipes, preview::preview_command};
use std::path::Path;

#[test]
fn default_preview_forwards_canonical_package_and_asset_key_without_shell() {
    let command = preview_command(
        Path::new("synth.exe"),
        Path::new("export/mesh.10d"),
        Path::new("review"),
        Path::new("asset.hmc"),
        "outputs/mesh.10d",
    );
    let args: Vec<_> = command
        .get_args()
        .map(|v| v.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        args,
        [
            "preview",
            "--asset",
            "export/mesh.10d",
            "--out",
            "review",
            "--hmc",
            "asset.hmc",
            "--asset-key",
            "outputs/mesh.10d"
        ]
    );
}

#[test]
fn output_recipes_declare_emf_v4_and_qac_v1_formats() {
    let recipes = output_recipes();
    let list = recipes.as_array().expect("output_recipes returns array");
    let emf = list.iter().find(|r| r["id"] == "emf").expect("emf recipe");
    assert_eq!(emf["resource_key"], "field.emf");
    assert_eq!(emf["resource_kind"], "emf");
    assert_eq!(emf["container_magic"], "Q42EMF64");
    assert_eq!(emf["container_version"], 4);

    let qac = list.iter().find(|r| r["id"] == "qac").expect("qac recipe");
    assert_eq!(qac["resource_key"], "signal.qac");
    assert_eq!(qac["resource_kind"], "qac");
    assert_eq!(qac["container_magic"], "qac\0\0\0\0\0");
    assert_eq!(qac["container_version"], 1);

    let cat = catalogue();
    let compile_emf = cat["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|op| op["id"] == "hypermedia.electromagnetics.compile_emf")
        .unwrap();
    assert_eq!(compile_emf["output"]["type"], "encoded_resource");

    let encode_aac = cat["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|op| op["id"] == "hypermedia.acoustics.encode_aac")
        .unwrap();
    assert_eq!(encode_aac["output"]["type"], "encoded_resource");
    assert_eq!(cat["output_recipes"], recipes);
    assert_eq!(cat["recipes"], recipes);
}

#[test]
fn wp10_morphisms_have_explicit_contracts_and_exhibit_profile_is_registered() {
    let cat = catalogue();
    let profiles = cat["production_profiles"]
        .as_array()
        .expect("production_profiles");
    let exhibit = profiles
        .iter()
        .find(|p| p["id"] == "exhibit")
        .expect("exhibit profile");
    assert_eq!(exhibit["resource_mib"], 512);
    assert_eq!(exhibit["aggregate_mib"], 4096);
    assert_eq!(exhibit["package_mib"], 4608);

    let ops = cat["operations"].as_array().expect("operations");
    let wp10_ids = [
        "hypermedia.electromagnetics.synthesize_prospect_leaf_emf",
        "hypermedia.electromagnetics.fit_spectral_basis_jakob",
        "hypermedia.electromagnetics.verify_mueller_surface_sheaf",
        "hypermedia.electromagnetics.project_observer_standpoint",
        "hypermedia.electromagnetics.solve_canopy_geometric_optical_emf",
        "hypermedia.electromagnetics.evaluate_rf_vegetation_attenuation",
        "hypermedia.surface.bind_emf_material_10d",
        "hypermedia.surface.synthesize_sggx_microflake_field",
        "hypermedia.surface.transcode_standpoint_compressed_atlas",
        "hypermedia.surface.pack_plane_split_blocks",
        "hypermedia.manifold.cluster_foliage_aggregate_lods",
        "hypermedia.manifold.bake_raytraced_emf_impostor_10d",
        "hypermedia.manifold.compile_two_tier_forest_assembly",
        "hypermedia.manifold.verify_impostor_silhouette_psnr",
        "hypermedia.manifold.upgrade_legacy_rgba_10d_to_emf",
        "hypermedia.geodesy.pack_bayer_horizon_tiles",
        "hypermedia.geodesy.build_canopy_shadow_pyramid",
        "qualia.biosphere.couple_ecophysiology_to_emf_override",
        "qualia.biosphere.simulate_lidar_waveform_from_emf",
        "qualia.biosphere.audit_stand_biodiversity_allometry",
        "hypermedia.radiance.verify_multi_backend_shader_bundle",
        "qualia.container.seal_multi_tier_hmc_embodiment",
        "hypermedia.radiance.render_multimodal_standpoint_sheet",
        "qualia.container.audit_zero_heap_sentinel_budget",
        "hypermedia.interchange.export_gltf_glb_10d",
        "hypermedia.manifold.audit_assembly_clearance",
        "hypermedia.manifold.compile_halfspace_convex_10d",
        "hypermedia.manifold.verify_cavity_enclosure_witness",
        "hypermedia.manifold.fuse_sparse_colored_tsdf_10d",
        "hypermedia.manifold.consolidate_anisotropic_surfels_10d",
        "hypermedia.manifold.audit_deadload_structural_equilibrium",
        "hypermedia.discourse.project_hlr_blueprint_svg",
    ];
    for id in wp10_ids {
        let op = ops
            .iter()
            .find(|o| o["id"] == id)
            .unwrap_or_else(|| panic!("missing contract for {id}"));
        assert_eq!(op["output"]["type"], "record", "contract output type for {id}");
    }
}

#[test]
fn all_1300_morphisms_have_explicit_typed_contracts_and_zero_operation_specific_fallbacks() {
    let cat = catalogue();
    assert_eq!(cat["count"], 1300);
    let ops = cat["operations"].as_array().expect("operations array");
    assert_eq!(ops.len(), 1300);

    let admitted_output_types = [
        "record",
        "encoded_resource",
        "mesh_handle",
        "locus_handle",
        "rgba_handle",
        "rgb_handle",
        "audio_handle",
        "typed_handle",
        "list",
        "profile_dependent",
    ];

    for op in ops {
        let id = op["id"].as_str().expect("id string");
        let out_type = op["output"]["type"].as_str().expect("output.type string");
        assert_ne!(
            out_type, "operation_specific",
            "{id} must not fall back to generic operation_specific"
        );
        assert!(
            admitted_output_types.contains(&out_type),
            "{id} returned unexpected output.type '{out_type}'"
        );
        assert!(
            op["category"].as_str().is_some_and(|c| !c.is_empty()),
            "{id} missing category metadata"
        );
        assert!(
            op["parameters"].as_array().is_some_and(|p| !p.is_empty()),
            "{id} missing explicit parameter names"
        );
        assert!(
            op["schema_metadata"]["schema_hash"]
                .as_str()
                .is_some_and(|h| h.len() == 16),
            "{id} missing deterministic 16-hex schema_hash"
        );
        if out_type == "record" {
            assert!(
                op["output"]["resource_fields"]
                    .as_array()
                    .is_some_and(|f| !f.is_empty()),
                "{id} record contract must declare explicit resource_fields"
            );
        }
        if matches!(
            out_type,
            "mesh_handle" | "locus_handle" | "rgba_handle" | "rgb_handle" | "audio_handle"
        ) {
            assert!(
                op["output"]["encoder"]["operation"].as_str().is_some(),
                "{id} handle output '{out_type}' must provide an explicit encoder operation pointer"
            );
        }
    }
}
