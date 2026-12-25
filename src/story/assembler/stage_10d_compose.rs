// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::bundle::semantic_model::hmc_entry_key_iri;
use qualia_core_db::container_10d::{
    encode_archetype_ref_record, encode_container, encode_instance_batch,
    encode_instance_overrides, encode_manifold_identity_v2, encode_symbolic_rdf_cbor_ld,
    instance_batch_encoded_len, instance_override_encoded_len, manifold_identity_v2_encoded_len,
    parse_section_table, seal_whole_file_crc32c, AlignmentTier, ArchetypeDigestAlg,
    ArchetypeRefRecord, ArchetypeTargetKind, Container10dHeader, InstanceBatchRecord,
    MultilingualLexicalTerm, ProvenanceSidecar, SectionInput, SectionTableError, SectionType,
    SymbolicRdfCborLdPayload, TypedFieldRecord, TypedPayloadResolver, ARCHETYPE_REF_RECORD_SIZE,
    FIELD_KIND_ARCHETYPE_REF, FIELD_KIND_INSTANCE_BATCH, FIELD_KIND_INSTANCE_OVERRIDES,
    FIELD_KIND_SYMBOLIC_RDF_CBOR_LD, MANIFOLD_IDENTITY_V2_MAX_FIELDS, OVERRIDE_FLAG_COORDS_10D,
};
use qualia_core_db::q_hash;
use qualia_core_db::render::assets::Mesh;
use qualia_core_db::render::compile_10d::{
    compile_mesh_to_10d_with_provenance, upgrade_legacy_10d_to_holographic_v2,
};
use qualia_core_db::render::skeletal::Motor;
use std::collections::HashSet;

use super::stage_10d_loader::LoadedStage10d;

const ASSEMBLY_CONTEXT_IRI: &str = "https://qualiadb.org/contexts/10d-assembly-v1";
const SPATIAL_ASSET_CLASS_IRI: &str = "https://qualiadb.org/ontology/hmc#SpatialAsset";

