#!/usr/bin/env python3
"""
Copyright (c) 2026 Timothy Charles Holborn
https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
Permissive Commons — protecting the moral and material interests of the author
(UDHR Art. 27(2) / ICESCR Art. 15(1)(c)).

WP-C: Camp & Bushland Spatial Audio Cues & Acoustic Ecology Generator.

Synthesizes clean, license-free procedural 22.05 kHz 16-bit mono WAV acoustic cues
using Python stdlib only (wave, struct, math, json, hashlib, random), soft-clipped
strictly within AcousticSPLCap (<= -6.0 dBFS) and bounded to <= 120 KiB per cue,
and emits audio-cues.json mapping species/vehicle slugs and SKL1 clip triggers.
"""

from __future__ import annotations

import hashlib
import json
import math
import random
import struct
import wave
from datetime import datetime, timezone
from pathlib import Path
from typing import Callable, List, Sequence

SAMPLE_RATE = 22050
CHANNELS = 1
SAMPLE_WIDTH = 2  # 16-bit signed PCM
MAX_BYTES = 120 * 1024  # 120 KiB hard ceiling
ACOUSTIC_SPL_CAP_DBFS = -6.0
NARRATOR_DUCK_DB = -12.0

OUT_DIR = Path(r"C:\github\webizen-website\production\world-expansion-neural\audio")
URL_PREFIX = "/production/world-expansion-neural/audio"


def dbfs_to_linear(db: float) -> float:
    return 10.0 ** (db / 20.0)


def linear_to_dbfs(amp: float) -> float:
    if amp <= 1e-12:
        return -120.0
    return 20.0 * math.log10(amp)


def smoothstep(edge0: float, edge1: float, x: float) -> float:
    if edge1 <= edge0:
        return 1.0 if x >= edge1 else 0.0
    t = max(0.0, min(1.0, (x - edge0) / (edge1 - edge0)))
    return t * t * (3.0 - 2.0 * t)


def apply_fade(samples: List[float], fade_in_s: float = 0.015, fade_out_s: float = 0.025) -> None:
    n = len(samples)
    fi = min(n, int(fade_in_s * SAMPLE_RATE))
    fo = min(n, int(fade_out_s * SAMPLE_RATE))
    for i in range(fi):
        samples[i] *= smoothstep(0.0, 1.0, i / max(1, fi))
    for i in range(fo):
        samples[n - 1 - i] *= smoothstep(0.0, 1.0, i / max(1, fo))


def one_pole_lowpass(samples: Sequence[float], cutoff_hz: float) -> List[float]:
    rc = 1.0 / (2.0 * math.pi * cutoff_hz)
    dt = 1.0 / SAMPLE_RATE
    alpha = dt / (rc + dt)
    out = [0.0] * len(samples)
    y = 0.0
    for i, x in enumerate(samples):
        y += alpha * (x - y)
        out[i] = y
    return out


def one_pole_highpass(samples: Sequence[float], cutoff_hz: float) -> List[float]:
    rc = 1.0 / (2.0 * math.pi * cutoff_hz)
    dt = 1.0 / SAMPLE_RATE
    alpha = rc / (rc + dt)
    out = [0.0] * len(samples)
    y = 0.0
    prev_x = 0.0
    for i, x in enumerate(samples):
        y = alpha * (y + x - prev_x)
        prev_x = x
        out[i] = y
    return out


def soft_clip_and_cap(samples: Sequence[float], target_peak_dbfs: float, drive: float = 1.35) -> List[int]:
    """Apply smooth tanh soft-clipping and scale strictly within target_peak_dbfs <= AcousticSPLCap."""
    if target_peak_dbfs > ACOUSTIC_SPL_CAP_DBFS:
        raise ValueError(f"target_peak_dbfs {target_peak_dbfs} exceeds AcousticSPLCap {ACOUSTIC_SPL_CAP_DBFS}")

    # Remove DC offset
    mean_val = sum(samples) / max(1, len(samples))
    centered = [s - mean_val for s in samples]

    peak = max((abs(s) for s in centered), default=0.0)
    if peak < 1e-12:
        return [0] * len(centered)

    # Normalize before soft-clipping so drive behaves consistently
    shaped = [math.tanh((s / peak) * drive) for s in centered]
    shaped_peak = max((abs(s) for s in shaped), default=1.0)

    # Leave 0.15 dB quantization safety margin below target_peak_dbfs
    target_linear = dbfs_to_linear(min(target_peak_dbfs, ACOUSTIC_SPL_CAP_DBFS - 0.15))
    scale = (target_linear * 32767.0) / shaped_peak

    pcm: List[int] = []
    max_int = int(math.floor(dbfs_to_linear(ACOUSTIC_SPL_CAP_DBFS) * 32767.0)) - 2
    for s in shaped:
        v = int(round(s * scale))
        if v > max_int:
            v = max_int
        elif v < -max_int:
            v = -max_int
        pcm.append(v)
    return pcm


