// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Custom Awards Trophy Shelf view-model and zero-JavaScript, XSS-escaped,
//! WCAG 1.4.1 rarity-shape+text static HTML renderer (Docs 04, 10 §6.2).
//!
//! Renders `AwardGrant` cards, `LadderState` high-water-mark trackers, and an
//! opt-in hidden criteria toggle for `DiscoveryExploration` awards while keeping
//! the human craft shelf completely free of punitive wording.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::format::{
    escape_html, format_u128_commas, sanitize_display_uri, short_digest, tier_badge_shape_text,
    validate_display_uri, StatusBadge,
};
use crate::awards::{
    AwardArchetype, AwardGrant, AwardScope, CustomAwardDefinition, GrantStatus, LadderState,
};
use crate::types::{
    check_point_unit_firewall, is_valid_sha256_hex, ActorKind, AwardTier, GamError,
};

/// Ordered progressive ladder tiers displayed on high-water-mark cards.
const LADDER_RUNGS: [AwardTier; 5] = [
    AwardTier::Bronze,
    AwardTier::Silver,
    AwardTier::Gold,
    AwardTier::Platinum,
    AwardTier::StewardOrCampaign,
];

/// Display view-model for a single custom award grant card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrophyCardView {
    pub grant_id: String,
    pub award_id: String,
    pub title: String,
    pub description: String,
    pub archetype: AwardArchetype,
    pub archetype_curie: String,
    pub scope: AwardScope,
    pub tier: AwardTier,
    pub rarity_shape: String,
    pub rarity_label: String,
    pub rarity_shape_name: String,
    pub points_awarded: u128,
    pub status: GrantStatus,
    pub status_badge: String,
    pub status_css: String,
    pub granted_at_unix: u64,
    pub badge_media_safe: Option<String>,
    pub badge_media_omitted: bool,
    pub is_discovery: bool,
    pub criteria_hidden: bool,
    pub criteria_summary: Option<String>,
    pub receipt_prefix: String,
}

/// Display view-model for one `LadderState` high-water-mark tracker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LadderShelfView {
    pub award_id: String,
    pub artifact_prefix: String,
    pub highest_tier_granted: Option<AwardTier>,
    pub granted_tiers: Vec<AwardTier>,
    pub total_paid_pts: u128,
}

/// Complete Trophy Shelf view-model scoped to a single recipient persona.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrophyShelfView {
    pub recipient_id: String,
    pub recipient_actor: ActorKind,
    pub show_hidden_criteria: bool,
    pub total_award_pts: u128,
    pub trophies: Vec<TrophyCardView>,
    pub ladders: Vec<LadderShelfView>,
}

fn scope_label(scope: AwardScope) -> &'static str {
    match scope {
        AwardScope::MissionLocal => "Mission Local",
        AwardScope::ProjectWide => "Project Wide",
        AwardScope::Organization => "Organization",
        AwardScope::EcosystemLeague => "Ecosystem League",
    }
}

fn status_badge_for_grant(status: GrantStatus) -> StatusBadge {
    match status {
        GrantStatus::Active => StatusBadge::Ready,
        GrantStatus::PendingSurvival => StatusBadge::AlmostThere,
        GrantStatus::Revoked => StatusBadge::HistoricallyRecorded,
        GrantStatus::Superseded => StatusBadge::Superseded,
    }
}

fn format_criteria_summary(def: &CustomAwardDefinition) -> String {
    let mut parts = Vec::new();
    if def.criteria.require_verified_proof_bundle {
        parts.push("Verified proof bundle required".to_owned());
    }
    let clause_count = def.criteria.all_of.len()
        + def.criteria.any_of.len()
        + usize::from(def.criteria.at_least_k_of.is_some());
    if clause_count > 0 {
        parts.push(format!("{clause_count} deterministic check clause(s)"));
    }
    if def.criteria.require_before_after_proofs {
        parts.push("Before/after proof pair required".to_owned());
    }
    if def.criteria.require_human_steward_signature {
        parts.push("Signed natural-person steward attestation required".to_owned());
    }
    if !def.description.trim().is_empty() {
        parts.push(def.description.clone());
    }
    if parts.is_empty() {
        "Deterministic criteria verified on award grant.".to_owned()
    } else {
        parts.join(" · ")
    }
}

