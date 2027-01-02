// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Nine-archetype custom awards engine, versioned `AwardPack` inheritance and
//! merging, integer tier/bundle/league bonus caps, AI-only warning marker
//! guards, and immutable `AwardGrant` / `AwardRevocation` receipts.
//! Zero floating-point arithmetic is permitted in any award path.

mod criteria;
mod eval;
mod guards;
mod packs;
mod steward;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_steward;

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::types::{is_valid_sha256_hex, sha256_hex, ActorKind, AwardTier, GamError, UnitTag};

pub use criteria::{
    evaluate_award_criteria, insert_bundle_metrics, insert_parity_harding_metrics,
    insert_target_art_metrics, AtLeastKClauses, AwardCriteria, AwardEvaluationContext, CriteriaOp,
    DeltaClause, MetricClause, MetricValue, RestorationEvidence,
};
pub use eval::{
    apply_ladder_revocation, evaluate_and_grant_award, evaluate_bundle_awards, revoke_award,
    verify_grant_issuance_receipt, verify_revocation_against_grant, verify_revocation_receipt,
    AwardGrant, AwardRevocation,
};
pub use guards::{
    clamp_award_bonus_pts, league_bonus_cap_pts, validate_warning_marker_target,
    AgentWarningMarker,
};
pub use packs::{resolve_award_pack, AwardPack, DuplicateIdPolicy, ResolvedAwardPack};
pub use steward::{
    grant_steward_commendation, steward_commendation_payload_digest, Qecp87SignaturePresence,
    StewardCommendationRequest, StewardSignatureVerifier,
};

/// Combined automatic award ceiling per `DeterministicProofBundle` (`500 pts`).
pub const MAX_COMBINED_BUNDLE_AWARD_PTS: u128 = 500;

/// Maximum `EcosystemLeague` bonus relative to objective `base_points` (`50.00%`).
pub const LEAGUE_BONUS_MAX_BPS: u64 = 5_000;

/// Zero-FOMO bonus cap for `DiscoveryExploration` awards (`<= 100 pts`).
pub const DISCOVERY_MAX_BONUS_PTS: u128 = 100;

/// Upper bound on `max_grants_per_recipient` when `repeatable == true`.
pub const MAX_REPEATABLE_GRANTS_PER_RECIPIENT: u32 = 25;

pub(crate) const AWARD_DEF_DOMAIN_TAG: &[u8] = b"synthg:CustomAwardDefinition:v1\0";
pub(crate) const AWARD_GRANT_DOMAIN_TAG: &[u8] = b"synthg:AwardGrant:v1\0";
pub(crate) const AWARD_REVOCATION_DOMAIN_TAG: &[u8] = b"synthg:AwardRevocation:v1\0";

/// Nine canonical custom award archetypes (`Doc 04 §2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AwardArchetype {
    #[serde(alias = "ThresholdAward")]
    MetricThreshold,
    #[serde(alias = "MilestoneAward")]
    BundleCompletion,
    #[serde(alias = "LeagueDistinctionAward")]
    ComparativeDelta,
    #[serde(alias = "StreakAward")]
    StreakConsistency,
    /// Multi-stage craft and natural-person stewardship/mentoring awards.
    #[serde(alias = "StewardshipAward")]
    CrossStageCraft,
    #[serde(alias = "ProgressiveLadderAward")]
    ProgressiveLadder,
    #[serde(alias = "RestorationAward")]
    RestorationStewardship,
    #[serde(alias = "StewardCommendationAward")]
    StewardCommendation,
    #[serde(alias = "DiscoveryAward")]
    DiscoveryExploration,
}

impl AwardArchetype {
    /// Canonical RDF/N3 class CURIE for this archetype.
    pub fn curie(self) -> &'static str {
        match self {
            Self::MetricThreshold => "synthg:ThresholdAward",
            Self::BundleCompletion => "synthg:MilestoneAward",
            Self::ComparativeDelta => "synthg:LeagueDistinctionAward",
            Self::StreakConsistency => "synthg:StreakAward",
            Self::CrossStageCraft => "synthg:StewardshipAward",
            Self::ProgressiveLadder => "synthg:ProgressiveLadderAward",
            Self::RestorationStewardship => "synthg:RestorationAward",
            Self::StewardCommendation => "synthg:StewardCommendationAward",
            Self::DiscoveryExploration => "synthg:DiscoveryAward",
        }
    }
}

/// Allowed recipient classes for an award definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RecipientKind {
    NaturalPerson,
    ModelProcessAgent,
    TeamOrProject,
    Any,
}

impl RecipientKind {
    /// Check whether `actor` is eligible under this recipient constraint.
    pub fn permits(self, actor: ActorKind) -> bool {
        match self {
            Self::Any | Self::TeamOrProject => true,
            Self::NaturalPerson => actor == ActorKind::NaturalPerson,
            Self::ModelProcessAgent => actor == ActorKind::ModelProcessAgent,
        }
    }
}

