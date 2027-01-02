// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Dual-Persona Delivery Scorecard view-model (`Level0_Intent`, `Level1_Craft`,
//! `Level2_Ledger`) static WCAG 1.4.1 HTML renderer (Doc 10 §6, Doc 13 §3.4).
//!
//! Strictly scrubs all punitive vocabulary (`SLASH`, `QUARANTINE`, `PENALTY`,
//! `DISQUALIFIED`, etc.) and omits escrow/slash ledgers whenever
//! `actor_kind == ActorKind::NaturalPerson`, across EVERY disclosure level.

use serde::{Deserialize, Serialize};

use super::lightbox_view::{
    build_line_item_view, capability_level_badge, gate_chip, line_item_badge,
    render_diff_lightbox_html, verdict_badge_for,
};
use super::{text_for_actor, DisclosureLevel};
use crate::guidance_card::DiffLightboxManifest;
use crate::scorecard::{
    AttemptDeltaReport, CapabilityMasteryLevel, DeliveryScorecard, LineItemStatus, ProjectScope,
    ScorecardVerdict,
};
use crate::scoring::ScoreBreakdown;
use crate::studio_core::format::{
    bps_to_whole_pct, escape_html, format_bps_pct, format_bps_tooltip, format_u128_commas,
    sanitize_display_uri, short_digest,
};
use crate::types::{ActorKind, GamError};
use crate::work_rubrics::HybridWorkRubricEvaluation;

/// View-model for a single requirement row on the Delivery Scorecard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScorecardLineItemView {
    pub requirement_id: String,
    pub is_mandatory: bool,
    pub status: LineItemStatus,
    pub status_badge: String,
    pub status_css: String,
    pub offending_subpart_id: Option<String>,
    pub delta_to_pass_text: Option<String>,
    pub remediation_action: Option<String>,
    pub diagnostic_artifact_uri: Option<String>,
    pub safe_uri: Option<String>,
}

/// Complete Dual-Persona Delivery Scorecard view-model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryScorecardView {
    pub scorecard_id: String,
    pub project_contract_id: String,
    pub project_scope: ProjectScope,
    pub attempt_number: u32,
    pub submitted_by: String,
    pub actor_kind: ActorKind,
    pub disclosure: DisclosureLevel,
    pub verdict: ScorecardVerdict,
    pub verdict_badge: String,
    pub verdict_css: String,
    pub human_review_status: String,
    pub mandatory_objectives_passed: bool,
    pub visual_gate_passed: bool,
    pub behavioral_gate_passed: bool,
    pub ethics_hard_floor_passed: bool,
    pub capability_gate_passed: bool,
    pub ready_for_steward_sign_off: bool,
    pub visual_composite_bps: Option<u64>,
    pub capability_composite_bps: u64,
    pub capability_mastery_level: CapabilityMasteryLevel,
    pub pareto_bottleneck_bps: u64,
    pub delivery_bottleneck_bps: u64,
    pub delivery_bottleneck_axis: String,
    pub applied_quality_cap_bps: Option<u64>,
    pub bound_artifact_sha256: String,
    pub sealed_digest_sha256: String,
    pub line_items: Vec<ScorecardLineItemView>,
    pub work_rubric_eval: HybridWorkRubricEvaluation,
    pub score_breakdown: ScoreBreakdown,
    pub coaching_hints: Vec<String>,
    /// Populated strictly for `ActorKind::ModelProcessAgent`; always empty for `NaturalPerson`.
    pub slash_labels: Vec<String>,
    pub attempt_delta: Option<AttemptDeltaReport>,
    pub diff_lightbox: Option<DiffLightboxManifest>,
}

