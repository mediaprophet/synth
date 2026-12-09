#!/usr/bin/env python3
"""TW-10: seven biome terrains and seven matched water bodies, one directory each.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

Pure eco-intent assets. The generator script stays under scripts/world-expansion.
Produce and preview staging is create-only under target-prod/runs, then installed
into C:\\github\\eco-intent\\<slug>\\. No scripts are written inside eco-intent.
Does not commit.
"""
from __future__ import annotations

import argparse
import json
import math
import shutil
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import hmc_v2_scaffold as scaffold  # noqa: E402
import gen_tw07_melbourne as contact_kit  # noqa: E402

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
ECO = Path(r"C:\github\eco-intent")
PACKET = "TW-10"
SIDE = 17
VIS = 9
SKIRT_M = 1.5


def n(value: float) -> str:
    text = f"{float(value):.4f}"
    if text == "-0.0000":
        return "0.0000"
    return text


def vibe_vec(values) -> str:
    return "[" + ",".join(n(v) for v in values) + "]"


def _clamp(value: float, lo: float, hi: float) -> float:
    return max(lo, min(hi, value))


def raw_height(relief: str, x: float, z: float) -> float:
    """Authored metres of relief. x and z are normalized to [-1, 1]. Not a survey DEM."""
    if relief == "canberra":
        basin = 3.6 * math.exp(-((x * 1.15) ** 2 + (z * 0.62) ** 2) * 3.1)
        roll = 1.35 * math.sin(x * 2.5) + 0.95 * math.cos(z * 2.2 + x)
        return roll - basin + 4.2
    if relief == "snowy":
        ridge = abs(math.sin(x * 3.3 + 0.2)) ** 0.62
        cross = abs(math.sin(z * 2.7 + x * 0.8)) ** 0.75
        return 11.5 * ridge + 7.4 * cross + 0.55 * math.sin(x * 9.0 + z * 4.0)
    if relief == "daintree":
        return (
            8.2 * abs(math.sin(x * 2.15 + 0.35)) ** 1.05
            + 5.6 * abs(math.cos(z * 2.8)) ** 1.15
            + 1.1 * math.sin(x * 7.0 + z * 5.0)
        )
    if relief == "wallum":
        return (
            2.4 * math.sin(x * 3.4) ** 2
            + 1.8 * math.sin(z * 2.3 + 0.6) ** 2
            + 0.45 * math.sin(x * 8.0 + z * 2.0)
            + 0.6
        )
    if relief == "caldera":
        radius = math.hypot(x * 0.95, z * 0.9)
        rim = 9.4 * math.exp(-((radius - 0.58) ** 2) / 0.018)
        floor = 0.35 * math.sin(x * 5.0) * math.cos(z * 4.0)
        return rim + floor + 0.45
    if relief == "sandstone":
        terrace = math.floor((x + 1.0) * 3.2) * 1.85
        bite = -5.2 * max(0.0, z - 0.15)
        return terrace + bite + 0.25 * math.sin(z * 7.0) + 1.6
    if relief == "nullarbor":
        if x < -0.05:
            return 7.8 + 0.12 * math.sin(z * 3.0)
        if x < 0.22:
            blend = (x + 0.05) / 0.27
            return 7.8 * (1.0 - blend) + 0.35 * blend
        return 0.55 + 2.6 * math.sin((x - 0.22) * 3.4) ** 2 + 0.7 * math.sin(z * 4.5)
    if relief == "lake_bed":
        bowl = 2.8 * (x * x * 0.85 + z * z * 0.35)
        return bowl + 0.15 * math.sin(x * 6.0) + 0.5
    if relief == "alpine_bed":
        center = 0.42 * math.sin(z * 3.1)
        lateral = abs(x - center)
        channel = 0.25 + (4.8 * min(1.0, (lateral / 0.34) ** 1.35))
        return channel + 0.35 * abs(math.sin(x * 8.0 + z * 3.0))
    if relief == "lagoon_bed":
        channel = 0.35 + 1.6 * math.exp(-((x * 1.4) ** 2) / 0.08)
        reef = 1.15 * max(0.0, abs(x) - 0.62)
        return 0.45 + channel * 0.15 + reef + 0.2 * math.sin(z * 5.0 + x)
    if relief == "estuary_bed":
        center = 0.55 * math.sin(z * 2.4)
        lateral = abs(x - center)
        flat = 1.7 + 0.25 * math.sin(x * 4.0)
        thalweg = 0.28
        return thalweg + (flat - thalweg) * min(1.0, (lateral / 0.48) ** 1.2)
    if relief == "wilsons_bed":
        center = 0.62 * math.sin(z * 2.8 + 0.4)
        lateral = abs(x - center)
        return 0.3 + 3.6 * min(1.0, (lateral / 0.30) ** 1.25) + 0.2 * math.sin(z * 6.0)
    if relief == "harbour_bed":
        return 1.1 + 2.4 * (z + 1.0) * 0.5 + 0.2 * math.sin(x * 3.0)
    if relief == "surf_bed":
        shoal = 0.4 + 3.8 * max(0.0, -z) ** 1.15
        return shoal + 0.15 * math.sin(x * 6.0)
    raise KeyError(relief)


def height_grid(relief: str) -> list[float]:
    samples = []
    for iz in range(SIDE):
        z = -1.0 + 2.0 * iz / (SIDE - 1)
        for ix in range(SIDE):
            x = -1.0 + 2.0 * ix / (SIDE - 1)
            samples.append(raw_height(relief, x, z))
    lowest = min(samples)
    lifted = [value - lowest + 0.2 for value in samples]
    for iz in range(SIDE):
        for ix in range(SIDE):
            if ix in (0, SIDE - 1) or iz in (0, SIDE - 1):
                index = iz * SIDE + ix
                if lifted[index] < SKIRT_M:
                    lifted[index] = SKIRT_M
    return lifted


def grid_at(samples: list[float], ix: int, iz: int) -> float:
    return samples[iz * SIDE + ix]


