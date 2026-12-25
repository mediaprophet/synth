// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::{RadialLayerSample, ShExNodeSample};
use serde_json::{json, Value};

pub(super) fn has_verified_pathology_provenance(reference: Option<&str>) -> bool {
    let Some(r) = reference.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    let upper = r.to_ascii_uppercase();
    upper.contains("DOID")
        || upper.contains("HP_")
        || upper.contains("HP:")
        || upper.contains("MP_")
        || upper.contains("MP:")
        || upper.contains("IDO")
        || upper.contains("NCBITAXON")
        || upper.contains("MONDO")
}

pub(super) fn has_verified_invasion_authorization(s: &RadialLayerSample) -> bool {
    let exc_ok = matches!(
        s.authorized_exception.as_deref(),
        Some(
            "qualia:TissueInvasion"
                | "qualia:Ulceration"
                | "qualia:FollicularPortal"
                | "qualia:CystRupture"
        )
    );
    if !exc_ok || !has_verified_pathology_provenance(s.pathology_ontology_ref.as_deref()) {
        return false;
    }
    // An intact encapsulated benign lesion (cyst, lipoma) cannot cross layers unless CystRupture is authorized.
    if s.is_encapsulated == Some(true)
        && s.authorized_exception.as_deref() != Some("qualia:CystRupture")
    {
        return false;
    }
    true
}

/// Evaluate ShEx ShapeMap streaming `.hmc` contracts & stratified positive recursion over cyclic anatomical graphs.
pub fn verify_shex_shapemap_and_cyclic_topology(
    nodes: &[ShExNodeSample],
    violations: &mut Vec<String>,
) -> Value {
    let mut loaded_count = 0usize;
    let mut wireframe_stub_count = 0usize;
    let mut cyclic_loops_verified = 0usize;

    let known_ids: std::collections::HashSet<&str> =
        nodes.iter().map(|n| n.node_id.as_str()).collect();

    for n in nodes {
        if !n.did.starts_with("did:")
            && !n.did.starts_with("urn:")
            && !n.did.starts_with("qualia://")
        {
            violations.push(format!(
                "ShEx violation on `{}`@{}: `hmc:did` (`{}`) must be a valid DID/URN/Qualia IRI",
                n.node_id, n.shape, n.did
            ));
        }
        let oref_lower = n.ontology_ref.to_ascii_lowercase();
        if oref_lower.is_empty()
            || oref_lower.contains("owl#thing")
            || oref_lower.contains("owl:thing")
            || oref_lower.contains("owl#nothing")
            || oref_lower.contains("namedindividual")
        {
            violations.push(format!(
                "ShEx ingestion gate violation on `{}`@{}: forbidden or empty `qualia:ontologyRef` (`{}`); owl:Thing scaffolding must be stripped",
                n.node_id, n.shape, n.ontology_ref
            ));
        }
        match n.stream_state.as_str() {
            "LoadedHmcPayload" => {
                loaded_count += 1;
                if n.sdf_buffer_offset.is_none()
                    || n.ten_d_vector_ref.as_deref().unwrap_or("").is_empty()
                {
                    violations.push(format!(
                        "ShEx `@<LoadedHmcPayload>` violation on `{}`: requires both `sdf_buffer_offset` and `ten_d_vector_ref`",
                        n.node_id
                    ));
                }
            }
            "WireframeStub" => {
                wireframe_stub_count += 1;
                if n.bounding_sphere_radius.unwrap_or(0.0) <= 0.0
                    || n.chunk_endpoint.as_deref().unwrap_or("").is_empty()
                {
                    violations.push(format!(
                        "ShEx `@<WireframeStub>` violation on `{}`: requires positive `bounding_sphere_radius` and deferred `chunk_endpoint` IRI",
                        n.node_id
                    ));
                }
            }
            other => {
                violations.push(format!(
                    "ShEx polymorphic union violation on `{}`: `hmc:streamState` must be `LoadedHmcPayload` or `WireframeStub`, got `{other}`",
                    n.node_id
                ));
            }
        }
        if (n.shape == "SynovialJoint" || n.shape == "ArticularOrBranchJoint")
            && n.cyclic_links.len() < 2
        {
            violations.push(format!(
                "ShEx `@<{}>` cardinality violation on `{}`: `qualia:connectsBone` requires {{2,*}} connected scaffold nodes, got {}",
                n.shape,
                n.node_id,
                n.cyclic_links.len()
            ));
        }
        for target in &n.cyclic_links {
            if known_ids.contains(target.as_str()) {
                cyclic_loops_verified += 1;
            }
        }
    }

    json!({
        "shex_nodes_evaluated": nodes.len(),
        "loaded_hmc_payloads": loaded_count,
        "wireframe_lod_stubs": wireframe_stub_count,
        "stratified_cyclic_links_verified": cyclic_loops_verified,
        "pipeline_stages": [
            "1. ShEx + ShapeMaps + SemAct (BioPortal owl:Thing pruning, stratified cyclic recursion, streaming .hmc LoD union)",
            "2. N3Logic (transitive spatial closures deep_to*/contained_in*, radial depth d in [0,1], adipose spillover & systemic IgE pulse rules)",
            "3. SHACL + Etalon Solver (closed-world phi_cavity <= -eps, d_deep < d_superficial with DOID/HP exception guard, UV enthesis lock)"
        ]
    })
}
