// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

use super::codec_av1::Av1CodecConfig;
use super::color_metadata::NclxColorInfo;
use super::errors::CmafError;
use super::{CMAF_BRAND_AV01, CMAF_BRAND_HVC1};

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
        out.push(1u8);
        out.push(
            ((self.general_profile_space & 0x03) << 6)
                | (u8::from(self.general_tier_flag) << 5)
                | (self.general_profile_idc & 0x1F),
        );
        out.extend_from_slice(&self.general_profile_compatibility_flags.to_be_bytes());
        out.extend_from_slice(&self.general_constraint_indicator_flags);
        out.push(self.general_level_idc);
        out.extend_from_slice(&0xF000u16.to_be_bytes());
        out.push(0xFCu8);
        out.push(0xFCu8 | (self.chroma_format_idc & 0x03));
        out.push(0xF8u8 | ((self.bit_depth_luma - 8) & 0x07));
        out.push(0xF8u8 | ((self.bit_depth_chroma - 8) & 0x07));
        out.extend_from_slice(&0u16.to_be_bytes());
        out.push(0x0Fu8);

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
            out.push(0x80u8 | (nal_type & 0x3F));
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
