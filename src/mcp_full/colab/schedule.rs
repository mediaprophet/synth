// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    colab_inbox_root, default_min_vram_gib_for_routine, load_colab_config, now_secs,
    probe_colab_gpu_availability, recommended_profile_for_routine,
    schedule_probe::{load_colab_schedules, save_colab_schedules},
    staging, submit, validate_safe_component, ColabArg, ColabGpuRequirement,
    ColabHardwareProfile, ColabJobRequest, ColabScheduledJob,
    COLAB_DEFAULT_RETRY_INTERVAL_MINUTES, COLAB_MAX_SCHEDULES, COLAB_SCHEDULES_SCHEMA,
};
use crate::mcp_full::StandaloneSynthMcp;
use serde_json::{json, Value};
use std::fs;
use std::sync::{Mutex, OnceLock};

static SCHEDULE_TICK_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn schedule_tick_lock() -> &'static Mutex<()> {
    SCHEDULE_TICK_LOCK.get_or_init(|| Mutex::new(()))
}

pub(super) fn schedule_colab_job(
    mcp: Option<&StandaloneSynthMcp>,
    arg: ColabArg,
) -> Result<Value, String> {
    let retry_interval_minutes = arg
        .retry_interval_minutes
        .unwrap_or(COLAB_DEFAULT_RETRY_INTERVAL_MINUTES);
    if !(1..=1440).contains(&retry_interval_minutes) {
        return Err("retry_interval_minutes must be between 1 and 1440".into());
    }
    let max_attempts = arg.max_attempts.unwrap_or(0);
    let max_wait_minutes = arg.max_wait_minutes.unwrap_or(0);

    let routine_preview = arg
        .routine
        .as_deref()
        .ok_or("schedule requires routine")?
        .trim()
        .to_ascii_lowercase();
    let hw_profile = if let Some(raw_prof) = arg.hardware_profile.as_deref() {
        ColabHardwareProfile::parse(raw_prof)?
    } else {
        recommended_profile_for_routine(
            &routine_preview,
            arg.strata_layer.as_deref(),
            arg.execution_engine.as_deref(),
        )
    };
    let min_vram_gib = arg
        .min_vram_gib
        .unwrap_or_else(|| default_min_vram_gib_for_routine(&routine_preview, hw_profile));
    let preferred_gpus: Vec<String> = arg
        .preferred_gpus
        .clone()
        .unwrap_or_default()
        .into_iter()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect();
    let gpu_req = ColabGpuRequirement {
        hardware_profile: hw_profile,
        min_vram_gib,
        preferred_gpus,
        require_cuda: arg
            .require_cuda
            .unwrap_or(hw_profile == ColabHardwareProfile::ProfileANvidiaGpuCudaVulkan),
    };

    let staged = staging::prepare_staged_colab_job(mcp, &arg, Some(&gpu_req))?;
    let cfg = load_colab_config();
    let requested_transport = arg
        .transport
        .as_deref()
        .unwrap_or(&cfg.transport)
        .to_ascii_lowercase();
    let endpoint = arg
        .endpoint_url
        .clone()
        .or_else(|| cfg.endpoint_url.clone());
    let drive_dir = arg
        .drive_queue_dir
        .clone()
        .or_else(|| cfg.drive_queue_dir.clone());

    if endpoint.is_none() && drive_dir.is_none() {
        return Err(
            "Neither HTTP endpoint_url nor drive_queue_dir is configured. Run `synth colab configure` first."
                .into(),
        );
    }

    let now = now_secs();
    let probe = probe_colab_gpu_availability(
        &requested_transport,
        endpoint.as_deref(),
        drive_dir.as_deref(),
        &gpu_req,
    );

    let mut schedule = ColabScheduledJob {
        job_id: staged.job_req.job_id.clone(),
        routine: staged.job_req.routine.clone(),
        status: "waiting_for_gpu".into(),
        transport: requested_transport.clone(),
        endpoint_url: endpoint.clone(),
        drive_queue_dir: drive_dir.clone(),
        gpu_requirement: gpu_req.clone(),
        retry_interval_minutes,
        max_attempts,
        max_wait_minutes,
        created_at_epoch_s: now,
        updated_at_epoch_s: now,
        next_attempt_at_epoch_s: now.saturating_add(u64::from(retry_interval_minutes) * 60),
        last_attempt_at_epoch_s: Some(now),
        attempt_count: 1,
        last_probe: Some(probe.clone()),
        submitted_at_epoch_s: None,
        last_error: None,
    };

    let mut dispatch_receipt: Option<Value> = None;
    if probe.available {
        let effective_transport = probe
            .transport
            .as_deref()
            .unwrap_or(requested_transport.as_str());
        match submit::dispatch_staged_job_to_worker(
            &staged.job_req,
            &staged.local_job_dir,
            Some(&staged.raw_input_files),
            effective_transport,
            endpoint.as_deref(),
            drive_dir.as_deref(),
        ) {
            Ok(res) => {
                schedule.status = "submitted".into();
                schedule.submitted_at_epoch_s = Some(now);
                schedule.next_attempt_at_epoch_s = 0;
                dispatch_receipt = Some(res);
            }
            Err(err) => {
                schedule.last_error = Some(err);
            }
        }
    } else if max_attempts == 1 {
        schedule.status = "expired".into();
        schedule.next_attempt_at_epoch_s = 0;
    }

    {
        let _guard = schedule_tick_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut store = load_colab_schedules();
        store.schema = COLAB_SCHEDULES_SCHEMA.into();
        store.items.retain(|s| s.job_id != schedule.job_id);
        if store.items.len() >= COLAB_MAX_SCHEDULES {
            // Prune oldest non-waiting entry first
            if let Some(pos) = store.items.iter().position(|s| s.status != "waiting_for_gpu") {
                store.items.remove(pos);
            } else {
                return Err(format!(
                    "Colab schedule queue is full ({COLAB_MAX_SCHEDULES} waiting jobs); cancel an existing schedule first"
                ));
            }
        }
        store.items.push(schedule.clone());
        save_colab_schedules(&store)?;
    }

    Ok(json!({
        "schema": "synth.colab-schedule-receipt/v1",
        "status": schedule.status,
        "job_id": schedule.job_id,
        "routine": schedule.routine,
        "hardware_profile": staged.hardware_profile,
        "routing_decision": staged.routing_decision,
        "chain_of_title": staged.chain_of_title,
        "local_staging_dir": staged.local_job_dir,
        "schedule": schedule,
        "dispatch": dispatch_receipt,
        "note": if schedule.status == "waiting_for_gpu" {
            format!(
                "Required Colab GPU not currently available. Scheduled to retry every {} minute(s). Run `synth operator` for automatic background retries or `synth colab tick-schedules --wait` for foreground retries.",
                retry_interval_minutes
            )
        } else {
            "Required Colab GPU was immediately available; job submitted.".into()
        }
    }))
}

