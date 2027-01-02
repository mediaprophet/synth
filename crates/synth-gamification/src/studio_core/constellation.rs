// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Eight-track Human Craft Constellation view-model and zero-JavaScript,
//! WCAG 1.4.1 shape+text static HTML renderer (Doc 10 §§2, 6).
//!
//! Strictly non-coercive and zero-decay: contains zero punitive mechanics,
//! zero negative standing labels, and zero resource-burn comparisons.

use serde::{Deserialize, Serialize};

use super::format::{
    bps_to_whole_pct, escape_html, format_bps_pct, format_bps_tooltip, format_u128_commas,
    mastery_badge_shape_text, StatusBadge,
};
use crate::progression::{CraftTrackId, HumanCraftProfile, MasteryTier};
use crate::types::{clamp_bps, div_round_bankers_u128, ActorKind, GamError, BPS_ONE};

/// Onboarding milestone pip displayed inside `MasteryTier::Apprentice` (Doc 10 §2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingPip {
    pub label: String,
    pub target_pts: u128,
    pub reached: bool,
}

/// View-model for a single zero-decay human craft discipline track card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackCardView {
    pub track: CraftTrackId,
    pub curie: String,
    pub display_name: String,
    pub craft_focus: String,
    pub tier: MasteryTier,
    pub tier_shape: String,
    pub tier_label: String,
    pub progress_pts: u128,
    pub verified_objectives: u64,
    pub tier_progress_bps: u64,
    pub next_tier: Option<MasteryTier>,
    pub next_tier_label: Option<String>,
    pub pts_to_next_tier: Option<u128>,
    pub coaching_hint: String,
    pub onboarding_pips: Vec<OnboardingPip>,
}

/// Full 8-track Human Craft Constellation view-model for one `NaturalPerson`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConstellationView {
    pub contributor_id: String,
    pub actor: ActorKind,
    pub total_progress_pts: u128,
    pub clean_handoff_count: u64,
    pub negative_findings_count: u64,
    pub research_integrity_credit_pts: u128,
    pub tracks: Vec<TrackCardView>,
}

fn track_display_metadata(track: CraftTrackId) -> (&'static str, &'static str) {
    match track {
        CraftTrackId::TrackResearchProvenance => (
            "Research & Ontology",
            "Taxa .q42, ResearchDossier, BioPortal OWL, GIS/DEM, licensing & citations",
        ),
        CraftTrackId::TrackVisualDirection => (
            "Look-Dev & Target Art",
            "Concept art, ArtBible, orthographic turnarounds, AgX cards & story bibles",
        ),
        CraftTrackId::TrackSpatialGeometry => (
            "Holographic Geometry",
            ".10d v2 HOLO, harmonic LODs, anatomy, DFM, AREF/INST & texel hygiene",
        ),
        CraftTrackId::TrackSpectralLookDev => (
            "Spectral Shaders",
            "Etalon WGSL/WESL, .emf BRDFs, auto_realism & inverse_polish",
        ),
        CraftTrackId::TrackKineticsAcoustics => (
            "Acoustics & Kinetics",
            ".qac spatial audio, XPBD, SKL2 motion & .vibe weaves",
        ),
        CraftTrackId::TrackOntologySystems => (
            "Systems & Optimisation",
            "Budgets, SVT KTX2, 4 KB QBDL, .qar archival & cross-LOD continuity",
        ),
        CraftTrackId::TrackPerformanceCraft => (
            "Stewardship & Review",
            "M2/M3 attestations, 4-pass critiques, mentoring & award packs",
        ),
        CraftTrackId::TrackEditorialScholarship => (
            "Editorial & Scholarship",
            "Literary craft, encyclopedic neutrality, methodology & accessible docs",
        ),
    }
}

fn build_onboarding_pips(tier: MasteryTier, pts: u128) -> Vec<OnboardingPip> {
    if tier != MasteryTier::Apprentice {
        return Vec::new();
    }
    vec![
        OnboardingPip {
            label: "Spark Earned".into(),
            target_pts: 100,
            reached: pts >= 100,
        },
        OnboardingPip {
            label: "First Draft Check".into(),
            target_pts: 250,
            reached: pts >= 250,
        },
        OnboardingPip {
            label: "Ready for Practitioner".into(),
            target_pts: MasteryTier::Practitioner.min_pts(),
            reached: pts >= MasteryTier::Practitioner.min_pts(),
        },
    ]
}

