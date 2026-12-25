// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Cross-host, ontology, and scoped resource delivery regressions; native GPU review is separate.
use super::*;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

mod admission;
mod catalogue_part1;
mod catalogue_part2;
mod ontology_tests;

pub(super) struct Fixture(pub(super) PathBuf);

impl Fixture {
    pub(super) fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "synth-interface-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }

    pub(super) fn backend(&self) -> StandaloneSynthMcp {
        StandaloneSynthMcp::default()
            .with_input_root(&self.0)
            .unwrap()
            .with_output_root(NativeOutputRoot::admit(&self.0).unwrap())
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) const SOURCE: &str =
    r#"let mut asset = { files: [{ key: "note.txt", kind: "txt", text: "native-root" }] };"#;

pub(super) fn unique_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "synth-mcp-out-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&path).unwrap();
    path
}

pub(super) const PACKING_MORPHISMS: &[&str] = &[
    "hypermedia.radiance.pack_sprite_sheet",
    "hypermedia.radiance.pack_nine_slice",
    "hypermedia.surface.pack_pbr_set",
];

pub(super) fn packing_ids_present(operations: &[Value]) -> bool {
    PACKING_MORPHISMS.iter().all(|id| {
        operations.iter().any(|op| op["id"].as_str() == Some(*id))
    })
}
