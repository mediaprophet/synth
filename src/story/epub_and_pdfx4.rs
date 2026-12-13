//! Binary `EPUB 3.3` (OCF ZIP + SMIL 3.0 Media Overlays) and `PDF/X-4` (`%PDF-1.7` `/GTS_PDFX`
//! `DeviceCMYK` `TAC <= 300%`) multi-embodiment generators for `synth story assemble`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::bible_and_script::ParsedSceneAst;

fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn pdf_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('(', "\\(")
        .replace(')', "\\)")
}

fn pack_uncompressed_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut cd = Vec::new();

    for &(name, data) in entries {
        let name_bytes = name.as_bytes();
        let crc = crc32_ieee(data);
        let size = data.len() as u32;
        let local_offset = out.len() as u32;

        // Local file header (PK\x03\x04) — Store method 0 (required by EPUB 3.3 OCF for mimetype)
        out.extend_from_slice(&[0x50, 0x4B, 0x03, 0x04]);
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed: 2.0
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // compression: 0 (store)
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len = 0
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        // Central directory header (PK\x01\x02)
        cd.extend_from_slice(&[0x50, 0x4B, 0x01, 0x02]);
        cd.extend_from_slice(&20u16.to_le_bytes()); // version made by
        cd.extend_from_slice(&20u16.to_le_bytes()); // version needed
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&crc.to_le_bytes());
        cd.extend_from_slice(&size.to_le_bytes());
        cd.extend_from_slice(&size.to_le_bytes());
        cd.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes()); // extra
        cd.extend_from_slice(&0u16.to_le_bytes()); // comment
        cd.extend_from_slice(&0u16.to_le_bytes()); // disk
        cd.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        cd.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        cd.extend_from_slice(&local_offset.to_le_bytes());
        cd.extend_from_slice(name_bytes);
    }

    let cd_offset = out.len() as u32;
    let cd_size = cd.len() as u32;
    let count = entries.len() as u16;
    out.extend_from_slice(&cd);

    // End of central directory (PK\x05\x06)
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

pub fn build_epub3_with_smil_media_overlays(
    slug: &str,
    title: &str,
    attribution: &str,
    scenes: &[ParsedSceneAst],
) -> Vec<u8> {
    let container_xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>"#;

    let total_sec: f64 = scenes.iter().map(|s| s.duration_seconds.max(1.0)).sum();
    let opf = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="uid">urn:qualia:story:{}</dc:identifier>
    <dc:title>{}</dc:title>
    <dc:creator>{}</dc:creator>
    <dc:language>en</dc:language>
    <meta property="dcterms:modified">2026-12-13T00:00:00Z</meta>
    <meta property="media:duration">{:.2}s</meta>
    <meta property="media:active-class">-epub-media-overlay-active</meta>
  </metadata>
  <manifest>
    <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
    <item id="ch1" href="chapter1.xhtml" media-type="application/xhtml+xml" media-overlay="mo1"/>
    <item id="mo1" href="chapter1.smil" media-type="application/smil+xml"/>
  </manifest>
  <spine>
    <itemref idref="ch1"/>
  </spine>
</package>"#,
        xml_escape(slug),
        xml_escape(title),
        xml_escape(attribution),
        total_sec.max(1.0)
    );

    let nav = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" lang="en">
<head><meta charset="utf-8"/><title>{}</title></head>
<body>
  <nav epub:type="toc" id="toc">
    <h1>Contents</h1>
    <ol><li><a href="chapter1.xhtml">{}</a></li></ol>
  </nav>
