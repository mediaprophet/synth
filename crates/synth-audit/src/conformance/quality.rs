// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! WP-6.3: Anti-Placeholder PBR, `hypermedia-production` Morphism Audit,
//! AREF / Shared-Atlas & Web/DFM Budgets, and 3-Piece Golden Visual Benchmark Gate.

use std::collections::BTreeSet;

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

use crate::codebase::extract::vibe_lang::extract_vibe;
use crate::vibe_runner::HUMAN_REVIEW_PENDING;

/// Maximum allowed texture dimension (pixels) for web delivery budgets.
pub const MAX_WEB_TEXTURE_DIM: u32 = 2048;
/// Strict upper bound for a single web-delivered file (`< 25 MiB`).
pub const MAX_WEB_FILE_BYTES: u64 = 25 * 1024 * 1024;
/// Strict upper bound for a total web-delivered package (`< 250 MiB`).
pub const MAX_WEB_PACKAGE_BYTES: u64 = 250 * 1024 * 1024;
/// Minimum wall thickness (mm) for Design-for-Manufacturing (DFM) targets.
pub const MIN_DFM_WALL_MM: f64 = 0.8;

const CAD_DETAILING_MORPHISMS: &[&str] = &[
    "bevel",
    "inset",
    "solidify",
    "revolve",
    "extrude",
    "subdivide_catmull_clark",
    "compile_structural_frame",
    "drill_hole_stack_and_thread",
    "synthesize_enclosure_features",
];

const PBR_LOOK_DEV_MORPHISMS: &[&str] = &[
    "unwrap_slim",
    "compute_mikktspace",
    "cook_material_graph",
    "bake_mesh_maps_cage",
    "generate_mesh_mask",
    "height_to_normal",
    "validate_pbr_albedo",
    "export_packed_texture_set",
    "synth_hero_materials",
    "synth_auto_realism",
    "cook_ktx2_svt",
];

const TERRAIN_BOTANY_MORPHISMS: &[&str] = &[
    "erode_geomorphic_heightfield",
    "fspm_vascular_grow",
];

const EMF_MORPHISMS: &[&str] = &[
    "compile_emf",
    "emf_v4",
    "emit_emf",
    "wave_profile",
];

/// Functional role of an authored asset script.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AssetRole {
    Hero,
    Vocational,
    Standard,
    Biome,
    SharedPart,
    Probe,
}

impl AssetRole {
    /// Parse an asset role name (case-insensitive).
    pub fn from_name(name: &str) -> Result<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "hero" => Ok(Self::Hero),
            "vocational" => Ok(Self::Vocational),
            "standard" => Ok(Self::Standard),
            "biome" => Ok(Self::Biome),
            "shared-part" | "shared_part" | "sharedpart" => Ok(Self::SharedPart),
            "probe" => Ok(Self::Probe),
            other => bail!(
                "unknown asset role '{other}' (expected hero|vocational|standard|biome|shared-part|probe)"
            ),
        }
    }
}

/// Report summarizing morphism coverage and anti-placeholder authoring checks for a `.vibe` file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualityAuditReport {
    pub source_label: String,
    pub role: AssetRole,
    pub cad_morphisms_used: Vec<String>,
    pub pbr_morphisms_used: Vec<String>,
    pub terrain_botany_morphisms_used: Vec<String>,
    pub emf_morphisms_used: Vec<String>,
    pub primitive_box_loft_only: bool,
    pub missing_categories: Vec<String>,
    pub remediation_morphisms: Vec<String>,
    pub passed: bool,
}

fn match_any_pattern(lower_name: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|pat| lower_name.contains(pat))
}

fn is_box_or_loft_primitive(lower_name: &str) -> bool {
    if lower_name.contains("loft") {
        return true;
    }
    lower_name
        .split(|c: char| matches!(c, '.' | '_' | '-' | ':' | '/'))
        .any(|tok| matches!(tok, "box" | "cube"))
}

fn push_unique(target: &mut Vec<String>, item: &str) {
    if !target.iter().any(|existing| existing == item) {
        target.push(item.to_string());
    }
}