pub fn tick_scheduled_jobs_background() -> Result<Value, String> {
    tick_scheduled_jobs(ColabArg::default())
}

pub(super) fn tick_scheduled_jobs(arg: ColabArg) -> Result<Value, String> {
    let _guard = schedule_tick_lock().lock().unwrap_or_else(|e| e.into_inner());
    let mut store = load_colab_schedules();
    let cfg = load_colab_config();
    let now = now_secs();
    let target_id = arg.job_id.as_deref();
    let force_probe = arg.force_probe.unwrap_or(false) || target_id.is_some();

    let mut checked: Vec<Value> = Vec::new();
    let mut submitted_ids: Vec<String> = Vec::new();
    let mut dirty = false;

    for item in &mut store.items {
        if item.status != "waiting_for_gpu" {
            continue;
        }
        if let Some(tid) = target_id {
            if item.job_id != tid {
                continue;
            }
        }
        if !force_probe && item.next_attempt_at_epoch_s > now {
            continue;
        }

        dirty = true;
        if item.max_wait_minutes > 0 {
            let deadline = item
                .created_at_epoch_s
                .saturating_add(u64::from(item.max_wait_minutes) * 60);
            if now >= deadline {
                item.status = "expired".into();
                item.updated_at_epoch_s = now;
                item.next_attempt_at_epoch_s = 0;
                item.last_error = Some(format!(
                    "Timed out waiting for required Colab GPU after {} minute(s)",
                    item.max_wait_minutes
                ));
                checked.push(json!({
                    "job_id": item.job_id,
                    "status": item.status,
                    "reason": item.last_error,
                }));
                continue;
            }
        }

        let endpoint = arg
            .endpoint_url
            .as_deref()
            .or(item.endpoint_url.as_deref())
            .or(cfg.endpoint_url.as_deref());
        let drive_dir = arg
            .drive_queue_dir
            .as_deref()
            .or(item.drive_queue_dir.as_deref())
            .or(cfg.drive_queue_dir.as_deref());

        let probe = probe_colab_gpu_availability(
            &item.transport,
            endpoint,
            drive_dir,
            &item.gpu_requirement,
        );
        item.attempt_count = item.attempt_count.saturating_add(1);
        item.last_attempt_at_epoch_s = Some(now);
        item.updated_at_epoch_s = now;
        item.last_probe = Some(probe.clone());

        if probe.available {
            let local_job_dir = match colab_inbox_root() {
                Ok(root) => root.join(&item.job_id),
                Err(e) => {
                    item.last_error = Some(e);
                    item.next_attempt_at_epoch_s =
                        now.saturating_add(u64::from(item.retry_interval_minutes) * 60);
                    continue;
                }
            };
            let job_json_path = local_job_dir.join("job.json");
            let loaded_req = fs::read(&job_json_path)
                .map_err(|e| format!("Failed to read staged job.json: {e}"))
                .and_then(|b| {
                    serde_json::from_slice::<ColabJobRequest>(&b)
                        .map_err(|e| format!("Invalid staged job.json: {e}"))
                });

            match loaded_req {
                Ok(job_req) => {
                    let effective_transport = probe
                        .transport
                        .as_deref()
                        .unwrap_or(item.transport.as_str());
                    match submit::dispatch_staged_job_to_worker(
                        &job_req,
                        &local_job_dir,
                        None,
                        effective_transport,
                        endpoint,
                        drive_dir,
                    ) {
                        Ok(dispatch_res) => {
                            item.status = "submitted".into();
                            item.submitted_at_epoch_s = Some(now);
                            item.next_attempt_at_epoch_s = 0;
                            item.last_error = None;
                            submitted_ids.push(item.job_id.clone());
                            checked.push(json!({
                                "job_id": item.job_id,
                                "status": "submitted",
                                "attempt_count": item.attempt_count,
                                "probe": probe,
                                "dispatch": dispatch_res,
                            }));
                        }
                        Err(err) => {
                            item.last_error = Some(err.clone());
                            item.next_attempt_at_epoch_s =
                                now.saturating_add(u64::from(item.retry_interval_minutes) * 60);
                            checked.push(json!({
                                "job_id": item.job_id,
                                "status": item.status,
                                "attempt_count": item.attempt_count,
                                "error": err,
                                "next_attempt_at_epoch_s": item.next_attempt_at_epoch_s,
                            }));
                        }
                    }
                }
                Err(err) => {
                    item.status = "failed".into();
                    item.next_attempt_at_epoch_s = 0;
                    item.last_error = Some(err.clone());
                    checked.push(json!({
                        "job_id": item.job_id,
                        "status": "failed",
                        "error": err,
                    }));
                }
            }
        } else if item.max_attempts > 0 && item.attempt_count >= item.max_attempts {
            item.status = "expired".into();
            item.next_attempt_at_epoch_s = 0;
            item.last_error = Some(format!(
                "Reached max_attempts ({}) without acquiring required Colab GPU",
                item.max_attempts
            ));
            checked.push(json!({
                "job_id": item.job_id,
                "status": "expired",
                "attempt_count": item.attempt_count,
                "probe": probe,
            }));
        } else {
            item.next_attempt_at_epoch_s =
                now.saturating_add(u64::from(item.retry_interval_minutes) * 60);
            checked.push(json!({
                "job_id": item.job_id,
                "status": "waiting_for_gpu",
                "attempt_count": item.attempt_count,
                "next_attempt_at_epoch_s": item.next_attempt_at_epoch_s,
                "probe": probe,
            }));
        }
    }

    if dirty {
        save_colab_schedules(&store)?;
    }

    let waiting_remaining = store
        .items
        .iter()
        .filter(|s| s.status == "waiting_for_gpu")
        .count();

    Ok(json!({
        "schema": "synth.colab-schedule-tick/v1",
        "checked_count": checked.len(),
        "submitted": submitted_ids,
        "waiting_remaining": waiting_remaining,
        "results": checked,
    }))
}

