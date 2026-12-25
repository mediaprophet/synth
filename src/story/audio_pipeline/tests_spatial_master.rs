// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use core::f64::consts::TAU;
use qualia_core_db::story_bible::FLICKS_PER_SECOND;

use crate::present_qac::inspect_qac_bytes;

use super::ambisonics_hrtf::{decode_foa_to_binaural_hrtf, encode_ambisonics_foa};
use super::bs1770_measure::measure_bs1770_4_lufs_and_true_peak;
use super::buffer_resample::AudioBufferF32;
use super::ebu_r128_master::{master_to_ebu_r128_and_qac_v1, MasteringConfig};
use super::flick_alignment::{flicks_to_samples_48khz, samples_to_flicks_48khz};
use super::jl_mixing::{
    mix_multitrack_jl_cuts_with_ducking, sidechain_duck_stereo, AudioStemKind, AudioStemTrack,
    JlCutSpec, SidechainDuckConfig,
};
use super::spatial_rir::{convolve_rir, generate_room_impulse_response, RoomAcousticSpec};
use super::wav_codec::read_wav_f32;
use super::{CANONICAL_SAMPLE_RATE_HZ, FLICKS_PER_SAMPLE_48KHZ};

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
fn spatial_rir_convolution_and_foa_hrtf_itd_ild_localization() {
    let rir = generate_room_impulse_response(&RoomAcousticSpec::default()).unwrap();
    assert_eq!(rir.channels, 1);
    assert!(rir.frame_count() >= 1000);
    let rir_energy: f64 = rir
        .samples
        .iter()
        .map(|&v| f64::from(v) * f64::from(v))
        .sum();
    assert!((rir_energy - 1.0).abs() < 1e-4, "RIR energy normalized to 1.0");

    let dry = make_test_tone(48_000, 1, 0.08, 520.0, 0.4);
    let short_rir = AudioBufferF32::new(48_000, 1, rir.samples[..300].to_vec()).unwrap();
    let conv_upola = convolve_rir(&dry, &short_rir).unwrap();
    assert_eq!(
        conv_upola.frame_count(),
        dry.frame_count() + short_rir.frame_count() - 1
    );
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

    let mut click = vec![0.0f32; 512];
    click[16] = 1.0;
    let click_buf = AudioBufferF32::new(48_000, 1, click).unwrap();

    let foa_left =
        encode_ambisonics_foa(&click_buf, core::f32::consts::FRAC_PI_2, 0.0, 1.0).unwrap();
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

    let foa_right =
        encode_ambisonics_foa(&click_buf, -core::f32::consts::FRAC_PI_2, 0.0, 1.0).unwrap();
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

    let tone_low = make_test_tone(48_000, 1, 0.15, 250.0, 0.5);
    let tone_hi = make_test_tone(48_000, 1, 0.15, 4_000.0, 0.5);
    let bin_low = decode_foa_to_binaural_hrtf(
        &encode_ambisonics_foa(&tone_low, core::f32::consts::FRAC_PI_2, 0.0, 1.0).unwrap(),
    )
    .unwrap();
    let bin_hi = decode_foa_to_binaural_hrtf(
        &encode_ambisonics_foa(&tone_hi, core::f32::consts::FRAC_PI_2, 0.0, 1.0).unwrap(),
    )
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
    let xfade = FLICKS_PER_SECOND / 10;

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
                l_cut_tail_flicks: xfade,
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
                j_cut_lead_flicks: xfade,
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

    let t30 = make_test_tone(sr, 2, 1.0, 30.0, 0.1);
    let t100 = make_test_tone(sr, 2, 1.0, 100.0, 0.1);
    let t2k = make_test_tone(sr, 2, 1.0, 2_000.0, 0.1);
    let m30 = measure_bs1770_4_lufs_and_true_peak(&t30).unwrap();
    let m100 = measure_bs1770_4_lufs_and_true_peak(&t100).unwrap();
    let m2k = measure_bs1770_4_lufs_and_true_peak(&t2k).unwrap();
    assert!(m2k.integrated_lufs > m100.integrated_lufs + 3.0);
    assert!(m100.integrated_lufs > m30.integrated_lufs + 2.5);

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

    let mut mix = make_test_tone(sr, 2, 1.5, 300.0, 0.06);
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

    assert_eq!(&mastered.qac_v1_bytes[0..8], b"qac\0\0\0\0\0");
    let qac_rep = inspect_qac_bytes(&mastered.qac_v1_bytes);
    assert!(qac_rep.is_v1_magic && qac_rep.admitted);
    assert_eq!(qac_rep.entries[0].channels, 2);
    assert_eq!(qac_rep.entries[0].rate_num, 48_000);

    let dec24 = read_wav_f32(&mastered.wav_pcm24_bytes).unwrap();
    let dec16 = read_wav_f32(&mastered.wav_pcm16_bytes).unwrap();
    assert_eq!(dec24.channels, 2);
    assert_eq!(dec24.sample_rate_hz, 48_000);
    assert_eq!(dec16.frame_count(), mastered.mastered_audio.frame_count());
}
