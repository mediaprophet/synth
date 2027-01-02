// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Cross-Domain Rubric panel (6 Meta-Dimensions & 11 profiles), Synth Toolkit
//! Discovery / Capability Mastery panel (11 archetypes, `L0`–`L4`), and `.q42`
//! Evidence Grounding panel (`E1`–`E5` + `FictionalWorldCanon`, Docs 14, 15, 17).

use super::{text_for_actor, DisclosureLevel};
use crate::capability_audit::{CapabilityUtilizationReport, TaskArchetype};
use crate::evidence_grounding::EvidenceGroundingEvaluation;
use crate::studio_core::format::{
    bps_to_whole_pct, escape_html, format_bps_pct, format_bps_tooltip, format_u128_commas,
    short_digest, StatusBadge,
};
use crate::types::{ActorKind, EvidenceProfileKind, MetaDimensionId, WorkProfileId};
use crate::work_rubrics::{
    default_profile, HybridWorkRubricEvaluation, ALL_META_DIMENSIONS, ALL_WORK_PROFILES,
};

const fn meta_dim_label(dim: MetaDimensionId) -> &'static str {
    match dim {
        MetaDimensionId::StructuralIntegrity => "Structural Integrity",
        MetaDimensionId::FidelityAndAccuracy => "Fidelity & Accuracy",
        MetaDimensionId::OriginalityVsSynthesis => "Originality vs. Synthesis",
        MetaDimensionId::ProvenanceAndAttribution => "Provenance & Attribution",
        MetaDimensionId::UsabilityAndInteroperability => "Usability & Interop",
        MetaDimensionId::EthicsAndRightsCompliance => "Ethics & Rights Compliance",
    }
}

const fn work_profile_label(id: WorkProfileId) -> &'static str {
    match id {
        WorkProfileId::LiteraryBook => "Literary Book",
        WorkProfileId::MonographNonFiction => "Monograph (Non-Fiction)",
        WorkProfileId::VisualFineArt => "Visual Fine Art",
        WorkProfileId::Spatial3DModel => "Spatial 3D Model",
        WorkProfileId::EncyclopediaReference => "Encyclopedia / Reference",
        WorkProfileId::ScientificPaper => "Scientific Paper",
        WorkProfileId::InteractiveQapSoftware => "Interactive QAP Software",
        WorkProfileId::MusicalSpatialAudioWork => "Musical / Spatial Audio",
        WorkProfileId::FilmAnimationChronicle => "Film / Animation Chronicle",
        WorkProfileId::DatasetOntologyCorpus => "Dataset / Ontology Corpus",
        WorkProfileId::EngineeringCadDfmSimulation => "Engineering CAD / DFM Sim",
    }
}

const fn evidence_profile_tag(kind: EvidenceProfileKind) -> (&'static str, &'static str) {
    match kind {
        EvidenceProfileKind::SpeciesTaxon => ("E1", "Species / Taxon"),
        EvidenceProfileKind::EarthTerrainGis => ("E2", "Earth Terrain / GIS"),
        EvidenceProfileKind::HistoricalRepresentation => ("E3", "Historical Representation"),
        EvidenceProfileKind::EngineeredReference => ("E4", "Engineered Reference"),
        EvidenceProfileKind::SpaceAstrophysical => ("E5", "Space / Astrophysical"),
        EvidenceProfileKind::FictionalWorldCanon => ("FIC", "Fictional World Canon"),
    }
}