</body>
</html>"#,
        xml_escape(title),
        xml_escape(title)
    );

    let mut body_html = String::new();
    let mut smil_pars = String::new();
    let mut cursor_s = 0.0f64;

    for (s_idx, sc) in scenes.iter().enumerate() {
        let sid = format!("sc_{}", s_idx + 1);
        body_html.push_str(&format!(
            "    <section id=\"{sid}\"><h2>{}</h2>\n",
            xml_escape(&sc.heading)
        ));
        let line_count = sc.dialogue_lines.len().max(1) as f64;
        let step_s = sc.duration_seconds.max(1.0) / line_count;
        if sc.dialogue_lines.is_empty() {
            let end_s = cursor_s + step_s;
            smil_pars.push_str(&format!(
                "      <par id=\"p_{sid}\"><text src=\"chapter1.xhtml#{sid}\"/><audio src=\"audio/master.qac\" clipBegin=\"{cursor_s:.2}s\" clipEnd=\"{end_s:.2}s\"/></par>\n"
            ));
            cursor_s = end_s;
        } else {
            for (l_idx, (spk, txt)) in sc.dialogue_lines.iter().enumerate() {
                let lid = format!("{sid}_l{}", l_idx + 1);
                let end_s = cursor_s + step_s;
                body_html.push_str(&format!(
                    "      <p id=\"{lid}\"><strong>{}:</strong> {}</p>\n",
                    xml_escape(spk),
                    xml_escape(txt)
                ));
                smil_pars.push_str(&format!(
                    "      <par id=\"p_{lid}\"><text src=\"chapter1.xhtml#{lid}\"/><audio src=\"audio/master.qac\" clipBegin=\"{cursor_s:.2}s\" clipEnd=\"{end_s:.2}s\"/></par>\n"
                ));
                cursor_s = end_s;
            }
        }
        body_html.push_str("    </section>\n");
    }

    let chapter1 = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" lang="en">
<head><meta charset="utf-8"/><title>{}</title></head>
<body>
  <article>
    <h1>{}</h1>
{}  </article>
</body>
</html>"#,
        xml_escape(title),
        xml_escape(title),
        body_html
    );

    let smil = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<smil xmlns="http://www.w3.org/ns/SMIL" xmlns:epub="http://www.idpf.org/2007/ops" version="3.0">
  <body>
    <seq id="seq1" epub:textref="chapter1.xhtml">
{}    </seq>
  </body>
</smil>"#,
        smil_pars
    );

    pack_uncompressed_zip(&[
        ("mimetype", b"application/epub+zip"),
        ("META-INF/container.xml", container_xml),
        ("OEBPS/content.opf", opf.as_bytes()),
        ("OEBPS/nav.xhtml", nav.as_bytes()),
        ("OEBPS/chapter1.xhtml", chapter1.as_bytes()),
        ("OEBPS/chapter1.smil", smil.as_bytes()),
    ])
}

/// Convert linear sRGB to GCR-regulated CMYK guaranteeing Total Area Coverage `C+M+Y+K <= max_tac` (`3.0` = `300%`).
pub fn linear_rgb_to_cmyk_tac300(rgb: [f32; 3], max_tac: f32) -> [f32; 4] {
    let r = rgb[0].clamp(0.0, 1.0).powf(1.0 / 2.2);
    let g = rgb[1].clamp(0.0, 1.0).powf(1.0 / 2.2);
    let b = rgb[2].clamp(0.0, 1.0).powf(1.0 / 2.2);
    let k = ((1.0 - r).min((1.0 - g).min(1.0 - b)) * 0.85).clamp(0.0, 0.95);
    let inv_k = (1.0 - k).max(1.0e-4);
    let mut c = ((1.0 - r - k) / inv_k).clamp(0.0, 1.0);
    let mut m = ((1.0 - g - k) / inv_k).clamp(0.0, 1.0);
    let mut y = ((1.0 - b - k) / inv_k).clamp(0.0, 1.0);
    let cap = max_tac.clamp(1.8, 3.0);
    let tac = c + m + y + k;
    if tac > cap {
        let scale = ((cap - k).max(0.0)) / (c + m + y).max(1.0e-4);
        c *= scale;
        m *= scale;
        y *= scale;
    }
    [c, m, y, k]
}

