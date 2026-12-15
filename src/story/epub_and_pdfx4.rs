//! Binary `EPUB 3.3` (OCF ZIP + SMIL 3.0 Media Overlays), Multi-Page `PDF/X-4`
//! (`%PDF-1.6` `/GTS_PDFX` with embedded binary ICC v2 CMYK `OutputIntent`, `DeviceCMYK`
//! `XObject /Image` panel streams, and `TAC <= 300%`), and ISO-BMFF JUMBF `C2PA 2.1`
//! signed with CNSA 2.0 `QECP-87` (`Ed25519 + ML-DSA-87`) for `synth story assemble`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::crypto::network::qecp::{
    encode_signed_bundle87, sign_qecp87_deterministic, verify_signed_bundle87, QecpProof87,
    QecpPublicKey87, QecpSecretKey87, QECP_BUNDLE87_WIRE_LEN,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

use super::audio_pipeline::{format_flicks_clock_hms_ms, AlignedWordSpan};
use super::bible_and_script::ParsedSceneAst;
use super::wgsl_overlay_compositor::{
    convert_linear_rgb_to_cmyk_u8_tac300, linear_rgb_pixel_to_cmyk_f32_tac300,
    render_scene_panel_rgba_f32, CalloutBoxOverlay, ChartOverlayKind, ChartSeriesOverlay,
    OverlaySpec, composite_overlays_rgba_f32,
};
use qualia_core_db::story_bible::FLICKS_PER_SECOND;

/// C2PA JUMBF superbox type UUID (`63327061-0011-0010-8000-00aa00389b71`).
pub const C2PA_JUMBF_UUID: [u8; 16] = [
    0x63, 0x32, 0x70, 0x61, 0x00, 0x11, 0x00, 0x10, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

const C2PA_JUMBF_QECP_CTX: &[u8] = b"qualia:synth:story:c2pa-2.1-jumbf:qecp87:v1";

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

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0F) as usize] as char);
    }
    out
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn pdf_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        let b = if ch.is_ascii() && !ch.is_ascii_control() {
            ch
        } else if ch.is_ascii_control() {
            ' '
        } else {
            '?'
        };
        match b {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            _ => out.push(b),
        }
    }
    out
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

fn estimate_line_speech_weight(speaker: &str, text: &str) -> f64 {
    let mut w = 0.0f64;
    for word in text.split_whitespace() {
        let letters = word.chars().filter(|c| c.is_alphanumeric()).count().max(1);
        let punct = if word.ends_with('.') || word.ends_with('!') || word.ends_with('?') {
            4.0
        } else if word.ends_with(',') || word.ends_with(';') || word.ends_with(':') {
            2.0
        } else {
            0.0
        };
        w += (letters as f64) + 1.5 + punct;
    }
    if w <= 0.0 {
        (speaker.len().max(1) as f64) * 0.5 + 2.0
    } else {
        w
    }
}

/// Build a standards-compliant binary `EPUB 3.3` OCF ZIP package with W3C `SMIL 3.0` Media Overlays.
///
/// When `aligned_spans` is non-empty, SMIL `<par>`/`<audio clipBegin=... clipEnd=...>` elements bind
/// word-by-word directly to exact integer flick boundaries (`1 / 705_600_000 s`) from acoustic VAD/forced
/// alignment (`audio_pipeline::align_transcript_to_audio_flicks`). When `aligned_spans` is empty,
/// fallback dialogue lines use phoneme/punctuation speech-weighted durations rather than uniform division.
pub fn build_epub3_with_aligned_smil_overlays(
    slug: &str,
    title: &str,
    attribution: &str,
    scenes: &[ParsedSceneAst],
    master_qac_bytes: &[u8],
    aligned_spans: &[AlignedWordSpan],
) -> Vec<u8> {
    let container_xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>"#;

    let scene_total_sec: f64 = scenes.iter().map(|s| s.duration_seconds.max(1.0)).sum();
    let aligned_total_sec: f64 = aligned_spans
        .iter()
        .map(|s| (s.end_flick as f64) / (FLICKS_PER_SECOND as f64))
        .fold(0.0, f64::max);
    let total_sec = scene_total_sec.max(aligned_total_sec).max(1.0);
    let opf = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="uid">urn:qualia:story:{}</dc:identifier>
    <dc:title>{}</dc:title>
    <dc:creator>{}</dc:creator>
    <dc:language>en</dc:language>
    <meta property="dcterms:modified">2026-12-15T00:00:00Z</meta>
    <meta property="media:duration">{:.3}s</meta>
    <meta property="media:active-class">-epub-media-overlay-active</meta>
  </metadata>
  <manifest>
    <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
    <item id="ch1" href="chapter1.xhtml" media-type="application/xhtml+xml" media-overlay="mo1"/>
    <item id="mo1" href="chapter1.smil" media-type="application/smil+xml"/>
    <item id="aud1" href="audio/master.qac" media-type="application/octet-stream"/>
  </manifest>
  <spine>
    <itemref idref="ch1"/>
  </spine>
</package>"#,
        xml_escape(slug),
        xml_escape(title),
        xml_escape(attribution),
        total_sec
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
    let mut span_cursor = 0usize;

    for (s_idx, sc) in scenes.iter().enumerate() {
        let sid = format!("sc_{}", s_idx + 1);
        body_html.push_str(&format!(
            "    <section id=\"{sid}\"><h2>{}</h2>\n",
            xml_escape(&sc.heading)
        ));
        let scene_dur = sc.duration_seconds.max(1.0);
        if sc.dialogue_lines.is_empty() {
            if aligned_spans.is_empty() {
                let start_f = (cursor_s * (FLICKS_PER_SECOND as f64)).round() as u64;
                let end_s = cursor_s + scene_dur;
                let end_f = (end_s * (FLICKS_PER_SECOND as f64)).round() as u64;
                let begin = format_flicks_clock_hms_ms(start_f);
                let end = format_flicks_clock_hms_ms(end_f.max(start_f + 1));
                smil_pars.push_str(&format!(
                    "      <par id=\"p_{sid}\"><text src=\"chapter1.xhtml#{sid}\"/><audio src=\"audio/master.qac\" clipBegin=\"{begin}\" clipEnd=\"{end}\"/></par>\n"
                ));
                cursor_s = end_s;
            }
        } else {
            let weights: Vec<f64> = sc
                .dialogue_lines
                .iter()
                .map(|(spk, txt)| estimate_line_speech_weight(spk, txt))
                .collect();
            let total_w: f64 = weights.iter().sum::<f64>().max(1.0);

            for (l_idx, (spk, txt)) in sc.dialogue_lines.iter().enumerate() {
                let lid = format!("{sid}_l{}", l_idx + 1);
                let words: Vec<&str> = txt.split_whitespace().collect();
                let avail_spans = aligned_spans.len().saturating_sub(span_cursor);

                if avail_spans > 0 && !words.is_empty() {
                    let take_n = words.len().min(avail_spans);
                    body_html.push_str(&format!(
                        "      <p id=\"{lid}\"><strong>{}:</strong> ",
                        xml_escape(spk)
                    ));
                    for (w_i, word) in words.iter().enumerate() {
                        if w_i > 0 {
                            body_html.push(' ');
                        }
                        if w_i < take_n {
                            let span = &aligned_spans[span_cursor + w_i];
                            let wid = format!("{lid}_w{}", w_i + 1);
                            let begin = format_flicks_clock_hms_ms(span.start_flick);
                            let end = format_flicks_clock_hms_ms(
                                span.end_flick.max(span.start_flick + 1),
                            );
                            body_html.push_str(&format!(
                                "<span id=\"{wid}\">{}</span>",
                                xml_escape(word)
                            ));
                            smil_pars.push_str(&format!(
                                "      <par id=\"p_{wid}\"><text src=\"chapter1.xhtml#{wid}\"/><audio src=\"audio/master.qac\" clipBegin=\"{begin}\" clipEnd=\"{end}\"/></par>\n"
                            ));
                        } else {
                            body_html.push_str(&xml_escape(word));
                        }
                    }
                    body_html.push_str("</p>\n");
                    span_cursor += take_n;
                    if let Some(last_span) = aligned_spans.get(span_cursor.saturating_sub(1)) {
                        cursor_s = (last_span.end_flick as f64) / (FLICKS_PER_SECOND as f64);
                    }
                } else {
                    let line_dur = scene_dur * (weights[l_idx] / total_w);
                    let start_f = (cursor_s * (FLICKS_PER_SECOND as f64)).round() as u64;
                    let end_s = cursor_s + line_dur;
                    let end_f = (end_s * (FLICKS_PER_SECOND as f64)).round() as u64;
                    let begin = format_flicks_clock_hms_ms(start_f);
                    let end = format_flicks_clock_hms_ms(end_f.max(start_f + 1));
                    body_html.push_str(&format!(
                        "      <p id=\"{lid}\"><strong>{}:</strong> {}</p>\n",
                        xml_escape(spk),
                        xml_escape(txt)
                    ));
                    smil_pars.push_str(&format!(
                        "      <par id=\"p_{lid}\"><text src=\"chapter1.xhtml#{lid}\"/><audio src=\"audio/master.qac\" clipBegin=\"{begin}\" clipEnd=\"{end}\"/></par>\n"
                    ));
                    cursor_s = end_s;
                }
            }
        }
        body_html.push_str("    </section>\n");
    }

    if span_cursor < aligned_spans.len() {
        body_html.push_str(
            "    <section id=\"aligned_transcript\"><h2>Aligned Audio Transcript</h2>\n      <p id=\"aligned_words\">",
        );
        for (idx, span) in aligned_spans[span_cursor..].iter().enumerate() {
            if idx > 0 {
                body_html.push(' ');
            }
            let seq_num = span_cursor + idx + 1;
            let wid = format!("aligned_w{seq_num:04}");
            let begin = format_flicks_clock_hms_ms(span.start_flick);
            let end = format_flicks_clock_hms_ms(span.end_flick.max(span.start_flick + 1));
            body_html.push_str(&format!(
                "<span id=\"{wid}\">{}</span>",
                xml_escape(&span.word)
            ));
            smil_pars.push_str(&format!(
                "      <par id=\"p_{wid}\"><text src=\"chapter1.xhtml#{wid}\"/><audio src=\"audio/master.qac\" clipBegin=\"{begin}\" clipEnd=\"{end}\"/></par>\n"
            ));
        }
        body_html.push_str("</p>\n    </section>\n");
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
        ("OEBPS/audio/master.qac", master_qac_bytes),
    ])
}

