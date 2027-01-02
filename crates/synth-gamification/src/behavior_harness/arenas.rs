// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Canonical arena manifest loading, SHA-256 pinning, and cross-field physics
//! validation for `data/gamification/arenas/manifest.json`.

use std::fs;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

use crate::types::{
    is_valid_sha256_hex, sha256_hex, GamError, GravityRegime, MAX_ORBITAL_ENERGY_DRIFT_BPS,
};

use super::BehaviorPackId;

/// Expected manifest schema tag.
pub const ARENA_MANIFEST_SCHEMA: &str = "synth.gamification.arena-manifest/v1";
/// Expected arena definition schema tag.
pub const ARENA_DEFINITION_SCHEMA: &str = "synth.gamification.arena/v1";

/// Top-level `manifest.json` indexing SHA-256-pinned canonical arenas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaManifest {
    pub schema: String,
    pub version: String,
    pub hash_algorithm: String,
    pub arena_count: usize,
    pub arenas: Vec<ArenaManifestEntry>,
}

impl ArenaManifest {
    /// Locate an arena entry by primary `arena_id` or declared alias.
    pub fn find_entry(&self, id_or_alias: &str) -> Option<&ArenaManifestEntry> {
        self.arenas.iter().find(|entry| {
            entry.arena_id == id_or_alias || entry.aliases.iter().any(|a| a == id_or_alias)
        })
    }
}

/// Pinned manifest entry for a single canonical test arena.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaManifestEntry {
    pub arena_id: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub file: String,
    pub file_bytes: u64,
    pub sha256: String,
    pub gravity_regime: GravityRegime,
    pub surface_gravity_mm_per_s2: u64,
    pub surface_pressure_pa: u64,
    pub vacuum: bool,
    pub b1_ground_gap_enforced: bool,
    pub airborne_acoustics_allowed: bool,
    pub default_illuminant: String,
    pub applicable_behavior_packs: Vec<BehaviorPackId>,
}

/// Physics section of an arena definition JSON file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaPhysics {
    pub gravity_regime: GravityRegime,
    pub surface_gravity_mm_per_s2: u64,
    pub surface_pressure_pa: u64,
    pub vacuum: bool,
    pub airborne_acoustics_allowed: bool,
    pub speed_of_sound_mm_per_s: u64,
    pub orbital_energy_drift_bps_max: u64,
    pub fixed_timestep_us: u64,
    pub determinism_seed_hex: String,
}

/// Grounding policy section of an arena definition JSON file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaGroundingPolicy {
    pub b1_ground_gap_enforced: bool,
    pub b1_ground_gap_waiver_reason: Option<String>,
    pub max_subsurface_penetration_mm: u64,
    pub max_ground_gap_mm: Option<u64>,
}

/// Lighting and EMF defaults declared by a canonical arena.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaLightingAndEmf {
    pub default_illuminant: String,
    pub default_observer_standpoint: String,
    pub default_epistemic_class: String,
    pub min_illuminant_sweep_count: u64,
}

/// Parsed canonical arena JSON definition (`synth.gamification.arena/v1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaDefinition {
    pub schema: String,
    pub arena_id: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub version: String,
    pub title: String,
    pub physics: ArenaPhysics,
    pub grounding_policy: ArenaGroundingPolicy,
    pub lighting_and_emf: ArenaLightingAndEmf,
    pub applicable_behavior_packs: Vec<BehaviorPackId>,
}

fn validate_safe_filename(name: &str) -> Result<(), GamError> {
    if name.is_empty() {
        return Err(GamError::Invariant("arena manifest file name is empty".into()));
    }
    let path = Path::new(name);
    let mut components = path.components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(_)), None) => Ok(()),
        _ => Err(GamError::Invariant(format!(
            "arena manifest file '{name}' must be a single relative filename"
        ))),
    }
}