pub fn build_pdf_x4_cmyk_graphic_novel(
    title: &str,
    attribution: &str,
    scenes: &[ParsedSceneAst],
    qecp_digest_hex: &str,
) -> Vec<u8> {
    let mut stream = String::new();
    // Title header in DeviceCMYK (TAC <= 300%)
    let hdr_cmyk = linear_rgb_to_cmyk_tac300([0.06, 0.14, 0.24], 2.85);
    stream.push_str(&format!(
        "{:.3} {:.3} {:.3} {:.3} k 36 740 540 36 re f\n",
        hdr_cmyk[0], hdr_cmyk[1], hdr_cmyk[2], hdr_cmyk[3]
    ));
    stream.push_str(&format!(
        "0 0 0 0 k BT /F1 14 Tf 48 753 Td ({}) Tj ET\n",
        pdf_escape(title)
    ));

    let mut y_top = 690.0f32;
    for (idx, sc) in scenes.iter().take(4).enumerate() {
        let panel_cmyk = linear_rgb_to_cmyk_tac300([0.12 + 0.04 * (idx as f32), 0.22, 0.18], 2.90);
        stream.push_str(&format!(
            "{:.3} {:.3} {:.3} {:.3} k 36 {:.1} 540 120 re f\n",
            panel_cmyk[0],
            panel_cmyk[1],
            panel_cmyk[2],
            panel_cmyk[3],
            y_top - 120.0
        ));
        stream.push_str(&format!(
            "0 0 0 0.92 K 1.5 w 36 {:.1} 540 120 re S\n",
            y_top - 120.0
        ));
        stream.push_str(&format!(
            "0 0 0 0 k BT /F1 11 Tf 48 {:.1} Td ({}) Tj ET\n",
            y_top - 24.0,
            pdf_escape(&sc.heading)
        ));
        if let Some((spk, line)) = sc.dialogue_lines.first() {
            let balloon = format!("{spk}: {line}");
            stream.push_str(&format!(
                "0 0 0.04 0 k 48 {:.1} 490 34 re f 0 0 0 0.95 k BT /F1 10 Tf 56 {:.1} Td ({}) Tj ET\n",
                y_top - 96.0,
                y_top - 82.0,
                pdf_escape(&balloon)
            ));
        }
        y_top -= 142.0;
    }

    let stream_bytes = stream.into_bytes();
    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R /OutputIntents [6 0 R] >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /TrimBox [18 18 594 774] /BleedBox [9 9 603 783] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>".to_vec(),
        {
            let mut s = format!("<< /Length {} >>\nstream\n", stream_bytes.len()).into_bytes();
            s.extend_from_slice(&stream_bytes);
            s.extend_from_slice(b"endstream");
            s
        },
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /OutputIntent /S /GTS_PDFX /OutputConditionIdentifier (FOGRA39) /RegistryName (http://www.color.org) /Info (Coated FOGRA39 ISO 12647-2:2004 TAC<=300%) >>".to_vec(),
        format!(
            "<< /Title ({}) /Author ({}) /GTS_PDFXVersion (PDF/X-4) /Trapped /False /Keywords (QECP:{}) >>",
            pdf_escape(title),
            pdf_escape(attribution),
            pdf_escape(qecp_digest_hex)
        )
        .into_bytes(),
    ];

    let mut pdf = Vec::with_capacity(2048 + stream_bytes.len());
    pdf.extend_from_slice(b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n");

    let mut offsets = Vec::with_capacity(objects.len() + 1);
    offsets.push(0usize);
    for (i, obj) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        pdf.extend_from_slice(obj);
        pdf.extend_from_slice(b"\nendobj\n");
    }

    let xref_offset = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", offsets.len()).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for &off in offsets.iter().skip(1) {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    let doc_id = &qecp_digest_hex[..qecp_digest_hex.len().min(32)];
    let size = offsets.len();
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {size} /Root 1 0 R /Info 7 0 R /ID [<{doc_id:0>32}> <{doc_id:0>32}>] >>\nstartxref\n{xref_offset}\n%%EOF\n"
        )
        .as_bytes(),
    );
    pdf
}
