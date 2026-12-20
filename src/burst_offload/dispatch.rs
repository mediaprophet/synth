//! Read-Only Master Burst Offload Dispatcher & Atomic Derived-Cache Sealer (`WP-SOTA-20`).
//!
//! Dispatches `H0`/`H1`+ read-only burst jobs (`ProofRender`, `HighResDagBake`, `CageBake`) to
//! `QdnfPeer` or `ColabBurst(A1/A2)` backends while enforcing bit-identical `.hmc` / `.10d`
//! Master immutability before, during, and after dispatch and sealing a real CNSA 2.0
//! `Ed25519 + ML-DSA-87` QECP derived-cache provenance receipt.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Human-rights, fiduciary, guardianship, and human-agency vocabulary exclusively.

use crate::burst_offload::{
    digests_equal_ct, encode_hex, sha256_file_streaming, BurstHardwareTier, BurstOffloadError,
    BurstOffloadRequest, DerivedCacheProvenanceClaim, DerivedCacheProvenanceReceipt,
    DERIVED_CACHE_RECEIPT_SCHEMA_VERSION,
};
use qualia_core_db::crypto::network::qecp::{QecpPublicKey87, QecpSecretKey87};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Magic prefix for deterministic derived-cache parcels emitted by [`DeterministicLocalBurstExecutor`].
pub const DERIVED_CACHE_PARCEL_MAGIC: &[u8; 8] = b"QDRV0001";

static ATOMIC_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// Raw derived-cache artifact returned by a burst backend executor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BurstExecutionArtifact {
    pub derived_bytes: Vec<u8>,
    pub backend_node_id: String,
    pub worker_tier_executed: BurstHardwareTier,
    pub read_only_master_observed: bool,
}

/// Pluggable backend bridge executing read-only burst render / bake jobs (`QdnfPeer` / `ColabBurst`).
pub trait BurstOffloadExecutor {
    fn execute_read_only(
        &self,
        request: &BurstOffloadRequest,
        master_sha256: &[u8; 32],
        master_bytes_read_only: &[u8],
    ) -> Result<BurstExecutionArtifact, BurstOffloadError>;
}

/// Deterministic local/reference bridge for `QdnfPeer`, `LocalWorkstation`, and `ColabBurst(A1/A2)` verification.
///
/// Never opens `master_path` for writing; derives a reproducible bound cache parcel solely from
/// the immutable Master digest, job mode, target tier, and backend descriptor.
#[derive(Clone, Debug, Default)]
pub struct DeterministicLocalBurstExecutor;

impl BurstOffloadExecutor for DeterministicLocalBurstExecutor {
    fn execute_read_only(
        &self,
        request: &BurstOffloadRequest,
        master_sha256: &[u8; 32],
        master_bytes_read_only: &[u8],
    ) -> Result<BurstExecutionArtifact, BurstOffloadError> {
        let target_tier = request.job.target_tier();
        let backend_tag = request.backend.as_canonical_tag();
        let job_tag = request.job.as_canonical_tag();

        let mut derived_hasher = Sha256::new();
        derived_hasher.update(DERIVED_CACHE_PARCEL_MAGIC);
        derived_hasher.update(master_sha256);
        derived_hasher.update([request.job.wire_tag(), target_tier.as_u8()]);
        derived_hasher.update(request.job.parameter_u32().to_le_bytes());
        derived_hasher.update(backend_tag.as_bytes());
        derived_hasher.update(job_tag.as_bytes());
        derived_hasher.update((master_bytes_read_only.len() as u64).to_le_bytes());
        let deterministic_body: [u8; 32] = derived_hasher.finalize().into();

        let mut bytes = Vec::with_capacity(128);
        bytes.extend_from_slice(DERIVED_CACHE_PARCEL_MAGIC);
        bytes.extend_from_slice(master_sha256);
        bytes.push(request.job.wire_tag());
        bytes.push(target_tier.as_u8());
        bytes.extend_from_slice(&request.job.parameter_u32().to_le_bytes());
        bytes.extend_from_slice(&deterministic_body);
        bytes.extend_from_slice(backend_tag.as_bytes());
        bytes.push(b':');
        bytes.extend_from_slice(job_tag.as_bytes());

        Ok(BurstExecutionArtifact {
            derived_bytes: bytes,
            backend_node_id: format!("{backend_tag}@deterministic-bridge"),
            worker_tier_executed: target_tier,
            read_only_master_observed: true,
        })
    }
}

/// Verified outcome returned after a read-only burst offload finishes and seals its QECP receipt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BurstOffloadOutcome {
    pub master_sha256: [u8; 32],
    pub derived_cache_sha256: [u8; 32],
    pub derived_cache_path: PathBuf,
    pub receipt_path: PathBuf,
    pub receipt: DerivedCacheProvenanceReceipt,
    pub derived_cache_bytes_written: u64,
}

