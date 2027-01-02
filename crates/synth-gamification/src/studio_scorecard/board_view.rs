// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Arena Board View-Model and zero-JS, WCAG 1.4.1 text+shape static HTML
//! renderer covering Weight-Class *Komi* normalization, Stress Deck cards, and
//! Prosperity Anti-Monopoly Pool (`>= 3`) status (Doc 12 §§2.5, 2.10, 3).

use serde::{Deserialize, Serialize};

use super::text_for_actor;
use crate::arena_mechanics::{
    apply_weight_class_komi, CommonsNeighborhoodSet, StressDeckCard, WeightClass,
    MIN_NEIGHBORHOOD_MEMBERS,
};
use crate::studio_core::format::{
    bps_to_whole_pct, escape_html, format_bps_pct, format_bps_tooltip, format_u128_commas,
    short_digest, StatusBadge,
};
use crate::types::{clamp_bps, div_round_bankers_u128, ActorKind, GamError, BPS_ONE};

/// Input row describing one participant's Weight-Class *Komi* evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KomiEntryInput {
    pub participant_id: String,
    pub actor: ActorKind,
    pub weight_class: WeightClass,
    pub raw_score_bps: u64,
    pub zero_egress_verified: bool,
    pub glicko_rating_pts: Option<u64>,
    pub glicko_rd_pts: Option<u64>,
}

/// View-model row for Weight-Class *Komi* handicap normalization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KomiRowView {
    pub participant_id: String,
    pub weight_class: WeightClass,
    pub weight_class_label: String,
    pub raw_score_bps: u64,
    pub komi_handicap_bps: u64,
    pub adjusted_score_bps: u64,
    pub zero_egress_verified: bool,
    pub glicko_rating_pts: Option<u64>,
    pub glicko_rd_pts: Option<u64>,
}

/// View-model card for one deterministic Stress Deck perturbation card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StressDeckCardView {
    pub card_id: String,
    pub title: String,
    pub probe_domain: String,
}

/// View-model for Prosperity Anti-Monopoly Pool (`CommonsNeighborhoodSet >= 3`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProsperityPoolView {
    pub set_id: String,
    pub total_members: u64,
    pub verified_members: u64,
    pub required_minimum: u64,
    pub neighborhood_complete: bool,
    pub progress_bps: u64,
}

/// Complete Arena Board View-Model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaBoardView {
    pub arena_title: String,
    pub viewer_actor: ActorKind,
    pub stress_seed_sha256: Option<String>,
    pub komi_rows: Vec<KomiRowView>,
    pub stress_cards: Vec<StressDeckCardView>,
    pub prosperity_pools: Vec<ProsperityPoolView>,
}

/// Human-readable label for a hardware [`WeightClass`].
pub const fn weight_class_label(wc: WeightClass) -> &'static str {
    match wc {
        WeightClass::Edge4GiB => "Edge 4 GiB",
        WeightClass::Desktop16GiB => "Desktop 16 GiB",
        WeightClass::Workstation64GiB => "Workstation 64 GiB",
        WeightClass::FrontierCluster => "Frontier Cluster",
    }
}

