// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Immutable `AwardGrant` and `AwardRevocation` records, receipt sealing and
//! verification, progressive ladder high-water-mark advancement, and batch
//! bundle evaluation enforcing combined 500-pt and 50% league caps.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::criteria::{evaluate_award_criteria, AwardEvaluationContext};
use super::{
    clamp_award_bonus_pts, constant_time_eq, push_len_str, push_opt_str, AwardArchetype,
    AwardScope, CustomAwardDefinition, GrantStatus, LadderState, RevocationKind,
    AWARD_GRANT_DOMAIN_TAG, AWARD_REVOCATION_DOMAIN_TAG,
};
use crate::types::{is_valid_sha256_hex, sha256_hex, ActorKind, AwardTier, GamError, UnitTag};

/// Immutable award issuance record with SHA-256 receipt digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwardGrant {
    pub grant_id: String,
    pub award_id: String,
    pub award_definition_digest_sha256: String,
    pub archetype: AwardArchetype,
    pub scope: AwardScope,
    pub tier_granted: AwardTier,
    pub recipient_id: String,
    pub recipient_actor: ActorKind,
    pub unit_tag: UnitTag,
    pub points_awarded: u128,
    #[serde(default)]
    pub substantiating_proof_bundle_digest: Option<String>,
    #[serde(default)]
    pub steward_did: Option<String>,
    #[serde(default)]
    pub qecp87_sig_digest_sha256: Option<String>,
    #[serde(default)]
    pub qualified_artifact_sha256: Option<String>,
    pub initial_status: GrantStatus,
    pub status: GrantStatus,
    pub granted_at_unix: u64,
    pub revocable_on_regression: bool,
    pub receipt_sha256: String,
}

/// Immutable revocation record linked to an [`AwardGrant`]'s issuance receipt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwardRevocation {
    pub revocation_id: String,
    pub grant_id: String,
    pub kind: RevocationKind,
    pub prior_grant_receipt_sha256: String,
    pub causal_nquin_digest_sha256: String,
    pub reason: String,
    pub revoked_by_did: String,
    pub revoked_by_actor: ActorKind,
    pub points_clawed_back: u128,
    pub revoked_at_unix: u64,
    pub receipt_sha256: String,
}

/// Evaluate `award` and, if satisfied, emit a receipt-sealed [`AwardGrant`].
///
/// For `ProgressiveLadder`, advances `ladder_state.highest_tier_granted` strictly
/// monotonically and pays delta bonus points only for newly reached rungs.
pub fn evaluate_and_grant_award(
    grant_id: &str,
    award: &CustomAwardDefinition,
    ctx: &AwardEvaluationContext,
    ladder_state: Option<&mut LadderState>,
) -> Result<Option<AwardGrant>, GamError> {
    if grant_id.trim().is_empty() {
        return Err(GamError::Invariant("grant_id must not be empty".into()));
    }
    if !evaluate_award_criteria(award, ctx)? {
        return Ok(None);
    }

    let (tier_granted, raw_points, artifact_sha) =
        if award.archetype == AwardArchetype::ProgressiveLadder {
            let Some(state) = ladder_state else {
                return Err(GamError::MissingMandatoryMetric(
                    "LadderState required for ProgressiveLadder evaluation".into(),
                ));
            };
            let Some(res) = advance_ladder(award, ctx, state)? else {
                return Ok(None);
            };
            res
        } else {
            let capped = clamp_award_bonus_pts(
                award.rarity_tier,
                award.scope,
                award.archetype,
                award.bonus_points,
                ctx.objective_base_points,
                ctx.prior_bundle_awarded_pts,
                ctx.prior_league_delta_bonus_pts,
            )?;
            (award.rarity_tier, capped, ctx.qualified_artifact_sha256.clone())
        };

    if !ctx.proof_bundle_verified || !is_valid_sha256_hex(&ctx.proof_bundle_digest) {
        return Err(GamError::Invariant(format!(
            "automatic award '{}' requires proof_bundle_verified=true and a valid SHA-256 digest",
            award.id
        )));
    }
    let def_digest = award.definition_digest_sha256()?;
    let proof_digest = Some(ctx.proof_bundle_digest.clone());
    let mut grant = AwardGrant {
        grant_id: grant_id.to_owned(),
        award_id: award.id.clone(),
        award_definition_digest_sha256: def_digest,
        archetype: award.archetype,
        scope: award.scope,
        tier_granted,
        recipient_id: ctx.recipient_id.clone(),
        recipient_actor: ctx.recipient_actor,
        unit_tag: ctx.unit_tag,
        points_awarded: raw_points,
        substantiating_proof_bundle_digest: proof_digest,
        steward_did: None,
        qecp87_sig_digest_sha256: None,
        qualified_artifact_sha256: artifact_sha,
        initial_status: GrantStatus::Active,
        status: GrantStatus::Active,
        granted_at_unix: ctx.timestamp_unix,
        revocable_on_regression: award.revocable_on_regression,
        receipt_sha256: String::new(),
    };
    grant.receipt_sha256 = compute_grant_issuance_digest(&grant);
    Ok(Some(grant))
}

