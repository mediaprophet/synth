// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Stage 1: Lift `.hmc`, `.10d`, `.q42`, `.vibe`, `yaml-ld-q42`, directories,
//! and `AuditReceipt` values into named, blank-node-free `AuditFact`s.

use std::io::Read;
use std::path::Path;

use anyhow::Result;

use crate::browser::preflight::{
    inspect_10d_file, inspect_emf_file, inspect_hmc_file, inspect_n3_ttl_shex_file,
    inspect_q42_file, inspect_qac_file, inspect_vibe_file, inspect_yaml_ld_file, scan_hygiene,
};
use crate::codebase::extract::vibe_lang::extract_vibe;
use crate::conformance::dossier::{inspect_dossier_file, lift_dossier_facts};
use crate::conformance::graph::{AuditFact, AuditGraphSession};
use crate::rdf::slugify;
use crate::vibe_host::AUDIT_CAPABILITIES;
use crate::vibe_runner::AuditReceipt;

const MAX_DIR_DEPTH: usize = 16;
const MAX_DIR_FILES: usize = 1024;
const MAX_10D_VOCAB_SCAN_BYTES: u64 = 64 * 1024 * 1024;
const SKIP_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "target-prod",
    "target-studio",
    "_swarm",
];
const LIFT_EXTS: &[&str] = &[
    "hmc", "10d", "q42", "emf", "qac", "vibe", "yaml", "yml", "n3", "ttl", "shex", "json",
];

fn iri_for_path(prefix: &str, path: &Path) -> String {
    format!("urn:synth-audit:{prefix}:{}", slugify(&path.display().to_string()))
}

fn count_ascii_case_insensitive(haystack: &[u8], needle_lower: &[u8]) -> i64 {
    if needle_lower.is_empty() || haystack.len() < needle_lower.len() {
        return 0;
    }
    let mut count = 0i64;
    let mut i = 0usize;
    let last = haystack.len() - needle_lower.len();
    while i <= last {
        let mut matched = true;
        for (j, &nb) in needle_lower.iter().enumerate() {
            if haystack[i + j].to_ascii_lowercase() != nb {
                matched = false;
                break;
            }
        }
        if matched {
            count += 1;
            i += needle_lower.len();
        } else {
            i += 1;
        }
    }
    count
}

fn scan_10d_prohibited_vocab_count(path: &Path) -> i64 {
    let Ok(file) = std::fs::File::open(path) else {
        return 0;
    };
    let mut buf = Vec::new();
    if file.take(MAX_10D_VOCAB_SCAN_BYTES).read_to_end(&mut buf).is_err() {
        return 0;
    }
    let needle = format!("{}{}", "sov", "ereign");
    count_ascii_case_insensitive(&buf, needle.as_bytes())
}

fn collect_liftable_files(
    dir: &Path,
    depth: usize,
    out: &mut Vec<std::path::PathBuf>,
) -> Result<()> {
    if depth > MAX_DIR_DEPTH || out.len() >= MAX_DIR_FILES {
        return Ok(());
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(());
    };
    let mut children: Vec<std::path::PathBuf> = entries
        .filter_map(|e| e.ok().map(|de| de.path()))
        .collect();
    children.sort();
    for child in children {
        if out.len() >= MAX_DIR_FILES {
            break;
        }
        let Ok(meta) = std::fs::symlink_metadata(&child) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            let name = child.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if SKIP_DIRS.contains(&name) {
                continue;
            }
            collect_liftable_files(&child, depth + 1, out)?;
        } else if meta.is_file() {
            let ext = child
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if LIFT_EXTS.contains(&ext.as_str()) {
                out.push(child);
            }
        }
    }
    Ok(())
}

fn has_license_marker(text: &str) -> bool {
    text.contains("CC BY-NC-ND")
        || text.contains("SPDX-License-Identifier")
        || text.contains("Copyright (c)")
}

