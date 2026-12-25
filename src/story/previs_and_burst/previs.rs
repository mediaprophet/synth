// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::story::bible_and_script::ParsedSceneAst;
use crate::story::breakdown_cube::{compile_shot_list_from_scenes, ShotListEntry};
use crate::story::ingest_and_audience::CausalConceptDagDocument;
use crate::story::previs_gpu::{
    build_skl2_guide_pose_document, render_shot_entry_previs_aov6, write_guide_pose_skl2_json,
    write_storyboard_contact_sheet_png, ContactSheetConfig, PrevisRenderConfig, Skl2Archetype,
    StagePrevisRenderOutput, StoryboardShotPreview, GUIDE_POSE_SKL2_FILENAME,
    STORYBOARD_CONTACT_SHEET_FILENAME,
};
use crate::story::project::{load_project_config, seconds_to_flicks};
use crate::story::qac_emf_hmc::{encode_story_pcm_to_qac_v1, synthesize_jl_cut_calibrated_pcm};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrevisShotGuideDescriptor {
    pub shot_id: String,
    pub scene_id: String,
    pub start_flick: u64,
    pub duration_flicks: u64,
    pub channels: Vec<String>,
    pub sink0_beauty_format: String,
    pub shot_recipe_blake3: String,
    pub dirty_shot_sha256: String,
    pub guide_openexr_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guide_pose_skl2_path: Option<String>,
    pub sanctuary_tainted_local_only: bool,
}

fn compute_shot_recipe_blake3_hex(
    scene: &ParsedSceneAst,
    shot: &ShotListEntry,
    render_cfg: &PrevisRenderConfig,
    tainted: bool,
) -> String {
    let mut hasher = blake3::Hasher::new_derive_key("qualia:synth:story:shot-recipe:v2");
    hasher.update(scene.scene_id.as_bytes());
    hasher.update(b"|");
    hasher.update(scene.heading.as_bytes());
    hasher.update(b"|");
    hasher.update(scene.custom_vibe_blocking.as_bytes());
    for (spk, line) in &scene.dialogue_lines {
        hasher.update(spk.as_bytes());
        hasher.update(b":");
        hasher.update(line.as_bytes());
    }
    for v in scene.camera_xz {
        hasher.update(&v.to_le_bytes());
    }
    hasher.update(shot.recipe_digest_blake3.as_bytes());
    hasher.update(&render_cfg.width.to_le_bytes());
    hasher.update(&render_cfg.height.to_le_bytes());
    hasher.update(&[u8::from(tainted)]);
    hasher.finalize().to_hex().to_string()
}