/// Render the Cross-Domain Work Assessment Rubric panel covering all
/// 6 Meta-Dimensions and cataloging all 11 canonical work profiles (Doc 14).
pub fn render_rubric_panel_html(
    eval: &HybridWorkRubricEvaluation,
    actor: ActorKind,
    disclosure: DisclosureLevel,
) -> String {
    let exact = disclosure == DisclosureLevel::Level2_Ledger;
    let ethics_badge = if eval.ethics_hard_floor_passed {
        format!("<span class=\"badge {}\">[✓ ETHICS FLOOR OK]</span>", StatusBadge::Ready.css_class())
    } else if actor.is_slashable() {
        format!(
            "<span class=\"badge {}\">[✕ ETHICS FLOOR FAILED]</span>",
            StatusBadge::Quarantined.css_class()
        )
    } else {
        format!(
            "<span class=\"badge {}\">[▲ ETHICS CHECK NEEDED]</span>",
            StatusBadge::NeedsAttention.css_class()
        )
    };
    let mut out = String::with_capacity(4_096);
    out.push_str("<section class=\"studio-card rubric-panel\" aria-label=\"Cross-Domain Rubric Panel\">\n");
    out.push_str(&format!(
        "<header><h2>Cross-Domain Work Rubric</h2>\n<p>Primary: <strong>{}</strong> · Polarity: <code>{:?}</code> · Composite: <strong>{}</strong> · {ethics_badge}</p></header>\n",
        escape_html(work_profile_label(eval.primary.profile_id)),
        eval.primary.originality_polarity,
        escape_html(&if exact {
            format_bps_tooltip(eval.hybrid_composite_bps)
        } else {
            format_bps_pct(eval.hybrid_composite_bps)
        }),
    ));
    out.push_str("<h3>6 Universal Meta-Dimensions</h3>\n<table class=\"league-table\">\n<thead><tr>\
<th>Meta-Dimension</th><th>Score</th><th>Source</th><th>Progress</th></tr></thead>\n<tbody>\n");
    for dim in ALL_META_DIMENSIONS {
        let entry = eval.primary.dimension_scores.iter().find(|s| s.dimension == dim);
        let (score_bps, src_label) = match entry {
            Some(s) => (s.score_bps, format!("{:?}", s.evaluation_source)),
            None => (0, "Missing".into()),
        };
        let is_bot = dim == eval.bottleneck_dimension
            && eval.primary.profile_id == eval.bottleneck_profile;
        let bot_tag = if is_bot { " [◐ FOCUS]" } else { "" };
        let pct_whole = bps_to_whole_pct(score_bps);
        let score_txt = if exact {
            format_bps_tooltip(score_bps)
        } else {
            format_bps_pct(score_bps)
        };
        out.push_str(&format!(
            "<tr><td><strong>{}</strong>{bot_tag}</td><td title=\"{}\">{}</td><td><code>{}</code></td>\
<td><div class=\"progress-track\" role=\"progressbar\" aria-label=\"{}\" aria-valuemin=\"0\" aria-valuemax=\"100\" aria-valuenow=\"{pct_whole}\"><div class=\"progress-fill\" style=\"width:{pct_whole}%\"></div></div></td></tr>\n",
            escape_html(meta_dim_label(dim)),
            escape_html(&format_bps_tooltip(score_bps)),
            escape_html(&score_txt),
            escape_html(&src_label),
            escape_html(meta_dim_label(dim)),
        ));
    }
    out.push_str("</tbody>\n</table>\n");

    let active_ids: Vec<WorkProfileId> = eval.profile_composites.iter().map(|(id, _, _)| *id).collect();
    out.push_str("<h3>11 Canonical Work Profiles</h3>\n<div class=\"track-grid\">\n");
    for pid in ALL_WORK_PROFILES {
        let active = pid == eval.primary.profile_id || active_ids.contains(&pid);
        let marker = if active { "[✓ ACTIVE]" } else { "[○ CATALOG]" };
        let css = if active {
            StatusBadge::Ready.css_class()
        } else {
            StatusBadge::NotStarted.css_class()
        };
        let def = default_profile(pid);
        let comp_note = eval
            .profile_composites
            .iter()
            .find(|(id, _, _)| *id == pid)
            .map(|(_, w, c)| format!(" · Weight {} · Score {}", format_bps_pct(*w), format_bps_pct(*c)))
            .unwrap_or_default();
        out.push_str(&format!(
            "<article class=\"studio-card profile-chip\" data-profile=\"{pid:?}\">\
<p><span class=\"badge {css}\">{marker}</span> <strong>{}</strong></p>\
<p><small>{:?}{}</small></p></article>\n",
            escape_html(work_profile_label(pid)),
            def.originality_polarity,
            escape_html(&comp_note),
        ));
    }
    out.push_str("</div>\n</section>");
    out
}

