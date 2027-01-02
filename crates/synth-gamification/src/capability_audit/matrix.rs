// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Default 11-archetype capability matrix (`Doc 15 §2.1`, `Doc 18`) and
//! 14-family corroboration metadata across Synth's 84-category catalog.

use serde::{Deserialize, Serialize};

use crate::types::{ComplexityTier, ProductionStage};

use super::{CapabilityExpectation, CapabilityObligationTier, TaskCapabilityProfile};

/// Eleven canonical Synth task archetypes (Doc 15 §2.1 & Doc 18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TaskArchetype {
    HeroMadeWorld3D,
    NonFictionBiosphereTaxon,
    MultiAssetInteractiveScene,
    External3DConversion,
    ColabUltraBurst,
    StorytellingH6Broadcast,
    KnowledgeGraphScholarly,
    InteractiveQapAetherUi,
    GisGeodesyPlanetaryWorld,
    LifecycleOpsMigration,
    SpaceAstrophysicalSpectralEmf,
}

impl TaskArchetype {
    pub const ALL: [TaskArchetype; 11] = [
        Self::HeroMadeWorld3D,
        Self::NonFictionBiosphereTaxon,
        Self::MultiAssetInteractiveScene,
        Self::External3DConversion,
        Self::ColabUltraBurst,
        Self::StorytellingH6Broadcast,
        Self::KnowledgeGraphScholarly,
        Self::InteractiveQapAetherUi,
        Self::GisGeodesyPlanetaryWorld,
        Self::LifecycleOpsMigration,
        Self::SpaceAstrophysicalSpectralEmf,
    ];

    /// Authored-from-scratch archetypes (1–3) enforce the input-origin firewall
    /// against unapproved external mesh reads (`.glb`, `.gltf`, `.obj`, `.stl`,
    /// `.fbx`, `.dae`, `.blend`, `.usd`, `.usdz`, `.ply`).
    pub fn enforces_authored_input_firewall(self) -> bool {
        matches!(
            self,
            Self::HeroMadeWorld3D
                | Self::NonFictionBiosphereTaxon
                | Self::MultiAssetInteractiveScene
        )
    }

    pub fn profile_slug(self) -> &'static str {
        match self {
            Self::HeroMadeWorld3D => "hero-made-world-3d",
            Self::NonFictionBiosphereTaxon => "non-fiction-biosphere-taxon",
            Self::MultiAssetInteractiveScene => "multi-asset-interactive-scene",
            Self::External3DConversion => "external-3d-conversion",
            Self::ColabUltraBurst => "colab-ultra-burst",
            Self::StorytellingH6Broadcast => "storytelling-h6-broadcast",
            Self::KnowledgeGraphScholarly => "knowledge-graph-scholarly",
            Self::InteractiveQapAetherUi => "interactive-qap-aether-ui",
            Self::GisGeodesyPlanetaryWorld => "gis-geodesy-planetary-world",
            Self::LifecycleOpsMigration => "lifecycle-ops-migration",
            Self::SpaceAstrophysicalSpectralEmf => "space-astrophysical-spectral-emf",
        }
    }
}

/// Fourteen canonical capability corroboration families (Doc 15 §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CapabilityFamily {
    Discovery,
    ResearchEvidence,
    GeometryHolo,
    SurfaceLookDev,
    KineticsBehavior,
    AcousticsMedia,
    SceneConstituency,
    DiagnosticImaging,
    ValidationConformance,
    LicensingProvenance,
    QapAppAndUiRuntime,
    GeodesyOpenWorldGis,
    MultiPhysicsCadDfm,
    ArchiveCryptoGovernance,
}

impl CapabilityFamily {
    pub const ALL: [CapabilityFamily; 14] = [
        Self::Discovery,
        Self::ResearchEvidence,
        Self::GeometryHolo,
        Self::SurfaceLookDev,
        Self::KineticsBehavior,
        Self::AcousticsMedia,
        Self::SceneConstituency,
        Self::DiagnosticImaging,
        Self::ValidationConformance,
        Self::LicensingProvenance,
        Self::QapAppAndUiRuntime,
        Self::GeodesyOpenWorldGis,
        Self::MultiPhysicsCadDfm,
        Self::ArchiveCryptoGovernance,
    ];