def synth_magpie_carol() -> List[float]:
    """Flute-like Australian Magpie (Gymnorhina tibicen) harmonic warble (~2.35s)."""
    dur = 2.35
    n = int(dur * SAMPLE_RATE)
    out = [0.0] * n
    # Phrase segments: (start_s, dur_s, f_start, f_end, vib_hz, vib_depth, amp)
    phrases = [
        (0.06, 0.28, 860.0, 1340.0, 15.0, 0.035, 0.72),
        (0.32, 0.24, 1420.0, 1080.0, 18.0, 0.045, 0.85),
        (0.54, 0.34, 1040.0, 1720.0, 14.0, 0.040, 0.95),
        (0.86, 0.26, 1680.0, 1220.0, 20.0, 0.050, 0.88),
        (1.14, 0.30, 920.0, 1540.0, 16.0, 0.042, 0.92),
        (1.42, 0.32, 1560.0, 1890.0, 13.0, 0.038, 1.00),
        (1.72, 0.48, 1780.0, 960.0, 11.5, 0.032, 0.82),
    ]
    for st, pd, f0, f1, vhz, vdep, amp in phrases:
        i0 = int(st * SAMPLE_RATE)
        plen = int(pd * SAMPLE_RATE)
        phase = 0.0
        for k in range(plen):
            idx = i0 + k
            if idx >= n:
                break
            u = k / max(1, plen - 1)
            # Smooth liquid flute envelope
            env = math.sin(math.pi * u) ** 0.75
            # S-curve pitch glide + warble modulation
            s_curve = u * u * (3.0 - 2.0 * u)
            freq = f0 + (f1 - f0) * s_curve
            freq *= 1.0 + vdep * math.sin(2.0 * math.pi * vhz * (k / SAMPLE_RATE))
            phase += 2.0 * math.pi * freq / SAMPLE_RATE
            # Pure flute fundamental + soft 2nd & 3rd overtone
            sig = (
                1.00 * math.sin(phase)
                + 0.26 * math.sin(2.0 * phase + 0.3)
                + 0.08 * math.sin(3.0 * phase + 0.7)
            )
            out[idx] += sig * env * amp
    apply_fade(out, 0.02, 0.06)
    return out