/// Inspect a VibeScript authoring source via `extract_vibe` and audit its use of
/// CAD detailing, PBR look-dev, terrain/botany, and EMF morphisms relative to `role`.
pub fn audit_vibe_authoring_quality(
    source: &str,
    label: &str,
    role: AssetRole,
) -> QualityAuditReport {
    let symbols = extract_vibe(source);
    let has_parse_error = symbols.iter().any(|s| s.kind == "parse_error");

    let mut cad_set = BTreeSet::new();
    let mut pbr_set = BTreeSet::new();
    let mut terrain_set = BTreeSet::new();
    let mut emf_set = BTreeSet::new();
    let mut calls_primitive_box_or_loft = false;

    for sym in &symbols {
        if sym.kind != "capability_invoke" {
            continue;
        }
        let lower = sym.name.to_ascii_lowercase();
        if match_any_pattern(&lower, CAD_DETAILING_MORPHISMS) {
            cad_set.insert(sym.name.clone());
        }
        if match_any_pattern(&lower, PBR_LOOK_DEV_MORPHISMS) {
            pbr_set.insert(sym.name.clone());
        }
        if match_any_pattern(&lower, TERRAIN_BOTANY_MORPHISMS) {
            terrain_set.insert(sym.name.clone());
        }
        if match_any_pattern(&lower, EMF_MORPHISMS) {
            emf_set.insert(sym.name.clone());
        }
        if is_box_or_loft_primitive(&lower) {
            calls_primitive_box_or_loft = true;
        }
    }

    let cad_morphisms_used: Vec<String> = cad_set.into_iter().collect();
    let pbr_morphisms_used: Vec<String> = pbr_set.into_iter().collect();
    let terrain_botany_morphisms_used: Vec<String> = terrain_set.into_iter().collect();
    let emf_morphisms_used: Vec<String> = emf_set.into_iter().collect();

    let enforces_anti_placeholder = matches!(
        role,
        AssetRole::Hero | AssetRole::Vocational | AssetRole::Biome
    );
    let primitive_box_loft_only = enforces_anti_placeholder
        && calls_primitive_box_or_loft
        && cad_morphisms_used.is_empty()
        && pbr_morphisms_used.is_empty();

    let mut missing_categories = Vec::new();
    let mut remediation_morphisms = Vec::new();

    if has_parse_error {
        push_unique(&mut missing_categories, "parse_error");
    }

    match role {
        AssetRole::Hero | AssetRole::Vocational => {
            if cad_morphisms_used.is_empty() {
                push_unique(&mut missing_categories, "cad_detailing");
            }
            if pbr_morphisms_used.is_empty() {
                push_unique(&mut missing_categories, "pbr_look_dev");
            }
        }
        AssetRole::Biome => {
            if terrain_botany_morphisms_used.is_empty() {
                push_unique(&mut missing_categories, "terrain_botany");
            }
            if pbr_morphisms_used.is_empty() {
                push_unique(&mut missing_categories, "pbr_look_dev");
            }
        }
        AssetRole::Standard => {
            if pbr_morphisms_used.is_empty() {
                push_unique(&mut missing_categories, "pbr_look_dev");
            }
        }
        AssetRole::SharedPart => {
            if cad_morphisms_used.is_empty() && pbr_morphisms_used.is_empty() {
                push_unique(&mut missing_categories, "cad_detailing");
            }
        }
        AssetRole::Probe => {}
    }

    // Always emit actionable remediation suggestions for any absent category or placeholder geometry.
    if cad_morphisms_used.is_empty() || primitive_box_loft_only {
        for m in [
            "bevel",
            "solidify",
            "compile_structural_frame",
            "drill_hole_stack_and_thread",
            "synthesize_enclosure_features",
        ] {
            push_unique(&mut remediation_morphisms, m);
        }
    }
    if pbr_morphisms_used.is_empty() || primitive_box_loft_only {
        for m in [
            "unwrap_slim",
            "compute_mikktspace",
            "cook_material_graph",
            "bake_mesh_maps_cage",
            "validate_pbr_albedo",
            "cook_ktx2_svt",
        ] {
            push_unique(&mut remediation_morphisms, m);
        }
    }
    if role == AssetRole::Biome && terrain_botany_morphisms_used.is_empty() {
        for m in ["erode_geomorphic_heightfield", "fspm_vascular_grow"] {
            push_unique(&mut remediation_morphisms, m);
        }
    }
    if enforces_anti_placeholder && emf_morphisms_used.is_empty() {
        for m in ["compile_emf", "wave_profile"] {
            push_unique(&mut remediation_morphisms, m);
        }
    }

    let passed = !has_parse_error && !primitive_box_loft_only && missing_categories.is_empty();

    QualityAuditReport {
        source_label: label.to_string(),
        role,
        cad_morphisms_used,
        pbr_morphisms_used,
        terrain_botany_morphisms_used,
        emf_morphisms_used,
        primitive_box_loft_only,
        missing_categories,
        remediation_morphisms,
        passed,
    }
}

