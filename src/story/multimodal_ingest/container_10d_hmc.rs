// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::bundle::semantic_model::open_semantic_model;
use qualia_core_db::bundle::{BundleReader, BUNDLE_MAGIC};
use qualia_core_db::container_10d::{
    compute_whole_file_crc32c, decode_provenance_section, decode_symbolic_rdf_cbor_ld,
    parse_section_table, validate_provenance, Container10dHeader, HolographicPhaseHeader,
    SectionType, TypedFieldRecord, TypedPayloadResolver, FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE,
    FIELD_KIND_SYMBOLIC_RDF_CBOR_LD, HOLOGRAPHIC_PHASE_HEADER_SIZE, HOLOGRAPHIC_PHASE_TAG,
    MAGIC_10D, MANIFOLD_IDENTITY_V2_MAX_FIELDS,
};
use qualia_core_db::q42_volume::Q42_MAGIC;

use crate::story::ingest_and_audience::IngestedClaimRecord;

use super::q42_reader::extract_claims_from_q42_binary;
use super::types_and_claims::{
    build_claim_record, detect_sanctuary_flag, normalize_citation_iri, SourceModality,
};
use super::{DEFAULT_SPDX_LICENSE, DEFAULT_TRACK, QUDT_UNIT_METRE};

fn hex_lower(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn extract_claims_from_10d_bytes(
    bytes: &[u8],
    source_uri: &str,
    default_track: &str,
    default_license: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    let header = Container10dHeader::parse(bytes)
        .map_err(|e| format!("invalid .10d container header: {e}"))?;
    if header.header_crc32c != 0 {
        let actual = compute_whole_file_crc32c(bytes);
        if actual != header.header_crc32c {
            return Err(format!(
                ".10d whole-file CRC-32C mismatch: expected {:#010x}, got {actual:#010x}",
                header.header_crc32c
            ));
        }
    }
    let sections = parse_section_table(bytes, &header)
        .map_err(|e| format!("invalid .10d section table: {e}"))?;

    let default_cite = normalize_citation_iri(source_uri);
    let mut claims = Vec::new();
    let mut container_license = default_license.to_string();

    if let Some(prv_desc) = sections
        .iter()
        .find(|s| s.typ() == Some(SectionType::ProvenanceSidecar))
    {
        let start = prv_desc.byte_offset as usize;
        let end = start + prv_desc.byte_length as usize;
        let view = decode_provenance_section(&bytes[start..end])
            .map_err(|e| format!("decode .10d PRV1 provenance section failed: {e}"))?;
        validate_provenance(&view)
            .map_err(|e| format!("validate .10d PRV1 provenance failed: {e}"))?;
        container_license = view.licence().to_string();
        let next_idx = claims.len() + 1;
        let statement = format!(
            "10D Provenance (PRV1): media_type={}, licence={}, timestamp_epoch_s={}, source_digest={:#010x}, has_vc={}",
            view.source_media_type(),
            view.licence(),
            view.timestamp_epoch_s(),
            view.source_digest(),
            view.vc().is_some()
        );
        claims.push(build_claim_record(
            next_idx,
            None,
            statement,
            default_track,
            &container_license,
            default_cite.clone(),
            Some(next_idx),
            None,
            None,
            false,
        ));
    }

    if sections
        .iter()
        .any(|s| s.typ() == Some(SectionType::ManifoldIdentityV2))
    {
        let mut scratch = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
        let mut fields = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
        let resolver = TypedPayloadResolver::new(bytes, &[], &mut scratch, &mut fields)
            .map_err(|e| format!("decode .10d MID2 manifest failed: {e}"))?;
        if let Some(identity) = resolver.identity() {
            let next_idx = claims.len() + 1;
            let entity_hex = hex_lower(&identity.entity_id.0);
            let coords = identity.coordinates;
            let statement = format!(
                "10D ManifoldIdentityV2 (MID2): entity_id={entity_hex}, fields={}, coords_10d=[{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}]",
                resolver.fields().len(),
                coords[0], coords[1], coords[2], coords[3], coords[4],
                coords[5], coords[6], coords[7], coords[8], coords[9],
            );
            claims.push(build_claim_record(
                next_idx,
                None,
                statement,
                default_track,
                &container_license,
                default_cite.clone(),
                Some(next_idx),
                None,
                Some(QUDT_UNIT_METRE.to_string()),
                false,
            ));
        }

        for field_res in resolver.payloads_of_kind(FIELD_KIND_SYMBOLIC_RDF_CBOR_LD) {
            let payload_slice = field_res
                .map_err(|e| format!("10D CBLD field resolution failed: {e}"))?
                .bytes;
            let cbld = decode_symbolic_rdf_cbor_ld(payload_slice)
                .map_err(|e| format!("10D CBLD decode failed: {e}"))?;
            let next_idx = claims.len() + 1;
            let statement = format!(
                "10D Symbolic CBLD manifest: context={}, lexicon_terms={}, nquins={}, n3_rules={}, shacl_shapes={}",
                cbld.context_iri,
                cbld.lexicon.len(),
                cbld.nquins.len(),
                cbld.n3_logic_rules_utf8.len(),
                cbld.shacl_shape_iris_utf8.len(),
            );
            let tainted = detect_sanctuary_flag(&cbld.context_iri)
                || cbld.lexicon.iter().any(|t| detect_sanctuary_flag(&t.iri_utf8));
            claims.push(build_claim_record(
                next_idx,
                None,
                statement,
                default_track,
                &container_license,
                cbld.context_iri,
                Some(next_idx),
                None,
                None,
                tainted,
            ));
        }

        for holo_res in resolver.payloads_of_kind(FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE) {
            let holo_bytes = holo_res
                .map_err(|e| format!("10D HOLO field resolution failed: {e}"))?
                .bytes;
            if holo_bytes.len() >= HOLOGRAPHIC_PHASE_HEADER_SIZE
                && holo_bytes[0..4] == HOLOGRAPHIC_PHASE_TAG
            {
                // SAFETY: `HolographicPhaseHeader` is `#[repr(C)]` POD and `holo_bytes.len() >= HOLOGRAPHIC_PHASE_HEADER_SIZE` is verified above.
                let holo: HolographicPhaseHeader = unsafe {
                    std::ptr::read_unaligned(holo_bytes.as_ptr().cast::<HolographicPhaseHeader>())
                };
                let next_idx = claims.len() + 1;
                let statement = format!(
                    "10D Holographic Phase-Space (HOLO 0x0306): segments={}, wavefields={}, raymarch_steps={}, aabb_min=[{:.3},{:.3},{:.3}] m, aabb_max=[{:.3},{:.3},{:.3}] m",
                    holo.holo_segment_count,
                    holo.wavefield_count,
                    holo.max_raymarch_steps,
                    holo.proxy_aabb_min[0],
                    holo.proxy_aabb_min[1],
                    holo.proxy_aabb_min[2],
                    holo.proxy_aabb_max[0],
                    holo.proxy_aabb_max[1],
                    holo.proxy_aabb_max[2],
                );
                claims.push(build_claim_record(
                    next_idx,
                    None,
                    statement,
                    default_track,
                    &container_license,
                    default_cite.clone(),
                    Some(next_idx),
                    None,
                    Some(QUDT_UNIT_METRE.to_string()),
                    false,
                ));
            }
        }
    }

    if claims.is_empty() {
        let section_names: Vec<String> = sections
            .iter()
            .map(|s| format!("{:?}", s.typ()))
            .collect();
        claims.push(build_claim_record(
            1,
            None,
            format!(
                "10D Container v{}: {} sections ({})",
                header.version,
                sections.len(),
                section_names.join(", ")
            ),
            default_track,
            &container_license,
            default_cite,
            Some(1),
            None,
            None,
            false,
        ));
    }

    Ok(claims)
}

fn extract_claims_from_hmc_bytes(
    bytes: &[u8],
    source_uri: &str,
    default_track: &str,
    default_license: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    let reader = BundleReader::parse(bytes)
        .map_err(|e| format!("QBDL .hmc BundleReader parse failed: {e:?}"))?;
    let default_cite = normalize_citation_iri(source_uri);
    let mut claims = Vec::new();

    for entry in reader.entries() {
        if !reader.verify_entry(&entry.key) {
            return Err(format!(
                "QBDL .hmc entry `{}` failed SHA-256 integrity verification",
                entry.key
            ));
        }
    }

    if let Ok(sm_reader) = open_semantic_model(&reader) {
        let next_idx = claims.len() + 1;
        let statement = format!(
            "QBDL SemanticModel (.q42): version={}, superblocks={}, byte_len={}",
            sm_reader.version(),
            sm_reader.block_count(),
            sm_reader.byte_len()
        );
        claims.push(build_claim_record(
            next_idx,
            None,
            statement,
            default_track,
            default_license,
            default_cite.clone(),
            Some(next_idx),
            None,
            None,
            false,
        ));
    }

    if let Ok(Some(family)) = reader.get_family_manifest() {
        let next_idx = claims.len() + 1;
        let statement = format!(
            "QBDL TwinFamilyManifest: family_id={}, common_name={}, classification={}, variants={}",
            family.family_id,
            family.common_name,
            family.classification,
            family.variants.len()
        );
        claims.push(build_claim_record(
            next_idx,
            None,
            statement,
            default_track,
            default_license,
            default_cite.clone(),
            Some(next_idx),
            None,
            None,
            false,
        ));
    }

    if let Ok(Some(species)) = reader.get_species_meta() {
        let next_idx = claims.len() + 1;
        let statement = format!("QBDL HolisticSpeciesMeta: {species:?}");
        claims.push(build_claim_record(
            next_idx,
            None,
            statement,
            default_track,
            default_license,
            default_cite.clone(),
            Some(next_idx),
            None,
            None,
            false,
        ));
    }

    for entry in reader.entries() {
        let payload = reader
            .get(&entry.key)
            .ok_or_else(|| format!("QBDL entry `{}` out of bounds", entry.key))?;
        let sha_hex = hex_lower(&entry.sha256);
        let entry_uri = format!("urn:qualia:hmc:entry:{}", entry.key);
        let next_idx = claims.len() + 1;
        claims.push(build_claim_record(
            next_idx,
            None,
            format!(
                "QBDL Entry `{}`: kind={}, length={} bytes, sha256={sha_hex}",
                entry.key, entry.kind, entry.length
            ),
            default_track,
            default_license,
            default_cite.clone(),
            Some(next_idx),
            None,
            None,
            false,
        ));

        if payload.starts_with(&MAGIC_10D) {
            let sub =
                extract_claims_from_10d_bytes(payload, &entry_uri, default_track, default_license)?;
            for mut c in sub {
                let reidx = claims.len() + 1;
                c.id = format!("Claim_{reidx:03}");
                c.mandatory_core_causal = false;
                claims.push(c);
            }
        } else if payload.starts_with(&Q42_MAGIC) {
            let sub = extract_claims_from_q42_binary(
                payload,
                &entry_uri,
                default_track,
                default_license,
            )?;
            for mut c in sub {
                let reidx = claims.len() + 1;
                c.id = format!("Claim_{reidx:03}");
                c.mandatory_core_causal = false;
                claims.push(c);
            }
        }
    }

    if claims.is_empty() {
        return Err(
            "QBDL .hmc bundle contained zero extractable manifest/provenance claims".to_string(),
        );
    }
    Ok(claims)
}

pub(super) fn extract_10d_or_hmc_internal(
    bytes: &[u8],
    source_uri: &str,
    default_track: &str,
    default_license: &str,
) -> Result<(Vec<IngestedClaimRecord>, SourceModality), String> {
    if bytes.starts_with(&BUNDLE_MAGIC) {
        let claims =
            extract_claims_from_hmc_bytes(bytes, source_uri, default_track, default_license)?;
        Ok((claims, SourceModality::HmcBundle))
    } else if bytes.starts_with(&MAGIC_10D) {
        let claims =
            extract_claims_from_10d_bytes(bytes, source_uri, default_track, default_license)?;
        Ok((claims, SourceModality::TenDContainer))
    } else {
        Err(
            "container bytes match neither `QBDL` (.hmc) nor `10d\\0` (.10d) binary magic"
                .to_string(),
        )
    }
}

/// Read `.10d` containers or `QBDL` `.hmc` bundles via `qualia_core_db::bundle::BundleReader`
/// and `qualia_core_db::container_10d`, extracting verified provenance and manifest claims.
pub fn extract_claims_from_10d_or_hmc(
    bytes: &[u8],
    source_uri: &str,
) -> Result<Vec<IngestedClaimRecord>, String> {
    let (claims, _) =
        extract_10d_or_hmc_internal(bytes, source_uri, DEFAULT_TRACK, DEFAULT_SPDX_LICENSE)?;
    Ok(claims)
}
