//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! `SOTA-12` unit tests for `synth cook-dag`: Slim Wire `.10d` (`>= 70%` wire reduction,
//! `<= 15%` non-render overhead, `HOLO 0x0306`, `.10d.offline-master` + `emit_open_master_manifest`
//! round-trip), two-tier `AREF`/`IOVR`/`INST`, watertight `MSHL` v2, `ImpostorAtlas`, and
//! smallest-mip-first KTX2 pyramids across `H0..H6`.

use super::*;
use crate::production::{FilesProducer, ProductionLimits, ProductionSession};
use asset_production_vibe::compile_10d_impostor_lod::{
    package_runtime_archetype_10d, RuntimeArchetypeOptions,
};
use asset_production_vibe::compile_10d_slim_wire::{
    has_verified_holo_0x0306, rehydrate_master_10d_from_slim_and_sidecar,
    MAX_RUNTIME_NON_RENDER_RATIO, OPEN_MASTER_MANIFEST_SCHEMA,
};
use asset_production_vibe::compile_10d_two_tier::{
    compile_two_tier_scene_10d, TwoTierArchetypeLeaf, TwoTierInstancePlacement,
};
use asset_production_vibe::svt_dag_cook::{SvtPbrChannel, ALL_HARDWARE_DENSITY_TIERS};
use asset_production_vibe::svt_ktx2::decode_and_validate_svt_ktx2;
use qualia_core_db::container_10d::{
    parse_section_table, read_meshlet_dag_v2_section, Container10dHeader, SectionType,
    SsmInstanceCoeff, TypedFieldRecord, TypedPayloadResolver, FIELD_KIND_ARCHETYPE_REF,
    FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE, FIELD_KIND_INSTANCE_BATCH, FIELD_KIND_INSTANCE_OVERRIDES,
    MANIFOLD_IDENTITY_V2_MAX_FIELDS, MSHL_VERSION_V2,
};
use qualia_core_db::render::assets::Mesh;
use qualia_core_db::render::compile_10d::{
    compile_mesh_to_10d_with_extras_and_frames, upgrade_legacy_10d_to_holographic_v2,
    Compile10dExtras,
};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

fn sota12_grid_mesh(nx: usize, nz: usize, span: f32) -> Mesh {
    let mut positions = Vec::with_capacity((nx + 1) * (nz + 1));
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for iz in 0..=nz {
        for ix in 0..=nx {
            let x = (ix as f32 / nx as f32 - 0.5) * span;
            let z = (iz as f32 / nz as f32 - 0.5) * span;
            let y = 0.35 * (x * 0.8).sin() * (z * 0.6).cos() + 0.4;
            let p = [x, y, z];
            for k in 0..3 {
                min[k] = min[k].min(p[k]);
                max[k] = max[k].max(p[k]);
            }
            positions.push(p);
        }
    }
    let mut triangles = Vec::with_capacity(nx * nz * 2);
    let stride = (nx + 1) as u32;
    for iz in 0..nz as u32 {
        for ix in 0..nx as u32 {
            let a = iz * stride + ix;
            let b = a + 1;
            let c = (iz + 1) * stride + ix;
            let d = c + 1;
            triangles.push([a, b, c]);
            triangles.push([b, d, c]);
        }
    }
    Mesh { positions, triangles, min, max }
}

fn build_bloated_specimen_10d(mesh: &Mesh, iri: &str) -> Vec<u8> {
    let raw = compile_mesh_to_10d_with_extras_and_frames(
        mesh,
        &[],
        None,
        Compile10dExtras { topology: true, spatial_index: true },
        None,
        None,
        None,
    )
    .expect("compile bloated specimen");
    upgrade_legacy_10d_to_holographic_v2(
        &raw,
        iri,
        1,
        [0.0, 2.0, 3.0, 0.0, 0.4, 0.0, 0.0, 1.0, 1.0, 0.5],
    )
    .expect("seal HOLO 0x0306")
}

