// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::buffer_resample::AudioBufferF32;

const WAVE_FORMAT_PCM: u16 = 0x0001;
const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

const KSDATAFORMAT_SUBTYPE_PCM: [u8; 16] = [
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];
const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: [u8; 16] = [
    0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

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

    let mut fmt_info: Option<(u16, u16, u32, u16, u16)> = None;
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
