// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Fail-closed validation guards for custom awards, AI-only warning markers,
//! progressive ladders, league governance, and integer bonus cap clamping.

use super::{
    AwardArchetype, AwardScope, CustomAwardDefinition, LadderTierStep, DISCOVERY_MAX_BONUS_PTS,
    MAX_COMBINED_BUNDLE_AWARD_PTS, MAX_REPEATABLE_GRANTS_PER_RECIPIENT,
};
use crate::types::{
    check_point_unit_firewall, is_valid_sha256_hex, ActorKind, AwardTier, GamError,
};
use serde::{Deserialize, Serialize};

/// Non-positive warning/quarantine marker restricted strictly to `ModelProcessAgent`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentWarningMarker {
    pub marker_id: String,
    pub target_id: String,
    pub target_actor: ActorKind,
    pub marker_code: String,
    pub evidence_digest_sha256: String,
}

/// Fail-closed guard preventing warning markers on natural persons.
pub fn validate_warning_marker_target(marker: &AgentWarningMarker) -> Result<(), GamError> {
    if !marker.target_actor.is_slashable() {
        return Err(GamError::HumanProtectionViolation(format!(
            "warning marker '{}' cannot target NaturalPerson '{}'",
            marker.marker_id, marker.target_id
        )));
    }
    if marker.marker_id.trim().is_empty()
        || marker.target_id.trim().is_empty()
        || marker.marker_code.trim().is_empty()
    {
        return Err(GamError::Invariant("warning marker fields must not be empty".into()));
    }
    if !is_valid_sha256_hex(&marker.evidence_digest_sha256) {
        return Err(GamError::InvalidDigest(format!(
            "warning marker '{}' evidence_digest_sha256 invalid",
            marker.marker_id
        )));
    }
    Ok(())
}

pub(crate) fn validate_award_definition(a: &CustomAwardDefinition) -> Result<(), GamError> {
    check_point_unit_firewall(a.unit_tag)?;
    if a.id.trim().is_empty()
        || a.title.trim().is_empty()
        || a.description.trim().is_empty()
        || a.authored_by_did.trim().is_empty()
    {
        return Err(GamError::Invariant(
            "award id, title, description, and authored_by_did must not be empty".into(),
        ));
    }
    let tier_cap = a.rarity_tier.bonus_cap_pts();
    if a.bonus_points > tier_cap {
        return Err(GamError::Invariant(format!(
            "award '{}' bonus_points {} exceeds {:?} cap {}",
            a.id, a.bonus_points, a.rarity_tier, tier_cap
        )));
    }
    if a.archetype == AwardArchetype::DiscoveryExploration
        && a.bonus_points > DISCOVERY_MAX_BONUS_PTS
    {
        return Err(GamError::Invariant(format!(
            "discovery award '{}' bonus_points {} exceeds {}",
            a.id, a.bonus_points, DISCOVERY_MAX_BONUS_PTS
        )));
    }
    validate_repeatability(a)?;
    if a.scope == AwardScope::EcosystemLeague {
        validate_league_governance(a)?;
    }
    if a.archetype == AwardArchetype::ProgressiveLadder {
        validate_ladder_steps(&a.id, a.rarity_tier, a.bonus_points, &a.ladder_steps)?;
    }
    if a.archetype == AwardArchetype::StewardCommendation {
        if !a.criteria.require_human_steward_signature {
            return Err(GamError::Invariant(format!(
                "StewardCommendation '{}' must set require_human_steward_signature=true",
                a.id
            )));
        }
    } else if !a.criteria.require_verified_proof_bundle {
        return Err(GamError::Invariant(format!(
            "automatic award '{}' ({}) must set require_verified_proof_bundle=true",
            a.id,
            a.archetype.curie()
        )));
    }
    Ok(())
}

fn validate_repeatability(a: &CustomAwardDefinition) -> Result<(), GamError> {
    if a.repeatable {
        match a.max_grants_per_recipient {
            Some(n) if (1..=MAX_REPEATABLE_GRANTS_PER_RECIPIENT).contains(&n) => Ok(()),
            _ => Err(GamError::Invariant(format!(
                "repeatable award '{}' requires max_grants_per_recipient in 1..={MAX_REPEATABLE_GRANTS_PER_RECIPIENT}",
                a.id
            ))),
        }
    } else if let Some(n) = a.max_grants_per_recipient {
        if n != 1 {
            return Err(GamError::Invariant(format!(
                "non-repeatable award '{}' cannot set max_grants_per_recipient={n}",
                a.id
            )));
        }
        Ok(())
    } else {
        Ok(())
    }
}

