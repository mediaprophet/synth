// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! DAG validation, `O(V+E)` Kahn topological sorting, and exact integer-bps
//! completion roll-up for [`Mission`] hierarchies.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::types::{checked_div_round_bankers_u128, is_valid_sha256_hex, GamError, BPS_ONE};

use super::{
    Mission, OptimisationProfile, ProductionObjective, TargetArtworkPack,
    MAX_RAYMARCH_STEPS_BOUND, Q42_SENTINEL_MAX_BYTES,
};

/// Deterministic `O(V + E)` Kahn topological sort over `objectives`.
///
/// Fails closed on empty IDs, duplicate IDs, unknown dependency IDs, and any
/// dependency cycle (self-loop, 2-cycle, indirect cycle, or disconnected cycle).
pub fn topological_order_objectives(
    objectives: &[ProductionObjective],
) -> Result<Vec<String>, GamError> {
    let n = objectives.len();
    let mut id_to_idx: HashMap<&str, usize> = HashMap::with_capacity(n);
    for (idx, obj) in objectives.iter().enumerate() {
        ensure_non_empty_id("objective", &obj.id)?;
        if id_to_idx.insert(obj.id.as_str(), idx).is_some() {
            return Err(GamError::Invariant(format!("duplicate objective id '{}'", obj.id)));
        }
    }

    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_degree: Vec<usize> = vec![0; n];
    let mut seen_deps: HashSet<usize> = HashSet::new();

    for (u, obj) in objectives.iter().enumerate() {
        seen_deps.clear();
        for dep in &obj.depends_on {
            if dep.trim().is_empty() {
                return Err(GamError::Invariant(format!(
                    "empty dependency id referenced by '{}'",
                    obj.id
                )));
            }
            let Some(&dep_idx) = id_to_idx.get(dep.as_str()) else {
                return Err(GamError::Invariant(format!(
                    "unknown dependency '{dep}' referenced by '{}'",
                    obj.id
                )));
            };
            if dep_idx == u {
                return Err(GamError::CycleDetected(format!("self-loop on objective '{}'", obj.id)));
            }
            if seen_deps.insert(dep_idx) {
                adj[dep_idx].push(u);
                in_degree[u] += 1;
            }
        }
    }

    let mut queue: VecDeque<usize> = VecDeque::new();
    for (idx, &deg) in in_degree.iter().enumerate() {
        if deg == 0 {
            queue.push_back(idx);
        }
    }

    let mut order: Vec<String> = Vec::with_capacity(n);
    while let Some(u) = queue.pop_front() {
        order.push(objectives[u].id.clone());
        for &v in &adj[u] {
            in_degree[v] -= 1;
            if in_degree[v] == 0 {
                queue.push_back(v);
            }
        }
    }

    if order.len() != n {
        let cycle_nodes: Vec<&str> = objectives
            .iter()
            .enumerate()
            .filter_map(|(idx, obj)| (in_degree[idx] > 0).then_some(obj.id.as_str()))
            .collect();
        return Err(GamError::CycleDetected(cycle_nodes.join(" -> ")));
    }
    Ok(order)
}

fn ensure_non_empty_id(kind: &str, id: &str) -> Result<(), GamError> {
    if id.trim().is_empty() {
        return Err(GamError::Invariant(format!("{kind} id must not be empty")));
    }
    Ok(())
}

fn validate_weight_sum(weights: impl IntoIterator<Item = u64>) -> Result<(), GamError> {
    let mut has_any = false;
    let mut total: u128 = 0;
    for w in weights {
        has_any = true;
        if w > BPS_ONE {
            return Err(GamError::WeightSumMismatch { expected: BPS_ONE, actual: w });
        }
        total = total
            .checked_add(w as u128)
            .ok_or_else(|| GamError::Invariant("weight sum overflow".to_owned()))?;
    }
    if has_any && total != BPS_ONE as u128 {
        return Err(GamError::WeightSumMismatch {
            expected: BPS_ONE,
            actual: u64::try_from(total).unwrap_or(u64::MAX),
        });
    }
    Ok(())
}