pub(super) fn list_colab_schedules() -> Result<Value, String> {
    let store = load_colab_schedules();
    let waiting = store
        .items
        .iter()
        .filter(|s| s.status == "waiting_for_gpu")
        .count();
    let submitted = store
        .items
        .iter()
        .filter(|s| s.status == "submitted")
        .count();
    Ok(json!({
        "schema": COLAB_SCHEDULES_SCHEMA,
        "count": store.items.len(),
        "waiting_for_gpu": waiting,
        "submitted": submitted,
        "items": store.items,
    }))
}

pub(super) fn cancel_colab_schedule(arg: ColabArg) -> Result<Value, String> {
    let raw_id = arg.job_id.as_deref().ok_or("cancel_schedule requires job_id")?;
    let job_id = validate_safe_component(raw_id, "job_id")?;
    let _guard = schedule_tick_lock().lock().unwrap_or_else(|e| e.into_inner());
    let mut store = load_colab_schedules();
    let now = now_secs();
    let item = store
        .items
        .iter_mut()
        .find(|s| s.job_id == job_id)
        .ok_or_else(|| format!("No scheduled Colab job found for `{job_id}`"))?;
    item.status = "cancelled".into();
    item.next_attempt_at_epoch_s = 0;
    item.updated_at_epoch_s = now;
    let snapshot = item.clone();
    save_colab_schedules(&store)?;
    Ok(json!({
        "schema": "synth.colab-schedule-cancel/v1",
        "job_id": job_id,
        "status": "cancelled",
        "schedule": snapshot,
    }))
}

pub fn schedules_summary() -> Value {
    let store = load_colab_schedules();
    let now = now_secs();
    let waiting = store
        .items
        .iter()
        .filter(|s| s.status == "waiting_for_gpu")
        .count();
    let due = store
        .items
        .iter()
        .filter(|s| s.status == "waiting_for_gpu" && s.next_attempt_at_epoch_s <= now)
        .count();
    let submitted = store
        .items
        .iter()
        .filter(|s| s.status == "submitted")
        .count();
    json!({
        "schema": COLAB_SCHEDULES_SCHEMA,
        "count": store.items.len(),
        "waiting_for_gpu": waiting,
        "due": due,
        "submitted": submitted,
    })
}
