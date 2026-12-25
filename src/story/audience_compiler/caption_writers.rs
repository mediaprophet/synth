// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::accessibility::TimedCaptionCue;
use super::audience_spec::AudienceProfileSpec;
use super::oklch_contrast::OklchWcagAaaPair;

pub(super) fn xml_escape_text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub(super) fn render_w3c_ttml2_xml(
    project_did: &str,
    title: &str,
    fps: u32,
    profile: &AudienceProfileSpec,
    contrast: &OklchWcagAaaPair,
    cues: &[TimedCaptionCue],
) -> String {
    let dir_attr = if profile.locale.is_rtl { "rtl" } else { "ltr" };
    let text_align = if profile.locale.is_rtl { "end" } else { "center" };
    let mut xml = String::new();
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str(&format!(
        "<tt xmlns=\"http://www.w3.org/ns/ttml\" xmlns:ttp=\"http://www.w3.org/ns/ttml#parameter\" xmlns:tts=\"http://www.w3.org/ns/ttml#styling\" xmlns:ttm=\"http://www.w3.org/ns/ttml#metadata\" ttp:contentProfiles=\"http://www.w3.org/ns/ttml/profile/imsc1.1/text\" ttp:timeBase=\"media\" ttp:frameRate=\"{}\" xml:lang=\"{}\">\n",
        fps.max(1),
        xml_escape_text(&profile.locale.bcp47_tag)
    ));
    xml.push_str("  <head>\n");
    xml.push_str("    <metadata>\n");
    xml.push_str(&format!(
        "      <ttm:title>{} ({})</ttm:title>\n",
        xml_escape_text(title),
        xml_escape_text(&profile.preset_slug)
    ));
    xml.push_str(&format!(
        "      <ttm:desc>Project {}; Guardianship {}; WCAG-AAA {:.2}:1; MaxFlash {:.2} Hz</ttm:desc>\n",
        xml_escape_text(project_did),
        xml_escape_text(&profile.guardianship.age_band_rating),
        contrast.contrast_ratio,
        profile.guardianship.max_flash_hz
    ));
    xml.push_str("      <ttm:copyright>Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0</ttm:copyright>\n");
    xml.push_str("    </metadata>\n");
    xml.push_str("    <styling>\n");
    xml.push_str(&format!(
        "      <style xml:id=\"s_wcag_aaa\" tts:color=\"{}\" tts:backgroundColor=\"{}\" tts:fontFamily=\"sansSerif\" tts:fontSize=\"100%\" tts:lineHeight=\"125%\" tts:direction=\"{}\" tts:textAlign=\"{}\"/>\n",
        contrast.foreground_srgb_hex, contrast.background_srgb_hex, dir_attr, text_align
    ));
    xml.push_str(&format!(
        "      <style xml:id=\"s_accent\" tts:color=\"{}\" tts:backgroundColor=\"{}\" tts:fontWeight=\"bold\"/>\n",
        contrast.accent_srgb_hex, contrast.background_srgb_hex
    ));
    xml.push_str("    </styling>\n");
    xml.push_str("    <layout>\n");
    xml.push_str("      <region xml:id=\"r_caption\" tts:origin=\"8% 78%\" tts:extent=\"84% 16%\" tts:displayAlign=\"after\"/>\n");
    xml.push_str("    </layout>\n");
    xml.push_str("  </head>\n");
    xml.push_str(&format!(
        "  <body region=\"r_caption\" style=\"s_wcag_aaa\">\n    <div xml:id=\"div_{}\">\n",
        xml_escape_text(&profile.preset_slug)
    ));
    for cue in cues {
        let joined_lines = cue
            .wrapped_lines
            .iter()
            .map(|l| xml_escape_text(l))
            .collect::<Vec<_>>()
            .join("<br/>");
        xml.push_str(&format!(
            "      <p xml:id=\"{}\" begin=\"{}\" end=\"{}\" ttm:agent=\"{}\">{}</p>\n",
            xml_escape_text(&cue.cue_id),
            cue.start_timecode,
            cue.end_timecode,
            xml_escape_text(&cue.speaker),
            joined_lines
        ));
    }
    xml.push_str("    </div>\n  </body>\n</tt>\n");
    xml
}

pub(super) fn render_webvtt_captions(
    title: &str,
    profile: &AudienceProfileSpec,
    contrast: &OklchWcagAaaPair,
    cues: &[TimedCaptionCue],
) -> String {
    let mut vtt = String::new();
    vtt.push_str(&format!(
        "WEBVTT - {} ({})\n",
        title.replace('\n', " "),
        profile.preset_slug
    ));
    vtt.push_str(&format!("Kind: captions\nLanguage: {}\n", profile.locale.bcp47_tag));
    vtt.push_str(&format!(
        "X-Script-Direction: {}\nX-Guardianship-Age-Band: {}\n\n",
        profile.locale.script_direction.as_str(),
        profile.guardianship.age_band_rating
    ));
    vtt.push_str("STYLE\n::cue {\n");
    vtt.push_str(&format!("  color: {};\n", contrast.foreground_srgb_hex));
    vtt.push_str(&format!(
        "  background-color: {};\n",
        contrast.background_srgb_hex
    ));
    vtt.push_str(&format!(
        "  direction: {};\n",
        if profile.locale.is_rtl { "rtl" } else { "ltr" }
    ));
    vtt.push_str("}\n\n");

    let align_setting = if profile.locale.is_rtl {
        "align:end line:85%"
    } else {
        "align:center line:85%"
    };
    for cue in cues {
        vtt.push_str(&format!("{}\n", cue.cue_id));
        vtt.push_str(&format!(
            "{} --> {} {align_setting}\n",
            cue.start_timecode, cue.end_timecode
        ));
        for line in &cue.wrapped_lines {
            vtt.push_str(line);
            vtt.push('\n');
        }
        vtt.push('\n');
    }
    vtt
}