def strokes_for(samples: list[float]) -> list[dict]:
    ranked = sorted(range(len(samples)), key=lambda index: samples[index])
    low = ranked[0]
    high = ranked[-1]
    mid = ranked[len(ranked) // 2]

    def cell(index: int) -> tuple[float, float, float]:
        iz, ix = divmod(index, SIDE)
        return float(ix), float(iz), samples[index]

    hx, hy, hv = cell(high)
    lx, ly, lv = cell(low)
    mx, my, _mv = cell(mid)
    mean = sum(samples) / len(samples)
    return [
        {"op": "raise", "x": hx, "y": hy, "radius": 5.0, "strength": max(0.4, hv - mean), "falloff": "gaussian"},
        {"op": "lower", "x": lx, "y": ly, "radius": 4.0, "strength": max(0.3, mean - lv), "falloff": "smoothstep"},
        {"op": "smooth", "x": mx, "y": my, "radius": 6.0, "strength": 0.35, "falloff": "gaussian"},
    ]


def _xz(half: float, ix: int, iz: int, span: int) -> tuple[float, float]:
    x = -half + (2.0 * half) * ix / (span - 1)
    z = -half + (2.0 * half) * iz / (span - 1)
    return x, z


def _sample_vis(samples: list[float], ix: int, iz: int) -> float:
    gx = int(round(ix * (SIDE - 1) / (VIS - 1)))
    gz = int(round(iz * (SIDE - 1) / (VIS - 1)))
    return grid_at(samples, gx, gz)


def solid_rings(samples: list[float], half: float) -> list[list[list[float]]]:
    """Closed cross-sections. Perimeter walls are the clipmap skirts (>= 1.5 m). Base is y=0."""
    rings = []
    for iz in range(VIS):
        _x0, z = _xz(half, 0, iz, VIS)
        top = []
        for ix in range(VIS):
            x, _z = _xz(half, ix, iz, VIS)
            top.append([x, _sample_vis(samples, ix, iz), z])
        bottom = [[point[0], 0.0, z] for point in reversed(top)]
        rings.append(top + bottom)
    return rings


def _wave(relief: str, x_norm: float, z_norm: float) -> float:
    if relief == "lake_bed":
        return 0.05 * math.sin(x_norm * 5.0 + z_norm * 3.0) + 0.03 * math.sin(z_norm * 9.0)
    if relief == "alpine_bed":
        return 0.16 * math.sin(z_norm * 16.0 + x_norm * 2.0) + 0.07 * math.sin(z_norm * 31.0)
    if relief == "lagoon_bed":
        return 0.08 * math.sin(x_norm * 4.0 + z_norm * 6.0) + 0.04 * math.cos(z_norm * 10.0)
    if relief == "estuary_bed":
        return 0.07 * math.sin(z_norm * 7.0 + x_norm) + 0.03 * math.sin(x_norm * 12.0)
    if relief == "wilsons_bed":
        return 0.1 * math.sin(z_norm * 11.0) + 0.04 * math.sin(x_norm * 6.0 + z_norm * 4.0)
    if relief == "harbour_bed":
        theta = z_norm * 4.2 + x_norm * 1.4
        return 0.72 * math.sin(theta) + 0.22 * math.sin(theta * 2.0 + 0.6)
    if relief == "surf_bed":
        theta = z_norm * 9.5 + x_norm * 0.8
        primary = math.sin(theta)
        shaped = primary if primary > 0.0 else primary * 0.28
        shoal = 1.0 + 0.85 * max(0.0, -z_norm)
        return 0.95 * shaped * shoal
    return 0.05 * math.sin(z_norm * 6.0)


def _waterline(relief: str, bed: list[float]) -> float:
    lowest = min(bed)
    if relief == "lake_bed":
        return lowest + 1.15
    if relief == "alpine_bed":
        return lowest + 0.95
    if relief == "lagoon_bed":
        return lowest + 0.85
    if relief == "estuary_bed":
        return lowest + 0.7
    if relief == "wilsons_bed":
        return lowest + 0.8
    if relief == "harbour_bed":
        return max(bed) + 0.35
    if relief == "surf_bed":
        return max(bed) + 0.45
    return lowest + 1.0


def water_rings(relief: str, bed: list[float], half: float) -> list[list[list[float]]]:
    line = _waterline(relief, bed)
    rings = []
    for iz in range(VIS):
        _x, z = _xz(half, 0, iz, VIS)
        z_norm = -1.0 + 2.0 * iz / (VIS - 1)
        columns = []
        for ix in range(VIS):
            x, _z = _xz(half, ix, iz, VIS)
            x_norm = -1.0 + 2.0 * ix / (VIS - 1)
            bed_y = _sample_vis(bed, ix, iz)
            columns.append((x, x_norm, bed_y))
        if relief in {"harbour_bed", "surf_bed", "lagoon_bed"}:
            wet = columns
        else:
            wet = [column for column in columns if column[2] <= line + 0.05]
            if len(wet) < 3:
                center = min(columns, key=lambda column: column[2])
                wet = [column for column in columns if abs(column[0] - center[0]) <= half * 0.18]
        if len(wet) < 2:
            wet = columns[:2]
        top = []
        for x, x_norm, bed_y in wet:
            if relief in {"harbour_bed", "surf_bed"}:
                crest = max(line, bed_y + 0.35) + _wave(relief, x_norm, z_norm)
            else:
                crest = max(line, bed_y + 0.18) + _wave(relief, x_norm, z_norm)
            top.append([x, crest, z])
        bottom = [[point[0], max(0.05, point[1] - 0.22), z] for point in reversed(top)]
        rings.append(top + bottom)
    return _equalize_rings(rings)


def _equalize_rings(rings: list[list[list[float]]]) -> list[list[list[float]]]:
    count = max(18, max(len(ring) for ring in rings))
    equal = []
    for ring in rings:
        if len(ring) == count:
            equal.append(ring)
            continue
        stretched = []
        last = len(ring) - 1
        for index in range(count):
            position = last * index / (count - 1)
            left = int(math.floor(position))
            right = min(last, left + 1)
            mix = position - left
            a = ring[left]
            b = ring[right]
            stretched.append(
                [
                    a[0] + (b[0] - a[0]) * mix,
                    a[1] + (b[1] - a[1]) * mix,
                    a[2] + (b[2] - a[2]) * mix,
                ]
            )
        equal.append(stretched)
    return equal


def rock_rings(cx: float, cz: float, radius: float, height: float, base_y: float) -> list[list[list[float]]]:
    rings = []
    profile = (
        (base_y, radius * 0.55),
        (base_y + height * 0.22, radius * 0.92),
        (base_y + height * 0.55, radius),
        (base_y + height * 0.82, radius * 0.58),
        (base_y + height, radius * 0.16),
    )
    for y_value, radial in profile:
        ring = []
        for step in range(20):
            angle = 2.0 * math.pi * step / 20.0
            wave = 1.0 + 0.06 * math.cos(6.0 * angle)
            ring.append([cx + radial * wave * math.cos(angle), y_value, cz + radial * wave * math.sin(angle)])
        rings.append(ring)
    return rings


DRAPE_RGB = {
    "canberra": ((0.72, 0.44, 0.18), (0.18, 0.40, 0.62)),
    "lake_bed": ((0.93, 0.95, 0.92), (0.76, 0.62, 0.32)),
    "snowy": ((0.55, 0.28, 0.14), (0.16, 0.40, 0.24)),
    "alpine_bed": ((0.93, 0.95, 0.96), (0.58, 0.30, 0.16)),
    "daintree": ((0.62, 0.34, 0.16), (0.12, 0.48, 0.46)),
    "lagoon_bed": ((0.94, 0.96, 0.93), (0.90, 0.78, 0.48)),
    "wallum": ((0.28, 0.42, 0.20), (0.16, 0.42, 0.58)),
    "estuary_bed": ((0.90, 0.92, 0.86), (0.14, 0.46, 0.40)),
    "caldera": ((0.22, 0.24, 0.26), (0.78, 0.48, 0.18)),
    "wilsons_bed": ((0.92, 0.94, 0.90), (0.16, 0.46, 0.58)),
    "sandstone": ((0.28, 0.40, 0.22), (0.20, 0.34, 0.58)),
    "harbour_bed": ((0.92, 0.94, 0.96), (0.74, 0.52, 0.30)),
    "nullarbor": ((0.46, 0.28, 0.16), (0.20, 0.36, 0.26)),
    "surf_bed": ((0.94, 0.96, 0.95), (0.82, 0.74, 0.58)),
}


def drape_rings(samples: list[float], half: float, iz0: int, iz1: int, lift: float) -> list[list[list[float]]]:
    """Thin 18-point sheet sitting on the regolith so a second hue reads on the crown."""
    iz0 = max(0, iz0)
    iz1 = min(VIS - 1, max(iz0 + 1, iz1))
    rings = []
    for iz in range(iz0, iz1 + 1):
        _x, z = _xz(half, 0, iz, VIS)
        span = []
        for ix in range(VIS):
            x, _z = _xz(half, ix, iz, VIS)
            span.append([x, _sample_vis(samples, ix, iz) + lift, z])
        under = [[point[0], max(0.02, point[1] - 0.04), point[2]] for point in reversed(span)]
        rings.append(span + under)
    return rings


def drape_x_rings(samples: list[float], half: float, ix0: int, ix1: int, lift: float) -> list[list[list[float]]]:
    """Full-length crown stripe so a front camera looking along Z still sees the hue."""
    ix0 = max(0, ix0)
    ix1 = min(VIS - 1, max(ix0 + 1, ix1))
    rings = []
    for iz in range(VIS):
        _x, z = _xz(half, 0, iz, VIS)
        span = []
        for step in range(9):
            ix_f = ix0 + (ix1 - ix0) * step / 8.0
            ix_a = int(math.floor(ix_f))
            ix_b = min(VIS - 1, ix_a + 1)
            mix = ix_f - ix_a
            xa, _za = _xz(half, ix_a, iz, VIS)
            xb, _zb = _xz(half, ix_b, iz, VIS)
            height = _sample_vis(samples, ix_a, iz) * (1.0 - mix) + _sample_vis(samples, ix_b, iz) * mix
            span.append([xa + (xb - xa) * mix, height + lift, z])
        under = [[point[0], max(0.02, point[1] - 0.05), point[2]] for point in reversed(span)]
        rings.append(span + under)
    return rings


def skirt_rings(samples: list[float], half: float, fraction: float, outset: float = 0.35) -> list[list[list[float]]]:
    """Lower wall band, outset so a side camera sees a second hue on the cut face."""
    rings = []
    for iz in range(VIS):
        _x, z = _xz(half, 0, iz, VIS)
        z_scale = (half + outset) / half
        span = []
        for ix in range(VIS):
            x, _z = _xz(half, ix, iz, VIS)
            span.append([x * z_scale, max(0.02, _sample_vis(samples, ix, iz) * fraction), z * z_scale])
        under = [[point[0], 0.0, point[2]] for point in reversed(span)]
        rings.append(span + under)
    return rings


def lifted_strip(rings: list[list[list[float]]], start: int, stop: int, lift: float, x_scale: float) -> list[list[list[float]]]:
    chosen = rings[start:stop]
    lifted = []
    for ring in chosen:
        lifted.append([[point[0] * x_scale, point[1] + lift, point[2]] for point in ring])
    return lifted


def _bed_height_world(samples: list[float], half: float, x: float, z: float) -> float:
    u = _clamp((x + half) / (2.0 * half), 0.0, 1.0)
    v = _clamp((z + half) / (2.0 * half), 0.0, 1.0)
    gx = int(round(u * (SIDE - 1)))
    gz = int(round(v * (SIDE - 1)))
    return grid_at(samples, gx, gz)


def build_parts(model: dict) -> list[dict]:
    half = float(model["half_m"])
    bed = height_grid(model["relief"])
    model["samples"] = bed
    model["strokes"] = strokes_for(bed)
    tint = model["tint"]
    parts = [
        {
            "key": "channel_or_regolith",
            "parent": None,
            "rings": solid_rings(bed, half),
            "rgb": tint,
            "rough": model["rough"],
            "metal": model["metal"],
            "semantic": "RegolithSurface" if model["kind"] == "terrain" else "ChannelBed",
        }
    ]
    strata_rgb, seep_rgb = DRAPE_RGB[model["relief"]]
    if model["kind"] == "water":
        sheet = water_rings(model["relief"], bed, half)
        parts.append(
            {
                "key": "water_sheet",
                "parent": "channel_or_regolith",
                "rings": sheet,
                "rgb": model["water_rgb"],
                "rough": model["water_rough"],
                "metal": 0.04,
                "semantic": "WaterSurface",
            }
        )
        parts.append(
            {
                "key": "foam_crest",
                "parent": "water_sheet",
                "rings": lifted_strip(sheet, 0, 3, -0.028, 1.0),
                "rgb": (0.10, 0.62, 0.28),
                "rough": 0.22,
                "metal": 0.02,
                "semantic": "FoamCrest",
            }
        )
        parts.append(
            {
                "key": "shoal_bank",
                "parent": "water_sheet",
                "rings": lifted_strip(sheet, max(0, len(sheet) - 3), len(sheet), 0.08, 0.72),
                "rgb": (0.78, 0.18, 0.14),
                "rough": 0.62,
                "metal": 0.02,
                "semantic": "ShoalBank",
            }
        )
        parts.append(
            {
                "key": "centre_band",
                "parent": "water_sheet",
                "rings": lifted_strip(sheet, 3, 6, 0.1, 0.88),
                "rgb": (0.93, 0.74, 0.08),
                "rough": 0.4,
                "metal": 0.04,
                "semantic": "CentreBand",
            }
        )
        parts.append(
            {
                "key": "basal_strata",
                "parent": "channel_or_regolith",
                "rings": skirt_rings(bed, half, 0.38, 0.85),
                "rgb": (0.75, 0.16, 0.12),
                "rough": 0.8,
                "metal": 0.02,
                "semantic": "BasalStrata",
            }
        )
        parts.append(
            {
                "key": "mid_strata",
                "parent": "channel_or_regolith",
                "rings": skirt_rings(bed, half, 0.68, 0.28),
                "rgb": (0.10, 0.55, 0.22),
                "rough": 0.78,
                "metal": 0.02,
                "semantic": "MidStrata",
            }
        )
    else:
        parts.append(
            {
                "key": "strata_drape",
                "parent": "channel_or_regolith",
                "rings": drape_x_rings(bed, half, 0, 2, 0.07),
                "rgb": (0.08, 0.55, 0.20),
                "rough": 0.84,
                "metal": 0.02,
                "semantic": "GeologicalStrata",
            }
        )
        parts.append(
            {
                "key": "seep_drape",
                "parent": "channel_or_regolith",
                "rings": drape_x_rings(bed, half, VIS - 3, VIS - 1, 0.07),
                "rgb": (0.10, 0.32, 0.74),
                "rough": 0.7,
                "metal": 0.02,
                "semantic": "MoistureSeep",
            }
        )
        parts.append(
            {
                "key": "basal_strata",
                "parent": "channel_or_regolith",
                "rings": skirt_rings(bed, half, 0.42),
                "rgb": (0.72, 0.16, 0.12),
                "rough": 0.8,
                "metal": 0.02,
                "semantic": "BasalStrata",
            }
        )
    for rock in model.get("rocks", []):
        base = _bed_height_world(bed, half, rock["x"], rock["z"]) - 0.032
        parts.append(
            {
                "key": rock["key"],
                "parent": "channel_or_regolith",
                "rings": rock_rings(rock["x"], rock["z"], rock["r"], rock["h"], base),
                "rgb": rock["rgb"],
                "rough": 0.78,
                "metal": 0.02,
                "semantic": "GeologicalOutcrop",
                # 16 mm above the sunk sole: inside the outcrop and 16 mm under the bed.
                "contact": (rock["x"], base + 0.016, rock["z"]),
            }
        )
    return parts


def part_aabb(parts: list[dict]) -> tuple[list[float], list[float]]:
    xs: list[float] = []
    ys: list[float] = []
    zs: list[float] = []
    for part in parts:
        for ring in part["rings"]:
            for point in ring:
                xs.append(point[0])
                ys.append(point[1])
                zs.append(point[2])
    return [min(xs), min(ys), min(zs)], [max(xs), max(ys), max(zs)]


def _rock(key: str, x: float, z: float, radius: float, height: float, rgb: tuple[float, float, float]) -> dict:
    return {"key": key, "x": x, "z": z, "r": radius, "h": height, "rgb": rgb}


GRANITE = (0.55, 0.56, 0.58)
REEF = (0.86, 0.82, 0.70)
BASALT = (0.32, 0.30, 0.28)


def biome_models() -> list[dict]:
    """Public biome excerpts. Coordinates are coarse landscape centroids, not addresses."""
    terrain_triggers = ["trigger_root_strata_anchor", "trigger_biome_weather_shift"]
    water_triggers = ["trigger_tidal_or_flow_swell", "trigger_watercraft_or_wade_entry"]
    terrain_clips = ["regolith_rest", "seasonal_moisture_pulse", "snowline_or_weather_shift", "biome_weather_front"]
    water_clips = ["still_pool", "gerstner_swell_cycle", "swe_flow_pulse", "wade_or_watercraft_entry"]
    terrain_joints = [
        ("datum", None, 0.02, 8.0, 400000.0),
        ("regolith_horizon", 0, 0.08, 2.4, 80000.0),
        ("bedrock_horizon", 0, 0.04, 6.0, 220000.0),
        ("moisture_or_snowline", 1, 0.15, 3.0, 12000.0),
        ("riparian_cell", 1, 0.1, 4.0, 18000.0),
        ("clipmap_skirt", 0, 0.05, SKIRT_M, 9000.0),
    ]
    water_joints = [
        ("still_water_datum", None, 0.04, 6.0, 180000.0),
        ("swell_phase_a", 0, 0.35, 4.0, 8000.0),
        ("swell_phase_b", 0, 0.35, 3.2, 7000.0),
        ("crest_foam", 1, 0.5, 1.2, 1500.0),
        ("bathymetry_bed", 0, 0.06, 2.5, 90000.0),
        ("wade_entry", 0, 0.2, 1.6, 2000.0),
    ]
    specs = [
        dict(
            slug="canberra-basin-terrain",
            title="Canberra Basin Temperate Woodland Terrain",
            kind="terrain",
            relief="canberra",
            biome_id="canberra-basin-temperate-woodland",
            lat=-35.29,
            lon=149.13,
            elev=560.0,
            half_m=16.0,
            tint=(0.43, 0.46, 0.27),
            rough=0.86,
            metal=0.01,
            seed=41010,
            hz=(90.0, 160.0),
            mass=650000.0,
            blurb="Rolling tablelands woodland floor with a broad shallow basin. Regolith and rock only; flora stay in their own taxon directories and dock through GTOP planting cells.",
        ),
        dict(
            slug="lake-burley-griffin-water",
            title="Lake Burley Griffin Water",
            kind="water",
            relief="lake_bed",
            biome_id="canberra-basin-temperate-woodland",
            lat=-35.29,
            lon=149.13,
            elev=556.0,
            half_m=18.0,
            tint=(0.34, 0.36, 0.30),
            rough=0.84,
            metal=0.02,
            water_rgb=(0.16, 0.40, 0.52),
            water_rough=0.08,
            seed=41011,
            hz=(120.0, 210.0),
            mass=420000.0,
            blurb="Elongated public lake basin with a low Gerstner ripple sheet over a shallow bowl. Coarse public-lake centroid only.",
        ),
        dict(
            slug="snowy-high-country-terrain",
            title="Snowy High Country Alpine Terrain",
            kind="terrain",
            relief="snowy",
            biome_id="snowy-high-country-alpine",
            lat=-36.45,
            lon=148.26,
            elev=1600.0,
            half_m=16.0,
            tint=(0.74, 0.76, 0.78),
            rough=0.72,
            metal=0.02,
            seed=41012,
            hz=(70.0, 140.0),
            mass=900000.0,
            rocks=[
                _rock("tor_a", -4.0, 2.5, 1.6, 3.4, GRANITE),
                _rock("tor_b", 5.5, -3.0, 1.3, 2.6, GRANITE),
            ],
            blurb="Ridged alpine granite and seasonal snowline. Tors are rock, not vegetation. Root IK reads the six-layer strata column.",
        ),
        dict(
            slug="alpine-boulder-river",
            title="Alpine Boulder River",
            kind="water",
            relief="alpine_bed",
            biome_id="snowy-high-country-alpine",
            lat=-36.40,
            lon=148.30,
            elev=1200.0,
            half_m=14.0,
            tint=(0.42, 0.44, 0.43),
            rough=0.8,
            metal=0.02,
            water_rgb=(0.28, 0.62, 0.66),
            water_rough=0.24,
            seed=41013,
            hz=(240.0, 520.0),
            mass=280000.0,
            rocks=[
                _rock("boulder_a", -3.2, -2.0, 0.9, 1.1, GRANITE),
                _rock("boulder_b", 2.6, 1.4, 1.15, 1.35, GRANITE),
                _rock("boulder_c", 0.4, 4.2, 0.7, 0.85, (0.62, 0.60, 0.58)),
            ],
            blurb="Narrow boulder channel with short standing waves. Banks and boulders are channel substrate, not a second terrain model and not organisms.",
        ),
        dict(
            slug="fnq-daintree-coral-terrain",
            title="Daintree and Coral Coast Terrain",
            kind="terrain",
            relief="daintree",
            biome_id="fnq-daintree-wet-tropics",
            lat=-16.17,
            lon=145.42,
            elev=40.0,
            half_m=16.0,
            tint=(0.28, 0.33, 0.20),
            rough=0.88,
            metal=0.01,
            seed=41014,
            hz=(100.0, 180.0),
            mass=700000.0,
            blurb="Dissected wet-tropics ridges and a darker forest-soil mantle. No baked trees. Planting cells are sockets only.",
        ),
        dict(
            slug="coral-sea-lagoon-estuary",
            title="Coral Sea Lagoon Estuary",
            kind="water",
            relief="lagoon_bed",
            biome_id="fnq-daintree-wet-tropics",
            lat=-16.50,
            lon=145.47,
            elev=0.0,
            half_m=18.0,
            tint=(0.72, 0.68, 0.52),
            rough=0.7,
            metal=0.02,
            water_rgb=(0.05, 0.70, 0.68),
            water_rough=0.06,
            seed=41015,
            hz=(150.0, 320.0),
            mass=360000.0,
            rocks=[
                _rock("reef_flat_a", -8.0, 2.0, 2.2, 0.7, REEF),
                _rock("reef_flat_b", 7.4, -3.5, 1.8, 0.55, REEF),
            ],
            blurb="Turquoise lagoon sheet, a shallow sand bed, and pale reef-flat rock. The public ferry is a separate manufactured model.",
        ),
        dict(
            slug="seq-noosa-wallum-terrain",
            title="Noosa Wallum Heath Terrain",
            kind="terrain",
            relief="wallum",
            biome_id="seq-noosa-wallum",
            lat=-26.38,
            lon=153.09,
            elev=8.0,
            half_m=14.0,
            tint=(0.76, 0.67, 0.44),
            rough=0.9,
            metal=0.01,
            seed=41016,
            hz=(110.0, 190.0),
            mass=480000.0,
            blurb="Low coastal dune and wallum sand. Heath plants are not baked into the tile.",
        ),
        dict(
            slug="subtropical-tidal-estuary",
            title="Subtropical Tidal Estuary",
            kind="water",
            relief="estuary_bed",
            biome_id="seq-noosa-wallum",
            lat=-26.39,
            lon=153.04,
            elev=0.0,
            half_m=16.0,
            tint=(0.45, 0.38, 0.26),
            rough=0.82,
            metal=0.01,
            water_rgb=(0.36, 0.32, 0.18),
            water_rough=0.16,
            seed=41017,
            hz=(80.0, 170.0),
            mass=390000.0,
            blurb="Tea-coloured tidal channel and exposed mudflat shoulders. Tide and wade triggers drive the swell morph.",
        ),
        dict(
            slug="northern-rivers-caldera-terrain",
            title="Northern Rivers Volcanic Caldera Terrain",
            kind="terrain",
            relief="caldera",
            biome_id="northern-rivers-caldera",
            lat=-28.55,
            lon=153.30,
            elev=180.0,
            half_m=16.0,
            tint=(0.52, 0.28, 0.18),
            rough=0.8,
            metal=0.02,
            seed=41018,
            hz=(85.0, 150.0),
            mass=860000.0,
            rocks=[_rock("basalt_rib", 0.2, 6.4, 1.4, 2.2, BASALT)],
            blurb="Annular volcanic rim and a darker central floor. A public landform excerpt, not a private site and not a sacred-site survey.",
        ),
        dict(
            slug="wilsons-brunswick-river",
            title="Wilsons and Brunswick River",
            kind="water",
            relief="wilsons_bed",
            biome_id="northern-rivers-caldera",
            lat=-28.54,
            lon=153.38,
            elev=20.0,
            half_m=15.0,
            tint=(0.40, 0.36, 0.28),
            rough=0.78,
            metal=0.02,
            water_rgb=(0.15, 0.38, 0.28),
            water_rough=0.14,
            seed=41019,
            hz=(180.0, 340.0),
            mass=310000.0,
            rocks=[_rock("gravel_bar", 2.2, -1.0, 1.5, 0.45, (0.58, 0.52, 0.40))],
            blurb="Meandering subtropical river with a gravel point bar. Town showgrounds stay in their own poiesis directories.",
        ),
        dict(
            slug="sandstone-harbour-coast-terrain",
            title="Sydney Sandstone Harbour Coast Terrain",
            kind="terrain",
            relief="sandstone",
            biome_id="sydney-sandstone-harbour-coast",
            lat=-33.85,
            lon=151.22,
            elev=15.0,
            half_m=16.0,
            tint=(0.72, 0.55, 0.34),
            rough=0.74,
            metal=0.02,
            seed=41020,
            hz=(95.0, 170.0),
            mass=760000.0,
            blurb="Stepped Hawkesbury sandstone and a harbour-side bite. Wharves are manufactured models with planting sockets, not part of this tile.",
        ),
        dict(
            slug="harbour-tasman-swell",
            title="Harbour and Tasman Swell",
            kind="water",
            relief="harbour_bed",
            biome_id="sydney-sandstone-harbour-coast",
            lat=-33.85,
            lon=151.29,
            elev=0.0,
            half_m=18.0,
            tint=(0.22, 0.26, 0.30),
            rough=0.66,
            metal=0.03,
            water_rgb=(0.08, 0.22, 0.42),
            water_rough=0.1,
            seed=41021,
            hz=(100.0, 230.0),
            mass=510000.0,
            blurb="Open harbour swell. Long Gerstner crests over a seaward-deepening bed.",
        ),
        dict(
            slug="nullarbor-bunda-karri-terrain",
            title="Nullarbor, Bunda Cliff and Karri-Coast Terrain",
            kind="terrain",
            relief="nullarbor",
            biome_id="nullarbor-bunda-karri-coast",
            lat=-31.65,
            lon=130.50,
            elev=80.0,
            half_m=18.0,
            tint=(0.80, 0.76, 0.66),
            rough=0.84,
            metal=0.01,
            seed=41022,
            hz=(60.0, 130.0),
            mass=940000.0,
            blurb="Authored transect of the catalog biome: pale limestone plain, cliff drop, then a darker forest-soil rise. Not one survey tile and not a private coordinate.",
        ),
        dict(
            slug="southern-ocean-cliff-surf",
            title="Southern Ocean Cliff Surf",
            kind="water",
            relief="surf_bed",
            biome_id="nullarbor-bunda-karri-coast",
            lat=-31.70,
            lon=131.10,
            elev=0.0,
            half_m=16.0,
            tint=(0.30, 0.32, 0.34),
            rough=0.7,
            metal=0.02,
            water_rgb=(0.10, 0.28, 0.34),
            water_rough=0.32,
            seed=41023,
            hz=(70.0, 460.0),
            mass=540000.0,
            rocks=[_rock("stack", -2.0, -6.5, 1.7, 4.8, (0.62, 0.60, 0.56))],
            blurb="Short steep shoaling breakers and a limestone stack. Public cliff-surf character, coarse centroid only.",
        ),
    ]
    models = []
    for spec in specs:
        kind = spec["kind"]
        spec["triggers"] = terrain_triggers if kind == "terrain" else water_triggers
        spec["clips"] = terrain_clips if kind == "terrain" else water_clips
        spec["joints"] = terrain_joints if kind == "terrain" else water_joints
        spec["morphs"] = (
            ["morph_seasonal_moisture", "morph_snowline"]
            if kind == "terrain"
            else ["morph_gerstner_swell", "morph_swe_stage"]
        )
        spec["epoch_from"] = 2013
        spec["epoch_to"] = 2026
        models.append(spec)
    return models


def emit_vibe(model: dict, parts: list[dict]) -> str:
    slug = model["slug"]
    kind = model["kind"]
    if kind == "terrain":
        entity = f"https://ecopunk.org/entity/landscape/{slug}"
    else:
        entity = f"https://ecopunk.org/entity/hydrology/{slug}"
    aabb_min, aabb_max = part_aabb(parts)
    half = float(model["half_m"])
    length = max(0.5, aabb_max[2] - aabb_min[2])
    width = max(0.5, aabb_max[0] - aabb_min[0])
    height = max(0.5, aabb_max[1] - aabb_min[1])
    tint = model["water_rgb"] if kind == "water" else model["tint"]
    lines = [
        f"// {model['title']}",
        "// TW-10 biosphere landform. Natural regolith or water only. No manufactured building shell.",
        "// Basal solid contact y=0.0 m. +Y up, +Z forward. Clipmap edge skirts >= 1.5 m.",
        "// Elevation grid is (2^4+1)^2. Authored excerpt, not a private survey.",
        'requires [capability("capability.invoke")];',
        "",
    ]
    for part in parts:
        body = "[" + ",".join("[" + ",".join(vibe_vec(point) for point in ring) + "]" for ring in part["rings"]) + "]"
        lines.append(
            f'let m_{part["key"]} = capability.invoke("hypermedia.manifold.loft", {{sections:{body},interpolation:"cubic",samples:2,caps:true}});'
        )
    part_bits = []
    for part in parts:
        parent_txt = f',parent:"{part["parent"]}"' if part["parent"] else ""
        color = vibe_vec([part["rgb"][0], part["rgb"][1], part["rgb"][2], 1.0])
        part_bits.append(
            "{"
            f'key:"{part["key"]}"{parent_txt},mesh:m_{part["key"]},semantic_id:"ecopunk:{part["semantic"]}#{part["key"]}",'
            f"color:{color},roughness:{n(part['rough'])},metallic:{n(part['metal'])},shading:\"smooth\""
            "}"
        )
    lines.append(
        'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", '
        f'{{title:"{model["title"]}",parts:[{",".join(part_bits)}]}});'
    )
    lines.append("let frame_mesh = assembly.mesh;")
    stroke_bits = []
    for stroke in model["strokes"]:
        stroke_bits.append(
            "{"
            f'op:"{stroke["op"]}",x:{n(stroke["x"])},y:{n(stroke["y"])},radius:{n(stroke["radius"])},'
            f'strength:{n(stroke["strength"])},falloff:"{stroke["falloff"]}"'
            "}"
        )
    sample_text = ",".join(n(value) for value in model["samples"])
    spacing = (2.0 * float(model["half_m"])) / (SIDE - 1)
    lines += [
        'let sculpted = capability.invoke("hypermedia.geodesy.sculpt_terrain", {',
        f"    tile_resolution: {SIDE}, cell_spacing_m: {n(spacing)}, origin_m: [{n(-model['half_m'])},0.0000,{n(-model['half_m'])}],",
        f"    base_height_m: {n(model['elev'])}, width: 96, height: 96,",
        f"    strokes: [{','.join(stroke_bits)}]",
        "});",
        'let relief_png = capability.invoke("hypermedia.radiance.encode_rgba_png", { image: sculpted.relief_rgba });',
        'let eroded = capability.invoke("hypermedia.manifold.erode_geomorphic_heightfield", {',
        "    heightfield: sculpted.heightfield, crater_radius: 0.0, terrace_spacing: 0.45, thermal_strength: 0.18",
        "});",
    ]
    if kind == "terrain":
        lines += [
            'let snow_or_lake = capability.invoke("hypermedia.manifold.accumulate_snow_lakes", {',
            "    heightfield: sculpted.heightfield,",
            "    snow: { snow_line_m: 1400.0, snowfall_m: 0.25, melt_m: 0.05, talus_deg: 34.0, steps: 2 },",
            "    lake_floor_m: 0.4, lake_iterations: 2, shore_width_m: 1.5",
            "});",
            'let clipmap = capability.invoke("qualia.openworld.build_spherical_clipmap_lod_rings", {',
            "    planet_radius_m: 6378137.0, observer_altitude_m: 240.0, ring_count: 3, grid_n: 17, finest_cell_m: "
            + n(spacing),
            "});",
        ]
    else:
        lines += [
            'let swe = capability.invoke("hypermedia.kinetics.solve_shallow_water_25d", {',
            "    width: 17, height: 17, cell_size_m: " + n(spacing) + ",",
            "    bathymetry_m: 1.4, initial_depth_m: 0.7, manning_n: 0.032, rain_rate_m_s: 0.0, dt_s: 0.05, steps: 6",
            "});",
            'let jonswap = capability.invoke("qualia.oceanography.synthesize_directional_jonswap_swell_and_rogue_waves", {',
            f"    wind_u10_m_s: {n(model['hz'][0] / 40.0)}, fetch_km: {n(max(2.0, model['half_m'] / 2.0))}, gamma_peak: 2.4",
            "});",
            'let gerstner = capability.invoke("hypermedia.geodesy.couple_continuum_xpbd", {',
            "    wheel_load_n: 200.0, contact_width_m: 0.4, contact_length_m: 0.4, soil_kc: 2000.0, soil_kphi: 4000.0,",
            "    soil_n: 0.6, soil_cohesion_pa: 100.0, soil_friction_deg: 18.0, submerged_volume_m3: 0.8, wave_amplitude_m: 0.45",
            "});",
            'let clipmap = capability.invoke("qualia.openworld.build_spherical_clipmap_lod_rings", {',
            "    planet_radius_m: 6378137.0, observer_altitude_m: 80.0, ring_count: 3, grid_n: 17, finest_cell_m: "
            + n(spacing),
            "});",
        ]
    rough = 0.18 if kind == "water" else model["rough"]
    lines += [
        'let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", { mesh: frame_mesh, iterations: 4 });',
        'let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", { mesh: frame_mesh, uvs: unwrapped.uvs });',
        'let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {',
        f"    side: 256, seed: {int(model['seed'])}, tint: [{n(tint[0])},{n(tint[1])},{n(tint[2])}], contrast: 0.28, relief: 0.01,",
        f"    bands: [8, 3], band_strength: 0.32, roughness: {n(rough)}, metallic: 0.0200",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", '
        f"base_color: [{n(tint[0])},{n(tint[1])},{n(tint[2])}],",
        f"    roughness: {n(rough)}, metallic: 0.0200, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
        "});",
        'let pbr_base = capability.invoke("hypermedia.manifold.compile_10d_pbr", {',
        "    mesh: frame_mesh, source_10d: unwrapped.container_10d, tangents: mikkt.tangents, bsdf_graph: bsdf.bsdf_json,",
        "    colour_map: surface_pbr_set.colour, normal_map: surface_pbr_set.normal, orm_map: surface_pbr_set.orm,",
        f'    albedo: surface_maps.colour, entity_iri: "{entity}", topology: true, spatial_index: true',
        "});",
    ]
    joint_bits = []
    for joint in model["joints"]:
        name, parent, swing, bone, mass = joint
        parent_field = f"parent:{int(parent)}," if parent is not None else ""
        joint_bits.append(
            "{"
            f'iri:"{entity}#{name}",{parent_field}'
            f"swing_twist_rad:[0.0500,0.0500,-{n(swing)},{n(swing)}],"
            f"solver_regime:{0 if parent is None else 1},bone_length_m:{n(bone)},"
            f"segment_mass_kg:{n(mass)},epistemic_tier:1,confidence_q8:230"
            "}"
        )
    lines.append(
        'let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {'
        f'source: pbr_base, joints: [{",".join(joint_bits)}]}});'
    )
    bind_bits = []
    for index, joint in enumerate(model["joints"]):
        bind_bits.append(
            "{"
            f'iri:"{entity}#{joint[0]}",world_position_m:[0.0000,{n(index * 0.25)},0.0000],'
            "world_rotor_wxyz:[1.0000,0.0000,0.0000,0.0000]"
            "}"
        )
    lines.append(f"let rig_binds = [{','.join(bind_bits)}];")
    morph_bits = []
    for morph_index, morph in enumerate(model["morphs"]):
        delta = 0.08 if kind == "water" else 0.05
        sign = 1.0 if morph_index == 0 else -1.0
        morph_bits.append(
            "{"
            f'iri:"{entity}#{morph}",deltas:[{{vertex:{morph_index},position_m:[0.0000,{n(sign * delta)},0.0000]}},'
            f"{{vertex:{morph_index + 1},position_m:[0.0000,{n(sign * delta * 0.5)},0.0200]}}]"
            "}"
        )
    lines += [
        'let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(max(4.0, half * 0.45))}, actor_group_iri: "{entity}#{model["joints"][0][0]}", context_iri: "{entity}"',
        "});",
        'let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(max(4.0, half * 0.45))}, actor_group_iri: "{entity}#{model["joints"][0][0]}", context_iri: "{entity}",',
        f"    morph_targets: [{','.join(morph_bits)}]",
        "});",
    ]
    afford_bits = []
    anchor = model["joints"][2][0]
    for trigger in model["triggers"]:
        afford_bits.append(
            "{"
            f'action_iri:"{entity}#{trigger}",anchor_joint_iri:"{entity}#{anchor}",'
            'capability_iri:"https://ecopunk.org/ontology/biosphere#LandformTrigger",'
            f'topic_iri:"https://ecopunk.org/topic/{trigger}",category:"physical"'
            "}"
        )
    graph_name = "planting_and_riparian_cells" if kind == "terrain" else "wade_and_watercraft_cells"
    matter_name = f"{slug}-substrate.m64" if kind == "terrain" else f"{slug}-bathymetry.m64"
    lines += [
        'let pheno_dry = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.02, mass_kg: {n(model['mass'] * 0.9)}, rest_height_m: {n(height)},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.02, initial_spring_velocity_m_s: 0.0",
        "});",
        'let pheno_wet = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.02, mass_kg: {n(model['mass'] * 1.08)}, rest_height_m: {n(height)},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.03, initial_spring_velocity_m_s: 0.0",
        "});",
        'let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {',
        "    source: skl2.container_10d,",
        f'    taxon_iri: "{entity}",',
        "    envelope: {",
        f"        length_m: [{n(length * 0.5)}, {n(length * 1.6)}],",
        f"        width_m: [{n(width * 0.5)}, {n(width * 1.6)}],",
        f"        height_m: [{n(max(0.4, height * 0.4))}, {n(height * 1.8)}],",
        f"        mass_kg: [{n(model['mass'] * 0.5)}, {n(model['mass'] * 1.8)}]",
        "    },",
        f"    frame_mass_kg: {n(model['mass'])},",
        "    phenotypes: [",
        f"        {{ mesh: base_skin.mesh, mass_kg: {n(model['mass'])} }},",
        f"        {{ mesh: pheno_dry.mesh, mass_kg: {n(model['mass'] * 0.9)} }},",
        f"        {{ mesh: pheno_wet.mesh, mass_kg: {n(model['mass'] * 1.08)} }}",
        "    ],",
        "    mode_count: 2,",
        f"    affordances: [{','.join(afford_bits)}],",
        "    developmental_keyframes: [",
        "        { age_days: 0.0, stage: 1, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 },",
        "        { age_days: 3650.0, stage: 2, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 }",
        "    ]",
        "});",
        'let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {',
        "    source: base_skin.mesh,",
        f'    geometry_iri: "{entity}#gtop",',
        '    metric_regime: "Euclidean",',
        "    graphs: [{",
        f'        graph_iri: "{entity}#{graph_name}",',
        '        role: "SemanticOverlay",',
        '        morphology: "DirectedMultigraph",',
        "        anchors: [",
        '            { domain: "Vertex", cell_index: 0 },',
        '            { domain: "Vertex", cell_index: 1 },',
        '            { domain: "Vertex", cell_index: 2 },',
        '            { domain: "Vertex", cell_index: 3 }',
        "        ],",
        "        edges: []",
        "    }]",
        "});",
    ]
    strips = []
    for index, clip in enumerate(model["clips"]):
        strips.append(
            "{"
            f'name:"{clip}",start_time:{n(index * 0.2)},end_time:{n(1.4 + index * 0.1)},weight:1.0,'
            'blend_mode:"replace",start_val:[0.0,0.0,0.0],end_val:[0.0,'
            f"{n(0.06 + index * 0.02)},0.0],transition:\"sine\""
            "}"
        )
    lines += [
        'let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {',
        "    bodies: [",
        '        { id: "datum", position: [0.0, 0.2, 0.0], velocity: [0.0, 0.0, 0.0], radius: 0.5, inv_mass: 0.0 },',
        '        { id: "surface", position: [0.0, 1.0, 0.4], velocity: [0.0, 0.0, 0.04], radius: 0.35, inv_mass: 0.01 }',
        "    ],",
        "    area_override: { bounds_min: [-40.0, -2.0, -40.0], bounds_max: [40.0, 40.0, 40.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.25, wind: [1.2, 0.0, 0.4] },",
        "    dt: 0.016, steps: 4, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.7",
        "});",
        'let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.0, 0.0] },",
        "        { time: 0.8, value: [0.0, 0.12, 0.0] },",
        "        { time: 1.6, value: [0.0, 0.0, 0.0] }",
        "    ],",
        '    fps: 24, duration: 1.6, easing: "smoothstep", property: "rotation"',
        "});",
        'let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {',
        "    root: [0.0, 0.0, 0.0], target: [0.4, -0.8, 0.6], pole: [0.2, 0.4, 0.2], upper_length: 0.7, lower_length: 0.6",
        "});",
        'let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {',
        "    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],",
        "    curr_position: [0.0, 0.02, 0.04], curr_rotation: [0.0, 0.02, 0.0, 0.9998], alpha: 0.5, teleport: false",
        "});",
        'let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 700, max_error: 0.12 });',
        'let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 240, max_error: 0.28 });',
        'let lod1_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {',
        f'    mesh: lod1_mesh, albedo: surface_maps.colour, entity_iri: "{entity}#lod1", topology: true, spatial_index: true',
        "});",
        'let lod2_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {',
        f'    mesh: lod2_mesh, albedo: surface_maps.colour, entity_iri: "{entity}#lod2", topology: true, spatial_index: true',
        "});",
        'let impostor_src = capability.invoke("hypermedia.manifold.compile_10d_pbr", {',
        f'    mesh: frame_mesh, bsdf_graph: bsdf.bsdf_json, entity_iri: "{entity}#impostor-src", topology: true, spatial_index: false',
        "});",
        'let impostor = capability.invoke("hypermedia.manifold.build_cluster_dag_and_impostor", {',
        "    source_10d: impostor_src, bake_octahedral_impostor: true, impostor_grid: 4, impostor_view_resolution: 16",
        "});",
        'let matter_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {',
        f"    origin_lat_lon: [{n(model['lat'])}, {n(model['lon'])}], record_mode: \"strata\",",
        "    heightfield: {",
        f"        side: {SIDE}, cell_spacing_m: {n(spacing)}, origin_m: [{n(-model['half_m'])}, 0.0000, {n(-model['half_m'])}],",
        '        height_units: "m", no_data: "none",',
        f"        samples: [{sample_text}]",
        "    }",
        "});",
        'let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {',
        "    origin: [-8.0, -2.0, -8.0], voxel_size: 4.0, grid_dims: [4, 3, 4], epoch_s: 1704067200.0,",
        "    sources: [{ position: [0.0, 2.0, 0.0], e_amplitude: [1.2, 1.8, 0.9], wavelength_nm: 545.0, phase: 0.0, stokes: [0.06, 0.0, 0.0] }],",
        '    dipoles: [{ position: [0.0, -1.0, 0.0], dipole_moment: [0.02, 0.04, 0.01], carrier_hz: 7.83, potential_v: -0.04, label: "telluric_landform" }],',
        f'    constitutive: {{ epsilon_r: {18.0 if kind == "terrain" else 74.0}, mu_r: 1.0, conductivity_s_per_m: {0.03 if kind == "terrain" else 0.2}, model: "biome_landform", label: "{slug} emf" }}',
        "});",
        'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", { emf: field_emf, axis: "y", slice_index: 1, width: 128, height: 128, exposure: 1.3 });',
        'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", { image: spectral_slice });',
        f'let tone_low = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][0])}, sample_rate: 48000, frames: 2400, amplitude: 0.16 }});',
        f'let tone_high = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][1])}, sample_rate: 48000, frames: 1800, amplitude: 0.08 }});',
        'let tone_filtered = capability.invoke("hypermedia.acoustics.filter_biquad", { audio: tone_low, mode: "lowpass", cutoff_hz: 1200.0, q: 0.7, gain_db: 0.0 });',
        'let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {',
        "    tracks: [",
        "        { audio: tone_filtered, gain: 0.7, offset_seconds: 0.0, fade_in_seconds: 0.02, fade_out_seconds: 0.04 },",
        "        { audio: tone_high, gain: 0.28, offset_seconds: 0.03, fade_in_seconds: 0.0, fade_out_seconds: 0.03 }",
        "    ],",
        "    master_gain: 0.55",
        "});",
        'let cue_qac = capability.invoke("hypermedia.acoustics.encode_aac", {',
        f'    audio: mixed_cue, bitrate: 64000, format: "qac", species_id: "{slug}", cue_profile: "acoustic_pcm_stft_hoa_modal_v1"',
        "});",
        'let vbc = capability.invoke("qualia.vibe.decompile_merge_and_legislate_cof", {',
        '    op: "compile_vibe_bytecode",',
        '    parameters: { source: "actuation.vibe" }',
        "});",
        "let mut asset = { files: [",
        f'    {{ key: "{slug}.10d", resource: assembly.container_10d }},',
        f'    {{ key: "{slug}-pbr.10d", resource: eont_10d.container_10d }},',
        "    { key: \"lods/lod0.10d\", resource: skinned.container_10d },",
        "    { key: \"lods/lod1.10d\", resource: lod1_10d },",
        "    { key: \"lods/lod2.10d\", resource: lod2_10d },",
        "    { key: \"lods/impostor.10d\", resource: impostor.asset },",
        f'    {{ key: "{slug}-gtop.q42", resource: gtop_res.gtop }},',
        f'    {{ key: "{matter_name}", resource: matter_m64 }},',
        f'    {{ key: "{slug}-field.emf", resource: field_emf }},',
        f'    {{ key: "{slug}-cue.qac", resource: cue_qac }},',
        "    { key: \"actuation.vbc\", resource: vbc },",
        "    { key: \"surface-albedo.png\", resource: surface_pbr_set.colour },",
        "    { key: \"surface-normal.png\", resource: surface_pbr_set.normal },",
        "    { key: \"surface-orm.png\", resource: surface_pbr_set.orm },",
        "    { key: \"surface-relief.png\", resource: relief_png },",
        "    { key: \"spectral-slice.png\", resource: spectral_slice_png },",
        "    { key: \"turnaround.png\", resource: assembly.turntable_png },",
        "    { key: \"blueprint.svg\", resource: assembly.blueprint_svg }",
        "] };",
        "",
    ]
    # Keep eroded/clipmap/swe results live so the evaluator does not strip them.
    lines.insert(
        -1,
        "let _kept = [eroded, snow_or_lake, clipmap];" if kind == "terrain" else "let _kept = [eroded, swe, jonswap, gerstner, clipmap];",
    )
    sockets = {}
    by_key = {part["key"]: part for part in parts}
    for part in parts:
        contact = part.get("contact")
        parent = part.get("parent")
        if not contact or not parent or parent not in by_key:
            continue
        dist = contact_kit._vertex_distance(part["rings"], by_key[parent]["rings"])
        if dist <= 0.008:
            continue
        point = (float(contact[0]), float(contact[1]), float(contact[2]))
        sockets.setdefault(part["key"], []).append(point)
        sockets.setdefault(parent, []).append(point)
        print(f"contacts {slug}: orb {part['key']} -> {parent} was {dist:.3f} m", flush=True)
    return contact_kit.inject_contact_sockets("\n".join(lines) + "\n", sockets)


def emit_actuation(model: dict) -> str:
    slug = model["slug"]
    kind = model["kind"]
    entity = (
        f"https://ecopunk.org/entity/landscape/{slug}"
        if kind == "terrain"
        else f"https://ecopunk.org/entity/hydrology/{slug}"
    )
    triggers = " ".join(model["triggers"])
    return f"""import "vibe:0.1/math" as math;
requires [capability("capability.invoke")];

// {slug} runtime actuation. Hooks: on_spawn, on_tick, on_trigger, on_macro, summarize_observation.

pure fn clamp(x: f64, lo: f64, hi: f64) -> f64 {{
    if x < lo {{ return lo; }}
    if x > hi {{ return hi; }}
    return x;
}}

pure fn on_spawn(terrain_y: f64, epoch_year: f64) {{
    return {{
        entity_iri: "{entity}",
        domain: "biosphere",
        asset_kind: "{kind}",
        grounded_datum_y_m: terrain_y,
        mechanism_state: "rest",
        epoch_year: clamp(epoch_year, 2013.0, 2026.0),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, load_01: f64) {{
    let two_pi = 6.283185307179586;
    let swell = 0.5 + 0.5 * math.sin(two_pi * 0.18 * time_s);
    return {{
        surface_phase: swell,
        morph_primary: clamp(load_01, 0.0, 1.0) * swell,
        flow_or_wind: clamp(speed_ms, 0.0, 18.0)
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let near_gate = if distance_m < 24.0 {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        proximity: near_gate,
        named_triggers: "{triggers}",
        non_violent: true
    }};
}}

pure fn on_macro(macro_id: f64, season_01: f64) {{
    return {{
        macro_id: macro_id,
        season_or_tide: clamp(season_01, 0.0, 1.0),
        snowline_or_stage: clamp(season_01, 0.0, 1.0)
    }};
}}

pure fn summarize_observation(load_01: f64, visitors: f64) {{
    return {{
        entity_iri: "{entity}",
        asset_class: "{kind}",
        load_01: clamp(load_01, 0.0, 1.0),
        visitor_count: visitors,
        summary: "{slug} y=0 datum; triggers {triggers}"
    }};
}}

let sample_spawn = on_spawn(0.0, 2024.0);
let sample_tick = on_tick(0.4, 1.5, 0.3);
let sample_trigger = on_trigger(1.0, 10.0);
let sample_macro = on_macro(1.0, 0.45);
let sample_summary = summarize_observation(0.4, 2.0);
"""


def emit_ontology(model: dict) -> dict[str, str]:
    slug = model["slug"]
    kind = model["kind"]
    entity = (
        f"https://ecopunk.org/entity/landscape/{slug}"
        if kind == "terrain"
        else f"https://ecopunk.org/entity/hydrology/{slug}"
    )
    title = model["title"]
    type_name = "BiomeTerrain" if kind == "terrain" else "WaterBody"
    sockets = (
        "ecopunk:hasPlantingCell <{e}#planting-cell> ;\n    ecopunk:hasRiparianCell <{e}#riparian-cell> ;".format(e=entity)
        if kind == "terrain"
        else "ecopunk:hasWadeEntry <{e}#wade-entry> ;\n    ecopunk:hasWatercraftLane <{e}#watercraft-lane> ;".format(e=entity)
    )
    index = f"""@prefix ecopunk: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .

<{entity}> a ecopunk:{type_name} ;
    dct:title "{title}" ;
    ecopunk:biomeId "{model["biome_id"]}" ;
    ecopunk:primaryLandform <{entity}#landform> .
"""
    taxon = f"""@prefix ecopunk: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}> a ecopunk:{type_name} ;
    dct:title "{title}" ;
    ecopunk:biomeId "{model["biome_id"]}" ;
    {sockets}
    ecopunk:groundContact "base_y_0_skirt_1_5m" ;
    ecopunk:gridSide "17"^^xsd:integer ;
    ecopunk:authoredNotSurvey "true"^^xsd:boolean ;
    ecopunk:coarseLat "{model["lat"]}"^^xsd:decimal ;
    ecopunk:coarseLon "{model["lon"]}"^^xsd:decimal ;
    ecopunk:epochFrom {model["epoch_from"]} ;
    ecopunk:epochTo {model["epoch_to"]} .
"""
    shapes = f"""@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ecopunk: <https://ecopunk.org/ontology/biosphere#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}#LandformShape> a sh:NodeShape ;
    sh:targetNode <{entity}> ;
    sh:property [ sh:path ecopunk:biomeId ; sh:minCount 1 ] ;
    sh:property [ sh:path ecopunk:gridSide ; sh:minCount 1 ; sh:datatype xsd:integer ] ;
    sh:property [ sh:path ecopunk:authoredNotSurvey ; sh:minCount 1 ] .
"""
    charter = f"""@prefix charter: <https://qualia.poiesis.org/charter/> .
@prefix spc: <https://ecopunk.org/ontology/permissive-commons#> .
@prefix dct: <http://purl.org/dc/terms/> .

# {title} — 4-profile Custodianship Charter
# Natural terrain and water. No residential coordinates.

<{entity}> a charter:CustodialArtefact ;
    dct:title "{title}" ;
    charter:hasProfile <{entity}#profile-natural-person> ,
        <{entity}#profile-community-steward> ,
        <{entity}#profile-public-institution> ,
        <{entity}#profile-permissive-commons> ;
    charter:requirement <https://qualia.poiesis.org/req/REQ-CIVICS-001> ;
    charter:epochValidFrom 2013 ;
    charter:epochValidTo 2026 .

<{entity}#profile-natural-person> a charter:CustodianshipProfile ;
    charter:profileIndex 1 ;
    charter:holderClass charter:NaturalPerson ;
    charter:protects charter:HumanDignity, charter:HumanAgency, charter:MoralRights, charter:Selfhood ;
    charter:note "Natural persons keep moral rights. This profile does not mint a personal identifier." .

<{entity}#profile-community-steward> a charter:CustodianshipProfile ;
    charter:profileIndex 2 ;
    charter:holderClass charter:CommunitySteward ;
    charter:protects charter:Custodianship, spc:PermissiveCommons ;
    charter:note "Biome and waterway stewards may care for this landform model." .

<{entity}#profile-public-institution> a charter:CustodianshipProfile ;
    charter:profileIndex 3 ;
    charter:holderClass charter:PublicInstitution ;
    charter:civicVersusCivics "REQ-CIVICS-001" ;
    charter:note "Public institutions may hold records. People-led civics stays a separate reading." .

<{entity}#profile-permissive-commons> a charter:CustodianshipProfile ;
    charter:profileIndex 4 ;
    charter:holderClass spc:PermissiveCommons ;
    dct:license <https://creativecommons.org/licenses/by-nc-nd/4.0/> ;
    charter:note "Public reuse under the Permissive Commons and CC BY-NC-ND 4.0." .
"""
    return {
        "index.n3": index,
        "taxon.n3": taxon,
        "shapes.shacl.ttl": shapes,
        "custodianship-charter.n3": charter,
    }


def emit_plenum(model: dict, parts: list[dict]) -> dict:
    slug = model["slug"]
    aabb_min, aabb_max = part_aabb(parts)
    aabb_min[1] = 0.0
    asset_class = "terrain_zone" if model["kind"] == "terrain" else "water_body"
    plenum = scaffold.render_plenum_manifest(
        slug, "biosphere", asset_class, model["title"], mass_kg=model["mass"], joint_count=len(model["joints"])
    )
    # Landforms are not taxa. Point the identifier at the landscape or hydrology IRI.
    if model["kind"] == "terrain":
        plenum["@id"] = f"https://ecopunk.org/entity/landscape/{slug}"
    else:
        plenum["@id"] = f"https://ecopunk.org/entity/hydrology/{slug}"
    span = max(aabb_max[i] - aabb_min[i] for i in range(3))
    plenum["spatial_topology"]["aabb_min_m"] = [round(v, 4) for v in aabb_min]
    plenum["spatial_topology"]["aabb_max_m"] = [round(v, 4) for v in aabb_max]
    plenum["spatial_topology"]["bounding_sphere_m"] = round(span * 0.75, 3)
    clips = {clip: {"duration_s": 2.4, "looping": True, "stride_m": 0.0} for clip in model["clips"]}
    plenum["kinematics_animation"]["state_graph"] = {"default_clip": model["clips"][0], "clips": clips}
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(model["joints"])
    plenum["kinematics_animation"]["morph_targets"] = model["morphs"]
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": 24.0, "kind": "landform_trigger"} for name in model["triggers"]
    ]
    if model["kind"] == "terrain":
        slots = [
            {"affordance_iri": "ecopunk:PlantingCell", "id": "socket_planting_cell", "max_concurrent": 64},
            {"affordance_iri": "ecopunk:RiparianCell", "id": "socket_riparian_cell", "max_concurrent": 16},
        ]
        matter = f"dist/{slug}-substrate.m64"
    else:
        slots = [
            {"affordance_iri": "ecopunk:WadeEntry", "id": "socket_wade_entry", "max_concurrent": 4},
            {"affordance_iri": "ecopunk:WatercraftLane", "id": "socket_watercraft_lane", "max_concurrent": 2},
        ]
        matter = f"dist/{slug}-bathymetry.m64"
    plenum["interactions_affordances"]["smart_object_slots"] = slots
    plenum["persistence_provenance"]["historical_epoch_clock"] = {
        "valid_from_year": 2013,
        "valid_to_year": 2026,
    }
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["entry"] = f"dist/{slug}-cue.qac"
    plenum["sensory_spectral_acoustic"]["non_visual_stimuli"]["m64_entry"] = matter
    plenum["sensory_spectral_acoustic"]["non_visual_stimuli"]["emf_entry"] = f"dist/{slug}-field.emf"
    plenum["physics_matter"]["strata"] = {
        "record_mode": "strata",
        "layers": ["litter_or_surface_film", "a_horizon_or_water_column", "b_horizon_or_halocline", "saprolite_or_thermocline", "bedrock_or_bed", "deep_basement"],
        "note": "Six-layer column for root IK or bathymetry. Authored, not a national soil survey extract.",
    }
    return plenum


