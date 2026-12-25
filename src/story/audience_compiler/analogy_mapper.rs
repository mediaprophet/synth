// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::story_bible::{AudiencePresetKind, MAX_CONCEPT_DAG_NODES};
use std::collections::{BTreeMap, BTreeSet};

use super::analogy_types::{
    detect_causal_polarity, extract_numeric_literals, preset_fidelity_loss_bound,
    replace_case_insensitive_phrase, AnalogyEdgeVerification, AnalogyMapping, AnalogyNodeEntry,
};
use super::audience_spec::AudienceProfileSpec;
use crate::story::ingest_and_audience::{CausalConceptDagDocument, IngestedClaimRecord};

fn build_analogy_for_claim(
    claim: &IngestedClaimRecord,
    profile: &AudienceProfileSpec,
) -> Result<AnalogyNodeEntry, String> {
    let source_polarity = detect_causal_polarity(&claim.statement);
    let mut adapted = claim.statement.trim().to_string();
    let mut substitutions = 0usize;

    let glossary: &[(&str, &str)] = match profile.preset {
        AudiencePresetKind::EarlyChildhood => &[
            ("riparian eucalypts", "riverside gum trees"),
            ("riparian", "riverside"),
            ("eucalypts", "gum trees"),
            ("canopy PAR shading", "leafy tree umbrellas"),
            ("PAR shading", "bright sun-blocking shade"),
            ("PAR", "sunlight energy"),
            ("coronary artery stenosis", "a narrow pathway for blood"),
            ("administrative overhead", "paperwork detour"),
            ("m3/s", "buckets of water each second"),
            ("sub-catchments", "creek valleys"),
            ("catchment", "creek valley"),
            ("hectares", "park-sized patches"),
            ("peak summer water temperature", "hottest summer stream heat"),
            ("water temperature", "stream heat"),
            ("thermal discharge", "heated water flow"),
            ("sedges", "river reeds"),
            ("revegetation", "replanting"),
        ],
        AudiencePresetKind::CitizenExplainer => &[
            ("canopy PAR shading", "leafy canopy shade blocking solar heat"),
            ("PAR shading", "canopy shade blocking solar heat"),
            ("coronary artery stenosis", "narrowed coronary artery flow"),
            ("sub-catchments", "local creek sub-basins"),
            ("thermal discharge", "heated water runoff"),
            ("m3/s", "cubic metres per second"),
        ],
        AudiencePresetKind::PractitionerTechnician => &[],
        AudiencePresetKind::ExecutiveBrief => &[
            ("canopy PAR shading", "canopy solar-radiation interception"),
            ("riparian eucalypts", "riparian eucalypt corridor"),
        ],
        AudiencePresetKind::TraumaSafe => &[
            ("fatal", "high-consequence"),
            ("lethal", "critical-safety"),
            ("bleeding", "fluid loss"),
            ("trauma", "acute stressor"),
            ("crisis", "elevated-care situation"),
            ("catastrophic", "high-magnitude"),
        ],
    };

    for &(src_term, dst_term) in glossary {
        let (next, hits) = replace_case_insensitive_phrase(&adapted, src_term, dst_term);
        adapted = next;
        substitutions += hits;
    }

    let domain_analogy_title = match profile.preset {
        AudiencePresetKind::EarlyChildhood => {
            if claim.quantitative_claim {
                format!("Story Scale Picture: {}", claim.id)
            } else {
                format!("Living Creek Fable: {}", claim.id)
            }
        }
        AudiencePresetKind::CitizenExplainer => {
            format!("Civic Everyday Analogy: {}", claim.id)
        }
        AudiencePresetKind::PractitionerTechnician => {
            format!("Empirical QUDT Record: {}", claim.id)
        }
        AudiencePresetKind::ExecutiveBrief => {
            format!("Policy Decision Anchor: {}", claim.id)
        }
        AudiencePresetKind::TraumaSafe => {
            format!("Calm Symbolic Abstraction: {}", claim.id)
        }
    };

    let locale_prefix = if profile.locale.indigenous_tk_bc_protocol {
        "[TK/BC Custodial Protocol] "
    } else if profile.locale.is_rtl {
        "\u{200F}"
    } else {
        ""
    };

    let unit_note = match (profile.preset, &claim.qudt_unit_iri) {
        (AudiencePresetKind::PractitionerTechnician, Some(u)) => format!(" [QUDT: {u}]"),
        (AudiencePresetKind::ExecutiveBrief, Some(u)) => {
            let short = u.rsplit('/').next().unwrap_or(u.as_str());
            format!(" [Unit: {short}]")
        }
        _ => String::new(),
    };

    let register_prefix = match profile.preset {
        AudiencePresetKind::EarlyChildhood => "Story beat: ",
        AudiencePresetKind::CitizenExplainer => "",
        AudiencePresetKind::PractitionerTechnician => "[Empirical] ",
        AudiencePresetKind::ExecutiveBrief => "[Key Finding] ",
        AudiencePresetKind::TraumaSafe => "[Calm View] ",
    };

    let full_adapted = format!("{locale_prefix}{register_prefix}{adapted}{unit_note}");
    let adapted_polarity = detect_causal_polarity(&full_adapted);
    if adapted_polarity != source_polarity {
        return Err(format!(
            "AnalogyMapping polarity inversion detected for `{}`: {:?} -> {:?}",
            claim.id, source_polarity, adapted_polarity
        ));
    }

    let source_nums = extract_numeric_literals(&claim.statement);
    let adapted_nums = extract_numeric_literals(&adapted);
    let proportion_preserved = if source_nums.is_empty() {
        true
    } else {
        source_nums.len() == adapted_nums.len()
            && source_nums
                .iter()
                .zip(adapted_nums.iter())
                .all(|(a, b)| (a - b).abs() <= 1.0e-9)
    };

    let word_count = claim.statement.split_whitespace().count().max(1) as f64;
    let subst_ratio = ((substitutions as f64) / word_count).min(1.0);
    let tier_base_loss = match profile.preset {
        AudiencePresetKind::PractitionerTechnician => 0.01,
        AudiencePresetKind::ExecutiveBrief => 0.06,
        AudiencePresetKind::CitizenExplainer => 0.09,
        AudiencePresetKind::TraumaSafe => 0.12,
        AudiencePresetKind::EarlyChildhood => 0.16,
    };
    let quant_paraphrase_loss = if claim.quantitative_claim
        && matches!(
            profile.preset,
            AudiencePresetKind::EarlyChildhood | AudiencePresetKind::TraumaSafe
        ) {
        0.04
    } else {
        0.0
    };
    let fidelity_loss = (tier_base_loss + 0.14 * subst_ratio + quant_paraphrase_loss).min(0.99);

    let concept_iri = if claim.id.contains(':') {
        claim.id.clone()
    } else {
        format!("urn:qualia:story:concept:{}", claim.id)
    };
    let peel_back = match (&claim.citation_uri, &claim.qudt_unit_iri) {
        (Some(cite), Some(unit)) => {
            format!("{} [QUDT: {unit} | Cite: {cite}]", claim.statement)
        }
        (Some(cite), None) => format!("{} [Cite: {cite}]", claim.statement),
        (None, Some(unit)) => format!("{} [QUDT: {unit}]", claim.statement),
        (None, None) => claim.statement.clone(),
    };

    Ok(AnalogyNodeEntry {
        concept_id: claim.id.clone(),
        concept_iri,
        source_statement: claim.statement.clone(),
        source_track: claim.track.clone(),
        mandatory_core_causal: claim.mandatory_core_causal,
        quantitative_claim: claim.quantitative_claim,
        qudt_unit_iri: claim.qudt_unit_iri.clone(),
        domain_analogy_title,
        adapted_statement: full_adapted,
        interactive_peel_back_fact: peel_back,
        citation_uri: claim.citation_uri.clone(),
        analogy_fidelity_loss: fidelity_loss,
        quantitative_scale_ratio_preserved: proportion_preserved,
        causal_polarity: source_polarity,
    })
}