fn compute_tier_progress_bps(tier: MasteryTier, pts: u128) -> (u64, Option<u128>, Option<MasteryTier>) {
    let Some(next) = tier.next_tier() else {
        return (BPS_ONE, None, None);
    };
    let next_min = next.min_pts();
    let cur_min = tier.min_pts();
    if pts >= next_min {
        return (BPS_ONE, Some(0), Some(next));
    }
    let span = next_min.saturating_sub(cur_min);
    if span == 0 {
        return (BPS_ONE, Some(0), Some(next));
    }
    // `pts < next_min` implies `earned < span <= 20_000`, so multiplying by `10_000` cannot overflow.
    let earned = pts.saturating_sub(cur_min);
    let raw = div_round_bankers_u128(earned * (BPS_ONE as u128), span) as u64;
    let remaining = next_min.saturating_sub(pts);
    (clamp_bps(raw), Some(remaining), Some(next))
}

fn build_coaching_hint(
    tier: MasteryTier,
    next: Option<MasteryTier>,
    remaining: Option<u128>,
    pts: u128,
) -> String {
    match (next, remaining) {
        (None, _) => format!(
            "Top rank reached ({} cumulative pts, zero decay). Share craft via mentoring or open commons works.",
            format_u128_commas(pts)
        ),
        (Some(next_tier), Some(rem)) => {
            let (_, next_label) = mastery_badge_shape_text(next_tier);
            if rem == 0 {
                format!("Progress ready for {next_label}; complete the next verified craft check.")
            } else if tier == MasteryTier::Apprentice && pts < 100 {
                let to_spark = 100u128.saturating_sub(pts);
                format!(
                    "{} pts to Spark Earned (100 pts) — {} pts to {next_label}. Zero decay.",
                    format_u128_commas(to_spark),
                    format_u128_commas(rem)
                )
            } else if tier == MasteryTier::Apprentice && pts < 250 {
                let to_draft = 250u128.saturating_sub(pts);
                format!(
                    "{} pts to First Draft Check (250 pts) — {} pts to {next_label}. Zero decay.",
                    format_u128_commas(to_draft),
                    format_u128_commas(rem)
                )
            } else {
                format!(
                    "{} pts to {next_label} ({} pts cumulative). Zero decay — progress stays permanently.",
                    format_u128_commas(rem),
                    format_u128_commas(pts)
                )
            }
        }
        (Some(next_tier), None) => {
            let (_, next_label) = mastery_badge_shape_text(next_tier);
            format!("Continuing toward {next_label}. Zero decay.")
        }
    }
}

/// Build the validated 8-track Human Craft Constellation view-model.
/// Rejects any non-[`ActorKind::NaturalPerson`] profile fail-closed.
pub fn build_constellation_view(profile: &HumanCraftProfile) -> Result<ConstellationView, GamError> {
    profile.validate()?;
    let mut tracks = Vec::with_capacity(CraftTrackId::ALL.len());
    for track in CraftTrackId::ALL {
        let standing = profile.standing(track);
        let (display_name, craft_focus) = track_display_metadata(track);
        let (tier_shape, tier_label) = mastery_badge_shape_text(standing.tier);
        let (tier_progress_bps, pts_to_next_tier, next_tier) =
            compute_tier_progress_bps(standing.tier, standing.progress_pts);
        let next_tier_label = next_tier.map(|t| mastery_badge_shape_text(t).1.to_owned());
        let coaching_hint =
            build_coaching_hint(standing.tier, next_tier, pts_to_next_tier, standing.progress_pts);
        tracks.push(TrackCardView {
            track,
            curie: track.curie().to_owned(),
            display_name: display_name.to_owned(),
            craft_focus: craft_focus.to_owned(),
            tier: standing.tier,
            tier_shape: tier_shape.to_owned(),
            tier_label: tier_label.to_owned(),
            progress_pts: standing.progress_pts,
            verified_objectives: standing.verified_objectives,
            tier_progress_bps,
            next_tier,
            next_tier_label,
            pts_to_next_tier,
            coaching_hint,
            onboarding_pips: build_onboarding_pips(standing.tier, standing.progress_pts),
        });
    }
    Ok(ConstellationView {
        contributor_id: profile.contributor_id.clone(),
        actor: profile.actor,
        total_progress_pts: profile.total_progress_pts(),
        clean_handoff_count: profile.clean_handoff_count,
        negative_findings_count: profile.negative_findings_count,
        research_integrity_credit_pts: profile.research_integrity_credit_pts,
        tracks,
    })
}

