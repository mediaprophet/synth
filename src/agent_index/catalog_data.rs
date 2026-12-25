// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

pub(super) struct ToolHit {
    pub(super) name: &'static str,
    pub(super) haystack: &'static str,
    pub(super) invoke: &'static str,
}

pub(super) struct Note {
    pub(super) tokens: &'static [&'static str],
    pub(super) text: &'static str,
}

/// Extra search tokens injected into a morphism haystack so agents who type a
/// familiar word still land on the QualiaDB / Etalon / Hypermedia id.
pub(super) const EXTRA: &[(&str, &str)] = &[
    ("hypermedia.kinetics.step_island_xpbd", "xpbd pbd physics rigidbody rigid-body collision island area3d gravity wind etalon-sim"),
    ("hypermedia.kinetics.query_direct_space", "physics raycast ray-cast sweep hit collider collision mask directspace etalon-sim"),
    ("hypermedia.kinetics.navigate_funnel_orca", "navmesh navigation pathfind pathfinding orca funnel waypoint agent crowd etalon-sim"),
    ("hypermedia.kinetics.evaluate_nla_channelbag", "nla animation tween channelbag action strip blend easing lens"),
    ("hypermedia.kinetics.interpolate_motor_fti", "pose motor pga screw slerp fti interpolation kinematics"),
    ("hypermedia.kinetics.solve_two_bone_ik", "ik inverse-kinematics two-bone fabrik ccd skeletal"),
    ("hypermedia.kinetics.rig_biomechanical_archetype", "ik skeleton fauna skl1 skl2 rig walk"),
    ("hypermedia.kinetics.interpolate_keyframes", "animation keyframe easing timeline"),
    ("hypermedia.kinetics.step_simulation_zone", "particles curl-noise attractor zone"),
    ("hypermedia.geodesy.couple_continuum_xpbd", "xpbd physics terrain contact soil"),
    ("hypermedia.layout.route_input_action", "input hid keyboard gamepad pointer actionmap deadzone hud"),
    ("hypermedia.layout.project_diegetic_surface", "hud diegetic ui quad pick uv camera"),
    ("hypermedia.manifold.compile_10d_pbr", "camera camera3d look-at albedo photograph pbr 10d"),
    ("hypermedia.locus.transcode_geospatial_vector", "gis osm wgs84 lon lat vector map geodesy"),
    ("hypermedia.geodesy.sculpt_terrain", "gis terrain heightfield dem map"),
    ("hypermedia.geodesy.compile_m64", "gis m64 matter dem terrain"),
    ("hypermedia.geodesy.kriging_variogram_morphometry", "gis kriging dem morphometry wgs84"),
    ("hypermedia.geodesy.verify_m64", "gis m64 matter"),
    ("hypermedia.geodesy.advect_m64_grid", "gis m64 advection"),
    ("hypermedia.geodesy.step_sector_continuum_3d", "gis sector continuum"),
    ("hypermedia.kinetics.evaluate_mobility_fracture_risk", "clinical mobility fracture risk skeleton"),
    ("hypermedia.electromagnetics.reconstruct_sar_isar_tomography", "sar isar radar tomography delay multipath classroom phase-history"),
    ("hypermedia.manifold.measure_semantic_sections", "section metrology contour area perimeter lumen wall hole annulus cutaway"),
    ("qualia.accessibility.compile_scene_focus_graph", "wcag focus keyboard switch tab traversal trap accessibility scene cutaway"),
    ("qualia.container.plan_hmc_semantic_working_set", "hmc working-set selective streamer http-range mmap byte-range lod stratum"),
    ("qualia.provenance.rebase_hmc_review_anchors", "rebase review anchor annotation revision diff moved ambiguous provenance"),
    ("qualia.accessibility.audit_affordance_equivalence", "affordance equivalence eont pointer keyboard switch modality counterexample"),
    ("hypermedia.manifold.verify_semantic_lod_transition", "lod hausdorff semantic label wall lumen transition simplify"),
    ("hypermedia.chronicle.bind_timed_semantic_cues", "webvtt vtt captions cues subtitles chapters rational-time seek"),
    ("hypermedia.discourse.bind_evidence_fragments", "evidence citation quote annotation json-ld backlink document occurrence"),
    ("hypermedia.radiance.plan_semantic_viewpoints", "viewpoint camera visibility pixel coverage occlusion instance id-buffer"),
    ("hypermedia.kinetics.retarget_semantic_clip", "retarget animation clip skl2 skeleton rig motor joint correspondence"),
    ("hypermedia.fabrication.embed_digital_mesh_stego", "stego steganography watermark sdfb attribution reed-solomon"),
    ("hypermedia.fabrication.embed_physical_print_stego", "stego 3mf print calibration coupon finish attribution reed-solomon"),
    ("qualia.crypto.evaluate_zk_mpc_and_vole_psi", "mpc psi vole poprf spdz cohort threshold aggregate privacy"),
    ("qualia.poet.bind_pulse_aura_hypermedia", "poet pulse aura grant ed25519 eont shacl action"),
];

