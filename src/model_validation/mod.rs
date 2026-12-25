// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! 5-Regime Flexibility & `KLOD0`..`KLOD3` Graceful Degradation (`REQ-7.1`..`7.2`),
//! Asset Computational "Form Validator" (`REQ-8.1`..`8.2`),
//! Multi-Format Render & Output Verification Gate (`REQ-9.1`..`9.2`), and
//! 3D Scene & Asset Conversion Pipeline (`synth convert-3d` / MCP `synth_convert_3d`).

mod convert_3d;
mod convert_3d_epistemic;
mod convert_3d_manifest;
mod form_validator;
mod output_verify;
mod plenum_readiness;
mod radial_topology;
mod shex_n3_shacl;
mod types;

#[cfg(test)]
mod tests;

pub use convert_3d::{convert_3d_scene_or_asset_cli_or_mcp, convert_3d_with_provenance};
pub use convert_3d_epistemic::Convert3dProvenanceOverrides;
pub use form_validator::validate_computational_model_form;
pub use output_verify::verify_multi_format_outputs;
pub use plenum_readiness::evaluate_plenum_six_layer_readiness;
pub use radial_topology::verify_topological_and_radial_invariants;
pub use shex_n3_shacl::verify_shex_shapemap_and_cyclic_topology;
pub use types::{
    required_fields_for_subject_class, ComputationalParameterField, KinematicLodTier,
    RadialLayerSample, ReferenceBinding, ShExNodeSample, FORM_VALIDATION_SCHEMA,
    OUTPUT_VERIFICATION_SCHEMA, PLENUM_ASSET_SCHEMA_V2,
};