/// Load `manifest.json`, verify every arena file's size and SHA-256 digest,
/// parse each [`ArenaDefinition`], and verify internal physics consistency.
pub fn load_and_verify_arena_manifest(
    arenas_dir: &Path,
) -> Result<(ArenaManifest, Vec<ArenaDefinition>), GamError> {
    let manifest_bytes = fs::read(arenas_dir.join("manifest.json"))?;
    let manifest: ArenaManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| GamError::Serialization(format!("invalid arena manifest JSON: {e}")))?;

    if manifest.schema != ARENA_MANIFEST_SCHEMA {
        return Err(GamError::Invariant(format!(
            "unexpected arena manifest schema '{}'",
            manifest.schema
        )));
    }
    if manifest.hash_algorithm != "SHA-256" {
        return Err(GamError::Invariant(format!(
            "unsupported hash algorithm '{}'",
            manifest.hash_algorithm
        )));
    }
    if manifest.arena_count != manifest.arenas.len() {
        return Err(GamError::Invariant(format!(
            "arena_count {} != arenas.len() {}",
            manifest.arena_count,
            manifest.arenas.len()
        )));
    }

    let mut definitions = Vec::with_capacity(manifest.arenas.len());
    for entry in &manifest.arenas {
        validate_safe_filename(&entry.file)?;
        if !is_valid_sha256_hex(&entry.sha256) {
            return Err(GamError::InvalidDigest(format!(
                "invalid arena sha256 for '{}'",
                entry.arena_id
            )));
        }
        let bytes = fs::read(arenas_dir.join(&entry.file))?;
        if bytes.len() as u64 != entry.file_bytes {
            return Err(GamError::Invariant(format!(
                "arena '{}' byte length mismatch: expected {}, got {}",
                entry.arena_id,
                entry.file_bytes,
                bytes.len()
            )));
        }
        let actual_sha = sha256_hex(&bytes);
        if actual_sha != entry.sha256 {
            return Err(GamError::InvalidDigest(format!(
                "arena '{}' digest mismatch: expected {}, got {actual_sha}",
                entry.arena_id, entry.sha256
            )));
        }

        let def: ArenaDefinition = serde_json::from_slice(&bytes)
            .map_err(|e| GamError::Serialization(format!("invalid arena '{}': {e}", entry.file)))?;
        verify_arena_definition(&def, entry)?;
        definitions.push(def);
    }

    Ok((manifest, definitions))
}

/// Verify cross-field invariants between an [`ArenaDefinition`] and its manifest entry.
pub fn verify_arena_definition(
    def: &ArenaDefinition,
    entry: &ArenaManifestEntry,
) -> Result<(), GamError> {
    if def.schema != ARENA_DEFINITION_SCHEMA {
        return Err(GamError::Invariant(format!(
            "unexpected arena schema '{}' in '{}'",
            def.schema, def.arena_id
        )));
    }
    if def.arena_id != entry.arena_id || def.aliases != entry.aliases {
        return Err(GamError::Invariant(format!(
            "arena identity mismatch for '{}'",
            entry.arena_id
        )));
    }
    if def.physics.gravity_regime != entry.gravity_regime
        || def.physics.surface_gravity_mm_per_s2 != entry.surface_gravity_mm_per_s2
        || def.physics.surface_pressure_pa != entry.surface_pressure_pa
        || def.physics.vacuum != entry.vacuum
        || def.physics.airborne_acoustics_allowed != entry.airborne_acoustics_allowed
        || def.grounding_policy.b1_ground_gap_enforced != entry.b1_ground_gap_enforced
        || def.lighting_and_emf.default_illuminant != entry.default_illuminant
        || def.applicable_behavior_packs != entry.applicable_behavior_packs
    {
        return Err(GamError::Invariant(format!(
            "arena '{}' disagrees with manifest metadata",
            entry.arena_id
        )));
    }
    if def.physics.vacuum != (def.physics.surface_pressure_pa == 0) {
        return Err(GamError::Invariant(format!(
            "arena '{}' vacuum flag disagrees with pressure {} Pa",
            def.arena_id, def.physics.surface_pressure_pa
        )));
    }
    if def.physics.airborne_acoustics_allowed == def.physics.vacuum {
        return Err(GamError::Invariant(format!(
            "arena '{}' airborne_acoustics_allowed must be false iff vacuum",
            def.arena_id
        )));
    }
    let expected_enforced = !def.physics.gravity_regime.waives_b1_ground_gap();
    if def.grounding_policy.b1_ground_gap_enforced != expected_enforced {
        return Err(GamError::Invariant(format!(
            "arena '{}' b1_ground_gap_enforced must be {expected_enforced} for {:?}",
            def.arena_id, def.physics.gravity_regime
        )));
    }
    if let Some(nominal) = def.physics.gravity_regime.nominal_gravity_mm_per_s2() {
        if def.physics.surface_gravity_mm_per_s2 != nominal {
            return Err(GamError::Invariant(format!(
                "arena '{}' surface gravity {} != nominal {nominal}",
                def.arena_id, def.physics.surface_gravity_mm_per_s2
            )));
        }
    }
    if def.physics.orbital_energy_drift_bps_max > MAX_ORBITAL_ENERGY_DRIFT_BPS {
        return Err(GamError::Invariant(format!(
            "arena '{}' orbital drift ceiling exceeds {MAX_ORBITAL_ENERGY_DRIFT_BPS} bps",
            def.arena_id
        )));
    }
    if def.physics.vacuum && def.physics.speed_of_sound_mm_per_s != 0 {
        return Err(GamError::Invariant(format!(
            "arena '{}' must have speed_of_sound_mm_per_s == 0 in vacuum",
            def.arena_id
        )));
    }
    Ok(())
}
