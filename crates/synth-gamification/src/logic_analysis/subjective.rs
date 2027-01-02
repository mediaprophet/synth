// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Jøsang Subjective Logic opinion tuples and exact pure-`u128` cumulative fusion
//! preserving `belief_bps + disbelief_bps + uncertainty_bps == 10_000` (Doc 16 §2).

use serde::{Deserialize, Serialize};

use crate::types::{div_round_bankers_u128, GamError, BPS_ONE};

/// Integer-bps Jøsang Subjective Logic opinion tuple `(b, d, u, a)`.
///
/// Invariant: `belief_bps + disbelief_bps + uncertainty_bps == 10_000` and
/// `base_rate_bps <= 10_000`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubjectiveLogicOpinion {
    pub belief_bps: u64,
    pub disbelief_bps: u64,
    pub uncertainty_bps: u64,
    pub base_rate_bps: u64,
}

impl SubjectiveLogicOpinion {
    /// Construct and validate a [`SubjectiveLogicOpinion`].
    pub fn new(
        belief_bps: u64,
        disbelief_bps: u64,
        uncertainty_bps: u64,
        base_rate_bps: u64,
    ) -> Result<Self, GamError> {
        let op = Self {
            belief_bps,
            disbelief_bps,
            uncertainty_bps,
            base_rate_bps,
        };
        op.validate()?;
        Ok(op)
    }

    /// Enforce `belief_bps + disbelief_bps + uncertainty_bps == 10_000` and `base_rate_bps <= 10_000`.
    pub fn validate(&self) -> Result<(), GamError> {
        let sum = self.belief_bps as u128
            + self.disbelief_bps as u128
            + self.uncertainty_bps as u128;
        if sum != BPS_ONE as u128 {
            return Err(GamError::Invariant(format!(
                "SubjectiveLogicOpinion sum must equal {}, got {} (b={}, d={}, u={})",
                BPS_ONE, sum, self.belief_bps, self.disbelief_bps, self.uncertainty_bps
            )));
        }
        if self.base_rate_bps > BPS_ONE {
            return Err(GamError::Invariant(format!(
                "SubjectiveLogicOpinion base_rate_bps must be <= {}, got {}",
                BPS_ONE, self.base_rate_bps
            )));
        }
        Ok(())
    }

    /// Expected probability projection:
    /// `belief_bps + round_bankers(base_rate_bps * uncertainty_bps / 10_000)`.
    pub fn expected_probability_bps(&self) -> Result<u64, GamError> {
        self.validate()?;
        let term = div_round_bankers_u128(
            (self.base_rate_bps as u128) * (self.uncertainty_bps as u128),
            BPS_ONE as u128,
        );
        Ok((self.belief_bps as u128 + term).min(BPS_ONE as u128) as u64)
    }

    /// Return `true` when uncertainty strictly exceeds `max_uncertainty_bps`.
    pub fn high_uncertainty_requires_human_review(&self, max_uncertainty_bps: u64) -> bool {
        self.uncertainty_bps > max_uncertainty_bps
    }

    /// Return `true` for dogmatic opinions (`uncertainty_bps == 0`).
    pub fn is_dogmatic(&self) -> bool {
        self.uncertainty_bps == 0
    }
}

/// Signed residual `num - rounded * den` for symmetric exact sum reconciliation.
fn signed_residual(num: u128, rounded: u128, den: u128) -> i128 {
    let exact = num as i128;
    let approx = (rounded * den) as i128;
    exact - approx
}

