// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::audio::qac::spatial_dsp::{
    gate_block_energies_bs1770, measure_true_peak_4x_f32, new_k_weighting_cascade, QualityStatus,
};
use serde::{Deserialize, Serialize};

use super::buffer_resample::AudioBufferF32;
use super::{EBU_R128_MAX_TRUE_PEAK_DBTP, EBU_R128_TARGET_LUFS, EBU_R128_TOLERANCE_LU};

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
        0.0
    } else if channel_idx >= 4 {
        1.41
    } else {
        1.0
    }
}

/// Measure true ITU-R BS.1770-4 K-weighted gated loudness (`-70 LKFS` abs + `-10 LU` rel gate,
/// 400 ms blocks with 75% overlap) and 4x polyphase windowed-sinc oversampled true peak (`dBTP`).
pub fn measure_bs1770_4_lufs_and_true_peak(
    audio: &AudioBufferF32,
) -> Result<Bs1770Measurement, String> {
    if audio.samples.is_empty() || audio.sample_rate_hz < 8_000 {
        return Err("cannot measure BS.1770-4 loudness on empty or < 8 kHz audio".to_string());
    }
    let ch = usize::from(audio.channels);
    let frames = audio.frame_count();
    let sr_f = f64::from(audio.sample_rate_hz);

    let mut k_filters = Vec::with_capacity(ch);
    for _ in 0..ch {
        k_filters.push(
            new_k_weighting_cascade(sr_f)
                .map_err(|e| format!("BS.1770-4 K-weighting design failed: {e:?}"))?,
        );
    }

    let mut frame_weighted_energy = Vec::with_capacity(frames);
    let mut deinterleaved = vec![vec![0.0f32; frames + 6]; ch];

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

    let momentary_max_lufs = block_energies.iter().copied().fold(0.0f64, f64::max);
    let momentary_max_lufs = energy_to_lufs_local(momentary_max_lufs);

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
