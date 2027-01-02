// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Pure-HTML, zero-JS 3-column `diff_lightbox` renderer and shared
//! WCAG 1.4.1 text+shape badge helpers for `scorecard_view`.

use super::text_for_actor;
use crate::guidance_card::DiffLightboxManifest;
use crate::scorecard::{
    CapabilityMasteryLevel, LineItemStatus, ScorecardLineItem, ScorecardVerdict,
};
use crate::studio_core::format::{
    escape_html, sanitize_display_uri, short_digest, StatusBadge,
};
use crate::types::ActorKind;

use super::scorecard_view::ScorecardLineItemView;

pub(crate) fn verdict_badge_for(
    verdict: ScorecardVerdict,
    actor: ActorKind,
) -> (&'static str, &'static str) {
    match verdict {
        ScorecardVerdict::PassedPendingStewardSignOff => {
            ("[✓ READY FOR REVIEW]", StatusBadge::Ready.css_class())
        }
        ScorecardVerdict::ApprovedSealed => (
            "[◆ APPROVED & SEALED]",
            StatusBadge::HistoricallyRecorded.css_class(),
        ),
        ScorecardVerdict::PendingRefereeScorecard => {
            ("[◐ CHECKING]", StatusBadge::AlmostThere.css_class())
        }
        ScorecardVerdict::DisputedRevisionRequested => (
            "[▲ REVISION REQUESTED]",
            StatusBadge::NeedsAttention.css_class(),
        ),
        ScorecardVerdict::FailedReworkRequired if actor.is_slashable() => (
            "[✕ FAILED — REWORK REQUIRED]",
            StatusBadge::Quarantined.css_class(),
        ),
        ScorecardVerdict::FailedReworkRequired => (
            "[▲ REWORK SUGGESTED]",
            StatusBadge::NeedsAttention.css_class(),
        ),
    }
}

pub(crate) fn line_item_badge(
    status: LineItemStatus,
    actor: ActorKind,
) -> (&'static str, &'static str) {
    match status {
        LineItemStatus::Pass => ("[✓ PASS]", StatusBadge::Ready.css_class()),
        LineItemStatus::Warn => ("[◐ ALMOST THERE]", StatusBadge::AlmostThere.css_class()),
        LineItemStatus::Waived => ("[○ WAIVED]", StatusBadge::NotStarted.css_class()),
        LineItemStatus::Fail if actor.is_slashable() => {
            ("[✕ FAIL]", StatusBadge::Quarantined.css_class())
        }
        LineItemStatus::Fail => ("[▲ NEEDS ATTENTION]", StatusBadge::NeedsAttention.css_class()),
    }
}

pub(crate) fn capability_level_badge(level: CapabilityMasteryLevel, actor: ActorKind) -> &'static str {
    match level {
        CapabilityMasteryLevel::ExemplaryFullSynthMastery => "[★ EXEMPLARY]",
        CapabilityMasteryLevel::ProficientWellUtilized => "[● PROFICIENT]",
        CapabilityMasteryLevel::PartialUnderutilized => "[▲ PARTIAL]",
        CapabilityMasteryLevel::DeficientMisusedOrOmitted if actor.is_slashable() => "[■ DEFICIENT]",
        CapabilityMasteryLevel::BypassedDisqualified if actor.is_slashable() => "[✕ BYPASSED]",
        CapabilityMasteryLevel::DeficientMisusedOrOmitted
        | CapabilityMasteryLevel::BypassedDisqualified => "[◐ TOOLKIT GROWTH OPPORTUNITY]",
    }
}

pub(crate) fn build_line_item_view(
    item: &ScorecardLineItem,
    actor: ActorKind,
) -> ScorecardLineItemView {
    let (badge, css) = line_item_badge(item.status, actor);
    let safe_uri = item
        .diagnostic_artifact_uri
        .as_deref()
        .and_then(sanitize_display_uri);
    ScorecardLineItemView {
        requirement_id: text_for_actor(&item.requirement_id, actor),
        is_mandatory: item.is_mandatory,
        status: item.status,
        status_badge: badge.to_owned(),
        status_css: css.to_owned(),
        offending_subpart_id: item
            .offending_subpart_id
            .as_deref()
            .map(|s| text_for_actor(s, actor)),
        delta_to_pass_text: item
            .delta_to_pass_text
            .as_deref()
            .map(|s| text_for_actor(s, actor)),
        remediation_action: item
            .remediation_action
            .as_deref()
            .map(|s| text_for_actor(s, actor)),
        diagnostic_artifact_uri: item.diagnostic_artifact_uri.clone(),
        safe_uri,
    }
}

