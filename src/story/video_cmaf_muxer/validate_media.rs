// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::errors::CmafError;
use super::isobmff_parser::{
    find_child_req, find_top_box, parse_brand_box, parse_isobmff_boxes, CmafSegmentInfo,
    CmafValidationReport, ParsedTrunSample,
};
use super::validate_init::validate_cmaf_init_segment;
use super::{
    CMAF_BRAND_CMFC, CMAF_BRAND_MSDH, TFHD_FLAG_DEFAULT_BASE_IS_MOOF,
    TRUN_FLAG_DATA_OFFSET_PRESENT, TRUN_FLAG_FIRST_SAMPLE_FLAGS_PRESENT,
    TRUN_FLAG_SAMPLE_CTS_OFFSET_PRESENT, TRUN_FLAG_SAMPLE_DURATION_PRESENT,
    TRUN_FLAG_SAMPLE_FLAGS_PRESENT, TRUN_FLAG_SAMPLE_SIZE_PRESENT,
};

/// Validate a CMAF media segment (`seg_NNNN.m4s`), checking `styp`, `moof`, `mfhd`, `traf`,
/// `tfhd`, `tfdt`, `trun.data_offset`, and exact byte coverage inside `mdat`.
pub fn validate_cmaf_media_segment(
    seg_bytes: &[u8],
    expected_track_id: Option<u32>,
) -> Result<CmafSegmentInfo, CmafError> {
    let boxes = parse_isobmff_boxes(seg_bytes)?;
    let styp = find_top_box(&boxes, b"styp", "root")?;
    let (major_brand, _, compatible_brands) = parse_brand_box(styp, seg_bytes)?;
    if major_brand != CMAF_BRAND_MSDH && !compatible_brands.contains(&CMAF_BRAND_CMFC) {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "styp".to_string(),
            detail: "media segment styp missing `msdh` / `cmfc` CMAF brand".to_string(),
        });
    }

    let moof = find_top_box(&boxes, b"moof", "root")?;
    let mdat = find_top_box(&boxes, b"mdat", "root")?;
    if mdat.offset <= moof.offset {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "mdat".to_string(),
            detail: "mdat must follow moof in CMAF media segment".to_string(),
        });
    }

    let mfhd = find_child_req(moof, b"mfhd")?;
    let mfhd_p = mfhd.payload(seg_bytes)?;
    if mfhd_p.len() < 8 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "mfhd".to_string(),
            detail: "mfhd payload < 8 bytes".to_string(),
        });
    }
    let sequence_number = u32::from_be_bytes([mfhd_p[4], mfhd_p[5], mfhd_p[6], mfhd_p[7]]);
    if sequence_number == 0 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "mfhd".to_string(),
            detail: "sequence_number must be >= 1".to_string(),
        });
    }

    let traf = find_child_req(moof, b"traf")?;
    let tfhd = find_child_req(traf, b"tfhd")?;
    let tfhd_p = tfhd.payload(seg_bytes)?;
    if tfhd_p.len() < 8 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "tfhd".to_string(),
            detail: "tfhd payload < 8 bytes".to_string(),
        });
    }
    let tfhd_flags = tfhd.version_flags.map(|(_, f)| f).unwrap_or(0);
    if (tfhd_flags & TFHD_FLAG_DEFAULT_BASE_IS_MOOF) == 0 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "tfhd".to_string(),
            detail: "CMAF requires tfhd flag default-base-is-moof (0x020000)".to_string(),
        });
    }
    let track_id = u32::from_be_bytes([tfhd_p[4], tfhd_p[5], tfhd_p[6], tfhd_p[7]]);
    if let Some(exp) = expected_track_id {
        if track_id != exp {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "tfhd".to_string(),
                detail: format!("tfhd.track_id={track_id} != expected track_id={exp}"),
            });
        }
    }

    let tfdt = find_child_req(traf, b"tfdt")?;
    let tfdt_p = tfdt.payload(seg_bytes)?;
    if tfdt_p.len() < 4 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "tfdt".to_string(),
            detail: "truncated tfdt".to_string(),
        });
    }
    let tfdt_version = tfdt_p[0];
    let base_media_decode_time = match tfdt_version {
        0 => {
            if tfdt_p.len() < 8 {
                return Err(CmafError::MalformedBoxPayload {
                    fourcc: "tfdt".to_string(),
                    detail: "tfdt v0 truncated".to_string(),
                });
            }
            u64::from(u32::from_be_bytes([tfdt_p[4], tfdt_p[5], tfdt_p[6], tfdt_p[7]]))
        }
        1 => {
            if tfdt_p.len() < 12 {
                return Err(CmafError::MalformedBoxPayload {
                    fourcc: "tfdt".to_string(),
                    detail: "tfdt v1 truncated".to_string(),
                });
            }
            u64::from_be_bytes([
                tfdt_p[4], tfdt_p[5], tfdt_p[6], tfdt_p[7], tfdt_p[8], tfdt_p[9], tfdt_p[10],
                tfdt_p[11],
            ])
        }
        v => {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "tfdt".to_string(),
                detail: format!("unsupported tfdt version {v}"),
            });
        }
    };

    let trun = find_child_req(traf, b"trun")?;
    let trun_p = trun.payload(seg_bytes)?;
    if trun_p.len() < 8 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "trun".to_string(),
            detail: "trun payload < 8 bytes".to_string(),
        });
    }
    let trun_ver = trun_p[0];
    let trun_flags = u32::from_be_bytes([0, trun_p[1], trun_p[2], trun_p[3]]);
    let sample_count = u32::from_be_bytes([trun_p[4], trun_p[5], trun_p[6], trun_p[7]]) as usize;
    if sample_count == 0 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "trun".to_string(),
            detail: "trun sample_count must be > 0".to_string(),
        });
    }
    if (trun_flags & TRUN_FLAG_DATA_OFFSET_PRESENT) == 0 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "trun".to_string(),
            detail: "CMAF requires trun data-offset-present (0x000001)".to_string(),
        });
    }

    let mut cur = 8usize;
    if cur + 4 > trun_p.len() {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "trun".to_string(),
            detail: "truncated trun data_offset".to_string(),
        });
    }
    let trun_data_offset =
        i32::from_be_bytes([trun_p[cur], trun_p[cur + 1], trun_p[cur + 2], trun_p[cur + 3]]);
    cur += 4;
    if (trun_flags & TRUN_FLAG_FIRST_SAMPLE_FLAGS_PRESENT) != 0 {
        if cur + 4 > trun_p.len() {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "trun".to_string(),
                detail: "truncated trun first_sample_flags".to_string(),
            });
        }
        cur += 4;
    }

    let has_dur = (trun_flags & TRUN_FLAG_SAMPLE_DURATION_PRESENT) != 0;
    let has_size = (trun_flags & TRUN_FLAG_SAMPLE_SIZE_PRESENT) != 0;
    let has_flags = (trun_flags & TRUN_FLAG_SAMPLE_FLAGS_PRESENT) != 0;
    let has_cts = (trun_flags & TRUN_FLAG_SAMPLE_CTS_OFFSET_PRESENT) != 0;

    let mut samples = Vec::with_capacity(sample_count);
    let mut total_sample_bytes = 0u64;
    for _ in 0..sample_count {
        let duration = if has_dur {
            if cur + 4 > trun_p.len() {
                return Err(CmafError::MalformedBoxPayload {
                    fourcc: "trun".to_string(),
                    detail: "truncated trun sample_duration".to_string(),
                });
            }
            let v =
                u32::from_be_bytes([trun_p[cur], trun_p[cur + 1], trun_p[cur + 2], trun_p[cur + 3]]);
            cur += 4;
            Some(v)
        } else {
            None
        };
        let size = if has_size {
            if cur + 4 > trun_p.len() {
                return Err(CmafError::MalformedBoxPayload {
                    fourcc: "trun".to_string(),
                    detail: "truncated trun sample_size".to_string(),
                });
            }
            let v =
                u32::from_be_bytes([trun_p[cur], trun_p[cur + 1], trun_p[cur + 2], trun_p[cur + 3]]);
            cur += 4;
            total_sample_bytes = total_sample_bytes.saturating_add(u64::from(v));
            Some(v)
        } else {
            None
        };
        let sflags = if has_flags {
            if cur + 4 > trun_p.len() {
                return Err(CmafError::MalformedBoxPayload {
                    fourcc: "trun".to_string(),
                    detail: "truncated trun sample_flags".to_string(),
                });
            }
            let v =
                u32::from_be_bytes([trun_p[cur], trun_p[cur + 1], trun_p[cur + 2], trun_p[cur + 3]]);
            cur += 4;
            Some(v)
        } else {
            None
        };
        let cts = if has_cts {
            if cur + 4 > trun_p.len() {
                return Err(CmafError::MalformedBoxPayload {
                    fourcc: "trun".to_string(),
                    detail: "truncated trun sample_composition_time_offset".to_string(),
                });
            }
            let raw = [trun_p[cur], trun_p[cur + 1], trun_p[cur + 2], trun_p[cur + 3]];
            cur += 4;
            if trun_ver == 0 {
                Some(i32::try_from(u32::from_be_bytes(raw)).unwrap_or(i32::MAX))
            } else {
                Some(i32::from_be_bytes(raw))
            }
        } else {
            None
        };
        samples.push(ParsedTrunSample {
            duration,
            size,
            flags: sflags,
            composition_time_offset: cts,
        });
    }
    if cur != trun_p.len() {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "trun".to_string(),
            detail: format!("trailing {} bytes inside trun", trun_p.len() - cur),
        });
    }

    let resolved_data_pos = i128::from(moof.offset) + i128::from(trun_data_offset);
    let mdat_start = i128::from(mdat.payload_offset);
    let mdat_end = mdat_start + i128::from(mdat.payload_len);
    if resolved_data_pos != mdat_start
        || resolved_data_pos + i128::from(total_sample_bytes) > mdat_end
    {
        return Err(CmafError::InvalidTrunDataOffset {
            moof_offset: moof.offset,
            data_offset: trun_data_offset,
            mdat_payload_offset: mdat.payload_offset,
            mdat_payload_len: mdat.payload_len,
        });
    }
    if has_size && total_sample_bytes != mdat.payload_len {
        return Err(CmafError::MdatSampleMismatch {
            expected_bytes: total_sample_bytes,
            actual_bytes: mdat.payload_len,
        });
    }

    Ok(CmafSegmentInfo {
        major_brand,
        compatible_brands,
        sequence_number,
        track_id,
        tfdt_version,
        base_media_decode_time,
        moof_offset: moof.offset,
        trun_data_offset,
        mdat_payload_offset: mdat.payload_offset,
        mdat_payload_len: mdat.payload_len,
        total_sample_bytes,
        samples,
    })
}

/// Validate a paired CMAF `init.mp4` and `seg_NNNN.m4s` together, verifying matching `track_id`,
/// full ISO-BMFF container integrity, `colr`/`mdcv`/`clli` metadata, and `trun -> mdat` alignment.
pub fn validate_cmaf_init_and_media_segment(
    init_bytes: &[u8],
    seg_bytes: &[u8],
) -> Result<CmafValidationReport, CmafError> {
    let init = validate_cmaf_init_segment(init_bytes)?;
    let segment = validate_cmaf_media_segment(seg_bytes, Some(init.track_id))?;
    Ok(CmafValidationReport { init, segment })
}
