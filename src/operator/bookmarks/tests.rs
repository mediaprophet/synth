// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

struct Guard {
    path: PathBuf,
    _lock: std::sync::MutexGuard<'static, ()>,
}
impl Guard {
    fn new() -> Self {
        let lock = crate::operator::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let path = std::env::temp_dir().join(format!(
            "synth-bookmarks-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        std::env::set_var("SYNTH_BOOKMARK_ROOT", path.to_str().unwrap());
        Self { path, _lock: lock }
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        std::env::remove_var("SYNTH_BOOKMARK_ROOT");
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn classifies_sparql_rdf_and_landing_page() {
    let (kind, formats, ep, needs) = classify("https://query.wikidata.org/sparql");
    assert_eq!(kind, "sparql");
    assert_eq!(formats, vec!["sparql"]);
    assert_eq!(ep.as_deref(), Some("https://query.wikidata.org/sparql"));
    assert!(!needs);
    let (kind, formats, ep, needs) = classify("https://example.org/ontologies/taxa.ttl");
    assert_eq!(kind, "rdf");
    assert_eq!(formats, vec!["ttl"]);
    assert!(ep.is_some());
    assert!(!needs);
    let (kind, _, ep, needs) = classify("https://ala.org.au/");
    assert_eq!(kind, "page");
    assert!(ep.is_none());
    assert!(needs);
    let (kind, formats, ep, needs) = classify("https://www.openstreetmap.org/export");
    assert_eq!(kind, "gis");
    assert!(formats.contains(&"osm".to_string()));
    assert!(ep.is_some());
    assert!(!needs);
}

#[test]
fn strips_api_key_query_and_flags_auth() {
    let (clean, saw) =
        sanitize_url("https://api.example.org/v1?q=banksia&api_key=super-secret").unwrap();
    assert_eq!(clean, "https://api.example.org/v1?q=banksia");
    assert!(saw);
    assert!(!clean.contains("super-secret"));
}

#[test]
fn upsert_and_agent_enrichment_keep_secrets_out_of_bookmarks() {
    let _g = Guard::new();
    let created = dispatch(BookmarkArg {
        action: Some("upsert".into()),
        url: Some("https://ala.org.au/".into()),
        title: Some("Atlas of Living Australia".into()),
        domain: Some("biosphere".into()),
        ..BookmarkArg::default()
    })
    .unwrap();
    assert_eq!(created["item"]["kind"], "page");
    assert_eq!(created["item"]["needs_endpoint"], true);
    let id = created["item"]["id"].as_str().unwrap().to_owned();

    let enriched = dispatch(BookmarkArg {
        action: Some("upsert".into()),
        id: Some(id.clone()),
        data_endpoint: Some("https://biocache-ws.ala.org.au/ws".into()),
        kind: Some("rest".into()),
        requires_api_key: Some(true),
        api_key_env: Some("ALA_JWT".into()),
        agent_notes: Some("Protected APIs need JWT; public occurrence search does not.".into()),
        ..BookmarkArg::default()
    })
    .unwrap();
    assert_eq!(enriched["item"]["data_endpoint"], "https://biocache-ws.ala.org.au/ws");
    assert_eq!(enriched["item"]["needs_endpoint"], false);
    assert_eq!(enriched["item"]["needs_secret"], true);

    let err = dispatch(BookmarkArg {
        action: Some("upsert".into()),
        url: Some("https://example.org/data.ttl".into()),
        secret: Some("should-not-land-here".into()),
        ..BookmarkArg::default()
    })
    .unwrap_err();
    assert!(err.contains("set_secret"));

    dispatch(BookmarkArg {
        action: Some("set_secret".into()),
        id: Some(id.clone()),
        secret: Some("jwt-value".into()),
        api_key_env: Some("ALA_JWT".into()),
        ..BookmarkArg::default()
    })
    .unwrap();
    let listed = dispatch(BookmarkArg {
        action: Some("list".into()),
        ..BookmarkArg::default()
    })
    .unwrap();
    let text = listed.to_string();
    assert!(!text.contains("jwt-value"));
    assert_eq!(listed["items"][0]["secret_present"], true);
    let bookmarks = fs::read_to_string(
        Path::new(std::env::var("SYNTH_BOOKMARK_ROOT").unwrap().as_str())
            .join(".synth/bookmarks.json"),
    )
    .unwrap();
    assert!(!bookmarks.contains("jwt-value"));
    let gi = fs::read_to_string(
        Path::new(std::env::var("SYNTH_BOOKMARK_ROOT").unwrap().as_str())
            .join(".synth/.gitignore"),
    )
    .unwrap();
    assert!(gi.contains("secrets.json"));
}