#[test]
fn cook_dag_sota12_slim_wire_reduction_and_open_master_manifest_roundtrip() {
    let mesh = sota12_grid_mesh(24, 24, 6.0);
    let master_bytes =
        build_bloated_specimen_10d(&mesh, "https://ns.civics.au/taxa/cotter-bend-terrain");

    let tmp_dir = std::env::temp_dir().join(format!(
        "synth_cook_dag_sota12_slim_{}_{}",
        std::process::id(),
        &digest(&master_bytes)[..12]
    ));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let master_path = tmp_dir.join("cotter-bend-terrain.10d");
    let out_dir = tmp_dir.join("runtime_out");
    std::fs::write(&master_path, &master_bytes).unwrap();

    let report = cook_slim_runtime_10d_with_open_master(
        &master_path,
        &out_dir,
        "https://ns.civics.au/taxa/cotter-bend-terrain",
        true,
    )
    .expect("cook slim runtime .10d with open-master manifest");

    assert!(report.master_unchanged);
    assert!(report.has_holo_0x0306);
    assert!(
        report.wire_reduction_ratio >= 0.70,
        "expected >= 70% wire reduction, got {:.2}%",
        report.wire_reduction_ratio * 100.0
    );
    assert!(
        report.non_render_ratio <= MAX_RUNTIME_NON_RENDER_RATIO,
        "expected non_render_ratio <= 0.15, got {:.4}",
        report.non_render_ratio
    );

    let manifest_path = report.open_master_manifest_path.expect("open-master manifest written");
    let manifest_json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&manifest_path).unwrap()).unwrap();
    assert_eq!(manifest_json["schema"], OPEN_MASTER_MANIFEST_SCHEMA);
    assert_eq!(manifest_json["part_3_sealed_qualia_embodiment"]["holo_0x0306_present"], true);
    assert_eq!(manifest_json["part_3_sealed_qualia_embodiment"]["non_render_budget_ok"], true);

    let runtime_bytes = std::fs::read(&report.runtime_10d_path).unwrap();
    let sidecar_bytes = std::fs::read(&report.offline_master_path).unwrap();
    let rehydrated = rehydrate_master_10d_from_slim_and_sidecar(&runtime_bytes, &sidecar_bytes)
        .expect("round-trip rehydrate master from slim + sidecar");
    assert!(has_verified_holo_0x0306(&rehydrated).unwrap());
    let rh_hdr = Container10dHeader::parse(&rehydrated).unwrap();
    let rh_descs = parse_section_table(&rehydrated, &rh_hdr).unwrap();
    assert!(rh_descs.iter().any(|d| d.typ() == Some(SectionType::Topology)));
    assert!(rh_descs.iter().any(|d| d.typ() == Some(SectionType::SpatialIndex)));
    assert_eq!(rehydrated.len(), master_bytes.len());

    // Verify CLI wiring (`synth cook-dag --master-10d ... --slim-runtime --out ...`) + fail-closed without --out.
    let cli_out = tmp_dir.join("cli_slim_out");
    assert!(
        run_cook_dag_cli(&[
            "--master-10d".into(),
            master_path.display().to_string(),
            "--slim-runtime".into(),
        ])
        .is_err(),
        "--slim-runtime without --out must fail closed"
    );
    run_cook_dag_cli(&[
        "--master-10d".into(),
        master_path.display().to_string(),
        "--slim-runtime".into(),
        "--out".into(),
        cli_out.display().to_string(),
    ])
    .expect("run_cook_dag_cli --slim-runtime");
    assert!(cli_out.join("cotter-bend-terrain.runtime.10d").exists());
    assert!(cli_out.join("cotter-bend-terrain.10d.offline-master").exists());
    assert!(cli_out.join("cotter-bend-terrain-open-master.json").exists());

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn cook_dag_sota12_two_tier_aref_iovr_inst_mshl_v2_and_impostor_atlas() {
    let mesh = sota12_grid_mesh(32, 32, 8.0);
    let master = build_bloated_specimen_10d(&mesh, "https://ns.civics.au/taxa/casuarina");
    let pkg = package_runtime_archetype_10d(
        &master,
        &mesh,
        &RuntimeArchetypeOptions {
            impostor_grid_dim: 4,
            impostor_view_resolution: 8,
            enforce_non_render_cap: true,
        },
    )
    .expect("package runtime Mode-A archetype");

    assert!(pkg.metrics.has_holo_0x0306);
    assert!(pkg.metrics.has_mshl_v2);
    assert!(pkg.metrics.has_impostor_atlas);
    assert_eq!(pkg.mshl_lod0_watertight_cracks, 0);
    assert!(pkg.metrics.wire_reduction_ratio >= 0.70);
    assert!(pkg.metrics.non_render_ratio <= MAX_RUNTIME_NON_RENDER_RATIO);
    assert_eq!(read_meshlet_dag_v2_section(&pkg.runtime_10d).unwrap().version, MSHL_VERSION_V2);

    let leaves = [TwoTierArchetypeLeaf {
        leaf_key: "casuarina.runtime.10d",
        taxon_or_class_iri: "https://ns.civics.au/taxa/casuarina",
        archetype_10d_bytes: &pkg.runtime_10d,
    }];
    let placements: Vec<TwoTierInstancePlacement> = (0..12)
        .map(|i| TwoTierInstancePlacement {
            archetype_index: 0,
            entity_iri: format!("https://ns.civics.au/cotter-bend/casuarina/{i}"),
            position_xyz: [i as f32 * 5.0, 0.0, 2.0],
            pga_motor: [1.0, 0.0, 0.0, 0.0, i as f32 * 2.5, 0.0, 1.0, 0.0],
            uniform_scale: 1.0 + (i as f32) * 0.02,
            age_days: 730.0,
            proc_seed: 9000 + i as u64,
            material_variant: 0,
            ssm_coeffs: vec![SsmInstanceCoeff { mode_id: 0, sigma_weight: 0.15 }],
            physiology: None,
        })
        .collect();
    let scene = compile_two_tier_scene_10d(
        "https://ns.civics.au/cotter-bend/casuarina-stand",
        1,
        &leaves,
        &placements,
    )
    .expect("compile two-tier scene");
    assert!(scene.two_tier_bytes * 10 < scene.flat_monolith_equivalent_bytes);

    let mut s = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
    let mut f = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
    let view = TypedPayloadResolver::new(&scene.scene_10d, &[], &mut s, &mut f).unwrap();
    assert!(view.section_payload(SectionType::QuantizedMesh).is_none());
    assert_eq!(view.payloads_of_kind(FIELD_KIND_ARCHETYPE_REF).count(), 12);
    assert_eq!(view.payloads_of_kind(FIELD_KIND_INSTANCE_OVERRIDES).count(), 12);
    assert_eq!(view.payloads_of_kind(FIELD_KIND_INSTANCE_BATCH).count(), 1);
    assert_eq!(view.payloads_of_kind(FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE).count(), 1);
    view.validate_instance_overrides().unwrap();
}

