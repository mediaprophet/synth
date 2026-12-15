//! Webizen AI Synth — Real Audio Production Pipeline (WP-R9-03):
//!
//! 1. Real RIFF/WAVE ingestion & encoding (`PCM 16-bit`, `PCM 24-bit`, `IEEE Float32`,
//!    `WAVE_FORMAT_EXTENSIBLE`, mono/stereo/multi-channel, Blackman-windowed sinc resampling to
//!    `48_000 Hz` canonical studio rate).
//! 2. QECP-87 (`Ed25519 + ML-DSA-87`) consent-gated offline TTS subprocess bridge (`piper`,
//!    `kokoro-cli`, `SYNTH_OFFLINE_TTS_BIN`) with fail-closed structured diagnostics when binaries or
//!    voice models are absent (zero synthetic tone substitution).
//! 3. Acoustic VAD (RMS energy + Zero-Crossing Rate) forced word alignment to exact integer flicks
//!    (`1 / 705_600_000 s`), emitting W3C SMIL 3.0 Media Overlays, W3C TTML 2 XML, and WebVTT.
//! 4. Spatial Audio Engine: Allen-Berkley 3D image-source Room Impulse Response (RIR) with Eyring
//!    diffuse reverberation tail, Uniformly Partitioned Overlap-Add (UPOLA) FFT convolution,
//!    1st-Order Ambisonics (SN3D B-format `W, X, Y, Z`) encoding, and binaural HRTF decoding with
//!    Woodworth ITD + frequency-dependent Brown-Duda / RBJ head-shadowing shelf filters + pinna
//!    elevation notch.
//! 5. Envelope-follower sidechain ducking and flick-exact (`14_700` flicks/sample at `48 kHz`)
//!    equal-power raised-cosine J/L-cut multitrack mixing.
//! 6. Exact ITU-R BS.1770-4 / EBU R128 K-weighted gated loudness (`-23.0 +/- 0.5 LUFS`) and 4x
//!    polyphase oversampled true-peak limiting (`<= -1.0 dBTP`), sealing canonical `.qac` v1
//!    (reusing `super::qac_emf_hmc::encode_story_pcm_to_qac_v1`) alongside 24-bit and 16-bit WAV.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Protects the moral and material interests of natural-person authors (UDHR Art. 27(2) /
//! ICESCR Art. 15(1)(c)) and enforces fail-closed human-dignity consent gates.

use core::f64::consts::{PI, TAU};
use std::collections::VecDeque;
use std::env;
use std::fmt;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use qualia_core_db::audio::qac::spatial_dsp::{
    gate_block_energies_bs1770, measure_true_peak_4x_f32, new_k_weighting_cascade,
    pinna_elevation_notch_hz, place_cubic_lagrange_fractional_impulse, woodworth_itd_seconds,
    BiquadCoeffs, BiquadDf2t, QualityStatus,
};
use qualia_core_db::q_hash;
use qualia_core_db::story_bible::{
    SignedVoiceConsentVaultEntry, CONSENT_SCOPE_VOICE_SYNTHESIS, FLICKS_PER_SECOND,
    SIGNED_VOICE_CONSENT_WIRE_LEN,
};
use serde::{Deserialize, Serialize};

use super::qac_emf_hmc::encode_story_pcm_to_qac_v1;

/// Canonical studio sample rate (`48 kHz`), an exact divisor of `705_600_000` flicks/s.
pub const CANONICAL_SAMPLE_RATE_HZ: u32 = 48_000;

/// Exact integer flicks per sample at `48_000 Hz` (`705_600_000 / 48_000 = 14_700`).
pub const FLICKS_PER_SAMPLE_48KHZ: u64 = FLICKS_PER_SECOND / (CANONICAL_SAMPLE_RATE_HZ as u64);

/// EBU R128 broadcast target integrated loudness (`-23.0 LUFS`).
pub const EBU_R128_TARGET_LUFS: f64 = -23.0;

/// EBU R128 compliant loudness tolerance (`+/- 0.5 LU`).
pub const EBU_R128_TOLERANCE_LU: f64 = 0.5;

/// EBU R128 maximum permitted true-peak ceiling (`-1.0 dBTP`).
pub const EBU_R128_MAX_TRUE_PEAK_DBTP: f64 = -1.0;

/// Nominal speed of sound in dry air at 20 deg C (`m/s`).
pub const DEFAULT_SPEED_OF_SOUND_M_S: f32 = 343.0;

/// Standard anthropometric spherical head radius (`m`).
pub const DEFAULT_HEAD_RADIUS_M: f32 = 0.0875;

const WAVE_FORMAT_PCM: u16 = 0x0001;
const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

const KSDATAFORMAT_SUBTYPE_PCM: [u8; 16] = [
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];
const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: [u8; 16] = [
    0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

// ============================================================================
// 1. Real RIFF/WAVE Reader, Writer & Windowed-Sinc Resampler
// ============================================================================

/// Interleaved `f32` PCM audio buffer with explicit sample rate and channel count.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioBufferF32 {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
}

impl AudioBufferF32 {
    /// Construct and validate an interleaved `f32` audio buffer.
    pub fn new(sample_rate_hz: u32, channels: u16, samples: Vec<f32>) -> Result<Self, String> {
        if sample_rate_hz == 0 {
            return Err("sample_rate_hz must be > 0".to_string());
        }
        if channels == 0 {
            return Err("channels must be >= 1".to_string());
        }
        let ch = usize::from(channels);
        if samples.len() % ch != 0 {
            return Err(format!(
                "sample count {} is not divisible by channel count {ch}",
                samples.len()
            ));
        }
        if samples.iter().any(|s| !s.is_finite()) {
            return Err("audio buffer contains non-finite (NaN/Inf) samples".to_string());
        }
        Ok(Self {
            sample_rate_hz,
            channels,
            samples,
        })
    }

    #[inline]
    pub fn frame_count(&self) -> usize {
        self.samples.len() / usize::from(self.channels.max(1))
    }

    #[inline]
    pub fn duration_seconds(&self) -> f64 {
        (self.frame_count() as f64) / f64::from(self.sample_rate_hz.max(1))
    }

    #[inline]
    pub fn duration_flicks(&self) -> u64 {
        let frames = self.frame_count() as u128;
        let sr = u128::from(self.sample_rate_hz.max(1));
        ((frames * u128::from(FLICKS_PER_SECOND) + sr / 2) / sr) as u64
    }

    /// Equal-energy fold-down to mono (`f32` per frame).
    pub fn to_mono_samples(&self) -> Vec<f32> {
        let ch = usize::from(self.channels.max(1));
        if ch == 1 {
            return self.samples.clone();
        }
        let inv = 1.0 / (ch as f32);
        self.samples
            .chunks_exact(ch)
            .map(|frame| frame.iter().copied().sum::<f32>() * inv)
            .collect()
    }

    /// Convert mono/stereo/multi-channel audio to canonical 2-channel stereo.
    pub fn to_stereo(&self) -> Result<Self, String> {
        let ch = usize::from(self.channels);
        let frames = self.frame_count();
        let mut out = Vec::with_capacity(frames * 2);
        match ch {
            0 => return Err("cannot convert 0-channel buffer to stereo".to_string()),
            1 => {
                for &s in &self.samples {
                    out.push(s);
                    out.push(s);
                }
            }
            2 => {
                out.extend_from_slice(&self.samples);
            }
            _ => {
                // ITU-R BS.775 stereo fold-down for 3+ channels (FL, FR, FC, LFE, SL, SR, ...)
                let inv_sqrt2 = core::f32::consts::FRAC_1_SQRT_2;
                for frame in self.samples.chunks_exact(ch) {
                    let mut l = frame[0];
                    let mut r = frame[1];
                    if ch >= 3 {
                        let c = frame[2] * inv_sqrt2;
                        l += c;
                        r += c;
                    }
                    // Skip LFE at index 3; fold surround pairs
                    for pair in frame.get(4..).unwrap_or(&[]).chunks(2) {
                        l += pair[0] * inv_sqrt2;
                        if pair.len() == 2 {
                            r += pair[1] * inv_sqrt2;
                        } else {
                            r += pair[0] * inv_sqrt2;
                        }
                    }
                    out.push(l);
                    out.push(r);
                }
            }
        }
        Self::new(self.sample_rate_hz, 2, out)
    }

    /// Resample to `target_rate_hz` using an anti-aliased Blackman-windowed sinc kernel.
    pub fn resample_to(&self, target_rate_hz: u32) -> Result<Self, String> {
        if target_rate_hz == 0 {
            return Err("target_rate_hz must be > 0".to_string());
        }
        if self.sample_rate_hz == target_rate_hz {
            return Ok(self.clone());
        }
        let ch = usize::from(self.channels);
        let in_frames = self.frame_count();
        if in_frames == 0 {
            return Self::new(target_rate_hz, self.channels, Vec::new());
        }
        let out_frames = (((in_frames as u128) * u128::from(target_rate_hz)
            + u128::from(self.sample_rate_hz) / 2)
            / u128::from(self.sample_rate_hz))
        .max(1) as usize;

        if in_frames == 1 {
            let mut out = Vec::with_capacity(out_frames * ch);
            for _ in 0..out_frames {
                out.extend_from_slice(&self.samples[..ch]);
            }
            return Self::new(target_rate_hz, self.channels, out);
        }

        let ratio_in_per_out = f64::from(self.sample_rate_hz) / f64::from(target_rate_hz);
        // Anti-aliasing low-pass cutoff scaled when downsampling
        let cutoff = (f64::from(target_rate_hz) / f64::from(self.sample_rate_hz)).min(1.0);
        let base_lobes = 8.0f64;
        let half_width_f = (base_lobes / cutoff).min(48.0);
        let half_width = half_width_f.ceil() as isize;

        let mut out = vec![0.0f32; out_frames * ch];
        let mut weights = Vec::with_capacity((half_width * 2 + 1) as usize);

        for out_f in 0..out_frames {
            let t_in = (out_f as f64) * ratio_in_per_out;
            let center = t_in.floor() as isize;
            let k_start = (center - half_width).max(0);
            let k_end = (center + half_width).min((in_frames - 1) as isize);

            weights.clear();
            let mut w_sum = 0.0f64;
            for k in k_start..=k_end {
                let dx = (k as f64) - t_in;
                let x = dx * cutoff;
                let sinc = if x.abs() < 1.0e-9 {
                    1.0
                } else {
                    let pix = PI * x;
                    pix.sin() / pix
                };
                let u = (dx / (half_width_f + 1.0)).clamp(-1.0, 1.0);
                // Exact symmetric Blackman window on [-1, 1]
                let win = 0.42 + 0.50 * (PI * u).cos() + 0.08 * (2.0 * PI * u).cos();
                let w = sinc * win;
                weights.push((k as usize, w));
                w_sum += w;
            }

            if w_sum.abs() <= 1.0e-12 {
                // Linear interpolation fallback at boundary edge
                let i0 = (t_in.floor() as usize).min(in_frames - 1);
                let i1 = (i0 + 1).min(in_frames - 1);
                let frac = (t_in - (i0 as f64)).clamp(0.0, 1.0) as f32;
                for c in 0..ch {
                    let a = self.samples[i0 * ch + c];
                    let b = self.samples[i1 * ch + c];
                    out[out_f * ch + c] = a + (b - a) * frac;
                }
            } else {
                let inv_w = 1.0 / w_sum;
                for c in 0..ch {
                    let mut acc = 0.0f64;
                    for &(k_idx, w) in &weights {
                        acc += f64::from(self.samples[k_idx * ch + c]) * w;
                    }
                    out[out_f * ch + c] = (acc * inv_w) as f32;
                }
            }
        }

        Self::new(target_rate_hz, self.channels, out)
    }

    /// Resample to canonical `48_000 Hz` studio rate.
    pub fn resample_to_48khz(&self) -> Result<Self, String> {
        self.resample_to(CANONICAL_SAMPLE_RATE_HZ)
    }
}

/// Read and strictly validate a RIFF/WAVE byte slice (`PCM 16-bit`, `PCM 24-bit`, `IEEE Float32`,
/// or `WAVE_FORMAT_EXTENSIBLE` PCM/Float32), failing closed on truncated or corrupt headers/data.
pub fn read_wav_f32(bytes: &[u8]) -> Result<AudioBufferF32, String> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("invalid RIFF/WAVE container magic".to_string());
    }
    let riff_size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    if riff_size < 4 {
        return Err("corrupt RIFF header: riff_size < 4".to_string());
    }
    let declared_end = riff_size
        .checked_add(8)
        .ok_or_else(|| "corrupt RIFF header: riff_size overflow".to_string())?;
    if declared_end > bytes.len() {
        return Err(format!(
            "truncated RIFF/WAVE stream: declared {declared_end} bytes, got {} bytes",
            bytes.len()
        ));
    }

    let mut fmt_info: Option<(u16, u16, u32, u16, u16)> = None; // (eff_format, ch, sr, align, bits)
    let mut data_slice: Option<&[u8]> = None;
    let mut cursor = 12usize;

    while cursor < declared_end {
        let header_end = cursor
            .checked_add(8)
            .ok_or_else(|| "RIFF chunk header offset overflow".to_string())?;
        if header_end > declared_end {
            return Err("truncated RIFF subchunk header".to_string());
        }
        let chunk_id = &bytes[cursor..cursor + 4];
        let chunk_size = u32::from_le_bytes([
            bytes[cursor + 4],
            bytes[cursor + 5],
            bytes[cursor + 6],
            bytes[cursor + 7],
        ]) as usize;
        let chunk_end = header_end
            .checked_add(chunk_size)
            .ok_or_else(|| "RIFF subchunk size overflow".to_string())?;
        if chunk_end > declared_end {
            return Err(format!(
                "truncated RIFF subchunk `{}`: extends to {chunk_end} > RIFF end {declared_end}",
                String::from_utf8_lossy(chunk_id)
            ));
        }

        match chunk_id {
            b"fmt " => {
                if fmt_info.is_some() {
                    return Err("duplicate `fmt ` chunk in RIFF/WAVE".to_string());
                }
                if chunk_size < 16 {
                    return Err(format!(
                        "corrupt `fmt ` chunk: expected >= 16 bytes, got {chunk_size}"
                    ));
                }
                let fmt = &bytes[header_end..chunk_end];
                let format_tag = u16::from_le_bytes([fmt[0], fmt[1]]);
                let channels = u16::from_le_bytes([fmt[2], fmt[3]]);
                let sample_rate_hz = u32::from_le_bytes([fmt[4], fmt[5], fmt[6], fmt[7]]);
                let byte_rate = u32::from_le_bytes([fmt[8], fmt[9], fmt[10], fmt[11]]);
                let block_align = u16::from_le_bytes([fmt[12], fmt[13]]);
                let bits_per_sample = u16::from_le_bytes([fmt[14], fmt[15]]);

                let eff_format = match format_tag {
                    WAVE_FORMAT_PCM => WAVE_FORMAT_PCM,
                    WAVE_FORMAT_IEEE_FLOAT => WAVE_FORMAT_IEEE_FLOAT,
                    WAVE_FORMAT_EXTENSIBLE => {
                        if chunk_size < 40 {
                            return Err(
                                "corrupt WAVE_FORMAT_EXTENSIBLE `fmt ` chunk (< 40 bytes)"
                                    .to_string(),
                            );
                        }
                        let subformat: [u8; 16] = fmt[24..40]
                            .try_into()
                            .map_err(|_| "invalid extensible subformat GUID".to_string())?;
                        if subformat == KSDATAFORMAT_SUBTYPE_PCM {
                            WAVE_FORMAT_PCM
                        } else if subformat == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT {
                            WAVE_FORMAT_IEEE_FLOAT
                        } else {
                            return Err("unsupported WAVE_FORMAT_EXTENSIBLE subformat".to_string());
                        }
                    }
                    other => {
                        return Err(format!(
                            "unsupported RIFF/WAVE format tag {other} (expected 1=PCM, 3=IEEE_FLOAT, or 0xFFFE)"
                        ));
                    }
                };

                let format_supported = match (eff_format, bits_per_sample) {
                    (WAVE_FORMAT_PCM, 16) | (WAVE_FORMAT_PCM, 24) => true,
                    (WAVE_FORMAT_IEEE_FLOAT, 32) => true,
                    _ => false,
                };
                if !format_supported {
                    return Err(format!(
                        "unsupported WAV bit depth {bits_per_sample} for format {eff_format}"
                    ));
                }
                if channels == 0 || sample_rate_hz == 0 || sample_rate_hz > 768_000 {
                    return Err(format!(
                        "invalid WAV stream geometry: channels={channels}, sample_rate={sample_rate_hz}"
                    ));
                }
                let expected_align = channels
                    .checked_mul(bits_per_sample / 8)
                    .ok_or_else(|| "WAV block_align overflow".to_string())?;
                let expected_byte_rate = sample_rate_hz
                    .checked_mul(u32::from(expected_align))
                    .ok_or_else(|| "WAV byte_rate overflow".to_string())?;
                if block_align != expected_align || byte_rate != expected_byte_rate {
                    return Err(format!(
                        "corrupt WAV `fmt ` header: block_align={block_align} (expected {expected_align}), byte_rate={byte_rate} (expected {expected_byte_rate})"
                    ));
                }

                fmt_info = Some((
                    eff_format,
                    channels,
                    sample_rate_hz,
                    block_align,
                    bits_per_sample,
                ));
            }
            b"data" => {
                if data_slice.is_some() {
                    return Err("duplicate `data` chunk in RIFF/WAVE".to_string());
                }
                data_slice = Some(&bytes[header_end..chunk_end]);
            }
            _ => {}
        }

        // RIFF word-alignment pad byte (except when the final chunk hits declared_end cleanly)
        cursor = if chunk_end == declared_end {
            declared_end
        } else {
            let next = chunk_end
                .checked_add(chunk_size & 1)
                .ok_or_else(|| "RIFF chunk pad offset overflow".to_string())?;
            if next > declared_end {
                return Err("truncated RIFF chunk pad byte".to_string());
            }
            next
        };
    }

    let (eff_format, channels, sample_rate_hz, block_align, bits_per_sample) =
        fmt_info.ok_or_else(|| "missing `fmt ` chunk in RIFF/WAVE".to_string())?;
    let data = data_slice.ok_or_else(|| "missing `data` chunk in RIFF/WAVE".to_string())?;

    if data.is_empty() {
        return Err("RIFF/WAVE `data` chunk contains zero audio frames".to_string());
    }
    if data.len() % usize::from(block_align) != 0 {
        return Err(format!(
            "truncated or unaligned WAV `data` chunk: {} bytes not divisible by block_align={block_align}",
            data.len()
        ));
    }

    let bytes_per_sample = usize::from(bits_per_sample / 8);
    let sample_count = data.len() / bytes_per_sample;
    let mut samples = Vec::with_capacity(sample_count);

    match (eff_format, bits_per_sample) {
        (WAVE_FORMAT_PCM, 16) => {
            for chunk in data.chunks_exact(2) {
                let v = i16::from_le_bytes([chunk[0], chunk[1]]);
                samples.push(f32::from(v) / 32_768.0);
            }
        }
        (WAVE_FORMAT_PCM, 24) => {
            for chunk in data.chunks_exact(3) {
                let b0 = i32::from(chunk[0]);
                let b1 = i32::from(chunk[1]);
                let b2 = i32::from(chunk[2] as i8);
                let raw24 = (b2 << 16) | (b1 << 8) | b0;
                samples.push((f64::from(raw24) / 8_388_608.0) as f32);
            }
        }
        (WAVE_FORMAT_IEEE_FLOAT, 32) => {
            for chunk in data.chunks_exact(4) {
                let v = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                if !v.is_finite() {
                    return Err("IEEE Float32 WAV contains non-finite (NaN/Inf) sample".to_string());
                }
                samples.push(v);
            }
        }
        _ => unreachable!(),
    }

    AudioBufferF32::new(sample_rate_hz, channels, samples)
}