fn advance_ladder(
    award: &CustomAwardDefinition,
    ctx: &AwardEvaluationContext,
    state: &mut LadderState,
) -> Result<Option<(AwardTier, u128, Option<String>)>, GamError> {
    if state.recipient_id != ctx.recipient_id || state.award_id != award.id {
        return Err(GamError::Invariant(
            "LadderState key does not match recipient_id and award_id".into(),
        ));
    }
    if let Some(ctx_art) = ctx.qualified_artifact_sha256.as_deref() {
        if ctx_art != state.qualified_artifact_sha256 {
            return Err(GamError::InvalidDigest(
                "qualified_artifact_sha256 does not match LadderState key".into(),
            ));
        }
    }
    let newly_reached: Vec<_> = award
        .ladder_steps
        .iter()
        .filter(|s| {
            ctx.ladder_progress_count >= s.target_count
                && state.highest_tier_granted.is_none_or(|hwm| s.tier > hwm)
        })
        .collect();
    let Some(top) = newly_reached.last() else {
        return Ok(None);
    };
    let delta_sum = newly_reached
        .iter()
        .fold(0u128, |acc, s| acc.saturating_add(s.delta_bonus_points));
    let capped = clamp_award_bonus_pts(
        award.rarity_tier,
        award.scope,
        award.archetype,
        delta_sum,
        ctx.objective_base_points,
        ctx.prior_bundle_awarded_pts,
        ctx.prior_league_delta_bonus_pts,
    )?;
    for s in &newly_reached {
        state.granted_tiers.insert(s.tier);
    }
    state.highest_tier_granted = Some(top.tier);
    state.total_paid_pts = state.total_paid_pts.saturating_add(capped);
    Ok(Some((top.tier, capped, Some(state.qualified_artifact_sha256.clone()))))
}

/// Evaluate a batch of non-steward awards against one proof bundle, enforcing the
/// cumulative `500 pt` per-bundle ceiling and `50%` `EcosystemLeague` cap.
pub fn evaluate_bundle_awards(
    awards: &[CustomAwardDefinition],
    base_ctx: &AwardEvaluationContext,
) -> Result<Vec<AwardGrant>, GamError> {
    let mut grants = Vec::new();
    let mut seen_ids = BTreeSet::new();
    let mut bundle_total = base_ctx.prior_bundle_awarded_pts;
    let mut league_total = base_ctx.prior_league_delta_bonus_pts;
    for (idx, award) in awards.iter().enumerate() {
        let award_id_norm = award.id.trim();
        if !seen_ids.insert(award_id_norm.to_owned()) {
            return Err(GamError::Invariant(format!(
                "duplicate award id '{}' in evaluate_bundle_awards",
                award.id
            )));
        }
        let mut ctx = base_ctx.clone();
        ctx.prior_bundle_awarded_pts = bundle_total;
        ctx.prior_league_delta_bonus_pts = league_total;
        let gid = format!("grant:{}:{idx}", award.id);
        if let Some(grant) = evaluate_and_grant_award(&gid, award, &ctx, None)? {
            bundle_total = bundle_total.saturating_add(grant.points_awarded);
            if grant.scope == AwardScope::EcosystemLeague {
                league_total = league_total.saturating_add(grant.points_awarded);
            }
            grants.push(grant);
        }
    }
    Ok(grants)
}

