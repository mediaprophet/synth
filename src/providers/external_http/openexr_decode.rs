// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::studio_story::studio_previs::{
    OPENEXR_MAGIC, OPENEXR_VERSION_SCANLINE, SANCTUARY_POSE_BIT31,
};

const MAX_OPENEXR_PIXELS: usize = 67_108_864;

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
        return Err(
            "Tiled, deep, or multipart OpenEXR is unsupported in scanline quarantine".to_string(),
        );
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
