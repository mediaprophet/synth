//! Phone-to-Workstation / Colab Read-Only Burst Render & High-Res Bake Bridge (`WP-SOTA-20`).
//!
//! Enforces strict read-only `.hmc` / `.10d` Master immutability, `H0`–`H6` tier bounds,
//! `M0`–`M3` Commons Maturity preservation, `PC-PAYDOWN-1.0` ODRL compliance, and real
//! CNSA 2.0 `QECP` (`Ed25519 + ML-DSA-87`) derived-cache provenance receipts.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Human-rights, fiduciary, guardianship, and human-agency vocabulary exclusively.

pub mod dispatch;
pub mod receipt;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::PathBuf;

pub use dispatch::{
    dispatch_read_only_burst, verify_burst_derived_cache_on_disk, BurstExecutionArtifact,
    BurstOffloadExecutor, BurstOffloadOutcome, DeterministicLocalBurstExecutor,
};
pub use receipt::{
    decode_hex_32, decode_hex_exact, derive_burst_worker_qecp_keypair, digests_equal_ct,
    encode_hex, is_zero_digest, sha256_file_streaming, DerivedCacheProvenanceClaim,
    DerivedCacheProvenanceReceipt, BURST_RECEIPT_SIGN_CONTEXT,
    DERIVED_CACHE_RECEIPT_SCHEMA_VERSION, QECP_ALGORITHM_CNSA20,
};

/// Canonical `PC-PAYDOWN-1.0` ODRL policy identifier (exact match required).
pub const PC_PAYDOWN_POLICY_ID: &str = "PC-PAYDOWN-1.0";

/// Anvil / Webizen hardware specialization tier (`H0`–`H6`).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BurstHardwareTier {
    H0 = 0,
    H1 = 1,
    H2 = 2,
    H3 = 3,
    H4 = 4,
    H5 = 5,
    H6 = 6,
}

impl BurstHardwareTier {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    pub const fn as_canonical_tag(self) -> &'static str {
        match self {
            Self::H0 => "H0",
            Self::H1 => "H1",
            Self::H2 => "H2",
            Self::H3 => "H3",
            Self::H4 => "H4",
            Self::H5 => "H5",
            Self::H6 => "H6",
        }
    }

    pub const fn is_mobile_client(self) -> bool {
        matches!(self, Self::H0 | Self::H1)
    }
}

/// Google Colab Ultra burst hardware profile tier (`A1`: L4 24 GB, `A2`: A100/H100 80 GB).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColabBurstTier {
    /// Profile A1 (`NVIDIA L4` 24 GB VRAM — supports up to `H4`).
    A1 = 1,
    /// Profile A2 (`NVIDIA A100`/`H100` 80 GB VRAM — supports up to `H5`).
    A2 = 2,
}

impl ColabBurstTier {
    pub const fn max_supported_tier(self) -> BurstHardwareTier {
        match self {
            Self::A1 => BurstHardwareTier::H4,
            Self::A2 => BurstHardwareTier::H5,
        }
    }

    pub const fn as_canonical_tag(self) -> &'static str {
        match self {
            Self::A1 => "colab-ultra-a1",
            Self::A2 => "colab-ultra-a2",
        }
    }
}

/// Authorized read-only burst offload backend (canonical tags aligned with `anvil-core`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BurstBackendKind {
    /// Local-network `QDNF` / CAS workstation peer (supports up to `H6`).
    QdnfPeer { peer_uri: String },
    /// Google Colab Ultra burst worker (`A1` or `A2`).
    ColabBurst {
        tier: ColabBurstTier,
        endpoint_or_queue: String,
    },
    /// Directly attached or tethered local desktop workstation (supports up to `H6`).
    LocalWorkstation { endpoint: String },
}

impl BurstBackendKind {
    pub const fn max_supported_tier(&self) -> BurstHardwareTier {
        match self {
            Self::QdnfPeer { .. } | Self::LocalWorkstation { .. } => BurstHardwareTier::H6,
            Self::ColabBurst { tier, .. } => tier.max_supported_tier(),
        }
    }

