// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

use super::character_assets::{
    CharacterTurnaroundSheet, LabanEffortProfile, P64ModelPin, VocalTimbreProfile,
};
use super::digest_validation::BibleValidationIssue;
use super::style_spec::OklchChromophoreSwatch;
use crate::story::bible_and_script::CharacterBibleEntry;

/// Full Volume I §4.2 Character Bible specification extending `CharacterBibleEntry`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CharacterBibleSpecV2 {
    #[serde(flatten)]
    pub core: CharacterBibleEntry,
    pub role_id: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub ssm1_morphology_uri: Option<String>,
    #[serde(default)]
    pub mrp1_facs52_uri: Option<String>,
    pub turnaround_sheet: CharacterTurnaroundSheet,
    #[serde(default)]
    pub model_pins: Vec<P64ModelPin>,
    pub laban_effort: LabanEffortProfile,
    pub vocal_timbre: VocalTimbreProfile,
    #[serde(default)]
    pub chromophore_swatches: Vec<OklchChromophoreSwatch>,
    /// Mandatory QECP-87 (`Ed25519 + ML-DSA-87`) signed consent bundle file path for living
    /// natural persons (or voice derived from a natural person).
    #[serde(default)]
    pub qecp87_consent_file_ref: Option<String>,
}

impl CharacterBibleSpecV2 {
    /// Returns the effective QECP-87 consent file reference from either `qecp87_consent_file_ref`
    /// or `core.qecp_consent_file`.
    pub fn effective_consent_file_ref(&self) -> Option<&str> {
        self.qecp87_consent_file_ref
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                self.core
                    .qecp_consent_file
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
            })
    }

    pub fn validate(&self) -> Vec<BibleValidationIssue> {
        let mut issues = Vec::new();
        let id = self.core.id.as_str();
        if id.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "CharacterBibleSpecV2",
                "<missing-id>",
                "character core.id must not be empty",
            ));
        }
        if self.core.name.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "CharacterBibleSpecV2",
                id,
                "character core.name must not be empty",
            ));
        }
        if self.role_id.trim().is_empty() {
            issues.push(BibleValidationIssue::new(
                "CharacterBibleSpecV2",
                id,
                "role_id must not be empty",
            ));
        }

        // Human-dignity / living natural person guardrails (Vol I §1.3 & §4.2).
        if self.core.depicts_living_natural_person {
            if self.core.typed_as_owl_thing_or_artifact {
                issues.push(BibleValidationIssue::new(
                    "CharacterBibleSpecV2",
                    id,
                    "living natural person must be modeled via bio:NaturalPersonShape, never owl:Thing or PhysicalArtifact",
                ));
            }
            if self.core.consent_revoked {
                issues.push(BibleValidationIssue::new(
                    "CharacterBibleSpecV2",
                    id,
                    "consent_revoked is true for living natural person; failing closed",
                ));
            }
            if !(self.core.qecp_ed25519_verified && self.core.qecp_ml_dsa_87_verified) {
                issues.push(BibleValidationIssue::new(
                    "CharacterBibleSpecV2",
                    id,
                    "living natural person requires verified CNSA 2.0 QECP-87 (Ed25519 + ML-DSA-87) consent",
                ));
            }
            match self.effective_consent_file_ref() {
                Some(path) if path.trim().ends_with(".qecp") => {}
                Some(path) => {
                    issues.push(BibleValidationIssue::new(
                        "CharacterBibleSpecV2",
                        id,
                        format!(
                            "qecp87_consent_file_ref `{path}` must reference a signed `.qecp` consent bundle"
                        ),
                    ));
                }
                None => {
                    issues.push(BibleValidationIssue::new(
                        "CharacterBibleSpecV2",
                        id,
                        "living natural person requires mandatory QECP-87 `.qecp` consent file reference",
                    ));
                }
            }
        } else if !self.vocal_timbre.is_synthetic_vocal_tract {
            // Even for fictional avatars, a voice derived from a real performer requires consent.
            if self.core.consent_revoked {
                issues.push(BibleValidationIssue::new(
                    "CharacterBibleSpecV2",
                    id,
                    "voice performer consent is revoked; failing closed",
                ));
            }
            if !(self.core.qecp_ed25519_verified && self.core.qecp_ml_dsa_87_verified) {
                issues.push(BibleValidationIssue::new(
                    "CharacterBibleSpecV2",
                    id,
                    "living natural person requires verified CNSA 2.0 QECP-87 (Ed25519 + ML-DSA-87) consent",
                ));
            }
            match self.effective_consent_file_ref() {
                Some(path) if path.trim().ends_with(".qecp") => {}
                _ => {
                    issues.push(BibleValidationIssue::new(
                        "CharacterBibleSpecV2",
                        id,
                        "non-synthetic voice profile requires a QECP-87 `.qecp` performer consent file reference",
                    ));
                }
            }
        }

        issues.extend(self.turnaround_sheet.validate(id));
        for pin in &self.model_pins {
            issues.extend(pin.validate(id));
        }
        issues.extend(self.laban_effort.validate(id));
        issues.extend(self.vocal_timbre.validate(id));
        for swatch in &self.chromophore_swatches {
            issues.extend(swatch.validate(id));
        }
        issues
    }
}
