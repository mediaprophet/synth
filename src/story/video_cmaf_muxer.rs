//! Standards-compliant ISO-BMFF / CMAF (ISO/IEC 14496-12 & 23000-19) binary container writer,
//! recursive box tree parser/validator, AV1 / HEVC / FFV1 master encoder bridge (`ffmpeg`),
//! and HLS v7 / MPEG-DASH ABR manifest generators (`WP-R9-02`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fmt::{self, Write as _};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

// ============================================================================
// ISO-BMFF / CMAF Constants & Color Science Metadata
// ============================================================================

pub const CMAF_BRAND_CMFC: [u8; 4] = *b"cmfc";
pub const CMAF_BRAND_ISO6: [u8; 4] = *b"iso6";
pub const CMAF_BRAND_MP41: [u8; 4] = *b"mp41";
pub const CMAF_BRAND_AV01: [u8; 4] = *b"av01";
pub const CMAF_BRAND_HVC1: [u8; 4] = *b"hvc1";
pub const CMAF_BRAND_MSDH: [u8; 4] = *b"msdh";
pub const CMAF_BRAND_MSIX: [u8; 4] = *b"msix";

/// ISO/IEC 14496-12 §8.8.3.1 sample_flags: `sample_depends_on = 2` (does not depend on others / IDR).
pub const SAMPLE_FLAG_SYNC: u32 = 0x0200_0000;
/// ISO/IEC 14496-12 §8.8.3.1 sample_flags: `sample_depends_on = 1`, `sample_is_non_sync_sample = 1`.
pub const SAMPLE_FLAG_NON_SYNC: u32 = 0x0101_0000;

/// ISO/IEC 14496-12 §8.8.7 `tfhd.flags`: `default-base-is-moof` (mandatory in CMAF).
pub const TFHD_FLAG_DEFAULT_BASE_IS_MOOF: u32 = 0x02_0000;

/// ISO/IEC 14496-12 §8.8.8 `trun.flags` masks.
pub const TRUN_FLAG_DATA_OFFSET_PRESENT: u32 = 0x00_0001;
pub const TRUN_FLAG_FIRST_SAMPLE_FLAGS_PRESENT: u32 = 0x00_0004;
pub const TRUN_FLAG_SAMPLE_DURATION_PRESENT: u32 = 0x00_0100;
pub const TRUN_FLAG_SAMPLE_SIZE_PRESENT: u32 = 0x00_0200;
pub const TRUN_FLAG_SAMPLE_FLAGS_PRESENT: u32 = 0x00_0400;
pub const TRUN_FLAG_SAMPLE_CTS_OFFSET_PRESENT: u32 = 0x00_0800;

const IDENTITY_MATRIX: [i32; 9] = [0x0001_0000, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000];
const OPENEXR_MAGIC: [u8; 4] = [0x76, 0x2F, 0x31, 0x01];
const MAX_ISOBMFF_BOX_DEPTH: usize = 32;

/// Master and delivery color grading transfer characteristics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColorGradingTransfer {
    /// HDR10: ITU-R BT.2020 primaries (9), SMPTE ST 2084 PQ transfer (16), BT.2020-NCL matrix (9).
    Hdr10Pq,
    /// HLG: ITU-R BT.2020 primaries (9), ARIB STD-B67 HLG transfer (18), BT.2020-NCL matrix (9).
    HlgBt2100,
    /// SDR delivery trim: ITU-R BT.709 primaries (1), BT.709 transfer (1), BT.709 matrix (1).
    SdrBt709,
}

impl ColorGradingTransfer {
    pub fn nclx(self) -> NclxColorInfo {
        match self {
            Self::Hdr10Pq => NclxColorInfo::hdr10_bt2020_pq(),
            Self::HlgBt2100 => NclxColorInfo::hlg_bt2100(),
            Self::SdrBt709 => NclxColorInfo::sdr_bt709(),
        }
    }

    pub fn is_hdr(self) -> bool {
        !matches!(self, Self::SdrBt709)
    }

    pub fn hls_video_range(self) -> &'static str {
        match self {
            Self::Hdr10Pq => "PQ",
            Self::HlgBt2100 => "HLG",
            Self::SdrBt709 => "SDR",
        }
    }

    pub fn recommended_bit_depth(self) -> u8 {
        match self {
            Self::Hdr10Pq | Self::HlgBt2100 => 10,
            Self::SdrBt709 => 8,
        }
    }
}

/// ISO/IEC 14496-12 §12.1.5 `colr` (`nclx`) payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NclxColorInfo {
    pub colour_primaries: u16,
    pub transfer_characteristics: u16,
    pub matrix_coefficients: u16,
    pub full_range: bool,
}

impl NclxColorInfo {
    pub fn hdr10_bt2020_pq() -> Self {
        Self {
            colour_primaries: 9,
            transfer_characteristics: 16,
            matrix_coefficients: 9,
            full_range: false,
        }
    }

    pub fn hlg_bt2100() -> Self {
        Self {
            colour_primaries: 9,
            transfer_characteristics: 18,
            matrix_coefficients: 9,
            full_range: false,
        }
    }

    pub fn sdr_bt709() -> Self {
        Self {
            colour_primaries: 1,
            transfer_characteristics: 1,
            matrix_coefficients: 1,
            full_range: false,
        }
    }

    pub fn is_hdr10_pq(self) -> bool {
        self.colour_primaries == 9
            && self.transfer_characteristics == 16
            && self.matrix_coefficients == 9
    }

    pub fn transfer_enum(self) -> ColorGradingTransfer {
        if self.transfer_characteristics == 16 {
            ColorGradingTransfer::Hdr10Pq
        } else if self.transfer_characteristics == 18 {
            ColorGradingTransfer::HlgBt2100
        } else {
            ColorGradingTransfer::SdrBt709
        }
    }
}

/// SMPTE ST 2086 / ISO/IEC 14496-12 §12.1.6 `mdcv` (Mastering Display Colour Volume).
///
/// Chromaticity coordinates are encoded in `1 / 50,000` units (`0.00002`);
/// luminance values are encoded in `1 / 10,000` cd/m^2 (`0.0001` nit).
/// Primaries follow the ISO-BMFF / H.265 SEI channel order: Green, Blue, Red.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MasteringDisplayColorVolume {
    pub green_x: u16,
    pub green_y: u16,
    pub blue_x: u16,
    pub blue_y: u16,
    pub red_x: u16,
    pub red_y: u16,
    pub white_x: u16,
    pub white_y: u16,
    pub max_luminance_10000ths: u32,
    pub min_luminance_10000ths: u32,
}

impl MasteringDisplayColorVolume {
    /// Display P3 D65 mastering monitor at 1000 cd/m^2 peak, 0.0001 cd/m^2 black floor.
    pub fn display_p3_d65_1000nit() -> Self {
        Self {
            green_x: 13_250,
            green_y: 34_500,
            blue_x: 7_500,
            blue_y: 3_000,
            red_x: 34_000,
            red_y: 16_000,
            white_x: 15_635,
            white_y: 16_450,
            max_luminance_10000ths: 10_000_000,
            min_luminance_10000ths: 1,
        }
    }

    /// ITU-R BT.2020 D65 mastering monitor at 1000 cd/m^2 peak, 0.0001 cd/m^2 black floor.
    pub fn bt2020_d65_1000nit() -> Self {
        Self {
            green_x: 8_500,
            green_y: 39_850,
            blue_x: 6_550,
            blue_y: 2_300,
            red_x: 35_400,
            red_y: 14_600,
            white_x: 15_635,
            white_y: 16_450,
            max_luminance_10000ths: 10_000_000,
            min_luminance_10000ths: 1,
        }
    }

    /// Build `mdcv` from CIE 1931 xy primaries and min/max luminance in nits (cd/m^2).
    #[allow(clippy::too_many_arguments)]
    pub fn from_chromaticities_nits(
        green_xy: [f64; 2],
        blue_xy: [f64; 2],
        red_xy: [f64; 2],
        white_xy: [f64; 2],
        max_nits: f64,
        min_nits: f64,
    ) -> Result<Self, CmafError> {
        let to_50k = |v: f64, label: &str| -> Result<u16, CmafError> {
            if !v.is_finite() || v <= 0.0 || v > 1.0 {
                return Err(CmafError::InvalidConfig(format!(
                    "mdcv {label} chromaticity {v} must be in (0.0, 1.0]"
                )));
            }
            let scaled = (v * 50_000.0).round();
            if scaled < 1.0 || scaled > f64::from(u16::MAX) {
                return Err(CmafError::InvalidConfig(format!(
                    "mdcv {label} chromaticity out of u16 range: {scaled}"
                )));
            }
            Ok(scaled as u16)
        };
        if !max_nits.is_finite() || !min_nits.is_finite() || min_nits <= 0.0 || max_nits <= min_nits
        {
            return Err(CmafError::InvalidConfig(format!(
                "mdcv luminance bounds invalid: min={min_nits}, max={max_nits}"
            )));
        }
        let max_lum = (max_nits * 10_000.0).round();
        let min_lum = (min_nits * 10_000.0).round();
        if max_lum > f64::from(u32::MAX) || min_lum < 1.0 || max_lum <= min_lum {
            return Err(CmafError::InvalidConfig(
                "mdcv luminance out of 1/10000 nit u32 range".to_string(),
            ));
        }

        Ok(Self {
            green_x: to_50k(green_xy[0], "green_x")?,
            green_y: to_50k(green_xy[1], "green_y")?,
            blue_x: to_50k(blue_xy[0], "blue_x")?,
            blue_y: to_50k(blue_xy[1], "blue_y")?,
            red_x: to_50k(red_xy[0], "red_x")?,
            red_y: to_50k(red_xy[1], "red_y")?,
            white_x: to_50k(white_xy[0], "white_x")?,
            white_y: to_50k(white_xy[1], "white_y")?,
            max_luminance_10000ths: max_lum as u32,
            min_luminance_10000ths: min_lum as u32,
        })
    }

    pub fn validate(self) -> Result<(), CmafError> {
        if self.max_luminance_10000ths == 0
            || self.min_luminance_10000ths == 0
            || self.max_luminance_10000ths <= self.min_luminance_10000ths
        {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "mdcv".to_string(),
                detail: format!(
                    "invalid luminance range: max={}, min={}",
                    self.max_luminance_10000ths, self.min_luminance_10000ths
                ),
            });
        }
        if self.white_x == 0 || self.white_y == 0 {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "mdcv".to_string(),
                detail: "white point must be non-zero".to_string(),
            });
        }
        Ok(())
    }

    /// Format as `x265` `-x265-params master-display=...` argument (`G(x,y)B(x,y)R(x,y)WP(x,y)L(max,min)`).
    pub fn to_x265_master_display_arg(self) -> String {
        format!(
            "G({},{})B({},{})R({},{})WP({},{})L({},{})",
            self.green_x,
            self.green_y,
            self.blue_x,
            self.blue_y,
            self.red_x,
            self.red_y,
            self.white_x,
            self.white_y,
            self.max_luminance_10000ths,
            self.min_luminance_10000ths
        )
    }

    /// Format as `libsvtav1` `-svtav1-params mastering-display=...` argument (decimal xy + nits).
    pub fn to_svtav1_master_display_arg(self) -> String {
        let xy = |v: u16| f64::from(v) / 50_000.0;
        let nit = |v: u32| f64::from(v) / 10_000.0;
        format!(
            "G({:.4},{:.4})B({:.4},{:.4})R({:.4},{:.4})WP({:.4},{:.4})L({:.4},{:.4})",
            xy(self.green_x),
            xy(self.green_y),
            xy(self.blue_x),
            xy(self.blue_y),
            xy(self.red_x),
            xy(self.red_y),
            xy(self.white_x),
            xy(self.white_y),
            nit(self.max_luminance_10000ths),
            nit(self.min_luminance_10000ths),
        )
    }
}

/// CTA-861.3 / ISO/IEC 14496-12 §12.1.7 `clli` (Content Light Level Information).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ContentLightLevelInfo {
    pub max_content_light_level: u16,
    pub max_pic_average_light_level: u16,
}

impl ContentLightLevelInfo {
    pub fn hdr10_1000_400() -> Self {
        Self {
            max_content_light_level: 1_000,
            max_pic_average_light_level: 400,
        }
    }

    pub fn validate(self) -> Result<(), CmafError> {
        if self.max_content_light_level == 0 {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "clli".to_string(),
                detail: "max_content_light_level must be > 0 when clli box is present".to_string(),
            });
        }
        if self.max_pic_average_light_level > self.max_content_light_level {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "clli".to_string(),
                detail: format!(
                    "MaxFALL ({}) exceeds MaxCLL ({})",
                    self.max_pic_average_light_level, self.max_content_light_level
                ),
            });
        }
        Ok(())
    }

    pub fn to_x265_max_cll_arg(self) -> String {
        format!(
            "{},{}",
            self.max_content_light_level, self.max_pic_average_light_level
        )
    }

    pub fn to_svtav1_content_light_arg(self) -> String {
        format!(
            "{},{}",
            self.max_content_light_level, self.max_pic_average_light_level
        )
    }
}

// ============================================================================
// Errors
// ============================================================================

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

// ============================================================================
// Codec Configuration Boxes (`av1C`, `hvcC`) & Elementary Bitstream Parsers
// ============================================================================

/// AV1 `av1C` (`AV1CodecConfigurationBox`) configuration record (AV1 ISO-BMFF §2.3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Av1CodecConfig {
    pub seq_profile: u8,
    pub seq_level_idx_0: u8,
    pub seq_tier_0: bool,
    pub bit_depth: u8,
    pub monochrome: bool,
    pub chroma_subsampling_x: bool,
    pub chroma_subsampling_y: bool,
    pub chroma_sample_position: u8,
    pub initial_presentation_delay_minus_one: Option<u8>,
    pub config_obus: Vec<u8>,
}

impl Av1CodecConfig {
    pub fn main_10_420(seq_level_idx_0: u8, config_obus: Vec<u8>) -> Self {
        Self {
            seq_profile: 0,
            seq_level_idx_0,
            seq_tier_0: false,
            bit_depth: 10,
            monochrome: false,
            chroma_subsampling_x: true,
            chroma_subsampling_y: true,
            chroma_sample_position: 0,
            initial_presentation_delay_minus_one: None,
            config_obus,
        }
    }

    pub fn main_8_420(seq_level_idx_0: u8, config_obus: Vec<u8>) -> Self {
        Self {
            seq_profile: 0,
            seq_level_idx_0,
            seq_tier_0: false,
            bit_depth: 8,
            monochrome: false,
            chroma_subsampling_x: true,
            chroma_subsampling_y: true,
            chroma_sample_position: 0,
            initial_presentation_delay_minus_one: None,
            config_obus,
        }
    }

