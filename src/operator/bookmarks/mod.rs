// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Semantic bookmarks for RDF / SPARQL / similar datasources.
//!
//! Public metadata lives in `.synth/bookmarks.json`. API keys and tokens live in
//! `.synth/secrets.json`, which is gitignored. Fetching is a Synth job
//! (`synth job` / `synth_jobs`); bookmarks stay the public register.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

mod actions;
mod classify;
#[cfg(test)]
mod tests;

pub use actions::{dispatch, run_cli};
pub use classify::{classify, sanitize_url};

pub(super) const SCHEMA: &str = "synth.semantic-bookmarks/v1";
pub(super) const SECRETS_SCHEMA: &str = "synth.semantic-bookmark-secrets/v1";
pub(super) const MAX_BOOKMARKS: usize = 256;
pub(super) const MAX_URL: usize = 2048;
pub(super) const MAX_NOTES: usize = 8192;
pub(super) const MAX_SECRET: usize = 4096;
const GITIGNORE: &str = "# Local secrets and acquisition inbox. Never commit to GitHub.\nsecrets.json\nsecrets.*.json\n*.key\n*.pem\nupdate-seed.hex\n*-seed.hex\ninbox/\n";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: String,
    pub url: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_endpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub formats: Vec<String>,
    #[serde(default)]
    pub requires_api_key: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key_env: Option<String>,
    #[serde(default)]
    pub auth: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub licence: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct BookmarkStore {
    pub(super) schema: String,
    pub(super) items: Vec<Bookmark>,
}

#[derive(Debug, Serialize, Deserialize, Default)]
pub(super) struct SecretStore {
    #[serde(default)]
    pub(super) schema: String,
    #[serde(default)]
    pub(super) keys: BTreeMap<String, SecretEntry>,
}

#[derive(Debug, Serialize, Deserialize, Default)]
pub(super) struct SecretEntry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) env: Option<String>,
    #[serde(default)]
    pub(super) value: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct BookmarkArg {
    pub action: Option<String>,
    pub id: Option<String>,
    pub url: Option<String>,
    pub title: Option<String>,
    pub kind: Option<String>,
    pub data_endpoint: Option<String>,
    pub formats: Option<Vec<String>>,
    pub requires_api_key: Option<bool>,
    pub api_key_env: Option<String>,
    pub auth: Option<String>,
    pub licence: Option<String>,
    pub notes: Option<String>,
    pub agent_notes: Option<String>,
    pub domain: Option<String>,
    pub tags: Option<Vec<String>>,
    pub secret: Option<String>,
}

pub fn store_dir() -> Result<PathBuf, String> {
    if let Ok(raw) = std::env::var("SYNTH_BOOKMARK_ROOT") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed).join(".synth"));
        }
    }
    if let Some(project) = crate::project::current() {
        return Ok(project.root.join(".synth"));
    }
    if let Some(root) = super::workspace::effective_output_root() {
        return Ok(root.join(".synth"));
    }
    Err(
        "Set SYNTH_OUTPUT_ROOT, run `synth workspace set-root <DIR>`, set SYNTH_BOOKMARK_ROOT, or attach a project so bookmarks can live in .synth/"
            .into(),
    )
}

pub(super) fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(super) fn ensure_store(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!(".synth: {e}"))?;
    let gi = dir.join(".gitignore");
    if !gi.is_file() {
        fs::write(&gi, GITIGNORE).map_err(|e| format!(".synth/.gitignore: {e}"))?;
    }
    Ok(())
}

pub(super) fn load_store(dir: &Path) -> BookmarkStore {
    let path = dir.join("bookmarks.json");
    let Ok(bytes) = fs::read(&path) else {
        return BookmarkStore {
            schema: SCHEMA.into(),
            items: vec![],
        };
    };
    serde_json::from_slice::<BookmarkStore>(&bytes).unwrap_or(BookmarkStore {
        schema: SCHEMA.into(),
        items: vec![],
    })
}

