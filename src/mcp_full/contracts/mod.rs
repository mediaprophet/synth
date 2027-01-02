// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

//! Explicit production output recipes and a bounded native review subprocess.
use serde_json::{json, Value};

mod preview;
mod synthesized;
mod table_part1;
mod table_part2;
mod table_part3;
#[cfg(test)]
mod tests;

pub(in crate::mcp_full) use preview::native_preview;

pub(super) fn output_recipes() -> Value {
    json!([{
        "id": "rgba_png",
        "resource_key": "image.png",
        "resource_kind": "png",
        "source": "requires [capability(\"capability.invoke\")]; let image = capability.invoke(\"hypermedia.radiance.create_rgba\", {width:8,height:8,color:[51,102,153,255]}); let png = capability.invoke(\"hypermedia.radiance.encode_rgba_png\", {image:image}); let mut asset = {files:[{key:\"image.png\",resource:png}]};"
    }, {
        "id": "sprite_record_png",
        "resource_key": "sheet.png",
        "resource_kind": "png",
        "source": "requires [capability(\"capability.invoke\")]; let tile = capability.invoke(\"hypermedia.radiance.create_rgba\", {width:8,height:8,color:[51,102,153,255]}); let sheet = capability.invoke(\"hypermedia.radiance.pack_sprite_sheet\", {tiles:[tile],columns:1,padding:0}); let mut asset = {files:[{key:\"sheet.png\",resource:sheet.png}]};"
    }, {
        "id": "lossless_sequence",
        "resource_key": "sequence.json",
        "resource_kind": "json",
        "source": "requires [capability(\"capability.invoke\")]; let tile = capability.invoke(\"hypermedia.radiance.create_rgba\", {width:8,height:8,color:[51,102,153,255]}); let sequence = capability.invoke(\"hypermedia.chronicle.capture_deterministic_movie\", {frames:[tile,tile],fps:{numerator:24000,denominator:1001},profile:\"png-sequence\"}); let mut asset = {files:[{key:\"sequence.json\",resource:sequence.manifest_resource}]};"
    }, {
        "id": "emf",
        "resource_key": "field.emf",
        "resource_kind": "emf",
        "container_magic": "Q42EMF64",
        "container_version": 4,
        "source": "requires [capability(\"capability.invoke\")]; let emf = capability.invoke(\"hypermedia.electromagnetics.compile_emf\", {origin:[0.0,0.0,0.0],voxel_size:0.5,grid_dims:[1,1,1],epoch_s:1700000000.0,sources:[{position:[0.0,0.0,0.0],e_amplitude:[150.0,0.0,0.0],wavelength_nm:550.0,phase:0.0}]}); let mut asset = {files:[{key:\"field.emf\",resource:emf}]};"
    }, {
        "id": "qac",
        "resource_key": "signal.qac",
        "resource_kind": "qac",
        "container_magic": "qac\0\0\0\0\0",
        "container_version": 1,
        "source": "requires [capability(\"capability.invoke\")]; let tone = capability.invoke(\"hypermedia.acoustics.synthesize_tone\", {frequency:440.0,sample_rate:48000,frames:256,amplitude:0.3}); let qac = capability.invoke(\"hypermedia.acoustics.encode_aac\", {audio:tone,format:\"qac\"}); let mut asset = {files:[{key:\"signal.qac\",resource:qac}]};"
    }])
}