    pub fn validate(&self) -> Result<(), CmafError> {
        if self.seq_profile > 2 {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "av1C".to_string(),
                detail: format!("invalid seq_profile {} (expected 0..=2)", self.seq_profile),
            });
        }
        if self.seq_level_idx_0 > 31 {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "av1C".to_string(),
                detail: format!(
                    "invalid seq_level_idx_0 {} (expected 0..=31)",
                    self.seq_level_idx_0
                ),
            });
        }
        if !matches!(self.bit_depth, 8 | 10 | 12) {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "av1C".to_string(),
                detail: format!("unsupported AV1 bit_depth {} (expected 8, 10, 12)", self.bit_depth),
            });
        }
        if self.monochrome && (!self.chroma_subsampling_x || !self.chroma_subsampling_y) {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "av1C".to_string(),
                detail: "monochrome AV1 requires chroma_subsampling_x=1 and chroma_subsampling_y=1".to_string(),
            });
        }
        if !(self.chroma_subsampling_x && self.chroma_subsampling_y)
            && self.chroma_sample_position != 0
        {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "av1C".to_string(),
                detail: "chroma_sample_position must be 0 when not 4:2:0 subsampled".to_string(),
            });
        }
        if self.chroma_sample_position > 3 {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "av1C".to_string(),
                detail: "chroma_sample_position out of range 0..=3".to_string(),
            });
        }
        if let Some(delay) = self.initial_presentation_delay_minus_one {
            if delay > 15 {
                return Err(CmafError::MalformedBoxPayload {
                    fourcc: "av1C".to_string(),
                    detail: "initial_presentation_delay_minus_one out of 4-bit range".to_string(),
                });
            }
        }
        Ok(())
    }

    pub fn to_av1c_payload(&self) -> Result<Vec<u8>, CmafError> {
        self.validate()?;
        let high_bitdepth = u8::from(self.bit_depth >= 10);
        let twelve_bit = u8::from(self.bit_depth == 12);
        let b0 = 0x81u8; // marker=1 (1b), version=1 (7b)
        let b1 = ((self.seq_profile & 0x07) << 5) | (self.seq_level_idx_0 & 0x1F);
        let b2 = (u8::from(self.seq_tier_0) << 7)
            | (high_bitdepth << 6)
            | (twelve_bit << 5)
            | (u8::from(self.monochrome) << 4)
            | (u8::from(self.chroma_subsampling_x) << 3)
            | (u8::from(self.chroma_subsampling_y) << 2)
            | (self.chroma_sample_position & 0x03);
        let b3 = match self.initial_presentation_delay_minus_one {
            Some(d) => 0x10u8 | (d & 0x0F),
            None => 0x00u8,
        };
        let mut out = Vec::with_capacity(4 + self.config_obus.len());
        out.extend_from_slice(&[b0, b1, b2, b3]);
        out.extend_from_slice(&self.config_obus);
        Ok(out)
    }

    pub fn from_av1c_payload(bytes: &[u8]) -> Result<Self, CmafError> {
        if bytes.len() < 4 {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "av1C".to_string(),
                detail: format!("av1C requires >= 4 bytes, got {}", bytes.len()),
            });
        }
        if bytes[0] != 0x81 {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "av1C".to_string(),
                detail: format!("expected marker=1,version=1 (0x81), got {:#04x}", bytes[0]),
            });
        }
        let seq_profile = (bytes[1] >> 5) & 0x07;
        let seq_level_idx_0 = bytes[1] & 0x1F;
        let seq_tier_0 = ((bytes[2] >> 7) & 1) != 0;
        let high_bitdepth = ((bytes[2] >> 6) & 1) != 0;
        let twelve_bit = ((bytes[2] >> 5) & 1) != 0;
        if twelve_bit && !high_bitdepth {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "av1C".to_string(),
                detail: "twelve_bit=1 with high_bitdepth=0 is forbidden".to_string(),
            });
        }
        let bit_depth = if twelve_bit {
            12
        } else if high_bitdepth {
            10
        } else {
            8
        };
        let monochrome = ((bytes[2] >> 4) & 1) != 0;
        let chroma_subsampling_x = ((bytes[2] >> 3) & 1) != 0;
        let chroma_subsampling_y = ((bytes[2] >> 2) & 1) != 0;
        let chroma_sample_position = bytes[2] & 0x03;
        let delay_present = ((bytes[3] >> 4) & 1) != 0;
        let initial_presentation_delay_minus_one = if delay_present {
            Some(bytes[3] & 0x0F)
        } else {
            None
        };
        let cfg = Self {
            seq_profile,
            seq_level_idx_0,
            seq_tier_0,
            bit_depth,
            monochrome,
            chroma_subsampling_x,
            chroma_subsampling_y,
            chroma_sample_position,
            initial_presentation_delay_minus_one,
            config_obus: bytes[4..].to_vec(),
        };
        cfg.validate()?;
        Ok(cfg)
    }

    /// RFC 6381 / AV1-ISOBMFF §5 codecs parameter string (e.g. `av01.0.08M.10.0.110.09.16.09.0`).
    pub fn rfc6381_codec_string(&self, color: &NclxColorInfo) -> String {
        let tier = if self.seq_tier_0 { 'H' } else { 'M' };
        let mono = u8::from(self.monochrome);
        let sub_x = u8::from(self.chroma_subsampling_x);
        let sub_y = u8::from(self.chroma_subsampling_y);
        let full = u8::from(color.full_range);
        format!(
            "av01.{}.{:02}{}.{:02}.{}.{}{}{}.{:02}.{:02}.{:02}.{}",
            self.seq_profile,
            self.seq_level_idx_0,
            tier,
            self.bit_depth,
            mono,
            sub_x,
            sub_y,
            self.chroma_sample_position,
            color.colour_primaries,
            color.transfer_characteristics,
            color.matrix_coefficients,
            full
        )
    }
}

/// HEVC `hvcC` (`HEVCConfigurationBox`) configuration record (ISO/IEC 14496-15 §8.3.3.1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HevcCodecConfig {
    pub general_profile_space: u8,
    pub general_tier_flag: bool,
    pub general_profile_idc: u8,
    pub general_profile_compatibility_flags: u32,
    pub general_constraint_indicator_flags: [u8; 6],
    pub general_level_idc: u8,
    pub chroma_format_idc: u8,
    pub bit_depth_luma: u8,
    pub bit_depth_chroma: u8,
    pub vps_nalus: Vec<Vec<u8>>,
    pub sps_nalus: Vec<Vec<u8>>,
    pub pps_nalus: Vec<Vec<u8>>,
}

impl HevcCodecConfig {
    /// HEVC Main 10 profile (`profile_idc = 2`, 10-bit 4:2:0, compatibility `0x2000_0000` -> `.4`).
    pub fn main10(
        general_level_idc: u8,
        vps_nalus: Vec<Vec<u8>>,
        sps_nalus: Vec<Vec<u8>>,
        pps_nalus: Vec<Vec<u8>>,
    ) -> Self {
        Self {
            general_profile_space: 0,
            general_tier_flag: false,
            general_profile_idc: 2,
            general_profile_compatibility_flags: 1u32 << (31 - 2),
            general_constraint_indicator_flags: [0x90, 0x00, 0x00, 0x00, 0x00, 0x00],
            general_level_idc,
            chroma_format_idc: 1,
            bit_depth_luma: 10,
            bit_depth_chroma: 10,
            vps_nalus,
            sps_nalus,
            pps_nalus,
        }
    }

    /// HEVC Main profile (`profile_idc = 1`, 8-bit 4:2:0).
    pub fn main8(
        general_level_idc: u8,
        vps_nalus: Vec<Vec<u8>>,
        sps_nalus: Vec<Vec<u8>>,
        pps_nalus: Vec<Vec<u8>>,
    ) -> Self {
        Self {
            general_profile_space: 0,
            general_tier_flag: false,
            general_profile_idc: 1,
            general_profile_compatibility_flags: (1u32 << (31 - 1)) | (1u32 << (31 - 2)),
            general_constraint_indicator_flags: [0x90, 0x00, 0x00, 0x00, 0x00, 0x00],
            general_level_idc,
            chroma_format_idc: 1,
            bit_depth_luma: 8,
            bit_depth_chroma: 8,
            vps_nalus,
            sps_nalus,
            pps_nalus,
        }
    }

    pub fn validate(&self) -> Result<(), CmafError> {
        if self.general_profile_space > 3 || self.general_profile_idc > 31 {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "hvcC".to_string(),
                detail: "profile_space or profile_idc out of range".to_string(),
            });
        }
        if self.chroma_format_idc > 3 {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "hvcC".to_string(),
                detail: "chroma_format_idc out of range 0..=3".to_string(),
            });
        }
        if !(8..=15).contains(&self.bit_depth_luma) || !(8..=15).contains(&self.bit_depth_chroma) {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "hvcC".to_string(),
                detail: "bit depth must be in 8..=15".to_string(),
            });
        }
        if self.vps_nalus.is_empty() || self.sps_nalus.is_empty() || self.pps_nalus.is_empty() {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "hvcC".to_string(),
                detail: "hvc1 sample entry requires non-empty VPS, SPS, and PPS NAL units in hvcC"
                    .to_string(),
            });
        }
        for (kind, list) in [
            ("VPS", &self.vps_nalus),
            ("SPS", &self.sps_nalus),
            ("PPS", &self.pps_nalus),
        ] {
            for nalu in list {
                if nalu.len() < 2 || nalu.len() > usize::from(u16::MAX) {
                    return Err(CmafError::MalformedBoxPayload {
                        fourcc: "hvcC".to_string(),
                        detail: format!("{kind} NALU length {} invalid", nalu.len()),
                    });
                }
            }
        }
        Ok(())
    }

    pub fn to_hvcc_payload(&self) -> Result<Vec<u8>, CmafError> {
        self.validate()?;
        let mut out = Vec::with_capacity(64);
        out.push(1u8); // configurationVersion
        out.push(
            ((self.general_profile_space & 0x03) << 6)
                | (u8::from(self.general_tier_flag) << 5)
                | (self.general_profile_idc & 0x1F),
        );
        out.extend_from_slice(&self.general_profile_compatibility_flags.to_be_bytes());
        out.extend_from_slice(&self.general_constraint_indicator_flags);
        out.push(self.general_level_idc);
        out.extend_from_slice(&0xF000u16.to_be_bytes()); // min_spatial_segmentation_idc = 0
        out.push(0xFCu8); // parallelismType = 0
        out.push(0xFCu8 | (self.chroma_format_idc & 0x03));
        out.push(0xF8u8 | ((self.bit_depth_luma - 8) & 0x07));
        out.push(0xF8u8 | ((self.bit_depth_chroma - 8) & 0x07));
        out.extend_from_slice(&0u16.to_be_bytes()); // avgFrameRate = 0
        out.push(0x0Fu8); // constantFrameRate=0, numTemporalLayers=1, temporalIdNested=1, lengthSizeMinusOne=3 (4B)

        let arrays: [(u8, &[Vec<u8>]); 3] = [
            (32, &self.vps_nalus),
            (33, &self.sps_nalus),
            (34, &self.pps_nalus),
        ];
        let num_arrays = arrays.iter().filter(|(_, list)| !list.is_empty()).count() as u8;
        out.push(num_arrays);
        for (nal_type, nalus) in arrays {
            if nalus.is_empty() {
                continue;
            }
            out.push(0x80u8 | (nal_type & 0x3F)); // array_completeness=1
            out.extend_from_slice(&(nalus.len() as u16).to_be_bytes());
            for nalu in nalus {
                out.extend_from_slice(&(nalu.len() as u16).to_be_bytes());
                out.extend_from_slice(nalu);
            }
        }
        Ok(out)
    }

    pub fn from_hvcc_payload(bytes: &[u8]) -> Result<Self, CmafError> {
        if bytes.len() < 23 {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "hvcC".to_string(),
                detail: format!("hvcC requires >= 23 bytes, got {}", bytes.len()),
            });
        }
        if bytes[0] != 1 {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "hvcC".to_string(),
                detail: format!("expected configurationVersion=1, got {}", bytes[0]),
            });
        }
        let general_profile_space = (bytes[1] >> 6) & 0x03;
        let general_tier_flag = ((bytes[1] >> 5) & 1) != 0;
        let general_profile_idc = bytes[1] & 0x1F;
        let general_profile_compatibility_flags =
            u32::from_be_bytes([bytes[2], bytes[3], bytes[4], bytes[5]]);
        let general_constraint_indicator_flags =
            [bytes[6], bytes[7], bytes[8], bytes[9], bytes[10], bytes[11]];
        let general_level_idc = bytes[12];
        let chroma_format_idc = bytes[16] & 0x03;
        let bit_depth_luma = 8 + (bytes[17] & 0x07);
        let bit_depth_chroma = 8 + (bytes[18] & 0x07);
        let length_size_minus_one = bytes[21] & 0x03;
        if length_size_minus_one != 3 {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "hvcC".to_string(),
                detail: format!(
                    "CMAF requires 4-byte NAL length prefix (lengthSizeMinusOne=3), got {length_size_minus_one}"
                ),
            });
        }
        let num_arrays = bytes[22] as usize;
        let mut cursor = 23usize;
        let mut vps_nalus = Vec::new();
        let mut sps_nalus = Vec::new();
        let mut pps_nalus = Vec::new();
        for _ in 0..num_arrays {
            if cursor + 3 > bytes.len() {
                return Err(CmafError::MalformedBoxPayload {
                    fourcc: "hvcC".to_string(),
                    detail: "truncated hvcC NAL array header".to_string(),
                });
            }
            let nal_type = bytes[cursor] & 0x3F;
            let count = u16::from_be_bytes([bytes[cursor + 1], bytes[cursor + 2]]) as usize;
            cursor += 3;
            for _ in 0..count {
                if cursor + 2 > bytes.len() {
                    return Err(CmafError::MalformedBoxPayload {
                        fourcc: "hvcC".to_string(),
                        detail: "truncated hvcC NALU length".to_string(),
                    });
                }
                let len = u16::from_be_bytes([bytes[cursor], bytes[cursor + 1]]) as usize;
                cursor += 2;
                if cursor + len > bytes.len() {
                    return Err(CmafError::MalformedBoxPayload {
                        fourcc: "hvcC".to_string(),
                        detail: "truncated hvcC NALU bytes".to_string(),
                    });
                }
                let nalu = bytes[cursor..cursor + len].to_vec();
                cursor += len;
                match nal_type {
                    32 => vps_nalus.push(nalu),
                    33 => sps_nalus.push(nalu),
                    34 => pps_nalus.push(nalu),
                    _ => {}
                }
            }
        }
        if cursor != bytes.len() {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "hvcC".to_string(),
                detail: format!("trailing {} bytes inside hvcC", bytes.len() - cursor),
            });
        }
        let cfg = Self {
            general_profile_space,
            general_tier_flag,
            general_profile_idc,
            general_profile_compatibility_flags,
            general_constraint_indicator_flags,
            general_level_idc,
            chroma_format_idc,
            bit_depth_luma,
            bit_depth_chroma,
            vps_nalus,
            sps_nalus,
            pps_nalus,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    /// ISO/IEC 14496-15 §E.3 / RFC 6381 codecs string (e.g. `hvc1.2.4.L120.90`).
    pub fn rfc6381_codec_string(&self) -> String {
        let space = match self.general_profile_space {
            0 => "",
            1 => "A",
            2 => "B",
            _ => "C",
        };
        let compat_rev = self.general_profile_compatibility_flags.reverse_bits();
        let tier = if self.general_tier_flag { 'H' } else { 'L' };
        let mut s = format!(
            "hvc1.{}{}.{:X}.{}{}",
            space, self.general_profile_idc, compat_rev, tier, self.general_level_idc
        );
        let last_non_zero = self
            .general_constraint_indicator_flags
            .iter()
            .rposition(|&b| b != 0);
        if let Some(last) = last_non_zero {
            for &b in &self.general_constraint_indicator_flags[..=last] {
                let _ = write!(&mut s, ".{b:02X}");
            }
        }
        s
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CmafVideoCodec {
    Av1(Av1CodecConfig),
    Hevc(HevcCodecConfig),
}

impl CmafVideoCodec {
    pub fn sample_entry_fourcc(&self) -> [u8; 4] {
        match self {
            Self::Av1(_) => CMAF_BRAND_AV01,
            Self::Hevc(_) => CMAF_BRAND_HVC1,
        }
    }

    pub fn rfc6381_codec_string(&self, color: &NclxColorInfo) -> String {
        match self {
            Self::Av1(cfg) => cfg.rfc6381_codec_string(color),
            Self::Hevc(cfg) => cfg.rfc6381_codec_string(),
        }
    }
}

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
            // OBU_TEMPORAL_DELIMITER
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
        if matches!(obu.obu_type, 3 | 6) && !obu.payload.is_empty() {
            // Bit 7 = show_existing_frame (0), bits 6..5 = frame_type (0 = KEY_FRAME)
            if (obu.payload[0] & 0xE0) == 0x00 {
                cur_sync = true;
            }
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
            // Access Unit Delimiter (35) starts a new frame when VCL already collected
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
                // VCL slice NALU: bit 7 of byte 2 is first_slice_segment_in_pic_flag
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
                    // BLA / IDR / CRA IRAP sync sample
                    cur_sync = true;
                }
                let len32 = u32::try_from(nal.len()).map_err(|_| {
                    CmafError::InvalidBitstream("HEVC NALU exceeds u32 length".to_string())
                })?;
                cur_payload.extend_from_slice(&len32.to_be_bytes());
                cur_payload.extend_from_slice(&nal);
            }
            // Prefix/Suffix SEI or other non-parameter-set NALUs kept inside sample payload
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

// ============================================================================
// ISO-BMFF / CMAF Container Writer (`init.mp4` + `seg_NNNN.m4s`)
// ============================================================================

/// Configuration for building a CMAF video track initialization segment (`init.mp4`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmafTrackConfig {
    pub track_id: u32,
    pub width: u16,
    pub height: u16,
    pub timescale: u32,
    pub default_sample_duration: u32,
    pub language: [u8; 3],
    pub codec: CmafVideoCodec,
    pub color: NclxColorInfo,
    pub mdcv: Option<MasteringDisplayColorVolume>,
    pub clli: Option<ContentLightLevelInfo>,
    pub fragment_duration: u64,
}

