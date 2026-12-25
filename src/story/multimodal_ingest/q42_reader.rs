// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::q42_lex::Q42LexMmap;
use qualia_core_db::q42_volume::{
    OpfsSliceRangeSource, Q42RangeVolume, WasmSliceQ42Reader, Q42_MAGIC,
};
use qualia_core_db::story_bible::verify_story_q42_volume;
use std::collections::BTreeMap;

use crate::story::ingest_and_audience::IngestedClaimRecord;

use super::n3_turtle::extract_claims_from_n3_turtle;
use super::qudt_detector::detect_qudt_unit_iri;
use super::types_and_claims::{
    build_claim_record, detect_sanctuary_flag, is_valid_iri_syntax, normalize_citation_iri,
    SourceModality,
};
use super::{DEFAULT_SPDX_LICENSE, DEFAULT_TRACK};

fn decode_q42_object_term(lex: &Q42LexMmap<'_>, hash: u64) -> String {
    if let Some(term) = lex.lookup_owned(hash) {
        return term;
    }
    let tag = hash >> 60;
    let payload = hash & 0x0FFF_FFFF_FFFF_FFFF;
    match tag {
        0b001 => payload.to_string(),
        0b011 => ((payload & 1) != 0).to_string(),
        _ => format!("urn:qualia:q42:hash:{hash:016x}"),
    }
}

