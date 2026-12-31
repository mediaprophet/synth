#!/usr/bin/env python3
"""TW-24: twenty standalone Australian reptile, frog, and native-fish repositories.

Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

One living species per directory under C:\\github\\eco-intent. The generator
script stays here. Produce/preview staging is create-only under
C:\\github\\synth\\target-prod\\runs. Does not commit.

Snakes and the estuarine crocodile use a non-violent safe-distance yield.
No strike, lunge, or harm clip is authored.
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
from organic_loft_kit import (  # noqa: E402
    carapace_ring,
    ellipse_ring,
    frame_tangent,
    scalloped_ring,
    superellipse_ring,
)

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
ECO = Path(r"C:\github\eco-intent")
PACKET = "TW-24"
TRAITS = HERE / "trait-cache"


def n(value: float) -> str:
    text = f"{float(value):.6f}"
    if text == "-0.000000":
        return "0.000000"
    return text


def _box(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "box", geom, rgb, rough, metal, semantic)


def _tube(key, parent, geom, rgb, rough, metal, semantic):
    return (key, parent, "tube", geom, rgb, rough, metal, semantic)


def _span(a, b, minimum):
    lo, hi = (a, b) if a <= b else (b, a)
    if hi - lo < minimum:
        hi = lo + minimum
    return lo, hi


def add_box(parts, key, parent, xa, xb, ya, yb, za, zb, rgb, semantic, rough=0.62, metal=0.02):
    x0, x1 = _span(xa, xb, 0.0002)
    y0, y1 = _span(ya, yb, 0.00015)
    z0, z1 = _span(za, zb, 0.0002)
    parts.append(_box(key, parent, (x0, x1, y0, y1, z0, z1), rgb, rough, metal, semantic))


def add_tube(parts, key, parent, a, b, radius, rgb, semantic, rough=0.58, metal=0.02):
    ax, ay, az = a
    bx, by, bz = b
    dx, dy, dz = bx - ax, by - ay, bz - az
    length = math.sqrt(dx * dx + dy * dy + dz * dz)
    if length < 0.0005:
        bz = az + 0.0005
    rad = max(0.00012, float(radius))
    parts.append(_tube(key, parent, (ax, ay, az, bx, by, bz, rad, rad * 0.86), rgb, rough, metal, semantic))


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


def _tube_rings(geom) -> list:
    x0, y0, z0, x1, y1, z1, hu, hs, sx, sy, sz, bx, by, bz = _tube_frame(geom)
    rings = []
    for i in range(3):
        t = i / 2.0
        cx = x0 + (x1 - x0) * t
        cy = y0 + (y1 - y0) * t
        cz = z0 + (z1 - z0) * t
        taper = 1.0 - 0.08 * t
        ring = []
        for k in range(8):
            ang = 2.0 * math.pi * k / 8.0
            su = math.cos(ang) * taper
            sb = math.sin(ang) * taper
            ring.append(
                [
                    cx + su * hs * sx + sb * hu * bx,
                    cy + su * hs * sy + sb * hu * by,
                    cz + su * hs * sz + sb * hu * bz,
                ]
            )
        rings.append(ring)
    return rings


RING_K = 20
STATIONS = 5
LOFT_SAMPLES = 2


def density_for(nparts: int) -> tuple[int, int]:
    """Stay under the produce scratch ceiling (~4100 station-points) and above 10k tris."""
    for stations, k in ((5, 20), (5, 18), (4, 20), (4, 18), (4, 16), (3, 20), (3, 18), (3, 16)):
        if nparts * stations * k <= 4080 and 4.5 * nparts * (stations - 1) * k >= 10800:
            return stations, k
    return 3, 16


def apply_density(stations: int, k: int) -> None:
    global RING_K, STATIONS
    STATIONS = int(stations)
    RING_K = int(k)


def use_density(nparts: int) -> tuple[int, int]:
    stations, k = density_for(nparts)
    apply_density(stations, k)
    return stations, k


def _scales(n: int, shape: str) -> tuple[float, ...]:
    def sample(fn):
        if n <= 1:
            return (max(0.08, min(1.0, fn(0.5))),)
        return tuple(max(0.08, min(1.0, fn(i / (n - 1)))) for i in range(n))

    if shape == "eye":
        return sample(lambda t: 0.4 + 0.6 * math.sin(math.pi * t))
    if shape == "taper":
        return sample(lambda t: 1.0 - 0.84 * (t ** 1.15))
    if shape == "fin":
        return sample(lambda t: 0.14 + 0.86 * math.sin(math.pi * (t ** 0.85)))
    if shape == "point":
        return sample(lambda t: 1.0 - 0.86 * (t ** 1.3))
    if shape == "disc":
        return sample(lambda t: 0.22 + 0.78 * math.sin(math.pi * min(1.0, t)))
    if shape == "flat":
        return sample(lambda t: 0.88 + 0.12 * math.sin(math.pi * t))
    if shape == "link":
        return sample(lambda t: 1.0)
    if shape == "seated":
        # Narrow only on the proximal ring so the root can touch a parent vertex. The rest stays full.
        return sample(lambda t: 0.18 + 0.82 * min(1.0, t * 4.0))
    if shape == "full":
        return sample(lambda t: 1.0)
    return sample(lambda t: 0.68 + 0.32 * math.sin(math.pi * t))
# Proximal rings grow by 20% so the child collar overlaps the parent joint (15%..25%).
COLLAR = 1.20
_NO_COLLAR = {
    "toe",
    "claw",
    "digit",
    "foot",
    "manus",
    "ventral_scute",
    "axial_vertebra",
    "link",
    "seated",
    "socket",
    "pupil",
    "plastron",
    "pelvic_fin",
    "interdigital_web",
    "fin_ray",
}


def _ring_at(center, tangent, rx, ry, kind, amplitude, lobes, exponent):
    _t, normal, binormal = frame_tangent(tangent)
    rx = max(0.00025, abs(rx))
    ry = max(0.00025, abs(ry))
    if kind == "scallop":
        return scalloped_ring(center, normal, binormal, rx, ry, RING_K, lobes=lobes, amplitude=amplitude)
    if kind == "carapace":
        return carapace_ring(center, normal, binormal, rx, ry, RING_K)
    if kind == "superellipse":
        return superellipse_ring(center, normal, binormal, rx, ry, RING_K, exponent=exponent)
    return ellipse_ring(center, normal, binormal, rx, ry, RING_K)


def _sweep(centers, rx0, ry0, tangent, profile, kind, amplitude, lobes, exponent, collar):
    sections = []
    steps = len(profile) - 1
    for i, scale in enumerate(profile):
        t = i / steps
        c0, c1 = centers
        center = (
            c0[0] + (c1[0] - c0[0]) * t,
            c0[1] + (c1[1] - c0[1]) * t,
            c0[2] + (c1[2] - c0[2]) * t,
        )
        rx = rx0 * scale
        ry = ry0 * scale
        if collar and i == 0:
            rx *= COLLAR
            ry *= COLLAR
        sections.append(_ring_at(center, tangent, rx, ry, kind, amplitude, lobes, exponent))
    return sections


def _frill_disc_sections(geom):
    """Circular pleated umbrella in the XY plane. Not a rectangular wall or a diamond."""
    x0, x1, y0, y1, z0, z1 = geom
    cx = (x0 + x1) * 0.5
    cy = (y0 + y1) * 0.5
    cz = (z0 + z1) * 0.5
    radius = 0.90 * min((x1 - x0) * 0.5, (y1 - y0) * 0.5)
    thick = max(0.004, min(z1 - z0, radius * 0.08))
    tangent = (0.0, 0.0, 1.0)
    _t, normal, binormal = frame_tangent(tangent)
    # k=24 and 8 lobes samples both crest and trough. A 10-lobe wave on ~18
    # points aliases into the diamond the old rectangular frill already was.
    sections = []
    # Inner stations share vertices with the neck tube. Outer stations carry the pleated margin.
    for i, scale in enumerate((0.07, 0.18, 0.40, 0.70, 0.90, 1.0)):
        amp = 0.02 + 0.06 * scale
        center = (cx, cy, cz + (i / 5.0 - 0.5) * thick)
        rx = max(0.0035, radius * scale)
        sections.append(scalloped_ring(center, normal, binormal, rx, rx, 24, lobes=8, amplitude=amp))
    return sections


def _tube_organic_sections(geom, semantic):
    x0, y0, z0, x1, y1, z1, hu, hs = geom
    tangent = (x1 - x0, y1 - y0, z1 - z0)
    if abs(tangent[0]) + abs(tangent[1]) + abs(tangent[2]) < 1e-5:
        tangent = (0.0, 0.0, 0.001)
    kind = "ellipse"
    amplitude = 0.045
    lobes = 6
    shape = "body"
    if semantic == "eye":
        shape = "eye"
    elif semantic in {"axial_vertebra", "link"}:
        shape = "link"
    elif semantic == "seated":
        shape = "seated"
    elif semantic == "socket":
        shape = "full"
    elif semantic == "pupil":
        shape = "eye"
    elif semantic in {"tongue", "gape"}:
        shape = "taper"
        kind = "superellipse"
    elif semantic in {"toe", "digit", "claw"}:
        shape = "taper"
    elif semantic == "fin_ray":
        kind = "scallop"
        amplitude = 0.08
        lobes = 5
        shape = "taper"
    profile = _scales(STATIONS, shape)
    return _sweep(
        ((x0, y0, z0), (x1, y1, z1)),
        abs(hu),
        abs(hs),
        tangent,
        profile,
        kind,
        amplitude,
        lobes,
        2.5,
        semantic not in _NO_COLLAR,
    )


def _box_organic_sections(geom, semantic, key):
    if key == "frill_membrane" or semantic == "frill_membrane":
        return _frill_disc_sections(geom)
    x0, x1, y0, y1, z0, z1 = geom
    dx, dy, dz = max(1e-4, x1 - x0), max(1e-4, y1 - y0), max(1e-4, z1 - z0)
    cx, cy, cz = (x0 + x1) * 0.5, (y0 + y1) * 0.5, (z0 + z1) * 0.5
    kind = "ellipse"
    amplitude = 0.06
    lobes = 6
    exponent = 2.6
    shape = "body"
    force = "x" if dx >= dy and dx >= dz else ("y" if dy >= dz else "z")
    if semantic in {"dorsal_fin", "anal_fin", "caudal_fin", "caudal_lobe"}:
        force = "z" if dz >= dy else "y"
        kind = "scallop"
        amplitude = 0.16
        lobes = 5
        shape = "fin"
    elif semantic in {"front_flipper", "rear_flipper"}:
        force = "x"
        kind = "ellipse"
        shape = "taper"
    elif semantic in {"carapace", "carapace_dome"}:
        force = "z"
        kind = "carapace"
        shape = "body"
    elif semantic == "plastron":
        force = "z"
        kind = "superellipse"
        exponent = 3.1
        shape = "flat"
    elif semantic in {"vertebral_scute", "keel_scale", "osteoderm", "dorsal_crest", "dorsal_wart", "casque"}:
        force = "y"
        kind = "scallop"
        amplitude = 0.12
        lobes = 6
        shape = "point"
    elif semantic in {"dorsal_stripe", "head_bar", "lateral_stripe"}:
        force = "z"
        shape = "flat"
    elif semantic == "ventral_scute":
        force = "z"
        kind = "superellipse"
        exponent = 3.0
        shape = "flat"
    elif semantic in {"snout", "cranium", "mandible"}:
        force = "z"
        kind = "superellipse"
        exponent = 2.8
        shape = "taper"
    elif semantic == "operculum":
        force = "x"
        kind = "scallop"
        amplitude = 0.1
        lobes = 7
        shape = "body"
    elif semantic in {"interdigital_web", "frill_spot"}:
        force = "z" if dz >= dx else "x"
        kind = "scallop"
        amplitude = 0.12
        lobes = 5
        shape = "flat"
    profile = _scales(STATIONS, shape)
    if semantic in {"dorsal_stripe", "head_bar"}:
        dy *= 0.55
    if force == "x":
        start, end = x0, x1
        if semantic in {"front_flipper", "rear_flipper"} and abs(x0) > abs(x1):
            start, end = x1, x0
        # Sweep +X: rx is vertical (Y), ry is depth (Z).
        rx0, ry0 = dy * 0.5, dz * 0.5
        centers = ((start, cy, cz), (end, cy, cz))
        tangent = (1.0 if end >= start else -1.0, 0.0, 0.0)
    elif force == "y":
        # Sweep +Y: rx is depth (Z), ry is width (X).
        rx0, ry0 = dz * 0.5, dx * 0.5
        centers = ((cx, y0, cz), (cx, y1, cz))
        tangent = (0.0, 1.0, 0.0)
    else:
        # Sweep +Z: rx is vertical (Y), ry is width (X).
        rx0, ry0 = dy * 0.5, dx * 0.5
        centers = ((cx, cy, z0), (cx, cy, z1))
        tangent = (0.0, 0.0, 1.0)
    return _sweep(
        centers,
        rx0,
        ry0,
        tangent,
        profile,
        kind,
        amplitude,
        lobes,
        exponent,
        semantic not in _NO_COLLAR,
    )


def sections_for(part) -> list:
    kind = part[2]
    geom = part[3]
    semantic = part[7]
    key = part[0]
    if kind == "box":
        sections = _box_organic_sections(geom, semantic, key)
    else:
        sections = _tube_organic_sections(geom, semantic)
    if len(sections) < 3 or any(len(ring) < 16 or len(ring) > 24 for ring in sections):
        raise RuntimeError(f"{key} organic loft is not a 16..24-point multi-station ring")
    return sections


def part_bounds(part):
    kind = part[2]
    geom = part[3]
    if kind == "box":
        x0, x1, y0, y1, z0, z1 = geom
        return (x0, x1, y0, y1, z0, z1)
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


def visual_low(part) -> float:
    kind = part[2]
    geom = part[3]
    if kind == "box":
        return float(geom[2])
    _x0, y0, _z0, _x1, y1, _z1, hu, hs = geom
    return min(y0, y1) - max(abs(hu), abs(hs))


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


def lift_to_ground(parts: list) -> list:
    low = min(visual_low(part) for part in parts)
    if abs(low) < 1e-9:
        return parts
    shift = -low
    lifted = []
    for key, parent, kind, geom, rgb, rough, metal, semantic in parts:
        if kind == "box":
            x0, x1, y0, y1, z0, z1 = geom
            geom = (x0, x1, y0 + shift, y1 + shift, z0, z1)
        else:
            x0, y0, z0, x1, y1, z1, hu, hs = geom
            geom = (x0, y0 + shift, z0, x1, y1 + shift, z1, hu, hs)
        lifted.append((key, parent, kind, geom, rgb, rough, metal, semantic))
    return lifted


def col(colors, key, fallback):
    value = colors.get(key, fallback)
    return tuple(value)


def add_eyes(parts, parent, center, radius, color, gap, iris=None, pupil=None):
    # Default cyan irises stay far from earth and leaf hues. Frill lizards pass amber-gold instead.
    if iris is None:
        iris = (0.12, 0.78, 0.92)
    radius = radius * 1.45
    for side, sign in (("l", -1.0), ("r", 1.0)):
        inner = (center[0] + sign * gap, center[1], center[2])
        outer = (inner[0] + sign * radius * 1.15, inner[1] + radius * 0.12, inner[2] + radius * 0.15)
        add_tube(parts, f"eye_{side}", parent, inner, outer, radius, iris, "eye", 0.18, 0.08)
        if pupil is None:
            continue
        add_tube(
            parts,
            f"pupil_{side}",
            f"eye_{side}",
            outer,
            (outer[0] + sign * radius * 0.35, outer[1], outer[2] + radius * 0.2),
            radius * 0.38,
            pupil,
            "pupil",
            0.12,
            0.04,
        )


def add_sprawl_limb(parts, side, kind, parent, hip, foot, radius, color):
    """kind is hind or fore. Hind toes are the named ground contact.

    The proximal bone uses the seated profile: a narrow root on the hip point, full girth after it.
    """
    sign = -1.0 if side == "l" else 1.0
    femur_r = max(radius, 0.0002)
    tibia_r = femur_r * 0.72
    foot_r = femur_r * 0.48
    hx, hy, hz = hip
    fx, _fy, fz = foot
    knee = (
        hx + (fx - hx) * 0.62,
        max(hy * 0.48, tibia_r + foot_r),
        hz + (fz - hz) * 0.42,
    )
    foot_pt = (fx, foot_r, fz)
    tibia_end = (fx, max(foot_r, tibia_r), fz - (0.01 if kind == "hind" else -0.004))
    if kind == "hind":
        upper, lower, paw = f"femur_{side}", f"tibia_{side}", f"foot_{side}"
    else:
        upper, lower, paw = f"humerus_{side}", f"radius_{side}", f"manus_{side}"
    add_tube(parts, upper, parent, (hx, hy, hz), knee, femur_r, color, "seated", 0.6, 0.02)
    add_tube(parts, lower, upper, knee, tibia_end, tibia_r, color, lower, 0.58, 0.02)
    add_tube(parts, paw, lower, tibia_end, foot_pt, foot_r, color, paw, 0.55, 0.02)
    toe_r = max(0.00012, foot_r * 0.72)
    toe_y = toe_r
    forward = foot_r * 2.4 + 0.004
    mid = (foot_pt[0], toe_y, foot_pt[2] + forward)
    inner = (foot_pt[0] - sign * forward * 0.45, toe_y, foot_pt[2] + forward * 0.72)
    outer = (foot_pt[0] + sign * forward * 0.45, toe_y, foot_pt[2] + forward * 0.72)
    if kind == "hind":
        add_tube(parts, f"toe_mid_{side}", paw, foot_pt, mid, toe_r, color, "toe", 0.5, 0.03)
        add_tube(parts, f"toe_inner_{side}", paw, foot_pt, inner, toe_r * 0.8, color, "toe", 0.5, 0.03)
        add_tube(parts, f"toe_outer_{side}", paw, foot_pt, outer, toe_r * 0.8, color, "toe", 0.5, 0.03)
        add_tube(
            parts,
            f"claw_{side}",
            f"toe_mid_{side}",
            mid,
            (mid[0], toe_y, mid[2] + forward * 0.35),
            toe_r * 0.45,
            (0.08, 0.07, 0.06),
            "claw",
            0.32,
            0.08,
        )
    else:
        add_tube(parts, f"digit_mid_{side}", paw, foot_pt, mid, toe_r, color, "digit", 0.5, 0.03)
        add_tube(parts, f"digit_inner_{side}", paw, foot_pt, inner, toe_r * 0.8, color, "digit", 0.5, 0.03)
        add_tube(parts, f"digit_outer_{side}", paw, foot_pt, outer, toe_r * 0.8, color, "digit", 0.5, 0.03)


def build_lizard(length, svl, colors, kind):
    S = svl
    tail_len = max(length - svl, S * 0.12)
    profile = {
        "water_dragon": dict(girth=0.145, clear=0.42, leg_x=0.34, leg_z=0.16, tail_n=8, taper=0.16, crest=True),
        "blue_tongue": dict(girth=0.20, clear=0.28, leg_x=0.22, leg_z=0.08, tail_n=5, taper=0.42, crest=False),
        "shingleback": dict(girth=0.30, clear=0.16, leg_x=0.16, leg_z=0.05, tail_n=3, taper=0.88, crest=False),
        "cunningham": dict(girth=0.18, clear=0.22, leg_x=0.20, leg_z=0.07, tail_n=6, taper=0.34, crest=False),
        "boyd": dict(girth=0.15, clear=0.36, leg_x=0.30, leg_z=0.12, tail_n=8, taper=0.12, crest=False),
        "frill": dict(girth=0.125, clear=4.8, leg_x=0.58, leg_z=0.24, tail_n=8, taper=0.14, crest=False),
    }[kind]
    girth = profile["girth"] * S
    clearance = profile["clear"] * girth
    body_y = girth + clearance
    parts = []
    body = col(colors, "body", (0.3, 0.3, 0.2))
    belly = col(colors, "belly", (0.75, 0.7, 0.5))
    limb = col(colors, "limb", body)
    add_tube(parts, "pelvis", None, (0.0, body_y, -S * 0.02), (0.0, body_y, S * 0.36), girth, body, "trunk_pelvis", 0.66, 0.02)
    add_tube(
        parts,
        "abdomen",
        "pelvis",
        (0.0, body_y, S * 0.36),
        (0.0, body_y * 0.98, S * 0.66),
        girth * 0.9,
        body,
        "abdomen",
        0.64,
        0.02,
    )
    add_tube(
        parts,
        "belly_keel",
        "pelvis",
        (0.0, max(girth * 0.55, body_y - girth * 0.35), S * 0.02),
        (0.0, max(girth * 0.5, body_y - girth * 0.3), S * 0.62),
        girth * 0.72,
        (0.93, 0.93, 0.9),
        "belly",
        0.5,
        0.02,
    )
    n0 = (0.0, body_y * 0.98, S * 0.66)
    n1 = (0.0, body_y * 1.05, S * 0.76)
    n2 = (0.0, body_y * 1.12, S * 0.86)
    n3 = (0.0, body_y * 1.08, S * 0.94)
    head_r = girth * (1.05 if kind == "shingleback" else 0.85 if kind == "blue_tongue" else 0.55)
    if kind == "frill":
        head_r = girth * 0.62
    if kind in {"blue_tongue", "shingleback"}:
        # Abdomen end ring is the tapered 0.68 scale. Step the neck up to the skull
        # by less than the 15 mm contiguity budget so every joint ring actually meets.
        step = 0.011
        base = girth * 0.60
        neck_r = base
        add_tube(parts, "cervical_01", "abdomen", n0, n1, base, body, "link", 0.6, 0.02)
        add_tube(parts, "cervical_02", "cervical_01", n1, n2, base + step, body, "link", 0.6, 0.02)
        add_tube(parts, "cervical_03", "cervical_02", n2, n3, base + 2.0 * step, body, "link", 0.58, 0.02)
        head_r = min(head_r, base + 3.0 * step)
        snout = (0.0, n3[1] - head_r * 0.1, S * (1.16 if kind == "blue_tongue" else 1.08))
        add_tube(parts, "cranium", "cervical_03", n3, snout, head_r, col(colors, "head", body), "link", 0.5, 0.03)
    else:
        neck_r = girth * 0.55
        add_tube(parts, "cervical_01", "abdomen", n0, n1, neck_r, body, "cervical_vertebra", 0.6, 0.02)
        add_tube(parts, "cervical_02", "cervical_01", n1, n2, neck_r * 0.9, body, "cervical_vertebra", 0.6, 0.02)
        add_tube(parts, "cervical_03", "cervical_02", n2, n3, neck_r * 0.82, body, "cervical_vertebra", 0.58, 0.02)
        snout = (0.0, n3[1] - head_r * 0.1, S * (1.16 if kind == "blue_tongue" else 1.08))
        add_tube(parts, "cranium", "cervical_03", n3, snout, head_r, col(colors, "head", body), "cranium", 0.5, 0.03)
    jaw = (snout[0], snout[1] - head_r * 0.65, snout[2] - head_r * 0.2)
    jaw_tip = (snout[0], jaw[1] - head_r * 0.05, snout[2] + head_r * 0.35)
    add_tube(parts, "mandible", "cranium", jaw, jaw_tip, head_r * 0.38, col(colors, "head", body), "mandible", 0.48, 0.03)
    if kind in {"blue_tongue", "shingleback"}:
        tongue_c = col(colors, "tongue", (0.08, 0.18, 0.72))
        t0 = (0.0, jaw[1] + head_r * 0.15, snout[2] * 0.98)
        t1 = (0.0, jaw[1] - head_r * 0.05, snout[2] + head_r * (1.15 if kind == "blue_tongue" else 0.55))
        add_tube(parts, "tongue", "mandible", t0, t1, head_r * (0.42 if kind == "blue_tongue" else 0.34), tongue_c, "tongue", 0.22, 0.04)
    if kind == "frill":
        add_eyes(
            parts, "cranium",
            (0.0, snout[1] + head_r * 0.25, snout[2] - head_r * 0.15),
            head_r * 0.28, (0.86, 0.55, 0.08), head_r * 0.35,
            iris=(0.86, 0.55, 0.08), pupil=(0.03, 0.02, 0.015),
        )
    else:
        add_eyes(parts, "cranium", (0.0, snout[1] + head_r * 0.25, snout[2] - head_r * 0.15), head_r * 0.28, col(colors, "eye", (0.1, 0.08, 0.05)), head_r * 0.35)
    # Tail: separate tapering vertebrae, banded when a band colour is set.
    z_cursor = -S * 0.02
    prev = "pelvis"
    band = colors.get("band")
    for i in range(profile["tail_n"]):
        t = (i + 1) / profile["tail_n"]
        step = tail_len / profile["tail_n"]
        taper = 1.0 - (1.0 - profile["taper"]) * t
        rad = max(girth * 0.18, girth * taper * (0.95 if kind == "shingleback" else 0.72))
        if kind == "shingleback" and i == profile["tail_n"] - 1:
            rad = girth * 0.98
        nxt = (0.0, max(rad, body_y * (1.0 - 0.15 * t)), z_cursor - step)
        color = col(colors, "band", body) if band and i % 2 == 0 else col(colors, "tail", body)
        key = f"tail_{i + 1:02d}"
        add_tube(parts, key, prev, (0.0, nxt[1], z_cursor), nxt, rad, color, "caudal_vertebra", 0.62, 0.02)
        prev = key
        z_cursor = nxt[2]
    if kind == "shingleback":
        band = (0.12, 0.38, 0.92)
        for side, sign in (("l", -1.0), ("r", 1.0)):
            add_tube(
                parts,
                f"flank_flash_{side}",
                "pelvis",
                (sign * girth * 0.70, body_y, -S * 0.02),
                (sign * girth * 0.55, body_y * 0.92, S * 0.30),
                girth * 0.28,
                band,
                "seated",
                0.4,
                0.02,
            )
        add_tube(
            parts,
            "tail_bulb",
            prev,
            (0.0, body_y * 0.8, z_cursor),
            (0.0, body_y * 0.8, z_cursor - girth * 0.9),
            girth * 0.92,
            col(colors, "head", body),
            "tail_bulb",
            0.7,
            0.02,
        )
    # Hind then fore sprawl. Hips sit inside the lateral body wall, on a real proximal ring.
    hind_x = girth + profile["leg_x"] * S
    fore_x = hind_x * (0.82 if kind != "frill" else 0.7)
    foot_z_h = -S * 0.02
    foot_z_f = S * 0.72
    extent_m = max(length, S, 0.05)
    contiguity = max(0.015, 0.03 * extent_m)
    for side, sign in (("l", -1.0), ("r", 1.0)):
        hind_r = girth * (0.28 if kind != "frill" else 0.22)
        fore_r = girth * (0.22 if kind != "frill" else 0.16)
        hind_shell = girth * 0.70
        fore_shell = girth * 0.90 * 0.70
        hind_room = math.sqrt(max(0.0, contiguity ** 2 - (0.18 * hind_r) ** 2)) - 0.0025
        fore_room = math.sqrt(max(0.0, contiguity ** 2 - (0.18 * fore_r) ** 2)) - 0.0025
        hind_inset = min(0.015, hind_shell * 0.45, max(0.0, hind_room))
        fore_inset = min(0.015, fore_shell * 0.45, max(0.0, fore_room))
        add_sprawl_limb(
            parts,
            side,
            "hind",
            "pelvis",
            (sign * max(hind_shell * 0.25, hind_shell - hind_inset), body_y, -S * 0.02),
            (sign * hind_x, 0.0, foot_z_h),
            hind_r,
            limb,
        )
        add_sprawl_limb(
            parts,
            side,
            "fore",
            "abdomen",
            (sign * max(fore_shell * 0.25, fore_shell - fore_inset), body_y, S * 0.36),
            (sign * fore_x, 0.0, foot_z_f),
            fore_r,
            limb,
        )
    if profile["crest"] or kind in {"cunningham", "boyd"}:
        crest_c = col(colors, "crest", body)
        count = 7 if kind == "water_dragon" else (5 if kind == "boyd" else 6)
        for i in range(count):
            z = S * (0.05 + 0.08 * i)
            add_box(
                parts,
                f"crest_{i + 1:02d}",
                "pelvis" if z < S * 0.36 else "abdomen",
                -girth * 0.12,
                girth * 0.12,
                body_y + girth * 0.65,
                body_y + girth * (1.35 if kind == "water_dragon" else 1.15),
                z,
                z + S * 0.045,
                crest_c,
                "dorsal_crest",
                0.7,
                0.02,
            )
    if kind == "boyd":
        casque = col(colors, "crest", body)
        add_box(
            parts,
            "casque",
            "cranium",
            -head_r * 0.45,
            head_r * 0.45,
            snout[1] + head_r * 0.2,
            snout[1] + head_r * 2.4,
            n3[2] - head_r * 0.2,
            snout[2] - head_r * 0.1,
            casque,
            "casque",
            0.55,
            0.02,
        )
    if kind in {"shingleback", "cunningham"}:
        plate = col(colors, "plate", body)
        # Keels are narrow in XZ so their ring sits on the dorsal vertex of a real body station.
        stations = ((-S * 0.02, body_y + girth * 0.80), (S * 0.36, body_y + girth * 0.66))
        count = 8 if kind == "shingleback" else 5
        for i in range(count):
            z, dorsal_y = stations[i % 2]
            lift = girth * (0.15 + 0.12 * (i // 2))
            add_box(
                parts,
                f"scale_plate_{i + 1:02d}",
                "pelvis",
                -0.006,
                0.006,
                dorsal_y - 0.004,
                dorsal_y + lift,
                z - 0.005,
                z + 0.005,
                plate,
                "keel_scale",
                0.78,
                0.03,
            )
    if kind == "frill":
        frill_r = S * 0.50
        neck = n2
        membrane = col(colors, "frill", (0.82, 0.22, 0.08))
        rib_c = col(colors, "rib", (0.16, 0.08, 0.05))
        cy = max(neck[1], frill_r + 0.04)
        add_box(
            parts,
            "frill_membrane",
            "cervical_02",
            neck[0] - frill_r,
            neck[0] + frill_r,
            cy - frill_r,
            cy + frill_r,
            neck[2] - frill_r * 0.04,
            neck[2] + frill_r * 0.055,
            membrane,
            "frill_membrane",
            0.48,
            0.03,
        )
        add_tube(
            parts,
            "gape",
            "mandible",
            (0.0, jaw[1] + head_r * 0.05, snout[2] - head_r * 0.15),
            (0.0, jaw[1] - head_r * 0.2, snout[2] + head_r * 0.55),
            head_r * 0.24,
            (0.45, 0.08, 0.08),
            "gape",
            0.28,
            0.02,
        )
        # Eleven ribs on each side, one unique sector each. Not a crossing pair
        # and not a yellow square grid on the membrane.
        for side, sign in (("l", -1.0), ("r", 1.0)):
            for i in range(11):
                ang = math.radians(16.0 + i * (148.0 / 10.0))
                reach = frill_r * 0.90
                root = (neck[0] + sign * math.sin(ang) * frill_r * 0.08, cy, neck[2] + frill_r * 0.01)
                tip = (
                    neck[0] + sign * math.sin(ang) * reach,
                    cy + math.cos(ang) * reach,
                    neck[2] + frill_r * 0.03 + math.sin(ang) * frill_r * 0.02,
                )
                if tip[1] < 0.03:
                    tip = (tip[0], 0.03, tip[2])
                add_tube(
                    parts,
                    f"hyoid_rib_{side}_{i + 1:02d}",
                    "frill_membrane",
                    root,
                    tip,
                    max(0.0007, girth * 0.042 * (1.15 - 0.04 * i)),
                    rib_c,
                    "hyoid_rib",
                    0.42,
                    0.04,
                )
    if kind == "water_dragon":
        stripe = col(colors, "stripe", belly)
        add_tube(
            parts,
            "lateral_stripe",
            "abdomen",
            (girth * 0.72, body_y - girth * 0.05, S * 0.08),
            (girth * 0.62, body_y, S * 0.7),
            girth * 0.12,
            stripe,
            "lateral_stripe",
            0.5,
            0.02,
        )
    if kind in {"water_dragon", "cunningham"}:
        add_tube(
            parts,
            "rostral_badge",
            "cranium",
            snout,
            (snout[0], snout[1], snout[2] + head_r * 0.7),
            head_r * 0.72,
            (0.95, 0.42, 0.05),
            "rostral_badge",
            0.35,
            0.05,
        )
    if kind != "frill":
        fan_r = max(0.003, head_r * 0.48)
        fan_y = max(fan_r + 0.02, jaw[1] - fan_r * 0.15)
        if min(jaw[1], fan_y) - fan_r > 0.012:
            add_tube(
                parts,
                "throat_fan",
                "mandible",
                (0.0, jaw[1], (snout[2] + n3[2]) * 0.5),
                (0.0, fan_y, snout[2]),
                fan_r,
                (0.92, 0.32, 0.05),
                "throat_fan",
                0.42,
                0.03,
            )
    if kind == "blue_tongue":
        band_c = col(colors, "band", body)
        for i in range(5):
            z = S * (0.06 + i * 0.12)
            parent = "abdomen" if z > S * 0.36 else "pelvis"
            add_tube(
                parts,
                f"body_band_{i + 1:02d}",
                parent,
                (0.0, body_y, z),
                (0.0, body_y, z + S * 0.045),
                girth * 1.02,
                band_c,
                "body_band",
                0.58,
                0.02,
            )
    return parts


def build_snake(length, colors, kind):
    L = length
    base = (0.022 if kind == "python" else 0.011) * L
    amp = (0.055 if kind == "python" else 0.07) * L
    scute_h = base * (0.55 if kind == "python" else 0.7)
    parts = []
    points = []
    stations = 32
    for i in range(stations + 1):
        t = i / float(stations)
        rad = base * (0.45 + 0.55 * math.sin(math.pi * min(t, 0.96)))
        if t > 0.9:
            rad = base * (1.15 if kind == "python" else 0.85)
        if t < 0.08:
            rad = base * (0.28 + t * 3.0)
        y = rad + scute_h + 0.12 * rad * math.sin(math.pi * t)
        x = amp * math.sin(2.0 * math.pi * 1.35 * t) + amp * 0.28 * math.sin(2.0 * math.pi * 2.6 * t + 0.4)
        z = t * L
        points.append((x, y, z, rad))
    prev = None
    dorsal = col(colors, "dorsal", (0.2, 0.12, 0.08))
    blotch = col(colors, "blotch", dorsal)
    ventral = col(colors, "ventral", (0.7, 0.15, 0.1))
    for i in range(stations):
        t = (i + 0.5) / 24.0
        color = blotch if (kind == "python" and i % 2 == 0) else dorsal
        rad = points[i][3]
        if kind == "python" and i % 2 == 0:
            rad *= 1.08
        key = f"vertebra_{i + 1:02d}"
        add_tube(
            parts,
            key,
            prev,
            points[i][:3],
            points[i + 1][:3],
            rad,
            color,
            "axial_vertebra",
            0.48 if kind == "elapid" else 0.62,
            0.04 if kind == "elapid" else 0.02,
        )
        x0, y0, z0, _r0 = points[i]
        x1, _y1, z1, _r1 = points[i + 1]
        add_box(
            parts,
            f"ventral_scute_{i + 1:02d}",
            key,
            min(x0, x1) - rad * 1.15,
            max(x0, x1) + rad * 1.15,
            0.0,
            scute_h,
            min(z0, z1),
            max(z0, z1),
            ventral,
            "ventral_scute",
            0.5,
            0.02,
        )
        prev = key
    head_from = points[-1][:3]
    head_r = base * (1.45 if kind == "python" else 0.95)
    snout = (head_from[0], head_from[1] + head_r * 0.1, head_from[2] + head_r * (2.4 if kind == "python" else 1.8))
    head_c = (0.95, 0.8, 0.1) if kind == "elapid" else col(colors, "head", dorsal)
    add_tube(parts, "cranium", prev, head_from, snout, head_r, head_c, "cranium", 0.5, 0.03)
    jaw_a = (head_from[0], head_from[1] - head_r * 0.45, head_from[2] + head_r * 0.4)
    jaw_b = (snout[0], snout[1] - head_r * 0.7, snout[2])
    add_tube(parts, "mandible", "cranium", jaw_a, jaw_b, head_r * 0.42, head_c, "mandible", 0.48, 0.03)
    add_tube(
        parts,
        "tongue",
        "mandible",
        ((jaw_a[0] + jaw_b[0]) * 0.5, jaw_b[1] + head_r * 0.1, jaw_b[2] * 0.98),
        (snout[0], jaw_b[1], snout[2] + head_r * 0.8),
        head_r * 0.08,
        (0.55, 0.12, 0.18),
        "tongue",
        0.3,
        0.02,
    )
    add_eyes(parts, "cranium", (snout[0], snout[1] + head_r * 0.15, snout[2] - head_r * 0.4), head_r * 0.28, col(colors, "eye", (0.86, 0.58, 0.12)), head_r * 0.42)
    if kind == "elapid":
        add_tube(
            parts,
            "labial",
            "cranium",
            jaw_a,
            (snout[0], jaw_a[1] + head_r * 0.25, snout[2] - head_r * 0.1),
            head_r * 0.2,
            (0.9, 0.86, 0.78),
            "labial",
            0.4,
            0.02,
        )
    return parts


def build_croc(length, colors):
    L = length
    tail = L * 0.52
    trunk = L * 0.30
    girth = L * 0.055
    body_y = girth * 1.35
    parts = []
    dorsal = col(colors, "dorsal", (0.32, 0.34, 0.26))
    belly = col(colors, "belly", (0.72, 0.66, 0.48))
    osteo = col(colors, "crest", (0.2, 0.22, 0.16))
    # Tail base at z=0, tip toward -Z, snout toward +Z.
    prev = None
    z = 0.0
    for i in range(8):
        t = (i + 1) / 8.0
        step = tail / 8.0
        rad = girth * (0.95 - 0.78 * t)
        y = max(rad + girth * 0.15, body_y * (1.0 - 0.35 * t))
        x = math.sin(t * math.pi) * girth * 0.8
        nxt = (x, y, z - step)
        key = f"tail_{i + 1:02d}"
        parent = "pelvis" if prev is None else prev
        if prev is None:
            add_tube(parts, "pelvis", None, (0.0, body_y, 0.0), (0.0, body_y, trunk * 0.45), girth, dorsal, "trunk_pelvis", 0.7, 0.03)
            parent = "pelvis"
            key = "tail_01"
        add_tube(parts, key, parent, (x * 0.2, y, z), nxt, max(rad, girth * 0.12), dorsal, "caudal_vertebra", 0.68, 0.03)
        for side, sign in (("l", -1.0), ("r", 1.0)):
            add_tube(
                parts,
                f"tail_keel_{side}_{i + 1:02d}",
                key,
                (x * 0.2 + sign * rad * 0.28, y + rad * 0.35, z),
                (nxt[0] + sign * max(rad, girth * 0.12) * 0.22, nxt[1] + max(rad, girth * 0.12) * 0.7, nxt[2]),
                max(girth * 0.035, rad * 0.16),
                osteo,
                "osteoderm",
                0.72,
                0.04,
            )
        prev = key
        z = nxt[2]
    add_tube(parts, "abdomen", "pelvis", (0.0, body_y, trunk * 0.45), (0.0, body_y * 0.95, trunk * 0.82), girth * 0.92, dorsal, "abdomen", 0.68, 0.03)
    add_tube(
        parts,
        "belly_keel",
        "pelvis",
        (0.0, body_y - girth * 0.62, trunk * 0.05),
        (0.0, body_y - girth * 0.58, trunk * 0.8),
        girth * 0.4,
        belly,
        "belly",
        0.5,
        0.02,
    )
    c0 = (0.0, body_y * 0.92, trunk * 0.82)
    c1 = (0.0, body_y * 0.9, trunk * 0.9)
    c2 = (0.0, body_y * 0.88, trunk * 0.97)
    c3 = (0.0, body_y * 0.86, trunk + L * 0.02)
    add_tube(parts, "cervical_01", "abdomen", c0, c1, girth * 0.48, dorsal, "cervical_vertebra", 0.64, 0.03)
    add_tube(parts, "cervical_02", "cervical_01", c1, c2, girth * 0.46, dorsal, "cervical_vertebra", 0.64, 0.03)
    add_tube(parts, "cervical_03", "cervical_02", c2, c3, girth * 0.5, dorsal, "cervical_vertebra", 0.64, 0.03)
    snout_len = L * 0.16
    add_box(
        parts,
        "cranium",
        "cervical_03",
        -girth * 0.85,
        girth * 0.85,
        body_y * 0.35,
        body_y * 0.95,
        c3[2],
        c3[2] + snout_len * 0.38,
        col(colors, "head", dorsal),
        "cranium",
        0.6,
        0.03,
    )
    add_box(
        parts,
        "snout_01",
        "cranium",
        -girth * 0.7,
        girth * 0.7,
        body_y * 0.32,
        body_y * 0.62,
        c3[2] + snout_len * 0.36,
        c3[2] + snout_len * 0.72,
        col(colors, "head", dorsal),
        "snout",
        0.58,
        0.03,
    )
    add_box(
        parts,
        "snout_02",
        "snout_01",
        -girth * 0.42,
        girth * 0.42,
        body_y * 0.3,
        body_y * 0.52,
        c3[2] + snout_len * 0.7,
        c3[2] + snout_len,
        col(colors, "head", dorsal),
        "snout",
        0.55,
        0.03,
    )
    add_box(
        parts,
        "mandible",
        "cranium",
        -girth * 0.62,
        girth * 0.62,
        body_y * 0.18,
        body_y * 0.36,
        c3[2] + snout_len * 0.1,
        c3[2] + snout_len * 0.96,
        belly,
        "mandible",
        0.52,
        0.02,
    )
    eye_z = c3[2] + snout_len * 0.22
    eye_y = body_y * 0.92
    add_eyes(parts, "cranium", (0.0, eye_y, eye_z), girth * 0.12, col(colors, "eye", (0.12, 0.1, 0.05)), girth * 0.42)
    for i in range(7):
        # Sit each scute on a trunk station that actually exists (pelvis, abdomen, or neck).
        if i < 2:
            z0 = 0.02 + i * trunk * 0.18
            parent = "pelvis"
            top = body_y + girth * 0.78
        elif i < 5:
            z0 = trunk * (0.48 + (i - 2) * 0.10)
            parent = "abdomen"
            top = body_y * 0.95 + girth * 0.70
        else:
            z0 = trunk * (0.84 + (i - 5) * 0.06)
            parent = "cervical_01"
            top = body_y * 0.90 + girth * 0.40
        add_box(
            parts,
            f"osteoderm_{i + 1:02d}",
            parent,
            -0.008,
            0.008,
            top - 0.006,
            top + girth * 0.35,
            z0 - 0.006,
            z0 + 0.006,
            osteo,
            "osteoderm",
            0.75,
            0.04,
        )
    limb = col(colors, "limb", dorsal)
    for side, sign in (("l", -1.0), ("r", 1.0)):
        add_sprawl_limb(
            parts,
            side,
            "hind",
            "pelvis",
            (sign * girth * 0.85, body_y * 0.55, trunk * 0.18),
            (sign * girth * 2.4, 0.0, trunk * 0.02),
            girth * 0.22,
            limb,
        )
        add_sprawl_limb(
            parts,
            side,
            "fore",
            "abdomen",
            (sign * girth * 0.8, body_y * 0.52, trunk * 0.7),
            (sign * girth * 2.0, 0.0, trunk * 0.78),
            girth * 0.16,
            limb,
        )
    return parts


def build_sea_turtle(carapace, colors):
    C = carapace
    parts = []
    shell = col(colors, "shell", (0.15, 0.35, 0.2))
    belly = col(colors, "belly", (0.86, 0.82, 0.6))
    limb = col(colors, "limb", shell)
    add_box(parts, "plastron", None, -0.36 * C, 0.36 * C, 0.0, 0.06 * C, -0.46 * C, 0.46 * C, belly, "plastron", 0.48, 0.02)
    add_box(parts, "carapace", "plastron", -0.42 * C, 0.42 * C, 0.05 * C, 0.2 * C, -0.5 * C, 0.5 * C, shell, "carapace", 0.62, 0.03)
    add_box(
        parts,
        "carapace_dome",
        "carapace",
        -0.005,
        0.005,
        0.14 * C,
        0.30 * C,
        -0.005,
        0.005,
        col(colors, "dome", shell),
        "carapace_dome",
        0.58,
        0.03,
    )
    # Saturated scute band. The seated root touches the dorsal station; the shaft is wide enough to read in studio plates.
    add_tube(
        parts,
        "scute_band",
        "carapace",
        (0.0, 0.20 * C, 0.0),
        (0.0, 0.26 * C, 0.34 * C),
        0.11 * C,
        (0.95, 0.32, 0.05),
        "seated",
        0.42,
        0.04,
    )
    for i, zfrac in enumerate((-0.50, -0.25, 0.0, 0.25, 0.50)):
        z = zfrac * C
        add_box(
            parts,
            f"scute_{i + 1:02d}",
            "carapace",
            -0.02 * C,
            0.02 * C,
            0.12 * C,
            0.30 * C,
            z - 0.018 * C,
            z + 0.018 * C,
            col(colors, "scute", shell),
            "vertebral_scute",
            0.55,
            0.03,
        )
    neck_a = (0.0, 0.1 * C, 0.48 * C)
    neck_b = (0.0, 0.11 * C, 0.62 * C)
    add_tube(parts, "cervical_01", "carapace", neck_a, neck_b, 0.045 * C, limb, "cervical_vertebra", 0.55, 0.02)
    add_tube(parts, "cervical_02", "cervical_01", neck_b, (0.0, 0.115 * C, 0.72 * C), 0.04 * C, limb, "cervical_vertebra", 0.55, 0.02)
    add_tube(parts, "cervical_03", "cervical_02", (0.0, 0.115 * C, 0.72 * C), (0.0, 0.12 * C, 0.8 * C), 0.038 * C, limb, "cervical_vertebra", 0.55, 0.02)
    add_tube(parts, "cranium", "cervical_03", (0.0, 0.12 * C, 0.8 * C), (0.0, 0.12 * C, 0.98 * C), 0.055 * C, col(colors, "head", shell), "cranium", 0.5, 0.03)
    add_tube(parts, "mandible", "cranium", (0.0, 0.09 * C, 0.86 * C), (0.0, 0.085 * C, 0.99 * C), 0.028 * C, col(colors, "head", shell), "mandible", 0.48, 0.02)
    add_eyes(parts, "cranium", (0.0, 0.14 * C, 0.9 * C), 0.012 * C, col(colors, "eye", (0.08, 0.08, 0.06)), 0.03 * C)
    # Front flippers are long flat blades. Rear flippers are short.
    for side, sign in (("l", -1.0), ("r", 1.0)):
        add_box(
            parts,
            f"flipper_{side}",
            "carapace",
            sign * 0.3 * C,
            sign * 1.15 * C,
            0.02 * C,
            0.07 * C,
            0.05 * C,
            0.55 * C,
            limb,
            "front_flipper",
            0.5,
            0.03,
        )
        add_box(
            parts,
            f"rear_flipper_{side}",
            "carapace",
            sign * 0.2 * C,
            sign * 0.55 * C,
            0.015 * C,
            0.05 * C,
            -0.62 * C,
            -0.28 * C,
            limb,
            "rear_flipper",
            0.52,
            0.03,
        )
    add_tube(parts, "tail_01", "carapace", (0.0, 0.06 * C, -0.48 * C), (0.0, 0.05 * C, -0.66 * C), 0.03 * C, limb, "tail", 0.6, 0.02)
    scute_c = col(colors, "scute", shell)
    for i in range(12):
        ang = math.tau * i / 12.0
        zfrac = (-0.5, -0.25, 0.0, 0.25, 0.5)[i % 5]
        pz = zfrac * C
        add_box(
            parts,
            f"costal_{i + 1:02d}",
            "carapace",
            -0.005,
            0.005,
            0.14 * C,
            0.26 * C,
            pz - 0.005,
            pz + 0.005,
            scute_c,
            "vertebral_scute",
            0.56,
            0.03,
        )
    for side, sign in (("l", -1.0), ("r", 1.0)):
        for i in range(6):
            u = (i + 0.5) / 6.0
            add_tube(
                parts,
                f"flipper_ray_{side}_{i + 1:02d}",
                f"flipper_{side}",
                (sign * 0.30 * C, 0.045 * C, 0.30 * C),
                (sign * (0.55 + 0.5 * math.sin(math.pi * u)) * C, 0.04 * C, 0.18 * C + u * 0.32 * C),
                min(0.012, 0.008 * C),
                limb,
                "seated",
                0.48,
                0.03,
            )
    return parts


def build_longneck(carapace, colors):
    C = carapace
    parts = []
    shell = col(colors, "shell", (0.3, 0.32, 0.18))
    belly = col(colors, "belly", (0.78, 0.7, 0.4))
    neck_c = col(colors, "neck", shell)
    limb = col(colors, "limb", shell)
    add_box(parts, "plastron", None, -0.34 * C, 0.34 * C, 0.0, 0.05 * C, -0.42 * C, 0.4 * C, belly, "plastron", 0.5, 0.02)
    add_box(parts, "carapace", "plastron", -0.4 * C, 0.4 * C, 0.045 * C, 0.16 * C, -0.48 * C, 0.42 * C, shell, "carapace", 0.66, 0.03)
    add_box(parts, "carapace_dome", "carapace", -0.22 * C, 0.22 * C, 0.11 * C, 0.24 * C, -0.16 * C, 0.22 * C, (0.92, 0.4, 0.06), "carapace_dome", 0.55, 0.03)
    # Snake-neck: seven cervical tubes, longer than the shell is tall, held forward.
    stations = []
    for i in range(8):
        t = i / 7.0
        z = 0.4 * C + t * 0.95 * C
        y = 0.1 * C + math.sin(t * math.pi) * 0.08 * C
        x = math.sin(t * math.pi * 2.0) * 0.03 * C
        stations.append((x, y, z))
    prev = "carapace"
    for i in range(7):
        key = f"cervical_{i + 1:02d}"
        rad = 0.035 * C * (1.0 - 0.08 * i)
        add_tube(parts, key, prev, stations[i], stations[i + 1], rad, neck_c, "cervical_vertebra", 0.55, 0.02)
        prev = key
    head_from = stations[-1]
    snout = (head_from[0], head_from[1], head_from[2] + 0.16 * C)
    add_tube(parts, "cranium", prev, head_from, snout, 0.045 * C, col(colors, "head", neck_c), "cranium", 0.5, 0.03)
    add_tube(parts, "mandible", "cranium", (snout[0], snout[1] - 0.02 * C, snout[2] - 0.06 * C), (snout[0], snout[1] - 0.025 * C, snout[2] + 0.02 * C), 0.02 * C, col(colors, "head", neck_c), "mandible", 0.48, 0.02)
    add_eyes(parts, "cranium", (snout[0], snout[1] + 0.015 * C, snout[2] - 0.03 * C), 0.01 * C, col(colors, "eye", (0.1, 0.08, 0.05)), 0.02 * C)
    add_tube(parts, "tail_01", "carapace", (0.0, 0.05 * C, -0.46 * C), (0.0, 0.045 * C, -0.62 * C), 0.025 * C, limb, "tail", 0.6, 0.02)
    for side, sign in (("l", -1.0), ("r", 1.0)):
        add_sprawl_limb(
            parts,
            side,
            "hind",
            "carapace",
            (sign * 0.28 * C, 0.08 * C, -0.2 * C),
            (sign * 0.48 * C, 0.0, -0.05 * C),
            0.03 * C,
            limb,
        )
        add_sprawl_limb(
            parts,
            side,
            "fore",
            "carapace",
            (sign * 0.34 * C, 0.10 * C, -0.03 * C),
            (sign * 0.46 * C, 0.0, 0.38 * C),
            max(0.026 * C, 0.012),
            limb,
        )
        # Web between the hind toes reads as a freshwater turtle rather than a marine flipper.
        add_box(
            parts,
            f"web_{side}",
            f"foot_{side}",
            sign * 0.38 * C,
            sign * 0.56 * C,
            0.0,
            0.012 * C,
            -0.02 * C,
            0.12 * C,
            limb,
            "interdigital_web",
            0.42,
            0.02,
        )
    shell_c = col(colors, "dome", shell)
    for i in range(8):
        ang = math.tau * i / 8.0
        pz = (-0.18 * C, 0.12 * C)[i % 2]
        add_box(
            parts,
            f"costal_{i + 1:02d}",
            "carapace",
            -0.004,
            0.004,
            0.10 * C,
            0.20 * C,
            pz - 0.004,
            pz + 0.004,
            shell_c,
            "vertebral_scute",
            0.6,
            0.03,
        )
    return parts


def build_frog(svl, colors, kind):
    S = max(svl, 0.02)
    girth = {"corroboree": 0.2, "green_tree": 0.3, "banjo": 0.34, "peron": 0.24, "striped": 0.26}[kind] * S
    body_y = girth * 1.25
    parts = []
    body = col(colors, "body", (0.2, 0.4, 0.2))
    # Neutral high-key throat and belly stay a separate lightness cluster from saturated dorsum and eyes.
    belly = (0.93, 0.93, 0.93)
    limb = col(colors, "limb", body)
    thigh = col(colors, "thigh", limb)
    add_tube(parts, "pelvis", None, (0.0, body_y, -0.05 * S), (0.0, body_y, 0.28 * S), girth, body, "trunk_pelvis", 0.55, 0.02)
    add_tube(parts, "abdomen", "pelvis", (0.0, body_y, 0.28 * S), (0.0, body_y * 1.02, 0.48 * S), girth * 0.95, body, "abdomen", 0.52, 0.02)
    add_tube(
        parts,
        "belly_keel",
        "pelvis",
        (0.0, body_y - girth * 0.55, 0.0),
        (0.0, body_y - girth * 0.5, 0.42 * S),
        girth * 0.62,
        belly,
        "belly",
        0.42,
        0.02,
    )
    n0 = (0.0, body_y * 1.02, 0.48 * S)
    n1 = (0.0, body_y * 1.08, 0.58 * S)
    n2 = (0.0, body_y * 1.1, 0.66 * S)
    n3 = (0.0, body_y * 1.08, 0.74 * S)
    add_tube(parts, "cervical_01", "abdomen", n0, n1, girth * 0.55, body, "cervical_vertebra", 0.5, 0.02)
    add_tube(parts, "cervical_02", "cervical_01", n1, n2, girth * 0.5, body, "cervical_vertebra", 0.5, 0.02)
    add_tube(parts, "cervical_03", "cervical_02", n2, n3, girth * 0.48, col(colors, "head", body), "cervical_vertebra", 0.48, 0.02)
    snout = (0.0, n3[1] - girth * 0.05, S * 0.98)
    head_rgb = (0.86, 0.06, 0.07) if kind == "corroboree" else col(colors, "head", body)
    add_tube(parts, "cranium", "cervical_03", n3, snout, girth * 0.62, head_rgb, "cranium", 0.45, 0.03)
    add_tube(
        parts,
        "mandible",
        "cranium",
        (0.0, snout[1] - girth * 0.28, snout[2] - girth * 0.2),
        (0.0, snout[1] - girth * 0.32, snout[2] + girth * 0.15),
        girth * 0.22,
        belly,
        "mandible",
        0.4,
        0.02,
    )
    sac = (0.86, 0.07, 0.08)
    add_tube(
        parts,
        "vocal_sac",
        "mandible",
        (0.0, snout[1] - girth * 0.45, S * 0.72),
        (0.0, snout[1] - girth * 0.85, S * 0.86),
        girth * (0.52 if kind != "corroboree" else 0.34),
        sac,
        "vocal_sac",
        0.35,
        0.02,
    )
    add_eyes(parts, "cranium", (0.0, snout[1] + girth * 0.35, snout[2] - girth * 0.25), girth * 0.32, col(colors, "eye", (0.75, 0.55, 0.1)), girth * 0.28)
    # Folded saltatorial hind limb: femur back, tibia forward, long foot.
    foot_r = max(0.00015, girth * 0.12)
    for side, sign in (("l", -1.0), ("r", 1.0)):
        hip = (sign * girth * 0.55, body_y * 0.85, 0.02 * S)
        knee = (sign * girth * 1.15, body_y * 0.55, -0.28 * S)
        ankle = (sign * girth * 0.7, foot_r * 3.2, 0.18 * S)
        foot = (sign * girth * 0.45, foot_r, 0.62 * S)
        add_tube(parts, f"femur_{side}", "pelvis", hip, knee, girth * 0.2, thigh, "femur", 0.55, 0.02)
        add_tube(parts, f"tibia_{side}", f"femur_{side}", knee, ankle, girth * 0.15, limb, "tibia", 0.52, 0.02)
        add_tube(parts, f"foot_{side}", f"tibia_{side}", ankle, foot, girth * 0.1, limb, "foot", 0.5, 0.02)
        toe = (foot[0] + sign * girth * 0.08, foot_r * 0.9, foot[2] + 0.16 * S)
        add_tube(parts, f"toe_mid_{side}", f"foot_{side}", foot, toe, foot_r, limb, "toe", 0.48, 0.02)
        add_tube(
            parts,
            f"toe_inner_{side}",
            f"foot_{side}",
            foot,
            (foot[0] - sign * girth * 0.18, foot_r * 0.9, foot[2] + 0.12 * S),
            foot_r * 0.8,
            limb,
            "toe",
            0.48,
            0.02,
        )
        add_tube(
            parts,
            f"toe_outer_{side}",
            f"foot_{side}",
            foot,
            (foot[0] + sign * girth * 0.22, foot_r * 0.9, foot[2] + 0.1 * S),
            foot_r * 0.8,
            limb,
            "toe",
            0.48,
            0.02,
        )
        if kind in {"green_tree", "peron"}:
            pad_c = col(colors, "pad", (0.7, 0.55, 0.3))
            add_tube(parts, f"toe_pad_{side}", f"toe_mid_{side}", toe, (toe[0], toe[1], toe[2] + 0.03 * S), foot_r * 1.5, pad_c, "toe_pad", 0.4, 0.02)
        else:
            add_box(
                parts,
                f"web_{side}",
                f"foot_{side}",
                foot[0] - girth * 0.28,
                foot[0] + girth * 0.28,
                0.0,
                foot_r * 1.2,
                foot[2],
                foot[2] + 0.14 * S,
                limb,
                "interdigital_web",
                0.4,
                0.02,
            )
        shoulder = (sign * girth * 0.7, body_y * 0.75, 0.5 * S)
        elbow = (sign * girth * 1.05, body_y * 0.4, 0.62 * S)
        hand = (sign * girth * 0.85, foot_r, 0.78 * S)
        add_tube(parts, f"humerus_{side}", "abdomen", shoulder, elbow, girth * 0.12, limb, "humerus", 0.55, 0.02)
        add_tube(parts, f"radius_{side}", f"humerus_{side}", elbow, hand, girth * 0.09, limb, "radius", 0.52, 0.02)
        add_tube(parts, f"digit_mid_{side}", f"radius_{side}", hand, (hand[0], foot_r * 0.85, hand[2] + 0.06 * S), foot_r * 0.7, limb, "digit", 0.48, 0.02)
        add_tube(
            parts,
            f"digit_inner_{side}",
            f"radius_{side}",
            hand,
            (hand[0] - sign * girth * 0.12, foot_r * 0.8, hand[2] + 0.045 * S),
            foot_r * 0.55,
            limb,
            "digit",
            0.48,
            0.02,
        )
        add_tube(
            parts,
            f"tympanum_{side}",
            "cranium",
            (sign * girth * 0.55, snout[1] + girth * 0.05, snout[2] - girth * 0.35),
            (sign * girth * 0.78, snout[1] + girth * 0.02, snout[2] - girth * 0.28),
            girth * (0.22 if kind == "green_tree" else 0.14),
            col(colors, "sac", belly),
            "tympanum",
            0.4,
            0.02,
        )
        add_tube(
            parts,
            f"dorsolateral_fold_{side}",
            "abdomen",
            (sign * girth * 0.72, body_y + girth * 0.35, 0.02 * S),
            (sign * girth * 0.48, body_y + girth * 0.55, 0.62 * S),
            girth * 0.08,
            col(colors, "thigh", body),
            "dorsolateral_fold",
            0.5,
            0.02,
        )
    if kind == "corroboree":
        add_tube(
            parts,
            "rostral_badge",
            "cranium",
            snout,
            (0.0, snout[1], snout[2] + girth * 0.45),
            girth * 0.5,
            (0.9, 0.06, 0.07),
            "rostral_badge",
            0.35,
            0.04,
        )
        for i, x in enumerate((-0.3, 0.0, 0.3)):
            stripe = (0.96, 0.96, 0.96) if i == 1 else (0.98, 0.78, 0.02)
            half = 0.2 if i == 1 else 0.11
            add_box(
                parts,
                f"stripe_{i + 1:02d}",
                "pelvis",
                girth * (x - half),
                girth * (x + half),
                body_y + girth * 0.78,
                body_y + girth * 1.16,
                -0.04 * S,
                0.7 * S,
                stripe,
                "dorsal_stripe",
                0.4,
                0.02,
            )
        add_box(parts, "head_bar", "cranium", -girth * 0.5, girth * 0.5, snout[1] + girth * 0.15, snout[1] + girth * 0.4, S * 0.7, S * 0.84, stripe, "head_bar", 0.4, 0.02)
    if kind == "striped":
        stripe = col(colors, "stripe", (0.85, 0.75, 0.45))
        for i, x in enumerate((-0.35, 0.35)):
            add_box(
                parts,
                f"stripe_{i + 1:02d}",
                "pelvis",
                girth * (x - 0.08),
                girth * (x + 0.08),
                body_y + girth * 0.2,
                body_y + girth * 0.85,
                -0.02 * S,
                0.7 * S,
                stripe,
                "dorsal_stripe",
                0.45,
                0.02,
            )
    if kind == "banjo":
        wart = col(colors, "wart", body)
        for i in range(4):
            add_box(
                parts,
                f"wart_{i + 1:02d}",
                "abdomen",
                -girth * 0.2 + i * girth * 0.12,
                -girth * 0.05 + i * girth * 0.12,
                body_y + girth * 0.7,
                body_y + girth * 0.95,
                0.12 * S + i * 0.05 * S,
                0.18 * S + i * 0.05 * S,
                wart,
                "dorsal_wart",
                0.7,
                0.02,
            )
    return parts


def _fish_radius(kind, t, length, deep):
    """t=0 is the tail and t=1 is the snout."""
    if kind == "cod":
        if t > 0.74:
            return length * deep * 1.3
        if t > 0.32:
            return length * deep * 0.9
        return length * deep * (0.26 + 0.55 * t)
    if kind == "perch":
        return length * deep * (0.5 + 0.55 * math.sin(math.pi * min(max(t, 0.0), 1.0)))
    if kind == "lungfish":
        if t < 0.16:
            return length * deep * 0.42
        return length * deep * 0.88
    if t > 0.8:
        return length * deep * 1.12
    if t < 0.18:
        return length * deep * 0.3
    return length * deep * 0.78


def build_fish(length, colors, kind):
    L = length
    deep = {"cod": 0.16, "perch": 0.2, "barra": 0.11, "lungfish": 0.12}[kind]
    margin = max(0.002, L * 0.012)
    parts = []
    dorsal_c = col(colors, "dorsal", (0.25, 0.32, 0.22))
    belly = col(colors, "belly", (0.75, 0.72, 0.58))
    fin = col(colors, "fin", dorsal_c)
    blotch = colors.get("blotch")
    prev = None
    count = 12
    samples = []
    for i in range(count + 1):
        t = i / count
        z = -L * 0.48 + t * L * 0.96
        rad = max(_fish_radius(kind, t, L, deep), L * 0.018)
        samples.append((z, rad))
    keel = max(rad for _z, rad in samples) + margin
    centers = [(0.0, keel, z, rad) for z, rad in samples]
    radii = [max(centers[i][3], centers[i + 1][3]) for i in range(count)]
    cap = max(0.015, 0.03 * L) * 0.62
    for _pass in range(count):
        changed = False
        for i in range(1, count):
            if radii[i] > radii[i - 1] + cap:
                radii[i] = radii[i - 1] + cap
                changed = True
            elif radii[i - 1] > radii[i] + cap:
                radii[i - 1] = radii[i] + cap
                changed = True
        if not changed:
            break
    for i in range(count):
        t = (i + 0.5) / count
        color = col(colors, "blotch", dorsal_c) if blotch and i % 2 == 0 else (belly if i < 2 else dorsal_c)
        if kind == "barra":
            color = col(colors, "back", dorsal_c) if i % 3 == 0 else dorsal_c
        key = f"axial_{i + 1:02d}"
        parent = None if prev is None else prev
        add_tube(parts, key, parent, centers[i][:3], centers[i + 1][:3], radii[i], color, "axial_vertebra", 0.4 if kind == "barra" else 0.58, 0.28 if kind == "barra" else 0.04)
        prev = key
    head_r = centers[count][3]
    head_at = centers[count][:3]
    snout = (0.0, head_at[1], head_at[2] + head_r * (1.6 if kind != "lungfish" else 1.05))
    add_tube(parts, "cranium", prev, head_at, snout, radii[count - 1], col(colors, "head", dorsal_c), "axial_vertebra", 0.45, 0.05)
    mouth_r = head_r * 0.22
    mouth_drop = head_r * (0.45 if kind in {"cod", "barra"} else 0.22)
    jaw_y = max(margin + mouth_r, snout[1] - mouth_drop)
    jaw_r = min(mouth_r, max(0.004, cap * 0.4))
    add_tube(
        parts,
        "mandible",
        "cranium",
        (0.0, head_at[1] - radii[count - 1], head_at[2]),
        (0.0, jaw_y, snout[2] + head_r * 0.05),
        jaw_r,
        belly,
        "seated",
        0.42,
        0.04,
    )
    add_eyes(parts, "cranium", (0.0, snout[1] + head_r * 0.15, snout[2] - head_r * 0.35), head_r * 0.22, (0.9, 0.62, 0.12), head_r * 0.48)
    badge_r = max(0.012, min(L * 0.045, cap * 0.9))
    badge_rgb = (0.95, 0.72, 0.08)
    if kind == "lungfish":
        badge_r = max(badge_r, L * 0.07)
        badge_rgb = (0.86, 0.08, 0.72)
    add_tube(
        parts,
        "snout_badge",
        "cranium",
        (0.0, snout[1] + radii[count - 1], snout[2]),
        (0.0, snout[1] + badge_r * 0.15, snout[2] + badge_r * 1.1),
        badge_r,
        badge_rgb,
        "seated",
        0.32,
        0.08,
    )
    if kind == "lungfish":
        pr = radii[count - 1]
        for side, sign in (("l", -1.0), ("r", 1.0)):
            add_tube(
                parts,
                f"cheek_{side}",
                "cranium",
                (sign * pr * 0.86, head_at[1], head_at[2]),
                (sign * (pr + L * 0.04), head_at[1], head_at[2] + L * 0.03),
                max(0.028, L * 0.055),
                (0.12, 0.62, 0.98),
                "seated",
                0.28,
                0.04,
            )
    gill = (0.82, 0.16, 0.1)
    gill_z0 = head_at[2] - head_r * 0.2
    gill_z1 = head_at[2] + head_r * 0.55
    for side, sign in (("l", -1.0), ("r", 1.0)):
        add_box(
            parts,
            f"operculum_{side}",
            "cranium",
            sign * head_r * 0.7,
            sign * head_r * 1.25,
            head_at[1] - head_r * 0.45,
            head_at[1] + head_r * 0.45,
            gill_z0,
            gill_z1,
            gill,
            "operculum",
            0.38,
            0.08,
        )
    keel_r = min(max(L * 0.012, 0.0035), cap * 0.45)
    add_tube(
        parts,
        "belly_keel",
        "axial_04",
        (0.0, centers[3][1] - radii[3], centers[3][2]),
        (0.0, centers[8][1] - radii[8] * 0.5, centers[8][2]),
        keel_r,
        belly,
        "seated",
        0.4,
        0.02,
    )
    add_tube(
        parts,
        "dorsal_ridge",
        "axial_05",
        (0.0, centers[4][1] + radii[4], centers[4][2]),
        (0.0, centers[8][1] + radii[8] * 0.7, centers[8][2]),
        keel_r,
        col(colors, "back", dorsal_c),
        "seated",
        0.5,
        0.03,
    )
    # Median fins.
    if kind == "lungfish":
        add_box(parts, "dorsal_fin", "axial_06", -L * 0.012, L * 0.012, centers[6][1] + centers[6][3] * 0.4, centers[6][1] + centers[6][3] * 1.3, centers[4][2], centers[11][2], fin, "dorsal_fin", 0.5, 0.03)
        add_box(parts, "anal_fin", "axial_08", -L * 0.01, L * 0.01, margin, max(margin + L * 0.03, centers[8][1] - centers[8][3] * 0.15), centers[7][2], centers[11][2], fin, "anal_fin", 0.5, 0.03)
        add_tube(parts, "caudal_fin", "axial_12", centers[11][:3], (0.0, centers[11][1], centers[11][2] - L * 0.12), radii[11], fin, "axial_vertebra", 0.5, 0.03)
    elif kind == "barra":
        add_box(parts, "dorsal_fin", "axial_06", -L * 0.008, L * 0.008, centers[5][1] + centers[5][3] * 0.6, centers[5][1] + centers[5][3] * 1.5, centers[5][2], centers[8][2], fin, "dorsal_fin", 0.48, 0.04)
        add_box(parts, "anal_fin", "axial_08", -L * 0.008, L * 0.008, margin, max(margin + L * 0.025, centers[8][1] - centers[8][3] * 0.2), centers[8][2], centers[10][2], fin, "anal_fin", 0.48, 0.04)
        ped = centers[11][:3]
        pr = radii[11]
        lobe_r = min(max(L * 0.012, 0.0035), cap * 0.45)
        add_tube(parts, "caudal_lobe_upper", "axial_12", (0.0, ped[1] + pr, ped[2]), (0.0, ped[1] + pr + L * 0.08, ped[2] - L * 0.1), lobe_r, fin, "seated", 0.45, 0.05)
        add_tube(parts, "caudal_lobe_lower", "axial_12", (0.0, ped[1] - pr, ped[2]), (0.0, max(margin + L * 0.02, ped[1] - pr), ped[2] - L * 0.1), lobe_r, fin, "seated", 0.45, 0.05)
        add_tube(parts, "caudal_fin", "axial_12", ped, (0.0, ped[1], ped[2] - L * 0.08), pr, fin, "axial_vertebra", 0.45, 0.05)
    else:
        height = L * (0.14 if kind == "perch" else 0.1)
        add_box(
            parts,
            "dorsal_fin",
            "axial_05",
            -L * 0.01,
            L * 0.01,
            centers[5][1] + centers[5][3] * 0.5,
            centers[5][1] + centers[5][3] + height,
            centers[4][2],
            centers[9][2],
            fin,
            "dorsal_fin",
            0.52,
            0.03,
        )
        add_tube(
            parts,
            "anal_fin",
            "axial_08",
            (0.0, centers[7][1] - radii[7], centers[7][2]),
            (0.0, max(margin, centers[7][1] - radii[7] - L * 0.04), centers[9][2]),
            keel_r,
            fin,
            "seated",
            0.52,
            0.03,
        )
        ped = centers[11][:3]
        add_tube(
            parts,
            "caudal_fin",
            "axial_12",
            ped,
            (0.0, ped[1], ped[2] - L * 0.1),
            radii[11],
            fin,
            "axial_vertebra",
            0.5,
            0.03,
        )
    ray_r = min(max(L * 0.0045, 0.0025), cap * 0.4)
    for i in range(8):
        idx = 4 + (i % 6)
        cy, cz, rad = centers[idx][1], centers[idx][2], radii[idx]
        add_tube(
            parts,
            f"dorsal_ray_{i + 1:02d}",
            f"axial_{idx + 1:02d}",
            (0.0, cy + rad, cz),
            (0.0, cy + rad + L * (0.06 + 0.04 * math.sin(math.pi * (i + 0.5) / 8.0)), cz),
            ray_r,
            fin,
            "seated",
            0.46,
            0.04,
        )
    ped = centers[11]
    pr = radii[11]
    anchors = (
        (0.0, pr),
        (0.0, -pr),
        (0.0, pr),
        (0.0, -pr),
        (0.0, pr),
        (0.0, -pr),
        (0.0, pr),
    )
    for i in range(7):
        u = i / 6.0 - 0.5
        ox, oy = anchors[i]
        add_tube(
            parts,
            f"caudal_ray_{i + 1:02d}",
            "axial_12",
            (ox, ped[1] + oy, ped[2]),
            (u * L * 0.08, ped[1] + oy * 0.65, ped[2] - L * 0.09),
            ray_r,
            fin,
            "seated",
            0.46,
            0.04,
        )
    # Paired fins. Pelvic fins are the ground contact for the specimen pose.
    shoulder = centers[9]
    for side, sign in (("l", -1.0), ("r", 1.0)):
        if kind == "lungfish":
            a = (sign * shoulder[3] * 0.4, shoulder[1], shoulder[2])
            b = (sign * L * 0.08, shoulder[1] * 0.7, shoulder[2] - L * 0.06)
            c = (sign * L * 0.1, max(L * 0.03, shoulder[1] * 0.35), shoulder[2] - L * 0.12)
            d = (sign * L * 0.07, margin + L * 0.02, shoulder[2] - L * 0.16)
            add_tube(parts, f"pectoral_lobe_{side}_1", "axial_09", a, b, L * 0.018, fin, "pectoral_lobe", 0.55, 0.03)
            add_tube(parts, f"pectoral_lobe_{side}_2", f"pectoral_lobe_{side}_1", b, c, L * 0.014, fin, "pectoral_lobe", 0.55, 0.03)
            add_tube(parts, f"pectoral_lobe_{side}_3", f"pectoral_lobe_{side}_2", c, d, L * 0.01, fin, "pectoral_lobe", 0.55, 0.03)
            hip = centers[5]
            p0 = (sign * hip[3] * 0.3, hip[1] * 0.75, hip[2])
            p1 = (sign * L * 0.06, hip[1] * 0.4, hip[2] - L * 0.05)
            p2 = (sign * L * 0.05, max(0.0004, margin * 0.35), hip[2] - L * 0.02)
            add_tube(parts, f"pelvic_lobe_{side}", "axial_05", p0, p1, L * 0.016, fin, "pelvic_lobe", 0.55, 0.03)
            add_tube(parts, f"pelvic_fin_{side}", f"pelvic_lobe_{side}", p1, p2, L * 0.01, fin, "pelvic_fin", 0.5, 0.03)
        else:
            pectoral_from = (sign * shoulder[3] * 0.8, shoulder[1], shoulder[2])
            pectoral_to = (sign * L * 0.1, shoulder[1] - L * 0.02, shoulder[2] - L * 0.06)
            add_tube(parts, f"pectoral_fin_{side}", "axial_09", pectoral_from, pectoral_to, L * 0.012, fin, "pectoral_fin", 0.48, 0.04)
            hip = centers[6]
            pelvic_from = (sign * hip[3] * 0.25, hip[1] - hip[3] * 0.4, hip[2])
            pelvic_to = (sign * L * 0.045, max(0.0004, margin * 0.35), hip[2] - L * 0.04)
            add_tube(parts, f"pelvic_fin_{side}", "axial_06", pelvic_from, pelvic_to, L * 0.008, fin, "pelvic_fin", 0.48, 0.03)
    return parts


def realize(spec, length, svl):
    plan = spec["plan"]
    kind = spec["kind"]
    colors = spec["colors"]
    if plan in {"lizard", "frill"}:
        return build_lizard(length, svl, colors, kind)
    if plan == "snake":
        return build_snake(length, colors, kind)
    if plan == "croc":
        return build_croc(length, colors)
    if plan == "sea_turtle":
        return build_sea_turtle(length, colors)
    if plan == "longneck":
        return build_longneck(length, colors)
    if plan == "frog":
        return build_frog(length, colors, kind)
    if plan == "fish":
        return build_fish(length, colors, kind)
    raise RuntimeError(plan)


def validate_parts(spec, parts):
    keys = [part[0] for part in parts]
    if len(keys) != len(set(keys)):
        raise RuntimeError(f"{spec['slug']} duplicate part keys")
    index = {key: i for i, key in enumerate(keys)}
    roots = [part[0] for part in parts if part[1] is None]
    if roots != [keys[0]]:
        raise RuntimeError(f"{spec['slug']} root set {roots}")
    for part in parts:
        parent = part[1]
        if parent is None:
            continue
        if parent not in index or index[parent] >= index[part[0]]:
            raise RuntimeError(f"{spec['slug']} parent order broken at {part[0]}")
        if len(sections_for(part)) < 3:
            raise RuntimeError(f"{spec['slug']} {part[0]} has fewer than 3 rings")
    needed = ["cranium"]
    plan = spec["plan"]
    if plan in {"lizard", "frill"}:
        needed += ["cervical_01", "cervical_02", "cervical_03", "tail_01", "toe_mid_l", "toe_mid_r"]
    if plan == "frill":
        needed += ["frill_membrane", "hyoid_rib_l_01", "hyoid_rib_r_01", "hyoid_rib_l_07", "hyoid_rib_r_07"]
    if spec["kind"] in {"blue_tongue", "shingleback"}:
        needed.append("tongue")
    if plan == "snake":
        needed += [f"vertebra_{i:02d}" for i in range(1, 25)]
        needed += ["ventral_scute_01", "ventral_scute_24", "tongue"]
    if plan == "croc":
        needed += ["snout_01", "snout_02", "osteoderm_01", "toe_mid_l", "tail_01", "cervical_03"]
    if plan == "sea_turtle":
        needed += ["carapace", "plastron", "flipper_l", "flipper_r", "cervical_03"]
    if plan == "longneck":
        needed += ["carapace", "plastron", "cervical_07", "toe_mid_l", "web_l"]
    if plan == "frog":
        needed += ["vocal_sac", "femur_l", "femur_r", "toe_mid_l", "toe_mid_r", "cervical_03"]
    if plan == "fish":
        needed += ["operculum_l", "operculum_r", "pelvic_fin_l", "pelvic_fin_r", "caudal_fin", "dorsal_fin", "axial_12"]
    if spec["kind"] == "lungfish":
        needed += ["pectoral_lobe_l_3", "pectoral_lobe_r_3"]
    missing = [name for name in needed if name not in index]
    if missing:
        raise RuntimeError(f"{spec['slug']} missing {missing[:8]}")
    tokens = {
        "lizard": ("toe",),
        "frill": ("toe",),
        "snake": ("ventral",),
        "croc": ("toe",),
        "sea_turtle": ("plastron", "flipper"),
        "longneck": ("plastron", "toe"),
        "frog": ("toe",),
        "fish": ("pelvic_fin",),
    }[plan]
    scored = sorted((visual_low(part), part[0]) for part in parts)
    floor = scored[0][0]
    planted = [name for y, name in scored if y <= floor + 0.002]
    if floor > 0.004 or floor < -0.001:
        raise RuntimeError(f"{spec['slug']} ground y={floor}")
    if not any(any(token in name for token in tokens) for name in planted):
        raise RuntimeError(f"{spec['slug']} ground contact {planted} does not match {tokens}")


def swing_for(key):
    if key.startswith(("vertebra", "axial", "cervical", "tail")):
        return 0.9
    if key.startswith("hyoid") or "frill" in key:
        return 1.2
    if any(token in key for token in ("femur", "tibia", "humerus", "radius", "flipper", "lobe", "toe", "foot", "digit", "manus")):
        return 0.95
    if any(token in key for token in ("tongue", "mandible", "vocal", "operculum")):
        return 0.75
    if any(token in key for token in ("caudal", "dorsal_fin", "anal_fin", "pectoral", "pelvic")):
        return 0.8
    return 0.35


def contact_pair(plan):
    if plan == "snake":
        return "ventral_scute_06", "ventral_scute_18"
    if plan == "fish":
        return "pelvic_fin_l", "pelvic_fin_r"
    if plan == "sea_turtle":
        return "flipper_l", "flipper_r"
    return "toe_mid_l", "toe_mid_r"


def reference_lengths(spec, trait):
    dims = trait["dimensions_si"]
    plan = spec["plan"]
    if plan in {"sea_turtle", "longneck"}:
        return float(dims["carapace_length_m"]), float(dims["carapace_length_m"])
    if plan == "frog":
        return float(dims["snout_vent_m"]), float(dims["snout_vent_m"])
    if plan == "fish":
        return float(dims["adult_total_length_m"]), float(dims["adult_total_length_m"])
    if spec["slug"] == "crocodylus-porosus":
        total = float(dims["adult_male_total_length_m"])
        return total, total * 0.48
    total = float(dims.get("total_length_m") or dims["primary_extent_m"])
    svl = float(dims.get("snout_vent_m") or total)
    return total, svl


def build_model(spec: dict) -> dict:
    trait = load_trait(spec["slug"])
    length, svl = reference_lengths(spec, trait)
    mass = float(trait["dimensions_si"]["adult_mass_kg"])
    parts = lift_to_ground(realize(spec, length, svl))
    stations, ring_k = use_density(len(parts))
    validate_parts(spec, parts)
    names = trait["identifiers"]["ala_namematching"]
    index = {part[0]: i for i, part in enumerate(parts)}
    share = max(mass / max(len(parts), 1), 1e-6)
    joints = []
    for part in parts:
        key = part[0]
        parent = part[1]
        joints.append((key, None if parent is None else index[parent], swing_for(key), bone_len(part), share))
    left_name, right_name = contact_pair(spec["plan"])
    foot_l = centroid(next(part for part in parts if part[0] == left_name))
    foot_r = centroid(next(part for part in parts if part[0] == right_name))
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
        "body_m": length,
        "svl_m": svl,
        "tint": spec["colors"]["body"] if "body" in spec["colors"] else spec["colors"].get("dorsal", spec["colors"].get("shell", (0.3, 0.3, 0.2))),
        "seed": 24000 + sum(ord(ch) for ch in spec["slug"]),
        "plan": spec["plan"],
        "kind": spec["kind"],
        "hz": spec["hz"],
        "lat": spec["lat"],
        "lon": spec["lon"],
        "elev": spec["elev"],
        "clips": spec["clips"],
        "triggers": spec["triggers"],
        "morphs": spec["morphs"],
        "foot_l": foot_l,
        "foot_r": foot_r,
        "stations": stations,
        "ring_k": ring_k,
        "buoyancy": spec["buoyancy"],
        "yield_m": spec["yield_m"],
        "root": parts[0][0],
    }


def vibe_vec(values) -> str:
    return "[" + ",".join(n(v) for v in values) + "]"


def vibe_title(text: str) -> str:
    return text.replace('"', "").replace("'", "")


def emit_vibe(model: dict) -> str:
    apply_density(int(model["stations"]), int(model["ring_k"]))
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    aabb_min, aabb_max = model_aabb(model)
    length = max(0.02, aabb_max[2] - aabb_min[2])
    width = max(0.02, aabb_max[0] - aabb_min[0])
    height = max(0.02, aabb_max[1] - aabb_min[1])
    lines = [
        f"// {vibe_title(model['title'])}",
        f"// TW-24 biosphere herp or fish. plan={model['plan']} kind={model['kind']}. Basal contact y=0. +Y up, +Z forward.",
        "// Articulated loft: separate axial or limb parts, each with at least three cross-section rings.",
        f"// Non-violent safe-distance yield at {n(model['yield_m'])} m. Specific gravity {n(model['buoyancy'])}.",
        'requires [capability("capability.invoke")];',
        "",
    ]
    for part in model["parts"]:
        key = part[0]
        secs = sections_for(part)
        body = "[" + ",".join("[" + ",".join(vibe_vec(p) for p in ring) + "]" for ring in secs) + "]"
        lines.append(
            f'let m_{key} = capability.invoke("hypermedia.manifold.loft", {{sections:{body},interpolation:"cubic",samples:{LOFT_SAMPLES},caps:true}});'
        )
    part_bits = []
    for part in model["parts"]:
        key, parent, _kind, _geom, rgb, rough, metal, _semantic = part
        parent_txt = f',parent:"{parent}"' if parent else ""
        color = vibe_vec([rgb[0], rgb[1], rgb[2], 1.0])
        part_bits.append(
            "{"
            f'key:"{key}"{parent_txt},mesh:m_{key},semantic_id:"UBERON:0000062#{key}",'
            f"color:{color},roughness:{n(rough)},metallic:{n(metal)},shading:\"smooth\""
            "}"
        )
    lines.append(
        'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", '
        f'{{title:"{vibe_title(model["title"])}",parts:[{",".join(part_bits)}]}});'
    )
    lines.append("let frame_mesh = assembly.mesh;")
    tint = model["tint"]
    lines += [
        'let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", { mesh: frame_mesh, iterations: 4 });',
        'let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", { mesh: frame_mesh, uvs: unwrapped.uvs });',
        'let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {',
        f"    side: 256, seed: {int(model['seed'])}, tint: [{n(tint[0])},{n(tint[1])},{n(tint[2])}], contrast: 0.32, relief: 0.0015,",
        "    bands: [6, 2], band_strength: 0.32, roughness: 0.55, metallic: 0.020000",
        "});",
        'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {',
        "    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm",
        "});",
        'let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {',
        '    closure: "principled_v2", '
        f"base_color: [{n(tint[0])},{n(tint[1])},{n(tint[2])}],",
        "    roughness: 0.540000, metallic: 0.030000, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0",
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
            f"swing_twist_rad:[0.4000,0.4000,-{n(swing)},{n(swing)}],"
            f"solver_regime:{0 if parent is None else 1},bone_length_m:{n(bone)},"
            f"segment_mass_kg:{n(mass)},epistemic_tier:1,confidence_q8:220"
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
    falloff = max(0.0015, min(model["body_m"] * 0.12, 0.35))
    root = model["root"]
    lines += [
        'let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#{root}", context_iri: "{entity}"',
        "});",
    ]
    morph_bits = []
    delta = max(0.00015, model["body_m"] * 0.012)
    for morph_index, morph in enumerate(model["morphs"]):
        sign = 1.0 if morph_index % 2 == 0 else -1.0
        morph_bits.append(
            "{"
            f'iri:"{entity}#morph_{morph}",deltas:[{{vertex:{morph_index},position_m:[0.0,{n(sign * delta)},0.0]}},'
            f"{{vertex:{morph_index + 1},position_m:[{n(delta * 0.2)},{n(sign * delta * 0.35)},{n(delta * 0.25)}]}}]"
            "}"
        )
    spring = max(0.02, min(model["mass"] * 0.04, 0.35))
    lines += [
        'let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {',
        f'    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",',
        f'    falloff_m: {n(falloff)}, actor_group_iri: "{entity}#{root}", context_iri: "{entity}",',
        f"    morph_targets: [{','.join(morph_bits)}]",
        "});",
        'let pheno_rest = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.01, mass_kg: {n(spring)}, rest_height_m: {n(max(0.01, height * 0.2))},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.0002, initial_spring_velocity_m_s: 0.0",
        "});",
        'let pheno_alert = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {',
        f"    source: base_skin.mesh, steps: 2, step_s: 0.01, mass_kg: {n(spring)}, rest_height_m: {n(max(0.01, height * 0.2))},",
        "    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.0003, initial_spring_velocity_m_s: 0.0",
        "});",
    ]
    afford_bits = []
    for trigger in model["triggers"]:
        afford_bits.append(
            "{"
            f'action_iri:"{entity}#{trigger}",anchor_joint_iri:"{entity}#cranium",'
            'capability_iri:"https://ecopunk.org/ontology/biosphere#HerpOrFishAffordance",'
            f'topic_iri:"https://ecopunk.org/topic/{trigger}",category:"biological"'
            "}"
        )
    mass_hi = max(800.0, model["mass"] * 1.2)
    lines += [
        'let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {',
        "    source: skl2.container_10d,",
        f'    taxon_iri: "{entity}",',
        "    envelope: {",
        "        length_m: [0.010000, 8.000000],",
        "        width_m: [0.004000, 3.000000],",
        "        height_m: [0.004000, 2.500000],",
        f"        mass_kg: [0.000100, {n(mass_hi)}]",
        "    },",
        f"    frame_mass_kg: {n(model['mass'])},",
        "    phenotypes: [",
        f"        {{ mesh: base_skin.mesh, mass_kg: {n(model['mass'])} }},",
        f"        {{ mesh: pheno_rest.mesh, mass_kg: {n(max(model['mass'] * 0.85, 0.0002))} }},",
        f"        {{ mesh: pheno_alert.mesh, mass_kg: {n(model['mass'])} }}",
        "    ],",
        "    mode_count: 2,",
        f"    affordances: [{','.join(afford_bits)}],",
        "    developmental_keyframes: [",
        "        { age_days: 1.0, stage: 0, crown_scale: 0.25, trunk_scale: 0.25, lai_multiplier: 0.1 },",
        "        { age_days: 40.0, stage: 1, crown_scale: 0.6, trunk_scale: 0.6, lai_multiplier: 0.4 },",
        "        { age_days: 180.0, stage: 2, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 }",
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
        f'        graph_iri: "{entity}#socket_ground_contact_socket_gaze_socket_jaw_or_gill_socket_inspect",',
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
            f'name:"{clip}",start_time:{n(index * 0.15)},end_time:{n(1.1 + index * 0.08)},weight:1.0,'
            'blend_mode:"replace",start_val:[0.0,0.0,0.0],end_val:[0.0,'
            f"{n(0.03 + index * 0.008)},0.0],transition:\"sine\""
            "}"
        )
    scale = max(model["body_m"], 0.05)
    fl = model["foot_l"]
    blend_points = []
    corners = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
    for (x_pos, y_pos), clip in zip(corners, model["clips"]):
        blend_points.append(f'{{ x: {n(x_pos)}, y: {n(y_pos)}, clip_id: "{clip}" }}')
    upper = max(0.002, min(height * 0.28, scale * 0.18))
    lower = max(0.002, upper * 0.9)
    lines += [
        'let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {',
        "    bodies: [",
        f'        {{ id: "datum", position: [0.0, {n(scale * 0.08)}, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(max(0.01, scale * 0.08))}, inv_mass: 0.0 }},',
        f'        {{ id: "hull", position: [0.0, {n(max(0.01, height * 0.35))}, 0.0], velocity: [0.0, 0.0, 0.0], radius: {n(max(0.008, width * 0.2))}, inv_mass: {n(1.0 / max(model["mass"], 0.002))} }}',
        "    ],",
        "    area_override: { bounds_min: [-8.0, -0.5, -8.0], bounds_max: [8.0, 4.0, 8.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.4, wind: [0.2, 0.0, 0.05] },",
        "    dt: 0.016, steps: 3, substeps: 2, ground_y: 0.0",
        "});",
        'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {',
        f"    strips: [{','.join(strips)}],",
        "    eval_time: 0.45",
        "});",
        'let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {',
        "    keyframes: [",
        "        { time: 0.0, value: [0.0, 0.0, 0.0] },",
        f"        {{ time: 0.45, value: [0.0, {n(min(0.2, scale * 0.06))}, 0.0] }},",
        "        { time: 1.1, value: [0.0, 0.0, 0.0] }",
        "    ],",
        '    fps: 24, duration: 1.1, easing: "smoothstep", property: "rotation"',
        "});",
        'let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {',
        f"    root: [0.0, {n(max(0.01, height * 0.35))}, 0.0], target: [{n(fl[0])}, 0.0, {n(fl[2])}], pole: [0.0, {n(max(0.02, height * 0.55))}, 0.05],",
        f"    upper_length: {n(upper)}, lower_length: {n(lower)}",
        "});",
        'let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {',
        "    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],",
        "    curr_position: [0.0, 0.0008, 0.0015], curr_rotation: [0.0, 0.02, 0.0, 0.9998], alpha: 0.5, teleport: false",
        "});",
        'let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 1400, max_error: 0.004 });',
        'let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", { mesh: frame_mesh, mode: "decimate", target_triangles: 420, max_error: 0.012 });',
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
        'let impo_bake = capability.invoke("hypermedia.manifold.bake_raytraced_emf_impostor_10d", {',
        "    source_10d: pbr_base, impostor_grid: 4, impostor_view_resolution: 16, aa_samples: 1",
        "});",
        'let substrate_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {',
        f"    origin_lat_lon: [{n(model['lat'])}, {n(model['lon'])}], base_elevation_m: {n(model['elev'])}, grid_side: 16, record_mode: \"strata\",",
        '    strokes: [{ op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.15, falloff: "gaussian" }]',
        "});",
        'let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {',
        f"    origin: [{n(-scale * 0.5)}, 0.0, {n(-scale * 0.5)}], voxel_size: {n(max(0.01, scale * 0.2))}, grid_dims: [3, 3, 3], epoch_s: 1704067200.0,",
        "    sources: [{",
        f"        position: [0.0, {n(max(0.01, height * 0.5))}, 0.0], e_amplitude: [3.5, 2.0, 2.5],",
        "        wavelength_nm: 560.0, phase: 0.05, stokes: [0.06, 0.01, 0.02]",
        "    }],",
        f'    constitutive: {{ epsilon_r: 18.0, mu_r: 1.0, conductivity_s_per_m: 0.25, model: "tissue_bioelectric", label: "{slug} integument emf" }}',
        "});",
        'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", { emf: field_emf, axis: "y", slice_index: 1, width: 128, height: 128, exposure: 0.9 });',
        'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", { image: spectral_slice });',
        f'let tone_low = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][0])}, sample_rate: 48000, frames: 3600, amplitude: 0.12 }});',
        f'let tone_high = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: {n(model["hz"][1])}, sample_rate: 48000, frames: 2400, amplitude: 0.06 }});',
        'let tone_filtered = capability.invoke("hypermedia.acoustics.filter_biquad", { audio: tone_low, mode: "bandpass", cutoff_hz: '
        + n(model["hz"][0])
        + ", q: 1.4, gain_db: 0.0 });",
        'let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {',
        "    tracks: [",
        "        { audio: tone_filtered, gain: 0.72, offset_seconds: 0.0, fade_in_seconds: 0.01, fade_out_seconds: 0.06 },",
        "        { audio: tone_high, gain: 0.28, offset_seconds: 0.04, fade_in_seconds: 0.0, fade_out_seconds: 0.05 }",
        "    ],",
        "    master_gain: 0.45",
        "});",
        'let cue_qac = capability.invoke("hypermedia.acoustics.encode_aac", {',
        f'    audio: mixed_cue, bitrate: 64000, format: "qac", species_id: "{slug}", cue_profile: "acoustic_pcm_stft_hoa_modal_v1"',
        "});",
        'let vbc = capability.invoke("qualia.vibe.decompile_merge_and_legislate_cof", {',
        '    op: "compile_vibe_bytecode",',
        '    parameters: { source: "actuation.vibe" }',
        "});",
        "let _chain_used = [ethogram, xpbd_state, nla_eval, kf_track, ik_chain, motor_fti, impo_bake, spectral_slice];",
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
    return "\n".join(lines) + "\n"


def emit_actuation(model: dict) -> str:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    triggers = " ".join(model["triggers"])
    clips = " ".join(model["clips"])
    return f"""import "vibe:0.1/math" as math;