/// Reconcile banker-rounded `(b, d, u)` symmetrically so `b + d + u == BPS_ONE` exactly.
fn reconcile_sum_to_bps_one(
    mut b: u64,
    mut d: u64,
    mut u: u64,
    num_b: u128,
    num_d: u128,
    num_u: u128,
    den: u128,
) -> (u64, u64, u64) {
    let target = BPS_ONE as i128;
    while (b as i128 + d as i128 + u as i128) < target {
        let rb = signed_residual(num_b, b as u128, den);
        let rd = signed_residual(num_d, d as u128, den);
        let ru = signed_residual(num_u, u as u128, den);
        // Tie-break deterministically and symmetrically: uncertainty, belief, disbelief.
        if ru >= rb && ru >= rd {
            u += 1;
        } else if rb >= rd {
            b += 1;
        } else {
            d += 1;
        }
    }
    while (b as i128 + d as i128 + u as i128) > target {
        let rb = if b > 0 { signed_residual(num_b, b as u128, den) } else { i128::MAX };
        let rd = if d > 0 { signed_residual(num_d, d as u128, den) } else { i128::MAX };
        let ru = if u > 0 { signed_residual(num_u, u as u128, den) } else { i128::MAX };
        // Tie-break deterministically and symmetrically: uncertainty, disbelief, belief.
        if u > 0 && ru <= rd && ru <= rb {
            u -= 1;
        } else if d > 0 && rd <= rb {
            d -= 1;
        } else {
            b -= 1;
        }
    }
    (b, d, u)
}

/// Pairwise Jøsang cumulative fusion in exact `u128` integer math.
///
/// Always validates both operands and guarantees exact `sum == 10_000`.
/// Handles dogmatic pairs (`u_a == 0 && u_b == 0`) with equal relative weight
/// and vacuous pairs (`u_a == 10_000 && u_b == 10_000`) by averaging base rates.
pub fn fuse_opinions_cumulative(
    a: &SubjectiveLogicOpinion,
    b: &SubjectiveLogicOpinion,
) -> Result<SubjectiveLogicOpinion, GamError> {
    a.validate()?;
    b.validate()?;

    let s = BPS_ONE as u128;
    let ua = a.uncertainty_bps as u128;
    let ub = b.uncertainty_bps as u128;
    let ba = a.belief_bps as u128;
    let bb = b.belief_bps as u128;
    let da = a.disbelief_bps as u128;
    let db = b.disbelief_bps as u128;
    let aa = a.base_rate_bps as u128;
    let ab = b.base_rate_bps as u128;

    // Both dogmatic: limit with equal relative dogmatism (gamma_a = gamma_b = 1/2).
    if ua == 0 && ub == 0 {
        let belief = div_round_bankers_u128(ba + bb, 2) as u64;
        let disbelief = BPS_ONE - belief;
        let base_rate = div_round_bankers_u128(aa + ab, 2) as u64;
        return SubjectiveLogicOpinion::new(belief, disbelief, 0, base_rate);
    }

    // Denominator kappa = S * (u_a + u_b) - u_a * u_b (strictly in (0, S^2]).
    let kappa = s * (ua + ub) - ua * ub;
    let num_b = s * (ba * ub + bb * ua);
    let num_d = s * (da * ub + db * ua);
    let num_u = s * ua * ub;

    let raw_b = div_round_bankers_u128(num_b, kappa) as u64;
    let raw_d = div_round_bankers_u128(num_d, kappa) as u64;
    let raw_u = div_round_bankers_u128(num_u, kappa) as u64;
    let (belief, disbelief, uncertainty) =
        reconcile_sum_to_bps_one(raw_b, raw_d, raw_u, num_b, num_d, num_u, kappa);

    // Base-rate fusion: a' = (a_A*u_B*(S - u_A) + a_B*u_A*(S - u_B)) / (u_B*(S - u_A) + u_A*(S - u_B))
    let w_a = ub * (s - ua);
    let w_b = ua * (s - ub);
    let w_den = w_a + w_b;
    let base_rate = if w_den == 0 {
        div_round_bankers_u128(aa + ab, 2) as u64
    } else {
        div_round_bankers_u128(aa * w_a + ab * w_b, w_den) as u64
    };

    SubjectiveLogicOpinion::new(belief, disbelief, uncertainty, base_rate)
}

/// Fold a non-empty slice of opinions via [`fuse_opinions_cumulative`].
pub fn fuse_many_opinions_cumulative(
    opinions: &[SubjectiveLogicOpinion],
) -> Result<SubjectiveLogicOpinion, GamError> {
    let Some((first, rest)) = opinions.split_first() else {
        return Err(GamError::Invariant(
            "cannot fuse an empty slice of SubjectiveLogicOpinion".into(),
        ));
    };
    first.validate()?;
    let mut acc = *first;
    for next in rest {
        acc = fuse_opinions_cumulative(&acc, next)?;
    }
    Ok(acc)
}
