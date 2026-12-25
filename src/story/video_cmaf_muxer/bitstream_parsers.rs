// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::errors::CmafError;
use super::track_config::CmafMediaSample;

/// Read an AV1 unsigned LEB128 integer (up to 8 bytes per AV1 Bitstream Spec §4.10.5).
fn read_leb128(bytes: &[u8]) -> Result<(u64, usize), CmafError> {
    let mut value = 0u64;
    for (i, &byte) in bytes.iter().take(8).enumerate() {
        value |= u64::from(byte & 0x7F) << (i * 7);
        if (byte & 0x80) == 0 {
            return Ok((value, i + 1));
        }
    }
    Err(CmafError::InvalidBitstream(
        "unterminated or oversized AV1 LEB128 integer".to_string(),
    ))
}

#[derive(Clone, Copy, Debug)]
struct ParsedObu<'a> {
    obu_type: u8,
    raw_obu: &'a [u8],
    payload: &'a [u8],
}

fn parse_av1_obu_stream(bitstream: &[u8]) -> Result<Vec<ParsedObu<'_>>, CmafError> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < bitstream.len() {
        let start = pos;
        let header = bitstream[pos];
        pos += 1;
        if (header & 0x80) != 0 {
            return Err(CmafError::InvalidBitstream(
                "AV1 obu_forbidden_bit must be 0".to_string(),
            ));
        }
        let obu_type = (header >> 3) & 0x0F;
        let has_extension = ((header >> 2) & 1) != 0;
        let has_size_field = ((header >> 1) & 1) != 0;
        if !has_size_field {
            return Err(CmafError::InvalidBitstream(
                "AV1 OBU stream requires obu_has_size_field=1 for ISO-BMFF framing".to_string(),
            ));
        }
        if has_extension {
            if pos >= bitstream.len() {
                return Err(CmafError::InvalidBitstream(
                    "truncated AV1 obu_extension_header".to_string(),
                ));
            }
            pos += 1;
        }
        let (sz, leb_len) = read_leb128(&bitstream[pos..])?;
        pos += leb_len;
        let payload_len = usize::try_from(sz).map_err(|_| {
            CmafError::InvalidBitstream("AV1 OBU size exceeds platform usize".to_string())
        })?;
        let payload_end = pos.checked_add(payload_len).ok_or_else(|| {
            CmafError::InvalidBitstream("AV1 OBU payload offset overflow".to_string())
        })?;
        if payload_end > bitstream.len() {
            return Err(CmafError::InvalidBitstream(format!(
                "truncated AV1 OBU payload at offset {start}: need {payload_len}, have {}",
                bitstream.len() - pos
            )));
        }
        out.push(ParsedObu {
            obu_type,
            raw_obu: &bitstream[start..payload_end],
            payload: &bitstream[pos..payload_end],
        });
        pos = payload_end;
    }
    Ok(out)
}

/// Extract the first `OBU_SEQUENCE_HEADER` (`obu_type == 1`) from an AV1 OBU bitstream for `av1C.configOBUs`.
pub fn extract_av1_sequence_header_obu(bitstream: &[u8]) -> Result<Vec<u8>, CmafError> {
    let obus = parse_av1_obu_stream(bitstream)?;
    obus.into_iter()
        .find(|o| o.obu_type == 1)
        .map(|o| o.raw_obu.to_vec())
        .ok_or_else(|| {
            CmafError::InvalidBitstream(
                "AV1 OBU stream does not contain OBU_SEQUENCE_HEADER (type 1)".to_string(),
            )
        })
}

/// Partition an AV1 low-overhead OBU stream by `OBU_TEMPORAL_DELIMITER` (`type=2`) into CMAF access units.
///
/// Per AV1-ISOBMFF §2.4, Temporal Delimiter OBUs are used to delimit samples and stripped from
/// `mdat` sample payloads; `KEY_FRAME` frames (`obu_type == 3 || 6` with `show_existing_frame == 0`
/// and `frame_type == 0`) are tagged with `is_sync = true`.
pub fn split_av1_temporal_units(
    bitstream: &[u8],
    frame_duration: u32,
) -> Result<Vec<CmafMediaSample>, CmafError> {
    if frame_duration == 0 {
        return Err(CmafError::InvalidConfig(
            "frame_duration must be > 0".to_string(),
        ));
    }
    let obus = parse_av1_obu_stream(bitstream)?;
    let mut samples = Vec::new();
    let mut cur_bytes = Vec::new();
    let mut cur_sync = false;

    for obu in obus {
        if obu.obu_type == 2 {
            if !cur_bytes.is_empty() {
                samples.push(CmafMediaSample {
                    data: std::mem::take(&mut cur_bytes),
                    duration: frame_duration,
                    is_sync: cur_sync,
                    composition_time_offset: 0,
                    flags_override: None,
                });
                cur_sync = false;
            }
            continue;
        }
        if obu.obu_type == 1 {
            cur_sync = true;
        }
        if matches!(obu.obu_type, 3 | 6) && !obu.payload.is_empty() && (obu.payload[0] & 0xE0) == 0x00 {
            cur_sync = true;
        }
        cur_bytes.extend_from_slice(obu.raw_obu);
    }
    if !cur_bytes.is_empty() {
        samples.push(CmafMediaSample {
            data: cur_bytes,
            duration: frame_duration,
            is_sync: cur_sync,
            composition_time_offset: 0,
            flags_override: None,
        });
    }
    if samples.is_empty() {
        return Err(CmafError::InvalidBitstream(
            "no AV1 video temporal units found in OBU stream".to_string(),
        ));
    }
    Ok(samples)
}