requires [capability("capability.invoke")];

// {slug} runtime actuation. Hooks: on_spawn, on_tick, on_trigger, on_macro, summarize_observation.
// Plan {model["plan"]}. Safe-distance yield {model["yield_m"]:.1f} m. Clips: {clips}
// Non-violent observation only. Snakes and the estuarine crocodile never close distance to harm.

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
        body_plan: "{model["plan"]}",
        buoyancy_specific_gravity: {model["buoyancy"]:.2f},
        safe_distance_m: {model["yield_m"]:.1f},
        epoch_year: clamp(epoch_year, 2013.0, 2026.0),
        non_violent: true
    }};
}}

pure fn on_tick(speed_ms: f64, time_s: f64, wind_ms: f64) {{
    let two_pi = 6.283185307179586;
    let breath = 0.5 + 0.5 * math.sin(two_pi * 0.45 * time_s);
    let gait = clamp(speed_ms / 1.4, 0.0, 1.0);
    let undulate = math.sin(two_pi * 0.8 * time_s);
    return {{
        morph_breath_or_gill: breath,
        clip_weight_rest: 1.0 - gait,
        clip_weight_locomote: gait,
        axial_phase: undulate,
        wind_ms: clamp(wind_ms, 0.0, 16.0)
    }};
}}

