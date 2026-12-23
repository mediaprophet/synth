//! `WP-SOTA-23` Phase 1b: `synth upgrade-assets` CLI Argument Parser, Batch Repo Migration
//! Runner, Provisional `.qar` Cold-Backup Archiver, Post-Upgrade `OntologicalIndex`
//! Verification Hook, and JSON `RepoMigrationSummary` Writer.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

pub mod discover;
pub mod live_backend;

#[cfg(test)]
mod tests;

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::production::{
    verify_hmc_ontological_index_file_if_present, DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES,
};

pub use discover::{
    discover_and_classify_repo, glob_matches, is_excluded_path, normalize_with_deepest_ancestor,
    paths_overlap, sha256_hex, AssetArtifactKind, AssetAuditState, DiscoveredAsset,
    DEFAULT_EXCLUDE_GLOBS,
};
pub use live_backend::{run_upgrade_assets_cli, LiveAssetUpgradeBackend};

pub const UPGRADE_SUMMARY_SCHEMA: &str = "qualia.synth.upgrade-assets.summary/v1";
/// Provisional pre-upgrade backup envelope magic (`4 B "QAR\0" + 4 B u32 LE version=1 +
/// 32 B SHA-256 + 8 B u64 LE original_len + raw original bytes`), distinct from full
/// page-aligned `qap-compiler` `.qar` archive containers.
pub const QAR_BACKUP_MAGIC: [u8; 4] = *b"QAR\0";

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

use asset_production_vibe::asset_upgrader::ManifestSubjectDomain;

/// Parsed CLI options for `synth upgrade-assets`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpgradeAssetsArgs {
    pub root: PathBuf,
    pub dry_run: bool,
    pub subject_domain: ManifestSubjectDomain,
    pub archive_dir: Option<PathBuf>,
    pub exclude_globs: Vec<String>,
    pub report_json: Option<PathBuf>,
    pub max_index_bytes: u64,
}

impl UpgradeAssetsArgs {
    pub fn help_text() -> &'static str {
        "Usage: synth upgrade-assets --root <DIR> [--dry-run] [--subject-domain <living-taxon|manufactured-property>] [--archive-dir <DIR>] [--exclude-glob <GLOB>]... [--report-json <FILE>]"
    }
}

/// Parse a CLI `--subject-domain` token into [`ManifestSubjectDomain`].
pub fn parse_subject_domain(raw: &str) -> Result<ManifestSubjectDomain, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "living-taxon" | "living_taxon" | "stem-e" | "stem_e" => {
            Ok(ManifestSubjectDomain::LivingTaxon)
        }
        "manufactured-property" | "manufactured_property" | "engineered-twin"
        | "engineered_twin" => Ok(ManifestSubjectDomain::ManufacturedProperty),
        other => Err(format!(
            "Unknown --subject-domain '{other}'. Expected 'living-taxon' or 'manufactured-property'."
        )),
    }
}

/// Fail-closed CLI parser for `synth upgrade-assets`.
pub fn parse_upgrade_assets_args(args: &[String]) -> Result<UpgradeAssetsArgs, String> {
    let (mut root, mut dry_run, mut subject_domain, mut archive_dir, mut exclude_globs, mut report_json) =
        (None, false, ManifestSubjectDomain::LivingTaxon, None, Vec::new(), None);
    let mut i = 0usize;
    while i < args.len() {
        let next_val = |idx: usize, flag: &str| -> Result<&String, String> {
            let v = args.get(idx + 1).ok_or_else(|| format!("{flag} requires a value"))?;
            if v.trim().is_empty() {
                return Err(format!("{flag} value must be non-empty"));
            }
            Ok(v)
        };
        match args[i].as_str() {
            "--root" => { root = Some(PathBuf::from(next_val(i, "--root")?)); i += 2; }
            "--dry-run" => { dry_run = true; i += 1; }
            "--subject-domain" => {
                subject_domain = parse_subject_domain(next_val(i, "--subject-domain")?)?;
                i += 2;
            }
            "--archive-dir" => { archive_dir = Some(PathBuf::from(next_val(i, "--archive-dir")?)); i += 2; }
            "--exclude-glob" => { exclude_globs.push(next_val(i, "--exclude-glob")?.clone()); i += 2; }
            "--report-json" => { report_json = Some(PathBuf::from(next_val(i, "--report-json")?)); i += 2; }
            other => {
                return Err(format!(
                    "Unknown upgrade-assets flag '{other}'. {}",
                    UpgradeAssetsArgs::help_text()
                ));
            }
        }
    }
    let root = root.ok_or_else(|| {
        format!("Missing required --root <DIR>. {}", UpgradeAssetsArgs::help_text())
    })?;
    let parsed = UpgradeAssetsArgs {
        root,
        dry_run,
        subject_domain,
        archive_dir,
        exclude_globs,
        report_json,
        max_index_bytes: DEFAULT_ONTOLOGICAL_INDEX_MAX_BYTES,
    };
    validate_args_path_isolation(&parsed)?;
    Ok(parsed)
}

