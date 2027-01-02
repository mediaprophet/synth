// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Unified 3-layer integer-bps payout engine, efficiency ratio calculation,
//! exact 40/60 escrow split conservation, and unit-tag firewall enforcement.
//! Zero floating-point arithmetic is permitted in any scoring path.

use serde::{Deserialize, Serialize};

use crate::slashes::{evaluate_and_cap_slashes, SlashEvent, SlashSummary};
use crate::types::{
    check_point_unit_firewall, div_round_bankers_u128, ActorKind, GamError, UnitTag, BPS_ONE,
};

/// Hard floor on efficiency ratio (`0.25x = 2_500 bps`, Doc 02 §3.1).
pub const MIN_EFFICIENCY_RATIO_BPS: u64 = 2_500;

/// Hard ceiling on efficiency ratio (`1.75x = 17_500 bps`, Doc 02 §3.1).
pub const MAX_EFFICIENCY_RATIO_BPS: u64 = 17_500;

/// Hard ceiling on combined quality × efficiency multiplier (`2.00x = 20_000 bps`).
pub const MAX_COMBINED_MULT_BPS: u64 = 20_000;

/// Immediate provisional vest fraction for `ModelProcessAgent` payouts (`40.00%`).
pub const IMMEDIATE_VEST_BPS: u64 = 4_000;

/// Canonical input to the unified 3-layer core payout engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreInput {
    pub actor: ActorKind,
    pub unit_tag: UnitTag,
    pub base_points: u128,
    pub quality_mult_bps: u64,
    pub capability_grade_cap_bps: Option<u64>,
    pub efficiency_ratio_bps: u64,
    pub capped_bonus_pts: u128,
    pub slash_events: Vec<SlashEvent>,
}

/// Deterministic zero-float payout breakdown emitted by [`compute_core_score`].
///
/// Conservation invariant: `immediate_pts + escrowed_pts == net_score_pts` holds
/// identically for both [`ActorKind::NaturalPerson`] and [`ActorKind::ModelProcessAgent`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreBreakdown {
    pub actor: ActorKind,
    pub unit_tag: UnitTag,
    pub base_points: u128,
    pub effective_quality_mult_bps: u64,
    pub combined_mult_bps: u64,
    pub gross_core_pts: u128,
    pub capped_bonus_pts: u128,
    pub slash_summary: SlashSummary,
    pub net_score_pts: u128,
    pub progress_pts: u128,
    pub immediate_pts: u128,
    pub escrowed_pts: u128,
}

/// Exact overflow-free `round_bankers(amount * mult_bps / BPS_ONE)` on `u128`.
///
/// Calls [`div_round_bankers_u128`] directly whenever `amount * mult_bps` fits
/// in `u128`, falling back to quotient/remainder decomposition near `u128::MAX`
/// and saturating only when the true mathematical result exceeds `u128::MAX`.
fn mul_bps_round_bankers_u128(amount: u128, mult_bps: u64) -> u128 {
    let den = BPS_ONE as u128;
    let m = mult_bps as u128;
    if let Some(prod) = amount.checked_mul(m) {
        return div_round_bankers_u128(prod, den);
    }
    let q = amount / den;
    let r = amount % den;
    // r <= 9_999 and m <= u64::MAX, so r * m cannot overflow u128.
    let r_prod = r * m;
    let frac_q = r_prod / den;
    let frac_rem = r_prod % den;
    let main_q = match q.checked_mul(m).and_then(|v| v.checked_add(frac_q)) {
        Some(v) => v,
        None => return u128::MAX,
    };
    let half = den / 2;
    let round_up = frac_rem > half || (frac_rem == half && (main_q & 1) == 1);
    if round_up {
        main_q.saturating_add(1)
    } else {
        main_q
    }
}

