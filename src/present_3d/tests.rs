// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::render_m64_or_emf_card_body;

fn empty_matter_container(magic: [u8; 4]) -> Vec<u8> {
    use qualia_core_db::q42::m64_matter::M64Header;
    let mut header = M64Header { magic, ..M64Header::default() };
    header.update_crc();
    // Serialize the actual empty container header, including its integrity seal.
    let mut bytes = Vec::with_capacity(64);
    bytes.extend_from_slice(&header.magic);
    bytes.extend_from_slice(&header.version.to_le_bytes());
    bytes.extend_from_slice(&header.header_size.to_le_bytes());
    bytes.extend_from_slice(&header.total_file_size.to_le_bytes());
    for value in header.spatial_origin.into_iter().chain(header.elevation_datum) {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes.extend_from_slice(&header.chunk_table_offset.to_le_bytes());
    bytes.extend_from_slice(&header.chunk_count.to_le_bytes());
    bytes.extend_from_slice(&header.header_crc32c.to_le_bytes());
    bytes.extend_from_slice(&header.container_flags.to_le_bytes());
    bytes
}

#[test]
fn m64_card_accepts_lowercase_magic() {
    let bytes = empty_matter_container(*b"m64\0");
    let html = render_m64_or_emf_card_body("rock.m64", "m64", &bytes, "00");
    assert!(html.contains("m64\\0"));
    assert!(html.contains("Matter-64"));
    assert!(!html.contains("0x4D363400"));
}

#[test]
fn e64_is_matter_not_emf() {
    let bytes = empty_matter_container(*b"e64\0");
    let html = render_m64_or_emf_card_body("rock.e64", "e64", &bytes, "00");
    assert!(html.contains("e64\\0"));
    assert!(html.contains("Matter-64"));
    assert!(!html.contains("Q42EMF64"));
}

#[test]
fn emf_badge_is_not_e64_alias() {
    use qualia_core_db::q42::emf_container as emf;
    let mut writer = emf::EmfContainerWriter::new([0.0; 3], 1.0, [1; 3], 0.0);
    writer.add_brick_chunk(0, &[emf::EmfCellRecord64::default(); emf::EMF_BRICK_CELLS], 0, 1, 0).unwrap();
    let bytes = writer.to_bytes().unwrap();
    let html = render_m64_or_emf_card_body("field.emf", "emf", &bytes, "00");
    assert!(html.contains("Q42EMF64"));
    assert!(!html.contains("(\"e64\")"));
}

#[test]
fn p64_card_reads_tensor_count() {
    let mut bytes = vec![0u8; 64];
    bytes[..4].copy_from_slice(b"p64\0");
    bytes[36..40].copy_from_slice(&3u32.to_le_bytes());
    let html = render_m64_or_emf_card_body("model.p64", "p64", &bytes, "00");
    assert!(html.contains("p64\\0"));
    assert!(html.contains(">3<"));
}

#[test]
fn emf_v4_card_verifies_and_corrupt_v4_refuses() {
    use qualia_core_db::q42::field_envelope::{EntryInput, EnvelopeInput, Family, Limits, StructuralView};
    let mut payload = vec![0u8; 128];
    payload[..8].copy_from_slice(&1.0_f64.to_le_bytes());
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
    let mut bytes = vec![0u8; input.encoded_len(Limits::default()).unwrap()];
    input.encode_into(&mut bytes, Limits::default()).unwrap();

    let html = render_m64_or_emf_card_body("field.emf", "emf", &bytes, "00");
    assert!(html.contains("Q42EMF64"));
    assert!(html.contains("EMF v4"));

    let view = StructuralView::open(&bytes, Family::EmfV4Candidate, Limits::default()).unwrap();
    let at = view.entry(1).unwrap().payload_offset() as usize;
    bytes[at] ^= 0x55;
    let refused = render_m64_or_emf_card_body("field.emf", "emf", &bytes, "00");
    assert!(refused.contains("Container verification refused."));
}

#[test]
fn render_3d_host_fails_closed_on_corrupt_emf_before_portal_embedding() {
    use qualia_core_db::q42::field_envelope::{EntryInput, EnvelopeInput, Family, Limits, StructuralView};
    use qualia_core_db::render::assets::Mesh;
    use qualia_core_db::render::compile_10d::compile_mesh_to_10d;

    let mesh = Mesh {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        triangles: vec![[0, 1, 2]],
        min: [0.0, 0.0, 0.0],
        max: [1.0, 1.0, 0.0],
    };
    let ten_d = compile_mesh_to_10d(&mesh).unwrap();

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
    let mut emf = vec![0u8; input.encoded_len(Limits::default()).unwrap()];
    input.encode_into(&mut emf, Limits::default()).unwrap();

    let ok_html = super::render_3d_host(
        1,
        "heart.10d",
        &ten_d,
        None,
        Some(&emf),
        "heart.10d",
        "heart.emf",
        "heart.qac",
        "MESH",
        "EMF",
        "QAC",
        &[],
        "00",
    );
    assert!(ok_html.contains("data-synth-portal=\"1\""));
    assert!(ok_html.contains("data-qac-url=\"heart.qac\""));
    assert!(ok_html.contains("data-qac-b64=\"QAC\""));

    let view = StructuralView::open(&emf, Family::EmfV4Candidate, Limits::default()).unwrap();
    let at = view.entry(1).unwrap().payload_offset() as usize;
    emf[at] ^= 0x01;
    let refused_html = super::render_3d_host(
        1,
        "heart.10d",
        &ten_d,
        None,
        Some(&emf),
        "heart.10d",
        "heart.emf",
        "heart.qac",
        "MESH",
        "CORRUPT",
        "QAC",
        &[],
        "00",
    );
    assert!(refused_html.contains("Container verification refused"));
    assert!(!refused_html.contains("data-synth-portal"));
    assert!(!refused_html.contains("data-emf-b64"));
}
