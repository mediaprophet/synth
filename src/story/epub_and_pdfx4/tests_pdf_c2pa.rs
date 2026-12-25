// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::story::bible_and_script::ParsedSceneAst;
use qualia_core_db::crypto::network::qecp::{QecpSecretKey87, QECP_BUNDLE87_WIRE_LEN};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) fn sample_scenes() -> Vec<ParsedSceneAst> {
    vec![
        ParsedSceneAst {
            scene_id: "scene_01".to_string(),
            heading: "EXT. COTTER CREEK - DAY".to_string(),
            dialogue_lines: vec![(
                "NARRATOR".to_string(),
                "Riparian canopy shade lowers peak summer water temperature by 3.4 K."
                    .to_string(),
            )],
            custom_vibe_blocking: String::new(),
            duration_seconds: 4.5,
            camera_xz: [0.5, -2.2],
        },
        ParsedSceneAst {
            scene_id: "scene_02".to_string(),
            heading: "EXT. SEDGE BANK - GOLDEN HOUR".to_string(),
            dialogue_lines: vec![(
                "ECOLOGIST".to_string(),
                "Restored bank vegetation stabilizes gravel riffles across floods."
                    .to_string(),
            )],
            custom_vibe_blocking: String::new(),
            duration_seconds: 5.0,
            camera_xz: [1.2, -2.8],
        },
        ParsedSceneAst {
            scene_id: "scene_03".to_string(),
            heading: "INT. HYDROLOGY STATION - DUSK".to_string(),
            dialogue_lines: vec![(
                "HYDROLOGIST".to_string(),
                "Dissolved oxygen recovers above 8.4 mg/L downstream.".to_string(),
            )],
            custom_vibe_blocking: String::new(),
            duration_seconds: 4.0,
            camera_xz: [-0.8, -1.9],
        },
    ]
}

pub(super) fn verify_pdf_xref_and_structure(pdf: &[u8], expected_header: &[u8]) {
    assert!(
        pdf.starts_with(expected_header),
        "expected PDF header {:?}, got {:?}",
        String::from_utf8_lossy(expected_header),
        String::from_utf8_lossy(&pdf[..pdf.len().min(16)])
    );
    assert!(pdf.ends_with(b"%%EOF\n"));

    let startxref_marker = b"startxref\n";
    let startxref_pos = pdf
        .windows(startxref_marker.len())
        .rposition(|w| w == startxref_marker)
        .expect("startxref");
    let after = std::str::from_utf8(&pdf[startxref_pos + startxref_marker.len()..])
        .expect("ASCII tail after startxref");
    let xref_line = after.lines().next().expect("xref offset line").trim();
    let xref_offset: usize = xref_line.parse().expect("numeric xref offset");
    assert!(
        pdf[xref_offset..].starts_with(b"xref\n"),
        "startxref {xref_offset} must point directly to `xref\\n`"
    );

    let trailer_marker = b"\ntrailer\n";
    let trailer_rel = pdf[xref_offset..]
        .windows(trailer_marker.len())
        .position(|w| w == trailer_marker)
        .expect("trailer after xref");
    let xref_section = std::str::from_utf8(&pdf[xref_offset..xref_offset + trailer_rel])
        .expect("ASCII xref table");
    let mut lines = xref_section.lines();
    assert_eq!(lines.next(), Some("xref"));
    let header_line = lines.next().expect("xref range line");
    let count: usize = header_line
        .split_whitespace()
        .nth(1)
        .expect("object count")
        .parse()
        .expect("numeric count");
    assert!(count >= 8);

    let mut verified_objects = 0usize;
    for obj_id in 0..count {
        let entry = lines.next().expect("xref entry line");
        if obj_id == 0 {
            assert!(entry.starts_with("0000000000 65535 f"));
        } else {
            assert!(entry.contains(" 00000 n"));
            let off: usize = entry[..10].parse().expect("10-digit byte offset");
            let expected_prefix = format!("{obj_id} 0 obj\n");
            assert!(
                pdf[off..].starts_with(expected_prefix.as_bytes()),
                "xref offset {off} for object {obj_id} did not start with `{expected_prefix}`"
            );
            verified_objects += 1;
        }
    }
    assert_eq!(verified_objects, count - 1);
}

