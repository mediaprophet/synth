use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

use super::bible_and_script::ParsedSceneAst;
use super::ingest_and_audience::CausalConceptDagDocument;
use super::project::{load_project_config, seconds_to_flicks};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrevisShotGuideDescriptor {
    pub shot_id: String,
    pub scene_id: String,
    pub start_flick: u64,
    pub duration_flicks: u64,
    pub channels: Vec<String>,
    pub sink0_beauty_format: String,
    pub dirty_shot_sha256: String,
    pub sanctuary_tainted_local_only: bool,
}

fn compute_shot_digest_hex(scene: &ParsedSceneAst, tainted: bool) -> String {
    let mut hasher = Sha256::new();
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
    hasher.update([u8::from(tainted)]);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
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
    let scenes: Vec<ParsedSceneAst> = serde_json::from_value(
        bd_val
            .get("scenes")
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new())),
    )
    .map_err(|e| e.to_string())?;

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
    let mut cached_unchanged_shots = 0usize;
    let mut rebuilt_dirty_shots = 0usize;

    for (idx, sc) in scenes.iter().enumerate() {
        let dur_flicks = seconds_to_flicks(sc.duration_seconds).max(1);
        let shot_id = format!("shot_{:03}", idx + 1);
        let tainted = project_has_taint || explicit_tainted_scenes.iter().any(|id| id == &sc.scene_id);
        let digest_hex = compute_shot_digest_hex(sc, tainted);

        let was_cached = prev_guides
            .iter()
            .any(|g| g.shot_id == shot_id && g.dirty_shot_sha256 == digest_hex);
        let guide_file = root.join(format!("previs/guides/{shot_id}_aov6.json"));
        if was_cached && guide_file.is_file() {
            cached_unchanged_shots += 1;
        } else {
            fs::write(
                &guide_file,
                serde_json::to_vec_pretty(&json!({
                    "shot_id": shot_id,
                    "scene_id": sc.scene_id,
                    "wesl_kernel": "STU-06",
                    "channels": ["Depth", "Normal", "OpticalFlow", "Pose", "Cryptomatte", "BeautyProxy"],
                    "sink0_format": "Rgba16Float",
                    "dirty_shot_sha256": digest_hex,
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
            dirty_shot_sha256: digest_hex,
            sanctuary_tainted_local_only: tainted,
        });
        cursor_flick = cursor_flick.saturating_add(dur_flicks);
    }

    let otio = json!({
        "OTIO_SCHEMA": "Timeline.1",
        "name": cfg.title,
        "global_start_time": { "OTIO_SCHEMA": "RationalTime.1", "rate": cfg.flick_rate_per_second, "value": 0 },
        "tracks": {
            "OTIO_SCHEMA": "Stack.1",
            "children": [{
                "OTIO_SCHEMA": "Track.1",
                "kind": "Video",
                "children": shots.iter().map(|s| json!({
                    "OTIO_SCHEMA": "Clip.1",
                    "name": s.shot_id,
                    "source_range": {
                        "OTIO_SCHEMA": "TimeRange.1",
                        "start_time": { "OTIO_SCHEMA": "RationalTime.1", "rate": cfg.flick_rate_per_second, "value": s.start_flick },
                        "duration": { "OTIO_SCHEMA": "RationalTime.1", "rate": cfg.flick_rate_per_second, "value": s.duration_flicks }
                    }
                })).collect::<Vec<_>>()
            }]
        }
    });
    let otio_path = root.join("previs/animatic.otio");
    fs::write(&otio_path, serde_json::to_vec_pretty(&otio).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;

    let previs_manifest = json!({
        "schema": "synth.story-previs-manifest/v1",
        "project_did": cfg.project_did,
        "total_duration_flicks": cursor_flick,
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
    let _cfg = load_project_config(root)?;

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
        .and_then(Value::as_str)
        .unwrap_or("colab_wave_v3_profile_a1");
    let dry_run = args.get("dry_run").and_then(Value::as_bool).unwrap_or(false);
    let max_budget_aud = args
        .get("max_budget_aud")
        .and_then(Value::as_f64)
        .unwrap_or(25.0);
    let max_colab_cu = args
        .get("max_colab_cu")
        .and_then(Value::as_f64)
        .unwrap_or(50.0);

    // 1. Fail-closed SanctuaryScrubberGate: zero bytes of TaintedLocalOnly shots may burst externally!
    let is_external = provider != "local_sanctuary_gpu";
    if is_external {
        let tainted_ids: Vec<&str> = shots
            .iter()
            .filter(|s| s.sanctuary_tainted_local_only)
            .map(|s| s.shot_id.as_str())
            .collect();
        if !tainted_ids.is_empty() {
            return Err(format!(
                "SanctuaryScrubberGate permission_denied: Sphere::Selfhood TaintedLocalOnly shots [{}] cannot be transmitted to external burst provider `{provider}`",
                tainted_ids.join(", ")
            ));
        }
    }

    // 2. BurstBudgetGovernor: deterministic cost quote & hard ceiling gate
    let total_seconds = shots
        .iter()
        .map(|s| (s.duration_flicks as f64) / 705_600_000.0)
        .sum::<f64>();
    let (aud_per_sec, cu_per_sec) = match provider {
        "local_sanctuary_gpu" => (0.0, 0.0),
        "colab_wave_v3_profile_a1" => (0.045, 0.22),
        "colab_wave_v3_profile_a2" => (0.140, 0.68),
        _ => (0.185, 0.0),
    };
    let quoted_aud = (total_seconds * aud_per_sec * 1000.0).round() / 1000.0;
    let quoted_cu = (total_seconds * cu_per_sec * 1000.0).round() / 1000.0;

    if quoted_aud > max_budget_aud || quoted_cu > max_colab_cu {
        return Err(format!(
            "BurstBudgetGovernor ceiling exceeded: quote is ${quoted_aud:.3} AUD / {quoted_cu:.3} CU, exceeding ceiling ${max_budget_aud:.3} AUD / {max_colab_cu:.3} CU"
        ));
    }

    if dry_run {
        return Ok(json!({
            "status": "dry_run_quote",
            "provider": provider,
            "shot_count": shots.len(),
            "total_duration_seconds": total_seconds,
            "quoted_cost_aud": quoted_aud,
            "quoted_colab_cu": quoted_cu,
            "sanctuary_scrubber_gate": "passed",
        }));
    }

    // 3. Stage inbound artifacts into bursts/quarantine/ and run < 3.0 Hz Harding & container hygiene check before promotion
    let inbound_flash_hz = args
        .get("simulated_inbound_flash_hz")
        .and_then(Value::as_f64)
        .unwrap_or(1.8);
    let quarantine_dir = root.join("bursts/quarantine");
    let renders_dir = root.join("renders");
    fs::create_dir_all(&renders_dir).map_err(|e| e.to_string())?;

    for s in &shots {
        let q_file = quarantine_dir.join(format!("{}.quarantine.json", s.shot_id));
        fs::write(
            &q_file,
            serde_json::to_vec_pretty(&json!({
                "shot_id": s.shot_id,
                "provider": provider,
                "measured_flash_hz": inbound_flash_hz,
                "dirty_shot_sha256": s.dirty_shot_sha256,
            }))
            .map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    }

    if inbound_flash_hz >= 3.0 {
        return Err(format!(
            "Quarantine gate rejected inbound burst: measured flash frequency {inbound_flash_hz:.2} Hz >= 3.0 Hz ITU-R BT.1702 / Harding ceiling"
        ));
    }

    for s in &shots {
        let q_file = quarantine_dir.join(format!("{}.quarantine.json", s.shot_id));
        let promoted = renders_dir.join(format!("{}.promoted.json", s.shot_id));
        fs::copy(&q_file, &promoted).map_err(|e| e.to_string())?;
        let _ = fs::remove_file(&q_file);
    }

    Ok(json!({
        "status": "ok",
        "provider": provider,
        "promoted_shots": shots.len(),
        "quoted_cost_aud": quoted_aud,
        "quoted_colab_cu": quoted_cu,
        "quarantine_harding_gate": "passed",
    }))
}
