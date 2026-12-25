// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use crate::production::{valid_key, AssetValue, ProductionContext, Resource};
use std::collections::BTreeMap;

use super::string;

fn find_handle_textures(handle: &AssetValue) -> Option<&AssetValue> {
    let AssetValue::Record(rec) = handle else {
        return None;
    };
    if let Some(textures) = rec.get("textures") {
        return Some(textures);
    }
    for nested_key in ["container_10d", "asset", "assembly"] {
        if let Some(nested) = rec.get(nested_key) {
            if let Some(textures) = find_handle_textures(nested) {
                return Some(textures);
            }
        }
    }
    None
}

/// Texture bytes remain original encoded payloads keyed by the MAT1/MAT4 SHA-256 digest.
/// A shared digest is admitted once; conflicting metadata never silently wins.
pub(in crate::production) fn texture_dependencies(
    handle: &AssetValue,
    context: &ProductionContext<'_>,
    dependencies: &mut BTreeMap<String, Resource>,
) -> Result<(), String> {
    let Some(textures) = find_handle_textures(handle) else {
        return Ok(());
    };
    let AssetValue::List(textures) = textures else {
        return Err("Texture dependencies must be a list".into());
    };
    if textures.len() > context.limits.resources {
        return Err("Texture dependency count exceeds budget".into());
    }
    for texture in textures {
        let AssetValue::Record(texture) = texture else {
            return Err("Texture dependency must be a record".into());
        };
        let digest = string(texture, "digest")?;
        let mime_type = string(texture, "mime_type")?;
        let expected_kind = match mime_type {
            "image/png" => "png",
            "image/jpeg" => "jpeg",
            "image/ktx2" => "ktx2",
            "image/webp" => "webp",
            _ => return Err("Unsupported texture dependency MIME type".into()),
        };
        let resource =
            context.generated_resource(texture.get("resource").ok_or("Missing texture resource")?)?;
        if resource.kind != expected_kind || crate::production::digest(&resource.bytes) != digest {
            return Err("Texture dependency digest or encoded kind mismatch".into());
        }
        let key = format!("textures/sha256/{digest}");
        if let Some(existing) = dependencies.get(&key) {
            if existing.kind != mime_type || existing.bytes != resource.bytes {
                return Err("Conflicting metadata or bytes for shared texture digest".into());
            }
            continue;
        }
        let retained_bytes: usize = dependencies.values().map(|r| r.bytes.len()).sum();
        if dependencies.len() >= context.limits.resources
            || retained_bytes.saturating_add(resource.bytes.len())
                > context.limits.total_resource_bytes
        {
            return Err("Texture dependency bytes exceed budget".into());
        }
        dependencies.insert(
            key.clone(),
            Resource {
                key,
                kind: mime_type.into(),
                bytes: resource.bytes.clone(),
            },
        );
    }
    Ok(())
}

pub(in crate::production) fn extract_10d_mat4_texture_digests(
    bytes: &[u8],
) -> Result<Vec<[u8; 32]>, String> {
    use qualia_core_db::container_10d::{
        decode_material_section_into, material_section_counts, mesh_section::parse_mesh_header,
        parse_section_table, Container10dHeader, MaterialRecord, SectionType, SubmeshRange,
    };
    let header = match Container10dHeader::parse(bytes) {
        Ok(h) => h,
        Err(_) => return Ok(Vec::new()),
    };
    let descriptors =
        parse_section_table(bytes, &header).map_err(|e| format!("10d section table: {e}"))?;
    let Some(mat_desc) = descriptors
        .iter()
        .find(|d| d.typ() == Some(SectionType::Materials))
    else {
        return Ok(Vec::new());
    };
    let Some(mesh_desc) = descriptors
        .iter()
        .find(|d| d.typ() == Some(SectionType::QuantizedMesh))
    else {
        return Err("10d MAT4 section present without QuantizedMesh section".into());
    };
    let m_start = mesh_desc.byte_offset as usize;
    let m_end = m_start
        .checked_add(mesh_desc.byte_length as usize)
        .filter(|&e| e <= bytes.len())
        .ok_or("10d QuantizedMesh section out of bounds")?;
    let (mesh_hdr, _) =
        parse_mesh_header(&bytes[m_start..m_end]).map_err(|e| format!("10d mesh header: {e:?}"))?;
    let index_count = mesh_hdr
        .triangle_count
        .checked_mul(3)
        .ok_or("10d index count overflow")?;
    let start = mat_desc.byte_offset as usize;
    let end = start
        .checked_add(mat_desc.byte_length as usize)
        .filter(|&e| e <= bytes.len())
        .ok_or("10d MAT4 section out of bounds")?;
    let slice = &bytes[start..end];
    let (mat_count, range_count) =
        material_section_counts(slice).map_err(|e| format!("10d MAT4 counts: {e:?}"))?;
    if mat_count == 0 {
        return Ok(Vec::new());
    }
    let mut materials = vec![MaterialRecord::legacy_default(); mat_count];
    let mut ranges = vec![
        SubmeshRange {
            first_index: 0,
            index_count: 0,
            material_id: 0,
            semantic_id: 0,
        };
        range_count
    ];
    decode_material_section_into(slice, index_count, &mut materials, &mut ranges)
        .map_err(|e| format!("10d MAT4 decode: {e:?}"))?;
    let mut digests = std::collections::BTreeSet::new();
    for m in &materials {
        for hash in [
            m.base_color_texture,
            m.normal_texture,
            m.metallic_roughness_texture,
            m.occlusion_texture,
            m.emissive_texture,
            m.stylized_ramp_texture,
        ] {
            if hash != [0u8; 32] {
                digests.insert(hash);
            }
        }
    }
    Ok(digests.into_iter().collect())
}

