// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};
use serde_json::Value;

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
        "Fungi" | "Mycelium" => &[
            "height_m",
            "cap_or_thallus_width_m",
            "mycelial_depth_or_span_m",
            "chitin_cell_wall_modulus_mpa",
            "turgor_pressure_mpa",
            "spore_dispersal_mechanism",
            "kinematic_solver_regime",
            "multiscale_strata_l0_l6",
        ],
        "Bryophyte" | "Lichen" => &[
            "height_m",
            "thallus_or_cushion_width_m",
            "rhizoid_or_holdfast_depth_m",
            "poikilohydric_hydration_ratio",
            "turgor_pressure_mpa",
            "kinematic_solver_regime",
            "multiscale_strata_l0_l6",
        ],
        "HerbaceousFlora" | "Pteridophyte" | "MonocotFlora" | "SucculentFlora" => &[
            "height_m",
            "canopy_or_rosette_width_m",
            "root_or_rhizome_depth_m",
            "youngs_modulus_mpa",
            "turgor_pressure_mpa",
            "kinematic_solver_regime",
            "multiscale_strata_l0_l6",
        ],
        "MacroalgaeKelp" => &[
            "height_or_length_m",
            "canopy_or_blade_width_m",
            "holdfast_span_m",
            "buoyancy_density_kg_m3",
            "youngs_modulus_mpa",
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
