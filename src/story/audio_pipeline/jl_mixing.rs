// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use core::f64::consts::PI;
use serde::{Deserialize, Serialize};

use super::buffer_resample::AudioBufferF32;
use super::flick_alignment::flicks_to_samples_48khz;
use super::CANONICAL_SAMPLE_RATE_HZ;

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
        return Err(
            "invalid non-finite or positive duck_depth_db in SidechainDuckConfig".to_string(),
        );
    }

    let sr = f64::from(bed_stereo.sample_rate_hz.max(1));
    let frames = bed_stereo.frame_count();
    let key_frames = dialogue_key_stereo.frame_count();
    let lookahead_frames =
        ((f64::from(cfg.lookahead_ms.max(0.0)) * 0.001 * sr).round() as usize).min(sr as usize);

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
        let pan_angle = (pan_clamped + 1.0) * 0.25 * PI;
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
        let end_frame = flicks_to_samples_48khz(track.jl_cut.audio_end_flick()).min(total_frames);
        if end_frame <= start_frame {
            continue;
        }
        let slot_frames = end_frame - start_frame;
        let active_frames = slot_frames.min(src_frames);
        let fade_in_n = flicks_to_samples_48khz(track.jl_cut.fade_in_flicks).min(active_frames);
        let fade_out_n = flicks_to_samples_48khz(track.jl_cut.fade_out_flicks).min(active_frames);

        let target_bus =
            if matches!(track.kind, AudioStemKind::Dialogue | AudioStemKind::VoiceOver) {
                &mut dialogue_bus
            } else if track.duck_under_dialogue {
                &mut duckable_bus
            } else {
                &mut other_bus
            };

        for local_f in 0..active_frames {
            let mut env = 1.0f64;
            if fade_in_n > 0 && local_f < fade_in_n {
                env *= equal_power_raised_cosine_fade_in(
                    (local_f as f64 + 0.5) / (fade_in_n as f64),
                );
            }
            if fade_out_n > 0 && local_f >= active_frames - fade_out_n {
                let out_pos = local_f - (active_frames - fade_out_n);
                env *= equal_power_raised_cosine_fade_out(
                    (out_pos as f64 + 0.5) / (fade_out_n as f64),
                );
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