/// Build a dual-persona [`DeliveryScorecardView`] for the requested disclosure level.
/// Drops `slash_labels` unconditionally for [`ActorKind::NaturalPerson`].
pub fn build_scorecard_view(
    scorecard: &DeliveryScorecard,
    diff_lightbox: Option<&DiffLightboxManifest>,
    disclosure: DisclosureLevel,
) -> DeliveryScorecardView {
    let actor = scorecard.actor_kind;
    let (verdict_badge, verdict_css) = verdict_badge_for(scorecard.scorecard_verdict, actor);
    let slash_labels = if actor.is_slashable() {
        scorecard.slash_labels.clone()
    } else {
        Vec::new()
    };
    let coaching_hints = scorecard
        .coaching_hints
        .iter()
        .map(|h| text_for_actor(h, actor))
        .collect();
    let line_items = scorecard
        .line_items
        .iter()
        .map(|item| build_line_item_view(item, actor))
        .collect();

    DeliveryScorecardView {
        scorecard_id: text_for_actor(&scorecard.scorecard_id, actor),
        project_contract_id: text_for_actor(&scorecard.project_contract_id, actor),
        project_scope: scorecard.project_scope,
        attempt_number: scorecard.attempt_number,
        submitted_by: text_for_actor(&scorecard.submitted_by, actor),
        actor_kind: actor,
        disclosure,
        verdict: scorecard.scorecard_verdict,
        verdict_badge: verdict_badge.to_owned(),
        verdict_css: verdict_css.to_owned(),
        human_review_status: text_for_actor(&scorecard.human_review_status, actor),
        mandatory_objectives_passed: scorecard.mandatory_objectives_passed,
        visual_gate_passed: scorecard.visual_gate_passed,
        behavioral_gate_passed: scorecard.behavioral_gate_passed,
        ethics_hard_floor_passed: scorecard.ethics_hard_floor_passed,
        capability_gate_passed: scorecard.capability_gate_passed,
        ready_for_steward_sign_off: scorecard.ready_for_steward_sign_off,
        visual_composite_bps: scorecard.visual_composite_bps,
        capability_composite_bps: scorecard.capability_composite_bps,
        capability_mastery_level: scorecard.capability_mastery_level,
        pareto_bottleneck_bps: scorecard.pareto_bottleneck_bps,
        delivery_bottleneck_bps: scorecard.delivery_bottleneck_bps,
        delivery_bottleneck_axis: text_for_actor(&scorecard.delivery_bottleneck_axis, actor),
        applied_quality_cap_bps: scorecard.applied_quality_cap_bps,
        bound_artifact_sha256: scorecard.bound_artifact_sha256.clone(),
        sealed_digest_sha256: scorecard.sealed_digest_sha256.clone(),
        line_items,
        work_rubric_eval: scorecard.work_rubric_eval.clone(),
        score_breakdown: scorecard.score_breakdown.clone(),
        coaching_hints,
        slash_labels,
        attempt_delta: scorecard.attempt_delta.clone(),
        diff_lightbox: diff_lightbox.cloned(),
    }
}

fn sanitize_artifact_uri(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("%2e%2e")
        || lower
            .split(['/', '?', '#', ';'])
            .any(|seg| matches!(seg, ".." | ".%2e" | "%2e."))
    {
        return None;
    }
    sanitize_display_uri(trimmed)
}

fn render_safe_artifact_uri(item: &ScorecardLineItemView) -> Option<String> {
    let raw = item.diagnostic_artifact_uri.as_deref()?;
    let cached = item.safe_uri.as_deref()?;
    let sanitized = sanitize_artifact_uri(raw)?;
    (sanitized == cached).then_some(sanitized)
}

