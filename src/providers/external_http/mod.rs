// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! FR-API-02..06: Real HTTPS `ExternalBurstAdapter`, OS-Keyring / WellFair Credential
//! Isolation, BLAKE3 `$0.00` Shot Cache, Conditioning Degradation Matrix & Binary
//! `OpenEXR` `QuarantineAdmissionGate` Verification.
//!
//! Enforces `Sphere::Selfhood` Sanctuary egress gates, zero secret leakage (`[REDACTED]`),
//! and fail-closed OpenEXR 2.0 / ITU-R BT.1702 Harding admission verification.

mod cache;
mod client;
mod codec;
mod credentials;
mod endpoints;
mod keyring;
mod openexr_decode;
mod policy;
mod quarantine_gate;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_gates;
#[cfg(test)]
mod tests_quarantine;

pub use cache::{Blake3ShotCache, CachedShotFrameRecord, CachedShotHit, CachedShotManifest};
pub use client::HttpExternalBurstAdapter;
pub use codec::{base64_decode, base64_encode};
pub use credentials::{
    CredentialSource, ResolvedCredential, SecretCredential, WellFairVaultHandle,
};
pub use endpoints::HttpExternalBurstConfig;
pub use keyring::{CredentialVault, InMemoryKeyringBackend, OsKeyringBackend, PlatformOsKeyring};
pub use openexr_decode::{decode_openexr2_scanline_rgba, DecodedOpenExrFrame};
pub use policy::{
    AdapterCapabilities, BurstDispatchRequest, BurstDispatchResult, ConditioningDegradationMatrix,
    ConditioningDegradationPolicy, ConditioningFidelityTier, ConditioningImagePayload,
    ConditioningInputsAvailability, CostQuote, ExternalBurstAdapter, PoseLockMode,
    ProviderLicenseRegime, SpatialLockMode, TemporalConsistencyMode,
};