/// Derive the canonical sidecar QECP receipt path for a derived cache file.
pub fn receipt_path_for_derived_cache(derived_cache_path: &Path) -> PathBuf {
    let mut os = derived_cache_path.as_os_str().to_os_string();
    os.push(".qecp.json");
    PathBuf::from(os)
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push(comp.as_os_str());
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Resolve `path` by canonicalizing its deepest existing ancestor and replaying/normalizing
/// remaining components (re-canonicalizing intermediate segments that resolve to existing paths).
fn resolve_best_effort(path: &Path) -> PathBuf {
    if let Ok(canon) = fs::canonicalize(path) {
        return canon;
    }
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(path)
    } else {
        path.to_path_buf()
    };

    let comps: Vec<Component<'_>> = abs.components().collect();
    let mut base_idx = 0usize;
    let mut resolved = PathBuf::new();
    for i in (1..=comps.len()).rev() {
        let prefix: PathBuf = comps[..i].iter().collect();
        if let Ok(canon) = fs::canonicalize(&prefix) {
            resolved = canon;
            base_idx = i;
            break;
        }
    }
    if base_idx == 0 {
        return normalize_lexical(&abs);
    }
    for comp in &comps[base_idx..] {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
                if let Ok(canon) = fs::canonicalize(&resolved) {
                    resolved = canon;
                }
            }
            Component::Normal(seg) => {
                resolved.push(seg);
                if let Ok(canon) = fs::canonicalize(&resolved) {
                    resolved = canon;
                }
            }
            other => resolved.push(other.as_os_str()),
        }
    }
    resolved
}

/// Fail closed if `candidate_output` resolves to (or aliases) `master_path`.
pub fn ensure_distinct_from_master(
    master_path: &Path,
    candidate_output: &Path,
) -> Result<(), BurstOffloadError> {
    if candidate_output.as_os_str().is_empty() {
        return Err(BurstOffloadError::MasterOverwriteAttempted);
    }
    if normalize_lexical(master_path) == normalize_lexical(candidate_output) {
        return Err(BurstOffloadError::MasterOverwriteAttempted);
    }
    let resolved_master = resolve_best_effort(master_path);
    let resolved_output = resolve_best_effort(candidate_output);
    if resolved_master == resolved_output {
        return Err(BurstOffloadError::MasterOverwriteAttempted);
    }
    Ok(())
}

fn write_atomic_file(
    master_path: &Path,
    target: &Path,
    bytes: &[u8],
) -> Result<(), BurstOffloadError> {
    ensure_distinct_from_master(master_path, target)?;
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                BurstOffloadError::IoError(format!("create_dir_all '{}': {e}", parent.display()))
            })?;
        }
    }
    // Re-check canonical isolation AFTER parent directory creation.
    ensure_distinct_from_master(master_path, target)?;

    let seq = ATOMIC_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let mut tmp_os = target.as_os_str().to_os_string();
    tmp_os.push(format!(".burst.{pid}.{seq}.tmp"));
    let tmp_path = PathBuf::from(tmp_os);
    ensure_distinct_from_master(master_path, &tmp_path)?;

    fs::write(&tmp_path, bytes)
        .map_err(|e| BurstOffloadError::IoError(format!("write '{}': {e}", tmp_path.display())))?;
    if let Err(e) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(BurstOffloadError::IoError(format!(
            "rename '{}' -> '{}': {e}",
            tmp_path.display(),
            target.display()
        )));
    }
    Ok(())
}

