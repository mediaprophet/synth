// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

use super::codec_hevc::CmafVideoCodec;
use super::color_metadata::{ContentLightLevelInfo, MasteringDisplayColorVolume, NclxColorInfo};
use super::errors::CmafError;

const MAX_ISOBMFF_BOX_DEPTH: usize = 32;

/// Parsed node in an ISO-BMFF container hierarchy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IsoBmffBox {
    pub fourcc: [u8; 4],
    pub offset: u64,
    pub header_size: u64,
    pub size: u64,
    pub payload_offset: u64,
    pub payload_len: u64,
    pub version_flags: Option<(u8, u32)>,
    pub children: Vec<IsoBmffBox>,
}

impl IsoBmffBox {
    pub fn fourcc_str(&self) -> String {
        fourcc_to_string(self.fourcc)
    }

    pub fn payload<'a>(&self, buf: &'a [u8]) -> Result<&'a [u8], CmafError> {
        let start = usize::try_from(self.payload_offset).map_err(|_| CmafError::TruncatedBox {
            offset: self.offset,
            needed: self.payload_len,
            available: 0,
        })?;
        let end = start
            .checked_add(usize::try_from(self.payload_len).unwrap_or(usize::MAX))
            .ok_or(CmafError::TruncatedBox {
                offset: self.offset,
                needed: self.payload_len,
                available: 0,
            })?;
        buf.get(start..end).ok_or(CmafError::TruncatedBox {
            offset: self.offset,
            needed: self.size,
            available: buf.len() as u64 - self.offset.min(buf.len() as u64),
        })
    }

    pub fn find_child(&self, fourcc: &[u8; 4]) -> Option<&IsoBmffBox> {
        self.children.iter().find(|c| &c.fourcc == fourcc)
    }

    pub fn find_descendant(&self, path: &[&[u8; 4]]) -> Option<&IsoBmffBox> {
        let mut cur = self;
        for f in path {
            cur = cur.find_child(f)?;
        }
        Some(cur)
    }
}

pub(super) fn fourcc_to_string(fourcc: [u8; 4]) -> String {
    fourcc
        .iter()
        .map(|&b| {
            if b.is_ascii_graphic() || b == b' ' {
                b as char
            } else {
                '.'
            }
        })
        .collect()
}

fn is_valid_fourcc(raw: [u8; 4]) -> bool {
    raw.iter()
        .all(|&b| (0x20..=0x7E).contains(&b) || b == 0xA9)
        && raw != [b' '; 4]
}

fn container_child_prefix(fourcc: &[u8; 4]) -> Option<(usize, bool)> {
    match fourcc {
        b"moov" | b"trak" | b"edts" | b"mdia" | b"minf" | b"dinf" | b"stbl" | b"mvex"
        | b"moof" | b"traf" | b"sinf" | b"schi" | b"tref" => Some((0, false)),
        b"meta" => Some((4, true)),
        b"dref" | b"stsd" => Some((8, true)),
        b"av01" | b"hvc1" | b"hev1" | b"avc1" | b"avc3" => Some((78, false)),
        _ => None,
    }
}

fn is_leaf_fullbox(fourcc: &[u8; 4]) -> bool {
    matches!(
        fourcc,
        b"mvhd"
            | b"tkhd"
            | b"mdhd"
            | b"hdlr"
            | b"vmhd"
            | b"smhd"
            | b"url "
            | b"urn "
            | b"stts"
            | b"stsc"
            | b"stsz"
            | b"stz2"
            | b"stco"
            | b"co64"
            | b"ctts"
            | b"stss"
            | b"mehd"
            | b"trex"
            | b"mfhd"
            | b"tfhd"
            | b"tfdt"
            | b"trun"
            | b"elst"
            | b"sidx"
    )
}