/// Render the Synth Toolkit Discovery / Capability Mastery panel covering all
/// 5 axes, `L0`–`L4` ratings, and the 11-archetype index (Doc 15).
pub fn render_capability_panel_html(
    report: &CapabilityUtilizationReport,
    actor: ActorKind,
    disclosure: DisclosureLevel,
) -> String {
    let exact = disclosure == DisclosureLevel::Level2_Ledger;
    let grade_badge = report.capability_mastery_grade.badge_label_for(actor);
    let heading = if actor.is_slashable() {
        "Synth Capability Utilization Audit"
    } else {
        "Synth Toolkit Discovery &amp; Mastery"
    };
    let mut out = String::with_capacity(4_096);
    out.push_str("<section class=\"studio-card capability-panel\" aria-label=\"Capability Mastery Panel\">\n");
    out.push_str(&format!(
        "<header><h2>{heading}</h2>\n<p>Archetype: <code>{}</code> · <span class=\"badge badge-progress\">{}</span> · Composite: <strong>{}</strong></p></header>\n",
        escape_html(report.archetype.profile_slug()),
        escape_html(grade_badge),
        escape_html(&if exact {
            format_bps_tooltip(report.capability_utilization_composite_bps)
        } else {
            format_bps_pct(report.capability_utilization_composite_bps)
        }),
    ));
    let axes = [
        ("Discovery Discipline", report.discovery_discipline_bps),
        ("Required Coverage", report.required_coverage_bps),
        ("Expected Breadth", report.expected_breadth_bps),
        ("Invocation Quality (+Optional Uplift)", report.invocation_quality_bps),
        ("Tool Precision", report.tool_precision_bps),
    ];
    out.push_str("<table class=\"league-table\">\n<thead><tr><th>Axis</th><th>Score</th></tr></thead>\n<tbody>\n");
    for (name, val) in axes {
        let display = if exact { format_bps_tooltip(val) } else { format_bps_pct(val) };
        out.push_str(&format!(
            "<tr><td>{}</td><td title=\"{}\">{}</td></tr>\n",
            escape_html(name),
            escape_html(&format_bps_tooltip(val)),
            escape_html(&display),
        ));
    }
    out.push_str(&format!(
        "<tr><td>Optional Mastery Uplift (non-diluting)</td><td>+{}</td></tr>\n</tbody>\n</table>\n",
        escape_html(&format_bps_pct(report.optional_mastery_uplift_bps)),
    ));

    if disclosure != DisclosureLevel::Level0_Intent && !report.tool_ratings.is_empty() {
        out.push_str("<h3>Per-Tool Proficiency Ratings (L0–L4)</h3>\n<table class=\"league-table\">\n<thead><tr>\
<th>Tool / Morphism</th><th>Tier</th><th>Level</th><th>Score</th></tr></thead>\n<tbody>\n");
        for r in &report.tool_ratings {
            let level_label = if !actor.is_slashable()
                && format!("{:?}", r.tool_proficiency_level).contains("Bypass")
            {
                "L1_NeedsGuidance".to_owned()
            } else {
                format!("{:?}", r.tool_proficiency_level)
            };
            out.push_str(&format!(
                "<tr><td><code>{}</code></td><td>{:?}</td><td><code>{}</code></td><td>{}</td></tr>\n",
                escape_html(&text_for_actor(&r.tool_or_morphism_id, actor)),
                r.obligation_tier,
                escape_html(&text_for_actor(&level_label, actor)),
                escape_html(&if exact {
                    format_bps_tooltip(r.tool_proficiency_score_bps)
                } else {
                    format_bps_pct(r.tool_proficiency_score_bps)
                }),
            ));
        }
        out.push_str("</tbody>\n</table>\n");
    }

    if actor.is_slashable() && exact {
        out.push_str(&format!(
            "<p><small>Forbidden bypasses: {} · Dead-code calls: {} · Missing-tool claims: {} · Recommended slash: {} pts</small></p>\n",
            report.forbidden_tool_bypass_count,
            report.dead_code_morphism_invocations,
            report.unverified_missing_tool_claim,
            format_u128_commas(report.rule_evaluation.recommended_slash_pts),
        ));
    }

    if !report.rule_evaluation.human_coaching_tips.is_empty() {
        out.push_str("<h3>Toolkit Tips</h3>\n<ul>\n");
        for tip in report.rule_evaluation.human_coaching_tips.iter().take(3) {
            out.push_str(&format!(
                "<li>{}</li>\n",
                escape_html(&text_for_actor(tip, actor))
            ));
        }
        out.push_str("</ul>\n");
    }

    if disclosure != DisclosureLevel::Level0_Intent {
        out.push_str("<h3>11 Task Archetypes</h3>\n<p>");
        let chips: Vec<String> = TaskArchetype::ALL
            .into_iter()
            .map(|a| {
                let active = a == report.archetype;
                let (m, css) = if active { ("✓", "badge-ready") } else { ("○", "badge-idle") };
                format!(
                    "<span class=\"badge {css}\">[{m} {}]</span>",
                    escape_html(a.profile_slug())
                )
            })
            .collect();
        out.push_str(&chips.join(" "));
        out.push_str("</p>\n");
    }
    out.push_str("</section>");
    out
}

