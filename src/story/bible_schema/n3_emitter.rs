// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

use super::character_spec::CharacterBibleSpecV2;
use super::continuity_ledger::ContinuityStateLedger;
use super::digest_validation::BibleValidationIssue;
use super::location_spec::LocationChronotopeSpecV2;
use super::n3_sections::{
    emit_characters_n3, emit_locations_and_continuity_n3, emit_styles_n3, emit_triple,
};
use super::style_spec::StyleBibleSpecV2;

/// Complete Volume I §4.2–4.4 Story Bible V2 document.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StoryBibleV2Bundle {
    pub project_iri: String,
    pub characters: Vec<CharacterBibleSpecV2>,
    pub styles: Vec<StyleBibleSpecV2>,
    pub locations: Vec<LocationChronotopeSpecV2>,
    pub continuity_ledger: ContinuityStateLedger,
}

/// Deterministic N3 emission receipt for `.q42` compilation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BibleV2EmissionReport {
    pub n3_document: String,
    pub triple_count: usize,
    pub blake3_digest_hex: String,
}

/// Validates all Story Bible V2 schemas (characters, turnaround sheets, SHA-256 `.p64`/LoRA pins,
/// Laban effort, vocal timbre, QECP-87 consent, Oklch chromophore swatches, `.cube` 3D LUTs,
/// optical lens kits, `.qac` sonic direction, geodetic chronotopes, and `ContinuityStateLedger`)
/// and emits deterministic Notation3 (`.n3`) triples ready for `.q42` compilation.
pub fn validate_and_emit_bible_v2_n3(
    bundle: &StoryBibleV2Bundle,
) -> Result<BibleV2EmissionReport, Vec<BibleValidationIssue>> {
    let mut issues = Vec::new();

    if bundle.project_iri.trim().is_empty() || !bundle.project_iri.contains(':') {
        issues.push(BibleValidationIssue::new(
            "StoryBibleV2Bundle",
            "<project>",
            "project_iri must be a non-empty IRI",
        ));
    }
    if bundle.styles.is_empty() {
        issues.push(BibleValidationIssue::new(
            "StoryBibleV2Bundle",
            &bundle.project_iri,
            "StoryBibleV2Bundle requires at least one StyleBibleSpecV2 (Vol I §6.1)",
        ));
    }

    for ch in &bundle.characters {
        issues.extend(ch.validate());
    }
    for st in &bundle.styles {
        issues.extend(st.validate());
    }
    for loc in &bundle.locations {
        issues.extend(loc.validate());
    }

    let char_ids: Vec<&str> = bundle
        .characters
        .iter()
        .map(|c| c.core.id.as_str())
        .collect();
    let loc_ids: Vec<&str> = bundle
        .locations
        .iter()
        .map(|l| l.core.id.as_str())
        .collect();
    for cv in bundle
        .continuity_ledger
        .detect_violations(&char_ids, &loc_ids)
    {
        issues.push(BibleValidationIssue::new(
            format!("ContinuityStateLedger::{:?}", cv.code),
            format!("{}::{}", cv.scene_id, cv.subject_id),
            cv.detail,
        ));
    }

    if !issues.is_empty() {
        return Err(issues);
    }

    // Emit deterministic N3 triples.
    let mut n3 = String::with_capacity(4096);
    n3.push_str("@prefix story: <https://ns.webcivics.net/synth-story#> .\n");
    n3.push_str("@prefix bio:   <https://qualiadb.org/ontology/human-rights#> .\n");
    n3.push_str("@prefix emf:   <https://ns.webcivics.net/emf#> .\n");
    n3.push_str("@prefix qac:   <https://ns.webcivics.net/qac#> .\n");
    n3.push_str("@prefix geo:   <http://www.w3.org/2003/01/geo/wgs84_pos#> .\n");
    n3.push_str("@prefix xsd:   <http://www.w3.org/2001/XMLSchema#> .\n\n");

    let mut count = 0usize;
    let proj_iri = format!("<{}>", bundle.project_iri.trim());
    emit_triple(&mut n3, &mut count, &proj_iri, "a", "story:StoryProject");

    emit_characters_n3(&mut n3, &mut count, &proj_iri, &bundle.characters);
    emit_styles_n3(&mut n3, &mut count, &proj_iri, &bundle.styles);
    emit_locations_and_continuity_n3(
        &mut n3,
        &mut count,
        &proj_iri,
        &bundle.locations,
        &bundle.continuity_ledger,
    );

    let digest_hex = blake3::hash(n3.as_bytes()).to_hex().to_string();
    Ok(BibleV2EmissionReport {
        n3_document: n3,
        triple_count: count,
        blake3_digest_hex: digest_hex,
    })
}
