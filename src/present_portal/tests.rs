// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

#[test]
fn sibling_ext_replaces_trailing_10d_only() {
    assert_eq!(
        sibling_with_ext("working/heart/heart.10d", "emf"),
        "working/heart/heart.emf"
    );
    assert_eq!(
        sibling_with_ext("/project/file/working/a.10d", "png"),
        "/project/file/working/a.png"
    );
}

#[test]
fn related_png_matches_stem_and_view_names() {
    assert!(related_png("heart/heart.10d", "heart/heart_turnaround.png"));
    assert!(related_png("heart/heart.10d", "heart/front-view-assumed.png"));
    assert!(!related_png("heart/heart.10d", "liver/liver.png"));
    assert!(!related_png("working/heart.10d", "working/heartbeat.png"));
    assert!(!related_png(
        "working/heart.10d",
        "working/heartbeat_turnaround.png"
    ));
    assert!(related_png("working/heart.10d", "working/heart_turnaround.png"));
    assert!(related_png("heart/heart.10d", "heart/front-view-assumed.png"));
}

#[test]
fn render_portal_host_includes_inline_mesh_b64() {
    let html = render_portal_host("portal-1", "heart.10d", "heart.emf", "QUFBQQ==", "QkJCQg==", &[]);
    assert!(html.contains("data-mesh-b64=\"QUFBQQ==\""));
    assert!(html.contains("data-emf-b64=\"QkJCQg==\""));
    assert!(html.contains("data-mesh-url=\"heart.10d\""));
    assert!(html.contains("data-emf-url=\"heart.emf\""));
    assert!(html.contains("data-qac-url=\"\""));
    assert!(html.contains("data-qac-b64=\"\""));
}

#[test]
fn render_portal_host_with_qac_embeds_qac_attributes_and_loader() {
    let html = render_portal_host_with_qac(
        "portal-qac",
        "heart.10d",
        "heart.emf",
        "heart.qac",
        "QUFBQQ==",
        "QkJCQg==",
        "UUFDMQ==",
        &[],
    );
    assert!(html.contains("data-qac-url=\"heart.qac\""));
    assert!(html.contains("data-qac-b64=\"UUFDMQ==\""));
    assert!(html.contains("data-mesh-b64=\"QUFBQQ==\""));
    assert!(html.contains("data-emf-b64=\"QkJCQg==\""));
    assert!(PORTAL_BOOT_JS.contains("qacB64"));
    assert!(PORTAL_BOOT_JS.contains("qacUrl"));
    assert!(PORTAL_BOOT_JS.contains("portal.load_qac("));
}

#[test]
fn portal_boot_js_loads_inline_b64_without_fetch() {
    assert!(PORTAL_BOOT_JS.contains("meshB64"));
    assert!(PORTAL_BOOT_JS.contains("b64ToU8"));
    assert!(PORTAL_BOOT_JS.contains("emfB64"));
    assert!(PORTAL_BOOT_JS.contains("function b64ToU8(b64)"));
}
