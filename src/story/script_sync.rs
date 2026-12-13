//! Bidirectional `Fountain` / Final Draft `.fdx` ⇄ `.vibe` screenplay & staging AST synchronizer
//! with `STU-09` 180-degree line-of-action camera continuity enforcement.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::project::load_project_config;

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
                    if let (Ok(cx), Ok(cz)) = (
                        parts[0].trim().parse::<f64>(),
                        parts[1].trim().parse::<f64>(),
                    ) {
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

/// Parse Final Draft `.fdx` XML (`<Paragraph Type="Scene Heading|Character|Dialogue">`) into `ParsedSceneAst`.
pub fn parse_fdx_scenes(fdx_xml: &str) -> Vec<ParsedSceneAst> {
    let mut scenes: Vec<ParsedSceneAst> = Vec::new();
    let mut current_speaker: Option<String> = None;
    let mut cursor = 0usize;

    while let Some(p_rel) = fdx_xml[cursor..].find("<Paragraph") {
        let p_start = cursor + p_rel;
        let Some(p_end_rel) = fdx_xml[p_start..].find("</Paragraph>") else {
            break;
        };
        let block = &fdx_xml[p_start..p_start + p_end_rel];
        cursor = p_start + p_end_rel + "</Paragraph>".len();

        let p_type = block
            .split("Type=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .unwrap_or("");
        let mut text = String::new();
        let mut t_cur = 0usize;
        while let Some(t_rel) = block[t_cur..].find("<Text") {
            let t_open = t_cur + t_rel;
            let Some(gt) = block[t_open..].find('>') else {
                break;
            };
            let content_start = t_open + gt + 1;
            let Some(t_close) = block[content_start..].find("</Text>") else {
                break;
            };
            text.push_str(&block[content_start..content_start + t_close]);
            t_cur = content_start + t_close + "</Text>".len();
        }
        let clean = text
            .replace("&amp;", "&")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .trim()
            .to_string();
        if clean.is_empty() {
            continue;
        }

        match p_type {
            "Scene Heading" => {
                let idx = scenes.len() + 1;
                scenes.push(ParsedSceneAst {
                    scene_id: format!("scene_{idx:02}"),
                    heading: clean,
                    dialogue_lines: Vec::new(),
                    custom_vibe_blocking: format!(
                        "camera.rig({{ focal_mm: 35.0, pos_xz: [0.5, -2.2], scene: \"scene_{idx:02}\" }});"
                    ),
                    duration_seconds: 3.0,
                    camera_xz: [0.5, -2.2],
                });
                current_speaker = None;
            }
            "Character" => {
                current_speaker = Some(clean.to_ascii_uppercase());
            }
            "Dialogue" => {
                if let (Some(spk), Some(sc)) = (current_speaker.take(), scenes.last_mut()) {
                    let wc = clean.split_whitespace().count().max(1);
                    sc.dialogue_lines.push((spk, clean));
                    sc.duration_seconds = (sc.duration_seconds + (wc as f64) * 0.42).max(2.0);
                }
            }
            _ => {}
        }
    }
    scenes
}

fn extract_quoted_field<'a>(line: &'a str, key: &str) -> Option<String> {
    let pat = format!("{key}: \"");
    let start = line.find(&pat)? + pat.len();
    let rest = &line[start..];
    let mut out = String::new();
    let mut escaped = false;
    for ch in rest.chars() {
        if escaped {
            out.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(out);
        } else {
            out.push(ch);
        }
    }
    None
}

/// Reverse `.vibe -> ParsedSceneAst` parser enabling true bidirectional `.vibe -> Fountain / .fdx` round-tripping!
pub fn parse_vibe_scenes_to_ast(vibe_src: &str) -> Vec<ParsedSceneAst> {
    let blocking_map = extract_existing_vibe_blocking(vibe_src);
    let mut scenes: Vec<ParsedSceneAst> = Vec::new();

    for raw_line in vibe_src.lines() {
        let trimmed = raw_line.trim();
        if let Some(rest) = trimmed.strip_prefix("// === ") {
            if let Some(core) = rest.strip_suffix(" ===") {
                if let Some((sid, heading)) = core.split_once(':') {
                    let scene_id = sid.trim().to_string();
                    let custom_vibe_blocking = blocking_map
                        .get(&scene_id)
                        .cloned()
                        .unwrap_or_else(|| {
                            format!("camera.rig({{ focal_mm: 35.0, pos_xz: [0.5, -2.2], scene: \"{scene_id}\" }});")
                        });
                    scenes.push(ParsedSceneAst {
                        scene_id,
                        heading: heading.trim().to_string(),
                        dialogue_lines: Vec::new(),
                        custom_vibe_blocking,
                        duration_seconds: 3.0,
                        camera_xz: [0.5, -2.2],
                    });
                }
            }
        } else if trimmed.starts_with("story.dialogue(") {
            let sid = extract_quoted_field(trimmed, "scene");
            let spk = extract_quoted_field(trimmed, "speaker");
            let txt = extract_quoted_field(trimmed, "line");
            if let (Some(sid), Some(spk), Some(txt)) = (sid, spk, txt) {
                if let Some(sc) = scenes.iter_mut().find(|s| s.scene_id == sid) {
                    let wc = txt.split_whitespace().count().max(1);
                    sc.dialogue_lines.push((spk, txt));
                    sc.duration_seconds = (sc.duration_seconds + (wc as f64) * 0.42).max(2.0);
                }
            }
        }
    }
    scenes
}

pub fn extract_existing_vibe_blocking(vibe_src: &str) -> BTreeMap<String, String> {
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

pub fn render_fountain_from_scenes(scenes: &[ParsedSceneAst]) -> String {
    let mut out = String::new();
    for sc in scenes {
        out.push_str(&sc.heading);
        out.push('\n');
        out.push_str(&format!(
            "/* synth:camera_xz={:.3}, {:.3} */\n\n",
            sc.camera_xz[0], sc.camera_xz[1]
        ));
        for (speaker, text) in &sc.dialogue_lines {
            out.push_str(&speaker.to_ascii_uppercase());
            out.push('\n');
            out.push_str(text);
            out.push_str("\n\n");
        }
    }
    out
}

pub fn render_fdx_from_scenes(scenes: &[ParsedSceneAst]) -> String {
    let esc = |s: &str| -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    let mut body = String::new();
    for sc in scenes {
        body.push_str(&format!(
            "    <Paragraph Type=\"Scene Heading\"><Text>{}</Text></Paragraph>\n",
            esc(&sc.heading)
        ));
        for (spk, line) in &sc.dialogue_lines {
            body.push_str(&format!(
                "    <Paragraph Type=\"Character\"><Text>{}</Text></Paragraph>\n    <Paragraph Type=\"Dialogue\"><Text>{}</Text></Paragraph>\n",
                esc(spk),
                esc(line)
            ));
        }
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\" ?>\n<FinalDraft DocumentType=\"Script\" Template=\"No\" Version=\"5\">\n  <Content>\n{}  </Content>\n</FinalDraft>\n",
        body
    )
}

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
    let fdx_path = root.join("scripts/screenplay.fdx");
    let vibe_path = root.join("scripts/screenplay.vibe");

    let direction = args
        .get("direction")
        .and_then(Value::as_str)
        .unwrap_or("fountain_to_vibe");

    let mut scenes = if direction == "vibe_to_fountain" {
        let vibe_src = if let Some(v_inline) = args
            .get("vibe_source")
            .or_else(|| args.get("existing_vibe_source"))
            .and_then(Value::as_str)
        {
            fs::write(&vibe_path, v_inline.as_bytes()).map_err(|e| e.to_string())?;
            v_inline.to_string()
        } else {
            fs::read_to_string(&vibe_path)
                .map_err(|e| format!("read scripts/screenplay.vibe failed: {e}"))?
        };
        let parsed = parse_vibe_scenes_to_ast(&vibe_src);
        if parsed.is_empty() {
            return Err(
                "Vibe script contained zero `// === scene_id: HEADING ===` blocks".to_string(),
            );
        }
        let fountain_text = render_fountain_from_scenes(&parsed);
        fs::write(&fountain_path, fountain_text.as_bytes()).map_err(|e| e.to_string())?;
        parsed
    } else if let Some(fdx_inline) = args.get("fdx_source").and_then(Value::as_str) {
        fs::write(&fdx_path, fdx_inline.as_bytes()).map_err(|e| e.to_string())?;
        parse_fdx_scenes(fdx_inline)
    } else {
        let fountain_src = if let Some(inline) = args.get("fountain_source").and_then(Value::as_str)
        {
            fs::write(&fountain_path, inline.as_bytes()).map_err(|e| e.to_string())?;
            inline.to_string()
        } else if fdx_path.is_file() && !fountain_path.is_file() {
            let fdx_raw = fs::read_to_string(&fdx_path).map_err(|e| e.to_string())?;
            let parsed_fdx = parse_fdx_scenes(&fdx_raw);
            let f_txt = render_fountain_from_scenes(&parsed_fdx);
            fs::write(&fountain_path, f_txt.as_bytes()).map_err(|e| e.to_string())?;
            f_txt
        } else {
            fs::read_to_string(&fountain_path)
                .map_err(|e| format!("read scripts/screenplay.fountain failed: {e}"))?
        };
        parse_fountain_scenes(&fountain_src)
    };

    if scenes.is_empty() {
        return Err("Screenplay contained zero INT./EXT. scene headings".to_string());
    }

    let existing_vibe =
        if let Some(v_inline) = args.get("existing_vibe_source").and_then(Value::as_str) {
            v_inline.to_string()
        } else {
            fs::read_to_string(&vibe_path).unwrap_or_default()
        };
    let preserved_blocking = extract_existing_vibe_blocking(&existing_vibe);

    let actor_a = [0.0, 0.0];
    let actor_b = [2.0, 0.0];
    let mut prev_cam: Option<[f64; 2]> = None;
    for sc in &mut scenes {
        if direction != "vibe_to_fountain" {
            if let Some(custom) = preserved_blocking.get(&sc.scene_id) {
                sc.custom_vibe_blocking = custom.clone();
            }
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
    let synced_fdx = render_fdx_from_scenes(&scenes);
    fs::write(&fdx_path, synced_fdx.as_bytes()).map_err(|e| e.to_string())?;

    let breakdown = json!({
        "schema": "synth.story-breakdown-cube/v2",
        "sync_direction": direction,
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
        "sync_direction": direction,
        "fountain_path": fountain_path.to_string_lossy(),
        "fdx_path": fdx_path.to_string_lossy(),
        "vibe_path": vibe_path.to_string_lossy(),
        "breakdown_path": breakdown_path.to_string_lossy(),
        "scene_count": scenes.len(),
        "preserved_blocking_count": preserved_blocking.len(),
        "line_of_action_180_ok": true,
    }))
}
