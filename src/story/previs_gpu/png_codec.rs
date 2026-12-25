// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

pub(super) const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

fn png_crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

pub(super) fn push_png_chunk(
    out: &mut Vec<u8>,
    chunk_type: [u8; 4],
    payload: &[u8],
) -> Result<(), String> {
    let len = u32::try_from(payload.len()).map_err(|_| "PNG chunk overflow".to_string())?;
    out.extend_from_slice(&len.to_be_bytes());
    let crc_start = out.len();
    out.extend_from_slice(&chunk_type);
    out.extend_from_slice(payload);
    let crc = png_crc32(&out[crc_start..]);
    out.extend_from_slice(&crc.to_be_bytes());
    Ok(())
}

fn adler32(bytes: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in bytes {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn png_channels_for_color_type(color_type: u8, bit_depth: u8) -> Result<usize, String> {
    match (color_type, bit_depth) {
        (0, 1 | 2 | 4 | 8 | 16) => Ok(1),
        (2, 8 | 16) => Ok(3),
        (3, 1 | 2 | 4 | 8) => Ok(1),
        (4, 8 | 16) => Ok(2),
        (6, 8 | 16) => Ok(4),
        _ => Err(format!(
            "Unsupported PNG IHDR color_type={color_type}, bit_depth={bit_depth}"
        )),
    }
}

/// Encode an arbitrary rectangular RGBA8 buffer into a standards-compliant binary PNG
/// (`\x89PNG\r\n\x1a\n` + `IHDR` + zlib/DEFLATE `IDAT` with Adler-32 + `IEND`).
pub fn encode_rgba8_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 {
        return Err("PNG dimensions must be non-zero".to_string());
    }
    let row_bytes = (width as usize)
        .checked_mul(4)
        .ok_or_else(|| "PNG row stride overflow".to_string())?;
    let expected = row_bytes
        .checked_mul(height as usize)
        .ok_or_else(|| "PNG pixel buffer overflow".to_string())?;
    if rgba.len() != expected {
        return Err(format!(
            "PNG RGBA buffer mismatch: expected {expected} bytes, got {}",
            rgba.len()
        ));
    }

    let raw_filtered_len = (height as usize) * (row_bytes + 1);
    let block_count = raw_filtered_len.div_ceil(65_535).max(1);
    let zlib_len = 2 + raw_filtered_len + block_count * 5 + 4;
    let mut out = Vec::with_capacity(64 + zlib_len);
    out.extend_from_slice(&PNG_SIGNATURE);

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 6;
    ihdr[10] = 0;
    ihdr[11] = 0;
    ihdr[12] = 0;
    push_png_chunk(&mut out, *b"IHDR", &ihdr)?;

    let mut raw_scanlines = Vec::with_capacity(raw_filtered_len);
    for y in 0..(height as usize) {
        raw_scanlines.push(0u8);
        raw_scanlines.extend_from_slice(&rgba[y * row_bytes..(y + 1) * row_bytes]);
    }

    let adler = adler32(&raw_scanlines);

    let mut zlib_payload = Vec::with_capacity(zlib_len);
    zlib_payload.push(0x78);
    zlib_payload.push(0x01);

    let mut offset = 0usize;
    while offset < raw_scanlines.len() {
        let take = (raw_scanlines.len() - offset).min(65_535);
        let bfinal = u8::from(offset + take == raw_scanlines.len());
        let len16 = take as u16;
        let nlen16 = !len16;
        zlib_payload.push(bfinal);
        zlib_payload.extend_from_slice(&len16.to_le_bytes());
        zlib_payload.extend_from_slice(&nlen16.to_le_bytes());
        zlib_payload.extend_from_slice(&raw_scanlines[offset..offset + take]);
        offset += take;
    }
    zlib_payload.extend_from_slice(&adler.to_be_bytes());
    push_png_chunk(&mut out, *b"IDAT", &zlib_payload)?;
    push_png_chunk(&mut out, *b"IEND", &[])?;

    Ok(out)
}

/// Inspect PNG signature, validate every chunk CRC-32, verify `IHDR` + stored DEFLATE blocks
/// inside concatenated `IDAT` zlib payload + Adler-32 + `IEND`, and return `(width, height, chunk_types)`.
pub fn inspect_png_chunks(png_bytes: &[u8]) -> Result<(u32, u32, Vec<[u8; 4]>), String> {
    if png_bytes.len() < 33 || png_bytes[0..8] != PNG_SIGNATURE {
        return Err("Invalid PNG 8-byte signature".to_string());
    }
    let mut cursor = 8usize;
    let mut chunks = Vec::new();
    let mut width = 0u32;
    let mut height = 0u32;
    let mut ihdr_layout: Option<(u8, usize, u8)> = None;
    let mut idat_bytes = Vec::new();
    let mut seen_iend = false;

    while cursor < png_bytes.len() {
        if cursor + 12 > png_bytes.len() {
            return Err("Truncated PNG chunk header".to_string());
        }
        let len_u32 = u32::from_be_bytes([
            png_bytes[cursor],
            png_bytes[cursor + 1],
            png_bytes[cursor + 2],
            png_bytes[cursor + 3],
        ]);
        if len_u32 > 0x7FFF_FFFF {
            return Err("PNG chunk length exceeds 31-bit specification limit".to_string());
        }
        let len = len_u32 as usize;
        let ctype: [u8; 4] = [
            png_bytes[cursor + 4],
            png_bytes[cursor + 5],
            png_bytes[cursor + 6],
            png_bytes[cursor + 7],
        ];
        let payload_start = cursor + 8;
        let payload_end = payload_start
            .checked_add(len)
            .ok_or_else(|| "PNG chunk length overflow".to_string())?;
        let crc_end = payload_end
            .checked_add(4)
            .ok_or_else(|| "PNG chunk CRC overflow".to_string())?;
        if crc_end > png_bytes.len() {
            return Err("Truncated PNG chunk payload".to_string());
        }
        let expected_crc = u32::from_be_bytes([
            png_bytes[payload_end],
            png_bytes[payload_end + 1],
            png_bytes[payload_end + 2],
            png_bytes[payload_end + 3],
        ]);
        let actual_crc = png_crc32(&png_bytes[cursor + 4..payload_end]);
        if actual_crc != expected_crc {
            return Err(format!(
                "PNG chunk {:?} CRC mismatch: expected {expected_crc:#010x}, got {actual_crc:#010x}",
                core::str::from_utf8(&ctype).unwrap_or("????")
            ));
        }
        let payload = &png_bytes[payload_start..payload_end];
        if ctype == *b"IHDR" {
            if ihdr_layout.is_some() {
                return Err("Duplicate PNG IHDR chunk".to_string());
            }
            if payload.len() != 13 {
                return Err("Malformed IHDR length".to_string());
            }
            width = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
            height = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
            let bit_depth = payload[8];
            let color_type = payload[9];
            let compression = payload[10];
            let filter = payload[11];
            let interlace = payload[12];
            if compression != 0 || filter != 0 || interlace > 1 {
                return Err(format!(
                    "Unsupported PNG IHDR methods: compression={compression}, filter={filter}, interlace={interlace}"
                ));
            }
            let channels = png_channels_for_color_type(color_type, bit_depth)?;
            ihdr_layout = Some((bit_depth, channels, interlace));
        } else if ctype == *b"IDAT" {
            idat_bytes.extend_from_slice(payload);
        } else if ctype == *b"IEND" {
            if len != 0 {
                return Err("Malformed non-empty PNG IEND chunk".to_string());
            }
            seen_iend = true;
            chunks.push(ctype);
            cursor = crc_end;
            break;
        }
        chunks.push(ctype);
        cursor = crc_end;
    }

    if !seen_iend || cursor != png_bytes.len() {
        return Err("PNG missing IEND or has trailing bytes after IEND".to_string());
    }
    let Some((bit_depth, channels, interlace)) = ihdr_layout else {
        return Err("PNG missing IHDR chunk".to_string());
    };
    if width == 0 || height == 0 || chunks.first() != Some(b"IHDR") || chunks.last() != Some(b"IEND")
    {
        return Err("PNG missing canonical IHDR..IEND framing".to_string());
    }
    if idat_bytes.len() < 11 {
        return Err("PNG IDAT zlib stream too short".to_string());
    }
    let cmf = idat_bytes[0];
    let flg = idat_bytes[1];
    if (cmf & 0x0F) != 8 {
        return Err(format!(
            "Unsupported PNG IDAT zlib compression method {}",
            cmf & 0x0F
        ));
    }
    if (cmf >> 4) > 7 {
        return Err("PNG IDAT zlib window size exceeds 32 KiB".to_string());
    }
    if (flg & 0x20) != 0 {
        return Err("PNG IDAT zlib preset dictionary (FDICT) forbidden".to_string());
    }
    let cmf_flg = (u16::from(cmf) << 8) | u16::from(flg);
    if cmf_flg % 31 != 0 {
        return Err("PNG IDAT zlib CMF/FLG FCHECK invalid".to_string());
    }

    let deflate_stream = &idat_bytes[2..idat_bytes.len() - 4];
    let mut pos = 0usize;
    let mut seen_bfinal = false;
    let mut uncompressed = Vec::with_capacity(deflate_stream.len());
    while pos < deflate_stream.len() {
        let hdr = deflate_stream[pos];
        let bfinal = hdr & 0x01;
        let btype = (hdr >> 1) & 0x03;
        if btype != 0 {
            return Err(format!(
                "PNG IDAT DEFLATE block type {btype} unsupported (expected stored block BTYPE=0)"
            ));
        }
        if pos + 5 > deflate_stream.len() {
            return Err("Truncated PNG IDAT stored DEFLATE block header".to_string());
        }
        let len16 = u16::from_le_bytes([deflate_stream[pos + 1], deflate_stream[pos + 2]]);
        let nlen16 = u16::from_le_bytes([deflate_stream[pos + 3], deflate_stream[pos + 4]]);
        if len16 != !nlen16 {
            return Err(format!(
                "PNG IDAT stored DEFLATE LEN/NLEN mismatch: len={len16:#06x}, nlen={nlen16:#06x}"
            ));
        }
        let data_start = pos + 5;
        let data_end = data_start
            .checked_add(len16 as usize)
            .ok_or_else(|| "PNG IDAT stored DEFLATE block overflow".to_string())?;
        if data_end > deflate_stream.len() {
            return Err("Truncated PNG IDAT stored DEFLATE block payload".to_string());
        }
        uncompressed.extend_from_slice(&deflate_stream[data_start..data_end]);
        pos = data_end;
        if bfinal == 1 {
            seen_bfinal = true;
            break;
        }
    }
    if !seen_bfinal {
        return Err("PNG IDAT DEFLATE stream missing final BFINAL=1 block".to_string());
    }
    if pos != deflate_stream.len() {
        return Err("PNG IDAT DEFLATE stream contains trailing bytes after final block".to_string());
    }

    let expected_adler = u32::from_be_bytes([
        idat_bytes[idat_bytes.len() - 4],
        idat_bytes[idat_bytes.len() - 3],
        idat_bytes[idat_bytes.len() - 2],
        idat_bytes[idat_bytes.len() - 1],
    ]);
    let actual_adler = adler32(&uncompressed);
    if actual_adler != expected_adler {
        return Err(format!(
            "PNG IDAT zlib Adler-32 mismatch: expected {expected_adler:#010x}, got {actual_adler:#010x}"
        ));
    }

    if interlace == 0 {
        let bits_per_row = (width as usize)
            .checked_mul(channels)
            .and_then(|v| v.checked_mul(bit_depth as usize))
            .ok_or_else(|| "PNG scanline stride overflow".to_string())?;
        let stride = bits_per_row.div_ceil(8) + 1;
        let expected_raw_len = (height as usize)
            .checked_mul(stride)
            .ok_or_else(|| "PNG uncompressed image size overflow".to_string())?;
        if uncompressed.len() != expected_raw_len {
            return Err(format!(
                "PNG IDAT uncompressed scanline length mismatch: expected {expected_raw_len}, got {}",
                uncompressed.len()
            ));
        }
        for y in 0..(height as usize) {
            let filter_byte = uncompressed[y * stride];
            if filter_byte > 4 {
                return Err(format!(
                    "PNG scanline {y} invalid filter byte {filter_byte} (expected 0..=4)"
                ));
            }
        }
    }

    Ok((width, height, chunks))
}
