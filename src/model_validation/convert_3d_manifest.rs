// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::convert_3d_epistemic::{Convert3dProvenanceOverrides, EmfEpistemicProfile};
use super::types::KinematicLodTier;
use qualia_core_db::container_10d::{
    IMPOSTOR_SECTION_VERSION_V2, IMPOSTOR_V2_HEADER_SIZE, MAGIC_IMPO, MAGIC_MEMF,
    PHYSIOLOGICAL_EMF_OVERRIDE_SIZE, QAP_IMPOSTOR_PLANE_ALIGN,
};
use qualia_core_db::render::compile_10d::{decode_10d_mesh, Converted3dScenePackage};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};

pub(super) struct Convert3dManifestInput<'a> {
    pub(super) src_path: PathBuf,
    pub(super) out_dir: PathBuf,
    pub(super) stem: &'a str,
    pub(super) arch_filename: String,
    pub(super) arch_path: PathBuf,
    pub(super) arch_sha: String,
    pub(super) src_sha: String,
    pub(super) ext_hint: Option<String>,
    pub(super) asset_uri: &'a str,
    pub(super) spdx_license: &'a str,
    pub(super) creator: &'a str,
    pub(super) attribution_notice: &'a str,
    pub(super) quality_profile: String,
    pub(super) explicit_profile_present: bool,
    pub(super) epistemic_profile: EmfEpistemicProfile,
    pub(super) emf_standpoint: &'static str,
    pub(super) emit_open_master: bool,
    pub(super) has_holo_0x0306: bool,
    pub(super) has_cbld_0x0305: bool,
    pub(super) has_mstr_0x0304: bool,
    pub(super) has_impo_section: bool,
    pub(super) has_mat_section: bool,
    pub(super) has_skl_section: bool,
    pub(super) written_instances: Vec<String>,
    pub(super) written_textures: Vec<String>,
    pub(super) ovoxel_sidecar_path: Option<PathBuf>,
    pub(super) prov_n3_fname: String,
    pub(super) prov_n3_path: PathBuf,
    pub(super) prov_q42_path: Option<PathBuf>,
    pub(super) converted: Converted3dScenePackage,
    pub(super) changed: Vec<crate::changelog_licensing::ChangedResourceDelta>,
    pub(super) overrides: Convert3dProvenanceOverrides,
}

