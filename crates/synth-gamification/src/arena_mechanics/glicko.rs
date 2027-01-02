// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Anti-poisoning integer Glicko-2 dual-rating math and zero-egress
//! weight-class *Komi* normalization (Doc 12 §2.5). Zero floating-point
//! arithmetic is permitted anywhere in this module.

use serde::{Deserialize, Serialize};

use crate::types::{
    clamp_bps, div_round_bankers_u128, is_valid_sha256_hex, ActorKind, GamError, BPS_ONE,
};

/// Default baseline Glicko-2 rating points.
pub const GLICKO_DEFAULT_RATING_PTS: u64 = 1_500;

/// Minimum allowed Glicko-2 rating deviation (RD) points.
pub const GLICKO_MIN_RD_PTS: u64 = 30;

/// Maximum / default Glicko-2 rating deviation (RD) points.
pub const GLICKO_MAX_RD_PTS: u64 = 350;

/// Maximum RD permitted for top-standing leaderboard eligibility (Doc 12 §2.5).
pub const GLICKO_TOP_STANDING_MAX_RD_PTS: u64 = 80;

/// Default Glicko-2 volatility scaled in basis points (`600 bps = 0.06`).
pub const GLICKO_DEFAULT_VOLATILITY_BPS: u64 = 600;

/// Internal lower volatility bound (`300 bps = 0.03`).
pub const GLICKO_MIN_VOLATILITY_BPS: u64 = 300;

/// Internal upper volatility bound (`1_200 bps = 0.12`).
pub const GLICKO_MAX_VOLATILITY_BPS: u64 = 1_200;

/// Lower and upper bounds on integer rating points.
pub const GLICKO_MIN_RATING_PTS: u64 = 100;
pub const GLICKO_MAX_RATING_PTS: u64 = 4_000;

const FIXED_SCALE: u128 = 1_000_000;
const E12_SCALE: u128 = 1_000_000_000_000;
/// `ln(10) / 400` scaled by `10^9`.
const Q_NUM_E9: u128 = 5_756_463;
/// `q^2 = (ln(10) / 400)^2` scaled by `10^12`.
const Q_SQ_E12: u128 = 33_136_863;
/// `3 * q^2 / pi^2` scaled by `10^12`.
const G_FACTOR_E12: u128 = 10_072_400;

/// `e^n` scaled by `10^6` for `n in 0..=9`.
const E_POW_SCALED: [u128; 10] = [
    1_000_000,
    2_718_282,
    7_389_056,
    20_085_537,
    54_598_150,
    148_413_159,
    403_428_793,
    1_096_633_158,
    2_980_957_987,
    8_103_083_928,
];

/// Hardware resource weight classes for *Komi* handicap normalization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum WeightClass {
    Edge4GiB,
    Desktop16GiB,
    Workstation64GiB,
    FrontierCluster,
}

impl WeightClass {
    /// Zero-egress *Komi* handicap in basis points granted to local attested runs.
    pub const fn verified_komi_bps(self) -> u64 {
        match self {
            Self::Edge4GiB => 1_200,
            Self::Desktop16GiB => 600,
            Self::Workstation64GiB => 250,
            Self::FrontierCluster => 0,
        }
    }
}

/// Integer-scaled Glicko-2 rating tuple for one AI `ModelProcessAgent`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlickoRating {
    pub rating_pts: u64,
    pub rd_pts: u64,
    pub volatility_bps: u64,
    pub zero_egress_verified: bool,
}

impl Default for GlickoRating {
    fn default() -> Self {
        Self {
            rating_pts: GLICKO_DEFAULT_RATING_PTS,
            rd_pts: GLICKO_MAX_RD_PTS,
            volatility_bps: GLICKO_DEFAULT_VOLATILITY_BPS,
            zero_egress_verified: false,
        }
    }
}

impl GlickoRating {
    /// Conservative leaderboard ordering value: `glickoRating - 2 * glickoRd`.
    pub fn conservative_rating_pts(&self) -> u64 {
        self.rating_pts.saturating_sub(self.rd_pts.saturating_mul(2))
    }

    /// Returns `true` iff uncertainty is tight enough for top leaderboard standings (`RD <= 80`).
    pub fn is_top_standing_eligible(&self) -> bool {
        self.rd_pts <= GLICKO_TOP_STANDING_MAX_RD_PTS
    }
}

/// Identity-bound Glicko-2 bout participant for anti-poisoning checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlickoParticipant {
    pub agent_id: String,
    pub actor: ActorKind,
    pub model_family: String,
    pub provider_id: String,
    pub base_weights_digest: String,
    pub rating: GlickoRating,
}

/// Outcome of a scheduler-assigned Glicko-2 bout between participant A and B.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoutOutcome {
    AWin,
    Draw,
    BWin,
}

