// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::{Path, PathBuf};

use super::color_metadata::{
    ColorGradingTransfer, ContentLightLevelInfo, MasteringDisplayColorVolume,
};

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
            use_10bit: is_hdr
                || matches!(codec, VideoCodecProfile::Av1Svt | VideoCodecProfile::Av1Aom),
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

pub(super) fn diag(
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
