// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Signed GitHub-release updates (CNSA 2.0 QECP `Ed25519 + ML-DSA-87`).
//!
//! Binds the SHA-256 of the artifact with a hybrid post-quantum QECP (`Ed25519 + ML-DSA-87`)
//! `7,321`-byte `QECP\x01\x87` bundle under context label `synth.release.sha256.v1`.
//! The 32-byte master seed stays in gitignored `.synth/update-seed.hex` / `SYNTH_UPDATE_SEED`;
//! the Ed25519 public key (`update-public.hex`) and 32-byte QECP hybrid fingerprint
//! (`update-qecp-fingerprint.hex`) are compiled into the binary.

use qualia_core_db::crypto::network::entropy::fill_os;
use qualia_core_db::crypto::network::qecp::{
    encode_signed_bundle87, sign_qecp87_deterministic, verify_signed_bundle87, QecpProof87,
    QecpPublicKey87, QecpSecretKey87, QECP_BUNDLE87_WIRE_LEN,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

mod cli;
mod github;
#[cfg(test)]
mod tests;

pub use cli::{dispatch, run_cli};
pub use github::{
    apply_artifact, github_release_status, parse_github_release, platform_portable_name,
    upgrade_latest, upgrade_latest_in,
};
#[cfg(test)]
use github::upgrade_install_dest;

pub const RELEASE_SIGN_CONTEXT: &[u8] = b"synth.release.sha256.v1";
pub const RELEASE_PUBLIC_KEY_HEX: &str = include_str!("../../../.synth/update-public.hex");
pub const RELEASE_QECP_FINGERPRINT_HEX: &str =
    include_str!("../../../.synth/update-qecp-fingerprint.hex");
pub const RELEASES_URL: &str = "https://github.com/mediaprophet/synth/releases";
pub const GITHUB_API_LATEST: &str =
    "https://api.github.com/repos/mediaprophet/synth/releases/latest";
pub const GITHUB_SECRET_NAME: &str = "SYNTH_UPDATE_SEED";
const SEED_FILE_NAME: &str = "update-seed.hex";

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct UpdateArg {
    pub action: Option<String>,
    pub artifact: Option<String>,
    pub sig: Option<String>,
    pub dest: Option<String>,
}

pub fn signing_info() -> Value {
    json!({
        "algorithm": "qecp-ed25519+ml-dsa-87",
        "context": std::str::from_utf8(RELEASE_SIGN_CONTEXT).unwrap_or("synth.release.sha256.v1"),
        "public_key_hex": RELEASE_PUBLIC_KEY_HEX.trim(),
        "qecp_fingerprint_hex": RELEASE_QECP_FINGERPRINT_HEX.trim(),
        "binds": "SHA-256 of the artifact bytes (QualiaDB QECP Ed25519 + ML-DSA-87)",
        "github_secret": GITHUB_SECRET_NAME,
        "releases_url": RELEASES_URL
    })
}

pub fn release_public_key() -> Result<[u8; 32], String> {
    parse_hex32(RELEASE_PUBLIC_KEY_HEX)
}

pub fn release_qecp_fingerprint() -> Result<[u8; 32], String> {
    parse_hex32(RELEASE_QECP_FINGERPRINT_HEX)
}

/// Derive the CNSA 2.0 `Ed25519 + ML-DSA-87` release keypair from the 32-byte `SYNTH_UPDATE_SEED`
/// preserving `ed25519_pk == public_from_seed(seed)` while deriving `mldsa87` from a domain-separated SHA-256 KDF.
pub fn derive_release_qecp_keypair(seed: &[u8; 32]) -> (QecpSecretKey87, QecpPublicKey87) {
    let mut h = Sha256::new();
    h.update(b"synth.release.qecp.mldsa87.v1\0");
    h.update(seed);
    let mldsa87_seed: [u8; 32] = h.finalize().into();
    QecpSecretKey87::from_seeds(seed, &mldsa87_seed)
}

pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn parse_hex32(raw: &str) -> Result<[u8; 32], String> {
    let s: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    if s.len() != 64 {
        return Err(format!("expected 64 hex chars, got {}", s.len()));
    }
    let mut out = [0u8; 32];
    for i in 0..32 {
        out[i] = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16)
            .map_err(|_| "invalid hex in 32-byte value".to_string())?;
    }
    Ok(out)
}