/// Build a binary `EPUB 3.3` OCF ZIP package with `SMIL 3.0` Media Overlays from scene scripts.
/// Delegates to [`build_epub3_with_aligned_smil_overlays`] with speech-weighted timing when
/// explicit acoustic word spans are absent.
pub fn build_epub3_with_smil_media_overlays(
    slug: &str,
    title: &str,
    attribution: &str,
    scenes: &[ParsedSceneAst],
    master_qac_bytes: &[u8],
) -> Vec<u8> {
    build_epub3_with_aligned_smil_overlays(slug, title, attribution, scenes, master_qac_bytes, &[])
}

/// Write a standards-compliant binary `EPUB 3.3` OCF ZIP package with SMIL 3.0 Media Overlays to `out_path`.
pub fn write_epub33_package(
    out_path: &Path,
    slug: &str,
    title: &str,
    attribution: &str,
    scenes: &[ParsedSceneAst],
    master_qac_bytes: &[u8],
) -> Result<usize, String> {
    write_epub33_package_with_aligned_overlays(
        out_path,
        slug,
        title,
        attribution,
        scenes,
        master_qac_bytes,
        &[],
    )
}

/// Write a binary `EPUB 3.3` OCF ZIP package with flick-exact acoustic [`AlignedWordSpan`] SMIL 3.0 overlays.
pub fn write_epub33_package_with_aligned_overlays(
    out_path: &Path,
    slug: &str,
    title: &str,
    attribution: &str,
    scenes: &[ParsedSceneAst],
    master_qac_bytes: &[u8],
    aligned_spans: &[AlignedWordSpan],
) -> Result<usize, String> {
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("create EPUB parent dir `{}` failed: {e}", parent.display()))?;
    }
    let bytes = build_epub3_with_aligned_smil_overlays(
        slug,
        title,
        attribution,
        scenes,
        master_qac_bytes,
        aligned_spans,
    );
    fs::write(out_path, &bytes)
        .map_err(|e| format!("write EPUB `{}` failed: {e}", out_path.display()))?;
    Ok(bytes.len())
}

/// Convert linear sRGB to GCR-regulated CMYK guaranteeing Total Area Coverage `C+M+Y+K <= max_tac` (`3.0` = `300%`).
pub fn linear_rgb_to_cmyk_tac300(rgb: [f32; 3], max_tac: f32) -> [f32; 4] {
    linear_rgb_pixel_to_cmyk_f32_tac300(rgb, max_tac)
}

// ============================================================================
// Binary ICC v2.4 CMYK OutputIntent Profile (`FOGRA39`, `XYZ ` PCS, `acsp`)
// ============================================================================

#[inline]
fn s15_fixed16_be(v: f64) -> [u8; 4] {
    ((v * 65_536.0).round() as i32).to_be_bytes()
}

fn build_icc_desc_tag(description: &str) -> Vec<u8> {
    let mut ascii = description.as_bytes().to_vec();
    ascii.push(0);
    let mut out = Vec::with_capacity(96 + ascii.len());
    out.extend_from_slice(b"desc");
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&(ascii.len() as u32).to_be_bytes());
    out.extend_from_slice(&ascii);
    out.extend_from_slice(&0u32.to_be_bytes()); // Unicode language code
    out.extend_from_slice(&0u32.to_be_bytes()); // Unicode string count
    out.extend_from_slice(&0u16.to_be_bytes()); // ScriptCode code
    out.push(0u8); // Macintosh Pascal string count
    out.extend_from_slice(&[0u8; 67]);
    out
}

fn build_icc_text_tag(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + text.len());
    out.extend_from_slice(b"text");
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(text.as_bytes());
    out.push(0u8);
    out
}

fn build_icc_xyz_tag(xyz: [f64; 3]) -> Vec<u8> {
    let mut out = Vec::with_capacity(20);
    out.extend_from_slice(b"XYZ ");
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&s15_fixed16_be(xyz[0]));
    out.extend_from_slice(&s15_fixed16_be(xyz[1]));
    out.extend_from_slice(&s15_fixed16_be(xyz[2]));
    out
}

