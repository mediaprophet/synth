// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::crypto::network::aead::{decrypt_in_place, encrypt_in_place};
use qualia_core_db::crypto::network::entropy::fill_os;
use qualia_core_db::crypto::network::kdf::hkdf_sha384;
use qualia_core_db::crypto::network::types::{AEAD_KEY_LEN, AEAD_NONCE_LEN, AEAD_TAG_LEN};
use qualia_core_db::identity::key_vault::{KeyRole, KeyVault};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{compiler_fence, Ordering};

const WELLFAIR_VAULT_MAGIC: [u8; 8] = *b"WFKV0001";
const WELLFAIR_KDF_INFO: &[u8] = b"qualia:wellfair:credential-vault:v1";

pub(super) fn zeroize_slice_volatile(buf: &mut [u8]) {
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
    pub(super) vault_id: String,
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
