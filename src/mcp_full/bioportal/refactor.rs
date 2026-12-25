// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{shacl_shex, BNodeRestriction, OwlRefactorStats};
use qualia_core_db::ingest::{streaming_import_rdf_with_report, IngestMode, IngestReport};
use qualia_core_db::query::ingest_formats::parse_triples_format;
use qualia_core_db::query::ingest_job::infer_rdf_format;
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const RDFS_SUBCLASS_OF: &str = "http://www.w3.org/2000/01/rdf-schema#subClassOf";
const RDFS_SUBPROPERTY_OF: &str = "http://www.w3.org/2000/01/rdf-schema#subPropertyOf";
const RDFS_IS_DEFINED_BY: &str = "http://www.w3.org/2000/01/rdf-schema#isDefinedBy";
pub(super) const OWL_THING: &str = "http://www.w3.org/2002/07/owl#Thing";
const OWL_NOTHING: &str = "http://www.w3.org/2002/07/owl#Nothing";
const OWL_NAMED_INDIVIDUAL: &str = "http://www.w3.org/2002/07/owl#NamedIndividual";
const OWL_CLASS: &str = "http://www.w3.org/2002/07/owl#Class";
const OWL_RESTRICTION: &str = "http://www.w3.org/2002/07/owl#Restriction";
const OWL_ON_PROPERTY: &str = "http://www.w3.org/2002/07/owl#onProperty";
const OWL_SOME_VALUES_FROM: &str = "http://www.w3.org/2002/07/owl#someValuesFrom";
const OWL_ALL_VALUES_FROM: &str = "http://www.w3.org/2002/07/owl#allValuesFrom";
const OWL_HAS_VALUE: &str = "http://www.w3.org/2002/07/owl#hasValue";
const OWL_MIN_CARDINALITY: &str = "http://www.w3.org/2002/07/owl#minCardinality";
const OWL_MIN_Q_CARDINALITY: &str = "http://www.w3.org/2002/07/owl#minQualifiedCardinality";
const OWL_MAX_CARDINALITY: &str = "http://www.w3.org/2002/07/owl#maxCardinality";
const OWL_MAX_Q_CARDINALITY: &str = "http://www.w3.org/2002/07/owl#maxQualifiedCardinality";
const OWL_CARDINALITY: &str = "http://www.w3.org/2002/07/owl#cardinality";
const OWL_Q_CARDINALITY: &str = "http://www.w3.org/2002/07/owl#qualifiedCardinality";
const OWL_DISJOINT_WITH: &str = "http://www.w3.org/2002/07/owl#disjointWith";
const OWL_EQUIVALENT_CLASS: &str = "http://www.w3.org/2002/07/owl#equivalentClass";
const OWL_TRANSITIVE_PROP: &str = "http://www.w3.org/2002/07/owl#TransitiveProperty";
const OWL_SYMMETRIC_PROP: &str = "http://www.w3.org/2002/07/owl#SymmetricProperty";
const OWL_INVERSE_OF: &str = "http://www.w3.org/2002/07/owl#inverseOf";
const SKOS_CONCEPT: &str = "http://www.w3.org/2004/02/skos/core#Concept";
const SKOS_BROADER: &str = "http://www.w3.org/2004/02/skos/core#broader";

pub(super) fn is_iri(term: &str) -> bool {
    !term.starts_with("_:")
        && !term.contains(|c: char| {
            c.is_whitespace() || matches!(c, '<' | '>' | '"' | '{' | '}' | '|' | '^' | '`' | '\\')
        })
        && (term.starts_with("http://")
            || term.starts_with("https://")
            || term.starts_with("urn:")
            || term.starts_with("did:")
            || term.starts_with("obo:"))
}

fn escape_turtle_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

