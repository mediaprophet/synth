// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Space Physics (`B15`), gravity/vacuum regime, `VIS_ONLY` observer-standpoint
//! firewall, and multi-illuminant Spectral EMF sweep (`>= 3` SPDs) panel
//! renderer (Doc 18). Zero floats, zero JS, WCAG 1.4.1 text+shape redundant.

use super::{text_for_actor, DisclosureLevel};
use crate::space_spectral_audit::{
    evaluate_illuminant_sweep, IlluminantSample, IlluminantSpdKind, SpaceSpectralAuditVerdict,
    SpectralRadianceProofBundle, StandpointGateVerdict, MIN_ILLUMINANT_SWEEP_COUNT,
};
use crate::studio_core::format::{
    escape_html, format_bps_pct, format_bps_tooltip, format_u128_commas, short_digest, StatusBadge,
};
use crate::types::{ActorKind, GamError, GravityRegime, MAX_ORBITAL_ENERGY_DRIFT_BPS};

/// Inputs rendered inside the Space Physics & Spectral EMF panel.
#[derive(Debug, Clone)]
pub struct SpaceSpectralPanelInput<'a> {
    pub bundle: &'a SpectralRadianceProofBundle,
    pub verdict: &'a SpaceSpectralAuditVerdict,
    pub sweep_samples: &'a [IlluminantSample],
    pub declared_emissive: bool,
    pub standpoint_gate: Option<&'a StandpointGateVerdict>,
}

const fn gravity_regime_label(regime: GravityRegime) -> &'static str {
    match regime {
        GravityRegime::EarthStandardG => "EarthStandardG",
        GravityRegime::LunarLowG => "LunarLowG",
        GravityRegime::MartianLowG => "MartianLowG",
        GravityRegime::HighGPlanetary => "HighGPlanetary",
        GravityRegime::ZeroGMicrogravity => "ZeroGMicrogravity",
        GravityRegime::OrbitalKeplerianNBody => "OrbitalKeplerianNBody",
        GravityRegime::RelativisticFrame => "RelativisticFrame",
    }
}

const fn spd_label(spd: IlluminantSpdKind) -> &'static str {
    match spd {
        IlluminantSpdKind::SolarAM0_5778K => "SolarAM0_5778K",
        IlluminantSpdKind::DaylightD65 => "DaylightD65",
        IlluminantSpdKind::Tungsten2700K => "Tungsten_2700K",
        IlluminantSpdKind::NarrowBandSodium589nm => "NarrowBandSodium_589nm",
        IlluminantSpdKind::WhiteLed4000K => "WhiteLED_4000K",
        IlluminantSpdKind::MStar3100K => "MStar_3100K",
        IlluminantSpdKind::AStar9500K => "AStar_9500K",
    }
}

fn pass_badge(ok: bool, actor: ActorKind) -> String {
    if ok {
        format!("<span class=\"badge {}\">[✓ PASS]</span>", StatusBadge::Ready.css_class())
    } else if actor.is_slashable() {
        format!("<span class=\"badge {}\">[✕ FAIL]</span>", StatusBadge::Quarantined.css_class())
    } else {
        format!(
            "<span class=\"badge {}\">[▲ NEEDS ATTENTION]</span>",
            StatusBadge::NeedsAttention.css_class()
        )
    }
}

