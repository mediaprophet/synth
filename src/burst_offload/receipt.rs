//! CNSA 2.0 QECP (`Ed25519 + ML-DSA-87`) Derived-Cache Provenance Receipt (`WP-SOTA-20`).
//!
//! Cryptographically binds an untouched `.hmc` / `.10d` Master SHA-256 digest and a burst-cooked
//! derived cache SHA-256 digest together with `H0`–`H6` hardware tier bounds, `M0`–`M3` Commons
//! Maturity preservation, and `PC-PAYDOWN-1.0` ODRL invariants using QualiaDB's real hybrid
//! post-quantum `QecpSignedBundle87` (`7,321` bytes: `ML-DSA-87 + Ed25519` public keys & proofs).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Human-rights, fiduciary, guardianship, and human-agency vocabulary exclusively.

use crate::burst_offload::{
    BurstHardwareTier, BurstJobMode, BurstOffloadError, MaturityPreservationClaim,
    PcPaydownOdrlPolicy,
};
use qualia_core_db::crypto::network::qecp::{
    encode_signed_bundle87, sign_qecp87_deterministic, verify_signed_bundle87, QecpProof87,
    QecpPublicKey87, QecpSecretKey87, QECP_BUNDLE87_WIRE_LEN,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::Path;

/// Current schema version for [`DerivedCacheProvenanceClaim`].
pub const DERIVED_CACHE_RECEIPT_SCHEMA_VERSION: u16 = 1;
/// Canonical CNSA 2.0 hybrid QECP algorithm tag required on every receipt.
pub const QECP_ALGORITHM_CNSA20: &str = "Ed25519+ML-DSA-87";
/// Domain-separation context supplied to both `ML-DSA-87` and `Ed25519`.
pub const BURST_RECEIPT_SIGN_CONTEXT: &[u8] = b"synth.burst-offload.derived-cache-receipt.v1";

const CANONICAL_CLAIM_PREFIX: &[u8] = b"SYNTH-DERIVED-CACHE-PROVENANCE-V1\0";

/// Derive a deterministic CNSA 2.0 (`Ed25519 + ML-DSA-87`) worker signing keypair from a 32-byte seed.
pub fn derive_burst_worker_qecp_keypair(
    seed: &[u8; 32],
    worker_domain: &[u8],
) -> (QecpSecretKey87, QecpPublicKey87) {
    QecpSecretKey87::derive_from_master_seed(seed, worker_domain)
}

fn is_valid_did(did: &str) -> bool {
    did.starts_with("did:")
        && did.len() > 4
        && !did.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Deterministic claim signed inside [`DerivedCacheProvenanceReceipt`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DerivedCacheProvenanceClaim {
    pub schema_version: u16,
    /// Lowercase 64-hex SHA-256 of the untouched source `.hmc` / `.10d` Master.
    pub master_sha256_hex: String,
    /// Lowercase 64-hex SHA-256 of the burst-produced derived cache artifact.
    pub derived_cache_sha256_hex: String,
    pub requester_tier: BurstHardwareTier,
    pub target_tier: BurstHardwareTier,
    pub job: BurstJobMode,
    /// Canonical kebab-case job tag matching `anvil-core::BurstJobKind::as_canonical_tag`.
    pub job_kind_tag: String,
    /// Canonical `qap-format-core::BurstJobKind` variant (`ProofRenderH4H5`, `ProceduralDagBake`, `MeshletCageBake`, `SpectralExrMaster`).
    pub qap_job_kind: String,
    /// Canonical backend tag matching `anvil-core::BurstOffloadTarget::as_canonical_tag`
    /// (`qdnf-lan-peer`, `colab-ultra-a1`, `colab-ultra-a2`, or `local-workstation`).
    pub backend_kind: String,
    /// Must always be `true`; attests zero mutation of the source Master.
    pub read_only_master_preserved: bool,
    pub maturity: MaturityPreservationClaim,
    pub odrl_policy: PcPaydownOdrlPolicy,
}

impl DerivedCacheProvenanceClaim {
    /// Parse and return the 32-byte Master SHA-256 digest.
    pub fn master_sha256_bytes(&self) -> Result<[u8; 32], BurstOffloadError> {
        let digest = decode_hex_32(&self.master_sha256_hex)?;
        if is_zero_digest(&digest) {
            return Err(BurstOffloadError::ZeroDigest);
        }
        Ok(digest)
    }

    /// Parse and return the 32-byte derived cache SHA-256 digest.
    pub fn derived_cache_sha256_bytes(&self) -> Result<[u8; 32], BurstOffloadError> {
        let digest = decode_hex_32(&self.derived_cache_sha256_hex)?;
        if is_zero_digest(&digest) {
            return Err(BurstOffloadError::ZeroDigest);
        }
        Ok(digest)
    }

    /// Fail-closed policy and structural validation prior to signing or verification.
    pub fn validate(&self) -> Result<([u8; 32], [u8; 32]), BurstOffloadError> {
        if self.schema_version != DERIVED_CACHE_RECEIPT_SCHEMA_VERSION {
            return Err(BurstOffloadError::UnsupportedSchemaVersion(
                self.schema_version,
            ));
        }
        if !self.read_only_master_preserved {
            return Err(BurstOffloadError::MasterMutationDisallowed);
        }
        let master_sha = self.master_sha256_bytes()?;
        let derived_sha = self.derived_cache_sha256_bytes()?;
        self.job.validate()?;
        let expected_job_tag = self.job.as_canonical_tag();
        if self.job_kind_tag != expected_job_tag {
            return Err(BurstOffloadError::JobKindTagMismatch {
                expected: expected_job_tag.to_string(),
                actual: self.job_kind_tag.clone(),
            });
        }
        let expected_qap_variant = self.job.qap_job_kind_variant();
        if self.qap_job_kind != expected_qap_variant {
            return Err(BurstOffloadError::JobKindTagMismatch {
                expected: expected_qap_variant.to_string(),
                actual: self.qap_job_kind.clone(),
            });
        }
        if self.job.target_tier() != self.target_tier {
            return Err(BurstOffloadError::WorkerTierMismatch {
                expected: self.job.target_tier(),
                actual: self.target_tier,
            });
        }
        if self.target_tier <= self.requester_tier {
            return Err(BurstOffloadError::TargetTierNotHigherThanRequester {
                requester: self.requester_tier,
                target: self.target_tier,
            });
        }
        let backend_max = match self.backend_kind.as_str() {
            "qdnf-lan-peer" | "local-workstation" => BurstHardwareTier::H6,
            "colab-ultra-a1" => BurstHardwareTier::H4,
            "colab-ultra-a2" => BurstHardwareTier::H5,
            _ => return Err(BurstOffloadError::EmptyBackendEndpoint),
        };
        if self.target_tier > backend_max {
            return Err(BurstOffloadError::TargetTierExceedsBackendCapability {
                target: self.target_tier,
                max_supported: backend_max,
            });
        }
        self.maturity.validate()?;
        self.odrl_policy.validate()?;
        Ok((master_sha, derived_sha))
    }

    /// Deterministic length-delimited canonical byte transcript signed under `Ed25519 + ML-DSA-87`.
    pub fn canonical_signing_bytes(
        &self,
        master_sha: &[u8; 32],
        derived_sha: &[u8; 32],
        signer_did: &str,
        qecp_algorithm: &str,
    ) -> Vec<u8> {
        let job_tag = self.job_kind_tag.as_bytes();
        let qap_kind = self.qap_job_kind.as_bytes();
        let backend = self.backend_kind.as_bytes();
        let policy = self.odrl_policy.policy_id.as_bytes();
        let did = signer_did.as_bytes();
        let alg = qecp_algorithm.as_bytes();

        let mut out = Vec::with_capacity(
            224 + job_tag.len() + qap_kind.len() + backend.len() + policy.len() + did.len() + alg.len(),
        );
        out.extend_from_slice(CANONICAL_CLAIM_PREFIX);
        out.extend_from_slice(&self.schema_version.to_le_bytes());
        out.extend_from_slice(master_sha);
        out.extend_from_slice(derived_sha);
        out.push(self.requester_tier.as_u8());
        out.push(self.target_tier.as_u8());
        out.push(self.job.wire_tag());
        out.extend_from_slice(&self.job.parameter_u32().to_le_bytes());
        out.extend_from_slice(&(job_tag.len() as u32).to_le_bytes());
        out.extend_from_slice(job_tag);
        out.extend_from_slice(&(qap_kind.len() as u32).to_le_bytes());
        out.extend_from_slice(qap_kind);
        out.extend_from_slice(&(backend.len() as u32).to_le_bytes());
        out.extend_from_slice(backend);
        out.push(u8::from(self.read_only_master_preserved));
        out.push(self.maturity.source_master_maturity.wire_tag());
        out.push(self.maturity.derived_cache_maturity.wire_tag());
        out.push(u8::from(self.maturity.human_steward_attested));
        out.push(u8::from(self.maturity.attested_solely_by_probabilistic_agent));
        out.push(u8::from(self.maturity.uses_legacy_hex_color_fallback));
        out.extend_from_slice(&(policy.len() as u32).to_le_bytes());
        out.extend_from_slice(policy);
        out.push(u8::from(self.odrl_policy.free_for_natural_persons));
        out.push(u8::from(self.odrl_policy.perpetual_fees_prohibited));
        out.push(u8::from(self.odrl_policy.attribution_required));
        out.extend_from_slice(&(did.len() as u32).to_le_bytes());
        out.extend_from_slice(did);
        out.extend_from_slice(&(alg.len() as u32).to_le_bytes());
        out.extend_from_slice(alg);
        out
    }
}

/// Real CNSA 2.0 `QECP` (`Ed25519 + ML-DSA-87`) signed derived-cache provenance receipt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DerivedCacheProvenanceReceipt {
    pub claim: DerivedCacheProvenanceClaim,
    /// Must equal [`QECP_ALGORITHM_CNSA20`] (`"Ed25519+ML-DSA-87"`).
    pub qecp_algorithm: String,
    pub signer_did: String,
    /// Lowercase 64-hex BLAKE3 hybrid key fingerprint binding `ML-DSA-87 pk + Ed25519 pk`.
    pub signer_qecp_fingerprint_hex: String,
    /// Hex-encoded `7,321`-byte `QECP\x01\x87` self-describing bundle (`ML-DSA-87 + Ed25519`).
    pub qecp_bundle_hex: String,
}

impl DerivedCacheProvenanceReceipt {
    /// Validate `claim` fail-closed and sign its canonical transcript with `Ed25519 + ML-DSA-87`.
    pub fn sign(
        claim: DerivedCacheProvenanceClaim,
        secret_key: &QecpSecretKey87,
        public_key: &QecpPublicKey87,
        signer_did: &str,
    ) -> Result<Self, BurstOffloadError> {
        if !is_valid_did(signer_did) {
            return Err(BurstOffloadError::InvalidSignerDid);
        }
        let derived_pk = secret_key
            .public_key()
            .map_err(|e| BurstOffloadError::QecpSigningFailed(format!("{e:?}")))?;
        if derived_pk != *public_key {
            return Err(BurstOffloadError::UntrustedSignerKey);
        }
        let (master_sha, derived_sha) = claim.validate()?;
        let canonical = claim.canonical_signing_bytes(
            &master_sha,
            &derived_sha,
            signer_did,
            QECP_ALGORITHM_CNSA20,
        );
        let mut proof = QecpProof87::zeroed();
        sign_qecp87_deterministic(secret_key, &canonical, BURST_RECEIPT_SIGN_CONTEXT, &mut proof)
            .map_err(|e| BurstOffloadError::QecpSigningFailed(format!("{e:?}")))?;
        let mut bundle = [0u8; QECP_BUNDLE87_WIRE_LEN];
        encode_signed_bundle87(public_key, &proof, &mut bundle);

        Ok(Self {
            claim,
            qecp_algorithm: QECP_ALGORITHM_CNSA20.to_string(),
            signer_did: signer_did.to_string(),
            signer_qecp_fingerprint_hex: encode_hex(&public_key.fingerprint32()),
            qecp_bundle_hex: encode_hex(&bundle),
        })
    }

    /// Validate all claim invariants and verify both `ML-DSA-87` and `Ed25519` signatures fail-closed.
    ///
    /// When `trusted_pk` is `Some`, also enforces exact hybrid fingerprint & public-key match.
    pub fn verify_signature(
        &self,
        trusted_pk: Option<&QecpPublicKey87>,
    ) -> Result<QecpPublicKey87, BurstOffloadError> {
        if !is_valid_did(&self.signer_did) {
            return Err(BurstOffloadError::InvalidSignerDid);
        }
        if self.qecp_algorithm != QECP_ALGORITHM_CNSA20 {
            return Err(BurstOffloadError::UnsupportedQecpAlgorithm {
                actual: self.qecp_algorithm.clone(),
            });
        }
        if self.qecp_bundle_hex.is_empty() {
            return Err(BurstOffloadError::MissingQecpSignature);
        }
        let (master_sha, derived_sha) = self.claim.validate()?;
        let claimed_fp = decode_hex_32(&self.signer_qecp_fingerprint_hex)?;
        if is_zero_digest(&claimed_fp) {
            return Err(BurstOffloadError::ZeroDigest);
        }
        if let Some(expected_pk) = trusted_pk {
            let expected_fp = expected_pk.fingerprint32();
            if !digests_equal_ct(&claimed_fp, &expected_fp) {
                return Err(BurstOffloadError::UntrustedSignerKey);
            }
        }
        let bundle = decode_hex_exact(&self.qecp_bundle_hex, QECP_BUNDLE87_WIRE_LEN)?;
        let canonical = self.claim.canonical_signing_bytes(
            &master_sha,
            &derived_sha,
            &self.signer_did,
            &self.qecp_algorithm,
        );
        let verified_pk = verify_signed_bundle87(
            &bundle,
            &canonical,
            BURST_RECEIPT_SIGN_CONTEXT,
            Some(&claimed_fp),
        )
        .map_err(|e| BurstOffloadError::QecpVerificationFailed(format!("{e:?}")))?;

        if let Some(expected_pk) = trusted_pk {
            if verified_pk != *expected_pk {
                return Err(BurstOffloadError::UntrustedSignerKey);
            }
        }
        Ok(verified_pk)
    }

    /// Verify exact untouched Master SHA-256, derived cache SHA-256, policy gates, and QECP signature.
    pub fn verify_against_digests(
        &self,
        expected_master_sha256: &[u8; 32],
        expected_derived_sha256: &[u8; 32],
        trusted_pk: Option<&QecpPublicKey87>,
    ) -> Result<QecpPublicKey87, BurstOffloadError> {
        let claimed_master = self.claim.master_sha256_bytes()?;
        if !digests_equal_ct(&claimed_master, expected_master_sha256) {
            return Err(BurstOffloadError::MasterDigestMismatch);
        }
        let claimed_derived = self.claim.derived_cache_sha256_bytes()?;
        if !digests_equal_ct(&claimed_derived, expected_derived_sha256) {
            return Err(BurstOffloadError::DerivedCacheDigestMismatch);
        }
        self.verify_signature(trusted_pk)
    }

    /// Re-hash both the untouched Master file and derived cache file on disk, then verify full QECP provenance.
    pub fn verify_files_on_disk(
        &self,
        master_path: &Path,
        derived_cache_path: &Path,
        trusted_pk: Option<&QecpPublicKey87>,
    ) -> Result<QecpPublicKey87, BurstOffloadError> {
        let (master_sha, master_len) = sha256_file_streaming(master_path)?;
        if master_len == 0 {
            return Err(BurstOffloadError::EmptyMasterFile);
        }
        let (derived_sha, derived_len) = sha256_file_streaming(derived_cache_path)?;
        if derived_len == 0 {
            return Err(BurstOffloadError::EmptyDerivedCache);
        }
        self.verify_against_digests(&master_sha, &derived_sha, trusted_pk)
    }

    pub fn to_json_pretty(&self) -> Result<String, BurstOffloadError> {
        serde_json::to_string_pretty(self).map_err(|e| BurstOffloadError::JsonError(e.to_string()))
    }

    pub fn from_json_str(raw: &str) -> Result<Self, BurstOffloadError> {
        serde_json::from_str(raw).map_err(|e| BurstOffloadError::JsonError(e.to_string()))
    }

    pub fn write_json_file(&self, path: &Path) -> Result<(), BurstOffloadError> {
        let json = self.to_json_pretty()?;
        fs::write(path, json.as_bytes())
            .map_err(|e| BurstOffloadError::IoError(format!("write '{}': {e}", path.display())))
    }

    pub fn read_json_file(path: &Path) -> Result<Self, BurstOffloadError> {
        let raw = fs::read_to_string(path)
            .map_err(|e| BurstOffloadError::IoError(format!("read '{}': {e}", path.display())))?;
        Self::from_json_str(&raw)
    }
}

/// Returns `true` iff every byte in `digest` is zero.
pub const fn is_zero_digest(digest: &[u8; 32]) -> bool {
    let mut acc = 0u8;
    let mut i = 0;
    while i < 32 {
        acc |= digest[i];
        i += 1;
    }
    acc == 0
}

/// Constant-time full-width equality across 32-byte SHA-256 digests (`std::hint::black_box` hardened).
pub fn digests_equal_ct(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..32 {
        diff |= std::hint::black_box(a[i] ^ b[i]);
    }
    std::hint::black_box(diff) == 0
}

/// Encode raw bytes as lowercase hexadecimal.
pub fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Decode exact-length hex with zero whitespace tolerance.
pub fn decode_hex_exact(raw: &str, expected_bytes: usize) -> Result<Vec<u8>, BurstOffloadError> {
    let expected_chars = expected_bytes * 2;
    if raw.len() != expected_chars || !raw.is_ascii() {
        return Err(BurstOffloadError::InvalidHexEncoding(format!(
            "expected {expected_chars} hex chars, got {}",
            raw.len()
        )));
    }
    let mut out = Vec::with_capacity(expected_bytes);
    let bytes = raw.as_bytes();
    for i in 0..expected_bytes {
        let pair = std::str::from_utf8(&bytes[i * 2..i * 2 + 2])
            .map_err(|e| BurstOffloadError::InvalidHexEncoding(e.to_string()))?;
        let val = u8::from_str_radix(pair, 16)
            .map_err(|_| BurstOffloadError::InvalidHexEncoding("invalid hex byte".into()))?;
        out.push(val);
    }
    Ok(out)
}

/// Decode a 64-character hex string into a 32-byte digest.
pub fn decode_hex_32(raw: &str) -> Result<[u8; 32], BurstOffloadError> {
    let vec = decode_hex_exact(raw, 32)?;
    let mut out = [0u8; 32];
    out.copy_from_slice(&vec);
    Ok(out)
}

/// Compute streaming SHA-256 digest and exact byte length of a file on disk without RAM spikes.
pub fn sha256_file_streaming(path: &Path) -> Result<([u8; 32], u64), BurstOffloadError> {
    let file = File::open(path)
        .map_err(|e| BurstOffloadError::IoError(format!("open '{}': {e}", path.display())))?;
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| BurstOffloadError::IoError(format!("read '{}': {e}", path.display())))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total += n as u64;
    }
    Ok((hasher.finalize().into(), total))
}