def emit_readme(model: dict) -> str:
    return f"""# {model["title"]}

Standalone biosphere landform (`{model["slug"]}`), one directory, one model.

{model["blurb"]}

Biome `{model["biome_id"]}` in the public corridor and biome catalog. The mesh is an authored geometric excerpt in SI metres, with the solid base on y = 0 and clipmap edge skirts at least 1.5 m. It is not a copied elevation survey, not a residential site, and not a place-identifier lookup.

Coarse public centroid used only as an `.m64` origin: latitude {model["lat"]}, longitude {model["lon"]}. No street address is stored.

Flora and fauna are separate eco-intent directories. This folder does not bake organisms. Terrain tiles expose planting and riparian cells; water bodies expose wade and watercraft anchors.

Custodianship stays with natural persons and community stewards under human rights, human dignity, human agency, moral rights, and the Permissive Commons. License: CC-BY-NC-ND-4.0.

Copyright (c) 2026 Timothy Charles Holborn.
"""


def emit_manifest(model: dict) -> str:
    slug = model["slug"]
    entity = (
        f"https://ecopunk.org/entity/landscape/{slug}"
        if model["kind"] == "terrain"
        else f"https://ecopunk.org/entity/hydrology/{slug}"
    )
    text = scaffold.render_manifest_yaml(slug, "biosphere", model["title"])
    text = text.replace("https://ecopunk.org/entity/taxa/" + slug, entity)
    text = text.replace(
        'L0: "continuum_contact_ground_or_plinth_m64"',
        'L0: "authored_hypsometry_skirt_and_six_layer_m64"',
    )
    return text