fn validate_league_governance(a: &CustomAwardDefinition) -> Result<(), GamError> {
    let Some(policy_digest) = a.ratified_policy_digest.as_deref() else {
        return Err(GamError::MissingMandatoryMetric(format!(
            "EcosystemLeague award '{}' missing ratified_policy_digest",
            a.id
        )));
    };
    if !is_valid_sha256_hex(policy_digest) {
        return Err(GamError::InvalidDigest(format!(
            "EcosystemLeague award '{}' ratified_policy_digest invalid",
            a.id
        )));
    }
    let Some(eco_steward) = a.ecosystem_steward_did.as_deref() else {
        return Err(GamError::MissingMandatoryMetric(format!(
            "EcosystemLeague award '{}' missing ecosystem_steward_did",
            a.id
        )));
    };
    let eco_norm = eco_steward.trim().to_ascii_lowercase();
    let author_norm = a.authored_by_did.trim().to_ascii_lowercase();
    if eco_norm.is_empty() || eco_norm == author_norm {
        return Err(GamError::Invariant(format!(
            "EcosystemLeague award '{}' requires ecosystem_steward_did != authored_by_did",
            a.id
        )));
    }
    Ok(())
}

fn validate_ladder_steps(
    award_id: &str,
    max_tier: AwardTier,
    award_bonus_cap: u128,
    steps: &[LadderTierStep],
) -> Result<(), GamError> {
    if steps.is_empty() {
        return Err(GamError::Invariant(format!(
            "ProgressiveLadder '{award_id}' requires at least one tier step"
        )));
    }
    let mut prev_tier: Option<AwardTier> = None;
    let mut prev_count: Option<u64> = None;
    let mut total: u128 = 0;
    for step in steps {
        if step.tier > max_tier {
            return Err(GamError::Invariant(format!(
                "ProgressiveLadder '{award_id}' step {:?} exceeds award rarity_tier {:?}",
                step.tier, max_tier
            )));
        }
        if step.target_count == 0 {
            return Err(GamError::Invariant(format!(
                "ProgressiveLadder '{award_id}' step {:?} target_count must be > 0",
                step.tier
            )));
        }
        if let (Some(pt), Some(pc)) = (prev_tier, prev_count) {
            if step.tier <= pt || step.target_count <= pc {
                return Err(GamError::Invariant(format!(
                    "ProgressiveLadder '{award_id}' steps must strictly ascend in tier and target_count"
                )));
            }
        }
        total = total.saturating_add(step.delta_bonus_points);
        prev_tier = Some(step.tier);
        prev_count = Some(step.target_count);
    }
    if total > award_bonus_cap {
        return Err(GamError::Invariant(format!(
            "ProgressiveLadder '{award_id}' step sum {total} exceeds bonus_points cap {award_bonus_cap}"
        )));
    }
    Ok(())
}

pub(crate) fn validate_league_steward_binding(
    a: &CustomAwardDefinition,
    signer_did: &str,
) -> Result<(), GamError> {
    validate_league_governance(a)?;
    let signer_norm = signer_did.trim().to_ascii_lowercase();
    let author_norm = a.authored_by_did.trim().to_ascii_lowercase();
    let eco_norm = a
        .ecosystem_steward_did
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if signer_norm.is_empty() || signer_norm == author_norm || signer_norm != eco_norm {
        return Err(GamError::Invariant(format!(
            "EcosystemLeague award '{}' must be signed by ecosystem_steward_did != authored_by_did",
            a.id
        )));
    }
    Ok(())
}

/// Exact overflow-free floor league cap: `floor(base_points * 5_000 / 10_000) == base_points / 2`.
///
/// Floor division guarantees bonuses never exceed `50.00%` of `objective_base_points`
/// (including `4k + 3` bases where banker's rounding would round up past `50%`).
pub fn league_bonus_cap_pts(objective_base_points: u128) -> u128 {
    objective_base_points / 2
}

/// Clamp `requested_pts` against tier cap, discovery cap, `EcosystemLeague`
/// 50%-of-base cap (minus prior league bonuses), and the 500-pt per-bundle ceiling.
pub fn clamp_award_bonus_pts(
    tier: AwardTier,
    scope: AwardScope,
    archetype: AwardArchetype,
    requested_pts: u128,
    objective_base_points: Option<u128>,
    prior_bundle_awarded_pts: u128,
    prior_league_delta_bonus_pts: u128,
) -> Result<u128, GamError> {
    let mut cap = tier.bonus_cap_pts();
    if archetype == AwardArchetype::DiscoveryExploration {
        cap = cap.min(DISCOVERY_MAX_BONUS_PTS);
    }
    if scope == AwardScope::EcosystemLeague {
        let Some(base_pts) = objective_base_points else {
            return Err(GamError::MissingMandatoryMetric(
                "objective_base_points required for EcosystemLeague award cap".into(),
            ));
        };
        let remaining_league =
            league_bonus_cap_pts(base_pts).saturating_sub(prior_league_delta_bonus_pts);
        cap = cap.min(remaining_league);
    }
    let remaining_bundle = MAX_COMBINED_BUNDLE_AWARD_PTS.saturating_sub(prior_bundle_awarded_pts);
    Ok(requested_pts.min(cap).min(remaining_bundle))
}
