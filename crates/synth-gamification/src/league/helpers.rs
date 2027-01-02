// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Internal aggregation, validation, quarantine locking, and digest-sealing
//! helpers for [`super::ProvenanceLeague`]. Zero floating-point arithmetic.

use std::collections::VecDeque;

use super::schema::{
    classify_routing_tier, LeagueDomain, LeagueIndices, ToolchainEpoch,
    MIN_SAMPLES_LEAVE_SPECIALIST, QUARANTINE_FIRST_PASS_BPS, QUARANTINE_STRIKE_THRESHOLD,
    QUARANTINE_WINDOW_TASKS,
};
use super::{EpochRescoreItem, LeagueEntry, LeagueStanding, ModelDomainRecord};
use crate::types::{div_round_bankers_u128, is_valid_sha256_hex, sha256_hex, GamError, BPS_ONE};

const RESCORE_DOMAIN_TAG: &[u8] = b"synthg:RegressionRescoreReport:v1\0";
const TICKET_DOMAIN_TAG: &[u8] = b"synthg:RestorationTicket:v1\0";

pub(super) fn validate_entry(entry: &LeagueEntry) -> Result<(), GamError> {
    if entry.attempt_id.trim().is_empty()
        || entry.model_id.trim().is_empty()
        || entry.epoch_id.trim().is_empty()
    {
        return Err(GamError::Invariant(
            "LeagueEntry attempt_id, model_id, and epoch_id must not be empty".into(),
        ));
    }
    if !is_valid_sha256_hex(&entry.base_weights_digest) {
        return Err(GamError::InvalidDigest(
            "base_weights_digest must be 64 lowercase hex".into(),
        ));
    }
    if !is_valid_sha256_hex(&entry.prompt_sha256) {
        return Err(GamError::InvalidDigest(
            "prompt_sha256 must be 64 lowercase hex".into(),
        ));
    }
    entry.indices.validate()
}

pub(super) fn push_strike(window: &mut VecDeque<bool>, struck: bool) {
    if window.len() == QUARANTINE_WINDOW_TASKS {
        window.pop_front();
    }
    window.push_back(struck);
}

fn current_epoch_first_pass(rec: &ModelDomainRecord) -> (u64, u64) {
    let mut count: u128 = 0;
    let mut sum: u128 = 0;
    for e in &rec.window {
        if e.epoch_id == rec.epoch_id {
            count += 1;
            sum += e.indices.first_pass_accuracy_bps as u128;
        }
    }
    if count == 0 {
        return (0, 0);
    }
    (count as u64, div_round_bankers_u128(sum, count) as u64)
}

pub(super) fn maybe_lock_quarantine(rec: &mut ModelDomainRecord) {
    let strikes = count_strikes(&rec.quarantine_window);
    let sample_count = rec.window.len() as u64;
    let agg = aggregate_indices(rec);
    let (epoch_samples, epoch_first_pass_bps) = current_epoch_first_pass(rec);
    let overall_below_floor = sample_count >= MIN_SAMPLES_LEAVE_SPECIALIST
        && !rec.non_punitive_rescore_active
        && agg.first_pass_accuracy_bps < QUARANTINE_FIRST_PASS_BPS;
    let epoch_below_floor = epoch_samples >= MIN_SAMPLES_LEAVE_SPECIALIST
        && epoch_first_pass_bps < QUARANTINE_FIRST_PASS_BPS;
    if strikes >= QUARANTINE_STRIKE_THRESHOLD || overall_below_floor || epoch_below_floor {
        if !rec.quarantine_locked {
            rec.quarantine_locked = true;
            rec.quarantine_origin_model_id = Some(rec.latest_model_id.clone());
        }
        rec.probation_active = false;
    }
}

pub(super) fn count_strikes(window: &VecDeque<bool>) -> u64 {
    window.iter().filter(|&&s| s).count() as u64
}

pub(super) fn aggregate_indices(rec: &ModelDomainRecord) -> LeagueIndices {
    if let Some(ov) = rec.override_indices {
        return ov;
    }
    let n = rec.window.len() as u128;
    if n == 0 {
        return LeagueIndices::default();
    }
    let mut sums = [0u128; 7];
    for e in &rec.window {
        for (slot, (_, v)) in sums.iter_mut().zip(e.indices.as_named_array()) {
            *slot += v as u128;
        }
    }
    LeagueIndices {
        first_pass_accuracy_bps: div_round_bankers_u128(sums[0], n) as u64,
        spec_adherence_bps: div_round_bankers_u128(sums[1], n) as u64,
        optimisation_efficiency_bps: div_round_bankers_u128(sums[2], n) as u64,
        verification_survival_bps: div_round_bankers_u128(sums[3], n) as u64,
        remediation_economy_bps: div_round_bankers_u128(sums[4], n) as u64,
        provenance_integrity_bps: div_round_bankers_u128(sums[5], n) as u64,
        capability_mastery_bps: div_round_bankers_u128(sums[6], n) as u64,
    }
}