fn parse_boxes_range(
    buf: &[u8],
    start: usize,
    end: usize,
    depth: usize,
) -> Result<Vec<IsoBmffBox>, CmafError> {
    if depth > MAX_ISOBMFF_BOX_DEPTH {
        return Err(CmafError::MaxDepthExceeded {
            offset: start as u64,
            max_depth: MAX_ISOBMFF_BOX_DEPTH,
        });
    }
    let mut boxes = Vec::new();
    let mut cursor = start;

    while cursor < end {
        let avail = end - cursor;
        if avail < 8 {
            return Err(CmafError::TruncatedBox {
                offset: cursor as u64,
                needed: 8,
                available: avail as u64,
            });
        }
        let size32 = u32::from_be_bytes([
            buf[cursor],
            buf[cursor + 1],
            buf[cursor + 2],
            buf[cursor + 3],
        ]);
        let fourcc = [
            buf[cursor + 4],
            buf[cursor + 5],
            buf[cursor + 6],
            buf[cursor + 7],
        ];
        if !is_valid_fourcc(fourcc) {
            return Err(CmafError::InvalidFourCc {
                offset: cursor as u64,
                raw: fourcc,
            });
        }

        let (header_size, total_size): (u64, u64) = if size32 == 1 {
            if avail < 16 {
                return Err(CmafError::TruncatedBox {
                    offset: cursor as u64,
                    needed: 16,
                    available: avail as u64,
                });
            }
            let large = u64::from_be_bytes([
                buf[cursor + 8],
                buf[cursor + 9],
                buf[cursor + 10],
                buf[cursor + 11],
                buf[cursor + 12],
                buf[cursor + 13],
                buf[cursor + 14],
                buf[cursor + 15],
            ]);
            if large < 16 {
                return Err(CmafError::InvalidBoxSize {
                    fourcc: fourcc_to_string(fourcc),
                    offset: cursor as u64,
                    size: large,
                });
            }
            (16, large)
        } else if size32 == 0 {
            (8, (end - cursor) as u64)
        } else {
            let s = u64::from(size32);
            if s < 8 {
                return Err(CmafError::InvalidBoxSize {
                    fourcc: fourcc_to_string(fourcc),
                    offset: cursor as u64,
                    size: s,
                });
            }
            (8, s)
        };

        let box_end_u64 = (cursor as u64)
            .checked_add(total_size)
            .ok_or_else(|| CmafError::InvalidBoxSize {
                fourcc: fourcc_to_string(fourcc),
                offset: cursor as u64,
                size: total_size,
            })?;
        if box_end_u64 > end as u64 {
            return Err(CmafError::TruncatedBox {
                offset: cursor as u64,
                needed: total_size,
                available: avail as u64,
            });
        }

        let payload_offset = cursor as u64 + header_size;
        let payload_len = total_size - header_size;
        let payload_start = payload_offset as usize;
        let box_end = box_end_u64 as usize;

        let mut version_flags = None;
        let mut children = Vec::new();

        if let Some((prefix_len, has_fullbox)) = container_child_prefix(&fourcc) {
            if (payload_len as usize) < prefix_len {
                return Err(CmafError::TruncatedBox {
                    offset: payload_offset,
                    needed: prefix_len as u64,
                    available: payload_len,
                });
            }
            if has_fullbox {
                let ver = buf[payload_start];
                let flg = u32::from_be_bytes([
                    0,
                    buf[payload_start + 1],
                    buf[payload_start + 2],
                    buf[payload_start + 3],
                ]);
                version_flags = Some((ver, flg));
            }
            let child_start = payload_start + prefix_len;
            children = parse_boxes_range(buf, child_start, box_end, depth + 1)?;
        } else if is_leaf_fullbox(&fourcc) && payload_len >= 4 {
            let ver = buf[payload_start];
            let flg = u32::from_be_bytes([
                0,
                buf[payload_start + 1],
                buf[payload_start + 2],
                buf[payload_start + 3],
            ]);
            version_flags = Some((ver, flg));
        }

        boxes.push(IsoBmffBox {
            fourcc,
            offset: cursor as u64,
            header_size,
            size: total_size,
            payload_offset,
            payload_len,
            version_flags,
            children,
        });
        cursor = box_end;
    }

    if cursor != end {
        return Err(CmafError::TrailingGarbage {
            offset: cursor as u64,
            remaining: (end - cursor) as u64,
        });
    }
    Ok(boxes)
}