fn lift_single_file_into(path: &Path, session: &mut AuditGraphSession) -> Result<String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let node = match ext.as_str() {
        "hmc" => {
            let r = inspect_hmc_file(path)?;
            let id = iri_for_path("hmc", path);
            session.stage_all([
                AuditFact::iri(&id, "a", "qdb:ChronicleContainer"),
                AuditFact::iri(&id, "qdb:containerFormat", "qfmt:HMC_HypermediaContainer"),
                AuditFact::bool_lit(&id, "audit:crc32cValid", r.crc32c_valid),
                AuditFact::bool_lit(&id, "audit:hasOntologicalIndex", r.has_ontological_index),
                AuditFact::bool_lit(&id, "audit:hasManifestQ42V2", r.has_manifest_q42),
                AuditFact::bool_lit(&id, "audit:hasQ42ProvenanceVault", r.has_q42_entry),
                AuditFact::bool_lit(&id, "audit:hasM64Entry", r.has_m64_entry),
                AuditFact::bool_lit(&id, "audit:hasEmfEntry", r.has_emf_entry),
                AuditFact::bool_lit(&id, "audit:hasQacEntry", r.has_qac_entry),
                AuditFact::bool_lit(&id, "audit:hasVibeEntry", r.has_vibe_entry),
                AuditFact::bool_lit(&id, "audit:has10dEntry", r.has_10d_entry),
                AuditFact::int_lit(&id, "audit:uncookedRasterCount", r.uncooked_rasters.len() as i64),
                AuditFact::int_lit(&id, "audit:embeddedViolationCount", r.embedded_violations.len() as i64),
                AuditFact::int_lit(&id, "audit:entryCount", r.entry_count as i64),
                AuditFact::bool_lit(&id, "audit:valid", r.valid),
            ]).map_err(anyhow::Error::msg)?;
            if r.has_ontological_index {
                let idx_iri = iri_for_path("ontological-index", path);
                session
                    .stage(AuditFact::iri(&id, "qhmc:hasOntologicalIndex", &idx_iri))
                    .map_err(anyhow::Error::msg)?;
            }
            if r.has_q42_entry {
                let weave_iri = format!("{id}:weave");
                session
                    .stage_all([
                        AuditFact::lit(
                            &id,
                            "qdb:verifyGraphDigest",
                            format!("crc32c_valid={};entries={}", r.crc32c_valid, r.entry_count),
                        ),
                        AuditFact::iri(&id, "qdb:encapsulatesWeave", &weave_iri),
                        AuditFact::iri(&weave_iri, "a", "qdb:CausalTemporalWeave"),
                        AuditFact::iri(&weave_iri, "qdb:nquinHypergraph", &format!("{id}:q42")),
                    ])
                    .map_err(anyhow::Error::msg)?;
                if r.has_vibe_entry {
                    session
                        .stage(AuditFact::iri(
                            &weave_iri,
                            "vibe:hasPulseHandler",
                            &format!("{id}:vibe"),
                        ))
                        .map_err(anyhow::Error::msg)?;
                }
            }
            if r.has_manifest_q42 {
                session
                    .stage(AuditFact::iri(
                        &id,
                        "qdb:infosphereContextLayers",
                        &format!("{id}:layers"),
                    ))
                    .map_err(anyhow::Error::msg)?;
            }
            if r.has_10d_entry {
                session
                    .stage(AuditFact::iri(
                        &id,
                        "qdb:primaryArchivalAssets",
                        &format!("{id}:10d"),
                    ))
                    .map_err(anyhow::Error::msg)?;
            }
            if r.has_10d_entry && r.has_m64_entry && r.has_q42_entry {
                let place_iri = format!("{id}:place");
                let form_iri = format!("{id}:form");
                session
                    .stage_all([
                        AuditFact::iri(&id, "qdb:encapsulatesPlace", &place_iri),
                        AuditFact::iri(&place_iri, "a", "qdb:CharacterizedPlace"),
                        AuditFact::lit(&place_iri, "qdb:temporalHorizon", "1788/2050"),
                        AuditFact::iri(&place_iri, "qdb:epistemicFrames", &format!("{id}:frame")),
                        AuditFact::iri(&place_iri, "qdb:containsEntity", &form_iri),
                        AuditFact::iri(&place_iri, "qdb:hasEnvironmentalField", &format!("{id}:env")),
                        AuditFact::iri(&form_iri, "a", "poiesis:BiosphereModelForm"),
                        AuditFact::iri(&form_iri, "qdb:hasSpatialTensor", &format!("{id}:10d")),
                        AuditFact::iri(&form_iri, "qdb:hasMatterProfile", &format!("{id}:m64")),
                        AuditFact::iri(&form_iri, "qdb:hasProvenanceNquin", &format!("{id}:q42")),
                        AuditFact::iri(
                            &form_iri,
                            "qprod:commonsMaturityTier",
                            "qprod:M1_StructurallyAndCohortParameterized",
                        ),
                        AuditFact::lit(
                            &form_iri,
                            "qdb:epistemicAttestationLevel",
                            "ecological-baseline",
                        ),
                    ])
                    .map_err(anyhow::Error::msg)?;
                if r.has_emf_entry {
                    session
                        .stage(AuditFact::iri(
                            &form_iri,
                            "qdb:hasWaveProfiles",
                            &format!("{id}:emf"),
                        ))
                        .map_err(anyhow::Error::msg)?;
                }
            }
            for v in &r.violations {
                session.stage(AuditFact::lit(&id, "audit:violation", v)).map_err(anyhow::Error::msg)?;
            }
            for v in &r.embedded_violations {
                session.stage(AuditFact::lit(&id, "audit:embeddedViolation", v)).map_err(anyhow::Error::msg)?;
            }
            id
        }
        "10d" => {
            let r = inspect_10d_file(path)?;
            let prohib = scan_10d_prohibited_vocab_count(path);
            let id = iri_for_path("10d", path);
            session.stage_all([
                AuditFact::iri(&id, "a", "qdb:Container10d"),
                AuditFact::iri(&id, "a", "qdb:LicensedArtifact"),
                AuditFact::bool_lit(&id, "audit:hasHolo0x0306", r.has_holo_0x0306),
                AuditFact::bool_lit(&id, "audit:hasMat5", r.has_mat5),
                AuditFact::bool_lit(&id, "audit:materialTextured", r.material_textured),
                AuditFact::bool_lit(&id, "audit:hasSkl2", r.has_skl2),
                AuditFact::bool_lit(&id, "audit:zeroedMetricDescriptor", r.zeroed_metric_descriptor),
                AuditFact::int_lit(&id, "audit:txvrRecords", r.txvr_records as i64),
                AuditFact::bool_lit(&id, "audit:hasProvenanceSection", r.provenance_magic.is_some()),
                AuditFact::int_lit(&id, "audit:prohibitedVocabCount", prohib),
                AuditFact::lit(&id, "audit:nonRenderRatio", r.non_render_ratio.to_string()),
                AuditFact::bool_lit(&id, "audit:valid", r.valid),
            ]).map_err(anyhow::Error::msg)?;
            for v in &r.violations {
                session.stage(AuditFact::lit(&id, "audit:violation", v)).map_err(anyhow::Error::msg)?;
            }
            id
        }
        "q42" => {
            let r = inspect_q42_file(path)?;
            let id = iri_for_path("q42", path);
            session.stage_all([
                AuditFact::iri(&id, "a", "qdb:Q42Volume"),
                AuditFact::bool_lit(&id, "audit:valid", r.valid),
                AuditFact::bool_lit(&id, "audit:exceedsSentinel", r.exceeds_sentinel),
            ]).map_err(anyhow::Error::msg)?;
            for v in &r.violations {
                session.stage(AuditFact::lit(&id, "audit:violation", v)).map_err(anyhow::Error::msg)?;
            }
            id
        }
        "vibe" => {
            let r = inspect_vibe_file(path)?;
            let text = std::fs::read_to_string(path).unwrap_or_default();
            let id = iri_for_path("vibe", path);
            let diag_count = r.violations.len() as i64;
            let mut unresolved_caps = 0i64;
            if r.valid {
                for sym in extract_vibe(&text) {
                    if sym.kind == "capability_invoke" {
                        let invalid_name = sym.name.is_empty() || !sym.name.contains('.');
                        let unknown_audit = sym.name.starts_with("audit.")
                            && !AUDIT_CAPABILITIES.iter().any(|(cap, _)| *cap == sym.name);
                        if invalid_name || unknown_audit {
                            unresolved_caps += 1;
                            session
                                .stage(AuditFact::lit(&id, "audit:unresolvedCapability", &sym.name))
                                .map_err(anyhow::Error::msg)?;
                        }
                    }
                }
            }
            session.stage_all([
                AuditFact::iri(&id, "a", "vibe:ScriptArtifact"),
                AuditFact::int_lit(&id, "audit:vibeDiagnosticCount", diag_count),
                AuditFact::int_lit(&id, "audit:unresolvedCapabilityCount", unresolved_caps),
                AuditFact::bool_lit(&id, "audit:valid", r.valid && unresolved_caps == 0),
            ]).map_err(anyhow::Error::msg)?;
            for v in &r.violations {
                session.stage(AuditFact::lit(&id, "audit:violation", v)).map_err(anyhow::Error::msg)?;
            }
            id
        }
        "yaml" | "yml" => {
            let r = inspect_yaml_ld_file(path)?;
            let id = iri_for_path("yaml", path);
            let prohib = r.violations.iter().filter(|v| v.contains("prohibited")).count() as i64;
            session.stage_all([
                AuditFact::iri(&id, "a", "qdb:LicensedArtifact"),
                AuditFact::bool_lit(&id, "audit:hasProvenanceSection", r.valid),
                AuditFact::int_lit(&id, "audit:prohibitedVocabCount", prohib),
                AuditFact::bool_lit(&id, "audit:valid", r.valid),
            ]).map_err(anyhow::Error::msg)?;
            for v in &r.violations {
                session.stage(AuditFact::lit(&id, "audit:violation", v)).map_err(anyhow::Error::msg)?;
            }
            id
        }
        "emf" => {
            let r = inspect_emf_file(path)?;
            let id = iri_for_path("emf", path);
            session.stage_all([
                AuditFact::iri(&id, "a", "qdb:EmfWaveProfile"),
                AuditFact::bool_lit(&id, "audit:hasValidEmfProfile", r.valid),
                AuditFact::bool_lit(&id, "audit:valid", r.valid),
                AuditFact::int_lit(&id, "audit:entryCount", r.entry_count as i64),
            ]).map_err(anyhow::Error::msg)?;
            if let Some(cls) = &r.epistemic_class {
                session
                    .stage(AuditFact::lit(&id, "audit:emfEpistemicClass", cls))
                    .map_err(anyhow::Error::msg)?;
            }
            for v in &r.violations {
                session.stage(AuditFact::lit(&id, "audit:violation", v)).map_err(anyhow::Error::msg)?;
            }
            id
        }
        "qac" => {
            let r = inspect_qac_file(path)?;
            let id = iri_for_path("qac", path);
            session.stage_all([
                AuditFact::iri(&id, "a", "qdb:QacAudioProfile"),
                AuditFact::bool_lit(&id, "audit:valid", r.valid),
                AuditFact::int_lit(&id, "audit:entryCount", r.entry_count as i64),
            ]).map_err(anyhow::Error::msg)?;
            for v in &r.violations {
                session.stage(AuditFact::lit(&id, "audit:violation", v)).map_err(anyhow::Error::msg)?;
            }
            id
        }
        "json" => {
            let fname = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if fname.contains("claims") {
                let r = inspect_dossier_file(path)?;
                lift_dossier_facts(&r, session).map_err(anyhow::Error::msg)?
            } else {
                iri_for_path("json", path)
            }
        }
        "n3" | "ttl" | "shex" => {
            let r = inspect_n3_ttl_shex_file(path)?;
            let id = iri_for_path("rdf", path);
            let text = std::fs::read_to_string(path).unwrap_or_default();
            session.stage(AuditFact::iri(&id, "a", "qdb:OntologyDocument")).map_err(anyhow::Error::msg)?;
            session.stage(AuditFact::bool_lit(&id, "audit:valid", r.valid)).map_err(anyhow::Error::msg)?;
            for bad in ["owl:Thing", "owl#Thing", "owl:sameAs", "owl#sameAs"] {
                if text.contains(bad) {
                    session.stage(AuditFact::iri(&id, "owl:forbiddenRef", bad)).map_err(anyhow::Error::msg)?;
                }
            }
            for v in &r.violations {
                session.stage(AuditFact::lit(&id, "audit:violation", v)).map_err(anyhow::Error::msg)?;
            }
            id
        }
        _ => {
            let findings = scan_hygiene(path);
            let text = std::fs::read_to_string(path).unwrap_or_default();
            let id = iri_for_path("file", path);
            session.stage(AuditFact::iri(&id, "a", "qdb:LicensedArtifact")).map_err(anyhow::Error::msg)?;
            session.stage(AuditFact::bool_lit(&id, "audit:hasProvenanceSection", has_license_marker(&text))).map_err(anyhow::Error::msg)?;
            session.stage(
                AuditFact::int_lit(
                    &id,
                    "audit:prohibitedVocabCount",
                    findings.iter().filter(|f| f.rule == "prohibited_autonomy_vocabulary").count() as i64,
                ),
            ).map_err(anyhow::Error::msg)?;
            session.stage(AuditFact::bool_lit(&id, "audit:valid", findings.is_empty())).map_err(anyhow::Error::msg)?;
            id
        }
    };
    Ok(node)
}

