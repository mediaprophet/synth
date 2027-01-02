// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Deterministic 3-column (`target | actual | diff`) diagnostic lightbox
//! manifest builder with SHA-256 integrity seal and zero script execution.

use serde::{Deserialize, Serialize};

use crate::types::sha256_hex;

use super::{
    evaluate_visual_similarity, GuidanceBootstrapMode, GuidanceCardModality, VisualGuidanceCard,
    VisualSimilarityReport, DIFF_LIGHTBOX_MANIFEST_SCHEMA, HUMAN_REVIEW_PENDING_STATUS,
};

/// One column (`target`, `actual`, or `diff`) inside a [`DiffLightboxManifest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffLightboxColumn {
    pub role: String,
    pub label: String,
    pub digest_sha256: String,
    pub status_tag: String,
    pub metrics_summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct DiffLightboxPayload {
    schema: String,
    card_id: String,
    bootstrap_mode: GuidanceBootstrapMode,
    modality: GuidanceCardModality,
    steward_locked: bool,
    locked_card_sha256: String,
    artifact_sha256: String,
    verdict_status: String,
    human_review_status: String,
    zero_js_eval: bool,
    min_visual_similarity_bps: u64,
    reported_composite_bps: u64,
    recomputed_composite_bps: u64,
    effective_composite_bps: u64,
    front_silhouette_iou_bps: u64,
    multi_view_radiance_bps: u64,
    oblique_relight_consistency_bps: u64,
    slices_enabled: bool,
    slice_containment_passed: bool,
    jittered_slice_required: bool,
    jittered_slice_containment_passed: bool,
    oblique_relight_required: bool,
    tile_triage_passed: bool,
    inverted_normal_pixels: u64,
    triggers_target_art_divergence: bool,
    triggers_shader_bypass: bool,
    triggered_rules: Vec<String>,
    columns: [DiffLightboxColumn; 3],
}

/// Deterministic 3-column (`target | actual | diff`) manifest for pure-data
/// lightbox rendering with SHA-256 integrity seal and zero script execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffLightboxManifest {
    pub schema: String,
    pub card_id: String,
    pub locked_card_sha256: String,
    pub artifact_sha256: String,
    pub verdict_status: String,
    pub human_review_status: String,
    pub zero_js_eval: bool,
    pub columns: [DiffLightboxColumn; 3],
    pub triggered_rules: Vec<String>,
    pub manifest_json: String,
    pub manifest_sha256: String,
}

