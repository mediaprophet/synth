// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Per-scene physical ownership/placement record for a tracked prop.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PropOwnershipState {
    pub prop_id: String,
    /// Character ID or stage blocking anchor holding/bearing the prop.
    pub holder_or_location_id: String,
    pub present: bool,
    /// When `holder_or_location_id` changes between consecutive continuous scenes, this field
    /// MUST identify the prior holder/anchor to prove an intentional transfer rather than teleportation.
    #[serde(default)]
    pub transferred_from: Option<String>,
}

/// Per-scene physical wardrobe surface state (damage & wetness) for a character.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WardrobeSurfaceState {
    pub character_id: String,
    pub wardrobe_id: String,
    /// Surface wetness ratio in `[0.0, 1.0]`.
    pub wetness: f32,
    /// Surface wear/tear/mud damage ratio in `[0.0, 1.0]`.
    pub damage: f32,
    /// Explicit costume swap between scenes (permits wetness/damage reset without a time jump).
    #[serde(default)]
    pub explicit_wardrobe_change: bool,
}

/// Per-scene lighting & solar clock state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneLightingClock {
    /// Minutes since local midnight in `[0.0, 1440.0]`.
    pub time_of_day_minutes: f32,
    pub solar_elevation_deg: f32,
    pub weather_iri: String,
}

/// World-state snapshot for a single ordered scene in the Continuity State Ledger.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneContinuitySnapshot {
    pub scene_index: u32,
    pub scene_id: String,
    pub location_id: String,
    /// When `true`, declares an intentional temporal jump or continuity reset so lighting clock,
    /// prop ownership, and wardrobe surface states may legally reset.
    #[serde(default)]
    pub time_jump_reset: bool,
    pub lighting: SceneLightingClock,
    #[serde(default)]
    pub props: Vec<PropOwnershipState>,
    #[serde(default)]
    pub wardrobe_states: Vec<WardrobeSurfaceState>,
}

/// Machine-readable continuity contradiction codes emitted fail-closed by `ContinuityStateLedger`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContinuityViolationCode {
    NonMonotonicSceneOrder,
    PropTeleportedWithoutTransfer,
    PropVanishedWithoutReset,
    WardrobeDamageRegressedWithoutReset,
    WardrobeWetnessRegressedWithoutReset,
    LightingClockRegressedWithoutReset,
    UnknownLocationReference,
    UnknownCharacterReference,
    DuplicatePropInScene,
    DuplicateCharacterWardrobeInScene,
    InvalidStateRange,
}

/// A single fail-closed continuity violation between or within scenes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContinuityViolation {
    pub code: ContinuityViolationCode,
    pub scene_id: String,
    pub subject_id: String,
    pub detail: String,
}

/// Persistent multi-scene physical state ledger preventing continuity bloopers (Vol I §4.4).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ContinuityStateLedger {
    pub snapshots: Vec<SceneContinuitySnapshot>,
}

