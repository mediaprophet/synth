// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::ffi::OsStr;
use std::fmt::Write as _;
use std::path::PathBuf;

use super::color_metadata::{
    ColorGradingTransfer, ContentLightLevelInfo, MasteringDisplayColorVolume,
};
use super::ffmpeg_types::{
    diag, EncoderDiagnostic, EncoderErrorCode, FfmpegEncodeRequest, InputLinearPrimaries,
    VideoCodecProfile,
};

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
                format!("SYNTH_FFMPEG_BIN points to missing binary `{}`", p.display()),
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
pub fn discover_ffmpeg_binary(
    requested_codec: VideoCodecProfile,
) -> Result<PathBuf, EncoderDiagnostic> {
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

    let mdcv = req
        .mdcv
        .unwrap_or_else(MasteringDisplayColorVolume::display_p3_d65_1000nit);
    let clli = req
        .clli
        .unwrap_or_else(ContentLightLevelInfo::hdr10_1000_400);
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
            let pix_fmt = if req.use_10bit {
                "yuv420p10le"
            } else {
                "yuv420p"
            };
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
            let pix_fmt = if req.use_10bit {
                "yuv420p10le"
            } else {
                "yuv420p"
            };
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
