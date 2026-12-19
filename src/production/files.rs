use super::*;
use std::collections::BTreeMap;

/// General file production from VibeScript. Each file declares exactly one of
/// UTF-8 `text`, integer `bytes`, or an `input` resource key to retain intact.
/// This producer does not claim to validate arbitrary native media formats.
pub struct FilesProducer;
impl AssetProducer for FilesProducer {
    fn id(&self) -> &str {
        "files"
    }
    fn version(&self) -> &str {
        "2"
    }
    fn produce(
        &self,
        asset: &AssetValue,
        context: &ProductionContext<'_>,
    ) -> Result<Vec<Resource>, String> {
        produce_files(asset, context, true)
    }
}

/// Historical files/v1 interpretation, retained only for strict package reopening.
pub(super) struct LegacyFilesProducer;
impl AssetProducer for LegacyFilesProducer {
    fn id(&self) -> &str { "files" }
    fn version(&self) -> &str { "1" }
    fn produce(&self, asset: &AssetValue, context: &ProductionContext<'_>) -> Result<Vec<Resource>, String> {
        produce_files(asset, context, false)
    }
}

fn produce_files(asset: &AssetValue, context: &ProductionContext<'_>, collect_dependencies: bool) -> Result<Vec<Resource>, String> {
        let AssetValue::Record(asset) = asset else {
            return Err("asset must be a record".into());
        };
        if asset.len() != 1 {
            return Err("files asset accepts only the files field".into());
        }
        let Some(AssetValue::List(files)) = asset.get("files") else {
            return Err("asset.files must be a list".into());
        };
        if files.len() > context.limits.resources {
            return Err("Too many output files".into());
        }
        let mut outputs = Vec::new();
        let mut dependencies = BTreeMap::new();
        let mut total = 0usize;
        for file in files {
            context.check_cancelled()?;
            let AssetValue::Record(fields) = file else {
                return Err("Each file must be a record".into());
            };
            if let Some(handle) = fields.get("resource") {
                if fields.len() != 2 {
                    return Err("Generated file requires exactly key and resource".into());
                }
                let key = string(fields, "key")?;
                valid_key(key)?;
                let resource = context.generated_resource(handle)?;
                total = total
                    .checked_add(resource.bytes.len())
                    .ok_or("Output size overflow")?;
                if resource.bytes.len() > context.limits.resource_bytes
                    || total > context.limits.total_resource_bytes
                {
                    return Err("Output bytes exceed limit".into());
                }
                outputs.push(Resource {
                    key: key.into(),
                    kind: resource.kind.clone(),
                    bytes: resource.bytes.clone(),
                });
                if collect_dependencies { texture_dependencies(handle, context, &mut dependencies)?; }
                if collect_dependencies { encoded_dependencies(handle, context, &mut dependencies)?; }
                continue;
            }
            if fields.len() != 3 {
                return Err(
                    "Each file requires key, kind and exactly one of text/bytes/input".into(),
                );
            }
            let key = string(fields, "key")?;
            let kind = string(fields, "kind")?;
            valid_key(key)?;
            valid_label(kind)?;
            let content = match (fields.get("text"), fields.get("bytes"), fields.get("input")) {
                (Some(AssetValue::String(text)), None, None) => Content::Text(text),
                (None, Some(AssetValue::List(bytes)), None) => Content::Bytes(bytes),
                (None, None, Some(AssetValue::String(key))) => {
                    let input = context
                        .inputs
                        .iter()
                        .find(|r| &r.key == key)
                        .ok_or_else(|| format!("Missing input: {key}"))?;
                    if input.kind != kind {
                        return Err("Retained input kind must be preserved".into());
                    }
                    Content::Input(&input.bytes)
                }
                _ => return Err("File content must be text, byte list, or an input key".into()),
            };
            let len = match &content {
                Content::Text(v) => v.len(),
                Content::Bytes(v) => v.len(),
                Content::Input(v) => v.len(),
            };
            total = total.checked_add(len).ok_or("Output size overflow")?;
            if len > context.limits.resource_bytes || total > context.limits.total_resource_bytes {
                return Err("Output bytes exceed limit".into());
            }
            let bytes = match content {
                Content::Text(v) => v.as_bytes().to_vec(),
                Content::Input(v) => v.to_vec(),
                Content::Bytes(values) => values
                    .iter()
                    .map(|value| match value {
                        AssetValue::I64(n) => {
                            u8::try_from(*n).map_err(|_| "Byte outside 0..255".to_owned())
                        }
                        AssetValue::U64(n) => {
                            u8::try_from(*n).map_err(|_| "Byte outside 0..255".to_owned())
                        }
                        _ => Err("Bytes require integers in 0..255".into()),
                    })
                    .collect::<Result<Vec<_>, _>>()?,
            };
            outputs.push(Resource {
                key: key.to_owned(),
                kind: kind.to_owned(),
                bytes,
            });
        }
        for (key, dependency) in dependencies {
            if let Some(existing) = outputs.iter().find(|r| r.key.eq_ignore_ascii_case(&key)) {
                if existing.kind != dependency.kind || existing.bytes != dependency.bytes {
                    return Err("Texture dependency conflicts with an explicit output".into());
                }
                continue;
            }
            total = total.checked_add(dependency.bytes.len()).ok_or("Output size overflow")?;
            if outputs.len() >= context.limits.resources || total > context.limits.total_resource_bytes {
                return Err("Texture dependencies exceed output budget".into());
            }
            outputs.push(dependency);
        }
        if collect_dependencies {
            verify_10d_material_texture_integrity(&outputs)?;
        }
        Ok(outputs)
}