/// Metrics input for AREF/shared-atlas reuse, web delivery, and DFM manufacturability checks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BudgetCheckInput {
    pub max_texture_dim: u32,
    pub max_file_bytes: u64,
    pub total_package_bytes: u64,
    pub sku_count: usize,
    pub shared_aref_count: usize,
    pub shared_atlas_count: usize,
    pub dfm_target: bool,
    pub watertight: bool,
    pub min_wall_mm: f64,
    pub self_intersections: usize,
}

/// Outcome of `check_web_and_dfm_budgets`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetCheckReport {
    pub passed: bool,
    pub violations: Vec<String>,
}

/// Enforce web texture/file/package limits, AREF/shared-atlas reuse for families `> 3`,
/// and watertight/wall-thickness/self-intersection constraints for DFM targets.
pub fn check_web_and_dfm_budgets(input: &BudgetCheckInput) -> BudgetCheckReport {
    let mut violations = Vec::new();

    if input.max_texture_dim > MAX_WEB_TEXTURE_DIM {
        violations.push(format!(
            "max_texture_dim {} px exceeds web budget <= {MAX_WEB_TEXTURE_DIM} px",
            input.max_texture_dim
        ));
    }
    if input.max_file_bytes >= MAX_WEB_FILE_BYTES {
        violations.push(format!(
            "max_file_bytes {} B violates web budget < {MAX_WEB_FILE_BYTES} B (25 MiB)",
            input.max_file_bytes
        ));
    }
    if input.total_package_bytes >= MAX_WEB_PACKAGE_BYTES {
        violations.push(format!(
            "total_package_bytes {} B violates web budget < {MAX_WEB_PACKAGE_BYTES} B (250 MiB)",
            input.total_package_bytes
        ));
    }
    if input.sku_count > 3 {
        if input.shared_aref_count == 0 {
            violations.push(format!(
                "sku_count {} > 3 requires shared_aref_count > 0 (two-tier AREF/INST reuse)",
                input.sku_count
            ));
        }
        if input.shared_atlas_count == 0 {
            violations.push(format!(
                "sku_count {} > 3 requires shared_atlas_count > 0 (shared PBR atlas reuse)",
                input.sku_count
            ));
        }
    }
    if input.dfm_target {
        if !input.watertight {
            violations.push("DFM target must be watertight (manifold closed mesh)".to_string());
        }
        if !input.min_wall_mm.is_finite() || input.min_wall_mm < MIN_DFM_WALL_MM {
            violations.push(format!(
                "DFM target min_wall_mm {} is below required minimum {MIN_DFM_WALL_MM} mm",
                input.min_wall_mm
            ));
        }
        if input.self_intersections > 0 {
            violations.push(format!(
                "DFM target has {} self-intersections (must be 0)",
                input.self_intersections
            ));
        }
    }

    BudgetCheckReport {
        passed: violations.is_empty(),
        violations,
    }
}

/// Verification status of one golden visual benchmark piece.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BenchmarkPieceStatus {
    pub kind: String,
    pub label: String,
    pub imaging_triage_passed: bool,
    pub conformance_passed: bool,
    pub human_review_status: String,
    pub qecp_signature_verified: bool,
}

/// Specification for the 3-piece golden visual benchmark scaling gate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BenchmarkGateSpec {
    pub family_size_planned: usize,
    pub pieces: Vec<BenchmarkPieceStatus>,
}

/// Outcome of `evaluate_benchmark_gate`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BenchmarkGateReport {
    pub passed: bool,
    pub violations: Vec<String>,
}

fn is_vehicle_rack_flagship(kind_lower: &str) -> bool {
    kind_lower.contains("vehicle")
        || kind_lower.contains("rack")
        || kind_lower.contains("flagship")
}

fn is_hero_module_cassette_asset(kind_lower: &str) -> bool {
    kind_lower.contains("hero")
        || kind_lower.contains("module")
        || kind_lower.contains("cassette")
        || kind_lower.contains("asset")
}

fn is_biome_slice(kind_lower: &str) -> bool {
    kind_lower.contains("biome") || kind_lower.contains("slice")
}

