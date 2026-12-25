// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::deflate_zlib::{crc32_ieee, inflate_deflate_raw};
use super::MAX_ZIP_ENTRY_UNCOMPRESSED_BYTES;

#[derive(Clone, Debug)]
pub(super) struct ZipCdEntry {
    pub(super) name: String,
    pub(super) method: u16,
    pub(super) crc32: u32,
    pub(super) compressed_size: usize,
    pub(super) uncompressed_size: usize,
    pub(super) local_header_offset: usize,
}

fn read_u16_le(b: &[u8], off: usize) -> Result<u16, String> {
    let slice = b
        .get(off..off + 2)
        .ok_or_else(|| "ZIP truncated u16 field".to_string())?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(b: &[u8], off: usize) -> Result<u32, String> {
    let slice = b
        .get(off..off + 4)
        .ok_or_else(|| "ZIP truncated u32 field".to_string())?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

pub(super) fn parse_zip_central_directory(bytes: &[u8]) -> Result<Vec<ZipCdEntry>, String> {
    if bytes.len() < 22 {
        return Err("input too short to be a valid ZIP archive".to_string());
    }
    let min_eocd = bytes.len().saturating_sub(22 + 65_535);
    let mut eocd_pos = None;
    let mut pos = bytes.len() - 22;
    loop {
        if bytes[pos..pos + 4] == [0x50, 0x4B, 0x05, 0x06] {
            let comment_len = usize::from(read_u16_le(bytes, pos + 20)?);
            if pos + 22 + comment_len == bytes.len() {
                eocd_pos = Some(pos);
                break;
            }
        }
        if pos == min_eocd {
            break;
        }
        pos -= 1;
    }
    let eocd =
        eocd_pos.ok_or_else(|| "missing ZIP End-of-Central-Directory (PK\\x05\\x06)".to_string())?;
    let total_entries = usize::from(read_u16_le(bytes, eocd + 10)?);
    let cd_size = read_u32_le(bytes, eocd + 12)? as usize;
    let cd_offset = read_u32_le(bytes, eocd + 16)? as usize;
    let cd_end = cd_offset
        .checked_add(cd_size)
        .filter(|&end| end <= eocd)
        .ok_or_else(|| "ZIP central directory bounds invalid".to_string())?;

    let mut entries = Vec::with_capacity(total_entries.min(4096));
    let mut cursor = cd_offset;
    for _ in 0..total_entries {
        if cursor + 46 > cd_end || bytes[cursor..cursor + 4] != [0x50, 0x4B, 0x01, 0x02] {
            return Err("ZIP central directory header corrupted (missing PK\\x01\\x02)".to_string());
        }
        let method = read_u16_le(bytes, cursor + 10)?;
        let crc32 = read_u32_le(bytes, cursor + 16)?;
        let compressed_size = read_u32_le(bytes, cursor + 20)? as usize;
        let uncompressed_size = read_u32_le(bytes, cursor + 24)? as usize;
        let name_len = usize::from(read_u16_le(bytes, cursor + 28)?);
        let extra_len = usize::from(read_u16_le(bytes, cursor + 30)?);
        let comment_len = usize::from(read_u16_le(bytes, cursor + 32)?);
        let local_header_offset = read_u32_le(bytes, cursor + 42)? as usize;

        let name_start = cursor + 46;
        let name_end = name_start + name_len;
        let next_cursor = name_end + extra_len + comment_len;
        if next_cursor > cd_end {
            return Err("ZIP central directory entry truncated".to_string());
        }
        let name = std::str::from_utf8(&bytes[name_start..name_end])
            .map_err(|_| "ZIP entry filename is not valid UTF-8".to_string())?
            .to_string();
        entries.push(ZipCdEntry {
            name,
            method,
            crc32,
            compressed_size,
            uncompressed_size,
            local_header_offset,
        });
        cursor = next_cursor;
    }
    Ok(entries)
}

pub(super) fn extract_zip_entry(
    bytes: &[u8],
    entry: &ZipCdEntry,
    remaining_budget: &mut usize,
) -> Result<Vec<u8>, String> {
    if entry.uncompressed_size > MAX_ZIP_ENTRY_UNCOMPRESSED_BYTES
        || entry.uncompressed_size > *remaining_budget
    {
        return Err(format!(
            "ZIP entry `{}` exceeds decompression safety limit",
            entry.name
        ));
    }
    let lh = entry.local_header_offset;
    if lh + 30 > bytes.len() || bytes[lh..lh + 4] != [0x50, 0x4B, 0x03, 0x04] {
        return Err(format!(
            "ZIP entry `{}` missing valid local file header",
            entry.name
        ));
    }
    let local_name_len = usize::from(read_u16_le(bytes, lh + 26)?);
    let local_extra_len = usize::from(read_u16_le(bytes, lh + 28)?);
    let data_start = lh + 30 + local_name_len + local_extra_len;
    let data_end = data_start
        .checked_add(entry.compressed_size)
        .filter(|&end| end <= bytes.len())
        .ok_or_else(|| format!("ZIP entry `{}` data range out of bounds", entry.name))?;
    let payload = &bytes[data_start..data_end];

    let max_entry = MAX_ZIP_ENTRY_UNCOMPRESSED_BYTES.min(*remaining_budget);
    let decoded = match entry.method {
        0 => payload.to_vec(),
        8 => inflate_deflate_raw(payload, max_entry)?,
        other => {
            return Err(format!(
                "ZIP entry `{}` uses unsupported compression method {other} (expected 0=Store or 8=Deflate)",
                entry.name
            ));
        }
    };
    if entry.uncompressed_size != 0 && decoded.len() != entry.uncompressed_size {
        return Err(format!(
            "ZIP entry `{}` uncompressed length mismatch: expected {}, got {}",
            entry.name,
            entry.uncompressed_size,
            decoded.len()
        ));
    }
    let got_crc = crc32_ieee(&decoded);
    if got_crc != entry.crc32 {
        return Err(format!(
            "ZIP entry `{}` CRC-32 mismatch: expected {:#010x}, got {:#010x}",
            entry.name, entry.crc32, got_crc
        ));
    }
    *remaining_budget = remaining_budget.saturating_sub(decoded.len());
    Ok(decoded)
}