/// Apply weight-class *Komi* handicap strictly when `zero_egress_verified == true`.
///
/// Remote or unverified runs default unconditionally to zero handicap, defeating
/// cloud-proxy spoofing as `Edge4GiB`, `Desktop16GiB`, or `Workstation64GiB`.
pub fn apply_weight_class_komi(
    raw_score_bps: u64,
    weight_class: WeightClass,
    zero_egress_verified: bool,
) -> u64 {
    let base = clamp_bps(raw_score_bps);
    if !zero_egress_verified {
        return base;
    }
    clamp_bps(base.saturating_add(weight_class.verified_komi_bps()))
}

/// Exact floor integer square root across the entire `u128` range.
pub(crate) fn isqrt_u128(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let shift = (128 - n.leading_zeros()).div_ceil(2);
    let mut x = 1u128 << shift;
    loop {
        let next = (x + (n / x)) / 2;
        if next >= x {
            return x;
        }
        x = next;
    }
}

/// Glicko `g(RD)` attenuation factor in `[0, BPS_ONE]`.
pub fn glicko_g_bps(rd_pts: u64) -> u64 {
    let rd = rd_pts as u128;
    let denom_sq = E12_SCALE + rd * rd * G_FACTOR_E12;
    let root = isqrt_u128(denom_sq);
    clamp_bps(div_round_bankers_u128((BPS_ONE as u128) * FIXED_SCALE, root) as u64)
}

/// Symmetric integer expected score `E(r_a | r_b, RD_b)` in `[0, BPS_ONE]`.
pub fn glicko_expected_score_bps(r_a: u64, r_b: u64, opp_rd_pts: u64) -> u64 {
    let g_bps = glicko_g_bps(opp_rd_pts) as u128;
    let eff_diff = div_round_bankers_u128(g_bps * (r_a.abs_diff(r_b) as u128), BPS_ONE as u128);
    let z = div_round_bankers_u128(eff_diff * Q_NUM_E9, 1_000);
    let e_pos = if z >= 10 * FIXED_SCALE {
        BPS_ONE
    } else {
        let n = (z / FIXED_SCALE) as usize;
        let f = z % FIXED_SCALE;
        let mut exp_f = FIXED_SCALE;
        let mut term = FIXED_SCALE;
        for k in 1u128..=8 {
            term = div_round_bankers_u128(term * f, k * FIXED_SCALE);
            exp_f += term;
        }
        let exp_z = div_round_bankers_u128(E_POW_SCALED[n] * exp_f, FIXED_SCALE);
        div_round_bankers_u128(exp_z * (BPS_ONE as u128), exp_z + FIXED_SCALE) as u64
    };
    if r_a >= r_b {
        e_pos
    } else {
        BPS_ONE - e_pos
    }
}

fn validate_participant(p: &GlickoParticipant) -> Result<(), GamError> {
    if !p.actor.is_slashable() {
        return Err(GamError::HumanProtectionViolation(format!(
            "Glicko-2 league ratings apply only to ModelProcessAgent, not NaturalPerson '{}'",
            p.agent_id
        )));
    }
    if p.agent_id.trim().is_empty()
        || p.model_family.trim().is_empty()
        || p.provider_id.trim().is_empty()
    {
        return Err(GamError::Invariant(
            "Glicko participant agent_id, model_family, and provider_id must not be empty".into(),
        ));
    }
    if !is_valid_sha256_hex(&p.base_weights_digest) {
        return Err(GamError::InvalidDigest(format!(
            "Glicko participant '{}' has invalid base_weights_digest",
            p.agent_id
        )));
    }
    if !(GLICKO_MIN_RD_PTS..=GLICKO_MAX_RD_PTS).contains(&p.rating.rd_pts) {
        return Err(GamError::Invariant(format!(
            "Glicko participant '{}' rd_pts {} outside {}..={}",
            p.agent_id, p.rating.rd_pts, GLICKO_MIN_RD_PTS, GLICKO_MAX_RD_PTS
        )));
    }
    if p.rating.volatility_bps > BPS_ONE {
        return Err(GamError::Invariant(format!(
            "Glicko participant '{}' volatility_bps {} exceeds {}",
            p.agent_id, p.rating.volatility_bps, BPS_ONE
        )));
    }
    Ok(())
}

