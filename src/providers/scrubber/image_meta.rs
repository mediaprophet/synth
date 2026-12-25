// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

pub const PNG_SIGNATURE: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

/// Standard IEEE 802.3 CRC-32 (`0xEDB88320` reflected polynomial), as required by ISO/IEC 15948 PNG.
pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320u32 & mask);
        }
    }
    !crc
}

/// Construct a valid PNG chunk (`length || type || data || IEEE CRC-32`).
pub fn build_png_chunk(chunk_type: [u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + data.len());
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&chunk_type);
    out.extend_from_slice(data);
    let crc = crc32_ieee(&out[4..]);
    out.extend_from_slice(&crc.to_be_bytes());
    out
}

/// Verify PNG signature, `IHDR`/`IDAT`/`IEND` structure, and IEEE CRC-32 on every chunk.
pub fn verify_png_crc_integrity(bytes: &[u8]) -> Result<Vec<[u8; 4]>, String> {
    if bytes.len() < 8 + 12 || bytes[0..8] != PNG_SIGNATURE {
        return Err("Invalid PNG signature".to_string());
    }
    let mut cursor = 8usize;
    let mut chunk_types = Vec::new();
    let mut seen_ihdr = false;
    let mut seen_idat = false;
    let mut seen_iend = false;

    while cursor < bytes.len() {
        if cursor + 12 > bytes.len() {
            return Err("Truncated PNG chunk header".to_string());
        }
        let len = u32::from_be_bytes([
            bytes[cursor],
            bytes[cursor + 1],
            bytes[cursor + 2],
            bytes[cursor + 3],
        ]) as usize;
        if len > 0x7FFF_FFFF {
            return Err("PNG chunk length exceeds 31-bit specification limit".to_string());
        }
        let type_start = cursor + 4;
        let data_start = cursor + 8;
        let data_end = data_start
            .checked_add(len)
            .ok_or_else(|| "PNG chunk length overflow".to_string())?;
        let crc_end = data_end
            .checked_add(4)
            .ok_or_else(|| "PNG CRC offset overflow".to_string())?;
        if crc_end > bytes.len() {
            return Err("Truncated PNG chunk payload or CRC".to_string());
        }
        let chunk_type: [u8; 4] = bytes[type_start..data_start]
            .try_into()
            .map_err(|_| "Invalid PNG chunk type".to_string())?;
        if !chunk_type.iter().all(|b| b.is_ascii_alphabetic()) {
            return Err("Non-alphabetic PNG chunk type".to_string());
        }
        let expected_crc = u32::from_be_bytes([
            bytes[data_end],
            bytes[data_end + 1],
            bytes[data_end + 2],
            bytes[data_end + 3],
        ]);
        let actual_crc = crc32_ieee(&bytes[type_start..data_end]);
        if actual_crc != expected_crc {
            return Err(format!(
                "PNG CRC-32 mismatch on chunk `{}`: expected 0x{expected_crc:08X}, got 0x{actual_crc:08X}",
                String::from_utf8_lossy(&chunk_type)
            ));
        }

        if chunk_types.is_empty() && &chunk_type != b"IHDR" {
            return Err("PNG must begin with IHDR chunk".to_string());
        }
        if &chunk_type == b"IHDR" {
            if len != 13 {
                return Err("PNG IHDR chunk must be 13 bytes".to_string());
            }
            seen_ihdr = true;
        } else if &chunk_type == b"IDAT" {
            seen_idat = true;
        } else if &chunk_type == b"IEND" {
            if len != 0 {
                return Err("PNG IEND chunk must have length 0".to_string());
            }
            seen_iend = true;
            chunk_types.push(chunk_type);
            cursor = crc_end;
            break;
        }
        chunk_types.push(chunk_type);
        cursor = crc_end;
    }

    if !seen_ihdr || !seen_idat || !seen_iend || cursor != bytes.len() {
        return Err("Malformed or truncated PNG chunk stream".to_string());
    }
    Ok(chunk_types)
}

