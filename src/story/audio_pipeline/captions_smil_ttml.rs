// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::story_bible::FLICKS_PER_SECOND;

use super::flick_alignment::{format_flicks_clock_hms_ms, AlignedWordSpan};

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Emit W3C SMIL 3.0 Media Overlays (`<smil>`/`<seq>`/`<par>`) referencing exact aligned flick intervals.
pub fn emit_smil3_audio_overlay(
    audio_src: &str,
    text_src: &str,
    spans: &[AlignedWordSpan],
    seq_id: &str,
) -> Result<String, String> {
    if spans.is_empty() {
        return Err("cannot emit SMIL 3.0 overlay with zero aligned spans".to_string());
    }
    let clean_seq = if seq_id.trim().is_empty() {
        "seq_audio_overlay"
    } else {
        seq_id.trim()
    };
    let mut xml = String::with_capacity(256 + spans.len() * 140);
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str(
        "<smil xmlns=\"http://www.w3.org/ns/SMIL\" xmlns:epub=\"http://www.idpf.org/2007/ops\" version=\"3.0\">\n",
    );
    xml.push_str("  <body>\n");
    xml.push_str(&format!(
        "    <seq id=\"{}\" epub:textref=\"{}\">\n",
        xml_escape(clean_seq),
        xml_escape(text_src)
    ));
    let esc_audio = xml_escape(audio_src);
    let esc_text = xml_escape(text_src);
    for span in spans {
        let begin = format_flicks_clock_hms_ms(span.start_flick);
        let end = format_flicks_clock_hms_ms(span.end_flick);
        let wid = span.word_index + 1;
        xml.push_str(&format!(
            "      <par id=\"par_{wid:04}\"><text src=\"{esc_text}#word_{wid:04}\"/><audio src=\"{esc_audio}\" clipBegin=\"{begin}\" clipEnd=\"{end}\"/></par>\n"
        ));
    }
    xml.push_str("    </seq>\n  </body>\n</smil>\n");
    Ok(xml)
}

/// Emit synchronized W3C TTML 2 XML and WebVTT caption tracks from aligned word spans.
pub fn emit_ttml2_and_webvtt(
    title: &str,
    bcp47_lang: &str,
    fps: u32,
    spans: &[AlignedWordSpan],
    max_words_per_cue: usize,
) -> Result<(String, String), String> {
    if spans.is_empty() {
        return Err("cannot emit TTML 2 / WebVTT with zero aligned spans".to_string());
    }
    let cap_words = max_words_per_cue.max(1);
    let pause_split_flicks = FLICKS_PER_SECOND / 3;

    let mut groups: Vec<&[AlignedWordSpan]> = Vec::new();
    let mut g_start = 0usize;
    for i in 0..spans.len() {
        let len_now = i - g_start + 1;
        let ends_sentence = spans[i].word.ends_with('.')
            || spans[i].word.ends_with('!')
            || spans[i].word.ends_with('?');
        let pause_after = spans
            .get(i + 1)
            .is_some_and(|next| next.start_flick.saturating_sub(spans[i].end_flick) >= pause_split_flicks);
        if len_now >= cap_words || ends_sentence || pause_after || i + 1 == spans.len() {
            groups.push(&spans[g_start..=i]);
            g_start = i + 1;
        }
    }

    let safe_lang = if bcp47_lang.trim().is_empty() {
        "en"
    } else {
        bcp47_lang.trim()
    };

    let mut ttml = String::with_capacity(512 + spans.len() * 96);
    ttml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    ttml.push_str(&format!(
        "<tt xmlns=\"http://www.w3.org/ns/ttml\" xmlns:ttp=\"http://www.w3.org/ns/ttml#parameter\" xmlns:tts=\"http://www.w3.org/ns/ttml#styling\" xmlns:ttm=\"http://www.w3.org/ns/ttml#metadata\" ttp:timeBase=\"media\" ttp:frameRate=\"{}\" xml:lang=\"{}\">\n",
        fps.max(1),
        xml_escape(safe_lang)
    ));
    ttml.push_str("  <head>\n    <metadata>\n");
    ttml.push_str(&format!(
        "      <ttm:title>{}</ttm:title>\n",
        xml_escape(title)
    ));
    ttml.push_str(
        "      <ttm:copyright>Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0</ttm:copyright>\n",
    );
    ttml.push_str("    </metadata>\n    <styling>\n");
    ttml.push_str(
        "      <style xml:id=\"s_default\" tts:color=\"#FFFFFF\" tts:backgroundColor=\"#101418\" tts:fontFamily=\"sansSerif\" tts:fontSize=\"100%\" tts:textAlign=\"center\"/>\n",
    );
    ttml.push_str("    </styling>\n    <layout>\n");
    ttml.push_str(
        "      <region xml:id=\"r_bottom\" tts:origin=\"8% 78%\" tts:extent=\"84% 16%\" tts:displayAlign=\"after\"/>\n",
    );
    ttml.push_str("    </layout>\n  </head>\n");
    ttml.push_str("  <body region=\"r_bottom\" style=\"s_default\">\n    <div>\n");

    let mut vtt = String::with_capacity(256 + spans.len() * 64);
    vtt.push_str(&format!(
        "WEBVTT - {}\nKind: captions\nLanguage: {safe_lang}\n\n",
        title.replace('\n', " ")
    ));

    for (cue_idx, grp) in groups.iter().enumerate() {
        let cue_begin = format_flicks_clock_hms_ms(grp[0].start_flick);
        let cue_end = format_flicks_clock_hms_ms(grp[grp.len() - 1].end_flick);
        let cue_num = cue_idx + 1;

        ttml.push_str(&format!(
            "      <p xml:id=\"cue_{cue_num:04}\" begin=\"{cue_begin}\" end=\"{cue_end}\">"
        ));
        vtt.push_str(&format!("cue_{cue_num:04}\n{cue_begin} --> {cue_end}\n"));

        for (wi, w) in grp.iter().enumerate() {
            let wb = format_flicks_clock_hms_ms(w.start_flick);
            let we = format_flicks_clock_hms_ms(w.end_flick);
            let safe_word = w.word.replace("-->", "->");
            if wi > 0 {
                ttml.push(' ');
                vtt.push(' ');
            }
            ttml.push_str(&format!(
                "<span begin=\"{wb}\" end=\"{we}\">{}</span>",
                xml_escape(&safe_word)
            ));
            vtt.push_str(&format!("<{wb}>{safe_word}"));
        }
        ttml.push_str("</p>\n");
        vtt.push_str("\n\n");
    }

    ttml.push_str("    </div>\n  </body>\n</tt>\n");
    Ok((ttml, vtt))
}
