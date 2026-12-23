//! 5-Regime Flexibility & `KLOD0`..`KLOD3` Graceful Degradation (`REQ-7.1`..`7.2`),
//! Asset Computational "Form Validator" (`REQ-8.1`..`8.2`),
//! Multi-Format Render & Output Verification Gate (`REQ-9.1`..`9.2`), and
//! 3D Scene & Asset Conversion Pipeline (`synth convert-3d` / MCP `synth_convert_3d`).
use qualia_core_db::container_10d::{
    decode_container_manifold_identity, header::Container10dHeader,
    integrity::verify_whole_file_crc32c, parse_section_table, SectionType, TypedFieldRecord,
    FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE, FIELD_KIND_MULTISCALE_STRATA,
    FIELD_KIND_SYMBOLIC_RDF_CBOR_LD, IMPOSTOR_SECTION_VERSION_V2, IMPOSTOR_V2_HEADER_SIZE,
    MAGIC_IMPO, MAGIC_MEMF, PHYSIOLOGICAL_EMF_OVERRIDE_SIZE, QAP_IMPOSTOR_PLANE_ALIGN,
};
use qualia_core_db::render::compile_10d::{
    convert_3d_asset_or_scene_with_license, decode_10d_mesh, SourceLicenseAttribution,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const FORM_VALIDATION_SCHEMA: &str = "synth.computational-form-validation/v1";
pub const OUTPUT_VERIFICATION_SCHEMA: &str = "synth.output-verification/v1";
pub const PLENUM_ASSET_SCHEMA_V2: &str = "hmc-asset-schema/v2";

/// REQ-7.2: 4-Tier Kinematic & Structural LOD Budget (`KLOD0`..`KLOD3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KinematicLodTier {
    /// Hero / Cinema / Full Local GPU (Native Vulkan/DX12/Metal): up to 256 `SKL2` joints + VBD soft-tissue + Cosserat rods + `PROC1`.
    KLOD0,
    /// High / Interactive Native & Desktop WebGPU: up to 128 DQS joints + 8-channel morphs + reduced Cosserat + `PROC1`.
    KLOD1,
    /// Medium / Constrained WASM / WebGL2 / Mid-Distance: 24–32 cardinal joints (distal weights accumulated onto ancestor) + `PROC1`.
    KLOD2,
    /// Low Proxy / Crowd / Distant Horizon: Root transform + single harmonic `PROC1` motor oscillation or `IMPO` impostor.
    KLOD3,
}

impl KinematicLodTier {
    pub fn max_active_joints(self) -> usize {
        match self {
            Self::KLOD0 => 256,
            Self::KLOD1 => 128,
            Self::KLOD2 => 24,
            Self::KLOD3 => 1,
        }
    }
}

/// REQ-8.2: Reference citation binding for a computational form parameter.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReferenceBinding {
    pub source_id: String,
    /// `"q42_assertion" | "bookmark_iri" | "doi" | "standard"`
    pub kind: String,
    #[serde(default)]
    pub observation_method: Option<String>,
    #[serde(default)]
    pub qudt_unit: Option<String>,
}

/// REQ-8.1 & REQ-8.2: Single parameter entry in the Asset Computational Form.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComputationalParameterField {
    pub name: String,
    pub value: Value,
    #[serde(default)]
    pub qudt_unit: Option<String>,
    /// `"Measured" | "Described" | "Derived" | "StatisticallyCalibrated" | "PhylogeneticallyBracketed" | "ModelAssumption" | "ArtisticChoice" | "Unknown"`
    pub claim_basis: String,
    /// `"DirectlyObserved" | "SpecimenMeasured" | "PeerReviewedLiterature" | "PhylogeneticallyBracketed" | "AuthorialIntent"`
    #[serde(default)]
    pub epistemic_tier: Option<String>,
    #[serde(default)]
    pub references: Vec<ReferenceBinding>,
}

/// REQ-8.1: Required fields by ontological subject class.
pub fn required_fields_for_subject_class(subject_class: &str) -> &'static [&'static str] {
    match subject_class {
        "VascularPlant" | "Flora" => &[
            "height_m",
            "canopy_width_m",
            "root_depth_m",
            "wood_density_kg_m3",
            "youngs_modulus_mpa",
            "turgor_pressure_mpa",
            "allometry_exponent_k",
            "kinematic_solver_regime",
            "multiscale_strata_l0_l6",
        ],
        "VertebrateFauna" | "HumanAnatomy" => &[
            "height_or_length_m",
            "body_mass_kg",
            "cortical_bmd_g_cm3",
            "kinematic_solver_regime",
            "joint_swing_twist_limits",
            "musculotendon_actuation_pathways",
            "multiscale_strata_l0_l6",
        ],
        "MechanicalVehicle" | "MadeArtefact" => &[
            "length_m",
            "width_m",
            "height_m",
            "dry_mass_kg",
            "youngs_modulus_mpa",
            "yield_stress_mpa",
            "kinematic_solver_regime",
            "multiscale_strata_l0_l6",
        ],
        _ => &[
            "length_m",
            "width_m",
            "height_m",
            "mass_kg",
            "kinematic_solver_regime",
            "multiscale_strata_l0_l6",
        ],
    }
}

/// Anatomical, Botanical & Natural-World Topological Containment Layer (`d in [0, 1]`)
/// plus Dynamic Pathological & Metabolic Continuum Regimes (Adipose Hypertrophy/Hyperplasia,
/// Encapsulated Cysts, Malignant Invasive Neoplasms, and Pathogen/Reaction-Diffusion Rashes).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RadialLayerSample {
    pub entity_id: String,
    #[serde(default)]
    pub ontology_ref: Option<String>,
    /// Canonical layer name:
    /// - Anatomy/Fauna: `"periosteum_capsule"` [0.00, 0.08], `"ligament_deep_tendon"` [0.05, 0.20],
    ///   `"musculature"` [0.15, 0.75], `"subcutis_fascia"` [0.75, 0.92], `"dermis_epidermis"` [0.92, 1.00],
    ///   `"internal_organ"` (visceral cavity organ requiring `parent_cavity_id` + `suspended_by_id`)
    /// - Flora/Botanical: `"pith_heartwood"` [0.00, 0.45], `"sapwood_xylem"` [0.45, 0.82],
    ///   `"cambium_phloem"` [0.82, 0.92], `"periderm_bark_cuticle"` [0.92, 1.00]
    pub layer_kind: String,
    pub d_min: f64,
    pub d_max: f64,
    #[serde(default)]
    pub parent_cavity_id: Option<String>,
    /// Compliant serous/fascial suspension anchor DID (e.g. pericardium, pleura, mesentery, retroperitoneal fascia).
    #[serde(default)]
    pub suspended_by_id: Option<String>,
    /// Distinct Bone_organ or Fascia DIDs bound via barycentric UV surface patches (muscles & ligaments require >= 2).
    #[serde(default)]
    pub enthesis_bindings: Vec<String>,
    /// Whether this muscle/tendon/ligament crosses a polyaxial joint (wrist, ankle, knee, glenohumeral, etc.).
    #[serde(default)]
    pub crosses_polyaxial_joint: Option<bool>,
    /// Fascial retinaculum toroidal pulley or compartment DID preventing tendon/ligament bowstringing across polyaxial joints.
    #[serde(default)]
    pub retinaculum_or_compartment_id: Option<String>,
    /// Normalized longitudinal epiphyseal growth axis coordinate range `s in [0, 1]` along the diaphyseal axis.
    #[serde(default)]
    pub diaphyseal_growth_s_range: Option<[f64; 2]>,
    /// Signed distance `phi_parent(p)` in metres (must satisfy `phi <= -epsilon_m` when inside a cavity).
    #[serde(default)]
    pub max_cavity_sdf_phi_m: Option<f64>,
    #[serde(default)]
    pub cavity_clearance_eps_m: Option<f64>,
    /// Maximum enthesis or branch-collar UV detachment drift in metres across ROM / allometric sweep (`||p_end - p_uv||`).
    #[serde(default)]
    pub max_enthesis_uv_drift_m: Option<f64>,
    /// Volume preservation determinant `det(F)` under contraction / turgor deformation (target ~ 1.0 for incompressible tissue).
    #[serde(default)]
    pub volume_det_f: Option<f64>,
    /// Dynamic pathological or metabolic regime:
    /// `"adipose_hypertrophy_hyperplasia" | "encapsulated_cyst_benign" | "malignant_invasive_neoplasm" | "cutaneous_pathogen_rash"`
    #[serde(default)]
    pub pathology_regime: Option<String>,
    /// Verified BioPortal pathology/cell/phenotype class IRI or CURIE (`DOID:*`, `HP:*`, `MP:*`, `IDO:*`, `NCBITaxon:*`, `CL:*`).
    #[serde(default)]
    pub pathology_ontology_ref: Option<String>,
    /// Whether the lesion has an intact fibrous/epithelial capsule (`qualia:isEncapsulated = true` -> pure tissue displacement).
    #[serde(default)]
    pub is_encapsulated: Option<bool>,
    /// `"displace_only" | "invasive_spiculated" | "manifold_reaction_diffusion"`
    #[serde(default)]
    pub boundary_behavior: Option<String>,
    /// Explicit ontology-backed SHACL exception predicate permitting cross-layer penetration:
    /// `"qualia:TissueInvasion" | "qualia:Ulceration" | "qualia:FollicularPortal" | "qualia:CystRupture"`
    #[serde(default)]
    pub authorized_exception: Option<String>,
    /// Adipose hypertrophic state: mean adipocyte volume `V_cell` in picolitres (pL).
    #[serde(default)]
    pub adipose_mean_cell_volume_pl: Option<f64>,
    /// Adipose hyperplastic state: adipocyte density `rho_cell` in cells/mm^3.
    #[serde(default)]
    pub adipose_cell_density_per_mm3: Option<f64>,
    /// Number of inextensible `retinacula cutis` fibrous septa tethers anchoring superficial fascia (`d=0.75`) to dermis (`d=0.92`).
    #[serde(default)]
    pub retinacula_cutis_septa_tethers: Option<usize>,
    /// Whether excess lipid beyond the SAT expandability threshold is routed to visceral WAT (`UBERON:0014454`) inside the peritoneum.
    #[serde(default)]
    pub visceral_ectopic_spillover_routed: Option<bool>,
    /// Malignant tumor proliferation kinetics (`"gompertzian" | "logistic" | "bertalanffy"`).
    #[serde(default)]
    pub proliferation_kinetics: Option<String>,
    /// Stiffness ratio `E_tumor / E_host` (malignant solid continuum core requires `> 1.0` for strain amplification / ECM tracks).
    #[serde(default)]
    pub tumor_to_host_stiffness_ratio: Option<f64>,
    /// Pathogen/rash causal pathway:
    /// `"direct_cutaneous_burrow" | "follicular_portal_abscess" | "systemic_visceral_ige_histamine_pulse"`
    #[serde(default)]
    pub pathogen_causal_pathway: Option<String>,
    /// Whether cutaneous rash/erythema/urticaria is evaluated via a 2D manifold bistable reaction-diffusion PDE (`dc/dt = D nabla^2 c + f_bistable - gamma c`).
    #[serde(default)]
    pub reaction_diffusion_pde_active: Option<bool>,
    /// Number of independent static 3D meshes emitted for rash macules/wheals (must be `0` to prevent memory explosion and layer clipping).
    #[serde(default)]
    pub independent_rash_mesh_count: Option<usize>,
}