pub fn build_analogy_mapping(
    dag: &CausalConceptDagDocument,
    retained_mask: u64,
    profile: &AudienceProfileSpec,
) -> Result<AnalogyMapping, String> {
    let fidelity_loss_bound = preset_fidelity_loss_bound(profile.preset);
    let mut retained_ids = BTreeSet::new();
    let mut entries = Vec::new();
    let mut entry_by_id: BTreeMap<String, AnalogyNodeEntry> = BTreeMap::new();
    let mut max_measured_loss = 0.0f64;

    for (idx, claim) in dag.claims.iter().take(MAX_CONCEPT_DAG_NODES).enumerate() {
        if ((retained_mask >> idx) & 1) == 1 {
            let entry = build_analogy_for_claim(claim, profile)?;
            max_measured_loss = max_measured_loss.max(entry.analogy_fidelity_loss);
            retained_ids.insert(claim.id.clone());
            entry_by_id.insert(claim.id.clone(), entry.clone());
            entries.push(entry);
        }
    }

    let claim_by_id: BTreeMap<&str, &IngestedClaimRecord> = dag
        .claims
        .iter()
        .take(MAX_CONCEPT_DAG_NODES)
        .map(|c| (c.id.as_str(), c))
        .collect();

    let mut edge_verifications = Vec::new();
    let mut mandatory_edge_count = 0usize;
    let mut preserved_mandatory_edge_count = 0usize;

    for child in dag.claims.iter().take(MAX_CONCEPT_DAG_NODES) {
        for parent_id in &child.parent_ids {
            let parent_claim = claim_by_id.get(parent_id.as_str()).copied();
            let _parent_mandatory = parent_claim
                .map(|p| p.mandatory_core_causal)
                .unwrap_or(false);
            let is_mandatory_edge = child.mandatory_core_causal;
            let parent_retained = retained_ids.contains(parent_id);
            let child_retained = retained_ids.contains(&child.id);

            let src_pol = detect_causal_polarity(&child.statement);
            let (ad_pol, prop_ok) = match entry_by_id.get(&child.id) {
                Some(e) => (e.causal_polarity, e.quantitative_scale_ratio_preserved),
                None => (src_pol, false),
            };
            let polarity_preserved = src_pol == ad_pol;
            let edge_ok = parent_retained && child_retained && polarity_preserved && prop_ok;

            if is_mandatory_edge {
                mandatory_edge_count += 1;
                if edge_ok {
                    preserved_mandatory_edge_count += 1;
                }
            }

            edge_verifications.push(AnalogyEdgeVerification {
                parent_concept_id: parent_id.clone(),
                child_concept_id: child.id.clone(),
                parent_retained,
                child_retained,
                is_mandatory_causal_edge: is_mandatory_edge,
                source_polarity: src_pol,
                adapted_polarity: ad_pol,
                polarity_preserved,
                proportion_ratio_preserved: prop_ok,
            });
        }
    }

    let all_nodes_within_bound = max_measured_loss <= fidelity_loss_bound;
    let all_mandatory_nodes_retained = dag
        .claims
        .iter()
        .take(MAX_CONCEPT_DAG_NODES)
        .all(|c| !c.mandatory_core_causal || retained_ids.contains(&c.id));
    let preserves_mandatory_causal_edges = all_mandatory_nodes_retained
        && mandatory_edge_count == preserved_mandatory_edge_count
        && entries.iter().all(|e| e.quantitative_scale_ratio_preserved)
        && all_nodes_within_bound;

    Ok(AnalogyMapping {
        schema: "synth.story-analogy-mapping/v1".to_string(),
        preset_slug: profile.preset_slug.clone(),
        locale_bcp47: profile.locale.bcp47_tag.clone(),
        fidelity_loss_bound,
        max_measured_fidelity_loss: max_measured_loss,
        preserves_mandatory_causal_edges,
        mandatory_causal_edge_count: mandatory_edge_count,
        preserved_mandatory_causal_edge_count: preserved_mandatory_edge_count,
        entries,
        edge_verifications,
    })
}