/// Build a validated Trophy Shelf view-model from `AwardGrant` receipts,
/// `LadderState` high-water-marks, and optional `CustomAwardDefinition` metadata.
///
/// Enforces the `ProductionPointUnit` firewall and strict recipient matching.
pub fn build_trophy_shelf_view(
    recipient_id: &str,
    recipient_actor: ActorKind,
    grants: &[AwardGrant],
    ladders: &[LadderState],
    definitions: &[CustomAwardDefinition],
    show_hidden_criteria: bool,
) -> Result<TrophyShelfView, GamError> {
    if recipient_id.trim().is_empty() {
        return Err(GamError::Invariant(
            "TrophyShelf recipient_id must not be empty".into(),
        ));
    }
    let defs_by_id: BTreeMap<&str, &CustomAwardDefinition> = definitions
        .iter()
        .map(|d| (d.id.as_str(), d))
        .collect();

    let mut trophies = Vec::with_capacity(grants.len());
    let mut total_award_pts = 0u128;

    for grant in grants {
        check_point_unit_firewall(grant.unit_tag)?;
        if grant.recipient_actor != recipient_actor {
            return Err(GamError::HumanProtectionViolation(format!(
                "TrophyShelf for {recipient_actor:?} cannot mix grant for {:?}",
                grant.recipient_actor
            )));
        }
        if grant.recipient_id != recipient_id {
            return Err(GamError::Invariant(format!(
                "grant '{}' recipient '{}' does not match shelf '{}'",
                grant.grant_id, grant.recipient_id, recipient_id
            )));
        }
        if !is_valid_sha256_hex(&grant.receipt_sha256) {
            return Err(GamError::InvalidDigest(format!(
                "grant '{}' receipt_sha256 is invalid",
                grant.grant_id
            )));
        }

        let def = defs_by_id.get(grant.award_id.as_str()).copied();
        let is_discovery = grant.archetype == AwardArchetype::DiscoveryExploration
            || def.is_some_and(|d| d.criteria.reveal_criteria_opt_in);
        let criteria_hidden = is_discovery && !show_hidden_criteria;
        let (title, description, media_raw) = match def {
            Some(d) => (
                d.title.clone(),
                d.description.clone(),
                d.badge_media.as_deref(),
            ),
            None => (
                grant.award_id.clone(),
                "Verified custom recognition grant.".to_owned(),
                None,
            ),
        };
        let (badge_media_safe, badge_media_omitted) = match media_raw {
            None => (None, false),
            Some(raw) => match validate_display_uri(raw) {
                Some(valid) => (Some(valid.to_owned()), false),
                None => (None, true),
            },
        };
        let criteria_summary = if criteria_hidden {
            None
        } else {
            Some(match def {
                Some(d) => format_criteria_summary(d),
                None => format!(
                    "Verified {} grant ({}).",
                    grant.archetype.curie(),
                    scope_label(grant.scope)
                ),
            })
        };
        let visible_description = if criteria_hidden {
            "Hidden discovery recognition. Enable \"Show hidden criteria\" to inspect unlock details.".to_owned()
        } else {
            description
        };
        let (rarity_shape, rarity_label, rarity_shape_name) =
            tier_badge_shape_text(grant.tier_granted);
        let badge = status_badge_for_grant(grant.status);
        if grant.status == GrantStatus::Active {
            total_award_pts = total_award_pts.saturating_add(grant.points_awarded);
        }

        trophies.push(TrophyCardView {
            grant_id: grant.grant_id.clone(),
            award_id: grant.award_id.clone(),
            title,
            description: visible_description,
            archetype: grant.archetype,
            archetype_curie: grant.archetype.curie().to_owned(),
            scope: grant.scope,
            tier: grant.tier_granted,
            rarity_shape: rarity_shape.to_owned(),
            rarity_label: rarity_label.to_owned(),
            rarity_shape_name: rarity_shape_name.to_owned(),
            points_awarded: grant.points_awarded,
            status: grant.status,
            status_badge: badge.bracketed(),
            status_css: badge.css_class().to_owned(),
            granted_at_unix: grant.granted_at_unix,
            badge_media_safe,
            badge_media_omitted,
            is_discovery,
            criteria_hidden,
            criteria_summary,
            receipt_prefix: short_digest(&grant.receipt_sha256),
        });
    }

    let mut ladder_views = Vec::with_capacity(ladders.len());
    for ladder in ladders {
        if ladder.recipient_id != recipient_id {
            return Err(GamError::Invariant(format!(
                "ladder '{}' recipient '{}' does not match shelf '{}'",
                ladder.award_id, ladder.recipient_id, recipient_id
            )));
        }
        if !is_valid_sha256_hex(&ladder.qualified_artifact_sha256) {
            return Err(GamError::InvalidDigest(format!(
                "ladder '{}' qualified_artifact_sha256 is invalid",
                ladder.award_id
            )));
        }
        let granted_tiers: Vec<AwardTier> = ladder.granted_tiers.iter().copied().collect();
        ladder_views.push(LadderShelfView {
            award_id: ladder.award_id.clone(),
            artifact_prefix: short_digest(&ladder.qualified_artifact_sha256),
            highest_tier_granted: ladder.highest_tier_granted,
            granted_tiers,
            total_paid_pts: ladder.total_paid_pts,
        });
    }

    Ok(TrophyShelfView {
        recipient_id: recipient_id.to_owned(),
        recipient_actor,
        show_hidden_criteria,
        total_award_pts,
        trophies,
        ladders: ladder_views,
    })
}