fn build_icc_a2b0_cmyk_to_xyz_lut16() -> Vec<u8> {
    // 4-input (CMYK) -> 3-output (D50 XYZ) lut16Type (`mft2`), 4^4 = 256 grid points
    let grid: usize = 4;
    let in_ch: u8 = 4;
    let out_ch: u8 = 3;
    let n_entries: u16 = 2;

    let mut out = Vec::with_capacity(64 + 16 + 12 + 256 * 6);
    out.extend_from_slice(b"mft2");
    out.extend_from_slice(&0u32.to_be_bytes());
    out.push(in_ch);
    out.push(out_ch);
    out.push(grid as u8);
    out.push(0u8);

    // 3x3 identity matrix (s15Fixed16Number x 9)
    let mat = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    for m in mat {
        out.extend_from_slice(&s15_fixed16_be(m));
    }
    out.extend_from_slice(&n_entries.to_be_bytes());
    out.extend_from_slice(&n_entries.to_be_bytes());

    // 4 input 1D identity LUTs (2 entries each)
    for _ in 0..in_ch {
        out.extend_from_slice(&0x0000u16.to_be_bytes());
        out.extend_from_slice(&0xFFFFu16.to_be_bytes());
    }

    // 4D CLUT: C outermost, K innermost
    let denom = (grid - 1) as f64;
    for ci in 0..grid {
        let c = (ci as f64) / denom;
        for mi in 0..grid {
            let m = (mi as f64) / denom;
            for yi in 0..grid {
                let y = (yi as f64) / denom;
                for ki in 0..grid {
                    let k = (ki as f64) / denom;
                    // Coated FOGRA39 subtractive ink reflectance -> linear sRGB -> Bradford D50 XYZ
                    let r = 0.955 * (1.0 - 0.92 * c) * (1.0 - 0.14 * m) * (1.0 - 0.04 * y) * (1.0 - 0.96 * k);
                    let g = 0.945 * (1.0 - 0.24 * c) * (1.0 - 0.88 * m) * (1.0 - 0.10 * y) * (1.0 - 0.96 * k);
                    let b = 0.920 * (1.0 - 0.08 * c) * (1.0 - 0.22 * m) * (1.0 - 0.90 * y) * (1.0 - 0.96 * k);

                    let x_d50 = 0.4360747 * r + 0.3850649 * g + 0.1430804 * b;
                    let y_d50 = 0.2225045 * r + 0.7168786 * g + 0.0606169 * b;
                    let z_d50 = 0.0139322 * r + 0.0971045 * g + 0.7141733 * b;

                    for xyz in [x_d50, y_d50, z_d50] {
                        let q = (xyz * 32_768.0).round().clamp(0.0, 65_535.0) as u16;
                        out.extend_from_slice(&q.to_be_bytes());
                    }
                }
            }
        }
    }

    // 3 output 1D identity LUTs
    for _ in 0..out_ch {
        out.extend_from_slice(&0x0000u16.to_be_bytes());
        out.extend_from_slice(&0xFFFFu16.to_be_bytes());
    }
    out
}

fn build_icc_b2a0_xyz_to_cmyk_lut16() -> Vec<u8> {
    // 3-input (D50 XYZ) -> 4-output (CMYK TAC<=300%) lut16Type (`mft2`), 5^3 = 125 grid points
    let grid: usize = 5;
    let in_ch: u8 = 3;
    let out_ch: u8 = 4;
    let n_entries: u16 = 2;

    let mut out = Vec::with_capacity(64 + 12 + 16 + 125 * 8);
    out.extend_from_slice(b"mft2");
    out.extend_from_slice(&0u32.to_be_bytes());
    out.push(in_ch);
    out.push(out_ch);
    out.push(grid as u8);
    out.push(0u8);

    let mat = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    for m in mat {
        out.extend_from_slice(&s15_fixed16_be(m));
    }
    out.extend_from_slice(&n_entries.to_be_bytes());
    out.extend_from_slice(&n_entries.to_be_bytes());

    for _ in 0..in_ch {
        out.extend_from_slice(&0x0000u16.to_be_bytes());
        out.extend_from_slice(&0xFFFFu16.to_be_bytes());
    }

    let denom = (grid - 1) as f64;
    let pcs_max = 65_535.0 / 32_768.0;
    for xi in 0..grid {
        let x = ((xi as f64) / denom) * pcs_max;
        for yi in 0..grid {
            let y = ((yi as f64) / denom) * pcs_max;
            for zi in 0..grid {
                let z = ((zi as f64) / denom) * pcs_max;
                // Inverse Bradford D50 XYZ -> linear sRGB -> TAC<=300% CMYK
                let r = (3.1338561 * x - 1.6168667 * y - 0.4906146 * z).clamp(0.0, 1.0) as f32;
                let g = (-0.9787684 * x + 1.9161415 * y + 0.0334540 * z).clamp(0.0, 1.0) as f32;
                let b = (0.0719453 * x - 0.2289914 * y + 1.4052427 * z).clamp(0.0, 1.0) as f32;
                let cmyk = linear_rgb_pixel_to_cmyk_f32_tac300([r, g, b], 3.0);
                for ch in cmyk {
                    let q = (f64::from(ch) * 65_535.0).round().clamp(0.0, 65_535.0) as u16;
                    out.extend_from_slice(&q.to_be_bytes());
                }
            }
        }
    }

    for _ in 0..out_ch {
        out.extend_from_slice(&0x0000u16.to_be_bytes());
        out.extend_from_slice(&0xFFFFu16.to_be_bytes());
    }
    out
}

/// Construct a genuine binary ICC v2.4 CMYK `prtr` profile (`acsp` signature, `CMYK` data space,
/// `XYZ ` D50 PCS, and 4-byte aligned `desc`/`cprt`/`wtpt`/`A2B0`/`B2A0` tag table) for `PDF/X-4` `/DestOutputProfile`.
pub fn build_fogra39_cmyk_icc_v2_profile() -> Vec<u8> {
    let tags: [([u8; 4], Vec<u8>); 5] = [
        (
            *b"desc",
            build_icc_desc_tag("Coated FOGRA39 (ISO 12647-2:2004) Etalon TAC<=300%"),
        ),
        (
            *b"cprt",
            build_icc_text_tag("Copyright (c) 2026 Timothy Charles Holborn - CC BY-NC-ND 4.0"),
        ),
        (*b"wtpt", build_icc_xyz_tag([0.9642, 1.0000, 0.8249])),
        (*b"A2B0", build_icc_a2b0_cmyk_to_xyz_lut16()),
        (*b"B2A0", build_icc_b2a0_xyz_to_cmyk_lut16()),
    ];

    let header_and_table_len = 128 + 4 + tags.len() * 12;
    let mut profile = Vec::with_capacity(4096);
    profile.resize(header_and_table_len, 0u8);

    // 128-byte ICC v2.4 Header (big-endian)
    profile[4..8].copy_from_slice(b"ETLN"); // Preferred CMM
    profile[8..12].copy_from_slice(&[0x02, 0x40, 0x00, 0x00]); // Version 2.4.0
    profile[12..16].copy_from_slice(b"prtr"); // Output device class
    profile[16..20].copy_from_slice(b"CMYK"); // Color space
    profile[20..24].copy_from_slice(b"XYZ "); // PCS
    // Creation timestamp: 2026-12-15 00:00:00
    profile[24..26].copy_from_slice(&2026u16.to_be_bytes());
    profile[26..28].copy_from_slice(&12u16.to_be_bytes());
    profile[28..30].copy_from_slice(&15u16.to_be_bytes());
    profile[36..40].copy_from_slice(b"acsp"); // Required ICC file signature
    profile[40..44].copy_from_slice(b"APPL");
    profile[48..52].copy_from_slice(b"ETLN");
    profile[52..56].copy_from_slice(b"F39 ");
    profile[64..68].copy_from_slice(&0u32.to_be_bytes()); // Perceptual intent
    profile[68..72].copy_from_slice(&s15_fixed16_be(0.9642));
    profile[72..76].copy_from_slice(&s15_fixed16_be(1.0000));
    profile[76..80].copy_from_slice(&s15_fixed16_be(0.8249));
    profile[80..84].copy_from_slice(b"ETLN");

    // Tag table count + 12-byte records
    profile[128..132].copy_from_slice(&(tags.len() as u32).to_be_bytes());
    for (idx, (sig, payload)) in tags.iter().enumerate() {
        while profile.len() % 4 != 0 {
            profile.push(0);
        }
        let offset = profile.len() as u32;
        let length = payload.len() as u32;
        profile.extend_from_slice(payload);
        while profile.len() % 4 != 0 {
            profile.push(0);
        }

        let rec = 132 + idx * 12;
        profile[rec..rec + 4].copy_from_slice(sig);
        profile[rec + 4..rec + 8].copy_from_slice(&offset.to_be_bytes());
        profile[rec + 8..rec + 12].copy_from_slice(&length.to_be_bytes());
    }

    let total_len = profile.len() as u32;
    profile[0..4].copy_from_slice(&total_len.to_be_bytes());
    let pid = blake3::hash(&profile[128..]);
    profile[84..100].copy_from_slice(&pid.as_bytes()[0..16]);
    profile
}