/// ShEx (Shape Expressions) ShapeMap & Stratified Cyclic Recursion Sample (`node@Shape`).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ShExNodeSample {
    pub node_id: String,
    /// Target ShEx shape:
    /// `"BoneOrgan" | "StructuralScaffoldOrgan" | "SynovialJoint" | "ArticularOrBranchJoint" | "AnatomicalCavity" | "CompliantTether" | "EncapsulatedLesion" | "InvasiveLesion" | "CutaneousFieldPhenotype"`
    pub shape: String,
    pub did: String,
    pub ontology_ref: String,
    /// `"LoadedHmcPayload" | "WireframeStub"`
    pub stream_state: String,
    #[serde(default)]
    pub sdf_buffer_offset: Option<u64>,
    #[serde(default)]
    pub ten_d_vector_ref: Option<String>,
    #[serde(default)]
    pub bounding_sphere_radius: Option<f64>,
    #[serde(default)]
    pub chunk_endpoint: Option<String>,
    /// Outgoing cyclic / recursive anatomical links (`articulatesWith`, `connectsBone`, `anastomosesWith`, `branchOf`).
    #[serde(default)]
    pub cyclic_links: Vec<String>,
}

fn has_verified_pathology_provenance(reference: Option<&str>) -> bool {
    let Some(r) = reference.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    let upper = r.to_ascii_uppercase();
    upper.contains("DOID")
        || upper.contains("HP_")
        || upper.contains("HP:")
        || upper.contains("MP_")
        || upper.contains("MP:")
        || upper.contains("IDO")
        || upper.contains("NCBITAXON")
        || upper.contains("MONDO")
}

fn has_verified_invasion_authorization(s: &RadialLayerSample) -> bool {
    let exc_ok = matches!(
        s.authorized_exception.as_deref(),
        Some(
            "qualia:TissueInvasion"
                | "qualia:Ulceration"
                | "qualia:FollicularPortal"
                | "qualia:CystRupture"
        )
    );
    if !exc_ok || !has_verified_pathology_provenance(s.pathology_ontology_ref.as_deref()) {
        return false;
    }
    // An intact encapsulated benign lesion (cyst, lipoma) cannot cross layers unless CystRupture is authorized.
    if s.is_encapsulated == Some(true)
        && s.authorized_exception.as_deref() != Some("qualia:CystRupture")
    {
        return false;
    }
    true
}