    /// Documentation file hint for remediation messages.
    pub fn instructions_ref(self) -> &'static str {
        match self {
            Self::Discovery => "agent-instructions/README.md",
            Self::ResearchEvidence => "agent-instructions/species.md",
            Self::GeometryHolo => "agent-instructions/manifold.md",
            Self::SurfaceLookDev => "agent-instructions/surface.md",
            Self::KineticsBehavior => "agent-instructions/kinetics.md",
            Self::AcousticsMedia => "agent-instructions/audio.md",
            Self::SceneConstituency => "agent-instructions/scene.md",
            Self::DiagnosticImaging => "agent-instructions/audit.md",
            Self::ValidationConformance => "agent-instructions/audit.md",
            Self::LicensingProvenance => "agent-instructions/licensing.md",
            Self::QapAppAndUiRuntime => "agent-instructions/qap.md",
            Self::GeodesyOpenWorldGis => "agent-instructions/geodesy.md",
            Self::MultiPhysicsCadDfm => "agent-instructions/cosmos.md",
            Self::ArchiveCryptoGovernance => "agent-instructions/operations.md",
        }
    }
}

fn exp(
    id: &str,
    tier: CapabilityObligationTier,
    family: CapabilityFamily,
    alt_group: Option<&str>,
    hint: &str,
) -> CapabilityExpectation {
    CapabilityExpectation {
        capability_id: id.to_owned(),
        obligation_tier: tier,
        family,
        applicable_stages: Vec::new(),
        alternative_group: alt_group.map(str::to_owned),
        remediation_hint: hint.to_owned(),
    }
}

fn req(id: &str, family: CapabilityFamily, hint: &str) -> CapabilityExpectation {
    exp(id, CapabilityObligationTier::Required, family, None, hint)
}

fn req_alt(
    id: &str,
    family: CapabilityFamily,
    group: &str,
    hint: &str,
) -> CapabilityExpectation {
    exp(id, CapabilityObligationTier::Required, family, Some(group), hint)
}

fn expected(id: &str, family: CapabilityFamily, hint: &str) -> CapabilityExpectation {
    exp(id, CapabilityObligationTier::Expected, family, None, hint)
}

fn expected_alt(
    id: &str,
    family: CapabilityFamily,
    group: &str,
    hint: &str,
) -> CapabilityExpectation {
    exp(id, CapabilityObligationTier::Expected, family, Some(group), hint)
}

fn opt(id: &str, family: CapabilityFamily, hint: &str) -> CapabilityExpectation {
    exp(id, CapabilityObligationTier::OptionalMastery, family, None, hint)
}