/// Decode RIFF/WAVE bytes and resample to canonical `48_000 Hz`.
pub fn read_wav_48khz_f32(bytes: &[u8]) -> Result<AudioBufferF32, String> {
    read_wav_f32(bytes)?.resample_to_48khz()
}

fn build_wav_bytes(
    buf: &AudioBufferF32,
    format_tag: u16,
    bits_per_sample: u16,
    payload: &[u8],
) -> Result<Vec<u8>, String> {
    if buf.samples.is_empty() {
        return Err("cannot encode empty AudioBufferF32 to WAV".to_string());
    }
    let ch = buf.channels;
    let sr = buf.sample_rate_hz;
    let block_align = ch
        .checked_mul(bits_per_sample / 8)
        .ok_or_else(|| "WAV block_align overflow".to_string())?;
    let byte_rate = sr
        .checked_mul(u32::from(block_align))
        .ok_or_else(|| "WAV byte_rate overflow".to_string())?;

    let pad_byte = payload.len() & 1;
    let data_size_u32 =
        u32::try_from(payload.len()).map_err(|_| "WAV data chunk exceeds 4 GiB RIFF limit")?;
    let riff_size_u32 = u32::try_from(36usize + payload.len() + pad_byte)
        .map_err(|_| "WAV file exceeds 4 GiB RIFF limit")?;

    let mut out = Vec::with_capacity(44 + payload.len() + pad_byte);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size_u32.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&format_tag.to_le_bytes());
    out.extend_from_slice(&ch.to_le_bytes());
    out.extend_from_slice(&sr.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_size_u32.to_le_bytes());
    out.extend_from_slice(payload);
    if pad_byte != 0 {
        out.push(0);
    }
    Ok(out)
}

/// Encode `AudioBufferF32` to signed 16-bit little-endian PCM RIFF/WAVE (`format=1`).
pub fn write_wav_pcm16(buf: &AudioBufferF32) -> Result<Vec<u8>, String> {
    if buf.samples.iter().any(|s| !s.is_finite()) {
        return Err("cannot encode non-finite samples to PCM16 WAV".to_string());
    }
    let mut payload = Vec::with_capacity(buf.samples.len() * 2);
    for &s in &buf.samples {
        let q = (f64::from(s) * 32_768.0)
            .round()
            .clamp(-32_768.0, 32_767.0) as i16;
        payload.extend_from_slice(&q.to_le_bytes());
    }
    build_wav_bytes(buf, WAVE_FORMAT_PCM, 16, &payload)
}

/// Encode `AudioBufferF32` to signed 24-bit little-endian PCM RIFF/WAVE (`format=1`).
pub fn write_wav_pcm24(buf: &AudioBufferF32) -> Result<Vec<u8>, String> {
    if buf.samples.iter().any(|s| !s.is_finite()) {
        return Err("cannot encode non-finite samples to PCM24 WAV".to_string());
    }
    let mut payload = Vec::with_capacity(buf.samples.len() * 3);
    for &s in &buf.samples {
        let q = (f64::from(s) * 8_388_608.0)
            .round()
            .clamp(-8_388_608.0, 8_388_607.0) as i32;
        let bytes = q.to_le_bytes();
        payload.extend_from_slice(&bytes[0..3]);
    }
    build_wav_bytes(buf, WAVE_FORMAT_PCM, 24, &payload)
}

/// Encode `AudioBufferF32` to IEEE 32-bit float little-endian RIFF/WAVE (`format=3`).
pub fn write_wav_f32(buf: &AudioBufferF32) -> Result<Vec<u8>, String> {
    if buf.samples.iter().any(|s| !s.is_finite()) {
        return Err("cannot encode non-finite samples to IEEE Float32 WAV".to_string());
    }
    let mut payload = Vec::with_capacity(buf.samples.len() * 4);
    for &s in &buf.samples {
        payload.extend_from_slice(&s.to_le_bytes());
    }
    build_wav_bytes(buf, WAVE_FORMAT_IEEE_FLOAT, 32, &payload)
}

// ============================================================================
// 2. QECP-87 Consent-Gated Offline TTS Subprocess Bridge
// ============================================================================

/// Local offline TTS engine selection (`piper`, `kokoro-cli`, or `SYNTH_OFFLINE_TTS_BIN`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OfflineTtsEngine {
    Auto,
    Piper,
    KokoroCli,
    CustomEnvBin,
}

impl OfflineTtsEngine {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto(SYNTH_OFFLINE_TTS_BIN|piper|kokoro-cli)",
            Self::Piper => "piper",
            Self::KokoroCli => "kokoro-cli",
            Self::CustomEnvBin => "SYNTH_OFFLINE_TTS_BIN",
        }
    }
}

/// Cryptographic human-dignity consent specification for TTS voice synthesis.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OfflineTtsConsentSpec {
    /// When `true`, voice derives from a living natural person and MUST verify a `7,385`-byte
    /// CNSA 2.0 QECP-87 (`Ed25519 + ML-DSA-87`) `.qecp` consent bundle.
    pub depicts_living_natural_person: bool,
    pub qecp87_consent_file: Option<PathBuf>,
    pub expected_project_did: Option<String>,
    pub expected_character_did: Option<String>,
    pub verification_unix_override: Option<u64>,
}

/// Offline TTS synthesis request; never falls back to synthetic sine waves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OfflineTtsRequest {
    pub text: String,
    pub engine: OfflineTtsEngine,
    pub model_path: PathBuf,
    pub binary_override: Option<PathBuf>,
    pub speaker_id: Option<String>,
    pub length_scale: f32,
    pub output_wav_path: Option<PathBuf>,
    pub consent: OfflineTtsConsentSpec,
}

/// Structured fail-closed diagnostic emitted when consent, binary, model, or subprocess fails.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfflineTtsDiagnostic {
    pub code: String,
    pub engine_attempted: String,
    pub searched_binaries: Vec<String>,
    pub model_path: String,
    pub consent_verified: bool,
    pub binary_found: bool,
    pub model_found: bool,
    pub message: String,
}

impl fmt::Display for OfflineTtsDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{}] {} (engine={}, model={}, consent_verified={}, binary_found={}, model_found={}, searched={:?})",
            self.code,
            self.message,
            self.engine_attempted,
            self.model_path,
            self.consent_verified,
            self.binary_found,
            self.model_found,
            self.searched_binaries
        )
    }
}

impl std::error::Error for OfflineTtsDiagnostic {}

impl From<OfflineTtsDiagnostic> for String {
    fn from(d: OfflineTtsDiagnostic) -> Self {
        d.to_string()
    }
}

/// Verified offline TTS synthesis result at canonical `48 kHz` studio rate.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OfflineTtsResult {
    pub engine_used: String,
    pub binary_path: PathBuf,
    pub model_path: PathBuf,
    pub consent_verified: bool,
    pub native_sample_rate_hz: u32,
    pub audio_48khz: AudioBufferF32,
    pub wav_blake3_hex: String,
}

/// Fail-closed QECP-87 (`Ed25519 + ML-DSA-87`) consent verification for TTS voices.
pub fn verify_offline_tts_consent(consent: &OfflineTtsConsentSpec) -> Result<bool, OfflineTtsDiagnostic> {
    if !consent.depicts_living_natural_person && consent.qecp87_consent_file.is_none() {
        return Ok(false);
    }

    let make_err = |code: &str, msg: String| OfflineTtsDiagnostic {
        code: code.to_string(),
        engine_attempted: "qecp87-consent-gate".to_string(),
        searched_binaries: Vec::new(),
        model_path: consent
            .qecp87_consent_file
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
        consent_verified: false,
        binary_found: false,
        model_found: false,
        message: msg,
    };

    let consent_path = consent.qecp87_consent_file.as_ref().ok_or_else(|| {
        make_err(
            "TTS_CONSENT_REQUIRED",
            "living natural-person voice synthesis requires a signed QECP-87 `.qecp` consent bundle"
                .to_string(),
        )
    })?;

    let wire = fs::read(consent_path).map_err(|e| {
        make_err(
            "TTS_CONSENT_FILE_UNREADABLE",
            format!(
                "failed to read QECP-87 consent bundle `{}`: {e}",
                consent_path.display()
            ),
        )
    })?;

    if wire.len() != SIGNED_VOICE_CONSENT_WIRE_LEN {
        return Err(make_err(
            "TTS_CONSENT_MALFORMED",
            format!(
                "QECP-87 consent bundle `{}` must be {SIGNED_VOICE_CONSENT_WIRE_LEN} bytes (got {})",
                consent_path.display(),
                wire.len()
            ),
        ));
    }

    let decoded = SignedVoiceConsentVaultEntry::decode_slice(&wire).map_err(|e| {
        make_err(
            "TTS_CONSENT_DECODE_FAILED",
            format!("QECP-87 consent decode failed closed: {e:?}"),
        )
    })?;

    let now_unix = consent.verification_unix_override.unwrap_or_else(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(1_800_000_000)
    });

    let claim = decoded.verify_to_consent_claim_zero_heap(
        now_unix,
        CONSENT_SCOPE_VOICE_SYNTHESIS,
        None,
    );

    if !(claim.qecp_ed25519_verified && claim.qecp_ml_dsa_87_verified) {
        return Err(make_err(
            "TTS_CONSENT_SIGNATURE_FAILED",
            "CNSA 2.0 dual-signature verification (Ed25519 + ML-DSA-87) failed closed".to_string(),
        ));
    }
    if claim.typed_as_owl_thing_or_artifact {
        return Err(make_err(
            "TTS_CONSENT_ONTOLOGY_VIOLATION",
            "living natural person cannot be typed as owl:Thing or PhysicalArtifact".to_string(),
        ));
    }
    if claim.consent_revoked {
        return Err(make_err(
            "TTS_CONSENT_REVOKED_OR_EXPIRED",
            "QECP-87 voice consent grant is revoked, expired, or lacks VOICE_SYNTHESIS scope"
                .to_string(),
        ));
    }
    if let Some(proj_did) = &consent.expected_project_did {
        if claim.consent_scope_project_did_hash != q_hash(proj_did) {
            return Err(make_err(
                "TTS_CONSENT_PROJECT_SCOPE_MISMATCH",
                format!("QECP-87 consent is not scoped to project `{proj_did}`"),
            ));
        }
    }
    if let Some(char_did) = &consent.expected_character_did {
        if claim.character_did_hash != q_hash(char_did) {
            return Err(make_err(
                "TTS_CONSENT_CHARACTER_MISMATCH",
                format!("QECP-87 consent does not match character `{char_did}`"),
            ));
        }
    }

    Ok(true)
}

fn find_executable_on_path(bin_name: &str) -> Option<PathBuf> {
    let p = Path::new(bin_name);
    if p.components().count() > 1 {
        return if p.is_file() {
            Some(p.to_path_buf())
        } else {
            None
        };
    }

    let path_env = env::var_os("PATH")?;
    let candidates: Vec<String> = if cfg!(windows) {
        if Path::new(bin_name).extension().is_some() {
            vec![bin_name.to_string()]
        } else {
            vec![
                bin_name.to_string(),
                format!("{bin_name}.exe"),
                format!("{bin_name}.cmd"),
                format!("{bin_name}.bat"),
            ]
        }
    } else {
        vec![bin_name.to_string()]
    };

    for dir in env::split_paths(&path_env) {
        for cand in &candidates {
            let full = dir.join(cand);
            if full.is_file() {
                return Some(full);
            }
        }
    }
    None
}

fn resolve_offline_tts_binary(
    req: &OfflineTtsRequest,
) -> (Option<(String, PathBuf)>, Vec<String>) {
    let mut searched = Vec::new();

    if let Some(explicit) = &req.binary_override {
        let s = explicit.to_string_lossy().to_string();
        searched.push(s.clone());
        if let Some(resolved) = find_executable_on_path(&s) {
            let engine = classify_binary_kind(&resolved);
            return (Some((engine, resolved)), searched);
        }
        return (None, searched);
    }

    let try_env = |searched: &mut Vec<String>| -> Option<(String, PathBuf)> {
        if let Ok(env_bin) = env::var("SYNTH_OFFLINE_TTS_BIN") {
            let trimmed = env_bin.trim();
            if !trimmed.is_empty() {
                searched.push(format!("env:SYNTH_OFFLINE_TTS_BIN={trimmed}"));
                if let Some(resolved) = find_executable_on_path(trimmed) {
                    let kind = classify_binary_kind(&resolved);
                    return Some((kind, resolved));
                }
            }
        } else {
            searched.push("env:SYNTH_OFFLINE_TTS_BIN(unset)".to_string());
        }
        None
    };

    match req.engine {
        OfflineTtsEngine::CustomEnvBin => {
            let found = try_env(&mut searched);
            (found, searched)
        }
        OfflineTtsEngine::Piper => {
            searched.push("piper".to_string());
            let found = find_executable_on_path("piper").map(|p| ("piper".to_string(), p));
            (found, searched)
        }
        OfflineTtsEngine::KokoroCli => {
            searched.push("kokoro-cli".to_string());
            let found = find_executable_on_path("kokoro-cli").map(|p| ("kokoro-cli".to_string(), p));
            (found, searched)
        }
        OfflineTtsEngine::Auto => {
            if let Some(found) = try_env(&mut searched) {
                return (Some(found), searched);
            }
            searched.push("piper".to_string());
            if let Some(p) = find_executable_on_path("piper") {
                return (Some(("piper".to_string(), p)), searched);
            }
            searched.push("kokoro-cli".to_string());
            if let Some(p) = find_executable_on_path("kokoro-cli") {
                return (Some(("kokoro-cli".to_string(), p)), searched);
            }
            (None, searched)
        }
    }
}

fn classify_binary_kind(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("custom")
        .to_ascii_lowercase();
    if stem.contains("piper") {
        "piper".to_string()
    } else if stem.contains("kokoro") {
        "kokoro-cli".to_string()
    } else {
        "custom-offline-tts".to_string()
    }
}

