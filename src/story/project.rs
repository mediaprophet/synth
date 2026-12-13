use qualia_core_db::story_bible::FLICKS_PER_SECOND;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

pub const STORY_PROJECT_DIRS: [&str; 9] = [
    "sources",
    "ontology",
    "bible/characters",
    "bible/styles_emf",
    "bible/locations",
    "scripts",
    "previs/guides",
    "bursts/quarantine",
    "exports",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StoryProjectConfig {
    pub schema: String,
    pub project_did: String,
    pub slug: String,
    pub title: String,
    pub flick_rate_per_second: u64,
    pub default_fps: u32,
    pub license_spdx: String,
    pub attribution: String,
    pub computational_strata: Vec<String>,
    pub emf_sink0_format: String,
    pub mobile_webgl2_max_tu: u8,
}

pub fn seconds_to_flicks(seconds: f64) -> u64 {
    if !seconds.is_finite() || seconds <= 0.0 {
        return 0;
    }
    (seconds * (FLICKS_PER_SECOND as f64)).round() as u64
}

pub fn frames_to_flicks(frames: u64, fps: u32) -> u64 {
    let safe_fps = u64::from(fps.max(1));
    frames.saturating_mul(FLICKS_PER_SECOND / safe_fps)
}

pub fn init_story_project(args: &Value) -> Result<Value, String> {
    let dir_str = args
        .get("project_dir")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "missing required `project_dir`".to_string())?;
    let slug = args
        .get("slug")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("story-0x55");
    let title = args
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Webizen Multi-Scene Story");
    let fps = args
        .get("fps")
        .and_then(Value::as_u64)
        .unwrap_or(24)
        .clamp(12, 120) as u32;
    let license = args
        .get("license_spdx")
        .and_then(Value::as_str)
        .unwrap_or("CC-BY-NC-ND-4.0");

    let upper_lic = license.to_ascii_uppercase();
    if upper_lic.contains("GPL") || upper_lic.contains("BY-SA") {
        return Err(format!(
            "license `{license}` rejected fail-closed: copyleft contamination is incompatible with CC-BY-NC-ND-4.0 / PC-PAYDOWN-1.0"
        ));
    }

    let root = Path::new(dir_str);
    fs::create_dir_all(root).map_err(|e| format!("create `{}` failed: {e}", root.display()))?;
    for sub in STORY_PROJECT_DIRS {
        fs::create_dir_all(root.join(sub))
            .map_err(|e| format!("create `{}/{sub}` failed: {e}", root.display()))?;
    }

    let project_did = format!("did:q42:story:{slug}");
    let cfg = StoryProjectConfig {
        schema: "synth.story-project/v1".to_string(),
        project_did: project_did.clone(),
        slug: slug.to_string(),
        title: title.to_string(),
        flick_rate_per_second: FLICKS_PER_SECOND,
        default_fps: fps,
        license_spdx: license.to_string(),
        attribution: "Copyright (c) 2026 Timothy Charles Holborn".to_string(),
        computational_strata: vec![
            "L0ContinuumField".into(),
            "L1RigidArticulatedKinetics".into(),
            "L2SoftBodyFluidContinuum".into(),
            "L3MolecularChemicalKinetics".into(),
            "L4CellularTissueMorphogenesis".into(),
            "L5EcologicalGeomorphicPlanetary".into(),
            "L6QuantumPhysics".into(),
        ],
        emf_sink0_format: "Rgba16Float".to_string(),
        mobile_webgl2_max_tu: 14,
    };

    let cfg_path = root.join("story_project.json");
    fs::write(
        &cfg_path,
        serde_json::to_vec_pretty(&cfg).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("write story_project.json failed: {e}"))?;

    let yaml_manifest = format!(
        "# yaml-ld-q42 v2 — Webizen AI Synth Story Project Manifest\n\
@context: \"https://ns.webcivics.net/synth-story/v2\"\n\
id: \"{project_did}\"\n\
title: \"{title}\"\n\
license: \"{license}\"\n\
attribution: \"Copyright (c) 2026 Timothy Charles Holborn\"\n\
flickRatePerSecond: {FLICKS_PER_SECOND}\n\
defaultFps: {fps}\n\
computationalHierarchy:\n\
  - L0ContinuumField\n\
  - L1RigidArticulatedKinetics\n\
  - L2SoftBodyFluidContinuum\n\
  - L3MolecularChemicalKinetics\n\
  - L4CellularTissueMorphogenesis\n\
  - L5EcologicalGeomorphicPlanetary\n\
  - L6QuantumPhysics\n\
emfWaveOptics:\n\
  sink0DisplayFormat: Rgba16Float\n\
  sink1EcologicalFormat: EmfEcologicalFlux16\n\
  mobileWebGl2GlslEs300MaxTextureUnits: 14\n"
    );
    let manifest_path = root.join("manifest.q42.yaml");
    fs::write(&manifest_path, yaml_manifest.as_bytes())
        .map_err(|e| format!("write manifest.q42.yaml failed: {e}"))?;

    fs::write(
        root.join("ontology/synth-story-bible.n3"),
        qualia_core_db::story_bible::SYNTH_STORY_BIBLE_N3.as_bytes(),
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        root.join("ontology/synth-story-bible.shacl.n3"),
        qualia_core_db::story_bible::SYNTH_STORY_BIBLE_SHACL_N3.as_bytes(),
    )
    .map_err(|e| e.to_string())?;

    Ok(json!({
        "status": "ok",
        "project_did": project_did,
        "project_dir": root.to_string_lossy(),
        "manifest_q42_yaml": manifest_path.to_string_lossy(),
        "flick_rate_per_second": FLICKS_PER_SECOND,
        "frame_duration_flicks": frames_to_flicks(1, fps),
    }))
}

pub fn load_project_config(project_dir: &Path) -> Result<StoryProjectConfig, String> {
    let raw = fs::read_to_string(project_dir.join("story_project.json")).map_err(|e| {
        format!(
            "load story_project.json in `{}` failed: {e}",
            project_dir.display()
        )
    })?;
    serde_json::from_str(&raw).map_err(|e| format!("parse story_project.json failed: {e}"))
}
