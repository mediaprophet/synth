// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::{
    refactor::{format_turtle_object, OWL_THING},
    BNodeRestriction,
};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

pub(super) fn emit_shacl_shapes(
    shacl_path: &Path,
    acr_upper: &str,
    all_shape_classes: &[String],
    shapes_by_class: &BTreeMap<String, Vec<BNodeRestriction>>,
    disjoints_by_class: &BTreeMap<String, Vec<String>>,
) -> Result<(u64, u64), String> {
    let mut shacl_out = BufWriter::with_capacity(
        256 * 1024,
        File::create(shacl_path).map_err(|e| format!("create {}: {e}", shacl_path.display()))?,
    );
    writeln!(
        shacl_out,
        "@prefix rdf:  <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .\n\
         @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
         @prefix sh:   <http://www.w3.org/ns/shacl#> .\n\
         @prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .\n\
         @prefix q42:  <https://webizen.org/q42#> .\n\
         \n\
         # ── QualiaDB Native SHACL Logic Modality & Topological Extensions (logic_modalities_shacl.rs) ──\n\
         q42:{acr_upper}_DeonticNoCommodificationShape a sh:NodeShape ;\n\
             sh:targetClass <http://www.w3.org/2004/02/skos/core#Concept> ;\n\
             sh:deonticForbid true ;\n\
             sh:valuesConsentNonCoerced 0.5 ;\n\
             sh:valuesHarmBelowCeiling 0.0 ;\n\
             sh:not [ a sh:NodeShape ; sh:class <http://www.w3.org/2002/07/owl#Thing> ] .\n\
         \n\
         q42:{acr_upper}_EpistemicClaimShape a sh:NodeShape ;\n\
             sh:property [ sh:path q42:epistemicOpcode ; sh:datatype xsd:unsignedByte ; sh:minInclusive 32 ; sh:maxInclusive 34 ] ;\n\
             sh:property [ sh:path q42:certainty ; sh:datatype xsd:unsignedByte ; sh:minInclusive 128 ; sh:maxInclusive 255 ] .\n\
         \n\
         q42:{acr_upper}_TopologicalContainmentAndRadialShape a sh:NodeShape ;\n\
             sh:property [ sh:path q42:radialDepthMin ; sh:datatype xsd:double ; sh:minInclusive 0.0 ; sh:maxInclusive 1.0 ] ;\n\
             sh:property [ sh:path q42:radialDepthMax ; sh:datatype xsd:double ; sh:minInclusive 0.0 ; sh:maxInclusive 1.0 ] ;\n\
             sh:property [ sh:path q42:maxCavitySdfPhiM ; sh:datatype xsd:double ; sh:maxExclusive 0.0 ] ;\n\
             sh:property [ sh:path q42:maxEnthesisUvDriftM ; sh:datatype xsd:double ; sh:minInclusive 0.0 ; sh:maxInclusive 0.0001 ] ;\n\
             sh:property [ sh:path q42:volumeDetF ; sh:datatype xsd:double ; sh:minInclusive 0.85 ; sh:maxInclusive 1.15 ] ;\n\
             sh:property [ sh:path q42:rcc8Relation ; sh:in ( \"NTPP\" \"TPP\" \"EQ\" ) ] .\n\
         \n\
         q42:{acr_upper}_PathologicalLayerExceptionShape a sh:NodeShape ;\n\
             sh:property [ sh:path q42:authorizedException ; sh:in ( \"qualia:TissueInvasion\" \"qualia:Ulceration\" \"qualia:FollicularPortal\" \"qualia:CystRupture\" ) ] ;\n\
             sh:property [ sh:path q42:pathologyOntologyRef ; sh:minCount 1 ] ;\n\
             sh:property [ sh:path q42:independentRashMeshCount ; sh:datatype xsd:integer ; sh:maxInclusive 0 ] .\n"
    )
    .map_err(|e| e.to_string())?;

    let mut shacl_node_shapes = 0u64;
    let mut shacl_property_shapes = 0u64;

    for cls in all_shape_classes {
        shacl_node_shapes += 1;
        let shape_uri = format!("{cls}_Shape");
        writeln!(
            shacl_out,
            "<{shape_uri}> a sh:NodeShape ;\n    sh:targetClass <{cls}> ."
        )
        .map_err(|e| e.to_string())?;

        if let Some(restrictions) = shapes_by_class.get(cls) {
            for (idx, r) in restrictions.iter().enumerate() {
                let Some(on_prop) = r.on_property.as_deref() else {
                    continue;
                };
                shacl_property_shapes += 1;
                let prop_shape_uri = format!("{shape_uri}_prop_{idx}");
                writeln!(
                    shacl_out,
                    "<{shape_uri}> sh:property <{prop_shape_uri}> .\n\
                     <{prop_shape_uri}> a sh:PropertyShape ;\n    sh:path <{on_prop}> ."
                )
                .map_err(|e| e.to_string())?;

                if let Some(some_val) = r.some_values_from.as_deref() {
                    if some_val != OWL_THING {
                        let qvs_uri = format!("{prop_shape_uri}_qvs");
                        writeln!(
                            shacl_out,
                            "<{prop_shape_uri}> sh:qualifiedValueShape <{qvs_uri}> ;\n    sh:qualifiedMinCount 1 .\n\
                             <{qvs_uri}> sh:class <{some_val}> ."
                        )
                        .map_err(|e| e.to_string())?;
                    }
                }
                if let Some(all_val) = r.all_values_from.as_deref() {
                    if all_val != OWL_THING {
                        let pred = if all_val.starts_with("http://www.w3.org/2001/XMLSchema#") {
                            "sh:datatype"
                        } else {
                            "sh:class"
                        };
                        writeln!(shacl_out, "<{prop_shape_uri}> {pred} <{all_val}> .")
                            .map_err(|e| e.to_string())?;
                    }
                }
                if let Some(has_val) = r.has_value.as_deref() {
                    let obj = format_turtle_object(has_val, None);
                    writeln!(
                        shacl_out,
                        "<{prop_shape_uri}> sh:hasValue {obj} ."
                    )
                    .map_err(|e| e.to_string())?;
                }
                if let Some(min_c) = r.min_count {
                    writeln!(
                        shacl_out,
                        "<{prop_shape_uri}> sh:minCount {min_c} ."
                    )
                    .map_err(|e| e.to_string())?;
                }
                if let Some(max_c) = r.max_count {
                    writeln!(
                        shacl_out,
                        "<{prop_shape_uri}> sh:maxCount {max_c} ."
                    )
                    .map_err(|e| e.to_string())?;
                }
            }
        }

        if let Some(disjoints) = disjoints_by_class.get(cls) {
            for (d_idx, dis) in disjoints.iter().enumerate() {
                let not_uri = format!("{shape_uri}_not_{d_idx}");
                writeln!(
                    shacl_out,
                    "<{shape_uri}> sh:not <{not_uri}> .\n\
                     <{not_uri}> sh:class <{dis}> ."
                )
                .map_err(|e| e.to_string())?;
            }
        }
    }
    shacl_out.flush().map_err(|e| e.to_string())?;
    Ok((shacl_node_shapes, shacl_property_shapes))
}

/// Emit ShEx (Shape Expressions) cyclic/streaming topological & LoD grammar (.shex)
/// for stratified recursion over cyclic anatomy/biology and modular .hmc streaming.
pub(super) fn emit_shex_grammar(
    shex_path: &Path,
    acr_upper: &str,
    bioportal_ont_iri: &str,
    all_shape_classes: &[String],
    shapes_by_class: &BTreeMap<String, Vec<BNodeRestriction>>,
) -> Result<(), String> {
    let mut shex_out = BufWriter::with_capacity(
        64 * 1024,
        File::create(shex_path)
            .map_err(|e| format!("create {}: {e}", shex_path.display()))?,
    );
    writeln!(
        shex_out,
        "PREFIX qualia: <https://qualia.org/ns/anatomy#>\n\
         PREFIX hmc:    <https://qualia.org/ns/hmc#>\n\
         PREFIX skos:   <http://www.w3.org/2004/02/skos/core#>\n\
         PREFIX rdfs:   <http://www.w3.org/2000/01/rdf-schema#>\n\
         PREFIX xsd:    <http://www.w3.org/2001/XMLSchema#>\n\
         \n\
         # Stratified recursion & streaming .hmc LoD Shape Expressions for {acr_upper}\n\
         ABSTRACT <BiologicalEntity> {{\n\
           hmc:did                 IRI ;\n\
           rdfs:isDefinedBy        [ <{bioportal_ont_iri}> ] ;\n\
           qualia:radialDepthMin   xsd:float ? ;\n\
           qualia:radialDepthMax   xsd:float ? ;\n\
           qualia:containedIn      @<AnatomicalOrBiologicalCavity> ? ;\n\
           hmc:streamState         ( @<LoadedHmcPayload> OR @<WireframeStub> )\n\
         }}\n\
         \n\
         <AnatomicalOrBiologicalCavity> EXTENDS @<BiologicalEntity> {{\n\
           qualia:sdfClearanceEpsM xsd:float ;\n\
           qualia:encloses         @<BiologicalEntity> *\n\
         }}\n\
         \n\
         <StructuralScaffoldOrgan> EXTENDS @<BiologicalEntity> {{\n\
           qualia:radialDepthMin   [ 0.0 ] ;\n\
           qualia:articulatesWith  @<ArticularOrBranchJoint> * ;\n\
           qualia:enthesisSite     @<EnthesisOrAttachmentPatch> *\n\
         }}\n\
         \n\
         <ArticularOrBranchJoint> {{\n\
           hmc:did                 IRI ;\n\
           qualia:connectsElement  @<StructuralScaffoldOrgan> {{2,*}} ;\n\
           qualia:stabilizedBy     @<CompliantTether> * ;\n\
           qualia:retinacularWrap  @<RetinaculumOrSheathPulley> *\n\
         }}\n\
         \n\
         <CompliantTether> EXTENDS @<BiologicalEntity> {{\n\
           qualia:originPatch      @<EnthesisOrAttachmentPatch> ;\n\
           qualia:insertionPatch   @<EnthesisOrAttachmentPatch> ;\n\
           qualia:geodesicWrapSdf  IRI *\n\
         }}\n\
         \n\
         <EnthesisOrAttachmentPatch> {{\n\
           qualia:hostSurfaceIri   IRI ;\n\
           qualia:barycentricUv    xsd:string ;\n\
           qualia:stiffnessGradMpa xsd:string ?\n\
         }}\n\
         \n\
         <RetinaculumOrSheathPulley> {{\n\
           hmc:did                 IRI ;\n\
           qualia:anchoredTo       @<StructuralScaffoldOrgan> +\n\
         }}\n\
         \n\
         <LoadedHmcPayload> {{\n\
           hmc:sdfBufferOffset     xsd:unsignedLong ;\n\
           hmc:tenDVectorRef       IRI\n\
         }}\n\
         \n\
         <WireframeStub> {{\n\
           hmc:boundingSphereRadius xsd:float ;\n\
           hmc:chunkEndpoint        IRI\n\
         }}\n\
         \n\
         # Polymorphic Pathological & Dynamic Tissue Shapes (DOID / HP / MP / IDO / CL)\n\
         ABSTRACT <PathologicalEntity> EXTENDS @<BiologicalEntity> {{\n\
           qualia:pathologyOntologyRef IRI\n\
         }}\n\
         \n\
         <EncapsulatedLesion> EXTENDS @<PathologicalEntity> {{\n\
           qualia:isEncapsulated   [ true ] ;\n\
           qualia:boundaryBehavior [ \"displace_only\" ] ;\n\
           qualia:internalHydrostaticPressurePa xsd:float ?\n\
         }}\n\
         \n\
         <InvasiveLesion> EXTENDS @<PathologicalEntity> {{\n\
           qualia:boundaryBehavior      [ \"invasive_spiculated\" ] ;\n\
           qualia:authorizedException   [ \"qualia:TissueInvasion\" \"qualia:Ulceration\" ] ;\n\
           qualia:proliferationKinetics [ \"gompertzian\" \"logistic\" \"bertalanffy\" ] ? ;\n\
           qualia:tumorToHostStiffnessRatio xsd:float ;\n\
           qualia:invadesLayer          @<BiologicalEntity> +\n\
         }}\n\
         \n\
         <CutaneousFieldPhenotype> EXTENDS @<PathologicalEntity> {{\n\
           qualia:boundaryBehavior        [ \"manifold_reaction_diffusion\" ] ;\n\
           qualia:reactionDiffusionBuffer IRI ;\n\
           qualia:independentRashMeshes   [ 0 ]\n\
         }}\n"
    )
    .map_err(|e| e.to_string())?;
    for cls in all_shape_classes.iter().take(256) {
        if let Some(restrictions) = shapes_by_class.get(cls) {
            writeln!(
                shex_out,
                "<{cls}_ShEx> EXTENDS @<BiologicalEntity> EXTRA rdf:type {{"
            )
            .map_err(|e| e.to_string())?;
            for r in restrictions {
                if let Some(prop) = r.on_property.as_deref() {
                    if let Some(some_val) = r.some_values_from.as_deref() {
                        writeln!(shex_out, "  <{prop}> [ <{some_val}>~ ] + ;")
                            .map_err(|e| e.to_string())?;
                    } else if let Some(all_val) = r.all_values_from.as_deref() {
                        writeln!(shex_out, "  <{prop}> [ <{all_val}>~ ] * ;")
                            .map_err(|e| e.to_string())?;
                    }
                }
            }
            writeln!(shex_out, "  rdf:type [ skos:Concept ] ?\n}}")
                .map_err(|e| e.to_string())?;
        }
    }
    shex_out.flush().map_err(|e| e.to_string())?;
    Ok(())
}