/// Default full capability matrix for any of the 11 archetypes (Doc 15 §2.1).
/// `min_capability_utilization_bps` follows `complexity_tier.min_capability_bps()`.
pub fn default_capability_profile(
    archetype: TaskArchetype,
    complexity_tier: ComplexityTier,
) -> TaskCapabilityProfile {
    use CapabilityFamily as F;
    let expectations = match archetype {
        TaskArchetype::HeroMadeWorld3D => vec![
            req("hypermedia.manifold.compile_10d_pbr", F::GeometryHolo, "Compile PBR Holographic .10d v2; see agent-instructions/manifold.md"),
            req("synth_auto_realism", F::SurfaceLookDev, "Run 36-technique auto-realism pipeline; see agent-instructions/surface.md"),
            req("synth_audit_image_pack", F::DiagnosticImaging, "Render diagnostic lightbox image pack; see agent-instructions/audit.md"),
            req("synth_validate_model", F::ValidationConformance, "Validate 10D v2 and L0-L6 topology; see agent-instructions/audit.md"),
            req("synth_verify_outputs", F::ValidationConformance, "Verify sealed container outputs; see agent-instructions/audit.md"),
            expected("hypermedia.surface.unwrap_slim", F::SurfaceLookDev, "Generate low-distortion SLIM UVs; see agent-instructions/surface.md"),
            expected("hypermedia.surface.compute_mikktspace", F::SurfaceLookDev, "Compute MikkTSpace tangents; see agent-instructions/surface.md"),
            expected("hypermedia.surface.cook_material_graph", F::SurfaceLookDev, "Cook procedural material DAG; see agent-instructions/surface.md"),
            expected("hypermedia.surface.bake_mesh_maps_cage", F::SurfaceLookDev, "Bake cage-projected normal/AO/ORM maps; see agent-instructions/surface.md"),
            expected("synth_hero_materials", F::SurfaceLookDev, "Apply calibrated hero material library; see agent-instructions/surface.md"),
            opt("hypermedia.surface.validate_pbr_albedo", F::SurfaceLookDev, "Verify physical PBR albedo bounds."),
            opt("hypermedia.manifold.reconstruct_parametric_brep", F::GeometryHolo, "Reconstruct parametric B-Rep solid."),
            opt("compile_structural_frame", F::MultiPhysicsCadDfm, "Compile structural frame loads."),
            opt("drill_hole_stack_and_thread", F::MultiPhysicsCadDfm, "Author threaded fasteners cleanly."),
            opt("synthesize_enclosure_features", F::MultiPhysicsCadDfm, "Author enclosure ribs and bosses."),
        ],
        TaskArchetype::NonFictionBiosphereTaxon => vec![
            req("synth_production_rules", F::ResearchEvidence, "Check biosphere non-fiction production rules; see agent-instructions/species.md"),
            req("synth_compile_q42", F::ResearchEvidence, "Compile or bind admitted evidence .q42; see agent-instructions/species.md"),
            req("synth_validate_model", F::ValidationConformance, "Validate cavity SDF, tissue depth and taxonomy; see agent-instructions/species.md"),
            req("synth_audit_image_pack", F::DiagnosticImaging, "Render diagnostic lightbox; see agent-instructions/audit.md"),
            req("synth_verify_outputs", F::ValidationConformance, "Verify sealed outputs; see agent-instructions/audit.md"),
            expected("synth_bioportal", F::ResearchEvidence, "Ground taxon terms in BioPortal OWL; see agent-instructions/species.md"),
            expected("synth_auto_realism", F::SurfaceLookDev, "Run 11-guild realism guard (anti-Liquidambar); see agent-instructions/species.md"),
            expected_alt("fspm_vascular_grow", F::GeometryHolo, "taxon_structure", "Grow vascular FSPM flora; see agent-instructions/species.md"),
            expected_alt("rig_biomechanical_archetype", F::KineticsBehavior, "taxon_structure", "Rig biomechanical fauna archetype; see agent-instructions/species.md"),
            opt("synthesize_prospect_leaf_emf", F::SurfaceLookDev, "Synthesize PROSPECT spectral leaf reflectance."),
            opt("step_fauna_cpg_respiration_lwir_and_magnetoreception", F::KineticsBehavior, "Couple CPG respiration and thermal fields."),
            opt("admit_skl2_enthesis_and_lineage_weights", F::KineticsBehavior, "Bind SKL2 entheses and lineage weights."),
            opt("audit_stand_biodiversity_allometry", F::ResearchEvidence, "Audit stand biodiversity allometry."),
        ],
        TaskArchetype::MultiAssetInteractiveScene => vec![
            req("aref_iovr_inst_seal", F::SceneConstituency, "Seal two-tier AREF/IOVR/INST scene constituency; see agent-instructions/scene.md"),
            req("synth_audit_image_pack", F::DiagnosticImaging, "Render diagnostic scene lightbox; see agent-instructions/audit.md"),
            req("synth_audit_preflight", F::ValidationConformance, "Run streaming container preflight; see agent-instructions/audit.md"),
            req("synth_audit_conform", F::ValidationConformance, "Run 4-stage ShEx/N3Logic/SHACL conformance; see agent-instructions/audit.md"),
            req("synth_audit_browser_check", F::ValidationConformance, "Run pure-CDP browser verification; see agent-instructions/audit.md"),
            expected("erode_geomorphic_heightfield", F::GeodesyOpenWorldGis, "Erode geomorphic terrain heightfield."),
            expected("navigate_funnel_orca", F::KineticsBehavior, "Compile navmesh funnel/ORCA crowd steering."),
            expected("couple_continuum_xpbd", F::KineticsBehavior, "Couple continuum XPBD physics."),
            expected("route_input_action", F::QapAppAndUiRuntime, "Wire declarative input action map."),
            expected("build_canopy_shadow_pyramid", F::SceneConstituency, "Build canopy shadow pyramid."),
            opt("compile_two_tier_forest_assembly", F::SceneConstituency, "Deduplicate forest instances via AREF/INST."),
            opt("pack_plane_split_blocks", F::SceneConstituency, "Pack plane-split streaming blocks."),
            opt("bake_raytraced_emf_impostor_10d", F::SurfaceLookDev, "Bake raytraced EMF impostors."),
            opt("plan_hmc_semantic_working_set", F::SceneConstituency, "Plan HMC semantic working set."),
            opt("compile_scene_focus_graph", F::SceneConstituency, "Compile scene focus LOD graph."),
        ],
        TaskArchetype::External3DConversion => vec![
            req("synth_convert_3d", F::LicensingProvenance, "Convert external mesh with source-asset-licensing.n3; see agent-instructions/licensing.md"),
            req("synth_validate_model", F::ValidationConformance, "Validate Holographic 10D v2 upgrade."),
            req("synth_audit_image_pack", F::DiagnosticImaging, "Render diagnostic lightbox after conversion."),
            req("synth_verify_outputs", F::ValidationConformance, "Verify sealed outputs and CBLD/PROV sections."),
            expected("synth_auto_realism", F::SurfaceLookDev, "Audit/upgrade PBR surfaces after import."),
            expected("synth_audit_conform", F::ValidationConformance, "Run licensing and container conformance."),
            expected("export_gltf_glb_10d", F::GeometryHolo, "Emit verified open-master export manifest."),
            opt("audit_assembly_clearance", F::MultiPhysicsCadDfm, "Verify assembly clearance tolerances."),
            opt("verify_cavity_enclosure_witness", F::GeometryHolo, "Verify watertight cavity enclosure."),
            opt("remesh_intrinsic_quad_field_and_boolean_sdf_csg", F::GeometryHolo, "Remesh intrinsic quad field."),
        ],
        TaskArchetype::ColabUltraBurst => vec![
            req("synth_colab", F::GeometryHolo, "Check routines and run Colab Ultra burst; see agent-instructions/operations.md"),
            req("colab_remediation_5_step", F::ValidationConformance, "Complete all 5 quarantine-to-master remediation steps."),
            req("synth_validate_model", F::ValidationConformance, "Validate remediated 10D v2 asset."),
            req("synth_audit_image_pack", F::DiagnosticImaging, "Render lightbox after remediation."),
            req("synth_verify_outputs", F::ValidationConformance, "Verify final sealed artifacts."),
            expected("orchestrate_colab_burst_quarantine_wave", F::ArchiveCryptoGovernance, "Orchestrate burst quarantine wave."),
            expected("hypermedia.surface.bake_mesh_maps_cage", F::SurfaceLookDev, "Bake cage maps onto clean topology."),
            expected("hypermedia.surface.cook_material_graph", F::SurfaceLookDev, "Cook procedural material DAG."),
            opt("hypermedia.manifold.reconstruct_parametric_brep", F::GeometryHolo, "Reconstruct parametric B-Rep."),
            opt("seal_multi_tier_hmc_embodiment", F::SceneConstituency, "Seal multi-tier HMC embodiment."),
            opt("solve_full_prb_svbrdf_and_sdf_inverse", F::SurfaceLookDev, "Solve inverse SVBRDF and SDF."),
        ],
        TaskArchetype::StorytellingH6Broadcast => vec![
            req("synth_story_init", F::AcousticsMedia, "Initialize 8-step storytelling pipeline."),
            req("synth_story_assemble", F::AcousticsMedia, "Assemble timeline through synth_story_assemble."),
            req("synth_h6_master_export", F::AcousticsMedia, "Export H6 master passing Harding < 3000 mHz gate."),
            req("synth_verify_outputs", F::ValidationConformance, "Verify broadcast master outputs."),
            expected("synth_annotations", F::AcousticsMedia, "Record dailies review annotations."),
            expected("synth_cook_dag", F::ArchiveCryptoGovernance, "Cook deterministic production DAG."),
            expected("render_pdc_daw_session_vbap_and_aiff", F::AcousticsMedia, "Render spatial audio DAW session."),
            expected("binauralize_personalized_sofa_hrtf_and_dolby_adm", F::AcousticsMedia, "Binauralize HRTF spatial audio."),
            opt("transcode_edl_fcpxml_otio_and_cea_captions", F::AcousticsMedia, "Emit EDL/OTIO and captions."),
            opt("retarget_viseme_lip_sync_and_facial_facs", F::KineticsBehavior, "Retarget visemes and FACS blendshapes."),
            opt("grade_cdl_scopes", F::SurfaceLookDev, "Grade using CDL scopes."),
            opt("composite_aov_graph", F::SurfaceLookDev, "Composite AOV graph."),
        ],
        TaskArchetype::KnowledgeGraphScholarly => vec![
            req("synth_compile_q42", F::ResearchEvidence, "Compile ontology/corpus to sealed .q42 vault."),
            req("query_sparql", F::ResearchEvidence, "Query compiled .q42 vault via SPARQL."),
            req("synth_audit_conform", F::ValidationConformance, "Run --shapes all conformance check."),
            req("validate_shacl", F::ValidationConformance, "Validate SHACL shapes fail-closed."),
            expected("parse_rdf", F::ResearchEvidence, "Parse and verify source RDF syntax."),
            expected("typeset_paged_foliation", F::QapAppAndUiRuntime, "Typeset paged publication foliation."),
            expected("audit_bibliography_and_tex_review_proposals", F::ResearchEvidence, "Audit bibliographic citations."),
            opt("compile_hcf_and_yaml_ld_q42", F::ResearchEvidence, "Compile HCF and yaml-ld-q42 manifest."),
            opt("saturate_relational_egraph_and_smt_theories", F::MultiPhysicsCadDfm, "Run relational e-graph / SMT saturation."),
            opt("bind_evidence_fragments", F::LicensingProvenance, "Bind granular evidence fragments."),
            opt("compile_epub3_accessible_media_overlay", F::QapAppAndUiRuntime, "Compile accessible EPUB3 overlay."),
        ],
        TaskArchetype::InteractiveQapAetherUi => vec![
            req("pack_and_verify_qap_package", F::QapAppAndUiRuntime, "Pack and verify 64-byte aligned .qap package."),
            req("synth_audit_codebase", F::ValidationConformance, "Run codebase audit checks."),
            req("synth_audit_drivers", F::ValidationConformance, "Verify driver readiness (aether_rsx/etalon_gpu/pure-CDP)."),
            expected("compile_aether_holo_glyph_and_hud_256", F::QapAppAndUiRuntime, "Compile holographic glyphs and HUD atlas."),
            expected("archive_and_prune_bitemporal_qar", F::ArchiveCryptoGovernance, "Archive superseded payloads in .qar."),
            expected("synth_changelog_license", F::LicensingProvenance, "Update changelog and license provenance."),
            opt("compile_openxr_hand_eye_foveated_session", F::QapAppAndUiRuntime, "Compile foveated OpenXR session."),
            opt("evaluate_inventory_recipes_and_loot_tables", F::QapAppAndUiRuntime, "Evaluate declarative inventory/recipes."),
            opt("validate_qudt_bounds_and_reversibility_sidecar", F::MultiPhysicsCadDfm, "Validate QUDT bounds and reversibility."),
        ],
        TaskArchetype::GisGeodesyPlanetaryWorld => vec![
            req("hypermedia.geodesy.*", F::GeodesyOpenWorldGis, "Use live geodesy morphisms; see agent-instructions/geodesy.md"),
            req("synth_validate_model", F::ValidationConformance, "Validate planetary terrain and strata model."),
            req("synth_audit_preflight", F::ValidationConformance, "Run streaming container preflight."),
            req("synth_verify_outputs", F::ValidationConformance, "Verify sealed outputs."),
            expected("synth_bookmarks", F::GeodesyOpenWorldGis, "Bookmark GIS provenance sources."),
            expected("synth_jobs", F::ArchiveCryptoGovernance, "Execute fetch/ingest/compile jobs."),
            expected("synth_build_cotter_watercourse", F::GeodesyOpenWorldGis, "Build hydrological watercourse geometry."),
            expected("erode_geomorphic_heightfield", F::GeodesyOpenWorldGis, "Apply geomorphic erosion."),
            opt("hypermedia.openworld.*", F::GeodesyOpenWorldGis, "Use openworld sector morphisms."),
            opt("hypermedia.meteorology.*", F::GeodesyOpenWorldGis, "Couple meteorological dynamics."),
            opt("hypermedia.oceanography.*", F::GeodesyOpenWorldGis, "Couple oceanography currents/waves."),
            opt("hypermedia.geology.*", F::GeodesyOpenWorldGis, "Author geological strata."),
            opt("hypermedia.urbanism.*", F::GeodesyOpenWorldGis, "Generate urban morphology."),
        ],
        TaskArchetype::LifecycleOpsMigration => vec![
            req("synth_qprod", F::ArchiveCryptoGovernance, "Run qprod lifecycle orchestration."),
            req("synth_upgrade_assets", F::ArchiveCryptoGovernance, "Upgrade assets (.qar-backed, dry_run=true first)."),
            req("synth_verify_outputs", F::ValidationConformance, "Verify migrated sealed outputs."),
            expected("synth_gpu", F::ValidationConformance, "Probe Etalon GPU adapter negotiation."),
            expected("synth_sessions", F::ArchiveCryptoGovernance, "Coordinate multi-agent session leases."),
            expected("synth_burst_offload", F::ArchiveCryptoGovernance, "Verify burst offload routing."),
            expected("synth_hero_materials", F::SurfaceLookDev, "Validate hero material library parity."),
            expected("synth_cook_dag", F::ArchiveCryptoGovernance, "Cook deterministic rebuild DAG."),
            opt("audit_zero_heap_sentinel_budget", F::ValidationConformance, "Audit 42 MiB Sentinel zero-heap budget."),
            opt("verify_multi_backend_shader_bundle", F::SurfaceLookDev, "Verify multi-backend shader bundle."),
            opt("pack_and_diff_hmc", F::SceneConstituency, "Pack and diff HMC container."),
        ],
        TaskArchetype::SpaceAstrophysicalSpectralEmf => vec![
            req_alt("hypermedia.cosmos.*", F::MultiPhysicsCadDfm, "cosmos_or_spectral_fit", "Use cosmos ephemeris/orbital/planetary morphisms; see Doc 18."),
            req_alt("hypermedia.electromagnetics.fit_spectral_basis_jakob", F::SurfaceLookDev, "cosmos_or_spectral_fit", "Fit physical R(lambda) spectral basis via Jakob method; see Doc 18."),
            req("hypermedia.electromagnetics.verify_mueller_surface_sheaf", F::SurfaceLookDev, "Verify Mueller polarization energy passivity."),
            req("hypermedia.electromagnetics.seal_q42emf64_v4", F::SurfaceLookDev, "Seal tamper-evident Q42EMF64 v4 spectral volume."),
            req("synth_validate_model", F::ValidationConformance, "Validate space/spectral EMF model and VIS_ONLY gate."),
            expected("hypermedia.electromagnetics.project_observer_standpoint", F::SurfaceLookDev, "Project through explicit ObserverStandpoint (VIS_ONLY fail-closed)."),
            expected("hypermedia.electromagnetics.project_metamer_nullspace", F::SurfaceLookDev, "Verify metamer divergence across illuminant SPDs."),
            expected("hypermedia.electromagnetics.render_spectral_slice", F::DiagnosticImaging, "Render spectral slice diagnostics."),
            expected("hypermedia.cosmos.integrate_symplectic_nbody_and_spice_ephemeris", F::MultiPhysicsCadDfm, "Integrate symplectic N-body / SPICE ephemeris."),
            expected("synth_audit_image_pack", F::DiagnosticImaging, "Render diagnostic lightbox image pack."),
            opt("qualia.relativity.*", F::MultiPhysicsCadDfm, "Apply Lorentzian aberration, Doppler and light-cone causality."),
            opt("hypermedia.electromagnetics.solve_mie_tmatrix_aerosol_and_pigment_scattering", F::SurfaceLookDev, "Solve Mie / T-matrix scattering."),
            opt("hypermedia.cosmos.raymarch_relativistic_disk", F::MultiPhysicsCadDfm, "Raymarch relativistic accretion disk."),
            opt("hypermedia.cosmos.step_space_weather_aurora", F::MultiPhysicsCadDfm, "Step magnetosphere / aurora oval."),
        ],
    };

    TaskCapabilityProfile {
        profile_id: format!("urn:synth:capabilities:{}:{}", archetype.profile_slug(), complexity_label(complexity_tier)),
        archetype,
        complexity_tier,
        min_capability_utilization_bps: complexity_tier.min_capability_bps(),
        expectations,
        waivers: Vec::new(),
        active_stages: Vec::new(),
        approved_external_inputs: Vec::new(),
        min_texture_entropy_milli_bits: super::DEFAULT_MIN_TEXTURE_ENTROPY_MILLI_BITS,
        min_ablation_rms_delta_bps: super::DEFAULT_MIN_ABLATION_RMS_DELTA_BPS,
    }
}