#[test]
fn cook_dag_sota12_h0_to_h6_smallest_mip_first_ktx2_pyramids() {
    let source = r#"
requires [capability("capability.invoke")];
let mat = capability.invoke("hypermedia.surface.cook_material_graph", {
    resolution: 64,
    seed: 2026,
    preserve_dag_recipe: true,
    emit_svt_pyramid: true,
    svt_tile_size: 64,
    svt_virtual_width: 4096,
    svt_virtual_height: 4096,
    svt_tier_profile: "H3:BC7",
    graph: {
        nodes: [
            { id: "fbm", op: "noise_perlin", params: { scale: 4, octaves: 6 } },
            { id: "out_a", op: "output", inputs: ["fbm"], params: { usage: "albedo" } }
        ]
    }
});
let profile = capability.invoke("hypermedia.locus.construct", { shape: "circle", radius: 1.5 });
let mesh = capability.invoke("hypermedia.manifold.extrude", {
    profile: profile,
    path: [[0.0, 0.0, 0.0], [0.0, 0.0, 1.5]]
});
let solid = capability.invoke("hypermedia.manifold.compile_10d_pbr", {
    mesh: mesh,
    dependencies: mat.dependencies
});
let asset = { files: [{ key: "bark.10d", resource: solid }] };
"#;
    let cancel = AtomicBool::new(false);
    let mut session = ProductionSession::new(
        Arc::new(FilesProducer),
        Vec::new(),
        ProductionLimits::default(),
    );
    session.submit(source, &cancel).expect("produce Master .hmc");
    let hmc_bytes = session.candidate().unwrap().bundle().to_vec();

    let tmp_dir = std::env::temp_dir().join(format!(
        "synth_cook_dag_sota12_h0_h6_{}_{}",
        std::process::id(),
        &digest(&hmc_bytes)[..12]
    ));
    let _ = std::fs::remove_dir_all(&tmp_dir);

    let (_, cooked) = cook_hmc_all_tiers_ktx2_pyramids_for_channels(
        &hmc_bytes,
        &[SvtPbrChannel::Albedo],
        64,
        64,
        Some(&tmp_dir),
    )
    .expect("cook H0..H6 KTX2 pyramids");
    assert_eq!(cooked.len(), ALL_HARDWARE_DENSITY_TIERS.len());
    for (entry, &expected_tier) in cooked.iter().zip(ALL_HARDWARE_DENSITY_TIERS.iter()) {
        assert_eq!(entry.tier, expected_tier);
        assert!(entry.smallest_mip_first);
        assert!(entry.level_byte_offsets.windows(2).all(|w| w[0] > w[1]));
        let path = entry.written_path.as_ref().expect("written ktx2 path");
        let ktx_bytes = std::fs::read(path).unwrap();
        let info = decode_and_validate_svt_ktx2(&ktx_bytes).expect("validate KTX2");
        assert!(info.smallest_mip_first);
        etalon_render::texture_codec::parse_svt_ktx2_spec(&ktx_bytes)
            .expect("etalon_render KTX2 interop");
    }

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