/// Lift any file or directory target into Stage 1 facts inside `session`.
pub fn lift_path_into(path: &Path, session: &mut AuditGraphSession) -> Result<String> {
    if path.is_dir() {
        let node = iri_for_path("dir", path);
        let mut files = Vec::new();
        collect_liftable_files(path, 0, &mut files)?;
        for child in &files {
            let _ = lift_single_file_into(child, session)?;
        }
        let findings = scan_hygiene(path);
        let prohib_count = findings
            .iter()
            .filter(|f| f.rule == "prohibited_autonomy_vocabulary")
            .count() as i64;
        session.stage(AuditFact::iri(&node, "a", "audit:HygieneTarget")).map_err(anyhow::Error::msg)?;
        session.stage(AuditFact::int_lit(&node, "audit:prohibitedVocabCount", prohib_count)).map_err(anyhow::Error::msg)?;
        session.stage(AuditFact::int_lit(&node, "audit:hygieneFindingCount", findings.len() as i64)).map_err(anyhow::Error::msg)?;
        for f in &findings {
            session.stage(AuditFact::lit(&node, "audit:hygieneRule", &f.rule)).map_err(anyhow::Error::msg)?;
        }
        let has_license = path.join("LICENSE").is_file() || path.join("LICENSE-QUALIA").is_file();
        if prohib_count > 0 || files.is_empty() {
            session.stage(AuditFact::iri(&node, "a", "qdb:LicensedArtifact")).map_err(anyhow::Error::msg)?;
            session.stage(AuditFact::bool_lit(&node, "audit:hasProvenanceSection", has_license)).map_err(anyhow::Error::msg)?;
        }
        session.commit().map_err(anyhow::Error::msg)?;
        return Ok(node);
    }

    let node = lift_single_file_into(path, session)?;
    session.commit().map_err(anyhow::Error::msg)?;
    Ok(node)
}

