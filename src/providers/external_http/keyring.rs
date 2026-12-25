// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::credentials::{
    zeroize_slice_volatile, CredentialSource, ResolvedCredential, SecretCredential,
    WellFairVaultHandle,
};
use std::collections::BTreeMap;
use std::fmt;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::process::Command;
use std::sync::Mutex;

pub(super) const DEFAULT_KEYRING_SERVICE: &str = "webizen.synth.external_burst";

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
