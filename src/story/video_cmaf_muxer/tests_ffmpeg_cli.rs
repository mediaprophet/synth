// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::ffi::OsStr;
use std::path::PathBuf;

use super::color_metadata::ColorGradingTransfer;
use super::ffmpeg_args::{build_ffmpeg_encode_args, resolve_ffmpeg_binary};
use super::ffmpeg_exec::encode_exr_sequence_with_ffmpeg;
use super::ffmpeg_types::{EncoderErrorCode, FfmpegEncodeRequest, VideoCodecProfile};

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

    let missing_exr_req = FfmpegEncodeRequest::new(
        PathBuf::from("C:/nonexistent_exr_dir_wp_r9_02/frame_%04d.exr"),
        PathBuf::from("exports/out.mp4"),
        VideoCodecProfile::Av1Aom,
        ColorGradingTransfer::SdrBt709,
    );
    let exr_diag = encode_exr_sequence_with_ffmpeg(&missing_exr_req)
        .expect_err("missing EXR input sequence must fail closed");
    assert_eq!(exr_diag.code, EncoderErrorCode::InvalidInputSequence);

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
