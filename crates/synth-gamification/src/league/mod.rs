// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Seven-domain, seven-index Provenance League, routing tiers, three-strike
//! `base_weights_digest` Quarantine inheritance, non-punitive `ToolchainEpoch`
//! re-scoring (`COV-07`), and four-axis Pareto dominance.
//!
//! Ranks strictly [`ActorKind::ModelProcessAgent`] entries; natural persons are
//! unconditionally excluded with [`GamError::HumanProtectionViolation`].
//! All arithmetic uses exact integers / basis points with zero floating point.

mod helpers;
pub mod schema;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_regressions;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use helpers::{
    aggregate_indices, build_standing, make_ticket_id, maybe_lock_quarantine, push_strike,
    seal_rescore_report, validate_entry,
};
pub use schema::*;

use crate::types::{is_valid_sha256_hex, ActorKind, GamError, SlashViolationClass};

/// Single AI `ModelProcessAgent` submission record admitted to a domain ledger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeagueEntry {
    pub attempt_id: String,
    pub actor: ActorKind,
    pub model_id: String,
    pub base_weights_digest: String,
    pub prompt_sha256: String,
    pub domain: LeagueDomain,
    pub epoch_id: String,
    pub is_substantive: bool,
    pub indices: LeagueIndices,
    pub net_score_pts: u128,
    pub total_tokens: u64,
    pub energy: EnergyObservation,
    pub violations: Vec<SlashViolationClass>,
}

/// Isolated benchmark proof passed to [`ProvenanceLeague::attempt_requalification`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequalificationTask {
    pub attempt_id: String,
    pub actor: ActorKind,
    pub indices: LeagueIndices,
    pub violations: Vec<SlashViolationClass>,
    pub deterministic_replay_verified: bool,
}

