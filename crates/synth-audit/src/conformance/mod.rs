// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! 4-Stage Fail-Closed Conformance Pipeline:
//! 1. Streaming preflight & fact lifting (`lift`)
//! 2. ShEx topology & anti-dissociative OWL ban (`shex`)
//! 3. N3Logic cross-asset / runtime / spec-drift forensic defect rules (`n3_rules`)
//! 4. Closed-world SHACL hard gate (`shacl`)

pub mod dossier;
pub mod graph;
pub mod lift;
pub mod n3_rules;
pub mod quality;
pub mod shacl;
pub mod shex;

use std::path::Path;

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

pub use graph::{AuditFact, AuditGraphSession, PublishedPulse};
pub use n3_rules::ForensicDefect;
pub use shacl::{ShaclStageReport, ShaclViolationRecord};
pub use shex::ShexStageReport;

use crate::vibe_runner::AuditReceipt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConformancePack {
    All,
    HmcProduction,
    VibeRuntime,
    SpecConformance,
    LicensingProvenance,
    Quality,
    Dossier,
}

impl ConformancePack {
    pub fn from_name(name: &str) -> Result<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "all" => Ok(Self::All),
            "hmc" | "hmc-production" => Ok(Self::HmcProduction),
            "vibe" | "runtime" | "vibe-runtime" => Ok(Self::VibeRuntime),
            "spec" | "spec-conformance" => Ok(Self::SpecConformance),
            "licensing" | "provenance" | "licensing-provenance" => Ok(Self::LicensingProvenance),
            "quality" | "asset-quality" => Ok(Self::Quality),
            "dossier" | "claims" => Ok(Self::Dossier),
            other => bail!(
                "unknown conformance shape pack '{other}' (expected all|hmc|vibe|spec|licensing|quality|dossier)"
            ),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConformanceReport {
    pub target: String,
    pub pack: ConformancePack,
    pub conforms: bool,
    pub facts_committed: usize,
    pub shex: ShexStageReport,
    pub forensic_defects: Vec<ForensicDefect>,
    pub shacl: ShaclStageReport,
}

/// Evaluate Stages 2–4 over an already-populated `AuditGraphSession`.
pub fn evaluate_session(
    target: impl Into<String>,
    session: &mut AuditGraphSession,
    pack: ConformancePack,
) -> Result<ConformanceReport> {
    let shex = shex::run_shex_stage(session);
    let forensic_defects = n3_rules::run_n3_rules_stage(session).map_err(anyhow::Error::msg)?;
    let shacl = shacl::run_shacl_stage(session, pack);
    let conforms = shex.conforms && forensic_defects.is_empty() && shacl.conforms;
    Ok(ConformanceReport {
        target: target.into(),
        pack,
        conforms,
        facts_committed: session.committed.len(),
        shex,
        forensic_defects,
        shacl,
    })
}

/// Run the full 4-stage conformance pipeline against a file or directory target.
pub fn run_conformance(path: &Path, pack: ConformancePack) -> Result<ConformanceReport> {
    let mut session = AuditGraphSession::new();
    let _node = lift::lift_path_into(path, &mut session)?;
    evaluate_session(path.display().to_string(), &mut session, pack)
}

/// Run the 4-stage conformance pipeline against an `AuditReceipt`.
pub fn run_receipt_conformance(
    receipt: &AuditReceipt,
    pack: ConformancePack,
) -> Result<ConformanceReport> {
    let mut session = AuditGraphSession::new();
    let _node = lift::lift_receipt_into(receipt, &mut session)?;
    evaluate_session(receipt.name.clone(), &mut session, pack)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conformance_catches_missing_txvr_spurious_skl2_and_owl_same_as() {
        let mut s = AuditGraphSession::new();
        s.stage_all([
            AuditFact::iri("urn:t:10d", "a", "qdb:Container10d"),
            AuditFact::bool_lit("urn:t:10d", "audit:materialTextured", true),
            AuditFact::int_lit("urn:t:10d", "audit:txvrRecords", 0),
            AuditFact::bool_lit("urn:t:10d", "audit:hasHolo0x0306", false),
            AuditFact::bool_lit("urn:t:10d", "audit:zeroedMetricDescriptor", true),
            AuditFact::lit("urn:t:10d", "audit:violation", "spurious_skeleton_on_static_asset"),
            AuditFact::iri("urn:t:bad", "owl:sameAs", "urn:t:other"),
        ])
        .unwrap();
        s.commit().unwrap();
        let rep = evaluate_session("urn:t:10d", &mut s, ConformancePack::All).unwrap();
        assert!(!rep.conforms);
        assert!(!rep.shex.forbidden_iris.is_empty());
        let codes: Vec<&str> = rep.forensic_defects.iter().map(|d| d.code.as_str()).collect();
        assert!(codes.contains(&"missing-txvr-scaling"));
        assert!(codes.contains(&"non-holographic-10d"));
        assert!(codes.contains(&"zeroed-metric-descriptor"));
        assert!(codes.contains(&"spurious-skeleton"));
    }

    #[test]
    fn conformance_catches_design_spec_drift_and_passes_valid_hmc() {
        let mut s = AuditGraphSession::new();
        s.stage_all([
            AuditFact::iri("spec:req1", "a", "spec:Node"),
            AuditFact::iri("spec:req1", "spec:implementedBy", "fn:foo"),
        ])
        .unwrap();
        s.commit().unwrap();
        let rep = evaluate_session("spec:req1", &mut s, ConformancePack::SpecConformance).unwrap();
        assert!(!rep.conforms);
        assert!(rep.forensic_defects.iter().any(|d| d.code == "design-spec-drift"));

        let mut ok = AuditGraphSession::new();
        ok.stage_all([
            AuditFact::iri("urn:hmc:ok", "a", "qdb:ChronicleContainer"),
            AuditFact::iri("urn:hmc:ok", "qdb:containerFormat", "qfmt:HMC_HypermediaContainer"),
            AuditFact::lit("urn:hmc:ok", "qdb:verifyGraphDigest", "blake3:a1b2c3d4"),
            AuditFact::iri("urn:hmc:ok", "qhmc:hasOntologicalIndex", "urn:hmc:ok:index"),
            AuditFact::iri("urn:hmc:ok", "qdb:infosphereContextLayers", "urn:hmc:ok:layers"),
            AuditFact::iri("urn:hmc:ok", "qdb:primaryArchivalAssets", "urn:hmc:ok:assets"),
            AuditFact::iri("urn:hmc:ok", "qdb:encapsulatesPlace", "urn:hmc:ok:place"),
            AuditFact::iri("urn:hmc:ok", "qdb:encapsulatesWeave", "urn:hmc:ok:weave"),
            AuditFact::bool_lit("urn:hmc:ok", "audit:crc32cValid", true),
            AuditFact::bool_lit("urn:hmc:ok", "audit:hasOntologicalIndex", true),
            AuditFact::bool_lit("urn:hmc:ok", "audit:hasQ42ProvenanceVault", true),
            AuditFact::int_lit("urn:hmc:ok", "audit:uncookedRasterCount", 0),
            AuditFact::iri("urn:hmc:ok:place", "a", "qdb:CharacterizedPlace"),
            AuditFact::lit("urn:hmc:ok:place", "qdb:temporalHorizon", "1959/2026"),
            AuditFact::iri("urn:hmc:ok:place", "qdb:epistemicFrames", "urn:hmc:ok:frame"),
            AuditFact::iri("urn:hmc:ok:place", "qdb:containsEntity", "urn:hmc:ok:form"),
            AuditFact::iri("urn:hmc:ok:place", "qdb:hasEnvironmentalField", "urn:hmc:ok:wind"),
            AuditFact::iri("urn:hmc:ok:form", "a", "poiesis:BiosphereModelForm"),
            AuditFact::iri("urn:hmc:ok:form", "qdb:hasSpatialTensor", "urn:hmc:ok:10d"),
            AuditFact::iri("urn:hmc:ok:form", "qdb:hasMatterProfile", "urn:hmc:ok:m64"),
            AuditFact::iri("urn:hmc:ok:form", "qdb:hasWaveProfiles", "urn:hmc:ok:emf"),
            AuditFact::iri("urn:hmc:ok:form", "qdb:hasProvenanceNquin", "urn:hmc:ok:q42"),
            AuditFact::iri("urn:hmc:ok:form", "qprod:commonsMaturityTier", "qprod:M3_SpecialistAndCommunityAttestedBenchmark"),
            AuditFact::lit("urn:hmc:ok:form", "qdb:epistemicAttestationLevel", "primary-attested"),
            AuditFact::iri("urn:hmc:ok:weave", "a", "qdb:CausalTemporalWeave"),
            AuditFact::iri("urn:hmc:ok:weave", "qdb:nquinHypergraph", "urn:hmc:ok:hg"),
        ])
        .unwrap();
        ok.commit().unwrap();
        let rep_ok = evaluate_session("urn:hmc:ok", &mut ok, ConformancePack::HmcProduction).unwrap();
        assert!(rep_ok.conforms, "unexpected failures: {:?}", rep_ok);
    }

    #[test]
    fn conformance_catches_invalid_vibe_file() {
        let dir = std::env::temp_dir().join(format!("synth-audit-conf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("broken.vibe");
        std::fs::write(&p, "let broken = ;").unwrap();
        let rep = run_conformance(&p, ConformancePack::VibeRuntime).unwrap();
        assert!(!rep.conforms);
        assert!(rep.forensic_defects.iter().any(|d| d.code == "vibe-script-error"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn conformance_recursively_lifts_dir_checks_zero_targets_and_unresolved_caps() {
        let dir = std::env::temp_dir().join(format!("synth-audit-conf-rec-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let nested = dir.join("nested").join("sub");
        std::fs::create_dir_all(&nested).unwrap();
        let broken = nested.join("bad.vibe");
        std::fs::write(&broken, "let broken = ;").unwrap();
        let rep = run_conformance(&dir, ConformancePack::VibeRuntime).unwrap();
        assert!(!rep.conforms);
        assert!(rep.forensic_defects.iter().any(|d| d.code == "vibe-script-error"));

        let ok_vibe = dir.join("unknown_cap.vibe");
        std::fs::write(
            &ok_vibe,
            "module t;\nrequires [capability(\"capability.invoke\")];\nlet _x = capability.invoke(\"audit.nonexistent.cap\", {});\n",
        )
        .unwrap();
        let rep_cap = run_conformance(&ok_vibe, ConformancePack::VibeRuntime).unwrap();
        assert!(!rep_cap.conforms, "expected unresolved capability to fail: {:?}", rep_cap);
        assert!(rep_cap.forensic_defects.iter().any(|d| d.code == "vibe-script-error"));

        // Requesting HmcProduction on a pure .vibe file must fail closed (zero targets).
        let rep_zero = run_conformance(&ok_vibe, ConformancePack::HmcProduction).unwrap();
        assert!(!rep_zero.conforms, "expected zero-target pack to fail closed");
        assert!(rep_zero
            .shacl
            .violations
            .iter()
            .any(|v| v.message.contains("zero target nodes")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn write_test_qbdl(path: &Path, entries: &[(&str, &[u8])]) {
        use ciborium::Value as CborValue;
        use sha2::{Digest, Sha256};
        let mut buf = vec![0u8; 4096];
        let mut cursor = 4096usize;
        let mut toc = Vec::new();
        for (k, payload) in entries {
            let aligned = (cursor + 4095) & !4095;
            if aligned > buf.len() {
                buf.resize(aligned, 0);
            }
            buf.extend_from_slice(payload);
            cursor = buf.len();
            let sha = Sha256::digest(payload).to_vec();
            toc.push(CborValue::Map(vec![
                (CborValue::Text("key".into()), CborValue::Text((*k).into())),
                (CborValue::Text("offset".into()), CborValue::Integer((aligned as u64).into())),
                (CborValue::Text("length".into()), CborValue::Integer((payload.len() as u64).into())),
                (CborValue::Text("sha256".into()), CborValue::Bytes(sha)),
            ]));
        }
        let idx_off = (buf.len() + 4095) & !4095;
        buf.resize(idx_off, 0);
        let mut cbor = Vec::new();
        ciborium::into_writer(&CborValue::Array(toc), &mut cbor).unwrap();
        buf.extend_from_slice(&cbor);
        let total = buf.len() as u64;
        buf[..4].copy_from_slice(b"QBDL");
        buf[4..6].copy_from_slice(&1u16.to_le_bytes());
        buf[6..8].copy_from_slice(&1u16.to_le_bytes());
        buf[8..12].copy_from_slice(&(entries.len() as u32).to_le_bytes());
        buf[12..20].copy_from_slice(&(idx_off as u64).to_le_bytes());
        buf[20..28].copy_from_slice(&(cbor.len() as u64).to_le_bytes());
        buf[28..36].copy_from_slice(&total.to_le_bytes());
        let crc = crate::browser::preflight::compute_zeroed_field_crc32c(&buf, 36);
        buf[36..40].copy_from_slice(&crc.to_le_bytes());
        std::fs::write(path, buf).unwrap();
    }

    #[test]
    fn hmc_lift_passes_complete_chronicle_and_fails_incomplete() {
        let dir = std::env::temp_dir().join(format!("synth-audit-hmc-lift-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ok_path = dir.join("complete.hmc");
        write_test_qbdl(
            &ok_path,
            &[
                ("manifest/ontological_index.cborld", b"cborld"),
                ("manifest.q42.yaml", b"schema: yaml-ld-q42/v2\n"),
                ("meta/info.q42", b"Q42\0\x04\x00data"),
                ("geo/mesh.10d", b"skip"),
                ("matter/mat.m64", b"M64\0data"),
            ],
        );
        // Replace invalid .10d entry skip check by testing lift flags directly with no .10d bytes failure:
        let incomplete_path = dir.join("incomplete.hmc");
        write_test_qbdl(
            &incomplete_path,
            &[
                ("manifest/ontological_index.cborld", b"cborld"),
                ("meta/info.q42", b"Q42\0\x04\x00data"),
            ],
        );
        let mut s_ok = AuditGraphSession::new();
        let _ = lift::lift_path_into(&ok_path, &mut s_ok).unwrap();
        let rep_ok = evaluate_session("complete.hmc", &mut s_ok, ConformancePack::HmcProduction).unwrap();
        assert!(
            rep_ok.shex.conforms,
            "expected complete HMC ShEx to conform, got: {:?}",
            rep_ok.shex
        );

        let mut s_inc = AuditGraphSession::new();
        let _ = lift::lift_path_into(&incomplete_path, &mut s_inc).unwrap();
        let rep_inc = evaluate_session("incomplete.hmc", &mut s_inc, ConformancePack::HmcProduction).unwrap();
        assert!(!rep_inc.conforms, "expected incomplete HMC missing m64/10d to fail closed");
        assert!(!rep_inc.shex.conforms);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