pure fn on_trigger(trigger_id: f64, distance_m: f64) {{
    let yield_now = if distance_m < {model["yield_m"]:.1f} {{ 1.0 }} else {{ 0.0 }};
    return {{
        trigger_id: trigger_id,
        proximity_wake: yield_now,
        named_triggers: "{triggers}",
        safe_distance_yield: yield_now,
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
        summary: "{slug} {model["plan"]} planted at y=0; triggers {triggers}"
    }};
}}

let sample_spawn = on_spawn(0.0, 2024.0);
let sample_tick = on_tick(0.2, 0.8, 1.5);
let sample_trigger = on_trigger(1.0, 12.0);
let sample_macro = on_macro(1.0, 0.4);
let sample_summary = summarize_observation(0.6, 1.0);
"""


def emit_ontology(model: dict) -> dict[str, str]:
    slug = model["slug"]
    entity = f"https://ecopunk.org/entity/taxa/{slug}"
    title = model["title"]
    kind = "FishSpecimen" if model["plan"] == "fish" else "HerpetofaunaSpecimen"
    index = f"""@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .

<{entity}> a eco:{kind} ;
    dct:title "{title}" ;
    eco:primaryTaxon <{entity}#taxon> .
"""
    taxon = f"""@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix dct: <http://purl.org/dc/terms/> .