/// Invoke a verified local offline TTS subprocess (`piper`, `kokoro-cli`, or `SYNTH_OFFLINE_TTS_BIN`)
/// and return canonical `48 kHz` PCM audio. Fails closed when binary, voice model, or QECP-87 consent
/// is missing or invalid; NEVER synthesizes sine-wave placeholder dialogue.
pub fn synthesize_offline_tts_wav(
    req: &OfflineTtsRequest,
) -> Result<OfflineTtsResult, OfflineTtsDiagnostic> {
    let consent_verified = verify_offline_tts_consent(&req.consent)?;

    let model_str = req.model_path.to_string_lossy().to_string();
    let model_found = !req.model_path.as_os_str().is_empty() && req.model_path.is_file();

    if req.text.trim().is_empty() {
        return Err(OfflineTtsDiagnostic {
            code: "TTS_EMPTY_TRANSCRIPT".to_string(),
            engine_attempted: req.engine.as_str().to_string(),
            searched_binaries: Vec::new(),
            model_path: model_str,
            consent_verified,
            binary_found: false,
            model_found,
            message: "offline TTS request text must not be empty".to_string(),
        });
    }
    if !req.length_scale.is_finite() || !(0.25..=4.0).contains(&req.length_scale) {
        return Err(OfflineTtsDiagnostic {
            code: "TTS_INVALID_LENGTH_SCALE".to_string(),
            engine_attempted: req.engine.as_str().to_string(),
            searched_binaries: Vec::new(),
            model_path: model_str,
            consent_verified,
            binary_found: false,
            model_found,
            message: format!(
                "length_scale must be finite in [0.25, 4.0] (got {})",
                req.length_scale
            ),
        });
    }

    let (resolved_opt, searched) = resolve_offline_tts_binary(req);
    let Some((engine_kind, bin_path)) = resolved_opt else {
        return Err(OfflineTtsDiagnostic {
            code: if model_found {
                "TTS_BINARY_NOT_FOUND"
            } else {
                "TTS_BINARY_AND_MODEL_NOT_FOUND"
            }
            .to_string(),
            engine_attempted: req.engine.as_str().to_string(),
            searched_binaries: searched,
            model_path: model_str,
            consent_verified,
            binary_found: false,
            model_found,
            message: "no local offline TTS binary (`piper`, `kokoro-cli`, or `SYNTH_OFFLINE_TTS_BIN`) found; failing closed without placeholder synthesis".to_string(),
        });
    };

    if !model_found {
        return Err(OfflineTtsDiagnostic {
            code: "TTS_MODEL_NOT_FOUND".to_string(),
            engine_attempted: engine_kind,
            searched_binaries: searched,
            model_path: model_str,
            consent_verified,
            binary_found: true,
            model_found: false,
            message: format!(
                "explicit offline TTS voice model file `{}` does not exist",
                req.model_path.display()
            ),
        });
    }

    let (out_path, cleanup_temp) = match &req.output_wav_path {
        Some(p) => (p.clone(), false),
        None => {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let tmp = env::temp_dir().join(format!(
                "synth_offline_tts_{}_{stamp}.wav",
                std::process::id()
            ));
            (tmp, true)
        }
    };

    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| OfflineTtsDiagnostic {
                code: "TTS_OUTPUT_DIR_CREATE_FAILED".to_string(),
                engine_attempted: engine_kind.clone(),
                searched_binaries: searched.clone(),
                model_path: model_str.clone(),
                consent_verified,
                binary_found: true,
                model_found: true,
                message: format!("failed to create output dir `{}`: {e}", parent.display()),
            })?;
        }
    }

    let mut cmd = Command::new(&bin_path);
    let use_stdin = match engine_kind.as_str() {
        "piper" => {
            cmd.arg("--model")
                .arg(&req.model_path)
                .arg("--output_file")
                .arg(&out_path)
                .arg("--length_scale")
                .arg(format!("{:.4}", req.length_scale));
            if let Some(spk) = &req.speaker_id {
                cmd.arg("--speaker").arg(spk);
            }
            true
        }
        "kokoro-cli" => {
            let speed = (1.0 / req.length_scale).clamp(0.25, 4.0);
            cmd.arg("--model")
                .arg(&req.model_path)
                .arg("--text")
                .arg(&req.text)
                .arg("--output")
                .arg(&out_path)
                .arg("--speed")
                .arg(format!("{speed:.4}"));
            if let Some(spk) = &req.speaker_id {
                cmd.arg("--voice").arg(spk);
            }
            false
        }
        _ => {
            cmd.arg("--model")
                .arg(&req.model_path)
                .arg("--output")
                .arg(&out_path)
                .arg("--length-scale")
                .arg(format!("{:.4}", req.length_scale));
            if let Some(spk) = &req.speaker_id {
                cmd.arg("--speaker").arg(spk);
            }
            true
        }
    };

    cmd.stdin(if use_stdin {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|e| OfflineTtsDiagnostic {
        code: "TTS_SUBPROCESS_SPAWN_FAILED".to_string(),
        engine_attempted: engine_kind.clone(),
        searched_binaries: searched.clone(),
        model_path: model_str.clone(),
        consent_verified,
        binary_found: true,
        model_found: true,
        message: format!("failed to spawn `{}`: {e}", bin_path.display()),
    })?;

    if use_stdin {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(req.text.as_bytes());
            let _ = stdin.write_all(b"\n");
        }
    }

    let output = child.wait_with_output().map_err(|e| OfflineTtsDiagnostic {
        code: "TTS_SUBPROCESS_WAIT_FAILED".to_string(),
        engine_attempted: engine_kind.clone(),
        searched_binaries: searched.clone(),
        model_path: model_str.clone(),
        consent_verified,
        binary_found: true,
        model_found: true,
        message: format!("offline TTS subprocess wait failed: {e}"),
    })?;

    if !output.status.success() {
        if cleanup_temp {
            let _ = fs::remove_file(&out_path);
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(OfflineTtsDiagnostic {
            code: "TTS_SUBPROCESS_NONZERO_EXIT".to_string(),
            engine_attempted: engine_kind,
            searched_binaries: searched,
            model_path: model_str,
            consent_verified,
            binary_found: true,
            model_found: true,
            message: format!(
                "offline TTS exited with status {:?}: {}",
                output.status.code(),
                stderr.trim()
            ),
        });
    }

    let wav_bytes = fs::read(&out_path).map_err(|e| {
        if cleanup_temp {
            let _ = fs::remove_file(&out_path);
        }
        OfflineTtsDiagnostic {
            code: "TTS_OUTPUT_WAV_MISSING".to_string(),
            engine_attempted: engine_kind.clone(),
            searched_binaries: searched.clone(),
            model_path: model_str.clone(),
            consent_verified,
            binary_found: true,
            model_found: true,
            message: format!(
                "offline TTS succeeded but output WAV `{}` unreadable: {e}",
                out_path.display()
            ),
        }
    })?;
    if cleanup_temp {
        let _ = fs::remove_file(&out_path);
    }

    let wav_blake3_hex = blake3::hash(&wav_bytes).to_hex().to_string();
    let native_buf = read_wav_f32(&wav_bytes).map_err(|e| OfflineTtsDiagnostic {
        code: "TTS_OUTPUT_WAV_INVALID".to_string(),
        engine_attempted: engine_kind.clone(),
        searched_binaries: searched.clone(),
        model_path: model_str.clone(),
        consent_verified,
        binary_found: true,
        model_found: true,
        message: format!("offline TTS produced invalid RIFF/WAVE output: {e}"),
    })?;
    let native_sr = native_buf.sample_rate_hz;
    let audio_48khz = native_buf.resample_to_48khz().map_err(|e| OfflineTtsDiagnostic {
        code: "TTS_RESAMPLE_FAILED".to_string(),
        engine_attempted: engine_kind.clone(),
        searched_binaries: searched.clone(),
        model_path: model_str.clone(),
        consent_verified,
        binary_found: true,
        model_found: true,
        message: format!("failed to resample TTS output to 48 kHz: {e}"),
    })?;

    Ok(OfflineTtsResult {
        engine_used: engine_kind,
        binary_path: bin_path,
        model_path: req.model_path.clone(),
        consent_verified,
        native_sample_rate_hz: native_sr,
        audio_48khz,
        wav_blake3_hex,
    })
}

// ============================================================================
// 3. Forced Phoneme/Word Alignment (VAD + ZCR -> Integer Flicks, SMIL/TTML/VTT)
// ============================================================================

/// Word span aligned to actual PCM dialogue energy in exact integer flicks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlignedWordSpan {
    pub word_index: usize,
    pub word: String,
    pub estimated_phoneme_count: usize,
    pub start_sample: usize,
    pub end_sample: usize,
    pub start_flick: u64,
    pub end_flick: u64,
    pub mean_rms_dbfs: f32,
    pub mean_zcr: f32,
    pub speech_confidence: f32,
}

/// Exact flick-to-sample conversion for arbitrary `sample_rate_hz`.
#[inline]
pub fn flicks_to_samples(flicks: u64, sample_rate_hz: u32) -> usize {
    let sr = u128::from(sample_rate_hz.max(1));
    let fps = u128::from(FLICKS_PER_SECOND);
    ((u128::from(flicks) * sr + fps / 2) / fps) as usize
}

/// Exact integer flick-to-sample conversion at canonical `48_000 Hz` (`14_700` flicks/sample).
#[inline]
pub fn flicks_to_samples_48khz(flicks: u64) -> usize {
    let step = u128::from(FLICKS_PER_SAMPLE_48KHZ);
    ((u128::from(flicks) + step / 2) / step) as usize
}

/// Exact integer sample-to-flick conversion at canonical `48_000 Hz`.
#[inline]
pub fn samples_to_flicks_48khz(samples: usize) -> u64 {
    (samples as u64).saturating_mul(FLICKS_PER_SAMPLE_48KHZ)
}

#[inline]
fn samples_to_flicks(sample_idx: usize, sample_rate_hz: u32) -> u64 {
    let sr = u128::from(sample_rate_hz.max(1));
    (((sample_idx as u128) * u128::from(FLICKS_PER_SECOND) + sr / 2) / sr) as u64
}

/// Format integer flicks as `HH:MM:SS.mmm` clock string for SMIL 3.0 / TTML 2 / WebVTT.
pub fn format_flicks_clock_hms_ms(flicks: u64) -> String {
    let half_ms = u128::from(FLICKS_PER_SECOND) / 2000;
    let total_ms = ((u128::from(flicks) * 1000 + half_ms) / u128::from(FLICKS_PER_SECOND)) as u64;
    let ms = total_ms % 1000;
    let total_s = total_ms / 1000;
    let s = total_s % 60;
    let m = (total_s / 60) % 60;
    let h = total_s / 3600;
    format!("{h:02}:{m:02}:{s:02}.{ms:03}")
}

fn estimate_word_phonemes_and_weight(word: &str) -> (usize, f64) {
    let mut phonemes = 0usize;
    let mut prev_vowel = false;
    let mut alpha_count = 0usize;
    let mut fricative_bonus = 0.0f64;

    for ch in word.chars() {
        let lc = ch.to_ascii_lowercase();
        if lc.is_ascii_alphabetic() {
            alpha_count += 1;
            let is_vowel = matches!(lc, 'a' | 'e' | 'i' | 'o' | 'u' | 'y');
            if is_vowel {
                if !prev_vowel {
                    phonemes += 2; // syllable nucleus + transition
                }
                prev_vowel = true;
            } else {
                phonemes += 1;
                prev_vowel = false;
                if matches!(lc, 's' | 'z' | 'f' | 'v' | 'h') {
                    fricative_bonus += 0.25;
                }
            }
        } else if lc.is_ascii_digit() {
            alpha_count += 1;
            phonemes += 3;
        }
    }

    let pause_tail = if word.ends_with('.') || word.ends_with('!') || word.ends_with('?') {
        0.9
    } else if word.ends_with(',') || word.ends_with(';') || word.ends_with(':') {
        0.45
    } else {
        0.0
    };
    let est_phon = phonemes.max(alpha_count.max(1));
    let weight = (est_phon as f64) + fricative_bonus + pause_tail;
    (est_phon, weight.max(1.0))
}

#[derive(Clone, Copy, Debug)]
struct SpeechIsland {
    start_frame: usize,
    end_frame: usize,
    energy_sum: f64,
}

/// Align transcript words to actual PCM dialogue speech activity via short-time RMS energy +
/// Zero-Crossing Rate (ZCR) segmentation, producing exact integer flick intervals.
pub fn align_transcript_to_audio_flicks(
    transcript: &str,
    audio: &AudioBufferF32,
    base_offset_flicks: u64,
) -> Result<Vec<AlignedWordSpan>, String> {
    let words: Vec<&str> = transcript.split_whitespace().collect();
    if words.is_empty() {
        return Err("cannot align empty transcript".to_string());
    }
    let mono = audio.to_mono_samples();
    let total_samples = mono.len();
    if total_samples == 0 {
        return Err("cannot align transcript to empty audio waveform".to_string());
    }
    if total_samples < words.len() {
        return Err(format!(
            "audio too short ({total_samples} samples) for {} transcript words",
            words.len()
        ));
    }

    let sr = audio.sample_rate_hz.max(8_000) as usize;
    let hop_samples = (sr / 100).clamp(32, total_samples.max(32)); // ~10 ms
    let win_samples = (sr / 50).clamp(hop_samples, total_samples); // ~20 ms
    let num_frames = if total_samples <= win_samples {
        1
    } else {
        (total_samples - win_samples) / hop_samples + 1
    };

    let mut frame_rms = Vec::with_capacity(num_frames);
    let mut frame_zcr = Vec::with_capacity(num_frames);
    let mut frame_score = Vec::with_capacity(num_frames);

    for f in 0..num_frames {
        let s0 = (f * hop_samples).min(total_samples.saturating_sub(1));
        let s1 = (s0 + win_samples).min(total_samples);
        let slice = &mono[s0..s1];
        let mut sq = 0.0f64;
        let mut crossings = 0usize;
        for (idx, &v) in slice.iter().enumerate() {
            let vd = f64::from(v);
            sq += vd * vd;
            if idx > 0 && ((slice[idx - 1] >= 0.0) != (v >= 0.0)) {
                crossings += 1;
            }
        }
        let rms = (sq / (slice.len().max(1) as f64)).sqrt();
        let zcr = if slice.len() > 1 {
            (crossings as f64) / ((slice.len() - 1) as f64)
        } else {
            0.0
        };
        // Voiced speech weights RMS higher when ZCR is within speech band (<= 0.40)
        let speech_band = if zcr <= 0.40 { 1.0 } else { 0.65 };
        frame_rms.push(rms);
        frame_zcr.push(zcr);
        frame_score.push(rms * speech_band);
    }

    let mut sorted_rms = frame_rms.clone();
    sorted_rms.sort_by(|a, b| a.total_cmp(b));
    let p10 = sorted_rms[(sorted_rms.len() * 10) / 100];
    let p95 = sorted_rms[((sorted_rms.len() * 95) / 100).min(sorted_rms.len() - 1)];
    if p95 < 1.0e-5 {
        return Err(
            "audio waveform contains no detectable speech RMS energy for forced alignment"
                .to_string(),
        );
    }

    let threshold = (p10 * 2.5).max(p95 * 0.08).max(1.0e-4);
    let mut active = vec![false; num_frames];
    for (i, &r) in frame_rms.iter().enumerate() {
        active[i] = r >= threshold;
    }

    // Hangover bridge: fill micro-gaps <= 50 ms (5 frames) inside active speech phrases
    let max_gap_frames = 5usize;
    let mut idx = 0usize;
    while idx < num_frames {
        if active[idx] {
            idx += 1;
            continue;
        }
        let gap_start = idx;
        while idx < num_frames && !active[idx] {
            idx += 1;
        }
        let gap_len = idx - gap_start;
        if gap_start > 0 && idx < num_frames && gap_len <= max_gap_frames {
            for flag in &mut active[gap_start..idx] {
                *flag = true;
            }
        }
    }

    let mut islands = Vec::new();
    let mut f = 0usize;
    while f < num_frames {
        if !active[f] {
            f += 1;
            continue;
        }
        let start = f;
        let mut e_sum = 0.0f64;
        while f < num_frames && active[f] {
            e_sum += frame_score[f].max(1.0e-6);
            f += 1;
        }
        islands.push(SpeechIsland {
            start_frame: start,
            end_frame: f,
            energy_sum: e_sum,
        });
    }

    if islands.is_empty() {
        islands.push(SpeechIsland {
            start_frame: 0,
            end_frame: num_frames,
            energy_sum: frame_score.iter().sum::<f64>().max(1.0e-6),
        });
    }

    // If more speech islands than words, merge the two closest (or smallest-gap) islands until M <= N
    while islands.len() > words.len() && islands.len() >= 2 {
        let mut best_pair = 0usize;
        let mut best_gap = usize::MAX;
        for p in 0..(islands.len() - 1) {
            let gap = islands[p + 1].start_frame.saturating_sub(islands[p].end_frame);
            if gap < best_gap {
                best_gap = gap;
                best_pair = p;
            }
        }
        let merged = SpeechIsland {
            start_frame: islands[best_pair].start_frame,
            end_frame: islands[best_pair + 1].end_frame,
            energy_sum: islands[best_pair].energy_sum + islands[best_pair + 1].energy_sum,
        };
        islands[best_pair] = merged;
        islands.remove(best_pair + 1);
    }

    let word_meta: Vec<(usize, f64)> = words
        .iter()
        .map(|w| estimate_word_phonemes_and_weight(w))
        .collect();
    let total_island_energy: f64 = islands.iter().map(|isl| isl.energy_sum).sum::<f64>().max(1.0e-9);

    // Partition words across speech islands proportionally to acoustic energy, guaranteeing >= 1 word/island
    let m = islands.len();
    let n = words.len();
    let mut counts = vec![1usize; m];
    let mut rem_words = n - m;
    if rem_words > 0 {
        let mut fractional: Vec<(usize, f64)> = Vec::with_capacity(m);
        for (i, isl) in islands.iter().enumerate() {
            let ideal = (isl.energy_sum / total_island_energy) * (n as f64);
            let extra = (ideal - 1.0).max(0.0).floor() as usize;
            let give = extra.min(rem_words);
            counts[i] += give;
            rem_words -= give;
            fractional.push((i, ideal - (counts[i] as f64)));
        }
        while rem_words > 0 {
            fractional.sort_by(|a, b| b.1.total_cmp(&a.1));
            let target_i = fractional[0].0;
            counts[target_i] += 1;
            fractional[0].1 -= 1.0;
            rem_words -= 1;
        }
    }

    // Assign exact sample spans inside each island using cumulative energy + acoustic valley snapping
    let mut spans = Vec::with_capacity(n);
    let mut word_cursor = 0usize;
    let mut prev_end_sample = 0usize;

    for (isl_idx, isl) in islands.iter().enumerate() {
        let k_words = counts[isl_idx];
        let w_end = word_cursor + k_words;
        let isl_start_samp = (isl.start_frame * hop_samples).max(prev_end_sample);
        let isl_end_samp = if isl.end_frame >= num_frames {
            total_samples
        } else {
            ((isl.end_frame - 1) * hop_samples + win_samples).min(total_samples)
        }
        .max(isl_start_samp + k_words);

        let local_weights: Vec<f64> = word_meta[word_cursor..w_end]
            .iter()
            .map(|&(_, w)| w)
            .collect();
        let local_w_sum: f64 = local_weights.iter().sum::<f64>().max(1.0);

        let f0 = isl.start_frame;
        let f1 = isl.end_frame.max(f0 + 1);
        let f_len = f1 - f0;
        let mut cum_e = Vec::with_capacity(f_len + 1);
        cum_e.push(0.0f64);
        let mut acc = 0.0f64;
        for ff in f0..f1 {
            acc += frame_score[ff].max(1.0e-6);
            cum_e.push(acc);
        }
        let cum_tot = acc.max(1.0e-9);

        let mut boundaries = Vec::with_capacity(k_words + 1);
        boundaries.push(isl_start_samp);

        let mut w_acc = 0.0f64;
        for (local_i, &lw) in local_weights.iter().enumerate().take(k_words.saturating_sub(1)) {
            w_acc += lw;
            let target_frac = (w_acc / local_w_sum).clamp(0.0, 1.0);
            let target_e = target_frac * cum_tot;
            // Find frame where cumulative acoustic energy crosses target_e
            let mut target_f_off = cum_e
                .iter()
                .position(|&c| c >= target_e)
                .unwrap_or(f_len / 2);
            target_f_off = target_f_off.clamp(1, f_len.saturating_sub(1));

            // Snap within +/- 25% of average word frames to local RMS*(1+0.5*ZCR) acoustic dip
            let avg_f_per_word = (f_len / k_words.max(1)).max(2);
            let radius = (avg_f_per_word / 3).max(1);
            let s_lo = target_f_off.saturating_sub(radius).max(1);
            let s_hi = (target_f_off + radius).min(f_len.saturating_sub(1));
            let mut best_off = target_f_off;
            let mut best_val = f64::INFINITY;
            for off in s_lo..=s_hi {
                let ff = f0 + off;
                let valley_cost = frame_rms[ff] * (1.0 + 0.5 * frame_zcr[ff]);
                if valley_cost < best_val {
                    best_val = valley_cost;
                    best_off = off;
                }
            }

            let min_s = *boundaries.last().unwrap() + 1;
            let max_s = isl_end_samp.saturating_sub(k_words - 1 - local_i);
            let raw_s = (f0 + best_off) * hop_samples;
            boundaries.push(raw_s.clamp(min_s, max_s.max(min_s)));
        }
        boundaries.push(isl_end_samp);

        for local_i in 0..k_words {
            let s0 = boundaries[local_i];
            let s1 = boundaries[local_i + 1].max(s0 + 1).min(total_samples);
            let mut sq_sum = 0.0f64;
            let mut zcr_cnt = 0usize;
            for pos in s0..s1 {
                let v = f64::from(mono[pos]);
                sq_sum += v * v;
                if pos > s0 && ((mono[pos - 1] >= 0.0) != (mono[pos] >= 0.0)) {
                    zcr_cnt += 1;
                }
            }
            let len_s = (s1 - s0).max(1);
            let mean_rms = (sq_sum / (len_s as f64)).sqrt();
            let mean_rms_dbfs = (20.0 * mean_rms.max(1.0e-7).log10()) as f32;
            let mean_zcr = if len_s > 1 {
                (zcr_cnt as f32) / ((len_s - 1) as f32)
            } else {
                0.0
            };
            let conf = ((mean_rms / p95.max(1.0e-5)).clamp(0.1, 1.0)) as f32;

            let global_idx = word_cursor + local_i;
            let start_flick = base_offset_flicks.saturating_add(samples_to_flicks(s0, audio.sample_rate_hz));
            let end_flick = base_offset_flicks
                .saturating_add(samples_to_flicks(s1, audio.sample_rate_hz))
                .max(start_flick + 1);

            spans.push(AlignedWordSpan {
                word_index: global_idx,
                word: words[global_idx].to_string(),
                estimated_phoneme_count: word_meta[global_idx].0,
                start_sample: s0,
                end_sample: s1,
                start_flick,
                end_flick,
                mean_rms_dbfs,
                mean_zcr,
                speech_confidence: conf,
            });
            prev_end_sample = s1;
        }

        word_cursor = w_end;
    }

    Ok(spans)
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Emit W3C SMIL 3.0 Media Overlays (`<smil>`/`<seq>`/`<par>`) referencing exact aligned flick intervals.
pub fn emit_smil3_audio_overlay(
    audio_src: &str,
    text_src: &str,
    spans: &[AlignedWordSpan],
    seq_id: &str,
) -> Result<String, String> {
    if spans.is_empty() {
        return Err("cannot emit SMIL 3.0 overlay with zero aligned spans".to_string());
    }
    let clean_seq = if seq_id.trim().is_empty() {
        "seq_audio_overlay"
    } else {
        seq_id.trim()
    };
    let mut xml = String::with_capacity(256 + spans.len() * 140);
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str(
        "<smil xmlns=\"http://www.w3.org/ns/SMIL\" xmlns:epub=\"http://www.idpf.org/2007/ops\" version=\"3.0\">\n",
    );
    xml.push_str("  <body>\n");
    xml.push_str(&format!(
        "    <seq id=\"{}\" epub:textref=\"{}\">\n",
        xml_escape(clean_seq),
        xml_escape(text_src)
    ));
    let esc_audio = xml_escape(audio_src);
    let esc_text = xml_escape(text_src);
    for span in spans {
        let begin = format_flicks_clock_hms_ms(span.start_flick);
        let end = format_flicks_clock_hms_ms(span.end_flick);
        let wid = span.word_index + 1;
        xml.push_str(&format!(
            "      <par id=\"par_{wid:04}\"><text src=\"{esc_text}#word_{wid:04}\"/><audio src=\"{esc_audio}\" clipBegin=\"{begin}\" clipEnd=\"{end}\"/></par>\n"
        ));
    }
    xml.push_str("    </seq>\n  </body>\n</smil>\n");
    Ok(xml)
}

/// Emit synchronized W3C TTML 2 XML and WebVTT caption tracks from aligned word spans.
pub fn emit_ttml2_and_webvtt(
    title: &str,
    bcp47_lang: &str,
    fps: u32,
    spans: &[AlignedWordSpan],
    max_words_per_cue: usize,
) -> Result<(String, String), String> {
    if spans.is_empty() {
        return Err("cannot emit TTML 2 / WebVTT with zero aligned spans".to_string());
    }
    let cap_words = max_words_per_cue.max(1);
    let pause_split_flicks = FLICKS_PER_SECOND / 3; // 333 ms pause triggers a new subtitle cue

    let mut groups: Vec<&[AlignedWordSpan]> = Vec::new();
    let mut g_start = 0usize;
    for i in 0..spans.len() {
        let len_now = i - g_start + 1;
        let ends_sentence = spans[i].word.ends_with('.')
            || spans[i].word.ends_with('!')
            || spans[i].word.ends_with('?');
        let pause_after = spans
            .get(i + 1)
            .is_some_and(|next| next.start_flick.saturating_sub(spans[i].end_flick) >= pause_split_flicks);
        if len_now >= cap_words || ends_sentence || pause_after || i + 1 == spans.len() {
            groups.push(&spans[g_start..=i]);
            g_start = i + 1;
        }
    }

    let safe_lang = if bcp47_lang.trim().is_empty() {
        "en"
    } else {
        bcp47_lang.trim()
    };

    let mut ttml = String::with_capacity(512 + spans.len() * 96);
    ttml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    ttml.push_str(&format!(
        "<tt xmlns=\"http://www.w3.org/ns/ttml\" xmlns:ttp=\"http://www.w3.org/ns/ttml#parameter\" xmlns:tts=\"http://www.w3.org/ns/ttml#styling\" xmlns:ttm=\"http://www.w3.org/ns/ttml#metadata\" ttp:timeBase=\"media\" ttp:frameRate=\"{}\" xml:lang=\"{}\">\n",
        fps.max(1),
        xml_escape(safe_lang)
    ));
    ttml.push_str("  <head>\n    <metadata>\n");
    ttml.push_str(&format!(
        "      <ttm:title>{}</ttm:title>\n",
        xml_escape(title)
    ));
    ttml.push_str(
        "      <ttm:copyright>Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0</ttm:copyright>\n",
    );
    ttml.push_str("    </metadata>\n    <styling>\n");
    ttml.push_str(
        "      <style xml:id=\"s_default\" tts:color=\"#FFFFFF\" tts:backgroundColor=\"#101418\" tts:fontFamily=\"sansSerif\" tts:fontSize=\"100%\" tts:textAlign=\"center\"/>\n",
    );
    ttml.push_str("    </styling>\n    <layout>\n");
    ttml.push_str(
        "      <region xml:id=\"r_bottom\" tts:origin=\"8% 78%\" tts:extent=\"84% 16%\" tts:displayAlign=\"after\"/>\n",
    );
    ttml.push_str("    </layout>\n  </head>\n");
    ttml.push_str("  <body region=\"r_bottom\" style=\"s_default\">\n    <div>\n");

    let mut vtt = String::with_capacity(256 + spans.len() * 64);
    vtt.push_str(&format!(
        "WEBVTT - {}\nKind: captions\nLanguage: {safe_lang}\n\n",
        title.replace('\n', " ")
    ));

    for (cue_idx, grp) in groups.iter().enumerate() {
        let cue_begin = format_flicks_clock_hms_ms(grp[0].start_flick);
        let cue_end = format_flicks_clock_hms_ms(grp[grp.len() - 1].end_flick);
        let cue_num = cue_idx + 1;

        ttml.push_str(&format!(
            "      <p xml:id=\"cue_{cue_num:04}\" begin=\"{cue_begin}\" end=\"{cue_end}\">"
        ));
        vtt.push_str(&format!("cue_{cue_num:04}\n{cue_begin} --> {cue_end}\n"));

        for (wi, w) in grp.iter().enumerate() {
            let wb = format_flicks_clock_hms_ms(w.start_flick);
            let we = format_flicks_clock_hms_ms(w.end_flick);
            let safe_word = w.word.replace("-->", "->");
            if wi > 0 {
                ttml.push(' ');
                vtt.push(' ');
            }
            ttml.push_str(&format!(
                "<span begin=\"{wb}\" end=\"{we}\">{}</span>",
                xml_escape(&safe_word)
            ));
            vtt.push_str(&format!("<{wb}>{safe_word}"));
        }
        ttml.push_str("</p>\n");
        vtt.push_str("\n\n");
    }

    ttml.push_str("    </div>\n  </body>\n</tt>\n");
    Ok((ttml, vtt))
}

// ============================================================================
// 4. Spatial Audio Engine: RIR, UPOLA FFT Convolution, 1st-Order Ambisonics & HRTF
// ============================================================================

/// Physical shoebox room geometry and boundary absorption parameters for Allen-Berkley RIR.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoomAcousticSpec {
    pub dimensions_m: [f32; 3],
    pub source_pos_m: [f32; 3],
    pub listener_pos_m: [f32; 3],
    /// Random-incidence absorption `[x0, x1, y0, y1, z0, z1]` in `[0.005, 0.999]`.
    pub wall_absorption: [f32; 6],
    /// Reflection order `N` for 3D image-source reflections (`1..=10`).
    pub image_order: u8,
    pub temperature_c: f32,
    pub sample_rate_hz: u32,
    pub duration_s: Option<f32>,
    pub include_diffuse_tail: bool,
}