/// Build a deterministic 3-column (`target | actual | diff`) lightbox manifest
/// with canonical JSON and SHA-256 digest. Pure declarative data — zero script
/// execution. Invalid cards or digest mismatches fail closed with `INVALID`.
pub fn build_diff_lightbox_manifest(
    card: &VisualGuidanceCard,
    report: &VisualSimilarityReport,
) -> DiffLightboxManifest {
    let (
        verdict_status,
        effective_composite_bps,
        recomputed_composite_bps,
        triggers_target_art_divergence,
        triggers_shader_bypass,
        triggered_rules,
        diff_summary,
    ) = match evaluate_visual_similarity(card, report) {
        Ok(verdict) => {
            let status = if verdict.passed { "PASS" } else { "FAIL" };
            let summary = if verdict.passed {
                format!(
                    "PASS composite={}bps req>={}bps relight={}bps inv_normals=0",
                    verdict.effective_composite_bps,
                    card.min_visual_similarity_bps,
                    report.oblique_relight_consistency_bps
                )
            } else {
                format!(
                    "FAIL rules={} composite={}bps req>={}bps relight={}bps inv_normals={}",
                    verdict.triggered_rules.join(","),
                    verdict.effective_composite_bps,
                    card.min_visual_similarity_bps,
                    report.oblique_relight_consistency_bps,
                    report.inverted_normal_pixels
                )
            };
            (
                status,
                verdict.effective_composite_bps,
                verdict.recomputed_composite_bps,
                verdict.triggers_target_art_divergence,
                verdict.triggers_shader_bypass,
                verdict.triggered_rules,
                summary,
            )
        }
        Err(err) => (
            "INVALID",
            0,
            0,
            false,
            false,
            vec![format!("INVALID:{err}")],
            format!("INVALID {err}"),
        ),
    };

    let target_tag = if card.steward_locked {
        "LOCKED"
    } else {
        "UNLOCKED"
    };
    let actual_tag = if verdict_status == "PASS" {
        "CAPTURED"
    } else {
        verdict_status
    };

    let columns = [
        DiffLightboxColumn {
            role: "target".into(),
            label: format!("Target Guidance ({})", card.card_id),
            digest_sha256: card.locked_card_sha256.clone(),
            status_tag: target_tag.into(),
            metrics_summary: format!(
                "min_composite={}bps slices={} jittered={} oblique={}",
                card.min_visual_similarity_bps,
                card.slices_enabled,
                card.jittered_slice_required,
                card.oblique_relight_required
            ),
        },
        DiffLightboxColumn {
            role: "actual".into(),
            label: "Actual Artifact Capture".into(),
            digest_sha256: report.artifact_sha256.clone(),
            status_tag: actual_tag.into(),
            metrics_summary: format!(
                "front_iou={}bps multi_rad={}bps relight={}bps composite={}bps triage={} inv_normals={}",
                report.front_silhouette_iou_bps,
                report.multi_view_radiance_bps,
                report.oblique_relight_consistency_bps,
                report.composite_bps,
                report.tile_triage_passed,
                report.inverted_normal_pixels
            ),
        },
        DiffLightboxColumn {
            role: "diff".into(),
            label: "Delta & Anti-Cheat Verdict".into(),
            digest_sha256: report.card_sha256.clone(),
            status_tag: verdict_status.into(),
            metrics_summary: diff_summary,
        },
    ];

    let payload = DiffLightboxPayload {
        schema: DIFF_LIGHTBOX_MANIFEST_SCHEMA.into(),
        card_id: card.card_id.clone(),
        bootstrap_mode: card.bootstrap_mode,
        modality: card.modality,
        steward_locked: card.steward_locked,
        locked_card_sha256: card.locked_card_sha256.clone(),
        artifact_sha256: report.artifact_sha256.clone(),
        verdict_status: verdict_status.into(),
        human_review_status: HUMAN_REVIEW_PENDING_STATUS.into(),
        zero_js_eval: true,
        min_visual_similarity_bps: card.min_visual_similarity_bps,
        reported_composite_bps: report.composite_bps,
        recomputed_composite_bps,
        effective_composite_bps,
        front_silhouette_iou_bps: report.front_silhouette_iou_bps,
        multi_view_radiance_bps: report.multi_view_radiance_bps,
        oblique_relight_consistency_bps: report.oblique_relight_consistency_bps,
        slices_enabled: card.slices_enabled,
        slice_containment_passed: report.slice_containment_passed,
        jittered_slice_required: card.jittered_slice_required,
        jittered_slice_containment_passed: report.jittered_slice_containment_passed,
        oblique_relight_required: card.oblique_relight_required,
        tile_triage_passed: report.tile_triage_passed,
        inverted_normal_pixels: report.inverted_normal_pixels,
        triggers_target_art_divergence,
        triggers_shader_bypass,
        triggered_rules: triggered_rules.clone(),
        columns: columns.clone(),
    };

    let manifest_json =
        serde_json::to_string(&payload).expect("DiffLightboxPayload serialization is infallible");
    let manifest_sha256 = sha256_hex(manifest_json.as_bytes());

    DiffLightboxManifest {
        schema: payload.schema,
        card_id: payload.card_id,
        locked_card_sha256: payload.locked_card_sha256,
        artifact_sha256: payload.artifact_sha256,
        verdict_status: payload.verdict_status,
        human_review_status: payload.human_review_status,
        zero_js_eval: true,
        columns,
        triggered_rules,
        manifest_json,
        manifest_sha256,
    }
}
