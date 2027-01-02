//! Unit & adversarial regression tests for `synth upgrade-assets` (`WP-SOTA-23` Phase 1b).
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use qualia_core_db::bundle::{
    BundleWriter, CommonsMaturityTier, OntologicalEntityRecord, OntologicalIndex, TierChunkEntry,
};

use super::*;

struct UpgradeTempDir(PathBuf);

impl UpgradeTempDir {
    fn new(label: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "synth-wp23-upgrade-{label}-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for UpgradeTempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn build_canonical_hmc_bytes(include_svt_entry: bool) -> Vec<u8> {
    let mut writer = BundleWriter::new().with_page_align_4096(true);
    let (key, bytes) = if include_svt_entry {
        ("textures/svt/aabbccdd.ktx2", b"KTX2-svt-stub-bytes-for-test".to_vec())
    } else {
        // Legacy un-keyed KTX2 path whose bytes contain literal "textures/svt/" decoy text.
        ("textures/albedo.ktx2", b"decoy-not-an-svt-key textures/svt/fake.ktx2".to_vec())
    };
    writer.add_file(key, "image/ktx2", bytes.clone(), None).unwrap();
    if include_svt_entry {
        writer
            .add_file(
                "manifest.q42.yaml",
                "manifest",
                b"schema: yaml-ld-q42/v2\nlicense_policy: PC-PAYDOWN-1.0\nmaturity_tier: M0\n".to_vec(),
                None,
            )
            .unwrap();
    }
    let planned = writer.planned_entries().unwrap();
    let chunk = planned.iter().find(|e| e.key == key).unwrap();
    let mut index = OntologicalIndex::new(
        "did:q42:test:upgrade-assets-canonical",
        CommonsMaturityTier::M0AgentSeededProvisionalSketch,
    );
    index.attested_solely_by_probabilistic_agent = true;
    index.entities.push(OntologicalEntityRecord {
        uri: "urn:qualia:entity:test-river".into(),
        kind: "STEM-E".into(),
        scale_min_m: 1.0,
        scale_max_m: 100.0,
        cohort_ids: Vec::new(),
    });
    index.tier_chunk_table.push(TierChunkEntry {
        uri: "urn:qualia:entity:test-river".into(),
        tier: 0,
        entry_key: chunk.key.clone(),
        byte_offset: chunk.offset,
        byte_length: chunk.length,
        sha256_hex: sha256_hex(&bytes),
    });
    writer.add_ontological_index(&index).unwrap();
    writer.build().unwrap()
}

fn build_legacy_unaligned_hmc_bytes() -> Vec<u8> {
    let mut writer = BundleWriter::new();
    writer
        .add_file("outputs/legacy.10d", "10d", b"10d\0dummy".to_vec(), None)
        .unwrap();
    writer.build().unwrap()
}

struct StubUpgradeBackend {
    canonical_hmc: Vec<u8>,
    emit_broken_hmc: bool,
}

impl AssetUpgradeBackend for StubUpgradeBackend {
    fn upgrade_asset(
        &self,
        asset: &DiscoveredAsset,
        raw_bytes: &[u8],
    ) -> Result<UpgradeItemOutcome, String> {
        match asset.kind {
            AssetArtifactKind::BundleHmc => {
                let bytes = if self.emit_broken_hmc {
                    build_legacy_unaligned_hmc_bytes()
                } else {
                    self.canonical_hmc.clone()
                };
                Ok(UpgradeItemOutcome {
                    upgraded_bytes: Some(bytes),
                    assigned_maturity_tier: "M0".into(),
                    transformations: vec!["qbdl_4kb_and_ontological_index".into()],
                })
            }
            AssetArtifactKind::ManifestQ42Yaml => {
                let mut text = String::from_utf8_lossy(raw_bytes).into_owned();
                text.push_str("\nlicense_policy: PC-PAYDOWN-1.0\nmaturity_tier: M0\n");
                Ok(UpgradeItemOutcome {
                    upgraded_bytes: Some(text.into_bytes()),
                    assigned_maturity_tier: "M0".into(),
                    transformations: vec!["add_pc_paydown_and_m0".into()],
                })
            }
            _ => Ok(UpgradeItemOutcome {
                upgraded_bytes: None,
                assigned_maturity_tier: "M0".into(),
                transformations: Vec::new(),
            }),
        }
    }
}

#[test]
fn cli_arg_parser_validates_flags_and_rejects_nested_or_enclosing_paths() {
    let argv: Vec<String> = [
        "--root", "/tmp/repo",
        "--dry-run",
        "--archive-dir", "/tmp/archive",
        "--exclude-glob", "custom/**",
        "--report-json", "/tmp/report.json",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let parsed = parse_upgrade_assets_args(&argv).unwrap();
    assert_eq!(parsed.root, PathBuf::from("/tmp/repo"));
    assert!(parsed.dry_run);
    assert_eq!(parsed.archive_dir, Some(PathBuf::from("/tmp/archive")));
    assert_eq!(parsed.exclude_globs, vec!["custom/**"]);
    assert_eq!(parsed.report_json, Some(PathBuf::from("/tmp/report.json")));

    assert!(parse_upgrade_assets_args(&["--dry-run".into()]).is_err());
    assert!(parse_upgrade_assets_args(&["--root".into(), "/tmp/r".into(), "--bogus".into()]).is_err());
    // Equal, nested, and enclosing --archive-dir all fail closed.
    assert!(parse_upgrade_assets_args(&[
        "--root".into(), "/tmp/repo".into(), "--archive-dir".into(), "/tmp/repo".into()
    ]).is_err());
    assert!(parse_upgrade_assets_args(&[
        "--root".into(), "/tmp/repo".into(), "--archive-dir".into(), "/tmp/repo/backups".into()
    ]).is_err());
    assert!(parse_upgrade_assets_args(&[
        "--root".into(), "/tmp/repo/sub".into(), "--archive-dir".into(), "/tmp/repo".into()
    ]).is_err());
    // Report JSON inside root or archive fails closed.
    assert!(parse_upgrade_assets_args(&[
        "--root".into(), "/tmp/repo".into(), "--report-json".into(), "/tmp/repo/out.json".into()
    ]).is_err());
}

#[test]
fn polynomial_glob_matches_handles_repeated_doublestars_and_backslashes() {
    assert!(is_excluded_path("docs/qa/implementation-2026-10-27/a.hmc", &[]));
    assert!(is_excluded_path("docs\\qa\\implementation-2026-10-27\\a.hmc", &[]));
    assert!(is_excluded_path("docs/production-core/evidence/attributed-handoff-smoke/fixture.hmc", &[]));
    assert!(is_excluded_path("crates/vibe/fixtures/n9_3d_scene.vibe", &[]));
    assert!(is_excluded_path("core-ontologies/un-instruments/crpd.n3", &[]));
    assert!(is_excluded_path("core-ontologies/regional/commonwealth-charter.n3", &[]));
    assert!(glob_matches("custom\\**\\*.10d", "custom/nested/deep/a.10d"));
    assert!(!is_excluded_path("dist/cotter-bend-river.hmc", &[]));

    // Pathological repeated `**` pattern must finish in polynomial time (no exponential blowup).
    let dos_pat = "**/**/**/**/**/**/**/**/**/**/**/**/**/**/**/target_never_matches.10d";
    let long_path = "a/b/c/d/e/f/g/h/i/j/k/l/m/n/o/p/q/r/s/t/u/v/w/x/y/z/other.10d";
    assert!(!glob_matches(dos_pat, long_path));
}

#[test]
fn pre_mutation_collision_and_structural_hmc_check_work_fail_closed() {
    let dir = UpgradeTempDir::new("pre-mutation-and-structural");
    let repo = dir.path().join("repo");
    fs::create_dir_all(repo.join("dist")).unwrap();
    let original_yaml = b"name: untouched-on-collision\n";
    fs::write(repo.join("manifest.q42.yaml"), original_yaml).unwrap();

    // Direct struct construction bypassing CLI parser with nested archive or report inside root
    // must STILL fail BEFORE any asset is mutated.
    let backend = StubUpgradeBackend {
        canonical_hmc: build_canonical_hmc_bytes(true),
        emit_broken_hmc: false,
    };
    let nested_arch_args = UpgradeAssetsArgs {
        root: repo.clone(),
        dry_run: false,
        subject_domain: ManifestSubjectDomain::LivingTaxon,
        archive_dir: Some(repo.join("nested_archive")),
        exclude_globs: Vec::new(),
        report_json: None,
        max_index_bytes: DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES,
    };
    assert!(run_upgrade_assets_with_backend(&nested_arch_args, &backend).is_err());
    assert_eq!(fs::read(repo.join("manifest.q42.yaml")).unwrap(), original_yaml);

    let report_in_root_args = UpgradeAssetsArgs {
        root: repo.clone(),
        dry_run: false,
        subject_domain: ManifestSubjectDomain::LivingTaxon,
        archive_dir: None,
        exclude_globs: Vec::new(),
        report_json: Some(repo.join("dist/report.json")),
        max_index_bytes: DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES,
    };
    assert!(run_upgrade_assets_with_backend(&report_in_root_args, &backend).is_err());
    assert_eq!(fs::read(repo.join("manifest.q42.yaml")).unwrap(), original_yaml);

    // Structural HMC inspection: un-keyed .ktx2 entry containing decoy "textures/svt/" bytes
    // must still be classified as NeedsUpgrade via BundleReader directory keys.
    let decoy_hmc = build_canonical_hmc_bytes(false);
    fs::write(repo.join("dist/decoy.hmc"), &decoy_hmc).unwrap();
    let discovered =
        discover_and_classify_repo(&repo, &[], DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES).unwrap();
    let decoy = discovered.iter().find(|d| d.rel_path == "dist/decoy.hmc").unwrap();
    assert_eq!(decoy.state, AssetAuditState::NeedsUpgrade);
    assert!(decoy.reasons.iter().any(|r| r == "legacy_unkeyed_ktx2_texture"));
}

#[cfg(unix)]
#[test]
fn discovery_skips_cyclic_and_external_symlinks_without_following() {
    use std::os::unix::fs::symlink;

    let dir = UpgradeTempDir::new("symlink-safety");
    let repo = dir.path().join("repo");
    let outside = dir.path().join("outside");
    fs::create_dir_all(repo.join("sub")).unwrap();
    fs::create_dir_all(&outside).unwrap();

    fs::write(repo.join("manifest.q42.yaml"), b"name: real\n").unwrap();
    let ext_secret = outside.join("external.q42.yaml");
    fs::write(&ext_secret, b"name: outside-secret\n").unwrap();

    symlink(&repo, repo.join("sub/loop_to_root")).unwrap();
    symlink(&ext_secret, repo.join("sub/external_link.q42.yaml")).unwrap();

    let discovered =
        discover_and_classify_repo(&repo, &[], DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES).unwrap();
    assert_eq!(discovered.len(), 1);
    assert_eq!(discovered[0].rel_path, "manifest.q42.yaml");
}

#[test]
fn dry_run_leaves_repo_untouched_and_real_run_archives_upgrades_and_rolls_back_on_bad_hmc() {
    let dir = UpgradeTempDir::new("batch-migration");
    let repo = dir.path().join("repo");
    let archive = dir.path().join("archive");
    let report = dir.path().join("migration-summary.json");
    fs::create_dir_all(repo.join("dist")).unwrap();
    fs::create_dir_all(repo.join("docs/qa/evidence")).unwrap();

    let legacy_hmc = build_legacy_unaligned_hmc_bytes();
    let canonical_hmc = build_canonical_hmc_bytes(true);
    fs::write(repo.join("dist/legacy.hmc"), &legacy_hmc).unwrap();
    fs::write(repo.join("dist/already_ok.hmc"), &canonical_hmc).unwrap();
    fs::write(repo.join("manifest.q42.yaml"), b"name: sample-env\n").unwrap();
    fs::write(repo.join("docs/qa/evidence/fixture.hmc"), &legacy_hmc).unwrap();

    let backend =
        StubUpgradeBackend { canonical_hmc: canonical_hmc.clone(), emit_broken_hmc: false };
    let dry_args = UpgradeAssetsArgs {
        root: repo.clone(),
        dry_run: true,
        subject_domain: ManifestSubjectDomain::LivingTaxon,
        archive_dir: Some(archive.clone()),
        exclude_globs: Vec::new(),
        report_json: Some(report.clone()),
        max_index_bytes: DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES,
    };
    let dry = run_upgrade_assets_with_backend(&dry_args, &backend).unwrap();
    assert_eq!((dry.total_discovered, dry.up_to_date_count, dry.needs_upgrade_count, dry.excluded_count), (4, 1, 2, 1));
    assert!(!archive.exists());

    let live_args = UpgradeAssetsArgs { dry_run: false, ..dry_args };
    let live = run_upgrade_assets_with_backend(&live_args, &backend).unwrap();
    assert_eq!((live.upgraded_count, live.excluded_count, live.failed_count), (2, 1, 0));
    let hmc_entry = live.entries.iter().find(|e| e.rel_path == "dist/legacy.hmc").unwrap();
    assert_eq!(hmc_entry.post_hmc_verified, Some(true));
    let qar_bytes = fs::read(archive.join("dist/legacy.hmc.qar")).unwrap();
    assert_eq!(&qar_bytes[0..4], &QAR_BACKUP_MAGIC);
    assert_eq!(&qar_bytes[48..], legacy_hmc.as_slice());
    assert_eq!(fs::read(repo.join("docs/qa/evidence/fixture.hmc")).unwrap(), legacy_hmc);

    // Broken HMC post-verify failure rolls back original bytes atomically.
    let rb_repo = dir.path().join("rb_repo");
    fs::create_dir_all(&rb_repo).unwrap();
    fs::write(rb_repo.join("broken.hmc"), &legacy_hmc).unwrap();
    let broken_backend = StubUpgradeBackend { canonical_hmc, emit_broken_hmc: true };
    let rb_summary = run_upgrade_assets_with_backend(
        &UpgradeAssetsArgs {
            root: rb_repo.clone(),
            dry_run: false,
            subject_domain: ManifestSubjectDomain::LivingTaxon,
            archive_dir: None,
            exclude_globs: Vec::new(),
            report_json: None,
            max_index_bytes: DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES,
        },
        &broken_backend,
    )
    .unwrap();
    assert_eq!(rb_summary.failed_count, 1);
    assert_eq!(rb_summary.entries[0].outcome, "post_verify_failed_rolled_back");
    assert_eq!(fs::read(rb_repo.join("broken.hmc")).unwrap(), legacy_hmc);
}

fn build_real_legacy_mat4_10d() -> Vec<u8> {
    use qualia_core_db::container_10d::{attach_material_section, MaterialRecord, SubmeshRange};
    use qualia_core_db::render::assets::Mesh;
    use qualia_core_db::render::compile_10d::compile_mesh_to_10d;

    let mesh = Mesh {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.5, 1.0, 0.0], [0.5, 0.5, 1.0]],
        triangles: vec![[0, 1, 2], [0, 1, 3], [1, 2, 3], [2, 0, 3]],
        min: [0.0, 0.0, 0.0],
        max: [1.0, 1.0, 1.0],
    };
    let raw = compile_mesh_to_10d(&mesh).unwrap();
    let mut mat = MaterialRecord::legacy_default();
    mat.id = 7;
    mat.base_color = [0.25, 0.55, 0.30, 1.0];
    mat.roughness = 0.7;
    let range = SubmeshRange { first_index: 0, index_count: 12, material_id: 7, semantic_id: 0 };
    attach_material_section(&raw, &[mat], &[range], 12).unwrap()
}

