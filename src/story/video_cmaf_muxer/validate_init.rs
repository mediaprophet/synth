// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::codec_av1::Av1CodecConfig;
use super::codec_hevc::{CmafVideoCodec, HevcCodecConfig};
use super::color_metadata::{ContentLightLevelInfo, MasteringDisplayColorVolume, NclxColorInfo};
use super::errors::CmafError;
use super::isobmff_parser::{
    find_child_req, find_top_box, fourcc_to_string, parse_brand_box, parse_isobmff_boxes,
    CmafInitInfo, IsoBmffBox,
};
use super::CMAF_BRAND_CMFC;

fn unpack_iso639_2t(packed: u16) -> [u8; 3] {
    let c0 = (((packed >> 10) & 0x1F) as u8).saturating_add(0x60);
    let c1 = (((packed >> 5) & 0x1F) as u8).saturating_add(0x60);
    let c2 = ((packed & 0x1F) as u8).saturating_add(0x60);
    [c0, c1, c2]
}

fn count_boxes(boxes: &[IsoBmffBox]) -> usize {
    boxes.iter().map(|b| 1 + count_boxes(&b.children)).sum()
}

fn parse_colr_box(box_node: &IsoBmffBox, bytes: &[u8]) -> Result<NclxColorInfo, CmafError> {
    let p = box_node.payload(bytes)?;
    if p.len() < 4 || &p[0..4] != b"nclx" {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "colr".to_string(),
            detail: "CMAF colr box must carry `nclx` colour_type".to_string(),
        });
    }
    if p.len() != 11 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "colr".to_string(),
            detail: format!("colr `nclx` must be 11 bytes, got {}", p.len()),
        });
    }
    Ok(NclxColorInfo {
        colour_primaries: u16::from_be_bytes([p[4], p[5]]),
        transfer_characteristics: u16::from_be_bytes([p[6], p[7]]),
        matrix_coefficients: u16::from_be_bytes([p[8], p[9]]),
        full_range: (p[10] & 0x80) != 0,
    })
}

fn parse_mdcv_box(
    box_node: &IsoBmffBox,
    bytes: &[u8],
) -> Result<MasteringDisplayColorVolume, CmafError> {
    let p = box_node.payload(bytes)?;
    if p.len() != 24 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "mdcv".to_string(),
            detail: format!("mdcv payload must be 24 bytes, got {}", p.len()),
        });
    }
    let mdcv = MasteringDisplayColorVolume {
        green_x: u16::from_be_bytes([p[0], p[1]]),
        green_y: u16::from_be_bytes([p[2], p[3]]),
        blue_x: u16::from_be_bytes([p[4], p[5]]),
        blue_y: u16::from_be_bytes([p[6], p[7]]),
        red_x: u16::from_be_bytes([p[8], p[9]]),
        red_y: u16::from_be_bytes([p[10], p[11]]),
        white_x: u16::from_be_bytes([p[12], p[13]]),
        white_y: u16::from_be_bytes([p[14], p[15]]),
        max_luminance_10000ths: u32::from_be_bytes([p[16], p[17], p[18], p[19]]),
        min_luminance_10000ths: u32::from_be_bytes([p[20], p[21], p[22], p[23]]),
    };
    mdcv.validate()?;
    Ok(mdcv)
}

fn parse_clli_box(box_node: &IsoBmffBox, bytes: &[u8]) -> Result<ContentLightLevelInfo, CmafError> {
    let p = box_node.payload(bytes)?;
    if p.len() != 4 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "clli".to_string(),
            detail: format!("clli payload must be 4 bytes, got {}", p.len()),
        });
    }
    let clli = ContentLightLevelInfo {
        max_content_light_level: u16::from_be_bytes([p[0], p[1]]),
        max_pic_average_light_level: u16::from_be_bytes([p[2], p[3]]),
    };
    clli.validate()?;
    Ok(clli)
}

