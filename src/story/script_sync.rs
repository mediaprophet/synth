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

fn sanitize_vibe_ident(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() || out.as_bytes()[0].is_ascii_digit() {
        out.insert(0, '_');
    }
    out
}

pub fn default_scene_blocking_vibe(scene_id: &str, seq: usize, camera_xz: [f64; 2]) -> String {
    let ident = sanitize_vibe_ident(scene_id);
    let seq_num = seq.max(1);
    format!(
        "let blocking_{ident} = capability.invoke(\"hypermedia.chronicle.sync_spatial_motors\", {{ motors: [{{ entity_id: {seq_num}, position: [{:.3}, 1.600, {:.3}], rotation: [0.0, 0.0, 0.0, 1.0], sequence: {seq_num} }}] }});",
        camera_xz[0], camera_xz[1]
    )
}

fn encode_uri_segment(raw: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(raw.len());
    for &b in raw.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

fn decode_uri_segment(encoded: &str) -> String {
    let bytes = encoded.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push(((h << 4) | l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn extract_camera_xz_from_blocking(blocking: &str) -> Option<[f64; 2]> {
    if let Some(pos_idx) = blocking.find("position: [") {
        let rest = &blocking[pos_idx + "position: [".len()..];
        if let Some(end) = rest.find(']') {
            let nums: Vec<f64> = rest[..end]
                .split(',')
                .filter_map(|p| p.trim().parse::<f64>().ok())
                .collect();
            if nums.len() == 3 {
                return Some([nums[0], nums[2]]);
            }
        }
    }
    if let Some(xz_idx) = blocking.find("pos_xz: [") {
        let rest = &blocking[xz_idx + "pos_xz: [".len()..];
        if let Some(end) = rest.find(']') {
            let nums: Vec<f64> = rest[..end]
                .split(',')
                .filter_map(|p| p.trim().parse::<f64>().ok())
                .collect();
            if nums.len() == 2 {
                return Some([nums[0], nums[1]]);
            }
        }
    }
    None
}

fn escape_vibe_string(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            _ => out.push(ch),
        }
    }
    out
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
            let scene_id = format!("scene_{idx:02}");
            let cam = [0.5, -2.2];
            scenes.push(ParsedSceneAst {
                custom_vibe_blocking: default_scene_blocking_vibe(&scene_id, idx, cam),
                scene_id,
                heading: line.to_string(),
                dialogue_lines: Vec::new(),
                duration_seconds: 3.0,
                camera_xz: cam,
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
                        let idx = scenes.len();
                        if let Some(sc) = scenes.last_mut() {
                            sc.camera_xz = [cx, cz];
                            sc.custom_vibe_blocking =
                                default_scene_blocking_vibe(&sc.scene_id, idx, [cx, cz]);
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
                let scene_id = format!("scene_{idx:02}");
                let cam = [0.5, -2.2];
                scenes.push(ParsedSceneAst {
                    custom_vibe_blocking: default_scene_blocking_vibe(&scene_id, idx, cam),
                    scene_id,
                    heading: clean,
                    dialogue_lines: Vec::new(),
                    duration_seconds: 3.0,
                    camera_xz: cam,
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

/// Reverse `.vibe -> ParsedSceneAst` parser enabling true bidirectional `.vibe -> Fountain / .fdx` round-tripping
/// for both executable `capability.invoke("hypermedia.chronicle...."/"hypermedia.discourse....", ...)` scripts
/// and legacy `camera.rig(...)` / `story.dialogue(...)` scripts.
pub fn parse_vibe_scenes_to_ast(vibe_src: &str) -> Vec<ParsedSceneAst> {
    let blocking_map = extract_existing_vibe_blocking(vibe_src);
    let mut scenes: Vec<ParsedSceneAst> = Vec::new();

    for raw_line in vibe_src.lines() {
        let trimmed = raw_line.trim();
        if let Some(rest) = trimmed.strip_prefix("// === ") {
            if let Some(core) = rest.strip_suffix(" ===") {
                if let Some((sid, heading)) = core.split_once(':') {
                    let scene_id = sid.trim().to_string();
                    let next_idx = scenes.len() + 1;
                    let custom_vibe_blocking = blocking_map
                        .get(&scene_id)
                        .cloned()
                        .unwrap_or_else(|| {
                            default_scene_blocking_vibe(&scene_id, next_idx, [0.5, -2.2])
                        });
                    let camera_xz = extract_camera_xz_from_blocking(&custom_vibe_blocking)
                        .unwrap_or([0.5, -2.2]);
                    scenes.push(ParsedSceneAst {
                        scene_id,
                        heading: heading.trim().to_string(),
                        dialogue_lines: Vec::new(),
                        custom_vibe_blocking,
                        duration_seconds: 3.0,
                        camera_xz,
                    });
                }
            }
        } else if trimmed.contains("\"hypermedia.discourse.encode_wcts_cborld\"") {
            let iri = extract_quoted_field(trimmed, "subject_iri");
            let txt = extract_quoted_field(trimmed, "label");
            if let (Some(iri), Some(txt)) = (iri, txt) {
                if let Some(rest) = iri.strip_prefix("https://ns.civics.au/story/dialogue/") {
                    if let Some((sid, enc_spk)) = rest.split_once('/') {
                        let spk = decode_uri_segment(enc_spk);
                        if let Some(sc) = scenes.iter_mut().find(|s| s.scene_id == sid) {
                            let wc = txt.split_whitespace().count().max(1);
                            sc.dialogue_lines.push((spk, txt));
                            sc.duration_seconds =
                                (sc.duration_seconds + (wc as f64) * 0.42).max(2.0);
                        }
                    }
                }
            }
        } else if trimmed.contains("story.dialogue(")
            || (trimmed.contains("capability.invoke(")
                && trimmed.contains("speaker:")
                && trimmed.contains("line:"))
        {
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
    out.push_str("requires [capability(\"capability.invoke\")];\n");
    let mut has_legacy_blocking = false;
    for sc in scenes {
        if sc.custom_vibe_blocking.contains("camera.rig(")
            || sc.custom_vibe_blocking.contains("story.dialogue(")
        {
            has_legacy_blocking = true;
        }
        let sc_ident = sanitize_vibe_ident(&sc.scene_id);
        out.push_str(&format!("// === {}: {} ===\n", sc.scene_id, sc.heading));
        out.push_str(&format!("// @synth-blocking-begin:{}\n", sc.scene_id));
        out.push_str(&sc.custom_vibe_blocking);
        out.push('\n');
        out.push_str("// @synth-blocking-end\n");
        for (idx, (speaker, text)) in sc.dialogue_lines.iter().enumerate() {
            let enc_speaker = encode_uri_segment(speaker);
            let escaped = escape_vibe_string(text);
            let line_no = idx + 1;
            out.push_str(&format!(
                "let dialogue_{sc_ident}_{line_no:02} = capability.invoke(\"hypermedia.discourse.encode_wcts_cborld\", {{ subject_iri: \"https://ns.civics.au/story/dialogue/{}/{enc_speaker}\", label: \"{escaped}\" }});\n",
                sc.scene_id
            ));
        }
    }
    if !scenes.is_empty() && !has_legacy_blocking {
        let labels = scenes
            .iter()
            .map(|s| format!("\"{}\"", escape_vibe_string(&s.scene_id)))
            .collect::<Vec<_>>()
            .join(", ");
        let durations = scenes
            .iter()
            .map(|s| format!("{:.3}", s.duration_seconds.max(0.1)))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!(
            "let screenplay_breakdown_svg = capability.invoke(\"hypermedia.discourse.render_chart_svg\", {{ chart_type: \"bar\", title: \"Screenplay Scene Duration Breakdown\", width: 480, height: 320, labels: [{labels}], series: [{{ name: \"DurationSeconds\", values: [{durations}], color: \"#0ea5e9\" }}] }});\n"
        ));
        out.push_str(
            "let asset = { files: [{ key: \"screenplay-breakdown.svg\", resource: screenplay_breakdown_svg }] };\n",
        );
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::production::{ProducerRegistry, ProductionLimits};
    use std::sync::atomic::AtomicBool;

    #[test]
    fn fountain_and_fdx_emit_executable_vibe_for_production_session_and_roundtrip_ast() {
        let fountain = "\
EXT. COTTER RIVER BANK - DAY
/* synth:camera_xz=0.750, -2.400 */

DR. ADA (O.S.)
Riparian casuarina shade cools the alpine riffle.

INT. FIELD STUDIO HUT - DUSK
/* synth:camera_xz=0.450, -1.900 */

NARRATOR
Community monitors verify dissolved oxygen and flow.
";
        let scenes = parse_fountain_scenes(fountain);
        assert_eq!(scenes.len(), 2);
        assert_eq!(scenes[0].camera_xz, [0.75, -2.4]);
        assert_eq!(scenes[1].camera_xz, [0.45, -1.9]);

        let vibe_src = render_vibe_from_scenes(&scenes);
        assert!(vibe_src.contains("requires [capability(\"capability.invoke\")];"));
        assert!(vibe_src.contains("capability.invoke(\"hypermedia.chronicle.sync_spatial_motors\""));
        assert!(vibe_src.contains("capability.invoke(\"hypermedia.discourse.encode_wcts_cborld\""));

        // Execute directly on ProductionSession!
        let registry = ProducerRegistry::with_builtins();
        let cancel = AtomicBool::new(false);
        let mut session = registry
            .session("files", Vec::new(), ProductionLimits::default())
            .expect("files session");
        let candidate = session
            .submit(&vibe_src, &cancel)
            .expect("emitted story .vibe must execute cleanly on ProductionSession")
            .expect("emitted story .vibe must bind asset candidate");
        assert!(
            candidate
                .outputs()
                .iter()
                .any(|r| r.key == "screenplay-breakdown.svg"),
            "executed story .vibe must emit screenplay-breakdown.svg"
        );

        // Roundtrip .vibe -> ParsedSceneAst -> .fdx -> ParsedSceneAst -> .vibe
        let roundtripped = parse_vibe_scenes_to_ast(&vibe_src);
        assert_eq!(roundtripped.len(), 2);
        assert_eq!(roundtripped[0].heading, "EXT. COTTER RIVER BANK - DAY");
        assert_eq!(roundtripped[0].camera_xz, [0.75, -2.4]);
        assert_eq!(
            roundtripped[0].dialogue_lines,
            vec![(
                "DR. ADA (O.S.)".to_string(),
                "Riparian casuarina shade cools the alpine riffle.".to_string()
            )]
        );
        assert_eq!(
            roundtripped[1].dialogue_lines,
            vec![(
                "NARRATOR".to_string(),
                "Community monitors verify dissolved oxygen and flow.".to_string()
            )]
        );

        let fdx = render_fdx_from_scenes(&roundtripped);
        let from_fdx = parse_fdx_scenes(&fdx);
        assert_eq!(from_fdx.len(), 2);
        let fdx_vibe = render_vibe_from_scenes(&from_fdx);
        let mut session_fdx = registry
            .session("files", Vec::new(), ProductionLimits::default())
            .unwrap();
        assert!(session_fdx.submit(&fdx_vibe, &cancel).unwrap().is_some());
    }

    #[test]
    fn parse_vibe_scenes_preserves_legacy_camera_rig_and_story_dialogue_compat() {
        let legacy_vibe = "\
// Auto-synchronized Webizen AI Synth Story Script (.vibe)
// === scene_01: EXT. CREEK BANK - DAY ===
// @synth-blocking-begin:scene_01
camera.rig({ focal_mm: 35.0, pos_xz: [-0.65, -2.10], scene: \"scene_01\" });
// @synth-blocking-end
story.dialogue({ scene: \"scene_01\", speaker: \"NARRATOR\", line: \"Legacy screenplay line.\" });
";
        let parsed = parse_vibe_scenes_to_ast(legacy_vibe);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].scene_id, "scene_01");
        assert_eq!(parsed[0].heading, "EXT. CREEK BANK - DAY");
        assert_eq!(parsed[0].camera_xz, [-0.65, -2.10]);
        assert_eq!(
            parsed[0].dialogue_lines,
            vec![("NARRATOR".to_string(), "Legacy screenplay line.".to_string())]
        );
    }
}