#[test]
fn live_backend_upgrades_10d_hmc_q42_yaml_and_preserves_excluded_fixture() {
    let dir = UpgradeTempDir::new("live-backend-e2e");
    let repo = dir.path().join("repo");
    let archive = dir.path().join("archive");
    let report = dir.path().join("live-summary.json");
    fs::create_dir_all(repo.join("dist")).unwrap();
    fs::create_dir_all(repo.join("docs/qa")).unwrap();

    let legacy_10d = build_real_legacy_mat4_10d();
    let mut hmc_writer = BundleWriter::new();
    hmc_writer.add_file("outputs/specimen.10d", "10d", legacy_10d.clone(), None).unwrap();
    let legacy_hmc = hmc_writer.build().unwrap();
    let legacy_yaml = b"name: cotter-specimen\nnamespace: https://qualiadb.org/ns/specimen#\n";

    fs::write(repo.join("dist/specimen.10d"), &legacy_10d).unwrap();
    fs::write(repo.join("dist/specimen.hmc"), &legacy_hmc).unwrap();
    fs::write(repo.join("manifest.q42.yaml"), legacy_yaml).unwrap();
    fs::write(repo.join("docs/qa/fixture.10d"), &legacy_10d).unwrap();

    let args = UpgradeAssetsArgs {
        root: repo.clone(),
        dry_run: false,
        subject_domain: ManifestSubjectDomain::LivingTaxon,
        archive_dir: Some(archive.clone()),
        exclude_globs: Vec::new(),
        report_json: Some(report.clone()),
        max_index_bytes: DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES,
    };
    let backend = LiveAssetUpgradeBackend::default();
    let summary = run_upgrade_assets_with_backend(&args, &backend).unwrap();
    assert_eq!(summary.total_discovered, 4);
    assert_eq!(summary.upgraded_count, 3);
    assert_eq!(summary.excluded_count, 1);
    assert_eq!(summary.failed_count, 0);

    let hmc_entry = summary.entries.iter().find(|e| e.rel_path == "dist/specimen.hmc").unwrap();
    assert_eq!(hmc_entry.outcome, "upgraded");
    assert_eq!(hmc_entry.post_hmc_verified, Some(true));

    // All 3 upgraded files have intact QAR backups containing exact pre-upgrade bytes.
    for (rel, orig) in [
        ("dist/specimen.10d", legacy_10d.as_slice()),
        ("dist/specimen.hmc", legacy_hmc.as_slice()),
        ("manifest.q42.yaml", legacy_yaml.as_slice()),
    ] {
        let qar = fs::read(archive.join(format!("{rel}.qar"))).unwrap();
        assert_eq!(&qar[0..4], &QAR_BACKUP_MAGIC);
        assert_eq!(&qar[48..], orig);
    }

    // Excluded QA fixture remains byte-identical.
    assert_eq!(fs::read(repo.join("docs/qa/fixture.10d")).unwrap(), legacy_10d);

    // Re-scanning after LiveAssetUpgradeBackend classifies all 3 upgraded assets as UpToDate!
    let rescan = discover_and_classify_repo(&repo, &[], DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES).unwrap();
    for rel in ["dist/specimen.10d", "dist/specimen.hmc", "manifest.q42.yaml"] {
        let item = rescan.iter().find(|d| d.rel_path == rel).unwrap();
        assert_eq!(item.state, AssetAuditState::UpToDate, "expected {rel} UpToDate, got {:?}", item.reasons);
    }
    let qa = rescan.iter().find(|d| d.rel_path == "docs/qa/fixture.10d").unwrap();
    assert_eq!(qa.state, AssetAuditState::ExcludedFixtureOrPrimaryText);
}

