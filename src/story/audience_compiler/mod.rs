// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Webizen AI Synth Volume I: Full Audience-Adaptive Rhetoric Engine (`FR-AUD-01..06`).
//!
//! Compiles a single verified `CausalConceptDagDocument` into audience-adapted editions across
//! the 5 canonical presets (`EarlyChildhood`, `CitizenExplainer`, `PractitionerTechnician`,
//! `ExecutiveBrief`, `TraumaSafe`) and custom BCP-47 locales (`en-AU`, `ar`, `ja`, `es`,
//! `aus-Indigenous`, etc.), preserving mandatory causal edges (`FR-AUD-01`), generating explicit
//! `AnalogyMapping` peel-back provenance (`FR-AUD-02`), compiling quantitative QUDT claims into
//! `VEC-*` shader directives with Oklch WCAG-AAA (`>= 7.0:1`) contrast pairs (`FR-AUD-03`),
//! emitting synchronized W3C TTML 2, WebVTT, ducked Audio Description, and
//! `SignLanguageAvatarSlot10d` companion bundles (`FR-AUD-04`), pre-binding UN CRC / CRPD
//! `GuardianshipBinding` metadata (`FR-AUD-05`), and building deterministic multi-audience
//! variant trees (`variants/{preset_slug}/`) with zero-heap SHACL verification (`FR-AUD-06`).

mod accessibility;
mod analogy_mapper;
mod analogy_types;
mod audience_spec;
mod caption_writers;
mod engine_single;
mod engine_tree;
mod guardianship;
mod oklch_contrast;
mod profile;
mod proportionality;
mod visual_plan;

#[cfg(test)]
mod tests_gates;
#[cfg(test)]
mod tests_variants;

pub use accessibility::{
    build_accessibility_companion_bundle, flicks_to_timecode_ms, AccessibilityCompanionBundle,
    AudioDescriptionCue, AudioDescriptionTrack, SignLanguageAvatarSlot10d, SignLanguageCue,
    TimedCaptionCue,
};
pub use analogy_mapper::build_analogy_mapping;
pub use analogy_types::{
    detect_causal_polarity, preset_fidelity_loss_bound, AnalogyEdgeVerification, AnalogyMapping,
    AnalogyNodeEntry, CausalPolarity,
};
pub use audience_spec::AudienceProfileSpec;
pub use engine_single::{
    AudienceAdaptationEngine, CompiledAudienceVariant, CompiledVariantFiles,
    MultiAudienceVariantTreeReport,
};
pub use engine_tree::{adapt_multi_audience_tree, compile_multi_audience_variant_tree};
pub use guardianship::GuardianshipBinding;
pub use oklch_contrast::{
    gamut_map_oklch_to_linear_srgb, linear_srgb_to_srgb_u8, oklab_to_linear_srgb_unclamped,
    oklch_to_oklab, solve_oklch_wcag_aaa_pair, srgb_u8_to_hex, wcag_contrast_ratio_srgb_u8,
    wcag_relative_luminance_from_srgb_u8, OklchColor, OklchWcagAaaPair,
};
pub use profile::{
    audience_preset_canonical_name, audience_preset_slug, parse_audience_preset_kind,
    EpistemicRhetoricalMode, LocaleMetadata, ScriptDirection, VestibularMotionClass,
    VisualAbstractionEnvelope, AUDIENCE_COMPILER_SCHEMA, HARDING_FLASH_LIMIT_HZ,
    VEC_SHADER_BAR_COMPARISON, VEC_SHADER_CHOROPLETH_MAP, VEC_SHADER_KINETIC_CALLOUT,
    VEC_SHADER_SANKEY_FLOW, VEC_SHADER_SPARKLINE_TIMELINE, WCAG_AAA_CONTRAST_MIN,
};
pub use proportionality::select_proportional_concept_mask;
pub use visual_plan::{
    build_data_visual_encoding_plan, DataChartKind, DataVisualEncodingDirective,
    DataVisualEncodingPlan,
};
