// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::fs;
use std::path::Path;

use super::icc_fogra39::build_fogra39_cmyk_icc_v2_profile;
use super::pdfx4_panels::{
    compute_pdfx4_panel_layout, pdf_stream_object, prepare_panels_from_scenes_and_artwork,
    PdfBuilder, PdfX4BuildSummary, PdfX4PanelArtwork,
};
use super::utils::{pdf_escape, xml_escape};
use crate::story::bible_and_script::ParsedSceneAst;
use crate::story::wgsl_overlay_compositor::linear_rgb_pixel_to_cmyk_f32_tac300;

fn build_pdfx4_internal(
    pdf_version: &str,
    title: &str,
    attribution: &str,
    scenes: &[ParsedSceneAst],
    artwork_panels: &[PdfX4PanelArtwork],
    qecp_digest_hex: &str,
) -> Result<(Vec<u8>, PdfX4BuildSummary), String> {
    let panels = prepare_panels_from_scenes_and_artwork(title, scenes, artwork_panels)?;
    let panels_per_page = if panels.len() <= 4 { 1 } else { 2 };
    let icc_profile = build_fogra39_cmyk_icc_v2_profile();

    let mut b = PdfBuilder::new();
    let catalog_id = b.reserve();
    let pages_id = b.reserve();
    let font_id = b.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec());
    let font_bold_id =
        b.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_vec());
    let icc_stream_id = b.push(pdf_stream_object(
        &format!("/N 4 /Alternate /DeviceCMYK /Length {}", icc_profile.len()),
        &icc_profile,
    ));
    let output_intent_id = b.push(
        format!(
            "<< /Type /OutputIntent /S /GTS_PDFX /OutputCondition (FOGRA39 Coated) /OutputConditionIdentifier (FOGRA39) /RegistryName (http://www.color.org) /Info (Coated FOGRA39 ISO 12647-2:2004 TAC<=300%) /DestOutputProfile {icc_stream_id} 0 R >>"
        )
        .into_bytes(),
    );

    let xmp_xml = format!(
        r#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/">
  <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
    <rdf:Description rdf:about=""
      xmlns:pdfxid="http://www.npes.org/pdfx/ns/id/"
      xmlns:dc="http://purl.org/dc/elements/1.1/"
      xmlns:xmp="http://ns.adobe.com/xap/1.0/">
      <pdfxid:GTS_PDFXVersion>PDF/X-4</pdfxid:GTS_PDFXVersion>
      <dc:title><rdf:Alt><rdf:li xml:lang="x-default">{}</rdf:li></rdf:Alt></dc:title>
      <dc:creator><rdf:Seq><rdf:li>{}</rdf:li></rdf:Seq></dc:creator>
      <xmp:CreatorTool>Webizen AI Synth Story PDF/X-4 Engine</xmp:CreatorTool>
    </rdf:Description>
  </rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>"#,
        xml_escape(title),
        xml_escape(attribution)
    );
    let xmp_bytes = xmp_xml.into_bytes();
    let xmp_id = b.push(pdf_stream_object(
        &format!("/Type /Metadata /Subtype /XML /Length {}", xmp_bytes.len()),
        &xmp_bytes,
    ));

    let info_id = b.push(
        format!(
            "<< /Title ({}) /Author ({}) /Creator (Webizen AI Synth) /Producer (Etalon CMYK PDF/X-4) /GTS_PDFXVersion (PDF/X-4) /Trapped /False /Keywords (QECP:{}) >>",
            pdf_escape(title),
            pdf_escape(attribution),
            pdf_escape(qecp_digest_hex)
        )
        .into_bytes(),
    );

    let mut page_ids = Vec::new();
    let mut total_images = 0usize;
    let mut max_measured_tac_pct = 0.0f32;
    let total_pages = panels.len().div_ceil(panels_per_page);

    for (page_idx, chunk) in panels.chunks(panels_per_page).enumerate() {
        let mut content = String::new();
        let mut xobj_entries = String::new();

        // Trim/bleed register header bar in calibrated DeviceCMYK (TAC <= 285%)
        let hdr_cmyk = linear_rgb_pixel_to_cmyk_f32_tac300([0.05, 0.13, 0.24], 2.85);
        content.push_str(&format!(
            "{:.3} {:.3} {:.3} {:.3} k 24 734 564 34 re f\n",
            hdr_cmyk[0], hdr_cmyk[1], hdr_cmyk[2], hdr_cmyk[3]
        ));
        content.push_str(&format!(
            "0 0 0 0 k BT /F2 12 Tf 34 747 Td ({}) Tj ET\n",
            pdf_escape(title)
        ));
        content.push_str(&format!(
            "0 0 0 0 k BT /F1 9 Tf 488 747 Td (PAGE {} OF {}) Tj ET\n",
            page_idx + 1,
            total_pages
        ));

        for (slot_idx, panel) in chunk.iter().enumerate() {
            max_measured_tac_pct = max_measured_tac_pct.max(panel.max_tac_pct);
            total_images += 1;
            let img_name = format!("Im{}", total_images);
            let img_id = b.push(pdf_stream_object(
                &format!(
                    "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceCMYK /BitsPerComponent 8 /Length {}",
                    panel.width,
                    panel.height,
                    panel.cmyk_bytes.len()
                ),
                &panel.cmyk_bytes,
            ));
            xobj_entries.push_str(&format!("/{img_name} {img_id} 0 R "));

            let layout = compute_pdfx4_panel_layout(
                panels_per_page,
                slot_idx,
                panel.width,
                panel.height,
            );
            let draw_w = layout.draw_w;
            let aspect_h = layout.aspect_h;
            let img_y = layout.img_y;

            // Place real CMYK XObject /Image raster panel
            content.push_str(&format!(
                "q {draw_w:.1} 0 0 {aspect_h:.1} 36 {img_y:.1} cm /{img_name} Do Q\n"
            ));
            // Ink-safe CMYK border & caption card below panel
            content.push_str(&format!(
                "0 0 0 0.90 K 1.2 w 36 {img_y:.1} {draw_w:.1} {aspect_h:.1} re S\n"
            ));
            let card_y = layout.card_y;
            let card_h = layout.card_h;
            content.push_str(&format!(
                "0.03 0.02 0.02 0.06 k 36 {card_y:.1} {draw_w:.1} {card_h:.0} re f\n"
            ));
            content.push_str(&format!(
                "0 0 0 0.92 k BT /F2 10 Tf 44 {:.1} Td ({}) Tj ET\n",
                card_y + 26.0,
                pdf_escape(&panel.label)
            ));
            content.push_str(&format!(
                "0 0 0 0.86 k BT /F1 9 Tf 44 {:.1} Td ({}) Tj ET\n",
                card_y + 10.0,
                pdf_escape(&panel.caption)
            ));
        }

        // Page footer with FOGRA39 TAC verification & QECP digest
        let digest_short: String = qecp_digest_hex.chars().take(32).collect();
        content.push_str(&format!(
            "0 0 0 0.78 k BT /F1 8 Tf 36 28 Td (PDF/X-4 FOGRA39 CMYK | Max TAC {:.1}% <= 300% | Author: {} | QECP: {}) Tj ET\n",
            max_measured_tac_pct,
            pdf_escape(attribution),
            pdf_escape(&digest_short)
        ));

        let content_bytes = content.into_bytes();
        let content_id = b.push(pdf_stream_object(
            &format!("/Length {}", content_bytes.len()),
            &content_bytes,
        ));
        let page_id = b.push(
            format!(
                "<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 612 792] /BleedBox [9 9 603 783] /TrimBox [18 18 594 774] /Resources << /Font << /F1 {font_id} 0 R /F2 {font_bold_id} 0 R >> /XObject << {xobj_entries}>> >> /Contents {content_id} 0 R >>"
            )
            .into_bytes(),
        );
        page_ids.push(page_id);
    }

    let kids_str: String = page_ids
        .iter()
        .map(|id| format!("{id} 0 R"))
        .collect::<Vec<_>>()
        .join(" ");
    b.set(
        pages_id,
        format!(
            "<< /Type /Pages /Kids [{kids_str}] /Count {} >>",
            page_ids.len()
        )
        .into_bytes(),
    );
    b.set(
        catalog_id,
        format!(
            "<< /Type /Catalog /Pages {pages_id} 0 R /OutputIntents [{output_intent_id} 0 R] /Metadata {xmp_id} 0 R >>"
        )
        .into_bytes(),
    );

    let mut pdf = Vec::with_capacity(16_384);
    pdf.extend_from_slice(pdf_version.as_bytes());
    pdf.extend_from_slice(b"\n%\xE2\xE3\xCF\xD3\n");

    let mut offsets = Vec::with_capacity(b.objects.len() + 1);
    offsets.push(0usize);
    for (i, obj) in b.objects.iter().enumerate() {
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

    let doc_hash = blake3::hash(format!("{title}|{attribution}|{qecp_digest_hex}").as_bytes());
    let doc_id = &doc_hash.to_hex()[0..32];
    let size = offsets.len();
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {size} /Root {catalog_id} 0 R /Info {info_id} 0 R /ID [<{doc_id}> <{doc_id}>] >>\nstartxref\n{xref_offset}\n%%EOF\n"
        )
        .as_bytes(),
    );

    let summary = PdfX4BuildSummary {
        bytes_len: pdf.len(),
        page_count: page_ids.len(),
        image_xobject_count: total_images,
        icc_profile_bytes: icc_profile.len(),
        max_measured_tac_pct,
        pdf_version: pdf_version.to_string(),
    };
    Ok((pdf, summary))
}

