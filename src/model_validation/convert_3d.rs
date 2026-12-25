// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::convert_3d_epistemic::{
    parse_emf_epistemic_profile, resolve_convert_quality_profile,
    validate_emf_standpoint_for_epistemic, Convert3dProvenanceOverrides,
};
use super::convert_3d_manifest::{finalize_convert_3d_manifests_and_receipt, Convert3dManifestInput};
use qualia_core_db::container_10d::{
    decode_container_manifold_identity, header::Container10dHeader, parse_section_table,
    SectionType, TypedFieldRecord, FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE,
    FIELD_KIND_MULTISCALE_STRATA, FIELD_KIND_SYMBOLIC_RDF_CBOR_LD,
};
use qualia_core_db::render::compile_10d::{
    convert_3d_asset_or_scene_with_license, SourceLicenseAttribution,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

/// Phase 1: Convert an existing 3D formatted asset or scene (`.glb`/`.gltf`, `.obj`, `.stl`, or legacy `.10d`)
/// into a Holographic `.10d` v2 container + Mode-B scene instances + `.synth/license-contract.json` & `.synth/changelog.json`.
pub fn convert_3d_scene_or_asset_cli_or_mcp(args: Value) -> Result<Value, String> {
    convert_3d_with_provenance(args, Convert3dProvenanceOverrides::default())
}

/// Parameterized 3D conversion pipeline supporting full `SoftwareAgentRecord`,
/// `HarnessEnvironmentRecord`, `RevisionEconomicsTelemetry`, O-Voxel volumetric sidecar
/// preservation (`HOLO` `0x0306` + `VOX0`), EMF-first v4 + Schema 134 epistemic metadata,
/// `QualityProfile::Exhibit` 3-Part Open Master Archive manifest emission, and companion
/// `.n3` / `manifest.q42.yaml` (`L0`–`L6`) emission.
pub fn convert_3d_with_provenance(
    args: Value,
    overrides: Convert3dProvenanceOverrides,
) -> Result<Value, String> {
    let source_path_str = args
        .get("source_path")
        .and_then(Value::as_str)
        .ok_or("source_path is required")?;
    let out_dir_str = args
        .get("out_dir")
        .and_then(Value::as_str)
        .ok_or("out_dir is required (create-only directory under SYNTH_OUTPUT_ROOT or absolute)")?;
    let spdx_license = args
        .get("spdx_license")
        .and_then(Value::as_str)
        .ok_or("spdx_license is required (e.g. CC-BY-NC-ND-4.0, CC-BY-4.0, PC-PAYDOWN-1.0)")?;
    let creator = args
        .get("creator")
        .and_then(Value::as_str)
        .unwrap_or("Timothy Charles Holborn");
    let attribution_notice = args
        .get("attribution_notice")
        .and_then(Value::as_str)
        .ok_or("attribution_notice is required (UTF-8 attribution and copyright notice)")?;
    let asset_uri = args
        .get("asset_uri")
        .and_then(Value::as_str)
        .unwrap_or("urn:qualia:converted:asset");
    let domain_id = args.get("domain_id").and_then(Value::as_u64).unwrap_or(1) as u32;

    let explicit_profile = args.get("quality_profile").and_then(Value::as_str);
    let quality_profile = resolve_convert_quality_profile(
        explicit_profile,
        overrides
            .harness
            .as_ref()
            .map(|h| h.quality_profile.as_str()),
    )?;
    let epistemic_profile =
        parse_emf_epistemic_profile(args.get("epistemic_class").and_then(Value::as_str))?;
    let emf_standpoint = validate_emf_standpoint_for_epistemic(
        args.get("emf_standpoint").and_then(Value::as_str),
        &epistemic_profile,
    )?;
    let emit_open_master = args
        .get("emit_open_master_manifest")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || quality_profile == "exhibit";

    if source_path_str.contains("..") || out_dir_str.contains("..") {
        return Err("source_path and out_dir must not contain parent traversal ('..')".into());
    }

    let src_path = PathBuf::from(source_path_str);
    let source_bytes =
        fs::read(&src_path).map_err(|e| format!("Failed to read {}: {e}", src_path.display()))?;
    let ext_hint = args
        .get("format")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| {
            src_path
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.to_ascii_lowercase())
        });

    let out_dir = PathBuf::from(out_dir_str);
    if out_dir.exists() {
        return Err(format!("Create-only out_dir already exists: {}", out_dir.display()));
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let origin_uri = args.get("origin_uri").and_then(Value::as_str).map(str::to_owned);
    let license_attr = SourceLicenseAttribution {
        spdx_license: spdx_license.to_owned(),
        creator_name_or_did: creator.to_owned(),
        attribution_notice_utf8: attribution_notice.to_owned(),
        origin_uri: origin_uri.clone(),
        timestamp_epoch_s: now,
        embed_full_source_bytes: args
            .get("embed_full_source_bytes")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    };

    let converted = convert_3d_asset_or_scene_with_license(
        &source_bytes,
        ext_hint.as_deref(),
        asset_uri,
        domain_id,
        [0.0, 3.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.5],
        &license_attr,
    )
    .map_err(|e| format!("3D conversion failed: {e}"))?;

    let (
        has_holo_0x0306,
        has_cbld_0x0305,
        has_mstr_0x0304,
        has_impo_section,
        has_mat_section,
        has_skl_section,
    ) = if let Ok(hdr) = Container10dHeader::parse(&converted.archetype_10d) {
        let mut scratch = [TypedFieldRecord::default(); 32];
        let mut fields = [TypedFieldRecord::default(); 32];
        let mid2 = decode_container_manifold_identity(
            &converted.archetype_10d,
            &hdr,
            &[],
            &mut scratch,
            &mut fields,
        )
        .ok();
        let (holo, cbld, mstr) = if let Some((_, fcount)) = mid2 {
            (
                fields[..fcount]
                    .iter()
                    .any(|f| f.kind == FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE),
                fields[..fcount]
                    .iter()
                    .any(|f| f.kind == FIELD_KIND_SYMBOLIC_RDF_CBOR_LD),
                fields[..fcount]
                    .iter()
                    .any(|f| f.kind == FIELD_KIND_MULTISCALE_STRATA),
            )
        } else {
            (false, false, false)
        };
        let table = parse_section_table(&converted.archetype_10d, &hdr).ok();
        let (impo, mat, skl) = if let Some(descs) = table {
            (
                descs
                    .iter()
                    .any(|d| d.typ() == Some(SectionType::ImpostorAtlas)),
                descs.iter().any(|d| d.typ() == Some(SectionType::Materials)),
                descs
                    .iter()
                    .any(|d| d.typ() == Some(SectionType::SkeletalAnimation)),
            )
        } else {
            (false, false, false)
        };
        (holo, cbld, mstr, impo, mat, skl)
    } else {
        (false, false, false, false, false, false)
    };

    fs::create_dir_all(&out_dir).map_err(|e| format!("create out_dir: {e}"))?;
    let stem_owned = src_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("converted")
        .to_string();
    let stem = stem_owned.as_str();
    let arch_filename = format!("{stem}-archetype.10d");
    let arch_path = out_dir.join(&arch_filename);
    fs::write(&arch_path, &converted.archetype_10d).map_err(|e| e.to_string())?;

    let src_sha = format!("{:x}", Sha256::digest(&source_bytes));
    let arch_sha = format!("{:x}", Sha256::digest(&converted.archetype_10d));

    let mut changed = vec![crate::changelog_licensing::ChangedResourceDelta {
        key: arch_filename.clone(),
        op: "Added".into(),
        old_sha256: None,
        new_sha256: Some(arch_sha.clone()),
        bytes: converted.archetype_10d.len(),
    }];

    let mut written_instances = Vec::new();
    if !converted.instance_10d_containers.is_empty() {
        let inst_dir = out_dir.join("instances");
        fs::create_dir_all(&inst_dir).map_err(|e| e.to_string())?;
        for (node_name, inst_bytes) in &converted.instance_10d_containers {
            let safe_name: String = node_name
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            let fname = format!("instances/{safe_name}.10d");
            let fpath = out_dir.join(&fname);
            fs::write(&fpath, inst_bytes).map_err(|e| e.to_string())?;
            changed.push(crate::changelog_licensing::ChangedResourceDelta {
                key: fname.clone(),
                op: "Added".into(),
                old_sha256: None,
                new_sha256: Some(format!("{:x}", Sha256::digest(inst_bytes))),
                bytes: inst_bytes.len(),
            });
            written_instances.push(fname);
        }
    }

    // Persist extracted texture dependencies when present
    let mut written_textures = Vec::new();
    if !converted.texture_dependencies.is_empty() {
        let tex_dir = out_dir.join("textures");
        fs::create_dir_all(&tex_dir).map_err(|e| e.to_string())?;
        for (idx, tex) in converted.texture_dependencies.iter().enumerate() {
            let ext = match tex.mime_type.as_str() {
                "image/png" => "png",
                "image/jpeg" | "image/jpg" => "jpg",
                "image/webp" => "webp",
                "image/ktx2" => "ktx2",
                _ => "bin",
            };
            let fname = format!("textures/tex_{idx:02}.{ext}");
            let fpath = out_dir.join(&fname);
            if !tex.bytes.is_empty() {
                fs::write(&fpath, &tex.bytes).map_err(|e| e.to_string())?;
                changed.push(crate::changelog_licensing::ChangedResourceDelta {
                    key: fname.clone(),
                    op: "Added".into(),
                    old_sha256: None,
                    new_sha256: Some(format!("{:x}", Sha256::digest(&tex.bytes))),
                    bytes: tex.bytes.len(),
                });
                written_textures.push(fname);
            }
        }
    }

    // Persist O-Voxel volumetric sidecar (multi-segment M64HoloRecord clusters + VOX0 DAG nodes) when provided or discovered beside source_path
    let mut ovoxel_sidecar_path: Option<PathBuf> = None;
    let resolved_ovoxel: Option<Value> = match &overrides.ovoxel_sidecar_json {
        Some(v) => Some(v.clone()),
        None => {
            let sibling_ovoxel = src_path.with_extension("ovoxel.json");
            if sibling_ovoxel.is_file() {
                fs::read(&sibling_ovoxel)
                    .ok()
                    .and_then(|raw| serde_json::from_slice::<Value>(&raw).ok())
            } else {
                None
            }
        }
    };
    if let Some(ovoxel_val) = &resolved_ovoxel {
        let ovoxel_fname = format!("{stem}.ovoxel.json");
        let ovoxel_p = out_dir.join(&ovoxel_fname);
        let ovoxel_bytes = serde_json::to_vec_pretty(ovoxel_val).unwrap_or_default();
        fs::write(&ovoxel_p, &ovoxel_bytes).map_err(|e| e.to_string())?;
        changed.push(crate::changelog_licensing::ChangedResourceDelta {
            key: ovoxel_fname,
            op: "Added".into(),
            old_sha256: None,
            new_sha256: Some(format!("{:x}", Sha256::digest(&ovoxel_bytes))),
            bytes: ovoxel_bytes.len(),
        });
        ovoxel_sidecar_path = Some(ovoxel_p);
    }

    // Emit companion UTF-8 N3 provenance graph, sealed provenance .q42, & 7-Layer (L0-L6) manifest.q42.yaml
    let prov_n3_fname = format!("{stem}-provenance.n3");
    let prov_n3_path = out_dir.join(&prov_n3_fname);
    let prov_n3_content = format!(
        "@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .\n\
         @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
         @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\
         @prefix prov: <http://www.w3.org/ns/prov#> .\n\
         @prefix src-lic: <https://ns.webcivics.net/source-asset-licensing/> .\n\n\
         <{asset_uri}> a src-lic:ConvertedEmbodiment ;\n\
             src-lic:compiled10dCrc32c {} ;\n\
             prov:wasDerivedFrom <{asset_uri}#source> .\n\n\
         <{asset_uri}#source> a src-lic:SourceAssetRecord ;\n\
             src-lic:sourceFormat \"{}\" ;\n\
             src-lic:sourceByteLength {} ;\n\
             src-lic:sourceCrc32c {} ;\n\
             src-lic:sourceSha256 \"{src_sha}\"^^xsd:hexBinary ;\n\
             src-lic:hasLicenseTier <{}> ;\n\
             src-lic:spdxIdentifier \"{spdx_license}\" ;\n\
             src-lic:attributionNotice \"{}\" .\n",
        converted.archetype_compiled_digest,
        ext_hint.as_deref().unwrap_or("glb"),
        source_bytes.len(),
        converted.source_digest,
        converted.license_tier.iri(),
        attribution_notice
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
    );
    fs::write(&prov_n3_path, prov_n3_content.as_bytes()).map_err(|e| e.to_string())?;
    changed.push(crate::changelog_licensing::ChangedResourceDelta {
        key: prov_n3_fname.clone(),
        op: "Added".into(),
        old_sha256: None,
        new_sha256: Some(format!("{:x}", Sha256::digest(prov_n3_content.as_bytes()))),
        bytes: prov_n3_content.len(),
    });

    let mut prov_q42_path: Option<PathBuf> = None;
    #[cfg(not(target_arch = "wasm32"))]
    {
        let q42_fname = format!("{stem}-provenance.q42");
        let q42_p = out_dir.join(&q42_fname);
        if let Ok(fmt) = crate::mcp_full::q42::infer_compile_format(Some("n3"), None) {
            if let Ok((_, _, q42_sha)) = crate::mcp_full::q42::compile_file_to_q42(
                &prov_n3_path,
                prov_n3_content.len() as u64,
                &q42_p,
                fmt,
                None,
                false,
                None,
                true,
            ) {
                let q42_len = fs::metadata(&q42_p).map(|m| m.len() as usize).unwrap_or(0);
                changed.push(crate::changelog_licensing::ChangedResourceDelta {
                    key: q42_fname,
                    op: "Added".into(),
                    old_sha256: None,
                    new_sha256: Some(q42_sha),
                    bytes: q42_len,
                });
                prov_q42_path = Some(q42_p);
            }
        }
    }

    finalize_convert_3d_manifests_and_receipt(Convert3dManifestInput {
        src_path,
        out_dir,
        stem,
        arch_filename,
        arch_path,
        arch_sha,
        src_sha,
        ext_hint,
        asset_uri,
        spdx_license,
        creator,
        attribution_notice,
        quality_profile,
        explicit_profile_present: explicit_profile.is_some(),
        epistemic_profile,
        emf_standpoint,
        emit_open_master,
        has_holo_0x0306,
        has_cbld_0x0305,
        has_mstr_0x0304,
        has_impo_section,
        has_mat_section,
        has_skl_section,
        written_instances,
        written_textures,
        ovoxel_sidecar_path,
        prov_n3_fname,
        prov_n3_path,
        prov_q42_path,
        converted,
        changed,
        overrides,
    })
}
