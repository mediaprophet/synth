// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! AI Operations & Provenance League Console view-model and zero-JavaScript,
//! WCAG 1.4.1 shape+text static HTML renderer (Doc 05).
//!
//! Covers all 7 [`LeagueDomain`]s, all 7 integer-bps indices, `[✕ QUARANTINED]`
//! badges, and 4-axis Pareto frontier indicators. Unconditionally rejects
//! [`ActorKind::NaturalPerson`] fail-closed.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::format::{
    escape_html, format_bps_pct, format_bps_tooltip, format_u128_commas, routing_badge_shape_text,
    short_digest, StatusBadge,
};
use crate::league::{
    pareto_bottleneck_axis_bps, pareto_frontier, LeagueDomain, LeagueIndices, LeagueStanding,
    ParetoPoint, RoutingTier, QUARANTINE_STRIKE_THRESHOLD,
};
use crate::types::{is_valid_sha256_hex, ActorKind, GamError};

/// Validated input pairing a `LeagueStanding` with its explicit [`ActorKind`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeagueRowInput {
    pub actor: ActorKind,
    pub standing: LeagueStanding,
}

/// View-model for a single AI `ModelProcessAgent` row in one domain ledger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeagueRowView {
    pub actor: ActorKind,
    pub base_weights_digest: String,
    pub digest_prefix: String,
    pub latest_model_id: String,
    pub known_aliases: Vec<String>,
    pub domain: LeagueDomain,
    pub epoch_id: String,
    pub sample_count: u64,
    pub indices: LeagueIndices,
    pub mean_bps: u64,
    pub bottleneck_bps: u64,
    pub net_yield_per_10k_tokens: u128,
    pub energy_all_measured: bool,
    pub pareto: ParetoPoint,
    pub pareto_bottleneck_bps: u64,
    pub on_pareto_frontier: bool,
    pub quarantine_strikes_in_window: u64,
    pub is_quarantined: bool,
    pub quarantine_inherited: bool,
    pub probation_active: bool,
    pub needs_toolchain_refresh: bool,
    pub non_punitive_rescore_active: bool,
    pub routing_tier: RoutingTier,
    pub routing_badge: String,
    pub status_css: String,
}

/// One of the 7 domain sections rendered in the AI Operations Console.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainConsoleSection {
    pub domain: LeagueDomain,
    pub domain_name: String,
    pub rows: Vec<LeagueRowView>,
}

/// Complete 7-domain AI Operations & Provenance League Console view-model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeagueConsoleView {
    pub active_epoch_label: String,
    pub total_rows: usize,
    pub quarantined_count: usize,
    pub domains: Vec<DomainConsoleSection>,
}

fn ensure_ai_actor(actor: ActorKind) -> Result<(), GamError> {
    if !actor.is_slashable() {
        return Err(GamError::HumanProtectionViolation(
            "NaturalPerson cannot be rendered in the AI Operations & Provenance League Console"
                .into(),
        ));
    }
    Ok(())
}

/// Build and validate a single AI league row view-model (Pareto flag defaults
/// to `false`; domain-wide frontier membership is set by [`build_league_console_view`]).
pub fn build_league_row_view(input: &LeagueRowInput) -> Result<LeagueRowView, GamError> {
    ensure_ai_actor(input.actor)?;
    let s = &input.standing;
    if !is_valid_sha256_hex(&s.base_weights_digest) {
        return Err(GamError::InvalidDigest(format!(
            "base_weights_digest '{}' must be 64 lowercase hex",
            s.base_weights_digest
        )));
    }
    s.indices.validate()?;

    let is_quarantined = s.quarantine_locked
        || s.quarantine_strikes_in_window >= QUARANTINE_STRIKE_THRESHOLD
        || s.routing_tier == RoutingTier::Quarantined;
    let effective_tier = if is_quarantined {
        RoutingTier::Quarantined
    } else {
        s.routing_tier
    };
    let routing_badge = if is_quarantined {
        StatusBadge::Quarantined.bracketed()
    } else {
        let (shape, label) = routing_badge_shape_text(effective_tier);
        format!("[{shape} {label}]")
    };
    let status_css = match effective_tier {
        RoutingTier::Quarantined => StatusBadge::Quarantined.css_class(),
        RoutingTier::PremierBuilder | RoutingTier::StandardBuilder => {
            StatusBadge::Ready.css_class()
        }
        RoutingTier::SpecialistCandidate => StatusBadge::AlmostThere.css_class(),
    };
    let pareto = s.indices.to_pareto_point(s.energy_all_measured);

    Ok(LeagueRowView {
        actor: input.actor,
        base_weights_digest: s.base_weights_digest.clone(),
        digest_prefix: short_digest(&s.base_weights_digest),
        latest_model_id: s.latest_model_id.clone(),
        known_aliases: s.known_aliases.clone(),
        domain: s.domain,
        epoch_id: s.epoch_id.clone(),
        sample_count: s.sample_count,
        indices: s.indices,
        mean_bps: s.indices.mean_bps(),
        bottleneck_bps: s.indices.bottleneck_bps(),
        net_yield_per_10k_tokens: s.net_yield_per_10k_tokens,
        energy_all_measured: s.energy_all_measured,
        pareto,
        pareto_bottleneck_bps: pareto_bottleneck_axis_bps(&pareto),
        on_pareto_frontier: false,
        quarantine_strikes_in_window: s.quarantine_strikes_in_window,
        is_quarantined,
        quarantine_inherited: s.quarantine_inherited,
        probation_active: s.probation_active,
        needs_toolchain_refresh: s.needs_toolchain_refresh,
        non_punitive_rescore_active: s.non_punitive_rescore_active,
        routing_tier: effective_tier,
        routing_badge,
        status_css: status_css.to_owned(),
    })
}

