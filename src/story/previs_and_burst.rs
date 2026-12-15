use etalon_render::studio_story::gate_story_v3::evaluate_harding_itur_bt1702_sequence;
use etalon_render::studio_story::studio_previs::{decode_openexr2_header_channels, OPENEXR_MAGIC};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::providers::external_http::{
    decode_openexr2_scanline_rgba, AdapterCapabilities, Blake3ShotCache, BurstDispatchRequest,
    ConditioningImagePayload, ConditioningInputsAvailability, CredentialVault,
    ExternalBurstAdapter as HttpExternalBurstTrait, HttpExternalBurstAdapter,
    HttpExternalBurstConfig, ProviderLicenseRegime, WellFairVaultHandle,
};
use crate::providers::scrubber::ExplicitExternalDisclosureOverride;
use crate::providers::{
    resolve_burst_adapter, BurstBudgetGovernor, BurstShotSpec, PromotedShotArtifact,
    QuarantineAdmissionGate, SanctuaryScrubberGate,
};

use super::bible_and_script::ParsedSceneAst;
use super::breakdown_cube::{compile_shot_list_from_scenes, ShotListEntry};
use super::ingest_and_audience::CausalConceptDagDocument;
use super::previs_gpu::{
    build_skl2_guide_pose_document, render_shot_entry_previs_aov6, write_guide_pose_skl2_json,
    write_storyboard_contact_sheet_png, ContactSheetConfig, PrevisRenderConfig, Skl2Archetype,
    StagePrevisRenderOutput, StoryboardShotPreview, GUIDE_POSE_SKL2_FILENAME,
    STORYBOARD_CONTACT_SHEET_FILENAME,
};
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

fn parse_disclosure_override(
    args: &Value,
) -> Result<Option<ExplicitExternalDisclosureOverride>, String> {
    if let Some(obj) = args.get("disclosure_override").and_then(Value::as_object) {
        let reason = obj
            .get("human_signed_reason")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let attestation = obj
            .get("custodian_attestation_id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(1_700_000_000);
        let approved_at = obj
            .get("approved_at_unix")
            .and_then(Value::as_u64)
            .unwrap_or(now_unix);
        let mut ov = ExplicitExternalDisclosureOverride::new(reason, attestation, approved_at);
        ov.natural_person_did = obj
            .get("natural_person_did")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        ov.qecp87_signature_hex = obj
            .get("qecp87_signature_hex")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        if let Some(consent_file) = obj.get("qecp_consent_file").and_then(Value::as_str) {
            let wire = fs::read(consent_file).map_err(|e| {
                format!("read disclosure_override.qecp_consent_file `{consent_file}` failed: {e}")
            })?;
            ov.qecp_consent_wire = Some(wire);
        }
        return Ok(Some(ov));
    }

    if let (Some(reason), Some(attestation)) = (
        args.get("disclosure_reason").and_then(Value::as_str),
        args.get("custodian_attestation_id")
            .and_then(Value::as_str),
    ) {
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(1_700_000_000);
        return Ok(Some(ExplicitExternalDisclosureOverride::new(
            reason,
            attestation,
            now_unix,
        )));
    }

    Ok(None)
}

fn build_credential_vault_from_args(args: &Value) -> Result<CredentialVault, String> {
    let wellfair_vault =
        if let Some(vault_path) = args.get("wellfair_vault_path").and_then(Value::as_str) {
            let vault_id = args
                .get("wellfair_vault_id")
                .and_then(Value::as_str)
                .unwrap_or("synth-external-burst");
            let keyvault_dir = args
                .get("keyvault_storage_dir")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    "wellfair_vault_path requires `keyvault_storage_dir` for OS keyring anchor"
                        .to_string()
                })?;
            Some(WellFairVaultHandle::open_with_os_keyring_anchor(
                vault_path,
                vault_id,
                keyvault_dir,
                false,
            )?)
        } else {
            None
        };
    Ok(CredentialVault::production(wellfair_vault))
}