fn parse_qecp_bundle_hex(raw: &str) -> Result<[u8; QECP_BUNDLE87_WIRE_LEN], String> {
    let s: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    let expected_chars = QECP_BUNDLE87_WIRE_LEN * 2;
    if s.len() != expected_chars {
        return Err(format!(
            "expected {expected_chars} hex chars for QECP (Ed25519+ML-DSA-87) signature bundle, got {}",
            s.len()
        ));
    }
    let mut out = [0u8; QECP_BUNDLE87_WIRE_LEN];
    for i in 0..QECP_BUNDLE87_WIRE_LEN {
        out[i] = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16)
            .map_err(|_| "invalid hex in QECP signature bundle".to_string())?;
    }
    Ok(out)
}

pub fn sha256_file(path: &Path) -> Result<[u8; 32], String> {
    let bytes = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    Ok(Sha256::digest(&bytes).into())
}

pub fn sign_digest(
    seed: &[u8; 32],
    digest: &[u8; 32],
) -> Result<[u8; QECP_BUNDLE87_WIRE_LEN], String> {
    let (sk, pk) = derive_release_qecp_keypair(seed);
    let mut proof = QecpProof87::zeroed();
    sign_qecp87_deterministic(&sk, digest, RELEASE_SIGN_CONTEXT, &mut proof)
        .map_err(|e| format!("QECP (Ed25519+ML-DSA-87) sign failed: {e:?}"))?;
    let mut bundle = [0u8; QECP_BUNDLE87_WIRE_LEN];
    encode_signed_bundle87(&pk, &proof, &mut bundle);
    Ok(bundle)
}

pub fn verify_digest(
    digest: &[u8; 32],
    bundle: &[u8; QECP_BUNDLE87_WIRE_LEN],
) -> Result<(), String> {
    let ed_pk = release_public_key()?;
    let qecp_fp = release_qecp_fingerprint()?;
    let verified_pk =
        verify_signed_bundle87(bundle, digest, RELEASE_SIGN_CONTEXT, Some(&qecp_fp)).map_err(
            |_| {
                "QECP (Ed25519+ML-DSA-87) signature does not match the embedded Synth release keys"
                    .to_string()
            },
        )?;
    if verified_pk.ed25519_pk != ed_pk {
        return Err("QECP bundle Ed25519 public key does not match embedded update-public.hex".into());
    }
    Ok(())
}

fn default_key_dir() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".synth");
    if manifest.parent().map(|p| p.is_dir()).unwrap_or(false) {
        manifest
    } else {
        PathBuf::from(".synth")
    }
}

fn seed_path(dir: &Path) -> PathBuf {
    dir.join(SEED_FILE_NAME)
}

pub fn load_seed(explicit: Option<&Path>) -> Result<[u8; 32], String> {
    if let Ok(env) = std::env::var("SYNTH_UPDATE_SEED") {
        let trimmed = env.trim();
        if !trimmed.is_empty() {
            return parse_hex32(trimmed);
        }
    }
    if let Some(path) = explicit {
        let raw = fs::read_to_string(path).map_err(|e| format!("read seed {}: {e}", path.display()))?;
        return parse_hex32(&raw);
    }
    let default = seed_path(&default_key_dir());
    if default.is_file() {
        let raw = fs::read_to_string(&default)
            .map_err(|e| format!("read seed {}: {e}", default.display()))?;
        return parse_hex32(&raw);
    }
    Err(format!(
        "No update seed. Set {GITHUB_SECRET_NAME} or pass --seed-file. Generate with `synth update keygen`."
    ))
}

/// Write a new 32-byte seed (gitignored) and matching public-key sidecar.
pub fn keygen(out_dir: Option<&Path>, force: bool) -> Result<Value, String> {
    let dir = out_dir.map(Path::to_path_buf).unwrap_or_else(default_key_dir);
    fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let seed_file = seed_path(&dir);
    if seed_file.exists() && !force {
        return Err(format!(
            "seed already exists at {} (pass --force to rotate; then re-embed the public key)",
            seed_file.display()
        ));
    }
    let mut seed = [0u8; 32];
    fill_os(&mut seed).map_err(|e| format!("OS CSPRNG failed: {e:?}"))?;
    let (_qecp_sk, qecp_pk) = derive_release_qecp_keypair(&seed);
    let pk = qecp_pk.ed25519_pk;
    let qecp_fp = qecp_pk.fingerprint32();
    fs::write(&seed_file, to_hex(&seed)).map_err(|e| format!("write seed: {e}"))?;
    let pk_file = dir.join("update-public.hex");
    fs::write(&pk_file, format!("{}\n", to_hex(&pk))).map_err(|e| format!("write public: {e}"))?;
    let fp_file = dir.join("update-qecp-fingerprint.hex");
    fs::write(&fp_file, format!("{}\n", to_hex(&qecp_fp)))
        .map_err(|e| format!("write qecp fingerprint: {e}"))?;
    Ok(json!({
        "schema": "synth.update-keygen/v2-qecp",
        "algorithm": "qecp-ed25519+ml-dsa-87",
        "seed_path": seed_file.display().to_string(),
        "public_key_path": pk_file.display().to_string(),
        "qecp_fingerprint_path": fp_file.display().to_string(),
        "public_key_hex": to_hex(&pk),
        "qecp_fingerprint_hex": to_hex(&qecp_fp),
        "github_secret": GITHUB_SECRET_NAME,
        "note": "Paste the 64 hex chars from the seed file into the GitHub Actions secret. Do not commit the seed."
    }))
}

