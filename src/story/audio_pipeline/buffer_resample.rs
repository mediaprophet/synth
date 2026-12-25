// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use core::f64::consts::PI;
use qualia_core_db::story_bible::FLICKS_PER_SECOND;
use serde::{Deserialize, Serialize};

use super::CANONICAL_SAMPLE_RATE_HZ;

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
                let inv_sqrt2 = core::f32::consts::FRAC_1_SQRT_2;
                for frame in self.samples.chunks_exact(ch) {
                    let mut l = frame[0];
                    let mut r = frame[1];
                    if ch >= 3 {
                        let c = frame[2] * inv_sqrt2;
                        l += c;
                        r += c;
                    }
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
                let win = 0.42 + 0.50 * (PI * u).cos() + 0.08 * (2.0 * PI * u).cos();
                let w = sinc * win;
                weights.push((k as usize, w));
                w_sum += w;
            }

            if w_sum.abs() <= 1.0e-12 {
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
