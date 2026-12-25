// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    thread,
    time::{Duration, SystemTime},
};

use super::{
    active_output_root, now_epoch_s, SessionSlotLease, SlotLedgerFile, ACTIVE_LEASE_TTL_SECS,
    DEFAULT_MAX_CONCURRENT_SESSIONS, SLOTS_SCHEMA,
};

static IN_PROCESS_SESSIONS: OnceLock<Mutex<BTreeMap<String, (SessionSlotLease, Option<PathBuf>)>>> =
    OnceLock::new();
static NEXT_SESSION_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn session_map() -> &'static Mutex<BTreeMap<String, (SessionSlotLease, Option<PathBuf>)>> {
    IN_PROCESS_SESSIONS.get_or_init(|| Mutex::new(BTreeMap::new()))
}

fn slots_ledger_path() -> Option<PathBuf> {
    let root = active_output_root()?;
    let dir = root.join(".synth");
    let _ = fs::create_dir_all(&dir);
    Some(dir.join("slots.json"))
}

fn max_concurrent_sessions() -> usize {
    std::env::var("SYNTH_MAX_CONCURRENT_SESSIONS")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|&n| n >= 1 && n <= 32)
        .unwrap_or(DEFAULT_MAX_CONCURRENT_SESSIONS)
}

fn profile_ram_vram_mib(quality_profile: &str) -> (u64, u64) {
    match quality_profile {
        "preview" => (80, 128),
        _ => (2048, 512),
    }
}

fn slots_ledger_path_for(project_root: Option<&str>) -> Option<PathBuf> {
    if let Some(p) = project_root.map(str::trim).filter(|s| !s.is_empty()) {
        let root = Path::new(p);
        if root.is_dir() {
            let dir = root.join(".synth");
            let _ = fs::create_dir_all(&dir);
            return Some(dir.join("slots.json"));
        }
    }
    slots_ledger_path()
}

fn load_and_prune_ledger_at(path: Option<&Path>, now: u64) -> SlotLedgerFile {
    let max_slots = max_concurrent_sessions();
    let Some(path) = path else {
        return SlotLedgerFile {
            schema: SLOTS_SCHEMA.into(),
            max_slots,
            active_leases: Vec::new(),
        };
    };
    let mut ledger: SlotLedgerFile = fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| SlotLedgerFile {
            schema: SLOTS_SCHEMA.into(),
            max_slots,
            active_leases: Vec::new(),
        });
    ledger.schema = SLOTS_SCHEMA.into();
    ledger.max_slots = max_slots;
    // REQ-5.4: Automatic lease expiry & stale-session eviction
    ledger
        .active_leases
        .retain(|lease| lease.lease_expires_epoch_s > now);
    ledger
}

fn load_and_prune_ledger(now: u64) -> SlotLedgerFile {
    let path = slots_ledger_path();
    load_and_prune_ledger_at(path.as_deref(), now)
}

fn save_ledger_at(path: Option<&Path>, ledger: &SlotLedgerFile) {
    if let Some(path) = path {
        if let Ok(bytes) = serde_json::to_vec_pretty(ledger) {
            let _ = fs::write(path, bytes);
        }
    }
}

fn save_ledger(ledger: &SlotLedgerFile) {
    let path = slots_ledger_path();
    save_ledger_at(path.as_deref(), ledger);
}