pub(super) const TOOLS: &[ToolHit] = &[
    ToolHit {
        name: "synth_find",
        haystack: "find search discover morphism xpbd nla ik navmesh gis osm n3 sparql hmc q42 kinetics",
        invoke: "Pass q= with a keyword. Default 20 hits.",
    },
    ToolHit {
        name: "synth_produce_present",
        haystack: "produce preview compile hmc 10d vibe capability.invoke asset morphism hypermedia",
        invoke: "capability.invoke inside source; production AssetHost. vibe_invoke is a different Poet snapshot.",
    },
    ToolHit {
        name: "synth_compile_q42",
        haystack: "n3 turtle ttl rdf nt q42 ontology n3logic shacl compile seal",
        invoke: "Preferred source is N3 (N3Logic + SHACL). ttl/nt also compile. Then query_sparql vault_path.",
    },
    ToolHit {
        name: "query_sparql",
        haystack: "sparql sparql-engine graph ontology q42 vault query join gis place catalog",
        invoke: "Internal SPARQL over admitted Q42 ontologies. Pass vault_path for a sealed .q42.",
    },
    ToolHit {
        name: "query_graph",
        haystack: "graph ontology q42 nquin",
        invoke: "QualiaDB graph query on the same Synth MCP server.",
    },
    ToolHit {
        name: "ingest_ontology",
        haystack: "ontology q42 rdf n3 ingest graph",
        invoke: "Load a Q42/RDF ontology into the process graph.",
    },
    ToolHit {
        name: "parse_rdf",
        haystack: "rdf n3 turtle ttl parse",
        invoke: "Parse RDF/N3 before synth_compile_q42.",
    },
    ToolHit {
        name: "synth_operations",
        haystack: "catalogue catalog operations morphisms paged q search",
        invoke: "Paged list. Pass category=kinetics or q=xpbd. Default 40 summaries.",
    },
    ToolHit {
        name: "synth_ontology_morphisms",
        haystack: "ontology morphisms category kinetics geodesy layout",
        invoke: "Admitted morphisms with teleology. Pass category or q.",
    },
    ToolHit {
        name: "synth_operation_contracts",
        haystack: "contracts encode recipe output host",
        invoke: "Typed output recipes. Do not infer encoders from a namespace.",
    },
    ToolHit {
        name: "synth_bookmarks",
        haystack: "bookmark sparql rdf gis osm dem stac endpoint",
        invoke: "kind=sparql|rdf|gis|rest|csv|page. Secrets via action=set_secret.",
    },
    ToolHit {
        name: "synth_jobs",
        haystack: "job fetch ingest compile osm gis dem stac scheduler inbox",
        invoke: "kind=fetch|ingest|compile. OSM/DEM/STAC ingest is opt-in later; geodesy morphisms bake maps now.",
    },
    ToolHit {
        name: "synth_capabilities",
        haystack: "capabilities providers etalon vibe sdk role runtime product",
        invoke: "Product card plus Vibe/Etalon provider registry.",
    },
    ToolHit {
        name: "synth_ontology_categories",
        haystack: "categories locus manifold kinetics geodesy 84 eighty-four openworld chemosensory",
        invoke: "84 category summaries plus example morphism ids.",
    },
    ToolHit {
        name: "synth_profiles",
        haystack: "profile producer files quality production16 preview authoring",
        invoke: "Registered AssetProducer profiles.",
    },
    ToolHit {
        name: "synth_environment_bootstrap",
        haystack: "tray studio environment llm vault p64 gguf bootstrap",
        invoke: "Tray/studio bootstrap plus local LLM vault scan.",
    },
    ToolHit {
        name: "synth_operator_status",
        haystack: "operator status tray aether tags git upgrade",
        invoke: "Operator snapshot. fetch=true ls-remote origin tags. Browser GET /operator.",
    },
    ToolHit {
        name: "synth_production_rules",
        haystack: "biosphere taxon evidence encyclopedia ecopunk fiction",
        invoke: "Biosphere non-fiction taxa need evidence .q42 before produce.",
    },
    ToolHit {
        name: "synth_update",
        haystack: "update upgrade release github signed qecp qecp-87 ed25519 ml-dsa-87 cnsa2 post-quantum installer",
        invoke: "action=check|upgrade|verify|apply. Verifies CNSA 2.0 QECP-87 (Ed25519 + ML-DSA-87) hybrid post-quantum signatures over SHA-256. Never overwrites a locked synth.exe.",
    },
    ToolHit {
        name: "synth_colab",
        haystack: "colab ultra trellis trellis2 ovoxel 3d glb pbr a100 l4 burst image-to-3d multiview q42 ontology compile schedule retry gpu wait",
        invoke: "action=status|configure|routines|submit|schedule|list_schedules|tick_schedules|cancel_schedule|poll|ingest|export_notebook. Offloads TRELLIS.2-4B 3D O-Voxel/PBR and 83GB High-RAM .q42 compilation to Google Colab Ultra with GPU-availability retry scheduling (every X minutes until required GPU/VRAM is available), then seals .10d v2 (HOLO 0x0306) and .q42 locally.",
    },
    ToolHit {
        name: "synth_convert_3d",
        haystack: "convert 3d glb gltf obj stl 10d holographic license provenance attribution",
        invoke: "Convert .glb/.gltf/.obj/.stl (or legacy .10d) to Holographic .10d v2. Requires source_path, out_dir, spdx_license, attribution_notice.",
    },
    ToolHit {
        name: "synth_validate_model",
        haystack: "validate model anatomy topology cavity sdf holo 10d shex shacl tissue pathology flora fungi mycelium sporocarp lichen bryophyte moss fern conifer monocot succulent kelp algae",
        invoke: "Validate computational model fields across flora, herbs, ferns, monocots, succulents, bryophytes, lichens, kelp, fungi/mycelium, fauna/anatomy, and made artefacts, plus HOLO v2 sections, topological layers, and optional SHACL graphs.",
    },
    ToolHit {
        name: "synth_bioportal",
        haystack: "bioportal fma uberon owl biomedical ontology shacl n3logic q42",
        invoke: "action=status|set_api_key|list_local|list_remote|download|mappings|refactor_owl|compile_biomedical. API key in gitignored .synth/secrets.json.",
    },
    ToolHit {
        name: "synth_gpu",
        haystack: "gpu adapter vulkan cuda dx12 metal discrete igpu backend",
        invoke: "action=status|list|set. Default discrete-only; persists .synth/gpu-config.json.",
    },
    ToolHit {
        name: "synth_annotations",
        haystack: "annotation viewport camera comment rating review addressed",
        invoke: "action=list|add|mark_addressed on project .synth/annotations.json.",
    },
    ToolHit {
        name: "synth_sessions",
        haystack: "session admission slot gpu runtime concurrent multi-agent",
        invoke: "Inspect SYNTH_OUTPUT_ROOT/.synth/slots.json and GPU runtime profile.",
    },
    ToolHit {
        name: "synth_changelog_license",
        haystack: "changelog license royalty commons paydown cc-by-nc-nd contract",
        invoke: "action=inspect|set_license on .synth/changelog.json and license-contract.json.",
    },
    ToolHit {
        name: "synth_verify_outputs",
        haystack: "verify outputs 10d png svg emf m64 q42 hmc crc render pass fail",
        invoke: "Pass export_dir. Returns a pass|fail|error matrix over sealed deliverables.",
    },
    ToolHit {
        name: "synth_workspace",
        haystack: "workspace output root folder project run runs layout artifacts previews receipts scratch staged clean gc garbage backup relocate",
        invoke: "action=status|set_root|new_run|list_projects|clean|relocate. Persists ~/.synth/workspace.json (e.g. C:\\synth-output) and cleans garbage (dry-run unless apply=true).",
    },
    ToolHit {
        name: "synth_story_init",
        haystack: "story init project yaml-ld-q42 l0 l6 flicks timebase bible shacl",
        invoke: "Initialize multi-scene storytelling workspace (CLI: synth story init) with yaml-ld-q42 v2 (L0..L6QuantumPhysics), 1/705,600,000 s flick timebase, and Story Bible SHACL ontologies.",
    },
    ToolHit {
        name: "synth_story_ingest",
        haystack: "story ingest research claims source concept dag q42 counterfactual qudt",
        invoke: "Ingest research claims or --source into 5-Track Epistemic CausalConceptDAG + concept_dag.q42 with Branch A/B counterfactuals and QUDT units.",
    },
    ToolHit {
        name: "synth_story_adapt_audience",
        haystack: "story adapt audience profile earlychildhood trauma harding flash shacl",
        invoke: "Adapt CausalConceptDAG to 5-axis AudienceAdaptationProfile enforcing zero-heap SHACL causal proportionality and < 3.0 Hz Harding flash ceiling (OUT-05).",
    },
    ToolHit {
        name: "synth_story_bible",
        haystack: "story bible character consent qecp qecp-87 ed25519 ml-dsa-87 emf style location chronotope q42",
        invoke: "Seal CharacterSpec (CNSA 2.0 QECP-87 living-person voice/likeness consent vault), parametric .emf StyleBibleSpec, LocationChronotopeSpec, and story_bible.q42.",
    },
    ToolHit {
        name: "synth_story_script",
        haystack: "story script fountain fdx vibe staging camera blocking 180-degree",
        invoke: "Bidirectionally sync Fountain / Final Draft .fdx and .vibe staging script ASTs preserving camera blocking and STU-09 180-degree line-of-action continuity.",
    },
    ToolHit {
        name: "synth_story_previs",
        haystack: "story previs animatic otio flicks qac exr openexr guides blake3",
        invoke: "Compile local Previs animatics (.otio in flicks, scratch_dialogue.qac v1) and 6-channel OpenEXR 2.0 Conditioning Guides with BLAKE3 dirty-shot caching.",
    },
    ToolHit {
        name: "synth_story_burst",
        haystack: "story burst colab wave scrubber budget openexr harding quarantine",
        invoke: "Quote (dry_run=true) or dispatch Colab Wave v3.0 burst synthesis behind SanctuaryScrubberGate, BurstBudgetGovernor, and < 3.0 Hz OpenEXR quarantine.",
    },
    ToolHit {
        name: "synth_story_assemble",
        haystack: "story assemble master oklab harding lufs anchor92 exr cmaf hmc epub pdf c2pa qecp-87",
        invoke: "Run cross-shot Oklab harmonization, QAC v1 mix, gate_story_v3 (< 3.0 Hz Harding, -23 LUFS), Anchor92 watermark, 6 delivery masters (EXR, CMAF, 9:16 EXR, .hmc, EPUB 3.3, PDF/X-4), and QECP-87 C2PA 2.1 receipt.",
    },
    ToolHit {
        name: "synth_qprod",
        haystack: "qprod pipeline v1.9 discover specify plan craft accept seal-stream ledger chronicle characterized-form characterized-place weave",
        invoke: "CLI: synth qprod init|status|advance|accept|seal (JSON: dispatch_qprod_pipeline_json). 9-stage v1.9 pipeline (DISCOVER -> SEAL-STREAM) for Characterized Form, Characterized Place, Chronicle & Weave.",
    },
    ToolHit {
        name: "synth_cook_dag",
        haystack: "cook-dag cook_dag svt dag ktx2 exr h0 h6 udim material hmc",
        invoke: "CLI: synth cook-dag --hmc FILE --tier H0..H6 [--emit-ktx2 N] [--emit-exr] [--out DIR]. Cooks Master .hmc procedural material DAGs on demand without mutating the Master.",
    },
    ToolHit {
        name: "synth_upgrade_assets",
        haystack: "upgrade-assets upgrade_assets migrate legacy 10d hmc m64 q42 n3 qar ktx2 flora lod ontological",
        invoke: "CLI: synth upgrade-assets --root DIR [--dry-run] [--subject-domain living-taxon|manufactured-property] [--archive-dir DIR]. Upgrades legacy assets with .qar backups and OntologicalIndex verification.",
    },
    ToolHit {
        name: "synth_build_cotter_watercourse",
        haystack: "build-cotter-watercourse cotter river watercourse hmc m64 hydrology optics catchment",
        invoke: "CLI: synth build-cotter-watercourse --out-hmc FILE [--out-catchment-m64 FILE] [--hydrology-q42 FILE] [--water-optics-emf FILE]. Emits deterministic 610 m Cotter River .hmc and catchment .m64.",
    },
    ToolHit {
        name: "synth_burst_offload",
        haystack: "burst-offload burst_offload qdnf colab workstation h0 h6 derived cache qecp-87",
        invoke: "Read-only Master burst offload bridge (QdnfPeer, ColabBurst A1/A2, LocalWorkstation) preserving bit-identical .hmc/.10d Masters with CNSA 2.0 QECP-87 derived-cache provenance receipts.",
    },
    ToolHit {
        name: "synth_h6_master_export",
        haystack: "h6-master-export h6_master_export exr openexr cmaf harding qac hoa wfs ambisonics tile",
        invoke: "H6-Master exporter: OUT-05 < 3.0 Hz Harding gate, N-tile lossless 16-bit OpenEXR, CMAF manifest, and .qac HOA/WFS spatial audio master with immutable Master SHA-256 verification.",
    },
    ToolHit {
        name: "synth_hero_materials",
        haystack: "hero-materials hero_materials mat5 ktx2 exr mm64 qbdl hmc vertical-slice ecopunk",
        invoke: "32-material hero library loader, fail-closed MAT5 validator, and procedural DAG / tiled KTX2 / EXR16 / MM64 / .10d / QBDL v1 .hmc vertical-slice compiler (asset_production_vibe::hero_materials).",
    },
    ToolHit {
        name: "synth_auto_realism",
        haystack: "auto-realism auto_realism realism pbr normal roughness ao gtao pcss sss subsurface caustics fresnel fog bloom agx aces foliage eucalyptus gumtree corymbia sclerophyll falcate lanceolate pendulous glaucous liquidambar cutout alpha mask double-sided wind fungi fungus mushroom mycelium sporocarp bioluminescence omphalotus mycena trametes lichen usnea bryophyte moss sphagnum fern dicksonia conifer pine succulent carpobrotus kelp macrocystis seagrass deciduous oak rainforest monstera bamboo grass palm",
        invoke: "Zero-prompt 36-technique PBR/spectral/cinematography & 11-guild biosphere foliage/fungi pipeline (enrich, list_techniques, recommend_rig, inspect_biosphere, inspect_sclerophyll). Covers Australian sclerophylls, deciduous, rainforest, conifers, ferns, monocots, succulents, bryophytes, lichens, kelp, and fungi (non-chlorophyll chitin-glucan BSSRDF + bioluminescence). Replaces ACES with AgX.",
    },
];

