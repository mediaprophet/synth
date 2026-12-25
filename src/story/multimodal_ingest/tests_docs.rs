// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::csv_tsv::extract_claims_from_csv_tsv;
use super::deflate_zlib::{adler32, crc32_ieee};
use super::ooxml_extractor::extract_claims_from_ooxml_zip;
use super::pdf_streams::extract_pdf_metadata;
use super::pdf_text_claims::extract_claims_from_pdf_bytes;
use super::{
    QUDT_CURRENCY_AUD, QUDT_UNIT_KELVIN, QUDT_UNIT_KILOGRAM, QUDT_UNIT_M3_PER_SEC,
    QUDT_UNIT_PERCENT, QUDT_UNIT_PPM, QUDT_UNIT_W_PER_M2,
};

fn encode_deflate_fixed_huffman_literals(raw: &[u8]) -> Vec<u8> {
    let mut bits: Vec<u8> = Vec::new();
    fn push_lsb(bits: &mut Vec<u8>, val: u32, width: u8) {
        for b in 0..width {
            bits.push(((val >> b) & 1) as u8);
        }
    }
    fn push_msb(bits: &mut Vec<u8>, val: u32, width: u8) {
        for b in (0..width).rev() {
            bits.push(((val >> b) & 1) as u8);
        }
    }
    push_lsb(&mut bits, 1, 1);
    push_lsb(&mut bits, 1, 2);
    for &byte in raw {
        let v = u32::from(byte);
        if v <= 143 {
            push_msb(&mut bits, 0x30 + v, 8);
        } else {
            push_msb(&mut bits, 0x190 + (v - 144), 9);
        }
    }
    push_msb(&mut bits, 0, 7);
    let mut out = Vec::with_capacity((bits.len() + 7) / 8);
    for chunk in bits.chunks(8) {
        let mut b = 0u8;
        for (i, &bit) in chunk.iter().enumerate() {
            b |= bit << i;
        }
        out.push(b);
    }
    out
}

fn pack_zip_with_entries(entries: &[(&str, &[u8], u16)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut cd = Vec::new();
    for &(name, raw, method) in entries {
        let compressed = if method == 8 {
            encode_deflate_fixed_huffman_literals(raw)
        } else {
            raw.to_vec()
        };
        let name_bytes = name.as_bytes();
        let crc = crc32_ieee(raw);
        let comp_len = compressed.len() as u32;
        let raw_len = raw.len() as u32;
        let local_off = out.len() as u32;

        out.extend_from_slice(&[0x50, 0x4B, 0x03, 0x04]);
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&comp_len.to_le_bytes());
        out.extend_from_slice(&raw_len.to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(&compressed);

        cd.extend_from_slice(&[0x50, 0x4B, 0x01, 0x02]);
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&method.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&crc.to_le_bytes());
        cd.extend_from_slice(&comp_len.to_le_bytes());
        cd.extend_from_slice(&raw_len.to_le_bytes());
        cd.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u32.to_le_bytes());
        cd.extend_from_slice(&local_off.to_le_bytes());
        cd.extend_from_slice(name_bytes);
    }
    let cd_offset = out.len() as u32;
    let cd_size = cd.len() as u32;
    let count = entries.len() as u16;
    out.extend_from_slice(&cd);
    out.extend_from_slice(&[0x50, 0x4B, 0x05, 0x06]);
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn encode_zlib_fixed(raw: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78u8, 0x9Cu8];
    out.extend_from_slice(&encode_deflate_fixed_huffman_literals(raw));
    out.extend_from_slice(&adler32(raw).to_be_bytes());
    out
}

#[test]
fn real_rfc4180_csv_and_tsv_detect_all_eight_qudt_units() {
    let csv = concat!(
        "metric,value,unit,notes\n",
        "\"Stream, Peak Temp\",294.8,K,\"Cotter Gauge \"\"Alpha\"\"\"\n",
        "River_Flow,14.25,m3/s,Gauge B\n",
        "Solar_Flux,840,W/m2,Canopy opening\n",
        "Sediment_Mass,120.5,kg,Bank capture\n",
        "Dissolved_CO2,418,ppm,Midstream\n",
        "Canopy_Cover,78.5,%,Riparian reach\n",
        "Hydrophone_Peak,220,Hz,Riffle acoustic band\n",
        "Stewardship_Grant,4500,AUD,Community catchment fund\n",
        "Creek_Name,Cotter,,Non-unit check without false K match\n"
    );
    let claims =
        extract_claims_from_csv_tsv(csv.as_bytes(), "https://dev.civics.au/data/cotter.csv")
            .expect("RFC-4180 CSV parsed");
    assert_eq!(claims.len(), 9);
    assert!(claims[0].statement.contains("Stream, Peak Temp"));
    assert!(claims[0].statement.contains("Cotter Gauge \"Alpha\""));
    assert_eq!(claims[0].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_KELVIN));
    assert_eq!(claims[1].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_M3_PER_SEC));
    assert_eq!(claims[2].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_W_PER_M2));
    assert_eq!(claims[3].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_KILOGRAM));
    assert_eq!(claims[4].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_PPM));
    assert_eq!(claims[5].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_PERCENT));
    assert_eq!(
        claims[6].qudt_unit_iri.as_deref(),
        Some(super::QUDT_UNIT_HERTZ)
    );
    assert_eq!(claims[7].qudt_unit_iri.as_deref(), Some(QUDT_CURRENCY_AUD));
    assert_eq!(
        claims[8].qudt_unit_iri.as_deref(),
        Some("http://qudt.org/vocab/unit/UNITLESS"),
        "word 'Creek' must not false-match Kelvin K"
    );

    let tsv = "station\treading\nCotter_01\t19.4 m3/s\nCotter_02\t64%\n";
    let tsv_claims =
        extract_claims_from_csv_tsv(tsv.as_bytes(), "measurements.tsv").expect("TSV parsed");
    assert_eq!(tsv_claims.len(), 2);
    assert_eq!(
        tsv_claims[0].qudt_unit_iri.as_deref(),
        Some(QUDT_UNIT_M3_PER_SEC)
    );
    assert_eq!(
        tsv_claims[1].qudt_unit_iri.as_deref(),
        Some(QUDT_UNIT_PERCENT)
    );
}