def write_sources(model: dict) -> Path:
    slug = model["slug"]
    root = ECO / slug
    if root.exists():
        marker = root / "synth.project.json"
        if marker.is_file():
            try:
                doc = json.loads(marker.read_text(encoding="utf-8"))
            except json.JSONDecodeError:
                doc = {}
            if doc.get("work_packet") != PACKET:
                raise SystemExit(f"refusing to edit pre-existing {root}")
        else:
            raise SystemExit(f"refusing to edit pre-existing {root}")
    parts = build_parts(model)
    aabb_min, _aabb_max = part_aabb(parts)
    if abs(aabb_min[1]) > 1e-6:
        raise SystemExit(f"{slug} base Y is {aabb_min[1]}, want 0")
    (root / "source").mkdir(parents=True, exist_ok=True)
    (root / "ontology").mkdir(parents=True, exist_ok=True)
    (root / "dossier").mkdir(parents=True, exist_ok=True)
    (root / "source" / f"{slug}.vibe").write_text(emit_vibe(model, parts), encoding="utf-8")
    (root / "source" / "actuation.vibe").write_text(emit_actuation(model), encoding="utf-8")
    for name, text in emit_ontology(model).items():
        (root / "ontology" / name).write_text(text, encoding="utf-8")
    (root / "plenum-manifest.json").write_text(json.dumps(emit_plenum(model, parts), indent=2) + "\n", encoding="utf-8")
    claims = scaffold.render_claims(slug, PACKET)
    claims["title"] = model["title"]
    claims["geometry_note"] = "Authored landform excerpt. Not a survey DEM and not a residential coordinate."
    (root / "dossier" / "claims.json").write_text(json.dumps(claims, indent=2) + "\n", encoding="utf-8")
    (root / "manifest.q42.yaml").write_text(emit_manifest(model), encoding="utf-8")
    (root / "README.md").write_text(emit_readme(model), encoding="utf-8")
    (root / ".gitignore").write_text("target/\n*.tmp\n*.log\n.synth/\n__pycache__/\n", encoding="utf-8")
    project = {
        "schema": "synth.project/v2",
        "name": slug,
        "domain": "biosphere",
        "asset_kind": model["kind"],
        "work_packet": PACKET,
        "biome_id": model["biome_id"],
        "entity_iri": (
            f"https://ecopunk.org/entity/landscape/{slug}"
            if model["kind"] == "terrain"
            else f"https://ecopunk.org/entity/hydrology/{slug}"
        ),
        "entry_source": f"source/{slug}.vibe",
        "actuation_source": "source/actuation.vibe",
        "manifest": "manifest.q42.yaml",
        "license": "CC-BY-NC-ND-4.0",
    }
    (root / "synth.project.json").write_text(json.dumps(project, indent=2) + "\n", encoding="utf-8")
    return root