pub fn sign_artifact(artifact: &Path, seed_file: Option<&Path>) -> Result<Value, String> {
    if !artifact.is_file() {
        return Err(format!("artifact not found: {}", artifact.display()));
    }
    let seed = load_seed(seed_file)?;
    let (_qecp_sk, qecp_pk) = derive_release_qecp_keypair(&seed);
    let pk = qecp_pk.ed25519_pk;
    let embedded = release_public_key()?;
    let embedded_fp = release_qecp_fingerprint()?;
    if pk != embedded || qecp_pk.fingerprint32() != embedded_fp {
        return Err(
            "seed does not match the QECP keys compiled into this binary; re-embed update-public.hex and update-qecp-fingerprint.hex"
                .into(),
        );
    }
    let digest = sha256_file(artifact)?;
    let sig = sign_digest(&seed, &digest)?;
    let sig_path = sig_path_for(artifact);
    let sha_path = sha_path_for(artifact);
    fs::write(&sig_path, format!("{}\n", to_hex(&sig))).map_err(|e| format!("write sig: {e}"))?;
    let name = artifact
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("artifact");
    fs::write(&sha_path, format!("{}  {}\n", to_hex(&digest), name))
        .map_err(|e| format!("write sha256: {e}"))?;
    Ok(json!({
        "schema": "synth.update-sign/v1",
        "artifact": artifact.display().to_string(),
        "sha256": to_hex(&digest),
        "signature": to_hex(&sig),
        "sig_path": sig_path.display().to_string(),
        "sha256_path": sha_path.display().to_string(),
        "public_key_hex": to_hex(&pk),
        "context": std::str::from_utf8(RELEASE_SIGN_CONTEXT).unwrap_or("")
    }))
}

fn sig_path_for(artifact: &Path) -> PathBuf {
    let mut p = artifact.as_os_str().to_os_string();
    p.push(".sig");
    PathBuf::from(p)
}

fn sha_path_for(artifact: &Path) -> PathBuf {
    let mut p = artifact.as_os_str().to_os_string();
    p.push(".sha256");
    PathBuf::from(p)
}

pub fn verify_artifact(artifact: &Path, sig: Option<&Path>) -> Result<Value, String> {
    if !artifact.is_file() {
        return Err(format!("artifact not found: {}", artifact.display()));
    }
    let sig_path = sig.map(Path::to_path_buf).unwrap_or_else(|| sig_path_for(artifact));
    let raw = fs::read_to_string(&sig_path)
        .map_err(|e| format!("read signature {}: {e}", sig_path.display()))?;
    let bundle = parse_qecp_bundle_hex(&raw)?;
    let digest = sha256_file(artifact)?;
    verify_digest(&digest, &bundle)?;
    Ok(json!({
        "schema": "synth.update-verify/v1",
        "ok": true,
        "artifact": artifact.display().to_string(),
        "sha256": to_hex(&digest),
        "sig_path": sig_path.display().to_string(),
        "public_key_hex": RELEASE_PUBLIC_KEY_HEX.trim()
    }))
}

pub(super) fn would_overwrite_running_exe(dest: &Path) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    if dest == exe {
        return true;
    }
    if let (Ok(d), Ok(e)) = (fs::canonicalize(dest), fs::canonicalize(&exe)) {
        return d == e;
    }
    dest.file_name() == exe.file_name() && dest.parent() == exe.parent()
}

pub(super) fn install_dest(artifact: &Path, dest_dir: Option<&Path>) -> Result<PathBuf, String> {
    let name = artifact
        .file_name()
        .ok_or_else(|| "artifact has no file name".to_string())?;
    let dir = if let Some(dir) = dest_dir {
        dir.to_path_buf()
    } else {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        exe.parent()
            .ok_or_else(|| "current exe has no parent directory".to_string())?
            .to_path_buf()
    };
    fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let dest = dir.join(name);
    if would_overwrite_running_exe(&dest) {
        let stem = artifact
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("synth");
        let ext = artifact
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| format!(".{e}"))
            .unwrap_or_default();
        return Ok(dir.join(format!("{stem}.new{ext}")));
    }
    Ok(dest)
}