/// Non-punitive recalibration update applied during [`ProvenanceLeague::rescore_for_epoch`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EpochRescoreUpdate {
    pub base_weights_digest: String,
    pub domain: LeagueDomain,
    pub recalibrated_indices: LeagueIndices,
    pub newly_detected_defect_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestorationTicket {
    pub ticket_id: String,
    pub base_weights_digest: String,
    pub domain: LeagueDomain,
    pub epoch_id: String,
    pub defect_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EpochRescoreItem {
    pub base_weights_digest: String,
    pub domain: LeagueDomain,
    pub previous_epoch_id: String,
    pub new_epoch_id: String,
    pub previous_indices: LeagueIndices,
    pub recalibrated_indices: LeagueIndices,
    pub needs_toolchain_refresh: bool,
    pub slashes_issued: u64,
    pub quarantine_strikes_issued: u64,
    pub prior_awards_revoked: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegressionRescoreReport {
    pub new_epoch: ToolchainEpoch,
    pub items: Vec<EpochRescoreItem>,
    pub restoration_tickets: Vec<RestorationTicket>,
    pub total_retroactive_slashes: u64,
    pub total_retroactive_strikes: u64,
    pub total_awards_revoked: u64,
    pub report_digest_sha256: String,
}

/// Aggregated deterministic domain standing keyed by `(base_weights_digest, domain)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeagueStanding {
    pub base_weights_digest: String,
    pub latest_model_id: String,
    pub known_aliases: Vec<String>,
    pub domain: LeagueDomain,
    pub epoch_id: String,
    pub sample_count: u64,
    pub indices: LeagueIndices,
    pub net_yield_per_10k_tokens: u128,
    pub energy_all_measured: bool,
    pub quarantine_strikes_in_window: u64,
    pub quarantine_locked: bool,
    pub quarantine_inherited: bool,
    pub probation_active: bool,
    pub needs_toolchain_refresh: bool,
    pub non_punitive_rescore_active: bool,
    pub routing_tier: RoutingTier,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct ModelDomainRecord {
    pub(super) base_weights_digest: String,
    pub(super) domain: LeagueDomain,
    pub(super) epoch_id: String,
    pub(super) latest_model_id: String,
    pub(super) known_aliases: BTreeSet<String>,
    pub(super) seen_attempt_ids: BTreeSet<String>,
    pub(super) window: VecDeque<LeagueEntry>,
    pub(super) quarantine_window: VecDeque<bool>,
    pub(super) quarantine_locked: bool,
    pub(super) quarantine_origin_model_id: Option<String>,
    pub(super) probation_active: bool,
    pub(super) override_indices: Option<LeagueIndices>,
    pub(super) non_punitive_rescore_active: bool,
    pub(super) needs_toolchain_refresh: bool,
    pub(super) historical_snapshots: Vec<(String, LeagueIndices)>,
}

/// Deterministic Provenance League keyed by `(base_weights_digest, LeagueDomain)`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProvenanceLeague {
    records: BTreeMap<(String, LeagueDomain), ModelDomainRecord>,
    epochs: BTreeMap<String, ToolchainEpoch>,
    active_epoch_id: Option<String>,
}

impl ProvenanceLeague {
    pub fn new() -> Self {
        Self::default()
    }

    /// Admit an AI submission entry. Unconditionally rejects [`ActorKind::NaturalPerson`].
    pub fn record_league_entry(&mut self, entry: LeagueEntry) -> Result<LeagueStanding, GamError> {
        if !entry.actor.is_slashable() {
            return Err(GamError::HumanProtectionViolation(
                "NaturalPerson cannot enter AI Provenance League or Quarantine".into(),
            ));
        }
        validate_entry(&entry)?;
        let key = (entry.base_weights_digest.clone(), entry.domain);
        let is_approved_active_epoch = self.active_epoch_id.as_deref()
            == Some(entry.epoch_id.as_str())
            && self.epochs.contains_key(&entry.epoch_id);
        if let Some(active) = self.active_epoch_id.as_deref() {
            if entry.epoch_id != active {
                return Err(GamError::Invariant(format!(
                    "LeagueEntry epoch_id '{}' rejected: active epoch is '{}' (rollback or unapproved epoch hop)",
                    entry.epoch_id, active
                )));
            }
        }
        if let Some(existing) = self.records.get(&key) {
            if existing.epoch_id != entry.epoch_id && !is_approved_active_epoch {
                return Err(GamError::Invariant(format!(
                    "LeagueEntry epoch_id '{}' rejected: record epoch is '{}' and target epoch is not approved",
                    entry.epoch_id, existing.epoch_id
                )));
            }
            if existing.seen_attempt_ids.contains(&entry.attempt_id) {
                return Err(GamError::Invariant(format!(
                    "duplicate attempt_id '{}' for base_weights_digest '{}'",
                    entry.attempt_id, entry.base_weights_digest
                )));
            }
        }
        if self.active_epoch_id.is_none() {
            self.active_epoch_id = Some(entry.epoch_id.clone());
        }
        let rec = self.records.entry(key).or_insert_with(|| ModelDomainRecord {
            base_weights_digest: entry.base_weights_digest.clone(),
            domain: entry.domain,
            epoch_id: entry.epoch_id.clone(),
            latest_model_id: entry.model_id.clone(),
            known_aliases: BTreeSet::new(),
            seen_attempt_ids: BTreeSet::new(),
            window: VecDeque::new(),
            quarantine_window: VecDeque::new(),
            quarantine_locked: false,
            quarantine_origin_model_id: None,
            probation_active: false,
            override_indices: None,
            non_punitive_rescore_active: false,
            needs_toolchain_refresh: false,
            historical_snapshots: Vec::new(),
        });
        rec.seen_attempt_ids.insert(entry.attempt_id.clone());
        rec.latest_model_id = entry.model_id.clone();
        rec.known_aliases.insert(entry.model_id.clone());

        if entry.is_substantive {
            // Preserve rolling task window, strike history, and needs_toolchain_refresh across approved epoch transitions.
            if rec.epoch_id != entry.epoch_id {
                let prev = aggregate_indices(rec);
                rec.historical_snapshots.push((rec.epoch_id.clone(), prev));
                rec.epoch_id = entry.epoch_id.clone();
            }
            rec.override_indices = None;
            rec.non_punitive_rescore_active = false;
            if rec.window.len() == ROLLING_WINDOW_TASKS {
                rec.window.pop_front();
            }
            let struck = entry.violations.iter().copied().any(is_quarantine_severe_violation);
            push_strike(&mut rec.quarantine_window, struck);
            rec.window.push_back(entry);
            maybe_lock_quarantine(rec);
        } else if entry.violations.contains(&SlashViolationClass::FraudSpoofing) {
            push_strike(&mut rec.quarantine_window, true);
            maybe_lock_quarantine(rec);
        }
        Ok(build_standing(rec))
    }

    pub fn standing(&self, base_weights_digest: &str, domain: LeagueDomain) -> Option<LeagueStanding> {
        self.records
            .get(&(base_weights_digest.to_owned(), domain))
            .map(build_standing)
    }

    /// Anti-whitewashing re-qualification: 5 clean isolated benchmarks re-enter
    /// strictly at `SpecialistCandidate` (never directly to `PremierBuilder`).
    pub fn attempt_requalification(
        &mut self,
        actor: ActorKind,
        base_weights_digest: &str,
        domain: LeagueDomain,
        tasks: &[RequalificationTask],
    ) -> Result<bool, GamError> {
        if !actor.is_slashable() {
            return Err(GamError::HumanProtectionViolation(
                "NaturalPerson is never subject to Quarantine re-qualification".into(),
            ));
        }
        if !is_valid_sha256_hex(base_weights_digest) {
            return Err(GamError::InvalidDigest("base_weights_digest must be 64 lowercase hex".into()));
        }
        let rec = self
            .records
            .get_mut(&(base_weights_digest.to_owned(), domain))
            .ok_or_else(|| GamError::Invariant("unknown (base_weights_digest, domain)".into()))?;
        if !rec.quarantine_locked || tasks.len() < REQUALIFICATION_REQUIRED_PASSES {
            return Ok(false);
        }
        let mut distinct = BTreeSet::new();
        for t in tasks {
            if !t.actor.is_slashable() {
                return Err(GamError::HumanProtectionViolation(
                    "requalification task cannot target NaturalPerson".into(),
                ));
            }
            t.indices.validate()?;
            if t.attempt_id.trim().is_empty()
                || !distinct.insert(t.attempt_id.as_str())
                || !t.violations.is_empty()
                || !t.deterministic_replay_verified
                || t.indices.first_pass_accuracy_bps < REQUALIFICATION_MIN_FIRST_PASS_BPS
            {
                return Ok(false);
            }
        }
        rec.quarantine_locked = false;
        rec.quarantine_origin_model_id = None;
        rec.quarantine_window.clear();
        rec.window.clear();
        rec.override_indices = None;
        rec.probation_active = true;
        Ok(true)
    }

    /// Non-punitive `ToolchainEpoch` recalibration (`COV-07`): updates indices
    /// and flags `needs_toolchain_refresh` / `RestorationTicket`s without issuing
    /// retroactive slashes, quarantine strikes, or award revocations.
    pub fn rescore_for_epoch(
        &mut self,
        new_epoch: ToolchainEpoch,
        updates: &[EpochRescoreUpdate],
    ) -> Result<RegressionRescoreReport, GamError> {
        new_epoch.validate()?;
        if self.epochs.contains_key(&new_epoch.epoch_id)
            || self.active_epoch_id.as_deref() == Some(new_epoch.epoch_id.as_str())
            || self.records.values().any(|r| {
                r.epoch_id == new_epoch.epoch_id
                    || r.historical_snapshots
                        .iter()
                        .any(|(e, _)| e == &new_epoch.epoch_id)
            })
        {
            return Err(GamError::Invariant(format!(
                "ToolchainEpoch '{}' already exists and cannot be overwritten",
                new_epoch.epoch_id
            )));
        }
        if let Some(active) = self
            .active_epoch_id
            .as_deref()
            .and_then(|id| self.epochs.get(id))
        {
            if new_epoch.opened_at_unix_secs < active.opened_at_unix_secs {
                return Err(GamError::Invariant(format!(
                    "ToolchainEpoch '{}' opened_at_unix_secs ({}) precedes active epoch '{}' ({})",
                    new_epoch.epoch_id,
                    new_epoch.opened_at_unix_secs,
                    active.epoch_id,
                    active.opened_at_unix_secs
                )));
            }
        }
        let mut seen = BTreeSet::new();
        for u in updates {
            if !is_valid_sha256_hex(&u.base_weights_digest) {
                return Err(GamError::InvalidDigest("update base_weights_digest must be 64 lowercase hex".into()));
            }
            u.recalibrated_indices.validate()?;
            let key = (u.base_weights_digest.clone(), u.domain);
            if !seen.insert(key.clone()) {
                return Err(GamError::Invariant("duplicate (base_weights_digest, domain) in rescore batch".into()));
            }
            if !self.records.contains_key(&key) {
                return Err(GamError::Invariant(format!(
                    "rescore target ({}, {}) not found in league",
                    u.base_weights_digest,
                    u.domain.as_str()
                )));
            }
            if u.newly_detected_defect_ids.iter().any(|d| d.trim().is_empty()) {
                return Err(GamError::Invariant("newly_detected_defect_ids must not contain empty entries".into()));
            }
        }
        let mut items = Vec::with_capacity(updates.len());
        let mut tickets = Vec::new();
        for u in updates {
            let key = (u.base_weights_digest.clone(), u.domain);
            let Some(rec) = self.records.get_mut(&key) else {
                return Err(GamError::Invariant(format!(
                    "rescore target ({}, {}) not found in league",
                    u.base_weights_digest,
                    u.domain.as_str()
                )));
            };
            let prev_epoch = rec.epoch_id.clone();
            let prev_indices = aggregate_indices(rec);
            rec.historical_snapshots.push((prev_epoch.clone(), prev_indices));
            let needs_refresh = !u.newly_detected_defect_ids.is_empty()
                || u.recalibrated_indices.mean_bps() < prev_indices.mean_bps();
            rec.epoch_id = new_epoch.epoch_id.clone();
            rec.override_indices = Some(u.recalibrated_indices);
            rec.non_punitive_rescore_active = true;
            if needs_refresh {
                rec.needs_toolchain_refresh = true;
                tickets.push(RestorationTicket {
                    ticket_id: make_ticket_id(&u.base_weights_digest, u.domain, &new_epoch.epoch_id, &u.newly_detected_defect_ids),
                    base_weights_digest: u.base_weights_digest.clone(),
                    domain: u.domain,
                    epoch_id: new_epoch.epoch_id.clone(),
                    defect_ids: u.newly_detected_defect_ids.clone(),
                });
            }
            items.push(EpochRescoreItem {
                base_weights_digest: u.base_weights_digest.clone(),
                domain: u.domain,
                previous_epoch_id: prev_epoch,
                new_epoch_id: new_epoch.epoch_id.clone(),
                previous_indices: prev_indices,
                recalibrated_indices: u.recalibrated_indices,
                needs_toolchain_refresh: needs_refresh,
                slashes_issued: 0,
                quarantine_strikes_issued: 0,
                prior_awards_revoked: 0,
            });
        }
        self.active_epoch_id = Some(new_epoch.epoch_id.clone());
        self.epochs.insert(new_epoch.epoch_id.clone(), new_epoch.clone());
        let report_digest_sha256 = seal_rescore_report(&new_epoch, &items);
        Ok(RegressionRescoreReport {
            new_epoch,
            items,
            restoration_tickets: tickets,
            total_retroactive_slashes: 0,
            total_retroactive_strikes: 0,
            total_awards_revoked: 0,
            report_digest_sha256,
        })
    }

    pub fn active_epoch_id(&self) -> Option<&str> {
        self.active_epoch_id.as_deref()
    }
}