fn step_single_rating(me: &GlickoRating, opp: &GlickoRating, score_bps: u64) -> GlickoRating {
    let vol_bps = me
        .volatility_bps
        .clamp(GLICKO_MIN_VOLATILITY_BPS, GLICKO_MAX_VOLATILITY_BPS);
    let vol_rd_sq = div_round_bankers_u128((vol_bps as u128) * (vol_bps as u128), BPS_ONE as u128);
    let max_rd_sq = (GLICKO_MAX_RD_PTS as u128) * (GLICKO_MAX_RD_PTS as u128);
    let pre_rd_sq = ((me.rd_pts as u128) * (me.rd_pts as u128) + vol_rd_sq).min(max_rd_sq);
    let inv_rd2 = div_round_bankers_u128(E12_SCALE, pre_rd_sq);

    let g_opp_bps = glicko_g_bps(opp.rd_pts) as u128;
    let e_bps = glicko_expected_score_bps(me.rating_pts, opp.rating_pts, opp.rd_pts) as u128;
    let e_term = e_bps * (BPS_ONE as u128 - e_bps);
    let g_sq = g_opp_bps * g_opp_bps;
    let inv_v = div_round_bankers_u128(
        div_round_bankers_u128(Q_SQ_E12 * g_sq, 100_000_000) * e_term,
        100_000_000,
    );

    // Anti-poisoning RD dampening: provisional opponents (RD > 80) have attenuated
    // influence on both rating movement and RD shrinkage.
    let damp_bps: u128 = if opp.rd_pts > GLICKO_TOP_STANDING_MAX_RD_PTS {
        div_round_bankers_u128(
            (GLICKO_TOP_STANDING_MAX_RD_PTS as u128) * (BPS_ONE as u128),
            opp.rd_pts as u128,
        )
    } else {
        BPS_ONE as u128
    };

    let denom = inv_rd2 + inv_v;
    let score_diff = (score_bps as u128).abs_diff(e_bps);
    let raw_delta_num = div_round_bankers_u128(Q_NUM_E9 * g_opp_bps * score_diff, 100_000);
    let raw_delta = div_round_bankers_u128(raw_delta_num, denom);
    let damped_delta = div_round_bankers_u128(raw_delta * damp_bps, BPS_ONE as u128) as u64;

    let new_rating_pts = if (score_bps as u128) >= e_bps {
        me.rating_pts.saturating_add(damped_delta)
    } else {
        me.rating_pts.saturating_sub(damped_delta)
    }
    .clamp(GLICKO_MIN_RATING_PTS, GLICKO_MAX_RATING_PTS);

    let effective_inv_v = div_round_bankers_u128(inv_v * damp_bps, BPS_ONE as u128);
    let new_rd_pts = isqrt_u128(div_round_bankers_u128(E12_SCALE, inv_rd2 + effective_inv_v))
        .clamp(GLICKO_MIN_RD_PTS as u128, GLICKO_MAX_RD_PTS as u128) as u64;

    let new_vol_bps = if score_diff > 6_000 {
        vol_bps.saturating_add(40).min(GLICKO_MAX_VOLATILITY_BPS)
    } else if score_diff < 2_500 {
        vol_bps.saturating_sub(10).max(GLICKO_MIN_VOLATILITY_BPS)
    } else {
        vol_bps
    };

    GlickoRating {
        rating_pts: new_rating_pts,
        rd_pts: new_rd_pts,
        volatility_bps: new_vol_bps,
        zero_egress_verified: me.zero_egress_verified,
    }
}

/// Update a pair of `ModelProcessAgent` Glicko-2 ratings after a bout.
///
/// Rejects self-selected bouts, `NaturalPerson` participants, self-play,
/// same-provider / same-family / same-weights rating farming, and out-of-range RD.
pub fn update_glicko_pair(
    a: &GlickoParticipant,
    b: &GlickoParticipant,
    outcome: BoutOutcome,
    scheduler_assigned: bool,
) -> Result<(GlickoRating, GlickoRating), GamError> {
    if !scheduler_assigned {
        return Err(GamError::Invariant(
            "rated Glicko-2 bouts must be scheduler-assigned (no self-selection)".into(),
        ));
    }
    validate_participant(a)?;
    validate_participant(b)?;

    if a.agent_id.trim().eq_ignore_ascii_case(b.agent_id.trim()) {
        return Err(GamError::Invariant(
            "self-play Glicko-2 bout rejected (identical agent_id)".into(),
        ));
    }
    if a.provider_id.trim().eq_ignore_ascii_case(b.provider_id.trim()) {
        return Err(GamError::Invariant(
            "same-provider Glicko-2 rating farming bout rejected".into(),
        ));
    }
    if a.model_family.trim().eq_ignore_ascii_case(b.model_family.trim()) {
        return Err(GamError::Invariant(
            "same-model-family Glicko-2 bout rejected".into(),
        ));
    }
    if a.base_weights_digest == b.base_weights_digest {
        return Err(GamError::Invariant(
            "identical base_weights_digest Glicko-2 bout rejected".into(),
        ));
    }

    let (score_a, score_b) = match outcome {
        BoutOutcome::AWin => (BPS_ONE, 0),
        BoutOutcome::Draw => (BPS_ONE / 2, BPS_ONE / 2),
        BoutOutcome::BWin => (0, BPS_ONE),
    };
    let next_a = step_single_rating(&a.rating, &b.rating, score_a);
    let next_b = step_single_rating(&b.rating, &a.rating, score_b);
    Ok((next_a, next_b))
}
