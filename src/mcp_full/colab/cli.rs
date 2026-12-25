// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{dispatch, schedule, ColabArg, COLAB_DEFAULT_RETRY_INTERVAL_MINUTES};
use serde_json::Value;
use std::io::Read;
use std::time::Duration;

/// CLI entry point for `synth colab ...`.
/// Never accepts `--token <secret>` on the command line; reads token from `--token-stdin`
/// or `SYNTH_COLAB_TOKEN` environment variable so secrets never leak to shell history.
pub fn run_cli(args: &[String]) -> Result<(), String> {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "Usage: synth colab <subcommand> [options]\n\
             Subcommands:\n\
               status              Check Colab Ultra worker configuration, Drive queue, and HTTP health\n\
               routines            List supported Colab Ultra v1 routines and synth.colab-wave/v2 waves\n\
               toolchain-pins      Verify and print the pinned Linux x86_64 toolchain manifest-pins.json\n\
               configure           Configure endpoint URL, Drive queue dir, idle timeout, and Bearer token\n\
                                   Options: [--url HTTPS_URL] [--drive-dir DIR] [--transport auto|http|drive_queue]\n\
                                            [--idle-timeout MINUTES] [--token-stdin]\n\
                                   (Note: Pass Bearer token via --token-stdin or SYNTH_COLAB_TOKEN env var)\n\
               export-notebook     Export synth_colab_ultra_worker.ipynb, colab_worker.py, and manifest-pins.json [--out DIR]\n\
               colab-mcp-cells     Emit live kernel execution cells for colab-mcp\n\
               submit              Submit a v1 routine or v2 wave immediately:\n\
                                   --routine trellis2_image_to_3d|trellis2_multiview_to_3d|ontology_compile_q42|domain_3d_master_wave|ontology_factory_wave|multiscale_sim_bake_wave|model_vault_p64_wave\n\
                                   [--hardware-profile profile_a_nvidia_gpu_cuda_vulkan|profile_b_high_ram_cpu|profile_c_google_tpu_openxla]\n\
                                   [--wave-preset wellfair_human_anatomy_atlas] [--strata-layer L6QuantumPhysics] [--execution-engine cuda|cpu|openxla]\n\
                                   [--image PATH] [--resolution 512|1024|1536] [--license SPDX] [--attribution TEXT]\n\
                                   [--acronym FMA] [--source-url URL] [--out-q42 FILE.q42]\n\
               schedule            Schedule a Colab job to retry every X minutes until the required GPU is available:\n\
                                   (accepts all submit options plus:)\n\
                                   [--retry-interval-minutes MINUTES (default 5)] [--min-vram-gib GIB]\n\
                                   [--gpu A100,L4] [--max-attempts N] [--max-wait-minutes MINUTES] [--wait]\n\
               schedules           List scheduled Colab GPU jobs and retry state\n\
               tick-schedules      Probe GPU availability for due scheduled jobs [--job-id ID] [--force] [--wait]\n\
               cancel-schedule     Cancel a waiting scheduled Colab job: --job-id ID\n\
               poll                Poll job status: --job-id ID\n\
               ingest              Verify, run fail-closed gate check, and stage job outputs in Sanctuary Quarantine: --job-id ID [--out-dir DIR]\n\
               promote-staged      Promote a staged job from Sanctuary Quarantine after verifying ColabMechanicalGateReport: --job-id ID [--approved-by-did DID]\n\
               list                List staged Colab jobs in .synth/inbox/colab/"
        );
        return Ok(());
    }

    let sub = args[0].as_str();
    let mut colab_arg = ColabArg {
        action: Some(match sub {
            "export-notebook" => "export_notebook".into(),
            "toolchain-pins" => "toolchain_pins".into(),
            "promote-staged" => "promote_staged".into(),
            "colab-mcp-cells" => "colab_mcp_cells".into(),
            "schedules" | "list-schedules" => "list_schedules".into(),
            "tick-schedules" => "tick_schedules".into(),
            "cancel-schedule" => "cancel_schedule".into(),
            "list" => "list_jobs".into(),
            other => other.to_owned(),
        }),
        ..ColabArg::default()
    };

    let mut read_token_stdin = false;
    let mut wait_until_acquired = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--token" => {
                return Err(
                    "Refusing `--token` on the CLI to protect shell history and process lists. Use `--token-stdin` or set `SYNTH_COLAB_TOKEN`."
                        .into(),
                );
            }
            "--token-stdin" => {
                read_token_stdin = true;
                i += 1;
            }
            "--url" | "--endpoint" if i + 1 < args.len() => {
                colab_arg.endpoint_url = Some(args[i + 1].clone());
                i += 2;
            }
            "--drive-dir" | "--drive-queue-dir" if i + 1 < args.len() => {
                colab_arg.drive_queue_dir = Some(args[i + 1].clone());
                i += 2;
            }
            "--transport" if i + 1 < args.len() => {
                colab_arg.transport = Some(args[i + 1].clone());
                i += 2;
            }
            "--idle-timeout" if i + 1 < args.len() => {
                colab_arg.idle_timeout_minutes = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--idle-timeout must be a positive integer (minutes)")?,
                );
                i += 2;
            }
            "--routine" | "--wave" if i + 1 < args.len() => {
                colab_arg.routine = Some(args[i + 1].clone());
                i += 2;
            }
            "--hardware-profile" | "--profile" if i + 1 < args.len() => {
                colab_arg.hardware_profile = Some(args[i + 1].clone());
                i += 2;
            }
            "--wave-preset" | "--preset" if i + 1 < args.len() => {
                colab_arg.wave_preset = Some(args[i + 1].clone());
                i += 2;
            }
            "--strata-layer" if i + 1 < args.len() => {
                colab_arg.strata_layer = Some(args[i + 1].clone());
                i += 2;
            }
            "--execution-engine" if i + 1 < args.len() => {
                colab_arg.execution_engine = Some(args[i + 1].clone());
                i += 2;
            }
            "--quality-profile" if i + 1 < args.len() => {
                colab_arg.quality_profile = Some(args[i + 1].clone());
                i += 2;
            }
            "--approved-by-did" if i + 1 < args.len() => {
                colab_arg.approved_by_did = Some(args[i + 1].clone());
                i += 2;
            }
            "--job-id" | "--id" if i + 1 < args.len() => {
                colab_arg.job_id = Some(args[i + 1].clone());
                i += 2;
            }
            "--image" | "--image-path" if i + 1 < args.len() => {
                colab_arg.image_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--mesh" | "--mesh-path" if i + 1 < args.len() => {
                colab_arg.mesh_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--mode" if i + 1 < args.len() => {
                colab_arg.mode = Some(args[i + 1].clone());
                i += 2;
            }
            "--target-parts" if i + 1 < args.len() => {
                colab_arg.target_parts = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--target-parts must be an integer (2..=64)")?,
                );
                i += 2;
            }
            "--max-joints" if i + 1 < args.len() => {
                colab_arg.max_joints = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--max-joints must be an integer (2..=256)")?,
                );
                i += 2;
            }
            "--resolution" if i + 1 < args.len() => {
                colab_arg.resolution = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--resolution must be 512, 1024, or 1536")?,
                );
                i += 2;
            }
            "--decimation-target" if i + 1 < args.len() => {
                colab_arg.decimation_target = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--decimation-target must be an integer")?,
                );
                i += 2;
            }
            "--texture-size" if i + 1 < args.len() => {
                colab_arg.texture_size = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--texture-size must be 1024, 2048, or 4096")?,
                );
                i += 2;
            }
            "--license" | "--spdx" if i + 1 < args.len() => {
                colab_arg.spdx_license = Some(args[i + 1].clone());
                i += 2;
            }
            "--attribution" if i + 1 < args.len() => {
                colab_arg.attribution_notice = Some(args[i + 1].clone());
                i += 2;
            }
            "--creator" if i + 1 < args.len() => {
                colab_arg.creator = Some(args[i + 1].clone());
                i += 2;
            }
            "--domain" if i + 1 < args.len() => {
                colab_arg.domain = Some(args[i + 1].clone());
                i += 2;
            }
            "--taxon" if i + 1 < args.len() => {
                colab_arg.taxon = Some(args[i + 1].clone());
                i += 2;
            }
            "--evidence-q42" if i + 1 < args.len() => {
                colab_arg.evidence_q42 = Some(args[i + 1].clone());
                i += 2;
            }
            "--slug" if i + 1 < args.len() => {
                colab_arg.slug = Some(args[i + 1].clone());
                i += 2;
            }
            "--out-dir" | "--out" if i + 1 < args.len() => {
                if colab_arg.action.as_deref() == Some("export_notebook") {
                    colab_arg.notebook_out_path = Some(args[i + 1].clone());
                } else {
                    colab_arg.out_dir = Some(args[i + 1].clone());
                }
                i += 2;
            }
            "--acronym" if i + 1 < args.len() => {
                colab_arg.acronym = Some(args[i + 1].clone());
                i += 2;
            }
            "--source-url" if i + 1 < args.len() => {
                colab_arg.source_url = Some(args[i + 1].clone());
                i += 2;
            }
            "--source-path" if i + 1 < args.len() => {
                colab_arg.source_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--out-q42" if i + 1 < args.len() => {
                colab_arg.out_q42 = Some(args[i + 1].clone());
                i += 2;
            }
            "--retry-interval-minutes" | "--retry-minutes" | "--every" if i + 1 < args.len() => {
                colab_arg.retry_interval_minutes = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--retry-interval-minutes must be an integer (1..=1440)")?,
                );
                i += 2;
            }
            "--min-vram-gib" | "--min-vram" if i + 1 < args.len() => {
                colab_arg.min_vram_gib = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--min-vram-gib must be a non-negative integer (GiB)")?,
                );
                i += 2;
            }
            "--gpu" | "--preferred-gpus" if i + 1 < args.len() => {
                let list: Vec<String> = args[i + 1]
                    .split(',')
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty())
                    .collect();
                colab_arg.preferred_gpus = Some(list);
                i += 2;
            }
            "--max-attempts" if i + 1 < args.len() => {
                colab_arg.max_attempts = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--max-attempts must be a non-negative integer")?,
                );
                i += 2;
            }
            "--max-wait-minutes" if i + 1 < args.len() => {
                colab_arg.max_wait_minutes = Some(
                    args[i + 1]
                        .parse::<u32>()
                        .map_err(|_| "--max-wait-minutes must be a non-negative integer")?,
                );
                i += 2;
            }
            "--force" | "--force-probe" => {
                colab_arg.force_probe = Some(true);
                i += 1;
            }
            "--wait" => {
                wait_until_acquired = true;
                i += 1;
            }
            other => {
                return Err(format!(
                    "Unknown `synth colab` option `{other}` (use `synth colab --help`)"
                ));
            }
        }
    }

    if read_token_stdin {
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("Failed reading token from stdin: {e}"))?;
        let trimmed = buf.trim().to_owned();
        if trimmed.is_empty() {
            return Err("No token provided on stdin for --token-stdin".into());
        }
        colab_arg.api_token = Some(trimmed);
    }

    let action_name = colab_arg.action.clone().unwrap_or_default();
    let mut report = dispatch(None, colab_arg.clone())?;
    if wait_until_acquired && matches!(action_name.as_str(), "schedule" | "tick_schedules") {
        let tracked_job_id = report
            .get("job_id")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| colab_arg.job_id.clone());
        let retry_mins = colab_arg
            .retry_interval_minutes
            .unwrap_or(COLAB_DEFAULT_RETRY_INTERVAL_MINUTES)
            .max(1);
        loop {
            let status_str = report
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("");
            let waiting_remaining = report
                .get("waiting_remaining")
                .and_then(Value::as_u64)
                .unwrap_or(if status_str == "waiting_for_gpu" { 1 } else { 0 });
            if status_str != "waiting_for_gpu" && waiting_remaining == 0 {
                break;
            }
            let sleep_secs = u64::from(retry_mins) * 60;
            eprintln!(
                "[synth colab] Required GPU not yet available; retrying in {retry_mins} minute(s)..."
            );
            std::thread::sleep(Duration::from_secs(sleep_secs));
            report = schedule::tick_scheduled_jobs(ColabArg {
                action: Some("tick_schedules".into()),
                job_id: tracked_job_id.clone(),
                endpoint_url: colab_arg.endpoint_url.clone(),
                drive_queue_dir: colab_arg.drive_queue_dir.clone(),
                force_probe: Some(true),
                ..ColabArg::default()
            })?;
        }
    }

    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
    );
    Ok(())
}
