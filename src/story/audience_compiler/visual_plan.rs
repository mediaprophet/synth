// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::story_bible::{AudiencePresetKind, MAX_CONCEPT_DAG_NODES};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use super::analogy_types::extract_numeric_literals;
use super::audience_spec::AudienceProfileSpec;
use super::oklch_contrast::{build_preset_contrast_pair, OklchWcagAaaPair};
use super::profile::{
    VEC_SHADER_BAR_COMPARISON, VEC_SHADER_CHOROPLETH_MAP, VEC_SHADER_KINETIC_CALLOUT,
    VEC_SHADER_SANKEY_FLOW, VEC_SHADER_SPARKLINE_TIMELINE, WCAG_AAA_CONTRAST_MIN,
};
use crate::story::ingest_and_audience::{CausalConceptDagDocument, IngestedClaimRecord};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataChartKind {
    SankeyFlow,
    ChoroplethMap,
    SparklineTimeline,
    BarComparison,
}

impl DataChartKind {
    pub const fn vec_shader_id(self) -> &'static str {
        match self {
            Self::BarComparison => VEC_SHADER_BAR_COMPARISON,
            Self::SankeyFlow => VEC_SHADER_SANKEY_FLOW,
            Self::ChoroplethMap => VEC_SHADER_CHOROPLETH_MAP,
            Self::SparklineTimeline => VEC_SHADER_SPARKLINE_TIMELINE,
        }
    }

    pub const fn kernel_slug(self) -> &'static str {
        match self {
            Self::SankeyFlow => "sankey_flow",
            Self::ChoroplethMap => "choropleth_map",
            Self::SparklineTimeline => "sparkline_timeline",
            Self::BarComparison => "bar_comparison",
        }
    }

    pub const fn etalon_shader_symbol(self) -> &'static str {
        match self {
            Self::SankeyFlow => "etalon.vec.sankey_alluvial_cubic_ribbon",
            Self::ChoroplethMap => "etalon.vec.choropleth_cartographic_plate",
            Self::SparklineTimeline => "etalon.vec.sparkline_temporal_ribbon",
            Self::BarComparison => "etalon.vec.bar_comparison_proportional_glyph",
        }
    }

    pub const fn hypermedia_morphism_id(self) -> &'static str {
        match self {
            Self::SankeyFlow => "hypermedia.discourse.render_hierarchical_flow_and_network_diagram",
            Self::ChoroplethMap => "hypermedia.discourse.render_thematic_cartographic_map_sheet",
            Self::SparklineTimeline => "hypermedia.discourse.render_statistical_and_scientific_plot",
            Self::BarComparison => "hypermedia.discourse.render_statistical_and_scientific_plot",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DataVisualEncodingDirective {
    pub claim_id: String,
    pub chart_kind: DataChartKind,
    pub vec_shader_id: String,
    pub vec_kernel_name: String,
    pub etalon_shader_symbol: String,
    pub hypermedia_morphism_id: String,
    pub supporting_callout_shader: String,
    pub qudt_unit_iri: String,
    pub extracted_values: Vec<f64>,
    pub branch_tag: Option<String>,
    pub show_uncertainty_ribbon: bool,
    pub show_qudt_annotations: bool,
    pub physicalized_3d_stage_card: bool,
    pub oklch_contrast_pair: OklchWcagAaaPair,
    pub source_claim_blake3: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DataVisualEncodingPlan {
    pub schema: String,
    pub preset_slug: String,
    pub locale_bcp47: String,
    pub directive_count: usize,
    pub all_contrast_pairs_wcag_aaa: bool,
    pub min_contrast_ratio: f64,
    pub active_vec_shaders: Vec<String>,
    pub directives: Vec<DataVisualEncodingDirective>,
}

fn classify_chart_kind(claim: &IngestedClaimRecord, preset: AudiencePresetKind) -> DataChartKind {
    let lower = claim.statement.to_ascii_lowercase();
    let unit_lower = claim
        .qudt_unit_iri
        .as_deref()
        .unwrap_or("")
        .to_ascii_lowercase();

    let is_flow = lower.contains("flow")
        || lower.contains("budget")
        || lower.contains("allocation")
        || lower.contains("discharge")
        || lower.contains("transfer")
        || lower.contains("flux")
        || lower.contains("inflow")
        || unit_lower.contains("per-sec")
        || unit_lower.contains("watt")
        || unit_lower.contains("joule");
    let is_spatial = lower.contains("catchment")
        || lower.contains("basin")
        || lower.contains("region")
        || lower.contains("zone")
        || lower.contains("corridor")
        || lower.contains("hectare")
        || lower.contains("map")
        || lower.contains("spatial")
        || unit_lower.contains("ha")
        || unit_lower.contains("m2")
        || unit_lower.contains("km2");
    let is_timeline = lower.contains("timeline")
        || lower.contains("trend")
        || lower.contains("series")
        || lower.contains("seasonal")
        || lower.contains("annual")
        || lower.contains("monthly")
        || lower.contains("over time")
        || lower.contains("century")
        || lower.contains("decade");

    if preset == AudiencePresetKind::EarlyChildhood && !is_flow {
        DataChartKind::BarComparison
    } else if is_flow {
        DataChartKind::SankeyFlow
    } else if is_spatial {
        DataChartKind::ChoroplethMap
    } else if is_timeline {
        DataChartKind::SparklineTimeline
    } else {
        DataChartKind::BarComparison
    }
}

pub fn build_data_visual_encoding_plan(
    dag: &CausalConceptDagDocument,
    retained_mask: u64,
    profile: &AudienceProfileSpec,
) -> Result<DataVisualEncodingPlan, String> {
    let mut directives = Vec::new();
    let mut active_shaders = BTreeSet::new();
    let mut min_cr = f64::INFINITY;

    let mut series_idx = 0usize;
    for (idx, claim) in dag.claims.iter().take(MAX_CONCEPT_DAG_NODES).enumerate() {
        if ((retained_mask >> idx) & 1) == 0 {
            continue;
        }
        if !claim.quantitative_claim && claim.qudt_unit_iri.is_none() {
            continue;
        }
        let chart_kind = classify_chart_kind(claim, profile.preset);
        let contrast = build_preset_contrast_pair(
            profile.preset,
            &format!("{}_{}", chart_kind.kernel_slug(), claim.id),
            series_idx,
        )?;
        series_idx += 1;
        min_cr = min_cr
            .min(contrast.contrast_ratio)
            .min(contrast.accent_contrast_ratio);

        let vec_id = chart_kind.vec_shader_id().to_string();
        active_shaders.insert(vec_id.clone());
        active_shaders.insert(VEC_SHADER_KINETIC_CALLOUT.to_string());

        let extracted_values = extract_numeric_literals(&claim.statement);
        let claim_digest = blake3::hash(
            format!(
                "{}|{}|{}",
                claim.id,
                claim.statement,
                claim.qudt_unit_iri.as_deref().unwrap_or("")
            )
            .as_bytes(),
        )
        .to_hex()
        .to_string();

        directives.push(DataVisualEncodingDirective {
            claim_id: claim.id.clone(),
            chart_kind,
            vec_shader_id: vec_id,
            vec_kernel_name: chart_kind.kernel_slug().to_string(),
            etalon_shader_symbol: chart_kind.etalon_shader_symbol().to_string(),
            hypermedia_morphism_id: chart_kind.hypermedia_morphism_id().to_string(),
            supporting_callout_shader: VEC_SHADER_KINETIC_CALLOUT.to_string(),
            qudt_unit_iri: claim
                .qudt_unit_iri
                .clone()
                .unwrap_or_else(|| "http://qudt.org/vocab/unit/UNITLESS".to_string()),
            extracted_values,
            branch_tag: claim.branch.clone(),
            show_uncertainty_ribbon: matches!(
                profile.preset,
                AudiencePresetKind::PractitionerTechnician | AudiencePresetKind::ExecutiveBrief
            ),
            show_qudt_annotations: profile.preset != AudiencePresetKind::EarlyChildhood,
            physicalized_3d_stage_card: matches!(
                profile.preset,
                AudiencePresetKind::EarlyChildhood | AudiencePresetKind::CitizenExplainer
            ),
            oklch_contrast_pair: contrast,
            source_claim_blake3: claim_digest,
        });
    }

    if directives.is_empty() {
        min_cr = build_preset_contrast_pair(profile.preset, "baseline_caption_check", 0)?.contrast_ratio;
    }

    let all_aaa = directives.iter().all(|d| {
        d.oklch_contrast_pair.wcag_aaa_verified
            && d.oklch_contrast_pair.contrast_ratio >= WCAG_AAA_CONTRAST_MIN
            && d.oklch_contrast_pair.accent_contrast_ratio >= WCAG_AAA_CONTRAST_MIN
    });

    Ok(DataVisualEncodingPlan {
        schema: "synth.story-data-visual-encoding-plan/v1".to_string(),
        preset_slug: profile.preset_slug.clone(),
        locale_bcp47: profile.locale.bcp47_tag.clone(),
        directive_count: directives.len(),
        all_contrast_pairs_wcag_aaa: all_aaa,
        min_contrast_ratio: min_cr,
        active_vec_shaders: active_shaders.into_iter().collect(),
        directives,
    })
}
