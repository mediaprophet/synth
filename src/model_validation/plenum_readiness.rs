// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::PLENUM_ASSET_SCHEMA_V2;
use serde_json::{json, Value};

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
    let is_sessile_biosphere =
        matches!(asset_class, "flora" | "fungi" | "lichen" | "bryophyte" | "kelp");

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
    let l1_2 = non_empty_arr(ch.and_then(|v| v.get("simple"))) || has_na_reason(ch);
    let vp = l1.and_then(|v| v.get("visibility_proxies"));
    let l1_3 = non_empty_str(vp.and_then(|v| v.get("shadow_proxy")))
        && vp.and_then(|v| v.get("sdf_gi_volume")).is_some()
        && (asset_class != "prop_structure"
            || non_empty_str(vp.and_then(|v| v.get("occlusion_blocker")))
            || has_na_reason(vp));
    let l1_4 = l1
        .and_then(|v| v.get("bounding_sphere_m"))
        .and_then(Value::as_f64)
        .map(|r| r > 0.0)
        .unwrap_or(false)
        && l1.and_then(|v| v.get("aabb_min_m")).is_some()
        && l1.and_then(|v| v.get("aabb_max_m")).is_some()
        && l1.and_then(|v| v.get("streaming")).is_some();
    let l1_report = eval_layer(vec![
        ("L1.1", l1_1, true, "Missing HOLO 0x0306, LOD0/LOD1/LOD2, or IMPO impostor profile", "hypermedia.manifold.compile_10d_pbr"),
        ("L1.2", l1_2, !is_sessile_biosphere, "Missing simple/complex collision hulls (or explicit not_applicable_reason)", "hypermedia.physics.build_collision_hull"),
        ("L1.3", l1_3, true, "Missing shadow proxy, SDF/GI volume, or occlusion blocker for structure", "hypermedia.manifold.compile_10d_pbr"),
        ("L1.4", l1_4, true, "Missing positive bounding_sphere_m, AABB, or streaming metadata", "qualia.topology.harbour_gtop_geometry_graphs"),
    ]);

    // Layer 2: Physical Properties, Matter & Destructibility
    let l2 = manifest.get("physics_matter");
    let dyn_v = l2.and_then(|v| v.get("dynamics"));
    let l2_1 = asset_class == "terrain_zone"
        || (dyn_v
            .and_then(|v| v.get("mass_kg"))
            .and_then(Value::as_f64)
            .map(|m| m > 0.0)
            .unwrap_or(false)
            && dyn_v.and_then(|v| v.get("friction_static")).is_some());
    let l2_2 = non_empty_arr(l2.and_then(|v| v.get("surface_materials")));
    let frac = l2.and_then(|v| v.get("fracture_destructibility"));
    let l2_3 = frac
        .and_then(|v| v.get("destructible"))
        .and_then(Value::as_bool)
        == Some(true)
        || has_na_reason(frac);
    let thermo = l2.and_then(|v| v.get("thermodynamics_weathering"));
    let l2_4 = thermo.is_some()
        && (thermo.and_then(|v| v.get("thermal_emission_c")).is_some()
            || thermo.and_then(|v| v.get("ignition_temp_c")).is_some()
            || has_na_reason(thermo));
    let l2_report = eval_layer(vec![
        ("L2.1", l2_1, !is_sessile_biosphere, "Missing rigid/soft-body dynamics (mass_kg > 0, friction)", "hypermedia.physics.compile_rigid_body"),
        ("L2.2", l2_2, true, "Missing physical surface material tags (traction/footstep/impact lookup)", "hypermedia.surface.compile_bsdf_graph"),
        ("L2.3", l2_3, asset_class == "prop_structure" || asset_class == "fauna", "Missing fracture hierarchy or explicit not_applicable_reason", "hypermedia.physics.fracture_voronoi"),
        ("L2.4", l2_4, true, "Missing thermodynamics/weathering profile (thermal_emission_c / ignition_temp_c)", "hypermedia.electromagnetics.compile_emf"),
    ]);

    // Layer 3: Kinematics, Animation & Procedural Motion
    let l3 = manifest.get("kinematics_animation");
    let rig = l3.and_then(|v| v.get("rig"));
    let needs_rig = matches!(asset_class, "fauna" | "vehicle");
    let l3_1 = if needs_rig {
        rig.and_then(|v| v.get("joint_count"))
            .and_then(Value::as_u64)
            .unwrap_or(0)
            > 0
            && non_empty_str(rig.and_then(|v| v.get("section")))
    } else if is_sessile_biosphere {
        let sec = l3.and_then(|v| v.get("secondary_motion"));
        sec.and_then(|v| v.get("wind_hierarchy_vcol")).is_some()
            || sec.and_then(|v| v.get("hyphal_turgor_motion")).is_some()
            || rig
                .and_then(|v| v.get("joint_count"))
                .and_then(Value::as_u64)
                .unwrap_or(0)
                > 0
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
    let clips = l3
        .and_then(|v| v.get("state_graph"))
        .and_then(|v| v.get("clips"))
        .and_then(Value::as_object);
    let l3_3 = if needs_rig {
        clips
            .map(|m| {
                !m.is_empty()
                    && m.values().all(|c| {
                        c.get("duration_s")
                            .and_then(Value::as_f64)
                            .map(|d| d > 0.0)
                            .unwrap_or(false)
                            && c.get("propulsion_window").is_some()
                    })
            })
            .unwrap_or(false)
    } else {
        true
    };
    let l3_report = eval_layer(vec![
        ("L3.1", l3_1, needs_rig || is_sessile_biosphere, "Missing SKL1/SKL2 rig (fauna/vehicle), wind hierarchy (flora/kelp), or hyphal_turgor_motion (fungi/lichen/bryophyte)", "hypermedia.kinetics.compile_skl2_rig"),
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
        ("L4.3", l4_3, !is_sessile_biosphere, "Missing NavMesh carving / traversal cost markup", "hypermedia.navmesh.compile_obstacle_markup"),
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
    let l5_3 = non_empty_str(nv.and_then(|v| v.get("emf_entry"))) || has_na_reason(nv);
    let l5_report = eval_layer(vec![
        ("L5.1", l5_1, true, "Missing PBR/spectral maps (albedo/normal/orm) or overlay_receivers", "hypermedia.surface.pack_pbr_set"),
        ("L5.2", l5_2, !is_sessile_biosphere, "Missing .qac audio cues or acoustic material coefficients", "hypermedia.acoustics.encode_aac"),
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
        ("L6.1", l6_1, asset_class == "fauna" || is_sessile_biosphere || asset_class == "terrain_zone", "Missing serialization delta fields or ecology_lifecycle rules", "qualia.ontology.compile_q42"),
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
