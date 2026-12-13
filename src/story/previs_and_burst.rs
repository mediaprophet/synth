use etalon_render::studio_story::studio_previs::{
    encode_openexr2_aov6_guides, PrevisPixelGuide64, SANCTUARY_POSE_BIT31,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

use crate::providers::{
    resolve_burst_adapter, BurstBudgetGovernor, BurstShotSpec, QuarantineAdmissionGate,
    SanctuaryScrubberGate,
};

use super::bible_and_script::ParsedSceneAst;
use super::ingest_and_audience::CausalConceptDagDocument;
use super::project::{load_project_config, seconds_to_flicks};
use super::qac_emf_hmc::{encode_story_pcm_to_qac_v1, synthesize_jl_cut_calibrated_pcm};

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
    pub sanctuary_tainted_local_only: bool,
}

fn compute_shot_recipe_blake3_hex(scene: &ParsedSceneAst, tainted: bool) -> String {
    let mut hasher = blake3::Hasher::new_derive_key("qualia:synth:story:shot-recipe:v1");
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
    hasher.update(&[u8::from(tainted)]);
    hasher.finalize().to_hex().to_string()
}

fn build_shot_guide_pixels(
    width: u32,
    height: u32,
    shot_idx: usize,
    tainted: bool,
) -> Vec<PrevisPixelGuide64> {
    let mut pixels = Vec::with_capacity((width * height) as usize);
    let pose_mask = if tainted {
        SANCTUARY_POSE_BIT31 | 1
    } else {
        ((shot_idx as u32) + 1) & 0x7FFF_FFFF
    };
    for y in 0..height {
        for x in 0..width {
            let u = (x as f32 + 0.5) / (width.max(1) as f32);
            let v = (y as f32 + 0.5) / (height.max(1) as f32);
            let beauty = [
                0.14 + 0.10 * u + 0.02 * (shot_idx as f32),
                0.17 + 0.08 * v,
                0.19 + 0.05 * (1.0 - u),
                1.0,
            ];
            let depth_m = 2.5 + 4.0 * v;
            pixels.push(PrevisPixelGuide64::from_raw_aov(
                beauty,
                depth_m,
                [u - 0.5, v - 0.5, 1.0],
                [0.01 * (u - 0.5), -0.005 * (v - 0.5)],
                pose_mask,
                0.95,
                100 + (shot_idx as u32),
                200 + (shot_idx as u32),
                tainted,
            ));
        }
    }
    pixels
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

    let mut cursor_flick: u64 = 0;
    let mut shots = Vec::with_capacity(scenes.len());
    let mut shot_durations = Vec::with_capacity(scenes.len());
    let mut cached_unchanged_shots = 0usize;
    let mut rebuilt_dirty_shots = 0usize;

    for (idx, sc) in scenes.iter().enumerate() {
        let dur_flicks = seconds_to_flicks(sc.duration_seconds).max(1);
        shot_durations.push(dur_flicks);
        let shot_id = format!("shot_{:03}", idx + 1);
        let tainted =
            project_has_taint || explicit_tainted_scenes.iter().any(|id| id == &sc.scene_id);
        let digest_hex = compute_shot_recipe_blake3_hex(sc, tainted);

        let exr_guide_file = root.join(format!("previs/guides/{shot_id}_aov6.exr"));
        let json_guide_file = root.join(format!("previs/guides/{shot_id}_aov6.json"));
        let was_cached = prev_guides
            .iter()
            .any(|g| g.shot_id == shot_id && g.shot_recipe_blake3 == digest_hex);

        if was_cached && exr_guide_file.is_file() {
            cached_unchanged_shots += 1;
        } else {
            let pixels = build_shot_guide_pixels(16, 9, idx, tainted);
            let exr_bytes = encode_openexr2_aov6_guides(16, 9, &pixels)?;
            fs::write(&exr_guide_file, &exr_bytes).map_err(|e| e.to_string())?;
            fs::write(
                &json_guide_file,
                serde_json::to_vec_pretty(&json!({
                    "shot_id": shot_id,
                    "scene_id": sc.scene_id,
                    "wesl_kernel": "STU-06",
                    "openexr_guide_path": exr_guide_file.to_string_lossy(),
                    "openexr_bytes": exr_bytes.len(),
                    "sanctuary_bit31_scrubbed": tainted,
                    "channels": ["B", "CryptoAsset", "DepthZ", "G", "MotionX", "MotionY", "NormalOctX", "NormalOctY", "PoseMask", "R"],
                    "sink0_format": "Rgba16Float",
                    "shot_recipe_blake3": digest_hex,
                }))
                .map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            rebuilt_dirty_shots += 1;
        }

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
            sanctuary_tainted_local_only: tainted,
        });
        cursor_flick = cursor_flick.saturating_add(dur_flicks);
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
        "shot_count": shots.len(),
        "cached_unchanged_shots": cached_unchanged_shots,
        "rebuilt_dirty_shots": rebuilt_dirty_shots,
        "total_duration_flicks": cursor_flick,
    }))
}

