// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

use super::codec_av1::Av1CodecConfig;
use super::codec_hevc::{CmafVideoCodec, HevcCodecConfig};
use super::color_metadata::{ContentLightLevelInfo, MasteringDisplayColorVolume, NclxColorInfo};
use super::errors::CmafError;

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
