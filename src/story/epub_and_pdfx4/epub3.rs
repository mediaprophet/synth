// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::story_bible::FLICKS_PER_SECOND;
use std::fs;
use std::path::Path;

use super::utils::{crc32_ieee, xml_escape};
use crate::story::audio_pipeline::{format_flicks_clock_hms_ms, AlignedWordSpan};
use crate::story::bible_and_script::ParsedSceneAst;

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