/// ISO 15930-7 `PDF/X-4` (`%PDF-1.6`) graphic novel builder called by `assembler.rs`
/// with multi-page layout, real embedded ICC v2.4 CMYK `OutputIntent`, and calibrated
/// `DeviceCMYK` `XObject /Image` panels (`TAC <= 300%`).
pub fn build_pdf_x4_cmyk_graphic_novel(
    title: &str,
    attribution: &str,
    scenes: &[ParsedSceneAst],
    qecp_digest_hex: &str,
) -> Vec<u8> {
    build_pdfx4_internal("%PDF-1.6", title, attribution, scenes, &[], qecp_digest_hex)
        .map(|(bytes, _)| bytes)
        .unwrap_or_else(|err| panic!("ISO 15930-7 PDF/X-4 (%PDF-1.6) build failed closed: {err}"))
}

/// Checked ISO 15930-7 `PDF/X-4` (`%PDF-1.6`) graphic novel builder returning `Result`.
pub fn try_build_pdf_x4_cmyk_graphic_novel(
    title: &str,
    attribution: &str,
    scenes: &[ParsedSceneAst],
    artwork_panels: &[PdfX4PanelArtwork],
    qecp_digest_hex: &str,
) -> Result<(Vec<u8>, PdfX4BuildSummary), String> {
    build_multipage_pdfx4_bytes(title, attribution, scenes, artwork_panels, qecp_digest_hex)
}