pub(super) fn save_store(dir: &Path, store: &BookmarkStore) -> Result<(), String> {
    ensure_store(dir)?;
    let bytes = serde_json::to_vec_pretty(store).map_err(|e| e.to_string())?;
    fs::write(dir.join("bookmarks.json"), bytes).map_err(|e| format!("bookmarks.json: {e}"))
}

pub(super) fn load_secrets(dir: &Path) -> SecretStore {
    let Ok(bytes) = fs::read(dir.join("secrets.json")) else {
        return SecretStore {
            schema: SECRETS_SCHEMA.into(),
            keys: BTreeMap::new(),
        };
    };
    serde_json::from_slice::<SecretStore>(&bytes).unwrap_or(SecretStore {
        schema: SECRETS_SCHEMA.into(),
        keys: BTreeMap::new(),
    })
}

pub(super) fn save_secrets(dir: &Path, store: &SecretStore) -> Result<(), String> {
    ensure_store(dir)?;
    let bytes = serde_json::to_vec_pretty(store).map_err(|e| e.to_string())?;
    fs::write(dir.join("secrets.json"), bytes).map_err(|e| format!("secrets.json: {e}"))
}

pub(super) fn public_item(bm: &Bookmark, secret_present: bool) -> Value {
    json!({
        "id": bm.id,
        "url": bm.url,
        "kind": bm.kind,
        "title": bm.title,
        "data_endpoint": bm.data_endpoint,
        "formats": bm.formats,
        "requires_api_key": bm.requires_api_key,
        "api_key_env": bm.api_key_env,
        "auth": bm.auth,
        "licence": bm.licence,
        "notes": bm.notes,
        "agent_notes": bm.agent_notes,
        "domain": bm.domain,
        "tags": bm.tags,
        "created_at": bm.created_at,
        "updated_at": bm.updated_at,
        "secret_present": secret_present,
        "needs_endpoint": bm.data_endpoint.as_deref().unwrap_or("").is_empty()
            && bm.kind == "page",
        "needs_secret": bm.requires_api_key && !secret_present,
    })
}

pub(super) fn public_list(dir: &Path) -> Value {
    let store = load_store(dir);
    let secrets = load_secrets(dir);
    let items: Vec<Value> = store
        .items
        .iter()
        .map(|bm| public_item(bm, secrets.keys.contains_key(&bm.id)))
        .collect();
    json!({
        "schema": SCHEMA,
        "path": dir.join("bookmarks.json").display().to_string(),
        "secrets_path": dir.join("secrets.json").display().to_string(),
        "count": items.len(),
        "items": items,
        "policy": "Secrets stay in .synth/secrets.json (gitignored). Never commit API keys. Fetch with synth job / synth_jobs into .synth/inbox, then compile via synth_compile_q42.",
    })
}

pub fn summary() -> Value {
    match store_dir() {
        Ok(dir) => {
            let store = load_store(&dir);
            let secrets = load_secrets(&dir);
            let mut needs_endpoint = Vec::new();
            let mut needs_secret = Vec::new();
            for bm in &store.items {
                if bm.data_endpoint.as_deref().unwrap_or("").is_empty() && bm.kind == "page" {
                    needs_endpoint.push(bm.id.clone());
                }
                if bm.requires_api_key && !secrets.keys.contains_key(&bm.id) {
                    needs_secret.push(bm.id.clone());
                }
            }
            json!({
                "configured": true,
                "path": dir.join("bookmarks.json").display().to_string(),
                "count": store.items.len(),
                "needs_endpoint": needs_endpoint,
                "needs_secret": needs_secret,
            })
        }
        Err(_) => json!({
            "configured": false,
            "count": 0,
            "needs_endpoint": [],
            "needs_secret": [],
        }),
    }
}

pub fn get_bookmark(id: &str) -> Result<Option<Bookmark>, String> {
    let dir = store_dir()?;
    let store = load_store(&dir);
    Ok(store.items.into_iter().find(|b| b.id == id))
}

pub fn secret_value(id: &str) -> Result<Option<String>, String> {
    let dir = store_dir()?;
    let secrets = load_secrets(&dir);
    Ok(secrets.keys.get(id).and_then(|e| {
        if e.value.is_empty() {
            None
        } else {
            Some(e.value.clone())
        }
    }))
}
