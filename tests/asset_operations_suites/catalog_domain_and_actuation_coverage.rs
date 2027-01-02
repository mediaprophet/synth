// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use synth::production::assets::actuation::ACTUATION_ALIASES;

const DOMAIN_COVERAGE_EXAMPLE: &str = include_str!("../../examples/catalog_domain_coverage.vibe");

#[test]
fn multi_category_domain_coverage_vibe_fixture_executes_end_to_end() {
    let required_categories = [
        "zoology",
        "microbiology",
        "genomics",
        "meteorology",
        "geology",
        "agronomy",
        "evolution",
        "robotics",
        "materials",
        "ergonomics",
        "urbanism",
        "relativity",
        "chemosensory",
        "quantum",
        "physics",
        "chemistry",
        "medical",
        "governance",
        "rights",
        "provenance",
        "q42",
        "statistics",
        "economics",
        "solvers",
        "logic",
    ];
    for cat in required_categories {
        let needle = format!(".{cat}.");
        assert!(
            DOMAIN_COVERAGE_EXAMPLE.contains(&needle),
            "catalog_domain_coverage.vibe must exercise category '{cat}'"
        );
    }

    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let limits = ProductionLimits::for_quality_profile("production16").unwrap();
    let mut session = registry.session("files", Vec::new(), limits).unwrap();
    let candidate = session
        .submit(DOMAIN_COVERAGE_EXAMPLE, &cancel)
        .expect("catalog_domain_coverage.vibe must execute cleanly on ProductionSession")
        .expect("catalog_domain_coverage.vibe must produce candidate outputs");
    assert_eq!(candidate.outputs().len(), 3);
    let svg = candidate
        .outputs()
        .iter()
        .find(|r| r.key == "catalog-domain-coverage.svg")
        .expect("catalog-domain-coverage.svg");
    let svg_text = std::str::from_utf8(&svg.bytes).unwrap();
    assert!(svg_text.contains("Multi-Category Domain &amp; Actuation Coverage"));

    let cborld = candidate
        .outputs()
        .iter()
        .find(|r| r.key == "actuation-facility.cborld")
        .expect("actuation-facility.cborld");
    assert_eq!(&cborld.bytes[..3], &[0xD9, 0x05, 0x01]);
}

#[test]
fn all_39_poiesis_and_ecointent_actuation_aliases_resolve_and_execute_in_vibe() {
    assert_eq!(ACTUATION_ALIASES.len(), 39);
    let catalogue = synth::production::assets::catalogue();
    let legacy_aliases = catalogue["legacy_aliases"]
        .as_array()
        .expect("legacy_aliases array");

    let mut script = String::from("requires [capability(\"capability.invoke\")];\n");
    for (idx, &(alias, expected_canonical)) in ACTUATION_ALIASES.iter().enumerate() {
        assert_eq!(
            synth::production::assets::canonical(alias).as_ref(),
            expected_canonical,
            "assets::canonical must map {alias} -> {expected_canonical}"
        );
        assert!(
            legacy_aliases
                .iter()
                .any(|entry| entry["id"] == alias && entry["canonical"] == expected_canonical),
            "catalogue legacy_aliases must list {alias} -> {expected_canonical}"
        );
        if alias.starts_with("fauna.")
            || alias.starts_with("flora.")
            || alias.starts_with("mycology.")
            || alias.starts_with("humanoid.")
        {
            script.push_str(&format!(
                "let r_{idx} = capability.invoke(\"{alias}\", {{ entity: \"https://ns.civics.au/entity/taxa/item_{idx}\", schema: \"https://ns.civics.au/schema/q42#ActuationDispatch\", state: {{ stride_phase_rad: 0.35, non_violent: true }} }});\n"
            ));
        } else {
            script.push_str(&format!(
                "let r_{idx} = capability.invoke(\"{alias}\", {{ entity_iri: \"https://ns.civics.au/poiesis/entities/item_{idx}\", ontology_ns: \"https://ns.civics.au/poiesis/ontology#\", domain: \"made_world\", asset_class: \"twin\", footprint_m: [4.0, 2.0, 3.0], mass_kg: 500.0, grounded_datum_y_m: 0.0, operational_state: \"nominal\", epoch_year: 2026.0, non_violent: true, occupancy_load_01: 0.5, daylight_facade_glow_01: 0.5, env_input: 1.0, static_datum: true }});\n"
            ));
        }
    }
    script.push_str(
        "let asset = { files: [{ key: \"actuation-0.cborld\", resource: r_0.result_handle }, { key: \"actuation-38.cborld\", resource: r_38.result_handle }] };\n",
    );

    let registry = ProducerRegistry::with_builtins();
    let cancel = AtomicBool::new(false);
    let limits = ProductionLimits::for_quality_profile("production16").unwrap();
    let mut session = registry.session("files", Vec::new(), limits).unwrap();
    let candidate = session
        .submit(&script, &cancel)
        .expect("all 39 actuation aliases must execute cleanly in ProductionSession")
        .expect("actuation script must emit candidate");
    assert_eq!(candidate.outputs().len(), 2);
}