#[test]
fn fogra39_icc_v2_profile_has_valid_128b_header_and_all_required_tags() {
    let icc = build_fogra39_cmyk_icc_v2_profile();
    assert!(icc.len() > 2000);
    let declared_size = u32::from_be_bytes([icc[0], icc[1], icc[2], icc[3]]) as usize;
    assert_eq!(declared_size, icc.len());
    assert_eq!(&icc[12..16], b"prtr");
    assert_eq!(&icc[16..20], b"CMYK");
    assert_eq!(&icc[20..24], b"XYZ ");
    assert_eq!(&icc[36..40], b"acsp");

    let tag_count = u32::from_be_bytes([icc[128], icc[129], icc[130], icc[131]]) as usize;
    assert_eq!(tag_count, 5);
    let mut tags = Vec::new();
    for i in 0..tag_count {
        let rec = 132 + i * 12;
        let sig: [u8; 4] = icc[rec..rec + 4].try_into().unwrap();
        let off = u32::from_be_bytes([icc[rec + 4], icc[rec + 5], icc[rec + 6], icc[rec + 7]])
            as usize;
        let len =
            u32::from_be_bytes([icc[rec + 8], icc[rec + 9], icc[rec + 10], icc[rec + 11]])
                as usize;
        assert_eq!(off % 4, 0, "ICC tag {:?} offset must be 4-byte aligned", sig);
        assert!(off + len <= icc.len());
        tags.push(sig);
    }
    for req in [*b"desc", *b"cprt", *b"wtpt", *b"A2B0", *b"B2A0"] {
        assert!(tags.contains(&req), "missing required ICC tag {:?}", req);
    }
}