enum Content<'a> {
    Text(&'a str),
    Bytes(&'a [AssetValue]),
    Input(&'a [u8]),
}
fn string<'a>(fields: &'a BTreeMap<String, AssetValue>, key: &str) -> Result<&'a str, String> {
    match fields.get(key) {
        Some(AssetValue::String(v)) => Ok(v),
        _ => Err(format!("File {key} must be a string")),
    }
}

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
fn texture_dependencies(
    handle: &AssetValue,
    context: &ProductionContext<'_>,
    dependencies: &mut BTreeMap<String, Resource>,
) -> Result<(), String> {
    let Some(textures) = find_handle_textures(handle) else { return Ok(()); };
    let AssetValue::List(textures) = textures else { return Err("Texture dependencies must be a list".into()); };
    if textures.len() > context.limits.resources { return Err("Texture dependency count exceeds budget".into()); }
    for texture in textures {
        let AssetValue::Record(texture) = texture else { return Err("Texture dependency must be a record".into()); };
        let digest = string(texture, "digest")?;
        let mime_type = string(texture, "mime_type")?;
        let expected_kind = match mime_type {
            "image/png" => "png", "image/jpeg" => "jpeg", "image/ktx2" => "ktx2", "image/webp" => "webp",
            _ => return Err("Unsupported texture dependency MIME type".into()),
        };
        let resource = context.generated_resource(texture.get("resource").ok_or("Missing texture resource")?)?;
        if resource.kind != expected_kind || super::digest(&resource.bytes) != digest {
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
        if dependencies.len() >= context.limits.resources || retained_bytes.saturating_add(resource.bytes.len()) > context.limits.total_resource_bytes {
            return Err("Texture dependency bytes exceed budget".into());
        }
        dependencies.insert(key.clone(), Resource { key, kind: mime_type.into(), bytes: resource.bytes.clone() });
    }
    Ok(())
}

pub(super) fn extract_10d_mat4_texture_digests(bytes: &[u8]) -> Result<Vec<[u8; 32]>, String> {
    use qualia_core_db::container_10d::{
        decode_material_section_into, material_section_counts, mesh_section::parse_mesh_header,
        parse_section_table, Container10dHeader, MaterialRecord, SectionType, SubmeshRange,
    };
    let header = match Container10dHeader::parse(bytes) {
        Ok(h) => h,
        Err(_) => return Ok(Vec::new()),
    };
    let descriptors = parse_section_table(bytes, &header)
        .map_err(|e| format!("10d section table: {e}"))?;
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
    let (mesh_hdr, _) = parse_mesh_header(&bytes[m_start..m_end])
        .map_err(|e| format!("10d mesh header: {e:?}"))?;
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
pub(super) fn verify_10d_material_texture_integrity(outputs: &[Resource]) -> Result<(), String> {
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
            if !tex_res.kind.starts_with("image/") || super::digest(&tex_res.bytes) != digest_hex {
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
fn encoded_dependencies(handle:&AssetValue,context:&ProductionContext<'_>,dependencies:&mut BTreeMap<String,Resource>)->Result<(),String> {
    let AssetValue::Record(handle)=handle else{return Ok(());};
    let Some(items)=handle.get("dependencies") else{return Ok(());};
    let AssetValue::List(items)=items else{return Err("Encoded dependencies must be a list".into());};
    if items.len()>context.limits.resources{return Err("Encoded dependency count exceeds budget".into());}
    for item in items {
        let AssetValue::Record(item)=item else{return Err("Encoded dependency must be a record".into());};
        let key=string(item,"key")?;valid_key(key)?;
        let handle=item.get("resource").ok_or("Missing encoded dependency resource")?;
        if matches!(handle,AssetValue::Record(r) if r.contains_key("dependencies")){return Err("Nested manifest dependencies require explicit flattening".into());}
        let resource=context.generated_resource(handle)?;
        if let Some(existing)=dependencies.get(key) {
            if existing.kind!=resource.kind||existing.bytes!=resource.bytes{return Err("Conflicting encoded dependency".into());}
            continue;
        }
        let bytes:usize=dependencies.values().map(|r|r.bytes.len()).sum();
        if dependencies.len()>=context.limits.resources||bytes.saturating_add(resource.bytes.len())>context.limits.total_resource_bytes{return Err("Encoded dependencies exceed budget".into());}
        dependencies.insert(key.into(),Resource{key:key.into(),kind:resource.kind.clone(),bytes:resource.bytes.clone()});
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::Digest;

    #[test]
    fn selected_encoded_asset_retains_verified_shared_texture_once_and_rejects_tampering() {
        let limits = ProductionLimits::default();
        let tool_limits = assets::tool_limits(&limits);
        let cancel = AtomicBool::new(false);
        let mut host = asset_production_vibe::AssetHost {
            workspace: assets::AssetWorkspace::default(), inputs: &[], limits: &tool_limits, cancel: &cancel, work: 0,
        };
        // This is a resource-transport fixture; image decoding is tested by the import owner.
        let texture_bytes = b"original encoded texture payload".to_vec();
        let digest = super::super::digest(&texture_bytes);
        let texture = host.admit_encoded("png", texture_bytes.clone()).unwrap();
        let profile = host
            .invoke(
                "hypermedia.locus.construct",
                &AssetValue::Record(BTreeMap::from([
                    ("shape".into(), AssetValue::String("circle".into())),
                    ("radius".into(), AssetValue::F64(4.0)),
                ])),
            )
            .unwrap();
        let mesh = host
            .invoke(
                "hypermedia.manifold.extrude",
                &AssetValue::Record(BTreeMap::from([
                    ("profile".into(), profile),
                    (
                        "path".into(),
                        AssetValue::List(vec![
                            AssetValue::List(vec![AssetValue::F64(0.0), AssetValue::F64(0.0), AssetValue::F64(0.0)]),
                            AssetValue::List(vec![AssetValue::F64(0.0), AssetValue::F64(0.0), AssetValue::F64(4.0)]),
                        ]),
                    ),
                ])),
            )
            .unwrap();
        let mut encoded = host
            .invoke(
                "hypermedia.manifold.compile_10d",
                &AssetValue::Record(BTreeMap::from([("mesh".into(), mesh)])),
            )
            .unwrap();
        let dependency = AssetValue::Record(BTreeMap::from([
            ("digest".into(), AssetValue::String(digest.clone())),
            ("mime_type".into(), AssetValue::String("image/png".into())),
            ("resource".into(), texture),
        ]));
        if let AssetValue::Record(record) = &mut encoded {
            record.insert("textures".into(), AssetValue::List(vec![dependency.clone(), dependency]));
        }
        let asset = AssetValue::Record(BTreeMap::from([("files".into(), AssetValue::List(vec![
            AssetValue::Record(BTreeMap::from([("key".into(), AssetValue::String("mesh.10d".into())), ("resource".into(), encoded.clone())]))
        ]))]));
        let context = ProductionContext {inputs:&[],limits:&limits,cancel:&cancel,assets:&host.workspace};
        let outputs = FilesProducer.produce(&asset, &context).unwrap();
        assert_eq!(outputs.len(), 2);
        assert_eq!(outputs[1].key, format!("textures/sha256/{digest}"));
        assert_eq!(outputs[1].kind, "image/png");
        assert_eq!(outputs[1].bytes, texture_bytes);
        validate_resources(&outputs, &limits).unwrap();
        let bundle = super::super::package::build(&FilesProducer, &["fixture".into()], &[], &outputs, &limits).unwrap();
        let reader = qualia_core_db::bundle::BundleReader::parse(&bundle).unwrap();
        let raw_digest: [u8; 32] = sha2::Sha256::digest(&texture_bytes).into();
        let resolved = qualia_core_db::render::asset_package::resolve_hmc_texture_resource(&reader, &raw_digest).unwrap();
        assert_eq!(resolved.mime_type, "image/png");
        assert_eq!(resolved.bytes, texture_bytes);
        if let AssetValue::Record(record) = &mut encoded {
            if let Some(AssetValue::List(textures)) = record.get_mut("textures") {
                if let AssetValue::Record(texture) = &mut textures[0] {
                    texture.insert("digest".into(), AssetValue::String("0".repeat(64)));
                }
            }
        }
        assert!(texture_dependencies(&encoded, &context, &mut BTreeMap::new()).unwrap_err().contains("digest"));
    }

    #[test]
    fn chained_skl2_skin_eont_files_producer_preserves_textures_and_fails_closed_on_dangling() {
        let limits = ProductionLimits::default();
        let tool_limits = assets::tool_limits(&limits);
        let cancel = AtomicBool::new(false);
        let mut host = asset_production_vibe::AssetHost {
            workspace: assets::AssetWorkspace::default(),
            inputs: &[],
            limits: &tool_limits,
            cancel: &cancel,
            work: 0,
        };
        let profile = host
            .invoke(
                "hypermedia.locus.construct",
                &AssetValue::Record(BTreeMap::from([
                    ("shape".into(), AssetValue::String("circle".into())),
                    ("radius".into(), AssetValue::F64(1.0)),
                ])),
            )
            .unwrap();
        let mesh = host
            .invoke(
                "hypermedia.manifold.extrude",
                &AssetValue::Record(BTreeMap::from([
                    ("profile".into(), profile),
                    (
                        "path".into(),
                        AssetValue::List(vec![
                            AssetValue::List(vec![AssetValue::F64(0.0), AssetValue::F64(0.0), AssetValue::F64(0.0)]),
                            AssetValue::List(vec![AssetValue::F64(0.0), AssetValue::F64(0.0), AssetValue::F64(2.0)]),
                        ]),
                    ),
                ])),
            )
            .unwrap();
        let unwrapped = host
            .invoke(
                "hypermedia.surface.unwrap_slim",
                &AssetValue::Record(BTreeMap::from([("mesh".into(), mesh.clone())])),
            )
            .unwrap();
        let AssetValue::Record(ref unwrapped_rec) = unwrapped else {
            panic!("expected unwrap record");
        };
        let uv_c10d = unwrapped_rec.get("container_10d").unwrap().clone();
        let uvs = unwrapped_rec.get("uvs").unwrap().clone();
        let mikkt = host
            .invoke(
                "hypermedia.surface.compute_mikktspace",
                &AssetValue::Record(BTreeMap::from([
                    ("mesh".into(), mesh.clone()),
                    ("uvs".into(), uvs),
                ])),
            )
            .unwrap();
        let AssetValue::Record(ref mikkt_rec) = mikkt else {
            panic!("expected mikkt record");
        };
        let tangents = mikkt_rec.get("tangents").unwrap().clone();
        let maps = host
            .invoke(
                "hypermedia.surface.synthesize_maps",
                &AssetValue::Record(BTreeMap::from([
                    ("side".into(), AssetValue::U64(32)),
                    ("seed".into(), AssetValue::U64(77)),
                ])),
            )
            .unwrap();
        let AssetValue::Record(ref maps_rec) = maps else {
            panic!("expected maps record");
        };
        let pbr_set = host
            .invoke(
                "hypermedia.surface.pack_pbr_set",
                &AssetValue::Record(BTreeMap::from([
                    ("colour".into(), maps_rec.get("colour").unwrap().clone()),
                    ("normal".into(), maps_rec.get("normal").unwrap().clone()),
                    ("orm".into(), maps_rec.get("orm").unwrap().clone()),
                ])),
            )
            .unwrap();
        let AssetValue::Record(ref pbr_rec) = pbr_set else {
            panic!("expected pbr_set record");
        };
        let pbr_base = host
            .invoke(
                "hypermedia.manifold.compile_10d_pbr",
                &AssetValue::Record(BTreeMap::from([
                    ("mesh".into(), mesh),
                    ("source_10d".into(), uv_c10d),
                    ("tangents".into(), tangents),
                    ("colour_map".into(), pbr_rec.get("colour").unwrap().clone()),
                    ("normal_map".into(), pbr_rec.get("normal").unwrap().clone()),
                    ("orm_map".into(), pbr_rec.get("orm").unwrap().clone()),
                    ("entity_iri".into(), AssetValue::String("https://qualiadb.org/test/e2e-hmc".into())),
                ])),
            )
            .unwrap();
        let skl2 = host
            .invoke(
                "hypermedia.kinetics.compile_skl2_rig",
                &AssetValue::Record(BTreeMap::from([
                    ("source".into(), pbr_base),
                    (
                        "joints".into(),
                        AssetValue::List(vec![AssetValue::Record(BTreeMap::from([
                            ("iri".into(), AssetValue::String("https://qualiadb.org/test/e2e-hmc#root".into())),
                            ("swing_twist_rad".into(), AssetValue::List(vec![AssetValue::F64(0.2), AssetValue::F64(0.2), AssetValue::F64(-0.1), AssetValue::F64(0.1)])),
                            ("solver_regime".into(), AssetValue::U64(0)),
                            ("bone_length_m".into(), AssetValue::F64(1.0)),
                            ("segment_mass_kg".into(), AssetValue::F64(10.0)),
                            ("epistemic_tier".into(), AssetValue::U64(1)),
                            ("confidence_q8".into(), AssetValue::U64(250)),
                        ]))]),
                    ),
                ])),
            )
            .unwrap();
        let AssetValue::Record(ref skl2_rec) = skl2 else {
            panic!("expected skl2 record");
        };
        let skl2_c10d = skl2_rec.get("container_10d").unwrap().clone();
        let skl2_rig = skl2_rec.get("rig").unwrap().clone();
        let binds = AssetValue::List(vec![AssetValue::Record(BTreeMap::from([
            ("iri".into(), AssetValue::String("https://qualiadb.org/test/e2e-hmc#root".into())),
            ("world_position_m".into(), AssetValue::List(vec![AssetValue::F64(0.0), AssetValue::F64(0.0), AssetValue::F64(0.0)])),
            ("world_rotor_wxyz".into(), AssetValue::List(vec![AssetValue::F64(1.0), AssetValue::F64(0.0), AssetValue::F64(0.0), AssetValue::F64(0.0)])),
        ]))]);
        let skinned = host
            .invoke(
                "hypermedia.kinetics.bind_skin_and_morphs",
                &AssetValue::Record(BTreeMap::from([
                    ("source".into(), skl2_c10d.clone()),
                    ("rig".into(), skl2_rig),
                    ("binds".into(), binds),
                    ("method".into(), AssetValue::String("envelope".into())),
                    ("falloff_m".into(), AssetValue::F64(5.0)),
                    ("actor_group_iri".into(), AssetValue::String("https://qualiadb.org/test/e2e-hmc#root".into())),
                    ("context_iri".into(), AssetValue::String("https://qualiadb.org/test/e2e-hmc".into())),
                ])),
            )
            .unwrap();
        let AssetValue::Record(ref skin_rec) = skinned else {
            panic!("expected skin record");
        };
        let skin_c10d = skin_rec.get("container_10d").unwrap().clone();
        let skin_mesh = skin_rec.get("mesh").unwrap().clone();
        let pheno_alt = host
            .invoke(
                "hypermedia.kinetics.step_cartoon_kinetics",
                &AssetValue::Record(BTreeMap::from([
                    ("source".into(), skin_mesh.clone()),
                    ("steps".into(), AssetValue::U64(2)),
                    ("step_s".into(), AssetValue::F64(0.02)),
                    ("mass_kg".into(), AssetValue::F64(12.0)),
                    ("rest_height_m".into(), AssetValue::F64(2.0)),
                    ("pivot_m".into(), AssetValue::List(vec![AssetValue::F64(0.0), AssetValue::F64(0.0), AssetValue::F64(0.0)])),
                    ("initial_spring_displacement_m".into(), AssetValue::F64(0.1)),
                    ("initial_spring_velocity_m_s".into(), AssetValue::F64(0.0)),
                ])),
            )
            .unwrap();
        let AssetValue::Record(ref alt_rec) = pheno_alt else {
            panic!("expected pheno_alt record");
        };
        let eont = host
            .invoke(
                "qualia.manifold.compile_ssm1_and_eont_affordances",
                &AssetValue::Record(BTreeMap::from([
                    ("source".into(), skl2_c10d),
                    ("taxon_iri".into(), AssetValue::String("https://qualiadb.org/test/e2e-hmc".into())),
                    (
                        "envelope".into(),
                        AssetValue::Record(BTreeMap::from([
                            ("length_m".into(), AssetValue::List(vec![AssetValue::F64(0.5), AssetValue::F64(10.0)])),
                            ("width_m".into(), AssetValue::List(vec![AssetValue::F64(0.5), AssetValue::F64(10.0)])),
                            ("height_m".into(), AssetValue::List(vec![AssetValue::F64(0.5), AssetValue::F64(10.0)])),
                            ("mass_kg".into(), AssetValue::List(vec![AssetValue::F64(1.0), AssetValue::F64(100.0)])),
                        ])),
                    ),
                    ("frame_mass_kg".into(), AssetValue::F64(10.0)),
                    (
                        "phenotypes".into(),
                        AssetValue::List(vec![
                            AssetValue::Record(BTreeMap::from([
                                ("mesh".into(), skin_mesh),
                                ("mass_kg".into(), AssetValue::F64(10.0)),
                            ])),
                            AssetValue::Record(BTreeMap::from([
                                ("mesh".into(), alt_rec.get("mesh").unwrap().clone()),
                                ("mass_kg".into(), AssetValue::F64(12.0)),
                            ])),
                        ]),
                    ),
                    ("mode_count".into(), AssetValue::U64(1)),
                    (
                        "affordances".into(),
                        AssetValue::List(vec![AssetValue::Record(BTreeMap::from([
                            ("action_iri".into(), AssetValue::String("https://qualiadb.org/test/e2e-hmc#act".into())),
                            ("anchor_joint_iri".into(), AssetValue::String("https://qualiadb.org/test/e2e-hmc#root".into())),
                            ("capability_iri".into(), AssetValue::String("https://qualiadb.org/test/cap".into())),
                            ("topic_iri".into(), AssetValue::String("https://qualiadb.org/test/topic".into())),
                            ("category".into(), AssetValue::String("physical".into())),
                        ]))]),
                    ),
                ])),
            )
            .unwrap();
        let AssetValue::Record(ref eont_rec) = eont else {
            panic!("expected eont record");
        };
        let eont_c10d = eont_rec.get("container_10d").unwrap().clone();

        let asset = AssetValue::Record(BTreeMap::from([(
            "files".into(),
            AssetValue::List(vec![
                AssetValue::Record(BTreeMap::from([
                    ("key".into(), AssetValue::String("hero.10d".into())),
                    ("resource".into(), eont_c10d.clone()),
                ])),
                AssetValue::Record(BTreeMap::from([
                    ("key".into(), AssetValue::String("lods/lod0.10d".into())),
                    ("resource".into(), skin_c10d),
                ])),
            ]),
        )]));
        let context = ProductionContext {
            inputs: &[],
            limits: &limits,
            cancel: &cancel,
            assets: &host.workspace,
        };
        let outputs = FilesProducer.produce(&asset, &context).expect("chained produce");
        let texture_outputs: Vec<_> = outputs
            .iter()
            .filter(|r| r.key.starts_with("textures/sha256/"))
            .collect();
        assert_eq!(texture_outputs.len(), 3, "all 3 PBR textures must survive SKL2 -> skin -> EONT");
        let bundle = super::super::package::build(&FilesProducer, &["chained".into()], &[], &outputs, &limits)
            .expect("HMC build with all textures present");
        let reader = qualia_core_db::bundle::BundleReader::parse(&bundle).unwrap();
        super::super::package::verify_hmc_bundle_texture_integrity(&reader)
            .expect("zero dangling MAT4 digests in HMC");

        // Fail-closed check: stripping "textures" from the handle must cause FilesProducer to error!
        let mut stripped = eont_c10d;
        if let AssetValue::Record(ref mut rec) = stripped {
            rec.remove("textures");
        }
        let broken_asset = AssetValue::Record(BTreeMap::from([(
            "files".into(),
            AssetValue::List(vec![AssetValue::Record(BTreeMap::from([
                ("key".into(), AssetValue::String("hero.10d".into())),
                ("resource".into(), stripped),
            ]))]),
        )]));
        let err = FilesProducer.produce(&broken_asset, &context).unwrap_err();
        assert!(
            err.contains("HMC texture integrity violation"),
            "expected fail-closed integrity error, got: {err}"
        );
    }
}