def run_cmd(args: list[str], timeout: int) -> None:
    print(">", " ".join(str(item) for item in args), flush=True)
    completed = subprocess.run(args, capture_output=True, text=True, timeout=timeout)
    tail = ((completed.stdout or "") + "\n" + (completed.stderr or ""))[-5000:]
    if completed.returncode != 0:
        print(tail)
        raise RuntimeError(f"command failed ({completed.returncode}): {args[0]} {args[1] if len(args) > 1 else ''}")
    if tail.strip():
        print(tail[-1800:])


def install_export(model: dict, export_dir: Path, hmc_path: Path) -> None:
    slug = model["slug"]
    dist = ECO / slug / "dist"
    if dist.exists():
        shutil.rmtree(dist)
    dist.mkdir(parents=True)
    if export_dir.is_dir():
        for path in export_dir.rglob("*"):
            if not path.is_file():
                continue
            target = dist / path.relative_to(export_dir)
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(path, target)
    hmc_target = dist / f"{slug}.hmc"
    if hmc_path.is_file():
        shutil.copy2(hmc_path, hmc_target)
    if not hmc_target.is_file():
        raise RuntimeError(f"missing hmc for {slug}")


def compile_q42(model: dict, run_dir: Path) -> None:
    slug = model["slug"]
    root = ECO / slug
    for source_name, out_name in (("index.n3", "index.q42"), ("taxon.n3", "taxon.q42")):
        out = run_dir / out_name
        run_cmd(
            [str(SYNTH), "compile", "--source", str(root / "ontology" / source_name), "--out", str(out), "--format", "n3"],
            timeout=180,
        )
        shutil.copy2(out, root / "dist" / out_name)