/// Evaluate ShEx ShapeMap streaming `.hmc` contracts & stratified positive recursion over cyclic anatomical graphs.
pub fn verify_shex_shapemap_and_cyclic_topology(
    nodes: &[ShExNodeSample],
    violations: &mut Vec<String>,
) -> Value {
    let mut loaded_count = 0usize;
    let mut wireframe_stub_count = 0usize;
    let mut cyclic_loops_verified = 0usize;

    let known_ids: std::collections::HashSet<&str> =
        nodes.iter().map(|n| n.node_id.as_str()).collect();

    for n in nodes {
        if !n.did.starts_with("did:") && !n.did.starts_with("urn:") && !n.did.starts_with("qualia://") {
            violations.push(format!(
                "ShEx violation on `{}`@{}: `hmc:did` (`{}`) must be a valid DID/URN/Qualia IRI",
                n.node_id, n.shape, n.did
            ));
        }
        let oref_lower = n.ontology_ref.to_ascii_lowercase();
        if oref_lower.is_empty()
            || oref_lower.contains("owl#thing")
            || oref_lower.contains("owl:thing")
            || oref_lower.contains("owl#nothing")
            || oref_lower.contains("namedindividual")
        {
            violations.push(format!(
                "ShEx ingestion gate violation on `{}`@{}: forbidden or empty `qualia:ontologyRef` (`{}`); owl:Thing scaffolding must be stripped",
                n.node_id, n.shape, n.ontology_ref
            ));
        }
        match n.stream_state.as_str() {
            "LoadedHmcPayload" => {
                loaded_count += 1;
                if n.sdf_buffer_offset.is_none() || n.ten_d_vector_ref.as_deref().unwrap_or("").is_empty() {
                    violations.push(format!(
                        "ShEx `@<LoadedHmcPayload>` violation on `{}`: requires both `sdf_buffer_offset` and `ten_d_vector_ref`",
                        n.node_id
                    ));
                }
            }
            "WireframeStub" => {
                wireframe_stub_count += 1;
                if n.bounding_sphere_radius.unwrap_or(0.0) <= 0.0
                    || n.chunk_endpoint.as_deref().unwrap_or("").is_empty()
                {
                    violations.push(format!(
                        "ShEx `@<WireframeStub>` violation on `{}`: requires positive `bounding_sphere_radius` and deferred `chunk_endpoint` IRI",
                        n.node_id
                    ));
                }
            }
            other => {
                violations.push(format!(
                    "ShEx polymorphic union violation on `{}`: `hmc:streamState` must be `LoadedHmcPayload` or `WireframeStub`, got `{other}`",
                    n.node_id
                ));
            }
        }
        if (n.shape == "SynovialJoint" || n.shape == "ArticularOrBranchJoint")
            && n.cyclic_links.len() < 2
        {
            violations.push(format!(
                "ShEx `@<{}>` cardinality violation on `{}`: `qualia:connectsBone` requires {{2,*}} connected scaffold nodes, got {}",
                n.shape,
                n.node_id,
                n.cyclic_links.len()
            ));
        }
        for target in &n.cyclic_links {
            if known_ids.contains(target.as_str()) {
                cyclic_loops_verified += 1;
            }
        }
    }

    json!({
        "shex_nodes_evaluated": nodes.len(),
        "loaded_hmc_payloads": loaded_count,
        "wireframe_lod_stubs": wireframe_stub_count,
        "stratified_cyclic_links_verified": cyclic_loops_verified,
        "pipeline_stages": [
            "1. ShEx + ShapeMaps + SemAct (BioPortal owl:Thing pruning, stratified cyclic recursion, streaming .hmc LoD union)",
            "2. N3Logic (transitive spatial closures deep_to*/contained_in*, radial depth d in [0,1], adipose spillover & systemic IgE pulse rules)",
            "3. SHACL + Etalon Solver (closed-world phi_cavity <= -eps, d_deep < d_superficial with DOID/HP exception guard, UV enthesis lock)"
        ]
    })
}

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
            let rank = |k: &str| -> Option<u8> {
                match k {
                    "periosteum_capsule" | "pith_heartwood" => Some(0),
                    "ligament_deep_tendon" | "sapwood_xylem" => Some(1),
                    "musculature" => Some(2),
                    "subcutis_fascia" | "cambium_phloem" => Some(3),
                    "dermis_epidermis" | "periderm_bark_cuticle" => Some(4),
                    _ => None,
                }
            };
            if let (Some(ra), Some(rb)) = (rank(&a.layer_kind), rank(&b.layer_kind)) {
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
            }
        }
    })
}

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
            if !num.is_finite() || (f.name.ends_with("_m") && num <= 0.0) || (f.name.ends_with("_kg") && num <= 0.0) {
                violations.push(format!("Field `{}` has out-of-range QUDT numeric value: {num}", f.name));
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
    let shex_report =
        verify_shex_shapemap_and_cyclic_topology(&shex_nodes, &mut violations);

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
                shacl_extension_validation =
                    serde_json::to_value(&report).unwrap_or_else(|_| json!({"conforms": report.conforms}));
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
                            fields[..fcount].iter().any(|f| f.kind == FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE),
                            fields[..fcount].iter().any(|f| f.kind == FIELD_KIND_MULTISCALE_STRATA),
                            fields[..fcount].iter().any(|f| f.kind == FIELD_KIND_SYMBOLIC_RDF_CBOR_LD),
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

/// REQ-9.1 & REQ-9.2: Automated Multi-Format Render & Playback Verification Harness.
pub fn verify_multi_format_outputs(args: Value) -> Result<Value, String> {
    let target_dir = args
        .get("export_dir")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .or_else(|| crate::project::current().map(|p| p.working.clone()))
        .ok_or("Provide export_dir to verify outputs")?;

    if !target_dir.exists() {
        return Err(format!("Target path does not exist: {}", target_dir.display()));
    }

    let mut files_to_check = Vec::new();
    if target_dir.is_file() {
        files_to_check.push(target_dir.clone());
    } else if let Ok(rd) = fs::read_dir(&target_dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_file() {
                files_to_check.push(p);
            } else if p.is_dir() && p.file_name().and_then(|s| s.to_str()) != Some(".synth") {
                if let Ok(sub) = fs::read_dir(&p) {
                    for se in sub.flatten() {
                        if se.path().is_file() {
                            files_to_check.push(se.path());
                        }
                    }
                }
            }
        }
    }
    files_to_check.sort();

    let mut format_checks = Vec::new();
    let mut all_passed = true;

    for path in &files_to_check {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let rel_name = path
            .strip_prefix(&target_dir)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        if ext == "hmc" {
            let meta_res = fs::metadata(path);
            let file_len = match meta_res {
                Ok(m) => m.len(),
                Err(e) => {
                    all_passed = false;
                    format_checks.push(json!({
                        "target": rel_name,
                        "format": "hmc",
                        "runtime_profile": "qbdl-hypermedia-bundle",
                        "status": "fail",
                        "metrics": { "error": format!("Failed to stat .hmc file: {e}") }
                    }));
                    continue;
                }
            };

            let range_probe = crate::production::verify_hmc_ontological_index_file_if_present(
                path,
                crate::production::DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES,
            );
            let integrity: Result<
                (
                    Option<crate::production::HmcSvtIntegrityReport>,
                    Option<crate::production::HmcOntologicalIndexReport>,
                    bool,
                ),
                String,
            > = range_probe.and_then(|onto_rep| {
                if file_len <= crate::production::MAX_HMC_FULL_READ_BYTES {
                    let hmc_bytes = fs::read(path)
                        .map_err(|e| format!("Failed reading .hmc bytes for integrity check: {e}"))?;
                    let bundle = qualia_core_db::bundle::BundleReader::parse(&hmc_bytes)
                        .map_err(|e| e.to_string())?;
                    if onto_rep.is_none()
                        && bundle
                            .entry(qualia_core_db::bundle::ONTOLOGICAL_INDEX_ENTRY_KEY)
                            .is_some()
                    {
                        return Err(
                            "HMC contains manifest/ontological_index.cborld that failed bounded byte-range admission"
                                .to_string(),
                        );
                    }
                    let svt_rep = crate::production::verify_hmc_bundle_integrity(&bundle)?;
                    Ok((Some(svt_rep), onto_rep, false))
                } else if onto_rep.is_some() {
                    Ok((None, onto_rep, true))
                } else {
                    Err(format!(
                        "Oversized .hmc ({file_len} B > {} B full-read budget) lacks verifiable manifest/ontological_index.cborld",
                        crate::production::MAX_HMC_FULL_READ_BYTES
                    ))
                }
            });

            let (valid_hmc, metrics) = match integrity {
                Ok((svt_rep, onto, skipped_full)) => {
                    let onto_json = onto.map(|o| {
                        json!({
                            "chronicle_did": o.chronicle_did,
                            "maturity_tier": o.maturity_tier,
                            "bytes_read": o.bytes_read,
                            "range_reads": o.range_reads,
                            "entity_count": o.entity_count,
                            "meronymy_link_count": o.meronymy_link_count,
                            "tier_chunk_count": o.tier_chunk_count,
                            "structural_cohort_count": o.structural_cohort_count,
                            "waveband_coverage_count": o.waveband_coverage_count,
                            "transduction_link_count": o.transduction_link_count,
                            "page_aligned_4096": o.page_aligned_4096,
                        })
                    });
                    (
                        true,
                        json!({
                            "bytes": file_len,
                            "mat4_texture_digests_verified": svt_rep.as_ref().map_or(0, |r| r.mat4_texture_digests_verified),
                            "svt_ktx2_verified": svt_rep.as_ref().map_or(0, |r| r.svt_ktx2_verified),
                            "exr_16bit_verified": svt_rep.as_ref().map_or(0, |r| r.exr_16bit_verified),
                            "material_dag_verified": svt_rep.as_ref().map_or(0, |r| r.material_dag_verified),
                            "full_bundle_scan_skipped_over_budget": skipped_full,
                            "ontological_index": onto_json,
                        }),
                    )
                }
                Err(err) => (false, json!({ "bytes": file_len, "error": err })),
            };
            if !valid_hmc {
                all_passed = false;
            }
            format_checks.push(json!({
                "target": rel_name,
                "format": "hmc",
                "runtime_profile": "qbdl-hypermedia-bundle",
                "status": if valid_hmc { "pass" } else { "fail" },
                "metrics": metrics
            }));
            continue;
        }

        let Ok(mut bytes) = fs::read(path) else {
            continue;
        };

        match ext.as_str() {
            "10d" => {
                let crc_ok = verify_whole_file_crc32c(&mut bytes).is_ok();
                let decoded_portal =
                    qualia_core_db::render::portal_load_10d::decode_load_10d(&bytes);
                match (crc_ok, decoded_portal) {
                    (true, Ok(bufs)) => {
                        let v_count = bufs.positions.len();
                        let t_count = bufs.triangle_count;
                        let mut min = [f32::INFINITY; 3];
                        let mut max = [f32::NEG_INFINITY; 3];
                        for p in &bufs.positions {
                            for k in 0..3 {
                                min[k] = min[k].min(p[k]);
                                max[k] = max[k].max(p[k]);
                            }
                        }
                        let extent = ((max[0] - min[0]).powi(2)
                            + (max[1] - min[1]).powi(2)
                            + (max[2] - min[2]).powi(2))
                        .sqrt();
                        let valid_bounds = extent.is_finite() && extent > 1e-5;
                        let status = if valid_bounds && v_count >= 3 && t_count >= 1 {
                            "pass"
                        } else {
                            all_passed = false;
                            "fail"
                        };
                        format_checks.push(json!({
                            "target": rel_name,
                            "format": "10d",
                            "runtime_profile": "native-gpu-and-portal-wasm-klod0..klod3",
                            "status": status,
                            "metrics": {
                                "vertices": v_count,
                                "triangles": t_count,
                                "bbox_diagonal_m": extent,
                                "crc32c_valid": true,
                                "materials": bufs.materials.len(),
                                "has_uv01": bufs.uv0.is_some()
                            }
                        }));
                    }
                    (false, Ok(_)) => {
                        all_passed = false;
                        format_checks.push(json!({
                            "target": rel_name,
                            "format": "10d",
                            "runtime_profile": "native-gpu-and-portal-wasm",
                            "status": "fail",
                            "code": "10d_crc32c_invalid",
                            "message": "Whole-file CRC-32C check failed"
                        }));
                    }
                    (crc, Err(e)) => {
                        all_passed = false;
                        format_checks.push(json!({
                            "target": rel_name,
                            "format": "10d",
                            "runtime_profile": "native-gpu-and-portal-wasm",
                            "status": "fail",
                            "code": "10d_decode_failed",
                            "message": format!("crc_valid={crc}, decode_load_10d error: {e}")
                        }));
                    }
                }
            }
            "png" => {
                let valid_sig = bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.len() > 64;
                if !valid_sig {
                    all_passed = false;
                }
                format_checks.push(json!({
                    "target": rel_name,
                    "format": "png",
                    "runtime_profile": "radiance-rgba",
                    "status": if valid_sig { "pass" } else { "fail" },
                    "metrics": { "bytes": bytes.len() }
                }));
            }
            "svg" => {
                let text = String::from_utf8_lossy(&bytes);
                let valid_svg = text.contains("<svg") && text.contains("</svg>");
                if !valid_svg {
                    all_passed = false;
                }
                format_checks.push(json!({
                    "target": rel_name,
                    "format": "svg",
                    "runtime_profile": "locus-vector-svg",
                    "status": if valid_svg { "pass" } else { "fail" },
                    "metrics": { "bytes": bytes.len() }
                }));
            }
            "emf" => {
                let valid_emf = bytes.len() >= 64 && (&bytes[0..8] == b"Q42EMF64" || &bytes[0..4] == b"EMF\0");
                if !valid_emf {
                    all_passed = false;
                }
                format_checks.push(json!({
                    "target": rel_name,
                    "format": "emf",
                    "runtime_profile": "electromagnetics-q42emf64",
                    "status": if valid_emf { "pass" } else { "fail" },
                    "metrics": { "bytes": bytes.len() }
                }));
            }
            "m64" => {
                let m64_res =
                    asset_production_vibe::m64_domain_emitters::validate_domain_m64_bytes(&bytes, None);
                let valid_m64 = m64_res.is_ok();
                if !valid_m64 {
                    all_passed = false;
                }
                let mode = m64_res.as_ref().map(|s| s.chunk_record_mode).unwrap_or(0xFF);
                format_checks.push(json!({
                    "target": rel_name,
                    "format": "m64",
                    "runtime_profile": "geodesy-matter-m64",
                    "status": if valid_m64 { "pass" } else { "fail" },
                    "metrics": {
                        "bytes": bytes.len(),
                        "chunk_record_mode": mode
                    }
                }));
            }
            "q42" => {
                let valid_q42 = bytes.len() >= 64 && &bytes[0..4] == b"Q42\x00";
                if !valid_q42 {
                    all_passed = false;
                }
                format_checks.push(json!({
                    "target": rel_name,
                    "format": "q42",
                    "runtime_profile": "qualia-nquin-vault",
                    "status": if valid_q42 { "pass" } else { "fail" },
                    "metrics": { "bytes": bytes.len() }
                }));
            }
            "mp4" | "wav" | "qac" | "dxf" => {
                let non_empty = bytes.len() > 32;
                if !non_empty {
                    all_passed = false;
                }
                format_checks.push(json!({
                    "target": rel_name,
                    "format": ext,
                    "runtime_profile": "media-playback-verify",
                    "status": if non_empty { "pass" } else { "fail" },
                    "metrics": { "bytes": bytes.len() }
                }));
            }
            _ => {}
        }
    }

    let overall = if format_checks.is_empty() {
        "error"
    } else if all_passed {
        "pass"
    } else {
        "fail"
    };

    Ok(json!({
        "schema": OUTPUT_VERIFICATION_SCHEMA,
        "target_dir": target_dir,
        "overall_technical_status": overall,
        "human_visual_acceptance": "pending_human_review",
        "checked_count": format_checks.len(),
        "format_checks": format_checks,
    }))
}

#[derive(Debug, Clone, Copy)]
struct EmfEpistemicProfile {
    canonical_class: &'static str,
    schema_134_class: &'static str,
    emf_source_class: &'static str,
    band_validity_mask: u32,
    band_validity_mask_hex: &'static str,
    fail_closed_non_visible: bool,
}