def synth_kookaburra_chorus() -> List[float]:
    """Rhythmic rising/falling Laughing Kookaburra (Dacelo novaeguineae) chorus (~2.45s)."""
    dur = 2.45
    n = int(dur * SAMPLE_RATE)
    out = [0.0] * n
    rng = random.Random(4201)

    # Lead bird + staggered chorus partner
    voices = [
        (0.04, 1.00, 1.00),
        (0.28, 0.62, 1.13),
    ]
    # Syllable contour: (offset_s, syl_dur, f_lo, f_hi, gain)
    syllables = [
        (0.00, 0.11, 360.0, 460.0, 0.45),
        (0.13, 0.11, 390.0, 510.0, 0.55),
        (0.26, 0.11, 450.0, 620.0, 0.68),
        (0.39, 0.12, 560.0, 820.0, 0.80),
        (0.53, 0.12, 740.0, 1120.0, 0.94),
        (0.67, 0.12, 860.0, 1280.0, 1.00),
        (0.81, 0.12, 840.0, 1240.0, 0.98),
        (0.95, 0.12, 780.0, 1140.0, 0.92),
        (1.09, 0.13, 700.0, 1020.0, 0.85),
        (1.24, 0.13, 610.0, 880.0, 0.76),
        (1.39, 0.14, 520.0, 740.0, 0.66),
        (1.55, 0.16, 440.0, 610.0, 0.54),
        (1.74, 0.19, 360.0, 480.0, 0.42),
    ]
    for v_off, v_amp, pitch_mul in voices:
        for s_off, sd, flo, fhi, gain in syllables:
            i0 = int((v_off + s_off) * SAMPLE_RATE)
            slen = int(sd * SAMPLE_RATE)
            phase = 0.0
            for k in range(slen):
                idx = i0 + k
                if idx >= n:
                    break
                u = k / max(1, slen - 1)
                # Percussive "koo/kaa" vocal burst envelope
                env = (u ** 0.35) * ((1.0 - u) ** 1.15) * 2.3
                # Rising then falling pitch arch per laugh burst
                arch = math.sin(math.pi * u)
                freq = (flo + (fhi - flo) * arch) * pitch_mul
                phase += 2.0 * math.pi * freq / SAMPLE_RATE
                # Rich avian syrinx harmonics + slight breathy laugh noise
                tone = (
                    0.90 * math.sin(phase)
                    + 0.48 * math.sin(2.0 * phase)
                    + 0.22 * math.sin(3.0 * phase)
                    + 0.10 * math.sin(4.0 * phase)
                )
                breath = (rng.random() * 2.0 - 1.0) * 0.14
                out[idx] += (tone + breath) * env * gain * v_amp

    out = one_pole_lowpass(out, 3600.0)
    apply_fade(out, 0.015, 0.08)
    return out


def synth_fairywren_trill() -> List[float]:
    """Rapid high-pitched Superb Fairy-wren (Malurus cyaneus) reel trill (~1.55s)."""
    dur = 1.55
    n = int(dur * SAMPLE_RATE)
    out = [0.0] * n
    # ~32 rapid crystalline notes in a cascading reel
    t_cur = 0.04
    note_idx = 0
    while t_cur < dur - 0.10:
        progress = t_cur / dur
        ndur = 0.036 if progress < 0.75 else 0.048
        # Classic fairy-wren reel: brief high intro, rapid rippling middle, sparkling flourish
        base_f = 4700.0 - 950.0 * math.sin(progress * math.pi * 0.85) + 380.0 * math.sin(note_idx * 1.7)
        sweep = -780.0 if (note_idx % 2 == 0) else 620.0
        i0 = int(t_cur * SAMPLE_RATE)
        nlen = int(ndur * SAMPLE_RATE)
        phase = 0.0
        amp = (0.55 + 0.45 * math.sin(progress * math.pi)) * (0.85 if note_idx % 2 == 0 else 1.0)
        for k in range(nlen):
            idx = i0 + k
            if idx >= n:
                break
            u = k / max(1, nlen - 1)
            env = math.sin(math.pi * u) ** 0.8
            freq = max(2400.0, min(6800.0, base_f + sweep * u))
            phase += 2.0 * math.pi * freq / SAMPLE_RATE
            sig = math.sin(phase) + 0.16 * math.sin(2.0 * phase)
            out[idx] += sig * env * amp
        t_cur += ndur * 0.92
        note_idx += 1

    apply_fade(out, 0.015, 0.05)
    return out


def synth_currawong_call() -> List[float]:
    """Clear two-tone Pied Currawong (Strepera graculina) 'curra-wong' call (~1.95s)."""
    dur = 1.95
    n = int(dur * SAMPLE_RATE)
    out = [0.0] * n
    # Three-part ringing bell/flute contour: "cur" - "ra" - "woooong"
    segments = [
        (0.08, 0.22, 1180.0, 1460.0, 0.78, 10.0, 0.025),
        (0.32, 0.24, 1480.0, 1210.0, 0.84, 12.0, 0.030),
        (0.68, 1.05, 1620.0, 1090.0, 1.00, 6.5, 0.018),
    ]
    for st, sd, f0, f1, amp, vhz, vdep in segments:
        i0 = int(st * SAMPLE_RATE)
        slen = int(sd * SAMPLE_RATE)
        phase = 0.0
        for k in range(slen):
            idx = i0 + k
            if idx >= n:
                break
            u = k / max(1, slen - 1)
            # Clear bell-like attack, smooth ringing sustain and decay
            if u < 0.08:
                env = smoothstep(0.0, 0.08, u)
            else:
                env = ((1.0 - (u - 0.08) / 0.92) ** 0.85)
            # Hold high pitch briefly on "woooong", then glide down smoothly
            glide = smoothstep(0.18, 0.88, u)
            freq = f0 + (f1 - f0) * glide
            freq *= 1.0 + vdep * math.sin(2.0 * math.pi * vhz * (k / SAMPLE_RATE))
            phase += 2.0 * math.pi * freq / SAMPLE_RATE
            sig = (
                1.00 * math.sin(phase)
                + 0.22 * math.sin(2.0 * phase + 0.15)
                + 0.06 * math.sin(3.0 * phase)
            )
            out[idx] += sig * env * amp

    apply_fade(out, 0.02, 0.08)
    return out