#[test]
fn real_pdf_14_stream_and_metadata_extraction_and_fail_closed_magic() {
    assert!(
        extract_claims_from_pdf_bytes(b"NOT A PDF DOCUMENT", "fake.pdf").is_err(),
        "non-PDF magic must fail closed"
    );

    let stream_content = b"BT /F1 12 Tf 48 720 Td (Canopy shade cools water by 3.4 K) Tj 0 -16 Td [(Flow) -200 (reached 14.5 m3/s)] TJ ET";
    let compressed_stream = encode_zlib_fixed(stream_content);
    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n");
    pdf.extend_from_slice(
        b"1 0 obj\n<< /Title (Cotter Creek Hydrological Dossier) /Author (Timothy Charles Holborn) >>\nendobj\n",
    );
    pdf.extend_from_slice(
        format!(
            "2 0 obj\n<< /Length {} /Filter /FlateDecode >>\nstream\n",
            compressed_stream.len()
        )
        .as_bytes(),
    );
    pdf.extend_from_slice(&compressed_stream);
    pdf.extend_from_slice(b"\nendstream\nendobj\n%%EOF\n");

    let meta = extract_pdf_metadata(&pdf).expect("metadata parsed");
    assert_eq!(meta.pdf_version, "%PDF-1.4");
    assert_eq!(
        meta.title.as_deref(),
        Some("Cotter Creek Hydrological Dossier")
    );
    assert_eq!(
        meta.author.as_deref(),
        Some("Timothy Charles Holborn")
    );

    let claims = extract_claims_from_pdf_bytes(&pdf, "https://dev.civics.au/docs/cotter.pdf")
        .expect("PDF claims extracted");
    assert_eq!(claims.len(), 3);
    assert!(claims[0]
        .statement
        .contains("Cotter Creek Hydrological Dossier"));
    assert!(claims[0].statement.contains("Timothy Charles Holborn"));
    assert!(claims[1]
        .statement
        .contains("Canopy shade cools water by 3.4 K"));
    assert_eq!(claims[1].qudt_unit_iri.as_deref(), Some(QUDT_UNIT_KELVIN));
    assert!(claims[2].statement.contains("Flow reached 14.5 m3/s"));
    assert_eq!(
        claims[2].qudt_unit_iri.as_deref(),
        Some(QUDT_UNIT_M3_PER_SEC)
    );
}

#[test]
fn real_ooxml_zip_docx_pptx_xlsx_extraction_and_deflate() {
    let word_xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p><w:r><w:t>Solar irradiance averaged 860 W/m2 across the upper basin &amp; gauge.</w:t></w:r></w:p>
    <w:p><w:r><w:t>Carbon drawdown measured 412 ppm at station B.</w:t></w:r></w:p>
  </w:body>
</w:document>"#;
    let docx_zip = pack_zip_with_entries(&[
        ("[Content_Types].xml", b"<Types/>", 0),
        ("word/document.xml", word_xml, 8),
    ]);
    let docx_claims = extract_claims_from_ooxml_zip(&docx_zip, "basin_report.docx")
        .expect("DOCX Deflate ZIP extracted");
    assert_eq!(docx_claims.len(), 2);
    assert!(docx_claims[0].statement.contains("upper basin & gauge"));
    assert_eq!(
        docx_claims[0].qudt_unit_iri.as_deref(),
        Some(QUDT_UNIT_W_PER_M2)
    );
    assert_eq!(
        docx_claims[1].qudt_unit_iri.as_deref(),
        Some(QUDT_UNIT_PPM)
    );

    let pptx_slide1 = br#"<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:sp><p:txBody><a:p><a:r><a:t>Catchment biomass reached 2450 kg.</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#;
    let pptx_zip = pack_zip_with_entries(&[("ppt/slides/slide1.xml", pptx_slide1, 8)]);
    let pptx_claims =
        extract_claims_from_ooxml_zip(&pptx_zip, "deck.pptx").expect("PPTX extracted");
    assert_eq!(pptx_claims.len(), 1);
    assert!(pptx_claims[0].statement.contains("[Slide 1]"));
    assert_eq!(
        pptx_claims[0].qudt_unit_iri.as_deref(),
        Some(QUDT_UNIT_KILOGRAM)
    );

    let shared_strings = br#"<?xml version="1.0" encoding="UTF-8"?>
<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <si><t>Budget Allocation</t></si>
  <si><t>12500 AUD</t></si>
</sst>"#;
    let xlsx_zip = pack_zip_with_entries(&[("xl/sharedStrings.xml", shared_strings, 0)]);
    let xlsx_claims =
        extract_claims_from_ooxml_zip(&xlsx_zip, "budget.xlsx").expect("XLSX extracted");
    assert_eq!(xlsx_claims.len(), 2);
    assert_eq!(
        xlsx_claims[1].qudt_unit_iri.as_deref(),
        Some(QUDT_CURRENCY_AUD)
    );

    let non_ooxml_zip = pack_zip_with_entries(&[("readme.txt", b"hello", 0)]);
    assert!(
        extract_claims_from_ooxml_zip(&non_ooxml_zip, "plain.zip").is_err(),
        "non-OOXML ZIP must fail closed"
    );
}