impl CmafTrackConfig {
    pub fn av1_hdr10_pq(
        width: u16,
        height: u16,
        timescale: u32,
        default_sample_duration: u32,
        seq_level_idx_0: u8,
        config_obus: Vec<u8>,
        mdcv: MasteringDisplayColorVolume,
        clli: ContentLightLevelInfo,
    ) -> Self {
        Self {
            track_id: 1,
            width,
            height,
            timescale,
            default_sample_duration,
            language: *b"und",
            codec: CmafVideoCodec::Av1(Av1CodecConfig::main_10_420(seq_level_idx_0, config_obus)),
            color: NclxColorInfo::hdr10_bt2020_pq(),
            mdcv: Some(mdcv),
            clli: Some(clli),
            fragment_duration: 0,
        }
    }

    pub fn av1_sdr_bt709(
        width: u16,
        height: u16,
        timescale: u32,
        default_sample_duration: u32,
        seq_level_idx_0: u8,
        config_obus: Vec<u8>,
    ) -> Self {
        Self {
            track_id: 1,
            width,
            height,
            timescale,
            default_sample_duration,
            language: *b"und",
            codec: CmafVideoCodec::Av1(Av1CodecConfig::main_8_420(seq_level_idx_0, config_obus)),
            color: NclxColorInfo::sdr_bt709(),
            mdcv: None,
            clli: None,
            fragment_duration: 0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn hevc_hdr10_pq(
        width: u16,
        height: u16,
        timescale: u32,
        default_sample_duration: u32,
        general_level_idc: u8,
        vps: Vec<Vec<u8>>,
        sps: Vec<Vec<u8>>,
        pps: Vec<Vec<u8>>,
        mdcv: MasteringDisplayColorVolume,
        clli: ContentLightLevelInfo,
    ) -> Self {
        Self {
            track_id: 1,
            width,
            height,
            timescale,
            default_sample_duration,
            language: *b"und",
            codec: CmafVideoCodec::Hevc(HevcCodecConfig::main10(
                general_level_idc,
                vps,
                sps,
                pps,
            )),
            color: NclxColorInfo::hdr10_bt2020_pq(),
            mdcv: Some(mdcv),
            clli: Some(clli),
            fragment_duration: 0,
        }
    }

    pub fn hevc_sdr_bt709(
        width: u16,
        height: u16,
        timescale: u32,
        default_sample_duration: u32,
        general_level_idc: u8,
        vps: Vec<Vec<u8>>,
        sps: Vec<Vec<u8>>,
        pps: Vec<Vec<u8>>,
    ) -> Self {
        Self {
            track_id: 1,
            width,
            height,
            timescale,
            default_sample_duration,
            language: *b"und",
            codec: CmafVideoCodec::Hevc(HevcCodecConfig::main8(general_level_idc, vps, sps, pps)),
            color: NclxColorInfo::sdr_bt709(),
            mdcv: None,
            clli: None,
            fragment_duration: 0,
        }
    }

    pub fn validate(&self) -> Result<(), CmafError> {
        if self.track_id == 0 {
            return Err(CmafError::InvalidConfig(
                "track_id must be >= 1".to_string(),
            ));
        }
        if self.width == 0 || self.height == 0 {
            return Err(CmafError::InvalidConfig(format!(
                "video dimensions must be non-zero ({}x{})",
                self.width, self.height
            )));
        }
        if self.timescale == 0 || self.default_sample_duration == 0 {
            return Err(CmafError::InvalidConfig(
                "timescale and default_sample_duration must be > 0".to_string(),
            ));
        }
        if !self.language.iter().all(|&b| b.is_ascii_lowercase()) {
            return Err(CmafError::InvalidConfig(
                "language must be 3 lowercase ASCII ISO-639-2/T letters (e.g. `und`, `eng`)"
                    .to_string(),
            ));
        }
        if self.color.is_hdr10_pq() && (self.mdcv.is_none() || self.clli.is_none()) {
            return Err(CmafError::InvalidConfig(
                "HDR10 PQ track requires both mdcv (ST 2086) and clli (MaxCLL/MaxFALL)"
                    .to_string(),
            ));
        }
        if let Some(m) = self.mdcv {
            m.validate()?;
        }
        if let Some(c) = self.clli {
            c.validate()?;
        }
        match &self.codec {
            CmafVideoCodec::Av1(a) => a.validate()?,
            CmafVideoCodec::Hevc(h) => h.validate()?,
        }
        Ok(())
    }
}

/// One video access unit (frame) inside a CMAF media segment (`seg_NNNN.m4s`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmafMediaSample {
    pub data: Vec<u8>,
    pub duration: u32,
    pub is_sync: bool,
    pub composition_time_offset: i32,
    pub flags_override: Option<u32>,
}

fn write_box(out: &mut Vec<u8>, fourcc: &[u8; 4], payload: &[u8]) -> Result<(), CmafError> {
    let total32 = 8u64.checked_add(payload.len() as u64).ok_or_else(|| {
        CmafError::InvalidConfig("ISO-BMFF box length overflow".to_string())
    })?;
    if total32 <= u64::from(u32::MAX) {
        out.extend_from_slice(&(total32 as u32).to_be_bytes());
        out.extend_from_slice(fourcc);
        out.extend_from_slice(payload);
    } else {
        let total64 = 16u64.checked_add(payload.len() as u64).ok_or_else(|| {
            CmafError::InvalidConfig("ISO-BMFF 64-bit box length overflow".to_string())
        })?;
        out.extend_from_slice(&1u32.to_be_bytes());
        out.extend_from_slice(fourcc);
        out.extend_from_slice(&total64.to_be_bytes());
        out.extend_from_slice(payload);
    }
    Ok(())
}

fn write_fullbox_header(buf: &mut Vec<u8>, version: u8, flags: u32) {
    buf.push(version);
    buf.push(((flags >> 16) & 0xFF) as u8);
    buf.push(((flags >> 8) & 0xFF) as u8);
    buf.push((flags & 0xFF) as u8);
}

fn pack_iso639_2t(lang: [u8; 3]) -> u16 {
    let c0 = u16::from((lang[0].wrapping_sub(0x60)) & 0x1F);
    let c1 = u16::from((lang[1].wrapping_sub(0x60)) & 0x1F);
    let c2 = u16::from((lang[2].wrapping_sub(0x60)) & 0x1F);
    (c0 << 10) | (c1 << 5) | c2
}

fn unpack_iso639_2t(packed: u16) -> [u8; 3] {
    let c0 = (((packed >> 10) & 0x1F) as u8).saturating_add(0x60);
    let c1 = (((packed >> 5) & 0x1F) as u8).saturating_add(0x60);
    let c2 = ((packed & 0x1F) as u8).saturating_add(0x60);
    [c0, c1, c2]
}

fn build_ftyp_or_styp(
    fourcc: &[u8; 4],
    major_brand: [u8; 4],
    minor_version: u32,
    compatible_brands: &[[u8; 4]],
) -> Result<Vec<u8>, CmafError> {
    let mut payload = Vec::with_capacity(8 + compatible_brands.len() * 4);
    payload.extend_from_slice(&major_brand);
    payload.extend_from_slice(&minor_version.to_be_bytes());
    for brand in compatible_brands {
        payload.extend_from_slice(brand);
    }
    let mut out = Vec::with_capacity(8 + payload.len());
    write_box(&mut out, fourcc, &payload)?;
    Ok(out)
}

fn build_mvhd_v1(timescale: u32, duration: u64, next_track_id: u32) -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(112);
    write_fullbox_header(&mut p, 1, 0);
    p.extend_from_slice(&0u64.to_be_bytes()); // creation_time
    p.extend_from_slice(&0u64.to_be_bytes()); // modification_time
    p.extend_from_slice(&timescale.to_be_bytes());
    p.extend_from_slice(&duration.to_be_bytes());
    p.extend_from_slice(&0x0001_0000i32.to_be_bytes()); // rate = 1.0 (16.16)
    p.extend_from_slice(&0x0100i16.to_be_bytes()); // volume = 1.0 (8.8)
    p.extend_from_slice(&0u16.to_be_bytes()); // reserved
    p.extend_from_slice(&[0u8; 8]); // reserved2
    for m in IDENTITY_MATRIX {
        p.extend_from_slice(&m.to_be_bytes());
    }
    p.extend_from_slice(&[0u8; 24]); // pre_defined[6]
    p.extend_from_slice(&next_track_id.to_be_bytes());
    let mut out = Vec::with_capacity(120);
    write_box(&mut out, b"mvhd", &p)?;
    Ok(out)
}

fn build_tkhd_v1(
    track_id: u32,
    duration: u64,
    width: u16,
    height: u16,
) -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(96);
    // flags: track_enabled (1) | track_in_movie (2) | track_in_preview (4) = 7
    write_fullbox_header(&mut p, 1, 0x00_0007);
    p.extend_from_slice(&0u64.to_be_bytes()); // creation_time
    p.extend_from_slice(&0u64.to_be_bytes()); // modification_time
    p.extend_from_slice(&track_id.to_be_bytes());
    p.extend_from_slice(&0u32.to_be_bytes()); // reserved
    p.extend_from_slice(&duration.to_be_bytes());
    p.extend_from_slice(&[0u8; 8]); // reserved2[2]
    p.extend_from_slice(&0i16.to_be_bytes()); // layer
    p.extend_from_slice(&0i16.to_be_bytes()); // alternate_group
    p.extend_from_slice(&0i16.to_be_bytes()); // volume = 0 for video track
    p.extend_from_slice(&0u16.to_be_bytes()); // reserved3
    for m in IDENTITY_MATRIX {
        p.extend_from_slice(&m.to_be_bytes());
    }
    p.extend_from_slice(&(u32::from(width) << 16).to_be_bytes());
    p.extend_from_slice(&(u32::from(height) << 16).to_be_bytes());
    let mut out = Vec::with_capacity(104);
    write_box(&mut out, b"tkhd", &p)?;
    Ok(out)
}

fn build_mdhd_v1(timescale: u32, duration: u64, language: [u8; 3]) -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(36);
    write_fullbox_header(&mut p, 1, 0);
    p.extend_from_slice(&0u64.to_be_bytes()); // creation_time
    p.extend_from_slice(&0u64.to_be_bytes()); // modification_time
    p.extend_from_slice(&timescale.to_be_bytes());
    p.extend_from_slice(&duration.to_be_bytes());
    p.extend_from_slice(&pack_iso639_2t(language).to_be_bytes());
    p.extend_from_slice(&0u16.to_be_bytes()); // pre_defined
    let mut out = Vec::with_capacity(44);
    write_box(&mut out, b"mdhd", &p)?;
    Ok(out)
}

fn build_hdlr_vide() -> Result<Vec<u8>, CmafError> {
    let name = b"Synth Video Handler\0";
    let mut p = Vec::with_capacity(24 + name.len());
    write_fullbox_header(&mut p, 0, 0);
    p.extend_from_slice(&0u32.to_be_bytes()); // pre_defined
    p.extend_from_slice(b"vide");
    p.extend_from_slice(&[0u8; 12]); // reserved[3]
    p.extend_from_slice(name);
    let mut out = Vec::with_capacity(8 + p.len());
    write_box(&mut out, b"hdlr", &p)?;
    Ok(out)
}

fn build_vmhd() -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(12);
    write_fullbox_header(&mut p, 0, 1); // ISO 14496-12 mandates flags = 1
    p.extend_from_slice(&0u16.to_be_bytes()); // graphicsmode
    p.extend_from_slice(&[0u8; 6]); // opcolor[3]
    let mut out = Vec::with_capacity(20);
    write_box(&mut out, b"vmhd", &p)?;
    Ok(out)
}

fn build_dinf() -> Result<Vec<u8>, CmafError> {
    let mut url_p = Vec::with_capacity(4);
    write_fullbox_header(&mut url_p, 0, 1); // self-contained flag
    let mut url_box = Vec::with_capacity(12);
    write_box(&mut url_box, b"url ", &url_p)?;

    let mut dref_p = Vec::with_capacity(8 + url_box.len());
    write_fullbox_header(&mut dref_p, 0, 0);
    dref_p.extend_from_slice(&1u32.to_be_bytes()); // entry_count = 1
    dref_p.extend_from_slice(&url_box);
    let mut dref_box = Vec::with_capacity(8 + dref_p.len());
    write_box(&mut dref_box, b"dref", &dref_p)?;

    let mut dinf_box = Vec::with_capacity(8 + dref_box.len());
    write_box(&mut dinf_box, b"dinf", &dref_box)?;
    Ok(dinf_box)
}

fn build_colr_nclx(color: NclxColorInfo) -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(11);
    p.extend_from_slice(b"nclx");
    p.extend_from_slice(&color.colour_primaries.to_be_bytes());
    p.extend_from_slice(&color.transfer_characteristics.to_be_bytes());
    p.extend_from_slice(&color.matrix_coefficients.to_be_bytes());
    p.push(if color.full_range { 0x80 } else { 0x00 });
    let mut out = Vec::with_capacity(19);
    write_box(&mut out, b"colr", &p)?;
    Ok(out)
}

fn build_mdcv(mdcv: MasteringDisplayColorVolume) -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(24);
    p.extend_from_slice(&mdcv.green_x.to_be_bytes());
    p.extend_from_slice(&mdcv.green_y.to_be_bytes());
    p.extend_from_slice(&mdcv.blue_x.to_be_bytes());
    p.extend_from_slice(&mdcv.blue_y.to_be_bytes());
    p.extend_from_slice(&mdcv.red_x.to_be_bytes());
    p.extend_from_slice(&mdcv.red_y.to_be_bytes());
    p.extend_from_slice(&mdcv.white_x.to_be_bytes());
    p.extend_from_slice(&mdcv.white_y.to_be_bytes());
    p.extend_from_slice(&mdcv.max_luminance_10000ths.to_be_bytes());
    p.extend_from_slice(&mdcv.min_luminance_10000ths.to_be_bytes());
    let mut out = Vec::with_capacity(32);
    write_box(&mut out, b"mdcv", &p)?;
    Ok(out)
}

fn build_clli(clli: ContentLightLevelInfo) -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(4);
    p.extend_from_slice(&clli.max_content_light_level.to_be_bytes());
    p.extend_from_slice(&clli.max_pic_average_light_level.to_be_bytes());
    let mut out = Vec::with_capacity(12);
    write_box(&mut out, b"clli", &p)?;
    Ok(out)
}

fn build_stsd(config: &CmafTrackConfig) -> Result<Vec<u8>, CmafError> {
    let mut entry_p = Vec::with_capacity(192);
    // SampleEntry (8 bytes)
    entry_p.extend_from_slice(&[0u8; 6]); // reserved[6]
    entry_p.extend_from_slice(&1u16.to_be_bytes()); // data_reference_index = 1
    // VisualSampleEntry fixed fields (70 bytes -> total 78 bytes before child boxes)
    entry_p.extend_from_slice(&0u16.to_be_bytes()); // pre_defined
    entry_p.extend_from_slice(&0u16.to_be_bytes()); // reserved
    entry_p.extend_from_slice(&[0u8; 12]); // pre_defined[3]
    entry_p.extend_from_slice(&config.width.to_be_bytes());
    entry_p.extend_from_slice(&config.height.to_be_bytes());
    entry_p.extend_from_slice(&0x0048_0000u32.to_be_bytes()); // horizresolution 72 dpi
    entry_p.extend_from_slice(&0x0048_0000u32.to_be_bytes()); // vertresolution 72 dpi
    entry_p.extend_from_slice(&0u32.to_be_bytes()); // reserved
    entry_p.extend_from_slice(&1u16.to_be_bytes()); // frame_count = 1
    let mut compressor = [0u8; 32];
    let label: &[u8] = match &config.codec {
        CmafVideoCodec::Av1(_) => b"Synth AV1 CMAF",
        CmafVideoCodec::Hevc(_) => b"Synth HEVC CMAF",
    };
    let label_len = label.len().min(31);
    compressor[0] = label_len as u8;
    compressor[1..1 + label_len].copy_from_slice(&label[..label_len]);
    entry_p.extend_from_slice(&compressor);
    entry_p.extend_from_slice(&0x0018u16.to_be_bytes()); // depth = 24
    entry_p.extend_from_slice(&(-1i16).to_be_bytes()); // pre_defined = -1

    match &config.codec {
        CmafVideoCodec::Av1(av1) => {
            let av1c_payload = av1.to_av1c_payload()?;
            write_box(&mut entry_p, b"av1C", &av1c_payload)?;
        }
        CmafVideoCodec::Hevc(hevc) => {
            let hvcc_payload = hevc.to_hvcc_payload()?;
            write_box(&mut entry_p, b"hvcC", &hvcc_payload)?;
        }
    }
    entry_p.extend_from_slice(&build_colr_nclx(config.color)?);
    if let Some(mdcv) = config.mdcv {
        entry_p.extend_from_slice(&build_mdcv(mdcv)?);
    }
    if let Some(clli) = config.clli {
        entry_p.extend_from_slice(&build_clli(clli)?);
    }

    let sample_entry_fourcc = config.codec.sample_entry_fourcc();
    let mut sample_entry_box = Vec::with_capacity(8 + entry_p.len());
    write_box(&mut sample_entry_box, &sample_entry_fourcc, &entry_p)?;

    let mut stsd_p = Vec::with_capacity(8 + sample_entry_box.len());
    write_fullbox_header(&mut stsd_p, 0, 0);
    stsd_p.extend_from_slice(&1u32.to_be_bytes()); // entry_count = 1
    stsd_p.extend_from_slice(&sample_entry_box);
    let mut stsd_box = Vec::with_capacity(8 + stsd_p.len());
    write_box(&mut stsd_box, b"stsd", &stsd_p)?;
    Ok(stsd_box)
}