pub(crate) fn compute_grant_issuance_digest(g: &AwardGrant) -> String {
    let mut buf = Vec::with_capacity(320);
    buf.extend_from_slice(AWARD_GRANT_DOMAIN_TAG);
    push_len_str(&mut buf, &g.grant_id);
    push_len_str(&mut buf, &g.award_id);
    push_len_str(&mut buf, &g.award_definition_digest_sha256);
    push_len_str(&mut buf, g.archetype.curie());
    buf.push(g.scope as u8);
    buf.push(g.tier_granted as u8);
    push_len_str(&mut buf, &g.recipient_id);
    buf.push(g.recipient_actor as u8);
    buf.push(g.unit_tag as u8);
    buf.extend_from_slice(&g.points_awarded.to_be_bytes());
    push_opt_str(&mut buf, g.substantiating_proof_bundle_digest.as_deref());
    push_opt_str(&mut buf, g.steward_did.as_deref());
    push_opt_str(&mut buf, g.qecp87_sig_digest_sha256.as_deref());
    push_opt_str(&mut buf, g.qualified_artifact_sha256.as_deref());
    buf.push(g.initial_status as u8);
    buf.extend_from_slice(&g.granted_at_unix.to_be_bytes());
    buf.push(u8::from(g.revocable_on_regression));
    sha256_hex(&buf)
}

/// Verify that `grant`'s immutable issuance fields match `grant.receipt_sha256`.
pub fn verify_grant_issuance_receipt(grant: &AwardGrant) -> Result<(), GamError> {
    if !is_valid_sha256_hex(&grant.receipt_sha256) {
        return Err(GamError::InvalidDigest("grant receipt_sha256 invalid".into()));
    }
    let expected = compute_grant_issuance_digest(grant);
    if !constant_time_eq(expected.as_bytes(), grant.receipt_sha256.as_bytes()) {
        return Err(GamError::InvalidDigest("grant receipt_sha256 mismatch".into()));
    }
    Ok(())
}

fn compute_revocation_digest(r: &AwardRevocation) -> String {
    let mut buf = Vec::with_capacity(320);
    buf.extend_from_slice(AWARD_REVOCATION_DOMAIN_TAG);
    push_len_str(&mut buf, &r.revocation_id);
    push_len_str(&mut buf, &r.grant_id);
    buf.push(r.kind as u8);
    push_len_str(&mut buf, &r.prior_grant_receipt_sha256);
    push_len_str(&mut buf, &r.causal_nquin_digest_sha256);
    push_len_str(&mut buf, &r.reason);
    push_len_str(&mut buf, &r.revoked_by_did);
    buf.push(r.revoked_by_actor as u8);
    buf.extend_from_slice(&r.points_clawed_back.to_be_bytes());
    buf.extend_from_slice(&r.revoked_at_unix.to_be_bytes());
    sha256_hex(&buf)
}

/// Verify an [`AwardRevocation`]'s SHA-256 receipt digest.
pub fn verify_revocation_receipt(revocation: &AwardRevocation) -> Result<(), GamError> {
    if !is_valid_sha256_hex(&revocation.receipt_sha256) {
        return Err(GamError::InvalidDigest("revocation receipt_sha256 invalid".into()));
    }
    let expected = compute_revocation_digest(revocation);
    if !constant_time_eq(expected.as_bytes(), revocation.receipt_sha256.as_bytes()) {
        return Err(GamError::InvalidDigest("revocation receipt_sha256 mismatch".into()));
    }
    Ok(())
}

/// Verify both receipts and confirm `revocation` validly supersedes `grant`.
pub fn verify_revocation_against_grant(
    grant: &AwardGrant,
    revocation: &AwardRevocation,
) -> Result<(), GamError> {
    verify_grant_issuance_receipt(grant)?;
    verify_revocation_receipt(revocation)?;
    if revocation.grant_id != grant.grant_id
        || revocation.prior_grant_receipt_sha256 != grant.receipt_sha256
        || grant.status != GrantStatus::Revoked
    {
        return Err(GamError::Invariant("revocation does not match revoked grant".into()));
    }
    if grant.recipient_actor == ActorKind::NaturalPerson && revocation.points_clawed_back != 0 {
        return Err(GamError::HumanProtectionViolation(
            "NaturalPerson revocations cannot claw back points".into(),
        ));
    }
    Ok(())
}