#[test]
fn parse_subject_domain_accepts_both_domains_and_rejects_unknown() {
    let dir = UpgradeTempDir::new("subject-domain-parse");
    let root = dir.path().display().to_string();

    let default_parsed = parse_upgrade_assets_args(&["--root".into(), root.clone()]).unwrap();
    assert_eq!(default_parsed.subject_domain, ManifestSubjectDomain::LivingTaxon);

    let manufactured = parse_upgrade_assets_args(&[
        "--root".into(),
        root.clone(),
        "--subject-domain".into(),
        "manufactured-property".into(),
    ])
    .unwrap();
    assert_eq!(manufactured.subject_domain, ManifestSubjectDomain::ManufacturedProperty);

    let stem = parse_upgrade_assets_args(&[
        "--root".into(),
        root.clone(),
        "--subject-domain".into(),
        "stem-e".into(),
    ])
    .unwrap();
    assert_eq!(stem.subject_domain, ManifestSubjectDomain::LivingTaxon);

    assert!(parse_upgrade_assets_args(&[
        "--root".into(),
        root,
        "--subject-domain".into(),
        "digital-twin".into(),
    ])
    .is_err());
}

#[test]
fn stale_ontological_index_classifies_as_needs_upgrade_while_corrupt_hmc_is_parse_error() {
    let dir = UpgradeTempDir::new("stale-ontological-index");
    let repo = dir.path().join("repo");
    fs::create_dir_all(repo.join("dist")).unwrap();

    let payload = b"KTX2-svt-stub-bytes-for-stale-index-test".to_vec();
    let mut writer = BundleWriter::new().with_page_align_4096(true);
    writer
        .add_file("textures/svt/aabbccdd.ktx2", "image/ktx2", payload.clone(), None)
        .unwrap();
    let planned = writer.planned_entries().unwrap();
    let chunk = &planned[0];
    let mut idx = OntologicalIndex::new(
        "did:q42:test:stale-index",
        CommonsMaturityTier::M0AgentSeededProvisionalSketch,
    );
    idx.entities.push(OntologicalEntityRecord {
        uri: "urn:qualia:entity:stale-test".into(),
        kind: "STEM-E".into(),
        scale_min_m: 1.0,
        scale_max_m: 10.0,
        cohort_ids: Vec::new(),
    });
    idx.tier_chunk_table.push(TierChunkEntry {
        uri: "urn:qualia:entity:stale-test".into(),
        tier: 0,
        entry_key: chunk.key.clone(),
        byte_offset: chunk.offset.saturating_add(4096),
        byte_length: chunk.length.saturating_add(64),
        sha256_hex: sha256_hex(&payload),
    });
    let stale_cbor = idx.encode_to_cbor().unwrap();
    writer
        .add_file(
            qualia_core_db::bundle::ONTOLOGICAL_INDEX_ENTRY_KEY,
            "ontological_index",
            stale_cbor,
            None,
        )
        .unwrap();
    fs::write(repo.join("dist/stale.hmc"), writer.build().unwrap()).unwrap();
    fs::write(repo.join("dist/corrupt.hmc"), b"NOT_A_VALID_QBDL_OR_ZIP_BUNDLE").unwrap();

    let discovered =
        discover_and_classify_repo(&repo, &[], DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES).unwrap();
    let stale = discovered.iter().find(|d| d.rel_path == "dist/stale.hmc").unwrap();
    assert_eq!(stale.state, AssetAuditState::NeedsUpgrade);
    assert!(stale.reasons.iter().any(|r| r.starts_with("stale_ontological_index:")));

    let corrupt = discovered.iter().find(|d| d.rel_path == "dist/corrupt.hmc").unwrap();
    assert_eq!(corrupt.state, AssetAuditState::ParseError);
}