pub fn dispatch_story_burst(args: &Value) -> Result<Value, String> {
    let dir_str = args
        .get("project_dir")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing `project_dir`".to_string())?;
    let root = Path::new(dir_str);
    let cfg = load_project_config(root)?;

    let pm_raw = fs::read_to_string(root.join("previs/previs_manifest.json"))
        .map_err(|e| format!("read previs_manifest.json failed (run previs first): {e}"))?;
    let pm_val: Value = serde_json::from_str(&pm_raw).map_err(|e| e.to_string())?;
    let shots: Vec<PrevisShotGuideDescriptor> = serde_json::from_value(
        pm_val
            .get("shots")
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new())),
    )
    .map_err(|e| e.to_string())?;

    let provider = args
        .get("provider")
        .or_else(|| args.get("target"))
        .and_then(Value::as_str)
        .unwrap_or("colab_wave_v3_profile_a1");
    let dry_run = args
        .get("dry_run")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let max_budget_aud = args
        .get("max_budget_aud")
        .and_then(Value::as_f64)
        .unwrap_or(25.0);
    let max_colab_cu = args
        .get("max_colab_cu")
        .and_then(Value::as_f64)
        .unwrap_or(50.0);

    let adapter = resolve_burst_adapter(provider);
    let burst_specs: Vec<BurstShotSpec> = shots
        .iter()
        .map(|s| BurstShotSpec {
            shot_id: s.shot_id.clone(),
            duration_flicks: s.duration_flicks,
            shot_recipe_blake3: s.shot_recipe_blake3.clone(),
            sanctuary_tainted_local_only: s.sanctuary_tainted_local_only,
            guide_exr_path: Some(PathBuf::from(&s.guide_openexr_path)),
        })
        .collect();

    SanctuaryScrubberGate::verify_egress_permitted(adapter.as_ref(), &burst_specs)?;
    let quote = BurstBudgetGovernor::quote_and_enforce(
        adapter.as_ref(),
        &burst_specs,
        max_budget_aud,
        max_colab_cu,
    )?;

    if dry_run {
        return Ok(json!({
            "status": "dry_run_quote",
            "provider": adapter.provider_id(),
            "shot_count": shots.len(),
            "total_duration_seconds": quote.total_duration_seconds,
            "quoted_cost_aud": quote.quoted_cost_aud,
            "quoted_colab_cu": quote.quoted_colab_cu,
            "sanctuary_scrubber_gate": "passed",
        }));
    }

    let simulated_flash = args
        .get("simulated_inbound_flash_hz")
        .and_then(Value::as_f64);
    let promoted = QuarantineAdmissionGate::stage_scan_and_promote(
        adapter.as_ref(),
        &burst_specs,
        &root.join("bursts/quarantine"),
        &root.join("renders"),
        cfg.default_fps as f32,
        simulated_flash,
    )?;

    Ok(json!({
        "status": "ok",
        "provider": adapter.provider_id(),
        "promoted_shots": promoted.len(),
        "promoted_exr_frames": promoted.iter().map(|p| p.promoted_exr_paths.len()).sum::<usize>(),
        "quoted_cost_aud": quote.quoted_cost_aud,
        "quoted_colab_cu": quote.quoted_colab_cu,
        "quarantine_harding_gate": "passed",
    }))
}