#[test]
fn multipage_pdfx4_16_embeds_cmyk_icc_output_intent_xobject_images_and_valid_xref() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!("synth_pdfx4_test_{}_{nanos}", std::process::id()));
    let pdf_path = tmp.join("creek_restoration_booklet_pdfx4.pdf");

    let scenes = sample_scenes();
    let digest = "a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90";
    let summary = write_pdfx4_booklet(
        &pdf_path,
        "Creek Restoration Field Dossier",
        "Timothy Charles Holborn",
        &scenes,
        digest,
    )
    .expect("write multipage PDF/X-4 booklet");

    assert_eq!(summary.pdf_version, "%PDF-1.6");
    assert!(summary.page_count >= 3);
    assert!(summary.image_xobject_count >= 3);
    assert!(summary.max_measured_tac_pct <= 300.0);

    let pdf = fs::read(&pdf_path).expect("read generated PDF/X-4");
    verify_pdf_xref_and_structure(&pdf, b"%PDF-1.6\n");

    assert!(pdf.windows(b"/S /GTS_PDFX".len()).any(|w| w == b"/S /GTS_PDFX"));
    assert!(pdf
        .windows(b"/OutputConditionIdentifier (FOGRA39)".len())
        .any(|w| w == b"/OutputConditionIdentifier (FOGRA39)"));
    assert!(pdf
        .windows(b"/DestOutputProfile ".len())
        .any(|w| w == b"/DestOutputProfile "));
    assert!(pdf.windows(b"/MediaBox [0 0 612 792]".len()).any(|w| w == b"/MediaBox [0 0 612 792]"));
    assert!(pdf.windows(b"/TrimBox [18 18 594 774]".len()).any(|w| w == b"/TrimBox [18 18 594 774]"));
    assert!(pdf.windows(b"/BleedBox [9 9 603 783]".len()).any(|w| w == b"/BleedBox [9 9 603 783]"));
    assert!(pdf.windows(b"/Subtype /Image".len()).any(|w| w == b"/Subtype /Image"));
    assert!(pdf.windows(b"/ColorSpace /DeviceCMYK".len()).any(|w| w == b"/ColorSpace /DeviceCMYK"));
    assert!(pdf.windows(4).any(|w| w == b"acsp"));
    assert!(pdf.windows(4).any(|w| w == b"A2B0"));
    assert!(pdf.windows(4).any(|w| w == b"B2A0"));

    // Verify artwork override path composites custom frames cleanly
    let custom_art_path = tmp.join("creek_restoration_artwork_pdfx4.pdf");
    let custom_frame = vec![[0.24f32, 0.42, 0.36, 1.0]; 96 * 64];
    let art_summary = write_multipage_pdfx4_with_artwork(
        &custom_art_path,
        "Custom Artwork PDF/X-4",
        "Timothy Charles Holborn",
        &scenes,
        &[
            PdfX4PanelArtwork {
                label: "CANOPY SHADE".into(),
                caption: "-3.4 K SUMMER PEAK".into(),
                width: 96,
                height: 64,
                rgba_linear: custom_frame.clone(),
                chart_values: vec![12.0, 18.0, 26.0, 14.0],
            },
            PdfX4PanelArtwork {
                label: "RIFFLE OXYGEN".into(),
                caption: "+8.4 MG/L DO".into(),
                width: 96,
                height: 64,
                rgba_linear: custom_frame,
                chart_values: vec![5.2, 6.8, 7.9, 8.4],
            },
        ],
        digest,
    )
    .expect("write artwork multipage PDF/X-4");
    assert_eq!(art_summary.page_count, 2);
    assert_eq!(art_summary.image_xobject_count, 2);
    assert!(art_summary.max_measured_tac_pct <= 300.0);
    let art_pdf = fs::read(&custom_art_path).expect("read artwork PDF/X-4");
    verify_pdf_xref_and_structure(&art_pdf, b"%PDF-1.6\n");

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn c2pa_21_jumbf_store_signs_verifies_with_qecp87_and_rejects_tampering_fail_closed() {
    let scenes = sample_scenes();
    let (pdf_bytes, _) = build_multipage_pdfx4_bytes(
        "Signed Field Booklet",
        "Timothy Charles Holborn",
        &scenes,
        &[],
        "deadbeef",
    )
    .expect("build PDF/X-4");

    let (sk, pk) = QecpSecretKey87::derive_from_master_seed(&[0x42; 32], b"author-c2pa-key");
    let (_, other_pk) =
        QecpSecretKey87::derive_from_master_seed(&[0x99; 32], b"untrusted-key");

    let spec = C2pa21AssertionInput {
        title: "Creek Restoration Field Booklet".to_string(),
        attribution: "Timothy Charles Holborn".to_string(),
        project_did: "did:q42:story:creek-restoration-0x55".to_string(),
        license_spdx: "CC-BY-NC-ND-4.0".to_string(),
        media_type: "application/pdf".to_string(),
        generator: "Webizen AI Synth 0.0.41.34".to_string(),
        assertions_json: serde_json::json!({
            "pdfx_standard": "PDF/X-4",
            "output_intent": "FOGRA39",
            "max_tac_percent": 300,
        }),
    };

    let jumbf =
        build_c2pa_21_jumbf_store(&spec, &pdf_bytes, &sk).expect("sign C2PA 2.1 JUMBF store");
    assert_eq!(&jumbf[4..8], b"jumb");
    assert!(jumbf.windows(b"jumd".len()).any(|w| w == b"jumd"));
    assert!(jumbf.windows(C2PA_JUMBF_UUID.len()).any(|w| w == C2PA_JUMBF_UUID));
    assert!(jumbf.windows(b"c2ma".len()).any(|w| w == b"c2ma"));
    assert!(jumbf.windows(b"c2cs".len()).any(|w| w == b"c2cs"));

    let verified = verify_c2pa_21_jumbf_store(&jumbf, Some(&pdf_bytes), Some(&pk))
        .expect("valid QECP-87 C2PA 2.1 JUMBF verification");
    assert_eq!(verified.c2pa_uuid, C2PA_JUMBF_UUID);
    assert_eq!(verified.label, "c2pa");
    assert_eq!(verified.signer_public_key, pk);

    // 1. Tamper asset bytes -> fail closed
    let mut tampered_pdf = pdf_bytes.clone();
    tampered_pdf[10] ^= 0xFF;
    assert!(
        verify_c2pa_21_jumbf_store(&jumbf, Some(&tampered_pdf), Some(&pk)).is_err(),
        "modified PDF asset bytes must fail C2PA digest verification"
    );

    // 2. Wrong pinned public key -> fail closed
    assert!(
        verify_c2pa_21_jumbf_store(&jumbf, Some(&pdf_bytes), Some(&other_pk)).is_err(),
        "wrong pinned QECP-87 key must fail closed"
    );

    // 3. Flip 1 byte inside `c2ma` manifest assertions JSON value (keeping valid JSON) -> fail closed
    let title_pos = jumbf
        .windows(b"Creek Restoration Field Booklet".len())
        .position(|w| w == b"Creek Restoration Field Booklet")
        .expect("title string inside c2ma");
    let mut tampered_c2ma = jumbf.clone();
    tampered_c2ma[title_pos] = b'c';
    assert!(
        verify_c2pa_21_jumbf_store(&tampered_c2ma, Some(&pdf_bytes), Some(&pk)).is_err(),
        "tampered c2ma assertion payload must fail QECP-87 verification"
    );

    // 4. Flip 1 bit in ML-DSA-87 signature half inside `c2cs` -> fail closed
    let mut c2cs_hdr = [0u8; 8];
    c2cs_hdr[0..4].copy_from_slice(&((QECP_BUNDLE87_WIRE_LEN as u32) + 8).to_be_bytes());
    c2cs_hdr[4..8].copy_from_slice(b"c2cs");
    let c2cs_hdr_pos = jumbf
        .windows(8)
        .position(|w| w == c2cs_hdr)
        .expect("c2cs box header");
    let mut tampered_pq_sig = jumbf.clone();
    tampered_pq_sig[c2cs_hdr_pos + 8 + 6 + 2624 + 128] ^= 0x80;
    assert!(
        verify_c2pa_21_jumbf_store(&tampered_pq_sig, Some(&pdf_bytes), Some(&pk)).is_err(),
        "tampered ML-DSA-87 half in c2cs must fail closed"
    );

    // 5. Flip 1 bit in Ed25519 signature half inside `c2cs` -> fail closed
    let mut tampered_ed_sig = jumbf.clone();
    let last_byte = tampered_ed_sig.len() - 4;
    tampered_ed_sig[last_byte] ^= 0x40;
    assert!(
        verify_c2pa_21_jumbf_store(&tampered_ed_sig, Some(&pdf_bytes), Some(&pk)).is_err(),
        "tampered Ed25519 half in c2cs must fail closed"
    );
}
