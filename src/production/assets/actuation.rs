// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Host-side actuation alias table and deterministic `AssetHost` dispatch mirroring
//! `asset_production_vibe::actuation_aliases` so `synth` resolves and executes all 39
//! `poiesis` (`23`) and `eco-intent` (`16`) `source/actuation.vibe` capability IDs immediately,
//! even before `Cargo.toml`'s git revision of `asset-production-vibe` is bumped.

use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;
use vibe::Value;

/// All 39 `(actuation_alias_id, canonical_morphism_id)` bindings (`23` `poiesis` + `16` `eco-intent`).
pub const ACTUATION_ALIASES: &[(&str, &str)] = &[
    // --- poiesis (23 actuation capability aliases) ---
    ("hypermedia.kinetics.evaluate_humanoid_stride", "hypermedia.kinetics.step_kinematic_character_3d"),
    ("qualia.civics.evaluate_showground_precinct", "qualia.urbanism.analyze_space_syntax_isovist_and_walkability"),
    ("qualia.geodesy.evaluate_corridor_profile", "qualia.geospatial.synthesize_corridor_and_isogloss"),
    ("qualia.architecture.evaluate_civic_landmark", "hypermedia.manifold.compile_bim_ifc4"),
    ("qualia.heritage.evaluate_conservation_state", "hypermedia.surface.simulate_weathering_and_wear"),
    ("civics.architecture.facility_state", "qualia.twin.ground_twin_state_from_sparse_field_telemetry"),
    ("civics.infrastructure.telemetry", "qualia.infrastructure.monitor_bridge_dam_structural_health_twin"),
    ("civics.process.skid_telemetry", "hypermedia.control.bridge_iec61131_plc_and_ros2_hil"),
    ("civics.commons.utility_state", "hypermedia.infrastructure.solve_hydraulic_pipe_and_stormwater"),
    ("civics.energy.dispatch_state", "qualia.infrastructure.solve_microgrid_and_lca_commons"),
    ("civics.culture.exhibit_state", "qualia.twin.project_multi_standpoint_epistemic_twin_views"),
    ("civics.telemetry.node_state", "qualia.twin.evaluate_ethogram_and_entity_affordance"),
    ("civics.commons.cultivation_state", "qualia.agronomy.simulate_syntropic_agroforestry_and_crop_rotation"),
    ("poiesis.vehicle.evaluate_ackermann_drive", "hypermedia.kinetics.simulate_wheeled_raycast_and_pacejka_vehicle"),
    ("poiesis.orbital.evaluate_attitude_solar", "hypermedia.cosmos.solve_orbital_attitude_reaction_wheels_and_thermal"),
    ("poiesis.camper.evaluate_winch_deploy", "hypermedia.kinetics.solve_cad_assembly_mates_and_exploded_bom"),
    ("poiesis.debris.evaluate_tumble_drag", "hypermedia.cosmos.eval_nbody_transfer"),
    ("poiesis.comms.evaluate_array_boresight", "hypermedia.electromagnetics.trace_rf_multipath_and_radar"),
    ("poiesis.exhibit.evaluate_turntable_plinth", "hypermedia.kinetics.solve_multibody_joints"),
    ("poiesis.vessel.evaluate_hydrostatic_haul", "hypermedia.kinetics.simulate_vehicle_aero_hydro_6dof"),
    ("poiesis.eva.evaluate_plss_pressure", "qualia.environment.solve_closed_loop_eclss_mass_thermal_and_shielding_twin"),
    ("poiesis.explorer.evaluate_bipedal_gait", "hypermedia.robotics.solve_centroidal_whole_body_legged_locomotion_mpc"),
    ("poiesis.tram.evaluate_bogie_pantograph", "hypermedia.infrastructure.solve_multimodal_transit_and_crowd"),
    // --- eco-intent (16 actuation capability aliases) ---
    ("biosphere.fauna.step_kinematics", "hypermedia.kinetics.rig_biomechanical_archetype"),
    ("biosphere.flora.step_canopy", "qualia.botany.step_fspm_vascular_and_leaf"),
    ("flora.wind_canopy_step", "qualia.environment.evaluate_orographic_wind_and_canopy_fsi"),
    ("fauna.entomology_flight_step", "qualia.biosphere.step_arthropod_gait_and_cuticle_emf"),
    ("geomorphic.sample_dem_and_soil", "qualia.environment.step_century_soil_carbon_nitrogen_phosphorus"),
    ("geomorphic.sample_dem", "hypermedia.geodesy.sculpt_terrain"),
    ("hydrology.shallow_water_step", "hypermedia.kinetics.solve_shallow_water_25d"),
    ("cosmos.ephemeris_rotation", "hypermedia.cosmos.ephemeris_propagate"),
    ("spaceweather.field_state", "hypermedia.cosmos.step_space_weather_aurora"),
    ("fauna.avian_kinematics_step", "qualia.zoology.solve_comparative_aquatic_aerial_arboreal_fossorial_locomotion"),
    ("fauna.quadruped_gait_step", "qualia.biosphere.step_fauna_cpg_respiration_lwir_and_magnetoreception"),
    ("mycology.spore_hyphal_step", "qualia.biosphere.grow_mycelium_anastomosis_and_bioluminescence"),
    ("biosphere.acoustic.sample_field", "qualia.biosphere.compute_ecoacoustic_soundscape_indices_and_guild_occupancy"),
    ("fauna.macropod_gait_step", "qualia.zoology.compile_comparative_bauplan_and_ontogenetic_allometry"),
    ("fauna.monotreme_swim_step", "qualia.zoology.step_kooijman_dynamic_energy_budget_life_history"),
    ("humanoid.bipedal_gait_step", "hypermedia.kinetics.compile_skl2_rig"),
];