fn parse_emf_epistemic_profile(raw: Option<&str>) -> Result<EmfEpistemicProfile, String> {
    match raw.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("VIS_ONLY") {
        "VIS_ONLY" | "UpliftedRgbPrior" | "InferredMetamericVisibleOnly" => Ok(EmfEpistemicProfile {
            canonical_class: "VIS_ONLY",
            schema_134_class: "ModelEstimate",
            emf_source_class: "UpliftedRgbPrior",
            band_validity_mask: 0x0001,
            band_validity_mask_hex: "0x0001",
            fail_closed_non_visible: true,
        }),
        "BIOPHYSICAL_PROSPECT" | "ConstitutiveBiophysicalModel" | "MODEL_ESTIMATE" | "ModelEstimate" => {
            Ok(EmfEpistemicProfile {
                canonical_class: "BIOPHYSICAL_PROSPECT",
                schema_134_class: "ModelEstimate",
                emf_source_class: "ConstitutiveBiophysicalModel",
                band_validity_mask: 0x001F,
                band_validity_mask_hex: "0x001F",
                fail_closed_non_visible: false,
            })
        }
        "CalibratedMeasurement" | "EMPIRICAL" | "Empirical" => Ok(EmfEpistemicProfile {
            canonical_class: "CalibratedMeasurement",
            schema_134_class: "Empirical",
            emf_source_class: "CalibratedMeasurement",
            band_validity_mask: 0x001F,
            band_validity_mask_hex: "0x001F",
            fail_closed_non_visible: false,
        }),
        "HYPOTHESIS" | "Hypothesis" => Ok(EmfEpistemicProfile {
            canonical_class: "HYPOTHESIS",
            schema_134_class: "Hypothesis",
            emf_source_class: "UpliftedRgbPrior",
            band_validity_mask: 0x0001,
            band_validity_mask_hex: "0x0001",
            fail_closed_non_visible: true,
        }),
        "COUNTERFACTUAL" | "Counterfactual" => Ok(EmfEpistemicProfile {
            canonical_class: "COUNTERFACTUAL",
            schema_134_class: "Counterfactual",
            emf_source_class: "UpliftedRgbPrior",
            band_validity_mask: 0x0001,
            band_validity_mask_hex: "0x0001",
            fail_closed_non_visible: true,
        }),
        "FICTIONAL" | "Fictional" => Ok(EmfEpistemicProfile {
            canonical_class: "FICTIONAL",
            schema_134_class: "Fictional",
            emf_source_class: "UpliftedRgbPrior",
            band_validity_mask: 0x0001,
            band_validity_mask_hex: "0x0001",
            fail_closed_non_visible: true,
        }),
        other => Err(format!(
            "Unsupported epistemic_class '{other}'; expected VIS_ONLY, BIOPHYSICAL_PROSPECT, CalibratedMeasurement, EMPIRICAL, MODEL_ESTIMATE, HYPOTHESIS, COUNTERFACTUAL, or FICTIONAL"
        )),
    }
}

fn validate_emf_standpoint_for_epistemic(
    raw: Option<&str>,
    epistemic: &EmfEpistemicProfile,
) -> Result<&'static str, String> {
    let req = raw.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("HumanPhotopicD65");
    let (canonical, requires_non_visible) = match req {
        "HumanPhotopicD65" | "HumanPhotopic" | "Photopic" => ("HumanPhotopicD65", false),
        "HumanScotopic" | "Scotopic" => ("HumanScotopic", false),
        "PollinatorUvTrichromat" | "PollinatorUv" => ("PollinatorUvTrichromat", true),
        "FalseColorNdvi" | "Ndvi" => ("FalseColorNdvi", true),
        "SwirMoisture1600Nm" | "SwirMoisture" => ("SwirMoisture1600Nm", true),
        "ThermalLwIr8To14Um" | "ThermalLwir" => ("ThermalLwIr8To14Um", true),
        "StokesDoLP" | "StokesPolarization" => ("StokesDoLP", true),
        other => {
            return Err(format!(
                "Unsupported emf_standpoint '{other}'; expected HumanPhotopicD65, HumanScotopic, PollinatorUvTrichromat, FalseColorNdvi, SwirMoisture1600Nm, ThermalLwIr8To14Um, or StokesDoLP"
            ));
        }
    };
    if epistemic.fail_closed_non_visible && requires_non_visible {
        return Err(format!(
            "Fail-closed epistemic gate ({}) rejected non-visible emf_standpoint '{canonical}' (band_validity_mask={})",
            epistemic.canonical_class, epistemic.band_validity_mask_hex
        ));
    }
    Ok(canonical)
}

fn resolve_convert_quality_profile(
    explicit: Option<&str>,
    harness_fallback: Option<&str>,
) -> Result<String, String> {
    let raw = explicit
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| harness_fallback.map(str::trim).filter(|s| !s.is_empty()))
        .unwrap_or("production16");
    let _ = crate::production::ProductionLimits::for_quality_profile(raw)?;
    Ok(if raw.eq_ignore_ascii_case("exhibit") {
        "exhibit".to_owned()
    } else {
        raw.to_owned()
    })
}

/// Optional overrides when converting a 3D asset from an automated remote/local pipeline
/// (such as `synth_colab` running `microsoft/TRELLIS.2-4B` on Google Colab Ultra).
#[derive(Debug, Clone, Default)]
pub struct Convert3dProvenanceOverrides {
    pub human_actor: Option<crate::changelog_licensing::HumanActorRecord>,
    pub software_agent: Option<crate::changelog_licensing::SoftwareAgentRecord>,
    pub harness: Option<crate::changelog_licensing::HarnessEnvironmentRecord>,
    pub economics: Option<crate::changelog_licensing::RevisionEconomicsTelemetry>,
    pub epistemic_horizon_q42_sha256: Option<String>,
    pub ovoxel_sidecar_json: Option<Value>,
    pub summary_override: Option<String>,
}

/// Phase 1: Convert an existing 3D formatted asset or scene (`.glb`/`.gltf`, `.obj`, `.stl`, or legacy `.10d`)
/// into a Holographic `.10d` v2 container + Mode-B scene instances + `.synth/license-contract.json` & `.synth/changelog.json`.
pub fn convert_3d_scene_or_asset_cli_or_mcp(args: Value) -> Result<Value, String> {
    convert_3d_with_provenance(args, Convert3dProvenanceOverrides::default())
}

