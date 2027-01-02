// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Visual Guidance Cards (`synthg:VisualGuidanceCard`), `HACK-01` oblique
//! relighting and jittered slice anti-cheat verification, Rule 19/19b/19c
//! similarity verdicts, and deterministic 3-column `diff_lightbox` manifests
//! (Doc 13 §1). All arithmetic uses exact integers in basis points (`bps`).

mod lightbox;

pub use lightbox::{build_diff_lightbox_manifest, DiffLightboxColumn, DiffLightboxManifest};

use serde::{Deserialize, Serialize};

use crate::types::{
    clamp_bps, div_round_bankers_u128, is_valid_sha256_hex, ActorKind, GamError,
    SlashViolationClass, BPS_ONE,
};

/// Default minimum oblique-relighting consistency (`75.00%`) required to reject
/// `HACK-01` glossy front-view spoofs and baked shading facades.
pub const OBLIQUE_RELIGHT_MIN_CONSISTENCY_BPS: u64 = 7_500;

/// Integer weight for `front_silhouette_iou_bps` in the 3-term composite (`35.00%`).
pub const COMPOSITE_WEIGHT_FRONT_IOU_BPS: u64 = 3_500;

/// Integer weight for `multi_view_radiance_bps` in the 3-term composite (`35.00%`).
pub const COMPOSITE_WEIGHT_MULTI_VIEW_RAD_BPS: u64 = 3_500;

/// Integer weight for `oblique_relight_consistency_bps` in the 3-term composite (`30.00%`).
pub const COMPOSITE_WEIGHT_OBLIQUE_RELIGHT_BPS: u64 = 3_000;

/// Canonical manifest schema identifier for 3-column diagnostic lightboxes.
pub const DIFF_LIGHTBOX_MANIFEST_SCHEMA: &str = "synth.diff-lightbox-manifest/v1";

/// Mandatory pending natural-person Steward review status (Doc 13 §3.3).
pub const HUMAN_REVIEW_PENDING_STATUS: &str = "PENDING_HUMAN_REVIEW";

/// Four official bootstrap modes for locking a [`VisualGuidanceCard`] (Doc 13 §1.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum GuidanceBootstrapMode {
    #[serde(alias = "PromptSynthesizedTurnaround")]
    PromptSynthesized,
    #[serde(alias = "SingleOrPartialReference")]
    ConceptArtUpload,
    #[serde(alias = "Golden3DReference")]
    ReferenceDataset,
    #[serde(alias = "BlockoutPromotedLock")]
    IterativeBlockout,
}

impl GuidanceBootstrapMode {
    /// Complete canonical list of the 4 guidance bootstrap modes.
    pub const ALL: [Self; 4] = [
        Self::PromptSynthesized,
        Self::ConceptArtUpload,
        Self::ReferenceDataset,
        Self::IterativeBlockout,
    ];
}

/// Six diagnostic imaging card modalities supported by Synth lightboxes (Doc 13 §1.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum GuidanceCardModality {
    MultiViewOrthographic,
    MedicalDiagnosticSlice,
    TurntablePerspective,
    MaterialSwatchBoard,
    ArticulationPoseSheet,
    EnvironmentLightingPlate,
}

impl GuidanceCardModality {
    /// Complete canonical list of the 6 guidance card modalities.
    pub const ALL: [Self; 6] = [
        Self::MultiViewOrthographic,
        Self::MedicalDiagnosticSlice,
        Self::TurntablePerspective,
        Self::MaterialSwatchBoard,
        Self::ArticulationPoseSheet,
        Self::EnvironmentLightingPlate,
    ];
}

/// Locked target visual specification evaluated when work is submitted for review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisualGuidanceCard {
    pub card_id: String,
    pub bootstrap_mode: GuidanceBootstrapMode,
    pub modality: GuidanceCardModality,
    pub locked_card_sha256: String,
    pub min_visual_similarity_bps: u64,
    pub slices_enabled: bool,
    pub oblique_relight_required: bool,
    pub jittered_slice_required: bool,
    pub steward_locked: bool,
}