/// Dispatch a read-only burst offload job, enforce bit-identical Master immutability before and
/// after execution, write the derived cache atomically, and seal + verify a real CNSA 2.0
/// `Ed25519 + ML-DSA-87` QECP provenance receipt.
pub fn dispatch_read_only_burst<E: BurstOffloadExecutor>(
    request: &BurstOffloadRequest,
    executor: &E,
    signer_secret: &QecpSecretKey87,
    signer_public: &QecpPublicKey87,
    signer_did: &str,
) -> Result<BurstOffloadOutcome, BurstOffloadError> {
    request.validate_contract()?;

    let receipt_path = receipt_path_for_derived_cache(&request.derived_cache_output_path);
    ensure_distinct_from_master(&request.master_path, &request.derived_cache_output_path)?;
    ensure_distinct_from_master(&request.master_path, &receipt_path)?;

    // 1. Pre-dispatch Master digest and immutable snapshot read.
    let (pre_master_sha256, master_len) = sha256_file_streaming(&request.master_path)?;
    if master_len == 0 {
        return Err(BurstOffloadError::EmptyMasterFile);
    }
    let master_snapshot = fs::read(&request.master_path).map_err(|e| {
        BurstOffloadError::IoError(format!("read '{}': {e}", request.master_path.display()))
    })?;
    let snapshot_sha: [u8; 32] = Sha256::digest(&master_snapshot).into();
    if !digests_equal_ct(&pre_master_sha256, &snapshot_sha) {
        return Err(BurstOffloadError::MasterMutatedDuringDispatch);
    }

    // 2. Execute read-only burst job on the chosen backend.
    let artifact = executor.execute_read_only(request, &pre_master_sha256, &master_snapshot)?;

    // 3. Immediately verify the Master file on disk was NOT touched during dispatch.
    let (post_exec_master_sha256, _) = sha256_file_streaming(&request.master_path)?;
    if !digests_equal_ct(&pre_master_sha256, &post_exec_master_sha256) {
        return Err(BurstOffloadError::MasterMutatedDuringDispatch);
    }

    if !artifact.read_only_master_observed {
        return Err(BurstOffloadError::MasterMutationDisallowed);
    }
    if artifact.worker_tier_executed != request.job.target_tier() {
        return Err(BurstOffloadError::WorkerTierMismatch {
            expected: request.job.target_tier(),
            actual: artifact.worker_tier_executed,
        });
    }
    if artifact.derived_bytes.is_empty() {
        return Err(BurstOffloadError::EmptyDerivedCache);
    }
    let actual_len = artifact.derived_bytes.len() as u64;
    if actual_len > request.max_output_bytes {
        return Err(BurstOffloadError::DerivedCacheExceedsBudget {
            actual: actual_len,
            max: request.max_output_bytes,
        });
    }

    // 4. Write derived cache atomically with post-mkdir path isolation and re-hash Master.
    write_atomic_file(
        &request.master_path,
        &request.derived_cache_output_path,
        &artifact.derived_bytes,
    )?;

    let (final_master_sha256, _) = sha256_file_streaming(&request.master_path)?;
    if !digests_equal_ct(&pre_master_sha256, &final_master_sha256) {
        let _ = fs::remove_file(&request.derived_cache_output_path);
        return Err(BurstOffloadError::MasterMutatedDuringDispatch);
    }
    let (derived_cache_sha256, derived_bytes_written) =
        sha256_file_streaming(&request.derived_cache_output_path)?;

    // 5. Seal real CNSA 2.0 Ed25519 + ML-DSA-87 QECP provenance receipt atomically and self-verify.
    let claim = DerivedCacheProvenanceClaim {
        schema_version: DERIVED_CACHE_RECEIPT_SCHEMA_VERSION,
        master_sha256_hex: encode_hex(&final_master_sha256),
        derived_cache_sha256_hex: encode_hex(&derived_cache_sha256),
        requester_tier: request.requester_tier,
        target_tier: request.job.target_tier(),
        job: request.job,
        job_kind_tag: request.job.as_canonical_tag().to_string(),
        qap_job_kind: request.job.qap_job_kind_variant().to_string(),
        backend_kind: request.backend.as_canonical_tag().to_string(),
        read_only_master_preserved: true,
        maturity: request.maturity,
        odrl_policy: request.odrl_policy.clone(),
    };
    let receipt = match DerivedCacheProvenanceReceipt::sign(
        claim,
        signer_secret,
        signer_public,
        signer_did,
    ) {
        Ok(r) => r,
        Err(err) => {
            let _ = fs::remove_file(&request.derived_cache_output_path);
            return Err(err);
        }
    };
    let receipt_json = match receipt.to_json_pretty() {
        Ok(j) => j,
        Err(err) => {
            let _ = fs::remove_file(&request.derived_cache_output_path);
            return Err(err);
        }
    };
    if let Err(err) = write_atomic_file(&request.master_path, &receipt_path, receipt_json.as_bytes()) {
        let _ = fs::remove_file(&request.derived_cache_output_path);
        return Err(err);
    }
    if let Err(err) = receipt.verify_files_on_disk(
        &request.master_path,
        &request.derived_cache_output_path,
        Some(signer_public),
    ) {
        let _ = fs::remove_file(&request.derived_cache_output_path);
        let _ = fs::remove_file(&receipt_path);
        return Err(err);
    }

    Ok(BurstOffloadOutcome {
        master_sha256: final_master_sha256,
        derived_cache_sha256,
        derived_cache_path: request.derived_cache_output_path.clone(),
        receipt_path,
        receipt,
        derived_cache_bytes_written: derived_bytes_written,
    })
}

/// Offline client verifier authenticating a derived cache artifact and its QECP receipt against
/// an untouched local `.hmc` / `.10d` Master file and pinned CNSA 2.0 public key.
pub fn verify_burst_derived_cache_on_disk(
    master_path: &Path,
    derived_cache_path: &Path,
    receipt_path: &Path,
    trusted_pk: Option<&QecpPublicKey87>,
) -> Result<DerivedCacheProvenanceReceipt, BurstOffloadError> {
    ensure_distinct_from_master(master_path, derived_cache_path)?;
    let receipt = DerivedCacheProvenanceReceipt::read_json_file(receipt_path)?;
    receipt.verify_files_on_disk(master_path, derived_cache_path, trusted_pk)?;
    Ok(receipt)
}