fn build_empty_sample_table_box(fourcc: &[u8; 4], extra_zero_u32: bool) -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(12);
    write_fullbox_header(&mut p, 0, 0);
    if extra_zero_u32 {
        p.extend_from_slice(&0u32.to_be_bytes()); // stsz.sample_size
    }
    p.extend_from_slice(&0u32.to_be_bytes()); // entry_count / sample_count
    let mut out = Vec::with_capacity(8 + p.len());
    write_box(&mut out, fourcc, &p)?;
    Ok(out)
}

fn build_stbl(config: &CmafTrackConfig) -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(256);
    p.extend_from_slice(&build_stsd(config)?);
    p.extend_from_slice(&build_empty_sample_table_box(b"stts", false)?);
    p.extend_from_slice(&build_empty_sample_table_box(b"stsc", false)?);
    p.extend_from_slice(&build_empty_sample_table_box(b"stsz", true)?);
    p.extend_from_slice(&build_empty_sample_table_box(b"stco", false)?);
    let mut out = Vec::with_capacity(8 + p.len());
    write_box(&mut out, b"stbl", &p)?;
    Ok(out)
}

fn build_mvex(config: &CmafTrackConfig) -> Result<Vec<u8>, CmafError> {
    let mut p = Vec::with_capacity(64);
    if config.fragment_duration > 0 {
        let mut mehd_p = Vec::with_capacity(12);
        write_fullbox_header(&mut mehd_p, 1, 0);
        mehd_p.extend_from_slice(&config.fragment_duration.to_be_bytes());
        write_box(&mut p, b"mehd", &mehd_p)?;
    }
    let mut trex_p = Vec::with_capacity(24);
    write_fullbox_header(&mut trex_p, 0, 0);
    trex_p.extend_from_slice(&config.track_id.to_be_bytes());
    trex_p.extend_from_slice(&1u32.to_be_bytes()); // default_sample_description_index
    trex_p.extend_from_slice(&config.default_sample_duration.to_be_bytes());
    trex_p.extend_from_slice(&0u32.to_be_bytes()); // default_sample_size
    trex_p.extend_from_slice(&SAMPLE_FLAG_NON_SYNC.to_be_bytes());
    write_box(&mut p, b"trex", &trex_p)?;

    let mut out = Vec::with_capacity(8 + p.len());
    write_box(&mut out, b"mvex", &p)?;
    Ok(out)
}

/// Build a standards-compliant CMAF initialization segment (`init.mp4`).
pub fn build_cmaf_init_segment(config: &CmafTrackConfig) -> Result<Vec<u8>, CmafError> {
    config.validate()?;
    let codec_brand = config.codec.sample_entry_fourcc();
    let ftyp = build_ftyp_or_styp(
        b"ftyp",
        CMAF_BRAND_CMFC,
        0,
        &[CMAF_BRAND_CMFC, CMAF_BRAND_ISO6, codec_brand, CMAF_BRAND_MP41],
    )?;

    let mut minf_p = Vec::with_capacity(384);
    minf_p.extend_from_slice(&build_vmhd()?);
    minf_p.extend_from_slice(&build_dinf()?);
    minf_p.extend_from_slice(&build_stbl(config)?);
    let mut minf = Vec::with_capacity(8 + minf_p.len());
    write_box(&mut minf, b"minf", &minf_p)?;

    let mut mdia_p = Vec::with_capacity(512);
    mdia_p.extend_from_slice(&build_mdhd_v1(config.timescale, 0, config.language)?);
    mdia_p.extend_from_slice(&build_hdlr_vide()?);
    mdia_p.extend_from_slice(&minf);
    let mut mdia = Vec::with_capacity(8 + mdia_p.len());
    write_box(&mut mdia, b"mdia", &mdia_p)?;

    let mut trak_p = Vec::with_capacity(640);
    trak_p.extend_from_slice(&build_tkhd_v1(config.track_id, 0, config.width, config.height)?);
    trak_p.extend_from_slice(&mdia);
    let mut trak = Vec::with_capacity(8 + trak_p.len());
    write_box(&mut trak, b"trak", &trak_p)?;

    let mut moov_p = Vec::with_capacity(800);
    moov_p.extend_from_slice(&build_mvhd_v1(config.timescale, 0, config.track_id.saturating_add(1))?);
    moov_p.extend_from_slice(&trak);
    moov_p.extend_from_slice(&build_mvex(config)?);
    let mut moov = Vec::with_capacity(8 + moov_p.len());
    write_box(&mut moov, b"moov", &moov_p)?;

    let mut out = Vec::with_capacity(ftyp.len() + moov.len());
    out.extend_from_slice(&ftyp);
    out.extend_from_slice(&moov);
    Ok(out)
}

fn build_trun(samples: &[CmafMediaSample], data_offset: i32) -> Result<Vec<u8>, CmafError> {
    let use_cts = samples.iter().any(|s| s.composition_time_offset != 0);
    let version = if use_cts { 1u8 } else { 0u8 };
    let mut flags = TRUN_FLAG_DATA_OFFSET_PRESENT
        | TRUN_FLAG_SAMPLE_DURATION_PRESENT
        | TRUN_FLAG_SAMPLE_SIZE_PRESENT
        | TRUN_FLAG_SAMPLE_FLAGS_PRESENT;
    if use_cts {
        flags |= TRUN_FLAG_SAMPLE_CTS_OFFSET_PRESENT;
    }

    let sample_count = u32::try_from(samples.len()).map_err(|_| {
        CmafError::InvalidConfig("segment sample count exceeds u32".to_string())
    })?;
    let per_sample_bytes = if use_cts { 16 } else { 12 };
    let mut p = Vec::with_capacity(12 + samples.len() * per_sample_bytes);
    write_fullbox_header(&mut p, version, flags);
    p.extend_from_slice(&sample_count.to_be_bytes());
    p.extend_from_slice(&data_offset.to_be_bytes());
    for s in samples {
        let sz = u32::try_from(s.data.len()).map_err(|_| {
            CmafError::InvalidConfig("sample payload exceeds u32".to_string())
        })?;
        let sflags = s.flags_override.unwrap_or(if s.is_sync {
            SAMPLE_FLAG_SYNC
        } else {
            SAMPLE_FLAG_NON_SYNC
        });
        p.extend_from_slice(&s.duration.to_be_bytes());
        p.extend_from_slice(&sz.to_be_bytes());
        p.extend_from_slice(&sflags.to_be_bytes());
        if use_cts {
            p.extend_from_slice(&s.composition_time_offset.to_be_bytes());
        }
    }
    let mut out = Vec::with_capacity(8 + p.len());
    write_box(&mut out, b"trun", &p)?;
    Ok(out)
}

fn build_moof_for_samples(
    sequence_number: u32,
    track_id: u32,
    base_media_decode_time: u64,
    samples: &[CmafMediaSample],
    data_offset: i32,
) -> Result<Vec<u8>, CmafError> {
    let mut mfhd_p = Vec::with_capacity(8);
    write_fullbox_header(&mut mfhd_p, 0, 0);
    mfhd_p.extend_from_slice(&sequence_number.to_be_bytes());
    let mut mfhd = Vec::with_capacity(16);
    write_box(&mut mfhd, b"mfhd", &mfhd_p)?;

    let mut tfhd_p = Vec::with_capacity(8);
    write_fullbox_header(&mut tfhd_p, 0, TFHD_FLAG_DEFAULT_BASE_IS_MOOF);
    tfhd_p.extend_from_slice(&track_id.to_be_bytes());
    let mut tfhd = Vec::with_capacity(16);
    write_box(&mut tfhd, b"tfhd", &tfhd_p)?;

    let mut tfdt_p = Vec::with_capacity(12);
    write_fullbox_header(&mut tfdt_p, 1, 0);
    tfdt_p.extend_from_slice(&base_media_decode_time.to_be_bytes());
    let mut tfdt = Vec::with_capacity(20);
    write_box(&mut tfdt, b"tfdt", &tfdt_p)?;

    let trun = build_trun(samples, data_offset)?;

    let mut traf_p = Vec::with_capacity(tfhd.len() + tfdt.len() + trun.len());
    traf_p.extend_from_slice(&tfhd);
    traf_p.extend_from_slice(&tfdt);
    traf_p.extend_from_slice(&trun);
    let mut traf = Vec::with_capacity(8 + traf_p.len());
    write_box(&mut traf, b"traf", &traf_p)?;

    let mut moof_p = Vec::with_capacity(mfhd.len() + traf.len());
    moof_p.extend_from_slice(&mfhd);
    moof_p.extend_from_slice(&traf);
    let mut moof = Vec::with_capacity(8 + moof_p.len());
    write_box(&mut moof, b"moof", &moof_p)?;
    Ok(moof)
}

/// Build a standards-compliant CMAF media segment (`seg_NNNN.m4s`) with `styp`, `moof` (`mfhd`,
/// `traf` -> `tfhd`, `tfdt` v1, `trun` with exact `data_offset`), and `mdat`.
pub fn build_cmaf_media_segment(
    sequence_number: u32,
    track_id: u32,
    base_media_decode_time: u64,
    samples: &[CmafMediaSample],
) -> Result<Vec<u8>, CmafError> {
    if sequence_number == 0 || track_id == 0 {
        return Err(CmafError::InvalidConfig(
            "sequence_number and track_id must be >= 1".to_string(),
        ));
    }
    if samples.is_empty() {
        return Err(CmafError::InvalidConfig(
            "CMAF media segment requires at least 1 sample".to_string(),
        ));
    }
    let mut mdat_payload_len = 0usize;
    for (idx, s) in samples.iter().enumerate() {
        if s.duration == 0 {
            return Err(CmafError::InvalidConfig(format!(
                "sample[{idx}] has duration=0"
            )));
        }
        if s.data.is_empty() {
            return Err(CmafError::InvalidConfig(format!(
                "sample[{idx}] has empty bitstream payload"
            )));
        }
        mdat_payload_len = mdat_payload_len
            .checked_add(s.data.len())
            .ok_or_else(|| CmafError::InvalidConfig("mdat payload length overflow".to_string()))?;
    }

    let styp = build_ftyp_or_styp(
        b"styp",
        CMAF_BRAND_MSDH,
        0,
        &[CMAF_BRAND_MSDH, CMAF_BRAND_MSIX, CMAF_BRAND_CMFC],
    )?;

    // Pass 1: measure exact `moof` byte size with placeholder `data_offset = 0`
    let probe_moof =
        build_moof_for_samples(sequence_number, track_id, base_media_decode_time, samples, 0)?;
    let mdat_header_len = if mdat_payload_len + 8 <= u32::MAX as usize {
        8usize
    } else {
        16usize
    };
    let exact_data_offset = i32::try_from(probe_moof.len() + mdat_header_len).map_err(|_| {
        CmafError::InvalidConfig("moof size exceeds i32 trun.data_offset".to_string())
    })?;

    // Pass 2: rebuild `moof` with exact `data_offset` pointing to first byte of `mdat` payload
    let moof = build_moof_for_samples(
        sequence_number,
        track_id,
        base_media_decode_time,
        samples,
        exact_data_offset,
    )?;
    debug_assert_eq!(moof.len(), probe_moof.len());

    let mut mdat_payload = Vec::with_capacity(mdat_payload_len);
    for s in samples {
        mdat_payload.extend_from_slice(&s.data);
    }
    let mut mdat = Vec::with_capacity(mdat_header_len + mdat_payload.len());
    write_box(&mut mdat, b"mdat", &mdat_payload)?;

    let mut out = Vec::with_capacity(styp.len() + moof.len() + mdat.len());
    out.extend_from_slice(&styp);
    out.extend_from_slice(&moof);
    out.extend_from_slice(&mdat);
    Ok(out)
}

// ============================================================================
// Recursive ISO-BMFF Box Tree Parser & Fail-Closed CMAF Validator
// ============================================================================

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

fn fourcc_to_string(fourcc: [u8; 4]) -> String {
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

fn find_top_box<'a>(boxes: &'a [IsoBmffBox], fourcc: &[u8; 4], context: &str) -> Result<&'a IsoBmffBox, CmafError> {
    boxes
        .iter()
        .find(|b| &b.fourcc == fourcc)
        .ok_or_else(|| CmafError::MissingRequiredBox {
            context: context.to_string(),
            fourcc: fourcc_to_string(*fourcc),
        })
}

fn find_child_req<'a>(parent: &'a IsoBmffBox, fourcc: &[u8; 4]) -> Result<&'a IsoBmffBox, CmafError> {
    parent
        .find_child(fourcc)
        .ok_or_else(|| CmafError::MissingRequiredBox {
            context: parent.fourcc_str(),
            fourcc: fourcc_to_string(*fourcc),
        })
}