/// Transition `grant` to `Revoked` and emit an immutable [`AwardRevocation`].
///
/// Natural persons retain zero point clawback (`points_clawed_back == 0`) while
/// preserving full historical audit lineage.
#[allow(clippy::too_many_arguments)]
pub fn revoke_award(
    grant: &mut AwardGrant,
    revocation_id: &str,
    kind: RevocationKind,
    causal_nquin_digest_sha256: &str,
    reason: &str,
    revoked_by_did: &str,
    revoked_by_actor: ActorKind,
    revoked_at_unix: u64,
) -> Result<AwardRevocation, GamError> {
    verify_grant_issuance_receipt(grant)?;
    if grant.status == GrantStatus::Revoked {
        return Err(GamError::Invariant("grant is already revoked".into()));
    }
    if revocation_id.trim().is_empty() || reason.trim().is_empty() || revoked_by_did.trim().is_empty()
    {
        return Err(GamError::Invariant("revocation metadata must not be empty".into()));
    }
    if !is_valid_sha256_hex(causal_nquin_digest_sha256) {
        return Err(GamError::InvalidDigest("causal_nquin_digest_sha256 invalid".into()));
    }
    match kind {
        RevocationKind::Regression if !grant.revocable_on_regression => {
            return Err(GamError::Invariant("grant is not revocable_on_regression".into()));
        }
        RevocationKind::StewardWithdrawal if revoked_by_actor != ActorKind::NaturalPerson => {
            return Err(GamError::HumanProtectionViolation(
                "StewardWithdrawal requires NaturalPerson authority".into(),
            ));
        }
        _ => {}
    }

    let points_clawed_back = if grant.recipient_actor.is_slashable() {
        grant.points_awarded
    } else {
        0
    };
    let mut rev = AwardRevocation {
        revocation_id: revocation_id.to_owned(),
        grant_id: grant.grant_id.clone(),
        kind,
        prior_grant_receipt_sha256: grant.receipt_sha256.clone(),
        causal_nquin_digest_sha256: causal_nquin_digest_sha256.to_owned(),
        reason: reason.to_owned(),
        revoked_by_did: revoked_by_did.to_owned(),
        revoked_by_actor,
        points_clawed_back,
        revoked_at_unix,
        receipt_sha256: String::new(),
    };
    rev.receipt_sha256 = compute_revocation_digest(&rev);
    grant.status = GrantStatus::Revoked;
    Ok(rev)
}

/// Recompute a ladder's high-water-mark strictly after formal revocation of `revoked_tier`
/// bound to the exact `(recipient_id, award_id, qualified_artifact_sha256)` grant.
pub fn apply_ladder_revocation(
    state: &mut LadderState,
    grant: &AwardGrant,
    revocation: &AwardRevocation,
    revoked_tier: AwardTier,
) -> Result<(), GamError> {
    verify_revocation_against_grant(grant, revocation)?;
    if grant.award_id != state.award_id
        || grant.recipient_id != state.recipient_id
        || grant.qualified_artifact_sha256.as_deref()
            != Some(state.qualified_artifact_sha256.as_str())
    {
        return Err(GamError::Invariant(
            "revocation grant does not match LadderState key".into(),
        ));
    }
    if revoked_tier != grant.tier_granted {
        return Err(GamError::Invariant(format!(
            "revoked_tier {:?} does not match grant.tier_granted {:?}",
            revoked_tier, grant.tier_granted
        )));
    }
    if !state.granted_tiers.contains(&revoked_tier) {
        return Err(GamError::Invariant("revoked_tier not present in LadderState".into()));
    }
    if grant.recipient_actor == ActorKind::NaturalPerson {
        return Ok(());
    }
    state.granted_tiers.remove(&revoked_tier);
    state.highest_tier_granted = state.granted_tiers.iter().next_back().copied();
    Ok(())
}