pub(super) fn format_turtle_object(obj: &str, packed: Option<u64>) -> String {
    if is_iri(obj) {
        return format!("<{obj}>");
    }
    if obj.starts_with('"') && obj.contains("\"^^<") {
        return obj.to_owned();
    }
    if let Some(at_idx) = obj.rfind('@') {
        let lang = &obj[at_idx + 1..];
        let valid_bcp47 = !lang.is_empty()
            && lang.len() <= 16
            && !obj[..at_idx].contains("://")
            && lang
                .split('-')
                .next()
                .is_some_and(|primary| (2..=3).contains(&primary.len()) && primary.chars().all(|c| c.is_ascii_alphabetic()))
            && lang
                .split('-')
                .all(|sub| !sub.is_empty() && sub.len() <= 8 && sub.chars().all(|c| c.is_ascii_alphanumeric()));
        if valid_bcp47 {
            return format!("\"{}\"@{lang}", escape_turtle_literal(&obj[..at_idx]));
        }
    }
    if packed.is_some() {
        if obj.parse::<i64>().is_ok() || obj == "true" || obj == "false" {
            return obj.to_owned();
        }
    }
    format!("\"{}\"", escape_turtle_literal(obj))
}

/// Streaming OWL -> Linked References (`_refs.ttl`) + SHACL Shapes (`_shapes.shacl.ttl`)
/// + N3Logic Rules (`_rules.n3`) + sealed `.q42` volume pipeline.
pub fn refactor_owl_to_linked_shacl_n3(
    source_path: &Path,
    acronym: &str,
    out_dir: &Path,
    explicit_out_q42: Option<&str>,
    compile_q42: bool,
    ingest_to_graph: bool,
    segment_mib: Option<u64>,
) -> Result<OwlRefactorStats, String> {
    fs::create_dir_all(out_dir).map_err(|e| format!("mkdir {}: {e}", out_dir.display()))?;
    let acr_upper = acronym.to_ascii_uppercase();
    let acr_lower = acronym.to_ascii_lowercase();
    let bioportal_ont_iri = format!("https://bioportal.bioontology.org/ontologies/{acr_upper}");

    let refs_path = out_dir.join(format!("{acr_lower}_refs.ttl"));
    let shacl_path = out_dir.join(format!("{acr_lower}_shapes.shacl.ttl"));
    let n3_path = out_dir.join(format!("{acr_lower}_rules.n3"));
    let shex_path = out_dir.join(format!("{acr_lower}_shapes.shex"));

    let mut refs_out = BufWriter::with_capacity(
        256 * 1024,
        File::create(&refs_path).map_err(|e| format!("create {}: {e}", refs_path.display()))?,
    );
    let mut n3_out = BufWriter::with_capacity(
        256 * 1024,
        File::create(&n3_path).map_err(|e| format!("create {}: {e}", n3_path.display()))?,
    );

    writeln!(
        refs_out,
        "@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .\n\
         @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
         @prefix skos: <http://www.w3.org/2004/02/skos/core#> .\n\
         @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n"
    )
    .map_err(|e| e.to_string())?;

    writeln!(
        n3_out,
        "@prefix rdf:    <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .\n\
         @prefix rdfs:   <http://www.w3.org/2000/01/rdf-schema#> .\n\
         @prefix skos:   <http://www.w3.org/2004/02/skos/core#> .\n\
         @prefix log:    <http://www.w3.org/2000/10/swap/log#> .\n\
         @prefix math:   <http://www.w3.org/2000/10/swap/math#> .\n\
         @prefix fma:    <http://purl.org/sig/ont/fma/> .\n\
         @prefix obo:    <http://purl.obolibrary.org/obo/> .\n\
         @prefix qualia: <https://qualia.org/ns/anatomy#> .\n\
         @prefix q42:    <https://webizen.org/q42#> .\n\
         \n\
         # 1. Transitive Anatomical Containment & Radial Depth Closure\n\
         {{ ?a fma:contained_in ?b . ?b fma:contained_in ?c }} => {{ ?a fma:contained_in ?c }} .\n\
         {{ ?a fma:deep_to ?b . ?b fma:deep_to ?c }} => {{ ?a fma:deep_to ?c }} .\n\
         {{ ?a fma:superficial_to ?b }} => {{ ?b fma:deep_to ?a }} .\n\
         {{ ?a obo:BFO_0000050 ?b . ?b obo:BFO_0000050 ?c }} => {{ ?a obo:BFO_0000050 ?c }} .\n\
         \n\
         # 2. Adipose Tissue Expandability Threshold & Visceral/Ectopic WAT Spillover Rule\n\
         {{ ?depot a obo:CL_0000136 ;\n\
                  qualia:subcutaneousSaturationRatio ?sat .\n\
           ?sat math:greaterThan 1.0 }} => {{\n\
           ?depot qualia:routesExcessLipidTo obo:UBERON_0014454 ;\n\
                  qualia:activatesEctopicVisceralSpillover true }}\n\
         .\n\
         \n\
         # 3. Non-Local Visceral Pathogen -> Systemic IgE/Histamine Pulse -> Cutaneous Reaction-Diffusion Rash\n\
         {{ ?pathogen fma:contained_in obo:UBERON_0000160 ;\n\
                     qualia:emitsSystemicPulse qualia:IgE_Histamine_Surge .\n\
           ?dermalReceptor qualia:radialDepthMin ?d .\n\
           ?d math:notLessThan 0.92 }} => {{\n\
           ?dermalReceptor qualia:activatesBistableReactionDiffusion true ;\n\
                           qualia:shaderChannels ( \"erythema_hemoglobin_sss\" \"edema_micro_displacement\" \"stratum_corneum_desquamation\" ) }}\n\
         .\n"
    )
    .map_err(|e| e.to_string())?;

    let fmt = infer_rdf_format(&source_path.to_string_lossy());
    let file = File::open(source_path)
        .map_err(|e| format!("cannot open {}: {e}", source_path.display()))?;
    let reader = BufReader::with_capacity(256 * 1024, file);

    let mut total_triples = 0u64;
    let mut owl_thing_purged = 0u64;
    let mut classes_converted = 0u64;
    let mut linked_ref_triples = 0u64;
    let mut n3_subsumption_rules = 0u64;
    let mut n3_property_rules = 0u64;

    let mut bnodes: HashMap<String, BNodeRestriction> = HashMap::new();
    let mut class_bnode_parents: Vec<(String, String)> = Vec::new();
    let mut class_disjoints: Vec<(String, String)> = Vec::new();

    let default_base = qualia_core_db::ingest::catalog_base_iri(source_path);
    parse_triples_format(fmt, reader, default_base, &mut |raw| {
        total_triples += 1;
        let s = raw.subject.as_str();
        let p = raw.predicate.as_str();
        let o = raw.object.as_str();

        // 1. No-Commodification-of-Life Rule: strip owl:Thing, owl:Nothing, owl:NamedIndividual
        if s == OWL_THING
            || s == OWL_NOTHING
            || o == OWL_THING
            || o == OWL_NOTHING
            || o == OWL_NAMED_INDIVIDUAL
        {
            owl_thing_purged += 1;
            return;
        }

        // 2. Accumulate blank-node OWL Restrictions for SHACL translation
        if s.starts_with("_:") {
            let entry = bnodes.entry(raw.subject.clone()).or_default();
            match p {
                RDF_TYPE if o == OWL_RESTRICTION => entry.is_restriction = true,
                OWL_ON_PROPERTY if is_iri(o) => entry.on_property = Some(raw.object),
                OWL_SOME_VALUES_FROM if is_iri(o) => entry.some_values_from = Some(raw.object),
                OWL_ALL_VALUES_FROM if is_iri(o) => entry.all_values_from = Some(raw.object),
                OWL_HAS_VALUE => entry.has_value = Some(raw.object),
                OWL_MIN_CARDINALITY | OWL_MIN_Q_CARDINALITY => {
                    entry.min_count = o.parse::<u64>().ok();
                }
                OWL_MAX_CARDINALITY | OWL_MAX_Q_CARDINALITY => {
                    entry.max_count = o.parse::<u64>().ok();
                }
                OWL_CARDINALITY | OWL_Q_CARDINALITY => {
                    if let Ok(c) = o.parse::<u64>() {
                        entry.min_count = Some(c);
                        entry.max_count = Some(c);
                    }
                }
                _ => {}
            }
            return;
        }

        if !is_iri(s) {
            return;
        }

        // 3. Convert owl:Class declarations on named IRIs into skos:Concept linked references
        if p == RDF_TYPE && o == OWL_CLASS {
            classes_converted += 1;
            let _ = writeln!(
                refs_out,
                "<{s}> <{RDF_TYPE}> <{SKOS_CONCEPT}> .\n<{s}> <{RDFS_IS_DEFINED_BY}> <{bioportal_ont_iri}> ."
            );
            linked_ref_triples += 2;
            return;
        }

        // 4. Route rdfs:subClassOf / owl:equivalentClass
        if p == RDFS_SUBCLASS_OF || p == OWL_EQUIVALENT_CLASS {
            if o.starts_with("_:") {
                class_bnode_parents.push((raw.subject, raw.object));
            } else if is_iri(o) {
                n3_subsumption_rules += 1;
                let _ = writeln!(n3_out, "{{ ?entity a <{s}> }} => {{ ?entity a <{o}> }} .");
                let _ = writeln!(refs_out, "<{s}> <{SKOS_BROADER}> <{o}> .");
                linked_ref_triples += 1;
            }
            return;
        }

        // 5. Route owl:disjointWith to SHACL sh:not
        if p == OWL_DISJOINT_WITH && is_iri(o) {
            class_disjoints.push((raw.subject, raw.object));
            return;
        }

        // 6. Compile property algebra into N3Logic rules
        if p == RDF_TYPE && o == OWL_TRANSITIVE_PROP {
            n3_property_rules += 1;
            let _ = writeln!(
                n3_out,
                "{{ ?x <{s}> ?y . ?y <{s}> ?z }} => {{ ?x <{s}> ?z }} ."
            );
        } else if p == RDF_TYPE && o == OWL_SYMMETRIC_PROP {
            n3_property_rules += 1;
            let _ = writeln!(n3_out, "{{ ?x <{s}> ?y }} => {{ ?y <{s}> ?x }} .");
        } else if p == OWL_INVERSE_OF && is_iri(o) {
            n3_property_rules += 1;
            let _ = writeln!(n3_out, "{{ ?x <{s}> ?y }} => {{ ?y <{o}> ?x }} .");
        } else if p == RDFS_SUBPROPERTY_OF && is_iri(o) {
            n3_property_rules += 1;
            let _ = writeln!(n3_out, "{{ ?x <{s}> ?y }} => {{ ?x <{o}> ?y }} .");
        }

        // 7. Preserve all dereferenceable linked-reference & annotation triples (excluding anonymous bnodes)
        if !o.starts_with("_:") {
            let obj_turtle = format_turtle_object(o, raw.packed_object);
            let _ = writeln!(refs_out, "<{s}> <{p}> {obj_turtle} .");
            linked_ref_triples += 1;
        }
    })?;

    refs_out.flush().map_err(|e| e.to_string())?;
    n3_out.flush().map_err(|e| e.to_string())?;

    let mut shapes_by_class: BTreeMap<String, Vec<BNodeRestriction>> = BTreeMap::new();
    for (cls, bnode_id) in class_bnode_parents {
        if let Some(rest) = bnodes.get(&bnode_id) {
            if rest.on_property.is_some() {
                shapes_by_class
                    .entry(cls)
                    .or_default()
                    .push(rest.clone());
            }
        }
    }
    let mut disjoints_by_class: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (cls, other) in class_disjoints {
        disjoints_by_class.entry(cls).or_default().push(other);
    }

    let mut all_shape_classes: Vec<String> = shapes_by_class
        .keys()
        .chain(disjoints_by_class.keys())
        .cloned()
        .collect();
    all_shape_classes.sort();
    all_shape_classes.dedup();

    let (shacl_node_shapes, shacl_property_shapes) = shacl_shex::emit_shacl_shapes(
        &shacl_path,
        &acr_upper,
        &all_shape_classes,
        &shapes_by_class,
        &disjoints_by_class,
    )?;

    shacl_shex::emit_shex_grammar(
        &shex_path,
        &acr_upper,
        &bioportal_ont_iri,
        &all_shape_classes,
        &shapes_by_class,
    )?;

    let mut q42_path_str = None;
    let mut q42_quins_written = None;
    let mut q42_lex_terms = None;

    if compile_q42 {
        let q42_dest = match explicit_out_q42 {
            Some(name) => {
                let pb = PathBuf::from(name);
                if pb.is_absolute() {
                    pb
                } else if let Some(root) = crate::operator::workspace::effective_output_root() {
                    root.join(name)
                } else {
                    out_dir.join(name)
                }
            }
            None => out_dir.join(format!("{acr_lower}_refactored.q42")),
        };
        if q42_dest.exists() {
            let _ = fs::remove_file(&q42_dest);
        }

        let combined_ttl = out_dir.join(format!("{acr_lower}_combined.ttl"));
        {
            let mut comb = BufWriter::with_capacity(
                256 * 1024,
                File::create(&combined_ttl).map_err(|e| e.to_string())?,
            );
            let mut r1 = File::open(&refs_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut r1, &mut comb).map_err(|e| e.to_string())?;
            let mut r2 = File::open(&shacl_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut r2, &mut comb).map_err(|e| e.to_string())?;
            comb.flush().map_err(|e| e.to_string())?;
        }

        let max_seg = segment_mib.map(|m| m.saturating_mul(1024 * 1024));
        let written = streaming_import_rdf_with_report(
            &combined_ttl.to_string_lossy(),
            &q42_dest.to_string_lossy(),
            IngestMode::Complete,
            max_seg,
            IngestReport::silent(),
        )
        .map_err(|e| format!("QualiaDB Q42 compile of refactored ontology failed: {e}"))?;
        let _ = fs::remove_file(&combined_ttl);

        let lex_count = qualia_core_db::q42_volume::Q42Volume::open(&q42_dest)
            .ok()
            .and_then(|v| v.lex_view().ok().map(|l| l.entry_count()))
            .unwrap_or(0);

        if ingest_to_graph {
            let quins = qualia_core_db::ontology_loader::load_q42_file(&q42_dest);
            qualia_core_db::daemon_graph::extend_with_ontology_quins_slice(&quins);
        }

        q42_path_str = Some(q42_dest.display().to_string());
        q42_quins_written = Some(written);
        q42_lex_terms = Some(lex_count);
    }

    Ok(OwlRefactorStats {
        acronym: acr_upper,
        source_path: source_path.display().to_string(),
        total_triples_scanned: total_triples,
        owl_thing_purged,
        classes_converted_to_skos_concepts: classes_converted,
        linked_reference_triples: linked_ref_triples,
        shacl_node_shapes,
        shacl_property_shapes,
        n3_subsumption_rules,
        n3_property_algebra_rules: n3_property_rules,
        refs_ttl_path: refs_path.display().to_string(),
        shacl_ttl_path: shacl_path.display().to_string(),
        n3_rules_path: n3_path.display().to_string(),
        shex_path: shex_path.display().to_string(),
        q42_path: q42_path_str,
        q42_quins_written,
        q42_lex_terms,
    })
}