impl ContinuityStateLedger {
    /// Detects all physical continuity contradictions across scenes:
    /// - Strictly increasing `scene_index`
    /// - Known location and character references (when non-empty registries are provided)
    /// - Lighting `time_of_day_minutes` monotonicity unless `time_jump_reset == true`
    /// - Prop ownership persistence (detects teleportation without `transferred_from` and
    ///   unexplained prop disappearance/vanishing between consecutive continuous scenes)
    /// - Wardrobe damage and wetness non-regression unless `time_jump_reset` or
    ///   `explicit_wardrobe_change` is declared
    pub fn detect_violations(
        &self,
        known_character_ids: &[&str],
        known_location_ids: &[&str],
    ) -> Vec<ContinuityViolation> {
        let mut violations = Vec::new();
        let char_set: BTreeSet<&str> = known_character_ids.iter().copied().collect();
        let loc_set: BTreeSet<&str> = known_location_ids.iter().copied().collect();

        let mut prev_scene_index: Option<u32> = None;
        let mut prev_time_of_day: Option<f32> = None;
        let mut prev_props: BTreeMap<String, PropOwnershipState> = BTreeMap::new();
        let mut prev_wardrobe: BTreeMap<String, WardrobeSurfaceState> = BTreeMap::new();

        for snap in &self.snapshots {
            if let Some(prev_idx) = prev_scene_index {
                if snap.scene_index <= prev_idx {
                    violations.push(ContinuityViolation {
                        code: ContinuityViolationCode::NonMonotonicSceneOrder,
                        scene_id: snap.scene_id.clone(),
                        subject_id: snap.scene_id.clone(),
                        detail: format!(
                            "scene_index {} is not strictly greater than previous scene_index {}",
                            snap.scene_index, prev_idx
                        ),
                    });
                }
            }

            if !loc_set.is_empty() && !loc_set.contains(snap.location_id.as_str()) {
                violations.push(ContinuityViolation {
                    code: ContinuityViolationCode::UnknownLocationReference,
                    scene_id: snap.scene_id.clone(),
                    subject_id: snap.location_id.clone(),
                    detail: format!(
                        "location_id `{}` is not registered in LocationChronotopeSpecV2",
                        snap.location_id
                    ),
                });
            }

            // Lighting clock range + monotonicity.
            let tod = snap.lighting.time_of_day_minutes;
            if !tod.is_finite() || !(0.0..=1440.0).contains(&tod) {
                violations.push(ContinuityViolation {
                    code: ContinuityViolationCode::InvalidStateRange,
                    scene_id: snap.scene_id.clone(),
                    subject_id: "lighting.time_of_day_minutes".to_string(),
                    detail: format!("time_of_day_minutes must be in [0.0, 1440.0] (got {tod})"),
                });
            } else if !snap.time_jump_reset {
                if let Some(prev_tod) = prev_time_of_day {
                    if tod + 1e-4 < prev_tod {
                        violations.push(ContinuityViolation {
                            code: ContinuityViolationCode::LightingClockRegressedWithoutReset,
                            scene_id: snap.scene_id.clone(),
                            subject_id: "lighting.time_of_day_minutes".to_string(),
                            detail: format!(
                                "time_of_day_minutes regressed from {prev_tod:.2} to {tod:.2} without time_jump_reset"
                            ),
                        });
                    }
                }
            }

            if !snap.lighting.solar_elevation_deg.is_finite()
                || !(-90.0..=90.0).contains(&snap.lighting.solar_elevation_deg)
            {
                violations.push(ContinuityViolation {
                    code: ContinuityViolationCode::InvalidStateRange,
                    scene_id: snap.scene_id.clone(),
                    subject_id: "lighting.solar_elevation_deg".to_string(),
                    detail: format!(
                        "solar_elevation_deg must be in [-90.0, 90.0] (got {})",
                        snap.lighting.solar_elevation_deg
                    ),
                });
            }

            // Prop ownership continuity.
            let mut seen_props = BTreeSet::new();
            let mut current_props: BTreeMap<String, PropOwnershipState> = BTreeMap::new();
            for prop in &snap.props {
                if !seen_props.insert(prop.prop_id.as_str()) {
                    violations.push(ContinuityViolation {
                        code: ContinuityViolationCode::DuplicatePropInScene,
                        scene_id: snap.scene_id.clone(),
                        subject_id: prop.prop_id.clone(),
                        detail: format!(
                            "prop `{}` appears multiple times in scene `{}`",
                            prop.prop_id, snap.scene_id
                        ),
                    });
                    continue;
                }
                if !snap.time_jump_reset {
                    if let Some(prev) = prev_props.get(&prop.prop_id) {
                        if prev.present && !prop.present {
                            violations.push(ContinuityViolation {
                                code: ContinuityViolationCode::PropVanishedWithoutReset,
                                scene_id: snap.scene_id.clone(),
                                subject_id: prop.prop_id.clone(),
                                detail: format!(
                                    "prop `{}` was present at `{}` in previous scene and vanished without time_jump_reset",
                                    prop.prop_id, prev.holder_or_location_id
                                ),
                            });
                        } else if prev.present
                            && prop.present
                            && prev.holder_or_location_id != prop.holder_or_location_id
                        {
                            let valid_transfer = prop
                                .transferred_from
                                .as_deref()
                                .map(|from| from == prev.holder_or_location_id)
                                .unwrap_or(false);
                            if !valid_transfer {
                                violations.push(ContinuityViolation {
                                    code: ContinuityViolationCode::PropTeleportedWithoutTransfer,
                                    scene_id: snap.scene_id.clone(),
                                    subject_id: prop.prop_id.clone(),
                                    detail: format!(
                                        "prop `{}` moved from `{}` to `{}` without matching transferred_from or time_jump_reset",
                                        prop.prop_id,
                                        prev.holder_or_location_id,
                                        prop.holder_or_location_id
                                    ),
                                });
                            }
                        }
                    }
                }
                current_props.insert(prop.prop_id.clone(), prop.clone());
            }

            // Detect props that were present in the previous continuous scene and omitted entirely.
            if !snap.time_jump_reset {
                for (prop_id, prev) in &prev_props {
                    if prev.present && !current_props.contains_key(prop_id) {
                        violations.push(ContinuityViolation {
                            code: ContinuityViolationCode::PropVanishedWithoutReset,
                            scene_id: snap.scene_id.clone(),
                            subject_id: prop_id.clone(),
                            detail: format!(
                                "prop `{prop_id}` tracked at `{}` in previous scene is missing from scene `{}` without time_jump_reset",
                                prev.holder_or_location_id, snap.scene_id
                            ),
                        });
                    }
                }
            }

            // Wardrobe damage & wetness continuity.
            let mut seen_chars = BTreeSet::new();
            let mut current_wardrobe: BTreeMap<String, WardrobeSurfaceState> = BTreeMap::new();
            for ws in &snap.wardrobe_states {
                if !seen_chars.insert(ws.character_id.as_str()) {
                    violations.push(ContinuityViolation {
                        code: ContinuityViolationCode::DuplicateCharacterWardrobeInScene,
                        scene_id: snap.scene_id.clone(),
                        subject_id: ws.character_id.clone(),
                        detail: format!(
                            "character `{}` has duplicate wardrobe state in scene `{}`",
                            ws.character_id, snap.scene_id
                        ),
                    });
                    continue;
                }
                if !char_set.is_empty() && !char_set.contains(ws.character_id.as_str()) {
                    violations.push(ContinuityViolation {
                        code: ContinuityViolationCode::UnknownCharacterReference,
                        scene_id: snap.scene_id.clone(),
                        subject_id: ws.character_id.clone(),
                        detail: format!(
                            "character `{}` is not registered in CharacterBibleSpecV2",
                            ws.character_id
                        ),
                    });
                }
                if !ws.wetness.is_finite() || !(0.0..=1.0).contains(&ws.wetness) {
                    violations.push(ContinuityViolation {
                        code: ContinuityViolationCode::InvalidStateRange,
                        scene_id: snap.scene_id.clone(),
                        subject_id: ws.character_id.clone(),
                        detail: format!("wardrobe wetness must be in [0.0, 1.0] (got {})", ws.wetness),
                    });
                }
                if !ws.damage.is_finite() || !(0.0..=1.0).contains(&ws.damage) {
                    violations.push(ContinuityViolation {
                        code: ContinuityViolationCode::InvalidStateRange,
                        scene_id: snap.scene_id.clone(),
                        subject_id: ws.character_id.clone(),
                        detail: format!("wardrobe damage must be in [0.0, 1.0] (got {})", ws.damage),
                    });
                }

                if !snap.time_jump_reset && !ws.explicit_wardrobe_change {
                    if let Some(prev_ws) = prev_wardrobe.get(&ws.character_id) {
                        if prev_ws.wardrobe_id == ws.wardrobe_id {
                            if ws.damage + 1e-4 < prev_ws.damage {
                                violations.push(ContinuityViolation {
                                    code: ContinuityViolationCode::WardrobeDamageRegressedWithoutReset,
                                    scene_id: snap.scene_id.clone(),
                                    subject_id: ws.character_id.clone(),
                                    detail: format!(
                                        "wardrobe `{}` damage regressed from {:.2} to {:.2} without explicit_wardrobe_change or time_jump_reset",
                                        ws.wardrobe_id, prev_ws.damage, ws.damage
                                    ),
                                });
                            }
                            if ws.wetness + 1e-4 < prev_ws.wetness {
                                violations.push(ContinuityViolation {
                                    code: ContinuityViolationCode::WardrobeWetnessRegressedWithoutReset,
                                    scene_id: snap.scene_id.clone(),
                                    subject_id: ws.character_id.clone(),
                                    detail: format!(
                                        "wardrobe `{}` wetness regressed from {:.2} to {:.2} without explicit_wardrobe_change or time_jump_reset",
                                        ws.wardrobe_id, prev_ws.wetness, ws.wetness
                                    ),
                                });
                            }
                        }
                    }
                }
                current_wardrobe.insert(ws.character_id.clone(), ws.clone());
            }

            prev_scene_index = Some(snap.scene_index);
            prev_time_of_day = Some(tod);
            prev_props = current_props;
            prev_wardrobe = current_wardrobe;
        }

        violations
    }

    /// Fail-closed validation returning `Err(violations)` whenever any contradiction exists.
    pub fn validate_fail_closed(
        &self,
        known_character_ids: &[&str],
        known_location_ids: &[&str],
    ) -> Result<(), Vec<ContinuityViolation>> {
        let violations = self.detect_violations(known_character_ids, known_location_ids);
        if violations.is_empty() {
            Ok(())
        } else {
            Err(violations)
        }
    }
}
