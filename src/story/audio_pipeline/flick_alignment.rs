// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::story_bible::FLICKS_PER_SECOND;
use serde::{Deserialize, Serialize};

use super::buffer_resample::AudioBufferF32;
use super::FLICKS_PER_SAMPLE_48KHZ;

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
                    phonemes += 2;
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
    let hop_samples = (sr / 100).clamp(32, total_samples.max(32));
    let win_samples = (sr / 50).clamp(hop_samples, total_samples);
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
            let mut target_f_off = cum_e
                .iter()
                .position(|&c| c >= target_e)
                .unwrap_or(f_len / 2);
            target_f_off = target_f_off.clamp(1, f_len.saturating_sub(1));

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
            let start_flick =
                base_offset_flicks.saturating_add(samples_to_flicks(s0, audio.sample_rate_hz));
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