impl Default for RoomAcousticSpec {
    fn default() -> Self {
        Self {
            dimensions_m: [7.2, 5.4, 3.1],
            source_pos_m: [2.1, 2.7, 1.5],
            listener_pos_m: [5.0, 2.7, 1.5],
            wall_absorption: [0.18, 0.22, 0.16, 0.16, 0.35, 0.14],
            image_order: 4,
            temperature_c: 20.0,
            sample_rate_hz: CANONICAL_SAMPLE_RATE_HZ,
            duration_s: None,
            include_diffuse_tail: true,
        }
    }
}

/// Generate a physical 3D image-source + Eyring-calibrated diffuse-tail Room Impulse Response (RIR).
pub fn generate_room_impulse_response(spec: &RoomAcousticSpec) -> Result<AudioBufferF32, String> {
    if spec.sample_rate_hz < 8_000 {
        return Err("RIR sample_rate_hz must be >= 8000".to_string());
    }
    if !spec.temperature_c.is_finite() || !(-40.0..=60.0).contains(&spec.temperature_c) {
        return Err("temperature_c must be finite in [-40, 60] C".to_string());
    }
    for (i, &dim) in spec.dimensions_m.iter().enumerate() {
        if !dim.is_finite() || dim < 0.5 {
            return Err(format!("room dimension[{i}] must be finite >= 0.5 m (got {dim})"));
        }
        let sp = spec.source_pos_m[i];
        let lp = spec.listener_pos_m[i];
        if !sp.is_finite() || sp <= 0.0 || sp >= dim || !lp.is_finite() || lp <= 0.0 || lp >= dim {
            return Err(format!(
                "source/listener axis[{i}] must lie strictly inside (0, {dim}) m"
            ));
        }
    }
    for (i, &alpha) in spec.wall_absorption.iter().enumerate() {
        if !alpha.is_finite() || !(0.005..=0.999).contains(&alpha) {
            return Err(format!(
                "wall_absorption[{i}] must be finite in [0.005, 0.999] (got {alpha})"
            ));
        }
    }

    let lx = f64::from(spec.dimensions_m[0]);
    let ly = f64::from(spec.dimensions_m[1]);
    let lz = f64::from(spec.dimensions_m[2]);
    let sx = f64::from(spec.source_pos_m[0]);
    let sy = f64::from(spec.source_pos_m[1]);
    let sz = f64::from(spec.source_pos_m[2]);
    let rx = f64::from(spec.listener_pos_m[0]);
    let ry = f64::from(spec.listener_pos_m[1]);
    let rz = f64::from(spec.listener_pos_m[2]);

    let c = 331.3 + 0.606 * f64::from(spec.temperature_c);
    let sr = f64::from(spec.sample_rate_hz);

    let area_yz = ly * lz;
    let area_xz = lx * lz;
    let area_xy = lx * ly;
    let total_area = 2.0 * (area_yz + area_xz + area_xy);
    let volume = lx * ly * lz;
    let weighted_abs = area_yz * (f64::from(spec.wall_absorption[0]) + f64::from(spec.wall_absorption[1]))
        + area_xz * (f64::from(spec.wall_absorption[2]) + f64::from(spec.wall_absorption[3]))
        + area_xy * (f64::from(spec.wall_absorption[4]) + f64::from(spec.wall_absorption[5]));
    let alpha_bar = (weighted_abs / total_area).clamp(0.005, 0.995);
    let rt60_eyring = ((55.25 * volume) / (c * (-total_area * (1.0 - alpha_bar).ln())))
        .clamp(0.06, 6.0);

    let target_dur_s = spec
        .duration_s
        .map(|d| f64::from(d.clamp(0.02, 8.0)))
        .unwrap_or_else(|| (rt60_eyring * 0.85).clamp(0.08, 3.0));
    let num_taps = ((target_dur_s * sr).ceil() as usize).max(64);
    let mut ir = vec![0.0f64; num_taps];

    let refl: [f64; 6] = spec
        .wall_absorption
        .map(|a| (1.0 - f64::from(a)).max(0.0).sqrt());

    let direct_dist = ((sx - rx).powi(2) + (sy - ry).powi(2) + (sz - rz).powi(2)).sqrt().max(0.05);
    let order = i32::from(spec.image_order.clamp(1, 10));
    let max_dist = target_dur_s * c;

    let mut add_sinc_tap = |delay_samples: f64, amp: f64| {
        if delay_samples < 0.0 || (delay_samples as usize) + 4 >= num_taps {
            return;
        }
        let center = delay_samples.round() as isize;
        let half = 4isize;
        for k in (center - half).max(0)..=(center + half).min((num_taps - 1) as isize) {
            let x = (k as f64) - delay_samples;
            let sinc = if x.abs() < 1.0e-9 {
                1.0
            } else {
                let pix = PI * x;
                pix.sin() / pix
            };
            let win = 0.5 * (1.0 + (PI * x / (half as f64 + 1.0)).cos());
            ir[k as usize] += amp * sinc * win;
        }
    };

    let bounce_counts = |n: i32, q: i32| -> (i32, i32) {
        if q == 0 {
            if n >= 0 {
                (n, n)
            } else {
                (-n, -n)
            }
        } else if n > 0 {
            (n - 1, n)
        } else {
            ((-n) + 1, -n)
        }
    };

    for nx in -order..=order {
        for ny in -order..=order {
            for nz in -order..=order {
                if nx.abs() + ny.abs() + nz.abs() > order {
                    continue;
                }
                for qx in 0..=1 {
                    let img_x = 2.0 * (nx as f64) * lx + (if qx == 0 { sx } else { -sx });
                    let dx = img_x - rx;
                    let (bx0, bx1) = bounce_counts(nx, qx);
                    for qy in 0..=1 {
                        let img_y = 2.0 * (ny as f64) * ly + (if qy == 0 { sy } else { -sy });
                        let dy = img_y - ry;
                        let (by0, by1) = bounce_counts(ny, qy);
                        for qz in 0..=1 {
                            let img_z = 2.0 * (nz as f64) * lz + (if qz == 0 { sz } else { -sz });
                            let dz = img_z - rz;
                            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                            if dist > max_dist {
                                continue;
                            }
                            let (bz0, bz1) = bounce_counts(nz, qz);
                            let r_gain = refl[0].powi(bx0)
                                * refl[1].powi(bx1)
                                * refl[2].powi(by0)
                                * refl[3].powi(by1)
                                * refl[4].powi(bz0)
                                * refl[5].powi(bz1);
                            let air_atten = (-0.0012 * dist).exp();
                            let amp = (direct_dist / dist.max(direct_dist)) * r_gain * air_atten;
                            let delay_samples = (dist / c) * sr;
                            add_sinc_tap(delay_samples, amp);
                        }
                    }
                }
            }
        }
    }

    if spec.include_diffuse_tail {
        let mixing_t = (volume.sqrt() * 0.018).clamp(0.015, 0.080);
        let direct_t = direct_dist / c;
        let tail_start = (((direct_t + mixing_t) * sr).round() as usize).min(num_taps);
        let decay_rate = (3.0 * core::f64::consts::LN_10) / rt60_eyring; // -60 dB at RT60
        let early_rms = (ir[..tail_start.max(1)]
            .iter()
            .map(|&v| v * v)
            .sum::<f64>()
            / (tail_start.max(1) as f64))
            .sqrt()
            .max(1.0e-5);
        let tail_scale = (early_rms * 0.22 * (-decay_rate * mixing_t).exp()).min(0.18);

        // Deterministic velvet-noise diffuse reverberator with 1-pole air-damping lowpass
        let mut rng_state = 0x5EED_9001_CAFE_B007u64;
        let mut lp_state = 0.0f64;
        let air_lp_alpha = (1.0 - (-TAU * 4200.0 / sr).exp()).clamp(0.05, 0.95);
        let stride = ((sr / 1800.0).round() as usize).max(16);

        for idx in tail_start..num_taps {
            let t = (idx as f64) / sr - direct_t;
            let env = (-decay_rate * t).exp();
            let impulse = if (idx - tail_start) % stride == 0 {
                rng_state = rng_state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let sign = if (rng_state >> 63) == 0 { 1.0 } else { -1.0 };
                let jitter = 0.65 + 0.70 * (((rng_state >> 32) & 0xFFFF) as f64 / 65535.0);
                sign * jitter * tail_scale * env
            } else {
                0.0
            };
            lp_state += air_lp_alpha * (impulse - lp_state);
            ir[idx] += lp_state;
        }
    }

    // Normalize RIR to unit L2 energy so dry/wet level remains predictable
    let energy: f64 = ir.iter().map(|&v| v * v).sum();
    if energy <= 1.0e-18 {
        return Err("generated room impulse response has zero energy".to_string());
    }
    let norm = 1.0 / energy.sqrt();
    let samples: Vec<f32> = ir.into_iter().map(|v| (v * norm) as f32).collect();
    AudioBufferF32::new(spec.sample_rate_hz, 1, samples)
}

fn fft_radix2_complex(buf: &mut [(f64, f64)], inverse: bool) {
    let n = buf.len();
    debug_assert!(n.is_power_of_two());
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            buf.swap(i, j);
        }
    }

    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let ang = sign * TAU / (len as f64);
        let wlen = (ang.cos(), ang.sin());
        for i in (0..n).step_by(len) {
            let mut w = (1.0f64, 0.0f64);
            for k in 0..half {
                let u = buf[i + k];
                let v = buf[i + k + half];
                let t = (w.0 * v.0 - w.1 * v.1, w.0 * v.1 + w.1 * v.0);
                buf[i + k] = (u.0 + t.0, u.1 + t.1);
                buf[i + k + half] = (u.0 - t.0, u.1 - t.1);
                w = (w.0 * wlen.0 - w.1 * wlen.1, w.0 * wlen.1 + w.1 * wlen.0);
            }
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0 / (n as f64);
        for c in buf.iter_mut() {
            c.0 *= inv_n;
            c.1 *= inv_n;
        }
    }
}