def preview_model(model: dict, run_dir: Path) -> None:
    slug = model["slug"]
    root = ECO / slug
    asset = root / "dist" / f"{slug}.10d"
    out = run_dir / "preview"
    run_cmd([str(SYNTH), "preview", "--asset", str(asset), "--out", str(out)], timeout=300)
    previews = root / "previews"
    previews.mkdir(parents=True, exist_ok=True)
    for name in (
        "front-view-assumed.png",
        "side-view-assumed.png",
        "three-quarter-view-assumed.png",
        "turnaround.png",
        "blueprint.svg",
        "review-receipt.json",
    ):
        src = out / name
        if src.is_file():
            shutil.copy2(src, previews / name)
    for name in ("turnaround.png", "blueprint.svg"):
        if not (previews / name).is_file():
            fallback = root / "dist" / name
            if fallback.is_file():
                shutil.copy2(fallback, previews / name)
    studio = previews / "three-quarter-view-assumed.png"
    if studio.is_file():
        shutil.copy2(studio, previews / "turnaround.png")
    receipt = previews / "review-receipt.json"
    if not receipt.is_file():
        receipt.write_text(
            json.dumps({"slug": slug, "work_packet": PACKET, "inspected_by_generator": False}, indent=2) + "\n",
            encoding="utf-8",
        )
    else:
        try:
            doc = json.loads(receipt.read_text(encoding="utf-8"))
        except json.JSONDecodeError:
            doc = {}
        doc["work_packet"] = PACKET
        doc["slug"] = slug
        doc["inspected_by_generator"] = False
        receipt.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")


