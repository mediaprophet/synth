// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::production::{assets, digest, package, validate_resources, AssetProducer, AssetValue, ProductionContext, ProductionLimits};
use sha2::Digest;
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;

#[test]
fn selected_encoded_asset_retains_verified_shared_texture_once_and_rejects_tampering() {
    let limits = ProductionLimits::default();
    let tool_limits = assets::tool_limits(&limits);
    let cancel = AtomicBool::new(false);
    let mut host = asset_production_vibe::AssetHost {
        workspace: assets::AssetWorkspace::default(), inputs: &[], limits: &tool_limits, cancel: &cancel, work: 0,
    };
    // This is a resource-transport fixture; image decoding is tested by the import owner.
    let texture_bytes = b"original encoded texture payload".to_vec();
    let tex_digest = digest(&texture_bytes);
    let texture = host.admit_encoded("png", texture_bytes.clone()).unwrap();
    let profile = host
        .invoke(
            "hypermedia.locus.construct",
            &AssetValue::Record(BTreeMap::from([
                ("shape".into(), AssetValue::String("circle".into())),
                ("radius".into(), AssetValue::F64(4.0)),
            ])),
        )
        .unwrap();
    let mesh = host
        .invoke(
            "hypermedia.manifold.extrude",
            &AssetValue::Record(BTreeMap::from([
                ("profile".into(), profile),
                (
                    "path".into(),
                    AssetValue::List(vec![
                        AssetValue::List(vec![AssetValue::F64(0.0), AssetValue::F64(0.0), AssetValue::F64(0.0)]),
                        AssetValue::List(vec![AssetValue::F64(0.0), AssetValue::F64(0.0), AssetValue::F64(4.0)]),
                    ]),
                ),
            ])),
        )
        .unwrap();
    let mut encoded = host
        .invoke(
            "hypermedia.manifold.compile_10d",
            &AssetValue::Record(BTreeMap::from([("mesh".into(), mesh)])),
        )
        .unwrap();
    let dependency = AssetValue::Record(BTreeMap::from([
        ("digest".into(), AssetValue::String(tex_digest.clone())),
        ("mime_type".into(), AssetValue::String("image/png".into())),
        ("resource".into(), texture),
    ]));
    if let AssetValue::Record(record) = &mut encoded {
        record.insert("textures".into(), AssetValue::List(vec![dependency.clone(), dependency]));
    }
    let asset = AssetValue::Record(BTreeMap::from([("files".into(), AssetValue::List(vec![
        AssetValue::Record(BTreeMap::from([("key".into(), AssetValue::String("mesh.10d".into())), ("resource".into(), encoded.clone())]))
    ]))]));
    let context = ProductionContext { inputs: &[], limits: &limits, cancel: &cancel, assets: &host.workspace };
    let outputs = FilesProducer.produce(&asset, &context).unwrap();
    assert_eq!(outputs.len(), 2);
    assert_eq!(outputs[1].key, format!("textures/sha256/{tex_digest}"));
    assert_eq!(outputs[1].kind, "image/png");
    assert_eq!(outputs[1].bytes, texture_bytes);
    validate_resources(&outputs, &limits).unwrap();
    let bundle = package::build(&FilesProducer, &["fixture".into()], &[], &outputs, &limits).unwrap();
    let reader = qualia_core_db::bundle::BundleReader::parse(&bundle).unwrap();
    let raw_digest: [u8; 32] = sha2::Sha256::digest(&texture_bytes).into();
    let resolved = qualia_core_db::render::asset_package::resolve_hmc_texture_resource(&reader, &raw_digest).unwrap();
    assert_eq!(resolved.mime_type, "image/png");
    assert_eq!(resolved.bytes, texture_bytes);
    if let AssetValue::Record(record) = &mut encoded {
        if let Some(AssetValue::List(textures)) = record.get_mut("textures") {
            if let AssetValue::Record(texture) = &mut textures[0] {
                texture.insert("digest".into(), AssetValue::String("0".repeat(64)));
            }
        }
    }
    assert!(texture_dependencies(&encoded, &context, &mut BTreeMap::new()).unwrap_err().contains("digest"));
}