/// REQ-5.1..5.4: Acquire a multi-agent session slot before running a production or preview job.
/// Returns `Ok(SessionSlotLease)` if admitted, or `Err(Value)` with the structured `wait_for_slot` payload.
pub fn acquire_production_slot(
    session_id: Option<&str>,
    agent_id: Option<&str>,
    project_root: Option<&str>,
    quality_profile: &str,
    wait_ms: u64,
) -> Result<SessionSlotLease, Value> {
    let bounded_wait_ms = wait_ms.min(15_000);
    let start = SystemTime::now();
    let (req_ram, req_vram) = profile_ram_vram_mib(quality_profile);
    let sid = session_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            let seq = NEXT_SESSION_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            format!("sess-{}-{}-{}", std::process::id(), now_epoch_s(), seq)
        });
    let aid = agent_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("agent-pid-{}", std::process::id()));

    loop {
        let maybe_wait_payload = {
            let mut map = session_map().lock().unwrap_or_else(|e| e.into_inner());
            let now = now_epoch_s();
            let ledger_path = slots_ledger_path_for(project_root);
            let mut ledger = load_and_prune_ledger_at(ledger_path.as_deref(), now);

            // If this exact session_id already holds a lease, refresh it
            if let Some(existing) = ledger
                .active_leases
                .iter_mut()
                .find(|l| l.session_id == sid)
            {
                existing.last_active_epoch_s = now;
                existing.lease_expires_epoch_s = now + ACTIVE_LEASE_TTL_SECS;
                let lease = existing.clone();
                save_ledger_at(ledger_path.as_deref(), &ledger);
                map.insert(sid.clone(), (lease.clone(), ledger_path));
                return Ok(lease);
            }

            if ledger.active_leases.len() < ledger.max_slots {
                let lease = SessionSlotLease {
                    session_id: sid.clone(),
                    agent_id: aid.clone(),
                    pid: std::process::id(),
                    project_root: project_root.map(str::to_owned),
                    quality_profile: quality_profile.to_owned(),
                    reserved_ram_mib: req_ram,
                    reserved_vram_mib: req_vram,
                    created_at_epoch_s: now,
                    last_active_epoch_s: now,
                    lease_expires_epoch_s: now + ACTIVE_LEASE_TTL_SECS,
                    status: "active".into(),
                };
                ledger.active_leases.push(lease.clone());
                save_ledger_at(ledger_path.as_deref(), &ledger);
                map.insert(sid, (lease.clone(), ledger_path));
                return Ok(lease);
            }

            let elapsed_ms = start
                .elapsed()
                .map(|d| d.as_millis() as u64)
                .unwrap_or(bounded_wait_ms);
            if elapsed_ms >= bounded_wait_ms {
                let committed_ram: u64 = ledger
                    .active_leases
                    .iter()
                    .map(|l| l.reserved_ram_mib)
                    .sum();
                let active_agents: Vec<Value> = ledger
                    .active_leases
                    .iter()
                    .map(|l| {
                        json!({
                            "agent_id": l.agent_id,
                            "session_id": l.session_id,
                            "pid": l.pid,
                            "profile": l.quality_profile,
                            "elapsed_ms": now.saturating_sub(l.created_at_epoch_s) * 1000,
                        })
                    })
                    .collect();
                Some(json!({
                    "status": "wait_for_slot",
                    "code": "resource_slot_unavailable",
                    "retry_after_ms": 5000,
                    "slots": {
                        "active": ledger.active_leases.len(),
                        "max": ledger.max_slots,
                        "queued": 1,
                        "active_agents": active_agents
                    },
                    "resources": {
                        "committed_ram_mib": committed_ram,
                        "required_ram_mib": req_ram,
                        "required_vram_mib": req_vram,
                        "gpu_render_slots_busy": ledger.active_leases.len()
                    },
                    "advice": "Wait retry_after_ms and retry, or pass wait_ms (up to 15000), or downgrade quality_profile to 'preview' (80 MiB)."
                }))
            } else {
                None
            }
        };
        if let Some(payload) = maybe_wait_payload {
            return Err(payload);
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// Release an active production slot upon completion.
pub fn release_production_slot(session_id: &str) {
    let mut map = session_map().lock().unwrap_or_else(|e| e.into_inner());
    let target_path = map
        .remove(session_id)
        .and_then(|(_, p)| p)
        .or_else(slots_ledger_path);
    let now = now_epoch_s();
    let mut ledger = load_and_prune_ledger_at(target_path.as_deref(), now);
    ledger
        .active_leases
        .retain(|l| l.session_id != session_id);
    save_ledger_at(target_path.as_deref(), &ledger);
}

/// Snapshot current multi-agent session slots and admission state.
pub fn session_admission_status() -> Value {
    let _map = session_map().lock().unwrap_or_else(|e| e.into_inner());
    let now = now_epoch_s();
    let ledger = load_and_prune_ledger(now);
    save_ledger(&ledger);
    let committed_ram: u64 = ledger
        .active_leases
        .iter()
        .map(|l| l.reserved_ram_mib)
        .sum();
    json!({
        "schema": SLOTS_SCHEMA,
        "active_slots": ledger.active_leases.len(),
        "max_slots": ledger.max_slots,
        "committed_ram_mib": committed_ram,
        "active_leases": ledger.active_leases,
    })
}
