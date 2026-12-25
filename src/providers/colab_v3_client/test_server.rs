// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::http_helpers::now_epoch_secs;
use super::routines::contains_sanctuary_taint_value;
use super::test_harness::{
    read_http_request, render_analytical_sphere_exr, write_http_response, RecordedRequest,
    WorkerState,
};
use super::*;
use serde_json::json;
use std::collections::BTreeMap;
use std::net::TcpStream;
use std::sync::{Arc, Mutex};

pub(super) fn handle_loopback_http(
    mut stream: TcpStream,
    state: &Arc<Mutex<WorkerState>>,
) -> Result<(), String> {
    let (method, path, headers, body) = read_http_request(&mut stream)?;
    let mut guard = state.lock().map_err(|_| "mutex poisoned".to_owned())?;
    let expected_auth = format!("Bearer {}", guard.expected_token);
    let auth_ok = headers
        .get("authorization")
        .is_some_and(|v| v == &expected_auth);
    guard.requests.push(RecordedRequest {
        method: method.clone(),
        path: path.clone(),
        auth_ok,
    });

    if !auth_ok {
        let err_body = serde_json::to_vec(&json!({ "error": "unauthorized" })).unwrap();
        write_http_response(&mut stream, "401 Unauthorized", "application/json", &err_body);
        return Ok(());
    }

    if method == "POST" && path == "/v3/jobs" {
        if let Some(code) = guard.force_submit_status {
            let err_body = serde_json::to_vec(&json!({
                "error": "forced_non_2xx",
                "status": code
            }))
            .unwrap();
            let line = match code {
                503 => "503 Service Unavailable".to_owned(),
                _ => format!("{code} Error"),
            };
            write_http_response(&mut stream, &line, "application/json", &err_body);
            return Ok(());
        }

        let manifest: ColabWaveV3Manifest =
            serde_json::from_slice(&body).map_err(|e| e.to_string())?;
        if manifest.validate_preflight().is_err() {
            let err_body =
                serde_json::to_vec(&json!({ "error": "sanctuary_or_preflight_rejected" }))
                    .unwrap();
            write_http_response(&mut stream, "403 Forbidden", "application/json", &err_body);
            return Ok(());
        }

        let mut shot_checkpoints = Vec::new();
        let mut artifacts = Vec::new();
        let total_shots = manifest.shots.len() as u32;
        let process_limit = if guard.preempt_on_submit && manifest.shots.len() > 1 {
            1usize
        } else {
            manifest.shots.len()
        };

        for shot in manifest.shots.iter().take(process_limit) {
            let exr = render_analytical_sphere_exr(shot.scene_index, shot.shot_index);
            let b3 = compute_blake3_hex(&exr);
            let s256 = compute_sha256_hex(&exr);
            let fname = format!("shot_{:02}_{:03}.exr", shot.scene_index, shot.shot_index);
            guard
                .artifacts
                .insert((manifest.job_id.clone(), fname.clone()), exr.clone());
            shot_checkpoints.push(ShotCheckpointV3 {
                schema: COLAB_SHOT_CHECKPOINT_SCHEMA_V3.to_owned(),
                job_id: manifest.job_id.clone(),
                routine: manifest.routine,
                scene_index: shot.scene_index,
                shot_index: shot.shot_index,
                duration_flicks: shot.duration_flicks,
                guide_blake3: shot.guide_blake3.clone(),
                model_id: manifest.model_id.clone(),
                model_sha256: compute_sha256_hex(manifest.model_id.as_bytes()),
                stage: ColabWaveStageV3::VideoCgShotSynthesis,
                artifact_filename: fname.clone(),
                artifact_blake3: b3.clone(),
                artifact_sha256: Some(s256.clone()),
                artifact_bytes: exr.len() as u64,
                status: ShotCheckpointState::Completed,
                completed_at_epoch_s: now_epoch_secs(),
                nvml_measured_joules: Some(412.5),
            });
            artifacts.push(ColabWaveV3ArtifactReceipt {
                schema: COLAB_ARTIFACT_RECEIPT_SCHEMA_V3.to_owned(),
                job_id: manifest.job_id.clone(),
                role: "story_shot_exr".to_owned(),
                filename: fname,
                bytes: exr.len() as u64,
                blake3: Some(b3),
                sha256: s256,
                scene_index: Some(shot.scene_index),
                shot_index: Some(shot.shot_index),
                verified_at_epoch_s: None,
                local_path: None,
            });
        }

        let preempted = process_limit < manifest.shots.len();
        let status = ColabWaveV3JobStatus {
            schema: COLAB_JOB_STATUS_SCHEMA_V3.to_owned(),
            job_id: manifest.job_id.clone(),
            routine: manifest.routine,
            hardware_profile: manifest.hardware_profile,
            status: if preempted {
                ColabWaveV3JobState::Preempted
            } else {
                ColabWaveV3JobState::Completed
            },
            current_stage: Some(if preempted {
                ColabWaveStageV3::VideoCgShotSynthesis
            } else {
                ColabWaveStageV3::HardingR128SentinelGate
            }),
            stage_checkpoints: Vec::new(),
            shot_checkpoints,
            artifacts,
            resumed_shots: 0,
            synthesized_shots: process_limit as u32,
            total_shots,
            mechanical_gate: (!preempted).then_some(ColabWaveV3MechanicalGate {
                gate_id: "gate_story_v3".into(),
                passed: true,
                prolog_sentinel_42mib_zero_heap_verified: true,
                peak_sentinel_arena_bytes: 8 * 1024 * 1024,
                harding_max_flash_hz: 1.8,
                ebu_r128_integrated_lufs: -23.0,
                sanctuary_zero_taint_verified: true,
                webgl2_texture_units_used: Some(10),
                whole_file_crc32c_verified: true,
                nvml_measured_joules: Some(890.0),
            }),
            error: None,
            updated_at_epoch_s: now_epoch_secs(),
        };
        guard
            .manifests
            .insert(manifest.job_id.clone(), manifest.clone());
        guard.jobs.insert(manifest.job_id.clone(), status.clone());
        let resp_bytes = serde_json::to_vec(&status).unwrap();
        write_http_response(&mut stream, "200 OK", "application/json", &resp_bytes);
        return Ok(());
    }

    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    if method == "GET" && segments.len() == 3 && segments[0] == "v3" && segments[1] == "jobs" {
        let job_id = segments[2];
        if let Some(status) = guard.jobs.get(job_id) {
            let resp_bytes = serde_json::to_vec(status).unwrap();
            write_http_response(&mut stream, "200 OK", "application/json", &resp_bytes);
        } else {
            let err_body = serde_json::to_vec(&json!({ "error": "job_not_found" })).unwrap();
            write_http_response(&mut stream, "404 Not Found", "application/json", &err_body);
        }
        return Ok(());
    }

    if method == "POST"
        && segments.len() == 4
        && segments[0] == "v3"
        && segments[1] == "jobs"
        && segments[3] == "resume"
    {
        let job_id = segments[2];
        let resume_req: ResumeWaveV3Request =
            serde_json::from_slice(&body).map_err(|e| e.to_string())?;
        if resume_req
            .params
            .as_ref()
            .is_some_and(contains_sanctuary_taint_value)
        {
            let err_body =
                serde_json::to_vec(&json!({ "error": "sanctuary_taint_rejected" })).unwrap();
            write_http_response(&mut stream, "403 Forbidden", "application/json", &err_body);
            return Ok(());
        }
        let Some(manifest) = guard.manifests.get(job_id).cloned() else {
            let err_body = serde_json::to_vec(&json!({ "error": "job_not_found" })).unwrap();
            write_http_response(&mut stream, "404 Not Found", "application/json", &err_body);
            return Ok(());
        };

        let mut completed_map: BTreeMap<(u32, u32), ShotCheckpointV3> = BTreeMap::new();
        for cp in resume_req.checkpoints {
            if cp.status == ShotCheckpointState::Completed
                && guard
                    .artifacts
                    .get(&(job_id.to_owned(), cp.artifact_filename.clone()))
                    .is_some_and(|raw| compute_blake3_hex(raw) == cp.artifact_blake3)
            {
                completed_map.insert((cp.scene_index, cp.shot_index), cp);
            }
        }

        let mut resumed_shots = 0u32;
        let mut synthesized_shots = 0u32;
        let mut shot_checkpoints = Vec::new();
        let mut artifacts = Vec::new();
        for shot in &manifest.shots {
            if let Some(prev_cp) = completed_map.get(&(shot.scene_index, shot.shot_index)) {
                resumed_shots += 1;
                let raw = guard
                    .artifacts
                    .get(&(job_id.to_owned(), prev_cp.artifact_filename.clone()))
                    .cloned()
                    .unwrap_or_default();
                artifacts.push(ColabWaveV3ArtifactReceipt {
                    schema: COLAB_ARTIFACT_RECEIPT_SCHEMA_V3.to_owned(),
                    job_id: job_id.to_owned(),
                    role: "story_shot_exr".to_owned(),
                    filename: prev_cp.artifact_filename.clone(),
                    bytes: raw.len() as u64,
                    blake3: Some(prev_cp.artifact_blake3.clone()),
                    sha256: prev_cp
                        .artifact_sha256
                        .clone()
                        .unwrap_or_else(|| compute_sha256_hex(&raw)),
                    scene_index: Some(shot.scene_index),
                    shot_index: Some(shot.shot_index),
                    verified_at_epoch_s: None,
                    local_path: None,
                });
                shot_checkpoints.push(prev_cp.clone());
            } else {
                synthesized_shots += 1;
                let exr = render_analytical_sphere_exr(shot.scene_index, shot.shot_index);
                let b3 = compute_blake3_hex(&exr);
                let s256 = compute_sha256_hex(&exr);
                let fname = format!("shot_{:02}_{:03}.exr", shot.scene_index, shot.shot_index);
                guard
                    .artifacts
                    .insert((job_id.to_owned(), fname.clone()), exr.clone());
                shot_checkpoints.push(ShotCheckpointV3 {
                    schema: COLAB_SHOT_CHECKPOINT_SCHEMA_V3.to_owned(),
                    job_id: job_id.to_owned(),
                    routine: manifest.routine,
                    scene_index: shot.scene_index,
                    shot_index: shot.shot_index,
                    duration_flicks: shot.duration_flicks,
                    guide_blake3: shot.guide_blake3.clone(),
                    model_id: manifest.model_id.clone(),
                    model_sha256: compute_sha256_hex(manifest.model_id.as_bytes()),
                    stage: ColabWaveStageV3::VideoCgShotSynthesis,
                    artifact_filename: fname.clone(),
                    artifact_blake3: b3.clone(),
                    artifact_sha256: Some(s256.clone()),
                    artifact_bytes: exr.len() as u64,
                    status: ShotCheckpointState::Completed,
                    completed_at_epoch_s: now_epoch_secs(),
                    nvml_measured_joules: Some(430.0),
                });
                artifacts.push(ColabWaveV3ArtifactReceipt {
                    schema: COLAB_ARTIFACT_RECEIPT_SCHEMA_V3.to_owned(),
                    job_id: job_id.to_owned(),
                    role: "story_shot_exr".to_owned(),
                    filename: fname,
                    bytes: exr.len() as u64,
                    blake3: Some(b3),
                    sha256: s256,
                    scene_index: Some(shot.scene_index),
                    shot_index: Some(shot.shot_index),
                    verified_at_epoch_s: None,
                    local_path: None,
                });
            }
        }

        let stage_checkpoints: Vec<ColabWaveV3StageProgress> = ColabWaveStageV3::all()
            .into_iter()
            .map(|stage| ColabWaveV3StageProgress {
                stage_index: stage.stage_index(),
                stage,
                status: "completed".into(),
                wall_ms: 42,
                nvml_measured_joules: Some(115.0),
            })
            .collect();

        let completed_status = ColabWaveV3JobStatus {
            schema: COLAB_JOB_STATUS_SCHEMA_V3.to_owned(),
            job_id: job_id.to_owned(),
            routine: manifest.routine,
            hardware_profile: manifest.hardware_profile,
            status: ColabWaveV3JobState::Completed,
            current_stage: Some(ColabWaveStageV3::HardingR128SentinelGate),
            stage_checkpoints,
            shot_checkpoints,
            artifacts,
            resumed_shots,
            synthesized_shots,
            total_shots: manifest.shots.len() as u32,
            mechanical_gate: Some(ColabWaveV3MechanicalGate {
                gate_id: "gate_story_v3".into(),
                passed: true,
                prolog_sentinel_42mib_zero_heap_verified: true,
                peak_sentinel_arena_bytes: 9 * 1024 * 1024,
                harding_max_flash_hz: 1.9,
                ebu_r128_integrated_lufs: -23.0,
                sanctuary_zero_taint_verified: true,
                webgl2_texture_units_used: Some(12),
                whole_file_crc32c_verified: true,
                nvml_measured_joules: Some(920.0),
            }),
            error: None,
            updated_at_epoch_s: now_epoch_secs(),
        };
        guard.jobs.insert(job_id.to_owned(), completed_status.clone());
        let resp_bytes = serde_json::to_vec(&completed_status).unwrap();
        write_http_response(&mut stream, "200 OK", "application/json", &resp_bytes);
        return Ok(());
    }

    if method == "GET"
        && segments.len() == 5
        && segments[0] == "v3"
        && segments[1] == "jobs"
        && segments[3] == "artifacts"
    {
        let job_id = segments[2];
        let fname = segments[4];
        if let Some(raw) = guard
            .artifacts
            .get(&(job_id.to_owned(), fname.to_owned()))
            .cloned()
        {
            if guard.tamper_artifact_name.as_deref() == Some(fname) {
                let mut corrupted = raw;
                if let Some(first) = corrupted.first_mut() {
                    *first ^= 0xFF;
                }
                write_http_response(
                    &mut stream,
                    "200 OK",
                    "application/octet-stream",
                    &corrupted,
                );
            } else {
                write_http_response(&mut stream, "200 OK", "application/octet-stream", &raw);
            }
        } else {
            let err_body =
                serde_json::to_vec(&json!({ "error": "artifact_not_found" })).unwrap();
            write_http_response(&mut stream, "404 Not Found", "application/json", &err_body);
        }
        return Ok(());
    }

    let err_body = serde_json::to_vec(&json!({ "error": "not_found" })).unwrap();
    write_http_response(&mut stream, "404 Not Found", "application/json", &err_body);
    Ok(())
}