fn strip_png_metadata_chunks(bytes: &[u8]) -> Result<Vec<u8>, String> {
    verify_png_crc_integrity(bytes)?;

    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&PNG_SIGNATURE);

    let mut cursor = 8usize;
    while cursor < bytes.len() {
        let len = u32::from_be_bytes([
            bytes[cursor],
            bytes[cursor + 1],
            bytes[cursor + 2],
            bytes[cursor + 3],
        ]) as usize;
        let chunk_end = cursor + 12 + len;
        let chunk_type = &bytes[cursor + 4..cursor + 8];
        let is_metadata = matches!(chunk_type, b"tEXt" | b"iTXt" | b"zTXt" | b"eXIf");
        if !is_metadata {
            out.extend_from_slice(&bytes[cursor..chunk_end]);
        }
        cursor = chunk_end;
        if chunk_type == b"IEND" {
            break;
        }
    }
    verify_png_crc_integrity(&out)?;
    Ok(out)
}

fn strip_jpeg_metadata_segments(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return Err("Invalid JPEG SOI header".to_string());
    }

    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(&[0xFF, 0xD8]);

    let mut pos = 2usize;
    let mut seen_sos = false;
    let mut seen_eoi = false;

    while pos < bytes.len() {
        if bytes[pos] != 0xFF {
            return Err("Malformed JPEG marker alignment".to_string());
        }
        while pos < bytes.len() && bytes[pos] == 0xFF {
            pos += 1;
        }
        if pos >= bytes.len() {
            return Err("Truncated JPEG marker".to_string());
        }
        let marker = bytes[pos];
        pos += 1;

        if marker == 0xD9 {
            out.extend_from_slice(&[0xFF, 0xD9]);
            seen_eoi = true;
            break;
        }
        if marker == 0x00 {
            return Err("Unexpected stuffed 0xFF00 outside JPEG scan".to_string());
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) || marker == 0xD8 {
            out.extend_from_slice(&[0xFF, marker]);
            continue;
        }

        if pos + 2 > bytes.len() {
            return Err("Truncated JPEG segment length".to_string());
        }
        let seg_len = u16::from_be_bytes([bytes[pos], bytes[pos + 1]]) as usize;
        if seg_len < 2 || pos + seg_len > bytes.len() {
            return Err("Invalid or truncated JPEG segment bounds".to_string());
        }

        if marker == 0xDA {
            // SOS header + entropy-coded pixel scan
            out.extend_from_slice(&[0xFF, 0xDA]);
            out.extend_from_slice(&bytes[pos..pos + seg_len]);
            pos += seg_len;
            seen_sos = true;

            while pos < bytes.len() {
                if bytes[pos] != 0xFF {
                    out.push(bytes[pos]);
                    pos += 1;
                    continue;
                }
                let mut peek = pos + 1;
                while peek < bytes.len() && bytes[peek] == 0xFF {
                    peek += 1;
                }
                if peek >= bytes.len() {
                    return Err("Truncated JPEG entropy-coded scan".to_string());
                }
                let next_m = bytes[peek];
                if next_m == 0x00 || (0xD0..=0xD7).contains(&next_m) {
                    out.extend_from_slice(&bytes[pos..=peek]);
                    pos = peek + 1;
                } else {
                    break;
                }
            }
            continue;
        }

        // Strip APP1 (EXIF/XMP), APP2 (ICC/FPXR/Extended XMP), APP12 (PictureInfo/Ducky),
        // APP13 (Photoshop/IPTC), APP14 (Adobe/vendor metadata), COM
        let strip_segment = matches!(marker, 0xE1 | 0xE2 | 0xEC | 0xED | 0xEE | 0xFE);
        if !strip_segment {
            out.extend_from_slice(&[0xFF, marker]);
            out.extend_from_slice(&bytes[pos..pos + seg_len]);
        }
        pos += seg_len;
    }

    if !seen_sos || !seen_eoi {
        return Err("Malformed JPEG stream missing SOS scan or EOI".to_string());
    }
    Ok(out)
}

/// Strip JPEG `APP1`/`APP2`/`APP12`/`APP13`/`APP14`/`COM` (EXIF/XMP/IPTC/vendor/comment)
/// segments (and any trailing bytes after EOI) plus PNG `tEXt`/`iTXt`/`zTXt`/`eXIf` chunks from
/// outbound conditioning images while preserving pixel data and IEEE CRC-32 integrity. Fails
/// closed on malformed or unsupported bytes.
pub fn strip_image_metadata_chunks(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() >= 8 && bytes[0..8] == PNG_SIGNATURE {
        strip_png_metadata_chunks(bytes)
    } else if bytes.len() >= 4 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        strip_jpeg_metadata_segments(bytes)
    } else {
        Err("Unsupported or malformed conditioning image (expected PNG or JPEG)".to_string())
    }
}