pub(super) fn compute_net_yield_per_10k_tokens(total_net_pts: u128, total_tokens: u128) -> u128 {
    let den = total_tokens.max(1);
    let mult = BPS_ONE as u128;
    debug_assert!(mult < (1u128 << 14));
    if let Some(num) = total_net_pts.checked_mul(mult) {
        return div_round_bankers_u128(num, den);
    }
    let (q, r) = (total_net_pts / den, total_net_pts % den);
    let Some(base) = q.checked_mul(mult) else {
        return u128::MAX;
    };
    let mut r_q: u128 = 0;
    let mut rem: u128 = 0;
    for bit in (0..14).rev() {
        r_q <<= 1;
        if rem >= den - rem {
            rem -= den - rem;
            r_q += 1;
        } else {
            rem <<= 1;
        }
        if ((mult >> bit) & 1) == 1 {
            if rem >= den - r {
                rem -= den - r;
                r_q += 1;
            } else {
                rem += r;
            }
        }
    }
    let Some(main_q) = base.checked_add(r_q) else {
        return u128::MAX;
    };
    let half = den / 2;
    let round_up = if den.is_multiple_of(2) {
        rem > half || (rem == half && (main_q & 1) == 1)
    } else {
        rem > half
    };
    if round_up {
        main_q.saturating_add(1)
    } else {
        main_q
    }
}

pub(super) fn build_standing(rec: &ModelDomainRecord) -> LeagueStanding {
    let sample_count = rec.window.len() as u64;
    let indices = aggregate_indices(rec);
    let strikes = count_strikes(&rec.quarantine_window);
    let total_net = rec
        .window
        .iter()
        .fold(0u128, |a, e| a.saturating_add(e.net_score_pts));
    let total_tok = rec
        .window
        .iter()
        .fold(0u128, |a, e| a.saturating_add(e.total_tokens as u128));
    let energy_all_measured =
        !rec.window.is_empty() && rec.window.iter().all(|e| e.energy.is_measured());
    let quarantine_inherited = rec.quarantine_locked
        && rec
            .quarantine_origin_model_id
            .as_deref()
            .is_some_and(|orig| orig != rec.latest_model_id);
    let routing_tier = classify_routing_tier(
        sample_count,
        &indices,
        strikes,
        rec.quarantine_locked,
        rec.non_punitive_rescore_active,
        rec.probation_active,
    );
    LeagueStanding {
        base_weights_digest: rec.base_weights_digest.clone(),
        latest_model_id: rec.latest_model_id.clone(),
        known_aliases: rec.known_aliases.iter().cloned().collect(),
        domain: rec.domain,
        epoch_id: rec.epoch_id.clone(),
        sample_count,
        indices,
        net_yield_per_10k_tokens: compute_net_yield_per_10k_tokens(total_net, total_tok),
        energy_all_measured,
        quarantine_strikes_in_window: strikes,
        quarantine_locked: rec.quarantine_locked,
        quarantine_inherited,
        probation_active: rec.probation_active,
        needs_toolchain_refresh: rec.needs_toolchain_refresh,
        non_punitive_rescore_active: rec.non_punitive_rescore_active,
        routing_tier,
    }
}

fn push_len_str(buf: &mut Vec<u8>, s: &str) {
    buf.extend_from_slice(&(s.len() as u64).to_be_bytes());
    buf.extend_from_slice(s.as_bytes());
}

pub(super) fn make_ticket_id(
    digest: &str,
    domain: LeagueDomain,
    epoch_id: &str,
    defects: &[String],
) -> String {
    let mut buf = Vec::new();
    buf.extend_from_slice(TICKET_DOMAIN_TAG);
    push_len_str(&mut buf, digest);
    push_len_str(&mut buf, domain.as_str());
    push_len_str(&mut buf, epoch_id);
    buf.extend_from_slice(&(defects.len() as u64).to_be_bytes());
    for d in defects {
        push_len_str(&mut buf, d);
    }
    format!("restore-{}", &sha256_hex(&buf)[..16])
}

pub(super) fn seal_rescore_report(epoch: &ToolchainEpoch, items: &[EpochRescoreItem]) -> String {
    let mut buf = Vec::new();
    buf.extend_from_slice(RESCORE_DOMAIN_TAG);
    for s in [
        &epoch.epoch_id,
        &epoch.synth_git_sha,
        &epoch.etalon_git_sha,
        &epoch.policy_digest_sha256,
    ] {
        push_len_str(&mut buf, s);
    }
    buf.extend_from_slice(&epoch.opened_at_unix_secs.to_be_bytes());
    buf.extend_from_slice(&(items.len() as u64).to_be_bytes());
    for it in items {
        push_len_str(&mut buf, &it.base_weights_digest);
        push_len_str(&mut buf, it.domain.as_str());
        push_len_str(&mut buf, &it.previous_epoch_id);
        push_len_str(&mut buf, &it.new_epoch_id);
        for (_, v) in it.previous_indices.as_named_array() {
            buf.extend_from_slice(&v.to_be_bytes());
        }
        for (_, v) in it.recalibrated_indices.as_named_array() {
            buf.extend_from_slice(&v.to_be_bytes());
        }
        buf.push(u8::from(it.needs_toolchain_refresh));
    }
    sha256_hex(&buf)
}