    pub const fn as_canonical_tag(&self) -> &'static str {
        match self {
            Self::QdnfPeer { .. } => "qdnf-lan-peer",
            Self::ColabBurst { tier, .. } => tier.as_canonical_tag(),
            Self::LocalWorkstation { .. } => "local-workstation",
        }
    }

    pub fn validate(&self) -> Result<(), BurstOffloadError> {
        let ep = match self {
            Self::QdnfPeer { peer_uri } => peer_uri.as_str(),
            Self::ColabBurst {
                endpoint_or_queue, ..
            } => endpoint_or_queue.as_str(),
            Self::LocalWorkstation { endpoint } => endpoint.as_str(),
        };
        if ep.trim().is_empty() {
            return Err(BurstOffloadError::EmptyBackendEndpoint);
        }
        Ok(())
    }
}

/// Read-only burst job class executed against an immutable `.hmc` / `.10d` Master.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum BurstJobMode {
    /// Cinema/workstation proof render targeting `H4` or `H5` (`ProofRenderH4H5`).
    ProofRender { target_tier: BurstHardwareTier },
    /// High-resolution procedural Material DAG tile cook (`ProceduralDagBake`).
    HighResDagBake {
        target_tier: BurstHardwareTier,
        tile_resolution_px: u32,
    },
    /// Watertight meshlet cluster DAG & cage bake (`MeshletCageBake`).
    CageBake {
        target_tier: BurstHardwareTier,
        max_cluster_triangles: u32,
    },
    /// Full multi-band spectral EXR reference master render (`SpectralExrMaster`).
    SpectralExrMaster { target_tier: BurstHardwareTier },
}

impl BurstJobMode {
    pub const fn target_tier(&self) -> BurstHardwareTier {
        match *self {
            Self::ProofRender { target_tier }
            | Self::HighResDagBake { target_tier, .. }
            | Self::CageBake { target_tier, .. }
            | Self::SpectralExrMaster { target_tier } => target_tier,
        }
    }

    pub const fn min_target_tier(&self) -> BurstHardwareTier {
        match *self {
            Self::ProofRender { .. } => BurstHardwareTier::H4,
            Self::HighResDagBake { .. } | Self::CageBake { .. } => BurstHardwareTier::H3,
            Self::SpectralExrMaster { .. } => BurstHardwareTier::H5,
        }
    }

    pub const fn wire_tag(&self) -> u8 {
        match *self {
            Self::ProofRender { .. } => 0,
            Self::HighResDagBake { .. } => 1,
            Self::CageBake { .. } => 2,
            Self::SpectralExrMaster { .. } => 3,
        }
    }

    /// Canonical kebab-case job tag matching `anvil-core::BurstJobKind::as_canonical_tag`.
    pub const fn as_canonical_tag(&self) -> &'static str {
        match *self {
            Self::ProofRender { .. } => "proof-render-h4-h5",
            Self::HighResDagBake { .. } => "procedural-dag-bake",
            Self::CageBake { .. } => "meshlet-cage-bake",
            Self::SpectralExrMaster { .. } => "spectral-exr-master",
        }
    }

    /// Canonical `qap-format-core::BurstJobKind` variant name for cross-repo receipt parity.
    pub const fn qap_job_kind_variant(&self) -> &'static str {
        match *self {
            Self::ProofRender { .. } => "ProofRenderH4H5",
            Self::HighResDagBake { .. } => "ProceduralDagBake",
            Self::CageBake { .. } => "MeshletCageBake",
            Self::SpectralExrMaster { .. } => "SpectralExrMaster",
        }
    }

    pub const fn parameter_u32(&self) -> u32 {
        match *self {
            Self::ProofRender { .. } | Self::SpectralExrMaster { .. } => 0,
            Self::HighResDagBake {
                tile_resolution_px, ..
            } => tile_resolution_px,
            Self::CageBake {
                max_cluster_triangles,
                ..
            } => max_cluster_triangles,
        }
    }

    pub fn validate(&self) -> Result<(), BurstOffloadError> {
        match *self {
            Self::ProofRender { target_tier } => {
                if !matches!(target_tier, BurstHardwareTier::H4 | BurstHardwareTier::H5) {
                    return Err(BurstOffloadError::InvalidProofRenderTier { target: target_tier });
                }
            }
            Self::SpectralExrMaster { target_tier } => {
                if target_tier < self.min_target_tier() {
                    return Err(BurstOffloadError::TargetTierInsufficientForJob {
                        target: target_tier,
                        required_min: self.min_target_tier(),
                    });
                }
            }
            Self::HighResDagBake {
                target_tier,
                tile_resolution_px,
            } => {
                if target_tier < self.min_target_tier() {
                    return Err(BurstOffloadError::TargetTierInsufficientForJob {
                        target: target_tier,
                        required_min: self.min_target_tier(),
                    });
                }
                if !(64..=16_384).contains(&tile_resolution_px)
                    || !tile_resolution_px.is_power_of_two()
                {
                    return Err(BurstOffloadError::InvalidJobParameter {
                        detail: format!(
                            "tile_resolution_px must be a power of two in 64..=16384, got {tile_resolution_px}"
                        ),
                    });
                }
            }
            Self::CageBake {
                target_tier,
                max_cluster_triangles,
            } => {
                if target_tier < self.min_target_tier() {
                    return Err(BurstOffloadError::TargetTierInsufficientForJob {
                        target: target_tier,
                        required_min: self.min_target_tier(),
                    });
                }
                if !(32..=16_384).contains(&max_cluster_triangles) {
                    return Err(BurstOffloadError::InvalidJobParameter {
                        detail: format!(
                            "max_cluster_triangles must be in 32..=16384, got {max_cluster_triangles}"
                        ),
                    });
                }
            }
        }
        Ok(())
    }
}

