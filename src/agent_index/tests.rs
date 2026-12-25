// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

#[test]
fn find_xpbd_lands_on_island_step() {
    let hit = search("xpbd", 20);
    let ids: Vec<_> = hit["morphisms"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|m| m["id"].as_str())
        .collect();
    assert!(ids.contains(&"hypermedia.kinetics.step_island_xpbd"));
    assert_eq!(hit["product"]["role"], ROLE);
    assert_eq!(hit["product"]["version"], RELEASE_VERSION);
}

#[test]
fn find_nla_and_navmesh_and_n3() {
    let nla = search("nla", 20);
    assert!(nla["morphisms"].as_array().unwrap().iter().any(|m| {
        m["id"] == "hypermedia.kinetics.evaluate_nla_channelbag"
    }));
    let nav = search("navmesh", 20);
    assert!(nav["morphisms"].as_array().unwrap().iter().any(|m| {
        m["id"] == "hypermedia.kinetics.navigate_funnel_orca"
    }));
    let n3 = search("n3", 20);
    assert!(n3["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["name"] == "synth_compile_q42"));
    assert!(n3["notes"].as_array().unwrap().iter().any(|n| {
        n.as_str().unwrap().contains("N3")
    }));
}

#[test]
fn find_godot_still_returns_kinetics_as_qualia() {
    let hit = search("godot", 20);
    assert!(hit["morphisms"].as_array().unwrap().iter().any(|m| {
        m["id"].as_str().unwrap().starts_with("hypermedia.kinetics.")
    }));
    assert!(hit["notes"].as_array().unwrap().iter().any(|n| {
        n.as_str().unwrap().contains("QualiaDB")
    }));
}

#[test]
fn find_hmc_explains_external_drop() {
    let hit = search("hmc", 20);
    assert!(hit["notes"].as_array().unwrap().iter().any(|n| {
        n.as_str().unwrap().contains("external HMC")
    }));
    assert!(hit["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["name"] == "synth_produce_present"));
}

#[test]
fn find_convert_3d_and_gpu_and_verify() {
    let conv = search("glb", 20);
    assert!(conv["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["name"] == "synth_convert_3d"));
    let gpu = search("vulkan", 20);
    assert!(gpu["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["name"] == "synth_gpu"));
    let ver = search("crc", 20);
    assert!(ver["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["name"] == "synth_verify_outputs"));
}

#[test]
fn find_operator_and_update_and_antigravity() {
    let op = search("operator", 20);
    assert!(op["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["name"] == "synth_operator_status"));
    let up = search("upgrade", 20);
    assert!(up["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["name"] == "synth_update"));
    let ag = search("antigravity", 20);
    assert!(ag["notes"].as_array().unwrap().iter().any(|n| {
        n.as_str().unwrap().contains("vendor/antigravity")
    }));
}