fn collect_inbound_exr_frames(inbound_dir: &Path, shot_id: &str) -> Result<Vec<Vec<u8>>, String> {
    if !inbound_dir.is_dir() {
        return Err(format!(
            "inbound_exr_dir `{}` is not a directory",
            inbound_dir.display()
        ));
    }
    let shot_subdir = inbound_dir.join(shot_id);
    let mut paths: Vec<PathBuf> = if shot_subdir.is_dir() {
        fs::read_dir(&shot_subdir)
            .map_err(|e| format!("read `{}` failed: {e}", shot_subdir.display()))?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|s| s.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("exr"))
            })
            .collect()
    } else {
        fs::read_dir(inbound_dir)
            .map_err(|e| format!("read `{}` failed: {e}", inbound_dir.display()))?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|s| s.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("exr"))
                    && p.file_stem()
                        .and_then(|s| s.to_str())
                        .is_some_and(|stem| stem == shot_id || stem.starts_with(&format!("{shot_id}_")))
            })
            .collect()
    };

    paths.sort();
    if paths.is_empty() {
        return Err(format!(
            "No inbound OpenEXR frames found for shot `{shot_id}` in `{}`",
            inbound_dir.display()
        ));
    }

    let mut raw_frames = Vec::with_capacity(paths.len());
    for p in paths {
        let bytes = fs::read(&p).map_err(|e| format!("read `{}` failed: {e}", p.display()))?;
        raw_frames.push(bytes);
    }
    Ok(raw_frames)
}