fn convolve_1d_direct_or_upola(signal: &[f32], kernel: &[f32]) -> Vec<f32> {
    let l = signal.len();
    let m = kernel.len();
    if l == 0 || m == 0 {
        return Vec::new();
    }
    let out_len = l + m - 1;
    if m <= 64 || l <= 64 {
        let mut out = vec![0.0f64; out_len];
        for (i, &x) in signal.iter().enumerate() {
            let xd = f64::from(x);
            if xd == 0.0 {
                continue;
            }
            for (j, &h) in kernel.iter().enumerate() {
                out[i + j] += xd * f64::from(h);
            }
        }
        return out.into_iter().map(|v| v as f32).collect();
    }

    // Uniformly Partitioned Overlap-Add (UPOLA) using radix-2 FFT
    let b = 1024usize;
    let n = 2 * b;
    let p_count = (m + b - 1) / b;
    let k_count = (l + b - 1) / b;

    let mut h_parts = Vec::with_capacity(p_count);
    for p in 0..p_count {
        let mut buf = vec![(0.0f64, 0.0f64); n];
        let s0 = p * b;
        let s1 = (s0 + b).min(m);
        for (idx, &v) in kernel[s0..s1].iter().enumerate() {
            buf[idx].0 = f64::from(v);
        }
        fft_radix2_complex(&mut buf, false);
        h_parts.push(buf);
    }

    let mut fdl = vec![vec![(0.0f64, 0.0f64); n]; p_count];
    let mut out = vec![0.0f64; out_len];
    let mut y_spec = vec![(0.0f64, 0.0f64); n];

    let total_blocks = k_count + p_count - 1;
    for k in 0..total_blocks {
        let slot = k % p_count;
        if k < k_count {
            fdl[slot].fill((0.0, 0.0));
            let s0 = k * b;
            let s1 = (s0 + b).min(l);
            for (idx, &v) in signal[s0..s1].iter().enumerate() {
                fdl[slot][idx].0 = f64::from(v);
            }
            fft_radix2_complex(&mut fdl[slot], false);
        } else {
            fdl[slot].fill((0.0, 0.0));
        }

        y_spec.fill((0.0, 0.0));
        let active_p = (k + 1).min(p_count);
        for p in 0..active_p {
            let x_slot = (k + p_count - p) % p_count;
            let x_buf = &fdl[x_slot];
            let h_buf = &h_parts[p];
            for f in 0..n {
                let (xr, xi) = x_buf[f];
                let (hr, hi) = h_buf[f];
                y_spec[f].0 += xr * hr - xi * hi;
                y_spec[f].1 += xr * hi + xi * hr;
            }
        }
        fft_radix2_complex(&mut y_spec, true);

        let out_base = k * b;
        let write_n = n.min(out_len.saturating_sub(out_base));
        for j in 0..write_n {
            out[out_base + j] += y_spec[j].0;
        }
    }

    out.into_iter().map(|v| v as f32).collect()
}

/// Convolve `signal` with a mono or multi-channel Room Impulse Response via direct FIR (`<= 64` taps)
/// or Uniformly Partitioned Overlap-Add (UPOLA) FFT convolution.
pub fn convolve_rir(signal: &AudioBufferF32, rir: &AudioBufferF32) -> Result<AudioBufferF32, String> {
    if signal.samples.is_empty() || rir.samples.is_empty() {
        return Err("cannot convolve empty signal or empty RIR".to_string());
    }
    let rir_matched = if rir.sample_rate_hz == signal.sample_rate_hz {
        rir.clone()
    } else {
        rir.resample_to(signal.sample_rate_hz)?
    };

    let s_ch = usize::from(signal.channels);
    let r_ch = usize::from(rir_matched.channels);
    let out_ch = if s_ch == 1 && r_ch > 1 {
        r_ch
    } else if r_ch == 1 || s_ch == r_ch {
        s_ch
    } else {
        return Err(format!(
            "incompatible channel counts for RIR convolution: signal={s_ch}, rir={r_ch}"
        ));
    };

    let s_frames = signal.frame_count();
    let r_frames = rir_matched.frame_count();
    let out_frames = s_frames + r_frames - 1;
    let mut out = vec![0.0f32; out_frames * out_ch];

    for c in 0..out_ch {
        let sc = if s_ch == 1 { 0 } else { c };
        let rc = if r_ch == 1 { 0 } else { c };
        let mut s_chan = Vec::with_capacity(s_frames);
        for f in 0..s_frames {
            s_chan.push(signal.samples[f * s_ch + sc]);
        }
        let mut r_chan = Vec::with_capacity(r_frames);
        for f in 0..r_frames {
            r_chan.push(rir_matched.samples[f * r_ch + rc]);
        }
        let conv = convolve_1d_direct_or_upola(&s_chan, &r_chan);
        for (f, &val) in conv.iter().enumerate() {
            out[f * out_ch + c] = val;
        }
    }

    AudioBufferF32::new(signal.sample_rate_hz, out_ch as u16, out)
}

/// 3D source coordinate in AmbiX right-handed spherical coordinates:
/// `+X` front (`azimuth_rad = 0`), `+Y` left (`azimuth_rad = +PI/2`), `+Z` up (`elevation_rad = +PI/2`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpatialSourceCoord {
    pub azimuth_rad: f32,
    pub elevation_rad: f32,
    pub distance_m: f32,
}

impl SpatialSourceCoord {
    pub fn new(azimuth_rad: f32, elevation_rad: f32, distance_m: f32) -> Result<Self, String> {
        if !azimuth_rad.is_finite() || !elevation_rad.is_finite() || !distance_m.is_finite() {
            return Err("spatial source coordinates must be finite".to_string());
        }
        if distance_m <= 0.0 {
            return Err("distance_m must be > 0".to_string());
        }
        Ok(Self {
            azimuth_rad,
            elevation_rad: elevation_rad.clamp(-core::f32::consts::FRAC_PI_2, core::f32::consts::FRAC_PI_2),
            distance_m,
        })
    }
}

/// 1st-Order Ambisonics (SN3D B-format `W, X, Y, Z`) buffer (`+X` front, `+Y` left, `+Z` up).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AmbisonicsFoaBuffer {
    pub sample_rate_hz: u32,
    pub w: Vec<f32>,
    pub x: Vec<f32>,
    pub y: Vec<f32>,
    pub z: Vec<f32>,
}

impl AmbisonicsFoaBuffer {
    #[inline]
    pub fn frame_count(&self) -> usize {
        self.w.len()
    }

    /// Export interleaved ACN/SN3D (`[W, Y, Z, X]`) 4-channel stream.
    pub fn to_acn_sn3d_interleaved(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.w.len() * 4);
        for i in 0..self.w.len() {
            out.push(self.w[i]);
            out.push(self.y[i]);
            out.push(self.z[i]);
            out.push(self.x[i]);
        }
        out
    }

    /// Export interleaved classic B-format (`[W, X, Y, Z]`) 4-channel stream.
    pub fn to_wxyz_interleaved(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.w.len() * 4);
        for i in 0..self.w.len() {
            out.push(self.w[i]);
            out.push(self.x[i]);
            out.push(self.y[i]);
            out.push(self.z[i]);
        }
        out
    }
}

/// Encode a mono source at `(azimuth_rad, elevation_rad, distance_m)` into 1st-order Ambisonics
/// (SN3D B-format `W, X, Y, Z`, `+X` front, `+Y` left, `+Z` up).
pub fn encode_ambisonics_foa(
    source: &AudioBufferF32,
    azimuth_rad: f32,
    elevation_rad: f32,
    distance_m: f32,
) -> Result<AmbisonicsFoaBuffer, String> {
    encode_ambisonics_foa_multi(&[(
        source.clone(),
        SpatialSourceCoord::new(azimuth_rad, elevation_rad, distance_m)?,
    )])
}

/// Encode and sum multiple 3D sources into a single SN3D 1st-Order Ambisonics B-format buffer.
pub fn encode_ambisonics_foa_multi(
    sources: &[(AudioBufferF32, SpatialSourceCoord)],
) -> Result<AmbisonicsFoaBuffer, String> {
    if sources.is_empty() {
        return Err("cannot encode empty Ambisonics FOA source list".to_string());
    }
    let target_sr = sources[0].0.sample_rate_hz;
    let mut max_frames = 0usize;
    let mut prepared = Vec::with_capacity(sources.len());

    for (buf, coord) in sources {
        if buf.samples.is_empty() {
            return Err("Ambisonics FOA source buffer must not be empty".to_string());
        }
        let resampled = if buf.sample_rate_hz == target_sr {
            buf.clone()
        } else {
            buf.resample_to(target_sr)?
        };
        let mono = resampled.to_mono_samples();
        max_frames = max_frames.max(mono.len());
        prepared.push((mono, *coord));
    }

    let mut w = vec![0.0f32; max_frames];
    let mut x = vec![0.0f32; max_frames];
    let mut y = vec![0.0f32; max_frames];
    let mut z = vec![0.0f32; max_frames];

    for (mono, coord) in prepared {
        let az = f64::from(coord.azimuth_rad);
        let el = f64::from(coord.elevation_rad);
        let dist_gain = 1.0 / f64::from(coord.distance_m.max(0.25));

        // SN3D 1st-order spherical harmonic coefficients (+X front, +Y left, +Z up)
        let gw = 1.0 * dist_gain;
        let gx = el.cos() * az.cos() * dist_gain;
        let gy = el.cos() * az.sin() * dist_gain;
        let gz = el.sin() * dist_gain;

        for (i, &s) in mono.iter().enumerate() {
            let sd = f64::from(s);
            w[i] += (sd * gw) as f32;
            x[i] += (sd * gx) as f32;
            y[i] += (sd * gy) as f32;
            z[i] += (sd * gz) as f32;
        }
    }

    Ok(AmbisonicsFoaBuffer {
        sample_rate_hz: target_sr,
        w,
        x,
        y,
        z,
    })
}

fn rbj_high_shelf_coeffs(sample_rate_hz: f64, cutoff_hz: f64, q: f64, gain_db: f64) -> BiquadCoeffs {
    let w0 = TAU * cutoff_hz.clamp(20.0, sample_rate_hz * 0.45) / sample_rate_hz;
    let cos_w0 = w0.cos();
    let alpha = w0.sin() / (2.0 * q.max(0.1));
    let a = 10.0f64.powf(gain_db / 40.0);
    let t = 2.0 * a.sqrt() * alpha;
    let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + t;
    let inv = 1.0 / a0;
    BiquadCoeffs::new(
        a * ((a + 1.0) + (a - 1.0) * cos_w0 + t) * inv,
        -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0) * inv,
        a * ((a + 1.0) + (a - 1.0) * cos_w0 - t) * inv,
        2.0 * ((a - 1.0) - (a + 1.0) * cos_w0) * inv,
        ((a + 1.0) - (a - 1.0) * cos_w0 - t) * inv,
    )
}

fn rbj_peaking_eq_coeffs(sample_rate_hz: f64, center_hz: f64, q: f64, gain_db: f64) -> BiquadCoeffs {
    let w0 = TAU * center_hz.clamp(20.0, sample_rate_hz * 0.45) / sample_rate_hz;
    let cos_w0 = w0.cos();
    let alpha = w0.sin() / (2.0 * q.max(0.1));
    let a = 10.0f64.powf(gain_db / 40.0);
    let a0 = 1.0 + alpha / a;
    let inv = 1.0 / a0;
    BiquadCoeffs::new(
        (1.0 + alpha * a) * inv,
        (-2.0 * cos_w0) * inv,
        (1.0 - alpha * a) * inv,
        (-2.0 * cos_w0) * inv,
        (1.0 - alpha / a) * inv,
    )
}

/// Decode 1st-Order Ambisonics (SN3D `W, X, Y, Z`) to stereo binaural HRTF using an 8-speaker
/// cube max-rE virtual array with Woodworth spherical-head ITD, Brown-Duda / RBJ frequency-dependent
/// head-shadowing ILD shelf filters, and pinna elevation notch filtering.
pub fn decode_foa_to_binaural_hrtf(foa: &AmbisonicsFoaBuffer) -> Result<AudioBufferF32, String> {
    let n_frames = foa.frame_count();
    if n_frames == 0 || foa.sample_rate_hz < 8_000 {
        return Err("cannot decode empty or invalid-rate Ambisonics FOA buffer".to_string());
    }
    if foa.w.len() != foa.x.len() || foa.w.len() != foa.y.len() || foa.w.len() != foa.z.len() {
        return Err("Ambisonics FOA channel buffers have mismatched frame counts".to_string());
    }

    let sr = f64::from(foa.sample_rate_hz);
    let inv_sqrt3 = 1.0 / 3.0f64.sqrt();
    let max_re_cardioid = 3.0f64.sqrt(); // (2l+1)*a_1 ~ sqrt(3) yields exact contralateral zero on cube

    // Precompute exact 64-tap binaural B-format decoding HRIRs (h_L/R for W, X, Y, Z)
    // by summing the 8 virtual cube speakers' Woodworth ITD + head-shadowing shelf + pinna notch.
    const HRIR_TAPS: usize = 96;
    let mut h_l = [[0.0f32; HRIR_TAPS]; 4];
    let mut h_r = [[0.0f32; HRIR_TAPS]; 4];

    for sx in [-1.0f64, 1.0] {
        for sy in [-1.0f64, 1.0] {
            for sz in [-1.0f64, 1.0] {
                let ux = sx * inv_sqrt3;
                let uy = sy * inv_sqrt3; // +Y is LEFT
                let uz = sz * inv_sqrt3;

                // Woodworth ITD convention: positive azimuth = RIGHT, negative azimuth = LEFT
                let az_right = (-uy).atan2(ux);
                let el = uz.asin();
                let itd_s = f64::from(
                    woodworth_itd_seconds(
                        az_right as f32,
                        DEFAULT_HEAD_RADIUS_M,
                        DEFAULT_SPEED_OF_SOUND_M_S,
                    )
                    .map_err(|e| format!("Woodworth ITD failed: {e:?}"))?,
                );

                // Lateral factor in [-1, 1] (+ = right ear nearer, - = left ear nearer)
                let lat = (-uy / (ux * ux + uy * uy).sqrt().max(1.0e-6)).clamp(-1.0, 1.0);
                let abs_lat = lat.abs();

                let (delay_l, delay_r) = if itd_s < 0.0 {
                    // Left speaker: Left ear is ipsilateral (0), Right ear delayed by |itd|
                    (0.0, itd_s.abs() * sr)
                } else {
                    // Right speaker: Right ear is ipsilateral (0), Left ear delayed by |itd|
                    (itd_s.abs() * sr, 0.0)
                };

                // Broadband + high-frequency head-shadowing ILD shelf parameters
                let (gain_l, shelf_db_l, gain_r, shelf_db_r) = if lat < 0.0 {
                    // Left speaker: right ear is in acoustic head shadow
                    (
                        1.0 + 0.10 * abs_lat,
                        1.5 * abs_lat,
                        10.0f64.powf((-3.0 * abs_lat) / 20.0),
                        -9.5 * abs_lat,
                    )
                } else {
                    // Right speaker: left ear is in acoustic head shadow
                    (
                        10.0f64.powf((-3.0 * abs_lat) / 20.0),
                        -9.5 * abs_lat,
                        1.0 + 0.10 * abs_lat,
                        1.5 * abs_lat,
                    )
                };

                let notch_hz = f64::from(
                    pinna_elevation_notch_hz(el as f32)
                        .map_err(|e| format!("pinna notch failed: {e:?}"))?,
                );
                let notch_coeffs = rbj_peaking_eq_coeffs(sr, notch_hz, 3.2, -3.5 * (1.0 - 0.3 * sz));

                let mut ir_spk_l = [0.0f32; HRIR_TAPS];
                let mut ir_spk_r = [0.0f32; HRIR_TAPS];
                place_cubic_lagrange_fractional_impulse(&mut ir_spk_l, delay_l, gain_l)
                    .map_err(|e| format!("fractional delay L failed: {e:?}"))?;
                place_cubic_lagrange_fractional_impulse(&mut ir_spk_r, delay_r, gain_r)
                    .map_err(|e| format!("fractional delay R failed: {e:?}"))?;

                let mut shelf_l = BiquadDf2t::new(rbj_high_shelf_coeffs(sr, 1100.0, 0.707, shelf_db_l))
                    .map_err(|e| format!("{e:?}"))?;
                let mut shelf_r = BiquadDf2t::new(rbj_high_shelf_coeffs(sr, 1100.0, 0.707, shelf_db_r))
                    .map_err(|e| format!("{e:?}"))?;
                let mut pinna_l = BiquadDf2t::new(notch_coeffs).map_err(|e| format!("{e:?}"))?;
                let mut pinna_r = BiquadDf2t::new(notch_coeffs).map_err(|e| format!("{e:?}"))?;

                for t in 0..HRIR_TAPS {
                    ir_spk_l[t] = pinna_l.tick(shelf_l.tick(f64::from(ir_spk_l[t]))) as f32;
                    ir_spk_r[t] = pinna_r.tick(shelf_r.tick(f64::from(ir_spk_r[t]))) as f32;
                }

                // Cube decode matrix row for speaker k onto [W, X, Y, Z]
                let row_weights = [
                    0.125f64,
                    0.125 * max_re_cardioid * ux,
                    0.125 * max_re_cardioid * uy,
                    0.125 * max_re_cardioid * uz,
                ];
                for ch_idx in 0..4 {
                    let w_c = row_weights[ch_idx] as f32;
                    for t in 0..HRIR_TAPS {
                        h_l[ch_idx][t] += w_c * ir_spk_l[t];
                        h_r[ch_idx][t] += w_c * ir_spk_r[t];
                    }
                }
            }
        }
    }

    let channels = [&foa.w, &foa.x, &foa.y, &foa.z];
    let out_frames = n_frames + HRIR_TAPS - 1;
    let mut out_l = vec![0.0f32; out_frames];
    let mut out_r = vec![0.0f32; out_frames];

    for ch_idx in 0..4 {
        let conv_l = convolve_1d_direct_or_upola(channels[ch_idx], &h_l[ch_idx]);
        let conv_r = convolve_1d_direct_or_upola(channels[ch_idx], &h_r[ch_idx]);
        for i in 0..out_frames {
            out_l[i] += conv_l[i];
            out_r[i] += conv_r[i];
        }
    }

    let mut interleaved = Vec::with_capacity(out_frames * 2);
    for i in 0..out_frames {
        interleaved.push(out_l[i]);
        interleaved.push(out_r[i]);
    }
    AudioBufferF32::new(foa.sample_rate_hz, 2, interleaved)
}

// ============================================================================
// 5. Sidechain Music Ducking & Flick-Exact J/L-Cut Multitrack Mixer
// ============================================================================