/// Enforce the 3-piece golden visual benchmark gate before scaling a family beyond 3 pieces.
pub fn evaluate_benchmark_gate(spec: &BenchmarkGateSpec) -> BenchmarkGateReport {
    if spec.family_size_planned <= 3 {
        return BenchmarkGateReport {
            passed: true,
            violations: Vec::new(),
        };
    }

    let mut violations = Vec::new();
    let mut distinct_labels = BTreeSet::new();
    let mut has_vehicle_or_flagship = false;
    let mut has_hero_or_asset = false;
    let mut has_biome_slice = false;

    for piece in &spec.pieces {
        let label_key = piece.label.trim().to_ascii_lowercase();
        if !label_key.is_empty() {
            distinct_labels.insert(label_key);
        } else {
            violations.push(format!(
                "benchmark piece of kind '{}' has an empty label",
                piece.kind
            ));
        }

        let kind_lower = piece.kind.to_ascii_lowercase();
        if is_vehicle_rack_flagship(&kind_lower) {
            has_vehicle_or_flagship = true;
        }
        if is_hero_module_cassette_asset(&kind_lower) {
            has_hero_or_asset = true;
        }
        if is_biome_slice(&kind_lower) {
            has_biome_slice = true;
        }

        if !piece.imaging_triage_passed {
            violations.push(format!(
                "benchmark piece '{}' ({}) failed imaging triage",
                piece.label, piece.kind
            ));
        }
        if !piece.conformance_passed {
            violations.push(format!(
                "benchmark piece '{}' ({}) failed conformance",
                piece.label, piece.kind
            ));
        }
        let review = piece.human_review_status.trim();
        if review.is_empty() || review == HUMAN_REVIEW_PENDING {
            violations.push(format!(
                "benchmark piece '{}' ({}) has unresolved human_review_status '{}'",
                piece.label, piece.kind, piece.human_review_status
            ));
        }
        if !piece.qecp_signature_verified {
            violations.push(format!(
                "benchmark piece '{}' ({}) lacks verified QECP signature",
                piece.label, piece.kind
            ));
        }
    }

    if distinct_labels.len() < 3 {
        violations.push(format!(
            "family_size_planned {} > 3 requires at least 3 distinct benchmark pieces (found {})",
            spec.family_size_planned,
            distinct_labels.len()
        ));
    }
    if !has_vehicle_or_flagship {
        violations.push(
            "benchmark suite missing vehicle/rack (or flagship) piece".to_string(),
        );
    }
    if !has_hero_or_asset {
        violations.push(
            "benchmark suite missing hero module/cassette (or asset) piece".to_string(),
        );
    }
    if !has_biome_slice {
        violations.push("benchmark suite missing biome slice piece".to_string());
    }

    BenchmarkGateReport {
        passed: violations.is_empty(),
        violations,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_role_parses_variants() {
        assert_eq!(AssetRole::from_name("hero").unwrap(), AssetRole::Hero);
        assert_eq!(AssetRole::from_name("Vocational").unwrap(), AssetRole::Vocational);
        assert_eq!(AssetRole::from_name("standard").unwrap(), AssetRole::Standard);
        assert_eq!(AssetRole::from_name("biome").unwrap(), AssetRole::Biome);
        assert_eq!(AssetRole::from_name("shared-part").unwrap(), AssetRole::SharedPart);
        assert_eq!(AssetRole::from_name("shared_part").unwrap(), AssetRole::SharedPart);
        assert_eq!(AssetRole::from_name("probe").unwrap(), AssetRole::Probe);
        assert!(AssetRole::from_name("unknown").is_err());
    }

    #[test]
    fn vibe_quality_flags_box_loft_only_placeholder_and_remediates() {
        let src = r#"
module bad_hero;
requires [capability("capability.invoke")];
let _b = capability.invoke("prim.box", { width: 1.0 });
let _l = capability.invoke("mesh.loft", { sections: 2 });
"#;
        let rep = audit_vibe_authoring_quality(src, "bad_hero.vibe", AssetRole::Hero);
        assert!(!rep.passed);
        assert!(rep.primitive_box_loft_only);
        assert!(rep.missing_categories.contains(&"cad_detailing".to_string()));
        assert!(rep.missing_categories.contains(&"pbr_look_dev".to_string()));
        assert!(rep.remediation_morphisms.contains(&"bevel".to_string()));
        assert!(rep.remediation_morphisms.contains(&"bake_mesh_maps_cage".to_string()));
        assert!(rep.remediation_morphisms.contains(&"compile_emf".to_string()));
    }

    #[test]
    fn vibe_quality_passes_detailed_hero_and_biome() {
        let hero_src = r#"
module good_hero;
requires [capability("capability.invoke")];
let _f = capability.invoke("cad.compile_structural_frame", { span: 2.0 });
let _b = capability.invoke("cad.bevel", { radius: 0.02 });
let _u = capability.invoke("pbr.unwrap_slim", {});
let _m = capability.invoke("pbr.bake_mesh_maps_cage", { res: 2048 });
let _e = capability.invoke("emf.compile_emf", { mode: "wave_profile" });
"#;
        let hero_rep = audit_vibe_authoring_quality(hero_src, "good_hero.vibe", AssetRole::Hero);
        assert!(hero_rep.passed, "unexpected hero failure: {hero_rep:?}");
        assert!(!hero_rep.primitive_box_loft_only);
        assert_eq!(hero_rep.cad_morphisms_used.len(), 2);
        assert_eq!(hero_rep.pbr_morphisms_used.len(), 2);
        assert_eq!(hero_rep.emf_morphisms_used.len(), 1);

        let biome_src = r#"
module good_biome;
requires [capability("capability.invoke")];
let _t = capability.invoke("geo.erode_geomorphic_heightfield", { steps: 12 });
let _p = capability.invoke("botany.fspm_vascular_grow", { age: 8 });
let _k = capability.invoke("pbr.cook_ktx2_svt", { max_dim: 2048 });
"#;
        let biome_rep = audit_vibe_authoring_quality(biome_src, "good_biome.vibe", AssetRole::Biome);
        assert!(biome_rep.passed, "unexpected biome failure: {biome_rep:?}");
        assert_eq!(biome_rep.terrain_botany_morphisms_used.len(), 2);
        assert_eq!(biome_rep.pbr_morphisms_used.len(), 1);
    }

    #[test]
    fn vibe_quality_fails_closed_on_parse_error() {
        let rep = audit_vibe_authoring_quality("let broken = ;", "broken.vibe", AssetRole::Probe);
        assert!(!rep.passed);
        assert!(rep.missing_categories.contains(&"parse_error".to_string()));
    }

    #[test]
    fn portal_pbr_probe_vibe_parses_cleanly() {
        let src = include_str!("../../suites/probes/portal_pbr_probe.vibe");
        let parsed = vibe::load_program(src);
        assert!(parsed.is_ok(), "portal_pbr_probe.vibe failed to parse: {:?}", parsed.err());
    }

    #[test]
    fn web_and_dfm_budgets_enforce_all_limits() {
        let ok = BudgetCheckInput {
            max_texture_dim: 2048,
            max_file_bytes: MAX_WEB_FILE_BYTES - 1,
            total_package_bytes: MAX_WEB_PACKAGE_BYTES - 1,
            sku_count: 10,
            shared_aref_count: 4,
            shared_atlas_count: 2,
            dfm_target: true,
            watertight: true,
            min_wall_mm: 0.8,
            self_intersections: 0,
        };
        assert!(check_web_and_dfm_budgets(&ok).passed);

        let bad = BudgetCheckInput {
            max_texture_dim: 4096,
            max_file_bytes: MAX_WEB_FILE_BYTES,
            total_package_bytes: MAX_WEB_PACKAGE_BYTES,
            sku_count: 4,
            shared_aref_count: 0,
            shared_atlas_count: 0,
            dfm_target: true,
            watertight: false,
            min_wall_mm: 0.5,
            self_intersections: 3,
        };
        let rep = check_web_and_dfm_budgets(&bad);
        assert!(!rep.passed);
        assert_eq!(rep.violations.len(), 8);
    }

    #[test]
    fn benchmark_gate_allows_small_families_and_gates_scaling() {
        let small = BenchmarkGateSpec {
            family_size_planned: 3,
            pieces: vec![],
        };
        assert!(evaluate_benchmark_gate(&small).passed);

        let valid_piece = |kind: &str, label: &str| BenchmarkPieceStatus {
            kind: kind.to_string(),
            label: label.to_string(),
            imaging_triage_passed: true,
            conformance_passed: true,
            human_review_status: "APPROVED_BY_REVIEWER".to_string(),
            qecp_signature_verified: true,
        };

        let scaled_ok = BenchmarkGateSpec {
            family_size_planned: 8,
            pieces: vec![
                valid_piece("vehicle", "rack-alpha"),
                valid_piece("hero_module", "cassette-beta"),
                valid_piece("biome_slice", "cotter-reach"),
            ],
        };
        assert!(evaluate_benchmark_gate(&scaled_ok).passed);

        let mut scaled_bad = scaled_ok;
        scaled_bad.pieces[0].qecp_signature_verified = false;
        scaled_bad.pieces[1].human_review_status = HUMAN_REVIEW_PENDING.to_string();
        scaled_bad.pieces.pop(); // also drops biome slice + <3 distinct pieces
        let rep = evaluate_benchmark_gate(&scaled_bad);
        assert!(!rep.passed);
        assert!(rep.violations.iter().any(|v| v.contains("QECP signature")));
        assert!(rep.violations.iter().any(|v| v.contains("PENDING_HUMAN_REVIEW")));
        assert!(rep.violations.iter().any(|v| v.contains("biome slice")));
        assert!(rep.violations.iter().any(|v| v.contains("at least 3 distinct")));
    }
}