/// Build the full 7-domain AI Operations & Provenance League Console view-model.
/// Rejects any [`ActorKind::NaturalPerson`] entry fail-closed.
pub fn build_league_console_view(
    rows: &[LeagueRowInput],
    active_epoch_label: &str,
) -> Result<LeagueConsoleView, GamError> {
    let mut grouped: BTreeMap<LeagueDomain, Vec<LeagueRowView>> = LeagueDomain::ALL
        .into_iter()
        .map(|d| (d, Vec::new()))
        .collect();

    let mut quarantined_count = 0usize;
    for row in rows {
        let view = build_league_row_view(row)?;
        if view.is_quarantined {
            quarantined_count += 1;
        }
        grouped.entry(view.domain).or_default().push(view);
    }

    let mut domains = Vec::with_capacity(LeagueDomain::ALL.len());
    for domain in LeagueDomain::ALL {
        let mut bucket = grouped.remove(&domain).unwrap_or_default();
        // Compute 4-axis Pareto frontier across non-quarantined rows in this domain.
        let candidates: Vec<(String, ParetoPoint)> = bucket
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.is_quarantined)
            .map(|(idx, r)| (idx.to_string(), r.pareto))
            .collect();
        let frontier_ids = pareto_frontier(&candidates);
        for (idx, row) in bucket.iter_mut().enumerate() {
            let key = idx.to_string();
            row.on_pareto_frontier = !row.is_quarantined && frontier_ids.contains(&key);
        }
        bucket.sort_by(|a, b| {
            b.routing_tier
                .cmp(&a.routing_tier)
                .then_with(|| b.on_pareto_frontier.cmp(&a.on_pareto_frontier))
                .then_with(|| b.mean_bps.cmp(&a.mean_bps))
                .then_with(|| b.net_yield_per_10k_tokens.cmp(&a.net_yield_per_10k_tokens))
                .then_with(|| a.base_weights_digest.cmp(&b.base_weights_digest))
        });
        domains.push(DomainConsoleSection {
            domain,
            domain_name: domain.as_str().to_owned(),
            rows: bucket,
        });
    }

    Ok(LeagueConsoleView {
        active_epoch_label: active_epoch_label.to_owned(),
        total_rows: rows.len(),
        quarantined_count,
        domains,
    })
}

fn render_bps_cell(val: u64) -> String {
    format!(
        "<td title=\"{}\">{}</td>",
        escape_html(&format_bps_tooltip(val)),
        escape_html(&format_bps_pct(val)),
    )
}

fn render_row_flags(row: &LeagueRowView, row_quarantined: bool) -> String {
    let mut flags = Vec::new();
    if row_quarantined {
        flags.push("<span class=\"badge badge-quarantined\">[✕ EXCLUDED: QUARANTINED]</span>".to_owned());
    } else if row.on_pareto_frontier {
        flags.push("<span class=\"badge badge-ready\">[◆ PARETO FRONTIER]</span>".to_owned());
    } else {
        flags.push("<span class=\"badge badge-idle\">[○ DOMINATED]</span>".to_owned());
    }
    if row.quarantine_inherited {
        flags.push("<span class=\"badge badge-quarantined\">[↳ INHERITED]</span>".to_owned());
    }
    if row.probation_active {
        flags.push("<span class=\"badge badge-progress\">[◐ PROBATION]</span>".to_owned());
    }
    if row.needs_toolchain_refresh {
        flags.push("<span class=\"badge badge-attention\">[▲ REFRESH NEEDED]</span>".to_owned());
    }
    if row.non_punitive_rescore_active {
        flags.push("<span class=\"badge badge-idle\">[○ EPOCH RESCORE]</span>".to_owned());
    }
    if row.energy_all_measured {
        flags.push("<span class=\"badge badge-ready\">[✓ ENERGY MEASURED]</span>".to_owned());
    } else {
        flags.push("<span class=\"badge badge-attention\">[▲ ENERGY UNKNOWN]</span>".to_owned());
    }
    flags.join(" ")
}

