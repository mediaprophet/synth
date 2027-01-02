// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! QualiaDB ecosystem manifest emitters for `synth auto-realism`:
//! - `realism_rig.q42.yaml` (`yaml-ld-q42/v2`, `L0`–`L6QuantumPhysics`)
//! - `realism_rig.vibe` (pure VibeScript `0.1` accessor module)
//! - `materials/dag/<sha256>.q42.yaml` (`yaml-ld-q42/v2` procedural SVT DAG recipe)

use crate::auto_realism::presets::SceneCinematographyRig;
use serde::Serialize;

const CANONICAL_LAYERS: [&str; 7] = [
    "L0Continuum",
    "L1RigidArticulatedPgaXpbd",
    "L2SoftBodyFluid",
    "L3MolecularChemical",
    "L4CellularBiological",
    "L5EcologicalGeomorphic",
    "L6QuantumPhysics",
];

#[derive(Serialize)]
struct YamlLdContext<'a> {
    q42: &'a str,
    synth: &'a str,
    values: &'a str,
    spc: &'a str,
}

#[derive(Serialize)]
struct RealismRigYamlLdEnvelope<'a> {
    #[serde(rename = "@context")]
    context: YamlLdContext<'a>,
    #[serde(rename = "@id")]
    id: String,
    #[serde(rename = "@type")]
    typ: &'a str,
    schema: &'a str,
    license_policy: &'a str,
    maturity_tier: &'a str,
    multi_scale_layers: [&'a str; 7],
    rig: &'a SceneCinematographyRig,
}

#[derive(Serialize)]
struct DagRecipeYamlLdEnvelope<'a> {
    #[serde(rename = "@context")]
    context: YamlLdContext<'a>,
    #[serde(rename = "@id")]
    id: String,
    #[serde(rename = "@type")]
    typ: &'a str,
    schema: &'a str,
    license_policy: &'a str,
    maturity_tier: &'a str,
    multi_scale_layers: [&'a str; 7],
    recipe: serde_json::Value,
}

fn default_context() -> YamlLdContext<'static> {
    YamlLdContext {
        q42: "https://ns.civics.au/qualiadb/core#",
        synth: "https://ns.civics.au/qualiadb/synth#",
        values: "https://ns.webcivics.net/values/",
        spc: "https://ns.webcivics.net/social-permissive-commons/",
    }
}

fn prepend_yaml_12(body: String) -> String {
    let trimmed = body.trim_start();
    if trimmed.starts_with("%YAML") {
        body
    } else if trimmed.starts_with("---") {
        format!("%YAML 1.2\n{body}")
    } else {
        format!("%YAML 1.2\n---\n{body}")
    }
}

/// Encode a `SceneCinematographyRig` as canonical `%YAML 1.2` `yaml-ld-q42/v2`.
pub fn encode_realism_rig_yaml_ld(
    entity_uri: &str,
    rig: &SceneCinematographyRig,
) -> Result<Vec<u8>, String> {
    let envelope = RealismRigYamlLdEnvelope {
        context: default_context(),
        id: format!("{entity_uri}#realism-rig"),
        typ: "synth:RealismSceneRig",
        schema: "yaml-ld-q42/v2",
        license_policy: "PC-PAYDOWN-1.0",
        maturity_tier: "M1",
        multi_scale_layers: CANONICAL_LAYERS,
        rig,
    };
    let yaml = serde_yaml::to_string(&envelope)
        .map_err(|e| format!("serialize realism_rig.q42.yaml: {e}"))?;
    Ok(prepend_yaml_12(yaml).into_bytes())
}

/// Encode a companion pure VibeScript `0.1` module exposing the active cinematography rig.
pub fn encode_realism_rig_vibe(rig: &SceneCinematographyRig) -> Vec<u8> {
    let src = format!(
        "// Auto-realism scene rig — VibeScript 0.1 ({archetype}, tier {tier})\n\
         // Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0\n\
         module realism_rig;\n\n\
         pure fn techniques_active() -> i64 {{\n    return {techniques};\n}}\n\n\
         pure fn sun_elevation_deg() -> f64 {{\n    return {sun_el:.4};\n}}\n\n\
         pure fn sun_irradiance_w_m2() -> f64 {{\n    return {sun_irrad:.4};\n}}\n\n\
         pure fn exposure_ev100_target() -> f64 {{\n    return {ev100:.4};\n}}\n\n\
         pure fn volumetric_fog_density() -> f64 {{\n    return {fog_d:.6};\n}}\n\n\
         pure fn bloom_intensity() -> f64 {{\n    return {bloom_i:.4};\n}}\n\n\
         pure fn harding_flash_guard_hz_max() -> f64 {{\n    return {harding:.4};\n}}\n\n\
         pure fn water_caustics_enabled() -> bool {{\n    return {caustics};\n}}\n",
        archetype = rig.archetype.as_str(),
        tier = rig.density_tier,
        techniques = rig.techniques_active,
        sun_el = rig.sun_elevation_deg,
        sun_irrad = rig.sun_irradiance_w_m2,
        ev100 = rig.exposure_ev100_target,
        fog_d = rig.volumetric_fog_density,
        bloom_i = rig.bloom_intensity,
        harding = rig.harding_flash_guard_hz_max,
        caustics = if rig.water_caustics_enabled { "true" } else { "false" },
    );
    src.into_bytes()
}

/// Encode a canonical procedural SVT DAG recipe JSON blob as `yaml-ld-q42/v2`.
pub fn encode_dag_recipe_yaml_ld(recipe_json_bytes: &[u8], recipe_sha: &str) -> Result<Vec<u8>, String> {
    let recipe_val: serde_json::Value = serde_json::from_slice(recipe_json_bytes)
        .map_err(|e| format!("decode canonical DAG recipe for yaml-ld-q42: {e}"))?;
    let envelope = DagRecipeYamlLdEnvelope {
        context: default_context(),
        id: format!("urn:qualia:material-dag:sha256:{recipe_sha}"),
        typ: "synth:ProceduralMaterialDagRecipe",
        schema: "yaml-ld-q42/v2",
        license_policy: "PC-PAYDOWN-1.0",
        maturity_tier: "M1",
        multi_scale_layers: CANONICAL_LAYERS,
        recipe: recipe_val,
    };
    let yaml = serde_yaml::to_string(&envelope)
        .map_err(|e| format!("serialize material DAG .q42.yaml: {e}"))?;
    Ok(prepend_yaml_12(yaml).into_bytes())
}
