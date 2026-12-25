// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Standards-compliant ISO-BMFF / CMAF (ISO/IEC 14496-12 & 23000-19) binary container writer,
//! recursive box tree parser/validator, AV1 / HEVC / FFV1 master encoder bridge (`ffmpeg`),
//! and HLS v7 / MPEG-DASH ABR manifest generators (`WP-R9-02`).

mod abr_manifests;
mod bitstream_parsers;
mod cmaf_segments;
mod codec_av1;
mod codec_hevc;
mod color_metadata;
mod errors;
mod ffmpeg_args;
mod ffmpeg_exec;
mod ffmpeg_types;
mod isobmff_parser;
mod isobmff_writer;
mod track_config;
mod validate_init;
mod validate_media;

#[cfg(test)]
mod tests_cmaf_isobmff;
#[cfg(test)]
mod tests_ffmpeg_cli;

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

pub use abr_manifests::{
    build_dash_cmaf_mpd, build_hls_and_dash_abr_manifests, build_hls_v7_master_playlist,
    build_hls_v7_variant_playlist, CmafAbrManifestBundle, CmafAbrSegmentRef, CmafAbrVariant,
};
pub use bitstream_parsers::{
    annexb_hevc_to_hvc1_samples, extract_av1_sequence_header_obu, split_annexb_nalus,
    split_av1_temporal_units,
};
pub use cmaf_segments::{build_cmaf_init_segment, build_cmaf_media_segment};
pub use codec_av1::Av1CodecConfig;
pub use codec_hevc::{CmafVideoCodec, HevcCodecConfig};
pub use color_metadata::{
    ColorGradingTransfer, ContentLightLevelInfo, MasteringDisplayColorVolume, NclxColorInfo,
};
pub use errors::CmafError;
pub use ffmpeg_args::{build_ffmpeg_encode_args, discover_ffmpeg_binary, resolve_ffmpeg_binary};
pub use ffmpeg_exec::{encode_exr_sequence_with_ffmpeg, probe_ffmpeg_encoders};
pub use ffmpeg_types::{
    EncoderDiagnostic, EncoderErrorCode, FfmpegEncodeRequest, FfmpegEncodeResult, Ffv1PixelFormat,
    InputLinearPrimaries, VideoCodecProfile,
};
pub use isobmff_parser::{
    parse_isobmff_boxes, CmafInitInfo, CmafSegmentInfo, CmafValidationReport, IsoBmffBox,
    ParsedTrunSample,
};
pub use track_config::{CmafMediaSample, CmafTrackConfig};
pub use validate_init::validate_cmaf_init_segment;
pub use validate_media::{validate_cmaf_init_and_media_segment, validate_cmaf_media_segment};