def synth_cockatoo_screech() -> List[float]:
    """Soft-capped Sulphur-crested Cockatoo (Cacatua galerita) raspy call (~1.65s)."""
    dur = 1.65
    n = int(dur * SAMPLE_RATE)
    out = [0.0] * n
    rng = random.Random(4205)

    # Two characteristic raspy squawks, carefully band-limited and soft-capped
    squawks = [
        (0.08, 0.54, 960.0, 740.0, 78.0, 0.88),
        (0.78, 0.68, 1040.0, 690.0, 72.0, 1.00),
    ]
    for st, sd, f0, f1, rasp_hz, amp in squawks:
        i0 = int(st * SAMPLE_RATE)
        slen = int(sd * SAMPLE_RATE)
        phase = 0.0
        for k in range(slen):
            idx = i0 + k
            if idx >= n:
                break
            t = k / SAMPLE_RATE
            u = k / max(1, slen - 1)
            env = smoothstep(0.0, 0.07, u) * (1.0 - smoothstep(0.78, 1.0, u))
            freq = f0 + (f1 - f0) * (u ** 1.15)
            # Harsh vocal-tract rasp amplitude/FM modulation
            rasp = 0.68 + 0.32 * math.sin(2.0 * math.pi * rasp_hz * t)
            freq *= 1.0 + 0.06 * math.sin(2.0 * math.pi * (rasp_hz * 0.5) * t)
            phase += 2.0 * math.pi * freq / SAMPLE_RATE
            # Rich odd/even harmonic stack for cockatoo timbre
            harm = (
                0.70 * math.sin(phase)
                + 0.55 * math.sin(2.0 * phase + 0.4)
                + 0.38 * math.sin(3.0 * phase + 0.9)
                + 0.22 * math.sin(4.0 * phase + 1.3)
            )
            noise = (rng.random() * 2.0 - 1.0) * 0.25
            out[idx] += math.tanh((harm + noise) * 1.45) * rasp * env * amp

    # Band-shape to remove harsh upper fizz while keeping unmistakable raspy voice
    out = one_pole_highpass(out, 320.0)
    out = one_pole_lowpass(out, 3100.0)
    apply_fade(out, 0.02, 0.06)
    return out


def synth_raven_caw() -> List[float]:
    """Descending Australian Raven (Corvus coronoides) 'aaah-aaah-aaah' (~2.25s)."""
    dur = 2.25
    n = int(dur * SAMPLE_RATE)
    out = [0.0] * n
    rng = random.Random(4206)

    # Classic trio: two medium caws and a signature drawn-out descending third caw
    caws = [
        (0.08, 0.42, 540.0, 445.0, 0.84),
        (0.60, 0.44, 520.0, 415.0, 0.90),
        (1.16, 0.92, 505.0, 325.0, 1.00),
    ]
    for st, sd, f0, f1, amp in caws:
        i0 = int(st * SAMPLE_RATE)
        slen = int(sd * SAMPLE_RATE)
        phase = 0.0
        for k in range(slen):
            idx = i0 + k
            if idx >= n:
                break
            t = k / SAMPLE_RATE
            u = k / max(1, slen - 1)
            env = smoothstep(0.0, 0.09, u) * (1.0 - smoothstep(0.72, 1.0, u))
            freq = f0 + (f1 - f0) * (u ** 1.3)
            # Subtle throaty corvid rattle
            rattle = 0.85 + 0.15 * math.sin(2.0 * math.pi * 44.0 * t)
            phase += 2.0 * math.pi * freq / SAMPLE_RATE
            # Nasal formant emphasis around 2nd-4th harmonics
            sig = (
                0.55 * math.sin(phase)
                + 0.78 * math.sin(2.0 * phase + 0.2)
                + 0.56 * math.sin(3.0 * phase + 0.5)
                + 0.30 * math.sin(4.0 * phase + 0.8)
                + 0.14 * math.sin(5.0 * phase)
            )
            breath = (rng.random() * 2.0 - 1.0) * 0.10
            out[idx] += (sig + breath) * rattle * env * amp

    out = one_pole_highpass(out, 220.0)
    out = one_pole_lowpass(out, 2400.0)
    apply_fade(out, 0.02, 0.08)
    return out


