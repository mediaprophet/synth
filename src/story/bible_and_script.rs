use qualia_core_db::q_hash;
use qualia_core_db::story_bible::{
    audit_story_bible_zero_heap, CharacterConsentClaim, StoryBibleViolation,
    StoryProjectAuditInput, StoryViolationCode, StyleEmfClaim, FLICKS_PER_SECOND,
};
use qualia_core_db::NQuin;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::project::load_project_config;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CharacterBibleEntry {
    pub id: String,
    pub name: String,
    pub depicts_living_natural_person: bool,
    #[serde(default)]
    pub typed_as_owl_thing_or_artifact: bool,
    pub qecp_ed25519_verified: bool,
    pub qecp_ml_dsa_87_verified: bool,
    #[serde(default)]
    pub consent_revoked: bool,
    pub consent_scope_project_did: Option<String>,
    pub skl2_rig_uri: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StyleEmfBibleEntry {
    pub id: String,
    pub emf_surface_profile_uri: String,
    pub key_illuminant_kelvin: u32,
    #[serde(default)]
    pub uses_legacy_hex_color_truth: bool,
    #[serde(default = "default_true")]
    pub schema134_biophysical_valid: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LocationChronotopeEntry {
    pub id: String,
    pub name: String,
    pub latitude_deg: f64,
    pub longitude_deg: f64,
    pub room_tone_qac_uri: String,
}

pub fn manage_story_bible(args: &Value) -> Result<Value, String> {
    let dir_str = args
        .get("project_dir")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing `project_dir`".to_string())?;
    let root = Path::new(dir_str);
    let cfg = load_project_config(root)?;
    let project_hash = q_hash(&cfg.project_did);

    let characters: Vec<CharacterBibleEntry> = match args.get("characters") {
        Some(v) => serde_json::from_value(v.clone()).map_err(|e| format!("invalid `characters`: {e}"))?,
        None => Vec::new(),
    };
    let styles: Vec<StyleEmfBibleEntry> = match args.get("styles_emf") {
        Some(v) => serde_json::from_value(v.clone()).map_err(|e| format!("invalid `styles_emf`: {e}"))?,
        None => Vec::new(),
    };
    let locations: Vec<LocationChronotopeEntry> = match args.get("locations") {
        Some(v) => serde_json::from_value(v.clone()).map_err(|e| format!("invalid `locations`: {e}"))?,
        None => Vec::new(),
    };

    let char_claims: Vec<CharacterConsentClaim> = characters
        .iter()
        .map(|c| CharacterConsentClaim {
            character_did_hash: q_hash(&c.id),
            consent_scope_project_did_hash: c
                .consent_scope_project_did
                .as_deref()
                .map(q_hash)
                .unwrap_or(project_hash),
            depicts_living_natural_person: c.depicts_living_natural_person,
            typed_as_owl_thing_or_artifact: c.typed_as_owl_thing_or_artifact,
            qecp_ed25519_verified: c.qecp_ed25519_verified,
            qecp_ml_dsa_87_verified: c.qecp_ml_dsa_87_verified,
            consent_revoked: c.consent_revoked,
            _pad: [0; 3],
        })
        .collect();

    let style_claims: Vec<StyleEmfClaim> = styles
        .iter()
        .map(|s| StyleEmfClaim {
            style_did_hash: q_hash(&s.id),
            emf_profile_uri_hash: if s.emf_surface_profile_uri.trim().is_empty() {
                0
            } else {
                q_hash(&s.emf_surface_profile_uri)
            },
            key_illuminant_kelvin: s.key_illuminant_kelvin,
            uses_legacy_hex_color_truth: s.uses_legacy_hex_color_truth,
            schema134_biophysical_valid: s.schema134_biophysical_valid,
            _pad: [0; 2],
        })
        .collect();

    let input = StoryProjectAuditInput {
        project_did_hash: project_hash,
        flick_rate_per_second: FLICKS_PER_SECOND,
        active_arena_bytes: 0,
        concepts: &[],
        characters: &char_claims,
        styles: &style_claims,
        audiences: &[],
        shots: &[],
    };
    let mut violations = [StoryBibleViolation {
        code: StoryViolationCode::SentinelArenaBudgetExceeded,
        subject_did_hash: 0,
    }; 16];
    let mut quins = [NQuin::default(); 4];
    let verdict = audit_story_bible_zero_heap(&input, &mut violations, &mut quins);
    if !verdict.admitted {
        let codes: Vec<String> = violations[..verdict.violation_count.min(16)]
            .iter()
            .map(|v| format!("{:?}", v.code))
            .collect();
        return Err(format!(
            "Story Bible SHACL / QECP consent / .emf spectral validation failed closed: {}",
            codes.join(", ")
        ));
    }

    for ch in &characters {
        fs::write(
            root.join(format!("bible/characters/{}.json", ch.id)),
            serde_json::to_vec_pretty(ch).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    }
    for st in &styles {
        fs::write(
            root.join(format!("bible/styles_emf/{}.json", st.id)),
            serde_json::to_vec_pretty(st).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    }
    for loc in &locations {
        fs::write(
            root.join(format!("bible/locations/{}.json", loc.id)),
            serde_json::to_vec_pretty(loc).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    }

    Ok(json!({
        "status": "ok",
        "characters_sealed": characters.len(),
        "styles_emf_sealed": styles.len(),
        "locations_sealed": locations.len(),
        "qecp_dual_signature_gate": "verified",
        "emf_spectral_truth_gate": "verified",
    }))
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ParsedSceneAst {
    pub scene_id: String,
    pub heading: String,
    pub dialogue_lines: Vec<(String, String)>,
    pub custom_vibe_blocking: String,
    pub duration_seconds: f64,
    pub camera_xz: [f64; 2],
}

pub fn parse_fountain_scenes(fountain_src: &str) -> Vec<ParsedSceneAst> {
    let mut scenes: Vec<ParsedSceneAst> = Vec::new();
    let mut current_speaker: Option<String> = None;

    for raw_line in fountain_src.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            current_speaker = None;
            continue;
        }
        let upper = line.to_ascii_uppercase();
        if upper.starts_with("INT.") || upper.starts_with("EXT.") || upper.starts_with("INT/EXT.") {
            let idx = scenes.len() + 1;
            scenes.push(ParsedSceneAst {
                scene_id: format!("scene_{idx:02}"),
                heading: line.to_string(),
                dialogue_lines: Vec::new(),
                custom_vibe_blocking: format!(
                    "camera.rig({{ focal_mm: 35.0, pos_xz: [0.5, -2.2], scene: \"scene_{idx:02}\" }});"
                ),
                duration_seconds: 3.0,
                camera_xz: [0.5, -2.2],
            });
            current_speaker = None;
        } else if let Some(rest) = line.strip_prefix("/* synth:camera_xz=") {
            if let Some(body) = rest.strip_suffix("*/") {
                let parts: Vec<&str> = body.trim().split(',').collect();
                if parts.len() == 2 {
                    if let (Ok(cx), Ok(cz)) = (parts[0].trim().parse::<f64>(), parts[1].trim().parse::<f64>()) {
                        if let Some(sc) = scenes.last_mut() {
                            sc.camera_xz = [cx, cz];
                        }
                    }
                }
            }
        } else if line.chars().all(|c| !c.is_ascii_lowercase())
            && line.chars().any(|c| c.is_ascii_uppercase())
            && line.len() <= 40
        {
            current_speaker = Some(line.to_string());
        } else if let Some(spk) = current_speaker.take() {
            if let Some(sc) = scenes.last_mut() {
                let word_count = line.split_whitespace().count().max(1);
                sc.dialogue_lines.push((spk, line.to_string()));
                sc.duration_seconds = (sc.duration_seconds + (word_count as f64) * 0.42).max(2.0);
            }
        }
    }
    scenes
}

fn extract_existing_vibe_blocking(vibe_src: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let mut active_id: Option<String> = None;
    let mut buf = String::new();
    for line in vibe_src.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("// @synth-blocking-begin:") {
            active_id = Some(rest.trim().to_string());
            buf.clear();
        } else if trimmed.starts_with("// @synth-blocking-end") {
            if let Some(id) = active_id.take() {
                map.insert(id, buf.trim().to_string());
            }
            buf.clear();
        } else if active_id.is_some() {
            buf.push_str(line);
            buf.push('\n');
        }
    }
    map
}

pub fn render_vibe_from_scenes(scenes: &[ParsedSceneAst]) -> String {
    let mut out = String::from("// Auto-synchronized Webizen AI Synth Story Script (.vibe)\n");
    for sc in scenes {
        out.push_str(&format!("// === {}: {} ===\n", sc.scene_id, sc.heading));
        out.push_str(&format!("// @synth-blocking-begin:{}\n", sc.scene_id));
        out.push_str(&sc.custom_vibe_blocking);
        out.push('\n');
        out.push_str("// @synth-blocking-end\n");
        for (speaker, text) in &sc.dialogue_lines {
            let escaped = text.replace('"', "\\\"");
            out.push_str(&format!(
                "story.dialogue({{ scene: \"{}\", speaker: \"{}\", line: \"{}\" }});\n",
                sc.scene_id, speaker, escaped
            ));
        }
    }
    out
}

/// STU-09: 180-degree camera line-of-action continuity check across consecutive shots.
pub fn check_180_line_of_action(
    actor_a_xz: [f64; 2],
    actor_b_xz: [f64; 2],
    prev_cam_xz: [f64; 2],
    curr_cam_xz: [f64; 2],
) -> bool {
    let ax = actor_b_xz[0] - actor_a_xz[0];
    let az = actor_b_xz[1] - actor_a_xz[1];
    let cross_prev = ax * (prev_cam_xz[1] - actor_a_xz[1]) - az * (prev_cam_xz[0] - actor_a_xz[0]);
    let cross_curr = ax * (curr_cam_xz[1] - actor_a_xz[1]) - az * (curr_cam_xz[0] - actor_a_xz[0]);
    (cross_prev * cross_curr) >= 0.0
}

pub fn sync_fountain_and_vibe_script(args: &Value) -> Result<Value, String> {
    let dir_str = args
        .get("project_dir")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing `project_dir`".to_string())?;
    let root = Path::new(dir_str);
    let _cfg = load_project_config(root)?;

    let fountain_path = root.join("scripts/screenplay.fountain");
    let vibe_path = root.join("scripts/screenplay.vibe");

    let fountain_src = if let Some(inline) = args.get("fountain_source").and_then(Value::as_str) {
        fs::write(&fountain_path, inline.as_bytes()).map_err(|e| e.to_string())?;
        inline.to_string()
    } else {
        fs::read_to_string(&fountain_path)
            .map_err(|e| format!("read scripts/screenplay.fountain failed: {e}"))?
    };

    let existing_vibe = if let Some(v_inline) = args.get("existing_vibe_source").and_then(Value::as_str) {
        v_inline.to_string()
    } else {
        fs::read_to_string(&vibe_path).unwrap_or_default()
    };
    let preserved_blocking = extract_existing_vibe_blocking(&existing_vibe);

    let mut scenes = parse_fountain_scenes(&fountain_src);
    if scenes.is_empty() {
        return Err("Fountain screenplay contained zero INT./EXT. scene headings".to_string());
    }

    let actor_a = [0.0, 0.0];
    let actor_b = [2.0, 0.0];
    let mut prev_cam: Option<[f64; 2]> = None;
    for sc in &mut scenes {
        if let Some(custom) = preserved_blocking.get(&sc.scene_id) {
            sc.custom_vibe_blocking = custom.clone();
        }
        if let Some(p_cam) = prev_cam {
            if !check_180_line_of_action(actor_a, actor_b, p_cam, sc.camera_xz) {
                return Err(format!(
                    "STU-09 180-degree line-of-action violation detected entering `{}` (camera jumped across actor axis {:?} -> {:?})",
                    sc.scene_id, p_cam, sc.camera_xz
                ));
            }
        }
        prev_cam = Some(sc.camera_xz);
    }

    let synced_vibe = render_vibe_from_scenes(&scenes);
    fs::write(&vibe_path, synced_vibe.as_bytes()).map_err(|e| e.to_string())?;

    let breakdown = json!({
        "schema": "synth.story-breakdown-cube/v1",
        "scene_count": scenes.len(),
        "preserved_custom_blocking_scenes": preserved_blocking.len(),
        "scenes": scenes,
    });
    let breakdown_path = root.join("scripts/breakdown_schedule.json");
    fs::write(
        &breakdown_path,
        serde_json::to_vec_pretty(&breakdown).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    Ok(json!({
        "status": "ok",
        "fountain_path": fountain_path.to_string_lossy(),
        "vibe_path": vibe_path.to_string_lossy(),
        "breakdown_path": breakdown_path.to_string_lossy(),
        "scene_count": scenes.len(),
        "preserved_blocking_count": preserved_blocking.len(),
        "line_of_action_180_ok": true,
    }))
}
