// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Codebase inventory, tree-sitter extraction, RDF graph emission, call resolution,
//! cross-library comparison, documentation generation, and exposure auditing.

pub mod extract;

#[path = "core/collect.rs"]
pub mod collect;
#[path = "core/compare.rs"]
pub mod compare;
#[path = "core/docs.rs"]
pub mod docs;
#[path = "core/domains.rs"]
pub mod domains;
#[path = "core/exposure.rs"]
pub mod exposure;
#[path = "core/hash.rs"]
pub mod hash;
#[path = "core/inventory.rs"]
pub mod inventory;
#[path = "core/manifest.rs"]
pub mod manifest;
#[path = "core/model.rs"]
pub mod model;
#[path = "core/read_source.rs"]
pub mod read_source;
#[path = "core/resolve.rs"]
pub mod resolve;
#[path = "core/scan.rs"]
pub mod scan;
#[path = "core/spec_graph.rs"]
pub mod spec_graph;

pub use compare::{
    collect_functions, compare, compare_turtle, gaps_n3, gaps_sparql, gaps_turtle, FnRef,
    GapReport, LibFns,
};
pub use domains::{classify, load_domains, load_domains_str, Domain};
pub use exposure::{
    run_exposure_audit, ExposureBucket, ExposureConfig, ExposureReport, ModuleExposureSummary,
    SubstantiveFnGap,
};
pub use inventory::build_inventory;
pub use manifest::{load_manifest, manifest_to_turtle, write_manifest};
pub use model::{DirEntry, FileEntry, FileStatus, Language, Manifest};
pub use read_source::read_source;
pub use scan::{canonical_iri, graph_path_for, lib_iri, scan_files, ScanFilter, ScanReport};
pub use spec_graph::{
    SpecActorKind, SpecDiff, SpecDriftFinding, SpecGraph, SpecNode, SpecRevision, SpecRevisionKind,
};

/// Bundled default domains ontology (canonical line-subset Turtle).
pub const DEFAULT_DOMAINS: &str = include_str!("../../ontology/domains.ttl");

/// Load domains ontology from an explicit path, CWD `ontology/domains.ttl`, or bundled default.
pub fn load_domains_or_default(flag: Option<&std::path::Path>) -> anyhow::Result<Vec<Domain>> {
    if let Some(p) = flag {
        return load_domains(p);
    }
    let cwd_default = std::path::Path::new("ontology/domains.ttl");
    if cwd_default.exists() {
        return load_domains(cwd_default);
    }
    domains::load_domains_str(DEFAULT_DOMAINS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_domains_or_default_is_concurrent_and_in_memory() {
        let handles: Vec<_> = (0..8)
            .map(|_| std::thread::spawn(|| load_domains_or_default(None).unwrap().len()))
            .collect();
        let counts: Vec<usize> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        assert!(counts.iter().all(|&c| c > 0 && c == counts[0]));
    }
}