pub(super) const NOTES: &[Note] = &[
    Note {
        tokens: &["auto-realism", "realism", "pbr", "agx", "aces", "caustics", "fog", "bloom", "sss", "eucalyptus", "gumtree", "foliage", "sclerophyll", "liquidambar", "falcate", "fungi", "fungus", "mushroom", "mycelium", "bioluminescence", "lichen", "bryophyte", "moss", "fern", "conifer", "kelp", "succulent", "deciduous", "rainforest"],
        text: "synth_auto_realism (CLI: synth auto-realism) applies all 36 zero-prompt PBR/spectral/cinematography and 11-guild biosphere foliage/flora/fungi/lichen/bryophyte/kelp techniques (alpha-cutout RGB-dilated sprigs, double-sided foliage, spherical-blended normals, anti-Liquidambar guard, non-chlorophyll chitin-glucan fungal BSSRDF + bioluminescence, and AgX over ACES).",
    },
    Note {
        tokens: &["runtime", "play", "player", "visitor", "host"],
        text: "Synth is the development tool. QualiaPortal plus the world host play produced HMC/Q42. Do not mint a per-scene Rust file.",
    },
    Note {
        tokens: &["hmc", "drop", "external", "add-asset", "add_asset", "scene"],
        text: "Add scene assets as external HMC / .10d / .q42 files. The host does not rebuild when a new container lands.",
    },
    Note {
        tokens: &["osm", "gis", "dem", "stac", "map", "openstreetmap"],
        text: "Produce-time GIS is hypermedia.geodesy.* and hypermedia.locus.transcode_geospatial_vector. Live OSM/DEM/STAC ingest is opt-in later via synth_jobs and bookmarks kind=gis.",
    },
    Note {
        tokens: &["n3", "turtle", "ttl", "sparql", "q42", "ontology", "shacl", "n3logic"],
        text: "Author logic as N3 (N3Logic + SHACL). synth_compile_q42 seals .q42. query_sparql runs over admitted Q42 ontologies. There is no public SPARQL HTTP server.",
    },
    Note {
        tokens: &["godot", "blender", "unity", "unreal"],
        text: "Those names are not product brands in this tree. The matching work is QualiaDB, Etalon, and Hypermedia morphisms invoked from Synth.",
    },
    Note {
        tokens: &["xpbd", "physics", "nla", "ik", "navmesh", "camera", "input"],
        text: "Kinetics, layout, and Camera3D compile live as catalog morphisms. Invoke them with capability.invoke inside synth_produce_present.",
    },
    Note {
        tokens: &["antigravity", "gemini", "codex", "grok", "client", "mcp", "agents", "category"],
        text: "Adapters: vendor/grok, vendor/codex, vendor/antigravity. Antigravity IDE reads .agents/mcp_config.json and ~/.gemini/config/mcp_config.json. Canonical contract is AGENTS.md; GEMINI.md is the always-on digest. Category tables live in agent-instructions/<category>.md.",
    },
    Note {
        tokens: &["colab", "trellis", "trellis2", "ovoxel", "a100", "l4", "burst"],
        text: "Heavy 24GB+ VRAM / 83GB High-RAM jobs (microsoft/TRELLIS.2-4B O-Voxel 3D + 4K PBR and multi-GB ontology .q42 compilation) run via synth_colab (CLI: synth colab) over HTTPS tunnel or Google Drive queue, automatically sealing Holographic .10d v2 (HOLO 0x0306) and .q42 volumes locally.",
    },
    Note {
        tokens: &["workspace", "clean", "garbage", "backup", "runs", "output"],
        text: "Configure an external production root (e.g. C:\\synth-output) with synth_workspace action=set_root (CLI: synth workspace set-root C:\\synth-output --sync-clients). Pass project=<slug> on synth_produce_present to organize outputs under projects/<project>/runs/<run-id>/{artifacts,previews,receipts,scratch}.",
    },
    Note {
        tokens: &["story", "fountain", "fdx", "bible", "previs", "assemble", "c2pa"],
        text: "Multi-scene storytelling runs via `synth story` / `synth_story_*` (`init`, `ingest`, `adapt_audience`, `bible`, `script`, `previs`, `burst`, `assemble`) with 1/705,600,000 s flick timebase, QECP-87 consent/C2PA 2.1 receipts, and < 3.0 Hz Harding safety.",
    },
    Note {
        tokens: &["qprod", "v1.9", "discover", "specify", "plan", "seal-stream", "chronicle", "weave"],
        text: "`synth qprod` implements the v1.9 9-stage production pipeline (`DISCOVER` -> `SEAL-STREAM`: init, status, advance, accept, seal) for Characterized Form (STEM-E), Characterized Place (STEP), Chronicle (HMC), and Weave (CTH).",
    },
    Note {
        tokens: &["burst_offload", "burst-offload", "h6_master_export", "h6-master-export", "harding", "exr", "cmaf", "qac", "hoa", "wfs"],
        text: "`synth_burst_offload` dispatches read-only burst jobs with QECP-87 receipts without mutating Masters; `synth_h6_master_export` emits OUT-05 < 3.0 Hz `harding`-gated N-tile 16-bit `exr`, `cmaf` manifests, and `.qac` `hoa`/`wfs` spatial audio masters.",
    },
    Note {
        tokens: &["hero_materials", "hero-materials", "upgrade_assets", "upgrade-assets", "cook_dag", "cook-dag", "qar", "ktx2"],
        text: "`synth_hero_materials` compiles validated 32-material MAT5 libraries to KTX2/EXR16/MM64/.hmc; `synth_cook_dag` cooks Master .hmc DAG tiles at H0..H6 on demand; `synth_upgrade_assets` batch-migrates legacy assets with .qar backups and OntologicalIndex verification.",
    },
];
