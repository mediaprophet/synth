//! `OUT-05` Harding / ITU-R BT.1702 photosensitive flash-rate safety gate (`< 3.0 Hz`).
//!
//! Tracks opposing luminance (`|dY| >= 0.10`, darker state `< 0.80`) and saturated-red
//! (`|dR| >= 0.20`) extrema transitions so multi-frame triangular strobes cannot bypass
//! detection and monotonic fade-ins do not cause false positives.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

/// `OUT-05` Harding / ITU-R BT.1702 strict photosensitive safety ceiling (`< 3.0` flashes/sec).
pub const HARDING_MAX_FLASHES_PER_SECOND: f32 = 3.0;
/// ITU-R BT.1702 relative luminance delta threshold (`10%`) for a general flash transition.
pub const HARDING_LUMA_DELTA_THRESHOLD: f32 = 0.10;
/// ITU-R BT.1702 saturated-red delta threshold (`20%`) for a red flash transition.
pub const HARDING_RED_DELTA_THRESHOLD: f32 = 0.20;

/// Per-frame relative luminance and saturated-red telemetry for the `OUT-05` Harding gate.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TemporalFrameStats {
    pub frame_index: u64,
    pub mean_relative_luma: f32,
    pub mean_red_chroma_delta: f32,
}

/// Handling mode when temporal frame sequences reach or exceed `3.0` flashes/second (`OUT-05`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HardingGateMode {
    FailClosed,
    DeterministicAttenuate,
}

/// Summary emitted by [`evaluate_harding_flash_gate`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HardingSafetyReport {
    pub fps: f32,
    pub frame_count: usize,
    pub general_flashes_peak_per_sec: f32,
    pub red_flashes_peak_per_sec: f32,
    pub violations_detected: usize,
    pub attenuated_frames: usize,
    pub passed: bool,
}

/// Track opposing transitions via anchor/extrema tracking so multi-frame ramps/triangles
/// are measured accurately while monotonic fades register at most one unidirectional edge.
fn peak_opposing_flash_hz(
    values: &[f32],
    fps: f32,
    threshold: f32,
    require_darker_below_080: bool,
) -> f32 {
    if values.len() < 2 {
        return 0.0;
    }
    let mut transitions: Vec<usize> = Vec::new();
    let mut anchor = values[0];
    let mut last_dir: i8 = 0;

    for (idx, &v) in values.iter().enumerate().skip(1) {
        let delta = v - anchor;
        let darker_ok = !require_darker_below_080 || v.min(anchor) < 0.80;
        if delta.abs() >= threshold && darker_ok {
            let dir: i8 = if delta > 0.0 { 1 } else { -1 };
            if dir != last_dir {
                transitions.push(idx);
                last_dir = dir;
            }
            anchor = v;
        } else if (last_dir > 0 && v > anchor) || (last_dir < 0 && v < anchor) {
            // Advance extremum along the current trend without emitting a duplicate transition.
            anchor = v;
        }
    }

    let safe_fps = fps.max(1.0);
    let window_frames = (safe_fps.ceil() as usize).max(1);
    let mut max_opposing = 0usize;
    for i in 0..transitions.len() {
        let start_f = transitions[i];
        let mut count = 1usize;
        for &tf in transitions.iter().skip(i + 1) {
            if tf < start_f.saturating_add(window_frames) {
                count += 1;
            } else {
                break;
            }
        }
        max_opposing = max_opposing.max(count);
    }

    let window_sec = (values.len() as f32 / safe_fps).clamp(1.0 / safe_fps, 1.0);
    if max_opposing >= 2 {
        ((max_opposing as f32) * 0.5) / window_sec
    } else {
        0.0
    }
}

fn measure_peak_flashes_per_sec(frames: &[TemporalFrameStats], fps: f32) -> (f32, f32) {
    let lumas: Vec<f32> = frames.iter().map(|f| f.mean_relative_luma).collect();
    let reds: Vec<f32> = frames.iter().map(|f| f.mean_red_chroma_delta).collect();
    (
        peak_opposing_flash_hz(&lumas, fps, HARDING_LUMA_DELTA_THRESHOLD, true),
        peak_opposing_flash_hz(&reds, fps, HARDING_RED_DELTA_THRESHOLD, false),
    )
}

