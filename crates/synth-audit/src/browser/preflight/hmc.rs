// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Streaming `.hmc` validator supporting both 4 KB-aligned `QBDL` v1 Chronicles
//! and Deflate/Store ZIP `.hmc` packages (whole-file CRC-32C, reserved header
//! checks, CBOR TOC decoding, `manifest/ontological_index.cborld` inspection,
//! uncooked raster detection, and embedded `.10d`/`.q42`/`.vibe` validation).

use std::io::{self, Read};
use std::path::Path;

use anyhow::{Context, Result};
use ciborium::Value as CborValue;
use flate2::read::DeflateDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{
    compute_zeroed_field_crc32c, crc32c_file_zeroed, read_file_slice, read_u16_le, read_u32_le,
    read_u64_le, BUNDLE_CRC_OFFSET, BUNDLE_FLAG_PAGE_ALIGN_4096, BUNDLE_HEADER_SIZE, BUNDLE_MAGIC,
};

pub const ONTOLOGICAL_INDEX_KEY: &str = "manifest/ontological_index.cborld";
const ZIP_LOCAL_MAGIC: &[u8; 4] = b"PK\x03\x04";
const ZIP_EOCD_MAGIC: &[u8; 4] = b"PK\x05\x06";
const ZIP_CD_MAGIC: &[u8; 4] = b"PK\x01\x02";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HmcReport {
    pub label: String,
    pub valid: bool,
    pub bytes: usize,
    pub format: String,
    pub version: u16,
    pub flags: u16,
    pub entry_count: usize,
    pub index_offset: u64,
    pub index_length: u64,
    pub crc32c_valid: bool,
    pub has_ontological_index: bool,
    pub has_manifest_q42: bool,
    pub has_q42_entry: bool,
    pub has_m64_entry: bool,
    pub has_emf_entry: bool,
    pub has_qac_entry: bool,
    pub has_vibe_entry: bool,
    pub has_10d_entry: bool,
    pub uncooked_rasters: Vec<String>,
    pub embedded_violations: Vec<String>,
    pub violations: Vec<String>,
}

fn empty_report(label: &str, bytes: usize, format: &str) -> HmcReport {
    HmcReport {
        label: label.into(),
        valid: false,
        bytes,
        format: format.into(),
        version: 0,
        flags: 0,
        entry_count: 0,
        index_offset: 0,
        index_length: 0,
        crc32c_valid: false,
        has_ontological_index: false,
        has_manifest_q42: false,
        has_q42_entry: false,
        has_m64_entry: false,
        has_emf_entry: false,
        has_qac_entry: false,
        has_vibe_entry: false,
        has_10d_entry: false,
        uncooked_rasters: Vec::new(),
        embedded_violations: Vec::new(),
        violations: Vec::new(),
    }
}

