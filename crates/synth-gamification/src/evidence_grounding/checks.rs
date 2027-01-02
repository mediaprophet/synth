// Copyright (c) 2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Exact integer-`bps` scoring, native-taxon ASP checks, and Allen-interval era
//! overlap checks for [`super::EvidenceVaultProfile`] (Doc 17 v2.9).

use std::collections::BTreeSet;

use crate::types::{div_round_bankers_u128, GamError, BPS_ONE};

use super::{
    ComposedAssetEra, EraOverlapCheckResult, NativeSpeciesCheckResult, WEIGHT_COMPLETENESS_BPS,
    WEIGHT_CONFORMANCE_BPS, WEIGHT_CONSUMPTION_BPS, WEIGHT_DIVERSITY_BPS,
};

pub(crate) fn normalize_taxon_key(raw: &str) -> String {
    raw.trim().to_ascii_lowercase()
}

pub(crate) fn normalize_taxon_set(iris: &BTreeSet<String>) -> Result<BTreeSet<String>, GamError> {
    let mut out = BTreeSet::new();
    for item in iris {
        let norm = normalize_taxon_key(item);
        if norm.is_empty() {
            return Err(GamError::Invariant(
                "taxon IRI in EvidenceVaultProfile must not be empty".into(),
            ));
        }
        out.insert(norm);
    }
    Ok(out)
}

/// Exact integer-`bps` ratio using banker's rounding; returns `0` when `denominator == 0`.
pub fn compute_ratio_bps(numerator: u64, denominator: u64) -> Result<u64, GamError> {
    if denominator == 0 {
        return Ok(0);
    }
    if numerator > denominator {
        return Err(GamError::Invariant(format!(
            "evidence ratio numerator ({numerator}) exceeds denominator ({denominator})"
        )));
    }
    Ok(div_round_bankers_u128(
        u128::from(numerator) * u128::from(BPS_ONE),
        u128::from(denominator),
    ) as u64)
}

/// Exact Doc 17 composite score:
/// `div_round_bankers_u128(2500*completeness + 3000*consumption + 3500*conformance + 1000*diversity, 10_000)`.
pub fn compute_evidence_utilization_composite_bps(
    completeness_bps: u64,
    consumption_bps: u64,
    conformance_bps: u64,
    diversity_bps: u64,
) -> Result<u64, GamError> {
    for (name, val) in [
        ("evidence_collection_completeness_bps", completeness_bps),
        ("evidence_constraint_consumption_bps", consumption_bps),
        ("evidence_output_conformance_bps", conformance_bps),
        ("evidence_source_diversity_bps", diversity_bps),
    ] {
        if val > BPS_ONE {
            return Err(GamError::Invariant(format!("{name} ({val}) exceeds {BPS_ONE} bps")));
        }
    }
    let num = WEIGHT_COMPLETENESS_BPS * u128::from(completeness_bps)
        + WEIGHT_CONSUMPTION_BPS * u128::from(consumption_bps)
        + WEIGHT_CONFORMANCE_BPS * u128::from(conformance_bps)
        + WEIGHT_DIVERSITY_BPS * u128::from(diversity_bps);
    Ok(div_round_bankers_u128(num, u128::from(BPS_ONE)) as u64)
}

/// Closed-world ASP native-taxon check: every placed biosphere taxon must appear in
/// `native_taxon_iris` and must not appear in `excluded_invasive_taxon_iris`.
/// Empty `native_taxon_iris` fails closed when any taxon is placed.
pub fn check_native_species(
    placed_taxa: &[String],
    native_taxon_iris: &BTreeSet<String>,
    excluded_invasive_taxon_iris: &BTreeSet<String>,
) -> NativeSpeciesCheckResult {
    let native: BTreeSet<String> = native_taxon_iris
        .iter()
        .map(|s| normalize_taxon_key(s))
        .filter(|s| !s.is_empty())
        .collect();
    let excluded: BTreeSet<String> = excluded_invasive_taxon_iris
        .iter()
        .map(|s| normalize_taxon_key(s))
        .filter(|s| !s.is_empty())
        .collect();
    let mut native_matches = Vec::new();
    let mut non_native_violations = Vec::new();
    let mut excluded_invasive_hits = Vec::new();
    for raw in placed_taxa {
        let norm = normalize_taxon_key(raw);
        if norm.is_empty() {
            non_native_violations.push(raw.clone());
        } else if excluded.contains(&norm) {
            excluded_invasive_hits.push(raw.trim().to_owned());
            non_native_violations.push(raw.trim().to_owned());
        } else if native.is_empty() || !native.contains(&norm) {
            non_native_violations.push(raw.trim().to_owned());
        } else {
            native_matches.push(raw.trim().to_owned());
        }
    }
    let count = u32::try_from(non_native_violations.len()).unwrap_or(u32::MAX);
    NativeSpeciesCheckResult {
        placed_count: placed_taxa.len(),
        native_matches,
        non_native_violations,
        excluded_invasive_hits,
        non_native_species_violation_count: count,
    }
}

/// Allen closed-interval historical overlap check (`[asset_start, asset_end]` vs
/// `[period_start, period_end]`, supporting BCE negative years via `i32`).
pub fn check_era_overlap(
    composed_assets: &[ComposedAssetEra],
    period_start_year: i32,
    period_end_year: i32,
) -> Result<EraOverlapCheckResult, GamError> {
    if period_start_year > period_end_year {
        return Err(GamError::Invariant(format!(
            "period_start_year ({period_start_year}) exceeds period_end_year ({period_end_year})"
        )));
    }
    let mut overlapping_asset_ids = Vec::new();
    let mut anachronistic_asset_ids = Vec::new();
    for asset in composed_assets {
        if asset.asset_id.trim().is_empty() {
            return Err(GamError::Invariant(
                "ComposedAssetEra asset_id must not be empty".into(),
            ));
        }
        if asset.asset_start_year > asset.asset_end_year {
            return Err(GamError::Invariant(format!(
                "asset '{}' has inverted temporal range [{}, {}]",
                asset.asset_id, asset.asset_start_year, asset.asset_end_year
            )));
        }
        if asset.asset_start_year <= period_end_year && period_start_year <= asset.asset_end_year {
            overlapping_asset_ids.push(asset.asset_id.clone());
        } else {
            anachronistic_asset_ids.push(asset.asset_id.clone());
        }
    }
    let count = u32::try_from(anachronistic_asset_ids.len()).unwrap_or(u32::MAX);
    Ok(EraOverlapCheckResult {
        checked_count: composed_assets.len(),
        overlapping_asset_ids,
        anachronistic_asset_ids,
        anachronism_violation_count: count,
    })
}
