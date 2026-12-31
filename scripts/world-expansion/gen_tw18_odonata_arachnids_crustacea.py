#!/usr/bin/env python3
"""TW-18: ten standalone Australian arthropod repositories.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One living species per directory under C:\\github\\eco-intent. The generator
script stays here. Produce/preview staging is create-only under
C:\\github\\synth\\target-prod\\runs. Does not commit.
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
import organic_loft_kit as loftkit  # noqa: E402

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
ECO = Path(r"C:\github\eco-intent")
PACKET = "TW-18"
TRAITS = HERE / "trait-cache"

# Part row: (key, parent|None, kind, geom, rgb, roughness, metallic, semantic)
# box: (x0, x1, y0, y1, z0, z1)
# tube: (x0, y0, z0, x1, y1, z1, radius, radius) round limb or body, 3 rings
# cyl: vertical column (cx, cz, y0, y1, r0, r1)


def n(value: float) -> str:
    text = f"{float(value):.4f}"
    if text == "-0.0000":
        return "0.0000"
    return text


def nmass(value: float) -> str:
    """Masses below 0.1 g must stay above the 1e-9 kg phenotype floor."""
    return f"{max(float(value), 1e-8):.8f}"


def _box(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "box", geom, rgb, rough, metal, semantic)


def _tube(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "tube", geom, rgb, rough, metal, semantic)


def _cyl(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "cyl", geom, rgb, rough, metal, semantic)


def _span(a, b, minimum):
    lo, hi = (a, b) if a <= b else (b, a)
    if hi - lo < minimum:
        hi = lo + minimum
    return lo, hi


def add_box(parts, key, parent, xa, xb, ya, yb, za, zb, rgb, semantic, rough=0.4, metal=0.03):
    x0, x1 = _span(xa, xb, 0.0002)
    y0, y1 = _span(ya, yb, 0.00015)
    z0, z1 = _span(za, zb, 0.0002)
    parts.append(_box(key, parent, (x0, x1, y0, y1, z0, z1), rgb, rough, metal, semantic))


def add_tube(parts, key, parent, a, b, radius, rgb, semantic, rough=0.38, metal=0.04):
    ax, ay, az = a
    bx, by, bz = b
    dx, dy, dz = bx - ax, by - ay, bz - az
    length = math.sqrt(dx * dx + dy * dy + dz * dz)
    if length < 0.00045:
        bz = az + 0.00045
    rad = max(0.00012, float(radius))
    parts.append(_tube(key, parent, (ax, ay, az, bx, by, bz, rad, rad * 0.86), rgb, rough, metal, semantic))


def add_cyl(parts, key, parent, cx, cz, y0, y1, r0, r1, rgb, semantic, rough=0.36, metal=0.05):
    lo, hi = _span(y0, y1, 0.0003)
    parts.append(_cyl(key, parent, (cx, cz, lo, hi, max(r0, 0.00012), max(r1, 0.00012)), rgb, rough, metal, semantic))


def limb4(parts, name, parent, origin, foot, rgb, radius, knee_lift, semantic, metals=None):
    """coxa -> femur -> tibia -> tarsus. Three rings per tube. Foot near y=0 when planted."""
    ox, oy, oz = origin
    fx, fy, fz = foot
    p1 = (ox + (fx - ox) * 0.16, oy + (fy - oy) * 0.04 + knee_lift * 0.15, oz + (fz - oz) * 0.12)
    p2 = (ox + (fx - ox) * 0.46, max(oy, fy) * 0.45 + oy * 0.55 + knee_lift, oz + (fz - oz) * 0.40)
    p3 = (ox + (fx - ox) * 0.74, fy + knee_lift * 0.28 + radius, oz + (fz - oz) * 0.70)
    stations = [origin, p1, p2, p3, (fx, fy, fz)]
    segs = ("coxa", "femur", "tibia", "tarsus")
    prev = parent
    palette = metals or (rgb, rgb, rgb, rgb)
    for seg, a, b, color in zip(segs, stations, stations[1:], palette):
        key = f"{name}_{seg}"
        add_tube(parts, key, prev, a, b, radius if seg != "tarsus" else radius * 0.72, color, semantic)
        prev = key
    return prev


def _tube_frame(geom):
    x0, y0, z0, x1, y1, z1, hu, hs = geom
    dx, dy, dz = (x1 - x0), (y1 - y0), (z1 - z0)
    length = math.sqrt(dx * dx + dy * dy + dz * dz) or 1e-4
    dx, dy, dz = dx / length, dy / length, dz / length
    if abs(dy) < 0.92:
        ux, uy, uz = 0.0, 1.0, 0.0
    else:
        ux, uy, uz = 1.0, 0.0, 0.0
    sx = dy * uz - dz * uy
    sy = dz * ux - dx * uz
    sz = dx * uy - dy * ux
    sl = math.sqrt(sx * sx + sy * sy + sz * sz) or 1.0
    sx, sy, sz = sx / sl, sy / sl, sz / sl
    bx = sy * dz - sz * dy
    by = sz * dx - sx * dz
    bz = sx * dy - sy * dx
    return (x0, y0, z0, x1, y1, z1, hu, hs, sx, sy, sz, bx, by, bz)


def _spine_loft(spine, kind="ellipse", frame="lateral", **ring_kw):
    return loftkit.loft_sections(spine, k=16, kind=kind, frame=frame, **ring_kw)


def _tube_sections(geom, key: str) -> list:
    x0, y0, z0, x1, y1, z1, hu, hs = geom
    pointed = any(token in key for token in ("spine", "tooth", "rostrum", "antenna", "serration"))
    spine = []
    stations = 4
    for i in range(stations):
        t = i / (stations - 1)
        center = (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, z0 + (z1 - z0) * t)
        if pointed:
            taper = 1.0 - 0.72 * t
        else:
            taper = 1.0 - 0.18 * t + 0.12 * math.sin(math.pi * t)
        rx = max(0.0008, abs(hs) * taper)
        ry = max(0.0008, abs(hu) * taper)
        if i == 0:
            rx, ry = loftkit.with_collar(rx, ry, 0.20)
        spine.append((center, rx, ry))
    return _spine_loft(spine, kind="ellipse", frame="lateral")


def _cyl_sections(geom) -> list:
    cx, cz, y0, y1, r0, r1 = geom
    spine = []
    stations = 4
    for i in range(stations):
        t = i / (stations - 1)
        y = y0 + (y1 - y0) * t
        dome = math.sin(math.pi * (0.08 + 0.84 * t)) ** 0.6
        radius = max(0.0002, (r0 + (r1 - r0) * t) * (0.55 + 0.45 * dome))
        if i == 0:
            radius *= 1.20
        spine.append(((cx, y, cz), radius, radius * 0.92))
    return _spine_loft(spine, kind="carapace", frame="up")


def _box_sections(geom, key: str) -> list:
    x0, x1, y0, y1, z0, z1 = geom
    cx, cy, cz = (x0 + x1) * 0.5, (y0 + y1) * 0.5, (z0 + z1) * 0.5
    dx, dy, dz = max(1e-5, x1 - x0), max(1e-5, y1 - y0), max(1e-5, z1 - z0)
    long_name = max((("x", dx), ("y", dy), ("z", dz)), key=lambda item: item[1])[0]
    thin = min(dx, dy, dz) / max(dx, dy, dz)
    wingish = thin < 0.28 or any(token in key for token in ("wing", "tegmen", "fan", "paddle", "uropod", "telson", "margin"))
    if any(token in key for token in ("carapace", "abdomen", "cephalothorax", "pleon", "elytr")):
        kind = "carapace"
        ring_kw = {}
    elif wingish:
        kind = "scallop"
        ring_kw = {"lobes": 8 if "fan" in key else 6, "amplitude": 0.14 if "fan" in key else 0.09}
    else:
        kind = "superellipse"
        ring_kw = {"exponent": 2.8}
    stations = 4
    spine = []
    for i in range(stations):
        t = i / (stations - 1)
        if "fan_lamina" in key:
            silhouette = 0.30 + 0.70 * math.sin(math.pi * min(1.0, (t ** 0.55)))
        elif wingish:
            silhouette = 0.24 + 0.76 * math.sin(math.pi * (t ** 0.82)) ** 0.62
        else:
            silhouette = 0.64 + 0.36 * math.sin(math.pi * t)
        along = t - 0.5
        if long_name == "x":
            center = (cx + along * dx, cy, cz)
            rx, ry = dy * 0.5, dz * 0.5
            frame = "lateral"
        elif long_name == "y":
            center = (cx, cy + along * dy, cz)
            rx, ry = dx * 0.5, dz * 0.5
            frame = "up"
        else:
            center = (cx, cy, cz + along * dz)
            rx, ry = dx * 0.5, dy * 0.5
            frame = "lateral"
        rx = max(0.0015, rx * silhouette)
        ry = max(0.0015, ry * silhouette)
        if i == 0:
            rx, ry = loftkit.with_collar(rx, ry, 0.20)
        spine.append((center, rx, ry))
    return _spine_loft(spine, kind=kind, frame=frame, **ring_kw)


def sections_for(part) -> list:
    kind = part[2]
    geom = part[3]
    key = part[0]
    if kind == "box":
        return _box_sections(geom, key)
    if kind == "cyl":
        return _cyl_sections(geom)
    return _tube_sections(geom, key)


def part_bounds(part):
    kind = part[2]
    geom = part[3]
    if kind == "box":
        x0, x1, y0, y1, z0, z1 = geom
        return (x0, x1, y0, y1, z0, z1)
    if kind == "cyl":
        cx, cz, y0, y1, r0, r1 = geom
        radius = max(r0, r1)
        return (cx - radius, cx + radius, y0, y1, cz - radius, cz + radius)
    x0, y0, z0, x1, y1, z1, hu, hs = geom
    pad = abs(hu) + abs(hs)
    return (
        min(x0, x1) - pad,
        max(x0, x1) + pad,
        min(y0, y1) - pad,
        max(y0, y1) + pad,
        min(z0, z1) - pad,
        max(z0, z1) + pad,
    )


def model_aabb(model):
    boxes = [part_bounds(part) for part in model["parts"]]
    mins = [min(box[i] for box in boxes) for i in (0, 2, 4)]
    maxs = [max(box[i] for box in boxes) for i in (1, 3, 5)]
    mins[1] = 0.0
    return [round(v, 5) for v in mins], [round(max(v, 0.0002), 5) for v in maxs]


def centroid(part):
    kind = part[2]
    geom = part[3]
    if kind == "box":
        x0, x1, y0, y1, z0, z1 = geom
        return ((x0 + x1) * 0.5, (y0 + y1) * 0.5, (z0 + z1) * 0.5)
    if kind == "cyl":
        cx, cz, y0, y1, _r0, _r1 = geom
        return (cx, (y0 + y1) * 0.5, cz)
    x0, y0, z0, x1, y1, z1, _hu, _hs = geom
    return ((x0 + x1) * 0.5, (y0 + y1) * 0.5, (z0 + z1) * 0.5)


def bone_len(part):
    bounds = part_bounds(part)
    dx = bounds[1] - bounds[0]
    dy = bounds[3] - bounds[2]
    dz = bounds[5] - bounds[4]
    return max(0.0004, math.sqrt(dx * dx + dy * dy + dz * dz) * 0.5)


def load_trait(slug: str) -> dict:
    return json.loads((TRAITS / f"{slug}.json").read_text(encoding="utf-8"))


def dims_of(trait: dict) -> tuple[float, float, float]:
    dims = trait["dimensions_si"]
    body = float(
        dims.get("body_length_m")
        or dims.get("carapace_width_m")
        or dims.get("primary_extent_m")
    )
    span = float(
        dims.get("wingspan_m")
        or dims.get("leg_span_m")
        or dims.get("carapace_width_m")
        or body * 1.8
    )
    mass = float(dims["adult_mass_kg"])
    return body, span, mass


def walking_pairs(parts, parent, origin_y, z_slots, reach_x, foot_y, rgb, radius, knee, semantic, prefix="leg"):
    """Three or four bilateral planted legs. Returns tarsus count added."""
    count = 0
    for index, z_off in enumerate(z_slots):
        for side, sign in (("l", -1.0), ("r", 1.0)):
            origin = (sign * radius * 2.2, origin_y, z_off)
            foot = (sign * reach_x, foot_y, z_off + (0.15 if index == 0 else -0.05) * reach_x)
            colors = (rgb, rgb, rgb, rgb)
            limb4(parts, f"{prefix}_{side}{index}", parent, origin, foot, rgb, radius, knee, semantic, colors)
            count += 1
    return count


def build_spread_odonate(body, span, colors):
    """Four independently hinged wings held open. Six planted legs."""
    parts = []
    abd, thorax, wing, stigma, eye = colors
    L = body
    half = span * 0.48
    y_thorax = L * 0.22
    add_box(parts, "head_capsule", None, -L * 0.11, L * 0.11, y_thorax, y_thorax + L * 0.22, L * 0.34, L * 0.52, thorax, "head_capsule", 0.32, 0.08)
    add_tube(parts, "antenna_l", "head_capsule", (-L * 0.04, y_thorax + L * 0.16, L * 0.50), (-L * 0.10, y_thorax + L * 0.30, L * 0.78), L * 0.008, thorax, "antenna")
    add_tube(parts, "antenna_r", "head_capsule", (L * 0.04, y_thorax + L * 0.16, L * 0.50), (L * 0.10, y_thorax + L * 0.30, L * 0.78), L * 0.008, thorax, "antenna")
    add_box(parts, "eye_l", "head_capsule", -L * 0.20, -L * 0.05, y_thorax + L * 0.04, y_thorax + L * 0.20, L * 0.38, L * 0.54, eye, "compound_eye", 0.22, 0.12)
    add_box(parts, "eye_r", "head_capsule", L * 0.05, L * 0.20, y_thorax + L * 0.04, y_thorax + L * 0.20, L * 0.38, L * 0.54, eye, "compound_eye", 0.22, 0.12)
    add_tube(parts, "thorax", "head_capsule", (0.0, y_thorax + L * 0.08, L * 0.30), (0.0, y_thorax + L * 0.06, L * 0.08), L * 0.11, thorax, "thorax", 0.34, 0.06)
    add_tube(parts, "abdomen_1", "thorax", (0.0, y_thorax + L * 0.05, L * 0.06), (0.0, y_thorax + L * 0.04, -L * 0.22), L * 0.075, abd, "abdomen", 0.3, 0.1)
    add_tube(parts, "abdomen_2", "abdomen_1", (0.0, y_thorax + L * 0.04, -L * 0.22), (0.0, y_thorax + L * 0.03, -L * 0.62), L * 0.045, abd, "abdomen", 0.3, 0.1)
    hinge_y = y_thorax + L * 0.14
    membranes = (
        ("forewing_l", -1.0, L * 0.10, L * 0.40, hinge_y),
        ("forewing_r", 1.0, L * 0.10, L * 0.40, hinge_y),
        ("hindwing_l", -1.0, -L * 0.22, L * 0.08, hinge_y - L * 0.03),
        ("hindwing_r", 1.0, -L * 0.22, L * 0.08, hinge_y - L * 0.03),
    )
    for key, sign, z0, z1, y in membranes:
        x_in = sign * L * 0.04
        x_out = sign * half
        add_box(parts, key, "thorax", x_in, x_out, y, y + L * 0.018, z0, z1, wing, "wing_membrane", 0.18, 0.22)
        tip_z0 = z0 + (z1 - z0) * 0.72
        tip_z1 = z0 + (z1 - z0) * 0.92
        tip_x0 = sign * half * 0.78
        tip_x1 = sign * half * 0.96
        add_box(parts, key + "_stigma", key, tip_x0, tip_x1, y, y + L * 0.022, tip_z0, tip_z1, stigma, "pterostigma", 0.25, 0.05)
    reach = span * 0.22
    walking_pairs(
        parts, "thorax", y_thorax * 0.85,
        (L * 0.22, L * 0.12, L * 0.02),
        reach, max(0.0002, L * 0.02), thorax, L * 0.018, L * 0.08, "hexapod_leg",
    )
    return parts


def build_folded_damselfly(body, span, colors):
    """Slender blue ringtail. Four wings held together along the abdomen."""
    parts = []
    blue, black, wing = colors
    L = body
    y = L * 0.16
    add_box(parts, "head_capsule", None, -L * 0.06, L * 0.06, y, y + L * 0.12, L * 0.42, L * 0.56, blue, "head_capsule", 0.28, 0.2)
    add_tube(parts, "antenna_l", "head_capsule", (-L * 0.03, y + L * 0.10, L * 0.54), (-L * 0.07, y + L * 0.20, L * 0.78), L * 0.006, blue, "antenna")
    add_tube(parts, "antenna_r", "head_capsule", (L * 0.03, y + L * 0.10, L * 0.54), (L * 0.07, y + L * 0.20, L * 0.78), L * 0.006, blue, "antenna")
    add_box(parts, "eye_l", "head_capsule", -L * 0.10, -L * 0.02, y + L * 0.02, y + L * 0.11, L * 0.46, L * 0.58, blue, "compound_eye", 0.2, 0.25)
    add_box(parts, "eye_r", "head_capsule", L * 0.02, L * 0.10, y + L * 0.02, y + L * 0.11, L * 0.46, L * 0.58, blue, "compound_eye", 0.2, 0.25)
    add_tube(parts, "thorax", "head_capsule", (0.0, y + L * 0.05, L * 0.40), (0.0, y + L * 0.04, L * 0.22), L * 0.055, black, "thorax", 0.3, 0.15)
    z_cursor = L * 0.20
    parent = "thorax"
    for index, color in enumerate((blue, black, blue, black, blue, black)):
        nxt = z_cursor - L * 0.16
        key = f"abdomen_{index}"
        add_tube(parts, key, parent, (0.0, y + L * 0.035, z_cursor), (0.0, y + L * 0.03, nxt), L * (0.04 - index * 0.003), color, "abdomen_ring", 0.26, 0.28)
        parent = key
        z_cursor = nxt
    # Wings folded back, nearly parallel, slightly splayed so four leaves read in three-quarter view.
    for key, sign, y_off in (
        ("forewing_l", -1.0, 0.0),
        ("forewing_r", 1.0, 0.004),
        ("hindwing_l", -1.0, 0.010),
        ("hindwing_r", 1.0, 0.014),
    ):
        x = sign * L * (0.03 + abs(y_off))
        add_box(
            parts, key, "thorax",
            x - L * 0.012, x + L * 0.012,
            y + L * 0.08, y + L * 0.08 + L * 0.22,
            L * 0.05, -L * 0.55,
            wing, "folded_wing", 0.2, 0.18,
        )
    walking_pairs(
        parts, "thorax", y * 0.9,
        (L * 0.32, L * 0.24, L * 0.16),
        span * 0.18, max(0.0002, L * 0.015), black, L * 0.012, L * 0.05, "hexapod_leg",
    )
    return parts


def build_mantis(body):
    """Large brown mantis. Raptorial forelegs folded; four walking legs planted."""
    parts = []
    L = body
    brown = (0.45, 0.32, 0.16)
    tan = (0.62, 0.48, 0.26)
    dark = (0.28, 0.18, 0.10)
    y = L * 0.18
    add_box(parts, "head_capsule", None, -L * 0.07, L * 0.07, y + L * 0.55, y + L * 0.78, L * 0.34, L * 0.48, (0.08, 0.07, 0.06), "triangular_head", 0.4, 0.04)
    add_tube(parts, "antenna_l", "head_capsule", (-L * 0.03, y + L * 0.74, L * 0.46), (-L * 0.08, y + L * 0.95, L * 0.85), L * 0.007, tan, "antenna")
    add_tube(parts, "antenna_r", "head_capsule", (L * 0.03, y + L * 0.74, L * 0.46), (L * 0.08, y + L * 0.95, L * 0.85), L * 0.007, tan, "antenna")
    add_box(parts, "eye_l", "head_capsule", -L * 0.09, -L * 0.03, y + L * 0.62, y + L * 0.74, L * 0.40, L * 0.50, dark, "compound_eye", 0.25, 0.08)
    add_box(parts, "eye_r", "head_capsule", L * 0.03, L * 0.09, y + L * 0.62, y + L * 0.74, L * 0.40, L * 0.50, dark, "compound_eye", 0.25, 0.08)
    add_tube(parts, "prothorax", "head_capsule", (0.0, y + L * 0.62, L * 0.32), (0.0, y + L * 0.28, L * 0.02), L * 0.045, tan, "prothorax", 0.42, 0.03)
    add_tube(parts, "abdomen", "prothorax", (0.0, y + L * 0.22, 0.0), (0.0, y + L * 0.16, -L * 0.55), L * 0.07, brown, "abdomen", 0.4, 0.03)
    add_box(parts, "tegmen_l", "abdomen", -L * 0.09, -L * 0.01, y + L * 0.24, y + L * 0.30, -L * 0.05, -L * 0.48, (0.18, 0.52, 0.16), "tegmen", 0.45, 0.02)
    add_box(parts, "tegmen_r", "abdomen", L * 0.01, L * 0.09, y + L * 0.24, y + L * 0.30, -L * 0.05, -L * 0.48, (0.18, 0.52, 0.16), "tegmen", 0.45, 0.02)
    # Raptorial forelegs: coxa forward, femur back with a row of teeth, tibia folded up. Not planted.
    for sign, side in ((-1.0, "l"), (1.0, "r")):
        coxa_a = (sign * L * 0.04, y + L * 0.48, L * 0.16)
        coxa_b = (sign * L * 0.08, y + L * 0.70, L * 0.34)
        femur_b = (sign * L * 0.10, y + L * 0.42, L * 0.10)
        tibia_b = (sign * L * 0.07, y + L * 0.62, L * 0.30)
        add_tube(parts, f"raptorial_{side}_coxa", "prothorax", coxa_a, coxa_b, L * 0.028, tan, "raptorial_coxa", 0.4, 0.04)
        add_tube(parts, f"raptorial_{side}_femur", f"raptorial_{side}_coxa", coxa_b, femur_b, L * 0.032, dark, "raptorial_femur", 0.38, 0.05)
        add_tube(parts, f"raptorial_{side}_tibia", f"raptorial_{side}_femur", femur_b, tibia_b, L * 0.018, tan, "raptorial_tibia", 0.36, 0.05)
        add_tube(
            parts, f"raptorial_{side}_tarsus", f"raptorial_{side}_tibia", tibia_b,
            (sign * L * 0.05, y + L * 0.72, L * 0.4), L * 0.01, dark, "raptorial_tarsus",
        )
        for tooth in range(3):
            tz = L * 0.14 + tooth * L * 0.06
            add_box(
                parts, f"raptorial_{side}_tooth{tooth}", f"raptorial_{side}_femur",
                sign * L * 0.10, sign * L * 0.16,
                y + L * 0.48, y + L * 0.52,
                tz, tz + L * 0.02,
                dark, "femoral_tooth", 0.4, 0.02,
            )
    walking_pairs(
        parts, "prothorax", y + L * 0.2,
        (L * 0.02, -L * 0.12),
        L * 0.28, max(0.0003, L * 0.02), brown, L * 0.02, L * 0.12, "walking_leg",
    )
    return parts


def build_katydid(body):
    """Leaf-green garden katydid. Broad tegmina, long antennae, swollen hind femora."""
    parts = []
    L = body
    leaf = (0.22, 0.52, 0.18)
    midrib = (0.12, 0.32, 0.10)
    pale = (0.92, 0.74, 0.16)
    y = L * 0.16
    add_box(parts, "head_capsule", None, -L * 0.07, L * 0.07, y + L * 0.08, y + L * 0.24, L * 0.28, L * 0.42, (0.45, 0.26, 0.12), "head_capsule", 0.4, 0.02)
    add_box(parts, "eye_l", "head_capsule", -L * 0.09, -L * 0.04, y + L * 0.14, y + L * 0.20, L * 0.34, L * 0.40, (0.15, 0.2, 0.08), "compound_eye", 0.3, 0.05)
    add_box(parts, "eye_r", "head_capsule", L * 0.04, L * 0.09, y + L * 0.14, y + L * 0.20, L * 0.34, L * 0.40, (0.15, 0.2, 0.08), "compound_eye", 0.3, 0.05)
    add_tube(parts, "antenna_l", "head_capsule", (-L * 0.04, y + L * 0.22, L * 0.40), (-L * 0.10, y + L * 0.55, L * 1.15), L * 0.008, pale, "antenna", 0.45, 0.0)
    add_tube(parts, "antenna_r", "head_capsule", (L * 0.04, y + L * 0.22, L * 0.40), (L * 0.10, y + L * 0.55, L * 1.15), L * 0.008, pale, "antenna", 0.45, 0.0)
    add_tube(parts, "thorax", "head_capsule", (0.0, y + L * 0.12, L * 0.26), (0.0, y + L * 0.10, L * 0.08), L * 0.07, leaf, "thorax", 0.4, 0.02)
    add_tube(parts, "abdomen", "thorax", (0.0, y + L * 0.10, L * 0.06), (0.0, y + L * 0.08, -L * 0.42), L * 0.06, leaf, "abdomen", 0.4, 0.02)
    # Leaf-like tegmina: three tapering plates plus a midrib.
    for sign, side in ((-1.0, "l"), (1.0, "r")):
        add_box(parts, f"tegmen_{side}_base", "thorax", sign * L * 0.02, sign * L * 0.28, y + L * 0.14, y + L * 0.18, L * 0.12, -L * 0.05, leaf, "tegmen", 0.48, 0.01)
        add_box(parts, f"tegmen_{side}_mid", f"tegmen_{side}_base", sign * L * 0.04, sign * L * 0.22, y + L * 0.15, y + L * 0.185, -L * 0.05, -L * 0.28, leaf, "tegmen", 0.48, 0.01)
        add_box(parts, f"tegmen_{side}_tip", f"tegmen_{side}_mid", sign * L * 0.06, sign * L * 0.14, y + L * 0.155, y + L * 0.18, -L * 0.28, -L * 0.48, pale, "tegmen", 0.5, 0.01)
        add_tube(parts, f"tegmen_{side}_midrib", f"tegmen_{side}_base", (sign * L * 0.12, y + L * 0.17, L * 0.08), (sign * L * 0.10, y + L * 0.17, -L * 0.42), L * 0.008, midrib, "tegmen_midrib", 0.4, 0.02)
    # Fore and mid legs planted, modest. Hind femur swollen.
    walking_pairs(parts, "thorax", y + L * 0.1, (L * 0.18, L * 0.06), L * 0.16, max(0.0002, L * 0.012), leaf, L * 0.012, L * 0.05, "walking_leg", prefix="fore")
    for sign, side in ((-1.0, "l"), (1.0, "r")):
        origin = (sign * L * 0.05, y + L * 0.12, -L * 0.08)
        knee = (sign * L * 0.16, y + L * 0.28, -L * 0.18)
        foot = (sign * L * 0.22, max(0.0002, L * 0.012), -L * 0.34)
        add_tube(parts, f"hind_{side}_coxa", "abdomen", origin, (sign * L * 0.08, y + L * 0.16, -L * 0.1), L * 0.016, leaf, "hind_coxa")
        add_tube(parts, f"hind_{side}_femur", f"hind_{side}_coxa", (sign * L * 0.08, y + L * 0.16, -L * 0.1), knee, L * 0.035, leaf, "hind_femur", 0.35, 0.03)
        add_tube(parts, f"hind_{side}_tibia", f"hind_{side}_femur", knee, foot, L * 0.012, pale, "hind_tibia")
        add_tube(parts, f"hind_{side}_tarsus", f"hind_{side}_tibia", foot, (foot[0] * 1.05, foot[1], foot[2] - L * 0.04), L * 0.008, pale, "hind_tarsus")
    return parts


def build_spider(body, span, kind):
    """Eight legs, pedipalps, spinnerets. kind is jewel, orb, or peacock."""
    parts = []
    L = body
    reach = span * 0.46
    if kind == "jewel":
        abd = (0.08, 0.08, 0.09)
        spot = (0.92, 0.82, 0.25)
        leg = (0.12, 0.12, 0.13)
        y_body = L * 0.55
        add_box(parts, "cephalothorax", None, -L * 0.28, L * 0.28, y_body, y_body + L * 0.35, L * 0.05, L * 0.55, (0.62, 0.14, 0.12), "cephalothorax", 0.35, 0.08)
        add_box(parts, "eye_l", "cephalothorax", -L * 0.22, -L * 0.06, y_body + L * 0.22, y_body + L * 0.40, L * 0.42, L * 0.62, (0.20, 0.72, 0.92), "compound_eye", 0.2, 0.2)
        add_box(parts, "eye_r", "cephalothorax", L * 0.06, L * 0.22, y_body + L * 0.22, y_body + L * 0.40, L * 0.42, L * 0.62, (0.20, 0.72, 0.92), "compound_eye", 0.2, 0.2)
        add_box(parts, "face_plate", "cephalothorax", -L * 0.24, L * 0.24, y_body + L * 0.02, y_body + L * 0.28, L * 0.50, L * 0.78, (0.16, 0.62, 0.90), "face_plate", 0.28, 0.12)
        add_cyl(parts, "abdomen", "cephalothorax", 0.0, -L * 0.25, y_body, y_body + L * 0.7, L * 0.42, L * 0.38, abd, "spined_abdomen", 0.28, 0.35)
        for index, (sx, sz) in enumerate(((1, 0.2), (-1, 0.2), (0.7, -1), (-0.7, -1), (0.2, 0.9), (-0.2, 0.9))):
            add_tube(
                parts, f"spine_{index}", "abdomen",
                (sx * L * 0.15, y_body + L * 0.35, -L * 0.25 + sz * L * 0.12),
                (sx * L * 0.55, y_body + L * 0.85, -L * 0.25 + sz * L * 0.45),
                L * 0.04, spot, "abdominal_spine", 0.3, 0.2,
            )
        for index, (sx, sz) in enumerate(((0.3, 0.1), (-0.25, -0.15), (0.05, -0.3))):
            add_box(
                parts, f"spot_{index}", "abdomen",
                sx * L - L * 0.08, sx * L + L * 0.08,
                y_body + L * 0.45, y_body + L * 0.62,
                -L * 0.25 + sz * L - L * 0.06, -L * 0.25 + sz * L + L * 0.06,
                spot, "jewel_spot", 0.22, 0.4,
            )
        leg_colors = [(leg, leg, leg, leg)] * 8
    elif kind == "orb":
        gold = (0.86, 0.62, 0.12)
        silver = (0.78, 0.8, 0.75)
        black = (0.1, 0.08, 0.06)
        y_body = L * 0.35
        add_box(parts, "cephalothorax", None, -L * 0.22, L * 0.22, y_body, y_body + L * 0.28, L * 0.15, L * 0.55, (0.16, 0.42, 0.86), "cephalothorax", 0.32, 0.15)
        add_box(parts, "abdomen", "cephalothorax", -L * 0.28, L * 0.28, y_body + L * 0.05, y_body + L * 0.55, -L * 0.85, L * 0.12, gold, "golden_abdomen", 0.3, 0.25)
        add_box(parts, "band_1", "abdomen", -L * 0.30, L * 0.30, y_body + L * 0.2, y_body + L * 0.32, -L * 0.15, -L * 0.02, (0.16, 0.42, 0.86), "silver_band", 0.25, 0.45)
        add_box(parts, "band_2", "abdomen", -L * 0.26, L * 0.26, y_body + L * 0.18, y_body + L * 0.30, -L * 0.42, -L * 0.30, silver, "silver_band", 0.25, 0.45)
        add_box(parts, "band_3", "abdomen", -L * 0.2, L * 0.2, y_body + L * 0.14, y_body + L * 0.26, -L * 0.7, -L * 0.58, silver, "silver_band", 0.25, 0.45)
        leg_colors = [(gold, black, gold, black)] * 8
        y_body = y_body + L * 0.05
    else:
        black = (0.08, 0.07, 0.08)
        blue = (0.1, 0.35, 0.85)
        red = (0.82, 0.12, 0.16)
        orange = (0.95, 0.45, 0.08)
        white = (0.92, 0.92, 0.88)
        y_body = L * 1.1
        add_box(parts, "cephalothorax", None, -L * 0.35, L * 0.35, y_body, y_body + L * 0.4, -L * 0.1, L * 0.55, black, "cephalothorax", 0.4, 0.05)
        add_box(parts, "abdomen", "cephalothorax", -L * 0.3, L * 0.3, y_body, y_body + L * 0.45, -L * 0.55, -L * 0.05, black, "opisthosoma", 0.35, 0.1)
        # Raised opisthosomal fan: blue field, red margin, orange spots.
        add_box(parts, "fan_lamina", "abdomen", -L * 1.35, L * 1.35, y_body + L * 0.3, y_body + L * 2.4, -L * 0.7, -L * 0.35, blue, "opisthosoma_fan", 0.18, 0.62)
        add_box(parts, "fan_margin_top", "fan_lamina", -L * 1.45, L * 1.45, y_body + L * 2.15, y_body + L * 2.55, -L * 0.78, -L * 0.28, red, "fan_margin", 0.3, 0.2)
        add_box(parts, "fan_margin_l", "fan_lamina", -L * 1.55, -L * 1.2, y_body + L * 0.4, y_body + L * 2.3, -L * 0.78, -L * 0.28, red, "fan_margin", 0.3, 0.2)
        add_box(parts, "fan_margin_r", "fan_lamina", L * 1.2, L * 1.55, y_body + L * 0.4, y_body + L * 2.3, -L * 0.78, -L * 0.28, red, "fan_margin", 0.3, 0.2)
        for index, x in enumerate((-0.7, 0.0, 0.7)):
            add_box(
                parts, f"fan_spot_{index}", "fan_lamina",
                L * x - L * 0.18, L * x + L * 0.18,
                y_body + L * 1.1, y_body + L * 1.55,
                -L * 0.62, -L * 0.4,
                orange, "fan_spot", 0.22, 0.4,
            )
        leg_colors = [(black, black, black, white)] * 8
        reach = max(reach, L * 1.8)
    # Eight radial legs. Peacock third pair is raised for the display.
    y_attach = L * 0.7 if kind != "peacock" else L * 1.25
    z_body = L * 0.2
    angles = [-2.6, -2.0, -1.25, -0.55, 0.55, 1.25, 2.0, 2.6]
    raised = {2, 5} if kind == "peacock" else set()
    palette = leg_colors if kind != "jewel" else [(leg_colors[0][0],) * 4] * 8
    if kind == "jewel":
        palette = []
        for leg_index in range(8):
            if leg_index in (0, 7):
                palette.append(((0.15, 0.62, 0.90),) * 4)
            else:
                palette.append(((0.12, 0.12, 0.13),) * 4)
    if kind == "orb":
        palette = [((0.86, 0.62, 0.12), (0.1, 0.08, 0.06), (0.86, 0.62, 0.12), (0.1, 0.08, 0.06))] * 8
    if kind == "peacock":
        palette = [((0.08, 0.07, 0.08), (0.08, 0.07, 0.08), (0.08, 0.07, 0.08), (0.92, 0.92, 0.88))] * 8
    parent = "cephalothorax"
    for index, ang in enumerate(angles):
        side = "l" if ang < 0 else "r"
        name = f"leg_{side}{index}"
        ox = math.sin(ang) * L * 0.22
        oz = z_body + math.cos(ang) * L * 0.12
        if index in raised:
            foot = (math.sin(ang) * reach * 0.7, y_attach + reach * 0.85, oz + math.cos(ang) * reach * 0.25)
            knee = reach * 0.35
        else:
            foot = (math.sin(ang) * reach, max(0.00015, L * 0.02), oz + math.cos(ang) * reach * 0.35)
            knee = reach * 0.18
        limb4(parts, name, parent, (ox, y_attach, oz), foot, palette[index][0], max(L * 0.035, span * 0.012), knee, "arachnid_leg", palette[index])
    # Pedipalps, short, forward of the face.
    for sign, side in ((-1.0, "l"), (1.0, "r")):
        add_tube(
            parts, f"pedipalp_{side}", "cephalothorax",
            (sign * L * 0.12, y_attach, z_body + L * 0.2),
            (sign * L * 0.22, y_attach * 0.7, z_body + L * 0.55),
            L * 0.03, (0.2, 0.16, 0.1), "pedipalp",
        )
    add_tube(parts, "spinneret_l", "abdomen", (-L * 0.08, y_attach * 0.8, -L * 0.45), (-L * 0.12, y_attach * 0.55, -L * 0.7), L * 0.02, (0.25, 0.2, 0.15), "spinneret")
    add_tube(parts, "spinneret_r", "abdomen", (L * 0.08, y_attach * 0.8, -L * 0.45), (L * 0.12, y_attach * 0.55, -L * 0.7), L * 0.02, (0.25, 0.2, 0.15), "spinneret")
    return parts


def build_yabby(body):
    """Common yabby. Ten limbs: two chelipeds plus eight walking legs, plus a tail fan."""
    parts = []
    L = body
    shell = (0.30, 0.42, 0.16)
    dark = (0.10, 0.08, 0.06)
    pale = (0.90, 0.42, 0.12)
    y = L * 0.16
    add_box(parts, "carapace", None, -L * 0.16, L * 0.16, y, y + L * 0.22, -L * 0.05, L * 0.42, shell, "carapace", 0.42, 0.04)
    add_box(parts, "rostrum", "carapace", -L * 0.04, L * 0.04, y + L * 0.12, y + L * 0.18, L * 0.40, L * 0.55, dark, "rostrum", 0.4, 0.03)
    add_tube(parts, "eye_stalk_l", "carapace", (-L * 0.08, y + L * 0.2, L * 0.38), (-L * 0.12, y + L * 0.3, L * 0.5), L * 0.015, shell, "eye_stalk")
    add_tube(parts, "eye_stalk_r", "carapace", (L * 0.08, y + L * 0.2, L * 0.38), (L * 0.12, y + L * 0.3, L * 0.5), L * 0.015, shell, "eye_stalk")
    add_box(parts, "eye_l", "eye_stalk_l", -L * 0.15, -L * 0.09, y + L * 0.28, y + L * 0.34, L * 0.48, L * 0.54, (0.05, 0.05, 0.05), "eye", 0.2, 0.1)
    add_box(parts, "eye_r", "eye_stalk_r", L * 0.09, L * 0.15, y + L * 0.28, y + L * 0.34, L * 0.48, L * 0.54, (0.05, 0.05, 0.05), "eye", 0.2, 0.1)
    parent = "carapace"
    z = -L * 0.05
    for index in range(4):
        nxt = z - L * 0.12
        key = f"pleon_{index}"
        add_box(parts, key, parent, -L * (0.14 - index * 0.012), L * (0.14 - index * 0.012), y, y + L * 0.14, nxt, z, shell if index % 2 == 0 else dark, "pleon", 0.4, 0.03)
        parent = key
        z = nxt
    add_box(parts, "telson", parent, -L * 0.08, L * 0.08, y + L * 0.02, y + L * 0.08, z - L * 0.16, z, pale, "tail_fan", 0.35, 0.05)
    add_box(parts, "uropod_l", parent, -L * 0.20, -L * 0.07, y + L * 0.02, y + L * 0.07, z - L * 0.17, z - L * 0.02, pale, "uropod", 0.35, 0.05)
    add_box(parts, "uropod_r", parent, L * 0.07, L * 0.20, y + L * 0.02, y + L * 0.07, z - L * 0.17, z - L * 0.02, pale, "uropod", 0.35, 0.05)
    add_box(parts, "uropod_l_outer", parent, -L * 0.34, -L * 0.16, y + L * 0.015, y + L * 0.06, z - L * 0.15, z - L * 0.01, pale, "uropod", 0.35, 0.05)
    add_box(parts, "uropod_r_outer", parent, L * 0.16, L * 0.34, y + L * 0.015, y + L * 0.06, z - L * 0.15, z - L * 0.01, pale, "uropod", 0.35, 0.05)
    add_tube(parts, "antenna_l", "carapace", (-L * 0.06, y + L * 0.16, L * 0.4), (-L * 0.18, y + L * 0.22, L * 0.95), L * 0.008, dark, "antenna")
    add_tube(parts, "antenna_r", "carapace", (L * 0.06, y + L * 0.16, L * 0.4), (L * 0.18, y + L * 0.22, L * 0.95), L * 0.008, dark, "antenna")
    # Chelipeds.
    for sign, side in ((-1.0, "l"), (1.0, "r")):
        origin = (sign * L * 0.12, y + L * 0.08, L * 0.28)
        elbow = (sign * L * 0.28, y + L * 0.1, L * 0.4)
        wrist = (sign * L * 0.38, y + L * 0.08, L * 0.55)
        add_tube(parts, f"chela_{side}_coxa", "carapace", origin, elbow, L * 0.03, shell, "cheliped")
        add_tube(parts, f"chela_{side}_merus", f"chela_{side}_coxa", elbow, wrist, L * 0.028, dark, "cheliped")
        add_box(parts, f"chela_{side}_palm", f"chela_{side}_merus", sign * L * 0.32, sign * L * 0.48, y + L * 0.04, y + L * 0.14, L * 0.5, L * 0.68, pale, "chela_palm", 0.38, 0.06)
        add_box(parts, f"chela_{side}_dactyl", f"chela_{side}_palm", sign * L * 0.36, sign * L * 0.44, y + L * 0.1, y + L * 0.16, L * 0.66, L * 0.86, dark, "chela_dactyl", 0.36, 0.05)
        add_box(parts, f"chela_{side}_polex", f"chela_{side}_palm", sign * L * 0.36, sign * L * 0.44, y + L * 0.02, y + L * 0.07, L * 0.66, L * 0.84, shell, "chela_polex", 0.36, 0.05)
    walking_pairs(
        parts, "carapace", y + L * 0.06,
        (L * 0.22, L * 0.1, -L * 0.02, -L * 0.12),
        L * 0.28, max(0.0004, L * 0.015), shell, L * 0.016, L * 0.06, "pereopod", prefix="pereopod",
    )
    return parts


def build_mud_crab(width):
    """Broad mud crab. Carapace wider than long. Two serrated chelae. Last legs are paddles."""
    parts = []
    W = width
    shell = (0.16, 0.32, 0.16)
    dark = (0.1, 0.16, 0.1)
    claw = (0.22, 0.28, 0.14)
    y = W * 0.08
    add_box(parts, "carapace", None, -W * 0.5, W * 0.5, y + W * 0.06, y + W * 0.2, -W * 0.28, W * 0.32, shell, "carapace", 0.4, 0.05)
    # Serrated front margin.
    for index in range(-4, 5):
        x = index * W * 0.08
        add_box(parts, f"serration_{index+4}", "carapace", x - W * 0.02, x + W * 0.02, y + W * 0.12, y + W * 0.18, W * 0.3, W * 0.36, dark, "carapace_serration", 0.42, 0.03)
    add_tube(parts, "eye_stalk_l", "carapace", (-W * 0.12, y + W * 0.18, W * 0.26), (-W * 0.16, y + W * 0.26, W * 0.36), W * 0.012, shell, "eye_stalk")
    add_tube(parts, "eye_stalk_r", "carapace", (W * 0.12, y + W * 0.18, W * 0.26), (W * 0.16, y + W * 0.26, W * 0.36), W * 0.012, shell, "eye_stalk")
    add_box(parts, "eye_l", "eye_stalk_l", -W * 0.19, -W * 0.13, y + W * 0.24, y + W * 0.29, W * 0.34, W * 0.39, (0.05, 0.05, 0.04), "eye", 0.2, 0.08)
    add_box(parts, "eye_r", "eye_stalk_r", W * 0.13, W * 0.19, y + W * 0.24, y + W * 0.29, W * 0.34, W * 0.39, (0.05, 0.05, 0.04), "eye", 0.2, 0.08)
    # Asymmetric chelae. Crusher slightly larger on the right.
    for sign, side, scale in ((-1.0, "l", 0.85), (1.0, "r", 1.1)):
        origin = (sign * W * 0.28, y + W * 0.08, W * 0.12)
        elbow = (sign * W * 0.48, y + W * 0.1, W * 0.22)
        add_tube(parts, f"chela_{side}_coxa", "carapace", origin, elbow, W * 0.03 * scale, claw, "cheliped")
        add_box(
            parts, f"chela_{side}_palm", f"chela_{side}_coxa",
            sign * W * 0.42, sign * W * (0.42 + 0.22 * scale),
            y + W * 0.04, y + W * (0.04 + 0.16 * scale),
            W * 0.18, W * (0.18 + 0.2 * scale),
            claw, "chela_palm", 0.38, 0.06,
        )
        add_box(
            parts, f"chela_{side}_dactyl", f"chela_{side}_palm",
            sign * W * 0.5, sign * W * (0.5 + 0.08 * scale),
            y + W * 0.12, y + W * (0.12 + 0.07 * scale),
            W * 0.34, W * (0.34 + 0.2 * scale),
            dark, "chela_dactyl", 0.36, 0.04,
        )
        add_box(
            parts, f"chela_{side}_polex", f"chela_{side}_palm",
            sign * W * 0.5, sign * W * (0.5 + 0.08 * scale),
            y + W * 0.04, y + W * 0.1,
            W * 0.34, W * (0.34 + 0.18 * scale),
            shell, "chela_polex", 0.36, 0.04,
        )
    # Three pointed walking pairs plus paddle pair.
    for index, z_off in enumerate((W * 0.12, 0.0, -W * 0.12)):
        for sign, side in ((-1.0, "l"), (1.0, "r")):
            origin = (sign * W * 0.36, y + W * 0.08, z_off)
            foot = (sign * W * 0.72, max(0.0004, W * 0.01), z_off - W * 0.08)
            limb4(parts, f"pereopod_{side}{index}", "carapace", origin, foot, shell, W * 0.016, W * 0.05, "pereopod")
    for sign, side in ((-1.0, "l"), (1.0, "r")):
        origin = (sign * W * 0.3, y + W * 0.07, -W * 0.2)
        knee = (sign * W * 0.48, y + W * 0.08, -W * 0.32)
        add_tube(parts, f"paddle_{side}_merus", "carapace", origin, knee, W * 0.018, shell, "paddle_leg")
        add_box(
            parts, f"paddle_{side}_tarsus", f"paddle_{side}_merus",
            sign * W * 0.42, sign * W * 0.62,
            y + W * 0.03, y + W * 0.1,
            -W * 0.48, -W * 0.28,
            pale_blue(shell), "swimming_paddle", 0.32, 0.08,
        )
    return parts


def pale_blue(shell):
    return (min(1.0, shell[0] + 0.25), min(1.0, shell[1] + 0.2), min(1.0, shell[2] + 0.15))


def _part_cloud(part):
    return [tuple(pt) for ring in sections_for(part) for pt in ring]


def _closest_pair(child, parent):
    best = None
    for c in child:
        for q in parent:
            dist2 = (c[0] - q[0]) ** 2 + (c[1] - q[1]) ** 2 + (c[2] - q[2]) ** 2
            if best is None or dist2 < best[0]:
                best = (dist2, c, q)
    return best


def socket_carapace(parts, goal=0.002):
    """Sink serrations and basal limb joints onto the carapace vertex cloud.

    Tubes move only at the proximal end so the next segment stays coupled.
    """
    parent = next(part for part in parts if part[0] == "carapace")
    parent_pts = _part_cloud(parent)
    sunk = []
    for part in parts:
        if part[1] != "carapace":
            sunk.append(part)
            continue
        for _ in range(12):
            hit = _closest_pair(_part_cloud(part), parent_pts)
            dist = hit[0] ** 0.5
            if dist <= goal:
                break
            scale = 1.0 - (goal / dist)
            src, dst = hit[1], hit[2]
            shift = tuple((dst[i] - src[i]) * scale for i in range(3))
            if part[2] == "box":
                x0, x1, y0, y1, z0, z1 = part[3]
                geom = (
                    x0 + shift[0], x1 + shift[0],
                    y0 + shift[1], y1 + shift[1],
                    z0 + shift[2], z1 + shift[2],
                )
            else:
                x0, y0, z0, x1, y1, z1, hu, hs = part[3]
                geom = (x0 + shift[0], y0 + shift[1], z0 + shift[2], x1, y1, z1, hu, hs)
            part = (part[0], part[1], part[2], geom, *part[4:])
        sunk.append(part)
    return sunk


def count_keys(parts, needle: str) -> int:
    return sum(1 for part in parts if needle in part[0])


def validate_parts(slug: str, parts: list, expect_tarsi: int) -> None:
    keys = [part[0] for part in parts]
    if len(keys) != len(set(keys)):
        raise RuntimeError(f"{slug} has duplicate part keys")
    known = set()
    for key, parent, *_rest in parts:
        if parent and parent not in known:
            raise RuntimeError(f"{slug} part {key} parent {parent} is missing or forward-referenced")
        known.add(key)
    tarsi = count_keys(parts, "tarsus")
    # Chela dactyls count as the distal limb of the cheliped when no tarsus is named.
    dactyls = count_keys(parts, "dactyl")
    distal = tarsi + dactyls
    if slug.startswith("cherax") or slug.startswith("scylla"):
        if dactyls < 2:
            raise RuntimeError(f"{slug} needs two chela dactyls, found {dactyls}")
        if distal < 10:
            raise RuntimeError(f"{slug} distal limbs {distal} < 10")
    elif distal < expect_tarsi:
        raise RuntimeError(f"{slug} tarsi/dactyls {distal} < {expect_tarsi}")
    low = min(part_bounds(part)[2] for part in parts)
    if low < -0.002:
        raise RuntimeError(f"{slug} dips below ground at y={low}")


CATALOG = [
    {
        "slug": "diplacodes-bipunctata",
        "title": "Diplacodes bipunctata (Wandering Percher)",
        "plan": "spread",
        "colors": ((0.86, 0.16, 0.08), (0.72, 0.18, 0.1), (0.78, 0.82, 0.8), (0.12, 0.1, 0.1), (0.7, 0.22, 0.12)),
        "expect_tarsi": 6,
        "wings": 4,
        "body_plan": "hexapod",
        "thin_film_nm": 160.0,
        "hz": (180.0, 360.0),
        "lat": -35.30,
        "lon": 149.10,
        "elev": 560.0,
        "clips": ["RestPerchWingsOpen", "PondPatrolHover", "IndependentWingPhase", "HexapodTripodStep"],
        "triggers": ["trigger_pond_patrol_hover", "trigger_proximity_yield", "trigger_inspect_specimen", "trigger_burrow_or_creek_retreat"],
        "morphs": ["AbdomenRespirationPulse", "WingPhaseOffset"],
        "blurb": "Small red libellulid. Four open wings with dark pterostigma spots, six planted legs, and a tapered red abdomen. Adult body about 30 mm.",
    },
    {
        "slug": "anax-papuensis",
        "title": "Anax papuensis (Australian Emperor)",
        "plan": "spread",
        "colors": ((0.12, 0.28, 0.55), (0.18, 0.48, 0.22), (0.84, 0.86, 0.72), (0.85, 0.7, 0.15), (0.2, 0.45, 0.28)),
        "expect_tarsi": 6,
        "wings": 4,
        "body_plan": "hexapod",
        "thin_film_nm": 140.0,
        "hz": (90.0, 180.0),
        "lat": -37.82,
        "lon": 144.98,
        "elev": 20.0,
        "clips": ["RestPerchWingsOpen", "PondPatrolHover", "IndependentWingPhase", "HexapodTripodStep"],
        "triggers": ["trigger_pond_patrol_hover", "trigger_proximity_yield", "trigger_inspect_specimen", "trigger_burrow_or_creek_retreat"],
        "morphs": ["AbdomenRespirationPulse", "WingPhaseOffset"],
        "blurb": "Large aeshnid. Green thorax, blue-black abdomen, four broad clear wings with a warm leading edge. Adult body about 70 mm and wingspan about 110 mm.",
    },
    {
        "slug": "austrolestes-annulosus",
        "title": "Austrolestes annulosus (Blue Ringtail)",
        "plan": "fold",
        "colors": ((0.15, 0.38, 0.78), (0.08, 0.1, 0.14), (0.7, 0.78, 0.82)),
        "expect_tarsi": 6,
        "wings": 4,
        "body_plan": "hexapod",
        "thin_film_nm": 180.0,
        "hz": (220.0, 440.0),
        "lat": -36.10,
        "lon": 146.90,
        "elev": 140.0,
        "clips": ["RestWingsFolded", "PondPatrolHover", "RingedAbdomenPulse", "HexapodTripodStep"],
        "triggers": ["trigger_pond_patrol_hover", "trigger_proximity_yield", "trigger_inspect_specimen", "trigger_burrow_or_creek_retreat"],
        "morphs": ["AbdomenRespirationPulse", "WingFoldTogether"],
        "blurb": "Slender lestid damselfly. Metallic blue and black abdominal rings. Four wings held together along the abdomen, unlike the open dragonfly posture.",
    },
    {
        "slug": "archimantis-latistyla",
        "title": "Archimantis latistyla (Large Brown Mantis)",
        "plan": "mantis",
        "expect_tarsi": 6,
        "wings": 2,
        "body_plan": "hexapod",
        "thin_film_nm": 0.0,
        "hz": (140.0, 280.0),
        "lat": -33.87,
        "lon": 151.21,
        "elev": 15.0,
        "clips": ["RestAlert", "RaptorialForelegFold", "WalkOnMidAndHindLegs", "NonviolentYield"],
        "triggers": ["trigger_nonviolent_alert_retreat", "trigger_proximity_yield", "trigger_inspect_specimen", "trigger_pond_patrol_hover"],
        "morphs": ["AbdomenRespirationPulse", "RaptorialFemurFlex"],
        "blurb": "Elongate tan mantid. Triangular head, long prothorax, and folded raptorial forelegs with femoral teeth. Four walking legs meet the ground. Peaceful yield only.",
    },
    {
        "slug": "caedicia-simplex",
        "title": "Caedicia simplex (Garden Katydid)",
        "plan": "katydid",
        "expect_tarsi": 6,
        "wings": 2,
        "body_plan": "hexapod",
        "thin_film_nm": 0.0,
        "hz": (4200.0, 5600.0),
        "lat": -28.80,
        "lon": 153.30,
        "elev": 25.0,
        "clips": ["RestLeafStill", "TegminaStridulate", "HindFemurReady", "HexapodTripodStep"],
        "triggers": ["trigger_tegmina_stridulate", "trigger_proximity_yield", "trigger_inspect_specimen", "trigger_burrow_or_creek_retreat"],
        "morphs": ["AbdomenRespirationPulse", "TegminaRub"],
        "blurb": "Leaf-green tettigoniid. Broad tapering tegmina with midribs, thread antennae, and swollen hind femora. Stridulation is a soft acoustic cue, not a threat.",
    },
    {
        "slug": "austracantha-minax",
        "title": "Austracantha minax (Jewel Spider)",
        "plan": "jewel",
        "expect_tarsi": 8,
        "wings": 0,
        "body_plan": "arachnid",
        "thin_film_nm": 320.0,
        "hz": (800.0, 1200.0),
        "lat": -35.30,
        "lon": 149.13,
        "elev": 570.0,
        "clips": ["RestOnEightLegs", "OrbStance", "PedipalpTap", "SpinneretSettle"],
        "triggers": ["trigger_orb_web_alight", "trigger_proximity_yield", "trigger_inspect_specimen", "trigger_burrow_or_creek_retreat"],
        "morphs": ["AbdomenRespirationPulse", "SpineSheen"],
        "blurb": "Spiny black orb-weaver. Six pale abdominal spines, yellow jewel spots, eight legs, pedipalps, and spinnerets. Body about 8 mm.",
    },
    {
        "slug": "trichonephila-edulis",
        "title": "Trichonephila edulis (Australian Golden Orb-weaver)",
        "plan": "orb",
        "expect_tarsi": 8,
        "wings": 0,
        "body_plan": "arachnid",
        "thin_film_nm": 40.0,
        "hz": (300.0, 700.0),
        "lat": -26.40,
        "lon": 153.09,
        "elev": 10.0,
        "clips": ["RestOnEightLegs", "LongLegStep", "PedipalpTap", "SpinneretSettle"],
        "triggers": ["trigger_orb_web_alight", "trigger_proximity_yield", "trigger_inspect_specimen", "trigger_burrow_or_creek_retreat"],
        "morphs": ["AbdomenRespirationPulse", "LegBandFlex"],
        "blurb": "Golden female orb-weaver. Elongate gold abdomen with silver transverse bands and long black-and-gold legs. Eight legs plus pedipalps and spinnerets.",
    },
    {
        "slug": "maratus-volans",
        "title": "Maratus volans (Peacock Spider)",
        "plan": "peacock",
        "expect_tarsi": 8,
        "wings": 0,
        "body_plan": "arachnid",
        "thin_film_nm": 480.0,
        "hz": (1500.0, 2400.0),
        "lat": -32.05,
        "lon": 115.75,
        "elev": 20.0,
        "clips": ["RestOnEightLegs", "PeacockOpisthosomaFanDance", "RaisedThirdLegWave", "PedipalpTap"],
        "triggers": ["trigger_peacock_courtship_fan", "trigger_proximity_yield", "trigger_inspect_specimen", "trigger_burrow_or_creek_retreat"],
        "morphs": ["AbdomenRespirationPulse", "FanSpread"],
        "blurb": "Tiny salticid. Raised blue opisthosomal fan with a red margin and orange spots. Third legs lifted with pale tips. Courtship display is non-violent.",
    },
    {
        "slug": "cherax-destructor",
        "title": "Cherax destructor (Common Yabby)",
        "plan": "yabby",
        "expect_tarsi": 8,
        "wings": 0,
        "body_plan": "decapod",
        "thin_film_nm": 0.0,
        "hz": (120.0, 240.0),
        "lat": -35.50,
        "lon": 148.80,
        "elev": 620.0,
        "clips": ["RestOnSubstrate", "ChelipedOpenClose", "TailFanSwim", "CreekRetreat"],
        "triggers": ["trigger_burrow_or_creek_retreat", "trigger_cheliped_open_close", "trigger_proximity_yield", "trigger_inspect_specimen"],
        "morphs": ["AbdomenRespirationPulse", "TailFanSpread"],
        "blurb": "Olive-brown parastacid. Carapace, four pleon segments, telson and paired uropods, two chelipeds, and eight walking legs. Adult body about 120 mm.",
    },
    {
        "slug": "scylla-serrata",
        "title": "Scylla serrata (Giant Mud Crab)",
        "plan": "crab",
        "expect_tarsi": 6,
        "wings": 0,
        "body_plan": "decapod",
        "thin_film_nm": 0.0,
        "hz": (80.0, 160.0),
        "lat": -16.90,
        "lon": 145.75,
        "elev": 2.0,
        "clips": ["RestOnSubstrate", "ChelipedOpenClose", "PaddleSwim", "CreekRetreat"],
        "triggers": ["trigger_burrow_or_creek_retreat", "trigger_cheliped_open_close", "trigger_proximity_yield", "trigger_inspect_specimen"],
        "morphs": ["AbdomenRespirationPulse", "ChelaGape"],
        "blurb": "Broad olive portunid. Serrated carapace wider than long, asymmetric chelae, six pointed walking legs, and a rear pair of swimming paddles. Carapace width about 180 mm.",
    },
]


def lift_to_ground(parts: list) -> list:
    """Shift authored parts so the lowest bounding corner sits on y = 0."""
    low = min(part_bounds(part)[2] for part in parts)
    if abs(low) < 1e-8:
        return parts
    shift = -low
    lifted = []
    for key, parent, kind, geom, rgb, rough, metal, semantic in parts:
        if kind == "box":
            x0, x1, y0, y1, z0, z1 = geom
            geom = (x0, x1, y0 + shift, y1 + shift, z0, z1)
        elif kind == "cyl":
            cx, cz, y0, y1, r0, r1 = geom
            geom = (cx, cz, y0 + shift, y1 + shift, r0, r1)
        else:
            x0, y0, z0, x1, y1, z1, hu, hs = geom
            geom = (x0, y0 + shift, z0, x1, y1 + shift, z1, hu, hs)
        lifted.append((key, parent, kind, geom, rgb, rough, metal, semantic))
    return lifted


def build_model(spec: dict) -> dict:
    trait = load_trait(spec["slug"])
    body, span, mass = dims_of(trait)
    plan = spec["plan"]
    if plan == "spread":
        parts = build_spread_odonate(body, span, spec["colors"])
    elif plan == "fold":
        parts = build_folded_damselfly(body, span, spec["colors"])
    elif plan == "mantis":
        parts = build_mantis(body)
    elif plan == "katydid":
        parts = build_katydid(body)
    elif plan in {"jewel", "orb", "peacock"}:
        parts = build_spider(body, span, plan)
    elif plan == "yabby":
        parts = build_yabby(body)
    elif plan == "crab":
        parts = build_mud_crab(span)
    else:
        raise RuntimeError(plan)
    parts = lift_to_ground(parts)
    if plan == "crab":
        parts = socket_carapace(parts)
        parts = lift_to_ground(parts)
    validate_parts(spec["slug"], parts, spec["expect_tarsi"])
    if spec["wings"]:
        wings = count_keys(parts, "wing") + count_keys(parts, "tegmen")
        if spec["plan"] == "spread" and count_keys(parts, "forewing") + count_keys(parts, "hindwing") < 8:
            # four membranes plus four stigmas share those prefixes
            membranes = sum(1 for part in parts if part[0] in {"forewing_l", "forewing_r", "hindwing_l", "hindwing_r"})
            if membranes != 4:
                raise RuntimeError(f"{spec['slug']} wing membranes {membranes}")
        if spec["plan"] == "fold":
            membranes = sum(1 for part in parts if part[0] in {"forewing_l", "forewing_r", "hindwing_l", "hindwing_r"})
            if membranes != 4:
                raise RuntimeError(f"{spec['slug']} folded wings {membranes}")
        if wings < spec["wings"]:
            raise RuntimeError(f"{spec['slug']} wing-like parts {wings}")
    names = trait["identifiers"]["ala_namematching"]
    joints = []
    index = {part[0]: i for i, part in enumerate(parts)}
    share = max(mass / max(len(parts), 1), 1e-8)
    for part in parts:
        key = part[0]
        parent = part[1]
        swing = 0.75 if any(token in key for token in ("femur", "tibia", "tarsus", "coxa", "wing", "fan", "chela", "uropod", "paddle", "tegmen")) else 0.28
        joints.append((key, None if parent is None else index[parent], swing, bone_len(part), share))
    tint = parts[0][4]
    return {
        "slug": spec["slug"],
        "title": spec["title"],
        "scientific": trait["scientific_name"],
        "vernacular": trait["vernacular_en"],
        "family": names.get("family") or "",
        "order": names.get("order") or "",
        "blurb": spec["blurb"],
        "parts": parts,
        "joints": joints,
        "mass": mass,
        "body_m": body,
        "span_m": span,
        "tint": tint,
        "seed": 18000 + sum(ord(ch) for ch in spec["slug"]),
        "thin_film_nm": spec["thin_film_nm"],
        "body_plan": spec["body_plan"],
        "hz": spec["hz"],
        "lat": spec["lat"],
        "lon": spec["lon"],
        "elev": spec["elev"],
        "clips": spec["clips"],
        "triggers": spec["triggers"],
        "morphs": spec["morphs"],
        "limb_note": spec["body_plan"],
    }


def vibe_vec(values) -> str:
    return "[" + ",".join(n(v) for v in values) + "]"


def emit_vibe(model: dict) -> str:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    aabb_min, aabb_max = model_aabb(model)
    length = max(0.002, aabb_max[2] - aabb_min[2])
    width = max(0.002, aabb_max[0] - aabb_min[0])
    height = max(0.002, aabb_max[1] - aabb_min[1])
    lines = [
        f"// {model['title']}",
        f"// TW-18 biosphere arthropod. body_plan={model['body_plan']}. Basal tarsal or dactyl contact y=0. +Y up, +Z forward.",
        "// Articulated sweep parts: head, thorax or cephalothorax, abdomen, limb segments, wings or fan or chelae.",
        'requires [capability("capability.invoke")];',
        "",
    ]
    for part in model["parts"]:
        key = part[0]
        secs = sections_for(part)
        body = "[" + ",".join("[" + ",".join(vibe_vec(p) for p in ring) + "]" for ring in secs) + "]"
        lines.append(
            f'let m_{key} = capability.invoke("hypermedia.manifold.loft", {{sections:{body},interpolation:"cubic",samples:2,caps:true}});'
        )
    part_bits = []
    for part in model["parts"]:
        key, parent, _kind, _geom, rgb, rough, metal, semantic = part
        parent_txt = f',parent:"{parent}"' if parent else ""
        color = vibe_vec([rgb[0], rgb[1], rgb[2], 1.0])
        part_bits.append(
            "{"
            f'key:"{key}"{parent_txt},mesh:m_{key},semantic_id:"UBERON:0000026#{key}",'
            f"color:{color},roughness:{n(rough)},metallic:{n(metal)},shading:\"smooth\""
            "}"
        )
    lines.append(
        'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", '
        f'{{title:"{model["title"]}",parts:[{",".join(part_bits)}]}});'
    )
    lines.append("let frame_mesh = assembly.mesh;")
    tint = model["tint"]
    lines += [
        'let gait = capability.invoke("qualia.biosphere.step_arthropod_gait_and_cuticle_emf", {',
        f'    body_plan: "{model["body_plan"]}", gait_cycle: 0.35, stride_length_m: {n(max(0.001, model["body_m"] * 0.35))},',
        f'    step_height_m: {n(max(0.0003, model["body_m"] * 0.08))}, thorax_elevation_m: {n(max(0.0004, height * 0.4))},',
        f'    upper_length_m: {n(max(0.0005, model["span_m"] * 0.2))}, lower_length_m: {n(max(0.0004, model["span_m"] * 0.16))},',
        "    substrate_height_m: 0.0, terrain_normal: [0.0, 1.0, 0.0],",
        f'    thin_film_thickness_nm: {n(max(40.0, model["thin_film_nm"]))}, chitin_ior: 1.56, melanin_absorption: 0.35,',
        "    micro_setae_roughness: 0.28, view_dir: [0.2, 0.5, 0.8], joint_angle_rad: 0.45",
        "});",
        'let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", { mesh: frame_mesh, iterations: 4 });',
        'let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", { mesh: frame_mesh, uvs: unwrapped.uvs });',
        'let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {',
        f"    side: 256, seed: {int(model['seed'])}, tint: [{n(tint[0])},{n(tint[1])},{n(tint[2])}], contrast: 0.22, relief: 0.002,",
        f"    bands: [10, 3], band_strength: 0.16, roughness: 0.34, metallic: {n(0.15 if model['thin_film_nm'] else 0.02)}",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", '
        f"base_color: [{n(tint[0])},{n(tint[1])},{n(tint[2])}],",
        "    roughness: 0.32, metallic: 0.020000, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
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
            f"swing_twist_rad:[0.3500,0.3500,-{n(swing)},{n(swing)}],"
            f"solver_regime:{0 if parent is None else 1},bone_length_m:{n(bone)},"
            f"segment_mass_kg:{nmass(mass)},epistemic_tier:1,confidence_q8:230"
            "}"
        )
    lines.append(
        'let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {'
        f"source: pbr_base, joints: [{','.join(joint_bits)}]}});"
    )
    bind_bits = []
    for part, joint in zip(model["parts"], model["joints"]):
        name = joint[0]
        cx, cy, cz = centroid(part)
        bind_bits.append(
            "{"
            f'iri:"{entity}#{name}",world_position_m:[{n(cx)},{n(max(0.0, cy))},{n(cz)}],'
            "world_rotor_wxyz:[1.0,0.0,0.0,0.0]"
            "}"
        )
    lines.append(f"let rig_binds = [{','.join(bind_bits)}];")
    falloff = max(0.002, model["body_m"] * 0.35)
    lines += [
        'let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#{model["joints"][0][0]}", context_iri: "{entity}"',
        "});",
    ]
    morph_bits = []
    delta = max(0.00005, model["body_m"] * 0.02)
    for morph_index, morph in enumerate(model["morphs"]):
        sign = 1.0 if morph_index == 0 else -1.0
        morph_bits.append(
            "{"
            f'iri:"{entity}#morph_{morph}",deltas:[{{vertex:{morph_index},position_m:[0.0,{n(sign * delta)},0.0]}},'
            f"{{vertex:{morph_index + 1},position_m:[0.0,{n(sign * delta * 0.4)},{n(delta * 0.3)}]}}]"
            "}"
        )
    lines += [
        'let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#{model["joints"][0][0]}", context_iri: "{entity}",',
        f"    morph_targets: [{','.join(morph_bits)}]",
        "});",
        'let pheno_nymph = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        "    source: base_skin.mesh, steps: 2, step_s: 0.01, mass_kg: 0.05, rest_height_m: 0.005,",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.0001, initial_spring_velocity_m_s: 0.0",
        "});",
        'let pheno_adult = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        "    source: base_skin.mesh, steps: 2, step_s: 0.01, mass_kg: 0.06, rest_height_m: 0.005,",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.00012, initial_spring_velocity_m_s: 0.0",
        "});",
    ]
    afford_bits = []
    anchor = model["joints"][min(2, len(model["joints"]) - 1)][0]
    for trigger in model["triggers"]:
        afford_bits.append(
            "{"
            f'action_iri:"{entity}#{trigger}",anchor_joint_iri:"{entity}#{anchor}",'
            'capability_iri:"https://ecopunk.org/ontology/biosphere#ArthropodAffordance",'
            f'topic_iri:"https://ecopunk.org/topic/{trigger}",category:"biological"'
            "}"
        )
    lines += [
        'let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {',
        "    source: skl2.container_10d,",
        f'    taxon_iri: "{entity}",',
        "    envelope: {",
        "        length_m: [0.000050, 1.500000],",
        "        width_m: [0.000050, 1.500000],",
        "        height_m: [0.000050, 1.500000],",
        "        mass_kg: [0.000000001, 5.000000]",
        "    },",
        f"    frame_mass_kg: {nmass(model['mass'])},",
        "    phenotypes: [",
        f"        {{ mesh: base_skin.mesh, mass_kg: {nmass(model['mass'])} }},",
        f"        {{ mesh: pheno_nymph.mesh, mass_kg: {nmass(model['mass'] * 0.4)} }},",
        f"        {{ mesh: pheno_adult.mesh, mass_kg: {nmass(model['mass'])} }}",
        "    ],",
        "    mode_count: 2,",
        f"    affordances: [{','.join(afford_bits)}],",
        "    developmental_keyframes: [",
        "        { age_days: 1.0, stage: 0, crown_scale: 0.2, trunk_scale: 0.2, lai_multiplier: 0.1 },",
        "        { age_days: 40.0, stage: 1, crown_scale: 0.55, trunk_scale: 0.55, lai_multiplier: 0.4 },",
        "        { age_days: 120.0, stage: 2, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 }",
        "    ]",
        "});",
        'let ethogram = capability.invoke("qualia.twin.evaluate_ethogram_and_entity_affordance", {',
        "    entity: {",
        f'        iri: "{entity}",',
        f'        taxon_or_system_iri: "{entity}",',
        '        origin: "darwinian_taxon",',
        '        kind: "asset",',
        '        sensitivity: "public",',
        "        commons_visible: true,",
        "        affordances: [{",
        f'            iri: "{entity}#trigger_inspect_specimen",',
        '            name: "inspect_specimen",',
        '            description: "Open the public specimen card",',
        '            category: "sensing"',
        "        }]",
        "    },",
        '    event: { kind: "inspect" },',
        '    observer: { status: "public", caller_iri: "https://ecopunk.org/entity/observer/natural-person" },',
        "    export_ai_tools: true",
        "});",
        'let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {',
        "    source: base_skin.mesh,",
        f'    geometry_iri: "{entity}#gtop",',
        '    metric_regime: "Euclidean",',
        "    graphs: [{",
        f'        graph_iri: "{entity}#socket_tarsus_contact_socket_gaze_socket_display",',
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
            f'name:"{clip}",start_time:{n(index * 0.2)},end_time:{n(1.2 + index * 0.1)},weight:1.0,'
            'blend_mode:"replace",start_val:[0.0,0.0,0.0],end_val:[0.0,'
            f"{n(0.04 + index * 0.01)},0.0],transition:\"sine\""
            "}"
        )
    scale = max(model["body_m"], 0.01)
    lines += [
        'let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {',
        "    bodies: [",
        f'        {{ id: "datum", position: [0.0, {n(scale * 0.2)}, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(scale * 0.3)}, inv_mass: 0.0 }},',
        f'        {{ id: "body", position: [0.0, {n(scale * 0.5)}, {n(scale * 0.2)}], velocity: [0.0, 0.0, 0.01], radius: {n(scale * 0.2)}, inv_mass: 2.0 }}',
        "    ],",
        "    area_override: { bounds_min: [-2.0, -0.5, -2.0], bounds_max: [2.0, 2.0, 2.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.3, wind: [0.2, 0.0, 0.05] },",
        "    dt: 0.016, steps: 3, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.5",
        "});",
        'let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.0, 0.0] },",
        f"        {{ time: 0.4, value: [0.0, {n(scale * 0.05)}, 0.0] }},",
        "        { time: 1.0, value: [0.0, 0.0, 0.0] }",
        "    ],",
        '    fps: 24, duration: 1.0, easing: "smoothstep", property: "rotation"',
        "});",
        'let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {',
        f"    root: [0.0, {n(scale * 0.2)}, 0.0], target: [{n(scale * 0.3)}, 0.0, {n(scale * 0.2)}], pole: [0.0, {n(scale * 0.4)}, 0.1],",
        f"    upper_length: {n(scale * 0.25)}, lower_length: {n(scale * 0.22)}",
        "});",
        'let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {',
        "    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],",
        "    curr_position: [0.0, 0.0005, 0.001], curr_rotation: [0.0, 0.02, 0.0, 0.9998], alpha: 0.5, teleport: false",
        "});",
        'let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 900, max_error: 0.004 });',
        'let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 280, max_error: 0.01 });',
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
        'let substrate_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {',
        f"    origin_lat_lon: [{n(model['lat'])}, {n(model['lon'])}], base_elevation_m: {n(model['elev'])}, grid_side: 16, record_mode: \"strata\",",
        "    strokes: [",
        '        { op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.2, falloff: "gaussian" }',
        "    ]",
        "});",
        'let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {',
        f"    origin: [{n(-scale)}, 0.0, {n(-scale)}], voxel_size: {n(max(0.004, scale * 0.35))}, grid_dims: [3, 3, 3], epoch_s: 1554076800.0,",
        "    sources: [{",
        f"        position: [0.0, {n(height * 0.5)}, 0.0], e_amplitude: [6.0, 3.0, 4.0],",
        f"        wavelength_nm: {n(520.0 if not model['thin_film_nm'] else model['thin_film_nm'] + 80.0)}, phase: 0.1, stokes: [0.12, 0.02, 0.04]",
        "    }],",
        f'    constitutive: {{ epsilon_r: 8.0, mu_r: 1.0, conductivity_s_per_m: 0.2, model: "chitin_cuticle_bioelectric", label: "{slug} cuticle emf" }}',
        "});",
        'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", { emf: field_emf, axis: "y", slice_index: 1, width: 128, height: 128, exposure: 0.8 });',
        'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", { image: spectral_slice });',
        f'let tone_low = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][0])}, sample_rate: 48000, frames: 2400, amplitude: 0.16 }});',
        f'let tone_high = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][1])}, sample_rate: 48000, frames: 1800, amplitude: 0.08 }});',
        'let tone_filtered = capability.invoke("hypermedia.acoustics.filter_biquad", { audio: tone_low, mode: "bandpass", cutoff_hz: '
        + n(model["hz"][0])
        + ", q: 1.4, gain_db: 0.0 });",
        'let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {',
        "    tracks: [",
        "        { audio: tone_filtered, gain: 0.7, offset_seconds: 0.0, fade_in_seconds: 0.01, fade_out_seconds: 0.04 },",
        "        { audio: tone_high, gain: 0.35, offset_seconds: 0.02, fade_in_seconds: 0.0, fade_out_seconds: 0.03 }",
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
        '    { key: "lods/lod0.10d", resource: skinned.container_10d },',
        '    { key: "lods/lod1.10d", resource: lod1_10d },',
        '    { key: "lods/lod2.10d", resource: lod2_10d },',
        '    { key: "lods/impostor.10d", resource: impostor.asset },',
        f'    {{ key: "{slug}-gtop.q42", resource: gtop_res.gtop }},',
        f'    {{ key: "{slug}-substrate.m64", resource: substrate_m64 }},',
        f'    {{ key: "{slug}-field.emf", resource: field_emf }},',
        f'    {{ key: "{slug}-call.qac", resource: cue_qac }},',
        '    { key: "actuation.vbc", resource: vbc },',
        '    { key: "pelage-albedo.png", resource: surface_pbr_set.colour },',
        '    { key: "pelage-normal.png", resource: surface_pbr_set.normal },',
        '    { key: "pelage-orm.png", resource: surface_pbr_set.orm },',
        '    { key: "spectral-slice.png", resource: spectral_slice_png },',
        '    { key: "turnaround.png", resource: assembly.turntable_png },',
        '    { key: "blueprint.svg", resource: assembly.blueprint_svg }',
        "] };",
        "",
    ]
    # gait, ethogram, and absm are invoked for the sealed chain; reference them so the source stays live.
    lines.append("let _chain_used = [gait, ethogram, xpbd_state, nla_eval, kf_track, ik_chain, motor_fti];")
    lines.append("")
    return "\n".join(lines) + "\n"


def emit_actuation(model: dict) -> str:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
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
        grounded_datum_y_m: terrain_y,
        mechanism_state: "rest_alert",
        body_plan: "{model["body_plan"]}",
        epoch_year: clamp(epoch_year, 2013.0, 2026.0),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, wind_ms: f64) {{
    let two_pi = 6.283185307179586;
    let breath = 0.5 + 0.5 * math.sin(two_pi * 0.8 * time_s);
    let gait = clamp(speed_ms / 0.4, 0.0, 1.0);
    let wing_or_fan = 0.5 + 0.5 * math.sin(two_pi * 6.0 * time_s);
    return {{
        morph_abdomen_pulse: breath,
        clip_weight_rest: 1.0 - gait,
        clip_weight_active: gait,
        display_phase: wing_or_fan,
        wind_ms: clamp(wind_ms, 0.0, 12.0)
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let near_actor = if distance_m < 30.0 {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        proximity_wake: near_actor,
        named_triggers: "{triggers}",
        yield_or_retreat: near_actor,
        non_violent: true
    }};
}}

pure fn on_macro(macro_id: f64, season_01: f64) {{
    return {{
        macro_id: macro_id,
        season_01: clamp(season_01, 0.0, 1.0),
        phenology_blend: clamp(season_01, 0.0, 1.0)
    }};
}}

pure fn summarize_observation(satiety_01: f64, visitors: f64) {{
    return {{
        entity_iri: "{entity}",
        asset_class: "fauna",
        load_01: clamp(satiety_01, 0.0, 1.0),
        visitor_count: visitors,
        summary: "{slug} {model["body_plan"]} grounded at y=0; triggers {triggers}"
    }};
}}

let sample_spawn = on_spawn(0.0, 2024.0);
let sample_tick = on_tick(0.05, 0.4, 0.6);
let sample_trigger = on_trigger(1.0, 8.0);
let sample_macro = on_macro(1.0, 0.6);
let sample_summary = summarize_observation(0.5, 1.0);
"""