pub(super) fn compose_multi_stage_10d_assembly(
    project_iri: &str,
    leaves: &[&LoadedStage10d],
    translations: &[[f64; 3]],
) -> Result<Vec<u8>, String> {
    let mut cmin = [f32::INFINITY; 3];
    let mut cmax = [f32::NEG_INFINITY; 3];
    for (leaf, tr) in leaves.iter().zip(translations.iter()) {
        for axis in 0..3 {
            let t = tr[axis] as f32;
            cmin[axis] = cmin[axis].min(leaf.bounds_min[axis] + t);
            cmax[axis] = cmax[axis].max(leaf.bounds_max[axis] + t);
        }
    }
    for axis in 0..3 {
        if !cmin[axis].is_finite() || !cmax[axis].is_finite() {
            cmin[axis] = -1.0;
            cmax[axis] = 1.0;
        }
        if (cmax[axis] - cmin[axis]).abs() < 1.0e-3 {
            cmin[axis] -= 0.5;
            cmax[axis] += 0.5;
        }
    }

    let [x0, y0, z0] = cmin;
    let [x1, y1, z1] = cmax;
    let proxy_mesh = Mesh {
        positions: vec![
            [x0, y0, z0],
            [x1, y0, z0],
            [x1, y1, z0],
            [x0, y1, z0],
            [x0, y0, z1],
            [x1, y0, z1],
            [x1, y1, z1],
            [x0, y1, z1],
        ],
        triangles: vec![
            [0, 3, 2],
            [0, 2, 1],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [3, 7, 6],
            [3, 6, 2],
            [0, 4, 7],
            [0, 7, 3],
            [1, 2, 6],
            [1, 6, 5],
        ],
        min: cmin,
        max: cmax,
    };
    let assembly_iri = format!("{project_iri}:stage");
    let prov = ProvenanceSidecar::new(
        format!("{{\"assembly_iri\":\"{assembly_iri}\",\"leaf_count\":{}}}", leaves.len())
            .into_bytes(),
        "application/vnd.qualia.story-stage-assembly+json",
        "CC-BY-NC-ND-4.0",
    );
    let raw_10d = compile_mesh_to_10d_with_provenance(&proxy_mesh, Some(&prov))
        .map_err(|e| format!("compile stage assembly proxy .10d failed: {e}"))?;
    let holo_10d = upgrade_legacy_10d_to_holographic_v2(&raw_10d, &assembly_iri, 0x55, [0.0; 10])
        .map_err(|e| format!("upgrade stage assembly .10d to Holographic v2 failed: {e}"))?;

    let header = Container10dHeader::parse(&holo_10d)
        .map_err(|e| format!("assembly header parse failed: {e}"))?;
    let mut scratch = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
    let mut records = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
    let source = TypedPayloadResolver::new(&holo_10d, &[], &mut scratch, &mut records)
        .map_err(|e| format!("assembly resolver failed: {e}"))?;
    let mut sidecar = source
        .section_payload(SectionType::FieldSidecar)
        .ok_or_else(|| "assembly missing FieldSidecar".to_string())?
        .to_vec();
    let mut fields = source.fields().to_vec();
    let mut next_id = fields.iter().map(|f| f.field_id).max().map_or(1, |id| id + 1);
    let mut identity = *source
        .identity()
        .ok_or_else(|| "assembly missing MID2 identity".to_string())?;
    identity.profile_id = 2;

    let mut lexicon = Vec::with_capacity(1 + leaves.len() * 2);
    let mut seen_hashes = HashSet::new();
    let mut push_term = |iri: &str| {
        let h = q_hash(iri);
        if seen_hashes.insert(h) {
            lexicon.push(MultilingualLexicalTerm {
                term_hash: h,
                iri_utf8: iri.to_string(),
                lang_bcp47: None,
                label_utf8: String::new(),
            });
        }
    };
    push_term(SPATIAL_ASSET_CLASS_IRI);

    let mut inst_records = Vec::with_capacity(leaves.len());
    for (slot, (leaf, tr)) in leaves.iter().zip(translations.iter()).enumerate() {
        let leaf_key_iri = hmc_entry_key_iri(&leaf.bundle_key);
        let leaf_inst_iri = format!("{assembly_iri}:instance:{slot}");
        push_term(&leaf_key_iri);
        push_term(&leaf_inst_iri);

        let aref = ArchetypeRefRecord::new(
            ArchetypeDigestAlg::Sha256,
            ArchetypeTargetKind::HmcBundleEntry,
            OVERRIDE_FLAG_COORDS_10D,
            leaf.sha256,
            leaf.entity_id,
            q_hash(SPATIAL_ASSET_CLASS_IRI),
            q_hash(&leaf_key_iri),
        );
        let mut aref_bytes = [0u8; ARCHETYPE_REF_RECORD_SIZE];
        encode_archetype_ref_record(&aref, &mut aref_bytes)
            .map_err(|e| format!("encode AREF slot {slot} failed: {e:?}"))?;
        let aref_off = sidecar.len() as u64;
        sidecar.extend_from_slice(&aref_bytes);
        fields.push(TypedFieldRecord {
            field_id: next_id,
            kind: FIELD_KIND_ARCHETYPE_REF,
            payload_section_id: SectionType::FieldSidecar as u32,
            payload_offset: aref_off,
            payload_length: aref_bytes.len() as u64,
            ..TypedFieldRecord::default()
        });
        next_id += 1;

        let motor = Motor::from_translation(tr[0], tr[1], tr[2]);
        let pga = [
            motor.r_w,
            motor.r_x,
            motor.r_y,
            motor.r_z,
            -motor.d_x,
            -motor.d_y,
            -motor.d_z,
            motor.d_w,
        ]
        .map(|v| v as f32);
        let iovr_len = instance_override_encoded_len(0)
            .ok_or_else(|| "IOVR length overflow".to_string())?;
        let mut iovr_bytes = vec![0u8; iovr_len];
        encode_instance_overrides(1.0, 1.0, pga, &[], &mut iovr_bytes)
            .map_err(|e| format!("encode IOVR slot {slot} failed: {e:?}"))?;
        let iovr_off = sidecar.len() as u64;
        sidecar.extend_from_slice(&iovr_bytes);
        fields.push(TypedFieldRecord {
            field_id: next_id,
            kind: FIELD_KIND_INSTANCE_OVERRIDES,
            payload_section_id: SectionType::FieldSidecar as u32,
            payload_offset: iovr_off,
            payload_length: iovr_bytes.len() as u64,
            ..TypedFieldRecord::default()
        });
        next_id += 1;

        let mut rec = InstanceBatchRecord::default();
        rec.entity_id_hash = q_hash(&leaf_inst_iri);
        rec.proc_seed = (slot as u64) + 1;
        rec.seal_crc32c();
        inst_records.push(rec);
    }

    let inst_len = instance_batch_encoded_len(inst_records.len())
        .ok_or_else(|| "INST batch length overflow".to_string())?;
    let mut inst_bytes = vec![0u8; inst_len];
    encode_instance_batch(&inst_records, &mut inst_bytes)
        .map_err(|e| format!("encode INST batch failed: {e:?}"))?;
    let inst_off = sidecar.len() as u64;
    sidecar.extend_from_slice(&inst_bytes);
    fields.push(TypedFieldRecord {
        field_id: next_id,
        kind: FIELD_KIND_INSTANCE_BATCH,
        payload_section_id: SectionType::FieldSidecar as u32,
        payload_offset: inst_off,
        payload_length: inst_bytes.len() as u64,
        ..TypedFieldRecord::default()
    });
    next_id += 1;

    let asm_cbld = SymbolicRdfCborLdPayload {
        context_iri: ASSEMBLY_CONTEXT_IRI.to_string(),
        lexicon,
        nquins: Vec::new(),
        n3_logic_rules_utf8: Vec::new(),
        shacl_shape_iris_utf8: Vec::new(),
    };
    let asm_cbld_bytes = encode_symbolic_rdf_cbor_ld(&asm_cbld)
        .map_err(|e| format!("encode assembly CBLD failed: {e:?}"))?;
    let cbld_off = sidecar.len() as u64;
    sidecar.extend_from_slice(&asm_cbld_bytes);
    fields.push(TypedFieldRecord {
        field_id: next_id,
        kind: FIELD_KIND_SYMBOLIC_RDF_CBOR_LD,
        payload_section_id: SectionType::FieldSidecar as u32,
        payload_offset: cbld_off,
        payload_length: asm_cbld_bytes.len() as u64,
        ..TypedFieldRecord::default()
    });

    let mid2_len = manifold_identity_v2_encoded_len(fields.len())
        .map_err(|e| format!("MID2 length error: {e:?}"))?;
    let mut mid2 = vec![0u8; mid2_len];
    let mid2_written = encode_manifold_identity_v2(&identity, &fields, &mut mid2)
        .map_err(|e| format!("MID2 encode error: {e:?}"))?;
    mid2.truncate(mid2_written);

    let mut sections = Vec::new();
    let descs = parse_section_table(&holo_10d, &header)
        .map_err(|e| format!("assembly section table failed: {e:?}"))?;
    for desc in descs {
        let kind = desc
            .typ()
            .ok_or_else(|| "assembly unknown section type".to_string())?;
        if matches!(kind, SectionType::ManifoldIdentityV2 | SectionType::FieldSidecar) {
            continue;
        }
        let payload = source
            .section_payload(kind)
            .ok_or_else(|| format!("assembly missing section {kind:?}"))?;
        let tier = AlignmentTier::from_u8(desc.alignment_tier).unwrap_or(AlignmentTier::Word);
        sections.push(SectionInput {
            section_type: kind,
            alignment_tier: tier,
            stride: desc.stride,
            element_count: desc.element_count,
            payload,
        });
    }
    sections.push(SectionInput {
        section_type: SectionType::FieldSidecar,
        alignment_tier: AlignmentTier::Page,
        stride: 0,
        element_count: 0,
        payload: &sidecar,
    });
    sections.push(SectionInput {
        section_type: SectionType::ManifoldIdentityV2,
        alignment_tier: AlignmentTier::Page,
        stride: 0,
        element_count: 0,
        payload: &mid2,
    });

    let needed = match encode_container(&header, &sections, &mut []) {
        Err(SectionTableError::OutputBufferTooSmall { needed, .. }) => needed,
        Ok(n) => n,
        Err(e) => return Err(format!("assembly container sizing failed: {e:?}")),
    };
    let mut out = vec![0u8; needed];
    let written = encode_container(&header, &sections, &mut out)
        .map_err(|e| format!("assembly container encode failed: {e:?}"))?;
    out.truncate(written);
    seal_whole_file_crc32c(&mut out);
    Ok(out)
}
