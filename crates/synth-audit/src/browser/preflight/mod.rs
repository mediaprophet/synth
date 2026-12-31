// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Streaming pure-Rust ecosystem container, manifest, VibeScript, and hygiene
//! preflight suite (100% parity target with `verify_corpus_hmc.py` +
//! `corpus_content_checks.py`).

pub mod emf;
pub mod formats;
pub mod hmc;
pub mod hygiene;
pub mod ten_d;

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::browser::visual::{sha256_file, sha256_hex};

pub use emf::{
    inspect_emf_bytes, inspect_emf_file, inspect_qac_bytes, inspect_qac_file,
    validate_emf_standpoint, EmfEpistemicClass, EmfReport, EMF_MAX_FILE_BYTES, EMF_V4_MAGIC,
    QAC_V1_MAGIC,
};
pub use formats::{
    inspect_ktx2_bytes, inspect_m64_file, inspect_n3_ttl_shex_file, inspect_p64_file,
    inspect_q42_bytes, inspect_q42_file, inspect_qap_file, inspect_qar_file, inspect_vibe_file,
    inspect_yaml_ld_file, FormatReport, Ktx2Report, Q42Report, PROLOG_SENTINEL_MAX_BYTES,
};
pub use hmc::{inspect_hmc_bytes, inspect_hmc_file, HmcReport};
pub use hygiene::{scan_hygiene, HygieneFinding};
pub use ten_d::{
    inspect_10d_bytes, inspect_10d_file, infer_is_static_asset, Container10dReport,
    FIELD_KIND_AREF, FIELD_KIND_HOLO, FIELD_KIND_INST, FIELD_KIND_IOVR, FIELD_KIND_TXVR,
    FLAG_DEFAULT_DISPOSITION_REFUSE, HEADER_10D_CRC_OFFSET, HEADER_10D_SIZE, MAGIC_10D,
    MAX_NON_RENDER_RATIO, SECTION_DESC_SIZE, SEC_FIELD_SIDECAR, SEC_MATERIALS, SEC_MID2,
    SEC_PROVENANCE, SEC_SKELETAL, SEC_SPATIAL_INDEX, SEC_TOPOLOGY, SEC_ENTITY_ONTOLOGY,
    TXVR_RECORD_BYTES,
};

pub const BUNDLE_MAGIC: &[u8; 4] = b"QBDL";
pub const BUNDLE_HEADER_SIZE: usize = 64;
pub const BUNDLE_CRC_OFFSET: usize = 36;
pub const BUNDLE_FLAG_PAGE_ALIGN_4096: u16 = 0x0001;
pub const Q42_HEADER_MAGIC: &[u8; 4] = b"Q42\0";
pub const Q42VOL_MAGIC: &[u8; 8] = b"Q42VOL\0\0";
pub const KTX2_MAGIC: [u8; 12] = [0xAB, 0x4B, 0x54, 0x58, 0x20, 0x32, 0x30, 0xBB, 0x0D, 0x0A, 0x1A, 0x0A];

/// Castagnoli CRC-32C table (reflected polynomial `0x82F63B78`).
#[cfg(not(feature = "ecosystem"))]
const CRC32C_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut j = 0;
        while j < 8 {
            c = if (c & 1) != 0 {
                (c >> 1) ^ 0x82F6_3B78
            } else {
                c >> 1
            };
            j += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
};

/// Fast Castagnoli CRC-32C update (delegates to `qualia-core-db` when `ecosystem` is enabled).
#[inline]
pub fn crc32c_update(crc: u32, data: &[u8]) -> u32 {
    #[cfg(feature = "ecosystem")]
    {
        qualia_core_db::container_10d::crc32c::crc32c_update(crc, data)
    }
    #[cfg(not(feature = "ecosystem"))]
    {
        let mut c = crc;
        for &b in data {
            c = CRC32C_TABLE[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
        }
        c
    }
}

/// Fast Castagnoli CRC-32C digest.
#[inline]
pub fn crc32c(data: &[u8]) -> u32 {
    #[cfg(feature = "ecosystem")]
    {
        qualia_core_db::container_10d::crc32c::crc32c(data)
    }
    #[cfg(not(feature = "ecosystem"))]
    {
        crc32c_update(!0, data) ^ !0
    }
}

pub fn compute_zeroed_field_crc32c(data: &[u8], zero_offset: usize) -> u32 {
    let mut c = crc32c_update(!0, &data[..zero_offset]);
    c = crc32c_update(c, &[0, 0, 0, 0]);
    c = crc32c_update(c, &data[zero_offset + 4..]);
    c ^ !0
}

/// Stream whole-file CRC-32C in 1 MiB chunks, treating `[zero_offset..zero_offset+4]` as zeros.
pub fn crc32c_file_zeroed(path: &Path, zero_offset: u64) -> Result<u32> {
    let mut f = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut buf = vec![0u8; 1024 * 1024];
    let mut pos = 0u64;
    let mut crc = !0u32;
    let zero_end = zero_offset.saturating_add(4);
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        let chunk_end = pos + n as u64;
        if chunk_end > zero_offset && pos < zero_end {
            let s = zero_offset.saturating_sub(pos) as usize;
            let e = (zero_end.min(chunk_end) - pos) as usize;
            for b in &mut buf[s..e] {
                *b = 0;
            }
        }
        crc = crc32c_update(crc, &buf[..n]);
        pos = chunk_end;
    }
    Ok(crc ^ !0)
}