def emit_ontology(model: dict) -> dict[str, str]:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    title = model["title"]
    index = f"""@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .

<{entity}> a eco:ArthropodSpecimen ;
    dct:title "{title}" ;
    eco:primaryTaxon <{entity}#taxon> .
"""
    taxon = f"""@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .
@prefix dwc: <http://rs.tdwg.org/dwc/terms/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}> a eco:ArthropodSpecimen ;
    dct:title "{title}" ;
    dwc:scientificName "{model["scientific"]}" ;
    dwc:vernacularName "{model["vernacular"]}" ;
    dwc:order "{model["order"]}" ;
    dwc:family "{model["family"]}" ;
    eco:bodyPlan "{model["body_plan"]}" ;
    eco:bodyLengthM "{model["body_m"]}"^^xsd:decimal ;
    eco:spanM "{model["span_m"]}"^^xsd:decimal ;
    eco:adultMassKg "{model["mass"]}"^^xsd:decimal ;
    eco:groundContact "tarsus_or_dactyl_y_0" ;
    eco:nonViolent true ;
    eco:hasSocket <{entity}#socket_tarsus_contact> ;
    eco:hasSocket <{entity}#socket_gaze> ;
    eco:hasSocket <{entity}#socket_display> .
"""
    shapes = f"""@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}#SpecimenShape> a sh:NodeShape ;
    sh:targetNode <{entity}> ;
    sh:property [ sh:path eco:bodyLengthM ; sh:minCount 1 ; sh:datatype xsd:decimal ] ;
    sh:property [ sh:path eco:bodyPlan ; sh:minCount 1 ] ;
    sh:property [ sh:path eco:groundContact ; sh:minCount 1 ] .
"""
    return {
        "index.n3": index,
        "taxon.n3": taxon,
        "shapes.shacl.ttl": shapes,
        "custodianship-charter.n3": scaffold.render_custodianship_charter_n3(slug, "biosphere", title),
    }