/// Mandatory Commons Maturity Tier (`M0`–`M3`, aligned with `WP-SOTA-13B` / `WP-SOTA-18`).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CommonsMaturityTier {
    M0 = 0,
    M1 = 1,
    M2 = 2,
    M3 = 3,
}

impl CommonsMaturityTier {
    pub const fn wire_tag(self) -> u8 {
        self as u8
    }

    pub const fn as_canonical_tag(self) -> &'static str {
        match self {
            Self::M0 => "M0",
            Self::M1 => "M1",
            Self::M2 => "M2",
            Self::M3 => "M3",
        }
    }
}

/// `M0`–`M3` maturity preservation and spectral-integrity attestation for derived burst caches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaturityPreservationClaim {
    pub source_master_maturity: CommonsMaturityTier,
    pub derived_cache_maturity: CommonsMaturityTier,
    pub human_steward_attested: bool,
    pub attested_solely_by_probabilistic_agent: bool,
    pub uses_legacy_hex_color_fallback: bool,
}

impl MaturityPreservationClaim {
    /// Construct a maturity-preserving claim where derived cache inherits exact Master maturity.
    pub const fn preserving(
        tier: CommonsMaturityTier,
        human_steward_attested: bool,
    ) -> Self {
        Self {
            source_master_maturity: tier,
            derived_cache_maturity: tier,
            human_steward_attested,
            attested_solely_by_probabilistic_agent: false,
            uses_legacy_hex_color_fallback: false,
        }
    }

    /// Fail-closed validation preventing unattested maturity upgrades/downgrades and `M2`/`M3` violations.
    pub fn validate(&self) -> Result<(), BurstOffloadError> {
        if self.derived_cache_maturity != self.source_master_maturity
            && !self.human_steward_attested
        {
            return Err(BurstOffloadError::MaturityDriftWithoutAttestation {
                source: self.source_master_maturity,
                derived: self.derived_cache_maturity,
            });
        }
        let highest = if self.derived_cache_maturity >= self.source_master_maturity {
            self.derived_cache_maturity
        } else {
            self.source_master_maturity
        };
        if highest >= CommonsMaturityTier::M2 {
            if self.attested_solely_by_probabilistic_agent {
                return Err(BurstOffloadError::ProbabilisticAgentOnlyDisallowed { tier: highest });
            }
            if self.uses_legacy_hex_color_fallback {
                return Err(BurstOffloadError::LegacyHexColorFallbackDisallowed { tier: highest });
            }
        }
        Ok(())
    }
}

/// Permissive Commons `PC-PAYDOWN-1.0` ODRL human-rights licensing flags.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PcPaydownOdrlPolicy {
    pub policy_id: String,
    pub free_for_natural_persons: bool,
    pub perpetual_fees_prohibited: bool,
    pub attribution_required: bool,
}

impl PcPaydownOdrlPolicy {
    pub fn canonical() -> Self {
        Self {
            policy_id: PC_PAYDOWN_POLICY_ID.to_string(),
            free_for_natural_persons: true,
            perpetual_fees_prohibited: true,
            attribution_required: true,
        }
    }