fn render_level0_cards(view: &DeliveryScorecardView) -> String {
    let actor = view.actor_kind;
    let (verdict_badge, verdict_css) = verdict_badge_for(view.verdict, actor);
    let mut out = String::with_capacity(1_536);
    out.push_str("<div class=\"track-grid scorecard-level0\">\n");
    let proof_chip = match &view.diff_lightbox {
        Some(lb) if lb.verdict_status == "PASS" => "[✓ DIFF LIGHTBOX READY]",
        Some(_) => "[▲ DIFF LIGHTBOX REVIEW]",
        None => "[○ NO LIGHTBOX ATTACHED]",
    };
    out.push_str(&format!(
        "<article class=\"studio-card\">\
<h3>1. Delivery Check</h3>\
<p><span class=\"badge {}\">{}</span></p>\
<p>Proof chip: <span class=\"badge badge-idle\">{proof_chip}</span></p>\
<p>Status: <strong>{}</strong></p></article>\n",
        escape_html(verdict_css),
        escape_html(verdict_badge),
        escape_html(&text_for_actor(&view.human_review_status, actor)),
    ));
    let top_dim = view
        .work_rubric_eval
        .primary
        .dimension_scores
        .iter()
        .max_by_key(|d| d.score_bps);
    let top_label = top_dim
        .map(|d| format!("{:?} ({})", d.dimension, format_bps_pct(d.score_bps)))
        .unwrap_or_else(|| "Verified Craft".into());
    out.push_str(&format!(
        "<article class=\"studio-card\">\
<h3>2. Top Strength &amp; Focus Next</h3>\
<p>Top Strength: <strong>{}</strong></p>\
<p>Focus Next: <strong>{}</strong> ({})</p></article>\n",
        escape_html(&text_for_actor(&top_label, actor)),
        escape_html(&text_for_actor(&view.delivery_bottleneck_axis, actor)),
        escape_html(&format_bps_pct(view.delivery_bottleneck_bps)),
    ));
    let cap_badge = capability_level_badge(view.capability_mastery_level, actor);
    out.push_str(&format!(
        "<article class=\"studio-card\">\
<h3>3. Toolkit &amp; Next Steps</h3>\
<p>Mastery: <span class=\"badge badge-progress\">{}</span></p>\
<details><summary>Try Next in Synth</summary><ul>\n",
        escape_html(cap_badge),
    ));
    if view.coaching_hints.is_empty() {
        out.push_str("<li>[✓ READY] All current checks look strong — ready for review.</li>\n");
    } else {
        for tip in view.coaching_hints.iter().take(3) {
            out.push_str(&format!(
                "<li>{}</li>\n",
                escape_html(&text_for_actor(tip, actor))
            ));
        }
    }
    out.push_str("</ul></details></article>\n</div>\n");
    out
}