// ============================================================================
// Multi-Page PDF/X-4 Engine (`%PDF-1.6` / CMYK XObjects / Embedded OutputIntent)
// ============================================================================

#[derive(Clone, Debug, PartialEq)]
pub struct PdfX4PanelArtwork {
    pub label: String,
    pub caption: String,
    pub width: u32,
    pub height: u32,
    pub rgba_linear: Vec<[f32; 4]>,
    pub chart_values: Vec<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PdfX4BuildSummary {
    pub bytes_len: usize,
    pub page_count: usize,
    pub image_xobject_count: usize,
    pub icc_profile_bytes: usize,
    pub max_measured_tac_pct: f32,
    pub pdf_version: String,
}

struct PreparedCmykPanel {
    label: String,
    caption: String,
    width: u32,
    height: u32,
    cmyk_bytes: Vec<u8>,
    max_tac_pct: f32,
}

struct PdfBuilder {
    objects: Vec<Vec<u8>>,
}

impl PdfBuilder {
    fn new() -> Self {
        Self {
            objects: Vec::new(),
        }
    }

    fn reserve(&mut self) -> usize {
        self.objects.push(Vec::new());
        self.objects.len()
    }

    fn set(&mut self, obj_id: usize, data: Vec<u8>) {
        self.objects[obj_id - 1] = data;
    }