/// Read an exact byte slice from a file without loading the full container into RAM.
pub(crate) fn read_file_slice(path: &Path, offset: u64, len: usize) -> Result<Vec<u8>> {
    let mut f = File::open(path)?;
    f.seek(SeekFrom::Start(offset))?;
    let mut out = vec![0u8; len];
    f.read_exact(&mut out)?;
    Ok(out)
}

pub(crate) fn read_u16_le(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

pub(crate) fn read_u32_le(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

pub(crate) fn read_u64_le(b: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        b[off],
        b[off + 1],
        b[off + 2],
        b[off + 3],
        b[off + 4],
        b[off + 5],
        b[off + 6],
        b[off + 7],
    ])
}

pub(crate) fn read_f32_le(b: &[u8], off: usize) -> f32 {
    f32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

/// Helper to compute SHA-256 hex digest directly from bytes.
pub fn digest_hex(bytes: &[u8]) -> String {
    sha256_hex(bytes)
}

/// Cryptographic + mtime snapshot proving zero-recompile dynamic mounts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinarySnapshot {
    pub path: PathBuf,
    pub bytes: u64,
    pub mtime_ns: u128,
    pub sha256: String,
}

impl BinarySnapshot {
    pub fn capture(path: impl AsRef<Path>) -> Result<Self> {
        let p = path.as_ref().to_path_buf();
        let meta = std::fs::metadata(&p)
            .with_context(|| format!("missing binary snapshot target {}", p.display()))?;
        let mtime_ns = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        Ok(Self {
            sha256: sha256_file(&p)?,
            bytes: meta.len(),
            mtime_ns,
            path: p,
        })
    }

    pub fn verify_unchanged(&self) -> Result<()> {
        let now = Self::capture(&self.path)?;
        if now.sha256 != self.sha256 || now.bytes != self.bytes || now.mtime_ns != self.mtime_ns {
            bail!(
                "zero-recompile violation for {}: sha256 {}->{}, bytes {}->{}, mtime {}->{}",
                self.path.display(),
                self.sha256,
                now.sha256,
                self.bytes,
                now.bytes,
                self.mtime_ns,
                now.mtime_ns
            );
        }
        Ok(())
    }
}

/// Unified streaming preflight entrypoint for any supported ecosystem file or directory.
/// Returns `(valid, json_report)` without loading multi-GiB `.hmc` or `.p64` files into RAM.
pub fn inspect_path(path: &Path) -> Result<(bool, Value)> {
    if path.is_dir() {
        let findings = scan_hygiene(path);
        let valid = findings.is_empty();
        return Ok((
            valid,
            json!({ "target": path.display().to_string(), "format": "directory_hygiene", "valid": valid, "hygiene_findings": findings }),
        ));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "10d" => {
            let r = inspect_10d_file(path)?;
            Ok((r.valid, serde_json::to_value(r)?))
        }
        "hmc" => {
            let r = inspect_hmc_file(path)?;
            Ok((r.valid, serde_json::to_value(r)?))
        }
        "q42" => {
            let r = inspect_q42_file(path)?;
            Ok((r.valid, serde_json::to_value(r)?))
        }
        "ktx2" => {
            let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
            let r = inspect_ktx2_bytes(&bytes, &path.display().to_string());
            Ok((r.valid, serde_json::to_value(r)?))
        }
        "m64" => {
            let r = inspect_m64_file(path)?;
            Ok((r.valid, serde_json::to_value(r)?))
        }
        "emf" => {
            let r = inspect_emf_file(path)?;
            Ok((r.valid, serde_json::to_value(r)?))
        }
        "p64" => {
            let r = inspect_p64_file(path)?;
            Ok((r.valid, serde_json::to_value(r)?))
        }
        "qac" => {
            let r = inspect_qac_file(path)?;
            Ok((r.valid, serde_json::to_value(r)?))
        }
        "qap" => {
            let r = inspect_qap_file(path)?;
            Ok((r.valid, serde_json::to_value(r)?))
        }
        "qar" => {
            let r = inspect_qar_file(path)?;
            Ok((r.valid, serde_json::to_value(r)?))
        }
        "vibe" => {
            let r = inspect_vibe_file(path)?;
            Ok((r.valid, serde_json::to_value(r)?))
        }
        "yaml" | "yml" => {
            let r = inspect_yaml_ld_file(path)?;
            Ok((r.valid, serde_json::to_value(r)?))
        }
        "n3" | "ttl" | "shex" => {
            let r = inspect_n3_ttl_shex_file(path)?;
            Ok((r.valid, serde_json::to_value(r)?))
        }
        _ => {
            let findings = scan_hygiene(path);
            let valid = findings.is_empty();
            Ok((
                valid,
                json!({ "target": path.display().to_string(), "format": "hygiene", "valid": valid, "hygiene_findings": findings }),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32c_matches_standard_check_vector() {
        assert_eq!(crc32c(b"123456789"), 0xE306_9283);
    }

    #[test]
    fn binary_snapshot_detects_unchanged_and_mutated_files() {
        let p = std::env::temp_dir().join(format!("synth-audit-snap-{}.bin", std::process::id()));
        std::fs::write(&p, b"wasm-v1").unwrap();
        let snap = BinarySnapshot::capture(&p).unwrap();
        assert!(snap.verify_unchanged().is_ok());
        std::fs::write(&p, b"wasm-v2").unwrap();
        assert!(snap.verify_unchanged().is_err());
        let _ = std::fs::remove_file(&p);
    }
}