/// Render the AI Operations & Provenance League Console as zero-JS, XSS-escaped,
/// WCAG 1.4.1 shape+text static HTML. Re-validates every row against
/// [`ActorKind::NaturalPerson`] fail-closed.
pub fn render_league_console_html(view: &LeagueConsoleView) -> Result<String, GamError> {
    let mut body = String::with_capacity(8_192);
    let mut quarantined_count = 0usize;

    for section in &view.domains {
        body.push_str(&format!(
            "<div class=\"domain-section\" data-domain=\"{}\">\n<h3>Domain: {} ({} entries)</h3>\n",
            escape_html(&section.domain_name),
            escape_html(&section.domain_name),
            section.rows.len(),
        ));
        if section.rows.is_empty() {
            body.push_str("<p class=\"empty-domain\">[○ NO ENTRIES] No evaluated AI model standings in this domain.</p>\n</div>\n");
            continue;
        }
        body.push_str("<table class=\"league-table\">\n<thead><tr>\
<th>Model / Digest</th><th>Tier &amp; Strikes</th>\
<th>First-Pass</th><th>Spec</th><th>Optim.</th><th>Survival</th>\
<th>Economy</th><th>Prov.</th><th>Capab.</th>\
<th>Mean / Net Yield</th><th>4-Axis Pareto &amp; Flags</th>\
</tr></thead>\n<tbody>\n");
        for row in &section.rows {
            ensure_ai_actor(row.actor)?;
            let row_quarantined = row.is_quarantined
                || row.quarantine_strikes_in_window >= QUARANTINE_STRIKE_THRESHOLD
                || row.routing_tier == RoutingTier::Quarantined
                || row.routing_badge == StatusBadge::Quarantined.bracketed()
                || row.status_css == StatusBadge::Quarantined.css_class();
            let (status_css, routing_badge) = if row_quarantined {
                quarantined_count += 1;
                (
                    StatusBadge::Quarantined.css_class(),
                    StatusBadge::Quarantined.bracketed(),
                )
            } else {
                (row.status_css.as_str(), row.routing_badge.clone())
            };
            let aliases = if row.known_aliases.is_empty() {
                String::new()
            } else {
                format!(
                    "<br><small>Aliases: {}</small>",
                    escape_html(&row.known_aliases.join(", "))
                )
            };
            let pareto_summary = format!(
                "Q:{} O:{} C:{} T:{} (min {})",
                format_bps_pct(row.pareto.quality_bps),
                format_bps_pct(row.pareto.optimisation_bps),
                format_bps_pct(row.pareto.capability_mastery_bps),
                format_bps_pct(row.pareto.token_economy_bps),
                format_bps_pct(row.pareto_bottleneck_bps),
            );
            body.push_str("<tr>");
            body.push_str(&format!(
                "<td><strong>{}</strong><br><code>{}</code> · n={} · ep:<code>{}</code>{aliases}</td>",
                escape_html(&row.latest_model_id),
                escape_html(&row.digest_prefix),
                row.sample_count,
                escape_html(&row.epoch_id),
            ));
            body.push_str(&format!(
                "<td><span class=\"badge {}\">{}</span><br><small>Strikes: {}/{}</small></td>",
                escape_html(status_css),
                escape_html(&routing_badge),
                row.quarantine_strikes_in_window,
                QUARANTINE_STRIKE_THRESHOLD,
            ));
            body.push_str(&render_bps_cell(row.indices.first_pass_accuracy_bps));
            body.push_str(&render_bps_cell(row.indices.spec_adherence_bps));
            body.push_str(&render_bps_cell(row.indices.optimisation_efficiency_bps));
            body.push_str(&render_bps_cell(row.indices.verification_survival_bps));
            body.push_str(&render_bps_cell(row.indices.remediation_economy_bps));
            body.push_str(&render_bps_cell(row.indices.provenance_integrity_bps));
            body.push_str(&render_bps_cell(row.indices.capability_mastery_bps));
            body.push_str(&format!(
                "<td title=\"Mean {} / Bottleneck {}\">{}<br><small>Yield: {}/10k</small></td>",
                escape_html(&format_bps_tooltip(row.mean_bps)),
                escape_html(&format_bps_tooltip(row.bottleneck_bps)),
                escape_html(&format_bps_pct(row.mean_bps)),
                format_u128_commas(row.net_yield_per_10k_tokens),
            ));
            body.push_str(&format!(
                "<td>{}<br><small>{}</small></td>",
                render_row_flags(row, row_quarantined),
                escape_html(&pareto_summary),
            ));
            body.push_str("</tr>\n");
        }
        body.push_str("</tbody>\n</table>\n</div>\n");
    }
    let mut out = String::with_capacity(body.len() + 384);
    out.push_str("<section class=\"studio-card league-console\" aria-label=\"AI Operations and Provenance League Console\">\n");
    out.push_str(&format!(
        "<header><h2>AI Operations &amp; Provenance League Console</h2>\n<p>Epoch: <strong>{}</strong> · Model Entries: <strong>{}</strong> · Quarantined: <strong>{}</strong> · Scope: <em>AI ModelProcessAgent only</em></p></header>\n",
        escape_html(&view.active_epoch_label),
        format_u128_commas(view.total_rows as u128),
        format_u128_commas(quarantined_count as u128),
    ));
    out.push_str(&body);
    out.push_str("</section>");
    Ok(out)
}