fn track_status_badge(card: &TrackCardView) -> StatusBadge {
    if card.progress_pts == 0 && card.verified_objectives == 0 {
        StatusBadge::NotStarted
    } else if card.next_tier.is_none() || card.tier_progress_bps >= BPS_ONE {
        StatusBadge::Ready
    } else {
        StatusBadge::AlmostThere
    }
}

/// Render the Human Craft Constellation card as zero-JS, XSS-escaped,
/// WCAG 1.4.1 shape+text static HTML.
pub fn render_constellation_html(view: &ConstellationView) -> Result<String, GamError> {
    if view.actor != ActorKind::NaturalPerson {
        return Err(GamError::HumanProtectionViolation(
            "ConstellationView requires ActorKind::NaturalPerson".into(),
        ));
    }
    let mut out = String::with_capacity(4_096);
    out.push_str("<section class=\"studio-card craft-constellation\" aria-label=\"8-Track Human Craft Constellation\">\n");
    out.push_str(&format!(
        "<header><h2>Human Craft Constellation — {}</h2>\n<p class=\"summary\">Total Craft Progress: <strong>{} pts</strong> (zero decay) · Clean Handoffs: <strong>{}</strong> · Verified Negative Findings: <strong>{}</strong> · Research Integrity Credit: <strong>{} pts</strong></p></header>\n",
        escape_html(&view.contributor_id),
        format_u128_commas(view.total_progress_pts),
        format_u128_commas(view.clean_handoff_count as u128),
        format_u128_commas(view.negative_findings_count as u128),
        format_u128_commas(view.research_integrity_credit_pts),
    ));
    out.push_str("<div class=\"track-grid\">\n");
    for card in &view.tracks {
        let status = track_status_badge(card);
        let pct_whole = bps_to_whole_pct(card.tier_progress_bps);
        let pct_label = format_bps_pct(card.tier_progress_bps);
        let bps_tip = format_bps_tooltip(card.tier_progress_bps);
        out.push_str(&format!(
            "<article class=\"studio-card track-card\" data-track=\"{}\">\n",
            escape_html(&card.curie)
        ));
        out.push_str(&format!(
            "<h3>{}</h3>\n<p class=\"track-focus\">{}</p>\n",
            escape_html(&card.display_name),
            escape_html(&card.craft_focus)
        ));
        out.push_str(&format!(
            "<p><span class=\"badge {}\">[{} {}]</span> <span class=\"badge {}\">{}</span></p>\n",
            escape_html(status.css_class()),
            escape_html(&card.tier_shape),
            escape_html(&card.tier_label),
            escape_html(status.css_class()),
            escape_html(&status.bracketed()),
        ));
        out.push_str(&format!(
            "<p>Craft Progress: <strong>{} pts</strong> · Verified Objectives: <strong>{}</strong></p>\n",
            format_u128_commas(card.progress_pts),
            format_u128_commas(card.verified_objectives as u128),
        ));
        out.push_str(&format!(
            "<div class=\"progress-track\" role=\"progressbar\" aria-label=\"{} progress\" aria-valuemin=\"0\" aria-valuemax=\"100\" aria-valuenow=\"{pct_whole}\" title=\"{bps_tip}\"><div class=\"progress-fill\" style=\"width:{pct_whole}%\"></div></div>\n",
            escape_html(&card.display_name),
        ));
        out.push_str(&format!(
            "<p class=\"progress-caption\">{} toward {} ({bps_tip})</p>\n",
            escape_html(&pct_label),
            escape_html(card.next_tier_label.as_deref().unwrap_or("ZERO-DECAY MASTERY")),
        ));
        if !card.onboarding_pips.is_empty() {
            out.push_str("<ul class=\"onboarding-pips\" aria-label=\"Onboarding milestones\">\n");
            for pip in &card.onboarding_pips {
                let marker = if pip.reached { "✓" } else { "○" };
                let state = if pip.reached { "REACHED" } else { "UPCOMING" };
                out.push_str(&format!(
                    "<li>[{marker} {state}] {} ({} pts)</li>\n",
                    escape_html(&pip.label),
                    format_u128_commas(pip.target_pts),
                ));
            }
            out.push_str("</ul>\n");
        }
        out.push_str(&format!(
            "<p class=\"coaching-hint\">{}</p>\n</article>\n",
            escape_html(&card.coaching_hint),
        ));
    }
    out.push_str("</div>\n</section>");
    Ok(out)
}