/// Semantic stem role driving sidechain routing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioStemKind {
    Dialogue,
    VoiceOver,
    Music,
    Ambience,
    Sfx,
}

/// Flick-exact J-cut (audio lead) & L-cut (audio tail) edit specification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JlCutSpec {
    pub visual_in_flick: u64,
    pub visual_out_flick: u64,
    /// Audio starts `j_cut_lead_flicks` BEFORE `visual_in_flick` (saturated at 0).
    pub j_cut_lead_flicks: u64,
    /// Audio extends `l_cut_tail_flicks` AFTER `visual_out_flick`.
    pub l_cut_tail_flicks: u64,
    /// Equal-power raised-cosine fade-in duration in flicks.
    pub fade_in_flicks: u64,
    /// Equal-power raised-cosine fade-out duration in flicks.
    pub fade_out_flicks: u64,
}

impl JlCutSpec {
    #[inline]
    pub const fn audio_start_flick(self) -> u64 {
        self.visual_in_flick.saturating_sub(self.j_cut_lead_flicks)
    }

    #[inline]
    pub const fn audio_end_flick(self) -> u64 {
        self.visual_out_flick.saturating_add(self.l_cut_tail_flicks)
    }
}

/// A multitrack audio stem placed on the flick timeline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioStemTrack {
    pub track_id: String,
    pub kind: AudioStemKind,
    pub audio: AudioBufferF32,
    pub gain_linear: f32,
    /// Stereo pan in `[-1.0 (hard left), +1.0 (hard right)]`.
    pub pan: f32,
    pub jl_cut: JlCutSpec,
    pub duck_under_dialogue: bool,
}

/// Envelope-follower sidechain ducking parameters.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SidechainDuckConfig {
    /// Target attenuation in negative dB under full dialogue (e.g. `-12.0`).
    pub duck_depth_db: f32,
    /// Sidechain detector threshold in dBFS (e.g. `-40.0`).
    pub threshold_dbfs: f32,
    /// Soft-knee transition width in dB (e.g. `6.0`).
    pub knee_db: f32,
    /// Envelope attack time constant in milliseconds (e.g. `20.0`).
    pub attack_ms: f32,
    /// Envelope release time constant in milliseconds (e.g. `130.0`).
    pub release_ms: f32,
    /// Detector lookahead in milliseconds (e.g. `12.0`).
    pub lookahead_ms: f32,
}

impl Default for SidechainDuckConfig {
    fn default() -> Self {
        Self {
            duck_depth_db: -12.0,
            threshold_dbfs: -40.0,
            knee_db: 6.0,
            attack_ms: 20.0,
            release_ms: 130.0,
            lookahead_ms: 12.0,
        }
    }
}

/// Apply envelope-follower sidechain ducking to a stereo music/bed buffer driven by a stereo
/// dialogue key signal (both at matching sample rate).
pub fn sidechain_duck_stereo(
    bed_stereo: &AudioBufferF32,
    dialogue_key_stereo: &AudioBufferF32,
    cfg: &SidechainDuckConfig,
) -> Result<AudioBufferF32, String> {
    if bed_stereo.channels != 2 || dialogue_key_stereo.channels != 2 {
        return Err("sidechain_duck_stereo requires 2-channel stereo buffers".to_string());
    }
    if bed_stereo.sample_rate_hz != dialogue_key_stereo.sample_rate_hz {
        return Err("sidechain_duck_stereo requires matching sample rates".to_string());
    }
    if !cfg.duck_depth_db.is_finite()
        || cfg.duck_depth_db > 0.0
        || !cfg.threshold_dbfs.is_finite()
        || !cfg.knee_db.is_finite()
        || !cfg.attack_ms.is_finite()
        || !cfg.release_ms.is_finite()
        || !cfg.lookahead_ms.is_finite()
    {
        return Err("invalid non-finite or positive duck_depth_db in SidechainDuckConfig".to_string());
    }

    let sr = f64::from(bed_stereo.sample_rate_hz.max(1));
    let frames = bed_stereo.frame_count();
    let key_frames = dialogue_key_stereo.frame_count();
    let lookahead_frames = ((f64::from(cfg.lookahead_ms.max(0.0)) * 0.001 * sr).round() as usize).min(sr as usize);

    let att_coeff = 1.0 - (-1.0 / (f64::from(cfg.attack_ms.max(0.5)) * 0.001 * sr)).exp();
    let rel_coeff = 1.0 - (-1.0 / (f64::from(cfg.release_ms.max(1.0)) * 0.001 * sr)).exp();
    let rms_coeff = 1.0 - (-1.0 / (0.010 * sr)).exp();

    let thresh = f64::from(cfg.threshold_dbfs);
    let half_knee = f64::from(cfg.knee_db.max(0.1)) * 0.5;
    let depth_db = f64::from(cfg.duck_depth_db);

    let mut env_sq = 0.0f64;
    let mut gain_db_smooth = 0.0f64;
    let mut out = vec![0.0f32; bed_stereo.samples.len()];

    for f in 0..frames {
        let kf = f + lookahead_frames;
        let key_sq = if kf < key_frames {
            let l = f64::from(dialogue_key_stereo.samples[kf * 2]);
            let r = f64::from(dialogue_key_stereo.samples[kf * 2 + 1]);
            0.5 * (l * l + r * r)
        } else {
            0.0
        };
        env_sq += rms_coeff * (key_sq - env_sq);
        let env_rms = env_sq.max(0.0).sqrt();
        let env_db = 20.0 * env_rms.max(1.0e-7).log10();

        let duck_frac = if env_db <= thresh - half_knee {
            0.0
        } else if env_db >= thresh + half_knee {
            1.0
        } else {
            let t = (env_db - (thresh - half_knee)) / (2.0 * half_knee);
            0.5 * (1.0 - (PI * t).cos())
        };

        let target_db = depth_db * duck_frac;
        let coeff = if target_db < gain_db_smooth {
            att_coeff
        } else {
            rel_coeff
        };
        gain_db_smooth += coeff * (target_db - gain_db_smooth);
        let g = 10.0f64.powf(gain_db_smooth / 20.0) as f32;

        out[f * 2] = bed_stereo.samples[f * 2] * g;
        out[f * 2 + 1] = bed_stereo.samples[f * 2 + 1] * g;
    }

    AudioBufferF32::new(bed_stereo.sample_rate_hz, 2, out)
}

#[inline]
fn equal_power_raised_cosine_fade_in(u: f64) -> f64 {
    let clamped = u.clamp(0.0, 1.0);
    (0.5 * (1.0 - (PI * clamped).cos())).sqrt()
}

#[inline]
fn equal_power_raised_cosine_fade_out(u: f64) -> f64 {
    let clamped = u.clamp(0.0, 1.0);
    (0.5 * (1.0 + (PI * clamped).cos())).sqrt()
}

/// Mix multitrack stems at `48_000 Hz` (`14_700` flicks/sample exact) with equal-power raised-cosine
/// J-cut / L-cut crossfades and dialogue-keyed envelope-follower sidechain ducking.
pub fn mix_multitrack_jl_cuts_with_ducking(
    tracks: &[AudioStemTrack],
    duck_cfg: &SidechainDuckConfig,
    total_duration_flicks: Option<u64>,
) -> Result<AudioBufferF32, String> {
    if tracks.is_empty() {
        return Err("mix_multitrack_jl_cuts_with_ducking requires at least one track".to_string());
    }

    let mut max_flick = total_duration_flicks.unwrap_or(0);
    for t in tracks {
        if !t.gain_linear.is_finite() || !t.pan.is_finite() {
            return Err(format!("track `{}` has non-finite gain or pan", t.track_id));
        }
        if t.jl_cut.visual_out_flick < t.jl_cut.visual_in_flick {
            return Err(format!(
                "track `{}` has visual_out_flick < visual_in_flick",
                t.track_id
            ));
        }
        max_flick = max_flick.max(t.jl_cut.audio_end_flick());
    }

    let total_frames = flicks_to_samples_48khz(max_flick).max(1);
    let mut dialogue_bus = vec![0.0f32; total_frames * 2];
    let mut duckable_bus = vec![0.0f32; total_frames * 2];
    let mut other_bus = vec![0.0f32; total_frames * 2];

    for track in tracks {
        let resampled = track.audio.resample_to_48khz()?;
        let pan_clamped = f64::from(track.pan.clamp(-1.0, 1.0));
        // Equal-power pan law for mono sources; balance trim for stereo
        let pan_angle = (pan_clamped + 1.0) * 0.25 * PI; // 0 .. pi/2
        let (gain_l_pan, gain_r_pan) = if resampled.channels == 1 {
            (
                (pan_angle.cos() * core::f64::consts::SQRT_2) as f32,
                (pan_angle.sin() * core::f64::consts::SQRT_2) as f32,
            )
        } else {
            let l_trim = (1.0 - pan_clamped.max(0.0)) as f32;
            let r_trim = (1.0 + pan_clamped.min(0.0)) as f32;
            (l_trim, r_trim)
        };
        let stereo = resampled.to_stereo()?;
        let src_frames = stereo.frame_count();
        if src_frames == 0 {
            continue;
        }

        let start_frame = flicks_to_samples_48khz(track.jl_cut.audio_start_flick());
        let end_frame = flicks_to_samples_48khz(track.jl_cut.audio_end_flick())
            .min(total_frames);
        if end_frame <= start_frame {
            continue;
        }
        let slot_frames = end_frame - start_frame;
        let active_frames = slot_frames.min(src_frames);
        let fade_in_n = flicks_to_samples_48khz(track.jl_cut.fade_in_flicks).min(active_frames);
        let fade_out_n = flicks_to_samples_48khz(track.jl_cut.fade_out_flicks).min(active_frames);

        let target_bus = if matches!(track.kind, AudioStemKind::Dialogue | AudioStemKind::VoiceOver) {
            &mut dialogue_bus
        } else if track.duck_under_dialogue {
            &mut duckable_bus
        } else {
            &mut other_bus
        };

        for local_f in 0..active_frames {
            let mut env = 1.0f64;
            if fade_in_n > 0 && local_f < fade_in_n {
                env *= equal_power_raised_cosine_fade_in((local_f as f64 + 0.5) / (fade_in_n as f64));
            }
            if fade_out_n > 0 && local_f >= active_frames - fade_out_n {
                let out_pos = local_f - (active_frames - fade_out_n);
                env *= equal_power_raised_cosine_fade_out((out_pos as f64 + 0.5) / (fade_out_n as f64));
            }
            let g = track.gain_linear * (env as f32);
            let dst = (start_frame + local_f) * 2;
            target_bus[dst] += stereo.samples[local_f * 2] * g * gain_l_pan;
            target_bus[dst + 1] += stereo.samples[local_f * 2 + 1] * g * gain_r_pan;
        }
    }

    let dlg_buf = AudioBufferF32::new(CANONICAL_SAMPLE_RATE_HZ, 2, dialogue_bus)?;
    let bed_buf = AudioBufferF32::new(CANONICAL_SAMPLE_RATE_HZ, 2, duckable_bus)?;
    let ducked_bed = sidechain_duck_stereo(&bed_buf, &dlg_buf, duck_cfg)?;

    let mut mixed = vec![0.0f32; total_frames * 2];
    for i in 0..mixed.len() {
        mixed[i] = dlg_buf.samples[i] + ducked_bed.samples[i] + other_bus[i];
    }

    AudioBufferF32::new(CANONICAL_SAMPLE_RATE_HZ, 2, mixed)
}

// ============================================================================
// 6. ITU-R BS.1770-4 Loudness, 4x True-Peak & EBU R128 Mastering -> .qac v1 + WAV
// ============================================================================

/// Complete ITU-R BS.1770-4 / EBU R128 loudness and 4x true-peak measurement report.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bs1770Measurement {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub frame_count: usize,
    pub integrated_lufs: f64,
    pub absolute_gated_lufs: f64,
    pub relative_threshold_lufs: f64,
    pub momentary_max_lufs: f64,
    pub short_term_max_lufs: f64,
    pub loudness_range_lu: f64,
    pub true_peak_linear: f64,
    pub true_peak_dbtp: f64,
    pub gated_block_count: usize,
    pub total_block_count: usize,
    pub ebu_r128_compliant: bool,
}

#[inline]
fn bs1770_channel_weight(channel_idx: usize, total_channels: usize) -> f64 {
    if total_channels >= 4 && channel_idx == 3 {
        0.0 // LFE excluded per ITU-R BS.1770-4
    } else if channel_idx >= 4 {
        1.41 // Surround channels +1.5 dB
    } else {
        1.0
    }
}

/// Measure true ITU-R BS.1770-4 K-weighted gated loudness (`-70 LKFS` abs + `-10 LU` rel gate,
/// 400 ms blocks with 75% overlap) and 4x polyphase windowed-sinc oversampled true peak (`dBTP`).
pub fn measure_bs1770_4_lufs_and_true_peak(audio: &AudioBufferF32) -> Result<Bs1770Measurement, String> {
    if audio.samples.is_empty() || audio.sample_rate_hz < 8_000 {
        return Err("cannot measure BS.1770-4 loudness on empty or < 8 kHz audio".to_string());
    }
    let ch = usize::from(audio.channels);
    let frames = audio.frame_count();
    let sr_f = f64::from(audio.sample_rate_hz);

    // 2-stage K-weighting biquad cascade (Stage 1 pre-filter shelf + Stage 2 RLB high-pass)
    let mut k_filters = Vec::with_capacity(ch);
    for _ in 0..ch {
        k_filters.push(
            new_k_weighting_cascade(sr_f)
                .map_err(|e| format!("BS.1770-4 K-weighting design failed: {e:?}"))?,
        );
    }

    let mut frame_weighted_energy = Vec::with_capacity(frames);
    let mut deinterleaved = vec![vec![0.0f32; frames + 6]; ch]; // +6 trailing zeros for tail 4x TP check

    for f in 0..frames {
        let mut e_sum = 0.0f64;
        for c in 0..ch {
            let s = audio.samples[f * ch + c];
            deinterleaved[c][f] = s;
            let y = k_filters[c].tick(f64::from(s));
            let g = bs1770_channel_weight(c, ch);
            if g > 0.0 {
                e_sum += g * y * y;
            }
        }
        frame_weighted_energy.push(e_sum);
    }

    // 4x oversampled true peak across all channels via etalon_signal 12-tap polyphase FIR
    let mut max_tp_lin = 0.0f64;
    for ch_buf in &deinterleaved {
        let tp = measure_true_peak_4x_f32(ch_buf)
            .map_err(|e| format!("4x true-peak measurement failed: {e:?}"))?;
        if tp.status != QualityStatus::Silence && tp.linear_true_peak > max_tp_lin {
            max_tp_lin = tp.linear_true_peak;
        }
    }
    let true_peak_dbtp = if max_tp_lin <= 1.0e-12 {
        -120.0
    } else {
        20.0 * max_tp_lin.log10()
    };

    // 400 ms blocks with 75% overlap (100 ms hop)
    let hop_frames = ((audio.sample_rate_hz as usize) / 10).max(1);
    let block_frames = (hop_frames * 4).max(1);

    let mut block_energies = Vec::new();
    let mut subblock_energies = Vec::new();

    if frames < block_frames {
        let mean_e = frame_weighted_energy.iter().sum::<f64>() / (frames as f64);
        block_energies.push(mean_e);
    } else {
        let mut sb_start = 0usize;
        while sb_start + hop_frames <= frames {
            let sb_sum: f64 = frame_weighted_energy[sb_start..sb_start + hop_frames]
                .iter()
                .sum();
            subblock_energies.push(sb_sum / (hop_frames as f64));
            sb_start += hop_frames;
        }
        for w in subblock_energies.windows(4) {
            block_energies.push(0.25 * (w[0] + w[1] + w[2] + w[3]));
        }
    }

    let reading = gate_block_energies_bs1770(&block_energies)
        .map_err(|e| format!("BS.1770-4 gating failed: {e:?}"))?;

    let energy_to_lufs_local = |z: f64| -> f64 {
        if z <= 1.0e-12 {
            -120.0
        } else {
            -0.691 + 10.0 * z.log10()
        }
    };

    let momentary_max_lufs = block_energies
        .iter()
        .copied()
        .fold(0.0f64, f64::max);
    let momentary_max_lufs = energy_to_lufs_local(momentary_max_lufs);

    // 3-second short-term blocks (30 * 100 ms subblocks) for short-term max & LRA
    let mut short_term_lufs = Vec::new();
    if subblock_energies.len() >= 30 {
        for w in subblock_energies.windows(30) {
            let mean_st = w.iter().sum::<f64>() / 30.0;
            short_term_lufs.push(energy_to_lufs_local(mean_st));
        }
    } else {
        short_term_lufs.push(energy_to_lufs_local(
            block_energies.iter().sum::<f64>() / (block_energies.len().max(1) as f64),
        ));
    }
    let short_term_max_lufs = short_term_lufs
        .iter()
        .copied()
        .fold(-120.0f64, f64::max);

    // EBU Tech 3342 Loudness Range (LRA) over short-term blocks with -70 LUFS & -20 LU gates
    let st_abs: Vec<f64> = short_term_lufs
        .iter()
        .copied()
        .filter(|&l| l > -70.0)
        .collect();
    let loudness_range_lu = if st_abs.len() >= 2 {
        let mean_st_e = st_abs
            .iter()
            .map(|&l| 10.0f64.powf((l + 0.691) / 10.0))
            .sum::<f64>()
            / (st_abs.len() as f64);
        let rel20 = energy_to_lufs_local(mean_st_e) - 20.0;
        let mut st_rel: Vec<f64> = st_abs.into_iter().filter(|&l| l > rel20).collect();
        if st_rel.len() >= 2 {
            st_rel.sort_by(|a, b| a.total_cmp(b));
            let p10 = st_rel[(st_rel.len() * 10) / 100];
            let p95 = st_rel[((st_rel.len() * 95) / 100).min(st_rel.len() - 1)];
            (p95 - p10).max(0.0)
        } else {
            0.0
        }
    } else {
        0.0
    };

    let integrated_lufs = reading.integrated_lufs.unwrap_or(-120.0);
    let ebu_r128_compliant = (integrated_lufs - EBU_R128_TARGET_LUFS).abs() <= EBU_R128_TOLERANCE_LU
        && true_peak_dbtp <= EBU_R128_MAX_TRUE_PEAK_DBTP
        && reading.status == QualityStatus::Valid;

    Ok(Bs1770Measurement {
        sample_rate_hz: audio.sample_rate_hz,
        channels: audio.channels,
        frame_count: frames,
        integrated_lufs,
        absolute_gated_lufs: reading.absolute_gated_lufs.unwrap_or(-120.0),
        relative_threshold_lufs: reading.relative_threshold_lufs.unwrap_or(-120.0),
        momentary_max_lufs,
        short_term_max_lufs,
        loudness_range_lu,
        true_peak_linear: max_tp_lin,
        true_peak_dbtp,
        gated_block_count: reading.relative_gated_blocks,
        total_block_count: reading.total_blocks,
        ebu_r128_compliant,
    })
}

