// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::html::portal_file_preview;
use super::*;
use crate::project::ListedFile;

fn sample_file(lane: &str, rel: &str, kind: &str) -> ListedFile {
    ListedFile {
        lane: lane.into(),
        rel: rel.into(),
        kind: kind.into(),
        bytes: 64,
        previewable: true,
    }
}

#[test]
fn portal_file_preview_pairs_sibling_qac_in_same_lane() {
    let mesh = sample_file("working", "heart/heart.10d", "10d");
    let qac = sample_file("working", "heart/heart.qac", "qac");
    let other_lane_qac = sample_file("final", "other/other.qac", "qac");

    let paired = portal_file_preview(&mesh, &[mesh.clone(), qac]);
    assert!(paired.contains("data-qac-url=\"/project/file/working/heart/heart.qac\""));

    let unpaired = portal_file_preview(&mesh, &[mesh.clone(), other_lane_qac]);
    assert!(unpaired.contains("data-qac-url=\"\""));
}

fn sample_annotation(id: &str, aspect: &str, pin: Option<[f32; 2]>) -> Annotation {
    Annotation {
        id: id.into(),
        created_at: "1700000000".into(),
        lane: "working".into(),
        file: "heart/heart.10d".into(),
        aspect: aspect.into(),
        tags: vec!["anatomy".into()],
        rating: 4,
        comment: "Check left ventricular wall".into(),
        links: vec![],
        camera_yaw: Some(0.5),
        camera_pitch: Some(0.2),
        camera_distance: Some(1.5),
        time_seconds: Some(0.0),
        frame_index: Some(0),
        screen_pin_uv: pin,
        addressed: false,
    }
}

#[test]
fn rebase_project_review_anchors_classifies_preserved_rebased_and_ambiguous() {
    let pin_with_aspect = sample_annotation("ann-1", "left_ventricle", Some([0.42, 0.58]));
    let semantic_only = sample_annotation("ann-2", "aortic_valve", None);
    let pin_no_aspect = sample_annotation("ann-3", "", Some([0.5, 0.5]));
    let invalid_pin = sample_annotation("ann-4", "apex", Some([1.25, -0.1]));

    // Same .hmc digest preserves valid anchors
    let same = rebase_project_review_anchors(
        &[pin_with_aspect.clone(), semantic_only.clone(), invalid_pin.clone()],
        "abc123",
        "abc123",
        1e-4,
    );
    assert_eq!(same["same_revision"], true);
    assert_eq!(same["counts"]["preserved"], 2);
    assert_eq!(same["counts"]["ambiguous_needs_human_review"], 1);
    assert_eq!(same["anchors"][0]["status"], "preserved");
    assert_eq!(same["anchors"][2]["status"], "ambiguous_needs_human_review");

    // Changed .hmc digest with 1e-4 m tolerance rebases semantic+pin, preserves semantic-only,
    // and flags missing-aspect / invalid-pin for human review
    let diff = rebase_project_review_anchors(
        &[pin_with_aspect.clone(), semantic_only, pin_no_aspect, invalid_pin],
        "abc123",
        "def456",
        1e-4,
    );
    assert_eq!(diff["same_revision"], false);
    assert_eq!(diff["counts"]["preserved"], 1);
    assert_eq!(diff["counts"]["rebased_within_tolerance"], 1);
    assert_eq!(diff["counts"]["ambiguous_needs_human_review"], 2);
    assert_eq!(diff["anchors"][0]["status"], "rebased_within_tolerance");
    assert_eq!(diff["anchors"][1]["status"], "preserved");
    assert_eq!(diff["anchors"][2]["status"], "ambiguous_needs_human_review");
    assert_eq!(diff["anchors"][3]["status"], "ambiguous_needs_human_review");

    // Zero tolerance flags cross-revision UV pin as ambiguous_needs_human_review
    let zero_tol = rebase_project_review_anchors(&[pin_with_aspect], "abc123", "def456", 0.0);
    assert_eq!(zero_tol["counts"]["ambiguous_needs_human_review"], 1);
    assert_eq!(zero_tol["anchors"][0]["status"], "ambiguous_needs_human_review");
}