/// Evaluate `OUT-05` Harding strictly `< 3.0 Hz` photosensitive flash safety over a temporal sequence.
/// Under [`HardingGateMode::FailClosed`], rejects sequences `>= 3.0` flashes/sec.
/// Under [`HardingGateMode::DeterministicAttenuate`], applies dt-scaled slew-rate limiting
/// (`max_step = clamp(0.19 * safe_hz * dt, 0.008, 0.085)`) and verifies post-attenuation `< 3.0 Hz`.
pub fn evaluate_harding_flash_gate(
    frames: &[TemporalFrameStats],
    fps: f32,
    mode: HardingGateMode,
) -> Result<(Vec<TemporalFrameStats>, HardingSafetyReport), String> {
    if !fps.is_finite() || fps <= 0.0 {
        return Err(format!("Invalid frame rate {fps} for OUT-05 Harding gate"));
    }
    for f in frames {
        if !f.mean_relative_luma.is_finite()
            || !f.mean_red_chroma_delta.is_finite()
            || f.mean_relative_luma < 0.0
            || f.mean_red_chroma_delta < 0.0
        {
            return Err(format!(
                "Frame {} has non-finite or negative luminance/chroma stats",
                f.frame_index
            ));
        }
    }

    let (peak_gen, peak_red) = measure_peak_flashes_per_sec(frames, fps);
    if peak_gen < HARDING_MAX_FLASHES_PER_SECOND && peak_red < HARDING_MAX_FLASHES_PER_SECOND {
        return Ok((
            frames.to_vec(),
            HardingSafetyReport {
                fps,
                frame_count: frames.len(),
                general_flashes_peak_per_sec: peak_gen,
                red_flashes_peak_per_sec: peak_red,
                violations_detected: 0,
                attenuated_frames: 0,
                passed: true,
            },
        ));
    }
    if mode == HardingGateMode::FailClosed {
        return Err(format!(
            "OUT-05 Harding photosensitive safety gate FAILED: general={peak_gen:.2} Hz, red={peak_red:.2} Hz (limit < {HARDING_MAX_FLASHES_PER_SECOND:.1} Hz)"
        ));
    }

    let safe_dt = 1.0 / fps.max(1.0);
    let safe_hz = 2.5_f32;
    let mut max_luma_step = (0.19 * safe_hz * safe_dt).clamp(0.008, 0.085);
    let mut max_red_step = (0.38 * safe_hz * safe_dt).clamp(0.015, 0.170);

    for _pass in 0..5 {
        let mut out = frames.to_vec();
        let mut attenuated_frames = 0usize;
        for i in 1..out.len() {
            let prev = out[i - 1];
            let mut curr = out[i];
            let mut changed = false;
            let dl = curr.mean_relative_luma - prev.mean_relative_luma;
            if dl.abs() > max_luma_step {
                curr.mean_relative_luma =
                    (prev.mean_relative_luma + dl.clamp(-max_luma_step, max_luma_step)).max(0.0);
                changed = true;
            }
            let dr = curr.mean_red_chroma_delta - prev.mean_red_chroma_delta;
            if dr.abs() > max_red_step {
                curr.mean_red_chroma_delta =
                    (prev.mean_red_chroma_delta + dr.clamp(-max_red_step, max_red_step)).max(0.0);
                changed = true;
            }
            if changed {
                out[i] = curr;
                attenuated_frames += 1;
            }
        }
        let (post_gen, post_red) = measure_peak_flashes_per_sec(&out, fps);
        if post_gen < HARDING_MAX_FLASHES_PER_SECOND && post_red < HARDING_MAX_FLASHES_PER_SECOND {
            return Ok((
                out,
                HardingSafetyReport {
                    fps,
                    frame_count: frames.len(),
                    general_flashes_peak_per_sec: post_gen,
                    red_flashes_peak_per_sec: post_red,
                    violations_detected: 1,
                    attenuated_frames,
                    passed: true,
                },
            ));
        }
        max_luma_step *= 0.5;
        max_red_step *= 0.5;
    }

    Err("OUT-05 Harding attenuation failed to bring opposing flash rate strictly < 3.0 Hz".into())
}
