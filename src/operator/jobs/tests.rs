// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

struct Guard {
    bookmark: PathBuf,
    input: PathBuf,
    output: PathBuf,
    _lock: std::sync::MutexGuard<'static, ()>,
}
impl Guard {
    fn new() -> Self {
        let lock = crate::operator::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let stamp = format!(
            "{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        );
        let bookmark = std::env::temp_dir().join(format!("synth-jobs-{stamp}"));
        let input = std::env::temp_dir().join(format!("synth-jobs-in-{stamp}"));
        let output = std::env::temp_dir().join(format!("synth-jobs-out-{stamp}"));
        fs::create_dir_all(&bookmark).unwrap();
        fs::create_dir_all(&input).unwrap();
        fs::create_dir_all(&output).unwrap();
        std::env::set_var("SYNTH_BOOKMARK_ROOT", bookmark.to_str().unwrap());
        std::env::set_var("SYNTH_INPUT_ROOT", input.to_str().unwrap());
        std::env::set_var("SYNTH_OUTPUT_ROOT", output.to_str().unwrap());
        Self {
            bookmark,
            input,
            output,
            _lock: lock,
        }
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        std::env::remove_var("SYNTH_BOOKMARK_ROOT");
        std::env::remove_var("SYNTH_INPUT_ROOT");
        std::env::remove_var("SYNTH_OUTPUT_ROOT");
        let _ = fs::remove_dir_all(&self.bookmark);
        let _ = fs::remove_dir_all(&self.input);
        let _ = fs::remove_dir_all(&self.output);
    }
}

fn serve_ttl(body: &'static [u8]) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 2048];
        let _ = stream.read(&mut buf);
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/turtle\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(body);
    });
    format!("http://127.0.0.1:{}", addr.port())
}

#[test]
fn iso8601_unix_epoch() {
    assert_eq!(iso8601_utc(0), "1970-01-01T00:00:00Z");
    assert_eq!(iso8601_utc(1_700_000_000), "2023-11-14T22:13:20Z");
}

#[test]
fn compile_local_turtle_wraps_prov_and_seals_q42() {
    let g = Guard::new();
    fs::write(
        g.input.join("taxon.ttl"),
        b"@prefix ex: <http://example.org/> .\nex:Corymbia a ex:Taxon .\n",
    )
    .unwrap();
    let added = dispatch(JobArg {
        action: Some("add".into()),
        id: Some("local-taxon".into()),
        kind: Some("compile".into()),
        source_path: Some("taxon.ttl".into()),
        title: Some("Local taxon".into()),
        out_q42: Some("taxon-job.q42".into()),
        ..JobArg::default()
    })
    .unwrap();
    assert_eq!(added["item"]["kind"], "compile");
    let ran = dispatch(JobArg {
        action: Some("run".into()),
        id: Some("local-taxon".into()),
        ..JobArg::default()
    })
    .unwrap();
    assert_eq!(ran["ok"], true);
    assert!(ran["quin_count"].as_u64().unwrap() >= 1);
    let wrap = fs::read_to_string(Path::new(ran["wrap"].as_str().unwrap())).unwrap();
    assert!(wrap.contains("prov:wasGeneratedBy"));
    assert!(wrap.contains("dct:source"));
    assert!(
        ran["source_url"].as_str().unwrap().starts_with("file:///"),
        "local snapshot IRI must be a file URL, got {}",
        ran["source_url"]
    );
    assert!(
        !ran["source_url"].as_str().unwrap().contains('?'),
        "Windows UNC prefix must not leak into the file URL"
    );
    assert!(Path::new(ran["q42"].as_str().unwrap()).is_file());
    assert!(g.output.join("taxon-job.q42").is_file());
    let listed = dispatch(JobArg {
        action: Some("list".into()),
        ..JobArg::default()
    })
    .unwrap();
    assert_eq!(listed["count"], 1);
    assert_eq!(listed["items"][0]["enabled"], false);
}

#[test]
fn ingest_fetches_loopback_turtle_and_scheduler_due_runs() {
    let _g = Guard::new();
    let body: &'static [u8] =
        b"@prefix ex: <http://example.org/> .\nex:Source a ex:Ontology .\n";
    let url = serve_ttl(body);
    let added = dispatch(JobArg {
        action: Some("add".into()),
        id: Some("loopback-ont".into()),
        kind: Some("ingest".into()),
        url: Some(url),
        title: Some("Loopback ontology".into()),
        interval_secs: Some(0),
        ..JobArg::default()
    })
    .unwrap();
    assert_eq!(added["ok"], true);
    let due = dispatch(JobArg {
        action: Some("run_due".into()),
        ..JobArg::default()
    })
    .unwrap();
    assert_eq!(due["due"], 1);
    assert_eq!(due["ran"][0]["ok"], true);
    assert!(due["ran"][0]["sha256"].as_str().unwrap().len() == 64);
    let again = dispatch(JobArg {
        action: Some("run_due".into()),
        ..JobArg::default()
    })
    .unwrap();
    assert_eq!(again["due"], 0);
}

#[test]
fn secret_query_param_is_rejected_on_add() {
    let _g = Guard::new();
    let err = dispatch(JobArg {
        action: Some("add".into()),
        url: Some("https://example.org/data.ttl?api_key=leak".into()),
        ..JobArg::default()
    })
    .unwrap_err();
    assert!(err.contains("credential"));
}