/// Complexity-tier-scaled profile per Doc 15 §2.1 (`TierSMicro` uses starter gates,
/// `TierMStandard` adds `synth_validate_model`, `TierLHero`/`TierXLChronicle` use full matrix).
pub fn scaled_capability_profile(
    archetype: TaskArchetype,
    complexity_tier: ComplexityTier,
) -> TaskCapabilityProfile {
    use CapabilityFamily as F;
    match complexity_tier {
        ComplexityTier::TierSMicro => TaskCapabilityProfile {
            profile_id: format!("urn:synth:capabilities:{}:tier-s-micro", archetype.profile_slug()),
            archetype,
            complexity_tier,
            min_capability_utilization_bps: complexity_tier.min_capability_bps(),
            expectations: vec![
                req("hypermedia.manifold.compile_10d*", F::GeometryHolo, "Compile Holographic .10d v2."),
                req_alt("synth_audit_preflight", F::ValidationConformance, "preflight_or_verify", "Run preflight check."),
                req_alt("synth_verify_outputs", F::ValidationConformance, "preflight_or_verify", "Run output verification."),
                expected("synth_audit_image_pack", F::DiagnosticImaging, "Render 4-view starter lightbox."),
            ],
            waivers: Vec::new(),
            active_stages: Vec::new(),
            approved_external_inputs: Vec::new(),
            min_texture_entropy_milli_bits: super::DEFAULT_MIN_TEXTURE_ENTROPY_MILLI_BITS,
            min_ablation_rms_delta_bps: super::DEFAULT_MIN_ABLATION_RMS_DELTA_BPS,
        },
        ComplexityTier::TierMStandard => {
            let mut p = scaled_capability_profile(archetype, ComplexityTier::TierSMicro);
            p.profile_id = format!("urn:synth:capabilities:{}:tier-m-standard", archetype.profile_slug());
            p.complexity_tier = complexity_tier;
            p.min_capability_utilization_bps = complexity_tier.min_capability_bps();
            p.expectations.push(req(
                "synth_validate_model",
                F::ValidationConformance,
                "Validate 10D v2 topology and L0-L6 layers.",
            ));
            p
        }
        ComplexityTier::TierLHero | ComplexityTier::TierXLChronicle => {
            default_capability_profile(archetype, complexity_tier)
        }
    }
}

fn complexity_label(tier: ComplexityTier) -> &'static str {
    match tier {
        ComplexityTier::TierSMicro => "tier-s-micro",
        ComplexityTier::TierMStandard => "tier-m-standard",
        ComplexityTier::TierLHero => "tier-l-hero",
        ComplexityTier::TierXLChronicle => "tier-xl-chronicle",
    }
}

pub(crate) fn stage_matches(exp: &CapabilityExpectation, active_stages: &[ProductionStage]) -> bool {
    active_stages.is_empty()
        || exp.applicable_stages.is_empty()
        || exp.applicable_stages.iter().any(|s| active_stages.contains(s))
}