/// Overflow-free `q_base + round_bankers(r * k / den)` for `0 <= r < den` and `0 <= k < 2^14`.
fn scaled_rem_round_bankers_u128(q_base: u128, r: u128, k: u64, den: u128) -> u128 {
    let mut q_acc: u128 = 0;
    let mut rem: u128 = 0;
    for bit in (0..14).rev() {
        q_acc <<= 1;
        if rem >= den - rem {
            rem -= den - rem;
            q_acc += 1;
        } else {
            rem <<= 1;
        }
        if ((k >> bit) & 1) == 1 {
            if rem >= den - r {
                rem -= den - r;
                q_acc += 1;
            } else {
                rem += r;
            }
        }
    }
    let total_q = q_base + q_acc;
    let half = den / 2;
    let round_up = if den.is_multiple_of(2) {
        rem > half || (rem == half && (total_q & 1) == 1)
    } else {
        rem > half
    };
    if round_up {
        total_q + 1
    } else {
        total_q
    }
}

/// Compute exact integer efficiency ratio `round_bankers(par_tokens * BPS_ONE / max(actual_tokens, 1))`,
/// clamped strictly to `[2_500, 17_500]` bps (Doc 02 §3.1) for `par_tokens > 0`, and returning `0`
/// when `par_tokens == 0`. Overflow-free across the entire `u128` range.
pub fn compute_efficiency_ratio_bps(par_tokens: u128, actual_tokens: u128) -> u64 {
    if par_tokens == 0 {
        return 0;
    }
    let den = actual_tokens.max(1);
    if let Some(num) = par_tokens.checked_mul(BPS_ONE as u128) {
        return div_round_bankers_u128(num, den)
            .clamp(MIN_EFFICIENCY_RATIO_BPS as u128, MAX_EFFICIENCY_RATIO_BPS as u128)
            as u64;
    }
    let q = par_tokens / den;
    if q >= 2 {
        return MAX_EFFICIENCY_RATIO_BPS;
    }
    let r = par_tokens % den;
    scaled_rem_round_bankers_u128(q * (BPS_ONE as u128), r, BPS_ONE, den)
        .clamp(MIN_EFFICIENCY_RATIO_BPS as u128, MAX_EFFICIENCY_RATIO_BPS as u128) as u64
}