/// Fail-closed check ensuring every non-zero MAT4 texture SHA-256 digest in any produced `.10d`
/// has a matching verified `textures/sha256/<digest>` resource in the output set.
pub(in crate::production) fn verify_10d_material_texture_integrity(
    outputs: &[Resource],
) -> Result<(), String> {
    for output in outputs.iter().filter(|r| r.kind == "10d") {
        let digests = extract_10d_mat4_texture_digests(&output.bytes)?;
        for digest in digests {
            let expected_key = qualia_core_db::render::asset_package::texture_hmc_key(&digest);
            let digest_hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
            let Some(tex_res) = outputs.iter().find(|r| r.key == expected_key) else {
                return Err(format!(
                    "HMC texture integrity violation: '{}' references MAT4 texture digest {} but '{}' is missing from outputs",
                    output.key, digest_hex, expected_key
                ));
            };
            if !tex_res.kind.starts_with("image/")
                || crate::production::digest(&tex_res.bytes) != digest_hex
            {
                return Err(format!(
                    "HMC texture integrity violation: '{}' has mismatched MIME type or SHA-256 payload for '{}'",
                    expected_key, output.key
                ));
            }
        }
    }
    Ok(())
}

/// Explicit leaf resources of an encoded delivery manifest (for example a PNG sequence).
pub(in crate::production) fn encoded_dependencies(
    handle: &AssetValue,
    context: &ProductionContext<'_>,
    dependencies: &mut BTreeMap<String, Resource>,
) -> Result<(), String> {
    let AssetValue::Record(handle) = handle else {
        return Ok(());
    };
    let Some(items) = handle.get("dependencies") else {
        return Ok(());
    };
    let AssetValue::List(items) = items else {
        return Err("Encoded dependencies must be a list".into());
    };
    if items.len() > context.limits.resources {
        return Err("Encoded dependency count exceeds budget".into());
    }
    for item in items {
        let AssetValue::Record(item) = item else {
            return Err("Encoded dependency must be a record".into());
        };
        let key = string(item, "key")?;
        valid_key(key)?;
        let handle = item.get("resource").ok_or("Missing encoded dependency resource")?;
        if matches!(handle, AssetValue::Record(r) if r.contains_key("dependencies")) {
            return Err("Nested manifest dependencies require explicit flattening".into());
        }
        let resource = context.generated_resource(handle)?;
        if let Some(existing) = dependencies.get(key) {
            if existing.kind != resource.kind || existing.bytes != resource.bytes {
                return Err("Conflicting encoded dependency".into());
            }
            continue;
        }
        let bytes: usize = dependencies.values().map(|r| r.bytes.len()).sum();
        if dependencies.len() >= context.limits.resources
            || bytes.saturating_add(resource.bytes.len()) > context.limits.total_resource_bytes
        {
            return Err("Encoded dependencies exceed budget".into());
        }
        dependencies.insert(
            key.into(),
            Resource {
                key: key.into(),
                kind: resource.kind.clone(),
                bytes: resource.bytes.clone(),
            },
        );
    }
    Ok(())
}