@prefix dwc: <http://rs.tdwg.org/dwc/terms/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}> a eco:{kind} ;
    dct:title "{title}" ;
    dwc:scientificName "{model["scientific"]}" ;
    dwc:vernacularName "{model["vernacular"]}" ;
    dwc:order "{model["order"]}" ;
    dwc:family "{model["family"]}" ;
    eco:bodyPlan "{model["plan"]}" ;
    eco:bodyLengthM "{model["body_m"]}"^^xsd:decimal ;
    eco:adultMassKg "{model["mass"]}"^^xsd:decimal ;
    eco:groundContact "y_0" ;
    eco:buoyancySpecificGravity "{model["buoyancy"]}"^^xsd:decimal ;
    eco:safeDistanceM "{model["yield_m"]}"^^xsd:decimal ;
    eco:nonViolent true ;
    eco:hasSocket <{entity}#socket_ground_contact> ;
    eco:hasSocket <{entity}#socket_gaze> ;
    eco:hasSocket <{entity}#socket_jaw_or_gill> ;
    eco:hasSocket <{entity}#socket_inspect> .
"""
    shapes = f"""@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix eco: <https://ecopunk.org/ontology/biosphere#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<{entity}#SpecimenShape> a sh:NodeShape ;
    sh:targetNode <{entity}> ;
    sh:property [ sh:path eco:bodyLengthM ; sh:minCount 1 ; sh:datatype xsd:decimal ] ;
    sh:property [ sh:path eco:bodyPlan ; sh:minCount 1 ] ;
    sh:property [ sh:path eco:groundContact ; sh:minCount 1 ] ;
    sh:property [ sh:path eco:nonViolent ; sh:minCount 1 ] .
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
    plenum["spatial_topology"]["bounding_sphere_m"] = round(max(span * 0.75, 0.02), 5)
    stride = {
        "frog": model["body_m"] * 2.4,
        "snake": model["body_m"] * 0.22,
        "fish": model["body_m"] * 0.35,
        "frill": model["body_m"] * 0.4,
        "croc": model["body_m"] * 0.18,
    }.get(model["plan"], model["body_m"] * 0.3)
    clips = {}
    for clip in model["clips"]:
        clips[clip] = {"duration_s": 1.6, "looping": True, "stride_m": round(max(0.002, stride), 5)}
    plenum["kinematics_animation"]["state_graph"] = {"default_clip": model["clips"][0], "clips": clips}
    plenum["kinematics_animation"]["rig"]["section"] = "SKL2"
    plenum["kinematics_animation"]["rig"]["joint_count"] = len(model["joints"])
    plenum["interactions_affordances"]["trigger_volumes"] = [
        {"id": name, "shape": "sphere", "radius_m": model["yield_m"], "kind": "safe_distance_or_display"}
        for name in model["triggers"]
    ]
    plenum["interactions_affordances"]["smart_object_slots"] = [
        {"affordance_iri": "ecopunk:GroundContact", "id": "socket_ground_contact", "max_concurrent": 4},
        {"affordance_iri": "ecopunk:GazeOrigin", "id": "socket_gaze", "max_concurrent": 2},
        {"affordance_iri": "ecopunk:JawOrGill", "id": "socket_jaw_or_gill", "max_concurrent": 2},
        {"affordance_iri": "ecopunk:InspectableSpecimen", "id": "socket_inspect", "max_concurrent": 4},
    ]
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["entry"] = f"dist/{model['slug']}-call.qac"
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["id"] = "cue.call"
    plenum["sensory_spectral_acoustic"]["acoustic_profile"]["cues"][0]["loudness_db_1m"] = 58.0 if model["plan"] != "frog" else 72.0
    plenum["physics_matter"]["dynamics"]["mass_kg"] = model["mass"]
    plenum["physics_matter"]["hydrostatics"] = {
        "buoyant": model["plan"] in {"fish", "croc", "sea_turtle", "longneck", "frog"},
        "specific_gravity": model["buoyancy"],
        "safe_distance_m": model["yield_m"],
        "non_violent": True,
    }
    return plenum