fn render_craft_details(view: &DeliveryScorecardView) -> String {
    let actor = view.actor_kind;
    let exact = view.disclosure == DisclosureLevel::Level2_Ledger;
    let mut out = String::with_capacity(2_560);
    out.push_str("<div class=\"scorecard-gates\">\n<h3>Gate Summary</h3>\n<p>");
    out.push_str(&gate_chip("Mandatory Objectives", view.mandatory_objectives_passed, actor));
    out.push(' ');
    out.push_str(&gate_chip("Visual Gate", view.visual_gate_passed, actor));
    out.push(' ');
    out.push_str(&gate_chip("Behavioral Gate", view.behavioral_gate_passed, actor));
    out.push(' ');
    out.push_str(&gate_chip("Ethics Floor", view.ethics_hard_floor_passed, actor));
    out.push(' ');
    out.push_str(&gate_chip("Capability Gate", view.capability_gate_passed, actor));
    out.push_str("</p>\n</div>\n");

    let bot_pct = bps_to_whole_pct(view.delivery_bottleneck_bps);
    let bot_val = if exact {
        format_bps_tooltip(view.delivery_bottleneck_bps)
    } else {
        format_bps_pct(view.delivery_bottleneck_bps)
    };
    out.push_str(&format!(
        "<div class=\"scorecard-progress\"><p>Delivery Bottleneck (<strong>{}</strong>): <strong>{}</strong></p>\
<div class=\"progress-track\" role=\"progressbar\" aria-label=\"Delivery bottleneck\" aria-valuemin=\"0\" aria-valuemax=\"100\" aria-valuenow=\"{bot_pct}\">\
<div class=\"progress-fill\" style=\"width:{bot_pct}%\"></div></div></div>\n",
        escape_html(&text_for_actor(&view.delivery_bottleneck_axis, actor)),
        escape_html(&bot_val),
    ));

    if !view.line_items.is_empty() {
        out.push_str("<h3>Requirement Line Items</h3>\n<table class=\"league-table\">\n<thead><tr>\
<th>Requirement</th><th>Status</th><th>Details &amp; Artifact</th></tr></thead>\n<tbody>\n");
        for item in &view.line_items {
            let mand = if item.is_mandatory { "Mandatory" } else { "Optional" };
            let (status_badge, status_css) = line_item_badge(item.status, actor);
            let mut detail = String::new();
            if let Some(ref d) = item.delta_to_pass_text {
                detail.push_str(&escape_html(&text_for_actor(d, actor)));
            }
            if let Some(ref rem) = item.remediation_action {
                if !detail.is_empty() {
                    detail.push_str(" · ");
                }
                detail.push_str(&escape_html(&text_for_actor(rem, actor)));
            }
            if item.diagnostic_artifact_uri.is_some() || item.safe_uri.is_some() {
                if !detail.is_empty() {
                    detail.push_str(" · ");
                }
                match render_safe_artifact_uri(item) {
                    Some(uri) => detail.push_str(&format!("<code>{uri}</code>")),
                    None => detail.push_str("[▲ OMITTED: UNSAFE URI]"),
                }
            }
            out.push_str(&format!(
                "<tr><td><strong>{}</strong><br><small>{mand}</small></td>\
<td><span class=\"badge {}\">{}</span></td><td>{detail}</td></tr>\n",
                escape_html(&text_for_actor(&item.requirement_id, actor)),
                escape_html(status_css),
                escape_html(status_badge),
            ));
        }
        out.push_str("</tbody>\n</table>\n");
    }

    if let Some(ref delta) = view.attempt_delta {
        out.push_str(&format!(
            "<div class=\"scorecard-delta\"><h3>Attempt Delta</h3>\
<p>Fixed: <strong>{}</strong> · Still open: <strong>{}</strong> · Regressed: <strong>{}</strong> · Composite change: <strong>{} bps</strong></p></div>\n",
            delta.fixed_requirement_ids.len(),
            delta.still_failing_ids.len(),
            delta.newly_regressed_ids.len(),
            delta.composite_delta_bps,
        ));
    }

    if let Some(ref lb) = view.diff_lightbox {
        out.push_str(&render_diff_lightbox_html(lb, actor));
        out.push('\n');
    }
    out
}