def emit_plenum(model: dict) -> dict:
    plenum = scaffold.render_plenum_manifest(
        model["slug"], "biosphere", "fauna", model["title"], mass_kg=model["mass"], joint_count=len(model["joints"])
    )
    aabb_min, aabb_max = model_aabb(model)
    span = max(aabb_max[i] - aabb_min[i] for i in range(3))
    plenum["spatial_topology"]["aabb_min_m"] = aabb_min
    plenum["spatial_topology"]["aabb_max_m"] = aabb_max
    plenum["spatial_topology"]["bounding_sphere_m"] = round(max(span * 0.75, 0.01), 5)
    clips = {}
    for clip in model["clips"]:
        clips[clip] = {"duration_s": 1.2, "looping": True, "stride_m": round(model["body_m"] * 0.4, 5)}
    plenum["kinematics_animation"]["state_graph"] = {"default_clip": model["clips"][0], "clips": clips}
    plenum["kinematics_animation"]["rig"]["section"] = "SKL2"
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(model["joints"])
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": 28.0, "kind": "fauna_trigger"} for name in model["triggers"]
    ]
    plenum["interactions_affordances"]["smart_object_slots"] = [
        {"affordance_iri": "ecopunk:TarsusContact", "id": "socket_tarsus_contact", "max_concurrent": 10},
        {"affordance_iri": "ecopunk:GazeOrigin", "id": "socket_gaze", "max_concurrent": 2},
        {"affordance_iri": "ecopunk:DisplayFanOrWing", "id": "socket_display", "max_concurrent": 4},
        {"affordance_iri": "ecopunk:InspectableSpecimen", "id": "socket_inspect", "max_concurrent": 4},
    ]
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["entry"] = f"dist/{model['slug']}-call.qac"
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["id"] = "cue.call"
    plenum["physics_matter"]["dynamics"]["mass_kg"] = model["mass"]
    return plenum


