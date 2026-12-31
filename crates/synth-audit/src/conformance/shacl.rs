// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Stage 4: Closed-world SHACL hard gate executing named, blank-node-free
//! shape packs via `qualia_core_db::modalities::logic::shacl::ShaclEngine`
//! (under `feature = "ecosystem"`), with equivalent strict checks when compiled
//! without `ecosystem`.

use serde::{Deserialize, Serialize};

use crate::conformance::graph::AuditGraphSession;
use crate::conformance::ConformancePack;

pub const HMC_SHAPES_TTL: &str =
    include_str!("../../ontology/shapes/hmc-production-shapes.shacl.ttl");
pub const VIBE_RUNTIME_SHAPES_TTL: &str =
    include_str!("../../ontology/shapes/vibe-runtime-shapes.shacl.ttl");
pub const SPEC_CONFORMANCE_SHAPES_TTL: &str =
    include_str!("../../ontology/shapes/spec-conformance-shapes.shacl.ttl");
pub const LICENSING_SHAPES_TTL: &str =
    include_str!("../../ontology/shapes/licensing-provenance-shapes.shacl.ttl");
pub const ASSET_QUALITY_SHAPES_TTL: &str =
    include_str!("../../ontology/shapes/asset-quality-shapes.shacl.ttl");
pub const DOSSIER_SHAPES_TTL: &str =
    include_str!("../../ontology/shapes/dossier-conformance-shapes.shacl.ttl");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShaclViolationRecord {
    pub focus_node: String,
    pub path: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShaclStageReport {
    pub conforms: bool,
    pub shapes_evaluated: usize,
    pub violations: Vec<ShaclViolationRecord>,
}

#[cfg(feature = "ecosystem")]
fn build_compiled_shapes(pack: ConformancePack) -> Vec<qualia_core_db::modalities::logic::shacl::CompiledShape> {
    use qualia_core_db::modalities::logic::shacl::{
        ShaclCompiler, ShaclConstraint, ShaclSeverity,
    };
    let compiler = ShaclCompiler::new();
    let mut shapes = Vec::new();
    let want = |p: ConformancePack| pack == ConformancePack::All || pack == p;

    if want(ConformancePack::HmcProduction) {
        shapes.push(compiler.compile_class(
            "qdb:ChronicleContainer",
            "audit:crc32cValid",
            ShaclConstraint::HasValue("true".into()),
            ShaclSeverity::Violation,
        ));
        shapes.push(compiler.compile_class(
            "qdb:ChronicleContainer",
            "audit:hasOntologicalIndex",
            ShaclConstraint::HasValue("true".into()),
            ShaclSeverity::Violation,
        ));
        shapes.push(compiler.compile_class(
            "qdb:ChronicleContainer",
            "audit:hasQ42ProvenanceVault",
            ShaclConstraint::HasValue("true".into()),
            ShaclSeverity::Violation,
        ));
        shapes.push(compiler.compile_class(
            "qdb:ChronicleContainer",
            "audit:uncookedRasterCount",
            ShaclConstraint::MaxInclusive(0.0),
            ShaclSeverity::Violation,
        ));
        shapes.push(compiler.compile_class(
            "qdb:ChronicleContainer",
            "audit:forensicDefectCount",
            ShaclConstraint::MaxInclusive(0.0),
            ShaclSeverity::Violation,
        ));
    }

    if want(ConformancePack::VibeRuntime) {
        shapes.push(compiler.compile_class(
            "vibe:ScriptArtifact",
            "audit:vibeDiagnosticCount",
            ShaclConstraint::MaxInclusive(0.0),
            ShaclSeverity::Violation,
        ));
        shapes.push(compiler.compile_class(
            "vibe:ScriptArtifact",
            "audit:unresolvedCapabilityCount",
            ShaclConstraint::MaxInclusive(0.0),
            ShaclSeverity::Violation,
        ));
        shapes.push(compiler.compile_class(
            "audit:SynthAuditRun",
            "audit:passed",
            ShaclConstraint::HasValue("true".into()),
            ShaclSeverity::Violation,
        ));
        shapes.push(compiler.compile_class(
            "audit:SynthAuditRun",
            "audit:forensicDefectCount",
            ShaclConstraint::MaxInclusive(0.0),
            ShaclSeverity::Violation,
        ));
    }

    if want(ConformancePack::SpecConformance) {
        shapes.push(compiler.compile_class(
            "spec:Node",
            "spec:implementedBy",
            ShaclConstraint::MinCount(1),
            ShaclSeverity::Violation,
        ));
        shapes.push(compiler.compile_class(
            "spec:Node",
            "spec:producesAsset",
            ShaclConstraint::MinCount(1),
            ShaclSeverity::Violation,
        ));
        shapes.push(compiler.compile_class(
            "spec:Node",
            "spec:verifiedBy",
            ShaclConstraint::MinCount(1),
            ShaclSeverity::Violation,
        ));
    }

    if want(ConformancePack::LicensingProvenance) {
        shapes.push(compiler.compile_class(
            "qdb:LicensedArtifact",
            "audit:hasProvenanceSection",
            ShaclConstraint::HasValue("true".into()),
            ShaclSeverity::Violation,
        ));
        shapes.push(compiler.compile_class(
            "qdb:LicensedArtifact",
            "audit:prohibitedVocabCount",
            ShaclConstraint::MaxInclusive(0.0),
            ShaclSeverity::Violation,
        ));
    }

    if want(ConformancePack::Quality) {
        shapes.push(compiler.compile_class(
            "audit:AssetQualitySubject",
            "audit:primitiveBoxLoftOnly",
            ShaclConstraint::HasValue("false".into()),
            ShaclSeverity::Violation,
        ));
        shapes.push(compiler.compile_class(
            "audit:ScaledAssetFamily",
            "audit:benchmarkApproved",
            ShaclConstraint::HasValue("true".into()),
            ShaclSeverity::Violation,
        ));
        shapes.push(compiler.compile_class(
            "qdb:EmfWaveProfile",
            "audit:hasValidEmfProfile",
            ShaclConstraint::HasValue("true".into()),
            ShaclSeverity::Violation,
        ));
    }

    if want(ConformancePack::Dossier) {
        shapes.push(compiler.compile_class(
            "audit:ProductionDossier",
            "audit:totalDossierRows",
            ShaclConstraint::MinInclusive(193.0),
            ShaclSeverity::Violation,
        ));
        shapes.push(compiler.compile_class(
            "audit:ProductionDossier",
            "audit:staleArtifactCount",
            ShaclConstraint::MaxInclusive(0.0),
            ShaclSeverity::Violation,
        ));
        shapes.push(compiler.compile_class(
            "audit:ProductionDossier",
            "audit:missingRevImagingCount",
            ShaclConstraint::MaxInclusive(0.0),
            ShaclSeverity::Violation,
        ));
        shapes.push(compiler.compile_class(
            "audit:ProductionDossier",
            "audit:unverifiedHumanApprovalCount",
            ShaclConstraint::MaxInclusive(0.0),
            ShaclSeverity::Violation,
        ));
        shapes.push(compiler.compile_class(
            "audit:ProductionDossier",
            "audit:missingPrefixCount",
            ShaclConstraint::MaxInclusive(0.0),
            ShaclSeverity::Violation,
        ));
    }

    shapes
}

fn count_pack_targets(session: &AuditGraphSession, pack: ConformancePack) -> usize {
    let count = |ty: &str| session.subjects_of_type(ty).len();
    match pack {
        ConformancePack::HmcProduction => {
            count("qdb:ChronicleContainer") + count("qdb:Container10d")
        }
        ConformancePack::VibeRuntime => {
            count("vibe:ScriptArtifact") + count("audit:SynthAuditRun")
        }
        ConformancePack::SpecConformance => count("spec:Node") + count("spec:Revision"),
        ConformancePack::LicensingProvenance => count("qdb:LicensedArtifact"),
        ConformancePack::Quality => {
            count("audit:AssetQualitySubject")
                + count("audit:ScaledAssetFamily")
                + count("audit:WaveProfileRequiredSubject")
                + count("qdb:EmfWaveProfile")
                + count("qdb:Container10d")
        }
        ConformancePack::Dossier => count("audit:ProductionDossier"),
        ConformancePack::All => {
            count("qdb:ChronicleContainer")
                + count("qdb:Container10d")
                + count("vibe:ScriptArtifact")
                + count("audit:SynthAuditRun")
                + count("spec:Node")
                + count("spec:Revision")
                + count("qdb:LicensedArtifact")
                + count("qdb:Q42Volume")
                + count("qdb:QacAudioProfile")
                + count("qdb:EmfWaveProfile")
                + count("qdb:OntologyDocument")
                + count("audit:AssetQualitySubject")
                + count("audit:ScaledAssetFamily")
                + count("audit:WaveProfileRequiredSubject")
                + count("audit:ProductionDossier")
        }
    }
}

/// Execute Stage 4 SHACL validation over `session`.
pub fn run_shacl_stage(session: &AuditGraphSession, pack: ConformancePack) -> ShaclStageReport {
    let matched_targets = count_pack_targets(session, pack);

    #[cfg(feature = "ecosystem")]
    {
        use qualia_core_db::modalities::logic::shacl::{ShaclEngine, ShaclSeverity};
        let shapes = build_compiled_shapes(pack);
        let engine = ShaclEngine::new(&session.quins, &shapes);
        let intern = &session.intern;
        let resolver = |h: u64| intern.get(&h).cloned();
        let report = engine.validate(&resolver);
        let mut violations: Vec<ShaclViolationRecord> = report
            .results
            .into_iter()
            .filter(|r| r.severity == ShaclSeverity::Violation)
            .map(|r| ShaclViolationRecord {
                focus_node: r.focus_node,
                path: r.result_path,
                message: r.message.unwrap_or_else(|| "SHACL violation".into()),
            })
            .collect();
        // Also enforce container10d defect count directly when present.
        if pack == ConformancePack::All || pack == ConformancePack::HmcProduction {
            for n in session.subjects_of_type("qdb:Container10d") {
                let defs = session
                    .get_value(&n, "audit:forensicDefectCount")
                    .and_then(|v| v.parse::<i64>().ok())
                    .unwrap_or(0);
                if defs > 0 {
                    violations.push(ShaclViolationRecord {
                        focus_node: n,
                        path: Some("audit:forensicDefectCount".into()),
                        message: format!("expected <= 0 forensic defects, found {defs}"),
                    });
                }
            }
        }
        if matched_targets == 0 {
            violations.push(ShaclViolationRecord {
                focus_node: "urn:synth-audit:pack".into(),
                path: None,
                message: format!(
                    "requested conformance pack '{pack:?}' matched zero target nodes (fail-closed)"
                ),
            });
        }
        return ShaclStageReport {
            conforms: violations.is_empty(),
            shapes_evaluated: shapes.len(),
            violations,
        };
    }

    #[cfg(not(feature = "ecosystem"))]
    {
        let mut violations = Vec::new();
        let want = |p: ConformancePack| pack == ConformancePack::All || pack == p;
        let mut checked = 0usize;
        if want(ConformancePack::HmcProduction) {
            for n in session.subjects_of_type("qdb:ChronicleContainer") {
                checked += 5;
                if session.get_value(&n, "audit:crc32cValid") != Some("true") {
                    violations.push(ShaclViolationRecord { focus_node: n.clone(), path: Some("audit:crc32cValid".into()), message: "CRC-32C invalid".into() });
                }
                if session.get_value(&n, "audit:hasOntologicalIndex") != Some("true") {
                    violations.push(ShaclViolationRecord { focus_node: n.clone(), path: Some("audit:hasOntologicalIndex".into()), message: "missing ontological_index.cborld".into() });
                }
                if session.get_value(&n, "audit:hasQ42ProvenanceVault") != Some("true") {
                    violations.push(ShaclViolationRecord { focus_node: n.clone(), path: Some("audit:hasQ42ProvenanceVault".into()), message: "missing .q42 provenance vault".into() });
                }
                if session.get_value(&n, "audit:uncookedRasterCount").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0) > 0 {
                    violations.push(ShaclViolationRecord { focus_node: n.clone(), path: Some("audit:uncookedRasterCount".into()), message: "uncooked raster found".into() });
                }
                if session.get_value(&n, "audit:forensicDefectCount").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0) > 0 {
                    violations.push(ShaclViolationRecord { focus_node: n.clone(), path: Some("audit:forensicDefectCount".into()), message: "forensic defects present".into() });
                }
            }
            for n in session.subjects_of_type("qdb:Container10d") {
                checked += 1;
                let defs = session
                    .get_value(&n, "audit:forensicDefectCount")
                    .and_then(|v| v.parse::<i64>().ok())
                    .unwrap_or(0);
                if defs > 0 {
                    violations.push(ShaclViolationRecord {
                        focus_node: n,
                        path: Some("audit:forensicDefectCount".into()),
                        message: format!("expected <= 0 forensic defects, found {defs}"),
                    });
                }
            }
        }
        if want(ConformancePack::VibeRuntime) {
            for n in session.subjects_of_type("vibe:ScriptArtifact") {
                checked += 2;
                if session.get_value(&n, "audit:vibeDiagnosticCount").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0) > 0 {
                    violations.push(ShaclViolationRecord { focus_node: n.clone(), path: Some("audit:vibeDiagnosticCount".into()), message: "VibeScript diagnostics > 0".into() });
                }
                if session.get_value(&n, "audit:unresolvedCapabilityCount").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0) > 0 {
                    violations.push(ShaclViolationRecord { focus_node: n.clone(), path: Some("audit:unresolvedCapabilityCount".into()), message: "unresolved capability calls > 0".into() });
                }
            }
            for n in session.subjects_of_type("audit:SynthAuditRun") {
                checked += 2;
                if session.get_value(&n, "audit:passed") != Some("true") {
                    violations.push(ShaclViolationRecord { focus_node: n.clone(), path: Some("audit:passed".into()), message: "audit receipt failed".into() });
                }
                if session.get_value(&n, "audit:forensicDefectCount").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0) > 0 {
                    violations.push(ShaclViolationRecord { focus_node: n.clone(), path: Some("audit:forensicDefectCount".into()), message: "forensic defects present".into() });
                }
            }
        }
        if want(ConformancePack::SpecConformance) {
            for n in session.subjects_of_type("spec:Node") {
                checked += 3;
                if session.get_value(&n, "spec:implementedBy").is_none() {
                    violations.push(ShaclViolationRecord { focus_node: n.clone(), path: Some("spec:implementedBy".into()), message: "missing spec:implementedBy".into() });
                }
                if session.get_value(&n, "spec:producesAsset").is_none() {
                    violations.push(ShaclViolationRecord { focus_node: n.clone(), path: Some("spec:producesAsset".into()), message: "missing spec:producesAsset".into() });
                }
                if session.get_value(&n, "spec:verifiedBy").is_none() {
                    violations.push(ShaclViolationRecord { focus_node: n.clone(), path: Some("spec:verifiedBy".into()), message: "missing spec:verifiedBy".into() });
                }
            }
        }
        if want(ConformancePack::LicensingProvenance) {
            for n in session.subjects_of_type("qdb:LicensedArtifact") {
                checked += 2;
                if session.get_value(&n, "audit:hasProvenanceSection") != Some("true") {
                    violations.push(ShaclViolationRecord { focus_node: n.clone(), path: Some("audit:hasProvenanceSection".into()), message: "missing provenance section".into() });
                }
                if session.get_value(&n, "audit:prohibitedVocabCount").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0) > 0 {
                    violations.push(ShaclViolationRecord { focus_node: n.clone(), path: Some("audit:prohibitedVocabCount".into()), message: "prohibited vocabulary detected".into() });
                }
            }
        }
        if want(ConformancePack::Quality) {
            for n in session.subjects_of_type("audit:AssetQualitySubject") {
                checked += 1;
                if session.get_value(&n, "audit:primitiveBoxLoftOnly") == Some("true") {
                    violations.push(ShaclViolationRecord { focus_node: n, path: Some("audit:primitiveBoxLoftOnly".into()), message: "placeholder box/loft script bypassed CAD/PBR morphisms".into() });
                }
            }
            for n in session.subjects_of_type("audit:ScaledAssetFamily") {
                checked += 1;
                if session.get_value(&n, "audit:benchmarkApproved") != Some("true") {
                    violations.push(ShaclViolationRecord { focus_node: n, path: Some("audit:benchmarkApproved".into()), message: "batch scaling requires QECP-verified 3-piece benchmark".into() });
                }
            }
            for n in session.subjects_of_type("qdb:EmfWaveProfile") {
                checked += 1;
                if session.get_value(&n, "audit:hasValidEmfProfile") != Some("true") {
                    violations.push(ShaclViolationRecord { focus_node: n, path: Some("audit:hasValidEmfProfile".into()), message: "EMF wave profile validation failed".into() });
                }
            }
        }
        if want(ConformancePack::Dossier) {
            for n in session.subjects_of_type("audit:ProductionDossier") {
                checked += 5;
                if session.get_value(&n, "audit:totalDossierRows").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0) < 193 {
                    violations.push(ShaclViolationRecord { focus_node: n.clone(), path: Some("audit:totalDossierRows".into()), message: "dossier row count < 193".into() });
                }
                if session.get_value(&n, "audit:staleArtifactCount").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0) > 0 {
                    violations.push(ShaclViolationRecord { focus_node: n.clone(), path: Some("audit:staleArtifactCount".into()), message: "stale dossier artifact digest".into() });
                }
                if session.get_value(&n, "audit:missingRevImagingCount").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0) > 0 {
                    violations.push(ShaclViolationRecord { focus_node: n.clone(), path: Some("audit:missingRevImagingCount".into()), message: "missing diagnostic imaging receipt on review row".into() });
                }
                if session.get_value(&n, "audit:unverifiedHumanApprovalCount").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0) > 0 {
                    violations.push(ShaclViolationRecord { focus_node: n.clone(), path: Some("audit:unverifiedHumanApprovalCount".into()), message: "unverified human approval claim".into() });
                }
                if session.get_value(&n, "audit:missingPrefixCount").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0) > 0 {
                    violations.push(ShaclViolationRecord { focus_node: n, path: Some("audit:missingPrefixCount".into()), message: "missing required dossier row prefixes".into() });
                }
            }
        }
        if matched_targets == 0 {
            violations.push(ShaclViolationRecord {
                focus_node: "urn:synth-audit:pack".into(),
                path: None,
                message: format!(
                    "requested conformance pack '{pack:?}' matched zero target nodes (fail-closed)"
                ),
            });
        }
        ShaclStageReport {
            conforms: violations.is_empty(),
            shapes_evaluated: checked,
            violations,
        }
    }
}
