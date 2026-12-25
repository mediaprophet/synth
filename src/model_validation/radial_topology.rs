// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::shex_n3_shacl::{
    has_verified_invasion_authorization, has_verified_pathology_provenance,
};
use super::types::RadialLayerSample;
use serde_json::{json, Value};

/// Evaluate the 5-Layer Anatomical & Natural-World Topological Invariants + 4-Regime Pathological Mechanics:
/// 1. Cavity SDF negative-distance containment (`phi_cavity <= -epsilon`) & compliant visceral suspension tethers,
/// 2. Intrinsic radial tissue depth ordering (`d in [0, 1]`, no muscle-over-skin or xylem-over-bark inversion, with SHACL Exception Guard for DOID/HP-authorized invasive lesions),
/// 3. Barycentric UV enthesis / branch-collar zero-detachment lock (`||p_end - p_uv|| <= 1e-4`), `>= 2` distinct enthesis bindings, and polyaxial retinacular pulleys,
/// 4. Incompressible soft-tissue / turgor volume preservation (`det(F) in [0.85, 1.15]`) & epiphyseal longitudinal growth `s in [0, 1]`,
/// 5. Dynamic Pathological Regimes (Adipose hypertrophy/hyperplasia with `retinacula cutis` septa, encapsulated cysts, dual-zone malignant tumors, and 2D manifold reaction-diffusion rashes).
pub fn verify_topological_and_radial_invariants(
    samples: &[RadialLayerSample],
    violations: &mut Vec<String>,
) -> Value {
    let mut cavity_checks = 0usize;
    let mut radial_checks = 0usize;
    let mut enthesis_checks = 0usize;
    let mut pathology_checks = 0usize;
    let mut authorized_pathology_exceptions = Vec::new();

    for s in samples {
        radial_checks += 1;
        if !(0.0..=1.0).contains(&s.d_min)
            || !(0.0..=1.0).contains(&s.d_max)
            || s.d_min > s.d_max
        {
            violations.push(format!(
                "Topological layer inversion on `{}` (`{}`): normalized radial depth [{:.3}, {:.3}] is outside [0.0, 1.0] or inverted",
                s.entity_id, s.layer_kind, s.d_min, s.d_max
            ));
        }

        // Epiphyseal longitudinal growth coordinate check (s in [0, 1])
        if let Some([s_min, s_max]) = s.diaphyseal_growth_s_range {
            if !(0.0..=1.0).contains(&s_min) || !(0.0..=1.0).contains(&s_max) || s_min > s_max {
                violations.push(format!(
                    "Epiphyseal growth parameterization violation on `{}`: diaphyseal coordinate s=[{:.3}, {:.3}] must lie in [0.0, 1.0]",
                    s.entity_id, s_min, s_max
                ));
            }
        }

        // Internal organ visceral tethering completeness check
        if s.layer_kind == "internal_organ" {
            if s.parent_cavity_id.as_deref().unwrap_or("").is_empty() {
                violations.push(format!(
                    "SHACL internal organ containment violation on `{}`: must declare `parent_cavity_id` (`fma:contained_in` an explicit Anatomical_cavity DID)",
                    s.entity_id
                ));
            }
            if s.suspended_by_id.as_deref().unwrap_or("").is_empty() {
                violations.push(format!(
                    "SHACL visceral tethering violation on `{}`: internal organ must declare `suspended_by_id` (serous/fascial suspension anchor such as pericardium, pleura, or mesentery)",
                    s.entity_id
                ));
            }
        }

        // Enthesis & retinaculum completeness check for muscles and ligaments
        if !s.enthesis_bindings.is_empty() {
            enthesis_checks += 1;
            let mut unique_targets = s.enthesis_bindings.clone();
            unique_targets.sort();
            unique_targets.dedup();
            if (s.layer_kind == "musculature" || s.layer_kind == "ligament_deep_tendon")
                && unique_targets.len() < 2
            {
                violations.push(format!(
                    "SHACL enthesis completeness violation on `{}` (`{}`): requires at least 2 distinct Bone_organ/Fascia UV surface-patch bindings, got {}",
                    s.entity_id,
                    s.layer_kind,
                    unique_targets.len()
                ));
            }
        }
        if s.crosses_polyaxial_joint == Some(true)
            && s.retinaculum_or_compartment_id
                .as_deref()
                .unwrap_or("")
                .is_empty()
        {
            violations.push(format!(
                "SHACL bowstringing guard violation on `{}`: crosses polyaxial joint without a `retinaculum_or_compartment_id` toroidal pulley / fascial compartment constraint",
                s.entity_id
            ));
        }

        let expected_band = match s.layer_kind.as_str() {
            "periosteum_capsule" => Some((0.00, 0.12)),
            "ligament_deep_tendon" => Some((0.03, 0.25)),
            "musculature" => Some((0.10, 0.80)),
            "subcutis_fascia" => Some((0.70, 0.95)),
            "dermis_epidermis" => Some((0.88, 1.00)),
            "pith_heartwood" => Some((0.00, 0.50)),
            "sapwood_xylem" => Some((0.40, 0.86)),
            "cambium_phloem" => Some((0.78, 0.95)),
            "periderm_bark_cuticle" => Some((0.88, 1.00)),
            "medullary_trama_core" => Some((0.00, 0.50)),
            "subhymenium_context" => Some((0.38, 0.80)),
            "hymenophore_lamellae_pores" => Some((0.70, 0.95)),
            "pileipellis_veil_cuticle" => Some((0.88, 1.00)),
            "hyphal_mycelium_rhizomorph" => Some((0.00, 1.00)),
            "rhizoid_medulla_holdfast" | "aerenchyma_hydrenchyma_core" => Some((0.00, 0.78)),
            "photobiont_chlorenchyma_layer" => Some((0.38, 0.92)),
            "epidermis_cortex_mucilage" => Some((0.86, 1.00)),
            _ => None,
        };
        if let Some((lo, hi)) = expected_band {
            if s.d_min < lo - 1e-3 || s.d_max > hi + 1e-3 {
                if has_verified_invasion_authorization(s) {
                    authorized_pathology_exceptions.push(json!({
                        "entity_id": s.entity_id,
                        "layer_kind": s.layer_kind,
                        "d_range": [s.d_min, s.d_max],
                        "authorized_exception": s.authorized_exception,
                        "pathology_ontology_ref": s.pathology_ontology_ref
                    }));
                } else {
                    violations.push(format!(
                        "Radial tissue shell breach on `{}` (`{}`): d=[{:.3}, {:.3}] escapes canonical band [{:.2}, {:.2}] without verified DOID/HP invasion exception (risk of muscle/ligament rendering over skin or unauthorized cyst rupture)",
                        s.entity_id, s.layer_kind, s.d_min, s.d_max, lo, hi
                    ));
                }
            }
        }
        if let Some(phi) = s.max_cavity_sdf_phi_m {
            cavity_checks += 1;
            let eps = s.cavity_clearance_eps_m.unwrap_or(0.0005).max(0.0);
            if phi > -eps {
                violations.push(format!(
                    "Cavity SDF containment failure on `{}` (parent `{}`): max(phi_cavity) = {:.5} m > -{:.5} m (viscera/organ escaping enclosing cavity)",
                    s.entity_id,
                    s.parent_cavity_id.as_deref().unwrap_or("enclosing_cavity"),
                    phi,
                    eps
                ));
            }
        }
        if let Some(drift) = s.max_enthesis_uv_drift_m {
            enthesis_checks += 1;
            if drift > 1e-4 {
                violations.push(format!(
                    "Enthesis / branch-collar UV detachment on `{}`: ||p_end - p_bone_UV|| = {:.6} m exceeds 0.1 mm tolerance across ROM/growth sweep",
                    s.entity_id, drift
                ));
            }
        }
        if let Some(det_f) = s.volume_det_f {
            if !(0.85..=1.15).contains(&det_f) {
                violations.push(format!(
                    "Volume-preserving deformation violation on `{}`: det(F) = {:.3} outside incompressible biological tissue envelope [0.85, 1.15]",
                    s.entity_id, det_f
                ));
            }
        }

        // 4-Regime Pathological & Dynamic Tissue Validation
        if let Some(regime) = s.pathology_regime.as_deref() {
            pathology_checks += 1;
            match regime {
                "adipose_hypertrophy_hyperplasia" => {
                    if s.adipose_mean_cell_volume_pl.unwrap_or(0.0) <= 0.0
                        || s.adipose_cell_density_per_mm3.unwrap_or(0.0) <= 0.0
                    {
                        violations.push(format!(
                            "Adipose depot violation on `{}`: must specify positive hypertrophic `adipose_mean_cell_volume_pl` (V_cell) and hyperplastic `adipose_cell_density_per_mm3` (rho_cell)",
                            s.entity_id
                        ));
                    }
                    if s.layer_kind == "subcutis_fascia"
                        && s.retinacula_cutis_septa_tethers.unwrap_or(0) == 0
                    {
                        violations.push(format!(
                            "Subcutaneous adipose tethering violation on `{}`: requires `retinacula_cutis_septa_tethers > 0` connecting superficial fascia (d=0.75) to dermis (d=0.92) to prevent uniform balloon inflation",
                            s.entity_id
                        ));
                    }
                }
                "encapsulated_cyst_benign" => {
                    if s.is_encapsulated != Some(true)
                        || s.boundary_behavior.as_deref() != Some("displace_only")
                    {
                        violations.push(format!(
                            "Encapsulated cyst/benign mass violation on `{}`: requires `is_encapsulated=true` and `boundary_behavior=\"displace_only\"` (pure hydrostatic mass-effect displacement)",
                            s.entity_id
                        ));
                    }
                }
                "malignant_invasive_neoplasm" => {
                    if !has_verified_pathology_provenance(s.pathology_ontology_ref.as_deref()) {
                        violations.push(format!(
                            "Malignant invasive neoplasm violation on `{}`: requires verified DOID/HP/MP `pathology_ontology_ref` authorizing `qualia:TissueInvasion`",
                            s.entity_id
                        ));
                    }
                    if s.tumor_to_host_stiffness_ratio.unwrap_or(1.0) <= 1.0 {
                        violations.push(format!(
                            "Malignant continuum core mechanics violation on `{}`: `tumor_to_host_stiffness_ratio` (E_tumor / E_host) must be > 1.0 to model solid core strain amplification and ECM fibrotic tracks",
                            s.entity_id
                        ));
                    }
                }
                "cutaneous_pathogen_rash" => {
                    if s.independent_rash_mesh_count.unwrap_or(0) > 0 {
                        violations.push(format!(
                            "Cutaneous rash representation violation on `{}`: `independent_rash_mesh_count` must be 0 (rashes must use 2D manifold bistable reaction-diffusion PDE shader/micro-displacement fields on d in [0.92, 1.00], never baked static macule meshes)",
                            s.entity_id
                        ));
                    }
                    if s.reaction_diffusion_pde_active != Some(true) {
                        violations.push(format!(
                            "Cutaneous rash PDE violation on `{}`: requires `reaction_diffusion_pde_active=true` driving erythema hemoglobin SSS, edema micro-displacement delta_d, and stratum corneum roughness",
                            s.entity_id
                        ));
                    }
                    if s.pathogen_causal_pathway.as_deref() == Some("direct_cutaneous_burrow")
                        && s.d_min < 0.90
                    {
                        violations.push(format!(
                            "Cutaneous burrowing parasite violation on `{}`: trajectory agent must stay within epidermal/stratum corneum manifold (d >= 0.90), got d_min={:.3}",
                            s.entity_id, s.d_min
                        ));
                    }
                }
                other => {
                    violations.push(format!(
                        "Unknown `pathology_regime` `{other}` on `{}`; expected `adipose_hypertrophy_hyperplasia`, `encapsulated_cyst_benign`, `malignant_invasive_neoplasm`, or `cutaneous_pathogen_rash`",
                        s.entity_id
                    ));
                }
            }
        }
    }

    // Pairwise superficial vs deep radial ordering check (with SHACL Exception Guard for DOID/HP-authorized invasion)
    for i in 0..samples.len() {
        for j in (i + 1)..samples.len() {
            let a = &samples[i];
            let b = &samples[j];
            let rank = |k: &str| -> Option<(u8, u8)> {
                match k {
                    "periosteum_capsule" => Some((0, 0)),
                    "ligament_deep_tendon" => Some((0, 1)),
                    "musculature" => Some((0, 2)),
                    "subcutis_fascia" => Some((0, 3)),
                    "dermis_epidermis" => Some((0, 4)),
                    "pith_heartwood" => Some((1, 0)),
                    "sapwood_xylem" => Some((1, 1)),
                    "cambium_phloem" => Some((1, 2)),
                    "periderm_bark_cuticle" => Some((1, 3)),
                    "medullary_trama_core" => Some((2, 0)),
                    "subhymenium_context" => Some((2, 1)),
                    "hymenophore_lamellae_pores" => Some((2, 2)),
                    "pileipellis_veil_cuticle" => Some((2, 3)),
                    "rhizoid_medulla_holdfast" | "aerenchyma_hydrenchyma_core" => Some((3, 0)),
                    "photobiont_chlorenchyma_layer" => Some((3, 1)),
                    "epidermis_cortex_mucilage" => Some((3, 2)),
                    _ => None,
                }
            };
            if let (Some((fa, ra)), Some((fb, rb))) = (rank(&a.layer_kind), rank(&b.layer_kind)) {
                if fa != fb {
                    continue;
                }
                if ra < rb && a.d_max > b.d_max + 1e-4 {
                    if has_verified_invasion_authorization(a) {
                        authorized_pathology_exceptions.push(json!({
                            "deep_entity": a.entity_id,
                            "superficial_entity": b.entity_id,
                            "authorized_exception": a.authorized_exception,
                            "pathology_ontology_ref": a.pathology_ontology_ref
                        }));
                    } else {
                        violations.push(format!(
                            "Layer ordering inversion: deep tissue `{}` ({}, d_max={:.3}) pierces superficial layer `{}` ({}, d_max={:.3}) without DOID/HP invasion exception",
                            a.entity_id, a.layer_kind, a.d_max, b.entity_id, b.layer_kind, b.d_max
                        ));
                    }
                } else if rb < ra && b.d_max > a.d_max + 1e-4 {
                    if has_verified_invasion_authorization(b) {
                        authorized_pathology_exceptions.push(json!({
                            "deep_entity": b.entity_id,
                            "superficial_entity": a.entity_id,
                            "authorized_exception": b.authorized_exception,
                            "pathology_ontology_ref": b.pathology_ontology_ref
                        }));
                    } else {
                        violations.push(format!(
                            "Layer ordering inversion: deep tissue `{}` ({}, d_max={:.3}) pierces superficial layer `{}` ({}, d_max={:.3}) without DOID/HP invasion exception",
                            b.entity_id, b.layer_kind, b.d_max, a.entity_id, a.layer_kind, a.d_max
                        ));
                    }
                }
            }
        }
    }

    json!({
        "samples_evaluated": samples.len(),
        "radial_depth_checks": radial_checks,
        "cavity_sdf_containment_checks": cavity_checks,
        "enthesis_uv_lock_checks": enthesis_checks,
        "pathology_regime_checks": pathology_checks,
        "authorized_pathology_exceptions": authorized_pathology_exceptions,
        "qualia_shacl_logic_extensions_active": {
            "total_modality_shapes_registered": qualia_core_db::modalities::logic::LOGIC_MODALITY_SHAPES.len(),
            "deontic_no_commodification": "DeonticConfigurationShape (sh:deonticForbid, sh:valuesConsentNonCoerced, sh:valuesHarmBelowCeiling)",
            "epistemic_evidence_tier": "EpistemicConfigurationShape (OP_KNOWS 0x20 / OP_BELIEVES 0x21 certainty >= 128)",
            "spatio_temporal_containment": "Rcc8ConfigurationShape + AllenIntervalConfigurationShape + LtlConfigurationShape",
            "geometry_asset_manifest": "GeometryAssetConfiguration (validate_geometry_manifest + SlgOpcode firewall)",
            "biological_domain": "BiologicalDomainConfiguration (infrastructure_shacl.rs)",
            "pathology_layer_exception_guard": "Permits d(v_deep) >= d(v_superficial) only when paired with verified DOID/HP/MP/IDO provenance and qualia:TissueInvasion / qualia:Ulceration / qualia:FollicularPortal"
        },
        "canonical_radial_coordinate_system": {
            "anatomy_fauna_d_0_to_1": {
                "periosteum_capsule": [0.00, 0.08],
                "ligament_deep_tendon": [0.05, 0.20],
                "musculature": [0.15, 0.75],
                "subcutis_fascia": [0.75, 0.92],
                "dermis_epidermis": [0.92, 1.00]
            },
            "flora_botanical_d_0_to_1": {
                "pith_heartwood": [0.00, 0.45],
                "sapwood_xylem": [0.45, 0.82],
                "cambium_phloem": [0.82, 0.92],
                "periderm_bark_cuticle": [0.88, 1.00]
            },
            "fungi_mycological_d_0_to_1": {
                "medullary_trama_core": [0.00, 0.50],
                "subhymenium_context": [0.38, 0.80],
                "hymenophore_lamellae_pores": [0.70, 0.95],
                "pileipellis_veil_cuticle": [0.88, 1.00],
                "hyphal_mycelium_rhizomorph": [0.00, 1.00]
            },
            "non_woody_bryophyte_lichen_kelp_d_0_to_1": {
                "rhizoid_medulla_holdfast": [0.00, 0.78],
                "aerenchyma_hydrenchyma_core": [0.00, 0.78],
                "photobiont_chlorenchyma_layer": [0.38, 0.92],
                "epidermis_cortex_mucilage": [0.86, 1.00]
            }
        }
    })
}