/// Parameterized 3D conversion pipeline supporting full `SoftwareAgentRecord`,
/// `HarnessEnvironmentRecord`, `RevisionEconomicsTelemetry`, O-Voxel volumetric sidecar
/// preservation (`HOLO` `0x0306` + `VOX0`), EMF-first v4 + Schema 134 epistemic metadata,
/// `QualityProfile::Exhibit` 3-Part Open Master Archive manifest emission, and companion
/// `.n3` / `manifest.q42.yaml` (`L0`–`L6`) emission.
pub fn convert_3d_with_provenance(
    args: Value,
    overrides: Convert3dProvenanceOverrides,
) -> Result<Value, String> {
    let source_path_str = args
        .get("source_path")
        .and_then(Value::as_str)
        .ok_or("source_path is required")?;
    let out_dir_str = args
        .get("out_dir")
        .and_then(Value::as_str)
        .ok_or("out_dir is required (create-only directory under SYNTH_OUTPUT_ROOT or absolute)")?;
    let spdx_license = args
        .get("spdx_license")
        .and_then(Value::as_str)
        .ok_or("spdx_license is required (e.g. CC-BY-NC-ND-4.0, CC-BY-4.0, PC-PAYDOWN-1.0)")?;
    let creator = args
        .get("creator")
        .and_then(Value::as_str)
        .unwrap_or("Timothy Charles Holborn");
    let attribution_notice = args
        .get("attribution_notice")
        .and_then(Value::as_str)
        .ok_or("attribution_notice is required (UTF-8 attribution and copyright notice)")?;
    let asset_uri = args
        .get("asset_uri")
        .and_then(Value::as_str)
        .unwrap_or("urn:qualia:converted:asset");
    let domain_id = args.get("domain_id").and_then(Value::as_u64).unwrap_or(1) as u32;

    let explicit_profile = args.get("quality_profile").and_then(Value::as_str);
    let quality_profile = resolve_convert_quality_profile(
        explicit_profile,
        overrides.harness.as_ref().map(|h| h.quality_profile.as_str()),
    )?;
    let epistemic_profile =
        parse_emf_epistemic_profile(args.get("epistemic_class").and_then(Value::as_str))?;
    let emf_standpoint = validate_emf_standpoint_for_epistemic(
        args.get("emf_standpoint").and_then(Value::as_str),
        &epistemic_profile,
    )?;
    let emit_open_master = args
        .get("emit_open_master_manifest")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || quality_profile == "exhibit";

    if source_path_str.contains("..") || out_dir_str.contains("..") {
        return Err("source_path and out_dir must not contain parent traversal ('..')".into());
    }

    let src_path = PathBuf::from(source_path_str);
    let source_bytes = fs::read(&src_path).map_err(|e| format!("Failed to read {}: {e}", src_path.display()))?;
    let ext_hint = args
        .get("format")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| {
            src_path
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.to_ascii_lowercase())
        });

    let out_dir = PathBuf::from(out_dir_str);
    if out_dir.exists() {
        return Err(format!("Create-only out_dir already exists: {}", out_dir.display()));
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let origin_uri = args.get("origin_uri").and_then(Value::as_str).map(str::to_owned);
    let license_attr = SourceLicenseAttribution {
        spdx_license: spdx_license.to_owned(),
        creator_name_or_did: creator.to_owned(),
        attribution_notice_utf8: attribution_notice.to_owned(),
        origin_uri: origin_uri.clone(),
        timestamp_epoch_s: now,
        embed_full_source_bytes: args
            .get("embed_full_source_bytes")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    };

    let converted = convert_3d_asset_or_scene_with_license(
        &source_bytes,
        ext_hint.as_deref(),
        asset_uri,
        domain_id,
        [0.0, 3.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.5],
        &license_attr,
    )
    .map_err(|e| format!("3D conversion failed: {e}"))?;

    let (has_holo_0x0306, has_cbld_0x0305, has_mstr_0x0304, has_impo_section, has_mat_section, has_skl_section) =
        if let Ok(hdr) = Container10dHeader::parse(&converted.archetype_10d) {
            let mut scratch = [TypedFieldRecord::default(); 32];
            let mut fields = [TypedFieldRecord::default(); 32];
            let mid2 = decode_container_manifold_identity(
                &converted.archetype_10d,
                &hdr,
                &[],
                &mut scratch,
                &mut fields,
            )
            .ok();
            let (holo, cbld, mstr) = if let Some((_, fcount)) = mid2 {
                (
                    fields[..fcount].iter().any(|f| f.kind == FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE),
                    fields[..fcount].iter().any(|f| f.kind == FIELD_KIND_SYMBOLIC_RDF_CBOR_LD),
                    fields[..fcount].iter().any(|f| f.kind == FIELD_KIND_MULTISCALE_STRATA),
                )
            } else {
                (false, false, false)
            };
            let table = parse_section_table(&converted.archetype_10d, &hdr).ok();
            let (impo, mat, skl) = if let Some(descs) = table {
                (
                    descs.iter().any(|d| d.typ() == Some(SectionType::ImpostorAtlas)),
                    descs.iter().any(|d| d.typ() == Some(SectionType::Materials)),
                    descs.iter().any(|d| d.typ() == Some(SectionType::SkeletalAnimation)),
                )
            } else {
                (false, false, false)
            };
            (holo, cbld, mstr, impo, mat, skl)
        } else {
            (false, false, false, false, false, false)
        };

    fs::create_dir_all(&out_dir).map_err(|e| format!("create out_dir: {e}"))?;
    let stem = src_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("converted");
    let arch_filename = format!("{stem}-archetype.10d");
    let arch_path = out_dir.join(&arch_filename);
    fs::write(&arch_path, &converted.archetype_10d).map_err(|e| e.to_string())?;

    let src_sha = format!("{:x}", Sha256::digest(&source_bytes));
    let arch_sha = format!("{:x}", Sha256::digest(&converted.archetype_10d));

    let mut changed = vec![crate::changelog_licensing::ChangedResourceDelta {
        key: arch_filename.clone(),
        op: "Added".into(),
        old_sha256: None,
        new_sha256: Some(arch_sha.clone()),
        bytes: converted.archetype_10d.len(),
    }];

    let mut written_instances = Vec::new();
    if !converted.instance_10d_containers.is_empty() {
        let inst_dir = out_dir.join("instances");
        fs::create_dir_all(&inst_dir).map_err(|e| e.to_string())?;
        for (node_name, inst_bytes) in &converted.instance_10d_containers {
            let safe_name: String = node_name
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
                .collect();
            let fname = format!("instances/{safe_name}.10d");
            let fpath = out_dir.join(&fname);
            fs::write(&fpath, inst_bytes).map_err(|e| e.to_string())?;
            changed.push(crate::changelog_licensing::ChangedResourceDelta {
                key: fname.clone(),
                op: "Added".into(),
                old_sha256: None,
                new_sha256: Some(format!("{:x}", Sha256::digest(inst_bytes))),
                bytes: inst_bytes.len(),
            });
            written_instances.push(fname);
        }
    }

    // Persist extracted texture dependencies when present
    let mut written_textures = Vec::new();
    if !converted.texture_dependencies.is_empty() {
        let tex_dir = out_dir.join("textures");
        fs::create_dir_all(&tex_dir).map_err(|e| e.to_string())?;
        for (idx, tex) in converted.texture_dependencies.iter().enumerate() {
            let ext = match tex.mime_type.as_str() {
                "image/png" => "png",
                "image/jpeg" | "image/jpg" => "jpg",
                "image/webp" => "webp",
                "image/ktx2" => "ktx2",
                _ => "bin",
            };
            let fname = format!("textures/tex_{idx:02}.{ext}");
            let fpath = out_dir.join(&fname);
            if !tex.bytes.is_empty() {
                fs::write(&fpath, &tex.bytes).map_err(|e| e.to_string())?;
                changed.push(crate::changelog_licensing::ChangedResourceDelta {
                    key: fname.clone(),
                    op: "Added".into(),
                    old_sha256: None,
                    new_sha256: Some(format!("{:x}", Sha256::digest(&tex.bytes))),
                    bytes: tex.bytes.len(),
                });
                written_textures.push(fname);
            }
        }
    }

    // Persist O-Voxel volumetric sidecar (multi-segment M64HoloRecord clusters + VOX0 DAG nodes) when provided or discovered beside source_path
    let mut ovoxel_sidecar_path: Option<PathBuf> = None;
    let resolved_ovoxel: Option<Value> = match &overrides.ovoxel_sidecar_json {
        Some(v) => Some(v.clone()),
        None => {
            let sibling_ovoxel = src_path.with_extension("ovoxel.json");
            if sibling_ovoxel.is_file() {
                fs::read(&sibling_ovoxel)
                    .ok()
                    .and_then(|raw| serde_json::from_slice::<Value>(&raw).ok())
            } else {
                None
            }
        }
    };
    if let Some(ovoxel_val) = &resolved_ovoxel {
        let ovoxel_fname = format!("{stem}.ovoxel.json");
        let ovoxel_p = out_dir.join(&ovoxel_fname);
        let ovoxel_bytes = serde_json::to_vec_pretty(ovoxel_val).unwrap_or_default();
        fs::write(&ovoxel_p, &ovoxel_bytes).map_err(|e| e.to_string())?;
        changed.push(crate::changelog_licensing::ChangedResourceDelta {
            key: ovoxel_fname,
            op: "Added".into(),
            old_sha256: None,
            new_sha256: Some(format!("{:x}", Sha256::digest(&ovoxel_bytes))),
            bytes: ovoxel_bytes.len(),
        });
        ovoxel_sidecar_path = Some(ovoxel_p);
    }

    // Emit companion UTF-8 N3 provenance graph, sealed provenance .q42, & 7-Layer (L0-L6) manifest.q42.yaml
    let prov_n3_fname = format!("{stem}-provenance.n3");
    let prov_n3_path = out_dir.join(&prov_n3_fname);
    let prov_n3_content = format!(
        "@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .\n\
         @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
         @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\
         @prefix prov: <http://www.w3.org/ns/prov#> .\n\
         @prefix src-lic: <https://ns.webcivics.net/source-asset-licensing/> .\n\n\
         <{asset_uri}> a src-lic:ConvertedEmbodiment ;\n\
             src-lic:compiled10dCrc32c {} ;\n\
             prov:wasDerivedFrom <{asset_uri}#source> .\n\n\
         <{asset_uri}#source> a src-lic:SourceAssetRecord ;\n\
             src-lic:sourceFormat \"{}\" ;\n\
             src-lic:sourceByteLength {} ;\n\
             src-lic:sourceCrc32c {} ;\n\
             src-lic:sourceSha256 \"{src_sha}\"^^xsd:hexBinary ;\n\
             src-lic:hasLicenseTier <{}> ;\n\
             src-lic:spdxIdentifier \"{spdx_license}\" ;\n\
             src-lic:attributionNotice \"{}\" .\n",
        converted.archetype_compiled_digest,
        ext_hint.as_deref().unwrap_or("glb"),
        source_bytes.len(),
        converted.source_digest,
        converted.license_tier.iri(),
        attribution_notice.replace('\\', "\\\\").replace('"', "\\\"")
    );
    fs::write(&prov_n3_path, prov_n3_content.as_bytes()).map_err(|e| e.to_string())?;
    changed.push(crate::changelog_licensing::ChangedResourceDelta {
        key: prov_n3_fname.clone(),
        op: "Added".into(),
        old_sha256: None,
        new_sha256: Some(format!("{:x}", Sha256::digest(prov_n3_content.as_bytes()))),
        bytes: prov_n3_content.len(),
    });

    let mut prov_q42_path: Option<PathBuf> = None;
    #[cfg(not(target_arch = "wasm32"))]
    {
        let q42_fname = format!("{stem}-provenance.q42");
        let q42_p = out_dir.join(&q42_fname);
        if let Ok(fmt) = crate::mcp_full::q42::infer_compile_format(Some("n3"), None) {
            if let Ok((_, _, q42_sha)) = crate::mcp_full::q42::compile_file_to_q42(
                &prov_n3_path,
                prov_n3_content.len() as u64,
                &q42_p,
                fmt,
                None,
                false,
                None,
                true,
            ) {
                let q42_len = fs::metadata(&q42_p).map(|m| m.len() as usize).unwrap_or(0);
                changed.push(crate::changelog_licensing::ChangedResourceDelta {
                    key: q42_fname,
                    op: "Added".into(),
                    old_sha256: None,
                    new_sha256: Some(q42_sha),
                    bytes: q42_len,
                });
                prov_q42_path = Some(q42_p);
            }
        }
    }

    let memf_tag = std::str::from_utf8(&MAGIC_MEMF).unwrap_or("MEMF");
    let impo_tag = std::str::from_utf8(&MAGIC_IMPO).unwrap_or("IMPO");
    let emf_metadata = json!({
        "container_magic": "Q42EMF64",
        "container_version": 4,
        "mat4_binding_tag": memf_tag,
        "mat4_material_section_present": has_mat_section,
        "epistemic_class": epistemic_profile.canonical_class,
        "schema_134_epistemic_class": epistemic_profile.schema_134_class,
        "emf_source_class": epistemic_profile.emf_source_class,
        "band_validity_mask": epistemic_profile.band_validity_mask,
        "band_validity_mask_hex": epistemic_profile.band_validity_mask_hex,
        "fail_closed_non_visible": epistemic_profile.fail_closed_non_visible,
        "default_standpoint": emf_standpoint,
        "physiological_iovr_v2_bytes": PHYSIOLOGICAL_EMF_OVERRIDE_SIZE,
        "impostor_v2_tag": impo_tag,
        "impostor_v2_version": IMPOSTOR_SECTION_VERSION_V2,
        "impostor_v2_header_bytes": IMPOSTOR_V2_HEADER_SIZE,
        "impostor_v2_plane_align_bytes": QAP_IMPOSTOR_PLANE_ALIGN,
        "impostor_section_present": has_impo_section,
        "skeletal_section_present": has_skl_section,
        "holo_0x0306_present": has_holo_0x0306,
        "cbld_0x0305_present": has_cbld_0x0305,
        "mstr_0x0304_present": has_mstr_0x0304,
    });

    let mut open_master_fname: Option<String> = None;
    let mut open_master_path: Option<PathBuf> = None;
    if emit_open_master {
        let om_fname = format!("{stem}-open-master.json");
        let om_path = out_dir.join(&om_fname);
        let om_json = json!({
            "schema": "synth.open-master-archive/v1",
            "archive_pattern": "3-part-open-master-and-sealed-qualia",
            "asset_uri": asset_uri,
            "quality_profile": quality_profile,
            "prolog_sentinel_42mib_enforced_on_q42": true,
            "part_1_editable_open_masters": {
                "source_path": src_path,
                "source_format": ext_hint.as_deref().unwrap_or("glb"),
                "source_sha256": src_sha,
                "interchange_targets": ["glb", "openusd_usda"],
                "klod_tiers": {
                    "KLOD0": {"max_joints": KinematicLodTier::KLOD0.max_active_joints(), "target": "hero_cinema_native_gpu"},
                    "KLOD1": {"max_joints": KinematicLodTier::KLOD1.max_active_joints(), "target": "interactive_native_and_webgpu"},
                    "KLOD2": {"max_joints": KinematicLodTier::KLOD2.max_active_joints(), "target": "constrained_wasm_webgl2"},
                    "KLOD3": {"max_joints": KinematicLodTier::KLOD3.max_active_joints(), "target": "crowd_horizon_impostor_impo_v2"},
                },
                "spectral_and_pbr_maps": written_textures,
            },
            "part_2_semantic_provenance_and_governance": {
                "provenance_n3": prov_n3_fname,
                "manifest_q42_yaml": "manifest.q42.yaml",
                "shacl_and_n3_licensing_ontology": "source-asset-licensing.n3",
                "license_tier": converted.license_tier.iri(),
                "spdx_license": spdx_license,
                "creator": creator,
                "attribution_notice": attribution_notice,
            },
            "part_3_sealed_qualia_embodiment": {
                "archetype_10d": arch_filename,
                "archetype_10d_sha256": arch_sha,
                "archetype_10d_crc32c": converted.archetype_compiled_digest,
                "mode_b_scene_instances": written_instances,
                "ovoxel_volumetric_sidecar": ovoxel_sidecar_path.is_some(),
                "emf_first_v4_readiness": emf_metadata,
            },
        });
        let om_bytes = serde_json::to_vec_pretty(&om_json).map_err(|e| e.to_string())?;
        fs::write(&om_path, &om_bytes).map_err(|e| e.to_string())?;
        changed.push(crate::changelog_licensing::ChangedResourceDelta {
            key: om_fname.clone(),
            op: "Added".into(),
            old_sha256: None,
            new_sha256: Some(format!("{:x}", Sha256::digest(&om_bytes))),
            bytes: om_bytes.len(),
        });
        open_master_fname = Some(om_fname);
        open_master_path = Some(om_path);
    }

    let manifest_fname = "manifest.q42.yaml";
    let manifest_path = out_dir.join(manifest_fname);
    let open_master_yaml_val = open_master_fname
        .as_deref()
        .map(|s| format!("\"{s}\""))
        .unwrap_or_else(|| "null".into());
    let manifest_content = format!(
        "schema: yaml-ld-q42/v2\n\
         id: \"{asset_uri}\"\n\
         archetype_10d: \"{arch_filename}\"\n\
         provenance_n3: \"{prov_n3_fname}\"\n\
         quality_profile: \"{quality_profile}\"\n\
         open_master_manifest: {open_master_yaml_val}\n\
         emf_first_v4:\n\
           container_magic: \"Q42EMF64\"\n\
           container_version: 4\n\
           mat4_binding_tag: \"{memf_tag}\"\n\
           mat4_material_section_present: {has_mat_section}\n\
           epistemic_class: \"{}\"\n\
           schema_134_epistemic_class: \"{}\"\n\
           emf_source_class: \"{}\"\n\
           band_validity_mask: \"{}\"\n\
           fail_closed_non_visible: {}\n\
           default_standpoint: \"{emf_standpoint}\"\n\
           physiological_iovr_v2_bytes: {PHYSIOLOGICAL_EMF_OVERRIDE_SIZE}\n\
           impostor_v2_tag: \"{impo_tag}\"\n\
           impostor_v2_version: {IMPOSTOR_SECTION_VERSION_V2}\n\
           impostor_v2_header_bytes: {IMPOSTOR_V2_HEADER_SIZE}\n\
           impostor_v2_plane_align_bytes: {QAP_IMPOSTOR_PLANE_ALIGN}\n\
           impostor_section_present: {has_impo_section}\n\
         holographic_10d_v2:\n\
           field_kind_holo: \"0x0306\"\n\
           holo_present: {has_holo_0x0306}\n\
           field_kind_cbld: \"0x0305\"\n\
           cbld_present: {has_cbld_0x0305}\n\
           mstr_present: {has_mstr_0x0304}\n\
           ovoxel_volumetric_sidecar: {}\n\
         multiscale_strata:\n\
           L0: \"Continuum & Classical Field Mechanics\"\n\
           L1: \"Rigid & Articulated Multi-Body Kinetics (PGA / XPBD / SKL2)\"\n\
           L2: \"Soft-Body, Elastoplastic & Fluid Continuum\"\n\
           L3: \"Molecular & Chemical Kinetics\"\n\
           L4: \"Cellular, Tissue & Biological Morphogenesis\"\n\
           L5: \"Ecological, Geomorphic & Planetary Systems\"\n\
           L6: \"L6QuantumPhysics (Quantum Dynamics, Quantum Physics & Quantum Chemistry)\"\n",
        epistemic_profile.canonical_class,
        epistemic_profile.schema_134_class,
        epistemic_profile.emf_source_class,
        epistemic_profile.band_validity_mask_hex,
        epistemic_profile.fail_closed_non_visible,
        ovoxel_sidecar_path.is_some()
    );
    fs::write(&manifest_path, manifest_content.as_bytes()).map_err(|e| e.to_string())?;
    changed.push(crate::changelog_licensing::ChangedResourceDelta {
        key: manifest_fname.to_owned(),
        op: "Added".into(),
        old_sha256: None,
        new_sha256: Some(format!("{:x}", Sha256::digest(manifest_content.as_bytes()))),
        bytes: manifest_content.len(),
    });

    let regime = match converted.license_tier {
        qualia_core_db::render::compile_10d::SourceLicenseTier::AuthorMoralRightsQualiaCcByNcNd => {
            crate::changelog_licensing::LicensingRegimeKind::QualiaCcByNcNd4
        }
        qualia_core_db::render::compile_10d::SourceLicenseTier::PerpetualCreativeRoyalty => {
            crate::changelog_licensing::LicensingRegimeKind::PerpetualCreativeRoyalty
        }
        qualia_core_db::render::compile_10d::SourceLicenseTier::SanctuaryProtected => {
            crate::changelog_licensing::LicensingRegimeKind::SanctuaryInalienable
        }
        _ => crate::changelog_licensing::LicensingRegimeKind::PermissiveCommonsPaydown,
    };
    let mut contract =
        crate::changelog_licensing::DualRegimeLicenseContract::for_regime(
            asset_uri, regime,
        );
    contract.spdx_or_qualia_id = spdx_license.to_owned();
    contract.attributed_to = vec![format!("{creator} — {attribution_notice}")];
    contract.upstream_source_license = Some(spdx_license.to_owned());

    let human_actor = overrides.human_actor.unwrap_or_else(|| {
        crate::changelog_licensing::HumanActorRecord {
            did: creator.to_owned(),
            display_name: creator.to_owned(),
            ..Default::default()
        }
    });
    let software_agent = overrides.software_agent.unwrap_or_default();
    let harness = match overrides.harness {
        Some(mut h) => {
            if explicit_profile.is_some() {
                h.quality_profile = quality_profile.clone();
            }
            h
        }
        None => crate::changelog_licensing::HarnessEnvironmentRecord {
            harness_name: "Webizen AI Synth 3D Converter".into(),
            synth_version: crate::agent_index::RELEASE_VERSION.into(),
            synth_binary_sha256: None,
            gpu_backend: "native".into(),
            quality_profile: quality_profile.clone(),
        },
    };
    let economics = overrides.economics.unwrap_or_else(|| {
        crate::changelog_licensing::RevisionEconomicsTelemetry {
            currency: "AUD".into(),
            work_status: "SelfFunded".into(),
            ..Default::default()
        }
    });
    let summary = overrides.summary_override.unwrap_or_else(|| {
        format!(
            "Converted 3D asset {} under license {}",
            src_path.display(),
            spdx_license
        )
    });

    let (changelog, _) = crate::changelog_licensing::append_revision_and_license(
        &out_dir,
        asset_uri,
        "Convert3D",
        human_actor,
        software_agent,
        harness,
        &src_sha,
        overrides.epistemic_horizon_q42_sha256.as_deref(),
        changed,
        economics,
        &contract,
        &summary,
    )?;

    let decoded_mesh = decode_10d_mesh(&converted.archetype_10d).ok();

    Ok(json!({
        "schema": "synth.convert-3d-receipt/v1",
        "status": "ok",
        "quality_profile": quality_profile,
        "source_path": src_path,
        "source_crc32c": converted.source_digest,
        "source_sha256": src_sha,
        "archetype_10d_path": arch_path,
        "archetype_compiled_crc32c": converted.archetype_compiled_digest,
        "archetype_bytes": converted.archetype_10d.len(),
        "provenance_n3_path": prov_n3_path,
        "provenance_q42_path": prov_q42_path,
        "manifest_q42_yaml_path": manifest_path,
        "open_master_manifest_path": open_master_path,
        "ovoxel_sidecar_path": ovoxel_sidecar_path,
        "emf_first_v4": emf_metadata,
        "vertices": decoded_mesh.as_ref().map(|m| m.vertex_count()).unwrap_or(8),
        "triangles": decoded_mesh.as_ref().map(|m| m.triangle_count()).unwrap_or(12),
        "mode_b_scene_instances": written_instances,
        "extracted_textures": converted.texture_dependencies.len(),
        "written_textures": written_textures,
        "emitted_nquins": converted.quins.len(),
        "license_tier": converted.license_tier.iri(),
        "changelog_head_rev": changelog.head_rev,
    }))
}