fn is_loopback_endpoint_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or("");
    let host = if authority.starts_with('[') {
        authority
            .split(']')
            .next()
            .map(|h| format!("{h}]"))
            .unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or("").to_string()
    };
    host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost") || host == "[::1]"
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

    // 1. Fail-closed Sanctuary gate before cache, quote, or network egress
    SanctuaryScrubberGate::verify_egress_permitted(adapter.as_ref(), &burst_specs)?;

    // 2. BLAKE3 $0.00 shot cache lookup & verification
    let renders_dir = root.join("renders");
    let quarantine_dir = root.join("bursts/quarantine");
    let shot_cache = Blake3ShotCache::new(&renders_dir);
    let fps = cfg.default_fps as f32;

    let mut promoted: Vec<PromotedShotArtifact> = Vec::new();
    let mut uncached_specs: Vec<BurstShotSpec> = Vec::new();
    let mut cached_shot_hits = 0usize;

    for spec in &burst_specs {
        if let Some(hit) = shot_cache.lookup(spec)? {
            let mut frames_rgba = Vec::with_capacity(hit.frame_paths.len());
            for fp in &hit.frame_paths {
                let bytes = fs::read(fp).map_err(|e| e.to_string())?;
                frames_rgba.push(decode_openexr2_scanline_rgba(&bytes)?.rgba_pixels);
            }
            let report = evaluate_harding_itur_bt1702_sequence(&frames_rgba, fps, 3.0);
            if !report.finite_clean || !report.harding_safe {
                return Err(format!(
                    "QuarantineAdmissionGate rejected cached shot `{}`: flash={:.2} Hz (limit < 3.0 Hz), nan_inf_pixels={}",
                    spec.shot_id, report.max_flash_hz, report.nan_or_inf_pixels
                ));
            }
            cached_shot_hits += 1;
            promoted.push(PromotedShotArtifact {
                shot_id: spec.shot_id.clone(),
                promoted_exr_paths: hit.frame_paths,
                harding_report: report,
            });
        } else {
            uncached_specs.push(spec.clone());
        }
    }

    // 3. BurstBudgetGovernor quote & ceiling enforcement across uncached shots ($0.00 for cache hits)
    let quote = BurstBudgetGovernor::quote_and_enforce(
        adapter.as_ref(),
        &uncached_specs,
        max_budget_aud,
        max_colab_cu,
    )?;

    if dry_run {
        return Ok(json!({
            "status": "dry_run_quote",
            "provider": adapter.provider_id(),
            "shot_count": shots.len(),
            "cached_shot_hits": cached_shot_hits,
            "uncached_shots": uncached_specs.len(),
            "total_duration_seconds": quote.total_duration_seconds,
            "quoted_cost_aud": quote.quoted_cost_aud,
            "quoted_colab_cu": quote.quoted_colab_cu,
            "sanctuary_scrubber_gate": "passed",
        }));
    }

    if let Some(flash_hz) = args
        .get("simulated_inbound_flash_hz")
        .and_then(Value::as_f64)
    {
        if !flash_hz.is_finite() || flash_hz < 0.0 || flash_hz >= 3.0 {
            return Err(format!(
                "QuarantineAdmissionGate rejected inbound burst: measured strobe {flash_hz:.2} Hz exceeds < 3.0 Hz ITU-R BT.1702 Harding limit"
            ));
        }
    }

    let endpoint_url = args
        .get("endpoint_url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let inbound_exr_dir = args
        .get("inbound_exr_dir")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    let require_remote_endpoint = args
        .get("require_remote_endpoint")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let mut network_requests_made = 0usize;
    let mut remote_burst_executed = false;
    let admission_mode: &str;

    if uncached_specs.is_empty() {
        admission_mode = "blake3_shot_cache";
    } else if let Some(url) = endpoint_url {
        if !adapter.is_external_egress() && !is_loopback_endpoint_url(&url) {
            return Err(
                "SanctuaryScrubberGate permission_denied: local_sanctuary_gpu refuses non-loopback endpoint_url"
                    .to_string(),
            );
        }
        let (aud_rate, cu_rate) = adapter.rates_per_second();
        let license_regime = if !adapter.is_external_egress() {
            ProviderLicenseRegime::LocalSanctuaryInalienable
        } else if provider.starts_with("colab") {
            ProviderLicenseRegime::CloudColabWorkspaceIsolated
        } else {
            ProviderLicenseRegime::CommercialBurstZeroRetention
        };
        let env_var_hint = args
            .get("env_var_hint")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .or_else(|| {
                if provider.starts_with("colab") {
                    Some("SYNTH_COLAB_TOKEN".to_string())
                } else {
                    None
                }
            });
        let require_auth = args
            .get("require_auth")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let timeout_secs = args
            .get("timeout_secs")
            .and_then(Value::as_u64)
            .unwrap_or(60);

        let cred_vault = build_credential_vault_from_args(args)?;
        let http_adapter = HttpExternalBurstAdapter::new(
            HttpExternalBurstConfig {
                provider_id: provider.to_string(),
                endpoint_url: url,
                env_var_hint,
                require_auth,
                capabilities: AdapterCapabilities::full_aov6_provider(
                    provider,
                    adapter.is_external_egress(),
                    aud_rate,
                    cu_rate,
                ),
                license_regime,
                timeout_secs,
            },
            cred_vault,
        )?;
        let disclosure_override = parse_disclosure_override(args)?;
        let any_tainted = burst_specs.iter().any(|s| s.sanctuary_tainted_local_only);
        let contact_sheet_path = root.join("previs").join(STORYBOARD_CONTACT_SHEET_FILENAME);
        let shared_png_cond = if !any_tainted && contact_sheet_path.is_file() {
            fs::read(&contact_sheet_path).ok().map(|bytes| {
                vec![ConditioningImagePayload {
                    role: "storyboard_contact_sheet".to_string(),
                    media_type: "image/png".to_string(),
                    label: STORYBOARD_CONTACT_SHEET_FILENAME.to_string(),
                    bytes,
                }]
            })
        } else {
            None
        };
        let cond_slice: &[ConditioningImagePayload] =
            shared_png_cond.as_deref().unwrap_or(&[]);

        for spec in &uncached_specs {
            let available_conditioning = spec
                .guide_exr_path
                .as_ref()
                .filter(|p| p.is_file())
                .and_then(|p| fs::read(p).ok())
                .and_then(|b| decode_openexr2_header_channels(&b).ok())
                .map(|(_, _, ch)| ConditioningInputsAvailability::from_exr_channels(&ch))
                .unwrap_or_else(ConditioningInputsAvailability::full_previs);

            let prompt = format!(
                "Project `{}` shot `{}` optical conditioning render",
                cfg.slug, spec.shot_id
            );
            let res = http_adapter.dispatch_burst(&BurstDispatchRequest {
                shot: spec,
                prompt: &prompt,
                conditioning_images: cond_slice,
                available_conditioning,
                disclosure_override: disclosure_override.as_ref(),
                renders_dir: &renders_dir,
                quarantine_dir: &quarantine_dir,
                max_budget_aud,
                max_colab_cu,
                fps,
            })?;
            network_requests_made += res.network_requests_made;
            if res.network_requests_made > 0 {
                remote_burst_executed = true;
            }
            promoted.push(res.promoted_artifact);
        }
        admission_mode = "http_external_burst";
    } else if let Some(inbound_dir) = inbound_exr_dir {
        for spec in &uncached_specs {
            let raw_frames = collect_inbound_exr_frames(&inbound_dir, &spec.shot_id)?;
            let art = QuarantineAdmissionGate::admit_inbound_openexr_frames(
                spec,
                &raw_frames,
                &quarantine_dir,
                &renders_dir,
                fps,
            )?;
            shot_cache.record_promoted(spec, &art.promoted_exr_paths)?;
            promoted.push(art);
        }
        admission_mode = "inbound_exr_quarantine";
    } else if require_remote_endpoint {
        return Err(format!(
            "External burst provider `{provider}` requires `endpoint_url` or `inbound_exr_dir`"
        ));
    } else {
        for spec in &uncached_specs {
            let guide_path = spec.guide_exr_path.as_ref().ok_or_else(|| {
                format!(
                    "Shot `{}` missing `guide_openexr_path` for local OpenEXR quarantine admission",
                    spec.shot_id
                )
            })?;
            if !guide_path.is_file() {
                return Err(format!(
                    "Rendered OpenEXR guide `{}` not found for shot `{}` (run previs or supply endpoint_url/inbound_exr_dir)",
                    guide_path.display(),
                    spec.shot_id
                ));
            }
            let guide_bytes = fs::read(guide_path).map_err(|e| e.to_string())?;
            if guide_bytes.len() < 4 || guide_bytes[0..4] != OPENEXR_MAGIC {
                return Err(format!(
                    "Guide `{}` is not a valid OpenEXR 2.0 binary file",
                    guide_path.display()
                ));
            }
            let art = QuarantineAdmissionGate::admit_inbound_openexr_frames(
                spec,
                &[guide_bytes],
                &quarantine_dir,
                &renders_dir,
                fps,
            )?;
            shot_cache.record_promoted(spec, &art.promoted_exr_paths)?;
            promoted.push(art);
        }
        admission_mode = if adapter.is_external_egress() {
            "local_previs_guide_quarantine"
        } else {
            "local_sanctuary_gpu_quarantine"
        };
    }

    Ok(json!({
        "status": "ok",
        "provider": adapter.provider_id(),
        "admission_mode": admission_mode,
        "remote_burst_executed": remote_burst_executed,
        "network_requests_made": network_requests_made,
        "cached_shot_hits": cached_shot_hits,
        "promoted_shots": promoted.len(),
        "promoted_exr_frames": promoted.iter().map(|p| p.promoted_exr_paths.len()).sum::<usize>(),
        "quoted_cost_aud": quote.quoted_cost_aud,
        "quoted_colab_cu": quote.quoted_colab_cu,
        "quarantine_harding_gate": "passed",
    }))
}

