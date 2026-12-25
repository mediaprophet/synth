// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

use super::color_metadata::NclxColorInfo;
use super::errors::CmafError;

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
                detail: format!(
                    "unsupported AV1 bit_depth {} (expected 8, 10, 12)",
                    self.bit_depth
                ),
            });
        }
        if self.monochrome && (!self.chroma_subsampling_x || !self.chroma_subsampling_y) {
            return Err(CmafError::MalformedBoxPayload {
                fourcc: "av1C".to_string(),
                detail: "monochrome AV1 requires chroma_subsampling_x=1 and chroma_subsampling_y=1"
                    .to_string(),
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
        let b0 = 0x81u8;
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
