//! Concrete [`LiveAssetUpgradeBackend`] delegating `.10d`, `.hmc`, and `.q42.yaml`/`.n3`
//! upgrades to `asset_production_vibe::asset_upgrader` and CLI entry point for
//! `synth upgrade-assets` (`WP-SOTA-23`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use std::path::Path;

use asset_production_vibe::asset_upgrader::{
    upgrade_10d_bytes, upgrade_hmc_bytes, upgrade_manifest_text, EpistemicUpgradePolicy,
    ManifestFormat, ManifestSubjectDomain, ManifestUpgradeOptions, Upgrade10dOptions,
    UpgradeHmcOptions,
};

use super::{
    parse_upgrade_assets_args, run_upgrade_assets_with_backend, AssetArtifactKind,
    AssetUpgradeBackend, DiscoveredAsset, UpgradeAssetsArgs, UpgradeItemOutcome,
};

/// Production upgrade backend delegating to `asset_production_vibe::asset_upgrader`.
#[derive(Clone, Debug)]
pub struct LiveAssetUpgradeBackend {
    pub epistemic: EpistemicUpgradePolicy,
    pub subject_domain: ManifestSubjectDomain,
    pub attach_uncalibrated_mm64_sidecar: bool,
}

impl Default for LiveAssetUpgradeBackend {
    fn default() -> Self {
        Self {
            epistemic: EpistemicUpgradePolicy::honest_m0_provisional(),
            subject_domain: ManifestSubjectDomain::LivingTaxon,
            attach_uncalibrated_mm64_sidecar: false,
        }
    }
}

fn sanitize_slug(rel_path: &str) -> String {
    let mut out = String::with_capacity(rel_path.len());
    for ch in rel_path.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        "asset".to_string()
    } else {
        trimmed.to_string()
    }
}

fn canonical_iri_for(rel_path: &str) -> String {
    format!("https://ns.civics.au/qualiadb/assets/{}", sanitize_slug(rel_path))
}

fn canonical_did_for(rel_path: &str) -> String {
    format!("did:q42:synth-upgrade:{}", sanitize_slug(rel_path))
}

fn repo_root_from_asset(asset: &DiscoveredAsset) -> std::path::PathBuf {
    let depth = asset
        .rel_path
        .replace('\\', "/")
        .split('/')
        .filter(|s| !s.is_empty())
        .count();
    let mut cur = asset.abs_path.as_path();
    for _ in 0..depth {
        if let Some(parent) = cur.parent() {
            cur = parent;
        }
    }
    cur.to_path_buf()
}

