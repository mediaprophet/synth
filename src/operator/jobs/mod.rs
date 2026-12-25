// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Downloader, inbox, and scheduler for Synth jobs.
//!
//! Jobs live in `.synth/jobs.json`. Each run writes an immutable snapshot under
//! `.synth/inbox/{job_id}/{run_id}/` (payload, PROV/DC wrap Turtle, optional `.q42`).
//! The operator process ticks due jobs. MCP `synth mcp` does not start the scheduler.
//! Inbox is staging, not corpus. Do not invent an HTTP CAS.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Mutex, OnceLock,
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

mod cli;
mod compile;
mod fetch;
mod runner;
mod store;
#[cfg(test)]
mod tests;

pub use cli::run_cli;
#[cfg(test)]
pub(crate) use compile::iso8601_utc;

pub(super) const SCHEMA: &str = "synth.jobs/v1";
pub(super) const MAX_JOBS: usize = 64;
pub(super) const MAX_URL: usize = 2048;
pub(super) const MAX_QUERY: usize = 32 * 1024;
pub(super) const MAX_BYTES: usize = 16 * 1024 * 1024;
pub(super) const MAX_RUNS_KEPT: usize = 8;
pub(super) const MIN_INTERVAL_SECS: u64 = 60;
pub(super) const FETCH_TIMEOUT: Duration = Duration::from_secs(30);
pub(super) const USER_AGENT: &str = "Webizen-AI-Synth/0.1 (https://github.com/mediaprophet/synth)";
pub(super) const GITIGNORE_INBOX: &str = "inbox/\n";

pub(super) static RUN_SEQ: AtomicU32 = AtomicU32::new(1);
pub(super) static RUNNING: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
pub(super) static SCHEDULER_STARTED: AtomicBool = AtomicBool::new(false);

pub(super) fn running_set() -> &'static Mutex<HashSet<String>> {
    RUNNING.get_or_init(|| Mutex::new(HashSet::new()))
}

pub(super) fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bookmark_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out_q42: Option<String>,
    #[serde(default)]
    pub interval_secs: u64,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
    #[serde(default)]
    pub next_run_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_run_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_run_dir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_q42: Option<String>,
    #[serde(default)]
    pub run_count: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct JobStore {
    pub(super) schema: String,
    pub(super) items: Vec<Job>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct JobArg {
    pub action: Option<String>,
    pub id: Option<String>,
    pub kind: Option<String>,
    pub title: Option<String>,
    pub url: Option<String>,
    pub bookmark_id: Option<String>,
    pub source_path: Option<String>,
    pub query: Option<String>,
    pub out_q42: Option<String>,
    pub interval_secs: Option<u64>,
    pub enabled: Option<bool>,
}

pub(super) struct RunMeta {
    pub(super) bytes: usize,
    pub(super) content_type: String,
    pub(super) sha256: Option<String>,
    pub(super) source_url: Option<String>,
    pub(super) wrap_path: Option<String>,
    pub(super) q42_path: Option<String>,
    pub(super) promoted_q42: Option<String>,
    pub(super) quin_count: Option<usize>,
}

pub(super) struct Fetched {
    pub(super) bytes: Vec<u8>,
    pub(super) content_type: String,
    pub(super) url: String,
    pub(super) filename: String,
}

pub fn dispatch(arg: JobArg) -> Result<Value, String> {
    let action = arg.action.as_deref().unwrap_or("list").to_ascii_lowercase();
    match action.as_str() {
        "list" => {
            let dir = store::store_dir()?;
            Ok(store::public_list(&dir))
        }
        "get" => {
            let id = arg.id.as_deref().ok_or("get requires id")?;
            let dir = store::store_dir()?;
            let store = store::load_store(&dir);
            let job = store
                .items
                .iter()
                .find(|j| j.id == id)
                .ok_or_else(|| format!("Unknown job `{id}`"))?;
            Ok(json!({"schema": SCHEMA, "item": job}))
        }
        "forget" => {
            let id = arg.id.as_deref().ok_or("forget requires id")?;
            let dir = store::store_dir()?;
            let mut store = store::load_store(&dir);
            let before = store.items.len();
            store.items.retain(|j| j.id != id);
            if store.items.len() == before {
                return Err(format!("Unknown job `{id}`"));
            }
            store::save_store(&dir, &store)?;
            Ok(json!({"ok": true, "forgotten": id}))
        }
        "enable" | "disable" => {
            let id = arg.id.as_deref().ok_or(format!("{action} requires id"))?;
            let dir = store::store_dir()?;
            let mut store = store::load_store(&dir);
            let job = store
                .items
                .iter_mut()
                .find(|j| j.id == id)
                .ok_or_else(|| format!("Unknown job `{id}`"))?;
            job.enabled = action == "enable";
            job.updated_at = now_secs();
            if job.enabled && job.next_run_at == 0 {
                job.next_run_at = now_secs();
            }
            let snapshot = job.clone();
            store::save_store(&dir, &store)?;
            Ok(json!({"ok": true, "item": snapshot}))
        }
        "add" | "upsert" => store::upsert(arg),
        "run" => {
            let id = arg.id.as_deref().ok_or("run requires id")?;
            runner::run_job(id, true)
        }
        "run_due" | "run-due" => runner::run_due(),
        other => Err(format!(
            "Unknown jobs action `{other}` (list, get, add, upsert, forget, enable, disable, run, run_due)"
        )),
    }
}

pub fn summary() -> Value {
    match store::store_dir() {
        Ok(dir) => {
            let store = store::load_store(&dir);
            let now = now_secs();
            let enabled = store.items.iter().filter(|j| j.enabled).count();
            let due = store
                .items
                .iter()
                .filter(|j| j.enabled && j.next_run_at != 0 && j.next_run_at <= now)
                .count();
            json!({
                "configured": true,
                "schema": SCHEMA,
                "path": dir.join("jobs.json").display().to_string(),
                "inbox": dir.join("inbox").display().to_string(),
                "count": store.items.len(),
                "enabled": enabled,
                "due": due,
                "scheduler": SCHEDULER_STARTED.load(Ordering::Relaxed),
            })
        }
        Err(_) => json!({
            "configured": false,
            "schema": SCHEMA,
            "count": 0,
            "enabled": 0,
            "due": 0,
            "scheduler": SCHEDULER_STARTED.load(Ordering::Relaxed),
        }),
    }
}

/// Start the operator scheduler once per process. MCP stdio does not call this.
pub fn spawn_scheduler() {
    if SCHEDULER_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    match thread::Builder::new()
        .name("synth-job-scheduler".into())
        .spawn(|| loop {
            let _ = tick();
            thread::sleep(Duration::from_secs(5));
        }) {
        Ok(_) => {}
        Err(err) => {
            SCHEDULER_STARTED.store(false, Ordering::SeqCst);
            eprintln!("Synth: job scheduler thread failed: {err}");
        }
    }
}

pub fn tick() -> Result<Value, String> {
    let jobs_res = runner::run_due();
    let _ = crate::mcp_full::colab::tick_scheduled_jobs_background();
    jobs_res
}