def emit_readme(model: dict) -> str:
    return f"""# {model["title"]}

Standalone biosphere model (`{model["slug"]}`), one species, one directory.

{model["blurb"]}

Family {model["family"]}, order {model["order"]}. Empirical rigging size is the adult midpoint in the public trait cache (reference length {model["body_m"]} m, mass {model["mass"]} kg). Authored geometric interpretation for articulation, not a measured scan.

Basal contact is on y = 0.0 m, +Y up, +Z forward. Axial vertebrae, limbs, frills, flippers, or fins are separate lofted parts with at least three cross-section rings so the SKL2 rig can flex them. Specific gravity {model["buoyancy"]}. Observers stay at least {model["yield_m"]:.0f} m away; the animal yields rather than closing distance. Non-violent.

Custodianship stays with natural persons and community stewards under human rights, human dignity, human agency, moral rights, selfhood, and the Permissive Commons. License: CC-BY-NC-ND-4.0.

Copyright (c) 2026 Timothy Charles Holborn.
"""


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
    claims["body_plan"] = model["plan"]
    claims["non_violent"] = True
    (root / "dossier" / "claims.json").write_text(json.dumps(claims, indent=2) + "\n", encoding="utf-8")
    (root / "manifest.q42.yaml").write_text(scaffold.render_manifest_yaml(slug, "biosphere", model["title"]), encoding="utf-8")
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
    tail = ((completed.stdout or "") + "\n" + (completed.stderr or ""))[-6000:]
    if completed.returncode != 0:
        print(tail)
        raise RuntimeError(f"command failed ({completed.returncode}): {args[0]} {args[1] if len(args) > 1 else ''}")
    if tail.strip():
        print(tail[-1600:])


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
    run_dir = RUNS / f"tw24-{slug}-{stamp}"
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
        timeout=900,
    )
    install_export(model, export_dir, hmc)
    hmc_size = (root / "dist" / f"{slug}.hmc").stat().st_size
    print(f"hmc_bytes {hmc_size}", flush=True)
    if hmc_size >= 24 * 1024 * 1024:
        raise RuntimeError(f"{slug}.hmc is {hmc_size} bytes; cap is under 24 MiB")
    compile_q42(model, run_dir)
    preview_model(model, run_dir)
    print(f"installed {root}")


