// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Cooperative studio relay handoffs (Clean-Baton), deterministic anti-Sybil
//! cross-studio peer-review assignment, and non-FOMO `StudioExpedition`
//! cooperative milestones (Doc 10 & Rule P3/P4). Zero floating-point arithmetic.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::types::{div_round_bankers_u128, is_valid_sha256_hex, sha256_hex, GamError, BPS_ONE};

pub const CLEAN_BATON_BONUS_PTS: u128 = 25;
pub const MAX_CLEAN_BATON_PER_ASSET_PTS: u128 = 100;
pub const MAX_PAIRWISE_PEER_ATTESTATIONS_90D: u64 = 2;
pub const MIN_EXPEDITION_MEMBERS: u64 = 3;
pub const EXPEDITION_GRACE_WINDOW_SECS: u64 = 72 * 3600;
pub const EXPEDITION_GRACE_MIN_CHECKPOINT_BPS: u64 = 5_000;
pub const EXPEDITION_SUBSTANTIVE_FLOOR_PTS: u128 = 40;

/// Cooperative relay handoff between an upstream and downstream production stage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StageHandoff {
    pub handoff_id: String,
    pub asset_id: String,
    pub from_objective_id: String,
    pub to_objective_id: String,
    pub from_contributor_id: String,
    pub to_contributor_id: String,
    pub creative_brief_sha256: String,
    pub depends_on_upstream: bool,
    pub upstream_verified: bool,
    pub downstream_verified: bool,
    pub downstream_attempt_index: u32,
    pub upstream_reopened: bool,
}

/// Deterministic Clean-Baton verification verdict (Rule P3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanBatonVerdict {
    pub handoff_id: String,
    pub clean_baton_verified: bool,
    pub bonus_pts_each: u128,
    pub denial_reason: Option<String>,
}

impl StageHandoff {
    /// Verify Clean-Baton rules (Doc 10 §3.1, Rule P3, SHACL `StageHandoffShape`).
    /// Fails closed on empty IDs, same-objective loops, self-handoffs (trimmed
    /// case-insensitive equality), or malformed `creative_brief_sha256`.
    pub fn verify_clean_baton(&self) -> Result<CleanBatonVerdict, GamError> {
        if [&self.handoff_id, &self.asset_id, &self.from_objective_id, &self.to_objective_id]
            .iter()
            .any(|s| s.trim().is_empty())
        {
            return Err(GamError::Invariant("StageHandoff identifiers must not be empty".into()));
        }
        if self.from_objective_id.trim() == self.to_objective_id.trim() {
            return Err(GamError::Invariant("StageHandoff objectives must differ".into()));
        }
        let from_c = self.from_contributor_id.trim();
        let to_c = self.to_contributor_id.trim();
        if from_c.is_empty() || to_c.is_empty() {
            return Err(GamError::Invariant("StageHandoff contributor IDs must not be empty".into()));
        }
        if from_c.eq_ignore_ascii_case(to_c) {
            return Err(GamError::Invariant(format!("self-handoff rejected for '{from_c}'")));
        }
        if !is_valid_sha256_hex(&self.creative_brief_sha256) {
            return Err(GamError::InvalidDigest(self.creative_brief_sha256.clone()));
        }

        let denial = if !self.depends_on_upstream {
            Some("downstream does not depend on upstream".into())
        } else if !self.upstream_verified {
            Some("upstream objective is not verified".into())
        } else if !self.downstream_verified {
            Some("downstream objective is not verified".into())
        } else if self.downstream_attempt_index != 1 {
            Some(format!("downstream attempt {} != 1", self.downstream_attempt_index))
        } else if self.upstream_reopened {
            Some("upstream objective was reopened".into())
        } else {
            None
        };

        let verified = denial.is_none();
        Ok(CleanBatonVerdict {
            handoff_id: self.handoff_id.clone(),
            clean_baton_verified: verified,
            bonus_pts_each: if verified { CLEAN_BATON_BONUS_PTS } else { 0 },
            denial_reason: denial,
        })
    }
}

/// Evaluate Clean-Baton bonuses on an asset, deduplicating unique boundaries (`<= 100` pts).
pub fn evaluate_asset_clean_batons(handoffs: &[StageHandoff]) -> Result<u128, GamError> {
    let mut paid_boundaries = BTreeSet::new();
    let mut total_bonus = 0u128;
    for handoff in handoffs {
        let verdict = handoff.verify_clean_baton()?;
        if verdict.clean_baton_verified {
            let boundary = (
                handoff.asset_id.trim().to_string(),
                handoff.from_objective_id.trim().to_string(),
                handoff.to_objective_id.trim().to_string(),
            );
            if paid_boundaries.insert(boundary) {
                total_bonus = total_bonus.saturating_add(verdict.bonus_pts_each);
            }
        }
    }
    Ok(total_bonus.min(MAX_CLEAN_BATON_PER_ASSET_PTS))
}