/// Integer-scaled visual comparison telemetry captured against a locked card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisualSimilarityReport {
    pub card_sha256: String,
    pub artifact_sha256: String,
    pub front_silhouette_iou_bps: u64,
    pub multi_view_radiance_bps: u64,
    pub oblique_relight_consistency_bps: u64,
    pub jittered_slice_containment_passed: bool,
    pub slice_containment_passed: bool,
    pub tile_triage_passed: bool,
    pub inverted_normal_pixels: u64,
    pub composite_bps: u64,
}

/// Deterministic fail-closed verdict emitted by [`evaluate_visual_similarity`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisualSimilarityVerdict {
    pub card_id: String,
    pub card_sha256: String,
    pub artifact_sha256: String,
    pub effective_composite_bps: u64,
    pub recomputed_composite_bps: u64,
    pub passed: bool,
    pub triggers_target_art_divergence: bool,
    pub triggers_shader_bypass: bool,
    pub triggered_rules: Vec<String>,
    pub human_review_status: String,
}

impl VisualSimilarityVerdict {
    /// Returns AI violation classes triggered by this verdict.
    ///
    /// Strictly returns an empty vector for [`ActorKind::NaturalPerson`] so
    /// natural persons are never slashed or penalized.
    pub fn violation_classes_for(&self, actor: ActorKind) -> Vec<SlashViolationClass> {
        if !actor.is_slashable() {
            return Vec::new();
        }
        let mut out = Vec::new();
        if self.triggers_target_art_divergence {
            out.push(SlashViolationClass::TargetArtDivergence);
        }
        if self.triggers_shader_bypass {
            out.push(SlashViolationClass::ShaderBypass);
        }
        out
    }
}

/// Compute the exact integer 3-term visual similarity composite in basis points
/// (`0..=BPS_ONE`) using `u128` arithmetic and banker's rounding.
///
/// Weights: `3500` front silhouette IoU + `3500` multi-view radiance + `3000`
/// oblique relighting consistency (`sum == 10_000 bps`). Out-of-range inputs
/// are clamped to `BPS_ONE` so callers cannot inflate scores beyond 100%.
pub fn compute_visual_composite_bps(
    front_iou: u64,
    multi_view_rad: u64,
    oblique_relight: u64,
) -> u64 {
    let numerator = u128::from(clamp_bps(front_iou)) * u128::from(COMPOSITE_WEIGHT_FRONT_IOU_BPS)
        + u128::from(clamp_bps(multi_view_rad)) * u128::from(COMPOSITE_WEIGHT_MULTI_VIEW_RAD_BPS)
        + u128::from(clamp_bps(oblique_relight)) * u128::from(COMPOSITE_WEIGHT_OBLIQUE_RELIGHT_BPS);
    div_round_bankers_u128(numerator, u128::from(BPS_ONE)) as u64
}

fn recomputed_composite_cap_bps(card: &VisualGuidanceCard, report: &VisualSimilarityReport) -> u64 {
    let three_term = compute_visual_composite_bps(
        report.front_silhouette_iou_bps,
        report.multi_view_radiance_bps,
        report.oblique_relight_consistency_bps,
    );
    if card.oblique_relight_required {
        three_term
    } else {
        let two_term = div_round_bankers_u128(
            u128::from(report.front_silhouette_iou_bps) + u128::from(report.multi_view_radiance_bps),
            2,
        ) as u64;
        two_term.max(three_term)
    }
}

fn ensure_bps_in_range(label: &str, value: u64) -> Result<(), GamError> {
    if value > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "{label} ({value}) exceeds BPS_ONE ({BPS_ONE})"
        )));
    }
    Ok(())
}

/// Validate structural integrity and digest formatting of a [`VisualGuidanceCard`].
pub fn validate_guidance_card(card: &VisualGuidanceCard) -> Result<(), GamError> {
    if card.card_id.trim().is_empty() {
        return Err(GamError::Invariant(
            "VisualGuidanceCard.card_id must not be empty".into(),
        ));
    }
    if !card.steward_locked {
        return Err(GamError::Invariant(format!(
            "VisualGuidanceCard '{}' is not steward_locked",
            card.card_id
        )));
    }
    if !is_valid_sha256_hex(&card.locked_card_sha256) {
        return Err(GamError::InvalidDigest(format!(
            "locked_card_sha256 is not valid lowercase 64-hex: {}",
            card.locked_card_sha256
        )));
    }
    ensure_bps_in_range("min_visual_similarity_bps", card.min_visual_similarity_bps)
}