fn alias_map() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| ACTUATION_ALIASES.iter().copied().collect())
}

pub fn resolve_actuation_alias(id: &str) -> Option<&'static str> {
    alias_map().get(id).copied()
}

pub fn aliases_for_canonical(canonical_id: &str) -> impl Iterator<Item = &'static str> + '_ {
    ACTUATION_ALIASES
        .iter()
        .filter(move |&&(_, canon)| canon == canonical_id)
        .map(|&(alias, _)| alias)
}

fn validate_key_ident(key: &str) -> Result<(), String> {
    if key.is_empty()
        || key.len() > 64
        || !key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return Err(format!("Invalid actuation argument key '{key}'"));
    }
    Ok(())
}

fn validate_actuation_value(
    key: &str,
    v: &Value,
    depth: usize,
) -> Result<serde_json::Value, String> {
    if depth > 8 {
        return Err(format!("Actuation argument '{key}' exceeds nesting bound"));
    }
    match v {
        Value::Null => Ok(serde_json::Value::Null),
        Value::Bool(b) => {
            if key == "non_violent" && !b {
                return Err("Actuation contract requires non_violent=true".into());
            }
            Ok(serde_json::Value::Bool(*b))
        }
        Value::I64(n) => Ok(serde_json::json!(*n)),
        Value::U64(n) => Ok(serde_json::json!(*n)),
        Value::F64(x) => {
            if !x.is_finite() {
                return Err(format!("Actuation numeric argument '{key}' must be finite"));
            }
            Ok(serde_json::json!(*x))
        }
        Value::String(s) => Ok(serde_json::Value::String(s.clone())),
        Value::List(items) => {
            if items.len() > 256 {
                return Err(format!("Actuation list '{key}' exceeds 256 elements"));
            }
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(validate_actuation_value(key, item, depth + 1)?);
            }
            Ok(serde_json::Value::Array(out))
        }
        Value::Record(map) => {
            if map.len() > 64 {
                return Err(format!("Actuation record '{key}' exceeds 64 fields"));
            }
            let mut obj = serde_json::Map::with_capacity(map.len());
            for (k, sub) in map {
                validate_key_ident(k)?;
                obj.insert(k.clone(), validate_actuation_value(k, sub, depth + 1)?);
            }
            Ok(serde_json::Value::Object(obj))
        }
        _ => Err(format!("Unsupported value type for actuation argument '{key}'")),
    }
}

fn opt_num(args: &BTreeMap<String, Value>, key: &str) -> Option<f64> {
    match args.get(key)? {
        Value::F64(x) if x.is_finite() => Some(*x),
        Value::I64(n) => Some(*n as f64),
        Value::U64(n) => Some(*n as f64),
        _ => None,
    }
}