def lizard_clips(extra):
    base = ["SprawlQuadrupedWalk", "RestBaskAlert", "TailSweepBalance", "SafeDistanceObserve"]
    return extra + base


def frog_clips():
    return ["SaltatorialHop", "RestAlertSit", "VocalSacInflateCall", "ForageSit"]


def fish_clips(extra=None):
    base = ["AxialSwimCruise", "OperculumGillPulse", "RestHover", "CaudalBurstGlide"]
    return (extra or []) + base


LIZARD_TRIGGERS = [
    "trigger_proximity_wake",
    "trigger_bask_thermoregulate",
    "trigger_safe_distance_observe",
    "trigger_inspect_specimen",
]
FROG_TRIGGERS = [
    "trigger_vocalize_call",
    "trigger_saltatorial_hop",
    "trigger_proximity_wake",
    "trigger_inspect_specimen",
    "trigger_time_of_day",
]
FISH_TRIGGERS = [
    "trigger_axial_swim",
    "trigger_gill_pulse",
    "trigger_proximity_wake",
    "trigger_inspect_specimen",
]
SNAKE_TRIGGERS = [
    "trigger_safe_distance_yield",
    "trigger_proximity_wake",
    "trigger_lateral_undulation",
    "trigger_inspect_specimen",
]


CATALOG = [
    {
        "slug": "intellagama-lesueurii",
        "title": "Australian water dragon",
        "plan": "lizard",
        "kind": "water_dragon",
        "blurb": "Olive eastern water dragon with a raised nuchal crest, pale lateral stripe, and a long banded tail, posed in a sprawl on the bank.",
        "hz": (240.0, 520.0),
        "lat": -27.47,
        "lon": 153.03,
        "elev": 6.0,
        "clips": lizard_clips(["HeadBobDisplay"]),
        "triggers": LIZARD_TRIGGERS + ["trigger_head_bob"],
        "morphs": ["RespiratoryRibcage", "HeadBobThroat", "TailTipFlex"],
        "buoyancy": 1.04,
        "yield_m": 12.0,
        "colors": {
            "body": (0.22, 0.36, 0.2),
            "belly": (0.86, 0.78, 0.42),
            "head": (0.18, 0.32, 0.16),
            "tail": (0.16, 0.28, 0.14),
            "band": (0.55, 0.62, 0.28),
            "limb": (0.24, 0.34, 0.18),
            "eye": (0.72, 0.42, 0.12),
            "crest": (0.1, 0.18, 0.08),
            "stripe": (0.9, 0.84, 0.55),
        },
    },
    {
        "slug": "tiliqua-scincoides",
        "title": "Eastern blue-tongue lizard",
        "plan": "lizard",
        "kind": "blue_tongue",
        "blurb": "Stout banded skink with a wide head and a cobalt tongue extended in a harmless display.",
        "hz": (180.0, 360.0),
        "lat": -33.85,
        "lon": 151.2,
        "elev": 20.0,
        "clips": lizard_clips(["CobaltBlueTongueDisplay"]),
        "triggers": LIZARD_TRIGGERS + ["trigger_tongue_display"],
        "morphs": ["CobaltBlueTongueDisplay", "RespiratoryRibcage", "TongueBroaden"],
        "buoyancy": 1.06,
        "yield_m": 8.0,
        "colors": {
            "body": (0.45, 0.3, 0.16),
            "belly": (0.82, 0.74, 0.58),
            "head": (0.38, 0.26, 0.14),
            "tail": (0.62, 0.5, 0.32),
            "band": (0.78, 0.68, 0.48),
            "limb": (0.4, 0.28, 0.16),
            "eye": (0.15, 0.1, 0.06),
            "tongue": (0.05, 0.16, 0.72),
        },
    },
    {
        "slug": "tiliqua-rugosa",
        "title": "Shingleback",
        "plan": "lizard",
        "kind": "shingleback",
        "blurb": "Pinecone-scaled bobtail skink with a blunt tail bulb almost as broad as the head, and a short blue tongue.",
        "hz": (140.0, 280.0),
        "lat": -32.1,
        "lon": 147.0,
        "elev": 220.0,
        "clips": lizard_clips(["CobaltBlueTongueDisplay"]),
        "triggers": LIZARD_TRIGGERS + ["trigger_tongue_display"],
        "morphs": ["CobaltBlueTongueDisplay", "RespiratoryRibcage", "ScalePlateFlex"],
        "buoyancy": 1.08,
        "yield_m": 6.0,
        "colors": {
            "body": (0.28, 0.2, 0.14),
            "belly": (0.78, 0.74, 0.66),
            "head": (0.22, 0.16, 0.12),
            "tail": (0.24, 0.17, 0.12),
            "limb": (0.26, 0.18, 0.12),
            "eye": (0.12, 0.08, 0.05),
            "tongue": (0.1, 0.22, 0.62),
            "plate": (0.14, 0.1, 0.08),
        },
    },
    {
        "slug": "egernia-cunninghami",
        "title": "Cunningham's skink",
        "plan": "lizard",
        "kind": "cunningham",
        "blurb": "Keeled rock skink with a row of raised dorsal spines and a tapering spiny tail.",
        "hz": (200.0, 420.0),
        "lat": -33.7,
        "lon": 150.3,
        "elev": 680.0,
        "clips": lizard_clips(["RockCreviceBask"]),
        "triggers": LIZARD_TRIGGERS + ["trigger_crevice_bask"],
        "morphs": ["RespiratoryRibcage", "SpineKeelFlex", "TailTipFlex"],
        "buoyancy": 1.06,
        "yield_m": 6.0,
        "colors": {
            "body": (0.24, 0.16, 0.11),
            "belly": (0.8, 0.74, 0.64),
            "head": (0.2, 0.14, 0.1),
            "tail": (0.18, 0.12, 0.09),
            "limb": (0.22, 0.15, 0.1),
            "eye": (0.12, 0.08, 0.05),
            "crest": (0.1, 0.07, 0.05),
            "plate": (0.12, 0.08, 0.06),
        },
    },
    {
        "slug": "lophosaurus-boydii",
        "title": "Boyd's forest dragon",
        "plan": "lizard",
        "kind": "boyd",
        "blurb": "Rainforest dragon in leaf green, with a tall casque and a very long slender tail.",
        "hz": (260.0, 540.0),
        "lat": -16.17,
        "lon": 145.42,
        "elev": 80.0,
        "clips": lizard_clips(["CasqueHeadBob"]),
        "triggers": LIZARD_TRIGGERS + ["trigger_head_bob"],
        "morphs": ["RespiratoryRibcage", "CasqueTint", "TailTipFlex"],
        "buoyancy": 1.03,
        "yield_m": 8.0,
        "colors": {
            "body": (0.1, 0.4, 0.16),
            "belly": (0.72, 0.82, 0.48),
            "head": (0.08, 0.32, 0.12),
            "tail": (0.12, 0.36, 0.14),
            "limb": (0.14, 0.38, 0.16),
            "eye": (0.65, 0.4, 0.1),
            "crest": (0.9, 0.42, 0.06),
        },
    },
    {
        "slug": "chlamydosaurus-kingii",
        "title": "Frilled-neck lizard",
        "plan": "frill",
        "kind": "frill",
        "blurb": "Agamid with an expanded hyoid-rib neck frill, orange membrane, and long hind limbs able to carry a bipedal run.",
        "hz": (220.0, 480.0),
        "lat": -12.46,
        "lon": 130.84,
        "elev": 25.0,
        "clips": ["FrillExpandDisplay", "BipedalRun", "SprawlQuadrupedWalk", "RestBaskAlert"],
        "triggers": [
            "trigger_frill_display",
            "trigger_bipedal_run",
            "trigger_proximity_wake",
            "trigger_safe_distance_observe",
            "trigger_inspect_specimen",
        ],
        "morphs": ["FrillMembraneSpread", "HyoidRibFlare", "RespiratoryRibcage"],
        "buoyancy": 1.04,
        "yield_m": 10.0,
        "colors": {
            "body": (0.46, 0.32, 0.18),
            "belly": (0.72, 0.58, 0.36),
            "head": (0.4, 0.28, 0.16),
            "tail": (0.38, 0.26, 0.14),
            "limb": (0.42, 0.3, 0.16),
            "eye": (0.9, 0.62, 0.12),
            "frill": (0.82, 0.2, 0.06),
            "rib": (0.12, 0.07, 0.05),
            "spot": (0.92, 0.78, 0.22),
        },
    },
    {
        "slug": "morelia-spilota",
        "title": "Carpet python",
        "plan": "snake",
        "kind": "python",
        "blurb": "Heavy python in a lateral undulation, cream and dark blotches along thirty-two axial stations. Display is non-violent and keeps a safe distance.",
        "hz": (180.0, 320.0),
        "lat": -33.7,
        "lon": 151.28,
        "elev": 15.0,
        "clips": ["LateralUndulationCruise", "RestCoilAlert", "TongueFlickInvestigate", "SafeDistanceYield"],
        "triggers": SNAKE_TRIGGERS,
        "morphs": ["RespiratoryRibcage", "TongueFlick", "ScaleGloss"],
        "buoyancy": 1.05,
        "yield_m": 30.0,
        "colors": {
            "dorsal": (0.12, 0.07, 0.05),
            "blotch": (0.95, 0.78, 0.12),
            "ventral": (0.78, 0.1, 0.08),
            "head": (0.32, 0.2, 0.12),
            "eye": (0.2, 0.12, 0.06),
        },
    },
    {
        "slug": "pseudechis-porphyriacus",
        "title": "Red-bellied black snake",
        "plan": "snake",
        "kind": "elapid",
        "blurb": "Slender snake with a glossy black dorsum and a red ventral scute row, held in a gentle lateral curve. Observers get a non-violent safe-distance yield.",
        "hz": (220.0, 460.0),
        "lat": -35.3,
        "lon": 149.12,
        "elev": 560.0,
        "clips": ["LateralUndulationCruise", "RestCoilAlert", "TongueFlickInvestigate", "SafeDistanceYield"],
        "triggers": SNAKE_TRIGGERS,
        "morphs": ["RespiratoryRibcage", "TongueFlick", "VentralScaleFlex"],
        "buoyancy": 1.02,
        "yield_m": 30.0,
        "colors": {
            "dorsal": (0.05, 0.05, 0.06),
            "ventral": (0.72, 0.08, 0.08),
            "head": (0.04, 0.04, 0.05),
            "eye": (0.86, 0.58, 0.12),
        },
    },
    {
        "slug": "crocodylus-porosus",
        "title": "Estuarine crocodile",
        "plan": "croc",
        "kind": "croc",
        "blurb": "Low olive estuarine crocodile in a basking pose: flat snout, dorsal eyes, osteoderm row, and a long tail. The trigger is a peaceful safe-distance yield, not an approach.",
        "hz": (45.0, 90.0),
        "lat": -16.25,
        "lon": 145.42,
        "elev": 2.0,
        "clips": ["BaskingBankRest", "AxialSwimCruise", "TailSweepSteer", "SafeDistanceYield"],
        "triggers": [
            "trigger_safe_distance_yield",
            "trigger_basking_bank",
            "trigger_axial_swim",
            "trigger_inspect_specimen",
        ],
        "morphs": ["RespiratoryRibcage", "NostrilValve", "JawRestClosed"],
        "buoyancy": 0.98,
        "yield_m": 40.0,
        "colors": {
            "dorsal": (0.26, 0.38, 0.2),
            "belly": (0.78, 0.7, 0.46),
            "head": (0.22, 0.32, 0.18),
            "limb": (0.24, 0.34, 0.18),
            "eye": (0.86, 0.58, 0.12),
            "crest": (0.14, 0.16, 0.1),
        },
    },
    {
        "slug": "chelonia-mydas",
        "title": "Green sea turtle",
        "plan": "sea_turtle",
        "kind": "sea_turtle",
        "blurb": "Domed green carapace with long front flipper blades and a short neck, resting as if on a reef flat.",
        "hz": (160.0, 280.0),
        "lat": -16.5,
        "lon": 145.9,
        "elev": 0.0,
        "clips": ["FlipperCruiseSwim", "BeachBask", "HeadRetract", "SurfaceBreath"],
        "triggers": ["trigger_flipper_swim", "trigger_bask", "trigger_surface_breathe", "trigger_inspect_specimen"],
        "morphs": ["RespiratoryRibcage", "FlipperCamber", "NeckRetract"],
        "buoyancy": 0.99,
        "yield_m": 15.0,
        "colors": {
            "shell": (0.16, 0.36, 0.2),
            "dome": (0.12, 0.28, 0.16),
            "scute": (0.92, 0.38, 0.06),
            "belly": (0.9, 0.86, 0.7),
            "limb": (0.14, 0.32, 0.18),
            "head": (0.18, 0.34, 0.2),
            "eye": (0.08, 0.08, 0.06),
        },
    },
    {
        "slug": "chelodina-longicollis",
        "title": "Eastern long-necked turtle",
        "plan": "longneck",
        "kind": "longneck",
        "blurb": "Small olive shell with a snake-neck of seven cervical segments stretched forward, and webbed freshwater feet rather than flippers.",
        "hz": (180.0, 340.0),
        "lat": -35.3,
        "lon": 149.15,
        "elev": 556.0,
        "clips": ["SnakeNeckExtendForage", "WebbedFootPaddle", "BaskingLogRest", "HeadTuck"],
        "triggers": ["trigger_neck_extend_forage", "trigger_webbed_paddle", "trigger_bask", "trigger_inspect_specimen"],
        "morphs": ["RespiratoryRibcage", "NeckSCurve", "WebSpread"],
        "buoyancy": 0.96,
        "yield_m": 8.0,
        "colors": {
            "shell": (0.3, 0.32, 0.16),
            "dome": (0.22, 0.26, 0.12),
            "belly": (0.92, 0.72, 0.12),
            "neck": (0.2, 0.62, 0.72),
            "limb": (0.32, 0.3, 0.16),
            "head": (0.34, 0.32, 0.18),
            "eye": (0.12, 0.1, 0.06),
        },
    },
    {
        "slug": "pseudophryne-corroboree",
        "title": "Southern corroboree frog",
        "plan": "frog",
        "kind": "corroboree",
        "blurb": "Tiny black frog with bright yellow dorsal stripes and a small vocal sac, in a sitting pose ready to hop.",
        "hz": (1600.0, 2100.0),
        "lat": -36.4,
        "lon": 148.3,
        "elev": 1480.0,
        "clips": frog_clips(),
        "triggers": FROG_TRIGGERS,
        "morphs": ["VocalSacInflate", "RespiratoryFlank", "ToeSplay"],
        "buoyancy": 1.02,
        "yield_m": 4.0,
        "colors": {
            "body": (0.04, 0.04, 0.045),
            "belly": (0.08, 0.08, 0.07),
            "head": (0.05, 0.05, 0.05),
            "limb": (0.05, 0.05, 0.05),
            "thigh": (0.06, 0.06, 0.05),
            "eye": (0.15, 0.1, 0.05),
            "sac": (0.2, 0.16, 0.08),
            "stripe": (0.93, 0.8, 0.08),
        },
    },
    {
        "slug": "ranoidea-caerulea",
        "title": "Australian green tree frog",
        "plan": "frog",
        "kind": "green_tree",
        "blurb": "Plump green tree frog with broad toe pads and an inflated pale vocal sac.",
        "hz": (280.0, 460.0),
        "lat": -27.48,
        "lon": 153.02,
        "elev": 12.0,
        "clips": frog_clips(),
        "triggers": FROG_TRIGGERS,
        "morphs": ["VocalSacInflate", "RespiratoryFlank", "ToePadSpread"],
        "buoyancy": 1.02,
        "yield_m": 6.0,
        "colors": {
            "body": (0.14, 0.58, 0.26),
            "belly": (0.9, 0.9, 0.8),
            "head": (0.16, 0.62, 0.28),
            "limb": (0.12, 0.5, 0.22),
            "thigh": (0.18, 0.55, 0.24),
            "eye": (0.78, 0.58, 0.12),
            "sac": (0.86, 0.84, 0.7),
            "pad": (0.72, 0.58, 0.32),
        },
    },
    {
        "slug": "limnodynastes-dumerilii",
        "title": "Eastern banjo frog",
        "plan": "frog",
        "kind": "banjo",
        "blurb": "Stocky mottled banjo frog, the pobblebonk, with a large vocal sac for the low bonk call and webbed hind feet.",
        "hz": (110.0, 160.0),
        "lat": -35.28,
        "lon": 149.13,
        "elev": 570.0,
        "clips": frog_clips(),
        "triggers": FROG_TRIGGERS,
        "morphs": ["VocalSacInflate", "RespiratoryFlank", "WebSpread"],
        "buoyancy": 1.03,
        "yield_m": 8.0,
        "colors": {
            "body": (0.46, 0.32, 0.18),
            "belly": (0.78, 0.68, 0.48),
            "head": (0.4, 0.28, 0.16),
            "limb": (0.42, 0.3, 0.16),
            "thigh": (0.38, 0.26, 0.14),
            "eye": (0.2, 0.12, 0.06),
            "sac": (0.7, 0.58, 0.4),
            "wart": (0.32, 0.22, 0.12),
        },
    },
    {
        "slug": "litoria-peronii",
        "title": "Peron's tree frog",
        "plan": "frog",
        "kind": "peron",
        "blurb": "Grey-green tree frog with an emerald thigh flash and toe pads. The call cue is the chuckling emerald laugh.",
        "hz": (900.0, 1500.0),
        "lat": -33.89,
        "lon": 151.18,
        "elev": 18.0,
        "clips": frog_clips(),
        "triggers": FROG_TRIGGERS,
        "morphs": ["VocalSacInflate", "ThighFlashSpread", "ToePadSpread"],
        "buoyancy": 1.02,
        "yield_m": 6.0,
        "colors": {
            "body": (0.52, 0.56, 0.42),
            "belly": (0.88, 0.86, 0.72),
            "head": (0.48, 0.52, 0.4),
            "limb": (0.46, 0.5, 0.38),
            "thigh": (0.05, 0.7, 0.32),
            "eye": (0.7, 0.5, 0.12),
            "sac": (0.8, 0.78, 0.62),
            "pad": (0.7, 0.62, 0.4),
        },
    },
    {
        "slug": "limnodynastes-peronii",
        "title": "Striped marsh frog",
        "plan": "frog",
        "kind": "striped",
        "blurb": "Brown marsh frog with pale longitudinal stripes, webbed feet, and a vocal sac.",
        "hz": (520.0, 760.0),
        "lat": -35.31,
        "lon": 149.16,
        "elev": 558.0,
        "clips": frog_clips(),
        "triggers": FROG_TRIGGERS,
        "morphs": ["VocalSacInflate", "RespiratoryFlank", "WebSpread"],
        "buoyancy": 1.02,
        "yield_m": 6.0,
        "colors": {
            "body": (0.48, 0.34, 0.16),
            "belly": (0.82, 0.74, 0.52),
            "head": (0.42, 0.3, 0.14),
            "limb": (0.44, 0.32, 0.16),
            "thigh": (0.4, 0.28, 0.14),
            "eye": (0.18, 0.1, 0.06),
            "sac": (0.75, 0.66, 0.45),
            "stripe": (0.86, 0.78, 0.5),
        },
    },
    {
        "slug": "maccullochella-peelii",
        "title": "Murray cod",
        "plan": "fish",
        "kind": "cod",
        "blurb": "Large-headed mottled cod with a rounded caudal fin, paired fins, and a movable operculum for the gill pulse.",
        "hz": (80.0, 140.0),
        "lat": -34.18,
        "lon": 142.16,
        "elev": 50.0,
        "clips": fish_clips(),
        "triggers": FISH_TRIGGERS,
        "morphs": ["OperculumGillPulse", "MouthBuckle", "CaudalFlex"],
        "buoyancy": 1.0,
        "yield_m": 6.0,
        "colors": {
            "dorsal": (0.2, 0.3, 0.18),
            "blotch": (0.42, 0.4, 0.26),
            "belly": (0.78, 0.72, 0.55),
            "head": (0.18, 0.26, 0.16),
            "fin": (0.16, 0.22, 0.14),
            "gill": (0.28, 0.32, 0.2),
            "eye": (0.12, 0.1, 0.06),
        },
    },
    {
        "slug": "macquaria-australasica",
        "title": "Macquarie perch",
        "plan": "fish",
        "kind": "perch",
        "blurb": "Deep-bodied olive perch with a tall dorsal fin, a modest mouth, and an operculum that pulses with the gill morph.",
        "hz": (120.0, 220.0),
        "lat": -35.52,
        "lon": 149.05,
        "elev": 620.0,
        "clips": fish_clips(),
        "triggers": FISH_TRIGGERS,
        "morphs": ["OperculumGillPulse", "MouthBuckle", "DorsalFinErect"],
        "buoyancy": 1.0,
        "yield_m": 4.0,
        "colors": {
            "dorsal": (0.26, 0.32, 0.16),
            "belly": (0.7, 0.66, 0.42),
            "head": (0.22, 0.28, 0.14),
            "fin": (0.2, 0.24, 0.12),
            "gill": (0.32, 0.3, 0.16),
            "eye": (0.14, 0.1, 0.06),
        },
    },
    {
        "slug": "lates-calcarifer",
        "title": "Barramundi",
        "plan": "fish",
        "kind": "barra",
        "blurb": "Silver streamlined barramundi with a large jaw, a forked caudal fin, and a plated operculum.",
        "hz": (90.0, 180.0),
        "lat": -16.2,
        "lon": 145.4,
        "elev": 1.0,
        "clips": fish_clips(),
        "triggers": FISH_TRIGGERS,
        "morphs": ["OperculumGillPulse", "MouthBuckle", "CaudalFlex"],
        "buoyancy": 1.0,
        "yield_m": 6.0,
        "colors": {
            "dorsal": (0.72, 0.74, 0.68),
            "back": (0.38, 0.44, 0.4),
            "belly": (0.9, 0.9, 0.84),
            "head": (0.68, 0.7, 0.64),
            "fin": (0.55, 0.58, 0.52),
            "gill": (0.78, 0.4, 0.36),
            "eye": (0.9, 0.62, 0.12),
        },
    },
    {
        "slug": "neoceratodus-forsteri",
        "title": "Australian lungfish",
        "plan": "fish",
        "kind": "lungfish",
        "blurb": "Heavy olive lungfish with fleshy lobed pectoral and pelvic fins and a continuous diphycercal tail, plus a pulsing operculum.",
        "hz": (70.0, 130.0),
        "lat": -25.54,
        "lon": 152.7,
        "elev": 12.0,
        "clips": ["LobeFinSubstrateWalk", "AirGulpSurface", "AxialSwimCruise", "OperculumGillPulse"],
        "triggers": FISH_TRIGGERS + ["trigger_lobe_fin_walk", "trigger_air_gulp"],
        "morphs": ["OperculumGillPulse", "LobeFinFlex", "CaudalFlex"],
        "buoyancy": 0.99,
        "yield_m": 8.0,
        "colors": {
            "dorsal": (0.38, 0.32, 0.2),
            "belly": (0.62, 0.52, 0.36),
            "head": (0.34, 0.28, 0.18),
            "fin": (0.3, 0.24, 0.16),
            "gill": (0.42, 0.34, 0.22),
            "eye": (0.12, 0.08, 0.05),
        },
    },
]


def selected_models(only: str) -> list[dict]:
    wanted = {item.strip() for item in only.split(",") if item.strip()}
    models = []
    for spec in CATALOG:
        if wanted and spec["slug"] not in wanted:
            continue
        models.append(build_model(spec))
    if wanted and len(models) != len(wanted):
        raise SystemExit("unknown slug in --only")
    if not wanted and len(models) != 20:
        raise SystemExit("catalog is not 20 species")
    return models


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate TW-24 herp and fish repositories")
    parser.add_argument("--only", default="")
    parser.add_argument("--sources-only", action="store_true")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args(argv)
    if not args.sources_only and not args.check and not SYNTH.is_file():
        print(f"missing {SYNTH}")
        return 1
    models = selected_models(args.only)
    failures = []
    for model in models:
        aabb_min, aabb_max = model_aabb(model)
        print(
            f"== {model['slug']} parts={len(model['parts'])} joints={len(model['joints'])} "
            f"aabb={aabb_min}..{aabb_max}",
            flush=True,
        )
        if args.check:
            continue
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