fn validate_target_artwork(pack: &TargetArtworkPack) -> Result<(), GamError> {
    ensure_non_empty_id("target_artwork", &pack.id)?;
    if let Some(ref digest) = pack.sha256 {
        if !is_valid_sha256_hex(digest) {
            return Err(GamError::InvalidDigest(format!(
                "target_artwork '{}' digest '{digest}' is not lowercase 64-hex SHA-256",
                pack.id
            )));
        }
    }
    for view in &pack.views {
        ensure_non_empty_id("target_artwork view label", &view.label)?;
        if !is_valid_sha256_hex(&view.sha256) {
            return Err(GamError::InvalidDigest(format!(
                "target_artwork '{}' view '{}' digest '{}' is not lowercase 64-hex SHA-256",
                pack.id, view.label, view.sha256
            )));
        }
    }
    if pack.steward_locked && pack.sha256.is_none() && pack.views.is_empty() {
        return Err(GamError::InvalidDigest(format!(
            "steward-locked target_artwork '{}' must bind a SHA-256 digest or view digests",
            pack.id
        )));
    }
    Ok(())
}

fn validate_optimisation_profile(profile: &OptimisationProfile) -> Result<(), GamError> {
    if profile.max_range_read_hydration_bps > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "max_range_read_hydration_bps {} exceeds {BPS_ONE}",
            profile.max_range_read_hydration_bps
        )));
    }
    if profile.dual_backend_parity_bps_min > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "dual_backend_parity_bps_min {} exceeds {BPS_ONE}",
            profile.dual_backend_parity_bps_min
        )));
    }
    if profile.q42_sentinel_max_bytes > Q42_SENTINEL_MAX_BYTES {
        return Err(GamError::Invariant(format!(
            "q42_sentinel_max_bytes {} exceeds 42 MiB Sentinel ({Q42_SENTINEL_MAX_BYTES})",
            profile.q42_sentinel_max_bytes
        )));
    }
    if profile.q42_sentinel_max_bytes > 0 && profile.q42_sentinel_heap_allocs > 0 {
        return Err(GamError::Invariant(
            "q42_sentinel_heap_allocs must be 0 on Sentinel hot-paths".to_owned(),
        ));
    }
    if profile.raymarch_max_steps_lt > MAX_RAYMARCH_STEPS_BOUND {
        return Err(GamError::Invariant(format!(
            "raymarch_max_steps_lt {} exceeds {MAX_RAYMARCH_STEPS_BOUND}",
            profile.raymarch_max_steps_lt
        )));
    }
    Ok(())
}

fn validate_objective_bounds(obj: &ProductionObjective) -> Result<(), GamError> {
    ensure_non_empty_id("objective", &obj.id)?;
    if obj.weight_bps > BPS_ONE {
        return Err(GamError::WeightSumMismatch { expected: BPS_ONE, actual: obj.weight_bps });
    }
    if obj.completion_bps > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "objective '{}' completion_bps {} exceeds {BPS_ONE}",
            obj.id, obj.completion_bps
        )));
    }
    Ok(())
}