/// Split an Annex-B H.264/HEVC byte stream (`0x000001` / `0x00000001` start codes) into raw NAL units.
pub fn split_annexb_nalus(bitstream: &[u8]) -> Result<Vec<Vec<u8>>, CmafError> {
    let mut start_offsets = Vec::new();
    let mut i = 0usize;
    while i + 3 <= bitstream.len() {
        if i + 4 <= bitstream.len() && bitstream[i..i + 4] == [0, 0, 0, 1] {
            start_offsets.push((i, 4usize));
            i += 4;
        } else if bitstream[i..i + 3] == [0, 0, 1] {
            start_offsets.push((i, 3usize));
            i += 3;
        } else {
            i += 1;
        }
    }
    if start_offsets.is_empty() {
        return Err(CmafError::InvalidBitstream(
            "no Annex-B start codes (0x000001 / 0x00000001) found".to_string(),
        ));
    }
    let mut nalus = Vec::with_capacity(start_offsets.len());
    for idx in 0..start_offsets.len() {
        let (sc_off, sc_len) = start_offsets[idx];
        let nal_start = sc_off + sc_len;
        let nal_end = if idx + 1 < start_offsets.len() {
            start_offsets[idx + 1].0
        } else {
            bitstream.len()
        };
        if nal_end > nal_start {
            nalus.push(bitstream[nal_start..nal_end].to_vec());
        }
    }
    if nalus.is_empty() {
        return Err(CmafError::InvalidBitstream(
            "Annex-B stream contained empty NAL units only".to_string(),
        ));
    }
    Ok(nalus)
}

/// Convert an HEVC Annex-B byte stream into `hvcC` `(VPS, SPS, PPS)` arrays plus 4-byte
/// length-prefixed `hvc1` access units per ISO/IEC 14496-15 §8.3.3.
#[allow(clippy::type_complexity)]
pub fn annexb_hevc_to_hvc1_samples(
    bitstream: &[u8],
    frame_duration: u32,
) -> Result<(Vec<Vec<u8>>, Vec<Vec<u8>>, Vec<Vec<u8>>, Vec<CmafMediaSample>), CmafError> {
    if frame_duration == 0 {
        return Err(CmafError::InvalidConfig(
            "frame_duration must be > 0".to_string(),
        ));
    }
    let nalus = split_annexb_nalus(bitstream)?;
    let mut vps = Vec::new();
    let mut sps = Vec::new();
    let mut pps = Vec::new();
    let mut samples = Vec::new();

    let mut cur_payload = Vec::new();
    let mut cur_has_vcl = false;
    let mut cur_sync = false;

    for nal in nalus {
        if nal.len() < 2 {
            return Err(CmafError::InvalidBitstream(
                "HEVC NALU shorter than 2-byte NAL header".to_string(),
            ));
        }
        let nal_type = (nal[0] >> 1) & 0x3F;
        match nal_type {
            32 => {
                if !vps.contains(&nal) {
                    vps.push(nal);
                }
            }
            33 => {
                if !sps.contains(&nal) {
                    sps.push(nal);
                }
            }
            34 => {
                if !pps.contains(&nal) {
                    pps.push(nal);
                }
            }
            35 => {
                if cur_has_vcl {
                    samples.push(CmafMediaSample {
                        data: std::mem::take(&mut cur_payload),
                        duration: frame_duration,
                        is_sync: cur_sync,
                        composition_time_offset: 0,
                        flags_override: None,
                    });
                    cur_has_vcl = false;
                    cur_sync = false;
                }
            }
            0..=31 => {
                let first_slice = nal.len() >= 3 && (nal[2] & 0x80) != 0;
                if first_slice && cur_has_vcl {
                    samples.push(CmafMediaSample {
                        data: std::mem::take(&mut cur_payload),
                        duration: frame_duration,
                        is_sync: cur_sync,
                        composition_time_offset: 0,
                        flags_override: None,
                    });
                    cur_sync = false;
                }
                cur_has_vcl = true;
                if (16..=21).contains(&nal_type) {
                    cur_sync = true;
                }
                let len32 = u32::try_from(nal.len()).map_err(|_| {
                    CmafError::InvalidBitstream("HEVC NALU exceeds u32 length".to_string())
                })?;
                cur_payload.extend_from_slice(&len32.to_be_bytes());
                cur_payload.extend_from_slice(&nal);
            }
            _ => {
                let len32 = u32::try_from(nal.len()).map_err(|_| {
                    CmafError::InvalidBitstream("HEVC NALU exceeds u32 length".to_string())
                })?;
                cur_payload.extend_from_slice(&len32.to_be_bytes());
                cur_payload.extend_from_slice(&nal);
            }
        }
    }

    if cur_has_vcl && !cur_payload.is_empty() {
        samples.push(CmafMediaSample {
            data: cur_payload,
            duration: frame_duration,
            is_sync: cur_sync,
            composition_time_offset: 0,
            flags_override: None,
        });
    }

    if vps.is_empty() || sps.is_empty() || pps.is_empty() {
        return Err(CmafError::InvalidBitstream(
            "HEVC Annex-B stream missing VPS (32), SPS (33), or PPS (34)".to_string(),
        ));
    }
    if samples.is_empty() {
        return Err(CmafError::InvalidBitstream(
            "HEVC Annex-B stream contained zero video pictures".to_string(),
        ));
    }
    Ok((vps, sps, pps, samples))
}