/// Build an [`ArenaBoardView`] using exact integer-bps *Komi* math and
/// Prosperity Pool `>= 3` status checks.
pub fn build_arena_board_view(
    arena_title: &str,
    viewer_actor: ActorKind,
    komi_entries: &[KomiEntryInput],
    stress_seed_sha256: Option<String>,
    stress_cards: &[StressDeckCard],
    neighborhoods: &[CommonsNeighborhoodSet],
) -> Result<ArenaBoardView, GamError> {
    let mut komi_rows = Vec::with_capacity(komi_entries.len());
    for entry in komi_entries {
        if entry.participant_id.trim().is_empty() {
            return Err(GamError::Invariant(
                "Komi participant_id must not be empty".into(),
            ));
        }
        let raw = clamp_bps(entry.raw_score_bps);
        let adjusted =
            apply_weight_class_komi(raw, entry.weight_class, entry.zero_egress_verified);
        let komi_handicap_bps = if entry.zero_egress_verified {
            entry.weight_class.verified_komi_bps()
        } else {
            0
        };
        komi_rows.push(KomiRowView {
            participant_id: entry.participant_id.clone(),
            weight_class: entry.weight_class,
            weight_class_label: weight_class_label(entry.weight_class).to_owned(),
            raw_score_bps: raw,
            komi_handicap_bps,
            adjusted_score_bps: adjusted,
            zero_egress_verified: entry.zero_egress_verified,
            glicko_rating_pts: entry.glicko_rating_pts,
            glicko_rd_pts: entry.glicko_rd_pts,
        });
    }

    let stress_views = stress_cards
        .iter()
        .map(|c| StressDeckCardView {
            card_id: c.card_id.clone(),
            title: c.title.clone(),
            probe_domain: c.probe_domain.clone(),
        })
        .collect();

    let mut prosperity_pools = Vec::with_capacity(neighborhoods.len());
    for n in neighborhoods {
        let denom = n.total_members.max(MIN_NEIGHBORHOOD_MEMBERS);
        let progress_bps = div_round_bankers_u128(
            (n.verified_members as u128).saturating_mul(BPS_ONE as u128),
            denom as u128,
        )
        .min(BPS_ONE as u128) as u64;
        prosperity_pools.push(ProsperityPoolView {
            set_id: n.set_id.clone(),
            total_members: n.total_members,
            verified_members: n.verified_members,
            required_minimum: MIN_NEIGHBORHOOD_MEMBERS,
            neighborhood_complete: n.neighborhood_complete
                && n.total_members >= MIN_NEIGHBORHOOD_MEMBERS
                && n.verified_members == n.total_members,
            progress_bps,
        });
    }

    Ok(ArenaBoardView {
        arena_title: arena_title.to_owned(),
        viewer_actor,
        stress_seed_sha256,
        komi_rows,
        stress_cards: stress_views,
        prosperity_pools,
    })
}