pub fn compile_local_previs(args: &Value) -> Result<Value, String> {
    let dir_str = args
        .get("project_dir")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing `project_dir`".to_string())?;
    let root = Path::new(dir_str);
    let cfg = load_project_config(root)?;

    let bd_raw = fs::read_to_string(root.join("scripts/breakdown_schedule.json"))
        .map_err(|e| format!("read breakdown_schedule.json failed (run script sync first): {e}"))?;
    let bd_val: Value = serde_json::from_str(&bd_raw).map_err(|e| e.to_string())?;
    let mut scenes: Vec<ParsedSceneAst> = serde_json::from_value(
        bd_val
            .get("scenes")
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new())),
    )
    .map_err(|e| e.to_string())?;

    if let Some(filter_scene) = args.get("scene").and_then(Value::as_str) {
        scenes.retain(|s| s.scene_id == filter_scene);
    }

    let mut render_cfg = PrevisRenderConfig::default();
    if let Some(w) = args.get("width").and_then(Value::as_u64) {
        render_cfg.width = u32::try_from(w)
            .map_err(|_| "invalid previs width".to_string())?
            .clamp(16, 4096);
    }
    if let Some(h) = args.get("height").and_then(Value::as_u64) {
        render_cfg.height = u32::try_from(h)
            .map_err(|_| "invalid previs height".to_string())?
            .clamp(16, 4096);
    }

    let project_has_taint = fs::read_to_string(root.join("sources/concept_dag.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<CausalConceptDagDocument>(&s).ok())
        .map(|dag| dag.claims.iter().any(|c| c.sanctuary_tainted_local_only))
        .unwrap_or(false);

    let explicit_tainted_scenes: Vec<String> = args
        .get("sanctuary_tainted_scenes")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_default();

    let prev_guides: Vec<PrevisShotGuideDescriptor> =
        fs::read_to_string(root.join("previs/previs_manifest.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.get("shots").cloned())
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();

    fs::create_dir_all(root.join("previs/guides")).map_err(|e| e.to_string())?;

    let mut shot_entries = compile_shot_list_from_scenes(&scenes, &BTreeMap::new(), cfg.default_fps);
    for (idx, entry) in shot_entries.iter_mut().enumerate() {
        entry.shot_id = format!("shot_{:03}", idx + 1);
        entry.recipe_digest_blake3 = entry.compute_recipe_digest();
    }

    let mut cursor_flick: u64 = 0;
    let mut shots = Vec::with_capacity(scenes.len());
    let mut shot_durations = Vec::with_capacity(scenes.len());
    let mut shot_tainted = Vec::with_capacity(scenes.len());
    let mut render_outputs: Vec<Option<StagePrevisRenderOutput>> = Vec::with_capacity(scenes.len());
    let mut skl2_paths = Vec::with_capacity(scenes.len());
    let mut cached_unchanged_shots = 0usize;
    let mut rebuilt_dirty_shots = 0usize;

    for (idx, (sc, shot_entry)) in scenes.iter().zip(shot_entries.iter()).enumerate() {
        let dur_flicks = seconds_to_flicks(sc.duration_seconds).max(1);
        shot_durations.push(dur_flicks);
        let shot_id = shot_entry.shot_id.clone();
        let tainted =
            project_has_taint || explicit_tainted_scenes.iter().any(|id| id == &sc.scene_id);
        shot_tainted.push(tainted);
        let digest_hex = compute_shot_recipe_blake3_hex(sc, shot_entry, &render_cfg, tainted);

        let exr_guide_file = root.join(format!("previs/guides/{shot_id}_aov6.exr"));
        let json_guide_file = root.join(format!("previs/guides/{shot_id}_aov6.json"));
        let skl2_guide_file = root.join(format!("previs/guides/{shot_id}_{GUIDE_POSE_SKL2_FILENAME}"));
        let was_cached = prev_guides
            .iter()
            .any(|g| g.shot_id == shot_id && g.shot_recipe_blake3 == digest_hex);

        if was_cached && exr_guide_file.is_file() && skl2_guide_file.is_file() {
            cached_unchanged_shots += 1;
            render_outputs.push(None);
        } else {
            let prev_shot = if idx > 0 {
                Some(&shot_entries[idx - 1])
            } else {
                None
            };
            let render_out = render_shot_entry_previs_aov6(
                shot_entry,
                prev_shot,
                Some(root),
                None,
                tainted,
                &render_cfg,
            )?;
            fs::write(&exr_guide_file, &render_out.openexr_bytes).map_err(|e| e.to_string())?;

            let skl2_frames = ((sc.duration_seconds * 2.0).round() as usize).clamp(4, 16);
            let skl2_doc = build_skl2_guide_pose_document(
                shot_entry,
                render_cfg.width,
                render_cfg.height,
                cfg.default_fps,
                skl2_frames,
                &[Skl2Archetype::Humanoid, Skl2Archetype::Humanoid],
                tainted,
            )?;
            write_guide_pose_skl2_json(&skl2_doc, &skl2_guide_file)?;
            if idx == 0 {
                write_guide_pose_skl2_json(
                    &skl2_doc,
                    &root.join("previs").join(GUIDE_POSE_SKL2_FILENAME),
                )?;
            }

            fs::write(
                &json_guide_file,
                serde_json::to_vec_pretty(&json!({
                    "shot_id": shot_id,
                    "scene_id": sc.scene_id,
                    "wesl_kernel": "STU-06",
                    "previs_engine": "previs_gpu::render_shot_entry_previs_aov6",
                    "width": render_out.width,
                    "height": render_out.height,
                    "triangles_submitted": render_out.triangles_submitted,
                    "triangles_clipped_and_drawn": render_out.triangles_clipped_and_drawn,
                    "ellipsoids_drawn": render_out.ellipsoids_drawn,
                    "pixels_covered": render_out.pixels_covered,
                    "distinct_depth_bins": render_out.distinct_depth_bins,
                    "distinct_normal_octants": render_out.distinct_normal_octants,
                    "openexr_guide_path": exr_guide_file.to_string_lossy(),
                    "openexr_bytes": render_out.openexr_bytes.len(),
                    "skl2_pose_json_path": skl2_guide_file.to_string_lossy(),
                    "sanctuary_bit31_scrubbed": tainted,
                    "channels": ["B", "CryptoAsset", "DepthZ", "G", "MotionX", "MotionY", "NormalOctX", "NormalOctY", "PoseMask", "R"],
                    "sink0_format": "Rgba16Float",
                    "shot_recipe_blake3": digest_hex,
                }))
                .map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;

            render_outputs.push(Some(render_out));
            rebuilt_dirty_shots += 1;
        }

        let skl2_path_str = skl2_guide_file.to_string_lossy().to_string();
        skl2_paths.push(skl2_path_str.clone());
        shots.push(PrevisShotGuideDescriptor {
            shot_id,
            scene_id: sc.scene_id.clone(),
            start_flick: cursor_flick,
            duration_flicks: dur_flicks,
            channels: vec![
                "Depth".into(),
                "Normal".into(),
                "OpticalFlow".into(),
                "Pose".into(),
                "Cryptomatte".into(),
                "BeautyProxy".into(),
            ],
            sink0_beauty_format: "Rgba16Float".into(),
            shot_recipe_blake3: digest_hex.clone(),
            dirty_shot_sha256: digest_hex,
            guide_openexr_path: exr_guide_file.to_string_lossy().to_string(),
            guide_pose_skl2_path: Some(skl2_path_str),
            sanctuary_tainted_local_only: tainted,
        });
        cursor_flick = cursor_flick.saturating_add(dur_flicks);
    }

    let contact_sheet_path = root.join("previs").join(STORYBOARD_CONTACT_SHEET_FILENAME);
    if !shots.is_empty() && (rebuilt_dirty_shots > 0 || !contact_sheet_path.is_file()) {
        for idx in 0..shots.len() {
            if render_outputs[idx].is_none() {
                let prev_shot = if idx > 0 {
                    Some(&shot_entries[idx - 1])
                } else {
                    None
                };
                let out = render_shot_entry_previs_aov6(
                    &shot_entries[idx],
                    prev_shot,
                    Some(root),
                    None,
                    shot_tainted[idx],
                    &render_cfg,
                )?;
                render_outputs[idx] = Some(out);
            }
        }
        let aspect_ratio = (render_cfg.width as f32) / (render_cfg.height.max(1) as f32);
        let previews: Vec<StoryboardShotPreview<'_>> = shots
            .iter()
            .zip(render_outputs.iter())
            .map(|(desc, out_opt)| {
                let out = out_opt
                    .as_ref()
                    .expect("all shot render outputs populated for contact sheet");
                StoryboardShotPreview {
                    shot_id: desc.shot_id.clone(),
                    scene_id: desc.scene_id.clone(),
                    width: out.width,
                    height: out.height,
                    pixels: &out.pixels,
                    aspect_ratio,
                    sanctuary_tainted: desc.sanctuary_tainted_local_only,
                }
            })
            .collect();
        write_storyboard_contact_sheet_png(
            &previews,
            &ContactSheetConfig::default(),
            &contact_sheet_path,
        )?;
    }

    // Emit genuine scratch dialogue animatic `.qac` (`qac\0\0\0\0\0` v1) synced in flicks
    let scratch_pcm = synthesize_jl_cut_calibrated_pcm(&shot_durations, 48_000, 0.08);
    let scratch_qac_bytes =
        encode_story_pcm_to_qac_v1(&scratch_pcm, 2, 48_000, 0, "previs-scratch-dialogue")?;
    let scratch_qac_path = root.join("previs/scratch_dialogue.qac");
    fs::write(&scratch_qac_path, &scratch_qac_bytes).map_err(|e| e.to_string())?;

    let otio = json!({
        "OTIO_SCHEMA": "Timeline.1",
        "name": cfg.title,
        "global_start_time": { "OTIO_SCHEMA": "RationalTime.1", "rate": cfg.flick_rate_per_second, "value": 0 },
        "tracks": {
            "OTIO_SCHEMA": "Stack.1",
            "children": [
                {
                    "OTIO_SCHEMA": "Track.1",
                    "kind": "Video",
                    "children": shots.iter().map(|s| json!({
                        "OTIO_SCHEMA": "Clip.1",
                        "name": s.shot_id,
                        "media_reference": { "OTIO_SCHEMA": "ExternalReference.1", "target_url": s.guide_openexr_path },
                        "source_range": {
                            "OTIO_SCHEMA": "TimeRange.1",
                            "start_time": { "OTIO_SCHEMA": "RationalTime.1", "rate": cfg.flick_rate_per_second, "value": s.start_flick },
                            "duration": { "OTIO_SCHEMA": "RationalTime.1", "rate": cfg.flick_rate_per_second, "value": s.duration_flicks }
                        }
                    })).collect::<Vec<_>>()
                },
                {
                    "OTIO_SCHEMA": "Track.1",
                    "kind": "Audio",
                    "children": [{
                        "OTIO_SCHEMA": "Clip.1",
                        "name": "scratch_dialogue_qac",
                        "media_reference": { "OTIO_SCHEMA": "ExternalReference.1", "target_url": scratch_qac_path.to_string_lossy() }
                    }]
                }
            ]
        }
    });
    let otio_path = root.join("previs/animatic.otio");
    fs::write(
        &otio_path,
        serde_json::to_vec_pretty(&otio).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let previs_manifest = json!({
        "schema": "synth.story-previs-manifest/v2",
        "project_did": cfg.project_did,
        "total_duration_flicks": cursor_flick,
        "scratch_qac_path": scratch_qac_path.to_string_lossy(),
        "contact_sheet_png_path": contact_sheet_path.to_string_lossy(),
        "guide_pose_skl2_paths": skl2_paths,
        "render_width": render_cfg.width,
        "render_height": render_cfg.height,
        "cached_unchanged_shots": cached_unchanged_shots,
        "rebuilt_dirty_shots": rebuilt_dirty_shots,
        "shots": shots,
    });
    let manifest_path = root.join("previs/previs_manifest.json");
    fs::write(
        &manifest_path,
        serde_json::to_vec_pretty(&previs_manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    Ok(json!({
        "status": "ok",
        "previs_manifest_path": manifest_path.to_string_lossy(),
        "otio_path": otio_path.to_string_lossy(),
        "scratch_qac_path": scratch_qac_path.to_string_lossy(),
        "contact_sheet_png_path": contact_sheet_path.to_string_lossy(),
        "guide_pose_skl2_paths": skl2_paths,
        "render_width": render_cfg.width,
        "render_height": render_cfg.height,
        "previs_engine": "previs_gpu::render_shot_entry_previs_aov6",
        "shot_count": shots.len(),
        "cached_unchanged_shots": cached_unchanged_shots,
        "rebuilt_dirty_shots": rebuilt_dirty_shots,
        "total_duration_flicks": cursor_flick,
    }))
}