/// Webizen Plenum (`webizen-plenum`) 6-Layer Complete Open-World `.hmc` Asset Readiness Evaluator.
///
/// Validates `hmc-asset-schema/v2` manifests across all 6 open-world layers (Spatial/LODs/Proxies,
/// Physics/Matter/Destructibility, Kinematics/Animation, Interactions/Affordances/NavMesh,
/// Multi-Modal Sensory/Spectral/Acoustic, and World Persistence/Provenance) with class-conditional
/// fail-closed gates, explicit `not_applicable_reason` enforcement, and remediation morphism cues.
pub fn evaluate_plenum_six_layer_readiness(manifest: &Value) -> Value {
    let asset_id = manifest
        .get("@id")
        .or_else(|| manifest.get("asset_id"))
        .and_then(Value::as_str)
        .unwrap_or("urn:plenum:asset:unknown");
    let asset_class = manifest
        .get("asset_class")
        .and_then(Value::as_str)
        .unwrap_or("prop_structure");

    let has_na_reason = |obj: Option<&Value>| -> bool {
        obj.and_then(|v| v.get("not_applicable_reason"))
            .and_then(Value::as_str)
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false)
    };
    let non_empty_str = |v: Option<&Value>| -> bool {
        v.and_then(Value::as_str)
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false)
    };
    let non_empty_arr = |v: Option<&Value>| -> bool {
        v.and_then(Value::as_array)
            .map(|a| !a.is_empty())
            .unwrap_or(false)
    };

    let mut total_checks = 0usize;
    let mut passed_checks = 0usize;
    let mut any_fail_closed = false;

    let mut eval_layer = |checks: Vec<(&str, bool, bool, &str, &str)>| -> Value {
        let mut l_passed = 0usize;
        let l_total = checks.len();
        let mut l_blocked = false;
        let mut cues = Vec::new();
        for (gate_id, ok, fail_closed, msg, morphism) in checks {
            total_checks += 1;
            if ok {
                passed_checks += 1;
                l_passed += 1;
            } else {
                if fail_closed {
                    l_blocked = true;
                    any_fail_closed = true;
                }
                cues.push(json!({
                    "gate_id": gate_id,
                    "severity": if fail_closed { "FAIL_CLOSED" } else { "WARN" },
                    "message": msg,
                    "remediation_morphism": morphism
                }));
            }
        }
        json!({
            "status": if l_blocked { "BLOCKED" } else if !cues.is_empty() { "WARN" } else { "PASS" },
            "checks_passed": l_passed,
            "checks_total": l_total,
            "cues": cues
        })
    };

    // Layer 1: Spatial Proxies, LODs & Streaming Topology
    let l1 = manifest.get("spatial_topology");
    let rp = l1.and_then(|v| v.get("render_profiles"));
    let l1_1 = rp.and_then(|v| v.get("holo")).is_some()
        && rp.and_then(|v| v.get("lod0")).is_some()
        && rp.and_then(|v| v.get("lod1")).is_some()
        && rp.and_then(|v| v.get("lod2")).is_some()
        && rp.and_then(|v| v.get("impostor")).is_some();
    let ch = l1.and_then(|v| v.get("collision_hulls"));
    let l1_2 = non_empty_arr(ch.and_then(|v| v.get("simple")))
        || has_na_reason(ch);
    let vp = l1.and_then(|v| v.get("visibility_proxies"));
    let l1_3 = non_empty_str(vp.and_then(|v| v.get("shadow_proxy")))
        && vp.and_then(|v| v.get("sdf_gi_volume")).is_some()
        && (asset_class != "prop_structure"
            || non_empty_str(vp.and_then(|v| v.get("occlusion_blocker")))
            || has_na_reason(vp));
    let l1_4 = l1.and_then(|v| v.get("bounding_sphere_m")).and_then(Value::as_f64).map(|r| r > 0.0).unwrap_or(false)
        && l1.and_then(|v| v.get("aabb_min_m")).is_some()
        && l1.and_then(|v| v.get("aabb_max_m")).is_some()
        && l1.and_then(|v| v.get("streaming")).is_some();
    let l1_report = eval_layer(vec![
        ("L1.1", l1_1, true, "Missing HOLO 0x0306, LOD0/LOD1/LOD2, or IMPO impostor profile", "hypermedia.manifold.compile_10d_pbr"),
        ("L1.2", l1_2, asset_class != "flora", "Missing simple/complex collision hulls (or explicit not_applicable_reason)", "hypermedia.physics.build_collision_hull"),
        ("L1.3", l1_3, true, "Missing shadow proxy, SDF/GI volume, or occlusion blocker for structure", "hypermedia.manifold.compile_10d_pbr"),
        ("L1.4", l1_4, true, "Missing positive bounding_sphere_m, AABB, or streaming metadata", "qualia.topology.harbour_gtop_geometry_graphs"),
    ]);

    // Layer 2: Physical Properties, Matter & Destructibility
    let l2 = manifest.get("physics_matter");
    let dyn_v = l2.and_then(|v| v.get("dynamics"));
    let l2_1 = asset_class == "terrain_zone"
        || (dyn_v.and_then(|v| v.get("mass_kg")).and_then(Value::as_f64).map(|m| m > 0.0).unwrap_or(false)
            && dyn_v.and_then(|v| v.get("friction_static")).is_some());
    let l2_2 = non_empty_arr(l2.and_then(|v| v.get("surface_materials")));
    let frac = l2.and_then(|v| v.get("fracture_destructibility"));
    let l2_3 = frac.and_then(|v| v.get("destructible")).and_then(Value::as_bool) == Some(true)
        || has_na_reason(frac);
    let thermo = l2.and_then(|v| v.get("thermodynamics_weathering"));
    let l2_4 = thermo.is_some()
        && (thermo.and_then(|v| v.get("thermal_emission_c")).is_some()
            || thermo.and_then(|v| v.get("ignition_temp_c")).is_some()
            || has_na_reason(thermo));
    let l2_report = eval_layer(vec![
        ("L2.1", l2_1, asset_class != "flora", "Missing rigid/soft-body dynamics (mass_kg > 0, friction)", "hypermedia.physics.compile_rigid_body"),
        ("L2.2", l2_2, true, "Missing physical surface material tags (traction/footstep/impact lookup)", "hypermedia.surface.compile_bsdf_graph"),
        ("L2.3", l2_3, asset_class == "prop_structure" || asset_class == "fauna", "Missing fracture hierarchy or explicit not_applicable_reason", "hypermedia.physics.fracture_voronoi"),
        ("L2.4", l2_4, true, "Missing thermodynamics/weathering profile (thermal_emission_c / ignition_temp_c)", "hypermedia.electromagnetics.compile_emf"),
    ]);

    // Layer 3: Kinematics, Animation & Procedural Motion
    let l3 = manifest.get("kinematics_animation");
    let rig = l3.and_then(|v| v.get("rig"));
    let needs_rig = matches!(asset_class, "fauna" | "vehicle");
    let l3_1 = if needs_rig {
        rig.and_then(|v| v.get("joint_count")).and_then(Value::as_u64).unwrap_or(0) > 0
            && non_empty_str(rig.and_then(|v| v.get("section")))
    } else if asset_class == "flora" {
        l3.and_then(|v| v.get("secondary_motion")).and_then(|v| v.get("wind_hierarchy_vcol")).is_some()
            || has_na_reason(l3)
    } else {
        l3.is_some() || has_na_reason(l3)
    };
    let l3_2 = if asset_class == "fauna" {
        non_empty_arr(l3.and_then(|v| v.get("ik_targets")))
            && l3.and_then(|v| v.get("secondary_motion")).is_some()
    } else {
        true
    };
    let clips = l3.and_then(|v| v.get("state_graph")).and_then(|v| v.get("clips")).and_then(Value::as_object);
    let l3_3 = if needs_rig {
        clips.map(|m| {
            !m.is_empty()
                && m.values().all(|c| {
                    c.get("duration_s").and_then(Value::as_f64).map(|d| d > 0.0).unwrap_or(false)
                        && c.get("propulsion_window").is_some()
                })
        }).unwrap_or(false)
    } else {
        true
    };
    let l3_report = eval_layer(vec![
        ("L3.1", l3_1, needs_rig || asset_class == "flora", "Missing SKL1/SKL2 rig (fauna/vehicle) or wind hierarchy (flora)", "hypermedia.kinetics.compile_skl2_rig"),
        ("L3.2", l3_2, asset_class == "fauna", "Missing IK contact targets or secondary spring-damper chains", "hypermedia.kinetics.bind_ik_targets"),
        ("L3.3", l3_3, needs_rig, "Missing clip state_graph propulsion_window / duration_s metadata", "hypermedia.kinetics.compile_clip_state_graph"),
    ]);

    // Layer 4: Interactions, Affordances & Trigger Volumes
    let l4 = manifest.get("interactions_affordances");
    let l4_1 = non_empty_arr(l4.and_then(|v| v.get("trigger_volumes")))
        && non_empty_arr(l4.and_then(|v| v.get("smart_object_slots")));
    let sm = l4.and_then(|v| v.get("state_machine"));
    let needs_vbc = matches!(asset_class, "fauna" | "vehicle" | "story_overlay");
    let l4_2 = non_empty_str(sm.and_then(|v| v.get("controller")))
        && (non_empty_str(sm.and_then(|v| v.get("controller_vbc"))) || !needs_vbc)
        && non_empty_str(sm.and_then(|v| v.get("script_abi")));
    let l4_3 = l4.and_then(|v| v.get("navigation_markup")).is_some();
    let l4_report = eval_layer(vec![
        ("L4.1", l4_1, true, "Missing trigger_volumes or EONT smart_object_slots", "qualia.manifold.compile_ssm1_and_eont_affordances"),
        ("L4.2", l4_2, needs_vbc, "Missing script_abi, runtime controller.vibe, or VBC1 controller_vbc", "qualia.vibe.compile_vbc1"),
        ("L4.3", l4_3, asset_class != "flora", "Missing NavMesh carving / traversal cost markup", "hypermedia.navmesh.compile_obstacle_markup"),
    ]);

    // Layer 5: Multi-Modal Sensory, Spectral & Acoustic Profiles
    let l5 = manifest.get("sensory_spectral_acoustic");
    let opt = l5.and_then(|v| v.get("surface_optical"));
    let l5_1 = non_empty_str(opt.and_then(|v| v.get("albedo")))
        && non_empty_str(opt.and_then(|v| v.get("normal")))
        && non_empty_str(opt.and_then(|v| v.get("orm")))
        && l5.and_then(|v| v.get("overlay_receivers")).is_some();
    let ac = l5.and_then(|v| v.get("acoustic_profile"));
    let l5_2 = non_empty_arr(ac.and_then(|v| v.get("cues")))
        && ac.and_then(|v| v.get("acoustic_material")).is_some();
    let nv = l5.and_then(|v| v.get("non_visual_stimuli"));
    let l5_3 = non_empty_str(nv.and_then(|v| v.get("emf_entry")))
        || has_na_reason(nv);
    let l5_report = eval_layer(vec![
        ("L5.1", l5_1, true, "Missing PBR/spectral maps (albedo/normal/orm) or overlay_receivers", "hypermedia.surface.pack_pbr_set"),
        ("L5.2", l5_2, asset_class != "flora", "Missing .qac audio cues or acoustic material coefficients", "hypermedia.acoustics.encode_aac"),
        ("L5.3", l5_3, matches!(asset_class, "fauna" | "terrain_zone"), "Missing non-visual stimuli (.emf thermal/EM or scent radius)", "hypermedia.electromagnetics.compile_emf"),
    ]);

    // Layer 6: World Persistence, Provenance & Lifecycle Metadata
    let l6 = manifest.get("persistence_provenance");
    let l6_1 = l6.and_then(|v| v.get("serialization")).is_some()
        && l6.and_then(|v| v.get("ecology_lifecycle")).is_some();
    let prov = l6.and_then(|v| v.get("provenance_rights"));
    let l6_2 = non_empty_str(prov.and_then(|v| v.get("creator")))
        && non_empty_str(prov.and_then(|v| v.get("license_spdx")))
        && non_empty_str(prov.and_then(|v| v.get("qecp_signature_alg")));
    let l6_report = eval_layer(vec![
        ("L6.1", l6_1, matches!(asset_class, "fauna" | "flora" | "terrain_zone"), "Missing serialization delta fields or ecology_lifecycle rules", "qualia.ontology.compile_q42"),
        ("L6.2", l6_2, true, "Missing creator, license_spdx, or QECP hybrid signature algorithm", "qualia.security.sign_qecp_hmc"),
    ]);

    let score = if total_checks == 0 {
        0
    } else {
        ((passed_checks * 100) / total_checks) as u64
    };

    json!({
        "schema": PLENUM_ASSET_SCHEMA_V2,
        "asset_id": asset_id,
        "asset_class": asset_class,
        "promotion_gate": if any_fail_closed { "BLOCKED" } else { "PASS" },
        "completeness_score_0_100": score,
        "checks_passed": passed_checks,
        "checks_total": total_checks,
        "layers": {
            "L1_spatial_topology": l1_report,
            "L2_physics_matter": l2_report,
            "L3_kinematics_animation": l3_report,
            "L4_interactions_affordances": l4_report,
            "L5_sensory_spectral_acoustic": l5_report,
            "L6_persistence_provenance": l6_report
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_tmp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("synth-mv-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn convert_3d_exhibit_profile_emits_open_master_manifest_and_enforces_vis_only_fail_closed() {
        let root = unique_tmp_dir("exhibit");
        let obj_path = root.join("specimen.obj");
        fs::write(&obj_path, b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        let ovoxel_sibling = root.join("specimen.ovoxel.json");
        fs::write(
            &ovoxel_sibling,
            br#"{"schema":"synth.ovoxel-volumetric-sidecar/v1","voxel_resolution":512}"#,
        )
        .unwrap();

        // Fail-closed: VIS_ONLY rejects non-visible standpoint before creating out_dir
        let blocked_out = root.join("blocked_out");
        let err = convert_3d_with_provenance(
            json!({
                "source_path": obj_path.to_string_lossy(),
                "out_dir": blocked_out.to_string_lossy(),
                "spdx_license": "CC-BY-NC-ND-4.0",
                "attribution_notice": "Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0",
                "quality_profile": "exhibit",
                "epistemic_class": "VIS_ONLY",
                "emf_standpoint": "FalseColorNdvi"
            }),
            Convert3dProvenanceOverrides::default(),
        )
        .expect_err("VIS_ONLY must reject non-visible standpoint fail-closed");
        assert!(err.contains("VIS_ONLY"));
        assert!(!blocked_out.exists(), "fail-closed error must not create out_dir");

        // Exhibit profile automatically emits 3-Part Open Master Archive + VIS_ONLY EMF metadata
        let out_dir = root.join("exhibit_out");
        let receipt = convert_3d_with_provenance(
            json!({
                "source_path": obj_path.to_string_lossy(),
                "out_dir": out_dir.to_string_lossy(),
                "spdx_license": "CC-BY-NC-ND-4.0",
                "attribution_notice": "Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0",
                "asset_uri": "urn:qualia:test:exhibit-specimen",
                "quality_profile": "exhibit"
            }),
            Convert3dProvenanceOverrides::default(),
        )
        .expect("exhibit conversion succeeds");

        assert_eq!(receipt["quality_profile"], "exhibit");
        assert_eq!(receipt["emf_first_v4"]["epistemic_class"], "VIS_ONLY");
        assert_eq!(receipt["emf_first_v4"]["band_validity_mask"], 1);
        assert_eq!(receipt["emf_first_v4"]["fail_closed_non_visible"], true);
        assert_eq!(receipt["emf_first_v4"]["physiological_iovr_v2_bytes"], 8);
        assert_eq!(receipt["emf_first_v4"]["impostor_v2_tag"], "IMPO");
        assert_eq!(receipt["emf_first_v4"]["impostor_v2_plane_align_bytes"], 64);
        assert!(
            PathBuf::from(receipt["ovoxel_sidecar_path"].as_str().expect("auto-discovered ovoxel")).is_file(),
            "companion .ovoxel.json must be auto-discovered and sealed"
        );
        assert!(
            PathBuf::from(receipt["provenance_q42_path"].as_str().expect("provenance_q42_path")).is_file(),
            "companion -provenance.q42 must be compiled and sealed"
        );

        let om_path = PathBuf::from(
            receipt["open_master_manifest_path"]
                .as_str()
                .expect("open_master_manifest_path"),
        );
        assert!(om_path.is_file());
        let om_val: Value = serde_json::from_slice(&fs::read(&om_path).unwrap()).unwrap();
        assert_eq!(om_val["schema"], "synth.open-master-archive/v1");
        assert_eq!(om_val["prolog_sentinel_42mib_enforced_on_q42"], true);
        assert_eq!(om_val["part_1_editable_open_masters"]["klod_tiers"]["KLOD0"]["max_joints"], 256);
        assert_eq!(om_val["part_3_sealed_qualia_embodiment"]["emf_first_v4_readiness"]["mat4_binding_tag"], "MEMF");

        let manifest_yaml = fs::read_to_string(out_dir.join("manifest.q42.yaml")).unwrap();
        assert!(manifest_yaml.contains("quality_profile: \"exhibit\""));
        assert!(manifest_yaml.contains("epistemic_class: \"VIS_ONLY\""));
        assert!(manifest_yaml.contains("impostor_v2_plane_align_bytes: 64"));
        assert!(manifest_yaml.contains("specimen-open-master.json"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn plenum_six_layer_readiness_passes_complete_fauna_and_blocks_missing_vbc1() {
        let complete = json!({
            "@id": "https://ecopunk.org/entity/taxa/macropus-giganteus",
            "asset_class": "fauna",
            "spatial_topology": {
                "bounding_sphere_m": 1.35,
                "aabb_min_m": [-0.3, 0.0, -1.2],
                "aabb_max_m": [0.3, 1.72, 0.45],
                "streaming": { "priority_weight": 0.85 },
                "render_profiles": { "holo": {}, "lod0": {}, "lod1": {}, "lod2": {}, "impostor": {} },
                "collision_hulls": { "simple": [{ "shape": "capsule" }] },
                "visibility_proxies": { "shadow_proxy": "dist/lods/lod2.10d", "sdf_gi_volume": {} }
            },
            "physics_matter": {
                "dynamics": { "mass_kg": 54.0, "friction_static": 0.75 },
                "surface_materials": [{ "tag": "ecopunk:MatMammalianPelage" }],
                "fracture_destructibility": { "destructible": false, "not_applicable_reason": "Non-violent fauna invariant" },
                "thermodynamics_weathering": { "thermal_emission_c": 36.2 }
            },
            "kinematics_animation": {
                "rig": { "section": "SKL1", "joint_count": 28 },
                "ik_targets": [{ "id": "ik_foot_l" }],
                "secondary_motion": { "spring_chains": [{ "joints": ["left_ear"] }] },
                "state_graph": {
                    "clips": {
                        "rest":   { "duration_s": 4.8,   "propulsion_window": [0.0, 0.0] },
                        "walk":   { "duration_s": 1.333, "propulsion_window": [0.25, 0.68] },
                        "active": { "duration_s": 0.667, "propulsion_window": [0.36, 0.96] }
                    }
                }
            },
            "interactions_affordances": {
                "trigger_volumes": [{ "id": "trig_wake" }],
                "smart_object_slots": [{ "affordance_iri": "ecopunk:InspectableSpecimen" }],
                "state_machine": {
                    "script_abi": "vibe:0.2/actor-soa",
                    "controller": "source/actuation.vibe",
                    "controller_vbc": "dist/actuation.vbc"
                },
                "navigation_markup": { "navmesh_carve": "dynamic_obstacle" }
            },
            "sensory_spectral_acoustic": {
                "surface_optical": { "albedo": "a.png", "normal": "n.png", "orm": "o.png" },
                "overlay_receivers": { "accepts_decals": false },
                "acoustic_profile": { "cues": [{ "id": "cue.vocal" }], "acoustic_material": { "absorption": 0.42 } },
                "non_visual_stimuli": { "emf_entry": "dist/field.emf" }
            },
            "persistence_provenance": {
                "serialization": { "delta_fields": ["world_pos64"] },
                "ecology_lifecycle": { "activity_schedule": "crepuscular" },
                "provenance_rights": {
                    "creator": "Timothy Charles Holborn",
                    "license_spdx": "CC-BY-NC-ND-4.0",
                    "qecp_signature_alg": "ed25519+ml-dsa-87"
                }
            }
        });
        let pass_report = evaluate_plenum_six_layer_readiness(&complete);
        assert_eq!(pass_report["promotion_gate"], "PASS");
        assert_eq!(pass_report["completeness_score_0_100"], 100);

        let mut incomplete = complete.clone();
        incomplete["interactions_affordances"]["state_machine"]["controller_vbc"] = Value::Null;
        let blocked = evaluate_plenum_six_layer_readiness(&incomplete);
        assert_eq!(blocked["promotion_gate"], "BLOCKED");
        assert_eq!(blocked["layers"]["L4_interactions_affordances"]["status"], "BLOCKED");
        assert_eq!(
            blocked["layers"]["L4_interactions_affordances"]["cues"][0]["remediation_morphism"],
            "qualia.vibe.compile_vbc1"
        );
    }
}
