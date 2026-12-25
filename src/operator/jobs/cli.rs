// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{dispatch, JobArg};

/// CLI: `synth job list|add URL|run ID|run-due|enable ID|disable ID|forget ID`
pub fn run_cli(args: &[String]) -> Result<(), String> {
    let action = args.first().map(String::as_str).unwrap_or("list");
    let payload = match action {
        "list" | "--help" => {
            if action == "--help" {
                println!(
                    "synth job list\n  synth job add URL [--id ID] [--title T] [--kind fetch|ingest|compile] [--interval SECS] [--bookmark ID] [--out-q42 NAME.q42]\n  synth job run ID\n  synth job run-due\n  synth job enable ID | disable ID | forget ID | get ID\nJobs: .synth/jobs.json. Inbox: .synth/inbox/ (gitignored). Operator ticks due jobs."
                );
                return Ok(());
            }
            dispatch(JobArg {
                action: Some("list".into()),
                ..JobArg::default()
            })?
        }
        "add" => {
            let mut url = None;
            let mut title = None;
            let mut id = None;
            let mut kind = None;
            let mut interval = None;
            let mut bookmark_id = None;
            let mut out_q42 = None;
            let mut source_path = None;
            let mut i = 1;
            if let Some(first) = args.get(1) {
                if !first.starts_with("--") {
                    url = Some(first.clone());
                    i = 2;
                }
            }
            while i < args.len() {
                match args[i].as_str() {
                    "--title" => {
                        i += 1;
                        title = Some(args.get(i).ok_or("--title needs a value")?.clone());
                    }
                    "--id" => {
                        i += 1;
                        id = Some(args.get(i).ok_or("--id needs a value")?.clone());
                    }
                    "--kind" => {
                        i += 1;
                        kind = Some(args.get(i).ok_or("--kind needs a value")?.clone());
                    }
                    "--interval" => {
                        i += 1;
                        interval = Some(
                            args.get(i)
                                .ok_or("--interval needs seconds")?
                                .parse::<u64>()
                                .map_err(|_| "interval must be u64")?,
                        );
                    }
                    "--bookmark" => {
                        i += 1;
                        bookmark_id = Some(args.get(i).ok_or("--bookmark needs an id")?.clone());
                    }
                    "--out-q42" => {
                        i += 1;
                        out_q42 = Some(args.get(i).ok_or("--out-q42 needs a filename")?.clone());
                    }
                    "--source" => {
                        i += 1;
                        source_path = Some(args.get(i).ok_or("--source needs a path")?.clone());
                    }
                    other => return Err(format!("Unknown flag `{other}`")),
                }
                i += 1;
            }
            if url.is_none() && source_path.is_none() && bookmark_id.is_none() {
                return Err(
                    "Usage: synth job add URL [--id ID] [--title T] [--kind fetch|ingest|compile] [--interval SECS] [--bookmark ID] [--source PATH] [--out-q42 NAME.q42]".into(),
                );
            }
            dispatch(JobArg {
                action: Some("add".into()),
                url,
                title,
                id,
                kind,
                interval_secs: interval,
                bookmark_id,
                out_q42,
                source_path,
                ..JobArg::default()
            })?
        }
        "run" => {
            let id = args.get(1).ok_or("Usage: synth job run ID")?;
            dispatch(JobArg {
                action: Some("run".into()),
                id: Some(id.clone()),
                ..JobArg::default()
            })?
        }
        "run-due" | "run_due" => dispatch(JobArg {
            action: Some("run_due".into()),
            ..JobArg::default()
        })?,
        "enable" | "disable" | "forget" | "get" => {
            let id = args
                .get(1)
                .ok_or_else(|| format!("Usage: synth job {action} ID"))?;
            dispatch(JobArg {
                action: Some(action.into()),
                id: Some(id.clone()),
                ..JobArg::default()
            })?
        }
        other => return Err(format!("Unknown `synth job` action `{other}`")),
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?
    );
    Ok(())
}