/// Render the `.q42` Evidence Grounding panel (`E1`–`E5` + `FictionalWorldCanon`,
/// Doc 17) with strict human-view non-punitive scrubbing.
pub fn render_evidence_panel_html(
    eval: &EvidenceGroundingEvaluation,
    actor: ActorKind,
    disclosure: DisclosureLevel,
) -> String {
    let r = &eval.report;
    let exact = disclosure == DisclosureLevel::Level2_Ledger;
    let (code, kind_label) = evidence_profile_tag(r.evidence_profile_kind);
    let status = if eval.passed {
        format!("<span class=\"badge {}\">[✓ FAITHFUL]</span>", StatusBadge::Ready.css_class())
    } else if actor.is_slashable() {
        format!(
            "<span class=\"badge {}\">[✕ EVIDENCE NEGLECT]</span>",
            StatusBadge::Quarantined.css_class()
        )
    } else {
        format!(
            "<span class=\"badge {}\">[▲ FACT-CHECK SUGGESTED]</span>",
            StatusBadge::NeedsAttention.css_class()
        )
    };
    let mut out = String::with_capacity(3_584);
    out.push_str("<section class=\"studio-card evidence-panel\" aria-label=\"Evidence Grounding Panel\">\n");
    out.push_str(&format!(
        "<header><h2>.q42 Evidence Grounding ({code} — {})</h2>\n<p>{status} · Composite: <strong>{}</strong> · Vault: <code>{}</code></p></header>\n",
        escape_html(kind_label),
        escape_html(&if exact {
            format_bps_tooltip(r.evidence_utilization_composite_bps)
        } else {
            format_bps_pct(r.evidence_utilization_composite_bps)
        }),
        short_digest(&r.bound_evidence_q42_sha256),
    ));
    if eval.fictional_world_exempt_applied || r.is_fictional_world {
        out.push_str("<p><span class=\"badge badge-progress\">[◆ FICTIONAL WORLD CANON]</span> Internal lore self-consistency applied.</p>\n");
    }
    let axes = [
        ("Collection Completeness (25%)", r.evidence_collection_completeness_bps),
        ("Downstream Consumption (30%)", r.evidence_constraint_consumption_bps),
        ("Output Conformance (35%)", r.evidence_output_conformance_bps),
        ("Source Diversity (10%)", r.evidence_source_diversity_bps),
    ];
    out.push_str("<table class=\"league-table\">\n<thead><tr><th>Axis</th><th>Score</th></tr></thead>\n<tbody>\n");
    for (name, val) in axes {
        out.push_str(&format!(
            "<tr><td>{}</td><td title=\"{}\">{}</td></tr>\n",
            escape_html(name),
            escape_html(&format_bps_tooltip(val)),
            escape_html(&if exact { format_bps_tooltip(val) } else { format_bps_pct(val) }),
        ));
    }
    out.push_str("</tbody>\n</table>\n");
    out.push_str(&format!(
        "<p>Bindings: <strong>{} queried / {} conformed / {} total</strong> · Non-native species: <strong>{}</strong> · Anachronisms: <strong>{}</strong> · Belnap contradictions: <strong>{}</strong></p>\n",
        r.binding_assertions_queried,
        r.binding_assertions_conformed,
        r.binding_assertions_total,
        r.non_native_species_violation_count,
        r.anachronism_violation_count,
        r.belnap_both_contradictions,
    ));
    if let (Some(rmse), Some(water)) = (r.dem_elevation_rmse_mm, r.watercourse_alignment_bps) {
        out.push_str(&format!(
            "<p>GIS DEM RMSE: <strong>{} mm</strong> · Watercourse alignment: <strong>{}</strong></p>\n",
            format_u128_commas(rmse as u128),
            escape_html(&format_bps_pct(water)),
        ));
    }
    if let Some(ref op) = r.josang_opinion {
        out.push_str(&format!(
            "<p><small>Jøsang opinion (bps): b={} d={} u={} a={}</small></p>\n",
            op.belief_bps, op.disbelief_bps, op.uncertainty_bps, op.base_rate_bps,
        ));
    }
    if let Some(ref award) = eval.eligible_award_code {
        out.push_str(&format!(
            "<p><span class=\"badge badge-ready\">[✴ RULE P7 AWARD]</span> <code>{}</code> (+{} pts)</p>\n",
            escape_html(&text_for_actor(award, actor)),
            format_u128_commas(eval.award_bonus_points),
        ));
    }
    if actor.is_slashable() && exact && !eval.triggered_rules.is_empty() {
        let rules: Vec<String> = eval.triggered_rules.iter().map(|s| escape_html(s)).collect();
        out.push_str(&format!(
            "<p><small>Triggered rules: {} · Slash: {} pts</small></p>\n",
            rules.join(", "),
            format_u128_commas(eval.slash_points),
        ));
    }
    if !eval.coaching_hints.is_empty() {
        out.push_str("<h3>Evidence Notes</h3>\n<ul>\n");
        for hint in eval.coaching_hints.iter().take(4) {
            out.push_str(&format!(
                "<li>{}</li>\n",
                escape_html(&text_for_actor(hint, actor))
            ));
        }
        out.push_str("</ul>\n");
    }
    out.push_str("</section>");
    out
}