#[test]
fn chained_skl2_skin_eont_files_producer_preserves_textures_and_fails_closed_on_dangling() {
    let limits = ProductionLimits::default();
    let tool_limits = assets::tool_limits(&limits);
    let cancel = AtomicBool::new(false);
    let mut host = asset_production_vibe::AssetHost {
        workspace: assets::AssetWorkspace::default(),
        inputs: &[],
        limits: &tool_limits,
        cancel: &cancel,
        work: 0,
    };
    let profile = host
        .invoke(
            "hypermedia.locus.construct",
            &AssetValue::Record(BTreeMap::from([
                ("shape".into(), AssetValue::String("circle".into())),
                ("radius".into(), AssetValue::F64(1.0)),
            ])),
        )
        .unwrap();
    let mesh = host
        .invoke(
            "hypermedia.manifold.extrude",
            &AssetValue::Record(BTreeMap::from([
                ("profile".into(), profile),
                (
                    "path".into(),
                    AssetValue::List(vec![
                        AssetValue::List(vec![AssetValue::F64(0.0), AssetValue::F64(0.0), AssetValue::F64(0.0)]),
                        AssetValue::List(vec![AssetValue::F64(0.0), AssetValue::F64(0.0), AssetValue::F64(2.0)]),
                    ]),
                ),
            ])),
        )
        .unwrap();
    let unwrapped = host
        .invoke(
            "hypermedia.surface.unwrap_slim",
            &AssetValue::Record(BTreeMap::from([("mesh".into(), mesh.clone())])),
        )
        .unwrap();
    let AssetValue::Record(ref unwrapped_rec) = unwrapped else {
        panic!("expected unwrap record");
    };
    let uv_c10d = unwrapped_rec.get("container_10d").unwrap().clone();
    let uvs = unwrapped_rec.get("uvs").unwrap().clone();
    let mikkt = host
        .invoke(
            "hypermedia.surface.compute_mikktspace",
            &AssetValue::Record(BTreeMap::from([
                ("mesh".into(), mesh.clone()),
                ("uvs".into(), uvs),
            ])),
        )
        .unwrap();
    let AssetValue::Record(ref mikkt_rec) = mikkt else {
        panic!("expected mikkt record");
    };
    let tangents = mikkt_rec.get("tangents").unwrap().clone();
    let maps = host
        .invoke(
            "hypermedia.surface.synthesize_maps",
            &AssetValue::Record(BTreeMap::from([
                ("side".into(), AssetValue::U64(32)),
                ("seed".into(), AssetValue::U64(77)),
            ])),
        )
        .unwrap();
    let AssetValue::Record(ref maps_rec) = maps else {
        panic!("expected maps record");
    };
    let pbr_set = host
        .invoke(
            "hypermedia.surface.pack_pbr_set",
            &AssetValue::Record(BTreeMap::from([
                ("colour".into(), maps_rec.get("colour").unwrap().clone()),
                ("normal".into(), maps_rec.get("normal").unwrap().clone()),
                ("orm".into(), maps_rec.get("orm").unwrap().clone()),
            ])),
        )
        .unwrap();
    let AssetValue::Record(ref pbr_rec) = pbr_set else {
        panic!("expected pbr_set record");
    };
    let pbr_base = host
        .invoke(
            "hypermedia.manifold.compile_10d_pbr",
            &AssetValue::Record(BTreeMap::from([
                ("mesh".into(), mesh),
                ("source_10d".into(), uv_c10d),
                ("tangents".into(), tangents),
                ("colour_map".into(), pbr_rec.get("colour").unwrap().clone()),
                ("normal_map".into(), pbr_rec.get("normal").unwrap().clone()),
                ("orm_map".into(), pbr_rec.get("orm").unwrap().clone()),
                ("entity_iri".into(), AssetValue::String("https://qualiadb.org/test/e2e-hmc".into())),
            ])),
        )
        .unwrap();
    let skl2 = host
        .invoke(
            "hypermedia.kinetics.compile_skl2_rig",
            &AssetValue::Record(BTreeMap::from([
                ("source".into(), pbr_base),
                (
                    "joints".into(),
                    AssetValue::List(vec![AssetValue::Record(BTreeMap::from([
                        ("iri".into(), AssetValue::String("https://qualiadb.org/test/e2e-hmc#root".into())),
                        ("swing_twist_rad".into(), AssetValue::List(vec![AssetValue::F64(0.2), AssetValue::F64(0.2), AssetValue::F64(-0.1), AssetValue::F64(0.1)])),
                        ("solver_regime".into(), AssetValue::U64(0)),
                        ("bone_length_m".into(), AssetValue::F64(1.0)),
                        ("segment_mass_kg".into(), AssetValue::F64(10.0)),
                        ("epistemic_tier".into(), AssetValue::U64(1)),
                        ("confidence_q8".into(), AssetValue::U64(250)),
                    ]))]),
                ),
            ])),
        )
        .unwrap();
    let AssetValue::Record(ref skl2_rec) = skl2 else {
        panic!("expected skl2 record");
    };
    let skl2_c10d = skl2_rec.get("container_10d").unwrap().clone();
    let skl2_rig = skl2_rec.get("rig").unwrap().clone();
    let binds = AssetValue::List(vec![AssetValue::Record(BTreeMap::from([
        ("iri".into(), AssetValue::String("https://qualiadb.org/test/e2e-hmc#root".into())),
        ("world_position_m".into(), AssetValue::List(vec![AssetValue::F64(0.0), AssetValue::F64(0.0), AssetValue::F64(0.0)])),
        ("world_rotor_wxyz".into(), AssetValue::List(vec![AssetValue::F64(1.0), AssetValue::F64(0.0), AssetValue::F64(0.0), AssetValue::F64(0.0)])),
    ]))]);
    let skinned = host
        .invoke(
            "hypermedia.kinetics.bind_skin_and_morphs",
            &AssetValue::Record(BTreeMap::from([
                ("source".into(), skl2_c10d.clone()),
                ("rig".into(), skl2_rig),
                ("binds".into(), binds),
                ("method".into(), AssetValue::String("envelope".into())),
                ("falloff_m".into(), AssetValue::F64(5.0)),
                ("actor_group_iri".into(), AssetValue::String("https://qualiadb.org/test/e2e-hmc#root".into())),
                ("context_iri".into(), AssetValue::String("https://qualiadb.org/test/e2e-hmc".into())),
            ])),
        )
        .unwrap();
    let AssetValue::Record(ref skin_rec) = skinned else {
        panic!("expected skin record");
    };
    let skin_c10d = skin_rec.get("container_10d").unwrap().clone();
    let skin_mesh = skin_rec.get("mesh").unwrap().clone();
    let pheno_alt = host
        .invoke(
            "hypermedia.kinetics.step_cartoon_kinetics",
            &AssetValue::Record(BTreeMap::from([
                ("source".into(), skin_mesh.clone()),
                ("steps".into(), AssetValue::U64(2)),
                ("step_s".into(), AssetValue::F64(0.02)),
                ("mass_kg".into(), AssetValue::F64(12.0)),
                ("rest_height_m".into(), AssetValue::F64(2.0)),
                ("pivot_m".into(), AssetValue::List(vec![AssetValue::F64(0.0), AssetValue::F64(0.0), AssetValue::F64(0.0)])),
                ("initial_spring_displacement_m".into(), AssetValue::F64(0.1)),
                ("initial_spring_velocity_m_s".into(), AssetValue::F64(0.0)),
            ])),
        )
        .unwrap();
    let AssetValue::Record(ref alt_rec) = pheno_alt else {
        panic!("expected pheno_alt record");
    };
    let eont = host
        .invoke(
            "qualia.manifold.compile_ssm1_and_eont_affordances",
            &AssetValue::Record(BTreeMap::from([
                ("source".into(), skl2_c10d),
                ("taxon_iri".into(), AssetValue::String("https://qualiadb.org/test/e2e-hmc".into())),
                (
                    "envelope".into(),
                    AssetValue::Record(BTreeMap::from([
                        ("length_m".into(), AssetValue::List(vec![AssetValue::F64(0.5), AssetValue::F64(10.0)])),
                        ("width_m".into(), AssetValue::List(vec![AssetValue::F64(0.5), AssetValue::F64(10.0)])),
                        ("height_m".into(), AssetValue::List(vec![AssetValue::F64(0.5), AssetValue::F64(10.0)])),
                        ("mass_kg".into(), AssetValue::List(vec![AssetValue::F64(1.0), AssetValue::F64(100.0)])),
                    ])),
                ),
                ("frame_mass_kg".into(), AssetValue::F64(10.0)),
                (
                    "phenotypes".into(),
                    AssetValue::List(vec![
                        AssetValue::Record(BTreeMap::from([
                            ("mesh".into(), skin_mesh),
                            ("mass_kg".into(), AssetValue::F64(10.0)),
                        ])),
                        AssetValue::Record(BTreeMap::from([
                            ("mesh".into(), alt_rec.get("mesh").unwrap().clone()),
                            ("mass_kg".into(), AssetValue::F64(12.0)),
                        ])),
                    ]),
                ),
                ("mode_count".into(), AssetValue::U64(1)),
                (
                    "affordances".into(),
                    AssetValue::List(vec![AssetValue::Record(BTreeMap::from([
                        ("action_iri".into(), AssetValue::String("https://qualiadb.org/test/e2e-hmc#act".into())),
                        ("anchor_joint_iri".into(), AssetValue::String("https://qualiadb.org/test/e2e-hmc#root".into())),
                        ("capability_iri".into(), AssetValue::String("https://qualiadb.org/test/cap".into())),
                        ("topic_iri".into(), AssetValue::String("https://qualiadb.org/test/topic".into())),
                        ("category".into(), AssetValue::String("physical".into())),
                    ]))]),
                ),
            ])),
        )
        .unwrap();
    let AssetValue::Record(ref eont_rec) = eont else {
        panic!("expected eont record");
    };
    let eont_c10d = eont_rec.get("container_10d").unwrap().clone();

    let asset = AssetValue::Record(BTreeMap::from([(
        "files".into(),
        AssetValue::List(vec![
            AssetValue::Record(BTreeMap::from([
                ("key".into(), AssetValue::String("hero.10d".into())),
                ("resource".into(), eont_c10d.clone()),
            ])),
            AssetValue::Record(BTreeMap::from([
                ("key".into(), AssetValue::String("lods/lod0.10d".into())),
                ("resource".into(), skin_c10d),
            ])),
        ]),
    )]));
    let context = ProductionContext {
        inputs: &[],
        limits: &limits,
        cancel: &cancel,
        assets: &host.workspace,
    };
    let outputs = FilesProducer.produce(&asset, &context).expect("chained produce");
    let texture_outputs: Vec<_> = outputs
        .iter()
        .filter(|r| r.key.starts_with("textures/sha256/"))
        .collect();
    assert_eq!(texture_outputs.len(), 3, "all 3 PBR textures must survive SKL2 -> skin -> EONT");
    let bundle = package::build(&FilesProducer, &["chained".into()], &[], &outputs, &limits)
        .expect("HMC build with all textures present");
    let reader = qualia_core_db::bundle::BundleReader::parse(&bundle).unwrap();
    package::verify_hmc_bundle_texture_integrity(&reader)
        .expect("zero dangling MAT4 digests in HMC");

    // Fail-closed check: stripping "textures" from the handle must cause FilesProducer to error!
    let mut stripped = eont_c10d;
    if let AssetValue::Record(ref mut rec) = stripped {
        rec.remove("textures");
    }
    let broken_asset = AssetValue::Record(BTreeMap::from([(
        "files".into(),
        AssetValue::List(vec![AssetValue::Record(BTreeMap::from([
            ("key".into(), AssetValue::String("hero.10d".into())),
            ("resource".into(), stripped),
        ]))]),
    )]));
    let err = FilesProducer.produce(&broken_asset, &context).unwrap_err();
    assert!(
        err.contains("HMC texture integrity violation"),
        "expected fail-closed integrity error, got: {err}"
    );
}