/// Validate structural, DAG, weight-sum, digest, and budget invariants for a [`Mission`].
pub fn validate_mission(mission: &Mission) -> Result<(), GamError> {
    ensure_non_empty_id("mission", &mission.id)?;
    if let Some(ref pack) = mission.target_artwork {
        validate_target_artwork(pack)?;
    }
    if let Some(ref opt) = mission.optimisation_profile {
        validate_optimisation_profile(opt)?;
    }

    let mut all_objectives: Vec<ProductionObjective> = Vec::new();
    let mut scene_ids: HashSet<&str> = HashSet::new();
    let mut asset_ids: HashSet<&str> = HashSet::new();

    for obj in &mission.objectives {
        validate_objective_bounds(obj)?;
        all_objectives.push(obj.clone());
    }
    validate_weight_sum(
        mission
            .objectives
            .iter()
            .filter(|o| o.is_mandatory)
            .map(|o| o.weight_bps)
            .chain(mission.scenes.iter().filter(|s| s.is_mandatory).map(|s| s.weight_bps)),
    )?;

    for scene in &mission.scenes {
        ensure_non_empty_id("scene", &scene.id)?;
        if !scene_ids.insert(scene.id.as_str()) {
            return Err(GamError::Invariant(format!("duplicate scene id '{}'", scene.id)));
        }
        if scene.weight_bps > BPS_ONE {
            return Err(GamError::WeightSumMismatch { expected: BPS_ONE, actual: scene.weight_bps });
        }
        if let Some(ref pack) = scene.target_artwork {
            validate_target_artwork(pack)?;
        }
        for obj in &scene.objectives {
            validate_objective_bounds(obj)?;
            all_objectives.push(obj.clone());
        }
        validate_weight_sum(
            scene
                .objectives
                .iter()
                .filter(|o| o.is_mandatory)
                .map(|o| o.weight_bps)
                .chain(scene.assets.iter().filter(|a| a.is_mandatory).map(|a| a.weight_bps)),
        )?;

        for asset in &scene.assets {
            ensure_non_empty_id("asset", &asset.id)?;
            if !asset_ids.insert(asset.id.as_str()) {
                return Err(GamError::Invariant(format!("duplicate asset id '{}'", asset.id)));
            }
            if asset.weight_bps > BPS_ONE {
                return Err(GamError::WeightSumMismatch {
                    expected: BPS_ONE,
                    actual: asset.weight_bps,
                });
            }
            if let Some(ref pack) = asset.target_artwork {
                validate_target_artwork(pack)?;
            }
            for obj in &asset.objectives {
                validate_objective_bounds(obj)?;
                all_objectives.push(obj.clone());
            }
            validate_weight_sum(
                asset.objectives.iter().filter(|o| o.is_mandatory).map(|o| o.weight_bps),
            )?;
        }
    }

    topological_order_objectives(&all_objectives)?;
    Ok(())
}

/// Exact integer/`u128` weighted completion roll-up using banker's rounding.
///
/// Caps at `BPS_ONE - 1` (`9_999`) if any mandatory objective is incomplete or
/// unverified so fractional rounding (e.g. `9999.6`) cannot masquerade as
/// `10_000` (seal-ready). Returns `Ok(0)` when there are no mandatory objectives.
pub fn compute_rollup_completion_bps(objectives: &[ProductionObjective]) -> Result<u64, GamError> {
    let mut has_mandatory = false;
    let mut all_complete_and_verified = true;
    let mut weight_sum: u128 = 0;
    let mut weighted_sum: u128 = 0;

    for obj in objectives.iter().filter(|o| o.is_mandatory) {
        has_mandatory = true;
        validate_objective_bounds(obj)?;
        if obj.completion_bps < BPS_ONE || !obj.verified {
            all_complete_and_verified = false;
        }
        let w = obj.weight_bps as u128;
        weight_sum = weight_sum
            .checked_add(w)
            .ok_or_else(|| GamError::Invariant("rollup weight sum overflow".to_owned()))?;
        let term = w
            .checked_mul(obj.completion_bps as u128)
            .ok_or_else(|| GamError::Invariant("rollup weighted product overflow".to_owned()))?;
        weighted_sum = weighted_sum
            .checked_add(term)
            .ok_or_else(|| GamError::Invariant("rollup weighted sum overflow".to_owned()))?;
    }

    if !has_mandatory {
        return Ok(0);
    }
    let rounded = checked_div_round_bankers_u128(weighted_sum, weight_sum)? as u64;
    if rounded >= BPS_ONE && !all_complete_and_verified {
        Ok(BPS_ONE - 1)
    } else {
        Ok(rounded.min(BPS_ONE))
    }
}

/// Returns `true` iff at least one mandatory objective exists and every mandatory
/// objective is individually at `BPS_ONE` (`10_000`) and `verified == true`.
pub fn is_seal_ready(objectives: &[ProductionObjective]) -> bool {
    let mut has_mandatory = false;
    for obj in objectives.iter().filter(|o| o.is_mandatory) {
        has_mandatory = true;
        if obj.completion_bps != BPS_ONE || !obj.verified {
            return false;
        }
    }
    has_mandatory
}