pub(in crate::mcp_full) fn catalogue() -> Value {
    let operations: Vec<Value> = crate::production::assets::ontology::MORPHISMS.iter().map(|operation| {
        let (kind, mut fields, mut encoder) = table_part1::contract_shape(operation.id)
            .or_else(|| table_part2::contract_shape(operation.id))
            .or_else(|| table_part3::contract_shape(operation.id))
            .unwrap_or_else(|| synthesized::synthesize_contract_shape(operation));
        if kind == "record" && fields.as_array().is_some_and(Vec::is_empty) {
            let (synth_fields, synth_enc) = synthesized::synthesize_expansion_record_fields(operation);
            fields = synth_fields;
            if encoder.is_null() {
                encoder = synth_enc;
            }
        }
        let param_names: Vec<&str> = operation
            .abi_descriptor
            .params
            .iter()
            .map(|p| p.name)
            .collect();
        let attribute_edit = matches!(operation.id,
            "hypermedia.manifold.boolean_3d" | "hypermedia.manifold.simplify" | "hypermedia.manifold.radial_euler"
            | "hypermedia.manifold.bevel" | "hypermedia.manifold.inset" | "hypermedia.manifold.solidify"
            | "hypermedia.manifold.bisect_plane" | "hypermedia.manifold.subdivide_catmull_clark"
            | "hypermedia.manifold.evaluate_field" | "hypermedia.manifold.realize_instances" | "hypermedia.manifold.mesh_to_sdf_brick"
            | "hypermedia.manifold.sweep_assembly_profile" | "hypermedia.surface.unwrap_slim");
        let extensions = if attribute_edit {json!({"attribute_policy":{"type":"string","enum":["preserve","discard"],"default":"preserve",
            "semantics":"Preserve refuses geometry-only edits of attributed meshes unless a supported remap transports them. Discard explicitly creates a geometry revision requiring surface rebind/bake; source remains intact.",
            "unwrap_exception":"Untextured slim/atlas preserves the supported remapped mesh; atlas exposes source_vertices. Textured rebaking is required."}})} else {json!({})};
        json!({"id": operation.id, "category": operation.category, "morphism": operation.morphism,
            "morphism_kind": operation.morphism_kind, "execution_host":"synth.production", "domain": operation.domain,
            "codomain": operation.codomain, "arguments": operation.arguments, "parameters": param_names,
            "schema_metadata": {
                "canonical_iri": operation.abi_descriptor.canonical_iri.iri,
                "schema_hash": format!("{:016x}", operation.abi_descriptor.contract.schema_hash),
                "determinism": format!("{:?}", operation.abi_descriptor.determinism),
                "reversibility": format!("{:?}", operation.abi_descriptor.reversibility),
                "units_and_frames": operation.units_and_frames
            },
            "input_extensions": extensions,
            "output":{"type":kind,"resource_fields":fields,"encoder":encoder},
            "handle_lifetime":"one source evaluation", "metadata_provider_call":"schema hash only; does not execute production"})
    }).collect();
    let recipes = output_recipes();
    json!({"schema":"synth.operation-contracts/v1", "count":operations.len(), "operations": operations,
        "fallback":"operation_specific means consult the codomain and implementation contract; no namespace-based export inference is permitted",
        "production_profiles":[{"id":"preview","resource_mib":16,"aggregate_mib":64,"package_mib":80,"logical_work_units":50_000_000_u64},{"id":"production16","resource_mib":128,"aggregate_mib":2048,"package_mib":2304,"logical_work_units":2_000_000_000_u64,"raster_max_dimension":2048,"precision":"RGBA16 UNORM with sRGB/linear PNG metadata"},{"id":"exhibit","resource_mib":512,"aggregate_mib":4096,"package_mib":4608,"logical_work_units":8_000_000_000_u64,"raster_max_dimension":4096,"precision":"RGBA16 UNORM / Q42EMF64 v4 with lossless Open Master Archive (KLOD0..KLOD3); 42 MiB Prolog Sentinel remains strictly enforced on .q42 reasoning hot-paths"},{"id":"png-sequence","operation":"hypermedia.chronicle.capture_deterministic_movie","frames":64,"raster_max_dimension":2048,"precision":"congruent RGBA8 or RGBA16 frames","timing":"exact rational manifest, optional sample-aligned PCM WAV"}],
        "resource_type":{"type":"encoded_resource", "export_binding":{"key":"output.ext","resource":"$encoded"}},
        "output_recipes": recipes,
        "recipes": recipes})
}
