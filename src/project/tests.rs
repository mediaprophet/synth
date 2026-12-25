// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::impls::next_id;
use super::*;
use std::fs;

#[test]
fn annotation_mcp_assigns_generated_fields() {
    let dir = std::env::temp_dir().join(format!("synth-project-{}", next_id()));
    fs::create_dir_all(&dir).unwrap();
    let added = dispatch_annotations_mcp(json!({
        "action": "add",
        "project_dir": dir,
        "file": "heart.10d",
        "comment": "Verified the native cutaway silhouette"
    }))
    .unwrap();

    assert_eq!(added["status"], "added");
    let item = &added["annotation"];
    assert!(item["id"].as_str().unwrap().starts_with("ann-"));
    assert!(!item["created_at"].as_str().unwrap().is_empty());
    assert_eq!(item["lane"], "working");
    let reopened = dispatch_annotations_mcp(json!({
        "project_dir": dir,
        "action": "list"
    }))
    .unwrap();
    assert_eq!(&reopened["items"][0], item);
    fs::remove_dir_all(dir).ok();
}

#[test]
fn annotation_requires_substance() {
    let dir = std::env::temp_dir().join(format!("synth-project-{}", next_id()));
    fs::create_dir_all(dir.join("working")).unwrap();
    fs::create_dir_all(dir.join("delivered")).unwrap();
    let project = Project::from_root(dir.clone()).unwrap();
    let err = project
        .add_annotation(Annotation {
            id: String::new(),
            created_at: String::new(),
            lane: "working".into(),
            file: "heart.10d".into(),
            aspect: String::new(),
            tags: vec![],
            rating: 0,
            comment: String::new(),
            links: vec![],
            camera_yaw: None,
            camera_pitch: None,
            camera_distance: None,
            time_seconds: None,
            frame_index: None,
            screen_pin_uv: None,
            addressed: false,
        })
        .unwrap_err();
    assert!(err.contains("comment"));
    fs::remove_dir_all(dir).ok();
}

#[test]
fn file_kind_classifies_hmc_siblings() {
    assert_eq!(file_kind("mesh.10d"), "10d");
    assert_eq!(file_kind("field.emf"), "emf");
    assert_eq!(file_kind("sound.qac"), "qac");
    assert_eq!(file_kind("legacy.Q4AU"), "file");
    assert_eq!(file_kind("legacy.bin"), "file");
    assert_eq!(mime_for("qac"), "application/octet-stream");
    assert_eq!(file_kind("matter.m64"), "m64");
    assert_eq!(file_kind("alias.e64"), "e64");
    assert_eq!(file_kind("weights.p64"), "p64");
    assert_eq!(file_kind("logic.q42"), "q42");
    assert_eq!(file_kind("pack.hmc"), "hmc");
}
