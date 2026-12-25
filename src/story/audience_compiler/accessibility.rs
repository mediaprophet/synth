// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::story_bible::{AudiencePresetKind, FLICKS_PER_SECOND};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::analogy_types::AnalogyMapping;
use super::audience_spec::AudienceProfileSpec;
use super::caption_writers::{render_w3c_ttml2_xml, render_webvtt_captions};
use super::oklch_contrast::{build_preset_contrast_pair, OklchWcagAaaPair};
use super::profile::ScriptDirection;
use super::visual_plan::{DataVisualEncodingDirective, DataVisualEncodingPlan};
use crate::story::project::seconds_to_flicks;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimedCaptionCue {
    pub cue_id: String,
    pub concept_id: String,
    pub start_flick: u64,
    pub end_flick: u64,
    pub start_timecode: String,
    pub end_timecode: String,
    pub speaker: String,
    pub text: String,
    pub wrapped_lines: Vec<String>,
    pub direction: ScriptDirection,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioDescriptionCue {
    pub cue_id: String,
    pub concept_id: String,
    pub start_flick: u64,
    pub end_flick: u64,
    pub start_timecode: String,
    pub end_timecode: String,
    pub duration_seconds: f64,
    pub description_text: String,
    pub sidechain_duck_db: f32,
    pub duck_attack_ms: u16,
    pub duck_release_ms: u16,
    pub dialogue_gap_verified: bool,
    pub locale_bcp47: String,
    pub sanctuary_local_only: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioDescriptionTrack {
    pub schema: String,
    pub morphism_id: String,
    pub locale_bcp47: String,
    pub dialogue_to_bed_snr_db: f32,
    pub all_gaps_non_overlapping: bool,
    pub cues: Vec<AudioDescriptionCue>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SignLanguageCue {
    pub cue_id: String,
    pub concept_id: String,
    pub start_flick: u64,
    pub end_flick: u64,
    pub start_timecode: String,
    pub end_timecode: String,
    pub sign_language_bcp47: String,
    pub gloss_tokens: Vec<String>,
    pub handshape_cadence_hz: f32,
    pub max_motion_flash_hz: f32,
    pub source_text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SignLanguageAvatarSlot10d {
    pub schema: String,
    pub slot_id: String,
    pub skl2_rig_uri: String,
    pub mrp1_facs_52_enabled: bool,
    pub slot_anchor: String,
    pub viewport_rect_norm: [f64; 4],
    pub sign_language_bcp47: String,
    pub script_direction: ScriptDirection,
    pub max_motion_flash_hz: f32,
    pub cues: Vec<SignLanguageCue>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AccessibilityCompanionBundle {
    pub schema: String,
    pub preset_slug: String,
    pub locale_bcp47: String,
    pub total_duration_flicks: u64,
    pub caption_contrast_pair: OklchWcagAaaPair,
    pub captions_ttml_xml: String,
    pub captions_webvtt: String,
    pub audio_description: AudioDescriptionTrack,
    pub sign_language_slot_10d: SignLanguageAvatarSlot10d,
    pub timed_caption_cues: Vec<TimedCaptionCue>,
}

pub fn flicks_to_timecode_ms(flicks: u64) -> String {
    let half_ms_flicks = (FLICKS_PER_SECOND as u128) / 2000;
    let total_ms =
        (((flicks as u128) * 1000 + half_ms_flicks) / (FLICKS_PER_SECOND as u128)) as u64;
    let ms = total_ms % 1000;
    let total_sec = total_ms / 1000;
    let s = total_sec % 60;
    let m = (total_sec / 60) % 60;
    let h = total_sec / 3600;
    format!("{h:02}:{m:02}:{s:02}.{ms:03}")
}

fn wrap_caption_lines(text: &str, max_chars_per_line: usize) -> Vec<String> {
    let clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.is_empty() {
        return vec![String::new()];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in clean.split_whitespace() {
        let next_len = if current.is_empty() {
            word.len()
        } else {
            current.len() + 1 + word.len()
        };
        if next_len > max_chars_per_line && !current.is_empty() {
            lines.push(current);
            current = word.to_string();
        } else {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn extract_sign_gloss_tokens(text: &str) -> Vec<String> {
    let stopwords = [
        "the", "a", "an", "of", "by", "to", "in", "on", "at", "via", "for", "and", "or", "is",
        "are", "that", "this", "along",
    ];
    let mut tokens = Vec::new();
    for raw in text.split_whitespace() {
        let trimmed = raw.trim_matches(|c: char| {
            matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | '(' | ')' | '[' | ']' | '"')
        });
        if trimmed.is_empty()
            || trimmed.starts_with("http://")
            || trimmed.starts_with("https://")
            || trimmed.starts_with("urn:")
            || trimmed.starts_with('[')
        {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if stopwords.contains(&lower.as_str()) {
            continue;
        }
        tokens.push(trimmed.to_ascii_uppercase());
    }
    if tokens.is_empty() {
        tokens.push("SIGN_BEAT".to_string());
    }
    tokens
}

pub fn build_accessibility_companion_bundle(
    project_did: &str,
    title: &str,
    fps: u32,
    analogy_mapping: &AnalogyMapping,
    visual_plan: &DataVisualEncodingPlan,
    profile: &AudienceProfileSpec,
    sanctuary_tainted: bool,
) -> Result<AccessibilityCompanionBundle, String> {
    let caption_contrast = build_preset_contrast_pair(profile.preset, "captions_ui_overlay", 0)?;
    if !caption_contrast.wcag_aaa_verified {
        return Err("caption Oklch contrast failed WCAG-AAA >= 7.0:1 verification".to_string());
    }

    let visual_by_claim: BTreeMap<&str, &DataVisualEncodingDirective> = visual_plan
        .directives
        .iter()
        .map(|d| (d.claim_id.as_str(), d))
        .collect();

    let mut caption_cues = Vec::with_capacity(analogy_mapping.entries.len());
    let mut ad_cues = Vec::with_capacity(analogy_mapping.entries.len());
    let mut sign_cues = Vec::with_capacity(analogy_mapping.entries.len());

    let mut cursor_flick: u64 = 0;
    let wpm = f64::from(profile.pacing_wpm.max(60));
    let min_hold_flicks = seconds_to_flicks(profile.min_shot_hold_seconds).max(FLICKS_PER_SECOND);
    let pause_sec_base = f64::from(profile.comprehension_pause_ms.max(800)) / 1000.0;
    let gap_pad_flicks = seconds_to_flicks(0.15).max(1);

    for (idx, entry) in analogy_mapping.entries.iter().enumerate() {
        let cue_num = idx + 1;
        let word_count = entry.adapted_statement.split_whitespace().count().max(3) as f64;
        let spoken_sec = (word_count * 60.0 / wpm).max(profile.min_shot_hold_seconds);
        let spoken_flicks = seconds_to_flicks(spoken_sec).max(min_hold_flicks);

        let cap_start = cursor_flick;
        let cap_end = cap_start.saturating_add(spoken_flicks);
        let safe_vtt_text = entry.adapted_statement.replace("-->", "->");
        let wrapped = wrap_caption_lines(&safe_vtt_text, 44);

        let speaker_label = match profile.preset {
            AudiencePresetKind::EarlyChildhood => "Storyteller",
            AudiencePresetKind::PractitionerTechnician => "Technical Brief",
            _ => "Narrator",
        }
        .to_string();

        caption_cues.push(TimedCaptionCue {
            cue_id: format!("cue_{cue_num:03}"),
            concept_id: entry.concept_id.clone(),
            start_flick: cap_start,
            end_flick: cap_end,
            start_timecode: flicks_to_timecode_ms(cap_start),
            end_timecode: flicks_to_timecode_ms(cap_end),
            speaker: speaker_label,
            text: safe_vtt_text.clone(),
            wrapped_lines: wrapped,
            direction: profile.locale.script_direction,
        });

        let gloss_tokens = extract_sign_gloss_tokens(&entry.adapted_statement);
        let cadence_hz = ((wpm / 60.0) * 0.72).min(profile.max_flash_hz * 0.85) as f32;
        sign_cues.push(SignLanguageCue {
            cue_id: format!("sign_{cue_num:03}"),
            concept_id: entry.concept_id.clone(),
            start_flick: cap_start,
            end_flick: cap_end,
            start_timecode: flicks_to_timecode_ms(cap_start),
            end_timecode: flicks_to_timecode_ms(cap_end),
            sign_language_bcp47: profile.locale.sign_language_bcp47.clone(),
            gloss_tokens,
            handshape_cadence_hz: cadence_hz,
            max_motion_flash_hz: (profile.max_flash_hz as f32).min(2.9),
            source_text: safe_vtt_text,
        });

        let ad_text = if let Some(dir) = visual_by_claim.get(entry.concept_id.as_str()) {
            format!(
                "Visual plate {} ({}) displays {} in high-contrast Oklch {} on {} ({}).",
                dir.vec_shader_id,
                dir.vec_kernel_name,
                entry.domain_analogy_title,
                dir.oklch_contrast_pair.accent_srgb_hex,
                dir.oklch_contrast_pair.background_srgb_hex,
                dir.qudt_unit_iri,
            )
        } else {
            format!(
                "Scene visual hold on {}: {}.",
                entry.domain_analogy_title,
                profile.visual_abstraction.label_for_ad(),
            )
        };
        let ad_words = ad_text.split_whitespace().count().max(4) as f64;
        let ad_sec = (ad_words * 60.0 / (wpm * 1.05)).max(pause_sec_base);
        let total_gap_flicks = seconds_to_flicks(ad_sec + 0.35).max(seconds_to_flicks(1.6));
        let ad_start = cap_end.saturating_add(gap_pad_flicks);
        let ad_end = cap_end
            .saturating_add(total_gap_flicks)
            .saturating_sub(gap_pad_flicks);
        let ad_dur_s = ((ad_end.saturating_sub(ad_start)) as f64) / (FLICKS_PER_SECOND as f64);

        ad_cues.push(AudioDescriptionCue {
            cue_id: format!("ad_{cue_num:03}"),
            concept_id: entry.concept_id.clone(),
            start_flick: ad_start,
            end_flick: ad_end,
            start_timecode: flicks_to_timecode_ms(ad_start),
            end_timecode: flicks_to_timecode_ms(ad_end),
            duration_seconds: ad_dur_s,
            description_text: ad_text,
            sidechain_duck_db: -profile.dialogue_to_bed_snr_db.abs(),
            duck_attack_ms: 85,
            duck_release_ms: 240,
            dialogue_gap_verified: false,
            locale_bcp47: profile.locale.bcp47_tag.clone(),
            sanctuary_local_only: sanctuary_tainted,
        });

        cursor_flick = cap_end.saturating_add(total_gap_flicks);
    }

    for ad in &mut ad_cues {
        let overlaps_caption = caption_cues
            .iter()
            .any(|cap| ad.start_flick < cap.end_flick && ad.end_flick > cap.start_flick);
        ad.dialogue_gap_verified = !overlaps_caption && ad.end_flick > ad.start_flick;
    }
    let all_gaps_non_overlapping = ad_cues.iter().all(|c| c.dialogue_gap_verified);

    let ttml_xml = render_w3c_ttml2_xml(
        project_did,
        title,
        fps,
        profile,
        &caption_contrast,
        &caption_cues,
    );
    let webvtt = render_webvtt_captions(title, profile, &caption_contrast, &caption_cues);

    let audio_description = AudioDescriptionTrack {
        schema: "synth.story-audio-description/v1".to_string(),
        morphism_id: "hypermedia.acoustics.synthesize_ducked_audio_description_track".to_string(),
        locale_bcp47: profile.locale.bcp47_tag.clone(),
        dialogue_to_bed_snr_db: profile.dialogue_to_bed_snr_db,
        all_gaps_non_overlapping,
        cues: ad_cues,
    };

    let (slot_anchor, viewport_rect_norm) = if profile.locale.is_rtl {
        ("BottomLeft".to_string(), [0.02, 0.56, 0.22, 0.36])
    } else {
        ("BottomRight".to_string(), [0.76, 0.56, 0.22, 0.36])
    };

    let sign_language_slot_10d = SignLanguageAvatarSlot10d {
        schema: "synth.story-sign-language-slot10d/v1".to_string(),
        slot_id: format!("sign_slot_{}", profile.preset_slug),
        skl2_rig_uri: "qualia://10d/avatars/sign_interpreter_skl2_mrp1.10d".to_string(),
        mrp1_facs_52_enabled: true,
        slot_anchor,
        viewport_rect_norm,
        sign_language_bcp47: profile.locale.sign_language_bcp47.clone(),
        script_direction: profile.locale.script_direction,
        max_motion_flash_hz: (profile.max_flash_hz as f32).min(2.9),
        cues: sign_cues,
    };

    Ok(AccessibilityCompanionBundle {
        schema: "synth.story-accessibility-bundle/v1".to_string(),
        preset_slug: profile.preset_slug.clone(),
        locale_bcp47: profile.locale.bcp47_tag.clone(),
        total_duration_flicks: cursor_flick,
        caption_contrast_pair: caption_contrast,
        captions_ttml_xml: ttml_xml,
        captions_webvtt: webvtt,
        audio_description,
        sign_language_slot_10d,
        timed_caption_cues: caption_cues,
    })
}
