// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use core::f64::consts::TAU;
use qualia_core_db::audio::qac::spatial_dsp::{
    pinna_elevation_notch_hz, place_cubic_lagrange_fractional_impulse, woodworth_itd_seconds,
    BiquadCoeffs, BiquadDf2t,
};
use serde::{Deserialize, Serialize};

use super::buffer_resample::AudioBufferF32;
use super::spatial_rir::convolve_1d_direct_or_upola;
use super::{DEFAULT_HEAD_RADIUS_M, DEFAULT_SPEED_OF_SOUND_M_S};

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
            elevation_rad: elevation_rad
                .clamp(-core::f32::consts::FRAC_PI_2, core::f32::consts::FRAC_PI_2),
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
    let max_re_cardioid = 3.0f64.sqrt();

    const HRIR_TAPS: usize = 96;
    let mut h_l = [[0.0f32; HRIR_TAPS]; 4];
    let mut h_r = [[0.0f32; HRIR_TAPS]; 4];

    for sx in [-1.0f64, 1.0] {
        for sy in [-1.0f64, 1.0] {
            for sz in [-1.0f64, 1.0] {
                let ux = sx * inv_sqrt3;
                let uy = sy * inv_sqrt3;
                let uz = sz * inv_sqrt3;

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

                let lat = (-uy / (ux * ux + uy * uy).sqrt().max(1.0e-6)).clamp(-1.0, 1.0);
                let abs_lat = lat.abs();

                let (delay_l, delay_r) = if itd_s < 0.0 {
                    (0.0, itd_s.abs() * sr)
                } else {
                    (itd_s.abs() * sr, 0.0)
                };

                let (gain_l, shelf_db_l, gain_r, shelf_db_r) = if lat < 0.0 {
                    (
                        1.0 + 0.10 * abs_lat,
                        1.5 * abs_lat,
                        10.0f64.powf((-3.0 * abs_lat) / 20.0),
                        -9.5 * abs_lat,
                    )
                } else {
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