#[cfg(test)]
mod tests {
    use super::super::bible_and_script::sync_fountain_and_vibe_script;
    use super::super::previs_gpu::{inspect_png_chunks, GuidePoseSkl2Document};
    use super::super::project::init_story_project;
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
    use std::sync::Arc;
    use std::thread;

    fn unique_tmp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "synth_previs_burst_{label}_{}_{nanos}",
            std::process::id()
        ))
    }

    fn setup_two_scene_project(root: &Path) {
        let dir_str = root.to_string_lossy().to_string();
        init_story_project(&json!({
            "project_dir": dir_str,
            "slug": "previs-burst-real",
            "title": "Previs & Burst Verification",
            "fps": 24,
            "license_spdx": "CC-BY-NC-ND-4.0"
        }))
        .expect("init story project");

        let fountain = "\
EXT. CREEK BANK - DAY

NARRATOR
Riparian eucalypts cool summer stream temperatures.

EXT. CANOPY RIDGE - DUSK

NARRATOR
Volunteers plant native sedges along the gravel bar.
";
        sync_fountain_and_vibe_script(&json!({
            "project_dir": dir_str,
            "fountain_source": fountain
        }))
        .expect("sync script");
    }

    fn read_http_request(stream: &mut std::net::TcpStream) -> (String, Vec<u8>) {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        let mut header_end = None;
        let mut content_length = 0usize;

        loop {
            let n = stream.read(&mut chunk).unwrap_or(0);
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
            if header_end.is_none() {
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    let h_end = pos + 4;
                    header_end = Some(h_end);
                    let headers_str = String::from_utf8_lossy(&buf[..pos]);
                    for line in headers_str.lines() {
                        if let Some((k, v)) = line.split_once(':') {
                            if k.trim().eq_ignore_ascii_case("Content-Length") {
                                content_length = v.trim().parse::<usize>().unwrap_or(0);
                            }
                        }
                    }
                }
            }
            if let Some(h_end) = header_end {
                if buf.len() >= h_end + content_length {
                    break;
                }
            }
        }

        let h_end = header_end.unwrap_or(buf.len());
        let headers = String::from_utf8_lossy(&buf[..h_end]).to_string();
        let body_end = (h_end + content_length).min(buf.len());
        (headers, buf[h_end..body_end].to_vec())
    }

    #[test]
    fn test_compile_local_previs_emits_real_3d_exr_skl2_pose_and_png_contact_sheet() {
        let tmp = unique_tmp_dir("real_previs");
        setup_two_scene_project(&tmp);
        let dir_str = tmp.to_string_lossy().to_string();

        let prev1 = compile_local_previs(&json!({ "project_dir": dir_str }))
            .expect("compile_local_previs succeeds");
        assert_eq!(prev1["rebuilt_dirty_shots"], 2);
        assert_eq!(prev1["cached_unchanged_shots"], 0);
        assert_eq!(prev1["render_width"], 320);
        assert_eq!(prev1["render_height"], 180);

        // 1. Verify binary 3D .10d Z-buffered OpenEXR guide (not a flat 16x9 ramp)
        let exr_bytes = fs::read(tmp.join("previs/guides/shot_001_aov6.exr")).expect("guide exr");
        let decoded = decode_openexr2_scanline_rgba(&exr_bytes).expect("decode guide exr");
        assert_eq!((decoded.width, decoded.height), (320, 180));
        assert!(decoded.channels.iter().any(|c| c == "DepthZ"));
        assert!(decoded.channels.iter().any(|c| c == "NormalOctX"));

        let guide_meta: Value = serde_json::from_slice(
            &fs::read(tmp.join("previs/guides/shot_001_aov6.json")).expect("guide json"),
        )
        .expect("parse guide json");
        assert!(guide_meta["distinct_depth_bins"].as_u64().unwrap() >= 8);
        assert!(guide_meta["distinct_normal_octants"].as_u64().unwrap() >= 4);
        assert!(guide_meta["triangles_clipped_and_drawn"].as_u64().unwrap() > 0);
        assert!(guide_meta["ellipsoids_drawn"].as_u64().unwrap() > 0);

        // 2. Verify 17-joint SKL2 PGA pose JSON
        let skl2_doc: GuidePoseSkl2Document = serde_json::from_slice(
            &fs::read(tmp.join("previs/guides/shot_001_guide_pose_skl2.json")).expect("skl2 json"),
        )
        .expect("parse skl2 json");
        assert_eq!(skl2_doc.joint_count_per_actor, 17);
        assert!(!skl2_doc.frames.is_empty());
        assert_eq!(skl2_doc.frames[0].actors[0].joints.len(), 17);
        assert!(tmp.join("previs/guide_pose_skl2.json").is_file());

        // 3. Verify real multi-panel binary PNG storyboard contact sheet (CRC + DEFLATE + Adler-32)
        let png_bytes =
            fs::read(tmp.join("previs/storyboard_contact_sheet.png")).expect("contact sheet png");
        let (pw, ph, chunks) = inspect_png_chunks(&png_bytes).expect("valid PNG DEFLATE & Adler-32");
        assert!(pw > 400 && ph > 150);
        assert_eq!(chunks, vec![*b"IHDR", *b"IDAT", *b"IEND"]);

        // 4. Verify BLAKE3 dirty-shot cache on repeat previs run
        let prev2 = compile_local_previs(&json!({ "project_dir": dir_str }))
            .expect("repeat compile_local_previs succeeds");
        assert_eq!(prev2["cached_unchanged_shots"], 2);
        assert_eq!(prev2["rebuilt_dirty_shots"], 0);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_dispatch_story_burst_loopback_http_and_blake3_zero_dollar_cache_hit() {
        let tmp = unique_tmp_dir("http_burst");
        setup_two_scene_project(&tmp);
        let dir_str = tmp.to_string_lossy().to_string();
        compile_local_previs(&json!({ "project_dir": dir_str })).expect("previs");

        // Serve real 3D OpenEXR guide bytes over loopback HTTP
        let exr1 = fs::read(tmp.join("previs/guides/shot_001_aov6.exr")).unwrap();
        let exr2 = fs::read(tmp.join("previs/guides/shot_002_aov6.exr")).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_bg = hits.clone();

        let handle = thread::spawn(move || {
            for payload in [exr1, exr2] {
                let (mut stream, _) = listener.accept().unwrap();
                hits_bg.fetch_add(1, AtomicOrdering::SeqCst);
                let _ = read_http_request(&mut stream);
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: image/x-exr\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    payload.len()
                );
                stream.write_all(hdr.as_bytes()).unwrap();
                stream.write_all(&payload).unwrap();
            }
        });

        let consent_path = tmp.join("loopback_disclosure_consent.qecp");
        let signed_override =
            crate::providers::scrubber::tests::make_signed_test_disclosure_override(
                "Custodian-approved loopback render verification",
                "qecp:attestation:loopback-01",
            );
        fs::write(
            &consent_path,
            signed_override.qecp_consent_wire.as_ref().unwrap(),
        )
        .unwrap();

        let burst_res = dispatch_story_burst(&json!({
            "project_dir": dir_str,
            "provider": "colab_wave_v3_profile_a1",
            "endpoint_url": format!("http://127.0.0.1:{port}"),
            "require_auth": false,
            "max_budget_aud": 10.0,
            "disclosure_override": {
                "human_signed_reason": "Custodian-approved loopback render verification",
                "custodian_attestation_id": "qecp:attestation:loopback-01",
                "qecp_consent_file": consent_path.to_string_lossy().to_string()
            }
        }))
        .expect("HTTP external burst succeeds");

        handle.join().unwrap();
        assert_eq!(hits.load(AtomicOrdering::SeqCst), 2);
        assert_eq!(burst_res["admission_mode"], "http_external_burst");
        assert_eq!(burst_res["remote_burst_executed"], true);
        assert_eq!(burst_res["network_requests_made"], 2);
        assert_eq!(burst_res["promoted_shots"], 2);

        // Second call hits Blake3ShotCache at $0.00 with zero network requests
        let cached_res = dispatch_story_burst(&json!({
            "project_dir": dir_str,
            "provider": "colab_wave_v3_profile_a1",
            "endpoint_url": format!("http://127.0.0.1:{port}"),
            "require_auth": false,
            "max_budget_aud": 0.0
        }))
        .expect("Blake3ShotCache hit succeeds at $0.00");
        assert_eq!(cached_res["admission_mode"], "blake3_shot_cache");
        assert_eq!(cached_res["cached_shot_hits"], 2);
        assert_eq!(cached_res["network_requests_made"], 0);
        assert_eq!(cached_res["quoted_cost_aud"], 0.0);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_dispatch_story_burst_inbound_exr_dir_rejects_strobe_and_admits_clean() {
        use etalon_render::studio_story::studio_previs::{
            encode_openexr2_aov6_guides, PrevisPixelGuide64,
        };

        let tmp = unique_tmp_dir("inbound_exr");
        setup_two_scene_project(&tmp);
        let dir_str = tmp.to_string_lossy().to_string();
        compile_local_previs(&json!({ "project_dir": dir_str })).expect("previs");

        // 1. Strobe sequence derived from real 3D previs pixels inside inbound_exr_dir must fail closed
        let guide1_bytes = fs::read(tmp.join("previs/guides/shot_001_aov6.exr")).unwrap();
        let guide1 = decode_openexr2_scanline_rgba(&guide1_bytes).unwrap();
        let sw = 32u32;
        let sh = 18u32;
        let step_x = (guide1.width / sw).max(1) as usize;
        let step_y = (guide1.height / sh).max(1) as usize;

        let strobe_dir = tmp.join("inbound_strobe");
        fs::create_dir_all(strobe_dir.join("shot_001")).unwrap();
        fs::create_dir_all(strobe_dir.join("shot_002")).unwrap();
        for f in 0..12 {
            let gain = if f % 2 == 0 { 0.03f32 } else { 4.2f32 };
            let mut px = Vec::with_capacity((sw * sh) as usize);
            for y in 0..(sh as usize) {
                for x in 0..(sw as usize) {
                    let src = guide1.rgba_pixels[(y * step_y) * (guide1.width as usize) + (x * step_x)];
                    px.push(PrevisPixelGuide64::from_raw_aov(
                        [src[0] * gain, src[1] * gain, src[2] * gain, 1.0],
                        3.0,
                        [0.0, 0.0, 1.0],
                        [0.0, 0.0],
                        1,
                        1.0,
                        1,
                        1,
                        false,
                    ));
                }
            }
            let exr = encode_openexr2_aov6_guides(sw, sh, &px).unwrap();
            fs::write(strobe_dir.join(format!("shot_001/frame_{f:03}.exr")), &exr).unwrap();
            fs::write(strobe_dir.join(format!("shot_002/frame_{f:03}.exr")), &exr).unwrap();
        }
        let strobe_err = dispatch_story_burst(&json!({
            "project_dir": dir_str,
            "provider": "local_sanctuary_gpu",
            "inbound_exr_dir": strobe_dir.to_string_lossy()
        }))
        .expect_err("strobe inbound EXRs must fail closed in QuarantineAdmissionGate");
        assert!(strobe_err.contains("QuarantineAdmissionGate"));

        // 2. Clean inbound OpenEXRs from real 3D previs passes QuarantineAdmissionGate cleanly
        let clean_dir = tmp.join("inbound_clean");
        fs::create_dir_all(clean_dir.join("shot_001")).unwrap();
        fs::create_dir_all(clean_dir.join("shot_002")).unwrap();
        fs::copy(
            tmp.join("previs/guides/shot_001_aov6.exr"),
            clean_dir.join("shot_001/frame_000.exr"),
        )
        .unwrap();
        fs::copy(
            tmp.join("previs/guides/shot_002_aov6.exr"),
            clean_dir.join("shot_002/frame_000.exr"),
        )
        .unwrap();

        let ok = dispatch_story_burst(&json!({
            "project_dir": dir_str,
            "provider": "local_sanctuary_gpu",
            "inbound_exr_dir": clean_dir.to_string_lossy()
        }))
        .expect("clean inbound EXRs admitted");
        assert_eq!(ok["admission_mode"], "inbound_exr_quarantine");
        assert_eq!(ok["promoted_shots"], 2);
        assert!(tmp.join("renders/shot_001/frame_000.exr").is_file());
        assert!(tmp.join("renders/shot_002/frame_000.exr").is_file());

        let _ = fs::remove_dir_all(&tmp);
    }
}