/// Evaluate the Unified 3-Layer Payout (`Doc 13 §3.1`, `Doc 02 §3.1`).
///
/// 1. Enforces [`check_point_unit_firewall`] FIRST so non-point settlement or
///    recovery tags never enter `ProductionPointUnit` accounting.
/// 2. For [`ActorKind::NaturalPerson`]: awards `progress_pts = base_points + capped_bonus_pts`
///    with zero token scaling, zero slashes, and zero quarantine strikes.
/// 3. For [`ActorKind::ModelProcessAgent`]:
///    - `bounded_q = quality_mult_bps.min(20_000)`
///    - `effective_q = bounded_q.min(capability_grade_cap_bps.unwrap_or(20_000))`
///    - `effective_eff = efficiency_ratio_bps.clamp(2_500, 17_500)`
///    - `combined_mult = round_bankers(effective_q * effective_eff / 10_000).min(20_000)`
///    - `gross_core = round_bankers(base_points * combined_mult / 10_000)`
///    - `effective_bonus = if effective_q == 0 { 0 } else { capped_bonus_pts }`
///    - `net_score = max(0, gross_core + effective_bonus - total_penalty_pts)`
///    - `immediate_pts = round_bankers(net_score * 4_000 / 10_000)`
///    - `escrowed_pts = net_score - immediate_pts` (exact conservation).
pub fn compute_core_score(input: &ScoreInput) -> Result<ScoreBreakdown, GamError> {
    check_point_unit_firewall(input.unit_tag)?;

    let slash_summary =
        evaluate_and_cap_slashes(input.actor, input.base_points, &input.slash_events)?;

    if !input.actor.is_slashable() {
        let progress_pts = input.base_points.saturating_add(input.capped_bonus_pts);
        return Ok(ScoreBreakdown {
            actor: input.actor,
            unit_tag: input.unit_tag,
            base_points: input.base_points,
            effective_quality_mult_bps: BPS_ONE,
            combined_mult_bps: BPS_ONE,
            gross_core_pts: input.base_points,
            capped_bonus_pts: input.capped_bonus_pts,
            slash_summary,
            net_score_pts: progress_pts,
            progress_pts,
            immediate_pts: progress_pts,
            escrowed_pts: 0,
        });
    }

    let bounded_q = input.quality_mult_bps.min(MAX_COMBINED_MULT_BPS);
    let effective_q = bounded_q.min(input.capability_grade_cap_bps.unwrap_or(MAX_COMBINED_MULT_BPS));
    let effective_eff = input.efficiency_ratio_bps.clamp(MIN_EFFICIENCY_RATIO_BPS, MAX_EFFICIENCY_RATIO_BPS);
    let combined_mult = if effective_q == 0 {
        0
    } else {
        div_round_bankers_u128((effective_q as u128) * (effective_eff as u128), BPS_ONE as u128)
            .min(MAX_COMBINED_MULT_BPS as u128) as u64
    };
    let gross_core = mul_bps_round_bankers_u128(input.base_points, combined_mult);
    let effective_bonus = if effective_q == 0 { 0 } else { input.capped_bonus_pts };
    let penalty = slash_summary.total_penalty_pts;
    let net_score = if effective_bonus >= penalty {
        gross_core.saturating_add(effective_bonus - penalty)
    } else {
        gross_core.saturating_sub(penalty - effective_bonus)
    };

    let immediate_pts = mul_bps_round_bankers_u128(net_score, IMMEDIATE_VEST_BPS);
    let escrowed_pts = net_score - immediate_pts;

    Ok(ScoreBreakdown {
        actor: input.actor,
        unit_tag: input.unit_tag,
        base_points: input.base_points,
        effective_quality_mult_bps: effective_q,
        combined_mult_bps: combined_mult,
        gross_core_pts: gross_core,
        capped_bonus_pts: effective_bonus,
        slash_summary,
        net_score_pts: net_score,
        progress_pts: net_score,
        immediate_pts,
        escrowed_pts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{sha256_hex, SlashViolationClass};

    fn mk_slash(id: &str, class: SlashViolationClass, root: &str, pts: u128, severe: bool) -> SlashEvent {
        SlashEvent {
            event_id: id.into(),
            attempt_id: "att-1".into(),
            actor: ActorKind::ModelProcessAgent,
            violation_class: class,
            root_cause_key: root.into(),
            raw_penalty_pts: pts,
            quarantine_severe: severe,
            evidence_digest_sha256: sha256_hex(id.as_bytes()),
        }
    }

    #[test]
    fn unit_firewall_rejects_all_four_non_point_tags_for_both_actors() {
        let forbidden = [
            UnitTag::ContributionProvenanceUnit,
            UnitTag::ResourceObservationUnit,
            UnitTag::FiduciarySettlementUnit,
            UnitTag::FiniteRecoveryShare,
        ];
        for actor in [ActorKind::NaturalPerson, ActorKind::ModelProcessAgent] {
            for tag in forbidden {
                let input = ScoreInput {
                    actor,
                    unit_tag: tag,
                    base_points: 1_000,
                    quality_mult_bps: BPS_ONE,
                    capability_grade_cap_bps: None,
                    efficiency_ratio_bps: BPS_ONE,
                    capped_bonus_pts: 0,
                    slash_events: Vec::new(),
                };
                assert!(matches!(
                    compute_core_score(&input),
                    Err(GamError::UnitConflationViolation(_))
                ));
            }
        }
    }

    #[test]
    fn natural_person_gets_unscaled_unslashed_progress_pts() {
        let input = ScoreInput {
            actor: ActorKind::NaturalPerson,
            unit_tag: UnitTag::ProductionPointUnit,
            base_points: 1_000,
            quality_mult_bps: 15_000,
            capability_grade_cap_bps: Some(5_000),
            efficiency_ratio_bps: 2_500,
            capped_bonus_pts: 120,
            slash_events: vec![SlashEvent {
                event_id: "s1".into(),
                attempt_id: "att-1".into(),
                actor: ActorKind::NaturalPerson,
                violation_class: SlashViolationClass::FraudSpoofing,
                root_cause_key: "ignore-me".into(),
                raw_penalty_pts: 500,
                quarantine_severe: true,
                evidence_digest_sha256: sha256_hex(b"s1"),
            }],
        };
        let out = compute_core_score(&input).unwrap();
        assert_eq!(out.effective_quality_mult_bps, BPS_ONE);
        assert_eq!(out.combined_mult_bps, BPS_ONE);
        assert_eq!(out.gross_core_pts, 1_000);
        assert_eq!(out.progress_pts, 1_120);
        assert_eq!(out.net_score_pts, 1_120);
        assert_eq!(out.immediate_pts, 1_120);
        assert_eq!(out.escrowed_pts, 0);
        assert_eq!(out.slash_summary.total_penalty_pts, 0);
        assert_eq!(out.slash_summary.quarantine_strike_count, 0);
        assert_eq!(out.slash_summary.rejected_human_slash_attempts, 1);
    }

    #[test]
    fn doc13_worked_example_and_capability_cap() {
        // Doc 13 §3.4: Base 1000 * Platinum 14000 * par 10000 = 1400; +150 bonus = 1550 -> 620 / 930.
        let doc13 = ScoreInput {
            actor: ActorKind::ModelProcessAgent,
            unit_tag: UnitTag::ProductionPointUnit,
            base_points: 1_000,
            quality_mult_bps: 14_000,
            capability_grade_cap_bps: None,
            efficiency_ratio_bps: BPS_ONE,
            capped_bonus_pts: 150,
            slash_events: Vec::new(),
        };
        let out = compute_core_score(&doc13).unwrap();
        assert_eq!(out.gross_core_pts, 1_400);
        assert_eq!(out.net_score_pts, 1_550);
        assert_eq!(out.immediate_pts, 620);
        assert_eq!(out.escrowed_pts, 930);
        assert_eq!(out.immediate_pts + out.escrowed_pts, out.net_score_pts);

        // Capability mastery caps effective quality without double multiplying.
        let capped = ScoreInput {
            quality_mult_bps: 15_000,
            capability_grade_cap_bps: Some(12_500),
            efficiency_ratio_bps: 17_500,
            ..doc13
        };
        let out2 = compute_core_score(&capped).unwrap();
        assert_eq!(out2.effective_quality_mult_bps, 12_500);
        // 12500 * 17500 / 10000 = 21875 -> clamped to 20000 (2.00x).
        assert_eq!(out2.combined_mult_bps, 20_000);
        assert_eq!(out2.gross_core_pts, 2_000);
        assert_eq!(out2.net_score_pts, 2_150);
        assert_eq!(out2.immediate_pts + out2.escrowed_pts, out2.net_score_pts);
    }

    #[test]
    fn escrow_40_60_conservation_across_odd_remainders_and_slashes() {
        for net in 0u128..=103 {
            let input = ScoreInput {
                actor: ActorKind::ModelProcessAgent,
                unit_tag: UnitTag::ProductionPointUnit,
                base_points: net,
                quality_mult_bps: BPS_ONE,
                capability_grade_cap_bps: None,
                efficiency_ratio_bps: BPS_ONE,
                capped_bonus_pts: 0,
                slash_events: Vec::new(),
            };
            let out = compute_core_score(&input).unwrap();
            assert_eq!(out.net_score_pts, net);
            assert_eq!(out.immediate_pts + out.escrowed_pts, net);
        }

        // Slash reduces net score cleanly and floors at zero without underflow.
        let slashed = ScoreInput {
            actor: ActorKind::ModelProcessAgent,
            unit_tag: UnitTag::ProductionPointUnit,
            base_points: 100,
            quality_mult_bps: BPS_ONE,
            capability_grade_cap_bps: None,
            efficiency_ratio_bps: BPS_ONE,
            capped_bonus_pts: 10,
            slash_events: vec![mk_slash("f1", SlashViolationClass::FraudSpoofing, "spoof", 300, true)],
        };
        let out = compute_core_score(&slashed).unwrap();
        assert_eq!(out.net_score_pts, 0);
        assert_eq!(out.immediate_pts, 0);
        assert_eq!(out.escrowed_pts, 0);

        // Partial slash: gross 1000 + bonus 3 - cap 250 = 753 -> 40% is 301.2 -> 301 / 452.
        let partial = ScoreInput {
            base_points: 1_000,
            capped_bonus_pts: 3,
            slash_events: vec![
                mk_slash("e1", SlashViolationClass::PrematureCompletion, "a", 150, true),
                mk_slash("e2", SlashViolationClass::ShaderBypass, "b", 140, true),
            ],
            ..slashed
        };
        let out2 = compute_core_score(&partial).unwrap();
        assert_eq!(out2.net_score_pts, 753);
        assert_eq!(out2.immediate_pts, 301);
        assert_eq!(out2.escrowed_pts, 452);
        assert_eq!(out2.immediate_pts + out2.escrowed_pts, 753);
    }

    #[test]
    fn efficiency_ratio_handles_zero_clamping_and_u128_max_without_overflow() {
        assert_eq!(compute_efficiency_ratio_bps(0, 0), 0);
        assert_eq!(compute_efficiency_ratio_bps(0, 1_000), 0);
        assert_eq!(compute_efficiency_ratio_bps(1, 0), 10_000);
        assert_eq!(compute_efficiency_ratio_bps(100, 0), MAX_EFFICIENCY_RATIO_BPS);
        assert_eq!(compute_efficiency_ratio_bps(1_000, 1_000), 10_000);
        assert_eq!(compute_efficiency_ratio_bps(1_000, 400), MAX_EFFICIENCY_RATIO_BPS);
        assert_eq!(compute_efficiency_ratio_bps(1_000, 2_000), 5_000);
        assert_eq!(compute_efficiency_ratio_bps(1_000, 4_000), MIN_EFFICIENCY_RATIO_BPS);
        assert_eq!(compute_efficiency_ratio_bps(1_000, 100_000), MIN_EFFICIENCY_RATIO_BPS);
        // Banker's rounding inside [2_500, 17_500]: 5000.5 -> 5000, 5001.5 -> 5002.
        assert_eq!(compute_efficiency_ratio_bps(10_001, 20_000), 5_000);
        assert_eq!(compute_efficiency_ratio_bps(10_003, 20_000), 5_002);
        // Values below floor clamp up to 2_500 (0.25x).
        assert_eq!(compute_efficiency_ratio_bps(1, 20_000), MIN_EFFICIENCY_RATIO_BPS);
        assert_eq!(compute_efficiency_ratio_bps(3, 20_000), MIN_EFFICIENCY_RATIO_BPS);
        // Extreme u128::MAX values.
        assert_eq!(compute_efficiency_ratio_bps(u128::MAX, u128::MAX), 10_000);
        assert_eq!(compute_efficiency_ratio_bps(u128::MAX - 1, u128::MAX), 10_000);
        assert_eq!(compute_efficiency_ratio_bps(u128::MAX, u128::MAX / 2), MAX_EFFICIENCY_RATIO_BPS);
        assert_eq!(compute_efficiency_ratio_bps(u128::MAX / 2, u128::MAX), 5_000);
        assert_eq!(compute_efficiency_ratio_bps(u128::MAX / 5, u128::MAX), MIN_EFFICIENCY_RATIO_BPS);
        assert_eq!(compute_efficiency_ratio_bps(u128::MAX, 1), MAX_EFFICIENCY_RATIO_BPS);
    }

    #[test]
    fn core_score_clamps_untrusted_multipliers_and_suppresses_zero_quality_bonus() {
        let base = ScoreInput {
            actor: ActorKind::ModelProcessAgent, unit_tag: UnitTag::ProductionPointUnit,
            base_points: 1_000, quality_mult_bps: 1_000, capability_grade_cap_bps: None,
            efficiency_ratio_bps: 200_000, capped_bonus_pts: 50, slash_events: Vec::new(),
        };
        // Untrusted eff 200_000 clamps to 17_500 -> 1_000 * 17_500 / 10_000 = 1_750 bps.
        let high_eff = compute_core_score(&base).unwrap();
        assert_eq!((high_eff.combined_mult_bps, high_eff.gross_core_pts, high_eff.net_score_pts), (1_750, 175, 225));
        // Untrusted eff 0 clamps to 2_500; quality > 20_000 clamps to 20_000.
        let extreme = compute_core_score(&ScoreInput { quality_mult_bps: u64::MAX, efficiency_ratio_bps: 0, ..base.clone() }).unwrap();
        assert_eq!((extreme.effective_quality_mult_bps, extreme.combined_mult_bps, extreme.gross_core_pts), (MAX_COMBINED_MULT_BPS, 5_000, 500));
        // Zero quality (direct or via capability cap) suppresses bonus points for AI agents.
        for q_zero in [
            ScoreInput { quality_mult_bps: 0, capped_bonus_pts: 150, ..base.clone() },
            ScoreInput { quality_mult_bps: 14_000, capability_grade_cap_bps: Some(0), capped_bonus_pts: 150, ..base.clone() },
        ] {
            let out = compute_core_score(&q_zero).unwrap();
            assert_eq!((out.effective_quality_mult_bps, out.combined_mult_bps, out.gross_core_pts), (0, 0, 0));
            assert_eq!((out.capped_bonus_pts, out.net_score_pts, out.immediate_pts, out.escrowed_pts), (0, 0, 0, 0));
        }
        // NaturalPerson remains exempt from zero-quality bonus suppression.
        let human = compute_core_score(&ScoreInput { actor: ActorKind::NaturalPerson, quality_mult_bps: 0, capped_bonus_pts: 150, ..base }).unwrap();
        assert_eq!((human.capped_bonus_pts, human.progress_pts), (150, 1_150));
    }

    #[test]
    fn u128_overflow_safety_in_core_score_and_escrow_split() {
        // Half of u128::MAX scaled by 1.5x stays exact (never collapses via saturating_mul/div).
        let half = u128::MAX / 2;
        let input = ScoreInput {
            actor: ActorKind::ModelProcessAgent,
            unit_tag: UnitTag::ProductionPointUnit,
            base_points: half,
            quality_mult_bps: 15_000,
            capability_grade_cap_bps: None,
            efficiency_ratio_bps: BPS_ONE,
            capped_bonus_pts: 0,
            slash_events: Vec::new(),
        };
        let out = compute_core_score(&input).unwrap();
        assert!(out.gross_core_pts > half);
        assert_eq!(out.immediate_pts + out.escrowed_pts, out.net_score_pts);

        // u128::MAX at 1.0x preserves exact value and 40/60 conservation.
        let max_in = ScoreInput { base_points: u128::MAX, quality_mult_bps: BPS_ONE, ..input };
        let max_out = compute_core_score(&max_in).unwrap();
        assert_eq!(max_out.gross_core_pts, u128::MAX);
        assert_eq!(max_out.immediate_pts + max_out.escrowed_pts, u128::MAX);
    }
}
