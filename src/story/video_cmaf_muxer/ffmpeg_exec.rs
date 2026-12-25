// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::ffmpeg_args::{build_ffmpeg_encode_args, discover_ffmpeg_binary};
use super::ffmpeg_types::{
    diag, EncoderDiagnostic, EncoderErrorCode, FfmpegEncodeRequest, FfmpegEncodeResult,
    VideoCodecProfile,
};

const OPENEXR_MAGIC: [u8; 4] = [0x76, 0x2F, 0x31, 0x01];

fn validate_exr_sequence_inputs(req: &FfmpegEncodeRequest) -> Result<(), EncoderDiagnostic> {
    let pat = req.input_pattern.to_string_lossy();
    let sample_path = if pat.contains('%') {
        let expanded = expand_printf_frame_path(&pat, req.start_number);
        if expanded.is_file() {
            expanded
        } else if let Some(parent) = req.input_pattern.parent() {
            let first_exr = fs::read_dir(parent).ok().and_then(|rd| {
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
            format!(
                "input EXR path does not exist: `{}`",
                req.input_pattern.display()
            ),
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
