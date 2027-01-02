// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::file_url_from_fs_path;
use crate::production::Resource;

#[test]
fn session_presentation_embed_hint_strips_windows_verbatim_prefix() {
    assert_eq!(file_url_from_fs_path(r"\\?\C:\Temp\note.html"), "file:///C:/Temp/note.html");
    assert_eq!(file_url_from_fs_path(r"\\.\C:\Temp\note.html"), "file:///C:/Temp/note.html");
    assert_eq!(file_url_from_fs_path("//?/C:/Temp/note.html"), "file:///C:/Temp/note.html");
    assert_eq!(file_url_from_fs_path("/tmp/note.html"), "file:///tmp/note.html");
    for path in [r"\\?\C:\Temp\note.html", r"\\.\C:\Temp\note.html", "//?/C:/Temp/note.html"] {
        let url = file_url_from_fs_path(path);
        assert!(url.starts_with("file:///C:"), "got {url}");
        assert!(!url.contains("?/C:"), "verbatim prefix leaked: {url}");
    }
}

fn sample_valid_10d() -> Vec<u8> {
    use qualia_core_db::render::assets::Mesh;
    use qualia_core_db::render::compile_10d::compile_mesh_to_10d;
    let mesh = Mesh {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        triangles: vec![[0, 1, 2]],
        min: [0.0, 0.0, 0.0],
        max: [1.0, 1.0, 0.0],
    };
    compile_mesh_to_10d(&mesh).unwrap()
}

fn sample_valid_emf_v4() -> Vec<u8> {
    use qualia_core_db::q42::field_envelope::{EntryInput, EnvelopeInput, Family, Limits};
    let payload = vec![0u8; 128];
    let entry = EntryInput {
        mode: 0,
        revision: 1,
        flags: 0,
        stream_id: 0,
        frame_id: 1,
        start_tick: 0,
        time_count: 0,
        spatial_key: 0,
        record_count: 1,
        stride: 128,
        codec: 0,
        descriptor_id: 1,
        payload: &payload,
    };
    let input = EnvelopeInput {
        family: Family::EmfV4Candidate,
        flags: 0,
        metadata: &[],
        entries: &[entry],
    };
    let mut out = vec![0u8; input.encoded_len(Limits::default()).unwrap()];
    input.encode_into(&mut out, Limits::default()).unwrap();
    out
}

#[test]
fn ten_d_card_html_contains_inline_mesh_b64_and_pairs_sibling_qac() {
    let bytes = sample_valid_10d();
    let emf_bytes = sample_valid_emf_v4();
    let qac_bytes = b"qac\0\0\0\0\0sample-qac-envelope";
    let mesh = Resource { key: "heart.10d".into(), kind: "10d".into(), bytes: bytes.clone() };
    let emf = Resource { key: "heart.emf".into(), kind: "emf".into(), bytes: emf_bytes.clone() };
    let qac = Resource { key: "heart.qac".into(), kind: "qac".into(), bytes: qac_bytes.to_vec() };
    let html = super::render_resource_card_in_set(1, &mesh, &[mesh.clone(), emf, qac]);
    let mesh_b64 = super::base64_encode(&bytes);
    let emf_b64 = super::base64_encode(&emf_bytes);
    let qac_b64 = super::base64_encode(qac_bytes);
    assert!(html.contains(&format!("data-mesh-b64=\"{mesh_b64}\"")));
    assert!(html.contains(&format!("data-emf-b64=\"{emf_b64}\"")));
    assert!(html.contains("data-qac-url=\"heart.qac\""));
    assert!(html.contains(&format!("data-qac-b64=\"{qac_b64}\"")));
    assert!(html.contains("data-mesh-url=\"heart.10d\""));
}

#[test]
fn ten_d_card_fails_closed_when_sibling_emf_is_corrupt() {
    let bytes = sample_valid_10d();
    let corrupt_emf = b"Q42EMF64\x00fake-field".to_vec();
    let mesh = Resource { key: "heart.10d".into(), kind: "10d".into(), bytes };
    let emf = Resource { key: "heart.emf".into(), kind: "emf".into(), bytes: corrupt_emf };
    let html = super::render_resource_card_in_set(1, &mesh, &[mesh.clone(), emf]);
    assert!(html.contains("Container verification refused"));
    assert!(!html.contains("data-synth-portal=\"1\""));
    assert!(!html.contains("data-emf-b64="));
}

#[test]
fn oversized_emf_skips_inline_base64_and_keeps_sibling_url() {
    use qualia_core_db::q42::field_envelope::{EntryInput, EnvelopeInput, Family, Limits};
    let bytes = sample_valid_10d();
    let big_payload = vec![0u8; super::MAX_INLINE_PORTAL_B64_BYTES + 1024];
    let entry = EntryInput {
        mode: 0,
        revision: 1,
        flags: 0,
        stream_id: 0,
        frame_id: 1,
        start_tick: 0,
        time_count: 0,
        spatial_key: 0,
        record_count: 1,
        stride: big_payload.len() as u32,
        codec: 0,
        descriptor_id: 1,
        payload: &big_payload,
    };
    let input = EnvelopeInput {
        family: Family::EmfV4Candidate,
        flags: 0,
        metadata: &[],
        entries: &[entry],
    };
    let mut big_emf = vec![0u8; input.encoded_len(Limits::default()).unwrap()];
    input.encode_into(&mut big_emf, Limits::default()).unwrap();
    let mesh = Resource { key: "heart.10d".into(), kind: "10d".into(), bytes };
    let emf = Resource { key: "heart.emf".into(), kind: "emf".into(), bytes: big_emf };
    let html = super::render_resource_card_in_set(1, &mesh, &[mesh.clone(), emf]);
    assert!(html.contains("data-synth-portal=\"1\""));
    assert!(html.contains("data-emf-url=\"heart.emf\""));
    assert!(html.contains("data-emf-b64=\"\""));
    assert!(html.len() < 1024 * 1024, "HTML should stay compact without 4+ MiB base64");
}

#[test]
fn preview_html_links_external_pngs_by_default_and_embeds_on_opt_in() {
    let receipt = serde_json::json!({
        "source": {"path": "model.10d", "sha256": "abc123", "bytes": 42}
    });
    let big_png = vec![0x89u8; 2 * 1024 * 1024];
    let views = vec![("front".to_string(), big_png)];

    let default_html = super::render_10d_preview_html(&receipt, &views).expect("default preview html");
    assert!(default_html.contains(r#"src="front.png""#));
    assert!(!default_html.contains("data:image/png;base64,"));
    assert!(default_html.len() < 32 * 1024, "default preview HTML must stay < 32 KiB, got {}", default_html.len());

    let embedded_html = super::render_10d_preview_html_with_options(&receipt, &views, true)
        .expect("embedded preview html");
    assert!(embedded_html.contains("data:image/png;base64,"));
}