pub(super) fn extract_claims_from_q42_binary(
    bytes: &[u8],
    source_uri: &str,
    default_track: &str,
    default_license: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    let receipt = verify_story_q42_volume(bytes, None)
        .map_err(|e| format!("Q42 volume verification failed: {e}"))?;
    if receipt.quin_count == 0 {
        return Err("Q42 volume contains zero verified NQuin records".to_string());
    }

    let vol = Q42RangeVolume::open(OpfsSliceRangeSource::new(bytes))
        .map_err(|e| format!("Q42 range volume open failed: {e}"))?;
    let hdr = vol.header();
    let lex_start = hdr.lex_offset as usize;
    let lex_end = lex_start
        .checked_add(hdr.lex_length as usize)
        .ok_or_else(|| "Q42 lexicon bounds overflow".to_string())?;
    let lex_slice = bytes
        .get(lex_start..lex_end)
        .ok_or_else(|| "Q42 lexicon slice out of bounds".to_string())?;
    let lex = Q42LexMmap::from_bytes(lex_slice)
        .map_err(|e| format!("Q42 lexicon decode failed: {e}"))?;

    let slice_reader =
        WasmSliceQ42Reader::open(bytes).map_err(|e| format!("Q42 reader open failed: {e}"))?;
    let quins = slice_reader
        .collect_all_quins()
        .map_err(|e| format!("Q42 quin collection failed: {e}"))?;

    let default_cite = normalize_citation_iri(source_uri);
    let mut resolved_triples: Vec<(String, String, String, String)> = Vec::with_capacity(quins.len());
    for q in &quins {
        let s = lex
            .lookup_owned(q.subject)
            .unwrap_or_else(|| format!("urn:qualia:q42:hash:{:016x}", q.subject));
        let p = lex
            .lookup_owned(q.predicate)
            .unwrap_or_else(|| format!("urn:qualia:q42:hash:{:016x}", q.predicate));
        let o = decode_q42_object_term(&lex, q.object);
        let c = lex
            .lookup_owned(q.context)
            .unwrap_or_else(|| format!("urn:qualia:q42:hash:{:016x}", q.context));
        resolved_triples.push((s, p, o, c));
    }

    const STORY_HAS_CONCEPT: &str = "https://qualiadb.org/ontology/synth-story-bible#hasConceptNode";
    const STORY_PARENT: &str = "https://qualiadb.org/ontology/synth-story-bible#derivedFromConcept";
    const STORY_CITE: &str = "https://qualiadb.org/ontology/synth-story-bible#primaryCitation";
    const STORY_LIC: &str = "https://qualiadb.org/ontology/synth-story-bible#licenseRegime";
    const STORY_SANCTUARY: &str = "https://qualiadb.org/ontology/synth-story-bible#sanctuarySphere";
    const QUDT_PRED: &str = "http://qudt.org/schema/qudt/unit";
    const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";

    let is_story_concept_dag = resolved_triples
        .iter()
        .any(|(_, p, _, _)| p == STORY_HAS_CONCEPT);
    let mut claims = Vec::new();

    if is_story_concept_dag {
        let mut concept_order: Vec<String> = Vec::new();
        let mut by_subject: BTreeMap<String, Vec<(String, String, String)>> = BTreeMap::new();
        for (s, p, o, c) in &resolved_triples {
            if p == STORY_HAS_CONCEPT && !concept_order.contains(o) {
                concept_order.push(o.clone());
            }
            by_subject
                .entry(s.clone())
                .or_default()
                .push((p.clone(), o.clone(), c.clone()));
        }

        for (idx0, concept_iri) in concept_order.iter().enumerate() {
            let facts = by_subject.get(concept_iri).map(Vec::as_slice).unwrap_or(&[]);
            let mut track = default_track.to_string();
            let mut license = default_license.to_string();
            let mut citation = default_cite.clone();
            let mut qudt_unit: Option<String> = None;
            let mut parents = Vec::new();
            let mut branch: Option<String> = None;
            let mut tainted = receipt.sanctuary_flagged;

            for (p, o, c) in facts {
                if c.ends_with(":branch:A") {
                    branch = Some("A".to_string());
                } else if c.ends_with(":branch:B") {
                    branch = Some("B".to_string());
                }
                if p == RDF_TYPE {
                    if o.ends_with("#EmpiricalClaim") {
                        track = "Empirical".to_string();
                    } else if o.ends_with("#AllegoricalClaim") {
                        track = "Allegorical".to_string();
                    } else if o.ends_with("#CulturalTraditionClaim") {
                        track = "CulturalTradition".to_string();
                    } else if o.ends_with("#FictionalClaim") {
                        track = "Fictional".to_string();
                    } else if o.ends_with("#PromotionalClaim") {
                        track = "Promotional".to_string();
                    }
                } else if p == STORY_CITE {
                    citation = o.clone();
                } else if p == QUDT_PRED {
                    qudt_unit = Some(o.clone());
                } else if p == STORY_PARENT {
                    parents.push(
                        o.strip_prefix("urn:qualia:story:concept:")
                            .unwrap_or(o)
                            .to_string(),
                    );
                } else if p == STORY_LIC {
                    license = o
                        .strip_prefix("urn:qualia:license:")
                        .unwrap_or(default_license)
                        .to_string();
                    if license == "UPSTREAM-PERMISSIVE" {
                        license = "CC-BY-4.0".to_string();
                    } else if license == "UNATTRIBUTED" {
                        license = default_license.to_string();
                    }
                } else if p == STORY_SANCTUARY || o.contains("Selfhood") {
                    tainted = true;
                }
            }

            let short_id = concept_iri
                .strip_prefix("urn:qualia:story:concept:")
                .unwrap_or(concept_iri)
                .to_string();
            let unit_label = qudt_unit.as_deref().unwrap_or("none");
            let statement = format!(
                "Q42 Concept `{short_id}` ({track}, unit={unit_label}, cite={citation})"
            );
            claims.push(IngestedClaimRecord {
                id: short_id,
                statement,
                track,
                spdx_license: license,
                citation_uri: Some(citation),
                mandatory_core_causal: idx0 == 0,
                quantitative_claim: qudt_unit.is_some(),
                sanctuary_tainted_local_only: tainted,
                parent_ids: parents,
                byte_span: None,
                line_number: Some(idx0 + 1),
                qudt_unit_iri: qudt_unit,
                branch,
            });
        }
    } else {
        for (idx0, (s, p, o, c)) in resolved_triples.iter().enumerate() {
            let combined = format!("{s} {p} {o} {c}");
            let explicit_unit = if p == QUDT_PRED {
                Some(o.clone())
            } else {
                detect_qudt_unit_iri(&combined)
            };
            let cite = if is_valid_iri_syntax(s) {
                s.clone()
            } else {
                default_cite.clone()
            };
            let tainted = receipt.sanctuary_flagged || detect_sanctuary_flag(&combined);
            claims.push(build_claim_record(
                idx0 + 1,
                None,
                format!("Q42 Triple: <{s}> <{p}> <{o}> [graph <{c}>]"),
                default_track,
                default_license,
                cite,
                Some(idx0 + 1),
                None,
                explicit_unit,
                tainted,
            ));
        }
    }

    if claims.is_empty() {
        return Err("verified Q42 volume produced zero semantic claims".to_string());
    }
    Ok(claims)
}

pub(super) fn extract_q42_or_n3_internal(
    bytes: &[u8],
    source_uri: &str,
    default_track: &str,
    default_license: &str,
) -> Result<(Vec<IngestedClaimRecord>, SourceModality), String> {
    if bytes.starts_with(&Q42_MAGIC) {
        let claims =
            extract_claims_from_q42_binary(bytes, source_uri, default_track, default_license)?;
        Ok((claims, SourceModality::Q42Volume))
    } else if source_uri.to_ascii_lowercase().ends_with(".q42") {
        Err("file has .q42 extension but lacks canonical `Q42\\0` unified volume magic".to_string())
    } else {
        let claims =
            extract_claims_from_n3_turtle(bytes, source_uri, default_track, default_license)?;
        Ok((claims, SourceModality::TurtleN3))
    }
}

/// Read binary `.q42` unified volumes via `qualia_core_db::story_bible::verify_story_q42_volume`
/// or parse Turtle/N3 triples and N3Logic rules.
pub fn extract_claims_from_q42_or_n3(
    bytes: &[u8],
    source_uri: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    let (claims, _) =
        extract_q42_or_n3_internal(bytes, source_uri, DEFAULT_TRACK, DEFAULT_SPDX_LICENSE)?;
    Ok(claims)
}