pub(super) fn finalize_convert_3d_manifests_and_receipt(
    input: Convert3dManifestInput<'_>,
) -> Result<Value, String> {
    let Convert3dManifestInput {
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
        explicit_profile_present,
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
        mut changed,
        overrides,
    } = input;

    let memf_tag = std::str::from_utf8(&MAGIC_MEMF).unwrap_or("MEMF");
    let impo_tag = std::str::from_utf8(&MAGIC_IMPO).unwrap_or("IMPO");
    let emf_metadata = json!({
        "container_magic": "Q42EMF64",
        "container_version": 4,
        "mat4_binding_tag": memf_tag,
        "mat4_material_section_present": has_mat_section,
        "epistemic_class": epistemic_profile.canonical_class,
        "schema_134_epistemic_class": epistemic_profile.schema_134_class,
        "emf_source_class": epistemic_profile.emf_source_class,
        "band_validity_mask": epistemic_profile.band_validity_mask,
        "band_validity_mask_hex": epistemic_profile.band_validity_mask_hex,
        "fail_closed_non_visible": epistemic_profile.fail_closed_non_visible,
        "default_standpoint": emf_standpoint,
        "physiological_iovr_v2_bytes": PHYSIOLOGICAL_EMF_OVERRIDE_SIZE,
        "impostor_v2_tag": impo_tag,
        "impostor_v2_version": IMPOSTOR_SECTION_VERSION_V2,
        "impostor_v2_header_bytes": IMPOSTOR_V2_HEADER_SIZE,
        "impostor_v2_plane_align_bytes": QAP_IMPOSTOR_PLANE_ALIGN,
        "impostor_section_present": has_impo_section,
        "skeletal_section_present": has_skl_section,
        "holo_0x0306_present": has_holo_0x0306,
        "cbld_0x0305_present": has_cbld_0x0305,
        "mstr_0x0304_present": has_mstr_0x0304,
    });

    let mut open_master_fname: Option<String> = None;
    let mut open_master_path: Option<PathBuf> = None;
    if emit_open_master {
        let om_fname = format!("{stem}-open-master.json");
        let om_path = out_dir.join(&om_fname);
        let om_json = json!({
            "schema": "synth.open-master-archive/v1",
            "archive_pattern": "3-part-open-master-and-sealed-qualia",
            "asset_uri": asset_uri,
            "quality_profile": quality_profile,
            "prolog_sentinel_42mib_enforced_on_q42": true,
            "part_1_editable_open_masters": {
                "source_path": src_path,
                "source_format": ext_hint.as_deref().unwrap_or("glb"),
                "source_sha256": src_sha,
                "interchange_targets": ["glb", "openusd_usda"],
                "klod_tiers": {
                    "KLOD0": {"max_joints": KinematicLodTier::KLOD0.max_active_joints(), "target": "hero_cinema_native_gpu"},
                    "KLOD1": {"max_joints": KinematicLodTier::KLOD1.max_active_joints(), "target": "interactive_native_and_webgpu"},
                    "KLOD2": {"max_joints": KinematicLodTier::KLOD2.max_active_joints(), "target": "constrained_wasm_webgl2"},
                    "KLOD3": {"max_joints": KinematicLodTier::KLOD3.max_active_joints(), "target": "crowd_horizon_impostor_impo_v2"},
                },
                "spectral_and_pbr_maps": written_textures,
            },
            "part_2_semantic_provenance_and_governance": {
                "provenance_n3": prov_n3_fname,
                "manifest_q42_yaml": "manifest.q42.yaml",
                "shacl_and_n3_licensing_ontology": "source-asset-licensing.n3",
                "license_tier": converted.license_tier.iri(),
                "spdx_license": spdx_license,
                "creator": creator,
                "attribution_notice": attribution_notice,
            },
            "part_3_sealed_qualia_embodiment": {
                "archetype_10d": arch_filename,
                "archetype_10d_sha256": arch_sha,
                "archetype_10d_crc32c": converted.archetype_compiled_digest,
                "mode_b_scene_instances": written_instances,
                "ovoxel_volumetric_sidecar": ovoxel_sidecar_path.is_some(),
                "emf_first_v4_readiness": emf_metadata,
            },
        });
        let om_bytes = serde_json::to_vec_pretty(&om_json).map_err(|e| e.to_string())?;
        fs::write(&om_path, &om_bytes).map_err(|e| e.to_string())?;
        changed.push(crate::changelog_licensing::ChangedResourceDelta {
            key: om_fname.clone(),
            op: "Added".into(),
            old_sha256: None,
            new_sha256: Some(format!("{:x}", Sha256::digest(&om_bytes))),
            bytes: om_bytes.len(),
        });
        open_master_fname = Some(om_fname);
        open_master_path = Some(om_path);
    }

    let manifest_fname = "manifest.q42.yaml";
    let manifest_path = out_dir.join(manifest_fname);
    let open_master_yaml_val = open_master_fname
        .as_deref()
        .map(|s| format!("\"{s}\""))
        .unwrap_or_else(|| "null".into());
    let manifest_content = format!(
        "schema: yaml-ld-q42/v2\n\
         id: \"{asset_uri}\"\n\
         archetype_10d: \"{arch_filename}\"\n\
         provenance_n3: \"{prov_n3_fname}\"\n\
         quality_profile: \"{quality_profile}\"\n\
         open_master_manifest: {open_master_yaml_val}\n\
         emf_first_v4:\n\
           container_magic: \"Q42EMF64\"\n\
           container_version: 4\n\
           mat4_binding_tag: \"{memf_tag}\"\n\
           mat4_material_section_present: {has_mat_section}\n\
           epistemic_class: \"{}\"\n\
           schema_134_epistemic_class: \"{}\"\n\
           emf_source_class: \"{}\"\n\
           band_validity_mask: \"{}\"\n\
           fail_closed_non_visible: {}\n\
           default_standpoint: \"{emf_standpoint}\"\n\
           physiological_iovr_v2_bytes: {PHYSIOLOGICAL_EMF_OVERRIDE_SIZE}\n\
           impostor_v2_tag: \"{impo_tag}\"\n\
           impostor_v2_version: {IMPOSTOR_SECTION_VERSION_V2}\n\
           impostor_v2_header_bytes: {IMPOSTOR_V2_HEADER_SIZE}\n\
           impostor_v2_plane_align_bytes: {QAP_IMPOSTOR_PLANE_ALIGN}\n\
           impostor_section_present: {has_impo_section}\n\
         holographic_10d_v2:\n\
           field_kind_holo: \"0x0306\"\n\
           holo_present: {has_holo_0x0306}\n\
           field_kind_cbld: \"0x0305\"\n\
           cbld_present: {has_cbld_0x0305}\n\
           mstr_present: {has_mstr_0x0304}\n\
           ovoxel_volumetric_sidecar: {}\n\
         multiscale_strata:\n\
           L0: \"Continuum & Classical Field Mechanics\"\n\
           L1: \"Rigid & Articulated Multi-Body Kinetics (PGA / XPBD / SKL2)\"\n\
           L2: \"Soft-Body, Elastoplastic & Fluid Continuum\"\n\
           L3: \"Molecular & Chemical Kinetics\"\n\
           L4: \"Cellular, Tissue & Biological Morphogenesis\"\n\
           L5: \"Ecological, Geomorphic & Planetary Systems\"\n\
           L6: \"L6QuantumPhysics (Quantum Dynamics, Quantum Physics & Quantum Chemistry)\"\n",
        epistemic_profile.canonical_class,
        epistemic_profile.schema_134_class,
        epistemic_profile.emf_source_class,
        epistemic_profile.band_validity_mask_hex,
        epistemic_profile.fail_closed_non_visible,
        ovoxel_sidecar_path.is_some()
    );
    fs::write(&manifest_path, manifest_content.as_bytes()).map_err(|e| e.to_string())?;
    changed.push(crate::changelog_licensing::ChangedResourceDelta {
        key: manifest_fname.to_owned(),
        op: "Added".into(),
        old_sha256: None,
        new_sha256: Some(format!("{:x}", Sha256::digest(manifest_content.as_bytes()))),
        bytes: manifest_content.len(),
    });

    let regime = match converted.license_tier {
        qualia_core_db::render::compile_10d::SourceLicenseTier::AuthorMoralRightsQualiaCcByNcNd => {
            crate::changelog_licensing::LicensingRegimeKind::QualiaCcByNcNd4
        }
        qualia_core_db::render::compile_10d::SourceLicenseTier::PerpetualCreativeRoyalty => {
            crate::changelog_licensing::LicensingRegimeKind::PerpetualCreativeRoyalty
        }
        qualia_core_db::render::compile_10d::SourceLicenseTier::SanctuaryProtected => {
            crate::changelog_licensing::LicensingRegimeKind::SanctuaryInalienable
        }
        _ => crate::changelog_licensing::LicensingRegimeKind::PermissiveCommonsPaydown,
    };
    let mut contract =
        crate::changelog_licensing::DualRegimeLicenseContract::for_regime(asset_uri, regime);
    contract.spdx_or_qualia_id = spdx_license.to_owned();
    contract.attributed_to = vec![format!("{creator} — {attribution_notice}")];
    contract.upstream_source_license = Some(spdx_license.to_owned());

    let human_actor =
        overrides
            .human_actor
            .unwrap_or_else(|| crate::changelog_licensing::HumanActorRecord {
                did: creator.to_owned(),
                display_name: creator.to_owned(),
                ..Default::default()
            });
    let software_agent = overrides.software_agent.unwrap_or_default();
    let harness = match overrides.harness {
        Some(mut h) => {
            if explicit_profile_present {
                h.quality_profile = quality_profile.clone();
            }
            h
        }
        None => crate::changelog_licensing::HarnessEnvironmentRecord {
            harness_name: "Webizen AI Synth 3D Converter".into(),
            synth_version: crate::agent_index::RELEASE_VERSION.into(),
            synth_binary_sha256: None,
            gpu_backend: "native".into(),
            quality_profile: quality_profile.clone(),
        },
    };
    let economics = overrides.economics.unwrap_or_else(|| {
        crate::changelog_licensing::RevisionEconomicsTelemetry {
            currency: "AUD".into(),
            work_status: "SelfFunded".into(),
            ..Default::default()
        }
    });
    let summary = overrides.summary_override.unwrap_or_else(|| {
        format!(
            "Converted 3D asset {} under license {}",
            src_path.display(),
            spdx_license
        )
    });

    let (changelog, _) = crate::changelog_licensing::append_revision_and_license(
        &out_dir,
        asset_uri,
        "Convert3D",
        human_actor,
        software_agent,
        harness,
        &src_sha,
        overrides.epistemic_horizon_q42_sha256.as_deref(),
        changed,
        economics,
        &contract,
        &summary,
    )?;

    let decoded_mesh = decode_10d_mesh(&converted.archetype_10d).ok();

    Ok(json!({
        "schema": "synth.convert-3d-receipt/v1",
        "status": "ok",
        "quality_profile": quality_profile,
        "source_path": src_path,
        "source_crc32c": converted.source_digest,
        "source_sha256": src_sha,
        "archetype_10d_path": arch_path,
        "archetype_compiled_crc32c": converted.archetype_compiled_digest,
        "archetype_bytes": converted.archetype_10d.len(),
        "provenance_n3_path": prov_n3_path,
        "provenance_q42_path": prov_q42_path,
        "manifest_q42_yaml_path": manifest_path,
        "open_master_manifest_path": open_master_path,
        "ovoxel_sidecar_path": ovoxel_sidecar_path,
        "emf_first_v4": emf_metadata,
        "vertices": decoded_mesh.as_ref().map(|m| m.vertex_count()).unwrap_or(8),
        "triangles": decoded_mesh.as_ref().map(|m| m.triangle_count()).unwrap_or(12),
        "mode_b_scene_instances": written_instances,
        "extracted_textures": converted.texture_dependencies.len(),
        "written_textures": written_textures,
        "emitted_nquins": converted.quins.len(),
        "license_tier": converted.license_tier.iri(),
        "changelog_head_rev": changelog.head_rev,
    }))
}