fn build_4x_polyphase_coeffs() -> [[f64; 12]; 3] {
    const TAPS: usize = 12;
    const CENTER: f64 = 5.5;
    let mut coeffs = [[0.0f64; TAPS]; 3];
    for (p_idx, &frac) in [0.25f64, 0.50, 0.75].iter().enumerate() {
        let mut sum = 0.0f64;
        for (k, slot) in coeffs[p_idx].iter_mut().enumerate() {
            let x = (k as f64) - CENTER - frac;
            let sinc = if x.abs() <= 1.0e-12 {
                1.0
            } else {
                let pix = PI * x;
                pix.sin() / pix
            };
            let w_ang = TAU * ((k as f64) - frac + 0.5) / (TAPS as f64);
            let win = 0.5 * (1.0 - w_ang.cos());
            let c = sinc * win;
            *slot = c;
            sum += c;
        }
        if sum.abs() > 1.0e-12 {
            for slot in &mut coeffs[p_idx] {
                *slot /= sum;
            }
        }
    }
    coeffs
}

fn apply_brickwall_lookahead_true_peak_limiter(
    stereo_samples: &[f32],
    sample_rate_hz: u32,
    ceiling_dbtp: f64,
) -> Vec<f32> {
    let frames = stereo_samples.len() / 2;
    if frames == 0 {
        return Vec::new();
    }
    let ceiling_lin = 10.0f64.powf(ceiling_dbtp / 20.0);
    let sr = f64::from(sample_rate_hz.max(8_000));
    let coeffs = build_4x_polyphase_coeffs();

    // 1. Per-frame 4x oversampled true peak across L & R (including 6-sample zero-padded tail)
    let mut tp_env = vec![0.0f64; frames];
    for n in 0..(frames + 6) {
        let mut p = if n < frames {
            f64::from(stereo_samples[n * 2].abs())
                .max(f64::from(stereo_samples[n * 2 + 1].abs()))
        } else {
            0.0
        };
        for c in 0..2 {
            for phase in &coeffs {
                let mut acc = 0.0f64;
                for (k, &w) in phase.iter().enumerate() {
                    if n >= k && (n - k) < frames {
                        let idx = (n - k) * 2 + c;
                        acc += f64::from(stereo_samples[idx]) * w;
                    }
                }
                p = p.max(acc.abs());
            }
        }
        let target_idx = n.min(frames - 1);
        tp_env[target_idx] = tp_env[target_idx].max(p);
    }

    // 2. Max-pool over the 12-tap FIR radius (+/- 6 samples) so smoothed gain cannot create
    //    inter-sample overshoots via adjacent un-attenuated taps.
    let radius = 6usize;
    let mut tp_pooled = vec![0.0f64; frames];
    let mut dq: VecDeque<usize> = VecDeque::with_capacity(radius * 2 + 2);
    for i in 0..(frames + radius) {
        if i < frames {
            while let Some(&back) = dq.back() {
                if tp_env[back] <= tp_env[i] {
                    dq.pop_back();
                } else {
                    break;
                }
            }
            dq.push_back(i);
        }
        if i >= radius {
            let center = i - radius;
            let win_start = center.saturating_sub(radius);
            while let Some(&front) = dq.front() {
                if front < win_start {
                    dq.pop_front();
                } else {
                    break;
                }
            }
            tp_pooled[center] = dq.front().map_or(0.0, |&idx| tp_env[idx]);
        }
    }

    // 3. Raw gain ceiling + backward attack / forward release smoothing (guaranteed g[n] <= raw_g[n])
    let mut gain = vec![1.0f64; frames];
    for (n, &tp) in tp_pooled.iter().enumerate() {
        if tp > ceiling_lin {
            gain[n] = (ceiling_lin / tp).clamp(1.0e-5, 1.0);
        }
    }

    let att_decay = (-1.0 / (0.003 * sr)).exp(); // 3 ms lookahead attack
    let rel_decay = (-1.0 / (0.080 * sr)).exp(); // 80 ms smooth release
    for n in (0..frames.saturating_sub(1)).rev() {
        let bound = 1.0 - (1.0 - gain[n + 1]) * att_decay;
        if bound < gain[n] {
            gain[n] = bound;
        }
    }
    for n in 1..frames {
        let bound = 1.0 - (1.0 - gain[n - 1]) * rel_decay;
        if bound < gain[n] {
            gain[n] = bound;
        }
    }

    let mut out = Vec::with_capacity(stereo_samples.len());
    for n in 0..frames {
        let g = gain[n] as f32;
        out.push(stereo_samples[n * 2] * g);
        out.push(stereo_samples[n * 2 + 1] * g);
    }
    out
}

/// Mastering configuration targeting EBU R128 (`-23.0 +/- 0.5 LUFS`, `<= -1.0 dBTP`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MasteringConfig {
    pub target_lufs: f64,
    pub tolerance_lu: f64,
    pub max_true_peak_dbtp: f64,
    pub purpose: String,
    pub start_flick: i64,
}

impl Default for MasteringConfig {
    fn default() -> Self {
        Self {
            target_lufs: EBU_R128_TARGET_LUFS,
            tolerance_lu: EBU_R128_TOLERANCE_LU,
            max_true_peak_dbtp: EBU_R128_MAX_TRUE_PEAK_DBTP,
            purpose: "story-master-ebu-r128".to_string(),
            start_flick: 0,
        }
    }
}

/// Mastered stereo `48 kHz` audio + verified BS.1770-4 report + encoded `.qac` v1 and WAV containers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MasteredAudioOutputs {
    pub mastered_audio: AudioBufferF32,
    pub measurement: Bs1770Measurement,
    pub applied_makeup_gain_db: f64,
    pub limiter_ceiling_dbtp: f64,
    pub qac_v1_bytes: Vec<u8>,
    pub wav_pcm24_bytes: Vec<u8>,
    pub wav_pcm16_bytes: Vec<u8>,
}

/// Master arbitrary input audio to canonical `48 kHz` stereo EBU R128 (`-23.0 +/- 0.5 LUFS`,
/// `<= -1.0 dBTP`) via iterative loudness normalization + brickwall lookahead true-peak limiting,
/// and encode into BOTH canonical `.qac` v1 (`encode_story_pcm_to_qac_v1`) and 24-bit/16-bit WAV.
pub fn master_to_ebu_r128_and_qac_v1(
    input: &AudioBufferF32,
    cfg: &MasteringConfig,
) -> Result<MasteredAudioOutputs, String> {
    if !cfg.target_lufs.is_finite()
        || !cfg.tolerance_lu.is_finite()
        || cfg.tolerance_lu <= 0.0
        || !cfg.max_true_peak_dbtp.is_finite()
    {
        return Err("invalid MasteringConfig loudness parameters".to_string());
    }

    let stereo_48k = input.resample_to_48khz()?.to_stereo()?;
    let init_meas = measure_bs1770_4_lufs_and_true_peak(&stereo_48k)?;
    if init_meas.integrated_lufs <= -69.5 {
        return Err(
            "cannot master near-silent audio (< -69.5 LUFS) to EBU R128 -23 LUFS".to_string(),
        );
    }

    let mut gain_db = cfg.target_lufs - init_meas.integrated_lufs;
    let mut ceiling_dbtp = cfg.max_true_peak_dbtp - 0.06; // 0.06 dB safety margin below -1.0 dBTP
    let mut final_buf = stereo_48k.clone();
    let mut final_meas = init_meas;

    for _iter in 0..12 {
        let lin_gain = 10.0f64.powf(gain_db / 20.0) as f32;
        let scaled: Vec<f32> = stereo_48k.samples.iter().map(|&s| s * lin_gain).collect();
        let limited =
            apply_brickwall_lookahead_true_peak_limiter(&scaled, CANONICAL_SAMPLE_RATE_HZ, ceiling_dbtp);
        final_buf = AudioBufferF32::new(CANONICAL_SAMPLE_RATE_HZ, 2, limited)?;
        final_meas = measure_bs1770_4_lufs_and_true_peak(&final_buf)?;

        let lufs_err = cfg.target_lufs - final_meas.integrated_lufs;
        let tp_ok = final_meas.true_peak_dbtp <= cfg.max_true_peak_dbtp;
        if lufs_err.abs() <= (cfg.tolerance_lu * 0.4).min(0.20) && tp_ok {
            break;
        }
        if !tp_ok {
            ceiling_dbtp -= (final_meas.true_peak_dbtp - cfg.max_true_peak_dbtp) + 0.05;
        }
        gain_db += lufs_err;
    }

    if (final_meas.integrated_lufs - cfg.target_lufs).abs() > cfg.tolerance_lu
        || final_meas.true_peak_dbtp > cfg.max_true_peak_dbtp
    {
        return Err(format!(
            "EBU R128 mastering failed closed: measured {:.2} LUFS (target {:.2} +/- {:.2}), {:.2} dBTP (ceiling <= {:.2})",
            final_meas.integrated_lufs,
            cfg.target_lufs,
            cfg.tolerance_lu,
            final_meas.true_peak_dbtp,
            cfg.max_true_peak_dbtp
        ));
    }

    let purpose = if cfg.purpose.trim().is_empty() {
        "story-master-ebu-r128"
    } else {
        cfg.purpose.trim()
    };
    let qac_v1_bytes = encode_story_pcm_to_qac_v1(
        &final_buf.samples,
        2,
        CANONICAL_SAMPLE_RATE_HZ,
        cfg.start_flick,
        purpose,
    )?;
    let wav_pcm24_bytes = write_wav_pcm24(&final_buf)?;
    let wav_pcm16_bytes = write_wav_pcm16(&final_buf)?;

    Ok(MasteredAudioOutputs {
        mastered_audio: final_buf,
        measurement: final_meas,
        applied_makeup_gain_db: gain_db,
        limiter_ceiling_dbtp: ceiling_dbtp,
        qac_v1_bytes,
        wav_pcm24_bytes,
        wav_pcm16_bytes,
    })
}