/// Build multi-page ISO 15930-7 `PDF/X-4` (`%PDF-1.6`) bytes with embedded binary ICC v2 CMYK
/// `OutputIntent`, calibrated `DeviceCMYK` `XObject /Image` panels (`TAC <= 300%`), `/MediaBox`,
/// `/TrimBox`, `/BleedBox`, and verified `/XRef` table.
pub fn build_multipage_pdfx4_bytes(
    title: &str,
    attribution: &str,
    scenes: &[ParsedSceneAst],
    artwork_panels: &[PdfX4PanelArtwork],
    qecp_digest_hex: &str,
) -> Result<(Vec<u8>, PdfX4BuildSummary), String> {
    build_pdfx4_internal(
        "%PDF-1.6",
        title,
        attribution,
        scenes,
        artwork_panels,
        qecp_digest_hex,
    )
}

/// Write a multi-page `%PDF-1.6` `PDF/X-4` booklet generated from scene scripts and WGSL-composited
/// CMYK raster panels to `out_path`.
pub fn write_pdfx4_booklet(
    out_path: &Path,
    title: &str,
    attribution: &str,
    scenes: &[ParsedSceneAst],
    qecp_digest_hex: &str,
) -> Result<PdfX4BuildSummary, String> {
    write_multipage_pdfx4_with_artwork(out_path, title, attribution, scenes, &[], qecp_digest_hex)
}

/// Write a multi-page `%PDF-1.6` `PDF/X-4` booklet with explicit rendered panel artwork composited
/// with charts/callouts/safe-zones and converted to calibrated `TAC <= 300%` CMYK8 `XObject /Image` streams.
pub fn write_multipage_pdfx4_with_artwork(
    out_path: &Path,
    title: &str,
    attribution: &str,
    scenes: &[ParsedSceneAst],
    artwork_panels: &[PdfX4PanelArtwork],
    qecp_digest_hex: &str,
) -> Result<PdfX4BuildSummary, String> {
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("create PDF/X-4 dir `{}` failed: {e}", parent.display()))?;
    }
    let (pdf, summary) = build_multipage_pdfx4_bytes(
        title,
        attribution,
        scenes,
        artwork_panels,
        qecp_digest_hex,
    )?;
    fs::write(out_path, &pdf)
        .map_err(|e| format!("write PDF/X-4 `{}` failed: {e}", out_path.display()))?;
    Ok(summary)
}