impl AssetUpgradeBackend for LiveAssetUpgradeBackend {
    fn upgrade_asset(
        &self,
        asset: &DiscoveredAsset,
        raw_bytes: &[u8],
    ) -> Result<UpgradeItemOutcome, String> {
        use super::discover::{
            find_repo_donor_flora_textures, find_repo_primary_aabb, infer_repo_org_and_slug,
            is_aboveground_flora_lod_10d_rel_path,
        };

        let entity_uri = canonical_iri_for(&asset.rel_path);
        let repo_root = repo_root_from_asset(asset);
        let (inferred_org, repo_slug) =
            infer_repo_org_and_slug(&repo_root, Some(&asset.rel_path));
        let org_effective = inferred_org.or_else(|| {
            Some(match self.subject_domain {
                ManifestSubjectDomain::LivingTaxon => "intenteco".to_string(),
                ManifestSubjectDomain::ManufacturedProperty => "qualia-poiesis".to_string(),
            })
        });
        let repo_m64_dom =
            asset_production_vibe::m64_domain_emitters::classify_m64_entity_domain(
                org_effective.as_deref(),
                Some(&repo_slug),
                None,
                None,
            )
            .ok();
        let is_flora_repo = repo_m64_dom
            == Some(asset_production_vibe::m64_domain_emitters::M64EntityDomain::Flora);
        let strip_static_skeleton =
            asset_production_vibe::m64_domain_emitters::is_static_skeleton_free_domain_or_slug(
                repo_m64_dom,
                Some(&repo_slug),
            );

        match asset.kind {
            AssetArtifactKind::Container10d => {
                let donor_flora_textures = if is_flora_repo
                    && is_aboveground_flora_lod_10d_rel_path(&asset.rel_path)
                {
                    find_repo_donor_flora_textures(&repo_root)
                } else {
                    None
                };
                let opts = Upgrade10dOptions {
                    entity_uri,
                    domain_id: u64::from(self.subject_domain == ManifestSubjectDomain::LivingTaxon),
                    epistemic: self.epistemic.clone(),
                    attach_uncalibrated_mm64_sidecar: self.attach_uncalibrated_mm64_sidecar,
                    donor_flora_textures,
                    seal_txvr_hints: true,
                    strip_skeletal_animation: strip_static_skeleton,
                    strip_offline_authoring_sections: true,
                    ..Upgrade10dOptions::default()
                };
                let res = upgrade_10d_bytes(raw_bytes, &opts)
                    .map_err(|e| format!("upgrade_10d_bytes('{}'): {e}", asset.rel_path))?;
                let transforms = res
                    .audit
                    .transformations
                    .iter()
                    .map(|t| format!("{}:{}", t.rule_id, t.count))
                    .collect();
                Ok(UpgradeItemOutcome {
                    upgraded_bytes: (!res.audit.was_already_canonical).then_some(res.bytes),
                    assigned_maturity_tier: res.audit.assigned_maturity_tier,
                    transformations: transforms,
                })
            }
            AssetArtifactKind::BundleHmc => {
                let fallback_manifest_q42_yaml =
                    std::fs::read(repo_root.join("manifest.q42.yaml")).ok().or_else(|| {
                        let domain_str = match self.subject_domain {
                            ManifestSubjectDomain::LivingTaxon => "biosphere",
                            ManifestSubjectDomain::ManufacturedProperty => "made_world",
                        };
                        Some(format!(
                            "schema: yaml-ld-q42/v2\nid: {repo_slug}\nslug: {repo_slug}\ntitle: {repo_slug}\ndomain: {domain_str}\nlicense_policy: PC-PAYDOWN-1.0\nmaturity_tier: M1\ndct:license: CC-BY-NC-ND-4.0\nmulti_scale_layers:\n  - L0Continuum\n  - L1RigidArticulatedPgaXpbd\n  - L2SoftBodyFluid\n  - L3MolecularChemical\n  - L4CellularBiological\n  - L5EcologicalGeomorphic\n  - L6QuantumPhysics\n"
                        ).into_bytes())
                    });
                let opts = UpgradeHmcOptions {
                    chronicle_did: canonical_did_for(&asset.rel_path),
                    entity_uri,
                    subject_domain: self.subject_domain,
                    epistemic: self.epistemic.clone(),
                    attach_uncalibrated_mm64_sidecar: self.attach_uncalibrated_mm64_sidecar,
                    org_hint: org_effective,
                    repo_slug: Some(repo_slug),
                    fallback_manifest_q42_yaml,
                    ..UpgradeHmcOptions::default()
                };
                let res = upgrade_hmc_bytes(raw_bytes, &opts)
                    .map_err(|e| format!("upgrade_hmc_bytes('{}'): {e}", asset.rel_path))?;
                let transforms = res
                    .audit
                    .transformations
                    .iter()
                    .map(|t| format!("{}:{}", t.rule_id, t.count))
                    .collect();
                Ok(UpgradeItemOutcome {
                    upgraded_bytes: (!res.audit.was_already_canonical).then_some(res.bytes),
                    assigned_maturity_tier: res.audit.assigned_maturity_tier,
                    transformations: transforms,
                })
            }
            AssetArtifactKind::M64 => {
                let expected_domain =
                    asset_production_vibe::m64_domain_emitters::classify_m64_entity_domain(
                        org_effective.as_deref(),
                        Some(&repo_slug),
                        None,
                        None,
                    )?;
                if asset_production_vibe::m64_domain_emitters::validate_domain_m64_bytes(
                    raw_bytes,
                    Some(expected_domain),
                )
                .is_ok()
                {
                    return Ok(UpgradeItemOutcome {
                        upgraded_bytes: None,
                        assigned_maturity_tier: self
                            .epistemic
                            .requested_maturity
                            .as_canonical_tag()
                            .into(),
                        transformations: Vec::new(),
                    });
                }
                let (aabb_min, aabb_max) = find_repo_primary_aabb(&repo_root);
                let rebuilt =
                    asset_production_vibe::m64_domain_emitters::regenerate_domain_m64_bytes(
                        expected_domain,
                        &repo_slug,
                        org_effective.as_deref(),
                        aabb_min,
                        aabb_max,
                    )?;
                Ok(UpgradeItemOutcome {
                    upgraded_bytes: Some(rebuilt),
                    assigned_maturity_tier: self
                        .epistemic
                        .requested_maturity
                        .as_canonical_tag()
                        .into(),
                    transformations: vec![format!(
                        "M64-DOMAIN-REGENERATE:{}:1",
                        expected_domain.mode_tag()
                    )],
                })
            }
            AssetArtifactKind::ManifestQ42Yaml | AssetArtifactKind::OntologyN3 => {
                let text = std::str::from_utf8(raw_bytes)
                    .map_err(|e| format!("non-UTF-8 manifest '{}': {e}", asset.rel_path))?;
                let fmt = ManifestFormat::from_path(Path::new(&asset.rel_path))
                    .unwrap_or(if asset.kind == AssetArtifactKind::OntologyN3 {
                        ManifestFormat::N3
                    } else {
                        ManifestFormat::Q42Yaml
                    });
                let opts = ManifestUpgradeOptions {
                    format: fmt,
                    subject_domain: self.subject_domain,
                    epistemic: self.epistemic.clone(),
                    subject_iri: entity_uri,
                    ..ManifestUpgradeOptions::default()
                };
                let res = upgrade_manifest_text(text, &opts)
                    .map_err(|e| format!("upgrade_manifest_text('{}'): {e}", asset.rel_path))?;
                let transforms = res
                    .audit
                    .transformations
                    .iter()
                    .map(|t| format!("{}:{}", t.rule_id, t.count))
                    .collect();
                Ok(UpgradeItemOutcome {
                    upgraded_bytes: (!res.audit.was_already_canonical)
                        .then_some(res.text.into_bytes()),
                    assigned_maturity_tier: res.audit.assigned_maturity_tier,
                    transformations: transforms,
                })
            }
            AssetArtifactKind::VibeScript => Ok(UpgradeItemOutcome {
                upgraded_bytes: None,
                assigned_maturity_tier: self.epistemic.requested_maturity.as_canonical_tag().into(),
                transformations: asset.reasons.clone(),
            }),
        }
    }
}

/// CLI handler invoked by `synth upgrade-assets ...`.
pub fn run_upgrade_assets_cli(args: &[String]) -> Result<(), String> {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{}", UpgradeAssetsArgs::help_text());
        return Ok(());
    }
    let parsed = parse_upgrade_assets_args(args)?;
    let backend = LiveAssetUpgradeBackend {
        subject_domain: parsed.subject_domain,
        ..LiveAssetUpgradeBackend::default()
    };
    let summary = run_upgrade_assets_with_backend(&parsed, &backend)?;
    let json = serde_json::to_string_pretty(&summary)
        .map_err(|e| format!("Failed serializing migration summary: {e}"))?;
    println!("{json}");
    if summary.failed_count > 0 {
        return Err(format!(
            "upgrade-assets completed with {} failed asset(s)",
            summary.failed_count
        ));
    }
    Ok(())
}
