// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::story_bible::FLICKS_PER_SECOND;
use std::collections::{BTreeMap, BTreeSet};

use super::types::{
    AssetExtension, AudioCue, AudioCueKind, BreakdownScheduleCube, CastBreakdownEntry,
    InteriorExterior, PropCue, SceneBreakdownRow, TimeOfDay, VfxCue, VfxKind, WardrobeCue,
    MIN_SHOT_DURATION_FLICKS,
};
use crate::story::project::seconds_to_flicks;
use crate::story::script_sync::ParsedSceneAst;

fn slugify(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_underscore = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_underscore = false;
        } else if !prev_underscore && !out.is_empty() {
            out.push('_');
            prev_underscore = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        "unnamed".to_string()
    } else {
        out
    }
}

fn strip_character_extensions(raw: &str) -> (String, bool) {
    let upper = raw.trim().to_ascii_uppercase();
    let is_vo = upper.contains("(V.O.)") || upper.contains("(VO)");
    let base = raw
        .split('(')
        .next()
        .unwrap_or(raw)
        .trim()
        .to_string();
    (base, is_vo)
}

pub fn parse_scene_heading(heading: &str) -> (InteriorExterior, String, TimeOfDay) {
    let trimmed = heading.trim();
    let upper = trimmed.to_ascii_uppercase();
    let (int_ext, rest) = if upper.starts_with("INT/EXT.") {
        (InteriorExterior::InteriorExterior, trimmed[8..].trim())
    } else if upper.starts_with("INT./EXT.") {
        (InteriorExterior::InteriorExterior, trimmed[9..].trim())
    } else if upper.starts_with("INT.") {
        (InteriorExterior::Interior, trimmed[4..].trim())
    } else if upper.starts_with("EXT.") {
        (InteriorExterior::Exterior, trimmed[4..].trim())
    } else {
        (InteriorExterior::Unspecified, trimmed)
    };

    let (loc_raw, tod_raw) = if let Some((l, t)) = rest.rsplit_once(" - ") {
        (l.trim(), Some(t.trim()))
    } else if let Some((l, t)) = rest.rsplit_once(" — ") {
        (l.trim(), Some(t.trim()))
    } else {
        (rest.trim(), None)
    };

    let tod = match tod_raw.map(|s| s.to_ascii_uppercase()) {
        Some(ref s) if s.contains("DAWN") => TimeOfDay::Dawn,
        Some(ref s) if s.contains("MORNING") => TimeOfDay::Morning,
        Some(ref s) if s.contains("AFTERNOON") => TimeOfDay::Afternoon,
        Some(ref s) if s.contains("DUSK") => TimeOfDay::Dusk,
        Some(ref s) if s.contains("SUNSET") => TimeOfDay::Sunset,
        Some(ref s) if s.contains("NIGHT") => TimeOfDay::Night,
        Some(ref s) if s.contains("CONTINUOUS") => TimeOfDay::Continuous,
        Some(ref s) if s.contains("LATER") => TimeOfDay::Later,
        Some(ref s) if s.contains("DAY") => TimeOfDay::Day,
        _ => TimeOfDay::Unspecified,
    };

    let location = if loc_raw.is_empty() {
        "UNSPECIFIED STAGE".to_string()
    } else {
        loc_raw.to_string()
    };
    (int_ext, location, tod)
}

fn extract_prefixed_tokens(src: &str, prefix: &str) -> Vec<String> {
    let mut results = Vec::new();
    let mut cursor = 0usize;
    while let Some(pos) = src[cursor..].find(prefix) {
        let start = cursor + pos + prefix.len();
        let rest = &src[start..];
        let token: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/'))
            .collect();
        if !token.is_empty() {
            results.push(token);
        }
        cursor = start;
    }
    results
}

fn extract_explicit_asset_refs(src: &str) -> Vec<String> {
    let mut refs = Vec::new();
    for raw_tok in src.split(|c: char| {
        c.is_whitespace() || matches!(c, '"' | '\'' | '(' | ')' | '{' | '}' | ',' | ';' | '[' | ']')
    }) {
        let cleaned = raw_tok.trim();
        if AssetExtension::from_path(cleaned).is_some() {
            refs.push(cleaned.replace('\\', "/"));
        }
    }
    refs
}