def synth_buddy_greet() -> List[float]:
    """Friendly double woof + happy pant cue for Buddy (Border Collie) (~1.60s)."""
    dur = 1.60
    n = int(dur * SAMPLE_RATE)
    out = [0.0] * n
    rng = random.Random(4207)

    # Friendly double woof
    woofs = [
        (0.06, 0.19, 340.0, 210.0, 0.92),
        (0.34, 0.21, 365.0, 220.0, 1.00),
    ]
    for st, sd, f0, f1, amp in woofs:
        i0 = int(st * SAMPLE_RATE)
        slen = int(sd * SAMPLE_RATE)
        phase = 0.0
        for k in range(slen):
            idx = i0 + k
            if idx >= n:
                break
            u = k / max(1, slen - 1)
            # Rounded energetic bark envelope
            env = (u ** 0.35) * ((1.0 - u) ** 1.35) * 2.6
            # Pitch rises briefly on onset then drops warmly
            freq = f0 * (1.0 + 0.14 * math.sin(math.pi * min(1.0, u * 2.2))) + (f1 - f0) * (u ** 0.85)
            phase += 2.0 * math.pi * freq / SAMPLE_RATE
            chest = (
                0.85 * math.sin(phase)
                + 0.55 * math.sin(2.0 * phase + 0.2)
                + 0.36 * math.sin(3.0 * phase + 0.4)
                + 0.18 * math.sin(4.0 * phase)
            )
            chuff = (rng.random() * 2.0 - 1.0) * 0.18 * (1.0 - u)
            out[idx] += (chest + chuff) * env * amp

    # Soft happy panting bursts after the double woof
    pant_noise = [rng.random() * 2.0 - 1.0 for _ in range(n)]
    pant_band = one_pole_highpass(one_pole_lowpass(pant_noise, 1450.0), 420.0)
    for p_idx in range(4):
        st = 0.68 + p_idx * 0.21
        sd = 0.13
        i0 = int(st * SAMPLE_RATE)
        slen = int(sd * SAMPLE_RATE)
        for k in range(slen):
            idx = i0 + k
            if idx >= n:
                break
            u = k / max(1, slen - 1)
            env = math.sin(math.pi * u) ** 1.2
            out[idx] += pant_band[idx] * env * 0.42

    out = one_pole_lowpass(out, 2600.0)
    apply_fade(out, 0.012, 0.06)
    return out


