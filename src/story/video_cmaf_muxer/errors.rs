// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CmafError {
    InvalidConfig(String),
    TruncatedBox {
        offset: u64,
        needed: u64,
        available: u64,
    },
    InvalidBoxSize {
        fourcc: String,
        offset: u64,
        size: u64,
    },
    InvalidFourCc {
        offset: u64,
        raw: [u8; 4],
    },
    TrailingGarbage {
        offset: u64,
        remaining: u64,
    },
    MaxDepthExceeded {
        offset: u64,
        max_depth: usize,
    },
    MissingRequiredBox {
        context: String,
        fourcc: String,
    },
    MalformedBoxPayload {
        fourcc: String,
        detail: String,
    },
    InvalidTrunDataOffset {
        moof_offset: u64,
        data_offset: i32,
        mdat_payload_offset: u64,
        mdat_payload_len: u64,
    },
    MdatSampleMismatch {
        expected_bytes: u64,
        actual_bytes: u64,
    },
    InvalidBitstream(String),
}

impl fmt::Display for CmafError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "CMAF invalid configuration: {msg}"),
            Self::TruncatedBox {
                offset,
                needed,
                available,
            } => write!(
                f,
                "truncated ISO-BMFF box at offset {offset}: needed {needed} bytes, only {available} available"
            ),
            Self::InvalidBoxSize {
                fourcc,
                offset,
                size,
            } => write!(
                f,
                "invalid ISO-BMFF box `{fourcc}` size {size} at offset {offset}"
            ),
            Self::InvalidFourCc { offset, raw } => {
                write!(f, "invalid ISO-BMFF FourCC {raw:?} at offset {offset}")
            }
            Self::TrailingGarbage { offset, remaining } => write!(
                f,
                "trailing unparsed garbage ({remaining} bytes) at offset {offset}"
            ),
            Self::MaxDepthExceeded { offset, max_depth } => write!(
                f,
                "ISO-BMFF box nesting exceeded depth limit {max_depth} at offset {offset}"
            ),
            Self::MissingRequiredBox { context, fourcc } => {
                write!(f, "missing required ISO-BMFF box `{fourcc}` inside `{context}`")
            }
            Self::MalformedBoxPayload { fourcc, detail } => {
                write!(f, "malformed `{fourcc}` box payload: {detail}")
            }
            Self::InvalidTrunDataOffset {
                moof_offset,
                data_offset,
                mdat_payload_offset,
                mdat_payload_len,
            } => write!(
                f,
                "invalid trun.data_offset={data_offset} relative to moof@{moof_offset}; expected mdat payload @{mdat_payload_offset}..{}",
                mdat_payload_offset.saturating_add(*mdat_payload_len)
            ),
            Self::MdatSampleMismatch {
                expected_bytes,
                actual_bytes,
            } => write!(
                f,
                "mdat payload size mismatch: trun samples require {expected_bytes} bytes, mdat contains {actual_bytes} bytes"
            ),
            Self::InvalidBitstream(msg) => write!(f, "invalid elementary bitstream: {msg}"),
        }
    }
}

impl std::error::Error for CmafError {}