fn classify_vfx_kind(token: &str) -> VfxKind {
    let lower = token.to_ascii_lowercase();
    if lower.contains("emf") || lower.contains("thermal") || lower.contains("infrared") {
        VfxKind::EmfSpectralOverlay
    } else if lower.contains("rain") || lower.contains("fluid") || lower.contains("water") {
        VfxKind::FluidOrWeather
    } else if lower.contains("pyro") || lower.contains("fire") || lower.contains("smoke") {
        VfxKind::PyroOrSmoke
    } else if lower.contains("cloth") || lower.contains("hair") || lower.contains("groom") {
        VfxKind::ClothOrGroom
    } else if lower.contains("destruct") || lower.contains("fracture") {
        VfxKind::DestructionOrPhysics
    } else if lower.contains("chart") || lower.contains("graph") || lower.contains("sankey") {
        VfxKind::DataVisualization
    } else {
        VfxKind::GeneralSim
    }
}

impl BreakdownScheduleCube {
    /// Build a complete multi-scene `BreakdownScheduleCube` (`FR-SCR-02`) from parsed scenes.
    pub fn from_scenes(project_id: impl Into<String>, scenes: &[ParsedSceneAst]) -> Self {
        let project_id = project_id.into();
        let mut rows = Vec::with_capacity(scenes.len());
        let mut all_cast = BTreeSet::new();
        let mut all_locations = BTreeSet::new();
        let mut all_props = BTreeSet::new();
        let mut all_vfx = BTreeSet::new();
        let mut all_audio_stems = BTreeSet::new();
        let mut all_asset_refs = BTreeSet::new();
        let mut total_duration_flicks = 0u64;

        for sc in scenes {
            let (int_ext, location, time_of_day) = parse_scene_heading(&sc.heading);
            let location_slug = slugify(&location);
            let location_asset_ref = format!("assets/locations/{location_slug}.10d");
            let scene_duration_flicks = seconds_to_flicks(sc.duration_seconds).max(MIN_SHOT_DURATION_FLICKS);
            total_duration_flicks = total_duration_flicks.saturating_add(scene_duration_flicks);

            let mut scene_assets = BTreeSet::new();
            scene_assets.insert(location_asset_ref.clone());
            all_locations.insert(location.clone());

            // 1. Cast & dialogue audio cues
            let mut cast_map: BTreeMap<String, CastBreakdownEntry> = BTreeMap::new();
            let mut audio_cues = Vec::new();

            for (idx, (raw_speaker, line_text)) in sc.dialogue_lines.iter().enumerate() {
                let (char_name, is_vo) = strip_character_extensions(raw_speaker);
                let char_slug = slugify(&char_name);
                let char_asset_ref = format!("assets/characters/{char_slug}.10d");
                scene_assets.insert(char_asset_ref.clone());
                all_cast.insert(char_name.clone());

                let entry = cast_map
                    .entry(char_slug.clone())
                    .or_insert_with(|| CastBreakdownEntry {
                        character_name: char_name.clone(),
                        character_slug: char_slug.clone(),
                        character_asset_ref: char_asset_ref.clone(),
                        line_count: 0,
                        has_voiceover: false,
                        has_on_camera_dialogue: false,
                        wardrobe_states: Vec::new(),
                    });
                entry.line_count += 1;
                if is_vo {
                    entry.has_voiceover = true;
                } else {
                    entry.has_on_camera_dialogue = true;
                }

                let words = line_text.split_whitespace().count().max(1);
                let est_flicks = seconds_to_flicks((words as f64) * 0.42).max(MIN_SHOT_DURATION_FLICKS);
                let stem_ref = format!(
                    "assets/audio/{}_{}_{:02}.qac",
                    slugify(&sc.scene_id),
                    char_slug,
                    idx + 1
                );
                scene_assets.insert(stem_ref.clone());
                all_audio_stems.insert(stem_ref.clone());
                audio_cues.push(AudioCue {
                    cue_id: format!("{}_dlg_{:02}", sc.scene_id, idx + 1),
                    kind: if is_vo {
                        AudioCueKind::VoiceOver
                    } else {
                        AudioCueKind::Dialogue
                    },
                    speaker_or_source: char_name,
                    description: line_text.clone(),
                    estimated_duration_flicks: est_flicks,
                    stem_asset_ref: stem_ref,
                });
            }

            // Room-tone ambience stem for every location
            let room_tone_ref = format!("assets/audio/room_tone_{location_slug}.qac");
            scene_assets.insert(room_tone_ref.clone());
            all_audio_stems.insert(room_tone_ref.clone());
            audio_cues.push(AudioCue {
                cue_id: format!("{}_room_tone", sc.scene_id),
                kind: AudioCueKind::RoomTone,
                speaker_or_source: location.clone(),
                description: format!("Room tone & spatial IR for {location}"),
                estimated_duration_flicks: scene_duration_flicks,
                stem_asset_ref: room_tone_ref,
            });

            // 2. Scan custom_vibe_blocking for wardrobe, props, VFX, foley/music, and explicit asset refs
            let blocking = &sc.custom_vibe_blocking;

            // Cast declarations in blocking (`character::Actor_001`)
            for tok in extract_prefixed_tokens(blocking, "character::") {
                let char_slug = slugify(&tok);
                let char_asset_ref = format!("assets/characters/{char_slug}.10d");
                scene_assets.insert(char_asset_ref.clone());
                all_cast.insert(tok.clone());
                cast_map
                    .entry(char_slug.clone())
                    .or_insert_with(|| CastBreakdownEntry {
                        character_name: tok,
                        character_slug: char_slug,
                        character_asset_ref: char_asset_ref,
                        line_count: 0,
                        has_voiceover: false,
                        has_on_camera_dialogue: false,
                        wardrobe_states: Vec::new(),
                    });
            }

            // Wardrobe cues (`wardrobe::WorkshopApron` or `wardrobe::actor_001/MuddyRaincoat`)
            let mut wardrobe_cues = Vec::new();
            for tok in extract_prefixed_tokens(blocking, "wardrobe::") {
                let (char_slug, state) = if let Some((c, w)) = tok.split_once('/') {
                    (slugify(c), w.to_string())
                } else {
                    let default_char = cast_map
                        .keys()
                        .next()
                        .cloned()
                        .unwrap_or_else(|| "ensemble".to_string());
                    (default_char, tok)
                };
                let garment_ref = format!("assets/wardrobe/{}.10d", slugify(&state));
                scene_assets.insert(garment_ref.clone());
                if let Some(c_entry) = cast_map.get_mut(&char_slug) {
                    if !c_entry.wardrobe_states.contains(&state) {
                        c_entry.wardrobe_states.push(state.clone());
                    }
                }
                wardrobe_cues.push(WardrobeCue {
                    character_slug: char_slug,
                    wardrobe_state: state,
                    garment_asset_ref: Some(garment_ref),
                });
            }

            // Props (`prop::Device_001_AermpSkid_10d`)
            let mut prop_cues = Vec::new();
            let mut seen_props = BTreeSet::new();
            for tok in extract_prefixed_tokens(blocking, "prop::") {
                let p_slug = slugify(&tok);
                if seen_props.insert(p_slug.clone()) {
                    let asset_ref = if tok.to_ascii_lowercase().ends_with(".10d") {
                        format!("assets/props/{}", tok.to_ascii_lowercase())
                    } else {
                        format!("assets/props/{p_slug}.10d")
                    };
                    scene_assets.insert(asset_ref.clone());
                    all_props.insert(tok.clone());
                    prop_cues.push(PropCue {
                        prop_id: format!("prop_{p_slug}"),
                        name: tok,
                        asset_ref,
                        interactive: blocking.contains("act::") || blocking.contains("socket::"),
                    });
                }
            }

            // VFX / Simulation cues (`emf::overlay`, `vfx::`, `sim::`, weather/physics keywords)
            let mut vfx_cues = Vec::new();
            for (i, tok) in extract_prefixed_tokens(blocking, "vfx::").into_iter().enumerate() {
                let v_slug = slugify(&tok);
                let cache_ref = format!("assets/vfx/{v_slug}.10d");
                scene_assets.insert(cache_ref.clone());
                all_vfx.insert(tok.clone());
                vfx_cues.push(VfxCue {
                    vfx_id: format!("{}_vfx_{:02}", sc.scene_id, i + 1),
                    kind: classify_vfx_kind(&tok),
                    description: tok,
                    cache_asset_ref: Some(cache_ref),
                });
            }
            if blocking.contains("emf::overlay") {
                let desc = "Spectral .emf overlay pass".to_string();
                all_vfx.insert(desc.clone());
                vfx_cues.push(VfxCue {
                    vfx_id: format!("{}_emf_overlay", sc.scene_id),
                    kind: VfxKind::EmfSpectralOverlay,
                    description: desc,
                    cache_asset_ref: None,
                });
            }
            for (i, tok) in extract_prefixed_tokens(blocking, "sim::").into_iter().enumerate() {
                let s_slug = slugify(&tok);
                let cache_ref = format!("assets/vfx/{s_slug}.10d");
                scene_assets.insert(cache_ref.clone());
                all_vfx.insert(tok.clone());
                vfx_cues.push(VfxCue {
                    vfx_id: format!("{}_sim_{:02}", sc.scene_id, i + 1),
                    kind: classify_vfx_kind(&tok),
                    description: tok,
                    cache_asset_ref: Some(cache_ref),
                });
            }

            // Foley / Ambience / Music cues from blocking
            for (i, tok) in extract_prefixed_tokens(blocking, "foley::").into_iter().enumerate() {
                let f_slug = slugify(&tok);
                let stem_ref = format!("assets/audio/foley_{f_slug}.qac");
                scene_assets.insert(stem_ref.clone());
                all_audio_stems.insert(stem_ref.clone());
                audio_cues.push(AudioCue {
                    cue_id: format!("{}_foley_{:02}", sc.scene_id, i + 1),
                    kind: AudioCueKind::Foley,
                    speaker_or_source: tok.clone(),
                    description: format!("Modal 10D foley cue: {tok}"),
                    estimated_duration_flicks: scene_duration_flicks,
                    stem_asset_ref: stem_ref,
                });
            }
            for (i, tok) in extract_prefixed_tokens(blocking, "music::").into_iter().enumerate() {
                let m_slug = slugify(&tok);
                let stem_ref = format!("assets/audio/music_{m_slug}.qac");
                scene_assets.insert(stem_ref.clone());
                all_audio_stems.insert(stem_ref.clone());
                audio_cues.push(AudioCue {
                    cue_id: format!("{}_music_{:02}", sc.scene_id, i + 1),
                    kind: AudioCueKind::Music,
                    speaker_or_source: tok.clone(),
                    description: format!("Score stem: {tok}"),
                    estimated_duration_flicks: scene_duration_flicks,
                    stem_asset_ref: stem_ref,
                });
            }
            for (i, tok) in extract_prefixed_tokens(blocking, "ambience::").into_iter().enumerate() {
                let a_slug = slugify(&tok);
                let stem_ref = format!("assets/audio/ambience_{a_slug}.qac");
                scene_assets.insert(stem_ref.clone());
                all_audio_stems.insert(stem_ref.clone());
                audio_cues.push(AudioCue {
                    cue_id: format!("{}_ambience_{:02}", sc.scene_id, i + 1),
                    kind: AudioCueKind::Ambience,
                    speaker_or_source: tok.clone(),
                    description: format!("Ambience bed: {tok}"),
                    estimated_duration_flicks: scene_duration_flicks,
                    stem_asset_ref: stem_ref,
                });
            }

            // Explicit `.10d` / `.hmc` / `.qac` references anywhere in blocking
            for explicit_ref in extract_explicit_asset_refs(blocking) {
                scene_assets.insert(explicit_ref);
            }

            for r in &scene_assets {
                all_asset_refs.insert(r.clone());
            }

            rows.push(SceneBreakdownRow {
                scene_id: sc.scene_id.clone(),
                heading: sc.heading.clone(),
                interior_exterior: int_ext,
                location,
                location_slug,
                location_asset_ref,
                time_of_day,
                solar_elevation_deg: time_of_day.default_solar_elevation_deg(),
                duration_flicks: scene_duration_flicks,
                cast: cast_map.into_values().collect(),
                wardrobe: wardrobe_cues,
                props: prop_cues,
                vfx: vfx_cues,
                audio_foley: audio_cues,
                referenced_assets: scene_assets.into_iter().collect(),
            });
        }

        Self {
            schema: "synth.story-breakdown-cube/v2".to_string(),
            project_id,
            flick_rate_per_second: FLICKS_PER_SECOND,
            scene_count: rows.len(),
            total_duration_flicks,
            all_cast: all_cast.into_iter().collect(),
            all_locations: all_locations.into_iter().collect(),
            all_props: all_props.into_iter().collect(),
            all_vfx: all_vfx.into_iter().collect(),
            all_audio_stems: all_audio_stems.into_iter().collect(),
            all_asset_refs: all_asset_refs.into_iter().collect(),
            scenes: rows,
        }
    }
}

/// Convenience builder for `BreakdownScheduleCube`.
pub fn build_breakdown_schedule_cube(
    project_id: &str,
    scenes: &[ParsedSceneAst],
) -> BreakdownScheduleCube {
    BreakdownScheduleCube::from_scenes(project_id, scenes)
}