/// Render the Arena Board View as zero-JS, XSS-escaped, WCAG 1.4.1 text+shape HTML.
pub fn render_arena_board_html(view: &ArenaBoardView) -> Result<String, GamError> {
    let actor = view.viewer_actor;
    let title = escape_html(&text_for_actor(&view.arena_title, actor));
    let mut out = String::with_capacity(4_096);
    out.push_str("<section class=\"studio-card arena-board\" aria-label=\"Arena Board View\">\n");
    out.push_str(&format!(
        "<header><h2>Arena Board — {title}</h2>\n<p>Weight-Class <em>Komi</em> · Stress Deck Perturbations · Prosperity Pool (min {MIN_NEIGHBORHOOD_MEMBERS} unique verified members)</p></header>\n"
    ));

    out.push_str("<div class=\"board-komi\">\n<h3>Weight-Class Komi Normalization</h3>\n");
    if view.komi_rows.is_empty() {
        out.push_str("<p>[○ NO ENTRIES] No Weight-Class Komi matchups recorded.</p>\n");
    } else {
        out.push_str("<table class=\"league-table\">\n<thead><tr>\
<th>Participant</th><th>Weight Class</th><th>Raw Score</th>\
<th>Komi Handicap</th><th>Adjusted Score</th><th>Zero-Egress Attestation</th>\
</tr></thead>\n<tbody>\n");
        for row in &view.komi_rows {
            let raw_bps = clamp_bps(row.raw_score_bps);
            let komi_bps = if row.zero_egress_verified {
                row.weight_class.verified_komi_bps()
            } else {
                0
            };
            let adjusted_bps =
                apply_weight_class_komi(raw_bps, row.weight_class, row.zero_egress_verified);
            let badge = if row.zero_egress_verified {
                "<span class=\"badge badge-ready\">[✓ ZERO-EGRESS VERIFIED]</span>"
            } else {
                "<span class=\"badge badge-idle\">[○ UNVERIFIED: +0 KOMI]</span>"
            };
            let rating_note = match (row.glicko_rating_pts, row.glicko_rd_pts) {
                (Some(r), Some(rd)) => format!(
                    "<br><small>Rating: {} (RD {})</small>",
                    format_u128_commas(r as u128),
                    format_u128_commas(rd as u128)
                ),
                _ => String::new(),
            };
            out.push_str(&format!(
                "<tr><td><strong>{}</strong>{rating_note}</td><td>{}</td>\
<td title=\"{}\">{}</td><td title=\"{}\">+{}</td>\
<td title=\"{}\">{}</td><td>{badge}</td></tr>\n",
                escape_html(&text_for_actor(&row.participant_id, actor)),
                escape_html(&row.weight_class_label),
                escape_html(&format_bps_tooltip(raw_bps)),
                escape_html(&format_bps_pct(raw_bps)),
                escape_html(&format_bps_tooltip(komi_bps)),
                escape_html(&format_bps_pct(komi_bps)),
                escape_html(&format_bps_tooltip(adjusted_bps)),
                escape_html(&format_bps_pct(adjusted_bps)),
            ));
        }
        out.push_str("</tbody>\n</table>\n");
    }
    out.push_str("</div>\n");

    out.push_str("<div class=\"board-stress-deck\">\n<h3>Stress Deck Cards</h3>\n");
    if let Some(ref seed) = view.stress_seed_sha256 {
        out.push_str(&format!(
            "<p>Deterministic draw seed: <code>{}</code></p>\n",
            short_digest(seed)
        ));
    }
    if view.stress_cards.is_empty() {
        out.push_str("<p>[○ NOT DRAWN] No stress perturbation cards drawn yet.</p>\n");
    } else {
        out.push_str("<div class=\"track-grid\">\n");
        for card in &view.stress_cards {
            out.push_str(&format!(
                "<article class=\"studio-card stress-card\" data-card-id=\"{}\">\
<p><span class=\"badge badge-progress\">[◆ STRESS CARD]</span> <code>{}</code></p>\
<h4>{}</h4>\
<p>Probe domain: <code>{}</code></p></article>\n",
                escape_html(&text_for_actor(&card.card_id, actor)),
                escape_html(&text_for_actor(&card.card_id, actor)),
                escape_html(&text_for_actor(&card.title, actor)),
                escape_html(&text_for_actor(&card.probe_domain, actor)),
            ));
        }
        out.push_str("</div>\n");
    }
    out.push_str("</div>\n");

    out.push_str("<div class=\"board-prosperity-pool\">\n<h3>Prosperity Pool Status (Rule P4: &gt;= 3 Members)</h3>\n");
    if view.prosperity_pools.is_empty() {
        out.push_str("<p>[○ NO POOLS] No Commons Neighborhood Sets active.</p>\n");
    } else {
        out.push_str("<div class=\"track-grid\">\n");
        for pool in &view.prosperity_pools {
            let (status, badge_text) = if pool.neighborhood_complete {
                (StatusBadge::Ready, "[✓ COMPLETE: >= 3 VERIFIED]")
            } else if pool.total_members < pool.required_minimum {
                (StatusBadge::NeedsAttention, "[▲ BELOW MINIMUM (3)]")
            } else {
                (StatusBadge::AlmostThere, "[◐ VERIFYING MEMBERS]")
            };
            let pct_whole = bps_to_whole_pct(pool.progress_bps);
            out.push_str(&format!(
                "<article class=\"studio-card prosperity-card\" data-set-id=\"{}\">\
<h4>{}</h4>\
<p><span class=\"badge {}\">{badge_text}</span></p>\
<p>Verified members: <strong>{} / {}</strong> (minimum required: {})</p>\
<div class=\"progress-track\" role=\"progressbar\" aria-label=\"{} prosperity pool\" aria-valuemin=\"0\" aria-valuemax=\"100\" aria-valuenow=\"{pct_whole}\">\
<div class=\"progress-fill\" style=\"width:{pct_whole}%\"></div></div>\
<p class=\"progress-caption\">{} of neighborhood verified · Non-monetary ProductionPointUnit commons pool</p></article>\n",
                escape_html(&text_for_actor(&pool.set_id, actor)),
                escape_html(&text_for_actor(&pool.set_id, actor)),
                escape_html(status.css_class()),
                format_u128_commas(pool.verified_members as u128),
                format_u128_commas(pool.total_members as u128),
                pool.required_minimum,
                escape_html(&text_for_actor(&pool.set_id, actor)),
                escape_html(&format_bps_pct(pool.progress_bps)),
            ));
        }
        out.push_str("</div>\n");
    }
    out.push_str("</div>\n</section>");
    Ok(out)
}