// ============================================================================
// 7. Unit Tests (Zero Mocks — Real DSP, QECP-87, WAV/QAC v1 Round-Trips)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::present_qac::inspect_qac_bytes;
    use qualia_core_db::crypto::network::qecp::QecpSecretKey87;
    use qualia_core_db::story_bible::VoiceConsentGrant;

    fn make_test_tone(sr: u32, ch: u16, dur_s: f64, freq_hz: f64, amp: f32) -> AudioBufferF32 {
        let frames = ((sr as f64) * dur_s).round() as usize;
        let mut samples = Vec::with_capacity(frames * usize::from(ch));
        for n in 0..frames {
            let t = (n as f64) / f64::from(sr);
            let s = (TAU * freq_hz * t).sin() as f32 * amp;
            for _ in 0..ch {
                samples.push(s);
            }
        }
        AudioBufferF32::new(sr, ch, samples).unwrap()
    }

    #[test]
    fn wav_pcm16_pcm24_f32_roundtrip_resampling_and_corrupt_rejection() {
        // Odd frame count (101) in mono PCM24 also exercises RIFF odd-byte chunk padding!
        let mono_src = AudioBufferF32::new(
            44_100,
            1,
            (0..101)
                .map(|i| ((i as f64 * 0.13).sin() * 0.75) as f32)
                .collect(),
        )
        .unwrap();

        let wav16 = write_wav_pcm16(&mono_src).unwrap();
        let dec16 = read_wav_f32(&wav16).unwrap();
        assert_eq!(dec16.sample_rate_hz, 44_100);
        assert_eq!(dec16.channels, 1);
        assert_eq!(dec16.frame_count(), 101);
        for (&a, &b) in mono_src.samples.iter().zip(dec16.samples.iter()) {
            assert!((a - b).abs() < 4.0e-5, "PCM16 roundtrip error: {a} vs {b}");
        }

        let wav24 = write_wav_pcm24(&mono_src).unwrap();
        assert_eq!(wav24.len() % 2, 0, "RIFF odd data chunk must be word-padded");
        let dec24 = read_wav_f32(&wav24).unwrap();
        assert_eq!(dec24.frame_count(), 101);
        for (&a, &b) in mono_src.samples.iter().zip(dec24.samples.iter()) {
            assert!((a - b).abs() < 2.5e-7, "PCM24 roundtrip error: {a} vs {b}");
        }

        let stereo_src = make_test_tone(48_000, 2, 0.05, 440.0, 0.5);
        let wav_f32 = write_wav_f32(&stereo_src).unwrap();
        let dec_f32 = read_wav_f32(&wav_f32).unwrap();
        assert_eq!(dec_f32.samples, stereo_src.samples);

        // Resample 44.1 kHz -> 48 kHz preserves duration & smoothness
        let resampled = read_wav_48khz_f32(&wav24).unwrap();
        assert_eq!(resampled.sample_rate_hz, 48_000);
        let expected_frames = ((101.0 * 48_000.0) / 44_100.0f64).round() as usize;
        assert_eq!(resampled.frame_count(), expected_frames);

        // Fail-closed on corrupt/truncated headers and data chunks
        assert!(read_wav_f32(b"NOPE").is_err());
        assert!(read_wav_f32(&wav16[..wav16.len() - 7]).is_err(), "truncated data must fail");
        let mut bad_magic = wav16.clone();
        bad_magic[8..12].copy_from_slice(b"AVI ");
        assert!(read_wav_f32(&bad_magic).is_err());
        let mut bad_align = wav16.clone();
        bad_align[32..34].copy_from_slice(&99u16.to_le_bytes());
        assert!(read_wav_f32(&bad_align).is_err());
    }

    #[test]
    fn offline_tts_fails_closed_on_missing_binary_and_enforces_qecp87_consent() {
        let tmp_dir = env::temp_dir().join(format!("synth_tts_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();

        let model_path = tmp_dir.join("en_US-lessac-medium.onnx");
        fs::write(&model_path, b"model-placeholder-header-for-path-existence-check").unwrap();

        // 1. Living natural-person voice WITHOUT QECP-87 consent must fail closed
        let req_no_consent = OfflineTtsRequest {
            text: "Riparian shade lowers summer stream temperature.".to_string(),
            engine: OfflineTtsEngine::Piper,
            model_path: model_path.clone(),
            binary_override: Some(tmp_dir.join("nonexistent_piper_bin")),
            speaker_id: None,
            length_scale: 1.0,
            output_wav_path: None,
            consent: OfflineTtsConsentSpec {
                depicts_living_natural_person: true,
                qecp87_consent_file: None,
                ..Default::default()
            },
        };
        let err_consent = synthesize_offline_tts_wav(&req_no_consent).unwrap_err();
        assert_eq!(err_consent.code, "TTS_CONSENT_REQUIRED");
        assert!(!err_consent.consent_verified);

        // 2. Real cryptographic QECP-87 (Ed25519 + ML-DSA-87) consent bundle
        let seed = [0x42u8; 32];
        let (sk, _) = QecpSecretKey87::derive_from_master_seed(&seed, b"actor-voice");
        let now_unix = 1_800_000_000u64;
        let grant = VoiceConsentGrant {
            principal_did_hash: q_hash("did:q42:actor:narrator"),
            character_did_hash: q_hash("did:q42:actor:narrator"),
            project_did_hash: q_hash("did:q42:story:creek"),
            issued_at_unix: now_unix - 100,
            expires_at_unix: now_unix + 86_400,
            scope_flags: CONSENT_SCOPE_VOICE_SYNTHESIS,
            depicts_living_natural_person: true,
            typed_as_owl_thing_or_artifact: false,
            revoked: false,
            _pad: 0,
        };
        let signed = SignedVoiceConsentVaultEntry::sign_deterministic(&sk, grant).unwrap();
        let mut wire = [0u8; SIGNED_VOICE_CONSENT_WIRE_LEN];
        signed.encode_into(&mut wire);
        let qecp_path = tmp_dir.join("narrator.qecp");
        fs::write(&qecp_path, &wire).unwrap();

        // 3. Tampered QECP-87 signature must fail closed
        let mut tampered_wire = wire;
        tampered_wire[100] ^= 0xFF;
        let tampered_path = tmp_dir.join("tampered.qecp");
        fs::write(&tampered_path, &tampered_wire).unwrap();
        let mut req_tampered = req_no_consent.clone();
        req_tampered.consent.qecp87_consent_file = Some(tampered_path);
        req_tampered.consent.verification_unix_override = Some(now_unix);
        let err_tampered = synthesize_offline_tts_wav(&req_tampered).unwrap_err();
        assert_eq!(err_tampered.code, "TTS_CONSENT_SIGNATURE_FAILED");

        // 4. Valid QECP-87 consent verifies cleanly, then fails closed when local TTS binary is absent
        let mut req_missing_bin = req_no_consent;
        req_missing_bin.consent.qecp87_consent_file = Some(qecp_path);
        req_missing_bin.consent.expected_project_did = Some("did:q42:story:creek".to_string());
        req_missing_bin.consent.expected_character_did = Some("did:q42:actor:narrator".to_string());
        req_missing_bin.consent.verification_unix_override = Some(now_unix);

        let err_bin = synthesize_offline_tts_wav(&req_missing_bin).unwrap_err();
        assert_eq!(err_bin.code, "TTS_BINARY_NOT_FOUND");
        assert!(err_bin.consent_verified);
        assert!(!err_bin.binary_found);
        assert!(err_bin.model_found);

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn forced_alignment_vad_segments_words_to_flicks_and_emits_smil_ttml_vtt() {
        // Construct a test waveform with 3 distinct active speech bursts separated by silence:
        // [0.20..0.55s], [0.95..1.35s], [1.70..2.10s] at 48 kHz
        let sr = CANONICAL_SAMPLE_RATE_HZ;
        let total_frames = (2.3 * f64::from(sr)) as usize;
        let mut mono = vec![0.0f32; total_frames];
        let bursts = [(0.20f64, 0.55f64), (0.95, 1.35), (1.70, 2.10)];
        for (idx, &(t0, t1)) in bursts.iter().enumerate() {
            let f0 = (t0 * f64::from(sr)) as usize;
            let f1 = (t1 * f64::from(sr)) as usize;
            for n in f0..f1 {
                let t = (n as f64) / f64::from(sr);
                let env = (PI * ((n - f0) as f64) / ((f1 - f0) as f64)).sin();
                let f_base = 140.0 + (idx as f64) * 35.0;
                let sig = 0.25 * (TAU * f_base * t).sin() + 0.12 * (TAU * 3.1 * f_base * t).sin();
                mono[n] = (env * sig) as f32;
            }
        }
        let buf = AudioBufferF32::new(sr, 1, mono).unwrap();
        let spans = align_transcript_to_audio_flicks("Riparian shade cools.", &buf, 0).unwrap();
        assert_eq!(spans.len(), 3);

        // Verify exact flick alignment to active speech bursts (not naive uniform 0..2.3s split!)
        for (i, &(t0, t1)) in bursts.iter().enumerate() {
            let s_sec = (spans[i].start_flick as f64) / (FLICKS_PER_SECOND as f64);
            let e_sec = (spans[i].end_flick as f64) / (FLICKS_PER_SECOND as f64);
            assert!(
                (s_sec - t0).abs() < 0.08,
                "word {i} start {s_sec:.3}s should match burst start {t0:.3}s"
            );
            assert!(
                (e_sec - t1).abs() < 0.08,
                "word {i} end {e_sec:.3}s should match burst end {t1:.3}s"
            );
            assert!(spans[i].end_flick > spans[i].start_flick);
            assert_eq!(spans[i].start_flick % FLICKS_PER_SAMPLE_48KHZ, 0);
        }

        let smil = emit_smil3_audio_overlay("audio/dialogue.qac", "chapter1.xhtml", &spans, "seq_dlg")
            .unwrap();
        assert!(smil.contains("<smil xmlns=\"http://www.w3.org/ns/SMIL\""));
        assert!(smil.contains("<seq id=\"seq_dlg\""));
        assert!(smil.contains("<par id=\"par_0001\">"));
        assert!(smil.contains("clipBegin="));

        let (ttml, vtt) =
            emit_ttml2_and_webvtt("Creek Story", "en-AU", 24, &spans, 4).unwrap();
        assert!(ttml.contains("xmlns=\"http://www.w3.org/ns/ttml\""));
        assert!(ttml.contains("<span begin="));
        assert!(ttml.contains("Riparian"));
        assert!(vtt.starts_with("WEBVTT - Creek Story"));
        assert!(vtt.contains("-->"));
        assert!(vtt.contains("cools."));

        // Silent waveform must fail closed
        let silence = AudioBufferF32::new(sr, 1, vec![0.0f32; 48_000]).unwrap();
        assert!(align_transcript_to_audio_flicks("Silent test", &silence, 0).is_err());
    }

    #[test]
    fn spatial_rir_convolution_and_foa_hrtf_itd_ild_localization() {
        let rir = generate_room_impulse_response(&RoomAcousticSpec::default()).unwrap();
        assert_eq!(rir.channels, 1);
        assert!(rir.frame_count() >= 1000);
        let rir_energy: f64 = rir.samples.iter().map(|&v| f64::from(v) * f64::from(v)).sum();
        assert!((rir_energy - 1.0).abs() < 1e-4, "RIR energy normalized to 1.0");

        // Compare UPOLA FFT convolution against direct FIR on a real transient + tone signal
        let dry = make_test_tone(48_000, 1, 0.08, 520.0, 0.4);
        let short_rir = AudioBufferF32::new(48_000, 1, rir.samples[..300].to_vec()).unwrap();
        let conv_upola = convolve_rir(&dry, &short_rir).unwrap();
        assert_eq!(conv_upola.frame_count(), dry.frame_count() + short_rir.frame_count() - 1);
        let mut max_err = 0.0f32;
        for n in 0..conv_upola.frame_count() {
            let mut acc = 0.0f64;
            for m in 0..short_rir.frame_count() {
                if n >= m && n - m < dry.frame_count() {
                    acc += f64::from(dry.samples[n - m]) * f64::from(short_rir.samples[m]);
                }
            }
            max_err = max_err.max((conv_upola.samples[n] - acc as f32).abs());
        }
        assert!(max_err < 1e-4, "UPOLA FFT convolution error {max_err} >= 1e-4");

        // Click test for ITD + energy ILD localization:
        // Left source (+PI/2 in AmbiX +Y=left): Left ear leads in time and has higher energy
        let mut click = vec![0.0f32; 512];
        click[16] = 1.0;
        let click_buf = AudioBufferF32::new(48_000, 1, click).unwrap();

        let foa_left = encode_ambisonics_foa(&click_buf, core::f32::consts::FRAC_PI_2, 0.0, 1.0).unwrap();
        assert!(foa_left.y[16] > 0.99 && foa_left.x[16].abs() < 1e-5);
        let bin_left = decode_foa_to_binaural_hrtf(&foa_left).unwrap();

        let (mut l_energy, mut r_energy) = (0.0f64, 0.0f64);
        let (mut l_peak_idx, mut r_peak_idx) = (0usize, 0usize);
        let (mut l_peak, mut r_peak) = (0.0f32, 0.0f32);
        for f in 0..bin_left.frame_count() {
            let lv = bin_left.samples[f * 2];
            let rv = bin_left.samples[f * 2 + 1];
            l_energy += f64::from(lv) * f64::from(lv);
            r_energy += f64::from(rv) * f64::from(rv);
            if lv.abs() > l_peak {
                l_peak = lv.abs();
                l_peak_idx = f;
            }
            if rv.abs() > r_peak {
                r_peak = rv.abs();
                r_peak_idx = f;
            }
        }
        assert!(
            l_peak_idx < r_peak_idx,
            "hard-left source must arrive earlier on left ear (L={l_peak_idx}, R={r_peak_idx})"
        );
        assert!(
            l_energy > r_energy * 1.4,
            "hard-left source must have stronger left energy (L={l_energy:.4}, R={r_energy:.4})"
        );

        // Right source (-PI/2): mirror symmetry
        let foa_right = encode_ambisonics_foa(&click_buf, -core::f32::consts::FRAC_PI_2, 0.0, 1.0).unwrap();
        let bin_right = decode_foa_to_binaural_hrtf(&foa_right).unwrap();
        let (mut rl_e, mut rr_e) = (0.0f64, 0.0f64);
        let (mut rl_idx, mut rr_idx) = (0usize, 0usize);
        let (mut rl_pk, mut rr_pk) = (0.0f32, 0.0f32);
        for f in 0..bin_right.frame_count() {
            let lv = bin_right.samples[f * 2];
            let rv = bin_right.samples[f * 2 + 1];
            rl_e += f64::from(lv) * f64::from(lv);
            rr_e += f64::from(rv) * f64::from(rv);
            if lv.abs() > rl_pk {
                rl_pk = lv.abs();
                rl_idx = f;
            }
            if rv.abs() > rr_pk {
                rr_pk = rv.abs();
                rr_idx = f;
            }
        }
        assert!(rr_idx < rl_idx, "hard-right source must arrive earlier on right ear");
        assert!(rr_e > rl_e * 1.4, "hard-right source must have stronger right energy");

        // Frequency-dependent head-shadowing ILD shelf check: 4 kHz ILD > 250 Hz ILD
        let tone_low = make_test_tone(48_000, 1, 0.15, 250.0, 0.5);
        let tone_hi = make_test_tone(48_000, 1, 0.15, 4_000.0, 0.5);
        let bin_low =
            decode_foa_to_binaural_hrtf(&encode_ambisonics_foa(&tone_low, core::f32::consts::FRAC_PI_2, 0.0, 1.0).unwrap())
                .unwrap();
        let bin_hi =
            decode_foa_to_binaural_hrtf(&encode_ambisonics_foa(&tone_hi, core::f32::consts::FRAC_PI_2, 0.0, 1.0).unwrap())
                .unwrap();
        let ild_db = |b: &AudioBufferF32| -> f64 {
            let mut el = 0.0f64;
            let mut er = 0.0f64;
            for f in 1000..b.frame_count().saturating_sub(200) {
                el += f64::from(b.samples[f * 2]).powi(2);
                er += f64::from(b.samples[f * 2 + 1]).powi(2);
            }
            10.0 * (el / er.max(1e-12)).log10()
        };
        let ild_250 = ild_db(&bin_low);
        let ild_4k = ild_db(&bin_hi);
        assert!(
            ild_4k > ild_250 + 4.0,
            "head-shadow shelf must yield larger ILD at 4 kHz ({ild_4k:.2} dB) than 250 Hz ({ild_250:.2} dB)"
        );
    }

    #[test]
    fn sidechain_ducking_attenuates_music_under_dialogue() {
        let sr = CANONICAL_SAMPLE_RATE_HZ;
        let bed = make_test_tone(sr, 2, 2.0, 220.0, 0.20);
        // Dialogue active ONLY in [0.70s .. 1.30s]
        let frames = bed.frame_count();
        let mut dlg_samples = vec![0.0f32; frames * 2];
        let f_start = (0.70 * f64::from(sr)) as usize;
        let f_end = (1.30 * f64::from(sr)) as usize;
        for f in f_start..f_end {
            let s = (TAU * 340.0 * (f as f64) / f64::from(sr)).sin() as f32 * 0.25;
            dlg_samples[f * 2] = s;
            dlg_samples[f * 2 + 1] = s;
        }
        let dlg = AudioBufferF32::new(sr, 2, dlg_samples).unwrap();
        let ducked = sidechain_duck_stereo(&bed, &dlg, &SidechainDuckConfig::default()).unwrap();

        let rms_range = |buf: &AudioBufferF32, t0: f64, t1: f64| -> f64 {
            let a = (t0 * f64::from(sr)) as usize;
            let b = (t1 * f64::from(sr)) as usize;
            let sq: f64 = (a..b)
                .map(|f| f64::from(buf.samples[f * 2]).powi(2))
                .sum();
            (sq / ((b - a) as f64)).sqrt()
        };

        let rms_pre = rms_range(&ducked, 0.10, 0.50);
        let rms_during = rms_range(&ducked, 0.85, 1.20);
        let rms_post = rms_range(&ducked, 1.75, 1.95);
        let duck_db = 20.0 * (rms_during / rms_pre).log10();
        assert!(
            (-12.6..=-11.2).contains(&duck_db),
            "expected ~ -12 dB music ducking under dialogue, got {duck_db:.2} dB"
        );
        assert!(
            (20.0 * (rms_post / rms_pre).log10()).abs() < 1.0,
            "music should recover after dialogue release"
        );
    }

    #[test]
    fn jl_cut_mixing_flick_exact_and_equal_power_crossfade() {
        assert_eq!(FLICKS_PER_SAMPLE_48KHZ, 14_700);
        assert_eq!(flicks_to_samples_48khz(FLICKS_PER_SECOND), 48_000);
        assert_eq!(samples_to_flicks_48khz(48_000), FLICKS_PER_SECOND);

        let sr = CANONICAL_SAMPLE_RATE_HZ;
        let clip_a = make_test_tone(sr, 1, 1.0, 261.63, 0.25);
        let clip_b = make_test_tone(sr, 1, 1.0, 392.00, 0.25);
        let half_sec = FLICKS_PER_SECOND / 2;
        let xfade = FLICKS_PER_SECOND / 10; // 100 ms

        let tracks = vec![
            AudioStemTrack {
                track_id: "scene1_l_cut".to_string(),
                kind: AudioStemKind::Ambience,
                audio: clip_a,
                gain_linear: 1.0,
                pan: 0.0,
                jl_cut: JlCutSpec {
                    visual_in_flick: 0,
                    visual_out_flick: half_sec,
                    j_cut_lead_flicks: 0,
                    l_cut_tail_flicks: xfade, // extends 100 ms past picture cut
                    fade_in_flicks: 0,
                    fade_out_flicks: xfade,
                },
                duck_under_dialogue: false,
            },
            AudioStemTrack {
                track_id: "scene2_j_cut".to_string(),
                kind: AudioStemKind::Ambience,
                audio: clip_b,
                gain_linear: 1.0,
                pan: 0.0,
                jl_cut: JlCutSpec {
                    visual_in_flick: half_sec + xfade,
                    visual_out_flick: FLICKS_PER_SECOND,
                    j_cut_lead_flicks: xfade, // starts 100 ms before scene 2 picture cut
                    l_cut_tail_flicks: 0,
                    fade_in_flicks: xfade,
                    fade_out_flicks: 0,
                },
                duck_under_dialogue: false,
            },
        ];

        let mixed = mix_multitrack_jl_cuts_with_ducking(
            &tracks,
            &SidechainDuckConfig::default(),
            Some(FLICKS_PER_SECOND),
        )
        .unwrap();
        assert_eq!(mixed.sample_rate_hz, 48_000);
        assert_eq!(mixed.channels, 2);
        assert_eq!(mixed.frame_count(), 48_000);

        // Verify equal-power energy conservation inside the J/L-cut crossfade window [0.50s .. 0.60s]
        let f_pre = (0.20 * 48_000.0) as usize..(0.45 * 48_000.0) as usize;
        let f_xfade = (0.505 * 48_000.0) as usize..(0.595 * 48_000.0) as usize;
        let rms = |r: core::ops::Range<usize>| -> f64 {
            let n = r.len() as f64;
            let e: f64 = r.map(|f| f64::from(mixed.samples[f * 2]).powi(2)).sum();
            (e / n).sqrt()
        };
        let rms_pre = rms(f_pre);
        let rms_xfade = rms(f_xfade);
        let diff_db = 20.0 * (rms_xfade / rms_pre).log10();
        assert!(
            diff_db.abs() < 0.7,
            "equal-power raised-cosine J/L-cut crossfade drifted by {diff_db:.2} dB"
        );
    }

    #[test]
    fn bs1770_4_k_weighting_gating_true_peak_and_ebu_r128_qac_v1_mastering() {
        let sr = CANONICAL_SAMPLE_RATE_HZ;

        // 1. K-weighting frequency weighting check: 2 kHz boost > 1 kHz > 100 Hz > 30 Hz
        let t30 = make_test_tone(sr, 2, 1.0, 30.0, 0.1);
        let t100 = make_test_tone(sr, 2, 1.0, 100.0, 0.1);
        let t2k = make_test_tone(sr, 2, 1.0, 2_000.0, 0.1);
        let m30 = measure_bs1770_4_lufs_and_true_peak(&t30).unwrap();
        let m100 = measure_bs1770_4_lufs_and_true_peak(&t100).unwrap();
        let m2k = measure_bs1770_4_lufs_and_true_peak(&t2k).unwrap();
        assert!(m2k.integrated_lufs > m100.integrated_lufs + 3.0);
        assert!(m100.integrated_lufs > m30.integrated_lufs + 2.5);

        // 2. Relative -10 LU gate check: 1.6s active @ -18 LUFS + 1.6s very quiet @ -45 LUFS
        let loud_frames = (sr as usize * 16) / 10;
        let total_frames = (sr as usize * 32) / 10;
        let mut gated_samples = Vec::with_capacity(total_frames * 2);
        for f in 0..total_frames {
            let amp = if f < loud_frames { 0.14 } else { 0.006 };
            let s = (TAU * 440.0 * (f as f64) / f64::from(sr)).sin() as f32 * amp;
            gated_samples.push(s);
            gated_samples.push(s);
        }
        let gated_buf = AudioBufferF32::new(sr, 2, gated_samples).unwrap();
        let meas_gated = measure_bs1770_4_lufs_and_true_peak(&gated_buf).unwrap();
        let loud_only = make_test_tone(sr, 2, 1.6, 440.0, 0.14);
        let meas_loud = measure_bs1770_4_lufs_and_true_peak(&loud_only).unwrap();
        assert!(
            (meas_gated.integrated_lufs - meas_loud.integrated_lufs).abs() < 0.8,
            "BS.1770-4 -10 LU relative gate must exclude quiet segment (gated={:.2}, loud={:.2})",
            meas_gated.integrated_lufs,
            meas_loud.integrated_lufs
        );

        // 3. 4x oversampled true-peak inter-sample overshoot detection (> sample peak 0.90)
        let mut isp = vec![0.0f32; 128];
        for i in (16..96).step_by(4) {
            isp[i] = 0.90;
            isp[i + 1] = 0.90;
            isp[i + 2] = -0.90;
            isp[i + 3] = -0.90;
        }
        let isp_buf = AudioBufferF32::new(sr, 1, isp).unwrap();
        let isp_meas = measure_bs1770_4_lufs_and_true_peak(&isp_buf).unwrap();
        assert!(
            isp_meas.true_peak_linear > 0.99,
            "4x oversampler must detect inter-sample overshoot > 0.99 (got {:.3})",
            isp_meas.true_peak_linear
        );

        // 4. Master dynamic dialogue+music mix with hot peaks to exact EBU R128 + .qac v1 + WAV!
        let mut mix = make_test_tone(sr, 2, 1.5, 300.0, 0.06);
        // Inject hot transient peaks near 0.95 full scale
        for idx in [12_000usize, 36_000, 52_000] {
            for k in 0..24 {
                let s = (TAU * 1200.0 * (k as f64) / f64::from(sr)).sin() as f32 * 0.95;
                mix.samples[(idx + k) * 2] += s;
                mix.samples[(idx + k) * 2 + 1] += s;
            }
        }

        let mastered = master_to_ebu_r128_and_qac_v1(&mix, &MasteringConfig::default()).unwrap();
        assert!(
            (mastered.measurement.integrated_lufs - (-23.0)).abs() <= 0.5,
            "mastered loudness {:.2} LUFS outside -23.0 +/- 0.5 LUFS",
            mastered.measurement.integrated_lufs
        );
        assert!(
            mastered.measurement.true_peak_dbtp <= -1.0,
            "mastered true peak {:.2} dBTP exceeds -1.0 dBTP",
            mastered.measurement.true_peak_dbtp
        );
        assert!(mastered.measurement.ebu_r128_compliant);

        // Verify canonical .qac v1 container via Synth QAC inspector
        assert_eq!(&mastered.qac_v1_bytes[0..8], b"qac\0\0\0\0\0");
        let qac_rep = inspect_qac_bytes(&mastered.qac_v1_bytes);
        assert!(qac_rep.is_v1_magic && qac_rep.admitted);
        assert_eq!(qac_rep.entries[0].channels, 2);
        assert_eq!(qac_rep.entries[0].rate_num, 48_000);

        // Verify 24-bit and 16-bit WAV round-trips match mastered buffer
        let dec24 = read_wav_f32(&mastered.wav_pcm24_bytes).unwrap();
        let dec16 = read_wav_f32(&mastered.wav_pcm16_bytes).unwrap();
        assert_eq!(dec24.channels, 2);
        assert_eq!(dec24.sample_rate_hz, 48_000);
        assert_eq!(dec16.frame_count(), mastered.mastered_audio.frame_count());
    }
}