def synth_era_car_idle() -> List[float]:
    """Warm low-RPM boxer/inline-4 idle seamless loop (2.00s @ 750 RPM = exact 50 firing cycles)."""
    dur = 2.00
    n = int(dur * SAMPLE_RATE)  # 44100 samples exact
    out = [0.0] * n
    rng = random.Random(4208)

    # 750 RPM = 12.5 rev/s (25.0 cycles in 2.0s); 4-stroke 4-cyl firing = 25.0 Hz (50.0 cycles in 2.0s)
    # Every sinusoidal component uses integer cycles over dur=2.0s for click-free seamless looping.
    f_rev = 12.5
    f_fire = 25.0

    # Periodic filtered air/intake murmur for organic warmth
    raw_noise = [rng.random() * 2.0 - 1.0 for _ in range(n)]
    # Wrap-blend noise across loop boundary
    filt_noise = one_pole_lowpass(raw_noise, 240.0)
    blend = int(0.05 * SAMPLE_RATE)
    for i in range(blend):
        w = i / blend
        filt_noise[i] = filt_noise[i] * w + filt_noise[n - blend + i] * (1.0 - w)

    for i in range(n):
        t = i / SAMPLE_RATE
        # Subtle boxer-style uneven exhaust lope (2.5 Hz = 5 cycles over 2s)
        lope = 1.0 + 0.08 * math.sin(2.0 * math.pi * 2.5 * t)
        sig = (
            0.34 * math.sin(2.0 * math.pi * f_rev * t + 0.1)       # 12.5 Hz half-order boxer rumble
            + 0.78 * math.sin(2.0 * math.pi * f_fire * t)          # 25.0 Hz primary firing order
            + 0.62 * math.sin(2.0 * math.pi * (2.0 * f_fire) * t + 0.4)  # 50.0 Hz warm exhaust body
            + 0.36 * math.sin(2.0 * math.pi * (3.0 * f_fire) * t + 0.9)  # 75.0 Hz manifold resonance
            + 0.22 * math.sin(2.0 * math.pi * (4.0 * f_fire) * t + 1.2)  # 100.0 Hz muffler harmonic
            + 0.11 * math.sin(2.0 * math.pi * (6.0 * f_fire) * t + 0.6)  # 150.0 Hz valvetrain warmth
            + 0.05 * math.sin(2.0 * math.pi * (9.0 * f_fire) * t)        # 225.0 Hz light mechanical purr
        )
        # Pulse-shape the intake murmur with the firing cadence
        cadence = 0.65 + 0.35 * math.sin(2.0 * math.pi * f_fire * t)
        out[i] = sig * lope + filt_noise[i] * cadence * 0.22

    return out


