// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Versioned `AwardPack` inheritance DAG resolution, cycle detection, and
//! fail-closed duplicate-ID / non-escalation merge policies.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::CustomAwardDefinition;
use crate::types::GamError;

/// Reusable, versioned bundle of custom award declarations supporting inheritance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwardPack {
    pub pack_id: String,
    pub version: String,
    #[serde(default)]
    pub inherits_from: Vec<String>,
    pub awards: Vec<CustomAwardDefinition>,
}

/// Policy for handling duplicate `award.id` entries when merging inherited `AwardPack`s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicateIdPolicy {
    /// Reject any duplicate `award.id` across inherited or child packs.
    FailClosed,
    /// Allow a child pack to override an inherited `award.id` only without
    /// escalating archetype, scope, rarity tier, or bonus points.
    PreferChildBounded,
}

/// Flattened, validated result of resolving an `AwardPack` inheritance DAG.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAwardPack {
    pub root_pack_id: String,
    pub merge_order: Vec<String>,
    pub awards: BTreeMap<String, CustomAwardDefinition>,
}

/// Resolve and merge `root_pack_id` and all transitive `inherits_from` packs.
pub fn resolve_award_pack(
    root_pack_id: &str,
    registry: &BTreeMap<String, AwardPack>,
    policy: DuplicateIdPolicy,
) -> Result<ResolvedAwardPack, GamError> {
    let mut visiting = BTreeSet::new();
    let mut visited = BTreeSet::new();
    let mut merge_order = Vec::new();
    let mut merged: BTreeMap<String, CustomAwardDefinition> = BTreeMap::new();

    visit_pack(
        root_pack_id,
        registry,
        policy,
        &mut visiting,
        &mut visited,
        &mut merge_order,
        &mut merged,
    )?;

    Ok(ResolvedAwardPack {
        root_pack_id: root_pack_id.to_owned(),
        merge_order,
        awards: merged,
    })
}

fn visit_pack(
    pack_id: &str,
    registry: &BTreeMap<String, AwardPack>,
    policy: DuplicateIdPolicy,
    visiting: &mut BTreeSet<String>,
    visited: &mut BTreeSet<String>,
    merge_order: &mut Vec<String>,
    merged: &mut BTreeMap<String, CustomAwardDefinition>,
) -> Result<(), GamError> {
    if visited.contains(pack_id) {
        return Ok(());
    }
    if !visiting.insert(pack_id.to_owned()) {
        return Err(GamError::CycleDetected(format!(
            "AwardPack inheritance cycle at '{pack_id}'"
        )));
    }
    let Some(pack) = registry.get(pack_id) else {
        visiting.remove(pack_id);
        return Err(GamError::Invariant(format!(
            "missing inherited AwardPack '{pack_id}'"
        )));
    };
    if pack.pack_id.trim().is_empty() || pack.version.trim().is_empty() {
        visiting.remove(pack_id);
        return Err(GamError::Invariant(format!(
            "AwardPack '{pack_id}' pack_id and version must not be empty"
        )));
    }
    if pack.pack_id != pack_id {
        visiting.remove(pack_id);
        return Err(GamError::Invariant(format!(
            "AwardPack registry key '{pack_id}' does not match pack_id '{}'",
            pack.pack_id
        )));
    }
    for parent in &pack.inherits_from {
        visit_pack(parent, registry, policy, visiting, visited, merge_order, merged)?;
    }

    let mut local_ids = BTreeSet::new();
    for award in &pack.awards {
        award.validate()?;
        if !local_ids.insert(award.id.clone()) {
            visiting.remove(pack_id);
            return Err(GamError::Invariant(format!(
                "duplicate award id '{}' inside AwardPack '{pack_id}'",
                award.id
            )));
        }
        if let Some(existing) = merged.get(&award.id) {
            match policy {
                DuplicateIdPolicy::FailClosed => {
                    visiting.remove(pack_id);
                    return Err(GamError::Invariant(format!(
                        "duplicate award id '{}' while merging AwardPack '{pack_id}'",
                        award.id
                    )));
                }
                DuplicateIdPolicy::PreferChildBounded => {
                    let repeat_escalated = (award.repeatable && !existing.repeatable)
                        || (award.max_grants_per_recipient.unwrap_or(1)
                            > existing.max_grants_per_recipient.unwrap_or(1));
                    let revocability_weakened =
                        !award.revocable_on_regression && existing.revocable_on_regression;
                    if award.archetype != existing.archetype
                        || award.scope != existing.scope
                        || award.rarity_tier > existing.rarity_tier
                        || award.bonus_points > existing.bonus_points
                        || repeat_escalated
                        || revocability_weakened
                    {
                        visiting.remove(pack_id);
                        return Err(GamError::Invariant(format!(
                            "override of award '{}' in '{pack_id}' escalates tier, scope, archetype, bonus, or weakens repeatability/revocability",
                            award.id
                        )));
                    }
                }
            }
        }
        merged.insert(award.id.clone(), award.clone());
    }

    visiting.remove(pack_id);
    visited.insert(pack_id.to_owned());
    merge_order.push(pack_id.to_owned());
    Ok(())
}
