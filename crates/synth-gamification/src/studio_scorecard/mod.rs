// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Pure-Rust Scorecard Studio view-models and zero-JavaScript, XSS-escaped,
//! WCAG 1.4.1 text+shape static HTML renderers (`GAM-WP12b`, Docs 10, 13–15, 17–18).
//!
//! * **`board_view`:** Arena Board View (Weight-Class *Komi*, Stress Deck cards,
//!   Prosperity Pool `>= 3` status).
//! * **`lightbox_view`:** Pure-HTML 3-column `diff_lightbox` panel & WCAG 1.4.1 badges.
//! * **`scorecard_view`:** Dual-Persona Delivery Scorecard (`Level0_Intent`,
//!   `Level1_Craft`, `Level2_Ledger`) with unconditional punitive-term scrubbing
//!   for [`ActorKind::NaturalPerson`].
//! * **`domain_panels`:** Cross-Domain Rubric panel (6 Meta-Dimensions & 11
//!   profiles), Synth Toolkit Discovery / Capability Mastery panel (11 archetypes,
//!   `L0`–`L4`), and `.q42` Evidence Grounding panel (`E1`–`E5` + fiction canon).
//! * **`spectral_panel`:** Space Physics (`B15`), gravity/vacuum regime, and
//!   multi-illuminant Spectral EMF sweep panel (`>= 3` SPDs, `VIS_ONLY` gate).

pub mod board_view;
pub mod domain_panels;
pub mod lightbox_view;
pub mod scorecard_view;
pub mod spectral_panel;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_panels;

use serde::{Deserialize, Serialize};

pub use board_view::{
    build_arena_board_view, render_arena_board_html, ArenaBoardView, KomiEntryInput, KomiRowView,
    ProsperityPoolView, StressDeckCardView,
};
pub use domain_panels::{
    render_capability_panel_html, render_evidence_panel_html, render_rubric_panel_html,
};
pub use lightbox_view::render_diff_lightbox_html;
pub use scorecard_view::{
    build_scorecard_view, render_scorecard_html, DeliveryScorecardView, ScorecardLineItemView,
};
pub use spectral_panel::{
    render_space_spectral_panel_html, SpaceSpectralPanelInput,
};

use crate::capability_audit::CapabilityUtilizationReport;
use crate::evidence_grounding::EvidenceGroundingEvaluation;
use crate::studio_core::format::wrap_static_document;
use crate::types::{ActorKind, GamError};

/// Three-level progressive disclosure selector (Doc 10 §6.1, Doc 13 §3.4).
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DisclosureLevel {
    Level0_Intent,
    Level1_Craft,
    Level2_Ledger,
}

impl DisclosureLevel {
    /// Canonical human-readable label for this disclosure level.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Level0_Intent => "Level 0 — Intent Summary",
            Self::Level1_Craft => "Level 1 — Craft Details",
            Self::Level2_Ledger => "Level 2 — Exact Ledger",
        }
    }
}

/// Ordered replacement rules removing punitive terms from human-facing prose.
/// Applied strictly prior to HTML escaping whenever `actor == ActorKind::NaturalPerson`.
const HUMAN_SCRUB_RULES: [(&str, &str); 25] = [
    ("disqualified", "needs-review"),
    ("quarantined", "paused"),
    ("quarantine", "review-hold"),
    ("slashing", "adjustment"),
    ("slashed", "adjusted"),
    ("slash", "note"),
    ("penalties", "notes"),
    ("penalty", "note"),
    ("penalize", "adjust"),
    ("penalise", "adjust"),
    ("punitive", "constructive"),
    ("punish", "guide"),
    ("forfeit", "release"),
    ("sanction", "review-note"),
    ("clawback", "reconciliation"),
    ("shaming", "feedback"),
    ("shame", "feedback"),
    ("strikes", "notes"),
    ("strike", "note"),
    ("probation", "onboarding"),
    ("escrow", "staging"),
    ("tokens", "budget-units"),
    ("token", "budget-unit"),
    ("bypassed", "unverified"),
    ("bypass", "workaround"),
];

/// Replace punitive vocabulary case-insensitively with constructive equivalents
/// for [`ActorKind::NaturalPerson`] displays. Preserves valid UTF-8 boundaries.
/// Callers must pass the returned string through [`crate::studio_core::format::escape_html`].
pub fn scrub_human_punitive_text(input: &str) -> String {
    let mut current = input.to_owned();
    for (needle, replacement) in HUMAN_SCRUB_RULES {
        current = replace_ascii_case_insensitive(&current, needle, replacement);
    }
    current
}

/// Return `input` scrubbed for natural persons, or untouched for AI agents.
pub fn text_for_actor(input: &str, actor: ActorKind) -> String {
    if actor.is_slashable() {
        input.to_owned()
    } else {
        scrub_human_punitive_text(input)
    }
}

fn replace_ascii_case_insensitive(haystack: &str, needle_lower: &str, replacement: &str) -> String {
    let bytes = haystack.as_bytes();
    let n_bytes = needle_lower.as_bytes();
    if n_bytes.is_empty() || bytes.len() < n_bytes.len() {
        return haystack.to_owned();
    }
    let mut out = String::with_capacity(haystack.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if i + n_bytes.len() <= bytes.len()
            && bytes[i..i + n_bytes.len()].eq_ignore_ascii_case(n_bytes)
        {
            out.push_str(replacement);
            i += n_bytes.len();
        } else {
            let ch = haystack[i..].chars().next().expect("valid UTF-8 offset");
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// Assemble a complete, CSP-locked, zero-JS static HTML page combining the
/// Arena Board, Dual-Persona Delivery Scorecard (with 3-column `diff_lightbox`),
/// and optional Domain, Capability, Evidence, and Space/Spectral EMF panels.
pub fn render_scorecard_studio_page(
    page_title: &str,
    board: Option<&ArenaBoardView>,
    scorecard: &DeliveryScorecardView,
    capability: Option<&CapabilityUtilizationReport>,
    evidence: Option<&EvidenceGroundingEvaluation>,
    space_spectral: Option<&SpaceSpectralPanelInput<'_>>,
) -> Result<String, GamError> {
    let actor = scorecard.actor_kind;
    let wrapper_class = if actor.is_slashable() {
        "persona-ai-ops-workspace"
    } else {
        "persona-human-workspace"
    };
    let safe_title = text_for_actor(page_title, actor);
    let mut body = String::with_capacity(8_192);
    body.push_str(&format!("<main class=\"{wrapper_class}\" aria-label=\"Scorecard Studio\">\n"));
    body.push_str(&render_scorecard_html(scorecard)?);
    if let Some(b) = board {
        body.push('\n');
        body.push_str(&render_arena_board_html(b)?);
    }
    body.push('\n');
    body.push_str(&render_rubric_panel_html(
        &scorecard.work_rubric_eval,
        actor,
        scorecard.disclosure,
    ));
    if let Some(cap) = capability {
        body.push('\n');
        body.push_str(&render_capability_panel_html(cap, actor, scorecard.disclosure));
    }
    if let Some(ev) = evidence {
        body.push('\n');
        body.push_str(&render_evidence_panel_html(ev, actor, scorecard.disclosure));
    }
    if let Some(sp) = space_spectral {
        body.push('\n');
        body.push_str(&render_space_spectral_panel_html(sp, actor, scorecard.disclosure)?);
    }
    body.push_str("\n</main>");
    Ok(wrap_static_document(&safe_title, &body))
}