/// Render the Custom Awards Trophy Shelf as zero-JS, XSS-escaped,
/// WCAG 1.4.1 shape+text static HTML.
pub fn render_trophy_shelf_html(view: &TrophyShelfView) -> Result<String, GamError> {
    if view.recipient_id.trim().is_empty() {
        return Err(GamError::Invariant(
            "TrophyShelfView recipient_id must not be empty".into(),
        ));
    }
    let mut out = String::with_capacity(4_096);
    out.push_str("<section class=\"studio-card trophy-shelf\" aria-label=\"Custom Awards Trophy Shelf\">\n");
    let toggle_label = if view.show_hidden_criteria {
        "[✓ HIDDEN CRITERIA: SHOWN]"
    } else {
        "[○ HIDDEN CRITERIA: OPT-IN]"
    };
    out.push_str(&format!(
        "<header><h2>Trophy Shelf — {}</h2>\n<p>Total Recognition: <strong>{} pts</strong> · Awards: <strong>{}</strong> · <span class=\"badge\">{toggle_label}</span></p></header>\n",
        escape_html(&view.recipient_id),
        format_u128_commas(view.total_award_pts),
        format_u128_commas(view.trophies.len() as u128),
    ));

    if !view.ladders.is_empty() {
        out.push_str("<div class=\"ladder-shelf\" aria-label=\"Progressive Ladder High-Water Marks\">\n");
        out.push_str("<h3>Progressive Ladder High-Water Marks</h3>\n");
        for ladder in &view.ladders {
            let hwm_label = match ladder.highest_tier_granted {
                Some(tier) => {
                    let (shape, label, _) = tier_badge_shape_text(tier);
                    format!("[{shape} {label}]")
                }
                None => "[○ NOT STARTED]".to_owned(),
            };
            out.push_str(&format!(
                "<article class=\"studio-card ladder-card\">\n<p><strong>{}</strong> (artifact <code>{}</code>) · High-Water Mark: <span class=\"badge\">{}</span> · Cumulative: <strong>{} pts</strong></p>\n<p class=\"ladder-rungs\">",
                escape_html(&ladder.award_id),
                escape_html(&ladder.artifact_prefix),
                escape_html(&hwm_label),
                format_u128_commas(ladder.total_paid_pts),
            ));
            for rung in LADDER_RUNGS {
                let reached = ladder.granted_tiers.contains(&rung);
                let (shape, label, _) = tier_badge_shape_text(rung);
                let marker = if reached { shape } else { "○" };
                let state = if reached { "EARNED" } else { "OPEN" };
                out.push_str(&format!(
                    "<span class=\"badge\">[{marker} {label}: {state}]</span> "
                ));
            }
            out.push_str("</p>\n</article>\n");
        }
        out.push_str("</div>\n");
    }

    out.push_str("<div class=\"trophy-grid\">\n");
    for card in &view.trophies {
        out.push_str(&format!(
            "<article class=\"studio-card trophy-card\" data-award=\"{}\" data-grant=\"{}\">\n",
            escape_html(&card.award_id),
            escape_html(&card.grant_id),
        ));
        out.push_str(&format!(
            "<h3>{}</h3>\n<p><span class=\"badge\" aria-label=\"{} — {}\">[{} {}]</span> <span class=\"badge {}\">{}</span> <span class=\"badge\">{}</span></p>\n",
            escape_html(&card.title),
            escape_html(&card.rarity_shape_name),
            escape_html(&card.rarity_label),
            escape_html(&card.rarity_shape),
            escape_html(&card.rarity_label),
            escape_html(&card.status_css),
            escape_html(&card.status_badge),
            escape_html(scope_label(card.scope)),
        ));
        out.push_str(&format!(
            "<p>{}</p>\n<p>Awarded: <strong>{} pts</strong> · Archetype: <code>{}</code> · Receipt: <code>{}</code> · Timestamp: <code>{}</code></p>\n",
            escape_html(&card.description),
            format_u128_commas(card.points_awarded),
            escape_html(&card.archetype_curie),
            escape_html(&card.receipt_prefix),
            card.granted_at_unix,
        ));
        if let Some(candidate_uri) = &card.badge_media_safe {
            // Re-sanitize and HTML-escape on render so deserialized or mutated
            // `TrophyShelfView` payloads cannot smuggle active schemes or raw HTML.
            if let Some(safe_uri) = sanitize_display_uri(candidate_uri) {
                out.push_str(&format!(
                    "<p class=\"badge-media\">Badge media: <code>{safe_uri}</code></p>\n"
                ));
            } else {
                out.push_str(
                    "<p class=\"badge-media\">Badge media: <span>[▲ OMITTED: UNSAFE URI]</span></p>\n",
                );
            }
        } else if card.badge_media_omitted {
            out.push_str(
                "<p class=\"badge-media\">Badge media: <span>[▲ OMITTED: UNSAFE URI]</span></p>\n",
            );
        }
        if card.criteria_hidden {
            out.push_str(
                "<p class=\"discovery-note\">[○ OPT-IN] Unlock criteria remain hidden until toggled on.</p>\n",
            );
        } else if let Some(summary) = &card.criteria_summary {
            out.push_str(&format!(
                "<p class=\"criteria-summary\">Criteria: {}</p>\n",
                escape_html(summary),
            ));
        }
        out.push_str("</article>\n");
    }
    out.push_str("</div>\n</section>");
    Ok(out)
}