/// Render the Space Physics (`B15`) & Spectral EMF Multi-Illuminant Sweep panel
/// as zero-JS, XSS-escaped, WCAG 1.4.1 text+shape static HTML.
pub fn render_space_spectral_panel_html(
    input: &SpaceSpectralPanelInput<'_>,
    actor: ActorKind,
    disclosure: DisclosureLevel,
) -> Result<String, GamError> {
    let b = input.bundle;
    let v = input.verdict;
    let exact = disclosure == DisclosureLevel::Level2_Ledger;
    let drift_ok = b.orbital_energy_drift_bps <= MAX_ORBITAL_ENERGY_DRIFT_BPS;
    let sweep_verdict = if input.sweep_samples.is_empty() {
        None
    } else {
        Some(evaluate_illuminant_sweep(
            input.sweep_samples,
            input.declared_emissive,
        ))
    };
    let effective_sweep_count = sweep_verdict
        .as_ref()
        .map(|sv| sv.distinct_illuminant_count)
        .unwrap_or(b.illuminant_sweep_count);
    let sweep_count_ok = effective_sweep_count >= MIN_ILLUMINANT_SWEEP_COUNT;

    let pressure_desc = if b.surface_pressure_pa == 0 {
        "0 Pa (Vacuum — exterior airborne sound silenced)".to_owned()
    } else {
        format!("{} Pa", format_u128_commas(b.surface_pressure_pa as u128))
    };
    let b1_mode = if v.b1_ground_gap_waived {
        "[◆ WAIVED: Free-Fall / Non-Terrestrial Frame]"
    } else {
        "[● ENFORCED: Planetary Surface Grounding]"
    };
    let header_badge = if v.passed {
        format!("<span class=\"badge {}\">[✓ VERIFIED]</span>", StatusBadge::Ready.css_class())
    } else if actor.is_slashable() {
        format!("<span class=\"badge {}\">[✕ FAILED]</span>", StatusBadge::Quarantined.css_class())
    } else {
        format!(
            "<span class=\"badge {}\">[▲ PHYSICS CHECK NEEDED]</span>",
            StatusBadge::NeedsAttention.css_class()
        )
    };

    let mut out = String::with_capacity(4_096);
    out.push_str("<section class=\"studio-card space-spectral-panel\" aria-label=\"Space Physics and Spectral EMF Panel\">\n");
    out.push_str(&format!(
        "<header><h2>Space Physics (B15) &amp; Spectral EMF Radiance</h2>\n<p>{header_badge} · Pack: <code>B15_SpaceOrbitalGravityPhysics</code> · Artifact: <code>{}</code></p></header>\n",
        short_digest(&b.bound_artifact_sha256),
    ));

    out.push_str("<table class=\"league-table\">\n<thead><tr><th>Parameter</th><th>Value</th><th>Status</th></tr></thead>\n<tbody>\n");
    out.push_str(&format!(
        "<tr><td><code>gravity_regime</code></td><td><strong>{}</strong> ({} mm/s²)</td><td>{}</td></tr>\n",
        gravity_regime_label(b.gravity_regime),
        format_u128_commas(b.surface_gravity_mm_per_s2 as u128),
        pass_badge(b.gravity_regime_conformance_passed, actor),
    ));
    out.push_str(&format!(
        "<tr><td>B1 Ground-Gap Mode</td><td colspan=\"2\"><span class=\"badge badge-idle\">{b1_mode}</span></td></tr>\n"
    ));
    out.push_str(&format!(
        "<tr><td><code>surface_pressure_pa</code></td><td>{}</td><td>{}</td></tr>\n",
        escape_html(&pressure_desc),
        pass_badge(b.vacuum_atmosphere_lighting_consistent, actor),
    ));
    let drift_txt = if exact {
        format!(
            "{} (ceiling &lt;= {} bps)",
            format_bps_tooltip(b.orbital_energy_drift_bps),
            MAX_ORBITAL_ENERGY_DRIFT_BPS
        )
    } else {
        format!(
            "{} (ceiling &lt;= {})",
            format_bps_pct(b.orbital_energy_drift_bps),
            format_bps_pct(MAX_ORBITAL_ENERGY_DRIFT_BPS)
        )
    };
    out.push_str(&format!(
        "<tr><td><code>orbital_energy_drift_bps</code></td><td>{drift_txt}</td><td>{}</td></tr>\n",
        pass_badge(drift_ok, actor),
    ));
    out.push_str(&format!(
        "<tr><td>Spectral R(&lambda;) Bound (.emf)</td><td>Q42EMF64 reflectance</td><td>{}</td></tr>\n",
        pass_badge(b.spectral_reflectance_bound, actor),
    ));
    out.push_str(&format!(
        "<tr><td>Mueller Passivity</td><td>Non-emissive exitance &lt;= incident</td><td>{}</td></tr>\n",
        pass_badge(b.mueller_passivity_passed, actor),
    ));
    out.push_str(&format!(
        "<tr><td>Illuminant Sweep (&gt;= {MIN_ILLUMINANT_SWEEP_COUNT} SPDs)</td><td><strong>{effective_sweep_count} / {MIN_ILLUMINANT_SWEEP_COUNT}</strong> distinct SPDs</td><td>{}</td></tr>\n",
        pass_badge(sweep_count_ok && b.illuminant_chromatic_response_passed, actor),
    ));
    out.push_str("</tbody>\n</table>\n");

    if !input.sweep_samples.is_empty() {
        out.push_str("<h3>Multi-Illuminant Sweep Samples</h3>\n<table class=\"league-table\">\n<thead><tr>\
<th>Illuminant SPD</th><th>Bands</th><th>Luminance</th><th>Blue Channel</th></tr></thead>\n<tbody>\n");
        for sample in input.sweep_samples {
            out.push_str(&format!(
                "<tr><td><code>{}</code></td><td>{}</td><td title=\"{}\">{}</td><td title=\"{}\">{}</td></tr>\n",
                spd_label(sample.illuminant),
                sample.bands.len(),
                escape_html(&format_bps_tooltip(sample.measured_luminance_bps)),
                escape_html(&format_bps_pct(sample.measured_luminance_bps)),
                escape_html(&format_bps_tooltip(sample.measured_blue_channel_bps)),
                escape_html(&format_bps_pct(sample.measured_blue_channel_bps)),
            ));
        }
        out.push_str("</tbody>\n</table>\n");
        if let Some(ref sv) = sweep_verdict {
            out.push_str(&format!(
                "<p>Sweep Mueller Passivity: {} · Chromatic Response: {} · Energy-creation bands: <strong>{}</strong></p>\n",
                pass_badge(sv.mueller_passivity_passed, actor),
                pass_badge(sv.illuminant_chromatic_response_passed, actor),
                sv.energy_creation_band_count,
            ));
            if actor.is_slashable() && exact && !sv.failed_reasons.is_empty() {
                let reasons: Vec<String> = sv
                    .failed_reasons
                    .iter()
                    .map(|r| escape_html(r))
                    .collect();
                out.push_str(&format!("<p><small>Sweep findings: {}</small></p>\n", reasons.join(", ")));
            }
        }
    }

    if let Some(sg) = input.standpoint_gate {
        out.push_str(&format!(
            "<p>Observer Standpoint Gate (<code>{:?}</code> / <code>{:?}</code>): {}</p>\n",
            sg.epistemic_class,
            sg.requested_standpoint,
            pass_badge(sg.passed, actor),
        ));
    }

    if let Some(ref award) = v.eligible_award_code {
        out.push_str(&format!(
            "<p><span class=\"badge badge-ready\">[◆ RULE P8 AWARD]</span> <code>{}</code> (+{} pts)</p>\n",
            escape_html(&text_for_actor(award, actor)),
            format_u128_commas(v.eligible_award_bonus_pts),
        ));
    }

    if actor.is_slashable() && exact && !v.rules_triggered.is_empty() {
        let rules: Vec<String> = v.rules_triggered.iter().map(|r| escape_html(r)).collect();
        out.push_str(&format!(
            "<p><small>Rules triggered: {}</small></p>\n",
            rules.join(", "),
        ));
    }

    if !v.coaching_hints.is_empty() {
        out.push_str("<h3>Physics &amp; Spectral Lighting Notes</h3>\n<ul>\n");
        for hint in v.coaching_hints.iter().take(4) {
            out.push_str(&format!(
                "<li>{}</li>\n",
                escape_html(&text_for_actor(hint, actor))
            ));
        }
        out.push_str("</ul>\n");
    }

    out.push_str("</section>");
    Ok(out)
}
