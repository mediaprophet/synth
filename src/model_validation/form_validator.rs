// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::plenum_readiness::evaluate_plenum_six_layer_readiness;
use super::radial_topology::verify_topological_and_radial_invariants;
use super::shex_n3_shacl::verify_shex_shapemap_and_cyclic_topology;
use super::types::{
    required_fields_for_subject_class, ComputationalParameterField, KinematicLodTier,
    RadialLayerSample, ShExNodeSample, FORM_VALIDATION_SCHEMA,
};
use qualia_core_db::container_10d::{
    decode_container_manifold_identity, header::Container10dHeader,
    integrity::verify_whole_file_crc32c, TypedFieldRecord, FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE,
    FIELD_KIND_MULTISCALE_STRATA, FIELD_KIND_SYMBOLIC_RDF_CBOR_LD,
};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

/// REQ-8.1 & REQ-8.2: Validate an asset's computational model form and optional `.10d` file.
pub fn validate_computational_model_form(args: Value) -> Result<Value, String> {
    let subject_class = args
        .get("subject_class")
        .and_then(Value::as_str)
        .unwrap_or("VascularPlant");
    let required = required_fields_for_subject_class(subject_class);

    let provided_fields: Vec<ComputationalParameterField> = args
        .get("fields")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();

    let mut measured_or_described = 0usize;
    let mut derived_or_bracketed = 0usize;
    let mut model_assumption = 0usize;
    let mut artistic_choice = 0usize;
    let mut unknown_gaps = 0usize;
    let mut reference_sources_bound = 0usize;
    let mut violations = Vec::new();

    for f in &provided_fields {
        reference_sources_bound += f.references.len();
        match f.claim_basis.as_str() {
            "Measured" | "Described" => {
                measured_or_described += 1;
                if f.references.is_empty() {
                    violations.push(format!(
                        "Field `{}` claims basis `{}` but binds 0 reference_resources",
                        f.name, f.claim_basis
                    ));
                }
            }
            "Derived" | "StatisticallyCalibrated" | "PhylogeneticallyBracketed" => {
                derived_or_bracketed += 1;
            }
            "ModelAssumption" => model_assumption += 1,
            "ArtisticChoice" => artistic_choice += 1,
            _ => unknown_gaps += 1,
        }
        if let Some(num) = f.value.as_f64() {
            if !num.is_finite()
                || (f.name.ends_with("_m") && num <= 0.0)
                || (f.name.ends_with("_kg") && num <= 0.0)
            {
                violations.push(format!(
                    "Field `{}` has out-of-range QUDT numeric value: {num}",
                    f.name
                ));
            }
        }
    }

    let mut missing_required = Vec::new();
    for &req_name in required {
        if !provided_fields.iter().any(|f| f.name == req_name) {
            missing_required.push(req_name);
        }
    }
    let populated_required = required.len().saturating_sub(missing_required.len());

    let radial_samples: Vec<RadialLayerSample> = args
        .get("topological_layers")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let topological_report =
        verify_topological_and_radial_invariants(&radial_samples, &mut violations);

    let shex_nodes: Vec<ShExNodeSample> = args
        .get("shex_nodes")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let shex_report = verify_shex_shapemap_and_cyclic_topology(&shex_nodes, &mut violations);

    // Optional SHACL Turtle + N3/Turtle data validation via QualiaDB's native SHACL + modality extensions compiler
    let mut shacl_extension_validation = Value::Null;
    if let (Some(data_ttl), Some(shapes_ttl)) = (
        args.get("data_ttl").and_then(Value::as_str),
        args.get("shapes_ttl").and_then(Value::as_str),
    ) {
        match qualia_core_db::modalities::logic::shacl::validate_turtle_shapes(data_ttl, shapes_ttl)
        {
            Ok(report) => {
                if !report.conforms {
                    for res in &report.results {
                        violations.push(format!(
                            "SHACL violation on `{}` ({:?}): {}",
                            res.focus_node,
                            res.result_path,
                            res.message.as_deref().unwrap_or("constraint failed")
                        ));
                    }
                }
                shacl_extension_validation = serde_json::to_value(&report)
                    .unwrap_or_else(|_| json!({"conforms": report.conforms}));
            }
            Err(e) => {
                violations.push(format!("SHACL Turtle compilation failed: {e}"));
                shacl_extension_validation = json!({"conforms": false, "error": e});
            }
        }
    }

    // If an asset_10d_path is supplied, also inspect its sections, MSTR L0..L6, HOLO, and KLOD readiness
    let mut container_inspection = Value::Null;
    if let Some(p_str) = args.get("asset_10d_path").and_then(Value::as_str) {
        let path = Path::new(p_str);
        if path.is_file() {
            if let Ok(mut bytes) = fs::read(path) {
                let crc_ok = verify_whole_file_crc32c(&mut bytes).is_ok();
                if let Ok(hdr) = Container10dHeader::parse(&bytes) {
                    let mut scratch = [TypedFieldRecord::default(); 32];
                    let mut fields = [TypedFieldRecord::default(); 32];
                    let mid2_info = decode_container_manifold_identity(
                        &bytes,
                        &hdr,
                        &[],
                        &mut scratch,
                        &mut fields,
                    )
                    .ok();
                    let (has_holo, has_mstr, has_cbld) = if let Some((_, fcount)) = mid2_info {
                        (
                            fields[..fcount]
                                .iter()
                                .any(|f| f.kind == FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE),
                            fields[..fcount]
                                .iter()
                                .any(|f| f.kind == FIELD_KIND_MULTISCALE_STRATA),
                            fields[..fcount]
                                .iter()
                                .any(|f| f.kind == FIELD_KIND_SYMBOLIC_RDF_CBOR_LD),
                        )
                    } else {
                        (false, false, false)
                    };
                    container_inspection = json!({
                        "path": p_str,
                        "crc32c_valid": crc_ok,
                        "version": hdr.version,
                        "has_holographic_phase_space_0x0306": has_holo,
                        "has_multiscale_strata_0x0304": has_mstr,
                        "has_symbolic_cbor_ld_0x0305": has_cbld,
                        "klod_degradation_tiers": {
                            "KLOD0_max_joints": KinematicLodTier::KLOD0.max_active_joints(),
                            "KLOD1_max_joints": KinematicLodTier::KLOD1.max_active_joints(),
                            "KLOD2_max_joints": KinematicLodTier::KLOD2.max_active_joints(),
                            "KLOD3_max_joints": KinematicLodTier::KLOD3.max_active_joints(),
                        }
                    });
                }
            }
        }
    }

    let plenum_readiness = args
        .get("plenum_manifest")
        .map(evaluate_plenum_six_layer_readiness);
    let plenum_blocked = plenum_readiness
        .as_ref()
        .and_then(|r| r.get("promotion_gate"))
        .and_then(Value::as_str)
        == Some("BLOCKED");

    let status = if missing_required.is_empty() && violations.is_empty() && !plenum_blocked {
        "pass"
    } else {
        "fail"
    };

    Ok(json!({
        "schema": FORM_VALIDATION_SCHEMA,
        "subject_class": subject_class,
        "status": status,
        "populated_required": populated_required,
        "total_required": required.len(),
        "missing_required_fields": missing_required,
        "classification_summary": {
            "measured_or_described": measured_or_described,
            "derived_or_bracketed": derived_or_bracketed,
            "model_assumption": model_assumption,
            "artistic_choice": artistic_choice,
            "unknown_gaps": unknown_gaps + missing_required.len()
        },
        "reference_sources_bound": reference_sources_bound,
        "qudt_and_citation_violations": violations,
        "topological_and_radial_invariants": topological_report,
        "shex_shapemap_and_cyclic_topology": shex_report,
        "shacl_extension_validation": shacl_extension_validation,
        "container_10d_inspection": container_inspection,
        "plenum_six_layer_readiness": plenum_readiness
    }))
}