/// Lift an `AuditReceipt` into Stage 1 facts inside `session`.
pub fn lift_receipt_into(receipt: &AuditReceipt, session: &mut AuditGraphSession) -> Result<String> {
    let id = format!("urn:synth-audit:receipt:{}", slugify(&receipt.name));
    session.stage_all([
        AuditFact::iri(&id, "a", "audit:SynthAuditRun"),
        AuditFact::lit(&id, "audit:name", &receipt.name),
        AuditFact::lit(&id, "audit:humanReviewStatus", &receipt.human_review_status),
        AuditFact::bool_lit(&id, "audit:passed", receipt.passed),
        AuditFact::int_lit(&id, "audit:assertionsPassed", receipt.assertions_passed as i64),
        AuditFact::int_lit(&id, "audit:stepCount", receipt.steps.len() as i64),
        AuditFact::int_lit(&id, "audit:softCheckFailedCount", receipt.soft_checks.iter().filter(|c| !c.passed).count() as i64),
    ]).map_err(anyhow::Error::msg)?;
    if let Some(f) = &receipt.structured_failure {
        session.stage(AuditFact::lit(&id, "audit:failureCategory", &f.category)).map_err(anyhow::Error::msg)?;
        session.stage(AuditFact::lit(&id, "audit:failureMessage", &f.message)).map_err(anyhow::Error::msg)?;
    }
    session.commit().map_err(anyhow::Error::msg)?;
    Ok(id)
}
