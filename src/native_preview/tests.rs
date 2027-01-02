// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::textures::{
    check_no_sibling_hmc_policy, discover_sibling_hmc, extract_10d_material_texture_digests,
    SiblingHmcMatch,
};
use qualia_core_db::{
    bundle::BundleWriter,
    container_10d::{attach_material_section, MaterialRecord, SubmeshRange},
    render::{
        asset_package::texture_hmc_key,
        assets::Mesh,
        compile_10d::{compile_mesh_to_10d, upgrade_legacy_10d_to_holographic_v2},
    },
};
use sha2::{Digest, Sha256};
use std::fs;

fn make_textured_10d(texture_bytes: &[u8]) -> (Vec<u8>, [u8; 32]) {
    let digest: [u8; 32] = Sha256::digest(texture_bytes).into();
    let mesh = Mesh {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        triangles: vec![[0, 1, 2]],
        min: [0.0, 0.0, 0.0],
        max: [1.0, 1.0, 0.0],
    };
    let raw = compile_mesh_to_10d(&mesh).unwrap();
    let mut mat = MaterialRecord::legacy_default();
    mat.base_color_texture = digest;
    let range = SubmeshRange {
        first_index: 0,
        index_count: 3,
        material_id: mat.id,
        semantic_id: 1,
    };
    let with_mat = attach_material_section(&raw, &[mat], &[range], 3).unwrap();
    let sealed = upgrade_legacy_10d_to_holographic_v2(
        &with_mat,
        "urn:qualia:test:preview-sibling",
        1,
        [0.0, 1.0, 1.0, 0.5, 0.5, 0.0, 0.0, 1.0, 1.0, 0.5],
    )
    .unwrap();
    (sealed, digest)
}

#[test]
fn preview_auto_discovers_sibling_hmc_by_exact_entry_and_digest_and_enforces_strict_mode() {
    let tex_bytes = b"\x89PNG\r\n\x1a\nsynthetic-sibling-payload".to_vec();
    let (ten_d, digest) = make_textured_10d(&tex_bytes);
    let required_digests = extract_10d_material_texture_digests(&ten_d).unwrap();
    assert_eq!(required_digests, vec![digest]);

    let tmp = std::env::temp_dir().join(format!(
        "synth-preview-sibling-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let asset_path = tmp.join("hero.10d");
    fs::write(&asset_path, &ten_d).unwrap();

    // 1. No sibling HMC yet -> strict mode fails closed, non-strict warns.
    assert!(discover_sibling_hmc(&asset_path, &ten_d, &required_digests).is_none());
    let strict_err = check_no_sibling_hmc_policy(&asset_path, &required_digests, true).unwrap_err();
    assert!(strict_err.contains("ETALON_STRICT_NO_FALLBACK=1"));
    let non_strict = check_no_sibling_hmc_policy(&asset_path, &required_digests, false).unwrap();
    assert_eq!(non_strict["resident"], 0);
    assert_eq!(non_strict["requested"], 1);

    // 2. Sibling HMC with textures/sha256/<digest> only (different .10d name / digest-only match).
    let mut tex_only_writer = BundleWriter::new();
    tex_only_writer
        .add_file(texture_hmc_key(&digest), "image/png", tex_bytes.clone(), None)
        .unwrap();
    let tex_only_hmc = tex_only_writer.build().unwrap();
    let sibling_other = tmp.join("bundle.hmc");
    fs::write(&sibling_other, &tex_only_hmc).unwrap();
    match discover_sibling_hmc(&asset_path, &ten_d, &required_digests) {
        Some(SiblingHmcMatch::TexturesOnly { matched_digests, .. }) => {
            assert_eq!(matched_digests, vec![digest]);
        }
        other => panic!("expected TexturesOnly sibling match, got {other:?}"),
    }

    // 3. Exact sibling foo.hmc containing outputs/hero.10d + texture takes priority.
    let mut exact_writer = BundleWriter::new();
    exact_writer
        .add_file("outputs/hero.10d", "10d", ten_d.clone(), None)
        .unwrap();
    exact_writer
        .add_file(texture_hmc_key(&digest), "image/png", tex_bytes, None)
        .unwrap();
    let exact_hmc = exact_writer.build().unwrap();
    let sibling_exact = tmp.join("hero.hmc");
    fs::write(&sibling_exact, &exact_hmc).unwrap();
    match discover_sibling_hmc(&asset_path, &ten_d, &required_digests) {
        Some(SiblingHmcMatch::ExactAsset {
            hmc_path,
            asset_key,
            ..
        }) => {
            assert_eq!(hmc_path, sibling_exact.canonicalize().unwrap());
            assert_eq!(asset_key, "outputs/hero.10d");
        }
        other => panic!("expected ExactAsset sibling match, got {other:?}"),
    }

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn strip_side_arg_validates_bounds_and_defaults_to_768() {
    let to_vec = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let (rest, side) = super::strip_side_arg(&to_vec(&["--asset", "a.10d"])).unwrap();
    assert_eq!(side, 768);
    assert_eq!(rest, to_vec(&["--asset", "a.10d"]));

    for valid in ["256", "768", "1024", "2048"] {
        let (rest, side) = super::strip_side_arg(&to_vec(&["--side", valid, "--asset", "a.10d"])).unwrap();
        assert_eq!(side, valid.parse::<u32>().unwrap());
        assert_eq!(rest, to_vec(&["--asset", "a.10d"]));
    }
    for invalid in ["128", "4096", "abc", "-1"] {
        assert!(
            super::strip_side_arg(&to_vec(&["--side", invalid])).is_err(),
            "expected --side {invalid} to be rejected"
        );
    }
    assert!(super::strip_side_arg(&to_vec(&["--side"])).is_err());
}