def produce_model(model: dict) -> None:
    slug = model["slug"]
    root = write_sources(model)
    stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
    run_dir = RUNS / f"tw10-{slug}-{stamp}"
    run_dir.mkdir(parents=True, exist_ok=False)
    hmc = run_dir / f"{slug}.hmc"
    export_dir = run_dir / "export"
    run_cmd(
        [
            str(SYNTH),
            "produce",
            "--profile",
            "files",
            "--quality-profile",
            "production16",
            "--source",
            str(root / "source" / f"{slug}.vibe"),
            "--input",
            "actuation.vibe",
            "vibe",
            str(root / "source" / "actuation.vibe"),
            "--out",
            str(hmc),
            "--export-dir",
            str(export_dir),
        ],
        timeout=600,
    )
    install_export(model, export_dir, hmc)
    compile_q42(model, run_dir)
    preview_model(model, run_dir)
    print(f"installed {root}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-10 biome terrain and water repositories")
    parser.add_argument("--only", default="", help="Comma-separated slugs")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    if not SYNTH.is_file() and not args.sources_only:
        print(f"missing {SYNTH}")
        return 1
    selected = {item.strip() for item in args.only.split(",") if item.strip()}
    models = [model for model in biome_models() if not selected or model["slug"] in selected]
    if selected and len(models) != len(selected):
        print("unknown slug in --only")
        return 1
    failures = []
    for model in models:
        print(f"== {model['slug']}", flush=True)
        try:
            if args.sources_only:
                write_sources(model)
            else:
                produce_model(model)
        except Exception as exc:  # noqa: BLE001 — report and continue the batch
            failures.append(f"{model['slug']}: {exc}")
            print(f"FAIL {model['slug']}: {exc}", flush=True)
    if failures:
        print("failures:")
        for item in failures:
            print(" ", item)
        return 1
    print(f"completed {len(models)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