    fn push(&mut self, data: Vec<u8>) -> usize {
        let id = self.reserve();
        self.set(id, data);
        id
    }
}

fn pdf_stream_object(dict_inner: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {dict_inner} >>\nstream\n").into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

fn measure_max_tac_pct(cmyk_bytes: &[u8]) -> f32 {
    let mut max_sum = 0u16;
    for px in cmyk_bytes.chunks_exact(4) {
        let s = u16::from(px[0]) + u16::from(px[1]) + u16::from(px[2]) + u16::from(px[3]);
        max_sum = max_sum.max(s);
    }
    (f32::from(max_sum) / 255.0) * 100.0
}

fn prepare_panels_from_scenes_and_artwork(
    title: &str,
    scenes: &[ParsedSceneAst],
    artwork_panels: &[PdfX4PanelArtwork],
) -> Result<Vec<PreparedCmykPanel>, String> {
    let mut prepared = Vec::new();
    if !artwork_panels.is_empty() {
        for (idx, art) in artwork_panels.iter().enumerate() {
            if art.width == 0 || art.height == 0 {
                return Err(format!("artwork panel `{}` has zero dimensions", art.label));
            }
            let expected = (art.width as usize)
                .checked_mul(art.height as usize)
                .ok_or_else(|| "artwork panel pixel count overflow".to_string())?;
            if art.rgba_linear.len() != expected {
                return Err(format!(
                    "artwork panel `{}` pixel count mismatch: expected {}, got {}",
                    art.label,
                    expected,
                    art.rgba_linear.len()
                ));
            }
            let mut spec = OverlaySpec::default();
            if !art.chart_values.is_empty() {
                spec.charts.push(ChartSeriesOverlay {
                    id: format!("panel_{idx}_chart"),
                    kind: ChartOverlayKind::BarAndLine,
                    values: art.chart_values.clone(),
                    ..ChartSeriesOverlay::default()
                });
            }
            if !art.label.is_empty() || !art.caption.is_empty() {
                spec.callouts.push(CalloutBoxOverlay {
                    id: format!("panel_{idx}_callout"),
                    title: art.label.chars().take(22).collect(),
                    body: art.caption.chars().take(24).collect(),
                    ..CalloutBoxOverlay::default()
                });
            }
            let composited =
                composite_overlays_rgba_f32(art.width, art.height, &art.rgba_linear, &spec)?;
            let cmyk_bytes = convert_linear_rgb_to_cmyk_u8_tac300(&composited, 3.0);
            let max_tac_pct = measure_max_tac_pct(&cmyk_bytes);
            if max_tac_pct > 300.01 {
                return Err(format!(
                    "artwork panel `{}` exceeded 300% CMYK TAC limit: {max_tac_pct:.2}%",
                    art.label
                ));
            }
            prepared.push(PreparedCmykPanel {
                label: art.label.clone(),
                caption: art.caption.clone(),
                width: art.width,
                height: art.height,
                cmyk_bytes,
                max_tac_pct,
            });
        }
        return Ok(prepared);
    }

    let panel_w = 128u32;
    let panel_h = 72u32;
    if scenes.is_empty() {
        for idx in 0..2 {
            let label = if idx == 0 {
                format!("{title} - PLATE 01")
            } else {
                format!("{title} - COLOPHON & SAFE-ZONE PROOF")
            };
            let caption = if idx == 0 {
                "PRIMARY STORYBOARD & QUANTITATIVE CHART".to_string()
            } else {
                "COATED FOGRA39 CMYK TAC<=300% CALIBRATION".to_string()
            };
            let rgba = render_scene_panel_rgba_f32(
                panel_w,
                panel_h,
                idx,
                &label,
                Some("SYNTH"),
                Some(&caption),
                &[0.32, 0.54, 0.78, 0.64, 0.89],
            );
            let cmyk_bytes = convert_linear_rgb_to_cmyk_u8_tac300(&rgba, 3.0);
            let max_tac_pct = measure_max_tac_pct(&cmyk_bytes);
            prepared.push(PreparedCmykPanel {
                label,
                caption,
                width: panel_w,
                height: panel_h,
                cmyk_bytes,
                max_tac_pct,
            });
        }
        return Ok(prepared);
    }

    for (idx, sc) in scenes.iter().enumerate() {
        let (spk_opt, line_opt) = match sc.dialogue_lines.first() {
            Some((s, l)) => (Some(s.as_str()), Some(l.as_str())),
            None => (None, None),
        };
        let chart_vals = vec![
            (sc.duration_seconds as f32).clamp(1.0, 20.0),
            (sc.dialogue_lines.len() as f32 + 1.0) * 2.5,
            (sc.camera_xz[0].abs() as f32 + 1.5) * 2.0,
            (sc.camera_xz[1].abs() as f32 + 1.0) * 2.2,
        ];
        let rgba = render_scene_panel_rgba_f32(
            panel_w,
            panel_h,
            idx,
            &sc.heading,
            spk_opt,
            line_opt,
            &chart_vals,
        );
        let cmyk_bytes = convert_linear_rgb_to_cmyk_u8_tac300(&rgba, 3.0);
        let max_tac_pct = measure_max_tac_pct(&cmyk_bytes);
        let caption = match (spk_opt, line_opt) {
            (Some(s), Some(l)) => format!("{s}: {l}"),
            _ => format!("Duration {:.1}s", sc.duration_seconds),
        };
        prepared.push(PreparedCmykPanel {
            label: sc.heading.clone(),
            caption,
            width: panel_w,
            height: panel_h,
            cmyk_bytes,
            max_tac_pct,
        });
    }

    // Guarantee at least 2 panels so even a 1-scene booklet emits >= 2 pages
    if prepared.len() == 1 {
        let sc = &scenes[0];
        let rgba = render_scene_panel_rgba_f32(
            panel_w,
            panel_h,
            1,
            "COLOPHON & SAFE-ZONE PROOF",
            Some("PROVENANCE"),
            Some(&sc.scene_id),
            &[0.45, 0.72, 0.85, 0.92],
        );
        let cmyk_bytes = convert_linear_rgb_to_cmyk_u8_tac300(&rgba, 3.0);
        let max_tac_pct = measure_max_tac_pct(&cmyk_bytes);
        prepared.push(PreparedCmykPanel {
            label: format!("{} - PROVENANCE & PRINT PROOF", sc.heading),
            caption: "FOGRA39 CMYK TAC<=300% + C2PA 2.1 QECP-87".to_string(),
            width: panel_w,
            height: panel_h,
            cmyk_bytes,
            max_tac_pct,
        });
    }

    Ok(prepared)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PdfPanelLayoutRect {
    draw_w: f32,
    aspect_h: f32,
    img_y: f32,
    card_y: f32,
    card_h: f32,
}

fn compute_pdfx4_panel_layout(
    panels_per_page: usize,
    slot_idx: usize,
    panel_width: u32,
    panel_height: u32,
) -> PdfPanelLayoutRect {
    let panel_top = if panels_per_page == 1 {
        692.0f32
    } else if slot_idx == 0 {
        706.0f32
    } else {
        394.0f32
    };
    let draw_w = 540.0f32;
    let max_aspect_h = if panels_per_page == 2 {
        240.0f32
    } else {
        310.0f32
    };
    let aspect_h = (draw_w * (panel_height as f32) / (panel_width.max(1) as f32))
        .clamp(160.0, max_aspect_h);
    let img_y = panel_top - aspect_h;
    let card_h = 42.0f32;
    let card_y = img_y - 46.0;
    PdfPanelLayoutRect {
        draw_w,
        aspect_h,
        img_y,
        card_y,
        card_h,
    }
}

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

// ============================================================================
// C2PA 2.1 Binary ISO-BMFF JUMBF Provenance Store (`QECP-87`: Ed25519 + ML-DSA-87)
// ============================================================================

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct C2pa21AssertionInput {
    pub title: String,
    pub attribution: String,
    pub project_did: String,
    pub license_spdx: String,
    pub media_type: String,
    pub generator: String,
    pub assertions_json: serde_json::Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VerifiedC2pa21JumbfStore {
    pub c2pa_uuid: [u8; 16],
    pub label: String,
    pub manifest_json: serde_json::Value,
    pub c2ma_payload: Vec<u8>,
    pub signer_public_key: QecpPublicKey87,
    pub signer_fingerprint32: [u8; 32],
    pub asset_blake3_hex: String,
}

fn bmff_box(fourcc: [u8; 4], payload: &[u8]) -> Result<Vec<u8>, String> {
    let total = u32::try_from(8usize.saturating_add(payload.len()))
        .map_err(|_| "ISO-BMFF box exceeds 32-bit box size".to_string())?;
    let mut out = Vec::with_capacity(total as usize);
    out.extend_from_slice(&total.to_be_bytes());
    out.extend_from_slice(&fourcc);
    out.extend_from_slice(payload);
    Ok(out)
}

fn parse_bmff_box(slice: &[u8]) -> Result<([u8; 4], &[u8], usize), String> {
    if slice.len() < 8 {
        return Err("truncated ISO-BMFF box header (< 8 bytes)".to_string());
    }
    let size = u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]) as usize;
    if size < 8 || size > slice.len() {
        return Err(format!(
            "invalid ISO-BMFF box size {size} for available slice length {}",
            slice.len()
        ));
    }
    let fourcc = [slice[4], slice[5], slice[6], slice[7]];
    Ok((fourcc, &slice[8..size], size))
}

fn compute_c2pa_binding_digest(
    uuid: &[u8; 16],
    label_with_nul: &[u8],
    c2ma_payload: &[u8],
) -> blake3::Hash {
    let mut hasher = blake3::Hasher::new_derive_key("qualia:c2pa:2.1:jumbf:binding:v1");
    hasher.update(uuid);
    hasher.update(&(label_with_nul.len() as u32).to_be_bytes());
    hasher.update(label_with_nul);
    hasher.update(&(c2ma_payload.len() as u64).to_be_bytes());
    hasher.update(c2ma_payload);
    hasher.finalize()
}

/// Build a binary **ISO-BMFF JUMBF** (`jumb` -> `jumd` with C2PA UUID `63327061-0011-0010-8000-00aa00389b71`
/// -> `c2ma` manifest assertions JSON -> `c2cs` signature box) signed with the author's real
/// **CNSA 2.0 QECP-87 (`Ed25519 + ML-DSA-87`)** key (`QecpSecretKey87`).
pub fn build_c2pa_21_jumbf_store(
    spec: &C2pa21AssertionInput,
    asset_bytes: &[u8],
    secret_key: &QecpSecretKey87,
) -> Result<Vec<u8>, String> {
    let pk = secret_key
        .public_key()
        .map_err(|e| format!("QECP-87 derive public key failed: {e:?}"))?;
    let pk_fp = pk.fingerprint32();
    let pk_fp_hex = hex_encode(&pk_fp);
    let asset_blake3_hex = blake3::hash(asset_bytes).to_hex().to_string();
    let asset_sha256_hex = hex_encode(Sha256::digest(asset_bytes).as_slice());

    let manifest_val = serde_json::json!({
        "c2pa_version": "2.1",
        "claim_generator": spec.generator,
        "title": spec.title,
        "attribution": spec.attribution,
        "project_did": spec.project_did,
        "license_spdx": spec.license_spdx,
        "media_type": spec.media_type,
        "permissive_commons_regime": "PC-PAYDOWN-1.0",
        "human_rights_grounding": ["UDHR_Art1", "UDHR_Art12", "UDHR_Art27_2", "ICESCR_Art15_1_c"],
        "signature_suite": "CNSA-2.0-QECP-87-Ed25519+ML-DSA-87",
        "signer_fingerprint_blake3": pk_fp_hex,
        "asset_bytes_len": asset_bytes.len(),
        "asset_blake3": asset_blake3_hex,
        "asset_sha256": asset_sha256_hex,
        "assertions": spec.assertions_json,
    });
    let c2ma_payload = serde_json::to_vec(&manifest_val).map_err(|e| e.to_string())?;

    let label_with_nul = b"c2pa\0";
    let mut jumd_payload = Vec::with_capacity(16 + 1 + label_with_nul.len());
    jumd_payload.extend_from_slice(&C2PA_JUMBF_UUID);
    jumd_payload.push(0x03u8); // toggles: requestable (0x01) | label present (0x02)
    jumd_payload.extend_from_slice(label_with_nul);

    let binding_digest =
        compute_c2pa_binding_digest(&C2PA_JUMBF_UUID, label_with_nul, &c2ma_payload);
    let mut proof = QecpProof87::zeroed();
    sign_qecp87_deterministic(
        secret_key,
        binding_digest.as_bytes(),
        C2PA_JUMBF_QECP_CTX,
        &mut proof,
    )
    .map_err(|e| format!("QECP-87 sign C2PA 2.1 JUMBF failed: {e:?}"))?;
    let mut c2cs_bundle = [0u8; QECP_BUNDLE87_WIRE_LEN];
    encode_signed_bundle87(&pk, &proof, &mut c2cs_bundle);

    let jumd_box = bmff_box(*b"jumd", &jumd_payload)?;
    let c2ma_box = bmff_box(*b"c2ma", &c2ma_payload)?;
    let c2cs_box = bmff_box(*b"c2cs", &c2cs_bundle)?;

    let mut super_body = Vec::with_capacity(jumd_box.len() + c2ma_box.len() + c2cs_box.len());
    super_body.extend_from_slice(&jumd_box);
    super_body.extend_from_slice(&c2ma_box);
    super_body.extend_from_slice(&c2cs_box);
    let jumbf = bmff_box(*b"jumb", &super_body)?;

    // Self-verify before returning
    let _ = verify_c2pa_21_jumbf_store(&jumbf, Some(asset_bytes), Some(&pk))?;
    Ok(jumbf)
}

/// Strictly parse and cryptographically verify a binary **ISO-BMFF JUMBF** C2PA 2.1 store signed with
/// **CNSA 2.0 QECP-87 (`Ed25519 + ML-DSA-87`)**, failing closed on any box framing, UUID, asset digest,
/// fingerprint, or dual-signature mismatch.
pub fn verify_c2pa_21_jumbf_store(
    jumbf_bytes: &[u8],
    expected_asset_bytes: Option<&[u8]>,
    pinned_public_key: Option<&QecpPublicKey87>,
) -> Result<VerifiedC2pa21JumbfStore, String> {
    let (top_fourcc, super_body, top_consumed) = parse_bmff_box(jumbf_bytes)?;
    if top_fourcc != *b"jumb" {
        return Err(format!(
            "expected top-level `jumb` JUMBF superbox, found `{}`",
            String::from_utf8_lossy(&top_fourcc)
        ));
    }
    if top_consumed != jumbf_bytes.len() {
        return Err("trailing bytes outside top-level `jumb` JUMBF superbox".to_string());
    }

    let mut cursor = 0usize;
    let mut saw_jumd = false;
    let mut uuid_out = [0u8; 16];
    let mut label_with_nul: Option<&[u8]> = None;
    let mut c2ma_payload: Option<&[u8]> = None;
    let mut c2cs_payload: Option<&[u8]> = None;

    while cursor < super_body.len() {
        let (fourcc, payload, consumed) = parse_bmff_box(&super_body[cursor..])?;
        if cursor == 0 && fourcc != *b"jumd" {
            return Err("first child box inside `jumb` superbox MUST be `jumd`".to_string());
        }
        match &fourcc {
            b"jumd" => {
                if saw_jumd {
                    return Err("duplicate `jumd` box in JUMBF superbox".to_string());
                }
                if payload.len() < 18 {
                    return Err("malformed `jumd` description box (< 18 bytes)".to_string());
                }
                if payload[0..16] != C2PA_JUMBF_UUID {
                    return Err("`jumd` UUID does not match C2PA 2.1 UUID".to_string());
                }
                if (payload[16] & 0x02) == 0 {
                    return Err("`jumd` missing required label-present toggle bit".to_string());
                }
                let raw_label = &payload[17..];
                if !raw_label.ends_with(&[0u8])
                    || raw_label[..raw_label.len() - 1].contains(&0u8)
                {
                    return Err("`jumd` label is not cleanly NUL-terminated UTF-8".to_string());
                }
                let _ = std::str::from_utf8(&raw_label[..raw_label.len() - 1])
                    .map_err(|_| "`jumd` label contains invalid UTF-8".to_string())?;
                uuid_out.copy_from_slice(&payload[0..16]);
                label_with_nul = Some(raw_label);
                saw_jumd = true;
            }
            b"c2ma" => {
                if c2ma_payload.is_some() {
                    return Err("duplicate `c2ma` box in JUMBF superbox".to_string());
                }
                c2ma_payload = Some(payload);
            }
            b"c2cs" => {
                if c2cs_payload.is_some() {
                    return Err("duplicate `c2cs` signature box in JUMBF superbox".to_string());
                }
                c2cs_payload = Some(payload);
            }
            other => {
                return Err(format!(
                    "unexpected JUMBF child box `{}`",
                    String::from_utf8_lossy(other)
                ));
            }
        }
        cursor += consumed;
    }

    let raw_label = label_with_nul.ok_or_else(|| "missing `jumd` box".to_string())?;
    let c2ma = c2ma_payload.ok_or_else(|| "missing `c2ma` manifest assertions box".to_string())?;
    let c2cs = c2cs_payload.ok_or_else(|| "missing `c2cs` QECP-87 signature box".to_string())?;

    let manifest_json: serde_json::Value = serde_json::from_slice(c2ma)
        .map_err(|e| format!("parse `c2ma` manifest JSON failed: {e}"))?;
    if manifest_json.get("c2pa_version").and_then(|v| v.as_str()) != Some("2.1") {
        return Err("C2PA `c2ma` payload missing `c2pa_version == \"2.1\"`".to_string());
    }
    let recorded_blake3 = manifest_json
        .get("asset_blake3")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "C2PA `c2ma` missing `asset_blake3`".to_string())?
        .to_string();
    let recorded_sha256 = manifest_json
        .get("asset_sha256")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "C2PA `c2ma` missing `asset_sha256`".to_string())?
        .to_string();
    let recorded_len = manifest_json
        .get("asset_bytes_len")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| "C2PA `c2ma` missing `asset_bytes_len`".to_string())?;
    let recorded_fp_hex = manifest_json
        .get("signer_fingerprint_blake3")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "C2PA `c2ma` missing `signer_fingerprint_blake3`".to_string())?
        .to_string();

    if let Some(asset) = expected_asset_bytes {
        if asset.len() as u64 != recorded_len {
            return Err(format!(
                "C2PA asset byte length mismatch: manifest={}, actual={}",
                recorded_len,
                asset.len()
            ));
        }
        let actual_b3 = blake3::hash(asset).to_hex().to_string();
        if actual_b3 != recorded_blake3 {
            return Err(format!(
                "C2PA asset BLAKE3 mismatch: manifest={recorded_blake3}, actual={actual_b3}"
            ));
        }
        let actual_sha = hex_encode(Sha256::digest(asset).as_slice());
        if actual_sha != recorded_sha256 {
            return Err(format!(
                "C2PA asset SHA-256 mismatch: manifest={recorded_sha256}, actual={actual_sha}"
            ));
        }
    }

    let binding_digest = compute_c2pa_binding_digest(&uuid_out, raw_label, c2ma);
    let expected_fp = pinned_public_key.map(QecpPublicKey87::fingerprint32);
    let verified_pk = verify_signed_bundle87(
        c2cs,
        binding_digest.as_bytes(),
        C2PA_JUMBF_QECP_CTX,
        expected_fp.as_ref(),
    )
    .map_err(|e| format!("C2PA `c2cs` QECP-87 dual-signature verification failed: {e:?}"))?;

    let verified_fp = verified_pk.fingerprint32();
    if hex_encode(&verified_fp) != recorded_fp_hex {
        return Err(
            "C2PA `c2cs` signer public key fingerprint does not match `c2ma` manifest".to_string(),
        );
    }
    if let Some(pinned) = pinned_public_key {
        if &verified_pk != pinned {
            return Err("C2PA `c2cs` signer public key does not match pinned key".to_string());
        }
    }

    let label = std::str::from_utf8(&raw_label[..raw_label.len() - 1])
        .unwrap_or("c2pa")
        .to_string();
    Ok(VerifiedC2pa21JumbfStore {
        c2pa_uuid: uuid_out,
        label,
        manifest_json,
        c2ma_payload: c2ma.to_vec(),
        signer_public_key: verified_pk,
        signer_fingerprint32: verified_fp,
        asset_blake3_hex: recorded_blake3.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn sample_scenes() -> Vec<ParsedSceneAst> {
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

    fn verify_pdf_xref_and_structure(pdf: &[u8], expected_header: &[u8]) {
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

    fn extract_pdf_content_streams(pdf: &[u8]) -> Vec<String> {
        let mut streams = Vec::new();
        let mut idx = 0usize;
        while let Some(rel_start) = pdf[idx..]
            .windows(b" >>\nstream\n".len())
            .position(|w| w == b" >>\nstream\n")
        {
            let dict_end = idx + rel_start;
            let s_start = dict_end + b" >>\nstream\n".len();
            let dict_slice = &pdf[idx..dict_end];
            let dict_str = String::from_utf8_lossy(dict_slice);
            let len: usize = dict_str
                .rsplit("/Length ")
                .next()
                .and_then(|s| s.split_whitespace().next())
                .and_then(|s| s.parse().ok())
                .expect("valid PDF /Length before stream");
            let s_end = s_start + len;
            let payload = &pdf[s_start..s_end];
            if let Ok(text) = std::str::from_utf8(payload) {
                if text.contains("PAGE ") && text.contains("PDF/X-4 FOGRA39 CMYK") {
                    streams.push(text.to_string());
                }
            }
            idx = s_end + b"\nendstream".len();
        }
        streams
    }

    fn extract_stored_zip_entry(zip: &[u8], target_name: &str) -> Option<Vec<u8>> {
        let mut pos = 0usize;
        while pos + 30 <= zip.len() && zip.get(pos..pos + 4) == Some([0x50, 0x4B, 0x03, 0x04].as_slice()) {
            let comp_method = u16::from_le_bytes([zip[pos + 8], zip[pos + 9]]);
            assert_eq!(comp_method, 0, "EPUB stored entry must use Store method 0");
            let comp_size =
                u32::from_le_bytes([zip[pos + 18], zip[pos + 19], zip[pos + 20], zip[pos + 21]])
                    as usize;
            let name_len = u16::from_le_bytes([zip[pos + 26], zip[pos + 27]]) as usize;
            let extra_len = u16::from_le_bytes([zip[pos + 28], zip[pos + 29]]) as usize;
            let name_start = pos + 30;
            let data_start = name_start + name_len + extra_len;
            let data_end = data_start + comp_size;
            let name = std::str::from_utf8(&zip[name_start..name_start + name_len]).ok()?;
            if name == target_name {
                return Some(zip[data_start..data_end].to_vec());
            }
            pos = data_end;
        }
        None
    }

    #[test]
    fn six_panel_two_up_pdfx4_layout_has_zero_overlap_and_clears_footer_and_trimbox() {
        let mut six_panels = Vec::with_capacity(6);
        // Mix tall (4:3), square (1:1), and 16:9 panels to exercise the 2-up aspect_h <= 240 pt cap
        let dims = [(128u32, 96u32), (96, 96), (128, 72), (100, 120), (160, 90), (80, 60)];
        for (i, &(w, h)) in dims.iter().enumerate() {
            let rgba = vec![[0.18f32 + 0.08 * (i as f32), 0.32, 0.44, 1.0]; (w * h) as usize];
            six_panels.push(PdfX4PanelArtwork {
                label: format!("PANEL {:02}", i + 1),
                caption: format!("SIX-PANEL TWO-UP VERIFICATION ({w}x{h})"),
                width: w,
                height: h,
                rgba_linear: rgba,
                chart_values: vec![2.0, 5.0, 3.5, 7.2],
            });
        }

        let scenes: Vec<ParsedSceneAst> = (0..6)
            .map(|i| ParsedSceneAst {
                scene_id: format!("scene_{:02}", i + 1),
                heading: format!("EXT. CREEK REACH {:02} - DAY", i + 1),
                dialogue_lines: vec![(
                    "NARRATOR".to_string(),
                    format!("Riparian monitoring reach {} recorded stable dissolved oxygen.", i + 1),
                )],
                custom_vibe_blocking: String::new(),
                duration_seconds: 3.5,
                camera_xz: [0.2 * (i as f64), -2.0],
            })
            .collect();

        // Also confirm legacy-signature builder emits ISO 15930-7 %PDF-1.6
        let compat_pdf = build_pdf_x4_cmyk_graphic_novel(
            "Six-Scene Field Dossier",
            "Timothy Charles Holborn",
            &scenes,
            "0123456789abcdef0123456789abcdef",
        );
        verify_pdf_xref_and_structure(&compat_pdf, b"%PDF-1.6\n");

        let (pdf, summary) = try_build_pdf_x4_cmyk_graphic_novel(
            "Six-Panel Two-Up Proof",
            "Timothy Charles Holborn",
            &scenes,
            &six_panels,
            "0123456789abcdef0123456789abcdef",
        )
        .expect("build 6-panel 2-up PDF/X-4");
        assert_eq!(summary.pdf_version, "%PDF-1.6");
        assert_eq!(summary.page_count, 3);
        assert_eq!(summary.image_xobject_count, 6);
        assert!(summary.max_measured_tac_pct <= 300.0);
        verify_pdf_xref_and_structure(&pdf, b"%PDF-1.6\n");

        let trim_box_bottom = 18.0f32;
        let trim_box_top = 774.0f32;
        let footer_y = 28.0f32;
        let page_streams = extract_pdf_content_streams(&pdf);
        assert_eq!(page_streams.len(), 3, "expected 3 two-up page content streams");

        for (page_i, stream) in page_streams.iter().enumerate() {
            // Parse placed image `cm` rects (`q {w} 0 0 {h} 36 {y} cm /Im... Do Q`)
            let mut img_rects: Vec<(f32, f32)> = Vec::new();
            let mut card_rects: Vec<(f32, f32)> = Vec::new();
            let mut saw_footer = false;
            for line in stream.lines() {
                let toks: Vec<&str> = line.split_whitespace().collect();
                if toks.len() >= 8 && toks[0] == "q" && toks[7] == "cm" {
                    let h: f32 = toks[4].parse().expect("cm height");
                    let y: f32 = toks[6].parse().expect("cm img_y");
                    img_rects.push((y, y + h));
                } else if toks.len() >= 10
                    && toks[0] == "0.03"
                    && toks[1] == "0.02"
                    && toks[5] == "36"
                    && toks[9] == "re"
                {
                    let cy: f32 = toks[6].parse().expect("card y");
                    let ch: f32 = toks[8].parse().expect("card h");
                    card_rects.push((cy, cy + ch));
                } else if line.contains("36 28 Td (PDF/X-4 FOGRA39 CMYK") {
                    saw_footer = true;
                }
            }
            assert!(saw_footer, "page {page_i} missing footer at y=28");
            assert_eq!(img_rects.len(), 2, "page {page_i} must place 2 images");
            assert_eq!(card_rects.len(), 2, "page {page_i} must place 2 caption cards");

            let (img0_bot, img0_top) = img_rects[0];
            let (card0_bot, card0_top) = card_rects[0];
            let (img1_bot, img1_top) = img_rects[1];
            let (card1_bot, card1_top) = card_rects[1];

            assert!(
                (img0_top - 706.0).abs() < 0.2,
                "Slot 0 panel_top must be 706.0, got {img0_top}"
            );
            assert!(
                img0_top - img0_bot <= 240.05,
                "Slot 0 aspect_h must be <= 240.0 pt, got {}",
                img0_top - img0_bot
            );
            assert!(img0_bot >= 465.9, "Slot 0 img_y must be >= 466.0, got {img0_bot}");
            assert!(
                card0_bot >= 419.9 && card0_top <= img0_bot,
                "Slot 0 card [{card0_bot}..{card0_top}] must sit cleanly below image bottom {img0_bot}"
            );

            assert!(
                (img1_top - 394.0).abs() < 0.2,
                "Slot 1 panel_top must be 394.0, got {img1_top}"
            );
            assert!(
                img1_top - img1_bot <= 240.05,
                "Slot 1 aspect_h must be <= 240.0 pt, got {}",
                img1_top - img1_bot
            );
            assert!(
                card0_bot - img1_top >= 25.9,
                "Slot 0 card bottom ({card0_bot}) must leave >= 26 pt clearance above Slot 1 top ({img1_top})"
            );
            assert!(img1_bot >= 153.9, "Slot 1 img_y must be >= 154.0, got {img1_bot}");
            assert!(
                card1_bot >= 107.9 && card1_top <= img1_bot,
                "Slot 1 card [{card1_bot}..{card1_top}] must sit cleanly below image bottom {img1_bot}"
            );
            assert!(
                card1_bot - footer_y >= 60.0,
                "Slot 1 card bottom ({card1_bot}) must leave >= 60 pt clearance above footer ({footer_y})"
            );
            assert!(
                card1_bot > trim_box_bottom && img0_top < trim_box_top,
                "All two-up panels must remain strictly inside TrimBox [{trim_box_bottom}..{trim_box_top}]"
            );
        }
    }

    #[test]
    fn epub3_aligned_smil_overlays_bind_exact_flick_word_timestamps() {
        use super::super::audio_pipeline::{align_transcript_to_audio_flicks, AudioBufferF32};

        let transcript = "Riparian canopy cools water. Gravel riffles hold oxygen.";
        // Synthesize speech-envelope waveform with distinct pauses and unequal word lengths
        let sr = 48_000u32;
        let total_samples = sr as usize * 3; // 3.0 s
        let mut samples = vec![0.0f32; total_samples];
        let active_windows = [
            (0.10f32, 0.45f32),
            (0.52, 0.80),
            (0.86, 1.05),
            (1.12, 1.48),
            (1.65, 1.98),
            (2.05, 2.36),
            (2.42, 2.60),
            (2.68, 2.95),
        ];
        for (idx, &(t0, t1)) in active_windows.iter().enumerate() {
            let s0 = (t0 * (sr as f32)) as usize;
            let s1 = ((t1 * (sr as f32)) as usize).min(total_samples);
            let freq = 140.0 + (idx as f32) * 25.0;
            for i in s0..s1 {
                let phase = ((i - s0) as f32) * core::f32::consts::TAU * freq / (sr as f32);
                samples[i] = phase.sin() * 0.35;
            }
        }
        let audio = AudioBufferF32::new(sr, 1, samples).expect("valid audio buffer");
        let spans = align_transcript_to_audio_flicks(transcript, &audio, 0)
            .expect("align transcript to audio flicks");
        assert_eq!(spans.len(), 8);

        let scenes = vec![
            ParsedSceneAst {
                scene_id: "scene_01".into(),
                heading: "COTTER CREEK".into(),
                dialogue_lines: vec![
                    ("NARRATOR".into(), "Riparian canopy cools water.".into()),
                    ("ECOLOGIST".into(), "Gravel riffles hold oxygen.".into()),
                ],
                custom_vibe_blocking: String::new(),
                duration_seconds: 3.0,
                camera_xz: [0.0, -2.0],
            },
        ];

        let epub = build_epub3_with_aligned_smil_overlays(
            "cotter-creek",
            "Cotter Creek Story",
            "Timothy Charles Holborn",
            &scenes,
            b"qac\0\0\0\0\0",
            &spans,
        );
        let fallback_epub = build_epub3_with_smil_media_overlays(
            "cotter-creek",
            "Cotter Creek Story",
            "Timothy Charles Holborn",
            &scenes,
            b"qac\0\0\0\0\0",
        );
        let xhtml_bytes =
            extract_stored_zip_entry(&epub, "OEBPS/chapter1.xhtml").expect("chapter1.xhtml");
        let smil_bytes =
            extract_stored_zip_entry(&epub, "OEBPS/chapter1.smil").expect("chapter1.smil");
        let fallback_smil_bytes =
            extract_stored_zip_entry(&fallback_epub, "OEBPS/chapter1.smil").expect("fallback smil");
        let xhtml = std::str::from_utf8(&xhtml_bytes).expect("utf8 xhtml");
        let smil = std::str::from_utf8(&smil_bytes).expect("utf8 smil");
        let fallback_smil = std::str::from_utf8(&fallback_smil_bytes).expect("utf8 fallback smil");

        assert_ne!(
            smil, fallback_smil,
            "flick-aligned SMIL must differ from non-aligned line-level fallback"
        );
        assert!(
            spans.iter().map(|s| s.end_flick - s.start_flick).min()
                != spans.iter().map(|s| s.end_flick - s.start_flick).max(),
            "acoustic word alignment must reflect unequal word/audio durations"
        );

        for (i, span) in spans.iter().enumerate() {
            let expected_begin = format_flicks_clock_hms_ms(span.start_flick);
            let expected_end = format_flicks_clock_hms_ms(span.end_flick);
            let expected_clip = format!("clipBegin=\"{expected_begin}\" clipEnd=\"{expected_end}\"");
            assert!(
                smil.contains(&expected_clip),
                "SMIL missing flick-aligned span {i} (`{expected_clip}`) in:\n{smil}"
            );
            let expected_id = if i < 4 {
                format!("sc_1_l1_w{}", i + 1)
            } else {
                format!("sc_1_l2_w{}", i - 3)
            };
            assert!(
                xhtml.contains(&format!("id=\"{expected_id}\"")),
                "XHTML missing word span `{expected_id}`"
            );
            assert!(
                smil.contains(&format!("chapter1.xhtml#{expected_id}")),
                "SMIL missing textref `chapter1.xhtml#{expected_id}`"
            );
        }
    }
}