pub fn invoke_actuation_alias(
    host: &mut asset_production_vibe::AssetHost<'_>,
    alias_id: &str,
    canonical_id: &str,
    raw_args: &Value,
) -> Result<Value, String> {
    let Value::Record(args) = raw_args else {
        return Err("Expected record argument".into());
    };
    let mut canonical_json = serde_json::Map::with_capacity(args.len());
    for (k, v) in args {
        validate_key_ident(k)?;
        if k == "non_violent" && !matches!(v, Value::Bool(true)) {
            return Err("Actuation contract requires boolean non_violent=true".into());
        }
        canonical_json.insert(k.clone(), validate_actuation_value(k, v, 0)?);
    }

    let entity_iri = match (args.get("entity_iri"), args.get("entity")) {
        (Some(Value::String(s)), _) if !s.trim().is_empty() => s.clone(),
        (_, Some(Value::String(s))) if !s.trim().is_empty() => s.clone(),
        (Some(_), _) => return Err("Actuation 'entity_iri' must be a non-empty string".into()),
        (_, Some(_)) => return Err("Actuation 'entity' must be a non-empty string".into()),
        (None, None) if args.is_empty() => {
            format!("https://ns.civics.au/actuation/default/{alias_id}")
        }
        (None, None) => {
            return Err(format!(
                "Actuation capability '{alias_id}' requires 'entity_iri' or 'entity'"
            ))
        }
    };

    let domain = match args.get("domain") {
        Some(Value::String(s)) => s.clone(),
        None => {
            if alias_id.starts_with("civics.")
                || alias_id.starts_with("poiesis.")
                || alias_id.starts_with("qualia.")
                || alias_id.starts_with("hypermedia.")
            {
                "made_world".into()
            } else if alias_id.starts_with("cosmos.") || alias_id.starts_with("spaceweather.") {
                "cosmos".into()
            } else if alias_id.starts_with("geomorphic.") || alias_id.starts_with("hydrology.") {
                "landscape".into()
            } else {
                "biosphere".into()
            }
        }
        Some(_) => return Err("Actuation 'domain' must be a string".into()),
    };

    let asset_class = match args.get("asset_class") {
        Some(Value::String(s)) => s.clone(),
        None => alias_id.replace('.', "_"),
        Some(_) => return Err("Actuation 'asset_class' must be a string".into()),
    };

    let grounded_datum_y_m = opt_num(args, "grounded_datum_y_m")
        .or_else(|| {
            if let Some(Value::Record(r)) = args.get("state") {
                opt_num(r, "grounded_datum_y_m")
            } else {
                None
            }
        })
        .unwrap_or(0.0);

    let payload_bytes = serde_json::to_vec(&serde_json::json!({
        "alias_id": alias_id,
        "canonical_id": canonical_id,
        "entity_iri": entity_iri,
        "args": canonical_json,
    }))
    .map_err(|e| e.to_string())?;
    let digest_hex = format!("{:x}", Sha256::digest(&payload_bytes));

    let cborld_res = host.invoke(
        "hypermedia.discourse.encode_wcts_cborld",
        &Value::Record(BTreeMap::from([
            ("subject_iri".into(), Value::String(entity_iri.clone())),
            (
                "label".into(),
                Value::String(format!("{alias_id}->{canonical_id}:{digest_hex}")),
            ),
        ])),
    )?;
    let result_handle = match &cborld_res {
        Value::Record(m) => m
            .get("result_handle")
            .cloned()
            .unwrap_or_else(|| cborld_res.clone()),
        _ => cborld_res,
    };

    let mut out = BTreeMap::new();
    out.insert("status".into(), Value::String("ok".into()));
    out.insert("capability_id".into(), Value::String(alias_id.into()));
    out.insert(
        "canonical_morphism_id".into(),
        Value::String(canonical_id.into()),
    );
    out.insert("entity_iri".into(), Value::String(entity_iri));
    out.insert("domain".into(), Value::String(domain));
    out.insert("asset_class".into(), Value::String(asset_class));
    out.insert(
        "grounded_datum_y_m".into(),
        Value::F64(grounded_datum_y_m),
    );
    out.insert("non_violent".into(), Value::Bool(true));
    out.insert("result_handle".into(), result_handle);
    out.insert("receipt_sha256".into(), Value::String(digest_hex));

    if let (Some(u), Some(v), Some(emin), Some(emax)) = (
        opt_num(args, "u"),
        opt_num(args, "v"),
        opt_num(args, "elevation_min_m"),
        opt_num(args, "elevation_max_m"),
    ) {
        let blend = (0.5 * u.clamp(0.0, 1.0) + 0.5 * v.clamp(0.0, 1.0)).clamp(0.0, 1.0);
        out.insert(
            "sampled_elevation_m".into(),
            Value::F64(emin + (emax - emin) * blend),
        );
    }

    if let (Some(w), Some(h), Some(l)) = (
        opt_num(args, "width_m"),
        opt_num(args, "height_m"),
        opt_num(args, "length_m"),
    ) {
        out.insert("envelope_volume_m3".into(), Value::F64((w * h * l).max(0.0)));
    }

    Ok(Value::Record(out))
}
