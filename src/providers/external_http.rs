//! FR-API-02..06: Real HTTPS `ExternalBurstAdapter`, OS-Keyring / WellFair Credential
//! Isolation, BLAKE3 `$0.00` Shot Cache, Conditioning Degradation Matrix & Binary
//! `OpenEXR` `QuarantineAdmissionGate` Verification.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Enforces `Sphere::Selfhood` Sanctuary egress gates, zero secret leakage (`[REDACTED]`),
//! and fail-closed OpenEXR 2.0 / ITU-R BT.1702 Harding admission verification.

use etalon_render::studio_story::gate_story_v3::evaluate_harding_itur_bt1702_sequence;
use etalon_render::studio_story::studio_previs::{
    decode_openexr2_header_channels, OPENEXR_MAGIC, OPENEXR_VERSION_SCANLINE, SANCTUARY_POSE_BIT31,
};
use qualia_core_db::crypto::network::aead::{decrypt_in_place, encrypt_in_place};
use qualia_core_db::crypto::network::entropy::fill_os;
use qualia_core_db::crypto::network::kdf::hkdf_sha384;
use qualia_core_db::crypto::network::types::{AEAD_KEY_LEN, AEAD_NONCE_LEN, AEAD_TAG_LEN};
use qualia_core_db::identity::key_vault::{KeyRole, KeyVault};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::process::Command;
use std::sync::atomic::{compiler_fence, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use super::scrubber::{
    enforce_external_disclosure_gate, scrub_outbound_prompt_and_paths, strip_image_metadata_chunks,
    ExplicitExternalDisclosureOverride,
};

const FLICKS_PER_SECOND_F64: f64 = 705_600_000.0;
const MAX_BURST_RESPONSE_BYTES: u64 = 128 * 1024 * 1024;
const MAX_OPENEXR_PIXELS: usize = 67_108_864;
const WELLFAIR_VAULT_MAGIC: [u8; 8] = *b"WFKV0001";
const WELLFAIR_KDF_INFO: &[u8] = b"qualia:wellfair:credential-vault:v1";
const DEFAULT_KEYRING_SERVICE: &str = "webizen.synth.external_burst";

// ============================================================================
// FR-API-02/05: Adapter Capabilities, License Regimes & Full Adapter Trait
// ============================================================================

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AdapterCapabilities {
    pub provider_id: String,
    pub is_external_egress: bool,
    pub supports_depth_z: bool,
    pub supports_normal_octa: bool,
    pub supports_optical_flow: bool,
    pub supports_pose_mask: bool,
    pub supports_cryptomatte: bool,
    pub supports_beauty_proxy: bool,
    pub supports_openexr_response: bool,
    pub max_resolution: (u32, u32),
    pub max_frames_per_burst: usize,
    pub supports_seed_determinism: bool,
    pub rate_aud_per_second: f64,
    pub rate_colab_cu_per_second: f64,
}

impl AdapterCapabilities {
    pub fn full_aov6_provider(
        provider_id: impl Into<String>,
        is_external_egress: bool,
        rate_aud_per_second: f64,
        rate_colab_cu_per_second: f64,
    ) -> Self {
        Self {
            provider_id: provider_id.into(),
            is_external_egress,
            supports_depth_z: true,
            supports_normal_octa: true,
            supports_optical_flow: true,
            supports_pose_mask: true,
            supports_cryptomatte: true,
            supports_beauty_proxy: true,
            supports_openexr_response: true,
            max_resolution: (4096, 4096),
            max_frames_per_burst: 240,
            supports_seed_determinism: true,
            rate_aud_per_second,
            rate_colab_cu_per_second,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderLicenseRegime {
    LocalSanctuaryInalienable,
    PermissiveCommonsPaydown,
    CommercialBurstZeroRetention,
    CloudColabWorkspaceIsolated,
}

impl ProviderLicenseRegime {
    pub const fn spdx_or_policy_id(&self) -> &'static str {
        match self {
            Self::LocalSanctuaryInalienable => "SPC-SANCTUARY-LOCAL-1.0",
            Self::PermissiveCommonsPaydown => "PC-PAYDOWN-1.0",
            Self::CommercialBurstZeroRetention => "COMMERCIAL-API-ZERO-RETENTION",
            Self::CloudColabWorkspaceIsolated => "COLAB-WORKSPACE-ISOLATED",
        }
    }

    pub const fn allows_external_training_on_payload(&self) -> bool {
        false
    }

    pub const fn preserves_author_moral_rights(&self) -> bool {
        true
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CostQuote {
    CachedBlake3Hit {
        estimated_aud: f64,
        cache_path: PathBuf,
    },
    MeteredBurstQuote {
        total_duration_seconds: f64,
        estimated_aud: f64,
        estimated_colab_cu: f64,
        degradation_policy: ConditioningDegradationPolicy,
    },
}

impl CostQuote {
    pub fn estimated_aud(&self) -> f64 {
        match self {
            Self::CachedBlake3Hit { estimated_aud, .. } => *estimated_aud,
            Self::MeteredBurstQuote { estimated_aud, .. } => *estimated_aud,
        }
    }

    pub fn estimated_colab_cu(&self) -> f64 {
        match self {
            Self::CachedBlake3Hit { .. } => 0.0,
            Self::MeteredBurstQuote {
                estimated_colab_cu, ..
            } => *estimated_colab_cu,
        }
    }

    pub fn is_cached_hit(&self) -> bool {
        matches!(self, Self::CachedBlake3Hit { .. })
    }

    pub const fn cache_tag(&self) -> &'static str {
        match self {
            Self::CachedBlake3Hit { .. } => "CACHED_BLAKE3_HIT",
            Self::MeteredBurstQuote { .. } => "METERED_BURST",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConditioningImagePayload {
    pub role: String,
    pub media_type: String,
    pub label: String,
    pub bytes: Vec<u8>,
}

pub struct BurstDispatchRequest<'a> {
    pub shot: &'a super::BurstShotSpec,
    pub prompt: &'a str,
    pub conditioning_images: &'a [ConditioningImagePayload],
    pub available_conditioning: ConditioningInputsAvailability,
    pub disclosure_override: Option<&'a ExplicitExternalDisclosureOverride>,
    pub renders_dir: &'a Path,
    pub quarantine_dir: &'a Path,
    pub max_budget_aud: f64,
    pub max_colab_cu: f64,
    pub fps: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BurstDispatchResult {
    pub shot_id: String,
    pub provider_id: String,
    pub status_tag: String,
    pub cost_quote: CostQuote,
    pub promoted_artifact: super::PromotedShotArtifact,
    pub scrub_audit_blake3: Option<String>,
    pub disclosure_audit_blake3: Option<String>,
    pub degradation_policy: ConditioningDegradationPolicy,
    pub network_requests_made: usize,
}

pub trait ExternalBurstAdapter {
    fn capabilities(&self) -> AdapterCapabilities;
    fn license_regime(&self) -> ProviderLicenseRegime;
    fn estimate_cost(
        &self,
        shot: &super::BurstShotSpec,
        cache: Option<&Blake3ShotCache>,
        available_inputs: &ConditioningInputsAvailability,
    ) -> Result<CostQuote, String>;
    fn dispatch_burst(&self, req: &BurstDispatchRequest<'_>) -> Result<BurstDispatchResult, String>;
}

// ============================================================================
// FR-API-04: ConditioningDegradationMatrix
// ============================================================================

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditioningInputsAvailability {
    pub has_depth_z: bool,
    pub has_normal_octa: bool,
    pub has_optical_flow: bool,
    pub has_pose_mask: bool,
    pub has_beauty_proxy: bool,
    pub has_cryptomatte: bool,
}

impl ConditioningInputsAvailability {
    pub fn full_previs() -> Self {
        Self {
            has_depth_z: true,
            has_normal_octa: true,
            has_optical_flow: true,
            has_pose_mask: true,
            has_beauty_proxy: true,
            has_cryptomatte: true,
        }
    }

    pub fn from_exr_channels(channels: &[String]) -> Self {
        let has = |name: &str| channels.iter().any(|c| c == name);
        Self {
            has_depth_z: has("DepthZ"),
            has_normal_octa: has("NormalOctX") && has("NormalOctY"),
            has_optical_flow: has("MotionX") && has("MotionY"),
            has_pose_mask: has("PoseMask"),
            has_beauty_proxy: has("R") && has("G") && has("B"),
            has_cryptomatte: has("CryptoAsset"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConditioningFidelityTier {
    FullAovLock,
    ReducedGeometricControl,
    MotionUnconstrained,
    PoseUnconstrained,
    BeautyOnlyFallback,
    BlockedInsufficientGuides,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpatialLockMode {
    DepthAndNormalLocked,
    DepthOnlyGuided,
    NormalOnlyGuided,
    UnconstrainedPromptOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TemporalConsistencyMode {
    OpticalFlowWarpGuided,
    KeyframeCrossAttentionOnly,
    LocalOklabReharmonizeRequired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PoseLockMode {
    SkeletonAndMaskLocked,
    DepthSilhouetteProxy,
    UnconstrainedPose,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConditioningDegradationPolicy {
    pub fidelity_tier: ConditioningFidelityTier,
    pub active_channels: Vec<String>,
    pub dropped_channels: Vec<String>,
    pub estimated_fidelity_score: f32,
    pub spatial_lock_mode: SpatialLockMode,
    pub temporal_consistency_mode: TemporalConsistencyMode,
    pub pose_lock_mode: PoseLockMode,
    pub requires_extra_local_qc_oklab_pass: bool,
    pub allow_dispatch_without_explicit_ack: bool,
    pub remediation_notes: Vec<String>,
}

pub struct ConditioningDegradationMatrix;

impl ConditioningDegradationMatrix {
    pub fn evaluate(
        capabilities: &AdapterCapabilities,
        available: &ConditioningInputsAvailability,
    ) -> ConditioningDegradationPolicy {
        let depth_active = capabilities.supports_depth_z && available.has_depth_z;
        let normal_active = capabilities.supports_normal_octa && available.has_normal_octa;
        let flow_active = capabilities.supports_optical_flow && available.has_optical_flow;
        let pose_active = capabilities.supports_pose_mask && available.has_pose_mask;
        let beauty_active = capabilities.supports_beauty_proxy && available.has_beauty_proxy;
        let crypto_active = capabilities.supports_cryptomatte && available.has_cryptomatte;

        let mut active_channels = Vec::new();
        let mut dropped_channels = Vec::new();
        let mut remediation_notes = Vec::new();
        let mut score = 0.0f32;

        if depth_active {
            active_channels.push("DepthZ".to_string());
            score += 0.30;
        } else {
            dropped_channels.push("DepthZ".to_string());
            remediation_notes.push(
                "DepthZ missing or unsupported by provider: falling back from metric z-lock; enforce local Oklab + depth-proxy review."
                    .to_string(),
            );
        }

        if flow_active {
            active_channels.push("OpticalFlow".to_string());
            score += 0.25;
        } else {
            dropped_channels.push("OpticalFlow".to_string());
            remediation_notes.push(
                "OpticalFlow missing or unsupported: temporal warp guidance degraded; tighten ITU-R BT.1702 Harding flicker margin and STU-21 Oklab continuity."
                    .to_string(),
            );
        }

        if pose_active {
            active_channels.push("PoseMask".to_string());
            score += 0.20;
        } else {
            dropped_channels.push("PoseMask".to_string());
            remediation_notes.push(
                "PoseMask missing or unsupported: articulated blocking falls back to depth silhouette or prompt choreography."
                    .to_string(),
            );
        }

        if normal_active {
            active_channels.push("NormalOcta".to_string());
            score += 0.15;
        } else {
            dropped_channels.push("NormalOcta".to_string());
            remediation_notes.push(
                "NormalOcta missing or unsupported: surface micro-orientation lock unavailable."
                    .to_string(),
            );
        }

        if beauty_active {
            active_channels.push("BeautyProxy".to_string());
            score += 0.10;
        } else {
            dropped_channels.push("BeautyProxy".to_string());
            remediation_notes.push(
                "BeautyProxy missing or unsupported: seed color/lighting reference relies purely on prompt tokens."
                    .to_string(),
            );
        }

        if crypto_active {
            active_channels.push("Cryptomatte".to_string());
        } else {
            dropped_channels.push("Cryptomatte".to_string());
        }

        let spatial_lock_mode = match (depth_active, normal_active) {
            (true, true) => SpatialLockMode::DepthAndNormalLocked,
            (true, false) => SpatialLockMode::DepthOnlyGuided,
            (false, true) => SpatialLockMode::NormalOnlyGuided,
            (false, false) => SpatialLockMode::UnconstrainedPromptOnly,
        };

        let temporal_consistency_mode = if flow_active {
            TemporalConsistencyMode::OpticalFlowWarpGuided
        } else if depth_active || beauty_active {
            TemporalConsistencyMode::LocalOklabReharmonizeRequired
        } else {
            TemporalConsistencyMode::KeyframeCrossAttentionOnly
        };

        let pose_lock_mode = if pose_active {
            PoseLockMode::SkeletonAndMaskLocked
        } else if depth_active {
            PoseLockMode::DepthSilhouetteProxy
        } else {
            PoseLockMode::UnconstrainedPose
        };

        let fidelity_tier = if depth_active && flow_active && pose_active && normal_active {
            ConditioningFidelityTier::FullAovLock
        } else if !depth_active && !flow_active && !pose_active && !beauty_active {
            ConditioningFidelityTier::BlockedInsufficientGuides
        } else if !depth_active && !flow_active && !pose_active {
            ConditioningFidelityTier::BeautyOnlyFallback
        } else if !depth_active {
            ConditioningFidelityTier::ReducedGeometricControl
        } else if !flow_active {
            ConditioningFidelityTier::MotionUnconstrained
        } else {
            ConditioningFidelityTier::PoseUnconstrained
        };

        let requires_extra_local_qc_oklab_pass = !depth_active || !flow_active;
        let allow_dispatch_without_explicit_ack = depth_active || pose_active || flow_active;

        ConditioningDegradationPolicy {
            fidelity_tier,
            active_channels,
            dropped_channels,
            estimated_fidelity_score: (score * 1000.0).round() / 1000.0,
            spatial_lock_mode,
            temporal_consistency_mode,
            pose_lock_mode,
            requires_extra_local_qc_oklab_pass,
            allow_dispatch_without_explicit_ack,
            remediation_notes,
        }
    }
}

// ============================================================================
// FR-API-06: CredentialVault (Environment / OS Keyring / Encrypted WellFair Vault)
// ============================================================================

fn zeroize_slice_volatile(buf: &mut [u8]) {
    for b in buf.iter_mut() {
        // SAFETY: `b` points to valid initialized mutable memory within `buf`.
        unsafe { std::ptr::write_volatile(b, 0) };
    }
    compiler_fence(Ordering::SeqCst);
}

pub struct SecretCredential {
    bytes: Vec<u8>,
}

impl SecretCredential {
    pub fn from_string(s: String) -> Result<Self, String> {
        let mut raw = s.into_bytes();
        let trimmed = match std::str::from_utf8(&raw) {
            Ok(text) => text.trim(),
            Err(_) => {
                zeroize_slice_volatile(&mut raw);
                return Err("Credential bytes are not valid UTF-8".to_string());
            }
        };
        if trimmed.is_empty() {
            zeroize_slice_volatile(&mut raw);
            return Err("Credential secret cannot be empty".to_string());
        }
        if trimmed.len() > 4096 {
            zeroize_slice_volatile(&mut raw);
            return Err("Credential secret exceeds 4096-byte bound".to_string());
        }
        let bytes = trimmed.as_bytes().to_vec();
        zeroize_slice_volatile(&mut raw);
        Ok(Self { bytes })
    }

    pub fn from_bytes(mut raw: Vec<u8>) -> Result<Self, String> {
        let trimmed = match std::str::from_utf8(&raw) {
            Ok(text) => text.trim(),
            Err(_) => {
                zeroize_slice_volatile(&mut raw);
                return Err("Credential bytes are not valid UTF-8".to_string());
            }
        };
        if trimmed.is_empty() {
            zeroize_slice_volatile(&mut raw);
            return Err("Credential secret cannot be empty".to_string());
        }
        if trimmed.len() > 4096 {
            zeroize_slice_volatile(&mut raw);
            return Err("Credential secret exceeds 4096-byte bound".to_string());
        }
        let bytes = trimmed.as_bytes().to_vec();
        zeroize_slice_volatile(&mut raw);
        Ok(Self { bytes })
    }

    pub fn expose_str(&self) -> Result<&str, String> {
        std::str::from_utf8(&self.bytes)
            .map_err(|_| "Credential bytes are not valid UTF-8".to_string())
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}

impl Drop for SecretCredential {
    fn drop(&mut self) {
        zeroize_slice_volatile(&mut self.bytes);
        self.bytes.clear();
    }
}

impl fmt::Debug for SecretCredential {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

impl fmt::Display for SecretCredential {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CredentialSource {
    WellFairEncryptedVault { vault_id: String },
    OsKeyring { service: String, account: String },
    EnvironmentVar { var_name: String },
}

pub struct ResolvedCredential {
    pub source: CredentialSource,
    pub secret: SecretCredential,
}

impl fmt::Debug for ResolvedCredential {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResolvedCredential")
            .field("source", &self.source)
            .field("secret", &"[REDACTED]")
            .finish()
    }
}

/// Local encrypted `WellFair` credential vault handle backed by `ChaCha20-Poly1305`,
/// `HKDF-SHA-384`, and OS CSPRNG nonces (`WFKV0001` wire format).
pub struct WellFairVaultHandle {
    vault_path: PathBuf,
    vault_id: String,
    master_key: [u8; 32],
}

impl Drop for WellFairVaultHandle {
    fn drop(&mut self) {
        zeroize_slice_volatile(&mut self.master_key);
    }
}

impl fmt::Debug for WellFairVaultHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WellFairVaultHandle")
            .field("vault_path", &self.vault_path)
            .field("vault_id", &self.vault_id)
            .field("master_key", &"[REDACTED]")
            .finish()
    }
}

impl WellFairVaultHandle {
    pub fn open_with_master_key(
        vault_path: impl Into<PathBuf>,
        vault_id: impl Into<String>,
        master_key: [u8; 32],
    ) -> Result<Self, String> {
        let id = vault_id.into();
        if id.trim().is_empty() {
            return Err("WellFairVaultHandle requires non-empty vault_id".to_string());
        }
        if master_key == [0u8; 32] {
            return Err("WellFairVaultHandle rejects all-zero master_key".to_string());
        }
        Ok(Self {
            vault_path: vault_path.into(),
            vault_id: id,
            master_key,
        })
    }

    /// Anchor the `WellFair` vault master key inside the platform OS credential store
    /// via `qualia_core_db::identity::key_vault::KeyVault::open_native_secure`.
    pub fn open_with_os_keyring_anchor(
        vault_path: impl Into<PathBuf>,
        vault_id: impl Into<String>,
        keyvault_storage_dir: &str,
        create_if_absent: bool,
    ) -> Result<Self, String> {
        let kv = match KeyVault::open_native_secure(keyvault_storage_dir, false) {
            Ok(v) => v,
            Err(_) if create_if_absent => {
                KeyVault::open_native_secure(keyvault_storage_dir, true)?
            }
            Err(e) => return Err(format!("WellFair OS keyring anchor unavailable: {e}")),
        };
        let role_seed = kv.request_role_seed(KeyRole::TransportAead)?;
        Self::open_with_master_key(vault_path, vault_id, role_seed)
    }

    fn build_aad(&self, salt: &[u8; 16]) -> Vec<u8> {
        let id_bytes = self.vault_id.as_bytes();
        let mut aad = Vec::with_capacity(8 + 4 + id_bytes.len() + 16);
        aad.extend_from_slice(&WELLFAIR_VAULT_MAGIC);
        aad.extend_from_slice(&(id_bytes.len() as u32).to_le_bytes());
        aad.extend_from_slice(id_bytes);
        aad.extend_from_slice(salt);
        aad
    }

    fn derive_aead_key(&self, salt: &[u8; 16]) -> Result<[u8; AEAD_KEY_LEN], String> {
        let mut aead_key = [0u8; AEAD_KEY_LEN];
        hkdf_sha384(Some(salt), &self.master_key, WELLFAIR_KDF_INFO, &mut aead_key)
            .map_err(|e| format!("WellFair vault HKDF-SHA384 failed: {e:?}"))?;
        Ok(aead_key)
    }

    fn read_decrypted_map(&self) -> Result<BTreeMap<String, String>, String> {
        if !self.vault_path.is_file() {
            return Ok(BTreeMap::new());
        }
        let wire = fs::read(&self.vault_path)
            .map_err(|e| format!("Read encrypted WellFair vault failed: {e}"))?;
        let header_len = 8 + 16 + AEAD_NONCE_LEN;
        if wire.len() < header_len + AEAD_TAG_LEN || wire[0..8] != WELLFAIR_VAULT_MAGIC {
            return Err("Malformed or unsupported WellFair encrypted vault header".to_string());
        }
        let mut salt = [0u8; 16];
        salt.copy_from_slice(&wire[8..24]);
        let mut nonce = [0u8; AEAD_NONCE_LEN];
        nonce.copy_from_slice(&wire[24..36]);

        let ct_end = wire.len() - AEAD_TAG_LEN;
        let mut tag = [0u8; AEAD_TAG_LEN];
        tag.copy_from_slice(&wire[ct_end..]);

        let mut buf = wire[header_len..ct_end].to_vec();
        let aad = self.build_aad(&salt);
        let mut aead_key = self.derive_aead_key(&salt)?;
        let dec_res = decrypt_in_place(&aead_key, &nonce, &aad, &mut buf, &tag);
        zeroize_slice_volatile(&mut aead_key);

        if dec_res.is_err() {
            zeroize_slice_volatile(&mut buf);
            return Err(
                "WellFair vault ChaCha20-Poly1305 authentication failed (wrong key or tampered vault)"
                    .to_string(),
            );
        }

        let map_res: Result<BTreeMap<String, String>, String> = serde_json::from_slice(&buf)
            .map_err(|e| format!("WellFair vault JSON decode failed: {e}"));
        zeroize_slice_volatile(&mut buf);
        map_res
    }

    pub fn store_secret(&self, account: &str, secret: &str) -> Result<(), String> {
        if account.trim().is_empty() || secret.trim().is_empty() {
            return Err("WellFair vault account and secret must be non-empty".to_string());
        }
        let mut map = self.read_decrypted_map()?;
        map.insert(account.to_string(), secret.to_string());

        let mut plaintext = serde_json::to_vec(&map).map_err(|e| e.to_string())?;
        for (_, v) in std::mem::take(&mut map) {
            let mut b = v.into_bytes();
            zeroize_slice_volatile(&mut b);
        }

        let mut salt = [0u8; 16];
        let mut nonce = [0u8; AEAD_NONCE_LEN];
        fill_os(&mut salt).map_err(|e| format!("OS CSPRNG salt failure: {e:?}"))?;
        fill_os(&mut nonce).map_err(|e| format!("OS CSPRNG nonce failure: {e:?}"))?;

        let aad = self.build_aad(&salt);
        let mut aead_key = self.derive_aead_key(&salt)?;
        let mut tag = [0u8; AEAD_TAG_LEN];
        let enc_res = encrypt_in_place(&aead_key, &nonce, &aad, &mut plaintext, &mut tag);
        zeroize_slice_volatile(&mut aead_key);
        if enc_res.is_err() {
            zeroize_slice_volatile(&mut plaintext);
            return Err("WellFair vault ChaCha20-Poly1305 encryption failed".to_string());
        }

        if let Some(parent) = self.vault_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        let mut wire =
            Vec::with_capacity(8 + 16 + AEAD_NONCE_LEN + plaintext.len() + AEAD_TAG_LEN);
        wire.extend_from_slice(&WELLFAIR_VAULT_MAGIC);
        wire.extend_from_slice(&salt);
        wire.extend_from_slice(&nonce);
        wire.extend_from_slice(&plaintext);
        wire.extend_from_slice(&tag);
        zeroize_slice_volatile(&mut plaintext);

        let tmp_path = self.vault_path.with_extension("wfvault.tmp");
        fs::write(&tmp_path, &wire).map_err(|e| e.to_string())?;
        zeroize_slice_volatile(&mut wire);
        fs::rename(&tmp_path, &self.vault_path).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn load_secret(&self, account: &str) -> Result<Option<SecretCredential>, String> {
        let mut map = self.read_decrypted_map()?;
        let found = map.remove(account);
        for (_, v) in std::mem::take(&mut map) {
            let mut b = v.into_bytes();
            zeroize_slice_volatile(&mut b);
        }
        match found {
            Some(s) => Ok(Some(SecretCredential::from_string(s)?)),
            None => Ok(None),
        }
    }
}

pub trait OsKeyringBackend: Send + Sync {
    fn backend_name(&self) -> &'static str;
    fn lookup(&self, service: &str, account: &str) -> Result<Option<SecretCredential>, String>;
}

#[derive(Debug, Default)]
pub struct PlatformOsKeyring;

impl OsKeyringBackend for PlatformOsKeyring {
    fn backend_name(&self) -> &'static str {
        #[cfg(target_os = "macos")]
        {
            "macos-keychain"
        }
        #[cfg(target_os = "linux")]
        {
            "freedesktop-secret-service"
        }
        #[cfg(target_os = "windows")]
        {
            "windows-credential-manager"
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
        {
            "os-keyring-unsupported"
        }
    }

    fn lookup(&self, service: &str, account: &str) -> Result<Option<SecretCredential>, String> {
        #[cfg(target_os = "macos")]
        {
            let out = Command::new("/usr/bin/security")
                .args(["find-generic-password", "-s", service, "-a", account, "-w"])
                .output();
            if let Ok(o) = out {
                if o.status.success() {
                    let s = String::from_utf8(o.stdout)
                        .map_err(|_| "macOS Keychain item is not UTF-8".to_string())?;
                    return Ok(Some(SecretCredential::from_string(s)?));
                }
            }
            return Ok(None);
        }

        #[cfg(target_os = "linux")]
        {
            let out = Command::new("secret-tool")
                .args(["lookup", "service", service, "account", account])
                .output();
            if let Ok(o) = out {
                if o.status.success() {
                    let s = String::from_utf8(o.stdout)
                        .map_err(|_| "Secret Service item is not UTF-8".to_string())?;
                    return Ok(Some(SecretCredential::from_string(s)?));
                }
            }
            return Ok(None);
        }

        #[cfg(target_os = "windows")]
        {
            // Windows credential isolation anchors the local WellFair encrypted vault
            // master key in Windows Credential Manager via `WellFairVaultHandle::open_with_os_keyring_anchor`
            // (`qualia_core_db::identity::key_vault::KeyVault::open_native_secure`).
            let _ = (service, account);
            Ok(None)
        }

        #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
        {
            let _ = (service, account);
            Ok(None)
        }
    }
}

pub struct InMemoryKeyringBackend {
    entries: Mutex<BTreeMap<(String, String), Vec<u8>>>,
}

impl Default for InMemoryKeyringBackend {
    fn default() -> Self {
        Self {
            entries: Mutex::new(BTreeMap::new()),
        }
    }
}

impl InMemoryKeyringBackend {
    pub fn insert(
        &self,
        service: impl Into<String>,
        account: impl Into<String>,
        secret: impl Into<String>,
    ) {
        if let Ok(mut guard) = self.entries.lock() {
            guard.insert(
                (service.into(), account.into()),
                secret.into().into_bytes(),
            );
        }
    }
}

impl fmt::Debug for InMemoryKeyringBackend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("InMemoryKeyringBackend { entries: [REDACTED] }")
    }
}

impl Drop for InMemoryKeyringBackend {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.entries.lock() {
            for (_, v) in guard.iter_mut() {
                zeroize_slice_volatile(v);
            }
            guard.clear();
        }
    }
}

impl OsKeyringBackend for InMemoryKeyringBackend {
    fn backend_name(&self) -> &'static str {
        "in-memory-keyring"
    }

    fn lookup(&self, service: &str, account: &str) -> Result<Option<SecretCredential>, String> {
        let guard = self
            .entries
            .lock()
            .map_err(|_| "Keyring lock poisoned".to_string())?;
        match guard.get(&(service.to_string(), account.to_string())) {
            Some(v) => Ok(Some(SecretCredential::from_bytes(v.clone())?)),
            None => Ok(None),
        }
    }
}

pub struct CredentialVault {
    wellfair_vault: Option<WellFairVaultHandle>,
    keyring: Box<dyn OsKeyringBackend>,
    keyring_service: String,
    env_overrides: BTreeMap<String, Vec<u8>>,
    allow_process_env: bool,
}

impl fmt::Debug for CredentialVault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CredentialVault")
            .field("wellfair_vault", &self.wellfair_vault)
            .field("keyring_backend", &self.keyring.backend_name())
            .field("keyring_service", &self.keyring_service)
            .field("env_overrides", &"[REDACTED]")
            .field("allow_process_env", &self.allow_process_env)
            .finish()
    }
}

impl Drop for CredentialVault {
    fn drop(&mut self) {
        for (_, v) in self.env_overrides.iter_mut() {
            zeroize_slice_volatile(v);
        }
        self.env_overrides.clear();
    }
}

impl CredentialVault {
    pub fn production(wellfair_vault: Option<WellFairVaultHandle>) -> Self {
        Self {
            wellfair_vault,
            keyring: Box::new(PlatformOsKeyring),
            keyring_service: DEFAULT_KEYRING_SERVICE.to_string(),
            env_overrides: BTreeMap::new(),
            allow_process_env: true,
        }
    }

    pub fn with_keyring(
        wellfair_vault: Option<WellFairVaultHandle>,
        keyring: Box<dyn OsKeyringBackend>,
        allow_process_env: bool,
    ) -> Self {
        Self {
            wellfair_vault,
            keyring,
            keyring_service: DEFAULT_KEYRING_SERVICE.to_string(),
            env_overrides: BTreeMap::new(),
            allow_process_env,
        }
    }

    pub fn with_env_override(
        mut self,
        var_name: impl Into<String>,
        secret_value: impl Into<String>,
    ) -> Self {
        self.env_overrides
            .insert(var_name.into(), secret_value.into().into_bytes());
        self
    }

    fn canonical_env_var(provider_id: &str) -> String {
        let mut out = String::from("SYNTH_BURST_");
        for ch in provider_id.chars() {
            if ch.is_ascii_alphanumeric() {
                out.push(ch.to_ascii_uppercase());
            } else {
                out.push('_');
            }
        }
        out.push_str("_API_KEY");
        out
    }

    pub fn resolve(
        &self,
        provider_id: &str,
        env_var_hint: Option<&str>,
    ) -> Result<ResolvedCredential, String> {
        // 1. Local encrypted WellFair vault handle
        if let Some(vault) = &self.wellfair_vault {
            if let Some(secret) = vault.load_secret(provider_id)? {
                return Ok(ResolvedCredential {
                    source: CredentialSource::WellFairEncryptedVault {
                        vault_id: vault.vault_id.clone(),
                    },
                    secret,
                });
            }
        }

        // 2. OS Keyring lookup
        if let Some(secret) = self.keyring.lookup(&self.keyring_service, provider_id)? {
            return Ok(ResolvedCredential {
                source: CredentialSource::OsKeyring {
                    service: self.keyring_service.clone(),
                    account: provider_id.to_string(),
                },
                secret,
            });
        }

        // 3. Explicit environment variable(s)
        let mut candidate_vars = Vec::new();
        if let Some(hint) = env_var_hint {
            let trimmed = hint.trim();
            if !trimmed.is_empty() {
                candidate_vars.push(trimmed.to_string());
            }
        }
        let canonical = Self::canonical_env_var(provider_id);
        if !candidate_vars.contains(&canonical) {
            candidate_vars.push(canonical);
        }

        for var_name in candidate_vars {
            if let Some(val) = self.env_overrides.get(&var_name) {
                if !val.iter().all(|b| b.is_ascii_whitespace()) {
                    return Ok(ResolvedCredential {
                        source: CredentialSource::EnvironmentVar { var_name },
                        secret: SecretCredential::from_bytes(val.clone())?,
                    });
                }
            }
            if self.allow_process_env {
                if let Ok(val) = std::env::var(&var_name) {
                    if !val.trim().is_empty() {
                        return Ok(ResolvedCredential {
                            source: CredentialSource::EnvironmentVar { var_name },
                            secret: SecretCredential::from_string(val)?,
                        });
                    }
                }
            }
        }

        Err(format!(
            "CredentialVault: no credential found for provider `{provider_id}` in WellFair encrypted vault, OS keyring, or environment"
        ))
    }
}

// ============================================================================
// FR-API-03: Blake3ShotCache ($0.00 Cached Hit Skipping Network)
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedShotFrameRecord {
    pub path: PathBuf,
    pub blake3_hex: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedShotManifest {
    pub schema: String,
    pub shot_id: String,
    pub shot_recipe_blake3: String,
    pub frames: Vec<CachedShotFrameRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CachedShotHit {
    pub cache_path: PathBuf,
    pub frame_paths: Vec<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct Blake3ShotCache {
    renders_dir: PathBuf,
}

impl Blake3ShotCache {
    pub fn new(renders_dir: impl Into<PathBuf>) -> Self {
        Self {
            renders_dir: renders_dir.into(),
        }
    }

    fn validate_recipe_key(key: &str) -> Result<&str, String> {
        let trimmed = key.trim();
        if trimmed.is_empty()
            || trimmed.len() > 128
            || !trimmed
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err("Invalid shot_recipe_blake3 cache key".to_string());
        }
        Ok(trimmed)
    }

    fn index_file_path(&self, recipe_key: &str) -> PathBuf {
        self.renders_dir
            .join(".blake3_cache")
            .join(format!("{recipe_key}.json"))
    }

    pub fn lookup(&self, shot: &super::BurstShotSpec) -> Result<Option<CachedShotHit>, String> {
        let recipe = Self::validate_recipe_key(&shot.shot_recipe_blake3)?;

        // 1. Check `.blake3_cache/<recipe>.json` manifest
        let index_path = self.index_file_path(recipe);
        if index_path.is_file() {
            let raw = fs::read(&index_path).map_err(|e| e.to_string())?;
            let manifest: CachedShotManifest = serde_json::from_slice(&raw)
                .map_err(|e| format!("Corrupt Blake3ShotCache manifest: {e}"))?;
            if manifest.shot_recipe_blake3 == recipe && !manifest.frames.is_empty() {
                let mut frame_paths = Vec::with_capacity(manifest.frames.len());
                let mut all_valid = true;
                for frame in &manifest.frames {
                    if !frame.path.is_file() {
                        all_valid = false;
                        break;
                    }
                    let bytes = fs::read(&frame.path).map_err(|e| e.to_string())?;
                    let actual_b3 = blake3::hash(&bytes).to_hex().to_string();
                    if actual_b3 != frame.blake3_hex
                        || decode_openexr2_header_channels(&bytes).is_err()
                    {
                        all_valid = false;
                        break;
                    }
                    frame_paths.push(frame.path.clone());
                }
                if all_valid {
                    let cache_path = frame_paths[0].clone();
                    return Ok(Some(CachedShotHit {
                        cache_path,
                        frame_paths,
                    }));
                }
            }
        }

        // 2. Check direct recipe-addressed OpenEXR file layouts under `renders/`
        let direct_candidates = [
            self.renders_dir.join(format!("{recipe}.exr")),
            self.renders_dir.join(recipe).join("frame_000.exr"),
            self.renders_dir
                .join("by_recipe")
                .join(recipe)
                .join("frame_000.exr"),
        ];
        for cand in direct_candidates {
            if cand.is_file() {
                let bytes = fs::read(&cand).map_err(|e| e.to_string())?;
                if decode_openexr2_header_channels(&bytes).is_ok() {
                    return Ok(Some(CachedShotHit {
                        cache_path: cand.clone(),
                        frame_paths: vec![cand],
                    }));
                }
            }
        }

        Ok(None)
    }

    pub fn record_promoted(
        &self,
        shot: &super::BurstShotSpec,
        frame_paths: &[PathBuf],
    ) -> Result<PathBuf, String> {
        let recipe = Self::validate_recipe_key(&shot.shot_recipe_blake3)?;
        if frame_paths.is_empty() {
            return Err("Cannot cache empty promoted frame list".to_string());
        }
        let mut records = Vec::with_capacity(frame_paths.len());
        for p in frame_paths {
            let bytes = fs::read(p).map_err(|e| e.to_string())?;
            let (width, height, _) = decode_openexr2_header_channels(&bytes)?;
            records.push(CachedShotFrameRecord {
                path: p.clone(),
                blake3_hex: blake3::hash(&bytes).to_hex().to_string(),
                width,
                height,
            });
        }
        let manifest = CachedShotManifest {
            schema: "synth.blake3-shot-cache/v1".to_string(),
            shot_id: shot.shot_id.clone(),
            shot_recipe_blake3: recipe.to_string(),
            frames: records,
        };
        let index_path = self.index_file_path(recipe);
        if let Some(parent) = index_path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let encoded = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
        let tmp = index_path.with_extension("json.tmp");
        fs::write(&tmp, &encoded).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &index_path).map_err(|e| e.to_string())?;
        Ok(index_path)
    }
}

// ============================================================================
// OpenEXR 2.0 Real Scanline Decoder & QuarantineAdmissionGate Integration
// ============================================================================

#[derive(Clone, Debug, PartialEq)]
pub struct DecodedOpenExrFrame {
    pub width: u32,
    pub height: u32,
    pub channels: Vec<String>,
    pub rgba_pixels: Vec<[f32; 4]>,
    pub has_sanctuary_bit31_pose: bool,
    pub non_finite_aux_samples: usize,
}

#[derive(Clone, Debug)]
struct ExrChannelMeta {
    name: String,
    pixel_type: i32,
    byte_size: usize,
}

fn f16_to_f32(bits: u16) -> f32 {
    let sign = ((bits & 0x8000) as u32) << 16;
    let exp = (bits >> 10) & 0x1F;
    let mant = (bits & 0x03FF) as u32;
    let f32_bits = if exp == 0 {
        if mant == 0 {
            sign
        } else {
            let mut m = mant;
            let mut e_val: i32 = 127 - 14;
            while (m & 0x0400) == 0 {
                m <<= 1;
                e_val -= 1;
            }
            m &= 0x03FF;
            sign | ((e_val as u32) << 23) | (m << 13)
        }
    } else if exp == 31 {
        if mant == 0 {
            sign | 0x7F80_0000
        } else {
            sign | 0x7FC0_0000 | (mant << 13)
        }
    } else {
        let e32 = (exp as u32) + (127 - 15);
        sign | (e32 << 23) | (mant << 13)
    };
    f32::from_bits(f32_bits)
}

/// Real binary OpenEXR 2.0 uncompressed (`NO_COMPRESSION`) scanline decoder for
/// `FLOAT` (32-bit), `HALF` (16-bit), and `UINT` channels. Fails closed on any
/// header corruption, missing `R`/`G`/`B` channels, or truncated scanline offsets.
pub fn decode_openexr2_scanline_rgba(exr_bytes: &[u8]) -> Result<DecodedOpenExrFrame, String> {
    if exr_bytes.len() < 32 || exr_bytes[0..4] != OPENEXR_MAGIC {
        return Err("Invalid OpenEXR 2.0 magic header".to_string());
    }
    let ver = u32::from_le_bytes([exr_bytes[4], exr_bytes[5], exr_bytes[6], exr_bytes[7]]);
    if (ver & 0xFF) != OPENEXR_VERSION_SCANLINE {
        return Err(format!("Unsupported OpenEXR version: {}", ver & 0xFF));
    }
    if (ver & 0x1A00) != 0 {
        return Err("Tiled, deep, or multipart OpenEXR is unsupported in scanline quarantine".to_string());
    }

    let mut cursor = 8usize;
    let mut channels: Vec<ExrChannelMeta> = Vec::new();
    let mut compression: Option<u8> = None;
    let mut data_window: Option<(i32, i32, i32, i32)> = None;

    while cursor < exr_bytes.len() {
        if exr_bytes[cursor] == 0 {
            cursor += 1;
            break;
        }
        let name_end = exr_bytes[cursor..]
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| "Unterminated OpenEXR attribute name".to_string())?
            + cursor;
        let attr_name = core::str::from_utf8(&exr_bytes[cursor..name_end])
            .map_err(|_| "Invalid UTF-8 OpenEXR attribute name".to_string())?;
        cursor = name_end + 1;

        let type_end = exr_bytes[cursor..]
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| "Unterminated OpenEXR attribute type".to_string())?
            + cursor;
        cursor = type_end + 1;

        if cursor + 4 > exr_bytes.len() {
            return Err("Truncated OpenEXR attribute size".to_string());
        }
        let size_i32 = i32::from_le_bytes([
            exr_bytes[cursor],
            exr_bytes[cursor + 1],
            exr_bytes[cursor + 2],
            exr_bytes[cursor + 3],
        ]);
        if size_i32 < 0 {
            return Err("Negative OpenEXR attribute size".to_string());
        }
        let size = size_i32 as usize;
        cursor += 4;
        if cursor + size > exr_bytes.len() {
            return Err("Truncated OpenEXR attribute payload".to_string());
        }
        let payload = &exr_bytes[cursor..cursor + size];
        cursor += size;

        if attr_name == "channels" {
            let mut c = 0usize;
            while c < payload.len() && payload[c] != 0 {
                let c_end = payload[c..]
                    .iter()
                    .position(|&b| b == 0)
                    .ok_or_else(|| "Malformed OpenEXR chlist".to_string())?
                    + c;
                let cname = core::str::from_utf8(&payload[c..c_end])
                    .map_err(|_| "Invalid UTF-8 channel name".to_string())?
                    .to_string();
                let meta_off = c_end + 1;
                if meta_off + 16 > payload.len() {
                    return Err("Truncated OpenEXR channel descriptor".to_string());
                }
                let pixel_type = i32::from_le_bytes([
                    payload[meta_off],
                    payload[meta_off + 1],
                    payload[meta_off + 2],
                    payload[meta_off + 3],
                ]);
                let x_sampling = i32::from_le_bytes([
                    payload[meta_off + 8],
                    payload[meta_off + 9],
                    payload[meta_off + 10],
                    payload[meta_off + 11],
                ]);
                let y_sampling = i32::from_le_bytes([
                    payload[meta_off + 12],
                    payload[meta_off + 13],
                    payload[meta_off + 14],
                    payload[meta_off + 15],
                ]);
                if x_sampling != 1 || y_sampling != 1 {
                    return Err("Subsampled OpenEXR channels unsupported".to_string());
                }
                let byte_size = match pixel_type {
                    0 => 4, // UINT
                    1 => 2, // HALF
                    2 => 4, // FLOAT
                    other => {
                        return Err(format!("Unsupported OpenEXR pixel_type: {other}"));
                    }
                };
                channels.push(ExrChannelMeta {
                    name: cname,
                    pixel_type,
                    byte_size,
                });
                c = meta_off + 16;
            }
        } else if attr_name == "compression" && payload.len() == 1 {
            compression = Some(payload[0]);
        } else if attr_name == "dataWindow" && payload.len() == 16 {
            let x_min = i32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]);
            let y_min = i32::from_le_bytes([payload[4], payload[5], payload[6], payload[7]]);
            let x_max = i32::from_le_bytes([payload[8], payload[9], payload[10], payload[11]]);
            let y_max = i32::from_le_bytes([payload[12], payload[13], payload[14], payload[15]]);
            data_window = Some((x_min, y_min, x_max, y_max));
        }
    }

    if compression != Some(0) {
        return Err(format!(
            "Unsupported OpenEXR compression {:?} (expected 0 NO_COMPRESSION)",
            compression
        ));
    }
    let (x_min, y_min, x_max, y_max) =
        data_window.ok_or_else(|| "OpenEXR missing dataWindow attribute".to_string())?;
    if x_max < x_min || y_max < y_min {
        return Err("Invalid OpenEXR dataWindow bounds".to_string());
    }
    let width = (i64::from(x_max) - i64::from(x_min) + 1) as usize;
    let height = (i64::from(y_max) - i64::from(y_min) + 1) as usize;
    let pixel_count = width
        .checked_mul(height)
        .ok_or_else(|| "OpenEXR pixel dimensions overflow".to_string())?;
    if pixel_count == 0 || pixel_count > MAX_OPENEXR_PIXELS {
        return Err(format!(
            "OpenEXR pixel dimensions {width}x{height} out of bounds"
        ));
    }

    let r_idx = channels.iter().position(|c| c.name == "R");
    let g_idx = channels.iter().position(|c| c.name == "G");
    let b_idx = channels.iter().position(|c| c.name == "B");
    if r_idx.is_none() || g_idx.is_none() || b_idx.is_none() {
        return Err("OpenEXR missing canonical R/G/B beauty channels".to_string());
    }
    let a_idx = channels.iter().position(|c| c.name == "A");
    let pose_idx = channels.iter().position(|c| c.name == "PoseMask");

    let offset_table_bytes = height
        .checked_mul(8)
        .ok_or_else(|| "OpenEXR offset table overflow".to_string())?;
    if cursor + offset_table_bytes > exr_bytes.len() {
        return Err("Truncated OpenEXR scanline offset table".to_string());
    }

    let bytes_per_pixel_all_channels: usize = channels.iter().map(|c| c.byte_size).sum();
    let expected_row_bytes = width
        .checked_mul(bytes_per_pixel_all_channels)
        .ok_or_else(|| "OpenEXR scanline byte size overflow".to_string())?;

    let mut rgba_pixels = vec![[0.0f32, 0.0, 0.0, 1.0]; pixel_count];
    let mut seen_rows = vec![false; height];
    let mut has_sanctuary_bit31_pose = false;
    let mut non_finite_aux_samples = 0usize;

    for row_slot in 0..height {
        let off_pos = cursor + row_slot * 8;
        let chunk_off = u64::from_le_bytes([
            exr_bytes[off_pos],
            exr_bytes[off_pos + 1],
            exr_bytes[off_pos + 2],
            exr_bytes[off_pos + 3],
            exr_bytes[off_pos + 4],
            exr_bytes[off_pos + 5],
            exr_bytes[off_pos + 6],
            exr_bytes[off_pos + 7],
        ]) as usize;

        if chunk_off.checked_add(8).is_none_or(|end| end > exr_bytes.len()) {
            return Err("OpenEXR scanline offset out of bounds".to_string());
        }
        let y_coord = i32::from_le_bytes([
            exr_bytes[chunk_off],
            exr_bytes[chunk_off + 1],
            exr_bytes[chunk_off + 2],
            exr_bytes[chunk_off + 3],
        ]);
        let payload_len = i32::from_le_bytes([
            exr_bytes[chunk_off + 4],
            exr_bytes[chunk_off + 5],
            exr_bytes[chunk_off + 6],
            exr_bytes[chunk_off + 7],
        ]);
        if y_coord < y_min || y_coord > y_max {
            return Err("OpenEXR scanline y_coord outside dataWindow".to_string());
        }
        let row = (y_coord - y_min) as usize;
        if seen_rows[row] {
            return Err("Duplicate OpenEXR scanline index".to_string());
        }
        seen_rows[row] = true;

        if payload_len < 0 || (payload_len as usize) != expected_row_bytes {
            return Err(format!(
                "OpenEXR scanline payload size mismatch: expected {expected_row_bytes}, got {payload_len}"
            ));
        }
        let data_start = chunk_off + 8;
        let data_end = data_start + expected_row_bytes;
        if data_end > exr_bytes.len() {
            return Err("Truncated OpenEXR scanline pixel data".to_string());
        }
        let row_slice = &exr_bytes[data_start..data_end];
        let mut ch_off = 0usize;
        for (ch_i, ch) in channels.iter().enumerate() {
            let ch_bytes = width * ch.byte_size;
            let ch_data = &row_slice[ch_off..ch_off + ch_bytes];
            let target_lane = if Some(ch_i) == r_idx {
                Some(0usize)
            } else if Some(ch_i) == g_idx {
                Some(1usize)
            } else if Some(ch_i) == b_idx {
                Some(2usize)
            } else if Some(ch_i) == a_idx {
                Some(3usize)
            } else {
                None
            };
            let is_pose = Some(ch_i) == pose_idx;

            for x in 0..width {
                match ch.pixel_type {
                    2 => {
                        let raw_bits = u32::from_le_bytes([
                            ch_data[x * 4],
                            ch_data[x * 4 + 1],
                            ch_data[x * 4 + 2],
                            ch_data[x * 4 + 3],
                        ]);
                        let v = f32::from_bits(raw_bits);
                        if let Some(lane) = target_lane {
                            rgba_pixels[row * width + x][lane] = v;
                        } else if !v.is_finite() {
                            non_finite_aux_samples += 1;
                        }
                        if is_pose
                            && ((v.is_finite() && v >= (SANCTUARY_POSE_BIT31 as f32))
                                || (raw_bits & SANCTUARY_POSE_BIT31) != 0)
                        {
                            has_sanctuary_bit31_pose = true;
                        }
                    }
                    1 => {
                        let raw_half = u16::from_le_bytes([ch_data[x * 2], ch_data[x * 2 + 1]]);
                        let v = f16_to_f32(raw_half);
                        if let Some(lane) = target_lane {
                            rgba_pixels[row * width + x][lane] = v;
                        } else if !v.is_finite() {
                            non_finite_aux_samples += 1;
                        }
                        if is_pose
                            && ((raw_half & 0x8000) != 0
                                || (v.is_finite() && v >= (SANCTUARY_POSE_BIT31 as f32)))
                        {
                            has_sanctuary_bit31_pose = true;
                        }
                    }
                    _ => {
                        let raw_u32 = u32::from_le_bytes([
                            ch_data[x * 4],
                            ch_data[x * 4 + 1],
                            ch_data[x * 4 + 2],
                            ch_data[x * 4 + 3],
                        ]);
                        if let Some(lane) = target_lane {
                            rgba_pixels[row * width + x][lane] = raw_u32 as f32;
                        }
                        if is_pose && (raw_u32 & SANCTUARY_POSE_BIT31) != 0 {
                            has_sanctuary_bit31_pose = true;
                        }
                    }
                }
            }
            ch_off += ch_bytes;
        }
    }

    Ok(DecodedOpenExrFrame {
        width: width as u32,
        height: height as u32,
        channels: channels.into_iter().map(|c| c.name).collect(),
        rgba_pixels,
        has_sanctuary_bit31_pose,
        non_finite_aux_samples,
    })
}

impl super::QuarantineAdmissionGate {
    /// Stage raw inbound binary `OpenEXR 2.0` frames into `quarantine_dir`, decode and verify
    /// OpenEXR scanline integrity + `< 3.0 Hz` ITU-R BT.1702 Harding flash + `NaN`/Inf cleanliness
    /// across all beauty and auxiliary channels + `SANCTUARY_POSE_BIT31` quarantine denial, and
    /// atomically promote verified frames into `renders_dir/{shot_id}/frame_XXX.exr`.
    pub fn admit_inbound_openexr_frames(
        shot: &super::BurstShotSpec,
        raw_frames: &[Vec<u8>],
        quarantine_dir: &Path,
        renders_dir: &Path,
        fps: f32,
    ) -> Result<super::PromotedShotArtifact, String> {
        if raw_frames.is_empty() {
            return Err("QuarantineAdmissionGate rejected empty inbound burst payload".to_string());
        }
        fs::create_dir_all(quarantine_dir).map_err(|e| e.to_string())?;
        fs::create_dir_all(renders_dir).map_err(|e| e.to_string())?;

        let mut q_paths = Vec::with_capacity(raw_frames.len());
        let mut decoded_rgba = Vec::with_capacity(raw_frames.len());
        let mut expected_dims: Option<(u32, u32)> = None;

        for (idx, frame_bytes) in raw_frames.iter().enumerate() {
            let q_path = quarantine_dir.join(format!("{}_f{idx:03}.exr", shot.shot_id));
            fs::write(&q_path, frame_bytes).map_err(|e| e.to_string())?;
            q_paths.push(q_path);

            let decoded = match decode_openexr2_scanline_rgba(frame_bytes) {
                Ok(d) => d,
                Err(e) => {
                    for p in &q_paths {
                        let _ = fs::remove_file(p);
                    }
                    return Err(format!(
                        "QuarantineAdmissionGate rejected malformed OpenEXR frame {idx} for `{}`: {e}",
                        shot.shot_id
                    ));
                }
            };
            if decoded.has_sanctuary_bit31_pose {
                for p in &q_paths {
                    let _ = fs::remove_file(p);
                }
                return Err(format!(
                    "QuarantineAdmissionGate permission_denied: inbound OpenEXR frame {idx} for `{}` contains unmasked SANCTUARY_POSE_BIT31 natural-person pixels",
                    shot.shot_id
                ));
            }
            if decoded.non_finite_aux_samples > 0 {
                for p in &q_paths {
                    let _ = fs::remove_file(p);
                }
                return Err(format!(
                    "QuarantineAdmissionGate rejected inbound OpenEXR frame {idx} for `{}`: non_finite_aux_samples={}",
                    shot.shot_id, decoded.non_finite_aux_samples
                ));
            }
            match expected_dims {
                Some(dims) if dims != (decoded.width, decoded.height) => {
                    for p in &q_paths {
                        let _ = fs::remove_file(p);
                    }
                    return Err(format!(
                        "QuarantineAdmissionGate rejected inconsistent frame dimensions for `{}`",
                        shot.shot_id
                    ));
                }
                None => expected_dims = Some((decoded.width, decoded.height)),
                _ => {}
            }
            decoded_rgba.push(decoded.rgba_pixels);
        }

        let report = evaluate_harding_itur_bt1702_sequence(&decoded_rgba, fps, 3.0);
        if !report.finite_clean || !report.harding_safe {
            for p in &q_paths {
                let _ = fs::remove_file(p);
            }
            return Err(format!(
                "QuarantineAdmissionGate rejected inbound burst for `{}`: flash={:.2} Hz (limit < 3.0 Hz), nan_inf_pixels={}",
                shot.shot_id, report.max_flash_hz, report.nan_or_inf_pixels
            ));
        }

        let shot_render_dir = renders_dir.join(&shot.shot_id);
        fs::create_dir_all(&shot_render_dir).map_err(|e| e.to_string())?;
        let mut promoted_exr_paths = Vec::with_capacity(q_paths.len());
        for (idx, q_path) in q_paths.into_iter().enumerate() {
            let dest = shot_render_dir.join(format!("frame_{idx:03}.exr"));
            let tmp = shot_render_dir.join(format!("frame_{idx:03}.exr.tmp"));
            fs::copy(&q_path, &tmp).map_err(|e| e.to_string())?;
            fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
            let _ = fs::remove_file(&q_path);
            promoted_exr_paths.push(dest);
        }

        Ok(super::PromotedShotArtifact {
            shot_id: shot.shot_id.clone(),
            promoted_exr_paths,
            harding_report: report,
        })
    }
}

// ============================================================================
// HttpExternalBurstAdapter (Real PQ-TLS HTTPS / Loopback HTTP Client)
// ============================================================================

#[derive(Clone, Debug)]
pub struct HttpExternalBurstConfig {
    pub provider_id: String,
    pub endpoint_url: String,
    pub env_var_hint: Option<String>,
    pub require_auth: bool,
    pub capabilities: AdapterCapabilities,
    pub license_regime: ProviderLicenseRegime,
    pub timeout_secs: u64,
}

impl HttpExternalBurstConfig {
    pub fn validate_endpoint_url(raw: &str) -> Result<String, String> {
        let trimmed = raw.trim().trim_end_matches('/');
        if trimmed.is_empty() || trimmed.len() > 2048 {
            return Err("External burst endpoint URL must be 1..=2048 bytes".to_string());
        }
        if trimmed
            .bytes()
            .any(|b| b.is_ascii_control() || b == b' ')
        {
            return Err("External burst endpoint URL contains invalid control/space characters".to_string());
        }
        if let Some((_, query)) = trimmed.split_once('?') {
            for pair in query.split('&') {
                let k = pair.split('=').next().unwrap_or("").to_ascii_lowercase();
                if matches!(
                    k.as_str(),
                    "api_key" | "apikey" | "token" | "access_token" | "secret" | "auth" | "password"
                ) {
                    return Err("External burst endpoint URL must not carry secret query parameters".to_string());
                }
            }
        }

        if let Some(rest) = trimmed.strip_prefix("https://") {
            let authority = rest.split('/').next().unwrap_or("");
            if authority.is_empty() || authority.contains('@') {
                return Err("Invalid HTTPS authority in external burst URL".to_string());
            }
            return Ok(trimmed.to_string());
        }

        if let Some(rest) = trimmed.strip_prefix("http://") {
            let authority = rest.split('/').next().unwrap_or("");
            if authority.is_empty() || authority.contains('@') {
                return Err("Invalid HTTP authority in external burst URL".to_string());
            }
            let host = if authority.starts_with('[') {
                authority
                    .split(']')
                    .next()
                    .map(|h| format!("{h}]"))
                    .unwrap_or_default()
            } else {
                authority
                    .split(':')
                    .next()
                    .unwrap_or("")
                    .to_string()
            };
            if host == "127.0.0.1"
                || host.eq_ignore_ascii_case("localhost")
                || host == "[::1]"
            {
                return Ok(trimmed.to_string());
            }
            return Err(
                "Plaintext http:// is forbidden for non-loopback external burst endpoints (https:// required)"
                    .to_string(),
            );
        }

        Err("External burst endpoint URL must use https:// (or http:// on loopback)".to_string())
    }
}

pub struct HttpExternalBurstAdapter {
    config: HttpExternalBurstConfig,
    endpoint_url: String,
    credential_vault: CredentialVault,
}

impl fmt::Debug for HttpExternalBurstAdapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpExternalBurstAdapter")
            .field("provider_id", &self.config.provider_id)
            .field("endpoint_url", &self.endpoint_url)
            .field("credential_vault", &self.credential_vault)
            .finish()
    }
}

impl HttpExternalBurstAdapter {
    pub fn new(
        config: HttpExternalBurstConfig,
        credential_vault: CredentialVault,
    ) -> Result<Self, String> {
        let endpoint_url = HttpExternalBurstConfig::validate_endpoint_url(&config.endpoint_url)?;
        Ok(Self {
            config,
            endpoint_url,
            credential_vault,
        })
    }

    fn dispatch_target_url(&self) -> String {
        let after_scheme = self
            .endpoint_url
            .split_once("://")
            .map(|(_, r)| r)
            .unwrap_or("");
        if after_scheme.contains('/') {
            self.endpoint_url.clone()
        } else {
            format!("{}/v1/burst/render", self.endpoint_url)
        }
    }
}

impl ExternalBurstAdapter for HttpExternalBurstAdapter {
    fn capabilities(&self) -> AdapterCapabilities {
        self.config.capabilities.clone()
    }

    fn license_regime(&self) -> ProviderLicenseRegime {
        self.config.license_regime.clone()
    }

    fn estimate_cost(
        &self,
        shot: &super::BurstShotSpec,
        cache: Option<&Blake3ShotCache>,
        available_inputs: &ConditioningInputsAvailability,
    ) -> Result<CostQuote, String> {
        if shot.sanctuary_tainted_local_only && self.config.capabilities.is_external_egress {
            return Err(format!(
                "SanctuaryScrubberGate permission_denied: Sphere::Selfhood TaintedLocalOnly shot `{}` cannot be quoted for external provider `{}`",
                shot.shot_id, self.config.provider_id
            ));
        }

        if let Some(shot_cache) = cache {
            if let Some(hit) = shot_cache.lookup(shot)? {
                return Ok(CostQuote::CachedBlake3Hit {
                    estimated_aud: 0.0,
                    cache_path: hit.cache_path,
                });
            }
        }

        let total_duration_seconds = (shot.duration_flicks as f64) / FLICKS_PER_SECOND_F64;
        let estimated_aud =
            ((total_duration_seconds * self.config.capabilities.rate_aud_per_second) * 1000.0)
                .round()
                / 1000.0;
        let estimated_colab_cu =
            ((total_duration_seconds * self.config.capabilities.rate_colab_cu_per_second)
                * 1000.0)
                .round()
                / 1000.0;
        let degradation_policy =
            ConditioningDegradationMatrix::evaluate(&self.config.capabilities, available_inputs);

        Ok(CostQuote::MeteredBurstQuote {
            total_duration_seconds,
            estimated_aud,
            estimated_colab_cu,
            degradation_policy,
        })
    }

    fn dispatch_burst(
        &self,
        req: &BurstDispatchRequest<'_>,
    ) -> Result<BurstDispatchResult, String> {
        // 1. Fail-closed Sanctuary & ExplicitExternalDisclosureOverride verification
        let caps = self.capabilities();
        let disclosure_receipt = if caps.is_external_egress {
            let receipt = enforce_external_disclosure_gate(
                req.shot.sanctuary_tainted_local_only,
                req.disclosure_override,
            )?;
            if let Some(guide_path) = &req.shot.guide_exr_path {
                if guide_path.is_file() {
                    let guide_bytes = fs::read(guide_path).map_err(|e| e.to_string())?;
                    let (_, _, channels) = decode_openexr2_header_channels(&guide_bytes)
                        .map_err(|e| format!("Guide OpenEXR header rejected: {e}"))?;
                    if !channels.iter().any(|c| c == "DepthZ") {
                        return Err(format!(
                            "Guide OpenEXR `{}` missing canonical DepthZ channel",
                            guide_path.display()
                        ));
                    }
                    let decoded_guide = decode_openexr2_scanline_rgba(&guide_bytes)?;
                    if decoded_guide.has_sanctuary_bit31_pose {
                        return Err(
                            "SanctuaryScrubberGate permission_denied: OpenEXR guide contains unmasked SANCTUARY_POSE_BIT31 natural-person pixels"
                                .to_string(),
                        );
                    }
                    if decoded_guide.non_finite_aux_samples > 0
                        || decoded_guide
                            .rgba_pixels
                            .iter()
                            .flatten()
                            .any(|v| !v.is_finite())
                    {
                        return Err(
                            "SanctuaryScrubberGate rejected OpenEXR guide with non-finite NaN/Inf pixel samples"
                                .to_string(),
                        );
                    }
                }
            }
            Some(receipt)
        } else {
            None
        };

        // 2. FR-API-03 BLAKE3 Shot Cache check ($0.00 cached hit skips network completely!)
        let shot_cache = Blake3ShotCache::new(req.renders_dir);
        if let Some(hit) = shot_cache.lookup(req.shot)? {
            let mut frames_rgba = Vec::with_capacity(hit.frame_paths.len());
            for fp in &hit.frame_paths {
                let bytes = fs::read(fp).map_err(|e| e.to_string())?;
                let decoded = decode_openexr2_scanline_rgba(&bytes)?;
                if decoded.has_sanctuary_bit31_pose || decoded.non_finite_aux_samples > 0 {
                    return Err(format!(
                        "Cached shot `{}` failed Sanctuary/finite auxiliary verification",
                        req.shot.shot_id
                    ));
                }
                frames_rgba.push(decoded.rgba_pixels);
            }
            let harding_report =
                evaluate_harding_itur_bt1702_sequence(&frames_rgba, req.fps, 3.0);
            if !harding_report.finite_clean || !harding_report.harding_safe {
                return Err(format!(
                    "Cached shot `{}` failed Harding/finite verification",
                    req.shot.shot_id
                ));
            }
            let degradation_policy =
                ConditioningDegradationMatrix::evaluate(&caps, &req.available_conditioning);
            return Ok(BurstDispatchResult {
                shot_id: req.shot.shot_id.clone(),
                provider_id: self.config.provider_id.clone(),
                status_tag: "CACHED_BLAKE3_HIT".to_string(),
                cost_quote: CostQuote::CachedBlake3Hit {
                    estimated_aud: 0.0,
                    cache_path: hit.cache_path,
                },
                promoted_artifact: super::PromotedShotArtifact {
                    shot_id: req.shot.shot_id.clone(),
                    promoted_exr_paths: hit.frame_paths,
                    harding_report,
                },
                scrub_audit_blake3: None,
                disclosure_audit_blake3: disclosure_receipt
                    .map(|r| r.disclosure_audit_blake3),
                degradation_policy,
                network_requests_made: 0,
            });
        }

        // 3. Enforce budget ceiling BEFORE credential resolution or any network I/O
        let quote = self.estimate_cost(req.shot, None, &req.available_conditioning)?;
        let aud = quote.estimated_aud();
        let cu = quote.estimated_colab_cu();
        if !aud.is_finite()
            || !cu.is_finite()
            || !req.max_budget_aud.is_finite()
            || !req.max_colab_cu.is_finite()
            || aud > req.max_budget_aud
            || cu > req.max_colab_cu
        {
            return Err(format!(
                "BurstBudgetGovernor ceiling exceeded: quote is ${aud:.3} AUD / {cu:.3} CU, exceeding ceiling ${:.3} AUD / {:.3} CU",
                req.max_budget_aud, req.max_colab_cu
            ));
        }

        let degradation_policy = match &quote {
            CostQuote::MeteredBurstQuote {
                degradation_policy, ..
            } => degradation_policy.clone(),
            CostQuote::CachedBlake3Hit { .. } => {
                ConditioningDegradationMatrix::evaluate(&caps, &req.available_conditioning)
            }
        };

        // 4. FR-API-01 Outbound scrubbing of prompt & conditioning image metadata
        let scrubbed_prompt = scrub_outbound_prompt_and_paths(req.prompt);
        let mut scrubbed_images = Vec::with_capacity(req.conditioning_images.len());
        for img in req.conditioning_images {
            let clean_bytes = strip_image_metadata_chunks(&img.bytes)?;
            let clean_label = scrub_outbound_prompt_and_paths(&img.label);
            let b3 = blake3::hash(&clean_bytes).to_hex().to_string();
            scrubbed_images.push(json!({
                "role": img.role,
                "media_type": img.media_type,
                "label": clean_label.scrubbed_text,
                "blake3_hex": b3,
                "data_base64": base64_encode(&clean_bytes),
            }));
        }

        let payload = json!({
            "schema": "synth.external-burst-request/v1",
            "shot_id": req.shot.shot_id,
            "shot_recipe_blake3": req.shot.shot_recipe_blake3,
            "duration_flicks": req.shot.duration_flicks,
            "prompt": scrubbed_prompt.scrubbed_text,
            "scrub_audit_blake3": scrubbed_prompt.audit_blake3_hex,
            "license_regime": self.license_regime().spdx_or_policy_id(),
            "disclosure_audit_blake3": disclosure_receipt
                .as_ref()
                .map(|r| r.disclosure_audit_blake3.as_str()),
            "degradation_policy": degradation_policy,
            "conditioning_images": scrubbed_images,
        });
        let body_str = serde_json::to_string(&payload).map_err(|e| e.to_string())?;

        // 5. FR-API-06 Credential isolation (secret never logged or serialized)
        let resolved_cred = match self
            .credential_vault
            .resolve(&self.config.provider_id, self.config.env_var_hint.as_deref())
        {
            Ok(c) => Some(c),
            Err(e) if self.config.require_auth => return Err(e),
            Err(_) => None,
        };

        // 6. Real PQ-hybrid TLS / Loopback HTTP POST with zero redirects
        let timeout = Duration::from_secs(self.config.timeout_secs.max(1));
        let agent = crate::pq_tls::agent(
            timeout,
            0,
            "Webizen-AI-Synth/0.1 (+https://github.com/mediaprophet/synth)",
        );
        let url = self.dispatch_target_url();
        let mut http_req = agent
            .post(&url)
            .set("Content-Type", "application/json")
            .set("Accept", "image/x-exr, application/json");

        if let Some(cred) = &resolved_cred {
            let secret_str = cred.secret.expose_str()?;
            http_req = http_req.set("Authorization", &format!("Bearer {secret_str}"));
        }

        let resp = http_req.send_string(&body_str).map_err(|err| match err {
            ureq::Error::Status(code, _) => format!(
                "External burst HTTP request rejected with status {code} by provider `{}`",
                self.config.provider_id
            ),
            ureq::Error::Transport(t) => format!(
                "External burst HTTP transport error ({:?}) contacting provider `{}`",
                t.kind(),
                self.config.provider_id
            ),
        })?;
        drop(resolved_cred);

        let content_type = resp
            .header("Content-Type")
            .unwrap_or("application/octet-stream")
            .to_ascii_lowercase();
        let mut resp_bytes = Vec::new();
        resp.into_reader()
            .take(MAX_BURST_RESPONSE_BYTES + 1)
            .read_to_end(&mut resp_bytes)
            .map_err(|e| format!("Failed reading external burst HTTP response: {e}"))?;
        if resp_bytes.len() as u64 > MAX_BURST_RESPONSE_BYTES {
            return Err("External burst HTTP response exceeded 128 MiB budget".to_string());
        }

        let raw_frames = extract_openexr_frames_from_response(&content_type, &resp_bytes)?;

        // 7. QuarantineAdmissionGate scan, OpenEXR decode, Harding BT.1702 & promotion
        let promoted = super::QuarantineAdmissionGate::admit_inbound_openexr_frames(
            req.shot,
            &raw_frames,
            req.quarantine_dir,
            req.renders_dir,
            req.fps,
        )?;
        shot_cache.record_promoted(req.shot, &promoted.promoted_exr_paths)?;

        Ok(BurstDispatchResult {
            shot_id: req.shot.shot_id.clone(),
            provider_id: self.config.provider_id.clone(),
            status_tag: "PROMOTED_LIVE_BURST".to_string(),
            cost_quote: quote,
            promoted_artifact: promoted,
            scrub_audit_blake3: Some(scrubbed_prompt.audit_blake3_hex),
            disclosure_audit_blake3: disclosure_receipt.map(|r| r.disclosure_audit_blake3),
            degradation_policy,
            network_requests_made: 1,
        })
    }
}

fn extract_openexr_frames_from_response(
    content_type: &str,
    bytes: &[u8],
) -> Result<Vec<Vec<u8>>, String> {
    if bytes.len() >= 4 && bytes[0..4] == OPENEXR_MAGIC {
        return Ok(vec![bytes.to_vec()]);
    }
    if content_type.contains("json") || bytes.first() == Some(&b'{') {
        let v: Value = serde_json::from_slice(bytes)
            .map_err(|e| format!("Invalid JSON external burst response: {e}"))?;
        if let Some(arr) = v.get("frames_exr_base64").and_then(Value::as_array) {
            if arr.is_empty() {
                return Err("External burst JSON response contained empty frames_exr_base64".to_string());
            }
            let mut frames = Vec::with_capacity(arr.len());
            for (i, item) in arr.iter().enumerate() {
                let b64 = item
                    .as_str()
                    .ok_or_else(|| format!("frames_exr_base64[{i}] is not a string"))?;
                let decoded = base64_decode(b64)?;
                if decoded.len() < 4 || decoded[0..4] != OPENEXR_MAGIC {
                    return Err(format!(
                        "frames_exr_base64[{i}] is not a valid OpenEXR 2.0 binary payload"
                    ));
                }
                frames.push(decoded);
            }
            return Ok(frames);
        }
        if let Some(single) = v.get("frame_exr_base64").and_then(Value::as_str) {
            let decoded = base64_decode(single)?;
            if decoded.len() < 4 || decoded[0..4] != OPENEXR_MAGIC {
                return Err("frame_exr_base64 is not a valid OpenEXR 2.0 binary payload".to_string());
            }
            return Ok(vec![decoded]);
        }
        return Err("External burst JSON response missing frames_exr_base64 / frame_exr_base64".to_string());
    }
    Err("External burst HTTP response failed binary OpenEXR 2.0 validation".to_string())
}

// ============================================================================
// RFC 4648 Base64 Codec (Self-Contained Pure Rust)
// ============================================================================

const B64_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };

        out.push(B64_ALPHABET[(b0 >> 2) as usize] as char);
        out.push(B64_ALPHABET[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_ALPHABET[(((b1 & 0x0F) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_ALPHABET[(b2 & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if clean.is_empty() {
        return Ok(Vec::new());
    }
    if clean.len() % 4 != 0 {
        return Err("Invalid base64 length".to_string());
    }
    let val_of = |b: u8| -> Result<u8, String> {
        match b {
            b'A'..=b'Z' => Ok(b - b'A'),
            b'a'..=b'z' => Ok(b - b'a' + 26),
            b'0'..=b'9' => Ok(b - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(format!("Invalid base64 character `{}`", b as char)),
        }
    };
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    let total_chunks = clean.len() / 4;
    for (ci, chunk) in clean.chunks_exact(4).enumerate() {
        let pad = if chunk[2] == b'=' && chunk[3] == b'=' {
            2
        } else if chunk[3] == b'=' {
            1
        } else if chunk[2] == b'=' {
            return Err("Malformed base64 padding".to_string());
        } else {
            0
        };
        if pad > 0 && ci + 1 != total_chunks {
            return Err("Base64 padding allowed only in final quartet".to_string());
        }
        let v0 = val_of(chunk[0])?;
        let v1 = val_of(chunk[1])?;
        let v2 = if pad == 2 { 0 } else { val_of(chunk[2])? };
        let v3 = if pad >= 1 { 0 } else { val_of(chunk[3])? };

        out.push((v0 << 2) | (v1 >> 4));
        if pad < 2 {
            out.push((v1 << 4) | (v2 >> 2));
        }
        if pad == 0 {
            out.push((v2 << 6) | v3);
        }
    }
    Ok(out)
}

// ============================================================================
// Loopback Integration & Adversarial Tests (`std::net::TcpListener`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::super::scrubber::tests::{
        build_test_jpeg_with_metadata, build_test_png_with_metadata,
        make_signed_test_disclosure_override,
    };
    use super::super::scrubber::verify_png_crc_integrity;
    use super::*;
    use etalon_render::studio_story::studio_previs::{
        encode_openexr2_aov6_guides, PrevisPixelGuide64,
    };
    use std::io::Write;
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
    use std::sync::Arc;
    use std::thread;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDirGuard {
        path: PathBuf,
    }

    impl TempDirGuard {
        fn new(prefix: &str) -> Self {
            let stamp = format!(
                "{prefix}_{}_{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            );
            let path = std::env::temp_dir().join(stamp);
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn make_clean_openexr_frame(width: u32, height: u32, luma: f32) -> Vec<u8> {
        let mut px = Vec::with_capacity((width * height) as usize);
        for y in 0..height {
            for x in 0..width {
                let u = (x as f32 + 0.5) / (width as f32);
                let v = (y as f32 + 0.5) / (height as f32);
                px.push(PrevisPixelGuide64::from_raw_aov(
                    [luma + 0.02 * u, luma + 0.01 * v, luma * 0.95, 1.0],
                    3.2 + v,
                    [0.0, 0.0, 1.0],
                    [0.01, -0.005],
                    1,
                    0.98,
                    101,
                    202,
                    false,
                ));
            }
        }
        encode_openexr2_aov6_guides(width, height, &px).unwrap()
    }

    fn read_http_request_raw(stream: &mut std::net::TcpStream) -> (String, Vec<u8>) {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        let mut header_end = None;
        let mut content_length = 0usize;

        loop {
            let n = stream.read(&mut chunk).unwrap_or(0);
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
            if header_end.is_none() {
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    let h_end = pos + 4;
                    header_end = Some(h_end);
                    let headers_str = String::from_utf8_lossy(&buf[..pos]);
                    for line in headers_str.lines() {
                        if let Some((k, v)) = line.split_once(':') {
                            if k.trim().eq_ignore_ascii_case("Content-Length") {
                                content_length = v.trim().parse::<usize>().unwrap_or(0);
                            }
                        }
                    }
                }
            }
            if let Some(h_end) = header_end {
                if buf.len() >= h_end + content_length {
                    break;
                }
            }
        }

        let h_end = header_end.unwrap_or(buf.len());
        let headers = String::from_utf8_lossy(&buf[..h_end]).to_string();
        let body_end = (h_end + content_length).min(buf.len());
        let body = buf[h_end..body_end].to_vec();
        (headers, body)
    }

    #[test]
    fn a_loopback_http_burst_strips_pii_paths_and_image_metadata_before_egress() {
        let tmp = TempDirGuard::new("synth_wp_r8_03_scrub");
        let renders_dir = tmp.path.join("renders");
        let quarantine_dir = tmp.path.join("quarantine");

        let (png_raw, expected_idat_zlib) = build_test_png_with_metadata();
        let jpeg_raw = build_test_jpeg_with_metadata();
        let exr_response = make_clean_openexr_frame(16, 9, 0.22);
        let exr_response_clone = exr_response.clone();

        let captured_headers = Arc::new(Mutex::new(String::new()));
        let captured_body = Arc::new(Mutex::new(Vec::<u8>::new()));
        let hit_count = Arc::new(AtomicUsize::new(0));

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let cap_h = captured_headers.clone();
        let cap_b = captured_body.clone();
        let hits = hit_count.clone();

        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            hits.fetch_add(1, AtomicOrdering::SeqCst);
            let (headers, body) = read_http_request_raw(&mut stream);
            *cap_h.lock().unwrap() = headers;
            *cap_b.lock().unwrap() = body;
            let resp_hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: image/x-exr\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                exr_response_clone.len()
            );
            stream.write_all(resp_hdr.as_bytes()).unwrap();
            stream.write_all(&exr_response_clone).unwrap();
        });

        let vault_path = tmp.path.join("wellfair.wfvault");
        let wf = WellFairVaultHandle::open_with_master_key(&vault_path, "wf-local-01", [0x5Au8; 32])
            .unwrap();
        wf.store_secret("loopback_provider", "wf_secret_bearer_9999").unwrap();
        let cred_vault = CredentialVault::with_keyring(
            Some(wf),
            Box::new(InMemoryKeyringBackend::default()),
            false,
        );

        let adapter = HttpExternalBurstAdapter::new(
            HttpExternalBurstConfig {
                provider_id: "loopback_provider".to_string(),
                endpoint_url: format!("http://127.0.0.1:{port}"),
                env_var_hint: None,
                require_auth: true,
                capabilities: AdapterCapabilities::full_aov6_provider(
                    "loopback_provider",
                    true,
                    0.12,
                    0.50,
                ),
                license_regime: ProviderLicenseRegime::CommercialBurstZeroRetention,
                timeout_secs: 5,
            },
            cred_vault,
        )
        .unwrap();

        let shot = super::super::BurstShotSpec {
            shot_id: "shot_001".to_string(),
            duration_flicks: 705_600_000, // 1.0 s
            shot_recipe_blake3: "a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2"
                .to_string(),
            sanctuary_tainted_local_only: false,
            guide_exr_path: None,
        };
        let disclosure = make_signed_test_disclosure_override(
            "Custodian-approved external render pass",
            "qecp:attestation:shot_001",
        );

        let res = adapter
            .dispatch_burst(&BurstDispatchRequest {
                shot: &shot,
                prompt: concat!(
                    "Render C:\\Users\\Alice\\Private\\scene.vibe and /home/alice/key.pem ",
                    "for alice@example.com at 10.42.8.9 using sk-proj-secret1234567890 ",
                    "owner did:q42:person:alice-mercer"
                ),
                conditioning_images: &[
                    ConditioningImagePayload {
                        role: "depth_preview".to_string(),
                        media_type: "image/png".to_string(),
                        label: "ref C:\\Users\\Alice\\depth.png".to_string(),
                        bytes: png_raw,
                    },
                    ConditioningImagePayload {
                        role: "style_ref".to_string(),
                        media_type: "image/jpeg".to_string(),
                        label: "style /home/alice/style.jpg".to_string(),
                        bytes: jpeg_raw,
                    },
                ],
                available_conditioning: ConditioningInputsAvailability::full_previs(),
                disclosure_override: Some(&disclosure),
                renders_dir: &renders_dir,
                quarantine_dir: &quarantine_dir,
                max_budget_aud: 1.0,
                max_colab_cu: 2.0,
                fps: 24.0,
            })
            .expect("clean burst passes quarantine admission");

        handle.join().unwrap();
        assert_eq!(hit_count.load(AtomicOrdering::SeqCst), 1);
        assert_eq!(res.status_tag, "PROMOTED_LIVE_BURST");
        assert_eq!(res.network_requests_made, 1);
        assert_eq!(res.promoted_artifact.promoted_exr_paths.len(), 1);
        assert!(res.promoted_artifact.promoted_exr_paths[0].is_file());

        // Inspect exact HTTP headers & JSON body received by loopback server
        let req_headers = captured_headers.lock().unwrap().clone();
        assert!(req_headers.contains("Bearer wf_secret_bearer_9999"));
        let req_body: Value =
            serde_json::from_slice(&captured_body.lock().unwrap()).expect("valid JSON request");
        let sent_prompt = req_body["prompt"].as_str().unwrap();
        assert!(!sent_prompt.contains("C:\\Users\\Alice"));
        assert!(!sent_prompt.contains("/home/alice"));
        assert!(!sent_prompt.contains("alice@example.com"));
        assert!(!sent_prompt.contains("10.42.8.9"));
        assert!(!sent_prompt.contains("sk-proj-secret1234567890"));
        assert!(!sent_prompt.contains("did:q42:person:alice-mercer"));
        assert!(!req_body.to_string().contains("wf_secret_bearer_9999"));

        // Verify outbound PNG & JPEG arrived with zero EXIF/tEXt/iTXt/eXIf/COM and valid CRC/pixels
        let imgs = req_body["conditioning_images"].as_array().unwrap();
        assert!(!imgs[0]["label"].as_str().unwrap().contains("C:\\Users\\Alice"));
        let sent_png = base64_decode(imgs[0]["data_base64"].as_str().unwrap()).unwrap();
        let kept_chunks = verify_png_crc_integrity(&sent_png).unwrap();
        assert_eq!(kept_chunks, vec![*b"IHDR", *b"IDAT", *b"IEND"]);
        assert!(sent_png
            .windows(expected_idat_zlib.len())
            .any(|w| w == expected_idat_zlib.as_slice()));

        let sent_jpeg = base64_decode(imgs[1]["data_base64"].as_str().unwrap()).unwrap();
        assert!(!sent_jpeg.windows(4).any(|w| w == b"Exif"));
        assert!(!sent_jpeg.windows(7).any(|w| w == b"rig.cfg"));
        assert_eq!(&sent_jpeg[sent_jpeg.len() - 2..], &[0xFF, 0xD9]);
    }

    #[test]
    fn b_blake3_shot_cache_hit_returns_zero_dollars_and_skips_network() {
        let tmp = TempDirGuard::new("synth_wp_r8_03_cache");
        let renders_dir = tmp.path.join("renders");
        let quarantine_dir = tmp.path.join("quarantine");
        fs::create_dir_all(renders_dir.join("shot_cached")).unwrap();

        let exr = make_clean_openexr_frame(8, 8, 0.25);
        let cached_file = renders_dir.join("shot_cached").join("frame_000.exr");
        fs::write(&cached_file, &exr).unwrap();

        let recipe = "f1e2d3c4b5a6f1e2d3c4b5a6f1e2d3c4b5a6f1e2d3c4b5a6f1e2d3c4b5a6f1e2";
        let shot = super::super::BurstShotSpec {
            shot_id: "shot_cached".to_string(),
            duration_flicks: 705_600_000 * 10, // 10 seconds -> would be $1.85 without cache!
            shot_recipe_blake3: recipe.to_string(),
            sanctuary_tainted_local_only: false,
            guide_exr_path: None,
        };
        let cache = Blake3ShotCache::new(&renders_dir);
        cache
            .record_promoted(&shot, std::slice::from_ref(&cached_file))
            .unwrap();

        // Bind a loopback TcpListener that MUST receive 0 connections
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();

        // Even with NO credentials in CredentialVault, cache hit succeeds at $0.00!
        let empty_vault = CredentialVault::with_keyring(
            None,
            Box::new(InMemoryKeyringBackend::default()),
            false,
        );
        let adapter = HttpExternalBurstAdapter::new(
            HttpExternalBurstConfig {
                provider_id: "cache_test_provider".to_string(),
                endpoint_url: format!("http://127.0.0.1:{port}"),
                env_var_hint: None,
                require_auth: true,
                capabilities: AdapterCapabilities::full_aov6_provider(
                    "cache_test_provider",
                    true,
                    0.185,
                    0.0,
                ),
                license_regime: ProviderLicenseRegime::CommercialBurstZeroRetention,
                timeout_secs: 2,
            },
            empty_vault,
        )
        .unwrap();

        let quote = adapter
            .estimate_cost(
                &shot,
                Some(&cache),
                &ConditioningInputsAvailability::full_previs(),
            )
            .unwrap();
        assert_eq!(quote.cache_tag(), "CACHED_BLAKE3_HIT");
        assert_eq!(quote.estimated_aud(), 0.0);
        assert!(matches!(
            quote,
            CostQuote::CachedBlake3Hit {
                estimated_aud,
                ref cache_path
            } if estimated_aud == 0.0 && cache_path == &cached_file
        ));

        let disclosure = make_signed_test_disclosure_override(
            "Verify cache hit skips network",
            "qecp:attestation:cache_01",
        );
        let dispatch = adapter
            .dispatch_burst(&BurstDispatchRequest {
                shot: &shot,
                prompt: "Calm sunlit forest",
                conditioning_images: &[],
                available_conditioning: ConditioningInputsAvailability::full_previs(),
                disclosure_override: Some(&disclosure),
                renders_dir: &renders_dir,
                quarantine_dir: &quarantine_dir,
                max_budget_aud: 0.01,
                max_colab_cu: 0.0,
                fps: 24.0,
            })
            .unwrap();

        assert_eq!(dispatch.status_tag, "CACHED_BLAKE3_HIT");
        assert_eq!(dispatch.network_requests_made, 0);
        assert_eq!(dispatch.cost_quote.estimated_aud(), 0.0);
        assert!(
            listener.accept().is_err(),
            "TcpListener must receive zero connections on CACHED_BLAKE3_HIT"
        );
    }

    #[test]
    fn c_quarantine_rejects_6hz_strobe_nan_corrupt_exr_and_http_500_fail_closed() {
        let tmp = TempDirGuard::new("synth_wp_r8_03_quarantine");
        let renders_dir = tmp.path.join("renders");
        let quarantine_dir = tmp.path.join("quarantine");

        // Build 12-frame 12 Hz strobe OpenEXR sequence (alternating 0.02 and 0.92 luma at 24 fps)
        let strobe_b64: Vec<String> = (0..12)
            .map(|f| {
                let luma = if f % 2 == 0 { 0.02 } else { 0.92 };
                base64_encode(&make_clean_openexr_frame(8, 8, luma))
            })
            .collect();
        let strobe_json = serde_json::to_vec(&json!({ "frames_exr_base64": strobe_b64 })).unwrap();

        // Serve 3 sequential responses: (1) 12 Hz strobe EXRs, (2) corrupt non-EXR bytes, (3) HTTP 500
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            for step in 0..3 {
                let (mut stream, _) = listener.accept().unwrap();
                let _ = read_http_request_raw(&mut stream);
                match step {
                    0 => {
                        let hdr = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            strobe_json.len()
                        );
                        stream.write_all(hdr.as_bytes()).unwrap();
                        stream.write_all(&strobe_json).unwrap();
                    }
                    1 => {
                        let bad = b"NOT_AN_OPENEXR_BINARY_PAYLOAD";
                        let hdr = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            bad.len()
                        );
                        stream.write_all(hdr.as_bytes()).unwrap();
                        stream.write_all(bad).unwrap();
                    }
                    _ => {
                        let msg = b"upstream overloaded";
                        let hdr = format!(
                            "HTTP/1.1 500 Internal Server Error\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            msg.len()
                        );
                        stream.write_all(hdr.as_bytes()).unwrap();
                        stream.write_all(msg).unwrap();
                    }
                }
            }
        });

        let keyring = InMemoryKeyringBackend::default();
        keyring.insert(DEFAULT_KEYRING_SERVICE, "quarantine_test", "kr_tok_test_88");
        let cred_vault = CredentialVault::with_keyring(None, Box::new(keyring), false);
        let adapter = HttpExternalBurstAdapter::new(
            HttpExternalBurstConfig {
                provider_id: "quarantine_test".to_string(),
                endpoint_url: format!("http://127.0.0.1:{port}"),
                env_var_hint: None,
                require_auth: true,
                capabilities: AdapterCapabilities::full_aov6_provider(
                    "quarantine_test",
                    true,
                    0.10,
                    0.20,
                ),
                license_regime: ProviderLicenseRegime::CommercialBurstZeroRetention,
                timeout_secs: 5,
            },
            cred_vault,
        )
        .unwrap();

        let disclosure = make_signed_test_disclosure_override(
            "Quarantine test",
            "qecp:attestation:q01",
        );

        let shot_strobe = super::super::BurstShotSpec {
            shot_id: "shot_strobe".to_string(),
            duration_flicks: 705_600_000,
            shot_recipe_blake3: "111122223333444455556666777788889999aaaabbbbccccddddeeeeffff0001"
                .to_string(),
            sanctuary_tainted_local_only: false,
            guide_exr_path: None,
        };
        let err_strobe = adapter
            .dispatch_burst(&BurstDispatchRequest {
                shot: &shot_strobe,
                prompt: "Lightning",
                conditioning_images: &[],
                available_conditioning: ConditioningInputsAvailability::full_previs(),
                disclosure_override: Some(&disclosure),
                renders_dir: &renders_dir,
                quarantine_dir: &quarantine_dir,
                max_budget_aud: 5.0,
                max_colab_cu: 5.0,
                fps: 24.0,
            })
            .expect_err("strobe OpenEXR must be rejected by QuarantineAdmissionGate");
        assert!(err_strobe.contains("QuarantineAdmissionGate"));
        assert!(!renders_dir.join("shot_strobe").exists());

        let err_corrupt = adapter
            .dispatch_burst(&BurstDispatchRequest {
                shot: &shot_strobe,
                prompt: "Corrupt",
                conditioning_images: &[],
                available_conditioning: ConditioningInputsAvailability::full_previs(),
                disclosure_override: Some(&disclosure),
                renders_dir: &renders_dir,
                quarantine_dir: &quarantine_dir,
                max_budget_aud: 5.0,
                max_colab_cu: 5.0,
                fps: 24.0,
            })
            .expect_err("non-OpenEXR binary must fail closed");
        assert!(err_corrupt.contains("OpenEXR"));

        let err_http = adapter
            .dispatch_burst(&BurstDispatchRequest {
                shot: &shot_strobe,
                prompt: "Server 500",
                conditioning_images: &[],
                available_conditioning: ConditioningInputsAvailability::full_previs(),
                disclosure_override: Some(&disclosure),
                renders_dir: &renders_dir,
                quarantine_dir: &quarantine_dir,
                max_budget_aud: 5.0,
                max_colab_cu: 5.0,
                fps: 24.0,
            })
            .expect_err("HTTP 500 must fail closed");
        assert!(err_http.contains("500"));

        // Direct QuarantineAdmissionGate NaN-pixel OpenEXR rejection
        let mut nan_px = vec![
            PrevisPixelGuide64::from_raw_aov(
                [0.2, 0.2, 0.2, 1.0],
                3.0,
                [0.0, 0.0, 1.0],
                [0.0, 0.0],
                1,
                1.0,
                1,
                1,
                false,
            );
            16
        ];
        nan_px[0].beauty_proxy_rgba[0] = f32::NAN;
        let nan_exr = encode_openexr2_aov6_guides(4, 4, &nan_px).unwrap();
        let err_nan = super::super::QuarantineAdmissionGate::admit_inbound_openexr_frames(
            &shot_strobe,
            &[nan_exr],
            &quarantine_dir,
            &renders_dir,
            24.0,
        )
        .expect_err("NaN OpenEXR pixel must be rejected in quarantine");
        assert!(err_nan.contains("nan_inf_pixels=1"));

        handle.join().unwrap();
    }

    #[test]
    fn d_sanctuary_taint_and_budget_ceiling_and_disclosure_override_fail_closed_with_zero_network() {
        let tmp = TempDirGuard::new("synth_wp_r8_03_gates");
        let renders_dir = tmp.path.join("renders");
        let quarantine_dir = tmp.path.join("quarantine");

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();

        let cred_vault = CredentialVault::with_keyring(
            None,
            Box::new(InMemoryKeyringBackend::default()),
            false,
        )
        .with_env_override("SYNTH_BURST_GATE_TEST_API_KEY", "secret_never_sent_42");

        let adapter = HttpExternalBurstAdapter::new(
            HttpExternalBurstConfig {
                provider_id: "gate_test".to_string(),
                endpoint_url: format!("http://127.0.0.1:{port}"),
                env_var_hint: None,
                require_auth: true,
                capabilities: AdapterCapabilities::full_aov6_provider("gate_test", true, 0.25, 1.0),
                license_regime: ProviderLicenseRegime::CommercialBurstZeroRetention,
                timeout_secs: 2,
            },
            cred_vault,
        )
        .unwrap();

        let disclosure = make_signed_test_disclosure_override(
            "Human approved storyboard burst",
            "qecp:attestation:g01",
        );

        // 1. TaintedLocalOnly MUST fail closed even with ExplicitExternalDisclosureOverride
        let tainted_shot = super::super::BurstShotSpec {
            shot_id: "shot_tainted".to_string(),
            duration_flicks: 705_600_000,
            shot_recipe_blake3: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                .to_string(),
            sanctuary_tainted_local_only: true,
            guide_exr_path: None,
        };
        let err_taint = adapter
            .dispatch_burst(&BurstDispatchRequest {
                shot: &tainted_shot,
                prompt: "Private journal scene",
                conditioning_images: &[],
                available_conditioning: ConditioningInputsAvailability::full_previs(),
                disclosure_override: Some(&disclosure),
                renders_dir: &renders_dir,
                quarantine_dir: &quarantine_dir,
                max_budget_aud: 100.0,
                max_colab_cu: 100.0,
                fps: 24.0,
            })
            .expect_err("TaintedLocalOnly must ALWAYS fail closed");
        assert!(err_taint.contains("permission_denied"));

        // 2. Non-tainted shot without ExplicitExternalDisclosureOverride MUST fail closed
        let clean_shot = super::super::BurstShotSpec {
            shot_id: "shot_clean".to_string(),
            duration_flicks: 705_600_000 * 4, // 4s = $1.00 AUD / 4.0 CU
            shot_recipe_blake3: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
                .to_string(),
            sanctuary_tainted_local_only: false,
            guide_exr_path: None,
        };
        let err_no_override = adapter
            .dispatch_burst(&BurstDispatchRequest {
                shot: &clean_shot,
                prompt: "Public landscape",
                conditioning_images: &[],
                available_conditioning: ConditioningInputsAvailability::full_previs(),
                disclosure_override: None,
                renders_dir: &renders_dir,
                quarantine_dir: &quarantine_dir,
                max_budget_aud: 100.0,
                max_colab_cu: 100.0,
                fps: 24.0,
            })
            .expect_err("Missing ExplicitExternalDisclosureOverride must fail closed");
        assert!(err_no_override.contains("ExplicitExternalDisclosureOverride"));

        // 2b. Unsigned ExplicitExternalDisclosureOverride (missing qecp_consent_wire) MUST fail closed
        let mut unsigned_disclosure = ExplicitExternalDisclosureOverride::new(
            "Unsigned external render attempt",
            "qecp:attestation:unsigned",
            1_700_000_000,
        );
        unsigned_disclosure.qecp87_signature_hex = Some("deadbeefcafebabe".to_string());
        let err_unsigned = adapter
            .dispatch_burst(&BurstDispatchRequest {
                shot: &clean_shot,
                prompt: "Public landscape",
                conditioning_images: &[],
                available_conditioning: ConditioningInputsAvailability::full_previs(),
                disclosure_override: Some(&unsigned_disclosure),
                renders_dir: &renders_dir,
                quarantine_dir: &quarantine_dir,
                max_budget_aud: 100.0,
                max_colab_cu: 100.0,
                fps: 24.0,
            })
            .expect_err("Unsigned ExplicitExternalDisclosureOverride must fail closed");
        assert!(err_unsigned.contains("qecp_consent_wire"));

        // 3. Budget ceiling enforcement ($1.00 quoted > $0.50 ceiling) fails closed before network
        let err_budget = adapter
            .dispatch_burst(&BurstDispatchRequest {
                shot: &clean_shot,
                prompt: "Public landscape",
                conditioning_images: &[],
                available_conditioning: ConditioningInputsAvailability::full_previs(),
                disclosure_override: Some(&disclosure),
                renders_dir: &renders_dir,
                quarantine_dir: &quarantine_dir,
                max_budget_aud: 0.50,
                max_colab_cu: 10.0,
                fps: 24.0,
            })
            .expect_err("Budget ceiling must fail closed");
        assert!(err_budget.contains("BurstBudgetGovernor"));

        // 4. Non-loopback plaintext HTTP rejected fail-closed
        let err_http_remote = HttpExternalBurstConfig::validate_endpoint_url("http://api.example.com/v1");
        assert!(err_http_remote.is_err());

        assert!(
            listener.accept().is_err(),
            "Zero network connections permitted when blocked by Sanctuary, Disclosure, or Budget gates"
        );
    }

    #[test]
    fn e_credential_vault_redacts_debug_and_detects_wellfair_vault_tamper() {
        let tmp = TempDirGuard::new("synth_wp_r8_03_vault");
        let vault_path = tmp.path.join("wellfair.wfvault");
        let wf = WellFairVaultHandle::open_with_master_key(&vault_path, "wf-id", [0x77u8; 32])
            .unwrap();
        let secret_val = "super_secret_provider_token_XYZ_777";
        wf.store_secret("provider_x", secret_val).unwrap();

        let disk_bytes = fs::read(&vault_path).unwrap();
        assert!(
            !disk_bytes
                .windows(secret_val.len())
                .any(|w| w == secret_val.as_bytes()),
            "Encrypted WellFair vault on disk must never contain plaintext secret"
        );

        let vault = CredentialVault::with_keyring(
            Some(wf),
            Box::new(InMemoryKeyringBackend::default()),
            false,
        )
        .with_env_override("BACKUP_ENV", "env_secret_ABC_999");

        let resolved = vault.resolve("provider_x", None).unwrap();
        assert_eq!(resolved.secret.expose_str().unwrap(), secret_val);
        let debug_vault = format!("{vault:?}");
        let debug_resolved = format!("{resolved:?}");
        let debug_secret = format!("{:?}", resolved.secret);
        let display_secret = format!("{}", resolved.secret);
        assert!(!debug_vault.contains(secret_val));
        assert!(!debug_vault.contains("env_secret_ABC_999"));
        assert!(!debug_resolved.contains(secret_val));
        assert_eq!(debug_secret, "[REDACTED]");
        assert_eq!(display_secret, "[REDACTED]");

        // Wrong master key & ciphertext tampering fail closed
        let wrong_wf =
            WellFairVaultHandle::open_with_master_key(&vault_path, "wf-id", [0x11u8; 32]).unwrap();
        assert!(wrong_wf.load_secret("provider_x").is_err());

        let mut tampered = disk_bytes;
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        fs::write(&vault_path, tampered).unwrap();
        let wf_reopen =
            WellFairVaultHandle::open_with_master_key(&vault_path, "wf-id", [0x77u8; 32]).unwrap();
        assert!(wf_reopen.load_secret("provider_x").is_err());
    }

    #[test]
    fn f_conditioning_degradation_matrix_computes_explicit_policies() {
        let mut caps = AdapterCapabilities::full_aov6_provider("limited_video_api", true, 0.20, 0.0);
        caps.supports_depth_z = false;
        caps.supports_optical_flow = false;
        caps.supports_pose_mask = false;

        let policy = ConditioningDegradationMatrix::evaluate(
            &caps,
            &ConditioningInputsAvailability::full_previs(),
        );
        assert_eq!(policy.fidelity_tier, ConditioningFidelityTier::BeautyOnlyFallback);
        assert_eq!(policy.temporal_consistency_mode, TemporalConsistencyMode::LocalOklabReharmonizeRequired);
        assert_eq!(policy.pose_lock_mode, PoseLockMode::UnconstrainedPose);
        assert!(policy.requires_extra_local_qc_oklab_pass);
        assert!(!policy.allow_dispatch_without_explicit_ack);
        assert!(policy.dropped_channels.contains(&"DepthZ".to_string()));
        assert!(policy.dropped_channels.contains(&"OpticalFlow".to_string()));
        assert!(policy.dropped_channels.contains(&"PoseMask".to_string()));
        assert!(policy.estimated_fidelity_score < 0.30);
    }

    #[test]
    fn g_quarantine_rejects_non_finite_depth_and_sanctuary_bit31_pose_openexr_fail_closed() {
        let tmp = TempDirGuard::new("synth_wp_r8_03_exr_aux_gate");
        let renders_dir = tmp.path.join("renders");
        let quarantine_dir = tmp.path.join("quarantine");

        let clean_px = PrevisPixelGuide64::from_raw_aov(
            [0.2, 0.2, 0.2, 1.0],
            3.0,
            [0.0, 0.0, 1.0],
            [0.0, 0.0],
            1,
            1.0,
            101,
            202,
            false,
        );

        // 1. Inbound OpenEXR with DepthZ = f32::NAN (clean finite RGBA!) MUST fail closed
        let mut depth_nan_px = vec![clean_px; 16];
        depth_nan_px[5].depth_normal_octa[0] = f32::NAN;
        let depth_nan_exr = encode_openexr2_aov6_guides(4, 4, &depth_nan_px).unwrap();
        let shot_depth_nan = super::super::BurstShotSpec {
            shot_id: "shot_depth_nan".to_string(),
            duration_flicks: 705_600_000,
            shot_recipe_blake3: "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
                .to_string(),
            sanctuary_tainted_local_only: false,
            guide_exr_path: None,
        };
        let err_depth_nan = super::super::QuarantineAdmissionGate::admit_inbound_openexr_frames(
            &shot_depth_nan,
            &[depth_nan_exr],
            &quarantine_dir,
            &renders_dir,
            24.0,
        )
        .expect_err("Inbound OpenEXR with DepthZ=NaN must be rejected fail-closed");
        assert!(err_depth_nan.contains("non_finite_aux_samples=1"));
        assert!(!renders_dir.join("shot_depth_nan").exists());

        // 2. Inbound OpenEXR with NormalOctX = f32::INFINITY MUST fail closed
        let mut normal_inf_px = vec![clean_px; 16];
        normal_inf_px[3].depth_normal_octa[1] = f32::INFINITY;
        let normal_inf_exr = encode_openexr2_aov6_guides(4, 4, &normal_inf_px).unwrap();
        let err_normal_inf = super::super::QuarantineAdmissionGate::admit_inbound_openexr_frames(
            &shot_depth_nan,
            &[normal_inf_exr],
            &quarantine_dir,
            &renders_dir,
            24.0,
        )
        .expect_err("Inbound OpenEXR with NormalOctX=Inf must be rejected fail-closed");
        assert!(err_normal_inf.contains("non_finite_aux_samples=1"));

        // 3. Inbound OpenEXR with PoseMask bit-31 set (numeric >= SANCTUARY_POSE_BIT31 as f32) MUST fail closed
        let mut pose_numeric_px = vec![clean_px; 16];
        pose_numeric_px[2].motion_pose_mask[2] = (SANCTUARY_POSE_BIT31 | 7) as f32;
        let pose_numeric_exr = encode_openexr2_aov6_guides(4, 4, &pose_numeric_px).unwrap();
        let shot_pose = super::super::BurstShotSpec {
            shot_id: "shot_pose_bit31".to_string(),
            duration_flicks: 705_600_000,
            shot_recipe_blake3: "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"
                .to_string(),
            sanctuary_tainted_local_only: false,
            guide_exr_path: None,
        };
        let err_pose_numeric = super::super::QuarantineAdmissionGate::admit_inbound_openexr_frames(
            &shot_pose,
            &[pose_numeric_exr],
            &quarantine_dir,
            &renders_dir,
            24.0,
        )
        .expect_err("Inbound OpenEXR with numeric PoseMask bit-31 must be rejected fail-closed");
        assert!(err_pose_numeric.contains("SANCTUARY_POSE_BIT31"));
        assert!(!renders_dir.join("shot_pose_bit31").exists());

        // 4. Inbound OpenEXR with PoseMask bit-31 set via bit-packed f32::from_bits MUST fail closed
        let mut pose_bits_px = vec![clean_px; 16];
        pose_bits_px[4].motion_pose_mask[2] = f32::from_bits(SANCTUARY_POSE_BIT31 | 7);
        let pose_bits_exr = encode_openexr2_aov6_guides(4, 4, &pose_bits_px).unwrap();
        let err_pose_bits = super::super::QuarantineAdmissionGate::admit_inbound_openexr_frames(
            &shot_pose,
            &[pose_bits_exr],
            &quarantine_dir,
            &renders_dir,
            24.0,
        )
        .expect_err("Inbound OpenEXR with bit-packed PoseMask bit-31 must be rejected fail-closed");
        assert!(err_pose_bits.contains("SANCTUARY_POSE_BIT31"));
        assert!(!renders_dir.join("shot_pose_bit31").exists());
    }
}
