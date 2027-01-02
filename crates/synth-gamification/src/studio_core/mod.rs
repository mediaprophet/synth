// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Pure-Rust Dual-Persona Studio view-models and zero-JavaScript, XSS-escaped,
//! WCAG 1.4.1 shape+text static HTML renderers (`GAM-WP12a`, Docs 04, 05, 10).
//!
//! * **Human Craft Studio (`constellation`, `trophy_shelf`):** zero-decay 8-track
//!   mastery cards, next-tier coaching hints, custom award trophy shelf, ladder
//!   high-water-marks, and opt-in hidden discovery criteria. Strictly free of
//!   slashes, quarantine markers, penalties, or token-shaming labels.
//! * **AI Operations & Provenance Console (`league_console`):** 7-domain /
//!   7-index integer-bps standings, `[✕ QUARANTINED]` badges, and 4-axis Pareto
//!   indicators. Rejects `ActorKind::NaturalPerson` fail-closed.

pub mod constellation;
pub mod format;
pub mod league_console;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_regressions;
pub mod trophy_shelf;

pub use constellation::{
    build_constellation_view, render_constellation_html, ConstellationView, OnboardingPip,
    TrackCardView,
};
pub use format::{
    bps_to_whole_pct, escape_html, format_bps_pct, format_bps_tooltip, format_u128_commas,
    mastery_badge_shape_text, routing_badge_shape_text, sanitize_display_uri, short_digest,
    tier_badge_shape_text, wrap_static_document, StatusBadge,
};
pub use league_console::{
    build_league_console_view, build_league_row_view, render_league_console_html,
    DomainConsoleSection, LeagueConsoleView, LeagueRowInput, LeagueRowView,
};
pub use trophy_shelf::{
    build_trophy_shelf_view, render_trophy_shelf_html, LadderShelfView, TrophyCardView,
    TrophyShelfView,
};

use crate::types::GamError;

/// Render a standalone, CSP-locked static HTML page housing the Human Craft
/// Studio pane and optionally the separated AI Operations & Provenance Console.
///
/// The two personas stay visually and structurally separated inside distinct
/// `<section>` landmarks so punitive AI diagnostics never bleed into the human
/// craft workspace.
pub fn render_dual_persona_page(
    page_title: &str,
    constellation: &ConstellationView,
    trophy_shelf: Option<&TrophyShelfView>,
    league_console: Option<&LeagueConsoleView>,
) -> Result<String, GamError> {
    let mut body = String::with_capacity(4_096);
    body.push_str("<div class=\"persona-human-workspace\" aria-label=\"Human Craft Studio\">\n");
    body.push_str(&render_constellation_html(constellation)?);
    if let Some(shelf) = trophy_shelf {
        body.push('\n');
        body.push_str(&render_trophy_shelf_html(shelf)?);
    }
    body.push_str("\n</div>\n");
    if let Some(console) = league_console {
        body.push_str(
            "<aside class=\"persona-ai-ops-workspace\" aria-label=\"AI Operations Console\">\n",
        );
        body.push_str(&render_league_console_html(console)?);
        body.push_str("\n</aside>\n");
    }
    Ok(wrap_static_document(page_title, &body))
}