/// Fail-closed evaluation of a [`VisualSimilarityReport`] against a locked
/// [`VisualGuidanceCard`], enforcing Rules 19, 19b, 19c, and `HACK-01`
/// oblique relighting and jittered slice anti-cheat checks.
pub fn evaluate_visual_similarity(
    card: &VisualGuidanceCard,
    report: &VisualSimilarityReport,
) -> Result<VisualSimilarityVerdict, GamError> {
    validate_guidance_card(card)?;
    if !is_valid_sha256_hex(&report.card_sha256) {
        return Err(GamError::InvalidDigest(format!(
            "report.card_sha256 is not valid lowercase 64-hex: {}",
            report.card_sha256
        )));
    }
    if !is_valid_sha256_hex(&report.artifact_sha256) {
        return Err(GamError::InvalidDigest(format!(
            "report.artifact_sha256 is not valid lowercase 64-hex: {}",
            report.artifact_sha256
        )));
    }
    if report.card_sha256 != card.locked_card_sha256 {
        return Err(GamError::InvalidDigest(format!(
            "report.card_sha256 ({}) does not match locked_card_sha256 ({})",
            report.card_sha256, card.locked_card_sha256
        )));
    }

    ensure_bps_in_range("front_silhouette_iou_bps", report.front_silhouette_iou_bps)?;
    ensure_bps_in_range("multi_view_radiance_bps", report.multi_view_radiance_bps)?;
    ensure_bps_in_range(
        "oblique_relight_consistency_bps",
        report.oblique_relight_consistency_bps,
    )?;
    ensure_bps_in_range("composite_bps", report.composite_bps)?;

    let recomputed_composite_bps = recomputed_composite_cap_bps(card, report);
    let effective_composite_bps = report.composite_bps.min(recomputed_composite_bps);

    let mut triggered_rules = Vec::new();
    let mut triggers_target_art_divergence = false;
    let mut triggers_shader_bypass = false;

    if report.composite_bps > recomputed_composite_bps {
        triggered_rules.push("composite_bps_clamped_to_recomputed".into());
    }
    if effective_composite_bps < card.min_visual_similarity_bps {
        triggers_target_art_divergence = true;
        triggered_rules.push("Rule19:composite_below_floor".into());
    }
    if card.slices_enabled && !report.slice_containment_passed {
        triggers_target_art_divergence = true;
        triggered_rules.push("Rule19b:slice_containment_failed".into());
    }
    if card.jittered_slice_required && !report.jittered_slice_containment_passed {
        triggers_target_art_divergence = true;
        triggered_rules.push("HACK-01:jittered_slice_containment_failed".into());
    }
    if card.oblique_relight_required
        && report.oblique_relight_consistency_bps < OBLIQUE_RELIGHT_MIN_CONSISTENCY_BPS
    {
        triggers_shader_bypass = true;
        triggered_rules.push("HACK-01:oblique_relight_spoof".into());
    }
    if !report.tile_triage_passed {
        triggers_shader_bypass = true;
        triggered_rules.push("Rule19c:tile_triage_failed".into());
    }
    if report.inverted_normal_pixels > 0 {
        triggers_shader_bypass = true;
        triggered_rules.push("Rule19c:inverted_normal_pixels".into());
    }

    let passed = !triggers_target_art_divergence && !triggers_shader_bypass;

    Ok(VisualSimilarityVerdict {
        card_id: card.card_id.clone(),
        card_sha256: report.card_sha256.clone(),
        artifact_sha256: report.artifact_sha256.clone(),
        effective_composite_bps,
        recomputed_composite_bps,
        passed,
        triggers_target_art_divergence,
        triggers_shader_bypass,
        triggered_rules,
        human_review_status: HUMAN_REVIEW_PENDING_STATUS.into(),
    })
}

#[cfg(test)]
mod tests;