/// Pre-mutation fail-closed path isolation: rejects equal, nested, or enclosing `--archive-dir`
/// and `--report-json` paths relative to `--root` (canonicalizing the deepest existing ancestor).
pub fn validate_args_path_isolation(args: &UpgradeAssetsArgs) -> Result<(), String> {
    if let Some(ref arch) = args.archive_dir {
        if paths_overlap(&args.root, arch) {
            return Err(
                "--archive-dir must not equal, sit inside, or enclose --root".into(),
            );
        }
    }
    if let Some(ref rep) = args.report_json {
        if paths_overlap(&args.root, rep) {
            return Err(
                "--report-json must not equal, sit inside, or enclose --root".into(),
            );
        }
        if let Some(ref arch) = args.archive_dir {
            if paths_overlap(arch, rep) {
                return Err(
                    "--report-json must not equal, sit inside, or enclose --archive-dir".into(),
                );
            }
        }
    }
    Ok(())
}

/// Output produced by an [`AssetUpgradeBackend`] for one eligible asset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpgradeItemOutcome {
    pub upgraded_bytes: Option<Vec<u8>>,
    pub assigned_maturity_tier: String,
    pub transformations: Vec<String>,
}

/// Pluggable backend seam binding `asset_production_vibe::asset_upgrader` (or dry-run / test doubles).
pub trait AssetUpgradeBackend {
    fn upgrade_asset(
        &self,
        asset: &DiscoveredAsset,
        raw_bytes: &[u8],
    ) -> Result<UpgradeItemOutcome, String>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DryRunInspectBackend;

impl AssetUpgradeBackend for DryRunInspectBackend {
    fn upgrade_asset(
        &self,
        asset: &DiscoveredAsset,
        _raw_bytes: &[u8],
    ) -> Result<UpgradeItemOutcome, String> {
        Ok(UpgradeItemOutcome {
            upgraded_bytes: None,
            assigned_maturity_tier: "M0".into(),
            transformations: asset.reasons.clone(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetMigrationEntry {
    pub rel_path: String,
    pub kind: AssetArtifactKind,
    pub initial_state: AssetAuditState,
    pub outcome: String,
    pub pre_sha256_hex: String,
    pub post_sha256_hex: String,
    pub assigned_maturity_tier: Option<String>,
    pub archive_backup_path: Option<String>,
    pub post_hmc_verified: Option<bool>,
    pub transformations: Vec<String>,
    pub error: Option<String>,
}

impl AssetMigrationEntry {
    fn unchanged(
        asset: &DiscoveredAsset,
        outcome: &str,
        transforms: Vec<String>,
        error: Option<String>,
    ) -> Self {
        Self {
            rel_path: asset.rel_path.clone(),
            kind: asset.kind,
            initial_state: asset.state,
            outcome: outcome.into(),
            pre_sha256_hex: asset.sha256_hex.clone(),
            post_sha256_hex: asset.sha256_hex.clone(),
            assigned_maturity_tier: None,
            archive_backup_path: None,
            post_hmc_verified: None,
            transformations: transforms,
            error,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoMigrationSummary {
    pub schema: String,
    pub root: String,
    pub dry_run: bool,
    pub total_discovered: usize,
    pub up_to_date_count: usize,
    pub needs_upgrade_count: usize,
    pub upgraded_count: usize,
    pub excluded_count: usize,
    pub failed_count: usize,
    pub entries: Vec<AssetMigrationEntry>,
}

/// Run batch migration over `args.root` using `backend`, enforcing pre-mutation path isolation,
/// `--dry-run`, `.qar` archival, fail-closed post-upgrade `.hmc` verification, and atomic JSON output.
pub fn run_upgrade_assets_with_backend(
    args: &UpgradeAssetsArgs,
    backend: &dyn AssetUpgradeBackend,
) -> Result<RepoMigrationSummary, String> {
    validate_args_path_isolation(args)?;
    let discovered =
        discover_and_classify_repo(&args.root, &args.exclude_globs, args.max_index_bytes)?;
    if let Some(ref report_path) = args.report_json {
        if discovered.iter().any(|d| paths_overlap(&d.abs_path, report_path)) {
            return Err("--report-json path collides with a discovered repository asset".into());
        }
    }

    let mut summary = RepoMigrationSummary {
        schema: UPGRADE_SUMMARY_SCHEMA.into(),
        root: args.root.display().to_string(),
        dry_run: args.dry_run,
        total_discovered: discovered.len(),
        up_to_date_count: 0,
        needs_upgrade_count: 0,
        upgraded_count: 0,
        excluded_count: 0,
        failed_count: 0,
        entries: Vec::with_capacity(discovered.len()),
    };
    for asset in &discovered {
        let entry = match asset.state {
            AssetAuditState::ExcludedFixtureOrPrimaryText => {
                summary.excluded_count += 1;
                AssetMigrationEntry::unchanged(
                    asset,
                    "excluded_untouched",
                    asset.reasons.clone(),
                    None,
                )
            }
            AssetAuditState::UpToDate => {
                summary.up_to_date_count += 1;
                AssetMigrationEntry::unchanged(asset, "already_canonical", Vec::new(), None)
            }
            AssetAuditState::ParseError => {
                summary.failed_count += 1;
                AssetMigrationEntry::unchanged(
                    asset,
                    "parse_error",
                    Vec::new(),
                    Some(asset.reasons.join("; ")),
                )
            }
            AssetAuditState::NeedsUpgrade => {
                summary.needs_upgrade_count += 1;
                let e = process_upgradeable_asset(args, backend, asset);
                if e.error.is_some() {
                    summary.failed_count += 1;
                } else if e.outcome == "upgraded" {
                    summary.upgraded_count += 1;
                }
                e
            }
        };
        summary.entries.push(entry);
    }
    if let Some(ref report_path) = args.report_json {
        let json = serde_json::to_vec_pretty(&summary)
            .map_err(|e| format!("Failed serializing RepoMigrationSummary: {e}"))?;
        atomic_write_bytes(report_path, &json)?;
    }
    Ok(summary)
}

fn process_upgradeable_asset(
    args: &UpgradeAssetsArgs,
    backend: &dyn AssetUpgradeBackend,
    asset: &DiscoveredAsset,
) -> AssetMigrationEntry {
    let raw = match fs::read(&asset.abs_path) {
        Ok(b) => b,
        Err(e) => {
            return AssetMigrationEntry::unchanged(asset, "io_error", Vec::new(), Some(e.to_string()));
        }
    };
    if args.dry_run {
        let mut entry =
            AssetMigrationEntry::unchanged(asset, "dry_run_planned", asset.reasons.clone(), None);
        entry.assigned_maturity_tier = Some("M0".into());
        return entry;
    }
    let outcome = match backend.upgrade_asset(asset, &raw) {
        Ok(o) => o,
        Err(e) => return AssetMigrationEntry::unchanged(asset, "upgrade_failed", Vec::new(), Some(e)),
    };
    let Some(new_bytes) = outcome.upgraded_bytes else {
        let mut entry =
            AssetMigrationEntry::unchanged(asset, "no_op", outcome.transformations, None);
        entry.assigned_maturity_tier = Some(outcome.assigned_maturity_tier);
        return entry;
    };
    let archive_backup_path = match &args.archive_dir {
        Some(arch_root) => match write_qar_backup(arch_root, &asset.rel_path, &raw) {
            Ok(p) => Some(p.display().to_string()),
            Err(e) => {
                return AssetMigrationEntry::unchanged(asset, "archive_failed", Vec::new(), Some(e));
            }
        },
        None => None,
    };
    if let Err(e) = atomic_write_bytes(&asset.abs_path, &new_bytes) {
        let mut entry = AssetMigrationEntry::unchanged(asset, "write_failed", Vec::new(), Some(e));
        entry.archive_backup_path = archive_backup_path;
        return entry;
    }
    let post_hmc_verified = if asset.kind == AssetArtifactKind::BundleHmc {
        let verify_res =
            verify_hmc_ontological_index_file_if_present(&asset.abs_path, args.max_index_bytes)
                .and_then(|opt| {
                    opt.ok_or_else(|| {
                        "Upgraded .hmc missing manifest/ontological_index.cborld".to_string()
                    })
                });
        if let Err(verify_err) = verify_res {
            let (out_tag, err_msg, post_sha) = match atomic_write_bytes(&asset.abs_path, &raw) {
                Ok(()) => ("post_verify_failed_rolled_back", verify_err, asset.sha256_hex.clone()),
                Err(rb_err) => (
                    "post_verify_failed_rollback_failed",
                    format!("post-verify failed: {verify_err}; rollback failed: {rb_err}"),
                    sha256_hex(&new_bytes),
                ),
            };
            let mut entry =
                AssetMigrationEntry::unchanged(asset, out_tag, outcome.transformations, Some(err_msg));
            entry.post_sha256_hex = post_sha;
            entry.archive_backup_path = archive_backup_path;
            entry.post_hmc_verified = Some(false);
            return entry;
        }
        Some(true)
    } else if asset.kind == AssetArtifactKind::M64 {
        if let Err(verify_err) =
            asset_production_vibe::m64_domain_emitters::validate_domain_m64_bytes(&new_bytes, None)
        {
            let (out_tag, err_msg, post_sha) = match atomic_write_bytes(&asset.abs_path, &raw) {
                Ok(()) => ("post_verify_failed_rolled_back", verify_err, asset.sha256_hex.clone()),
                Err(rb_err) => (
                    "post_verify_failed_rollback_failed",
                    format!("post-verify failed: {verify_err}; rollback failed: {rb_err}"),
                    sha256_hex(&new_bytes),
                ),
            };
            let mut entry =
                AssetMigrationEntry::unchanged(asset, out_tag, outcome.transformations, Some(err_msg));
            entry.post_sha256_hex = post_sha;
            entry.archive_backup_path = archive_backup_path;
            return entry;
        }
        None
    } else {
        None
    };
    AssetMigrationEntry {
        rel_path: asset.rel_path.clone(),
        kind: asset.kind,
        initial_state: asset.state,
        outcome: "upgraded".into(),
        pre_sha256_hex: asset.sha256_hex.clone(),
        post_sha256_hex: sha256_hex(&new_bytes),
        assigned_maturity_tier: Some(outcome.assigned_maturity_tier),
        archive_backup_path,
        post_hmc_verified,
        transformations: outcome.transformations,
        error: None,
    }
}

fn validate_safe_rel_path(rel_path: &str) -> Result<(), String> {
    if rel_path.is_empty()
        || rel_path.starts_with('/')
        || rel_path.contains('\\')
        || rel_path.contains('\0')
        || rel_path.chars().any(char::is_control)
    {
        return Err(format!("Unsafe relative backup path '{rel_path}'"));
    }
    let p = Path::new(rel_path);
    for comp in p.components() {
        match comp {
            Component::Normal(_) => {}
            _ => return Err(format!("Unsafe path component in backup path '{rel_path}'")),
        }
    }
    Ok(())
}

/// Write a provisional `.qar` cold-backup envelope (`QAR\0` + version=1 + SHA-256 + u64 len + raw bytes).
fn write_qar_backup(
    archive_root: &Path,
    rel_path: &str,
    original_bytes: &[u8],
) -> Result<PathBuf, String> {
    validate_safe_rel_path(rel_path)?;
    let dest = archive_root.join(format!("{rel_path}.qar"));
    let digest: [u8; 32] = Sha256::digest(original_bytes).into();
    let mut env = Vec::with_capacity(48 + original_bytes.len());
    env.extend_from_slice(&QAR_BACKUP_MAGIC);
    env.extend_from_slice(&1u32.to_le_bytes());
    env.extend_from_slice(&digest);
    env.extend_from_slice(&(original_bytes.len() as u64).to_le_bytes());
    env.extend_from_slice(original_bytes);
    atomic_write_bytes(&dest, &env)?;
    Ok(dest)
}

fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating dir '{}': {e}", parent.display()))?;
    }
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("asset");
    let tmp = path.with_file_name(format!(".{fname}.tmp.{}.{seq}", std::process::id()));
    fs::write(&tmp, bytes).map_err(|e| format!("Failed writing temp '{}': {e}", tmp.display()))?;
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Failed atomic rename to '{}': {e}", path.display()));
    }
    Ok(())
}