/// Reciprocal cross-studio peer-review pool with deterministic seeded assignment
/// and strict self-review exclusion (Doc 10 §3.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerReviewPool {
    pub pool_id: String,
    candidates: Vec<String>,
}

impl PeerReviewPool {
    pub fn new(
        pool_id: impl Into<String>,
        candidates: impl IntoIterator<Item = String>,
    ) -> Result<Self, GamError> {
        let pool_id = pool_id.into();
        if pool_id.trim().is_empty() {
            return Err(GamError::Invariant("PeerReviewPool pool_id must not be empty".into()));
        }
        let mut by_lower = BTreeMap::new();
        for raw in candidates {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                by_lower.entry(trimmed.to_ascii_lowercase()).or_insert_with(|| trimmed.to_string());
            }
        }
        Ok(Self { pool_id, candidates: by_lower.into_values().collect() })
    }

    pub fn candidates(&self) -> &[String] {
        &self.candidates
    }

    /// Deterministically select one non-author reviewer seeded by `seed_sha256`.
    pub fn assign_reviewer(&self, author_id: &str, asset_id: &str, seed_sha256: &str) -> Result<String, GamError> {
        Ok(self.assign_reviewers(author_id, asset_id, seed_sha256, 1)?.remove(0))
    }

    /// Deterministically rank and select up to `count` distinct non-author reviewers
    /// seeded by `seed_sha256` (zero self-review, zero floating point).
    pub fn assign_reviewers(
        &self,
        author_id: &str,
        asset_id: &str,
        seed_sha256: &str,
        count: usize,
    ) -> Result<Vec<String>, GamError> {
        let author = author_id.trim();
        let asset = asset_id.trim();
        if author.is_empty() || asset.is_empty() {
            return Err(GamError::Invariant("author_id and asset_id must not be empty".into()));
        }
        if !is_valid_sha256_hex(seed_sha256) {
            return Err(GamError::InvalidDigest(seed_sha256.to_string()));
        }
        if count == 0 {
            return Err(GamError::Invariant("requested reviewer count must be >= 1".into()));
        }

        let author_lower = author.to_ascii_lowercase();
        let mut ranked: Vec<(String, String)> = self
            .candidates
            .iter()
            .filter(|cand| !cand.trim().eq_ignore_ascii_case(author))
            .map(|cand| {
                let preimage = format!("{seed_sha256}:{asset}:{author_lower}:{}", cand.trim().to_ascii_lowercase());
                (sha256_hex(preimage.as_bytes()), cand.clone())
            })
            .collect();

        if ranked.is_empty() {
            return Err(GamError::Invariant("PeerReviewPool has no eligible non-author reviewers".into()));
        }
        ranked.sort();
        Ok(ranked.into_iter().take(count).map(|(_, id)| id).collect())
    }
}