def emit_readme(model: dict) -> str:
    return f"""# {model["title"]}

Standalone biosphere model (`{model["slug"]}`), one species, one directory.

{model["blurb"]}

Family {model["family"]}, order {model["order"]}. Empirical rigging size is the adult midpoint in the public trait cache (body {model["body_m"]} m, span {model["span_m"]} m, mass {model["mass"]} kg). Authored geometric interpretation for articulation, not a measured scan.

Basal contact on y = 0.0 m, +Y up, +Z forward. Limb segments are separate lofted parts (coxa, femur, tibia, tarsus, and chelae or wings where the species has them) so the SKL2 rig can fold them.

Custodianship stays with natural persons and community stewards under human rights, human dignity, human agency, moral rights, selfhood, and the Permissive Commons. License: CC-BY-NC-ND-4.0.

Copyright (c) 2026 Timothy Charles Holborn.
"""


def emit_manifest(model: dict) -> str:
    return scaffold.render_manifest_yaml(model["slug"], "biosphere", model["title"])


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
    (root / "source").mkdir(parents=True, exist_ok=True)
    (root / "ontology").mkdir(parents=True, exist_ok=True)
    (root / "dossier").mkdir(parents=True, exist_ok=True)
    (root / "source" / f"{slug}.vibe").write_text(emit_vibe(model), encoding="utf-8")
    (root / "source" / "actuation.vibe").write_text(emit_actuation(model), encoding="utf-8")
    for name, text in emit_ontology(model).items():
        (root / "ontology" / name).write_text(text, encoding="utf-8")
    (root / "plenum-manifest.json").write_text(json.dumps(emit_plenum(model), indent=2) + "\n", encoding="utf-8")
    claims = scaffold.render_claims(slug, PACKET)
    claims["title"] = model["title"]
    claims["body_plan"] = model["body_plan"]
    (root / "dossier" / "claims.json").write_text(json.dumps(claims, indent=2) + "\n", encoding="utf-8")
    (root / "manifest.q42.yaml").write_text(emit_manifest(model), encoding="utf-8")
    (root / "README.md").write_text(emit_readme(model), encoding="utf-8")
    (root / ".gitignore").write_text("target/\n*.tmp\n*.log\n.synth/\n__pycache__/\n", encoding="utf-8")
    project = {
        "schema": "synth.project/v2",
        "name": slug,
        "domain": "biosphere",
        "work_packet": PACKET,
        "entity_iri": f"https://ecopunk.org/entity/taxa/{slug}",
        "entry_source": f"source/{slug}.vibe",
        "actuation_source": "source/actuation.vibe",
        "manifest": "manifest.q42.yaml",
        "license": "CC-BY-NC-ND-4.0",
    }
    (root / "synth.project.json").write_text(json.dumps(project, indent=2) + "\n", encoding="utf-8")
    return root


