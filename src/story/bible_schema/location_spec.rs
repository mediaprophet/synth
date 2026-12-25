// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

use super::digest_validation::BibleValidationIssue;
use crate::story::bible_and_script::LocationChronotopeEntry;

/// Persistent geodetic / topological stage location specification (Vol I §4.4).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LocationChronotopeSpecV2 {
    #[serde(flatten)]
    pub core: LocationChronotopeEntry,
    /// WGS84 ellipsoidal altitude in meters.
    pub altitude_m: f64,
    /// Solar azimuth in degrees `[0.0, 360.0]`.
    pub solar_azimuth_deg: f32,
    /// Solar elevation in degrees `[-90.0, 90.0]`.
    pub solar_elevation_deg: f32,
    pub season_biome_iri: String,
    pub acoustic_ir_path: String,
    pub stage_10d_ref: String,
    #[serde(default)]
    pub blocking_anchors: Vec<String>,
}

impl LocationChronotopeSpecV2 {
    pub fn validate(&self) -> Vec<BibleValidationIssue> {
        let mut issues = Vec::new();
        let id = self.core.id.as_str();
        if id.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                "<missing-id>",
                "location core.id must not be empty",
            ));
        }
        if self.core.name.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                "location core.name must not be empty",
            ));
        }
        if !self.core.latitude_deg.is_finite() || !(-90.0..=90.0).contains(&self.core.latitude_deg)
        {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                format!(
                    "WGS84 latitude_deg must be finite in [-90.0, 90.0] (got {})",
                    self.core.latitude_deg
                ),
            ));
        }
        if !self.core.longitude_deg.is_finite()
            || !(-180.0..=180.0).contains(&self.core.longitude_deg)
        {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                format!(
                    "WGS84 longitude_deg must be finite in [-180.0, 180.0] (got {})",
                    self.core.longitude_deg
                ),
            ));
        }
        if !self.altitude_m.is_finite() || !(-500.0..=9000.0).contains(&self.altitude_m) {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                format!(
                    "WGS84 altitude_m must be finite in [-500.0, 9000.0] (got {})",
                    self.altitude_m
                ),
            ));
        }
        if !self.solar_azimuth_deg.is_finite() || !(0.0..=360.0).contains(&self.solar_azimuth_deg) {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                format!(
                    "solar_azimuth_deg must be finite in [0.0, 360.0] (got {})",
                    self.solar_azimuth_deg
                ),
            ));
        }
        if !self.solar_elevation_deg.is_finite()
            || !(-90.0..=90.0).contains(&self.solar_elevation_deg)
        {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                format!(
                    "solar_elevation_deg must be finite in [-90.0, 90.0] (got {})",
                    self.solar_elevation_deg
                ),
            ));
        }
        if self.season_biome_iri.trim().is_empty() || !self.season_biome_iri.contains(':') {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                "season_biome_iri must be a non-empty IRI",
            ));
        }
        if self.acoustic_ir_path.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                "acoustic_ir_path must not be empty",
            ));
        }
        if self.core.room_tone_qac_uri.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                "room_tone_qac_uri must not be empty",
            ));
        }
        let stage = self.stage_10d_ref.trim();
        if stage.is_empty() || !stage.ends_with(".10d") {
            issues.push(BibleValidationIssue::new(
                "LocationChronotopeSpecV2",
                id,
                format!(
                    "stage_10d_ref `{}` must reference a `.10d` stage container",
                    self.stage_10d_ref
                ),
            ));
        }
        issues
    }
}