/// Enforce `HACK-08` anti-Sybil limits (`< 2` prior 90d attestations, zero M3 cycles).
pub fn check_anti_sybil_peer_attestation(pairwise_90d: u64, creates_m3_cycle: bool) -> Result<(), GamError> {
    if creates_m3_cycle {
        return Err(GamError::CycleDetected("M3 PeerReviewPool attestation forms a cycle".into()));
    }
    if pairwise_90d >= MAX_PAIRWISE_PEER_ATTESTATIONS_90D {
        return Err(GamError::Invariant(format!(
            "pairwise PeerReviewPool attestations reached cap {MAX_PAIRWISE_PEER_ATTESTATIONS_90D}"
        )));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ExpeditionScope {
    OpenCommons,
    StudioOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpeditionMember {
    pub contributor_id: String,
    pub verified: bool,
    pub contribution_pts: u128,
    pub checkpoint_bps: u64,
    pub completed_seal_or_dailies: bool,
}

/// Non-FOMO cooperative milestone tracker (`CommonsNeighborhoodSet` + Rule P4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudioExpedition {
    pub expedition_id: String,
    pub title: String,
    pub scope: ExpeditionScope,
    pub window_start_unix: u64,
    pub window_end_unix: u64,
    members: BTreeMap<String, ExpeditionMember>,
}

impl StudioExpedition {
    pub fn new(
        expedition_id: impl Into<String>,
        title: impl Into<String>,
        scope: ExpeditionScope,
        window_start_unix: u64,
        window_end_unix: u64,
    ) -> Result<Self, GamError> {
        let expedition_id = expedition_id.into();
        let title = title.into();
        if expedition_id.trim().is_empty() || title.trim().is_empty() {
            return Err(GamError::Invariant("StudioExpedition id and title must not be empty".into()));
        }
        if window_end_unix < window_start_unix {
            return Err(GamError::Invariant("window_end_unix must be >= window_start_unix".into()));
        }
        Ok(Self {
            expedition_id,
            title,
            scope,
            window_start_unix,
            window_end_unix,
            members: BTreeMap::new(),
        })
    }

    pub fn upsert_member(&mut self, mut member: ExpeditionMember) -> Result<(), GamError> {
        let trimmed = member.contributor_id.trim().to_string();
        if trimmed.is_empty() {
            return Err(GamError::Invariant("ExpeditionMember contributor_id must not be empty".into()));
        }
        let key = trimmed.to_ascii_lowercase();
        member.contributor_id = trimmed;
        self.members.insert(key, member);
        Ok(())
    }

    pub fn mark_verified(&mut self, contributor_id: &str) -> Result<(), GamError> {
        let key = contributor_id.trim().to_ascii_lowercase();
        let m = self.members.get_mut(&key)
            .ok_or_else(|| GamError::Invariant(format!("unknown expedition member '{contributor_id}'")))?;
        m.verified = true;
        Ok(())
    }

    pub fn total_members(&self) -> u64 {
        self.members.len() as u64
    }

    pub fn verified_members(&self) -> u64 {
        self.members.values().filter(|m| m.verified).count() as u64
    }

    /// Exact Rule P4 predicate: `total_members >= 3 && verified_members == total_members`.
    pub fn neighborhood_complete(&self) -> bool {
        Self::is_neighborhood_complete_counts(self.total_members(), self.verified_members())
    }

    pub fn is_neighborhood_complete_counts(total_members: u64, verified_members: u64) -> bool {
        total_members >= MIN_EXPEDITION_MEMBERS && verified_members == total_members
    }

    pub fn completion_bps(&self) -> u64 {
        let total = self.total_members();
        if total == 0 {
            return 0;
        }
        div_round_bankers_u128((self.verified_members() as u128) * (BPS_ONE as u128), total as u128) as u64
    }

    /// Non-FOMO Live Expedition Seal check: substantive contribution (`>= 40` pts or
    /// seal/dailies) inside the window OR within 72h grace (`>= 5_000 bps` checkpoint).
    pub fn qualifies_for_live_seal(&self, contributor_id: &str, finished_at_unix: u64) -> Result<bool, GamError> {
        let key = contributor_id.trim().to_ascii_lowercase();
        let m = self.members.get(&key)
            .ok_or_else(|| GamError::Invariant(format!("unknown expedition member '{contributor_id}'")))?;
        let substantive = m.contribution_pts >= EXPEDITION_SUBSTANTIVE_FLOOR_PTS || m.completed_seal_or_dailies;
        if !m.verified || !substantive {
            return Ok(false);
        }
        let in_window = finished_at_unix >= self.window_start_unix && finished_at_unix <= self.window_end_unix;
        let grace_end = self.window_end_unix.saturating_add(EXPEDITION_GRACE_WINDOW_SECS);
        let in_grace = finished_at_unix > self.window_end_unix
            && finished_at_unix <= grace_end
            && m.checkpoint_bps >= EXPEDITION_GRACE_MIN_CHECKPOINT_BPS;
        Ok(in_window || in_grace)
    }

    /// Evergreen fallback seal ID permanently earnable after the live window closes.
    pub fn archival_edition_seal_id(&self) -> String {
        format!("{}:archival-edition", self.expedition_id.trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_handoff(from: &str, to: &str, attempt: u32, reopened: bool) -> StageHandoff {
        StageHandoff {
            handoff_id: "h-1".into(),
            asset_id: "asset-cotter-rock".into(),
            from_objective_id: "obj-stage1".into(),
            to_objective_id: "obj-stage2".into(),
            from_contributor_id: from.into(),
            to_contributor_id: to.into(),
            creative_brief_sha256: sha256_hex(b"brief-packet"),
            depends_on_upstream: true,
            upstream_verified: true,
            downstream_verified: true,
            downstream_attempt_index: attempt,
            upstream_reopened: reopened,
        }
    }

    fn mk_member(id: &str, pts: u128, ckpt: u64, verified: bool) -> ExpeditionMember {
        ExpeditionMember {
            contributor_id: id.into(),
            verified,
            contribution_pts: pts,
            checkpoint_bps: ckpt,
            completed_seal_or_dailies: false,
        }
    }

    #[test]
    fn clean_baton_rejects_self_handoff_and_enforces_attempt_1_and_cap() {
        let self_h = mk_handoff("did:qi:Alice", "  did:qi:alice ", 1, false);
        assert!(matches!(self_h.verify_clean_baton(), Err(GamError::Invariant(_))));

        let att2 = mk_handoff("did:qi:alice", "did:qi:bob", 2, false).verify_clean_baton().unwrap();
        assert!(!att2.clean_baton_verified && att2.bonus_pts_each == 0);
        assert!(!mk_handoff("did:qi:alice", "did:qi:bob", 1, true).verify_clean_baton().unwrap().clean_baton_verified);

        let handoffs: Vec<_> = (0..5)
            .map(|i| {
                let mut h = mk_handoff("did:qi:alice", "did:qi:bob", 1, false);
                h.handoff_id = format!("h-{i}");
                h.from_objective_id = format!("obj-{i}");
                h.to_objective_id = format!("obj-{}", i + 1);
                h
            })
            .collect();
        assert_eq!(evaluate_asset_clean_batons(&handoffs).unwrap(), 100);
    }

    #[test]
    fn peer_review_pool_is_deterministic_and_excludes_author() {
        let pool = PeerReviewPool::new(
            "commons-pool",
            vec!["did:qi:Alice".into(), "did:qi:bob".into(), "did:qi:carol".into(), " did:qi:alice ".into()],
        ).unwrap();
        assert_eq!(pool.candidates().len(), 3);

        let seed = sha256_hex(b"round-42-seed");
        let r1 = pool.assign_reviewer("did:qi:alice", "asset-1", &seed).unwrap();
        let r2 = pool.assign_reviewer("DID:QI:ALICE", "asset-1", &seed).unwrap();
        assert_eq!(r1, r2);
        assert!(!r1.eq_ignore_ascii_case("did:qi:alice"));

        let list = pool.assign_reviewers("did:qi:alice", "asset-1", &seed, 5).unwrap();
        assert_eq!(list.len(), 2);
        assert!(list.iter().all(|id| !id.eq_ignore_ascii_case("did:qi:alice")));

        let solo = PeerReviewPool::new("solo", vec!["did:qi:alice".into()]).unwrap();
        assert!(matches!(solo.assign_reviewer("did:qi:alice", "asset-1", &seed), Err(GamError::Invariant(_))));
        assert!(check_anti_sybil_peer_attestation(1, false).is_ok());
        assert!(matches!(check_anti_sybil_peer_attestation(2, false), Err(GamError::Invariant(_))));
        assert!(matches!(check_anti_sybil_peer_attestation(0, true), Err(GamError::CycleDetected(_))));
    }

    #[test]
    fn studio_expedition_rule_p4_and_non_fomo_grace() {
        let mut exp = StudioExpedition::new(
            "exp-cotter-2027", "Cotter River Watershed", ExpeditionScope::OpenCommons, 1_000, 2_000,
        ).unwrap();
        exp.upsert_member(mk_member("did:qi:alice", 50, 10_000, true)).unwrap();
        exp.upsert_member(mk_member("did:qi:bob", 40, 6_000, true)).unwrap();
        assert!(!exp.neighborhood_complete());

        exp.upsert_member(mk_member("did:qi:carol", 45, 5_000, false)).unwrap();
        assert!(!exp.neighborhood_complete());
        assert_eq!(exp.completion_bps(), 6_667);

        exp.mark_verified("did:qi:carol").unwrap();
        assert!(exp.neighborhood_complete());
        assert_eq!(exp.completion_bps(), BPS_ONE);
        assert!(exp.qualifies_for_live_seal("did:qi:carol", 2_000 + 3_600).unwrap());
        assert!(!exp.qualifies_for_live_seal("did:qi:carol", 2_000 + EXPEDITION_GRACE_WINDOW_SECS + 1).unwrap());
        assert_eq!(exp.archival_edition_seal_id(), "exp-cotter-2027:archival-edition");
    }
}
