# Webizen 13-Year World, Companion, Fleet & Biosphere Expansion — Grok Swarm Design Contract (Rev 2)

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (`CC-BY-NC-ND-4.0`) + Permissive Commons Human-Rights Governance (`UDHR Art. 27(2)` / `ICESCR Art. 15(1)(c)`).

---

## 1. Strict 1-Model-Per-Directory Placement & Domain Rules (`DOM-AX-1`)

Every single model produced by this swarm MUST be placed in **its own dedicated, self-contained standalone directory** in the canonical domain repository root—ready to become its own independent Git repository so building stakeholders, universities, showground trusts, or domain stewards can take custodial ownership of their specific model without entangling any other model:

1. **Manufactured / Constructed Models (`domain: "made_world"`):**
   - **Exact Path:** `C:\github\poiesis\<model-slug>\` (maps 1:1 to `https://github.com/qualia-poiesis/<model-slug>`).
   - **One Model = One Directory:** Every distinct building (e.g., `state-library-victoria` vs. `rmit-swanston-academic-building`; `brisbane-convention-exhibition-centre` vs. `qut-gardens-point-stem-hub`), bridge (`commonwealth-avenue-bridge-canberra` vs. `kings-avenue-bridge-canberra`), transit vehicle (`canberra-metro-lrv-tram` vs. `canberra-metro-station-platform`), personal car, showground building archetype, regional showground assembly, and highway corridor gets **its own separate `C:\github\poiesis\<model-slug>\` folder**.
   - **Zero Biological or Natural Terrain Geometry (`DOM-AX-1`):** Never bake trees, grass, hens, sheep, crops, rivers, or natural terrain into a `poiesis` model. Expose `AREF` planting/stocking sockets (`poiesis:hasPlantingSocket` / `poiesis:hasStockingSocket`) pointing to `https://ecopunk.org/entity/taxa/<species-slug>`.