    /// Fail-closed exact policy validation (rejects whitespace padding or disabled human-rights invariants).
    pub fn validate(&self) -> Result<(), BurstOffloadError> {
        if self.policy_id != PC_PAYDOWN_POLICY_ID
            || !self.free_for_natural_persons
            || !self.perpetual_fees_prohibited
            || !self.attribution_required
        {
            return Err(BurstOffloadError::InvalidPcPaydownOdrlPolicy);
        }
        Ok(())
    }
}

/// Read-only burst offload request from a lower-tier client (`H0`/`H1`+) to an authorized burst backend.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BurstOffloadRequest {
    pub requester_tier: BurstHardwareTier,
    pub job: BurstJobMode,
    pub backend: BurstBackendKind,
    /// Immutable source `.hmc` / `.10d` Master file path (read-only).
    pub master_path: PathBuf,
    /// Destination path for the derived cache artifact (MUST NOT resolve to `master_path`).
    pub derived_cache_output_path: PathBuf,
    /// Must always be `true`; burst peers never hold write leases on the source Master.
    pub read_only_master: bool,
    /// Maximum allowed byte length of the returned derived cache artifact (`> 0`).
    pub max_output_bytes: u64,
    /// Maturity preservation & spectral integrity attestation.
    pub maturity: MaturityPreservationClaim,
    /// Permissive Commons `PC-PAYDOWN-1.0` ODRL policy flags.
    pub odrl_policy: PcPaydownOdrlPolicy,
}

impl BurstOffloadRequest {
    /// Fail-closed contract validation prior to touching disk or dispatching to a burst backend.
    pub fn validate_contract(&self) -> Result<(), BurstOffloadError> {
        if !self.read_only_master {
            return Err(BurstOffloadError::MasterMutationDisallowed);
        }
        self.backend.validate()?;
        self.job.validate()?;
        let target_tier = self.job.target_tier();
        if target_tier <= self.requester_tier {
            return Err(BurstOffloadError::TargetTierNotHigherThanRequester {
                requester: self.requester_tier,
                target: target_tier,
            });
        }
        let max_supported = self.backend.max_supported_tier();
        if target_tier > max_supported {
            return Err(BurstOffloadError::TargetTierExceedsBackendCapability {
                target: target_tier,
                max_supported,
            });
        }
        if self.max_output_bytes == 0 {
            return Err(BurstOffloadError::ZeroMaxOutputBytes);
        }
        self.maturity.validate()?;
        self.odrl_policy.validate()?;
        Ok(())
    }
}

/// Fail-closed errors for read-only burst dispatch and QECP provenance verification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BurstOffloadError {
    UnsupportedSchemaVersion(u16),
    EmptyBackendEndpoint,
    MasterMutationDisallowed,
    MasterOverwriteAttempted,
    MasterMutatedDuringDispatch,
    EmptyMasterFile,
    EmptyDerivedCache,
    DerivedCacheExceedsBudget { actual: u64, max: u64 },
    InvalidProofRenderTier { target: BurstHardwareTier },
    TargetTierNotHigherThanRequester { requester: BurstHardwareTier, target: BurstHardwareTier },
    TargetTierInsufficientForJob { target: BurstHardwareTier, required_min: BurstHardwareTier },
    TargetTierExceedsBackendCapability { target: BurstHardwareTier, max_supported: BurstHardwareTier },
    WorkerTierMismatch { expected: BurstHardwareTier, actual: BurstHardwareTier },
    JobKindTagMismatch { expected: String, actual: String },
    InvalidJobParameter { detail: String },
    ZeroMaxOutputBytes,
    ZeroDigest,
    InvalidHexEncoding(String),
    InvalidSignerDid,
    InvalidPcPaydownOdrlPolicy,
    MaturityDriftWithoutAttestation { source: CommonsMaturityTier, derived: CommonsMaturityTier },
    ProbabilisticAgentOnlyDisallowed { tier: CommonsMaturityTier },
    LegacyHexColorFallbackDisallowed { tier: CommonsMaturityTier },
    UnsupportedQecpAlgorithm { actual: String },
    MissingQecpSignature,
    QecpSigningFailed(String),
    QecpVerificationFailed(String),
    UntrustedSignerKey,
    MasterDigestMismatch,
    DerivedCacheDigestMismatch,
    IoError(String),
    JsonError(String),
}

impl fmt::Display for BurstOffloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for BurstOffloadError {}