def run_cmd(args: list[str], timeout: int) -> None:
    print(">", " ".join(str(a) for a in args), flush=True)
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
            rel = path.relative_to(export_dir)
            target = dist / rel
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
    run_cmd([str(SYNTH), "preview", "--asset", str(asset), "--out", str(out)], timeout=240)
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
    receipt = previews / "review-receipt.json"
    if not receipt.is_file():
        receipt.write_text(
            json.dumps({"slug": slug, "work_packet": PACKET, "generator_preview": True}, indent=2) + "\n",
            encoding="utf-8",
        )
    else:
        doc = json.loads(receipt.read_text(encoding="utf-8"))
        doc["work_packet"] = PACKET
        doc["slug"] = slug
        doc["inspected_by_generator"] = False
        receipt.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")


def produce_model(model: dict) -> None:
    slug = model["slug"]
    root = write_sources(model)
    stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
    run_dir = RUNS / f"tw18-{slug}-{stamp}"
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
        timeout=480,
    )
    install_export(model, export_dir, hmc)
    hmc_size = (root / "dist" / f"{slug}.hmc").stat().st_size
    print(f"hmc_bytes {hmc_size}", flush=True)
    if hmc_size >= 24 * 1024 * 1024:
        raise RuntimeError(f"{slug}.hmc is {hmc_size} bytes; cap is under 24 MiB")
    compile_q42(model, run_dir)
    preview_model(model, run_dir)
    print(f"installed {root}")


def selected_models(only: str) -> list[dict]:
    wanted = {item.strip() for item in only.split(",") if item.strip()}
    models = []
    for spec in CATALOG:
        if wanted and spec["slug"] not in wanted:
            continue
        models.append(build_model(spec))
    if wanted and len(models) != len(wanted):
        raise SystemExit("unknown slug in --only")
    if not wanted and len(models) != 10:
        raise SystemExit("catalog is not 10 species")
    return models


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-18 odonate, arachnid, and crustacean repositories")
    parser.add_argument("--only", default="")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    if not args.sources_only and not SYNTH.is_file():
        print(f"missing {SYNTH}")
        return 1
    models = selected_models(args.only)
    failures = []
    for model in models:
        print(f"== {model['slug']} parts={len(model['parts'])} joints={len(model['joints'])}", flush=True)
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
