// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Qualia P64 scaffold transpiler, dual-path multi-host forge emitter, and 5-gate arena verifier.

#![forbid(unsafe_code)]

pub mod arena;
pub mod forge;

use core::fmt;
use serde::{Deserialize, Serialize};
use synth_transpile::{normalize_scene_ir, run_4_view_parity_gate, transpile_scene_ir, ParityReport, SceneIrDocument};

pub const DEFAULT_SCAFFOLD_EPOCH: u64 = 1_766_700_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ForgeError {
    InvalidJson(String),
    Transpile(String),
    ParityGateFailed(String),
    InvalidHostTransition(String),
    InvalidConfig(String),
    Runtime(String),
    Remuneration(String),
    RolloutCli(String),
    ArenaRejected(String),
}

impl fmt::Display for ForgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidJson(s) => write!(f, "invalid JSON: {s}"),
            Self::Transpile(s) => write!(f, "transpile failed: {s}"),
            Self::ParityGateFailed(s) => write!(f, "4-view parity gate failed: {s}"),
            Self::InvalidHostTransition(s) => write!(f, "invalid host transition: {s}"),
            Self::InvalidConfig(s) => write!(f, "invalid forge config: {s}"),
            Self::Runtime(s) => write!(f, "p64 runtime error: {s}"),
            Self::Remuneration(s) => write!(f, "remuneration error: {s}"),
            Self::RolloutCli(s) => write!(f, "rollout scorer CLI error: {s}"),
            Self::ArenaRejected(s) => write!(f, "arena verification rejected: {s}"),
        }
    }
}

impl std::error::Error for ForgeError {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScaffoldResult {
    pub scene_id: String,
    pub maturity_iri: String,
    pub vibescript: String,
    pub think_trace: String,
    pub provenance_nquin_count: usize,
    pub vibescript_blake3_hex: String,
    pub parity_verified: bool,
    pub parity_views_passed: usize,
}

pub fn blake3_hex(bytes: &[u8]) -> String {
    let digest = blake3::hash(bytes);
    let mut out = String::with_capacity(64);
    for b in digest.as_bytes() {
        use core::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

pub fn run_scaffold(scene_ir_json: &str, parity_report_json: Option<&str>) -> Result<ScaffoldResult, ForgeError> {
    let mut doc: SceneIrDocument =
        serde_json::from_str(scene_ir_json).map_err(|e| ForgeError::InvalidJson(e.to_string()))?;
    let mut reference = doc.clone();
    normalize_scene_ir(&mut reference).map_err(|e| ForgeError::Transpile(format!("{e:?}")))?;

    let maturity_iri = doc.maturity.as_iri().to_owned();
    let scene_id = doc.scene_id.clone();
    let out = transpile_scene_ir(&mut doc, DEFAULT_SCAFFOLD_EPOCH)
        .map_err(|e| ForgeError::Transpile(format!("{e:?}")))?;

    let parity_views_passed = if let Some(report_raw) = parity_report_json {
        let rep: ParityReport =
            serde_json::from_str(report_raw).map_err(|e| ForgeError::InvalidJson(e.to_string()))?;
        if !rep.all_passed || !rep.thermal_sanity_passed || rep.views.len() != 4 || !rep.views.iter().all(|v| v.passed) {
            return Err(ForgeError::ParityGateFailed("supplied ParityReport did not pass all 4 views + thermal sanity".into()));
        }
        rep.views.len()
    } else {
        let rep = run_4_view_parity_gate(&reference, &doc)
            .map_err(|e| ForgeError::ParityGateFailed(format!("{e:?}")))?;
        rep.views.len()
    };

    let vibescript_blake3_hex = blake3_hex(out.vibescript.as_bytes());
    Ok(ScaffoldResult {
        scene_id,
        maturity_iri,
        vibescript: out.vibescript,
        think_trace: out.think_trace,
        provenance_nquin_count: out.provenance_nquins.len(),
        vibescript_blake3_hex,
        parity_verified: true,
        parity_views_passed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_scene_json() -> &'static str {
        r#"{"schema_version":"qualia.scene_ir/v1","scene_id":"alpine_ridge_01","source_kind":"ThreeJsPlaywright","maturity":"DraftScaffold","author_id":"did:qualia:person:tim","source_uri":"qualia://scaffolds/alpine_01.json","license_uri":"https://github.com/mediaprophet/license","coordinate_system":"y_up_etalon","behavioural_model_uri":"https://qualia.org/models/AlpineRidgeClearing#p64","lod_policy":"env:MatryoshkaProgressiveLoD","teacher_cot":"Loaded THREE.Mesh via WebGLRenderer inside requestAnimationFrame.","requested_eucalyptus_cohort":true,"requested_biological_classes":["46,XY"],"nodes":[{"id":"euca_hero","position":[0.0,2.0,0.0],"euler_xyz":[0.1,0.4,0.0],"scale":[1.0,1.0,1.0],"aabb_min":[-1.5,0.5,-1.5],"aabb_max":[1.5,3.5,1.5],"emf_tensor":[0.22,0.70,0.91,0.03,1480.0,0.16,4.1,294.0],"asset_uri":"qualia://assets/eucalyptus_pauciflora.m64","ontology_uri":"http://purl.obolibrary.org/obo/NCBITaxon_87675","biological_class":"46,XY","taxon_or_species":"Eucalyptus pauciflora","morphology_traits":["PendulousFalcateLanceolate","DoubleSidedAlphaCutoutTranslucency","SmoothRibboningMottled"],"rdf_types":["biosphere:AngiospermTree"]}],"cohorts":[{"cohort_id":2,"name":"snow_gum_canopy","diameter_min_m":0.015,"diameter_max_m":0.060,"matter_id":4,"asset_uri":"qualia://assets/snow_gum_canopy.m64","taxon_uri":"http://purl.obolibrary.org/obo/NCBITaxon_87675","traits":["PendulousFalcateLanceolate"],"wind_coupled":true}],"lights":[{"id":"solar_key","position":[10.0,20.0,10.0],"direction":[-0.4,-0.8,-0.4],"color_rgb":[1.0,0.97,0.92],"irradiance_wm2":950.0,"decay":2}],"pulse_rules":[{"name":"ridge_breeze","mode":"aura","target_cohort_id":2,"origin":[0.0,3.0,0.0],"influence_radius":35.0,"wind_vector":[3.2,0.1,0.4],"gust_hz":0.65,"phase_rad":0.0}]}"#
    }

    #[test]
    fn run_scaffold_transpiles_and_enforces_parity_report() {
        let res = run_scaffold(sample_scene_json(), None).expect("scaffold succeeds");
        assert_eq!(res.scene_id, "alpine_ridge_01");
        assert_eq!(res.maturity_iri, "env:DraftScaffold");
        assert_eq!(res.provenance_nquin_count, 4);
        assert_eq!(res.parity_views_passed, 4);
        assert!(res.vibescript.contains("direction aura ridge_breeze"));
        assert!(!res.think_trace.contains("THREE."));
        assert!(!res.think_trace.contains("WebGLRenderer"));

        let bad_parity = r#"{"views":[],"thermal_sanity_passed":false,"all_passed":false}"#;
        assert!(matches!(run_scaffold(sample_scene_json(), Some(bad_parity)), Err(ForgeError::ParityGateFailed(_))));
    }
}