2. **Living Organisms & Natural Terrains/Waters (`domain: "biosphere"`):**
   - **Exact Path:** `C:\github\eco-intent\<model-slug>\` (maps 1:1 to `https://github.com/intenteco/<model-slug>`).
   - **One Taxon or Natural Landform = One Directory:** Buddy (`canis-lupus-familiaris-border-collie`), every wild animal, bird, insect, reptile, frog, fish, tree, palm, wildflower, fungus, natural biome terrain (`*-terrain`), and natural water body (`*-water` / `*-river` / `*-estuary` / `*-swell`) gets **its own separate `C:\github\eco-intent\<model-slug>\` folder**.
   - **Pure-Asset Cleanliness:** Zero `.py`, `.ps1`, `.js`, `.ts`, `.rs`, or `.toml` scripts may ever exist inside `C:\github\eco-intent\**`. All helper/generator scripts live exclusively under `C:\github\synth\scripts\world-expansion\`.
3. **Never Leave Models in Scratch Output Folders:**
   - `synth.exe produce` uses create-only staging folders (`C:\github\synth\target-prod\runs\<unique-stamp>` or `<repo>\.synth\stage`), and **MUST install the complete sealed package (`dist/`, `source/`, `ontology/`, `dossier/`, `previews/`, `manifest.q42.yaml`, `plenum-manifest.json`, `synth.project.json`, `README.md`, `.gitignore`) directly into `<repo-root>\<model-slug>\`**, cleaning up temporary `.synth\stage` directories afterward.
4. **Hard Non-Collision, Process & Privacy Guards:**
   - Never touch `C:\github\webizen-website\**`, `C:\github\synth\src\**`, `C:\github\synth\Cargo.*`, `C:\github\synth\target\**`, `C:\github\synth\target-studio\**`, `C:\github\hypermedia-production\**`, `C:\github\qualiaDB\**`, `C:\github\etalon\**`, `C:\github\anatomy\**`, `C:\github\eco-intent\homo-sapiens\**`, or any of the `131` pre-existing `poiesis`/`eco-intent` folders.
   - Never kill `world_server.py` (`8800`/`4173`) or `target-studio\debug\synth.exe`. Always use `C:\github\synth\target-prod\debug\synth.exe` and MCP `synth__synth_*` (`synth-mcp-04123.exe`, `0.0.41.23`, `1,186` morphisms).
   - Never copy or leak `Timeline.json`, Google `placeId` strings (`ChIJ...`), `HOME`, `INFERRED_HOME`, `INFERRED_WORK`, or private residential coordinates.
   - Never write prohibited S-word autonomy/supremacy terms (`s*vereign` / `self-s*vereign`); use human-rights vocabulary (**human rights, human dignity, human agency, natural person, moral rights, custodianship, selfhood, Permissive Commons**).
   - Do not run `git commit`, `git push`, or `gh repo create`.

---

## 2. Underlying Geometry & Topology Prerequisites (So Animations & Triggers Work Properly)

An animation rig or trigger is useless if the underlying mesh is a monolithic unarticulated block or lacks edge loops at bending joints. Every `source/<slug>.vibe` MUST construct articulated multi-part geometry via `hypermedia.manifold.sweep_assembly_profile` (`parts: [{ key, mesh, parent?, semantic_id, color, roughness, metallic, shading }]`) satisfying:

1. **Basal Ground Contact (`y = 0.0 m`) & Canonical Axes:** `+Y` up, `+Z` forward, SI metres (`1:1` real-world dimensions from `trait-cache` / architectural footprints), lowest tire/paw/foot/plinth resting flush on `y = 0.0 m` (`pivot_convention: "base_centered_ground_contact"`).
2. **Articulated Sub-Part Separation & Joint Edge Loops by Asset Class:**
   - **Vehicles (`306 Cabriolet`, `1996 Liberty`, `2006 XC70`, `2009 A4 Avant`, `Canberra Metro LRV`):** Separate sub-parts for `chassis_body`, `wheel_fl`, `wheel_fr`, `wheel_rl`, `wheel_rr` (centered on axle spin pivots), `steer_knuckle_fl/fr`, `door_fl/fr` (+ `door_rl/rr` on wagons/LRV), `tailgate_or_boot`, `interior_seats_and_dash`, `headlamp_taillamp_lenses`, and on `peugeot-306-cabriolet-red`: `convertible_hood_frame`, `convertible_fabric_top`, and `tonneau_cover` so the roof folds cleanly into the rear deck!
   - **Buildings, Convention Centres, Universities & Showground Structures:** Separate `foundation_plinth` (`y = 0.0 m`), `structural_shell` with real walk-in doorways/foyers/stairwells (`qualia.openworld.compose_enterable_interior_exterior_portals`), `entry_door_leaf_l/r` (or roller door / boom-gate arm / cable-ferry ramp on hinge pivots), `roof_canopy_or_spire`, and `utility_or_planter_sockets`.
   - **Buddy (`canis-lupus-familiaris-border-collie`) & Vertebrates:** Contiguous 5-layer anatomical regions (`pelvis`, `abdomen_ribcage`, `cervical_neck`, `cranium`, `mandible_jaw_tongue`, `ear_pinna_l/r`, 4 segmented limbs `scapula/hip -> upper -> lower -> carpus/tarsus -> paw` at `y = 0.0 m`, multi-segment `caudal_tail`) lofted with `>= 3` cross-section rings across every joint bend zone so `SKL1`/`SKL2` skinning never pinches during `BuddyHerdingCrouch` or saltatorial hopping.
   - **Insects, Spiders & Crustaceans:** Separate `head_capsule` (`antenna_l/r`, `mandible_l/r`), `thorax_mesosoma`, `abdomen_metasoma`, articulated `coxa -> femur -> tibia -> tarsus` leg chains (`6` legs hexapods, `8` arachnids, `10 + chelae` crustaceans), and `forewing_l/r` + `hindwing_l/r` pivoted at thoracic wing hinges (`step_arthropod_gait_and_cuticle_emf`).
   - **Flora & Bioluminescent Fungi:** Separate subterranean `taproot_and_lateral_roots` (`y <= 0.0 m`), `root_collar` (`y = 0.0 m`, plus `PO:0009008` graft collar where applicable), `trunk_and_boughs` (`weld_multibranch_sdf_collar_junction`), and **oriented 3D terminal foliar sprays** (`step_fspm_vascular_and_leaf` with explicit 3D `rotations` + `cluster_foliage_aggregate_lods` Two-Tier `AREF`/`INST` — never unrotated `realize_instances` leaf soup!).

---

## 3. Exact Verified Synth `0.0.41.23` Morphism Pipeline (Rigging, Clips, IK, Morphs, Triggers, Audio & GTOP)

Reference working exemplars read-only: `C:\github\poiesis\website\tools\upgrade_all_poiesis.py` and `C:\github\synth\scripts\biosphere-pipeline\{upgrade_fauna_and_terrain.py,upgrade_woody_and_grafted_flora.py}`. Every `source/<slug>.vibe` MUST execute this verified morphism chain inside `synth_produce_present` / `synth.exe produce`:

| Stage | Exact Synth `0.0.41.23` Morphism ID | Required Purpose & Sealed Binary Output |
| :--- | :--- | :--- |
| **1. UV, MikkT & BSDF PBR** | `hypermedia.surface.unwrap_slim` → `hypermedia.surface.compute_mikktspace` → `hypermedia.surface.synthesize_maps` + `pack_pbr_set` → `hypermedia.surface.compile_bsdf_graph` (`closure: "principled_v2"`, `coat_weight` for vehicle clearcoat, `thin_film_nm` for iridescent beetles/butterflies) → `hypermedia.manifold.compile_10d_pbr` (`topology: true`, `spatial_index: true`) | Seals `UV01` (`SectionType=14`), `MAT4` (`SectionType=13`), `HOLO` (`0x0306`), `MSTR` (`0x0304`), and `CBLD` (`0x0305`). |
| **2. `SKL2` Kinematic Joint Tree** | `hypermedia.kinetics.compile_skl2_rig` (`source`, `joints: [{ iri, parent?, swing_twist_rad, solver_regime, bone_length_m, segment_mass_kg, epistemic_tier, confidence_q8 }]`) + class helpers `rig_biomechanical_archetype` / `step_arthropod_gait_and_cuticle_emf` | Seals `SKL2` (`SectionType=16`) joint limits, masses, and dual-quaternion rest frames. |
| **3. `SKL1` Skinning + `MRP1` Morphs** | `hypermedia.kinetics.bind_skin_and_morphs` (`source`, `rig`, `binds`, `method: "envelope"\|"heat_diffusion"`, `falloff_m`, `actor_group_iri`, `context_iri`, `morph_targets: [{ iri, deltas: [{ vertex, position_m }] }]`) | Seals per-vertex `JOINTS_0`/`WEIGHTS_0` (`sum = 1.0`) + `MRP1` (`0x0201`) sparse morph targets (breathing, smile/pant, grazing, tire squat, canopy browse, bough deflection). |
| **4. Clips, Blendspaces, IK & XPBD** | `hypermedia.kinetics.interpolate_keyframes` + `evaluate_nla_channelbag` + `evaluate_absm_blendspace` + `solve_two_bone_ik` / `solve_multibody_dca_ik` + `step_island_xpbd` + `interpolate_motor_fti` + `step_cartoon_kinetics` | Evaluates multi-clip NLA trajectories, 2D locomotion blendspaces, paw/foot/subterranean-root IK, XPBD physics, and phenotype/toon spring variants. |
| **5. `SSM1` Variants + `EONT` Binary Triggers** | `qualia.manifold.compile_ssm1_and_eont_affordances` (`source`, `taxon_iri`, `envelope`, `frame_mass_kg`, `phenotypes`, `mode_count`, `affordances: [{ action_iri, anchor_joint_iri, capability_iri, topic_iri, category }]`, `developmental_keyframes`) + `qualia.twin.evaluate_ethogram_and_entity_affordance` | Seals `SSM1` PCA variation + `EONT` (`SectionType=17`, 48-byte `AffordanceBinaryRecord` event triggers, topics & capability gates) + tiny-LLM tool projection. |
| **6. `GTOP` Spatial Sockets & Portals** | `qualia.topology.harbour_gtop_geometry_graphs` (`source`, `geometry_iri`, `metric_regime: "Euclidean"`, `graphs: [{ graph_iri, role: "SemanticOverlay", morphology: "DirectedMultigraph", anchors, edges }]`) | Seals `*-gtop.q42` (`0x0300`) semantic docking sockets, walk-in portals, clearances, and road lane/swale/bridge cells. |
| **7. `LOD0..LOD2` + `IMPO` Impostor** | `hypermedia.manifold.simplify` (`lod1`, `lod2`) + `compile_10d_pbr` + `hypermedia.manifold.build_cluster_dag_and_impostor` / `bake_raytraced_emf_impostor_10d` | Seals `dist/lods/lod0.10d`, `lod1.10d`, `lod2.10d` + hemi-octahedral horizon impostor (`IMPO v2`). |
| **8. Spatial Audio (`.qac`)** | `hypermedia.acoustics.synthesize_tone` → `filter_biquad` → `mix_tracks` → `hypermedia.acoustics.encode_aac` (`dist/<slug>-call.qac` or `dist/<slug>-cue.qac`) | Synthesizes species calls, cicada tymbals, frog bonks, Buddy's bark/pant, engine/soft-top/tram/door cues (`AcousticSPLCap` compliant). |
| **9. Spectral `.emf` & Strata `.m64`** | `hypermedia.electromagnetics.synthesize_prospect_leaf_emf` (flora) + `compile_emf` + `render_spectral_slice` + `hypermedia.geodesy.compile_m64` (`record_mode: "strata"`) | Seals thermal/bioelectric/PROSPECT/iridescent `.emf` (`Q42EMF64`) and 6-layer SLGA soil/bedrock/material `.m64`. |
| **10. Runtime `.vibe` / `"VBC1"` & `.q42`** | `synth compile --format n3` (`index.q42`, `taxon.q42`/`artefact.q42`) + `source/actuation.vibe` (+ `qualia.vibe.decompile_merge_and_legislate_cof` `op: "compile_vibe_bytecode"` for `"VBC1"` check) | Seals reactive `SLG-VM` N3Logic rules + runtime actor state machine (`on_spawn`, `on_tick`, `on_trigger`, `on_macro`, `summarize_observation`). |

---

## 4. Required Animations, Triggers, Morphs & Sockets by Asset Class

Every asset's `plenum-manifest.json` (`hmc-asset-schema/v2`), `EONT` affordance table, and `source/actuation.vibe` MUST wire the class-specific animations and triggers below:

1. **Buddy (`canis-lupus-familiaris-border-collie`):**
   - *Clips (`state_graph.clips`):* `buddy_herding_crouch` ("The Eye" flat-elbow stalk from Photo 1), `buddy_golden_hour_smile` (relaxed happy pant + high curved tail from Photo 2), `idle_alert_ear_perk`, `walk_sniff`, `attentive_trail_trot` (with head look-back toward explorer), `cabriolet_shotgun_ride`, `wagon_bay_perch`, `camp_chair_curl_rest`.
   - *Morphs (`MRP1`):* `morph_respiratory_ribcage`, `morph_happy_open_mouth_pant`, `morph_focused_herding_gaze`.
   - *Triggers & Events (`EONT` + `actuation.vibe`):* `OnExplorerMove` (follow/lead with proxemics check-back), `OnVehicleEnter` (snap to `socket_passenger_buddy` in 306 Cabriolet or `socket_wagon_dog_bay` in Liberty/XC70/A4 Avant), `OnCampDeployed` (settle beside camp chair), `OnWildlifeProximity` (drop into peaceful `buddy_herding_crouch` observation at safe distance — `non_violent: true`).
2. **Personal Vehicles (`306 Cabriolet`, `1996 Liberty`, `2006 XC70`, `2009 A4 Avant`) & `Canberra Metro LRV`:**
   - *Clips & `SKL2` DOFs:* `wheel_spin_forward`, `steer_ackermann_left_right`, `suspension_jounce_rebound`, `driver_door_open_close`, `tailgate_open_close`, plus **`convertible_soft_top_fold_unfold`** (on `peugeot-306-cabriolet-red`) and **`lrv_boarding_doors_slide`** (on `canberra-metro-lrv-tram`).
   - *Morphs (`MRP1`):* `morph_tire_contact_bulge`, `morph_suspension_tow_squat`.
   - *Sockets (`GTOP` + `plenum-manifest.json`):* `socket_driver_tim_v4`, `socket_passenger_buddy`, `socket_wagon_dog_bay` (wagons), `socket_tow_hitch` (`XC70`, `A4 Avant`, `Liberty`), `socket_roof_rack`.
   - *Triggers (`EONT`):* `trig_enter_drive` (`F`), `trig_toggle_soft_top_or_tailgate` (`K`), `trig_couple_trailer_hitch` (`H`), `OnTimeOfDayChanged` (headlights/DRLs/taillights emissive toggle), `OnWildlifeAhead` (peaceful speed-yield cue).
3. **Civic, University & Conference Landmarks + Showground Buildings:**
   - *Clips:* `entry_portal_doors_open_close`, `ventilation_or_sun_louvre_track`, plus landmark-specific clips (`flagmast_breeze_sway` on APH, `breakfast_hall_open` on Early Morning Centre, `boom_gate_raise` on caravan park office, `cable_ferry_ramp_lower` on Daintree ferry, `water_jet_plume_pulse` on Captain Cook Jet).
   - *Triggers & Sockets:* `trig_portal_enter_interior` (walk-in foyer/hall transition), `trig_inspect_stewardship_charter` (displays 4-profile `.q42` Custodianship Charter & `REQ-CIVICS-001` civic vs. civics provenance), `trig_story_capsule_anchor` (`socket_story_plaque_or_table` for deferred W3C/email RDF stories), `socket_planting_aref` (`DOM-AX-1`), and `HistoricalEpochClock` (`valid_from_year` / `valid_to_year`).
4. **Wild Mammals, Birds, Reptiles, Frogs, Fish & Arthropods (`136` Species):**
   - *Clips:* `rest_alert` (breathing + ear/head micro-gaze), `locomote_walk_or_crawl` (with `propulsion_window` & `stride_m`), `locomote_active` (saltatorial bound / wing-beat flight / lateral undulation swim / hexapod tripod sprint), `forage_graze_or_pollinate`, `vocalize_or_display` (coupled to `.qac` notify events, e.g. Lyrebird tail fan, Peacock Spider opisthosoma fan, Frilled-neck frill flare, Echidna defensive curl, Cicada tymbal pulse).
   - *Triggers (`EONT` + `SLG-VM` N3Logic):* `trig_proximity_wake` (`25–35 m`), `OnVehicleProximity` (non-violent safe road-shoulder yield), `OnHerbivoreGraze` / `OnFlowerPollinate` / `OnBoughPerch` (cross-entity `.q42` ecological coupling), `OnTimeOfDayChanged` (diurnal vs. crepuscular vs. nocturnal activity schedule), `OnInspectSpecimen` (opens empirical ALA/BioPortal `taxon.q42` card).
5. **Trees, Palms, Mangroves, Wildflowers & Bioluminescent Fungi (`28` Species) + Terrains/Corridors:**
   - *Clips & `SKL2` IK:* `wind_canopy_sway_hierarchy` (coupled to `sway_hz`), `subterranean_root_slope_ik_clamp` (clamping `taproot` & `lateral_root` joints between `h_terrain(x,z)` and `.m64` `h_bedrock(x,z)`), `bough_perch_dip_recovery`, `walk_through_foliage_parting`.
   - *Morphs (`MRP1`):* `morph_seasonal_anthesis_bloom`, `morph_browsed_defoliation_regrowth`, `morph_epicormic_postfire_resprout` (eucalypts).
   - *Triggers:* `OnActorOverlapFoliage` (viscoelastic culm/frond parting), `OnSeasonOrEpochChanged` (wattle/bluebell/waratah bloom, snow accumulation mask, *Omphalotus* nocturnal `530 nm` bioluminescent `.emf` glow!).

---

## 5. Canonical Standalone Directory Tree & Verification Gate

Every standalone model directory (`C:\github\poiesis\<slug>\` or `C:\github\eco-intent\<slug>\`) MUST contain:
- `.gitignore`, `README.md`, `manifest.q42.yaml` (`L0`–`L6_QuantumPhysics`, `export_ai_tools: true`), `plenum-manifest.json` (`hmc-asset-schema/v2`), `synth.project.json`
- `dossier/claims.json` (`enforcement_mode: "advisory"`, `human_review_status: "unreviewed_publish_as_is"`)
- `ontology/{index.n3, shapes.shacl.ttl, taxon.n3 | artefact.n3}`
- `source/{<slug>.vibe, actuation.vibe}`
- `dist/{<slug>.hmc (< 24 MiB), <slug>-pbr.10d, lods/lod0.10d, lods/lod1.10d, lods/lod2.10d, <slug>-gtop.q42, <slug>-field.emf, <slug>-material.m64 | -substrate.m64, index.q42, taxon.q42 | artefact.q42, *.qac, surface-*.png | pelage-*.png, turnaround.png, blueprint.svg}`
- `previews/{front-view-assumed.png, side-view-assumed.png, three-quarter-view-assumed.png, turnaround.png, blueprint.svg, review-receipt.json}` — **all visually inspected via `read_file` by both implementer and independent reviewer!**
