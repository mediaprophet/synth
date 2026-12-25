// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::story_bible::{AudiencePresetKind, MAX_CONCEPT_DAG_NODES};
use serde::Serialize;
use std::fs;
use std::path::Path;

use crate::story::ingest_and_audience::IngestedClaimRecord;

fn close_ancestors(mut mask: u64, parent_masks: &[u64]) -> u64 {
    let n = parent_masks.len().min(MAX_CONCEPT_DAG_NODES);
    loop {
        let prev = mask;
        for (i, &pm) in parent_masks.iter().take(n).enumerate() {
            if ((mask >> i) & 1) == 1 {
                mask |= pm;
            }
        }
        if mask == prev {
            break;
        }
    }
    mask
}

fn build_parent_masks(claims: &[IngestedClaimRecord]) -> Vec<u64> {
    let n = claims.len().min(MAX_CONCEPT_DAG_NODES);
    let mut parent_masks = vec![0u64; n];
    for (i, claim) in claims.iter().take(n).enumerate() {
        let mut pm = 0u64;
        for pid in &claim.parent_ids {
            if let Some(pos) = claims.iter().take(n).position(|c| &c.id == pid) {
                pm |= 1u64 << pos;
            }
        }
        parent_masks[i] = pm;
    }
    parent_masks
}

fn ancestor_quant_count(idx: usize, parent_masks: &[u64], quant_mask: u64) -> u32 {
    let closure = close_ancestors(1u64 << idx, parent_masks);
    (closure & quant_mask).count_ones()
}

pub fn select_proportional_concept_mask(
    claims: &[IngestedClaimRecord],
    preset: AudiencePresetKind,
) -> u64 {
    let n = claims.len().min(MAX_CONCEPT_DAG_NODES);
    if n == 0 {
        return 0;
    }
    let parent_masks = build_parent_masks(claims);
    let mut mandatory_seed = 0u64;
    let mut quant_mask = 0u64;

    for (i, c) in claims.iter().take(n).enumerate() {
        if c.mandatory_core_causal {
            mandatory_seed |= 1u64 << i;
        }
        if c.quantitative_claim {
            quant_mask |= 1u64 << i;
        }
    }
    let mandatory_mask = close_ancestors(mandatory_seed, &parent_masks);
    let mand_quant_count = (mandatory_mask & quant_mask).count_ones();
    let (_, _, min_q_pm, max_q_pm, _) = preset.shacl_bounds();
    let target_q_pm = ((u32::from(min_q_pm) + u32::from(max_q_pm)) / 2) as i32;

    let mut opt_quant: Vec<usize> = (0..n)
        .filter(|&i| ((mandatory_mask >> i) & 1) == 0 && ((quant_mask >> i) & 1) == 1)
        .collect();
    let mut opt_qual: Vec<usize> = (0..n)
        .filter(|&i| ((mandatory_mask >> i) & 1) == 0 && ((quant_mask >> i) & 1) == 0)
        .collect();

    // Order qualitative candidates with fewest quantitative ancestors first so low-quant tiers can satisfy bounds cleanly.
    opt_qual.sort_by_key(|&i| (ancestor_quant_count(i, &parent_masks, quant_mask), i));
    opt_quant.sort_by_key(|&i| (ancestor_quant_count(i, &parent_masks, quant_mask), i));

    let mut best_mask: Option<u64> = None;
    let mut best_score: Option<(i32, i32, i32)> = None;

    for k_q in 0..=opt_quant.len() {
        for k_n in 0..=opt_qual.len() {
            let mut m = mandatory_mask;
            for &qi in &opt_quant[..k_q] {
                m |= 1u64 << qi;
            }
            for &ni in &opt_qual[..k_n] {
                m |= 1u64 << ni;
            }
            let closed = close_ancestors(m, &parent_masks);
            let tot = closed.count_ones().max(1);
            let q = (closed & quant_mask).count_ones();
            let pm = ((q * 1000) / tot) as u16;
            if pm < min_q_pm || pm > max_q_pm {
                continue;
            }
            let dist = -(i32::from(pm) - target_q_pm).abs();
            let score = match preset {
                AudiencePresetKind::EarlyChildhood => {
                    let only_mand_q = i32::from(q <= mand_quant_count);
                    (only_mand_q, tot as i32, -(i32::from(pm)))
                }
                AudiencePresetKind::PractitionerTechnician => (q as i32, tot as i32, dist),
                _ => (tot as i32, q as i32, dist),
            };
            let is_better = match best_score {
                Some(prev) => score > prev,
                None => true,
            };
            if is_better {
                best_score = Some(score);
                best_mask = Some(closed);
            }
        }
    }

    best_mask.unwrap_or(mandatory_mask)
}

pub(super) fn sanitize_iri_segment(raw: &str) -> String {
    let s: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() {
        "story".to_string()
    } else {
        s
    }
}

pub(super) fn write_pretty_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    fs::write(path, bytes).map_err(|e| format!("write `{}` failed: {e}", path.display()))
}