/// Visibility and league-eligibility scope for a custom award.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AwardScope {
    MissionLocal,
    ProjectWide,
    Organization,
    EcosystemLeague,
}

/// Only `EcosystemLeague`-scoped awards may enter global league net scores.
pub fn is_eligible_for_ecosystem_league(scope: AwardScope) -> bool {
    matches!(scope, AwardScope::EcosystemLeague)
}

/// Lifecycle state of an immutable [`AwardGrant`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum GrantStatus {
    Active,
    PendingSurvival,
    Revoked,
    Superseded,
}

/// Basis under which an [`AwardRevocation`] transitions a grant to `Revoked`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RevocationKind {
    Regression,
    StewardWithdrawal,
}

/// Single progressive rung paying delta points only when newly surpassed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LadderTierStep {
    pub tier: AwardTier,
    pub target_count: u64,
    pub delta_bonus_points: u128,
    #[serde(default)]
    pub badge_media: Option<String>,
}

/// Persistent high-water-mark state keyed by `(recipient_id, award_id, qualified_artifact_sha256)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LadderState {
    pub recipient_id: String,
    pub award_id: String,
    pub qualified_artifact_sha256: String,
    pub highest_tier_granted: Option<AwardTier>,
    pub granted_tiers: BTreeSet<AwardTier>,
    pub total_paid_pts: u128,
}

impl LadderState {
    /// Construct an empty high-water-mark tracker for a ladder key.
    pub fn new(
        recipient_id: impl Into<String>,
        award_id: impl Into<String>,
        qualified_artifact_sha256: impl Into<String>,
    ) -> Result<Self, GamError> {
        let recipient_id = recipient_id.into();
        let award_id = award_id.into();
        let sha = qualified_artifact_sha256.into();
        if recipient_id.trim().is_empty() || award_id.trim().is_empty() {
            return Err(GamError::Invariant(
                "ladder recipient_id and award_id must not be empty".into(),
            ));
        }
        if !is_valid_sha256_hex(&sha) {
            return Err(GamError::InvalidDigest(format!(
                "ladder qualified_artifact_sha256 invalid: {sha}"
            )));
        }
        Ok(Self {
            recipient_id,
            award_id,
            qualified_artifact_sha256: sha,
            highest_tier_granted: None,
            granted_tiers: BTreeSet::new(),
            total_paid_pts: 0,
        })
    }
}

/// User- or project-authored custom award declaration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomAwardDefinition {
    pub id: String,
    pub title: String,
    pub description: String,
    pub archetype: AwardArchetype,
    pub recipient_kind: RecipientKind,
    pub rarity_tier: AwardTier,
    pub scope: AwardScope,
    #[serde(default = "default_point_unit")]
    pub unit_tag: UnitTag,
    pub bonus_points: u128,
    pub repeatable: bool,
    #[serde(default)]
    pub max_grants_per_recipient: Option<u32>,
    pub revocable_on_regression: bool,
    pub authored_by_did: String,
    #[serde(default)]
    pub ratified_policy_digest: Option<String>,
    #[serde(default)]
    pub ecosystem_steward_did: Option<String>,
    #[serde(default)]
    pub badge_media: Option<String>,
    #[serde(default)]
    pub ladder_steps: Vec<LadderTierStep>,
    pub criteria: AwardCriteria,
}

fn default_point_unit() -> UnitTag {
    UnitTag::ProductionPointUnit
}

impl CustomAwardDefinition {
    /// Strict fail-closed validation of tier caps, league governance, repeatability,
    /// progressive ladder monotonicity, discovery cap, and unit firewall.
    pub fn validate(&self) -> Result<(), GamError> {
        guards::validate_award_definition(self)
    }

    /// Compute canonical lowercase SHA-256 hex digest of this award definition.
    pub fn definition_digest_sha256(&self) -> Result<String, GamError> {
        let encoded =
            serde_json::to_vec(self).map_err(|e| GamError::Serialization(e.to_string()))?;
        let mut buf = Vec::with_capacity(AWARD_DEF_DOMAIN_TAG.len() + 8 + encoded.len());
        buf.extend_from_slice(AWARD_DEF_DOMAIN_TAG);
        buf.extend_from_slice(&(encoded.len() as u64).to_be_bytes());
        buf.extend_from_slice(&encoded);
        Ok(sha256_hex(&buf))
    }
}

pub(crate) fn push_len_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_be_bytes());
    out.extend_from_slice(s.as_bytes());
}

pub(crate) fn push_opt_str(out: &mut Vec<u8>, s: Option<&str>) {
    match s {
        None => out.push(0),
        Some(v) => {
            out.push(1);
            push_len_str(out, v);
        }
    }
}

pub(crate) fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b.iter()).fold(0u8, |acc, (&x, &y)| acc | (x ^ y)) == 0
}