/// Validate a CMAF initialization segment (`init.mp4`) and extract parsed metadata.
pub fn validate_cmaf_init_segment(init_bytes: &[u8]) -> Result<CmafInitInfo, CmafError> {
    let boxes = parse_isobmff_boxes(init_bytes)?;
    let ftyp = find_top_box(&boxes, b"ftyp", "root")?;
    let (major_brand, minor_version, compatible_brands) = parse_brand_box(ftyp, init_bytes)?;
    if major_brand != CMAF_BRAND_CMFC && !compatible_brands.contains(&CMAF_BRAND_CMFC) {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "ftyp".to_string(),
            detail: "init segment must advertise `cmfc` CMAF brand".to_string(),
        });
    }

    let moov = find_top_box(&boxes, b"moov", "root")?;
    let mvhd = find_child_req(moov, b"mvhd")?;
    let mvhd_p = mvhd.payload(init_bytes)?;
    if mvhd_p.len() < 4 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "mvhd".to_string(),
            detail: "truncated FullBox header".to_string(),
        });
    }
    let mvhd_version = mvhd_p[0];
    let mvhd_timescale = match mvhd_version {
        0 => {
            if mvhd_p.len() < 100 {
                return Err(CmafError::MalformedBoxPayload {
                    fourcc: "mvhd".to_string(),
                    detail: "mvhd v0 truncated".to_string(),
                });
            }
            u32::from_be_bytes([mvhd_p[12], mvhd_p[13], mvhd_p[14], mvhd_p[15]])
        }
        1 => {
            if mvhd_p.len() < 112 {
                return Err(CmafError::MalformedBoxPayload {
                    fourcc: "mvhd".to_string(),
                    detail: "mvhd v1 truncated".to_string(),
                });
            }
            u32::from_be_bytes([mvhd_p[20], mvhd_p[21], mvhd_p[22], mvhd_p[23]])
        }
        v => {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "mvhd".to_string(),
                detail: format!("unsupported mvhd version {v}"),
            });
        }
    };
    if mvhd_timescale == 0 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "mvhd".to_string(),
            detail: "timescale must be > 0".to_string(),
        });
    }

    let trak = find_child_req(moov, b"trak")?;
    let tkhd = find_child_req(trak, b"tkhd")?;
    let tkhd_p = tkhd.payload(init_bytes)?;
    if tkhd_p.len() < 4 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "tkhd".to_string(),
            detail: "truncated tkhd".to_string(),
        });
    }
    let tkhd_version = tkhd_p[0];
    let (track_id, tkhd_width_fp, tkhd_height_fp) = match tkhd_version {
        0 => {
            if tkhd_p.len() < 84 {
                return Err(CmafError::MalformedBoxPayload {
                    fourcc: "tkhd".to_string(),
                    detail: "tkhd v0 truncated".to_string(),
                });
            }
            (
                u32::from_be_bytes([tkhd_p[12], tkhd_p[13], tkhd_p[14], tkhd_p[15]]),
                u32::from_be_bytes([tkhd_p[76], tkhd_p[77], tkhd_p[78], tkhd_p[79]]),
                u32::from_be_bytes([tkhd_p[80], tkhd_p[81], tkhd_p[82], tkhd_p[83]]),
            )
        }
        1 => {
            if tkhd_p.len() < 96 {
                return Err(CmafError::MalformedBoxPayload {
                    fourcc: "tkhd".to_string(),
                    detail: "tkhd v1 truncated".to_string(),
                });
            }
            (
                u32::from_be_bytes([tkhd_p[20], tkhd_p[21], tkhd_p[22], tkhd_p[23]]),
                u32::from_be_bytes([tkhd_p[88], tkhd_p[89], tkhd_p[90], tkhd_p[91]]),
                u32::from_be_bytes([tkhd_p[92], tkhd_p[93], tkhd_p[94], tkhd_p[95]]),
            )
        }
        v => {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "tkhd".to_string(),
                detail: format!("unsupported tkhd version {v}"),
            });
        }
    };
    let tkhd_w = (tkhd_width_fp >> 16) as u16;
    let tkhd_h = (tkhd_height_fp >> 16) as u16;
    if track_id == 0 || tkhd_w == 0 || tkhd_h == 0 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "tkhd".to_string(),
            detail: format!("invalid track_id={track_id} or dimensions {tkhd_w}x{tkhd_h}"),
        });
    }

    let mdia = find_child_req(trak, b"mdia")?;
    let mdhd = find_child_req(mdia, b"mdhd")?;
    let mdhd_p = mdhd.payload(init_bytes)?;
    if mdhd_p.len() < 4 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "mdhd".to_string(),
            detail: "truncated mdhd".to_string(),
        });
    }
    let mdhd_version = mdhd_p[0];
    let (mdhd_timescale, lang_u16) = match mdhd_version {
        0 => {
            if mdhd_p.len() < 24 {
                return Err(CmafError::MalformedBoxPayload {
                    fourcc: "mdhd".to_string(),
                    detail: "mdhd v0 truncated".to_string(),
                });
            }
            (
                u32::from_be_bytes([mdhd_p[12], mdhd_p[13], mdhd_p[14], mdhd_p[15]]),
                u16::from_be_bytes([mdhd_p[20], mdhd_p[21]]),
            )
        }
        1 => {
            if mdhd_p.len() < 36 {
                return Err(CmafError::MalformedBoxPayload {
                    fourcc: "mdhd".to_string(),
                    detail: "mdhd v1 truncated".to_string(),
                });
            }
            (
                u32::from_be_bytes([mdhd_p[20], mdhd_p[21], mdhd_p[22], mdhd_p[23]]),
                u16::from_be_bytes([mdhd_p[32], mdhd_p[33]]),
            )
        }
        v => {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "mdhd".to_string(),
                detail: format!("unsupported mdhd version {v}"),
            });
        }
    };
    if mdhd_timescale == 0 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "mdhd".to_string(),
            detail: "mdhd timescale must be > 0".to_string(),
        });
    }

    let hdlr = find_child_req(mdia, b"hdlr")?;
    let hdlr_p = hdlr.payload(init_bytes)?;
    if hdlr_p.len() < 24 || &hdlr_p[8..12] != b"vide" {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "hdlr".to_string(),
            detail: "expected `vide` handler_type".to_string(),
        });
    }

    let minf = find_child_req(mdia, b"minf")?;
    let vmhd = find_child_req(minf, b"vmhd")?;
    if vmhd.version_flags.map(|(_, f)| f & 1).unwrap_or(0) != 1 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "vmhd".to_string(),
            detail: "vmhd flags must have bit 0 (0x000001) set".to_string(),
        });
    }
    let dinf = find_child_req(minf, b"dinf")?;
    let dref = find_child_req(dinf, b"dref")?;
    let url_box = find_child_req(dref, b"url ")?;
    if url_box.version_flags.map(|(_, f)| f & 1).unwrap_or(0) != 1 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "url ".to_string(),
            detail: "dref url box must have self-contained flag 0x000001 set".to_string(),
        });
    }

    let stbl = find_child_req(minf, b"stbl")?;
    let _ = find_child_req(stbl, b"stts")?;
    let _ = find_child_req(stbl, b"stsc")?;
    let _ = find_child_req(stbl, b"stsz")?;
    let _ = find_child_req(stbl, b"stco")?;

    let stsd = find_child_req(stbl, b"stsd")?;
    let sample_entry = stsd.children.first().ok_or_else(|| CmafError::MissingRequiredBox {
        context: "stsd".to_string(),
        fourcc: "av01/hvc1".to_string(),
    })?;
    let se_p = sample_entry.payload(init_bytes)?;
    if se_p.len() < 78 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: sample_entry.fourcc_str(),
            detail: "VisualSampleEntry shorter than 78 bytes".to_string(),
        });
    }
    let se_w = u16::from_be_bytes([se_p[24], se_p[25]]);
    let se_h = u16::from_be_bytes([se_p[26], se_p[27]]);
    if se_w != tkhd_w || se_h != tkhd_h {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: sample_entry.fourcc_str(),
            detail: format!("VisualSampleEntry {se_w}x{se_h} disagrees with tkhd {tkhd_w}x{tkhd_h}"),
        });
    }

    let codec = match &sample_entry.fourcc {
        b"av01" => {
            let av1c = find_child_req(sample_entry, b"av1C")?;
            CmafVideoCodec::Av1(Av1CodecConfig::from_av1c_payload(av1c.payload(init_bytes)?)?)
        }
        b"hvc1" => {
            let hvcc = find_child_req(sample_entry, b"hvcC")?;
            CmafVideoCodec::Hevc(HevcCodecConfig::from_hvcc_payload(
                hvcc.payload(init_bytes)?,
            )?)
        }
        other => {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: fourcc_to_string(*other),
                detail: "expected `av01` or `hvc1` CMAF VisualSampleEntry".to_string(),
            });
        }
    };

    let colr = find_child_req(sample_entry, b"colr")?;
    let color = parse_colr_box(colr, init_bytes)?;
    let mdcv = sample_entry
        .find_child(b"mdcv")
        .map(|b| parse_mdcv_box(b, init_bytes))
        .transpose()?;
    let clli = sample_entry
        .find_child(b"clli")
        .map(|b| parse_clli_box(b, init_bytes))
        .transpose()?;

    if color.is_hdr10_pq() && (mdcv.is_none() || clli.is_none()) {
        return Err(CmafError::MissingRequiredBox {
            context: sample_entry.fourcc_str(),
            fourcc: if mdcv.is_none() { "mdcv" } else { "clli" }.to_string(),
        });
    }

    let mvex = find_child_req(moov, b"mvex")?;
    let trex = find_child_req(mvex, b"trex")?;
    let trex_p = trex.payload(init_bytes)?;
    if trex_p.len() < 24 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "trex".to_string(),
            detail: "trex payload shorter than 24 bytes".to_string(),
        });
    }
    let trex_track_id = u32::from_be_bytes([trex_p[4], trex_p[5], trex_p[6], trex_p[7]]);
    let trex_default_sample_duration =
        u32::from_be_bytes([trex_p[12], trex_p[13], trex_p[14], trex_p[15]]);
    if trex_track_id != track_id {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: "trex".to_string(),
            detail: format!("trex.track_id={trex_track_id} != tkhd.track_id={track_id}"),
        });
    }

    Ok(CmafInitInfo {
        major_brand,
        minor_version,
        compatible_brands,
        mvhd_version,
        mvhd_timescale,
        tkhd_version,
        track_id,
        width: se_w,
        height: se_h,
        mdhd_version,
        mdhd_timescale,
        language: unpack_iso639_2t(lang_u16),
        codec,
        color,
        mdcv,
        clli,
        trex_track_id,
        trex_default_sample_duration,
        box_count: count_boxes(&boxes),
    })
}