CUE_SPECS = [
    {
        "id": "magpie-carol",
        "filename": "magpie-carol.wav",
        "common_name": "Australian Magpie",
        "species_or_vehicle_slugs": ["gymnorhina-tibicen"],
        "skl1_clip_triggers": ["active", "play"],
        "activity_window": "diurnal",
        "attenuation_radius_m": 45.0,
        "ref_distance_m": 4.0,
        "loop": False,
        "target_peak_dbfs": -8.0,
        "drive": 1.20,
        "synth": synth_magpie_carol,
        "description": "Flute-like Australian Magpie harmonic warble for camp meadow foraging and family play.",
    },
    {
        "id": "kookaburra-chorus",
        "filename": "kookaburra-chorus.wav",
        "common_name": "Laughing Kookaburra",
        "species_or_vehicle_slugs": ["dacelo-novaeguineae"],
        "skl1_clip_triggers": ["active", "play"],
        "activity_window": "diurnal_crepuscular",
        "attenuation_radius_m": 75.0,
        "ref_distance_m": 6.0,
        "loop": False,
        "target_peak_dbfs": -7.5,
        "drive": 1.35,
        "synth": synth_kookaburra_chorus,
        "description": "Rhythmic rising and falling Laughing Kookaburra chorus from eucalypt perches at dawn and dusk.",
    },
    {
        "id": "fairywren-trill",
        "filename": "fairywren-trill.wav",
        "common_name": "Superb Fairy-wren",
        "species_or_vehicle_slugs": ["malurus-cyaneus"],
        "skl1_clip_triggers": ["active", "play"],
        "activity_window": "diurnal",
        "attenuation_radius_m": 18.0,
        "ref_distance_m": 2.5,
        "loop": False,
        "target_peak_dbfs": -9.5,
        "drive": 1.15,
        "synth": synth_fairywren_trill,
        "description": "Rapid high-pitched Superb Fairy-wren reel trill around Acacia wattle shrubs.",
    },
    {
        "id": "currawong-call",
        "filename": "currawong-call.wav",
        "common_name": "Pied Currawong",
        "species_or_vehicle_slugs": ["strepera-graculina"],
        "skl1_clip_triggers": ["active", "play", "flight"],
        "activity_window": "diurnal",
        "attenuation_radius_m": 55.0,
        "ref_distance_m": 5.0,
        "loop": False,
        "target_peak_dbfs": -8.0,
        "drive": 1.20,
        "synth": synth_currawong_call,
        "description": "Clear two-tone Pied Currawong 'curra-wong' ringing call across camp canopy.",
    },
    {
        "id": "cockatoo-screech",
        "filename": "cockatoo-screech.wav",
        "common_name": "Sulphur-crested Cockatoo",
        "species_or_vehicle_slugs": ["cacatua-galerita"],
        "skl1_clip_triggers": ["active", "play", "flight"],
        "activity_window": "diurnal",
        "attenuation_radius_m": 65.0,
        "ref_distance_m": 5.5,
        "loop": False,
        "target_peak_dbfs": -8.8,
        "drive": 1.50,
        "synth": synth_cockatoo_screech,
        "description": "Soft-capped Sulphur-crested Cockatoo raspy bushland call bounded strictly under AcousticSPLCap.",
    },
    {
        "id": "raven-caw",
        "filename": "raven-caw.wav",
        "common_name": "Australian Raven",
        "species_or_vehicle_slugs": ["corvus-coronoides"],
        "skl1_clip_triggers": ["active", "flight"],
        "activity_window": "diurnal",
        "attenuation_radius_m": 60.0,
        "ref_distance_m": 5.0,
        "loop": False,
        "target_peak_dbfs": -8.2,
        "drive": 1.30,
        "synth": synth_raven_caw,
        "description": "Descending Australian Raven 'aaah-aaah-aaah' call from open clearing and ridge perches.",
    },
    {
        "id": "buddy-greet",
        "filename": "buddy-greet.wav",
        "common_name": "Buddy (Border Collie)",
        "species_or_vehicle_slugs": ["canis-lupus-familiaris-border-collie"],
        "skl1_clip_triggers": ["play", "active", "walk"],
        "activity_window": "diurnal_crepuscular",
        "attenuation_radius_m": 22.0,
        "ref_distance_m": 3.0,
        "loop": False,
        "target_peak_dbfs": -8.0,
        "drive": 1.35,
        "synth": synth_buddy_greet,
        "description": "Friendly double woof and happy pant greeting cue for Buddy at the camp pad.",
    },
    {
        "id": "era-car-idle",
        "filename": "era-car-idle.wav",
        "common_name": "Personal Era Vehicles (Idle Loop)",
        "species_or_vehicle_slugs": [
            "peugeot-306-cabriolet-red",
            "subaru-liberty-wagon-1996-white",
            "volvo-xc70-2006-grey",
            "audi-a4-avant-2009-silver",
        ],
        "skl1_clip_triggers": ["idle", "drive"],
        "activity_window": "on_demand",
        "attenuation_radius_m": 28.0,
        "ref_distance_m": 3.5,
        "loop": True,
        "target_peak_dbfs": -11.5,
        "drive": 1.25,
        "synth": synth_era_car_idle,
        "description": "Warm low-RPM (750 RPM) seamless boxer/inline-4 engine idle loop for camp era vehicles.",
    },
]