fn render_level2_ledger(view: &DeliveryScorecardView) -> String {
    let actor = view.actor_kind;
    let mut out = String::with_capacity(1_536);
    out.push_str("<div class=\"studio-card scorecard-ledger\">\n<h3>Level 2 — Exact Ledger</h3>\n");
    out.push_str(&format!(
        "<p>Bound Artifact: <code>{}</code> · Sealed Digest: <code>{}</code></p>\n",
        short_digest(&view.bound_artifact_sha256),
        short_digest(&view.sealed_digest_sha256),
    ));
    out.push_str(&format!(
        "<p>Visual: <code>{}</code> · Capability: <code>{}</code> · Pareto Bottleneck: <code>{}</code> · Delivery Bottleneck: <code>{}</code></p>\n",
        view.visual_composite_bps
            .map(|v| escape_html(&format_bps_tooltip(v)))
            .unwrap_or_else(|| "N/A".into()),
        escape_html(&format_bps_tooltip(view.capability_composite_bps)),
        escape_html(&format_bps_tooltip(view.pareto_bottleneck_bps)),
        escape_html(&format_bps_tooltip(view.delivery_bottleneck_bps)),
    ));

    if !actor.is_slashable() {
        out.push_str(&format!(
            "<p>Craft Progress Recorded: <strong>{} ProductionPointUnit</strong> (base {} + award bonus {})</p>\n</div>\n",
            format_u128_commas(view.score_breakdown.progress_pts),
            format_u128_commas(view.score_breakdown.base_points),
            format_u128_commas(view.score_breakdown.capped_bonus_pts),
        ));
        return out;
    }

    let sb = &view.score_breakdown;
    out.push_str(&format!(
        "<table class=\"league-table\">\n<tbody>\
<tr><th>CoreScorePts (net)</th><td>{} (base {} × eff. mult {} × combined {})</td></tr>\
<tr><th>Quality Cap Applied</th><td>{}</td></tr>\
<tr><th>Bonus Points (capped)</th><td>{}</td></tr>\
<tr><th>Escrow Split (40/60)</th><td>Immediate: {} / Escrowed: {}</td></tr>\
<tr><th>Slash Summary</th><td>Total slashed: {} pts (entries: {})</td></tr>\
</tbody>\n</table>\n",
        format_u128_commas(sb.net_score_pts),
        format_u128_commas(sb.base_points),
        escape_html(&format_bps_tooltip(sb.effective_quality_mult_bps)),
        escape_html(&format_bps_tooltip(sb.combined_mult_bps)),
        view.applied_quality_cap_bps
            .map(|c| escape_html(&format_bps_tooltip(c)))
            .unwrap_or_else(|| "None (uncapped)".into()),
        format_u128_commas(sb.capped_bonus_pts),
        format_u128_commas(sb.immediate_pts),
        format_u128_commas(sb.escrowed_pts),
        format_u128_commas(sb.slash_summary.total_penalty_pts),
        sb.slash_summary.deduplicated_events.len(),
    ));
    if !view.slash_labels.is_empty() {
        out.push_str("<p>Slash Labels: ");
        let badges: Vec<String> = view
            .slash_labels
            .iter()
            .map(|s| format!("<span class=\"badge badge-quarantined\">{}</span>", escape_html(s)))
            .collect();
        out.push_str(&badges.join(" "));
        out.push_str("</p>\n");
    }
    out.push_str("</div>\n");
    out
}

/// Render the Dual-Persona Delivery Scorecard as zero-JS, XSS-escaped,
/// WCAG 1.4.1 text+shape HTML honoring `disclosure` and strict `NaturalPerson` scrubbing.
pub fn render_scorecard_html(view: &DeliveryScorecardView) -> Result<String, GamError> {
    let mut out = String::with_capacity(4_096);
    let actor = view.actor_kind;
    let actor_label = if actor.is_slashable() {
        "AI ModelProcessAgent"
    } else {
        "NaturalPerson Creator"
    };
    out.push_str(&format!(
        "<section class=\"studio-card delivery-scorecard\" data-disclosure=\"{:?}\" aria-label=\"Delivery Scorecard\">\n",
        view.disclosure,
    ));
    out.push_str(&format!(
        "<header><h2>Delivery Scorecard — {}</h2>\n<p>Contract: <code>{}</code> · Scope: <strong>{:?}</strong> · Attempt #{} · {} · <em>{}</em></p></header>\n",
        escape_html(&text_for_actor(&view.scorecard_id, actor)),
        escape_html(&text_for_actor(&view.project_contract_id, actor)),
        view.project_scope,
        view.attempt_number,
        escape_html(actor_label),
        escape_html(view.disclosure.label()),
    ));
    match view.disclosure {
        DisclosureLevel::Level0_Intent => {
            out.push_str(&render_level0_cards(view));
        }
        DisclosureLevel::Level1_Craft => {
            out.push_str(&render_level0_cards(view));
            out.push_str(&render_craft_details(view));
        }
        DisclosureLevel::Level2_Ledger => {
            out.push_str(&render_level0_cards(view));
            out.push_str(&render_craft_details(view));
            out.push_str(&render_level2_ledger(view));
        }
    }
    out.push_str("</section>");
    Ok(out)
}