/// Recursively parse an ISO-BMFF byte slice, rejecting truncated boxes, invalid box sizes,
/// malformed FourCCs, and trailing unparsed garbage bytes.
pub fn parse_isobmff_boxes(bytes: &[u8]) -> Result<Vec<IsoBmffBox>, CmafError> {
    if bytes.is_empty() {
        return Err(CmafError::TruncatedBox {
            offset: 0,
            needed: 8,
            available: 0,
        });
    }
    parse_boxes_range(bytes, 0, bytes.len(), 0)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmafInitInfo {
    pub major_brand: [u8; 4],
    pub minor_version: u32,
    pub compatible_brands: Vec<[u8; 4]>,
    pub mvhd_version: u8,
    pub mvhd_timescale: u32,
    pub tkhd_version: u8,
    pub track_id: u32,
    pub width: u16,
    pub height: u16,
    pub mdhd_version: u8,
    pub mdhd_timescale: u32,
    pub language: [u8; 3],
    pub codec: CmafVideoCodec,
    pub color: NclxColorInfo,
    pub mdcv: Option<MasteringDisplayColorVolume>,
    pub clli: Option<ContentLightLevelInfo>,
    pub trex_track_id: u32,
    pub trex_default_sample_duration: u32,
    pub box_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedTrunSample {
    pub duration: Option<u32>,
    pub size: Option<u32>,
    pub flags: Option<u32>,
    pub composition_time_offset: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmafSegmentInfo {
    pub major_brand: [u8; 4],
    pub compatible_brands: Vec<[u8; 4]>,
    pub sequence_number: u32,
    pub track_id: u32,
    pub tfdt_version: u8,
    pub base_media_decode_time: u64,
    pub moof_offset: u64,
    pub trun_data_offset: i32,
    pub mdat_payload_offset: u64,
    pub mdat_payload_len: u64,
    pub total_sample_bytes: u64,
    pub samples: Vec<ParsedTrunSample>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmafValidationReport {
    pub init: CmafInitInfo,
    pub segment: CmafSegmentInfo,
}

pub(super) fn find_top_box<'a>(
    boxes: &'a [IsoBmffBox],
    fourcc: &[u8; 4],
    context: &str,
) -> Result<&'a IsoBmffBox, CmafError> {
    boxes
        .iter()
        .find(|b| &b.fourcc == fourcc)
        .ok_or_else(|| CmafError::MissingRequiredBox {
            context: context.to_string(),
            fourcc: fourcc_to_string(*fourcc),
        })
}

pub(super) fn find_child_req<'a>(
    parent: &'a IsoBmffBox,
    fourcc: &[u8; 4],
) -> Result<&'a IsoBmffBox, CmafError> {
    parent
        .find_child(fourcc)
        .ok_or_else(|| CmafError::MissingRequiredBox {
            context: parent.fourcc_str(),
            fourcc: fourcc_to_string(*fourcc),
        })
}

pub(super) fn parse_brand_box(
    box_node: &IsoBmffBox,
    bytes: &[u8],
) -> Result<([u8; 4], u32, Vec<[u8; 4]>), CmafError> {
    let p = box_node.payload(bytes)?;
    if p.len() < 8 || (p.len() - 8) % 4 != 0 {
        return Err(CmafError::MalformedBoxPayload {
            fourcc: box_node.fourcc_str(),
            detail: format!("invalid ftyp/styp payload length {}", p.len()),
        });
    }
    let major = [p[0], p[1], p[2], p[3]];
    let minor = u32::from_be_bytes([p[4], p[5], p[6], p[7]]);
    let mut compat = Vec::with_capacity((p.len() - 8) / 4);
    for chunk in p[8..].chunks_exact(4) {
        compat.push([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }
    Ok((major, minor, compat))
}
