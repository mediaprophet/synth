// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use core::f64::consts::{PI, TAU};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

use crate::story::qac_emf_hmc::encode_story_pcm_to_qac_v1;

use super::bs1770_measure::{measure_bs1770_4_lufs_and_true_peak, Bs1770Measurement};
use super::buffer_resample::AudioBufferF32;
use super::wav_codec::{write_wav_pcm16, write_wav_pcm24};
use super::{
    CANONICAL_SAMPLE_RATE_HZ, EBU_R128_MAX_TRUE_PEAK_DBTP, EBU_R128_TARGET_LUFS,
    EBU_R128_TOLERANCE_LU,
};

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

    let mut tp_env = vec![0.0f64; frames];
    for n in 0..(frames + 6) {
        let mut p = if n < frames {
            f64::from(stereo_samples[n * 2].abs()).max(f64::from(stereo_samples[n * 2 + 1].abs()))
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

    let mut gain = vec![1.0f64; frames];
    for (n, &tp) in tp_pooled.iter().enumerate() {
        if tp > ceiling_lin {
            gain[n] = (ceiling_lin / tp).clamp(1.0e-5, 1.0);
        }
    }

    let att_decay = (-1.0 / (0.003 * sr)).exp();
    let rel_decay = (-1.0 / (0.080 * sr)).exp();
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
    let mut ceiling_dbtp = cfg.max_true_peak_dbtp - 0.06;
    let mut final_buf = stereo_48k.clone();
    let mut final_meas = init_meas;

    for _iter in 0..12 {
        let lin_gain = 10.0f64.powf(gain_db / 20.0) as f32;
        let scaled: Vec<f32> = stereo_48k.samples.iter().map(|&s| s * lin_gain).collect();
        let limited = apply_brickwall_lookahead_true_peak_limiter(
            &scaled,
            CANONICAL_SAMPLE_RATE_HZ,
            ceiling_dbtp,
        );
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