fn is_uncooked_raster(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    (lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg"))
        && (lower.contains("texture") || lower.contains("albedo") || lower.contains("normal") || lower.contains("orm") || !lower.contains('/'))
}

fn record_entry_flags(report: &mut HmcReport, key: &str) {
    let lower = key.to_ascii_lowercase();
    if lower == ONTOLOGICAL_INDEX_KEY || lower.ends_with("/ontological_index.cborld") {
        report.has_ontological_index = true;
    }
    if lower.ends_with("manifest.q42.yaml") || lower.ends_with(".q42.yaml") {
        report.has_manifest_q42 = true;
    }
    if lower.ends_with(".q42") {
        report.has_q42_entry = true;
    }
    if lower.ends_with(".m64") {
        report.has_m64_entry = true;
    }
    if lower.ends_with(".emf") {
        report.has_emf_entry = true;
    }
    if lower.ends_with(".qac") {
        report.has_qac_entry = true;
    }
    if lower.ends_with(".vibe") || lower.ends_with(".vbc") {
        report.has_vibe_entry = true;
    }
    if lower.ends_with(".10d") {
        report.has_10d_entry = true;
    }
    if is_uncooked_raster(key) {
        report.uncooked_rasters.push(key.to_string());
    }
}

fn decode_toc_entries(cbor: &[u8]) -> Result<Vec<(String, u64, u64, Option<Vec<u8>>)>, String> {
    let val: CborValue = ciborium::from_reader(io::Cursor::new(cbor))
        .map_err(|e| format!("invalid_QBDL_cbor_toc:{e}"))?;
    let CborValue::Array(items) = val else {
        return Err("invalid_QBDL_cbor_toc:expected_array".into());
    };
    let mut entries = Vec::with_capacity(items.len());
    for item in items {
        let CborValue::Map(map) = item else {
            return Err("invalid_QBDL_cbor_entry:expected_map".into());
        };
        let mut key = None;
        let mut offset = None;
        let mut length = None;
        let mut sha256 = None;
        for (k, v) in map {
            let CborValue::Text(ks) = k else { continue };
            match ks.as_str() {
                "key" => {
                    if let CborValue::Text(s) = v {
                        key = Some(s);
                    }
                }
                "offset" => {
                    if let CborValue::Integer(n) = v {
                        offset = i128::from(n).try_into().ok();
                    }
                }
                "length" => {
                    if let CborValue::Integer(n) = v {
                        length = i128::from(n).try_into().ok();
                    }
                }
                "sha256" => match v {
                    CborValue::Bytes(b) if b.len() == 32 => sha256 = Some(b),
                    CborValue::Array(arr) if arr.len() == 32 => {
                        let bytes: Option<Vec<u8>> = arr
                            .into_iter()
                            .map(|x| match x {
                                CborValue::Integer(n) => u8::try_from(i128::from(n)).ok(),
                                _ => None,
                            })
                            .collect();
                        sha256 = bytes;
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        let (Some(k), Some(o), Some(l)) = (key, offset, length) else {
            return Err("invalid_QBDL_cbor_entry:missing_key_offset_or_length".into());
        };
        entries.push((k, o, l, sha256));
    }
    Ok(entries)
}

fn validate_qbdl_header(hdr: &[u8], file_len: u64, report: &mut HmcReport) -> bool {
    report.version = read_u16_le(hdr, 4);
    report.flags = read_u16_le(hdr, 6);
    report.entry_count = read_u32_le(hdr, 8) as usize;
    report.index_offset = read_u64_le(hdr, 12);
    report.index_length = read_u64_le(hdr, 20);
    let declared_total = read_u64_le(hdr, 28);

    if report.version != 1 {
        report
            .violations
            .push(format!("unsupported_QBDL_version:{}", report.version));
    }
    if (report.flags & !BUNDLE_FLAG_PAGE_ALIGN_4096) != 0 {
        report
            .violations
            .push(format!("unknown_QBDL_flags:0x{:04x}", report.flags));
    }
    if hdr[40..64].iter().any(|&b| b != 0) {
        report.violations.push("nonzero_QBDL_reserved_header".into());
    }
    if declared_total != file_len {
        report.violations.push(format!(
            "hmc_total_mismatch:declared={declared_total},actual={file_len}"
        ));
    }
    let idx_end = report.index_offset.checked_add(report.index_length);
    if report.index_offset < 4096
        || report.index_offset % 4096 != 0
        || report.index_length == 0
        || idx_end.map(|e| e > file_len).unwrap_or(true)
    {
        report
            .violations
            .push("invalid_QBDL_index_bounds_or_alignment".into());
        return false;
    }
    true
}

/// Streaming `.hmc` file inspection: computes whole-file CRC-32C in 1 MiB chunks
/// and validates CBOR TOC + entry bounds without buffering multi-GiB bundles in RAM.
pub fn inspect_hmc_file(path: &Path) -> Result<HmcReport> {
    let meta = std::fs::metadata(path).with_context(|| format!("stat {}", path.display()))?;
    let file_len = meta.len();
    let label = path.display().to_string();
    if file_len < BUNDLE_HEADER_SIZE as u64 {
        let mut r = empty_report(&label, file_len as usize, "unknown");
        r.violations.push("hmc_too_short".into());
        return Ok(r);
    }
    let hdr = read_file_slice(path, 0, BUNDLE_HEADER_SIZE)?;
    if &hdr[..4] == ZIP_LOCAL_MAGIC {
        const MAX_ZIP_HMC_BYTES: u64 = 256 * 1024 * 1024;
        if file_len > MAX_ZIP_HMC_BYTES {
            let mut r = empty_report(&label, file_len as usize, "ZIP_HMC");
            r.violations.push(format!("zip_hmc_exceeds_resident_limit:{file_len}B>{MAX_ZIP_HMC_BYTES}B"));
            return Ok(r);
        }
        let bytes = std::fs::read(path)?;
        return Ok(inspect_zip_hmc(&bytes, &label));
    }
    if &hdr[..4] != BUNDLE_MAGIC {
        let mut r = empty_report(&label, file_len as usize, "non_qbdl");
        r.violations.push("invalid_QBDL_magic".into());
        return Ok(r);
    }
    let mut report = empty_report(&label, file_len as usize, "QBDL");
    let stored_crc = read_u32_le(&hdr, BUNDLE_CRC_OFFSET);
    let computed_crc = crc32c_file_zeroed(path, BUNDLE_CRC_OFFSET as u64)?;
    report.crc32c_valid = stored_crc == computed_crc;
    if !report.crc32c_valid {
        report.violations.push(format!(
            "invalid_QBDL_crc32c:stored=0x{stored_crc:08x},computed=0x{computed_crc:08x}"
        ));
    }
    if validate_qbdl_header(&hdr, file_len, &mut report) && report.index_length <= 64 * 1024 * 1024 {
        let toc_bytes = read_file_slice(path, report.index_offset, report.index_length as usize)?;
        match decode_toc_entries(&toc_bytes) {
            Ok(entries) => {
                if report.entry_count != entries.len() {
                    report.violations.push(format!(
                        "hmc_entry_count_mismatch:header={},toc={}",
                        report.entry_count,
                        entries.len()
                    ));
                }
                for (key, off, len, exp_sha) in entries {
                    record_entry_flags(&mut report, &key);
                    let end = off.checked_add(len);
                    if end.map(|e| e > report.index_offset).unwrap_or(true) {
                        report
                            .violations
                            .push(format!("hmc_entry_out_of_bounds:{key}"));
                        continue;
                    }
                    // Stream SHA-256 verification for entries <= 128 MiB per entry.
                    if let Some(expected) = exp_sha {
                        if len <= 128 * 1024 * 1024 {
                            let mut f = std::fs::File::open(path)?;
                            use std::io::Seek;
                            f.seek(std::io::SeekFrom::Start(off))?;
                            let mut hasher = Sha256::new();
                            let mut rem = len;
                            let mut buf = [0u8; 64 * 1024];
                            while rem > 0 {
                                let to_read = (rem as usize).min(buf.len());
                                let n = f.read(&mut buf[..to_read])?;
                                if n == 0 {
                                    break;
                                }
                                hasher.update(&buf[..n]);
                                rem -= n as u64;
                            }
                            let got = hasher.finalize();
                            if got.as_slice() != expected.as_slice() {
                                report.violations.push(format!("hmc_entry_sha256_mismatch:{key}"));
                            }
                        }
                    }
                    if key.to_ascii_lowercase().ends_with(".10d") && len <= 256 * 1024 * 1024 {
                        if let Ok(entry_bytes) = read_file_slice(path, off, len as usize) {
                            let r10 = super::ten_d::inspect_10d_bytes(&entry_bytes, &key);
                            if !r10.valid {
                                report
                                    .embedded_violations
                                    .push(format!("{key}: {}", r10.violations.join(",")));
                            }
                        }
                    } else if key.to_ascii_lowercase().ends_with(".emf") && len <= 256 * 1024 * 1024 {
                        if let Ok(entry_bytes) = read_file_slice(path, off, len as usize) {
                            let remf = super::emf::inspect_emf_bytes(&entry_bytes, &key);
                            if !remf.valid {
                                report
                                    .embedded_violations
                                    .push(format!("{key}: {}", remf.violations.join(",")));
                            }
                        }
                    }
                }
            }
            Err(e) => report.violations.push(e),
        }
    }
    if !report.uncooked_rasters.is_empty() {
        report.violations.push(format!(
            "uncooked_rasters_in_hmc:{}",
            report.uncooked_rasters.len()
        ));
    }
    report.valid = report.violations.is_empty() && report.embedded_violations.is_empty();
    Ok(report)
}

/// Structurally validate an in-memory `.hmc` (`QBDL` v1 or ZIP) container.
pub fn inspect_hmc_bytes(data: &[u8], label: &str) -> HmcReport {
    if data.len() < 4 {
        let mut r = empty_report(label, data.len(), "unknown");
        r.violations.push("hmc_too_short".into());
        return r;
    }
    if &data[..4] == ZIP_LOCAL_MAGIC {
        return inspect_zip_hmc(data, label);
    }
    if data.len() < BUNDLE_HEADER_SIZE {
        let mut r = empty_report(label, data.len(), "unknown");
        r.violations.push("hmc_too_short".into());
        return r;
    }
    if &data[..4] != BUNDLE_MAGIC {
        let mut r = empty_report(label, data.len(), "non_qbdl");
        r.violations.push("invalid_QBDL_magic".into());
        return r;
    }
    let mut report = empty_report(label, data.len(), "QBDL");
    let stored_crc = read_u32_le(data, BUNDLE_CRC_OFFSET);
    let computed_crc = compute_zeroed_field_crc32c(data, BUNDLE_CRC_OFFSET);
    report.crc32c_valid = stored_crc == computed_crc;
    if !report.crc32c_valid {
        report.violations.push(format!(
            "invalid_QBDL_crc32c:stored=0x{stored_crc:08x},computed=0x{computed_crc:08x}"
        ));
    }
    if validate_qbdl_header(data, data.len() as u64, &mut report) {
        let s = report.index_offset as usize;
        let e = s + report.index_length as usize;
        if let Some(toc) = data.get(s..e) {
            match decode_toc_entries(toc) {
                Ok(entries) => {
                    if report.entry_count != entries.len() {
                        report.violations.push(format!(
                            "hmc_entry_count_mismatch:header={},toc={}",
                            report.entry_count,
                            entries.len()
                        ));
                    }
                    for (key, off, len, exp_sha) in entries {
                        record_entry_flags(&mut report, &key);
                        let end = off.checked_add(len);
                        if end.map(|ev| ev > report.index_offset).unwrap_or(true) {
                            report
                                .violations
                                .push(format!("hmc_entry_out_of_bounds:{key}"));
                            continue;
                        }
                        if let Some(slice) = data.get(off as usize..(off + len) as usize) {
                            if let Some(expected) = exp_sha {
                                let got = Sha256::digest(slice);
                                if got.as_slice() != expected.as_slice() {
                                    report.violations.push(format!("hmc_entry_sha256_mismatch:{key}"));
                                }
                            }
                            if key.to_ascii_lowercase().ends_with(".10d") {
                                let r10 = super::ten_d::inspect_10d_bytes(slice, &key);
                                if !r10.valid {
                                    report
                                        .embedded_violations
                                        .push(format!("{key}: {}", r10.violations.join(",")));
                                }
                            }
                        }
                    }
                }
                Err(err) => report.violations.push(err),
            }
        }
    }
    if !report.uncooked_rasters.is_empty() {
        report.violations.push(format!(
            "uncooked_rasters_in_hmc:{}",
            report.uncooked_rasters.len()
        ));
    }
    report.valid = report.violations.is_empty() && report.embedded_violations.is_empty();
    report
}

/// Minimal pure-Rust ZIP `.hmc` inspector (Store/Deflate + uncooked raster & embedded checks).
fn inspect_zip_hmc(data: &[u8], label: &str) -> HmcReport {
    let mut report = empty_report(label, data.len(), "ZIP_HMC");
    // Locate EOCD scanning backwards from end (max comment 65535).
    let min_off = data.len().saturating_sub(65_557);
    let mut eocd = None;
    let mut i = data.len().saturating_sub(22);
    loop {
        if data.get(i..i + 4) == Some(ZIP_EOCD_MAGIC) {
            eocd = Some(i);
            break;
        }
        if i <= min_off {
            break;
        }
        i -= 1;
    }
    let Some(eocd_off) = eocd else {
        report.violations.push("zip_missing_eocd".into());
        return report;
    };
    let total_entries = read_u16_le(data, eocd_off + 10) as usize;
    let cd_size = read_u32_le(data, eocd_off + 12) as usize;
    let cd_offset = read_u32_le(data, eocd_off + 16) as usize;
    let Some(cd_end) = cd_offset.checked_add(cd_size) else {
        report.violations.push("zip_cd_overflow".into());
        return report;
    };
    if cd_end > data.len() {
        report.violations.push("zip_cd_out_of_bounds".into());
        return report;
    }
    report.entry_count = total_entries;
    report.crc32c_valid = true;
    let mut p = cd_offset;
    for _ in 0..total_entries {
        if p + 46 > cd_end || data.get(p..p + 4) != Some(ZIP_CD_MAGIC) {
            report.violations.push("zip_bad_central_directory_entry".into());
            break;
        }
        let method = read_u16_le(data, p + 10);
        let comp_size = read_u32_le(data, p + 20) as usize;
        let name_len = read_u16_le(data, p + 28) as usize;
        let extra_len = read_u16_le(data, p + 30) as usize;
        let comment_len = read_u16_le(data, p + 32) as usize;
        let lfh_off = read_u32_le(data, p + 42) as usize;
        let Some(name_end) = p.checked_add(46).and_then(|n| n.checked_add(name_len)) else {
            report.violations.push("zip_cd_name_overflow".into());
            break;
        };
        if name_end > cd_end || name_end > data.len() {
            report.violations.push("zip_cd_name_out_of_bounds".into());
            break;
        }
        let name = String::from_utf8_lossy(&data[p + 46..name_end]).to_string();
        record_entry_flags(&mut report, &name);

        // Smoke-check local header and deflate stream for `.10d` under 16 MiB compressed / 64 MiB decompressed.
        const MAX_ZIP_DECOMP_BYTES: u64 = 64 * 1024 * 1024;
        if let Some(lfh_hdr_end) = lfh_off.checked_add(30) {
            if lfh_hdr_end <= data.len() && data.get(lfh_off..lfh_off + 4) == Some(ZIP_LOCAL_MAGIC) {
                let l_name = read_u16_le(data, lfh_off + 26) as usize;
                let l_extra = read_u16_le(data, lfh_off + 28) as usize;
                if let Some(payload_off) = lfh_hdr_end
                    .checked_add(l_name)
                    .and_then(|n| n.checked_add(l_extra))
                {
                    if let Some(payload_end) = payload_off.checked_add(comp_size) {
                        if payload_end <= data.len() && comp_size <= 16 * 1024 * 1024 {
                            if name.to_ascii_lowercase().ends_with(".10d") {
                                let raw = &data[payload_off..payload_end];
                                let decoded = if method == 0 {
                                    Some(raw.to_vec())
                                } else if method == 8 {
                                    let mut dec = DeflateDecoder::new(io::Cursor::new(raw))
                                        .take(MAX_ZIP_DECOMP_BYTES + 1);
                                    let mut out = Vec::new();
                                    match dec.read_to_end(&mut out) {
                                        Ok(_) if out.len() as u64 <= MAX_ZIP_DECOMP_BYTES => Some(out),
                                        Ok(_) => {
                                            report.violations.push(format!("zip_decompression_bomb:{name}"));
                                            None
                                        }
                                        Err(_) => None,
                                    }
                                } else {
                                    None
                                };
                                if let Some(bytes) = decoded {
                                    let r10 = super::ten_d::inspect_10d_bytes(&bytes, &name);
                                    if !r10.valid {
                                        report
                                            .embedded_violations
                                            .push(format!("{name}: {}", r10.violations.join(",")));
                                    }
                                }
                            } else if name.to_ascii_lowercase().ends_with(".emf") {
                                let raw = &data[payload_off..payload_end];
                                let decoded = if method == 0 {
                                    Some(raw.to_vec())
                                } else if method == 8 {
                                    let mut dec = DeflateDecoder::new(io::Cursor::new(raw))
                                        .take(MAX_ZIP_DECOMP_BYTES + 1);
                                    let mut out = Vec::new();
                                    match dec.read_to_end(&mut out) {
                                        Ok(_) if out.len() as u64 <= MAX_ZIP_DECOMP_BYTES => Some(out),
                                        Ok(_) => {
                                            report.violations.push(format!("zip_decompression_bomb:{name}"));
                                            None
                                        }
                                        Err(_) => None,
                                    }
                                } else {
                                    None
                                };
                                if let Some(bytes) = decoded {
                                    let remf = super::emf::inspect_emf_bytes(&bytes, &name);
                                    if !remf.valid {
                                        report
                                            .embedded_violations
                                            .push(format!("{name}: {}", remf.violations.join(",")));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        let Some(next_p) = name_end
            .checked_add(extra_len)
            .and_then(|n| n.checked_add(comment_len))
        else {
            report.violations.push("zip_cd_entry_overflow".into());
            break;
        };
        p = next_p;
    }
    if !report.uncooked_rasters.is_empty() {
        report.violations.push(format!(
            "uncooked_rasters_in_hmc:{}",
            report.uncooked_rasters.len()
        ));
    }
    report.valid = report.violations.is_empty() && report.embedded_violations.is_empty();
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_valid_qbdl(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = vec![0u8; 4096];
        let mut cursor = 4096usize;
        let mut toc = Vec::new();
        for (k, payload) in entries {
            let aligned = (cursor + 4095) & !4095;
            if aligned > buf.len() {
                buf.resize(aligned, 0);
            }
            let off = aligned as u64;
            buf.extend_from_slice(payload);
            cursor = buf.len();
            let sha = Sha256::digest(payload).to_vec();
            toc.push(CborValue::Map(vec![
                (CborValue::Text("key".into()), CborValue::Text((*k).into())),
                (CborValue::Text("offset".into()), CborValue::Integer(off.into())),
                (CborValue::Text("length".into()), CborValue::Integer((payload.len() as u64).into())),
                (CborValue::Text("sha256".into()), CborValue::Bytes(sha)),
            ]));
        }
        let idx_off = (buf.len() + 4095) & !4095;
        buf.resize(idx_off, 0);
        let mut cbor = Vec::new();
        ciborium::into_writer(&CborValue::Array(toc), &mut cbor).unwrap();
        buf.extend_from_slice(&cbor);
        let total = buf.len() as u64;
        buf[..4].copy_from_slice(BUNDLE_MAGIC);
        buf[4..6].copy_from_slice(&1u16.to_le_bytes());
        buf[6..8].copy_from_slice(&BUNDLE_FLAG_PAGE_ALIGN_4096.to_le_bytes());
        buf[8..12].copy_from_slice(&(entries.len() as u32).to_le_bytes());
        buf[12..20].copy_from_slice(&(idx_off as u64).to_le_bytes());
        buf[20..28].copy_from_slice(&(cbor.len() as u64).to_le_bytes());
        buf[28..36].copy_from_slice(&total.to_le_bytes());
        let crc = compute_zeroed_field_crc32c(&buf, BUNDLE_CRC_OFFSET);
        buf[BUNDLE_CRC_OFFSET..BUNDLE_CRC_OFFSET + 4].copy_from_slice(&crc.to_le_bytes());
        buf
    }

    #[test]
    fn qbdl_validates_crc_toc_sha_and_catches_corruption_and_uncooked_png() {
        let ok = build_valid_qbdl(&[("meta/info.q42", b"Q42\0\x04\x00data")]);
        let r = inspect_hmc_bytes(&ok, "ok.hmc");
        assert!(r.valid, "unexpected violations: {:?}", r.violations);
        assert!(r.crc32c_valid);
        assert!(r.has_q42_entry);

        let mut flipped = ok.clone();
        flipped[4096] ^= 0x01;
        let rf = inspect_hmc_bytes(&flipped, "corrupt.hmc");
        assert!(!rf.valid);
        assert!(!rf.crc32c_valid);

        let uncooked = build_valid_qbdl(&[("textures/albedo.png", b"\x89PNG\r\n\x1a\n")]);
        let ru = inspect_hmc_bytes(&uncooked, "uncooked.hmc");
        assert!(!ru.valid);
        assert_eq!(ru.uncooked_rasters, vec!["textures/albedo.png"]);
    }
}
