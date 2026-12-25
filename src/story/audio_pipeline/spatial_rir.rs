// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use core::f64::consts::{PI, TAU};
use serde::{Deserialize, Serialize};

use super::buffer_resample::AudioBufferF32;
use super::CANONICAL_SAMPLE_RATE_HZ;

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
        if !sp.is_finite() || sp <= 0.0 || sp >= dim || !lp.is_finite() || lp <= 0.0 || lp >= dim
        {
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
    let weighted_abs = area_yz
        * (f64::from(spec.wall_absorption[0]) + f64::from(spec.wall_absorption[1]))
        + area_xz * (f64::from(spec.wall_absorption[2]) + f64::from(spec.wall_absorption[3]))
        + area_xy * (f64::from(spec.wall_absorption[4]) + f64::from(spec.wall_absorption[5]));
    let alpha_bar = (weighted_abs / total_area).clamp(0.005, 0.995);
    let rt60_eyring =
        ((55.25 * volume) / (c * (-total_area * (1.0 - alpha_bar).ln()))).clamp(0.06, 6.0);

    let target_dur_s = spec
        .duration_s
        .map(|d| f64::from(d.clamp(0.02, 8.0)))
        .unwrap_or_else(|| (rt60_eyring * 0.85).clamp(0.08, 3.0));
    let num_taps = ((target_dur_s * sr).ceil() as usize).max(64);
    let mut ir = vec![0.0f64; num_taps];

    let refl: [f64; 6] = spec
        .wall_absorption
        .map(|a| (1.0 - f64::from(a)).max(0.0).sqrt());

    let direct_dist =
        ((sx - rx).powi(2) + (sy - ry).powi(2) + (sz - rz).powi(2)).sqrt().max(0.05);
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
        let decay_rate = (3.0 * core::f64::consts::LN_10) / rt60_eyring;
        let early_rms = (ir[..tail_start.max(1)]
            .iter()
            .map(|&v| v * v)
            .sum::<f64>()
            / (tail_start.max(1) as f64))
            .sqrt()
            .max(1.0e-5);
        let tail_scale = (early_rms * 0.22 * (-decay_rate * mixing_t).exp()).min(0.18);

        let mut rng_state = 0x5EED_9001_CAFE_B007u64;
        let mut lp_state = 0.0f64;
        let air_lp_alpha = (1.0 - (-TAU * 4200.0 / sr).exp()).clamp(0.05, 0.95);
        let stride = ((sr / 1800.0).round() as usize).max(16);

        for idx in tail_start..num_taps {
            let t = (idx as f64) / sr - direct_t;
            let env = (-decay_rate * t).exp();
            let impulse = if (idx - tail_start) % stride == 0 {
                rng_state = rng_state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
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

pub(super) fn convolve_1d_direct_or_upola(signal: &[f32], kernel: &[f32]) -> Vec<f32> {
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
pub fn convolve_rir(
    signal: &AudioBufferF32,
    rir: &AudioBufferF32,
) -> Result<AudioBufferF32, String> {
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