pub(crate) fn gate_chip(label: &str, passed: bool, actor: ActorKind) -> String {
    let (badge, css) = if passed {
        ("[✓ PASS]", StatusBadge::Ready.css_class())
    } else if actor.is_slashable() {
        ("[✕ FAIL]", StatusBadge::Quarantined.css_class())
    } else {
        ("[▲ NEXT]", StatusBadge::NeedsAttention.css_class())
    };
    format!(
        "<span class=\"badge {}\">{badge} {}</span>",
        escape_html(css),
        escape_html(label),
    )
}

/// Render a pure-HTML, zero-JS, 3-column `diff_lightbox` panel (`target | actual | diff`).
pub fn render_diff_lightbox_html(manifest: &DiffLightboxManifest, actor: ActorKind) -> String {
    let verdict_tag = match manifest.verdict_status.as_str() {
        "PASS" => ("[✓ PASS]", StatusBadge::Ready.css_class()),
        "FAIL" if actor.is_slashable() => ("[✕ FAIL]", StatusBadge::Quarantined.css_class()),
        "FAIL" => ("[▲ NEEDS ATTENTION]", StatusBadge::NeedsAttention.css_class()),
        _ => ("[▲ INVALID]", StatusBadge::NeedsAttention.css_class()),
    };
    let mut out = String::with_capacity(2_048);
    out.push_str("<div class=\"diff-lightbox\" aria-label=\"3-Column Visual Diff Lightbox\">\n");
    out.push_str(&format!(
        "<h4>3-Column Diff Lightbox — {} <span class=\"badge {}\">{}</span></h4>\n",
        escape_html(&text_for_actor(&manifest.card_id, actor)),
        escape_html(verdict_tag.1),
        escape_html(verdict_tag.0),
    ));
    out.push_str("<p><small>Schema: <code>");
    out.push_str(&escape_html(&text_for_actor(&manifest.schema, actor)));
    out.push_str("</code> · Review: <strong>");
    out.push_str(&escape_html(&text_for_actor(&manifest.human_review_status, actor)));
    out.push_str("</strong> · Zero-JS declarative manifest</small></p>\n");
    out.push_str("<table class=\"league-table diff-lightbox-grid\">\n<thead><tr>\
<th>Column 1 — Target</th><th>Column 2 — Actual</th><th>Column 3 — Diff</th>\
</tr></thead>\n<tbody>\n<tr>");
    for col in &manifest.columns {
        let (safe_role, role_tag) = match col.role.as_str() {
            "target" => ("target", "◆ TARGET"),
            "actual" => ("actual", "● ACTUAL"),
            "diff" => ("diff", "◐ DIFF"),
            _ => ("unknown", "▲ UNKNOWN"),
        };
        let safe_role_escaped = escape_html(safe_role);
        let status_label = text_for_actor(&col.status_tag, actor);
        out.push_str(&format!(
            "<td class=\"lightbox-col lightbox-col-{safe_role_escaped}\" data-role=\"{safe_role_escaped}\">\
<p><span class=\"badge badge-idle\">[{role_tag}]</span> <span class=\"badge badge-progress\">{}</span></p>\
<p><strong>{}</strong></p>\
<p><small>Digest: <code>{}</code></small></p>\
<p>{}</p></td>",
            escape_html(&status_label),
            escape_html(&text_for_actor(&col.label, actor)),
            short_digest(&col.digest_sha256),
            escape_html(&text_for_actor(&col.metrics_summary, actor)),
        ));
    }
    out.push_str("</tr>\n</tbody>\n</table>\n");
    if !manifest.triggered_rules.is_empty() {
        let label = if actor.is_slashable() {
            "Triggered Rules"
        } else {
            "Guidance Checks"
        };
        let items: Vec<String> = manifest
            .triggered_rules
            .iter()
            .map(|r| escape_html(&text_for_actor(r, actor)))
            .collect();
        out.push_str(&format!("<p><small>{label}: {}</small></p>\n", items.join(", ")));
    }
    out.push_str("</div>");
    out
}