def write_wav(path: Path, pcm: Sequence[int]) -> bytes:
    with wave.open(str(path), "wb") as wf:
        wf.setnchannels(CHANNELS)
        wf.setsampwidth(SAMPLE_WIDTH)
        wf.setframerate(SAMPLE_RATE)
        raw = struct.pack(f"<{len(pcm)}h", *pcm)
        wf.writeframes(raw)
    return path.read_bytes()


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    cue_records = []
    slug_index = {}

    for spec in CUE_SPECS:
        synth_fn: Callable[[], List[float]] = spec["synth"]
        raw_samples = synth_fn()
        pcm = soft_clip_and_cap(
            raw_samples,
            target_peak_dbfs=spec["target_peak_dbfs"],
            drive=spec["drive"],
        )

        wav_path = OUT_DIR / spec["filename"]
        wav_bytes = write_wav(wav_path, pcm)
        size_bytes = len(wav_bytes)
        if size_bytes > MAX_BYTES:
            raise RuntimeError(
                f"{spec['filename']} exceeds {MAX_BYTES} bytes ({size_bytes} bytes)"
            )

        peak_amp = max((abs(s) for s in pcm), default=0) / 32767.0
        rms_amp = math.sqrt(sum((s / 32767.0) ** 2 for s in pcm) / max(1, len(pcm)))
        peak_dbfs = round(linear_to_dbfs(peak_amp), 2)
        rms_dbfs = round(linear_to_dbfs(rms_amp), 2)
        if peak_dbfs > ACOUSTIC_SPL_CAP_DBFS:
            raise RuntimeError(
                f"{spec['filename']} peak_dbfs {peak_dbfs} exceeds AcousticSPLCap {ACOUSTIC_SPL_CAP_DBFS}"
            )

        sha256_hex = hashlib.sha256(wav_bytes).hexdigest()
        duration_s = round(len(pcm) / SAMPLE_RATE, 3)
        url = f"{URL_PREFIX}/{spec['filename']}"

        record = {
            "id": spec["id"],
            "filename": spec["filename"],
            "url": url,
            "sha256": sha256_hex,
            "bytes": size_bytes,
            "duration_s": duration_s,
            "sample_rate_hz": SAMPLE_RATE,
            "channels": CHANNELS,
            "bit_depth": SAMPLE_WIDTH * 8,
            "loop": spec["loop"],
            "peak_dbfs": peak_dbfs,
            "rms_dbfs": rms_dbfs,
            "acoustic_spl_cap_dbfs": ACOUSTIC_SPL_CAP_DBFS,
            "narrator_duck_db": NARRATOR_DUCK_DB,
            "attenuation_radius_m": spec["attenuation_radius_m"],
            "ref_distance_m": spec["ref_distance_m"],
            "rolloff_model": "inverse_distance",
            "common_name": spec["common_name"],
            "species_or_vehicle_slugs": spec["species_or_vehicle_slugs"],
            "skl1_clip_triggers": spec["skl1_clip_triggers"],
            "activity_window": spec["activity_window"],
            "description": spec["description"],
        }
        cue_records.append(record)

        for slug in spec["species_or_vehicle_slugs"]:
            slug_index[slug] = {
                "cue_id": spec["id"],
                "url": url,
                "sha256": sha256_hex,
                "duration_s": duration_s,
                "attenuation_radius_m": spec["attenuation_radius_m"],
                "ref_distance_m": spec["ref_distance_m"],
                "peak_dbfs": peak_dbfs,
                "narrator_duck_db": NARRATOR_DUCK_DB,
                "loop": spec["loop"],
                "skl1_clip_triggers": spec["skl1_clip_triggers"],
                "skl1_triggers": {clip: spec["id"] for clip in spec["skl1_clip_triggers"]},
            }

    manifest = {
        "schema": "webizen.world-expansion-audio-cues/v1",
        "generated_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "copyright": "Copyright (c) 2026 Timothy Charles Holborn",
        "license": "CC-BY-NC-ND-4.0",
        "license_note": (
            "Attribution-NonCommercial-NoDerivatives 4.0 International "
            "(Permissive Commons — UDHR Art. 27(2) / ICESCR Art. 15(1)(c))"
        ),
        "acoustic_policy": {
            "acoustic_spl_cap_dbfs": ACOUSTIC_SPL_CAP_DBFS,
            "narrator_duck_db": NARRATOR_DUCK_DB,
            "sample_rate_hz": SAMPLE_RATE,
            "channels": CHANNELS,
            "bit_depth": SAMPLE_WIDTH * 8,
            "format": "audio/wav",
            "max_cue_bytes": MAX_BYTES,
            "synthesis_provenance": "procedural-python-stdlib-license-free",
        },
        "cue_count": len(cue_records),
        "cues": cue_records,
        "slug_index": slug_index,
    }

    manifest_path = OUT_DIR / "audio-cues.json"
    manifest_text = json.dumps(manifest, indent=2, ensure_ascii=False) + "\n"
    manifest_path.write_text(manifest_text, encoding="utf-8")

    print(f"Generated {len(cue_records)} WAV cues and {manifest_path}:")
    for rec in cue_records:
        print(
            f"  {rec['filename']:22s} | {rec['bytes']:6d} B ({rec['bytes']/1024:5.1f} KiB) "
            f"| {rec['duration_s']:5.3f}s | peak {rec['peak_dbfs']:6.2f} dBFS "
            f"| rms {rec['rms_dbfs']:6.2f} dBFS | r={rec['attenuation_radius_m']}m"
        )
    print(f"  {'audio-cues.json':22s} | {len(manifest_text.encode('utf-8')):6d} B")


if __name__ == "__main__":
    main()