fn parse_brand_box(box_node: &IsoBmffBox, bytes: &[u8]) -> Result<([u8; 4], u32, Vec<[u8; 4]>), CmafError> {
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

fn parse_mdcv_box(box_node: &IsoBmffBox, bytes: &[u8]) -> Result<MasteringDisplayColorVolume, CmafError> {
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

fn count_boxes(boxes: &[IsoBmffBox]) -> usize {
    boxes.iter().map(|b| 1 + count_boxes(&b.children)).sum()
}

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
            let v = u32::from_be_bytes([trun_p[cur], trun_p[cur + 1], trun_p[cur + 2], trun_p[cur + 3]]);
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
            let v = u32::from_be_bytes([trun_p[cur], trun_p[cur + 1], trun_p[cur + 2], trun_p[cur + 3]]);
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
            let v = u32::from_be_bytes([trun_p[cur], trun_p[cur + 1], trun_p[cur + 2], trun_p[cur + 3]]);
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
    if resolved_data_pos != mdat_start || resolved_data_pos + i128::from(total_sample_bytes) > mdat_end {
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

// ============================================================================
// Real AV1 / HEVC / FFV1 Master Encoder Bridge (`ffmpeg`)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VideoCodecProfile {
    /// SVT-AV1 (`libsvtav1`): 10-bit PQ HDR10 master or SDR trim.
    Av1Svt,
    /// Reference AOM AV1 (`libaom-av1`): 10-bit PQ HDR10 master or SDR trim.
    Av1Aom,
    /// x265 HEVC (`libx265`): Main10 PQ (`-tag:v hvc1`, `master-display`, `max-cll`) or Main SDR.
    HevcX265,
    /// Lossless archival FFV1 level 3 (`ffv1`, `-level 3 -slicecrc 1`) in Matroska (`.mkv`).
    Ffv1ArchivalMatroska,
    /// Lossless archival FFV1 level 3 (`ffv1`, `-level 3 -slicecrc 1`) in QuickTime MOV (`.mov`).
    Ffv1ArchivalMov,
}

impl VideoCodecProfile {
    pub fn ffmpeg_encoder_name(self) -> &'static str {
        match self {
            Self::Av1Svt => "libsvtav1",
            Self::Av1Aom => "libaom-av1",
            Self::HevcX265 => "libx265",
            Self::Ffv1ArchivalMatroska | Self::Ffv1ArchivalMov => "ffv1",
        }
    }

    pub fn is_lossless_archival(self) -> bool {
        matches!(self, Self::Ffv1ArchivalMatroska | Self::Ffv1ArchivalMov)
    }

    pub fn default_extension(self) -> &'static str {
        match self {
            Self::Av1Svt | Self::Av1Aom | Self::HevcX265 => "mp4",
            Self::Ffv1ArchivalMatroska => "mkv",
            Self::Ffv1ArchivalMov => "mov",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InputLinearPrimaries {
    LinearBt709,
    LinearBt2020,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Ffv1PixelFormat {
    Gbrp16Le,
    Yuv422P10Le,
    Yuv420P10Le,
}

impl Ffv1PixelFormat {
    pub fn as_ffmpeg_pix_fmt(self) -> &'static str {
        match self {
            Self::Gbrp16Le => "gbrp16le",
            Self::Yuv422P10Le => "yuv422p10le",
            Self::Yuv420P10Le => "yuv420p10le",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FfmpegEncodeRequest {
    pub input_pattern: PathBuf,
    pub output_path: PathBuf,
    pub start_number: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub codec: VideoCodecProfile,
    pub transfer: ColorGradingTransfer,
    pub use_10bit: bool,
    pub crf: Option<u8>,
    pub preset: Option<String>,
    pub gop_frames: Option<u32>,
    pub mdcv: Option<MasteringDisplayColorVolume>,
    pub clli: Option<ContentLightLevelInfo>,
    pub ffv1_slices: u32,
    pub ffv1_pixel_format: Ffv1PixelFormat,
    pub input_linear_primaries: InputLinearPrimaries,
}

impl FfmpegEncodeRequest {
    pub fn new(
        input_pattern: PathBuf,
        output_path: PathBuf,
        codec: VideoCodecProfile,
        transfer: ColorGradingTransfer,
    ) -> Self {
        let is_hdr = transfer.is_hdr();
        Self {
            input_pattern,
            output_path,
            start_number: 0,
            fps_num: 24,
            fps_den: 1,
            width: None,
            height: None,
            codec,
            transfer,
            use_10bit: is_hdr || matches!(codec, VideoCodecProfile::Av1Svt | VideoCodecProfile::Av1Aom),
            crf: None,
            preset: None,
            gop_frames: None,
            mdcv: if transfer == ColorGradingTransfer::Hdr10Pq {
                Some(MasteringDisplayColorVolume::display_p3_d65_1000nit())
            } else {
                None
            },
            clli: if transfer == ColorGradingTransfer::Hdr10Pq {
                Some(ContentLightLevelInfo::hdr10_1000_400())
            } else {
                None
            },
            ffv1_slices: 24,
            ffv1_pixel_format: Ffv1PixelFormat::Gbrp16Le,
            input_linear_primaries: InputLinearPrimaries::LinearBt709,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EncoderErrorCode {
    FfmpegNotFound,
    ConfiguredFfmpegBinMissing,
    CodecNotSupported,
    InvalidInputSequence,
    InvalidEncodeConfig,
    ProcessSpawnFailed,
    ProcessFailed,
    MissingOrEmptyOutput,
}

/// Fail-closed structured diagnostic emitted when `ffmpeg`, a requested codec, or an EXR
/// sequence fails verification or execution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncoderDiagnostic {
    pub code: EncoderErrorCode,
    pub message: String,
    pub ffmpeg_bin: Option<String>,
    pub requested_codec: VideoCodecProfile,
    pub encoder_name: String,
    pub exit_code: Option<i32>,
    pub stderr_tail: String,
    pub remediation: String,
}

impl fmt::Display for EncoderDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{:?}] {} (codec={:?}, encoder={}) — {}",
            self.code, self.message, self.requested_codec, self.encoder_name, self.remediation
        )
    }
}

impl std::error::Error for EncoderDiagnostic {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FfmpegEncodeResult {
    pub ffmpeg_bin: PathBuf,
    pub codec: VideoCodecProfile,
    pub encoder_name: String,
    pub transfer: ColorGradingTransfer,
    pub output_path: PathBuf,
    pub output_bytes: u64,
    pub output_blake3: String,
    pub cli_args: Vec<String>,
}

fn diag(
    code: EncoderErrorCode,
    req_codec: VideoCodecProfile,
    ffmpeg_bin: Option<&Path>,
    exit_code: Option<i32>,
    message: impl Into<String>,
    stderr_tail: impl Into<String>,
    remediation: impl Into<String>,
) -> EncoderDiagnostic {
    EncoderDiagnostic {
        code,
        message: message.into(),
        ffmpeg_bin: ffmpeg_bin.map(|p| p.to_string_lossy().to_string()),
        requested_codec: req_codec,
        encoder_name: req_codec.ffmpeg_encoder_name().to_string(),
        exit_code,
        stderr_tail: stderr_tail.into(),
        remediation: remediation.into(),
    }
}

/// Resolve the `ffmpeg` binary from an explicit override (`SYNTH_FFMPEG_BIN`) or `PATH`,
/// failing closed with [`EncoderDiagnostic`] if absent.
pub fn resolve_ffmpeg_binary(
    explicit_override: Option<&OsStr>,
    path_env: Option<&OsStr>,
    requested_codec: VideoCodecProfile,
) -> Result<PathBuf, EncoderDiagnostic> {
    if let Some(raw) = explicit_override {
        if !raw.is_empty() {
            let p = PathBuf::from(raw);
            if p.is_file() {
                return Ok(p);
            }
            return Err(diag(
                EncoderErrorCode::ConfiguredFfmpegBinMissing,
                requested_codec,
                Some(&p),
                None,
                format!(
                    "SYNTH_FFMPEG_BIN points to missing binary `{}`",
                    p.display()
                ),
                String::new(),
                "Set SYNTH_FFMPEG_BIN to a valid ffmpeg executable or unset it to search PATH.",
            ));
        }
    }

    if let Some(path_val) = path_env {
        let candidates: &[&str] = if cfg!(windows) {
            &["ffmpeg.exe", "ffmpeg"]
        } else {
            &["ffmpeg"]
        };
        for dir in std::env::split_paths(path_val) {
            for bin_name in candidates {
                let candidate = dir.join(bin_name);
                if candidate.is_file() {
                    return Ok(candidate);
                }
            }
        }
    }

    Err(diag(
        EncoderErrorCode::FfmpegNotFound,
        requested_codec,
        None,
        None,
        "ffmpeg executable not found on PATH or SYNTH_FFMPEG_BIN".to_string(),
        String::new(),
        format!(
            "Install ffmpeg compiled with `{}` or set SYNTH_FFMPEG_BIN=/path/to/ffmpeg.",
            requested_codec.ffmpeg_encoder_name()
        ),
    ))
}

/// Discover `ffmpeg` from `SYNTH_FFMPEG_BIN` or `PATH`.
pub fn discover_ffmpeg_binary(requested_codec: VideoCodecProfile) -> Result<PathBuf, EncoderDiagnostic> {
    let env_bin = std::env::var_os("SYNTH_FFMPEG_BIN");
    let path_env = std::env::var_os("PATH");
    resolve_ffmpeg_binary(env_bin.as_deref(), path_env.as_deref(), requested_codec)
}

fn build_color_filter_and_flags(req: &FfmpegEncodeRequest) -> (String, Vec<String>) {
    let in_prim = match req.input_linear_primaries {
        InputLinearPrimaries::LinearBt709 => "bt709",
        InputLinearPrimaries::LinearBt2020 => "bt2020",
    };
    let in_mat = in_prim;
    let target_pix = if req.codec.is_lossless_archival() {
        req.ffv1_pixel_format.as_ffmpeg_pix_fmt()
    } else if req.use_10bit {
        "yuv420p10le"
    } else {
        "yuv420p"
    };

    let mut scale_prefix = String::new();
    if let (Some(w), Some(h)) = (req.width, req.height) {
        let _ = write!(&mut scale_prefix, "scale={w}:{h}:flags=lanczos,");
    }

    match req.transfer {
        ColorGradingTransfer::Hdr10Pq => {
            let vf = format!(
                "{scale_prefix}zscale=tin=linear:t=smpte2084:pin={in_prim}:p=bt2020:min={in_mat}:m=bt2020nc:rin=full:r=limited:npl=1000,format={target_pix}"
            );
            let flags = vec![
                "-color_primaries".into(),
                "bt2020".into(),
                "-color_trc".into(),
                "smpte2084".into(),
                "-colorspace".into(),
                "bt2020nc".into(),
                "-color_range".into(),
                "tv".into(),
            ];
            (vf, flags)
        }
        ColorGradingTransfer::HlgBt2100 => {
            let vf = format!(
                "{scale_prefix}zscale=tin=linear:t=arib-std-b67:pin={in_prim}:p=bt2020:min={in_mat}:m=bt2020nc:rin=full:r=limited:npl=1000,format={target_pix}"
            );
            let flags = vec![
                "-color_primaries".into(),
                "bt2020".into(),
                "-color_trc".into(),
                "arib-std-b67".into(),
                "-colorspace".into(),
                "bt2020nc".into(),
                "-color_range".into(),
                "tv".into(),
            ];
            (vf, flags)
        }
        ColorGradingTransfer::SdrBt709 => {
            let vf = format!(
                "{scale_prefix}zscale=tin=linear:t=linear:pin={in_prim}:p=bt709:min={in_mat}:m=bt709:npl=100,format=gbrpf32le,tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=limited,format={target_pix}"
            );
            let flags = vec![
                "-color_primaries".into(),
                "bt709".into(),
                "-color_trc".into(),
                "bt709".into(),
                "-colorspace".into(),
                "bt709".into(),
                "-color_range".into(),
                "tv".into(),
            ];
            (vf, flags)
        }
    }
}

/// Build the deterministic `ffmpeg` CLI argument vector for AV1 (`libsvtav1` / `libaom-av1`),
/// HEVC (`libx265`), or lossless archival FFV1 (`ffv1` level 3 CRC-per-slice).
pub fn build_ffmpeg_encode_args(req: &FfmpegEncodeRequest) -> Result<Vec<String>, EncoderDiagnostic> {
    if req.fps_num == 0 || req.fps_den == 0 {
        return Err(diag(
            EncoderErrorCode::InvalidEncodeConfig,
            req.codec,
            None,
            None,
            format!("invalid framerate {}/{}", req.fps_num, req.fps_den),
            String::new(),
            "Specify non-zero fps_num and fps_den.",
        ));
    }
    if req.transfer.is_hdr() && !req.use_10bit && !req.codec.is_lossless_archival() {
        return Err(diag(
            EncoderErrorCode::InvalidEncodeConfig,
            req.codec,
            None,
            None,
            "HDR10 PQ / HLG requires 10-bit pixel format (`use_10bit = true`)".to_string(),
            String::new(),
            "Enable `use_10bit = true` for HDR10 PQ or HLG output.",
        ));
    }
    if let (Some(w), Some(h)) = (req.width, req.height) {
        if w == 0 || h == 0 || (!req.codec.is_lossless_archival() && (w % 2 != 0 || h % 2 != 0)) {
            return Err(diag(
                EncoderErrorCode::InvalidEncodeConfig,
                req.codec,
                None,
                None,
                format!("invalid 4:2:0 target dimensions {w}x{h}"),
                String::new(),
                "Use non-zero even width and height for 4:2:0 video profiles.",
            ));
        }
    }

    let mdcv = req.mdcv.unwrap_or_else(MasteringDisplayColorVolume::display_p3_d65_1000nit);
    let clli = req.clli.unwrap_or_else(ContentLightLevelInfo::hdr10_1000_400);
    if let Err(e) = mdcv.validate() {
        return Err(diag(
            EncoderErrorCode::InvalidEncodeConfig,
            req.codec,
            None,
            None,
            e.to_string(),
            String::new(),
            "Provide valid SMPTE ST 2086 mastering display parameters.",
        ));
    }
    if let Err(e) = clli.validate() {
        return Err(diag(
            EncoderErrorCode::InvalidEncodeConfig,
            req.codec,
            None,
            None,
            e.to_string(),
            String::new(),
            "Provide valid MaxCLL / MaxFALL parameters (MaxFALL <= MaxCLL).",
        ));
    }

    let default_gop = ((req.fps_num * 2) / req.fps_den).max(1);
    let gop = req.gop_frames.unwrap_or(default_gop).max(1);
    let fps_expr = if req.fps_den == 1 {
        req.fps_num.to_string()
    } else {
        format!("{}/{}", req.fps_num, req.fps_den)
    };
    let (vf, color_flags) = build_color_filter_and_flags(req);
    let input_str = req.input_pattern.to_string_lossy().to_string();
    let is_pattern = input_str.contains('%');

    let mut args = vec![
        "-y".to_string(),
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-f".to_string(),
        "image2".to_string(),
        "-framerate".to_string(),
        fps_expr,
    ];
    if is_pattern {
        args.push("-start_number".to_string());
        args.push(req.start_number.to_string());
    }
    args.push("-apply_trc".to_string());
    args.push("linear".to_string());
    args.push("-i".to_string());
    args.push(input_str);
    args.push("-vf".to_string());
    args.push(vf);

    match req.codec {
        VideoCodecProfile::Av1Svt => {
            let pix_fmt = if req.use_10bit { "yuv420p10le" } else { "yuv420p" };
            let preset = req.preset.as_deref().unwrap_or("4");
            let crf = req.crf.unwrap_or(22);
            let svt_params = match req.transfer {
                ColorGradingTransfer::Hdr10Pq => format!(
                    "enable-hdr=1:color-primaries=9:transfer-characteristics=16:matrix-coefficients=9:color-range=0:mastering-display={}:content-light={}:scd=0:keyint={gop}",
                    mdcv.to_svtav1_master_display_arg(),
                    clli.to_svtav1_content_light_arg()
                ),
                ColorGradingTransfer::HlgBt2100 => format!(
                    "enable-hdr=1:color-primaries=9:transfer-characteristics=18:matrix-coefficients=9:color-range=0:scd=0:keyint={gop}"
                ),
                ColorGradingTransfer::SdrBt709 => format!(
                    "color-primaries=1:transfer-characteristics=1:matrix-coefficients=1:color-range=0:scd=0:keyint={gop}"
                ),
            };
            args.extend([
                "-c:v".into(),
                "libsvtav1".into(),
                "-pix_fmt".into(),
                pix_fmt.into(),
                "-preset".into(),
                preset.into(),
                "-crf".into(),
                crf.to_string(),
                "-g".into(),
                gop.to_string(),
                "-svtav1-params".into(),
                svt_params,
            ]);
            args.extend(color_flags);
        }
        VideoCodecProfile::Av1Aom => {
            let pix_fmt = if req.use_10bit { "yuv420p10le" } else { "yuv420p" };
            let cpu_used = req.preset.as_deref().unwrap_or("4");
            let crf = req.crf.unwrap_or(22);
            args.extend([
                "-c:v".into(),
                "libaom-av1".into(),
                "-pix_fmt".into(),
                pix_fmt.into(),
                "-cpu-used".into(),
                cpu_used.into(),
                "-crf".into(),
                crf.to_string(),
                "-b:v".into(),
                "0".into(),
                "-g".into(),
                gop.to_string(),
                "-keyint_min".into(),
                gop.to_string(),
                "-row-mt".into(),
                "1".into(),
            ]);
            args.extend(color_flags);
        }
        VideoCodecProfile::HevcX265 => {
            let is_10 = req.use_10bit;
            let pix_fmt = if is_10 { "yuv420p10le" } else { "yuv420p" };
            let profile = if is_10 { "main10" } else { "main" };
            let preset = req.preset.as_deref().unwrap_or("medium");
            let crf = req.crf.unwrap_or(18);
            let x265_params = match req.transfer {
                ColorGradingTransfer::Hdr10Pq => format!(
                    "hdr10=1:hdr10-opt=1:repeat-headers=1:scenecut=0:open-gop=0:keyint={gop}:min-keyint={gop}:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:range=limited:master-display={}:max-cll={}",
                    mdcv.to_x265_master_display_arg(),
                    clli.to_x265_max_cll_arg()
                ),
                ColorGradingTransfer::HlgBt2100 => format!(
                    "repeat-headers=1:scenecut=0:open-gop=0:keyint={gop}:min-keyint={gop}:colorprim=bt2020:transfer=arib-std-b67:colormatrix=bt2020nc:range=limited"
                ),
                ColorGradingTransfer::SdrBt709 => format!(
                    "repeat-headers=1:scenecut=0:open-gop=0:keyint={gop}:min-keyint={gop}:colorprim=bt709:transfer=bt709:colormatrix=bt709:range=limited"
                ),
            };
            args.extend([
                "-c:v".into(),
                "libx265".into(),
                "-profile:v".into(),
                profile.into(),
                "-pix_fmt".into(),
                pix_fmt.into(),
                "-preset".into(),
                preset.into(),
                "-crf".into(),
                crf.to_string(),
                "-tag:v".into(),
                "hvc1".into(),
                "-x265-params".into(),
                x265_params,
            ]);
            args.extend(color_flags);
        }
        VideoCodecProfile::Ffv1ArchivalMatroska | VideoCodecProfile::Ffv1ArchivalMov => {
            let slices = req.ffv1_slices.max(4);
            args.extend([
                "-c:v".into(),
                "ffv1".into(),
                "-level".into(),
                "3".into(),
                "-coder".into(),
                "1".into(),
                "-context".into(),
                "1".into(),
                "-g".into(),
                "1".into(),
                "-slices".into(),
                slices.to_string(),
                "-slicecrc".into(),
                "1".into(),
                "-pix_fmt".into(),
                req.ffv1_pixel_format.as_ffmpeg_pix_fmt().into(),
            ]);
            args.extend(color_flags);
            if req.codec == VideoCodecProfile::Ffv1ArchivalMatroska {
                args.extend(["-f".into(), "matroska".into()]);
            } else {
                args.extend(["-f".into(), "mov".into()]);
            }
        }
    }

    if matches!(
        req.codec,
        VideoCodecProfile::Av1Svt | VideoCodecProfile::Av1Aom | VideoCodecProfile::HevcX265
    ) {
        if let Some(ext) = req.output_path.extension().and_then(OsStr::to_str) {
            if ext.eq_ignore_ascii_case("mp4") || ext.eq_ignore_ascii_case("m4s") {
                args.extend(["-movflags".into(), "+cmaf+frag_keyframe+empty_moov".into()]);
            }
        }
    }

    args.push(req.output_path.to_string_lossy().to_string());
    Ok(args)
}

fn validate_exr_sequence_inputs(req: &FfmpegEncodeRequest) -> Result<(), EncoderDiagnostic> {
    let pat = req.input_pattern.to_string_lossy();
    let sample_path = if pat.contains('%') {
        // Resolve the start_number candidate or scan parent directory for `.exr` frames
        let expanded = expand_printf_frame_path(&pat, req.start_number);
        if expanded.is_file() {
            expanded
        } else if let Some(parent) = req.input_pattern.parent() {
            let first_exr = fs::read_dir(parent)
                .ok()
                .and_then(|rd| {
                    rd.filter_map(Result::ok)
                        .map(|e| e.path())
                        .find(|p| {
                            p.extension()
                                .and_then(OsStr::to_str)
                                .map(|e| e.eq_ignore_ascii_case("exr"))
                                .unwrap_or(false)
                        })
                });
            first_exr.ok_or_else(|| {
                diag(
                    EncoderErrorCode::InvalidInputSequence,
                    req.codec,
                    None,
                    None,
                    format!("no OpenEXR input frames found matching `{pat}`"),
                    String::new(),
                    "Export EXR frames via studio_previs / openexr2 before encoding.",
                )
            })?
        } else {
            return Err(diag(
                EncoderErrorCode::InvalidInputSequence,
                req.codec,
                None,
                None,
                format!("EXR sequence pattern `{pat}` cannot be resolved"),
                String::new(),
                "Provide a valid EXR sequence path or printf pattern.",
            ));
        }
    } else if req.input_pattern.is_file() {
        req.input_pattern.clone()
    } else {
        return Err(diag(
            EncoderErrorCode::InvalidInputSequence,
            req.codec,
            None,
            None,
            format!("input EXR path does not exist: `{}`", req.input_pattern.display()),
            String::new(),
            "Verify the EXR frame path before calling encode_exr_sequence_with_ffmpeg.",
        ));
    };

    let bytes = fs::read(&sample_path).map_err(|e| {
        diag(
            EncoderErrorCode::InvalidInputSequence,
            req.codec,
            None,
            None,
            format!("failed reading EXR frame `{}`: {e}", sample_path.display()),
            String::new(),
            "Ensure the input EXR frame is readable.",
        )
    })?;
    if bytes.len() < 8 || bytes[0..4] != OPENEXR_MAGIC {
        return Err(diag(
            EncoderErrorCode::InvalidInputSequence,
            req.codec,
            None,
            None,
            format!(
                "input `{}` is not a valid OpenEXR binary (missing magic 0x762F3101)",
                sample_path.display()
            ),
            String::new(),
            "Supply authentic OpenEXR 2.0 frames.",
        ));
    }
    Ok(())
}

fn expand_printf_frame_path(pattern: &str, index: u32) -> PathBuf {
    if let Some(pct) = pattern.find('%') {
        if let Some(rel_d) = pattern[pct..].find('d') {
            let spec = &pattern[pct + 1..pct + rel_d];
            let width = spec
                .trim_start_matches('0')
                .parse::<usize>()
                .unwrap_or(0);
            let formatted = if width > 0 {
                format!("{index:0width$}")
            } else {
                index.to_string()
            };
            let mut out = String::with_capacity(pattern.len());
            out.push_str(&pattern[..pct]);
            out.push_str(&formatted);
            out.push_str(&pattern[pct + rel_d + 1..]);
            return PathBuf::from(out);
        }
    }
    PathBuf::from(pattern)
}

/// Probe `ffmpeg -hide_banner -encoders` and return the supported encoder table.
pub fn probe_ffmpeg_encoders(
    ffmpeg_bin: &Path,
    requested_codec: VideoCodecProfile,
) -> Result<String, EncoderDiagnostic> {
    let out = Command::new(ffmpeg_bin)
        .args(["-hide_banner", "-encoders"])
        .output()
        .map_err(|e| {
            diag(
                EncoderErrorCode::ProcessSpawnFailed,
                requested_codec,
                Some(ffmpeg_bin),
                None,
                format!("failed spawning `{}` -encoders: {e}", ffmpeg_bin.display()),
                String::new(),
                "Verify ffmpeg executable permissions.",
            )
        })?;
    if !out.status.success() {
        return Err(diag(
            EncoderErrorCode::ProcessFailed,
            requested_codec,
            Some(ffmpeg_bin),
            out.status.code(),
            "ffmpeg -encoders returned non-zero status".to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
            "Verify ffmpeg installation integrity.",
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Execute `ffmpeg` to encode an OpenEXR sequence into AV1, HEVC Main10, or lossless FFV1.
/// Fails closed with [`EncoderDiagnostic`] if `ffmpeg`, the codec, or the EXR frames are missing;
/// never fabricates placeholder bitstream bytes.
pub fn encode_exr_sequence_with_ffmpeg(
    req: &FfmpegEncodeRequest,
) -> Result<FfmpegEncodeResult, EncoderDiagnostic> {
    validate_exr_sequence_inputs(req)?;
    let cli_args = build_ffmpeg_encode_args(req)?;
    let ffmpeg_bin = discover_ffmpeg_binary(req.codec)?;

    let encoders_list = probe_ffmpeg_encoders(&ffmpeg_bin, req.codec)?;
    let enc_name = req.codec.ffmpeg_encoder_name();
    let has_encoder = encoders_list
        .lines()
        .any(|line| line.split_whitespace().any(|tok| tok == enc_name));
    if !has_encoder {
        return Err(diag(
            EncoderErrorCode::CodecNotSupported,
            req.codec,
            Some(&ffmpeg_bin),
            None,
            format!("ffmpeg at `{}` lacks encoder `{enc_name}`", ffmpeg_bin.display()),
            String::new(),
            format!("Install an ffmpeg build compiled with `--enable-{enc_name}`."),
        ));
    }

    if let Some(parent) = req.output_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                diag(
                    EncoderErrorCode::InvalidEncodeConfig,
                    req.codec,
                    Some(&ffmpeg_bin),
                    None,
                    format!("failed creating output directory `{}`: {e}", parent.display()),
                    String::new(),
                    "Ensure output directory is writable.",
                )
            })?;
        }
    }

    let output = Command::new(&ffmpeg_bin)
        .args(&cli_args)
        .output()
        .map_err(|e| {
            diag(
                EncoderErrorCode::ProcessSpawnFailed,
                req.codec,
                Some(&ffmpeg_bin),
                None,
                format!("failed spawning ffmpeg: {e}"),
                String::new(),
                "Check OS permissions and ffmpeg binary path.",
            )
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail = stderr
            .lines()
            .rev()
            .take(12)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        return Err(diag(
            EncoderErrorCode::ProcessFailed,
            req.codec,
            Some(&ffmpeg_bin),
            output.status.code(),
            format!("ffmpeg exited with status {:?}", output.status.code()),
            tail,
            "Inspect stderr_tail and verify EXR pixel format / zimg support in ffmpeg.",
        ));
    }

    let encoded_bytes = fs::read(&req.output_path).map_err(|e| {
        diag(
            EncoderErrorCode::MissingOrEmptyOutput,
            req.codec,
            Some(&ffmpeg_bin),
            output.status.code(),
            format!(
                "ffmpeg succeeded but output `{}` is unreadable: {e}",
                req.output_path.display()
            ),
            String::new(),
            "Verify disk space and output path permissions.",
        )
    })?;
    if encoded_bytes.is_empty() {
        return Err(diag(
            EncoderErrorCode::MissingOrEmptyOutput,
            req.codec,
            Some(&ffmpeg_bin),
            output.status.code(),
            format!(
                "ffmpeg produced zero-byte output at `{}`",
                req.output_path.display()
            ),
            String::new(),
            "Check input EXR sequence duration and encoder settings.",
        ));
    }

    let output_blake3 = blake3::hash(&encoded_bytes).to_hex().to_string();
    Ok(FfmpegEncodeResult {
        ffmpeg_bin,
        codec: req.codec,
        encoder_name: enc_name.to_string(),
        transfer: req.transfer,
        output_path: req.output_path.clone(),
        output_bytes: encoded_bytes.len() as u64,
        output_blake3,
        cli_args,
    })
}

// ============================================================================
// Standards-Compliant HLS v7 & MPEG-DASH ABR Manifest Generators
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmafAbrSegmentRef {
    pub sequence_number: u32,
    pub uri: String,
    pub duration_ticks: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmafAbrVariant {
    pub id: String,
    pub width: u16,
    pub height: u16,
    pub frame_rate_num: u32,
    pub frame_rate_den: u32,
    pub timescale: u32,
    pub bandwidth_bps: u64,
    pub average_bandwidth_bps: u64,
    pub codecs: String,
    pub transfer: ColorGradingTransfer,
    pub init_uri: String,
    pub media_template: String,
    pub variant_playlist_uri: String,
    pub segments: Vec<CmafAbrSegmentRef>,
}

impl CmafAbrVariant {
    pub fn from_track_config(
        id: impl Into<String>,
        track: &CmafTrackConfig,
        frame_rate_num: u32,
        frame_rate_den: u32,
        bandwidth_bps: u64,
        average_bandwidth_bps: u64,
        flat_layout: bool,
        segments: Vec<CmafAbrSegmentRef>,
    ) -> Self {
        let id = id.into();
        let (init_uri, media_template) = if flat_layout {
            ("init.mp4".to_string(), "seg_$Number%04d$.m4s".to_string())
        } else {
            (
                format!("{id}/init.mp4"),
                format!("{id}/seg_$Number%04d$.m4s"),
            )
        };
        let variant_playlist_uri = format!("variant_{id}.m3u8");
        Self {
            id,
            width: track.width,
            height: track.height,
            frame_rate_num: frame_rate_num.max(1),
            frame_rate_den: frame_rate_den.max(1),
            timescale: track.timescale.max(1),
            bandwidth_bps,
            average_bandwidth_bps,
            codecs: track.codec.rfc6381_codec_string(&track.color),
            transfer: track.color.transfer_enum(),
            init_uri,
            media_template,
            variant_playlist_uri,
            segments,
        }
    }

    pub fn fps_f64(&self) -> f64 {
        f64::from(self.frame_rate_num) / f64::from(self.frame_rate_den.max(1))
    }

    pub fn total_duration_seconds(&self) -> f64 {
        let ticks: u64 = self.segments.iter().map(|s| s.duration_ticks).sum();
        (ticks as f64) / f64::from(self.timescale.max(1))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmafAbrManifestBundle {
    pub master_m3u8: String,
    pub variant_playlists: BTreeMap<String, String>,
    pub manifest_mpd: String,
}

fn validate_abr_variants(variants: &[CmafAbrVariant]) -> Result<(), CmafError> {
    if variants.is_empty() {
        return Err(CmafError::InvalidConfig(
            "ABR manifest requires at least 1 variant".to_string(),
        ));
    }
    let mut seen_ids = BTreeSet::new();
    let mut seen_playlists = BTreeSet::new();
    for v in variants {
        if v.id.trim().is_empty() || !seen_ids.insert(v.id.as_str()) {
            return Err(CmafError::InvalidConfig(format!(
                "duplicate or empty ABR variant id `{}`",
                v.id
            )));
        }
        if v.variant_playlist_uri.trim().is_empty()
            || !seen_playlists.insert(v.variant_playlist_uri.as_str())
        {
            return Err(CmafError::InvalidConfig(format!(
                "duplicate or empty variant_playlist_uri `{}`",
                v.variant_playlist_uri
            )));
        }
        if v.width == 0
            || v.height == 0
            || v.frame_rate_num == 0
            || v.frame_rate_den == 0
            || v.timescale == 0
            || v.bandwidth_bps == 0
        {
            return Err(CmafError::InvalidConfig(format!(
                "variant `{}` has zero dimension, framerate, timescale, or bandwidth",
                v.id
            )));
        }
        if v.codecs.trim().is_empty() || v.init_uri.trim().is_empty() || v.segments.is_empty() {
            return Err(CmafError::InvalidConfig(format!(
                "variant `{}` missing codecs, init_uri, or segments",
                v.id
            )));
        }
        for seg in &v.segments {
            if seg.duration_ticks == 0 || seg.uri.trim().is_empty() {
                return Err(CmafError::InvalidConfig(format!(
                    "variant `{}` segment {} has zero duration or empty URI",
                    v.id, seg.sequence_number
                )));
            }
        }
    }
    Ok(())
}

/// Build an RFC 8216 HLS v7 multivariant playlist (`master.m3u8`) referencing each variant's
/// `variant_*.m3u8`, resolution, bandwidth, frame rate, `CODECS`, and `VIDEO-RANGE=PQ|HLG|SDR`.
pub fn build_hls_v7_master_playlist(variants: &[CmafAbrVariant]) -> Result<String, CmafError> {
    validate_abr_variants(variants)?;
    let mut out = String::from(
        "#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-INDEPENDENT-SEGMENTS\n",
    );
    for v in variants {
        let avg_bw = v.average_bandwidth_bps.min(v.bandwidth_bps).max(1);
        let _ = writeln!(
            &mut out,
            "#EXT-X-STREAM-INF:BANDWIDTH={},AVERAGE-BANDWIDTH={},RESOLUTION={}x{},FRAME-RATE={:.3},CODECS=\"{}\",VIDEO-RANGE={}",
            v.bandwidth_bps,
            avg_bw,
            v.width,
            v.height,
            v.fps_f64(),
            v.codecs,
            v.transfer.hls_video_range()
        );
        let _ = writeln!(&mut out, "{}", v.variant_playlist_uri);
    }
    Ok(out)
}

/// Build an RFC 8216 HLS v7 media playlist (`variant_*.m3u8`) referencing `EXT-X-MAP` (`init.mp4`)
/// and exact `seg_*.m4s` segment URIs.
pub fn build_hls_v7_variant_playlist(variant: &CmafAbrVariant) -> Result<String, CmafError> {
    validate_abr_variants(std::slice::from_ref(variant))?;
    let max_secs = variant
        .segments
        .iter()
        .map(|s| (s.duration_ticks as f64) / f64::from(variant.timescale))
        .fold(0.0f64, f64::max);
    let target_dur = max_secs.ceil().max(1.0) as u64;
    let first_seq = variant.segments.first().map(|s| s.sequence_number).unwrap_or(1);

    let mut out = String::new();
    let _ = writeln!(&mut out, "#EXTM3U");
    let _ = writeln!(&mut out, "#EXT-X-VERSION:7");
    let _ = writeln!(&mut out, "#EXT-X-TARGETDURATION:{target_dur}");
    let _ = writeln!(&mut out, "#EXT-X-MEDIA-SEQUENCE:{first_seq}");
    let _ = writeln!(&mut out, "#EXT-X-PLAYLIST-TYPE:VOD");
    let _ = writeln!(&mut out, "#EXT-X-INDEPENDENT-SEGMENTS");
    let _ = writeln!(&mut out, "#EXT-X-MAP:URI=\"{}\"", variant.init_uri);

    for seg in &variant.segments {
        let dur_sec = (seg.duration_ticks as f64) / f64::from(variant.timescale);
        let _ = writeln!(&mut out, "#EXTINF:{dur_sec:.6},");
        let _ = writeln!(&mut out, "{}", seg.uri);
    }
    let _ = writeln!(&mut out, "#EXT-X-ENDLIST");
    Ok(out)
}

fn xml_escape_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn format_iso8601_duration(total_seconds: f64) -> String {
    let clamped = total_seconds.max(0.0);
    let hours = (clamped / 3600.0).floor() as u64;
    let rem_h = clamped - (hours as f64) * 3600.0;
    let mins = (rem_h / 60.0).floor() as u64;
    let secs = rem_h - (mins as f64) * 60.0;
    if hours > 0 {
        format!("PT{hours}H{mins}M{secs:.3}S")
    } else if mins > 0 {
        format!("PT{mins}M{secs:.3}S")
    } else {
        format!("PT{secs:.3}S")
    }
}

/// Build an ISO/IEC 23009-1 + CMAF (ISO/IEC 23000-19) MPEG-DASH MPD (`manifest.mpd`) grouping
/// HDR10 PQ, HLG, and SDR BT.709 variants into distinct `AdaptationSet` elements with CICP color
/// descriptors and `SegmentTemplate` + `SegmentTimeline`.
pub fn build_dash_cmaf_mpd(variants: &[CmafAbrVariant]) -> Result<String, CmafError> {
    validate_abr_variants(variants)?;
    let max_duration_sec = variants
        .iter()
        .map(CmafAbrVariant::total_duration_seconds)
        .fold(0.0f64, f64::max);

    let mut groups: BTreeMap<u8, Vec<&CmafAbrVariant>> = BTreeMap::new();
    for v in variants {
        let key = match v.transfer {
            ColorGradingTransfer::Hdr10Pq => 0,
            ColorGradingTransfer::HlgBt2100 => 1,
            ColorGradingTransfer::SdrBt709 => 2,
        };
        groups.entry(key).or_default().push(v);
    }

    let mut out = String::new();
    let _ = writeln!(&mut out, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>");
    let _ = writeln!(
        &mut out,
        "<MPD xmlns=\"urn:mpeg:dash:schema:mpd:2011\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"urn:mpeg:dash:schema:mpd:2011 DASH-MPD.xsd\" profiles=\"urn:mpeg:dash:profile:isoff-live:2011,urn:mpeg:dash:profile:cmaf:2019\" type=\"static\" mediaPresentationDuration=\"{}\" minBufferTime=\"PT2.000S\">",
        format_iso8601_duration(max_duration_sec)
    );
    let _ = writeln!(&mut out, "  <Period id=\"0\" start=\"PT0S\">");

    for (adapt_id, (_, group_variants)) in groups.iter().enumerate() {
        let transfer = group_variants[0].transfer;
        let nclx = transfer.nclx();
        let max_w = group_variants.iter().map(|v| v.width).max().unwrap_or(1);
        let max_h = group_variants.iter().map(|v| v.height).max().unwrap_or(1);
        let top_fps = group_variants
            .iter()
            .max_by(|a, b| a.fps_f64().total_cmp(&b.fps_f64()))
            .unwrap();
        let max_fps_attr = if top_fps.frame_rate_den == 1 {
            top_fps.frame_rate_num.to_string()
        } else {
            format!("{}/{}", top_fps.frame_rate_num, top_fps.frame_rate_den)
        };
        let _ = writeln!(
            &mut out,
            "    <AdaptationSet id=\"{adapt_id}\" contentType=\"video\" mimeType=\"video/mp4\" segmentAlignment=\"true\" startWithSAP=\"1\" maxWidth=\"{max_w}\" maxHeight=\"{max_h}\" maxFrameRate=\"{max_fps_attr}\">"
        );
        let prop_tag = if transfer.is_hdr() {
            "EssentialProperty"
        } else {
            "SupplementalProperty"
        };
        let _ = writeln!(
            &mut out,
            "      <{prop_tag} schemeIdUri=\"urn:mpeg:mpegB:cicp:ColourPrimaries\" value=\"{}\"/>",
            nclx.colour_primaries
        );
        let _ = writeln!(
            &mut out,
            "      <{prop_tag} schemeIdUri=\"urn:mpeg:mpegB:cicp:TransferCharacteristics\" value=\"{}\"/>",
            nclx.transfer_characteristics
        );
        let _ = writeln!(
            &mut out,
            "      <{prop_tag} schemeIdUri=\"urn:mpeg:mpegB:cicp:MatrixCoefficients\" value=\"{}\"/>",
            nclx.matrix_coefficients
        );

        for v in group_variants {
            let fps_attr = if v.frame_rate_den == 1 {
                v.frame_rate_num.to_string()
            } else {
                format!("{}/{}", v.frame_rate_num, v.frame_rate_den)
            };
            let start_num = v.segments.first().map(|s| s.sequence_number).unwrap_or(1);
            let _ = writeln!(
                &mut out,
                "      <Representation id=\"{}\" bandwidth=\"{}\" codecs=\"{}\" width=\"{}\" height=\"{}\" frameRate=\"{}\" sar=\"1:1\" scanType=\"progressive\">",
                xml_escape_attr(&v.id),
                v.bandwidth_bps,
                xml_escape_attr(&v.codecs),
                v.width,
                v.height,
                fps_attr
            );
            let _ = writeln!(
                &mut out,
                "        <SegmentTemplate timescale=\"{}\" initialization=\"{}\" media=\"{}\" startNumber=\"{start_num}\">",
                v.timescale,
                xml_escape_attr(&v.init_uri),
                xml_escape_attr(&v.media_template)
            );
            let _ = writeln!(&mut out, "          <SegmentTimeline>");
            let mut t_acc = 0u64;
            let mut idx = 0usize;
            while idx < v.segments.len() {
                let d = v.segments[idx].duration_ticks;
                let mut repeat = 0usize;
                while idx + 1 + repeat < v.segments.len()
                    && v.segments[idx + 1 + repeat].duration_ticks == d
                {
                    repeat += 1;
                }
                if repeat > 0 {
                    let _ = writeln!(
                        &mut out,
                        "            <S t=\"{t_acc}\" d=\"{d}\" r=\"{repeat}\"/>"
                    );
                } else {
                    let _ = writeln!(&mut out, "            <S t=\"{t_acc}\" d=\"{d}\"/>");
                }
                t_acc = t_acc.saturating_add(d.saturating_mul((repeat + 1) as u64));
                idx += 1 + repeat;
            }
            let _ = writeln!(&mut out, "          </SegmentTimeline>");
            let _ = writeln!(&mut out, "        </SegmentTemplate>");
            let _ = writeln!(&mut out, "      </Representation>");
        }
        let _ = writeln!(&mut out, "    </AdaptationSet>");
    }

    let _ = writeln!(&mut out, "  </Period>");
    let _ = writeln!(&mut out, "</MPD>");
    Ok(out)
}

/// Generate the full HLS v7 (`master.m3u8` + all `variant_*.m3u8`) and MPEG-DASH (`manifest.mpd`)
/// manifest set for an ABR CMAF ladder.
pub fn build_hls_and_dash_abr_manifests(
    variants: &[CmafAbrVariant],
) -> Result<CmafAbrManifestBundle, CmafError> {
    let master_m3u8 = build_hls_v7_master_playlist(variants)?;
    let mut variant_playlists = BTreeMap::new();
    for v in variants {
        let playlist = build_hls_v7_variant_playlist(v)?;
        variant_playlists.insert(v.variant_playlist_uri.clone(), playlist);
    }
    let manifest_mpd = build_dash_cmaf_mpd(variants)?;
    Ok(CmafAbrManifestBundle {
        master_m3u8,
        variant_playlists,
        manifest_mpd,
    })
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn write_leb128_obu(obu_type: u8, payload: &[u8]) -> Vec<u8> {
        let header = (obu_type & 0x0F) << 3 | 0x02; // obu_has_size_field = 1
        let mut out = vec![header];
        let mut val = payload.len();
        loop {
            let mut byte = (val & 0x7F) as u8;
            val >>= 7;
            if val != 0 {
                byte |= 0x80;
            }
            out.push(byte);
            if val == 0 {
                break;
            }
        }
        out.extend_from_slice(payload);
        out
    }

    /// Construct a syntactically framed AV1 OBU bitstream (`TD` + `SH` + Keyframe `OBU_FRAME` +
    /// `TD` + Inter `OBU_FRAME`) for structural container and OBU packetizer verification.
    fn build_valid_av1_obu_test_stream() -> Vec<u8> {
        // Minimal Sequence Header OBU payload (reduced_still_picture_header=0, seq_profile=0)
        let seq_hdr_payload = [0x00, 0x00, 0x00, 0x04, 0x2F, 0xC0, 0x20, 0x40];
        // Frame 0: KEY_FRAME (show_existing_frame=0, frame_type=0 => bits 7..5 = 0b000)
        let key_frame_payload = [0x10, 0x44, 0x88, 0xAA, 0xCC, 0xEE, 0x01, 0x02];
        // Frame 1: INTER_FRAME (show_existing_frame=0, frame_type=1 => bits 7..5 = 0b001)
        let inter_frame_payload = [0x20, 0x11, 0x22, 0x33, 0x44, 0x55];

        let mut stream = Vec::new();
        stream.extend_from_slice(&write_leb128_obu(2, &[])); // OBU_TEMPORAL_DELIMITER
        stream.extend_from_slice(&write_leb128_obu(1, &seq_hdr_payload)); // OBU_SEQUENCE_HEADER
        stream.extend_from_slice(&write_leb128_obu(6, &key_frame_payload)); // OBU_FRAME (keyframe)
        stream.extend_from_slice(&write_leb128_obu(2, &[])); // OBU_TEMPORAL_DELIMITER
        stream.extend_from_slice(&write_leb128_obu(6, &inter_frame_payload)); // OBU_FRAME (inter)
        stream
    }

    /// Construct an HEVC Annex-B byte stream containing VPS (32), SPS (33), PPS (34),
    /// IDR_W_RADL (19), and TRAIL_R (1) NAL units.
    fn build_valid_hevc_annexb_test_stream() -> Vec<u8> {
        let vps = vec![0x40, 0x01, 0x0C, 0x01, 0xFF, 0xFF, 0x02, 0x20, 0x00, 0x00, 0x03, 0x00, 0x90];
        let sps = vec![0x42, 0x01, 0x01, 0x02, 0x20, 0x00, 0x00, 0x03, 0x00, 0x90, 0x00, 0x00, 0x03, 0x00, 0x00, 0x78];
        let pps = vec![0x44, 0x01, 0xC1, 0x73, 0xD1, 0x89];
        // IDR_W_RADL (nal_unit_type=19 -> (19<<1)=0x26), byte2 bit7 = first_slice_segment_in_pic_flag=1 (0x80)
        let idr = vec![0x26, 0x01, 0xAF, 0x01, 0x02, 0x03, 0x04, 0x05];
        // TRAIL_R (nal_unit_type=1 -> (1<<1)=0x02), byte2 bit7 = 1 (0x80)
        let trail = vec![0x02, 0x01, 0xD0, 0x10, 0x20, 0x30];

        let mut stream = Vec::new();
        for nal in [&vps, &sps, &pps, &idr, &trail] {
            stream.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
            stream.extend_from_slice(nal);
        }
        stream
    }

    #[test]
    fn av1_hdr10_pq_cmaf_mux_and_recursive_parse_succeeds() {
        let obu_stream = build_valid_av1_obu_test_stream();
        let seq_hdr = extract_av1_sequence_header_obu(&obu_stream).expect("extract OBU_SEQUENCE_HEADER");
        let samples = split_av1_temporal_units(&obu_stream, 3_750).expect("split AV1 temporal units");
        assert_eq!(samples.len(), 2);
        assert!(samples[0].is_sync);
        assert!(!samples[1].is_sync);

        let mut cfg = CmafTrackConfig::av1_hdr10_pq(
            1920,
            1080,
            90_000,
            3_750,
            8, // Level 4.0
            seq_hdr,
            MasteringDisplayColorVolume::display_p3_d65_1000nit(),
            ContentLightLevelInfo::hdr10_1000_400(),
        );
        cfg.fragment_duration = 7_500;

        let init_mp4 = build_cmaf_init_segment(&cfg).expect("build init.mp4");
        let seg_m4s = build_cmaf_media_segment(1, 1, 0, &samples).expect("build seg_0001.m4s");

        let init_boxes = parse_isobmff_boxes(&init_mp4).expect("parse init boxes");
        assert_eq!(init_boxes.len(), 2);
        assert_eq!(&init_boxes[0].fourcc, b"ftyp");
        assert_eq!(&init_boxes[1].fourcc, b"moov");
        let moov = &init_boxes[1];
        assert!(moov.find_child(b"mvhd").is_some());
        assert!(moov.find_child(b"mvex").and_then(|m| m.find_child(b"trex")).is_some());
        assert!(moov.find_child(b"mvex").and_then(|m| m.find_child(b"mehd")).is_some());
        let stsd = moov
            .find_descendant(&[b"trak", b"mdia", b"minf", b"stbl", b"stsd"])
            .expect("stsd present");
        let av01 = stsd.find_child(b"av01").expect("av01 VisualSampleEntry");
        assert!(av01.find_child(b"av1C").is_some());
        assert!(av01.find_child(b"colr").is_some());
        assert!(av01.find_child(b"mdcv").is_some());
        assert!(av01.find_child(b"clli").is_some());

        let report = validate_cmaf_init_and_media_segment(&init_mp4, &seg_m4s)
            .expect("full CMAF HDR10 PQ validation");
        assert_eq!(report.init.major_brand, CMAF_BRAND_CMFC);
        assert!(report.init.compatible_brands.contains(&CMAF_BRAND_ISO6));
        assert!(report.init.compatible_brands.contains(&CMAF_BRAND_AV01));
        assert!(report.init.compatible_brands.contains(&CMAF_BRAND_MP41));
        assert_eq!(report.init.mvhd_version, 1);
        assert_eq!(report.init.tkhd_version, 1);
        assert_eq!(report.init.mdhd_version, 1);
        assert_eq!(report.init.width, 1920);
        assert_eq!(report.init.height, 1080);
        assert_eq!(report.init.mvhd_timescale, 90_000);
        assert_eq!(report.init.color, NclxColorInfo::hdr10_bt2020_pq());
        assert_eq!(
            report.init.mdcv,
            Some(MasteringDisplayColorVolume::display_p3_d65_1000nit())
        );
        assert_eq!(report.init.clli, Some(ContentLightLevelInfo::hdr10_1000_400()));
        assert_eq!(
            report.init.codec.rfc6381_codec_string(&report.init.color),
            "av01.0.08M.10.0.110.09.16.09.0"
        );

        assert_eq!(report.segment.major_brand, CMAF_BRAND_MSDH);
        assert!(report.segment.compatible_brands.contains(&CMAF_BRAND_MSIX));
        assert!(report.segment.compatible_brands.contains(&CMAF_BRAND_CMFC));
        assert_eq!(report.segment.tfdt_version, 1);
        assert_eq!(report.segment.sequence_number, 1);
        assert_eq!(report.segment.samples.len(), 2);
        assert_eq!(report.segment.samples[0].flags, Some(SAMPLE_FLAG_SYNC));
        assert_eq!(report.segment.samples[1].flags, Some(SAMPLE_FLAG_NON_SYNC));
        assert_eq!(
            report.segment.moof_offset + (report.segment.trun_data_offset as u64),
            report.segment.mdat_payload_offset
        );
        assert_eq!(
            report.segment.total_sample_bytes,
            report.segment.mdat_payload_len
        );
    }

    #[test]
    fn hevc_hdr10_and_sdr_bt709_variants_plus_hls_dash_manifests_succeed() {
        let annexb = build_valid_hevc_annexb_test_stream();
        let (vps, sps, pps, hevc_samples) =
            annexb_hevc_to_hvc1_samples(&annexb, 3_750).expect("packetize HEVC Annex-B");
        assert_eq!(hevc_samples.len(), 2);
        assert!(hevc_samples[0].is_sync);
        assert!(!hevc_samples[1].is_sync);

        let hevc_cfg = CmafTrackConfig::hevc_hdr10_pq(
            1920,
            1080,
            90_000,
            3_750,
            120,
            vps,
            sps,
            pps,
            MasteringDisplayColorVolume::bt2020_d65_1000nit(),
            ContentLightLevelInfo::hdr10_1000_400(),
        );
        let hevc_init = build_cmaf_init_segment(&hevc_cfg).expect("HEVC init.mp4");
        let hevc_seg = build_cmaf_media_segment(1, 1, 0, &hevc_samples).expect("HEVC seg_0001.m4s");
        let hevc_rep = validate_cmaf_init_and_media_segment(&hevc_init, &hevc_seg)
            .expect("HEVC HDR10 CMAF valid");
        assert_eq!(
            hevc_rep.init.codec.rfc6381_codec_string(&hevc_rep.init.color),
            "hvc1.2.4.L120.90"
        );

        let obu_stream = build_valid_av1_obu_test_stream();
        let seq_hdr = extract_av1_sequence_header_obu(&obu_stream).unwrap();
        let av1_samples = split_av1_temporal_units(&obu_stream, 3_750).unwrap();

        let av1_hdr_cfg = CmafTrackConfig::av1_hdr10_pq(
            3840,
            2160,
            90_000,
            3_750,
            12,
            seq_hdr.clone(),
            MasteringDisplayColorVolume::display_p3_d65_1000nit(),
            ContentLightLevelInfo::hdr10_1000_400(),
        );
        let av1_sdr_cfg = CmafTrackConfig::av1_sdr_bt709(1920, 1080, 90_000, 3_750, 8, seq_hdr);
        let sdr_init = build_cmaf_init_segment(&av1_sdr_cfg).expect("SDR init.mp4");
        let sdr_seg = build_cmaf_media_segment(1, 1, 0, &av1_samples).expect("SDR seg_0001.m4s");
        let sdr_rep = validate_cmaf_init_and_media_segment(&sdr_init, &sdr_seg)
            .expect("SDR BT.709 CMAF valid");
        assert_eq!(sdr_rep.init.color, NclxColorInfo::sdr_bt709());
        assert_eq!(sdr_rep.init.mdcv, None);
        assert_eq!(sdr_rep.init.clli, None);
        assert_eq!(
            sdr_rep.init.codec.rfc6381_codec_string(&sdr_rep.init.color),
            "av01.0.08M.08.0.110.01.01.01.0"
        );

        let variants = vec![
            CmafAbrVariant::from_track_config(
                "av1_hdr10_2160p",
                &av1_hdr_cfg,
                24,
                1,
                16_000_000,
                12_500_000,
                false,
                vec![
                    CmafAbrSegmentRef {
                        sequence_number: 1,
                        uri: "av1_hdr10_2160p/seg_0001.m4s".into(),
                        duration_ticks: 180_000,
                    },
                    CmafAbrSegmentRef {
                        sequence_number: 2,
                        uri: "av1_hdr10_2160p/seg_0002.m4s".into(),
                        duration_ticks: 180_000,
                    },
                ],
            ),
            CmafAbrVariant::from_track_config(
                "hevc_hdr10_1080p",
                &hevc_cfg,
                24,
                1,
                10_000_000,
                8_000_000,
                false,
                vec![CmafAbrSegmentRef {
                    sequence_number: 1,
                    uri: "hevc_hdr10_1080p/seg_0001.m4s".into(),
                    duration_ticks: 360_000,
                }],
            ),
            CmafAbrVariant::from_track_config(
                "av1_sdr_1080p",
                &av1_sdr_cfg,
                24,
                1,
                5_000_000,
                3_800_000,
                false,
                vec![CmafAbrSegmentRef {
                    sequence_number: 1,
                    uri: "av1_sdr_1080p/seg_0001.m4s".into(),
                    duration_ticks: 360_000,
                }],
            ),
        ];

        let bundle = build_hls_and_dash_abr_manifests(&variants).expect("build HLS+DASH bundle");
        assert!(bundle.master_m3u8.contains("#EXT-X-VERSION:7"));
        assert!(bundle.master_m3u8.contains("#EXT-X-INDEPENDENT-SEGMENTS"));
        assert!(bundle
            .master_m3u8
            .contains("CODECS=\"av01.0.12M.10.0.110.09.16.09.0\",VIDEO-RANGE=PQ"));
        assert!(bundle
            .master_m3u8
            .contains("CODECS=\"hvc1.2.4.L120.90\",VIDEO-RANGE=PQ"));
        assert!(bundle
            .master_m3u8
            .contains("CODECS=\"av01.0.08M.08.0.110.01.01.01.0\",VIDEO-RANGE=SDR"));
        assert!(bundle.master_m3u8.contains("variant_av1_hdr10_2160p.m3u8"));
        assert!(bundle.master_m3u8.contains("variant_av1_sdr_1080p.m3u8"));

        let hdr_v = &bundle.variant_playlists["variant_av1_hdr10_2160p.m3u8"];
        assert!(hdr_v.contains("#EXT-X-MAP:URI=\"av1_hdr10_2160p/init.mp4\""));
        assert!(hdr_v.contains("av1_hdr10_2160p/seg_0001.m4s"));
        assert!(hdr_v.contains("av1_hdr10_2160p/seg_0002.m4s"));
        assert!(hdr_v.contains("#EXT-X-ENDLIST"));

        assert!(bundle
            .manifest_mpd
            .contains("profiles=\"urn:mpeg:dash:profile:isoff-live:2011,urn:mpeg:dash:profile:cmaf:2019\""));
        assert!(bundle
            .manifest_mpd
            .contains("schemeIdUri=\"urn:mpeg:mpegB:cicp:TransferCharacteristics\" value=\"16\""));
        assert!(bundle
            .manifest_mpd
            .contains("schemeIdUri=\"urn:mpeg:mpegB:cicp:TransferCharacteristics\" value=\"1\""));
        assert!(bundle
            .manifest_mpd
            .contains("initialization=\"av1_hdr10_2160p/init.mp4\" media=\"av1_hdr10_2160p/seg_$Number%04d$.m4s\""));
        assert!(bundle.manifest_mpd.contains("mediaPresentationDuration=\"PT4.000S\""));
        assert!(bundle.manifest_mpd.contains("<S t=\"0\" d=\"180000\" r=\"1\"/>"));
    }

    #[test]
    fn corrupt_and_truncated_isobmff_boxes_fail_closed() {
        let obu_stream = build_valid_av1_obu_test_stream();
        let seq_hdr = extract_av1_sequence_header_obu(&obu_stream).unwrap();
        let samples = split_av1_temporal_units(&obu_stream, 3_750).unwrap();
        let cfg = CmafTrackConfig::av1_sdr_bt709(1280, 720, 90_000, 3_750, 8, seq_hdr);
        let init_mp4 = build_cmaf_init_segment(&cfg).unwrap();
        let seg_m4s = build_cmaf_media_segment(1, 1, 0, &samples).unwrap();

        // 1. Truncated box
        let truncated = &init_mp4[..init_mp4.len() - 5];
        assert!(matches!(
            parse_isobmff_boxes(truncated),
            Err(CmafError::TruncatedBox { .. })
        ));

        // 2. Trailing garbage bytes after top-level moov
        let mut with_garbage = init_mp4.clone();
        with_garbage.extend_from_slice(&[0xDE, 0xAD, 0xBE]);
        assert!(matches!(
            parse_isobmff_boxes(&with_garbage),
            Err(CmafError::TruncatedBox { .. })
        ));

        // 3. Invalid box size (< 8)
        let mut bad_size = vec![0, 0, 0, 4, b'f', b't', b'y', b'p'];
        assert!(matches!(
            parse_isobmff_boxes(&bad_size),
            Err(CmafError::InvalidBoxSize { .. })
        ));
        bad_size[3] = 8;
        assert!(parse_isobmff_boxes(&bad_size).is_ok());

        // 4. Tamper trun.data_offset inside media segment so it no longer points to mdat payload
        let mut bad_seg = seg_m4s.clone();
        let trun_pos = bad_seg
            .windows(4)
            .position(|w| w == b"trun")
            .expect("trun FourCC present");
        // trun payload starts at trun_pos + 4: 4B FullBox + 4B sample_count + 4B data_offset
        let data_offset_pos = trun_pos + 12;
        let orig = i32::from_be_bytes(
            bad_seg[data_offset_pos..data_offset_pos + 4]
                .try_into()
                .unwrap(),
        );
        bad_seg[data_offset_pos..data_offset_pos + 4].copy_from_slice(&(orig + 4).to_be_bytes());
        assert!(matches!(
            validate_cmaf_init_and_media_segment(&init_mp4, &bad_seg),
            Err(CmafError::InvalidTrunDataOffset { .. })
        ));

        // 5. Append unreferenced byte inside mdat (and update mdat size) -> must fail MdatSampleMismatch
        let mut padded_seg = seg_m4s.clone();
        let mdat_pos = padded_seg
            .windows(4)
            .rposition(|w| w == b"mdat")
            .expect("mdat FourCC present");
        let mdat_sz_pos = mdat_pos - 4;
        let orig_mdat_sz =
            u32::from_be_bytes(padded_seg[mdat_sz_pos..mdat_sz_pos + 4].try_into().unwrap());
        padded_seg[mdat_sz_pos..mdat_sz_pos + 4]
            .copy_from_slice(&(orig_mdat_sz + 1).to_be_bytes());
        padded_seg.push(0x00);
        assert!(matches!(
            validate_cmaf_init_and_media_segment(&init_mp4, &padded_seg),
            Err(CmafError::MdatSampleMismatch { .. })
        ));
    }

    #[test]
    fn ffmpeg_cli_builders_and_missing_binary_diagnostic_fail_closed() {
        let req_svt_hdr = FfmpegEncodeRequest::new(
            PathBuf::from("renders/frame_%04d.exr"),
            PathBuf::from("exports/hdr10_av1.mp4"),
            VideoCodecProfile::Av1Svt,
            ColorGradingTransfer::Hdr10Pq,
        );
        let svt_args = build_ffmpeg_encode_args(&req_svt_hdr).expect("build SVT-AV1 HDR10 args");
        assert!(svt_args.windows(2).any(|w| w == ["-c:v", "libsvtav1"]));
        assert!(svt_args.windows(2).any(|w| w == ["-pix_fmt", "yuv420p10le"]));
        assert!(svt_args.windows(2).any(|w| w == ["-color_trc", "smpte2084"]));
        assert!(svt_args
            .iter()
            .any(|a| a.contains("enable-hdr=1") && a.contains("transfer-characteristics=16")));

        let req_x265_hdr = FfmpegEncodeRequest::new(
            PathBuf::from("renders/frame_%04d.exr"),
            PathBuf::from("exports/hdr10_hevc.mp4"),
            VideoCodecProfile::HevcX265,
            ColorGradingTransfer::Hdr10Pq,
        );
        let x265_args = build_ffmpeg_encode_args(&req_x265_hdr).expect("build x265 HDR10 args");
        assert!(x265_args.windows(2).any(|w| w == ["-c:v", "libx265"]));
        assert!(x265_args.windows(2).any(|w| w == ["-profile:v", "main10"]));
        assert!(x265_args.windows(2).any(|w| w == ["-tag:v", "hvc1"]));
        assert!(x265_args
            .iter()
            .any(|a| a.contains("master-display=G(13250,34500)") && a.contains("max-cll=1000,400")));

        let req_svt_sdr = FfmpegEncodeRequest {
            use_10bit: false,
            ..FfmpegEncodeRequest::new(
                PathBuf::from("renders/frame_%04d.exr"),
                PathBuf::from("exports/sdr_av1.mp4"),
                VideoCodecProfile::Av1Svt,
                ColorGradingTransfer::SdrBt709,
            )
        };
        let svt_sdr_args = build_ffmpeg_encode_args(&req_svt_sdr).expect("build SVT-AV1 SDR args");
        assert!(svt_sdr_args.windows(2).any(|w| w == ["-pix_fmt", "yuv420p"]));
        assert!(svt_sdr_args.windows(2).any(|w| w == ["-color_trc", "bt709"]));
        assert!(svt_sdr_args
            .iter()
            .any(|a| a.contains("tonemap=hable") && a.contains("t=bt709")));

        let req_aom_hdr = FfmpegEncodeRequest::new(
            PathBuf::from("renders/frame_%04d.exr"),
            PathBuf::from("exports/hdr10_aom.mp4"),
            VideoCodecProfile::Av1Aom,
            ColorGradingTransfer::Hdr10Pq,
        );
        let aom_args = build_ffmpeg_encode_args(&req_aom_hdr).expect("build libaom-av1 HDR10 args");
        assert!(aom_args.windows(2).any(|w| w == ["-c:v", "libaom-av1"]));
        assert!(aom_args.windows(2).any(|w| w == ["-pix_fmt", "yuv420p10le"]));
        assert!(aom_args.windows(2).any(|w| w == ["-color_primaries", "bt2020"]));

        let req_ffv1 = FfmpegEncodeRequest::new(
            PathBuf::from("renders/frame_%04d.exr"),
            PathBuf::from("exports/archival_master.mkv"),
            VideoCodecProfile::Ffv1ArchivalMatroska,
            ColorGradingTransfer::Hdr10Pq,
        );
        let ffv1_args = build_ffmpeg_encode_args(&req_ffv1).expect("build FFV1 archival args");
        assert!(ffv1_args.windows(2).any(|w| w == ["-c:v", "ffv1"]));
        assert!(ffv1_args.windows(2).any(|w| w == ["-level", "3"]));
        assert!(ffv1_args.windows(2).any(|w| w == ["-slicecrc", "1"]));
        assert!(ffv1_args.windows(2).any(|w| w == ["-g", "1"]));
        assert!(ffv1_args.windows(2).any(|w| w == ["-f", "matroska"]));

        let req_ffv1_mov = FfmpegEncodeRequest::new(
            PathBuf::from("renders/frame_%04d.exr"),
            PathBuf::from("exports/archival_master.mov"),
            VideoCodecProfile::Ffv1ArchivalMov,
            ColorGradingTransfer::Hdr10Pq,
        );
        let ffv1_mov_args = build_ffmpeg_encode_args(&req_ffv1_mov).expect("build FFV1 MOV args");
        assert!(ffv1_mov_args.windows(2).any(|w| w == ["-f", "mov"]));

        // Fail-closed invalid HDR10 8-bit configuration
        let bad_hdr_8bit = FfmpegEncodeRequest {
            use_10bit: false,
            ..req_svt_hdr
        };
        assert_eq!(
            build_ffmpeg_encode_args(&bad_hdr_8bit)
                .expect_err("HDR10 with 8-bit must fail closed")
                .code,
            EncoderErrorCode::InvalidEncodeConfig
        );

        // Fail-closed discovery when SYNTH_FFMPEG_BIN points to a missing binary
        let missing_bin = OsStr::new("/nonexistent/bin/ffmpeg-missing-test");
        let missing_diag =
            resolve_ffmpeg_binary(Some(missing_bin), None, VideoCodecProfile::Av1Svt)
                .expect_err("missing configured ffmpeg must fail closed");
        assert_eq!(missing_diag.code, EncoderErrorCode::ConfiguredFfmpegBinMissing);
        assert_eq!(missing_diag.encoder_name, "libsvtav1");

        let empty_path_diag =
            resolve_ffmpeg_binary(None, Some(OsStr::new("")), VideoCodecProfile::Ffv1ArchivalMov)
                .expect_err("absent PATH ffmpeg must fail closed");
        assert_eq!(empty_path_diag.code, EncoderErrorCode::FfmpegNotFound);
        assert_eq!(empty_path_diag.encoder_name, "ffv1");

        // Fail-closed encode_exr_sequence_with_ffmpeg when EXR sequence does not exist
        let missing_exr_req = FfmpegEncodeRequest::new(
            PathBuf::from("C:/nonexistent_exr_dir_wp_r9_02/frame_%04d.exr"),
            PathBuf::from("exports/out.mp4"),
            VideoCodecProfile::Av1Aom,
            ColorGradingTransfer::SdrBt709,
        );
        let exr_diag = encode_exr_sequence_with_ffmpeg(&missing_exr_req)
            .expect_err("missing EXR input sequence must fail closed");
        assert_eq!(exr_diag.code, EncoderErrorCode::InvalidInputSequence);

        // Fail-closed non-EXR binary input rejection
        let bad_exr_path = std::env::temp_dir().join(format!(
            "synth_bad_exr_wp_r9_02_{}.exr",
            std::process::id()
        ));
        std::fs::write(&bad_exr_path, b"NOT_AN_EXR_FILE").expect("write temp file");
        let bad_exr_req = FfmpegEncodeRequest::new(
            bad_exr_path.clone(),
            PathBuf::from("exports/out.mp4"),
            VideoCodecProfile::Av1Svt,
            ColorGradingTransfer::Hdr10Pq,
        );
        let bad_exr_diag = encode_exr_sequence_with_ffmpeg(&bad_exr_req)
            .expect_err("invalid EXR magic must fail closed");
        let _ = std::fs::remove_file(&bad_exr_path);
        assert_eq!(bad_exr_diag.code, EncoderErrorCode::InvalidInputSequence);
    }
}
